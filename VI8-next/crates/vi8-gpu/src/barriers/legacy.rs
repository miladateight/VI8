use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

use super::{Global, Texture, LAYOUT_UNDEFINED};
use crate::askwhy::Who;

static ENABLED: AtomicBool = AtomicBool::new(false);

pub(crate) fn enable() {
    ENABLED.store(true, Relaxed);
}

pub(crate) fn enabled() -> bool {
    ENABLED.load(Relaxed)
}

pub(crate) fn state(layout: u32, flags: u32) -> D3D12_RESOURCE_STATES {
    let read = 0xc0 | 0x800;
    let depth = if flags & 2 != 0 { 0x20 } else { 0 };
    let bits = match layout {
        0 | 18 | 24 | 30 | 31 | LAYOUT_UNDEFINED => 0,
        1 | 19 | 25 => read | depth,
        2 => 0x4,
        3 | 20 | 26 => 0x8,
        4 => 0x10,
        5 => 0x20,
        6 | 21 | 27 => read,
        7 | 22 | 28 => 0x800,
        8 | 23 | 29 => 0x400,
        9 => 0x2000,
        10 => 0x1000,
        11 => 0x100_0000,
        _ => crate::host::fail(format_args!("legacy barriers: unsupported texture layout {layout}")),
    };
    D3D12_RESOURCE_STATES(crate::host::legal_for(flags, bits) as i32)
}

fn subresources(sub: [u32; 6], [mips, slices, planes]: [u32; 3]) -> smallvec::SmallVec<[u32; 4]> {
    if sub[1] == 0 {
        if sub[0] == u32::MAX || sub[0] < mips.saturating_mul(slices).saturating_mul(planes) {
            return smallvec::smallvec![sub[0]];
        }
        return smallvec::SmallVec::new();
    }
    let mut indices = smallvec::SmallVec::new();
    for plane in sub[4]..sub[4].saturating_add(sub[5]).min(planes) {
        for slice in sub[2]..sub[2].saturating_add(sub[3]).min(slices) {
            for mip in sub[0]..sub[0].saturating_add(sub[1]).min(mips) {
                indices.push(mip + slice * mips + plane * mips * slices);
            }
        }
    }
    indices
}

fn uav() -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            UAV: ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: ManuallyDrop::new(None) }),
        },
    }
}

fn uav_for(resource: &ID3D12Resource) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            UAV: ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                pResource: unsafe { std::mem::transmute_copy(resource) },
            }),
        },
    }
}

// #167: a discard flag alone says nothing about the backing allocation.
// Require positive placement evidence even when the debug layer is absent.
fn alias(resource: &ID3D12Resource) -> Option<D3D12_RESOURCE_BARRIER> {
    if !crate::poolheap::holds_alias_heap(resource) && !crate::texheap::is_placed(resource) {
        return None;
    }
    Some(D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_ALIASING,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Aliasing: ManuallyDrop::new(D3D12_RESOURCE_ALIASING_BARRIER {
                pResourceBefore: ManuallyDrop::new(None),
                pResourceAfter: unsafe { std::mem::transmute_copy(resource) },
            }),
        },
    })
}

fn transition(resource: &ID3D12Resource, from: D3D12_RESOURCE_STATES, to: D3D12_RESOURCE_STATES, sub: u32) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                pResource: unsafe { std::mem::transmute_copy(resource) },
                Subresource: sub,
                StateBefore: from,
                StateAfter: to,
            }),
        },
    }
}

// A ResourceBarrier array is specified to behave exactly like individual
// calls in the supplied order. Batch adjacent ordinary barriers only; keep
// each alias activation in its own call (#167). Do not change scope, states,
// subresources, or remove any UAV barrier in the default mode. The
// separate opt-in scoped-UAV policy is deliberately bounded below.
// The original path remains an escape hatch for old drivers (meoxjdn #303/#315).
const LEGACY_BATCH_LIMIT: usize = 128;
struct OrderedBatch<T> {
    enabled: bool,
    pending: smallvec::SmallVec<[T; 32]>,
}

impl<T> OrderedBatch<T> {
    fn new(enabled: bool) -> Self {
        Self { enabled, pending: smallvec::SmallVec::new() }
    }

    fn flush(&mut self, emit: &mut impl FnMut(&[T])) {
        if !self.pending.is_empty() {
            emit(&self.pending);
            self.pending.clear();
        }
    }

    fn add(&mut self, entries: impl IntoIterator<Item = T>, isolated: bool, emit: &mut impl FnMut(&[T])) {
        if isolated || !self.enabled {
            self.flush(emit);
            let entries: smallvec::SmallVec<[T; 4]> = entries.into_iter().collect();
            if !entries.is_empty() { emit(&entries); }
            return;
        }
        for entry in entries {
            self.pending.push(entry);
            if self.pending.len() == LEGACY_BATCH_LIMIT { self.flush(emit); }
        }
    }
}

fn batch_enabled_for(value: Option<&str>) -> bool {
    !value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

fn batch_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| batch_enabled_for(std::env::var("LARP_LEGACY_BARRIER_BATCH").ok().as_deref()))
}

fn scoped_uav_enabled_for(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1"|"true"|"on"))
}
fn scoped_uav_enabled() -> bool {
    static ENABLED:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| scoped_uav_enabled_for(std::env::var("LARP_LEGACY_UAV_SCOPED").ok().as_deref()))
}

// Only an explicit, same-layout UAV dependency in a known UAV-capable
// resource can use a resource-scoped legacy UAV barrier. Mixed access,
// undefined layout, split or discard remain on the old conservative path.
fn explicit_uav_order(sync:[u32;2],access:[u32;2],flags:u32)->bool {
    let scopes=super::SYNC_ALL|super::SYNC_DRAW|super::SYNC_VERTEX_SHADING|
        super::SYNC_PIXEL_SHADING|super::SYNC_COMPUTE_SHADING|super::SYNC_ALL_SHADING|
        super::SYNC_CLEAR_UAV|super::SYNC_RAYTRACING;
    flags==0 && access==[super::ACCESS_UNORDERED_ACCESS;2] &&
        sync.iter().all(|s| *s!=0 && *s & !scopes==0)
}

const UAV_RUN_MAX:usize=16;
#[derive(Default)]
struct UavRun { global:bool, seen:[usize;UAV_RUN_MAX], len:usize }
impl UavRun {
    fn reset(&mut self) { self.global=false; self.len=0; }
    fn needed(&mut self, resource:Option<usize>)->bool {
        if self.global { return false; }
        let Some(resource)=resource else { self.global=true; return true; };
        if self.seen[..self.len].contains(&resource) { return false; }
        if self.len<UAV_RUN_MAX { self.seen[self.len]=resource;self.len+=1; }
        true
    }
}
fn add_uav(batch:&mut OrderedBatch<D3D12_RESOURCE_BARRIER>,run:&mut UavRun,scoped:bool,
    resource:Option<&ID3D12Resource>,emit:&mut impl FnMut(&[D3D12_RESOURCE_BARRIER])) {
    if !scoped { batch.add([uav()],false,emit); return; }
    if run.needed(resource.map(|r|r.as_raw() as usize)) {
        batch.add([resource.map_or_else(uav,uav_for)],false,emit);
        // The optimization never crosses even an automatic batch flush.
        if batch.pending.is_empty() { run.reset(); }
    }
}

// Metrics count actual emitted API calls and barrier descriptions, not
// estimated GPU waits; LARP_CARD_TIMES opts into the extra statistics.
static API_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static ENTRIES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn report(frames: f64) {
    if !crate::cardzones::times() || frames <= 0.0 { return; }
    let calls = API_CALLS.swap(0, Relaxed);
    let entries = ENTRIES.swap(0, Relaxed);
    if calls != 0 {
        tracing::info!(batch = batch_enabled(), calls_per_frame = calls as f64 / frames,
            entries_per_frame = entries as f64 / frames,
            entries_per_call = entries as f64 / calls as f64, "legacy ResourceBarrier recording");
    }
}

pub(super) fn record(list: &ID3D12GraphicsCommandList, globals: &[Global], textures: &[Texture]) {
    let measured = crate::cardzones::times();
    let (mut calls, mut entries) = (0u64, 0u64);
    let batched=!textures.is_empty() && batch_enabled();
    record_ordered_mode(globals, textures, batched, batched && scoped_uav_enabled(), |barriers| {
        // SAFETY: each Texture borrows its resource from the caller, which
        // holds it throughout record(); no COM reference is cloned here.
        unsafe { list.ResourceBarrier(barriers); }
        if measured {
            calls += 1;
            entries += barriers.len() as u64;
        }
    });
    if measured && calls > 0 {
        API_CALLS.fetch_add(calls, Relaxed);
        ENTRIES.fetch_add(entries, Relaxed);
    }
}

/// A known ordinary COPY_DEST can legally stay in that state across a
/// title enhanced barrier that explicitly orders overlapping copies. A
/// null UAV barrier cannot establish this copy-write dependency. This
/// intentionally does not guess the state of an UNDEFINED/alias/split or
/// access-only barrier, or broaden to unrelated graphics write scopes.
fn explicit_copy_write_order(sync:[u32;2],access:[u32;2],flags:u32)->bool {
    flags==0 && access==[super::ACCESS_COPY_DEST;2] &&
        sync.iter().all(|s|s & super::SYNC_SPLIT==0 && s & (super::SYNC_ALL|super::SYNC_COPY)!=0)
}

#[cfg(test)]
fn record_ordered(globals: &[Global], textures: &[Texture], enabled: bool, emit: impl FnMut(&[D3D12_RESOURCE_BARRIER])) {
    record_ordered_mode(globals,textures,enabled,false,emit)
}
fn record_ordered_mode(globals: &[Global], textures: &[Texture], enabled: bool, scoped:bool, mut emit: impl FnMut(&[D3D12_RESOURCE_BARRIER])) {
    // The many global-only waits already issue exactly one barrier call.
    // Keep that path free of the inline batch storage and per-entry work.
    if textures.is_empty() {
        if !globals.is_empty() { emit(&[uav()]); }
        return;
    }
    let scoped=enabled && scoped;
    let mut batch = OrderedBatch::new(enabled);
    let mut run=UavRun::default();
    if !globals.is_empty() {
        add_uav(&mut batch,&mut run,scoped,None,&mut emit);
    }
    for t in textures {
        if t.memory_only() {
            // Dual UNDEFINED is a memory-only barrier, not an alias
            // activation or a transition to COMMON. An ordinary UAV wait
            // safely represents the pure UAV dependency. Other write
            // scopes need the actual prior layout; never guess it.
            if t.access==[super::ACCESS_UNORDERED_ACCESS;2] {
                add_uav(&mut batch,&mut run,scoped,None,&mut emit);
            } else {
                run.reset();
                if super::memory_only_writes(t.access) {
                    static SAID:std::sync::Once=std::sync::Once::new();
                    SAID.call_once(||tracing::warn!("legacy barriers: non-UAV memory-only texture dependency requires tracked state; preserving layout without invented alias/transition"));
                }
            }
            continue;
        }
        let Some(resource) = (unsafe { ID3D12Resource::from_raw_borrowed(&t.resource) }) else { run.reset(); continue };
        let desc = unsafe { resource.GetDesc() };
        let from = state(t.layout[0], desc.Flags.0 as u32);
        let to = state(t.layout[1], desc.Flags.0 as u32);
        if (t.layout[0] == LAYOUT_UNDEFINED || t.flags & 1 != 0)
            && let Some(activation) = alias(resource)
        {
            // Drain prior work, keep activation by itself; transition follows.
            run.reset();
            batch.add([activation], true, &mut emit);
        }
        if from != to {
            run.reset();
            // The common all-subresources transition needs neither a shape
            // lookup nor heap storage. Keep activation before transition (#167).
            if t.sub[0] == u32::MAX && t.sub[1] == 0 {
                batch.add([transition(resource, from, to, u32::MAX)], false, &mut emit);
                continue;
            }
            let indices = subresources(t.sub, crate::resource::shape_of(resource, &desc));
            batch.add(indices.into_iter().map(|sub| transition(resource, from, to, sub)), false, &mut emit);
        } else if from == D3D12_RESOURCE_STATE_UNORDERED_ACCESS {
            let eligible=scoped && t.layout[0]==t.layout[1] && explicit_uav_order(t.sync,t.access,t.flags) &&
                desc.Flags.0 & D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS.0 != 0;
            add_uav(&mut batch,&mut run,scoped,eligible.then_some(resource),&mut emit);
        } else if from == D3D12_RESOURCE_STATE_COPY_DEST && explicit_copy_write_order(t.sync,t.access,t.flags) {
            run.reset();
            // D3D12 ordinary transitions order earlier accesses. Explicitly
            // round-trip only the subresources named by this copy-write
            // barrier; the resource remains COPY_DEST for the next copy.
            // A plain UAV barrier would not order COPY writes. Keep both
            // transitions adjacent, and in the original list order.
            let indices=if t.sub[0]==u32::MAX && t.sub[1]==0 {
                smallvec::smallvec![u32::MAX]
            } else {
                subresources(t.sub,crate::resource::shape_of(resource,&desc))
            };
            batch.add(indices.into_iter().flat_map(|sub|[
                transition(resource,from,D3D12_RESOURCE_STATE_COMMON,sub),
                transition(resource,D3D12_RESOURCE_STATE_COMMON,to,sub)
            ]),false,&mut emit);
        } else { run.reset(); }
    }
    batch.flush(&mut emit);
}

#[derive(Default)]
pub(crate) struct Buffers {
    states: HashMap<usize, (ID3D12Resource, Option<D3D12_RESOURCE_STATES>)>,
    /// Host-internal textures tracked from COMMON (`texture::alias` placed
    /// targets). `finish` returns them to COMMON with the buffers above.
    resources: HashMap<usize, (ID3D12Resource, D3D12_RESOURCE_STATES)>,
    compute: Option<bool>,
}

fn buffer_state(who: Who, compute: bool) -> D3D12_RESOURCE_STATES {
    match who {
        Who::RootUav | Who::TableUav => D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
        Who::CopyDest => D3D12_RESOURCE_STATE_COPY_DEST,
        _ if compute => D3D12_RESOURCE_STATE_VERTEX_AND_CONSTANT_BUFFER
            | D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE
            | D3D12_RESOURCE_STATE_INDIRECT_ARGUMENT
            | D3D12_RESOURCE_STATE_COPY_SOURCE,
        _ => D3D12_RESOURCE_STATE_GENERIC_READ,
    }
}

impl Buffers {
    pub(crate) fn clear(&mut self) {
        self.states.clear();
        self.resources.clear();
        self.compute = None;
    }

    pub(crate) fn use_buffer(&mut self, list: &ID3D12GraphicsCommandList, buffer: &ID3D12Resource, who: Who) -> bool {
        let (_, stored) = self.states.entry(buffer.as_raw() as usize).or_insert_with(|| {
            let mut heap = D3D12_HEAP_PROPERTIES::default();
            let desc = unsafe { buffer.GetDesc() };
            let ok = unsafe { buffer.GetHeapProperties(Some(&mut heap), None) }.is_ok();
            let track = ok && heap.Type == D3D12_HEAP_TYPE_DEFAULT &&
                desc.Flags.0 & D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS.0 != 0;
            (buffer.clone(), track.then_some(D3D12_RESOURCE_STATE_COMMON))
        });
        let Some(old) = *stored else { return false };
        let compute = *self.compute.get_or_insert_with(|| unsafe { list.GetType() } == D3D12_COMMAND_LIST_TYPE_COMPUTE);
        let next = buffer_state(who, compute);
        if old != next {
            unsafe { list.ResourceBarrier(&[crate::host::transition(buffer, old, next)]); }
            *stored = Some(next);
            return true;
        }
        false
    }

    /// Tracks a host-internal texture (such as a placed alias target the title
    /// does not track) as starting in COMMON, recording a legacy transition to
    /// `next` whenever its tracked state changes. `finish` restores every
    /// tracked texture to COMMON. Returns true when a transition was recorded.
    pub(crate) fn use_resource(
        &mut self,
        list: &ID3D12GraphicsCommandList,
        resource: &ID3D12Resource,
        next: D3D12_RESOURCE_STATES,
    ) -> bool {
        let (_, old) = self
            .resources
            .entry(resource.as_raw() as usize)
            .or_insert_with(|| (resource.clone(), D3D12_RESOURCE_STATE_COMMON));
        if *old == next {
            return false;
        }
        let before = *old;
        unsafe { list.ResourceBarrier(&[crate::host::transition(resource, before, next)]); }
        *old = next;
        true
    }

    pub(crate) fn finish(&mut self, list: &ID3D12GraphicsCommandList) {
        let mut barriers: Vec<_> = self.states.drain().filter_map(|(_, (buffer, old))| {
            let old = old?;
            if old == D3D12_RESOURCE_STATE_COMMON { return None; }
            Some((buffer, old))
        }).collect();
        barriers.extend(self.resources.drain().filter_map(|(_, (resource, old))| {
            (old != D3D12_RESOURCE_STATE_COMMON).then_some((resource, old))
        }));
        let transitions: Vec<_> = barriers.iter().map(|(buffer, old)| {
            crate::host::transition(buffer, *old, D3D12_RESOURCE_STATE_COMMON)
        }).collect();
        if !transitions.is_empty() {
            unsafe { list.ResourceBarrier(&transitions); }
        }
    }
}

/// A dedicated submission-tail list reads GPU-owned title buffers after
/// the title lists' explicit close/COMMON restoration. These readback
/// sources are never direct slabs (readback allocation excludes them);
/// tiled alias resources are also disabled on Legacy. Require positive
/// default/UAV buffer evidence and use ordinary whole-buffer transitions.
/// Upload/readback heaps and other privately tracked resources are not
/// silently interpreted as COMMON.
pub(super) fn around_readback_sources<'a>(
    list: &ID3D12GraphicsCommandList,
    sources: impl Iterator<Item = &'a ID3D12Resource>,
    copies: impl FnOnce(),
) {
    let mut tracked = Buffers::default();
    for src in sources {
        let key = src.as_raw() as usize;
        // Distinct readback entries may refer to the same actual resource.
        // Use one transition per resource, not per range or object.
        if !tracked.states.contains_key(&key) && unsafe { src.GetDesc().Dimension } != D3D12_RESOURCE_DIMENSION_BUFFER {
            crate::host::fail(format_args!("legacy readback source is not a buffer"));
        }
        tracked.use_buffer(list, src, Who::CopySource);
        if !tracked.states.get(&key).is_some_and(|(_, state)| state.is_some()) {
            crate::host::fail(format_args!("legacy readback source is not a tracked default UAV buffer"));
        }
    }
    copies();
    tracked.finish(list);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn warp_device() -> ID3D12Device {
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
        use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter, IDXGIFactory4};
        unsafe {
            let mut debug: Option<ID3D12Debug> = None;
            if D3D12GetDebugInterface(&mut debug).is_ok() {
                if let Some(debug) = debug {
                    debug.EnableDebugLayer();
                }
            }
            let adapter: IDXGIAdapter = CreateDXGIFactory1::<IDXGIFactory4>().unwrap().EnumWarpAdapter().unwrap();
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device).unwrap();
            device.unwrap()
        }
    }

    #[test]
    fn legacy_warp_copy_and_texture_transitions() {
        // Enabling the debug layer after any device exists removes that device.
        // Keep WARP and its debug-interface initialization outside the shared test process.
        if crate::descriptor::stage::run_isolated("barriers::legacy::tests::legacy_warp_copy_and_texture_transitions") {
            return;
        }
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
        use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter, IDXGIFactory4};
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};
        unsafe {
            let mut debug: Option<ID3D12Debug> = None;
            if D3D12GetDebugInterface(&mut debug).is_ok() {
                if let Some(debug) = debug { debug.EnableDebugLayer(); }
            }
            let adapter: IDXGIAdapter = CreateDXGIFactory1::<IDXGIFactory4>().unwrap().EnumWarpAdapter().unwrap();
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device).unwrap();
            let device = device.unwrap();
            let alloc: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &alloc, None).unwrap();
            let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default()
            }).unwrap();
            let make = |desc: &D3D12_RESOURCE_DESC, heap_type, state| {
                let heap = D3D12_HEAP_PROPERTIES { Type: heap_type, CreationNodeMask: 1, VisibleNodeMask: 1, ..Default::default() };
                let mut resource: Option<ID3D12Resource> = None;
                device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, desc, state, None, &mut resource).unwrap();
                resource.unwrap()
            };
            let buffer_desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER, Width: 256, Height: 1,
                DepthOrArraySize: 1, MipLevels: 1, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ..Default::default()
            };
            let upload = make(&buffer_desc, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
            let back = make(&buffer_desc, D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST);
            let card_desc = D3D12_RESOURCE_DESC { Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, ..buffer_desc };
            let card = make(&card_desc, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_COMMON);
            let mut ptr = std::ptr::null_mut();
            upload.Map(0, None, Some(&mut ptr)).unwrap();
            std::ptr::write_bytes(ptr.cast::<u8>(), 0x5a, 256);
            upload.Unmap(0, None);
            let mut tracked = Buffers::default();
            tracked.use_buffer(&list, &card, Who::CopyDest);
            list.CopyBufferRegion(&card, 0, &upload, 0, 256);
            let scratch = make(&card_desc, D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_STATE_COMMON);
            tracked.use_buffer(&list, &card, Who::CopySource);
            tracked.use_buffer(&list, &scratch, Who::CopyDest);
            list.CopyBufferRegion(&scratch, 0, &card, 0, 256);
            tracked.use_buffer(&list, &scratch, Who::CopySource);
            tracked.use_buffer(&list, &card, Who::CopyDest);
            list.CopyBufferRegion(&card, 0, &scratch, 0, 256);
            tracked.use_buffer(&list, &card, Who::CopySource);
            list.CopyBufferRegion(&back, 0, &card, 0, 256);
            let second_upload = make(&buffer_desc, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
            second_upload.Map(0, None, Some(&mut ptr)).unwrap();
            std::ptr::write_bytes(ptr.cast::<u8>(), 0xa6, 256);
            second_upload.Unmap(0, None);
            tracked.use_buffer(&list, &scratch, Who::CopyDest);
            list.CopyBufferRegion(&scratch, 0, &second_upload, 0, 256);
            tracked.finish(&list);
            let texture_desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D, Width: 32, Height: 32, MipLevels: 2,
                DepthOrArraySize: 1, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Format: DXGI_FORMAT_R8G8B8A8_UNORM, ..Default::default()
            };
            let src = make(&texture_desc, D3D12_HEAP_TYPE_DEFAULT, state(0, 0));
            let dst = make(&texture_desc, D3D12_HEAP_TYPE_DEFAULT, state(0, 0));
            let barrier = |resource: &ID3D12Resource, from, to| Texture {
                sync: [1, 1], access: [0, 0], layout: [from, to],
                resource: resource.as_raw(), sub: super::super::WHOLE, flags: 0,
            };
            // Initialize the source texture and return it to COMMON. The
            // batched record below will then copy genuine, known texels.
            const ROW_PITCH: usize = 256;
            const ROW_BYTES: usize = 32 * 4;
            const ROWS: usize = 32;
            let tex_buffer_desc = D3D12_RESOURCE_DESC { Width: (ROW_PITCH * ROWS) as u64, ..buffer_desc };
            let tex_upload = make(&tex_buffer_desc, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
            let tex_back = make(&tex_buffer_desc, D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST);
            tex_upload.Map(0, None, Some(&mut ptr)).unwrap();
            for y in 0..ROWS {
                std::ptr::write_bytes(ptr.cast::<u8>().add(y * ROW_PITCH), (0x72+y) as u8, ROW_BYTES);
            }
            tex_upload.Unmap(0, None);
            let tex_part = |resource: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(resource),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            let tex_rows = |resource: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(resource),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: 0, Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                            Format: DXGI_FORMAT_R8G8B8A8_UNORM, Width: 32, Height: 32, Depth: 1,
                            RowPitch: ROW_PITCH as u32,
                        },
                    },
                },
            };
            record(&list, &[], &[barrier(&src, 0, 8)]);
            list.CopyTextureRegion(&tex_part(&src), 0, 0, 0, &tex_rows(&tex_upload), None);
            record(&list, &[], &[barrier(&src, 8, 0)]);
            assert!(!crate::poolheap::holds_alias_heap(&src));
            assert!(!crate::poolheap::holds_alias_heap(&dst));
            let heap_properties = D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_DEFAULT, CreationNodeMask: 1, VisibleNodeMask: 1, ..Default::default()
            };
            let allocation = device.GetResourceAllocationInfo(0, &[texture_desc]);
            let mut heap: Option<ID3D12Heap> = None;
            device.CreateHeap(&D3D12_HEAP_DESC {
                SizeInBytes: allocation.SizeInBytes,
                Properties: heap_properties,
                Alignment: allocation.Alignment,
                Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_NON_RT_DS_TEXTURES,
            }, &mut heap).unwrap();
            let heap = heap.unwrap();
            let mut placed: Option<ID3D12Resource> = None;
            device.CreatePlacedResource(&heap, 0, &texture_desc, D3D12_RESOURCE_STATE_COMMON, None, &mut placed).unwrap();
            let placed = placed.unwrap();
            assert!(crate::poolheap::hold(&placed, &heap));
            assert!(crate::poolheap::holds_alias_heap(&placed));
            assert!(alias(&src).is_none());
            assert!(alias(&dst).is_none());
            assert_eq!(alias(&placed).unwrap().Type, D3D12_RESOURCE_BARRIER_TYPE_ALIASING);
            let memory=Texture{sync:[super::super::SYNC_COPY;2],access:[super::super::ACCESS_COPY_DEST;2],
                ..barrier(&placed,LAYOUT_UNDEFINED,LAYOUT_UNDEFINED)};
            record_ordered(&[],&[memory],true,|_|panic!("memory-only must not activate a placed resource"));
            // A true UAV memory-only dependency is a real ordinary UAV
            // barrier with no state transition or alias activation.
            let uav_desc=D3D12_RESOURCE_DESC {Flags:D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,..texture_desc};
            let uav_texture=make(&uav_desc,D3D12_HEAP_TYPE_DEFAULT,D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            let uav_memory=Texture{sync:[super::super::SYNC_COMPUTE_SHADING;2],access:[super::super::ACCESS_UNORDERED_ACCESS;2],
                ..barrier(&uav_texture,LAYOUT_UNDEFINED,LAYOUT_UNDEFINED)};
            record_ordered(&[],&[uav_memory],true,|b| {
                assert_eq!(b.len(),1);assert_eq!(b[0].Type,D3D12_RESOURCE_BARRIER_TYPE_UAV);
                list.ResourceBarrier(b);
            });
            // Actual optional scoped path: two distinct native UAVs, repeated
            // barriers, then a real transition boundary. The old mode above
            // retains its null UAV behavior, while the scoped mode must not
            // deduplicate across an intervening state change.
            let other_uav=make(&uav_desc,D3D12_HEAP_TYPE_DEFAULT,D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            let named=|r:&ID3D12Resource|Texture{sync:[super::super::SYNC_COMPUTE_SHADING;2],
                access:[super::super::ACCESS_UNORDERED_ACCESS;2],..barrier(r,3,3)};
            let a=named(&uav_texture);let b=named(&other_uav);
            record_ordered_mode(&[],&[a,a,b,a],true,true,|entries|{
                assert_eq!(entries.len(),2);
                for (entry,r) in entries.iter().zip([&uav_texture,&other_uav]) {
                    assert_eq!(entry.Type,D3D12_RESOURCE_BARRIER_TYPE_UAV);
                    assert_eq!(entry.Anonymous.UAV.pResource.as_ref().unwrap().as_raw(),r.as_raw());
                }
                list.ResourceBarrier(entries);
            });
            record_ordered_mode(&[],&[a,barrier(&uav_texture,3,0),barrier(&uav_texture,0,3),a],true,true,|entries|{
                assert_eq!(entries.len(),4);
                assert_eq!(entries.iter().map(|e|e.Type.0).collect::<Vec<_>>(),[
                    D3D12_RESOURCE_BARRIER_TYPE_UAV.0,D3D12_RESOURCE_BARRIER_TYPE_TRANSITION.0,
                    D3D12_RESOURCE_BARRIER_TYPE_TRANSITION.0,D3D12_RESOURCE_BARRIER_TYPE_UAV.0]);
                list.ResourceBarrier(entries);
            });
            // Explicitly unknown memory-only dependency stays global; its
            // contiguous wait covers the next named UAV without an alias.
            record_ordered_mode(&[],&[uav_memory,a],true,true,|entries|{
                assert_eq!(entries.len(),1);assert!(entries[0].Anonymous.UAV.pResource.is_none());
                list.ResourceBarrier(entries);
            });
            record(&list,&[],&[barrier(&other_uav,3,0)]);
            record(&list,&[],&[barrier(&uav_texture,3,0)]);
            // All three declarations look like alias activations at the
            // title boundary. Only the resource in the shared host heap
            // should get an aliasing barrier; all still get transitions.
            let fixture = [
                barrier(&src, LAYOUT_UNDEFINED, 7),
                Texture { flags: 1, ..barrier(&dst, 0, 8) },
                barrier(&placed, LAYOUT_UNDEFINED, 8),
            ];
            // Inspect the emitted grouping without changing the GPU work.
            let mut old = Vec::new();
            record_ordered(&[super::super::FULL], &fixture, false, |b| {
                old.push(b.iter().map(|x| x.Type.0).collect::<Vec<_>>());
            });
            let mut grouped = Vec::new();
            record_ordered(&[super::super::FULL], &fixture, true, |b| {
                grouped.push(b.iter().map(|x| x.Type.0).collect::<Vec<_>>());
                list.ResourceBarrier(b);
            });
            assert_eq!(old.iter().flatten().collect::<Vec<_>>(), grouped.iter().flatten().collect::<Vec<_>>());
            assert_eq!(old.len(), 5);
            assert_eq!(grouped.len(), 3);
            assert_eq!(grouped[0], [D3D12_RESOURCE_BARRIER_TYPE_UAV.0, D3D12_RESOURCE_BARRIER_TYPE_TRANSITION.0, D3D12_RESOURCE_BARRIER_TYPE_TRANSITION.0]);
            assert_eq!(grouped[1], [D3D12_RESOURCE_BARRIER_TYPE_ALIASING.0]);
            assert_eq!(grouped[2], [D3D12_RESOURCE_BARRIER_TYPE_TRANSITION.0]);
            list.CopyResource(&placed, &src);
            record(&list, &[], &[barrier(&placed, 8, 0)]);
            let tex_old_upload=make(&tex_buffer_desc,D3D12_HEAP_TYPE_UPLOAD,D3D12_RESOURCE_STATE_GENERIC_READ);
            tex_old_upload.Map(0,None,Some(&mut ptr)).unwrap();
            std::ptr::write_bytes(ptr.cast::<u8>(),0x39,ROW_PITCH*ROWS);
            tex_old_upload.Unmap(0,None);
            // Actual earlier copy into mip 0 of the destination. The
            // explicit same-layout copy-write dependency must not vanish.
            list.CopyTextureRegion(&tex_part(&dst),0,0,0,&tex_rows(&tex_old_upload),None);
            let ordered=Texture{sync:[super::super::SYNC_COPY;2],access:[super::super::ACCESS_COPY_DEST;2],
                sub:[0,0,0,0,0,0],..barrier(&dst,8,8)};
            for batched in [false,true] {
                let mut transitions=Vec::new();
                record_ordered(&[],&[ordered],batched,|b|{
                    for entry in b {
                        assert_eq!(entry.Type,D3D12_RESOURCE_BARRIER_TYPE_TRANSITION);
                        let t=&entry.Anonymous.Transition;
                        transitions.push((t.Subresource,t.StateBefore,t.StateAfter));
                    }
                    if batched {list.ResourceBarrier(b);}
                });
                assert_eq!(transitions,vec![
                    (0,D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_COMMON),
                    (0,D3D12_RESOURCE_STATE_COMMON,D3D12_RESOURCE_STATE_COPY_DEST),
                ]);
            }
            list.CopyResource(&dst, &src);
            record(&list, &[], &[barrier(&src, 7, 0), barrier(&dst, 8, 1)]);
            list.CopyTextureRegion(&tex_rows(&tex_back), 0, 0, 0, &tex_part(&dst), None);
            record(&list, &[], &[barrier(&dst, 1, 0)]);
            // Actual two separate native title recordings: positive prior
            // transition into COPY_DEST on this exclusive committed texture,
            // then a dual-UNDEFINED memory-only dependency over mip 0.
            // The dependency changes no title published layout.
            let probe=make(&texture_desc,D3D12_HEAP_TYPE_DEFAULT,D3D12_RESOURCE_STATE_COMMON);
            let probe_back=make(&tex_buffer_desc,D3D12_HEAP_TYPE_READBACK,D3D12_RESOURCE_STATE_COPY_DEST);
            let owner=std::sync::Arc::new(crate::resource::HostTexture::new_committed_for_test(probe.clone(),0));
            let mut proofs=super::super::LegacyCopyProofs::default();
            let mut first=super::super::Read::default();first.copies.push(owner.clone());
            first.textures.push(barrier(&probe,0,8));first.says.push((0,true));first.legacy_raw_valid.push(true);
            assert!(first.legacy_copy_order(&mut proofs).is_empty());
            record_ordered(&[],&first.textures,true,|b|list.ResourceBarrier(b));
            list.CopyTextureRegion(&tex_part(&probe),0,0,0,&tex_rows(&tex_old_upload),None);
            let mut second=super::super::Read::default();second.copies.push(owner.clone());
            second.textures.push(Texture{sync:[super::super::SYNC_COPY;2],access:[super::super::ACCESS_COPY_DEST;2],
                sub:[0,0,0,0,0,0],..barrier(&probe,LAYOUT_UNDEFINED,LAYOUT_UNDEFINED)});
            second.says.push((0,true));second.legacy_raw_valid.push(true);
            let orders=second.legacy_copy_order(&mut proofs);assert_eq!(orders,vec![(0,8)]);
            let mut published=Vec::new();assert!(!second.publish_layouts(|at,sub,layout,write|published.push((at,sub,layout,write))));
            assert_eq!(published,vec![(0,[0,0,0,0,0,0],None,true)]);
            for (i,l) in orders {second.textures[i].layout=[l;2];}
            record_ordered(&[],&second.textures,true,|entries|{
                assert_eq!(entries.len(),2);
                let a=&entries[0].Anonymous.Transition;let b=&entries[1].Anonymous.Transition;
                assert_eq!((a.Subresource,a.StateBefore,a.StateAfter),(0,D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_COMMON));
                assert_eq!((b.Subresource,b.StateBefore,b.StateAfter),(0,D3D12_RESOURCE_STATE_COMMON,D3D12_RESOURCE_STATE_COPY_DEST));
                list.ResourceBarrier(entries);
            });
            list.CopyTextureRegion(&tex_part(&probe),0,0,0,&tex_rows(&tex_upload),None);
            record(&list,&[],&[barrier(&probe,8,1)]);
            list.CopyTextureRegion(&tex_rows(&probe_back),0,0,0,&tex_part(&probe),None);
            record(&list,&[],&[barrier(&probe,1,0)]);
            // Two transitions of the same resource in one array must be
            // consumed in supplied order, not combined or re-ordered.
            record_ordered(&[], &[barrier(&dst, 0, 8), barrier(&dst, 8, 0)], true, |b| {
                assert_eq!(b.len(), 2);
                list.ResourceBarrier(b);
            });
            list.Close().unwrap();
            // This is the actual readback helper on a separate tail list.
            // The preceding list finishes both title buffers in COMMON.
            // Duplicate sources must not produce duplicate transitions.
            let tail_alloc: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
            let tail: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &tail_alloc, None).unwrap();
            let readback_desc = D3D12_RESOURCE_DESC { Width: 768, ..buffer_desc };
            let tail_back = make(&readback_desc, D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST);
            around_readback_sources(&tail, [&card, &scratch, &card].into_iter(), || {
                tail.CopyBufferRegion(&tail_back, 0, &card, 0, 256);
                tail.CopyBufferRegion(&tail_back, 256, &scratch, 0, 256);
                tail.CopyBufferRegion(&tail_back, 512, &card, 0, 256);
            });
            tail.Close().unwrap();
            let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
            let cmd: ID3D12CommandList = list.cast().unwrap();
            let tail_cmd: ID3D12CommandList = tail.cast().unwrap();
            queue.ExecuteCommandLists(&[Some(cmd), Some(tail_cmd)]);
            queue.Signal(&fence, 1).unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while fence.GetCompletedValue() < 1 {
                device.GetDeviceRemovedReason().unwrap();
                assert!(std::time::Instant::now() < deadline);
                std::thread::yield_now();
            }
            device.GetDeviceRemovedReason().unwrap();
            ptr = std::ptr::null_mut();
            back.Map(0, None, Some(&mut ptr)).unwrap();
            assert_eq!(std::slice::from_raw_parts(ptr.cast::<u8>(), 256), &[0x5a; 256]);
            back.Unmap(0, None);
            ptr = std::ptr::null_mut();
            tail_back.Map(0, None, Some(&mut ptr)).unwrap();
            for (i, value) in [0x5a, 0xa6, 0x5a].into_iter().enumerate() {
                assert_eq!(std::slice::from_raw_parts(ptr.cast::<u8>().add(i * 256), 256), &[value; 256]);
            }
            tail_back.Unmap(0, None);
            ptr = std::ptr::null_mut();
            tex_back.Map(0, None, Some(&mut ptr)).unwrap();
            for y in 0..ROWS {
                let bytes = std::slice::from_raw_parts(ptr.cast::<u8>().add(y * ROW_PITCH), ROW_BYTES);
                assert_eq!(bytes, &[(0x72+y) as u8; ROW_BYTES], "row {y} after batched texture transition and copy");
            }
            tex_back.Unmap(0, None);
            probe_back.Map(0,None,Some(&mut ptr)).unwrap();
            for y in 0..ROWS {
                let bytes=std::slice::from_raw_parts(ptr.cast::<u8>().add(y*ROW_PITCH),ROW_BYTES);
                assert_eq!(bytes,&[(0x72+y) as u8;ROW_BYTES],"row {y} after proved memory-only copy order");
            }
            probe_back.Unmap(0,None);
            if let Ok(info) = device.cast::<ID3D12InfoQueue>() {
                for i in 0..info.GetNumStoredMessages() {
                    let mut size = 0;
                    if info.GetMessage(i, None, &mut size).is_err() || size == 0 { continue; }
                    let mut storage = vec![0u64; size.div_ceil(8)];
                    let message = storage.as_mut_ptr().cast::<D3D12_MESSAGE>();
                    info.GetMessage(i, Some(message), &mut size).unwrap();
                    let message = &*message;
                    let body = std::slice::from_raw_parts(message.pDescription, message.DescriptionByteLength);
                    assert!(message.Severity.0 > D3D12_MESSAGE_SEVERITY_ERROR.0, "{}", String::from_utf8_lossy(body));
                }
            }
        }
    }

    #[test]
    fn scoped_uav_run_keeps_ordering_boundaries_and_full_table_conservative() {
        assert!(!scoped_uav_enabled_for(None));assert!(scoped_uav_enabled_for(Some("1")));
        let sync=[super::super::SYNC_COMPUTE_SHADING;2];
        let access=[super::super::ACCESS_UNORDERED_ACCESS;2];
        assert!(explicit_uav_order(sync,access,0));
        assert!(!explicit_uav_order([super::super::SYNC_COPY;2],access,0));
        assert!(!explicit_uav_order([sync[0]|super::super::SYNC_SPLIT,sync[1]],access,0));
        assert!(!explicit_uav_order(sync,[access[0],0],0));
        assert!(!explicit_uav_order(sync,access,1));
        let mut run=UavRun::default();assert!(run.needed(Some(1)));assert!(!run.needed(Some(1)));
        assert!(run.needed(Some(2)));assert!(run.needed(None));assert!(!run.needed(Some(3)));
        run.reset();assert!(run.needed(Some(1)));assert!(run.needed(Some(2)));run.reset();
        for i in 1..=UAV_RUN_MAX {assert!(run.needed(Some(i)));}
        assert!(run.needed(Some(99)));assert!(run.needed(Some(99)));
    }

    #[test]
    fn ordered_batches_preserve_every_entry_and_isolate_alias_boundaries() {
        let run = |enabled| {
            let mut out = Vec::<Vec<u32>>::new();
            let mut batch = OrderedBatch::new(enabled);
            let mut emit = |v: &[u32]| out.push(v.to_vec());
            batch.add([1, 2], false, &mut emit);
            batch.add([3], false, &mut emit);
            batch.add([4], true, &mut emit);
            batch.add([], false, &mut emit);
            batch.add(5..5 + LEGACY_BATCH_LIMIT as u32 + 3, false, &mut emit);
            batch.add([999], true, &mut emit);
            batch.add([1000, 1001], false, &mut emit);
            batch.flush(&mut emit);
            out
        };
        let old = run(false);
        let new = run(true);
        assert_eq!(old.iter().flatten().collect::<Vec<_>>(), new.iter().flatten().collect::<Vec<_>>());
        assert_eq!(new[0], [1, 2, 3]);
        assert_eq!(new[1], [4]);
        assert_eq!(new[2].len(), LEGACY_BATCH_LIMIT);
        assert_eq!(new[3].len(), 3);
        assert_eq!(new[4], [999]);
        assert_eq!(new[5], [1000, 1001]);
        assert_eq!(old[0], [1, 2]);
        assert_eq!(old[1], [3]);
        assert_eq!(old[2], [4]);
        assert!(batch_enabled_for(None));
        assert!(!batch_enabled_for(Some(" off ")));
    }

    #[test]
    fn legacy_global_only_fast_path_still_records_one_uav_barrier() {
        for enabled in [false, true] {
            let mut calls = 0;
            record_ordered(&[], &[], enabled, |_| panic!("empty record must not emit"));
            record_ordered(&[super::super::FULL, super::super::FULL], &[], enabled, |barriers| {
                calls += 1;
                assert_eq!(barriers.len(), 1);
                assert_eq!(barriers[0].Type, D3D12_RESOURCE_BARRIER_TYPE_UAV);
            });
            assert_eq!(calls, 1);
        }
    }

    #[test]
    fn ordered_batches_deterministic_mixed_sequence_parity() {
        let mut seed = 0x5311_075au32;
        let mut next = || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); seed };
        for _ in 0..500 {
            let mut input = Vec::new();
            let mut next_entry = 0u32;
            let mut isolated_entries = std::collections::BTreeSet::new();
            for _ in 0..(next() % 90 + 1) {
                let alone = next() % 7 == 0;
                let len = if alone { 1 } else { next() % 10 };
                let entries: Vec<_> = (next_entry..next_entry+len).collect();
                if alone { isolated_entries.insert(next_entry); }
                next_entry += len;
                input.push((alone, entries));
            }
            let mut batch = OrderedBatch::new(true);
            let mut out = Vec::<Vec<u32>>::new();
            let mut emit = |b: &[u32]| out.push(b.to_vec());
            for (alone, entries) in input { batch.add(entries, alone, &mut emit); }
            batch.flush(&mut emit);
            assert!(out.iter().all(|chunk| !chunk.is_empty() && chunk.len() <= LEGACY_BATCH_LIMIT));
            for chunk in &out {
                if chunk.iter().any(|x| isolated_entries.contains(x)) { assert_eq!(chunk.len(), 1); }
            }
            assert!(out.into_iter().flatten().eq(0..next_entry));
        }
    }

    #[test]
    fn explicit_copy_write_order_is_narrow() {
        use super::super::{ACCESS_COPY_DEST,ACCESS_COPY_SOURCE,SYNC_COPY,SYNC_ALL,SYNC_NONE,SYNC_SPLIT};
        assert!(explicit_copy_write_order([SYNC_COPY;2],[ACCESS_COPY_DEST;2],0));
        assert!(explicit_copy_write_order([SYNC_ALL,SYNC_COPY],[ACCESS_COPY_DEST;2],0));
        assert!(!explicit_copy_write_order([SYNC_NONE,SYNC_COPY],[ACCESS_COPY_DEST;2],0));
        assert!(!explicit_copy_write_order([SYNC_COPY,SYNC_SPLIT],[ACCESS_COPY_DEST;2],0));
        assert!(!explicit_copy_write_order([SYNC_COPY;2],[ACCESS_COPY_SOURCE,ACCESS_COPY_DEST],0));
        assert!(!explicit_copy_write_order([SYNC_COPY;2],[0;2],0));
        assert!(!explicit_copy_write_order([SYNC_COPY;2],[ACCESS_COPY_DEST;2],1));
    }

    #[test]
    fn legacy_layouts_and_ranges() {
        assert_eq!(state(0, 0), D3D12_RESOURCE_STATE_COMMON);
        assert_eq!(state(31, 0), D3D12_RESOURCE_STATE_COMMON);
        assert_eq!(state(u32::MAX, 0), D3D12_RESOURCE_STATE_COMMON);
        assert_eq!(state(2, 1), D3D12_RESOURCE_STATE_RENDER_TARGET);
        assert_eq!(state(20, 4), D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        assert_eq!(state(8, 0), D3D12_RESOURCE_STATE_COPY_DEST);
        assert_eq!(state(22, 0), D3D12_RESOURCE_STATE_COPY_SOURCE);
        assert_eq!(state(19, 2).0, 0x8e0);
        assert_eq!(state(19, 8).0, 0x800);
        assert_eq!(subresources([u32::MAX, 0, 0, 0, 0, 0], [4, 3, 2]).as_slice(), &[u32::MAX]);
        assert_eq!(subresources([1, 2, 1, 2, 1, 1], [4, 3, 2]).as_slice(), &[17, 18, 21, 22]);
        assert!(!subresources([1, 2, 1, 2, 1, 1], [4, 3, 2]).spilled());
        let large = subresources([0, 4, 0, 3, 0, 2], [4, 3, 2]);
        assert!(large.into_iter().eq(0..24));
        assert!(subresources([24, 0, 0, 0, 0, 0], [4, 3, 2]).is_empty());
        assert_eq!(buffer_state(Who::RootUav, false), D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        assert_eq!(buffer_state(Who::CopyDest, false), D3D12_RESOURCE_STATE_COPY_DEST);
        assert_eq!(buffer_state(Who::Indirect, false), D3D12_RESOURCE_STATE_GENERIC_READ);
    }

    #[test]
    fn legacy_warp_alias_texture_states_close_and_execute_direct_and_compute() {
        // Enabling the debug layer after any device exists removes that device.
        // Keep WARP and its debug-interface initialization outside the shared test process.
        if crate::descriptor::stage::run_isolated("barriers::legacy::tests::legacy_warp_alias_texture_states_close_and_execute_direct_and_compute") {
            return;
        }
        use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};
        let device = warp_device();
        for compute in [false, true] {
            unsafe {
                let kind = if compute {
                    D3D12_COMMAND_LIST_TYPE_COMPUTE
                } else {
                    D3D12_COMMAND_LIST_TYPE_DIRECT
                };
                let queue: ID3D12CommandQueue = device
                    .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: kind, ..Default::default() })
                    .unwrap();
                let alloc: ID3D12CommandAllocator = device.CreateCommandAllocator(kind).unwrap();
                let list: ID3D12GraphicsCommandList = device
                    .CreateCommandList(0, kind, &alloc, None)
                    .unwrap();
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                    Width: 32,
                    Height: 32,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    ..Default::default()
                };
                let heap = D3D12_HEAP_PROPERTIES {
                    Type: D3D12_HEAP_TYPE_DEFAULT,
                    CreationNodeMask: 1,
                    VisibleNodeMask: 1,
                    ..Default::default()
                };
                let make = |state| {
                    let mut resource: Option<ID3D12Resource> = None;
                    device
                        .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut resource)
                        .unwrap();
                    resource.unwrap()
                };
                let from = make(D3D12_RESOURCE_STATE_COMMON);
                let to = make(D3D12_RESOURCE_STATE_COMMON);
                let shader_read = if compute {
                    D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE
                } else {
                    D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE | D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE
                };
                let mut tracked = Buffers::default();
                list.ResourceBarrier(&[crate::host::transition(
                    &from,
                    D3D12_RESOURCE_STATE_COMMON,
                    D3D12_RESOURCE_STATE_COPY_SOURCE,
                )]);
                for _ in 0..2 {
                    assert!(tracked.use_resource(&list, &to, D3D12_RESOURCE_STATE_COPY_DEST));
                    if compute {
                        let dst = D3D12_TEXTURE_COPY_LOCATION {
                            pResource: std::mem::transmute_copy(&to),
                            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
                        };
                        let src = D3D12_TEXTURE_COPY_LOCATION {
                            pResource: std::mem::transmute_copy(&from),
                            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
                        };
                        list.CopyTextureRegion(&dst, 0, 0, 0, &src, None);
                    } else {
                        list.CopyResource(&to, &from);
                    }
                    assert!(tracked.use_resource(&list, &to, shader_read));
                }
                assert!(!tracked.use_resource(&list, &to, shader_read));
                tracked.finish(&list);
                assert!(tracked.resources.is_empty() && tracked.states.is_empty());
                // After finish the alias target is back in COMMON; a fresh use
                // starts with COMMON -> COPY_DEST (validated by the debug layer).
                assert!(tracked.use_resource(&list, &to, D3D12_RESOURCE_STATE_COPY_DEST));
                tracked.finish(&list);
                list.Close().unwrap();
                let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
                let cmd: ID3D12CommandList = list.cast().unwrap();
                queue.ExecuteCommandLists(&[Some(cmd)]);
                queue.Signal(&fence, 1).unwrap();
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
                while fence.GetCompletedValue() < 1 {
                    device.GetDeviceRemovedReason().unwrap();
                    assert!(std::time::Instant::now() < deadline);
                    std::thread::yield_now();
                }
                device.GetDeviceRemovedReason().unwrap();
                if let Ok(info) = device.cast::<ID3D12InfoQueue>() {
                    for i in 0..info.GetNumStoredMessages() {
                        let mut size = 0;
                        if info.GetMessage(i, None, &mut size).is_err() || size == 0 {
                            continue;
                        }
                        let mut storage = vec![0u64; size.div_ceil(8)];
                        let message = storage.as_mut_ptr().cast::<D3D12_MESSAGE>();
                        info.GetMessage(i, Some(message), &mut size).unwrap();
                        let message = &*message;
                        let body =
                            std::slice::from_raw_parts(message.pDescription, message.DescriptionByteLength);
                        assert!(
                            message.Severity.0 > D3D12_MESSAGE_SEVERITY_ERROR.0,
                            "compute={compute}: {}",
                            String::from_utf8_lossy(body)
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn compat_legacy_compute_buffer_read_states_are_legal() {
    let read = buffer_state(Who::Indirect, true);
    assert_eq!(read, D3D12_RESOURCE_STATE_VERTEX_AND_CONSTANT_BUFFER
        | D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE
        | D3D12_RESOURCE_STATE_INDIRECT_ARGUMENT
        | D3D12_RESOURCE_STATE_COPY_SOURCE);
    assert_eq!(buffer_state(Who::RootUav, true), D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    assert_eq!(buffer_state(Who::CopyDest, true), D3D12_RESOURCE_STATE_COPY_DEST);
}

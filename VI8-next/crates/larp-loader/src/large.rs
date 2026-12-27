//! VI8: the title's code in 2 MB pages.
//!
//! The console gives a title 2 MB pages; the Windows loader maps an image in pages of
//! 4 KB. The title has some 165 MB of code and its workers jump all over it, so the
//! processor looks up addresses all the time (its table holds 1536 of them: 6 MB of small
//! pages, 3 GB of large ones). Windows has no large pages for an image, only for private
//! memory. So, before any title code runs, the image is copied, its mapping taken away
//! and private memory put at the same addresses: large pages where 2 MB hold nothing but
//! code, small ones with their old protection elsewhere. The loader keeps the module by
//! its addresses (unwind tables, thread storage, exports), and those stay.
//!
//! It needs the right to lock pages in memory (Windows gives large pages to accounts that
//! have it). Without the right, or without enough whole 2 MB pieces of free memory, the
//! image stays as it is.

use std::ffi::c_void;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_INVALID_PARAMETER, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, FlushInstructionCache, GetThreadContext};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::Threading::*;

const LARGE: usize = 2 << 20;

/// Memory with one protection, as Windows tells of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Region {
    start: usize,
    end: usize,
    protect: u32,
}

/// What memory holds, as far as it matters for the pages it can lie in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Code,
    Data,
    /// Without access (the old places of arrays the hooks moved), or data when only code is to be large.
    Other,
}

/// What is put in the image's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Piece {
    start: usize,
    end: usize,
    /// In large pages, with the one protection these take for good; else in small ones.
    large: Option<u32>,
}

fn is_code(protect: u32) -> bool {
    protect & (PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY) != 0
}

/// Private memory has no copy on write: it is a copy already.
fn private(protect: u32) -> u32 {
    match protect {
        PAGE_WRITECOPY => PAGE_READWRITE,
        PAGE_EXECUTE_WRITECOPY => PAGE_EXECUTE_READWRITE,
        other => other,
    }
}

/// The image in pieces, in order: whole 2 MB with nothing but code in them are large, and with
/// `data` those with nothing but data. Code stays writable, as a hook placed while the title runs asks
/// for just that; the title's constants become writable, too, as they lie beside its variables.
fn pieces(regions: &[Region], data: bool) -> Vec<Piece> {
    let kind = |r: &Region| match r.protect {
        p if is_code(p) => Kind::Code,
        PAGE_NOACCESS => Kind::Other,
        _ if data => Kind::Data,
        _ => Kind::Other,
    };
    let (Some(first), Some(last)) = (regions.first(), regions.last()) else { return Vec::new() };
    let mut out: Vec<Piece> = Vec::new();
    let mut add = |start: usize, end: usize, large: Option<u32>| {
        if start < end {
            match out.last_mut() {
                Some(p) if p.large == large && p.end == start => p.end = end,
                _ => out.push(Piece { start, end, large }),
            }
        }
    };
    let mut at = first.start;
    for run in regions.chunk_by(|a, b| kind(a) == kind(b)) {
        let (from, to) = (run[0].start, run[run.len() - 1].end);
        let (a, b) = (from.next_multiple_of(LARGE), to / LARGE * LARGE);
        let protect = match kind(&run[0]) {
            Kind::Code => PAGE_EXECUTE_READWRITE,
            Kind::Data => PAGE_READWRITE,
            Kind::Other => continue,
        };
        if a < b {
            add(at, a, None);
            add(a, b, Some(protect));
            at = b;
        }
    }
    add(at, last.end, None);
    out
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn OpenProcessToken(process: HANDLE, access: u32, token: *mut HANDLE) -> i32;
    fn LookupPrivilegeValueW(system: *const u16, name: *const u16, luid: *mut [u32; 2]) -> i32;
    fn AdjustTokenPrivileges(
        token: HANDLE, disable_all: i32, new: *const [u32; 4], length: u32, before: *mut c_void, returned: *mut u32,
    ) -> i32;
}

/// Turns on the right to large pages, if the account has it.
pub fn may_use_large_pages() -> bool {
    static MAY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *MAY.get_or_init(|| {
        const ADJUST_AND_QUERY: u32 = 0x28;
        const ENABLED: u32 = 2;
        let name: Vec<u16> = "SeLockMemoryPrivilege\0".encode_utf16().collect();
        let (mut token, mut luid) = (std::ptr::null_mut(), [0u32; 2]);
        // SAFETY: this process's token; every pointer is to a live local of the size the call takes
        // (TOKEN_PRIVILEGES with one entry is four dwords).
        unsafe {
            if OpenProcessToken(GetCurrentProcess(), ADJUST_AND_QUERY, &mut token) == 0 {
                return false;
            }
            let ok = LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &mut luid) != 0
                && AdjustTokenPrivileges(token, 0, &[1, luid[0], luid[1], ENABLED], 0, std::ptr::null_mut(), std::ptr::null_mut()) != 0
                // It succeeds, too, when the account does not have the right.
                && GetLastError() == 0;
            CloseHandle(token);
            ok
        }
    })
}

/// The whole mapping at `base`: to the image's size and on, as Windows 11 puts a page of
/// functions of its own (for guarded calls) behind an image that asks for them.
fn regions(base: usize, size: usize) -> Result<Vec<Region>, String> {
    let mut out: Vec<Region> = Vec::new();
    let mut at = base;
    loop {
        let mut info = MEMORY_BASIC_INFORMATION::default();
        // SAFETY: `info` is a live out-pointer.
        if unsafe { VirtualQuery(at as *const c_void, &mut info, size_of_val(&info)) } == 0 {
            return Err(format!("the image cannot be queried at {at:#x}"));
        }
        if at >= base + size && (info.AllocationBase as usize != base || info.State != MEM_COMMIT) {
            return Ok(out);
        }
        // Without access lie the old places of arrays the hooks moved (`crate::relocate`): they
        // come over as they are.
        let plain = PAGE_NOACCESS | PAGE_READONLY | PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;
        if info.AllocationBase as usize != base || info.State != MEM_COMMIT || info.Protect & plain == 0 || info.Protect & !plain != 0 {
            return Err(format!("not plain memory of the image at {at:#x} (state {:#x}, protection {:#x})", info.State, info.Protect));
        }
        let end = info.BaseAddress as usize + info.RegionSize;
        out.push(Region { start: at, end, protect: info.Protect });
        at = end;
    }
}

/// The process's other threads, standing still until this is dropped, and whether that is all of them.
struct Still(Vec<HANDLE>, bool);

impl Still {
    fn all_others() -> Self {
        let mut threads = Vec::new();
        let mut all = false;
        // SAFETY: a snapshot of ours, a live entry with its size set, thread handles of ours.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            if snapshot != INVALID_HANDLE_VALUE {
                all = true;
                let mut one = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
                let mut more = Thread32First(snapshot, &mut one);
                while more != 0 {
                    if one.th32OwnerProcessID == GetCurrentProcessId() && one.th32ThreadID != GetCurrentThreadId() {
                        let thread = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_SYNCHRONIZE, 0, one.th32ThreadID);
                        if !thread.is_null() {
                            threads.push(thread);
                        } else if GetLastError() != ERROR_INVALID_PARAMETER {
                            // (That one says it has ended since.)
                            all = false;
                        }
                    }
                    more = Thread32Next(snapshot, &mut one);
                }
                CloseHandle(snapshot);
            }
            // From here to the drop nothing may take memory from the heap: a thread may hold its lock.
            threads.retain(|&t| {
                let stands = SuspendThread(t) != u32::MAX;
                if !stands {
                    // One that has ended does no harm.
                    all &= WaitForSingleObject(t, 0) == WAIT_OBJECT_0;
                    CloseHandle(t);
                }
                stands
            });
            #[repr(align(16))]
            struct Aligned(CONTEXT);
            let mut context = Aligned(std::mem::zeroed());
            context.0.ContextFlags = 0x10_0001; // CONTEXT_CONTROL
            for &t in &threads {
                // It answers only once the thread stands.
                all &= GetThreadContext(t, &mut context.0) != 0;
            }
        }
        Still(threads, all)
    }
}

impl Drop for Still {
    fn drop(&mut self) {
        for &t in &self.0 {
            // SAFETY: handles of ours to threads we stopped.
            unsafe {
                ResumeThread(t);
                CloseHandle(t);
            }
        }
    }
}

/// Puts private memory in the place of the image of `size` bytes at `base`, its code (and its data,
/// with `data`) in large pages. Returns the megabytes of large pages; on an error the image is as it was.
///
/// # Safety
/// `base` is a module the loader mapped, of `size` bytes; no thread runs code in it. No
/// other view of the image is relied on.
pub unsafe fn code_in_large_pages(base: usize, size: usize, data: bool) -> Result<usize, String> {
    if !may_use_large_pages() {
        return Err("this account may not lock pages in memory".into());
    }
    let regions = regions(base, size)?;
    let pieces = pieces(&regions, data);
    let end = regions.last().map_or(base, |r| r.end);
    let large: usize = pieces.iter().filter(|p| p.large.is_some()).map(|p| p.end - p.start).sum();
    if large == 0 {
        return Err("no 2 MB of it are all code".into());
    }
    let last_error = || std::io::Error::last_os_error();
    // SAFETY: memory of our own, sized here; the image by contract; the other threads stand
    // while its addresses hold nothing.
    unsafe {
        let copy = VirtualAlloc(std::ptr::null(), end - base, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE).cast::<u8>();
        if copy.is_null() {
            return Err(format!("no memory for a copy: {}", last_error()));
        }
        // That there are so many large pages is known before anything is taken away.
        let probe = VirtualAlloc(std::ptr::null(), large, MEM_RESERVE | MEM_COMMIT | MEM_LARGE_PAGES, PAGE_READWRITE);
        if probe.is_null() {
            let error = last_error();
            VirtualFree(copy.cast(), 0, MEM_RELEASE);
            return Err(format!("no {} MB of large pages: {error}", large >> 20));
        }
        // The page tables of the copy are filled here, not while the others wait.
        let take = || {
            for r in regions.iter().filter(|r| r.protect != PAGE_NOACCESS) {
                std::ptr::copy_nonoverlapping(r.start as *const u8, copy.add(r.start - base), r.end - r.start);
            }
        };
        take();
        VirtualFree(probe, 0, MEM_RELEASE);
        let process = GetCurrentProcess();
        let mut lost = 0;
        {
            let still = Still::all_others();
            // What they wrote meanwhile (the image's data).
            take();
            // Nothing is taken away while a thread may still run in it.
            if !still.1 || UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: base as *mut c_void }) == 0 {
                lost = usize::MAX;
            } else {
                let held = VirtualAlloc2(
                    process, base as *const c_void, end - base, MEM_RESERVE | MEM_RESERVE_PLACEHOLDER, PAGE_NOACCESS, std::ptr::null_mut(), 0,
                );
                if held.is_null() {
                    // Nothing can go on without the image, and nothing may be said from here.
                    std::process::abort();
                }
                for p in &pieces {
                    let (at, len) = (p.start as *mut c_void, p.end - p.start);
                    if len != end - base && p.end != end {
                        VirtualFree(at, len, MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER);
                    }
                    let kind = MEM_RESERVE | MEM_COMMIT | MEM_REPLACE_PLACEHOLDER;
                    let protect = p.large.unwrap_or(PAGE_EXECUTE_READWRITE);
                    let put = |kind: u32| VirtualAlloc2(process, at, len, kind, protect, std::ptr::null_mut(), 0);
                    let mut new = if p.large.is_some() { put(kind | MEM_LARGE_PAGES) } else { std::ptr::null_mut() };
                    if new.is_null() {
                        lost += if p.large.is_some() { len } else { 0 };
                        new = put(kind);
                    }
                    if new.is_null() {
                        std::process::abort();
                    }
                    std::ptr::copy_nonoverlapping(copy.add(p.start - base), new.cast(), len);
                }
                for r in &regions {
                    for p in pieces.iter().filter(|p| p.large.is_none()) {
                        let (from, to) = (r.start.max(p.start), r.end.min(p.end));
                        if from < to {
                            VirtualProtect(from as *const c_void, to - from, private(r.protect), &mut 0);
                        }
                    }
                }
                FlushInstructionCache(process, base as *const c_void, end - base);
            }
        }
        let error = last_error();
        VirtualFree(copy.cast(), 0, MEM_RELEASE);
        match lost {
            usize::MAX => Err(format!("a thread does not stand still, or the image cannot be unmapped: {error}")),
            lost => Ok((large - lost) >> 20),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RX: u32 = PAGE_EXECUTE_READ;

    fn region(from: usize, to: usize, protect: u32) -> Region {
        Region { start: from << 20, end: to << 20, protect }
    }

    #[test]
    fn only_whole_two_megabytes_of_code_are_large() {
        let image = [
            region(1, 2, PAGE_READONLY), region(2, 3, RX), region(3, 5, PAGE_EXECUTE_WRITECOPY), region(5, 9, RX),
            region(9, 12, PAGE_READONLY), region(12, 13, PAGE_NOACCESS), region(13, 20, PAGE_WRITECOPY),
        ];
        let mb = |p: &Piece| (p.start >> 20, p.end >> 20, p.large);
        let (code, data) = (Some(PAGE_EXECUTE_READWRITE), Some(PAGE_READWRITE));
        assert_eq!(pieces(&image, false).iter().map(mb).collect::<Vec<_>>(), [(1, 2, None), (2, 8, code), (8, 20, None)]);
        assert_eq!(
            pieces(&image, true).iter().map(mb).collect::<Vec<_>>(),
            [(1, 2, None), (2, 8, code), (8, 10, None), (10, 12, data), (12, 14, None), (14, 20, data)]
        );
        assert!(pieces(&[region(1, 3, RX)], true).iter().all(|p| p.large.is_none()), "1 to 3 has no whole two at a border");
        assert!(pieces(&[], true).is_empty());
    }

    /// A DLL of Windows' own that nothing here uses, replaced under its functions: they, their
    /// unwind tables and the loader's knowledge of it work on.
    #[test]
    fn a_module_works_on_after_the_change() {
        use windows_sys::Win32::System::Diagnostics::Debug::RtlLookupFunctionEntry;
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW};
        type CanUnload = unsafe extern "system" fn() -> i32;
        // One with much code.
        let name: Vec<u16> = "mshtml.dll\0".encode_utf16().collect();
        // SAFETY: a system DLL no other test loads; its function is called with its signature, and
        // nothing runs in it while it is replaced.
        unsafe {
            let module = LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), 0);
            assert!(!module.is_null());
            let base = module as usize;
            let header = base + *((base + 0x3C) as *const u32) as usize;
            let size = *((header + 0x50) as *const u32) as usize;
            let find = || GetProcAddress(module, c"DllCanUnloadNow".as_ptr().cast()).map(|f| f as usize);
            let at = find().unwrap();
            let call = || std::mem::transmute::<usize, CanUnload>(at)();
            let unwind = || {
                let mut image = 0;
                (RtlLookupFunctionEntry(at as u64 + 8, &mut image, std::ptr::null_mut()) as usize, image)
            };
            let sum = || std::slice::from_raw_parts(base as *const u64, 0x1000 / 8).iter().fold(0u64, |a, b| a.rotate_left(5) ^ b);
            let before = (call(), unwind(), sum(), find());
            let changed = code_in_large_pages(base, size, true);
            println!("{changed:?} MB in large pages of {} MB", size >> 20);
            assert_eq!((call(), unwind(), sum(), find()), before);
            if !may_use_large_pages() {
                assert!(changed.is_err());
                return;
            }
            assert!(changed.unwrap() >= 2);
            // A hook placed later asks for one page writable and gives back what it had.
            let mut info = MEMORY_BASIC_INFORMATION::default();
            let code = (base..base + size).step_by(65536).find(|&at| {
                VirtualQuery(at as *const c_void, &mut info, size_of_val(&info)) != 0 && info.Protect == PAGE_EXECUTE_READWRITE
            }).unwrap();
            let mut had = 0;
            assert_ne!(VirtualProtect((code + 4096) as _, 16, PAGE_EXECUTE_READWRITE, &mut had), 0);
            assert_ne!(VirtualProtect((code + 4096) as _, 16, had, &mut had), 0);
        }
    }
}

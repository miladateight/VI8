//! VI8: remembered answers of [`super::XMemVirtualQuery`].
//!
//! `VirtualQuery` walks every page of the region from the address it is asked
//! about to the region's end, milliseconds in the title's large heaps, and
//! the title's builder of ray tracing structures asks on its render workers
//! all through a frame, mostly about the same few regions. A thread keeps the
//! last answers. One is given again only for a page inside its region that the
//! system says is mapped in now ([`present`], which looks at that one page),
//! and only for [`KEPT`]: a page that was freed or decommitted is asked about
//! anew, and a region's end is never older than that.
//!
//! `LARP_XMEM_QUERY_CACHE=0` asks Windows every time, as before.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, VirtualQuery};
use windows_sys::Win32::System::ProcessStatus::{K32QueryWorkingSetEx, PSAPI_WORKING_SET_EX_INFORMATION};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

const PAGE: usize = 0x1000;
const SLOTS: usize = 8;
const KEPT: Duration = Duration::from_millis(100);

/// Questions asked, and those Windows had to answer.
static ASKED: AtomicU64 = AtomicU64::new(0);
static WALKED: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy)]
struct Answer {
    start: usize,
    end: usize,
    allocation: usize,
    allocation_protect: u32,
    partition: u16,
    protect: u32,
    kind: u32,
    at: Instant,
}

thread_local! {
    static ANSWERS: Cell<([Option<Answer>; SLOTS], usize)> = const { Cell::new(([None; SLOTS], 0)) };
}

fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_XMEM_QUERY_CACHE").map_or(true, |v| v.trim() != "0")) && larp_core::ab!("xmem")
}

/// Whether the page at `page` is mapped in for this process now: one page
/// table entry is looked at. False for a page not touched yet, too.
fn present(page: usize) -> bool {
    // SAFETY: plain data.
    let mut one: PSAPI_WORKING_SET_EX_INFORMATION = unsafe { std::mem::zeroed() };
    one.VirtualAddress = page as *mut c_void;
    let size = size_of::<PSAPI_WORKING_SET_EX_INFORMATION>() as u32;
    // SAFETY: asks about an address of this process, into a local.
    let known = unsafe { K32QueryWorkingSetEx(GetCurrentProcess(), (&raw mut one).cast(), size) } != 0;
    // SAFETY: the union's plain form; bit 0 is `Valid`.
    known && unsafe { one.VirtualAttributes.Flags } & 1 != 0
}

/// What `VirtualQuery` says of `address` in this process, `None` where it fails.
pub(super) fn query(address: *const c_void) -> Option<MEMORY_BASIC_INFORMATION> {
    let page = address as usize & !(PAGE - 1);
    let on = enabled();
    if on {
        let asked = ASKED.fetch_add(1, Relaxed) + 1;
        if asked >= 1 << 14 && asked.is_power_of_two() {
            tracing::info!(asked, walked = WALKED.load(Relaxed), "VI8: title memory questions");
        }
        let (answers, _) = ANSWERS.get();
        let known = answers.iter().flatten().find(|a| a.start <= page && page < a.end);
        if let Some(a) = known.filter(|a| a.at.elapsed() < KEPT && present(page)) {
            // SAFETY: plain data.
            let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            info.BaseAddress = page as *mut c_void;
            info.AllocationBase = a.allocation as *mut c_void;
            info.AllocationProtect = a.allocation_protect;
            info.PartitionId = a.partition;
            info.RegionSize = a.end - page;
            info.State = MEM_COMMIT;
            info.Protect = a.protect;
            info.Type = a.kind;
            return Some(info);
        }
    }
    // SAFETY: plain data.
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: asks about any address of this process, into a local.
    if unsafe { VirtualQuery(address, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) } == 0 {
        return None;
    }
    if on {
        WALKED.fetch_add(1, Relaxed);
        if info.State == MEM_COMMIT {
            remember(&info);
        }
    }
    Some(info)
}

fn remember(info: &MEMORY_BASIC_INFORMATION) {
    let start = info.BaseAddress as usize;
    let answer = Answer {
        start,
        end: start.saturating_add(info.RegionSize),
        allocation: info.AllocationBase as usize,
        allocation_protect: info.AllocationProtect,
        partition: info.PartitionId,
        protect: info.Protect,
        kind: info.Type,
        at: Instant::now(),
    };
    let (mut answers, next) = ANSWERS.get();
    // An older answer about the same region gives its place up.
    let same = answers.iter().position(|a| a.is_some_and(|a| a.start < answer.end && answer.start < a.end));
    let slot = same.unwrap_or(next % SLOTS);
    if let Some(place) = answers.get_mut(slot) {
        *place = Some(answer);
    }
    ANSWERS.set((answers, if same.is_some() { next } else { (next + 1) % SLOTS }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Memory::{
        MEM_DECOMMIT, MEM_FREE, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
    };

    fn plain(at: usize) -> MEMORY_BASIC_INFORMATION {
        // SAFETY: plain data, filled in by the query.
        unsafe {
            let mut info: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
            assert_ne!(VirtualQuery(at as *const c_void, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()), 0);
            info
        }
    }

    fn same(a: &MEMORY_BASIC_INFORMATION, b: &MEMORY_BASIC_INFORMATION) {
        assert_eq!(
            (a.BaseAddress, a.AllocationBase, a.AllocationProtect, a.PartitionId, a.RegionSize, a.State, a.Protect, a.Type),
            (b.BaseAddress, b.AllocationBase, b.AllocationProtect, b.PartitionId, b.RegionSize, b.State, b.Protect, b.Type)
        );
    }

    #[test]
    fn remembered_answers_equal_windows_and_end_with_the_memory() {
        const LEN: usize = 64 * PAGE;
        // SAFETY: memory of the test's own, written inside its bounds.
        unsafe {
            let base = VirtualAlloc(std::ptr::null(), LEN, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE) as usize;
            assert_ne!(base, 0);
            std::ptr::write_bytes(base as *mut u8, 1, LEN);
            for at in [base, base + 5 * PAGE + 123, base + LEN - 1, base + PAGE] {
                same(&query(at as *const c_void).unwrap(), &plain(at));
            }
            // A page given back is not told from memory, nor is freed memory.
            assert_ne!(VirtualFree((base + 5 * PAGE) as *mut c_void, PAGE, MEM_DECOMMIT), 0);
            let gone = query((base + 5 * PAGE) as *const c_void).unwrap();
            assert_eq!(gone.State, MEM_RESERVE);
            assert_ne!(VirtualFree(base as *mut c_void, 0, MEM_RELEASE), 0);
            assert_eq!(query(base as *const c_void).unwrap().State, MEM_FREE);
        }
    }
}

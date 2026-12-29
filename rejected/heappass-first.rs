//! Trial: the thread that makes the heap's buffer views ready goes first while it does.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// Per arm (0 as usual, 1 first): passes, ns, thread cycles, passes over 8 ms.
static ARMS: [[AtomicU64; 4]; 2] = [const { [const { AtomicU64::new(0) }; 4] }; 2];

fn cycles() -> u64 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut core::ffi::c_void;
        fn QueryThreadCycleTime(thread: *mut core::ffi::c_void, cycles: *mut u64) -> i32;
    }
    let mut n = 0;
    // SAFETY: the thread's own handle and a local.
    unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut n) };
    n
}

pub(crate) struct First {
    before: Option<i32>,
    start: Instant,
    cycles: u64,
}

impl First {
    pub(crate) fn go() -> Self {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, GetThreadPriority, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
        };
        let before = vi8_core::ab!(try "pass-first").then(|| {
            // SAFETY: the thread's own pseudo-handle.
            unsafe {
                let was = GetThreadPriority(GetCurrentThread());
                SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
                was
            }
        });
        Self { before, start: Instant::now(), cycles: cycles() }
    }
}

impl Drop for First {
    fn drop(&mut self) {
        let arm = &ARMS[usize::from(self.before.is_some())];
        let ns = self.start.elapsed().as_nanos() as u64;
        arm[0].fetch_add(1, Relaxed);
        arm[1].fetch_add(ns, Relaxed);
        arm[2].fetch_add(cycles().saturating_sub(self.cycles), Relaxed);
        arm[3].fetch_add(u64::from(ns >= 8_000_000), Relaxed);
        if let Some(was) = self.before {
            use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority};
            // SAFETY: the thread's own pseudo-handle.
            unsafe { SetThreadPriority(GetCurrentThread(), was) };
        }
    }
}

pub(crate) fn line(settle_waits: f64, settle_ms: f64) {
    static SUM: std::sync::Mutex<(Option<Instant>, f64, f64, u32)> = std::sync::Mutex::new((None, 0.0, 0.0, 0));
    let mut sum = SUM.lock().unwrap_or_else(|e| e.into_inner());
    sum.1 += settle_waits;
    sum.2 += settle_ms;
    sum.3 += 1;
    if sum.0.get_or_insert_with(Instant::now).elapsed().as_secs() < 5 {
        return;
    }
    let (_, waits, ms, n) = std::mem::replace(&mut *sum, (Some(Instant::now()), 0.0, 0.0, 0));
    let n = f64::from(n.max(1));
    let [usual, first] = [0, 1].map(|a| {
        let [n, ns, cycles, long] = [0, 1, 2, 3].map(|i| ARMS[a][i].swap(0, Relaxed) as f64);
        let n1 = n.max(1.0);
        format!("passes {n:.0}, {:.2} ms, {:.2} Mcycles, over 8 ms {long:.0}", ns / n1 / 1e6, cycles / n1 / 1e6)
    });
    tracing::info!("VI8 heap pass: as usual {usual}; first {first}; settled a picture {:.2} times, {:.2} ms", waits / n, ms / n);
}

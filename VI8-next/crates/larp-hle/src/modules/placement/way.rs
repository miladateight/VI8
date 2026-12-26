//! VI8: the title's workers make way when they keep the whole PC from the picture.
//!
//! On the console each worker of the title has a processor of its own, and where
//! some of them must meet they wait for each other without giving it back. On six
//! processors those that wait can hold all of them while the one they wait for has
//! none: Windows changes threads of equal priority only every 90 ms or so, and with
//! them the draw translators and the picture stand still. Recorded freezes of 170 to
//! 480 ms show five or six workers at one and the same place, at full load, and
//! nothing else running.
//!
//! So a thread of our own looks after a picture that is late. Workers that were on a
//! processor for the whole of a look, when they hold all but one of them, go below
//! everything else for the next look and have their priority back after it: whoever had
//! no processor gets one. Nothing else about them changes, and on a frame that is in time
//! nothing is done at all.
//!
//! Off (`VI8_ON=make-way`): with it two rounds of three died at the jump to the city, where some
//! four in a hundred did before, at the same place of the title. A worker held up in the middle
//! of its work there seems to be what the title does not survive.

use std::ffi::c_void;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, GetThreadPriority, OpenThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
    THREAD_PRIORITY_IDLE, THREAD_PRIORITY_LOWEST, THREAD_PRIORITY_TIME_CRITICAL, THREAD_QUERY_INFORMATION,
    THREAD_SET_INFORMATION,
};

#[link(name = "kernel32")]
unsafe extern "system" {
    // Not through the crate's bindings: a feature more would give every function of the
    // program another name, and the training data (PGO) would no longer fit.
    fn QueryThreadCycleTime(thread: *mut c_void, cycles: *mut u64) -> i32;
}

/// A picture later than this is looked after.
const LATE: Duration = Duration::from_millis(60);
/// Longer than this is a load screen or a menu.
const LOADING: Duration = Duration::from_millis(1500);
/// One look, and how long those that make way do so.
const LOOK: Duration = Duration::from_millis(4);
/// The same once workers had to make way for this picture: they often meet several times in a row.
const NEXT_LOOK: Duration = Duration::from_millis(1);
/// On a processor for this many hundredths of a look is all of it.
const FULL: u64 = 85;

struct Worker {
    id: u32,
    handle: OwnedHandle,
}

static WORKERS: Mutex<Vec<Worker>> = Mutex::new(Vec::new());

fn workers() -> std::sync::MutexGuard<'static, Vec<Worker>> {
    WORKERS.lock().unwrap_or_else(|e| e.into_inner())
}

/// The calling thread, one the title made, is looked after until the guard is dropped.
/// A thread that ends without coming back here stays in the list and is never busy again.
pub(super) fn enter() -> Option<Entered> {
    if cfg!(test) || !larp_core::ab!(try "make-way") {
        return None;
    }
    static START: Once = Once::new();
    START.call_once(|| {
        let _ = std::thread::Builder::new().name("vi8-make-way".into()).spawn(|| {
            look_after(larp_gpu::since_present, super::effective_frame_threads(), &|| false);
        });
    });
    join()
}

pub(super) struct Entered(u32);

impl Drop for Entered {
    fn drop(&mut self) {
        workers().retain(|w| w.id != self.0);
    }
}

fn join() -> Option<Entered> {
    // SAFETY: plain calls; the handle is owned here alone.
    unsafe {
        let id = GetCurrentThreadId();
        let handle = OpenThread(THREAD_QUERY_INFORMATION | THREAD_SET_INFORMATION, 0, id);
        if handle.is_null() {
            return None;
        }
        let mut all = workers();
        all.retain(|w| w.id != id);
        all.push(Worker { id, handle: OwnedHandle::from_raw_handle(handle) });
        Some(Entered(id))
    }
}

/// Which threads make way: those that were on a processor for all of the look, if they
/// leave no more than one processor of `processors` to everything else.
fn make_way(used: &[u64], look: u64, processors: usize) -> Vec<usize> {
    let full: Vec<usize> = (0..used.len()).filter(|&i| used[i] * 100 >= look * FULL).collect();
    if full.len() + 1 >= processors.max(3) { full } else { Vec::new() }
}

fn cycles(all: &[Worker]) -> Vec<u64> {
    all.iter()
        .map(|w| {
            let mut c = 0;
            // SAFETY: an owned handle and a local.
            unsafe { QueryThreadCycleTime(w.handle.as_raw_handle(), &mut c) };
            c
        })
        .collect()
}

fn look_after(since: impl Fn() -> Option<Duration>, processors: usize, stop: &dyn Fn() -> bool) {
    // SAFETY: the calling thread's own priority. It sleeps nearly always.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
    let (mut late, mut times, mut most) = (None::<Instant>, 0u32, 0usize);
    let (mut frames, mut said) = (0u64, 0u64);
    while !stop() {
        let age = since().unwrap_or(LOADING);
        if age < LATE || age >= LOADING {
            if let Some(from) = late.take().filter(|_| times > 0) {
                frames += 1;
                let ms = from.elapsed().as_millis() as u64;
                // Every one that had long to go, and now and then the sum.
                if ms >= 60 || frames >= said * 2 {
                    said = frames;
                    tracing::info!(looks = times, workers = most, after_ms = ms, frames, "VI8: workers made way for a late picture");
                }
            }
            (times, most) = (0, 0);
            std::thread::sleep(if age < LATE { (LATE - age).max(Duration::from_millis(2)) } else { Duration::from_millis(50) });
            continue;
        }
        late.get_or_insert_with(Instant::now);
        let length = if times == 0 { LOOK } else { NEXT_LOOK };
        let (ids, before): (Vec<u32>, _) = {
            let all = workers();
            (all.iter().map(|w| w.id).collect(), cycles(&all))
        };
        let began = clock();
        std::thread::sleep(length);
        let look = clock().wrapping_sub(began);
        // Held to the end: a thread that ends meanwhile waits those few milliseconds.
        let all = workers();
        if all.len() != ids.len() || all.iter().zip(&ids).any(|(w, id)| w.id != *id) {
            continue;
        }
        let used: Vec<u64> = cycles(&all).iter().zip(&before).map(|(now, then)| now.saturating_sub(*then)).collect();
        let mut lowered = Vec::new();
        for i in make_way(&used, look, processors) {
            let thread = all[i].handle.as_raw_handle();
            // SAFETY: an owned handle.
            unsafe {
                let had = GetThreadPriority(thread);
                if (THREAD_PRIORITY_LOWEST..=THREAD_PRIORITY_HIGHEST).contains(&had) && SetThreadPriority(thread, THREAD_PRIORITY_IDLE) != 0 {
                    lowered.push((thread, had));
                }
            }
        }
        if lowered.is_empty() {
            continue;
        }
        times += 1;
        most = most.max(lowered.len());
        std::thread::sleep(length);
        for (thread, had) in lowered {
            // SAFETY: as above. A priority the title gave meanwhile stays.
            unsafe {
                if GetThreadPriority(thread) == THREAD_PRIORITY_IDLE {
                    SetThreadPriority(thread, had);
                }
            }
        }
    }
}

/// The clock threads' cycles are counted in.
fn clock() -> u64 {
    // SAFETY: reads a counter.
    unsafe { core::arch::x86_64::_rdtsc() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

    #[test]
    fn only_a_full_house_makes_way() {
        let look = 1000;
        // Five of six processors held: all five.
        assert_eq!(make_way(&[1000, 990, 10, 900, 1000, 860], look, 6), [0, 1, 3, 4, 5]);
        // Four leave two to the others.
        assert!(make_way(&[1000, 990, 10, 900, 840, 1000], look, 6).is_empty());
        assert!(make_way(&[], look, 6).is_empty());
        // Never on fewer than two of them.
        assert!(make_way(&[1000], look, 2).is_empty());
    }

    /// The freeze, made by hand: more threads than processors meet again and again and spin
    /// until the last is there. How long a meeting takes at most, with and without.
    /// Takes the PC for some seconds: `cargo test -- --ignored spinners`.
    #[test]
    #[ignore = "holds every processor for some seconds"]
    fn spinners_that_wait_for_one_without_a_processor() {
        let processors = std::thread::available_parallelism().unwrap().get();
        for with in [false, true, false, true, false, true] {
            let threads = processors + 2;
            let (round, here, end) = (AtomicU64::new(0), AtomicUsize::new(0), AtomicBool::new(false));
            let began = Instant::now();
            let last = AtomicU64::new(0);
            let us = || began.elapsed().as_micros() as u64;
            let mut slow = Vec::new();
            std::thread::scope(|s| {
                for _ in 0..threads {
                    s.spawn(|| {
                        let _in = join();
                        while !end.load(Relaxed) {
                            let mine = round.load(Relaxed);
                            if here.fetch_add(1, Relaxed) + 1 == threads {
                                here.store(0, Relaxed);
                                round.fetch_add(1, Relaxed);
                            }
                            while round.load(Relaxed) == mine && !end.load(Relaxed) {
                                std::hint::spin_loop();
                            }
                        }
                    });
                }
                if with {
                    s.spawn(|| look_after(|| Some(Duration::from_micros(us() - last.load(Relaxed))), processors, &|| end.load(Relaxed)));
                }
                // SAFETY: the test's own thread, which must see the end.
                unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
                let mut seen = 0;
                while began.elapsed() < Duration::from_secs(4) {
                    std::thread::sleep(Duration::from_millis(1));
                    let now = round.load(Relaxed);
                    // A picture is ten meetings.
                    if now >= seen + 10 {
                        slow.push(us() - last.load(Relaxed));
                        last.store(us(), Relaxed);
                        seen = now;
                    }
                }
                end.store(true, Relaxed);
                // SAFETY: as above.
                unsafe { SetThreadPriority(GetCurrentThread(), 0) };
            });
            slow.sort_unstable();
            println!(
                "make way {with}: {} pictures, median {} ms, longest {} ms",
                slow.len(),
                slow.get(slow.len() / 2).map_or(0, |v| v / 1000),
                slow.last().map_or(0, |v| v / 1000)
            );
        }
    }
}

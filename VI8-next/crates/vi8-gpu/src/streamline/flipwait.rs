//! VI8: NVIDIA's flip tracker rests while it only waits (`VI8_OFF=flip-rest` lets it spin).
//!
//! DLSS frame generation keeps a thread that watches when pictures reach the display. Between two looks it asks the
//! clock again and again until the time has come: 0.4 of a core, on six cores that are all needed one in fifteen, for
//! some two thousand looks a second that take a hundredth of that. The clock it asks is the runtime library's
//! `_Query_perf_counter`, called through the import table of `sl.dlss_g.dll`. That one place is given a function of
//! ours: on that thread, once it has done nothing but ask for a while, it sleeps for a moment before it answers. Every
//! other thread and every other call gets the clock as it is. Nothing on the disk changes.

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

/// Two questions no further apart than this have nothing between them (the clock counts 10 MHz).
const NEAR: i64 = 40;
/// How long it only asks before it is put to sleep, and for how long.
const PATIENCE: i64 = 200;
const REST: Duration = Duration::from_micros(500);

type Counter = unsafe extern "C" fn() -> i64;

/// The function as it was.
static WAS: AtomicUsize = AtomicUsize::new(0);
static RESTS: AtomicU64 = AtomicU64::new(0);
static ASKED: AtomicU64 = AtomicU64::new(0);
static TRACKERS: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Who {
    /// Not named yet, looked at so many times.
    Unknown(u16),
    Tracker,
    Other,
}

/// What a thread has asked lately.
#[derive(Clone, Copy)]
struct Asking {
    who: Who,
    last: i64,
    /// When it began to do nothing but ask.
    since: i64,
}

impl Asking {
    const NEW: Self = Self { who: Who::Unknown(0), last: 0, since: 0 };

    /// It asks at `now`: whether it has only asked for so long that it may rest.
    fn idle(&mut self, now: i64) -> bool {
        if now - self.last > NEAR {
            self.since = now;
        }
        self.last = now;
        now - self.since >= PATIENCE
    }

    /// Its rest ended at `now`. Nothing it did, so what follows is a new wait.
    fn rested(&mut self, now: i64) {
        (self.last, self.since) = (now, now);
    }
}

thread_local!(static ASKING: Cell<Asking> = const { Cell::new(Asking::NEW) });

fn who(name: &str, looks: u16) -> Who {
    match name {
        n if n.ends_with("flip-tracker") => Who::Tracker,
        // (A thread is named soon after it starts, not before.)
        "" if looks < 500 => Who::Unknown(looks + 1),
        _ => Who::Other,
    }
}

unsafe extern "C" fn counter() -> i64 {
    // SAFETY: the function that was in the table, stored before this one was put there.
    let was: Counter = unsafe { std::mem::transmute(WAS.load(Relaxed)) };
    // SAFETY: takes nothing and only reads the clock.
    let mut now = unsafe { was() };
    let _ = ASKING.try_with(|cell| {
        let mut asking = cell.get();
        if asking.who == Who::Other {
            return;
        }
        if let Who::Unknown(looks) = asking.who {
            // SAFETY: no arguments.
            asking.who = who(&crate::stall::name_of(unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }), looks);
            if asking.who == Who::Tracker {
                TRACKERS.fetch_add(1, Relaxed);
            }
        }
        if asking.who == Who::Tracker {
            ASKED.fetch_add(1, Relaxed);
            if asking.idle(now) && vi8_core::ab!("flip-rest") {
                crate::frame::rest(REST);
                // SAFETY: as above.
                now = unsafe { was() };
                asking.rested(now);
                RESTS.fetch_add(1, Relaxed);
            }
        }
        cell.set(asking);
    });
    now
}

/// Puts ours into the import table of Streamline's frame generation, once it is loaded.
pub(super) fn install() {
    let module = |name: &str| {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: a terminated name; takes no count of the module, which stays loaded as long as frame generation runs.
        unsafe { GetModuleHandleW(wide.as_ptr()) }
    };
    let (generation, runtime) = (module("sl.dlss_g.dll"), module("msvcp140.dll"));
    if generation.is_null() || runtime.is_null() || WAS.load(Relaxed) != 0 {
        return;
    }
    // SAFETY: a loaded module and a terminated name.
    let Some(f) = (unsafe { GetProcAddress(runtime, c"_Query_perf_counter".as_ptr().cast()) }) else { return };
    WAS.store(f as usize, Relaxed);
    let mut changed = 0;
    for place in crate::dlss::updater::imports(generation as usize) {
        // SAFETY: a place of the module's import table, as its own header says.
        if unsafe { place.read() } != f as usize {
            continue;
        }
        let mut had = 0;
        // SAFETY: as above; the loader leaves the table read-only, and it is so again behind this.
        unsafe {
            if VirtualProtect(place.cast(), size_of::<usize>(), PAGE_READWRITE, &mut had) != 0 {
                (*place.cast::<AtomicUsize>()).store(counter as *const () as usize, Relaxed);
                VirtualProtect(place.cast(), size_of::<usize>(), had, &mut had);
                changed += 1;
            }
        }
    }
    tracing::info!(changed, "VI8: DLSS frame generation's flip tracker rests between its looks");
}

/// For the log: how often it asked and rested since the last call; none without such a thread.
pub(crate) fn report() {
    if TRACKERS.load(Relaxed) != 0 {
        tracing::info!(asked = ASKED.swap(0, Relaxed), rests = RESTS.swap(0, Relaxed), "VI8: flip tracker, since the last line");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_thread_that_does_nothing_but_ask_rests() {
        let mut a = Asking::NEW;
        let mut now = 1_000_000;
        // It works between its questions: never.
        for _ in 0..1000 {
            now += NEAR + 1;
            assert!(!a.idle(now));
        }
        // It only asks: after its patience, not before.
        let began = now;
        while !a.idle(now) {
            assert!(now - began < PATIENCE);
            now += 3;
        }
        assert!(now - began >= PATIENCE);
        // A rest is no work, but the next one has to be waited for again.
        now += 5000;
        a.rested(now);
        assert!(!a.idle(now + 3));
    }

    #[test]
    fn the_tracker_is_known_by_its_name() {
        assert_eq!(who("nv.sl.dlss_g.thread.flip-tracker", 0), Who::Tracker);
        assert_eq!(who("nv.sl.dlss_g.thread.pacer", 0), Who::Other);
        assert_eq!(who("", 3), Who::Unknown(4));
        assert_eq!(who("", 500), Who::Other);
    }
}

//! VI8: the clock of a game tick, without the jitter of when the tick
//! happened to start.
//!
//! The title moves its world by the time since its last tick, read from the
//! performance counter as the tick begins. The ticks begin unevenly (the
//! threads before them take now more, now less) while the pictures are shown
//! at even times, so cars stood still for an instant and then jumped ahead at
//! a perfectly steady frame rate. The one call that reads the time for the
//! tick gets a clock that takes even steps: it follows the real one a little
//! behind, never runs ahead of it, and lets go after a pause. Every other
//! call gets the real time.

#![allow(non_snake_case)]

use std::sync::atomic::{AtomicI64, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};

use windows_sys::Win32::System::Threading::GetCurrentThreadId;

use crate::{HleModule, hle_export};

mod host {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn QueryPerformanceCounter(out: *mut i64) -> i32;
        pub fn QueryPerformanceFrequency(out: *mut i64) -> i32;
    }
}

/// Where the calls of the function that sets the tick's time return to, in the build named by its hash. The first reads
/// the time of the tick, the others follow it within a microsecond (seen by `VI8_LOOK=clock`: once a tick each).
const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const TICK_SITES: [usize; 3] = [0x222_66ba, 0x222_66de, 0x222_6769];
/// The image's base while its build is known; 0: every call gets the real time.
static BASE: AtomicUsize = AtomicUsize::new(0);
/// How far behind the real time this tick is told.
static BEHIND_NOW: AtomicI64 = AtomicI64::new(0);

/// Evens the tick clock of the title mapped at `base`, if it is the build whose calls are known. Before it runs.
pub fn install(blake3_hex: &str, base: usize) {
    if blake3_hex == BUILD {
        BASE.store(base, Relaxed);
    } else {
        tracing::warn!("tick clock: not known for this build, its steps stay as uneven as its ticks");
    }
    look::start(base);
}

static FREQUENCY: AtomicI64 = AtomicI64::new(0);
static CLOCK: Mutex<Steady> = Mutex::new(Steady::NEW);

/// A step longer than this is a pause (a load, the debugger): given as it is.
const PAUSE_MS: f64 = 200.0;
/// How far behind the real time the clock keeps, as a share of its step, so
/// that a tick that begins early need not be held back.
const BEHIND: f64 = 0.4;
/// The share of a tick's deviation that is taken over at once.
const FOLLOW: f64 = 0.1;

/// Follows a real clock with even steps. All in units of the real clock.
#[derive(Debug, Clone, Copy)]
struct Steady {
    real: i64,
    given: i64,
    step: f64,
}

impl Steady {
    const NEW: Self = Self { real: 0, given: 0, step: 0.0 };

    fn next(&mut self, real: i64, frequency: i64) -> i64 {
        let took = (real - self.real) as f64;
        let pause = PAUSE_MS * frequency as f64 / 1000.0;
        if self.real == 0 || took <= 0.0 || took > pause {
            // Never back, never ahead.
            *self = Self { real, given: real.max(self.given), step: 0.0 };
            return self.given;
        }
        self.real = real;
        if self.step == 0.0 {
            self.step = took;
        }
        self.step += (took.clamp(self.step * 0.5, self.step * 1.5) - self.step) * FOLLOW;
        let expected = self.given as f64 + self.step;
        let deviation = real as f64 - self.step * BEHIND - expected;
        // Far behind (the frame rate fell): the rest is caught up within a few ticks.
        let far = (deviation.abs() - self.step * 0.75).max(0.0).copysign(deviation);
        let next = expected + (deviation - far) * FOLLOW + far * 0.5;
        // Never ahead, and no smaller step than this but where less time has passed: `clamp` ends the program if the least
        // is above the most, as it is at a short tick behind long ones.
        let most = real.max(self.given);
        let least = (self.given + (self.step * 0.25) as i64).min(most);
        self.given = (next as i64).clamp(least, most);
        self.given
    }
}

static STEPS: Mutex<Steps> = Mutex::new(Steps { last: None, unevenness: [0.0; 2], ticks: 0 });

/// How uneven the ticks are and how uneven the title is told they are: the mean change from one step to the next.
struct Steps {
    /// The real and the given time of the last tick, and the two steps to it.
    last: Option<([i64; 2], [f64; 2])>,
    unevenness: [f64; 2],
    ticks: u32,
}

impl Steps {
    const EACH: u32 = 1800;

    fn add(&mut self, real: i64, given: i64, frequency: i64) {
        let now = [real, given];
        let Some((at, steps)) = self.last else {
            self.last = Some((now, [0.0; 2]));
            return;
        };
        let new = [0, 1].map(|i| (now[i] - at[i]) as f64 * 1000.0 / frequency as f64);
        self.last = Some((now, new));
        if new[0] > PAUSE_MS || steps[0] == 0.0 || steps[0] > PAUSE_MS {
            return;
        }
        for i in 0..2 {
            self.unevenness[i] += (new[i] - steps[i]).abs();
        }
        self.ticks += 1;
        if self.ticks == Self::EACH {
            let [real, given] = self.unevenness.map(|sum| sum / f64::from(self.ticks));
            tracing::info!("tick clock: from one tick to the next its step changes by {given:.1} ms, that of the real time by {real:.1} ms");
            (self.unevenness, self.ticks) = ([0.0; 2], 0);
        }
    }
}

/// The time the title is told at `site` instead of `real`.
fn tick_time(site: usize, real: i64) -> i64 {
    if !vi8_core::ab!("even-clock") {
        return real;
    }
    if site != TICK_SITES[0] {
        return real - BEHIND_NOW.load(Relaxed);
    }
    let mut frequency = FREQUENCY.load(Relaxed);
    if frequency == 0 {
        // SAFETY: writes the one value.
        unsafe { host::QueryPerformanceFrequency(&mut frequency) };
        FREQUENCY.store(frequency, Relaxed);
    }
    let mut clock = CLOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let given = clock.next(real, frequency);
    BEHIND_NOW.store(real - given, Relaxed);
    STEPS.lock().unwrap_or_else(PoisonError::into_inner).add(real, given, frequency);
    given
}

#[unsafe(naked)]
extern "system" fn QueryPerformanceCounter(out: *mut i64) -> i32 {
    core::arch::naked_asm!("mov rdx, [rsp]", "jmp {read}", read = sym read)
}

extern "system" fn read(out: *mut i64, from: usize) -> i32 {
    // SAFETY: the title's own argument.
    let ok = unsafe { host::QueryPerformanceCounter(out) };
    let base = BASE.load(Relaxed);
    let site = from.wrapping_sub(base);
    // (One compare for all the other callers, of which there are thousands a frame.)
    if base != 0 && site.wrapping_sub(TICK_SITES[0]) <= TICK_SITES[2] - TICK_SITES[0] && TICK_SITES.contains(&site) {
        // SAFETY: just written by the call above.
        unsafe { *out = tick_time(site, *out) };
    }
    if look::ON.load(Relaxed) {
        // SAFETY: just written by the call above.
        look::called(from, unsafe { *out });
    }
    ok
}

/// Looks for the call that reads the tick's time (`VI8_LOOK=clock`): which
/// calls the update thread made before the title's millisecond clock changed.
pub mod look {
    use super::*;
    use std::sync::atomic::AtomicBool;

    pub(super) static ON: AtomicBool = AtomicBool::new(false);
    static BASE: AtomicUsize = AtomicUsize::new(0);
    static THREAD: AtomicU32 = AtomicU32::new(0);
    static SEEN: Mutex<Seen> = Mutex::new(Seen { calls: Vec::new(), clock: 0, changes: 0 });
    /// The title's millisecond clock (`crate::mouselook`).
    const CLOCK_MS: usize = 0x0abb_ef40;

    struct Seen {
        calls: Vec<(usize, i64)>,
        clock: u32,
        changes: u32,
    }

    pub(super) fn start(base: usize) {
        if std::env::var("VI8_LOOK").as_deref() == Ok("clock") {
            BASE.store(base, Relaxed);
            ON.store(true, Relaxed);
        }
    }

    /// The update thread comes to a tick (1) or leaves it (2).
    pub fn tick(mark: usize) {
        if ON.load(Relaxed) {
            // SAFETY: no arguments.
            THREAD.store(unsafe { GetCurrentThreadId() }, Relaxed);
            called(mark, 0);
        }
    }

    pub(super) fn called(from: usize, at: i64) {
        // SAFETY: no arguments.
        if THREAD.load(Relaxed) != unsafe { GetCurrentThreadId() } {
            return;
        }
        let base = BASE.load(Relaxed);
        // SAFETY: in the mapped title image of the build known by its hash.
        let clock = unsafe { ((base + CLOCK_MS) as *const u32).read_volatile() };
        let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
        if clock != seen.clock {
            seen.changes += 1;
            if seen.changes % 150 < 3 {
                let calls: Vec<String> = seen.calls.iter().rev().take(24).rev()
                    .map(|(from, at)| if *from < 3 { ["", "TICK", "END"][*from].to_owned() } else { format!("{:x}@{}", from.wrapping_sub(base), at / 10 % 1_000_000) }).collect();
                tracing::info!(was = seen.clock, clock, count = seen.calls.len(), calls = %calls.join(" "), now = %format!("{:x}", from.wrapping_sub(base)), "clock look: the title's clock changed after these calls");
            }
            seen.clock = clock;
            seen.calls.clear();
        }
        if seen.calls.len() < 4096 {
            seen.calls.push((from, at));
        }
    }
}

pub(crate) fn module() -> HleModule {
    HleModule {
        name: "steady",
        dlls: &["kernel32.dll", "kernelbase.dll", "kernelx.dll", "api-ms-win-core-profile-*"],
        exports: vec![hle_export!(QueryPerformanceCounter)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: i64 = 10_000;
    const FREQUENCY_10M: i64 = 10_000_000;

    /// Steps given for ticks that begin `jitter` ms off an even beat.
    fn steps(interval: f64, jitter: impl Fn(usize) -> f64, ticks: usize) -> (Vec<f64>, Vec<f64>) {
        let mut clock = Steady::NEW;
        let mut last = None;
        let (mut out, mut behind) = (Vec::new(), Vec::new());
        for i in 0..ticks {
            let real = MS * 1000 + ((i as f64 * interval + jitter(i)) * MS as f64) as i64;
            let given = clock.next(real, FREQUENCY_10M);
            assert!(given <= real, "never ahead");
            if let Some(last) = last.replace(given) {
                assert!(given >= last, "never back");
                out.push((given - last) as f64 / MS as f64);
            }
            behind.push((real - given) as f64 / MS as f64);
        }
        (out, behind)
    }

    #[test]
    fn uneven_ticks_get_even_steps_and_no_time_is_lost() {
        for interval in [33.333, 45.0] {
            let (out, behind) = steps(interval, |i| [0.0, 9.0, -6.0, 3.0, 12.0, -3.0, 7.0][i % 7], 600);
            let late = &out[60..];
            let mean = late.iter().sum::<f64>() / late.len() as f64;
            assert!((mean - interval).abs() < 0.2, "{mean}");
            assert!(late.iter().all(|s| (s - interval).abs() < 4.0), "{late:?}");
            assert!(behind[60..].iter().all(|b| *b < interval), "{behind:?}");
        }
    }

    /// Loads and hitches bring ticks of every length one after the other, a very short one behind long ones among them.
    #[test]
    fn no_order_of_ticks_stops_it_or_turns_it_back() {
        // (A short tick right behind long ones: the smallest step it would like to take is longer than the time that passed.)
        let mut clock = Steady::NEW;
        let mut real = MS * 1000;
        for took in [150, 150, 150, 150, 1, 1, 1, 180, 1] {
            real += took * MS;
            assert!(clock.next(real, FREQUENCY_10M) <= real);
        }
        let mut random = 0x2545_f491_4f6c_dd1du64;
        for _ in 0..2_000 {
            let (mut clock, mut real, mut last) = (Steady::NEW, MS * 1000, 0);
            for _ in 0..200 {
                random ^= random << 13;
                random ^= random >> 7;
                random ^= random << 17;
                // From a tenth of a microsecond to 250 ms, short ones as often as long ones.
                real += 1 + (10f64.powf((random >> 40) as f64 / (1u64 << 24) as f64 * 6.4)) as i64;
                let given = clock.next(real, FREQUENCY_10M);
                assert!(given <= real, "never ahead");
                assert!(given > last, "each tick takes some time");
                last = given;
            }
        }
    }

    #[test]
    fn a_change_of_rate_is_followed_and_a_pause_passes_at_once() {
        let mut clock = Steady::NEW;
        let mut real = MS * 1000;
        for _ in 0..100 {
            real += 33 * MS;
            clock.next(real, FREQUENCY_10M);
        }
        let mut before = clock.given;
        for i in 0..40 {
            real += 60 * MS;
            let given = clock.next(real, FREQUENCY_10M);
            assert!(real - given < 60 * MS, "{i}: {}", real - given);
            if i > 30 {
                assert!(((given - before) - 60 * MS).abs() < 3 * MS);
            }
            before = given;
        }
        real += 5000 * MS;
        assert_eq!(clock.next(real, FREQUENCY_10M), real);
        // Back in a tick: no time taken back.
        assert_eq!(clock.next(real - MS, FREQUENCY_10M), real);
    }
}

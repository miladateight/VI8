//! Ends the freezes of two to seven seconds that a processor with few cores
//! gets into when threads that turn in a loop keep every core.
//!
//! Seen on 6 cores without SMT (31 December 2026, `build/tmp/starve.ps1`): a
//! frame hung for 4.9 s, and all through it 22 threads were ready to run and
//! got no turn, a translator of ours with a list the frame waited for among
//! them. The cores were held by the title's sound threads (time critical, a
//! whole core each), DLSS-G's pacer (highest) and threads that looped until
//! that very list was done. Windows puts a ready thread behind one processor,
//! and one that stands behind a loop of higher priority gets nothing until
//! the system lifts it for having waited too long, after about four seconds.
//!
//! So: when a frame is late by [`LATE_MS`], the threads above the usual
//! priority that did nothing but run since the look before are lowered below
//! it, and what stands ready behind them runs. They get their priority back as
//! soon as a frame begins, after [`HOLD_MS`] at the latest.
//!
//! City, on five of the six cores to bring it out: four freezes of 5.1 to
//! 5.9 s in one flight without it; with it the same moments took 0.19 s.
//!
//! `VI8_UNSTICK=0` turns it off.

use std::fmt::Write;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThread, GetCurrentThreadId, GetThreadPriority, OpenThread,
    SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL, THREAD_PRIORITY_NORMAL, THREAD_PRIORITY_TIME_CRITICAL,
    THREAD_QUERY_INFORMATION, THREAD_SET_INFORMATION,
};

/// How often it looks at which frame is under way.
const LOOK_MS: u64 = 15;
/// How late a frame is when the threads' times are read, and when those that
/// ran all the time since are lowered.
const LATE_MS: u64 = 80;
/// The share of the time between two looks from which a thread counts as one
/// that does nothing but run.
const BUSY: f64 = 0.65;
/// The longest that a thread stays lowered, and the pause before the next try
/// on the same frame.
const HOLD_MS: u64 = 250;
/// What `GetThreadPriority` answers when it cannot.
const NO_PRIORITY: i32 = 0x7fff_ffff;

/// A thread above the usual priority, and the processor's cycles it had so far.
struct Above {
    handle: HANDLE,
    id: u32,
    priority: i32,
    ran: u64,
}

impl Drop for Above {
    fn drop(&mut self) {
        // SAFETY: a handle of ours, closed once.
        unsafe { CloseHandle(self.handle) };
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryThreadCycleTime(thread: HANDLE, cycles: *mut u64) -> i32;
}

/// The cycles a thread ran so far. (Not `GetThreadTimes`: it goes by the
/// system's 15.6 ms tick, and two looks are 15 ms apart.)
fn ran(thread: HANDLE) -> Option<u64> {
    let mut cycles = 0;
    // SAFETY: a live handle and a number of ours.
    (unsafe { QueryThreadCycleTime(thread, &mut cycles) } != 0).then_some(cycles)
}

/// The processor's cycle counter, which a thread's cycles are counted by.
fn cycles() -> u64 {
    // SAFETY: reads a counter.
    unsafe { core::arch::x86_64::_rdtsc() }
}

/// This process's threads above the usual priority, without this one.
fn above() -> Vec<Above> {
    let mut found = Vec::new();
    // SAFETY: a snapshot of the system's threads, closed below; the entry is
    // plain data with its size set, as the calls ask.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return found;
        }
        let (process, me) = (GetCurrentProcessId(), GetCurrentThreadId());
        let mut e: THREADENTRY32 = std::mem::zeroed();
        e.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut more = Thread32First(snap, &mut e) != 0;
        while more {
            // (Base priority 8 is the usual one, in a class above it 10. The
            // thread itself is asked below: here only most are left out.)
            if e.th32OwnerProcessID == process && e.th32ThreadID != me && e.tpBasePri > 8 {
                let handle = OpenThread(THREAD_QUERY_INFORMATION | THREAD_SET_INFORMATION, 0, e.th32ThreadID);
                if !handle.is_null() {
                    let priority = GetThreadPriority(handle);
                    let one = Above { handle, id: e.th32ThreadID, priority, ran: ran(handle).unwrap_or(u64::MAX) };
                    if priority != NO_PRIORITY && priority > THREAD_PRIORITY_NORMAL {
                        found.push(one);
                    }
                }
            }
            e.dwSize = size_of::<THREADENTRY32>() as u32;
            more = Thread32Next(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    found
}

/// Whether a thread that ran `ran` of the `passed` cycles did nothing else.
fn busy(ran: u64, passed: u64) -> bool {
    passed > 0 && ran as f64 >= passed as f64 * BUSY
}

/// Where the frame under way stands.
enum State {
    InTime,
    /// The threads' cycles were read when the processor's stood at this.
    Timed(u64, Vec<Above>),
    /// These are lowered, since then.
    Lowered(Instant, Vec<Above>),
    /// Tried, and not lowered any more.
    Tried(Instant),
}

/// Gives each its priority back, unless somebody else has set one since.
fn restore(threads: &[Above]) {
    for t in threads {
        // SAFETY: live handles with the rights to ask and to set.
        unsafe {
            if GetThreadPriority(t.handle) == THREAD_PRIORITY_BELOW_NORMAL {
                SetThreadPriority(t.handle, t.priority);
            }
        }
    }
}

/// Starts the thread, once.
pub(super) fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if std::env::var("VI8_UNSTICK").is_ok_and(|v| v.trim() == "0") {
        return;
    }
    ONCE.call_once(|| {
        let _ = std::thread::Builder::new().name("vi8-unstick".into()).spawn(run);
    });
}

fn run() {
    // It has to get its turn when no other thread does. It sleeps, but for a
    // glance at a counter, as long as frames come in time.
    // SAFETY: this thread's own pseudo-handle.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
    let (mut frame, mut since, mut state) = (crate::frame::current(), Instant::now(), State::InTime);
    let (mut times, mut said) = (0u32, String::new());
    loop {
        std::thread::sleep(Duration::from_millis(LOOK_MS));
        let now = crate::frame::current();
        if now != frame || super::PLANNED.load(Relaxed) != 0 {
            if let State::Lowered(_, threads) = &state {
                restore(threads);
            }
            if !said.is_empty() {
                times += 1;
                let (ms, what) = (since.elapsed().as_millis(), std::mem::take(&mut said));
                // The first ones each, then every tenth.
                if times <= 40 || times % 10 == 0 {
                    super::later(move || tracing::info!("unstick: frame {frame} was late, and these did nothing but run:{what}; lowered for a moment, the frame took {ms} ms in all ({times} times so far)"));
                }
            }
            (frame, since, state) = (now, Instant::now(), State::InTime);
            continue;
        }
        let late = since.elapsed() >= Duration::from_millis(LATE_MS) && now != 0 && !crate::pipeline::startup_active();
        state = match state {
            State::InTime if late => {
                let threads = above();
                State::Timed(cycles(), threads)
            }
            State::Timed(at, threads) => {
                let passed = cycles().saturating_sub(at);
                let loops: Vec<Above> =
                    threads.into_iter().filter(|t| ran(t.handle).is_some_and(|now| busy(now.saturating_sub(t.ran), passed))).collect();
                for t in &loops {
                    // SAFETY: a live handle with the right to set.
                    unsafe { SetThreadPriority(t.handle, THREAD_PRIORITY_BELOW_NORMAL) };
                    if said.len() < 600 {
                        let _ = write!(said, " {} \"{}\" at {:+},", t.id, super::name_of(t.id), t.priority);
                    }
                }
                if loops.is_empty() {
                    if said.is_empty() && since.elapsed() >= Duration::from_secs(1) {
                        said.push_str(" none above the usual priority,");
                    }
                    State::Tried(Instant::now())
                } else {
                    State::Lowered(Instant::now(), loops)
                }
            }
            State::Lowered(at, threads) if at.elapsed() >= Duration::from_millis(HOLD_MS) => {
                restore(&threads);
                State::Tried(Instant::now())
            }
            State::Tried(at) if at.elapsed() >= Duration::from_millis(LOOK_MS) => State::InTime,
            same => same,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_thread_that_ran_all_the_time_counts() {
        assert!(busy(25, 25) && busy(18, 25));
        assert!(!busy(10, 25) && !busy(0, 25));
        // No time between two looks says nothing.
        assert!(!busy(1, 0));
    }

    #[test]
    fn a_loop_is_told_from_a_sleeper_within_one_look() {
        let (at, mine) = (cycles(), ran(unsafe { GetCurrentThread() }).unwrap());
        while cycles() - at < 60_000_000 {}
        // (Half of it is enough here: the other tests run beside this one.)
        let share = (ran(unsafe { GetCurrentThread() }).unwrap() - mine) as f64 / (cycles() - at) as f64;
        assert!((0.3..1.2).contains(&share), "a loop ran {share:.2} of the time");
        let (at, mine) = (cycles(), ran(unsafe { GetCurrentThread() }).unwrap());
        std::thread::sleep(Duration::from_millis(LOOK_MS));
        assert!(!busy(ran(unsafe { GetCurrentThread() }).unwrap() - mine, cycles() - at));
    }

    #[test]
    fn a_lowered_thread_gets_its_priority_back_once() {
        let (tell, told) = std::sync::mpsc::channel::<()>();
        let (id, ids) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            // SAFETY: this thread's own pseudo-handle.
            unsafe { SetThreadPriority(GetCurrentThread(), 2) };
            // SAFETY: plain call.
            id.send(unsafe { GetCurrentThreadId() }).unwrap();
            let _ = told.recv();
        });
        let id = ids.recv().unwrap();
        let one: Vec<Above> = above().into_iter().filter(|t| t.id == id).collect();
        assert_eq!((one.len(), one[0].priority), (1, 2));
        // SAFETY: a live handle with both rights.
        let now = || unsafe { GetThreadPriority(one[0].handle) };
        unsafe { SetThreadPriority(one[0].handle, THREAD_PRIORITY_BELOW_NORMAL) };
        assert_eq!(now(), THREAD_PRIORITY_BELOW_NORMAL);
        restore(&one);
        assert_eq!(now(), 2);
        // Set by somebody else meanwhile: left as it is.
        unsafe { SetThreadPriority(one[0].handle, 1) };
        restore(&one);
        assert_eq!(now(), 1);
        drop(tell);
        thread.join().unwrap();
    }
}

//! VI8: a lock and a wake that nobody can be left asleep behind.
//!
//! The readers slept for one to five seconds while reads stood in the queue,
//! and no wake reached them: they were not asleep at the queue's condition but
//! at its lock, which was free. A standard lock hands its one wake to the first
//! that sleeps at it. If that thread then gets no processor (a helper or a
//! thread of the title below the ones that fill all cores), the lock looks free
//! to everyone who comes by and is taken and left without another wake, and all
//! who sleep behind the first go on sleeping until Windows helps it along. The
//! title shows textures in the order it asked for them, so all waited.
//!
//! The lock is held for a microsecond, so nobody needs to sleep at it: who finds
//! it taken looks again, and gives the processor away between looks in case the
//! one that holds it needs it.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::Duration;

use windows_sys::Win32::System::Threading::{WaitOnAddress, WakeByAddressAll};

/// Looks before the processor is given away, and before that becomes a sleep.
const SPINS: u32 = 64;
const YIELDS: u32 = 16;
/// No wake is known to be lost; should one be, the readers look by themselves.
const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// Takes `mutex` without ever sleeping at it.
pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    if !vi8_core::ab!("wakeful-lock") {
        return mutex.lock().unwrap_or_else(PoisonError::into_inner);
    }
    let mut looks = 0u32;
    loop {
        match mutex.try_lock() {
            Ok(locked) => return locked,
            Err(TryLockError::Poisoned(e)) => return e.into_inner(),
            Err(TryLockError::WouldBlock) => {}
        }
        looks += 1;
        if looks < SPINS {
            std::hint::spin_loop();
        } else if looks < SPINS + YIELDS {
            std::thread::yield_now();
        } else {
            std::thread::sleep(Duration::from_micros(300));
        }
    }
}

/// Work to do, told to all who sleep in [`Wake::wait`].
pub(super) struct Wake(AtomicU32);

impl Wake {
    pub(super) const fn new() -> Self {
        Self(AtomicU32::new(0))
    }

    pub(super) fn notify_all(&self) {
        self.0.fetch_add(1, Ordering::Release);
        // SAFETY: only the address is used, and it is ours.
        unsafe { WakeByAddressAll(self.0.as_ptr().cast()) };
    }

    /// Lets go of `held` until the next [`Self::notify_all`], or for a while. As with a
    /// condition variable, whoever tells of work under the lock cannot be missed.
    pub(super) fn wait<'a, T>(&self, mutex: &'a Mutex<T>, held: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
        self.wait_timeout(mutex, held, LOOK_AGAIN).0
    }

    /// Also whether no wake came in `limit`.
    pub(super) fn wait_timeout<'a, T>(&self, mutex: &'a Mutex<T>, held: MutexGuard<'a, T>, limit: Duration) -> (MutexGuard<'a, T>, bool) {
        let seen = self.0.load(Ordering::Acquire);
        drop(held);
        let ms = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: both addresses are of four readable bytes that outlive the call.
        let woken = unsafe { WaitOnAddress(self.0.as_ptr().cast(), (&raw const seen).cast(), 4, ms) } != 0;
        (lock(mutex), !woken)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_wake_told_after_the_lock_is_let_go_is_never_missed() {
        let shared = Arc::new((Mutex::new(0u32), Wake::new()));
        let sleepers: Vec<_> = (0..4)
            .map(|_| {
                let shared = Arc::clone(&shared);
                std::thread::spawn(move || {
                    let (mutex, wake) = &*shared;
                    let mut done = lock(mutex);
                    let mut slept_out = 0;
                    while *done < 2000 {
                        let timed_out;
                        (done, timed_out) = wake.wait_timeout(mutex, done, Duration::from_secs(5));
                        slept_out += u32::from(timed_out);
                    }
                    slept_out
                })
            })
            .collect();
        for _ in 0..2000 {
            *lock(&shared.0) += 1;
            shared.1.notify_all();
        }
        for sleeper in sleepers {
            assert_eq!(sleeper.join().unwrap(), 0);
        }
    }

    #[test]
    fn a_held_lock_is_waited_for() {
        let mutex = Arc::new(Mutex::new(1));
        let held = lock(&mutex);
        let other = std::thread::spawn({ let mutex = Arc::clone(&mutex); move || *lock(&mutex) });
        std::thread::sleep(Duration::from_millis(20));
        assert!(!other.is_finished());
        drop(held);
        assert_eq!(other.join().unwrap(), 1);
    }
}

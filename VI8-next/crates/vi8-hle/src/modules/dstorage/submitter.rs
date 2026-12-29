//! VI8: the title's thread that asks for textures, given a processor.
//!
//! One of the title's threads that submit reads stands at idle priority. A
//! console has a core left for it; a PC with six cores that are all busy has
//! none, for one to five seconds, until Windows helps a thread that has waited
//! that long. Submitting wakes our readers, and Windows takes all sleepers off
//! its list before it wakes them one by one: the first one woken takes the
//! processor from the idle thread, and the others sleep on, beyond the reach of
//! any later wake and even of their own time limit. The reads stood in the
//! queue and the title shows textures in the order it asked for them, so walls
//! and roads stayed blurred for seconds.

use std::cell::Cell;
use std::sync::LazyLock;

use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, GetThreadPriority, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
    THREAD_PRIORITY_HIGHEST, THREAD_PRIORITY_NORMAL,
};

thread_local!(static KNOWN: Cell<bool> = const { Cell::new(false) });

/// What a thread below it is raised to at its first submission.
fn least() -> i32 {
    static LEAST: LazyLock<i32> = LazyLock::new(|| match std::env::var("VI8_SUBMITTER").as_deref() {
        Ok("above") => THREAD_PRIORITY_ABOVE_NORMAL,
        Ok("off") => i32::MIN,
        _ => THREAD_PRIORITY_NORMAL,
    });
    *LEAST
}

/// The calling thread of the title is about to submit. Raises it for good if it stands too low, and until what this
/// returns is dropped so far that waking the readers is not broken off.
pub(super) fn submits() -> Raised {
    // SAFETY: the pseudo-handle of the calling thread.
    unsafe {
        let thread = GetCurrentThread();
        if !KNOWN.replace(true) {
            let was = GetThreadPriority(thread);
            if was < least() && SetThreadPriority(thread, least()) != 0 {
                tracing::info!(thread = GetCurrentThreadId(), was, now = least(), "dstorage: a thread of the title that asks for reads is raised");
            }
        }
        if least() == i32::MIN {
            return Raised(None);
        }
        let was = GetThreadPriority(thread);
        // (The others stand above normal and are not broken off for long.)
        Raised((was < THREAD_PRIORITY_ABOVE_NORMAL && SetThreadPriority(thread, THREAD_PRIORITY_HIGHEST) != 0).then_some(was))
    }
}

/// Puts the calling thread back when dropped.
pub(super) struct Raised(Option<i32>);

impl Drop for Raised {
    fn drop(&mut self) {
        if let Some(was) = self.0 {
            // SAFETY: the pseudo-handle of the calling thread.
            unsafe { SetThreadPriority(GetCurrentThread(), was) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Threading::THREAD_PRIORITY_IDLE;

    #[test]
    fn an_idle_thread_is_raised_for_good_and_more_while_it_submits() {
        std::thread::spawn(|| {
            // SAFETY: the pseudo-handle of this test's own thread.
            let now = || unsafe { GetThreadPriority(GetCurrentThread()) };
            // SAFETY: as above.
            assert_ne!(unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_IDLE) }, 0);
            for _ in 0..2 {
                let raised = submits();
                assert_eq!(now(), THREAD_PRIORITY_HIGHEST);
                drop(raised);
                assert_eq!(now(), THREAD_PRIORITY_NORMAL);
            }
        })
        .join()
        .unwrap();
    }

    #[test]
    fn a_thread_that_stands_high_enough_is_left_alone() {
        std::thread::spawn(|| {
            // SAFETY: as above.
            unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) };
            let raised = submits();
            assert!(raised.0.is_none());
            // SAFETY: as above.
            assert_eq!(unsafe { GetThreadPriority(GetCurrentThread()) }, THREAD_PRIORITY_ABOVE_NORMAL);
        })
        .join()
        .unwrap();
    }
}

//! VI8: the program's place among what else runs on the PC.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// `class-above` (off; `VI8_ON=class-above` asks for it): the whole program one class above the usual, so
/// that what else runs on the PC takes a processor from it less often. The
/// order of its own threads among themselves stays. On six threads 1 % less
/// time a picture (error 0.3), but the other programs of a full processor
/// answer about a third later: on in 0.0.24 only; see LAB.md.
///
/// Called once a presented frame, after `vi8_core::ab` took its turn.
pub(crate) fn frame() {
    use windows_sys::Win32::System::Threading::{
        ABOVE_NORMAL_PRIORITY_CLASS, GetCurrentProcess, NORMAL_PRIORITY_CLASS, SetPriorityClass,
    };
    static ABOVE: AtomicBool = AtomicBool::new(false);
    let on = vi8_core::ab!(try "class-above");
    if ABOVE.load(Relaxed) == on || ABOVE.swap(on, Relaxed) == on {
        return;
    }
    let class = if on { ABOVE_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS };
    // SAFETY: a plain call on our own process.
    if unsafe { SetPriorityClass(GetCurrentProcess(), class) } == 0 {
        tracing::warn!(on, "VI8: the program's priority class could not be changed");
    } else if !vi8_core::ab::trying() {
        tracing::info!(on, "VI8: the program runs one class above the others");
    }
}

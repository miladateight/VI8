//! The width of the first-person view (`FirstPersonFov` in `bindings.ini`, the F2 menu's slider), build 1.0.2.1.
//!
//! The launchers' own option for it does nothing with the mod in: it asks for the launcher's own first-person option
//! (F7), and the mod's view key changes the title's view mode itself. This one goes by that view mode.
//!
//! Each frame the title copies the frame of the camera it renders and makes the main viewport from the copy; the field
//! of view is changed there, so everything drawn follows and the title's own frame, which the scope's sensitivity goes
//! by ([`crate::mouselook`]), stays as it is. The hook is [`crate::seat_view`]'s.
//! The idea and both addresses are from LARP 1.3.1's `fov.rs`.

use std::sync::atomic::{AtomicU32, Ordering};

/// The vertical field of view in a camera frame, degrees (`f32`).
const FRAME_FOV: usize = 0x50;

/// The title's own first-person view on foot, vertical degrees.
const TITLE_VERTICAL: f32 = 54.0;
/// The same as the slider has it, horizontal degrees at 16:9: the title's view is left alone.
pub(crate) const DEFAULT: f32 = 84.0;
pub(crate) const NARROWEST: f32 = 70.0;
pub(crate) const WIDEST: f32 = 120.0;
/// From here down the title is zoomed in (a scope): left alone.
const ZOOM_VERTICAL: f32 = 20.0;
const WIDEST_VERTICAL: f32 = 130.0;

static CHOSEN: AtomicU32 = AtomicU32::new(DEFAULT.to_bits());

/// Sets the width, horizontal degrees at 16:9.
pub(crate) fn set(horizontal: f32) {
    CHOSEN.store(horizontal.clamp(NARROWEST, WIDEST).to_bits(), Ordering::Relaxed);
}

fn half_tan(degrees: f32) -> f32 {
    (degrees.to_radians() * 0.5).tan()
}

/// The title's vertical `fov` with `horizontal` chosen: changed by the same factor in every view (a vehicle's is
/// narrower), less the more the title has zoomed in.
fn adjusted(fov: f32, horizontal: f32) -> f32 {
    if horizontal == DEFAULT || !(1.0..WIDEST_VERTICAL).contains(&fov) {
        return fov;
    }
    let factor = half_tan(horizontal) * 9.0 / 16.0 / half_tan(TITLE_VERTICAL);
    let weight = ((fov - ZOOM_VERTICAL) / (TITLE_VERTICAL - ZOOM_VERTICAL)).clamp(0.0, 1.0);
    if weight == 0.0 {
        return fov;
    }
    let made = 2.0 * (half_tan(fov) * (1.0 + (factor - 1.0) * weight)).atan();
    made.to_degrees().min(WIDEST_VERTICAL)
}

/// Widens or narrows the camera of `frame`, the title's copy the picture is made from. `first` is whether it is the
/// player's own first-person view.
///
/// # Safety
/// `frame` is that copy, readable and writable, on the thread that makes the picture.
pub(crate) unsafe fn frame(frame: usize, first: bool) {
    let chosen = f32::from_bits(CHOSEN.load(Ordering::Relaxed));
    if chosen == DEFAULT || !first {
        return;
    }
    let at = (frame + FRAME_FOV) as *mut f32;
    // SAFETY: the caller's frame.
    let fov = unsafe { at.read_unaligned() };
    let made = adjusted(fov, chosen);
    static TOLD: AtomicU32 = AtomicU32::new(0);
    if TOLD.swap(chosen.to_bits(), Ordering::Relaxed) != chosen.to_bits() {
        tracing::info!(chosen, title = fov, made, "first-person field of view");
    }
    // SAFETY: as above.
    unsafe { at.write_unaligned(made) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_on_foot_becomes_the_width_chosen() {
        for chosen in [NARROWEST, 100.0, WIDEST] {
            let made = adjusted(TITLE_VERTICAL, chosen);
            let horizontal = 2.0 * (half_tan(made) * 16.0 / 9.0).atan().to_degrees();
            assert!((horizontal - chosen).abs() < 0.01, "{chosen}: {horizontal}");
        }
    }

    #[test]
    fn the_default_and_scopes_are_left_alone() {
        for fov in [54.0, 43.0, 18.0, 8.7] {
            assert_eq!(adjusted(fov, DEFAULT), fov);
        }
        for fov in [ZOOM_VERTICAL, 18.0, 8.7, 0.0] {
            assert_eq!(adjusted(fov, WIDEST), fov);
        }
        assert!(adjusted(f32::NAN, WIDEST).is_nan());
        // The slider's default is the title's own view, to the degree.
        assert_eq!((2.0 * (half_tan(TITLE_VERTICAL) * 16.0 / 9.0).atan().to_degrees()).round(), DEFAULT);
    }

    #[test]
    fn zooming_in_always_narrows_the_view() {
        for chosen in [NARROWEST, WIDEST] {
            let made: Vec<f32> = (10..100).map(|fov| adjusted(fov as f32, chosen)).collect();
            assert!(made.is_sorted(), "{chosen}: {made:?}");
        }
    }
}

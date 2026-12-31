//! The first-person view from a vehicle's passenger seat, build 1.0.2.1.
//!
//! The title holds that camera at a height of its own: in a sports car that is where the eyes are, in a pickup it is
//! up at the roof, 28 cm above the head's bone. Here the picture's camera comes down to the player's eyes. It is never
//! raised, the driver's own view is left alone, and only the frame the picture is made from changes
//! (see [`frame`]): aiming goes by the title's own.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use larp_loader::callhook::{self, Regs};

use crate::vehicle::Riding;

/// Makes a viewport (`rcx`) from a camera frame (`rdx`). LARP redirects the call to it, so the hook is at its entry.
const VIEWPORT_FROM_FRAME: usize = 0x0087_4e80;
const VIEWPORT_FROM_FRAME_ENTRY: [u8; 5] = [0x41, 0x57, 0x41, 0x56, 0x56];
/// Where its one call returns to; the same through a launcher's thunk, which jumps on.
const MAIN_VIEWPORT_RETURN: usize = 0x04a2_489b;
/// The title's view mode for first person.
const FIRST_PERSON: u32 = 2;

static BASE: AtomicUsize = AtomicUsize::new(0);
static VIEW_STATE: AtomicUsize = AtomicUsize::new(0);
static VIEW_MODE_AT: AtomicUsize = AtomicUsize::new(0);
/// First person as last seen in play, for the picture behind a menu.
static SHOWN: AtomicBool = AtomicBool::new(false);

/// Where the camera is in a camera frame.
const FRAME_AT: usize = 0x30;
/// The eyes above the head's bone, metres.
const EYES: f32 = 0.12;
/// No more than this is taken off, whatever the head does.
const MOST: f32 = 0.35;
/// How long the camera takes to follow a head that moves, seconds.
const SLOW: f32 = 0.3;

struct Lowered {
    vehicle: u32,
    by: f32,
    up: [f32; 3],
    when: Instant,
}

static NOW: Mutex<Option<Lowered>> = Mutex::new(None);

/// How far a camera `above` the head's bone has to come down.
fn too_high(above: f32) -> f32 {
    if above.is_finite() { (above - EYES).clamp(0.0, MOST) } else { 0.0 }
}

/// From `had` towards `wanted` in `passed` seconds.
fn followed(had: f32, wanted: f32, passed: f32) -> f32 {
    had + (wanted - had) * (1.0 - (-passed.max(0.0) / SLOW).exp())
}

/// Lowers the camera of `frame`, the title's copy the picture is made from. `first` is whether it is the player's own
/// first-person view.
///
/// # Safety
/// `frame` is that copy, readable and writable, on the thread that makes the picture.
unsafe fn frame(frame: usize, first: bool) {
    let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
    if !first {
        *now = None;
        return;
    }
    // SAFETY: the caller's frame.
    let at = unsafe { ((frame + FRAME_AT) as *const [f32; 3]).read_unaligned() };
    // Behind a menu nothing is known of the seat: the view stays as it was.
    if crate::vehicle::in_world() {
        let Some(Riding { vehicle, up, above }) = crate::vehicle::riding(at) else {
            *now = None;
            return;
        };
        let wanted = too_high(above);
        let when = Instant::now();
        let by = match &*now {
            Some(had) if had.vehicle == vehicle => followed(had.by, wanted, (when - had.when).as_secs_f32()),
            _ => {
                tracing::info!(above, lowered = wanted, "first person: a passenger's view");
                wanted
            }
        };
        *now = Some(Lowered { vehicle, by, up, when });
    }
    if let Some(Lowered { by, up, .. }) = &*now {
        let lower: [f32; 3] = std::array::from_fn(|i| at[i] - up[i] * by);
        // SAFETY: as above.
        unsafe { ((frame + FRAME_AT) as *mut [f32; 3]).write_unaligned(lower) };
    }
}

/// Whether the picture is the player's own view in first person, not a cutscene's or a cinematic camera's.
fn first_person() -> bool {
    if !crate::vehicle::in_world() {
        // With no player a save is loading: that picture is nobody's view.
        return crate::vehicle::has_player() && SHOWN.load(Ordering::Relaxed);
    }
    let state = VIEW_STATE.load(Ordering::Acquire);
    let now = state != 0 && !crate::vehicle::is_cinematic_camera_active() && {
        // SAFETY: [`install`]'s accessor, which takes no arguments and only looks its object up in a table.
        let object = unsafe { std::mem::transmute::<usize, extern "C" fn() -> usize>(state) }();
        // SAFETY: the live object's view mode.
        object != 0 && unsafe { ((object + VIEW_MODE_AT.load(Ordering::Relaxed)) as *const u32).read_unaligned() } == FIRST_PERSON
    };
    if SHOWN.swap(now, Ordering::Relaxed) != now {
        tracing::debug!(now, "first-person view");
    }
    now
}

unsafe extern "C" fn making_viewport(regs: *mut Regs) {
    // SAFETY: `callhook`'s saved registers.
    let regs = unsafe { &*regs };
    if regs.ret as usize != BASE.load(Ordering::Acquire) + MAIN_VIEWPORT_RETURN || regs.rdx == 0 {
        return;
    }
    // SAFETY: that call's camera frame, the title's copy on its caller's side, made anew each frame.
    let _ = std::panic::catch_unwind(|| unsafe {
        let first = first_person();
        frame(regs.rdx as usize, first);
        crate::fov::frame(regs.rdx as usize, first);
    });
}

/// Hooks the making of the main viewport. `state` and `mode_at` are `larp_game::hooks::FirstPerson`'s.
///
/// # Safety
/// `base` is the mapped image of build 1.0.2.1, of which no code runs yet, and `state` its accessor.
pub unsafe fn install(base: usize, state: usize, mode_at: usize) {
    VIEW_MODE_AT.store(mode_at, Ordering::Relaxed);
    VIEW_STATE.store(state, Ordering::Release);
    BASE.store(base, Ordering::Release);
    // SAFETY: the caller's image; the bytes, whole pushes, are checked first.
    match unsafe { callhook::hook_entry(base + VIEWPORT_FROM_FRAME, &VIEWPORT_FROM_FRAME_ENTRY, making_viewport) } {
        Ok(()) => tracing::info!("first person: the passenger's view can be lowered, and the field of view set"),
        Err(e) => tracing::warn!("first person: the passenger's view stays as the title has it, and the field of view slider does nothing: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_camera_above_the_eyes_comes_down() {
        // Measured in the pickup.
        assert!((too_high(0.282) - 0.162).abs() < 0.001);
        for fine in [EYES, 0.05, -0.4, f32::NAN] {
            assert_eq!(too_high(fine), 0.0);
        }
        assert_eq!(too_high(3.0), MOST);
    }

    #[test]
    fn a_moving_head_is_followed_smoothly() {
        assert_eq!(followed(0.1, 0.2, 0.0), 0.1);
        let step = followed(0.1, 0.2, 1.0 / 60.0);
        assert!((0.1..0.11).contains(&step), "{step}");
        assert!((followed(0.1, 0.2, 5.0) - 0.2).abs() < 0.001);
    }
}

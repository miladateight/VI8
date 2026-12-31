//! The lean key (`Shift`) leaves a police car's siren alone.
//!
//! In a vehicle with a siren the game's horn button handler also reads the lean (`INPUT_VEH_MOVE_UD`, a controller's left
//! stick): pushed forward past 0.65 it sounds the siren by hand, a slow wail that fades as the stick is let go. The lean's
//! key pushes it all the way. Only that one reading of it is changed here, so the key leans a police bike still, and a
//! controller's stick sounds the siren as before.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use crate::nitrous::now_ms;

/// The handler's reading of the lean, and the function it calls for it (an action's state, flags).
const HANDLER_READS_LEAN: usize = 0x382_23a5;
const ACTION_VALUE: usize = 0x501_bc80;
/// The game may see the lean for a moment after its key is let go.
const LINGERS_MS: u64 = 150;

static READ: AtomicUsize = AtomicUsize::new(0);
/// The forward lean is ours, not a controller's, until then.
static OURS_UNTIL: AtomicU64 = AtomicU64::new(0);

type ActionValue = unsafe extern "win64" fn(*const u8, u32) -> f32;

/// Before the title runs: the handler's reading goes through [`lean_for_siren`].
pub fn install(base: usize) {
    READ.store(base + ACTION_VALUE, Relaxed);
    // SAFETY: the mapped title, not running yet; `lean_for_siren` has the signature of the function called there.
    match unsafe { larp_loader::callhook::replace_call(base + HANDLER_READS_LEAN, base + ACTION_VALUE, lean_for_siren as *const () as usize) } {
        Ok(()) => tracing::info!("native input: the lean key does not sound a siren"),
        Err(e) => tracing::warn!(error = %e, "native input: the title's siren is not the expected one; the lean key sounds it"),
    }
}

/// Each frame: the lean our keys or the mouse give, forward negative.
pub fn leaned(value: f32) {
    if value < 0.0 {
        OURS_UNTIL.store(now_ms() + LINGERS_MS, Relaxed);
    }
}

/// The lean the siren gets: a forward one of ours is none.
fn passed(value: f32, now: u64, ours_until: u64) -> f32 {
    if value < 0.0 && now < ours_until { 0.0 } else { value }
}

/// In [`ACTION_VALUE`]'s place at [`HANDLER_READS_LEAN`].
unsafe extern "win64" fn lean_for_siren(action: *const u8, flags: u32) -> f32 {
    // SAFETY: the function called there, set before the call was changed, with what the title gives it.
    let value = unsafe { std::mem::transmute::<usize, ActionValue>(READ.load(Relaxed))(action, flags) };
    passed(value, now_ms(), OURS_UNTIL.load(Relaxed))
}

#[cfg(test)]
mod tests {
    use super::passed;

    #[test]
    fn only_our_forward_lean_is_kept_from_the_siren() {
        assert_eq!(passed(-1.0, 100, 250), 0.0, "the key held, or just let go");
        assert_eq!(passed(-1.0, 250, 250), -1.0, "a controller's stick");
        assert_eq!(passed(1.0, 100, 250), 1.0, "leaning back");
    }
}

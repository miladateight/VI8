//! The brake key backs up a motorcycle and a bicycle from a standstill.
//!
//! The title backs up by the front brake, a controller's LT. The rear brake, a button of its own there, takes any push off,
//! backwards too (`0x381df35`). The brake key is on both, so it stopped the bike and then held it. It is off the rear one
//! while the bike stands or rolls back; until then it brakes with both.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

use larp_hle::steering::{Kind, driven};

use crate::native_input::action_hash;
use crate::native_throttle::Meter;

/// Slower than this forwards, in metres a second, it is as good as standing.
const STANDS: f32 = 1.0;

static OFF: AtomicBool = AtomicBool::new(false);

/// The brakes a bike backs up by: a motorcycle's and a bicycle's.
pub fn brakes() -> &'static [u32; 2] {
    static H: OnceLock<[u32; 2]> = OnceLock::new();
    H.get_or_init(|| ["INPUT_VEH_BRAKE", "INPUT_VEH_PUSHBIKE_FRONT_BRAKE"].map(action_hash))
}

/// Each frame. `brake`: a key of [`brakes`] is held.
pub fn frame(brake: bool) {
    static METER: Mutex<Meter> = Mutex::new(Meter::new());
    let bike = driven() == Some(Kind::Bike);
    let speed = if bike {
        larp_hle::vehicle::motion().and_then(|m| METER.lock().unwrap_or_else(PoisonError::into_inner).step(m.handle, m.at, m.forward, Instant::now()))
    } else {
        None
    };
    let was = OFF.load(Relaxed);
    let off = bike && lets_go(was, brake, speed);
    if off && !was {
        tracing::info!(?speed, "native input: the brake key backs the bike up");
    }
    OFF.store(off, Relaxed);
}

/// Whether the rear brake is let go. `speed`: forwards; `None`: not known, and it stays as it `was`.
fn lets_go(was: bool, brake: bool, speed: Option<f32>) -> bool {
    brake && speed.map_or(was, |s| s < STANDS)
}

/// `action` is the rear brake, and its key does not reach it now.
pub fn masked(action: u32) -> bool {
    static REAR: OnceLock<u32> = OnceLock::new();
    OFF.load(Relaxed) && action == *REAR.get_or_init(|| action_hash("INPUT_VEH_PUSHBIKE_REAR_BRAKE"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_brakes_stop_it_and_the_front_one_backs_it_up() {
        assert!(!lets_go(false, true, Some(12.0)), "it brakes with both");
        assert!(lets_go(false, true, Some(0.2)), "it stands");
        assert!(lets_go(true, true, Some(-3.0)), "it rolls back");
        assert!(!lets_go(true, false, Some(0.0)), "the rear brake by a key of its own holds it");
    }

    #[test]
    fn with_no_speed_known_it_stays_as_it_was() {
        assert!(lets_go(true, true, None));
        assert!(!lets_go(false, true, None));
        assert!(!lets_go(true, false, None));
    }

    #[test]
    fn only_the_rear_brake_is_let_go() {
        OFF.store(true, Relaxed);
        assert!(masked(action_hash("INPUT_VEH_PUSHBIKE_REAR_BRAKE")));
        assert!(!brakes().iter().any(|&h| masked(h)) && !masked(action_hash("INPUT_VEH_HANDBRAKE")));
        OFF.store(false, Relaxed);
        assert!(!masked(action_hash("INPUT_VEH_PUSHBIKE_REAR_BRAKE")));
    }
}

//! VI8: the high beam on a key of its own (`HighBeam` in the bindings file), in anything on wheels: on with one press, off
//! with the next. The title has it only as a turn of its headlight button; the lights themselves take a script call.

use std::sync::{Mutex, OnceLock, PoisonError};

use larp_hle::steering::{Kind, driven};

use crate::item_use::{Native, PLAYER_PED_ID, fits, native};
use crate::native_input::{our_window_in_front, vk_down};

const VEHICLE_PED_IS_USING: Native = (0x4bf_5050, 0xe5d1_5782_9f6b_52fe);
const SET_VEHICLE_FULLBEAM: Native = (0x4a9_3480, 0x9408_ec23_8c9c_66b2);

#[derive(Debug, Default, PartialEq)]
struct State {
    held: bool,
    /// The vehicle whose high beam a key switched on.
    on: Option<[u64; 2]>,
}

impl State {
    /// A press in `vehicle`: whether its high beam goes on now.
    fn press(&mut self, vehicle: [u64; 2]) -> bool {
        self.on = (self.on != Some(vehicle)).then_some(vehicle);
        self.on.is_some()
    }
}

fn ready(base: usize) -> bool {
    static READY: OnceLock<bool> = OnceLock::new();
    *READY.get_or_init(|| {
        let fits = fits(base, &[PLAYER_PED_ID, VEHICLE_PED_IS_USING, SET_VEHICLE_FULLBEAM]);
        if !fits {
            tracing::warn!("native input: the title's high beam call is not the expected one; no high beam key");
        }
        fits
    })
}

/// Every frame, on the input update.
pub fn frame(base: usize) {
    static STATE: Mutex<State> = Mutex::new(State { held: false, on: None });
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let play = our_window_in_front() && larp_hle::native::mouse_captured();
    let held = play && crate::native_live::read(|live| live.high_beam.iter().any(|&vk| vk_down(vk)));
    let pressed = held && !state.held;
    state.held = held;
    if !pressed || base == 0 || !driven().is_some_and(|kind| !kind.flies() && kind != Kind::Boat) || !ready(base) {
        return;
    }
    let ped = native(base, PLAYER_PED_ID, &mut []);
    let vehicle = native(base, VEHICLE_PED_IS_USING, &mut [ped[0], ped[1], 0]);
    if vehicle[0] == 0 {
        return;
    }
    let on = state.press([vehicle[0], vehicle[1]]);
    native(base, SET_VEHICLE_FULLBEAM, &mut [vehicle[0], vehicle[1], u64::from(on)]);
    tracing::info!(on, "native input: high beam");
}

#[cfg(test)]
mod tests {
    use super::State;

    #[test]
    fn a_press_switches_it_on_and_off_and_another_vehicle_starts_dark() {
        let mut state = State::default();
        assert!(state.press([1, 2]) && !state.press([1, 2]) && state.press([1, 2]));
        assert!(state.press([3, 2]), "another car: its own lights go on, not off");
        assert!(!state.press([3, 2]));
    }
}

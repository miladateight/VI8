//! Talking to people from a vehicle (`VehicleInteract` held, the right mouse), against the vehicle menu: the title has
//! antagonizing on a controller's X, which is R here, and R held is the radio's menu. On a controller the two are apart (the
//! menu is the D-pad's left). So while the talk key is held in a vehicle, a press of a key that answers is the answer's alone,
//! until it is let go. The same R reloads there with a gun in the hand, which opened the radio too.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::native_input::{action_hash, our_window_in_front, vk_down};
use crate::native_live::{self, Live};

/// A controller's X and the answers on it.
const X_SOURCE: u32 = 0x3007;
const ANSWERS: [&str; 2] = ["INPUT_INTERACT_LOCKON_NEG", "INPUT_INTERACT_NEG"];

static IN_VEHICLE: AtomicBool = AtomicBool::new(false);
/// Per key: down at the last look, and the answer's press.
static DOWN: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
static OURS: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];

fn menu_hash() -> u32 {
    static H: OnceLock<u32> = OnceLock::new();
    *H.get_or_init(|| action_hash("INPUT_VEH_OPEN_VEHICLE_MENU"))
}

/// The keys that answer: the actions' own lines, and X's where a line does not take them off.
fn answers(live: &Live) -> Vec<u32> {
    let mut keys = Vec::new();
    for name in ANSWERS {
        let line = live.actions.get(&action_hash(name));
        keys.extend(line.iter().flat_map(|a| &a.keys).copied());
        if !line.is_some_and(|a| a.blocked) {
            keys.extend(live.buttons.get(&X_SOURCE).into_iter().flatten().copied());
        }
    }
    keys.sort_unstable();
    keys.dedup();
    keys
}

fn talk_keys(live: &Live) -> &[u32] {
    live.actions.get(&action_hash(native_live::VEHICLE_TALK)).map_or(&[], |a| &a.keys)
}

/// From each scan of the title's actions.
pub fn scan(active: impl Fn(u32) -> bool) {
    IN_VEHICLE.store(active(menu_hash()), Relaxed);
}

/// Whether the press stays (or becomes) the answer's: decided as the key goes down.
fn owns(ours: bool, was_down: bool, down: bool, talking: bool) -> bool {
    down && (ours || (!was_down && talking))
}

/// Each frame, before the keys are fed.
pub fn step() {
    let front = our_window_in_front() && larp_hle::native::mouse_captured();
    native_live::read(|live| {
        let talking = front && IN_VEHICLE.load(Relaxed) && talk_keys(live).iter().any(|&vk| vk_down(vk));
        for vk in answers(live) {
            let at = (vk & 0xff) as usize;
            let down = front && vk_down(vk);
            let ours = owns(OURS[at].load(Relaxed), DOWN[at].swap(down, Relaxed), down, talking);
            if OURS[at].swap(ours, Relaxed) != ours && ours {
                tracing::info!(key = vk, "native input: an answer from the vehicle, not the vehicle menu");
            }
        }
    });
}

/// `vk` does not open the vehicle menu now.
pub fn masked(action: u32, vk: u32) -> bool {
    action == menu_hash() && OURS[(vk & 0xff) as usize].load(Relaxed)
}

#[cfg(test)]
mod tests {
    use super::{answers, owns, talk_keys};
    use crate::native_input::{DEFAULT_BINDINGS, action_hash, pad_source};
    use crate::native_live::parse;

    #[test]
    fn r_answers_while_the_talk_key_is_held_and_opens_the_menu_otherwise() {
        // Radio as always.
        assert!(!owns(false, false, true, false));
        // Pressed while talking: the answer's, also after the talk key is let go, until R is.
        assert!(owns(false, false, true, true));
        assert!(owns(true, true, true, false));
        assert!(!owns(true, true, false, false));
        // The menu was open already: R held before the talk key stays the menu's.
        assert!(!owns(false, true, true, true));
    }

    #[test]
    fn the_keys_come_from_the_players_own_lines() {
        let live = parse("X = R\nVehicleInteract = Mouse2\n", pad_source);
        assert_eq!((answers(&live), talk_keys(&live)), (vec![0x52], &[2][..]));
        let live = parse("X = R\nINPUT_INTERACT_LOCKON_NEG = none, G\nINPUT_INTERACT_NEG = none, G\n", pad_source);
        assert_eq!(answers(&live), vec![0x47]);
        let live = parse(DEFAULT_BINDINGS, pad_source);
        assert!(!answers(&live).is_empty() && !talk_keys(&live).is_empty());
        assert!(live.actions.contains_key(&action_hash("INPUT_VEH_OPEN_VEHICLE_MENU")));
    }
}

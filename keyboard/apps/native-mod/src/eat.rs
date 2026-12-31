//! Eating, drinking and smoking (a tap for a bite, held to the end). The title has an action for it on foot
//! (`INPUT_0x7E29E406`, on all the time there) and one in a vehicle (`INPUT_0xB3FAEC5A`, on only while there is something in
//! the hand for it, on foot as well). On foot both have their lines' keys; in a vehicle, where that key (Q) opens the vehicle
//! menu, they have `VehicleEat`'s, or with that empty their own. The radio on foot (`INPUT_PLAYER_MENU`) is on in a vehicle
//! too: it does not hear `VehicleEat` there, nor on foot a key it shares with eating while there is something to eat.
//!
//! On a controller cover and eating are both RB, so with something to eat or smoke in the hand the title refuses to start
//! cover ([`REFUSED`]), and of what one button could start it keeps only the first, which is eating ([`LOST`]). With eating
//! on a key cover does not have, both are undone.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

use crate::native_input::{action_hash, our_window_in_front, vk_down};
use crate::native_live::{self, Live, Standin};

/// The title's actions, whose names are not known: on foot, and in a vehicle.
const EAT_ON_FOOT: u32 = 0x7e29_e406;
const EAT: u32 = 0xb3fa_ec5a;
/// Their lines.
const LINES: [&str; 2] = ["INPUT_0x7E29E406", "INPUT_0xB3FAEC5A"];
const IN_VEHICLE_LINE: &str = "VehicleEat";
/// The title's "not with this in the hand" (who, whether eating or smoking is offered now), and where it asks that before cover.
const IN_THE_WAY: usize = 0xcd_cc50;
const REFUSED: [usize; 3] = [0xcd_c946, 0x204_09d2, 0x204_0c69];
static IN_THE_WAY_AT: AtomicUsize = AtomicUsize::new(0);
type InTheWay = unsafe extern "win64" fn(*const u8, u32) -> u32;
/// The title's "this one cannot start, because" (what is offered, why), and where it says so to all but the first of what
/// one button could start. Cover's kind, and where a kind is.
const CANNOT: usize = 0x1a_e630;
const LOST: usize = 0x55_db9f;
const COVER_KIND: u32 = 0x58a4_ad48;
const KIND: usize = 0x24;
static CANNOT_AT: AtomicUsize = AtomicUsize::new(0);
type Cannot = unsafe extern "win64" fn(*mut u8, u32);

/// The vehicle menu can be opened: in a vehicle.
static IN_VEHICLE: AtomicBool = AtomicBool::new(false);
/// The vehicle's key went down in a vehicle, and is held.
static HELD: AtomicBool = AtomicBool::new(false);
/// There is something to eat, drink or smoke in the hand.
static READY: AtomicBool = AtomicBool::new(false);
/// The key on foot went down on foot while there was, and is held.
static HELD_ON_FOOT: AtomicBool = AtomicBool::new(false);

/// Before the title runs.
pub fn install(base: usize) {
    IN_THE_WAY_AT.store(base + IN_THE_WAY, Relaxed);
    CANNOT_AT.store(base + CANNOT, Relaxed);
    for site in REFUSED {
        // SAFETY: the mapped title, not running yet; `in_the_way` has the signature of the function called there.
        if let Err(e) = unsafe { larp_loader::callhook::replace_call(base + site, base + IN_THE_WAY, in_the_way as *const () as usize) } {
            tracing::warn!(error = %e, "native input: cover's refusal is not the expected one; no cover with something to eat in the hand");
        }
    }
    // SAFETY: the mapped title, not running yet; `lost` has the signature of the function called there.
    if let Err(e) = unsafe { larp_loader::callhook::replace_call(base + LOST, base + CANNOT, lost as *const () as usize) } {
        tracing::warn!(error = %e, "native input: cover's contest is not the expected one; no cover with something to eat in the hand");
    }
}

/// With something to eat in the hand, by the keys, and eating on a key cover does not have.
fn cover_is_free() -> bool {
    READY.load(Relaxed) && !larp_hle::native::on_pad() && native_live::read(apart)
}

/// In [`IN_THE_WAY`]'s place at [`REFUSED`].
unsafe extern "win64" fn in_the_way(who: *const u8, offered: u32) -> u32 {
    // SAFETY: the title's own function and arguments.
    let refused = unsafe { std::mem::transmute::<usize, InTheWay>(IN_THE_WAY_AT.load(Relaxed))(who, offered) };
    if refused & 0xff == 0 || !cover_is_free() {
        return refused;
    }
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        tracing::info!(offered = offered & 0xff, "native input: cover not refused with something to eat in the hand");
    }
    0
}

/// In [`CANNOT`]'s place at [`LOST`]: cover stays on offer beside eating.
unsafe extern "win64" fn lost(offered: *mut u8, why: u32) {
    // SAFETY: what the title just looked at, and its own function.
    unsafe {
        if offered.add(KIND).cast::<u32>().read_unaligned() != COVER_KIND || !cover_is_free() {
            std::mem::transmute::<usize, Cannot>(CANNOT_AT.load(Relaxed))(offered, why);
            return;
        }
    }
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        tracing::info!("native input: cover stays on offer beside eating");
    }
}

/// No key both eats on foot and takes cover.
fn apart(live: &Live) -> bool {
    let cover = Standin { button: 0x300b, action: action_hash("INPUT_COVER"), own: true };
    !keys_on_foot(live).iter().any(|&key| cover.held(live, true, false, |vk| vk == key))
}

fn eats(action: u32) -> bool {
    action == EAT || action == EAT_ON_FOOT
}

fn keys_on_foot(live: &Live) -> &[u32] {
    live.actions.get(&EAT_ON_FOOT).map_or(&[], |a| &a.keys)
}

fn menu_hash() -> u32 {
    static H: OnceLock<u32> = OnceLock::new();
    *H.get_or_init(|| action_hash("INPUT_VEH_OPEN_VEHICLE_MENU"))
}

fn radio_hash() -> u32 {
    static H: OnceLock<u32> = OnceLock::new();
    *H.get_or_init(|| action_hash("INPUT_PLAYER_MENU"))
}

/// Whether the key's press is this one's: decided as it goes down, so it lasts to the end whatever the title turns off
/// meanwhile, and a key held from before the vehicle stays what it was.
fn hold(held: bool, was_down: bool, down: bool, now: bool) -> bool {
    down && (held || (!was_down && now))
}

/// From each scan of the title's actions: whether each is on.
pub fn scan(active: impl Fn(u32) -> bool) {
    IN_VEHICLE.store(active(menu_hash()), Relaxed);
    READY.store(active(EAT), Relaxed);
}

/// Each frame, before the keys are fed.
pub fn step() {
    static DOWN: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
    let ours = our_window_in_front() && larp_hle::native::mouse_captured();
    let any = |keys: &[u32]| ours && keys.iter().any(|&vk| vk_down(vk));
    let (vehicle, foot) = native_live::read(|live| (any(&live.vehicle_eat), any(keys_on_foot(live))));
    let in_vehicle = IN_VEHICLE.load(Relaxed);
    let held = hold(HELD.load(Relaxed), DOWN[0].swap(vehicle, Relaxed), vehicle, in_vehicle);
    if HELD.swap(held, Relaxed) != held {
        tracing::info!(on = held, "native input: eating key in a vehicle");
    }
    let held = hold(HELD_ON_FOOT.load(Relaxed), DOWN[1].swap(foot, Relaxed), foot, !in_vehicle && READY.load(Relaxed));
    if HELD_ON_FOOT.swap(held, Relaxed) != held {
        tracing::info!(on = held, "native input: eating key on foot");
    }
}

/// The vehicle's key holds `standin` now.
pub fn holds(standin: Standin) -> bool {
    HELD.load(Relaxed) && standin.action == EAT
}

/// `vk` does not work `action` now.
pub fn masked(live: &Live, action: u32, vk: u32) -> bool {
    (IN_VEHICLE.load(Relaxed) || HELD.load(Relaxed)) && masked_in_vehicle(live, action, vk)
        || HELD_ON_FOOT.load(Relaxed) && masked_on_foot(live, action, vk)
}

fn masked_on_foot(live: &Live, action: u32, vk: u32) -> bool {
    action == radio_hash() && keys_on_foot(live).contains(&vk)
}

fn masked_in_vehicle(live: &Live, action: u32, vk: u32) -> bool {
    !live.vehicle_eat.is_empty() && (eats(action) || action == radio_hash() && live.vehicle_eat.contains(&vk))
}

/// The key a prompt for `action` shows in place of its own line's.
pub fn prompt_key(live: &Live, action: u32) -> Option<u32> {
    if !eats(action) || !IN_VEHICLE.load(Relaxed) {
        return None;
    }
    live.vehicle_eat.first().copied()
}

/// The lines as they are added to a file (`text`) from before them: on the keys that ate until then, RB's.
pub fn keep_key(text: &str, line: &str) -> String {
    let rb = text.lines().filter_map(|l| l.split(['#', ';']).next()?.split_once('=')).filter(|(name, _)| name.trim().eq_ignore_ascii_case("RB")).last();
    let Some((_, keys)) = rb else { return line.to_owned() };
    let keys = keys.trim();
    let own = |name: &str| if keys.is_empty() { format!("{name} = none\n") } else { format!("{name} = none, {keys}\n") };
    line.lines()
        .map(|l| match LINES.iter().find(|name| l.starts_with(**name)) {
            Some(name) => own(name),
            // The new key is asked about ([`crate::migrate`]).
            None if l.starts_with(IN_VEHICLE_LINE) => format!("{IN_VEHICLE_LINE} = {keys}\n"),
            None => format!("{l}\n"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{EAT, EAT_ON_FOOT, apart, hold, keep_key, masked_in_vehicle, masked_on_foot, menu_hash, radio_hash};
    use crate::native_input::{DEFAULT_BINDINGS, pad_source};
    use crate::native_live::{Standin, parse};

    const RB: u32 = 0x300b;
    const Q: u32 = b'Q' as u32;
    const Y: u32 = b'Y' as u32;

    #[test]
    fn on_foot_q_eats_and_takes_cover() {
        let live = parse(DEFAULT_BINDINGS, pad_source);
        for standin in [Standin { button: RB, action: EAT, own: true }, Standin { button: RB, action: EAT_ON_FOOT, own: true }, Standin { button: RB, action: 0, own: false }] {
            assert!(standin.held(&live, true, false, |vk| vk == Q) && !standin.held(&live, true, false, |vk| vk == Y));
        }
        assert!(live.actions[&radio_hash()].keys == [Y]);
    }

    #[test]
    fn eating_moved_to_y_leaves_q_the_cover() {
        let moved = parse(&DEFAULT_BINDINGS.replace("INPUT_0x7E29E406 = none, Q", "INPUT_0x7E29E406 = none, Y").replace("INPUT_0xB3FAEC5A = none, Q", "INPUT_0xB3FAEC5A = none, Y"), pad_source);
        for action in [EAT, EAT_ON_FOOT] {
            let eat = Standin { button: RB, action, own: true };
            assert!(eat.held(&moved, true, false, |vk| vk == Y) && !eat.held(&moved, true, false, |vk| vk == Q));
        }
        assert!(Standin { button: RB, action: 0, own: false }.held(&moved, true, false, |vk| vk == Q));
        assert!(apart(&moved) && !apart(&parse(DEFAULT_BINDINGS, pad_source)));
        assert!(masked_on_foot(&moved, radio_hash(), Y) && !masked_on_foot(&moved, EAT_ON_FOOT, Y));
        assert!(!masked_on_foot(&parse(DEFAULT_BINDINGS, pad_source), radio_hash(), Y));
    }

    #[test]
    fn in_a_vehicle_y_eats_and_q_is_the_menu() {
        let live = parse(DEFAULT_BINDINGS, pad_source);
        assert_eq!(live.vehicle_eat, [Y]);
        assert!(masked_in_vehicle(&live, EAT, Q) && masked_in_vehicle(&live, EAT_ON_FOOT, Q) && masked_in_vehicle(&live, radio_hash(), Y));
        assert!(!masked_in_vehicle(&live, menu_hash(), Q) && live.actions[&menu_hash()].keys == [Q]);
        let off = parse(&DEFAULT_BINDINGS.replace("VehicleEat = Y", "VehicleEat ="), pad_source);
        assert!(!masked_in_vehicle(&off, EAT, Q) && !masked_in_vehicle(&off, radio_hash(), Y));
    }

    #[test]
    fn a_press_is_what_it_was_as_it_went_down() {
        assert!(hold(false, false, true, true));
        assert!(hold(true, true, true, false), "eaten to the end");
        assert!(!hold(false, true, true, true), "held since before the vehicle");
        assert!(!hold(true, true, false, true));
    }

    #[test]
    fn an_older_file_keeps_its_eating_key() {
        let line = "# Eating.\nINPUT_0x7E29E406 = none, Q\nINPUT_0xB3FAEC5A = none, Q\nVehicleEat = Y\n";
        assert_eq!(keep_key("RS = C\r\n rb = J, Mouse4 # mine\r\n", line), "# Eating.\nINPUT_0x7E29E406 = none, J, Mouse4\nINPUT_0xB3FAEC5A = none, J, Mouse4\nVehicleEat = J, Mouse4\n");
        assert_eq!(keep_key("RB =\n", line), "# Eating.\nINPUT_0x7E29E406 = none\nINPUT_0xB3FAEC5A = none\nVehicleEat = \n");
        assert_eq!(keep_key("#RB = J\nLS = K\n", line), line);
    }
}

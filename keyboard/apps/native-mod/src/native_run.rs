//! A jog and a sprint by the mouse wheel (`WalkUpTo`), and past what the title allows indoors, hand in hand and in some
//! missions (`RunAnywhere`): there the sprint key held is a sprint too, or no faster than the bar (`SprintKeyLimit`).
//!
//! The title holds everybody to a walk in most buildings. One of its own flags on a character ([`NO_CAP`]) is asked before
//! it does, and lifts that. How fast the character then goes is held by the least and the most speed a script can give
//! one, both the same: 1 is a walk, 3 a sprint. The idea of the flag is SimpleIndoorSprint's.
//!
//! Two who hold hands are held to a walk too, anywhere. There the one led is given the same speed, or it would be dragged.

use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use larp_hle::throttle::Stage;

use crate::item_use::{Native, PLAYER_PED_ID, fits, native};
use crate::native_input::{copy, rd_u32, rd_u64};
use crate::native_pace::Place;
use crate::nitrous::calls;

const INTERIOR_OF: Native = (0x3e8_5e00, 0xa89b_909e_4be8_9767);
const GET_FLAG: Native = (0x4bc_c150, 0x376d_4aec_811a_cee7);
const SET_FLAG: Native = (0x4bd_8670, 0x40be_3b9c_e6ec_01b3);
const SET_MOST: Native = (0x4bd_9930, 0xbd88_2d14_6bfe_0d2d);
const SET_LEAST: Native = (0x4bd_a030, 0x966c_42a6_58e1_b4e8);
const CLEAR_MOST: Native = (0x4bc_7ee0, 0x213b_0a1d_34b2_79b2);
const CLEAR_LEAST: Native = (0x4bc_8200, 0xe15f_c0e5_0d63_2a34);
/// What `SET_MOST` calls: a character's entity from its handle, its work, and in that one the entity's part it writes.
const ENTITY_OF: usize = 0x526_e340;
const SET_WORK: usize = 0x4be_0bd0;
const PART_OF: usize = 0x4d9_f7c0;
/// In that part: the most and the least a script gave, and whether it did.
const SPEEDS: u64 = 0x14e0;
/// Each frame the title makes the most a sprint again and the least nothing, where neither was a script's: the tests of
/// that. Its own limits (focus) are written with no such mark, and end by this.
const RESET: usize = 0x4fd_5cf3;
/// The mark of a speed held by us, where a script's is 1. The title only asks whether there is one. So a limit of its own
/// written over ours is not taken for a script's, which would last.
const OURS: u8 = 2;
/// And the speed the title goes for by the stick.
const WANTED: u64 = 0x14d0;
/// And there: what the two who hold hands share. 0: no hand is held. It begins with their two entities.
const HANDS: u64 = 0x1db8;
/// A character's handle from its entity, as `PLAYER_PED_ID`'s own function has it made: where that is, and its last lines.
const HANDLE_OF: usize = 0x2a_6520;
const PLAYER_HANDLE: usize = 0x517_2957;

/// The character's flag that lifts the cap.
const NO_CAP: u64 = 535;
pub const SPRINT: f32 = 3.0;

/// How often the title is asked where the character is.
const ASKS: Duration = Duration::from_millis(60);
/// Between two rooms the title may have none for a moment.
const DOORWAY: Duration = Duration::from_millis(500);

struct State {
    /// The last answer, and since when.
    asked: Option<Instant>,
    /// When it last was a building.
    inside: Option<Instant>,
    /// There is no character.
    nobody: bool,
    /// What a mission allows the character.
    mission: Place,
    /// The character whose cap is off by us.
    lifted: Option<[u64; 2]>,
    /// The speeds we hold characters at: the player, and who is led by the hand.
    held: [Option<Held>; 2],
    /// Those that could not be let go: the part of the character that has them was away. Kept until it is back, or the
    /// character would stay at that speed, and it would count as a mission's.
    owed: Vec<Held>,
    /// A hand is held.
    hands: bool,
    /// What was last told of where the character is.
    told: Option<(Place, bool, bool)>,
}

#[derive(Clone, Copy)]
struct Held {
    ped: [u64; 2],
    speed: f32,
    /// What a script had given it, to be put back.
    before: [Option<f32>; 2],
}

static STATE: Mutex<State> = Mutex::new(State { asked: None, inside: None, nobody: true, mission: Place::Open, lifted: None, held: [None; 2], owed: Vec::new(), hands: false, told: None });

fn ready(base: usize) -> bool {
    static READY: OnceLock<bool> = OnceLock::new();
    base != 0
        && *READY.get_or_init(|| {
            let fits = fits(base, &[PLAYER_PED_ID, INTERIOR_OF, GET_FLAG, SET_FLAG, SET_MOST, SET_LEAST, CLEAR_MOST, CLEAR_LEAST])
                && calls(base, SET_MOST.0 + 0x43, ENTITY_OF)
                && calls(base, SET_MOST.0 + 0x53, SET_WORK)
                && calls(base, SET_WORK + 0x19, PART_OF)
                && copy((base + PLAYER_HANDLE) as u64, 7).is_some_and(|b| b == [0x41, 0xb8, 2, 0, 0, 0, 0xe9])
                && copy((base + PLAYER_HANDLE + 7) as u64, 4)
                    .is_some_and(|b| PLAYER_HANDLE as i64 + 11 + i64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]])) == HANDLE_OF as i64)
                && copy((base + SET_WORK + 0x23) as u64, 7).is_some_and(|b| b == [0xc6, 0x80, 0xe8, 0x14, 0, 0, 1])
                && copy((base + RESET) as u64, 6).is_some_and(|b| b == [0x80, 0x79, 0x38, 0, 0x75, 0x07])
                && copy((base + RESET + 13) as u64, 4).is_some_and(|b| b == [0x80, 0x79, 0x39, 0]);
            if !fits {
                tracing::warn!("native input: the title's walking calls are not the expected ones; no jog or sprint by the wheel");
            }
            fits
        })
}

fn player(base: usize) -> [u64; 2] {
    let ped = native(base, PLAYER_PED_ID, &mut []);
    [ped[0], ped[1]]
}

fn entity(base: usize, ped: [u64; 2]) -> u64 {
    // SAFETY: a call `SET_MOST` makes (checked in `ready`), with what it gives it: the handle's copy.
    let entity_of: extern "win64" fn(*const [u64; 2]) -> u64 = unsafe { std::mem::transmute(base + ENTITY_OF) };
    if ped[0] == 0 { 0 } else { entity_of(&ped) }
}

/// The part of a character's entity that moves it. 0: it has none.
fn part(base: usize, entity: u64) -> u64 {
    let Some(id) = Some(entity).filter(|&e| e != 0).and_then(|e| copy(e + 0x9c, 4)) else { return 0 };
    // SAFETY: the other one, with the entity's +0x9c.
    let part_of: extern "win64" fn(u32) -> u64 = unsafe { std::mem::transmute(base + PART_OF) };
    part_of(rd_u32(&id, 0))
}

/// The most and least speed the character was given, if it was, and whose each is by its mark.
fn given(base: usize, ped: [u64; 2]) -> [Option<(f32, u8)>; 2] {
    let part = part(base, entity(base, ped));
    if part == 0 {
        return [None; 2];
    }
    copy(part + SPEEDS, 10).map_or([None; 2], |b| read_given(&b))
}

/// The two of the hold an entity is in, if it is in one.
fn couple(base: usize, entity: u64) -> Option<[u64; 2]> {
    let part = part(base, entity);
    let shared = if part == 0 { 0 } else { copy(part + HANDS, 8).map_or(0, |b| rd_u64(&b, 0)) };
    if shared == 0 { None } else { copy(shared, 16).map(|b| [rd_u64(&b, 0), rd_u64(&b, 8)]) }
}

/// The player holds hands.
pub fn hand_held(base: usize) -> bool {
    if !ready(base) {
        return false;
    }
    let own = entity(base, player(base));
    own != 0 && couple(base, own).is_some_and(|two| two.contains(&own))
}

/// Who the character holds hands with. Whether it does, and the other one's handle if that one is as sure.
fn hand_in_hand(base: usize, ped: [u64; 2]) -> (bool, Option<[u64; 2]>) {
    let hands = |entity: u64| couple(base, entity);
    let own = entity(base, ped);
    let Some(two) = hands(own) else { return (false, None) };
    let other = other_of(two, own).filter(|&o| hands(o).is_some_and(|two| other_of(two, o) == Some(own)));
    let handle = other.map(|other| {
        let mut handle = [0u64; 2];
        // SAFETY: the title's own way from an entity to its handle (checked in `ready`), for one just read from the title.
        let handle_of: extern "win64" fn(u64, *mut [u64; 2], u32) = unsafe { std::mem::transmute(base + HANDLE_OF) };
        handle_of(other, &raw mut handle, 2);
        handle
    });
    (true, handle.filter(|h| h[0] != 0))
}

/// The one of `two` that is not `own`, `own` being the other.
fn other_of([a, b]: [u64; 2], own: u64) -> Option<u64> {
    match own {
        _ if a == own && b != 0 && b != own => Some(b),
        _ if b == own && a != 0 && a != own => Some(a),
        _ => None,
    }
}

fn read_given(b: &[u8]) -> [Option<(f32, u8)>; 2] {
    let speed = |n: usize| f32::from_le_bytes([b[n * 4], b[n * 4 + 1], b[n * 4 + 2], b[n * 4 + 3]]);
    [0, 1].map(|n| (b[8 + n] != 0).then(|| (speed(n), b[8 + n])))
}

/// What of the speeds a character is `given` is a script's own: now, or from before those `held` by us.
fn by_script(given: [Option<(f32, u8)>; 2], held: Option<Held>) -> [Option<f32>; 2] {
    [0, 1].map(|n| match given[n] {
        Some((_, OURS)) => held.and_then(|h| h.before[n]),
        other => other.map(|(speed, _)| speed),
    })
}

/// The title's own limit under the speed we hold, written over it since the last frame.
fn passing([most, _]: [Option<(f32, u8)>; 2], speed: f32) -> Option<f32> {
    most.filter(|&(most, whose)| whose == OURS && most < speed).map(|(most, _)| most)
}

/// The most a mission allows. A least of nothing is no limit.
fn allowed([most, least]: [Option<f32>; 2]) -> Place {
    most.or(least.filter(|&s| s >= 1.0)).map_or(Place::Open, Place::at_most)
}

fn let_speed_go(base: usize, state: &mut State) {
    let State { held, owed, .. } = state;
    for held in held {
        let_one_go(base, held, owed);
    }
}

/// What is still owed, for the characters whose part is back. One that is gone took it along.
fn pay(base: usize, state: &mut State) {
    if state.owed.is_empty() {
        return;
    }
    for owed in std::mem::take(&mut state.owed) {
        // Held again since: that has what was there before.
        let held = state.held.iter().flatten().any(|h| h.ped == owed.ped);
        let whose = entity(base, owed.ped);
        if held || whose == 0 {
            continue;
        }
        if part(base, whose) == 0 {
            state.owed.push(owed);
        } else {
            let_one_go(base, &mut Some(owed), &mut state.owed);
        }
    }
    if state.owed.is_empty() {
        tracing::info!("native input: a walking speed that was still owed is let go");
    }
}

fn let_one_go(base: usize, held: &mut Option<Held>, owed: &mut Vec<Held>) {
    let Some(Held { ped, speed, before }) = held.take() else { return };
    let whose = entity(base, ped);
    if whose != 0 && part(base, whose) == 0 {
        tracing::info!(speed, "native input: a walking speed cannot be let go yet");
        owed.retain(|o| o.ped != ped);
        owed.push(Held { ped, speed, before });
        return;
    }
    let now = given(base, ped);
    // The values as they were too, whoever reads them. One a script has changed since is the script's.
    for (n, whole, set, clear) in [(0, SPRINT, SET_MOST, CLEAR_MOST), (1, 0.0f32, SET_LEAST, CLEAR_LEAST)] {
        if now[n].is_some_and(|(_, whose)| whose == OURS) {
            native(base, set, &mut [ped[0], ped[1], u64::from(before[n].unwrap_or(whole).to_bits())]);
            if before[n].is_none() {
                native(base, clear, &mut [ped[0], ped[1]]);
            }
        }
    }
}

fn hold(base: usize, held: &mut Option<Held>, owed: &mut Vec<Held>, ped: [u64; 2], speed: f32) {
    if held.is_some_and(|h| h.ped != ped) {
        let_one_go(base, held, owed);
    }
    // Without its part nothing can be set, and what we hold it at is still to be let go.
    let part = part(base, entity(base, ped));
    if part == 0 {
        return;
    }
    let now = given(base, ped);
    // One still owed is ours too.
    let ours = held.or_else(|| owed.iter().position(|o| o.ped == ped).map(|n| owed.swap_remove(n)));
    let before = by_script(now, ours);
    let passing = ours.and_then(|h| passing(now, h.speed));
    *held = Some(Held { ped, speed, before });
    // While the title has a limit of its own the least is not above it.
    for (n, which, speed) in [(0, SET_MOST, speed), (1, SET_LEAST, passing.map_or(speed, |p| p.min(speed)))] {
        native(base, which, &mut [ped[0], ped[1], u64::from(speed.to_bits())]);
        // SAFETY: the mark the call just wrote in the character's part (checked in `ready`), on the title's own thread.
        unsafe { ((part + SPEEDS + 8 + n) as *mut u8).write(OURS) };
    }
}

fn put_cap_back(base: usize, state: &mut State) {
    if let Some(ped) = state.lifted.take() {
        native(base, SET_FLAG, &mut [ped[0], ped[1], NO_CAP, 0]);
        tracing::info!("native input: running where the title walks is off again");
    }
}

/// Where the character is. Each frame on foot.
pub fn place(base: usize, now: Instant) -> Place {
    if !ready(base) {
        return Place::Plain;
    }
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    pay(base, &mut state);
    if state.asked.is_none_or(|t| now.saturating_duration_since(t) >= ASKS) {
        state.asked = Some(now);
        let ped = player(base);
        let indoors = ped[0] != 0 && native(base, INTERIOR_OF, &mut [ped[0], ped[1]])[0] as i32 != 0;
        let given = given(base, ped);
        let [most, least] = by_script(given, state.held[0].filter(|h| h.ped == ped).or_else(|| state.owed.iter().copied().find(|o| o.ped == ped)));
        let (hands, other) = hand_in_hand(base, ped);
        if std::mem::replace(&mut state.hands, hands) != hands {
            tracing::info!(on = hands, other = other.is_some(), ?given, "native input: hand in hand");
        }
        state.nobody = ped[0] == 0;
        let mission = allowed([most, least]);
        if std::mem::replace(&mut state.mission, mission) != mission {
            tracing::info!(?mission, ?most, ?least, "native input: a mission's own walking speed");
        }
        if indoors || hands {
            state.inside = Some(now);
        }
        if state.told.replace((mission, indoors, hands)) != Some((mission, indoors, hands)) {
            tracing::info!(indoors, hands, ?mission, "native input: what holds the character to a walk");
        }
    }
    match state.inside {
        _ if state.nobody => Place::Plain,
        Some(t) if now.saturating_duration_since(t) < DOORWAY => Place::Held(Stage::Walk),
        _ => state.mission,
    }
}

/// The speed the title goes for, while we hold none.
pub fn wanted(base: usize) -> Option<f32> {
    if !ready(base) || STATE.lock().unwrap_or_else(PoisonError::into_inner).held[0].is_some() {
        return None;
    }
    let part = part(base, entity(base, player(base)));
    let b = Some(part).filter(|&p| p != 0).and_then(|p| copy(p + WANTED, 4))?;
    Some(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// The cap is off, and the character held at `speed` (1 to 3) if there is one: none while it stands or aims.
pub fn run(base: usize, speed: Option<f32>) {
    if !ready(base) {
        return;
    }
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let ped = player(base);
    if state.lifted.is_some_and(|p| p != ped) {
        let_speed_go(base, &mut state);
        put_cap_back(base, &mut state);
    }
    if ped[0] == 0 {
        return;
    }
    pay(base, &mut state);
    let (hands, other) = hand_in_hand(base, ped);
    if native(base, GET_FLAG, &mut [ped[0], ped[1], NO_CAP])[0] as u8 == 0 {
        native(base, SET_FLAG, &mut [ped[0], ped[1], NO_CAP, 1]);
        if state.lifted.replace(ped).is_none() {
            tracing::info!(took = native(base, GET_FLAG, &mut [ped[0], ped[1], NO_CAP])[0] as u8 != 0, hands, "native input: running where the title walks");
        }
    }
    match speed {
        Some(speed) => {
            let State { held: [own, led], owed, .. } = &mut *state;
            hold(base, own, owed, ped, speed);
            match other {
                Some(other) => hold(base, led, owed, other, speed),
                None => let_one_go(base, led, owed),
            }
        }
        None => let_speed_go(base, &mut state),
    }
}

/// All of it as the title has it.
pub fn stop(base: usize) {
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    pay(base, &mut state);
    if state.held.iter().any(Option::is_some) || state.lifted.is_some() {
        let_speed_go(base, &mut state);
        put_cap_back(base, &mut state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_other_hand_is_the_one_that_is_not_ours() {
        assert_eq!([other_of([1, 2], 1), other_of([2, 1], 1)], [Some(2); 2]);
        assert_eq!([other_of([2, 3], 1), other_of([1, 0], 1), other_of([1, 1], 1), other_of([0, 0], 0)], [None; 4]);
    }

    #[test]
    fn a_missions_own_speed_is_told_from_ours() {
        let part = |most: f32, least: f32, on: [u8; 2]| read_given(&[&most.to_le_bytes()[..], &least.to_le_bytes(), &on].concat());
        assert_eq!(part(1.0, 0.0, [0, 0]), [None, None]);
        assert_eq!([passing(part(1.0, 2.5, [OURS, OURS]), 2.5), passing(part(2.5, 2.5, [OURS, OURS]), 2.5), passing(part(1.0, 2.5, [1, OURS]), 2.5)], [Some(1.0), None, None]);
        assert_eq!([allowed([Some(1.0), None]), allowed([None, Some(0.0)]), allowed([None; 2])], [Place::Held(Stage::Walk), Place::Open, Place::Open]);
        let ours = |before| Some(Held { ped: [1, 2], speed: 2.5, before });
        assert_eq!(by_script(part(1.0, 0.0, [1, 0]), None), [Some(1.0), None], "held to a walk");
        assert_eq!(by_script(part(2.5, 2.5, [OURS, OURS]), ours([None; 2])), [None; 2], "ours");
        assert_eq!(by_script(part(1.0, 2.5, [OURS, OURS]), ours([None; 2])), [None; 2], "the title's own over ours, as focus does");
        assert_eq!(by_script(part(2.5, 2.5, [1, OURS]), ours([None; 2])), [Some(2.5), None], "a script's, the same as ours");
        assert_eq!(by_script(part(2.5, 2.5, [OURS, OURS]), ours([Some(1.25), None])), [Some(1.25), None], "it still is the mission's");
        assert_eq!(by_script(part(1.0, 2.5, [1, OURS]), ours([None; 2])), [Some(1.0), None], "changed since");
    }
}

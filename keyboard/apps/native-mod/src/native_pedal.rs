//! A bicycle's speed by the mouse wheel, on the pace's own scale ([`crate::native_pace`]), and its sprint by a key.
//!
//! The title has two ways to pedal, by whichever it thinks is in use ([`BY_CONTROLLER`]). By a keyboard
//! (`INPUT_VEH_PUSHBIKE_PEDAL`, `..._SPRINT`) the pedal key held is the normal pace, and only pressing it over and over is
//! faster: the sprint key next to nothing. By a controller (`..._ALT`, on RT and A) both held is a sprint. Shift leans
//! forward too, by a pretend stick, and only that made it a controller now and then. So with keys it always pedals as by a
//! controller ([`by_controller`]). Which of the two pairs of actions it reads stays its own choice: the controller's are
//! dead while a keyboard is in use. Both pairs are told the same ([`told`]).
//!
//! How hard the rider pedals is a number of the title's ([`PEDAL`] works it out): 1 is easy, 1.5 the pedal held, and more
//! than that a sprint, 2 with both held. The keys stay whole, and the vehicle is told no more of it than the wheel says
//! ([`pedal`]).
//!
//! The sprint held costs nothing. The real one, up to 3, is the sprint pressed over and over: the title takes stamina
//! (`0x3851ab0`) only for a press in the last 250 ms. So a sprint is pressed again and again here ([`pressed`]), but held
//! while the rider is worn out ([`TIRED`]): on no stamina it would cost health.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::OnceLock;

use larp_loader::callhook;

use crate::native_input::action_hash;

/// Whether a controller is in use, and where the title asks: twice for which way to pedal, and for what is a sprint. Not
/// where it asks which actions to read (`0x2232e94`, `0x2232ebc`).
const BY_CONTROLLER: usize = 0x4e_2740;
const ASKS_DEVICE: [usize; 3] = [0x381_edb7, 0x38c_583c, 0x354_618e];
/// How hard the player pedals by a controller, and where the vehicle asks.
const PEDAL: usize = 0x283_d480;
const ASKS_PEDAL: usize = 0x381_f079;
/// The same code rows a boat, with another number here.
const BICYCLE: u32 = 1;

type ByController = unsafe extern "win64" fn() -> u8;
type Pedals = unsafe extern "win64" fn(usize, u32, u8) -> f32;

/// The title, once its calls go through ours.
static BASE: AtomicUsize = AtomicUsize::new(0);
static KEYS: AtomicBool = AtomicBool::new(false);
/// What the pedal's and the sprint's action are told: 0 their key, else [`UP`] or [`DOWN`].
static TOLD: [AtomicU8; 2] = [const { AtomicU8::new(0) }; 2];
const UP: u8 = 1;
const DOWN: u8 = 2;
/// The rider is worn out, until enough stamina is back: a bit of the title's own at [`TIRED_AT`] of the rider.
static TIRED: AtomicBool = AtomicBool::new(false);
const TIRED_AT: usize = 0xf6a;
const TIRED_BIT: u8 = 8;
/// How long the sprint is down, and then up, in ms. Both together well under the title's 250.
const PRESS: u128 = 80;
/// The most the rider pedals (`f32` bits).
static MOST: AtomicU32 = AtomicU32::new(f32::INFINITY.to_bits());

/// What the rider does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ride {
    pub pedals: bool,
    pub sprints: bool,
    /// The most, as the title counts it. `None`: its own.
    pub most: Option<f32>,
}

impl Ride {
    /// `goes`: the pedal key is held, or cruise is on. `sprint`: its key is. `speed`: the wheel's, as
    /// [`crate::native_pace::Pace::speed`] has it: to 1 easy, to 2 as the pedal key by itself, to 3 a sprint.
    pub fn of(goes: bool, sprint: bool, speed: f32) -> Self {
        if goes && sprint {
            return Ride { pedals: true, sprints: true, most: None };
        }
        let most = match speed {
            s if s <= 1.0 => Some(s),
            s if s < 2.0 => Some(1.0 + (s - 1.0) * 0.5),
            s if s > 2.0 && s < 3.0 => Some(1.5 + (s - 2.0) * 1.5),
            _ => None,
        };
        Ride { pedals: goes && speed > 0.0, sprints: goes && speed > 2.0, most }
    }
}

/// Whether a sprint going on for `ms` has its action down now.
fn pressed(ms: u128, tired: bool) -> bool {
    tired || ms % (2 * PRESS) < PRESS
}

/// Each frame. `keys`: a bicycle is ridden, and not by a controller. `ride`: `None`: the keys are the title's own.
pub fn frame(keys: bool, ride: Option<Ride>) {
    let ready = BASE.load(Relaxed) != 0;
    KEYS.store(keys && ready, Relaxed);
    let ride = ride.filter(|_| ready && keys);
    let told = |down: fn(Ride) -> bool| ride.map_or(0, |r| if down(r) { DOWN } else { UP });
    TOLD[0].store(told(|r| r.pedals), Relaxed);
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    let ms = START.get_or_init(std::time::Instant::now).elapsed().as_millis();
    let down = pressed(ms, TIRED.load(Relaxed));
    TOLD[1].store(ride.map_or(0, |r| if r.sprints && down { DOWN } else { UP }), Relaxed);
    MOST.store(ride.and_then(|r| r.most).unwrap_or(f32::INFINITY).to_bits(), Relaxed);
}

/// Whether the wheel can set a bicycle's speed: the title's code is the expected one.
pub fn ready() -> bool {
    BASE.load(Relaxed) != 0
}

/// What `action` is told in place of its key. `None`: the key.
pub fn told(action: u32) -> Option<bool> {
    static ACTIONS: OnceLock<[[u32; 2]; 2]> = OnceLock::new();
    let of = ACTIONS.get_or_init(|| {
        [["INPUT_VEH_PUSHBIKE_PEDAL", "INPUT_VEH_PUSHBIKE_PEDAL_ALT"], ["INPUT_VEH_PUSHBIKE_SPRINT", "INPUT_VEH_PUSHBIKE_SPRINT_ALT"]].map(|names| names.map(action_hash))
    });
    let n = of.iter().position(|hashes| hashes.contains(&action))?;
    match TOLD[n].load(Relaxed) {
        0 => None,
        told => Some(told == DOWN),
    }
}

/// Before the title runs.
pub fn install(base: usize) {
    let mut calls = ASKS_DEVICE.map(|at| (at, BY_CONTROLLER, by_controller as *const () as usize)).to_vec();
    calls.push((ASKS_PEDAL, PEDAL, pedal as *const () as usize));
    // Each of ours only passes the call on until [`frame`] says otherwise.
    TITLE.store(base, Relaxed);
    for (at, calls, ours) in calls {
        // SAFETY: the mapped title, not running yet; ours have the signatures of the functions called there.
        if let Err(e) = unsafe { callhook::replace_call(base + at, base + calls, ours) } {
            tracing::warn!(error = %e, "native input: the title's bicycles are not the expected ones; no speed by the wheel for them");
            return;
        }
    }
    BASE.store(base, Relaxed);
}

/// The title, for the calls passed on.
static TITLE: AtomicUsize = AtomicUsize::new(0);

/// In [`BY_CONTROLLER`]'s place at [`ASKS_DEVICE`].
unsafe extern "win64" fn by_controller() -> u8 {
    if KEYS.load(Relaxed) {
        return 1;
    }
    // SAFETY: the function called there.
    unsafe { std::mem::transmute::<usize, ByController>(TITLE.load(Relaxed) + BY_CONTROLLER)() }
}

/// In [`PEDAL`]'s place at [`ASKS_PEDAL`].
unsafe extern "win64" fn pedal(rider: usize, kind: u32, still: u8) -> f32 {
    // SAFETY: the function called there, with what the title gives it.
    let hard = unsafe { std::mem::transmute::<usize, Pedals>(TITLE.load(Relaxed) + PEDAL)(rider, kind, still) };
    if kind != BICYCLE {
        return hard;
    }
    // SAFETY: the rider the title just worked with, which reads and writes this byte in there.
    TIRED.store(unsafe { *((rider + TIRED_AT) as *const u8) } & TIRED_BIT != 0, Relaxed);
    hard.min(f32::from_bits(MOST.load(Relaxed)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_goes_from_easy_to_a_sprint() {
        let ride = |speed| Ride::of(true, false, speed);
        assert_eq!(ride(0.0), Ride { pedals: false, sprints: false, most: Some(0.0) });
        assert_eq!(ride(0.5), Ride { pedals: true, sprints: false, most: Some(0.5) });
        assert_eq!(ride(1.5), Ride { pedals: true, sprints: false, most: Some(1.25) });
        assert_eq!(ride(2.0), Ride { pedals: true, sprints: false, most: None }, "the pedal key as the title has it");
        assert_eq!(ride(2.5), Ride { pedals: true, sprints: true, most: Some(2.25) });
        assert_eq!(ride(3.0), Ride { pedals: true, sprints: true, most: None }, "all of the title's sprint");
    }

    #[test]
    fn all_of_the_bars_sprint_is_one_to_the_title() {
        // More than this is a sprint to it, by a controller (`0x3546180`).
        const SPRINTS: f32 = 1.501;
        for step in 1..=30 {
            let ride = Ride::of(true, false, 2.0 + step as f32 / 30.0);
            assert!(ride.sprints && ride.most.is_none_or(|m| m > SPRINTS), "{step}: {ride:?}");
        }
        assert!(!Ride::of(true, false, 2.0).sprints);
    }

    #[test]
    fn the_sprint_key_goes_past_the_wheel_but_pedals_nothing_by_itself() {
        assert_eq!(Ride::of(true, true, 0.3), Ride { pedals: true, sprints: true, most: None });
        assert!(!Ride::of(false, true, 2.0).pedals && !Ride::of(false, true, 2.0).sprints);
    }

    #[test]
    fn a_sprint_is_pressed_often_enough_to_be_one() {
        // At 20 frames a second and up, there is a new press within the title's 250 ms at any time.
        for frame in [50, 33, 16, 7] {
            let downs: Vec<bool> = (0..2000 / frame).map(|n| pressed(n * frame, false)).collect();
            let presses: Vec<usize> = (1..downs.len()).filter(|&n| downs[n] && !downs[n - 1]).collect();
            assert!(presses.windows(2).all(|p| (p[1] - p[0]) as u128 * frame < 250), "{frame}: {presses:?}");
            assert!(presses.len() > 5, "{frame}");
        }
        assert!((0..500).all(|ms| pressed(ms, true)), "held when worn out");
    }

    #[test]
    fn the_two_actions_of_each_key_are_told_the_same() {
        let told = |name| told(action_hash(name));
        BASE.store(1, Relaxed);
        frame(true, Some(Ride::of(true, false, 1.0)));
        assert_eq!((told("INPUT_VEH_PUSHBIKE_PEDAL"), told("INPUT_VEH_PUSHBIKE_PEDAL_ALT")), (Some(true), Some(true)));
        assert_eq!((told("INPUT_VEH_PUSHBIKE_SPRINT"), told("INPUT_VEH_PUSHBIKE_SPRINT_ALT")), (Some(false), Some(false)));
        assert_eq!(told("INPUT_VEH_ACCELERATE"), None);
        frame(true, None);
        assert_eq!(told("INPUT_VEH_PUSHBIKE_PEDAL"), None, "its own key");
        frame(false, Some(Ride::of(true, false, 1.0)));
        assert_eq!(told("INPUT_VEH_PUSHBIKE_PEDAL"), None, "a controller's");
        BASE.store(0, Relaxed);
    }
}

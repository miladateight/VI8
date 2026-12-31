//! Nitrous and KERS on a key of their own (`Nitrous` in the bindings file).
//!
//! The game has no action for them: the horn's (`INPUT_VEH_HORN`, a controller's left stick click) does both. The horn key
//! reaches it as the pretend pad's left stick click ([`crate::native_input`]). In a car with a boost, on the gas, the
//! game's handler of that click ([`HORN_HANDLER_ASKS`]) asks for the boost, unless the horn is sounding already: then it
//! goes on with the horn. That question is answered here by the key held: "sounding" for the horn key, which only honks
//! then, "not sounding" for the nitrous key, which boosts. With the nitrous key the horn is off, as off the gas the click
//! still honks. A siren listens to the same click by itself (a tap switches it, held it sounds): it does not get the
//! nitrous key's ([`siren_press`], [`siren_held`]). In a car with no boost nothing changes: the horn key is the click, the nitrous key does nothing.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

use crate::item_use::{Native, PLAYER_PED_ID, fits, native};
use crate::native_live::Live;

const VEHICLE_PED_IS_USING: Native = (0x4bf_5050, 0xe5d1_5782_9f6b_52fe);
/// Vehicle, on.
const SET_HORN_ENABLED: Native = (0x4bf_8ae0, 0xf7a6_b2f1_8929_7c3e);
/// `_HAS_NITROUS`'s work: the vehicle's entity from its handle, then its part with both tanks.
const HAS_NITROUS_WORK: usize = 0x4aa_94d0;
const ENTITY_OF: usize = 0xd3_5050;
const TANKS_PART: usize = 0x505_72a0;
/// In that part: what the nitrous and the KERS tank hold when full (0: the car has none).
const CAPACITY: [usize; 2] = [0xa8, 0xb4];
/// The player's horn button, handled: its one question whether the horn sounds already (entity, [`HORN_SOUNDS`]).
const HORN_HANDLER_ASKS: usize = 0x382_2418;
const ENTITY_FLAG: usize = 0x53b_65a0;
const HORN_SOUNDS: u32 = 0x12;
/// The same handler follows the click's taps and holds for the siren (its state, down, frame time)...
const HANDLER_TRACKS_PRESS: usize = 0x382_22cb;
const TRACK_PRESS: usize = 0x53c_4270;
/// ...in this byte of the state: a tap just ended, held. Worked out anew each frame; the boost reads another bit.
const PRESS_BITS: usize = 0xc;
const TAPPED_OR_HELD: u8 = 0b11;
/// ...and asks whether the click is down, for the siren's horn sound.
const HANDLER_ASKS_HELD: usize = 0x382_2586;
const ACTION_HELD: usize = 0x52d_2970;
/// The game may see the click for a moment after its key is let go: it is still that key's.
const KEY_LINGERS_MS: u64 = 150;

/// The player's vehicle has nitrous or KERS and a `Nitrous` key is set: the split is on.
static SPLIT: AtomicBool = AtomicBool::new(false);
/// The player's vehicle while the split is on, for [`mute`].
static CAR: Mutex<Option<[u64; 2]>> = Mutex::new(None);
/// The vehicle whose horn is off, while the nitrous key is held.
static MUTED: Mutex<Option<[u64; 2]>> = Mutex::new(None);
static CLICK: Click = Click::new();
/// [`ENTITY_FLAG`], once the question goes through [`horn_sounds`].
static ASKED: AtomicUsize = AtomicUsize::new(0);

/// [`TRACK_PRESS`] and [`ACTION_HELD`], once their calls go through ours.
static TRACKED: AtomicUsize = AtomicUsize::new(0);
static HELD: AtomicUsize = AtomicUsize::new(0);

type TrackPress = unsafe extern "win64" fn(*mut u8, u32, f32);
type ActionHeld = unsafe extern "win64" fn(*const u8, u32, f32, u32) -> u32;
type EntityFlag = unsafe extern "win64" fn(*const u8, u32) -> u32;

/// Which key the pretend pad's left stick click stands for.
struct Click {
    nitrous: AtomicBool,
    /// The click is the horn key's until then (`u64::MAX` while it is held).
    horn_until: AtomicU64,
    /// The horn is off until then: the nitrous key is held, or just let go.
    quiet_until: AtomicU64,
}

impl Click {
    const fn new() -> Self {
        Self { nitrous: AtomicBool::new(false), horn_until: AtomicU64::new(0), quiet_until: AtomicU64::new(0) }
    }

    fn set(&self, horn_key: bool, nitrous_key: bool, now: u64) {
        let until = match (horn_key, nitrous_key) {
            (_, true) => 0,
            (true, false) => u64::MAX,
            (false, false) if self.horn_until.load(Relaxed) == u64::MAX => now + KEY_LINGERS_MS,
            (false, false) => self.horn_until.load(Relaxed),
        };
        self.horn_until.store(until, Relaxed);
        self.nitrous.store(nitrous_key, Relaxed);
        // The horn key wants its honk at once, also with the nitrous key held.
        if horn_key {
            self.quiet_until.store(0, Relaxed);
        } else if nitrous_key {
            self.quiet_until.store(now + KEY_LINGERS_MS, Relaxed);
        }
    }

    /// Whether the horn is off now.
    fn quiet(&self, now: u64) -> bool {
        now < self.quiet_until.load(Relaxed)
    }

    /// Whether the horn sounds already, as the handler is told. `None`: neither key's click (a controller's), the game's
    /// own answer.
    fn horn_sounds(&self, now: u64) -> Option<bool> {
        if self.nitrous.load(Relaxed) {
            return Some(false);
        }
        (now < self.horn_until.load(Relaxed)).then_some(true)
    }
}

pub(crate) fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// A call to `target` at `at` (`e8` and its offset).
pub(crate) fn calls(base: usize, at: usize, target: usize) -> bool {
    crate::native_input::copy((base + at) as u64, 5)
        .is_some_and(|b| b[0] == 0xe8 && (at as i64 + 5 + i32::from_le_bytes([b[1], b[2], b[3], b[4]]) as i64) == target as i64)
}

/// Before the title runs: the handler's question goes through [`horn_sounds`].
pub fn install(base: usize) {
    ASKED.store(base + ENTITY_FLAG, Relaxed);
    // SAFETY: the mapped title, not running yet; `horn_sounds` has the signature of the function called there.
    match unsafe { larp_loader::callhook::replace_call(base + HORN_HANDLER_ASKS, base + ENTITY_FLAG, horn_sounds as *const () as usize) } {
        Ok(()) => tracing::info!("native input: the horn key only honks in a car with nitrous or KERS"),
        Err(e) => tracing::warn!(error = %e, "native input: the title's horn handler is not the expected one; the horn key boosts too"),
    }
    TRACKED.store(base + TRACK_PRESS, Relaxed);
    HELD.store(base + ACTION_HELD, Relaxed);
    // SAFETY: as above; `siren_press` and `siren_held` have the signatures of the functions called there.
    let siren = unsafe {
        larp_loader::callhook::replace_call(base + HANDLER_TRACKS_PRESS, base + TRACK_PRESS, siren_press as *const () as usize)
            .and_then(|()| larp_loader::callhook::replace_call(base + HANDLER_ASKS_HELD, base + ACTION_HELD, siren_held as *const () as usize))
    };
    match siren {
        Ok(()) => tracing::info!("native input: the nitrous key does not sound a siren"),
        Err(e) => tracing::warn!(error = %e, "native input: the title's siren is not the expected one; the nitrous key sounds it"),
    }
}

/// In [`TRACK_PRESS`]'s place at [`HANDLER_TRACKS_PRESS`]: the nitrous key neither taps nor holds the siren.
unsafe extern "win64" fn siren_press(state: *mut u8, down: u32, frame: f32) {
    // SAFETY: the function called there, set before the call was changed, with what the title gives it; it has just
    // written the state's byte.
    unsafe {
        std::mem::transmute::<usize, TrackPress>(TRACKED.load(Relaxed))(state, down, frame);
        if CLICK.quiet(now_ms()) {
            *state.add(PRESS_BITS) &= !TAPPED_OR_HELD;
        }
    }
}

/// In [`ACTION_HELD`]'s place at [`HANDLER_ASKS_HELD`].
unsafe extern "win64" fn siren_held(action: *const u8, zero: u32, past: f32, flags: u32) -> u32 {
    if CLICK.quiet(now_ms()) {
        return 0;
    }
    // SAFETY: the function called there, set before the call was changed, with what the title gives it.
    unsafe { std::mem::transmute::<usize, ActionHeld>(HELD.load(Relaxed))(action, zero, past, flags) }
}

/// In [`ENTITY_FLAG`]'s place at [`HORN_HANDLER_ASKS`], asked each frame on the gas in a car with a running engine.
unsafe extern "win64" fn horn_sounds(entity: *const u8, flag: u32) -> u32 {
    // SAFETY: the function called there, set before the call was changed, with what the title gives it.
    let own = unsafe { std::mem::transmute::<usize, EntityFlag>(ASKED.load(Relaxed))(entity, flag) };
    let ours = CLICK.horn_sounds(now_ms()).filter(|_| flag == HORN_SOUNDS && SPLIT.load(Relaxed));
    ours.map_or(own, u32::from)
}

/// Whether the vehicle has nitrous or KERS, as the title asks itself before a boost.
fn boosts(base: usize, vehicle: [u64; 2]) -> bool {
    static FITS: OnceLock<bool> = OnceLock::new();
    let fits = *FITS.get_or_init(|| {
        let fits = calls(base, 0x4a8_819e, HAS_NITROUS_WORK)
            && calls(base, HAS_NITROUS_WORK + 0x1f, ENTITY_OF)
            && calls(base, HAS_NITROUS_WORK + 0x2f, TANKS_PART);
        if !fits {
            tracing::warn!("native input: the title's nitrous reading is not the expected one; nitrous and KERS stay on the horn key");
        }
        fits
    });
    if !fits {
        return false;
    }
    // SAFETY: the two calls `_HAS_NITROUS`'s work makes (checked above), with what it gives them: the handle's copy, and
    // the entity's +0x9c; the part is read only where it gives one.
    unsafe {
        let entity_of: extern "win64" fn(*const [u64; 2]) -> *const u8 = std::mem::transmute(base + ENTITY_OF);
        let part_of: extern "win64" fn(u32) -> *const u8 = std::mem::transmute(base + TANKS_PART);
        let entity = entity_of(&vehicle);
        if entity.is_null() {
            return false;
        }
        let part = part_of(entity.add(0x9c).cast::<u32>().read_unaligned());
        if part.is_null() {
            return false;
        }
        CAPACITY.iter().any(|&at| part.add(at).cast::<f32>().read_unaligned() > 0.0)
    }
}

fn ready(base: usize) -> bool {
    static READY: OnceLock<bool> = OnceLock::new();
    *READY.get_or_init(|| {
        let fits = fits(base, &[PLAYER_PED_ID, VEHICLE_PED_IS_USING, SET_HORN_ENABLED]);
        if !fits {
            tracing::warn!("native input: the title's vehicle and horn calls are not the expected ones; nitrous and KERS stay on the horn key");
        }
        fits
    })
}

/// The pretend pad's left stick click: the horn key's, and in a car with nitrous or KERS the nitrous key's too. Every
/// input update, before the game gets the click: the horn is off by then, or it would honk first.
pub fn stick_click(base: usize, horn_key: bool, nitrous_key: bool) -> bool {
    let nitrous_key = nitrous_key && SPLIT.load(Relaxed);
    CLICK.set(horn_key, nitrous_key, now_ms());
    mute(base);
    horn_key || nitrous_key
}

/// Turns the vehicle's horn off or on again, when that changes.
fn mute(base: usize) {
    let car = *CAR.lock().unwrap_or_else(PoisonError::into_inner);
    let mute = car.filter(|_| CLICK.quiet(now_ms()));
    let mut muted = MUTED.lock().unwrap_or_else(PoisonError::into_inner);
    if *muted != mute {
        if let Some(old) = muted.take() {
            native(base, SET_HORN_ENABLED, &mut [old[0], old[1], 1]);
        }
        if let Some(v) = mute {
            native(base, SET_HORN_ENABLED, &mut [v[0], v[1], 0]);
            *muted = Some(v);
        }
        tracing::info!(off = muted.is_some(), "native input: horn off while the nitrous key is held");
    }
}

/// The nitrous key is pressed for nothing else in a car with a boost: anything it also does on the keyboard there (its
/// `LS` line, a lean's axis) would make the game take the keyboard's horn, which only honks.
pub fn masked(live: &Live, vk: u32) -> bool {
    SPLIT.load(Relaxed) && live.nitrous.contains(&vk)
}

/// Every tenth input update: whether the vehicle has a boost of its own to split off. `horn_on` is whether the horn action is live (in a vehicle).
pub fn frame(base: usize, horn_on: bool, horn_hash: u32) {
    let has_key = crate::native_live::read(|live: &Live| {
        let horn_keys: &[u32] = live.actions.get(&horn_hash).map_or(&[], |a| &a.keys);
        // A key on both lines is the horn as on a controller: the game picks the boost where there is one, no split.
        let shared = live.nitrous.iter().any(|vk| horn_keys.contains(vk));
        !live.nitrous.is_empty() && !shared
    });
    let vehicle = (horn_on && has_key && base != 0 && ready(base))
        .then(|| {
            let ped = native(base, PLAYER_PED_ID, &mut []);
            let vehicle = native(base, VEHICLE_PED_IS_USING, &mut [ped[0], ped[1], 0]);
            let vehicle = [vehicle[0], vehicle[1]];
            boosts(base, vehicle).then_some(vehicle)
        })
        .flatten();
    if SPLIT.swap(vehicle.is_some(), Relaxed) != vehicle.is_some() {
        tracing::info!(on = vehicle.is_some(), "native input: nitrous / KERS on its own key, the horn key only honks");
    }
    *CAR.lock().unwrap_or_else(PoisonError::into_inner) = vehicle;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_horn_key_only_honks_and_the_nitrous_key_boosts() {
        let click = Click::new();
        assert_eq!(click.horn_sounds(0), None, "a controller's click: the game's own answer");
        click.set(true, false, 10);
        assert_eq!(click.horn_sounds(99_999), Some(true), "the horn key, however long it is held");
        click.set(false, false, 1000);
        click.set(false, false, 1100);
        assert_eq!(click.horn_sounds(1149), Some(true), "just let go");
        assert_eq!(click.horn_sounds(1150), None, "a controller again");
        click.set(false, true, 2000);
        assert_eq!(click.horn_sounds(2000), Some(false), "the nitrous key");
        click.set(true, true, 2010);
        assert_eq!(click.horn_sounds(2010), Some(false), "both keys");
        click.set(true, false, 2020);
        assert_eq!(click.horn_sounds(2020), Some(true), "the nitrous key let go, the horn key still held");
        click.set(false, true, 2030);
        click.set(false, false, 2040);
        assert_eq!(click.horn_sounds(2040), None, "no horn key since");
    }

    #[test]
    fn a_siren_gets_the_horn_keys_press_and_not_the_nitrous_keys() {
        unsafe extern "win64" fn track(state: *mut u8, _: u32, _: f32) {
            // SAFETY: the test's own state below.
            unsafe { *state.add(PRESS_BITS) = 0x23 };
        }
        unsafe extern "win64" fn held(_: *const u8, _: u32, _: f32, _: u32) -> u32 {
            1
        }
        TRACKED.store(track as *const () as usize, Relaxed);
        HELD.store(held as *const () as usize, Relaxed);
        let siren = || {
            let mut state = [0u8; 16];
            // SAFETY: the two functions above.
            let held = unsafe {
                siren_press(state.as_mut_ptr(), 1, 0.0);
                siren_held(state.as_ptr(), 0, 0.5, 0)
            };
            (state[PRESS_BITS], held)
        };
        CLICK.set(false, true, now_ms() + 60_000);
        assert_eq!(siren(), (0x20, 0), "the nitrous key: only that the click is down, for the boost");
        CLICK.set(true, false, now_ms());
        assert_eq!(siren(), (0x23, 1), "the horn key");
        CLICK.set(false, false, 0);
    }

    #[test]
    fn the_horn_is_off_from_the_nitrous_press_to_just_after_its_release() {
        let click = Click::new();
        assert!(!click.quiet(0));
        click.set(false, true, 1000);
        assert!(click.quiet(1000), "in the same update as the press");
        click.set(false, true, 5000);
        assert!(click.quiet(5000), "however long it is held");
        click.set(false, false, 5010);
        assert!(click.quiet(5149), "the game may still see the click");
        assert!(!click.quiet(5150));
        click.set(false, true, 6000);
        click.set(true, true, 6010);
        assert!(!click.quiet(6010), "the horn key honks with the nitrous key held");
        click.set(false, true, 6020);
        click.set(false, false, 6030);
        click.set(true, false, 6040);
        assert!(!click.quiet(6040), "and right after it");
    }
}

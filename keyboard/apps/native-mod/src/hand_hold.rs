//! Holding hands from one press to the next (`HandHoldToggle`), by the same key: the title wants it held.
//!
//! While hands are held the title asks each frame whether the key was down lately ([`KEY_LATELY`]). That question goes
//! through [`key_lately`], which goes on saying yes after the key is up ([`Toggle`]). No button is held for it.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use larp_loader::callhook;

use crate::native_input::{RT_SOURCE, action_hash, our_window_in_front, vk_down};
use crate::native_live;

/// Where the player's holding hands asks whether the key was down lately, and what it calls for that.
const ASKS_KEY: usize = 0x38c_a1d9;
const KEY_LATELY: usize = 0x38c_afd0;
/// A hold gone for less than this is the same one, and one that begins this long after a tap is that tap's.
const OVER: Duration = Duration::from_millis(500);

type KeyLately = unsafe extern "win64" fn(u32) -> u8;

/// The title.
static BASE: AtomicUsize = AtomicUsize::new(0);

/// `HandHoldToggle`: a press holds hands until the next one.
struct Toggle {
    /// The key was down the frame before.
    was: bool,
    /// Held on without the key.
    latched: bool,
    /// The press that lets go, until its hold is over and the key is up.
    lets_go: bool,
    /// When a key that is to hold was down last: a tap can be over before the hold begins.
    down: Option<Instant>,
    /// When the hold was there last.
    held: Option<Instant>,
}

impl Toggle {
    const NEW: Self = Self { was: false, latched: false, lets_go: false, down: None, held: None };

    /// A frame. `holding`: the player's hold is there. `key`: whether the key is down, `None` where it is something else's
    /// (a menu, the phone, another window): one down since then is no press.
    fn step(&mut self, holding: bool, key: Option<bool>, now: Instant) {
        let down = key == Some(true);
        let pressed = down && !self.was;
        self.was = key.unwrap_or(true);
        if holding {
            self.held = Some(now);
        } else {
            self.lets_go &= down;
            self.latched &= !pressed && lately(self.held, now);
        }
        if pressed && holding {
            self.lets_go = std::mem::take(&mut self.latched);
        }
        if self.lets_go {
            self.down = None;
        } else if down {
            self.down = Some(now);
        }
        self.latched |= holding && lately(self.down, now);
    }

    /// Whether the hold goes on with the key up.
    fn holds(&self, now: Instant) -> bool {
        self.latched || lately(self.down, now)
    }
}

fn lately(at: Option<Instant>, now: Instant) -> bool {
    at.is_some_and(|at| now.saturating_duration_since(at) < OVER)
}

static TOGGLE: Mutex<Toggle> = Mutex::new(Toggle::NEW);
/// The key is down to let go, and nothing else.
static LETS_GO: AtomicBool = AtomicBool::new(false);

/// Whether the hold key's press now is the one that lets go: it does not also fire.
pub fn lets_go() -> bool {
    LETS_GO.load(Relaxed)
}

/// Each frame, before the feeds.
pub fn frame() {
    let mut toggle = TOGGLE.lock().unwrap_or_else(PoisonError::into_inner);
    if !larp_hle::native::hand_toggle() {
        *toggle = Toggle::NEW;
        LETS_GO.store(false, Relaxed);
        return;
    }
    let holding = crate::native_run::hand_held(BASE.load(Relaxed));
    let ours = our_window_in_front() && larp_hle::native::mouse_captured() && !larp_hle::native::wheel_shown();
    let key = ours.then(|| key_down(crate::phone_overlay::takes));
    let was = toggle.latched;
    toggle.step(holding, key, Instant::now());
    LETS_GO.store(toggle.lets_go && key == Some(true), Relaxed);
    if toggle.latched != was {
        tracing::info!(on = toggle.latched, holding, "native input: toggle hand holding");
    }
}

/// Before the title runs: its question for the key goes through [`key_lately`].
pub fn install(base: usize) {
    // SAFETY: the mapped title, not running yet; `key_lately` has the signature of the function called there.
    match unsafe { callhook::replace_call(base + ASKS_KEY, base + KEY_LATELY, key_lately as *const () as usize) } {
        Ok(()) => BASE.store(base, Relaxed),
        Err(e) => tracing::warn!(error = %e, "native input: the title's hand holding is not the expected one; no toggle for it"),
    }
}

/// In [`KEY_LATELY`]'s place at [`ASKS_KEY`]. Asked each frame the title does not see the key.
unsafe extern "win64" fn key_lately(last: u32) -> u8 {
    // SAFETY: the function called there, with what the title gives it.
    let r = unsafe { std::mem::transmute::<usize, KeyLately>(BASE.load(Relaxed) + KEY_LATELY)(last) };
    if !larp_hle::native::hand_toggle() {
        return r;
    }
    // The press that lets go ends it once the key is up.
    let holds = TOGGLE.lock().unwrap_or_else(PoisonError::into_inner).holds(Instant::now());
    if holds || key_down(|_| false) { 1 } else { r }
}

/// Whether the key that holds hands is down: that of a line of its own, or the right trigger's. Not one that is `taken`.
fn key_down(taken: impl Fn(u32) -> bool) -> bool {
    static HOLDS: OnceLock<u32> = OnceLock::new();
    let hash = *HOLDS.get_or_init(|| action_hash("INPUT_TOGGLE_HAND_HOLD"));
    our_window_in_front() && native_live::read(|live| hold_keys(live, hash).iter().any(|&vk| vk_down(vk) && !taken(vk)))
}

fn hold_keys(live: &native_live::Live, hash: u32) -> &[u32] {
    let own = live.actions.get(&hash).map(|a| &a.keys).filter(|k| !k.is_empty());
    own.or_else(|| live.buttons.get(&RT_SOURCE)).map_or(&[], |k| k)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames 50 ms apart: is the hold there, the key; and whether it goes on by itself after each.
    fn toggled(toggle: &mut Toggle, start: Instant, frames: &[(bool, Option<bool>)]) -> Vec<bool> {
        let at = |n: usize| start + Duration::from_millis(50 * n as u64);
        frames.iter().enumerate().map(|(n, &(holding, key))| { toggle.step(holding, key, at(n)); toggle.latched }).collect()
    }

    const DOWN: Option<bool> = Some(true);
    const UP: Option<bool> = Some(false);

    #[test]
    fn a_press_holds_and_the_next_lets_go() {
        let (mut t, now) = (Toggle::NEW, Instant::now());
        assert_eq!(toggled(&mut t, now, &[(false, DOWN), (true, DOWN), (true, UP)]), [false, true, true]);
        let later = now + Duration::from_secs(60);
        assert_eq!(toggled(&mut t, later, &[(true, UP), (true, DOWN), (true, DOWN)]), [true, false, false]);
        assert!(t.lets_go && !t.holds(later + Duration::from_millis(100)), "no while after");
        // The same press takes no hands again, a new one does.
        assert_eq!(toggled(&mut t, later, &[(false, DOWN), (true, DOWN), (true, UP), (true, DOWN)]), [false, false, false, true]);
    }

    #[test]
    fn a_tap_over_before_the_hold_begins_holds() {
        let (mut t, now) = (Toggle::NEW, Instant::now());
        assert_eq!(toggled(&mut t, now, &[(false, DOWN), (false, UP), (true, UP)]), [false, false, true]);
        assert!(t.holds(now + Duration::from_secs(9)));
    }

    #[test]
    fn a_hold_that_is_gone_does_not_come_back() {
        let (mut t, now) = (Toggle::NEW, Instant::now());
        toggled(&mut t, now, &[(true, DOWN), (true, UP)]);
        assert_eq!(toggled(&mut t, now, &[(true, UP), (false, UP), (true, UP)]), [true; 3], "gone for a frame");
        assert_eq!(toggled(&mut t, now + Duration::from_secs(2), &[(false, UP), (true, UP)]), [false, false]);
    }

    #[test]
    fn a_click_elsewhere_does_not_let_go() {
        let (mut t, now) = (Toggle::NEW, Instant::now());
        // The phone, or the click that brings the window back.
        assert_eq!(toggled(&mut t, now, &[(true, DOWN), (true, None), (true, DOWN), (true, UP), (true, DOWN)]), [true, true, true, true, false]);
    }

    #[test]
    fn a_line_of_its_own_comes_before_the_trigger() {
        let mut live = native_live::Live::default();
        assert!(hold_keys(&live, 5).is_empty());
        live.buttons.insert(RT_SOURCE, vec![1]);
        live.actions.insert(5, native_live::Action::default());
        assert_eq!(hold_keys(&live, 5), [1]);
        live.actions.get_mut(&5).unwrap().keys = vec![0x48];
        assert_eq!(hold_keys(&live, 5), [0x48]);
    }
}

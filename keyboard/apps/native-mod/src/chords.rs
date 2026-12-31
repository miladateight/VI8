//! Keys with a modifier in the bindings file (`Shift+2`, `Ctrl+Mouse4`).
//!
//! Such a key is one number like any other: the virtual key, with its modifiers in the bits above
//! (from [`SHIFT`]), so every line takes one. A key that some line has with a modifier is settled when it goes down: it is
//! that combination's, or its own when the modifier is not held, until it comes up. So `Shift+2` is never
//! also `2`, not even when Shift is let go first. Movement reads its keys itself: W walks with Shift held
//! whatever else is on `Shift+W`.
//!
//! The middle mouse button is a modifier too, of the wheel alone (`Mouse3+WheelUp`). A notch is what it was when the
//! wheel turned ([`turned`]): its press comes later, and the modifier may be up by then.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use crate::native_input::{key_sources, source_vk};

pub const SHIFT: u32 = 0x100;
pub const CTRL: u32 = 0x200;
pub const ALT: u32 = 0x400;
pub const MIDDLE: u32 = 0x800;

/// The modifiers' virtual keys, either side.
const MODIFIERS: [(u32, u32, &str); 4] = [(SHIFT, 0x10, "SHIFT"), (CTRL, 0x11, "CTRL"), (ALT, 0x12, "ALT"), (MIDDLE, 0x04, "MOUSE3")];

/// The wheel's virtual keys.
const WHEEL: [u32; 2] = [0x0a, 0x0b];
/// The wheel's last notch, as [`settle`] has it.
static TURNED: AtomicU32 = AtomicU32::new(0);

/// The wheel turned, and this is what its notch is.
pub fn turned(vk: u32) {
    TURNED.store(vk, Relaxed);
}

/// `Shift+2` as its number; `None`: not a key with a modifier.
pub fn parse(name: &str) -> Option<u32> {
    let (modifiers, key) = name.rsplit_once('+')?;
    let mut out = match key_sources(key)[..] {
        [source] => source_vk(source),
        // Nothing this knows, or a modifier itself (one of each side).
        _ => return None,
    };
    for word in modifiers.split('+') {
        out |= MODIFIERS.iter().find(|m| m.2.eq_ignore_ascii_case(word.trim()))?.0;
    }
    (out & 0xff != 0 && (out & MIDDLE == 0 || WHEEL.contains(&bare(out)))).then_some(out)
}

/// The key without its modifiers.
pub const fn bare(vk: u32) -> u32 {
    vk & 0xff
}

/// No line has the key with a modifier.
const PLAIN: u32 = 0;
/// One has, and the key is up. Else the number it went down as, plus [`AS`].
const UP: u32 = 1;
const AS: u32 = 2;

static KEYS: [AtomicU32; 256] = [const { AtomicU32::new(PLAIN) }; 256];

/// What a key that is down now is, of the combinations `with` it: the one with the most modifiers of those held.
pub fn settle(key: u32, with: &[u32], down: impl Fn(u32) -> bool) -> u32 {
    let held = MODIFIERS.iter().filter(|m| down(m.1)).fold(0, |held, m| held | m.0);
    let fits = |c: &&u32| bare(**c) == key && **c & !0xff & !held == 0;
    with.iter().filter(fits).max_by_key(|c| (**c & !0xff).count_ones()).copied().unwrap_or(key)
}

/// Each frame, before any key is read: `with` is the file's keys with modifiers.
pub fn step(with: &[u32], down: impl Fn(u32) -> bool) {
    for (key, state) in (0u32..).zip(&KEYS) {
        if !with.iter().any(|c| bare(*c) == key) {
            state.store(PLAIN, Relaxed);
        } else if !down(key) {
            state.store(UP, Relaxed);
        } else if state.load(Relaxed) < AS {
            let notch = TURNED.load(Relaxed);
            let is = if WHEEL.contains(&key) { if bare(notch) == key { notch } else { key } } else { settle(key, with, &down) };
            state.store(is + AS, Relaxed);
        }
    }
}

/// Whether `vk` is down, of which the key itself is `down`.
pub fn held(vk: u32, down: impl Fn(u32) -> bool) -> bool {
    match KEYS.get(bare(vk) as usize).map_or(PLAIN, |k| k.load(Relaxed)) {
        PLAIN => vk < SHIFT && down(vk),
        state => state == vk + AS,
    }
}

#[cfg(test)]
mod tests {
    use super::{CTRL, MIDDLE, SHIFT, bare, held, parse, settle, step, turned};
    use std::sync::{Mutex, PoisonError};

    /// `step` writes every key's state: one test at a time.
    static ALONE: Mutex<()> = Mutex::new(());

    #[test]
    fn names_with_modifiers() {
        assert_eq!(parse("Shift+2"), Some(SHIFT | 0x32));
        assert_eq!(parse(" ctrl + SHIFT + Mouse4 "), Some(CTRL | SHIFT | 5));
        assert_eq!(parse("Alt+0xBB").map(bare), Some(0xbb));
        assert_eq!(parse("Mouse3+WheelUp"), Some(MIDDLE | 0x0a));
        assert_eq!(parse("Shift+Mouse3"), Some(SHIFT | 4));
        for no in ["Mouse3+K", "Mouse3+Mouse1", "Mouse3", "2", "Shift", "Shift+Ctrl", "X+2", "Shift+", "+2", "Shift+Nokey"] {
            assert_eq!(parse(no), None, "{no}");
        }
    }

    #[test]
    fn a_notch_is_what_it_was_when_the_wheel_turned() {
        let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        const UP: u32 = 0x0a;
        let with = [SHIFT | UP, MIDDLE | UP];
        assert_eq!(settle(UP, &with, |vk| vk == 0x10), SHIFT | UP);
        assert_eq!(settle(UP, &with, |vk| vk == 0x04), MIDDLE | UP);
        assert_eq!(settle(UP, &with, |_| false), UP);
        assert_eq!(settle(0x0b, &with, |_| true), 0x0b, "bound one way only");
        turned(MIDDLE | UP);
        // The button is up again by the time the notch is pressed.
        let down = |vk: u32| vk == UP;
        step(&with, down);
        assert!(held(MIDDLE | UP, down) && !held(UP, down) && !held(SHIFT | UP, down));
        step(&with, |_| false);
        turned(UP);
        step(&with, down);
        assert!(held(UP, down) && !held(MIDDLE | UP, down));
        step(&with, |_| false);
    }

    #[test]
    fn a_key_is_one_thing_from_its_press_to_its_release() {
        let _alone = ALONE.lock().unwrap_or_else(PoisonError::into_inner);
        const TWO: u32 = 0x32;
        let with = [SHIFT | TWO, SHIFT | CTRL | TWO];
        let frame = |keys: &[u32]| {
            let down = |vk: u32| keys.contains(&vk);
            step(&with, down);
            [TWO, SHIFT | TWO, SHIFT | CTRL | TWO].map(|vk| held(vk, down))
        };
        assert_eq!(frame(&[]), [false; 3]);
        assert_eq!(frame(&[TWO]), [true, false, false]);
        assert_eq!(frame(&[TWO, 0x10]), [true, false, false], "the modifier came later");
        assert_eq!(frame(&[0x10]), [false; 3]);
        assert_eq!(frame(&[0x10, TWO]), [false, true, false]);
        assert_eq!(frame(&[TWO]), [false, true, false], "let go of first");
        assert_eq!(frame(&[]), [false; 3]);
        assert_eq!(frame(&[0x10, 0x11, TWO]), [false, false, true]);
        assert_eq!(frame(&[]), [false; 3]);
        assert_eq!(frame(&[0x11, TWO]), [true, false, false], "no line has Ctrl alone with it");
        // Other keys are as ever, and so is this one once no line has it with a modifier.
        assert!(held(0x33, |vk| vk == 0x33));
        step(&[], |_| true);
        assert!(held(TWO, |vk| vk == TWO) && !held(SHIFT | TWO, |_| true));
    }
}

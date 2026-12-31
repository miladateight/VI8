//! The keys that switch to a key profile in play ("Switch keys" on the Profiles tab).
//!
//! They are lines of the mod's options file, not of the profiles: a key that went with the keys it replaces could not
//! bring them back. One line a profile: `ProfileKey F9 = Flying`.

use super::binds;
use super::profiles::same_name;
use crate::modules::gameinput::mnk;

const LINE: &str = "ProfileKey";
const ABOUT: &str = "# Keys that switch to a key profile in the game, given on the menu's Profiles tab.";

const CTRL: u8 = 1;
const SHIFT: u8 = 2;
const ALT: u8 = 4;
const MODIFIERS: [(&str, u8, u8); 3] = [("Ctrl", CTRL, 0x11), ("Shift", SHIFT, 0x10), ("Alt", ALT, 0x12)];

/// Left and right Shift, Ctrl and Alt are one key each here, as the menu names them.
fn plain(vk: u8) -> u8 {
    match vk {
        0xA0 | 0xA1 => 0x10,
        0xA2 | 0xA3 => 0x11,
        0xA4 | 0xA5 => 0x12,
        _ => vk,
    }
}

/// A key, with those of Ctrl, Shift and Alt that go with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Key {
    pub(super) vk: u8,
    with: u8,
}

impl Key {
    /// `vk` with the modifiers among `held`; one of them alone is itself.
    pub(super) fn of(vk: u8, held: &[u8]) -> Self {
        let vk = plain(vk);
        if MODIFIERS.iter().any(|m| m.2 == vk) {
            return Self { vk, with: 0 };
        }
        let with = MODIFIERS.iter().filter(|m| held.iter().any(|&k| plain(k) == m.2)).fold(0, |all, m| all | m.1);
        Self { vk, with }
    }

    /// The key a file names, of this file's or the bindings'.
    pub(super) fn read(name: &str) -> Option<Self> {
        let (key, before) = binds::bare(name.trim());
        let mut with = 0;
        for part in before.split('+').map(str::trim).filter(|p| !p.is_empty()) {
            with |= MODIFIERS.iter().find(|m| m.0.eq_ignore_ascii_case(part))?.1;
        }
        Some(Self { vk: plain(mnk::key(key)?), with })
    }

    fn named(self, key: String) -> String {
        MODIFIERS.iter().filter(|m| self.with & m.1 != 0).map(|m| format!("{}+", m.0)).collect::<String>() + &key
    }

    /// As the options file has it.
    fn file_name(self) -> String {
        self.named(mnk::vk_name(self.vk))
    }

    /// As the menu's rows have keys (`binds::cap_text` and the pictures go by it).
    pub(super) fn menu_name(self) -> String {
        self.named(binds::key_name(self.vk))
    }

    /// Whether it went down now: it is among `fresh`, and its modifiers are among `held`. Others may be held too:
    /// Shift is down whenever the player runs.
    fn pressed(self, fresh: &[u8], held: &[u8]) -> bool {
        fresh.iter().any(|&k| plain(k) == self.vk) && MODIFIERS.iter().all(|m| self.with & m.1 == 0 || held.iter().any(|&k| plain(k) == m.2))
    }
}

/// A profile and the key that switches to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ProfileKey {
    pub(super) profile: String,
    pub(super) key: Key,
}

/// A `ProfileKey` line's key and profile. All after the `=` is the name, which may have a `#` or `;`.
fn parts(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_start_matches('\u{feff}').trim();
    let start = line.get(..LINE.len()).filter(|start| start.eq_ignore_ascii_case(LINE))?;
    let rest = &line[start.len()..];
    let (key, profile) = rest.strip_prefix([' ', '\t'])?.split_once('=')?;
    Some((key.trim(), profile.trim()))
}

/// The switch keys in the options' text, in its order. A profile has one and a key is one's: the first line counts.
pub(super) fn read(text: &str) -> Vec<ProfileKey> {
    let mut all: Vec<ProfileKey> = Vec::new();
    for (key, profile) in text.lines().filter_map(parts) {
        let Some(key) = Key::read(key).filter(|_| !profile.is_empty()) else { continue };
        if !all.iter().any(|k| k.key == key || same_name(&k.profile, profile)) {
            all.push(ProfileKey { profile: profile.to_owned(), key });
        }
    }
    all
}

/// The options' text with `keys` in place of the switch keys it has.
pub(super) fn written(text: &str, keys: &[ProfileKey]) -> String {
    let ours = |line: &str| parts(line).is_some() || line.trim() == ABOUT;
    let at = text.lines().position(ours);
    let mut lines: Vec<String> = text.lines().filter(|l| !ours(l)).map(str::to_owned).collect();
    if !keys.is_empty() {
        let mut new: Vec<String> = keys.iter().map(|k| format!("{LINE} {} = {}", k.key.file_name(), k.profile)).collect();
        new.insert(0, ABOUT.to_owned());
        if at.is_none() && lines.last().is_some_and(|l| !l.trim().is_empty()) {
            new.insert(0, String::new());
        }
        let at = at.unwrap_or(lines.len());
        lines.splice(at..at, new);
    }
    lines.join("\n") + "\n"
}

/// `profile` gets `key`: its line stays where it is, a new one goes last.
pub(super) fn give(keys: &mut Vec<ProfileKey>, profile: &str, key: Key) {
    match keys.iter_mut().find(|k| same_name(&k.profile, profile)) {
        Some(k) => k.key = key,
        None => keys.push(ProfileKey { profile: profile.to_owned(), key }),
    }
}

/// The profile whose key went down now. Of two on one key, that with more modifiers: `Ctrl+F9` is not `F9`.
pub(super) fn pressed<'a>(keys: &'a [ProfileKey], fresh: &[u8], held: &[u8]) -> Option<&'a str> {
    let down = keys.iter().filter(|k| k.key.pressed(fresh, held));
    down.max_by_key(|k| k.key.with.count_ones()).map(|k| k.profile.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    const F9: u8 = 0x78;

    #[test]
    fn the_lines_are_read_and_written_back() {
        let text = "MenuKey = F2\nProfileKey F9 = On foot\n\nLog = 0\nprofilekey ctrl+0x79 = My #1; keys = best\n";
        let keys = read(text);
        assert_eq!(keys.iter().map(|k| k.profile.as_str()).collect::<Vec<_>>(), ["On foot", "My #1; keys = best"]);
        assert_eq!((keys[0].key, keys[1].key), (Key { vk: F9, with: 0 }, Key { vk: 0x79, with: CTRL }));
        let new = written(text, &keys);
        assert_eq!(new, format!("MenuKey = F2\n{ABOUT}\nProfileKey F9 = On foot\nProfileKey Ctrl+F10 = My #1; keys = best\n\nLog = 0\n"));
        assert_eq!((read(&new), written(&new, &keys)), (keys, new.clone()), "the same again");
        assert_eq!(written(&new, &[]), "MenuKey = F2\n\nLog = 0\n", "nothing of them left");
    }

    #[test]
    fn the_first_go_at_the_end() {
        let key = Key::of(b'K', &[]);
        let one = [ProfileKey { profile: "Flying".into(), key }];
        assert_eq!(written("Log = 0\n", &one), format!("Log = 0\n\n{ABOUT}\nProfileKey K = Flying\n"));
        assert_eq!(read(&written("", &one)), one);
    }

    #[test]
    fn what_does_not_read_is_left_out() {
        let text = "ProfileKey = A\nProfileKey Nokey = B\nProfileKeyF9 = C\n# ProfileKey F9 = D\nProfileKey F9 =\nProfileKey F9 = E\nProfileKey F9 = F\nProfileKey F8 = e\n";
        assert_eq!(read(text), [ProfileKey { profile: "E".into(), key: Key { vk: F9, with: 0 } }]);
    }

    /// Whatever key can be given is the same one when read again, here and from the bindings' names.
    #[test]
    fn every_key_is_read_as_written() {
        // The wheel (which has two codes) is not a switch key.
        for vk in (4..=254u8).filter(|vk| plain(*vk) == *vk && !matches!(vk, 0x0A | 0x0B | 0x0E | 0x0F)) {
            let key = Key::of(vk, &[0xA2, 0xA0]);
            assert_eq!(Key::read(&key.file_name()), Some(key), "{}", key.file_name());
            assert_eq!(Key::read(&key.menu_name()), Some(key), "{}", key.menu_name());
        }
    }

    #[test]
    fn a_press_finds_its_profile() {
        let keys = read("ProfileKey F9 = Plain\nProfileKey Ctrl+F9 = Ctrl\nProfileKey Shift = Alone\n");
        assert_eq!(pressed(&keys, &[F9], &[F9]), Some("Plain"));
        assert_eq!(pressed(&keys, &[F9], &[F9, 0xA0, b'W']), Some("Plain"), "while running");
        assert_eq!(pressed(&keys, &[F9], &[0xA3, F9]), Some("Ctrl"));
        assert_eq!(pressed(&keys, &[], &[F9]), None, "held on");
        assert_eq!(pressed(&keys, &[0xA1], &[0xA1]), Some("Alone"));
    }

    #[test]
    fn a_profile_keeps_its_place_with_a_new_key() {
        let mut keys = read("ProfileKey F9 = A\nProfileKey F10 = B\n");
        give(&mut keys, "a", Key::of(b'K', &[]));
        give(&mut keys, "C", Key::of(b'L', &[]));
        assert_eq!(keys.iter().map(|k| (k.profile.as_str(), k.key.vk)).collect::<Vec<_>>(), [("A", b'K'), ("B", 0x79), ("C", b'L')]);
    }
}

//! The Profiles tab: a preset manager for key profiles.
//!
//! First row: a drop-down list of the profiles and an Apply button. Picking a profile in the list only selects it;
//! Apply copies it over the bindings file (see [`crate::settings::profiles`]) and remembers its name in the options
//! file, so the tab shows it again after a restart.
//!
//! Second row: Save (write the current keys into the profile shown), Save as new, Rename and Delete. They act on the
//! profile shown in the box: the one picked in the list, or else the active one. Save and Delete ask first; Save as
//! new and Rename open a name field in place of the row. Overwritten and deleted profiles are kept in
//! `profiles\old\`.
//!
//! Under them, a button gives the profile shown a switch key, and the list "Switch keys" has the profiles that have one,
//! each with its key and an x that takes it off ([`crate::settings::profile_keys`]). In play the key switches to its
//! profile ([`super::switch_note`]).
//!
//! Keyboard: Enter opens the list, Up/Down move through it, Enter picks and moves focus to Apply, Left/Right move
//! along the box and the buttons, Up/Down from line to line, and Back closes the list, the question or the name field without leaving the menu.

use std::time::Instant;

use super::search::typed_as_is;
use super::{
    Note, SETTINGS_END, SETTINGS_TOP, Wait, edit_options, switch_note,
    BACK, BACKSPACE, CONFIRM, DOWN, LEFT, PROFILE, PROFILE_TAB, Panel, RIGHT, Rect, Scene, Spot, UP, inside, option_value, options,
    save_option, top_on,
};
use crate::settings::binds;
use crate::settings::i18n::tr;
use crate::settings::profile_keys::{self, Key, ProfileKey};
use crate::settings::profiles::{self, MAX_NAME_CHARS, NameError};

/// Option that stores the name of the last applied profile.
const LAST_APPLIED_PROFILE_KEY: &str = "Profile";
const LAST_APPLIED_PROFILE_COMMENT: &str = "The key profile applied last on the menu's Profiles tab, shown there after a restart. The keys are in native-bindings.ini.";

/// Rows the open list shows at once; longer lists scroll.
pub(super) const PROFILE_DROPDOWN_VISIBLE_ROWS: usize = 16;
const PROFILE_DROPDOWN_ROW_HEIGHT: f32 = 30.0;

const RIGHT_EDGE: f32 = 576.0;
const BUTTON_GAP: f32 = 8.0;

/// The buttons of the second row, left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProfileButton {
    Save,
    SaveAsNew,
    Rename,
    Delete,
}

impl ProfileButton {
    pub(super) const ALL: [Self; 4] = [Self::Save, Self::SaveAsNew, Self::Rename, Self::Delete];

    pub(super) fn label(self) -> String {
        match self {
            Self::Save => tr!("profile-save"),
            Self::SaveAsNew => tr!("profile-save-as-new"),
            Self::Rename => tr!("profile-rename"),
            Self::Delete => tr!("profile-delete"),
        }
    }
}

/// Which part of the Profiles tab has keyboard focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ProfileFocus {
    #[default]
    Dropdown,
    ApplyButton,
    Button(ProfileButton),
    /// The button that gives the profile shown a switch key.
    AddKey,
    /// The key of a row of the switch keys, and the x after it.
    KeySlot(usize),
    KeyOff(usize),
}

impl ProfileFocus {
    /// The tab's parts line by line: the box and Apply, the buttons, the switch key's button, then each of the
    /// `rows` switch keys.
    fn lines(rows: usize) -> Vec<Vec<Self>> {
        let mut lines = vec![vec![Self::Dropdown, Self::ApplyButton], ProfileButton::ALL.map(Self::Button).to_vec(), vec![Self::AddKey]];
        lines.extend((0..rows).map(|i| vec![Self::KeySlot(i), Self::KeyOff(i)]));
        lines
    }

    /// The next part to the right (`forward`) or to the left, stopping at either end.
    fn moved(self, forward: bool, rows: usize) -> Self {
        let order: Vec<Self> = Self::lines(rows).concat();
        let at = order.iter().position(|f| *f == self).unwrap_or(0);
        order[if forward { (at + 1).min(order.len() - 1) } else { at.saturating_sub(1) }]
    }

    /// The part below (`down`) or above, as far along its line, stopping at either end.
    fn moved_line(self, down: bool, rows: usize) -> Self {
        let lines = Self::lines(rows);
        let find = |line: &Vec<Self>| line.iter().position(|f| *f == self);
        let (line, along) = lines.iter().enumerate().find_map(|(n, l)| Some((n, find(l)?))).unwrap_or((0, 0));
        let to = &lines[if down { (line + 1).min(lines.len() - 1) } else { line.saturating_sub(1) }];
        to[along.min(to.len() - 1)]
    }
}

/// A question or a name field shown in place of the second row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ProfilePrompt {
    /// Asks before the current keys are written into profile `index`.
    ConfirmOverwrite { index: usize, yes: bool },
    /// Asks before profile `index` is deleted.
    ConfirmDelete { index: usize, yes: bool },
    /// A name for a new profile that will hold the current keys.
    NameForNew { text: String },
    /// A new name for profile `index`.
    Rename { index: usize, text: String },
}

impl ProfilePrompt {
    /// The answer the keyboard is on: Yes / OK (`true`) or No / Cancel. Name fields are always on OK.
    pub(super) fn yes(&self) -> bool {
        match self {
            Self::ConfirmOverwrite { yes, .. } | Self::ConfirmDelete { yes, .. } => *yes,
            Self::NameForNew { .. } | Self::Rename { .. } => true,
        }
    }

    pub(super) fn is_name_field(&self) -> bool {
        matches!(self, Self::NameForNew { .. } | Self::Rename { .. })
    }
}

/// The box showing the active (or picked) profile; clicking it opens the list.
pub(super) fn profile_dropdown_rect() -> Rect {
    let y = top_on(PROFILE_TAB, PROFILE) + 39.0;
    (24.0, y, 480.0, y + 30.0)
}

/// The Apply button, right of the box.
pub(super) fn apply_button_rect() -> Rect {
    let r = profile_dropdown_rect();
    (r.2 + 10.0, r.1, RIGHT_EDGE, r.3)
}

/// The vertical span of the second row.
fn second_row() -> (f32, f32) {
    let r = profile_dropdown_rect();
    (r.3 + 12.0, r.3 + 42.0)
}

/// A button of the second row; the four share its width.
pub(super) fn profile_button_rect(button: ProfileButton) -> Rect {
    let (top, bottom) = second_row();
    let left = profile_dropdown_rect().0;
    let count = ProfileButton::ALL.len() as f32;
    let width = (RIGHT_EDGE - left - BUTTON_GAP * (count - 1.0)) / count;
    let n = ProfileButton::ALL.iter().position(|b| *b == button).unwrap_or(0) as f32;
    let x = left + n * (width + BUTTON_GAP);
    (x, top, x + width, bottom)
}

/// While a prompt is shown: the question text or the name field.
pub(super) fn prompt_text_rect() -> Rect {
    let (top, bottom) = second_row();
    (profile_dropdown_rect().0, top, prompt_answer_rect(true).0 - BUTTON_GAP, bottom)
}

/// While a prompt is shown: its Yes / OK button (`true`) or No / Cancel.
pub(super) fn prompt_answer_rect(yes: bool) -> Rect {
    const WIDTH: f32 = 80.0;
    let (top, bottom) = second_row();
    let right = if yes { RIGHT_EDGE - WIDTH - BUTTON_GAP } else { RIGHT_EDGE };
    (right - WIDTH, top, right, bottom)
}

/// The button that gives the profile shown a switch key, as wide as the row above it.
pub(super) fn add_key_rect() -> Rect {
    let bottom = second_row().1;
    (profile_dropdown_rect().0, bottom + 8.0, RIGHT_EDGE, bottom + 38.0)
}

/// The line under the buttons that shows where the profiles folder is.
pub(super) fn profiles_folder_mid() -> f32 {
    add_key_rect().3 + 18.0
}

/// Where the switch keys' heading begins.
pub(super) fn switch_keys_top() -> f32 {
    profiles_folder_mid() + 28.0
}

const KEY_ROW: f32 = 36.0;

/// The top of row `i` of the switch keys.
pub(super) fn key_row_top(i: usize) -> f32 {
    switch_keys_top() + 44.0 + KEY_ROW * i as f32
}

/// Where the tab ends with `rows` of them; "No switch keys yet" takes one.
pub(super) fn switch_keys_end(rows: usize) -> f32 {
    key_row_top(rows.max(1)) + 10.0
}

pub(super) fn key_slot_rect(i: usize) -> Rect {
    let y = key_row_top(i);
    (396.0, y + 3.0, 536.0, y + 33.0)
}

/// The x that takes row `i` off.
pub(super) fn key_off_rect(i: usize) -> Rect {
    let r = key_slot_rect(i);
    (r.2 + BUTTON_GAP, r.1, RIGHT_EDGE, r.3)
}

/// Visible row `n` of the open list, counted from the first row shown.
pub(super) fn profile_dropdown_row_rect(n: usize) -> Rect {
    let r = profile_dropdown_rect();
    let y = r.3 + 2.0 + PROFILE_DROPDOWN_ROW_HEIGHT * n as f32;
    (r.0, y, r.2, y + PROFILE_DROPDOWN_ROW_HEIGHT)
}

/// The profile name stored in the options file, if any.
pub(super) fn last_applied_profile_name() -> Option<String> {
    let text = crate::text_file::load(&options()?).ok()?;
    applied_name_in(&text)
}

/// The whole of the line's value: a file's name may have `#` or `;`, which start a comment on other lines.
pub(super) fn applied_name_in(text: &str) -> Option<String> {
    let line = text.lines().find(|line| option_value(line, LAST_APPLIED_PROFILE_KEY).is_some())?;
    let name = line.split_once('=')?.1.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// Only for the box to show the name again: the keys are saved by now, so a failure is not the action's.
pub(super) fn remember_applied_profile(name: &str) {
    if let Err(e) = save_option(LAST_APPLIED_PROFILE_KEY, name, LAST_APPLIED_PROFILE_COMMENT) {
        tracing::warn!(error = %e, "native input: the key profile's name not remembered");
    }
}

/// The switch keys as the options file has them; `None`: it cannot be read.
fn saved_profile_keys() -> Option<Vec<ProfileKey>> {
    Some(profile_keys::read(&crate::text_file::load(&options()?).ok()?))
}

/// `how` changes the switch keys in the options file.
fn edit_profile_keys(how: impl FnOnce(&mut Vec<ProfileKey>)) -> Result<(), String> {
    let edited = edit_options(|text| {
        let mut keys = profile_keys::read(text);
        how(&mut keys);
        profile_keys::written(text, &keys)
    });
    edited.map_err(|e| e.to_string())
}

/// The switch key goes with its profile: renamed (`to`), or gone. The profile's own change is done by now, so a
/// failure is not that action's.
fn profile_key_follows(name: &str, to: Option<&str>) {
    let done = edit_profile_keys(|keys| match to {
        Some(to) => keys.iter_mut().filter(|k| profiles::same_name(&k.profile, name)).for_each(|k| to.clone_into(&mut k.profile)),
        None => keys.retain(|k| !profiles::same_name(&k.profile, name)),
    });
    if let Err(e) = done {
        tracing::warn!(error = %e, "native input: the key profile's switch key not changed with it");
    }
}

/// Keys of the mod's own: the menu's, on foot only (F5), the pointer let go (F6) and the camera's mode (F8).
fn is_mods_own(vk: u8) -> bool {
    vk == crate::standalone::menu_key() || matches!(vk, 0x74 | 0x75 | 0x77)
}

/// Keys that one launcher or another has for a menu or a panel of its own.
fn may_be_launchers(vk: u8) -> bool {
    matches!(vk, 0x70 | 0x73 | 0x76 | 0x78 | 0x79)
}

fn name_error_note(error: NameError, name: &str) -> String {
    match error {
        NameError::Empty => tr!("note-profile-name-empty"),
        NameError::TooLong => tr!("note-profile-name-too-long", most = MAX_NAME_CHARS),
        NameError::Invalid => tr!("note-profile-name-invalid"),
        NameError::Taken => tr!("note-profile-name-taken", name = name.trim()),
    }
}

impl Scene {
    /// What the mouse is over on the Profiles tab, if it is one of the tab's parts. The open list is checked first
    /// because it covers whatever lies below it.
    pub(super) fn profile_spot_at(&self, at: (f32, f32)) -> Option<Spot> {
        if self.highlighted_profile_index.is_some() {
            let shown = self.profiles.names.len().saturating_sub(self.profile_dropdown_scroll).min(PROFILE_DROPDOWN_VISIBLE_ROWS);
            if let Some(n) = (0..shown).find(|&n| inside(profile_dropdown_row_rect(n), at)) {
                return Some(Spot::ProfileDropdownRow(self.profile_dropdown_scroll + n));
            }
        }
        if inside(profile_dropdown_rect(), at) {
            return Some(Spot::ProfileDropdown);
        }
        if !self.profiles.names.is_empty() && inside(apply_button_rect(), at) {
            return Some(Spot::ProfileApplyButton);
        }
        if self.profile_prompt.is_some() {
            let answer = [true, false].into_iter().find(|&yes| inside(prompt_answer_rect(yes), at)).map(Spot::ProfileAnswer);
            return answer.or_else(|| self.switch_key_spot_at(at));
        }
        if let Some(button) = ProfileButton::ALL.into_iter().find(|&b| inside(profile_button_rect(b), at)) {
            return Some(Spot::ProfileButton(button));
        }
        self.switch_key_spot_at(at)
    }

    /// The same for the button of the switch key and the list of them.
    fn switch_key_spot_at(&self, at: (f32, f32)) -> Option<Spot> {
        if inside(add_key_rect(), at) {
            return Some(Spot::ProfileAddKey);
        }
        (0..self.profile_key_rows().len()).find_map(|i| {
            if inside(key_slot_rect(i), at) {
                Some(Spot::ProfileKeySlot(i))
            } else {
                inside(key_off_rect(i), at).then_some(Spot::ProfileKeyOff(i))
            }
        })
    }

    /// The rows of the switch keys: each profile with its key, and last the one a first key is awaited for.
    pub(super) fn profile_key_rows(&self) -> Vec<(&str, Option<Key>)> {
        let mut rows: Vec<_> = self.profile_keys.iter().map(|k| (k.profile.as_str(), Some(k.key))).collect();
        if let Some(name) = self.profile_waiting.as_deref().filter(|name| !self.has_switch_key(name)) {
            rows.push((name, None));
        }
        rows
    }

    pub(super) fn has_switch_key(&self, name: &str) -> bool {
        self.profile_keys.iter().any(|k| profiles::same_name(&k.profile, name))
    }

    /// Up and down through the tab's lines.
    pub(super) fn move_profile_line(&mut self, down: bool) {
        let to = self.profile_focus.moved_line(down, self.profile_key_rows().len());
        self.profile_focus = if to == ProfileFocus::ApplyButton && self.profiles.names.is_empty() { ProfileFocus::Dropdown } else { to };
        self.show_profile_focus();
    }

    /// Scrolls so that the part with the keyboard shows, with more switch keys than have room.
    pub(super) fn show_profile_focus(&mut self) {
        let (top, bottom) = match self.profile_focus {
            ProfileFocus::KeySlot(i) | ProfileFocus::KeyOff(i) => (key_row_top(i), key_row_top(i + 1)),
            _ => (SETTINGS_TOP + 10.0, add_key_rect().3),
        };
        self.scroll_to(self.scroll.max(bottom + 10.0 - SETTINGS_END).min(top - 10.0 - SETTINGS_TOP));
    }

    /// The profile the buttons act on: the one picked in the list, or else the active one.
    pub(super) fn target_profile(&self) -> Option<usize> {
        self.selected_profile_index.or(self.profiles.active_index).filter(|&i| i < self.profiles.names.len())
    }

    /// Whether Save would change the target profile: the current keys differ from it.
    pub(super) fn save_would_change(&self) -> bool {
        self.target_profile().is_some_and(|t| Some(t) != self.profiles.active_index || self.profiles.is_modified)
    }

    /// Closes the list and the prompt and forgets an unapplied pick, e.g. when the tab changes or the menu reopens.
    pub(super) fn reset_profile_dropdown(&mut self) {
        (self.highlighted_profile_index, self.selected_profile_index, self.profile_focus) = (None, None, ProfileFocus::Dropdown);
        self.profile_prompt = None;
    }

    /// Moves keyboard focus along the tab's parts, skipping Apply while there are no profiles.
    pub(super) fn move_profile_focus(&mut self, forward: bool) {
        let rows = self.profile_key_rows().len();
        let mut focus = self.profile_focus.moved(forward, rows);
        if focus == ProfileFocus::ApplyButton && self.profiles.names.is_empty() {
            focus = focus.moved(forward, rows);
            if focus == ProfileFocus::ApplyButton {
                focus = ProfileFocus::Dropdown;
            }
        }
        self.profile_focus = focus;
        self.show_profile_focus();
    }

    /// Scrolls the open list so the highlighted row is visible.
    pub(super) fn scroll_to_highlighted_profile(&mut self) {
        let Some(highlighted) = self.highlighted_profile_index else { return };
        let last_first = self.profiles.names.len().saturating_sub(PROFILE_DROPDOWN_VISIBLE_ROWS);
        self.profile_dropdown_scroll = self.profile_dropdown_scroll.min(highlighted).max((highlighted + 1).saturating_sub(PROFILE_DROPDOWN_VISIBLE_ROWS)).min(last_first);
    }

    /// Scrolls the open list by mouse wheel `delta`, one row per notch.
    pub(super) fn scroll_profile_dropdown(&mut self, delta: i32) {
        let last_first = self.profiles.names.len().saturating_sub(PROFILE_DROPDOWN_VISIBLE_ROWS);
        let rows = (delta.unsigned_abs() as usize / 120).max(1);
        self.profile_dropdown_scroll = if delta > 0 { self.profile_dropdown_scroll.saturating_sub(rows) } else { (self.profile_dropdown_scroll + rows).min(last_first) };
    }
}

impl Panel {
    /// Re-reads the profiles folder; returns whether anything changed.
    pub(super) fn refresh_profiles(&mut self) -> bool {
        let keys = self.read_profile_keys();
        self.set_profiles(profiles::list(last_applied_profile_name().as_deref())) | keys
    }

    /// Re-reads the switch keys; returns whether any changed. Those of a file that cannot be read stay as they were.
    fn read_profile_keys(&mut self) -> bool {
        self.switches_read = true;
        let Some(keys) = saved_profile_keys() else { return false };
        let changed = keys != self.scene.profile_keys;
        self.scene.profile_keys = keys;
        if changed {
            self.scene.scroll_to(self.scene.scroll);
        }
        changed
    }

    /// In play: a switch key that went down makes its profile the keys. The game gets the key as well.
    pub(super) fn switch_by_key(&mut self, fresh: &[u8], keys: &[u8]) {
        if !self.switches_read {
            self.read_profile_keys();
        }
        if self.scene.profile_keys.is_empty() {
            return;
        }
        // The mouse is not among the keys, and its buttons count only while the game has it.
        let captured = crate::mouselook::captured();
        let down = |vk: &u8| captured && self.scene.profile_keys.iter().any(|k| k.key.vk == *vk) && super::triggers::async_down(*vk);
        let buttons: Vec<u8> = [4u8, 5, 6].into_iter().filter(down).collect();
        let mut fresh = fresh.to_vec();
        fresh.extend(buttons.iter().filter(|b| !self.buttons.contains(b)));
        self.buttons = buttons;
        if !fresh.is_empty()
            && let Some(name) = profile_keys::pressed(&self.scene.profile_keys, &fresh, keys)
        {
            switch_note::switch_to(name);
        }
    }

    /// The button under the others: a switch key for the profile shown, or another in place of the one it has.
    pub(super) fn add_profile_key(&mut self, now: Instant) {
        self.scene.profile_prompt = None;
        self.refresh_profiles();
        match self.scene.target_profile().map(|i| self.scene.profiles.names[i].clone()) {
            Some(name) => self.wait_for_profile_key(name, now),
            None => self.scene.note = Some(tr!("note-profile-pick-first").into()),
        }
    }

    /// The key of row `i` was pressed: another for it.
    pub(super) fn change_profile_key(&mut self, i: usize, now: Instant) {
        if let Some(name) = self.scene.profile_keys.get(i).map(|k| k.profile.clone()) {
            self.scene.profile_prompt = None;
            self.wait_for_profile_key(name, now);
        }
    }

    pub(super) fn wait_for_profile_key(&mut self, name: String, now: Instant) {
        self.stop_waiting();
        self.scene.highlighted_profile_index = None;
        self.scene.note = None;
        self.scene.profile_waiting = Some(name);
        self.wait = Some(Wait { ignored: self.keys.clone(), since: now, modifier: None, middle: false });
        // The row it is for shows, also when it is a new one.
        let row = self.scene.profile_key_rows().iter().position(|r| self.scene.profile_waiting.as_deref().is_some_and(|w| profiles::same_name(r.0, w)));
        let focus = self.scene.profile_focus;
        self.scene.profile_focus = ProfileFocus::KeySlot(row.unwrap_or(0));
        self.scene.show_profile_focus();
        self.scene.profile_focus = focus;
    }

    /// The awaited switch key is `vk`, with the modifiers held. One that cannot be is refused, and another awaited.
    pub(super) fn give_profile_key(&mut self, vk: u8) {
        let Some(name) = self.scene.profile_waiting.clone() else { return };
        let key = Key::of(vk, &self.keys);
        let shown = binds::key_text(&key.menu_name());
        let refused = if is_mods_own(vk) {
            Some(tr!("note-profile-key-own", key = shown.as_str()))
        } else {
            let other = self.scene.profile_keys.iter().find(|k| k.key == key && !profiles::same_name(&k.profile, &name));
            other.map(|k| tr!("note-profile-key-taken", key = shown.as_str(), name = k.profile.as_str()))
        };
        if let Some(why) = refused {
            self.scene.note = Some(why.into());
            if let Some(wait) = &mut self.wait {
                (wait.since, wait.modifier) = (Instant::now(), None);
            }
            return;
        }
        self.stop_waiting();
        let done = edit_profile_keys(|keys| profile_keys::give(keys, &name, key));
        let note = Note { text: tr!("note-profile-key", key = shown, name = name), also: self.also_on(key) };
        self.saved(done.map(|()| String::new()));
        if self.scene.note.as_ref().is_some_and(|n| n.text.is_empty()) {
            self.scene.note = Some(note);
        }
    }

    /// What else a press of `key` does: the actions it is bound to, or the launcher's own.
    fn also_on(&self, key: Key) -> Option<String> {
        let on = |row: &&binds::Bind| row.keys.iter().any(|k| Key::read(k) == Some(key));
        let others = self.scene.binds.iter().filter(on).map(|row| row.label.clone()).collect();
        binds::also_used_by(others).or_else(|| may_be_launchers(key.vk).then(|| tr!("note-profile-key-launcher")))
    }

    /// The x of row `i`: the profile is kept, its key is not.
    pub(super) fn remove_profile_key(&mut self, i: usize) {
        self.stop_waiting();
        let Some(name) = self.scene.profile_keys.get(i).map(|k| k.profile.clone()) else { return };
        let done = edit_profile_keys(|keys| keys.retain(|k| !profiles::same_name(&k.profile, &name)));
        self.saved(done.map(|()| tr!("note-profile-key-off", name = name)));
        // The row is gone, and with the last one the list.
        let rows = self.scene.profile_key_rows().len();
        self.scene.profile_focus = if rows == 0 { ProfileFocus::AddKey } else { ProfileFocus::KeyOff(i.min(rows - 1)) };
        self.scene.scroll_to(self.scene.scroll);
    }

    /// Takes a new list; returns whether it differs. Files may have come or gone, so the pick, the highlight and a
    /// question follow their profile by name: an answer must not act on the one that moved into its place.
    pub(super) fn set_profiles(&mut self, found: profiles::Profiles) -> bool {
        let scene = &mut self.scene;
        let old = std::mem::replace(&mut scene.profiles, found);
        let new = &scene.profiles.names;
        let follow = |i: usize| old.names.get(i).and_then(|name| new.iter().position(|n| n == name));
        scene.highlighted_profile_index =
            scene.highlighted_profile_index.and_then(|i| new.len().checked_sub(1).map(|last| follow(i).unwrap_or(i.min(last))));
        scene.selected_profile_index = scene.selected_profile_index.and_then(follow);
        if let Some(ProfilePrompt::ConfirmOverwrite { index, .. } | ProfilePrompt::ConfirmDelete { index, .. } | ProfilePrompt::Rename { index, .. }) =
            &mut scene.profile_prompt
        {
            match follow(*index) {
                Some(at) => *index = at,
                None => scene.profile_prompt = None,
            }
        }
        let changed = old != scene.profiles;
        scene.scroll_to_highlighted_profile();
        changed
    }

    /// Opens the list with the picked (or active) profile highlighted.
    pub(super) fn open_profile_dropdown(&mut self) {
        self.scene.profile_prompt = None;
        self.refresh_profiles();
        if self.scene.profiles.names.is_empty() {
            self.scene.note = Some(tr!("note-profile-none").into());
            return;
        }
        self.scene.profile_focus = ProfileFocus::Dropdown;
        self.scene.highlighted_profile_index = Some(self.scene.selected_profile_index.or(self.scene.profiles.active_index).unwrap_or(0));
        self.scene.profile_dropdown_scroll = 0;
        self.scene.scroll_to_highlighted_profile();
    }

    /// Selects profile `i`, closes the list and moves focus to Apply.
    pub(super) fn select_profile(&mut self, i: usize) {
        self.scene.highlighted_profile_index = None;
        let Some(name) = self.scene.profiles.names.get(i).cloned() else { return };
        self.scene.selected_profile_index = Some(i);
        self.scene.profile_focus = ProfileFocus::ApplyButton;
        self.scene.note = Some(tr!("note-profile-picked", name = name).into());
    }

    /// Applies the picked profile, or re-applies the active one (which undoes edits made since), and remembers it.
    pub(super) fn apply_profile(&mut self) {
        self.scene.highlighted_profile_index = None;
        self.scene.profile_prompt = None;
        let Some(i) = self.scene.target_profile() else {
            self.scene.note = Some(tr!("note-profile-pick-first").into());
            return;
        };
        let name = self.scene.profiles.names[i].clone();
        self.scene.selected_profile_index = None;
        let result = profiles::apply(&name).map(|backed_up| {
            remember_applied_profile(&name);
            if backed_up { tr!("note-profile-kept", name = name.clone()) } else { tr!("note-profile", name = name.clone()) }
        });
        self.saved(result);
    }

    /// A button of the second row was pressed: asks, opens a name field, or explains why it cannot act.
    pub(super) fn press_profile_button(&mut self, button: ProfileButton) {
        self.scene.highlighted_profile_index = None;
        self.scene.profile_focus = ProfileFocus::Button(button);
        self.scene.profile_prompt = None;
        self.refresh_profiles();
        let target = self.scene.target_profile();
        let target_name = target.map(|i| self.scene.profiles.names[i].clone());
        self.scene.profile_prompt = match (button, target) {
            // The player names the new profile: the field starts empty, and an empty name is refused.
            (ProfileButton::SaveAsNew, _) => Some(ProfilePrompt::NameForNew { text: String::new() }),
            (_, None) => {
                self.scene.note = Some(tr!("note-profile-pick-first").into());
                None
            }
            (ProfileButton::Save, Some(index)) if !self.scene.save_would_change() => {
                self.scene.note = Some(tr!("note-profile-unchanged", name = self.scene.profiles.names[index].clone()).into());
                None
            }
            (ProfileButton::Save, Some(index)) => Some(ProfilePrompt::ConfirmOverwrite { index, yes: true }),
            (ProfileButton::Rename, Some(index)) => Some(ProfilePrompt::Rename { index, text: target_name.unwrap_or_default() }),
            // No is the safe answer, so the keyboard starts there.
            (ProfileButton::Delete, Some(index)) => Some(ProfilePrompt::ConfirmDelete { index, yes: false }),
        };
        if let Some(prompt) = &self.scene.profile_prompt {
            self.scene.note = prompt.is_name_field().then(|| tr!("note-profile-name").into());
        }
    }

    /// Answers the prompt: Yes / OK carries the action out, No / Cancel closes the prompt.
    pub(super) fn answer_profile_prompt(&mut self, yes: bool) {
        let Some(prompt) = self.scene.profile_prompt.take() else { return };
        if !yes {
            self.scene.note = None;
            return;
        }
        let name_of = |index: usize| self.scene.profiles.names.get(index).cloned();
        let result = match prompt {
            ProfilePrompt::ConfirmOverwrite { index, .. } => {
                let Some(name) = name_of(index) else { return };
                profiles::overwrite(&name).map(|()| {
                    remember_applied_profile(&name);
                    tr!("note-profile-overwritten", name = name)
                })
            }
            ProfilePrompt::ConfirmDelete { index, .. } => {
                let Some(name) = name_of(index) else { return };
                profiles::delete(&name).map(|()| {
                    if last_applied_profile_name().is_some_and(|applied| profiles::same_name(&applied, &name)) {
                        remember_applied_profile("");
                    }
                    profile_key_follows(&name, None);
                    tr!("note-profile-deleted", name = name)
                })
            }
            ProfilePrompt::NameForNew { ref text } => match profiles::check_name(text, None) {
                Err(error) => return self.keep_name_field(prompt.clone(), error, text),
                Ok(name) => profiles::save_as(&name).map(|()| {
                    remember_applied_profile(&name);
                    tr!("note-profile-saved", name = name)
                }),
            },
            ProfilePrompt::Rename { index, ref text } => {
                let Some(old_name) = name_of(index) else { return };
                match profiles::check_name(text, Some(&old_name)) {
                    Err(error) => return self.keep_name_field(prompt.clone(), error, text),
                    Ok(new_name) => profiles::rename(&old_name, &new_name).map(|()| {
                        if last_applied_profile_name().is_some_and(|applied| profiles::same_name(&applied, &old_name)) {
                            remember_applied_profile(&new_name);
                        }
                        profile_key_follows(&old_name, Some(&new_name));
                        tr!("note-profile-renamed", old = old_name, name = new_name)
                    }),
                }
            }
        };
        // The list changes under the indexes: forget the pick.
        self.scene.selected_profile_index = None;
        self.saved(result);
    }

    /// A typed name was refused: the field stays open with the reason underneath.
    fn keep_name_field(&mut self, prompt: ProfilePrompt, error: NameError, text: &str) {
        self.scene.note = Some(name_error_note(error, text).into());
        self.scene.profile_prompt = Some(prompt);
    }

    /// Handles a key while a prompt is shown; returns `false` when there is none. A question takes Left/Right,
    /// Enter and Back; a name field takes typed characters, Backspace, Enter and Back.
    pub(super) fn handle_profile_prompt_key(&mut self, act: u32, fresh: &[u8]) -> bool {
        let Some(prompt) = &mut self.scene.profile_prompt else { return false };
        if act & BACK != 0 {
            self.answer_profile_prompt(false);
            return true;
        }
        match prompt {
            ProfilePrompt::ConfirmOverwrite { yes, .. } | ProfilePrompt::ConfirmDelete { yes, .. } => {
                if act & (LEFT | RIGHT) != 0 {
                    // Yes is the left answer.
                    *yes = act & LEFT != 0;
                } else if act & CONFIRM != 0 {
                    let answer = *yes;
                    self.answer_profile_prompt(answer);
                }
            }
            ProfilePrompt::NameForNew { text } | ProfilePrompt::Rename { text, .. } => {
                let before = text.clone();
                for &vk in fresh {
                    if vk == BACKSPACE {
                        text.pop();
                    } else if text.chars().count() < MAX_NAME_CHARS
                        && let Some(c) = typed_as_is(vk, &self.keys)
                    {
                        text.push(c);
                    }
                }
                // Enter only counts when it typed nothing (some keys type and also count as menu keys).
                if *text == before && act & CONFIRM != 0 {
                    self.answer_profile_prompt(true);
                }
            }
        }
        true
    }

    /// Enter on the Profiles row: acts on the part with keyboard focus.
    pub(super) fn confirm_profile_focus(&mut self, now: Instant) {
        match self.scene.profile_focus {
            ProfileFocus::Dropdown => self.open_profile_dropdown(),
            ProfileFocus::ApplyButton => self.apply_profile(),
            ProfileFocus::Button(button) => self.press_profile_button(button),
            ProfileFocus::AddKey => self.add_profile_key(now),
            ProfileFocus::KeySlot(i) => self.change_profile_key(i, now),
            ProfileFocus::KeyOff(i) => self.remove_profile_key(i),
        }
    }

    /// Handles a key while the list is open. Returns `false` if the key was not for the list; the list is then
    /// closed and the key is handled as usual.
    pub(super) fn handle_profile_dropdown_key(&mut self, act: u32) -> bool {
        let Some(highlighted) = self.scene.highlighted_profile_index else { return false };
        let count = self.scene.profiles.names.len();
        if count == 0 || act & BACK != 0 {
            self.scene.highlighted_profile_index = None;
        } else if act & UP != 0 {
            self.scene.highlighted_profile_index = Some((highlighted + count - 1) % count);
            self.scene.scroll_to_highlighted_profile();
        } else if act & DOWN != 0 {
            self.scene.highlighted_profile_index = Some((highlighted + 1) % count);
            self.scene.scroll_to_highlighted_profile();
        } else if act & CONFIRM != 0 {
            self.select_profile(highlighted);
        } else {
            self.scene.highlighted_profile_index = None;
            return false;
        }
        true
    }
}

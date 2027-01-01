//! VI8: PC keys and mouse (`keyboard\vi8-keyboard.dll` beside the core). The page shows and changes the module's own files:
//! `native-bindings.ini` (the keys), `native-input.ini` (whether it is on, its menu's key) and `bindings.ini` (the mouse).
//! The module reads the first and the last again while the game runs. Only lines the module ships are written, only their
//! values, and every comment stays.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{config::Config, mods, settings};

const DLL: &str = "vi8-keyboard.dll";
/// The keys VI8 ships, the module's own copy of which it writes when the file is missing.
const DEFAULT_KEYS: &str = include_str!("../../../../keyboard/docs/vi8-bindings.ini");
/// The mouse file as the module writes it (`DEFAULT_BINDINGS_INI` in its `mnk.rs`).
const DEFAULT_MOUSE: &str = include_str!("../../../../keyboard/docs/vi8-mouse.ini");
const DEFAULT_OPTIONS: &str = include_str!("../../../../keyboard/docs/vi8-input.ini");
/// The mouse options the page has, with what the module takes without a line.
const MOUSE: [(&str, &str); 14] = [
    ("AimSensitivity", "0.0015"),
    ("WeaponAimSensitivity", "same"),
    ("ScopeSensitivity", "same"),
    ("SteadyAimSensitivity", "0.3"),
    ("InvertY", "0"),
    ("AimToggle", "0"),
    ("InteractToggle", "0"),
    ("MouseCar", "camera"),
    ("MouseBoat", "camera"),
    ("MouseBike", "camera"),
    ("MousePlane", "camera"),
    ("MouseHelicopter", "camera"),
    ("MousePlaneInvert", "0"),
    ("MouseHelicopterInvert", "0"),
];
const OPTIONS: [&str; 3] = ["Enabled", "MenuKey", "PhoneTranslated"];
const MOST: u64 = 512 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum File {
    Keys,
    Options,
    Mouse,
}

impl File {
    fn name(self) -> &'static str {
        match self {
            Self::Keys => "native-bindings.ini",
            Self::Options => "native-input.ini",
            Self::Mouse => "bindings.ini",
        }
    }
}

type Lines = BTreeMap<String, String>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Keyboard {
    /// The module is beside this core.
    installed: bool,
    enabled: bool,
    menu_key: String,
    /// A translation of the texts is on the phone too.
    phone_translated: bool,
    path: PathBuf,
    keys: Lines,
    defaults: Lines,
    mouse: Lines,
    mouse_defaults: Lines,
}

/// The name and the value of a line, without its comment.
fn parts(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.split(['#', ';']).next()?.split_once('=')?;
    Some((name.trim(), value.trim()))
}

/// The lines of `text`; of a name given twice the last, as the module reads it.
fn lines(text: &str) -> Lines {
    text.lines().filter_map(parts).filter(|(name, _)| !name.is_empty()).map(|(name, value)| (name.to_owned(), value.to_owned())).collect()
}

fn value<'a>(lines: &'a Lines, name: &str) -> Option<&'a str> {
    lines.iter().find(|(other, _)| other.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
}

fn dir(config: &Config) -> Result<PathBuf> {
    let core = &config.paths.larp_exe;
    Ok(core.parent().filter(|dir| dir.is_absolute()).context("Choose the VODKA core in Settings → Launcher → Folders first.")?.join("keyboard"))
}

fn read(path: &Path) -> Result<Option<String>> {
    Ok(mods::read_optional(path, MOST)?.map(|bytes| String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').to_owned()))
}

fn off(value: &str) -> bool {
    matches!(value.to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no")
}

pub fn load(config: &Config) -> Result<Keyboard> {
    let dir = dir(config)?;
    let options = lines(&read(&dir.join(File::Options.name()))?.unwrap_or_else(|| DEFAULT_OPTIONS.to_owned()));
    let defaults = lines(DEFAULT_KEYS);
    // A file of an earlier version has not every line yet: the module adds them at its next start, with these keys.
    let mut keys = defaults.clone();
    if let Some(text) = read(&dir.join(File::Keys.name()))? {
        let file = lines(&text);
        for (name, shown) in &mut keys {
            if let Some(own) = value(&file, name) {
                own.clone_into(shown);
            }
        }
    }
    let own = lines(&read(&dir.join(File::Mouse.name()))?.unwrap_or_default());
    let mouse_defaults: Lines = MOUSE.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
    let mouse = mouse_defaults.iter().map(|(name, default)| (name.clone(), value(&own, name).unwrap_or(default).to_owned())).collect();
    Ok(Keyboard {
        installed: mods::metadata(&dir.join(DLL))?.is_some_and(|m| m.is_file()),
        enabled: !value(&options, "Enabled").is_some_and(off),
        menu_key: value(&options, "MenuKey").unwrap_or("none").to_owned(),
        phone_translated: value(&options, "PhoneTranslated").is_some_and(|v| !off(v)),
        path: dir.join(File::Keys.name()),
        keys,
        defaults,
        mouse,
        mouse_defaults,
    })
}

/// Whether `value` can stand on a line: keys by name, `none`, numbers, and the `@ INPUT_...` some lines have.
fn fits(value: &str) -> bool {
    value.len() <= 200 && value.chars().all(|c| c.is_ascii_alphanumeric() || " ,+@_.".contains(c))
}

/// `text` with the values of `changes`; a line that is not there is added at the end.
fn changed(text: &str, changes: &Lines) -> String {
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut left: Vec<(&String, &String)> = changes.iter().collect();
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let change = parts(line).and_then(|(name, _)| changes.iter().find(|(other, _)| other.eq_ignore_ascii_case(name)));
        let Some((name, value)) = change else {
            out.push(line.to_owned());
            continue;
        };
        left.retain(|(other, _)| *other != name);
        let comment = line.find(['#', ';']).map(|at| format!("  {}", &line[at..])).unwrap_or_default();
        out.push(format!("{} = {value}{comment}", line[..line.find('=').unwrap_or(0)].trim_end()));
    }
    out.extend(left.into_iter().map(|(name, value)| format!("{name} = {value}")));
    out.join(end) + end
}

/// The lines whose keys stood on one another until 0.2.1, as they were and as they are: the radio on the reload's key, the trunk's and the wheel's
/// buttons on two things each, picking up a weapon on the wheel's key.
const APART: [(&str, Option<&str>); 9] = [
    ("INPUT_HUD_QUICK_SELECT_NEXT_ITEM", Some("WheelDown")),
    ("INPUT_HUD_QUICK_SELECT_PREV_ITEM", Some("WheelUp")),
    ("WheelTab", Some("Mouse2, E")),
    ("INPUT_HUD_QUICK_SELECT_NEXT_WHEEL", Some("none, E")),
    ("INPUT_VEH_OPEN_VEHICLE_MENU", Some("none, R")),
    ("INPUT_TAG_TARGET", Some("none, Mouse1")),
    ("INPUT_DETONATE", Some("none, G")),
    ("INPUT_PICKUP", None),
    ("INPUT_DRAW_WEAPON_DRIVING", None),
];
const DONE: &str = "# VI8 keys: 2";

/// Once for a file of an earlier version, before the game starts: [`APART`]. A line the player has changed stays theirs.
pub fn take_apart(dir: &Path) -> Result<()> {
    let path = dir.join(File::Keys.name());
    let Some(text) = read(&path)?.filter(|text| !text.contains(DONE)) else { return Ok(()) };
    let (own, shipped) = (lines(&text), lines(DEFAULT_KEYS));
    let changes: Lines = APART
        .iter()
        .filter(|(name, was)| value(&own, name) == *was)
        .filter_map(|(name, _)| Some(((*name).to_owned(), value(&shipped, name)?.to_owned())))
        .collect();
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    settings::atomic_write(&path, format!("{DONE}{end}{}", changed(&text, &changes)).as_bytes())
}

pub fn save(config: &Config, file: File, changes: &Lines) -> Result<Keyboard> {
    let known = |name: &str| match file {
        File::Keys => value(&lines(DEFAULT_KEYS), name).is_some() && !name.eq_ignore_ascii_case("MigratedTo"),
        File::Options => OPTIONS.contains(&name),
        File::Mouse => MOUSE.iter().any(|(other, _)| *other == name),
    };
    for (name, value) in changes {
        ensure!(known(name) && fits(value), "Unexpected key line: {name}");
    }
    let dir = dir(config)?;
    ensure!(mods::metadata(&dir)?.is_some_and(|m| m.is_dir()), "The keyboard module is missing. Install VI8 again.");
    let path = dir.join(file.name());
    let before = read(&path)?;
    let text = before.clone().unwrap_or_else(|| match file {
        File::Keys => DEFAULT_KEYS.to_owned(),
        File::Options => DEFAULT_OPTIONS.to_owned(),
        File::Mouse => DEFAULT_MOUSE.to_owned(),
    });
    let new = changed(&text, changes);
    if before.as_deref() != Some(&new) {
        settings::atomic_write(&path, new.as_bytes())?;
    }
    load(config)
}

/// Every key as VI8 ships it. The file from before stays beside it.
pub fn reset(config: &Config) -> Result<Keyboard> {
    let path = dir(config)?.join(File::Keys.name());
    if let Some(text) = read(&path)?
        && Sha256::digest(&text) != Sha256::digest(DEFAULT_KEYS)
    {
        settings::atomic_write(&path.with_file_name("native-bindings.before-reset.ini"), text.as_bytes())?;
        settings::atomic_write(&path, DEFAULT_KEYS.as_bytes())?;
    }
    load(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(root: &Path) -> Config {
        let mut config = Config::default();
        config.paths.larp_exe = root.join("vi8-runtime.exe");
        std::fs::create_dir_all(root.join("keyboard")).unwrap();
        config
    }

    fn one(name: &str, value: &str) -> Lines {
        Lines::from([(name.to_owned(), value.to_owned())])
    }

    #[test]
    fn without_files_the_shipped_keys_show_and_nothing_is_written() {
        let root = tempfile::tempdir().unwrap();
        let shown = load(&at(root.path())).unwrap();
        assert!(!shown.installed && shown.enabled && shown.keys == shown.defaults && shown.menu_key == "none");
        assert_eq!((shown.keys["BlinkerLeft"].as_str(), shown.keys["HighBeam"].as_str()), ("Q", "T"));
        assert_eq!(std::fs::read_dir(root.path().join("keyboard")).unwrap().count(), 0);
    }

    #[test]
    fn keys_that_stood_on_one_another_are_taken_apart_once() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("native-bindings.ini");
        take_apart(root.path()).unwrap();
        assert!(!path.exists());
        std::fs::write(&path, "MoveUp = W\nWheelTab = Mouse2, E\nINPUT_DETONATE = none, U\nINPUT_VEH_OPEN_VEHICLE_MENU = none, R\n").unwrap();
        take_apart(root.path()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let now = lines(&text);
        assert!(text.starts_with(DONE));
        assert_eq!((now["WheelTab"].as_str(), now["INPUT_VEH_OPEN_VEHICLE_MENU"].as_str(), now["INPUT_PICKUP"].as_str()), ("Mouse2", "none, N", "none, E"));
        assert_eq!(now["INPUT_DETONATE"], "none, U", "the player's own");
        // Put back by hand: it stays.
        std::fs::write(&path, text.replace("none, N", "none, R")).unwrap();
        take_apart(root.path()).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("none, R"));
        assert!(DEFAULT_KEYS.contains(DONE));
    }

    #[test]
    fn a_change_keeps_every_other_line_and_comment() {
        let root = tempfile::tempdir().unwrap();
        let config = at(root.path());
        let path = root.path().join("keyboard/native-bindings.ini");
        std::fs::write(&path, "# mine\r\nMoveUp = W\r\nhighbeam = T # lights\r\nOdd = 1\r\n").unwrap();
        let shown = save(&config, File::Keys, &one("HighBeam", "K")).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine\r\nMoveUp = W\r\nhighbeam = K  # lights\r\nOdd = 1\r\n");
        assert_eq!(shown.keys["HighBeam"], "K");
        assert_eq!(shown.keys["BlinkerLeft"], "Q", "a line the file has not yet shows the shipped key");
        assert!(!shown.keys.contains_key("Odd"));
        save(&config, File::Keys, &one("BlinkerLeft", "U")).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().ends_with("Odd = 1\r\nBlinkerLeft = U\r\n"));
    }

    #[test]
    fn only_known_lines_and_plain_values_are_written() {
        let root = tempfile::tempdir().unwrap();
        let config = at(root.path());
        for (file, name, value) in [
            (File::Keys, "Odd", "K"), (File::Keys, "MigratedTo", "9"), (File::Keys, "MoveUp", "W\nLT = K"), (File::Keys, "MoveUp", "W # x"),
            (File::Options, "PhoneOnly", "1"), (File::Mouse, "Sensitivity", "1"),
        ] {
            assert!(save(&config, file, &one(name, value)).is_err(), "{name} = {value}");
        }
        assert_eq!(std::fs::read_dir(root.path().join("keyboard")).unwrap().count(), 0);
    }

    #[test]
    fn the_mouse_file_is_the_modules_own() {
        let source = include_str!("../../../../keyboard/crates/larp-hle/src/modules/gameinput/mnk.rs").replace("\r\n", "\n");
        assert!(source.contains(&format!("const DEFAULT_BINDINGS_INI: &str = \"\\\n{}\";", DEFAULT_MOUSE.replace("\r\n", "\n"))));
        for (name, value) in MOUSE {
            assert_eq!(super::value(&lines(DEFAULT_MOUSE), name), Some(value), "{name}");
        }
    }

    #[test]
    fn it_can_be_switched_off_and_the_keys_put_back() {
        let root = tempfile::tempdir().unwrap();
        let config = at(root.path());
        assert!(!save(&config, File::Options, &one("Enabled", "0")).unwrap().enabled);
        assert!(save(&config, File::Options, &one("Enabled", "1")).unwrap().enabled);
        // A translation stays off the phone until it is asked for.
        assert!(!load(&config).unwrap().phone_translated);
        assert!(save(&config, File::Options, &one("PhoneTranslated", "1")).unwrap().phone_translated);
        assert!(!save(&config, File::Options, &one("PhoneTranslated", "0")).unwrap().phone_translated);
        assert_eq!(save(&config, File::Mouse, &one("InvertY", "1")).unwrap().mouse["InvertY"], "1");
        save(&config, File::Keys, &one("MoveUp", "K")).unwrap();
        let shown = reset(&config).unwrap();
        assert_eq!(shown.keys, shown.defaults);
        assert!(std::fs::read_to_string(root.path().join("keyboard/native-bindings.before-reset.ini")).unwrap().contains("MoveUp = K"));
        assert_eq!(std::fs::read_to_string(root.path().join("keyboard/native-bindings.ini")).unwrap(), DEFAULT_KEYS);
    }
}

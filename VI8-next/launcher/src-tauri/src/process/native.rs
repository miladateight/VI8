//! VI8's engine: Darner (TrustNo1, GPL-3.0-or-later, from Hustler by CoinTosser) with VI8's changes, which makes a Windows program
//! of the title on the player's PC and draws it with a renderer of its own. `VI8-Engine.exe` (Darner's `darner.exe`) lies beside VI8's first core, where it
//! finds the same mods and runtimes, makes the folder `native` there, and is started in the core's place with the same choices. It
//! plays on with the same saves and settings (both keep them alike); its logs are in `data-native`, its caches in `cache-native`.
//! The title's folder is only read. Where it is not there, or the card is too old for it, the first core plays.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

use super::runtimes::MFG_UI_INI;
use crate::{config::Config, save_import, settings};

pub(crate) const NATIVE: &str = "native";
/// VI8's first core.
pub(crate) const CLASSIC: &str = "classic";
/// `launch.engine`'s values. (Up to 0.1.9 it was `vi8`, written down without having been chosen: it becomes the default.)
pub(crate) const ENGINES: &[&str] = &[NATIVE, CLASSIC];
const DATA: &str = "data-native";
pub(crate) const CACHE: &str = "cache-native";

/// What the two engines know by the same name behind `LARP_` and `DARNER_`. All else is VI8's alone and stays away.
const SHARED: &[&str] = &[
    "AIM_VIGNETTE", "CROWD_DENSITY", "DARK_EDGES", "DEPTH_OF_FIELD", "DISPLAY_MODE", "DLSS_PATH", "DLSS_PRESET", "DSTORAGE_CACHE_GB",
    "DS_HAPTICS", "DS_LIGHTBAR", "DS_TRIGGERS", "DS_TRIGGER_STRENGTH", "FIRST_PERSON", "FRAME_GENERATION", "FRAME_GENERATOR", "FRAME_RATE",
    "FSR_PATH", "GAME_LANGUAGE", "HDR", "HDR_PAPER_WHITE", "HEAT_HAZE", "MIP_BIAS", "NO_TEARING", "OVERLAY_THEME", "OWNED", "PANEL_SCALE", "PERF_OVERLAY",
    "RAIN_FIX", "REFLEX", "RESOLUTION", "RR", "RR_PRESET", "SHARPENER", "SHARPENING", "STREAMLINE_DIR", "TEXTURE_DETAIL", "TRAFFIC_DENSITY",
    "UPSCALER", "UPSCALER_SCALE", "VIGNETTE", "VSYNC", "WEATHER_FIX", "XESS_PATH",
];

/// Whether it plays: it is chosen, it is there, and the card is none of those that need the core for old Radeons.
pub(crate) fn plays(config: &Config) -> bool {
    let core = &config.paths.larp_exe;
    config.launch.engine == NATIVE
        && core.parent().is_some_and(there)
        && !super::old_radeon::wanted(crate::hardware::detect().vendor_id, core)
}

/// Whether it is in `root`.
pub(crate) fn there(root: &Path) -> bool {
    cfg!(windows) && program(root).is_file()
}

/// The engine's program, in `root` (the folder of VI8's core).
pub(crate) fn program(root: &Path) -> PathBuf {
    root.join(PROGRAM)
}

/// The engine's start, by the name Windows shows when it asks for administrator rights.
const PROGRAM: &str = "VI8-Engine.exe";

pub(crate) fn data_dir(root: &Path) -> PathBuf {
    root.join(DATA)
}

/// The start of VI8's core, `core`, as a start of the native engine. `play`: a player's own start and not a benchmark's, before
/// the first of which the saves are backed up.
pub(crate) fn start(core: &Command, config: &Config, root: &Path, play: bool) -> Result<Command> {
    // (What it was called in 0.2.0. Left there, it would only confuse.)
    let _ = std::fs::remove_file(root.join("darner.exe"));
    let program = program(root);
    let (home, cache) = (data_dir(root), root.join(CACHE));
    let data = crate::config::absolute(&config.paths.data_dir)?;
    if play {
        keep_saves(&data, &home)?;
    }
    let mut child = super::command(&program);
    child
        .current_dir(program.parent().context("the engine's folder")?)
        .arg("run")
        .arg(config.paths.game_dir.join(crate::config::GAME_EXE))
        .args(["--console", &config.launch.console])
        .env("DARNER_HOME", &home)
        .env("DARNER_DATA_DIR", &data)
        .env("DARNER_CACHE_DIR", &cache)
        // (Options it has renamed stay in the settings file by the names VI8 knows.)
        .env("DARNER_FORMER_KEYS", "1")
        // (VI8 brings it, and its newer versions.)
        .env("DARNER_UPDATE_CHECK", "0")
        // (With a console to answer in, it asks there whether to fetch files, and waits: the window is hidden, so nobody sees it.)
        .stdin(std::process::Stdio::null())
        // (The launcher reads what it says, and by that when it ends.)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    for (name, value) in core.get_envs() {
        let shared = name.to_str().and_then(|name| name.strip_prefix("LARP_")).filter(|name| SHARED.contains(name));
        if let (Some(name), Some(value)) = (shared, value) {
            child.env(format!("DARNER_{name}"), value);
        }
    }
    unlocked(core, &mut child);
    if value(core, "LARP_MFG_UNLOCKER").is_some()
        && let Err(error) = unlockers_keys(root)
    {
        eprintln!("The unlocker's menu keeps its own key: {error:#}");
    }
    let chosen = settings::load(&data)?;
    if asks_for_dlss(&chosen) && !by_dlss(core) {
        child.env("DARNER_FRAME_GENERATOR", "fsr");
    }
    as_vi8(&mut child, &chosen);
    // (Its settings file has no such rates; its variable takes any.)
    if let Some(rate @ ("25" | "35")) = chosen.get("frame_rate").map(String::as_str) {
        child.env("DARNER_FRAME_RATE", rate);
    }
    if config.launch.disable_native_mods {
        child.env("DARNER_NO_MODS", "1");
    } else if root.join("keyboard").join("vi8-keyboard.dll").is_file() {
        // (Beside the folder `mods`, which it reads by itself: VI8's keyboard and mouse, with the player's keys.)
        if let Err(why) = crate::keyboard::take_apart(&root.join("keyboard")) {
            eprintln!("The keys of an earlier version stay as they are: {why:#}");
        }
        child.env("DARNER_MODS_DIR", root.join("keyboard"));
    }
    // (It would ask Windows for administrator rights to write the driver's profile. VI8 has a page for that.)
    decline_profile(&home);
    Ok(child)
}

fn decline_profile(home: &Path) {
    let no = home.join("nv-heap-declined");
    if !no.exists() {
        let _ = std::fs::create_dir_all(home).and_then(|()| std::fs::write(no, "VI8 starts this engine.\r\n"));
    }
}

/// It shows itself as VI8: VI8's frame panel, and the keys VI8's settings name for the menu and for that panel.
fn as_vi8(child: &mut Command, chosen: &settings::Values) {
    let key = |name: &str, usual: &str| chosen.get(name).map_or(usual, String::as_str).to_uppercase();
    child
        .env("DARNER_VI8", "1")
        // (Its own frame rate in the corner, and its advice at the start of a game.)
        .env("DARNER_FPS_LINE", "0")
        .env("DARNER_ADVISOR", "0")
        // (The threads that load the world stand with the others and not behind them: with six processors, all of them busy in a fast drive, they came a
        // quarter of a second late now and then. Two flights: late by half as much at the worst, and no frame lost.)
        .env("DARNER_TITLE_PRIORITIES", "normal")
        .env("DARNER_VI8_KEYS", format!("{},{}", key("menu_key", "f10"), key("panel_key", "f9")))
        .env("DARNER_VI8_VERSION", include_str!("../../../../VI8-VERSION").trim());
}

/// The unlocker for an RTX 20 or 30 as the start of VI8's core, `core`, has it, if it has one: this engine takes the same file
/// by another name, and has DLSS make frames in between through Streamline.
fn unlocked(core: &Command, child: &mut Command) {
    if let Some(dll) = value(core, "LARP_MFG_UNLOCKER") {
        child.env("DARNER_MFG_UNLOCKER_DLL", dll);
    }
}

/// The unlocker keeps its menu's key and looks beside the program it is in, and that is another one here: what the player chose goes along once, and
/// its menu does not open by itself.
fn unlockers_keys(root: &Path) -> Result<()> {
    let folder = game_in(root).parent().context("the game's folder")?.to_owned();
    let (from, to) = (root.join(MFG_UI_INI), folder.join(MFG_UI_INI));
    let named = |text: &str| text.lines().any(|line| line.trim_start().to_ascii_lowercase().starts_with("togglekey"));
    let ours = settings::read_optional(&from)?;
    if named(&ours) && !named(&settings::read_optional(&to)?) {
        std::fs::create_dir_all(&folder)?;
        settings::atomic_write(&to, ours.as_bytes())?;
    }
    if folder.is_dir() {
        super::runtimes::mark_mfg_menu_seen(&folder);
    }
    Ok(())
}

fn value<'a>(command: &'a Command, name: &str) -> Option<&'a std::ffi::OsStr> {
    command.get_envs().find(|(n, _)| *n == name)?.1.filter(|value| !value.is_empty())
}

/// Whether DLSS makes frames in between here: on an RTX 40 or 50, and on an older one with the unlocker.
pub(crate) fn by_dlss(core: &Command) -> bool {
    value(core, "LARP_MFG_UNLOCKER").is_some() || matches!(crate::hardware::detect().arch.as_str(), "ada" | "blackwell")
}

/// Told to generate by DLSS where that cannot (`by_dlss`), this engine makes no frames in between: FSR makes them then.
fn asks_for_dlss(chosen: &settings::Values) -> bool {
    !matches!(chosen.get("frame_generator").map(String::as_str), Some("fsr" | "xess"))
}

/// A benchmark's settings as this engine can keep them.
pub(crate) fn fitted(settings: &str, by_dlss: bool) -> Result<String> {
    if asks_for_dlss(&settings::parse(settings)) && !by_dlss {
        return settings::rewrite(settings, &settings::Values::from([("frame_generator".to_owned(), "fsr".to_owned())]));
    }
    Ok(settings.to_owned())
}

/// A backup of the saves before this engine writes among them for the first time. (Without one it does not start.)
fn keep_saves(data: &Path, home: &Path) -> Result<()> {
    let done = home.join("saves-backed-up");
    if done.exists() {
        return Ok(());
    }
    save_import::before_engine(data).context("Backing up the saves before the first start of the Native engine")?;
    std::fs::create_dir_all(home)?;
    std::fs::write(done, "VI8 backed the saves up before this engine first used them.\r\n")?;
    Ok(())
}

/// The game's program, which the engine's start makes, starts and leaves behind, if `command` is such a start.
pub(super) fn hands_over(command: &Command) -> Option<PathBuf> {
    let program = Path::new(command.get_program());
    (program.file_name()? == PROGRAM).then_some(game_in(program.parent()?))
}

/// How many of the missing shaders are made, from a line of the engine's: `step 1 1 preload.step.build WORK OF_ALL MADE MISSING`, or without
/// the last two.
pub(super) fn progress(line: &str) -> Option<(u64, u64)> {
    let words: Vec<&str> = line.strip_prefix("step ")?.split_whitespace().collect();
    let [.., made, missing] = words[..] else { return None };
    matches!(words.len(), 5 | 7).then_some(())?;
    Some((made.parse().ok()?, missing.parse().ok()?))
}

/// The game's program in the engine's folder.
pub(crate) fn game_in(folder: &Path) -> PathBuf {
    folder.join("native").join("darner.exe")
}

/// A benchmark's `runner`, set up for VI8's core, as the native engine reads it. The benchmark puts its own mod in; the
/// player's stay out.
pub(crate) fn renamed(runner: &mut Command, root: &Path, console: &str) {
    let all: Vec<_> = runner.get_envs().filter_map(|(name, value)| Some((name.to_str()?.to_owned(), value.map(ToOwned::to_owned)))).collect();
    for (name, value) in all {
        let Some(bare) = name.strip_prefix("LARP_") else { continue };
        if bare == "MFG_UNLOCKER"
            && let Some(dll) = &value
        {
            runner.env("DARNER_MFG_UNLOCKER_DLL", dll);
        }
        if let Some(value) = value.filter(|_| SHARED.contains(&bare)) {
            runner.env(format!("DARNER_{bare}"), value);
        }
        runner.env_remove(&name);
    }
    runner.env("DARNER_HOME", data_dir(root)).env("DARNER_CONSOLE", console).env_remove("DARNER_MODS_DIR");
    as_vi8(runner, &settings::Values::new());
    // (`VI8_NATIVE_MODS=1`, for trials: a round with the folder `mods` and VI8's keyboard, as in play.)
    if std::env::var_os("VI8_NATIVE_MODS").is_some() {
        runner.env("DARNER_MODS_DIR", root.join("keyboard")).env_remove("DARNER_NO_MODS");
    } else {
        // (The newest VIrage looks the title's code over and refuses what a mod loader has changed.)
        runner.env("DARNER_NO_MODS", "1").env("DARNER_NO_PROXIES", "1");
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::{collections::BTreeMap, fs, path::Path, process::Command};

    use super::{CLASSIC, DATA, MFG_UI_INI, NATIVE, fitted, game_in, hands_over, keep_saves, plays, program, renamed, start};
    use crate::{config::Config, settings};

    #[test]
    fn a_line_of_the_engines_tells_how_far_the_shaders_are() {
        use super::progress;
        assert_eq!(progress("step 1 1 preload.step.build 245287 992552 362 1628"), Some((362, 1628)));
        assert_eq!(progress("step 2 6 native.step.programs 12 300"), Some((12, 300)));
        assert_eq!(progress("steps done"), None);
    }

    fn env(command: &Command) -> BTreeMap<String, Option<String>> {
        let text = |s: &std::ffi::OsStr| s.to_string_lossy().into_owned();
        command.get_envs().map(|(name, value)| (text(name), value.map(text))).collect()
    }

    fn installed(root: &Path) -> Config {
        fs::create_dir_all(program(root).parent().unwrap()).unwrap();
        fs::write(program(root), "").unwrap();
        let mut config = Config::default();
        assert_eq!(config.launch.engine, NATIVE, "what a new installation plays with");
        config.paths.larp_exe = root.join("vi8-runtime.exe");
        config.launch.console = "series-s".into();
        config.paths.game_dir = root.join("title");
        config.paths.data_dir = root.join("data");
        config
    }

    #[test]
    fn it_is_started_with_what_both_engines_know_and_the_players_own_data() {
        let root = tempfile::tempdir().unwrap();
        let config = installed(root.path());
        assert!(plays(&config));
        let mut core = Command::new(root.path().join("vi8-runtime.exe"));
        core.env("LARP_MFG_UNLOCKER", "u.dll").env("LARP_UPSCALER", "dlss").env("LARP_CACHE_DIR", "ours").env("LARP_SHADER_REPLACE", "ours").env("LARP_RESOLUTION", "1920x1080");
        let child = start(&core, &config, root.path(), true).unwrap();
        assert_eq!(child.get_program(), program(root.path()).as_os_str());
        let args: Vec<_> = child.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args[0], "run");
        assert!(args[1].ends_with(r"title\game_scarlett_master.exe"));
        assert_eq!(args[2..], ["--console", "series-s"]);
        let env = env(&child);
        assert_eq!(env["DARNER_UPSCALER"].as_deref(), Some("dlss"));
        assert_eq!(env["DARNER_MFG_UNLOCKER_DLL"].as_deref(), Some("u.dll"), "the unlocker by the name this engine knows");
        assert_eq!(env["DARNER_RESOLUTION"].as_deref(), Some("1920x1080"));
        assert!(env["DARNER_CACHE_DIR"].as_deref().unwrap().ends_with("cache-native") && !env.contains_key("DARNER_SHADER_REPLACE"));
        assert!(env["DARNER_HOME"].as_deref().unwrap().ends_with(DATA));
        assert_eq!(env["DARNER_DATA_DIR"].as_deref(), config.paths.data_dir.to_str(), "the saves and settings both engines share");
        assert!(!env.contains_key("DARNER_FRAME_RATE"));
        assert_eq!((env["DARNER_VI8"].as_deref(), env["DARNER_VI8_KEYS"].as_deref()), (Some("1"), Some("F10,F9")), "VI8's own panel and keys");
        assert_eq!((env["DARNER_FPS_LINE"].as_deref(), env["DARNER_ADVISOR"].as_deref()), (Some("0"), Some("0")), "no words of its own over the game");
        settings::atomic_write(&settings::path(&config.paths.data_dir), b"[picture]\nframe_rate = 25\npanel_key = f11\n").unwrap();
        let env = self::env(&start(&core, &config, root.path(), false).unwrap());
        assert_eq!(env["DARNER_FRAME_RATE"].as_deref(), Some("25"), "a rate its settings file does not know");
        assert_eq!(env["DARNER_VI8_KEYS"].as_deref(), Some("F10,F11"));
        // Nothing in the title's folder, and the question about the driver's profile answered.
        assert!(!root.path().join("title").exists());
        assert!(root.path().join("data-native/nv-heap-declined").is_file());
        assert!(!env.contains_key("DARNER_MODS_DIR"), "no keyboard of ours there");
        assert_eq!(hands_over(&child), Some(game_in(root.path())));
        assert_eq!(hands_over(&core), None);
    }

    #[test]
    fn the_unlockers_menu_opens_with_the_key_the_player_chose() {
        let root = tempfile::tempdir().unwrap();
        let config = installed(root.path());
        let mut core = Command::new("vi8-runtime.exe");
        let there = root.path().join("native").join(MFG_UI_INI);
        fs::write(root.path().join(MFG_UI_INI), "[Overlay]\r\nFirstLaunchMenuShown=1\r\nToggleKey=219\r\n").unwrap();
        // Without the unlocker it is nobody's.
        start(&core, &config, root.path(), false).unwrap();
        assert!(!there.exists());
        core.env("LARP_MFG_UNLOCKER", "u.dll");
        start(&core, &config, root.path(), false).unwrap();
        assert!(fs::read_to_string(&there).unwrap().contains("ToggleKey=219"));
        // One chosen there stays, and its menu does not open by itself.
        fs::write(&there, "[Overlay]\r\nToggleKey=45\r\n").unwrap();
        start(&core, &config, root.path(), false).unwrap();
        let text = fs::read_to_string(&there).unwrap();
        assert!(text.contains("ToggleKey=45") && text.contains("FirstLaunchMenuShown=1"), "{text}");
    }

    #[test]
    fn where_it_is_not_or_is_not_wanted_the_first_core_plays() {
        let root = tempfile::tempdir().unwrap();
        let mut config = installed(root.path());
        config.launch.engine = CLASSIC.into();
        assert!(!plays(&config));
        config.launch.engine = NATIVE.into();
        fs::remove_file(program(root.path())).unwrap();
        assert!(!plays(&config));
    }

    #[test]
    fn the_saves_are_backed_up_once_before_it_first_writes_among_them() {
        use crate::save_import::{TITLE, save_layout};
        let root = tempfile::tempdir().unwrap();
        let (data, home) = (root.path().join("data"), root.path().join("data-native"));
        let slot = save_layout::container_dir(&data.join(TITLE).join("saves/0009000000000001/00000000-0000-0000-0000-00007952987a"), "SARC0001");
        fs::create_dir_all(slot.join("v1")).unwrap();
        fs::write(slot.join("v1/manifest"), save_layout::manifest("SARC0001", "", &["part"])).unwrap();
        fs::write(slot.join("v1/blobs"), 1u32.to_le_bytes()).unwrap();
        fs::write(slot.join("v1/0"), "played").unwrap();
        let backups = || {
            let all: Vec<_> = fs::read_dir(data.join(TITLE)).unwrap().map(|e| e.unwrap().path()).filter(|p| p.file_name().unwrap() != "saves").collect();
            all
        };
        keep_saves(&data, &home).unwrap();
        let first = backups();
        assert_eq!(first.len(), 1);
        let copy = first[0].join(slot.strip_prefix(data.join(TITLE)).unwrap()).join("v1/0");
        assert_eq!(fs::read(copy).unwrap(), b"played");
        assert_eq!(fs::read(slot.join("v1/0")).unwrap(), b"played", "the player's own stay where they are");
        keep_saves(&data, &home).unwrap();
        assert_eq!(backups(), first);
        // A new player has nothing to keep yet.
        let new = root.path().join("new");
        keep_saves(&new, &root.path().join("new-native")).unwrap();
        assert!(!new.exists());
    }

    #[test]
    fn frames_in_between_come_from_what_the_card_can_do() {
        let text = "[picture]\nframe_generation = 2x\nframe_generator = dlss\n";
        assert!(fitted(text, false).unwrap().contains("frame_generator = fsr"));
        assert!(fitted(text, false).unwrap().contains("frame_generation = 2x"));
        assert_eq!(fitted(text, true).unwrap(), text);
        let xess = "[picture]\nframe_generator = xess\n";
        assert_eq!(fitted(xess, false).unwrap(), xess);
    }

    #[test]
    fn a_benchmark_gives_it_the_same_choices_and_no_mod_but_its_own() {
        let root = tempfile::tempdir().unwrap();
        let mut runner = Command::new("virage.exe");
        runner.env("LARP_MFG_UNLOCKER", "u.dll").env("LARP_FRAME_RATE", "1000").env("LARP_MODS_DIR", "players").env("LARP_NO_MODS", "1").env("VIRAGE_X", "stays");
        renamed(&mut runner, root.path(), "series-x");
        let env = env(&runner);
        assert_eq!(env["DARNER_FRAME_RATE"].as_deref(), Some("1000"));
        assert_eq!(env["DARNER_MFG_UNLOCKER_DLL"].as_deref(), Some("u.dll"));
        assert_eq!(env["DARNER_NO_MODS"].as_deref(), Some("1"));
        assert_eq!(env["DARNER_CONSOLE"].as_deref(), Some("series-x"));
        assert_eq!(env["VIRAGE_X"].as_deref(), Some("stays"));
        assert!(env["LARP_MODS_DIR"].is_none() && env["DARNER_MODS_DIR"].is_none());
    }
}

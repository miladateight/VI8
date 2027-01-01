//! The second engine: Darner (TrustNo1, GPL-3.0-or-later, from Hustler by CoinTosser), which makes a Windows program of the
//! title on the player's PC and draws it with a renderer of its own. `darner.exe` lies beside VI8's core, where it finds the same
//! mods and runtimes, makes the folder `native` there, and is started in the core's place with the same choices. What it keeps
//! stays apart: saves, settings and logs in `data-native`, caches in `cache-native`. The title's folder is only read.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::{config::Config, save_import, settings};

pub(crate) const NATIVE: &str = "native";
/// `launch.engine`'s values. The first is VI8's own core.
pub(crate) const ENGINES: &[&str] = &["vi8", NATIVE];
const DATA: &str = "data-native";
pub(crate) const CACHE: &str = "cache-native";

/// What the two engines know by the same name behind `LARP_` and `DARNER_`. All else is VI8's alone and stays away.
const SHARED: &[&str] = &[
    "AIM_VIGNETTE", "CROWD_DENSITY", "DARK_EDGES", "DEPTH_OF_FIELD", "DISPLAY_MODE", "DLSS_PATH", "DLSS_PRESET", "DSTORAGE_CACHE_GB",
    "DS_HAPTICS", "DS_LIGHTBAR", "DS_TRIGGERS", "DS_TRIGGER_STRENGTH", "FIRST_PERSON", "FRAME_GENERATION", "FRAME_GENERATOR", "FRAME_RATE",
    "FSR_PATH", "GAME_LANGUAGE", "HDR", "HDR_PAPER_WHITE", "HEAT_HAZE", "MIP_BIAS", "NO_TEARING", "OWNED", "PANEL_SCALE", "PERF_OVERLAY",
    "RAIN_FIX", "REFLEX", "RESOLUTION", "RR", "RR_PRESET", "SHARPENER", "SHARPENING", "STREAMLINE_DIR", "TEXTURE_DETAIL", "TRAFFIC_DENSITY",
    "UPSCALER", "UPSCALER_SCALE", "VIGNETTE", "VSYNC", "WEATHER_FIX", "XESS_PATH",
];

pub(crate) fn chosen(config: &Config) -> bool {
    config.launch.engine == NATIVE
}

/// The engine's program, in `root` (the folder of VI8's core).
pub(crate) fn program(root: &Path) -> PathBuf {
    root.join("darner.exe")
}

pub(crate) fn data_dir(root: &Path) -> PathBuf {
    root.join(DATA)
}

/// The start of VI8's core, `core`, as a start of the native engine. `play`: a player's own start and not a benchmark's, which
/// takes the settings and a copy of the saves along the first time.
pub(crate) fn start(core: &Command, config: &Config, root: &Path, play: bool) -> Result<Command> {
    let program = program(root);
    ensure!(
        program.is_file(),
        "The Native engine is not installed ({} is missing). Choose VI8 in Settings → System → Engine, or install the version of VI8 that brings it.",
        program.display()
    );
    let (data, cache) = (data_dir(root), root.join(CACHE));
    if play {
        bring_along(&config.paths.data_dir, &data, by_dlss(core))?;
    }
    let mut child = super::command(&program);
    child
        .current_dir(program.parent().context("the engine's folder")?)
        .arg("run")
        .arg(config.paths.game_dir.join(crate::config::GAME_EXE))
        .args(["--console", &config.launch.console])
        .env("DARNER_HOME", &data)
        .env("DARNER_DATA_DIR", &data)
        .env("DARNER_CACHE_DIR", &cache)
        // (VI8 brings it, and its newer versions.)
        .env("DARNER_UPDATE_CHECK", "0");
    for (name, value) in core.get_envs() {
        let shared = name.to_str().and_then(|name| name.strip_prefix("LARP_")).filter(|name| SHARED.contains(name));
        if let (Some(name), Some(value)) = (shared, value) {
            child.env(format!("DARNER_{name}"), value);
        }
    }
    unlocked(core, &mut child);
    if config.launch.disable_native_mods {
        child.env("DARNER_NO_MODS", "1");
    } else if root.join("keyboard").join("vi8-keyboard.dll").is_file() {
        // (Beside the folder `mods`, which it reads by itself: VI8's keyboard and mouse, with the player's keys.)
        child.env("DARNER_MODS_DIR", root.join("keyboard"));
    }
    // (It would ask Windows for administrator rights to write the driver's profile. VI8 has a page for that.)
    decline_profile(&data);
    Ok(child)
}

fn decline_profile(home: &Path) {
    let no = home.join("nv-heap-declined");
    if !no.exists() {
        let _ = std::fs::create_dir_all(home).and_then(|()| std::fs::write(no, "VI8 starts this engine.\r\n"));
    }
}

/// The unlocker for an RTX 20 or 30 as the start of VI8's core, `core`, has it, if it has one: this engine takes the same file
/// by another name, and has DLSS make frames in between through Streamline.
fn unlocked(core: &Command, child: &mut Command) {
    if let Some(dll) = value(core, "LARP_MFG_UNLOCKER") {
        child.env("DARNER_MFG_UNLOCKER_DLL", dll);
    }
}

fn value<'a>(command: &'a Command, name: &str) -> Option<&'a std::ffi::OsStr> {
    command.get_envs().find(|(n, _)| *n == name)?.1.filter(|value| !value.is_empty())
}

/// Whether DLSS makes frames in between here: on an RTX 40 or 50, and on an older one with the unlocker.
pub(crate) fn by_dlss(core: &Command) -> bool {
    value(core, "LARP_MFG_UNLOCKER").is_some() || matches!(crate::hardware::detect().arch.as_str(), "ada" | "blackwell")
}

/// The player's settings as this engine can keep them: told to generate by DLSS where that cannot (`by_dlss`), it makes none.
pub(crate) fn fitted(settings: &str, by_dlss: bool) -> Result<String> {
    let chosen = settings::parse(settings);
    let asked = !matches!(chosen.get("frame_generator").map(String::as_str), Some("fsr" | "xess"));
    if asked && !by_dlss {
        return settings::rewrite(settings, &settings::Values::from([("frame_generator".to_owned(), "fsr".to_owned())]));
    }
    Ok(settings.to_owned())
}

/// The player's settings and a copy of the saves, where the native engine has none of its own yet. VI8's stay as they are.
fn bring_along(from: &Path, to: &Path, by_dlss: bool) -> Result<()> {
    let (theirs, ours) = (settings::path(from), settings::path(to));
    if theirs.is_file() && !ours.exists() {
        settings::atomic_write(&ours, fitted(&settings::read_optional(&theirs)?, by_dlss)?.as_bytes()).context("Copying the settings to the Native engine")?;
    }
    std::fs::create_dir_all(to)?;
    if save_import::shown_slots(&from.join(save_import::TITLE).join("saves")).0 > 0 && save_import::check_importable(to).is_ok() {
        save_import::import_saves(from, to).context("Copying the saves to the Native engine")?;
    }
    Ok(())
}

/// The game's program, which the engine's start makes, starts and leaves behind, if `command` is such a start.
pub(super) fn hands_over(command: &Command) -> Option<PathBuf> {
    let program = Path::new(command.get_program());
    (program.file_name()? == "darner.exe").then_some(game_in(program.parent()?))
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

    use super::{DATA, NATIVE, bring_along, chosen, fitted, game_in, hands_over, program, renamed, start};
    use crate::{config::Config, settings};

    fn env(command: &Command) -> BTreeMap<String, Option<String>> {
        let text = |s: &std::ffi::OsStr| s.to_string_lossy().into_owned();
        command.get_envs().map(|(name, value)| (text(name), value.map(text))).collect()
    }

    fn installed(root: &Path) -> Config {
        fs::create_dir_all(program(root).parent().unwrap()).unwrap();
        fs::write(program(root), "").unwrap();
        let mut config = Config::default();
        config.launch.engine = NATIVE.into();
        config.launch.console = "series-s".into();
        config.paths.game_dir = root.join("title");
        config.paths.data_dir = root.join("data");
        config
    }

    #[test]
    fn it_is_started_with_what_both_engines_know_and_folders_of_its_own() {
        let root = tempfile::tempdir().unwrap();
        let config = installed(root.path());
        assert!(chosen(&config) && !chosen(&Config::default()));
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
        assert!(env["DARNER_DATA_DIR"].as_deref().unwrap().ends_with(DATA));
        // Nothing in the title's folder, and the question about the driver's profile answered.
        assert!(!root.path().join("title").exists());
        assert!(root.path().join("data-native/nv-heap-declined").is_file());
        assert!(!env.contains_key("DARNER_MODS_DIR"), "no keyboard of ours there");
        assert_eq!(hands_over(&child), Some(game_in(root.path())));
        assert_eq!(hands_over(&core), None);
    }

    #[test]
    fn without_it_the_player_is_told() {
        let root = tempfile::tempdir().unwrap();
        let config = Config::default();
        let why = start(&Command::new("vi8-runtime.exe"), &config, root.path(), true).unwrap_err().to_string();
        assert!(why.contains("not installed") && !root.path().join(DATA).exists());
    }

    #[test]
    fn the_settings_go_along_once_and_the_players_own_stay() {
        let root = tempfile::tempdir().unwrap();
        let (ours, its) = (root.path().join("data"), root.path().join("data-native"));
        settings::atomic_write(&settings::path(&ours), b"[picture]\nupscaler = dlss\n").unwrap();
        bring_along(&ours, &its, true).unwrap();
        assert_eq!(fs::read(settings::path(&its)).unwrap(), b"[picture]\nupscaler = dlss\n");
        settings::atomic_write(&settings::path(&its), b"[picture]\nupscaler = fsr\n").unwrap();
        bring_along(&ours, &its, true).unwrap();
        assert_eq!(fs::read(settings::path(&its)).unwrap(), b"[picture]\nupscaler = fsr\n");
        assert_eq!(fs::read(settings::path(&ours)).unwrap(), b"[picture]\nupscaler = dlss\n");
    }

    #[test]
    fn the_saves_are_copied_once_and_both_engines_keep_their_own() {
        use crate::save_import::{TITLE, save_layout, shown_slots};
        let root = tempfile::tempdir().unwrap();
        let (ours, its) = (root.path().join("data"), root.path().join("data-native"));
        let game = |data: &Path| data.join(TITLE).join("saves/0009000000000001/00000000-0000-0000-0000-00007952987a");
        let save = |data: &Path, name: &str, text: &str| {
            let dir = save_layout::container_dir(&game(data), name).join("v1");
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("manifest"), save_layout::manifest(name, "", &[text])).unwrap();
            fs::write(dir.join("blobs"), 1u32.to_le_bytes()).unwrap();
            fs::write(dir.join("0"), text).unwrap();
            dir.join("0")
        };
        let first = save(&ours, "SARC0001", "played with VI8");
        let shown = |data: &Path| shown_slots(&data.join(TITLE).join("saves")).0;
        assert_eq!((shown(&ours), shown(&its)), (1, 0), "the stand-in is a save as the game has them");
        bring_along(&ours, &its, false).unwrap();
        let copy = its.join(first.strip_prefix(&ours).unwrap());
        assert_eq!((shown(&ours), shown(&its)), (1, 1));
        assert_eq!(fs::read(&copy).unwrap(), b"played with VI8");
        // Played on with the native engine: the next start leaves both alone.
        fs::write(&copy, "played with Native").unwrap();
        bring_along(&ours, &its, false).unwrap();
        assert_eq!(fs::read(&copy).unwrap(), b"played with Native");
        assert_eq!(fs::read(&first).unwrap(), b"played with VI8");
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

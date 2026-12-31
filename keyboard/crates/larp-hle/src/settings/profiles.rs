//! Key profiles: complete bindings files stored in a `profiles` folder next to `native-bindings.ini`.
//!
//! The Profiles tab of the menu lists them and manages them like presets: apply one (it is copied over
//! `native-bindings.ini`, which the mod reloads on its own), save the current keys into one or under a new name,
//! rename one, or delete one. The panel remembers the name of the applied profile in the options file, so the tab
//! can show it again after a restart (see [`scan_profiles`] for how the active profile is found).
//!
//! Nothing is lost by accident: a profile that is overwritten or deleted is first moved into `profiles\old\`.

use std::path::{Path, PathBuf};

use super::i18n::tr;
use super::keychanges::VERSION_LINE;

/// File the current bindings are saved to before a profile replaces bindings that match no profile.
const BACKUP_FILE_NAME: &str = "native-bindings.before-profile.ini";

/// The profiles found on disk.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Profiles {
    /// Profile names (file names without `.ini`), sorted naturally.
    pub(super) names: Vec<String>,
    /// Index of the active profile in [`Profiles::names`], if any.
    pub(super) active_index: Option<usize>,
    /// The bindings were edited after the active profile was applied.
    pub(super) is_modified: bool,
}

/// Lists the profiles. `applied` is the name the options file remembers as last applied.
pub(super) fn list(applied: Option<&str>) -> Profiles {
    let Some(dir) = profiles_dir() else { return Profiles::default() };
    let bindings = crate::native::bindings_text().unwrap_or_default();
    scan_profiles(&dir, &bindings, applied)
}

/// Copies profile `name` over the bindings file.
///
/// If the current bindings match no profile they are saved to [`BACKUP_FILE_NAME`] first; the result tells whether that
/// happened.
pub(super) fn apply(name: &str) -> Result<bool, String> {
    let dir = profiles_dir().ok_or("no profiles folder")?;
    apply_profile_in(&dir, &crate::native::bindings_file(), name)
}

/// Subfolder of the profiles folder that keeps overwritten and deleted profiles.
const OLD_DIR: &str = "old";
/// Longest profile name the menu accepts, in characters.
pub(super) const MAX_NAME_CHARS: usize = 48;

/// Why a typed profile name cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NameError {
    Empty,
    TooLong,
    /// A character Windows does not allow in file names (`\ / : * ? " < > |`), or a reserved name such as `CON`.
    Invalid,
    /// Another profile already has this name.
    Taken,
}

/// Whether two names are the same file to Windows, which ignores case in every alphabet, not only in ASCII.
pub(super) fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Checks a typed profile name and returns it trimmed. `renaming` is the profile being renamed, which may keep its
/// own name (for example to change only upper and lower case).
pub(super) fn check_name(name: &str, renaming: Option<&str>) -> Result<String, NameError> {
    let dir = profiles_dir().ok_or(NameError::Invalid)?;
    check_name_in(&dir, name, renaming)
}

/// Saves the current bindings as a new profile called `name` (checked with [`check_name`] first).
pub(super) fn save_as(name: &str) -> Result<(), String> {
    let dir = profiles_dir().ok_or("no profiles folder")?;
    let bindings = std::fs::read(crate::native::bindings_file()).map_err(|e| e.to_string())?;
    save_as_in(&dir, &bindings, name)
}

/// Writes the current bindings into the existing profile `name`. Its previous contents are moved to `old\` first.
pub(super) fn overwrite(name: &str) -> Result<(), String> {
    let dir = profiles_dir().ok_or("no profiles folder")?;
    let bindings = std::fs::read(crate::native::bindings_file()).map_err(|e| e.to_string())?;
    overwrite_in(&dir, &bindings, name)
}

/// Renames profile `old_name` to `new_name` (checked with [`check_name`] first).
pub(super) fn rename(old_name: &str, new_name: &str) -> Result<(), String> {
    let dir = profiles_dir().ok_or("no profiles folder")?;
    rename_in(&dir, old_name, new_name)
}

/// Deletes profile `name` from the list by moving it to `old\`.
pub(super) fn delete(name: &str) -> Result<(), String> {
    let dir = profiles_dir().ok_or("no profiles folder")?;
    move_to_old(&dir, name)
}

/// Where the profiles folder is, for showing on the menu; `None` outside the game.
pub(crate) fn folder() -> Option<PathBuf> {
    Some(crate::standalone::dir()?.join("profiles"))
}

/// The profiles folder, created on first use so players can find it.
fn profiles_dir() -> Option<PathBuf> {
    let dir = crate::standalone::dir()?.join("profiles");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// The name and value of each line that sets something: comments, blank lines and `MigratedTo` are not keys.
fn key_lines(text: &str) -> Vec<(String, String)> {
    let mut lines: Vec<(String, String)> = text
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|l| l.split(['#', ';']).next()?.split_once('='))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.split_whitespace().collect::<String>().to_ascii_lowercase()))
        .filter(|(name, _)| !name.eq_ignore_ascii_case(VERSION_LINE))
        .collect();
    lines.sort();
    lines
}

/// Whether `text` is a key file: every one has the walk forward line. An empty file, the settings' `bindings.ini`
/// dropped into the folder, or one saved as UTF-16 would leave the player with no keys.
fn is_key_file(text: &str) -> bool {
    key_lines(text).iter().any(|(name, _)| name == "moveup")
}

/// `bytes` with the lines that updates added since they were written, as the next start would add them. What is
/// there stays byte for byte (a comment saved as ANSI too).
fn completed(bytes: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(bytes);
    let mut out = bytes.to_vec();
    if let Some(all) = crate::native::complete_bindings(&text)
        && let Some(added) = all.strip_prefix(text.as_ref())
    {
        out.extend_from_slice(added.as_bytes());
    }
    out
}

/// Writes `bytes` beside `path` and puts them in its place, so neither a crash nor the game reading meanwhile sees
/// half a file.
fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write as _;
    let new = path.with_extension(format!("ini.{}.new", std::process::id()));
    let result = std::fs::File::create(&new)
        .and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_all()))
        .and_then(|()| super::while_busy(|| std::fs::rename(&new, path)));
    if result.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    result.map_err(|e| e.to_string())
}

/// A file name in `old\` that is not taken: `name.ini`, or `name (2).ini` and so on. Makes the folder.
fn free_in_old(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let old_dir = dir.join(OLD_DIR);
    std::fs::create_dir_all(&old_dir).map_err(|e| e.to_string())?;
    let mut to = profile_path(&old_dir, name);
    for copy in 2.. {
        if !to.exists() {
            break;
        }
        to = old_dir.join(format!("{name} ({copy}).ini"));
    }
    Ok(to)
}

/// Lists the profiles in `dir` and works out which one is active.
///
/// The remembered `applied` profile wins if its file still exists; `changed` then tells whether `bindings` still
/// match it. Otherwise the active profile is the first one whose contents match `bindings`, if any.
fn scan_profiles(dir: &Path, bindings: &str, applied: Option<&str>) -> Profiles {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("ini")))
        .filter_map(|path| path.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
        .collect();
    names.sort_by_key(|name| natural_sort_key(name));

    let current = key_lines(&String::from_utf8_lossy(&completed(bindings.as_bytes())));
    let matches = |name: &str| {
        std::fs::read(profile_path(dir, name)).is_ok_and(|bytes| key_lines(&String::from_utf8_lossy(&completed(&bytes))) == current)
    };
    let remembered = applied.and_then(|applied| names.iter().position(|name| same_name(name.trim(), applied.trim())));
    match remembered {
        Some(at) => {
            let changed = !matches(&names[at]);
            Profiles { names, active_index: Some(at), is_modified: changed }
        }
        None => {
            let active = names.iter().position(|name| matches(name));
            Profiles { names, active_index: active, is_modified: false }
        }
    }
}

fn apply_profile_in(dir: &Path, bindings: &Path, name: &str) -> Result<bool, String> {
    let profile = std::fs::read(profile_path(dir, name)).map_err(|e| e.to_string())?;
    if !is_key_file(&String::from_utf8_lossy(&profile)) {
        return Err(tr!("error-profile-not-keys", name = name));
    }
    // Only a missing file has nothing to lose: one that cannot be read is not written over.
    let current = match std::fs::read(bindings) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e.to_string()),
    };
    let text = String::from_utf8_lossy(&current);
    let backed_up = !text.trim().is_empty() && scan_profiles(dir, &text, None).active_index.is_none();
    if backed_up {
        let backup = bindings.with_file_name(BACKUP_FILE_NAME);
        // The keys kept there before are the player's too.
        if std::fs::read(&backup).is_ok_and(|before| before != current) {
            let to = free_in_old(dir, BACKUP_FILE_NAME.trim_end_matches(".ini"))?;
            std::fs::copy(&backup, to).map_err(|e| e.to_string())?;
        }
        write_whole(&backup, &current)?;
    }
    write_whole(bindings, &super::keychanges::keep_answers(&completed(&profile), &text))?;
    tracing::info!(profile = name, backed_up, "native input: key profile applied");
    Ok(backed_up)
}

fn profile_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.ini"))
}

fn check_name_in(dir: &Path, name: &str, renaming: Option<&str>) -> Result<String, NameError> {
    const RESERVED: [&str; 30] = [
        "CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "COM¹", "COM²", "COM³", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "LPT¹",
        "LPT²", "LPT³",
    ];
    let name = name.trim();
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(NameError::TooLong);
    }
    let bad_char = |c: char| c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
    // Windows takes `CON.old` for the console too.
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    if name.chars().any(bad_char) || name.ends_with('.') || RESERVED.iter().any(|r| r.eq_ignore_ascii_case(stem)) {
        return Err(NameError::Invalid);
    }
    let own_name = renaming.is_some_and(|old| same_name(old, name));
    if !own_name && profile_path(dir, name).exists() {
        return Err(NameError::Taken);
    }
    Ok(name.to_owned())
}

fn save_as_in(dir: &Path, bindings: &[u8], name: &str) -> Result<(), String> {
    if !is_key_file(&String::from_utf8_lossy(bindings)) {
        return Err(tr!("error-no-keys"));
    }
    let path = profile_path(dir, name);
    if path.exists() {
        return Err(tr!("error-profile-exists", name = name));
    }
    write_whole(&path, bindings)?;
    tracing::info!(profile = name, "native input: key profile saved");
    Ok(())
}

fn overwrite_in(dir: &Path, bindings: &[u8], name: &str) -> Result<(), String> {
    if !is_key_file(&String::from_utf8_lossy(bindings)) {
        return Err(tr!("error-no-keys"));
    }
    let path = profile_path(dir, name);
    if !path.exists() {
        return Err(tr!("error-profile-gone", name = name));
    }
    // Copied, not moved: the profile is there all along, whatever fails.
    std::fs::copy(&path, free_in_old(dir, name)?).map_err(|e| e.to_string())?;
    write_whole(&path, bindings)?;
    tracing::info!(profile = name, "native input: key profile overwritten");
    Ok(())
}

fn rename_in(dir: &Path, old_name: &str, new_name: &str) -> Result<(), String> {
    let (from, to) = (profile_path(dir, old_name), profile_path(dir, new_name));
    if !from.exists() {
        return Err(tr!("error-profile-gone", name = old_name));
    }
    if to.exists() && !same_name(old_name, new_name) {
        return Err(tr!("error-profile-exists", name = new_name));
    }
    std::fs::rename(from, to).map_err(|e| e.to_string())?;
    tracing::info!(from = old_name, to = new_name, "native input: key profile renamed");
    Ok(())
}

/// Moves profile `name` into `old\`.
fn move_to_old(dir: &Path, name: &str) -> Result<(), String> {
    let from = profile_path(dir, name);
    if !from.exists() {
        return Err(tr!("error-profile-gone", name = name));
    }
    let to = free_in_old(dir, name)?;
    std::fs::rename(&from, &to).map_err(|e| e.to_string())?;
    tracing::info!(profile = name, kept_as = %to.display(), "native input: key profile moved to old");
    Ok(())
}

/// Sort key that ignores case and compares digit runs as numbers, so `V1.10` sorts after `V1.9`.
fn natural_sort_key(name: &str) -> Vec<(u64, String)> {
    let mut parts = Vec::new();
    let mut rest = name;
    while !rest.is_empty() {
        let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        let (number, after) = rest.split_at(digits);
        let text = after.find(|c: char| c.is_ascii_digit()).unwrap_or(after.len());
        parts.push((number.parse().unwrap_or(0), after[..text].to_lowercase()));
        rest = &after[text..];
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::{
        BACKUP_FILE_NAME, MAX_NAME_CHARS, NameError, apply_profile_in, check_name_in, key_lines, move_to_old,
        overwrite_in, rename_in, save_as_in, scan_profiles,
    };

    /// A key file whose action `A` is on `key`.
    fn keys(key: &str) -> String {
        format!("MoveUp = W\nA = {key}\n")
    }

    /// A fresh temporary folder with an empty `profiles` folder inside.
    fn temp_dir_with_profiles(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("jf-profiles-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("profiles")).unwrap();
        dir
    }

    #[test]
    fn only_the_keys_are_compared() {
        assert_eq!(key_lines("A = Space\r\nB = Ctrl\r\n\r\n"), key_lines("\u{feff}A = Space  \nB = Ctrl"));
        // What the key changes page adds at a start does not make a profile's keys "changed".
        assert_eq!(key_lines("A = Space\n"), key_lines("A = Space\n\n# The update whose...\nMigratedTo = 1.5.3\n"));
        assert_ne!(key_lines("A = Space\n"), key_lines("A = Shift\n"));
    }

    #[test]
    fn profiles_are_sorted_and_the_active_one_is_found() {
        let dir = temp_dir_with_profiles("list");
        let profiles = dir.join("profiles");
        std::fs::write(profiles.join("b racing.ini"), &keys("Space")).unwrap();
        std::fs::write(profiles.join("A classic.INI"), &keys("Shift")).unwrap();
        std::fs::write(profiles.join("notes.txt"), &keys("Space")).unwrap();
        std::fs::write(profiles.join("b racing V1.10.ini"), &keys("Tab")).unwrap();
        std::fs::write(profiles.join("b racing V1.9.ini"), &keys("Tab")).unwrap();

        let found = scan_profiles(&profiles, &keys("Space"), None);
        assert_eq!(found.names, ["A classic", "b racing", "b racing V1.9", "b racing V1.10"]);
        assert_eq!((found.active_index, found.is_modified), (Some(1), false));
        assert_eq!(scan_profiles(&profiles, &keys("Enter"), None).active_index, None, "edited bindings match no profile");

        // The remembered profile stays active across restarts, edited or not.
        let applied = scan_profiles(&profiles, &keys("Space"), Some("A CLASSIC"));
        assert_eq!((applied.active_index, applied.is_modified), (Some(0), true));
        let applied = scan_profiles(&profiles, &keys("Shift"), Some("A classic"));
        assert_eq!((applied.active_index, applied.is_modified), (Some(0), false));

        // A remembered profile whose file is gone falls back to matching contents.
        assert_eq!(scan_profiles(&profiles, &keys("Space"), Some("gone")).active_index, Some(1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn applying_a_profile_backs_up_unsaved_bindings() {
        let dir = temp_dir_with_profiles("apply");
        let (profiles, bindings) = (dir.join("profiles"), dir.join("native-bindings.ini"));
        std::fs::write(profiles.join("one.ini"), &keys("Space")).unwrap();
        std::fs::write(profiles.join("two.ini"), &keys("Shift")).unwrap();
        std::fs::write(&bindings, &keys("Enter")).unwrap();

        assert_eq!(apply_profile_in(&profiles, &bindings, "one"), Ok(true), "custom bindings are backed up");
        assert_eq!(std::fs::read_to_string(dir.join(BACKUP_FILE_NAME)).unwrap(), keys("Enter"));
        assert_eq!(std::fs::read_to_string(&bindings).unwrap(), keys("Space"));

        std::fs::remove_file(dir.join(BACKUP_FILE_NAME)).unwrap();
        assert_eq!(apply_profile_in(&profiles, &bindings, "two"), Ok(false), "a profile's bindings need no backup");
        assert!(!dir.join(BACKUP_FILE_NAME).exists());
        assert_eq!(std::fs::read_to_string(&bindings).unwrap(), keys("Shift"));

        assert!(apply_profile_in(&profiles, &bindings, "three").is_err(), "a missing profile is an error");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A profile saved before an update must not have its key changes asked about again.
    #[test]
    fn an_applied_profile_keeps_the_answers_given() {
        let dir = temp_dir_with_profiles("answers");
        let (profiles, bindings) = (dir.join("profiles"), dir.join("native-bindings.ini"));
        let version = || crate::settings::keychanges::file_version(&String::from_utf8_lossy(&std::fs::read(&bindings).unwrap()));
        let at = |key: &str, v: &str| format!("{}MigratedTo = {v}\n", keys(key));
        // Saved as ANSI, with an accent in a comment.
        let ansi = b"# \xe9t\xe9\nMoveUp = W\nA = Space\n";
        std::fs::write(profiles.join("none.ini"), ansi).unwrap();
        std::fs::write(profiles.join("older.ini"), at("Shift", "1.9.0")).unwrap();
        std::fs::write(profiles.join("newer.ini"), at("Tab", "1.11.0")).unwrap();

        for (name, now, then) in [("none", "1.10.0", "1.10.0"), ("older", "1.10.0", "1.10.0"), ("newer", "1.10.0", "1.11.0")] {
            std::fs::write(&bindings, at("Enter", now)).unwrap();
            apply_profile_in(&profiles, &bindings, name).unwrap();
            assert_eq!(version().as_deref(), Some(then), "{name}");
            let (applied, saved) = (std::fs::read(&bindings).unwrap(), std::fs::read(profiles.join(format!("{name}.ini"))).unwrap());
            assert_eq!(key_lines(&String::from_utf8_lossy(&applied)), key_lines(&String::from_utf8_lossy(&saved)), "{name}");
        }
        std::fs::write(&bindings, at("Enter", "1.10.0")).unwrap();
        apply_profile_in(&profiles, &bindings, "none").unwrap();
        assert!(std::fs::read(&bindings).unwrap().starts_with(ansi), "the rest is byte for byte the profile's");

        // Not answered yet: still asked.
        std::fs::write(&bindings, keys("Enter")).unwrap();
        apply_profile_in(&profiles, &bindings, "older").unwrap();
        assert_eq!(version().as_deref(), Some("1.9.0"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_are_checked_like_file_names() {
        let dir = temp_dir_with_profiles("names");
        let profiles = dir.join("profiles");
        std::fs::write(profiles.join("Taken.ini"), &keys("Space")).unwrap();
        assert_eq!(check_name_in(&profiles, "  Racing V2 ", None), Ok("Racing V2".to_owned()));
        assert_eq!(check_name_in(&profiles, "   ", None), Err(NameError::Empty));
        assert_eq!(check_name_in(&profiles, &"x".repeat(MAX_NAME_CHARS + 1), None), Err(NameError::TooLong));
        for bad in ["a/b", "a:b", "what?", "con", "dots."] {
            assert_eq!(check_name_in(&profiles, bad, None), Err(NameError::Invalid), "{bad}");
        }
        assert_eq!(check_name_in(&profiles, "taken", None), Err(NameError::Taken));
        assert_eq!(check_name_in(&profiles, "TAKEN", Some("Taken")), Ok("TAKEN".to_owned()), "a rename may change the case");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_as_overwrite_rename_and_delete_never_lose_a_profile() {
        let dir = temp_dir_with_profiles("manage");
        let profiles = dir.join("profiles");
        std::fs::write(profiles.join("My_Keys_V1.3.ini"), &keys("Space")).unwrap();
        std::fs::write(profiles.join("My_Keys_V1.4.ini"), &keys("Tab")).unwrap();
        let read = |name: &str| std::fs::read_to_string(profiles.join(name)).unwrap();

        // Save as new: an existing file is never written over.
        save_as_in(&profiles, keys("Enter").as_bytes(), "My_Keys_V1.5").unwrap();
        assert_eq!(read("My_Keys_V1.5.ini"), keys("Enter"));
        assert!(save_as_in(&profiles, keys("Q").as_bytes(), "My_Keys_V1.5").is_err());
        assert!(save_as_in(&profiles, b"  \n", "Empty").is_err(), "empty bindings are not saved");

        // Overwrite: the old contents go to old\, twice in a row as two files.
        overwrite_in(&profiles, keys("Shift").as_bytes(), "My_Keys_V1.3").unwrap();
        overwrite_in(&profiles, keys("Ctrl").as_bytes(), "My_Keys_V1.3").unwrap();
        assert_eq!(read("My_Keys_V1.3.ini"), keys("Ctrl"));
        assert_eq!(read("old/My_Keys_V1.3.ini"), keys("Space"));
        assert_eq!(read("old/My_Keys_V1.3 (2).ini"), keys("Shift"));

        // Rename, also to another case of the same name.
        rename_in(&profiles, "My_Keys_V1.4", "Racing").unwrap();
        assert_eq!(read("Racing.ini"), keys("Tab"));
        assert!(rename_in(&profiles, "Racing", "My_Keys_V1.5").is_err(), "not onto another profile");
        rename_in(&profiles, "Racing", "RACING").unwrap();
        assert!(std::fs::read_dir(&profiles).unwrap().flatten().any(|e| e.file_name() == "RACING.ini"));

        // Delete: gone from the list, kept in old\.
        move_to_old(&profiles, "RACING").unwrap();
        assert_eq!(scan_profiles(&profiles, "", None).names, ["My_Keys_V1.3", "My_Keys_V1.5"]);
        assert_eq!(read("old/RACING.ini"), keys("Tab"));
        assert!(move_to_old(&profiles, "RACING").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_with_no_keys_is_not_applied() {
        let dir = temp_dir_with_profiles("nokeys");
        let (profiles, bindings) = (dir.join("profiles"), dir.join("native-bindings.ini"));
        std::fs::write(&bindings, keys("Enter")).unwrap();
        std::fs::write(profiles.join("settings.ini"), "Sensitivity = 1\n").unwrap();
        std::fs::write(profiles.join("comments.ini"), "# MoveUp = W\n").unwrap();
        let utf16: Vec<u8> = keys("Space").encode_utf16().flat_map(u16::to_le_bytes).collect();
        std::fs::write(profiles.join("utf16.ini"), utf16).unwrap();
        for name in ["settings", "comments", "utf16"] {
            assert!(apply_profile_in(&profiles, &bindings, name).is_err(), "{name}");
        }
        assert_eq!(std::fs::read_to_string(&bindings).unwrap(), keys("Enter"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_second_backup_keeps_the_first() {
        let dir = temp_dir_with_profiles("backups");
        let (profiles, bindings) = (dir.join("profiles"), dir.join("native-bindings.ini"));
        std::fs::write(profiles.join("one.ini"), keys("Space")).unwrap();
        for own in ["Q", "E"] {
            std::fs::write(&bindings, keys(own)).unwrap();
            assert_eq!(apply_profile_in(&profiles, &bindings, "one"), Ok(true));
        }
        assert_eq!(std::fs::read_to_string(dir.join(BACKUP_FILE_NAME)).unwrap(), keys("E"));
        assert_eq!(std::fs::read_to_string(profiles.join("old/native-bindings.before-profile.ini")).unwrap(), keys("Q"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_ansi_comment_is_copied_as_it_is() {
        let dir = temp_dir_with_profiles("ansi");
        let (profiles, bindings) = (dir.join("profiles"), dir.join("native-bindings.ini"));
        let ansi = b"# mes touches pr\xe9f\xe9r\xe9es\r\nMoveUp = Z\r\n";
        std::fs::write(&bindings, ansi).unwrap();
        save_as_in(&profiles, ansi, "Été").unwrap();
        assert_eq!(std::fs::read(profiles.join("Été.ini")).unwrap(), ansi);
        std::fs::write(&bindings, keys("Q")).unwrap();
        apply_profile_in(&profiles, &bindings, "Été").unwrap();
        assert_eq!(std::fs::read(&bindings).unwrap(), ansi);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_windows_would_take_otherwise() {
        let dir = temp_dir_with_profiles("windows-names");
        let profiles = dir.join("profiles");
        for bad in ["nul.old", "COM1 .keys", "lpt²", "..\\up", "../up"] {
            assert_eq!(check_name_in(&profiles, bad, None), Err(NameError::Invalid), "{bad}");
        }
        std::fs::write(profiles.join("Гонка.ini"), keys("Tab")).unwrap();
        assert_eq!(check_name_in(&profiles, "гонка", None), Err(NameError::Taken));
        assert_eq!(check_name_in(&profiles, "ГОНКА", Some("Гонка")), Ok("ГОНКА".to_owned()), "only the case");
        rename_in(&profiles, "Гонка", "ГОНКА").unwrap();
        let found = scan_profiles(&profiles, "", Some("гонка"));
        assert_eq!((found.names.clone(), found.active_index), (vec!["ГОНКА".to_owned()], Some(0)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

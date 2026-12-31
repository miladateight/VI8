//! The log's file, without the names of Windows accounts: players post their logs in public.

use std::fs::File;
use std::io::{self, Write};

/// What stands in the log for an account's name.
const HIDDEN: &str = "<user>";

/// Takes the names out of all that is written to it. `tracing_subscriber` writes each line in one piece, so none is cut.
pub struct LogFile {
    file: File,
    names: Vec<String>,
}

impl LogFile {
    pub fn new(file: File) -> Self {
        Self { file, names: account_names(|name| std::env::var(name).ok()) }
    }
}

impl Write for LogFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.file.write_all(hide(&String::from_utf8_lossy(bytes), &self.names).as_bytes())?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// The account's name, and its folder's, which can be another one.
fn account_names(var: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let folder = var("USERPROFILE").and_then(|p| p.split(['\\', '/']).rfind(|part| !part.is_empty()).map(str::to_owned));
    let mut names: Vec<String> = var("USERNAME").into_iter().chain(folder).filter(|name| !name.trim().is_empty()).collect();
    names.dedup();
    names
}

/// `text` with [`HIDDEN`] for each folder in a `Users` or `home` folder (any account's: a path can come from another
/// PC, and Proton shows Linux's own) and for each folder named as one of `names`, wherever it is.
/// Takes `\`, `/` and the doubled `\\` of a quoted path.
fn hide(text: &str, names: &[String]) -> String {
    let separator = |c: char| c == '\\' || c == '/';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut in_users = false;
    while let Some(at) = rest.find(separator) {
        let before = &rest[..at];
        let after = rest[at..].trim_start_matches(separator);
        in_users = !in_users && ["users", "home"].iter().any(|folder| before.eq_ignore_ascii_case(folder));
        out.push_str(&rest[..rest.len() - after.len()]);
        rest = after;
        let known = names.iter().filter_map(|name| starts_with(rest, name)).max();
        let hidden = if in_users {
            // The whole folder, spaces and all; characters no name can have end the last one of a path.
            let folder = rest.find(|c: char| separator(c) || c.is_control() || "\"<>|:*?".contains(c)).unwrap_or(rest.len());
            Some(folder)
        } else {
            known
        };
        if let Some(len) = hidden.filter(|&len| len > 0) {
            out.push_str(HIDDEN);
            rest = &rest[len..];
        }
    }
    out.push_str(rest);
    out
}

/// The length of `name` at the start of `text`, whatever the case, when a longer word does not go on there.
fn starts_with(text: &str, name: &str) -> Option<usize> {
    let mut left = text.chars();
    for c in name.chars() {
        if !left.next()?.to_lowercase().eq(c.to_lowercase()) {
            return None;
        }
    }
    let rest = left.as_str();
    (!rest.starts_with(char::is_alphanumeric)).then(|| text.len() - rest.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hidden(text: &str) -> String {
        hide(text, &["John Smith".to_owned(), "josmi".to_owned()])
    }

    #[test]
    fn the_name_goes_from_paths() {
        for (text, want) in [
            (r"dll=C:\Users\John Smith\Games\mods\native_input.dll", r"dll=C:\Users\<user>\Games\mods\native_input.dll"),
            (r"dll=c:\users\JOHN SMITH\Games", r"dll=c:\users\<user>\Games"),
            (r#"path="C:\\Users\\josmi\\Games""#, r#"path="C:\\Users\\<user>\\Games""#),
            ("C:/Users/josmi/Games", "C:/Users/<user>/Games"),
            (r"C:\Users\JOHNSM~1\AppData\Local\Temp", r"C:\Users\<user>\AppData\Local\Temp"),
            (r"\\?\C:\Users\josmi\Games", r"\\?\C:\Users\<user>\Games"),
            (r"D:\Games\josmi\GTA and D:\josmi (old)\GTA", r"D:\Games\<user>\GTA and D:\<user> (old)\GTA"),
            (r"a=C:\Users\josmi\one b=C:\Users\josmi\two", r"a=C:\Users\<user>\one b=C:\Users\<user>\two"),
        ] {
            assert_eq!(hidden(text), want);
        }
    }

    #[test]
    fn another_accounts_name_goes_too() {
        assert_eq!(hidden(r"file=C:\Users\Eugène B\AppData\x"), r"file=C:\Users\<user>\AppData\x");
        assert_eq!(hidden(r"file=Z:\home\eugene\games"), r"file=Z:\home\<user>\games");
        assert_eq!(hide("folder=\"C:\\Users\\eugene\"\n", &[]), "folder=\"C:\\Users\\<user>\"\n");
    }

    #[test]
    fn the_rest_stays() {
        for text in [
            "",
            "native input: on (W/S gas/brake, Q/E yaw)\n",
            r"D:\Games\josmith\GTA",
            r"D:\Users guide\GTA",
            "josmi alone is no path",
            "C:\\Users\\",
        ] {
            assert_eq!(hidden(text), text);
        }
    }

    #[test]
    fn the_account_and_its_folder_are_known() {
        let var = |name: &str| match name {
            "USERNAME" => Some("John Smith".to_owned()),
            "USERPROFILE" => Some(r"C:\Users\josmi\".to_owned()),
            _ => None,
        };
        assert_eq!(account_names(var), ["John Smith", "josmi"]);
        assert!(account_names(|_| None).is_empty() && account_names(|_| Some(String::new())).is_empty());
    }

    /// Through the real writer, as `setup::log_to` has it: a line, an error's text and a panic's.
    #[test]
    fn every_kind_of_line_is_covered() {
        let path = std::env::temp_dir().join(format!("native-input-log-test-{}.log", std::process::id()));
        let log = LogFile { file: File::create(&path).unwrap(), names: vec!["josmi".to_owned()] };
        let subscriber = tracing_subscriber::fmt().with_writer(std::sync::Mutex::new(log)).with_ansi(false).finish();
        tracing::subscriber::with_default(subscriber, || {
            let file = std::path::Path::new(r"C:\Users\josmi\mods");
            tracing::info!(dll = %file.display(), quoted = ?file, "started in {}", file.display());
            tracing::warn!(error = %io::Error::other(r"no C:\Users\josmi\x.ini"), "not written");
            tracing::error!("panic: {}", r"panicked at C:\Users\josmi\src\lib.rs:1:2: D:\josmi\y");
        });
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(!text.contains("josmi"), "{text}");
        assert_eq!((text.lines().count(), text.matches(HIDDEN).count()), (3, 6), "{text}");
    }
}

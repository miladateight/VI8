use super::command;
use crate::process::Output;
use std::{path::Path, process::Command};
pub(crate) fn ps_single_quote(text: &str) -> String {
    // PowerShell reads U+2018, U+2019, U+201A and U+201B as a single quote too.
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('\'');
    for c in text.chars() {
        quoted.push(c);
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            quoted.push(c);
        }
    }
    quoted.push('\'');
    quoted
}

/// A declined UAC prompt exits 1223 (ERROR_CANCELLED), not `exit $null` (0).
#[cfg(windows)]
pub(crate) fn run_nvprofile_elevated(exe: &Path, root: &Path) -> bool {
    run_elevated(exe, "nvprofile", root)
}

/// `args`: words of ours, parted by blanks.
fn run_elevated(exe: &Path, args: &str, root: &Path) -> bool {
    let script = format!(
        "try {{ $p = Start-Process -FilePath {} -ArgumentList {} -WorkingDirectory {} -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ErrorAction Stop }} catch {{ exit 1223 }}; if (-not $p) {{ exit 1223 }}; exit $p.ExitCode",
        ps_single_quote(&exe.to_string_lossy()),
        ps_single_quote(args),
        ps_single_quote(&root.to_string_lossy()),
    );
    command("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .status()
        .is_ok_and(|s| s.success() || s.code() == Some(3))
}

pub(crate) fn nvprofile_probe(gpu: Option<&str>, exe: &Path, root: &Path) -> Option<Command> {
    if !gpu.is_some_and(|name| name.to_ascii_lowercase().contains("nvidia")) || !exe.is_file() {
        return None;
    }
    let mut probe = command(exe);
    probe.current_dir(root).arg("nvprofile");
    Some(probe)
}

/// Silently ensures the NVIDIA driver shader-heap profile is registered for
/// `vi8-runtime.exe` before launching Play; prompts UAC once only when exit code 2
/// indicates the profile needs administrator privileges to be created/updated.
pub(crate) fn ensure_nvprofile(exe: &Path, root: &Path, output: &mut Output) {
    let Some(mut probe) = nvprofile_probe(crate::hardware::detect().gpu.as_deref(), exe, root)
    else {
        return;
    };
    let Ok(status) = probe.status() else {
        return;
    };
    if status.code() == Some(2) {
        output.message("Applying NVIDIA driver shader profile (UAC prompt)…");
        output.note("NVIDIA driver shader heap profile needs one-time administrator approval.");
        if run_nvprofile_elevated(exe, root) {
            output.note("NVIDIA driver shader heap profile applied.");
        } else {
            output.note("Skipped NVIDIA driver shader heap profile (elevation canceled or failed); continuing launch.");
        }
    }
}

/// The same for the native engine, whose program has another name in the driver: it has crashed with the driver's usual 512 MiB for shaders. Windows
/// asks the player once; who says no is not asked again (`home` keeps that), and the game starts either way.
pub(crate) fn ensure_native_shader_room(exe: &Path, home: &Path, root: &Path, output: &mut Output) {
    const WANTED: &str = "nv-profile --mb 1024";
    let asked = home.join("nv-heap-asked");
    let says = || command(exe).current_dir(root).env("DARNER_HOME", home).arg("nv-profile").output().ok().filter(|o| o.status.success());
    let Some(said) = says() else { return };
    if has_shader_room(&String::from_utf8_lossy(&said.stdout)) || asked.exists() {
        return;
    }
    output.message("Giving the game more room for shaders in the NVIDIA driver (UAC prompt)…");
    output.note("The NVIDIA driver keeps 512 MiB for a program's shaders, which is little for this game. One administrator approval makes it 1024 MiB and keeps the card at full clock while this game runs; no other program is touched.");
    let _ = std::fs::create_dir_all(home).and_then(|()| std::fs::write(&asked, "VI8 asked Windows for it once.\r\n"));
    let done = run_elevated(exe, WANTED, root) && says().is_some_and(|o| has_shader_room(&String::from_utf8_lossy(&o.stdout)));
    output.note(if done { "Done: 1024 MiB." } else { "Skipped (declined or failed); the game starts as before. System → Health explains the driver's profile." });
}

/// What the engine says of the driver's profiles for it, a line each: whether every one has 1024 MiB or more.
fn has_shader_room(said: &str) -> bool {
    let of = |line: &str| -> Option<u32> { line.split_once("shader heap ")?.1.split_whitespace().next()?.parse().ok() };
    let mut lines = said.lines().filter(|line| line.contains("shader heap")).peekable();
    lines.peek().is_some() && lines.all(|line| of(line).is_some_and(|mib| mib >= 1024))
}

#[test]
fn the_engines_words_for_the_room_are_understood() {
    let none = "darner.exe: in no profile, shader heap not set (the driver's 512 MiB); lookup \"C:\\x\\darner.exe\"\n";
    let enough = "darner.exe: profile \"Darner (shader heap)\", matched application \"darner.exe\" (lookup \"darner.exe\"), shader heap 1024 MiB, power management normal\n";
    assert!(!has_shader_room(none) && !has_shader_room("") && has_shader_room(enough));
    assert!(!has_shader_room(&format!("{enough}{none}")) && !has_shader_room(&enough.replace("1024", "768")) && has_shader_room(&enough.replace("1024", "2048")));
}

//! A game whose start has ended: the native engine's `darner.exe` makes the game's program, starts it and goes.
use std::path::Path;

use ::windows::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, WPARAM},
    System::{
        Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS},
        Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
        },
    },
    UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE},
};
use ::windows::core::{BOOL, PWSTR};

/// Whether `program` runs: Windows lets nobody write its file then.
pub(super) fn runs(program: &Path) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    std::fs::OpenOptions::new().write(true).open(program).is_err_and(|e| e.raw_os_error() == Some(SHARING_VIOLATION))
}

fn is(pid: u32, program: &Path) -> bool {
    let mut name = [0u16; 1024];
    let mut len = name.len() as u32;
    // SAFETY: a handle of ours, closed right after, and a buffer of that many characters.
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(process);
        named && String::from_utf16_lossy(&name[..len as usize]).eq_ignore_ascii_case(&program.to_string_lossy())
    }
}

pub(super) fn process_of(program: &Path) -> Option<u32> {
    // SAFETY: the snapshot is ours and closed at the end; the entry has its own size.
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(list, &mut entry);
        let mut found = None;
        while more.is_ok() && found.is_none() {
            found = Some(entry.th32ProcessID).filter(|&pid| is(pid, program));
            more = Process32NextW(list, &mut entry);
        }
        let _ = CloseHandle(list);
        found
    }
}

pub(super) fn kill(pid: u32) {
    // SAFETY: a handle of ours to that process, closed right after.
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(process, 1);
            let _ = CloseHandle(process);
        }
    }
}

/// Posts a close to every window `pid` shows. `false`: there is none.
pub(super) fn ask_to_close(pid: u32) -> bool {
    extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        // SAFETY: EnumWindows hands back the live pair below while it runs. The message carries no pointers.
        unsafe {
            let (pid, asked) = &mut *(param.0 as *mut (u32, bool));
            let mut owner = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut owner));
            if owner == *pid && IsWindowVisible(hwnd).as_bool() {
                *asked |= PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok();
            }
            true.into()
        }
    }
    let mut target = (pid, false);
    // SAFETY: the callback borrows the pair only during this enumeration.
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM(&raw mut target as isize));
    }
    target.1
}

#[cfg(test)]
mod tests {
    use super::{kill, process_of, runs};

    #[test]
    fn a_program_is_seen_to_run_and_to_end() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("game.exe");
        std::fs::copy(std::path::Path::new(&std::env::var("SystemRoot").unwrap()).join("System32/ping.exe"), &program).unwrap();
        assert!(!runs(&program) && process_of(&program).is_none());
        let mut game = crate::platform::command(&program).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        assert!(runs(&program));
        assert_eq!(process_of(&program), Some(game.id()));
        kill(game.id());
        game.wait().unwrap();
        assert!(process_of(&program).is_none());
    }
}

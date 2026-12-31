//! TrueKeys running beside the mod: both give the game's actions their keys, each undoes the other's, and some keys
//! (left and right mouse among them) do nothing. The player is told, once a run.
//!
//! Only a TrueKeys that runs counts. Its file in the game's folder says nothing: Coroq and Tequila can leave it there
//! switched off. Darner's native version has it built in, and does not start it with its own keyboard off (which
//! [`crate::setup`] sees to). Running, it has all of [`CALLS`] lead to its own code, or none.

use std::sync::atomic::{AtomicBool, Ordering};

use larp_hle::settings::i18n;
use windows_sys::Win32::System::LibraryLoader::GetProcAddress;
use windows_sys::Win32::System::ProcessStatus::K32EnumProcessModules;
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST, MessageBoxW};

/// The title's lookup of a source's record, and its calls that TrueKeys takes (its `srclookup.rs`).
const LOOKUP: usize = 0x509_1ff0;
const CALLS: [usize; 12] = [
    0x1d_688a, 0x1d_694b, 0xee_b022, 0xee_b14c, 0xee_b209, 0x10e_6c5a, 0x1b7_ed1f, 0x41c_bbfa, 0x41c_bd28, 0x41c_c9d5, 0x41c_ca84, 0x54c_f830,
];

static TOLD: AtomicBool = AtomicBool::new(false);

/// Tells the player if TrueKeys runs in the title at `base`. From the input update, now and then: TrueKeys starts with the
/// title's first screens, before or after our first look.
pub fn look(base: usize) {
    if TOLD.load(Ordering::Relaxed) {
        return;
    }
    // SAFETY: the mapped title's code, of the build the addresses are for.
    let code = |at: usize| unsafe { ((base + at) as *const [u8; 5]).read_volatile() };
    if !runs(code) || TOLD.swap(true, Ordering::Relaxed) {
        return;
    }
    // On a thread of its own: the title goes on behind the message.
    let told = std::thread::Builder::new().name("native input: truekeys".into()).spawn(|| {
        let own_file = own_file();
        tracing::warn!(own_file, "TrueKeys is running too: both mods change the same keys, and some will not work");
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        // Its own file: the player installed it, or the launcher runs the one it finds. Else the launcher has it built in.
        let text = wide(&i18n::text(if own_file { "box-truekeys-installed" } else { "box-truekeys-built-in" }));
        let title = wide(&i18n::text("box-truekeys-title"));
        // SAFETY: two NUL-terminated strings and no owner window.
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST) };
    });
    if let Err(e) = told {
        tracing::warn!("TrueKeys is running too, and no thread to say so with: {e}");
    }
}

/// Whether every one of [`CALLS`] leads elsewhere than the title's own [`LOOKUP`]; `code`: the five bytes at a place.
fn runs(code: impl Fn(usize) -> [u8; 5]) -> bool {
    CALLS.iter().all(|&at| {
        let [call, to @ ..] = code(at);
        call == 0xe8 && (at + 5).wrapping_add_signed(i32::from_le_bytes(to) as isize) != LOOKUP
    })
}

/// Whether one of the modules loaded is TrueKeys' own DLL, under whatever name (its entry point is an export).
fn own_file() -> bool {
    let mut modules = vec![std::ptr::null_mut(); 1024];
    let mut needed = 0;
    // SAFETY: room for that many handles; our own process.
    let got = unsafe { K32EnumProcessModules(GetCurrentProcess(), modules.as_mut_ptr(), size_of_val(modules.as_slice()) as u32, &mut needed) };
    if got == 0 {
        return false;
    }
    modules.truncate(needed as usize / size_of::<usize>());
    // SAFETY: loaded modules and a NUL-terminated name.
    modules.into_iter().any(|m| unsafe { GetProcAddress(m, c"truekeys_dll_main".as_ptr().cast()) }.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(at: usize, to: usize) -> [u8; 5] {
        let [a, b, c, d] = (to.wrapping_sub(at + 5) as i32).to_le_bytes();
        [0xe8, a, b, c, d]
    }

    #[test]
    fn only_a_truekeys_that_runs_counts() {
        assert_eq!(call(0x1d_688a, LOOKUP), [0xe8, 0x61, 0xb7, 0xeb, 0x04], "the title's own bytes");
        assert!(!runs(|at| call(at, LOOKUP)), "there but switched off");
        assert!(runs(|at| call(at, 0x7000_0000)), "running, its code after the title");
        assert!(runs(|at| call(at, 0usize.wrapping_sub(0x1000))), "or before it");
        assert!(!runs(|at| call(at, if at == CALLS[3] { 0x7000_0000 } else { LOOKUP })), "another mod at one of them");
        assert!(!runs(|_| [0; 5]), "not calls at all");
    }

    #[test]
    fn no_truekeys_among_these_modules() {
        assert!(!own_file());
    }
}

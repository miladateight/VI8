//! Whether Darner's native version has a menu of its own open (F1, F10, a controller's combination, the achievements' page).
//!
//! It does not say so to mods, but it can be asked: every message of the game's window comes to Darner's procedure, which stands
//! in the title's import of `DefWindowProcA`. A typed character is its menu's while that is open; else it goes on to the
//! system's `DefWindowProcA`, through Darner's own import of it. So a character that no key has is sent to Darner's procedure, and
//! one that comes out at that import says that nothing is open. It goes no further.
//!
//! Read in Darner's source: native/crates/darner-pc/src/system/window.rs and panels/mod.rs, release v2026.12.26.01.
//! Tequila's does the same: native/crates/tequila-pc/src, the same files, v0.8.1 and v1.0.0.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, WM_CHAR};

type Procedure = unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize;

/// The title's import slot of `DefWindowProcA` (build 1.0.2.1).
const TITLES_SLOT: usize = 0x679_3c50;
/// What our character has where a key's has its repeat count and scan code.
const OURS: isize = 0x6a66_6d6d;

/// The system's function, as Darner's import had it.
static NEXT: AtomicUsize = AtomicUsize::new(0);
/// One of ours has come out: the way is as described, and one that does not is the menu's.
static PASSES: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// Ours came out, on the thread that sent it.
    static CAME_OUT: Cell<bool> = const { Cell::new(false) };
}

/// In the place of Darner's import.
unsafe extern "system" fn next(window: *mut c_void, message: u32, wparam: usize, lparam: isize) -> isize {
    if message == WM_CHAR && lparam == OURS {
        CAME_OUT.set(true);
        return 0;
    }
    // SAFETY: the system's own function, with its arguments.
    unsafe { std::mem::transmute::<usize, Procedure>(NEXT.load(Relaxed))(window, message, wparam, lparam) }
}

/// Whether `procedure`, in the title's import, is the launcher's (`theirs`). Tequila's title is loaded by Windows, which binds the
/// system's own function there; the launcher's comes seconds later, with a window of the launcher's in front already. So another
/// one is no answer for good: it is looked at again once the import has changed (`seen`: the last one that was not theirs).
fn stands(procedure: usize, seen: &AtomicUsize, theirs: impl Fn(usize) -> bool) -> bool {
    if seen.load(Relaxed) == procedure {
        return false;
    }
    let stands = theirs(procedure);
    if !stands {
        seen.store(procedure, Relaxed);
        tracing::info!("{}'s native version: its window procedure is not in the title yet; its menu's keys are followed until it is", super::enginepad::host_name());
    }
    stands
}

/// Darner's procedure, once our function stands behind it.
fn darners(base: usize) -> Option<Procedure> {
    static DARNERS: OnceLock<Option<usize>> = OnceLock::new();
    static SEEN: AtomicUsize = AtomicUsize::new(0);
    if let Some(found) = DARNERS.get() {
        // SAFETY: as at the end.
        return found.map(|at| unsafe { std::mem::transmute::<usize, Procedure>(at) });
    }
    // SAFETY: a word of the mapped title's.
    let procedure = unsafe { ((base + TITLES_SLOT) as *const usize).read_volatile() };
    // Not bound yet: a number or an offset in the title.
    if procedure >> 63 != 0 || u32::try_from(procedure).is_ok() {
        return None;
    }
    let library = super::enginepad::host_library();
    if !stands(procedure, &SEEN, |at| super::launcher::module_of(at) == library as usize) {
        return None;
    }
    let found = *DARNERS.get_or_init(|| {
        // SAFETY: Darner's library stays loaded; its import is a word nobody writes any more.
        let found = unsafe {
            import_slot(library, "user32.dll", "DefWindowProcA")
                .filter(|&slot| {
                    NEXT.store((slot as *const usize).read_volatile(), Relaxed);
                    put(slot, next as *const () as usize)
                })
        };
        match found {
            Some(_) => tracing::info!("{}'s native version: its menu can be asked whether it is open", super::enginepad::host_name()),
            None => tracing::warn!("{}'s native version: its menu cannot be asked whether it is open; its keys are followed", super::enginepad::host_name()),
        }
        found.map(|_| procedure)
    });
    // SAFETY: a window procedure, as the title's import is.
    found.map(|at| unsafe { std::mem::transmute::<usize, Procedure>(at) })
}

/// # Safety
/// `slot` is a word of a loaded library's.
pub(super) unsafe fn put(slot: usize, function: usize) -> bool {
    let mut was = 0;
    // SAFETY: the caller's word; its page is as it was afterwards.
    unsafe {
        if VirtualProtect(slot as *const c_void, 8, PAGE_READWRITE, &mut was) == 0 {
            return false;
        }
        (slot as *mut usize).write_volatile(function);
        VirtualProtect(slot as *const c_void, 8, was, &mut was);
    }
    true
}

/// Whether a menu of Darner's is open; `None`: it cannot be asked. With one of our windows in front.
pub(super) fn is_open(base: usize) -> Option<bool> {
    let procedure = darners(base)?;
    CAME_OUT.set(false);
    // SAFETY: Darner's procedure, with a character no key has; what it does with it needs no thread of its own.
    unsafe { procedure(GetForegroundWindow(), WM_CHAR, 0, OURS) };
    answer(CAME_OUT.get(), &PASSES)
}

/// (Until one has come out it is not known that they do.)
fn answer(came_out: bool, passes: &AtomicBool) -> Option<bool> {
    if came_out {
        passes.store(true, Relaxed);
    }
    passes.load(Relaxed).then_some(!came_out)
}

/// Where the loaded `image` keeps the address of `dll`'s `name`.
///
/// # Safety
/// `image` is null or a loaded 64-bit image.
pub(super) unsafe fn import_slot(image: *mut c_void, dll: &str, name: &str) -> Option<usize> {
    let base = image as usize;
    if base == 0 {
        return None;
    }
    // SAFETY: the loader has checked the headers and tables it filled in itself.
    unsafe {
        let long = |at: usize| ((base + at) as *const u32).read_unaligned() as usize;
        let text = |at: usize| std::ffi::CStr::from_ptr((base + at) as *const _).to_str().unwrap_or("");
        let optional = long(0x3c) + 24;
        // PE32+: the import directory is the second, at 120.
        if ((base + optional) as *const u16).read_unaligned() != 0x20b {
            return None;
        }
        let mut entry = long(optional + 120);
        // Each entry: the names' table, two words, the library's name, the addresses' table.
        while entry != 0 && long(entry + 12) != 0 {
            let (names, addresses) = (long(entry), long(entry + 16));
            if names != 0 && text(long(entry + 12)).eq_ignore_ascii_case(dll) {
                for n in 0.. {
                    let import = ((base + names + n * 8) as *const u64).read_unaligned();
                    if import == 0 {
                        break;
                    }
                    // By name, not by number; the name is after a 2-byte hint.
                    if import >> 63 == 0 && text(import as usize + 2) == name {
                        return Some(base + addresses + n * 8);
                    }
                }
            }
            entry += 20;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_is_open_only_where_ours_has_come_out_before() {
        let passes = AtomicBool::new(false);
        assert_eq!(answer(false, &passes), None);
        assert_eq!(answer(true, &passes), Some(false));
        assert_eq!(answer(false, &passes), Some(true));
        assert_eq!(answer(true, &passes), Some(false));
    }

    /// Tequila 1.0.0: the first look, before its procedure was there, was taken for good.
    #[test]
    fn the_systems_procedure_first_is_not_the_last_word() {
        const SYSTEMS: usize = 0x7ff8_0000_1000;
        const TEQUILAS: usize = 0x7ff7_0000_2000;
        let (seen, looks) = (AtomicUsize::new(0), Cell::new(0));
        let theirs = |at| {
            looks.set(looks.get() + 1);
            at == TEQUILAS
        };
        assert!(!stands(SYSTEMS, &seen, theirs) && !stands(SYSTEMS, &seen, theirs));
        assert_eq!(looks.get(), 1, "looked up once for each function");
        assert!(stands(TEQUILAS, &seen, theirs));
    }

    #[test]
    fn ours_goes_no_further_and_is_noticed() {
        CAME_OUT.set(false);
        // SAFETY: our own function; the system's is not reached.
        assert_eq!(unsafe { next(std::ptr::null_mut(), WM_CHAR, 0, OURS) }, 0);
        assert!(CAME_OUT.get());
    }

    /// The player's own copy of Darner, if there is one: `DARNER_NATIVE=<path of darner_native.dll>`.
    #[test]
    fn darners_library_has_the_import() {
        use windows_sys::Win32::System::LibraryLoader::{DONT_RESOLVE_DLL_REFERENCES, LoadLibraryExW};
        let Ok(path) = std::env::var("DARNER_NATIVE") else { return };
        let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
        // SAFETY: mapped only, none of its code runs.
        unsafe {
            let library = LoadLibraryExW(path.as_ptr(), std::ptr::null_mut(), DONT_RESOLVE_DLL_REFERENCES);
            assert!(!library.is_null());
            assert!(import_slot(library, "user32.dll", "DefWindowProcA").is_some());
        }
    }
}

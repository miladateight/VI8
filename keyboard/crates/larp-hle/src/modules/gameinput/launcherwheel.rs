//! The mouse wheel in the settings menu (F10) of the native versions.
//!
//! Tequila's menu takes clicks and keys but no wheel: a notch is given to it as a press of the up or down arrow.
//!
//! VIctory Bogdy's takes the wheel, which moves its picked row, but the row under the pointer is picked again as soon as the
//! pointer moves by one pixel, as it does with a hand on the wheel. So after a notch the pointer stays for it where it was
//! ([`cursor`], in its import of `GetCursorPos`) until it has really been moved. A click has its own place and is not touched.
//!
//! Read in their sources: tequila-pc/src/panels/mod.rs (`pointer`, `message`), v0.8.1; bogdy-pc/src/panels/f1/bogdy_menu.rs
//! (`mouse`), v1.1.0-nvidia.

use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};

use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_UP};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_KEYDOWN, WM_KEYUP};

use super::enginepad;

type GetCursor = unsafe extern "system" fn(*mut POINT) -> i32;

/// The system's function, as Bogdy's import had it.
static NEXT: AtomicUsize = AtomicUsize::new(0);
static STILL: Mutex<Still> = Mutex::new(Still { given: (0, 0), held: false });
/// The wheel's rest short of a notch.
static REST: AtomicI32 = AtomicI32::new(0);

/// Where the pointer is for Bogdy.
struct Still {
    given: (i32, i32),
    /// The wheel was turned since it was moved.
    held: bool,
}

/// So many pixels are the hand on the wheel, not a move; well below the height of a row.
const SLACK: i32 = 20;

impl Still {
    /// The place to give, with the pointer at `real`.
    fn at(&mut self, real: (i32, i32)) -> (i32, i32) {
        self.held &= (real.0 - self.given.0).abs() <= SLACK && (real.1 - self.given.1).abs() <= SLACK;
        if !self.held {
            self.given = real;
        }
        self.given
    }
}

/// Stands in Bogdy's import from now on.
///
/// # Safety
/// `library` is the native version's, which stays loaded.
pub(super) unsafe fn install(library: *mut c_void) {
    // SAFETY: the caller's library; the word is its import's, bound since it was loaded.
    let taken = unsafe {
        super::darnermenu::import_slot(library, "user32.dll", "GetCursorPos").is_some_and(|slot| {
            NEXT.store((slot as *const usize).read_volatile(), Relaxed);
            super::darnermenu::put(slot, cursor as *const () as usize)
        })
    };
    if !taken {
        tracing::warn!("{}'s native version: the wheel's row in its menu does not stay when the pointer moves", enginepad::host_name());
    }
}

/// In the place of Bogdy's import.
unsafe extern "system" fn cursor(out: *mut POINT) -> i32 {
    // SAFETY: the system's own function with its argument, and the caller's room.
    unsafe {
        let ok = std::mem::transmute::<usize, GetCursor>(NEXT.load(Relaxed))(out);
        if ok != 0 && !out.is_null() {
            let (x, y) = STILL.lock().unwrap_or_else(PoisonError::into_inner).at(((*out).x, (*out).y));
            out.write(POINT { x, y });
        }
        ok
    }
}

/// The wheel was turned over `window` while the launcher's menu is open; the message goes on to the launcher.
pub(super) fn turned(window: *mut c_void, delta: i32) {
    if !enginepad::on() {
        return;
    }
    match enginepad::host_name() {
        enginepad::BOGDY => STILL.lock().unwrap_or_else(PoisonError::into_inner).held = true,
        enginepad::TEQUILA => {
            let (notches, rest) = crate::mod_page::notches(REST.load(Relaxed), delta);
            REST.store(rest, Relaxed);
            let (key, scan) = if notches > 0 { (VK_UP, 0x48) } else { (VK_DOWN, 0x50) };
            let press: isize = 1 | scan << 16 | 1 << 24;
            for _ in 0..notches.unsigned_abs().min(8) {
                // SAFETY: messages to the title's own window, which its menu makes keys of one after the other.
                unsafe {
                    PostMessageW(window, WM_KEYDOWN, usize::from(key), press);
                    PostMessageW(window, WM_KEYUP, usize::from(key), press | 0xc000_0000);
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_a_notch_the_pointer_stays_until_it_is_moved() {
        let mut still = Still { given: (0, 0), held: false };
        assert_eq!(still.at((100, 100)), (100, 100));
        assert_eq!(still.at((101, 100)), (101, 100), "no wheel: as it is");
        still.held = true;
        assert_eq!(still.at((104, 97)), (101, 100));
        assert_eq!(still.at((101, 100 + SLACK)), (101, 100));
        assert_eq!(still.at((101, 101 + SLACK)), (101, 101 + SLACK));
        assert_eq!(still.at((101, 100)), (101, 100), "moved: the wheel's row is no longer kept");
        // Moved far in the moment of the notch.
        still.held = true;
        assert_eq!(still.at((400, 400)), (400, 400));
    }

    /// The player's own copy, if there is one: `BOGDY_NATIVE=<path of bogdy_native.dll>`.
    #[test]
    fn bogdys_library_has_the_import() {
        use windows_sys::Win32::System::LibraryLoader::{DONT_RESOLVE_DLL_REFERENCES, LoadLibraryExW};
        let Ok(path) = std::env::var("BOGDY_NATIVE") else { return };
        let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
        // SAFETY: mapped only, none of its code runs.
        unsafe {
            let library = LoadLibraryExW(path.as_ptr(), std::ptr::null_mut(), DONT_RESOLVE_DLL_REFERENCES);
            assert!(!library.is_null());
            assert!(super::super::darnermenu::import_slot(library, "user32.dll", "GetCursorPos").is_some());
        }
    }
}

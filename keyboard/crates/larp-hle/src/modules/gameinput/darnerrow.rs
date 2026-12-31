//! Darner's own rows in the title's pause menu, **Darner menu** and **Achievements**.
//!
//! Both are copies of the title's Settings row. Darner opens its page when it sees A pressed on one of its pads while such a
//! row has the focus, and keeps that A from the title. Our clicks and keys reach the title past Darner's pads, so the title
//! opened its Settings. While one of the rows has the focus a press of ours is therefore not the title's: Darner is shown it
//! as A on an Xbox pad ([`state`], in Darner's import of `XInputGetState`), and does the rest itself.
//!
//! With SDL3.dll beside it Darner does not read the Xbox pads that way; then nothing is taken.
//!
//! VIctory Bogdy, made from Darner, has a third row, **Quit game**, and always comes with SDL3.dll. But while the keyboard is
//! a mod's it takes Enter and Space for its rows, which it asks the system for. So it is shown our press as those two keys
//! ([`key`], in its import of `GetAsyncKeyState`). Read in its source: native/crates/bogdy-input/src/frame.rs
//! (`confirms_for_a_mod`) and keys.rs, bogdy-pc/src/achievements/pause.rs, v1.1.0-nvidia.
//!
//! Its row to quit only opens its menu, with the row to quit there picked. A press of ours on it ends the game instead: the
//! window is asked to close, which Bogdy answers as that row does, with the saves written first (system/window.rs `wish`,
//! ending.rs). A controller of its own still gets the menu.
//!
//! Read in Darner's source: native/crates/darner-pc/src/achievements/pause.rs and darner-input/src/frame.rs and xinput.rs,
//! release v2026.12.26.01.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_RETURN, VK_SPACE};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::XboxController::{XINPUT_GAMEPAD_A, XINPUT_STATE};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, WM_CLOSE};

type GetState = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;
type KeyState = unsafe extern "system" fn(i32) -> i16;

/// The text keys of the rows: the achievements, the menu, and Bogdy's to quit.
pub(crate) const LABELS: [u32; 3] = [0x4d52_4c41, 0x4452_4e52, QUIT];
const QUIT: u32 = 0x4452_5155;

/// The system's function, as Darner's import had it; 0: nothing is taken.
static NEXT: AtomicUsize = AtomicUsize::new(0);
/// Our press is shown as keys, not on a pad.
static AS_KEYS: AtomicBool = AtomicBool::new(false);
/// The empty place our pad is in, `NOWHERE` for none.
static PLACE: AtomicU32 = AtomicU32::new(NOWHERE);
const NOWHERE: u32 = u32::MAX;
static PACKET: AtomicU32 = AtomicU32::new(0);

static PRESS: Mutex<Press> = Mutex::new(Press { last: None, passed_on: false, reads: 0 });

/// The press that is Darner's.
struct Press {
    /// When it was last held.
    last: Option<Instant>,
    /// Darner gave the title our A: it does not take this press, so it is the title's until it is let go.
    passed_on: bool,
    /// How often Darner has read it.
    reads: u32,
}

/// Not held for this long, the next is another press.
const LET_GO: Duration = Duration::from_millis(120);
/// A short one lasts until Darner has read it: once to find the pad, and then in a frame.
const READS: u32 = 3;
const LONGEST: Duration = Duration::from_millis(400);

impl Press {
    /// It is held at `now`; `theirs`: Darner's pads give the title A. Whether it is kept from the title.
    fn held(&mut self, theirs: bool, now: Instant) -> bool {
        if self.last.is_none_or(|last| now.duration_since(last) > LET_GO) {
            (self.passed_on, self.reads) = (false, 0);
        }
        self.last = Some(now);
        self.passed_on |= theirs;
        !self.passed_on
    }

    /// Whether Darner reads A at `now`.
    fn shown(&mut self, now: Instant) -> bool {
        let Some(since) = self.last.map(|last| now.duration_since(last)) else { return false };
        let shown = !self.passed_on && (since < Duration::from_millis(50) || self.reads < READS && since < LONGEST);
        self.reads += u32::from(shown);
        shown
    }
}

/// The press of ours on the title's menus, wherever it is.
struct Begun {
    last: Option<Instant>,
    /// It went down on the row to quit, and has not ended the game yet.
    quits: bool,
}

static BEGUN: Mutex<Begun> = Mutex::new(Begun { last: None, quits: false });

impl Begun {
    /// It is held at `now`; `quit`: the row to quit has the focus. Whether the game ends, once for a press. (One that went down
    /// elsewhere never does it: the button dragged there, or the key that opened the page.)
    fn held(&mut self, quit: bool, now: Instant) -> bool {
        if self.last.is_none_or(|last| now.duration_since(last) > LET_GO) {
            self.quits = quit;
        }
        self.last = Some(now);
        quit && std::mem::take(&mut self.quits)
    }
}

/// Asks the game's window to close.
fn close() {
    // SAFETY: a message to the window in front, if it is this process's.
    unsafe {
        let window = GetForegroundWindow();
        let mut process = 0;
        GetWindowThreadProcessId(window, &mut process);
        if window.is_null() || process != GetCurrentProcessId() {
            return;
        }
        tracing::info!("its row to quit in the pause menu: the game is asked to end");
        PostMessageW(window, WM_CLOSE, 0, 0);
    }
}

fn wide(name: &str) -> Vec<u16> {
    name.encode_utf16().chain([0]).collect()
}

/// Stands in Darner's import from now on, or in that of the version made from it, which is shown our press `as_keys`.
///
/// # Safety
/// `library` is the native version's, which stays loaded.
pub(super) unsafe fn install(library: *mut c_void, as_keys: bool) {
    let (dll, name, ours) = if as_keys {
        ("user32.dll", "GetAsyncKeyState", key as *const () as usize)
    } else {
        ("xinput1_4.dll", "XInputGetState", state as *const () as usize)
    };
    AS_KEYS.store(as_keys, Relaxed);
    let host = super::enginepad::host_name();
    // SAFETY: the caller's library; the word is its import's, bound since it was loaded.
    let taken = unsafe {
        super::darnermenu::import_slot(library, dll, name).is_some_and(|slot| {
            NEXT.store((slot as *const usize).read_volatile(), Relaxed);
            super::darnermenu::put(slot, ours)
        })
    };
    if taken {
        tracing::info!("{host}'s native version: its rows in the pause menu get our presses");
    } else {
        NEXT.store(0, Relaxed);
        tracing::warn!("{host}'s native version: its input is read another way; its rows in the pause menu open the settings");
    }
}

/// In the place of Darner's import: with one of its rows in focus there is a pad in the first empty place, with A on it
/// while ours is pressed. (There before the press: Darner looks for new pads only now and then.)
unsafe extern "system" fn state(place: u32, out: *mut XINPUT_STATE) -> u32 {
    // SAFETY: the system's own function, with its arguments.
    let real = unsafe { std::mem::transmute::<usize, GetState>(NEXT.load(Relaxed))(place, out) };
    if real == 0 || out.is_null() {
        return real;
    }
    if !crate::mouselook::on_darner_row() {
        PLACE.store(NOWHERE, Relaxed);
        return real;
    }
    let ours = PLACE.compare_exchange(NOWHERE, place, Relaxed, Relaxed).unwrap_or_else(|at| at);
    if ours != NOWHERE && ours != place {
        return real;
    }
    let mut pad = XINPUT_STATE { dwPacketNumber: PACKET.fetch_add(1, Relaxed), ..Default::default() };
    // (A page of Darner's that is open over the menu hears the key itself.)
    if !super::launcher::taken() && PRESS.lock().unwrap_or_else(PoisonError::into_inner).shown(Instant::now()) {
        pad.Gamepad.wButtons = XINPUT_GAMEPAD_A;
    }
    // SAFETY: the caller's room for it.
    unsafe { out.write(pad) };
    0
}

/// In the place of Bogdy's import: with one of its rows in focus Enter and Space are down while ours is pressed. (Both: it asks
/// about a key that was never pressed only now and then.)
unsafe extern "system" fn key(vk: i32) -> i16 {
    // SAFETY: the system's own function, with its argument.
    let real = unsafe { std::mem::transmute::<usize, KeyState>(NEXT.load(Relaxed))(vk) };
    let confirms = vk == i32::from(VK_RETURN) || vk == i32::from(VK_SPACE);
    if !confirms || super::launcher::taken() {
        return real;
    }
    match crate::mouselook::darner_row() {
        // (The key itself is a press of ours too.)
        Some(QUIT) => return 0,
        Some(_) if real >= 0 => {}
        _ => return real,
    }
    if PRESS.lock().unwrap_or_else(PoisonError::into_inner).shown(Instant::now()) { i16::MIN } else { real }
}

/// A press of ours that confirms in the title's menus is held now: whether it is Darner's, not the title's.
pub(crate) fn takes_press() -> bool {
    if NEXT.load(Relaxed) == 0 {
        return false;
    }
    let row = crate::mouselook::darner_row();
    let quit = AS_KEYS.load(Relaxed) && row == Some(QUIT) && !super::launcher::taken();
    if BEGUN.lock().unwrap_or_else(PoisonError::into_inner).held(quit, Instant::now()) {
        close();
    }
    if quit {
        return true;
    }
    if row.is_none() {
        return false;
    }
    // SAFETY: a name, only looked up.
    if !AS_KEYS.load(Relaxed) && !unsafe { GetModuleHandleW(wide("SDL3.dll").as_ptr()) }.is_null() {
        return false;
    }
    let theirs = super::enginepad::pad().buttons & super::A != 0;
    PRESS.lock().unwrap_or_else(PoisonError::into_inner).held(theirs, Instant::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: Press = Press { last: None, passed_on: false, reads: 0 };

    #[test]
    fn a_short_press_lasts_until_darner_has_read_it() {
        let (mut press, t) = (NEW, Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        assert!(!press.shown(at(0)));
        assert!(press.held(false, at(0)));
        // Found late, read in the frame after.
        assert!(press.shown(at(240)) && press.shown(at(248)) && press.shown(at(256)));
        assert!(!press.shown(at(264)));
        // Nobody reads it: it ends all the same.
        assert!(press.held(false, at(1000)));
        assert!(!press.shown(at(1500)));
    }

    #[test]
    fn a_held_press_is_one_press() {
        let (mut press, t) = (NEW, Instant::now());
        for ms in (0..1000).step_by(10) {
            assert!(press.held(false, t + Duration::from_millis(ms)) && press.shown(t + Duration::from_millis(ms)));
        }
        assert!(!press.shown(t + Duration::from_millis(1050)));
    }

    #[test]
    fn what_darner_does_not_take_is_the_titles_until_it_is_let_go() {
        let (mut press, t) = (NEW, Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        assert!(press.held(false, at(0)));
        assert!(!press.held(true, at(10)) && !press.held(false, at(60)));
        assert!(!press.shown(at(60)));
        assert!(press.held(false, at(300)));
    }

    #[test]
    fn only_a_press_that_went_down_on_the_row_quits_and_once() {
        let (mut begun, t) = (Begun { last: None, quits: false }, Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        // Held from another row or page onto it.
        assert!(!begun.held(false, at(0)) && !begun.held(true, at(20)) && !begun.held(true, at(100)));
        assert!(begun.held(true, at(400)));
        assert!(!begun.held(true, at(410)), "once");
        // Dragged off the row and back.
        assert!(!begun.held(false, at(420)) && !begun.held(true, at(430)));
    }

    /// The player's own copy of Darner, if there is one: `DARNER_NATIVE=<path of darner_native.dll>`.
    #[test]
    fn darners_library_has_the_import() {
        use windows_sys::Win32::System::LibraryLoader::{DONT_RESOLVE_DLL_REFERENCES, LoadLibraryExW};
        let Ok(path) = std::env::var("DARNER_NATIVE") else { return };
        // SAFETY: mapped only, none of its code runs.
        unsafe {
            let library = LoadLibraryExW(wide(&path).as_ptr(), std::ptr::null_mut(), DONT_RESOLVE_DLL_REFERENCES);
            assert!(!library.is_null());
            assert!(super::super::darnermenu::import_slot(library, "xinput1_4.dll", "XInputGetState").is_some());
        }
    }

    /// The same of VIctory Bogdy: `BOGDY_NATIVE=<path of bogdy_native.dll>`.
    #[test]
    fn bogdys_library_has_the_import() {
        use windows_sys::Win32::System::LibraryLoader::{DONT_RESOLVE_DLL_REFERENCES, LoadLibraryExW};
        let Ok(path) = std::env::var("BOGDY_NATIVE") else { return };
        // SAFETY: mapped only, none of its code runs.
        unsafe {
            let library = LoadLibraryExW(wide(&path).as_ptr(), std::ptr::null_mut(), DONT_RESOLVE_DLL_REFERENCES);
            assert!(!library.is_null());
            assert!(super::super::darnermenu::import_slot(library, "user32.dll", "GetAsyncKeyState").is_some());
        }
    }
}

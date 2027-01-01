//! A translation of the title's texts kept off the phone (`PhoneTranslated = 0`): the phone's apps are laid out for the
//! title's own languages, and the player may want them in it while all else stays translated.
//!
//! `fa_persian` stands at the one call the title asks for a text by its name with, and answers with its own. Once it is
//! there, the call comes here first: while the phone is being taken out or is out it goes on to the title, as it was before
//! the translation, and to the translation at any other time. Nothing of the mod or of the title's texts is read.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};

use larp_loader::callhook;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

/// The call, and what it calls in the title (both as the mod's log names them).
const SITE: usize = 0x0375_8453;
const TEXT_BY_NAME: usize = 0x004f_fe10;
/// The mod by either of its names.
const MODULES: [&str; 2] = ["fa_persian.asi", "fa_persian.dll"];
/// The mod waits for the title's code to be there: looked for this often, for some minutes.
const LOOK_EVERY: u32 = 30;
const LOOKS: u32 = 600;

/// The phone keeps the title's own texts.
static WANTED: AtomicBool = AtomicBool::new(false);
static ON_PHONE: AtomicBool = AtomicBool::new(false);
static OWN: AtomicUsize = AtomicUsize::new(0);
static TRANSLATED: AtomicUsize = AtomicUsize::new(0);

/// Hands the call on as it came: no register but the flags is touched.
#[unsafe(naked)]
unsafe extern "C" fn text_by_name() {
    core::arch::naked_asm!(
        "cmp byte ptr [rip + {on_phone}], 0",
        "jne 2f",
        "jmp qword ptr [rip + {translated}]",
        "2:",
        "jmp qword ptr [rip + {own}]",
        on_phone = sym ON_PHONE,
        translated = sym TRANSLATED,
        own = sym OWN,
    )
}

/// From the options: `PhoneTranslated`.
pub fn set(translated: bool) {
    WANTED.store(!translated, Relaxed);
}

/// Where a `call rel32` at `site` goes. `None`: there is none.
fn target(code: [u8; 5], site: usize) -> Option<usize> {
    (code[0] == 0xe8).then(|| (site + 5).wrapping_add_signed(i32::from_le_bytes([code[1], code[2], code[3], code[4]]) as isize))
}

fn loaded() -> bool {
    MODULES.iter().any(|name| {
        let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        // SAFETY: a query by a NUL-terminated name.
        !unsafe { GetModuleHandleW(name.as_ptr()) }.is_null()
    })
}

/// Goes between the title and the translation. `false`: it is not there (yet).
fn install(base: usize) -> bool {
    let site = base + SITE;
    // SAFETY: five bytes of the title's own code, mapped as long as the process runs.
    let now = target(unsafe { std::ptr::read_unaligned(site as *const [u8; 5]) }, site);
    let Some(to) = now.filter(|&to| to != base + TEXT_BY_NAME) else { return false };
    OWN.store(base + TEXT_BY_NAME, Relaxed);
    TRANSLATED.store(to, Relaxed);
    // SAFETY: the title's own code, and ours hands the call on with everything as it came.
    match unsafe { callhook::replace_running_call(site, to, text_by_name as *const () as usize) } {
        Ok(()) => tracing::info!("native input: the translation stays off the phone"),
        Err(e) => tracing::warn!("native input: the translation is on the phone too ({e})"),
    }
    true
}

/// Each frame: `phone`, whether it is coming out or out.
pub fn frame(base: usize, phone: bool) {
    static FRAMES: AtomicU32 = AtomicU32::new(0);
    static DONE: AtomicBool = AtomicBool::new(false);
    ON_PHONE.store(phone, Relaxed);
    if DONE.load(Relaxed) || !WANTED.load(Relaxed) {
        return;
    }
    let n = FRAMES.fetch_add(1, Relaxed);
    if n.is_multiple_of(LOOK_EVERY) && ((loaded() && install(base)) || n / LOOK_EVERY > LOOKS) {
        DONE.store(true, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::{ON_PHONE, OWN, Relaxed, TRANSLATED, target, text_by_name};

    extern "C" fn own(a: usize, b: usize) -> usize {
        a + b
    }
    extern "C" fn translated(a: usize, b: usize) -> usize {
        a * b
    }

    #[test]
    fn the_call_goes_to_the_title_while_the_phone_is_out() {
        OWN.store(own as *const () as usize, Relaxed);
        TRANSLATED.store(translated as *const () as usize, Relaxed);
        // SAFETY: both have this signature, and the one between hands the arguments on.
        let text: extern "C" fn(usize, usize) -> usize = unsafe { std::mem::transmute(text_by_name as *const ()) };
        assert_eq!(text(6, 7), 42);
        ON_PHONE.store(true, Relaxed);
        assert_eq!(text(6, 7), 13);
        ON_PHONE.store(false, Relaxed);
        assert_eq!(text(6, 7), 42);
    }

    #[test]
    fn a_call_says_where_it_goes() {
        assert_eq!(target([0xe8, 0xfb, 0xff, 0xff, 0xff], 0x1000), Some(0x1000));
        assert_eq!(target([0xe8, 0x10, 0, 0, 0], 0x1000), Some(0x1015));
        assert_eq!(target([0x90; 5], 0x1000), None);
    }
}

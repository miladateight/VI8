//! VI8: keeps NVIDIA's updater from running beside the game (`VI8_OFF=no-ngx-update` lets it).
//!
//! At every start NGX's core has 25 copies of `nvngx_update.exe` look on the web for newer DLSS models, five features by
//! five ids, all at once and as children of this process. On six processors they were there for two minutes, with a fifth
//! of one processor, and all pictures that took 4 to 8 seconds fell into that time. The layer loads its models from its own
//! folder (`super::load_core`'s caller), so nothing they could fetch is used.
//!
//! The core calls `CreateProcessW` and `CreateProcessA` through its import table. Both places are given functions of
//! ours, which say "not found" for that program and pass every other call on. Nothing on the disk or of the driver changes.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, SetLastError};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

const NAME: &[u8] = b"nvngx_update";

/// The functions as they were: wide, narrow.
static WAS: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
static REFUSED: AtomicU32 = AtomicU32::new(0);

type Create<T> = unsafe extern "system" fn(
    *const T, *mut T, *const c_void, *const c_void, i32, u32, *const c_void, *const T, *const c_void, *mut c_void,
) -> i32;

trait Letter: Copy {
    /// None for one that is no byte: no part of the name, and no end of the text.
    fn byte(self) -> Option<u8>;
}

impl Letter for u8 {
    fn byte(self) -> Option<u8> {
        Some(self)
    }
}

impl Letter for u16 {
    fn byte(self) -> Option<u8> {
        u8::try_from(self).ok()
    }
}

/// Whether the terminated text at `at` (or null) has the updater's name in it.
///
/// # Safety
/// `at` is null or points to a terminated string.
unsafe fn names_it<T: Letter>(at: *const T) -> bool {
    if at.is_null() {
        return false;
    }
    // A command line has 32767 letters at the most.
    for i in 0..32768 {
        // SAFETY: not past the terminator: this ends there, and a comparison ends at the first letter that differs.
        let letter = |k: usize| unsafe { *at.add(i + k) }.byte().unwrap_or(0xff).to_ascii_lowercase();
        if letter(0) == 0 {
            return false;
        }
        if NAME.iter().enumerate().all(|(k, &c)| letter(k) == c) {
            return true;
        }
    }
    false
}

macro_rules! create {
    ($name:ident, $letter:ty, $was:literal) => {
        #[allow(clippy::too_many_arguments)]
        unsafe extern "system" fn $name(
            program: *const $letter, line: *mut $letter, process: *const c_void, thread: *const c_void, inherit: i32, flags: u32,
            environment: *const c_void, folder: *const $letter, startup: *const c_void, out: *mut c_void,
        ) -> i32 {
            // SAFETY: the caller's strings, as for the function itself.
            if unsafe { names_it(program) || names_it(line.cast_const()) } {
                if REFUSED.fetch_add(1, Relaxed) == 0 {
                    tracing::info!("VI8: NVIDIA's updater of DLSS models is kept from running beside the game");
                }
                // SAFETY: sets this thread's error, as the function does when it fails.
                unsafe { SetLastError(ERROR_FILE_NOT_FOUND) };
                return 0;
            }
            // SAFETY: the function that was in the table, stored before this one was put there.
            let was: Create<$letter> = unsafe { std::mem::transmute(WAS[$was].load(Relaxed)) };
            // SAFETY: the caller's call, unchanged.
            unsafe { was(program, line, process, thread, inherit, flags, environment, folder, startup, out) }
        }
    };
}
create!(create_wide, u16, 0);
create!(create_narrow, u8, 1);

/// Puts ours into the import table of `module`; how many places were changed.
pub(super) fn keep_out(module: usize) -> usize {
    if !vi8_core::ab!("no-ngx-update") {
        return 0;
    }
    let kernel: Vec<u16> = "kernel32.dll\0".encode_utf16().collect();
    // SAFETY: a terminated name of a module that is always there.
    let kernel = unsafe { GetModuleHandleW(kernel.as_ptr()) };
    let ours = [create_wide as *const () as usize, create_narrow as *const () as usize];
    for (was, name) in WAS.iter().zip([c"CreateProcessW", c"CreateProcessA"]) {
        // SAFETY: a loaded module and a terminated name.
        let Some(f) = (unsafe { GetProcAddress(kernel, name.as_ptr().cast()) }) else { return 0 };
        was.store(f as usize, Relaxed);
    }
    let mut changed = 0;
    for place in imports(module) {
        // SAFETY: a place of the module's import table, as its own header says.
        let now = unsafe { place.read() };
        let Some(i) = WAS.iter().position(|was| was.load(Relaxed) == now) else { continue };
        let mut had = 0;
        // SAFETY: as above; the loader leaves the table read-only, and it is so again behind this.
        unsafe {
            if VirtualProtect(place.cast(), size_of::<usize>(), PAGE_READWRITE, &mut had) != 0 {
                (*place.cast::<AtomicUsize>()).store(ours[i], Relaxed);
                VirtualProtect(place.cast(), size_of::<usize>(), had, &mut had);
                changed += 1;
            }
        }
    }
    changed
}

/// The places of `module`'s import address table.
pub(crate) fn imports(module: usize) -> impl Iterator<Item = *mut usize> {
    // SAFETY: the headers of a module the loader mapped: `e_lfanew`, then the 64-bit optional header's directory 12.
    let (at, bytes) = unsafe {
        let header = module + (module as *const u8).add(0x3c).cast::<u32>().read_unaligned() as usize;
        let directory = (header + 24 + 112 + 12 * 8) as *const u32;
        (directory.read_unaligned() as usize, directory.add(1).read_unaligned() as usize)
    };
    (0..if at == 0 { 0 } else { bytes / size_of::<usize>() }).map(move |i| (module + at + i * size_of::<usize>()) as *mut usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_updater_is_named() {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        // SAFETY: terminated strings, or null.
        unsafe {
            assert!(names_it(wide(r"C:\x\NVNGX_update.exe -api update").as_ptr()));
            assert!(names_it(c"nvnvngx_update".as_ptr().cast::<u8>()));
            assert!(!names_it(wide("nvngx_updatf é nvngx.dll").as_ptr()) && !names_it(c"".as_ptr().cast::<u8>()));
            assert!(!names_it(std::ptr::null::<u16>()));
        }
    }

    /// This very program's import table: the standard library starts programs through it.
    #[test]
    fn the_updater_is_not_found_and_others_run() {
        // SAFETY: the running program's own module.
        let own = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
        assert!(keep_out(own) >= 1);
        let run = |word: &str| std::process::Command::new("cmd.exe").args(["/c", "exit 7", word]).status();
        assert_eq!(run("other").unwrap().code(), Some(7));
        let before = REFUSED.load(Relaxed);
        assert_eq!(run("nvngx_update.exe").unwrap_err().kind(), std::io::ErrorKind::NotFound);
        assert_eq!(REFUSED.load(Relaxed), before + 1);
    }
}

//! Answers the console's own instructions ([`crate::console_insn`]) before any
//! mod's exception handler sees them.
//!
//! The title runs some that this PC's processor lacks, a thousand a second and
//! more, and each comes as an exception that our handler answers. That one
//! stands last in line, so that the guards of the graphics side go first, and
//! a mod's handler stands before it as well. VISE from 1.2.5 on takes every
//! such exception for a crash and writes a line to its log for it: 47000 lines
//! in half a minute (31 December 2026), each written on the title's thread.
//!
//! So a second handler of ours, for these instructions alone, stands first.
//! Windows puts whoever comes last with "first" at the front, and a mod may
//! come at any time: it is put there again and again, soon at the start and
//! every minute later.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

use windows_sys::Win32::Foundation::EXCEPTION_ILLEGAL_INSTRUCTION;
use windows_sys::Win32::System::Diagnostics::Debug::{
    AddVectoredExceptionHandler, EXCEPTION_POINTERS, RemoveVectoredExceptionHandler,
};

const EXCEPTION_CONTINUE_SEARCH: i32 = 0;
/// The longest between two turns to the front of the line.
const LONGEST: Duration = Duration::from_secs(60);

unsafe extern "system" fn first(info: *mut EXCEPTION_POINTERS) -> i32 {
    // SAFETY: the system passes valid exception pointers.
    if unsafe { (*(*info).ExceptionRecord).ExceptionCode } != EXCEPTION_ILLEGAL_INSTRUCTION {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    // SAFETY: as above; this is the exception being dispatched.
    unsafe { crate::crash::answer_console(info) }
}

/// Puts [`first`] at the front of the line, then takes its old place away: at
/// no moment is it out of the line.
fn to_the_front() -> bool {
    static PLACE: Mutex<usize> = Mutex::new(0);
    let mut place = PLACE.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: the handler stays valid for the process lifetime; the old place
    // is ours and taken away once.
    unsafe {
        let new = AddVectoredExceptionHandler(1, Some(first));
        if new.is_null() {
            return false;
        }
        let old = std::mem::replace(&mut *place, new as usize);
        if old != 0 {
            RemoveVectoredExceptionHandler(old as *const _);
        }
    }
    true
}

/// Starts answering first, and keeps to the front of the line. Once.
pub fn answer_console_first() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Relaxed) {
        return;
    }
    to_the_front();
    let _ = std::thread::Builder::new().name("vi8-front".into()).stack_size(64 << 10).spawn(|| {
        let mut wait = Duration::from_secs(1);
        loop {
            std::thread::sleep(wait);
            to_the_front();
            wait = (wait * 2).min(LONGEST);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};

    static SEEN: AtomicU32 = AtomicU32::new(0);

    /// A mod's handler that takes every such exception for a crash.
    unsafe extern "system" fn nosy(info: *mut EXCEPTION_POINTERS) -> i32 {
        // SAFETY: the system passes valid exception pointers.
        if unsafe { (*(*info).ExceptionRecord).ExceptionCode } == EXCEPTION_ILLEGAL_INSTRUCTION {
            SEEN.fetch_add(1, Relaxed);
        }
        EXCEPTION_CONTINUE_SEARCH
    }

    #[test]
    fn a_mods_handler_sees_none_of_the_consoles_instructions() {
        // SAFETY: fresh memory of ours, filled with `rdpru; ret` and called as
        // what it is: it reads a counter named by rcx into rax.
        let read: unsafe extern "system" fn(u64) -> u64 = unsafe {
            let code = VirtualAlloc(std::ptr::null(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as *mut u8;
            assert!(!code.is_null());
            std::ptr::copy_nonoverlapping([0x0Fu8, 0x01, 0xFD, 0xC3].as_ptr(), code, 4);
            std::mem::transmute(code)
        };
        assert!(to_the_front());
        // SAFETY: stays valid for the process lifetime; the code above.
        unsafe {
            // It comes later and stands before ours...
            assert!(!AddVectoredExceptionHandler(1, Some(nosy)).is_null());
            read(0);
            let before = SEEN.load(Relaxed);
            // ...until ours goes to the front again.
            assert!(to_the_front());
            read(0);
            assert_eq!(SEEN.load(Relaxed), before);
            // (A processor that has the instruction raises nothing at all.)
            assert!(before <= 1);
        }
    }
}

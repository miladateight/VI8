//! VI8: recovery from the title's crash at a jump to another area (Series 1.0.2.1). `VI8_OFF=jump-guard`.
//!
//! The title goes through a pool of its own (title+0x158119f), and for each member marked as in use it
//! loads a pointer from the member (+0xc38) and sets the byte there to 1 (title+0x43b750: `mov [rcx],dl`,
//! `ret`). While an area is being changed a member can be marked before it is filled: the pointer is what
//! the memory held before (null, all ones, bits of other data), or the member's page is not even there yet.
//! 14 of 106 benchmark rounds ended so, those of the unchanged VODKA too, and none elsewhere.
//!
//! Such a member has no byte to set, so it is stepped over: the title goes on with the next one. Each fault
//! is checked against the title's live code, the call it came from and its registers. Anything else goes to
//! the crash report.
//!
//! The old pointer can be a return address, that is a place in the title's code. On the console that is a fault like
//! the others; here the code lies in memory that can be written (`large.rs`), and the byte went in: `mov qword [rsi],0`
//! at title+0x4dd1ba2 became `add edi,eax` and a byte that is no instruction, and three threads ended there at once
//! (run PxqLS1, 2026-12-30). So the call to the setter goes by [`set_unless_code`], which leaves such a pointer out.
//! (A pointer to other memory that happens to be there is written through, as ever.)

use std::ops::Range;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use windows_sys::Win32::Foundation::EXCEPTION_ACCESS_VIOLATION;
use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, EXCEPTION_RECORD};

use crate::script_report::{TITLE_HASH, read, word};

/// `mov rcx,[rax+rcx+0C38h]` (faults if the member is not there), `call SET`, and what follows it:
/// `mov ecx,[rsi+0Ch]`, `lea eax,[rbx+1]`. Of the registers a call may change it relies on none.
const LOAD_RVA: usize = 0x158_11f3;
const LOAD: [u8; 19] = [
    0x48, 0x8b, 0x8c, 0x08, 0x38, 0x0c, 0x00, 0x00, 0xe8, 0x50, 0xa5, 0xeb, 0xfe, 0x8b, 0x4e, 0x0c, 0x8d, 0x43, 0x01,
];
const BEHIND_RVA: usize = LOAD_RVA + 13;
/// `mov [rcx],dl` (faults if the pointer is none), `ret`.
const SET_RVA: usize = 0x43_b750;
const SET: [u8; 3] = [0x88, 0x11, 0xc3];

/// The mapped image, or 0 if it is not the known one or the guard is off.
static GUARDED_BASE: AtomicUsize = AtomicUsize::new(0);
static SKIPPED: AtomicU64 = AtomicU64::new(0);
/// Where the call in [`LOAD`] goes, as its last four bytes say it: the setter, or our way to it.
static CALL_TO: AtomicU32 = AtomicU32::new(u32::from_le_bytes([LOAD[9], LOAD[10], LOAD[11], LOAD[12]]));
/// The title's code, where the setter is, and how many pointers into the code were left out.
static CODE_START: AtomicUsize = AtomicUsize::new(0);
static CODE_LEN: AtomicUsize = AtomicUsize::new(0);
static SET_AT: AtomicUsize = AtomicUsize::new(0);
static IN_CODE: AtomicU64 = AtomicU64::new(0);

/// The setter for this one caller: `rcx` the pointer, `dl` the byte. Changes only `rax` and the flags, which the caller
/// does not rely on; the setter then sees the caller's own return address, as [`recover`] asks.
#[unsafe(naked)]
unsafe extern "system" fn set_unless_code(at: *mut u8, byte: u8) {
    core::arch::naked_asm!(
        "mov rax, rcx",
        "sub rax, [rip + {start}]",
        "cmp rax, [rip + {len}]",
        "jb 2f",
        "jmp [rip + {set}]",
        "2: lock inc qword ptr [rip + {count}]",
        "ret",
        start = sym CODE_START,
        len = sym CODE_LEN,
        set = sym SET_AT,
        count = sym IN_CODE,
    )
}

/// Arms the recovery for the known image. Call before running title code, with the original title hash,
/// mapped base and where in the image its code lies.
pub fn enable_jump_guard(hash: &str, base: usize, code: Range<usize>) -> bool {
    let on = hash == TITLE_HASH && base != 0 && matches_image(base) && vi8_core::ab!("jump-guard");
    if on {
        CODE_START.store(base + code.start, Relaxed);
        CODE_LEN.store(code.len(), Relaxed);
        SET_AT.store(base + SET_RVA, Relaxed);
        // SAFETY: the call whose bytes were just compared; no title code runs yet.
        match unsafe { crate::callhook::steer_call(base + LOAD_RVA + 8, set_unless_code as *const () as usize) } {
            Ok(to) => CALL_TO.store(to, Relaxed),
            Err(error) => tracing::warn!(%error, "VI8: jump guard: pointers into the title's code are not left out"),
        }
    }
    GUARDED_BASE.store(if on { base } else { 0 }, Relaxed);
    on
}

fn matches_image(base: usize) -> bool {
    let mut load = LOAD;
    load[9..13].copy_from_slice(&CALL_TO.load(Relaxed).to_le_bytes());
    base.checked_add(LOAD_RVA).and_then(read) == Some(load) && base.checked_add(SET_RVA).and_then(read) == Some(SET)
}

/// What a normal thread should log, if there is something new: each of the first eight, then each doubling.
pub fn jump_guard_notice() -> Option<String> {
    static SAID: AtomicU64 = AtomicU64::new(0);
    let in_code = IN_CODE.load(Relaxed);
    let (n, said) = (SKIPPED.load(Relaxed) + in_code, SAID.load(Relaxed));
    if n <= said || said >= 8 && n < 2 * said {
        return None;
    }
    SAID.store(n, Relaxed);
    Some(format!("VI8 jump guard: {n} members of the title's pool that were not filled yet stepped over, each a crash before ({in_code} pointed into its code)"))
}

/// For the exception handler: `true` if `ctx` now goes on past the fault. `false` leaves everything as it was.
pub(crate) fn recover(fault: &EXCEPTION_RECORD, ctx: &mut CONTEXT) -> bool {
    let base = GUARDED_BASE.load(Relaxed);
    let done = base != 0 && recover_for(base, fault, ctx);
    if done {
        SKIPPED.fetch_add(1, Relaxed);
    }
    done
}

fn recover_for(base: usize, fault: &EXCEPTION_RECORD, ctx: &mut CONTEXT) -> bool {
    if fault.ExceptionCode != EXCEPTION_ACCESS_VIOLATION
        || fault.ExceptionFlags != 0
        || fault.NumberParameters != 2
        || fault.ExceptionAddress as usize != ctx.Rip as usize
    {
        return false;
    }
    let ip = ctx.Rip as usize;
    if ip == base + LOAD_RVA {
        // A read: over the load and the call.
        if fault.ExceptionInformation[0] != 0 || !matches_image(base) {
            return false;
        }
        ctx.Rip = (base + BEHIND_RVA) as u64;
        return true;
    }
    // The setter has other callers: only with this one's return address on the stack. (A pointer that is no
    // address at all is reported as a read of the last one.)
    if ip != base + SET_RVA
        || ctx.Rdx as u8 != 1
        || word(ctx.Rsp as usize) != Some(base + BEHIND_RVA)
        || !matches_image(base)
    {
        return false;
    }
    ctx.Rip += 2;
    true
}

#[cfg(test)]
#[path = "../../../scripts/tests/title_image.rs"]
mod title_image;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_unfilled_member_of_that_pool_is_stepped_over() {
        let mut image = title_image::TitleImage::new(SET_RVA..BEHIND_RVA + 6);
        let base = image.base();
        let load = LOAD_RVA - SET_RVA;
        image.bytes_mut()[..SET.len()].copy_from_slice(&SET);
        image.bytes_mut()[load..load + LOAD.len()].copy_from_slice(&LOAD);
        assert!(!enable_jump_guard("other image", base, 0..1) && !enable_jump_guard(TITLE_HASH, usize::MAX, 0..1));

        // SAFETY: the Windows structs contain integral fields, pointers and byte arrays.
        let (mut ctx, mut fault): (CONTEXT, EXCEPTION_RECORD) = unsafe { std::mem::zeroed() };
        let mut stack = [base + BEHIND_RVA, 0];
        ctx.Rsp = stack.as_ptr() as u64;
        ctx.Rdx = 1;
        fault.ExceptionCode = EXCEPTION_ACCESS_VIOLATION;
        fault.NumberParameters = 2;
        let mut at = |rva: usize, kind: usize, ctx: &mut CONTEXT| {
            ctx.Rip = (base + rva) as u64;
            fault.ExceptionAddress = ctx.Rip as *mut _;
            fault.ExceptionInformation[0] = kind;
            recover_for(base, &fault, ctx).then(|| ctx.Rip as usize - base)
        };
        // Null, and no address at all.
        assert_eq!(at(SET_RVA, 1, &mut ctx), Some(SET_RVA + 2));
        assert_eq!(at(SET_RVA, 0, &mut ctx), Some(SET_RVA + 2));
        // The member is not there.
        assert_eq!(at(LOAD_RVA, 0, &mut ctx), Some(BEHIND_RVA));
        assert_eq!(at(LOAD_RVA, 1, &mut ctx), None);
        // Another place, another value, another caller, other code.
        assert_eq!(at(SET_RVA + 2, 1, &mut ctx), None);
        ctx.Rdx = 0;
        assert_eq!(at(SET_RVA, 1, &mut ctx), None);
        ctx.Rdx = 1;
        // (Read through `Rsp` alone.)
        std::hint::black_box(&mut stack)[0] += 1;
        assert_eq!(at(SET_RVA, 1, &mut ctx), None);
        std::hint::black_box(&mut stack)[0] -= 1;
        image.bytes_mut()[load] ^= 1;
        assert_eq!(at(SET_RVA, 1, &mut ctx), None);
        assert_eq!(at(LOAD_RVA, 0, &mut ctx), None);
        image.bytes_mut()[load] ^= 1;

        let code = SET_RVA..BEHIND_RVA + 6;
        assert!(enable_jump_guard(TITLE_HASH, base, code.clone()));
        assert_eq!(jump_guard_notice(), None);
        // The call now goes to ours, and nothing else has changed.
        let now = &image.bytes_mut()[load..load + LOAD.len()];
        assert_eq!((&now[..9], &now[13..]), (&LOAD[..9], &LOAD[13..]));
        let thunk = (base + BEHIND_RVA).wrapping_add_signed(i32::from_le_bytes(now[9..13].try_into().unwrap()) as isize);
        assert_eq!(read::<6>(thunk), Some([0xff, 0x25, 0, 0, 0, 0]));
        assert_eq!(word(thunk + 6), Some(set_unless_code as *const () as usize));
        ctx.Rip = (base + SET_RVA) as u64;
        fault.ExceptionAddress = ctx.Rip as *mut _;
        assert!(recover(&fault, &mut ctx));
        assert!(jump_guard_notice().is_some_and(|text| text.contains(" 1 members")));
        assert_eq!(jump_guard_notice(), None);

        // A pointer into the code is left out and counted; any other goes on to the setter.
        extern "system" fn set(at: *mut u8, byte: u8) {
            // SAFETY: the test's own byte.
            unsafe { at.write(byte) }
        }
        SET_AT.store(set as *const () as usize, Relaxed);
        let first = image.bytes_mut().as_mut_ptr();
        let last = first.wrapping_add(code.len() - 1);
        // SAFETY: bytes of the image and one of ours.
        let after = |at: *mut u8| unsafe {
            at.write(0x48);
            set_unless_code(at, 1);
            at.read()
        };
        assert_eq!([after(first), after(last)], [0x48; 2]);
        let mut other = 0;
        assert_eq!(after(&mut other), 1);
        assert!(jump_guard_notice().is_some_and(|text| text.contains(" 3 members") && text.contains("(2 pointed")));
        assert!(!enable_jump_guard(TITLE_HASH, 0, 0..1));
        assert!(!recover(&fault, &mut ctx));
    }
}

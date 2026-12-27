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
//! the crash report. (A pointer to memory that happens to be there is written through, as ever.)

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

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

/// Arms the recovery for the known image. Call before running title code, with the original title hash and
/// mapped base.
pub fn enable_jump_guard(hash: &str, base: usize) -> bool {
    let on = hash == TITLE_HASH && base != 0 && matches_image(base) && larp_core::ab!("jump-guard");
    GUARDED_BASE.store(if on { base } else { 0 }, Relaxed);
    on
}

fn matches_image(base: usize) -> bool {
    base.checked_add(LOAD_RVA).and_then(read) == Some(LOAD) && base.checked_add(SET_RVA).and_then(read) == Some(SET)
}

/// What a normal thread should log, if there is something new: each of the first eight, then each doubling.
pub fn jump_guard_notice() -> Option<String> {
    static SAID: AtomicU64 = AtomicU64::new(0);
    let (n, said) = (SKIPPED.load(Relaxed), SAID.load(Relaxed));
    if n <= said || said >= 8 && n < 2 * said {
        return None;
    }
    SAID.store(n, Relaxed);
    Some(format!("VI8 jump guard: {n} members of the title's pool that were not filled yet stepped over, each a crash before"))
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
        assert!(!enable_jump_guard("other image", base) && !enable_jump_guard(TITLE_HASH, usize::MAX));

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

        assert!(enable_jump_guard(TITLE_HASH, base));
        assert_eq!(jump_guard_notice(), None);
        ctx.Rip = (base + SET_RVA) as u64;
        fault.ExceptionAddress = ctx.Rip as *mut _;
        assert!(recover(&fault, &mut ctx));
        assert!(jump_guard_notice().is_some_and(|text| text.contains(" 1 members")));
        assert_eq!(jump_guard_notice(), None);
        assert!(!enable_jump_guard(TITLE_HASH, 0));
        assert!(!recover(&fault, &mut ctx));
    }
}

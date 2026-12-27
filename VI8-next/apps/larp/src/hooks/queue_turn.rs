//! VI8: the title's workers put work into rings. Each takes a place, fills it, and
//! publishes it once all before it have: at +0x2426c3 it tries `lock cmpxchg` on the
//! ring's published index over and over until its turn comes, without a pause.
//! On the console every worker has a processor. Here 17 of them share six with
//! everything else: when the one whose turn it is loses its processor between the
//! two steps, the others spin on all six and keep it from coming back, until Windows
//! lifts the starved thread at last. Profiles showed five or six
//! workers at this loop for the whole of each 0.3 to 0.5 s freeze, and 5 to 7 % of
//! the processor lost here all the time.
//!
//! The first try stays in the title's place. A worker whose turn it is not pauses,
//! then gives its processor to whoever is ready, then sleeps.
//! `VI8_OFF=queue-turn` spins as the title does.

use std::sync::atomic::{AtomicU16, AtomicU64, Ordering::{AcqRel, Relaxed}};
use std::time::{Duration, Instant};

/// `mov eax, edi; lock cmpxchg [rsi+14h], dx; jne -10`: only its own last
/// instruction and the one before it enter it, both at its first byte.
const LOOP: usize = 0x24_26C3;
const ORIGINAL: [u8; 10] = [0x89, 0xF8, 0x66, 0xF0, 0x0F, 0xB1, 0x56, 0x14, 0x75, 0xF6];

/// A `pause` is about 140 cycles here, so this is a microsecond: far more than the
/// two steps take when nobody lost a processor.
const PAUSES: u32 = 32;
const YIELDS: u32 = 16;
const NAP: Duration = Duration::from_micros(50);

pub(super) fn install(base: usize, size: usize) {
    if LOOP + ORIGINAL.len() > size {
        return;
    }
    // SAFETY: mapped title code before the title runs; whole instructions, entered at the first alone.
    match unsafe { larp_loader::call_stub(base + LOOP, &ORIGINAL, &stub()) } {
        Ok(()) => tracing::info!("hook: workers give up their processor while they wait for their turn in a ring"),
        Err(error) => tracing::warn!(%error, "hook: ring turns not installed; workers spin"),
    }
}

/// The title's try; only when it fails does it go to [`late`].
fn stub() -> Vec<u8> {
    let mut code = ORIGINAL[..8].to_vec();
    code.extend([0x75, 0x01, 0xC3]); // jne +1; ret
    code.extend([0x48, 0xB8]); // mov rax, late
    code.extend((late as *const () as u64).to_le_bytes());
    code.extend([0xFF, 0xE0]); // jmp rax
    code
}

/// [`turn`] with the loop's registers (ring in rsi, the awaited index in edi, the
/// next in dx), and eax as the loop leaves it. Every other register is kept.
#[unsafe(naked)]
extern "system" fn late() {
    core::arch::naked_asm!(
        "push rcx", "push rdx", "push r8", "push r9", "push r10", "push r11",
        "push rbp",
        "mov rbp, rsp",
        "sub rsp, 224",
        "and rsp, -32",
        "vmovdqu ymmword ptr [rsp + 32], ymm0", "vmovdqu ymmword ptr [rsp + 64], ymm1",
        "vmovdqu ymmword ptr [rsp + 96], ymm2", "vmovdqu ymmword ptr [rsp + 128], ymm3",
        "vmovdqu ymmword ptr [rsp + 160], ymm4", "vmovdqu ymmword ptr [rsp + 192], ymm5",
        "lea rcx, [rsi + 0x14]",
        "movzx r8d, dx",
        "movzx edx, di",
        "call {turn}",
        "vmovdqu ymm0, ymmword ptr [rsp + 32]", "vmovdqu ymm1, ymmword ptr [rsp + 64]",
        "vmovdqu ymm2, ymmword ptr [rsp + 96]", "vmovdqu ymm3, ymmword ptr [rsp + 128]",
        "vmovdqu ymm4, ymmword ptr [rsp + 160]", "vmovdqu ymm5, ymmword ptr [rsp + 192]",
        "mov rsp, rbp",
        "pop rbp",
        "pop r11", "pop r10", "pop r9", "pop r8", "pop rdx", "pop rcx",
        "mov eax, edi",
        "ret",
        turn = sym turn,
    )
}

static YIELDED: AtomicU64 = AtomicU64::new(0);
static SLEPT: AtomicU64 = AtomicU64::new(0);
static LONGEST_US: AtomicU64 = AtomicU64::new(0);
/// Seconds since the first sleep at which the last line was written.
static TOLD: AtomicU64 = AtomicU64::new(0);

/// Waits until `*index` is `mine` and makes it `next`.
///
/// # Safety
/// `index` is a live ring's published index.
unsafe extern "system" fn turn(index: *const AtomicU16, mine: u16, next: u16) {
    // SAFETY: the caller's.
    let index = unsafe { &*index };
    let polite = larp_core::ab!("queue-turn");
    let (mut tries, mut since) = (0u32, None);
    loop {
        // A load first: waiting workers share the line instead of tearing it from the one at work.
        if index.load(Relaxed) == mine && index.compare_exchange(mine, next, AcqRel, Relaxed).is_ok() {
            break;
        }
        tries = tries.saturating_add(1);
        if tries <= PAUSES || !polite {
            std::hint::spin_loop();
        } else if tries <= PAUSES + YIELDS {
            if tries == PAUSES + 1 {
                YIELDED.fetch_add(1, Relaxed);
            }
            std::thread::yield_now();
        } else {
            since.get_or_insert_with(Instant::now);
            std::thread::sleep(NAP);
        }
    }
    if let Some(since) = since {
        slept(since.elapsed());
    }
}

/// Counts a wait that slept, and says once a minute how many there were.
#[cold]
fn slept(waited: Duration) {
    static FIRST: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let now = FIRST.get_or_init(Instant::now).elapsed().as_secs();
    SLEPT.fetch_add(1, Relaxed);
    LONGEST_US.fetch_max(waited.as_micros() as u64, Relaxed);
    let told = TOLD.load(Relaxed);
    if now >= told + 60 && TOLD.compare_exchange(told, now, Relaxed, Relaxed).is_ok() {
        tracing::info!(
            "VI8 ring turns: {} gave up the processor, {} slept, longest {:.1} ms",
            YIELDED.swap(0, Relaxed), SLEPT.swap(0, Relaxed), LONGEST_US.swap(0, Relaxed) as f64 / 1e3,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicU32;

    #[test]
    fn the_loop_ends_where_it_began() {
        assert_eq!(LOOP + ORIGINAL.len(), 0x24_26CD);
        assert_eq!(ORIGINAL[9] as i8, -(ORIGINAL.len() as i8));
    }

    /// The loop in a page of our own, called with a ring as the title's registers have it.
    #[test]
    fn the_patched_loop_waits_for_its_turn_and_keeps_the_registers() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn VirtualAlloc(at: *const u8, bytes: usize, how: u32, protect: u32) -> *mut u8;
        }
        #[repr(C)]
        struct Ring { before: [u8; 0x14], index: AtomicU16 }
        // SAFETY: a page of ours: the loop, then `ret`; nothing runs it before the stub is in.
        let code = unsafe {
            let page = VirtualAlloc(std::ptr::null(), 4096, 0x3000, 0x40);
            assert!(!page.is_null());
            std::ptr::copy_nonoverlapping(ORIGINAL.as_ptr(), page, 10);
            page.add(10).write(0xC3);
            larp_loader::call_stub(page as usize, &ORIGINAL, &stub()).unwrap();
            page as usize
        };
        let run = move |ring: &Ring, mine: u16| -> [u64; 4] {
            let (a, c, d, r8);
            // SAFETY: the loop uses rsi, edi and dx, and eax for itself.
            unsafe {
                core::arch::asm!(
                    "push rsi", "push rdi", "mov rsi, r12", "mov edi, r13d", "call r14", "pop rdi", "pop rsi",
                    in("r12") ring, in("r13") u64::from(mine), in("r14") code,
                    out("rax") a, inout("rcx") 0x1111u64 => c, inout("rdx") u64::from(mine.wrapping_add(1)) => d,
                    inout("r8") 0x8888u64 => r8, out("r9") _, out("r10") _, out("r11") _,
                );
            }
            [a, c, d, r8]
        };
        let ring = Arc::new(Ring { before: [0; 0x14], index: AtomicU16::new(65_500) });
        assert_eq!(ring.before.len(), 0x14);
        // More threads than processors, across the index's end, each at its own places.
        const THREADS: u32 = 24;
        const EACH: u32 = 200;
        let done = Arc::new(AtomicU32::new(0));
        let place = Arc::new(AtomicU32::new(65_500));
        std::thread::scope(|s| {
            for _ in 0..THREADS {
                let (ring, done, place) = (ring.clone(), done.clone(), place.clone());
                s.spawn(move || for _ in 0..EACH {
                    let mine = place.fetch_add(1, Relaxed) as u16;
                    if mine % 97 == 0 {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    let kept = run(&ring, mine);
                    assert_eq!(kept, [u64::from(mine), 0x1111, u64::from(mine.wrapping_add(1)), 0x8888]);
                    done.fetch_add(1, Relaxed);
                });
            }
        });
        assert_eq!(done.load(Relaxed), THREADS * EACH);
        assert_eq!(ring.index.load(Relaxed), 65_500u32.wrapping_add(THREADS * EACH) as u16);
        assert!(YIELDED.load(Relaxed) > 0 && SLEPT.load(Relaxed) > 0, "the late ones did not only spin");
    }
}

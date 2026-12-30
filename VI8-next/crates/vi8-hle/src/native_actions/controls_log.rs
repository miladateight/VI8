//! VI8: which of the title's controls answer to which source, into the log (`VI8_CONTROLS=1`). The whole table of control
//! names (as hashes) once, then every change of what is active: `+hash=sources` for a control that came, `-hash` for one
//! that went. Reads only; for finding what a key has to reach in a given situation.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::{SOURCES_CAP, control_enabled, control_hash, controls_header, ptr_ok};

#[derive(Default)]
pub(super) struct Seen {
    table: Option<(usize, u64)>,
    active: BTreeMap<u32, Vec<u32>>,
}

pub(super) fn wanted() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("VI8_CONTROLS").is_ok_and(|v| v.trim() == "1"))
}

/// # Safety
/// `base` is the title's image and its control system is locked by the caller.
pub(super) unsafe fn step(base: u64, seen: &mut Seen) {
    let Some((count, cptr)) = (unsafe { controls_header(base) }) else { return };
    if seen.table != Some((count, cptr)) {
        *seen = Seen { table: Some((count, cptr)), active: BTreeMap::new() };
        let all: Vec<u32> = (0..count).map(|i| unsafe { control_hash(cptr, i) }).collect();
        for part in all.chunks(128) {
            let hashes = part.iter().fold(String::new(), |mut s, h| { let _ = write!(s, " {h:08x}"); s });
            tracing::info!(count, "controls: table{hashes}");
        }
    }
    let hdr = (base as usize + SOURCES_CAP) as *const u8;
    let groups = (unsafe { hdr.cast::<u32>().read_unaligned() } & 0x0fff_ffff) as usize;
    let gptr = unsafe { hdr.add(8).cast::<u64>().read_unaligned() };
    if groups == 0 || groups >= 4096 || !ptr_ok(gptr) {
        return;
    }
    let mut now = BTreeMap::<u32, Vec<u32>>::new();
    for g in 0..groups {
        let blk = gptr + (g * 0x790) as u64;
        for j in 0..16u64 {
            if unsafe { ((blk + j) as *const u8).read() } >= 0x80 {
                continue;
            }
            let rec = blk + 0x10 + j * 0x78;
            let key = unsafe { (rec as *const u32).read_unaligned() };
            for (cnt_off, ptr_off) in [(0x0cu64, 0x10u64), (0x1cu64, 0x20u64)] {
                let n = unsafe { ((rec + cnt_off) as *const u32).read_unaligned() } as usize;
                let p = unsafe { ((rec + ptr_off) as *const u64).read_unaligned() };
                if n == 0 || n > 256 || !ptr_ok(p) {
                    continue;
                }
                for q in 0..n {
                    let m = unsafe { ((p + (q * 8) as u64) as *const u64).read_unaligned() };
                    if !ptr_ok(m) || unsafe { ((m + 0x41) as *const u8).read() } != 1 {
                        continue;
                    }
                    let ctl = unsafe { ((m + 0x18) as *const u16).read_unaligned() };
                    if usize::from(ctl) < count && unsafe { control_enabled(cptr, count, ctl) } {
                        let sources = now.entry(unsafe { control_hash(cptr, usize::from(ctl)) }).or_default();
                        if !sources.contains(&key) {
                            sources.push(key);
                        }
                    }
                }
            }
        }
    }
    now.values_mut().for_each(|sources| sources.sort_unstable());
    if now == seen.active {
        return;
    }
    let mut line = String::new();
    for (hash, sources) in now.iter().filter(|(hash, sources)| seen.active.get(hash) != Some(sources)) {
        let _ = write!(line, " +{hash:08x}=");
        for (i, source) in sources.iter().enumerate() {
            let _ = write!(line, "{}{source:x}", if i == 0 { "" } else { "," });
        }
    }
    for hash in seen.active.keys().filter(|hash| !now.contains_key(hash)) {
        let _ = write!(line, " -{hash:08x}");
    }
    tracing::info!(active = now.len(), "controls: changed{line}");
    seen.active = now;
}

//! Reads the running title's code, and nothing but its code, and says when a byte of it changes.
//! vi8-code PID BASE(hex)      until the title ends. Reads only: no thread is stopped, nothing is written, nothing is kept on the disk.
//!
//! First what kinds of instructions there are, then every change with its time, place, old and new bytes.
use iced_x86::{Decoder, DecoderOptions, EncodingKind, FlowControl, Mnemonic, OpKind};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_VM_READ};

fn read(process: HANDLE, at: usize, into: &mut [u8]) -> bool {
    let mut n = 0;
    // SAFETY: the system checks the range it reads; the target is a live slice.
    unsafe { ReadProcessMemory(process, at as *const _, into.as_mut_ptr().cast(), into.len(), &mut n) != 0 && n == into.len() }
}

/// The image's sections that can be executed: where and how long, by its header.
fn code(process: HANDLE, base: usize) -> Vec<(usize, usize)> {
    let mut head = [0u8; 4096];
    if !read(process, base, &mut head) { return Vec::new() }
    let u32_at = |at: usize| head.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let pe = u32_at(0x3c);
    let (count, optional) = (u32_at(pe + 6) & 0xffff, u32_at(pe + 20) & 0xffff);
    (0..count).map(|i| pe + 24 + optional + i * 40).filter(|s| u32_at(s + 36) & 0x2000_0000 != 0).map(|s| (u32_at(s + 12), u32_at(s + 8))).collect()
}

fn kinds(rva: usize, code: &[u8]) {
    let mut decoder = Decoder::new(64, code, DecoderOptions::AMD);
    decoder.set_ip(rva as u64);
    let (mut all, mut broken) = (0u64, 0u64);
    let mut kinds: BTreeMap<&str, (u64, Vec<u64>)> = BTreeMap::new();
    for i in &mut decoder {
        if i.is_invalid() { broken += 1; continue }
        all += 1;
        let mut add = |kind| { let k = kinds.entry(kind).or_default(); k.0 += 1; if k.1.len() < 6 { k.1.push(i.ip()) } };
        use Mnemonic::*;
        match i.mnemonic() {
            Clzero => add("console only: clzero"),
            Rdpru => add("console only: rdpru"),
            Monitorx | Mwaitx => add("console only: monitorx, mwaitx"),
            Extrq | Insertq => add("console only: extrq, insertq"),
            Clwb => add("clwb (not on this processor)"),
            Rdpid => add("rdpid (not on this processor)"),
            Movntss | Movntsd => add("console only: movntss, movntsd"),
            Ud2 => add("ud2 (the title's own stop)"),
            Pause => add("pause (waits by turning round)"),
            Rdtsc | Rdtscp => add("rdtsc (reads the clock)"),
            Cpuid => add("cpuid"),
            Syscall => add("syscall"),
            Int3 => add("int3 (mostly filling)"),
            Nop => add("nop (filling)"),
            Div | Idiv => add("whole division"),
            _ => {}
        }
        if i.has_lock_prefix() || (i.mnemonic() == Xchg && (0..2).any(|o| i.op_kind(o) == OpKind::Memory)) { add("atomic") }
        match i.flow_control() {
            FlowControl::Call => add("call"),
            FlowControl::IndirectCall => add("call by a pointer"),
            FlowControl::ConditionalBranch => add("branch"),
            FlowControl::Return => add("return"),
            _ => {}
        }
        if i.code().encoding() == EncodingKind::VEX { add("AVX") }
        if (0..i.op_count()).any(|o| i.op_kind(o) == OpKind::Register && i.op_register(o).is_ymm()) { add("AVX, 256 bits wide") }
    }
    println!("code at +{rva:#x}, {:.1} MB: {all} instructions, {broken} places that are none", code.len() as f64 / 1048576.0);
    for (kind, (n, at)) in kinds {
        println!("  {n:>9}  {kind}{}", if n <= 200 { format!("  at {}", at.iter().map(|a| format!("+{a:#x}")).collect::<Vec<_>>().join(" ")) } else { String::new() });
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (pid, base) = (a[1].parse().expect("a number"), usize::from_str_radix(a[2].trim_start_matches("0x"), 16).expect("an address"));
    // SAFETY: only the right to read.
    let process = unsafe { OpenProcess(PROCESS_VM_READ, 0, pid) };
    assert!(!process.is_null(), "no access");
    let mut parts: Vec<(usize, Vec<u8>, Vec<u8>)> = code(process, base).into_iter().map(|(rva, len)| (rva, vec![0; len], vec![0; len])).collect();
    let all = |at: usize, into: &mut [u8]| into.chunks_mut(1 << 20).enumerate().all(|(i, c)| read(process, at + (i << 20), c));
    let start = Instant::now();
    for (rva, then, _) in &mut parts {
        if !all(base + *rva, then) { println!("not read at +{rva:#x}"); return }
        kinds(*rva, then);
    }
    println!("watching from here on");
    let (mut looks, mut changes) = (0, 0);
    'title: loop {
        std::thread::sleep(Duration::from_millis(500));
        for (rva, then, now) in &mut parts {
            if !all(base + *rva, now) { break 'title }
            if then == now { continue }
            let mut i = 0;
            while i < now.len() {
                if then[i] == now[i] { i += 1; continue }
                // One change ends where eight bytes are alike again.
                let mut end = i + 1;
                let mut j = i + 1;
                while j < now.len() && j < end + 8 { if then[j] != now[j] { end = j + 1 } j += 1 }
                changes += 1;
                if changes <= 400 {
                    let hex = |b: &[u8]| b.iter().take(24).map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ");
                    println!("{:7.1} s  +{:#x}  {} bytes: {} -> {}", start.elapsed().as_secs_f64(), *rva + i, end - i, hex(&then[i..end]), hex(&now[i..end]));
                }
                i = end;
            }
            then.copy_from_slice(now);
        }
        looks += 1;
    }
    println!("{looks} looks in {:.0} s, {changes} changes", start.elapsed().as_secs_f64());
}

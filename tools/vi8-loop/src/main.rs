//! A few instructions of the title, read from memory while it runs: once the loop its workers spin in
//! (200 bytes, 0.0.13), now the two places of the crash at the jump to the city (run-rQ32Z9).
//! The user allowed these 300 bytes of code and nothing else (27 December 2026), so the places are fixed here.
//! vi8-loop [SECONDS to wait for the game]
use iced_x86::{Decoder, DecoderOptions, Formatter, Instruction, IntelFormatter};
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Threading::*;

/// First byte, length, and an address in it where an instruction begins (from the crash reports).
const PLACES: [(u64, usize, u64); 2] = [(0x158_1188, 180, 0x158_1200), (0x43_b728, 120, 0x43_b750)];

fn wide(s: &[u16]) -> String { String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]) }

/// The game's process and where its code lies, once it is loaded.
unsafe fn title() -> Option<(u32, u64)> {
    let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    let mut e: PROCESSENTRY32W = std::mem::zeroed();
    e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let (mut ok, mut pid) = (Process32FirstW(snap, &mut e), 0);
    while ok != 0 {
        if wide(&e.szExeFile).eq_ignore_ascii_case("vi8-runtime.exe") { pid = e.th32ProcessID; }
        ok = Process32NextW(snap, &mut e);
    }
    CloseHandle(snap);
    if pid == 0 { return None; }
    let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid);
    let mut m: MODULEENTRY32W = std::mem::zeroed();
    m.dwSize = size_of::<MODULEENTRY32W>() as u32;
    let (mut ok, mut base) = (Module32FirstW(snap, &mut m), 0u64);
    while ok != 0 {
        if wide(&m.szModule).starts_with("larp-image") { base = m.modBaseAddr as u64; }
        ok = Module32NextW(snap, &mut m);
    }
    CloseHandle(snap);
    (base != 0).then_some((pid, base))
}

fn main() {
    let wait: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let begun = std::time::Instant::now();
    unsafe {
        let (pid, base) = loop {
            if let Some(found) = title() { break found; }
            assert!(begun.elapsed().as_secs() < wait, "the title is not loaded");
            std::thread::sleep(std::time::Duration::from_millis(500));
        };
        // Its code is moved into large pages in the first seconds.
        std::thread::sleep(std::time::Duration::from_secs(if wait == 0 { 0 } else { 20 }));
        let p = OpenProcess(PROCESS_VM_READ, 0, pid);
        for (at, len, known) in PLACES {
            let (mut b, mut n) = (vec![0u8; len], 0);
            assert!(ReadProcessMemory(p, (base + at) as _, b.as_mut_ptr().cast(), len, &mut n) != 0 && n == len, "cannot read");
            println!("-- title+{at:#x}, {len} bytes");
            // Which start puts an instruction border on the known address: the bytes may begin inside one.
            let skip = (0..15).find(|s| {
                let mut d = Decoder::with_ip(64, &b[*s..], at + *s as u64, DecoderOptions::NONE);
                while d.can_decode() && d.ip() < known { if d.decode().is_invalid() { return false; } }
                d.ip() == known
            }).unwrap_or((known - at) as usize);
            let mut d = Decoder::with_ip(64, &b[skip..], at + skip as u64, DecoderOptions::NONE);
            let (mut f, mut i) = (IntelFormatter::new(), Instruction::default());
            while d.can_decode() {
                d.decode_out(&mut i);
                let mut s = String::new();
                f.format(&i, &mut s);
                let o = (i.ip() - at) as usize;
                let hex: String = b[o..(o + i.len()).min(len)].iter().map(|x| format!("{x:02x} ")).collect();
                println!("+{:#x}  {hex:<34}{s}", i.ip());
            }
        }
        CloseHandle(p);
    }
}

//! The instructions of the loop the title's workers spin in, read from memory while it runs.
//! The user allowed these 200 bytes of code and nothing else, so the place is fixed here.
//! vi8-loop
use iced_x86::{Decoder, DecoderOptions, Formatter, Instruction, IntelFormatter};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Threading::*;

/// First byte and length; the samples stood at +0x2426c0 and +0x2426cb.
const AT: u64 = 0x24_2680;
const LEN: usize = 200;
const KNOWN: u64 = 0x24_26c0;

fn wide(s: &[u16]) -> String { String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]) }

fn main() {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let (mut ok, mut pid) = (Process32FirstW(snap, &mut e), 0);
        while ok != 0 {
            if wide(&e.szExeFile).eq_ignore_ascii_case("vodka.exe") { pid = e.th32ProcessID; }
            ok = Process32NextW(snap, &mut e);
        }
        assert!(pid != 0, "vodka.exe does not run");
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid);
        let mut m: MODULEENTRY32W = std::mem::zeroed();
        m.dwSize = size_of::<MODULEENTRY32W>() as u32;
        let (mut ok, mut base) = (Module32FirstW(snap, &mut m), 0u64);
        while ok != 0 {
            if wide(&m.szModule).starts_with("larp-image") { base = m.modBaseAddr as u64; }
            ok = Module32NextW(snap, &mut m);
        }
        assert!(base != 0, "the title is not loaded yet");
        let p = OpenProcess(PROCESS_VM_READ, 0, pid);
        let (mut b, mut n) = ([0u8; LEN], 0);
        assert!(ReadProcessMemory(p, (base + AT) as _, b.as_mut_ptr().cast(), LEN, &mut n) != 0 && n == LEN, "cannot read");
        // Which start puts an instruction border on the known address: the bytes may begin inside one.
        let skip = (0..15).find(|s| {
            let mut d = Decoder::with_ip(64, &b[*s..], AT + *s as u64, DecoderOptions::NONE);
            while d.can_decode() && d.ip() < KNOWN { if d.decode().is_invalid() { return false; } }
            d.ip() == KNOWN
        }).unwrap_or((KNOWN - AT) as usize);
        let mut d = Decoder::with_ip(64, &b[skip..], AT + skip as u64, DecoderOptions::NONE);
        let (mut f, mut i) = (IntelFormatter::new(), Instruction::default());
        while d.can_decode() {
            d.decode_out(&mut i);
            let mut s = String::new();
            f.format(&i, &mut s);
            let at = (i.ip() - AT) as usize;
            let hex: String = b[at..(at + i.len()).min(LEN)].iter().map(|x| format!("{x:02x} ")).collect();
            println!("+{:#x}  {hex:<34}{s}", i.ip());
        }
    }
}

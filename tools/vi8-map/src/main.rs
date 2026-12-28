//! The layout of the running vi8-runtime.exe's address space: which allocations there are, how
//! large, committed, in memory, and in pages of which size. No byte of their content is read.
//! vi8-map [MIN_MB]
use std::collections::BTreeMap;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::ProcessStatus::*;
use windows_sys::Win32::System::Threading::*;

#[derive(Default)]
struct A { end: u64, parts: u32, commit: u64, resident: u64, large: u64, private: bool, image: bool, protect: BTreeMap<u32, u64> }

fn main() {
    let min: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(16);
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let (mut ok, mut pid) = (Process32FirstW(snap, &mut e), 0);
        while ok != 0 {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case("vi8-runtime.exe") { pid = e.th32ProcessID; }
            ok = Process32NextW(snap, &mut e);
        }
        assert!(pid != 0, "vi8-runtime.exe does not run");
        let p = OpenProcess(PROCESS_QUERY_INFORMATION, 0, pid);
        assert!(!p.is_null(), "cannot open the process");
        let mut all: BTreeMap<u64, A> = BTreeMap::new();
        let mut at = 0u64;
        let mut i: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
        while VirtualQueryEx(p, at as _, &mut i, size_of::<MEMORY_BASIC_INFORMATION>()) != 0 {
            at = i.BaseAddress as u64 + i.RegionSize as u64;
            if i.State == MEM_FREE { continue; }
            let a = all.entry(i.AllocationBase as u64).or_default();
            a.end = at;
            a.parts += 1;
            a.private = i.Type == MEM_PRIVATE;
            a.image = i.Type == MEM_IMAGE;
            if i.State != MEM_COMMIT { continue; }
            a.commit += i.RegionSize as u64;
            *a.protect.entry(i.Protect).or_default() += i.RegionSize as u64;
            // Which pages are in memory: one of sixteen is asked.
            let mut w: Vec<PSAPI_WORKING_SET_EX_INFORMATION> = (0..i.RegionSize as u64 / 65536)
                .map(|n| PSAPI_WORKING_SET_EX_INFORMATION { VirtualAddress: (i.BaseAddress as u64 + n * 65536) as _, ..std::mem::zeroed() }).collect();
            for part in w.chunks_mut(65536) {
                if K32QueryWorkingSetEx(p, part.as_mut_ptr().cast(), size_of_val(part) as u32) == 0 { continue; }
                for one in part {
                    let f = one.VirtualAttributes.Flags as u64;
                    if f & 1 != 0 { a.resident += 65536; }
                    if f & 1 != 0 && f >> 23 & 1 != 0 { a.large += 65536; }
                }
            }
        }
        let mb = |b: u64| b >> 20;
        let (mut c, mut r, mut l) = (0, 0, 0);
        for (base, a) in &all {
            c += a.commit; r += a.resident; l += a.large;
            if mb(a.end - base) < min { continue; }
            let prot: Vec<String> = a.protect.iter().map(|(k, v)| format!("{k:#x}:{}", mb(*v))).collect();
            println!("{base:#014x} span {:>7} commit {:>6} resident {:>6} large {:>5} MB parts {:>6} {} {}", mb(a.end - base), mb(a.commit), mb(a.resident),
                mb(a.large), a.parts, if a.image { "image" } else if a.private { "private" } else { "mapped" }, prot.join(" "));
        }
        println!("all: {} allocations, commit {} resident {} large {} MB", all.len(), mb(c), mb(r), mb(l));
    }
}

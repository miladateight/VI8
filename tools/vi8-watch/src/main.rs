//! Flight recorder for vi8-runtime.exe: every few milliseconds, which threads ran and for how long,
//! how idle the processor was, what was read from disk and which other programs ran.
//! Counters only: it stops no thread and reads none of the title's memory.
//! vi8-watch OUT.tsv [STEP_MS]      waits for vi8-runtime.exe, ends with it
//!
//! Lines: N tid prio start name          a thread
//!        T qpc idle_us read_kb other_ios faults ram_mb tid:us ...   one step
//!        F qpc ms                    the frame thread has not run for so long: every thread's state follows,
//!        S tid state wait prio | callers   (state 1 ready but without a processor, 2 running, 5 waiting; wait: the reason)
//!        O qpc name:us ...              other programs, about every 50 ms
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Media::timeBeginPeriod;
use windows_sys::Win32::System::Diagnostics::Debug::*;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows_sys::Win32::System::Memory::{MapViewOfFile, OpenFileMappingW};
use windows_sys::Win32::System::ProcessStatus::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::WindowsProgramming::{QueryIdleProcessorCycleTime, QueryProcessCycleTime, QueryThreadCycleTime};

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationThread(h: HANDLE, class: i32, out: *mut core::ffi::c_void, len: u32, got: *mut u32) -> i32;
    fn NtQuerySystemInformation(class: i32, out: *mut core::ffi::c_void, len: u32, got: *mut u32) -> i32;
}

fn wide(s: &[u16]) -> String { String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]) }

fn processes() -> Vec<(u32, String)> {
    let mut v = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 { v.push((e.th32ProcessID, wide(&e.szExeFile))); ok = Process32NextW(snap, &mut e); }
        CloseHandle(snap);
    }
    v
}

fn threads(pid: u32) -> Vec<(u32, i32)> {
    let mut v = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        let mut e: THREADENTRY32 = std::mem::zeroed();
        e.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut ok = Thread32First(snap, &mut e);
        while ok != 0 {
            if e.th32OwnerProcessID == pid { v.push((e.th32ThreadID, e.tpBasePri)); }
            ok = Thread32Next(snap, &mut e);
        }
        CloseHandle(snap);
    }
    v
}

unsafe fn describe(h: HANDLE, mods: &[(u64, u64, String)]) -> (String, String) {
    let mut p: *mut u16 = std::ptr::null_mut();
    let mut name = String::new();
    if GetThreadDescription(h, &mut p) >= 0 && !p.is_null() {
        let mut n = 0;
        while *p.add(n) != 0 { n += 1; }
        name = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        LocalFree(p.cast());
    }
    let mut at = 0u64;
    NtQueryInformationThread(h, 9, (&raw mut at).cast(), 8, std::ptr::null_mut()); // the start address
    let start = mods.iter().find(|m| at >= m.0 && at < m.0 + m.1)
        .map_or_else(|| format!("{at:#x}"), |m| format!("{}+{:#x}", m.2, at - m.0));
    (start.replace(' ', "_"), name.replace([' ', '\t', ':'], "_"))
}

fn modules(pid: u32) -> Vec<(u64, u64, String)> {
    let mut mods = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid);
        let mut e: MODULEENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<MODULEENTRY32W>() as u32;
        let mut ok = Module32FirstW(snap, &mut e);
        while ok != 0 { mods.push((e.modBaseAddr as u64, e.modBaseSize as u64, wide(&e.szModule))); ok = Module32NextW(snap, &mut e); }
        CloseHandle(snap);
    }
    mods
}

#[repr(C, align(16))]
struct Ctx(CONTEXT);

/// The stack as it was while the thread stood still: the walk happens after it runs again.
static SNAP: std::sync::Mutex<(u64, Vec<u8>)> = std::sync::Mutex::new((0, Vec::new()));

unsafe extern "system" fn from_snap(process: HANDLE, at: u64, out: *mut core::ffi::c_void, len: u32, got: *mut u32) -> i32 {
    let snap = SNAP.lock().unwrap();
    let (n, end) = (len as usize, snap.0 + snap.1.len() as u64);
    if at >= snap.0 && at + n as u64 <= end {
        std::ptr::copy_nonoverlapping(snap.1.as_ptr().add((at - snap.0) as usize), out.cast(), n);
        *got = len;
        return 1;
    }
    let mut read = 0;
    let ok = ReadProcessMemory(process, at as _, out, n, &mut read);
    *got = read as u32;
    ok
}

/// The callers of a thread that stood in a system call, by the unwind tables: up to 9.
unsafe fn walk(process: HANDLE, ctx: &Ctx, stack: Vec<u8>) -> [u64; 9] {
    let mut out = [0u64; 9];
    *SNAP.lock().unwrap() = (ctx.0.Rsp, stack);
    let mut c: Ctx = std::ptr::read(ctx);
    let mut frame: STACKFRAME64 = std::mem::zeroed();
    frame.AddrPC.Offset = c.0.Rip; frame.AddrPC.Mode = AddrModeFlat;
    frame.AddrStack.Offset = c.0.Rsp; frame.AddrStack.Mode = AddrModeFlat;
    frame.AddrFrame.Offset = c.0.Rbp; frame.AddrFrame.Mode = AddrModeFlat;
    let mut n = 0;
    let mut first = true;
    while n < out.len() && StackWalk64(0x8664, process, std::ptr::null_mut(), &mut frame, (&raw mut c.0).cast(), Some(from_snap),
        Some(SymFunctionTableAccess64), Some(SymGetModuleBase64), None) != 0 && frame.AddrPC.Offset != 0 {
        if !std::mem::take(&mut first) { out[n] = frame.AddrPC.Offset; n += 1; }
    }
    out
}

unsafe fn name_of(process: HANDLE, ip: u64) -> String {
    #[repr(C)] struct S { i: SYMBOL_INFO, n: [u8; 1024] }
    let mut s: S = std::mem::zeroed();
    s.i.SizeOfStruct = size_of::<SYMBOL_INFO>() as u32; s.i.MaxNameLen = 1000;
    let mut d = 0u64;
    let mut m: IMAGEHLP_MODULE64 = std::mem::zeroed();
    m.SizeOfStruct = size_of::<IMAGEHLP_MODULE64>() as u32;
    let known = SymGetModuleInfo64(process, ip, &mut m) != 0;
    let module = if known { m.ModuleName.iter().take_while(|c| **c != 0).map(|c| *c as u8 as char).collect::<String>() } else { "?".into() };
    if module.starts_with("larp-image") || !known { return format!("title+{:#x}", ip.wrapping_sub(m.BaseOfImage)); }
    if SymFromAddr(process, ip, &mut d, &mut s.i) == 0 { return format!("{module}+{:#x}", ip.wrapping_sub(m.BaseOfImage)); }
    let name = String::from_utf8_lossy(std::slice::from_raw_parts(s.i.Name.as_ptr().cast::<u8>(), s.i.NameLen as usize)).trim_end_matches('\0').replace([' ', '|'], "_");
    format!("{module}!{}", name.chars().take(90).collect::<String>())
}

/// State, wait reason and current priority of each thread of `pid`, as the scheduler has them.
unsafe fn states(pid: u32, buffer: &mut Vec<u64>) -> HashMap<u32, (u32, u32, i32)> {
    let mut out = HashMap::new();
    let mut got = 0;
    while NtQuerySystemInformation(5, buffer.as_mut_ptr().cast(), (buffer.len() * 8) as u32, &mut got) == 0xC000_0004u32 as i32 {
        buffer.resize(got as usize / 8 + 8192, 0);
    }
    let base = buffer.as_ptr().cast::<u8>();
    let mut at = 0usize;
    loop {
        // SYSTEM_PROCESS_INFORMATION: next, threads, ..., the id at 0x50; the threads behind 0x100, 0x50 each.
        let e = base.add(at);
        let next = e.cast::<u32>().read() as usize;
        if e.add(0x50).cast::<u64>().read() as u32 == pid {
            for i in 0..e.add(4).cast::<u32>().read() as usize {
                let t = e.add(0x100 + i * 0x50);
                out.insert(t.add(0x30).cast::<u64>().read() as u32,
                    (t.add(0x44).cast::<u32>().read(), t.add(0x48).cast::<u32>().read(), t.add(0x38).cast::<i32>().read()));
            }
        }
        if next == 0 { return out; }
        at += next;
    }
}

/// Where each thread stands now, in one go of a few tens of milliseconds.
unsafe fn freeze(process: HANDLE, pid: u32, ids: &[u32], buffer: &mut Vec<u64>, out: &mut impl std::io::Write) {
    let states = states(pid, buffer);
    let mut found = Vec::new();
    for &id in ids {
        let h = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT, 0, id);
        if h.is_null() { continue; }
        if SuspendThread(h) != u32::MAX {
            let mut ctx: Ctx = std::mem::zeroed();
            ctx.0.ContextFlags = 0x10000b;
            let ok = GetThreadContext(h, &mut ctx.0) != 0;
            let mut stack = vec![0u8; 8192];
            let mut n = 0;
            if ok && ReadProcessMemory(process, ctx.0.Rsp as _, stack.as_mut_ptr().cast(), stack.len(), &mut n) == 0 { stack.clear(); }
            ResumeThread(h);
            if ok { found.push((id, ctx, stack)); }
        }
        CloseHandle(h);
    }
    for (id, ctx, stack) in found {
        let (state, wait, prio) = states.get(&id).copied().unwrap_or((99, 99, 0));
        let chain = walk(process, &ctx, stack);
        let names: Vec<String> = std::iter::once(ctx.0.Rip).chain(chain).filter(|a| *a != 0).map(|a| name_of(process, a)).collect();
        writeln!(out, "S {id} {state} {wait} {prio} | {}", names.join(" < ")).unwrap();
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let step = Duration::from_millis(a.get(2).map_or(10, |s| s.parse().unwrap()));
    let mut out = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&a[1]).unwrap());
    let give_up = Instant::now();
    let pid = loop {
        if let Some(p) = processes().into_iter().find(|p| p.1.eq_ignore_ascii_case(a.get(4).map_or("vi8-runtime.exe", |s| s.as_str()))) { break p.0; }
        if give_up.elapsed().as_secs() > 1800 { return println!("vi8-runtime.exe never came"); }
        std::thread::sleep(Duration::from_millis(500));
    };
    unsafe {
        timeBeginPeriod(1);
        SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS);
        let game = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
        assert!(!game.is_null(), "cannot open the process");
        let (mut hz, mut q0) = (0i64, 0i64);
        QueryPerformanceFrequency(&mut hz);
        QueryPerformanceCounter(&mut q0);
        let t0 = std::arch::x86_64::_rdtsc();
        std::thread::sleep(Duration::from_millis(400));
        let mut q1 = 0i64;
        QueryPerformanceCounter(&mut q1);
        let per_us = (std::arch::x86_64::_rdtsc() - t0) as f64 / ((q1 - q0) as f64 * 1e6 / hz as f64);
        writeln!(out, "H qpc_hz={hz} tsc_per_us={per_us:.1} pid={pid}").unwrap();
        // Symbols: OUT.tsv STEP PDB_DIR
        if let Some(dir) = a.get(3) {
            SymSetOptions(SYMOPT_UNDNAME | SYMOPT_DEFERRED_LOADS | SYMOPT_FAIL_CRITICAL_ERRORS);
            let path = std::ffi::CString::new(dir.as_str()).unwrap();
            SymInitialize(game, path.as_ptr().cast(), 1);
        }
        // The game says when it handed over each picture (`mark_present`).
        let mut present: *const i64 = std::ptr::null();
        let mut seen_present = 0i64;
        let (mut ran, mut frames, mut dumped, mut dumps) = (Instant::now(), 0u32, Instant::now(), 0u32);
        let mut buffer = vec![0u64; 1 << 18];
        let mut warm = false;
        let mut ts: HashMap<u32, (HANDLE, u64)> = HashMap::new();
        let mut others: HashMap<u32, (HANDLE, String, u64)> = HashMap::new();
        let mut mods = modules(pid);
        let (mut listed, mut seen, mut other_at) = (None::<Instant>, None::<Instant>, Instant::now());
        let mut idle0 = 0u64;
        let mut io0: IO_COUNTERS = std::mem::zeroed();
        let mut faults0 = 0u32;
        let mut line = String::new();
        let me = GetCurrentProcessId();
        loop {
            if listed.is_none_or(|t| t.elapsed().as_millis() >= 5000) {
                for (id, prio) in threads(pid) {
                    if ts.contains_key(&id) { continue; }
                    let h = OpenThread(THREAD_QUERY_INFORMATION, 0, id);
                    if h.is_null() { continue; }
                    let (mut start, mut name) = describe(h, &mods);
                    if start.starts_with("0x") { mods = modules(pid); (start, name) = describe(h, &mods); }
                    let mut c = 0;
                    QueryThreadCycleTime(h, &mut c);
                    writeln!(out, "N {id} {prio} {start} {name}").unwrap();
                    ts.insert(id, (h, c));
                }
                listed = Some(Instant::now());
                let mut code = 0;
                if GetExitCodeProcess(game, &mut code) == 0 || code != STILL_ACTIVE as u32 { break; }
            }
            if seen.is_none_or(|t| t.elapsed().as_secs() >= 30) {
                for (id, name) in processes() {
                    if id == pid || id == 0 || others.contains_key(&id) { continue; }
                    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
                    if h.is_null() { continue; }
                    let mut c = 0;
                    QueryProcessCycleTime(h, &mut c);
                    others.insert(id, (h, if id == me { "vi8-watch".into() } else { name.replace([' ', ':'], "_") }, c));
                }
                seen = Some(Instant::now());
            }
            let begun = Instant::now();
            let mut q = 0i64;
            QueryPerformanceCounter(&mut q);
            let mut idles = [0u64; 64];
            let mut bytes = size_of_val(&idles) as u32;
            QueryIdleProcessorCycleTime(&mut bytes, idles.as_mut_ptr());
            let idle: u64 = idles[..bytes as usize / 8].iter().sum();
            let mut io: IO_COUNTERS = std::mem::zeroed();
            GetProcessIoCounters(game, &mut io);
            let mut mem: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            GetProcessMemoryInfo(game, &mut mem, size_of::<PROCESS_MEMORY_COUNTERS>() as u32);
            line.clear();
            write!(line, "T {q} {:.0} {} {} {} {}", idle.wrapping_sub(idle0) as f64 / per_us,
                io.ReadTransferCount.wrapping_sub(io0.ReadTransferCount) >> 10, io.OtherOperationCount.wrapping_sub(io0.OtherOperationCount),
                mem.PageFaultCount.wrapping_sub(faults0), mem.WorkingSetSize >> 20).unwrap();
            (idle0, io0, faults0) = (idle, io, mem.PageFaultCount);
            for (id, (h, last)) in ts.iter_mut() {
                let mut c = 0;
                if QueryThreadCycleTime(*h, &mut c) != 0 && c != *last {
                    let us = (c - *last) as f64 / per_us;
                    *last = c;
                    if us >= 20.0 { write!(line, " {id}:{us:.0}").unwrap(); }
                }
            }
            writeln!(out, "{line}").unwrap();
            if other_at.elapsed().as_millis() >= 50 {
                other_at = Instant::now();
                line.clear();
                write!(line, "O {q}").unwrap();
                for (h, name, last) in others.values_mut() {
                    let mut c = 0;
                    if QueryProcessCycleTime(*h, &mut c) != 0 && c > *last {
                        let us = (c - *last) as f64 / per_us;
                        *last = c;
                        if us >= 200.0 { write!(line, " {name}:{us:.0}").unwrap(); }
                    }
                }
                writeln!(out, "{line}").unwrap();
            }
            if a.len() > 3 && frames > 200 && !warm {
                // Loads the symbols ahead of the first freeze.
                warm = true;
                SymRefreshModuleList(game);
                let mut none = std::io::sink();
                let ids: Vec<u32> = ts.keys().copied().take(6).collect();
                freeze(game, pid, &ids, &mut buffer, &mut none);
            }
            if a.len() > 4 {
                // A trial: one look at the named process.
                SymRefreshModuleList(game);
                let ids: Vec<u32> = ts.keys().copied().collect();
                let began = Instant::now();
                freeze(game, pid, &ids, &mut buffer, &mut out);
                println!("{} threads in {:?}", ids.len(), began.elapsed());
                break;
            }
            if present.is_null() {
                let name: Vec<u16> = "Local\\vi8-present\0".encode_utf16().collect();
                let map = OpenFileMappingW(4, 0, name.as_ptr());
                if !map.is_null() { present = MapViewOfFile(map, 4, 0, 0, 8).Value.cast(); }
            } else {
                let at = present.read_volatile();
                if at != seen_present {
                    if ran.elapsed().as_millis() > 1000 { frames = 0; }
                    (seen_present, ran) = (at, Instant::now());
                    frames += 1;
                }
            }
            let mut now = 0i64;
            QueryPerformanceCounter(&mut now);
            // (From the picture itself, not from when this thread saw it.)
            let silent = if seen_present == 0 { 0 } else { ((now - seen_present) * 1000 / hz).max(0) as u128 };
            if warm && frames > 60 && (130..2500).contains(&silent) && dumped.elapsed().as_millis() > 90 && dumps < 120 {
                writeln!(out, "F {q} {silent}").unwrap();
                let ids: Vec<u32> = ts.keys().copied().collect();
                freeze(game, pid, &ids, &mut buffer, &mut out);
                (dumped, dumps) = (Instant::now(), dumps + 1);
            }
            std::thread::sleep(step.saturating_sub(begun.elapsed()));
        }
        out.flush().unwrap();
        println!("done");
    }
}

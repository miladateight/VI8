//! Waits for a frozen picture of vi8-runtime.exe and then looks at everything at once:
//! every thread of the game with its callers, what every program of the PC used
//! meanwhile, and the time the processors spent in interrupts. Between freezes it
//! reads one shared word (`mark_present` in the game) and little else, so that it
//! neither costs frames nor keeps the PC awake as the denser recorder does.
//!
//! vi8-freeze OUT.txt PDB_DIR [LATE_MS [all]]
#![allow(unused_imports, dead_code)]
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


/// Processor time of each program so far, in 100 ns, by id: name, kernel, user.
unsafe fn programs(buffer: &mut Vec<u64>) -> HashMap<u32, (String, u64, u64)> {
    let mut out = HashMap::new();
    let mut got = 0;
    while NtQuerySystemInformation(5, buffer.as_mut_ptr().cast(), (buffer.len() * 8) as u32, &mut got) == 0xC000_0004u32 as i32 {
        buffer.resize(got as usize / 8 + 8192, 0);
    }
    let base = buffer.as_ptr().cast::<u8>();
    let mut at = 0usize;
    loop {
        let e = base.add(at);
        let next = e.cast::<u32>().read() as usize;
        let (len, name) = (e.add(0x38).cast::<u16>().read() as usize / 2, e.add(0x40).cast::<*const u16>().read());
        let name = if name.is_null() { "Idle".into() } else { String::from_utf16_lossy(std::slice::from_raw_parts(name, len)) };
        out.insert(e.add(0x50).cast::<u64>().read() as u32, (name, e.add(0x30).cast::<u64>().read(), e.add(0x28).cast::<u64>().read()));
        if next == 0 { return out; }
        at += next;
    }
}

/// Of all processors together, in 100 ns: idle, in deferred calls, in interrupts; and how many interrupts.
unsafe fn processors() -> [u64; 4] {
    // SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION: idle, kernel, user, dpc, interrupt, count.
    let mut p = [[0u64; 6]; 64];
    let mut got = 0;
    NtQuerySystemInformation(8, p.as_mut_ptr().cast(), size_of_val(&p) as u32, &mut got);
    let mut sum = [0u64; 4];
    for one in &p[..got as usize / 48] {
        sum[0] += one[0]; sum[1] += one[3]; sum[2] += one[4]; sum[3] += one[5] & 0xffff_ffff;
    }
    sum
}

/// Each thread in turn, and how long it took to stop: one that is deep in a call of the
/// system stops only as the call ends, so the slow one is the one the others wait for.
unsafe fn look(process: HANDLE, held: &HashMap<u32, (HANDLE, String)>, out: &mut impl std::io::Write) {
    let mut found = Vec::new();
    let began = Instant::now();
    for (id, (h, name)) in held {
        let mut cycles = 0;
        QueryThreadCycleTime(*h, &mut cycles);
        let t = Instant::now();
        if SuspendThread(*h) == u32::MAX { continue; }
        let mut ctx: Ctx = std::mem::zeroed();
        ctx.0.ContextFlags = 0x10000b;
        let ok = GetThreadContext(*h, &mut ctx.0) != 0;
        let stopped = t.elapsed().as_micros();
        let mut stack = vec![0u8; 8192];
        let mut n = 0;
        if ok && ReadProcessMemory(process, ctx.0.Rsp as _, stack.as_mut_ptr().cast(), stack.len(), &mut n) == 0 { stack.clear(); }
        let read = t.elapsed().as_micros() - stopped;
        ResumeThread(*h);
        if ok { found.push((*id, name, stopped, read, t.duration_since(began).as_millis(), cycles, ctx, stack)); }
    }
    writeln!(out, "L all threads in {} ms", began.elapsed().as_millis()).unwrap();
    found.sort_by_key(|f| std::cmp::Reverse(f.2 + f.3));
    for (i, (id, name, stopped, read, at, cycles, ctx, stack)) in found.into_iter().enumerate() {
        let chain = walk(process, &ctx, stack);
        let names: Vec<String> = std::iter::once(ctx.0.Rip).chain(chain).filter(|a| *a != 0).map(|a| name_of(process, a)).collect();
        writeln!(out, "S{} {id} {name} stop {stopped} us, stack {read} us, at +{at} ms, cycles {cycles} | {}", if i < 12 { "*" } else { "" }, names.join(" < ")).unwrap();
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let late: i64 = a.get(3).map_or(120, |s| s.parse().unwrap());
    let mut out = std::io::BufWriter::new(std::fs::File::create(&a[1]).unwrap());
    let name: Vec<u16> = "Local\\vi8-present\0".encode_utf16().collect();
    unsafe {
        let give_up = Instant::now();
        let map = loop {
            let map = OpenFileMappingW(4, 0, name.as_ptr());
            if !map.is_null() { break map; }
            if give_up.elapsed().as_secs() > 1800 { return println!("no picture came"); }
            std::thread::sleep(Duration::from_secs(1));
        };
        let present: *const i64 = MapViewOfFile(map, 4, 0, 0, 8).Value.cast();
        CloseHandle(map);
        let pid = processes().into_iter().find(|p| p.1.eq_ignore_ascii_case("vi8-runtime.exe")).expect("the game").0;
        let game = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
        assert!(!game.is_null());
        SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS);
        SymSetOptions(SYMOPT_UNDNAME | SYMOPT_DEFERRED_LOADS | SYMOPT_FAIL_CRITICAL_ERRORS);
        let path = std::ffi::CString::new(a[2].as_str()).unwrap();
        SymInitialize(game, path.as_ptr().cast(), 1);
        let mut hz = 0i64;
        QueryPerformanceFrequency(&mut hz);
        let mut buffer = vec![0u64; 1 << 18];
        let (mut last, mut row, mut warm) = (0i64, 0u32, false);
        let mut based = Instant::now();
        // Opened ahead: opening asks the process.
        let mut held: HashMap<u32, (HANDLE, String)> = HashMap::new();
        let (mut said, mut looks) = (0i64, 0u32);
        let mut woke = Instant::now();
        let mut code = 0;
        loop {
            std::thread::sleep(Duration::from_millis(16));
            let slept = woke.elapsed().as_millis();
            woke = Instant::now();
            let at = present.read_volatile();
            let mut now = 0i64;
            QueryPerformanceCounter(&mut now);
            if slept > 100 { writeln!(out, "G {now} this program itself did not run for {slept} ms").unwrap(); }
            if at != last {
                let gap = (at - last) * 1000 / hz;
                if row > 60 && gap >= late { writeln!(out, "E {at} the picture came after {gap} ms").unwrap(); out.flush().unwrap(); looks = 0; }
                row = if gap > 1500 { 0 } else { row + 1 };
                last = at;
            }
            let silent = (now - last) * 1000 / hz;
            if row > 60 && silent >= late && silent < 2500 && looks < 3 && (now - said) * 1000 / hz > 60 {
                writeln!(out, "F {now} {silent}").unwrap();
                // First those that run, by their cycles: stopping a thread that wants a processor
                // and gets none takes until it has one, and by then the freeze is over.
                for round in 0..6 {
                    let c0: HashMap<u32, u64> = held.iter().map(|(id, (h, _))| { let mut c = 0; QueryThreadCycleTime(*h, &mut c); (*id, c) }).collect();
                    let t = Instant::now();
                    std::thread::sleep(Duration::from_millis(4));
                    let mut used: Vec<(u64, u32)> = held.iter().map(|(id, (h, _))| { let mut c = 0; QueryThreadCycleTime(*h, &mut c); (c.saturating_sub(c0[id]), *id) }).filter(|u| u.0 > 300_000).collect();
                    let took = t.elapsed().as_micros() as u64;
                    used.sort_by_key(|u| std::cmp::Reverse(u.0));
                    writeln!(out, "R {round} over {took} us").unwrap();
                    // Those that could run and have no processor: the owner of what the others spin on is one of them.
                    let mut ready: Vec<_> = states(pid, &mut buffer).into_iter().filter(|(_, s)| matches!(s.0, 1 | 3 | 7)).collect();
                    ready.sort_by_key(|(_, s)| std::cmp::Reverse(s.2));
                    for (id, (_, _, prio)) in ready {
                        let (base, name) = held.get(&id).map_or((99, ""), |(h, name)| (GetThreadPriority(*h), name.as_str()));
                        writeln!(out, "Q {id} {name} now {prio} base {base:+} used {}", used.iter().find(|u| u.1 == id).map_or(0, |u| u.0)).unwrap();
                    }
                    let mut seen = Vec::new();
                    for (c, id) in used.iter().take(9) {
                        let (h, name) = &held[id];
                        if SuspendThread(*h) == u32::MAX { continue; }
                        let mut ctx: Ctx = std::mem::zeroed();
                        ctx.0.ContextFlags = 0x10000b;
                        let ok = GetThreadContext(*h, &mut ctx.0) != 0;
                        let mut stack = vec![0u8; 8192];
                        let mut n = 0;
                        if ok && ReadProcessMemory(game, ctx.0.Rsp as _, stack.as_mut_ptr().cast(), stack.len(), &mut n) == 0 { stack.clear(); }
                        ResumeThread(*h);
                        if ok { seen.push((*c, *id, name, GetThreadPriority(*h), ctx, stack)); }
                    }
                    for (c, id, name, prio, ctx, stack) in seen {
                        let chain = walk(game, &ctx, stack);
                        let names: Vec<String> = std::iter::once(ctx.0.Rip).chain(chain).filter(|a| *a != 0).map(|a| name_of(game, a)).collect();
                        writeln!(out, "W {id} {name} prio {prio} {:.0} % | {}", c as f64 / 30.0 / took as f64, names.join(" < ")).unwrap();
                    }
                    if present.read_volatile() != last { break; }
                }
                // It stops every thread once, which makes the freeze longer: only when asked for.
                if a.len() > 4 { look(game, &held, &mut out); }
                out.flush().unwrap();
                looks += 1;
                QueryPerformanceCounter(&mut said);
            }
            if based.elapsed().as_millis() >= if held.is_empty() { 1000 } else { 15_000 } && silent < 60 {
                based = Instant::now();
                for (id, _) in threads(pid) {
                    if held.contains_key(&id) { continue; }
                    let h = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION, 0, id);
                    if !h.is_null() { let (_, name) = describe(h, &[]); held.insert(id, (h, name)); }
                }
                if GetExitCodeProcess(game, &mut code) == 0 || code != STILL_ACTIVE as u32 { break; }
                if !warm && row > 200 {
                    warm = true;
                    SymRefreshModuleList(game);
                    let ids: Vec<u32> = threads(pid).into_iter().map(|t| t.0).take(8).collect();
                    freeze(game, pid, &ids, &mut buffer, &mut std::io::sink());
                }
            }
            if silent > 3000 && (GetExitCodeProcess(game, &mut code) == 0 || code != STILL_ACTIVE as u32) { break; }
        }
        println!("done");
    }
}

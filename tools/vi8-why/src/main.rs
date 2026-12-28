//! Why the threads of one name do not run: how often each is on a processor, ready but
//! without one (and what holds the processors then), or waiting, and behind which call.
//! Reads the scheduler's states and return addresses, no content.
//! vi8-why PDB_DIR SECONDS THREAD_NAME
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

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (dir, secs, want) = (&a[1], a[2].parse::<u64>().unwrap(), &a[3]);
    let pid = processes().into_iter().find(|p| p.1.eq_ignore_ascii_case("vi8-runtime.exe")).expect("the game does not run").0;
    unsafe {
        timeBeginPeriod(1);
        SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS);
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let process = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
        let mods = modules(pid);
        let mut names: HashMap<u32, String> = HashMap::new();
        let mut hands: Vec<(u32, HANDLE)> = Vec::new();
        for (id, _) in threads(pid) {
            let h = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION, 0, id);
            if h.is_null() { continue; }
            let (start, name) = describe(h, &mods);
            let name = if name.is_empty() { start } else { name };
            if name.starts_with(want.as_str()) { hands.push((id, h)); } else { CloseHandle(h); }
            names.insert(id, name);
        }
        println!("{} threads named {want} of {}", hands.len(), names.len());
        if hands.is_empty() { let mut v: Vec<_> = names.values().collect(); v.sort(); v.dedup(); println!("{v:?}"); return; }
        SymSetOptions(SYMOPT_UNDNAME | SYMOPT_DEFERRED_LOADS);
        let path = std::ffi::CString::new(dir.as_str()).unwrap();
        SymInitialize(process, path.as_ptr().cast(), 1);
        let mut buffer = vec![0u64; 1 << 17];
        let (mut kinds, mut on, mut waits): (HashMap<String, u32>, HashMap<String, u32>, Vec<(u32, Ctx, Vec<u8>)>) = Default::default();
        let (mut n, mut readies) = (0u32, 0u32);
        let begin = Instant::now();
        while begin.elapsed().as_secs() < secs {
            let s = states(pid, &mut buffer);
            for (id, h) in &hands {
                let Some(&(state, why, prio)) = s.get(id) else { continue };
                n += 1;
                let kind = match state { 2 => "running", 1 | 3 | 7 => "ready, no processor", 5 => "waiting", _ => "other" };
                *kinds.entry(format!("{kind} at {prio}")).or_default() += 1;
                if matches!(state, 1 | 3 | 7) {
                    readies += 1;
                    for (other, o) in &s {
                        if o.0 == 2 { *on.entry(format!("{} at {}", names.get(other).map_or("?", |x| x), o.2)).or_default() += 1; }
                    }
                }
                if state == 5 && waits.len() < 20_000 {
                    if SuspendThread(*h) == u32::MAX { continue; }
                    let mut ctx: Ctx = std::mem::zeroed();
                    ctx.0.ContextFlags = 0x10000b;
                    let ok = GetThreadContext(*h, &mut ctx.0) != 0;
                    let mut stack = vec![0u8; 6144];
                    let mut got = 0;
                    if ok && ReadProcessMemory(process, ctx.0.Rsp as _, stack.as_mut_ptr().cast(), stack.len(), &mut got) == 0 { stack.clear(); }
                    ResumeThread(*h);
                    if ok { waits.push((why, ctx, stack)); }
                }
            }
            std::thread::sleep(Duration::from_micros(900));
        }
        let mut show = |title: &str, m: HashMap<String, u32>, of: u32| {
            println!("## {title}");
            let mut v: Vec<_> = m.into_iter().collect();
            v.sort_by_key(|x| std::cmp::Reverse(x.1));
            for (k, c) in v.into_iter().take(30) { println!("  {:5.1}%  {k}", f64::from(c) * 100.0 / f64::from(of.max(1))); }
        };
        show("states, of all looks", kinds, n);
        show("on the processors while one of them was ready (100% = one processor)", on, readies);
        let mut behind: HashMap<String, u32> = HashMap::new();
        for (why, ctx, stack) in waits {
            let chain = walk(process, &ctx, stack);
            let names: Vec<String> = std::iter::once(ctx.0.Rip).chain(chain).filter(|a| *a != 0).map(|a| name_of(process, a)).take(9).collect();
            *behind.entry(format!("[{why}] {}", names.join(" < "))).or_default() += 1;
        }
        show("waiting behind, of all looks", behind, n);
    }
}

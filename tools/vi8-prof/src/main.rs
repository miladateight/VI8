//! Sampling CPU profiler for vi8-runtime.exe: which threads and functions use the processor.
//! Reads instruction pointers and cycle counts only, never the title's memory.
//! vi8-prof PDB_DIR SECONDS OUT.txt [PROCESS]
use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Media::timeBeginPeriod;
use windows_sys::Win32::System::Diagnostics::Debug::*;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::WindowsProgramming::QueryThreadCycleTime;

#[repr(C, align(16))]
struct Ctx(CONTEXT);

struct T { h: HANDLE, name: String, last: u64, total: u64, first: u64, hits: HashMap<u64, u64>, calls: HashMap<(u64, [u64; 3]), u64>, samples: u64, back: HashMap<(u64, u64), u64>, kernel: u64, active: bool, prio: i32 }

fn wide(s: &[u16]) -> String { String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]) }

fn find(name: &str) -> Option<u32> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e);
        let mut found = None;
        while ok != 0 {
            if wide(&e.szExeFile).eq_ignore_ascii_case(name) { found = Some(e.th32ProcessID); }
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
        found
    }
}

fn threads(pid: u32) -> Vec<u32> {
    let mut v = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        let mut e: THREADENTRY32 = std::mem::zeroed();
        e.dwSize = size_of::<THREADENTRY32>() as u32;
        let mut ok = Thread32First(snap, &mut e);
        while ok != 0 {
            if e.th32OwnerProcessID == pid { v.push(e.th32ThreadID); }
            ok = Thread32Next(snap, &mut e);
        }
        CloseHandle(snap);
    }
    v
}

fn open(id: u32) -> Option<T> {
    unsafe {
        let h = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION, 0, id);
        if h.is_null() { return None; }
        let mut p: *mut u16 = std::ptr::null_mut();
        let mut name = String::new();
        if GetThreadDescription(h, &mut p) >= 0 && !p.is_null() {
            let mut n = 0;
            while *p.add(n) != 0 { n += 1; }
            name = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            LocalFree(p.cast());
        }
        let mut c = 0;
        QueryThreadCycleTime(h, &mut c);
        Some(T { h, name, last: c, total: 0, first: c, hits: HashMap::new(), calls: HashMap::new(), samples: 0, back: HashMap::new(), kernel: 0, active: true, prio: GetThreadPriority(h) })
    }
}

unsafe fn name_at(process: HANDLE, ip: u64) -> String {
    #[repr(C)] struct S { i: SYMBOL_INFO, n: [u8; 1024] }
    let mut s: S = std::mem::zeroed();
    s.i.SizeOfStruct = size_of::<SYMBOL_INFO>() as u32; s.i.MaxNameLen = 1000;
    let mut d = 0u64;
    if SymFromAddr(process, ip, &mut d, &mut s.i) == 0 { return String::new(); }
    String::from_utf8_lossy(std::slice::from_raw_parts(s.i.Name.as_ptr().cast::<u8>(), s.i.NameLen as usize)).into_owned()
}

/// A sample of a thread that sleeps: it uses no cycles there.
fn waits(r: &(String, String, bool)) -> bool {
    r.2 && ["Wait", "Delay", "RemoveIo", "Yield", "GetMessage", "ReplyPort", "SignalAnd"].iter().any(|w| r.0.contains(w))
}

fn image(pid: u32, name: &str) -> (u64, u64) {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid);
        let mut e: MODULEENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<MODULEENTRY32W>() as u32;
        let mut ok = Module32FirstW(snap, &mut e);
        while ok != 0 {
            if wide(&e.szModule).eq_ignore_ascii_case(name) { return (e.modBaseAddr as u64, e.modBaseAddr as u64 + e.modBaseSize as u64); }
            ok = Module32NextW(snap, &mut e);
        }
    }
    (0, 0)
}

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

/// The callers of a thread that stood in a system call, by the unwind tables: up to 7.
unsafe fn walk(process: HANDLE, ctx: &Ctx, stack: Vec<u8>) -> [u64; 7] {
    let mut out = [0u64; 7];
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

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (dir, secs, out) = (&a[1], a[2].parse::<u64>().unwrap(), &a[3]);
    let exe = a.get(4).map_or("vi8-runtime.exe", |s| s.as_str());
    let pid = find(exe).expect("process not found");
    unsafe {
        timeBeginPeriod(1);
        SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS);
        let process = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
        assert!(!process.is_null(), "cannot open the process");
        // (Taken now: at the end the game may be gone.)
        let mut mods: Vec<(u64, u64, String)> = Vec::new();
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid);
        let mut e: MODULEENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<MODULEENTRY32W>() as u32;
        let mut ok = Module32FirstW(snap, &mut e);
        while ok != 0 { mods.push((e.modBaseAddr as u64, e.modBaseSize as u64, wide(&e.szModule))); ok = Module32NextW(snap, &mut e); }
        let mut ts: HashMap<u32, T> = HashMap::new();
        // vi8-runtime.exe and the runtime below it: samples below it also name who called, from the return addresses on the stack.
        let (lo, hi) = image(pid, exe);
        SymSetOptions(SYMOPT_LOAD_LINES | SYMOPT_UNDNAME | SYMOPT_DEFERRED_LOADS);
        let path = std::ffi::CString::new(dir.as_str()).unwrap();
        SymInitialize(process, path.as_ptr().cast(), 1);
        let mut walks: HashMap<(u64, [u64; 7]), f64> = HashMap::new();
        let mut walked: HashMap<u32, Vec<(u64, [u64; 7])>> = HashMap::new();
        let start = Instant::now();
        let (mut started_calls, mut quiet) = (std::collections::HashSet::new(), std::collections::HashSet::new());
        let mut listed = Instant::now() - Duration::from_secs(9);
        let mut busy = Instant::now();
        let mut rounds = 0u64;
        let mut tsc0 = std::arch::x86_64::_rdtsc();
        let began_tsc = tsc0;
        while start.elapsed().as_secs() < secs {
            if listed.elapsed().as_secs() >= 5 {
                for id in threads(pid) { if !ts.contains_key(&id) { if let Some(t) = open(id) { ts.insert(id, t); } } }
                listed = Instant::now();
            }
            if busy.elapsed().as_millis() >= 250 {
                let now = std::arch::x86_64::_rdtsc();
                for t in ts.values_mut() {
                    let mut c = 0;
                    if QueryThreadCycleTime(t.h, &mut c) != 0 {
                        t.active = c - t.last > (now - tsc0) / 200;
                        t.total = c - t.first;
                        t.last = c;
                    } else { t.active = false; }
                }
                tsc0 = now;
                busy = Instant::now();
            }
            for (id, t) in ts.iter_mut().filter(|(_, t)| t.active) {
                let mut c0 = 0; let mut c1 = 0;
                // Only a thread on a processor gains cycles. One that is ready but has none would count
                // where it stood, and most stand behind the call that woke another (`SetEvent`).
                let mut before = 0;
                QueryThreadCycleTime(t.h, &mut before);
                QueryThreadCycleTime(t.h, &mut c0);
                if c0 == before { continue; }
                if SuspendThread(t.h) == u32::MAX { t.active = false; continue; }
                let mut ctx: Ctx = std::mem::zeroed();
                ctx.0.ContextFlags = 0x100001; // CONTROL, AMD64
                let ok = GetThreadContext(t.h, &mut ctx.0);
                QueryThreadCycleTime(t.h, &mut c1);
                let mut chain = [0u64; 3];
                if ok != 0 && !(ctx.0.Rip >= lo && ctx.0.Rip < hi) {
                    let mut st = [0u64; 512]; let mut n = 0;
                    ReadProcessMemory(process, ctx.0.Rsp as _, st.as_mut_ptr().cast(), 4096, &mut n);
                    let mut k = 0;
                    for v in &st[..n / 8] { if *v >= lo && *v < hi { chain[k] = *v; k += 1; if k == 3 { break; } } }
                }
                // In our own code: the word on top of the stack, the caller where a function has no frame.
                if ok != 0 && ctx.0.Rip >= lo && ctx.0.Rip < hi {
                    let (mut top, mut n) = (0u64, 0);
                    ReadProcessMemory(process, ctx.0.Rsp as _, (&raw mut top).cast(), 8, &mut n);
                    if top >= lo && top < hi { *t.back.entry((ctx.0.Rip, top)).or_default() += 1; }
                }
                // A system call stands right behind its instruction.
                let mut op = [0u8; 2]; let mut got = 0; let mut stack = Vec::new();
                if ok != 0 && ReadProcessMemory(process, (ctx.0.Rip.wrapping_sub(2)) as _, op.as_mut_ptr().cast(), 2, &mut got) != 0 && op == [0x0f, 0x05] && c1 - c0 < 200_000 {
                    stack = vec![0u8; 6144]; let mut n = 0;
                    if ReadProcessMemory(process, ctx.0.Rsp as _, stack.as_mut_ptr().cast(), stack.len(), &mut n) == 0 { stack.clear(); }
                }
                ResumeThread(t.h);
                if !stack.is_empty() && started_calls.insert(ctx.0.Rip) || !stack.is_empty() && !quiet.contains(&ctx.0.Rip) {
                    if waits(&(name_at(process, ctx.0.Rip), String::new(), true)) { quiet.insert(ctx.0.Rip); }
                    else { walked.entry(*id).or_default().push((ctx.0.Rip, walk(process, &ctx, stack))); }
                }
                if chain[0] != 0 { *t.calls.entry((ctx.0.Rip, chain)).or_default() += 1; }
                if ok != 0 { t.samples += 1; *t.hits.entry(ctx.0.Rip).or_default() += 1; let _ = c1 - c0; }
            }
            rounds += 1;
            std::thread::sleep(Duration::from_millis(3));
        }
        let tsc = (std::arch::x86_64::_rdtsc() - began_tsc) as f64;
        let module = |ip: u64| mods.iter().find(|m| ip >= m.0 && ip < m.0 + m.1).map_or("TITLE", |m| m.2.as_str()).to_owned();
        let mut cache: HashMap<u64, (String, String, bool)> = HashMap::new();
        let mut resolve = |ip: u64| -> (String, String, bool) {
            cache.entry(ip).or_insert_with(|| {
                let m = module(ip);
                if m == "TITLE" { return (m, String::new(), false); }
                if m.starts_with("larp-image") { let b = mods.iter().find(|x| ip >= x.0 && ip < x.0 + x.1).map_or(0, |x| x.0); return (format!("{m}!?"), format!("title+{:#x}", ip - b), false); }
                #[repr(C)] struct S { i: SYMBOL_INFO, n: [u8; 1024] }
                let mut s: S = std::mem::zeroed();
                s.i.SizeOfStruct = size_of::<SYMBOL_INFO>() as u32; s.i.MaxNameLen = 1000;
                let mut d = 0u64;
                let mut f = if SymFromAddr(process, ip, &mut d, &mut s.i) != 0 {
                    let p = s.i.Name.as_ptr().cast::<u8>();
                    String::from_utf8_lossy(std::slice::from_raw_parts(p, s.i.NameLen as usize)).trim_end_matches('\0').to_owned()
                } else { "?".into() };
                // In the kernel: right behind a syscall instruction.
                let mut b = [0u8; 2]; let mut n = 0;
                let sys = ReadProcessMemory(process, (ip - 2) as _, b.as_mut_ptr().cast(), 2, &mut n) != 0 && b == [0x0f, 0x05];
                let mut l: IMAGEHLP_LINE64 = std::mem::zeroed(); l.SizeOfStruct = size_of::<IMAGEHLP_LINE64>() as u32;
                let mut dd = 0u32;
                let line = if SymGetLineFromAddr64(process, ip, &mut dd, &mut l) != 0 && !l.FileName.is_null() {
                    let c = std::ffi::CStr::from_ptr(l.FileName.cast()).to_string_lossy().replace('\\', "/");
                    let c = c.rsplit_once("/VI8/").map_or(c.clone(), |x| x.1.to_owned());
                    format!("{}:{}", c, l.LineNumber)
                } else { String::new() };
                if sys { f = format!("syscall {f}"); }
                (format!("{m}!{f}"), line, sys)
            }).clone()
        };
        // What the optimiser put into other functions: the innermost function at an address, and its line.
        let mut inner_cache: HashMap<u64, Option<(String, String)>> = HashMap::new();
        let mut inner = |ip: u64| -> Option<(String, String)> {
            inner_cache.entry(ip).or_insert_with(|| {
                if ip < lo || ip >= hi { return None; }
                let n = SymAddrIncludeInlineTrace(process, ip);
                let (mut ctx, mut frame) = (0u32, 0u32);
                if n != 0 { SymQueryInlineTrace(process, ip, 0, ip, ip, &mut ctx, &mut frame); }
                #[repr(C)] struct S { i: SYMBOL_INFO, n: [u8; 1024] }
                let mut s: S = std::mem::zeroed();
                s.i.SizeOfStruct = size_of::<SYMBOL_INFO>() as u32; s.i.MaxNameLen = 1000;
                let mut d = 0u64;
                if SymFromInlineContext(process, ip, ctx, &mut d, &mut s.i) == 0 { return None; }
                let p = s.i.Name.as_ptr().cast::<u8>();
                let name = String::from_utf8_lossy(std::slice::from_raw_parts(p, s.i.NameLen as usize)).trim_end_matches('\0').to_owned();
                let mut l: IMAGEHLP_LINE64 = std::mem::zeroed(); l.SizeOfStruct = size_of::<IMAGEHLP_LINE64>() as u32;
                let mut dd = 0u32;
                let line = if SymGetLineFromInlineContext(process, ip, ctx, 0, &mut dd, &mut l) != 0 && !l.FileName.is_null() {
                    let c = std::ffi::CStr::from_ptr(l.FileName.cast()).to_string_lossy().replace('\\', "/");
                    format!("{}:{}", c.rsplit_once("/VI8").map_or(c.as_str(), |x| x.1), l.LineNumber)
                } else { String::new() };
                Some((name, line))
            }).clone()
        };
        let (mut infuncs, mut inlines): (HashMap<String, f64>, HashMap<String, f64>) = Default::default();
        let mut o = String::new();
        writeln!(o, "{secs} s, {rounds} rounds, {} threads; cores = reference cycles used / elapsed", ts.len()).unwrap();
        let mut groups: HashMap<String, (f64, usize)> = HashMap::new();
        let mut funcs: HashMap<String, f64> = HashMap::new();
        let mut lines: HashMap<String, f64> = HashMap::new();
        let mut modt: HashMap<String, f64> = HashMap::new();
        let mut per: HashMap<String, HashMap<String, f64>> = HashMap::new();
        for t in ts.values_mut() {
            let mut c = 0; if QueryThreadCycleTime(t.h, &mut c) != 0 { t.total = c - t.first; }
            let cores = t.total as f64 / tsc;
            let base = t.name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-' || c == ' ');
            let g = format!("{} (prio {})", if base.is_empty() { "<unnamed>" } else { base }, t.prio);
            let e = groups.entry(g.clone()).or_default(); e.0 += cores; e.1 += 1;
            // Cycles go to the samples taken outside a system call: a waiting thread uses none.
            let user: u64 = t.hits.iter().filter(|(ip, _)| !waits(&resolve(**ip))).map(|x| *x.1).sum();
            let all: u64 = t.hits.values().sum(); t.kernel = all - user;
            if user == 0 { continue; }
            let hits: Vec<_> = t.hits.iter().map(|x| (*x.0, *x.1)).collect();
            for (ip, n) in hits {
                let (f, l, sys) = resolve(ip);
                if waits(&(f.clone(), String::new(), sys)) { continue; }
                let w = cores * n as f64 / user as f64;
                *modt.entry(f.split('!').next().unwrap().to_owned()).or_default() += w;
                *funcs.entry(f.clone()).or_default() += w;
                if let Some((name, line)) = inner(ip) {
                    let who = if t.name.starts_with("larp-list") { "list" } else if t.name.starts_with("larp") { "ours" } else { "title" };
                    *infuncs.entry(format!("{who:5} {name}")).or_default() += w;
                    *inlines.entry(format!("{who:5} {line}  [{}]", name.chars().take(70).collect::<String>())).or_default() += w;
                }
                *per.entry(g.clone()).or_default().entry(f.clone()).or_default() += w;
                if !l.is_empty() { *lines.entry(format!("{l}  [{}]", f.split('!').nth(1).unwrap_or("").chars().take(70).collect::<String>())).or_default() += w; }
            }
        }
        let mut leaves: HashMap<String, f64> = HashMap::new();
        for t in ts.values() {
            let all: u64 = t.hits.values().sum();
            for ((ip, top), n) in &t.back {
                let (f, by) = (resolve(*ip), resolve(*top));
                if f.0.contains("larp_read_in_place") || f.0.contains("mem") {
                    *leaves.entry(format!("{} <- {} ({})", f.0, by.0, by.1.rsplit('/').next().unwrap_or(""))).or_default() += t.total as f64 / tsc * *n as f64 / all.max(1) as f64;
                }
            }
        }
        let mut spots: HashMap<u64, (f64, usize)> = HashMap::new();
        if let Some(image) = mods.iter().find(|m| m.2.starts_with("larp-image")) {
            for t in ts.values() {
                let all: u64 = t.hits.values().sum();
                let mut seen = std::collections::HashSet::new();
                for (ip, n) in t.hits.iter().filter(|(ip, _)| **ip >= image.0 && **ip < image.0 + image.1) {
                    let at = (ip - image.0) & !63;
                    let e = spots.entry(at).or_default();
                    e.0 += t.total as f64 / tsc * *n as f64 / all.max(1) as f64;
                    if seen.insert(at) { e.1 += 1; }
                }
            }
        }
        // Our own code by address, for a look at the instructions (dumpbin /disasm): cores, address in the file's image, whose thread.
        let mut ours: Vec<(f64, u64, &str)> = Vec::new();
        for t in ts.values() {
            let user: u64 = t.hits.iter().filter(|(ip, _)| !waits(&resolve(**ip))).map(|x| *x.1).sum();
            let who = if t.name.starts_with("larp-list") { "list" } else if t.name.starts_with("larp") { "ours" } else { "title" };
            for (ip, n) in t.hits.iter().filter(|(ip, _)| **ip >= lo && **ip < hi) { ours.push((t.total as f64 / tsc * *n as f64 / user.max(1) as f64, ip - lo, who)); }
        }
        ours.sort_by(|a, b| (a.1, a.2).cmp(&(b.1, b.2)));
        std::fs::write(format!("{out}.addr"), ours.iter().map(|x| format!("{:.6} {:x} {}\n", x.0, x.1, x.2)).collect::<String>()).unwrap();
        let mut callers: HashMap<String, f64> = HashMap::new();
        for t in ts.values() {
            let user: u64 = t.hits.iter().filter(|(ip, _)| !waits(&resolve(**ip))).map(|x| *x.1).sum();
            if user == 0 { continue; }
            let cores = t.total as f64 / tsc;
            let cs: Vec<_> = t.calls.iter().map(|x| (*x.0, *x.1)).collect();
            for ((ip, chain), n) in cs {
                let r = resolve(ip);
                if waits(&r) || r.0.starts_with("larp-image") || r.0 == "TITLE" { continue; }
                let from: Vec<String> = chain.iter().filter(|c| **c != 0).filter(|c| {
                    // Only behind a call instruction (E8, or FF /2 in its forms).
                    let mut b = [0u8; 7]; let mut n = 0;
                    ReadProcessMemory(process, (**c - 7) as _, b.as_mut_ptr().cast(), 7, &mut n) != 0 && (b[2] == 0xe8 || b[1] == 0xff || b[5] == 0xff || b[4] == 0xff || b[3] == 0xff || b[0] == 0xff)
                }).map(|c| { let x = resolve(*c); format!("{} ({})", x.0.split_once('!').map_or("?", |y| y.1).chars().take(80).collect::<String>(), x.1.rsplit('/').next().unwrap_or("")) }).collect();
                *callers.entry(format!("{} <- {}", r.0.chars().take(50).collect::<String>(), from.join(" <- "))).or_default() += cores * n as f64 / user as f64;
            }
        }
        let mut v: Vec<_> = spots.iter().collect();
        v.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        writeln!(o, "\n## the title's busiest places, 64 bytes each (its code: {:.2} cores in {} places)", v.iter().map(|x| x.1.0).sum::<f64>(), v.len()).unwrap();
        for (at, (cores, threads)) in v.into_iter().take(60) { writeln!(o, "{cores:7.3}  title+{at:#x}  {threads} threads").unwrap(); }
        let show = |o: &mut String, title: &str, m: &HashMap<String, f64>, n: usize| {
            let mut v: Vec<_> = m.iter().collect(); v.sort_by(|a, b| b.1.total_cmp(a.1));
            let sum: f64 = m.values().sum();
            writeln!(o, "\n## {title} (sum {sum:.2} cores)").unwrap();
            for (k, x) in v.into_iter().take(n) { writeln!(o, "{x:7.3}  {:.330}", k).unwrap(); }
        };
        let g: HashMap<String, f64> = groups.iter().map(|(k, v)| (format!("{k} x{}", v.1), v.0)).collect();
        show(&mut o, "who calls the copies in our code", &leaves, 25);
        show(&mut o, "threads", &g, 40);
        show(&mut o, "modules", &modt, 20);
        show(&mut o, "functions", &funcs, 90);
        for (id, list) in &walked {
            let Some(t) = ts.get(id) else { continue };
            let user: u64 = t.hits.iter().filter(|(ip, _)| !waits(&resolve(**ip))).map(|x| *x.1).sum();
            if user == 0 { continue; }
            for one in list { *walks.entry(*one).or_default() += t.total as f64 / tsc / user as f64; }
        }
        let mut real: HashMap<String, f64> = HashMap::new();
        for ((ip, chain), w) in &walks {
            let from: Vec<String> = chain.iter().filter(|c| **c != 0).map(|c| { let x = resolve(*c - 1); format!("{} ({})", x.0.chars().take(90).collect::<String>(), x.1.rsplit('/').next().unwrap_or("")) }).take(5).collect();
            *real.entry(format!("{} <- {}", resolve(*ip).0, from.join(" <- "))).or_default() += w;
        }
        show(&mut o, "system calls by their real callers", &real, 60);
        let (mut kern, mut kernby): (HashMap<String, f64>, HashMap<String, f64>) = Default::default();
        for t in ts.values() {
            let all: u64 = t.hits.values().sum();
            if all == 0 { continue; }
            let base = t.name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-' || c == ' ');
            let cores = t.total as f64 / tsc;
            for (ip, n) in &t.hits {
                let r = resolve(*ip);
                if !r.2 { continue; }
                let w = cores * *n as f64 / all as f64;
                *kern.entry(r.0.clone()).or_default() += w;
                *kernby.entry(format!("{} (prio {})  {}", if base.is_empty() { "<title>" } else { base }, t.prio, r.0)).or_default() += w;
            }
        }
        show(&mut o, "in the kernel, by system call, waits too", &kern, 40);
        show(&mut o, "in the kernel, by thread and system call", &kernby, 40);
        show(&mut o, "callers of system and driver code", &callers, 90);
        show(&mut o, "our functions, inlined ones apart (list: the translators)", &infuncs, 110);
        show(&mut o, "our lines, inlined ones apart", &inlines, 110);
        show(&mut o, "lines", &lines, 90);
        let mut blocks: HashMap<String, f64> = HashMap::new();
        for t in ts.values() {
            let user: u64 = t.hits.iter().filter(|(ip, _)| !waits(&resolve(**ip))).map(|x| *x.1).sum();
            if user == 0 { continue; }
            let cores = t.total as f64 / tsc;
            for (ip, n) in &t.hits {
                let r = resolve(*ip);
                if let Some(at) = r.1.strip_prefix("title+0x") { let v = u64::from_str_radix(at, 16).unwrap() & !0x3f;
                    *blocks.entry(format!("title+{v:#x} (prio {})", t.prio)).or_default() += cores * *n as f64 / user as f64; }
            }
        }
        show(&mut o, "title code by 64-byte block", &blocks, 60);
        let mut gs: Vec<_> = groups.iter().collect(); gs.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        for (k, _) in gs.into_iter().take(9) { if let Some(m) = per.get(k) { show(&mut o, &format!("in {k}"), m, 14); } }
        std::fs::write(out, &o).unwrap();
        println!("{}", o.lines().take(60).collect::<Vec<_>>().join("\n"));
    }
}

//! Does the whole PC stand still at times? One thread of the highest priority on each
//! processor wakes every 5 ms; when some of them wake late, this says which, for how
//! long, and what interrupts, deferred calls and programs used around that time.
//! vi8-stall OUT.txt SECONDS [LATE_MS]
use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Performance::QueryPerformanceCounter;
use windows_sys::Win32::System::Threading::*;

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySystemInformation(class: i32, out: *mut core::ffi::c_void, len: u32, got: *mut u32) -> i32;
}

/// Kernel and user time (ms) and hard page faults of each program.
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

/// Per processor, in 100 ns: idle, deferred calls, interrupts; and the interrupts' count.
unsafe fn processors() -> Vec<[u64; 4]> {
    let mut p = [[0u64; 6]; 64];
    let mut got = 0;
    NtQuerySystemInformation(8, p.as_mut_ptr().cast(), size_of_val(&p) as u32, &mut got);
    p[..got as usize / 48].iter().map(|o| [o[0], o[3], o[4], o[5] & 0xffff_ffff]).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let secs: u64 = a[2].parse().unwrap();
    let late: u128 = a.get(3).map_or(40, |s| s.parse().unwrap());
    let mut out = std::fs::File::create(&a[1]).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let (tell, told) = mpsc::channel::<(usize, i64, u64)>();
    let cores = std::thread::available_parallelism().unwrap().get();
    unsafe { SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS) };
    for core in 0..cores {
        let (tell, stop) = (tell.clone(), stop.clone());
        std::thread::spawn(move || unsafe {
            SetThreadAffinityMask(GetCurrentThread(), 1 << core);
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            let mut woke = Instant::now();
            while !stop.load(Relaxed) {
                std::thread::sleep(Duration::from_millis(5));
                let gap = woke.elapsed().as_millis();
                woke = Instant::now();
                if gap >= late {
                    let mut q = 0;
                    QueryPerformanceCounter(&mut q);
                    let _ = tell.send((core, q, gap as u64));
                }
            }
        });
    }
    let mut buffer = vec![0u64; 1 << 18];
    let began = Instant::now();
    let (mut old, mut cpus, mut at) = unsafe { (programs(&mut buffer), processors(), Instant::now()) };
    writeln!(out, "from {:?}, {cores} processors", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()).unwrap();
    while began.elapsed().as_secs() < secs {
        if let Ok(first) = told.recv_timeout(Duration::from_millis(500)) {
            std::thread::sleep(Duration::from_millis(15));
            let mut all = vec![first];
            all.extend(told.try_iter());
            let (new, c, took) = unsafe { (programs(&mut buffer), processors(), at.elapsed().as_millis()) };
            let mut wakes: Vec<String> = all.iter().map(|(core, _, gap)| format!("{core}:{gap}")).collect();
            wakes.sort();
            writeln!(out, "STALL {} at {:.1} s, unix {}: processor:ms {}", first.1, began.elapsed().as_secs_f64(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs(), wakes.join(" ")).unwrap();
            let per: Vec<String> = c.iter().zip(&cpus).map(|(n, o)| format!("{}/{}/{}/{}", (n[0] - o[0]) / 10_000, (n[1] - o[1]) / 10_000,
                (n[2] - o[2]) / 10_000, n[3].wrapping_sub(o[3]))).collect();
            writeln!(out, "  in {took} ms, by processor idle/deferred/interrupt ms/interrupts: {}", per.join("  ")).unwrap();
            let mut used: Vec<(u64, u64, &str)> = new.iter().filter(|(id, _)| **id != 0).map(|(id, (n, k, u))| {
                let (k0, u0) = old.get(id).map_or((0, 0), |b| (b.1, b.2));
                (k.saturating_sub(k0) / 10_000, u.saturating_sub(u0) / 10_000, n.as_str())
            }).collect();
            used.sort_by_key(|u| std::cmp::Reverse(u.0 + u.1));
            let used: Vec<String> = used.into_iter().take(8).filter(|u| u.0 + u.1 > 0).map(|(k, u, n)| format!("{n} k{k} u{u}")).collect();
            writeln!(out, "  programs (kernel, user ms): {}", used.join(", ")).unwrap();
            out.flush().unwrap();
            (old, cpus, at) = (new, c, Instant::now());
        } else if at.elapsed().as_millis() >= 500 {
            (old, cpus, at) = unsafe { (programs(&mut buffer), processors(), Instant::now()) };
        }
    }
    stop.store(true, Relaxed);
}

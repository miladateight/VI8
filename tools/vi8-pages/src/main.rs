//! What 2 MB pages are worth on this PC, and what Windows lets one do with them.
//! Uses memory of its own only. vi8-pages
use std::time::Instant;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::ProcessStatus::*;
use windows_sys::Win32::System::Threading::*;

const M: usize = 1 << 20;

unsafe fn privilege() -> bool {
    let mut token = std::ptr::null_mut();
    if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) == 0 { return false; }
    let name: Vec<u16> = "SeLockMemoryPrivilege\0".encode_utf16().collect();
    let mut p: TOKEN_PRIVILEGES = std::mem::zeroed();
    p.PrivilegeCount = 1;
    p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
    LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &mut p.Privileges[0].Luid);
    let ok = AdjustTokenPrivileges(token, 0, &p, 0, std::ptr::null_mut(), std::ptr::null_mut()) != 0 && GetLastError() == 0;
    CloseHandle(token);
    ok
}

unsafe fn get(size: usize, large: bool, protect: u32) -> *mut u8 {
    let kind = MEM_RESERVE | MEM_COMMIT | if large { MEM_LARGE_PAGES } else { 0 };
    let p = VirtualAlloc(std::ptr::null(), size, kind, protect).cast::<u8>();
    if p.is_null() { println!("  {} MB large={large}: error {}", size / M, GetLastError()); }
    p
}

/// ns per step of a random walk over `size` bytes, one step per cache line in it.
unsafe fn chase(p: *mut u8, size: usize) -> f64 {
    let n = size / 64;
    let at = |i: usize| p.add(i * 64).cast::<usize>();
    // A full-cycle generator: x -> 5x + odd, modulo a power of two.
    for i in 0..n { *at(i) = (i.wrapping_mul(0x5851_F42D) + 0x1405_7B7) & (n - 1); }
    let mut x = 0usize;
    for _ in 0..n.min(2_000_000) { x = *at(x); }
    let t = Instant::now();
    const STEPS: usize = 12_000_000;
    for _ in 0..STEPS { x = *at(x); }
    std::hint::black_box(x);
    t.elapsed().as_nanos() as f64 / STEPS as f64
}

/// ns per call of tiny functions strewn over `size` bytes of code, in a random order.
unsafe fn calls(p: *mut u8, size: usize) -> f64 {
    // One function per 4 KB at a varying line: mov eax, next; ret.
    let n = size / 4096;
    let at = |i: usize| p.add(i * 4096 + (i * 7 % 60) * 64);
    for i in 0..n {
        let next = (i.wrapping_mul(0x5851_F42D) + 0x1405_7B7) & (n - 1);
        let c = at(i);
        c.write(0xB8); c.add(1).cast::<u32>().write_unaligned(next as u32); c.add(5).write(0xC3);
    }
    let mut x = 0usize;
    let mut steps = |k: usize| for _ in 0..k { let f: extern "C" fn() -> u32 = std::mem::transmute(at(x)); x = f() as usize; };
    steps(n * 4);
    let t = Instant::now();
    steps(5_000_000);
    t.elapsed().as_nanos() as f64 / 5e6
}

fn main() {
    unsafe {
        println!("privilege {}  large page {} KB", privilege(), GetLargePageMinimum() >> 10);
        for mb in [16, 64, 256, 1024] {
            let mut r = [0f64; 2];
            for (i, large) in [false, true].into_iter().enumerate() {
                let p = get(mb * M, large, PAGE_READWRITE);
                if !p.is_null() { r[i] = chase(p, mb * M); VirtualFree(p.cast(), 0, MEM_RELEASE); }
            }
            println!("data {mb:>5} MB: 4K {:6.1} ns  2M {:6.1} ns  ({:+.0} %)", r[0], r[1], (r[1] / r[0] - 1.0) * 100.0);
        }
        for mb in [4, 16, 64, 128] {
            let mut r = [0f64; 2];
            for (i, large) in [false, true].into_iter().enumerate() {
                let p = get(mb * M, large, PAGE_EXECUTE_READWRITE);
                if !p.is_null() { r[i] = calls(p, mb * M); VirtualFree(p.cast(), 0, MEM_RELEASE); }
            }
            println!("code {mb:>5} MB: 4K {:6.1} ns  2M {:6.1} ns  ({:+.0} %)", r[0], r[1], (r[1] / r[0] - 1.0) * 100.0);
        }
        // What may be done with them.
        let p = get(8 * M, true, PAGE_EXECUTE_READWRITE);
        let mut old = 0;
        let say = |what: &str, ok: bool| println!("{what}: {}", if ok { "ok".into() } else { format!("error {}", GetLastError()) });
        say("protect 4 KB of it the same", VirtualProtect(p.add(4096).cast(), 4096, PAGE_EXECUTE_READWRITE, &mut old) != 0);
        say("protect 4 KB of it to RX", VirtualProtect(p.add(4096).cast(), 4096, PAGE_EXECUTE_READ, &mut old) != 0);
        say("protect 2 MB of it to RX", VirtualProtect(p.add(2 * M).cast(), 2 * M, PAGE_EXECUTE_READ, &mut old) != 0);
        say("decommit 4 KB of it", VirtualFree(p.add(4 * M).cast(), 4096, MEM_DECOMMIT) != 0);
        say("commit 4 KB again", !VirtualAlloc(p.add(4 * M).cast(), 4096, MEM_COMMIT, PAGE_READWRITE).is_null());
        let w = VirtualAlloc(std::ptr::null(), 2 * M, MEM_RESERVE | MEM_COMMIT | MEM_LARGE_PAGES | 0x20_0000, PAGE_READWRITE);
        say("write watch on it", !w.is_null());
        if !w.is_null() {
            let b = w.cast::<u8>();
            let ask = |reset: u32| {
                let mut found = vec![std::ptr::null_mut(); 512];
                let (mut n, mut gran) = (512usize, 0u32);
                let bad = GetWriteWatch(reset, b.cast(), 2 * M, found.as_mut_ptr(), &mut n, &mut gran);
                (bad, n, gran, found[..n.min(3)].iter().map(|x| *x as usize - b as usize).collect::<Vec<_>>())
            };
            println!("  untouched: {:?}", ask(1));
            b.add(5 * 4096).write(1); b.add(300 * 4096).write(1);
            println!("  two pages written: {:?}", ask(1));
            println!("  after the reset: {:?}", ask(1));
            b.add(7 * 4096).write(1);
            println!("  one more: {:?}", ask(0));
            let mut i: PSAPI_WORKING_SET_EX_INFORMATION = std::mem::zeroed();
            i.VirtualAddress = b.cast();
            K32QueryWorkingSetEx(GetCurrentProcess(), (&raw mut i).cast(), size_of_val(&i) as u32);
            println!("  really a large page: {}", i.VirtualAttributes.Flags >> 23 & 1);
            let t = Instant::now();
            for _ in 0..1000 { ask(1); }
            println!("  asking 2 MB takes {:.1} us", t.elapsed().as_micros() as f64 / 1e3);
        }
        // Placeholders: one address range, a large piece and a small one beside it.
        let hold = VirtualAlloc2(GetCurrentProcess(), std::ptr::null(), 6 * M, MEM_RESERVE | MEM_RESERVE_PLACEHOLDER, PAGE_NOACCESS, std::ptr::null_mut(), 0).cast::<u8>();
        let q = ((hold as usize).next_multiple_of(2 * M)) as *mut u8;
        say("split a placeholder", VirtualFree(q.cast(), 2 * M, MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER) != 0);
        let l = VirtualAlloc2(GetCurrentProcess(), q.cast(), 2 * M, MEM_RESERVE | MEM_COMMIT | MEM_REPLACE_PLACEHOLDER | MEM_LARGE_PAGES, PAGE_EXECUTE_READWRITE, std::ptr::null_mut(), 0);
        say("a large page in a placeholder", !l.is_null());
    }
}

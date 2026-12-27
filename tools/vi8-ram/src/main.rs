//! How fast this PC is right now, in some 12 s, without the game: arithmetic, memory latency and bandwidth and a switch
//! between threads. Rounds got slower one after the other: run it before and after to see whether the PC did.
use std::hint::black_box;
use std::sync::{Arc, Barrier, Condvar, Mutex};
use std::time::Instant;

/// ns a step through one random ring over `mb` MB, a step a cache line.
fn latency(mb: usize) -> f64 {
    let n = mb << 20 >> 6;
    let mut ring = vec![[0u64; 8]; n];
    let mut order: Vec<u32> = (0..n as u32).collect();
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    for i in (1..n).rev() {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        order.swap(i, (x % (i as u64 + 1)) as usize);
    }
    for w in 0..n { ring[order[w] as usize][0] = u64::from(order[(w + 1) % n]); }
    let steps = 6_000_000;
    let mut at = 0u64;
    for _ in 0..steps / 4 { at = ring[at as usize][0]; }
    let t = Instant::now();
    for _ in 0..steps { at = ring[at as usize][0]; }
    black_box(at);
    t.elapsed().as_secs_f64() * 1e9 / steps as f64
}

/// GB/s read by `threads` at once, 256 MB each.
fn bandwidth(threads: usize) -> f64 {
    let go = Arc::new(Barrier::new(threads + 1));
    let hands: Vec<_> = (0..threads).map(|_| {
        let go = go.clone();
        std::thread::spawn(move || {
            let data = vec![1u64; 32 << 20];
            go.wait();
            let mut sum = 0u64;
            for _ in 0..6 { sum = sum.wrapping_add(black_box(&data).iter().fold(0u64, |a, b| a.wrapping_add(*b))); }
            black_box(sum);
            go.wait();
        })
    }).collect();
    go.wait();
    let t = Instant::now();
    go.wait();
    let s = t.elapsed().as_secs_f64();
    hands.into_iter().for_each(|h| h.join().unwrap());
    (threads * 6 * 256) as f64 / 1024.0 / s
}

fn arithmetic(threads: usize) -> f64 {
    let t = Instant::now();
    std::thread::scope(|s| for k in 0..threads {
        s.spawn(move || { let mut x = k as u64 + 1; for _ in 0..400_000_000u64 { x = x.wrapping_mul(6364136223846793005).wrapping_add(1); } black_box(x) });
    });
    t.elapsed().as_secs_f64() * 1e3
}

fn switches() -> f64 {
    let pair = Arc::new((Mutex::new(0u32), Condvar::new()));
    let n = 60_000u32;
    let t = Instant::now();
    std::thread::scope(|s| for me in 0..2u32 {
        let pair = pair.clone();
        s.spawn(move || for _ in 0..n / 2 {
            let mut g = pair.0.lock().unwrap();
            while *g % 2 != me { g = pair.1.wait(g).unwrap(); }
            *g += 1; pair.1.notify_one();
        });
    });
    t.elapsed().as_secs_f64() * 1e6 / f64::from(n)
}

fn main() {
    let best = |f: &dyn Fn() -> f64, high: bool| (0..3).map(|_| f()).fold(if high { 0.0 } else { f64::MAX }, |a, b| if high { a.max(b) } else { a.min(b) });
    println!("arithmetic 1 thread {:.0} ms, 6 threads {:.0} ms | latency 4 MB {:.1} ns, 32 MB {:.1}, 512 MB {:.1} | read 1 thread {:.1} GB/s, 6 threads {:.1} | switch {:.1} us",
        best(&|| arithmetic(1), false), best(&|| arithmetic(6), false), best(&|| latency(4), false), best(&|| latency(32), false), best(&|| latency(512), false),
        best(&|| bandwidth(1), true), best(&|| bandwidth(6), true), best(&switches, false));
}

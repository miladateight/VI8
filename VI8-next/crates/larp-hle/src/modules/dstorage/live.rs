//! What loading costs, in the release log every five seconds: how long reads
//! waited for a worker, how many were late, how deep the queue got and how
//! busy the workers were. Counters only; `LARP_DSTORAGE_LIVE=0` turns the
//! line off.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

const EVERY_US: u64 = 5_000_000;
/// A read that waited this long shows on screen as something missing.
const LATE: Duration = Duration::from_millis(100);

struct Waits {
    reads: AtomicU64,
    us: AtomicU64,
    longest_us: AtomicU64,
    late: AtomicU64,
}

impl Waits {
    const fn new() -> Self {
        Self {
            reads: AtomicU64::new(0),
            us: AtomicU64::new(0),
            longest_us: AtomicU64::new(0),
            late: AtomicU64::new(0),
        }
    }

    fn add(&self, waited: Duration) {
        let us = waited.as_micros() as u64;
        self.reads.fetch_add(1, Relaxed);
        self.us.fetch_add(us, Relaxed);
        self.longest_us.fetch_max(us, Relaxed);
        self.late.fetch_add(u64::from(waited >= LATE), Relaxed);
    }

    /// Reads, mean and longest wait in milliseconds, and late reads since
    /// the last call.
    fn take(&self) -> (u64, f64, f64, u64) {
        let reads = self.reads.swap(0, Relaxed);
        let us = self.us.swap(0, Relaxed);
        (
            reads,
            us as f64 / 1000.0 / reads.max(1) as f64,
            self.longest_us.swap(0, Relaxed) as f64 / 1000.0,
            self.late.swap(0, Relaxed),
        )
    }
}

/// Classes 0 and 1, and the title's high and realtime queues.
static ORDINARY: Waits = Waits::new();
static URGENT: Waits = Waits::new();
static DEEPEST: AtomicU64 = AtomicU64::new(0);
static BUSY_US: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static LAST_US: AtomicU64 = AtomicU64::new(0);

/// Where the workers' time goes: `stats::Phase` in its order, then landing.
const PHASES: usize = 6;
pub(super) const LAND: usize = 5;
static PHASE_NS: [AtomicU64; PHASES] = [const { AtomicU64::new(0) }; PHASES];

thread_local! {
    /// The phase this worker is in, and since when.
    static NOW: Cell<Option<(usize, Instant)>> = const { Cell::new(None) };
}

/// Runs `f` as `phase`. A phase inside another is charged alone.
#[inline]
pub(super) fn timed<T>(phase: usize, f: impl FnOnce() -> T) -> T {
    let outer = charge(Some(phase));
    let result = f();
    charge(outer);
    result
}

/// Charges the stretch so far to the phase it was in, starts `next` and
/// returns the phase that ended.
fn charge(next: Option<usize>) -> Option<usize> {
    let now = Instant::now();
    let last = NOW.replace(next.map(|phase| (phase, now)));
    let (phase, since) = last?;
    PHASE_NS[phase].fetch_add(now.duration_since(since).as_nanos() as u64, Relaxed);
    Some(phase)
}

/// A worker takes a read that waited `waited`, with `behind` still queued.
pub(super) fn started(class: usize, waited: Duration, behind: usize) {
    let waits = if class >= 2 { &URGENT } else { &ORDINARY };
    waits.add(waited);
    DEEPEST.fetch_max(behind as u64 + 1, Relaxed);
}

/// A worker is done with a read of `bytes` after `took`.
pub(super) fn finished(bytes: u64, took: Duration) {
    BUSY_US.fetch_add(took.as_micros() as u64, Relaxed);
    BYTES.fetch_add(bytes, Relaxed);
    static START: OnceLock<Instant> = OnceLock::new();
    static ON: OnceLock<bool> = OnceLock::new();
    let now = START.get_or_init(Instant::now).elapsed().as_micros() as u64;
    let last = LAST_US.load(Relaxed);
    if now.saturating_sub(last) < EVERY_US || LAST_US.compare_exchange(last, now, Relaxed, Relaxed).is_err() {
        return;
    }
    let (reads, wait_ms, longest_ms, late) = ORDINARY.take();
    let (urgent, urgent_wait_ms, urgent_longest_ms, urgent_late) = URGENT.take();
    let deepest = DEEPEST.swap(0, Relaxed);
    let mb = BYTES.swap(0, Relaxed) >> 20;
    let seconds = (now - last) as f64 / 1e6;
    let busy = BUSY_US.swap(0, Relaxed) as f64 / 1e6 / seconds;
    let ahead = super::ahead::take_count();
    // Milliseconds of work a second, over all workers.
    let [read, inflate, unpack, write, store, land] =
        std::array::from_fn(|i| PHASE_NS[i].swap(0, Relaxed) as f64 / 1e6 / seconds);
    if !*ON.get_or_init(|| std::env::var("LARP_DSTORAGE_LIVE").as_deref() != Ok("0")) {
        return;
    }
    tracing::info!(
        "dstorage: loading over {seconds:.1} s: reads={reads} wait_ms={wait_ms:.1} longest_ms={longest_ms:.0} \
         late={late} urgent={urgent} urgent_wait_ms={urgent_wait_ms:.1} urgent_longest_ms={urgent_longest_ms:.0} \
         urgent_late={urgent_late} deepest_queue={deepest} mb={mb} busy_workers={busy:.2} \
         read_ms={read:.0} inflate_ms={inflate:.0} unpack_ms={unpack:.0} write_ms={write:.0} store_ms={store:.0} \
         land_ms={land:.0} read_ahead={ahead}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_are_averaged_and_start_over_after_each_line() {
        let waits = Waits::new();
        waits.add(Duration::from_millis(20));
        waits.add(Duration::from_millis(100));
        assert_eq!(waits.take(), (2, 60.0, 100.0, 1));
        assert_eq!(waits.take(), (0, 0.0, 0.0, 0));
    }

    #[test]
    fn a_phase_inside_another_ends_and_resumes_it() {
        assert_eq!(charge(Some(3)), None);
        timed(1, || assert_eq!(NOW.get().map(|(phase, _)| phase), Some(1)));
        assert_eq!(NOW.get().map(|(phase, _)| phase), Some(3));
        assert_eq!(charge(None), Some(3));
        assert!(NOW.get().is_none());
    }
}

//! Reads the sources of queued requests before a worker gets to them, so that
//! the bytes come from Windows' file cache instead of the disk.
//!
//! A worker reads and decodes one request at a time. On six threads there are
//! two, and measured in a fast drive 60% of their time was one read after the
//! other from an NVMe disk that serves many at once. Waiting for a disk takes
//! no processor time, so a few threads that only read cost next to nothing,
//! where more workers would decode more at once and take the title's cores.
//! `LARP_DSTORAGE_AHEAD=0` turns it off, a number sets the threads.

use std::collections::VecDeque;
use std::os::windows::fs::FileExt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Condvar, Mutex};

use super::{BCPACK, File, Instance, MEMORY_SOURCE, QueuedRequest, Request, inflate_cache};

/// Reads the workers are about to start by themselves. Reading those here
/// too would only ask the disk twice.
const NEAR: usize = 6;
/// The most hints kept. The oldest go first: the workers are nearly there.
const MOST: usize = 4096;
const CHUNK: usize = 256 << 10;

struct Hint {
    seq: u64,
    /// Holds a reference on its file until it is dropped.
    request: QueuedRequest,
}

// SAFETY: the file is reference counted and only read, through a handle of
// this thread's own; the destination is never touched.
unsafe impl Send for Hint {}

static ON: AtomicBool = AtomicBool::new(false);
static QUEUE: Mutex<VecDeque<Hint>> = Mutex::new(VecDeque::new());
static WORK: Condvar = Condvar::new();
/// The last realtime read a worker took in order: those before it are past.
static REACHED: AtomicU64 = AtomicU64::new(0);
static READ: AtomicU64 = AtomicU64::new(0);

pub(super) fn threads_for(asked: Option<&str>, parallelism: usize) -> usize {
    match asked.and_then(|v| v.trim().parse::<usize>().ok()) {
        Some(n) => n.min(8),
        None if parallelism <= 12 => 3,
        None => 0,
    }
}

/// Whether hints are wanted at all.
pub(super) fn on() -> bool {
    ON.load(Relaxed)
}

/// A request worth reading early: from a file, and not one whose unpacked
/// result usually comes from the store on disk.
pub(super) fn wanted(request: &Request) -> bool {
    request.options & (BCPACK | MEMORY_SOURCE) == 0 && request.source_size != 0 && request.file_source().is_some()
}

/// How many of `added` new reads to leave to the workers, with `waiting`
/// reads queued in all.
fn near(waiting: usize, added: usize) -> usize {
    NEAR.saturating_sub(waiting.saturating_sub(added)).min(added)
}

/// New reads were queued: `requests` in their order, `waiting` in all. Called
/// under the lanes lock. The readers here never take that one.
pub(super) fn queued(requests: Vec<(u64, Request)>, waiting: usize) {
    let skip = near(waiting, requests.len());
    if requests.len() <= skip {
        return;
    }
    let mut dropped = Vec::new();
    {
        let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        for (seq, request) in requests.into_iter().skip(skip) {
            if queue.len() >= MOST {
                dropped.extend(queue.pop_front());
            }
            queue.push_back(Hint { seq, request: QueuedRequest::new(request) });
        }
    }
    WORK.notify_all();
}

pub(super) fn reached(seq: u64) {
    REACHED.fetch_max(seq, Relaxed);
}

/// Reads made here since the last call.
pub(super) fn take_count() -> u64 {
    READ.swap(0, Relaxed)
}

/// Starts `n` readers. Reader slot `first` and on of `slots` are theirs.
pub(super) fn start(n: usize, first: usize, slots: usize) -> usize {
    let started = (0..n)
        .filter(|i| {
            let slot = first + i;
            std::thread::Builder::new()
                .name(format!("dstorage ahead {i}"))
                .spawn(move || {
                    super::READER_SLOT.set((slot, slots));
                    // Awake for microseconds at a time, to ask for the next read.
                    let _ = super::set_worker_priority(
                        windows_sys::Win32::System::Threading::THREAD_PRIORITY_ABOVE_NORMAL,
                        false,
                    );
                    run();
                })
                .is_ok()
        })
        .count();
    ON.store(started != 0, Relaxed);
    started
}

fn run() {
    let mut buffer = vec![0; CHUNK];
    loop {
        let hint = {
            let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                match queue.pop_front() {
                    Some(hint) => break hint,
                    None => queue = WORK.wait(queue).unwrap_or_else(|e| e.into_inner()),
                }
            }
        };
        if hint.seq > REACHED.load(Relaxed) && !inflate_cache::holds(&hint.request) {
            read(&hint.request, &mut buffer);
        }
    }
}

fn read(request: &Request, buffer: &mut [u8]) {
    let Some(file) = request.file_source() else { return };
    // SAFETY: the hint holds a reference on this file object.
    let file: &File = unsafe { &(*file.cast::<Instance<File>>()).state };
    let (mut at, end) = (request.offset, request.offset.saturating_add(u64::from(request.source_size)));
    while at < end {
        let len = buffer.len().min((end - at) as usize);
        // The worker reads again and reports: a failure here means nothing.
        match file.reader().seek_read(&mut buffer[..len], at) {
            Ok(n) if n != 0 => at += n as u64,
            _ => return,
        }
    }
    READ.fetch_add(1, Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reads_behind_the_workers_are_read_early() {
        assert_eq!(near(1, 1), 1); // alone: the worker takes it
        assert_eq!(near(NEAR, NEAR), NEAR);
        assert_eq!(near(100, 100), NEAR); // a burst: all but the first
        assert_eq!(near(500, 100), 0); // behind a long queue: all of them
        assert_eq!(near(NEAR + 1, 3), 2);
        assert_eq!(near(0, 0), 0);
    }

    #[test]
    fn threads_follow_the_processor_and_the_switch() {
        assert_eq!(threads_for(None, 6), 3);
        assert_eq!(threads_for(None, 16), 0);
        assert_eq!(threads_for(Some("0"), 6), 0);
        assert_eq!(threads_for(Some(" 2 "), 16), 2);
        assert_eq!(threads_for(Some("99"), 6), 8);
        assert_eq!(threads_for(Some("x"), 6), 3);
    }
}

//! VI8: the entries of [`super`] once more, in a few large files.
//!
//! With every pipeline kept in RAM a start opens some 71,000 files of about
//! 32 KB. Windows' virus scanner looks at each one as it is opened: 1.2 ms a
//! file on six cores and more than two of those cores busy, most of a two
//! minute wait, and in play the same look is part of the first draw with a
//! pipeline. Read from one open file the same blob takes 0.01 ms.
//!
//! The entries' own files stay as they are and stay the truth: other builds
//! share them, and a blob is copied here the first time it is read from its
//! own file, or when it is written. A blob is served from here only if its
//! hash is right.
//!
//! - `seg-<n>.pack` holds blobs one behind the other. A run begins a segment
//!   of its own unless the last is small, so that the full ones never change
//!   and are looked at by the scanner once.
//! - `index.bin` has a record of [`RECORD`] bytes for each, appended after its
//!   blob: a record that is cut off, or names bytes that are not there, is
//!   not read. Of several for one pipeline the last counts.
//! - One process at a time writes. Another reads what was there as it began.
//!
//! `VI8_BLOB_PACK=0` turns it off.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::os::windows::fs::{FileExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, OnceLock, RwLock};

type Key = [u8; 16];

/// Key, segment, length, offset, the first 16 bytes of the blob's blake3 hash.
const RECORD: usize = 16 + 4 + 4 + 8 + 16;
/// A segment takes no more blobs past this.
const SEGMENT_FULL: u64 = 512 << 20;
/// The last run's segment is gone on with below this.
const SEGMENT_SMALL: u64 = 32 << 20;
/// Blobs waiting to be copied at most. One that finds no room waits for
/// another run: nobody waits for this copy.
const WAITING: usize = 512;
/// Bytes of replaced blobs that are put up with, beside as many as are live.
const WASTE: u64 = 1 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    segment: u32,
    len: u32,
    at: u64,
    hash: [u8; 16],
}

fn record(key: &Key, p: &Place) -> [u8; RECORD] {
    let mut r = [0; RECORD];
    r[..16].copy_from_slice(key);
    r[16..20].copy_from_slice(&p.segment.to_le_bytes());
    r[20..24].copy_from_slice(&p.len.to_le_bytes());
    r[24..32].copy_from_slice(&p.at.to_le_bytes());
    r[32..].copy_from_slice(&p.hash);
    r
}

fn parse(r: &[u8; RECORD]) -> (Key, Place) {
    let place = Place {
        segment: u32::from_le_bytes(r[16..20].try_into().unwrap()),
        len: u32::from_le_bytes(r[20..24].try_into().unwrap()),
        at: u64::from_le_bytes(r[24..32].try_into().unwrap()),
        hash: r[32..].try_into().unwrap(),
    };
    (r[..16].try_into().unwrap(), place)
}

fn hash(blob: &[u8]) -> [u8; 16] {
    blake3::hash(blob).as_bytes()[..16].try_into().unwrap()
}

fn segment_path(dir: &Path, n: u32) -> PathBuf {
    dir.join(format!("seg-{n:05}.pack"))
}

/// The segments in `dir`, by number, with their lengths.
fn segments(dir: &Path) -> HashMap<u32, u64> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name();
        let n = name.to_str()?.strip_prefix("seg-")?.strip_suffix(".pack")?.parse().ok()?;
        // (The folder's own note of a length is old while a writer has the file open.)
        Some((n, std::fs::metadata(e.path()).ok()?.len()))
    }).collect()
}

struct Pack {
    dir: PathBuf,
    index: RwLock<HashMap<Key, Place>>,
    /// To the thread that copies; none if another process writes.
    copy: Option<SyncSender<(Key, Arc<[u8]>)>>,
    served: AtomicU64,
    copied: Arc<AtomicU64>,
}

/// The files this process alone appends to.
struct Writer {
    dir: PathBuf,
    index: File,
    segment: u32,
    data: Option<(File, u64)>,
}

fn alone(path: &Path) -> std::io::Result<File> {
    const FILE_SHARE_READ: u32 = 1;
    let mut file = OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(FILE_SHARE_READ).open(path)?;
    file.seek(SeekFrom::End(0))?;
    Ok(file)
}

impl Writer {
    fn append(&mut self, key: &Key, blob: &[u8]) -> std::io::Result<Place> {
        if self.data.as_ref().is_some_and(|(_, len)| *len >= SEGMENT_FULL) {
            self.data = None;
            self.segment += 1;
        }
        if self.data.is_none() {
            let file = alone(&segment_path(&self.dir, self.segment))?;
            let len = file.metadata()?.len();
            self.data = Some((file, len));
        }
        let (file, len) = self.data.as_mut().expect("opened above");
        let place = Place {
            segment: self.segment,
            len: u32::try_from(blob.len()).map_err(std::io::Error::other)?,
            at: *len,
            hash: hash(blob),
        };
        if let Err(e) = file.write_all(blob) {
            // Whatever part of it is there: the next goes behind it.
            *len = file.seek(SeekFrom::End(0))?;
            return Err(e);
        }
        *len += blob.len() as u64;
        self.index.write_all(&record(key, &place))?;
        Ok(place)
    }
}

impl Pack {
    fn open(dir: PathBuf) -> std::io::Result<(Self, Option<(Writer, Receiver<(Key, Arc<[u8]>)>)>)> {
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("index.bin");
        let mut writer = alone(&path).ok();
        let bytes = std::fs::read(&path)?;
        let mut segments = segments(&dir);
        let mut index = HashMap::with_capacity(bytes.len() / RECORD);
        let mut all = 0;
        for r in bytes.as_chunks::<RECORD>().0 {
            let (key, p) = parse(r);
            if segments.get(&p.segment).is_some_and(|&len| p.at.checked_add(u64::from(p.len)).is_some_and(|end| end <= len)) {
                index.insert(key, p);
                all += u64::from(p.len);
            }
        }
        let live: u64 = index.values().map(|p| u64::from(p.len)).sum();
        if let Some(file) = &mut writer {
            if all > 2 * live + WASTE {
                // Mostly blobs of another driver by now: begun anew from the
                // entries' own files. Only files of ours, by their names.
                index.clear();
                file.set_len(0)?;
                for n in segments.keys() {
                    let _ = std::fs::remove_file(segment_path(&dir, *n));
                }
                segments = self::segments(&dir);
            } else if !bytes.len().is_multiple_of(RECORD) {
                file.set_len((bytes.len() / RECORD * RECORD) as u64)?;
            }
            file.seek(SeekFrom::End(0))?;
        }
        let last = segments.iter().max_by_key(|(n, _)| **n);
        let segment = last.map_or(0, |(&n, &len)| if len < SEGMENT_SMALL { n } else { n + 1 });
        let (copy, work) = match writer.take() {
            Some(index) => {
                let (sender, jobs) = sync_channel(WAITING);
                (Some(sender), Some((Writer { dir: dir.clone(), index, segment, data: None }, jobs)))
            }
            None => (None, None),
        };
        tracing::info!(blobs = index.len(), mb = live >> 20, writes = copy.is_some(), "VI8: pipeline blobs in large files");
        Ok((Pack { dir, index: RwLock::new(index), copy, served: AtomicU64::new(0), copied: Arc::default() }, work))
    }

    fn place(&self, key: &Key) -> Option<Place> {
        self.index.read().unwrap_or_else(|e| e.into_inner()).get(key).copied()
    }

    fn note(&self, key: Key, place: Place) {
        self.index.write().unwrap_or_else(|e| e.into_inner()).insert(key, place);
        self.copied.fetch_add(1, Relaxed);
    }

    fn forget(&self, key: &Key) {
        self.index.write().unwrap_or_else(|e| e.into_inner()).remove(key);
    }

    fn get(&self, key: &Key) -> Option<Arc<[u8]>> {
        thread_local! {
            // A handle of the thread's own: one handle serves one read at a time.
            static OPEN: std::cell::RefCell<Vec<(PathBuf, File)>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        let p = self.place(key)?;
        let path = segment_path(&self.dir, p.segment);
        let blob = OPEN.with_borrow_mut(|open| -> std::io::Result<Vec<u8>> {
            let i = match open.iter().position(|(at, _)| *at == path) {
                Some(i) => i,
                None => {
                    open.push((path.clone(), File::open(&path)?));
                    open.len() - 1
                }
            };
            let mut blob = vec![0; p.len as usize];
            let mut done = 0;
            while done < blob.len() {
                match open[i].1.seek_read(&mut blob[done..], p.at + done as u64)? {
                    0 => return Err(std::io::ErrorKind::UnexpectedEof.into()),
                    n => done += n,
                }
            }
            Ok(blob)
        });
        match blob {
            Ok(blob) if hash(&blob) == p.hash => {
                self.served.fetch_add(1, Relaxed);
                Some(blob.into())
            }
            _ => {
                self.forget(key);
                None
            }
        }
    }

    fn offer(&self, key: Key, blob: &Arc<[u8]>) {
        if let Some(copy) = &self.copy {
            let _ = copy.try_send((key, blob.clone()));
        }
    }
}

static PACK: OnceLock<Option<Pack>> = OnceLock::new();

/// The pack beside the entries, opened on first use. Only for the plain
/// entries' folder: not a capture library's, nor another host's (`super::entries`).
fn pack() -> Option<&'static Pack> {
    PACK.get_or_init(|| {
        // (The tests of the entries' own files count what is in their folder.)
        if cfg!(test) {
            return None;
        }
        if std::env::var("VI8_BLOB_PACK").is_ok_and(|v| v.trim() == "0") || !super::entries()?.ends_with("blobs") {
            return None;
        }
        let (pack, work) = Pack::open(super::DIR.get()?.join("vi8-pack"))
            .inspect_err(|error| tracing::warn!(%error, "VI8: pipeline blobs stay in files of their own"))
            .ok()?;
        if let Some((mut writer, jobs)) = work {
            let _ = std::thread::Builder::new().name("vi8-blob-pack".into()).spawn(move || {
                use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
                // SAFETY: the pseudo-handle of this thread.
                unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
                for (key, blob) in jobs {
                    // (Set: this thread runs only once the pack is there.)
                    let Some(Some(pack)) = PACK.get() else { continue };
                    if pack.place(&key).is_some_and(|p| p.len as usize == blob.len() && p.hash == hash(&blob)) {
                        continue;
                    }
                    match writer.append(&key, &blob) {
                        Ok(place) => pack.note(key, place),
                        Err(error) => {
                            tracing::warn!(%error, "VI8: copying pipeline blobs into large files ends");
                            return;
                        }
                    }
                }
            });
        }
        Some(pack)
    }).as_ref()
}

/// The blob of the pipeline named `key`, if it is here and whole.
pub(super) fn get(key: &Key) -> Option<Arc<[u8]>> {
    pack()?.get(key)
}

/// A blob its own file gave, or was given: copied when there is time.
pub(super) fn offer(key: Key, blob: &Arc<[u8]>) {
    if let Some(pack) = pack() {
        pack.offer(key, blob);
    }
}

/// The host refused the blob, or its entry is gone.
pub(super) fn forget(key: &Key) {
    if let Some(Some(pack)) = PACK.get() {
        pack.forget(key);
    }
}

/// Blobs served from here, and copied here, by this run.
pub(super) fn counts() -> (u64, u64) {
    PACK.get().and_then(Option::as_ref).map_or((0, 0), |p| (p.served.load(Relaxed), p.copied.load(Relaxed)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vi8-pack-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn blob(n: u8, len: usize) -> Arc<[u8]> {
        vec![n; len].into()
    }

    #[test]
    fn blobs_come_back_whole_in_the_next_run_and_the_last_one_counts() {
        let dir = folder("runs");
        {
            let (pack, work) = Pack::open(dir.clone()).unwrap();
            let (mut writer, _jobs) = work.unwrap();
            for (key, data) in [([1; 16], blob(1, 100)), ([2; 16], blob(2, 5000)), ([1; 16], blob(3, 70))] {
                let place = writer.append(&key, &data).unwrap();
                pack.note(key, place);
                assert_eq!(pack.get(&key).as_deref(), Some(&data[..]));
            }
            // A second process meanwhile reads and does not write.
            let (other, work) = Pack::open(dir.clone()).unwrap();
            assert!(work.is_none() && other.copy.is_none());
            assert_eq!(other.get(&[2; 16]), Some(blob(2, 5000)));
        }
        let (pack, work) = Pack::open(dir.clone()).unwrap();
        assert_eq!(pack.get(&[1; 16]), Some(blob(3, 70)));
        assert_eq!(pack.get(&[2; 16]), Some(blob(2, 5000)));
        assert_eq!(pack.get(&[9; 16]), None);
        pack.forget(&[2; 16]);
        assert_eq!(pack.get(&[2; 16]), None);
        drop(work);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_torn_index_and_damaged_bytes_give_nothing_wrong() {
        let dir = folder("torn");
        {
            let (_pack, work) = Pack::open(dir.clone()).unwrap();
            let (mut writer, _jobs) = work.unwrap();
            writer.append(&[1; 16], &blob(1, 100)).unwrap();
            writer.append(&[2; 16], &blob(2, 100)).unwrap();
        }
        // The last record is cut, a byte of the first blob is another.
        let index = dir.join("index.bin");
        let bytes = std::fs::read(&index).unwrap();
        std::fs::write(&index, &bytes[..RECORD + 7]).unwrap();
        let segment = segment_path(&dir, 0);
        let mut data = std::fs::read(&segment).unwrap();
        data[5] ^= 1;
        std::fs::write(&segment, data).unwrap();
        let (pack, work) = Pack::open(dir.clone()).unwrap();
        assert_eq!(pack.get(&[1; 16]), None);
        assert_eq!(pack.get(&[2; 16]), None);
        // What is appended now is found by the next run.
        let (mut writer, jobs) = work.unwrap();
        writer.append(&[3; 16], &blob(3, 10)).unwrap();
        drop((writer, jobs, pack));
        let (pack, _work) = Pack::open(dir.clone()).unwrap();
        assert_eq!(pack.get(&[3; 16]), Some(blob(3, 10)));
        let _ = std::fs::remove_dir_all(dir);
    }
}

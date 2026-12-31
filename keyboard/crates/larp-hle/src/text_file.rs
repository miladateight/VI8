//! The player's text files (`native-bindings.ini`, `native-input.ini`). An editor may save them as ANSI (an accented
//! comment), UTF-8 with a mark, or "Unicode": each reads as text, and what is written back is UTF-8.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use windows_sys::Win32::Globalization::{GetACP, MultiByteToWideChar};

/// The file's text, without a byte order mark.
pub fn load(path: &Path) -> std::io::Result<String> {
    std::fs::read(path).map(|bytes| decode(&bytes))
}

/// Whether `path` wants its defaults written: it is missing, or holds nothing (a write cut short by a crash or a
/// power cut). One with only comments, or one that cannot be read, stays as it is.
pub fn needs_defaults(path: &Path) -> bool {
    match load(path) {
        Ok(text) => text.chars().all(|c| c.is_whitespace() || c == '\0'),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

/// Puts `text` in the file at `path`, whole or not at all.
pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
    write_if(path, text, || Ok(()))
}

/// Writes and flushes a file of its own beside `path`, then puts it in its place if `check` allows.
pub(crate) fn write_if(path: &Path, text: &str, mut check: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    use std::io::Write as _;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let new = path.with_extension(format!("ini.{}.{id}.new", std::process::id()));
    let mut file = std::fs::File::create_new(&new)?;
    let result = (|| {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        crate::settings::while_busy(|| {
            check()?;
            std::fs::rename(&new, path)
        })
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(new);
    }
    result
}

fn decode(bytes: &[u8]) -> String {
    // Notepad's "Unicode".
    if let Some(wide) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return String::from_utf16_lossy(&wide.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>());
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    // Line by line, so that one ANSI line does not spoil the UTF-8 of the others.
    bytes.split_inclusive(|&b| b == b'\n').map(|line| std::str::from_utf8(line).map_or_else(|_| ansi(line), str::to_owned)).collect()
}

/// `line` in Windows' own code page.
fn ansi(line: &[u8]) -> String {
    // SAFETY: a question about the system.
    let page = match unsafe { GetACP() } {
        // Windows set to UTF-8, which these bytes are not: the western one.
        65001 => 1252,
        page => page,
    };
    // Never more UTF-16 units than bytes.
    let mut wide = vec![0u16; line.len()];
    let len = i32::try_from(line.len()).unwrap_or(0);
    // SAFETY: `len` bytes in, room for as many units out.
    let n = unsafe { MultiByteToWideChar(page, 0, line.as_ptr(), len, wide.as_mut_ptr(), len) };
    match usize::try_from(n) {
        Ok(n) if n > 0 => String::from_utf16_lossy(&wide[..n]),
        _ => String::from_utf8_lossy(line).into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_file_wants_its_defaults_and_a_write_replaces_it() {
        let dir = std::env::temp_dir().join(format!("text-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("native-bindings.ini");
        assert!(needs_defaults(&path), "missing");
        for empty in [&b""[..], b" \r\n\t", b"\0\0\0\0", b"\xEF\xBB\xBF"] {
            std::fs::write(&path, empty).unwrap();
            assert!(needs_defaults(&path), "{empty:?}");
        }
        for kept in ["# nothing of mine\n", "A =\n"] {
            write(&path, kept).unwrap();
            assert!(!needs_defaults(&path), "{kept:?}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), kept);
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nothing left beside it");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_reads_however_it_was_saved() {
        assert_eq!(decode("# é\r\nA = B\r\n".as_bytes()), "# é\r\nA = B\r\n");
        assert_eq!(decode(b"\xEF\xBB\xBFA = B\n"), "A = B\n");
        assert_eq!(decode(b"\xFF\xFEA\0=\0B\0"), "A=B");
        // ANSI: what the accent becomes is the system's code page, the rest stays.
        let text = decode(b"# caf\xE9\r\nA = B\r\n");
        assert!(text.starts_with("# caf") && text.ends_with("\r\nA = B\r\n"), "{text}");
        // SAFETY: a question about the system.
        if matches!(unsafe { GetACP() }, 1252 | 65001) {
            assert_eq!(text, "# café\r\nA = B\r\n");
            assert_eq!(decode(b"# \xC3\xA9\n# \xE9\n"), "# é\n# é\n");
        }
    }
}

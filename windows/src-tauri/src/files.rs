// The file shelf. Anything dropped on DeX, or copied in Explorer while the
// clipboard watcher is on (clip.rs), is copied into %LOCALAPPDATA%\DeX\shelf.
// The original is never touched, and the copy stays until the user deletes it
// from the notes — nothing sweeps this folder.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::settings;

/// A file bigger than this is refused (it would be copied on every drop).
const MAX_COPY_BYTES: u64 = 300_000_000;
/// The limit for a file that arrives through the page's own drag and drop (it travels as base64).
const MAX_DROP_BYTES: usize = 40_000_000;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DroppedFile {
    pub name: String,
    pub path: String,
    pub size: u64,
}

pub fn shelf_dir() -> PathBuf {
    settings::local_dir().join("shelf")
}

/// True when `path` is a file inside the shelf (the only place DeX opens, copies or deletes from).
pub fn in_shelf(path: &str) -> bool {
    let (Ok(shelf), Ok(file)) = (std::fs::canonicalize(shelf_dir()), std::fs::canonicalize(path)) else {
        return false;
    };
    file.starts_with(shelf)
}

fn clean_name(name: &str) -> String {
    // A bare file name: whatever folders the source had are dropped.
    let clean: String = name
        .rsplit(|c| c == '/' || c == '\\')
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        .collect();
    let clean = clean.trim().trim_matches('.').to_string();
    if clean.is_empty() {
        "file".to_string()
    } else {
        clean
    }
}

/// A free name in the shelf: `name`, then `name (2)`, `name (3)` …
fn free_path(dir: &Path, name: &str) -> PathBuf {
    let dest = dir.join(name);
    if !dest.exists() {
        return dest;
    }
    let path = Path::new(name);
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = path.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
    for i in 2..10_000 {
        let candidate = dir.join(format!("{stem} ({i}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    dest
}

fn prepare_dir() -> Result<PathBuf, String> {
    let dir = shelf_dir();
    crate::platform::ensure_private_dir(&settings::local_dir()).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Copies a file on this PC into the shelf and reports where the copy is.
pub fn ingest(source: &str) -> Result<DroppedFile, String> {
    let src = Path::new(source);
    let meta = std::fs::metadata(src).map_err(|e| format!("Faylı oxumaq alınmadı ({source}): {e}"))?;
    if meta.is_dir() {
        return Err("Qovluqları hələ atmaq olmur.".into());
    }
    if meta.len() > MAX_COPY_BYTES {
        return Err("Fayl çox böyükdür (limit 300 MB).".into());
    }
    let dir = prepare_dir()?;
    let name = clean_name(&src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    let dest = free_path(&dir, &name);
    std::fs::copy(src, &dest).map_err(|e| format!("Kopyalamaq alınmadı: {e}"))?;
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or(name);
    Ok(DroppedFile { name, path: dest.to_string_lossy().to_string(), size: meta.len() })
}

fn base64_decode(data: &str) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::with_capacity(data.len() / 4 * 3);
    let mut acc: u32 = 0;
    let mut bits = 0;
    for c in data.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return Err("Fayl məlumatı düzgün deyil".into()),
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8 & 0xFF);
        }
    }
    Ok(out)
}

/// A file that came through the page's own drag and drop: the page has its bytes
/// but not its path, so the copy in the shelf is made from the bytes.
pub fn ingest_bytes(name: &str, data: &str) -> Result<DroppedFile, String> {
    let bytes = base64_decode(data)?;
    if bytes.len() > MAX_DROP_BYTES {
        return Err("Fayl çox böyükdür (limit 40 MB).".into());
    }
    let dir = prepare_dir()?;
    let dest = free_path(&dir, &clean_name(name));
    std::fs::write(&dest, &bytes).map_err(|e| format!("Saxlamaq alınmadı: {e}"))?;
    let name = dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    Ok(DroppedFile { name, path: dest.to_string_lossy().to_string(), size: bytes.len() as u64 })
}

/// Deletes one file from the shelf. Anything outside the shelf is refused.
pub fn remove(path: &str) -> bool {
    if !in_shelf(path) {
        return false;
    }
    std::fs::remove_file(path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_decodes() {
        assert_eq!(base64_decode("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(base64_decode("TWE=").unwrap(), b"Ma");
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("C:\\a\\b\\note.txt"), "note.txt");
        assert_eq!(clean_name("a<b>:c.txt"), "abc.txt");
        assert_eq!(clean_name("..."), "file");
    }

    #[test]
    fn free_path_never_overwrites() {
        let tmp = std::env::temp_dir().join(format!("dex-shelf-test-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("note.txt"), b"a").unwrap();
        let next = free_path(&tmp, "note.txt");
        assert_eq!(next.file_name().unwrap().to_string_lossy(), "note (2).txt");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

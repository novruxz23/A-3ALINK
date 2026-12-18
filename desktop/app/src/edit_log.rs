// SPDX-License-Identifier: GPL-3.0-or-later
//! Edit mode's change log: while edit mode is on, every change the user makes
//! (a text renamed, a menu entry hidden, a setting changed) is appended as a
//! line to `NectarLink-degisiklik-kaydi.txt` on the desktop, so the file can
//! be sent along to describe exactly what was changed.

use std::{
    io::Write,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::Value;

const LOG_NAME: &str = "NectarLink-degisiklik-kaydi.txt";
const OVERRIDES_NAME: &str = "edit-overrides.json";

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// The settings as of the last save, to see what a save changed.
static LAST_SETTINGS: Mutex<Option<Value>> = Mutex::new(None);

pub fn set_active(on: bool) {
    let was = ACTIVE.swap(on, Ordering::SeqCst);
    if was != on {
        append(if on { "DUZENLEME MODU ACILDI" } else { "DUZENLEME MODU KAPANDI" });
    }
}

pub fn is_active() -> bool {
    ACTIVE.load(Ordering::SeqCst)
}

/// The log: on the desktop, or in the app's data folder when there is none.
pub fn log_path() -> PathBuf {
    dirs::desktop_dir()
        .or_else(|| crate::core_host::try_data_dir().map(std::path::Path::to_path_buf))
        .unwrap_or_else(std::env::temp_dir)
        .join(LOG_NAME)
}

/// Where the edits themselves (renamed texts, hidden menu entries) are kept.
pub fn overrides_path() -> Option<PathBuf> {
    crate::core_host::try_data_dir().map(|d| d.join(OVERRIDES_NAME))
}

/// Adds one line to the log, stamped with the current time (UTC).
pub fn append(line: &str) {
    let line = line.replace(['\r', '\n'], " ");
    let stamped = format!("[{}] {line}\n", utc_stamp());
    let result = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path())
        .and_then(|mut f| f.write_all(stamped.as_bytes()));
    if let Err(e) = result {
        tracing::warn!(error = %e, "can't write the edit log");
    }
}

/// Called with every saved settings value: while edit mode is on, logs each
/// setting that differs from the previous save.
pub fn note_settings(now: &Value) {
    let mut last = LAST_SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    if is_active()
        && let (Some(old), Value::Object(new)) = (last.as_ref(), now)
    {
        for (key, value) in new {
            // Window position and size change with every drag; not worth logging.
            if key.starts_with("window") {
                continue;
            }
            let before = old.get(key);
            if before != Some(value) {
                let shown = |v: Option<&Value>| v.map_or_else(|| "-".to_owned(), short);
                append(&format!("AYAR  {key}: {} -> {}", shown(before), short(value)));
            }
        }
    }
    *last = Some(now.clone());
}

fn short(v: &Value) -> String {
    let s = v.to_string();
    if s.chars().count() > 120 { format!("{}...", s.chars().take(120).collect::<String>()) } else { s }
}

/// `2026-12-04 13:05:09 UTC` from the system clock.
fn utc_stamp() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rem = secs % 86_400;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamp_has_expected_shape() {
        let s = utc_stamp();
        assert_eq!(s.len(), "2026-12-04 13:05:09 UTC".len());
        assert!(s.ends_with(" UTC"));
    }

    #[test]
    fn short_truncates_long_values() {
        let long = Value::String("x".repeat(500));
        assert!(short(&long).ends_with("..."));
    }
}

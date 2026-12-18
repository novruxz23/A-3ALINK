// Reads the toast notifications Windows has received (WhatsApp, Telegram, Discord,
// Instagram, mail ...) from its own notification database, and tells the island,
// which then offers a "Cavab ver" card. DeX writes the reply in the app itself.
//
// The database is read from a copy, so Windows is never disturbed. Notifications
// that were already there at start-up are not announced.

use std::path::PathBuf;
use std::time::Duration;

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::island::WINDOW_LABEL;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct IncomingMessage {
    pub id: i64,
    /// The app's Windows id, e.g. "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App".
    pub app_id: String,
    /// A readable version of it.
    pub app: String,
    pub title: String,
    pub body: String,
}

fn source_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Microsoft").join("Windows").join("Notifications"))
}

fn copy_db() -> Option<PathBuf> {
    let src = source_dir()?;
    let dst_dir = std::env::temp_dir().join("dex-notif");
    std::fs::create_dir_all(&dst_dir).ok()?;
    let mut ok = false;
    for ext in ["", "-wal", "-shm"] {
        let from = src.join(format!("wpndatabase.db{ext}"));
        let to = dst_dir.join(format!("wpndatabase.db{ext}"));
        if from.exists() {
            if std::fs::copy(&from, &to).is_ok() && ext.is_empty() {
                ok = true;
            }
        } else {
            let _ = std::fs::remove_file(&to);
        }
    }
    if ok {
        Some(dst_dir.join("wpndatabase.db"))
    } else {
        None
    }
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&#10;", "\n")
        .replace("&amp;", "&")
}

/// The <text> lines of a toast payload: the first is the title, the rest the message.
fn texts(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<text") {
        let after = &rest[i + 5..];
        // "<text>" or "<text id=\"1\">", not "<textBox" or a self-closing tag.
        let Some(gt) = after.find('>') else { break };
        let tag_rest = &after[..gt];
        let is_text_tag = tag_rest.is_empty() || tag_rest.starts_with(' ');
        if !is_text_tag || tag_rest.ends_with('/') {
            rest = &after[gt..];
            continue;
        }
        let inner = &after[gt + 1..];
        let Some(end) = inner.find("</text>") else { break };
        let t = unescape(inner[..end].trim());
        if !t.is_empty() {
            out.push(t);
        }
        rest = &inner[end + 7..];
    }
    out
}

fn pretty_app(app_id: &str) -> String {
    let base = app_id.split('!').next().unwrap_or(app_id);
    let base = base.split('_').next().unwrap_or(base);
    let mut parts: Vec<&str> = base.split('.').collect();
    // "5319275A.WhatsAppDesktop": the publisher prefix carries digits and says nothing.
    if parts.len() > 1 && parts[0].chars().any(|c| c.is_ascii_digit()) {
        parts.remove(0);
    }
    parts.join(" ")
}

fn is_noise(app_id: &str) -> bool {
    let l = app_id.to_lowercase();
    l.contains("windows.systemtoast")
        || l.starts_with("microsoft.windows.")
        || l.contains("securityandmaintenance")
        || l.contains("dex")
}

fn read_new(since: i64) -> Option<(i64, Vec<IncomingMessage>)> {
    let path = copy_db()?;
    let conn = Connection::open(&path).ok()?;
    let max: i64 = conn
        .query_row("SELECT COALESCE(MAX(Id), 0) FROM Notification", [], |r| r.get(0))
        .ok()?;
    if since < 0 {
        return Some((max, Vec::new()));
    }
    let mut stmt = conn
        .prepare(
            "SELECT n.Id, h.PrimaryId, n.Payload FROM Notification n \
             JOIN NotificationHandler h ON n.HandlerId = h.RecordId \
             WHERE n.Id > ?1 AND n.Type = 'toast' ORDER BY n.Id",
        )
        .ok()?;
    let rows = stmt
        .query_map([since], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<Vec<u8>>>(2)?))
        })
        .ok()?;
    let mut found = Vec::new();
    for row in rows.flatten() {
        let (id, app_id, payload) = row;
        if is_noise(&app_id) {
            continue;
        }
        let xml = String::from_utf8_lossy(&payload.unwrap_or_default()).to_string();
        let mut lines = texts(&xml);
        if lines.is_empty() {
            continue;
        }
        let title = lines.remove(0);
        let body = lines.join("\n");
        found.push(IncomingMessage { id, app: pretty_app(&app_id), app_id, title, body });
    }
    Some((max.max(since), found))
}

// ── Hiding Windows' own banner ───────────────────────────────────────────────
//
// The notification is still delivered (it lands in the Action Center and in the
// database above), only its pop-up banner is switched off per app, so the first
// thing the user sees is DeX's card at the top. Turning the option off puts every
// banner back; the apps changed are listed in banners.txt for that.

const SETTINGS_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";

fn reg(args: &[&str]) -> Option<String> {
    let mut cmd = std::process::Command::new("reg.exe");
    cmd.args(args);
    crate::extract::hide_window(&mut cmd);
    let out = cmd.output().ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        None
    }
}

fn banners_file() -> PathBuf {
    crate::settings::local_dir().join("banners.txt")
}

fn hidden_apps() -> Vec<String> {
    std::fs::read_to_string(banners_file())
        .map(|t| t.lines().map(str::to_string).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}

fn hide_banner(app_id: &str) {
    if is_noise(app_id) || app_id.to_lowercase().starts_with("windows.") {
        return;
    }
    let key = format!(r"{SETTINGS_KEY}\{app_id}");
    // Already off (by the user or by us earlier): nothing to change or to restore later.
    if let Some(text) = reg(&["query", &key, "/v", "ShowBanner"]) {
        if text.contains("0x0") {
            return;
        }
    }
    if reg(&["add", &key, "/v", "ShowBanner", "/t", "REG_DWORD", "/d", "0", "/f"]).is_some() {
        record(app_id);
    }
}

fn record(app_id: &str) {
    let mut list = hidden_apps();
    if !list.iter().any(|a| a == app_id) {
        list.push(app_id.to_string());
        if let Some(dir) = banners_file().parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(banners_file(), list.join("\n"));
    }
}

/// One PowerShell process for all apps (hundreds of reg.exe launches were slow and heavy).
fn hide_all_known() {
    let script = r#"$base = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings'
Get-ChildItem $base -ErrorAction SilentlyContinue | ForEach-Object {
  $id = $_.PSChildName
  if ($id -like 'Windows.*' -or $id -like 'Microsoft.Windows.*' -or $id -like '*dex*') { return }
  $cur = (Get-ItemProperty -LiteralPath $_.PSPath -Name ShowBanner -ErrorAction SilentlyContinue).ShowBanner
  if ($cur -eq 0) { return }
  Set-ItemProperty -LiteralPath $_.PSPath -Name ShowBanner -Value 0 -Type DWord
  $id
}"#;
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]);
    crate::extract::hide_window(&mut cmd);
    let Ok(out) = cmd.output() else { return };
    for id in String::from_utf8_lossy(&out.stdout).lines() {
        let id = id.trim();
        if !id.is_empty() {
            record(id);
        }
    }
}

fn restore_banners() {
    for id in hidden_apps() {
        let key = format!(r"{SETTINGS_KEY}\{id}");
        let _ = reg(&["delete", &key, "/v", "ShowBanner", "/f"]);
    }
    let _ = std::fs::remove_file(banners_file());
}

/// Turns the banner hiding on or off for every app that has shown notifications.
pub fn apply(on: bool) {
    std::thread::spawn(move || {
        if on {
            hide_all_known();
        } else {
            restore_banners();
        }
    });
}

/// Size and time of the database files: when nothing changed there is nothing to read.
fn signature() -> Option<(u64, u128, u64, u128)> {
    fn one(path: &std::path::Path) -> (u64, u128) {
        match std::fs::metadata(path) {
            Ok(m) => {
                let t = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                (m.len(), t)
            }
            Err(_) => (0, 0),
        }
    }
    let dir = source_dir()?;
    let db = one(&dir.join("wpndatabase.db"));
    if db.0 > 300_000_000 {
        return None; // far too big to copy over and over
    }
    let wal = one(&dir.join("wpndatabase.db-wal"));
    Some((db.0, db.1, wal.0, wal.1))
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        // Let the island come up first: nothing here is needed in the first seconds.
        std::thread::sleep(Duration::from_secs(10));
        let mut last: i64 = -1;
        let mut last_sig: Option<(u64, u128, u64, u128)> = None;
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        loop {
            std::thread::sleep(Duration::from_secs(3));
            let sig = signature();
            if sig.is_none() || (last >= 0 && sig == last_sig) {
                continue;
            }
            last_sig = sig;
            let Some((max, found)) = read_new(last) else { continue };
            last = max;
            let catching = crate::settings::load().catch_notifications;
            for m in found {
                // An app that notifies for the first time: hide its banner from now on.
                if catching && seen.insert(m.app_id.clone()) {
                    hide_banner(&m.app_id);
                }
                let _ = app.emit_to(WINDOW_LABEL, "dex-message", m);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_title_and_body_from_a_toast() {
        let xml = r#"<toast><visual><binding template="ToastGeneric"><text>Ali</text><text id="2">Salam, n&#601; edirs&#601;n?</text><image src="x"/></binding></visual></toast>"#;
        let t = texts(xml);
        assert_eq!(t[0], "Ali");
        assert!(t[1].starts_with("Salam"));
    }

    #[test]
    fn app_names_lose_the_publisher_prefix() {
        assert_eq!(pretty_app("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"), "WhatsAppDesktop");
        assert_eq!(pretty_app("Telegram.Desktop"), "Telegram Desktop");
    }

    #[test]
    fn system_toasts_are_skipped() {
        assert!(is_noise("Windows.SystemToast.SecurityAndMaintenance"));
        assert!(!is_noise("Telegram.Desktop"));
    }
}

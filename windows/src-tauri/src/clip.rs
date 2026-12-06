// Clipboard watcher: what the user copies lands in DeX's notes.
//
//  * files copied in Explorer (Ctrl+C on a file) → the island copies each one into
//    the shelf (files.rs) and lists it in the notes;
//  * copied text, only when the user switched that on.
//
// A small PowerShell loop (STA, as the clipboard needs) prints one line per change;
// it looks at the clipboard every 700 ms and does nothing else. It stops when DeX
// stops, so it never outlives the program. Nothing leaves this PC.

use std::process::Command;

#[cfg(windows)]
mod imp {
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Mutex;

    use serde::Serialize;
    use tauri::{AppHandle, Emitter};

    static CHILD: Mutex<Option<Child>> = Mutex::new(None);
    static GENERATION: AtomicU64 = AtomicU64::new(0);

    const SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
Add-Type -AssemblyName System.Windows.Forms
$lastFiles = ''
$lastText = ''
while ($true) {
  Start-Sleep -Milliseconds 700
  try { [System.Diagnostics.Process]::GetProcessById($PARENT) | Out-Null } catch { exit }
  try {
    if ($FILES -eq 1 -and [System.Windows.Forms.Clipboard]::ContainsFileDropList()) {
      $list = [System.Windows.Forms.Clipboard]::GetFileDropList()
      $key = ($list -join '|')
      if ($key -ne $lastFiles) {
        $lastFiles = $key
        foreach ($f in $list) { [Console]::Out.WriteLine('F' + [char]9 + $f) }
        [Console]::Out.WriteLine('E')
        [Console]::Out.Flush()
      }
    } else {
      $lastFiles = ''
    }
    if ($TEXT -eq 1 -and [System.Windows.Forms.Clipboard]::ContainsText() -and -not [System.Windows.Forms.Clipboard]::ContainsFileDropList()) {
      $t = [System.Windows.Forms.Clipboard]::GetText()
      if ($t -and $t -cne $lastText -and $t.Length -le 20000) {
        $lastText = $t
        $b = [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($t))
        [Console]::Out.WriteLine('T' + [char]9 + $b)
        [Console]::Out.Flush()
      }
    }
  } catch {}
}
"#;

    #[derive(Serialize, Clone)]
    #[serde(rename_all = "camelCase")]
    struct ClipEvent {
        /// "files" or "text"
        kind: &'static str,
        paths: Vec<String>,
        text: String,
    }

    fn kill_child() {
        if let Some(mut child) = CHILD.lock().unwrap().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    pub fn stop() {
        GENERATION.fetch_add(1, Ordering::SeqCst);
        kill_child();
    }

    /// Starts (or restarts) the watcher with the given switches; both off just stops it.
    pub fn set(app: AppHandle, files: bool, text: bool) {
        stop();
        if !files && !text {
            return;
        }
        let generation = GENERATION.load(Ordering::SeqCst);
        let script = format!(
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $PARENT = {}; $FILES = {}; $TEXT = {}; {SCRIPT}",
            std::process::id(),
            if files { 1 } else { 0 },
            if text { 1 } else { 0 },
        );
        let utf16: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let encoded = crate::b64::base64_for(&utf16);
        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-ExecutionPolicy",
            "Bypass",
            "-EncodedCommand",
            encoded.as_str(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        crate::extract::hide_window(&mut cmd);
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(err) => {
                crate::log::line(format!("clipboard watcher did not start: {err}"));
                return;
            }
        };
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            return;
        };
        *CHILD.lock().unwrap() = Some(child);

        std::thread::spawn(move || {
            let shelf = crate::files::shelf_dir().to_string_lossy().to_lowercase();
            let mut batch: Vec<String> = Vec::new();
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if GENERATION.load(Ordering::SeqCst) != generation {
                    return;
                }
                let line = line.trim_start_matches('\u{feff}').trim_end_matches(['\r', '\n']).to_string();
                if let Some(path) = line.strip_prefix("F\t") {
                    // What DeX itself put on the clipboard (the Copy button) is not captured again.
                    if !path.is_empty() && !path.to_lowercase().starts_with(&shelf) {
                        batch.push(path.to_string());
                    }
                } else if line == "E" {
                    if !batch.is_empty() {
                        let paths = std::mem::take(&mut batch);
                        let _ = app.emit_to(
                            crate::island::WINDOW_LABEL,
                            "dex-clip",
                            ClipEvent { kind: "files", paths, text: String::new() },
                        );
                    }
                } else if let Some(b64) = line.strip_prefix("T\t") {
                    if let Some(text) = decode_text(b64) {
                        let _ = app.emit_to(
                            crate::island::WINDOW_LABEL,
                            "dex-clip",
                            ClipEvent { kind: "text", paths: Vec::new(), text },
                        );
                    }
                }
            }
        });
    }

    /// base64 → UTF-8 text (the page cannot be trusted with raw clipboard bytes, and neither can a console line).
    fn decode_text(b64: &str) -> Option<String> {
        let mut out: Vec<u8> = Vec::with_capacity(b64.len() / 4 * 3);
        let mut acc: u32 = 0;
        let mut bits = 0;
        for c in b64.bytes() {
            let v = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                b'=' => continue,
                _ => return None,
            };
            acc = (acc << 6) | v as u32;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((acc >> bits) as u8 & 0xFF);
            }
        }
        String::from_utf8(out).ok()
    }
}

#[cfg(windows)]
pub use imp::{set, stop};

#[cfg(not(windows))]
pub fn set(_app: tauri::AppHandle, _files: bool, _text: bool) {}

#[cfg(not(windows))]
pub fn stop() {}

/// Puts files from the shelf back on the clipboard as a file list, so Ctrl+V pastes
/// them anywhere (Explorer, mail, a chat). Only shelf files are accepted.
pub fn put_files(paths: &[String]) -> bool {
    let ok: Vec<&String> = paths.iter().filter(|p| crate::files::in_shelf(p)).collect();
    if ok.is_empty() {
        return false;
    }
    let joined = ok.iter().map(|p| p.as_str()).collect::<Vec<_>>().join("\n");
    let script = "Set-Clipboard -LiteralPath ($env:DEX_PATHS -split \"`n\")";
    let utf16: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let encoded = crate::b64::base64_for(&utf16);
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-STA", "-ExecutionPolicy", "Bypass", "-EncodedCommand", encoded.as_str()])
        .env("DEX_PATHS", joined);
    crate::extract::hide_window(&mut cmd);
    matches!(cmd.status(), Ok(s) if s.success())
}

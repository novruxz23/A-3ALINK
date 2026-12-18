// The mouse button of the island: the pointer glows, the user clicks ONE thing
// (a site, a word, a sentence, a button ...) and DeX gets only that.
//
// A small PowerShell helper draws the glow around the pointer on the whole
// desktop and reads the clicked item through Windows UI Automation.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter};

static APP: OnceLock<AppHandle> = OnceLock::new();
static CHILD: Mutex<Option<Child>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(0);

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Picked {
    /// What was clicked: the sentence, the label, the link text ...
    pub text: String,
    /// word, text, link, image, button, field, item or empty
    pub kind: String,
    /// The single word under the click, when there is one.
    pub word: String,
    /// The window or program it was in.
    pub app: String,
    pub title: String,
    pub url: String,
}

pub fn init(app: AppHandle) {
    let _ = APP.set(app);
}

fn emit(event: &str, payload: impl Serialize + Clone) {
    if let Some(app) = APP.get() {
        let _ = app.emit_to(crate::island::WINDOW_LABEL, event, payload);
    }
}

fn kill_helper() {
    if let Some(mut child) = CHILD.lock().unwrap().take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// The user pressed the mouse button again (or Esc): stop looking for a click.
pub fn cancel() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    kill_helper();
    emit("dex-pick-end", true);
}

fn text_of(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn picked_from_desktop(v: &Value) -> Picked {
    let value = text_of(v, "value");
    let line = text_of(v, "text");
    let name = text_of(v, "name");
    let text = [value, line, name]
        .into_iter()
        .find(|t| !t.is_empty())
        .unwrap_or_default();
    let kind = text_of(v, "type").to_lowercase();
    Picked {
        text: text.chars().take(400).collect(),
        kind: if kind.is_empty() { "item".into() } else { kind },
        word: String::new(),
        app: crate::foreground::describe().unwrap_or_default(),
        title: String::new(),
        url: String::new(),
    }
}

fn finish(mut picked: Picked) {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    kill_helper();
    if picked.text.is_empty() {
        picked.kind = "empty".into();
    }
    emit("dex-pick", picked);
}

const HELPER: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
Add-Type -AssemblyName System.Windows.Forms,System.Drawing,UIAutomationClient,UIAutomationTypes,WindowsBase
Add-Type -ReferencedAssemblies System.Windows.Forms,System.Drawing -TypeDefinition @"
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Runtime.InteropServices;
using System.Windows.Forms;
public class DexGlow : Form {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int k);
  protected override CreateParams CreateParams {
    get { CreateParams p = base.CreateParams; p.ExStyle |= 0x80 | 0x20 | 0x08000000; return p; }
  }
  protected override bool ShowWithoutActivation { get { return true; } }
  public DexGlow() {
    FormBorderStyle = FormBorderStyle.None;
    ShowInTaskbar = false;
    TopMost = true;
    StartPosition = FormStartPosition.Manual;
    Size = new Size(104, 104);
    BackColor = Color.Black;
    TransparencyKey = Color.Black;
    DoubleBuffered = true;
  }
  protected override void OnPaint(PaintEventArgs e) {
    Graphics g = e.Graphics;
    g.SmoothingMode = SmoothingMode.AntiAlias;
    for (int i = 0; i < 12; i++) {
      float t = i / 11f;
      int cr = (int)(50 + 150 * t), cg = (int)(25 + 150 * t), cb = (int)(110 + 143 * t);
      float rad = 50 - i * 2.6f;
      using (Pen pen = new Pen(Color.FromArgb(cr, cg, cb), 3f)) {
        g.DrawEllipse(pen, 52 - rad, 52 - rad, rad * 2, rad * 2);
      }
    }
  }
}
// A pupil's pick locks the screen: this nearly clear sheet takes the click, so
// nothing underneath is pressed or opened — the click only chooses a piece of text.
public class DexLock : Form {
  protected override bool ShowWithoutActivation { get { return true; } }
  public DexLock() {
    FormBorderStyle = FormBorderStyle.None;
    ShowInTaskbar = false;
    TopMost = true;
    StartPosition = FormStartPosition.Manual;
    BackColor = Color.Black;
    Opacity = 0.10;
    Cursor = Cursors.Cross;
  }
}
"@
[void][DexGlow]::SetProcessDPIAware()
$lockForm = $null
if ($LOCK -eq 1) {
  $lockForm = New-Object DexLock
  $lockForm.Bounds = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $lockForm.Show()
}

function Grab($x, $y) {
  $r = @{ x = $x; y = $y; name = ''; type = ''; value = ''; text = '' }
  try {
    $pt = New-Object System.Windows.Point($x, $y)
    $e = [System.Windows.Automation.AutomationElement]::FromPoint($pt)
    $r.name = [string]$e.Current.Name
    $r.type = ([string]$e.Current.ControlType.ProgrammaticName) -replace '^ControlType\.', ''
    try { $r.value = [string]($e.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)).Current.Value } catch {}
    try {
      $tp = $e.GetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern)
      $rg = $tp.RangeFromPoint($pt)
      $rg.ExpandToEnclosingUnit([System.Windows.Automation.Text.TextUnit]::Line)
      $r.text = [string]$rg.GetText(400)
    } catch {}
  } catch {}
  $r
}

$f = New-Object DexGlow
$f.Show()
$was = $true
$clock = [System.Diagnostics.Stopwatch]::StartNew()
while ($true) {
  $p = [System.Windows.Forms.Cursor]::Position
  $f.Location = New-Object System.Drawing.Point(($p.X - 52), ($p.Y - 52))
  [System.Windows.Forms.Application]::DoEvents()
  $down = ([DexGlow]::GetAsyncKeyState(1) -band 0x8000) -ne 0
  if ([DexGlow]::GetAsyncKeyState(27) -band 0x8000) { [Console]::Out.WriteLine('CANCEL'); break }
  if ($down -and -not $was) {
    if ($lockForm) { $lockForm.Hide(); [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 80 }
    $f.Hide()
    $g = Grab $p.X $p.Y
    [Console]::Out.WriteLine('CLICK ' + ($g | ConvertTo-Json -Compress))
    break
  }
  $was = $down
  if ($clock.ElapsedMilliseconds -gt 120000) { [Console]::Out.WriteLine('CANCEL'); break }
  Start-Sleep -Milliseconds 10
}
$f.Close()
if ($lockForm) { $lockForm.Close() }
"#;

/// The pointer starts to glow and the next click is captured.
/// `lock`: cover the screen with a nearly clear sheet so the click presses nothing underneath.
pub fn start(lock: bool) -> Result<(), String> {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    kill_helper();
    let generation = GENERATION.load(Ordering::SeqCst);

    let full = format!("[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $LOCK = {}; {HELPER}", if lock { 1 } else { 0 });
    let utf16: Vec<u8> = full.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let encoded = crate::b64::base64_for(&utf16);
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-EncodedCommand",
        encoded.as_str(),
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    crate::extract::hide_window(&mut cmd);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("cannot start the pointer helper: {e}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "no output from the pointer helper".to_string())?;
    *CHILD.lock().unwrap() = Some(child);

    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if GENERATION.load(Ordering::SeqCst) != generation {
                return;
            }
            let line = line.trim().to_string();
            if line == "CANCEL" {
                cancel();
                return;
            }
            let Some(rest) = line.strip_prefix("CLICK ") else {
                continue;
            };
            let native: Value = serde_json::from_str(rest).unwrap_or(Value::Null);
            let picked = picked_from_desktop(&native);
            finish(picked);
            return;
        }
    });
    Ok(())
}

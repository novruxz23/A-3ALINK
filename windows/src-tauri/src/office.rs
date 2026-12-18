// Which Microsoft Office programs are really installed on this PC. Nothing is
// guessed: Windows is asked (the "App Paths" registry keys Office registers
// itself under), and the answer is whatever it says.

use serde::Serialize;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct OfficeApp {
    pub id: String,
    pub name: String,
    pub installed: bool,
}

const APPS: &[(&str, &str, &str)] = &[
    ("word", "Microsoft Word", "WINWORD.EXE"),
    ("excel", "Microsoft Excel", "EXCEL.EXE"),
    ("powerpoint", "Microsoft PowerPoint", "POWERPNT.EXE"),
    ("outlook", "Microsoft Outlook", "OUTLOOK.EXE"),
    ("access", "Microsoft Access", "MSACCESS.EXE"),
    ("onenote", "Microsoft OneNote", "ONENOTE.EXE"),
];

#[cfg(windows)]
fn registered(exe: &str) -> bool {
    use std::process::{Command, Stdio};
    let keys = [
        format!("HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{exe}"),
        format!("HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{exe}"),
        format!("HKCU\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{exe}"),
    ];
    for key in keys {
        let mut cmd = Command::new("reg");
        cmd.arg("query").arg(&key).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        crate::extract::hide_window(&mut cmd);
        if cmd.status().map(|s| s.success()).unwrap_or(false) {
            return true;
        }
    }
    false
}

#[cfg(not(windows))]
fn registered(_exe: &str) -> bool {
    false
}

pub fn status() -> Vec<OfficeApp> {
    APPS.iter()
        .map(|(id, name, exe)| OfficeApp { id: id.to_string(), name: name.to_string(), installed: registered(exe) })
        .collect()
}

/// Starts an Office program from its tile. Windows finds it by its registered name.
pub fn launch(id: &str) -> bool {
    let exe = match id {
        "word" => "winword",
        "excel" => "excel",
        "powerpoint" => "powerpnt",
        "outlook" => "outlook",
        "access" => "msaccess",
        "onenote" => "onenote",
        _ => return false,
    };
    #[cfg(windows)]
    {
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/C", "start", "", exe]);
        crate::extract::hide_window(&mut cmd);
        cmd.spawn().is_ok()
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        false
    }
}

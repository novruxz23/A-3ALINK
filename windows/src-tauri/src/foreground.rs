// Remembers the last window the user was working in that is not DeX itself.
//
// Typing in the chat field makes the island the foreground window, so "tell me
// about the program I'm in" has to look at what was in front just before that.
// A half-second poll is plenty for this.

use std::sync::Mutex;

#[derive(Clone)]
pub struct Foreground {
    pub hwnd: isize,
    pub pid: u32,
    pub title: String,
}

static LAST: Mutex<Option<Foreground>> = Mutex::new(None);

pub fn last() -> Option<Foreground> {
    LAST.lock().ok().and_then(|g| g.clone())
}

/// The title of that window, for prompts.
pub fn describe() -> Option<String> {
    last().map(|f| f.title)
}

#[cfg(windows)]
pub fn spawn_tracker() {
    use ::windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId};

    std::thread::spawn(|| {
        let own = std::process::id();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(500));
            unsafe {
                let hwnd = GetForegroundWindow();
                if hwnd.0.is_null() {
                    continue;
                }
                let mut pid: u32 = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid as *mut u32));
                if pid == 0 || pid == own {
                    continue;
                }
                let mut buf = [0u16; 512];
                let n = GetWindowTextW(hwnd, &mut buf);
                if n <= 0 {
                    continue;
                }
                let title = String::from_utf16_lossy(&buf[..n as usize]);
                if let Ok(mut g) = LAST.lock() {
                    *g = Some(Foreground { hwnd: hwnd.0 as isize, pid, title });
                }
            }
        }
    });
}

#[cfg(not(windows))]
pub fn spawn_tracker() {}

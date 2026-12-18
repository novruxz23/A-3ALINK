// SPDX-License-Identifier: GPL-3.0-or-later
//! Eşzamanlı mod ("simultaneous mode"): while it is on, the 1st PC's mouse is
//! copied to the 2nd PC at the same place on the screen (moves, left, right and
//! middle clicks, wheel), and a small always-on-top window at the top of the
//! 1st PC shows the 2nd PC's screen. A click inside that small window goes to
//! the 2nd PC only. The mode ends together with the small window when its X is
//! pressed, when it is turned off, or with Ctrl+F+G.
//!
//! It rides on the 2nd PC's screen sharing (`pc_mirror`, session 0): the 2nd
//! PC still asks its user for consent, and still needs "Remote mouse,
//! keyboard & Deck" to be on, exactly as when a phone controls it.

use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use nectarlink_core::DeviceId;

use crate::{
    core_host,
    mirror::{self, Window},
    state::Changes,
};

static RUNNING: AtomicBool = AtomicBool::new(false);
static STOPPING: AtomicBool = AtomicBool::new(false);
static TARGET: Mutex<Option<DeviceId>> = Mutex::new(None);

/// The 2nd PC the mode is working with, if it is on.
pub fn target() -> Option<DeviceId> {
    if !RUNNING.load(Ordering::SeqCst) {
        return None;
    }
    *TARGET.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether this build can copy the mouse (Windows only for now).
pub fn supported() -> bool {
    cfg!(windows)
}

/// Turns the mode on for `device` (the 2nd PC).
pub fn start(device: DeviceId) {
    if !supported() {
        tracing::warn!("simultaneous mode needs Windows");
        return;
    }
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    *TARGET.lock().unwrap_or_else(|e| e.into_inner()) = Some(device);
    // The 2nd PC's screen is shown in the small window; the mouse goes along with it.
    mirror::start(device);
    #[cfg(windows)]
    imp::spawn(device);
}

/// Turns the mode off: the mouse stops being copied and the small window closes.
pub fn stop() {
    let Some(device) = *TARGET.lock().unwrap_or_else(|e| e.into_inner()) else { return };
    if STOPPING.swap(true, Ordering::SeqCst) {
        return;
    }
    #[cfg(windows)]
    imp::release(device);
    // The window goes first, so it is never shown as a plain mirror on the way out.
    mirror::stop(Window::screen(device));
    RUNNING.store(false, Ordering::SeqCst);
    *TARGET.lock().unwrap_or_else(|e| e.into_inner()) = None;
    STOPPING.store(false, Ordering::SeqCst);
    core_host::host().hub.changed(Changes::MIRROR);
}

pub fn toggle(device: DeviceId) {
    if target().is_some() {
        stop();
    } else {
        start(device);
    }
}

#[cfg(windows)]
mod imp {
    #![allow(unsafe_code)]

    use std::{
        sync::{
            OnceLock,
            atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering},
        },
        time::{Duration, Instant},
    };

    use nectarlink_core::{DeviceId, MirrorInput, TouchAction, mirror_keys};
    use windows::Win32::{
        Foundation::{LPARAM, LRESULT, POINT, WPARAM},
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_F, VK_G},
            WindowsAndMessaging::{
                CallNextHookEx, DispatchMessageW, GA_ROOT, GetAncestor, GetSystemMetrics, GetWindowThreadProcessId,
                MSG, MSLLHOOKSTRUCT, PM_REMOVE, PeekMessageW, SM_CXSCREEN, SM_CYSCREEN, SetWindowsHookExW,
                TranslateMessage, UnhookWindowsHookEx, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_LBUTTONUP,
                WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP, WindowFromPoint,
            },
        },
    };

    use crate::mirror::{self, Phase, Window};

    /// The window being served has a picture (the 2nd PC said yes).
    static SHOWING: AtomicBool = AtomicBool::new(false);
    /// The left button went down over one of this app's own windows (the
    /// small screen, say): that press, and what follows until it is
    /// let go, stays on this PC.
    static OWN_PRESS: AtomicBool = AtomicBool::new(false);
    /// The 2nd PC was told the left button is down.
    static LEFT_DOWN: AtomicBool = AtomicBool::new(false);
    static LAST_MOVE_MS: AtomicU64 = AtomicU64::new(0);
    static LAST_X: AtomicI32 = AtomicI32::new(0);
    static LAST_Y: AtomicI32 = AtomicI32::new(0);

    fn now_ms() -> u64 {
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_millis() as u64
    }

    fn send(device: DeviceId, input: MirrorInput) {
        mirror::input(Window::screen(device), input);
    }

    /// Lets go of what the 2nd PC thinks is still held.
    pub fn release(device: DeviceId) {
        if LEFT_DOWN.swap(false, Ordering::SeqCst) {
            let x = f32::from_bits(LAST_X.load(Ordering::SeqCst) as u32);
            let y = f32::from_bits(LAST_Y.load(Ordering::SeqCst) as u32);
            send(device, MirrorInput::Touch { action: TouchAction::Up, x, y });
        }
        SHOWING.store(false, Ordering::SeqCst);
        OWN_PRESS.store(false, Ordering::SeqCst);
    }

    /// Whether `pt` is over a window of this app.
    fn over_own_window(pt: POINT) -> bool {
        // SAFETY: plain Win32 queries; a missing window gives a null handle, which they accept.
        unsafe {
            let hwnd = WindowFromPoint(pt);
            if hwnd.is_invalid() {
                return false;
            }
            let root = GetAncestor(hwnd, GA_ROOT);
            let mut pid = 0u32;
            GetWindowThreadProcessId(if root.is_invalid() { hwnd } else { root }, Some(&mut pid as *mut u32));
            pid == std::process::id()
        }
    }

    /// Where `pt` is on the main screen (0 to 1), or `None` when it is off it.
    fn fraction(pt: POINT) -> Option<(f32, f32)> {
        // SAFETY: plain Win32 queries.
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        if w <= 0 || h <= 0 || pt.x < 0 || pt.y < 0 || pt.x >= w || pt.y >= h {
            return None;
        }
        Some((pt.x as f32 / w as f32, pt.y as f32 / h as f32))
    }

    fn forward(device: DeviceId, message: u32, info: &MSLLHOOKSTRUCT) {
        let left_up = message == WM_LBUTTONUP;
        if left_up && OWN_PRESS.swap(false, Ordering::SeqCst) {
            return;
        }
        if OWN_PRESS.load(Ordering::SeqCst) || !SHOWING.load(Ordering::SeqCst) {
            return;
        }
        if message == WM_LBUTTONDOWN && over_own_window(info.pt) {
            OWN_PRESS.store(true, Ordering::SeqCst);
            return;
        }
        let Some((x, y)) = fraction(info.pt) else { return };
        if message == WM_MOUSEMOVE && now_ms().saturating_sub(LAST_MOVE_MS.load(Ordering::Relaxed)) < 8 {
            return;
        }
        // Over this app's own window (the small screen): that is for the 2nd PC
        // alone, through the window itself.
        if over_own_window(info.pt) {
            return;
        }
        LAST_X.store(x.to_bits() as i32, Ordering::SeqCst);
        LAST_Y.store(y.to_bits() as i32, Ordering::SeqCst);
        match message {
            WM_MOUSEMOVE => {
                LAST_MOVE_MS.store(now_ms(), Ordering::Relaxed);
                send(device, MirrorInput::Touch { action: TouchAction::Move, x, y });
            }
            WM_LBUTTONDOWN => {
                LEFT_DOWN.store(true, Ordering::SeqCst);
                send(device, MirrorInput::Touch { action: TouchAction::Down, x, y });
            }
            WM_LBUTTONUP => {
                LEFT_DOWN.store(false, Ordering::SeqCst);
                send(device, MirrorInput::Touch { action: TouchAction::Up, x, y });
            }
            WM_RBUTTONUP | WM_MBUTTONUP => {
                let key = if message == WM_RBUTTONUP { mirror_keys::RIGHT_CLICK } else { mirror_keys::MIDDLE_CLICK };
                send(device, MirrorInput::Touch { action: TouchAction::Move, x, y });
                send(device, MirrorInput::Key { key: key.to_owned() });
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let notches = ((info.mouseData >> 16) as i16) as f32 / 120.0;
                let (dx, dy) = if message == WM_MOUSEWHEEL { (0.0, -notches) } else { (notches, 0.0) };
                send(device, MirrorInput::Scroll { x, y, dx, dy });
            }
            _ => {}
        }
    }

    unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && lparam.0 != 0 {
            // SAFETY: for WH_MOUSE_LL, `lparam` points to a MSLLHOOKSTRUCT for the call's duration.
            let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
            // Input made by programs (remote control, this app) isn't copied.
            let injected = info.flags & 0x01 != 0;
            if !injected && let Ok(guard) = super::TARGET.try_lock() {
                if let Some(device) = *guard {
                    forward(device, wparam.0 as u32, info);
                }
            }
        }
        // SAFETY: passes the call on, unchanged.
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    fn key_down(vk: u16) -> bool {
        // SAFETY: plain Win32 query.
        (unsafe { GetAsyncKeyState(vk as i32) } as u16) & 0x8000 != 0
    }

    pub fn spawn(device: DeviceId) {
        let spawned = std::thread::Builder::new().name("sync-mode".into()).spawn(move || {
            // SAFETY: the hook is removed below, on this thread, before it ends.
            let hook = match unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0) } {
                Ok(hook) => hook,
                Err(e) => {
                    tracing::warn!(error = %e, "can't watch the mouse for simultaneous mode");
                    super::stop();
                    return;
                }
            };
            let mut msg = MSG::default();
            let window = Window::screen(device);
            let mut last_check = Instant::now() - Duration::from_secs(1);
            let mut combo_held = key_down(VK_CONTROL.0) && key_down(VK_F.0) && key_down(VK_G.0);
            while super::RUNNING.load(Ordering::SeqCst) {
                // SAFETY: a normal message pump; it lets the hook's calls come in.
                unsafe {
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
                // Ctrl+F+G ends it all, from anywhere.
                let combo = key_down(VK_CONTROL.0) && key_down(VK_F.0) && key_down(VK_G.0);
                if combo && !combo_held {
                    super::stop();
                    break;
                }
                combo_held = combo;
                if last_check.elapsed() >= Duration::from_millis(100) {
                    last_check = Instant::now();
                    match mirror::phase(&window) {
                        Some(Phase::Showing) => SHOWING.store(true, Ordering::SeqCst),
                        Some(Phase::Ended(_)) | None => {
                            super::stop();
                            break;
                        }
                        Some(_) => SHOWING.store(false, Ordering::SeqCst),
                    }
                }
                std::thread::sleep(Duration::from_millis(4));
            }
            // SAFETY: the hook is the one set above.
            unsafe {
                let _ = UnhookWindowsHookEx(hook);
            }
        });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "can't start simultaneous mode");
            super::stop();
        }
    }
}

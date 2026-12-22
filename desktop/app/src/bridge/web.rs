// SPDX-License-Identifier: GPL-3.0-or-later
//! `WebInfo`: QML singleton telling the Web page whether this build has the
//! browser engine, and how many requests the ad blocker has stopped.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type WebInfo = super::WebInfoRust;
    }

    unsafe extern "RustQt" {
        /// True when this build includes the browser engine.
        #[qinvokable]
        fn available(self: &WebInfo) -> bool;
        /// Requests the ad blocker has stopped since the app started.
        #[qinvokable]
        fn blocked(self: &WebInfo) -> i32;
        /// Puts the ad blocker on the engine's profile. The Web page calls it
        /// before it creates its view; the engine (and its extra process) isn't
        /// started until then, so the tray app stays small.
        #[qinvokable]
        fn attach(self: &WebInfo);
    }
}

#[derive(Default)]
pub struct WebInfoRust;

impl qobject::WebInfo {
    pub fn available(&self) -> bool {
        crate::bridge::native::ffi::web_engine_available()
    }

    pub fn blocked(&self) -> i32 {
        crate::bridge::native::ffi::web_blocked_count()
    }

    pub fn attach(&self) {
        crate::bridge::native::ffi::web_attach_profile();
    }
}

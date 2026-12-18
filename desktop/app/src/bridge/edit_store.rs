// SPDX-License-Identifier: GPL-3.0-or-later
//! `EditStore`: QML singleton behind edit mode. It keeps the edits (renamed
//! texts, hidden menu entries) in a file and writes the change log.

use cxx_qt_lib::QString;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type EditStore = super::EditStoreRust;
    }

    unsafe extern "RustQt" {
        /// The saved edits as JSON ("{}" when there are none).
        #[qinvokable]
        fn load(self: &EditStore) -> QString;
        /// Saves the edits (JSON).
        #[qinvokable]
        fn save(self: &EditStore, json: &QString);
        /// Adds a line to the change log on the desktop.
        #[qinvokable]
        fn log(self: &EditStore, line: &QString);
        /// Tells the app edit mode is on or off (settings changes are
        /// logged while it is on).
        #[qinvokable]
        #[cxx_name = "setActive"]
        fn set_active(self: &EditStore, on: bool);
        /// Where the change log is.
        #[qinvokable]
        #[cxx_name = "logPath"]
        fn log_path(self: &EditStore) -> QString;
    }
}

#[derive(Default)]
pub struct EditStoreRust;

impl qobject::EditStore {
    pub fn load(&self) -> QString {
        let json = crate::edit_log::overrides_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .filter(|s| serde_json::from_str::<serde_json::Value>(s).is_ok())
            .unwrap_or_else(|| "{}".to_owned());
        QString::from(json.as_str())
    }

    pub fn save(&self, json: &QString) {
        let Some(path) = crate::edit_log::overrides_path() else { return };
        let json = String::from(json);
        if serde_json::from_str::<serde_json::Value>(&json).is_err() {
            return;
        }
        if let Err(e) = std::fs::write(path, json) {
            tracing::warn!(error = %e, "can't save edit mode's edits");
        }
    }

    pub fn log(&self, line: &QString) {
        crate::edit_log::append(&String::from(line));
    }

    pub fn set_active(&self, on: bool) {
        crate::edit_log::set_active(on);
    }

    pub fn log_path(&self) -> QString {
        QString::from(crate::edit_log::log_path().to_string_lossy().as_ref())
    }
}

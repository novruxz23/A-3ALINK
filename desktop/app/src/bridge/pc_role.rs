// SPDX-License-Identifier: GPL-3.0-or-later
//! `PcRole`: QML singleton for the "1st PC or 2nd PC" choice.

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
        type PcRole = super::PcRoleRust;
    }

    unsafe extern "RustQt" {
        /// "1", "2", or "" when none has been chosen.
        #[qinvokable]
        fn get(self: &PcRole) -> QString;
        /// Saves the choice ("1", "2" or "" to ask again) and tells the
        /// linked devices.
        #[qinvokable]
        fn set(self: &PcRole, role: &QString);
    }
}

#[derive(Default)]
pub struct PcRoleRust;

impl qobject::PcRole {
    pub fn get(&self) -> QString {
        let role = crate::core_host::try_data_dir().map_or("", crate::pc_role::load);
        QString::from(role)
    }

    pub fn set(&self, role: &QString) {
        let Some(dir) = crate::core_host::try_data_dir() else { return };
        crate::pc_role::save(dir, &String::from(role));
        // Linked devices learn the new role without a restart.
        crate::core_host::refresh_capabilities();
    }
}

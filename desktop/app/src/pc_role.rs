// SPDX-License-Identifier: GPL-3.0-or-later
//! Which PC this is when two PCs are linked: the 1st PC, which can control
//! the other PC, or the 2nd PC, which is controlled and can't control the 1st.
//! The choice is kept in `pc-role.txt` in the data folder and announced to
//! linked devices as the capability `pc.role.1` or `pc.role.2`. Phones
//! control both, whatever the choice.

use std::path::Path;

const FILE: &str = "pc-role.txt";

/// "1", "2", or "" when none has been chosen yet.
pub fn load(dir: &Path) -> &'static str {
    match std::fs::read_to_string(dir.join(FILE)).map(|s| s.trim().to_owned()).as_deref() {
        Ok("1") => "1",
        Ok("2") => "2",
        _ => "",
    }
}

pub fn save(dir: &Path, role: &str) {
    let role = if matches!(role, "1" | "2") { role } else { "" };
    if let Err(e) = std::fs::write(dir.join(FILE), role) {
        tracing::warn!(error = %e, "can't save which PC this is");
    }
}

/// The capability this PC announces for its role, if it has chosen one.
pub fn capability(dir: Option<&Path>) -> Option<String> {
    let role = load(dir?);
    (!role.is_empty()).then(|| format!("pc.role.{role}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_is_kept_and_unknown_values_clear_it() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), "");
        save(dir.path(), "2");
        assert_eq!(load(dir.path()), "2");
        assert_eq!(capability(Some(dir.path())).as_deref(), Some("pc.role.2"));
        save(dir.path(), "3");
        assert_eq!(load(dir.path()), "");
        assert_eq!(capability(Some(dir.path())), None);
    }
}

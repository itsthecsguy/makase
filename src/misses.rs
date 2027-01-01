//! The list of requests that came to nothing. It is off until the user turns it
//! on, and it never leaves this computer.

use crate::system::Paths;
use serde::{Deserialize, Serialize};

/// The words of `missed` in a session, and of `why` in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    Refused,
    Unsure,
    NotTaken,
    OtherRow,
    Undone,
}

/// True while the list is on. Its switch is an empty file.
pub fn is_on(paths: &Paths) -> bool {
    paths.state_dir.join("misses.on").exists()
}

/// Writes a request down with the ids of the cards that came near. Does nothing
/// while the list is off.
pub fn note(_text: &str, _why: Why, _near: &[String], _paths: &Paths) {}

/// `makase misses on`, `off`, `show` and `clear`. Returns what to tell the user.
pub fn run(_args: &[String], _paths: &Paths) -> Result<String, String> {
    Err("not built yet".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::temp_paths;

    #[test]
    fn the_list_is_off_until_its_switch_is_there() {
        let paths = temp_paths();
        assert!(!is_on(&paths));
        std::fs::write(paths.state_dir.join("misses.on"), "").unwrap();
        assert!(is_on(&paths));
        assert_eq!(serde_json::from_str::<Why>("\"not_taken\"").unwrap(), Why::NotTaken);
    }
}

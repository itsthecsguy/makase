//! The list of requests that came to nothing. It is off until the user turns it
//! on, and it never leaves this computer.

use crate::system::Paths;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Refused,
    Unsure,
    NotTaken,
    OtherRow,
    Undone,
}

/// Writes a request down with the ids of the cards that came near. Does nothing
/// while the list is off.
pub fn note(_text: &str, _why: Why, _near: &[String], _paths: &Paths) {}

/// `makase misses on`, `off`, `show` and `clear`. Returns what to tell the user.
pub fn run(_args: &[String], _paths: &Paths) -> Result<String, String> {
    Err("not built yet".into())
}

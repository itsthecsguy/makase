//! The keys and menu entries of this desktop with the commands behind them,
//! and which of them Makase knows.

use crate::action::OwnPlace;
use crate::cards::Card;
use crate::deed::{Done, Planned};
use crate::system::{Paths, System};
use std::hash::{Hash, Hasher};

/// What a command costs, by the list of those Omarchy ships.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    /// Undo reverses it, or nothing is lost.
    One,
    /// A menu or a picker.
    Opens,
    /// It takes two presses of Enter.
    Second,
    /// Work can be lost.
    Loses,
    /// It cannot run from the box.
    Never,
    /// Not as Omarchy ships it.
    Foreign,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub place: OwnPlace,
    /// The id of a menu entry, or the keys.
    pub id: String,
    pub label: String,
    pub keys: Option<String>,
    /// `exec` or `lua` for a key.
    pub kind: String,
    pub command: String,
    pub sort: Sort,
    /// The card that does the same.
    pub card: Option<&'static Card>,
}

impl Entry {
    /// Changes when the command does. A plan holds it, so that what runs is
    /// what the user read.
    pub fn hash(&self) -> String {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (&self.kind, &self.command).hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    }
}

/// The entries of this desktop. `records` is what Omarchy prints of its keys.
pub fn read(_records: Option<&str>, _paths: &Paths) -> Vec<Entry> {
    Vec::new()
}

/// How an entry reads before it runs, and its label. `Planned::effect` is
/// always set: `Free` for `Sort::One` and `Sort::Opens`, else `Loses`.
pub fn plan(_place: OwnPlace, _id: &str, _hash: &str, _sys: &dyn System, _paths: &Paths) -> Result<(Planned, String), String> {
    Err("not built yet".into())
}

pub fn run(_place: OwnPlace, _id: &str, _hash: &str, _sys: &dyn System, _paths: &Paths) -> Result<Done, String> {
    Err("not built yet".into())
}

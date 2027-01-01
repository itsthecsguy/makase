//! The rows under a plan: cards, and the keys, menus and pages of this desktop.

use crate::answer::Near;
use crate::cards::{Here, Reading};
use crate::find::Row;

pub struct Rows {
    near: Near,
}

impl Rows {
    /// Starts to read the keys in a thread.
    pub fn soon() -> Rows {
        Rows { near: Near::soon() }
    }

    /// At most so many rows for a request, the best first.
    pub fn find(&mut self, request: &str, most: usize, here: &Here) -> Vec<Row> {
        let mut rows = self.near.search(request, here.sys, here.paths);
        rows.truncate(most);
        rows
    }

    /// The card the word table offers when nothing else has an answer.
    pub fn offer(&mut self, _request: &str, _here: &Here) -> Option<Reading> {
        None
    }
}

//! Which cards a request is like, by a table of words.

use crate::cards::Card;

/// The vectors of every card.
pub struct Alike {}

impl Alike {
    /// `None` without the table.
    pub fn load() -> Option<Alike> {
        None
    }

    /// The cards without an open slot, the best first.
    pub fn scores(&self, _request: &str) -> Vec<(f32, &'static Card)> {
        Vec::new()
    }
}

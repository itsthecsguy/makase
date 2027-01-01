//! The second form of the prompt: five cards with numbers, and the model picks
//! one. It is for a request that no phrase fits and that the first form has no
//! sure plan for.
// place: pick-form fills this file and takes the next line out.
#![allow(dead_code)]

use crate::cards::{Card, Here, Value};
use crate::model::{Model, Timing};

/// How many cards the model picks from.
pub const LISTED: usize = 5;

/// What the model picked.
pub struct Picked {
    pub card: &'static Card,
    /// Copied from the request and read by `slot::take`, one for each slot.
    pub values: Vec<Value>,
    /// The chance of the first token.
    pub sure: f32,
    pub timing: Timing,
}

/// Whether this model knows the form. Its file says so in `makase.pick`, and no
/// file through 0.7.0 does.
pub fn can(_model: &Model) -> bool {
    false
}

/// The card for a request out of `near`, which are at most `LISTED`. `None` when
/// the model picks none, is not sure enough or gives a value that does not fit.
/// `answer::Desk` makes a `Guess` of it.
pub fn pick(_request: &str, _near: &[&'static Card], _model: &Model, _here: &Here) -> Result<Option<Picked>, String> {
    Ok(None)
}

/// `makase pick <file>`: for each line with a `request`, the cards in front of
/// the model and what it picks. It is for measuring, as `makase eval` is.
pub fn run(_file: &str) -> Result<(), String> {
    Err("this Makase has no pick form yet".into())
}

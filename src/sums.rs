//! Sums: numbers, `+ - * /`, brackets and "percent of". No names and no units.
//!
//! The card is `ask.sum`, and it fills `Slot::Sum`.
// place: questions fills this file.

use crate::slot::Took;

/// True for a request with a sum that has brackets. Its words keep what stands
/// around them, a question mark at the end included. Any other word of a request
/// comes without its brackets, and `(3 + 4) * 2` would be 11.
pub fn has_brackets(_request: &str) -> bool {
    false
}

/// "15% of 80". The id is the sum as it was typed, and so is what the user
/// reads. Words that are no sum from end to end are `Took::No`, so "what is the
/// capital of France" is left to others.
pub fn sum(_words: &[&str]) -> Took {
    Took::No
}

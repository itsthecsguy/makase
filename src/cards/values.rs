//! Cards with deeds of `screen.rs`. Their phrases are in `src/data/phrases/values.tsv`.

use super::today::{card, cuts, with};
use super::*;
use crate::screen::{CURSOR_MAX, CURSOR_MIN};

const SCREEN: How = How::Do(Owner::Screen);

/// One line for each card, to read it as the table it is.
#[rustfmt::skip]
pub const CARDS: &[Card] = &[
    with(&[("size", Slot::Size)], cuts("screen.size", "Set the screen to {size}", "The screen is {size}.", SCREEN, Way::Set, &["screen", "monitor"])),
    with(&[("rate", Slot::Rate)], cuts("screen.rate", "Run the screen at {rate} Hz", "The screen runs at {rate} Hz.", SCREEN, Way::Set, &["screen", "monitor"])),
    with(&[("turn", Slot::Turn)], cuts("screen.turn", "Turn the screen {turn}", "The screen is turned {turn}.", SCREEN, Way::Set, &["screen", "monitor"])),
    card("cursor.bigger", "Make the cursor bigger", "The cursor is bigger.", SCREEN, Way::Up, &["cursor"]),
    card("cursor.smaller", "Make the cursor smaller", "The cursor is smaller.", SCREEN, Way::Down, &["cursor"]),
    with(&[("n", Slot::Number { min: CURSOR_MIN, max: CURSOR_MAX })], card("cursor.set", "Set the cursor to {n}", "The cursor is at {n}.", SCREEN, Way::Set, &["cursor"])),
    with(&[("output", Slot::Output)], card("sound.output", "Play sound on {output}", "The sound comes from {output}.", SCREEN, Way::Set, &["sound", "output"])),
];

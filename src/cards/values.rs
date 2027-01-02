//! Cards with deeds of `screen.rs`. Their phrases are in `src/data/phrases/values.tsv`.

use super::today::{card, cuts, reads, with};
use super::*;
use crate::look::Pick;
use crate::screen::{CURSOR_MAX, CURSOR_MIN};

/// What `omarchy display text size` takes.
const TEXT_MIN: i64 = *crate::look::SIZES.start();
const TEXT_MAX: i64 = *crate::look::SIZES.end();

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
    with(&[("input", Slot::Input)], card("sound.input", "Use {input} as the microphone", "The microphone in use is {input}.", SCREEN, Way::Set, &["microphone"])),
    // Omarchy's own command for it. It is for a laptop with a second screen.
    Card { at_most: Enter::Twice, ..card("screen.mirror", "Show the laptop screen on every other screen", "All screens show the same.", How::Cmd("hyprland monitor internal mirror on"), Way::On, &["screen", "monitor"]) },
    Card { at_most: Enter::Twice, ..cuts("screen.extend", "Stop mirroring, so that each screen has its own windows", "Each screen has its own windows.", How::Cmd("hyprland monitor internal mirror off"), Way::Off, &["screen", "monitor"]) },
    Card { at_most: Enter::Twice, ..cuts("laptop.off", "Turn the laptop screen off", "The laptop screen is off.", How::Cmd("hyprland monitor internal off"), Way::Off, &["screen", "monitor"]) },
    card("laptop.on", "Turn the laptop screen on", "The laptop screen is on.", How::Cmd("hyprland monitor internal on"), Way::On, &["screen", "monitor"]),
    with(&[("n", Slot::Number { min: TEXT_MIN, max: TEXT_MAX })], reads("text.set", "Set all text to size {n}", "All text has size {n}.", How::Cmd("display text size {}"), Way::Set, &["text"])),
    // The size is one for all. Who names the terminal reads that here.
    reads("text.bigger_all", "Make the text bigger everywhere", "The text is bigger everywhere.", How::Look(Pick::TextBigger), Way::Up, &["text"]),
    reads("text.smaller_all", "Make the text smaller everywhere", "The text is smaller everywhere.", How::Look(Pick::TextSmaller), Way::Down, &["text"]),
    card("text.usual", "Put the text back to its usual size", "The text has its usual size.", How::Cmd("display text size reset"), Way::Back, &["text"]),
    Card { at_most: Enter::Twice, ..card("size.usual", "Put the size of things back", "The size is back.", How::Look(Pick::UsualSize), Way::Back, &["text", "screen"]) },
    Card { at_most: Enter::Twice, ..card("scale.usual", "Put the scale of the screen back", "The scale is back.", How::Look(Pick::UsualScale), Way::Back, &["screen"]) },
];

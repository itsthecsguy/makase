//! Cards with deeds of `timers.rs`. Their phrases are in `src/data/phrases/timed.tsv`.

use super::today::{card, cuts, with};
use super::*;

const TIMER: How = How::Do(Owner::Timer);
const LENGTH: &[(&str, Slot)] = &[("length", Slot::Length)];
const CLOCK: &[(&str, Slot)] = &[("clock", Slot::Clock)];
const QUIET: &[&str] = &["quiet", "notification"];
const POWER: &[&str] = &["computer", "power"];

/// One line for each card, to read it as the table it is.
#[rustfmt::skip]
pub const CARDS: &[Card] = &[
    with(LENGTH, card("quiet.for", "Do not disturb for {length}", "Do not disturb is on for {length}.", TIMER, Way::On, QUIET)),
    with(CLOCK, card("quiet.for_until", "Do not disturb until {clock}", "Do not disturb is on until {clock}.", TIMER, Way::On, QUIET)),
    with(LENGTH, Card { effect: Effect::Loses, ..card("power.later", "Shut down in {length}", "The computer shuts down in {length}. To stop that, type: don't shut down", TIMER, Way::Off, POWER) }),
    with(CLOCK, Card { effect: Effect::Loses, ..card("power.later_at", "Shut down at {clock}", "The computer shuts down at {clock}. To stop that, type: don't shut down", TIMER, Way::Off, POWER) }),
    Card { effect: Effect::Free, ..card("power.keep", "Call off the shutdown", "The shutdown is called off.", TIMER, Way::On, POWER) },
    with(LENGTH, Card { effect: Effect::Free, at_most: Enter::Read, ..card("power.keep_in", "Call off the shutdown", "The shutdown is called off.", TIMER, Way::On, POWER) }),
    with(CLOCK, Card { effect: Effect::Free, at_most: Enter::Read, ..card("power.keep_at", "Call off the shutdown", "The shutdown is called off.", TIMER, Way::On, POWER) }),
    with(CLOCK, card("wake.at", "Wake you up at {clock}", "A reminder wakes you at {clock}. Keep the computer on and awake.", TIMER, Way::Set, &["reminder"])),
    cuts("plane.on", "Turn airplane mode on", "Airplane mode is on.", TIMER, Way::On, &["wifi", "bluetooth"]),
    card("plane.off", "Turn airplane mode off", "Airplane mode is off.", TIMER, Way::Off, &["wifi", "bluetooth"]),
    Card { effect: Effect::Loses, ..card("trash.empty", "Empty the trash", "The trash is empty.", TIMER, Way::Close, &["trash"]) },
];

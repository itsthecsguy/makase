//! Cards with deeds of `timers.rs`. Their phrases are in `src/data/phrases/timed.tsv`.

use super::today::{card, cuts, free, with};
use super::*;

const TIMER: How = How::Do(Owner::Timer);
const LENGTH: &[(&str, Slot)] = &[("length", Slot::Length)];
const CLOCK: &[(&str, Slot)] = &[("clock", Slot::Clock)];
const MORE: &[(&str, Slot)] = &[("more", Slot::More)];
const CLOCK_TEXT: &[(&str, Slot)] = &[("clock", Slot::Clock), ("what", Slot::Text)];
const WHICH: &[(&str, Slot)] = &[("which", Slot::Reminder)];
const MORE_WHICH: &[(&str, Slot)] = &[("more", Slot::More), ("which", Slot::Reminder)];
const LENGTH_WHICH: &[(&str, Slot)] = &[("length", Slot::Length), ("which", Slot::Reminder)];
const CLOCK_WHICH: &[(&str, Slot)] = &[("clock", Slot::Clock), ("which", Slot::Reminder)];
const REMINDER: &[&str] = &["reminder"];
const QUIET: &[&str] = &["quiet", "notification"];
const POWER: &[&str] = &["computer", "power"];

/// A change of one reminder that is set. The plan has to be read, because it says which.
const fn one(id: &'static str, title: &'static str, done: &'static str, way: Way) -> Card {
    Card {
        at_most: Enter::Read,
        ..card(id, title, done, TIMER, way, REMINDER)
    }
}

const fn tells(id: &'static str, title: &'static str) -> Card {
    Card {
        at_most: Enter::Now,
        ..free(id, title, "", How::Tell(Owner::Timer), Way::Show, REMINDER)
    }
}

/// One line for each card, to read it as the table it is.
#[rustfmt::skip]
pub const CARDS: &[Card] = &[
    with(LENGTH, card("quiet.for", "Do not disturb for {length}", "Do not disturb is on for {length}.", TIMER, Way::On, QUIET)),
    with(CLOCK, card("quiet.for_until", "Do not disturb until {clock}", "Do not disturb is on until {clock}.", TIMER, Way::On, QUIET)),
    with(CLOCK, Card { things: QUIET, ..tells("quiet.at", "Whether do not disturb can wait until {clock}") }),
    with(CLOCK, Card { things: QUIET, ..tells("quiet.off_at", "Whether do not disturb can end at {clock}") }),
    with(LENGTH, Card { at_most: Enter::Read, ..card("quiet.longer_by", "Do not disturb for {length} more", "Do not disturb goes on for {length} more.", TIMER, Way::On, QUIET) }),
    Card { things: QUIET, ..tells("quiet.left", "How long do not disturb stays on") },
    Card { things: POWER, ..tells("power.when", "When the computer shuts down") },
    with(MORE, Card { at_most: Enter::Read, ..card("quiet.longer", "Do not disturb for {more} more", "Do not disturb goes on for {more} more.", TIMER, Way::On, QUIET) }),
    with(LENGTH, Card { effect: Effect::Loses, ..card("power.later", "Shut down in {length}", "The computer shuts down in {length}. To stop that, type: don't shut down", TIMER, Way::Off, POWER) }),
    with(CLOCK, Card { effect: Effect::Loses, ..card("power.later_at", "Shut down at {clock}", "The computer shuts down at {clock}. To stop that, type: don't shut down", TIMER, Way::Off, POWER) }),
    with(LENGTH, Card { effect: Effect::Loses, at_most: Enter::Read, ..card("power.longer", "Put the shutdown off by {length}", "The shutdown comes {length} later. To stop it, type: don't shut down", TIMER, Way::Off, POWER) }),
    Card { effect: Effect::Free, ..card("power.keep", "Call off the shutdown", "The shutdown is called off.", TIMER, Way::On, POWER) },
    with(LENGTH, Card { effect: Effect::Free, at_most: Enter::Read, ..card("power.keep_in", "Call off the shutdown", "The shutdown is called off.", TIMER, Way::On, POWER) }),
    with(CLOCK, Card { effect: Effect::Free, at_most: Enter::Read, ..card("power.keep_at", "Call off the shutdown", "The shutdown is called off.", TIMER, Way::On, POWER) }),
    with(CLOCK, Card { things: POWER, ..tells("power.no_at", "Whether that can wait until {clock}") }),
    with(LENGTH, Card { things: POWER, ..tells("power.no_in", "Whether that can wait {length}") }),
    with(CLOCK, card("wake.at", "Wake you up at {clock}", "A reminder wakes you at {clock}. Keep the computer on and awake.", TIMER, Way::Set, &["reminder"])),
    with(CLOCK_TEXT, Card { at_most: Enter::Read, ..card("remind.on", "Remind me at {clock}: {what}", "The reminder is set for {clock}.", TIMER, Way::Set, REMINDER) }),
    with(WHICH, one("timer.stop", "Cancel {which}", "Canceled {which}.", Way::Off)),
    one("timer.stop_all", "Cancel every timer", "Canceled every timer.", Way::Close),
    with(MORE_WHICH, one("timer.more", "Add {more} to {which}", "Added {more} to {which}.", Way::Up)),
    with(LENGTH_WHICH, one("timer.longer", "Add {length} to {which}", "Added {length} to {which}.", Way::Up)),
    with(LENGTH_WHICH, one("timer.shorter", "Take {length} off {which}", "Took {length} off {which}.", Way::Down)),
    with(CLOCK_WHICH, one("timer.move", "Move {which} to {clock}", "Moved {which} to {clock}.", Way::Set)),
    with(LENGTH_WHICH, one("timer.reset", "Set {which} to {length} from now", "Set {which} to {length} from now.", Way::Set)),
    with(WHICH, one("timer.again", "Start {which} again", "Started {which} again.", Way::On)),
    tells("timer.left", "What is set and how long it takes"),
    with(WHICH, tells("timer.left_of", "How long a reminder still takes")),
    tells("timer.pause", "Whether a timer can be paused"),
    with(WHICH, tells("timer.pause_of", "Whether one timer can be paused")),
    cuts("plane.on", "Turn airplane mode on", "Airplane mode is on.", TIMER, Way::On, &["wifi", "bluetooth"]),
    card("plane.off", "Turn airplane mode off", "Airplane mode is off.", TIMER, Way::Off, &["wifi", "bluetooth"]),
    Card { effect: Effect::Loses, ..card("trash.empty", "Empty the trash", "The trash is empty.", TIMER, Way::Close, &["trash"]) },
];

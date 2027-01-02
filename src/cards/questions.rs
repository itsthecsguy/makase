//! Questions that `facts.rs` answers. Their phrases are in `src/data/phrases/questions.tsv`.

use super::today::{free, with};
use super::*;

const fn asks(id: &'static str, title: &'static str, things: &'static [&'static str]) -> Card {
    Card {
        at_most: Enter::Now,
        ..free(id, title, "", How::Tell(Owner::Fact), Way::Show, things)
    }
}

/// One line for each card, to read it as the table it is.
#[rustfmt::skip]
pub const CARDS: &[Card] = &[
    asks("ask.weather", "What the weather is, from wttr.in", &["weather"]),
    asks("ask.disk", "How much room is on the disk", &["disk"]),
    asks("ask.memory", "How much memory is free", &["memory"]),
    asks("ask.graphics", "Which graphics chip this computer has", &["graphics"]),
    asks("ask.address", "Which address this computer has", &["address"]),
    asks("ask.wifi", "Which Wi-Fi network this is", &["wifi"]),
    asks("ask.wifi_password", "What the Wi-Fi password is", &["wifi", "password"]),
    with(&[("city", Slot::City)], asks("ask.city", "What time it is in {city}", &[])),
    with(&[("when", Slot::When), ("city", Slot::City)], asks("ask.time_here", "What time {when} in {city} is here", &[])),
    with(&[("when", Slot::When), ("city", Slot::City)], asks("ask.time_there", "What time {when} here is in {city}", &[])),
    with(&[("when", Slot::When)], asks("ask.day", "How far away {when} is", &[])),
    asks("ask.zone", "Which time zone this computer is in", &[]),
    asks("ask.heat", "How hot the computer is", &[]),
    asks("ask.uptime", "How long the computer has been on", &[]),
    asks("ask.processor", "Which processor this computer has", &[]),
    asks("ask.name", "What this computer and its user are called", &[]),
    asks("ask.model", "Which computer this is", &[]),
    asks("ask.parts", "What is in this computer", &[]),
    asks("ask.kernel", "Which version of Linux this is", &[]),
    asks("ask.output", "Where the sound comes out", &["sound"]),
    asks("ask.input", "Which microphone is in use", &["microphone"]),
    asks("ask.devices", "What is connected over Bluetooth", &["bluetooth"]),
    asks("ask.screens", "Which screens are on", &["screen"]),
    asks("ask.updates", "Whether updates are ready", &[]),
    asks("ask.notification", "What the last notification said", &["notification"]),
    with(&[("sum", Slot::Sum)], asks("ask.sum", "What {sum} is", &[])),
];

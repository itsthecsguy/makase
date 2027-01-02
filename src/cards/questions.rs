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
    asks("ask.notification", "What the last notification said", &["notification"]),
    with(&[("sum", Slot::Sum)], asks("ask.sum", "What {sum} is", &[])),
];

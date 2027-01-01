//! Cards for the music player, the network, the screen's light and dictation.
//! Their phrases are in `src/data/phrases/outside.tsv`.

use super::today::{card, cuts, free, opens, reads, with};
use super::*;

const MEDIA: How = How::Do(Owner::Media);
const OUTSIDE: How = How::Do(Owner::Outside);
const SECONDS: &[(&str, Slot)] = &[("n", Slot::Number { min: 1, max: 600 })];

/// One line for each card, to read it as the table it is.
#[rustfmt::skip]
pub const CARDS: &[Card] = &[
    card("media.pause", "Pause the music", "Paused the music.", MEDIA, Way::Off, &["music", "song"]),
    card("media.play", "Play the music", "The music plays.", MEDIA, Way::On, &["music", "song"]),
    Card { at_most: Enter::Now, ..free("media.next", "Next song", "Went to the next song.", MEDIA, Way::Next, &["music", "song"]) },
    Card { at_most: Enter::Now, ..free("media.prev", "Song before this one", "Went back a song.", MEDIA, Way::Back, &["music", "song"]) },
    with(SECONDS, card("media.ahead", "Skip ahead {n} seconds", "Skipped ahead {n} seconds.", MEDIA, Way::Next, &["music", "song"])),
    with(SECONDS, card("media.back", "Go back {n} seconds", "Went back {n} seconds.", MEDIA, Way::Back, &["music", "song"])),
    card("media.start", "Start from the beginning", "Started from the beginning.", MEDIA, Way::Back, &["music", "song"]),
    Card { at_most: Enter::Now, ..free("media.what", "What is playing", "", How::Tell(Owner::Media), Way::Show, &["music", "song"]) },
    cuts("net.wifi_off", "Turn Wi-Fi off", "Wi-Fi is off.", OUTSIDE, Way::Off, &["wifi"]),
    card("net.wifi_on", "Turn Wi-Fi on", "Wi-Fi is on.", OUTSIDE, Way::On, &["wifi"]),
    cuts("net.vpn_off", "Disconnect the VPN", "Disconnected the VPN.", OUTSIDE, Way::Off, &["vpn"]),
    Card { at_most: Enter::Read, ..opens("screen.off", "Turn the screen off", "Turned the screen off.", OUTSIDE, Way::Off, &["screen"]) },
    reads("charge.limit", "Limit charging to protect the battery", "Charging is limited.", OUTSIDE, Way::On, &["battery"]),
    // A limit the user names. The hardware has its own, and the plan says so.
    with(&[("n", Slot::Percent { min: 1, max: 100 })], reads("charge.limit_to", "Limit charging to protect the battery", "Charging is limited.", OUTSIDE, Way::Set, &["battery"])),
    reads("charge.full", "Charge the battery to the top", "The battery charges to the top.", OUTSIDE, Way::Off, &["battery"]),
    Card { at_most: Enter::Read, ..opens("dictation", "Start dictation", "Started dictation.", OUTSIDE, Way::On, &["dictation"]) },
];

//! Cards with deeds of `spaces.rs`. Their phrases are in `src/data/phrases/spaces.tsv`.

use super::today::{card, reads, with};
use super::*;

const SPACE: How = How::Do(Owner::Space);
const TELLS: How = How::Tell(Owner::Space);
const MONITOR: &[(&str, Slot)] = &[("screen", Slot::Screen)];
const WHERE: &[&str] = &["workspace", "monitor", "screen"];
const SCREENS: &[&str] = &["screen", "monitor"];
const LAYOUT: &[&str] = &["workspace", "window"];
const LIGHT: &[&str] = &["brightness", "screen", "monitor"];
const SIZE: &[&str] = &["screen", "monitor", "text"];
/// What `brightness display` takes.
const LEVEL: Slot = Slot::Percent { min: 1, max: 100 };

const fn asks(id: &'static str, title: &'static str, things: &'static [&'static str]) -> Card {
    Card {
        effect: Effect::Free,
        ..card(id, title, "", TELLS, Way::Show, things)
    }
}

/// Other things than the text change their size with it, so it is never done at once.
const fn twice(card: Card) -> Card {
    Card { at_most: Enter::Twice, ..card }
}

/// One line for each card, to read it as the table it is.
#[rustfmt::skip]
pub const CARDS: &[Card] = &[
    card("space.to_screen", "Move this workspace to the other screen", "The workspace is on the other screen.", SPACE, Way::Next, WHERE),
    with(&[("side", Slot::Side)], card("space.to_side", "Move this workspace to the {side} screen", "The workspace is on the {side} screen.", SPACE, Way::Set, WHERE)),
    with(MONITOR, card("space.to_named", "Move this workspace to {screen}", "The workspace is on {screen}.", SPACE, Way::Set, WHERE)),
    with(&[("n", Slot::Number { min: 1, max: 10 })], reads("space.other_to_screen", "Move workspace {n} to the other screen", "Workspace {n} is on the other screen.", SPACE, Way::Next, WHERE)),
    with(&[("screen", Slot::Screen), ("side", Slot::Side)], reads("place.side", "Put {screen} on the {side} of the other screen", "{screen} is on the {side} of the other screen.", SPACE, Way::Set, SCREENS)),
    reads("place.swap", "Swap the places of the two screens", "The two screens have swapped places.", SPACE, Way::Next, SCREENS),
    card("layout.tile", "Tile the windows on this workspace", "The windows here are tiled.", SPACE, Way::Set, LAYOUT),
    card("layout.scroll", "Put the windows on this workspace in a strip that scrolls", "The windows here are in a strip that scrolls.", SPACE, Way::Set, LAYOUT),
    card("layout.float", "Let every window on this workspace float", "The windows here float.", SPACE, Way::Set, LAYOUT),
    card("layout.back", "Switch this workspace to the layout before", "Switched to the layout before.", SPACE, Way::Back, LAYOUT),
    card("layout.usual_tile", "Tile the windows on every new workspace", "New workspaces tile their windows.", How::Cmd("hyprland workspace layout default dwindle"), Way::Set, LAYOUT),
    card("layout.usual_scroll", "Use the scrolling layout on every new workspace", "New workspaces use the scrolling layout.", How::Cmd("hyprland workspace layout default scrolling"), Way::Set, LAYOUT),
    card("layout.usual_float", "Let windows float on every new workspace", "On new workspaces windows float.", How::Cmd("hyprland workspace layout default floating"), Way::Set, LAYOUT),
    with(MONITOR, reads("bright.up", "Make {screen} brighter", "{screen} is brighter.", SPACE, Way::Up, LIGHT)),
    with(MONITOR, reads("bright.down", "Make {screen} darker", "{screen} is darker.", SPACE, Way::Down, LIGHT)),
    with(&[("screen", Slot::Screen), ("n", LEVEL)], reads("bright.set", "Set the brightness of {screen} to {n}%", "{screen} is at {n}% brightness.", SPACE, Way::Set, LIGHT)),
    with(&[("scale", Slot::Scale)], twice(card("scale.set", "Set the scale of the screen to {scale}", "The screen has the scale {scale}.", How::Cmd("hyprland monitor scaling {}"), Way::Set, SIZE))),
    with(MONITOR, twice(card("scaled.up", "Make everything on {screen} bigger", "Everything on {screen} is bigger.", SPACE, Way::Up, SIZE))),
    with(MONITOR, twice(card("scaled.down", "Make everything on {screen} smaller", "Everything on {screen} is smaller.", SPACE, Way::Down, SIZE))),
    with(&[("screen", Slot::Screen), ("scale", Slot::Scale)], twice(card("scaled.set", "Set the scale of {screen} to {scale}", "{screen} has the scale {scale}.", SPACE, Way::Set, SIZE))),
    asks("layout.which", "Say how the windows on this workspace are laid out", LAYOUT),
    asks("layout.usual", "Say which layout new workspaces get", LAYOUT),
    with(MONITOR, asks("screen.light", "Say how bright {screen} is", LIGHT)),
    with(MONITOR, asks("screen.scale", "Say which scale {screen} has", SIZE)),
    with(MONITOR, asks("screen.turned", "Say which way {screen} is turned", SCREENS)),
    with(MONITOR, asks("screen.picture", "Say which resolution {screen} has", SCREENS)),
    with(MONITOR, asks("screen.shows", "Say which workspace is on {screen}", WHERE)),
];

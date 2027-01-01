//! Cards with deeds of `apps.rs`. Their phrases are in `src/data/phrases/open.tsv`.

use super::*;

const APP: &[(&str, Slot)] = &[("app", Slot::App)];
const PLACE: &[(&str, Slot)] = &[("app", Slot::App), ("n", Slot::Number { min: 1, max: 10 })];
const SITE: &[(&str, Slot)] = &[("site", Slot::Site)];
const ADDRESS: &[(&str, Slot)] = &[("address", Slot::Address)];
const FOLDER: &[(&str, Slot)] = &[("folder", Slot::Folder)];
const TEXT: &[(&str, Slot)] = &[("text", Slot::Text)];

/// A card that opens something. Nothing is lost by it, and the box goes.
const fn opens(id: &'static str, title: &'static str, done: &'static str, things: &'static [&'static str]) -> Card {
    Card {
        id,
        title,
        done,
        how: How::Do(Owner::Apps),
        effect: Effect::Free,
        at_most: Enter::Now,
        leaves: Leaves::Goes,
        way: Way::Open,
        things,
        slots: &[],
    }
}

const fn with(slots: &'static [(&'static str, Slot)], card: Card) -> Card {
    Card { slots, ..card }
}

/// For one that sends words of the request out, or shows something to read first.
const fn read(card: Card) -> Card {
    Card { at_most: Enter::Read, ..card }
}

pub const CARDS: &[Card] = &[
    opens("open.terminal", "Open the terminal", "Opened the terminal.", &["app"]),
    opens("open.browser", "Open the browser", "Opened the browser.", &["app"]),
    opens("open.files", "Open the file manager", "Opened the file manager.", &["app", "file"]),
    opens("open.editor", "Open the editor", "Opened the editor.", &["app", "text"]),
    opens("open.music", "Open the music app", "Opened the music app.", &["app", "music"]),
    opens("open.private", "Open a private browser window", "Opened a private browser window.", &["app", "window"]),
    opens("open.activity", "Show what is running", "Opened the list of what is running.", &["app", "memory"]),
    opens("open.shot", "Open the last screenshot", "Opened the last screenshot.", &["screenshot"]),
    read(opens("open.download", "Open the folder with the last download", "Opened the folder.", &["folder", "file"])),
    with(APP, opens("open.app", "Open {app}", "Opened {app}.", &["app"])),
    // The window gets this once it is there, see `apps::THEN`.
    with(APP, opens("open.full", "Open {app} full screen", "Opened {app}.", &["app", "window"])),
    with(APP, opens("open.max", "Open {app} and fill the screen with it", "Opened {app}.", &["app", "window"])),
    with(APP, opens("open.float", "Open {app} and let it float", "Opened {app}.", &["app", "window"])),
    with(
        PLACE,
        Card {
            effect: Effect::Back,
            leaves: Leaves::Stays,
            ..opens("open.move", "Move {app} to workspace {n}", "{app} is on workspace {n}.", &["app", "window", "workspace"])
        },
    ),
    Card {
        leaves: Leaves::First,
        ..opens("open.settings", "Open Omarchy's setup menu", "Opened the setup menu.", &["settings"])
    },
    Card {
        leaves: Leaves::First,
        ..opens("open.apps", "Open the list of apps", "Opened the list of apps.", &["app"])
    },
    Card {
        leaves: Leaves::First,
        ..opens("open.store", "Open Omarchy's install menu", "Opened the install menu.", &["app"])
    },
    with(FOLDER, opens("open.folder", "Open the {folder} folder", "Opened the {folder} folder.", &["folder"])),
    with(SITE, opens("open.site", "Open {site}", "Opened {site}.", &["site"])),
    read(with(ADDRESS, opens("open.address", "Open {address}", "Opened {address}.", &["site"]))),
    read(with(TEXT, opens("open.search", "Search the web for {text}", "Searched the web for {text}.", &["search"]))),
    read(with(
        TEXT,
        opens("open.videos", "Search YouTube for {text}", "Searched YouTube for {text}.", &["search", "site"]),
    )),
    with(
        APP,
        Card {
            effect: Effect::Back,
            way: Way::Show,
            ..opens("focus.app", "Go to {app}", "Went to {app}.", &["app", "window"])
        },
    ),
    with(
        APP,
        Card {
            effect: Effect::Loses,
            leaves: Leaves::First,
            way: Way::Close,
            ..opens("close.app", "Close {app}", "Closed {app}.", &["app", "window"])
        },
    ),
];

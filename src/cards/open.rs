//! Cards with deeds of `apps.rs`. Their phrases are in `src/data/phrases/open.tsv`.

use super::*;
use crate::apps::more::{BROWSERS, CONFIGS, EDITORS, MENUS, TERMINALS_SET};

const APP: &[(&str, Slot)] = &[("app", Slot::App)];
const SITE: &[(&str, Slot)] = &[("site", Slot::Site)];
const ADDRESS: &[(&str, Slot)] = &[("address", Slot::Address)];
const FOLDER: &[(&str, Slot)] = &[("folder", Slot::Folder)];
const FILE: &[(&str, Slot)] = &[("file", Slot::File)];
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

/// Another program for links, the terminal or text. Undo has what it was.
const fn default(id: &'static str, title: &'static str, done: &'static str, slots: &'static [(&'static str, Slot)]) -> Card {
    Card {
        effect: Effect::Back,
        at_most: Enter::Read,
        leaves: Leaves::Stays,
        way: Way::Set,
        slots,
        ..opens(id, title, done, &["app", "site", "text", "settings"])
    }
}

/// An entry of Omarchy's menu that installs or removes something, in a window of its own.
const fn entry(id: &'static str, title: &'static str, done: &'static str, line: &'static str) -> Card {
    Card {
        how: How::Cmd(line),
        effect: Effect::Asks,
        at_most: Enter::Twice,
        leaves: Leaves::First,
        ..opens(id, title, done, &["app", "site"])
    }
}

/// The same for one that takes something off this computer.
const fn removal(id: &'static str, title: &'static str, done: &'static str, line: &'static str) -> Card {
    Card {
        effect: Effect::Loses,
        ..entry(id, title, done, line)
    }
}

pub const CARDS: &[Card] = &[
    opens("open.terminal", "Open the terminal", "Opened the terminal.", &["app"]),
    opens("open.terminal_full", "Open the terminal full screen", "Opened the terminal.", &["app", "window"]),
    opens("open.browser", "Open the browser", "Opened the browser.", &["app"]),
    opens("open.files", "Open the file manager", "Opened the file manager.", &["app", "file"]),
    opens("open.editor", "Open the editor", "Opened the editor.", &["app", "text"]),
    // The user types the words, and the plan says so.
    read(with(
        TEXT,
        opens("open.write", "Open the editor to write down {text}", "Opened the editor.", &["app", "text"]),
    )),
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
    Card {
        leaves: Leaves::First,
        ..opens("open.menu", "Open the Omarchy menu", "Opened the Omarchy menu.", &[])
    },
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
    // Makase finds no files, and the plan says where the user can.
    with(
        FILE,
        opens("open.look", "Open the file manager to look for {file}", "Opened the file manager.", &["file", "folder"]),
    ),
    read(with(
        TEXT,
        opens("open.look_for", "Open the file manager to look for {text}", "Opened the file manager.", &["file", "folder"]),
    )),
    with(
        FOLDER,
        opens("open.terminal_in", "Open a terminal in the {folder} folder", "Opened a terminal.", &["app", "folder"]),
    ),
    with(SITE, opens("open.site", "Open {site}", "Opened {site}.", &["site"])),
    with(SITE, opens("open.site_new", "Open {site} in a new window", "Opened {site}.", &["site", "window"])),
    with(SITE, opens("open.site_full", "Open {site} full screen", "Opened {site}.", &["site", "window"])),
    read(with(ADDRESS, opens("open.address", "Open {address}", "Opened {address}.", &["site"]))),
    read(with(TEXT, opens("open.search", "Search the web for {text}", "Searched the web for {text}.", &["search"]))),
    read(with(
        TEXT,
        opens("open.videos", "Search YouTube for {text}", "Searched YouTube for {text}.", &["search", "site"]),
    )),
    opens("open.calendar", "Open the calendar with your week", "Opened the calendar.", &["calendar", "site"]),
    opens("open.new_mail", "Open a new email", "Opened a new email.", &["app", "site"]),
    opens("open.post", "Open a new post on X", "Opened a new post on X.", &["site"]),
    opens("open.passwords", "Open the password manager", "Opened the password manager.", &["app", "password"]),
    opens("open.manual", "Open the Omarchy manual", "Opened the Omarchy manual.", &["site"]),
    opens("open.community", "Open the Omarchy community", "Opened the Omarchy community.", &["site"]),
    opens("open.tmux", "Open the terminal with tmux", "Opened the terminal with tmux.", &["app"]),
    opens("open.docker", "Open the list of Docker containers", "Opened the list of containers.", &["app"]),
    opens("open.versions", "Open a list of the apps and their versions", "Opened the list of versions.", &["app"]),
    opens(
        "open.files_here",
        "Open the file manager where the terminal is",
        "Opened the file manager.",
        &["app", "file", "folder"],
    ),
    opens("open.terminal_here", "Open a terminal in the same folder", "Opened a terminal.", &["app", "folder"]),
    with(
        &[("config", Slot::Named(CONFIGS))],
        opens("open.config", "Edit {config}", "Opened {config} in the editor.", &["file", "settings", "text"]),
    ),
    Card {
        leaves: Leaves::First,
        ..with(
            &[("menu", Slot::Named(MENUS))],
            opens("open.part", "Open the {menu} menu", "Opened the {menu} menu.", &["settings", "app"]),
        )
    },
    default(
        "default.browser",
        "Make {browser} the default browser",
        "{browser} is the default browser.",
        &[("browser", Slot::Named(BROWSERS))],
    ),
    default(
        "default.terminal",
        "Make {terminal} the default terminal",
        "{terminal} is the default terminal.",
        &[("terminal", Slot::Named(TERMINALS_SET))],
    ),
    default(
        "default.editor",
        "Make {editor} the default editor",
        "{editor} is the default editor.",
        &[("editor", Slot::Named(EDITORS))],
    ),
    // Chrome and Steam have an entry of their own in the menu, see `reader.rs`. For the
    // others it is the list of all packages, where the user types the name.
    with(
        APP,
        entry(
            "app.install",
            "Open the way to install {app}",
            "Opened the way to install {app}.",
            "menu summon install.package",
        ),
    ),
    with(
        TEXT,
        entry(
            "app.look_up",
            "Open the way to find {text} and install it",
            "Opened the list of packages.",
            "menu summon install.package",
        ),
    ),
    entry(
        "app.find",
        "Open the list of packages to install",
        "Opened the list of packages.",
        "menu summon install.package",
    ),
    entry(
        "app.aur",
        "Open the list of AUR packages to install",
        "Opened the list of AUR packages.",
        "menu summon install.aur",
    ),
    removal(
        "app.drop",
        "Open the list of packages to remove",
        "Opened the list of packages.",
        "menu summon remove.package",
    ),
    entry(
        "app.windows",
        "Open the way to install Windows in a virtual machine",
        "Opened the way to install Windows.",
        "menu summon install.windows",
    ),
    entry(
        "app.preinstalled",
        "Put back the apps that came with Omarchy",
        "Opened the way to put them back.",
        "menu summon install.preinstalls",
    ),
    removal(
        "app.bare",
        "Remove the apps that came with Omarchy",
        "Opened the way to remove them.",
        "menu summon remove.preinstalls",
    ),
    entry("web.install", "Make a web app of a site", "Opened the way to add a web app.", "menu summon install.webapp"),
    with(
        SITE,
        entry(
            "web.of",
            "Open the way to make a web app of {site}",
            "Opened the way to add a web app.",
            "menu summon install.webapp",
        ),
    ),
    removal("web.remove", "Remove a web app", "Opened the list of web apps.", "menu summon remove.webapp"),
    entry(
        "tui.install",
        "Add a terminal program to the apps",
        "Opened the way to add a terminal program.",
        "menu summon install.tui",
    ),
    removal(
        "tui.remove",
        "Remove a terminal program from the apps",
        "Opened the list of terminal programs.",
        "menu summon remove.tui",
    ),
    with(
        APP,
        Card {
            how: How::Tell(Owner::Apps),
            leaves: Leaves::Stays,
            way: Way::Show,
            ..opens("ask.version", "Which version of {app} this is", "", &["app"])
        },
    ),
    with(
        APP,
        Card {
            how: How::Tell(Owner::Apps),
            leaves: Leaves::Stays,
            way: Way::Show,
            ..opens("ask.installed", "Whether {app} is on this computer", "", &["app"])
        },
    ),
    // Omarchy's own list, where the user picks it. A close is not meant.
    with(
        APP,
        Card {
            how: How::Cmd("menu summon remove.package"),
            effect: Effect::Loses,
            at_most: Enter::Twice,
            leaves: Leaves::First,
            ..opens("app.remove", "Open the menu to remove {app}", "Opened the menu to remove an app.", &["app"])
        },
    ),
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

//! Cards with deeds of `window.rs`. Their phrases are in `src/data/phrases/windows.tsv`.

use super::*;

const WINDOW: &[&str] = &["window"];
/// "Full screen" and "fill the screen" have the word for a screen in them.
const COVERS: &[&str] = &["window", "screen"];
const WORKSPACE: &[&str] = &["workspace"];
const SCREEN: &[&str] = &["monitor", "screen"];
/// Omarchy has ten workspaces on each screen.
const APP: &[(&str, Slot)] = &[("app", Slot::App)];
const APP_NUMBER: &[(&str, Slot)] = &[("app", Slot::App), ("n", Slot::Number { min: 1, max: 10 })];
const SIDE: &[(&str, Slot)] = &[("side", Slot::Side)];
const SIDE_NUMBER: &[(&str, Slot)] = &[("side", Slot::Side), ("n", Slot::Number { min: 1, max: 10 })];
const APP_SIDE: &[(&str, Slot)] = &[("app", Slot::App), ("side", Slot::Side)];
const TEXT: &[(&str, Slot)] = &[("text", Slot::Text)];
/// Twenty tabs are more than anybody can tell apart.
const TAB: &[(&str, Slot)] = &[("n", Slot::Number { min: 1, max: 20 })];
/// A step, and a size a window can have.
const BY: &[(&str, Slot)] = &[("n", Slot::Pixels { min: 1 })];
const TO: &[(&str, Slot)] = &[("n", Slot::Pixels { min: 50 })];
const SHARE: &[(&str, Slot)] = &[("n", Slot::Percent { min: 5, max: 100 })];
const AREA: &[(&str, Slot)] = &[("size", Slot::Area)];
const NUMBER: &[(&str, Slot)] = &[("n", Slot::Number { min: 1, max: 10 })];

/// A change to one window that undo reverses.
const fn window(id: &'static str, way: Way, title: &'static str, done: &'static str) -> Card {
    Card {
        id,
        title,
        done,
        how: How::Do(Owner::Window),
        effect: Effect::Back,
        at_most: Enter::Now,
        leaves: Leaves::Stays,
        way,
        things: WINDOW,
        slots: &[],
    }
}

/// The end of a window. The box closes first, or no window would be in use
/// after it.
const fn end(id: &'static str, title: &'static str, done: &'static str) -> Card {
    Card {
        effect: Effect::Loses,
        at_most: Enter::Twice,
        leaves: Leaves::First,
        ..window(id, Way::Close, title, done)
    }
}

/// A way to another workspace or screen.
const fn go(id: &'static str, way: Way, title: &'static str, done: &'static str) -> Card {
    Card {
        leaves: Leaves::Goes,
        things: WORKSPACE,
        ..window(id, way, title, done)
    }
}

/// A change to the window of an app that is named.
const fn of_app(id: &'static str, way: Way, title: &'static str, done: &'static str) -> Card {
    Card {
        things: &["window", "app"],
        slots: APP,
        ..window(id, way, title, done)
    }
}

/// A change to the window on one side of the workspace.
const fn of_side(id: &'static str, way: Way, title: &'static str, done: &'static str) -> Card {
    Card {
        slots: SIDE,
        ..window(id, way, title, done)
    }
}

/// A way to another window.
const fn to_window(id: &'static str, way: Way, title: &'static str, done: &'static str) -> Card {
    Card {
        leaves: Leaves::Goes,
        ..window(id, way, title, done)
    }
}

/// A change to this window with one value in it.
const fn by(slots: &'static [(&'static str, Slot)], card: Card) -> Card {
    Card { slots, ..card }
}

/// A question about the windows.
const fn asks(id: &'static str, title: &'static str) -> Card {
    Card {
        how: How::Tell(Owner::Window),
        effect: Effect::Free,
        ..window(id, Way::Show, title, "")
    }
}

pub const CARDS: &[Card] = &[
    end("window.close", "Close this window", "Closed the window."),
    end("window.kill", "End this program by force", "Ended the program."),
    Card {
        things: COVERS,
        ..window("window.full", Way::On, "Make this window full screen", "The window is full screen.")
    },
    Card {
        things: COVERS,
        ..window("window.unfull", Way::Off, "Leave full screen", "The window left full screen.")
    },
    Card {
        things: COVERS,
        ..window("window.max", Way::On, "Make this window fill the screen", "The window fills the screen.")
    },
    window("window.min", Way::Off, "Minimize this window", "Minimized the window."),
    window("window.restore", Way::Show, "Bring back the minimized window", "The window is back."),
    window("all.restore", Way::Show, "Bring back every minimized window", "Brought back the minimized windows."),
    window("window.float", Way::On, "Let this window float", "The window floats."),
    window("window.tile", Way::Off, "Tile this window", "The window is tiled."),
    window(
        "window.float_flip",
        Way::Next,
        "Switch this window between floating and tiled",
        "Switched between floating and tiled.",
    ),
    window("window.pop", Way::On, "Pop this window out, on top on every workspace", "The window is popped out."),
    window("window.unpop", Way::Off, "Put the popped out window back", "The window is back in its tile."),
    window(
        "window.tiled_full",
        Way::On,
        "Full screen inside the tile of this window",
        "The app fills its tile as if it were full screen.",
    ),
    window(
        "window.tiled_unfull",
        Way::Off,
        "Leave full screen inside the tile",
        "The app is no longer told that it is full screen.",
    ),
    window("window.pin", Way::On, "Keep this window on top", "The window stays on top."),
    window("window.unpin", Way::Off, "Stop keeping this window on top", "The window no longer stays on top."),
    window("window.center", Way::Set, "Center this window", "Centered the window."),
    window("window.bigger", Way::Up, "Make this window bigger", "The window is bigger."),
    window("window.smaller", Way::Down, "Make this window smaller", "The window is smaller."),
    window("window.wider", Way::Up, "Make this window wider", "The window is wider."),
    window("window.narrower", Way::Down, "Make this window narrower", "The window is narrower."),
    window("window.taller", Way::Up, "Make this window taller", "The window is taller."),
    window("window.shorter", Way::Down, "Make this window shorter", "The window is shorter."),
    by(BY, window("window.bigger_by", Way::Up, "Make this window {n} pixels bigger", "The window is bigger.")),
    by(BY, window("window.smaller_by", Way::Down, "Make this window {n} pixels smaller", "The window is smaller.")),
    by(BY, window("window.wider_by", Way::Up, "Make this window {n} pixels wider", "The window is wider.")),
    by(
        BY,
        window("window.narrower_by", Way::Down, "Make this window {n} pixels narrower", "The window is narrower."),
    ),
    by(BY, window("window.taller_by", Way::Up, "Make this window {n} pixels taller", "The window is taller.")),
    by(BY, window("window.shorter_by", Way::Down, "Make this window {n} pixels shorter", "The window is shorter.")),
    by(TO, window("window.width", Way::Set, "Make this window {n} pixels wide", "The window has its new width.")),
    by(TO, window("window.height", Way::Set, "Make this window {n} pixels high", "The window has its new height.")),
    by(
        SHARE,
        window("window.share", Way::Set, "Make this window {n}% of the screen wide", "The window has its new width."),
    ),
    by(AREA, window("window.sized", Way::Set, "Make this window {size} pixels", "The window has its new size.")),
    window(
        "window.width_save",
        Way::Set,
        "Save the width of this window",
        "Saved the width. To get it back later, type: restore the window width",
    ),
    window("window.width_back", Way::Back, "Give this window its saved width", "The window has its saved width."),
    window("window.even", Way::Set, "Give both windows here the same size", "The windows have the same size."),
    window("window.split", Way::Next, "Turn the split of this window the other way", "The split goes the other way."),
    window("window.beside", Way::Set, "Put the windows here side by side", "The windows are side by side."),
    window(
        "window.stacked",
        Way::Set,
        "Put the windows here one above the other",
        "The windows are one above the other.",
    ),
    window("window.swap", Way::Next, "Swap this window with the other one here", "The windows changed places."),
    window("window.tabs", Way::On, "Group the windows here as tabs", "The windows are tabs in one place."),
    window(
        "window.group_on",
        Way::On,
        "Make this window a group",
        "The window is a group. A window that opens beside it becomes a tab.",
    ),
    window("window.group_flip", Way::Next, "Start or break up a group of windows", "Switched the group of this window."),
    window("window.ungroup", Way::Off, "Break up this group of windows", "The windows are out of the group."),
    window("window.join", Way::On, "Move this window into the group here", "The window is a tab of the group."),
    by(
        SIDE,
        window(
            "window.join_side",
            Way::On,
            "Make this window a tab of the {side} one",
            "The window is a tab of the {side} one.",
        ),
    ),
    window("window.leave_group", Way::Off, "Take this window out of its group", "The window is out of the group."),
    window("window.left", Way::Left, "Swap this window with the one on the left", "The window moved to the left."),
    window("window.right", Way::Right, "Swap this window with the one on the right", "The window moved to the right."),
    window("window.up", Way::Up, "Swap this window with the one above", "The window moved up."),
    window("window.down", Way::Down, "Swap this window with the one below", "The window moved down."),
    Card {
        things: &["window", "workspace"],
        slots: NUMBER,
        ..window("window.to_ws", Way::Set, "Move this window to workspace {n}", "The window is on workspace {n}.")
    },
    Card {
        things: &["window", "monitor", "screen"],
        ..window("window.to_screen", Way::Next, "Move this window to the other screen", "The window is on the other screen.")
    },
    Card {
        things: &["window", "monitor", "screen"],
        slots: SIDE,
        ..window("window.to_side", Way::Set, "Move this window to the {side} screen", "The window is on the {side} screen.")
    },
    window(
        "window.to_next",
        Way::Next,
        "Move this window to the next workspace",
        "The window is on the next workspace.",
    ),
    window(
        "window.to_prev",
        Way::Back,
        "Move this window to the previous workspace",
        "The window is on the previous workspace.",
    ),
    window(
        "window.to_empty",
        Way::Set,
        "Move this window to an empty workspace",
        "The window has a workspace to itself.",
    ),
    window("window.to_scratch", Way::Off, "Move this window to the scratchpad", "The window is on the scratchpad."),
    Card {
        slots: APP_NUMBER,
        ..of_app("app.to_ws", Way::Set, "Move {app} to workspace {n}", "{app} is on workspace {n}.")
    },
    of_app("app.to_next", Way::Next, "Move {app} to the next workspace", "{app} is on the next workspace."),
    of_app("app.to_prev", Way::Back, "Move {app} to the previous workspace", "{app} is on the previous workspace."),
    of_app("app.to_empty", Way::Set, "Move {app} to an empty workspace", "{app} has a workspace to itself."),
    of_app("app.to_screen", Way::Next, "Move {app} to the other screen", "{app} is on the other screen."),
    Card {
        things: &["window", "app", "monitor", "screen"],
        slots: APP_SIDE,
        ..of_app("app.to_side", Way::Set, "Move {app} to the {side} screen", "{app} is on the {side} screen.")
    },
    of_app("app.here", Way::Show, "Bring {app} to this workspace", "{app} is on this workspace."),
    of_app("app.min", Way::Off, "Minimize {app}", "Minimized {app}."),
    of_app("app.full", Way::On, "Make {app} full screen", "{app} is full screen."),
    of_app("app.max", Way::On, "Make {app} fill the screen", "{app} fills the screen."),
    of_app("app.float", Way::On, "Let {app} float", "{app} floats."),
    of_app("app.pin", Way::On, "Keep {app} on top", "{app} stays on top."),
    of_app("app.unpin", Way::Off, "Stop keeping {app} on top", "{app} no longer stays on top."),
    of_app("app.center", Way::Set, "Center {app}", "Centered {app}."),
    of_app("app.bigger", Way::Up, "Make the window of {app} bigger", "{app} is bigger."),
    of_app("app.smaller", Way::Down, "Make the window of {app} smaller", "{app} is smaller."),
    of_app("app.wider", Way::Up, "Make the window of {app} wider", "{app} is wider."),
    of_app("app.narrower", Way::Down, "Make the window of {app} narrower", "{app} is narrower."),
    of_app("app.left", Way::Left, "Swap {app} with the window on the left", "{app} moved to the left."),
    of_app("app.right", Way::Right, "Swap {app} with the window on the right", "{app} moved to the right."),
    Card {
        slots: SIDE,
        ..end("side.close", "Close the {side} window", "Closed the {side} window.")
    },
    Card {
        things: COVERS,
        ..of_side("side.full", Way::On, "Make the {side} window full screen", "The {side} window is full screen.")
    },
    of_side("side.min", Way::Off, "Minimize the {side} window", "Minimized the {side} window."),
    of_side("side.bigger", Way::Up, "Make the {side} window bigger", "The {side} window is bigger."),
    of_side("side.smaller", Way::Down, "Make the {side} window smaller", "The {side} window is smaller."),
    of_side("side.wider", Way::Up, "Make the {side} window wider", "The {side} window is wider."),
    of_side("side.narrower", Way::Down, "Make the {side} window narrower", "The {side} window is narrower."),
    Card {
        things: &["window", "workspace"],
        slots: SIDE_NUMBER,
        ..of_side("side.to_ws", Way::Set, "Move the {side} window to workspace {n}", "The {side} window is on workspace {n}.")
    },
    Card {
        things: &["window", "monitor", "screen"],
        ..of_side(
            "side.to_screen",
            Way::Next,
            "Move the {side} window to the other screen",
            "The {side} window is on the other screen.",
        )
    },
    Card {
        things: &["window", "workspace"],
        ..end("here.close", "Close every window on this workspace", "Closed the windows of this workspace.")
    },
    Card {
        how: How::Cmd("hyprland window close all"),
        leaves: Leaves::Stays,
        ..end("all.close", "Close every window", "Closed every window.")
    },
    to_window("window.last", Way::Back, "Go to the window from before", "This is the window from before."),
    to_window("window.next", Way::Next, "Go to the next window", "This is the next window."),
    to_window("window.prev", Way::Back, "Go to the window before this one", "This is the window before."),
    to_window("window.tab_next", Way::Next, "Go to the next tab of this group", "This is the next tab."),
    to_window("window.tab_prev", Way::Back, "Go to the previous tab of this group", "This is the tab before."),
    by(TAB, to_window("window.tab_go", Way::Set, "Go to tab {n} of this group", "This is tab {n}.")),
    to_window("window.at_left", Way::Left, "Go to the window on the left", "This is the window on the left."),
    to_window("window.at_right", Way::Right, "Go to the window on the right", "This is the window on the right."),
    to_window("window.at_top", Way::Up, "Go to the window above", "This is the window above."),
    to_window("window.at_bottom", Way::Down, "Go to the window below", "This is the window below."),
    // The words may fit a title by chance, so the plan is always read first.
    Card {
        at_most: Enter::Twice,
        slots: TEXT,
        ..to_window("window.titled", Way::Show, "Go to the window with {text}", "This is the window with {text}.")
    },
    to_window("window.terminal", Way::Show, "Go to the terminal window", "This is the terminal window."),
    asks("window.list", "Say which windows are open"),
    asks("window.this", "Say which window this is"),
    asks("window.size", "Say how large this window is"),
    asks("window.is_full", "Say whether this window is full screen"),
    asks("window.is_float", "Say whether this window floats"),
    asks("window.is_tab", "Say whether this window is in a group"),
    asks("window.minimized", "Say which windows are minimized"),
    asks("window.group", "Say how windows become tabs"),
    asks("window.corner", "Say where a window can go"),
    Card {
        things: WORKSPACE,
        ..asks("ws.which", "Say which workspace this is")
    },
    Card {
        things: WORKSPACE,
        slots: NUMBER,
        ..asks("ws.what", "Say what is on workspace {n}")
    },
    Card {
        how: How::Switch(Switch::Square, true),
        ..window("square.on", Way::On, "Make a window on its own square", "A window on its own is square.")
    },
    Card {
        how: How::Switch(Switch::Square, false),
        ..window("square.off", Way::Off, "Let a window on its own fill the screen", "A window on its own fills the screen.")
    },
    window("window.glass", Way::On, "Make this window see-through", "The window is see-through."),
    window("window.solid", Way::Off, "Make this window solid", "The window is solid."),
    Card {
        slots: NUMBER,
        ..go("ws.go", Way::Set, "Go to workspace {n}", "This is workspace {n}.")
    },
    go("ws.next", Way::Next, "Go to the next workspace", "This is the next workspace."),
    go("ws.prev", Way::Back, "Go to the previous workspace", "This is the previous workspace."),
    go("ws.last", Way::Back, "Go back to the last workspace", "This is the workspace from before."),
    go("ws.empty", Way::Set, "Go to an empty workspace", "This workspace is empty."),
    window("ws.scratch", Way::Next, "Show or hide the scratchpad", "Switched the scratchpad."),
    Card {
        how: How::Cmd("hyprland workspace layout toggle"),
        things: WORKSPACE,
        ..window("ws.layout", Way::Next, "Switch this workspace to the next layout", "Switched to the next layout.")
    },
    Card {
        things: SCREEN,
        ..go("screen.next", Way::Next, "Go to the other screen", "This is the other screen.")
    },
];

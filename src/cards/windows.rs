//! Cards with deeds of `window.rs`. Their phrases are in `src/data/phrases/windows.tsv`.

use super::*;

const WINDOW: &[&str] = &["window"];
/// "Full screen" and "fill the screen" have the word for a screen in them.
const COVERS: &[&str] = &["window", "screen"];
const WORKSPACE: &[&str] = &["workspace"];
const SCREEN: &[&str] = &["monitor", "screen"];
/// Omarchy has ten workspaces on each screen.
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
    window("window.float", Way::On, "Let this window float", "The window floats."),
    window("window.tile", Way::Off, "Tile this window", "The window is tiled."),
    window("window.pin", Way::On, "Keep this window on top", "The window stays on top."),
    window("window.unpin", Way::Off, "Stop keeping this window on top", "The window no longer stays on top."),
    window("window.center", Way::Set, "Center this window", "Centered the window."),
    window("window.bigger", Way::Up, "Make this window bigger", "The window is bigger."),
    window("window.smaller", Way::Down, "Make this window smaller", "The window is smaller."),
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

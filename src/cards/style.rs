//! Cards for the look, the bar, the keyboard and the notifications, most of them
//! with deeds of `style.rs`. Their phrases are in `src/data/phrases/style.tsv`.

use super::today::{card, free, opens, reads, with};
use super::*;
use crate::look::Pick;

const STYLE: How = How::Do(Owner::Style);
const WIDGET: &[(&str, Slot)] = &[("widget", Slot::Widget)];

const fn asks(id: &'static str, title: &'static str, things: &'static [&'static str]) -> Card {
    Card {
        at_most: Enter::Now,
        ..free(id, title, "", How::Tell(Owner::Style), Way::Show, things)
    }
}

/// Omarchy's own window for it installs something or asks for the password.
const fn window(id: &'static str, title: &'static str, done: &'static str, things: &'static [&'static str]) -> Card {
    Card {
        effect: Effect::Asks,
        at_most: Enter::Twice,
        ..opens(id, title, done, STYLE, Way::Set, things)
    }
}

/// One line for each card, to read it as the table it is.
#[rustfmt::skip]
pub const CARDS: &[Card] = &[
    reads("icons.arcade", "Use the Arcade icons, drawn in pixels", "The icons are the Arcade set.", STYLE, Way::Set, &["icons"]),
    reads("icons.paper", "Use the Papercraft icons, in the colors of the theme", "The icons are the Papercraft set.", STYLE, Way::Set, &["icons"]),
    reads("icons.original", "Show every app with its own icon", "Every app has its own icon.", STYLE, Way::Set, &["icons"]),
    opens("icons.pick", "Open the list of icon sets", "Opened the list of icon sets.", STYLE, Way::Open, &["icons"]),
    Card { effect: Effect::Asks, at_most: Enter::Twice, ..opens("icons.more", "Install more icon sets", "Opened the icon sets to install.", STYLE, Way::Open, &["icons"]) },
    card("dock.glassy", "Make the dock glassy", "The dock is glassy.", STYLE, Way::Set, &["dock"]),
    card("dock.clear", "Make the dock see-through", "The dock is see-through.", STYLE, Way::Set, &["dock"]),
    card("dock.auto", "Give the dock its usual background", "The dock has its usual background.", STYLE, Way::Back, &["dock"]),
    card("dock.empty", "Show the dock only while no window is open", "The dock hides once a window is open.", STYLE, Way::Set, &["dock"]),
    card("bar.glassy", "Make the bar glassy", "The bar is glassy.", How::Cmd("bar background glassy"), Way::Set, &["bar"]),
    reads("bar.usual", "Put the bar back to how Omarchy ships it", "The bar is as Omarchy ships it.", STYLE, Way::Back, &["bar"]),
    card("percent.on", "Show the battery percentage in the bar", "The bar shows the percentage.", STYLE, Way::On, &["battery", "bar"]),
    card("percent.off", "Hide the battery percentage in the bar", "The bar hides the percentage.", STYLE, Way::Off, &["battery", "bar"]),
    card("signs.on", "Always show every sign in the bar", "The signs in the bar always show.", STYLE, Way::On, &["bar"]),
    card("signs.off", "Show the signs in the bar only when they are on", "The signs in the bar show when they are on.", STYLE, Way::Off, &["bar"]),
    with(WIDGET, reads("widget.on", "Put {widget} on the bar", "Put {widget} on the bar.", STYLE, Way::On, &["bar"])),
    with(WIDGET, reads("widget.off", "Take {widget} off the bar", "Took {widget} off the bar.", STYLE, Way::Off, &["bar"])),
    with(WIDGET, reads("widget.left", "Move {widget} to the left of the bar", "Moved {widget} to the left of the bar.", STYLE, Way::Left, &["bar"])),
    with(WIDGET, reads("widget.middle", "Move {widget} to the middle of the bar", "Moved {widget} to the middle of the bar.", STYLE, Way::Set, &["bar"])),
    with(WIDGET, reads("widget.right", "Move {widget} to the right of the bar", "Moved {widget} to the right of the bar.", STYLE, Way::Right, &["bar"])),
    card("glass.frosted", "Make windows glassy", "Windows are glassy.", How::Cmd("hyprland window transparency glassy"), Way::On, &["window"]),
    card("corners.theme", "Let the theme decide on the window corners", "The theme decides on the window corners.", How::Cmd("hyprland corners theme"), Way::Back, &["corners"]),
    card("blur.on", "Blur what is behind windows", "What is behind windows is blurred.", How::Set("decoration.blur.enabled", "on"), Way::On, &["window"]),
    card("blur.off", "Turn the blur behind windows off", "The blur is off.", How::Set("decoration.blur.enabled", "off"), Way::Off, &["window"]),
    card("shadow.on", "Give windows a shadow", "Windows have a shadow.", How::Set("decoration.shadow.enabled", "on"), Way::On, &["window"]),
    card("shadow.off", "Take the shadow of windows away", "Windows have no shadow.", How::Set("decoration.shadow.enabled", "off"), Way::Off, &["window"]),
    card("dim.on", "Dim the windows that are not in use", "Windows that are not in use are dimmed.", How::Set("decoration.dim_inactive", "on"), Way::On, &["window"]),
    card("dim.off", "Stop dimming the other windows", "The other windows are not dimmed.", How::Set("decoration.dim_inactive", "off"), Way::Off, &["window"]),
    card("borders.usual", "Give the window borders the color of the theme", "The borders have the color of the theme.", How::Set("general.col.active_border", "reset"), Way::Back, &["window"]),
    card("square.on", "Keep a window on its own square", "A window on its own is square.", How::Switch(Switch::Square, true), Way::On, &["window"]),
    card("square.off", "Let a window on its own fill the screen", "A window on its own fills the screen.", How::Switch(Switch::Square, false), Way::Off, &["window"]),
    reads("wall.before", "Show the background before this one", "Went back a background.", STYLE, Way::Back, &["wallpaper"]),
    opens("wall.folder", "Open the folder for your own backgrounds", "Opened the folder for your own backgrounds.", STYLE, Way::Open, &["wallpaper", "folder"]),
    reads("theme.next", "Use the next theme", "Switched to the next theme.", STYLE, Way::Next, &["theme"]),
    reads("theme.before", "Use the theme before this one in the list", "Switched to the theme before it.", STYLE, Way::Back, &["theme"]),
    reads("theme.last", "Use the theme you had before", "The theme is the one you had before.", How::Look(Pick::LastTheme), Way::Back, &["theme"]),
    opens("theme.more", "Open the page with more themes", "Opened the page with more themes.", STYLE, Way::Open, &["theme"]),
    Card { effect: Effect::Asks, at_most: Enter::Twice, ..opens("font.more", "Open the fonts to install", "Opened the fonts to install.", STYLE, Way::Open, &["font"]) },
    opens("layout.next", "Use the next keyboard layout", "Switched to the next keyboard layout.", STYLE, Way::Next, &["keys", "language"]),
    opens("layout.back", "Use the keyboard layout before this one", "Switched back a keyboard layout.", STYLE, Way::Back, &["keys", "language"]),
    opens("layout.pick", "Choose the keyboard layouts", "Opened the keyboard layouts.", How::Cmd("menu summon setup.typing.keyboard"), Way::Open, &["keys", "language"]),
    opens("method.pick", "Choose the input methods", "Opened the input methods.", How::Cmd("menu summon setup.typing.input"), Way::Open, &["keys", "language"]),
    opens("input.edit", "Open the settings file for the keyboard, mouse and touchpad", "Opened the settings file.", How::Cmd("menu summon setup.input"), Way::Open, &["keys", "touchpad", "cursor", "settings"]),
    opens("keys.tmux", "Show the keys of tmux", "Opened the keys of tmux.", STYLE, Way::Show, &["keys"]),
    opens("keys.herdr", "Show the keys of Herdr", "Opened the keys of Herdr.", STYLE, Way::Show, &["keys"]),
    opens("brand.saver", "Edit the text of the screensaver", "Opened the text of the screensaver.", STYLE, Way::Open, &["saver"]),
    opens("brand.picture", "Pick a picture for the screensaver", "Opened the pictures for the screensaver.", STYLE, Way::Open, &["saver"]),
    opens("brand.about", "Change the logo of the about window", "Opened the menu for the about window.", STYLE, Way::Open, &["about"]),
    card("clock.day", "Show the weekday next to the time", "The clock shows the weekday.", How::Set("clock.style", "weekday"), Way::On, &["clock", "bar"]),
    card("click.two", "Right-click with two fingers on the touchpad", "Two fingers are a right click.", How::Set("input.touchpad.clickfinger_behavior", "on"), Way::On, &["touchpad"]),
    card("click.edge", "Right-click in the bottom right corner of the touchpad", "The bottom right corner is a right click.", How::Set("input.touchpad.clickfinger_behavior", "off"), Way::Off, &["touchpad"]),
    opens("keys.edit", "Open the file with your key bindings", "Opened the file with your key bindings.", How::Cmd("menu summon setup.keybindings"), Way::Open, &["keys"]),
    window("write.japanese", "Add Japanese typing (Mozc)", "Opened the window that adds Japanese.", &["keys", "language"]),
    window("write.korean", "Add Korean typing (Hangul)", "Opened the window that adds Korean.", &["keys", "language"]),
    window("write.chinese", "Add Chinese typing (Pinyin)", "Opened the window that adds Chinese.", &["keys", "language"]),
    window("write.zhuyin", "Add Chinese typing with Zhuyin (Chewing)", "Opened the window that adds Zhuyin.", &["keys", "language"]),
    window("write.cangjie", "Add Chinese typing with Cangjie", "Opened the window that adds Cangjie.", &["keys", "language"]),
    window("fkeys.first", "Make the top row send F1 to F12 without Fn", "Opened the window that sets the top row.", &["keys"]),
    window("fkeys.media", "Make the top row send the media keys without Fn", "Opened the window that sets the top row.", &["keys"]),
    window("touchpad.again", "Restart the touchpad", "Opened the window that restarts the touchpad.", &["touchpad"]),
    with(&[("n", Slot::Percent { min: 0, max: 100 })], card("keylight.set", "Set the keyboard light to {n}%", "The keyboard light is at {n}%.", STYLE, Way::Set, &["keylight"])),
    card("keylight.on", "Turn the keyboard light on", "The keyboard light is on.", STYLE, Way::On, &["keylight"]),
    opens("alerts.open", "Open what the last notification is about", "Opened the last notification.", STYLE, Way::Open, &["notification"]),
    opens("alerts.keys", "Go through the notifications with the keyboard", "The keyboard is with the notifications. Escape gives it back.", STYLE, Way::Open, &["notification"]),
    free("alerts.drop", "Dismiss the last notification", "Dismissed the last notification.", STYLE, Way::Close, &["notification"]),
    asks("ask.icons", "Which icon set is in use", &["icons"]),
    asks("ask.layouts", "Which keyboard layouts are set up", &["keys"]),
    asks("ask.gestures", "What swipes on the touchpad do", &["touchpad"]),
    asks("ask.no_gestures", "How to turn the touchpad swipes off", &["touchpad"]),
    asks("ask.caps", "What Caps Lock does", &["keys"]),
    asks("ask.kept", "How long notifications are kept", &["notification"]),
    asks("ask.held", "What do not disturb does with notifications", &["quiet", "notification"]),
    asks("ask.keylight", "How bright the keyboard light is", &["keylight"]),
    asks("ask.pictures", "How many backgrounds the theme has", &["wallpaper"]),
    asks("ask.widgets", "What is on the bar", &["bar"]),
];

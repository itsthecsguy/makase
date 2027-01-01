//! Is a plan about the thing the request names?
//!
//! The model writes the nearest thing it knows, and can be sure of it. "Pin
//! this window on top" moved the dock to the top, "float this window" changed
//! every new workspace, and "clear the notifications" deleted the reminders.
//! So the things a request names are held against the things its actions touch.
//!
//! There are two ways to stray. An action touches nothing that is named, while
//! something else is named that no action touches. Or the request names a thing
//! that stands for itself, such as this one window, and no action is for it.
//! Either way the plan is shown as a guess. Words that name nothing known here
//! prove nothing, so "make it cozy" is left to the model and how sure it was.

use crate::action::{Action, BindTarget};
use crate::find::{split, stem};
use crate::policy;
use crate::request::{is_reminder, parts};
use crate::switch;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thing {
    Notifications,
    Reminders,
    /// This window and no other.
    OneWindow,
    Windows,
    Workspaces,
    Layout,
    WholeScreen,
    Bar,
    Dock,
    Themes,
    Fonts,
    Wallpaper,
    Screen,
    Brightness,
    Night,
    Sound,
    Microphone,
    Music,
    Keyboard,
    Mouse,
    Touchpad,
    Touchscreen,
    Bluetooth,
    Network,
    Vpn,
    Dns,
    Power,
    Battery,
    Clipboard,
    Screenshots,
    /// One that was taken before.
    OldScreenshot,
    Recording,
    Clock,
    Lock,
    Screensaver,
    Sleep,
    Gaps,
    Borders,
    Corners,
    Blur,
    Shadows,
    Opacity,
    Animations,
    Browser,
    Terminal,
    Editor,
    Emoji,
    Files,
    Printer,
    Camera,
    Phone,
    Password,
    Weather,
    Language,
}

use Thing::*;

/// What each is called. More than one word is a phrase.
const NAMES: &[(Thing, &[&str])] = &[
    (
        Notifications,
        &[
            "notification",
            "notifs",
            "notif",
            "popup",
            "popups",
            "pop-up",
            "pop-ups",
            "toast",
            "alerts",
            "disturb",
            "dnd",
            "silencing",
        ],
    ),
    (Reminders, &["reminder", "remind", "timer", "timers", "alarm", "alarms", "countdown"]),
    (
        OneWindow,
        &[
            "this window",
            "that window",
            "current window",
            "active window",
            "focused window",
            "focussed window",
            "this app",
            "one window",
            "window on top",
            "float it",
            "float this",
            "full screen this",
            "full screen it",
            "fullscreen this",
            "fullscreen it",
        ],
    ),
    (Windows, &["window", "windows"]),
    (Workspaces, &["workspace", "workspaces"]),
    (Layout, &["layout", "tiling", "tiled", "dwindle", "scrolling layout", "floating", "float"]),
    (WholeScreen, &["fullscreen", "full screen", "full-screen", "zen"]),
    (Bar, &["bar", "topbar", "waybar", "menubar", "statusbar", "taskbar", "top panel"]),
    (Dock, &["dock"]),
    (Themes, &["theme", "themes", "colorscheme", "color scheme"]),
    (Fonts, &["font", "fonts", "typeface", "text size"]),
    (Wallpaper, &["wallpaper", "wallpapers", "background", "backgrounds", "backdrop"]),
    (
        Screen,
        &["screen", "the display", "my display", "external display", "laptop display", "monitor", "displays"],
    ),
    (Brightness, &["brightness", "brighter", "dimmer", "backlight"]),
    (Night, &["night light", "nightlight", "night-light", "blue light"]),
    (Sound, &["sound", "audio", "volume", "speaker", "speakers", "headphones"]),
    (Microphone, &["mic", "microphone", "mics", "microphones"]),
    (Music, &["music", "song", "songs", "track", "album", "playlist", "podcast", "video", "movie"]),
    (Keyboard, &["keyboard", "typing", "key repeat", "capslock", "numlock"]),
    (Mouse, &["mouse", "pointer", "cursor"]),
    (Touchpad, &["touchpad", "trackpad"]),
    (Touchscreen, &["touchscreen", "touch screen"]),
    (Bluetooth, &["bluetooth", "airpods", "headset"]),
    (Network, &["wifi", "wi-fi", "internet", "network"]),
    (Vpn, &["vpn", "tailscale"]),
    (Dns, &["dns"]),
    (Power, &["power profile", "power mode", "power saver", "performance"]),
    (Battery, &["battery"]),
    (Clipboard, &["clipboard"]),
    (Screenshots, &["screenshot", "screenshots", "screen shot", "screengrab"]),
    (
        OldScreenshot,
        &[
            "last screenshot",
            "latest screenshot",
            "previous screenshot",
            "recent screenshot",
            "my screenshots",
            "the screenshots",
            "old screenshots",
            "screenshots folder",
        ],
    ),
    (Recording, &["recording", "screenrecord", "screencast"]),
    (Clock, &["clock", "calendar"]),
    (Lock, &["lock", "unlock"]),
    (Screensaver, &["screensaver", "screen saver"]),
    (Sleep, &["sleep", "suspend", "hibernate", "awake", "idle"]),
    (Gaps, &["gap", "gaps"]),
    (Borders, &["border", "borders"]),
    (Corners, &["corner", "corners", "rounding"]),
    (Blur, &["blur"]),
    (Shadows, &["shadow", "shadows"]),
    (Opacity, &["opacity", "transparency", "transparent", "opaque", "see-through"]),
    (Animations, &["animation", "animations"]),
    (Browser, &["browser"]),
    (Terminal, &["terminal"]),
    (Editor, &["editor"]),
    (Emoji, &["emoji", "emojis"]),
    (Files, &["file", "files", "folder", "folders", "trash", "downloads"]),
    (Printer, &["printer"]),
    (Camera, &["webcam", "camera"]),
    (Phone, &["phone"]),
    (Password, &["password", "passwords"]),
    (Weather, &["weather", "forecast"]),
    (Language, &["language"]),
];

/// A request that names one of these means it, whatever else it says.
const THEMSELVES: &[Thing] = &[Notifications, OneWindow, OldScreenshot];

/// What each command touches, by its first words. The longest that fits counts.
const COMMANDS: &[(&str, &[Thing])] = &[
    ("theme", &[Themes]),
    ("theme bg", &[Wallpaper]),
    ("font", &[Fonts, Language]),
    ("display text size", &[Fonts, Screen]),
    ("bar", &[Bar]),
    ("bar background", &[Bar, Wallpaper]),
    ("toggle bar", &[Bar]),
    ("dock", &[Dock]),
    ("hyprland corners", &[Corners, Windows]),
    ("hyprland window transparency", &[Opacity, Windows]),
    ("hyprland window gaps", &[Gaps, Windows]),
    ("hyprland workspace layout", &[Layout, Screen]),
    ("hyprland window single square aspect", &[Windows, OneWindow]),
    ("hyprland window close all", &[Windows]),
    ("hyprland monitor", &[Screen]),
    ("toggle animations", &[Animations, Windows]),
    ("toggle fullscreen desktop", &[WholeScreen]),
    ("toggle nightlight", &[Night, Screen, Brightness]),
    ("brightness display", &[Brightness, Screen]),
    ("brightness keyboard", &[Brightness, Keyboard]),
    ("audio output", &[Sound, Music, Bluetooth]),
    ("audio input", &[Microphone]),
    ("bluetooth", &[Bluetooth]),
    ("toggle touchpad", &[Touchpad]),
    ("toggle touchscreen", &[Touchscreen, Screen]),
    ("network band", &[Network]),
    ("dns", &[Dns, Network]),
    ("powerprofiles", &[Power, Battery]),
    ("capture screenshot", &[Screenshots, OneWindow, WholeScreen, Screen, Clipboard]),
    ("toggle idle", &[Sleep, Screen, Lock, Screensaver]),
    ("toggle notification silencing", &[Notifications]),
    ("shell notifications", &[Notifications]),
    ("toggle screensaver", &[Screensaver]),
    ("toggle suspend", &[Sleep]),
    ("reminder", &[Reminders]),
    ("default browser", &[Browser]),
    ("default terminal", &[Terminal]),
    ("default editor", &[Editor]),
    ("system lock", &[Lock, Screen]),
    ("system", &[]),
    ("launch screensaver", &[Screensaver]),
    ("launch about", &[]),
    ("restart wifi", &[Network]),
    ("restart bluetooth", &[Bluetooth]),
    ("restart audio", &[Sound]),
    ("restart shell", &[Bar]),
    ("shell shell toggle omarchy.clipboard", &[Clipboard]),
    ("shell shell toggle omarchy.emojis", &[Emoji]),
    ("shell shell toggle omarchy.audio", &[Sound, Microphone]),
    ("shell shell toggle omarchy.bluetooth", &[Bluetooth, Sound]),
    ("shell shell toggle omarchy.monitor", &[Screen, Brightness]),
    ("shell shell toggle omarchy.clock", &[Clock]),
    ("shell shell toggle omarchy.network", &[Network, Vpn]),
    ("shell shell toggle omarchy.power", &[Power, Battery]),
];

/// The same for settings.
const SETTINGS: &[(&str, &[Thing])] = &[
    ("input.", &[Mouse]),
    ("input.follow_mouse", &[Mouse, Windows]),
    ("input.touchpad.", &[Touchpad, Mouse]),
    ("gesture.", &[Touchpad, Workspaces]),
    ("input.repeat", &[Keyboard]),
    ("input.numlock", &[Keyboard, Lock]),
    ("input.kb_layout", &[Keyboard, Layout, Language]),
    // The Windows key and Caps Lock are keys.
    ("keyboard.", &[Keyboard, Layout, Windows, Lock]),
    ("general.gaps", &[Gaps, Windows, Screen]),
    ("general.border", &[Borders, Windows]),
    ("general.col.active", &[Borders, Windows, OneWindow]),
    ("general.col.inactive", &[Borders, Windows]),
    ("general.resize", &[Borders, Windows]),
    ("general.snap", &[Windows]),
    ("general.allow_tearing", &[Screen]),
    ("decoration.rounding", &[Corners, Windows]),
    ("decoration.active_opacity", &[Opacity, Windows, OneWindow]),
    ("decoration.inactive_opacity", &[Opacity, Windows]),
    ("decoration.dim", &[Windows, Brightness]),
    ("decoration.blur", &[Blur, Windows]),
    ("decoration.shadow", &[Shadows, Windows]),
    ("scrolling.", &[Layout, Windows, Screen]),
    ("dwindle.", &[Layout, Windows, Screen]),
    ("binds.workspace", &[Workspaces]),
    ("misc.focus", &[Windows]),
    ("misc.middle", &[Mouse, Clipboard]),
    ("misc.vrr", &[Screen, WholeScreen]),
    ("xwayland.", &[Windows, Screen]),
    ("cursor.", &[Mouse, Screen]),
    ("cursor.hide_on_key_press", &[Mouse, Keyboard]),
    ("idle.", &[Lock, Screensaver, Screen, Sleep]),
    ("clock.", &[Clock, Bar]),
    ("audio.", &[Sound, Music]),
    ("theme.color", &[Themes]),
];

/// What a menu entry touches besides the words of its label.
const ENTRIES: &[(&str, &[Thing])] = &[
    ("trigger.capture", &[Screen, WholeScreen, OneWindow]),
    ("trigger.capture.screenrecord", &[Recording, Screen, WholeScreen, OneWindow]),
    ("trigger.capture.screenshot", &[Screenshots, Screen, WholeScreen, OneWindow, Clipboard]),
    ("update.time", &[Clock]),
    ("learn.keybindings", &[Keyboard]),
    ("setup.", &[Files]),
    ("setup.keybindings", &[Keyboard, Files]),
];

/// What may follow "the window" when it is this one. "The window borders" are
/// the borders of every window.
const AFTER_THE_WINDOW: &[&str] = &[
    "to",
    "on",
    "up",
    "down",
    "left",
    "right",
    "away",
    "always",
    "full",
    "fullscreen",
    "full-screen",
    "float",
    "floating",
    "bigger",
    "smaller",
    "wider",
    "taller",
    "larger",
    "transparent",
    "see-through",
    "opaque",
    "please",
];

/// A request in the words it is compared by, one space around each.
fn read(text: &str) -> String {
    let words: Vec<String> = switch::plain(text).into_iter().filter(|word| !word.is_empty()).collect();
    format!(" {} ", words.join(" ")).replace(" num lock ", " numlock ").replace(" caps lock ", " capslock ")
}

fn names(said: &str, thing: Thing) -> bool {
    if thing == OneWindow {
        let mut after = said.split(" the window ").skip(1).map(|rest| rest.split(' ').next().unwrap_or_default());
        if after.any(|word| word.is_empty() || AFTER_THE_WINDOW.contains(&word)) {
            return true;
        }
    }
    let phrase = |name: &&str| said.contains(&format!(" {name} ")) || !name.contains(' ') && said.contains(&format!(" {name}s "));
    NAMES.iter().any(|(named, list)| *named == thing && list.iter().any(phrase))
}

fn touches(argv: &[String]) -> &'static [Thing] {
    let line = format!("{} ", argv.join(" "));
    let fits = COMMANDS.iter().filter(|(start, _)| line.starts_with(&format!("{start} ")));
    fits.max_by_key(|(start, _)| start.len()).map_or(&[], |(_, things)| things)
}

/// What is known of one action.
enum About {
    /// It is for whatever the request says: a key, a text, an app.
    Anything,
    Things(&'static [Thing]),
    /// A menu entry, by the words of its label.
    Entry(Vec<String>, &'static [Thing]),
}

fn about(action: &Action) -> About {
    match action {
        Action::Cmd { argv }
        | Action::Bind {
            target: BindTarget::Run(argv), ..
        } => {
            if let [menu, summon, route] = argv.as_slice() {
                if menu == "menu" && summon == "summon" {
                    // What is installed or removed goes by any name.
                    return if route.starts_with("install.") || route.starts_with("remove.") {
                        About::Anything
                    } else {
                        let more = ENTRIES.iter().filter(|(start, _)| route.starts_with(start));
                        let more = more.max_by_key(|(start, _)| start.len()).map_or(&[][..], |(_, things)| things);
                        About::Entry(split(policy::menu_label(route).unwrap_or(route)).iter().map(|word| stem(word)).collect(), more)
                    };
                }
            }
            let names_one = ["theme install", "theme remove", "dock pin", "dock unpin"];
            let line = argv.join(" ");
            // "Pin this window" has no app to pin.
            let points = argv.last().is_some_and(|name| ["this", "that", "it", "window"].contains(&name.as_str()));
            if !points && names_one.iter().any(|start| line.starts_with(start)) {
                return About::Anything;
            }
            let things = touches(argv);
            // A command that is in no table says nothing.
            if things.is_empty() {
                About::Anything
            } else {
                About::Things(things)
            }
        }
        Action::Set { key, .. } => {
            let fits = SETTINGS.iter().filter(|(start, _)| key.starts_with(start));
            fits.max_by_key(|(start, _)| start.len()).map_or(About::Anything, |(_, things)| About::Things(things))
        }
        _ => About::Anything,
    }
}

/// Whether the request holds a text of the user's own, where any word may
/// stand for itself.
fn holds_a_text(action: &Action) -> bool {
    is_reminder(action) && !matches!(action, Action::Cmd { argv } if argv.len() == 2 && argv[1].parse::<u32>().is_err())
}

/// True when `actions` are about something else than `text` names.
pub fn strays(text: &str, actions: &[Action]) -> bool {
    first_stray(text, actions).is_some()
}

fn first_stray(text: &str, actions: &[Action]) -> Option<Thing> {
    if actions.iter().any(crate::wire::is_talk) || actions.iter().any(holds_a_text) {
        return None;
    }
    let said = read(text);
    let named: Vec<Thing> = NAMES.iter().map(|(thing, _)| *thing).filter(|thing| names(&said, *thing)).collect();
    let stems: Vec<String> = split(text).iter().map(|word| stem(word)).collect();
    let all: Vec<About> = actions.iter().map(about).collect();
    let has = |one: &About, thing: Thing| match one {
        About::Anything => true,
        About::Things(things) => things.contains(&thing),
        About::Entry(_, more) if more.contains(&thing) => true,
        About::Entry(label, _) => NAMES.iter().any(|(other, list)| *other == thing && list.iter().any(|name| label.contains(&stem(name)))),
    };
    let left = |thing: &Thing| !all.iter().any(|one| has(one, *thing));
    let itself = named.iter().copied().find(|thing| THEMSELVES.contains(thing) && left(thing));
    let named_by = |one: &About| match one {
        About::Anything => true,
        About::Things(things) => things.iter().any(|thing| named.contains(thing)),
        About::Entry(label, more) => label.iter().any(|word| stems.contains(word)) || more.iter().any(|thing| named.contains(thing)),
    };
    itself.or_else(|| {
        let lost = all.iter().any(|one| !named_by(one));
        named.iter().copied().find(|thing| lost && left(thing))
    })
}

/// True when `action` destroys something that `text` does not name. That is
/// refused and not only shown as a guess.
pub fn harms(text: &str, action: &Action) -> bool {
    let Action::Cmd { argv } = action else { return false };
    let thing = match argv.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["reminder", "clear"] => Reminders,
        ["bar", "reset"] => Bar,
        ["theme", "remove", ..] => Themes,
        _ => return false,
    };
    const CLEARS: &[&str] = &[
        "clear", "delete", "remove", "cancel", "drop", "wipe", "dismiss", "close", "erase", "rid", "gone", "stop", "forget", "kill",
    ];
    let name = argv.get(2).map(|name| name.to_lowercase());
    let names_it = |part: &String| {
        let said = read(part);
        names(&said, thing) || name.as_ref().is_some_and(|name| said.contains(&format!(" {name} ")))
    };
    let parts = parts(&text.to_lowercase());
    if thing != Reminders {
        return !parts.iter().any(names_it);
    }
    // "Clear the alerts from Slack and show my reminders" names both, and the
    // reminders are not what is cleared.
    let clears = |part: &&String| CLEARS.iter().any(|word| read(part).contains(&format!(" {word} ")));
    let clearing: Vec<&String> = parts.iter().filter(clears).collect();
    if clearing.is_empty() {
        !parts.iter().any(names_it)
    } else {
        !clearing
            .iter()
            .any(|part| names_it(part) || [" them ", " it ", " those "].iter().any(|word| read(part).contains(word)) && parts.iter().any(names_it))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::Lists;

    fn lists() -> Lists {
        Lists {
            themes: ["Nord", "Tokyo Night", "Catppuccin", "Gruvbox", "Solarized"].map(String::from).to_vec(),
            fonts: vec!["JetBrainsMono Nerd Font".into(), "Hack Nerd Font".into()],
        }
    }

    /// A command, or `=key value` for a setting.
    fn action(line: &str) -> Action {
        match line.strip_prefix('=').and_then(|setting| setting.split_once(' ')) {
            Some((key, to)) => Action::Set { key: key.into(), to: to.into() },
            None => Action::Cmd {
                argv: line.split(' ').map(String::from).collect(),
            },
        }
    }

    #[test]
    fn a_plan_about_something_else_is_seen() {
        let plans = [
            ("clear all notifications", "reminder clear"),
            ("dismiss notifications", "reminder clear"),
            ("delete my notifications", "reminder clear"),
            ("close the popup", "hyprland window close all"),
            ("show my alerts", "reminder show"),
            ("what are my notifications", "reminder show"),
            ("mute notifications", "audio output mute"),
            ("no more popups", "hyprland window close all"),
            ("move notifications to the left", "bar position left"),
            ("notifications on the bottom", "dock position bottom"),
            ("make the notifications bigger", "display text size up"),
            ("notification sound off", "audio output mute"),
            ("pin this window on top", "dock position top"),
            ("float this window", "hyprland workspace layout default floating"),
            ("float it", "hyprland workspace layout default floating"),
            ("full screen this", "toggle fullscreen desktop on"),
            ("pin this window", "dock pin this"),
            ("make this window full screen", "toggle fullscreen desktop on"),
            ("make this window see-through", "hyprland window transparency transparent"),
            ("close this window", "hyprland window close all"),
            ("move this window to the left", "dock position left"),
            ("move this window left", "bar position left"),
            ("make this window bigger", "display text size up"),
            ("make this window opaque", "hyprland window transparency opaque"),
            ("put this window on the other monitor", "hyprland monitor internal off"),
            ("hide this window", "toggle bar"),
            ("make the window bigger", "hyprland window gaps toggle"),
            ("fullscreen the window", "toggle fullscreen desktop on"),
            ("move the window right", "dock position right"),
            ("resize this window", "=general.resize_on_border on"),
            ("minimize this window", "hyprland window gaps toggle"),
            ("keep that window on top", "bar position top"),
            ("swap this window with the next", "hyprland workspace layout toggle"),
            ("go to the next workspace", "hyprland workspace layout toggle"),
            ("previous workspace", "theme bg next"),
            ("switch to workspace 3", "hyprland workspace layout default dwindle"),
            ("move to workspace 2", "bar position left"),
            ("close this workspace", "hyprland window close all"),
            ("open my last screenshot", "capture screenshot fullscreen"),
            ("delete the last screenshot", "capture screenshot"),
            ("show my screenshots", "capture screenshot windows"),
            ("open the screenshots folder", "capture screenshot"),
            ("edit my latest screenshot", "capture screenshot region"),
            ("next song", "theme bg next"),
            ("previous track", "theme bg next"),
            ("turn the keyboard off", "toggle touchpad off"),
            ("disable the webcam", "audio input mute"),
            ("turn off the camera", "toggle touchscreen off"),
            ("empty the trash", "reminder clear"),
            ("clear the clipboard", "reminder clear"),
            ("clear my downloads", "reminder clear"),
            ("dim the keyboard", "brightness display 10%-"),
            ("connect my phone", "bluetooth power on"),
            ("turn on the vpn", "bluetooth power on"),
            ("move the dock to the left", "bar position left"),
            ("move the bar to the left", "dock position left"),
            ("change the font", "theme bg next"),
            ("change the language", "theme bg next"),
            ("mute the microphone", "audio output mute"),
            ("what's the weather like in the browser", "toggle nightlight"),
            ("turn the screen off", "toggle suspend off"),
            ("rotate the screen", "bar position left"),
            ("hide the cursor", "toggle bar"),
            ("turn off the lights on the keyboard", "toggle nightlight"),
            ("remove the shadow", "toggle bar"),
            ("battery percentage in the bar", "toggle nightlight"),
        ];
        let missed: Vec<_> = plans.iter().filter(|(text, line)| !strays(text, &[action(line)])).collect();
        assert!(missed.is_empty(), "{missed:#?}");
    }

    #[test]
    fn a_plan_about_what_was_named_is_left_alone() {
        let plans = [
            ("clear all reminders", "reminder clear"),
            ("delete my timers", "reminder clear"),
            ("mute notifications", "toggle notification silencing"),
            ("do not disturb", "toggle notification silencing"),
            ("no popups please", "toggle notification silencing"),
            ("clear the notifications", "shell notifications dismissAll"),
            ("what was that popup", "shell notifications showHistory"),
            ("close all windows", "hyprland window close all"),
            ("shut everything", "hyprland window close all"),
            ("bar at the bottom", "bar position bottom"),
            ("move the panel to the left", "bar position left"),
            ("hide the bar", "toggle bar"),
            ("dock on the right", "dock position right"),
            ("hide the taskbar", "toggle bar"),
            ("make windows see-through", "hyprland window transparency transparent"),
            ("make the window corners round", "hyprland corners rounded"),
            ("make the window borders 4 pixels wide", "=general.border_size 4"),
            ("no gaps between windows", "hyprland window gaps toggle"),
            ("let windows float in new workspaces", "hyprland workspace layout default floating"),
            ("next layout", "hyprland workspace layout toggle"),
            ("screenshot this window", "capture screenshot windows"),
            ("take a picture of the window", "capture screenshot windows"),
            ("screenshot the whole screen", "capture screenshot fullscreen"),
            ("copy a screenshot to the clipboard", "capture screenshot smart copy"),
            ("record the screen", "menu summon trigger.capture.screenrecord"),
            ("stop the recording", "menu summon trigger.capture.screenrecord.stop"),
            ("lock", "system lock"),
            ("lock the screen", "system lock"),
            ("keep the screen on", "toggle idle stay-awake"),
            ("don't let the computer sleep", "toggle idle stay-awake"),
            ("restart the computer", "system reboot"),
            ("turn off the laptop", "system shutdown"),
            ("make it warmer", "toggle nightlight on"),
            ("easier on my eyes", "toggle nightlight on"),
            ("blue light filter", "toggle nightlight on"),
            ("dim the screen", "brightness display 10%-"),
            ("make it brighter", "brightness display +10%"),
            ("keyboard light up", "brightness keyboard up"),
            ("louder", "audio output volume raise"),
            ("turn the music down", "audio output volume lower"),
            ("mute", "audio output mute-toggle"),
            ("mute the mic", "audio input mute"),
            ("use my headphones", "shell shell toggle omarchy.audio"),
            ("connect my airpods", "shell shell toggle omarchy.bluetooth"),
            ("wifi settings", "shell shell toggle omarchy.network"),
            ("the internet is broken", "restart wifi"),
            ("fix the sound", "restart audio"),
            ("next wallpaper", "theme bg next"),
            ("change the background", "theme bg next"),
            ("tokyo night", "theme set Tokyo Night"),
            ("use hack", "font set Hack"),
            ("bigger text", "display text size up"),
            ("no animations", "toggle animations off"),
            ("disable the touchpad", "toggle touchpad off"),
            ("turn off the touch screen", "toggle touchscreen off"),
            ("scroll the other way", "=input.touchpad.natural_scroll on"),
            ("faster mouse", "=input.sensitivity up"),
            ("caps lock as escape", "=keyboard.caps_lock escape"),
            ("num lock on at boot", "=input.numlock_by_default on"),
            ("swap the alt and windows keys", "=keyboard.swap_alt_super on"),
            ("seconds in the clock", "=clock.seconds on"),
            ("lock after 10 minutes", "=idle.lock 10m"),
            ("focus follows the mouse", "=input.follow_mouse on"),
            ("dim the other windows", "=decoration.dim_inactive on"),
            ("edit my shortcuts file", "menu summon setup.keybindings"),
            ("sync the clock", "menu summon update.time"),
            ("use my battery sparingly", "powerprofiles set battery power-saver"),
            ("show my clipboard", "shell shell toggle omarchy.clipboard"),
            ("make it cozy", "theme set Gruvbox"),
            ("pin firefox to the dock", "dock pin firefox"),
            ("full screen", "toggle fullscreen desktop on"),
            ("open the emoji picker", "shell shell toggle omarchy.emojis"),
        ];
        let taken: Vec<_> = plans
            .iter()
            .filter_map(|(text, line)| first_stray(text, &[action(line)]).map(|thing| (text, thing)))
            .collect();
        assert!(taken.is_empty(), "{taken:#?}");
    }

    #[test]
    fn what_deletes_something_needs_its_name() {
        for (text, line) in [
            ("clear all notifications", "reminder clear"),
            ("clear the alerts from slack and show my reminders", "reminder clear"),
            ("clear the trash", "reminder clear"),
            ("dismiss the messages", "reminder clear"),
            ("start over", "bar reset"),
            ("reset the dock", "bar reset"),
            ("remove the wallpaper", "theme remove Nord"),
        ] {
            assert!(harms(text, &action(line)), "{text}");
        }
        for (text, line) in [
            ("clear all reminders", "reminder clear"),
            ("cancel the timer", "reminder clear"),
            ("delete every alarm", "reminder clear"),
            ("show my reminders and then clear them", "reminder clear"),
            ("no more reminders", "reminder clear"),
            ("reset the bar", "bar reset"),
            ("remove nord", "theme remove Nord"),
            ("delete that theme", "theme remove Nord"),
            ("clear all notifications", "reminder show"),
        ] {
            assert!(!harms(text, &action(line)), "{text}");
        }
    }

    #[test]
    fn a_text_of_the_user_is_not_held_against_the_plan() {
        for (text, line) in [
            ("remind me in 5 minutes to clear the notifications", "reminder 5 clear the notifications"),
            ("remind me to close this window in an hour", "reminder 60 close this window"),
        ] {
            assert!(!strays(text, &[action(line)]), "{text}");
        }
        let bind = Action::Bind {
            keys: "SUPER + F".into(),
            label: "Notes".into(),
            target: BindTarget::Webapp("https://example.com".into()),
        };
        assert!(!strays("super+f opens my notifications page", &[bind]));
        let question = Action::Ask { question: "Which one?".into() };
        assert!(!strays("float this window", &[question]));
    }

    /// `ROWS=<file> cargo test rows_of_a_file -- --ignored --nocapture`, with a
    /// label, a request and the right reply on each line.
    #[test]
    #[ignore = "needs a file"]
    fn rows_of_a_file() {
        let mut seen = 0;
        for line in std::fs::read_to_string(std::env::var("ROWS").unwrap()).unwrap().lines() {
            let row: Vec<&str> = line.split('\t').collect();
            let Ok(actions) = crate::wire::parse(&row[2].replace(" ;; ", "\n")) else { continue };
            seen += 1;
            let text = crate::request::Request::read(row[1], &lists(), &|_| false).text;
            if let Some(thing) = first_stray(&text, &actions) {
                println!("STRAY {thing:?}\t{}\t{}", row[1], row[2]);
            }
            if let Some(reply) = crate::guard::check(&text, &actions).filter(|reply| vec![reply.clone()] != actions) {
                println!("GUARD {reply:?}\t{}\t{}", row[1], row[2]);
            }
            if let Some(found) = crate::notices::sort(row[1]) {
                println!("NOTICE {found:?}\t{}\t{}", row[1], row[2]);
            }
        }
        println!("{seen} rows");
    }
}

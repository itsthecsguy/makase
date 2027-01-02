//! Whether a plan does all that a request says, and nothing the other way.
//!
//! The model writes the nearest thing it knows. `about` asks whether that is
//! about the right thing at all. Here every thing the request names, every way
//! it points and every number in it has to be somewhere in the plan. What is
//! left over makes the plan a guess. Then `asked` looks at the words that are
//! not known here. Each has to be for the plan or for the sentence around it.

use crate::action::{Action, BindTarget};
use crate::cards::{self, Card, How, Way};
use crate::clock;
use crate::hints::{close_edge, open_edge};
use crate::phrase::plain;
use crate::policy;
use crate::request;

mod asked;
mod back;
mod cannot;
mod elsewhere;
mod plainly;
mod rings;
mod stays;

pub use back::takes_back;
pub use cannot::{
    asks_for_a_reminder, cannot, has_an_exception, is_exception, is_key_of_a_program, is_once_later, is_read_past, is_timed, names_a_time, not_on_linux, only_forbids, outweighs,
    stays_as_set, surely_cannot, wants_nothing, without_what_is_soon, INSIDE, NO_SEARCH, PLAYS,
};
pub use elsewhere::{elsewhere, may_be_elsewhere, partly_elsewhere};
pub use plainly::{only_the_other_screen, other_screen, plainly};
pub use rings::{comes_after, has_a_stray, no_new_reminder, no_package, no_such_thing};
pub use stays::{stays, Stays, AS_IT_IS};

/// The things a request can be about, each with the words for it. The cards
/// use these names. A word may stand for more than one thing, and then it is
/// enough that a plan touches one of them. An `s` at the end is known too.
pub const THINGS: &[(&str, &[&str])] = &[
    (
        "window",
        &[
            "window",
            "this app",
            "this program",
            "current app",
            "full screen",
            "fullscreen",
            "maximize",
            "maximise",
            "minimize",
            "minimise",
            "tile",
            "tiling",
            "tiled",
            "border",
            "outline",
            "shadow",
            "blur",
            "transparency",
            "transparent",
            "opacity",
            "seethrough",
            "see through",
            "translucent",
            // Most windows are an app, and both words are used for one.
            "app",
            "application",
            "program",
        ],
    ),
    ("workspace", &["workspace", "virtual desktop", "desktop"]),
    (
        "monitor",
        &[
            "monitor",
            "other screen",
            "second screen",
            "both screens",
            "external screen",
            "external display",
            "laptop screen",
            "laptop display",
            "projector",
            "hdmi",
        ],
    ),
    ("screen", &["screen", "display", "monitor", "zoom"]),
    ("bar", &["bar", "topbar", "waybar", "menubar", "statusbar", "taskbar", "panel"]),
    ("dock", &["dock"]),
    ("gaps", &["gap", "space between windows", "spacing", "space around"]),
    ("corners", &["corner", "rounding", "rounded", "rounder"]),
    ("animation", &["animation", "animated", "transition"]),
    (
        "theme",
        &[
            "theme",
            "colorscheme",
            "color scheme",
            "colour scheme",
            "dark mode",
            "light mode",
            "night mode",
            "day mode",
            "light",
        ],
    ),
    ("wallpaper", &["wallpaper", "background", "backdrop", "background picture", "background image"]),
    ("font", &["font", "typeface"]),
    ("icons", &["icon", "icons", "icon set", "icon pack", "icon theme"]),
    ("text", &["text", "text size", "font size", "font", "letters", "writing"]),
    ("cursor", &["cursor", "pointer", "mouse"]),
    (
        "nightlight",
        &[
            "nightlight",
            "night light",
            "night mode",
            "night shift",
            "blue light",
            "redshift",
            "warmer",
            "less blue",
            "too blue",
            "bluish",
            "sunset filter",
            "light",
        ],
    ),
    ("brightness", &["brightness", "brighter", "dim", "dimmer", "backlight", "screen light", "light"]),
    (
        "keylight",
        &["light", "keylight", "keyboard light", "keyboard backlight", "key light", "keyboard brightness"],
    ),
    (
        "sound",
        &[
            "sound",
            "audio",
            "volume",
            "speaker",
            "headphone",
            "headset",
            "earbud",
            "louder",
            "quieter",
            "mute",
            "unmute",
            "silence",
            "loud",
        ],
    ),
    ("microphone", &["mic", "microphone", "mute me", "unmute me"]),
    ("output", &["output", "speaker", "headphone", "headset", "earbud", "hdmi"]),
    ("music", &["music", "song", "track", "playback", "podcast", "album", "playlist", "video", "movie", "skip"]),
    ("wifi", &["wifi", "wi fi", "wireless", "internet", "network", "online", "connection"]),
    ("bluetooth", &["bluetooth", "bt", "airpod", "headset"]),
    ("vpn", &["vpn", "tailscale", "wireguard"]),
    ("touchpad", &["touchpad", "trackpad", "tap to click"]),
    ("touchscreen", &["touchscreen", "touch screen"]),
    ("power", &["power", "performance", "power profile", "power mode"]),
    ("battery", &["battery", "charge", "charging"]),
    ("lock", &["lock", "unlock"]),
    ("sleep", &["sleep", "suspend", "hibernate", "awake", "idle", "stay on", "sleeping", "sleeps"]),
    (
        "computer",
        &[
            "computer",
            "laptop",
            "pc",
            "machine",
            "system",
            "reboot",
            "log out",
            "logout",
            "log me out",
            "shut down",
            "shutdown",
        ],
    ),
    ("screenshot", &["screenshot", "screen shot", "screengrab", "screen grab", "screen capture"]),
    ("recording", &["recording", "screen recording", "screenrecord", "screencast", "record a video"]),
    ("notification", &["notification", "notif", "popup", "pop up", "toast", "alert", "banner"]),
    ("quiet", &["do not disturb", "dont disturb", "dnd", "quiet mode", "quiet hours"]),
    ("reminder", &["reminder", "remind me", "remind", "timer", "alarm", "countdown"]),
    ("clipboard", &["clipboard", "copied", "copy history"]),
    ("emoji", &["emoji", "smiley"]),
    (
        "app",
        &[
            "app",
            "application",
            "program",
            "browser",
            "internet browser",
            "terminal",
            "editor",
            "activity monitor",
            "system monitor",
            "resource monitor",
        ],
    ),
    ("site", &["site", "website", "web page", "webpage", "web app"]),
    ("folder", &["folder", "directory", "download", "document"]),
    ("file", &["file"]),
    ("search", &["search", "google"]),
    ("settings", &["setting", "preferences", "config", "configuration"]),
    (
        "keys",
        &[
            "key",
            "keyboard",
            "shortcut",
            "hotkey",
            "keybinding",
            "keybind",
            "typing",
            "keyboard layout",
            "keyboard language",
            "typing language",
            "input language",
        ],
    ),
    // The layout of the keys is no language of the menus.
    ("language", &["language"]),
    ("dictation", &["dictation", "dictate", "voice typing", "voice", "speech to text"]),
    ("trash", &["trash", "recycle bin", "trash can"]),
    ("weather", &["weather", "forecast"]),
    ("disk", &["disk", "disk space", "storage"]),
    ("memory", &["memory", "ram"]),
    ("graphics", &["gpu", "graphics card"]),
    ("address", &["ip address", "my ip"]),
    ("password", &["password", "passphrase"]),
    ("time", &["clock", "time zone", "timezone"]),
    ("song", &["song", "track"]),
    ("calendar", &["calendar"]),
    ("color", &["color", "colour"]),
    ("screensaver", &["screensaver", "screen saver"]),
];

/// Things that are often only where the request is about: "turn the volume up
/// on this computer". They count when a plan touches nothing that is named.
const PLACES: &[&str] = &["window", "screen", "monitor", "computer", "app", "settings", "workspace", "text", "color"];

/// Words that can also be for a panel of the shell, such as "sound panel" and
/// "calendar popup". They count as the places do.
const PANES: &[&str] = &["panel", "popup"];

/// Words that look like a thing, a way or a time and are none.
const NOTHING: &[&str] = &[
    "right now",
    "right away",
    "right click",
    "left click",
    "at a time",
    "at once",
    "once more",
    "next to",
    "set up",
    "open up",
    "wake up",
    "clean up",
    "go on",
    "come on",
    "later on",
    "start up",
    "log on",
    "power down",
    "and so on",
    "not in use",
    "stay on top",
];

/// The ways a request can point, each with its opposite and the words for it.
const WAYS: &[(&str, &str, &[&str])] = &[
    (
        "on",
        "off",
        &[
            "on",
            "enable",
            "activate",
            "unmute",
            "show",
            "bring",
            "enter",
            "unhide",
            "reveal",
            "allow",
            "resume",
            "start",
            "play",
            "connect",
            "pin",
            "transparent",
            "seethrough",
            "see through",
            "translucent",
        ],
    ),
    (
        "off",
        "on",
        &[
            "off",
            "disable",
            "deactivate",
            "mute",
            "silence",
            "hide",
            "remove",
            "stop",
            "kill",
            "exit",
            "leave full",
            "leave fullscreen",
            "no",
            "get rid of",
            "pause",
            "end",
            "hiding",
            "muting",
            "disabling",
            "silencing",
            "pausing",
            "removing",
            "disconnect",
            "unpin",
            "solid",
            "opaque",
        ],
    ),
    (
        "up",
        "down",
        &[
            "up",
            "increase",
            "raise",
            "louder",
            "bigger",
            "larger",
            "brighter",
            "higher",
            "faster",
            "wider",
            "thicker",
            "longer",
            "taller",
            "boost",
            "grow",
            "enlarge",
            "too quiet",
            "too small",
            "too dark",
            "too dim",
            "too slow",
        ],
    ),
    (
        "down",
        "up",
        &[
            "down",
            "decrease",
            "reduce",
            "lower",
            "quieter",
            "smaller",
            "dimmer",
            "dim",
            "dimming",
            "darker",
            "slower",
            "thinner",
            "narrower",
            "shorter",
            "shrink",
            "less",
            "fewer",
            "too loud",
            "too big",
            "too large",
            "too bright",
            "too fast",
            "too quickly",
        ],
    ),
    ("left", "right", &["left"]),
    ("right", "left", &["right"]),
    ("top", "bottom", &["top"]),
    ("bottom", "top", &["bottom"]),
    ("next", "back", &["next"]),
    ("back", "next", &["previous", "go back", "rewind"]),
    ("open", "close", &["open", "launch", "start", "run"]),
    ("close", "open", &["close", "closing", "quit", "exit", "stop", "kill", "end"]),
];

/// Words that turn around what comes after them.
const NOT: &[&str] = &["dont", "do not", "not", "never", "without", "shouldnt", "no longer"];
/// These say what goes wrong. In "bluetooth won't turn off" the wish is off.
const FAILS: &[&str] = &["wont", "cannot"];

/// What people say about a thing that fails or looks wrong. It names no other.
const STATES: &[&str] = &[
    "isnt",
    "arent",
    "doesnt",
    "didnt",
    "wasnt",
    "cant",
    "couldnt",
    "wouldnt",
    "im",
    "ive",
    "id",
    "youre",
    "theyre",
    "its",
    "thats",
    "theres",
    "lets",
    "whats",
    "stuck",
    "glitchy",
    "crackling",
    "stuttering",
    "frozen",
    "laggy",
    "choppy",
    "huge",
    "tiny",
    "wide",
    "tall",
    "harsh",
    "annoying",
    "crazy",
    "weird",
    "funny",
    "awful",
    "ugly",
    "buggy",
    "wonky",
];

/// "Stop hiding the bar" asks for the bar, and "stop recording" for no recording.
const STOPPED: &[&str] = &[
    "turning",
    "switching",
    "hiding",
    "muting",
    "disabling",
    "silencing",
    "pausing",
    "removing",
    "dimming",
    "closing",
];

/// Orders that end something and go no way: "don't clear my reminders".
const ENDS: &[&str] = &["clear", "dismiss", "delete", "empty", "restart", "reset", "reload", "reboot"];

/// What each command touches, by its first words. The longest that fits counts.
const COMMANDS: &[(&str, &[&str])] = &[
    ("theme", &["theme", "color"]),
    ("theme bg", &["wallpaper", "theme"]),
    ("font", &["font", "text"]),
    ("display text size", &["text", "font", "screen"]),
    ("bar", &["bar"]),
    ("bar background", &["bar", "wallpaper"]),
    ("toggle bar", &["bar"]),
    ("dock", &["dock", "app"]),
    ("hyprland corners", &["corners", "window", "theme"]),
    ("hyprland window transparency", &["window"]),
    ("hyprland window gaps", &["gaps", "window"]),
    ("hyprland workspace layout", &["workspace", "window", "screen"]),
    ("hyprland window", &["window"]),
    ("hyprland window close all", &["window", "app"]),
    ("hyprland monitor", &["monitor", "screen", "text"]),
    ("hyprland monitor internal", &["monitor", "screen", "computer"]),
    ("toggle animations", &["animation", "window"]),
    ("toggle fullscreen desktop", &["window", "screen", "workspace", "bar"]),
    ("toggle nightlight", &["nightlight", "screen", "color"]),
    ("brightness display", &["brightness", "screen"]),
    ("brightness keyboard", &["keylight", "keys", "brightness"]),
    ("audio output", &["sound", "music"]),
    ("audio output switch", &["sound", "output", "music", "bluetooth"]),
    ("audio input", &["microphone", "sound"]),
    ("bluetooth", &["bluetooth"]),
    ("toggle touchpad", &["touchpad"]),
    ("toggle touchscreen", &["touchscreen", "screen"]),
    ("network band", &["wifi"]),
    ("dns", &["wifi", "address"]),
    ("powerprofiles", &["power", "battery", "computer"]),
    ("capture screenshot", &["screenshot", "screen", "window", "clipboard", "file"]),
    ("toggle idle", &["sleep", "screen", "lock", "screensaver", "computer"]),
    ("toggle notification silencing", &["notification", "quiet", "sound"]),
    ("shell notifications", &["notification"]),
    ("toggle screensaver", &["screensaver", "screen"]),
    ("toggle suspend", &["sleep", "settings", "power"]),
    ("reminder", &["reminder"]),
    ("default", &["app", "site", "settings", "text"]),
    ("system lock", &["lock", "screen", "computer"]),
    ("system", &["computer", "power"]),
    ("launch screensaver", &["screensaver", "screen"]),
    ("launch about", &["computer"]),
    ("restart wifi", &["wifi"]),
    ("restart bluetooth", &["bluetooth"]),
    ("restart audio", &["sound"]),
    // The shell draws all of these.
    ("restart shell", &["bar", "dock", "notification", "wallpaper", "time", "clipboard", "emoji", "workspace"]),
    ("shell shell toggle omarchy.clipboard", &["clipboard"]),
    ("shell shell toggle omarchy.emojis", &["emoji"]),
    ("shell shell toggle omarchy.audio", &["sound", "microphone", "output"]),
    ("shell shell toggle omarchy.bluetooth", &["bluetooth", "sound"]),
    ("shell shell toggle omarchy.monitor", &["screen", "monitor", "brightness"]),
    ("shell shell toggle omarchy.clock", &["time", "calendar"]),
    ("shell shell toggle omarchy.network", &["wifi", "vpn"]),
    ("shell shell toggle omarchy.power", &["power", "battery"]),
    ("menu summon update", &["computer"]),
    ("menu summon update.time", &["time"]),
    ("menu summon trigger.capture", &["screen", "window", "file"]),
    ("menu summon setup.security", &["computer"]),
];

/// The same for settings.
const SETTINGS: &[(&str, &[&str])] = &[
    ("input.", &["cursor"]),
    ("input.follow_mouse", &["cursor", "window"]),
    ("input.touchpad.", &["touchpad", "cursor", "keys"]),
    ("input.repeat", &["keys"]),
    ("input.numlock", &["keys", "lock"]),
    ("input.kb_layout", &["keys"]),
    ("gesture.", &["touchpad", "workspace"]),
    ("keyboard.", &["keys", "window", "lock"]),
    ("general.gaps", &["gaps", "window", "screen"]),
    ("general.border", &["window"]),
    ("general.col.", &["window", "color"]),
    ("general.resize", &["window", "cursor"]),
    ("general.snap", &["window"]),
    ("general.allow_tearing", &["screen"]),
    ("decoration.rounding", &["corners", "window"]),
    ("decoration.", &["window", "wallpaper"]),
    ("decoration.dim", &["window", "brightness"]),
    ("scrolling.", &["window", "workspace", "screen"]),
    ("dwindle.", &["window", "screen"]),
    ("binds.workspace", &["workspace", "keys"]),
    ("misc.focus", &["window", "app"]),
    ("misc.middle", &["cursor", "clipboard"]),
    ("misc.vrr", &["screen", "monitor", "window"]),
    ("xwayland.", &["window", "screen", "app"]),
    ("cursor.", &["cursor", "screen", "window"]),
    ("cursor.hide_on_key_press", &["cursor", "keys"]),
    ("idle.", &["lock", "screensaver", "screen", "sleep", "computer"]),
    ("clock.", &["time", "bar"]),
    ("audio.", &["sound", "music"]),
    ("theme.color", &["theme", "color", "text", "wallpaper"]),
];

/// Commands, settings and cards whose last word does not say which way they go. "Stop
/// the screen from sleeping" turns `stay-awake` on, and a shorter delay is faster.
const NO_WAY: &[&str] = &[
    "toggle idle",
    "toggle notification silencing",
    "dock autohide",
    "dock visibility",
    "toggle suspend",
    "input.repeat_delay",
    "input.touchpad.disable_while_typing",
    "input.accel_profile",
    "decoration.active_opacity",
    "decoration.inactive_opacity",
    "decoration.dim",
    "scrolling.",
    "cursor.",
    "idle.",
    "xwayland.",
    "keyboard.",
    // "Turn off sharp corners" and "turn off dock auto-hide" name the way it is now.
    "hyprland corners",
    "charge.",
];

/// Last words of commands that leave something off or as it was.
const LESS: &[&str] = &[
    "off",
    "disable",
    "stay-awake",
    "opaque",
    "none",
    "sharp",
    "always",
    "hidden",
    "default",
    "clear",
    "dismissAll",
    "dismissOne",
];

/// Commands, settings and cards that are about a time or a condition themselves.
const TIMED: &[&str] = &[
    // It hides "until I need it".
    "dock autohide",
    "dock visibility hidden",
    "dock.hide",
    "quiet.for",
    "power.later",
    "wake.at",
    "toggle idle",
    "powerprofiles",
    "idle.",
    "cursor.",
    "input.touchpad.disable_while_typing",
    "input.numlock",
    "misc.focus",
    "binds.",
    "misc.vrr",
];

/// What a request says and a plan does not do.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Left {
    /// Names from `THINGS`.
    pub things: Vec<String>,
    /// Words for the other way, such as "off" when the plan turns something on.
    pub ways: Vec<String>,
    pub numbers: Vec<String>,
    /// It says what not to do.
    pub not: bool,
    /// It names a time or a condition.
    pub when: bool,
    /// A whole order of its own that went into the text of a reminder.
    pub order: Option<String>,
    /// Words that the model was never taught, so the plan is for something else
    /// or leaves them out. "Only" is one, as no plan can tell what it excludes.
    pub odd: Vec<String>,
}

impl Left {
    pub fn is_empty(&self) -> bool {
        *self == Left::default()
    }
}

/// "Keep the laptop awake while this movie downloads" without the "while". It stays
/// awake then, too. An order behind it is still looked at.
fn without_while<'a>(request: &'a str, actions: &[Action]) -> &'a str {
    let is_awake = |action: &Action| matches!(action, Action::Cmd { argv } if argv.join(" ") == "toggle idle stay-awake");
    let Some((front, why)) = request.split_once(" while ").filter(|_| actions.iter().all(is_awake)) else {
        return request;
    };
    let goes_on = why.contains([',', '.', ';']) || why.split(' ').any(|word| ["and", "then", "but", "until", "unless", "not"].contains(&word));
    // "Turn the screen off while the music plays" asks for the opposite.
    let has = |list: &[&str]| front.split(' ').any(|word| list.contains(&word.to_lowercase().as_str()));
    let keeps = has(&["dont", "don't", "not"]) || has(&["awake", "keep", "stay"]) && !has(&["off", "asleep", "dark", "locked"]);
    // "Never lock the screen while a video runs" is a rule for every time, and the
    // plan is for now.
    let is_rule = has(&["never", "always", "ever"]);
    if goes_on || is_rule || !keeps {
        request
    } else {
        front
    }
}

/// What the request says and these actions do not do.
pub fn left_over(request: &str, actions: &[Action]) -> Left {
    let request = without_while(request, actions);
    let does: Vec<Does> = actions.iter().filter_map(Does::of).collect();
    if does.is_empty() {
        return Left::default();
    }
    let said = Said::new(request);
    let numbers = said.numbers_but(&does);
    let things = said.things_but(&does);
    let things = if does.iter().any(|does| does.anything) { Vec::new() } else { things };
    let mut ways = said.ways_but(&does);
    // In "volume up, brightness down" each has a way of its own.
    let parts = request::parts(request);
    if parts.len() > 1 && parts.len() == does.len() {
        let each = parts.iter().zip(&does).flat_map(|(part, does)| Said::new(part).ways_but(std::slice::from_ref(does)));
        ways.extend(each);
        ways.dedup();
    }
    Left {
        things: things.into_iter().map(String::from).collect(),
        ways: ways.into_iter().map(String::from).collect(),
        not: said.forbids(&does),
        when: !does.iter().any(|does| does.timed) && said.waits(&numbers),
        order: asked::order_in_a_text(request, &does),
        odd: Some(said.odd_but(&does))
            .filter(|odd| !odd.is_empty())
            .or_else(|| another_it(request, &does).map(|part| vec![part]))
            .or_else(|| rings::unexplained(request, actions, &does, clock::now().map(|now| now.0)).map(|word| vec![word]))
            .unwrap_or_else(|| asked::unasked(&said, &does)),
        numbers,
    }
}

/// Whether words of the request name what these actions do and which way, though
/// some other word is left over. The plan may be the right one all the same.
pub fn is_asked_for(request: &str, actions: &[Action], left: &Left) -> bool {
    // These change what the rest of a sentence means.
    const CHANGES_IT: &[&str] = &["only", "this", "other", "*"];
    const VERBS: &[&str] = &["turn", "switch", "make", "toggle", "show", "hide", "open", "close", "mute", "pause"];
    let does: Vec<Does> = actions.iter().filter_map(Does::of).collect();
    let said = Said::new(request);
    // In a list each part has a step of its own, and names it.
    let parts = request::parts(request);
    if parts.len() > 1 && parts.len() == does.len() {
        let names = |(part, does): (&String, &Does)| {
            let said = Said::new(part);
            !does.anything && !said.things().is_empty() && said.fits(does)
        };
        return parts.iter().zip(&does).all(names);
    }
    // "Pair a new mouse" is about Bluetooth, and not about the pointer.
    let pairs = ["pair", "connect"].contains(&said.words.first().map_or("", String::as_str)) && does.iter().all(|does| does.things.contains(&"bluetooth"));
    // "Something new on the wallpaper" leaves the choice to Makase.
    let is_lost =
        |word: &String| CHANGES_IT.contains(&word.as_str()) || said.words.first() == Some(word) && word != "something" && request::is_heard(word) && !request::is_slip(word, VERBS);
    (left.things.is_empty() || pairs) && left.ways.is_empty() && left.numbers.is_empty() && left.order.is_none() && !left.odd.iter().any(is_lost) && !asked::is_bare(&said, &does)
}

/// The same for a list that the cards read.
pub fn takes_it_for_another(request: &str, actions: &[Action]) -> bool {
    let does: Vec<Does> = actions.iter().filter_map(Does::of).collect();
    another_it(request, &does).is_some()
}

/// The part of a list that says "it" for the thing named before, when no action
/// does that part for this thing, or an action is for no part at all. "Put the
/// bar on the left and make it transparent" is not about the windows.
fn another_it(request: &str, does: &[Does]) -> Option<String> {
    // Only a window does these, and only what is heard can be mute.
    const WINDOW: &[&str] = &[
        "full",
        "fullscreen",
        "full-screen",
        "maximize",
        "maximise",
        "minimize",
        "minimise",
        "float",
        "floating",
        "tile",
        "center",
        "centre",
    ];
    const HEARD: &[&str] = &["sound", "music", "microphone", "notification"];
    // The words of a step that names no setting: "slow them down a bit".
    const STEP: &[&str] = &[
        "slow", "speed", "turn", "bring", "take", "make", "raise", "lower", "reduce", "increase", "decrease", "up", "down", "faster", "slower", "bigger", "smaller", "higher", "a",
        "bit", "little", "much", "way", "please",
    ];
    let mut thing: Option<Named> = None;
    let mut points = false;
    // Each part, with the thing in the place of "it". A song has two names here.
    let mut all: Vec<Vec<Said>> = Vec::new();
    for part in asked::parts_of(request) {
        let words: Vec<String> = part.split(' ').map(str::to_lowercase).collect();
        let is_it = |word: &String| ["it", "them"].contains(&word.as_str());
        let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
        let said = Said::new(&part);
        // The computer is what is locked, whatever was named before.
        if thing.is_some() && words[0] == "lock" {
            continue;
        }
        let Some(named) = thing.as_ref().filter(|_| words.iter().filter(|word| is_it(word)).count() == 1) else {
            thing = said.only_named().or(thing.filter(|_| said.things().is_empty()));
            all.push(vec![said]);
            continue;
        };
        let is = |things: &[&str]| named.things.iter().any(|thing| things.contains(thing));
        let names = [Some(named.words.as_str()), is(&["music"]).then_some("sound")];
        let with = |name: &str| Said::new(&words.iter().map(|word| if is_it(word) { name } else { word }).collect::<Vec<_>>().join(" "));
        let ways: Vec<Said> = names.into_iter().flatten().map(with).collect();
        // In "keys repeat too fast, slow them down" the first part says which setting.
        let is_step = words.iter().all(|word| is_it(word) || STEP.contains(&word.as_str()));
        let goes_on = |said: &Said, does: &Does| is_step && said.fits(does) && all.iter().flatten().any(|before| before.is_all_for(does));
        let fits = |said: &Said, does: &Does| said.is_all_for(does) || goes_on(said, does);
        let is_done = ways.iter().any(|said| does.iter().any(|does| fits(said, does)) && !said.wants_a_step(&all, does));
        // Of a screen and a sound only the sound is mute: "dim the screen, mute it".
        let is_sound = |does: &Does| does.line.starts_with("audio output muted") || does.line.starts_with("audio output volume mute");
        if ["mute", "silence", "unmute"].contains(&words[0].as_str()) && is(&["screen", "brightness"]) && does.iter().any(is_sound) {
            all.push(vec![Said::new("mute the sound")]);
            continue;
        }
        if !is_done || has(WINDOW) && !is(&["window", "app"]) || has(&["mute", "silence"]) && !is(HEARD) {
            return Some(part);
        }
        points = true;
        all.push(ways);
    }
    let is_for_none = |does: &Does| !all.iter().flatten().any(|said| said.is_all_for(does));
    (points && does.len() > 1 && does.iter().any(is_for_none)).then(|| "it".into())
}

/// True if these words name a thing, and none of it is what the card is about.
pub fn names_another(words: &str, card: &Card) -> bool {
    !Said::new(words).things_but(&[Does::card(card)]).is_empty()
}

/// True if these words name no thing at all.
pub fn names_nothing(words: &str) -> bool {
    Said::new(words).things().is_empty()
}

/// The words for the one thing that is named here. `None` for more than one.
pub fn only_thing(words: &str) -> Option<String> {
    let mut named = Said::new(words).things();
    let thing = named.pop()?;
    named.is_empty().then_some(thing.words)
}

/// The words for what this card is about, if they are here once. In "make the bar
/// see-through" it is the bar.
pub fn thing_of(words: &str, card: &Card) -> Option<String> {
    let about = |named: &Named| card.things.first().is_some_and(|thing| named.things.contains(thing));
    let mut named: Vec<Named> = Said::new(words).things().into_iter().filter(about).collect();
    let thing = named.pop()?;
    named.is_empty().then_some(thing.words)
}

/// How a window looks, or the bar.
const CLEAR: &[&str] = &["transparent", "transparency", "opacity", "seethrough", "see through", "translucent"];

/// What one action does, as far as a request can name it.
#[derive(Debug, Default)]
struct Does {
    /// The command, or `set` and the key and value.
    line: String,
    /// It carries a name or a text of the request, so any thing may be in it.
    anything: bool,
    things: Vec<&'static str>,
    /// Its own words. "Use cursor as the editor" names an editor.
    words: Vec<String>,
    /// How many of them are the command itself. The rest are its values.
    route: usize,
    ways: Vec<&'static str>,
    /// It turns something off or leaves it be, as "don't" and "never" ask.
    less: bool,
    /// It clears or restarts something.
    ends: bool,
    /// Its words do not tell which way it goes, see `NO_WAY`.
    no_way: bool,
    /// It is a reminder, and "don't forget" is what it says.
    reminds: bool,
    /// It makes something happen with a key.
    binds: bool,
    /// It changes how every window looks or is placed.
    all_windows: bool,
    /// It sets how long the computer may be left alone.
    idles: bool,
    numbers: Vec<f64>,
    timed: bool,
}

impl Does {
    /// `None` for an answer, which does nothing.
    fn of(action: &Action) -> Option<Does> {
        Some(match action {
            Action::Ask { .. } | Action::Handoff { .. } => return None,
            Action::Cmd { argv } => Does::command(argv),
            Action::Set { key, to } => Does::setting(key, to),
            Action::Do { card, with, .. } => Does {
                numbers: with.iter().flat_map(|value| numbers_in(value)).collect(),
                ..cards::find(card).map_or(Does::everything(), Does::card)
            },
            // The user wrote what it is called, and when it happens is the key.
            Action::Bind { label, target, .. } => {
                let own = match target {
                    BindTarget::Run(argv) => Does::command(argv),
                    _ => Does::default(),
                };
                let words = asked::words_of(label, target);
                let named = Said::new(&words.join(" ")).things();
                Does {
                    binds: true,
                    less: own.less,
                    things: [own.things, named.into_iter().flat_map(|named| named.things).collect()].concat(),
                    line: own.line,
                    words,
                    ..Does::everything()
                }
            }
            Action::Unbind { .. } => Does { less: true, ..Does::everything() },
            Action::Start { .. } | Action::Own { .. } => Does::everything(),
        })
    }

    fn everything() -> Does {
        Does {
            anything: true,
            timed: true,
            ..Does::default()
        }
    }

    fn command(argv: &[String]) -> Does {
        let line = argv.join(" ");
        let last = argv.last().map_or("", String::as_str);
        // What these name can be any thing at all.
        let named = [
            "theme install",
            "theme remove",
            "theme bg set",
            "dock pin",
            "dock unpin",
            "menu summon install",
            "menu summon remove",
        ];
        // The rest of a reminder is the user's text.
        let reminds = line.starts_with("reminder ") && last != "show" && last != "clear";
        let way = if line.starts_with("audio output muted") || line.starts_with("audio input muted") {
            // Turning the sound off is turning the mute on.
            if last == "on" {
                "off"
            } else {
                "on"
            }
        } else {
            way_of(last)
        };
        let mut things = longest(COMMANDS, &line).to_vec();
        if let [menu, summon, route] = argv {
            if menu == "menu" && summon == "summon" {
                things.extend(Said::new(policy::menu_label(route).unwrap_or(route)).things().into_iter().flat_map(|named| named.things));
                // The settings open in an editor or a window of their own.
                things.extend(["settings", "app"]);
            }
        }
        Does {
            anything: reminds || named.iter().any(|start| line.starts_with(start)),
            things,
            words: argv.iter().flat_map(|word| word.split(' ')).map(plain).collect(),
            route: policy::find(argv).map_or(0, |rule| rule.prefix.len()),
            ways: match way {
                // Without its background the bar is see-through.
                _ if line == "bar background none" => vec!["off", "on"],
                _ if has_no_way(&line) || way.is_empty() => Vec::new(),
                way => vec![way],
            },
            less: LESS.contains(&last) || way == "off" || way == "down" || line == "toggle notification silencing on" || line.starts_with("restart"),
            numbers: argv.iter().flat_map(|word| numbers_in(word)).collect(),
            ends: ["clear", "dismissAll", "dismissOne"].contains(&last) || line.starts_with("restart") || line == "system reboot",
            no_way: has_no_way(&line),
            reminds,
            binds: false,
            all_windows: [
                "hyprland workspace layout default",
                "hyprland window gaps",
                "hyprland window transparency",
                "hyprland corners",
            ]
            .iter()
            .any(|start| line.starts_with(start)),
            idles: false,
            timed: reminds || TIMED.iter().any(|start| line.starts_with(start)),
            line,
        }
    }

    fn setting(key: &str, to: &str) -> Does {
        let way = way_of(to.split(' ').next().unwrap_or(""));
        Does {
            anything: false,
            things: longest(SETTINGS, key).to_vec(),
            words: vec![plain(to)],
            route: 0,
            ways: if has_no_way(key) || way.is_empty() { Vec::new() } else { vec![way] },
            less: ["off", "0", "0s", "auto", "flat", "reset", "default", "down"].contains(&to.split(' ').next().unwrap_or(""))
                || to.starts_with('-')
                || key.contains("disable")
                || key.contains("hide"),
            ends: false,
            no_way: has_no_way(key),
            reminds: false,
            binds: false,
            all_windows: ["general.", "decoration.", "dwindle.", "scrolling."].iter().any(|start| key.starts_with(start)),
            idles: key.starts_with("idle."),
            numbers: numbers_in(to),
            timed: TIMED.iter().any(|start| key.starts_with(start)),
            line: format!("{key} {to}"),
        }
    }

    fn card(card: &Card) -> Does {
        let way = match card.way {
            Way::On => "on",
            Way::Off => "off",
            Way::Up => "up",
            Way::Down => "down",
            Way::Left => "left",
            Way::Right => "right",
            Way::Open => "open",
            Way::Close => "close",
            Way::Next => "next",
            Way::Back => "back",
            Way::Set | Way::Show => "",
        };
        let words = |line: &str| line.split(' ').map(String::from).collect::<Vec<_>>();
        // A command says more about itself than its card does. Where it says no
        // way, the one of the card counts.
        let own = match card.how {
            How::Cmd(line) => Does::command(&words(line)),
            How::Switch(switch, on) => Does::command(&switch.spelled(on)),
            How::Set(key, to) => Does::setting(key, to),
            // A question goes no way.
            How::Tell(_) => Does::default(),
            How::Look(_) | How::Do(_) => Does {
                less: ["off", "down", "close"].contains(&way),
                ..Does::default()
            },
        };
        let no_way = own.no_way || has_no_way(card.id);
        let ways = if own.ways.is_empty() && !no_way && !way.is_empty() && !matches!(card.how, How::Tell(_)) {
            vec![way]
        } else {
            own.ways
        };
        Does {
            things: [card.things, &own.things].concat(),
            ways,
            no_way,
            timed: own.timed || TIMED.iter().any(|start| card.id.starts_with(start)),
            ..own
        }
    }
}

fn has_no_way(line: &str) -> bool {
    NO_WAY.iter().any(|start| line.starts_with(start))
}

fn way_of(word: &str) -> &'static str {
    match word {
        "on" | "enable" | "shown" | "transparent" => "on",
        "off" | "disable" | "none" | "hidden" | "opaque" => "off",
        "up" | "raise" | "+10%" => "up",
        "down" | "lower" | "10%-" => "down",
        "left" => "left",
        "right" => "right",
        "top" => "top",
        "bottom" => "bottom",
        "next" => "next",
        "trigger.capture.screenrecord" => "open",
        "trigger.capture.screenrecord.stop" => "close",
        "appearance.top-bar.indicators.battery-percentage-on" => "on",
        "appearance.top-bar.indicators.battery-percentage-off" => "off",
        _ => "",
    }
}

/// The entry with the longest start of `line`.
fn longest(table: &'static [(&str, &[&str])], line: &str) -> &'static [&'static str] {
    let whole = |start: &str| start.ends_with(['.', ' ']) || !line[start.len()..].starts_with(char::is_alphanumeric);
    let fits = table.iter().filter(|(start, _)| line.starts_with(start) && (whole(start) || line.contains('.')));
    fits.max_by_key(|(start, _)| start.len()).map_or(&[], |(_, things)| things)
}

/// Every number in a value, such as 50 in `up 50%`.
fn numbers_in(text: &str) -> Vec<f64> {
    text.split(|c: char| !c.is_ascii_digit() && c != '.')
        .filter_map(|part| part.trim_matches('.').parse().ok())
        .collect()
}

/// A thing in a request, by the words that name it.
struct Named {
    words: String,
    /// All it may stand for.
    things: Vec<&'static str>,
}

/// True where a new order starts without a word between: "I don't need the
/// bar, hide it" is often typed without the comma.
fn is_new_order(before: &str, word: &str, next: &str) -> bool {
    const ORDERS: &[&str] = &[
        "turn", "switch", "make", "hide", "show", "mute", "unmute", "disable", "enable", "stop", "pause", "kill", "remove", "lower", "reduce", "raise", "increase", "close",
        "shrink", "dim", "clear",
    ];
    const LEADS: &[&str] = &["to", "ever", "let", "you", "please", "just", "longer"];
    ["it", "them"].contains(&next) && ORDERS.contains(&word) && !LEADS.contains(&before) && !NOT.contains(&plain(before).as_str())
}

/// Whether a word is a key, or says that a request is about one.
fn is_a_key_word(word: &str) -> bool {
    const KEYS: &[&str] = &[
        "key",
        "shortcut",
        "keybind",
        "keybinding",
        "hotkey",
        "bind",
        "binding",
        "rebind",
        "assign",
        "map",
        "remap",
        "press",
        "pressing",
        "hit",
        "hitting",
        "tap",
        "combo",
        "button",
        "super",
        "ctrl",
        "control",
        "alt",
        "shift",
        "win",
        "cmd",
        "meta",
        "mod",
        "print",
        "escape",
        "esc",
        "tab",
        "space",
        "enter",
        "return",
        "backspace",
        "delete",
        "home",
        "end",
        "insert",
        "pageup",
        "pagedown",
    ];
    let is_f = word.strip_prefix('f').is_some_and(|number| number.parse::<u8>().is_ok());
    is_f || KEYS.contains(&word) || word.strip_suffix('s').is_some_and(|one| KEYS.contains(&one)) || request::is_slip(word, KEYS)
}

/// Whether "one" between these words is a number. "The next one" counts nothing.
fn is_a_number(before: &str, next: &str) -> bool {
    const UNITS: &[&str] = &["percent", "pixel", "px", "point", "minute", "second", "hour"];
    UNITS.contains(&next) || ["to", "at", "by", "number", "workspace", "desktop"].contains(&before) && ["", "please", "and", "then", "now"].contains(&next)
}

/// The words of a request.
struct Said {
    words: Vec<String>,
    /// Which part of the request each word is in. A "don't" ends with its part.
    part: Vec<usize>,
}

impl Said {
    /// True if all of it is about what this action does.
    fn is_all_for(&self, does: &Does) -> bool {
        self.fits(does) && (does.anything || asked::unasked(self, std::slice::from_ref(does)).is_empty())
    }

    /// True if this action is for the things that are named here, and goes the way
    /// that is asked for.
    fn fits(&self, does: &Does) -> bool {
        let one = std::slice::from_ref(does);
        does.anything || self.things_but(one).is_empty() && self.ways_but(one).is_empty()
    }

    /// The one thing that is named, without a verb that is the name of one too:
    /// "mute the mic".
    fn only_named(&self) -> Option<Named> {
        let mut named = self.things();
        if named.len() > 1 {
            named.retain(|named| self.words.first() != Some(&named.words));
        }
        let first = named.first()?;
        let is_same = |other: &Named| other.things.iter().any(|thing| first.things.contains(thing));
        named.iter().all(is_same).then(|| named.remove(0))
    }

    /// True for "make it warmer" behind "turn the night light on", when the plan
    /// only turns it on.
    fn wants_a_step(&self, before: &[Vec<Said>], does: &[Does]) -> bool {
        const STEPS: &[&str] = &[
            "warmer", "cooler", "colder", "stronger", "weaker", "brighter", "darker", "bigger", "larger", "smaller", "louder", "quieter", "faster", "slower", "softer", "thicker",
            "thinner",
        ];
        let Some(does) = does.first().filter(|first| does.iter().all(|does| does.line == first.line)) else {
            return false;
        };
        let turns = before.iter().flatten().any(|said| said.is_all_for(does) && !said.ways().0.is_empty());
        turns && does.numbers.is_empty() && matches!(does.ways[..], [] | ["on"] | ["off"]) && self.words.iter().any(|word| STEPS.contains(&word.as_str()))
    }

    fn new(request: &str) -> Said {
        let typed: Vec<&str> = request.split_whitespace().collect();
        let bare: Vec<String> = typed.iter().map(|word| close_edge(open_edge(word)).to_lowercase()).collect();
        let word = |at: usize| bare.get(at).map_or("", String::as_str);
        let mut said = Said {
            words: Vec::new(),
            part: Vec::new(),
        };
        let mut part = 0;
        for (at, raw) in typed.iter().enumerate() {
            let before = if at == 0 { "" } else { word(at - 1) };
            if ["and", "then", "but", "so", "because"].contains(&word(at)) || is_new_order(before, word(at), word(at + 1)) {
                part += 1;
            }
            let plain = match word(at) {
                "one" if !is_a_number(before, word(at + 1)) => "one".to_string(),
                word => plain(word),
            };
            if !plain.is_empty() {
                said.words.push(plain);
                said.part.push(part);
            }
            if raw.ends_with([',', ';', '.', ':', '!', '?']) {
                part += 1;
            }
        }
        // "Take it off mute", "turn mute off" and "undo the mute" ask for the sound.
        const BEFORE: &[&str] = &["off", "disable", "undo", "revert", "cancel", "remove", "lift", "end", "stop"];
        let ends_mute = |words: &[String]| match words {
            [end, mute] => BEFORE.contains(&end.as_str()) && mute == "mute" || mute == "off" && end == "mute",
            _ => false,
        };
        said = said.without_the_of_mute();
        while let Some(at) = said.words.windows(2).position(ends_mute) {
            said.words.splice(at..at + 2, ["unmute".to_string()]);
            said.part.remove(at);
        }
        said.without(NOTHING)
    }

    /// "Undo the mute" as "undo mute".
    fn without_the_of_mute(mut self) -> Said {
        while let Some(at) = self.find(&["the", "mute"]) {
            self.words.remove(at);
            self.part.remove(at);
        }
        self
    }

    /// Without the words of these phrases. A mark stays in their place, so that
    /// the words around them do not become neighbours.
    fn without(mut self, phrases: &[&str]) -> Said {
        for phrase in phrases {
            let phrase: Vec<&str> = phrase.split(' ').collect();
            while let Some(at) = self.find(&phrase) {
                self.words.splice(at..at + phrase.len(), ["*".to_string()]);
                self.part.drain(at + 1..at + phrase.len());
            }
        }
        self
    }

    fn find(&self, phrase: &[&str]) -> Option<usize> {
        self.words.windows(phrase.len()).position(|words| words.iter().eq(phrase))
    }

    fn has(&self, phrase: &str) -> bool {
        self.find(&phrase.split(' ').collect::<Vec<_>>()).is_some()
    }

    /// What is named, from the first word to the last. The longest name
    /// counts, so "night light" is no light. Each has all it may stand for.
    fn things(&self) -> Vec<Named> {
        let mut all = Vec::new();
        let mut at = 0;
        while at < self.words.len() {
            let first = self.words[at].as_str();
            let one = first.strip_suffix('s');
            let is = |name: &str| {
                // Most names start with another word, and there are hundreds.
                if !name.starts_with(first) && one != Some(name) {
                    return 0;
                }
                let parts: Vec<&str> = name.split(' ').collect();
                let Some(here) = self.words.get(at..at + parts.len()) else { return 0 };
                let (Some(last), Some(said)) = (parts.last(), here.last()) else { return 0 };
                let fits = here[..here.len() - 1].iter().eq(&parts[..parts.len() - 1]) && (said == last || said.strip_suffix('s') == Some(last));
                if fits {
                    parts.len()
                } else {
                    0
                }
            };
            let long = THINGS.iter().flat_map(|(_, names)| names.iter()).map(|name| is(name)).max().unwrap_or(0);
            if long > 0 {
                all.push(Named {
                    words: self.words[at..at + long].join(" "),
                    things: THINGS
                        .iter()
                        .filter(|(_, names)| names.iter().any(|name| is(name) == long))
                        .map(|(thing, _)| *thing)
                        .collect(),
                });
            }
            // `super+f1` names keys.
            if long == 0 && self.words[at].len() > 1 && self.words[at].contains('+') {
                all.push(Named {
                    words: self.words[at].clone(),
                    things: vec!["keys"],
                });
            }
            at += long.max(1);
        }
        // "Make the bar transparent" is about no window.
        if all.iter().any(|named| named.things.contains(&"bar")) {
            all.retain(|named| !CLEAR.contains(&named.words.as_str()));
        }
        all
    }

    fn things_but(&self, does: &[Does]) -> Vec<&'static str> {
        let touched = |named: &Named| {
            let in_it = |does: &Does| does.words.contains(&named.words) || named.things.iter().any(|thing| does.things.contains(thing));
            does.iter().any(in_it)
        };
        let (done, left): (Vec<_>, Vec<_>) = self.things().into_iter().partition(touched);
        let is_place = |named: &Named| PANES.contains(&named.words.as_str()) || named.things.iter().any(|thing| PLACES.contains(thing));
        let mut names: Vec<&str> = left.iter().filter(|named| done.is_empty() || !is_place(named)).map(|named| named.things[0]).collect();
        names.dedup();
        names
    }

    /// Where one of these words or phrases starts.
    fn places(&self, phrases: &[&str]) -> Vec<usize> {
        let starts = |at: usize, phrase: &str| {
            let mut words = self.words[at..].iter();
            phrase.split(' ').all(|part| words.next().is_some_and(|word| word == part))
        };
        // `enale` is a word for a way as well.
        let here = |at: &usize| phrases.iter().any(|phrase| starts(*at, phrase)) || request::is_slip(&self.words[*at], phrases);
        (0..self.words.len()).filter(here).collect()
    }

    /// Where a word stands that turns around the rest of its part.
    fn nots(&self) -> Vec<usize> {
        let word = |at: usize| self.words.get(at).map_or("", String::as_str);
        // "Do not disturb" is the name of a switch.
        let mut nots = self.places(NOT);
        nots.retain(|at| word(at + 1) != "disturb" && word(at + 2) != "disturb");
        let stops = |at: &usize| word(*at) == "stop" && (at + 1..self.words.len()).any(|next| self.part[next] == self.part[*at] && STOPPED.contains(&word(next)));
        nots.extend((0..self.words.len()).filter(stops));
        nots
    }

    /// The ways it asks for, and the ones it says not to go. "Don't turn it
    /// off" asks for on.
    fn ways(&self) -> (Vec<&'static str>, Vec<&'static str>) {
        let nots = self.nots();
        let (mut asked, mut forbidden) = (Vec::new(), Vec::new());
        // Turning auto-hide on hides.
        if self.has("autohide") || self.has("auto hide") {
            return (asked, forbidden);
        }
        for (way, other, words) in WAYS {
            for at in self.places(words) {
                if nots.contains(&at) || self.is_a_place(at) {
                    continue;
                }
                if !nots.iter().any(|not| *not < at && self.part[*not] == self.part[at]) {
                    asked.push(*way);
                    continue;
                }
                forbidden.push(*way);
                // Not left may still be the top.
                if ["on", "off", "up", "down", "open", "close"].contains(way) {
                    asked.push(*other);
                }
            }
        }
        (asked, forbidden)
    }

    /// True for the "on" of "on this laptop", which says where and not which way.
    fn is_a_place(&self, at: usize) -> bool {
        const TURN: &[&str] = &[
            "turn",
            "back",
            "turned",
            "turning",
            "switch",
            "switching",
            "power",
            "put",
            "be",
            "is",
            "keep",
            "leave",
            "stay",
        ];
        const WHERE: &[&str] = &[
            "this",
            "the",
            "my",
            "that",
            "these",
            "those",
            "a",
            "an",
            "our",
            "every",
            "each",
            "all",
            "both",
            "another",
            "top",
            "screen",
            "display",
            "monitor",
            "laptop",
            "computer",
            "workspace",
            "desktop",
            "startup",
            "battery",
        ];
        let word = |at: usize| self.words.get(at).map_or("", String::as_str);
        word(at) == "on" && WHERE.contains(&word(at + 1)) && (at == 0 || !TURN.contains(&word(at - 1)))
    }

    fn ways_but(&self, does: &[Does]) -> Vec<&'static str> {
        let (asked, _) = self.ways();
        let goes = |way: &str| does.iter().any(|does| does.ways.contains(&way));
        let wrong = WAYS
            .iter()
            .filter(|(way, other, _)| goes(other) && !goes(way) && asked.contains(way) && !asked.contains(other));
        wrong.map(|(way, ..)| *way).collect()
    }

    /// The numbers that are in no action. An action may count in seconds what
    /// was said in minutes, and in parts of one what was said in percent.
    fn numbers_but(&self, does: &[Does]) -> Vec<String> {
        const UNITS: &[&str] = &[
            "", "%", "px", "pt", "x", "hz", "ghz", "min", "mins", "m", "h", "hr", "hrs", "hour", "s", "sec", "secs", "ms", "k", "p",
        ];
        if does.iter().any(|does| does.anything) {
            return Vec::new();
        }
        let done = |n: f64| {
            let ways = [n, n * 60.0, n * 3600.0, n / 100.0, 1.0 - n / 100.0];
            does.iter().flat_map(|does| &does.numbers).any(|done| ways.iter().any(|way| (way - done).abs() < 1e-6))
        };
        let number = |word: &&String| {
            let end = word.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(word.len());
            word[..end].parse::<f64>().is_ok_and(|n| UNITS.contains(&&word[end..]) && !done(n))
        };
        self.words.iter().filter(number).cloned().collect()
    }

    /// The words that no training request has and the plan does not name.
    fn odd_but(&self, does: &[Does]) -> Vec<String> {
        // "No notifications for 30 minutes" is no reminder, although it has a time.
        const REMINDS: &[&str] = &[
            "remind",
            "timer",
            "alarm",
            "alert",
            "tell",
            "wake",
            "ping",
            "nudge",
            "know",
            "forget",
            "remember",
            "countdown",
        ];
        let reminds = || {
            self.words
                .iter()
                .any(|word| REMINDS.iter().any(|start| word.starts_with(start) || request::is_near(word, start)))
        };
        // "Close Firefox in 10 minutes" only looks like one.
        if does.iter().any(|does| does.reminds) && !reminds() {
            let named: Vec<String> = self.things().into_iter().map(|named| named.words).collect();
            return if named.is_empty() { self.words.iter().take(1).cloned().collect() } else { named };
        }
        if let Some(word) = self
            .no_word_for(does)
            .or_else(|| self.stays_as_it_is(does))
            .or_else(|| self.comes_again(does))
            .or_else(|| self.was_done())
            .or_else(|| self.goes_back(does))
            .or_else(|| self.goes_dark(does))
        {
            return vec![word];
        }
        let pins = |does: &Does| does.words.starts_with(&["dock".into(), "pin".into()]);
        // An app is put into the dock. A window goes elsewhere, and so does an icon in the bar.
        let elsewhere = |word: &&String| ["window", "bar", "workspace"].contains(&word.as_str());
        if let Some(place) = self.words.iter().find(elsewhere).filter(|_| does.iter().any(pins)) {
            return vec![place.clone()];
        }
        if does.iter().any(|does| does.anything) {
            return Vec::new();
        }
        if let Some(other) = self.other_screen(does).or_else(|| self.counts_down(does)).or_else(|| self.one_window(does)) {
            return vec![other];
        }
        // "Wi-Fi only on 5ghz" has its number in the plan.
        let only = |word: &str| word == "only" && !does.iter().any(|does| does.timed || !does.numbers.is_empty());
        // These are in no list as they are compared here, without what joins them.
        let listed = |names: &[&str], word: &str| names.iter().any(|name| name.split(' ').any(|part| part == word));
        let here = |word: &str| {
            listed(NOT, word)
                || listed(FAILS, word)
                || listed(STATES, word)
                || listed(WAYS.iter().flat_map(|way| way.2).copied().collect::<Vec<_>>().as_slice(), word)
                || THINGS.iter().any(|(_, names)| listed(names, word))
        };
        // "Make Spotify quieter" is not about all of the sound.
        let of_one = |word: &str| {
            crate::apps::is_known(word) && !here(word) && !does.iter().any(|does| does.words[..].starts_with(&["default".into()]) || does.words.contains(&word.into()))
        };
        let odd = |word: &&String| only(word) || of_one(word) || !request::is_heard(word) && !here(word) && !does.iter().any(|does| does.words.contains(word));
        self.words
            .iter()
            .enumerate()
            .filter(|(at, word)| odd(word) && !self.is_a_network(*at, does))
            .map(|(_, word)| word.clone())
            .collect()
    }

    /// Whether the word there says which network it is, as in "join the hotel wifi".
    /// That one gets picked in the panel.
    fn is_a_network(&self, at: usize, does: &[Does]) -> bool {
        let is = |other: usize| self.words.get(other).is_some_and(|word| ["wifi", "wi-fi", "network"].contains(&word.as_str())) && self.part[other] == self.part[at];
        let named = is(at + 1) || at > 0 && is(at - 1) || at > 1 && is(at - 2);
        // "Who is on the office wifi" asks for no panel to pick one.
        let joins = || {
            let verbs = ["connect", "join", "hook"];
            let verb = |word: &String| verbs.contains(&word.as_str()) || request::is_slip(word, &verbs);
            self.words.iter().any(verb) || ["get on", "get me on", "hop on", "log on", "put me on", "get us on"].iter().any(|run| self.has(run))
        };
        named && joins() && does.iter().all(|does| does.line == "shell shell toggle omarchy.network")
    }

    /// The first word, when a plan changes something that a request cannot mean
    /// without a word for it. The model falls back to these when it is lost:
    /// "scrolling goes the wrong way" is not about how windows are laid out.
    fn no_word_for(&self, does: &[Does]) -> Option<String> {
        const NEEDED: &[(&str, &[&str])] = &[
            // A browser that is not there is not to be the default one.
            (
                "default browser",
                &[
                    "browser", "default", "web", "link", "use", "set", "switch", "change", "make", "with", "prefer", "internet", "page", "site", "main",
                ],
            ),
            // "Float and pin" is for the window in use.
            (
                "hyprland workspace layout default",
                &[
                    "workspace",
                    "layout",
                    "windows",
                    "desktop",
                    "tiled",
                    "tiling",
                    "dwindle",
                    "floating",
                    "default",
                    "new",
                    "every",
                    "everything",
                    "all",
                    "always",
                    "scrolling",
                ],
            ),
            (
                "hyprland workspace layout",
                &[
                    "workspace",
                    "layout",
                    "window",
                    "desktop",
                    "tile",
                    "tiled",
                    "tiling",
                    "dwindle",
                    "float",
                    "floating",
                    "default",
                ],
            ),
            (
                "toggle fullscreen desktop",
                &["desktop", "zen", "focus", "distraction", "distractions", "everything", "bar", "clutter", "only"],
            ),
            // "Close Spotify on my phone" and "suspend again".
            (
                "dock pin",
                &["dock", "pin", "pinned", "add", "keep", "put", "favorite", "favourite", "stick", "have", "launcher"],
            ),
            ("dock unpin", &["dock", "pin", "unpin", "pinned", "remove", "take", "favorite", "favourite", "launcher"]),
            (
                "toggle suspend",
                &[
                    "menu", "option", "button", "entry", "item", "show", "hide", "allow", "enable", "disable", "on", "off", "toggle", "remove", "add",
                ],
            ),
        ];
        let says = |names: &[&str]| {
            self.words
                .iter()
                .any(|word| names.contains(&word.as_str()) || word.strip_suffix('s').is_some_and(|one| names.contains(&one)) || request::is_slip(word, names))
        };
        let bare = |(line, names): &(&str, &[&str])| {
            let starts = |does: &Does| does.words.join(" ").starts_with(line);
            does.iter().any(starts) && !says(names)
        };
        let keys = || does.iter().any(|does| does.binds) && !self.words.iter().any(|word| word.contains('+') || is_a_key_word(word));
        (NEEDED.iter().any(bare) || keys()).then(|| self.words.first().cloned()).flatten()
    }

    /// The "muted" of "I muted the sound", which tells what happened. Who says
    /// that may want it back.
    fn was_done(&self) -> Option<String> {
        const DONE: &[&str] = &[
            "muted",
            "unmuted",
            "turned",
            "switched",
            "closed",
            "hid",
            "moved",
            "changed",
            "disabled",
            "enabled",
            "lowered",
            "raised",
            "removed",
            "locked",
            "minimized",
        ];
        let told = |pair: &&[String]| ["i", "ive"].contains(&pair[0].as_str()) && DONE.contains(&pair[1].as_str());
        self.words.windows(2).find(told).map(|pair| pair[1].clone())
    }

    /// The "back" of "mute it, then turn it back on", when the plan only does
    /// the first half.
    fn goes_back(&self, does: &[Does]) -> Option<String> {
        let goes = |way: &str| does.iter().any(|does| does.ways.contains(&way));
        let is_later = |phrase: &str| self.find(&phrase.split(' ').collect::<Vec<_>>()).is_some_and(|at| self.part[at] > 0);
        let on = ["back on", "unmute"].iter().any(|phrase| is_later(phrase)) && !goes("on");
        let off = is_later("back off") && !goes("off");
        (on || off).then(|| "back".into())
    }

    /// The mic of "unmute the speakers but keep the mic muted", when the plan
    /// does something about it. What is kept in one part is left alone, unless
    /// the plan does for it what that part says: "keep the dock visible".
    fn stays_as_it_is(&self, does: &[Does]) -> Option<String> {
        const KEEPS: &[&str] = &["toggle idle stay", "dock visibility always", "dock autohide off", "toggle bar shown"];
        let of = |keep: &dyn Fn(usize) -> bool| {
            let words = self.words.iter().zip(&self.part).filter(|(_, part)| keep(**part));
            let (words, part) = words.map(|(word, part)| (word.clone(), *part)).unzip();
            Said { words, part }
        };
        let mut parts = self.part.clone();
        parts.dedup();
        for at in parts.iter().copied() {
            let (kept, rest) = (of(&|part| part == at), of(&|part| part != at));
            let first = kept.words.iter().find(|word| !["and", "but", "then", "please", "just"].contains(&word.as_str()));
            if rest.words.is_empty() || !first.is_some_and(|word| ["keep", "leave"].contains(&word.as_str())) {
                continue;
            }
            let elsewhere: Vec<&str> = rest.things().into_iter().flat_map(|named| named.things).collect();
            let (asked, _) = kept.ways();
            let does_it = |does: &&Does| !does.numbers.is_empty() || does.ways.iter().any(|way| asked.contains(way)) || KEEPS.iter().any(|start| does.line.starts_with(start));
            let moved = |named: &Named| {
                let is_it = |thing: &&str| named.things.contains(thing);
                !elsewhere.iter().any(&is_it) && does.iter().filter(|does| !does_it(does)).any(|does| does.things.iter().any(&is_it))
            };
            if let Some(named) = kept.things().into_iter().find(moved) {
                return Some(named.words);
            }
        }
        None
    }

    /// The "every" of "remind me every hour to drink water", and the second time
    /// of "in 5 minutes and in 10 minutes". A reminder comes once.
    fn comes_again(&self, does: &[Does]) -> Option<String> {
        const UNITS: &[&str] = &[
            "second",
            "minute",
            "min",
            "hour",
            "day",
            "week",
            "month",
            "year",
            "morning",
            "evening",
            "night",
            "afternoon",
            "monday",
            "tuesday",
            "wednesday",
            "thursday",
            "friday",
            "saturday",
            "sunday",
            "weekday",
        ];
        let is_unit = |word: &String| UNITS.contains(&word.trim_end_matches('s'));
        let count = does.iter().filter(|does| does.reminds).count();
        let every = |three: &&[String]| ["every", "each"].contains(&three[0].as_str()) && (is_unit(&three[1]) || is_unit(&three[2]));
        let second = |three: &&[String]| ["and", "or", "then"].contains(&three[0].as_str()) && three[1] == "in" && three[2].starts_with(|c: char| c.is_ascii_digit());
        let again = self.words.windows(3).find(|three| every(three) || second(three) && count < 2);
        // "Remind me to drink water every hour" ends there.
        let last = self.words.windows(2).last().filter(|two| ["every", "each"].contains(&two[0].as_str()) && is_unit(&two[1]));
        again.or(last).filter(|_| count > 0).map(|words| words[0].clone())
    }

    /// The "off" of "turn off the screen when I leave", when the plan is to
    /// keep the screen on.
    fn goes_dark(&self, does: &[Does]) -> Option<String> {
        const STAYS_ON: &[&str] = &[
            "sleep",
            "sleeping",
            "idle",
            "awake",
            "lock",
            "locking",
            "timeout",
            "dim",
            "dimming",
            "screensaver",
            "saver",
            "automatically",
            "auto",
            "suspend",
            "from",
        ];
        let awake = does.iter().any(|does| does.words.join(" ").starts_with("toggle idle stay"));
        let (asked, forbidden) = self.ways();
        let goes = ["go dark", "go black", "go blank"]
            .iter()
            .find_map(|phrase| self.find(&phrase.split(' ').collect::<Vec<_>>()));
        if awake && goes.is_some_and(|at| !self.nots().iter().any(|not| *not < at)) {
            return Some("dark".into());
        }
        let dark = asked.contains(&"off") && !forbidden.contains(&"off") && self.nots().is_empty();
        (awake && dark && !self.words.iter().any(|word| STAYS_ON.contains(&word.as_str()))).then(|| "off".into())
    }

    /// The word for another screen than the one of the laptop, when the plan is
    /// for the one of the laptop.
    fn other_screen(&self, does: &[Does]) -> Option<String> {
        const OTHER: &[&str] = &["second", "2nd", "external", "other", "big", "left", "right"];
        const OWN: &[&str] = &["laptop", "internal", "built", "builtin", "main"];
        let own = self.words.iter().any(|word| OWN.contains(&word.as_str()));
        let plan = does.iter().any(|does| does.words.iter().any(|word| word == "internal"));
        let pair = |pair: &&[String]| OTHER.contains(&pair[0].as_str()) && ["screen", "display", "monitor"].contains(&pair[1].trim_end_matches('s'));
        self.words.windows(2).find(pair).filter(|_| plan && !own).map(|pair| pair[0].clone())
    }

    /// The "this" of "make this a floating window", when the plan is for all.
    fn one_window(&self, does: &[Does]) -> Option<String> {
        const WINDOW: &[&str] = &["window", "app", "program", "one"];
        let this = self.words.iter().position(|word| ["this", "that", "it"].contains(&word.as_str()))?;
        let floats = ["float", "floating", "tile", "tiled"].contains(&self.words.get(this + 1).map_or("", String::as_str));
        let near = self.words[this] != "it" && self.words[this..].iter().take(4).any(|word| WINDOW.contains(&word.trim_end_matches('s'))) || floats;
        (near && does.iter().all(|does| does.all_windows)).then(|| self.words[this].clone())
    }

    /// The "in" of "lock the screen in 5 minutes". An idle time starts again
    /// with every key, and this one does not.
    fn counts_down(&self, does: &[Does]) -> Option<String> {
        const UNITS: &[&str] = &["second", "minute", "min", "hour"];
        let counts = |three: &&[String]| three[0] == "in" && three[1].starts_with(|c: char| c.is_ascii_digit()) && UNITS.contains(&three[2].trim_end_matches('s'));
        self.words
            .windows(3)
            .find(counts)
            .filter(|_| does.iter().any(|does| does.idles))
            .map(|three| three[0].clone())
    }

    /// Whether it says what not to do, and the plan does more than leave that.
    fn forbids(&self, does: &[Does]) -> bool {
        const BUT: &[&str] = &["except", "but not", "anything but", "apart from", "instead of", "rather than", "leave alone"];
        if BUT.iter().any(|but| self.has(but)) || self.has("leave") && self.has("alone") {
            return true;
        }
        if !self.places(FAILS).is_empty() && !does.iter().all(|does| does.less || does.reminds) {
            return true;
        }
        let nots = self.nots();
        // "I don't like this wallpaper" asks for the next one.
        let moves_on = self.has("dont like") && does.iter().all(|does| does.ways == ["next"]);
        if nots.is_empty() || moves_on || does.iter().all(|does| does.reminds) {
            return false;
        }
        let (_, forbidden) = self.ways();
        let any = |ways: &[&'static str], of: &[&str]| ways.iter().any(|way| of.contains(way));
        // "Don't turn it off" is no wish for less.
        let keeps = any(&forbidden, &["off", "down", "close"]);
        let ends = self.places(ENDS).iter().any(|at| nots.iter().any(|not| not < at && self.part[*not] == self.part[*at]));
        let leaves_it = |does: &Does| match keeps {
            true => any(&does.ways, &["on", "up", "open"]) || does.less && does.no_way,
            false => does.less,
        };
        does.iter().any(|does| !leaves_it(does) || does.ends && (ends || keeps))
    }

    /// Whether it names a time or a condition. `numbers` are the ones that are
    /// in no action.
    fn waits(&self, numbers: &[String]) -> bool {
        const WHEN: &[&str] = &[
            "when", "whenever", "while", "if", "unless", "until", "till", "once", "after", "before", "during", "tomorrow", "tonight", "later",
        ];
        const TIMES: &[&str] = &[
            "second",
            "seconds",
            "sec",
            "secs",
            "minute",
            "minutes",
            "min",
            "mins",
            "hour",
            "hours",
            "day",
            "days",
            "week",
            "weeks",
            "morning",
            "evening",
            "night",
            "monday",
            "tuesday",
            "wednesday",
            "thursday",
            "friday",
            "saturday",
            "sunday",
            "sunset",
            "sunrise",
            "noon",
            "midnight",
            "half",
        ];
        let is_time = |word: &str| {
            TIMES.contains(&word)
                || ["am", "pm"].iter().any(|end| {
                    word.strip_suffix(end)
                        .is_some_and(|hour| !hour.is_empty() && hour.bytes().all(|b| b.is_ascii_digit() || b == b':'))
                })
        };
        let word = |at: usize| self.words.get(at).map_or("", String::as_str);
        // "The one before" is a song.
        let waits =
            self.words.iter().rev().skip(1).any(|word| WHEN.contains(&word.as_str())) || ["tomorrow", "tonight", "later"].contains(&word(self.words.len().saturating_sub(1)));
        let timed = (0..self.words.len()).any(|at| match word(at) {
            "at" => is_time(word(at + 1)) || numbers.iter().any(|n| n == word(at + 1)) || ["am", "pm"].contains(&word(at + 2)),
            "every" | "each" => word(at + 1) == "time" || is_time(word(at + 1)) || is_time(word(at + 2)),
            "in" | "for" => is_time(word(at + 2)) && word(at + 1) != "the",
            _ => false,
        });
        waits || timed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{Effect, Enter, Leaves, Owner};
    use crate::switch::Switch;
    use crate::wire;

    fn cmd(line: &str) -> Vec<Action> {
        vec![Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        }]
    }

    fn set(key: &str, to: &str) -> Vec<Action> {
        vec![Action::Set { key: key.into(), to: to.into() }]
    }

    fn left(request: &str, actions: &[Action]) -> String {
        let left = left_over(request, actions);
        let mut all = [left.things, left.ways, left.numbers].concat();
        all.extend(left.not.then(|| "not".to_string()));
        all.extend(left.when.then(|| "when".to_string()));
        all.join(" ")
    }

    #[test]
    fn a_plan_for_another_screen_or_another_time_has_words_left() {
        let odd = |request: &str, actions: Vec<Action>| left_over(request, &actions).odd;
        assert_eq!(odd("turn off the second monitor", cmd("hyprland monitor internal off")), ["second"]);
        assert_eq!(odd("turn off the laptop screen, i use the external monitor", cmd("hyprland monitor internal off")), [""; 0]);
        assert_eq!(odd("lock the screen in 5 minutes", set("idle.lock", "5m")), ["in"]);
        assert_eq!(odd("lock the screen after 5 minutes", set("idle.lock", "5m")), [""; 0]);
        assert_eq!(odd("put this window next to firefox", cmd("dock pin firefox")), ["window"]);
        assert_eq!(odd("add a battery icon to the bar", cmd("dock pin battery")), ["bar"]);
        assert_eq!(left_over("record my voice", &cmd("menu summon trigger.capture.screenrecord")).things, ["dictation"]);
        assert_eq!(odd("put firefox in the dock", cmd("dock pin firefox")), [""; 0]);
        assert_eq!(odd("make this a floating window", cmd("hyprland workspace layout default floating")), ["this"]);
        assert_eq!(odd("make windows float on this workspace", cmd("hyprland workspace layout default floating")), [""; 0]);
        assert_eq!(odd("make spotify quieter", cmd("audio output volume lower")), ["spotify"]);
        assert_eq!(left_over("change the language to spanish", &set("input.kb_layout", "es")).things, ["language"]);
        assert_eq!(left_over("take it off mute", &cmd("audio output muted on")).ways, ["on"]);
        assert!(left_over("take it off mute", &cmd("audio output muted off")).is_empty());
        assert!(left_over("change the keyboard language to spanish", &set("input.kb_layout", "es")).is_empty());
    }

    #[test]
    fn a_plan_that_no_word_asks_for_is_odd() {
        let odd = |request: &str, line: &str| !left_over(request, &cmd(line)).odd.is_empty();
        for (request, line) in [
            ("scrolling goes the wrong way", "hyprland workspace layout default scrolling"),
            ("make this one float", "hyprland workspace layout default floating"),
            ("make it full screen", "toggle fullscreen desktop on"),
            ("close spotify on my phone", "dock pin spotify"),
            ("suspend again", "toggle suspend"),
            ("close firefox in 10 minutes", "reminder 10 close firefox"),
            ("i muted the sound", "audio output muted on"),
            ("turn off the screen when i leave", "toggle idle stay-awake"),
            ("mute the sound then turn it back on", "audio output volume mute-toggle"),
            ("mute the microphone then turn it back on", "audio input mute"),
        ] {
            assert!(odd(request, line), "{request}: {line}");
        }
        for (request, line) in [
            ("make new workspaces scroll", "hyprland workspace layout default scrolling"),
            ("full screen desktop", "toggle fullscreen desktop on"),
            ("put firefox in the dock", "dock pin firefox"),
            ("hide suspend from the menu", "toggle suspend"),
            ("remind me to close firefox in 10 minutes", "reminder 10 close firefox"),
            ("keep the screen on", "toggle idle stay-awake"),
            ("turn off auto lock when i watch a movie", "toggle idle stay-awake"),
            ("mute the sound", "audio output muted on"),
        ] {
            assert!(!odd(request, line), "{request}: {line}");
        }
        let bind = |keys: &str| {
            vec![Action::Bind {
                keys: keys.into(),
                label: "Lock".into(),
                target: BindTarget::Run(vec!["system".into(), "lock".into()]),
            }]
        };
        assert!(!left_over("previous track", &bind("SUPER + previous")).odd.is_empty());
        for request in ["super+l locks the screen", "lock the screen with f9", "the print key should lock"] {
            assert!(left_over(request, &bind("F9")).odd.is_empty(), "{request}");
        }
        assert_eq!(left_over("make the screen less blue", &cmd("brightness display 10%-")).things, ["nightlight"]);
        for request in ["mute off", "turn mute off", "undo the mute", "disable mute"] {
            assert_eq!(left_over(request, &cmd("audio output muted on")).ways, ["on"], "{request}");
        }
    }

    #[test]
    fn an_opposite_is_left_over() {
        for (request, line, wanted) in [
            ("turn bluetooth off", "bluetooth power on", "off"),
            ("turn on bluetooth", "bluetooth power off", "on"),
            ("turn on bluetooth", "bluetooth power on", ""),
            ("louder please", "audio output volume lower", "up"),
            ("it's too loud", "audio output volume raise", "down"),
            ("move the bar to the left", "bar position right", "left"),
            ("move the bar to the left right now", "bar position left", ""),
            // Mute on is sound off.
            ("turn the sound off", "audio output muted on", ""),
            ("turn the sound on", "audio output muted on", "on"),
            ("unmute the sound", "audio output muted off", ""),
            // A plain toggle does not say which way it goes.
            ("turn off the night light", "toggle nightlight", ""),
            ("stop the screen from going to sleep", "toggle idle stay-awake", ""),
            // "On" before a place is no way.
            ("turn off bluetooth on this laptop", "bluetooth power on", "off"),
            ("turn off bluetooth on this laptop", "bluetooth power off", ""),
            ("turn the sound off on this computer", "audio output muted off", "off"),
            ("turn off the night light on my screen", "toggle nightlight on", "off"),
            ("turn on the night light", "toggle nightlight off", "on"),
            ("turn bluetooth on please", "bluetooth power off", "on"),
            // Words of their own for the two ways.
            ("hide the bar", "toggle bar shown", "off"),
            ("show the bar", "toggle bar hidden", "on"),
            ("show the bar on this screen", "toggle bar shown", ""),
            ("turn off transparency", "hyprland window transparency transparent", "off"),
            ("stop recording", "menu summon trigger.capture.screenrecord", "close"),
            ("stop recording", "menu summon trigger.capture.screenrecord.stop", ""),
            ("start recording", "menu summon trigger.capture.screenrecord.stop", "open"),
        ] {
            assert_eq!(left(request, &cmd(line)), wanted, "{request}: {line}");
        }
        // Each part of a list has its own way.
        let both = [cmd("audio output volume raise"), cmd("brightness display +10%")].concat();
        assert_eq!(left("volume up, brightness down", &both), "down");
        assert_eq!(left("volume up and brightness up", &both), "");
    }

    #[test]
    fn a_plan_that_does_what_was_forbidden_is_left_over() {
        for (request, off, on) in [
            ("don't turn off the bluetooth", "bluetooth power off", "bluetooth power on"),
            ("don't mute the sound", "audio output muted on", "audio output muted off"),
            ("don't hide the bar", "toggle bar hidden", "toggle bar shown"),
            ("stop hiding the bar", "toggle bar hidden", "toggle bar shown"),
            ("do not turn the touchpad off", "toggle touchpad off", "toggle touchpad on"),
            ("don't mute the sound on this laptop", "audio output muted on", "audio output muted off"),
            ("please never turn the volume down", "audio output volume lower", "audio output volume raise"),
            ("i no longer want the night light off", "toggle nightlight off", "toggle nightlight on"),
        ] {
            assert!(left(request, &cmd(off)).ends_with("not"), "{request}: {off}");
            assert_eq!(left(request, &cmd(on)), "", "{request}: {on}");
        }
        for (request, actions, wanted) in [
            ("don't clear my reminders", cmd("reminder clear"), "not"),
            ("don't restart the wifi", cmd("restart wifi"), "not"),
            ("don't turn off notifications", cmd("shell notifications dismissAll"), "not"),
            ("i don't want these notifications", cmd("shell notifications dismissAll"), ""),
            ("don't show the bar", cmd("toggle bar hidden"), ""),
            ("don't show the bar", cmd("toggle bar shown"), "off not"),
            ("don't hide the cursor", set("cursor.hide_on_key_press", "off"), ""),
            ("don't let the screen turn off", cmd("toggle idle stay-awake"), ""),
            ("when not in use hide the dock", cmd("dock autohide on"), ""),
            ("bluetooth won't turn off", cmd("bluetooth power off"), ""),
            ("i cannot turn off the sound", cmd("audio output muted on"), ""),
            ("the wifi won't connect", cmd("restart wifi"), ""),
            ("i don't like this wallpaper", cmd("theme bg next"), ""),
            ("i don't like this wallpaper", cmd("theme bg set 2"), "not"),
            // The "don't" ends where the next order starts.
            ("i don't need the bar hide it", cmd("toggle bar hidden"), ""),
            ("i don't like the noise, mute the sound", cmd("audio output muted on"), ""),
            ("remind me in 5 minutes don't turn off the oven", cmd("reminder 5 oven"), ""),
        ] {
            assert_eq!(left(request, &actions), wanted, "{request}");
        }
    }

    #[test]
    fn what_goes_on_meanwhile_and_which_network_are_not_left_over() {
        let awake = cmd("toggle idle stay-awake");
        assert_eq!(left("keep the laptop awake while this movie downloads", &awake), left("keep the laptop awake", &awake));
        assert!(!left_over("keep it awake while i cook and mute the mic", &awake).is_empty());
        for request in [
            "turn the screen off while the music plays",
            "screen off while the song plays",
            "always keep the screen on while a film runs",
        ] {
            assert!(!left_over(request, &awake).is_empty(), "{request}");
        }
        let panel = cmd("shell shell toggle omarchy.network");
        for request in ["join the guest wifi", "get me on the hotel wifi", "connect to my wifi at home"] {
            assert!(left_over(request, &panel).is_empty(), "{request}");
        }
        assert!(!left_over("join the wifi and dim the screen", &panel).is_empty());
    }

    #[test]
    fn a_thing_no_action_touches_is_left_over() {
        for (request, actions, wanted) in [
            ("pin this window on top", cmd("dock position top"), "window"),
            ("clear the notifications", cmd("reminder clear"), "notification"),
            ("mute the sound and the microphone", cmd("audio output muted on"), "microphone"),
            ("turn the volume up on this computer", cmd("audio output volume raise"), ""),
            ("make the window borders thicker", set("general.border_size", "up"), ""),
            ("use cursor as my editor", cmd("default editor cursor"), ""),
            ("make it cozy", cmd("toggle nightlight on"), ""),
            // The message is the user's own.
            ("remind me in 5 minutes to unplug the battery", cmd("reminder 5 unplug"), ""),
            ("wi-fi settings", cmd("shell shell toggle omarchy.network"), ""),
            ("sound panel", cmd("shell shell toggle omarchy.audio"), ""),
            ("hide the panel", cmd("toggle nightlight on"), "bar off"),
        ] {
            assert_eq!(left(request, &actions), wanted, "{request}");
        }
        assert_eq!(left("what is this", &[Action::Ask { question: "Which theme?".into() }]), "");
    }

    #[test]
    fn a_number_a_no_and_a_time_are_left_over() {
        for (request, actions, wanted) in [
            ("set the volume to 30", set("audio.volume", "30%"), ""),
            ("set the volume to 30", set("audio.volume", "80%"), "30"),
            ("volume 30 and then 60", set("audio.volume", "30%"), "60"),
            ("lock the screen after 10 minutes", set("idle.lock", "600s"), ""),
            ("lock the screen after 10 minutes", cmd("system lock"), "10 when"),
            ("make windows 20% see-through", set("decoration.active_opacity", "0.8"), ""),
            ("don't lock the screen", cmd("system lock"), "not"),
            ("don't let the screen sleep", cmd("toggle idle stay-awake"), ""),
            ("never show the dock", cmd("dock visibility off"), ""),
            ("do not disturb", cmd("toggle notification silencing on"), ""),
            ("close every window except this one", cmd("hyprland window close all"), "not"),
            ("dark theme without changing the wallpaper", cmd("theme set Nord"), "wallpaper not"),
            ("mute the sound when the song ends", cmd("audio output muted on"), "when"),
            ("turn off bluetooth at 7", cmd("bluetooth power off"), "7 when"),
            ("turn off bluetooth at 10pm", cmd("bluetooth power off"), "when"),
            ("put the dock on the left at 7", cmd("dock position left"), "7 when"),
            ("next wallpaper every hour", cmd("theme bg next"), "when"),
            ("turn on the night light until morning", cmd("toggle nightlight on"), "when"),
            ("mute the sound for 20 minutes", cmd("audio output muted on"), "20 when"),
            ("set the brightness at 40%", cmd("brightness display 40%"), ""),
            ("close every window", cmd("hyprland window close all"), ""),
            ("volume to 1", set("audio.volume", "80%"), "1"),
            ("volume to 1", set("audio.volume", "1%"), ""),
            ("set gaps to one", set("general.gaps_in", "12"), "1"),
            ("use the next one", cmd("theme bg next"), ""),
            ("change the wallpaper to one i like", cmd("theme bg next"), ""),
        ] {
            let said = left(request, &actions);
            assert_eq!(said, wanted, "{request}");
        }
    }

    #[test]
    fn what_should_stay_as_it_is_and_what_comes_again_are_left_over() {
        let odd = |request: &str, lines: &[&str]| {
            let actions: Vec<Action> = lines.iter().flat_map(|line| cmd(line)).collect();
            left_over(request, &actions).odd.join(" ")
        };
        for (request, lines, wanted) in [
            ("unmute the speakers but keep the mic muted", &["audio input muted off"][..], "mic"),
            ("unmute the sound but leave my mic off", &["audio input muted off"], "mic"),
            ("mute the speakers, leave the mic on", &["audio output muted on", "audio input mute"], "mic"),
            ("hide the bar but keep the dock", &["toggle bar hidden", "dock visibility hidden"], "dock"),
            ("hide the bar and keep the dock visible", &["toggle bar hidden", "dock visibility always"], ""),
            ("lower the volume and keep the screen on", &["audio output volume lower", "toggle idle stay-awake"], ""),
            (
                "lower the volume and keep the brightness at 50",
                &["audio output volume lower", "brightness display 50%"],
                "",
            ),
            ("keep the dock visible", &["dock visibility always"], ""),
            ("keep the bar on the left", &["bar position left"], ""),
            ("let the screen go dark but don't lock", &["toggle idle stay-awake"], "dark"),
            ("remind me every hour to drink water", &["reminder 60 drink"], "every"),
            ("remind me to drink water every hour", &["reminder 60 drink"], "every"),
            ("remind me every 20 minutes to stand up", &["reminder 20 stand"], "every"),
            ("remind me in 5 minutes and in 10 minutes", &["reminder 5"], "and"),
            ("remind me in 5 minutes and in 10 minutes", &["reminder 5", "reminder 10"], ""),
            ("remind me in 20 minutes that the meeting starts in 10 minutes", &["reminder 20 meeting"], ""),
            ("remind me in 10 minutes about the daily standup", &["reminder 10 standup"], ""),
            ("remind me in 10 minutes to check every window", &["reminder 10 check every window"], ""),
        ] {
            assert_eq!(odd(request, lines), wanted, "{request}: {lines:?}");
        }
        assert_ne!(odd("don't let the screen go dark", &["toggle idle stay-awake"]), "dark");
    }

    #[test]
    fn it_in_a_list_is_the_thing_that_was_named() {
        let odd = |request: &str, lines: &[&str]| {
            let actions: Vec<Action> = lines.iter().flat_map(|line| cmd(line)).collect();
            left_over(request, &actions).odd.join(" ")
        };
        for (request, lines, wanted) in [
            ("move the bar to the left and make it transparent", &["bar position left", "bar background none"][..], ""),
            (
                "move the bar to the left and make it transparent",
                &["bar position left", "window transparency toggle"],
                "make it transparent",
            ),
            ("mute the microphone and then hide it", &["audio input muted on"], "hide it"),
            ("turn on the night light and make it warmer", &["toggle nightlight on"], "make it warmer"),
            ("turn on the night light and then lock it", &["toggle nightlight on", "system lock"], ""),
        ] {
            assert_eq!(odd(request, lines), wanted, "{request}: {lines:?}");
        }
    }

    /// True if the request speaks of another thing or the other way than the card.
    fn against(request: &str, card: &Card) -> bool {
        let does = [Does::card(card)];
        names_another(request, card) || !Said::new(request).ways_but(&does).is_empty()
    }

    #[test]
    fn a_card_is_held_against_a_request() {
        let card = |how, way, things| Card {
            id: "example",
            title: "",
            done: "",
            how,
            effect: Effect::Back,
            at_most: Enter::Now,
            leaves: Leaves::Stays,
            way,
            things,
            slots: &[],
        };
        let night = card(How::Switch(Switch::NightLight, true), Way::On, &["nightlight"]);
        assert!(!against("blue light is killing my eyes", &night) && !against("make it cozy", &night));
        assert!(against("turn off the night light", &night) && against("turn on bluetooth", &night));
        // Whichever way the card of a mute says it goes.
        for way in [Way::On, Way::Off] {
            let mute = card(How::Switch(Switch::Speakers, true), way, &["sound"]);
            assert!(!against("turn the sound off", &mute) && against("turn the sound on", &mute));
        }
        let full = card(How::Do(Owner::Test), Way::On, &["window"]);
        assert!(!against("fill everything with this window", &full) && against("exit full screen", &full));
        // A command that does not say its way leaves that to the card.
        for (how, way, thing, yes, no) in [
            (How::Switch(Switch::Bar, false), Way::Off, "bar", "show the bar", "hide the bar"),
            (How::Switch(Switch::Bar, true), Way::On, "bar", "hide the bar", "show the bar"),
            (
                How::Cmd("menu summon trigger.capture.screenrecord"),
                Way::Open,
                "recording",
                "stop recording",
                "start recording",
            ),
            (
                How::Cmd("menu summon trigger.capture.screenrecord.stop"),
                Way::Close,
                "recording",
                "start recording",
                "stop recording",
            ),
            (
                How::Cmd("hyprland window transparency transparent"),
                Way::On,
                "window",
                "disable transparency",
                "enable transparency",
            ),
            (How::Cmd("hyprland corners rounded"), Way::On, "corners", "turn on bluetooth", "turn off sharp corners"),
            (How::Do(Owner::Test), Way::Close, "window", "open this app", "close the app i am in"),
            (
                How::Switch(Switch::NightLight, true),
                Way::On,
                "nightlight",
                "turn off the night light on this laptop",
                "night light",
            ),
            (How::Look(crate::look::Pick::TextBigger), Way::Up, "text", "smaller text", "bigger text"),
        ] {
            let card = card(how, way, Box::leak(Box::new([thing])));
            assert!(against(yes, &card) && !against(no, &card), "{yes}");
        }
        // The one that keeps the screen awake is right for "stop".
        let awake = card(How::Cmd("toggle idle stay-awake"), Way::On, &["sleep", "screen"]);
        assert!(!against("stop the screen from sleeping", &awake));
    }

    #[test]
    fn a_name_in_the_table_is_known() {
        let known = |name: &&str| THINGS.iter().any(|(thing, _)| thing == name);
        let used = COMMANDS.iter().chain(SETTINGS).flat_map(|(_, things)| things.iter()).chain(PLACES);
        for name in used {
            assert!(known(name), "{name}");
        }
        for (thing, words) in THINGS {
            assert!(!words.is_empty(), "{thing} has no word for it");
            for word in *words {
                let found = Said::new(word).things();
                assert!(found.len() == 1 && found[0].things.contains(thing), "`{word}` does not name {thing}");
            }
        }
        for (start, _) in COMMANDS {
            let argv: Vec<String> = start.split(' ').map(String::from).collect();
            let rule = policy::RULES.iter().chain(policy::LATER).find(|rule| rule.prefix.iter().zip(&argv).all(|(a, b)| a == b));
            assert!(rule.is_some(), "no command starts with {start}");
        }
        for panel in policy::PANELS {
            assert!(!longest(COMMANDS, &format!("shell shell toggle {panel}")).is_empty(), "{panel}");
        }
        for rule in policy::RULES.iter().chain(policy::LATER) {
            // A panel and a menu entry have names of their own.
            if matches!(rule.prefix, ["shell", "shell", "toggle"] | ["menu", "summon"]) {
                continue;
            }
            assert!(
                !longest(COMMANDS, &rule.prefix.join(" ")).is_empty() || rule.prefix == ["menu", "summon"],
                "{:?}",
                rule.prefix
            );
        }
        for setting in crate::settings::SETTINGS {
            assert!(!longest(SETTINGS, setting.key).is_empty(), "{}", setting.key);
        }
    }

    /// src/about.rs has a table of its own, with coarser things. Where both know
    /// a command or a setting, a name from there has to mean the same here.
    #[test]
    fn both_tables_say_the_same_of_a_command() {
        let agree = |what: &str, action: Action, here: &[&str]| {
            let Some(names) = crate::about::names_of(&action) else { return false };
            let same = |name: &&str| Said::new(name).things().iter().any(|found| found.things.iter().any(|thing| here.contains(thing)));
            assert!(here.is_empty() || names.iter().any(same), "{what}: {names:?} and {here:?}");
            true
        };
        let commands = policy::RULES.iter().filter(|rule| {
            let argv: Vec<String> = rule.prefix.iter().map(|word| word.to_string()).collect();
            agree(&argv.join(" "), Action::Cmd { argv: argv.clone() }, longest(COMMANDS, &argv.join(" ")))
        });
        let settings = crate::settings::SETTINGS.iter().filter(|setting| {
            let action = Action::Set {
                key: setting.key.into(),
                to: "1".into(),
            };
            agree(setting.key, action, longest(SETTINGS, setting.key))
        });
        assert!(commands.count() > 30 && settings.count() > 40);
    }

    const BY_HAND: &[&str] = &[
        include_str!("../train/testset.jsonl"),
        include_str!("../train/testset2.jsonl"),
        include_str!("../train/testset3.jsonl"),
        include_str!("../train/testset4.jsonl"),
        include_str!("../train/testset5.jsonl"),
    ];
    const MORE: &[&str] = &[
        include_str!("../train/names-a.jsonl"),
        include_str!("../train/names-b.jsonl"),
        include_str!("../train/names-c.jsonl"),
        include_str!("../train/names-d.jsonl"),
        include_str!("../train/reminders.jsonl"),
        include_str!("../train/typos.jsonl"),
    ];

    /// The requests of these files that ask for a change, with what is right for each.
    fn labeled(files: &[&str]) -> Vec<(String, Vec<Action>)> {
        let row = |line: &str| {
            let row: serde_json::Value = serde_json::from_str(line).unwrap();
            (row["request"].as_str().unwrap().to_string(), wire::parse(row["answer"].as_str().unwrap()).unwrap())
        };
        let rows = files.iter().flat_map(|file| file.lines()).map(row);
        rows.filter(|(_, actions)| actions.iter().any(|action| Does::of(action).is_some())).collect()
    }

    /// The same plan the other way, where it has one.
    fn turned(actions: &[Action]) -> Option<Vec<Action>> {
        let pairs = [("on", "off"), ("up", "down"), ("raise", "lower"), ("left", "right"), ("top", "bottom"), ("+10%", "10%-")];
        let turn = |word: &str| {
            let (first, rest) = word.split_once(' ').map_or((word, None), |(first, rest)| (first, Some(rest)));
            let other = pairs.iter().find_map(|(a, b)| if first == *a { Some(b) } else { (first == *b).then_some(a) })?;
            Some(rest.map_or(other.to_string(), |rest| format!("{other} {rest}")))
        };
        let turned = actions.iter().cloned().map(|mut action| {
            match &mut action {
                Action::Cmd { argv } => *argv.last_mut()? = turn(argv.last()?)?,
                Action::Set { to, .. } => *to = turn(to)?,
                _ => return None,
            }
            Some(action)
        });
        turned.collect()
    }

    /// A warning on a right plan teaches people not to read warnings.
    #[test]
    fn right_plans_have_nothing_left_over_and_turned_ones_do() {
        for files in [BY_HAND, MORE] {
            let rows = labeled(files);
            let wrong: Vec<&str> = rows
                .iter()
                .filter(|(request, actions)| !left_over(request, actions).is_empty())
                .map(|(request, _)| request.as_str())
                .collect();
            println!("{} of {} right plans have something left over", wrong.len(), rows.len());
            // Some slips make another word, and "sync the click" should warn.
            assert!(wrong.len() * 80 <= rows.len(), "{wrong:#?}");
        }
        let turned: Vec<_> = labeled(BY_HAND).into_iter().filter_map(|(request, actions)| Some((request, turned(&actions)?))).collect();
        let seen = turned.iter().filter(|(request, actions)| !left_over(request, actions).is_empty()).count();
        println!("{seen} of {} plans turned around have", turned.len());
        assert!(turned.len() > 100 && seen * 10 >= turned.len() * 8);
    }
}

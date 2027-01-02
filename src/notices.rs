//! Notifications: clear them, dismiss the last one, show the ones before.
//!
//! Omarchy has had commands for these since 4.0, and the model was never
//! taught them. Asked to clear the notifications it offered to clear every
//! reminder. So the words of the request are read here, before the model sees
//! it, and a part of a list that is about notifications is taken out of it.
//!
//! Every word has to be known. "Hide notifications" and "turn notifications
//! off" are do not disturb, as the model was taught, and "hide this
//! notification" is about the one on screen. "Clear the notifications from
//! Slack" asks for some of them, which nothing here can do.

use crate::action::Action;
use crate::request::{greeting, is_slip, parts};
use crate::switch::{plain, Switch};
use crate::system::{words, Paths, System};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    All,
    Last,
    /// Omarchy puts the last few back on screen.
    Earlier,
    /// Nothing deletes what Omarchy keeps of them.
    Forget,
    /// Those of one app, or any other choice of them.
    Some,
}

use Notice::{All, Earlier, Forget, Last};

const KEPT: &str = "Makase cannot delete the notification history. It can clear the ones on screen. For that, type: clear notifications";
pub const SOME: &str = "Makase can only clear notifications right away, all of them or the last one. For that, type: clear notifications";
const HISTORY: &str = "showHistory";

impl Notice {
    fn action(self) -> Action {
        let method = match self {
            All => "dismissAll",
            Last => "dismissOne",
            Earlier => HISTORY,
            Forget => return Action::Handoff { reason: KEPT.into() },
            Notice::Some => return Action::Handoff { reason: SOME.into() },
        };
        Action::Cmd {
            argv: words(&["shell", "notifications", method]),
        }
    }
}

/// Whether the shell of this Omarchy has a command, by its code. Its command
/// list says that there is a shell and not what the shell can do. Where the
/// code cannot be read, the shell is taken to have it and answers itself.
pub fn is_here(method: &str, paths: &Paths) -> bool {
    let read = |shell: &PathBuf| -> Option<bool> {
        let files = std::fs::read_dir(shell.join("plugins/notifications")).ok()?.flatten().map(|entry| entry.path());
        let code: Vec<String> = files
            .filter(|file| file.extension().is_some_and(|ending| ending == "qml"))
            .filter_map(|file| std::fs::read_to_string(file).ok())
            .collect();
        (!code.is_empty()).then(|| code.iter().any(|text| text.contains(&format!("function {method}("))))
    };
    paths.shells.iter().find_map(read).unwrap_or(true)
}

const ONE: &[&str] = &["notification", "notif", "popup", "toast", "alert"];
const MANY: &[&str] = &["notifications", "notifs", "notifies", "popups", "toasts", "alerts"];
/// Other names for one, which need the place beside them: "the message in the
/// corner".
const LOOSE_ONE: &[&str] = &["message", "bubble", "banner", "card", "box", "notice", "thing", "msg"];
const LOOSE_MANY: &[&str] = &["messages", "bubbles", "banners", "cards", "boxes", "notices", "things", "msgs", "stuff", "everything"];
/// Where they are kept.
const PLACE_KEPT: &[&str] = &[
    "center", "centre", "tray", "panel", "area", "list", "drawer", "stack", "queue", "pile", "history", "log", "logs",
];

const CLEAR: &[&str] = &[
    "clear",
    "dismiss",
    "close",
    "remove",
    "delete",
    "wipe",
    "erase",
    "clean",
    "empty",
    "discard",
    "purge",
    "flush",
    "nuke",
    "swipe",
    "trash",
    "ditch",
    "zap",
    "clearing",
    "dismissing",
    "closing",
];
/// These turn all of them off for good, unless they point at some.
const SOFT: &[&str] = &["hide", "kill", "end"];
/// "Get rid of it", "throw it away". With "off" these are do not disturb, and
/// with "down" they most often say where to put them.
const MOVES: &[&str] = &["get", "take", "throw", "put", "make", "push", "have"];
const AWAY: &[&str] = &["rid", "away", "disappear", "vanish", "gone"];
/// Verbs for do not disturb.
const MUTES: &[&str] = &["mute", "silence", "snooze", "pause", "disable", "turn", "switch", "off"];
const SHOW: &[&str] = &[
    "show", "see", "view", "open", "display", "list", "check", "read", "reread", "review", "find", "look", "pull", "replay", "recall", "reopen", "reshow", "revisit", "browse",
];
/// "Bring the notifications back" turns do not disturb off.
const AGAIN: &[&str] = &["bring", "restore", "again", "back", "undismiss", "recover"];

/// Looking is at what is there. "Show" with "again" is do not disturb.
const LOOKS: &[&str] = &["see", "view", "check", "read", "look", "list", "review"];

const EVERY: &[&str] = &["all", "every", "each", "everything", "both", "entire", "whole"];
const POINTS: &[&str] = &["this", "that", "these", "those", "last", "latest", "newest", "recent", "current", "visible"];
/// Gone by now, so asking for it means the history.
const PAST: &[&str] = &[
    "last",
    "latest",
    "recent",
    "previous",
    "past",
    "earlier",
    "older",
    "old",
    "missed",
    "before",
    "dismissed",
    "cleared",
    "closed",
    "expired",
];
const PLACES: &[&str] = &["corner", "screen", "top", "right", "upper", "desktop", "topright", "top-right"];
const SMALL: &[&str] = &[
    "the", "my", "of", "from", "in", "on", "at", "a", "an", "any", "it", "them", "one", "ones", "up", "out", "me", "for", "to", "new", "unread", "open", "pending", "annoying",
    "stupid", "damn", "little", "is", "are", "which", "desktop", "system", "omarchy", "there", "most", "just", "quickly",
];
/// Words that say nothing of what is wanted.
const IDLE: &[&str] = &[
    "please",
    "pls",
    "plz",
    "can",
    "could",
    "would",
    "will",
    "you",
    "u",
    "i",
    "i'd",
    "want",
    "wanna",
    "need",
    "like",
    "let",
    "let's",
    "lets",
    "help",
    "now",
    "ok",
    "okay",
    "hey",
    "thanks",
    "thank",
    "immediately",
    "asap",
    "right",
    "go",
    "ahead",
    "and",
    "makase",
    "quick",
    "real",
];
const NOT: &[&str] = &["not", "no", "don't", "dont", "never", "without", "stop", "can't", "cant", "won't", "cannot"];

/// One of `list`, with a typing slip forgiven.
fn is(word: &str, list: &[&str]) -> bool {
    list.contains(&word) || is_slip(word, list)
}

fn any(said: &[String], list: &[&str]) -> bool {
    said.iter().any(|word| is(word, list))
}

/// A notification by one of its names, and whether it is more than one.
fn names(word: &str) -> Option<bool> {
    match word {
        _ if ONE.contains(&word) => Some(false),
        _ if MANY.contains(&word) => Some(true),
        _ => (is_slip(word, ONE) || is_slip(word, MANY)).then(|| word.ends_with('s')),
    }
}

fn exact(said: &[String], list: &[&str]) -> bool {
    said.iter().any(|word| list.contains(&word.as_str()))
}

/// The words of one part, with a popup in one word.
fn said(part: &str) -> Vec<String> {
    let text = plain(part).into_iter().filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    let text = format!(" {text} ")
        .replace(" pop-up", " popup")
        .replace(" pop up ", " popup ")
        .replace(" pop ups ", " popups ")
        .replace(" top-right ", " top right ")
        .replace(" right-hand ", " right ")
        // What a phone calls them. Nobody pushes anything.
        .replace(" push notification", " notification");
    text.split_whitespace().map(String::from).collect()
}

/// What one part of a request wants with the notifications.
pub fn read(part: &str) -> Option<Notice> {
    let said = said(part);
    if said.is_empty() || exact(&said, NOT) {
        return None;
    }
    asks(&said)
        .or_else(|| dismisses(&said))
        .or_else(|| clears(&said))
        .or_else(|| shows(&said))
        .or_else(|| picks(&said).then_some(Notice::Some))
}

/// "What was that notification", "did I miss any alerts".
fn asks(said: &[String]) -> Option<Notice> {
    const WHOLE: &[&str] = &[
        "what did i miss",
        "what have i missed",
        "did i miss anything",
        "did i miss something",
        "have i missed anything",
        "show me what i missed",
        "show what i missed",
        "what just popped up",
        "what popped up",
        "what was it that popped up",
        "what was that in the corner",
    ];
    const FIRST: &[&str] = &[
        "what", "what's", "whats", "which", "who", "did", "do", "have", "was", "were", "are", "is", "any", "where", "i", "what're",
    ];
    const GONE: &[&str] = &[
        "was", "were", "did", "say", "said", "miss", "missed", "got", "any", "there", "have", "last", "latest", "previous", "recent", "popped", "came", "sent", "appeared", "went",
        "new", "unread",
    ];
    const REST: &[&str] = &[
        "the", "that", "this", "those", "these", "my", "i", "a", "an", "just", "about", "from", "for", "me", "do", "is", "are", "what", "who", "app", "get", "up", "in", "on",
        "it", "one", "of", "corner", "screen", "top", "right", "now", "waiting", "all", "some", "ones", "to", "where", "go", "most", "been", "had", "has",
    ];
    if WHOLE.contains(&said.join(" ").as_str()) {
        return Some(Earlier);
    }
    let named = said.iter().any(|word| names(word).is_some()) || any(said, LOOSE_ONE) && exact(said, &["corner"]);
    // "Are notifications on" and "do I get notifications" ask how it is set,
    // and so does anything that ends in "on" or "off".
    let last = said.iter().rev().find(|word| !["now", "right", "please", "currently"].contains(&word.as_str()));
    let state = last.is_some_and(|word| ["on", "off", "enabled", "disabled", "muted", "silenced"].contains(&word.as_str()));
    let set = state
        || match said[0].as_str() {
            "i" => !exact(said, &["miss", "missed"]),
            "do" => !exact(said, &["have"]),
            "are" | "is" => !exact(said, &["there", "any"]) || exact(&said[1..], &["on"]) && !exact(said, &["screen", "corner"]),
            // "Where do new notifications go" is about the next one.
            "where" => !exact(said, &["did", "was", "were", "went"]),
            _ => false,
        };
    let known = |word: &String| names(word).is_some() || [FIRST, GONE, REST, LOOSE_ONE].iter().any(|list| list.contains(&word.as_str()));
    (FIRST.contains(&said[0].as_str()) && !set && named && exact(said, GONE) && said.iter().all(known)).then_some(Earlier)
}

/// "Dismiss it" and "dismiss all". Nothing else on the desktop is dismissed.
fn dismisses(said: &[String]) -> Option<Notice> {
    let mut rest = said.iter().filter(|word| !IDLE.contains(&word.as_str())).peekable();
    if !rest.next().is_some_and(|word| is(word, &["dismiss"])) {
        return None;
    }
    let many = said
        .iter()
        .any(|word| EVERY.contains(&word.as_str()) || ["them", "these", "those"].contains(&word.as_str()));
    let bare = ["it", "this", "that", "the", "last", "latest", "one", "of", "them", "these", "those", "newest"];
    rest.all(|word| bare.contains(&word.as_str()) || EVERY.contains(&word.as_str()))
        .then_some(if many { All } else { Last })
}

/// Whether one of `list` stands in front of a notification, as in "this stupid
/// notification". "Notifications on this screen" points at the screen.
fn led_by(said: &[String], list: &[&str]) -> bool {
    const BETWEEN: &[&str] = &[
        "annoying", "stupid", "damn", "little", "new", "unread", "open", "pending", "desktop", "system", "of", "the", "my",
    ];
    (0..said.len()).filter(|at| names(&said[*at]).is_some()).any(|at| {
        let mut before = said[..at]
            .iter()
            .rev()
            .take_while(|word| BETWEEN.contains(&word.as_str()) || names(word).is_some() || list.contains(&word.as_str()));
        before.any(|word| list.contains(&word.as_str()))
    })
}

fn clears(said: &[String]) -> Option<Notice> {
    let has = |list: &[&str]| exact(said, list);
    let runs = |first: &str, then: &[&str]| said.windows(2).any(|two| two[0] == first && then.contains(&two[1].as_str()));
    // "Get them off my screen", and not "turn them off on my screen".
    let off_screen = has(&["get", "take"]) && has(&["screen", "desktop"]) && runs("off", &["my", "the", "screen"]);
    let down = has(&["take"]) && has(&["down"]) && !has(PLACES);
    let moved = has(MOVES) && has(AWAY) && !runs("away", &["from"]) || has(&["out"]) && has(&["way"]) && has(MOVES) || off_screen || down;
    let goes = has(&["go"]) && has(&["away"]);
    let turned = has(&["turn", "switch", "shut"]) && has(&["off"]);
    let clear = any(said, CLEAR) || moved || goes;
    let soft = any(said, SOFT) || turned;
    if !clear && !soft {
        return None;
    }
    let corner = has(&["corner"]) || has(&["top"]) && has(&["right"]);
    // The bar and windows are in the top right as well.
    let vague = !has(&["corner"]) && has(&["everything", "stuff", "things", "thing", "box", "boxes"]);
    let many = said.iter().any(|word| names(word) == Some(true)) || corner && !vague && has(LOOSE_MANY);
    let one = said.iter().any(|word| names(word) == Some(false)) || corner && !vague && has(LOOSE_ONE);
    if !many && !one {
        return None;
    }
    let known = |word: &String| {
        let exact = [EVERY, POINTS, PLACES, SMALL, IDLE, PLACE_KEPT].iter().any(|list| list.contains(&word.as_str()));
        let verb = moved && (MOVES.contains(&word.as_str()) || AWAY.contains(&word.as_str()) || ["way", "my", "down"].contains(&word.as_str()))
            || goes && ["go", "away"].contains(&word.as_str())
            || turned && ["turn", "switch", "shut", "off"].contains(&word.as_str());
        let loose = corner && (LOOSE_ONE.contains(&word.as_str()) || LOOSE_MANY.contains(&word.as_str()));
        exact || verb || loose || ["away", "off"].contains(&word.as_str()) || is(word, CLEAR) || is(word, SOFT) || names(word).is_some()
    };
    if !said.iter().all(known) {
        return None;
    }
    // "Turn off the alerts on my screen" is do not disturb, and so are "turn
    // off those notifications" and "hide notifications on my screen".
    let points = led_by(said, POINTS);
    let named = said.iter().any(|word| names(word).is_some());
    let led = |list: &[&str]| if named { led_by(said, list) } else { has(list) };
    let held = points && (!turned || !many);
    if !clear && !(held || !turned && (corner && led(&["the", "all"]) || !many && led(&["the", "a"]))) {
        return None;
    }
    // "Get rid of notifications" is for good.
    let whose = [EVERY, POINTS, PLACES, &["the", "my", "any"]].iter().any(|list| has(list));
    if has(&["rid"]) && !whose && has(&["notification", "notifications", "notifs"]) {
        return None;
    }
    if has(&["history", "log", "logs"]) {
        return Some(Forget);
    }
    // "The notification center" is all there are.
    Some(if many || has(EVERY) || has(&["these", "those"]) || has(PLACE_KEPT) { All } else { Last })
}

/// "Dismiss the Slack notification", "delete notifications from Firefox".
fn picks(said: &[String]) -> bool {
    let called =
        |word: &String| ["notif", "toast", "alert"].iter().any(|start| word.starts_with(start)) || names(word).is_some() && is_slip(word, &["notification", "notifications"]);
    let small = |word: &&String| [EVERY, POINTS, PLACES, SMALL, IDLE].iter().any(|list| list.contains(&word.as_str()));
    let start = said.iter().position(|word| !IDLE.contains(&word.as_str())).unwrap_or(0);
    let rid = said[start..].starts_with(&["get".to_string(), "rid".to_string()]);
    let (Some(name), true) = (said.iter().position(called), rid || is(&said[start], CLEAR)) else {
        return false;
    };
    let begin = start + 1 + usize::from(rid);
    if name < begin {
        return false;
    }
    // The ones of a reminder are the reminders, and the sound and the bar are
    // other things.
    let other = |word: &&String| {
        ["remind", "timer", "alarm", "bar", "topbar", "waybar", "panel", "sound"]
            .iter()
            .any(|start| word.starts_with(start))
    };
    let of = said.get(name + 1).is_some_and(|word| ["from", "by", "of", "about"].contains(&word.as_str()));
    let which: Vec<&String> = said[begin..name]
        .iter()
        .chain(&said[name + 1..])
        .filter(|word| !small(word) && *word != "by" && *word != "about")
        .collect();
    let in_front = said[name + 1..].iter().all(|word| small(&word));
    // "Clear or mute" leaves it open.
    if exact(said, &["or"]) {
        return false;
    }
    (1..=3).contains(&which.len()) && (in_front || of) && !which.iter().any(other)
}

/// "Show notifications" and no more. With do not disturb on it asks for the
/// ones to come as much as for the ones before.
fn is_either(part: &str) -> bool {
    const WHOSE: &[&str] = &["my", "that", "this", "those", "these"];
    let said = said(part);
    let shows = any(&said, &["show", "display"]) && any(&said, &["notification", "notifications", "notifs"]);
    read(part) == Some(Earlier) && shows && ![WHOSE, PAST, PLACE_KEPT].iter().any(|list| exact(&said, list))
}

/// Whether the only "not" is the one in "do not disturb", with no word that
/// turns it off or around.
fn names_the_mode_alone(request: &str) -> bool {
    const AROUND: &[&str] = &[
        "toggle", "flip", "switch", "invert", "change", "off", "stop", "end", "disable", "no", "not", "dont", "don't", "allow", "leave", "quit", "exit",
    ];
    let text = plain(request).join(" ");
    let rest = text.replacen("do not disturb", "", 1);
    rest != text && !rest.split(' ').any(|word| AROUND.contains(&word))
}

/// `actions` with "show notifications" read by how do not disturb is now.
pub fn settled(request: &str, mut actions: Vec<Action>, sys: &dyn System) -> Vec<Action> {
    let quiet = |action: &Action| matches!(action, Action::Cmd { argv } if argv.join(" ").starts_with("toggle notification silencing"));
    // "Put do not disturb" flipped it, and so turned it off where it was on.
    if names_the_mode_alone(request) {
        let flips = Switch::DoNotDisturb.toggle();
        for action in &mut actions {
            if matches!(action, Action::Cmd { argv } if *argv == flips) {
                *action = Action::Cmd {
                    argv: Switch::DoNotDisturb.spelled(true),
                };
            }
        }
    }
    let history = Earlier.action();
    let Some(at) = actions.iter().position(|action| *action == history) else {
        return actions;
    };
    let either = || parts(request).iter().any(|part| is_either(part));
    if !actions.iter().any(quiet) && either() && Switch::DoNotDisturb.is_on(sys) == Some(true) {
        actions[at] = Action::Cmd {
            argv: Switch::DoNotDisturb.spelled(false),
        };
    }
    actions
}

fn shows(said: &[String]) -> Option<Notice> {
    let has = |list: &[&str]| exact(said, list);
    let has_number = |many: bool| said.iter().any(|word| names(word) == Some(many));
    let (one, many) = (has_number(false), has_number(true));
    if !one && !many {
        return None;
    }
    let kept = has(PLACE_KEPT);
    let again = has(AGAIN);
    let past = has(PAST);
    // "Show notifications on the left" is about where they come up.
    let known = |word: &String| {
        let small = [
            "the", "my", "me", "of", "a", "an", "one", "ones", "up", "at", "from", "recently", "i", "most", "new", "unread", "all", "any", "what", "that", "this", "those",
            "these", "have", "to",
        ];
        let list = [SHOW, AGAIN, PAST, PLACE_KEPT, IDLE].iter().any(|list| list.contains(&word.as_str()));
        list || small.contains(&word.as_str()) || is(word, SHOW) || names(word).is_some()
    };
    if !said.iter().all(known) {
        return None;
    }
    // To open one is to do what it offers, and nothing here does that.
    if one && !past && !kept && said.iter().any(|word| word == "open") && has(&["this", "that", "the"]) {
        return None;
    }
    // "Let notifications show" is about the ones to come.
    let verb = said.iter().position(|word| is(word, SHOW));
    let shown = verb.is_some();
    if verb > said.iter().position(|word| names(word).is_some()) {
        return None;
    }
    // "Show notifications again" turns do not disturb off.
    let pointed = past || kept || one && has(&["that", "this", "the"]) || has(&["that", "those"]) || has(LOOKS);
    let mine = said.iter().find(|word| !IDLE.contains(&word.as_str())).is_some_and(|word| word == "my");
    (if again { pointed } else { shown || past || kept || mine }).then_some(Earlier)
}

const UNITS: &[&str] = &[
    "m", "min", "mins", "minute", "minutes", "h", "hr", "hrs", "hour", "hours", "s", "sec", "secs", "second", "seconds", "day", "days",
];

fn is_number(word: &str) -> bool {
    const NUMBERS: &[&str] = &[
        "a", "an", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "fifteen", "twenty", "thirty", "forty", "fifty", "half", "couple", "few",
    ];
    NUMBERS.contains(&word) || word.starts_with(|c: char| c.is_ascii_digit())
}

/// "In an hour", "10 minutes".
fn is_timed(said: &[String]) -> bool {
    let joined = |word: &str| word.starts_with(|c: char| c.is_ascii_digit()) && UNITS.contains(&word.trim_start_matches(|c: char| c.is_ascii_digit()));
    said.iter().any(|word| joined(word)) || said.windows(2).any(|two| is_number(&two[0]) && UNITS.contains(&two[1].as_str()))
}

/// A part that holds the user's own text, or that says what a key does. What
/// is listed behind it belongs to it.
fn holds_a_text(said: &[String]) -> bool {
    let has = |list: &[&str]| exact(said, list);
    let me = |list: &[&str]| said.windows(2).any(|two| list.contains(&two[0].as_str()) && two[1] == "me");
    let chord = said.iter().any(|word| {
        ["super", "ctrl", "alt", "shift", "win", "meta"]
            .iter()
            .any(|key| word.split(['+', '-']).next() == Some(key))
            || word.strip_prefix('f').is_some_and(|number| number.parse::<u8>().is_ok())
    });
    let timed = is_timed(said);
    // "Set a timer for 10 minutes" has no text, and the list goes on behind it.
    let small = |word: &str| ["set", "start", "a", "an", "the", "my", "for", "in", "at", "of", "reminder", "timer", "alarm"].contains(&word) || IDLE.contains(&word);
    let told = has(&["reminder", "timer", "alarm"]) && said.iter().any(|word| !small(word) && !is_number(word) && !UNITS.contains(&word.as_str()));
    chord
        || told
        || has(&[
            "remind",
            "bind",
            "rebind",
            "map",
            "remap",
            "key",
            "keybind",
            "keybinding",
            "shortcut",
            "hotkey",
            "press",
            "write",
            "type",
            "note",
        ])
        || has(&["every"]) && has(&["hour", "minute", "day", "morning", "evening", "night", "week", "time"])
        || me(&["ping", "buzz", "nudge", "poke", "alert", "notify", "warn", "wake"])
        || me(&["tell"]) && has(&["to"])
        // "In 10 minutes eat something" is a reminder, as the model reads it.
        || said[0] == "in" && timed
}

/// A part that starts with when to do it: "at login start Slack". The rest of
/// the list waits for that too.
fn waits(said: &[String]) -> bool {
    let login = || said.iter().take(4).any(|word| ["login", "startup", "boot", "start-up"].contains(&word.as_str()));
    match said[0].as_str() {
        "when" | "whenever" | "once" | "tonight" | "tomorrow" | "later" => true,
        // "If you can, clear the notifications".
        "if" => !said.iter().take(3).any(|word| ["you", "u", "possible"].contains(&word.as_str())),
        "after" => is_timed(said) || login(),
        "at" | "on" => login(),
        _ => false,
    }
}

/// The parts of a list, with the words they share given to each. True for one
/// that turns do not disturb on by words of another part, which are not in the
/// request the way the model knows them.
fn shared(request: &str) -> Vec<(String, bool)> {
    const THINGS: &[&str] = &["the", "my", "all", "any", "reminder", "reminders", "timers", "alarms"];
    let idle = |word: &str| IDLE.contains(&word);
    let bare = |said: &[String]| {
        said.iter()
            .all(|word| THINGS.contains(&word.as_str()) || ONE.contains(&word.as_str()) || MANY.contains(&word.as_str()))
    };
    let named = |said: &[String]| said.iter().any(|word| names(word).is_some());
    let listed = parts(request);
    let request = request.to_lowercase();
    let mut all: Vec<(String, bool)> = Vec::new();
    let mut verb: Option<String> = None;
    let mut before = false;
    for (at, part) in listed.iter().enumerate() {
        let said = plain(part);
        let next = listed.get(at + 1).filter(|next| named(&plain(next)));
        let empty = said.iter().all(|word| idle(word));
        let only = |list: &[&[&str]]| !empty && said.iter().all(|word| idle(word) || list.iter().any(|list| is(word, list)));
        if empty && next.is_some_and(|next| read(next).is_some()) {
            continue;
        }
        // "Clear and mute the notifications" does both to them. "Clear and
        // dismiss" says one thing twice.
        if let Some(next) = next.filter(|_| only(&[CLEAR, SOFT])) {
            if read(next).is_none() && only(&[CLEAR]) {
                all.push((format!("{part} notifications"), false));
            } else if read(next).is_none() {
                all.push((part.clone(), false));
            }
            continue;
        }
        // "Mute, clear notifications" is two things, and the first is the sound.
        let joined = || request.contains(&format!("{} and ", part.to_lowercase()));
        if next.is_some_and(|next| read(next).is_some()) && only(&[MUTES]) && joined() {
            all.push((part.clone(), true));
            continue;
        }
        // "Clear the reminders and notifications". The verb is the one right
        // before, as "hide the bar and notifications" hides them.
        let part = match &verb {
            Some(verb) if bare(&said) => format!("{verb} {part}"),
            _ => part.clone(),
        };
        // "Clear the notifications and mute them", "and turn them off".
        let quiet = before && exact(&said, &["them"]) && only(&[MUTES, &["them"]]) && !exact(&said, &["on"]);
        let said = plain(&part);
        let first = said.iter().position(|word| !idle(word)).filter(|at| {
            let (first, rest) = (&said[*at], &said[at + 1..]);
            is(first, &["clear", "dismiss", "close"]) || (is(first, CLEAR) || first == "show") && bare(rest)
        });
        verb = first.map(|at| said[at].clone());
        before = named(&said);
        all.push((part, quiet));
    }
    all
}

/// A request with its parts about notifications taken out.
#[derive(Debug, PartialEq)]
pub struct Sorted {
    /// What they come to, before the rest and after it.
    pub before: Vec<Action>,
    pub after: Vec<Action>,
    /// One that has to wait for something, which nothing here can do.
    pub waits: Option<String>,
    /// What is left for the model.
    pub rest: Option<String>,
}

/// `None` when no part is about notifications.
pub fn sort(request: &str) -> Option<Sorted> {
    if !crate::fast::enabled() {
        return None;
    }
    let request = request.splitn(greeting(request) + 1, ' ').last().unwrap_or(request);
    let mut sorted = Sorted {
        before: Vec::new(),
        after: Vec::new(),
        waits: None,
        rest: None,
    };
    let mut rest: Vec<String> = Vec::new();
    let (mut text, mut waiting) = (false, false);
    for (part, quiet) in shared(request) {
        let said = plain(&part);
        text |= holds_a_text(&said);
        waiting |= waits(&said);
        let silent = || Action::Cmd {
            argv: Switch::DoNotDisturb.spelled(true),
        };
        let action = if quiet { Some(silent()) } else { read(&part).map(Notice::action) };
        match action.filter(|_| !text) {
            Some(_) if waiting => sorted.waits = sorted.waits.or(Some(part)),
            Some(action) => {
                let side = if rest.is_empty() { &mut sorted.before } else { &mut sorted.after };
                if !side.contains(&action) {
                    side.push(action);
                }
            }
            None => rest.push(part),
        }
    }
    if sorted.before.is_empty() && sorted.after.is_empty() && sorted.waits.is_none() {
        return None;
    }
    // What was asked for cannot be done, and the rest does not hide that.
    let refused = |actions: &[Action]| actions.iter().find(|action| matches!(action, Action::Handoff { .. })).cloned();
    if let Some(why) = refused(&sorted.before).or_else(|| refused(&sorted.after)) {
        return Some(Sorted {
            before: vec![why],
            after: Vec::new(),
            waits: None,
            rest: None,
        });
    }
    sorted.rest = match rest.as_slice() {
        [] => None,
        [one] => Some(one.clone()),
        [first @ .., last] => Some(format!("{} and {last}", first.join(", "))),
    };
    Some(sorted)
}

/// The actions for a request that is about notifications and nothing else.
pub fn whole(request: &str) -> Option<Vec<Action>> {
    let Sorted {
        before,
        after,
        waits: None,
        rest: None,
    } = sort(request)?
    else {
        return None;
    };
    Some([before, after].concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::temp_paths;

    /// `whole` is asked before the cards, and quiet.for would never see these.
    #[test]
    fn do_not_disturb_for_a_while_is_left_to_its_card() {
        for request in [
            "do not disturb for an hour",
            "do not disturb me for 30 minutes",
            "don't disturb me until 5pm",
            "turn on do not disturb for 2 hours",
            "no notifications for an hour",
            "no more notifications for the next hour",
            "mute notifications for 30 minutes",
            "silence all notifications for 2 hours",
            "turn off notifications for an hour",
            "hide notifications for an hour",
            "snooze notifications until tomorrow at 8",
            "stop the popups for 10 minutes",
            "for an hour no notifications",
        ] {
            assert_eq!(whole(request), None, "{request}");
        }
    }

    const CLEARED: &[&str] = &[
        "clear all notifications",
        "Clear all notifications",
        "clear notifications",
        "clear my notifications",
        "clear the notifications please",
        "can you clear the notifications",
        "could you clear all my notifications",
        "dismiss notifications",
        "dismiss all notifications",
        "dismiss all",
        "dismiss everything",
        "dismiss them all",
        "dismiss them",
        "close all notifications",
        "close the notifications",
        "close all popups",
        "close the pop-ups",
        "get rid of the notifications",
        "get rid of all the popups",
        "get rid of these notifications",
        "get rid of the messages in the corner",
        "remove all notifications",
        "remove the alerts",
        "delete all notifications",
        "delete my notifications",
        "delete the alerts",
        "wipe notifications",
        "wipe all the alerts",
        "erase the notifications",
        "empty the notification center",
        "clear the notification tray",
        "clear toasts",
        "clear the toasts",
        "clear all the toasts",
        "hide these notifications",
        "hide the popups in the corner",
        "hide all these popups",
        "make the notifications go away",
        "make these popups disappear",
        "make all notifications vanish",
        "take the notifications away",
        "clear out the notifications",
        "clean up notifications",
        "clear notifs",
        "clear my notifs",
        "clear the boxes in the corner",
        "get rid of everything in the corner",
        "clear the messages in the top right",
        "i want to clear my notifications",
        "please dismiss all of the notifications",
        "clear notificatons",
        "claer notifications",
        "clear notifcations",
        "dismis all notifications",
        "dissmiss notifications",
        "clear all notificaitons",
        "clear every notification",
        "clear the unread notifications",
        "close every popup",
        "hey clear the notifications",
        "clear push notifications",
        "take the notifications down",
        "get the notifications off my screen",
        "make the notifications in the corner disappear",
        "get rid of popups",
    ];
    const DISMISSED: &[&str] = &[
        "get rid of this popup",
        "dismiss this",
        "dismiss it",
        "dismiss that",
        "dismiss",
        "dismiss the notification",
        "dismiss this notification",
        "dismiss the last notification",
        "dismiss the latest notification",
        "close this notification",
        "close that popup",
        "close the popup",
        "close the notification",
        "clear the last notification",
        "clear this notification",
        "clear that alert",
        "remove this popup",
        "remove the last notification",
        "delete the last notification",
        "hide this notification",
        "hide that popup",
        "hide the last notification",
        "get rid of that notification",
        "get rid of the message in the corner",
        "get rid of the box in the corner",
        "get rid of that toast",
        "make this popup go away",
        "make that notification disappear",
        "take that popup away",
        "close the thing in the corner",
        "dismiss the newest one",
        "dismiss the alert",
        "kill this popup",
        "dismiss this notifcation",
        "close this pop up",
        "get rid of this pop-up please",
        "can you close that notification",
    ];
    const SHOWN: &[&str] = &[
        "show my notifications",
        "show notification history",
        "show the notification history",
        "show the last notifications",
        "show me my notifications",
        "show recent notifications",
        "show old notifications",
        "show past notifications",
        "show missed notifications",
        "open the notification center",
        "open notification history",
        "open my notifications",
        "see my notifications",
        "view notifications",
        "list my notifications",
        "check my notifications",
        "read my notifications",
        "my notifications",
        "notification history",
        "notification log",
        "what was that last notification",
        "what was that notification",
        "what was that popup",
        "what was the last notification",
        "what did that notification say",
        "what did the last alert say",
        "what notification did i just get",
        "what notifications did i miss",
        "what were my last notifications",
        "which notifications did i miss",
        "did i miss any notifications",
        "did i miss anything",
        "what did i miss",
        "do i have any notifications",
        "do i have new notifications",
        "are there any notifications",
        "any new notifications",
        "any notifications?",
        "show me that notification again",
        "show the last notification again",
        "bring that notification back",
        "bring back the last notification",
        "reopen the last notification",
        "show me the last popup",
        "what was that popup in the corner",
        "what was that message in the corner",
        "where did that notification go",
        "what just popped up",
        "show my notificatons",
        "show the notifcation history",
        "show previous notifications",
        "who sent that notification",
        "last notification",
        "recent notifications",
        "pull up my notifications",
        "i want to see my notifications",
        "let me see my notifications",
        "let me see my notifications again",
        "show notifications",
        "show dismissed notifications",
    ];
    /// Do not disturb, one app's, a key's, or about something else.
    const OTHERS: &[&str] = &[
        "hide notifications",
        "stop notifications",
        "no notifications",
        "pause notifications",
        "silence notifications",
        "mute notifications",
        "turn off notifications",
        "turn off the notifications",
        "turn notifications off",
        "turn notifications back on",
        "turn on notifications",
        "show notifications again",
        "notifications off",
        "notifications on",
        "disable notifications",
        "enable notifications",
        "bring notifications back",
        "do not disturb",
        "turn on do not disturb",
        "no popups",
        "stop the popups",
        "don't show notifications",
        "don't clear the notifications",
        "never dismiss notifications",
        "are notifications on",
        "are notifications off",
        "are my notifications silenced",
        "do i get notifications",
        "is do not disturb on",
        "why am i not getting notifications",
        "archive my notifications",
        "open that notification",
        "reply to that notification",
        "copy the last notification",
        "clear notifications every hour",
        "show notifications on the left",
        "move notifications to the top left",
        "make notifications bigger",
        "notification sound off",
        "change the notification sound",
        "clear all reminders",
        "clear my reminders",
        "delete the last reminder",
        "show my reminders",
        "clear the clipboard",
        "clear the screen",
        "close this window",
        "close all windows",
        "close the window",
        "close everything",
        "hide the bar",
        "hide the dock",
        "delete the theme nord",
        "remove the bar background",
        "get rid of the gaps",
        "get rid of the borders",
        "get rid of the bar",
        "get rid of this theme",
        "show the bar",
        "show hidden files",
        "show me the themes",
        "what was that song",
        "what was the last theme",
        "what did you do",
        "did i set a reminder",
        "what theme is this",
        "remind me to clear the notifications in 5 minutes",
        "remind me in 10 minutes to dismiss the popup",
        "bind super+n to clear notifications",
        "super+x clears notifications",
        "make super+d dismiss the notification",
        "turn off the alerts on my screen",
        "clear",
        "close it",
        "get rid of it",
        "hide it",
        "show it",
        "screenshot the notification",
        "take a screenshot",
        "how many notifications do i have",
        "round the corners",
        "bar in the corner",
        "put the clock in the top right",
        "notifications",
        "notification",
        // Off is do not disturb, and down is where they go.
        "push notifications off",
        "turn off push notifications",
        "turn push notifications off",
        "switch off push notifications",
        "take the notifications off",
        "get notifications off",
        "have notifications off",
        "i want to have notifications off",
        "make notifications off",
        "make notifications go off",
        "put notifications off",
        "turn off notifications on this screen",
        "turn off those notifications",
        "hide notifications on my screen",
        "hide the notifications on my screen",
        "hide notifications in the corner",
        "put notifications away from the top right",
        "get rid of notifications",
        "get rid of notification popups",
        "put the notifications down in the corner",
        "put all notifications down on the right",
        "take notifications down to the corner",
        "remove everything in the top right",
        "close everything in the top right",
        "remove the thing in the top right",
        // How it is set, and not what came in.
        "do i have notifications on",
        "do i have my notifications on",
        "have i got notifications on",
        "did i get notifications on",
        "what notifications do i have on",
        "have notifications on",
        "where do new notifications go",
        "let notifications show",
        "let notifications open",
        "i want notifications to show",
        // The text of a reminder.
        "set a reminder in an hour to call mom and clear my notifications",
        "set a reminder in ten minutes to buy milk and check my notifications",
        "ping me in 10 minutes to stretch and clear my notifications",
        "alert me in an hour to take a break and clear my notifications",
        "buzz me in 20 minutes to leave and check my alerts",
        "in 10 minutes tell me to eat and check my notifications",
        "remind me in an hour to eat and clear my notifications",
        "note to self in 30 minutes buy milk and check notifications",
        "make f9 lock the screen and clear notifications",
        // The verb is the one right before.
        "show the dock, hide the bar and notifications",
        "show the clock, turn off the night light and notifications",
        "delete my reminders, mute the mic and notifications",
        "remove the gaps, mute the music and notifications",
        "remove the gaps and notifications",
        "remove the notification sound",
        "remove notifications from the bar",
        "clear the reminder notifications",
        "close the calendar popup",
        "clear or mute notifications",
    ];

    fn asks_for(notice: Notice, requests: &[&str]) {
        let wrong: Vec<_> = requests
            .iter()
            .map(|request| (request, whole(request)))
            .filter(|(_, got)| *got != Some(vec![notice.action()]))
            .collect();
        assert!(wrong.is_empty(), "{notice:?}: {wrong:#?}");
    }

    #[test]
    fn every_notification_is_cleared() {
        asks_for(All, CLEARED);
    }

    #[test]
    fn the_last_notification_is_dismissed() {
        asks_for(Last, DISMISSED);
    }

    #[test]
    fn the_notifications_from_before_are_shown() {
        asks_for(Earlier, SHOWN);
    }

    #[test]
    fn the_history_is_not_deleted() {
        asks_for(
            Forget,
            &[
                "delete the notification history",
                "clear the notification history",
                "clear my notification log",
                "wipe the notification history",
            ],
        );
        // Nothing else of the list is done behind a refusal.
        assert_eq!(whole("clear the notification history and lock the screen"), Some(vec![Forget.action()]));
    }

    #[test]
    fn other_requests_are_left_to_the_model() {
        let taken: Vec<_> = OTHERS.iter().filter_map(|request| sort(request).map(|sorted| (request, sorted))).collect();
        assert!(taken.is_empty(), "{taken:#?}");
    }

    #[test]
    fn a_part_of_a_list_is_taken_out_of_it() {
        let (all, last, earlier) = (All.action(), Last.action(), Earlier.action());
        let silent = Action::Cmd {
            argv: Switch::DoNotDisturb.spelled(true),
        };
        for (request, before, after, rest) in [
            ("clear notifications and turn on do not disturb", vec![&all], vec![], Some("turn on do not disturb")),
            ("turn on do not disturb and clear notifications", vec![], vec![&all], Some("turn on do not disturb")),
            ("dismiss this and lock the screen", vec![&last], vec![], Some("lock the screen")),
            ("clear the notifications, hide the bar and mute", vec![&all], vec![], Some("hide the bar and mute")),
            ("clear the reminders and notifications", vec![], vec![&all], Some("clear the reminders")),
            ("clear notifications and reminders", vec![&all], vec![], Some("clear reminders")),
            ("show my notifications and turn the volume up", vec![&earlier], vec![], Some("turn the volume up")),
            ("clear and dismiss the notifications", vec![&all], vec![], None),
            ("clear the popups and the notifications", vec![&all], vec![], None),
            ("clear the clipboard and notifications", vec![], vec![&all], Some("clear the clipboard")),
            // Two verbs for the same notifications.
            ("clear and mute notifications", vec![&all], vec![], Some("mute notifications")),
            ("clear and turn off notifications", vec![&all], vec![], Some("turn off notifications")),
            ("mute and clear notifications", vec![&silent, &all], vec![], None),
            ("turn off and clear notifications", vec![&silent, &all], vec![], None),
            ("clear notifications and mute them", vec![&all, &silent], vec![], None),
            ("clear notifications and turn them off", vec![&all, &silent], vec![], None),
            ("mute, clear notifications", vec![], vec![&all], Some("mute")),
            ("close all windows and notifications", vec![], vec![&all], Some("close all windows")),
            // A timer with no text of its own.
            (
                "set a timer for 10 minutes and clear my notifications",
                vec![],
                vec![&all],
                Some("set a timer for 10 minutes"),
            ),
            ("clear notifications and mute", vec![&all], vec![], Some("mute")),
            // "At login" behind the first part is about that part.
            ("start slack at login and clear notifications", vec![], vec![&all], Some("start slack at login")),
            ("lock after 10 minutes and clear notifications", vec![], vec![&all], Some("lock after 10 minutes")),
            ("clear notifications and don't disturb me", vec![&all], vec![], Some("don't disturb me")),
        ] {
            let sorted = sort(request).unwrap_or_else(|| panic!("{request}"));
            assert_eq!(sorted.before.iter().collect::<Vec<_>>(), before, "{request}");
            assert_eq!(sorted.after.iter().collect::<Vec<_>>(), after, "{request}");
            assert_eq!(sorted.rest.as_deref(), rest, "{request}");
            assert_eq!(sorted.waits, None, "{request}");
        }
    }

    #[test]
    fn what_has_to_wait_is_not_done_now() {
        for (request, rest) in [
            ("at login start firefox and clear notifications", "at login start firefox"),
            ("after 10 minutes lock the screen and clear notifications", "after 10 minutes lock the screen"),
            ("when i log in open slack and clear notifications", "when i log in open slack"),
            ("tonight turn on night light and clear notifications", "tonight turn on night light"),
        ] {
            let sorted = sort(request).unwrap_or_else(|| panic!("{request}"));
            assert!(sorted.before.is_empty() && sorted.after.is_empty(), "{request}");
            assert_eq!(sorted.waits.as_deref(), Some("clear notifications"), "{request}");
            assert_eq!(sorted.rest.as_deref(), Some(rest), "{request}");
            assert_eq!(whole(request), None, "{request}");
        }
    }

    #[test]
    fn some_of_them_are_refused() {
        asks_for(
            Notice::Some,
            &[
                "clear the notifications from slack",
                "clear notifications from slack",
                "dismiss the slack notification",
                "clear all slack notifications",
                "remove discord notifications",
                "delete notifications from firefox",
                "get rid of the slack notifications",
                "delete old notifications",
                "delete all but the last notification",
                "clear the slack notifications and lock the screen",
            ],
        );
    }

    #[test]
    fn show_notifications_goes_by_do_not_disturb() {
        use crate::system::fake::FakeSystem;
        let now = |state: &str| {
            let sys = FakeSystem::default();
            sys.reply("omarchy-shell notifications isDnd", state);
            sys
        };
        let silent = Action::Cmd {
            argv: Switch::DoNotDisturb.spelled(false),
        };
        let read = |request: &str, state: &str| settled(request, whole(request).unwrap(), &now(state));
        for request in ["show notifications", "show me notifications", "display notifications", "i want to show notifications"] {
            assert_eq!(read(request, "on"), vec![silent.clone()], "{request}");
            assert_eq!(read(request, "off"), vec![Earlier.action()], "{request}");
        }
        for request in [
            "show my notifications",
            "show the last notifications",
            "see notifications",
            "open notifications",
            "what did i miss",
        ] {
            assert_eq!(read(request, "on"), vec![Earlier.action()], "{request}");
        }
        // A list that says both is done as it says.
        let both = vec![silent, Earlier.action()];
        assert_eq!(settled("turn off do not disturb and show notifications", both.clone(), &now("on")), both);
    }

    #[test]
    fn a_shell_without_the_command_is_told_from_one_with_it() {
        let paths = temp_paths();
        // No code to read, so the shell answers for itself.
        assert!(is_here("dismissAll", &paths));
        let plugin = paths.shells[0].join("plugins/notifications");
        std::fs::create_dir_all(&plugin).unwrap();
        std::fs::write(plugin.join("Service.qml"), "IpcHandler { function dismissAll(): string { return \"ok\" } }").unwrap();
        assert!(is_here("dismissAll", &paths));
        assert!(!is_here("showHistory", &paths));
    }

    #[test]
    fn naming_the_mode_turns_it_on() {
        let sys = crate::system::fake::FakeSystem::default();
        let flips = || {
            vec![Action::Cmd {
                argv: Switch::DoNotDisturb.toggle(),
            }]
        };
        let on = vec![Action::Cmd {
            argv: Switch::DoNotDisturb.spelled(true),
        }];
        assert_eq!(settled("put do not disturb and mute the mic", flips(), &sys), on);
        assert_eq!(settled("toggle do not disturb", flips(), &sys), flips());
        assert_eq!(settled("do not disturb off", flips(), &sys), flips());
    }
}

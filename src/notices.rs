//! Notifications: clear them, dismiss the last one, show the ones before.
//!
//! Omarchy has had commands for these since 4.0, and the model was never
//! taught them. Asked to clear the notifications it offered to clear every
//! reminder. So the words of the request are read here, before the model sees
//! it, and a part of a list that is about notifications is taken out of it.
//!
//! Every word has to be known. "Clear the notifications from Slack" asks for
//! something else than all of them, and goes to the model. "Hide
//! notifications" turns on do not disturb, as the model was taught, and
//! "hide this notification" is about the one on screen.

use crate::action::Action;
use crate::request::{greeting, is_slip, parts};
use crate::switch::plain;
use crate::system::{words, Paths};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    All,
    Last,
    /// Omarchy puts the last few back on screen.
    Earlier,
    /// Nothing deletes what Omarchy keeps of them.
    Forget,
}

use Notice::*;

const KEPT: &str = "Makase cannot delete the notification history. It can clear the ones on screen. For that, type: clear notifications";

impl Notice {
    fn action(self) -> Action {
        let method = match self {
            All => "dismissAll",
            Last => "dismissOne",
            Earlier => "showHistory",
            Forget => return Action::Handoff { reason: KEPT.into() },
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
/// "Get rid of it", "throw it away", "take it down".
const MOVES: &[&str] = &["get", "take", "throw", "put", "make", "push", "have"];
const AWAY: &[&str] = &["rid", "away", "down", "disappear", "vanish", "gone", "off"];
const SHOW: &[&str] = &[
    "show", "see", "view", "open", "display", "list", "check", "read", "reread", "review", "find", "look", "pull", "replay", "recall", "reopen", "reshow", "revisit", "browse",
];
/// "Bring the notifications back" turns do not disturb off.
const AGAIN: &[&str] = &["bring", "restore", "again", "back", "undismiss", "recover"];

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
        .replace(" right-hand ", " right ");
    text.split_whitespace().map(String::from).collect()
}

/// What one part of a request wants with the notifications.
pub fn read(part: &str) -> Option<Notice> {
    let said = said(part);
    if said.is_empty() || exact(&said, NOT) {
        return None;
    }
    asks(&said).or_else(|| dismisses(&said)).or_else(|| clears(&said)).or_else(|| shows(&said))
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
    // "Are notifications on" and "do I get notifications" ask how it is set.
    let set = match said[0].as_str() {
        "i" => !exact(said, &["miss", "missed"]),
        "do" => !exact(said, &["have"]),
        "are" | "is" => !exact(said, &["there", "any"]) || exact(&said[1..], &["on"]) && !exact(said, &["screen", "corner"]),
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

fn clears(said: &[String]) -> Option<Notice> {
    let has = |list: &[&str]| exact(said, list);
    let moved = has(MOVES) && has(AWAY) || has(&["out"]) && has(&["way"]) && has(MOVES);
    let goes = has(&["go"]) && has(&["away"]);
    let turned = has(&["turn", "switch", "shut"]) && has(&["off"]);
    let clear = any(said, CLEAR) || moved || goes;
    let soft = any(said, SOFT) || turned;
    if !clear && !soft {
        return None;
    }
    let corner = has(&["corner"]) || has(&["top"]) && has(&["right"]);
    let many = said.iter().any(|word| names(word) == Some(true)) || corner && has(LOOSE_MANY);
    let one = said.iter().any(|word| names(word) == Some(false)) || corner && has(LOOSE_ONE);
    if !many && !one {
        return None;
    }
    let known = |word: &String| {
        let exact = [EVERY, POINTS, PLACES, SMALL, IDLE, PLACE_KEPT].iter().any(|list| list.contains(&word.as_str()));
        let verb = moved && (MOVES.contains(&word.as_str()) || AWAY.contains(&word.as_str()) || ["way", "my"].contains(&word.as_str()))
            || goes && ["go", "away"].contains(&word.as_str())
            || turned && ["turn", "switch", "shut", "off"].contains(&word.as_str());
        let loose = corner && (LOOSE_ONE.contains(&word.as_str()) || LOOSE_MANY.contains(&word.as_str()));
        exact || verb || loose || ["away", "off"].contains(&word.as_str()) || is(word, CLEAR) || is(word, SOFT) || names(word).is_some()
    };
    if !said.iter().all(known) {
        return None;
    }
    // "Turn off the alerts on my screen" is do not disturb.
    let points = has(POINTS);
    if !clear && !(points || !turned && (corner || has(&["screen"]) || !many && has(&["the", "a"]))) {
        return None;
    }
    if has(&["history", "log", "logs"]) {
        return Some(Forget);
    }
    // "The notification center" is all there are.
    Some(if many || has(EVERY) || has(&["these", "those"]) || has(PLACE_KEPT) { All } else { Last })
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
            "these", "have",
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
    let shown = any(said, SHOW);
    // "Show notifications again" turns do not disturb off.
    let pointed = past || kept || one && has(&["that", "this", "the"]) || has(&["that", "those"]);
    let mine = said.iter().find(|word| !IDLE.contains(&word.as_str())).is_some_and(|word| word == "my");
    (if again { pointed } else { shown || past || kept || mine }).then_some(Earlier)
}

/// A part that holds the user's own text, or that says what a key does. What
/// is listed behind it belongs to it.
fn goes_on(part: &str) -> bool {
    let said = plain(part);
    let has = |list: &[&str]| exact(&said, list);
    let chord = said.iter().any(|word| {
        ["super", "ctrl", "alt", "shift", "win", "meta"]
            .iter()
            .any(|key| word.split(['+', '-']).next() == Some(key))
    });
    chord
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
            "when",
            "whenever",
            "write",
            "type",
        ])
        || has(&["every"]) && has(&["hour", "minute", "day", "morning", "evening", "night", "week", "time"])
        || has(&["reminder", "timer", "alarm"]) && part.contains(|c: char| c.is_ascii_digit())
}

/// A part that is a name and no more takes the verb of the one before it, as
/// in "clear the reminders and notifications".
fn with_verb(part: &str, verb: Option<&str>) -> String {
    const NAMES: &[&str] = &["the", "my", "all", "any", "reminder", "reminders", "timers", "alarms"];
    let bare = plain(part)
        .iter()
        .all(|word| NAMES.contains(&word.as_str()) || ONE.contains(&word.as_str()) || MANY.contains(&word.as_str()));
    match verb {
        Some(verb) if bare => format!("{verb} {part}"),
        _ => part.to_string(),
    }
}

/// A request with its parts about notifications taken out.
#[derive(Debug, PartialEq)]
pub struct Sorted {
    /// What they come to, before the rest and after it.
    pub before: Vec<Action>,
    pub after: Vec<Action>,
    /// What is left for the model.
    pub rest: Option<String>,
}

/// `None` when no part is about notifications.
pub fn sort(request: &str) -> Option<Sorted> {
    if !crate::fast::enabled() {
        return None;
    }
    let request = request.splitn(greeting(request) + 1, ' ').last().unwrap_or(request);
    let listed = parts(request);
    let mut sorted = Sorted {
        before: Vec::new(),
        after: Vec::new(),
        rest: None,
    };
    let mut rest: Vec<String> = Vec::new();
    let mut verb: Option<String> = None;
    let mut held = false;
    let only_verbs = |part: &String| plain(part).iter().all(|word| is(word, CLEAR) || IDLE.contains(&word.as_str()));
    for (at, part) in listed.iter().enumerate() {
        // "Clear and dismiss the notifications" says it twice.
        if only_verbs(part) && listed.get(at + 1).is_some_and(|next| read(next).is_some()) {
            continue;
        }
        let part = with_verb(part, verb.as_deref());
        let first = plain(&part).into_iter().find(|word| !IDLE.contains(&word.as_str())).unwrap_or_default();
        if is(&first, CLEAR) || first == "show" {
            verb = Some(first);
        }
        held |= goes_on(&part);
        match read(&part).filter(|_| !held) {
            Some(notice) => {
                let side = if rest.is_empty() { &mut sorted.before } else { &mut sorted.after };
                if !side.contains(&notice.action()) {
                    side.push(notice.action());
                }
            }
            None => rest.push(part),
        }
    }
    if sorted.before.is_empty() && sorted.after.is_empty() {
        return None;
    }
    // What was asked for cannot be done, and the rest does not hide that.
    let refused = |actions: &[Action]| actions.iter().find(|action| matches!(action, Action::Handoff { .. })).cloned();
    if let Some(why) = refused(&sorted.before).or_else(|| refused(&sorted.after)) {
        return Some(Sorted {
            before: vec![why],
            after: Vec::new(),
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
    let Sorted { before, after, rest: None } = sort(request)? else { return None };
    Some([before, after].concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::temp_paths;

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
        "clear the notifications from slack",
        "dismiss the slack notification",
        "delete all but the last notification",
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
        ] {
            let sorted = sort(request).unwrap_or_else(|| panic!("{request}"));
            assert_eq!(sorted.before.iter().collect::<Vec<_>>(), before, "{request}");
            assert_eq!(sorted.after.iter().collect::<Vec<_>>(), after, "{request}");
            assert_eq!(sorted.rest.as_deref(), rest, "{request}");
        }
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
}

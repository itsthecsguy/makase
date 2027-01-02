//! Things that are on or off, where Omarchy only has a command that flips them.
//!
//! The model writes that command, which turns the night light off as often as
//! on. The request's own words say which way it goes, and the desktop says
//! how it is now. When it is that way already, nothing runs.

use crate::request::parts;
use crate::system::{words, System};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    /// For these two, on means muted.
    Microphone,
    Speakers,
    NightLight,
    DoNotDisturb,
    Screensaver,
    /// The entry in the system menu.
    Suspend,
    Bar,
    Gaps,
    Square,
}

use Switch::*;

/// Names for do not disturb itself, and not for the notifications.
const QUIET: &[&str] = &["disturb", "dnd", "silencing"];

/// How a switch is spoken of. Each pair is for on and for off.
struct Words {
    /// The Omarchy command, which only knows how to flip it.
    toggle: &'static str,
    /// The command in a plan. These are Makase's own words, not a command of
    /// Omarchy, so that a plan holds what the user asked for and the state is
    /// read again when they press Enter.
    spelled: [&'static str; 2],
    doing: [&'static str; 2],
    being: [&'static str; 2],
    unread: &'static str,
}

impl Switch {
    pub const ALL: [Switch; 9] = [Microphone, Speakers, NightLight, DoNotDisturb, Screensaver, Suspend, Bar, Gaps, Square];

    fn words(self) -> Words {
        let (toggle, spelled, doing, being, unread) = match self {
            Microphone => (
                "audio input mute",
                ["audio input muted on", "audio input muted off"],
                ["Mute the microphone", "Unmute the microphone"],
                ["The microphone is muted", "The microphone is on"],
                "Mute or unmute the microphone",
            ),
            Speakers => (
                "audio output volume mute-toggle",
                ["audio output muted on", "audio output muted off"],
                ["Mute the sound", "Unmute the sound"],
                ["The sound is muted", "The sound is on"],
                "Mute or unmute the sound",
            ),
            NightLight => (
                "toggle nightlight",
                ["toggle nightlight on", "toggle nightlight off"],
                ["Turn on the night light", "Turn off the night light"],
                ["The night light is on", "The night light is off"],
                "Turn the night light on or off",
            ),
            DoNotDisturb => (
                "toggle notification silencing",
                ["toggle notification silencing on", "toggle notification silencing off"],
                ["Turn on do not disturb", "Turn off do not disturb"],
                ["Do not disturb is on", "Do not disturb is off"],
                "Turn do not disturb on or off",
            ),
            Screensaver => (
                "toggle screensaver",
                ["toggle screensaver on", "toggle screensaver off"],
                ["Turn on the screensaver", "Turn off the screensaver"],
                ["The screensaver is on", "The screensaver is off"],
                "Turn the screensaver on or off",
            ),
            Suspend => (
                "toggle suspend",
                ["toggle suspend on", "toggle suspend off"],
                ["Show Suspend in the system menu", "Hide Suspend from the system menu"],
                ["Suspend is in the system menu", "Suspend is not in the system menu"],
                "Show or hide Suspend in the system menu",
            ),
            Bar => (
                "toggle bar",
                ["toggle bar shown", "toggle bar hidden"],
                ["Show the bar", "Hide the bar"],
                ["The bar is showing", "The bar is hidden"],
                "Show or hide the bar",
            ),
            Gaps => (
                "hyprland window gaps toggle",
                ["hyprland window gaps on", "hyprland window gaps off"],
                ["Turn on window gaps", "Turn off window gaps"],
                ["Window gaps are on", "Window gaps are off"],
                "Turn window gaps on or off",
            ),
            Square => (
                "hyprland window single square aspect toggle",
                ["hyprland window single square aspect on", "hyprland window single square aspect off"],
                ["Make a window on its own square", "Let a window on its own fill the screen"],
                ["A window on its own is square", "A window on its own fills the screen"],
                "Turn the square shape for a window on its own on or off",
            ),
        };
        Words {
            toggle,
            spelled,
            doing,
            being,
            unread,
        }
    }

    pub fn toggle(self) -> Vec<String> {
        self.words().toggle.split(' ').map(String::from).collect()
    }

    pub fn spelled(self, on: bool) -> Vec<String> {
        self.words().spelled[usize::from(!on)].split(' ').map(String::from).collect()
    }

    /// `Turn on the night light`.
    pub fn doing(self, on: bool) -> &'static str {
        self.words().doing[usize::from(!on)]
    }

    /// `The night light is on`.
    pub fn being(self, on: bool) -> &'static str {
        self.words().being[usize::from(!on)]
    }

    /// For a plan where the state could not be read.
    pub fn unread(self) -> &'static str {
        self.words().unread
    }

    /// Whether it is on now. `None` when the desktop does not say.
    pub fn is_on(self, sys: &dyn System) -> Option<bool> {
        let read = |program: &str, args: &[&str]| sys.ask(program, &words(args)).ok().filter(|out| out.ok).map(|out| out.stdout);
        match self {
            // With no microphone wpctl prints an error and still ends well.
            Microphone => read("wpctl", &["get-volume", "@DEFAULT_AUDIO_SOURCE@"])
                .filter(|text| text.starts_with("Volume:"))
                .map(|text| text.contains("MUTED")),
            // The output Omarchy's own mute key acts on.
            Speakers => {
                let sink = read("omarchy", &["audio", "output", "sink"])?;
                let sink = sink.trim();
                if sink.is_empty() || sink.starts_with('-') || sink.contains(char::is_whitespace) {
                    return None;
                }
                match read("env", &["LC_ALL=C", "pactl", "get-sink-mute", sink])?.trim() {
                    "Mute: yes" => Some(true),
                    "Mute: no" => Some(false),
                    _ => None,
                }
            }
            NightLight => serde_json::from_str::<serde_json::Value>(&read("omarchy", &["toggle", "nightlight", "--status"])?).ok()?["enabled"].as_bool(),
            DoNotDisturb => match read("omarchy-shell", &["notifications", "isDnd"])?.trim() {
                "on" => Some(true),
                "off" => Some(false),
                _ => None,
            },
            // Each of these is a flag for the thing being off.
            Screensaver => flag(sys, &["toggle", "enabled", "screensaver-off"]).map(|off| !off),
            Suspend => flag(sys, &["toggle", "enabled", "suspend-off"]).map(|off| !off),
            Bar => flag(sys, &["toggle", "enabled", "bar-off"]).map(|off| !off),
            Gaps => flag(sys, &["hyprland", "toggle", "enabled", "window-no-gaps"]).map(|off| !off),
            Square => flag(sys, &["hyprland", "toggle", "enabled", "single-window-aspect-ratio"]),
        }
    }

    /// Words that say a part of a request is about this.
    fn named(self) -> &'static [&'static str] {
        match self {
            Microphone => &["mic", "microphone", "mics", "microphones", "input"],
            Speakers => &["sound", "sounds", "audio", "speaker", "speakers", "volume", "headphones"],
            NightLight => &["night", "nightlight", "night-light", "warm", "warmer", "blue", "orange", "yellow", "yellowish", "eyes"],
            DoNotDisturb => &["disturb", "dnd", "notification", "notifications", "silencing", "alerts", "popups"],
            Screensaver => &["screensaver", "screensavers", "saver"],
            Suspend => &["suspend", "sleep"],
            Bar => &["bar", "topbar", "waybar", "panel"],
            Gaps => &["gap", "gaps", "spacing", "space", "spaces"],
            Square => &["square", "aspect", "squared"],
        }
    }

    /// Which way the request wants it. `None` when it asks for the other way
    /// than it is now, or does not say.
    pub fn wanted(self, text: &str) -> Option<bool> {
        if matches!(self, Microphone | Speakers) {
            return wants_muted(self, text);
        }
        let said: Vec<Vec<String>> = parts(text).iter().map(|part| plain(part)).collect();
        // The "on" of "turn it off and on" is about what was named before it.
        let bare = |part: &[String]| part.iter().all(|word| ["on", "off", "back", "again", "then", "turn", "it"].contains(&word.as_str()));
        let mut naming = false;
        let mut about: Vec<&Vec<String>> = Vec::new();
        for part in &said {
            naming = has(part, self.named()) || naming && bare(part);
            if naming {
                about.push(part);
            }
        }
        if about.is_empty() && said.len() == 1 {
            about.extend(&said);
        }
        let way = |part: &Vec<String>| {
            let order = without_when(part);
            // In "when dnd is not needed turn it off" the name is in the words
            // left out, and "off" on its own would be for the notifications.
            let first = match self {
                DoNotDisturb if !has(order, self.named()) => (has(order, &["it"]) && has(part, QUIET)).then(|| direction(order)).flatten(),
                _ => self.way(order),
            };
            first.or_else(|| self.way(part))
        };
        let mut ways = about.into_iter().filter_map(way);
        let first = ways.next()?;
        // "off, then on again" says both.
        ways.all(|way| way == first).then_some(first)
    }

    fn way(self, part: &[String]) -> Option<bool> {
        if self == NightLight && !has(part, &["night", "nightlight", "night-light"]) {
            let colder =
                has(part, &["normal", "cooler", "bluer", "colder", "whiter"]) || has(part, &["less", "no", "too"]) && has(part, &["orange", "yellow", "yellowish", "warm"]);
            let warmer = has(part, &["warm", "warmer", "eyes"]) || has(part, &["less", "no", "reduce", "filter", "cut"]) && has(part, &["blue"]);
            if colder || warmer {
                return Some(!colder);
            }
        }
        // The name alone asks for it. Who wants to hear again says "off".
        let is_name = |word: &String| ["do", "not", "don't", "dont", "disturb", "dnd", "mode", "please", "now", "me", "quiet"].contains(&word.as_str());
        if self == DoNotDisturb && (wants_quiet(part) || has(part, QUIET) && part.iter().all(is_name)) {
            return Some(true);
        }
        if has(part, &["toggle", "flip", "is", "are", "why", "keeps"]) {
            return None;
        }
        if self == DoNotDisturb {
            // The name has a "not" in it, which negates nothing. In "notifications
            // disturb me, turn them off" it is no name.
            let negated = |at: usize| part[at] == "disturb" && at.checked_sub(1).is_some_and(|at| ["not", "don't", "dont"].contains(&part[at].as_str()));
            let is_name = has(part, &["dnd", "silencing"]) || (0..part.len()).any(negated);
            let alerts = ["notification", "notifications", "alert", "alerts", "popup", "popups"];
            let tells = !is_name && part.windows(2).any(|pair| alerts.contains(&pair[0].as_str()) && pair[1] == "disturb");
            let named = has(part, QUIET) && !tells;
            let rest: Vec<String> = match part.iter().position(|word| word == "disturb") {
                Some(at) if at >= 2 && part[at - 1] == "not" => [&part[..at - 2], &part[at..]].concat(),
                // "Turn off don't disturb".
                Some(at) if at >= 1 && ["don't", "dont"].contains(&part[at - 1].as_str()) && is_order(part) => [&part[..at - 1], &part[at..]].concat(),
                _ => part.to_vec(),
            };
            if named {
                return direction(&rest);
            }
            let hushed = |word: &String| ["mut", "silenc", "silent", "paus", "block", "quiet", "snooz"].iter().any(|start| word.starts_with(start));
            if rest.iter().any(hushed) {
                return Some(!has(&rest, NOT));
            }
            // Notifications off is do not disturb on.
            return if has(&rest, &["resume", "unmute", "allow"]) {
                Some(false)
            } else {
                direction(&rest).map(|on| !on)
            };
        }
        direction(part)
    }
}

/// What a flag of Omarchy says. The command prints nothing and answers with
/// how it ends, so anything it does print is a complaint.
pub fn flag(sys: &dyn System, args: &[&str]) -> Option<bool> {
    let out = sys.ask("omarchy", &words(args)).ok()?;
    let silent = out.stdout.trim().is_empty() && out.stderr.trim().is_empty();
    silent.then_some(out.ok)
}

/// What `argv` turns on or off, if it is one of Makase's own words for that.
pub fn of(argv: &[String]) -> Option<(Switch, bool)> {
    Switch::ALL
        .iter()
        .flat_map(|switch| [(*switch, true), (*switch, false)])
        .find(|(switch, on)| switch.spelled(*on) == argv)
}

/// The words of one part of a request, in lower case and without their marks.
pub fn plain(part: &str) -> Vec<String> {
    let edge = |c: char| !c.is_alphanumeric();
    part.to_lowercase()
        .replace('\u{2019}', "'")
        .split(' ')
        .map(|word| word.trim_matches(edge).to_string())
        .collect()
}

/// Whether a part starts with "don't disturb me" or "don't let people disturb
/// me". That asks for do not disturb, whatever is off or on in the words that
/// say when.
fn wants_quiet(part: &[String]) -> bool {
    // "Don't let dnd block people who disturb me" asks for the opposite.
    const WHO: &[&str] = &[
        "any",
        "my",
        "the",
        "to",
        "anything",
        "anyone",
        "anybody",
        "people",
        "notification",
        "notifications",
        "alert",
        "alerts",
        "popups",
        "app",
        "apps",
        "messages",
        "emails",
        "calls",
    ];
    let said: Vec<&str> = part.iter().map(String::as_str).skip_while(|word| ["please", "just", "ok", "hey"].contains(word)).collect();
    let starts = |said: &[&str]| match said {
        ["don't" | "dont" | "never", "disturb", "me" | "us", rest @ ..] | ["do", "not", "disturb", "me" | "us", rest @ ..] | ["don't" | "dont" | "never", "disturb", rest @ ..] => {
            is_when(rest)
        }
        ["don't" | "dont" | "never", "let" | "allow", rest @ ..] | ["i", "don't" | "dont", "want", rest @ ..] => {
            let at = rest.iter().position(|word| *word == "disturb").unwrap_or(0);
            let known = rest[..at].iter().all(|word| WHO.contains(word)) && rest[..at].iter().any(|word| *word != "to");
            known && matches!(&rest[at + 1..], ["me" | "us", rest @ ..] if is_when(rest))
        }
        _ => false,
    };
    // "When I'm working don't disturb me".
    let first = matches!(said[..], ["when" | "while" | "if", "i" | "i'm" | "im", ..]);
    starts(&said) || first && (2..said.len()).any(|at| said[at..].contains(&"me") && starts(&said[at..]))
}

/// Whether the words behind "do not disturb me" only say when or why. In
/// "do not disturb me should be off" it is the name of the switch, and then
/// they say which way that goes.
fn is_when(rest: &[&str]) -> bool {
    const FILLS: &[&str] = &["now", "again", "today", "tonight", "tomorrow", "please", "anymore"];
    const WHEN: &[&str] = &[
        "when", "whenever", "while", "until", "till", "unless", "if", "because", "for", "on", "at", "in", "during", "after", "before", "from",
    ];
    const ORDERS: &[&str] = &["turn", "turned", "switch", "switched", "shut", "disable", "stop", "longer"];
    let after = rest.iter().position(|word| !FILLS.contains(word)).unwrap_or(rest.len());
    let busy = matches!(rest[after..], ["i'm" | "im", "in" | "at" | "on" | "busy" | "working" | "asleep" | "sleeping", ..]);
    let when = after == rest.len() || busy || WHEN.contains(&rest[after]);
    // "Until I turn it off" is no order, and "at night turn it off" is one.
    let someone = |at: usize| at > 0 && ["i", "i'll", "you", "we", "they", "it", "to", "can", "say"].contains(&rest[at - 1]);
    let order = (0..rest.len()).any(|at| ORDERS.contains(&rest[at]) && !someone(at)) || rest.windows(2).any(|two| two == ["be", "off"]);
    when && !order
}

/// A part of a request without the words that say when or why, if the only
/// "not" is in those. "Hide the bar when not in use" asks to hide it. Both
/// halves have to be of a known shape. Anything else is read whole, because
/// dropping the wrong "not" does the opposite of the request.
pub fn without_when(part: &[String]) -> &[String] {
    const WHEN: &[&str] = &["when", "whenever", "while", "if", "unless", "until", "because", "since", "so"];
    let mut whens = (0..part.len()).filter(|at| WHEN.contains(&part[*at].as_str()));
    let (Some(when), None) = (whens.next(), whens.next()) else { return part };
    let (head, tail) = (&part[..when], &part[when + 1..]);
    if is_order(head) && is_reason(tail) {
        return head;
    }
    // "When not in use hide the bar", and "I don't need the bar so hide it".
    let leads = head.iter().all(|word| ["from", "now", "on", "only", "please"].contains(&word.as_str()));
    let verb = tail.iter().position(|word| VERBS.contains(&word.as_str())).unwrap_or(tail.len());
    let (reason, order) = match part[when].as_str() {
        "so" => (head, tail),
        _ if leads => tail.split_at(verb),
        _ => return part,
    };
    // "If you don't always hide it" and "when it's not ok to hide it" are
    // about the hiding.
    let own = |at: usize| {
        let apart = at > 0 && reason[at] == "not" && reason[at - 1] == "do";
        (apart || ["don't", "dont", "never"].contains(&reason[at].as_str()))
            && !reason.get(at + 1).is_some_and(|next| ["need", "use", "mind", "have", "want"].contains(&next.as_str()))
    };
    let apart = !has(reason, &["to"]) && !reason.last().is_some_and(|last| NEGATES.contains(&last.as_str())) && !(0..reason.len()).any(own);
    if apart && is_order(order) && is_reason(reason) {
        order
    } else {
        part
    }
}

/// Verbs an order starts with.
const VERBS: &[&str] = &[
    "turn", "switch", "hide", "show", "keep", "enable", "disable", "mute", "unmute", "silence", "pause", "block", "remove", "get",
];

/// Whether words are one order and nothing else. Every word has to be known,
/// so "you hide the bar", "turn off auto hide" and "stop hiding it" are not.
fn is_order(words: &[String]) -> bool {
    const STARTS: &[&str] = &["make", "set", "let", "have", "auto", "automatically", "always", "can", "could", "would", "don't", "dont"];
    const SMALL: &[&str] = &[
        "please", "just", "you", "i", "i'd", "want", "like", "to", "should", "be", "the", "my", "this", "me", "it", "all", "of", "on", "off", "rid", "back", "again", "dock",
        "light", "screen", "window", "top", "mode", "do", "not", "hidden",
    ];
    let is = |word: &String, list: &[&str]| list.contains(&word.as_str());
    let known = |word: &String| is(word, VERBS) || is(word, STARTS) || is(word, SMALL) || Switch::ALL.iter().any(|switch| is(word, switch.named()));
    let Some(first) = words.iter().find(|word| !is(word, &["please", "just"])) else {
        return false;
    };
    let asks = is(first, VERBS) || is(first, STARTS) || is(first, &["i", "i'd"]) && has(words, &["want", "like"]) || !is(first, &["i", "i'd", "you"]) && has(words, &["should"]);
    asks && words.iter().all(known) && words.iter().filter(|word| is(word, VERBS)).count() == 1
}

/// Whether words only say when or why, with one "not" in them. That stands
/// first, or right behind "it's" or "I".
fn is_reason(words: &[String]) -> bool {
    const IS: &[&str] = &["is", "are", "am", "i'm", "im", "it's", "its", "that's", "there's", "they're", "we're"];
    // Someone does something, or another sentence starts.
    let other = |word: &String| VERBS.contains(&word.as_str()) || ["i", "i'm", "you", "but", "that", "why"].contains(&word.as_str());
    let no = |word: &String| NEGATES.contains(&word.as_str()) || word.ends_with("n't");
    let Some(not) = words.iter().position(no) else { return false };
    let placed = match &words[..not] {
        [] => has(&words[..1], &["not", "no"]),
        [.., last] if IS.contains(&last.as_str()) => has(&words[not..=not], &["not", "no"]),
        [who] => ["i", "you", "we", "they", "it"].contains(&who.as_str()) && has(&words[not..=not], &["don't", "dont", "never"]),
        [_, does] => ["do", "does"].contains(&does.as_str()),
        _ => false,
    };
    placed && !words[not + 1..].iter().any(no) && !words[1..].iter().any(other) && !words.iter().any(|word| word.contains("hid"))
}

pub fn has(part: &[String], list: &[&str]) -> bool {
    part.iter().any(|word| list.contains(&word.as_str()))
}

pub fn turned(part: &[String], way: &str) -> bool {
    let verb = |word: &String| ["turn", "switch", "turning", "switching", "shut"].contains(&word.as_str());
    part.iter().position(verb).is_some_and(|at| part[at + 1..].iter().any(|word| word == way))
}

pub const NOT: &[&str] = &["stop", "never", "don't", "dont", "not", "no", "without", "disable"];

/// Words that make the opposite of what stands around them.
const NEGATES: &[&str] = &["stop", "never", "don't", "dont", "not", "no", "without"];

/// Whether a part of a request says on or off.
pub fn direction(part: &[String]) -> Option<bool> {
    let any = |starts: &[&str]| part.iter().any(|word| starts.iter().any(|start| word.starts_with(start)));
    let negated = has(part, NEGATES);
    let on = any(&["show", "enabl", "activat", "bring", "restor", "reveal", "display"]);
    let off = any(&["hid", "disabl", "deactivat", "remov", "delet", "kill"]) || has(part, &["rid", "lose", "close"]);
    let way = match (on, off) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        (true, true) => return None,
        _ if turned(part, "off") => Some(false),
        _ if turned(part, "on") => Some(true),
        _ if has(part, &["off"]) => Some(false),
        _ if has(part, &["on", "back"]) => Some(true),
        _ => None,
    };
    match way {
        Some(way) => Some(way != negated),
        None => negated.then_some(false),
    }
}

/// Whether the request wants sound or a microphone muted.
fn wants_muted(switch: Switch, text: &str) -> Option<bool> {
    let said = parts(text);
    let mut ways = said
        .iter()
        .map(|part| plain(part))
        .filter(|part| has(part, Microphone.named()) == (switch == Microphone))
        .filter_map(|part| {
            let part = without_when(&part).to_vec();
            // "stop muting my mic" and "my mic is muted" are said when it is
            // muted. The plain key does the right thing there.
            if has(&part, &["toggle", "is", "why", "keeps"]) || has(&part, NOT) && !has(&part, &["disable"]) {
                return None;
            }
            let starts = |start: &str| part.iter().any(|word| word.starts_with(start));
            // "mute and turn on the night light" turns something else on.
            let about = switch == Microphone || has(&part, Speakers.named());
            if starts("unmut") || starts("unmmut") || starts("un-mut") || starts("unsilenc") || about && (has(&part, &["enable"]) || turned(&part, "on")) {
                Some(false)
            } else if starts("mut") || starts("silenc") || about && has(&part, &["disable", "quiet", "off", "kill", "cut"]) {
                Some(true)
            } else {
                None
            }
        });
    let first = ways.next()?;
    // "mute, then unmute" says both.
    ways.all(|way| way == first).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::FakeSystem;

    #[test]
    fn a_request_says_which_way() {
        for (switch, on, off, neither) in [
            (
                NightLight,
                &[
                    "turn on the night light",
                    "night light on",
                    "enable nightlight",
                    "make the screen warmer",
                    "easier on the eyes",
                    "less blue light",
                    "at night when it's dark turn on the night light",
                    "turn on the night light because it's not light outside",
                    "stop it if the night light turns off",
                    "i'm at home so you don't need to turn off the night light",
                    "the night light turns off when i open a window please stop that",
                ][..],
                &[
                    "turn off the night light",
                    "nightlight off",
                    "disable the night light",
                    "stop the night light",
                    "screen is too orange",
                    "make the screen less yellow",
                    "could you see if you can turn off the night light",
                    "i don't want it when the night light turns on",
                    "turn off the night light when it's not dark",
                ][..],
                &["night light", "toggle the night light", "turn the night light off and on"][..],
            ),
            (
                DoNotDisturb,
                &[
                    // The name alone asks for it.
                    "do not disturb",
                    "dnd",
                    "dnd please",
                    "turn on do not disturb",
                    "do not disturb on",
                    "dnd on",
                    "turn off notifications",
                    "mute notifications",
                    "silence notifications",
                    "stop notifications",
                    "no notifications",
                    "hide notifications",
                    "pause notifications",
                    "don't disturb me",
                    "Please don\u{2019}t disturb me",
                    "dont disturb",
                    "never disturb me",
                    "do not disturb me",
                    "don't let notifications disturb me",
                    "i don't want alerts to disturb me",
                    "stop disturbing me",
                    "turn on don't disturb",
                    // What is off behind that is something else.
                    "don't disturb me until i turn it off",
                    "don't disturb me while i'm off duty",
                    "don't disturb me when i'm off work",
                    "do not disturb me until i turn it off",
                    "never disturb me while music is playing",
                    "don't disturb me on weekends",
                    "don't disturb on",
                    "please don't let anything disturb me until i turn it off",
                    "when i'm working don't disturb me",
                    "turn on dnd so nobody can disturb me",
                    "from now on when i'm working turn off notifications",
                    "only when i work turn off notifications",
                    "if i'm not in a game turn on dnd",
                    "don't disturb me i'm in a meeting",
                    "do not disturb me until i can turn it off",
                    "don't let people disturb me tonight",
                    // "It" is do not disturb, named in the words about when.
                    "when dnd is not on keep it on",
                    "if dnd is not on turn it on",
                    "dnd is not working so turn it on again",
                    "notifications disturb me please switch them off",
                    "the alerts disturb me turn them off",
                    "turn on dnd so no notifications disturb me",
                ],
                &[
                    "turn off do not disturb",
                    "do not disturb off",
                    "disable dnd",
                    "turn notifications back on",
                    "stop silencing notifications",
                    "enable notifications",
                    "unmute notifications",
                    "show notifications again",
                    "stop do not disturb",
                    "i don't want do not disturb",
                    "i don't want do not disturb to disturb me",
                    "don't turn on do not disturb",
                    "turn off don't disturb",
                    "do not disturb me off",
                    "turn off dnd so people can disturb me",
                    "turn off do not disturb because i'm not busy",
                    "notifications don't disturb me so turn them on",
                    "make it so you don't automatically turn off notifications",
                    "when dnd is not needed turn it off",
                    "when dnd is no longer needed turn it off",
                    "dnd is not needed so turn it off",
                    "if dnd is not off turn it off",
                    "turn it off because dnd is not needed",
                    "i don't need dnd so turn it off",
                    // Here it is the name of the switch.
                    "do not disturb me should be off",
                    "do not disturb me needs to be off",
                    "do not disturb me can be turned off now",
                    "do not disturb me switch off",
                    "do not disturb me please turn it off",
                    "do not disturb me at night should be off",
                    "do not disturb me on weekends turn it off",
                    // Someone may disturb.
                    "i don't want dnd when my boss needs to disturb me",
                    "don't let dnd block people who need to disturb me",
                    "i don't want to miss notifications that should disturb me",
                    "don't let dnd stay on when people disturb me",
                    "turn it off when i'm not working",
                ],
                &[
                    "toggle do not disturb",
                    "do not disturb while i work",
                    // No telling what "it" is, and the bar is something else.
                    "when notifications are not needed turn it off",
                    "turn it on so notifications are not heard",
                    "turn on the bar when dnd is not on",
                    "the notifications disturb me",
                    "when i say so make sure don't disturb is off",
                    "don't disturb me is on please turn it off",
                    // These say who may, and the plain switch does the rest.
                    "make sure nobody disturbs me",
                    "let notifications disturb me again",
                ],
            ),
            (
                Screensaver,
                &["enable the screensaver", "turn the screensaver back on", "screensaver on"],
                &[
                    "disable the screensaver",
                    "no screensaver",
                    "stop the screensaver",
                    "never show the screensaver",
                    "get rid of the screensaver",
                    "i don't want a screensaver",
                ],
                &["screensaver", "toggle the screensaver"],
            ),
            (
                Bar,
                &[
                    "show the bar",
                    "bring back the bar",
                    "unhide the bar, show the bar",
                    "don't hide the bar",
                    "stop hiding the bar",
                    "turn the bar on",
                    "don't hide the bar when i'm in a game",
                    "when i'm in a game don't hide the bar",
                    "when i'm working don't ever hide the bar",
                    "if possible stop hiding the bar",
                    "if possible do not ever hide the bar",
                    "if possible do not automatically hide the bar",
                    "show the bar unless it's not needed",
                    // This is what is wrong, and no order to hide it.
                    "i don't like it when the bar hides",
                    "the bar hides when i open a window please stop that",
                    "make it so you don't automatically hide the bar",
                    "it'd be great if you don't go hiding the bar",
                    "you hide the bar when i'm not working",
                    "turn off auto hide for the bar when it's not in use",
                    "when it's not in use get rid of auto hide for the bar",
                ],
                &[
                    "hide the bar",
                    "remove the bar",
                    "turn off the bar",
                    "hide the bar on top",
                    "get rid of the top bar",
                    "hide the bar and mute the sound",
                    // What comes after "when" is not what to do.
                    "hide the bar when not in use",
                    "don't show the bar when no window is open",
                    "when i don't need it, hide the bar",
                    "when i do not need it, hide the bar",
                    // The order can come behind that.
                    "when not in use hide the bar",
                    "from now on when i open a window hide the bar",
                    "hide it when i'm not using the bar",
                    "hide the bar so i don't see it",
                    "the bar should hide when it's not needed",
                    "could you please hide the bar if no window is open",
                    "i want to hide the bar when i'm not working",
                ],
                // Two verbs, and no telling which one is the order.
                &["toggle the bar", "bar", "when i show a video hide the bar", "when i show a video don't ever hide the bar"],
            ),
            (
                Gaps,
                &["turn on gaps", "bring back the gaps", "gaps on"],
                &["turn off gaps", "no gaps", "remove the gaps", "gaps off", "windows without gaps", "i don't want gaps"],
                &["toggle gaps"],
            ),
            (
                Suspend,
                &["show suspend in the menu", "enable suspend"],
                &["hide suspend", "remove suspend from the menu", "disable suspend"],
                &["toggle suspend"],
            ),
            (
                Square,
                &["turn on square windows"],
                &["turn off the square aspect", "stop making single windows square"],
                &["square window"],
            ),
        ] {
            for (texts, wanted) in [(on, Some(true)), (off, Some(false)), (neither, None)] {
                for text in texts {
                    assert_eq!(switch.wanted(text), wanted, "{switch:?}: {text}");
                }
            }
        }
    }

    #[test]
    fn the_desktop_says_what_is_on() {
        let sys = FakeSystem::default();
        // A command that says nothing and ends well means the flag is there.
        for (switch, line, on) in [
            (Screensaver, "omarchy toggle enabled screensaver-off", false),
            (Suspend, "omarchy toggle enabled suspend-off", false),
            (Bar, "omarchy toggle enabled bar-off", false),
            (Gaps, "omarchy hyprland toggle enabled window-no-gaps", false),
            (Square, "omarchy hyprland toggle enabled single-window-aspect-ratio", true),
        ] {
            sys.reply(line, "");
            assert_eq!(switch.is_on(&sys), Some(on), "{switch:?}");
            sys.fail(line, "");
            assert_eq!(switch.is_on(&sys), Some(!on), "{switch:?}");
            sys.fail(line, "Unknown command");
            assert_eq!(switch.is_on(&sys), None, "{switch:?}");
        }
        assert_eq!((NightLight.is_on(&sys), DoNotDisturb.is_on(&sys)), (None, None));
        sys.reply("omarchy toggle nightlight --status", "{\"enabled\":false,\"temperature\":null}\n");
        sys.reply("omarchy-shell notifications isDnd", "on\n");
        assert_eq!((NightLight.is_on(&sys), DoNotDisturb.is_on(&sys)), (Some(false), Some(true)));
    }

    #[test]
    fn the_desktop_says_what_is_muted() {
        let sys = FakeSystem::default();
        assert_eq!((Microphone.is_on(&sys), Speakers.is_on(&sys)), (None, None));
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SOURCE@", "Volume: 0.40 [MUTED]\n");
        assert_eq!(Microphone.is_on(&sys), Some(true));
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SOURCE@", "Volume: 0.40\n");
        assert_eq!(Microphone.is_on(&sys), Some(false));
        sys.reply("omarchy audio output sink", "alsa_output.pci\n")
            .reply("env LC_ALL=C pactl get-sink-mute alsa_output.pci", "Mute: yes\n");
        assert_eq!(Speakers.is_on(&sys), Some(true));
        sys.reply("env LC_ALL=C pactl get-sink-mute alsa_output.pci", "Mute: no\n");
        assert_eq!(Speakers.is_on(&sys), Some(false));
        sys.fail("omarchy audio output sink", "no such command");
        assert_eq!(Speakers.is_on(&sys), None);
    }

    /// The planner looks a switch up by its toggle, so it has to be a rule.
    #[test]
    fn every_toggle_is_allowed_and_no_spelling_is() {
        for switch in Switch::ALL {
            let toggle = switch.toggle();
            let rule = crate::policy::find(&toggle).unwrap();
            assert!(crate::policy::check(rule, &toggle).is_ok(), "{switch:?}");
            for on in [true, false] {
                let spelled = switch.spelled(on);
                assert_eq!(of(&spelled), Some((switch, on)));
                assert!(crate::policy::find(&spelled).is_none_or(|rule| crate::policy::check(rule, &spelled).is_err()), "{switch:?}");
            }
        }
    }
}

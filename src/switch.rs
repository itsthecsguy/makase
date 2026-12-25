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
        let read = |program: &str, args: &[&str]| sys.run(program, &words(args)).ok().filter(|out| out.ok).map(|out| out.stdout);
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
        let said: Vec<Vec<String>> = parts(text).iter().map(|part| plain(part)).collect();
        // The "on" of "turn it off and on" is about what was named before it.
        let bare = |part: &[String]| part.iter().all(|word| ["on", "off", "back", "again", "then", "turn", "it"].contains(&word.as_str()));
        let mut naming = false;
        let mut about: Vec<&Vec<String>> = Vec::new();
        for part in &said {
            naming = if self.mutes() {
                has(part, Microphone.named()) == (self == Microphone)
            } else {
                has(part, self.named()) || naming && bare(part)
            };
            if naming {
                about.push(part);
            }
        }
        if about.is_empty() && said.len() == 1 && !self.mutes() {
            about.extend(&said);
        }
        let mut ways = about.into_iter().filter_map(|part| self.way(without_when(part)));
        let first = ways.next()?;
        // "off, then on again" says both.
        ways.all(|way| way == first).then_some(first)
    }

    fn mutes(self) -> bool {
        matches!(self, Microphone | Speakers)
    }

    fn way(self, part: &[String]) -> Option<bool> {
        if self.mutes() {
            return muted(self, part);
        }
        if self == NightLight && !has(part, &["night", "nightlight", "night-light"]) {
            let colder =
                has(part, &["normal", "cooler", "bluer", "colder", "whiter"]) || has(part, &["less", "no", "too"]) && has(part, &["orange", "yellow", "yellowish", "warm"]);
            let warmer = has(part, &["warm", "warmer", "eyes"]) || has(part, &["less", "no", "reduce", "filter", "cut"]) && has(part, &["blue"]);
            if colder || warmer {
                return Some(!colder);
            }
        }
        if has(part, &["toggle", "flip", "is", "are", "why", "keeps"]) {
            return None;
        }
        if self == DoNotDisturb {
            // The name has a "not" in it, which negates nothing.
            let me = |at: usize| part.get(at + 1).is_some_and(|word| ["me", "us"].contains(&word.as_str()));
            let at = (0..part.len()).find(|at| part[*at] == "disturb" || part[*at].starts_with("disturb") && me(*at));
            let not = at.map_or(0, |at| match part[..at].last().map(String::as_str) {
                Some("not") if at >= 2 => 2,
                Some("don't" | "dont" | "never") => 1,
                _ => 0,
            });
            let rest: Vec<String> = at.map_or(part.to_vec(), |at| [&part[..at - not], &part[at..]].concat());
            // "Don't disturb me" is no name. It asks for it, and so does
            // "nobody can disturb me".
            let me = at.is_some_and(me);
            if let Some(at) = at.filter(|_| me && not == 0) {
                if has(part, NOT) || has(part, &["nobody", "nothing", "none", "cannot"]) || part.iter().any(|word| word.ends_with("n't")) {
                    return Some(true);
                }
                if has(part, &["let", "allow"]) || at > 0 && has(&part[at - 1..at], &["can", "may"]) {
                    return Some(false);
                }
            }
            if has(part, &["dnd", "silencing"]) || at.is_some() && !(me && not == 0) {
                return direction(&rest).or((not == 1 || not == 2 && me).then_some(true));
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
fn flag(sys: &dyn System, args: &[&str]) -> Option<bool> {
    let out = sys.run("omarchy", &words(args)).ok()?;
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

/// Verbs an order starts with.
const ORDER: &[&str] = &[
    "turn", "switch", "hide", "show", "keep", "enable", "disable", "mute", "unmute", "silence", "pause", "block", "remove",
];

/// Words that make the opposite of what stands around them.
const NEGATES: &[&str] = &["stop", "never", "don't", "dont", "not", "no", "without"];

/// A part of a request without the words that say when or why, so that a
/// "not" in those does not turn the order around. "When not in use hide the
/// bar" asks to hide it. All words stay unless it is certain which ones those
/// are, because dropping the wrong "not" does the opposite of the request.
pub fn without_when(part: &[String]) -> &[String] {
    const WHEN: &[&str] = &["when", "whenever", "while", "if", "unless", "until", "because", "since", "so"];
    const BEFORE: &[&str] = &["from", "now", "on", "only", "please"];
    let is = |at: usize, list: &[&str]| part.get(at).is_some_and(|word| list.contains(&word.as_str()));
    let mut whens = (0..part.len()).filter(|at| is(*at, WHEN));
    let (Some(when), None) = (whens.next(), whens.next()) else { return part };
    let (head, tail) = (&part[..when], &part[when + 1..]);
    let order = tail.iter().position(|word| ORDER.contains(&word.as_str()));
    if let Some((reason, order)) = order.map(|at| tail.split_at(at)).filter(|(_, order)| is_plain(order)) {
        // "I don't need the bar so hide it", and not "so you don't hide it".
        let so = is(when, &["so"]) && reason.iter().all(|word| word == "please");
        // In "if you don't always hide it" the "not" is about the hiding.
        let aside = |reason: &[String]| match reason.iter().position(|word| ["don't", "dont", "never"].contains(&word.as_str())) {
            Some(at) => reason.get(at + 1).is_some_and(|next| ["mind", "need", "use", "have"].contains(&next.as_str())),
            None => !has(reason, &["do"]) && reason.last().is_some_and(|last| !["not", "no"].contains(&last.as_str())),
        };
        if so || !is(when, &["so"]) && head.iter().all(|word| BEFORE.contains(&word.as_str())) && is_reason(reason) && aside(reason) && !has(reason, &["to"]) {
            return order;
        }
    }
    // "Make it so I don't see the bar" has its order behind "so".
    if asks(head) && is_plain(head) && is_reason(tail) && !(is(when, &["so"]) && is(when - 1, &["it"])) {
        return head;
    }
    part
}

/// Whether words are an order to do something. "You hide the bar" and "the
/// bar hides" tell what happens, often because it should not.
fn asks(words: &[String]) -> bool {
    const STARTS: &[&str] = &["auto", "autohide", "auto-hide", "automatically", "always", "make", "set", "have", "let", "get", "bring"];
    const POLITE: &[&str] = &["from", "now", "on", "please", "just", "can", "could", "would", "don't", "dont", "never"];
    let can_you = words.windows(2).any(|pair| pair[1] == "you" && has(&pair[..1], &["can", "could", "would"]));
    let said: Vec<&String> = words.iter().skip_while(|word| POLITE.contains(&word.as_str()) || can_you && *word == "you").collect();
    let starts = |list: &[&str]| said.first().is_some_and(|word| list.contains(&word.as_str()));
    starts(ORDER) || starts(STARTS) || starts(&["i"]) && has(words, &["want"]) || has(words, &["should"])
}

/// Whether an order can be read without the rest of the request. "Turn off
/// auto hide" and "keep the bar from hiding" cannot. They ask to show it.
fn is_plain(order: &[String]) -> bool {
    const TURNS: &[&str] = &["hiding", "hides", "quit", "avoid", "prevent", "nobody", "nothing", "none", "cannot", "less", "why"];
    let hides = order.iter().any(|word| word.contains("hid"));
    has(order, NEGATES) || !(has(order, TURNS) || order.iter().any(|word| word.ends_with("n't")) || hides && has(order, &["off", "disable", "disabled", "remove", "rid"]))
}

/// Whether words after "when" only say when. A "not" in them is right behind
/// "when", "it's" or "I", and it is the only one.
fn is_reason(words: &[String]) -> bool {
    const IS: &[&str] = &["is", "are", "am", "i'm", "im", "it's", "its", "there's", "they're", "we're"];
    let own = |word: &String| ORDER.contains(&word.as_str()) || word.contains("hid");
    // Someone does something, or another sentence starts.
    let other = |word: &String| ["i", "i'm", "you", "but", "that", "why", "rid", "cancel", "undo"].contains(&word.as_str());
    if words.is_empty() || words.iter().any(own) || words[1..].iter().any(other) {
        return false;
    }
    let mut nots = (0..words.len()).filter(|at| NEGATES.contains(&words[*at].as_str()) || words[*at].ends_with("n't"));
    let Some(not) = nots.next() else { return true };
    let before = &words[..not];
    let placed = match before {
        [] => has(&words[..1], &["not", "no"]),
        [.., last] if IS.contains(&last.as_str()) => has(&words[not..=not], &["not", "no", "without"]) && !has(&before[..not - 1], IS),
        [_] => has(before, &["i", "you", "we", "they", "it"]) && has(&words[not..=not], &["don't", "dont", "never"]),
        [_, does] => ["do", "does"].contains(&does.as_str()),
        _ => false,
    };
    placed && nots.next().is_none()
}

pub fn has(part: &[String], list: &[&str]) -> bool {
    part.iter().any(|word| list.contains(&word.as_str()))
}

pub fn turned(part: &[String], way: &str) -> bool {
    let verb = |word: &String| ["turn", "switch", "turning", "switching", "shut"].contains(&word.as_str());
    part.iter().position(verb).is_some_and(|at| part[at + 1..].iter().any(|word| word == way))
}

pub const NOT: &[&str] = &["stop", "never", "don't", "dont", "not", "no", "without", "disable"];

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

/// Whether a part of a request wants sound or a microphone muted.
fn muted(switch: Switch, part: &[String]) -> Option<bool> {
    // "stop muting my mic" and "my mic is muted" are said when it is muted.
    // The plain key does the right thing there.
    if has(part, &["toggle", "is", "why", "keeps"]) || has(part, NOT) && !has(part, &["disable"]) {
        return None;
    }
    let starts = |start: &str| part.iter().any(|word| word.starts_with(start));
    // "mute and turn on the night light" turns something else on.
    let about = switch == Microphone || has(part, Speakers.named());
    if starts("unmut") || starts("unmmut") || starts("un-mut") || starts("unsilenc") || about && (has(part, &["enable"]) || turned(part, "on")) {
        Some(false)
    } else if starts("mut") || starts("silenc") || about && has(part, &["disable", "quiet", "off"]) {
        Some(true)
    } else {
        None
    }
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
                    // Who may not disturb says nothing of "off".
                    "turn on dnd so nobody can disturb me",
                    "make sure nobody disturbs me",
                    "nothing should disturb me",
                    "i'm in a meeting so nothing can disturb me",
                    "block notifications that disturb me",
                    "turn off notifications they disturb me",
                    "from now on when i'm working turn off notifications",
                    "only when i work turn off notifications",
                    "if i'm not in a game turn on dnd",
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
                    "don't turn on do not disturb",
                    "turn off don't disturb",
                    "let notifications disturb me again",
                    "turn off dnd so people can disturb me",
                    "people can disturb me",
                    "turn off do not disturb because i'm not busy",
                    "make it so you don't automatically turn off notifications",
                ],
                &[
                    "do not disturb",
                    "toggle do not disturb",
                    "dnd",
                    "do not disturb while i work",
                    "the notifications disturb me",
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
                    "show the bar unless it's not needed",
                    // This is what is wrong, and no order to hide it.
                    "i don't like it when the bar hides",
                    "the bar hides when i open a window please stop that",
                    "make it so you don't automatically hide the bar",
                    "it'd be great if you don't go hiding the bar",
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
                    // The order can come behind that.
                    "when not in use hide the bar",
                    "from now on when i open a window hide the bar",
                    "hide it when i'm not using the bar",
                    "hide the bar so i don't see it",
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
                assert_eq!(of(&switch.spelled(on)), Some((switch, on)));
            }
        }
    }
}

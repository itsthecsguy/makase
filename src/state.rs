//! Questions about the desktop, and true answers to them.
//!
//! "Is the night light on" used to plan turning it on. A question is told
//! from its words before any plan is made, and is answered with what the
//! desktop says when it is asked. Nothing here changes anything, and what
//! cannot be read is said to be unread.
//!
//! An answer names what it is about, "The night light is off", so a question
//! that was taken for another one shows.

use crate::action::Action;
use crate::bind;
use crate::facts;
use crate::find::{key_lines, split, stem, told};
use crate::grammar::Lists;
use crate::media::clean;
use crate::request::{is_near, is_no_word, is_slip};
use crate::settings;
use crate::slot::Took;
use crate::switch::{flag, Switch};
use crate::system::{words, Paths, System};

/// What the words of a request make of it.
#[derive(Debug, PartialEq)]
pub enum Asked {
    /// A change to make, as far as the words say.
    Change,
    /// How something is.
    State,
    /// How to do something, and what.
    HowTo(String),
    /// Which keys do something, and what.
    KeysFor(String),
    /// What a key does.
    Key(String),
    /// What a thing is, or anything else this desktop has no answer to, and
    /// what Makase can do.
    What,
    Makase,
    /// The password of a Wi-Fi network.
    Password,
}

/// The request in small letters, one space between words, and no more of
/// "what's" than "what is".
fn plain(text: &str) -> String {
    let text = text.to_lowercase().replace('\u{2019}', "'");
    let mut out: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let mark = |c: char| ",.!?;:\"".contains(c);
        let mut bare = word.trim_matches(mark);
        // In `super+,` the comma is the key.
        if bare.ends_with('+') {
            bare = word.trim_start_matches(mark).trim_end_matches(['?', '!']);
        }
        let forms = [
            ("what's", "what is"),
            ("whats", "what is"),
            ("which's", "which is"),
            ("where's", "where is"),
            ("wheres", "where is"),
            ("how's", "how is"),
            ("when's", "when is"),
            ("who's", "who is"),
            ("why's", "why is"),
            ("hows", "how is"),
        ];
        match forms.iter().find(|(short, _)| *short == bare) {
            Some((_, long)) => out.extend(long.split(' ').map(String::from)),
            None if bare.is_empty() => {}
            None => out.push(crate::reader::in_full(bare).to_string()),
        }
    }
    while out.len() > 1 && ["hey", "hi", "hello", "ok", "okay", "so", "um", "uh", "and", "please", "makase", "omarchy", "wait"].contains(&out[0].as_str()) {
        out.remove(0);
    }
    let text = out.join(" ");
    without_manners(&text).unwrap_or(text)
}

/// The question in "could you tell me which theme this is" and in "please check
/// whether the mic is muted". `None` if there is none behind such words.
/// "Tell me when the battery is full" is a wish for later.
fn without_manners(text: &str) -> Option<String> {
    const LEADS: &[&str] = &[
        "please",
        "kindly",
        "could you",
        "can you",
        "would you",
        "will you",
        "tell me",
        "check",
        "check for me",
        "see",
        "find out",
        "may i ask",
        "might i ask",
        "can i ask",
        "could i ask",
        "i would like to know",
        "i should like to know",
        "i'd like to know",
        "i want to know",
        "do you know",
        "do you happen to know",
        "i wonder",
        "i was wondering",
    ];
    const IS: &[&str] = &["is", "are", "am", "was", "has", "does", "did"];
    let mut rest = text;
    while let Some(left) = after(rest, LEADS) {
        rest = left;
    }
    if rest.len() == text.len() {
        return None;
    }
    let words: Vec<&str> = rest.split(' ').collect();
    match words[..] {
        ["what" | "which" | "who" | "whose" | "where" | "how" | "why", _, ..] | ["when", "does" | "is" | "do" | "will" | "did", _, ..] => Some(rest.into()),
        ["whether" | "if", _, ..] => {
            let at = words.iter().position(|word| IS.contains(word))?;
            Some([&[words[at]], &words[1..at], &words[at + 1..]].concat().join(" "))
        }
        // "Do you know the time"
        ["the" | "my", _, ..] if ["know", "ask"].iter().any(|verb| text[..text.len() - rest.len()].trim_end().ends_with(verb)) => Some(format!("what is {rest}")),
        _ => None,
    }
}

fn after<'a>(text: &'a str, starts: &[&str]) -> Option<&'a str> {
    starts
        .iter()
        .find_map(|start| text.strip_prefix(start).filter(|rest| rest.is_empty() || rest.starts_with(' ')).map(str::trim_start))
}

/// The chord a question names, such as `super+k` or `super shift y`. In "is
/// the super key remapped" the word after the modifier is no key. In
/// `super+pause` and "what does super pause open" it is one, whether Makase has
/// a name for it or not.
fn chord(text: &str) -> Option<String> {
    let modifier = |word: &str| ["super", "win", "cmd", "meta", "ctrl", "control", "alt", "shift"].contains(&word);
    let parts: Vec<&str> = text.split([' ', '+', '-']).filter(|part| !part.is_empty() && *part != "plus").collect();
    let start = parts.iter().position(|part| modifier(part))?;
    let mut keys: Vec<&str> = parts[start..].iter().copied().take_while(|part| modifier(part)).collect();
    let key = parts.get(start + keys.len())?;
    keys.push(bind::mark_key(key).unwrap_or(key));
    let named = keys.iter().map(|key| if ["win", "cmd", "meta"].contains(key) { "super" } else { key });
    let chord = bind::normal_form(&named.collect::<Vec<_>>().join("+")).ok()?;
    let is_joined = text.split(' ').any(|word| word.ends_with(&format!("+{key}")));
    let is_asked = match (&parts[..start], &parts[start + keys.len()..]) {
        ([.., "does"], [_, ..]) | ([.., "press" | "hit"], []) => true,
        (["what", "is"] | ["what", "key", "is"] | ["what", "is", _, "to"], []) | (["what", "is"], [_, "to"]) => true,
        (["is"], [then, ..]) => ["taken", "bound", "used", "free"].contains(then),
        _ => false,
    };
    let is_word = ["key", "keys", "button", "modifier", "combo"].contains(key);
    (is_joined || is_key(&chord) || is_asked && !is_word).then_some(chord)
}

fn is_key(chord: &str) -> bool {
    chord.rsplit(" + ").next().is_some_and(bind::is_key)
}

/// A question that words of the topics turn up in by chance. "What's 17 times
/// 23" and "what time is it in Tokyo" were both told the time here.
fn is_beyond(text: &str) -> bool {
    const NOW: &str = "what which is the it time times date day today todays now current currently local here exactly exact right rn of in this week month year \
        do does you i have got please pls and on computer laptop pc machine desktop system screen clock moment at tell me to know makase omarchy again actually \
        already really just still then so anyway my your say says show give check can could would quick quickly thanks thank mate buddy bro dude man";
    const OPERATORS: &[&str] = &["times", "plus", "minus", "over", "divided", "multiplied", "x", "*", "/", "+", "-", "of", "^"];
    const AROUND: &str = "what is how much calculate compute work out the sum product by percent equals equal to = please pls tell me";
    let said: Vec<&str> = text.split(' ').collect();
    let has = |word: &str| said.contains(&word);
    let is_in = |list: &str, word: &str| list.split_whitespace().any(|known| known == word);
    let is_number = |word: &str| word.starts_with(|c: char| c.is_ascii_digit()) && word.trim_end_matches('%').parse::<f64>().is_ok();
    let numbers = said.iter().filter(|word| is_number(word)).count();
    let joined = |word: &str| {
        let sides: Vec<&str> = word.split(['*', '/', '+', '-', 'x']).collect();
        sides.len() > 1 && sides.iter().all(|side| is_number(side))
    };
    let operators = said.iter().any(|word| OPERATORS.contains(word)) && numbers > 1;
    if (operators || said.len() > 1 && said.iter().any(|word| joined(word)))
        && said.iter().all(|word| is_number(word) || joined(word) || OPERATORS.contains(word) || is_in(AROUND, word))
    {
        return true;
    }
    // "Time in Tokyo", and not "show the time in the bar".
    if let Some(at) = said.iter().position(|word| *word == "in").filter(|at| at + 1 < said.len()) {
        let asks = said[..at]
            .iter()
            .all(|word| is_in("what is the current time it tell me show now right local do you know", word));
        let here = "the my a an this that 12 24 12-hour 24-hour hour hours bar clock format minutes seconds here \
            am pm am/pm a.m p.m 12h 24h 12hr 24hr military standard digital panel topbar";
        if asks && said[..at].contains(&"time") && !said[at + 1..].iter().any(|word| is_in(here, word)) {
            return true;
        }
    }
    let asks = ["what", "which", "how", "who", "when", "do", "is"].contains(&said[0]);
    let known: Vec<&str> = NOW.split_whitespace().collect();
    asks && match topic(text) {
        // "What's today's date" is about today.
        Some(Now) => !said
            .iter()
            .map(|word| word.trim_end_matches("'s"))
            .all(|word| known.contains(&word) || is_slip(word, &known)),
        // Whether they are silenced is no answer to how many there are.
        Some(Switched(Switch::DoNotDisturb)) => text.starts_with("how many") || has("who") || has("from"),
        _ => false,
    }
}

/// "What's the wifi password", "wifi pw?" and "I forgot the network password".
/// Who wants to change it, or to join with it, asks for something else.
fn is_about_a_password(text: &str) -> bool {
    const PASSWORDS: &[&str] = &["password", "passwords", "passphrase", "passcode", "passwd", "password?", "pw", "pwd", "pass", "psk"];
    const NETWORKS: &[&str] = &["wifi", "wi-fi", "wireless", "network", "internet", "router", "ssid"];
    const OTHERWISE: &[&str] = &["change", "set", "reset", "join", "connect", "enter", "type", "remind", "bind", "new", "remove", "delete"];
    let has = |list: &[&str]| text.split(' ').any(|word| list.contains(&word));
    has(PASSWORDS) && has(NETWORKS) && !has(OTHERWISE)
}

/// "Weather on mars" and "will it rain tomorrow" ask, with no word that opens a
/// question. The card takes the weather of here and now, and nothing has an
/// answer to the others. "Weather in the bar" and "weather off" may be orders,
/// and so may be a list that starts with it. So it takes a place or a day.
fn is_weather(text: &str) -> bool {
    const DAYS: &str = "today tonight tomorrow now later monday tuesday wednesday thursday friday saturday sunday weekend week morning afternoon evening";
    // What is on the screen or sets how the weather is shown. None is a place.
    const SHOWN: &str = "top bottom left right side middle center centre corner bar topbar panel dock desktop screen display monitor workspace window widget module icon \
        app website site page menu browser terminal firefox chrome chromium click hover startup login boot super ctrl control alt shift win key \
        celsius fahrenheit metric imperial";
    // The places that have a "the" of their own.
    const THE: &str = "hague netherlands uk us usa philippines bahamas maldives alps";
    let is_in = |list: &str, word: &str| list.split_whitespace().any(|known| known == word);
    let mut said: Vec<&str> = text.split(' ').collect();
    while said.last().is_some_and(|word| ["please", "pls", "thanks"].contains(word)) {
        said.pop();
    }
    if said.iter().any(|word| ["and", "then"].contains(word) || word.contains('+')) || matches!(said[..], [.., "on" | "off"]) {
        return false;
    }
    let is_day = |words: &[&str]| match words {
        [before @ .., day] => is_in(DAYS, day) && before.iter().all(|word| is_in(DAYS, word) || is_in("this next on for the", word)),
        [] => true,
    };
    let is_place = |words: &[&str]| match words {
        [] | ["a" | "an" | "my" | "this" | "that", ..] => false,
        ["the", place, ..] => is_in(THE, place),
        place => !place.iter().any(|word| is_in(SHOWN, word)),
    };
    match said[..] {
        ["will", "it", "rain" | "snow", ..] => true,
        ["weather", "forecast", ref rest @ ..] | ["weather" | "forecast", ref rest @ ..] => match rest {
            rest if is_day(rest) => true,
            ["in" | "on" | "for" | "at", place @ ..] => is_place(place),
            place => !matches!(facts::city(place), Took::No),
        },
        _ => false,
    }
}

pub fn asked(typed: &str) -> Asked {
    let text = plain(typed);
    let text = text.as_str();
    if is_about_a_password(text) {
        return Asked::Password;
    }
    if is_beyond(text) {
        return Asked::What;
    }
    const KEYS: &str = "key keys shortcut shortcuts hotkey hotkeys keybinding keybindings keybind binding combo chord";
    let is_key = |word: &str| KEYS.split(' ').any(|key| key == word);
    if [
        "what can you do",
        "what can i do",
        "what can i ask",
        "what can i say",
        "what can i type",
        "what do you do",
        "what can makase do",
        "what are you",
        "who are you",
        "help",
    ]
    .iter()
    .any(|start| after(text, &[start]).is_some_and(|rest| ["", "here", "for me", "with this", "with you"].contains(&rest)))
    {
        return Asked::Makase;
    }
    let how = [
        "how do i",
        "how do you",
        "how can i",
        "how could i",
        "how would i",
        "how should i",
        "how to",
        "how do we",
        "how can you",
        "can i",
        "could i",
        "is there a way to",
        "is there any way to",
        "is it possible to",
        "any way to",
        "what is the way to",
        "what is the best way to",
        "is there a setting to",
        "where do i",
        "where can i",
    ];
    if let Some(rest) = after(text, &how).filter(|rest| !rest.is_empty()) {
        // "How do I lock the screen with the keyboard" asks for the keys.
        let with = ["with", "from", "using", "on"]
            .iter()
            .flat_map(|with| ["the", "my", "a"].map(|the| format!(" {with} {the} keyboard")));
        if let Some(what) = with.chain([" with a key".into(), " with keys".into()]).find_map(|with| rest.strip_suffix(with.as_str())) {
            return Asked::KeysFor(what.into());
        }
        return Asked::HowTo(rest.to_string());
    }
    // Orders that are worded as questions.
    if after(
        text,
        &[
            "can you",
            "could you",
            "would you",
            "will you",
            "can we",
            "can u",
            "what about",
            "how about",
            "why don't you",
            "why not",
        ],
    )
    .is_some()
    {
        return Asked::Change;
    }
    let mut parts = text.split(' ');
    let (first, second) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let opens = match first {
        "is" | "are" | "does" | "did" | "what" | "which" | "why" | "who" | "whose" | "was" | "were" | "has" | "isn't" | "aren't" | "should" => true,
        "am" => second == "i",
        "do" => ["i", "you", "my", "we"].contains(&second),
        "have" => second == "i",
        // "When I type, hide the pointer" is an order.
        "when" => ["does", "do", "will", "is", "did", "was", "are"].contains(&second),
        "where" => ["is", "are", "does", "do", "did", "will"].contains(&second),
        "how" => true,
        _ => false,
    };
    let asks = opens || typed.trim_end().ends_with('?');
    // "Current font" and "tell me the theme" ask, too.
    let told = after(
        text,
        &[
            "show me the current",
            "show the current",
            "show my current",
            "show current",
            "what the current",
            "tell me",
            "current",
            "my current",
        ],
    );
    if told.is_some_and(|rest| topic(rest).is_some()) {
        return Asked::State;
    }
    if !opens && is_weather(text) {
        return Asked::State;
    }
    // "Nord?" and "bar at the bottom?" are orders said softly. "Bluetooth
    // on?" has nothing in it to change to.
    if !opens {
        let bare = |word: &str| ["on", "off", "size", "muted", "enabled", "disabled", "hidden", "now", "the", "my", "current", "level"].contains(&word) || topic(word).is_some();
        let known = asks && topic(text).is_some() && text.split(' ').all(bare);
        return if known { Asked::State } else { Asked::Change };
    }
    let has_key = text.split(' ').any(is_key);
    if let Some(chord) = chord(text) {
        return Asked::Key(chord);
    }
    let which = matches!(first, "what" | "which" | "is" | "where" | "does" | "do");
    if which && has_key {
        // "Which key is the app launcher" and "is there a key for sound".
        let skip = [
            "what", "which", "is", "are", "the", "do", "does", "i", "there", "a", "an", "any", "have", "where", "to", "for", "my", "of", "will", "can", "press", "use", "should",
        ];
        let rest: Vec<&str> = text.split(' ').skip_while(|word| skip.contains(word) || is_key(word)).collect();
        return Asked::KeysFor(rest.join(" "));
    }
    if let Some(rest) = after(text, &["what opens", "what launches", "what closes", "what starts"]).filter(|rest| !rest.is_empty()) {
        return Asked::KeysFor(rest.to_string());
    }
    // What a thing is or does. It has no value to tell.
    if first == "what" && (["a", "an"].contains(&text.split(' ').nth(2).unwrap_or("")) || text.ends_with(" do") || text.ends_with(" mean")) {
        return Asked::What;
    }
    Asked::State
}

/// The keys for something, by what Omarchy says each key does.
pub fn keys_for(what: &str, listing: &str) -> Option<String> {
    // Words that go with any key, on either side.
    const IDLE: &[&str] = &[
        "open",
        "launch",
        "take",
        "press",
        "hit",
        "do",
        "another",
        "different",
        "other",
        "opens",
        "launches",
        "takes",
        "next",
        "menu",
        "app",
        "current",
        "active",
        "universal",
        "toggle",
    ];
    let what = match what.trim().trim_start_matches("the ").trim_start_matches("my ") {
        "app launcher" | "launcher" | "application launcher" | "app menu" | "apps menu" => "apps",
        "file explorer" | "files" | "file browser" => "file manager",
        "wallpaper" | "change wallpaper" | "change the wallpaper" | "wallpaper switcher" => "background switcher",
        "wifi" | "wi-fi" => "network",
        other => other,
    };
    let idle = |word: &String| IDLE.iter().any(|idle| stem(idle) == *word);
    let mut need = told(what);
    if need.iter().any(|word| !idle(word)) {
        need.retain(|word| !idle(word));
    }
    if need.is_empty() {
        return None;
    }
    let said: Vec<String> = split(what).iter().map(|word| stem(word)).collect();
    // The fewest words that were not asked for, then the most that were.
    // Of ten workspaces, the first.
    type Rank = (usize, usize, bool);
    let mut best: Option<(Rank, &str, Vec<&str>)> = None;
    for (keys, does) in key_lines(listing) {
        let has: Vec<String> = split(does).iter().map(|word| stem(word)).collect();
        if !need.iter().all(|word| has.contains(word)) {
            continue;
        }
        let number = |word: &String| word.chars().all(|c| c.is_ascii_digit());
        let extra = told(does).iter().filter(|word| !need.contains(word) && !idle(word) && !number(word)).count();
        let shared = has.iter().filter(|word| said.contains(word)).count();
        let numbered = does.ends_with(|c: char| c.is_ascii_digit());
        let rank = (extra, usize::MAX - shared, numbered && !does.ends_with(" 1"));
        match &mut best {
            Some((held, same, all)) if *held == rank && *same == does => all.push(keys),
            Some((held, ..)) if *held <= rank => {}
            _ => best = Some((rank, does, vec![keys])),
        }
    }
    let ((extra, ..), does, mut keys) = best?;
    if extra > 1 {
        return None;
    }
    // A media key is only worth a word when there is no other.
    if keys.iter().any(|key| !key.contains("XF86")) {
        keys.retain(|key| !key.contains("XF86"));
    }
    keys.truncate(2);
    let more = if does.ends_with(" 1") { ", and so on" } else { "" };
    Some(format!("{does}: {}{more}", keys.join(" or ").replace(" / ", " or ")))
}

/// What one chord does now.
pub fn key_does(keys: &str, listing: &str) -> String {
    match bind::find_conflict(listing, keys) {
        Some(does) => format!("{keys}: {does}."),
        None if !is_key(keys) => format!("{keys} is not in the list of keybindings."),
        None => format!("{keys} does nothing yet."),
    }
}

/// Omarchy's own key for what an action does, and what it calls it. Only
/// where the key does the very same thing.
pub fn shortcut(action: &Action, listing: &str) -> Option<(String, String)> {
    const SAME: &[(&str, &str)] = &[
        ("system lock", "Lock system"),
        ("capture screenshot", "Screenshot"),
        ("toggle bar", "Toggle top bar"),
        ("hyprland window gaps toggle", "Toggle window gaps"),
        ("hyprland window single square aspect toggle", "Toggle single-window square aspect"),
        ("hyprland window close all", "Close all windows"),
        ("hyprland workspace layout toggle", "Cycle workspace layout"),
        ("hyprland monitor scaling up", "Monitor scaling up"),
        ("hyprland monitor scaling down", "Monitor scaling down"),
        ("hyprland monitor internal toggle", "Toggle laptop display"),
        ("toggle notification silencing", "Toggle silencing notifications"),
        ("shell notifications dismissAll", "Dismiss all notifications"),
        ("shell notifications dismissOne", "Dismiss last notification"),
        ("shell notifications showHistory", "Open notification history"),
        ("reminder show", "Show reminders"),
        ("reminder clear", "Clear reminders"),
        ("menu summon root", "Omarchy menu"),
        ("menu summon apps", "Apps"),
        ("menu summon capture", "Capture menu"),
        ("menu summon toggle", "Toggle menu"),
        ("menu summon hardware", "Hardware menu"),
        ("menu summon system", "System menu"),
        ("menu summon background", "Background switcher"),
        ("menu summon theme", "Theme menu"),
        ("menu summon share", "Share"),
        ("shell shell toggle omarchy.clipboard", "Clipboard manager"),
        ("shell shell toggle omarchy.emojis", "Emojis"),
        ("shell shell toggle omarchy.audio", "Audio"),
        ("shell shell toggle omarchy.bluetooth", "Bluetooth"),
        ("shell shell toggle omarchy.monitor", "Display"),
        ("shell shell toggle omarchy.network", "Network"),
        ("shell shell toggle omarchy.power", "Power"),
    ];
    let Action::Cmd { argv } = action else { return None };
    // Turning it on or off is the same key, which flips it.
    let line = crate::switch::of(argv).map_or_else(|| argv.clone(), |(switch, _)| switch.toggle()).join(" ");
    let (_, does) = SAME.iter().find(|(command, _)| *command == line)?;
    let (keys, does) = key_lines(listing).find(|(keys, named)| named == does && !keys.contains("XF86"))?;
    Some((does.to_string(), keys.split(" / ").next().unwrap_or(keys).to_string()))
}

pub fn asks_why(question: &str) -> bool {
    plain(question).starts_with("why ")
}

/// Something the desktop can be asked about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Topic {
    Switched(Switch),
    Setting(&'static str),
    Theme,
    Themes,
    Fonts,
    Font,
    TextSize,
    Background,
    BarPosition,
    BarBackground,
    DockPosition,
    DockVisibility,
    Corners,
    Transparency,
    Layout,
    Gaps,
    Animations,
    Volume,
    Bluetooth,
    Network,
    Band,
    Dns,
    Awake,
    IdleTimes,
    Brightness,
    Power,
    Battery,
    BatteryLimit,
    Version,
    Browser,
    Terminal,
    Editor,
    Scaling,
    Resolution,
    Reminders,
    ClockStyle,
    Now,
    Touchpad,
    Touchscreen,
}

use Topic::*;

/// The words that name each. All words of one entry have to be there, and
/// the entry with the most of them counts. Of two the same, the first.
const NAMED: &[(Topic, &[&str])] = &[
    (Themes, &["themes", "what themes", "which themes", "themes installed", "theme installed"]),
    (Fonts, &["fonts", "fonts installed", "which fonts", "what fonts"]),
    (TextSize, &["text size", "font size", "text big", "font big", "text large"]),
    (Theme, &["theme", "color scheme", "colorscheme"]),
    (Font, &["font", "typeface"]),
    (BarBackground, &["bar background", "bar transparent", "bar glassy", "bar opaque"]),
    (Background, &["wallpaper", "background"]),
    (Switched(Switch::Bar), &["bar hidden", "bar shown", "bar visible", "bar showing", "bar on", "bar off"]),
    (BarPosition, &["bar"]),
    (
        DockVisibility,
        &[
            "dock hidden",
            "dock on",
            "dock off",
            "dock visible",
            "dock shown",
            "dock autohide",
            "dock auto-hide",
            "dock",
        ],
    ),
    (
        DockPosition,
        &["where dock", "dock position", "dock side", "dock left", "dock right", "dock bottom", "dock top"],
    ),
    (Corners, &["corner", "corners radius", "rounding", "windows rounded", "window corners"]),
    (Transparency, &["transparency", "windows transparent", "window transparent", "windows opaque"]),
    (Layout, &["workspace layout", "window layout", "tiling layout", "default layout", "layout"]),
    (Gaps, &["gaps", "window gaps"]),
    (Switched(Switch::Square), &["square window", "square aspect"]),
    (Animations, &["animations"]),
    (
        Switched(Switch::Microphone),
        &["mic", "microphone", "mic muted", "microphone muted", "mic on", "mic off", "i muted"],
    ),
    (
        Switched(Switch::Speakers),
        &[
            "sound muted",
            "volume muted",
            "audio muted",
            "muted",
            "speakers muted",
            "sound on",
            "sound off",
            "audio on",
            "audio off",
            "sound",
        ],
    ),
    (Volume, &["volume", "loud", "loud sound", "loud audio", "loud speakers"]),
    (Switched(Switch::NightLight), &["night light", "nightlight", "blue light"]),
    (
        Switched(Switch::DoNotDisturb),
        &[
            "not disturb",
            "dnd",
            "notifications silenced",
            "notifications",
            "notifications muted",
            "notifications on",
            "notifications off",
        ],
    ),
    (
        IdleTimes,
        &[
            "screen lock",
            "lock when",
            "lock",
            "locks",
            "idle",
            "lock timeout",
            "screensaver start",
            "when screensaver",
            "how long screensaver",
            "screen turn off",
            "when screen off",
        ],
    ),
    (Switched(Switch::Screensaver), &["screensaver", "screensaver on", "screensaver off"]),
    (Awake, &["stay awake", "caffeine", "keep awake", "stay awake on"]),
    (Bluetooth, &["bluetooth"]),
    (Band, &["wifi band", "network band"]),
    (Network, &["wifi", "network", "internet", "online", "ssid", "connected", "wifi signal"]),
    (Dns, &["dns"]),
    (Setting("input.kb_layout"), &["keyboard layout", "keyboard language", "layout keyboard use"]),
    (Setting("keyboard.caps_lock"), &["caps lock", "capslock", "caps"]),
    (Setting("input.repeat_rate"), &["key repeat", "repeat rate"]),
    (Setting("input.repeat_delay"), &["repeat delay"]),
    (Setting("input.touchpad.natural_scroll"), &["natural scrolling", "natural scroll", "scroll direction"]),
    (Setting("input.touchpad.tap_to_click"), &["tap click", "tap to click"]),
    (
        Setting("input.sensitivity"),
        &["mouse speed", "pointer speed", "cursor speed", "mouse sensitivity", "pointer sensitivity", "mouse fast"],
    ),
    (Setting("input.accel_profile"), &["mouse acceleration", "pointer acceleration", "acceleration"]),
    (Setting("input.follow_mouse"), &["focus follow", "focus follows mouse"]),
    (Setting("general.border_size"), &["border", "border size", "border width", "border thick"]),
    (Setting("general.col.active_border"), &["border color", "color border"]),
    (Setting("decoration.blur.enabled"), &["blur", "blur on"]),
    (Setting("decoration.shadow.enabled"), &["shadows", "shadow"]),
    (Setting("decoration.dim_inactive"), &["dimming", "windows dim", "inactive dim"]),
    (Setting("misc.vrr"), &["vrr", "variable refresh", "adaptive sync", "freesync", "variable refresh rate"]),
    (Setting("general.allow_tearing"), &["tearing"]),
    (Setting("cursor.zoom_factor"), &["screen zoom", "zoom"]),
    (Brightness, &["brightness", "screen bright", "bright"]),
    (Power, &["power profile", "power mode", "performance mode", "power saver", "performance", "power saving"]),
    (BatteryLimit, &["charge limit", "battery limit", "charging limit"]),
    (Battery, &["battery", "charging", "charge", "battery left", "plugged in"]),
    (Version, &["omarchy version", "version omarchy", "version"]),
    (Browser, &["default browser", "browser default", "browser"]),
    (Terminal, &["default terminal", "terminal"]),
    (Editor, &["default editor", "editor"]),
    (Scaling, &["scaling", "scale", "display scale", "monitor scale"]),
    (Resolution, &["resolution", "refresh rate", "monitor resolution", "hz", "screen resolution"]),
    (Reminders, &["reminder", "reminders", "reminders set"]),
    (ClockStyle, &["clock format", "time format", "24 hour clock", "12 hour clock", "clock"]),
    (Now, &["what time", "time is it", "what time is it", "what date", "what day", "date today"]),
    (Touchscreen, &["touchscreen", "touch screen"]),
    (Touchpad, &["touchpad", "trackpad", "touchpad on", "touchpad off", "touchpad disabled"]),
    (Switched(Switch::Suspend), &["suspend menu", "suspend"]),
];

/// What a question is about, by its words. One of them may have a slip in it.
pub fn topic(question: &str) -> Option<Topic> {
    let text = plain(question).replace("wi-fi", "wifi");
    topic_by(&text).or_else(|| {
        let names = || NAMED.iter().flat_map(|(_, entries)| entries.iter()).flat_map(|entry| entry.split(' '));
        let right = |word: &str| names().find(|name| is_no_word(word) && is_near(word, name)).unwrap_or(word).to_string();
        topic_by(&text.split(' ').map(right).collect::<Vec<_>>().join(" "))
    })
}

/// Words that any question may have, and that ask for nothing more.
const ANY: &str = "what which how is are was were am do does did has have had can could should would will be being been \
    the a an my your our this that these those there it i we you me us one ones of for to with by as and or in on at from \
    now right currently current moment today still already really actually exactly just even ever anyway here again so \
    set setting settings using use used uses active activated enabled disabled running turned switched \
    computer laptop pc machine desktop system omarchy makase \
    please pls thanks thank tell show know see check say says find out let want need \
    got get getting much value kind sort type name named called status state look looks like \
    rn atm u ur r im ive pls plz no not n't off up down left any some all yes ok hey btw whether if about currently";

/// Words for what the sentence about each tells, next to the words in `NAMED`.
/// A question with another word wants to know more: how old the battery is, or
/// when the night light starts.
const TELLS: &[(Topic, &str)] = &[
    (Theme, "scheme applied picked chosen"),
    (Themes, "many installed available there list choose pick from names"),
    (Fonts, "many installed available there list choose pick from names"),
    (Font, "text terminal family"),
    (TextSize, "high size text font big large small letters pt point points px pixels"),
    (Background, "wallpaper picture image desktop behind"),
    (BarPosition, "where side edge top bottom right position screen taskbar panel located hidden visible shown"),
    (BarBackground, "transparent opaque solid see-through glassy background"),
    (DockPosition, "where side edge top bottom right position screen located"),
    (DockVisibility, "when hide hides hidden show shows visible autohide auto-hide always"),
    (Corners, "big round rounded sharp square radius windows window"),
    (Transparency, "see-through transparent opaque solid glassy windows window"),
    (Layout, "tiling tiled floating workspaces windows window new default"),
    (Gaps, "many big high window windows between edge screen size space wide large pixels px"),
    (Animations, "window windows"),
    (Volume, "high low level loud sound audio speakers speaker percent percentage muted volume quiet"),
    (Bluetooth, "blue-tooth on"),
    (Network, "high low level wi-fi wifi wireless internet online connection connected ssid signal strength strong good bad weak cable ethernet offline network reception"),
    (Band, "ghz 5ghz 2.4ghz 2.4 5 6 wi-fi"),
    (Dns, "server servers provider"),
    (Awake, "sleep computer screen keep kept staying"),
    (
        IdleTimes,
        "when long until till before after screen display lock locks locking sleep sleeps itself automatically auto turn turns go goes dark minutes minute seconds time timeout \
         soon start starts kick kicks idle screensaver fast quickly take takes",
    ),
    (Brightness, "high low level screen display monitor bright brightness percent percentage dim dark"),
    (Power, "saver saving performance balanced eco profile mode plan full power"),
    (
        Battery,
        "high low level left remaining remain percent percentage charge charged charging charges full empty long last lasts time hours hour minutes until till juice power plugged in dead dies die \
         run runs unplugged more",
    ),
    (BatteryLimit, "limit charging charge stop stops stopping capped full 80 80%"),
    (Version, "installed release number"),
    (Browser, "default main web"),
    (Terminal, "default main emulator"),
    (Editor, "default main text code"),
    (Scaling, "big high level screen display monitor percent percentage factor zoom"),
    (Resolution, "high screen display monitor monitors screens displays refresh rate hz hertz pixels wide native fps"),
    (Reminders, "many set pending coming upcoming when"),
    (ClockStyle, "12 24 12-hour 24-hour hour format seconds bar show shows am pm"),
    (Now, "time date day week month year clock hour todays today's"),
    (Touchpad, "track-pad touch-pad working"),
    (Touchscreen, "screen working"),
    (Switched(Switch::Bar), "screen top visible hidden shown taskbar"),
    (Switched(Switch::Microphone), "muted unmuted live open hear hot mute listening recording"),
    (Switched(Switch::Speakers), "muted unmuted speakers speaker audio volume mute silent"),
    (Switched(Switch::NightLight), "filter warm screen light"),
    (Switched(Switch::DoNotDisturb), "silenced muted silent quiet paused mode blocked"),
    (Switched(Switch::Screensaver), "saver"),
    (Switched(Switch::Gaps), "window windows"),
    (Switched(Switch::Suspend), "menu system"),
    (Setting("keyboard.caps_lock"), "remapped mapped key"),
    (Setting("input.repeat_rate"), "high low fast slow speed"),
    (Setting("input.repeat_delay"), "long short before"),
    (Setting("input.sensitivity"), "high low fast slow speed sensitive"),
    (Setting("input.touchpad.natural_scroll"), "way"),
    (Setting("general.border_size"), "big thick thin wide windows window border borders"),
    (Setting("general.col.active_border"), "windows window border borders active focused"),
    (Setting("decoration.blur.enabled"), "blurred blurry windows window behind"),
    (Setting("decoration.dim_inactive"), "dimmed inactive unfocused other"),
    (Setting("cursor.zoom_factor"), "big level zoomed screen magnified far"),
];

/// The words of a question that the sentence about its topic is no answer to.
fn beside(text: &str, topic: Topic) -> Vec<&str> {
    let named = NAMED.iter().filter(|(other, _)| *other == topic).flat_map(|(_, entries)| entries.iter().copied());
    let setting = match topic {
        Setting(key) => settings::find(key).map_or("", |setting| setting.name),
        _ => "",
    };
    let tells = TELLS.iter().filter(|(other, _)| *other == topic).map(|(_, words)| *words);
    let known: Vec<&str> = named.chain(tells).chain([ANY, setting]).flat_map(str::split_whitespace).collect();
    let stems: Vec<String> = known.iter().map(|word| stem(&word.to_lowercase())).collect();
    // A switch is on or off. "What does the bar show" asks for more.
    let asks_more = |word: &str| matches!(topic, Switched(_)) && ["what", "which"].contains(&word) && !["state", "status"].iter().any(|word| text.contains(word));
    // These two are for all windows.
    let is_one = matches!(topic, Layout | Transparency) && ["this window", "this app", "the current window"].iter().any(|one| text.contains(one));
    let is_known = |word: &str| {
        let is_listed = known.contains(&word) || stems.contains(&stem(word)) || is_slip(word, &known);
        let is_number = word.chars().all(|c| c.is_ascii_digit() || "%.:x".contains(c));
        !asks_more(word) && (is_listed || is_number) && !(is_one && word == "this")
    };
    text.split(' ').filter(|word| !is_known(word)).collect()
}

/// What the desktop told, and that it is not all that was asked for when the
/// question has words the sentence says nothing about.
pub fn as_far_as(question: &str, topic: Topic, told: &str) -> String {
    let text = plain(question);
    let mut more = beside(&text, topic);
    // What is off has no connection, so that is told too.
    if told.ends_with(" is off.") {
        more.retain(|word| !["connected", "paired", "connection"].contains(word));
    }
    if more.is_empty() {
        told.into()
    } else if crate::cover::names_nothing(&more.join(" ")) {
        format!("Makase cannot tell all of that. {told}")
    } else {
        // "Is my headset connected" is about no network.
        "Makase cannot tell that.".into()
    }
}

fn topic_by(text: &str) -> Option<Topic> {
    let said: Vec<&str> = text.split(' ').collect();
    let stems: Vec<String> = split(text).iter().map(|word| stem(word)).collect();
    // `themes` is another question than `theme`, so an entry that has the
    // very words goes first.
    let mut best: Option<((usize, usize), Topic)> = None;
    for (topic, entries) in NAMED {
        for entry in *entries {
            let words: Vec<&str> = entry.split(' ').collect();
            if !words.iter().all(|word| stems.contains(&stem(word))) {
                continue;
            }
            let exact = words.iter().filter(|word| said.contains(word)).count();
            // The plural of these is the list of them.
            if matches!(topic, Themes | Fonts) && exact < words.len() {
                continue;
            }
            let rank = (words.len(), exact);
            if best.is_none_or(|(held, _)| rank > held) {
                best = Some((rank, *topic));
            }
        }
    }
    best.map(|(_, topic)| topic)
}

/// What an action of the model is about, for a question whose words did not
/// say.
pub fn topic_of(action: &Action) -> Option<Topic> {
    let argv = match action {
        Action::Cmd { argv } => argv,
        Action::Set { key, .. } => {
            return match key.as_str() {
                "general.gaps_in" | "general.gaps_out" => Some(Gaps),
                "idle.lock" | "idle.screensaver" => Some(IdleTimes),
                "audio.volume" => Some(Volume),
                key if key.starts_with("clock.") => Some(ClockStyle),
                key => settings::find(key).filter(|setting| !settings::is_theme_color(setting)).map(|setting| Setting(setting.key)),
            }
        }
        _ => return None,
    };
    if let Some(switch) = Switch::ALL.iter().find(|switch| switch.toggle() == *argv) {
        return Some(if *switch == Switch::Gaps { Gaps } else { Switched(*switch) });
    }
    let line = argv.join(" ");
    let table = [
        ("theme set", Theme),
        ("theme bg", Background),
        ("font set", Font),
        ("display text size", TextSize),
        ("bar position", BarPosition),
        ("bar background", BarBackground),
        ("dock position", DockPosition),
        ("dock autohide", DockVisibility),
        ("hyprland corners", Corners),
        ("hyprland window transparency", Transparency),
        ("hyprland workspace layout", Layout),
        ("hyprland monitor scaling", Scaling),
        ("toggle animations", Animations),
        ("toggle idle", Awake),
        ("toggle touchpad", Touchpad),
        ("toggle touchscreen", Touchscreen),
        ("brightness display", Brightness),
        ("audio output volume", Volume),
        ("bluetooth power", Bluetooth),
        ("network band", Band),
        ("dns", Dns),
        ("powerprofiles", Power),
        ("reminder show", Reminders),
        ("default browser", Browser),
        ("default terminal", Terminal),
        ("default editor", Editor),
        ("launch about", Version),
    ];
    table.iter().find(|(start, _)| after(&line, &[start]).is_some()).map(|(_, topic)| *topic)
}

/// The desktop, for the length of one question.
pub struct Desktop<'a> {
    pub sys: &'a dyn System,
    pub paths: &'a Paths,
    pub lists: &'a Lists,
}

fn length(secs: i64) -> String {
    let some = |n: i64, unit: &str| match n {
        0 => String::new(),
        1 => format!("1 {unit}"),
        n => format!("{n} {unit}s"),
    };
    let all = [some(secs / 3600, "hour"), some(secs % 3600 / 60, "minute"), some(secs % 60, "second")];
    all.iter().filter(|part| !part.is_empty()).cloned().collect::<Vec<_>>().join(" ")
}

impl Desktop<'_> {
    fn run(&self, program: &str, args: &str) -> Option<String> {
        let args: Vec<&str> = args.split(' ').collect();
        let out = self.sys.ask(program, &words(&args)).ok().filter(|out| out.ok)?;
        let text = out.stdout.trim().to_string();
        (!text.is_empty()).then_some(text)
    }

    /// One line from an `omarchy` command that prints how a thing is.
    fn says(&self, args: &str) -> Option<String> {
        self.run("omarchy", args).filter(|text| !text.contains('\n') && text.len() < 200)
    }

    /// The same, but one of these words and nothing else.
    fn one_of(&self, args: &str, known: &[&str]) -> Option<String> {
        self.says(args).filter(|word| known.contains(&word.as_str()))
    }

    fn json(&self, program: &str, args: &str) -> Option<serde_json::Value> {
        serde_json::from_str(&self.run(program, args)?).ok()
    }

    fn setting(&self, key: &str) -> Option<String> {
        settings::now(settings::find(key)?, self.sys, self.paths)
    }

    /// A sentence that is true now, or `None` when the desktop does not say.
    pub fn tells(&self, topic: Topic) -> Option<String> {
        const SIDES: &[&str] = &["top", "bottom", "left", "right"];
        let on = |on: bool| if on { "on" } else { "off" };
        Some(match topic {
            Switched(switch) => format!("{}.", switch.being(switch.is_on(self.sys)?)),
            Setting(key) => {
                let setting = settings::find(key)?;
                format!("{}: {}.", setting.name, settings::now(setting, self.sys, self.paths)?)
            }
            Theme => format!("The theme is {}.", self.says("theme current").filter(|name| name != "Unknown")?),
            Themes if self.lists.themes.is_empty() => return None,
            Themes => {
                let now = self.says("theme current").map_or(String::new(), |now| format!(" The one in use is {now}."));
                format!("{} themes are installed: {}.{now}", self.lists.themes.len(), self.lists.themes.join(", "))
            }
            Fonts if self.lists.fonts.is_empty() => return None,
            Fonts => format!("{} fonts are installed: {}.", self.lists.fonts.len(), self.lists.fonts.join(", ")),
            Font => format!("The font is {}.", self.says("font current")?),
            TextSize => {
                // The lines below it are about GTK and the terminal.
                let text = self.run("omarchy", "display text size")?;
                let size: String = text.lines().next()?.strip_prefix("text size:")?.chars().filter(char::is_ascii_digit).collect();
                if size.is_empty() {
                    return None;
                }
                format!("The text size is {size}.")
            }
            Background => format!("The background is {}.", self.says("theme bg current").filter(|name| name != "Unknown")?),
            BarPosition => {
                let hidden = if Switch::Bar.is_on(self.sys) == Some(false) { ", and hidden" } else { "" };
                format!("The bar is at the {}{hidden}.", self.one_of("bar position", SIDES)?)
            }
            BarBackground => match self.one_of("bar background", &["opaque", "glassy", "none"])?.as_str() {
                "none" => "The bar has no background.".into(),
                kind => format!("The bar background is {kind}."),
            },
            DockPosition => format!("The dock is at the {}.", self.one_of("dock position", SIDES)?),
            DockVisibility => match self.says("dock visibility")?.as_str() {
                "always" => "The dock always shows.".into(),
                "first-app" => "The dock shows until a workspace has a window, then hides.".into(),
                "hidden" => "The dock is hidden until you point at the edge.".into(),
                "off" => "The dock is off.".into(),
                _ => return None,
            },
            Corners => {
                let kind = self.one_of("hyprland corners", &["theme", "sharp", "rounded"]);
                let radius = self.setting("decoration.rounding");
                match (kind.as_deref(), radius) {
                    (Some("theme"), Some(radius)) => format!("The theme sets the window corners, with a radius of {radius} now."),
                    (Some("theme"), None) => "The theme sets the window corners.".into(),
                    (Some(kind), Some(radius)) => format!("Window corners are {kind}, with a radius of {radius}."),
                    (Some(kind), None) => format!("Window corners are {kind}."),
                    (None, Some(radius)) => format!("The corner radius is {radius}."),
                    (None, None) => return None,
                }
            }
            Transparency => format!("Windows are {}.", self.one_of("hyprland window transparency", &["opaque", "transparent", "glassy"])?),
            Layout => format!(
                "New workspaces use the {} layout.",
                self.one_of("hyprland workspace layout default", &["dwindle", "scrolling", "floating"])?
            ),
            Gaps => {
                if Switch::Gaps.is_on(self.sys) == Some(false) {
                    return Some("Window gaps are off.".into());
                }
                let (inner, outer) = (self.setting("general.gaps_in")?, self.setting("general.gaps_out")?);
                format!("Gaps are {inner} between windows and {outer} at the screen edge.")
            }
            Animations => format!("Animations are {}.", on(!flag(self.sys, &["hyprland", "toggle", "enabled", "no-animations"])?)),
            Volume => {
                let volume = self.setting("audio.volume")?;
                let muted = if Switch::Speakers.is_on(self.sys) == Some(true) { ", and muted" } else { "" };
                format!("The volume is {volume}{muted}.")
            }
            // Omarchy waits 2 seconds for an adapter that is not there.
            Bluetooth => format!("Bluetooth is {}.", on(self.sys.has_bluetooth() && flag(self.sys, &["bluetooth", "power", "is-on"])?)),
            Network => {
                let line = self.run("omarchy", "network status")?;
                let mut fields = line.lines().next()?.split('\t');
                // Somebody else gave the network its name.
                let (kind, name) = (fields.next()?, clean(fields.next().unwrap_or("")));
                match (kind, name.as_str()) {
                    ("wifi", name) if !name.is_empty() => match fields.next().filter(|signal| !signal.is_empty()) {
                        Some(signal) => format!("You are on the Wi-Fi network {name}, with a signal of {}%.", signal.trim_end_matches('%')),
                        None => format!("You are on the Wi-Fi network {name}."),
                    },
                    ("ethernet", _) => "You are connected by cable.".into(),
                    ("disconnected", _) => "You are not connected to a network.".into(),
                    _ => return None,
                }
            }
            Band => format!("The Wi-Fi band is {}.", self.one_of("network band", &["auto", "2.4", "5", "6"])?),
            Dns => format!("DNS is set to {}.", self.says("dns")?),
            Awake => match self.json("omarchy", "toggle idle status")?["enabled"].as_bool()? {
                true => "The computer stays awake. It does not lock by itself.".into(),
                false => "Stay awake is off, so the computer locks when idle.".into(),
            },
            IdleTimes => {
                let config = std::fs::read_to_string(self.paths.shell_json()).ok()?;
                let config: serde_json::Value = serde_json::from_str(&config).ok()?;
                let lock = length(config["idle"]["lock"].as_i64().filter(|secs| *secs > 0)?);
                let awake = self.json("omarchy", "toggle idle status").and_then(|status| status["enabled"].as_bool());
                if awake == Some(true) {
                    return Some(format!("Stay awake is on, so the screen does not lock by itself. Without it, it locks after {lock}."));
                }
                match config["idle"]["screensaver"].as_i64().filter(|secs| *secs > 0) {
                    Some(secs) if Switch::Screensaver.is_on(self.sys) != Some(false) => {
                        format!("The screen locks after {lock}, and the screensaver starts after {}.", length(secs))
                    }
                    _ => format!("The screen locks after {lock}."),
                }
            }
            Brightness => {
                let level = self.says("brightness display")?;
                let level: u32 = level.trim_end_matches('%').parse().ok()?;
                format!("The screen is at {level}% brightness.")
            }
            Power => {
                let profile = self.run("powerprofilesctl", "get")?;
                match profile.as_str() {
                    "power-saver" | "balanced" | "performance" => format!("The power profile is {profile}."),
                    _ => return None,
                }
            }
            Battery => {
                let text = self.run("omarchy", "battery status --shell")?;
                let field = |name: &str| {
                    text.lines()
                        .find_map(|line| line.strip_prefix(name)?.strip_prefix('\t'))
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                };
                let percent = field("percentage")?.trim_end_matches('%');
                let (state, time) = (field("state").unwrap_or(""), field("time"));
                match (state, time) {
                    ("discharging", Some(time)) => format!("The battery is at {percent}%, with {time} left."),
                    ("charging", Some(time)) => format!("The battery is at {percent}% and full in {time}."),
                    ("charging", None) => format!("The battery is at {percent}% and charging."),
                    _ => format!("The battery is at {percent}%."),
                }
            }
            BatteryLimit => match self.says("battery limit status")?.as_str() {
                "on" => "The battery stops charging at its limit.".into(),
                "off" => "The battery charges all the way.".into(),
                "once" => "The battery charges all the way this once, then keeps to its limit.".into(),
                "unsupported" => "This computer has no charge limit for the battery.".into(),
                _ => return None,
            },
            Version => format!("This is Omarchy {}.", self.says("version")?),
            Browser => format!("The default browser is {}.", self.says("default browser")?),
            Terminal => format!("The default terminal is {}.", self.says("default terminal")?),
            Editor => format!("The default editor is {}.", self.says("default editor")?),
            Scaling => format!(
                "The display scaling is {}.",
                self.says("hyprland monitor scaling").filter(|scale| scale.parse::<f64>().is_ok())?
            ),
            Resolution => {
                let monitors = self.json("hyprctl", "monitors -j")?;
                let one = |monitor: &serde_json::Value| {
                    let (name, wide, high) = (monitor["name"].as_str()?, monitor["width"].as_u64()?, monitor["height"].as_u64()?);
                    Some(format!("{name} is {wide} by {high} at {} Hz", monitor["refreshRate"].as_f64()?.round()))
                };
                let all: Vec<String> = monitors.as_array()?.iter().filter_map(one).collect();
                if all.is_empty() {
                    return None;
                }
                format!("{}.", all.join(", and "))
            }
            Reminders => match self.json("omarchy", "reminder show --json")?["count"].as_u64()? {
                0 => "No reminders are set.".into(),
                1 => "One reminder is set. To see it, type: show the reminders".into(),
                n => format!("{n} reminders are set. To see them, type: show the reminders"),
            },
            ClockStyle => {
                let format = self.says("bar get omarchy.clock format")?;
                let hours = if format.contains("AP") || format.contains("ap") { "12-hour" } else { "24-hour" };
                let seconds = if format.contains("ss") { ", with seconds" } else { "" };
                format!("The bar has a {hours} clock{seconds}.")
            }
            Now => {
                let out = self.sys.run("date", &words(&["+%H:%M on %A, %-d %B %Y"])).ok().filter(|out| out.ok)?;
                let now = out.stdout.trim();
                if now.is_empty() {
                    return None;
                }
                format!("It is {now}.")
            }
            Touchpad | Touchscreen => {
                let kind = if topic == Touchpad { "touchpad" } else { "touchscreen" };
                self.says(&format!("hw {kind}"))?;
                let off = self.paths.home.join(format!(".local/state/omarchy/toggles/hypr/{kind}-disabled-name")).exists();
                format!("The {kind} is {}.", on(!off))
            }
        })
    }

    /// What was asked about, for when it could not be read.
    pub fn called(topic: Topic) -> String {
        match topic {
            Switched(Switch::Microphone) => "whether the microphone is muted".into(),
            Switched(Switch::Speakers) => "whether the sound is muted".into(),
            Switched(Switch::NightLight) => "whether the night light is on".into(),
            Switched(Switch::DoNotDisturb) => "whether do not disturb is on".into(),
            Switched(Switch::Screensaver) => "whether the screensaver is on".into(),
            Switched(Switch::Suspend) => "whether Suspend is in the system menu".into(),
            Switched(Switch::Bar) | BarPosition => "where the bar is".into(),
            Switched(Switch::Gaps) | Gaps => "the window gaps".into(),
            Switched(Switch::Square) => "the shape of a window on its own".into(),
            Setting(key) => settings::find(key).map_or_else(|| "that setting".into(), |setting| format!("this setting: {}", setting.name)),
            other => match other {
                Theme => "the theme",
                Themes => "the themes",
                Fonts => "the fonts",
                Font => "the font",
                TextSize => "the text size",
                Background => "the background",
                BarBackground => "the bar background",
                DockPosition => "where the dock is",
                DockVisibility => "when the dock shows",
                Corners => "the window corners",
                Transparency => "how transparent windows are",
                Layout => "the workspace layout",
                Animations => "whether animations are on",
                Volume => "the volume",
                Bluetooth => "whether Bluetooth is on",
                Network => "the network",
                Band => "the Wi-Fi band",
                Dns => "the DNS setting",
                Awake => "whether the computer stays awake",
                IdleTimes => "when the screen locks",
                Brightness => "the brightness of this screen",
                Power => "the power profile",
                Battery => "a battery on this computer",
                BatteryLimit => "the charge limit",
                Version => "the version of Omarchy",
                Browser => "the default browser",
                Terminal => "the default terminal",
                Editor => "the default editor",
                Scaling => "the display scaling",
                Resolution => "the resolution",
                Reminders => "the reminders",
                ClockStyle => "the clock",
                Now => "the time",
                Touchpad => "the touchpad",
                Touchscreen => "the touchscreen",
                _ => "that",
            }
            .into(),
        }
    }
}

/// For a wording that no phrase of `ask.wifi_password` fits.
pub const PASSWORD: &str = "Type \"wifi password\" to see the one for the Wi-Fi you are on.";

pub const ABOUT: &str = "Type a change in plain words, such as \"bar at the bottom\", \"night light on\" or \"bind super+y to youtube\". \
    You can also ask how something is set, or which key does something. /settings lists what Makase can change.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::{temp_paths, FakeSystem};

    const KEYS: &str = include_str!("../tests/fixtures/keys-4.6.2.txt");

    /// A desktop that answers the way Omarchy 4.6.2 did in a virtual machine.
    fn desktop() -> (FakeSystem, Paths, Lists) {
        let sys = FakeSystem::default();
        for (line, out) in [
            ("omarchy theme current", "Tokyo Night\n"),
            ("omarchy font current", "JetBrainsMono Nerd Font\n"),
            ("omarchy theme bg current", "Sunset Lake\n"),
            (
                "omarchy display text size",
                "text size: 12 (default) px\ngtk text-scaling-factor: 1.0\nterminal font: 9 pt\n",
            ),
            ("omarchy bar position", "top\n"),
            ("omarchy bar background", "none\n"),
            ("omarchy dock position", "bottom\n"),
            ("omarchy dock visibility", "first-app\n"),
            ("omarchy hyprland corners", "theme\n"),
            ("omarchy hyprland window transparency", "opaque\n"),
            ("omarchy hyprland workspace layout default", "dwindle\n"),
            ("omarchy toggle nightlight --status", "{\"enabled\":false,\"temperature\":null}\n"),
            ("omarchy-shell notifications isDnd", "off\n"),
            ("omarchy toggle idle status", "{\"enabled\":false}\n"),
            ("omarchy brightness display", "60%\n"),
            ("powerprofilesctl get", "balanced\n"),
            ("omarchy battery status --shell", "percentage\t82\nstate\tdischarging\ntime\t4h 10m\n"),
            ("omarchy network status", "wifi\tHome\t70\t5180\n"),
            ("omarchy version", "4.6.2-1\n"),
            ("omarchy default browser", "chrome\n"),
            ("omarchy default terminal", "foot\n"),
            ("omarchy dns", "DHCP\n"),
            ("omarchy hyprland monitor scaling", "1.25\n"),
            ("omarchy reminder show --json", "{\"count\":0,\"reminders\":[]}\n"),
            ("omarchy bar get omarchy.clock format", "dddd HH:mm\n"),
            ("omarchy hw touchpad", "elan-touchpad\n"),
            ("omarchy audio output sink", "alsa_output.pci\n"),
            ("env LC_ALL=C pactl get-sink-mute alsa_output.pci", "Mute: no\n"),
            ("wpctl get-volume @DEFAULT_AUDIO_SINK@", "Volume: 0.45\n"),
            ("wpctl get-volume @DEFAULT_AUDIO_SOURCE@", "Volume: 1.00 [MUTED]\n"),
            ("hyprctl getoption general:gaps_in -j", "{\"option\":\"general:gaps_in\",\"css\":\"5 5 5 5\",\"set\":true}"),
            (
                "hyprctl getoption general:gaps_out -j",
                "{\"option\":\"general:gaps_out\",\"css\":\"10 10 10 10\",\"set\":true}",
            ),
            ("hyprctl getoption general:border_size -j", "{\"option\":\"general:border_size\",\"int\":2,\"set\":true}"),
            ("hyprctl getoption decoration:rounding -j", "{\"option\":\"decoration:rounding\",\"int\":0,\"set\":true}"),
            (
                "hyprctl getoption decoration:blur:enabled -j",
                "{\"option\":\"decoration:blur:enabled\",\"bool\":true,\"set\":true}",
            ),
            ("hyprctl getoption input:kb_layout -j", "{\"option\":\"input:kb_layout\",\"str\":\"us\",\"set\":true}"),
            (
                "hyprctl getoption input:kb_options -j",
                "{\"option\":\"input:kb_options\",\"str\":\"caps:escape\",\"set\":true}",
            ),
            ("hyprctl getoption input:repeat_rate -j", "{\"option\":\"input:repeat_rate\",\"int\":40,\"set\":true}"),
            ("hyprctl getoption input:touchpad:natural_scroll -j", "{\"option\":\"x\",\"bool\":true,\"set\":true}"),
            ("hyprctl getoption input:touchpad:tap-to-click -j", "{\"option\":\"x\",\"bool\":true,\"set\":true}"),
            ("hyprctl getoption misc:vrr -j", "{\"option\":\"misc:vrr\",\"int\":0,\"set\":false}"),
            ("hyprctl monitors -j", "[{\"name\":\"eDP-1\",\"width\":2880,\"height\":1800,\"refreshRate\":120.002}]"),
            ("date +%H:%M on %A, %-d %B %Y", "14:05 on Thursday, 24 December 2026\n"),
        ] {
            sys.reply(line, out);
        }
        // Nothing hidden, no flag for off set.
        for flag in ["screensaver-off", "suspend-off", "bar-off"] {
            sys.fail(&format!("omarchy toggle enabled {flag}"), "");
        }
        for flag in ["window-no-gaps", "single-window-aspect-ratio", "no-animations"] {
            sys.fail(&format!("omarchy hyprland toggle enabled {flag}"), "");
        }
        let paths = temp_paths();
        std::fs::create_dir_all(&paths.omarchy_dir).unwrap();
        std::fs::write(paths.shell_json(), "{\"idle\":{\"lock\":300,\"screensaver\":150}}").unwrap();
        let lists = Lists {
            themes: vec!["Nord".into(), "Tokyo Night".into()],
            fonts: vec!["JetBrainsMono Nerd Font".into()],
        };
        (sys, paths, lists)
    }

    /// The answer the words alone lead to. `None` is left to the model.
    fn reply(question: &str) -> Option<String> {
        let (sys, paths, lists) = desktop();
        let desk = Desktop {
            sys: &sys,
            paths: &paths,
            lists: &lists,
        };
        match asked(question) {
            Asked::Change => panic!("{question}: taken for a change"),
            Asked::State => topic(question).and_then(|topic| Some(as_far_as(question, topic, &desk.tells(topic)?))),
            Asked::Key(chord) => Some(key_does(&chord, KEYS)),
            Asked::KeysFor(what) | Asked::HowTo(what) => keys_for(&what, KEYS),
            Asked::Makase => Some(ABOUT.into()),
            Asked::Password => Some(PASSWORD.into()),
            Asked::What => None,
        }
    }

    #[test]
    fn the_weather_of_another_place_is_a_question() {
        for question in [
            "weather on mars",
            "Weather in Paris",
            "weather in san francisco please",
            "weather in the hague",
            "weather paris",
            "weather forecast",
            "weather tomorrow please",
            "weather on friday",
            "weather this weekend",
            "weather for the next week",
            "forecast for tomorrow",
            "weather forecast for paris",
            "will it rain tomorrow",
        ] {
            assert_eq!((asked(question), topic(&plain(question))), (Asked::State, None), "{question}");
        }
        for order in [
            "weather in the bar",
            "weather widget",
            "put the weather in the bar",
            "weather off",
            "weather off please",
            "weather on please",
            "weather to the left",
            "weather on the left",
            "weather at the top",
            "weather on top",
            "weather next to the clock",
            "weather hidden",
            "weather in celsius",
            "weather on super w",
            "weather on super+w",
            "weather location berlin",
            "weather and open firefox",
            "weather in paris and open firefox",
        ] {
            assert_eq!(asked(order), Asked::Change, "{order}");
        }
    }

    /// Somebody else gave the network its name, so it may have letters in it that nobody sees.
    #[test]
    fn a_network_is_named_without_hidden_letters() {
        let (sys, paths, lists) = desktop();
        sys.reply("omarchy network status", "wifi\tCa\u{202e}f\u{200b}e\t70\t5180\n");
        let desk = Desktop {
            sys: &sys,
            paths: &paths,
            lists: &lists,
        };
        assert_eq!(desk.tells(Topic::Network).unwrap(), "You are on the Wi-Fi network Cafe, with a signal of 70%.");
    }

    #[test]
    fn questions_get_true_answers() {
        let mut wrong = Vec::new();
        for (question, answer) in [
            ("what theme am i using", "The theme is Tokyo Night."),
            ("what theme is this", "The theme is Tokyo Night."),
            ("which themes do i have", "2 themes are installed: Nord, Tokyo Night. The one in use is Tokyo Night."),
            ("is bluetooth on?", "Bluetooth is on."),
            ("what's my volume at", "The volume is 45%."),
            ("how loud is it", "The volume is 45%."),
            ("is the volume muted", "The sound is on."),
            ("how much battery do i have left", "The battery is at 82%, with 4h 10m left."),
            ("is the night light on", "The night light is off."),
            ("which font is this", "The font is JetBrainsMono Nerd Font."),
            ("what are my gaps set to", "Gaps are 5 between windows and 10 at the screen edge."),
            ("are gaps on?", "Gaps are 5 between windows and 10 at the screen edge."),
            ("gap size?", "Gaps are 5 between windows and 10 at the screen edge."),
            ("what does super+k do", "SUPER + K: Keybindings."),
            ("what is bound to super+shift+y", "SUPER + SHIFT + Y: YouTube."),
            ("what's bound to super+f", "SUPER + F: Full screen."),
            ("what does super+return do?", "SUPER + RETURN: Terminal."),
            ("is super+ctrl+y taken", "SUPER + CTRL + Y does nothing yet."),
            ("what key opens the browser", "Browser: SUPER SHIFT + RETURN or SUPER SHIFT + B"),
            ("which key is the app launcher", "Apps: SUPER ALT + SPACE"),
            ("what opens youtube", "YouTube: SUPER SHIFT + Y"),
            ("what shortcut takes a screenshot", "Screenshot: PRINT or SUPER CTRL ALT + C"),
            ("how do i take a screenshot", "Screenshot: PRINT or SUPER CTRL ALT + C"),
            ("how do i close a window", "Close window: SUPER + W or SUPER + Q"),
            ("how do i switch workspaces", "Switch to workspace 1: SUPER + 1, and so on"),
            ("how do i move a window to another workspace", "Move window to workspace 1: SUPER SHIFT + 1, and so on"),
            ("which wifi am i on", "You are on the Wi-Fi network Home, with a signal of 70%."),
            ("am i on wifi", "You are on the Wi-Fi network Home, with a signal of 70%."),
            ("am i in performance mode", "The power profile is balanced."),
            ("which power profile is active", "The power profile is balanced."),
            ("what version of omarchy is this", "This is Omarchy 4.6.2-1."),
            ("how bright is the screen", "The screen is at 60% brightness."),
            ("what brightness am i on", "The screen is at 60% brightness."),
            ("is my mic muted?", "The microphone is muted."),
            (
                "when does the screen lock",
                "The screen locks after 5 minutes, and the screensaver starts after 2 minutes 30 seconds.",
            ),
            (
                "how long until it locks",
                "The screen locks after 5 minutes, and the screensaver starts after 2 minutes 30 seconds.",
            ),
            ("what time is it", "It is 14:05 on Thursday, 24 December 2026."),
            ("do i have any reminders set", "No reminders are set."),
            ("did i set a reminder", "No reminders are set."),
            ("what's the default browser", "The default browser is chrome."),
            ("what's my scale set to", "The display scaling is 1.25."),
            ("is do not disturb on", "Do not disturb is off."),
            ("what's the resolution of this monitor", "eDP-1 is 2880 by 1800 at 120 Hz."),
            ("is the dock hidden", "The dock shows until a workspace has a window, then hides."),
            ("where is the dock", "The dock is at the bottom."),
            ("where is the bar", "The bar is at the top."),
            ("what's my keyboard layout", "Keyboard layout: us."),
            ("is caps lock remapped", "Caps Lock: escape."),
            ("what is caps lock set to", "Caps Lock: escape."),
            ("are animations on", "Animations are on."),
            ("is the touchpad disabled?", "The touchpad is on."),
            ("is blur enabled?", "Blur behind windows: on."),
            ("how big is the border", "Window border width: 2."),
            ("what's the corner radius", "The theme sets the window corners, with a radius of 0 now."),
            ("is tap to click on", "Tap to click: on."),
            ("is natural scrolling on", "Natural scrolling on the touchpad: on."),
            ("how fast is the key repeat", "Key repeat rate: 40."),
            ("what's the text size", "The text size is 12."),
            ("what is my dns", "DNS is set to DHCP."),
            ("is stay awake on", "Stay awake is off, so the computer locks when idle."),
            ("what is the clock format", "The bar has a 24-hour clock."),
            ("is vrr on", "Variable refresh rate: off."),
            ("what's my wallpaper", "The background is Sunset Lake."),
            ("What\u{2019}s my wallpaper?", "The background is Sunset Lake."),
            ("show the current theme", "The theme is Tokyo Night."),
            ("current font", "The font is JetBrainsMono Nerd Font."),
            ("current gaps", "Gaps are 5 between windows and 10 at the screen edge."),
            ("bluetooth on?", "Bluetooth is on."),
            ("what can you do", ABOUT),
            // Around the question is only how it is asked.
            ("May I ask which theme I am using?", "The theme is Tokyo Night."),
            ("could you please check whether the microphone is muted", "The microphone is muted."),
            ("whats my batt at", "The battery is at 82%, with 4h 10m left."),
            ("how do i take a screenshot with the keyboard", "Screenshot: PRINT or SUPER CTRL ALT + C"),
            // The name of the network is no answer. The card reads the plain wordings.
            ("whats the wifi pw here", PASSWORD),
            ("what's my wifi password", PASSWORD),
            // What is told is less than what was asked for, or nothing of it.
            (
                "how fast is my internet",
                "Makase cannot tell all of that. You are on the Wi-Fi network Home, with a signal of 70%.",
            ),
            ("how old is the battery", "Makase cannot tell all of that. The battery is at 82%, with 4h 10m left."),
        ] {
            let got = reply(question);
            if got.as_deref() != Some(answer) {
                wrong.push(format!("{question}: {got:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_question_about_something_else_gets_no_answer_from_here() {
        for question in [
            "what time is it in tokyo",
            "What time is it in New York?",
            "what's the time in london",
            "time in tokyo",
            "tell me the time in paris",
            "what time does the sun set",
            "what time is the match",
            "what day is christmas",
            "what time is it tokyo",
            "what's 17 times 23",
            "what is 17 x 23?",
            "17 times 23",
            "17*23",
            "what's 17*23",
            "how much is 5 plus 3",
            "calculate 12 / 4",
            "what is 20% of 50",
            "20 percent of 80",
            "how many notifications do i have",
            "who are the notifications from",
        ] {
            // A word on its own is left to the model.
            let wanted = if question == "17*23" { Asked::Change } else { Asked::What };
            assert_eq!(asked(question), wanted, "{question}");
        }
        for question in [
            "what time is it",
            "what time is it now",
            "what's the time",
            "what's the date",
            "what's the date today",
            "what day is it today",
            "what day of the week is it",
            "waht time is it",
            "what tiem is it",
            "do you have the time",
            "what's today's date",
            "what is todays date",
            "whats todays date",
            "what time is it, makase",
            "what's the exact time",
            "what's the time again",
            "what time is it actually",
            "what time is it on my laptop",
            "what time is it on my computer",
            "what time format do i use",
            "what time is it right now please",
            "are notifications on",
            "why am i not getting notifications",
            "what wifi am i on",
            "what time does the screen lock",
        ] {
            assert_ne!(asked(question), Asked::What, "{question}");
        }
        for request in [
            "show the time in the bar",
            "show the time in 24 hour format",
            "show time in am/pm",
            "show the time in am pm",
            "show the time in 12h",
            "time in am/pm",
            "show time in 24h",
            "show the time in military time",
            "volume 50",
            "gaps 5 and 10",
            "set gaps to 5 over 10",
            "bar at the top",
            "remind me in 5 minutes",
            "nord",
        ] {
            assert_eq!(asked(request), Asked::Change, "{request}");
        }
    }

    #[test]
    fn a_key_makase_has_no_name_for_is_looked_up_all_the_same() {
        for key in ["pause", "break", "help", "clear", "cancel"] {
            let Asked::Key(chord) = asked(&format!("what does super+{key} do")) else {
                panic!("{key}")
            };
            assert_eq!(key_does(&chord, &format!("SUPER + {}  → Music\n", key.to_uppercase())), format!("SUPER + {key}: Music."));
            assert_eq!(key_does(&chord, "SUPER + K  → Keybindings\n"), format!("SUPER + {key} is not in the list of keybindings."));
        }
        for question in [
            "what does super + pause do",
            "what does super pause do",
            "What does super plus pause do?",
            "what does super-pause do",
            "is win pause taken",
            "what is super pause bound to",
            "what does super pause open",
            "what's bound to super pause",
            "what is super+pause mapped to",
            "what's super pause",
            "what key is super pause",
            "what happens when i press super pause",
            "what does super pause bring up",
            "which app does super pause open",
            "is super pause bound to anything",
        ] {
            assert_eq!(asked(question), Asked::Key("SUPER + pause".into()), "{question}");
        }
    }

    #[test]
    fn a_word_after_a_modifier_is_not_always_a_key() {
        for question in [
            "is the super key remapped",
            "what is the super key",
            "why is my ctrl key not working",
            "are alt and super swapped",
            "is shift broken",
            "is alt stuck",
            "what does the super button do",
            "what does super key do",
            "is ctrl still broken",
            "what is the super key bound to",
            "what does the shift key open",
            "what does shift do",
            "what does super + , do",
            "what happens when i press the super key",
            "is the super key bound to anything",
            "does shift work",
        ] {
            assert!(!matches!(asked(question), Asked::Key(_)), "{question}: {:?}", asked(question));
            let said = reply(question).unwrap_or_default();
            assert!(!said.contains("does nothing"), "{question}: {said}");
        }
        for (question, answer) in [
            ("what does super k do", "SUPER + K: Keybindings."),
            ("what does win+k do", "SUPER + K: Keybindings."),
            ("what does super+, do", "SUPER + COMMA: Dismiss, invoke, or focus last notification."),
            ("what is super+~", "SUPER + GRAVE: Toggle Quake console."),
            ("what does super+`?", "SUPER + GRAVE: Toggle Quake console."),
            ("what does super+comma do", "SUPER + COMMA: Dismiss, invoke, or focus last notification."),
            ("what does super+. do", "SUPER + PERIOD does nothing yet."),
            ("what does shift+e do", "SHIFT + E does nothing yet."),
            ("what does super alt space do", "SUPER + ALT + SPACE: Apps."),
            ("what does super+f13 do", "SUPER + F13 does nothing yet."),
            ("is super+kp_enter taken", "SUPER + kp_enter does nothing yet."),
            ("is ctrl+xf86audioplay taken", "CTRL + xf86audioplay does nothing yet."),
        ] {
            assert_eq!(reply(question).as_deref(), Some(answer), "{question}");
        }
    }

    #[test]
    fn what_the_words_do_not_settle_is_left_open() {
        for question in [
            "what's my ip address",
            "is there an update for omarchy",
            "how do i lock the screen",
            "who wrote linux",
            "what is a workspace",
        ] {
            assert_eq!(reply(question), None, "{question}");
        }
    }

    #[test]
    fn a_desktop_that_does_not_answer_is_not_made_up() {
        let (sys, paths, lists) = (FakeSystem::default(), temp_paths(), Lists::default());
        let desk = Desktop {
            sys: &sys,
            paths: &paths,
            lists: &lists,
        };
        for (topic, _) in NAMED {
            // These two read how a command ends, and a stand-in ends well.
            // The switches have a test of their own.
            if !matches!(topic, Bluetooth | Animations | Switched(_) | Gaps) {
                assert_eq!(desk.tells(*topic), None, "{topic:?}");
            }
            assert!(!Desktop::called(*topic).is_empty());
        }
    }

    #[test]
    fn bluetooth_is_off_without_an_adapter_and_omarchy_is_not_asked() {
        let (sys, paths, lists) = desktop();
        let desk = Desktop {
            sys: &sys,
            paths: &paths,
            lists: &lists,
        };
        assert_eq!(desk.tells(Bluetooth).unwrap(), "Bluetooth is on.");
        sys.calls.borrow_mut().clear();
        sys.no_bluetooth.set(true);
        assert_eq!(desk.tells(Bluetooth).unwrap(), "Bluetooth is off.");
        assert!(sys.calls.borrow().is_empty());
    }

    #[test]
    fn orders_stay_orders() {
        for order in [
            "turn on the night light",
            "can you turn on the night light?",
            "could you make the bar smaller",
            "will you please mute the mic",
            "how about tokyo night",
            "what about a darker theme",
            "why don't you move the bar down",
            "when i type hide the pointer",
            "when idle for 10 minutes lock the screen",
            "where the bar is put the dock",
            "do not disturb",
            "do not disturb on",
            "have the bar at the bottom",
            "don't lock the screen",
            "whichever theme is dark",
            "show the reminders",
            "nord",
            "iso date on the clock",
            "nord?",
            "bar at the bottom?",
            "show the bar",
            "tell me in 5 minutes to call mom",
        ] {
            assert_eq!(asked(order), Asked::Change, "{order}");
        }
    }

    #[test]
    fn how_to_keeps_what_was_asked() {
        assert_eq!(asked("How do I move the bar to the bottom?"), Asked::HowTo("move the bar to the bottom".into()));
        assert_eq!(asked("is there a way to hide the dock"), Asked::HowTo("hide the dock".into()));
        assert_eq!(asked("can i change the font"), Asked::HowTo("change the font".into()));
    }

    #[test]
    fn a_key_is_named_only_for_the_very_same_thing() {
        let cmd = |line: &str| Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        };
        let keys = |line: &str| shortcut(&cmd(line), KEYS).map(|(_, keys)| keys);
        assert_eq!(keys("system lock").as_deref(), Some("SUPER CTRL + L"));
        assert_eq!(keys("toggle bar hidden").as_deref(), Some("SUPER SHIFT + SPACE"));
        assert_eq!(keys("hyprland window close all").as_deref(), Some("CTRL ALT + DELETE"));
        assert_eq!(keys("bar position top"), None);
        assert_eq!(keys("theme set Nord"), None);
        assert_eq!(shortcut(&cmd("system lock"), ""), None);
    }

    #[test]
    fn actions_name_what_they_are_about() {
        let cmd = |line: &str| Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        };
        assert_eq!(topic_of(&cmd("toggle nightlight")), Some(Switched(Switch::NightLight)));
        assert_eq!(topic_of(&cmd("bar position top")), Some(BarPosition));
        assert_eq!(topic_of(&cmd("system lock")), None);
        for setting in settings::SETTINGS {
            let action = Action::Set {
                key: setting.key.into(),
                to: "on".into(),
            };
            assert!(topic_of(&action).is_some(), "{}", setting.key);
        }
    }
}

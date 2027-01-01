//! Requests that open several things, or say more around a name than a phrase
//! has room for: "I should like the file manager, the calculator and Firefox",
//! "gotta do some math, calculator pls", "Firefox Spotify and Obsidian".
//!
//! The words are taken apart into names, and each name becomes a short order of
//! its own, such as "open firefox". The cards read those. So nothing is opened
//! here that "open" and the name alone would not open. A word that is no name
//! and not in a list here ends it, and the request goes on to the model.

use crate::hints::{close_edge, open_edge};

/// What a short order comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Names {
    /// It opens something.
    Opens,
    /// An app that runs, and its window can be moved.
    Runs,
    Nothing,
}

/// What asks for something to be open. The longest one counts.
const VERBS: &[&str] = &[
    "open",
    "open up",
    "open me",
    "open up my",
    "launch",
    "start",
    "start up",
    "start with",
    "fire up",
    "boot up",
    "load up",
    "load",
    "run",
    "pull up",
    "bring up",
    "pop open",
    "pop up",
    "get",
    "get me",
    "give me",
    "show me",
    "i need",
    "i want",
    "i will need",
    "ill need",
    "i would like",
    "id like",
    "i should like",
    "id love",
    "need",
    "want",
    "have",
    "opening",
    "launching",
    "starting",
];
/// These move a window that is there.
const MOVES: &[&str] = &["put", "move", "send", "throw", "stick", "keep", "have", "i want", "place"];
const BETWEEN: &[&str] = &["and", "then", "plus", "&", "+", "also", "with", "next", "followed", "by", "as", "well", "along", "both", "alongside", "together"];
const AROUND: &[&str] = &[
    "the", "a", "an", "my", "our", "some", "me", "up", "too", "please", "pls", "plz", "app", "apps", "window", "program", "open", "opened", "running", "for", "now", "thanks",
    "there", "first", "quickly", "real", "quick", "to", "start", "right", "away", "ready",
];
/// With one of these in front the order may be for later, or for not at all.
const LATER: &[&str] = &[
    "dont", "do not", "not", "never", "no", "when", "whenever", "if", "until", "till", "unless", "after", "before", "every", "always", "later", "tomorrow", "tonight", "once",
    "while", "instead", "except", "without", "stop", "close", "quit", "kill", "install", "uninstall", "remove", "delete", "remind", "bind", "key", "shortcut", "login", "startup",
    "boot", "default", "which", "what", "why", "how", "where", "who", "says", "called", "press", "hit", "minutes", "minute", "hour", "hours", "seconds",
];
/// What an aim starts with: "time to relax, open Spotify".
const AIMS: &[&str] = &[
    "time to", "time for", "need to", "gotta", "got to", "have to", "want to", "wanna", "going to", "gonna", "about to", "i should like to", "i would like to", "id like to",
    "i need to", "i want to", "i have to", "i gotta", "im going to", "im gonna", "i am going to", "im about to", "lets", "let us", "let me", "i need some", "im bored", "im hungry",
    "i feel like", "feel like", "ready to", "trying to", "im trying to", "work time", "game time", "break time", "movie night", "im", "i am", "its", "it is", "my", "i",
];
const PLACES: &[&str] = &["workspace", "desktop", "ws", "space"];

/// The short orders that come to the same as a request, in their order. `None`
/// when a word is left. `names` tells what "open" and some words open.
pub fn orders(request: &str, names: &dyn Fn(&str) -> Names, is_order: &dyn Fn(&str) -> bool) -> Option<Vec<String>> {
    let words = words(request);
    if words.len() < 2 {
        return None;
    }
    // Everything in front of the verb is what it is for.
    for at in 0..words.len() {
        let (lead, rest) = words.split_at(at);
        let verb = verb(rest, VERBS);
        let moves = self::verb(rest, MOVES);
        let after_mark = lead.last().is_some_and(|word| word == ",");
        if verb == 0 && moves == 0 && !(at == 0 || after_mark) {
            continue;
        }
        if !is_aim(lead, is_order) {
            continue;
        }
        if let Some(orders) = placed(&rest[moves..], names, moves > 0) {
            return Some(orders);
        }
        let Some((all, place)) = items(&rest[verb..], names) else { continue };
        // A name alone is for the phrases, unless it has an aim in front.
        if all.len() == 1 && verb == 0 && lead.is_empty() {
            continue;
        }
        let go = place.map(|place| format!("go to {place}"));
        return Some(go.into_iter().chain(all.into_iter().map(|name| format!("open {name}"))).collect());
    }
    None
}

/// The words in small letters, and each mark between two parts as a word.
fn words(request: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in request.split_whitespace() {
        let bare = close_edge(open_edge(word));
        if bare.is_empty() {
            // "Steam + Signal" and "Steam / Signal".
            out.push(if word == "+" || word == "&" { "and".into() } else { ",".into() });
            continue;
        }
        let small = bare.to_lowercase();
        // An address keeps its dots, and "I'd" is "id".
        out.push(small.replace(['\'', '\u{2019}'], ""));
        if word.ends_with([',', '.', ';', ':', '!', '?']) {
            out.push(",".into());
        }
    }
    while out.last().is_some_and(|last| last == ",") {
        out.pop();
    }
    out
}

/// How many words the longest of these takes at the start.
fn verb(words: &[String], verbs: &[&str]) -> usize {
    let long = |verb: &&str| {
        let all: Vec<&str> = verb.split(' ').collect();
        (words.len() > all.len() && all.iter().zip(words).all(|(one, other)| one == other)).then_some(all.len())
    };
    verbs.iter().filter_map(long).max().unwrap_or(0)
}

/// True for nothing, and for words that only say what the rest is for.
fn is_aim(lead: &[String], is_order: &dyn Fn(&str) -> bool) -> bool {
    let said: Vec<&str> = lead.iter().map(String::as_str).filter(|word| *word != ",").collect();
    if said.is_empty() {
        return true;
    }
    let text = said.join(" ");
    let starts = |aim: &&str| text == **aim || text.starts_with(&format!("{aim} "));
    // An order in front would be lost.
    AIMS.iter().any(|aim| starts(&aim)) && !said.iter().any(|word| LATER.contains(word)) && !is_order(&text)
}

/// The names in these words, and the workspace they are for. `None` if there is
/// more in them.
fn items(words: &[String], names: &dyn Fn(&str) -> Names) -> Option<(Vec<String>, Option<String>)> {
    let (words, place) = place(words);
    let (mut all, mut at) = (Vec::<String>::new(), 0);
    while at < words.len() {
        // A name first, as in "the terminal and My Notes".
        if let Some((name, long)) = name(&words[at..], names) {
            if !all.contains(&name) {
                all.push(name);
            }
            at += long;
            continue;
        }
        let verb = verb(&words[at..], VERBS);
        let is_between = |word: &String| word == "," || BETWEEN.contains(&word.as_str()) || AROUND.contains(&word.as_str());
        match &words[at] {
            _ if verb > 0 => at += verb,
            word if is_between(word) => at += 1,
            _ => return None,
        }
    }
    (!all.is_empty()).then_some((all, place))
}

/// The longest name at the start of these words, and how many it takes.
fn name(words: &[String], names: &dyn Fn(&str) -> Names) -> Option<(String, usize)> {
    const LONGEST: usize = 4;
    (1..=words.len().min(LONGEST)).rev().find_map(|long| {
        let said = &words[..long];
        let edge = |word: &String| word == "," || BETWEEN.contains(&word.as_str()) || AROUND.contains(&word.as_str());
        if said.iter().any(|word| word == ",") || edge(&said[0]) || edge(&said[long - 1]) && long > 1 {
            return None;
        }
        let name = said.join(" ");
        (names(&name) != Names::Nothing).then_some((name, long))
    })
}

/// The words without "on workspace 3" at their end, and that place.
fn place(words: &[String]) -> (&[String], Option<String>) {
    let plain: Vec<&str> = words.iter().map(String::as_str).collect();
    let is_new = |word: &str| ["another", "new", "empty", "fresh", "free", "different", "separate"].contains(&word);
    let found = match plain[..] {
        [.., "on" | "in" | "to" | "onto", "the", place, n] | [.., "on" | "in" | "to" | "onto", "my", place, n] if PLACES.contains(&place) && is_number(n) => {
            Some((4, format!("workspace {n}")))
        }
        [.., "on" | "in" | "to" | "onto", place, n] if PLACES.contains(&place) && is_number(n) => Some((3, format!("workspace {n}"))),
        [.., "on" | "in" | "to" | "onto", "a" | "an", "new", "empty", place] if PLACES.contains(&place) => Some((5, "an empty workspace".into())),
        [.., "on" | "in" | "to" | "onto", "a" | "an" | "its", new, place] if is_new(new) && PLACES.contains(&place) => Some((4, "an empty workspace".into())),
        [.., "on" | "in" | "to" | "onto", "another", place] if PLACES.contains(&place) => Some((3, "an empty workspace".into())),
        _ => None,
    };
    match found {
        Some((long, place)) if long < words.len() => (&words[..words.len() - long], Some(place)),
        _ => (words, None),
    }
}

fn is_number(word: &str) -> bool {
    crate::slot::number_word(word).is_some() || word.len() < 3 && word.bytes().all(|byte| byte.is_ascii_digit())
}

/// "Put Spotify on workspace 5", "Steam on workspace 2 and Signal on 3". A
/// window that is there moves. An app that does not run opens there, which goes
/// for one only, as the workspace in use changes for it.
fn placed(words: &[String], names: &dyn Fn(&str) -> Names, moves: bool) -> Option<Vec<String>> {
    let mut all: Vec<(String, String)> = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let word = words[at].as_str();
        if let Some((name, long)) = name(&words[at..], names) {
            at += long;
            let rest: Vec<&str> = words[at..].iter().map(String::as_str).filter(|word| *word != "the").collect();
            let skipped = usize::from(words.get(at).is_some_and(|word| word == "the") || words.get(at + 1).is_some_and(|word| word == "the"));
            let (n, long) = match rest[..] {
                ["on" | "in" | "to" | "onto", place, "number", n, ..] if PLACES.contains(&place) && is_number(n) => (n, 4),
                ["on" | "in" | "to" | "onto", place, n, ..] if PLACES.contains(&place) && is_number(n) => (n, 3),
                ["on" | "in" | "to" | "onto", n, ..] if !all.is_empty() && is_number(n) => (n, 2),
                _ => return None,
            };
            all.push((name, n.to_string()));
            at += long + skipped;
        } else if word == "," || BETWEEN.contains(&word) || AROUND.contains(&word) {
            at += 1;
        } else {
            return None;
        }
    }
    let runs = |name: &String| names(name) == Names::Runs;
    match &all[..] {
        [] => None,
        // Who opens one wants a new window there, and the phrases know that.
        [(name, n)] if moves && !runs(name) => Some(vec![format!("go to workspace {n}"), format!("open {name}")]),
        [(name, n)] if moves => Some(vec![format!("move {name} to workspace {n}")]),
        [(name, n)] => Some(vec![format!("go to workspace {n}"), format!("open {name}")]),
        all if all.iter().all(|(name, _)| runs(name)) => Some(all.iter().map(|(name, n)| format!("move {name} to workspace {n}")).collect()),
        _ => None,
    }
}

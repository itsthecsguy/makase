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
    "can i have",
    "would it be possible to have",
    "is it possible to have",
    "could i have",
    "may i have",
    "might i have",
    "can i get",
    "could i get",
    "lets have",
    "let me have",
    "opening",
    "launching",
    "starting",
];
/// These move a window that is there.
const MOVES: &[&str] = &["put", "move", "send", "throw", "stick", "keep", "have", "i want", "place", "bring", "pull", "shift", "drag"];
const BETWEEN: &[&str] = &["and", "then", "plus", "also", "with", "along", "both", "alongside", "together"];
const AROUND: &[&str] = &[
    "the",
    "a",
    "an",
    "my",
    "our",
    "some",
    "me",
    "up",
    "too",
    "app",
    "apps",
    "window",
    "program",
    "open",
    "opened",
    "running",
    "for",
    "now",
    "thanks",
    "there",
    "first",
    "quickly",
    "real",
    "quick",
    "start",
    "right",
    "away",
    "ready",
    "programme",
    "going",
];
/// Which apps are of such a kind. "Spotify Firefox terminal" is three things.
const OF_A_KIND: &[(&str, &[&str])] = &[
    ("terminal", &["kitty", "alacritty", "ghostty", "foot", "wezterm", "konsole"]),
    (
        "browser",
        &[
            "firefox",
            "chromium",
            "chrome",
            "google chrome",
            "brave",
            "zen",
            "edge",
            "vivaldi",
            "opera",
            "librewolf",
            "helium",
            "tor",
            "qutebrowser",
        ],
    ),
    (
        "editor",
        &[
            "code", "vscode", "vs code", "zed", "cursor", "sublime", "vim", "nvim", "neovim", "emacs", "helix", "nano", "gedit",
        ],
    ),
    ("file manager", &["files", "nautilus", "dolphin", "thunar", "yazi", "ranger"]),
    ("music", &["spotify", "rhythmbox", "strawberry", "tidal", "cmus", "ncspot"]),
];
/// A kind of program. "The kitty terminal" and "firefox browser" are one app.
const KINDS: &[&str] = &[
    "terminal",
    "browser",
    "editor",
    "web browser",
    "text editor",
    "code editor",
    "file manager",
    "music player",
    "music app",
];
/// With one of these in front the order may be for later, or for not at all.
const LATER: &[&str] = &[
    "dont",
    "do not",
    "not",
    "never",
    "no",
    "when",
    "whenever",
    "if",
    "until",
    "till",
    "unless",
    "after",
    "before",
    "every",
    "always",
    "later",
    "tomorrow",
    "tonight",
    "once",
    "while",
    "instead",
    "except",
    "without",
    "stop",
    "close",
    "quit",
    "kill",
    "install",
    "uninstall",
    "remove",
    "delete",
    "remind",
    "bind",
    "key",
    "shortcut",
    "login",
    "startup",
    "boot",
    "default",
    "which",
    "what",
    "why",
    "how",
    "where",
    "who",
    "says",
    "called",
    "press",
    "hit",
    "minutes",
    "minute",
    "hour",
    "hours",
    "seconds",
];
/// What an aim starts with: "time to relax, open Spotify".
const AIMS: &[&str] = &[
    "time to",
    "can someone",
    "can anyone",
    "can somebody",
    "could someone",
    "set me up",
    "time for",
    "need to",
    "gotta",
    "got to",
    "have to",
    "want to",
    "wanna",
    "going to",
    "gonna",
    "about to",
    "i should like to",
    "i would like to",
    "id like to",
    "i need to",
    "i want to",
    "i have to",
    "i gotta",
    "im going to",
    "im gonna",
    "i am going to",
    "im about to",
    "lets",
    "let us",
    "let me",
    "i need some",
    "im bored",
    "im hungry",
    "i feel like",
    "feel like",
    "alright",
    "ok",
    "okay",
    "so",
    "well",
    "right",
    "yo",
    "hmm",
    "get to work",
    "get going",
    "get started",
    "work",
    "good morning",
    "morning",
    "back to work",
    "ready to",
    "trying to",
    "im trying to",
    "work time",
    "game time",
    "break time",
    "movie night",
    "im",
    "i am",
    "its",
    "it is",
    "my",
    "i",
];
/// What many apps have. "Firefox settings" is not Firefox and the settings.
const PARTS: &[&str] = &[
    "settings",
    "preferences",
    "config",
    "configuration",
    "downloads",
    "documents",
    "music",
    "videos",
    "photos",
    "pictures",
    "notes",
    "messages",
    "mail",
    "email",
    "inbox",
    "calendar",
    "maps",
    "home",
    "desktop",
    "trash",
    "bin",
    "apps",
    "store",
    "menu",
    "chat",
    "messenger",
    "tab",
    "help",
    "wifi",
    "network",
    "bluetooth",
    "sound",
    "battery",
];
const PLACES: &[&str] = &["workspace", "desktop", "ws", "space"];

/// The short orders that come to the same as a request, in their order. `None`
/// when a word is left. `names` tells what "open" and some words open.
pub fn orders(request: &str, names: &dyn Fn(&str) -> Names, is_order: &dyn Fn(&str) -> bool) -> Option<Vec<String>> {
    let words = words(request);
    if let Some(orders) = told(request, &words, names) {
        return Some(orders);
    }
    // "Default editor vscode" sets one.
    if words.len() > MOST || words.iter().any(|word| word == "default") {
        return None;
    }
    // "The calculator" says no more than "calculator".
    if let [article, rest @ ..] = &words[..] {
        let name = rest.join(" ");
        if ["the", "my", "a", "an"].contains(&article.as_str()) && !rest.is_empty() && names(&name) != Names::Nothing {
            return Some(vec![if ALONE.contains(&name.as_str()) { format!("open my {name}") } else { name }]);
        }
    }
    if let [word] = &words[..] {
        return ALONE.contains(&word.as_str()).then(|| vec![format!("open my {word}")]);
    }
    if let Some(name) = wanted(&words) {
        return (names(name) != Names::Nothing).then(|| vec![format!("open {name}")]);
    }
    let goes = ["open", "go to", "switch to", "start", "make", "create", "give me", "i need", "get me"];
    let to = verb(&words, &goes);
    if let (true, Some((place, rest))) = (to > 0, new_place(&words[to..])) {
        let (all, _) = items(rest, names)?;
        return Some([format!("go to {place}")].into_iter().chain(all.into_iter().map(|name| format!("open {name}"))).collect());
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
        // "I have Firefox open" tells how it is.
        if rest[0] == "have" && lead.last().is_some_and(|word| ["i", "we"].contains(&word.as_str())) {
            return None;
        }
        // "Code open Firefox" is left of "I want to code open Firefox".
        let is_joined = |at: &usize| rest[at - 1] == "," || BETWEEN.contains(&rest[at - 1].as_str());
        if verb == 0 && moves == 0 && (1..rest.len()).any(|at| self::verb(&rest[at..], VERBS) > 0 && !is_joined(&at)) {
            continue;
        }
        if let Some(orders) = several(&rest[verb..], names).filter(|_| verb > 0) {
            return Some(orders);
        }
        // "Move the terminal to workspace 3" is for one that is there.
        let is_there = moves > 0 && ["move", "send", "bring", "pull", "shift", "drag"].contains(&rest[0].as_str());
        if let Some(orders) = placed(&rest[moves..], names, moves > 0).filter(|orders| !is_there || orders[0].starts_with("move ")) {
            return Some(orders);
        }
        let Some((all, place)) = items(&rest[verb..], names) else { continue };
        // A name alone is for the phrases, unless it has an aim in front. What is
        // run is a program and no site.
        if all.len() == 1 && (verb == 0 && lead.is_empty() || rest[0] == "run") {
            continue;
        }
        // "Open Spotify and move it there" is for the window it has.
        if let ([name], Some(n)) = (&all[..], place.as_deref().and_then(|place| place.strip_prefix("workspace "))) {
            if moves_it(rest) && names(name) == Names::Runs {
                return Some(vec![format!("move {name} to workspace {n}")]);
            }
        }
        let go = place.map(|place| format!("go to {place}"));
        return Some(go.into_iter().chain(all.into_iter().map(|name| format!("open {name}"))).collect());
    }
    None
}

/// One thing with a sentence around it: "where did my browser go, bring it back
/// up", "open my bank, rabobank.nl", "what is the capital of Peru, look it up".
fn told(request: &str, words: &[String], names: &dyn Fn(&str) -> Names) -> Option<Vec<String>> {
    let parts: Vec<Vec<&str>> = words
        .split(|word| word == ",")
        .map(|part| part.iter().map(String::as_str).collect())
        .filter(|part: &Vec<&str>| !part.is_empty())
        .collect();
    if words.len() > MOST || parts.is_empty() {
        return None;
    }
    let one = looked_up(&parts)
        .or_else(|| lost(&parts, names))
        .or_else(|| at_an_address(request, &parts))
        .or_else(|| said_again(&parts))
        .or_else(|| on_the_web(&parts, names))?;
    Some(vec![one])
}

/// What opens a thing, as the first word of an order.
const OPENS: &[&str] = &["open", "show", "go", "get", "take", "bring", "visit", "pull", "load", "launch", "start", "put", "browse"];

/// "What is the capital of Peru, look it up".
fn looked_up(parts: &[Vec<&str>]) -> Option<String> {
    const ASKS: &[&str] = &["what", "whats", "who", "whos", "when", "where", "how", "which", "why", "is", "are", "does", "did", "can"];
    const OWN: &[&str] = &["my", "this", "here", "me", "have", "had", "left", "it"];
    let [question, order] = parts else { return None };
    let order: Vec<&str> = order
        .iter()
        .copied()
        .filter(|word| !["can", "could", "you", "for", "me", "and", "just"].contains(word))
        .collect();
    let seeks = matches!(
        order[..],
        ["look" | "search", "it" | "that", "up"] | ["google" | "search", "it" | "that"] | ["look" | "search", "it" | "that", "up" | "on", "online" | "google"]
    );
    (seeks && question.len() > 2 && ASKS.contains(&question[0]) && !question.iter().any(|word| OWN.contains(word))).then(|| format!("search the web for {}", question.join(" ")))
}

/// "Where did my browser go, bring it back up" and "I lost the spreadsheet
/// somewhere, find it". A window that is there comes to the front.
fn lost(parts: &[Vec<&str>], names: &dyn Fn(&str) -> Names) -> Option<String> {
    const LOST: &[&[&str]] = &[
        &["where", "did"],
        &["where", "has"],
        &["where", "is"],
        &["where", "are"],
        &["wheres"],
        &["where", "tf", "is"],
        &["what", "happened", "to"],
        &["i", "lost"],
        &["ive", "lost"],
        &["i", "have", "lost"],
        &["i", "cant", "find"],
        &["i", "cannot", "find"],
        &["i", "cant", "see"],
    ];
    const BEHIND: &[&str] = &[
        "go",
        "gone",
        "went",
        "window",
        "app",
        "somewhere",
        "now",
        "disappear",
        "disappeared",
        "vanished",
        "is",
        "has",
        "again",
        "anymore",
    ];
    // The rest says no more than that it should come back, or how it was.
    const TELLS: &[&str] = &["i", "it", "its", "ive", "they", "theyre", "we", "somebody", "someone"];
    const ENDS: &[&str] = &[
        "close",
        "quit",
        "kill",
        "stop",
        "remove",
        "delete",
        "uninstall",
        "empty",
        "hide",
        "not",
        "dont",
        "never",
        "move",
        "send",
    ];
    const BACK: &[&str] = &[
        "bring", "get", "find", "show", "give", "put", "pull", "open", "it", "them", "back", "up", "me", "again", "to", "the", "front", "can", "could", "you", "for", "and", "that",
    ];
    let [question, rest @ ..] = parts else { return None };
    let fits = |part: &Vec<&str>| !part.iter().any(|word| ENDS.contains(word)) && (TELLS.contains(&part[0]) || part.iter().all(|word| BACK.contains(word)));
    if rest.is_empty() || !rest.iter().all(fits) {
        return None;
    }
    let is_gone = question.last().is_some_and(|last| ["gone", "vanished", "disappeared"].contains(last));
    let start = LOST.iter().find(|start| question.starts_with(start)).map(|start| start.len()).or(is_gone.then_some(0))?;
    let thing: Vec<&str> = question[start..]
        .iter()
        .copied()
        .skip_while(|word| ["the", "my", "a", "all", "our"].contains(word))
        .collect();
    let end = thing.iter().rposition(|word| !BEHIND.contains(word))? + 1;
    let name = thing[..end].join(" ");
    // A second terminal is not the one that was lost.
    if name.starts_with("terminal") || name == "console" {
        return Some("go to the terminal window".into());
    }
    // "Open the browser" makes a second window, and the lost one is the first.
    if KINDS.contains(&name.as_str()) {
        return Some(format!("go to the {name}"));
    }
    match names(&name) {
        Names::Runs => Some(format!("go to {name}")),
        Names::Opens => Some(format!("open {name}")),
        Names::Nothing => None,
    }
}

/// "Get me to the page of the tax office, belastingdienst.nl". The address says
/// all of it.
fn at_an_address(request: &str, parts: &[Vec<&str>]) -> Option<String> {
    const MORE: &[&str] = &["and", "then", "from", "in", "about", "with", "or", "not", "dont", "to-do", "send", "close"];
    let mut found = request.split_whitespace().filter_map(|word| {
        let bare = close_edge(open_edge(word));
        crate::apps::address(bare).map(|_| bare)
    });
    let (address, None) = (found.next()?, found.next()) else { return None };
    let small = address.to_lowercase();
    let is_last = parts
        .last()
        .is_some_and(|last| last.first().is_some_and(|first| *first == small) && last.len() == 1 || parts.len() == 1 && last.last() == Some(&small.as_str()));
    let first = &parts[0];
    let plain = parts.len() <= 2 && OPENS.contains(&first[0]) && first.len() < 12 && !first.iter().any(|word| MORE.contains(word));
    (is_last && plain).then(|| format!("open {address}"))
}

/// "Open my documents, the folder with the bills in it" says twice what to open.
fn said_again(parts: &[Vec<&str>]) -> Option<String> {
    let [order, again] = parts else { return None };
    let kind = ["folder", "one", "site", "website", "page", "app", "program", "thing", "place"];
    let is_same = matches!(again[..], ["the" | "that", what, "with" | "of" | "where" | "that" | "for" | "i", _, ..] if kind.contains(&what));
    let ends = again
        .iter()
        .any(|word| VERBS.contains(word) && *word != "have" || LATER.contains(word) && *word != "where" || *word == "and");
    (is_same && !ends && ["open", "show", "go"].contains(&order[0])).then(|| order.join(" "))
}

/// "Open a guitar tuner in the browser" and "show me cat videos".
fn on_the_web(parts: &[Vec<&str>], names: &dyn Fn(&str) -> Names) -> Option<String> {
    let [words] = parts else { return None };
    const OWN: &[&str] = &[
        "the",
        "my",
        "our",
        "these",
        "those",
        "this",
        "that",
        "all",
        "last",
        "latest",
        "new",
        "and",
        "your",
        "downloaded",
        "link",
        "file",
        "page",
        "tab",
        "window",
    ];
    let text = |words: &[&str]| (!words.is_empty() && words.len() < 8 && !words.iter().any(|word| OWN.contains(word))).then(|| words.join(" "));
    if let ["show", "me", what @ .., "videos" | "clips"]
    | ["watch" | "play" | "find", what @ .., "videos" | "clips"]
    | ["i", "want", "to", "watch", what @ .., "videos" | "clips"] = &words[..]
    {
        let what = what.strip_prefix(&["some"]).or_else(|| what.strip_prefix(&["me"])).unwrap_or(what);
        return text(what).map(|what| format!("search youtube for {what} {}", words[words.len() - 1]));
    }
    let ["open" | "start" | "launch", "a" | "an" | "the" | "some", what @ ..] = &words[..] else {
        return None;
    };
    let what = match what {
        [what @ .., "in" | "on", "the" | "my", "browser" | "web" | "internet"] | [what @ .., "online"] => what,
        _ => return None,
    };
    text(what).filter(|what| names(what) == Names::Nothing).map(|what| format!("search the web for {what}"))
}

/// More words than this are no list of names.
const MOST: usize = 30;
/// Words that are too plain for the phrases to take them for an app. With
/// nothing beside them there is not much else they could be.
const ALONE: &[&str] = &["mail", "email", "code", "notes", "messages", "calendar"];

/// What people want to do, and the kind of app for it: "I want to write a
/// letter", "something to edit pictures with".
const WANTED: &[(&[&str], &[&str], &str)] = &[
    (
        &["write", "writing", "compose", "type", "draft", "make", "create", "work"],
        &["letter", "letters", "document", "documents", "essay", "report", "resume", "cv", "paper", "book"],
        "word processor",
    ),
    (
        &["edit", "editing", "crop", "retouch", "fix", "touch"],
        &["photo", "photos", "picture", "pictures", "image", "images", "pic", "pics"],
        "photo editor",
    ),
    (
        &["make", "create", "edit", "start", "work", "do", "for"],
        &["spreadsheet", "spreadsheets", "budget"],
        "spreadsheet",
    ),
    (
        &["make", "create", "edit", "work", "prepare", "for"],
        &["presentation", "presentations", "slides", "slideshow"],
        "presentation",
    ),
    (&["edit", "editing", "cut", "trim"], &["video", "videos", "clip", "clips", "movie"], "video editor"),
    (
        &["do", "calculate", "work", "add"],
        &["math", "maths", "sum", "sums", "calculation", "calculations", "numbers"],
        "calculator",
    ),
    (&["take", "write", "jot", "make", "taking"], &["note", "notes"], "notes"),
    (&["play", "playing"], &["game", "games"], "steam"),
    (&["send", "write", "check", "read"], &["email", "emails", "mail"], "my email"),
    (&["check", "read", "see", "answer"], &["messages", "texts"], "my messages"),
];

/// The app for what somebody wants to do, if the request says that and no more.
fn wanted(words: &[String]) -> Option<&'static str> {
    const AROUND: &[&str] = &[
        "i",
        "use",
        "that",
        "want",
        "wanna",
        "need",
        "to",
        "id",
        "like",
        "should",
        "would",
        "have",
        "gotta",
        "got",
        "must",
        "a",
        "an",
        "some",
        "my",
        "the",
        "new",
        "something",
        "app",
        "program",
        "for",
        "with",
        "in",
        "let",
        "me",
        "lets",
        "open",
        "where",
        "can",
        "do",
        "down",
        "quick",
        "on",
        "up",
        "am",
        "im",
        "going",
        "gonna",
        "time",
        "of",
        "please",
        ",",
        "few",
    ];
    WANTED.iter().find_map(|(verbs, things, name)| {
        let is = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
        let fits = is(verbs) && is(things);
        let is_all = || {
            words
                .iter()
                .map(String::as_str)
                .all(|word| AROUND.contains(&word) || verbs.contains(&word) || things.contains(&word))
        };
        (fits && is_all()).then_some(*name)
    })
}

/// "Two terminals" and "3 browser windows".
fn several(words: &[String], names: &dyn Fn(&str) -> Names) -> Option<Vec<String>> {
    let [n, rest @ ..] = words else { return None };
    let n: usize = crate::slot::number_word(n).unwrap_or(n).parse().ok().filter(|n| (2..=4).contains(n))?;
    let rest: Vec<&str> = rest
        .iter()
        .map(String::as_str)
        .filter(|word| !["new", "more", "separate", "please"].contains(word))
        .collect();
    let name = match rest[..] {
        [name, "windows"] => name,
        [names] => names.strip_suffix('s')?,
        _ => return None,
    };
    (!PARTS.contains(&name) && names(name) != Names::Nothing).then(|| vec![format!("open {name}"); n])
}

/// The words in small letters, and each mark between two parts as a word.
fn words(request: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in request.split_whitespace() {
        let bare = close_edge(open_edge(word));
        // "Steam + Signal" and "Steam / Signal".
        if bare.chars().all(|c| !c.is_alphanumeric()) {
            out.push(",".into());
            continue;
        }
        let small = bare.to_lowercase();
        // An address keeps its dots, and "I'd" is "id".
        out.push(small.replace(['\'', '\u{2019}'], ""));
        if word.ends_with([',', '.', ';', ':', '!', '?']) {
            out.push(",".into());
        }
    }
    out.retain(|word| !["please", "pls", "plz"].contains(&word.as_str()));
    if out.last().is_some_and(|last| last == "go") {
        out.pop();
    }
    // Tiles are side by side anyway.
    for end in [
        &["side", "by", "side"][..],
        &["next", "to", "each", "other"],
        &["next", "to", "it"],
        &["next", "to", "that"],
        &["beside", "it"],
    ] {
        if out.len() > end.len() && out.ends_with(&end.iter().map(|word| String::from(*word)).collect::<Vec<_>>()) {
            out.truncate(out.len() - end.len());
            // "And put my notes next to it" opens them.
            let puts = |at: usize| at > 0 && out[at] == "put" && ["and", "then", ","].contains(&out[at - 1].as_str());
            if let Some(at) = (0..out.len()).rfind(|at| puts(*at)) {
                out.remove(at);
            }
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
    AIMS.iter().any(starts) && !said.iter().any(|word| LATER.contains(word)) && !is_order(&text)
}

/// The names in these words, and the workspace they are for. `None` if there is
/// more in them.
fn items(words: &[String], names: &dyn Fn(&str) -> Names) -> Option<(Vec<String>, Option<String>)> {
    let (words, place) = place(words);
    let words = &words[..words.len() - purpose(words)];
    let (mut all, mut at) = (Vec::<String>::new(), 0);
    // True right behind a name.
    let mut beside = false;
    // Where the last name ended.
    let mut end = None;
    while at < words.len() {
        // A name first, as in "the terminal and My Notes".
        if let Some((name, long)) = name(&words[at..], names) {
            let is_part = |name: &String| name.split(' ').next_back().is_some_and(|last| PARTS.contains(&last));
            if end == Some(at) && (is_part(&name) || all.last().is_some_and(is_part)) {
                return None;
            }
            at += long;
            end = Some(at);
            let before = all.last().filter(|_| beside);
            match before {
                Some(before) if KINDS.contains(&name.as_str()) && is_of(before, &name) => {}
                // "Terminal btop" may be one thing.
                Some(before) if KINDS.contains(&before.as_str()) => return None,
                _ if all.contains(&name) => {}
                _ => all.push(name),
            }
            beside = true;
            continue;
        }
        // "Two terminals and Firefox".
        if let [n, names_of, ..] = &words[at..] {
            let n: Option<usize> = crate::slot::number_word(n).unwrap_or(n).parse().ok().filter(|n| (2..=4).contains(n));
            let name = names_of.strip_suffix('s').filter(|name| !PARTS.contains(name) && names(name) != Names::Nothing);
            if let (Some(n), Some(name)) = (n, name) {
                all.extend(vec![name.to_string(); n]);
                (at, beside) = (at + 2, false);
                continue;
            }
        }
        let verb = verb(&words[at..], VERBS);
        let is_between = |word: &String| word == "," || BETWEEN.contains(&word.as_str()) || AROUND.contains(&word.as_str());
        match &words[at] {
            _ if verb > 0 => at += verb,
            word if is_between(word) => {
                // "I need a browser open Firefox" goes on about the browser.
                beside &= !(word == "," || BETWEEN.contains(&word.as_str()));
                at += 1;
            }
            _ => return None,
        }
    }
    (!all.is_empty()).then_some((all, place))
}

/// True for Firefox and "web browser".
fn is_of(app: &str, kind: &str) -> bool {
    OF_A_KIND.iter().any(|(of, apps)| kind.contains(of) && apps.contains(&app))
}

/// How many words at the end say what it is for: "for my homework".
fn purpose(words: &[String]) -> usize {
    const WHOSE: &[&str] = &["my", "our", "this", "work", "school", "class", "homework"];
    let is_plain = |word: &String| {
        let word = word.as_str();
        !LATER.contains(&word) && !VERBS.contains(&word) && !["and", "then", ","].contains(&word) && !is_number(word)
    };
    let is_start = |at: &usize| words[*at] == "for" && words.get(at + 1).is_some_and(|next| WHOSE.contains(&next.as_str()));
    let count = (1..words.len()).find(is_start).map_or(0, |at| words.len() - at);
    if count <= 4 && words[words.len() - count..].iter().all(is_plain) {
        count
    } else {
        0
    }
}

/// The longest name at the start of these words, and how many it takes.
fn name(words: &[String], names: &dyn Fn(&str) -> Names) -> Option<(String, usize)> {
    const LONGEST: usize = 4;
    (1..=words.len().min(LONGEST)).rev().find_map(|long| {
        let said = &words[..long];
        // "To code" says what it is for.
        let edge = |word: &String| word == "," || word == "to" || BETWEEN.contains(&word.as_str()) || AROUND.contains(&word.as_str());
        // "Keep the calculator open" asks for no Google Keep.
        if said.iter().any(|word| word == "," || word == "keep") || edge(&said[0]) || edge(&said[long - 1]) && long > 1 {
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
        Some((long, place)) if long < words.len() => {
            // "Open Spotify and move it to workspace 4".
            let words = &words[..words.len() - long];
            let words = match words {
                [before @ .., and, verb, it] if it == "it" && ["and", "then"].contains(&and.as_str()) && !before.is_empty() && MOVES.contains(&verb.as_str()) => before,
                words => words,
            };
            (words, Some(place))
        }
        _ => (words, None),
    }
}

/// True for "and move it" in these words.
fn moves_it(words: &[String]) -> bool {
    words
        .windows(3)
        .any(|three| ["and", "then"].contains(&three[0].as_str()) && MOVES.contains(&three[1].as_str()) && three[2] == "it")
}

/// "A new workspace and", and what comes behind it.
fn new_place(words: &[String]) -> Option<(&'static str, &[String])> {
    let plain: Vec<&str> = words.iter().map(String::as_str).collect();
    let long = match plain[..] {
        ["a" | "an", "new", "empty", place, ..] if PLACES.contains(&place) => 4,
        ["a" | "an", "new" | "empty" | "fresh" | "free", place, ..] if PLACES.contains(&place) => 3,
        ["another", place, ..] if PLACES.contains(&place) => 2,
        _ => return None,
    };
    let rest = &words[long..];
    (!rest.is_empty()).then_some(("an empty workspace", rest))
}

fn is_number(word: &str) -> bool {
    crate::slot::number_word(word).is_some() || word.len() < 3 && word.bytes().all(|byte| byte.is_ascii_digit())
}

/// "Put Spotify on workspace 5", "Steam on workspace 2 and Signal on 3". A
/// window that is there moves. An app that does not run opens there, which goes
/// for one only, as the workspace in use changes for it.
fn placed(words: &[String], names: &dyn Fn(&str) -> Names, moves: bool) -> Option<Vec<String>> {
    let mut all: Vec<(String, String)> = Vec::new();
    // "Firefox and Spotify to workspace 5" has one place for both.
    let mut waiting: Vec<String> = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let word = words[at].as_str();
        if let Some((name, long)) = name(&words[at..], names) {
            at += long;
            waiting.push(name);
            let (rest, ends): (Vec<&str>, Vec<usize>) = (at..words.len())
                .filter(|at| !["the", "over"].contains(&words[*at].as_str()))
                .map(|at| (words[at].as_str(), at + 1))
                .unzip();
            let (n, long) = match rest[..] {
                ["on" | "in" | "to" | "onto", place, "number", n, ..] if PLACES.contains(&place) && is_number(n) => (n, 4),
                ["on" | "in" | "to" | "onto", place, n, ..] if PLACES.contains(&place) && is_number(n) => (n, 3),
                ["on" | "in" | "to" | "onto", n, ..] if is_number(n) => (n, 2),
                ["and" | ",", ..] if moves => continue,
                _ => return None,
            };
            all.extend(waiting.drain(..).map(|name| (name, n.to_string())));
            at = ends[long - 1];
        } else if word == "," || BETWEEN.contains(&word) || AROUND.contains(&word) {
            at += 1;
        } else {
            return None;
        }
    }
    if !waiting.is_empty() {
        return None;
    }
    let runs = |name: &String| names(name) == Names::Runs;
    match &all[..] {
        [] => None,
        [(name, n)] if moves && !runs(name) => Some(vec![format!("go to workspace {n}"), format!("open {name}")]),
        [(name, n)] if moves => Some(vec![format!("move {name} to workspace {n}")]),
        [_] => None,
        all if all.iter().all(|(name, _)| runs(name)) => Some(all.iter().map(|(name, n)| format!("move {name} to workspace {n}")).collect()),
        _ => None,
    }
}

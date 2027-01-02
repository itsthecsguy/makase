//! Which screen a request names: "the external monitor", "the dell", "the old one".
//!
//! A size, a rate and a turn are for the screen in use. With another one named, the
//! same words are read as if that one were in use, and the plan says its name.

use crate::cards::Value;
use crate::screen;
use crate::slot::Took;
use crate::system::{App, Job, News, Output, System};
use serde_json::Value as Json;
use std::io;
use std::ops::Range;

const SCREENS: &[&str] = &["screen", "monitor", "display"];
/// Each of these is a screen of its own.
const SHOWS: &[&str] = &["tv", "telly", "television", "projector", "beamer"];
/// The one that is not in use.
const OTHER: &[&str] = &["other", "second", "2nd", "secondary", "extra", "additional", "next"];
/// The screen of the laptop.
const OWN: &[&str] = &["laptop", "laptops", "internal", "builtin", "built-in"];
/// What people call a screen that is not the one of the laptop.
const OUTSIDE: &[&str] = &[
    "external",
    "old",
    "new",
    "big",
    "bigger",
    "large",
    "desk",
    "office",
    "wide",
    "ultrawide",
    "gaming",
    "vertical",
    "plugged-in",
    "connected",
    "ext",
];
/// The plugs, and how Hyprland starts the name of a screen on one.
const PLUGS: &[(&str, &str)] = &[
    ("hdmi", "hdmi"),
    ("vga", "vga"),
    ("dvi", "dvi"),
    ("displayport", "dp"),
    ("dp", "dp"),
    ("usb-c", "dp"),
    ("usbc", "dp"),
];
const MAKERS: &[&str] = &[
    "dell",
    "lg",
    "samsung",
    "acer",
    "asus",
    "benq",
    "aoc",
    "eizo",
    "philips",
    "viewsonic",
    "iiyama",
    "lenovo",
    "hp",
    "msi",
    "gigabyte",
    "sony",
    "huawei",
    "xiaomi",
];

/// What a request calls a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Called<'a> {
    Other,
    Own,
    Outside,
    Left,
    Right,
    Plug(&'a str),
    Maker(&'a str),
    /// As Hyprland calls it, such as `dp-1`.
    Name(&'a str),
}

/// A screen, as far as it takes to tell which one is meant.
struct One {
    name: String,
    about: String,
    at: i64,
    in_use: bool,
}

impl One {
    fn is_own(&self) -> bool {
        ["eDP", "LVDS", "DSI"].iter().any(|plug| self.name.starts_with(plug))
    }
}

fn all(sys: &dyn System) -> Option<Vec<One>> {
    let said: Vec<Json> = serde_json::from_str(&sys.hypr("j/monitors").ok()?).ok()?;
    let one = |from: &Json| {
        Some(One {
            name: from["name"].as_str()?.into(),
            about: ["description", "make", "model"].map(|key| from[key].as_str().unwrap_or_default().to_lowercase()).join(" "),
            at: from["x"].as_i64().unwrap_or(0),
            in_use: from["focused"] == true,
        })
    };
    Some(said.iter().filter_map(one).collect())
}

/// Where the words name a screen, with the article before it.
fn named<'a>(words: &[&'a str]) -> Option<(Range<usize>, Called<'a>)> {
    let called = |word: &'a str| match word {
        _ if OTHER.contains(&word) => Some(Called::Other),
        _ if OWN.contains(&word) => Some(Called::Own),
        _ if OUTSIDE.contains(&word) => Some(Called::Outside),
        "left" => Some(Called::Left),
        "right" => Some(Called::Right),
        _ if MAKERS.contains(&word) => Some(Called::Maker(word)),
        _ => PLUGS.iter().find(|(plug, _)| *plug == word).map(|(_, starts)| Called::Plug(starts)),
    };
    let is_article = |at: usize| ["the", "my", "that", "this", "our"].contains(&words[at]);
    let from = |at: usize| if at > 0 && is_article(at - 1) { at - 1 } else { at };
    (0..words.len()).find_map(|at| {
        let word = words[at];
        let next = words.get(at + 1).copied().unwrap_or_default();
        if SHOWS.contains(&word) {
            return Some((from(at)..at + 1, Called::Outside));
        }
        // "DP-1" and "HDMI-A-1".
        let is_name = word.contains('-') && word.ends_with(|c: char| c.is_ascii_digit()) && PLUGS.iter().any(|(_, plug)| word.starts_with(plug)) || word.starts_with("edp-");
        if is_name {
            let end = at + 1 + usize::from(SCREENS.contains(&next));
            return Some((from(at)..end, Called::Name(word)));
        }
        let which = called(word)?;
        // "The big external monitor" and "the old vga one".
        let more = called(next).filter(|_| words.get(at + 2).is_some_and(|last| SCREENS.contains(last) || *last == "one"));
        let end = at + 1 + usize::from(more.is_some());
        let which = match (which, more) {
            (Called::Outside | Called::Other, Some(more)) => more,
            (which, _) => which,
        };
        let noun = words.get(end).copied().unwrap_or_default();
        let has_article = from(at) < at;
        // "On the dell" and "the external to 1080p" have no noun.
        let alone = has_article && matches!(which, Called::Maker(_) | Called::Plug(_)) || has_article && ["external", "second", "other"].contains(&word);
        match noun {
            _ if SCREENS.contains(&noun) => Some((from(at)..end + 1, which)),
            "one" if has_article => Some((from(at)..end + 1, which)),
            _ if alone => Some((from(at)..end, which)),
            _ => None,
        }
    })
}

/// The screen that a request names.
pub enum Which {
    /// It is the one in use.
    InUse(String),
    Is(String),
    /// There is none, or more than one.
    Says(String),
}

/// The words that are about a change of one screen.
fn is_change(word: &str) -> bool {
    const CHANGES: &[&str] = &[
        "turn",
        "rotate",
        "rotated",
        "rotation",
        "unrotate",
        "flip",
        "sideways",
        "upside",
        "upright",
        "portrait",
        "landscape",
        "vertical",
        "horizontal",
        "degrees",
        "resolution",
        "hz",
        "hertz",
        "refresh",
        "native",
        "4k",
        "5k",
        "hd",
        // How bright it is, and how big things are on it.
        "bright",
        "brightness",
        "brighter",
        "brighten",
        "darker",
        "darken",
        "dim",
        "dimmer",
        "dimmest",
        "brightest",
        "scale",
        "scaled",
        "scaling",
        "bigger",
        "smaller",
        "larger",
        "tiny",
        "zoom",
    ];
    CHANGES.contains(&word) || word.contains(|c: char| c.is_ascii_digit())
}

/// What the request calls a screen, with "my screen" in its place.
pub fn elsewhere(words: &[&str], sys: &dyn System) -> Option<(String, Which)> {
    // "Put this on the other monitor" is about a window.
    let (place, called) = named(words)?;
    if !words.iter().any(|word| is_change(word)) {
        return None;
    }
    // "Make only the other monitor darker".
    let start = match place.start.checked_sub(1).map(|at| words[at]) {
        Some("only" | "just") => place.start - 1,
        _ => place.start,
    };
    let rest = [&words[..start], &["my", "screen"], &words[place.end..]].concat().join(" ");
    Some((rest, found(called, &all(sys)?)))
}

/// The same with "the other screen" in its place, for a request to go there or to
/// take something there. `None` for a name that fits no screen here.
pub fn somewhere(words: &[&str], sys: &dyn System) -> Option<(String, String)> {
    let (place, called) = named(words)?;
    let all = all(sys)?;
    if called == Called::Other || [Called::Left, Called::Right].contains(&called) && all.iter().all(|one| one.at == all[0].at) {
        return None;
    }
    let rest = [&words[..place.start], &["the", "other", "screen"], &words[place.end..]].concat().join(" ");
    match found(called, &all) {
        Which::InUse(name) | Which::Is(name) => Some((rest, name)),
        Which::Says(_) => None,
    }
}

/// The screen that is meant by these words and no others, for a question. "My
/// screen" is the one in use.
pub fn meant(words: &[&str], sys: &dyn System) -> Took {
    let small: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    let words: Vec<&str> = small.iter().map(String::as_str).collect();
    let all = || all(sys);
    let value = |name: String| Took::Yes(Value { says: name.clone(), id: name });
    let plain = words
        .strip_prefix(&["the"])
        .or(words.strip_prefix(&["my"]))
        .or(words.strip_prefix(&["this"]))
        .unwrap_or(&words);
    if let [noun] = plain {
        if SCREENS.contains(noun) {
            return all().and_then(|all| all.into_iter().find(|one| one.in_use)).map_or(Took::No, |one| value(one.name));
        }
    }
    match named(&words) {
        Some((place, called)) if place == (0..words.len()) => match all().map(|all| found(called, &all)) {
            Some(Which::InUse(name) | Which::Is(name)) => value(name),
            Some(Which::Says(why)) => Took::Says(why),
            None => Took::No,
        },
        _ => Took::No,
    }
}

fn found(called: Called, all: &[One]) -> Which {
    let outside = || all.iter().filter(|one| !one.is_own()).collect::<Vec<&One>>();
    let side = |left: bool| {
        let end = if left {
            all.iter().min_by_key(|one| one.at)
        } else {
            all.iter().max_by_key(|one| one.at)
        };
        end.filter(|_| all.len() > 1).into_iter().collect()
    };
    let or_outside = |fit: Vec<&'_ One>| {
        if fit.is_empty() {
            None
        } else {
            Some(fit.into_iter().map(|one| one.name.clone()).collect::<Vec<_>>())
        }
    };
    let names = |all: Vec<&One>| all.into_iter().map(|one| one.name.clone()).collect::<Vec<String>>();
    let fit: Vec<String> = match called {
        Called::Other => names(all.iter().filter(|one| !one.in_use).collect()),
        Called::Own => names(all.iter().filter(|one| one.is_own()).collect()),
        Called::Outside => names(outside()),
        Called::Left => names(side(true)),
        Called::Right => names(side(false)),
        Called::Name(name) => names(all.iter().filter(|one| one.name.to_lowercase() == name).collect()),
        // A plug may sit behind an adapter, and a maker may not say its name.
        Called::Plug(plug) => or_outside(all.iter().filter(|one| one.name.to_lowercase().starts_with(plug)).collect()).unwrap_or_else(|| names(outside())),
        Called::Maker(maker) => {
            or_outside(all.iter().filter(|one| one.about.split(|c: char| !c.is_alphanumeric()).any(|word| word == maker)).collect()).unwrap_or_else(|| names(outside()))
        }
    };
    match &fit[..] {
        [] if all.len() < 2 => Which::Says("There is no other screen here.".into()),
        [] => Which::Says(format!("No screen is called that. The screens here are {}.", screen::listed(&names(all.iter().collect())))),
        [name] if all.iter().any(|one| one.in_use && one.name == *name) => Which::InUse(name.clone()),
        [name] => Which::Is(name.clone()),
        names => Which::Says(format!("More than one fits. Name one of these: {}.", screen::listed(names))),
    }
}

/// The desktop as it would be with another screen in use.
pub struct From<'a> {
    pub sys: &'a dyn System,
    pub name: &'a str,
}

impl System for From<'_> {
    fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.sys.run(program, args)
    }

    fn ask(&self, program: &str, args: &[String]) -> io::Result<Output> {
        // How bright it is and how big things are on it are asked for by its name.
        let asks: Vec<&str> = args.iter().map(String::as_str).collect();
        if program == "omarchy" && [&["brightness", "display"][..], &["hyprland", "monitor", "scaling"]].contains(&&asks[..]) {
            return self.sys.ask(program, &[args, &["--monitor".into(), self.name.into()]].concat());
        }
        self.sys.ask(program, args)
    }

    fn has_bluetooth(&self) -> bool {
        self.sys.has_bluetooth()
    }

    fn has_battery(&self) -> bool {
        self.sys.has_battery()
    }

    fn is_open(&self, app: &App) -> bool {
        self.sys.is_open(app)
    }

    fn hypr(&self, request: &str) -> io::Result<String> {
        let said = self.sys.hypr(request)?;
        if request != "j/monitors" {
            return Ok(said);
        }
        let mut all: Vec<Json> = serde_json::from_str(&said)?;
        for one in &mut all {
            one["focused"] = (one["name"] == self.name).into();
        }
        Ok(serde_json::to_string(&all)?)
    }

    fn begin(&self, program: &str, args: &[String]) -> io::Result<Job> {
        self.sys.begin(program, args)
    }

    fn news(&self) -> Option<News> {
        self.sys.news()
    }

    fn warmth(&self) -> Option<u32> {
        self.sys.warmth()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_is_found_where_it_is_named() {
        for (request, place) in [
            ("set the external monitor to 1280x1024", Some(1..4)),
            ("60hz on the old one", Some(2..5)),
            ("turn the vga monitor sideways", Some(1..4)),
            ("rotate second screen", Some(1..3)),
            ("run the dell at 75 hz", Some(1..3)),
            ("dp-1 at 60 hz", Some(0..1)),
            ("put the projector at 1080p", Some(1..3)),
            ("the big external monitor at 60 hz", Some(0..4)),
            // These name none.
            ("turn the screen to the left", None),
            ("rotate the screen right", None),
            ("set the screen to 1080p", None),
            ("the other way round", Some(0..2)),
            ("a new resolution", None),
        ] {
            let words: Vec<&str> = request.split(' ').collect();
            assert_eq!(named(&words).map(|(place, _)| place), place, "{request}");
        }
    }
}

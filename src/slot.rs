//! What fills the slots of a phrase.

use crate::apps;
use crate::cards::{Here, Slot, Value};
use crate::request;
use crate::window::MOST_PIXELS;
use crate::{days, facts, fast, screen, sums, timers};

pub enum Took {
    No,
    Yes(Value),
    /// A value of the right kind and out of range, see `range`.
    Out,
    /// The same with the sentence for it: "This screen can do 60 and 75 Hz."
    Says(String),
    /// Several that fit alike. The box asks which one.
    Which(Vec<Value>),
}

pub const SIDES: &[&str] = &["left", "right", "top", "bottom"];

/// The digits of a number that is written as one word.
pub fn number_word(word: &str) -> Option<&'static str> {
    const WORDS: &[(&str, &str)] = &[
        ("one", "1"),
        ("two", "2"),
        ("three", "3"),
        ("four", "4"),
        ("five", "5"),
        ("six", "6"),
        ("seven", "7"),
        ("eight", "8"),
        ("nine", "9"),
        ("ten", "10"),
        ("eleven", "11"),
        ("twelve", "12"),
        ("fifteen", "15"),
        ("twenty", "20"),
        ("thirty", "30"),
        ("forty", "40"),
        ("fifty", "50"),
        ("sixty", "60"),
        ("seventy", "70"),
        ("eighty", "80"),
        ("ninety", "90"),
    ];
    WORDS.iter().find(|(name, _)| *name == word).map(|(_, digits)| *digits)
}

/// The digits of "third" and "3rd".
fn place(word: &str) -> Option<&'static str> {
    const WORDS: &[(&str, &str, &str)] = &[
        ("first", "1st", "1"),
        ("second", "2nd", "2"),
        ("third", "3rd", "3"),
        ("fourth", "4th", "4"),
        ("fifth", "5th", "5"),
        ("sixth", "6th", "6"),
        ("seventh", "7th", "7"),
        ("eighth", "8th", "8"),
        ("ninth", "9th", "9"),
        ("tenth", "10th", "10"),
    ];
    WORDS.iter().find(|(name, short, _)| word == *name || word == *short).map(|(.., digits)| *digits)
}

/// A percentage that is written as a word.
fn share(word: &str) -> Option<&'static str> {
    const WORDS: &[(&str, &str)] = &[
        ("full", "100"),
        ("max", "100"),
        ("maximum", "100"),
        ("hundred", "100"),
        ("half", "50"),
        ("twenty", "20"),
        ("thirty", "30"),
        ("forty", "40"),
        ("fifty", "50"),
        ("sixty", "60"),
        ("seventy", "70"),
        ("eighty", "80"),
        ("ninety", "90"),
    ];
    WORDS.iter().find(|(name, _)| word.eq_ignore_ascii_case(name)).map(|(_, digits)| *digits)
}

/// The range of a number, in words for the user. `things` are those of the card.
pub fn range(slot: Slot, things: &[&str]) -> String {
    if let Slot::Pixels { min } = slot {
        return format!("Give a number of pixels from {min} to {MOST_PIXELS}.");
    }
    let (min, max, unit) = match slot {
        Slot::Number { min, max } => (min, max, ""),
        Slot::Percent { min, max } => (min, max, "%"),
        _ => return "Makase cannot use that value.".into(),
    };
    const NAMES: &[(&str, &str)] = &[
        ("workspace", "Workspaces go"),
        ("sound", "The volume goes"),
        ("microphone", "The microphone goes"),
        ("brightness", "The brightness goes"),
        ("text", "The text size goes"),
        ("gaps", "The window gaps go"),
    ];
    let named = NAMES.iter().find(|(thing, _)| things.contains(thing));
    format!("{} from {min}{unit} to {max}{unit}.", named.map_or("Give a number", |(_, name)| name))
}

/// The apps one name stands for when there are several, each with its file, as
/// that is all that tells them apart. "My email" stands for every mail app.
/// Empty for one app or none.
pub fn apps(words: &[&str], here: &Here) -> Vec<Value> {
    let found = here.apps.named(words);
    if found.is_empty() {
        let kind = of_kind(&words.join(" "), here).map_or_else(Vec::new, |(_, there)| there);
        return if kind.len() < 2 { Vec::new() } else { kind.into_iter().map(named).collect() };
    }
    if found.len() < 2 {
        return Vec::new();
    }
    let value = |app: &apps::App| Value {
        id: app.id.clone(),
        says: format!("{}, {}", app.name, app.id),
    };
    found.into_iter().map(value).collect()
}

/// A kind of app, for "switch to the browser": the words for it, and the files of
/// the apps that are one.
const KINDS: &[(&[&str], &[&str])] = &[
    (&["browser", "web browser", "internet browser"], BROWSERS),
    (&["terminal", "console"], TERMINALS),
    (
        &["file manager", "file browser", "file explorer"],
        &["org.gnome.Nautilus.desktop", "org.kde.dolphin.desktop", "thunar.desktop", "nemo.desktop"],
    ),
    (&["music app", "music player"], &["spotify.desktop", "Spotify.desktop"]),
    (MAIL, MAIL_APPS),
];
const BROWSERS: &[&str] = &[
    "chromium.desktop",
    "google-chrome.desktop",
    "firefox.desktop",
    "org.mozilla.firefox.desktop",
    "brave-browser.desktop",
    "brave-origin.desktop",
    "zen.desktop",
    "librewolf.desktop",
    "microsoft-edge.desktop",
    "vivaldi-stable.desktop",
    "helium.desktop",
    "org.ladybird.Ladybird.desktop",
];
const TERMINALS: &[&str] = &[
    "Alacritty.desktop",
    "foot.desktop",
    "com.mitchellh.ghostty.desktop",
    "kitty.desktop",
    "org.wezfurlong.wezterm.desktop",
];
const MAIL: &[&str] = &["email", "emails", "mail", "mails", "e-mail", "e-mails", "inbox", "mailbox", "email app", "mail app"];
const MAIL_APPS: &[&str] = &[
    "thunderbird.desktop",
    "org.mozilla.Thunderbird.desktop",
    "betterbird.desktop",
    "org.gnome.Geary.desktop",
    "org.gnome.Evolution.desktop",
    "proton-mail.desktop",
];
/// Where mail is read in a browser. HEY comes with Omarchy, and Omarchy's own key
/// for mail opens it. So it counts last, and still before a site without an app.
const MAIL_SITES: &[&str] = &["gmail", "protonmail", "outlook", "fastmail", "yahoomail", "hey"];

fn named(app: &apps::App) -> Value {
    Value {
        id: app.id.clone(),
        says: app.name.clone(),
    }
}

/// The first name of the kind that is meant, and the apps of it that are there.
fn of_kind<'a>(text: &str, here: &Here<'a>) -> Option<(&'static str, Vec<&'a apps::App>)> {
    let text = text.to_lowercase();
    let (names, files) = KINDS.iter().find(|(names, _)| names.contains(&text.as_str()))?;
    Some((names[0], here.apps.all().iter().filter(|app| files.contains(&app.id.as_str())).collect()))
}

/// The app that is meant by its kind. Of several it is the one the user set.
/// `None` when that cannot be told, and then `apps` has them all.
fn kind_named(text: &str, here: &Here) -> Option<Value> {
    let (kind, there) = of_kind(text, here)?;
    let app = match there[..] {
        [] => return None,
        [only] => only,
        _ => {
            let set = set_for(kind, here)?;
            there.into_iter().find(|app| app.id == set)?
        }
    };
    Some(named(app))
}

/// The browser, the mail app or the terminal the user set, from the files that
/// `xdg-settings` and `xdg-terminal-exec` read.
fn set_for(kind: &str, here: &Here) -> Option<String> {
    let read = |file: &str| std::fs::read_to_string(here.paths.omarchy_dir.with_file_name(file)).unwrap_or_default();
    let opens = |what: &str| {
        let text = read("mimeapps.list");
        let line = text.lines().find_map(|line| line.strip_prefix(what))?;
        line.split(';').next().map(|id| id.trim().into())
    };
    match kind {
        "browser" => opens("x-scheme-handler/https="),
        "email" => opens("x-scheme-handler/mailto="),
        "terminal" => {
            let text = read("xdg-terminals.list");
            text.lines().map(str::trim).find(|line| line.ends_with(".desktop")).map(String::from)
        }
        _ => None,
    }
}

/// The site where the user reads mail. A web app that is there tells which one.
fn mail_named(text: &str, here: &Here) -> Option<Value> {
    let has_app = || of_kind(text, here).is_some_and(|(_, there)| !there.is_empty());
    if !MAIL.contains(&text.to_lowercase().as_str()) || has_app() {
        return None;
    }
    let all = || MAIL_SITES.iter().filter_map(|name| apps::site_named(&[name], here.apps));
    // The one of an app is the name of its file, and any other an address.
    all().find(|site| site.id.ends_with(".desktop")).or_else(|| all().next())
}

/// The one of `names` that was typed with a slip in it, such as `dowloads`.
fn slipped<'a>(word: &str, names: &[&'a str]) -> Option<&'a str> {
    let word = word.to_lowercase();
    let mut near = names.iter().filter(|name| request::is_near(&word, name));
    near.next().filter(|_| near.next().is_none() && request::is_no_word(&word)).copied()
}

const FOLDERS: &[&str] = &["downloads", "documents", "pictures", "photos", "videos", "screenshots", "desktop"];

/// What these words fill a slot with, all of them together.
pub fn take(slot: Slot, words: &[&str], here: &Here) -> Took {
    let yes = |value: Option<Value>| value.map_or(Took::No, Took::Yes);
    let text = words.join(" ");
    let name = |found: Option<String>| found.map(|name| Value { id: name.clone(), says: name });
    match slot {
        Slot::Number { .. } => match words {
            [word] => number(word, slot),
            _ => Took::No,
        },
        Slot::Percent { .. } => match words {
            ["the", word] if share(word).is_some() => number(share(word).unwrap_or(word), slot),
            [word] => number(share(word).unwrap_or_else(|| word.strip_suffix('%').unwrap_or(word)), slot),
            [word, "%" | "percent"] => number(share(word).unwrap_or(word), slot),
            _ => Took::No,
        },
        Slot::Pixels { .. } => pixels(words, slot),
        Slot::Area => area(words),
        Slot::Side => {
            let side = SIDES.iter().find(|side| text.eq_ignore_ascii_case(side)).copied();
            yes(name(side.or_else(|| slipped(&text, SIDES)).map(String::from)))
        }
        Slot::Text => {
            // "YouTube please" opens it.
            let asks = matches!(words, [word] if ["please", "pls", "plz", "for", "it", "them"].contains(&word.to_lowercase().as_str()));
            yes(name((!text.is_empty() && !asks && !is_about_here(words)).then_some(text)))
        }
        Slot::Theme => yes(name(fast::theme_named(&text, here.lists))),
        Slot::Font => yes(name(fast::font_named(&text, here.lists).or_else(|| short_font(&text, &here.lists.fonts)))),
        // Two apps with one name are for the reader to ask about, see `apps`.
        Slot::App => match here.apps.named(words)[..] {
            [app] => Took::Yes(Value {
                id: app.id.clone(),
                says: app.name.clone(),
            }),
            [] => yes(here.apps.missing(words).or_else(|| {
                let slipped = here.apps.slipped(words).map(|app| Value {
                    id: app.id.clone(),
                    says: app.name.clone(),
                });
                slipped.or_else(|| kind_named(&text, here))
            })),
            _ => Took::No,
        },
        Slot::Site => {
            let site = apps::site_named(words, here.apps).or_else(|| apps::site_meant(words, here.apps));
            yes(site.or_else(|| mail_named(&text, here)))
        }
        Slot::Address => match words {
            [word] => yes(apps::address(word)),
            _ => Took::No,
        },
        Slot::File => yes(name(apps::is_kept(words).then_some(text))),
        Slot::Folder => yes(apps::folder_named(words)
            .or_else(|| apps::folder_at_home(words, here.paths))
            .or_else(|| apps::folder_named(&[slipped(&text, FOLDERS)?]))),
        Slot::Length => timers::length(words),
        Slot::Clock => timers::clock(words),
        Slot::More => timers::more(words),
        Slot::Reminder => timers::which(words),
        Slot::Size => screen::size(words, here.sys),
        Slot::Rate => screen::rate(words, here.sys),
        Slot::Turn => screen::turn(words),
        Slot::Output => screen::output(words, here.sys),
        Slot::Input => screen::input(words, here.sys),
        Slot::City => facts::city(words),
        Slot::Sum => sums::sum(words),
        Slot::When => days::when(words),
    }
}

/// True for "my computer for invoices", which is no search of the web.
fn is_about_here(words: &[&str]) -> bool {
    const OWN: &[&str] = &[
        "computer",
        "laptop",
        "pc",
        "machine",
        "files",
        "file",
        "folder",
        "folders",
        "drive",
        "disk",
        "desktop",
        "documents",
        "downloads",
        "pictures",
        "photos",
        "email",
        "emails",
        "mail",
        "inbox",
        "notes",
        "calendar",
        "clipboard",
        "history",
        "settings",
        "menu",
        "apps",
        "windows",
    ];
    // "Search for my files" has the whole rest in the slot.
    let words = match words {
        [first, rest @ ..] if ["for", "in", "on", "inside", "through", "about"].contains(&first.to_lowercase().as_str()) => rest,
        _ => words,
    };
    // So is "stuff on my desktop".
    if let [_, .., "on" | "in" | "about", "my" | "this", what] = words {
        if words.len() < 6 && OWN.contains(&what.to_lowercase().as_str()) {
            return true;
        }
    }
    let [whose, what, ..] = words else { return false };
    ["my", "this", "the"].contains(&whose.to_lowercase().as_str())
        && OWN.contains(&what.to_lowercase().as_str())
        && words.get(2).is_none_or(|next| ["for", "to", "and"].contains(next))
}

/// The one font people call this. `Fira Code` is `FiraCode Nerd Font`.
fn short_font(text: &str, fonts: &[String]) -> Option<String> {
    let short = |name: &str| {
        let name = name.to_lowercase().replace([' ', '-'], "");
        let name = name.strip_suffix("font").unwrap_or(&name);
        name.strip_suffix("nerd").unwrap_or(name).to_string()
    };
    let wanted = short(text);
    let mut found = fonts.iter().filter(|font| !wanted.is_empty() && short(font) == wanted);
    found.next().filter(|_| found.next().is_none()).cloned()
}

/// True if a name was taken for these words although they spell it otherwise.
/// For themes see `fast::theme_named`, and for apps and sites `Shelf::slipped`.
pub fn is_put_right(slot: Slot, words: &[&str], value: &Value, here: &Here) -> bool {
    let text = words.join(" ").to_lowercase();
    match slot {
        Slot::Theme => text.strip_suffix(" theme").unwrap_or(&text) != value.id.to_lowercase(),
        Slot::App => here.apps.named(words).is_empty() && here.apps.missing(words).is_none(),
        // Nobody said where the mail is.
        Slot::Site => apps::site_named(words, here.apps).is_none(),
        Slot::Folder => apps::folder_named(words).or_else(|| apps::folder_at_home(words, here.paths)).is_none(),
        Slot::Side => !SIDES.contains(&text.as_str()),
        _ => false,
    }
}

fn pixels(words: &[&str], slot: Slot) -> Took {
    const UNITS: &[&str] = &["pixels", "pixel", "px", "pixles"];
    let Slot::Pixels { min } = slot else { return Took::No };
    let lower: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    let digits = match &lower[..] {
        [one] => one.strip_suffix("px").unwrap_or(one),
        [one, unit] if UNITS.contains(&unit.as_str()) => one,
        _ => return Took::No,
    };
    // "A hundred pixels".
    let digits = if digits == "hundred" { "100" } else { digits };
    // "This one a bit wider" has no size in it, and "one" comes here as 1.
    let has_unit = words.len() > 1 || lower[0].ends_with("px");
    if !digits.starts_with(|first: char| first.is_ascii_digit()) || !has_unit && digits.len() < 2 {
        return Took::No;
    }
    number(digits, Slot::Number { min, max: MOST_PIXELS })
}

/// A width and a height with "x" or "by" between them.
fn area(words: &[&str]) -> Took {
    const LEAST: i64 = 50;
    let mut text = words.join(" ").to_lowercase();
    for unit in [" pixels", " px", "px"] {
        text = text.replace(unit, "");
    }
    let text = text.replace(" by ", "x").replace(['*', '\u{d7}'], "x").replace(' ', "");
    let Some((width, height)) = text.split_once('x') else { return Took::No };
    let side = |digits: &str| digits.parse::<i64>().ok().filter(|_| digits.bytes().all(|byte| byte.is_ascii_digit()));
    match (side(width), side(height)) {
        (Some(width), Some(height)) if [width, height].iter().all(|side| (LEAST..=MOST_PIXELS).contains(side)) => Took::Yes(Value {
            id: format!("{width}x{height}"),
            says: format!("{width} by {height}"),
        }),
        (Some(_), Some(_)) => Took::Says(format!("A window can have from {LEAST} to {MOST_PIXELS} pixels each way.")),
        _ => Took::No,
    }
}

fn number(word: &str, slot: Slot) -> Took {
    let (Slot::Number { min, max } | Slot::Percent { min, max }) = slot else {
        return Took::No;
    };
    let lower = word.to_lowercase();
    let digits = number_word(&lower).or_else(|| place(&lower)).unwrap_or(&lower);
    let bare = digits.strip_prefix('-').unwrap_or(digits);
    if bare.is_empty() || !bare.bytes().all(|byte| byte.is_ascii_digit()) {
        return Took::No;
    }
    match digits.parse::<i64>() {
        Ok(n) if (min..=max).contains(&n) => Took::Yes(Value {
            id: n.to_string(),
            says: n.to_string(),
        }),
        _ => Took::Out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;

    fn took(slot: Slot, words: &[&str]) -> String {
        match take(slot, words, &Kit::new().here()) {
            Took::No => "no".into(),
            Took::Yes(value) => value.id,
            Took::Out => range(slot, &[]),
            Took::Says(why) => why,
            Took::Which(values) => format!("{} of them", values.len()),
        }
    }

    #[test]
    fn a_range_names_what_it_is_for() {
        let ten = Slot::Number { min: 1, max: 10 };
        assert_eq!(range(ten, &["window", "workspace"]), "Workspaces go from 1 to 10.");
        assert_eq!(range(ten, &["music"]), "Give a number from 1 to 10.");
        assert_eq!(range(Slot::Percent { min: 0, max: 100 }, &["sound"]), "The volume goes from 0% to 100%.");
    }

    #[test]
    fn numbers_sides_and_names_fill_their_slots() {
        let workspace = Slot::Number { min: 1, max: 10 };
        for (words, wanted) in [
            (&["4"][..], "4"),
            (&["four"], "4"),
            (&["04"], "4"),
            (&["14"], "Give a number from 1 to 10."),
            (&["-1"], "Give a number from 1 to 10."),
            (&["99999999999999999999"], "Give a number from 1 to 10."),
            (&["4th"], "4"),
            (&["fourth"], "4"),
            (&["11th"], "no"),
            (&["-"], "no"),
            (&["4", "5"], "no"),
        ] {
            assert_eq!(took(workspace, words), wanted, "{words:?}");
        }
        let volume = Slot::Percent { min: 0, max: 100 };
        for (words, wanted) in [
            (&["40%"][..], "40"),
            (&["40"], "40"),
            (&["40", "percent"], "40"),
            (&["140%"], "Give a number from 0% to 100%."),
            (&["full"], "100"),
            (&["the", "max"], "100"),
            (&["fifty", "percent"], "50"),
            (&["eighty", "percent"], "80"),
            (&["twelve"], "12"),
            (&["%"], "no"),
        ] {
            assert_eq!(took(volume, words), wanted, "{words:?}");
        }
        assert_eq!((took(Slot::Side, &["Left"]), took(Slot::Side, &["middle"])), ("left".into(), "no".into()));
        assert_eq!((took(Slot::Theme, &["tokyo", "night"]), took(Slot::Theme, &["mars"])), ("Tokyo Night".into(), "no".into()));
        for font in ["hack nerd font", "Hack font", "hack"] {
            assert_eq!(took(Slot::Font, &font.split(' ').collect::<Vec<_>>()), "Hack Nerd Font", "{font}");
        }
        assert_eq!(took(Slot::Font, &["jetbrains", "mono"]), "JetBrainsMono Nerd Font");
        assert_eq!((took(Slot::Font, &["mono"]), took(Slot::Font, &["font"])), ("no".into(), "no".into()));
        assert_eq!(took(Slot::Text, &["Cats", "in", "hats"]), "Cats in hats");
        assert_eq!(took(Slot::Text, &["my", "computer", "for", "invoices"]), "no");
        assert_eq!((took(Slot::Text, &["please"]), took(Slot::Text, &["thank", "you"])), ("no".into(), "thank you".into()));
        assert_eq!(took(Slot::Text, &["my", "computer", "is", "slow"]), "my computer is slow");
    }

    #[test]
    fn a_size_is_in_pixels() {
        let wide = Slot::Pixels { min: 50 };
        for (words, wanted) in [
            (&["800"][..], "800"),
            (&["800px"], "800"),
            (&["800", "pixels"], "800"),
            (&["hundred", "px"], "100"),
            (&["8", "px"], "Give a number of pixels from 50 to 10000."),
            (&["20000"], "Give a number of pixels from 50 to 10000."),
            // "This one a bit wider".
            (&["1"], "no"),
            (&["one"], "no"),
            (&["80%"], "no"),
            (&["80", "percent"], "no"),
        ] {
            assert_eq!(took(wide, words), wanted, "{words:?}");
        }
        for (words, wanted) in [
            (&["1280x720"][..], "1280x720"),
            (&["1280", "by", "720"], "1280x720"),
            (&["1280", "x", "720", "pixels"], "1280x720"),
            (&["9x16"], "A window can have from 50 to 10000 pixels each way."),
            (&["1280"], "no"),
            (&["wide", "by", "high"], "no"),
        ] {
            assert_eq!(took(Slot::Area, words), wanted, "{words:?}");
        }
    }

    #[test]
    fn a_folder_and_a_side_may_have_a_slip() {
        let here = Kit::new();
        let here = here.here();
        for (slot, word, right) in [
            (Slot::Folder, "dowloads", "downloads"),
            (Slot::Folder, "Picturs", "pictures"),
            (Slot::Side, "rigth", "right"),
        ] {
            assert_eq!(took(slot, &[word]), right);
            let Took::Yes(value) = take(slot, &[word], &here) else { panic!() };
            assert!(is_put_right(slot, &[word], &value, &here), "{word}");
            let Took::Yes(value) = take(slot, &[right], &here) else { panic!() };
            assert!(!is_put_right(slot, &[right], &value, &here), "{right}");
        }
        assert_eq!((took(Slot::Side, &["lift"]), took(Slot::Folder, &["down"])), ("no".into(), "no".into()));
    }

    fn app(id: &str, web: Option<&str>) -> apps::App {
        apps::App {
            id: id.into(),
            name: id.trim_end_matches(".desktop").into(),
            exec: String::new(),
            class: None,
            web: web.map(String::from),
            own: false,
        }
    }

    #[test]
    fn an_app_goes_by_its_kind() {
        let mut kit = Kit::new();
        let browser = |kit: &Kit| match take(Slot::App, &["browser"], &kit.here()) {
            Took::Yes(value) => value.id,
            _ => "no".into(),
        };
        assert_eq!(browser(&kit), "no");
        kit.apps = apps::Shelf::of(vec![app("firefox.desktop", None), app("foot.desktop", None)]);
        assert_eq!(browser(&kit), "firefox.desktop");
        // Of two it is the one the user set.
        kit.apps = apps::Shelf::of(vec![app("firefox.desktop", None), app("chromium.desktop", None)]);
        assert_eq!(browser(&kit), "no");
        let set = kit.paths.omarchy_dir.with_file_name("mimeapps.list");
        std::fs::write(set, "[Default Applications]\nx-scheme-handler/https=chromium.desktop;\n").unwrap();
        assert_eq!(browser(&kit), "chromium.desktop");
    }

    #[test]
    fn mail_is_a_web_app_that_is_there_or_gmail() {
        let mut kit = Kit::new();
        let mail = |kit: &Kit| mail_named("email", &kit.here()).map(|site| site.says);
        assert_eq!(mail(&kit).as_deref(), Some("Gmail"));
        kit.apps = apps::Shelf::of(vec![app("Fastmail.desktop", Some("https://app.fastmail.com"))]);
        assert_eq!(mail(&kit).as_deref(), Some("Fastmail"));
        kit.apps = apps::Shelf::of(vec![app("thunderbird.desktop", None)]);
        assert_eq!(mail(&kit), None, "the app counts more");
        // Omarchy has HEY, and its key for mail opens it.
        kit.apps = apps::Shelf::of(vec![app("HEY.desktop", Some("https://app.hey.com"))]);
        assert_eq!(mail(&kit).as_deref(), Some("HEY"));
        // Of two apps the user says which, unless one is set.
        kit.apps = apps::Shelf::of(vec![app("thunderbird.desktop", None), app("org.gnome.Geary.desktop", None)]);
        assert_eq!(mail(&kit), None);
        assert!(matches!(take(Slot::App, &["email"], &kit.here()), Took::No));
        assert_eq!(apps(&["email"], &kit.here()).len(), 2);
        let set = kit.paths.omarchy_dir.with_file_name("mimeapps.list");
        std::fs::write(set, "[Default Applications]\nx-scheme-handler/mailto=org.gnome.Geary.desktop\n").unwrap();
        assert!(matches!(take(Slot::App, &["email"], &kit.here()), Took::Yes(app) if app.id == "org.gnome.Geary.desktop"));
    }
}

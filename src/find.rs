//! Finds where something is, for a request Makase cannot carry out.
//!
//! It looks in three places: the Omarchy menu of this machine, the list of
//! its keys, and the English manual, whose words ship inside the binary. The
//! search counts words and knows no meaning, so it only speaks up when most
//! of what was asked for is there and the title says so too.
//!
//! What it finds is only ever shown. A row can open a menu or a page of the
//! manual. An entry that does something as soon as it is chosen is shown in
//! the menu around it, so opening a row never changes anything.

use crate::action::{Action, OwnPlace};
use crate::cards::{Reading, Value};
use crate::desk;
use crate::menu::{self, Entry};
use crate::system::Paths;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// The words of Omarchy's manual, made by `tools/manual-index.py`.
const MANUAL: &str = include_str!("data/manual.tsv");
const SITE: &str = "https://omarchy.org/manual/";

/// The most rows the box shows.
pub const ROWS: usize = 3;

/// Words that say nothing about what is meant.
const EMPTY: &str = "a an the to of in on at for my me i im i'm it is be this that these those with and or by from can you your please could would how do does did done \
    make makes making set sets setting want wants wanted need needs have has had so as when if up down them its it's i'd what what's whats which there use uses used using \
    put get gets getting go goes let lets not don't dont just all any some every always never only also when while after before into onto out off than then too very \
    turn turns turned switch switches change changes changed changing enable enabled disable disabled start starts started stop stops stopped show shows see \
    add remove keep keeps again back new one thing things something someone way possible is are was were will should omarchy computer laptop machine pc \
    won't wont doesn't doesnt can't cant isn't isnt work works working left right now automatically who where why are am been being about like most more less much many everything";

/// Other words for the same thing. A request with the first also looks for
/// the rest, which count for less.
const ALSO: &[(&str, &str)] = &[
    ("wallpaper", "background"),
    ("trackpad", "touchpad"),
    ("screen", "monitor display"),
    ("display", "monitor"),
    ("resolution", "monitors display"),
    ("rate", "monitors display"),
    ("hdr", "monitors display"),
    ("portrait", "monitors display"),
    ("rotate", "monitors display"),
    ("minutes", "idle"),
    ("dictation", "dictate"),
    ("internet", "network wifi"),
    ("wifi", "network"),
    ("ethernet", "network"),
    ("vpn", "network tailscale"),
    ("disk", "disktree storage space"),
    ("storage", "disk"),
    ("sleep", "suspend"),
    ("hibernate", "suspend"),
    ("charging", "battery charge"),
    ("lid", "clamshell suspend"),
    ("boot", "startup"),
    ("splash", "plymouth boot"),
    ("login", "startup autostart"),
    ("fingerprint", "authentication"),
    ("yubikey", "fido2 authentication"),
    ("shortcut", "keybindings hotkeys"),
    ("hotkey", "keybindings"),
    ("bindings", "keybindings"),
    ("launcher", "launch apps"),
    ("apps", "launch"),
    ("rollback", "snapshots"),
    ("restore", "snapshots"),
    ("downgrade", "snapshots"),
    ("aur", "package"),
    ("program", "app package"),
    ("app", "package"),
    ("software", "package"),
    ("steam", "gaming"),
    ("vm", "windows"),
    ("ocr", "text extraction"),
    ("record", "screenrecording recording"),
    ("copy", "clipboard"),
    ("paste", "clipboard"),
    ("sign", "signed pdfs"),
    ("signature", "signed pdfs"),
    ("prompt", "starship"),
    ("shell", "bash prompt"),
    ("zsh", "shell"),
    ("password", "passwords 1password"),
    ("sound", "audio"),
    ("microphone", "audio input"),
    ("mic", "audio input"),
    ("headphones", "bluetooth audio"),
    ("speakers", "audio"),
    ("volume", "audio"),
    ("cursor", "pointer mouse"),
    ("mouse", "pointer"),
    ("language", "locale"),
    ("locale", "language"),
    ("logo", "branding"),
    ("dotfiles", "config"),
    ("scratchpad", "workspace"),
];

/// Where to go first for the things people ask about most, by a word of the
/// request. Each is what a key does or a page, and is skipped on a machine
/// that lacks it.
const FIRST: &[(&str, &[&str])] = &[
    (
        "monitor monitors resolution refresh hdr portrait landscape rotate rotated 144hz 120hz 60hz 165hz",
        &["key:Display", "manual:monitors"],
    ),
    ("wifi internet vpn ethernet mac hotspot", &["key:Network", "manual:networking"]),
    ("sound audio microphone mic speaker speakers headphones headset", &["key:Audio"]),
    ("battery charge charging", &["key:Power", "key:Show battery remaining"]),
    ("sleep suspend idle lid", &["manual:toggles-idle-screensaver#idle", "manual:system-sleep"]),
    ("cursor mouse pointer trackpad touchpad scroll", &["manual:keyboard-mouse-trackpad"]),
    ("shortcut shortcuts hotkey hotkeys keybinding keybindings", &["key:Keybindings", "manual:hotkeys"]),
];

const MENU_WEIGHT: f64 = 1.1;
const KEY_WEIGHT: f64 = 1.15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Menu,
    Key,
    Manual,
    /// Something Makase does itself.
    Do,
}

/// One row for the box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub place: Place,
    /// `Setup > Power`, or what a key does.
    pub title: String,
    /// The keys, for a row about one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keys: Option<String>,
    /// What `makase open` takes. A key has nothing to open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<String>,
    /// The id of the card, for a row that is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    /// "your key" or "your menu" for an entry Makase does not know.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whose: Option<&'static str>,
    /// What picking it does. The session keeps this.
    #[serde(skip)]
    pub actions: Vec<Action>,
    /// The values of the card. With them `cards::act` gives the reading again.
    #[serde(skip)]
    pub values: Vec<Value>,
}

impl Row {
    pub fn new(place: Place, title: String) -> Row {
        Row {
            place,
            title,
            keys: None,
            open: None,
            card: None,
            whose: None,
            actions: Vec::new(),
            values: Vec::new(),
        }
    }

    /// A row that is a card, or a list of them.
    pub fn of(reading: &Reading) -> Row {
        Row {
            card: reading.card.map(|card| card.id.into()),
            actions: reading.actions.clone(),
            values: reading.values.clone(),
            ..Row::new(Place::Do, reading.title.clone())
        }
    }
}

/// Something the search knows, and the row for it.
pub struct Doc {
    pub row: Row,
    /// The key or the menu entry it is, by the id it has in `desk`.
    pub own: Option<(OwnPlace, String)>,
    /// It is a menu the user made or changed.
    pub is_yours: bool,
    /// Its own name in small letters, without the menus around it.
    name: String,
    title: HashSet<String>,
    counts: HashMap<String, f64>,
    length: f64,
    weight: f64,
}

/// What can be found.
#[derive(Default)]
struct Docs {
    all: Vec<Doc>,
    /// How many of them have a word.
    seen_in: HashMap<String, usize>,
    /// Their lengths together.
    length: f64,
}

/// The keys and menus of this desktop, and behind them the pages of the manual.
pub struct Index {
    own: Docs,
    average: f64,
}

/// A word without its ending, so `recording` finds `record`.
pub fn stem(word: &str) -> String {
    let word = word.strip_suffix("'s").unwrap_or(word);
    for ending in ["ings", "ing", "ers", "er", "ies", "ied", "es", "ed", "s", "e"] {
        if let Some(rest) = word.strip_suffix(ending) {
            if rest.len() >= 3 && !(ending == "s" && rest.ends_with('s')) {
                // "Batteries" is more than one "battery".
                return if ["ies", "ied"].contains(&ending) { format!("{rest}y") } else { rest.to_string() };
            }
        }
    }
    word.to_string()
}

fn is_empty_word(word: &str) -> bool {
    static WORDS: std::sync::OnceLock<HashSet<&'static str>> = std::sync::OnceLock::new();
    WORDS.get_or_init(|| EMPTY.split_whitespace().collect()).contains(word)
}

/// The words of `text`, in small letters.
pub fn split(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace("wi-fi", "wifi")
        .replace('\u{2019}', "'")
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|word| word.trim_matches('\''))
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect()
}

/// The words of `text` that say what it is about, without their endings.
pub fn told(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // `144hz` and `3440x1440` are values. A single `3` may be a workspace.
    let value = |word: &str| word.len() > 2 && word.starts_with(|c: char| c.is_ascii_digit());
    for word in split(text).iter().filter(|word| !is_empty_word(word) && !value(word)) {
        let word = stem(word);
        if !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

impl Doc {
    /// `title` counts three times. `around` is the chapter or the menu it is
    /// in, `body` the rest.
    fn new(row: Row, title: &str, around: &str, body: &str, weight: f64) -> Doc {
        let mut counts: HashMap<String, f64> = HashMap::new();
        for (text, times) in [(title, 3.0), (around, 2.0), (body, 1.0)] {
            for word in split(text).iter().filter(|word| !is_empty_word(word)) {
                *counts.entry(stem(word)).or_default() += times;
            }
        }
        Doc {
            row,
            own: None,
            is_yours: false,
            name: split(title).join(" "),
            title: split(title).iter().chain(&split(around)).map(|word| stem(word)).collect(),
            length: counts.values().sum(),
            counts,
            weight,
        }
    }
}

impl Doc {
    pub fn is_called(&self, text: &str) -> bool {
        !self.name.is_empty() && self.name == split(text).join(" ")
    }
}

/// `chord → what it does`, one per line, as Omarchy prints its keys.
pub fn key_lines(listing: &str) -> impl Iterator<Item = (&str, &str)> {
    listing.lines().filter_map(|line| {
        let (keys, does) = line.split_once('→')?;
        let does = does.split('\t').next().unwrap_or("").trim();
        (!does.is_empty()).then_some((keys.trim(), does))
    })
}

impl Docs {
    fn of(all: Vec<Doc>) -> Docs {
        let mut seen_in: HashMap<String, usize> = HashMap::new();
        for word in all.iter().flat_map(|doc| doc.counts.keys()) {
            match seen_in.get_mut(word) {
                Some(seen) => *seen += 1,
                None => _ = seen_in.insert(word.clone(), 1),
            }
        }
        let length = all.iter().map(|doc| doc.length).sum();
        Docs { all, seen_in, length }
    }
}

/// The pages of the manual. They are the same on every desktop and nine tenths of
/// the work of an index, so they are read once.
fn pages() -> &'static Docs {
    static ALL: std::sync::OnceLock<Docs> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let page = |(page, chapter, heading, words): (&str, &str, &str, &str)| {
            Doc::new(
                Row {
                    open: Some(format!("manual:{page}")),
                    ..Row::new(Place::Manual, if heading.is_empty() { chapter.to_string() } else { format!("{chapter} > {heading}") })
                },
                if heading.is_empty() { chapter } else { heading },
                if heading.is_empty() { "" } else { chapter },
                words,
                1.0,
            )
        };
        Docs::of(manual().map(page).collect())
    })
}

impl Index {
    /// `keys` is what `omarchy menu keybindings` said, with `--print` or with
    /// `--records`.
    pub fn new(paths: &Paths, keys: Option<&str>) -> Index {
        let mut docs = Vec::new();
        let menu = menu::entries(paths);
        for (id, entry) in &menu {
            let Some((opens, path)) = around(id, &menu) else { continue };
            let title = path.join(" > ");
            let (last, above) = path.split_last().map_or(("", String::new()), |(last, above)| (last.as_str(), above.join(" ")));
            let row = Row {
                open: Some(format!("menu:{opens}")),
                ..Row::new(Place::Menu, title)
            };
            let body = format!("{} {}", entry.description, entry.aliases.join(" "));
            docs.push(Doc {
                own: Some((OwnPlace::Menu, id.clone())),
                is_yours: !entry.yours.is_empty(),
                ..Doc::new(row, last, &above, &body, MENU_WEIGHT)
            });
        }
        for key in keys.map(desk::key_records).into_iter().flatten() {
            let row = Row {
                keys: Some(key.chord.to_string()),
                ..Row::new(Place::Key, key.label.clone())
            };
            docs.push(Doc {
                own: Some((OwnPlace::Key, key.chord.to_string())),
                ..Doc::new(row, &key.label, "", "", KEY_WEIGHT)
            });
        }
        let own = Docs::of(docs);
        // A length is a whole number, so the sum is the same in any order.
        let average = (own.length + pages().length) / (own.all.len() + pages().all.len()).max(1) as f64;
        Index { own, average }
    }

    fn docs(&self) -> impl Iterator<Item = &Doc> {
        self.own.all.iter().chain(&pages().all)
    }

    /// How much a word tells. One that is everywhere tells little, and one
    /// that is nowhere is most often a name, such as `bibata`.
    fn worth(&self, word: &str) -> f64 {
        let seen = [&self.own, pages()].into_iter().filter_map(|docs| docs.seen_in.get(word)).sum::<usize>();
        if seen == 0 {
            return 3.0;
        }
        let (all, seen) = ((self.own.all.len() + pages().all.len()) as f64, seen as f64);
        (1.0 + (all - seen + 0.5) / (seen + 0.5)).ln()
    }

    /// Up to `ROWS` places for `text`, the best first. Empty when nothing
    /// there is close enough to be worth a look.
    pub fn search(&self, text: &str) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        for row in self.first(text).map(|doc| &doc.row).chain(self.scored(text).into_iter().map(|(_, row)| row)) {
            if !rows.contains(row) {
                rows.push(row.clone());
            }
        }
        rows.truncate(ROWS);
        rows
    }

    /// Everything that is close enough to `text`, the best first. Nothing is
    /// left out because it is like another, and one can be there twice. A key or
    /// a menu entry that is called just that comes first, also when its name
    /// says as little as `About`.
    pub fn near(&self, text: &str) -> Vec<&Doc> {
        let called = self.docs().filter(|doc| doc.own.is_some() && doc.is_called(text));
        called.chain(self.first(text)).chain(self.ranked(text).into_iter().map(|(_, doc)| doc)).collect()
    }

    /// Up to two places that go first, from `FIRST`.
    fn first(&self, text: &str) -> impl Iterator<Item = &Doc> {
        let said = split(text);
        let there = |place: &&str| {
            self.docs().find(|Doc { row, .. }| match place.strip_prefix("key:") {
                Some(does) => row.place == Place::Key && row.title == does,
                None => row.open.as_deref() == Some(*place),
            })
        };
        let known = FIRST.iter().filter(move |(words, _)| words.split(' ').any(|word| said.iter().any(|said| said == word)));
        known.flat_map(move |(_, places)| places.iter().filter_map(there)).take(2)
    }

    pub fn scored(&self, text: &str) -> Vec<(f64, &Row)> {
        let mut found: Vec<(f64, &Row)> = self.ranked(text).into_iter().map(|(score, doc)| (score, &doc.row)).collect();
        // One row for a menu, and one for keys that differ in a direction.
        let mut shown: HashSet<String> = HashSet::new();
        found.retain(|(_, row)| shown.insert(row.open.clone().unwrap_or_else(|| told(&row.title).join(" "))));
        found.truncate(ROWS);
        found
    }

    fn ranked(&self, text: &str) -> Vec<(f64, &Doc)> {
        let said = told(text);
        if said.is_empty() {
            return Vec::new();
        }
        // Each word with what else it may be called.
        let wanted: Vec<Vec<(String, f64)>> = said
            .iter()
            .map(|word| {
                let others = ALSO.iter().filter(|(from, _)| stem(from) == *word).flat_map(|(_, to)| to.split(' '));
                let mut all = vec![(word.clone(), 1.0)];
                all.extend(others.map(|other| (stem(other), 0.6)));
                all
            })
            .collect();
        let total: f64 = said.iter().map(|word| self.worth(word)).sum();
        let mut found: Vec<(f64, &Doc)> = Vec::new();
        for doc in self.docs() {
            let (mut score, mut covered, mut titled) = (0.0, 0.0, 0.0);
            for (word, ways) in said.iter().zip(&wanted) {
                let mut best = 0.0f64;
                for (way, share) in ways {
                    let Some(times) = doc.counts.get(way) else { continue };
                    let worth = share * self.worth(way) * times * 2.2 / (times + 1.2 * (0.25 + 0.75 * doc.length / self.average));
                    best = best.max(worth);
                    if doc.title.contains(way) {
                        titled = f64::max(titled, share * self.worth(way));
                    }
                }
                score += best;
                if best > 0.0 {
                    covered += self.worth(word);
                }
            }
            // Most of what was said has to be there, and the title has to
            // name some of it.
            if covered / total >= 0.5 && titled >= 2.0 {
                found.push((score * doc.weight * (0.4 + 0.6 * covered / total), doc));
            }
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        let best = found.first().map_or(0.0, |(score, _)| *score);
        found.retain(|(score, _)| *score >= LEAST && *score >= best * 0.45);
        found
    }
}

/// Below this a row has more to do with luck than with the request.
const LEAST: f64 = 6.0;

fn manual() -> impl Iterator<Item = (&'static str, &'static str, &'static str, &'static str)> {
    MANUAL.lines().filter(|line| !line.starts_with('#')).filter_map(|line| {
        let mut fields = line.split('\t');
        Some((fields.next()?, fields.next()?, fields.next()?, fields.next()?))
    })
}

/// The menu to open for an entry, and the labels on the way to the entry. An
/// entry that runs something is opened as the menu it is in.
pub fn around(id: &str, menu: &[(String, Entry)]) -> Option<(String, Vec<String>)> {
    let get = |id: &str| menu.iter().find(|(other, _)| other == id).map(|(_, entry)| entry);
    let entry = get(id)?;
    let parts: Vec<&str> = id.split('.').collect();
    let labels = (1..=parts.len())
        .map(|n| get(&parts[..n].join(".")).map_or_else(|| menu::shown(parts[n - 1]).unwrap_or_default(), |entry| entry.label.clone()))
        .collect();
    let opens = if entry.runs { parts[..parts.len() - 1].join(".") } else { id.to_string() };
    if opens.is_empty() {
        return Some(("root".into(), labels));
    }
    // The menu above has to be one, too.
    get(&opens).filter(|above| !above.runs).map(|_| (opens, labels))
}

/// The `omarchy` command that opens a row. It takes nothing but a menu that is
/// there and holds other entries, or a page that is in the index.
pub fn opening(what: &str, paths: &Paths) -> Result<Vec<String>, String> {
    opening_in(what, || menu::entries(paths))
}

fn opening_in(what: &str, menu: impl Fn() -> Vec<(String, Entry)>) -> Result<Vec<String>, String> {
    let gone = || format!("there is no `{what}` to open");
    if let Some(id) = what.strip_prefix("menu:") {
        let there = id == "root" || menu().iter().any(|(other, entry)| other == id && !entry.runs);
        return if there { Ok(vec!["menu".into(), "summon".into(), id.into()]) } else { Err(gone()) };
    }
    let page = what.strip_prefix("manual:").ok_or_else(gone)?;
    if !manual().any(|(known, ..)| known == page) {
        return Err(gone());
    }
    let link = match page.split_once('#') {
        Some((slug, part)) => format!("{SITE}{slug}/#{part}"),
        None => format!("{SITE}{page}/"),
    };
    Ok(vec!["launch".into(), "webapp".into(), link])
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::menu::tests::{with_menu, MENU_4_5, MENU_4_6};
    use crate::system::fake::temp_paths;

    pub const KEYS: &str = include_str!("../tests/fixtures/keys-4.6.2.txt");

    fn index() -> Index {
        Index::new(&with_menu(MENU_4_6), Some(KEYS))
    }

    fn titles(index: &Index, text: &str) -> Vec<String> {
        index
            .search(text)
            .into_iter()
            .map(|row| row.keys.map_or(row.title.clone(), |keys| format!("{keys}: {}", row.title)))
            .collect()
    }

    #[test]
    fn the_first_places_are_there_on_omarchy_4_6() {
        let index = index();
        for (words, places) in FIRST {
            let word = words.split(' ').next().unwrap();
            let rows = index.search(word);
            for (place, row) in places.iter().take(2).zip(&rows) {
                match place.strip_prefix("key:") {
                    Some(does) => assert_eq!((row.place, row.title.as_str()), (Place::Key, does), "{word}"),
                    None => assert_eq!(row.open.as_deref(), Some(*place), "{word}"),
                }
            }
            assert!(rows.len() >= places.len().min(2), "{word}: {rows:?}");
        }
    }

    #[test]
    fn a_refused_request_finds_its_place() {
        let index = index();
        for (text, wanted) in [
            ("sign a pdf", "Filling out PDFs"),
            ("what is using my disk space", "GUIs > Disktree"),
            ("how much battery is left", "Show battery remaining"),
            ("set the refresh rate to 144hz", "SUPER CTRL + D: Display"),
            ("turn off wifi", "SUPER CTRL + N: Network"),
            ("i have no sound", "SUPER CTRL + A: Audio"),
            ("move this window to workspace 3", "SUPER SHIFT + 3: Move window to workspace 3"),
            ("change the login screen", "Boot and login"),
            ("save screenshots to ~/Screenshots", "where screenshots or screenrecordings are saved"),
            ("exit full screen", "SUPER + F: Full screen"),
        ] {
            let rows = titles(&index, text);
            assert!(rows.iter().any(|row| row.contains(wanted)), "{text}: {rows:?}");
        }
    }

    #[test]
    fn one_and_many_find_the_same_places() {
        let index = index();
        for (one, many) in [("battery", "batteries"), ("copy", "copies"), ("copy", "copied"), ("tie", "ties"), ("theme", "themes")] {
            assert_eq!(stem(one), stem(many));
        }
        let scored = |text: &str| index.scored(text).into_iter().map(|(_, row)| row.clone()).collect::<Vec<_>>();
        for (one, many) in [("battery", "batteries"), ("copy", "copies")] {
            assert!(!scored(one).is_empty() && scored(one) == scored(many), "{many}");
        }
    }

    #[test]
    fn nothing_is_shown_for_what_is_nowhere() {
        let index = index();
        for text in [
            "",
            "?",
            "the",
            "turn it off",
            "make it better",
            "3440x1440",
            "order a pizza",
            "what is the capital of france",
            "asdf qwer",
        ] {
            assert_eq!(index.search(text), [], "{text}");
        }
    }

    /// Opening a row must not lock, reset or remove anything.
    #[test]
    fn no_row_opens_an_entry_that_runs_something() {
        for text in [MENU_4_5, MENU_4_6] {
            let paths = with_menu(text);
            let index = Index::new(&paths, Some(KEYS));
            // Read once. Reading it again for every entry takes many seconds.
            let menu = menu::entries(&paths);
            assert!(menu.len() > 200, "{}", menu.len());
            for doc in index.docs() {
                let Some(open) = &doc.row.open else { continue };
                let argv = opening_in(open, || menu.clone()).unwrap();
                match argv[0].as_str() {
                    "menu" => {
                        let entry = menu.iter().find(|(id, _)| *id == argv[2]);
                        assert!(argv[2] == "root" || entry.is_some_and(|(_, entry)| !entry.runs), "{open}");
                    }
                    _ => assert!(argv[2].starts_with(SITE), "{open}"),
                }
            }
            for (id, entry) in &menu {
                if entry.runs {
                    assert!(opening_in(&format!("menu:{id}"), || menu.clone()).is_err(), "{id}");
                }
            }
        }
    }

    #[test]
    fn only_what_is_in_the_index_can_be_opened() {
        let paths = with_menu(MENU_4_6);
        for bad in [
            "",
            "menu:",
            "menu:nope",
            "menu:system.shutdown",
            "manual:",
            "manual:nope",
            "manual:../x",
            "https://example.com",
            "manual:themes?x",
        ] {
            assert!(opening(bad, &paths).is_err(), "{bad}");
        }
        assert_eq!(opening("menu:setup", &paths).unwrap(), ["menu", "summon", "setup"]);
        assert_eq!(opening("manual:themes", &paths).unwrap()[2], "https://omarchy.org/manual/themes/");
        assert_eq!(opening("manual:guis#disktree", &paths).unwrap()[2], "https://omarchy.org/manual/guis/#disktree");
    }

    #[test]
    fn without_a_menu_or_keys_the_manual_is_still_there() {
        let index = Index::new(&temp_paths(), None);
        assert!(titles(&index, "sign a pdf")[0].contains("Signed"));
    }

    /// What Makase cannot say itself, a list or a panel of this desktop shows.
    #[test]
    fn a_question_goes_where_its_answer_is() {
        let kit = crate::cards::tests::Kit::new();
        let card = |request: &str| match crate::reader::read(request, &kit.here()) {
            crate::cards::Read::One(reading) => reading.card.map_or("", |card| card.id),
            _ => "",
        };
        for (request, wanted) in [
            ("did i miss any messages during my call", "alerts.show"),
            ("let me see what messages i missed", "alerts.show"),
            ("which speaker is being used", "ask.output"),
            ("are my earbuds connected", "ask.devices"),
            ("do i need to plug this in soon", "panel.power"),
            ("wheres the thing where i change the wifi", "panel.wifi"),
            ("what other looks have i got", "theme.pick"),
            ("what week number is it", "ask.day"),
            ("what day is the 15th", "ask.day"),
            ("why is this thing so slow today", "open.activity"),
            ("whats making the fan spin", "open.activity"),
            ("open the thing that shows what is using my computer up", "open.activity"),
            ("plugged in or not?", "panel.power"),
            ("charger in?", "panel.power"),
            ("did i plug it in", "panel.power"),
            ("will it last all day", "panel.power"),
            ("how much battery do my headphones have", "ask.devices"),
            ("are the headphones full", "panel.bluetooth"),
            ("is my mouse connected", "ask.devices"),
            ("are there any other wifis here", "panel.wifi"),
            ("am i still on the hotspot", "panel.wifi"),
            ("are there any updates for this thing", "ask.updates"),
            ("any updates waiting?", "ask.updates"),
            ("does it need an update", "ask.updates"),
            ("is my laptop up to date", "ask.updates"),
            ("how old is this system", "about.show"),
            ("what graphics card do i have", "ask.graphics"),
            ("what are the specs of this thing", "ask.parts"),
            ("how long has this been running", "ask.uptime"),
            ("show me the menu", "open.menu"),
            ("where did the menu go", "open.menu"),
            ("where can i see which keys do what", "keys.show"),
            ("is there a list of keys somewhere", "keys.show"),
            ("what i copied before show me", "panel.clipboard"),
            ("i copied something earlier and need it back", "panel.clipboard"),
            ("where is the picture i just took of the screen", "open.shot"),
            ("where did the recording go", "open.folder"),
            // `state` says where they are saved.
            ("where are the screen recordings saved", ""),
            ("where is the recycle bin", "open.folder"),
            ("what is running in the background", "open.activity"),
            ("is something hogging the cpu", "open.activity"),
            ("anything new while i was gone", "alerts.show"),
            ("did i set an alarm for tomorrow", "reminders.show"),
            ("is the cable in", "panel.power"),
            ("running on battery or plugged in", "panel.power"),
            ("will the laptop make it through the meeting", "panel.power"),
            ("any other networks around", "panel.wifi"),
            ("how much uptime", "ask.uptime"),
            ("i cant find the menu", "open.menu"),
            ("find the recording i just made", "open.folder"),
            ("what does each key do", "keys.show"),
            ("the text i copied this morning, i need it", "panel.clipboard"),
            ("should i update", "ask.updates"),
            ("how many days has it been on", "ask.uptime"),
            ("how long since the last restart", "ask.uptime"),
            ("did i remember to plug this in", "panel.power"),
            ("what do all these keys do", "keys.show"),
            ("did anything happen while i was away", "alerts.show"),
            ("is there something to update", "ask.updates"),
            ("where does it save my screen recordings", ""),
            ("where is my last recording", "open.folder"),
            ("where are the deleted files", "open.folder"),
            ("the picture of the screen i made, where is it", "open.shot"),
            // These are about something else.
            ("start the recording", "record.start"),
            ("is the phone plugged in", ""),
            ("will the milk last all day", ""),
            ("is the iron on or not", ""),
            ("will i make it through the meeting", ""),
            ("is my essay up to date", ""),
            ("any updates from the landlord", ""),
            ("how old is this joke", ""),
            ("what did the recording say", ""),
            ("anything new in the paper", ""),
            ("how long should eggs cook", ""),
            ("did i miss the bus", ""),
            ("did i get any emails", ""),
            ("what did i miss in class", ""),
            ("is the printer connected", ""),
            ("should i plug the tv in", ""),
            ("how hot is it outside", "ask.weather"),
            ("what makes my code slow", ""),
            ("what is filling up my computer", ""),
            ("what other colors go with green", ""),
        ] {
            assert_eq!(card(request), wanted, "{request}");
        }
    }
}

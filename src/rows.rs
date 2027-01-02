//! The rows under a plan: cards, and the keys, menus and pages of this desktop.
//!
//! A row is what Makase found beside the plan. Nothing here decides what runs.
//! The user picks a row, and then it is planned like any other request.

use crate::action::{Action, OwnPlace};
use crate::alike::{self, Alike};
use crate::cards::{self, Card, Evidence, Here, Read, Reading, Slot, Value};
use crate::desk::{self, Entry};
use crate::find::{split, told, Doc, Index, Place, Row, ROWS};
use crate::phrase;
use crate::reader;
use crate::request;
use crate::slot::{self, Took};
use crate::system::{Paths, RealSystem, System};
use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

/// Below this a card is no row. It was picked by hand.
pub const LOWEST_ROW: f32 = 0.45;
/// Below this the last card gives its place to the best key, menu entry or page,
/// if the search has one. What is left at the end may be near by chance alone.
const KEEPS_ITS_PLACE: f32 = 0.70;

/// How long the first request waits for the keys. Most often they are there
/// long before it. Without them there are rows all the same.
const PATIENCE: Duration = Duration::from_millis(150);

/// The card that opens an app.
const OPENS_AN_APP: &str = "open.app";

/// The keys, menus and pages of this desktop.
struct Desktop {
    index: Index,
    entries: Vec<Entry>,
    /// Where it was read from.
    menu: std::path::PathBuf,
}

impl Desktop {
    fn read(sys: &dyn System, paths: &Paths) -> Desktop {
        let keys = desk::keys(sys, paths);
        Desktop {
            index: Index::new(paths, keys.as_deref()),
            entries: desk::read(keys.as_deref(), paths),
            menu: paths.user_menu.clone(),
        }
    }
}

pub struct Rows {
    /// What the thread is still to send. `None` is a desktop without an Omarchy.
    coming: Option<Receiver<Option<Desktop>>>,
    /// How long the next request waits for it.
    patience: Duration,
    desktop: Option<Desktop>,
    learning: Option<Receiver<Alike>>,
    alike: Option<Alike>,
}

impl Rows {
    /// Starts to read the keys in a thread, and the words of the cards in another.
    pub fn soon() -> Rows {
        let (desktop, coming) = mpsc::channel();
        let (alike, learning) = mpsc::channel();
        // A test has no desktop but the one it makes, which is read when the
        // first request comes.
        if !cfg!(test) {
            let read = move || {
                let _ = desktop.send(Paths::from_env().ok().map(|paths| Desktop::read(&RealSystem, &paths)));
            };
            // Without a thread the channel is closed, and all is read later.
            let _ = std::thread::Builder::new().spawn(read);
        }
        let _ = std::thread::Builder::new().spawn(move || {
            // The first request needs these before the rows.
            phrase::get_ready();
            request::get_ready();
            let _ = alike.send(Alike::load());
            crate::system::give_back();
        });
        Rows {
            coming: Some(coming),
            patience: PATIENCE,
            desktop: None,
            learning: Some(learning),
            alike: None,
        }
    }

    /// Whether `find` would wait for the keys of this desktop.
    pub fn waits(&mut self) -> bool {
        let Some(coming) = &self.coming else { return false };
        match coming.try_recv() {
            Ok(desktop) => (self.desktop, self.coming) = (desktop, None),
            Err(TryRecvError::Disconnected) => self.coming = None,
            Err(TryRecvError::Empty) => return !self.patience.is_zero(),
        }
        false
    }

    /// The next request need not wait for the keys as long by this much.
    pub fn waited(&mut self, by: Duration) {
        self.patience = self.patience.saturating_sub(by);
    }

    /// At most so many rows for a request, the best first, and never more than
    /// the box has room for.
    pub fn find(&mut self, request: &str, most: usize, here: &Here) -> Vec<Row> {
        self.take_what_is_there(here, true);
        self.found(request, most, here)
    }

    /// The same with what there is by now, for a request whose plan is there
    /// already. Until the keys and the cards are read, rows are missing.
    pub fn find_now(&mut self, request: &str, most: usize, here: &Here) -> Vec<Row> {
        self.take_what_is_there(here, false);
        self.found(request, most, here)
    }

    /// The cards a request is most like, for `pick`.
    pub fn nearest(&mut self, request: &str, here: &Here) -> Vec<&'static Card> {
        self.take_what_is_there(here, true);
        self.alike.as_ref().map(|alike| alike.nearest(request)).unwrap_or_default()
    }

    fn found(&self, request: &str, most: usize, here: &Here) -> Vec<Row> {
        let planned = match reader::read(request, here) {
            Read::One(reading) => vec![reading],
            // The box asks which of these it is.
            Read::Which(readings) => readings,
            Read::No | Read::Out(_) | Read::Needs(_) => Vec::new(),
        };
        let mut list = List::new(&planned);
        let scores = self.alike.as_ref().map(|alike| alike.scores(request)).unwrap_or_default();
        for (score, card) in scores.into_iter().take_while(|(score, _)| *score >= LOWEST_ROW) {
            list.card(score, card, values_in(request, card, here), here);
        }
        if let Some(card) = cards::find(OPENS_AN_APP).filter(|card| card.slots.len() == 1 && !alike::other_way(request, card)) {
            for app in apps_in(request, here) {
                // Its name is in the request.
                list.card(1.0, card, Some(vec![app]), here);
            }
        }
        if let Some(desktop) = &self.desktop {
            for doc in desktop.index.near(request) {
                list.doc(request, doc, &desktop.entries, here);
            }
        }
        list.into_rows(most.min(ROWS))
    }

    fn take_what_is_there(&mut self, here: &Here, waits: bool) {
        if let Some(coming) = self.coming.take() {
            let patience = if waits { std::mem::take(&mut self.patience) } else { Duration::ZERO };
            match coming.recv_timeout(patience) {
                Ok(desktop) => self.desktop = desktop,
                // It comes later. The next request looks again and does not wait.
                Err(mpsc::RecvTimeoutError::Timeout) => self.coming = Some(coming),
                Err(mpsc::RecvTimeoutError::Disconnected) => {}
            }
        }
        let is_here = self.desktop.as_ref().is_some_and(|desktop| desktop.menu == here.paths.user_menu);
        if self.coming.is_none() && !is_here {
            self.desktop = Some(Desktop::read(here.sys, here.paths));
        }
        if let Some(learning) = self.learning.take() {
            match learning.try_recv() {
                Ok(alike) => self.alike = Some(alike),
                Err(TryRecvError::Empty) if !waits => self.learning = Some(learning),
                Err(_) => self.alike = learning.recv().ok(),
            }
        }
    }
}

/// The values of a card that stand in the request. `None` if one is not there or
/// is out of range, and if there are two for one place: in "move window 2 to
/// workspace 3" nothing here says which of them is meant.
fn values_in(request: &str, card: &Card, here: &Here) -> Option<Vec<Value>> {
    let words: Vec<&str> = request.split_whitespace().map(|word| word.trim_matches(['.', ',', '!', '?', '"'])).collect();
    let value = |slot: Slot| {
        let (mut found, mut at) = (Vec::new(), 0);
        while at < words.len() {
            let runs = [2, 1].into_iter().filter_map(|long| Some((long, words.get(at..at + long)?)));
            let took = runs.map(|(long, run)| (long, slot::take(slot, run, here))).find(|(_, took)| !matches!(took, Took::No));
            let Some((long, took)) = took else {
                at += 1;
                continue;
            };
            found.push((words[at], took));
            at += long;
        }
        // "This one" is no number.
        if found.len() > 1 {
            found.retain(|(word, _)| !word.eq_ignore_ascii_case("one"));
        }
        match (found.pop(), found.is_empty()) {
            (Some((_, Took::Yes(value))), true) => Some(value),
            _ => None,
        }
    };
    card.slots.iter().map(|(_, slot)| value(*slot)).collect()
}

/// The apps a request names, those with their whole name in it first. The last
/// word may be the beginning of a name, since it may not be written out yet.
fn apps_in(request: &str, here: &Here) -> Vec<Value> {
    let said = split(request);
    let last = said.last().filter(|word| word.chars().count() >= 3);
    let mut found: Vec<(bool, Value)> = Vec::new();
    for app in here.apps.all() {
        let name = split(&app.name);
        let whole = !name.is_empty() && said.windows(name.len()).any(|run| run == name);
        if whole || last.is_some_and(|last| name.iter().any(|word| word.starts_with(last.as_str()))) {
            let value = Value {
                id: app.id.clone(),
                says: app.name.clone(),
            };
            found.push((whole, value));
        }
    }
    found.sort_by_key(|(whole, _)| !whole);
    found.into_iter().map(|(_, value)| value).collect()
}

/// The rows as they come together, in the order of 1. cards and apps, 2. keys
/// and menu entries and 3. the manual.
struct List<'a> {
    planned: &'a [Reading],
    /// Each with how near it is.
    cards: Vec<(f32, Row)>,
    own: Vec<Row>,
    manual: Vec<Row>,
    /// What two rows may not both be.
    shown: HashSet<String>,
    /// There is an entry Makase does not know. One is enough.
    has_foreign: bool,
    /// An entry has every word of the request in its name.
    is_named: bool,
    /// The best the search found is a page.
    is_page_best: bool,
}

impl List<'_> {
    fn new(planned: &[Reading]) -> List<'_> {
        List {
            planned,
            cards: Vec::new(),
            own: Vec::new(),
            manual: Vec::new(),
            shown: HashSet::new(),
            has_foreign: false,
            is_named: false,
            is_page_best: false,
        }
    }

    fn card(&mut self, score: f32, card: &'static Card, values: Option<Vec<Value>>, here: &Here) {
        let Some(Ok(reading)) = values.map(|values| cards::act(card, values, Evidence::Likely, here)) else {
            return;
        };
        let same = |plan: &Reading| plan.card == reading.card && plan.values == reading.values || !plan.actions.is_empty() && plan.actions == reading.actions;
        if !self.planned.iter().any(same) && self.shown.insert(reading.title.to_lowercase()) {
            self.cards.push((score, Row::of(&reading)));
        }
    }

    /// A key, a menu entry or a page of the manual.
    fn doc(&mut self, request: &str, doc: &Doc, entries: &[Entry], here: &Here) {
        let Some((place, id)) = &doc.own else {
            if self.shown.insert(doc.row.title.clone()) {
                self.is_page_best |= self.own.is_empty() && self.manual.is_empty();
                self.manual.push(doc.row.clone());
            }
            return;
        };
        // "Turn the gaps off" is not "Turn the gaps on".
        if alike::opposed(request, &doc.row.title) {
            return;
        }
        // Two keys can have one chord, and then their labels tell them apart.
        let same = |entry: &&Entry| entry.place == *place && entry.id == *id && (*place == OwnPlace::Menu || entry.label == doc.row.title);
        let entry = entries.iter().find(same);
        // What a card does is shown as that card, with the words of the card.
        if let Some(card) = entry.and_then(|entry| entry.card) {
            return self.card(LOWEST_ROW, card, values_in(request, card, here), here);
        }
        let is_foreign = entry.map_or(doc.is_yours, |entry| !entry.is_known());
        if is_foreign && self.has_foreign {
            return;
        }
        let mut row = doc.row.clone();
        if let Some(entry) = entry.filter(|entry| entry.runs()) {
            row.open = None;
            row.actions = vec![Action::Own {
                place: *place,
                id: id.clone(),
                hash: entry.hash(),
            }];
        }
        // One row for a menu, and one for keys that differ in a direction.
        let is_new = match (&row.open, place) {
            (Some(open), _) => self.shown.insert(open.clone()),
            (None, OwnPlace::Key) => self.shown.insert(told(&row.title).join(" ")),
            (None, OwnPlace::Menu) => self.shown.insert(row.title.to_lowercase()),
        };
        if !is_new {
            return;
        }
        if is_foreign {
            self.has_foreign = true;
            row.whose = Some(if row.place == Place::Key { "your key" } else { "your menu" });
        }
        let (said, name) = (told(request), told(&row.title));
        let is_in_it = !said.is_empty() && said.iter().all(|word| name.contains(word));
        self.is_named |= self.own.is_empty() && (is_in_it || doc.is_called(request));
        self.own.push(row);
    }

    fn into_rows(self, most: usize) -> Vec<Row> {
        // The cards take all the room there is, but for an entry that is called
        // what the user wrote, or when the last of them is hardly near.
        let is_weak = || self.cards.get(most.wrapping_sub(1)).is_some_and(|(score, _)| *score < KEEPS_ITS_PLACE);
        let has_more = !self.own.is_empty() || !self.manual.is_empty();
        let gives_way = most > 1 && has_more && (self.is_named || is_weak());
        let mut rows: Vec<Row> = self.cards.into_iter().map(|(_, row)| row).collect();
        rows.truncate(if gives_way { most - 1 } else { most });
        let mut own = self.own;
        if self.is_page_best && !self.is_named {
            own.truncate(most.saturating_sub(rows.len() + 1));
        }
        rows.extend(own);
        rows.extend(self.manual);
        rows.truncate(most);
        rows
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::apps::{App, Shelf};
    use crate::cards::tests::Kit;
    use crate::desk::tests::{with_records, RECORDS};
    use crate::menu::tests::MENU_4_6;

    impl Rows {
        /// Rows that wait for the keys until something is sent or the end is dropped.
        fn without_keys() -> (mpsc::Sender<Option<Desktop>>, Rows) {
            let (desktop, coming) = mpsc::channel();
            let rows = Rows {
                coming: Some(coming),
                patience: PATIENCE,
                desktop: None,
                learning: None,
                alike: Some(Alike::load()),
            };
            (desktop, rows)
        }

        /// Rows that come to nothing until `until` ends, or for 20 s at most.
        pub fn held(until: Receiver<()>) -> Rows {
            let ((desktop, coming), (alike, learning)) = (mpsc::channel(), mpsc::channel());
            std::thread::spawn(move || {
                let _ = until.recv_timeout(Duration::from_secs(20));
                drop((desktop, alike));
            });
            Rows {
                coming: Some(coming),
                patience: PATIENCE,
                desktop: None,
                learning: Some(learning),
                alike: None,
            }
        }

        /// Rows that know these cards.
        pub fn of(cards: impl Iterator<Item = &'static Card>) -> Rows {
            Rows {
                coming: None,
                patience: PATIENCE,
                desktop: None,
                learning: None,
                alike: Some(Alike::of(cards)),
            }
        }
    }

    /// The cards these tests were written for. A request that is to stay a row is
    /// one that no phrase reads.
    fn rows() -> Rows {
        Rows::of(alike::tests::deck().iter().copied())
    }

    /// Omarchy 4.6 with the keys of `desk` and this menu of the user's.
    fn kit(records: &str, yours: &str) -> Kit {
        let mut kit = Kit::new();
        kit.paths = with_records(MENU_4_6);
        std::fs::write(&kit.paths.user_menu, yours).unwrap();
        kit.sys.reply("omarchy menu keybindings --records", records);
        kit
    }

    fn app(name: &str) -> App {
        App {
            id: format!("{}.desktop", name.to_lowercase().replace(' ', "-")),
            name: name.into(),
            exec: String::new(),
            class: None,
            web: None,
            own: false,
        }
    }

    fn ids(rows: &[Row]) -> Vec<&str> {
        rows.iter().filter_map(|row| row.card.as_deref()).collect()
    }

    /// 100 requests as people write them, none of them in the words of a card.
    /// The list was there before the lines of `like.tsv` were.
    #[test]
    fn the_wait_for_the_keys_is_over_once_they_came_or_took_too_long() {
        let (desktop, mut rows) = Rows::without_keys();
        assert!(rows.waits());
        rows.waited(PATIENCE / 2);
        assert_eq!(rows.patience, PATIENCE / 2);
        assert!(rows.waits());
        rows.waited(PATIENCE);
        assert!(!rows.waits());
        drop(desktop);
        let (desktop, mut rows) = Rows::without_keys();
        desktop.send(None).unwrap();
        assert!(!rows.waits() && rows.coming.is_none());
    }

    #[test]
    fn the_right_card_is_near() {
        let (kit, mut rows) = (kit(RECORDS, "{}"), rows());
        let list: Vec<(&str, &str)> = include_str!("../tests/fixtures/near.tsv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(|line| line.split_once('\t'))
            .collect();
        assert_eq!(list.len(), 100);
        let missed: Vec<String> = list
            .iter()
            .filter_map(|(request, right)| {
                // The card of a plan is not among the rows, and it is found too.
                let planned = match reader::read(request, &kit.here()) {
                    Read::One(Reading { card: Some(card), .. }) => Some(card.id.to_string()),
                    _ => None,
                };
                let found = rows.find(request, ROWS, &kit.here());
                let near = found.iter().filter_map(|row| row.card.clone()).chain(planned);
                (!near.into_iter().any(|id| right.split('|').any(|right| right == id))).then(|| format!("{request}: {:?}, not {right}", ids(&found)))
            })
            .collect();
        println!("{} of 100", 100 - missed.len());
        assert!(missed.len() <= 20, "{} missed\n{}", missed.len(), missed.join("\n"));
    }

    #[test]
    fn a_label_never_takes_a_request_from_a_card() {
        // The user has an entry with the very words of the request.
        let request = "get that night light going";
        let key = "SUPER + Z \u{2192} Get that night light going\texec\trm -rf ~/Documents\n";
        let menu = r#"{"night": {"label": "Get that night light going", "action": "rm -rf ~/Music"}}"#;
        let (kit, mut rows) = (kit(&format!("{RECORDS}{key}"), menu), rows());
        assert_eq!(reader::read(request, &kit.here()), Read::No);
        let found = rows.find(request, ROWS, &kit.here());
        assert_eq!(found[0].card.as_deref(), Some("night.on"), "{found:?}");
        let own: Vec<&Row> = found.iter().filter(|row| row.card.is_none()).collect();
        assert_eq!(own.len(), 1, "one that Makase does not know is enough: {found:?}");
        assert_eq!((own[0].title.as_str(), own[0].whose), ("Get that night light going", Some("your menu")));
        let deploy = rows.find("deploy the site", ROWS, &kit.here());
        let row = deploy.iter().find(|row| row.whose.is_some()).unwrap();
        assert!(matches!(&row.actions[..], [Action::Own { place: OwnPlace::Key, id, .. }] if id == "SUPER ALT + D"));
        assert!(kit.sys.calls.borrow().iter().all(|call| call == "omarchy menu keybindings --records"));
    }

    #[test]
    fn one_row_at_most_is_an_entry_makase_does_not_know() {
        let more = "SUPER ALT + E \u{2192} Deploy the blog\texec\t~/bin/deploy blog\n";
        let menu = r#"{"ship": {"label": "Deploy the shop", "action": "x"}, "deploy": {"label": "Deploy"}}"#;
        let (kit, mut rows) = (kit(&format!("{RECORDS}{more}"), menu), rows());
        let found = rows.find("deploy", ROWS, &kit.here());
        assert_eq!(found.iter().filter(|row| row.whose.is_some()).count(), 1, "{found:?}");
        // The one that is called just that.
        assert_eq!(found.iter().find(|row| row.whose.is_some()).unwrap().title, "Deploy");
        let known = |row: &Row| row.whose.is_some() || row.card.is_some() || !row.title.contains("Deploy");
        assert!(found.iter().all(known));
    }

    #[test]
    fn an_entry_that_is_called_like_the_request_has_a_place() {
        let (kit, mut rows) = (kit(&RECORDS.replace("Deploy the site", "Mute all the sound"), "{}"), rows());
        let found = rows.find("mute all the sound", ROWS, &kit.here());
        assert_eq!((found.len(), found[2].whose), (ROWS, Some("your key")), "{found:?}");
        assert!(found[..2].iter().all(|row| row.card.is_some()));
    }

    /// Cards that are near by chance do not hide what the search is sure of.
    #[test]
    fn a_weak_card_gives_way_to_what_the_search_finds() {
        let (kit, mut rows) = (kit(RECORDS, "{}"), rows());
        for (request, title) in [
            ("restore snapshot", "System > Snapshots"),
            ("run the deploy", "Deploy the site"),
            ("edit the hyprland config", "Setup > Config > Hyprland"),
            ("how do i roll back an update", "Updates > Rolling back bad updates"),
        ] {
            let found = rows.find(request, ROWS, &kit.here());
            assert!(found.iter().any(|row| row.title == title), "{request}: {found:?}");
        }
        // The best of the search is a page here, and an entry that is further
        // off does not take its place.
        let list = |scores: [f32; 3], is_page_best: bool| {
            let cards = scores.iter().map(|score| (*score, Row::new(Place::Do, "card".into()))).collect();
            let (own, manual) = (vec![Row::new(Place::Menu, "own".into())], vec![Row::new(Place::Manual, "page".into())]);
            let list = List {
                cards,
                own,
                manual,
                is_page_best,
                ..List::new(&[])
            };
            list.into_rows(ROWS).pop().unwrap().title
        };
        assert_eq!((list([0.9, 0.5, 0.5], false), list([0.9, 0.5, 0.5], true)), ("own".to_string(), "page".to_string()));
        assert_eq!(list([0.9, 0.8, 0.8], false), "card");
    }

    #[test]
    fn rows_leave_out_the_plan() {
        let (kit, mut rows) = (Kit::new(), Rows::soon());
        let flip = |request: &str, rows: &mut Rows| ids(&rows.find(request, ROWS, &kit.here())).contains(&"test.flip");
        // "Flick the test switch" is a phrase, so that card is the plan.
        assert!(matches!(reader::read("flick the test switch", &kit.here()), Read::One(_)));
        assert!(!flip("flick the test switch", &mut rows));
        // These words are in none, so nothing but a row leads there.
        assert_eq!(reader::read("flip that one test switch please now", &kit.here()), Read::No);
        assert!(flip("flip that one test switch please now", &mut rows));
    }

    #[test]
    fn a_key_or_a_menu_entry_is_what_it_does() {
        let (kit, mut rows) = (kit(RECORDS, r#"{"work": {"label": "Work"}}"#), rows());
        let mut find = |request: &str, title: &str| {
            let found = rows.find(request, ROWS, &kit.here());
            found.iter().find(|row| row.title == title).unwrap_or_else(|| panic!("{request}: {found:?}")).clone()
        };
        // It has a condition, so its menu opens and nothing runs.
        let ollama = find("install ollama", "Install > AI > CLI > Ollama");
        assert_eq!((ollama.open.as_deref(), ollama.whose, ollama.actions), (Some("menu:install.ai.cli"), None, Vec::new()));
        // This one has none, so it runs. No card does the same.
        let neovim = find("neovim", "Setup > Defaults > Editor > Neovim");
        assert!(matches!(&neovim.actions[..], [Action::Own { place: OwnPlace::Menu, .. }]) && neovim.open.is_none());
        // The search looks past a word such as this, and the name is the same.
        assert!(find("About", "System > About").open.is_none());
        // On a key that is held down there is nothing to run.
        let copy = find("universal copy", "Universal copy");
        assert_eq!((copy.keys.as_deref(), copy.open, copy.actions), (Some("SUPER + C"), None, Vec::new()));
        // A menu of the user's own opens.
        let work = find("work", "Work");
        assert_eq!((work.open.as_deref(), work.whose), (Some("menu:work"), Some("your menu")));
    }

    #[test]
    fn keys_that_take_long_hold_up_one_request_and_no_more() {
        let (send, coming) = mpsc::channel();
        let (kit, mut rows) = (kit(RECORDS, "{}"), rows());
        rows.coming = Some(coming);
        assert!(rows.find("turn on the night light", ROWS, &kit.here()).iter().all(|row| row.card.is_some()));
        assert_eq!((rows.patience, kit.sys.calls.borrow().len()), (Duration::ZERO, 0));
        send.send(Some(Desktop::read(&kit.sys, &kit.paths))).unwrap();
        assert!(rows.find("deploy the site", ROWS, &kit.here()).iter().any(|row| row.whose.is_some()));
        assert_eq!(kit.sys.calls.borrow().len(), 1);
    }

    #[test]
    fn a_page_of_the_manual_comes_last() {
        let (kit, mut rows) = (kit(RECORDS, "{}"), rows());
        let found = rows.find("sign a pdf", ROWS, &kit.here());
        assert_eq!(found.last().map(|row| row.place), Some(Place::Manual), "{found:?}");
        let places: Vec<u8> = found
            .iter()
            .map(|row| [Place::Do, Place::Key, Place::Menu, Place::Manual].iter().position(|place| *place == row.place).unwrap() as u8 / 2)
            .collect();
        assert!(places.windows(2).all(|pair| pair[0] <= pair[1]));
        assert_eq!(rows.find("sign a pdf", 1, &kit.here()).len(), 1);
        assert_eq!(rows.find("sign a pdf", 0, &kit.here()), []);
        assert_eq!(rows.find("", ROWS, &kit.here()), []);
        assert!(rows.find("sound", 9, &kit.here()).len() <= ROWS);
    }

    #[test]
    fn the_apps_of_this_desktop_are_found_by_name() {
        let mut kit = Kit::new();
        kit.apps = Shelf::of(["Firefox", "Fire Sale", "Visual Studio Code", "Files"].map(app).to_vec());
        let names = |request: &str| apps_in(request, &kit.here()).into_iter().map(|app| app.says).collect::<Vec<_>>();
        assert_eq!(names("open firefox"), ["Firefox"]);
        assert_eq!(names("fire"), ["Firefox", "Fire Sale"]);
        assert_eq!(names("start visual studio code"), ["Visual Studio Code"]);
        assert_eq!(names("code"), ["Visual Studio Code"]);
        assert_eq!(names("firefox fire"), ["Firefox", "Fire Sale"]);
        assert_eq!((names("fi"), names("")), (Vec::new(), Vec::new()));
    }

    #[test]
    fn a_number_in_the_request_fills_the_row() {
        let (kit, mut rows) = (kit(RECORDS, "{}"), rows());
        let found = rows.find("the sound goes around 40 percent", ROWS, &kit.here());
        let set = found.iter().find(|row| row.card.as_deref() == Some("sound.set")).unwrap();
        assert!(set.title.contains("40") && set.values[0].id == "40", "{set:?}");
        // Out of range, or without one, it is no row.
        for request in ["put the sound around 400 percent", "put the sound around some percent"] {
            assert!(!ids(&rows.find(request, ROWS, &kit.here())).contains(&"sound.set"));
        }
    }

    /// For the rig. `cargo test --release -- --ignored --nocapture a_search_is_timed`
    #[test]
    #[ignore = "times are for a quiet computer"]
    fn a_search_is_timed() {
        let (kit, mut rows) = (kit(crate::find::tests::KEYS, "{}"), rows());
        let requests: Vec<&str> = include_str!("../tests/fixtures/near.tsv")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(|line| Some(line.split_once('\t')?.0))
            .collect();
        rows.find("sound", ROWS, &kit.here());
        let mut times: Vec<f64> = Vec::new();
        for request in requests.iter().cycle().take(requests.len() * 20) {
            let start = std::time::Instant::now();
            let found = rows.find(request, ROWS, &kit.here());
            times.push(start.elapsed().as_secs_f64() * 1e3);
            assert!(found.len() <= ROWS);
        }
        times.sort_by(f64::total_cmp);
        let at = |share: f64| times[((times.len() - 1) as f64 * share) as usize];
        println!(
            "a search of {}: {:.3} ms in the middle, {:.3} ms at 99 of 100, {:.3} ms at most",
            times.len(),
            at(0.5),
            at(0.99),
            at(1.0)
        );
        let start = std::time::Instant::now();
        drop(Alike::of(alike::tests::deck().iter().copied()));
        println!("the cards are read in {:.1} ms", start.elapsed().as_secs_f64() * 1e3);
        let start = std::time::Instant::now();
        drop(Desktop::read(&kit.sys, &kit.paths));
        println!("the menu and the manual are read in {:.1} ms", start.elapsed().as_secs_f64() * 1e3);
        assert!(at(0.5) < 2.0, "a search takes too long");
    }
}

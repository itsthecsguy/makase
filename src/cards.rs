//! The cards: what Makase can do, one entry each, with the words the box shows.
//!
//! A card says how it is done, what it costs when it was not meant, and how
//! the box behaves around it. The phrases that lead to it are in
//! `src/data/phrases`, and `reader` holds a request against them. No card is
//! ever written by the model.

use crate::action::Action;
use crate::apps;
use crate::catalog::Catalog;
use crate::grammar::Lists;
use crate::look;
use crate::switch::Switch;
use crate::system::{Paths, System};
use crate::talkback::Open;
use serde::{Deserialize, Serialize};
use serde_json::json;

mod open;
mod outside;
mod questions;
mod timed;
mod today;
mod values;
mod windows;

#[derive(Debug, PartialEq, Eq)]
pub struct Card {
    /// `window.full`. Never renamed once released, the journal holds it.
    pub id: &'static str,
    /// What the row and the plan say. `{app}` is filled by the slot.
    pub title: &'static str,
    /// What the box says after it. `{app}` as above.
    pub done: &'static str,
    pub how: How,
    pub effect: Effect,
    /// The Enter it gets at best.
    pub at_most: Enter,
    pub leaves: Leaves,
    pub way: Way,
    /// Names from `cover::THINGS`.
    pub things: &'static [&'static str],
    pub slots: &'static [(&'static str, Slot)],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// The words of a command in `policy`. `{}` is the value of the first slot.
    Cmd(&'static str),
    /// A setting and its value. `{}` as above. Two with a space between them get the
    /// same one.
    Set(&'static str, &'static str),
    /// A switch and the way it should be.
    Switch(Switch, bool),
    /// Which command it is depends on the desktop: dark, light, a step of text size.
    Look(look::Pick),
    Do(Owner),
    /// A question. The owner answers with `tell`.
    Tell(Owner),
}

/// The module that carries out a deed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Window,
    Media,
    Apps,
    Outside,
    Screen,
    Timer,
    Fact,
    #[cfg(test)]
    Test,
}

impl Owner {
    /// The name the journal has for it.
    pub fn name(self) -> &'static str {
        match self {
            Owner::Window => "window",
            Owner::Media => "media",
            Owner::Apps => "apps",
            Owner::Outside => "outside",
            Owner::Screen => "screen",
            Owner::Timer => "timer",
            Owner::Fact => "fact",
            #[cfg(test)]
            Owner::Test => "test",
        }
    }

    pub fn named(name: &str) -> Option<Owner> {
        let all = [
            Owner::Window,
            Owner::Media,
            Owner::Apps,
            Owner::Outside,
            Owner::Screen,
            Owner::Timer,
            Owner::Fact,
            #[cfg(test)]
            Owner::Test,
        ];
        all.into_iter().find(|owner| owner.name() == name)
    }
}

/// What it costs when it was not meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// Undo reverses it.
    Back,
    /// Nothing is lost.
    Free,
    /// It cuts a connection or an input.
    Cuts,
    /// Work can be lost, or it cannot be reversed.
    Loses,
    /// It installs something, wants a password or costs something.
    Asks,
}

impl Effect {
    /// True for one that takes two presses of Enter, however clear the request is.
    pub fn is_risky(self) -> bool {
        matches!(self, Effect::Cuts | Effect::Loses | Effect::Asks)
    }

    /// The one of the two that costs more.
    pub fn worse(self, other: Effect) -> Effect {
        let cost = |effect: Effect| match effect {
            Effect::Back => 0,
            Effect::Free => 1,
            Effect::Asks => 2,
            Effect::Cuts => 3,
            Effect::Loses => 4,
        };
        if cost(other) > cost(self) {
            other
        } else {
            self
        }
    }
}

/// How sure the reading of a request is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    Guess,
    Likely,
    /// A phrase fits from end to end.
    Whole,
}

/// Which Enter a plan takes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Enter {
    #[default]
    Twice,
    /// One, once the plan has stood for a moment.
    Read,
    /// The first one, also when it came before the plan.
    Now,
}

/// What the box does around the change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Leaves {
    Stays,
    /// It starts the change and then closes.
    Goes,
    /// It closes, and then the change runs.
    First,
}

/// Which way the card goes, to tell it from its opposite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    On,
    Off,
    Up,
    Down,
    Left,
    Right,
    Open,
    Close,
    Next,
    Back,
    Set,
    Show,
}

/// What a request has to fill in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    App,
    Site,
    Address,
    Folder,
    /// Something the user keeps on the disk, such as "the letter from the bank".
    File,
    Theme,
    Font,
    Text,
    Number {
        min: i64,
        max: i64,
    },
    Percent {
        min: i64,
        max: i64,
    },
    /// `left`, `right`, `top` or `bottom`.
    Side,
    /// How long something goes on, or how long until it starts.
    Length,
    /// A time of day.
    Clock,
    /// A length that is added: "5 more minutes".
    More,
    /// One of the reminders that are set, by its words, its length or its time.
    Reminder,
    /// The size of the picture on the screen, such as `1920x1080`.
    Size,
    /// How often the screen draws it, in Hz.
    Rate,
    /// Which way up the picture is.
    Turn,
    /// Where the sound comes out.
    Output,
    /// The microphone that is used.
    Input,
    City,
    /// Numbers to work out. The only other slot that is not held to a few words.
    Sum,
    /// A day, a time of day, or how long from now.
    When,
    /// One of a short list, such as a menu of Omarchy's or an editor.
    Named(Names),
}

/// What can be in a `Slot::Named`: the value, how it is called, and the words for it.
pub type Names = &'static [(&'static str, &'static str, &'static [&'static str])];

/// A filled slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Value {
    /// What the deed gets: a desktop file id, an https address, a folder name, digits.
    pub id: String,
    /// What the user reads: `Firefox`.
    pub says: String,
}

/// A request that a card, or a list of them, was found for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// `None` for a list of several.
    pub card: Option<&'static Card>,
    pub values: Vec<Value>,
    pub actions: Vec<Action>,
    /// The title with its slots filled. One per line for a list.
    pub title: String,
    /// `done` with its slots filled.
    pub done: String,
    pub evidence: Evidence,
}

impl Reading {
    pub fn basis(&self) -> Basis<'_> {
        Basis {
            evidence: self.evidence,
            card: self.card,
            title: Some(&self.title),
            done: Some(&self.done),
            picked: false,
        }
    }
}

/// What the cards make of a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    No,
    One(Reading),
    /// Two things fit. The box shows them as rows to pick.
    Which(Vec<Reading>),
    /// A value out of range, with the range in words.
    Out(String),
    /// It leaves a slot of the card empty, and the box asks for it.
    Needs(Open),
}

/// What a plan rests on.
#[derive(Debug, Clone, Copy)]
pub struct Basis<'a> {
    pub evidence: Evidence,
    pub card: Option<&'static Card>,
    pub title: Option<&'a str>,
    pub done: Option<&'a str>,
    /// The user picked it from a row.
    pub picked: bool,
}

/// Without a card.
impl Basis<'_> {
    pub const WHOLE: Basis<'static> = Basis::without_card(Evidence::Whole);
    pub const LIKELY: Basis<'static> = Basis::without_card(Evidence::Likely);
    pub const GUESS: Basis<'static> = Basis::without_card(Evidence::Guess);

    const fn without_card(evidence: Evidence) -> Basis<'static> {
        Basis {
            evidence,
            card: None,
            title: None,
            done: None,
            picked: false,
        }
    }
}

/// What the desktop has, as the session read it last.
#[derive(Clone, Copy)]
pub struct Here<'a> {
    pub lists: &'a Lists,
    pub catalog: &'a Catalog,
    pub apps: &'a apps::Shelf,
    pub sys: &'a dyn System,
    pub paths: &'a Paths,
}

pub static TABLES: &[&[Card]] = &[
    today::CARDS,
    outside::CARDS,
    windows::CARDS,
    open::CARDS,
    values::CARDS,
    timed::CARDS,
    questions::CARDS,
    #[cfg(test)]
    crate::deed::test::CARDS,
];

/// The phrases of each table. `phrase` reads them.
pub static PHRASES: &[&str] = &[
    include_str!("data/phrases/today.tsv"),
    include_str!("data/phrases/outside.tsv"),
    include_str!("data/phrases/windows.tsv"),
    include_str!("data/phrases/open.tsv"),
    include_str!("data/phrases/values.tsv"),
    include_str!("data/phrases/timed.tsv"),
    include_str!("data/phrases/questions.tsv"),
    #[cfg(test)]
    crate::deed::test::PHRASES,
];

/// The lists of words that every file of phrases may use.
pub static SHARED: &str = include_str!("data/phrases/shared.tsv");

pub fn all() -> impl Iterator<Item = &'static Card> {
    TABLES.iter().flat_map(|table| table.iter())
}

pub fn find(id: &str) -> Option<&'static Card> {
    all().find(|card| card.id == id)
}

/// The actions of a card with its slots filled, and the reading for it.
pub fn act(card: &'static Card, values: Vec<Value>, evidence: Evidence, here: &Here) -> Result<Reading, String> {
    if values.len() != card.slots.len() {
        return Err(format!("`{}` takes {} values and got {}", card.id, card.slots.len(), values.len()));
    }
    let actions = match card.how {
        How::Look(pick) => look::resolve(pick, here)?,
        _ => fixed(card, &values),
    };
    Ok(Reading {
        card: Some(card),
        actions,
        title: fill(card.title, card, &values),
        done: fill(card.done, card, &values),
        values,
        evidence,
    })
}

/// The actions of a card that are the same on every desktop. None for a
/// question, and none for a look.
fn fixed(card: &Card, values: &[Value]) -> Vec<Action> {
    let first = values.first().map_or("", |value| value.id.as_str());
    match card.how {
        How::Cmd(line) => {
            // Chrome and Steam have an entry of their own in the menu.
            let own = values
                .first()
                .filter(|_| ["app.install", "app.look_up"].contains(&card.id))
                .and_then(crate::apps::more::install_route);
            let line = own.map_or_else(|| line.to_string(), |route| format!("menu summon {route}"));
            vec![Action::Cmd {
                // A value with a space in it is still one word of the command.
                argv: line.split(' ').map(|word| word.replace("{}", first)).collect(),
            }]
        }
        How::Set(keys, to) => keys
            .split(' ')
            .map(|key| Action::Set {
                key: key.into(),
                to: to.replace("{}", first),
            })
            .collect(),
        How::Switch(switch, on) => vec![Action::Cmd { argv: switch.spelled(on) }],
        How::Do(_) => vec![Action::Do {
            card: card.id.into(),
            with: values.iter().map(|value| value.id.clone()).collect(),
            on: None,
        }],
        How::Look(_) | How::Tell(_) => Vec::new(),
    }
}

/// `title` or `done` with the values put in. A value is never read for slots
/// of its own.
pub fn fill(text: &str, card: &Card, values: &[Value]) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let Some((name, behind)) = after.split_once('}') else {
            out.push('{');
            rest = after;
            continue;
        };
        let at = card.slots.iter().position(|(slot, _)| *slot == name);
        match at.and_then(|at| values.get(at)) {
            Some(value) => out.push_str(&value.says),
            None => out.push_str(&format!("{{{name}}}")),
        }
        rest = behind;
    }
    out + rest
}

/// `makase cards`: one JSON object a line. `actions` is there for a card that
/// has no slots and is the same on every desktop.
pub fn list() {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    for card in all() {
        let _ = writeln!(out, "{}", listed(card));
    }
}

fn listed(card: &Card) -> serde_json::Value {
    let mut line = json!({
        "id": card.id,
        "title": card.title,
        "effect": card.effect,
        "at_most": card.at_most,
        "leaves": card.leaves,
    });
    let actions = if card.slots.is_empty() { fixed(card, &[]) } else { Vec::new() };
    if !actions.is_empty() {
        line["actions"] = json!(actions);
    }
    line
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::cover::THINGS;
    use crate::system::fake::{temp_paths, FakeSystem};

    /// A desktop to read requests on, for the tests of every module.
    pub struct Kit {
        pub lists: Lists,
        pub catalog: Catalog,
        pub apps: apps::Shelf,
        pub sys: FakeSystem,
        pub paths: Paths,
    }

    impl Kit {
        pub fn new() -> Kit {
            let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect();
            Kit {
                lists: Lists {
                    themes: names(&["Catppuccin Latte", "Nord", "Tokyo Night"]),
                    fonts: names(&["Hack Nerd Font", "JetBrainsMono Nerd Font"]),
                },
                catalog: Catalog::from_json(include_str!("../tests/fixtures/commands-4.6.0.json")).unwrap(),
                apps: apps::Shelf::empty(),
                sys: FakeSystem::default(),
                paths: temp_paths(),
            }
        }

        pub fn here(&self) -> Here<'_> {
            Here {
                lists: &self.lists,
                catalog: &self.catalog,
                apps: &self.apps,
                sys: &self.sys,
                paths: &self.paths,
            }
        }
    }

    fn card(how: How, slots: &'static [(&'static str, Slot)]) -> &'static Card {
        Box::leak(Box::new(Card {
            id: "example",
            title: "Use the theme {name}",
            done: "{name} is the theme now.",
            how,
            slots,
            ..*find("test.flip").unwrap()
        }))
    }

    fn value(id: &str, says: &str) -> Value {
        Value { id: id.into(), says: says.into() }
    }

    #[test]
    fn a_card_becomes_actions_and_sentences() {
        const NAME: &[(&str, Slot)] = &[("name", Slot::Theme)];
        let kit = Kit::new();
        let act = |how, slots, values: &[Value]| act(card(how, slots), values.to_vec(), Evidence::Whole, &kit.here());
        let night = [value("Tokyo Night", "Tokyo Night")];
        let read = act(How::Cmd("theme set {}"), NAME, &night).unwrap();
        assert_eq!(
            read.actions,
            [Action::Cmd {
                argv: ["theme", "set", "Tokyo Night"].map(String::from).to_vec()
            }]
        );
        assert_eq!((read.title.as_str(), read.done.as_str()), ("Use the theme Tokyo Night", "Tokyo Night is the theme now."));
        assert_eq!(read.basis().title, Some("Use the theme Tokyo Night"));

        let set = act(How::Set("audio.volume", "{}%"), NAME, &[value("40", "40")]).unwrap();
        assert_eq!(
            set.actions,
            [Action::Set {
                key: "audio.volume".into(),
                to: "40%".into()
            }]
        );
        let switch = act(How::Switch(Switch::Bar, false), &[], &[]).unwrap();
        assert_eq!(switch.actions, [Action::Cmd { argv: Switch::Bar.spelled(false) }]);
        assert_eq!(
            act(How::Do(Owner::Test), NAME, &night).unwrap().actions,
            [Action::Do {
                card: "example".into(),
                with: vec!["Tokyo Night".into()],
                on: None
            }]
        );
        assert_eq!(act(How::Tell(Owner::Test), &[], &[]).unwrap().actions, []);
        assert!(act(How::Cmd("theme set {}"), NAME, &[]).is_err());
    }

    #[test]
    fn a_value_cannot_bring_a_slot_of_its_own() {
        const TWO: &[(&str, Slot)] = &[("app", Slot::App), ("n", Slot::Number { min: 1, max: 9 })];
        let card = card(How::Do(Owner::Test), TWO);
        let values = [value("x.desktop", "{n} {"), value("3", "3")];
        assert_eq!(fill("{app} to {n}", card, &values), "{n} { to 3");
        assert_eq!(fill("{what} and {", card, &values), "{what} and {");
    }

    #[test]
    fn every_card_holds_together() {
        let mut ids: Vec<&str> = all().map(|card| card.id).collect();
        ids.sort_unstable();
        let count = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), count, "two cards have one id");
        for card in all() {
            for thing in card.things {
                assert!(THINGS.iter().any(|(name, _)| name == thing), "{}: {thing} is not in THINGS", card.id);
            }
            // A slot that is not there would reach the box in its brackets.
            let says = |slot: &(&'static str, Slot)| value(slot.0, slot.0);
            let values: Vec<Value> = card.slots.iter().map(says).collect();
            for text in [card.title, card.done] {
                assert!(!fill(text, card, &values).contains(['{', '}']), "{}: {text}", card.id);
            }
        }
    }

    #[test]
    fn the_list_has_actions_where_the_desktop_does_not_matter() {
        let line = listed(find("test.flip").unwrap());
        assert_eq!((&line["effect"], &line["at_most"], &line["leaves"]), (&json!("back"), &json!("now"), &json!("stays")));
        assert_eq!(line["actions"], json!([{ "type": "do", "card": "test.flip", "with": [], "on": null }]));
        assert_eq!(listed(card(How::Look(look::Pick::Dark), &[])).get("actions"), None);
        assert_eq!(listed(card(How::Cmd("theme set {}"), &[("name", Slot::Theme)])).get("actions"), None);
    }

    #[test]
    fn every_owner_is_found_by_its_name() {
        for owner in [
            Owner::Window,
            Owner::Media,
            Owner::Apps,
            Owner::Outside,
            Owner::Screen,
            Owner::Timer,
            Owner::Fact,
            Owner::Test,
        ] {
            assert_eq!(Owner::named(owner.name()), Some(owner));
        }
        assert_eq!(Owner::named("shell"), None);
    }

    #[test]
    fn the_worse_of_two_effects_counts() {
        use Effect::*;
        assert_eq!((Back.worse(Free), Free.worse(Back), Loses.worse(Cuts), Asks.worse(Free)), (Free, Free, Loses, Asks));
        assert_eq!([Back, Free, Cuts, Loses, Asks].map(Effect::is_risky), [false, false, true, true, true]);
    }
}

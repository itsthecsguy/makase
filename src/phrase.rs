//! The phrases that lead to a card, and how a request is held against one.
//!
//! A line of `src/data/phrases/<table>.tsv` has three columns with tabs: the
//! card, `say`, `may` or `ask`, and the phrase.
//!
//! - `[a|b]` is one of these and `(a|b)` is one of these or nothing. They do
//!   not nest in what one line writes. Each way may be several words.
//! - `{n}` is a slot of the card. `{n=100}` fills it and takes no word, for "turn
//!   the volume all the way up". A side and a folder can be filled too.
//! - `<window>` is a list of words from `shared.tsv`, or from a line
//!   `window list ...` in the same file. A list may use other lists.
//! - Everything is in small letters, with no punctuation but `'` and `-`.
//!
//! A phrase fits only from end to end. `full-screen` in a phrase also fits
//! `full screen` and `fullscreen`, and so do the three ways to write wifi. The
//! numbers from one to ten may be words, and `what's` may be `whats`.
//!
//! Up to `SLIPS` words of a request may have a letter missing, one too many or a
//! wrong one. Such a fit is marked, and the reader asks for it only when nothing
//! fits as it was typed.

use crate::apps;
use crate::cards::{self, Card, Here, Slot, Value};
use crate::fast;
use crate::request;
use crate::sift::{self, Asked, Bits, Sieve};
use crate::slot::{self, Took};
use crate::{clock, days, facts, screen, timers};
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// It names the thing it is about and is an order on its own.
    Say,
    /// It could mean something else.
    May,
    /// It names the card and leaves one slot of it empty, such as "rotate the
    /// screen". The box asks for that one, see `talkback`.
    Ask,
}

#[derive(Debug)]
pub struct Phrase {
    pub card: &'static Card,
    pub kind: Kind,
    /// The place of the slot that an `ask` phrase leaves empty.
    pub empty: Option<usize>,
    parts: Box<[Part]>,
    /// The words it can start with. `None` if a slot can come first.
    starts: Option<Box<[&'static Word]>>,
    /// What a request needs to fit from end to end, and to fit in any order.
    whole: Sieve,
    loose: Sieve,
}

impl Phrase {
    /// True if all that follows its last word goes into a slot.
    pub fn takes_text(&self) -> bool {
        self.card.slots.iter().any(|(_, slot)| *slot == Slot::Text)
    }

    /// A quick look at the first word, as most phrases are about something else.
    fn can_start(&self, said: &Said, mend: usize) -> bool {
        let Some(starts) = &self.starts else { return true };
        if mend > 0 && said.odd.first() == Some(&true) {
            return true;
        }
        starts.iter().any(|word| word.takes(&said.plain[..said.plain.len().min(2)]).is_some())
    }
}

/// A phrase that fits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fit {
    /// In the order of the card's slots.
    pub values: Vec<Value>,
    /// A word had to be put right for it.
    pub repaired: bool,
    /// How many words of the request are in no slot.
    pub literal: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fits {
    Yes(Fit),
    /// All of it fits but for a value out of range. This is the range in words.
    Out(String),
}

/// The phrases are read once and stay for good, and so do the words and the
/// choices that many of them share. There are far more than 100,000 parts, so one
/// is no larger than it has to be, and no list of them has room to spare.
#[derive(Debug, Clone, Copy)]
enum Part {
    Word(&'static Word),
    /// One of these ways. One of them may be empty.
    Ways(&'static Ways),
    /// The place of a slot in the card's list.
    Slot(usize),
    /// The same with what the phrase fills it with.
    Filled(&'static (usize, &'static str)),
}

#[derive(Debug)]
struct Ways {
    ways: Box<[Box<[Part]>]>,
    /// How many ways there are to say it, with the choices inside each of them.
    count: usize,
    /// See `words_of`.
    words: [Needs; 2],
}

impl std::ops::Deref for Ways {
    type Target = [Box<[Part]>];

    fn deref(&self) -> &[Box<[Part]>] {
        &self.ways
    }
}

/// The words of a part: all of them, and the ones of which a request has to have
/// one, if it has to.
#[derive(Debug, Clone, Copy, Default)]
struct Needs {
    has: Bits,
    need: Option<Bits>,
}

#[derive(Debug)]
struct Word {
    /// No other word has it.
    number: usize,
    bit: Bits,
    text: String,
    /// As it is compared, see `plain`.
    plain: String,
    /// It may be written as two words.
    splits: bool,
    /// It says nothing about what is wanted, see `IDLE`.
    idle: bool,
}

/// A word as it is compared: in small letters, without its dashes and
/// apostrophes, and a number from one to ten in digits.
pub fn plain(word: &str) -> String {
    let word = word.to_lowercase();
    if let Some(digits) = slot::number_word(&word) {
        return digits.to_string();
    }
    if clock::is_tomorrow(&word) {
        return "tomorrow".into();
    }
    // A dash on its own, or a number below zero, says something else without it.
    if word.is_ascii() && !word.contains(['-', '\'']) {
        word
    } else if word.len() > 1 && !word.trim_start_matches('-').bytes().all(|byte| byte.is_ascii_digit()) {
        word.replace(['-', '\'', '\u{2019}'], "")
    } else {
        word
    }
}

/// Words that are never put right and never what a slip is put right to. One
/// letter here turns a request around.
const KEEP: &[&str] = &["on", "off", "up", "down", "left", "right"];
/// The ones of them that are long enough to know with two letters swapped.
/// "Rigth" is no other word.
const SWAPS: &[&str] = &["down", "left", "right"];
/// "Turn of" is "turn off", as nothing else comes after these.
const BEFORE_OFF: &[&str] = &["turn", "switch", "shut", "power"];

/// How many words of one request may be put right. With three it is a guess.
pub const SLIPS: usize = 2;

/// The number of the next new word.
static NEXT: AtomicUsize = AtomicUsize::new(0);

impl Word {
    fn new(text: &str) -> Word {
        let plain = plain(text);
        Word {
            number: NEXT.fetch_add(1, Ordering::Relaxed),
            bit: sift::bit(&[&plain]),
            splits: text.contains('-') || plain == "wifi",
            idle: IDLE.contains(&plain.as_str()),
            text: text.into(),
            plain,
        }
    }

    /// How many of `words` it takes, if it is there. The first is the usual way.
    fn takes(&self, words: &[String]) -> Option<usize> {
        match words {
            [first, ..] if *first == self.plain => Some(1),
            [first, second, ..] if self.splits && self.plain.strip_prefix(first.as_str()) == Some(second) => Some(2),
            _ => None,
        }
    }

    /// Whether `typed` is this word with a slip in it. It has to be a word that
    /// nobody uses, see `Said::odd`.
    fn is_meant_by(&self, typed: &str) -> bool {
        if !request::is_near(typed, &self.plain) {
            return false;
        }
        let is_kept = KEEP.contains(&self.plain.as_str()) && !(SWAPS.contains(&self.plain.as_str()) && is_swapped(typed, &self.plain));
        !KEEP.contains(&typed) && !is_kept
    }
}

/// Whether these are the same letters with two neighbours the other way round.
fn is_swapped(one: &str, other: &str) -> bool {
    let sorted = |word: &str| {
        let mut letters: Vec<char> = word.chars().collect();
        letters.sort_unstable();
        letters
    };
    one != other && sorted(one) == sorted(other) && request::is_near(one, other)
}

/// The phrases of all tables, read once. A line that cannot be read is left
/// out here, and the tests fail for it.
pub fn all() -> &'static [Phrase] {
    static ALL: OnceLock<Vec<Phrase>> = OnceLock::new();
    ALL.get_or_init(|| {
        // The first card with an id, as in `cards::find`.
        let mut ids: HashMap<&str, &'static Card> = HashMap::new();
        cards::all().for_each(|card| _ = ids.entry(card.id).or_insert(card));
        cards::PHRASES.iter().flat_map(|file| read(file, &|id| ids.get(id).copied())).flatten().collect()
    })
}

/// Where the phrases with a word are in `all`.
#[derive(Default)]
struct Places {
    /// By the word a phrase can start with. One that may be two words is there by
    /// every first half of it.
    starts: HashMap<&'static str, Vec<u32>>,
    /// The ones that can start with a slot.
    open: Vec<u32>,
    /// By each word that says something, for the ones without a slot. Every other
    /// word of a phrase is there too, with none.
    words: HashMap<&'static str, Vec<u32>>,
    /// The ones with a slot.
    slots: Vec<u32>,
}

fn places() -> &'static Places {
    static PLACES: OnceLock<Places> = OnceLock::new();
    PLACES.get_or_init(|| placed(all()))
}

/// Reads the phrases and finds the places of their words. A session does it while
/// its first request is typed.
pub fn get_ready() {
    places();
}

/// A word and where it is in the phrases, in two ways.
type Used = (&'static Word, [Vec<u32>; 2]);

fn placed(phrases: &'static [Phrase]) -> Places {
    let mut places = Places::default();
    // By the number of a word first, as that needs no look at its letters.
    // Each has the phrases that start with it, and the ones for `Places::words`.
    let mut words: Vec<Option<Used>> = Vec::new();
    let mut note = |word: &'static Word, which: usize, at: Option<u32>| {
        if words.len() <= word.number {
            words.resize_with(word.number + 1, || None);
        }
        let (_, known) = words[word.number].get_or_insert_with(|| (word, Default::default()));
        if let Some(at) = at.filter(|at| known[which].last() != Some(at)) {
            known[which].push(at);
        }
    };
    for (at, phrase) in (0..).zip(phrases) {
        match &phrase.starts {
            Some(starts) => starts.iter().for_each(|word| note(word, 0, Some(at))),
            None => places.open.push(at),
        }
        let has_slot = !phrase.card.slots.is_empty();
        if has_slot {
            places.slots.push(at);
        }
        each_word(&phrase.parts, &mut |word| note(word, 1, (!has_slot && !word.idle).then_some(at)));
    }
    for (word, [starts, all]) in words.into_iter().flatten() {
        let halves = word.plain.char_indices().skip(1).filter(|_| word.splits).map(|(end, _)| &word.plain[..end]);
        halves
            .chain([word.plain.as_str()])
            .for_each(|start| places.starts.entry(start).or_default().extend(&starts));
        places.words.entry(&word.plain).or_default().extend(all);
    }
    places.starts.values_mut().chain(places.words.values_mut()).for_each(Vec::shrink_to_fit);
    places
}

fn each_word(parts: &[Part], see: &mut dyn FnMut(&'static Word)) {
    for part in parts {
        match part {
            Part::Word(word) => see(word),
            Part::Ways(ways) => ways.iter().for_each(|way| each_word(way, see)),
            Part::Slot(_) | Part::Filled(..) => {}
        }
    }
}

/// The phrases that `every` may find something for, in the order they have. The
/// rest of `phrases` cannot fit.
pub fn starting<'a>(phrases: &'a [Phrase], said: &Said, mend: usize) -> Vec<&'a Phrase> {
    if !std::ptr::eq(phrases, all()) {
        return phrases.iter().filter(|phrase| phrase.whole.lets(&said.asked, mend)).collect();
    }
    let Some(first) = said.plain.first() else { return Vec::new() };
    let places = places();
    let mut lists = vec![places.starts.get(first.as_str()), Some(&places.open)];
    let mut asked = &said.asked;
    if mend > 0 {
        let meant = said.meant.get_or_init(|| said.meant_words());
        asked = &meant.1;
        lists.extend(meant.0.iter().map(|word| places.starts.get(*word)));
    }
    let found = merged(&lists);
    found.into_iter().map(|at| &phrases[at as usize]).filter(|phrase| phrase.whole.lets(asked, 0)).collect()
}

/// The same for `in_any_order`.
pub fn with_words<'a>(phrases: &'a [Phrase], said: &Said) -> Vec<&'a Phrase> {
    let left: Vec<usize> = (0..said.plain.len()).filter(|at| !said.is_idle(*at)).collect();
    let asked = Asked::loosely(&said.plain, &left);
    let may = |phrase: &&Phrase| phrase.loose.lets(&asked, 0);
    if !std::ptr::eq(phrases, all()) {
        return phrases.iter().filter(may).collect();
    }
    let places = places();
    // A phrase without a slot has every word of the request that says something.
    // So the ones with the rarest of them are enough.
    let with = |at: &usize| {
        let word = &said.plain[*at];
        let pair = |at: usize| Some(format!("{}{}", said.plain.get(at)?, said.plain.get(at + 1)?));
        let ways = [
            Some(word.clone()),
            Some(format!("{word}s")),
            word.strip_suffix('s').map(String::from),
            pair(*at),
            at.checked_sub(1).and_then(pair),
        ];
        ways.map(|way| places.words.get(way?.as_str()))
    };
    let count = |lists: &[Option<&Vec<u32>>; 5]| lists.iter().flatten().map(|list| list.len()).sum::<usize>();
    let rarest = left.iter().map(with).min_by_key(count).unwrap_or_default();
    let found = merged(&[&rarest[..], &[Some(&places.slots)]].concat());
    found.into_iter().map(|at| &phrases[at as usize]).filter(may).collect()
}

/// These lists as one, in order and with each place once.
fn merged(lists: &[Option<&Vec<u32>>]) -> Vec<u32> {
    let mut all: Vec<u32> = lists.iter().flatten().flat_map(|list| list.iter().copied()).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// Finds a card by its id.
type Find<'a> = &'a dyn Fn(&str) -> Option<&'static Card>;

/// The phrases of one file, or why a line of it is none.
pub fn read(file: &str, find: Find) -> Vec<Result<Phrase, String>> {
    let lists = Lists::new(cards::SHARED.lines().chain(file.lines()).filter_map(list).collect());
    let lines = file.lines().filter(|line| !line.trim().is_empty() && !line.starts_with('#') && list(line).is_none());
    lines.map(|line| phrase(line, &lists, find).map_err(|why| format!("{line}: {why}"))).collect()
}

/// The lists a phrase may name, and what was read for the phrases before it.
struct Lists<'a> {
    lists: Vec<(&'a str, &'a str)>,
    words: RefCell<HashMap<String, &'static Word>>,
    /// The lists without a slot, as those are the same for every card.
    read: RefCell<HashMap<&'a str, Vec<Part>>>,
}

impl<'a> Lists<'a> {
    fn new(lists: Vec<(&'a str, &'a str)>) -> Lists<'a> {
        Lists {
            lists,
            words: RefCell::default(),
            read: RefCell::default(),
        }
    }
}

/// The name and the words of a line that is a list.
fn list(line: &str) -> Option<(&str, &str)> {
    match line.split('\t').collect::<Vec<_>>()[..] {
        [name, "list", words] if !name.starts_with('#') => Some((name, words)),
        _ => None,
    }
}

fn phrase(line: &str, lists: &Lists, find: Find) -> Result<Phrase, String> {
    let [id, kind, text] = line.split('\t').collect::<Vec<_>>()[..] else {
        return Err("needs three columns with tabs".into());
    };
    let card = find(id).ok_or("no such card")?;
    let kind = match kind {
        "say" => Kind::Say,
        "may" => Kind::May,
        "ask" => Kind::Ask,
        _ => return Err("the second column is say, may or ask".into()),
    };
    compile(card, kind, text, lists)
}

fn compile(card: &'static Card, kind: Kind, text: &str, lists: &Lists) -> Result<Phrase, String> {
    let parts = Reader { card, lists }.parts(text, 0)?;
    let text_at = card.slots.iter().position(|(_, slot)| *slot == Slot::Text);
    let mut empty = None;
    for (at, (name, slot)) in card.slots.iter().enumerate() {
        let (least, most) = times(&parts, at);
        if kind == Kind::Ask && (empty, most) == (None, 0) {
            empty = Some(at);
            continue;
        }
        if (least, most) != (1, 1) {
            return Err(format!("{{{name}}} has to be there once, whichever way it is said"));
        }
        if *slot == Slot::Text && !matches!(parts.last(), Some(Part::Slot(last)) if Some(*last) == text_at) {
            return Err(format!("{{{name}}} takes all that follows, so it stands at the end"));
        }
    }
    if kind == Kind::Ask && empty.is_none() {
        return Err("an ask phrase leaves one slot empty".into());
    }
    if least_words(&parts) == 0 {
        return Err("it would fit a request without a word".into());
    }
    let mut starts = Some(Vec::new());
    first_words(&parts, &mut starts);
    let (whole, loose) = (sieve(&parts, card, WHOLE, longest), sieve(&parts, card, LOOSE, longest_loose));
    Ok(Phrase {
        card,
        kind,
        empty,
        parts: parts.into(),
        starts: starts.map(Vec::into),
        whole,
        loose,
    })
}

/// Which words count when a phrase is held against a request: all of them from end
/// to end, and the ones that say something when they may stand in any order.
const WHOLE: usize = 0;
const LOOSE: usize = 1;

fn sieve(parts: &[Part], card: &Card, which: usize, longest: fn(Slot) -> usize) -> Sieve {
    let words: Vec<Needs> = parts.iter().map(|part| words_of(part, which)).collect();
    let room = card.slots.iter().fold(0_usize, |all, (_, slot)| all.saturating_add(longest(*slot)));
    let has = words.iter().fold(0, |all, part| all | part.has);
    let mut splits = false;
    each_word(parts, &mut |word| splits |= word.splits);
    Sieve::new(words.iter().filter_map(|part| part.need).collect(), has, splits, room)
}

fn words_of(part: &Part, which: usize) -> Needs {
    match part {
        Part::Word(word) if which == WHOLE || !word.idle => Needs {
            has: word.bit,
            need: Some(word.bit),
        },
        Part::Ways(ways) => ways.words[which],
        Part::Word(_) | Part::Slot(_) | Part::Filled(..) => Needs::default(),
    }
}

/// The same for a choice. One word of each way is enough to tell, the one that
/// says the most. Nothing has to be there when one way has no such word.
fn words_of_ways(ways: &[Box<[Part]>], which: usize) -> Needs {
    let mut all = Needs { has: 0, need: Some(0) };
    for way in ways {
        let words = way.iter().map(|part| words_of(part, which));
        all.has |= words.clone().fold(0, |all, part| all | part.has);
        let need = words.filter_map(|part| part.need).min_by_key(|need| need.count_ones());
        all.need = all.need.and_then(|all| Some(all | need?));
    }
    all
}

/// Adds the words these parts can start with, and says whether they can all be
/// left out. `into` is `None` once a slot can come first.
fn first_words(parts: &[Part], into: &mut Option<Vec<&'static Word>>) -> bool {
    for part in parts {
        let is_over = match part {
            Part::Word(word) => {
                if let Some(into) = into.as_mut().filter(|into| !into.iter().any(|other| other.number == word.number)) {
                    into.push(word);
                }
                true
            }
            Part::Slot(_) => {
                *into = None;
                true
            }
            Part::Filled(..) => false,
            // Each way is looked at, whatever the ones before it said.
            Part::Ways(ways) => ways.iter().filter(|way| first_words(way, into)).count() == 0,
        };
        if is_over {
            return false;
        }
    }
    true
}

/// The fewest and the most times a slot is filled.
fn times(parts: &[Part], slot: usize) -> (usize, usize) {
    parts.iter().fold((0, 0), |(least, most), part| {
        let (a, b) = match part {
            Part::Word(_) => (0, 0),
            Part::Slot(at) | Part::Filled((at, _)) => (usize::from(*at == slot), usize::from(*at == slot)),
            Part::Ways(ways) => {
                let each = || ways.iter().map(|way| times(way, slot));
                (each().map(|(least, _)| least).min().unwrap_or(0), each().map(|(_, most)| most).max().unwrap_or(0))
            }
        };
        (least + a, most + b)
    })
}

fn least_words(parts: &[Part]) -> usize {
    let of = |part: &Part| match part {
        Part::Word(_) | Part::Slot(_) => 1,
        Part::Filled(..) => 0,
        Part::Ways(ways) => ways.iter().map(|way| least_words(way)).min().unwrap_or(0),
    };
    parts.iter().map(of).sum()
}

fn has_slot(parts: &[Part]) -> bool {
    parts.iter().any(|part| match part {
        Part::Word(_) => false,
        Part::Ways(ways) => ways.iter().any(|way| has_slot(way)),
        Part::Slot(_) | Part::Filled(..) => true,
    })
}

/// Turns the text of a phrase into its parts.
struct Reader<'a, 'b> {
    card: &'static Card,
    lists: &'b Lists<'a>,
}

impl Reader<'_, '_> {
    /// `deep` is how many lists this text is in. One that uses itself would
    /// never end.
    fn parts(&self, text: &str, deep: usize) -> Result<Vec<Part>, String> {
        if deep > 8 {
            return Err("a list uses itself".into());
        }
        let mut parts = Vec::new();
        let mut rest = text.trim_start();
        while let Some(first) = rest.chars().next() {
            let (close, name) = match first {
                '[' => (']', "a choice"),
                '(' => (')', "a choice"),
                '{' => ('}', "a slot"),
                '<' => ('>', "a list"),
                _ => {
                    let end = rest.find([' ', '[', '(', '{', '<']).unwrap_or(rest.len());
                    parts.push(Part::Word(self.word(&rest[..end])?));
                    rest = rest[end..].trim_start();
                    continue;
                }
            };
            let end = rest.find(close).ok_or_else(|| format!("{name} has no end"))?;
            let inside = &rest[1..end];
            match first {
                '{' => parts.push(match inside.split_once('=') {
                    Some((name, value)) => Part::Filled(Box::leak(Box::new((self.slot(name)?, self.value(name, value)?)))),
                    None => Part::Slot(self.slot(inside)?),
                }),
                '<' => parts.extend(self.list(inside, deep)?),
                _ => {
                    let ways = self.ways(inside, first == '(', deep)?;
                    let words = [WHOLE, LOOSE].map(|which| words_of_ways(&ways, which));
                    let count = ways.iter().fold(0, |all: usize, way| all.saturating_add(count(way, self.card.slots)));
                    parts.push(Part::Ways(Box::leak(Box::new(Ways { ways, count, words }))));
                }
            }
            rest = rest[end + 1..].trim_start();
        }
        Ok(parts)
    }

    fn word(&self, word: &str) -> Result<&'static Word, String> {
        if let Some(known) = self.lists.words.borrow().get(word) {
            return Ok(known);
        }
        let known = |c: char| c.is_alphanumeric() && !c.is_uppercase() || c == '\'' || c == '-';
        if !word.chars().all(known) {
            return Err(format!("`{word}` has a capital or punctuation in it"));
        }
        let new: &Word = Box::leak(Box::new(Word::new(word)));
        self.lists.words.borrow_mut().insert(word.into(), new);
        Ok(new)
    }

    fn slot(&self, name: &str) -> Result<usize, String> {
        let at = self.card.slots.iter().position(|(slot, _)| *slot == name);
        at.ok_or(format!("the card has no slot {{{name}}}"))
    }

    /// A number, a side or a folder for a slot, if the slot takes it.
    fn value(&self, name: &str, value: &str) -> Result<&'static str, String> {
        if self.card.slots[self.slot(name)?].1 == Slot::Side {
            let side = slot::SIDES.iter().find(|side| **side == value);
            return side.copied().ok_or(format!("{{{name}}} does not take {value}"));
        }
        // "Add 5 minutes" names none, and "the one I just set" is the last.
        if self.card.slots[self.slot(name)?].1 == Slot::Reminder {
            return [timers::ONLY, timers::ALARM, timers::REMINDER, timers::WAKING, "last", "next"]
                .into_iter()
                .find(|one| *one == value)
                .ok_or(format!("{{{name}}} does not take {value}"));
        }
        if self.card.slots[self.slot(name)?].1 == Slot::Folder {
            let is_known = apps::folder_named(&[value]).is_some();
            return is_known.then(|| &*String::from(value).leak()).ok_or(format!("{{{name}}} does not take {value}"));
        }
        if let Slot::Named(names) = self.card.slots[self.slot(name)?].1 {
            let known = names.iter().find(|(id, ..)| *id == value);
            return known.map(|(id, ..)| *id).ok_or(format!("{{{name}}} does not take {value}"));
        }
        let (Slot::Number { min, max } | Slot::Percent { min, max }) = self.card.slots[self.slot(name)?].1 else {
            return Err(format!("{{{name}}} takes no number"));
        };
        let fits = value.parse::<i64>().is_ok_and(|n| (min..=max).contains(&n));
        // The phrases are read once and stay for good.
        fits.then(|| &*String::from(value).leak()).ok_or(format!("{{{name}}} does not take {value}"))
    }

    fn list(&self, name: &str, deep: usize) -> Result<Vec<Part>, String> {
        if let Some(known) = self.lists.read.borrow().get(name) {
            return Ok(known.clone());
        }
        // The file's own list counts before a shared one.
        let (name, words) = self.lists.lists.iter().rev().find(|(list, _)| *list == name).ok_or_else(|| format!("no list <{name}>"))?;
        let parts = self.parts(words, deep + 1)?;
        if !has_slot(&parts) {
            self.lists.read.borrow_mut().insert(name, parts.clone());
        }
        Ok(parts)
    }

    fn ways(&self, inside: &str, or_none: bool, deep: usize) -> Result<Box<[Box<[Part]>]>, String> {
        if inside.contains(['[', '(']) {
            return Err("a choice is inside a choice. Make it a list".into());
        }
        let mut ways = Vec::new();
        for way in inside.split('|') {
            let way = self.parts(way, deep)?;
            if way.is_empty() {
                return Err("a choice has an empty way".into());
            }
            ways.push(way.into());
        }
        if or_none {
            ways.push(Box::default());
        }
        Ok(ways.into())
    }
}

/// A request made ready to be held against many phrases.
pub struct Said<'a> {
    words: &'a [&'a str],
    plain: Vec<String>,
    /// Which words nobody uses. Only those can have a slip in them.
    odd: Vec<bool>,
    /// The same words for `starting`.
    asked: Asked,
    /// What the first word may be a slip of, and the words with all that each of
    /// them may be a slip of.
    meant: OnceCell<(Vec<&'static str>, Asked)>,
    here: &'a Here<'a>,
    /// What a run of words fills a slot with. Many phrases ask the same.
    filled: RefCell<Vec<(Slot, Runs)>>,
}

/// The value that a phrase fills a slot with. A folder has a name of its own, and so
/// has one of a short list.
fn given(slot: Slot, value: &str) -> Value {
    if let Slot::Named(names) = slot {
        let says = names.iter().find(|(id, ..)| *id == value).map_or(value, |(_, says, _)| says);
        return Value {
            id: value.to_string(),
            says: says.to_string(),
        };
    }
    let folder = || apps::folder_named(&[value]).filter(|_| slot == Slot::Folder);
    folder().unwrap_or_else(|| Value {
        id: value.to_string(),
        says: timers::called(value).to_string(),
    })
}

/// By where a run of words starts and ends.
type Runs = HashMap<(usize, usize), Rc<Filled>>;

enum Filled {
    No,
    /// More than one when several fit alike, such as two apps with one name.
    Yes(Vec<Value>),
    Out,
    Says(String),
}

/// What was looked up for a request.
#[derive(Default)]
struct Kept {
    /// What words fill a slot with, for each slot.
    filled: Vec<(Slot, HashMap<String, Rc<Filled>>)>,
    /// The words of the phrases that a word may be a slip of.
    near: HashMap<String, Rc<[&'static str]>>,
}

thread_local! {
    /// For the whole of one request. Its parts are read in many ways, and a name
    /// is looked up among all apps each time.
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

/// Starts or ends one request. What fills a slot stays the same until it ends.
pub fn keep(is_on: bool) {
    KEPT.set(is_on.then(Kept::default));
}

/// Reads something for another desktop in the middle of a request. What fills a slot
/// there stays out of the request.
pub fn apart<T>(read: impl FnOnce() -> T) -> T {
    let before = KEPT.replace(Some(Kept::default()));
    let read = read();
    KEPT.set(before);
    read
}

fn near(typed: &str) -> Rc<[&'static str]> {
    if let Some(known) = KEPT.with_borrow(|kept| kept.as_ref()?.near.get(typed).cloned()) {
        return known;
    }
    let found: Rc<[&str]> = places().words.keys().copied().filter(|word| request::is_near(typed, word)).collect();
    KEPT.with_borrow_mut(|kept| kept.as_mut().map(|kept| kept.near.insert(typed.into(), Rc::clone(&found))));
    found
}

/// The longest name of anything, in words. Free text has no such limit.
const LONGEST_NAME: usize = 8;

/// The most words a slot is held against.
fn longest(slot: Slot) -> usize {
    match slot {
        Slot::Text | Slot::Sum => usize::MAX,
        Slot::File => apps::LONGEST_FILE,
        _ => LONGEST_NAME,
    }
}

/// The same when the words may stand in any order.
fn longest_loose(slot: Slot) -> usize {
    match slot {
        Slot::Number { .. } | Slot::Percent { .. } | Slot::Side => 1,
        _ => 3,
    }
}

impl<'a> Said<'a> {
    /// The words come without the punctuation around them. A slot gets its
    /// words as they are here, capitals included.
    pub fn new(words: &'a [&'a str], here: &'a Here<'a>) -> Said<'a> {
        let plain: Vec<String> = words.iter().map(|word| plain(word)).collect();
        Said {
            words,
            odd: plain.iter().map(|word| request::is_no_word(word)).collect(),
            asked: Asked::new(&plain),
            meant: OnceCell::new(),
            plain,
            here,
            filled: RefCell::default(),
        }
    }

    fn fill(&self, slot: Slot, start: usize, end: usize) -> Rc<Filled> {
        let mut filled = self.filled.borrow_mut();
        let at = filled.iter().position(|(other, _)| *other == slot).unwrap_or_else(|| {
            filled.push((slot, HashMap::new()));
            filled.len() - 1
        });
        let found = filled[at].1.entry((start, end)).or_insert_with(|| self.fill_kept(slot, &self.words[start..end]));
        Rc::clone(found)
    }

    /// From `KEPT`, if the same words were asked for in another part of the request.
    fn fill_kept(&self, slot: Slot, words: &[&str]) -> Rc<Filled> {
        let text = words.join(" ");
        let known = KEPT.with_borrow(|kept| kept.as_ref()?.filled.iter().find(|(other, _)| *other == slot)?.1.get(&text).cloned());
        if let Some(known) = known {
            return known;
        }
        let found = Rc::new(self.fill_anew(slot, words));
        KEPT.with_borrow_mut(|kept| {
            let Some(Kept { filled: kept, .. }) = kept else { return };
            let at = kept.iter().position(|(other, _)| *other == slot).unwrap_or_else(|| {
                kept.push((slot, HashMap::new()));
                kept.len() - 1
            });
            kept[at].1.insert(text, Rc::clone(&found));
        });
        found
    }

    fn fill_anew(&self, slot: Slot, words: &[&str]) -> Filled {
        match slot::take(slot, words, self.here) {
            Took::Yes(value) => Filled::Yes(vec![value]),
            Took::Which(values) => Filled::Yes(values),
            Took::Out => Filled::Out,
            Took::Says(why) => Filled::Says(why),
            Took::No if slot == Slot::App => match slot::apps(words, self.here) {
                some if some.is_empty() => Filled::No,
                several => Filled::Yes(several),
            },
            Took::No => Filled::No,
        }
    }

    /// See `meant`.
    fn meant_words(&self) -> (Vec<&'static str>, Asked) {
        let mut asked = self.asked.clone();
        let mut first = Vec::new();
        for at in 0..self.plain.len() {
            if self.odd[at] {
                let near = near(&self.plain[at]);
                near.iter().for_each(|word| asked.add(at, sift::bit(&[word])));
                if at == 0 {
                    first = near.to_vec();
                }
            }
            if self.is_of_for_off(at) {
                asked.add(at, sift::bit(&["off"]));
            }
        }
        (first, asked)
    }

    /// How many words could be put right. Without one there is no need to look.
    pub fn slips(&self) -> usize {
        (0..self.plain.len()).filter(|at| self.odd[*at] || self.is_of_for_off(*at)).count()
    }

    /// True for the "of" in "turn of the wifi" and in "turn the wifi of".
    fn is_of_for_off(&self, at: usize) -> bool {
        let is_verb = |at: usize| BEFORE_OFF.contains(&self.plain[at].as_str());
        self.plain[at] == "of" && at > 0 && (is_verb(at - 1) || at + 1 == self.plain.len() && is_verb(0))
    }

    /// True for the "on" in "the borders on my windows". In "turn on my wifi" it
    /// is a switch.
    fn is_a_place(&self, at: usize) -> bool {
        const PLACE: &[&str] = &["my", "the", "a", "this", "that"];
        const SWITCHES: &[&str] = &["turn", "switch", "put", "back", "is", "are", "keep", "leave"];
        let before = at.checked_sub(1).map_or("turn", |at| self.plain[at].as_str());
        self.plain[at] == "on" && !SWITCHES.contains(&before) && self.plain.get(at + 1).is_some_and(|next| PLACE.contains(&next.as_str()))
    }

    /// True for a word that says nothing, see `IDLE`.
    fn is_idle(&self, at: usize) -> bool {
        IDLE.contains(&self.plain[at].as_str()) || self.is_a_place(at)
    }

    /// How many of the words say something.
    pub fn telling(&self) -> usize {
        (0..self.plain.len()).filter(|at| !self.is_idle(*at)).count()
    }

    /// True for a word that names something on this desktop. It is no slip.
    fn is_a_name(&self, at: usize) -> bool {
        let word = self.words[at];
        let Here { lists, apps, .. } = self.here;
        fast::theme_named(word, lists).is_some() || fast::font_named(word, lists).is_some() || !apps.named(&[word]).is_empty()
    }
}

/// What a request makes of a phrase. Empty if it does not fit, and more than
/// one for two apps with one name. `mend` is how many words may have a slip.
pub fn every(phrase: &Phrase, said: &Said, mend: impl Into<usize>) -> Vec<Fits> {
    let mend = mend.into();
    if !phrase.can_start(said, mend) {
        return Vec::new();
    }
    let mut held = Held {
        card: phrase.card,
        said,
        values: vec![None; phrase.card.slots.len()],
        literal: 0,
        mend,
        mended: 0,
        slipped: false,
        out: None,
        late: None,
    };
    if !held.rest(&phrase.parts, None, 0) {
        return held.late.map(Fits::Out).into_iter().collect();
    }
    let (repaired, literal) = (held.mended > 0 || held.slipped, held.literal);
    let mut all: Vec<Vec<Value>> = vec![Vec::new()];
    for value in held.values.into_iter().flatten() {
        if let Filled::Yes(ones) = &*value {
            all = all
                .iter()
                .flat_map(|before| ones.iter().map(|one| [before.as_slice(), std::slice::from_ref(one)].concat()))
                .collect();
        }
    }
    let fit = |values| Fits::Yes(Fit { values, repaired, literal });
    all.into_iter().map(fit).collect()
}

/// Words that are the same order with and without them, when `in_any_order` looks
/// at what is left. "On", "off", "not", "no", "more", "back" and "again" turn a
/// request around, so they are not here.
const IDLE: &[&str] = &[
    "the", "a", "an", "some", "my", "your", "our", "this", "that", "these", "those", "it", "its", "them", "i", "im", "me", "we", "us", "you", "to", "of", "at", "in", "for",
    "with", "and", "is", "are", "be", "am", "do", "make", "made", "put", "set", "turn", "switch", "get", "give", "have", "let", "take", "want", "need", "would", "like", "can",
    "could", "please", "just", "now", "here", "there", "then",
];
/// Nobody asks for one of these with the word for many, or the other way round.
const COUNTS: &[&str] = &["window", "app", "workspace", "screen", "theme", "tab", "gap"];

/// "The screen locks after 10 minutes" tells what happens, and "lock the screen
/// after 10 minutes" asks for it.
const TOLD: &[&str] = &[
    "lock", "sleep", "turn", "switch", "shut", "fall", "keep", "stop", "start", "close", "open", "play", "pause", "mute", "hide", "show", "move", "blank",
];

/// Whether these two say the same but for an "s": "notification" and
/// "notifications". One window and all windows are not the same.
fn is_same_thing(one: &str, other: &str) -> bool {
    let is_many = |many: &str, one: &str| one.len() > 3 && many.strip_suffix('s') == Some(one) && !COUNTS.contains(&one) && !TOLD.contains(&one);
    one == other || is_many(one, other) || is_many(other, one)
}

/// What a request makes of a phrase when its words may stand in any order:
/// "the music in pause put" for "pause the music". Every word that says
/// something has to be in the phrase, and every one of the phrase in the request.
pub fn in_any_order(phrase: &Phrase, said: &Said) -> Option<Fit> {
    if phrase.takes_text() {
        return None;
    }
    let left: Vec<bool> = (0..said.plain.len()).map(|at| !said.is_idle(at)).collect();
    let mut loose = Loose {
        slots: phrase.card.slots,
        said,
        values: vec![None; phrase.card.slots.len()],
        literal: 0,
        left,
    };
    if !loose.can_fit(&phrase.parts) || !loose.rest(&phrase.parts, None) {
        return None;
    }
    let values: Option<Vec<Value>> = loose
        .values
        .into_iter()
        .map(|value| match &*value? {
            Filled::Yes(ones) if ones.len() == 1 => ones.first().cloned(),
            _ => None,
        })
        .collect();
    Some(Fit {
        values: values?,
        repaired: false,
        literal: loose.literal,
    })
}

/// A request whose words a phrase takes one by one, wherever they stand.
struct Loose<'a> {
    slots: &'static [(&'static str, Slot)],
    said: &'a Said<'a>,
    values: Vec<Option<Rc<Filled>>>,
    literal: usize,
    /// The words that say something and are in no part yet.
    left: Vec<bool>,
}

impl Loose<'_> {
    /// A quick look, as most phrases are about something else.
    fn can_fit(&self, parts: &[Part]) -> bool {
        parts.iter().all(|part| match part {
            Part::Word(word) => word.idle || self.place_of(word).is_some(),
            _ => true,
        })
    }

    /// Where the word is, and how many of the request it takes.
    fn place_of(&self, word: &Word) -> Option<(usize, usize)> {
        (0..self.left.len()).filter(|at| self.left[*at]).find_map(|at| {
            let long = word
                .takes(&self.said.plain[at..])
                .or_else(|| is_same_thing(&word.plain, &self.said.plain[at]).then_some(1))?;
            self.left[at..at + long].iter().all(|left| *left).then_some((at, long))
        })
    }

    fn rest(&mut self, parts: &[Part], then: Option<&Then>) -> bool {
        let Some((part, parts)) = parts.split_first() else {
            return match then {
                Some(next) => self.rest(next.parts, next.then),
                None => !self.left.contains(&true),
            };
        };
        match part {
            Part::Word(word) if word.idle => self.rest(parts, then),
            Part::Word(word) => {
                let Some((at, long)) = self.place_of(word) else { return false };
                self.left[at..at + long].fill(false);
                self.literal += long;
                if self.rest(parts, then) {
                    return true;
                }
                self.literal -= long;
                self.left[at..at + long].fill(true);
                false
            }
            Part::Ways(ways) => {
                let next = Then { parts, then };
                // The ways that say nothing are all the same.
                let is_idle = |way: &[Part]| way.iter().all(|part| matches!(part, Part::Word(word) if word.idle));
                ways.iter().filter(|way| !is_idle(way)).any(|way| self.rest(way, Some(&next))) || ways.iter().any(|way| is_idle(way)) && self.rest(parts, then)
            }
            Part::Slot(slot) => self.slot(*slot, parts, then),
            Part::Filled((slot, value)) => {
                let value = given(self.slots[*slot].1, value);
                self.values[*slot] = Some(Rc::new(Filled::Yes(vec![value])));
                self.rest(parts, then)
            }
        }
    }

    fn slot(&mut self, slot: usize, parts: &[Part], then: Option<&Then>) -> bool {
        let most = longest_loose(self.slots[slot].1);
        for start in 0..self.left.len() {
            let run = self.left[start..].iter().take(most).take_while(|left| **left).count();
            for end in (start + 1..=start + run).rev() {
                let filled = self.said.fill(self.slots[slot].1, start, end);
                if !matches!(*filled, Filled::Yes(_)) {
                    continue;
                }
                self.values[slot] = Some(filled);
                self.left[start..end].fill(false);
                if self.rest(parts, then) {
                    return true;
                }
                self.left[start..end].fill(true);
            }
        }
        false
    }
}

/// A request on its way through a phrase.
struct Held<'a> {
    card: &'static Card,
    said: &'a Said<'a>,
    values: Vec<Option<Rc<Filled>>>,
    literal: usize,
    /// How many words may be put right, and how many are.
    mend: usize,
    mended: usize,
    /// A name in a slot was put right.
    slipped: bool,
    /// A value out of range on the way tried now.
    out: Option<String>,
    /// The same on a way that fits to the end.
    late: Option<String>,
}

/// The parts that come after the ones at hand.
struct Then<'a> {
    parts: &'a [Part],
    then: Option<&'a Then<'a>>,
}

impl Held<'_> {
    /// Whether the words from `at` on are what these parts say, and then the
    /// ones after them.
    fn rest(&mut self, parts: &[Part], then: Option<&Then>, at: usize) -> bool {
        let Some((part, parts)) = parts.split_first() else {
            return match then {
                Some(next) => self.rest(next.parts, next.then, at),
                None => self.ends(at),
            };
        };
        match part {
            Part::Word(word) => self.word(word, parts, then, at),
            Part::Ways(ways) => {
                let next = Then { parts, then };
                ways.iter().any(|way| self.rest(way, Some(&next), at))
            }
            Part::Slot(slot) => self.slot(*slot, parts, then, at),
            Part::Filled((slot, value)) => {
                let value = given(self.card.slots[*slot].1, value);
                self.values[*slot] = Some(Rc::new(Filled::Yes(vec![value])));
                self.rest(parts, then, at)
            }
        }
    }

    fn ends(&mut self, at: usize) -> bool {
        if at < self.said.words.len() {
            return false;
        }
        if let Some(why) = &self.out {
            self.late.get_or_insert(why.clone());
            return false;
        }
        true
    }

    fn word(&mut self, word: &Word, parts: &[Part], then: Option<&Then>, at: usize) -> bool {
        if let Some(taken) = word.takes(&self.said.plain[at..]) {
            self.literal += taken;
            if self.rest(parts, then, at + taken) {
                return true;
            }
            self.literal -= taken;
            return false;
        }
        if self.mended >= self.mend || at >= self.said.plain.len() {
            return false;
        }
        let is_off = || word.plain == "off" && self.said.is_of_for_off(at);
        if !(self.said.odd[at] && word.is_meant_by(&self.said.plain[at]) && !self.said.is_a_name(at) || is_off()) {
            return false;
        }
        self.mended += 1;
        self.literal += 1;
        if self.rest(parts, then, at + 1) {
            return true;
        }
        self.mended -= 1;
        self.literal -= 1;
        false
    }

    /// The longest run of words comes first.
    fn slot(&mut self, slot: usize, parts: &[Part], then: Option<&Then>, at: usize) -> bool {
        let kind = self.card.slots[slot].1;
        let all = self.said.words.len();
        let last = all.min(at.saturating_add(longest(kind)));
        (at + 1..=last).rev().any(|end| {
            let filled = self.said.fill(kind, at, end);
            match &*filled {
                Filled::No => false,
                Filled::Yes(ones) => {
                    self.values[slot] = Some(Rc::clone(&filled));
                    let before = self.slipped;
                    self.slipped |= slot::is_put_right(kind, &self.said.words[at..end], &ones[0], self.said.here);
                    let fits = self.rest(parts, then, end);
                    self.slipped &= fits || before;
                    fits
                }
                Filled::Out | Filled::Says(_) => {
                    let why = match &*filled {
                        Filled::Says(why) => why.clone(),
                        _ => slot::range(kind, self.card.things),
                    };
                    let before = self.out.replace(why);
                    let fits = self.rest(parts, then, end);
                    self.out = before;
                    fits
                }
            }
        })
    }
}

/// A word of a request that is spelled out. `number` is that of the word in the
/// phrase, which has the same text each time. What fills a slot has none.
pub struct Spoken {
    pub number: Option<usize>,
    pub text: Cow<'static, str>,
}

/// Shows every request a phrase without an open slot allows. At most `most`,
/// spread over all there are. None for a phrase with an open slot, such as the
/// name of an app. A number stands for its lowest and its highest.
pub fn each_spelled(phrase: &Phrase, most: usize, see: &mut dyn FnMut(&[Spoken])) {
    let slots = phrase.card.slots;
    let count = count(&phrase.parts, slots);
    let some = count.min(most);
    let step = count / some.max(1);
    let mut words = Vec::new();
    for n in 0..some {
        words.clear();
        // The first words change with every number, so equal steps alone could
        // give the same ones each time.
        nth(&phrase.parts, slots, n * step + n % step, &mut words);
        see(&words);
    }
}

/// How many words a phrase can have as `number`.
pub fn numbers() -> usize {
    NEXT.load(Ordering::Relaxed)
}

type Slots = [(&'static str, Slot)];

/// What a slot can be, or nothing for an open one.
fn choices(slot: Slot) -> Vec<Cow<'static, str>> {
    let some = |list: &[&'static str]| list.iter().map(|one| Cow::Borrowed(*one)).collect();
    match slot {
        Slot::Side => some(slot::SIDES),
        Slot::Length => some(timers::LENGTHS),
        Slot::Clock => some(timers::CLOCKS),
        Slot::More => some(timers::MORE),
        Slot::Turn => some(screen::TURNS),
        Slot::City => some(facts::SAMPLES),
        Slot::When => some(days::SAMPLES),
        Slot::Named(names) => names.iter().map(|(.., words)| Cow::Borrowed(words[0])).collect(),
        Slot::Number { min, max } | Slot::Percent { min, max } => vec![min.to_string().into(), max.to_string().into()],
        Slot::App | Slot::Site | Slot::Address | Slot::Folder | Slot::File | Slot::Theme | Slot::Font | Slot::Text => Vec::new(),
        // What fits depends on the desktop, or anything does.
        Slot::Size | Slot::Rate | Slot::Output | Slot::Input | Slot::Sum | Slot::Reminder => Vec::new(),
    }
}

/// How many ways there are to say these parts.
fn count(parts: &[Part], slots: &Slots) -> usize {
    parts.iter().fold(1, |all, part| all.saturating_mul(ways(part, slots)))
}

fn ways(part: &Part, slots: &Slots) -> usize {
    match part {
        Part::Word(_) | Part::Filled(..) => 1,
        Part::Slot(at) => choices(slots[*at].1).len(),
        Part::Ways(ways) => ways.count,
    }
}

/// Writes down the way with number `n`.
fn nth(parts: &[Part], slots: &Slots, mut n: usize, words: &mut Vec<Spoken>) {
    for part in parts {
        let here = ways(part, slots);
        let mut at = n % here;
        n /= here;
        match part {
            Part::Word(word) => words.push(Spoken {
                number: Some(word.number),
                text: word.text.as_str().into(),
            }),
            Part::Filled(..) => {}
            Part::Slot(slot) => words.extend(choices(slots[*slot].1).into_iter().nth(at).map(|text| Spoken { number: None, text })),
            Part::Ways(ways) => {
                for way in ways.iter() {
                    let of = count(way, slots);
                    if at < of {
                        nth(way, slots, at, words);
                        break;
                    }
                    at -= of;
                }
            }
        }
    }
}

/// The same requests as lines, for the checks.
#[cfg(test)]
pub fn spelled(phrase: &Phrase, most: usize) -> Vec<String> {
    let mut all = Vec::new();
    each_spelled(phrase, most, &mut |words| {
        all.push(words.iter().map(|word| &*word.text).collect::<Vec<_>>().join(" "));
    });
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;
    use crate::reader;

    const NUMBER: &[(&str, Slot)] = &[("n", Slot::Number { min: 1, max: 10 })];

    /// The second list of that name would not be read, and its phrases say less.
    #[test]
    fn a_file_names_each_list_once() {
        for file in cards::PHRASES {
            let mut names: Vec<&str> = file.lines().filter_map(list).map(|(name, _)| name).collect();
            let many = names.len();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), many, "{:?}", file.lines().next());
        }
    }

    /// A card for these slots, and a phrase of it.
    fn made(slots: &'static [(&'static str, Slot)], text: &str) -> Result<Phrase, String> {
        let card = Box::leak(Box::new(Card {
            slots,
            ..*cards::find("test.flip").unwrap()
        }));
        let lists: Vec<(&str, &str)> = cards::SHARED.lines().chain(["round\tlist\t<round>"]).filter_map(list).collect();
        compile(card, Kind::Say, text, &Lists::new(lists))
    }

    /// What a request makes of a phrase as it was typed.
    fn held(phrase: &Phrase, request: &str) -> Option<Fits> {
        let words: Vec<&str> = request.split(' ').collect();
        every(phrase, &Said::new(&words, &Kit::new().here()), false).pop()
    }

    fn fill(slots: &'static [(&'static str, Slot)], text: &str, request: &str) -> Option<Vec<String>> {
        match held(&made(slots, text).unwrap(), request) {
            Some(Fits::Yes(fit)) => Some(fit.values.into_iter().map(|value| value.id).collect()),
            _ => None,
        }
    }

    fn fit(text: &str, request: &str) -> bool {
        fill(&[], text, request).is_some()
    }

    #[test]
    fn every_line_of_the_phrase_files_is_read() {
        for phrase in cards::PHRASES.iter().flat_map(|file| read(file, &cards::find)) {
            if let Err(why) = phrase {
                panic!("{why}");
            }
        }
        for line in cards::SHARED.lines().filter(|line| !line.is_empty() && !line.starts_with('#')) {
            let (name, _) = list(line).unwrap_or_else(|| panic!("{line}"));
            assert!(made(&[], &format!("x <{name}>")).is_ok(), "{name}");
        }
        // `remind` makes that one, because its day can stand anywhere.
        for card in cards::all().filter(|card| card.id != "remind.on") {
            let said = all().iter().filter(|phrase| phrase.card.id == card.id && phrase.kind == Kind::Say).count();
            assert!(said >= 2, "{} has {said} lines with say", card.id);
        }
    }

    /// Two cards may both fit when `reader::rank` says which one is meant.
    /// Otherwise the box would ask "Which one?" for a plain order.
    #[test]
    fn no_request_is_said_for_two_cards() {
        let kit = Kit::new();
        let here = kit.here();
        let mut twice = std::collections::BTreeSet::new();
        for phrase in all() {
            for request in spelled(phrase, 20) {
                let words: Vec<&str> = request.split(' ').collect();
                let said = Said::new(&words, &here);
                let rank = |phrase: &Phrase| match every(phrase, &said, false)[..] {
                    [Fits::Yes(ref fit)] => Some(reader::rank(phrase.card, words.len() - fit.literal)),
                    _ => None,
                };
                let own = rank(phrase);
                assert!(own.is_some(), "{} does not fit `{request}`, which it allows", phrase.card.id);
                // The one that tells goes before the one that only shows.
                let tells = |card: &Card| matches!(card.how, cards::How::Tell(_));
                let is_settled = |one: &Card, other: &Card| tells(one) && reader::only_shows(other);
                let others = all().iter().filter(|other| other.card.id != phrase.card.id);
                for other in others.filter(|other| !is_settled(phrase.card, other.card) && !is_settled(other.card, phrase.card)) {
                    if rank(other) == own {
                        twice.insert(format!("`{request}` is said for {} and {}", phrase.card.id, other.card.id));
                    }
                }
            }
        }
        assert!(twice.is_empty(), "{twice:#?}");
    }

    #[test]
    fn a_phrase_fits_only_from_end_to_end() {
        let full = "[make|put] <window> (go|in|into) [full screen|fullscreen]";
        for yes in ["make this window full screen", "put the current app in fullscreen", "Make My Program go Full Screen"] {
            assert!(fit(full, yes), "{yes}");
        }
        for no in [
            "make this window full",
            "please make this window full screen",
            "make this window full screen now",
            "make window full screen",
            "make this window in into full screen",
        ] {
            assert!(!fit(full, no), "{no}");
        }
        assert!(fit("mute <my> sound", "mute sound") && fit("mute <my> sound", "mute the sound"));
    }

    #[test]
    fn a_word_with_a_dash_is_written_three_ways() {
        for text in ["turn off wi-fi", "turn off wifi"] {
            for request in ["turn off wi-fi", "turn off wifi", "turn off wi fi", "turn off Wi-Fi"] {
                assert!(fit(text, request), "{text}: {request}");
            }
            assert!(!fit(text, "turn off wi") && !fit(text, "turn off fi"));
        }
        assert!(fit("go full-screen", "go full screen") && fit("go full-screen", "go fullscreen"));
    }

    #[test]
    fn slots_get_their_values() {
        let go = "(go|switch) to [workspace|desktop] {n}";
        for (request, wanted) in [("go to workspace 4", "4"), ("to desktop ten", "10"), ("switch to workspace One", "1")] {
            assert_eq!(fill(NUMBER, go, request), Some(vec![wanted.into()]), "{request}");
        }
        let go = made(NUMBER, go).unwrap();
        assert_eq!(held(&go, "go to workspace 14"), Some(Fits::Out("Give a number from 1 to 10.".into())));
        // Out of range and still no fit.
        assert_eq!(held(&go, "go to workspace 14 now"), None);
        assert!(matches!(held(&go, "go to workspace 4"), Some(Fits::Yes(Fit { literal: 3, repaired: false, .. }))));

        for (request, wanted) in [("go to the first one", "1"), ("go to workspace 3", "3")] {
            assert_eq!(fill(NUMBER, "go to [the first one {n=1}|workspace {n}]", request), Some(vec![wanted.into()]), "{request}");
        }

        // A slot may have a sentence of its own for what does not fit.
        const LENGTH: &[(&str, Slot)] = &[("length", Slot::Length)];
        assert_eq!(fill(LENGTH, "wait {length} (please)", "wait an hour and a half"), Some(vec!["5400".into()]));
        let wait = made(LENGTH, "wait {length}").unwrap();
        assert_eq!(held(&wait, "wait 30 hours"), Some(Fits::Out("That can be from 1 minute to 24 hours.".into())));
        assert_eq!(held(&wait, "wait for me"), None);

        const THEME: &[(&str, Slot)] = &[("theme", Slot::Theme)];
        assert_eq!(fill(THEME, "use {theme} theme", "use tokyo night theme"), Some(vec!["Tokyo Night".into()]));
        const TEXT: &[(&str, Slot)] = &[("text", Slot::Text)];
        assert_eq!(fill(TEXT, "search for {text}", "search for Cats in Hats"), Some(vec!["Cats in Hats".into()]));
        assert_eq!(fill(TEXT, "search for {text}", "search for"), None);
    }

    #[test]
    fn a_phrase_with_a_fault_is_refused() {
        const TEXT: &[(&str, Slot)] = &[("text", Slot::Text)];
        for (slots, text, why) in [
            (&[][..], "turn [on|(off)]", "inside a choice"),
            (&[], "turn [on|off", "no end"),
            (&[], "turn [on||off]", "empty way"),
            (&[], "turn it on.", "punctuation"),
            (&[], "Turn it on", "capital"),
            (&[], "turn <it> on", "no list"),
            (&[], "turn <round>", "uses itself"),
            (&[], "turn {n}", "no slot"),
            (&[], "(please)", "without a word"),
            (NUMBER, "go", "there once"),
            (NUMBER, "go ({n})", "there once"),
            (NUMBER, "go {n} {n}", "there once"),
            (NUMBER, "go {n} {n=3}", "there once"),
            (NUMBER, "go {n=30}", "does not take 30"),
            (TEXT, "find {text} now", "at the end"),
        ] {
            let said = made(slots, text).unwrap_err();
            assert!(said.contains(why), "{text}: {said}");
        }
        let line = |line: &str| read(line, &cards::find).pop().unwrap().unwrap_err();
        assert!(line("test.flip\tflip it").contains("three columns"));
        assert!(line("test.gone\tsay\tflip it").contains("no such card"));
        assert!(line("test.flip\tsays\tflip it").contains("say, may or ask"));
        assert!(line("test.flip\task\tflip it").contains("one slot empty"));
        assert!(line("test.turn\task\tturn it to the {side}").contains("one slot empty"));
        assert!(line("test.turn\task\tturn it (to the {side})").contains("there once"));
    }

    #[test]
    fn a_phrase_is_spelled_out() {
        let all = |slots, text, most| spelled(&made(slots, text).unwrap(), most);
        assert_eq!(all(&[], "turn (it) [on|off]", 9), ["turn it on", "turn on", "turn it off", "turn off"]);
        assert_eq!(all(NUMBER, "go to {n}", 9), ["go to 1", "go to 10"]);
        assert_eq!(all(&[("side", Slot::Side)], "bar {side}", 9).len(), 4);
        assert_eq!(all(&[("app", Slot::App)], "open {app}", 9), [""; 0]);
        let some = all(&[], "<on> <my> [a|b|c] [d|e|f]", 7);
        let mut different = some.clone();
        different.sort();
        different.dedup();
        assert_eq!((some.len(), different.len()), (7, 7));
    }

    #[test]
    fn up_to_two_words_are_put_right() {
        let kit = Kit::new();
        let fits = |text: &str, request: &str, mend: usize| {
            let words: Vec<&str> = request.split(' ').collect();
            matches!(
                every(&made(&[], text).unwrap(), &Said::new(&words, &kit.here()), mend)[..],
                [Fits::Yes(Fit { repaired: true, .. })]
            )
        };
        let full = "make <window> full-screen";
        assert!(fits(full, "mkae this windw full screen", 2) && !fits(full, "mkae this windw full screen", 1));
        assert!(!fits(full, "mkae thsi windw full screen", 2));
        // "Of" is "off" behind such a verb, and nowhere else.
        for (text, request, wanted) in [
            ("turn off <my> sound", "turn of the sound", true),
            ("turn <my> sound off", "turn the sound of", true),
            ("sound off", "sound of", false),
            ("take off <my> bar", "take of the bar", false),
            ("go to the left", "go to the letf", true),
            ("go to the left", "go to the leftt", false),
            ("turn <my> sound up", "turn the sound pu", false),
        ] {
            assert_eq!(fits(text, request, 2), wanted, "{text}: {request}");
        }
    }

    /// `Phrase::can_start` only saves time. Without it every phrase fits as before.
    #[test]
    fn a_phrase_knows_what_it_starts_with() {
        let starts = |slots, text| {
            let words = made(slots, text).unwrap().starts?;
            Some(words.iter().map(|word| word.text.clone()).collect::<Vec<_>>().join(" "))
        };
        assert_eq!(starts(&[], "(please) [turn|switch] <my> sound off").as_deref(), Some("please turn switch"));
        assert_eq!(starts(NUMBER, "(go to) {n}"), None);
        assert_eq!(starts(NUMBER, "[all {n=10}|workspace {n}]").as_deref(), Some("all workspace"));
        assert!(fit("full-screen please", "full screen please") && fit("(the) wi-fi", "wi fi"));
    }

    /// `starting` and `with_words` only save time. No phrase that fits is left out.
    #[test]
    fn no_phrase_that_fits_is_left_out() {
        let kit = Kit::new();
        let here = kit.here();
        let typed = [
            "turn of the wi fi",
            "trun teh volum up",
            "make this windw full scren",
            "the music in pause put",
            "notification silence please",
            "go to workspace 14",
            "opne firefox on workspce 3",
            "screenshots folder open",
            "search the web for red shoes in my size and nothing else at all",
            "full screen this",
            "gaps no more",
            "3",
        ];
        let spelled = all().iter().step_by(61).flat_map(|phrase| spelled(phrase, 2));
        let labeled = include_str!("../train/typos.jsonl").lines().step_by(9);
        let labeled = labeled.map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap()["request"].as_str().unwrap().to_string());
        for request in typed.iter().map(|typed| typed.to_string()).chain(spelled).chain(labeled) {
            let words: Vec<&str> = request.split(' ').collect();
            let said = Said::new(&words, &here);
            let is_in = |some: &[&Phrase], one: &Phrase| some.iter().any(|other| std::ptr::eq(*other, one));
            for mend in 0..=SLIPS {
                let some = starting(all(), &said, mend);
                for phrase in all().iter().filter(|phrase| !every(phrase, &said, mend).is_empty()) {
                    assert!(is_in(&some, phrase), "{} is left out of `{request}` with {mend}", phrase.card.id);
                }
            }
            let some = with_words(all(), &said);
            for phrase in all().iter().filter(|phrase| in_any_order(phrase, &said).is_some_and(|fit| fit.literal > 0)) {
                assert!(is_in(&some, phrase), "{} is left out of `{request}` in any order", phrase.card.id);
            }
            let in_order = |some: &[&Phrase]| some.windows(2).all(|pair| std::ptr::from_ref(pair[0]) < std::ptr::from_ref(pair[1]));
            assert!(in_order(&starting(all(), &said, 0)) && in_order(&some), "{request}");
        }
    }

    #[test]
    fn a_side_can_be_filled_in() {
        const SIDE: &[(&str, Slot)] = &[("side", Slot::Side)];
        assert_eq!(fill(SIDE, "move it [up {side=top}|to the {side}]", "move it up"), Some(vec!["top".into()]));
        assert!(made(SIDE, "move it up {side=above}").unwrap_err().contains("does not take above"));
    }
}

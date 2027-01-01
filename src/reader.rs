//! Reads a request with the cards, without the model.

use crate::action::Action;
use crate::apps::{self, Shelf};
use crate::cards::{self, Evidence, Here, How, Leaves, Read, Reading, Slot, Way};
use crate::catalog::Catalog;
use crate::cover;
use crate::grammar::Lists;
use crate::hints::{close_edge, open_edge};
use crate::lists::{self, Sources};
use crate::phrase::{self, Fit, Fits, Kind, Phrase, Said};
use crate::plan::MOST;
use crate::request;
use crate::sums;
use crate::system::{Paths, System};
use crate::talkback;
use serde_json::{json, Value};

/// What people say before a request and after it, and mean nothing by. In the
/// form `phrase::plain` gives. "Again", "always", "never", "every", "all",
/// "other" and "not" change a request, so they are not here.
const BEFORE: &[&str] = &[
    "please",
    "pls",
    "plz",
    "can you",
    "can u",
    "could you",
    "could u",
    "would you",
    "would u",
    "will you",
    "will u",
    "i want to",
    "i wanna",
    "i want you to",
    "id like to",
    "id like you to",
    "i would like to",
    "id love to",
    "i need to",
    "i need you to",
    "help me",
    "help me to",
    "lets",
    "go ahead and",
    "hey",
    "hi",
    "hello",
    "yo",
    "ok",
    "okay",
    "just",
    "quickly",
    "kindly",
    "now",
];
const BEHIND: &[&str] = &[
    "please",
    "pls",
    "plz",
    "thanks",
    "thx",
    "thank you",
    "thank u",
    "for me",
    "now",
    "right now",
    "right away",
    "asap",
    "quickly",
    "will you",
    "would you",
    "will u",
    "would u",
];
/// The ones of them that are courtesy behind a search too. "Apocalypse now" is
/// a film.
const BEHIND_TEXT: &[&str] = &["please", "pls", "plz", "thanks", "thx", "thank you", "thank u"];

/// What the cards make of a request. Anything but a whole fit is `No`.
///
/// The request is read as it was typed first, then with one slip put right,
/// and then as a list of several.
pub fn read(request: &str, here: &Here) -> Read {
    read_with(phrase::all(), request, here)
}

fn read_with(phrases: &[Phrase], request: &str, here: &Here) -> Read {
    let request = request.split_whitespace().collect::<Vec<_>>().join(" ");
    let called: Vec<&str> = request.split(' ').skip(request::greeting(&request)).collect();
    let request = called.join(" ");
    match one(phrases, &request, here) {
        Read::No => match on_youtube(&request) {
            Some(search) => one(phrases, &search, here),
            None => match several(phrases, &parts(&request), here) {
                Read::No => talkback::needs(phrases, &request, here),
                read => read,
            },
        },
        read => read,
    }
}

/// "Play some jazz on youtube" with the site in front. What to search for can
/// only be the end of a phrase.
fn on_youtube(request: &str) -> Option<String> {
    const VERBS: &[&[&str]] = &[&["play"], &["watch"], &["find"], &["show", "me"], &["look", "up"], &["search", "for"], &["put", "on"]];
    let words: Vec<&str> = request.split(' ').collect();
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(close_edge(word))).collect();
    let (text, end) = plain.split_at_checked(plain.len().checked_sub(2)?)?;
    let verb = VERBS
        .iter()
        .find(|verb| text.len() > verb.len() && text.iter().zip(**verb).all(|(word, verb)| word == verb))?;
    let text = words[verb.len()..text.len()].join(" ");
    // A list is more than one search.
    (end == ["on", "youtube"] && request::parts(&text).len() == 1).then(|| format!("search youtube for {text}"))
}

/// The parts of a request that may be a list. A new sentence starts one too,
/// and so does a reason: "it's dark, so turn the brightness up".
fn parts(request: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for word in request.split(' ') {
        let small = word.to_lowercase();
        let reason = ["because", "cause", "cuz"].contains(&small.as_str());
        if reason || ["so", "but"].contains(&small.as_str()) {
            if let Some(last) = words.last_mut() {
                last.push(',');
            }
            if !reason {
                continue;
            }
        }
        let bare = word.trim_end_matches(['.', '!', '?']);
        words.push(if bare.len() < word.len() && !bare.is_empty() { format!("{bare},") } else { word.into() });
    }
    request::parts(&words.join(" "))
}

/// What the cards make of a request for one thing.
fn one(phrases: &[Phrase], request: &str, here: &Here) -> Read {
    held(phrases, request, here, Kind::May)
}

/// The same with only the `say` phrases, or with both kinds for `May`.
fn held(phrases: &[Phrase], request: &str, here: &Here, kind: Kind) -> Read {
    let words = words_of(request);
    // "Dark mode?" may ask how it is. "Can you go dark?" does not.
    let asks = request.trim_end_matches(['"', '\'', ')', '!']).ends_with('?');
    let asks = asks && !words.windows(2).any(|pair| pair[1].eq_ignore_ascii_case("you"));
    let ways = bare(&words);
    let said: Vec<Said> = ways.iter().map(|way| Said::new(way.words, here)).collect();
    let mut out = None;
    for mend in [false, true] {
        // Of two ways to take the courtesy, a clear order counts more.
        let mut likely: Option<Vec<Found>> = None;
        for (way, said) in ways.iter().zip(&said) {
            let mut found: Vec<Found> = Vec::new();
            let takes = |phrase: &&Phrase| phrase.kind <= kind && !(way.cuts && phrase.takes_text());
            for phrase in phrases.iter().filter(takes) {
                for fits in phrase::every(phrase, said, mend) {
                    match fits {
                        Fits::Out(why) => {
                            out.get_or_insert(why);
                        }
                        Fits::Yes(fit) if is_a_plain_word(phrase, &fit, way.words, here) => {}
                        Fits::Yes(fit) => add(&mut found, Found::new(phrase, fit, way.words.len(), asks)),
                    }
                }
            }
            if found.iter().any(|one| one.evidence == Evidence::Whole) {
                return settle(found, here);
            }
            if !found.is_empty() {
                likely.get_or_insert(found);
            }
        }
        if let Some(found) = likely {
            return settle(found, here);
        }
        if let Some(why) = out {
            return Read::Out(why);
        }
    }
    Read::No
}

/// The words of a request without the punctuation around them.
pub fn words_of(request: &str) -> Vec<&str> {
    let is_sum = sums::has_brackets(request);
    let words = request.split(' ').map(|word| if is_sum { word } else { close_edge(open_edge(word)) });
    words.filter(|word| !word.is_empty()).collect()
}

/// A request with some of its courtesy taken off.
pub struct Bare<'a, 'b> {
    pub words: &'b [&'a str],
    /// Words are gone that could be the end of a text to search for.
    cuts: bool,
}

/// The words without the courtesy around them, then with less of it taken
/// off, for a request such as "search for thank you".
pub fn bare<'a, 'b>(words: &'b [&'a str]) -> Vec<Bare<'a, 'b>> {
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(word)).collect();
    let plain: Vec<&str> = plain.iter().map(String::as_str).collect();
    // How many words are courtesy at one end. Something has to be left.
    let count = |list: &[&str], is: &dyn Fn(&[&str]) -> bool, all: usize| {
        let said = list.iter().map(|said| said.split(' ').collect::<Vec<_>>());
        said.filter(|said| said.len() < all && is(said)).map(|said| said.len()).max().unwrap_or(0)
    };
    let cut = |behind: &[&str]| {
        let (mut start, mut end) = (0, words.len());
        loop {
            let left = &plain[start..end];
            let front = count(BEFORE, &|said| left.starts_with(said), left.len());
            let back = count(behind, &|said| left.ends_with(said), left.len());
            if front > 0 {
                start += front;
            } else if back > 0 {
                end -= back;
            } else {
                return (start, end);
            }
        }
    };
    let (start, end) = cut(BEHIND);
    let (_, text_end) = cut(BEHIND_TEXT);
    let mut ways = vec![Bare {
        words: &words[start..end],
        cuts: end < text_end,
    }];
    for way in [&words[start..text_end], &words[start..], words] {
        if ways.last().is_some_and(|last| last.words.len() < way.len()) {
            ways.push(Bare { words: way, cuts: false });
        }
    }
    ways
}

/// A card that fits.
struct Found {
    card: &'static cards::Card,
    fit: Fit,
    evidence: Evidence,
    /// See `rank`.
    rank: (usize, usize),
}

impl Found {
    fn new(phrase: &Phrase, fit: Fit, words: usize, asks: bool) -> Found {
        let card = phrase.card;
        let asks = asks && !matches!(card.how, How::Tell(_));
        let whole = phrase.kind == Kind::Say && !fit.repaired && !asks;
        Found {
            card,
            evidence: if whole { Evidence::Whole } else { Evidence::Likely },
            // "Google Chrome" is one name, and no search for chrome.
            rank: rank(card, if is_a_name(card, &fit) { 1 } else { words - fit.literal }),
            fit,
        }
    }
}

/// Of two cards that fit, the one with the lower rank is meant. First comes how
/// many words are in slots, then how loose the loosest slot is.
pub fn rank(card: &cards::Card, in_slots: usize) -> (usize, usize) {
    let loose = |slot: &Slot| match slot {
        Slot::Folder => 0,
        Slot::App => 1,
        Slot::Site => 2,
        Slot::Text => 4,
        // The ones no other slot is taken for stand beside the themes.
        Slot::Theme | Slot::Font | Slot::Address | Slot::Side | Slot::Number { .. } | Slot::Percent { .. } => 3,
        Slot::Length | Slot::Clock | Slot::Size | Slot::Rate | Slot::Turn | Slot::Output | Slot::City | Slot::Sum => 3,
    };
    (in_slots, card.slots.iter().map(|(_, slot)| loose(slot)).max().unwrap_or(0))
}

/// Two phrases of one card that fill it alike are one find. The better one counts.
fn add(all: &mut Vec<Found>, new: Found) {
    let same = |old: &Found| old.card.id == new.card.id && old.fit.values == new.fit.values;
    match all.iter_mut().find(|old| same(old)) {
        Some(old) => {
            old.evidence = old.evidence.max(new.evidence);
            old.rank = old.rank.min(new.rank);
        }
        None => all.push(new),
    }
}

/// The card that is meant, or the ones to ask about.
fn settle(mut found: Vec<Found>, here: &Here) -> Read {
    let best = found.iter().map(|one| one.rank).min();
    found.retain(|one| Some(one.rank) == best);
    let mut readings = Vec::new();
    let mut why_not = None;
    for Found { card, fit, evidence, .. } in found {
        match cards::act(card, fit.values, evidence, here) {
            Ok(reading) => readings.push(reading),
            // Such as that the text is as big as it gets.
            Err(why) => why_not = why_not.or(Some(why)),
        }
    }
    match (readings.len(), why_not) {
        (1, None) => Read::One(readings.remove(0)),
        // The other one that fits cannot run here.
        (1, Some(_)) => {
            let mut only = readings.remove(0);
            only.evidence = Evidence::Likely;
            Read::One(only)
        }
        (0, Some(why)) => Read::Out(why),
        (0, None) => Read::No,
        _ => Read::Which(readings),
    }
}

/// A list is one plan when every part of it fits a card, or only says why.
fn several(phrases: &[Phrase], parts: &[String], here: &Here) -> Read {
    if parts.len() < 2 {
        return Read::No;
    }
    if let Some(reading) = listed(phrases, parts, here) {
        return Read::One(reading);
    }
    // "I want to write something down, open Obsidian" says what for.
    let aims = |part: &str| says_what_for(part) && cover::names_nothing(part) && one(phrases, part, here) == Read::No;
    let aimed: Vec<&String> = parts.iter().filter(|part| aims(part)).collect();
    let (remarks, orders): (Vec<&String>, Vec<&String>) = parts.iter().partition(|part| is_remark(part) || aimed.contains(part));
    if remarks.is_empty() || orders.is_empty() {
        return Read::No;
    }
    if let ([remark], [order]) = (&remarks[..], &orders[..]) {
        if let Some(reading) = repeated(phrases, remark, order, here) {
            return Read::One(reading);
        }
    }
    let orders: Vec<String> = orders.into_iter().cloned().collect();
    let read = match &orders[..] {
        [order] => one(phrases, order, here),
        orders => listed(phrases, orders, here).map_or(Read::No, Read::One),
    };
    // In "this song is too loud, kill it" the order alone names nothing. Then
    // what is said before tells what it is about.
    let says_it = |order: &String| held(phrases, order, here, Kind::Say) != Read::No;
    let fits = |remark: &&String, card: Option<&cards::Card>| match card {
        Some(card) => !cover::names_another(remark, card),
        None => cover::names_nothing(remark),
    };
    let read = match read {
        Read::One(reading) if orders.iter().all(says_it) || remarks.iter().all(|remark| fits(remark, reading.card)) => Read::One(Reading {
            evidence: Evidence::Likely,
            ..reading
        }),
        _ => Read::No,
    };
    // Only an app or a page is opened for something.
    let opens = |read: &Read| matches!(read, Read::One(reading) if reading.card.is_some_and(is_an_opening));
    if !aimed.is_empty() && !opens(&read) {
        return Read::No;
    }
    match (&remarks[..], &orders[..]) {
        ([remark], [order]) if read == Read::No => pointed(phrases, remark, order, here).map_or(Read::No, Read::One),
        _ => read,
    }
}

/// "The mic is off, turn it on" says what "it" is. The order is read with that
/// in its place, if the first part names one thing and no more.
fn pointed(phrases: &[Phrase], remark: &str, order: &str, here: &Here) -> Option<Reading> {
    let thing = format!("the {}", cover::only_thing(remark)?);
    let words: Vec<&str> = order.split(' ').collect();
    let is_it = |word: &&&str| ["it", "them", "that"].contains(&word.to_lowercase().as_str());
    if words.iter().filter(is_it).count() != 1 {
        return None;
    }
    let full: Vec<&str> = words.iter().map(|word| if is_it(&word) { thing.as_str() } else { *word }).collect();
    match held(phrases, &full.join(" "), here, Kind::Say) {
        Read::One(reading) => Some(Reading {
            evidence: Evidence::Likely,
            ..reading
        }),
        _ => None,
    }
}

/// What is wrong and then "fix it". It is the cure that the first part has a
/// card for. "Turn it off" has to go that way too.
fn repeated(phrases: &[Phrase], remark: &str, order: &str, here: &Here) -> Option<Reading> {
    let order: Vec<&str> = order.split(' ').collect();
    let order: Vec<String> = bare(&order)[0].words.iter().map(|word| phrase::plain(word)).collect();
    let (verb, rest) = order.split_first()?;
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    let way = match (verb.as_str(), &rest[..]) {
        ("fix" | "change", ["it" | "that" | "this"]) => None,
        ("turn" | "switch", ["it" | "that" | "this", "off"]) | ("stop", ["it" | "that" | "this"]) => Some(Way::Off),
        _ => return None,
    };
    let Read::One(reading) = one(phrases, remark, here) else { return None };
    let fits = reading.card.is_some_and(|card| way.is_none_or(|way| card.way == way));
    fits.then_some(Reading {
        evidence: Evidence::Likely,
        ..reading
    })
}

/// True for a part that says what the user is about to do.
fn says_what_for(part: &str) -> bool {
    const STARTS: &[&str] = &[
        "i want to ",
        "i wanna ",
        "i need to ",
        "i have to ",
        "i would like to ",
        "id like to ",
        "im going to ",
        "im about to ",
        "lets ",
    ];
    let line = part.split(' ').map(phrase::plain).collect::<Vec<_>>().join(" ");
    STARTS.iter().any(|start| line.starts_with(start))
}

/// True for a part that says how things are and asks for nothing: "I have a
/// mouse", "it's too dark". A wish, a time or a condition is more than that.
fn is_remark(part: &str) -> bool {
    const WISHES: &[&str] = &[
        "want", "wanna", "need", "wish", "should", "must", "like", "when", "whenever", "if", "until", "till", "unless", "except", "only", "instead", "before", "after", "while",
        "every", "always", "never", "again", "please", "later", "tomorrow", "tonight", "once",
    ];
    const STARTS: &[&str] = &[
        "its",
        "it is",
        "it looks",
        "it feels",
        "it hurts",
        "this is",
        "that is",
        "thats",
        "theres",
        "there is",
        "there are",
        "im",
        "i am",
        "ive",
        "i have",
        "i cant",
        "i cannot",
        "i dont have",
        "i hate",
        "i think",
        "im going",
        "someone",
        "someones",
        "somebody",
        "somebodys",
        "people",
        "they can",
        "they cant",
        "goodnight",
        "good night",
        "good morning",
        "good evening",
        "bye",
        "goodbye",
        "because",
        "cause",
        "cuz",
    ];
    const SAYS: &[&str] = &[
        "is", "are", "isnt", "arent", "was", "looks", "look", "seems", "feels", "keeps", "wont", "doesnt", "dont", "stopped", "sounds", "hurt", "hurts", "has", "broke", "died",
        "froze", "crashed",
    ];
    let words: Vec<String> = part.split(' ').map(phrase::plain).filter(|word| !word.is_empty()).collect();
    if part.contains(|c: char| c.is_ascii_digit()) || words.iter().any(|word| WISHES.contains(&word.as_str())) {
        return false;
    }
    let text = format!("{} ", words.join(" "));
    let starts = STARTS.iter().any(|start| text.starts_with(&format!("{start} ")));
    let says = ["the", "my", "this", "that", "these", "everything"].contains(&words.first().map_or("", String::as_str));
    starts || says && words.iter().skip(1).take(4).any(|word| SAYS.contains(&word.as_str()))
}

/// One reading for these parts, if every one of them fits a card.
fn listed(phrases: &[Phrase], parts: &[String], here: &Here) -> Option<Reading> {
    if parts.len() > MOST {
        return None;
    }
    let mut readings: Vec<Part> = Vec::new();
    // The part before, with its verb.
    let mut before: Vec<String> = Vec::new();
    for part in parts {
        let there = readings.last().and_then(|before| there(part, &before.reading));
        let (reading, said) = part_of(phrases, there.as_ref().unwrap_or(part), &before, here)?;
        let kind = match reading.evidence {
            Evidence::Whole => Kind::Say,
            // A slip makes a `say` phrase no less of an order.
            _ if held(phrases, &said.join(" "), here, Kind::Say) != Read::No => Kind::Say,
            _ => Kind::May,
        };
        before.clone_from(&said);
        readings.push(Part { reading, kind, said });
    }
    joined(readings)
}

/// "Go there" behind a window that was moved, as an order of its own.
fn there(part: &str, before: &Reading) -> Option<String> {
    const THERE: &[&str] = &[
        "go there",
        "go there too",
        "take me there",
        "switch there",
        "follow it",
        "follow",
        "go with it",
        "go to it",
        "switch to it",
    ];
    let card = before.card.filter(|_| THERE.contains(&part.to_lowercase().as_str()))?;
    match (card.id, &before.values[..]) {
        ("window.to_ws", [number]) => Some(format!("go to workspace {}", number.id)),
        ("window.to_screen", _) => Some("go to the other screen".into()),
        _ => None,
    }
}

/// What one part of a list asks for, and its words in full.
///
/// "Bluetooth" alone may open its panel. In "turn off wifi and bluetooth" it
/// is to be turned off. So a part that is no order on its own is read with the
/// first words of the part before it.
fn part_of(phrases: &[Phrase], part: &str, before: &[String], here: &Here) -> Option<(Reading, Vec<String>)> {
    let words: Vec<String> = part.split(' ').map(String::from).collect();
    let alone = match one(phrases, part, here) {
        Read::One(reading) => Some(reading),
        _ => None,
    };
    if !alone.as_ref().is_some_and(|reading| reading.evidence == Evidence::Whole) {
        for end in (1..before.len()).rev() {
            let full = [&before[..end], &words].concat();
            match one(phrases, &full.join(" "), here) {
                Read::One(reading) if reading.evidence == Evidence::Whole => return Some((reading, full)),
                _ => {}
            }
        }
    }
    alone.map(|reading| (reading, words))
}

/// What one part of a list came to.
struct Part {
    reading: Reading,
    kind: Kind,
    /// Its words, with the verb of the part before when it has none.
    said: Vec<String>,
}

/// One reading for all parts, or `None` if they do not go together.
fn joined(all: Vec<Part>) -> Option<Reading> {
    let mut kept: Vec<Part> = Vec::new();
    for new in all {
        // "I don't need Spotify anymore, close it" closes one thing.
        let is = |part: &Part, ids: &[&str]| part.reading.card.is_some_and(|card| ids.contains(&card.id));
        let it = new.said.last().is_some_and(|word| ["it", "that"].contains(&word.to_lowercase().as_str()));
        if it && is(&new, &["window.close", "window.kill"]) && kept.iter().any(|before| is(before, &["close.app"])) {
            continue;
        }
        let orders = |before: &Part| (before.kind, new.kind) == (Kind::Say, Kind::Say);
        let clash = |before: &Part| quarrel(&before.reading, &new.reading) || !orders(before) && is_about_one(&before.reading, &new.reading);
        if kept.iter().any(clash) {
            return None;
        }
        // "Louder, louder" is two steps. To mute twice is to mute, and "it's too
        // loud, volume down" is one step with its reason.
        let same = |before: &&Part| before.reading.card == new.reading.card && before.reading.actions == new.reading.actions;
        let again = kept.iter().find(same);
        if again.is_none_or(|before| before.said == new.said && new.reading.card.is_some_and(is_a_step)) {
            kept.push(new);
        }
    }
    // An answer and a change do not fit in one event.
    if kept.iter().any(|part| part.reading.actions.is_empty()) {
        return None;
    }
    let readings = in_turn(kept.into_iter().map(|part| part.reading).collect())?;
    let (last, others) = readings.split_last()?;
    if others.is_empty() {
        return Some(Reading {
            evidence: Evidence::Likely,
            ..last.clone()
        });
    }
    let lines = |of: fn(&Reading) -> &str, between: &str| readings.iter().map(of).collect::<Vec<_>>().join(between);
    Some(Reading {
        card: None,
        values: Vec::new(),
        title: lines(|reading| &reading.title, "\n"),
        done: lines(|reading| &reading.done, " "),
        evidence: Evidence::Likely,
        actions: readings.into_iter().flat_map(|reading| reading.actions).collect(),
    })
}

/// The parts in the order they have to run, or `None` if they get in each
/// other's way. What the box has to be gone for comes last.
fn in_turn(readings: Vec<Reading>) -> Option<Vec<Reading>> {
    // Another window has the keyboard after these, or none has it.
    let turns = |reading: &Reading| {
        reading
            .card
            .is_some_and(|card| card.leaves == Leaves::Goes || ["focus.app", "close.app", "window.close", "window.kill"].contains(&card.id))
    };
    let stays = |reading: &Reading| reading.card.is_some_and(|card| card.leaves == Leaves::Stays);
    let moves = |reading: &Reading| reading.card.is_some_and(|card| card.leaves == Leaves::Goes && !is_an_opening(card));
    for (at, reading) in readings.iter().enumerate() {
        let before = &readings[..at];
        // In "open Firefox and make it full screen" the window is not there yet,
        // and "this window" is another one on the next workspace.
        let other_window = reading.card.is_some_and(|card| card.id.starts_with("window.")) && before.iter().any(turns);
        // Where the new window should be is not said.
        let other_place = moves(reading) && before.iter().any(|before| before.card.is_some_and(|card| is_an_opening(card) || card.id == "focus.app"));
        if other_window || other_place {
            return None;
        }
    }
    let (mut all, rest): (Vec<Reading>, Vec<Reading>) = readings.into_iter().partition(stays);
    let (away, last): (Vec<Reading>, Vec<Reading>) = rest.into_iter().partition(turns);
    // Of a lock and a panel only one can have the screen.
    if last.len() > 1 {
        return None;
    }
    all.extend(away);
    all.extend(last);
    Some(all)
}

/// True for a card that opens something in a window of its own.
fn is_an_opening(card: &cards::Card) -> bool {
    card.id.starts_with("open.")
}

/// True if doing a card twice goes twice as far.
fn is_a_step(card: &cards::Card) -> bool {
    // A look was worked out from how the desktop is now.
    let goes_on = !matches!(card.how, How::Look(_));
    goes_on && matches!(card.way, Way::Up | Way::Down | Way::Left | Way::Right | Way::Next | Way::Back)
}

/// True if two parts of a list want the same thing in two ways, such as
/// "volume 30 and 50". Which one is meant is not for a card to say.
fn quarrel(one: &Reading, other: &Reading) -> bool {
    let (Some(card), Some(new)) = (one.card, other.card) else { return false };
    if card.id == new.id {
        // "Open Spotify and Obsidian" wants both.
        return one.values != other.values && !is_an_opening(card) && card.id != "close.app";
    }
    let opposite = matches!(
        (card.way, new.way),
        (Way::On, Way::Off)
            | (Way::Off, Way::On)
            | (Way::Up, Way::Down)
            | (Way::Down, Way::Up)
            | (Way::Left, Way::Right)
            | (Way::Right, Way::Left)
            | (Way::Open, Way::Close)
            | (Way::Close, Way::Open)
            | (Way::Next, Way::Back)
            | (Way::Back, Way::Next)
    );
    // A window has many switches, so "unpin it" and "float it" go together.
    opposite && card.things == new.things && !card.things.contains(&"window")
        || one
            .actions
            .iter()
            .any(|action| other.actions.iter().any(|new| place(action).is_some_and(|at| place(new) == Some(at))))
}

/// True for two cards about the same thing. When one of them is only a `may`
/// phrase, it can be what is wrong and not an order: "no sound, volume up".
fn is_about_one(one: &Reading, other: &Reading) -> bool {
    let (Some(card), Some(new)) = (one.card, other.card) else { return false };
    let thing = card.things.first();
    card.id != new.id && thing == new.things.first() && thing != Some(&"window")
}

/// What a command or a setting changes, without what it is changed to.
fn place(action: &Action) -> Option<&[String]> {
    match action {
        // This one ends in what is restarted.
        Action::Cmd { argv } if argv[0] == "restart" => None,
        Action::Cmd { argv } => argv.split_last().map(|(_, before)| before),
        Action::Set { key, .. } => Some(std::slice::from_ref(key)),
        _ => None,
    }
}

/// True if the request is only the name of an app, and that is a plain word. It
/// can be one for an app with a longer name, such as `photos` for Google Photos.
fn is_a_plain_word(phrase: &Phrase, fit: &Fit, words: &[&str], here: &Here) -> bool {
    let is_plain = matches!(words, [word] if apps::is_plain(&phrase::plain(word)));
    is_a_name(phrase.card, fit) && fit.values.iter().any(|app| is_plain || here.apps.needs_a_verb(&app.id))
}

/// True if there is nothing in the request but the name of an app.
fn is_a_name(card: &cards::Card, fit: &Fit) -> bool {
    fit.literal == 0 && matches!(card.slots, [(_, Slot::App)])
}

/// `makase words <file>`: what `read` makes of each line of the file. It needs
/// no desktop. Where there is none, no theme, font or app is known.
pub fn words(file: &str, sys: &dyn System) -> Result<(), String> {
    use std::io::Write;
    let text = std::fs::read_to_string(file).map_err(|e| format!("could not read {file}: {e}"))?;
    let paths = Paths::from_env()?;
    let (catalog, lists) = match lists::read(sys, &paths, &Sources::from_env(&paths)) {
        Ok(read) => (read.catalog, read.lists),
        Err(_) => (Catalog::from_json(r#"{"commands":[]}"#)?, Lists::default()),
    };
    let here = Here {
        lists: &lists,
        catalog: &catalog,
        apps: &Shelf::read(&paths),
        sys,
        paths: &paths,
    };
    let mut out = std::io::stdout().lock();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let _ = writeln!(out, "{}", told(line, &read(line, &here)));
    }
    Ok(())
}

fn told(text: &str, read: &Read) -> Value {
    let one = match read {
        Read::One(reading) => Some(reading),
        _ => None,
    };
    let which = match read {
        Read::Which(readings) => readings.iter().filter_map(|reading| Some(reading.card?.id)).collect(),
        _ => Vec::new(),
    };
    let out = match read {
        Read::Out(why) => Some(why),
        _ => None,
    };
    let needs = match read {
        Read::Needs(open) => Some(open.card.id),
        _ => None,
    };
    json!({
        "text": text,
        "card": one.and_then(|reading| reading.card).map(|card| card.id),
        "evidence": one.map(|reading| reading.evidence),
        "values": one.map(|reading| &reading.values),
        "actions": one.map(|reading| &reading.actions),
        "which": which,
        "out": out,
        "needs": needs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;

    use crate::apps::App;
    use crate::cards::{Card, Effect, Enter, Owner};
    use crate::switch::Switch;
    use std::sync::OnceLock;

    const N: &[(&str, Slot)] = &[("n", Slot::Number { min: 1, max: 10 })];
    const SECONDS: &[(&str, Slot)] = &[("n", Slot::Number { min: 1, max: 600 })];
    const VOLUME: &[(&str, Slot)] = &[("n", Slot::Percent { min: 0, max: 100 })];
    const SIDE: &[(&str, Slot)] = &[("side", Slot::Side)];

    const fn card(id: &'static str, title: &'static str, how: How, way: Way, things: &'static [&'static str], slots: &'static [(&'static str, Slot)]) -> Card {
        Card {
            id,
            title,
            done: title,
            how,
            effect: Effect::Back,
            at_most: Enter::Now,
            leaves: Leaves::Stays,
            way,
            things,
            slots,
        }
    }

    const fn leaving(card: Card, leaves: Leaves) -> Card {
        Card { leaves, ..card }
    }

    /// Cards like the real ones, which other modules fill. Half of them have a slot.
    pub static CARDS: &[Card] = &[
        card("sound.mute", "Mute the sound", How::Switch(Switch::Speakers, true), Way::Off, &["sound"], &[]),
        card("sound.up", "Turn the volume up", How::Cmd("audio output volume raise"), Way::Up, &["sound"], &[]),
        card("sound.unmute", "Unmute the sound", How::Switch(Switch::Speakers, false), Way::On, &["sound"], &[]),
        card("sound.set", "Set the volume to {n}%", How::Set("audio.volume", "{}%"), Way::Set, &["sound"], VOLUME),
        card("mic.mute", "Mute the microphone", How::Switch(Switch::Microphone, true), Way::Off, &["microphone"], &[]),
        card(
            "theme.set",
            "Use the theme {theme}",
            How::Cmd("theme set {}"),
            Way::Set,
            &["theme"],
            &[("theme", Slot::Theme)],
        ),
        card("font.set", "Use the font {font}", How::Cmd("font set {}"), Way::Set, &["font"], &[("font", Slot::Font)]),
        card("bar.hide", "Hide the bar", How::Switch(Switch::Bar, false), Way::Off, &["bar"], &[]),
        card("bar.place", "Move the bar to the {side}", How::Cmd("bar position {}"), Way::Set, &["bar"], SIDE),
        card("dock.place", "Move the dock to the {side}", How::Cmd("dock position {}"), Way::Set, &["dock"], SIDE),
        card("night.on", "Turn the night light on", How::Switch(Switch::NightLight, true), Way::On, &["nightlight"], &[]),
        card(
            "night.off",
            "Turn the night light off",
            How::Switch(Switch::NightLight, false),
            Way::Off,
            &["nightlight"],
            &[],
        ),
        card("bt.on", "Turn Bluetooth on", How::Cmd("bluetooth power on"), Way::On, &["bluetooth"], &[]),
        card("bt.off", "Turn Bluetooth off", How::Cmd("bluetooth power off"), Way::Off, &["bluetooth"], &[]),
        leaving(
            card(
                "panel.bluetooth",
                "Open the Bluetooth panel",
                How::Cmd("shell shell toggle omarchy.bluetooth"),
                Way::Open,
                &["bluetooth"],
                &[],
            ),
            Leaves::First,
        ),
        leaving(card("lock", "Lock the screen", How::Cmd("system lock"), Way::On, &["lock", "screen"], &[]), Leaves::First),
        card("wifi.off", "Turn Wi-Fi off", How::Do(Owner::Test), Way::Off, &["wifi"], &[]),
        card("window.full", "Make this window full screen", How::Do(Owner::Test), Way::On, &["window", "screen"], &[]),
        card("music.ahead", "Skip ahead {n} seconds", How::Do(Owner::Test), Way::Next, &["music"], SECONDS),
        card("music.what", "What is playing", How::Tell(Owner::Test), Way::Show, &["music", "song"], &[]),
        leaving(card("ws.go", "Go to workspace {n}", How::Do(Owner::Test), Way::Set, &["workspace"], N), Leaves::Goes),
        leaving(
            card("open.app", "Open {app}", How::Do(Owner::Test), Way::Open, &["app"], &[("app", Slot::App)]),
            Leaves::Goes,
        ),
        leaving(
            card(
                "open.search",
                "Search the web for {text}",
                How::Do(Owner::Test),
                Way::Open,
                &["search"],
                &[("text", Slot::Text)],
            ),
            Leaves::Goes,
        ),
    ];

    const PHRASES: &str = "\
sound.mute	say	mute <my> [sound|audio|speakers]
sound.mute	say	mute
sound.mute	say	turn <my> sound off
sound.mute	may	no sound
sound.up	say	volume up
sound.up	may	louder
sound.up	say	turn up <my> volume
sound.mute	say	<off> <my> sound
sound.unmute	say	unmute <my> [sound|audio|speakers]
sound.unmute	say	unmute
sound.unmute	say	turn <my> sound on
sound.set	say	(set|turn) <my> volume (to) {n}
sound.set	say	volume at {n}
mic.mute	say	mute <my> [mic|microphone]
mic.mute	say	<off> <my> [mic|microphone]
theme.set	say	use (the) {theme} (theme)
theme.set	say	(the) {theme} theme
theme.set	may	{theme}
font.set	say	use (the) {font} (font)
font.set	say	(the) {font} font
bar.hide	say	hide <my> bar
bar.hide	say	<off> <my> bar
bar.place	say	[move|put] <my> bar (to|on|at) (the) {side}
bar.place	say	bar (on|at) (the) {side}
dock.place	say	[move|put] <my> dock (to|on|at) (the) {side}
dock.place	say	dock (on|at) (the) {side}
night.on	say	<on> <my> night-light
night.on	say	night-light on
night.off	say	<off> <my> night-light
night.off	say	night-light off
bt.on	say	<on> <my> bluetooth
bt.on	say	bluetooth on
bt.off	say	<off> <my> bluetooth
bt.off	say	bluetooth off
panel.bluetooth	say	<open> bluetooth [settings|panel]
panel.bluetooth	say	bluetooth settings
panel.bluetooth	may	bluetooth
lock	say	lock <my> [screen|computer]
lock	say	lock
lock	say	lock up <computer>
lock	say	lights-out now
lock	may	lights-out
wifi.off	say	<off> <my> wifi
wifi.off	say	wifi off
window.full	say	make <window> (go) full-screen
window.full	say	full-screen <window>
window.full	may	full-screen
music.ahead	say	skip (ahead) {n} [seconds|sec]
music.ahead	say	go {n} seconds ahead
music.what	say	what song is this
music.what	say	what's playing
ws.go	say	(go|switch|take me) to [workspace|desktop] {n}
ws.go	say	workspace {n}
open.app	say	<open> (the) {app}
open.app	say	start up {app}
open.app	may	{app}
open.search	say	search (the web) for {text}
open.search	say	google {text}
open.search	may	look for {text}
";

    /// The cards above with their phrases.
    fn phrases() -> &'static [Phrase] {
        static ALL: OnceLock<Vec<Phrase>> = OnceLock::new();
        let find = |id: &str| CARDS.iter().find(|card| card.id == id);
        ALL.get_or_init(|| phrase::read(PHRASES, &find).into_iter().map(Result::unwrap).collect())
    }

    fn app(id: &str, name: &str) -> App {
        App {
            id: id.into(),
            name: name.into(),
            exec: name.to_lowercase(),
            class: None,
            web: None,
            own: false,
        }
    }

    /// Two programs here have one name, and one has the name of a theme.
    fn desktop() -> Kit {
        let mut kit = Kit::new();
        kit.apps = Shelf::of(vec![
            app("firefox.desktop", "Firefox"),
            app("files.desktop", "Files"),
            app("org.files.desktop", "Files"),
            app("nord.desktop", "Nord"),
            app("cat.desktop", "Cat Videos"),
            app("google-chrome.desktop", "Google Chrome"),
            app("photos.google.com.desktop", "Google Photos"),
        ]);
        kit
    }

    fn made(request: &str) -> Read {
        thread_local!(static DESKTOP: Kit = desktop());
        DESKTOP.with(|kit| read_with(phrases(), request, &kit.here()))
    }

    /// The card, its values and how sure it is: `ws.go=4 Whole`.
    fn short(request: &str) -> String {
        let one = |reading: &Reading| {
            let values: Vec<&str> = reading.values.iter().map(|value| value.id.as_str()).collect();
            let id = reading.card.map_or("list", |card| card.id);
            if values.is_empty() {
                id.to_string()
            } else {
                format!("{id}={}", values.join(","))
            }
        };
        match made(request) {
            Read::No => "no".into(),
            Read::Out(why) => why,
            Read::Needs(open) => open.question().into(),
            Read::Which(readings) => readings.iter().map(one).collect::<Vec<_>>().join(" or "),
            Read::One(reading) => format!("{} {:?}", one(&reading), reading.evidence),
        }
    }

    fn all_are(wanted: &[(&str, &str)]) {
        for (request, wanted) in wanted {
            assert_eq!(short(request), *wanted, "{request}");
        }
    }

    #[test]
    fn one_word_too_many_is_not_whole() {
        for phrase in phrases() {
            for said in phrase::spelled(phrase, 20) {
                for more in ["twice", "again", "every", "never", "other", "not"] {
                    for request in [format!("{said} {more}"), format!("{more} {said}")] {
                        assert_eq!(short(&request), "no", "{request}");
                    }
                }
            }
        }
        all_are(&[
            ("don't mute the sound", "no"),
            ("mute the sound when the song ends", "no"),
            ("turn off the wifi at 7", "no"),
            ("go to workspace 4 and wait", "no"),
        ]);
    }

    #[test]
    fn a_repaired_word_is_likely() {
        all_are(&[
            ("make this window full screen", "window.full Whole"),
            ("make this windw full screen", "window.full Likely"),
            ("make this windoow full screen", "window.full Likely"),
            ("mute the soumd", "sound.mute Likely"),
            ("serch for cats", "open.search=cats Likely"),
            ("go to workspce 4", "ws.go=4 Likely"),
            // One word and no more.
            ("mkae this windw full screen", "no"),
            ("turn of the bluetoth", "no"),
            // In a short word only two swapped letters are a slip.
            ("lokc", "lock Likely"),
            ("mutw the sound", "no"),
            // A word people use, and the name of an app, are what they are.
            ("make this widow full screen", "no"),
        ]);
    }

    #[test]
    fn never_repairs_on_to_off() {
        for (request, never) in [
            ("turn bluetooth of", "bt.off"),
            ("bluetooth onn", "bt.on"),
            ("bluetooth offf", "bt.off"),
            ("wifi oof", "wifi.off"),
            ("night light o", "night.on"),
        ] {
            assert!(!short(request).contains(never), "{request}");
        }
        // Not when the word is long enough for a slip either.
        let side = phrase::read("bar.hide\tsay\tshove <my> bar right", &|_| CARDS.iter().find(|card| card.id == "bar.hide"));
        let side: Vec<Phrase> = side.into_iter().map(Result::unwrap).collect();
        let kit = desktop();
        assert!(matches!(read_with(&side, "shove the bar right", &kit.here()), Read::One(_)));
        assert!(matches!(read_with(&side, "shovee the bar right", &kit.here()), Read::One(_)));
        assert_eq!(read_with(&side, "shove the bar rightt", &kit.here()), Read::No);
    }

    #[test]
    fn a_number_out_of_range_says_the_range() {
        all_are(&[
            ("workspace 14", "Workspaces go from 1 to 10."),
            ("please go to workspace 0", "Workspaces go from 1 to 10."),
            ("volume at 130%", "The volume goes from 0% to 100%."),
            ("skip ahead 900 seconds", "Give a number from 1 to 600."),
            ("go to workspace ten", "ws.go=10 Whole"),
            ("set the volume to 130 tomorrow", "no"),
        ]);
    }

    #[test]
    fn two_that_fit_are_asked_about() {
        all_are(&[
            // Two apps with one name.
            ("open files", "open.app=files.desktop or open.app=org.files.desktop"),
            // Fewer words in slots.
            ("search for firefox", "open.search=firefox Whole"),
            // An app before a theme, and both before free text.
            ("nord", "open.app=nord.desktop Likely"),
            ("the nord theme", "theme.set=Nord Whole"),
        ]);
        let Read::Which(readings) = made("open files") else { panic!() };
        assert_eq!(
            (readings[0].title.as_str(), readings[1].title.as_str()),
            ("Open Files, files.desktop", "Open Files, org.files.desktop")
        );

        let twice = "sound.mute\tsay\tquiet down\nbar.hide\tmay\tquiet down\nlock\tsay\tquiet down\nlock\tmay\tquiet (down)";
        let find = |id: &str| CARDS.iter().find(|card| card.id == id);
        let twice: Vec<Phrase> = phrase::read(twice, &find).into_iter().map(Result::unwrap).collect();
        let Read::Which(readings) = read_with(&twice, "quiet down", &desktop().here()) else {
            panic!()
        };
        let ids: Vec<&str> = readings.iter().filter_map(|reading| Some(reading.card?.id)).collect();
        assert_eq!(ids, ["sound.mute", "bar.hide", "lock"], "each card once");
    }

    #[test]
    fn a_name_alone_opens_an_app_unless_it_is_a_plain_word() {
        all_are(&[
            ("firefox", "open.app=firefox.desktop Likely"),
            ("google chrome", "open.app=google-chrome.desktop Likely"),
            ("google firefox", "open.search=firefox Whole"),
            ("files", "no"),
            // This is the app that is called Google Photos.
            ("photos", "no"),
            ("open photos", "open.app=photos.google.com.desktop Whole"),
            ("google photos", "open.app=photos.google.com.desktop Likely"),
        ]);
    }

    #[test]
    fn the_narrower_slot_wins() {
        let ranks = ["folder", "app", "site", "theme", "text"].map(|name| {
            let slots: &'static [(&str, Slot)] = match name {
                "folder" => &[("x", Slot::Folder)],
                "app" => &[("x", Slot::App)],
                "site" => &[("x", Slot::Site)],
                "theme" => &[("x", Slot::Theme)],
                _ => &[("x", Slot::Text)],
            };
            rank(&Card { slots, ..CARDS[0] }, 1)
        });
        assert!(ranks.is_sorted_by(|a, b| a < b), "{ranks:?}");
        assert!(rank(&CARDS[0], 0) < ranks[0]);
    }

    #[test]
    fn a_list_of_two_cards_is_one_plan() {
        let Read::One(list) = made("mute the sound and turn on night light") else { panic!() };
        assert_eq!((list.card, list.evidence), (None, Evidence::Likely));
        assert_eq!(list.title, "Mute the sound\nTurn the night light on");
        let argv = |action: &Action| match action {
            Action::Cmd { argv } => argv.join(" "),
            other => format!("{other:?}"),
        };
        assert_eq!(list.actions.iter().map(argv).collect::<Vec<_>>(), ["audio output muted on", "toggle nightlight on"]);

        for (request, titles) in [
            ("hide the bar, mute, lock", "Hide the bar\nMute the sound\nLock the screen"),
            // What the box has to be gone for comes last.
            ("lock the screen and mute the sound", "Mute the sound\nLock the screen"),
            ("open firefox and mute the sound", "Mute the sound\nOpen Firefox"),
            ("open firefox and cat videos", "Open Firefox\nOpen Cat Videos"),
            ("go to workspace 4 and open firefox", "Go to workspace 4\nOpen Firefox"),
            ("please mute the sound and then lock the screen, thanks", "Mute the sound\nLock the screen"),
            // The second has no verb of its own.
            ("turn off night light and bluetooth", "Turn the night light off\nTurn Bluetooth off"),
            ("turn off night light, wifi and bluetooth", "Turn the night light off\nTurn Wi-Fi off\nTurn Bluetooth off"),
            ("mute the mic and the sound", "Mute the microphone\nMute the sound"),
            ("mute the sound and bluetooth", "Mute the sound\nOpen the Bluetooth panel"),
            // One that could mean something else, beside another thing.
            ("no sound and turn on night light", "Mute the sound\nTurn the night light on"),
            ("louder and hide the bar", "Turn the volume up\nHide the bar"),
            ("louder, louder", "Turn the volume up\nTurn the volume up"),
            ("louder please, turn up the volume", "Turn the volume up"),
            // Twice as far, and no further.
            ("volume up, volume up", "Turn the volume up\nTurn the volume up"),
            ("volume up, up, up", "Turn the volume up\nTurn the volume up\nTurn the volume up"),
            ("mute the sound, mute the sound and hide the bar", "Mute the sound\nHide the bar"),
            ("mute the sound and mute", "Mute the sound"),
        ] {
            let Read::One(list) = made(request) else { panic!("{request}: {}", short(request)) };
            assert_eq!(list.title, titles, "{request}");
            assert_eq!(list.actions.len(), titles.lines().count(), "{request}");
        }
    }

    #[test]
    fn a_list_with_one_unknown_part_goes_to_the_model() {
        all_are(&[
            ("mute the sound and order a pizza", "no"),
            ("turn off the wifi and the lights", "no"),
            ("open files and mute the sound", "no"),
            ("go to workspace 14 and mute the sound", "no"),
            // That is not the window that is in use now.
            ("open firefox and make this window full screen", "no"),
            // The first is a complaint.
            ("no sound, volume up", "no"),
            ("no sound", "sound.mute Likely"),
            ("no sonud, volume up", "no"),
            // Both of these cannot be.
            ("volume at 30 and volume at 50", "no"),
            ("volume at 30 and 50", "no"),
            ("move the bar to the top and left", "no"),
            ("mute the sound and unmute the sound", "no"),
            ("turn on bluetooth and turn off bluetooth", "no"),
            // Where that window should open is not said.
            ("open firefox and go to workspace 4", "no"),
            ("lock the screen and open the bluetooth panel", "no"),
            // An answer is no change.
            ("mute the sound and what song is this", "no"),
            // A whole request is not taken apart.
            ("search for cats and dogs", "open.search=cats and dogs Whole"),
        ]);
    }

    #[test]
    fn courtesy_changes_nothing() {
        for (request, wanted) in [
            ("mute the sound", "sound.mute Whole"),
            ("full screen", "window.full Likely"),
            ("workspace 4", "ws.go=4 Whole"),
        ] {
            for polite in [
                "{}",
                "please {}",
                "{} please",
                "Can you {}?",
                "could you please {} for me?",
                "hey makase, {}",
                "Hey, {}!",
                "ok now {} right now, thank you",
                "I'd like to {}",
                "I\u{2019}d like to {}",
                "let's just {}",
                "I need to {} now please.",
                "pls {}",
                "{} plz",
                "can u {} asap",
                "i wanna {}, thx",
                "yo, {}",
                "help me {}",
            ] {
                let request = polite.replace("{}", request);
                assert_eq!(short(&request), wanted, "{request}");
            }
        }
        all_are(&[
            // Words of the user's own stay when nothing else is left.
            ("search for thank you", "open.search=thank you Whole"),
            ("search for cats please", "open.search=cats Whole"),
            // These could be part of the text.
            ("google apocalypse now", "open.search=apocalypse now Whole"),
            ("please google apocalypse now, thanks", "open.search=apocalypse now Whole"),
            ("search for a gift for me", "open.search=a gift for me Whole"),
            // Here "now" makes an order of it.
            ("lights out now please", "lock Whole"),
            ("lights out please", "lock Likely"),
            ("please", "no"),
            ("hey", "no"),
            // These say something.
            ("always mute the sound", "no"),
            ("mute the sound again", "no"),
            ("mute all the sound", "no"),
        ]);
    }

    #[test]
    fn a_site_may_come_last() {
        for (request, search) in [
            ("play some jazz on youtube", Some("search youtube for some jazz")),
            ("Watch Cat Videos on YouTube!", Some("search youtube for Cat Videos")),
            ("show me \u{130}stanbul on youtube", Some("search youtube for \u{130}stanbul")),
            ("play on youtube", None),
            ("youtube", None),
            ("play jazz on youtube and lock the screen", None),
            ("play jazz and lock the screen on youtube", None),
        ] {
            assert_eq!(on_youtube(request).as_deref(), search, "{request}");
        }
    }

    #[test]
    fn what_is_only_told_is_passed_over() {
        all_are(&[
            ("turn off bluetooth, i have a cable", "bt.off Likely"),
            ("It's late. Lock the screen.", "lock Likely"),
            ("lock the screen because i am leaving", "lock Likely"),
            ("the room is dark so turn on night light", "night.on Likely"),
            ("good night, lock", "lock Likely"),
            // What "it" is stands in the first part.
            ("i think the bar is ugly, hide it", "bar.hide Likely"),
            ("the mic is open, mute it", "mic.mute Likely"),
            ("the bar is over the dock, hide it", "no"),
            // A wish, a time or a condition is no remark.
            ("turn off bluetooth, i want to sleep", "no"),
            ("lock the screen, i am leaving at 7", "no"),
            ("mute the sound but not the mic", "no"),
            ("the song is over, when it is mute the sound", "no"),
            // "Louder" alone could be for anything.
            ("the battery is old, louder", "no"),
            // Nobody locks a screen to write something down.
            ("i want to write something down, lock the screen", "no"),
            // Nothing is asked for.
            ("it is late, the room is dark", "no"),
        ]);
    }

    #[test]
    fn what_is_wrong_and_then_fix_it() {
        let card = |request: &str| match read(request, &Kit::new().here()) {
            Read::One(reading) => format!("{} {:?}", reading.card.map_or("list", |card| card.id), reading.evidence),
            _ => "no".into(),
        };
        for (request, wanted) in [
            ("the screen is too orange, turn that off", "night.off Likely"),
            ("the wifi isn't working, fix it", "wifi.restart Likely"),
            ("there's no sound at all, restart the audio", "sound.restart Likely"),
            ("this app is frozen, kill it", "window.kill Likely"),
            // That would turn nothing off.
            ("it's too dark, turn it off", "no"),
            ("move this to workspace 3 and go there", "list Likely"),
            ("go there", "no"),
        ] {
            assert_eq!(card(request), wanted, "{request}");
        }
    }

    #[test]
    fn a_question_mark_asks() {
        all_are(&[
            ("bluetooth on?", "bt.on Likely"),
            ("could you turn bluetooth on?", "no"),
            ("could you turn on bluetooth?", "bt.on Whole"),
            ("what song is this?", "music.what Whole"),
        ]);
    }

    #[test]
    fn a_theme_with_a_slip_is_likely() {
        all_are(&[("use tokyo night", "theme.set=Tokyo Night Whole"), ("use tokyonight theme", "theme.set=Tokyo Night Likely")]);
    }

    /// Times reading with 150 phrases. Run it by name on a machine that is idle:
    /// `cargo test --release reading_takes -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement"]
    fn reading_takes_under_a_millisecond() {
        let find = |id: &str| CARDS.iter().find(|card| card.id == id);
        let many: Vec<Phrase> = PHRASES.repeat(4).lines().filter_map(|line| phrase::read(line, &find).pop()?.ok()).take(150).collect();
        assert_eq!(many.len(), 150);
        let mut kit = desktop();
        kit.apps = Shelf::of((0..300).map(|n| app(&format!("{n}.desktop"), &format!("Program Number {n}"))).collect());
        let here = kit.here();
        for request in [
            "mute the sound",
            "could you please make this windw full screen for me",
            "search for a long list of words that nobody has in a name",
            "mute the sound, turn off bluetooth, hide the bar and go to workspace 4",
            "what does the man in the red coat want from the two of us tonight",
        ] {
            let mut took: Vec<f64> = (0..200)
                .map(|_| {
                    let start = std::time::Instant::now();
                    std::hint::black_box(read_with(&many, request, &here));
                    start.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            took.sort_by(f64::total_cmp);
            println!("{:.3} ms median, {:.3} ms at most: {request}", took[100], took[199]);
            assert!(took[100] < 1.0, "{request}");
        }
    }

    fn reading(request: &str) -> Option<(Vec<Action>, Evidence)> {
        match read(request, &Kit::new().here()) {
            Read::One(reading) => Some((reading.actions, reading.evidence)),
            Read::No => None,
            other => panic!("{request}: {other:?}"),
        }
    }

    #[test]
    fn a_phrase_of_a_deed_gives_its_action() {
        let flip = Action::Do {
            card: "test.flip".into(),
            with: Vec::new(),
            on: None,
        };
        assert_eq!(reading("Flip the test switch."), Some((vec![flip.clone()], Evidence::Whole)));
        assert_eq!(reading("flip it for the test"), Some((vec![flip], Evidence::Likely)));
        for no in ["", "flip", "flip the test switch twice", "don't flip the test switch"] {
            assert_eq!(reading(no), None, "{no}");
        }
    }

    #[test]
    fn a_line_of_words_says_what_was_read() {
        let kit = Kit::new();
        let line = |text: &str| told(text, &read(text, &kit.here()));
        assert_eq!(
            line("flip the test switch"),
            json!({ "text": "flip the test switch", "card": "test.flip", "evidence": "whole", "values": [], "actions": [{ "type": "do", "card": "test.flip", "with": [], "on": null }], "which": [], "out": null, "needs": null })
        );
        assert_eq!(
            line("nothing of this"),
            json!({ "text": "nothing of this", "card": null, "evidence": null, "values": null, "actions": null, "which": [], "out": null, "needs": null })
        );
        assert_eq!(line("turn the test switch")["needs"], "test.turn");
    }
}

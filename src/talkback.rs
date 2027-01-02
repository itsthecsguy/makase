//! What goes on from something Makase said: an answer to its question, or
//! "that's not what I wanted".

use crate::answer;
use crate::cards::{self, Card, Evidence, Here, Read, Reading, Slot, Value};
use crate::find::{self, Place, Row};
use crate::journal;
use crate::menu;
use crate::phrase::{self, Fits, Kind, Phrase, Said};
use crate::reader;
use crate::slash;
use crate::slot::{self, Took};
use crate::switch::Switch;
use crate::timers;
use serde_json::json;

/// A card with one slot that the request does not fill, such as which way for
/// "rotate the screen".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open {
    pub card: &'static Card,
    /// The other values, in the order of the card's slots.
    pub values: Vec<Value>,
    /// The place of the slot that is empty.
    pub empty: usize,
    /// The request itself. It may name the day, and the user may type on behind it.
    pub said: String,
}

impl Open {
    /// What the box asks for it.
    pub fn question(&self) -> &'static str {
        match (self.card.id, self.card.slots[self.empty].1) {
            ("power.later", Slot::Length) => "In how many minutes or hours?",
            ("timer.longer" | "timer.shorter" | "quiet.longer_by", Slot::Length) => "By how many minutes?",
            (_, Slot::Length) => "For how long?",
            (_, Slot::Clock) => "At what time?",
            (_, Slot::Turn) => "Which way?",
            (_, Slot::Side) => "Which side?",
            (_, Slot::Size) => "Which size?",
            (_, Slot::Area) => "How wide and how high, in pixels?",
            (_, Slot::Pixels { .. }) => "How many pixels?",
            (_, Slot::Rate) => "How many Hz?",
            (_, Slot::City) => "Which city?",
            (_, Slot::App) => "Which app?",
            ("ws.go", _) => "Which workspace?",
            (_, Slot::Number { .. } | Slot::Percent { .. }) => "What number?",
            _ => "Which one?",
        }
    }
}

/// The card whose `ask` phrase a request is. `reader` asks this when nothing
/// else fits. Two cards are none, because nobody could answer for both.
pub fn needs(phrases: &[Phrase], request: &str, here: &Here) -> Read {
    let asks: Vec<&Phrase> = phrases.iter().filter(|phrase| phrase.kind == Kind::Ask).collect();
    if asks.is_empty() {
        return Read::No;
    }
    let words = reader::words_of(request);
    for way in reader::bare(&words) {
        let said = Said::new(way.words, here);
        let mut found: Vec<Open> = Vec::new();
        for phrase in &asks {
            match phrase::every(phrase, &said, false).pop() {
                Some(Fits::Yes(fit)) => found.extend(phrase.empty.map(|empty| Open {
                    card: phrase.card,
                    values: fit.values,
                    empty,
                    said: request.to_string(),
                })),
                Some(Fits::Out(why)) => return Read::Out(why),
                None => {}
            }
        }
        found.dedup();
        match found.len() {
            0 => {}
            1 => return Read::Needs(found.remove(0)),
            _ => return Read::No,
        }
    }
    Read::No
}

/// "Close an app" and "go to a workspace", which name the kind of thing and not the
/// one. Without this "an app" would be the window in use.
pub fn unnamed(request: &str) -> Option<Open> {
    const SAYS: &[(&str, &[&str], &[&str])] = &[
        (
            "open.app",
            &["open", "start", "launch", "run"],
            &["an app", "a app", "some app", "an application", "a program"],
        ),
        (
            "close.app",
            &["close", "quit", "exit", "end"],
            &["an app", "a app", "some app", "an application", "a program", "1 of my apps", "1 of the apps"],
        ),
        (
            "ws.go",
            &["switch", "switch to", "change", "change to", "go to", "pick", "choose"],
            &[
                "workspace",
                "workspaces",
                "a workspace",
                "the workspace",
                "my workspace",
                "a different workspace",
                "another workspace",
            ],
        ),
    ];
    let words = reader::words_of(request);
    let words: Vec<String> = reader::bare(&words)[0].words.iter().map(|word| phrase::plain(word)).collect();
    let line = words.join(" ");
    let is = |(_, verbs, things): &&(&str, &[&str], &[&str])| {
        let things = |rest: &str| things.contains(&rest.trim_start());
        verbs.iter().any(|verb| line.strip_prefix(verb).is_some_and(things))
    };
    let (id, ..) = SAYS.iter().find(is)?;
    Some(Open {
        card: cards::find(id)?,
        values: Vec::new(),
        empty: 0,
        said: request.to_string(),
    })
}

/// Whether the words alone are only a value, such as "40", "60 percent" or "14 px".
/// Without the question before it nobody knows what that is for.
fn is_a_value(words: &[&str]) -> bool {
    const UNITS: &[&str] = &["percent", "px", "pixels", "points", "pt", "%"];
    let is_number = |word: &str| word.trim_end_matches(['%', 'x']).trim_end_matches("px").parse::<f64>().is_ok() || slot::number_word(&word.to_lowercase()).is_some();
    match words {
        [number] => is_number(number),
        [number, unit] => is_number(number) && UNITS.contains(&unit.to_lowercase().as_str()),
        _ => false,
    }
}

/// The request `said` with the answer to what was asked about it: "set the volume"
/// and "40". The model asks such things in words of its own. `None` if the words are
/// no answer to it.
pub fn completed(answer: &str, said: &str, here: &Here) -> Option<Completed> {
    const LEADS: &[&str] = &["to", "the", "make", "set", "it", "at", "use"];
    const WAYS: &[&str] = &[
        "up", "down", "on", "off", "mute", "higher", "lower", "louder", "quieter", "bigger", "smaller", "brighter", "darker",
    ];
    const VERBS: &[&str] = &["set", "change", "switch", "adjust", "turn", "make", "use", "pick", "choose", "the", "my"];
    if slash::is(answer) {
        return None;
    }
    let words = reader::words_of(answer);
    let words = reader::bare(&words)[0].words;
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(word)).collect();
    let leads = plain.iter().take_while(|word| LEADS.contains(&word.as_str())).count();
    let words = &words[leads.min(words.len().saturating_sub(1))..];
    if words.is_empty() || words.len() > 4 {
        return None;
    }
    // "No do not disturb for now" says what should not be, and that is no value.
    if ["no", "not", "dont", "never", "without"].contains(&phrase::plain(words[0]).as_str()) {
        return None;
    }
    // "Mute the sound" and "open Firefox" are requests of their own.
    let is_whole = |text: &str| matches!(reader::read(text, here), Read::One(reading) if reading.evidence == Evidence::Whole);
    let value = words.join(" ");
    let is_value = is_a_value(words);
    if !is_value && is_whole(answer) {
        return None;
    }
    let said = said.trim_end_matches(['.', '!', '?', ' ']);
    let names = reader::words_of(said);
    let thing = names[names.iter().take_while(|word| VERBS.contains(&phrase::plain(word).as_str())).count()..].join(" ");
    let to = format!("{said} to {value}");
    let way = WAYS
        .contains(&value.to_lowercase().as_str())
        .then(|| [format!("{thing} {value}"), format!("{value} the {thing}"), format!("make the {thing} {value}")]);
    let ways = way
        .into_iter()
        .flatten()
        .chain([to.clone(), format!("{said} {value}"), format!("{thing} {value}"), format!("{} {value}", names[0])]);
    let found = ways.filter(|_| !thing.is_empty()).find_map(|text| match reader::read(&text, here) {
        Read::One(reading) if !reading.actions.is_empty() => Some(Read::One(Reading {
            evidence: Evidence::Likely,
            ..reading
        })),
        Read::Out(why) if is_value => Some(Read::Out(why)),
        _ => None,
    });
    // "German" alone is nothing that a card knows either.
    const OTHER: &[&str] = &[
        "undo", "help", "what", "why", "how", "when", "where", "who", "which", "is", "are", "ok", "okay", "yes", "hi", "hello", "thanks",
    ];
    let is_name = || words.len() < 3 && !reader::starts_an_order(words[0]) && !OTHER.contains(&phrase::plain(words[0]).as_str()) && reader::read(answer, here) == Read::No;
    found.map(Completed::Read).or_else(|| (is_value || is_name()).then_some(Completed::Asks(to)))
}

/// What an answer makes of the request before it.
pub enum Completed {
    Read(Read),
    /// No card reads it, so it goes to the model in these words.
    Asks(String),
}

/// The card of `open` with the words of this request in its empty slot. `None`
/// for a request that is no answer to the question.
pub fn goes_on(request: &str, open: Option<&Open>, here: &Here) -> Option<Read> {
    let open = open.filter(|open| behind(request, open).is_none())?;
    answered(request, open, here)
        .or_else(|| is_vague(request, open).then(|| Read::Needs(open.clone())))
        .or_else(|| would_open(request, open, here).then(|| Read::Out("Makase found no app by that name to close.".into())))
}

/// True for "the terminal" after "close an app". Alone it opens one, which is the
/// opposite of what was asked for.
fn would_open(request: &str, open: &Open, here: &Here) -> bool {
    let words = reader::words_of(request);
    let is_opening = |reading: &Reading| reading.card.is_some_and(|card| card.id.starts_with("open."));
    open.card.id == "close.app"
        && words.first().is_some_and(|word| !reader::starts_an_order(word))
        && matches!(reader::read(request, here), Read::One(reading) if is_opening(&reading))
}

/// True for an answer that does not say enough, such as "until lunch" and "the other
/// way". Makase asks once more, because alone these would be about something else.
fn is_vague(request: &str, open: &Open) -> bool {
    let words = reader::words_of(request);
    let words: Vec<String> = reader::bare(&words)[0].words.iter().map(|word| phrase::plain(word)).collect();
    match open.card.slots[open.empty].1 {
        Slot::Length | Slot::Clock => (2..5).contains(&words.len()) && ["until", "till", "til"].contains(&words[0].as_str()),
        Slot::Turn | Slot::Side => {
            ["the other way", "other way", "the other way around", "the other way round", "the other side", "other side"].contains(&words.join(" ").as_str())
        }
        _ => false,
    }
}

/// True for words that only take the request back that Makase asked about.
pub fn drops_it(request: &str) -> bool {
    const SAYS: &[&str] = &[
        "never mind",
        "nevermind",
        "nvm",
        "forget it",
        "forget that",
        "forget about it",
        "cancel",
        "cancel that",
        "cancel it",
        "nothing",
        "no",
        "nope",
        "no thanks",
        "nah",
        "leave it",
    ];
    let words = reader::words_of(request);
    SAYS.contains(&words.iter().map(|word| phrase::plain(word)).collect::<Vec<_>>().join(" ").as_str())
}

/// "And in Tokyo" and "what about Tokyo" after the time in London.
pub fn asks_on(request: &str, told: &Open, here: &Here) -> Option<Read> {
    const LEADS: &[&[&str]] = &[
        &["and", "what", "about"],
        &["and", "how", "about"],
        &["what", "about"],
        &["how", "about"],
        &["and"],
        &["in"],
    ];
    let words = reader::words_of(request);
    let small: Vec<String> = words.iter().map(|word| phrase::plain(word)).collect();
    let small: Vec<&str> = small.iter().map(String::as_str).collect();
    let lead = LEADS.iter().find(|lead| small.starts_with(lead) && small.len() > lead.len())?;
    answered(&words[lead.len()..].join(" "), told, here)
}

/// The same for an answer that stands behind the question: "shut down later 10
/// minutes". The box leaves the words there. The cards read all of it first.
pub fn typed_on(request: &str, open: Option<&Open>, here: &Here) -> Option<Read> {
    let open = open?;
    answered(&behind(request, open)?, open, here)
}

/// What stands behind the words of the question, if the request starts with them.
fn behind(request: &str, open: &Open) -> Option<String> {
    rest_of(request, &open.said)
}

fn rest_of(request: &str, said: &str) -> Option<String> {
    let (said, words) = (reader::words_of(said), reader::words_of(request));
    let is_same = |(one, other): (&&str, &&str)| phrase::plain(one) == phrase::plain(other);
    (words.len() > said.len() && said.iter().zip(&words).all(is_same)).then(|| words[said.len()..].join(" "))
}

fn answered(request: &str, open: &Open, here: &Here) -> Option<Read> {
    /// "Turn it to the left", "in 10 minutes", "make it 60".
    const LEADS: &[&str] = &[
        "no", "to", "the", "at", "in", "on", "for", "by", "until", "till", "turn", "rotate", "flip", "make", "set", "it",
    ];
    let (_, slot) = open.card.slots[open.empty];
    // A text takes everything, and nobody could go on to something else.
    if slot == Slot::Text || slash::is(request) {
        return None;
    }
    let words = reader::words_of(request);
    let words = reader::bare(&words)[0].words;
    let other = other_card(open.card.id).and_then(cards::find);
    let leads = words.iter().take_while(|word| LEADS.contains(&phrase::plain(word).as_str())).count();
    for at in 0..=leads.min(words.len().saturating_sub(1)) {
        let words = &words[at..];
        let first = words.first().map(|word| phrase::plain(word)).unwrap_or_default();
        // "At 10" is no answer of 10 minutes, and "in 10" none of 10 o'clock.
        let is_other = match slot {
            Slot::Length => ["at", "until", "till", "by"].contains(&first.as_str()),
            // An alarm is "for 7" as well.
            Slot::Clock => first == "in" || first == "for" && open.card.id != "wake.at",
            _ => false,
        };
        // "At what time?" and "60" is a slip, and not an hour.
        let is_number = |words: &[&str]| matches!(words, [word] if word.parse::<f64>().is_ok());
        let other = other.filter(|_| is_other || slot != Slot::Clock || !is_number(words));
        // "Wake me at 7" is a time for waking and for nothing else.
        let is_waking = open.card.id != "wake.at" && ["wake", "get", "me", "be", "am", "up"].contains(&first.as_str());
        if is_waking {
            return None;
        }
        let cards = [Some(open.card).filter(|card| !is_other || card.id == "wake.at"), other];
        for card in cards.into_iter().flatten() {
            let slot = card.slots[if card.id == open.card.id { open.empty } else { 0 }].1;
            for words in ways_to_say(card, slot, &words[usize::from(is_other && card.id != "wake.at")..], &open.said) {
                let values = match slot::take(slot, &words, here) {
                    Took::No => continue,
                    Took::Yes(value) => vec![value],
                    Took::Which(values) => values,
                    Took::Out => return Some(Read::Out(slot::range(slot, card.things))),
                    Took::Says(why) => return Some(Read::Out(why)),
                };
                return Some(filled(card, open, values, here));
            }
        }
        if is_other {
            return None;
        }
    }
    None
}

/// The one of `readings` that an answer to "which one?" names: "left", "the bath
/// speaker", "the second one" or "in California". The user picked it in words that
/// the rows do not have, so the plan is to be read first.
pub fn chosen(request: &str, readings: &[Reading]) -> Option<Reading> {
    const SMALL: &[&str] = &[
        "the", "a", "on", "in", "to", "from", "at", "of", "with", "one", "1", "please", "it", "that", "my", "i", "mean", "meant", "no", "use", "pick", "take", "number", "and",
    ];
    const PLACES: &[(&str, usize)] = &[("first", 0), ("1st", 0), ("second", 1), ("2nd", 1), ("third", 2), ("3rd", 2), ("fourth", 3), ("4th", 3)];
    if slash::is(request) {
        return None;
    }
    let words = reader::words_of(request);
    let typed = reader::bare(&words)[0].words;
    let words: Vec<String> = typed.iter().map(|word| phrase::plain(word)).collect();
    let told: Vec<&str> = words.iter().map(String::as_str).filter(|word| !SMALL.contains(word)).collect();
    let picked = |reading: &Reading| Reading {
        evidence: Evidence::Likely,
        ..reading.clone()
    };
    let place = match told[..] {
        // `plain` makes digits of "first" and "two".
        [] if words.iter().any(|word| word == "1") => Some(0),
        ["last"] => Some(readings.len() - 1),
        [word] => word
            .parse::<usize>()
            .ok()
            .map(|n| n.wrapping_sub(1))
            .or_else(|| PLACES.iter().find(|(name, _)| *name == word).map(|(_, at)| *at)),
        _ => None,
    };
    if let Some(reading) = place.and_then(|at| readings.get(at)) {
        return Some(picked(reading));
    }
    let names = |reading: &Reading| {
        let title: Vec<String> = reading.title.split(|c: char| !c.is_alphanumeric()).map(phrase::plain).collect();
        told.iter().all(|word| title.iter().any(|said| said == word))
    };
    let mut named = readings.iter().filter(|reading| !told.is_empty() && names(reading));
    if let (Some(one), None) = (named.next(), named.next()) {
        return Some(picked(one));
    }
    // A country or a state has the time zone of its city.
    let front = typed.iter().take_while(|word| ["in", "the", "one"].contains(&phrase::plain(word).as_str())).count();
    let zones = match crate::facts::city(&typed[front..]) {
        Took::Yes(zone) => vec![zone],
        Took::Which(zones) => zones,
        _ => Vec::new(),
    };
    let is_there = |reading: &&Reading| reading.values.iter().any(|value| zones.iter().any(|zone| zone.id == value.id));
    let mut there = readings.iter().filter(is_there);
    there.next().filter(|_| there.next().is_none()).map(picked)
}

/// The same for an answer that stands behind the request: "portrait mode left".
pub fn chosen_behind(request: &str, said: &str, readings: &[Reading]) -> Option<Reading> {
    chosen(&rest_of(request, said)?, readings)
}

/// A request for a reminder with the time that answers "In how many minutes?".
/// `None` for words that are no time, which are a request of their own.
pub fn with_its_time(said: &str, answer: &str) -> Option<String> {
    let words = reader::words_of(answer);
    let words = reader::bare(&words)[0].words;
    let first = words.first().map(|word| phrase::plain(word))?;
    let is_for = |list: &[&str]| list.contains(&first.as_str());
    let rest = &words[usize::from(is_for(&["in", "for", "at", "by"])).min(words.len() - 1)..];
    let is_number = matches!(rest, [word] if word.parse::<u32>().is_ok() || slot::number_word(&word.to_lowercase()).is_some());
    let said = said.trim_end_matches(['.', '!', '?', ' ']);
    let rest = rest.join(" ");
    let long = if is_number { format!("{rest} minutes") } else { rest.clone() };
    let long_words: Vec<&str> = long.split(' ').collect();
    if !is_for(&["at", "by"]) && matches!(timers::length(&long_words), Took::Yes(_)) {
        return Some(format!("{said} in {long}"));
    }
    let time: Vec<&str> = rest.split(' ').collect();
    (!is_for(&["in"]) && matches!(timers::clock(&time), Took::Yes(_))).then(|| format!("{said} at {rest}"))
}

/// The card that does the same with a length for a time of day, or the other way
/// around. "For how long?" can get "until 5", and "at what time?" "in an hour".
fn other_card(id: &str) -> Option<&'static str> {
    const PAIRS: &[(&str, &str)] = &[("quiet.for", "quiet.for_until"), ("power.later", "power.later_at")];
    PAIRS.iter().find_map(|&(one, other)| match id {
        _ if id == one => Some(other),
        _ if id == other => Some(one),
        _ => None,
    })
}

/// The day that a question about the time names already, as `clock` reads it
/// behind a time. "Shut down tomorrow" and "11pm" is not today.
fn day_in(said: &str) -> Option<&'static str> {
    const DAYS: &[(&str, &str)] = &[
        ("tomorrow morning", "tomorrow morning"),
        ("early tomorrow", "tomorrow morning"),
        ("tomorrow afternoon", "tomorrow afternoon"),
        ("tomorrow evening", "tomorrow evening"),
        ("tomorrow night", "tomorrow night"),
        ("tomorrow", "tomorrow"),
        ("tonight", "tonight"),
        ("this morning", "this morning"),
        ("this afternoon", "this afternoon"),
        ("this evening", "this evening"),
        ("in the morning", "in the morning"),
    ];
    let said: Vec<String> = said.split(' ').map(phrase::plain).collect();
    let said = format!(" {} ", said.join(" "));
    DAYS.iter().find(|(day, _)| said.contains(&format!(" {day} "))).map(|(_, day)| *day)
}

/// The answer as it was typed, and with what the question makes clear.
fn ways_to_say<'a>(card: &Card, slot: Slot, words: &[&'a str], said: &str) -> Vec<Vec<&'a str>> {
    let is_number = matches!(words, [word] if word.parse::<f64>().is_ok() || slot::number_word(&word.to_lowercase()).is_some());
    let typed = || words.to_vec();
    match slot {
        Slot::Clock => times_to_say(card, words, said),
        Slot::Length if is_number => vec![typed(), [words, &["minutes"]].concat()],
        // Alone "max", "90" and "normal" could be about anything.
        Slot::Rate => vec![typed(), [&["rate"], words].concat()],
        Slot::Size => vec![typed(), [&["resolution"], words].concat()],
        Slot::Turn => vec![typed(), [&["screen"], words].concat()],
        _ => vec![typed()],
    }
}

fn times_to_say<'a>(card: &Card, words: &[&'a str], said: &str) -> Vec<Vec<&'a str>> {
    let names_a_day = words.iter().any(|word| ["tomorrow", "today", "tonight", "this"].contains(&phrase::plain(word).as_str()));
    let wakes = card.id == "wake.at";
    let days: &[&[&str]] = match day_in(said).filter(|_| !names_a_day) {
        None => &[&[]],
        // Nobody gets up at 18:00 for a "6".
        Some("tomorrow") if wakes => &[&["tomorrow", "morning"], &["tomorrow"]],
        Some("tomorrow") => &[&["tomorrow"]],
        Some("tomorrow morning") => &[&["tomorrow", "morning"], &["tomorrow"]],
        Some("tomorrow afternoon") => &[&["tomorrow", "afternoon"], &["tomorrow"]],
        Some("tomorrow evening") => &[&["tomorrow", "evening"], &["tomorrow"]],
        Some("tomorrow night") => &[&["tomorrow", "night"], &["tomorrow"]],
        Some("tonight") => &[&["tonight"], &[]],
        Some("this morning") => &[&["this", "morning"], &[]],
        Some("this afternoon") => &[&["this", "afternoon"], &[]],
        Some("this evening") => &[&["this", "evening"], &[]],
        Some(_) => &[&["in", "the", "morning"], &[]],
    };
    // "7" is 7 in the morning for somebody who wants to wake up.
    let fronts: &[&[&str]] = if wakes {
        &[&["me", "up", "at"], &["me", "up"], &["me", "up", "in"], &[], &["at"]]
    } else {
        &[&[], &["at"]]
    };
    let ways = days.iter().flat_map(|day| fronts.iter().map(move |front| [*front, words, *day].concat()));
    let more = [&["me", "up"], words, &["minutes"]].concat();
    ways.chain((wakes && words.len() == 2).then_some(more)).collect()
}

/// The card with each of these values in its empty slot. The user said only half
/// of it, so the plan is to be read first.
fn filled(card: &'static Card, open: &Open, values: Vec<Value>, here: &Here) -> Read {
    let act = |value: Value| {
        let mut all = if card.id == open.card.id { open.values.clone() } else { Vec::new() };
        all.insert(open.empty.min(all.len()), value);
        cards::act(card, all, Evidence::Likely, here)
    };
    let mut readings = Vec::new();
    for value in values {
        match act(value) {
            Ok(reading) => readings.push(reading),
            Err(why) => return Read::Out(why),
        }
    }
    match readings.len() {
        1 => Read::One(readings.remove(0)),
        _ => Read::Which(readings),
    }
}

/// The event for a request that says something is wrong and names no change, and
/// the rows in it with what they do.
pub fn answers(request: &str, here: &Here) -> Option<(serde_json::Value, Vec<Row>)> {
    let words = reader::words_of(request);
    let words: Vec<String> = reader::bare(&words)[0].words.iter().map(|word| phrase::plain(word)).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).filter(|word| !word.is_empty()).collect();
    if is_a_regret(&words) {
        return Some((answer::answer(&last_change(here)), Vec::new()));
    }
    let (text, rows) = help(request, &words, here)?;
    let event = json!({ "event": "question", "text": text, "rows": rows });
    (!rows.is_empty()).then_some((event, rows))
}

/// True for words that only say that the last change was not wanted.
fn is_a_regret(words: &[&str]) -> bool {
    const NOT: &[&str] = &[
        "not",
        "thats not",
        "that is not",
        "that isnt",
        "that was not",
        "that wasnt",
        "this is not",
        "this isnt",
        "this was not",
        "its not",
        "it is not",
        "it was not",
    ];
    const WANTED: &[&str] = &[
        "what i wanted",
        "what i want",
        "what i meant",
        "what i asked for",
        "what i asked",
        "what i said",
        "it",
        "right",
    ];
    const IS: &[&str] = &["", "thats", "that is", "that was", "this is", "this was", "it was", "you did"];
    // `plain` makes a digit of "one".
    const WRONG: &[&str] = &["wrong", "the wrong 1", "the wrong thing", "a mistake"];
    const WHOLE: &[&str] = &[
        "oops",
        "whoops",
        "wrong 1",
        "not that 1",
        "not this 1",
        "i didnt want that",
        "i didnt want this",
        "i did not want that",
        "i didnt mean that",
        "i did not mean that",
        "i didnt mean to do that",
        "i didnt ask for that",
        "i did not ask for that",
        "you got it wrong",
    ];
    const LEADS: &[&str] = &["no", "wait", "hmm", "oh", "oops", "whoops"];
    // "That's wrong, undo it" is for the box to do, and it knows only "undo".
    let ends: &[&[&str]] = &[&["undo", "it"], &["undo", "that"], &["undo", "this"], &["undo"]];
    let words = ends.iter().find_map(|end| words.strip_suffix(*end)).filter(|rest| !rest.is_empty()).unwrap_or(words);
    let leads = words.iter().take_while(|word| LEADS.contains(word)).count().min(words.len().saturating_sub(1));
    let line = words[leads..].join(" ");
    let says = |starts: &[&str], ends: &[&str]| starts.iter().any(|start| line.strip_prefix(start).is_some_and(|rest| ends.contains(&rest.trim_start())));
    WHOLE.contains(&line.as_str()) || says(NOT, WANTED) || says(IS, WRONG)
}

/// A session never undoes, so this only says how to.
fn last_change(here: &Here) -> String {
    let Some(last) = journal::changes(here.paths).pop() else {
        return "Makase has changed nothing that it could take back.".into();
    };
    let did = last.summary.lines().collect::<Vec<_>>().join(", ");
    match last.ways().iter().any(journal::Way::goes_back) {
        true => format!("The last change was \"{did}\". To take it back, type undo."),
        false => format!("The last change was \"{did}\". Makase has no undo for it."),
    }
}

/// Small words around what is wrong.
const SMALL: &[&str] = &[
    "my", "the", "this", "a", "an", "is", "are", "its", "it", "so", "very", "really", "too", "super", "been", "has", "gotten", "getting", "got", "runs", "running", "feels",
];

/// Where to look for what is wrong, or for something Makase does not do. These are
/// rows to pick from and never a plan, because nobody said what to change.
fn help(request: &str, words: &[&str], here: &Here) -> Option<(&'static str, Vec<Row>)> {
    const CANNOT: &str = "Makase cannot do that itself. This may help.";
    let all = |lists: &[&[&str]]| words.iter().all(|word| lists.iter().any(|list| list.contains(word)));
    let any = |list: &[&str]| words.iter().any(|word| list.contains(word));
    let card = |id: &str| {
        cards::find(id)
            .and_then(|card| cards::act(card, Vec::new(), Evidence::Likely, here).ok())
            .map(|reading| Row::of(&reading))
    };

    const COMPUTER: &[&str] = &["computer", "laptop", "pc", "machine", "system", "desktop", "everything"];
    const SLOW: &[&str] = &["slow", "sluggish", "laggy", "lagging", "lags", "crawling"];
    const SINCE: &[&str] = &["today", "now", "lately", "again", "always", "suddenly", "sometimes", "since", "update"];
    if any(COMPUTER) && any(SLOW) && all(&[SMALL, COMPUTER, SLOW, SINCE]) {
        return Some(("This may show why, or help.", ["open.activity", "power.fast"].into_iter().filter_map(card).collect()));
    }
    const SOUND: &[&str] = &["sound", "audio"];
    const NONE: &[&str] = &["no", "theres", "there", "i", "have", "get", "hear", "dont", "any", "at", "all", "anymore", "coming", "out"];
    // "No sound for now" and "no sound please" are orders.
    let is_for_now = ["for now", "please", "pls"].iter().any(|end| request.to_lowercase().contains(end));
    if !is_for_now && any(SOUND) && any(&["no", "dont"]) && all(&[SMALL, SOUND, NONE]) {
        let is_muted = Switch::Speakers.is_on(here.sys) == Some(true);
        let rows = ["panel.sound", "sound.unmute", "sound.restart"].into_iter().filter(|id| is_muted || *id != "sound.unmute");
        return Some(("This may help.", rows.filter_map(card).collect()));
    }

    // Words of somebody who wants one of the things below to work. With any other
    // word, such as "remind" or "super", the request is about something else.
    const WANTS: &[&str] = &[
        "i",
        "im",
        "to",
        "on",
        "off",
        "with",
        "from",
        "for",
        "and",
        "how",
        "do",
        "can",
        "not",
        "no",
        "isnt",
        "wont",
        "cant",
        "cannot",
        "doesnt",
        "dont",
        "does",
        "set",
        "setup",
        "up",
        "add",
        "connect",
        "connected",
        "connecting",
        "pair",
        "see",
        "show",
        "showing",
        "work",
        "working",
        "works",
        "stopped",
        "broken",
        "use",
        "get",
        "new",
        "need",
        "want",
        "document",
        "file",
        "files",
        "page",
        "pdf",
        "photo",
        "photos",
        "picture",
        "pictures",
        "video",
        "videos",
        "send",
        "transfer",
        "copy",
        "turn",
        "switch",
        "enable",
        "disable",
        "check",
        "settings",
        "configure",
        "offline",
        "found",
        "will",
        "computer",
        "laptop",
    ];
    const PRINTER: &[&str] = &["printer", "printers", "print", "printing", "prints"];
    const FIREWALL: &[&str] = &["firewall", "ufw"];
    const PHONE: &[&str] = &["phone", "iphone", "android", "smartphone"];
    const PORT: &[&str] = &["open", "close", "port", "ports", "block", "blocks", "blocked", "blocking", "allow", "through", "in"];
    let about = |things: &[&str], more: &[&str]| any(things) && all(&[SMALL, WANTS, things, more]);
    let is_number = |word: &&&str| word.bytes().all(|byte| byte.is_ascii_digit());
    let ports: Vec<&str> = words.iter().filter(is_number).copied().chain(PORT.iter().copied()).collect();
    let rows = if about(PRINTER, &[]) {
        let settings = here.apps.all().iter().find(|app| app.id.contains("system-config-printer"));
        let settings = settings.and_then(|app| {
            let value = Value {
                id: app.id.clone(),
                says: app.name.clone(),
            };
            cards::act(cards::find("open.app")?, vec![value], Evidence::Likely, here).ok()
        });
        let page = page("faq#how-do-i-add-a-printer", "FAQ > How do I add a printer?");
        settings.iter().map(Row::of).chain([page]).collect()
    } else if about(FIREWALL, &ports) {
        let page = page("networking#the-firewall", "Networking > The firewall");
        entry("setup.security", here).into_iter().chain([page]).collect()
    } else if about(PHONE, &[]) {
        let page = page("guis#localsend", "GUIs > LocalSend");
        entry("trigger.share", here).into_iter().chain([page]).chain(card("panel.bluetooth")).collect()
    } else {
        return None;
    };
    // "Connect my phone" has a card, and that does it.
    (crate::read_cards(request, here) == Read::No).then_some((CANNOT, rows))
}

fn page(name: &str, title: &str) -> Row {
    Row {
        open: Some(format!("manual:{name}")),
        ..Row::new(Place::Manual, title.into())
    }
}

/// An entry of the menu, if this desktop has it.
fn entry(id: &str, here: &Here) -> Option<Row> {
    let (opens, path) = find::around(id, &menu::entries(here.paths))?;
    Some(Row {
        open: Some(format!("menu:{opens}")),
        ..Row::new(Place::Menu, path.join(" > "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;
    use crate::menu::tests::{with_menu, MENU_4_6};

    #[test]
    fn a_phrase_that_leaves_a_slot_empty_asks_for_it() {
        let kit = Kit::new();
        let read = |request: &str| reader::read(request, &kit.here());
        for request in ["turn the test switch", "please turn the test switch", "Turn my test switch now."] {
            let Read::Needs(open) = read(request) else { panic!("{request}: {:?}", read(request)) };
            assert_eq!(
                (open.card.id, open.values.len(), open.empty, open.question()),
                ("test.turn", 0, 0, "Which side?"),
                "{request}"
            );
        }
        // With the side it is an order, and with more words it is nothing.
        assert!(matches!(read("turn the test switch to the left"), Read::One(reading) if reading.card.unwrap().id == "test.turn"));
        assert_eq!(read("turn the test switch twice"), Read::No);
    }

    #[test]
    fn an_answer_completes_what_the_model_asked_about() {
        let kit = Kit::new();
        let said = |said: &str, answer: &str| match completed(answer, said, &kit.here()) {
            Some(Completed::Read(Read::One(reading))) => reading.title,
            Some(Completed::Read(other)) => format!("{other:?}"),
            Some(Completed::Asks(text)) => format!("model: {text}"),
            None => "no".into(),
        };
        for (request, answer, wanted) in [
            ("set the volume", "40", "Set the volume to 40%"),
            ("set the volume", "up", "Turn the volume up"),
            ("set the brightness", "60 percent", "Set the brightness to 60%"),
            ("set the brightness", "make it 60%", "Set the brightness to 60%"),
            ("make the corner size", "14", "model: make the corner size to 14"),
            ("restart it", "the wifi", "Restart Wi-Fi"),
            ("change the keyboard layout", "german", "model: change the keyboard layout to german"),
            ("set the volume", "undo", "no"),
            ("no alarm tomorrow", "no do not disturb for now", "no"),
            // These are requests of their own.
            ("set the volume", "mute the sound", "no"),
            ("set the volume", "dark mode", "no"),
            ("set the volume", "what is the weather like today", "no"),
            ("set the volume", "/help", "no"),
        ] {
            assert_eq!(said(request, answer), wanted, "{request}, {answer}");
        }
    }

    fn open(card: &str, slot: Slot) -> Open {
        // A card of a later piece, with the slot this is about.
        let slots: &'static [(&'static str, Slot)] = Box::leak(Box::new([("value", slot)]));
        let id: &'static str = Box::leak(card.to_string().into_boxed_str());
        let card = Card {
            id,
            title: "Do it {value}",
            slots,
            ..*cards::find("test.flip").unwrap()
        };
        Open {
            card: Box::leak(Box::new(card)),
            values: Vec::new(),
            empty: 0,
            said: "do it".into(),
        }
    }

    #[test]
    fn an_app_that_is_not_found_is_not_opened() {
        let kit = Kit::new();
        let open = unnamed("close an app").unwrap();
        let says = |answer: &str| match goes_on(answer, Some(&open), &kit.here()) {
            Some(Read::One(reading)) => reading.title,
            Some(Read::Out(why)) => why,
            other => format!("{other:?}"),
        };
        assert_eq!(says("firefox"), "Close Firefox");
        assert_eq!(says("terminal please"), "Makase found no app by that name to close.");
        assert_eq!(says("open the terminal"), "None");
        assert_eq!(says("mute"), "None");
    }

    #[test]
    fn an_answer_is_the_value_and_little_else() {
        let kit = Kit::new();
        let says = |open: &Open, request: &str| match goes_on(request, Some(open), &kit.here()) {
            Some(Read::One(reading)) => {
                assert_eq!(reading.evidence, Evidence::Likely, "{request}");
                reading.title
            }
            Some(Read::Out(why)) => why,
            other => format!("{other:?}"),
        };
        let side = open("any.side", Slot::Side);
        for request in ["left", "Left.", "to the left", "no, to the left please", "turn it to the left"] {
            assert_eq!(says(&side, request), "Do it left", "{request}");
        }
        let length = open("any.length", Slot::Length);
        for request in ["10 minutes", "for 10 minutes", "10", "in 10 minutes please"] {
            assert_eq!(says(&length, request), "Do it 10 minutes", "{request}");
        }
        assert_eq!(says(&length, "30 hours"), "That can be from 1 minute to 24 hours.");
        let number = open("any.number", Slot::Number { min: 1, max: 9 });
        assert_eq!(says(&number, "to 4"), "Do it 4");
        assert!(says(&number, "40").contains('9'), "the range");
        let clock = open("any.clock", Slot::Clock);
        for request in ["at 7 am", "7 am", "7:00 am"] {
            // It may name the day too.
            assert!(says(&clock, request).starts_with("Do it 07:00"), "{request}");
        }
        assert!(says(&open("wake.at", Slot::Clock), "7").starts_with("Do it "));
        for (open, request) in [
            (&side, "move the bar to the left"),
            (&side, "to the"),
            (&length, "/theme 10"),
            (&length, "volume 10"),
            (&number, "flip the test switch"),
        ] {
            assert_eq!(goes_on(request, Some(open), &kit.here()), None, "{request}");
        }
        assert_eq!(goes_on("anything", Some(&self::open("any.text", Slot::Text)), &kit.here()), None);
        assert_eq!(goes_on("left", None, &kit.here()), None);
    }

    /// The questions of the cards that ship, and what people say next.
    #[test]
    fn an_answer_keeps_what_the_question_said() {
        let kit = Kit::new();
        let says = |question: &str, request: &str| {
            let Read::Needs(open) = reader::read(question, &kit.here()) else { panic!("{question}") };
            let read = goes_on(request, Some(&open), &kit.here()).or_else(|| typed_on(request, Some(&open), &kit.here()));
            match read {
                Some(Read::One(reading)) => format!("{} {}", reading.card.unwrap().id, reading.values[0].says),
                Some(Read::Which(readings)) => format!("{} of them", readings.len()),
                Some(Read::Out(why)) => why,
                _ => "no".into(),
            }
        };
        for (question, request, wanted) in [
            // The day stands in the question alone.
            ("shut down tomorrow", "11pm", "power.later_at 23:00 tomorrow"),
            ("shut down tomorrow", "at 11pm", "power.later_at 23:00 tomorrow"),
            ("shut down tomorrow evening", "8", "power.later_at 20:00 tomorrow"),
            ("shut down tomorrow evening", "at 9 in the morning", "power.later_at 09:00 tomorrow"),
            ("do not disturb until tomorrow", "9", "quiet.for_until 09:00 tomorrow"),
            ("do not disturb until tomorrow", "until 9", "quiet.for_until 09:00 tomorrow"),
            ("wake me tomorrow", "6", "wake.at 06:00 tomorrow"),
            ("wake me tomorrow", "7:30", "wake.at 07:30 tomorrow"),
            ("wake me up early tomorrow", "at 5", "wake.at 05:00 tomorrow"),
            ("set an alarm for tomorrow", "tomorrow at 8", "wake.at 08:00 tomorrow"),
            ("set an alarm for tomorrow", "for 8", "wake.at 08:00 tomorrow"),
            // A length for a time, and a time for a length.
            ("do not disturb for a while", "10", "quiet.for 10 minutes"),
            ("do not disturb for a while", "two", "quiet.for 2 minutes"),
            ("do not disturb for a while", "an hour", "quiet.for 1 hour"),
            ("shut down later", "in 2 hours", "power.later 2 hours"),
            ("shut down later", "30 hours", "That can be from 1 minute to 24 hours."),
            ("shut down later", "tomorrow at 7 am", "power.later_at 07:00 tomorrow"),
            ("shut down tonight", "in 20 minutes", "power.later 20 minutes"),
            ("shut down tonight", "in 20", "power.later 20 minutes"),
            ("shut down tonight", "60", "no"),
            ("shut down later", "wake me at 7", "no"),
            ("shut down tonight", "wake me up at 7", "no"),
            ("do not disturb tonight", "get me up at 7", "no"),
            // Behind the question, where the box leaves the words.
            ("shut down later", "shut down later 10 minutes", "power.later 10 minutes"),
            ("Shut down later", "shut down later, in 10 minutes", "power.later 10 minutes"),
            ("wake me tomorrow", "wake me tomorrow at 6", "wake.at 06:00 tomorrow"),
            ("shut down later", "shut down later and open firefox", "no"),
            ("rotate the screen", "left", "screen.turn to the left"),
            ("rotate the screen", "90", "screen.turn to the left"),
            ("rotate the screen", "back to normal", "screen.turn upright"),
            ("rotate the screen", "portrait", "2 of them"),
            ("rotate the screen", "no", "no"),
            ("rotate the screen", "off", "no"),
            ("rotate the screen", "make it bigger", "no"),
        ] {
            assert_eq!(says(question, request), wanted, "{question}: {request}");
        }
        // Which one it is depends on the time of day, and not on which kind.
        for (question, request, card, time) in [
            ("shut down later", "at 10", "power.later_at", ":00"),
            ("do not disturb for a while", "until 5", "quiet.for_until", ":00"),
            ("shut down tonight", "11", "power.later_at", "23:00"),
            ("wake me up", "7", "wake.at", "07:00"),
            ("wake me up", "in 20 minutes", "wake.at", ":"),
            ("wake me up", "20 minutes", "wake.at", ":"),
        ] {
            let said = says(question, request);
            assert!(said.starts_with(card) && said.contains(time), "{question}: {request}: {said}");
        }
    }

    #[test]
    fn which_one_can_be_said_in_words() {
        let kit = Kit::new();
        let which = |question: &str| match reader::read(question, &kit.here()) {
            Read::Which(readings) => readings,
            other => panic!("{question}: {other:?}"),
        };
        let turns = which("turn the display sideways");
        let says = |read: Option<Reading>| {
            read.map_or("none".into(), |reading| {
                assert_eq!(reading.evidence, Evidence::Likely, "it is read before it runs");
                reading.values[0].says.clone()
            })
        };
        for (answer, wanted) in [
            ("left", "to the left"),
            ("to the left please", "to the left"),
            ("the right one", "to the right"),
            ("the first one", "to the left"),
            ("second", "to the right"),
            ("2", "to the right"),
            ("the last one", "to the right"),
            ("3", "none"),
            ("screen", "none"),
            ("the", "none"),
            ("move the bar to the left", "none"),
            ("/theme 1", "none"),
        ] {
            assert_eq!(says(chosen(answer, &turns)), wanted, "{answer}");
        }
        assert_eq!(says(chosen_behind("turn the display sideways, left", "turn the display sideways", &turns)), "to the left");
        assert_eq!(says(chosen_behind("turn the sound left", "turn the display sideways", &turns)), "none");
    }

    #[test]
    fn a_time_goes_behind_the_reminder_that_lacks_one() {
        for (answer, whole) in [
            ("20", Some("remind me to call Sam in 20 minutes")),
            ("in 20 minutes", Some("remind me to call Sam in 20 minutes")),
            ("in an hour", Some("remind me to call Sam in an hour")),
            ("at 5 pm", Some("remind me to call Sam at 5 pm")),
            ("make the bar red", None),
            ("open firefox", None),
        ] {
            assert_eq!(with_its_time("remind me to call Sam.", answer).as_deref(), whole, "{answer}");
        }
    }

    #[test]
    fn a_regret_names_the_last_change() {
        let kit = Kit::new();
        let says = |request: &str| {
            answers(request, &kit.here()).map(|(event, rows)| {
                assert!(rows.is_empty() && event["kind"] == "answer");
                event["text"].as_str().unwrap().to_string()
            })
        };
        assert_eq!(says("that's not what I wanted").unwrap(), "Makase has changed nothing that it could take back.");
        let undo = journal::Undo::Run { argv: vec!["theme".into()] };
        let add = |id: &str, summary: &str, undo: journal::Undo| {
            journal::record_applied(&kit.paths, journal::Entry::new(id.into(), summary, vec![undo.into()]), &[]).unwrap();
        };
        add("1", "Theme: Nord\nBar: left", undo);
        for request in [
            "that's not what I wanted",
            "No, that is not what I meant!",
            "that's wrong",
            "oops",
            "oops, that was a mistake",
            "I didn't want that",
            "wrong one",
            "not it",
            "not that one",
            "that's not right, undo it",
        ] {
            assert_eq!(
                says(request).unwrap(),
                "The last change was \"Theme: Nord, Bar: left\". To take it back, type undo.",
                "{request}"
            );
        }
        add("2", "Restart the sound", journal::Undo::None);
        assert!(says("oops").unwrap().ends_with("Makase has no undo for it."));
        for request in [
            "no",
            "that",
            "right",
            "not",
            "what i wanted",
            "that's wrong, make it blue",
            "turn it right",
            "i don't like this wallpaper",
            "what is wrong",
            "not now",
        ] {
            assert_eq!(says(request), None, "{request}");
        }
    }

    #[test]
    fn what_is_wrong_has_a_place_to_go() {
        let mut kit = Kit::new();
        kit.paths = with_menu(MENU_4_6);
        let rows = |request: &str| {
            let (event, rows) = answers(request, &kit.here())?;
            assert_eq!(
                (&event["event"], event.get("kind"), rows.len() <= find::ROWS),
                (&json!("question"), None, true),
                "{request}"
            );
            // The box can open each of them, or the session knows what it does.
            for row in &rows {
                assert!(row.open.as_deref().is_none_or(|open| find::opening(open, &kit.paths).is_ok()), "{row:?}");
                assert!(row.open.is_some() || !row.actions.is_empty(), "{row:?}");
            }
            Some(rows.into_iter().map(|row| row.card.or(row.open).unwrap()).collect::<Vec<_>>())
        };
        let (fast, sound) = (["open.activity", "power.fast"], ["panel.sound", "sound.restart"]);
        for request in ["my computer is slow", "This laptop is so slow!", "my pc is really laggy", "everything is slow today"] {
            assert_eq!(rows(request).unwrap(), fast, "{request}");
        }
        for request in ["there is no sound", "no sound", "I have no audio", "i don't hear any sound"] {
            assert_eq!(rows(request).unwrap(), sound, "{request}");
        }
        let (printer, phone) = (["manual:faq#how-do-i-add-a-printer"], ["menu:trigger.share", "manual:guis#localsend", "panel.bluetooth"]);
        for request in ["my printer doesn't work", "set up a printer", "I can't print"] {
            assert_eq!(rows(request).unwrap(), printer, "{request}");
        }
        for request in ["turn off the firewall", "the firewall blocks port 8080", "is the firewall on"] {
            assert_eq!(rows(request).unwrap(), ["menu:setup.security", "manual:networking#the-firewall"], "{request}");
        }
        for request in ["my phone isn't showing up", "get photos from my phone"] {
            assert_eq!(rows(request).unwrap(), phone, "{request}");
        }
        for request in [
            "my computer is slow, close firefox",
            "slow down the pointer",
            "make everything slow",
            "no sound in full screen",
            "no sound for now",
            "restart the sound",
            "print screen",
            "remind me to call the printer shop",
            "bind super p to the printer settings",
            "connect my phone",
        ] {
            assert_eq!(rows(request), None, "{request}");
        }
        // Muted is the first thing to look at.
        kit.sys
            .reply("omarchy audio output sink", "speaker")
            .reply("env LC_ALL=C pactl get-sink-mute speaker", "Mute: yes");
        assert_eq!(answers("no sound", &kit.here()).unwrap().1[1].card.as_deref(), Some("sound.unmute"));
    }
}

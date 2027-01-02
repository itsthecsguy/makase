//! What goes on from something Makase said: an answer to its question, or
//! "that's not what I wanted".

use crate::answer;
use crate::cards::{self, Card, Evidence, Here, Read, Slot, Value};
use crate::find::{self, Place, Row};
use crate::journal;
use crate::menu;
use crate::phrase::{self, Fits, Kind, Phrase, Said};
use crate::reader;
use crate::slash;
use crate::slot::{self, Took};
use crate::switch::Switch;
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
}

impl Open {
    /// What the box asks for it.
    pub fn question(&self) -> &'static str {
        match (self.card.id, self.card.slots[self.empty].1) {
            ("power.later", Slot::Length) => "In how many minutes or hours?",
            (_, Slot::Length) => "For how long?",
            (_, Slot::Clock) => "At what time?",
            (_, Slot::Turn) => "Which way?",
            (_, Slot::Side) => "Which side?",
            (_, Slot::Size) => "Which size?",
            (_, Slot::Rate) => "How many Hz?",
            (_, Slot::City) => "Which city?",
            (_, Slot::App) => "Which app?",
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

/// The card of `open` with the words of this request in its empty slot. `None`
/// for a request that is no answer to the question.
pub fn goes_on(request: &str, open: Option<&Open>, here: &Here) -> Option<Read> {
    /// "Turn it to the left", "in 10 minutes", "make it 60".
    const LEADS: &[&str] = &[
        "no", "to", "the", "at", "in", "on", "for", "by", "until", "till", "turn", "rotate", "flip", "make", "set", "it",
    ];
    let open = open.filter(|_| !slash::is(request))?;
    let (_, slot) = open.card.slots[open.empty];
    // A text takes everything, and nobody could go on to something else.
    if slot == Slot::Text {
        return None;
    }
    let words = reader::words_of(request);
    let words = reader::bare(&words)[0].words;
    let leads = words.iter().take_while(|word| LEADS.contains(&phrase::plain(word).as_str())).count();
    for at in 0..=leads.min(words.len().saturating_sub(1)) {
        for words in ways_to_say(open.card, slot, &words[at..]) {
            let values = match slot::take(slot, &words, here) {
                Took::No => continue,
                Took::Yes(value) => vec![value],
                Took::Which(values) => values,
                Took::Out => return Some(Read::Out(slot::range(slot, open.card.things))),
                Took::Says(why) => return Some(Read::Out(why)),
            };
            return Some(filled(open, values, here));
        }
    }
    None
}

/// The answer as it was typed, and with what the question makes clear.
fn ways_to_say<'a>(card: &Card, slot: Slot, words: &[&'a str]) -> Vec<Vec<&'a str>> {
    let is_number = matches!(words, [word] if word.parse::<f64>().is_ok());
    let more: Vec<Vec<&str>> = match slot {
        // "7" is 7 in the morning for somebody who wants to wake up.
        Slot::Clock if card.id == "wake.at" => return vec![[&["me", "up", "at"], words].concat(), words.to_vec(), [&["at"], words].concat()],
        Slot::Clock => vec![[&["at"], words].concat()],
        Slot::Length if is_number => vec![[words, &["minutes"]].concat()],
        Slot::Rate if is_number => vec![[words, &["hz"]].concat()],
        _ => Vec::new(),
    };
    [vec![words.to_vec()], more].concat()
}

/// The card with each of these values in its empty slot. The user said only half
/// of it, so the plan is to be read first.
fn filled(open: &Open, values: Vec<Value>, here: &Here) -> Read {
    let act = |value: Value| {
        let mut all = open.values.clone();
        all.insert(open.empty, value);
        cards::act(open.card, all, Evidence::Likely, here)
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
    if any(COMPUTER) && any(SLOW) && all(&[SMALL, COMPUTER, SLOW]) {
        return Some(("This may show why, or help.", ["open.activity", "power.fast"].into_iter().filter_map(card).collect()));
    }
    const SOUND: &[&str] = &["sound", "audio"];
    const NONE: &[&str] = &["no", "theres", "there", "i", "have", "get", "hear", "dont", "any", "at", "all", "anymore", "coming", "out"];
    // "No sound for now" is an order.
    let is_for_now = request.to_lowercase().contains("for now");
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
        }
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
        for request in ["my computer is slow", "This laptop is so slow!", "my pc is really laggy", "everything is slow"] {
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

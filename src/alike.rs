//! Which cards a request is like, by a table of words.
//!
//! `src/data/words.bin` gives each piece of a word 128 numbers. The mean of its
//! pieces is the place of a request, and two requests are alike when their
//! places point the same way. Each card has a few places: its title, its
//! phrases, and the everyday lines of `src/data/like.tsv`.
//!
//! The table knows what a request is about. It does not know which way it
//! goes: "turn on wifi" and "turn off wifi" are almost the same to it. So what
//! it finds is shown as a row or as a guess, and never decides anything.

use crate::cards::{self, Card, Effect, Slot, Way};
use crate::find::{split, stem, told};
use crate::phrase;
use crate::request;
use std::collections::{HashMap, HashSet};

/// Made by `tools/word-table.py`, which also says how it is laid out.
const TABLE: &[u8] = include_bytes!("data/words.bin");
const LIKE: &str = include_str!("data/like.tsv");

/// Below this a card is not offered as an answer, and neither is one that the
/// next card comes closer to than the lead. `tools/thresholds.py` picks both,
/// and these are where it starts.
pub const LOWEST_OFFER: f32 = 0.80;
pub const LEAD: f32 = 0.10;

/// What the words in common count beside the table.
const IN_COMMON: f32 = 0.15;
/// What a card loses when the request goes the other way.
const OTHER_WAY: f32 = 0.10;
/// How many ways of saying a phrase are kept.
const SPELLED: usize = 20;
/// How many lines of a card count, the closest first. One line that happens to
/// share a word with the request says less than three that are near it.
const LINES: usize = 3;

struct Table {
    /// In the order of their bytes.
    pieces: Vec<&'static str>,
    rows: &'static [u8],
    numbers: usize,
}

impl Table {
    fn read(data: &'static [u8]) -> Option<Table> {
        let number = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize);
        if data.get(..4)? != b"MKW1" {
            return None;
        }
        // The number after these two is what a step is worth. An angle is the
        // same without it.
        let (count, numbers, mut at) = (number(4)?, number(8)?, 16);
        let mut pieces = Vec::with_capacity(count.min(data.len()));
        for _ in 0..count {
            let long = usize::from(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?));
            pieces.push(std::str::from_utf8(data.get(at + 2..at + 2 + long)?).ok()?);
            at += 2 + long;
        }
        let rows = &data[at..];
        (numbers > 0 && Some(rows.len()) == count.checked_mul(numbers)).then_some(Table { pieces, rows, numbers })
    }

    fn row(&self, piece: &str) -> Option<&'static [u8]> {
        let at = self.pieces.binary_search(&piece).ok()?;
        Some(&self.rows[at * self.numbers..][..self.numbers])
    }

    /// The rows of a word: of its longest beginning that is in the table, then
    /// of the longest that goes on from there. None if a part is not there.
    fn rows_of(&self, word: &str) -> Vec<&'static [u8]> {
        let (mut rows, mut at) = (Vec::new(), 0);
        while at < word.len() {
            let found = (at + 1..=word.len()).rev().find_map(|end| {
                let piece = if at == 0 { self.row(&word[..end]) } else { self.row(&format!("##{}", &word[at..end])) };
                Some((end, piece?))
            });
            let Some((end, row)) = found else { return Vec::new() };
            rows.push(row);
            at = end;
        }
        rows
    }

    /// Where a text is, with a length of 1. `None` if the table has none of it.
    fn place(&self, text: &str) -> Option<Vec<f32>> {
        let mut sum = vec![0i32; self.numbers];
        for row in cut(text).iter().flat_map(|word| self.rows_of(word)) {
            for (sum, byte) in sum.iter_mut().zip(row) {
                *sum += i32::from(*byte as i8);
            }
        }
        let long = sum.iter().map(|n| (*n as f32).powi(2)).sum::<f32>().sqrt();
        (long > 0.0).then(|| sum.iter().map(|n| *n as f32 / long).collect())
    }
}

/// The words of a text and its punctuation, in small letters without accents.
/// The table has nothing else.
fn cut(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à'..='å' => 'a',
            'ç' => 'c',
            'è'..='ë' => 'e',
            'ì'..='ï' => 'i',
            'ñ' => 'n',
            'ò'..='ö' => 'o',
            'ù'..='ü' => 'u',
            'ý' | 'ÿ' => 'y',
            '\u{2018}' | '\u{2019}' => '\'',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            if let Some(word) = out.last_mut() {
                word.push(c);
            }
        } else if c.is_ascii_punctuation() {
            out.extend([c.to_string(), String::new()]);
        } else {
            out.push(String::new());
        }
    }
    out.retain(|word| !word.is_empty());
    out
}

/// A card and what it is known by.
struct Known {
    card: &'static Card,
    /// A title, a phrase or a line, each with the places it has.
    lines: Vec<Vec<Vec<f32>>>,
    /// The words of all of them that say something, without their endings.
    words: HashSet<String>,
}

/// The vectors of every card.
pub struct Alike {
    table: Table,
    cards: Vec<Known>,
}

impl Alike {
    /// `None` without the table.
    pub fn load() -> Option<Alike> {
        Alike::of(cards::all())
    }

    pub fn of(cards: impl Iterator<Item = &'static Card>) -> Option<Alike> {
        let table = Table::read(TABLE)?;
        let mut like: HashMap<&str, Vec<&str>> = HashMap::new();
        for (card, line) in LIKE.lines().filter_map(|line| line.split_once('\t')) {
            like.entry(card).or_default().push(line);
        }
        let know = |card: &'static Card| {
            let phrases = phrase::all()
                .iter()
                .filter(|phrase| phrase.card.id == card.id)
                .map(|phrase| phrase::spelled(phrase, SPELLED));
            let title = card.slots.iter().fold(card.title.to_string(), |title, (name, _)| title.replace(&format!("{{{name}}}"), ""));
            let texts: Vec<Vec<String>> = std::iter::once(vec![title])
                .chain(phrases)
                .chain(like.get(card.id).into_iter().flatten().map(|line| vec![line.to_string()]))
                .collect();
            Known {
                card,
                lines: texts.iter().map(|ways| ways.iter().filter_map(|text| table.place(text)).collect()).collect(),
                words: texts.iter().flatten().flat_map(|text| told(text)).collect(),
            }
        };
        let cards = cards.filter(|card| !card.slots.iter().any(|(_, slot)| is_open(*slot))).map(know).collect();
        Some(Alike { table, cards })
    }

    /// The cards without an open slot, the best first. A score is the mean of
    /// the three lines of a card that come closest, and a little for the words
    /// of the request that the card uses too.
    pub fn scores(&self, request: &str) -> Vec<(f32, &'static Card)> {
        let Some(place) = self.table.place(request) else { return Vec::new() };
        let (said, ways) = (told(request), ways_of(request));
        let score = |known: &Known| {
            let near = |line: &Vec<Vec<f32>>| line.iter().map(|other| other.iter().zip(&place).map(|(a, b)| a * b).sum()).fold(-1.0, f32::max);
            let mut lines: Vec<f32> = known.lines.iter().map(near).collect();
            lines.sort_by(|a, b| b.total_cmp(a));
            lines.truncate(LINES);
            let common = said.iter().filter(|word| known.words.contains(*word)).count() as f32 / said.len().max(1) as f32;
            let other = if goes_against(&ways, known.card.way) { OTHER_WAY } else { 0.0 };
            lines.iter().sum::<f32>() / lines.len().max(1) as f32 + IN_COMMON * common - other
        };
        let mut all: Vec<(f32, &'static Card)> = self.cards.iter().map(|known| (score(known), known.card)).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all
    }
}

/// True for a slot that can hold anything, so that a card with it has no
/// phrase that can be spelled out.
fn is_open(slot: Slot) -> bool {
    !matches!(slot, Slot::Number { .. } | Slot::Percent { .. } | Slot::Side)
}

/// The card on top, if it is close enough and far enough ahead.
pub fn clear(scores: &[(f32, &'static Card)]) -> Option<&'static Card> {
    let (best, card) = *scores.first()?;
    let next = scores.get(1).map_or(0.0, |(score, _)| *score);
    (best >= LOWEST_OFFER && best - next >= LEAD).then_some(card)
}

/// The words for each way.
const WAYS: &[(Way, &str)] = &[
    (Way::On, "on enable enabled activate start back again"),
    (Way::Off, "off disable disabled deactivate stop no without remove hide kill"),
    (Way::Up, "up raise increase more bigger larger louder brighter higher enlarge wider"),
    (Way::Down, "down lower decrease reduce less smaller quieter dimmer darker narrower shrink dim"),
    (Way::Left, "left"),
    (Way::Right, "right"),
    (Way::Open, "open"),
    (Way::Close, "close quit exit"),
    (Way::Next, "next forward following"),
    (Way::Back, "previous before back"),
];

fn opposite(way: Way) -> Option<Way> {
    Some(match way {
        Way::On => Way::Off,
        Way::Off => Way::On,
        Way::Up => Way::Down,
        Way::Down => Way::Up,
        Way::Left => Way::Right,
        Way::Right => Way::Left,
        Way::Open => Way::Close,
        Way::Close => Way::Open,
        Way::Next => Way::Back,
        Way::Back => Way::Next,
        Way::Set | Way::Show => return None,
    })
}

/// The ways a request speaks of.
fn ways_of(request: &str) -> Vec<Way> {
    let said = split(request);
    let speaks = |words: &str| words.split(' ').any(|word| said.iter().any(|said| said == word));
    WAYS.iter().filter(|(_, words)| speaks(words)).map(|(way, _)| *way).collect()
}

fn goes_against(ways: &[Way], way: Way) -> bool {
    !ways.contains(&way) && opposite(way).is_some_and(|other| ways.contains(&other))
}

/// True if the request has a word for the other way and none for the way of the
/// card.
pub fn other_way(request: &str, card: &Card) -> bool {
    goes_against(&ways_of(request), card.way)
}

/// True if a label goes the other way than the request: the one is on and the
/// other off, or the one installs and the other removes.
pub fn opposed(request: &str, label: &str) -> bool {
    let (ways, others) = (ways_of(request), ways_of(label));
    let against = others.iter().any(|way| goes_against(&ways, *way)) && !ways.iter().any(|way| others.contains(way));
    let has = |text: &str, words: &[&str]| split(text).iter().any(|word| words.contains(&word.as_str()));
    let (adds, removes): (&[&str], &[&str]) = (&["install", "add"], &["remove", "uninstall", "delete"]);
    let crossed = |one: &[&str], other: &[&str]| has(request, one) && !has(request, other) && has(label, other) && !has(label, one);
    against || crossed(adds, removes) || crossed(removes, adds)
}

/// Words that say what not to do, or when. The table does not hear them.
const UNLESS: &str = "not don't dont never without except instead nothing when whenever if until till unless while after before every then \
    later tomorrow tonight today monday tuesday wednesday thursday friday saturday sunday morning evening noon midnight \
    minute minutes min mins hour hours seconds secs o'clock am pm";

/// True if a request says what not to do, or names a condition or a time.
pub fn says_not_or_when(request: &str) -> bool {
    let said = split(request);
    let is_percent = request.contains('%') || said.iter().any(|word| word == "percent");
    let time = |pair: &[String]| ["at", "in", "for"].contains(&pair[0].as_str()) && pair[1].starts_with(|c: char| c.is_ascii_digit());
    said.iter().any(|said| said.ends_with("n't") || UNLESS.split_whitespace().any(|word| word == said)) || !is_percent && said.windows(2).any(time)
}

/// Words that say to leave a thing be.
const LEAVE: &str = "avoid prevent prevents refuse refuses forbid forbids";
/// The same with a "from" behind them: "keep the screen from locking".
const FROM: &str = "keep keeps stop stops block blocks hold holds save";
/// The same with a "no" behind them.
const LACKS: &str = "have has had got get gets getting hear is are there there's with";
/// Words that end a thing. They fit a card that turns something off.
const ENDS: &str = "stop stops stopping cancel cancels block blocks quit cease abort";

/// True if a request says to leave or to end what the card does. "Stop locking
/// the screen" is near "Lock the screen", and the opposite of it.
pub fn says_to_leave(request: &str, card: &Card) -> bool {
    let said = split(request);
    let is_in = |words: &str, word: &String| words.split(' ').any(|other| other == word);
    let from = said
        .iter()
        .position(|word| is_in(FROM, word))
        .is_some_and(|at| said[at..].iter().any(|word| word == "from"));
    // "I have no sound" does not ask for less of it.
    let lacks = said.windows(2).any(|pair| pair[1] == "no" && is_in(LACKS, &pair[0]));
    if from || lacks || said.iter().any(|word| is_in(LEAVE, word)) {
        return true;
    }
    let (ways, title) = (ways_of(request), split(card.title));
    let ends = said.iter().any(|word| is_in(ENDS, word));
    // "Stop recording" is what that card does.
    if title.iter().any(|word| is_in(ENDS, word)) {
        return false;
    }
    // Undo has nothing to bring back after a lock or a sleep, so they end
    // nothing. They are what a request can want ended.
    if !matches!(card.way, Way::Off | Way::Close | Way::Down) || card.effect == Effect::Free {
        return ends || (ways.contains(&Way::Off) || ways.contains(&Way::Close)) && !ways.contains(&card.way);
    }
    // "Stop muting" is not "mute", and "stop dimming" is not "dim".
    let does = title.first().map(|word| stem(word));
    let goes_on = said.windows(2).any(|pair| is_in(ENDS, &pair[0]) && pair[1].ends_with("ing"));
    goes_on || ends && said.iter().any(|word| Some(stem(word)) == does)
}

/// True for a question that is answered with yes or no, such as "did i mute the
/// sound". It asks for nothing to be done.
pub fn asks_whether(request: &str) -> bool {
    let typed = request.trim();
    let said = split(typed.splitn(request::greeting(typed) + 1, ' ').last().unwrap_or(typed));
    let word = |at: usize| said.get(at).map_or("", String::as_str);
    match word(0) {
        "did" | "does" | "was" | "were" | "has" | "am" | "are" => true,
        "do" | "have" => ["i", "we", "you"].contains(&word(1)),
        // "Is there a way to" and "is it possible to" are polite.
        "is" => !["a", "any", "possible"].contains(&word(2)),
        _ => false,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::cards::{Enter, How, Leaves, Owner};

    /// The planned cards of 0.7.0. One that is built by now is the real one.
    /// The others stand in for it, with their title and no phrases, so that
    /// these tests can run while the tables are empty.
    pub fn deck() -> Vec<&'static Card> {
        static DECK: std::sync::OnceLock<Vec<&'static Card>> = std::sync::OnceLock::new();
        let stand_in = |line: &'static str| -> &'static Card {
            let [id, title, effect, way, things] = line.split('\t').collect::<Vec<_>>()[..] else {
                panic!("{line}")
            };
            if let Some(card) = cards::find(id) {
                return card;
            }
            let slots: &[(&str, Slot)] = match title.split_once('{').and_then(|(_, rest)| rest.split_once('}')) {
                None => &[],
                Some(("n", _)) if title.contains('%') => &[("n", Slot::Percent { min: 0, max: 100 })],
                Some(("n", _)) if id.starts_with("media") => &[("n", Slot::Number { min: 1, max: 600 })],
                Some(("n", _)) => &[("n", Slot::Number { min: 1, max: 10 })],
                Some(("side", _)) => &[("side", Slot::Side)],
                Some((name, _)) => &*Box::leak(Box::new([(name, if name == "app" { Slot::App } else { Slot::Text })])),
            };
            let effect = match effect {
                "back" => Effect::Back,
                "free" => Effect::Free,
                "cuts" => Effect::Cuts,
                "loses" => Effect::Loses,
                _ => panic!("{line}"),
            };
            let named = [
                ("on", Way::On),
                ("off", Way::Off),
                ("up", Way::Up),
                ("down", Way::Down),
                ("left", Way::Left),
                ("right", Way::Right),
                ("open", Way::Open),
                ("close", Way::Close),
                ("next", Way::Next),
                ("back", Way::Back),
                ("set", Way::Set),
                ("show", Way::Show),
            ];
            Box::leak(Box::new(Card {
                id,
                title,
                done: title,
                how: How::Do(Owner::Test),
                effect,
                at_most: Enter::Now,
                leaves: Leaves::Stays,
                way: named.iter().find(|(name, _)| *name == way).unwrap().1,
                things: Box::leak(things.split(' ').collect::<Vec<_>>().into_boxed_slice()),
                slots,
            }))
        };
        let lines = || include_str!("../tests/fixtures/cards.tsv").lines().filter(|line| !line.starts_with('#'));
        DECK.get_or_init(|| lines().map(stand_in).collect()).clone()
    }

    pub fn card(id: &str) -> &'static Card {
        deck().iter().copied().find(|card| card.id == id).unwrap()
    }

    fn alike() -> Alike {
        Alike::of(deck().iter().copied()).unwrap()
    }

    #[test]
    fn the_table_is_what_the_script_makes() {
        let script = include_str!("../tools/word-table.py");
        let said = |name: &str| script.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(" = ")).unwrap();
        let table = Table::read(TABLE).unwrap();
        assert_eq!(
            (table.pieces.len().to_string().as_str(), table.numbers.to_string().as_str()),
            (said("PIECES"), said("NUMBERS"))
        );
        assert!(table.pieces.windows(2).all(|pair| pair[0] < pair[1]), "a piece is looked for by halves");
        assert!(TABLE.len() <= 1_234_000, "{}", TABLE.len());
        let sum = ["sha256sum", "shasum"].iter().find_map(|program| {
            let args: &[&str] = if *program == "shasum" { &["-a", "256"] } else { &[] };
            let file = concat!(env!("CARGO_MANIFEST_DIR"), "/src/data/words.bin");
            let out = std::process::Command::new(program).args(args).arg(file).output().ok().filter(|out| out.status.success())?;
            Some(String::from_utf8(out.stdout).unwrap()[..64].to_string())
        });
        assert_eq!(format!("\"{}\"", sum.expect("a program that makes the sum")), said("SHA256"));
    }

    #[test]
    fn a_table_that_is_cut_short_is_none() {
        for data in [&b""[..], b"MKW1", b"MKW2\x01\0\0\0\x01\0\0\0\0\0\0\0", &TABLE[..TABLE.len() - 1], &TABLE[..40]] {
            assert!(Table::read(data).is_none());
        }
        // A count that does not fit in memory is no reason to ask for it.
        assert!(Table::read(b"MKW1\xff\xff\xff\xff\xff\xff\xff\xff\0\0\0\0").is_none());
    }

    #[test]
    fn a_word_is_cut_as_the_script_cuts_it() {
        assert_eq!(
            cut("Don\u{2019}t open the caf\u{e9}'s Wi-Fi!"),
            ["don", "'", "t", "open", "the", "cafe", "'", "s", "wi", "-", "fi", "!"]
        );
        let table = Table::read(TABLE).unwrap();
        assert_eq!((table.rows_of("window").len(), table.rows_of("").len()), (1, 0));
        // A word nobody knows is taken in parts, and never one letter at a time
        // from the middle of a letter.
        assert!(table.rows_of("hyprsunsetted").len() > 1);
        assert!(table.place("\u{4f60}\u{597d} \u{1f600}").is_none() && table.place("").is_none());
    }

    /// Each card of the plan has everyday lines, and none of them is for
    /// nobody.
    #[test]
    fn every_card_has_everyday_lines() {
        let lines: Vec<(&str, &str)> = LIKE.lines().filter(|line| !line.starts_with('#')).map(|line| line.split_once('\t').unwrap()).collect();
        for card in deck() {
            let own = lines.iter().filter(|(id, _)| *id == card.id).count();
            assert!(own >= 8, "{} has {own}", card.id);
        }
        // Those of step 3 are there already.
        const LATER: &[&str] = &["screen.", "cursor.", "sound.output", "quiet.", "power.", "wake.", "plane.", "trash.", "ask."];
        for (id, line) in &lines {
            assert!(deck().iter().any(|card| card.id == *id) || LATER.iter().any(|start| id.starts_with(start)), "{id}");
            assert_eq!(line.to_lowercase().trim(), *line);
        }
        let distinct: HashSet<&str> = lines.iter().map(|(_, line)| *line).collect();
        assert_eq!(distinct.len(), lines.len(), "one line leads to two cards");
    }

    #[test]
    fn a_request_in_other_words_finds_its_card() {
        let alike = alike();
        for (request, id) in [
            ("blue light bothers me", "night.on"),
            ("make the letters larger", "text.bigger"),
            ("put the sound at 40 percent", "sound.set"),
            ("this program hangs", "window.kill"),
        ] {
            let scores = alike.scores(request);
            // Near enough for a row, too.
            let is_row = |(score, card): &(f32, &Card)| card.id == id && *score >= crate::rows::LOWEST_ROW;
            assert!(scores[..3].iter().any(is_row), "{request}: {:?}", &scores[..3]);
            assert!(scores.windows(2).all(|pair| pair[0].0 >= pair[1].0));
        }
        assert!(alike.scores("").is_empty());
        assert!(!alike.scores("open firefox").iter().any(|(_, card)| card.id == "open.app"), "an app is for the reader");
    }

    #[test]
    fn of_two_opposites_the_one_that_was_meant_is_first() {
        let alike = alike();
        for (request, first, then) in [
            ("bluetooth off", "bt.off", "bt.on"),
            ("bluetooth on", "bt.on", "bt.off"),
            ("louder sound", "sound.up", "sound.down"),
            ("disable animations", "motion.off", "motion.on"),
            ("enable animations", "motion.on", "motion.off"),
        ] {
            let scores = alike.scores(request);
            let of = |id: &str| scores.iter().find(|(_, card)| card.id == id).unwrap().0;
            assert!(of(first) > of(then), "{request}");
        }
        assert!(other_way("turn off bluetooth", card("bt.on")) && !other_way("turn off bluetooth", card("bt.off")));
        assert!(opposed("turn the gaps off", "Gaps On") && !opposed("turn the gaps off", "Gaps Off") && !opposed("gaps", "Gaps On"));
        assert!(opposed("install ollama", "Remove > AI > Ollama") && opposed("uninstall ollama", "Install > AI > Ollama"));
        assert!(!opposed("install ollama", "Install > AI > Ollama") && !opposed("ollama", "Remove > AI > Ollama"));
        assert!(!other_way("bluetooth", card("bt.on")) && !other_way("turn it off and on again", card("bt.on")));
    }

    #[test]
    fn a_not_a_condition_or_a_time_is_heard() {
        for request in [
            "don't lock the screen",
            "do not mute",
            "pause when the song ends",
            "mute it at 7",
            "dim the screen in 10 minutes",
            "wifi off tonight",
            "it isn\u{2019}t loud",
        ] {
            assert!(says_not_or_when(request), "{request}");
        }
        for request in [
            "lock the screen",
            "put the brightness at 40 percent",
            "volume at 40%",
            "move it to my second monitor",
            "no gaps",
        ] {
            assert!(!says_not_or_when(request), "{request}");
        }
    }

    /// For `tools/thresholds.py`, which picks the two numbers above. Prints what
    /// the table makes of each line of the file that `MAKASE_SCORES` names.
    #[test]
    #[ignore = "a tool and no test"]
    fn print_scores() {
        use crate::cards::tests::Kit;
        let built: Vec<&Card> = cards::all().filter(|card| !card.id.starts_with("test.")).collect();
        // Before the tables are there, the planned cards show what it would do.
        let alike = Alike::of(if built.is_empty() { deck() } else { built }.into_iter()).unwrap();
        let kit = Kit::new();
        // The table is not asked about a request that the cards read.
        let is_read = |text: &str| !matches!(crate::reader::read(text, &kit.here()), crate::cards::Read::No);
        let file = std::env::var("MAKASE_SCORES").unwrap();
        for text in std::fs::read_to_string(file).unwrap().lines() {
            let scores = alike.scores(text);
            let (Some((best, card)), next) = (scores.first(), scores.get(1).map_or(0.0, |(score, _)| *score)) else {
                println!("scores {}", serde_json::json!({ "text": text, "read": is_read(text) }));
                continue;
            };
            let may = crate::rows::may_offer(text, card, &kit.here());
            let actions = may.as_ref().map(|reading| &reading.actions);
            let values = may.as_ref().map(|reading| &reading.values).into_iter().flatten().map(|value| &value.id);
            let values: Vec<&String> = values.collect();
            println!(
                "scores {}",
                serde_json::json!({ "text": text, "read": is_read(text), "card": card.id, "score": best, "lead": best - next, "may": may.is_some(), "actions": actions, "values": values })
            );
        }
    }
}

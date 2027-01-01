//! The phrases that lead to a card, and how a request is held against one.
//!
//! A line of `src/data/phrases/<table>.tsv` has three columns with tabs: the
//! card, `say` or `may`, and the phrase.
//!
//! - `[a|b]` is one of these and `(a|b)` is one of these or nothing. They do
//!   not nest in what one line writes. Each way may be several words.
//! - `{n}` is a slot of the card.
//! - `<window>` is a list of words from `shared.tsv`, or from a line
//!   `window list ...` in the same file. A list may use other lists.
//! - Everything is in small letters, with no punctuation but `'` and `-`.
//!
//! A phrase fits only from end to end. `full-screen` in a phrase also fits
//! `full screen` and `fullscreen`, and so do the three ways to write wifi. The
//! numbers from one to ten may be words.

use crate::cards::{self, Card, Here, Slot, Value};
use crate::slot::{self, Took};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It names the thing it is about and is an order on its own.
    Say,
    /// It could mean something else.
    May,
}

#[derive(Debug)]
pub struct Phrase {
    pub card: &'static Card,
    pub kind: Kind,
    parts: Vec<Part>,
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
    No,
    Yes(Fit),
    /// All of it fits but for a value out of range. This is the range in words.
    Out(String),
}

#[derive(Debug, Clone)]
enum Part {
    Word(Word),
    /// One of these ways. One of them may be empty.
    Ways(Vec<Vec<Part>>),
    /// The place of a slot in the card's list.
    Slot(usize),
}

#[derive(Debug, Clone)]
struct Word {
    text: String,
    /// As it is compared, see `plain`.
    plain: String,
    /// It may be written as two words.
    splits: bool,
}

/// A word as it is compared: in small letters, without its dashes, and a
/// number from one to ten in digits.
fn plain(word: &str) -> String {
    let word = word.to_lowercase();
    if let Some(digits) = slot::number_word(&word) {
        return digits.to_string();
    }
    if word.len() > 1 {
        word.replace('-', "")
    } else {
        word
    }
}

impl Word {
    fn new(text: &str) -> Word {
        let plain = plain(text);
        Word {
            splits: text.contains('-') || plain == "wifi",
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
}

/// The phrases of all tables, read once. A line that cannot be read is left
/// out here, and the tests fail for it.
pub fn all() -> &'static [Phrase] {
    static ALL: OnceLock<Vec<Phrase>> = OnceLock::new();
    ALL.get_or_init(|| cards::PHRASES.iter().flat_map(|file| read(file)).flatten().collect())
}

/// The phrases of one file, or why a line of it is none.
fn read(file: &str) -> Vec<Result<Phrase, String>> {
    let lists: Vec<(&str, &str)> = cards::SHARED.lines().chain(file.lines()).filter_map(list).collect();
    let lines = file.lines().filter(|line| !line.trim().is_empty() && !line.starts_with('#') && list(line).is_none());
    lines.map(|line| phrase(line, &lists).map_err(|why| format!("{line}: {why}"))).collect()
}

/// The name and the words of a line that is a list.
fn list(line: &str) -> Option<(&str, &str)> {
    match line.split('\t').collect::<Vec<_>>()[..] {
        [name, "list", words] if !name.starts_with('#') => Some((name, words)),
        _ => None,
    }
}

fn phrase(line: &str, lists: &[(&str, &str)]) -> Result<Phrase, String> {
    let [id, kind, text] = line.split('\t').collect::<Vec<_>>()[..] else {
        return Err("needs three columns with tabs".into());
    };
    let card = cards::find(id).ok_or("no such card")?;
    let kind = match kind {
        "say" => Kind::Say,
        "may" => Kind::May,
        _ => return Err("the second column is say or may".into()),
    };
    compile(card, kind, text, lists)
}

fn compile(card: &'static Card, kind: Kind, text: &str, lists: &[(&str, &str)]) -> Result<Phrase, String> {
    let parts = Reader { card, lists }.parts(text, 0)?;
    let text_at = card.slots.iter().position(|(_, slot)| *slot == Slot::Text);
    for (at, (name, slot)) in card.slots.iter().enumerate() {
        let (least, most) = times(&parts, at);
        if (least, most) != (1, 1) {
            return Err(format!("{{{name}}} has to be there once, whichever way it is said"));
        }
        if *slot == Slot::Text && !matches!(parts.last(), Some(Part::Slot(last)) if Some(*last) == text_at) {
            return Err(format!("{{{name}}} takes all that follows, so it stands at the end"));
        }
    }
    if least_words(&parts) == 0 {
        return Err("it would fit a request without a word".into());
    }
    Ok(Phrase { card, kind, parts })
}

/// The fewest and the most times a slot is filled.
fn times(parts: &[Part], slot: usize) -> (usize, usize) {
    parts.iter().fold((0, 0), |(least, most), part| {
        let (a, b) = match part {
            Part::Word(_) => (0, 0),
            Part::Slot(at) => (usize::from(*at == slot), usize::from(*at == slot)),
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
        Part::Ways(ways) => ways.iter().map(|way| least_words(way)).min().unwrap_or(0),
    };
    parts.iter().map(of).sum()
}

/// Turns the text of a phrase into its parts.
struct Reader<'a> {
    card: &'static Card,
    lists: &'a [(&'a str, &'a str)],
}

impl Reader<'_> {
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
            let end = rest.find(close).ok_or(format!("{name} has no end"))?;
            let inside = &rest[1..end];
            match first {
                '{' => parts.push(Part::Slot(self.slot(inside)?)),
                '<' => parts.extend(self.list(inside, deep)?),
                _ => parts.push(Part::Ways(self.ways(inside, first == '(', deep)?)),
            }
            rest = rest[end + 1..].trim_start();
        }
        Ok(parts)
    }

    fn word(&self, word: &str) -> Result<Word, String> {
        let known = |c: char| c.is_alphanumeric() && !c.is_uppercase() || c == '\'' || c == '-';
        if !word.chars().all(known) {
            return Err(format!("`{word}` has a capital or punctuation in it"));
        }
        Ok(Word::new(word))
    }

    fn slot(&self, name: &str) -> Result<usize, String> {
        let at = self.card.slots.iter().position(|(slot, _)| *slot == name);
        at.ok_or(format!("the card has no slot {{{name}}}"))
    }

    fn list(&self, name: &str, deep: usize) -> Result<Vec<Part>, String> {
        // The file's own list counts before a shared one.
        let (_, words) = self.lists.iter().rev().find(|(list, _)| *list == name).ok_or(format!("no list <{name}>"))?;
        self.parts(words, deep + 1)
    }

    fn ways(&self, inside: &str, or_none: bool, deep: usize) -> Result<Vec<Vec<Part>>, String> {
        if inside.contains(['[', '(']) {
            return Err("a choice is inside a choice. Make it a list".into());
        }
        let mut ways = Vec::new();
        for way in inside.split('|') {
            let way = self.parts(way, deep)?;
            if way.is_empty() {
                return Err("a choice has an empty way".into());
            }
            ways.push(way);
        }
        if or_none {
            ways.push(Vec::new());
        }
        Ok(ways)
    }
}

/// Holds all of `words` against a phrase. They come without the punctuation
/// around them. A slot gets its words as they are here, capitals included.
pub fn fits(phrase: &Phrase, words: &[&str], here: &Here) -> Fits {
    let plain: Vec<String> = words.iter().map(|word| plain(word)).collect();
    let mut held = Held {
        card: phrase.card,
        words,
        plain: &plain,
        here,
        values: vec![None; phrase.card.slots.len()],
        literal: 0,
        out: None,
        late: None,
    };
    let parts: Vec<&Part> = phrase.parts.iter().rev().collect();
    if held.rest(parts, 0) {
        return Fits::Yes(Fit {
            values: held.values.into_iter().flatten().collect(),
            repaired: false,
            literal: held.literal,
        });
    }
    held.late.map_or(Fits::No, Fits::Out)
}

/// A request on its way through a phrase.
struct Held<'a> {
    card: &'static Card,
    words: &'a [&'a str],
    plain: &'a [String],
    here: &'a Here<'a>,
    values: Vec<Option<Value>>,
    literal: usize,
    /// A value out of range on the way tried now.
    out: Option<String>,
    /// The same on a way that fits to the end.
    late: Option<String>,
}

impl Held<'_> {
    /// Whether the words from `at` on are what the parts still to come say.
    /// The next part is the last one of `parts`.
    fn rest(&mut self, mut parts: Vec<&Part>, at: usize) -> bool {
        let Some(part) = parts.pop() else {
            if at < self.words.len() {
                return false;
            }
            if let Some(why) = &self.out {
                self.late.get_or_insert(why.clone());
                return false;
            }
            return true;
        };
        match part {
            Part::Word(word) => {
                let Some(taken) = word.takes(&self.plain[at..]) else { return false };
                self.literal += taken;
                if self.rest(parts, at + taken) {
                    return true;
                }
                self.literal -= taken;
                false
            }
            Part::Ways(ways) => ways.iter().any(|way| {
                let next = parts.iter().copied().chain(way.iter().rev()).collect();
                self.rest(next, at)
            }),
            // The longest run of words comes first.
            Part::Slot(slot) => (at + 1..=self.words.len())
                .rev()
                .any(|end| match slot::take(self.card.slots[*slot].1, &self.words[at..end], self.here) {
                    Took::No => false,
                    Took::Yes(value) => {
                        self.values[*slot] = Some(value);
                        self.rest(parts.clone(), end)
                    }
                    Took::Out(why) => {
                        let before = self.out.replace(why);
                        let fits = self.rest(parts.clone(), end);
                        self.out = before;
                        fits
                    }
                }),
        }
    }
}

/// Every request a phrase without an open slot allows, for the checks. At most
/// `most`, spread over all there are. Empty for a phrase with an open slot,
/// such as the name of an app. A number stands for its lowest and its highest.
pub fn spelled(phrase: &Phrase, most: usize) -> Vec<String> {
    let slots = phrase.card.slots;
    let count = count(&phrase.parts, slots);
    let some = count.min(most);
    let step = count / some.max(1);
    (0..some)
        .map(|n| {
            let mut words = Vec::new();
            // The first words change with every number, so equal steps alone
            // could give the same ones each time.
            nth(&phrase.parts, slots, n * step + n % step, &mut words);
            words.join(" ")
        })
        .collect()
}

type Slots = [(&'static str, Slot)];

/// What a slot can be, or nothing for an open one.
fn choices(slot: Slot) -> Vec<String> {
    match slot {
        Slot::Side => slot::SIDES.iter().map(|side| side.to_string()).collect(),
        Slot::Number { min, max } | Slot::Percent { min, max } => vec![min.to_string(), max.to_string()],
        Slot::App | Slot::Site | Slot::Address | Slot::Folder | Slot::Theme | Slot::Font | Slot::Text => Vec::new(),
    }
}

/// How many ways there are to say these parts.
fn count(parts: &[Part], slots: &Slots) -> usize {
    parts.iter().fold(1, |all, part| all.saturating_mul(ways(part, slots)))
}

fn ways(part: &Part, slots: &Slots) -> usize {
    match part {
        Part::Word(_) => 1,
        Part::Slot(at) => choices(slots[*at].1).len(),
        Part::Ways(ways) => ways.iter().fold(0, |all, way| all.saturating_add(count(way, slots))),
    }
}

/// Writes down the way with number `n`.
fn nth(parts: &[Part], slots: &Slots, mut n: usize, words: &mut Vec<String>) {
    for part in parts {
        let here = ways(part, slots);
        let mut at = n % here;
        n /= here;
        match part {
            Part::Word(word) => words.push(word.text.clone()),
            Part::Slot(slot) => words.extend(choices(slots[*slot].1).into_iter().nth(at)),
            Part::Ways(ways) => {
                for way in ways {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;

    const NUMBER: &[(&str, Slot)] = &[("n", Slot::Number { min: 1, max: 10 })];

    /// A card for these slots, and a phrase of it.
    fn made(slots: &'static [(&'static str, Slot)], text: &str) -> Result<Phrase, String> {
        let card = Box::leak(Box::new(Card {
            slots,
            ..*cards::find("test.flip").unwrap()
        }));
        let lists: Vec<(&str, &str)> = cards::SHARED.lines().chain(["round\tlist\t<round>"]).filter_map(list).collect();
        compile(card, Kind::Say, text, &lists)
    }

    fn held(phrase: &Phrase, request: &str) -> Fits {
        fits(phrase, &request.split(' ').collect::<Vec<_>>(), &Kit::new().here())
    }

    fn fill(slots: &'static [(&'static str, Slot)], text: &str, request: &str) -> Option<Vec<String>> {
        match held(&made(slots, text).unwrap(), request) {
            Fits::Yes(fit) => Some(fit.values.into_iter().map(|value| value.id).collect()),
            _ => None,
        }
    }

    fn fit(text: &str, request: &str) -> bool {
        fill(&[], text, request).is_some()
    }

    #[test]
    fn every_line_of_the_phrase_files_is_read() {
        for phrase in cards::PHRASES.iter().flat_map(|file| read(file)) {
            if let Err(why) = phrase {
                panic!("{why}");
            }
        }
        for line in cards::SHARED.lines().filter(|line| !line.is_empty() && !line.starts_with('#')) {
            let (name, _) = list(line).unwrap_or_else(|| panic!("{line}"));
            assert!(made(&[], &format!("x <{name}>")).is_ok(), "{name}");
        }
        for card in cards::all() {
            let said = all().iter().filter(|phrase| phrase.card.id == card.id && phrase.kind == Kind::Say).count();
            assert!(said >= 2, "{} has {said} lines with say", card.id);
        }
    }

    /// Two cards may both fit when one has more words of its own. Then it wins.
    #[test]
    fn no_request_is_said_for_two_cards() {
        let kit = Kit::new();
        let said: Vec<&Phrase> = all().iter().filter(|phrase| phrase.kind == Kind::Say).collect();
        for phrase in &said {
            for request in spelled(phrase, 20) {
                let words: Vec<&str> = request.split(' ').collect();
                let Fits::Yes(own) = fits(phrase, &words, &kit.here()) else {
                    panic!("{} does not fit `{request}`, which it allows", phrase.card.id)
                };
                for other in said.iter().filter(|other| other.card.id != phrase.card.id) {
                    if let Fits::Yes(fit) = fits(other, &words, &kit.here()) {
                        assert_ne!(fit.literal, own.literal, "`{request}` is said for {} and {}", phrase.card.id, other.card.id);
                    }
                }
            }
        }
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
        assert_eq!(held(&go, "go to workspace 14"), Fits::Out("Give a number from 1 to 10.".into()));
        // Out of range and still no fit.
        assert_eq!(held(&go, "go to workspace 14 now"), Fits::No);
        assert!(matches!(held(&go, "go to workspace 4"), Fits::Yes(Fit { literal: 3, repaired: false, .. })));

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
            (TEXT, "find {text} now", "at the end"),
        ] {
            let said = made(slots, text).unwrap_err();
            assert!(said.contains(why), "{text}: {said}");
        }
        let line = |line: &str| read(line).pop().unwrap().unwrap_err();
        assert!(line("test.flip\tflip it").contains("three columns"));
        assert!(line("test.gone\tsay\tflip it").contains("no such card"));
        assert!(line("test.flip\tsays\tflip it").contains("say or may"));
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
}

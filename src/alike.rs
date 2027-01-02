//! Which cards a request is like, by the words they share.
//!
//! Each card is known by its title, its phrases and the everyday lines of
//! `src/data/like.tsv` and `like-0.8.tsv`. A word that few cards have says more
//! than one that many have. What this finds is shown as a row, or `pick` puts it
//! in front of the model. It never decides anything by itself.

use crate::cards::{self, Card, Slot, Way};
use crate::find::{split, told};
use crate::phrase::{self, Phrase, Spoken};
use crate::pick;
use crate::request;
use std::collections::HashMap;
use std::ops::Range;

const LIKE: &[&str] = &[include_str!("data/like.tsv"), include_str!("data/like-0.8.tsv")];

/// What a word weighs that no card has.
const NEW_WORD: f32 = 2.0;
/// What a card loses when the request goes the other way.
const OTHER_WAY: f32 = 0.10;
/// What a card with a number in it gains when the request has one.
const NUMBER: f32 = 0.10;
/// How many ways of saying a phrase are kept.
const SPELLED: usize = 20;

/// The words that say something in a title, a phrase or a line.
struct Line {
    /// Where its words are in `Alike::said`.
    words: Range<u32>,
    /// What they weigh together.
    weight: f32,
}

/// A card and what it is known by.
struct Known {
    card: &'static Card,
    /// It has a slot that can hold anything. Only `pick` is shown such a card.
    is_open: bool,
    /// Where its lines are in `Alike::lines`.
    lines: Range<usize>,
}

/// The words of every card. There are tens of thousands of lines, and each key
/// the user types goes through them, so a word is a number here. The lines and
/// their words are in one piece each, as a list for every line took most of the
/// time and the memory.
pub struct Alike {
    cards: Vec<Known>,
    lines: Vec<Line>,
    /// The words of all lines, by their places in `weights`.
    said: Vec<u32>,
    words: HashMap<String, u32>,
    /// How much a word says.
    weights: Vec<f32>,
}

/// The words by their places, as they are met.
#[derive(Default)]
struct Words {
    places: HashMap<String, u32>,
    /// The places for a word of the phrases, by its number. Most of them are in
    /// hundreds of lines.
    known: Vec<Option<Vec<u32>>>,
}

impl Words {
    /// The places of what a text says. Each word of it can be looked at alone,
    /// since a space ends a word in `split` too.
    fn of(&mut self, text: &str) -> Vec<u32> {
        let place = |word| {
            let next = self.places.len() as u32;
            *self.places.entry(word).or_insert(next)
        };
        about(text).into_iter().map(place).collect()
    }

    fn add(&mut self, word: &Spoken, line: &mut Vec<u32>) {
        let Some(number) = word.number else {
            line.extend(self.of(&word.text));
            return;
        };
        if self.known.len() <= number {
            self.known.resize(phrase::numbers().max(number + 1), None);
        }
        if self.known[number].is_none() {
            self.known[number] = Some(self.of(&word.text));
        }
        line.extend(self.known[number].iter().flatten());
    }
}

/// The lines of one card, each once.
#[derive(Default)]
struct Lines {
    words: Vec<u32>,
    ends: Vec<Range<usize>>,
}

impl Lines {
    fn add(&mut self, line: &mut Vec<u32>) {
        line.sort_unstable();
        line.dedup();
        let start = self.words.len();
        self.words.append(line);
        if start < self.words.len() {
            self.ends.push(start..self.words.len());
        }
    }

    fn each_once(&mut self) -> impl Iterator<Item = &[u32]> {
        let of = |line: &Range<usize>| &self.words[line.clone()];
        self.ends.sort_unstable_by(|one, other| of(one).cmp(of(other)));
        self.ends.dedup_by(|one, other| of(one) == of(other));
        self.ends.iter().map(of)
    }
}

impl Alike {
    pub fn load() -> Alike {
        Alike::of(cards::all())
    }

    pub fn of(cards: impl Iterator<Item = &'static Card>) -> Alike {
        let mut like: HashMap<&str, Vec<&str>> = HashMap::new();
        for (card, line) in LIKE.iter().flat_map(|file| file.lines()).filter_map(|line| line.split_once('\t')) {
            like.entry(card).or_default().push(line);
        }
        let mut phrases: HashMap<&str, Vec<&Phrase>> = HashMap::new();
        for phrase in phrase::all() {
            phrases.entry(phrase.card.id).or_default().push(phrase);
        }
        let mut words = Words::default();
        let (mut known, mut ends, mut said) = (Vec::new(), Vec::new(), Vec::new());
        // How many cards have a word, and the last one that was counted for it.
        let mut has: Vec<(f32, usize)> = Vec::new();
        let mut line = Vec::new();
        for card in cards {
            let mut lines = Lines::default();
            let title = card.slots.iter().fold(card.title.to_string(), |title, (name, _)| title.replace(&format!("{{{name}}}"), ""));
            lines.add(&mut words.of(&title));
            for phrase in phrases.get(card.id).into_iter().flatten() {
                phrase::each_spelled(phrase, SPELLED, &mut |spoken| {
                    spoken.iter().for_each(|word| words.add(word, &mut line));
                    lines.add(&mut line);
                });
            }
            for text in like.get(card.id).into_iter().flatten() {
                lines.add(&mut words.of(text));
            }
            let first = ends.len();
            has.resize(words.places.len(), (0.0, usize::MAX));
            for line in lines.each_once() {
                for word in line {
                    let (cards, last) = &mut has[*word as usize];
                    if *last != known.len() {
                        (*cards, *last) = (*cards + 1.0, known.len());
                    }
                }
                let start = said.len() as u32;
                said.extend_from_slice(line);
                ends.push(start..said.len() as u32);
            }
            known.push(Known {
                card,
                is_open: card.slots.iter().any(|(_, slot)| is_open(*slot)),
                lines: first..ends.len(),
            });
        }
        let all = known.len() as f32;
        let weights: Vec<f32> = has.into_iter().map(|(cards, _)| (1.0 + all / cards).ln()).collect();
        said.shrink_to_fit();
        let weigh = |words: Range<u32>| Line {
            weight: said[words.start as usize..words.end as usize].iter().map(|word| weights[*word as usize]).sum(),
            words,
        };
        Alike {
            cards: known,
            lines: ends.into_iter().map(weigh).collect(),
            said,
            words: words.places,
            weights,
        }
    }

    /// The cards that come nearest, those with an open slot too. `pick` shows
    /// the model the first ones that the request can fill.
    pub fn nearest(&self, request: &str) -> Vec<&'static Card> {
        self.all_scores(request).into_iter().map(|(_, known)| known.card).take(pick::NEAR).collect()
    }

    /// The cards without an open slot that share a word, the best first. A score
    /// is how much of the request and of the closest line of the card is in both.
    pub fn scores(&self, request: &str) -> Vec<(f32, &'static Card)> {
        let all = self.all_scores(request).into_iter().filter(|(_, known)| !known.is_open);
        all.map(|(score, known)| (score, known.card)).collect()
    }

    /// The place of a word of the cards, or of the one this is a slip of.
    fn place_of(&self, word: &str) -> Option<usize> {
        let meant = || {
            let near = self.words.iter().filter(|(right, _)| request::is_near(word, right));
            // The one that says most, and always the same of two.
            near.max_by(|(a, x), (b, y)| self.weights[**x as usize].total_cmp(&self.weights[**y as usize]).then(b.cmp(a)))
        };
        let at = self.words.get(word).or_else(|| request::is_no_word(word).then(meant).flatten().map(|(_, at)| at));
        at.map(|at| *at as usize)
    }

    fn all_scores(&self, request: &str) -> Vec<(f32, &Known)> {
        let (said, ways) = (about(request), ways_of(request));
        let has_number = split(request).iter().any(|word| word.starts_with(|c: char| c.is_ascii_digit()));
        let (mut of_request, mut in_request) = (0.0, vec![0.0; self.weights.len()]);
        for word in &said {
            // A word no card has says that the request is about something else.
            let weight = self.place_of(word).map_or(NEW_WORD, |word| {
                in_request[word] += self.weights[word];
                self.weights[word]
            });
            of_request += weight;
        }
        let score = |known: &Known| {
            let near = |line: &Line| {
                let words = &self.said[line.words.start as usize..line.words.end as usize];
                let common: f32 = words.iter().map(|word| in_request[*word as usize]).sum();
                2.0 * common / (of_request + line.weight).max(f32::EPSILON)
            };
            let best = self.lines[known.lines.clone()].iter().map(near).fold(0.0, f32::max);
            let takes_number = known.card.slots.iter().any(|(_, slot)| matches!(slot, Slot::Number { .. } | Slot::Percent { .. }));
            let gains = if has_number && takes_number { NUMBER } else { 0.0 };
            let loses = if goes_against(&ways, known.card.way) { OTHER_WAY } else { 0.0 };
            if best > 0.0 {
                best + gains - loses
            } else {
                0.0
            }
        };
        let mut all: Vec<(f32, &Known)> = self.cards.iter().map(|known| (score(known), known)).filter(|(score, _)| *score > 0.0).collect();
        // "Window to the left" shares one word with many cards, and the way tells
        // them apart.
        let named = |known: &Known| ways.contains(&known.card.way);
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then(named(b.1).cmp(&named(a.1))));
        all
    }
}

/// The words of a text that say which card it is about. A number says nothing
/// of that.
fn about(text: &str) -> Vec<String> {
    let mut words = told(text);
    words.retain(|word| word != "percent" && !word.starts_with(|c: char| c.is_ascii_digit()));
    words
}

/// True for a slot that can hold anything, so that a card with it has no
/// phrase that can be spelled out.
fn is_open(slot: Slot) -> bool {
    !matches!(slot, Slot::Number { .. } | Slot::Percent { .. } | Slot::Side)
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

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Every card there is, without those that only tests have.
    pub fn deck() -> Vec<&'static Card> {
        cards::all().filter(|card| !card.id.starts_with("test.")).collect()
    }

    pub fn card(id: &str) -> &'static Card {
        deck().iter().copied().find(|card| card.id == id).unwrap()
    }

    fn alike() -> Alike {
        Alike::of(deck().iter().copied())
    }

    /// Each card has everyday lines, and none of them is for nobody.
    #[test]
    fn every_card_has_everyday_lines() {
        let lines: Vec<(&str, &str)> = LIKE
            .iter()
            .flat_map(|file| file.lines())
            .filter(|line| !line.starts_with('#'))
            .map(|line| line.split_once('\t').unwrap())
            .collect();
        // These are another card with a number or a time, and the lines lead there.
        let twins = [
            "charge.limit_to",
            "quiet.for_until",
            "power.later_at",
            "power.keep_in",
            "power.keep_at",
            "power.no_in",
            "power.longer",
            "power.when",
            "quiet.longer_by",
            "timer.pause_of",
            "quiet.left",
            "quiet.off_at",
            "timer.left_of",
            "window.bigger_by",
            "window.smaller_by",
            "window.wider_by",
            "window.narrower_by",
            "window.taller_by",
            "window.shorter_by",
            "window.join_side",
            // `remind` makes it, from a request with a day in it.
            "remind.on",
        ];
        for card in deck().into_iter().filter(|card| !twins.contains(&card.id)) {
            let own = lines.iter().filter(|(id, _)| *id == card.id).count();
            assert!(own >= 8, "{} has {own}", card.id);
        }
        for (id, line) in &lines {
            assert!(deck().iter().any(|card| card.id == *id), "{id}");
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
        // `pick` checks that the app is there, so it may see that card.
        assert!(alike.nearest("open firefox").iter().any(|card| card.id == "open.app"));
        assert!(alike.nearest("turn the screen of this window to the left").len() <= crate::pick::NEAR);
    }

    /// The table looks at each word of a phrase once. What it has for a card is the
    /// same as when each line is read whole.
    #[test]
    fn a_card_has_each_line_of_its_phrases_once() {
        let alike = alike();
        let names: HashMap<u32, &str> = alike.words.iter().map(|(word, at)| (*at, word.as_str())).collect();
        let sorted = |mut line: Vec<String>| {
            line.sort();
            line
        };
        for known in alike.cards.iter().step_by(7) {
            let card = known.card;
            let title = card.slots.iter().fold(card.title.to_string(), |title, (name, _)| title.replace(&format!("{{{name}}}"), ""));
            let phrases = phrase::all().iter().filter(|phrase| phrase.card.id == card.id);
            let own = LIKE.iter().flat_map(|file| file.lines()).filter_map(|line| line.strip_prefix(card.id)?.strip_prefix('\t'));
            let texts = phrases.flat_map(|phrase| phrase::spelled(phrase, SPELLED)).chain([title]).chain(own.map(String::from));
            let whole: HashSet<Vec<String>> = texts.map(|text| sorted(about(&text))).filter(|line| !line.is_empty()).collect();
            let lines = &alike.lines[known.lines.clone()];
            let told = |line: &Line| {
                sorted(
                    alike.said[line.words.start as usize..line.words.end as usize]
                        .iter()
                        .map(|at| names[at].to_string())
                        .collect(),
                )
            };
            assert_eq!(lines.len(), whole.len(), "{}", card.id);
            assert_eq!(lines.iter().map(told).collect::<HashSet<_>>(), whole, "{}", card.id);
        }
    }

    #[test]
    fn a_slip_still_finds_its_card() {
        let alike = alike();
        for (request, id) in [
            ("windwo to the left", "window.left"),
            ("blutooth off", "bt.off"),
            ("bigger txet", "text.bigger"),
            ("scrensaver", "saver.start"),
        ] {
            let scores = alike.scores(request);
            assert!(scores.iter().take(5).any(|(_, card)| card.id == id), "{request}");
        }
        // Real words stay what they are, and no word is near these.
        for right in ["form", "stark", "zzyzx"] {
            assert_eq!(alike.place_of(right).map(|at| at as u32), alike.words.get(right).copied(), "{right}");
        }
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
}

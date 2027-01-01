//! Which cards a request is like, by the words they share.
//!
//! Each card is known by its title, its phrases and the everyday lines of
//! `src/data/like.tsv`. A word that few cards have says more than one that many
//! have. What this finds is shown as a row and never decides anything.

use crate::cards::{self, Card, Slot, Way};
use crate::find::{split, told};
use crate::phrase;
use std::collections::{HashMap, HashSet};

const LIKE: &str = include_str!("data/like.tsv");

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
    /// Their places in `Alike::weights`.
    words: Vec<usize>,
    /// What they weigh together.
    weight: f32,
}

/// A card and what it is known by.
struct Known {
    card: &'static Card,
    lines: Vec<Line>,
}

/// The words of every card. There are thousands of lines, and each key the user
/// types goes through them, so a word is a number here.
pub struct Alike {
    cards: Vec<Known>,
    words: HashMap<String, usize>,
    /// How much a word says.
    weights: Vec<f32>,
}

impl Alike {
    pub fn load() -> Alike {
        Alike::of(cards::all())
    }

    pub fn of(cards: impl Iterator<Item = &'static Card>) -> Alike {
        let mut like: HashMap<&str, Vec<&str>> = HashMap::new();
        for (card, line) in LIKE.lines().filter_map(|line| line.split_once('\t')) {
            like.entry(card).or_default().push(line);
        }
        let mut words: HashMap<String, usize> = HashMap::new();
        let know = |card: &'static Card| {
            let phrases = phrase::all().iter().filter(|phrase| phrase.card.id == card.id);
            let title = card.slots.iter().fold(card.title.to_string(), |title, (name, _)| title.replace(&format!("{{{name}}}"), ""));
            let texts = std::iter::once(title)
                .chain(phrases.flat_map(|phrase| phrase::spelled(phrase, SPELLED)))
                .chain(like.get(card.id).into_iter().flatten().map(|line| line.to_string()));
            let mut lines: HashSet<Vec<usize>> = HashSet::new();
            for text in texts {
                let mut line: Vec<usize> = about(&text)
                    .into_iter()
                    .map(|word| {
                        let next = words.len();
                        *words.entry(word).or_insert(next)
                    })
                    .collect();
                line.sort_unstable();
                line.dedup();
                lines.insert(line);
            }
            lines.retain(|line| !line.is_empty());
            (card, lines)
        };
        let cards: Vec<_> = cards.filter(|card| !card.slots.iter().any(|(_, slot)| is_open(*slot))).map(know).collect();
        let mut has = vec![0.0; words.len()];
        for (_, lines) in &cards {
            for word in lines.iter().flatten().collect::<HashSet<_>>() {
                has[*word] += 1.0;
            }
        }
        let all = cards.len() as f32;
        let weights: Vec<f32> = has.into_iter().map(|cards: f32| (1.0 + all / cards).ln()).collect();
        let weigh = |words: Vec<usize>| Line {
            weight: words.iter().map(|word| weights[*word]).sum(),
            words,
        };
        let known = |(card, lines): (_, HashSet<Vec<usize>>)| Known {
            card,
            lines: lines.into_iter().map(weigh).collect(),
        };
        let cards = cards.into_iter().map(known).collect();
        Alike { cards, words, weights }
    }

    /// The cards without an open slot that share a word, the best first. A score
    /// is how much of the request and of the closest line of the card is in both.
    pub fn scores(&self, request: &str) -> Vec<(f32, &'static Card)> {
        let (said, ways) = (about(request), ways_of(request));
        let has_number = split(request).iter().any(|word| word.starts_with(|c: char| c.is_ascii_digit()));
        let (mut of_request, mut in_request) = (0.0, vec![0.0; self.weights.len()]);
        for word in &said {
            // A word no card has says that the request is about something else.
            let weight = self.words.get(word).map_or(NEW_WORD, |word| {
                in_request[*word] += self.weights[*word];
                self.weights[*word]
            });
            of_request += weight;
        }
        let score = |known: &Known| {
            let near = |line: &Line| {
                let common: f32 = line.words.iter().map(|word| in_request[*word]).sum();
                2.0 * common / (of_request + line.weight).max(f32::EPSILON)
            };
            let best = known.lines.iter().map(near).fold(0.0, f32::max);
            let takes_number = known.card.slots.iter().any(|(_, slot)| matches!(slot, Slot::Number { .. } | Slot::Percent { .. }));
            let gains = if has_number && takes_number { NUMBER } else { 0.0 };
            let loses = if goes_against(&ways, known.card.way) { OTHER_WAY } else { 0.0 };
            if best > 0.0 {
                best + gains - loses
            } else {
                0.0
            }
        };
        let mut all: Vec<(f32, &'static Card)> = self.cards.iter().map(|known| (score(known), known.card)).filter(|(score, _)| *score > 0.0).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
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
    use crate::cards::{Effect, Enter, How, Leaves, Owner};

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
        Alike::of(deck().iter().copied())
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
}

//! What goes on from something Makase said: an answer to its question, or
//! "that's not what I wanted".

use crate::cards::{Card, Here, Read, Slot, Value};
use crate::find::Row;
use crate::phrase::{self, Fits, Kind, Phrase, Said};
use crate::reader;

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

// place: follow-and-lists fills the two below.

/// The card of `open` with the words of this request in its empty slot. `None`
/// for a request that is no answer to the question.
pub fn goes_on(_request: &str, _open: Option<&Open>, _here: &Here) -> Option<Read> {
    None
}

/// The event for a request that says something is wrong and names no change, and
/// the rows in it with what they do.
pub fn answers(_request: &str, _here: &Here) -> Option<(serde_json::Value, Vec<Row>)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;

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
}

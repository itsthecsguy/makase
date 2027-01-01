//! Reads a request with the cards, without the model.

use crate::apps::Shelf;
use crate::cards::{self, Evidence, Here, Read};
use crate::catalog::Catalog;
use crate::grammar::Lists;
use crate::hints::{close_edge, open_edge};
use crate::lists::{self, Sources};
use crate::phrase::{self, Fits, Kind};
use crate::system::{Paths, System};
use serde_json::{json, Value};

/// What the cards make of a request. Anything but a whole fit is `No`.
pub fn read(request: &str, here: &Here) -> Read {
    let words: Vec<&str> = request.split_whitespace().map(|word| close_edge(open_edge(word))).filter(|word| !word.is_empty()).collect();
    let mut out = None;
    for phrase in phrase::all() {
        let fit = match phrase::fits(phrase, &words, here) {
            Fits::No => continue,
            Fits::Out(why) => {
                out.get_or_insert(why);
                continue;
            }
            Fits::Yes(fit) => fit,
        };
        let evidence = if phrase.kind == Kind::Say && !fit.repaired { Evidence::Whole } else { Evidence::Likely };
        // A card that cannot be done on this desktop is left to the steps after
        // this one.
        if let Ok(reading) = cards::act(phrase.card, fit.values, evidence, here) {
            return Read::One(reading);
        }
    }
    out.map_or(Read::No, Read::Out)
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
    json!({
        "text": text,
        "card": one.and_then(|reading| reading.card).map(|card| card.id),
        "evidence": one.map(|reading| reading.evidence),
        "values": one.map(|reading| &reading.values),
        "which": which,
        "out": out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::cards::tests::Kit;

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
            json!({ "text": "flip the test switch", "card": "test.flip", "evidence": "whole", "values": [], "which": [], "out": null })
        );
        assert_eq!(
            line("nothing of this"),
            json!({ "text": "nothing of this", "card": null, "evidence": null, "values": null, "which": [], "out": null })
        );
    }
}

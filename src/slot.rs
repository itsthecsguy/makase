//! What fills the slots of a phrase.

use crate::apps;
use crate::cards::{Here, Slot, Value};
use crate::fast;

pub enum Took {
    No,
    Yes(Value),
    /// A value of the right kind and out of range. This is the range in words.
    Out(String),
}

pub const SIDES: &[&str] = &["left", "right", "top", "bottom"];

/// The digits of a number from one to ten that is written as a word.
pub fn number_word(word: &str) -> Option<&'static str> {
    const WORDS: &[(&str, &str)] = &[
        ("one", "1"),
        ("two", "2"),
        ("three", "3"),
        ("four", "4"),
        ("five", "5"),
        ("six", "6"),
        ("seven", "7"),
        ("eight", "8"),
        ("nine", "9"),
        ("ten", "10"),
    ];
    WORDS.iter().find(|(name, _)| *name == word).map(|(_, digits)| *digits)
}

/// What these words fill a slot with, all of them together.
pub fn take(slot: Slot, words: &[&str], here: &Here) -> Took {
    let yes = |value: Option<Value>| value.map_or(Took::No, Took::Yes);
    let text = words.join(" ");
    let name = |found: Option<String>| found.map(|name| Value { id: name.clone(), says: name });
    match slot {
        Slot::Number { min, max } => match words {
            [word] => number(word, min, max, ""),
            _ => Took::No,
        },
        Slot::Percent { min, max } => match words {
            [word] => number(word.strip_suffix('%').unwrap_or(word), min, max, "%"),
            [word, "%" | "percent"] => number(word, min, max, "%"),
            _ => Took::No,
        },
        Slot::Side => yes(name(SIDES.iter().find(|side| text.eq_ignore_ascii_case(side)).map(|side| side.to_string()))),
        Slot::Text => yes(name((!text.is_empty()).then_some(text))),
        Slot::Theme => yes(name(fast::theme_named(&text, here.lists))),
        Slot::Font => yes(name(fast::font_named(&text, here.lists))),
        // Two apps with one name are for the reader to ask about.
        Slot::App => match here.apps.named(words)[..] {
            [app] => Took::Yes(Value {
                id: app.id.clone(),
                says: app.name.clone(),
            }),
            [] => yes(here.apps.missing(words)),
            _ => Took::No,
        },
        Slot::Site => yes(apps::site_named(words, here.apps)),
        Slot::Address => match words {
            [word] => yes(apps::address(word)),
            _ => Took::No,
        },
        Slot::Folder => yes(apps::folder_named(words)),
    }
}

fn number(word: &str, min: i64, max: i64, unit: &str) -> Took {
    let lower = word.to_lowercase();
    let digits = number_word(&lower).unwrap_or(&lower);
    let bare = digits.strip_prefix('-').unwrap_or(digits);
    if bare.is_empty() || !bare.bytes().all(|byte| byte.is_ascii_digit()) {
        return Took::No;
    }
    match digits.parse::<i64>() {
        Ok(n) if (min..=max).contains(&n) => Took::Yes(Value {
            id: n.to_string(),
            says: n.to_string(),
        }),
        _ => Took::Out(format!("Give a number from {min}{unit} to {max}{unit}.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;

    fn took(slot: Slot, words: &[&str]) -> String {
        match take(slot, words, &Kit::new().here()) {
            Took::No => "no".into(),
            Took::Yes(value) => value.id,
            Took::Out(why) => why,
        }
    }

    #[test]
    fn numbers_sides_and_names_fill_their_slots() {
        let workspace = Slot::Number { min: 1, max: 10 };
        for (words, wanted) in [
            (&["4"][..], "4"),
            (&["four"], "4"),
            (&["04"], "4"),
            (&["14"], "Give a number from 1 to 10."),
            (&["-1"], "Give a number from 1 to 10."),
            (&["99999999999999999999"], "Give a number from 1 to 10."),
            (&["4th"], "no"),
            (&["-"], "no"),
            (&["4", "5"], "no"),
        ] {
            assert_eq!(took(workspace, words), wanted, "{words:?}");
        }
        let volume = Slot::Percent { min: 0, max: 100 };
        for (words, wanted) in [
            (&["40%"][..], "40"),
            (&["40"], "40"),
            (&["40", "percent"], "40"),
            (&["140%"], "Give a number from 0% to 100%."),
            (&["%"], "no"),
        ] {
            assert_eq!(took(volume, words), wanted, "{words:?}");
        }
        assert_eq!((took(Slot::Side, &["Left"]), took(Slot::Side, &["middle"])), ("left".into(), "no".into()));
        assert_eq!((took(Slot::Theme, &["tokyo", "night"]), took(Slot::Theme, &["mars"])), ("Tokyo Night".into(), "no".into()));
        assert_eq!(took(Slot::Font, &["hack", "nerd", "font"]), "Hack Nerd Font");
        assert_eq!(took(Slot::Text, &["Cats", "in", "hats"]), "Cats in hats");
    }
}

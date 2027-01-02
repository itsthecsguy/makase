//! One unit in another: "5 miles in km", "how many minutes are in 3 days" and "20 c
//! in fahrenheit". Only what has a fixed size, so no money. It is read as a sum is,
//! by the card `ask.sum`.

use crate::slot::number_word;

/// Two units of one kind can be turned into each other.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Length,
    Weight,
    Time,
    Volume,
    Data,
    Speed,
    Heat,
}
use Kind::*;

/// The ways to write a unit, what the answer calls it, and how many of the
/// smallest one it is. A pint and a gallon are the ones of the United States.
const UNITS: &[(Kind, &str, &str, f64)] = &[
    (Length, "mm millimeter millimeters millimetre millimetres", "mm", 0.001),
    (Length, "cm centimeter centimeters centimetre centimetres", "cm", 0.01),
    (Length, "m meter meters metre metres", "m", 1.0),
    (Length, "km kms kilometer kilometers kilometre kilometres", "km", 1000.0),
    (Length, "inch inches", "inches", 0.0254),
    (Length, "ft foot feet", "feet", 0.3048),
    (Length, "yd yard yards", "yards", 0.9144),
    (Length, "mile miles mi", "miles", 1609.344),
    (Weight, "g gram grams gramme grammes", "g", 0.001),
    (Weight, "kg kgs kilo kilos kilogram kilograms", "kg", 1.0),
    (Weight, "ton tons tonne tonnes", "tonnes", 1000.0),
    (Weight, "oz ounce ounces", "ounces", 0.028_349_523_125),
    (Weight, "lb lbs pound pounds", "pounds", 0.453_592_37),
    (Weight, "stone stones", "stone", 6.350_293_18),
    (Time, "second seconds sec secs", "seconds", 1.0),
    (Time, "minute minutes min mins", "minutes", 60.0),
    (Time, "hour hours hr hrs", "hours", 3600.0),
    (Time, "day days", "days", 86_400.0),
    (Time, "week weeks", "weeks", 604_800.0),
    (Time, "year years", "years", 31_536_000.0),
    (Time, "leapyear", "leap years", 31_622_400.0),
    (Volume, "ml milliliter milliliters millilitre millilitres", "ml", 0.001),
    (Volume, "l liter liters litre litres", "liters", 1.0),
    (Volume, "tsp teaspoon teaspoons", "teaspoons", 0.004_928_921_593_75),
    (Volume, "tbsp tablespoon tablespoons", "tablespoons", 0.014_786_764_781_25),
    (Volume, "cup cups", "cups", 0.236_588_236_5),
    (Volume, "pint pints", "US pints", 0.473_176_473),
    (Volume, "gallon gallons", "US gallons", 3.785_411_784),
    (Data, "kb kilobyte kilobytes", "KB", 1e3),
    (Data, "mb megabyte megabytes meg megs", "MB", 1e6),
    (Data, "gb gigabyte gigabytes gig gigs", "GB", 1e9),
    (Data, "tb terabyte terabytes", "TB", 1e12),
    (Speed, "kmh kph km/h", "km/h", 1.0),
    (Speed, "mph", "mph", 1.609_344),
    (Heat, "c celsius centigrade \u{b0}c", "\u{b0}C", 0.0),
    (Heat, "f fahrenheit \u{b0}f", "\u{b0}F", 0.0),
];

type Unit = (Kind, &'static str, f64);

fn unit(word: &str) -> Option<Unit> {
    let (kind, _, name, size) = UNITS.iter().find(|(_, words, ..)| words.split(' ').any(|one| one == word))?;
    Some((*kind, name, *size))
}

/// "5 miles" and "a day", and how many words that takes. "5km" is one word.
fn amount(words: &[&str]) -> Option<(f64, Unit)> {
    let number = |word: &str| match word {
        "a" | "an" | "one" => Some(1.0),
        "half" => Some(0.5),
        word => number_word(word)
            .unwrap_or(word)
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && word.starts_with(|c: char| c.is_ascii_digit() || "-.".contains(c)) || number_word(word).is_some()),
    };
    match words {
        [joined] => {
            let at = joined.find(|c: char| !(c.is_ascii_digit() || "-.".contains(c))).filter(|at| *at > 0)?;
            Some((number(&joined[..at])?, unit(&joined[at..])?))
        }
        [count, "degrees" | "degree" | "deg", name] | ["half", count @ ("a" | "an"), name] if *count != "half" => {
            let count = if words[0] == "half" { 0.5 } else { number(count)? };
            Some((count, unit(name)?))
        }
        [count, name] => Some((number(count)?, unit(name)?)),
        // "5 feet 11" and "1 hour 20 minutes". The second one is a part of the first.
        [count, name, more @ ..] if more.len() <= 3 => {
            let (kind, name, size) = unit(name)?;
            let more = more.strip_prefix(&["and"]).unwrap_or(more);
            let (rest, (other, _, part)) = match more {
                [inches] if name == "feet" => (number(inches)?, unit("inches")?),
                _ => amount(more)?,
            };
            (kind == other && kind != Heat && part < size).then_some((number(count)? + rest * part / size, (kind, name, size)))
        }
        _ => None,
    }
}

/// So much of one unit in another: 1.5 liters in ml is 1500.
pub fn turned(count: f64, from: &str, to: &str) -> Option<f64> {
    let (from, (other, _, size)) = (unit(from)?, unit(to)?);
    (from.0 == other).then(|| among(from, size, count))
}

fn among((kind, name, size): Unit, other_size: f64, count: f64) -> f64 {
    match (kind, name) {
        (Heat, "\u{b0}C") => count * 1.8 + 32.0,
        (Heat, _) => (count - 32.0) / 1.8,
        _ => count * size / other_size,
    }
}

/// "5 miles is 8.047 km." `None` for what is no such question.
pub fn answer(text: &str) -> Option<String> {
    let text = text.to_lowercase().replace("leap year", "leapyear").replace('\u{2019}', "'");
    // `5'10` is 5 feet and 10 inches.
    let text = match text.split_once('\'') {
        Some((feet, rest)) if !feet.is_empty() && feet.bytes().all(|byte| byte.is_ascii_digit()) && rest.starts_with(|c: char| c.is_ascii_digit()) => {
            format!("{feet} feet {}", rest.replace('"', ""))
        }
        _ => text,
    };
    // "3 and a half cups".
    let text = match text.split_once(" and a half ") {
        Some((count, rest)) if count.bytes().all(|byte| byte.is_ascii_digit()) => format!("{count}.5 {rest}"),
        _ => text,
    };
    let mut words: Vec<&str> = text.split_whitespace().filter(|word| !["about", "roughly"].contains(word)).collect();
    // "6 ounces of chocolate in grams". What it is of changes no weight.
    let to = words.iter().rposition(|word| ["in", "to", "into"].contains(word));
    if let (Some(of), Some(to)) = (words.iter().position(|word| *word == "of"), to) {
        if (2..=3).contains(&(to.saturating_sub(of))) && amount(&words[..of]).is_some() {
            words.drain(of..to);
        }
    }
    // "Km is 5 miles" stands behind "how many", and "5 miles in km" on its own.
    let (from, to) = (1..words.len()).find_map(|at| {
        let (front, back) = (&words[..at], &words[at + 1..]);
        match (words[at], front) {
            ("in" | "to" | "into" | "as", _) if back.len() == 1 && amount(front).is_some() => Some((amount(front)?, unit(back[0])?)),
            ("is" | "are" | "in" | "makes" | "make", [name]) => {
                let back = back.strip_prefix(&["there"]).unwrap_or(back);
                let back = back.strip_prefix(&["in"]).unwrap_or(back);
                Some((amount(back)?, unit(name)?))
            }
            _ => None,
        }
    })?;
    let ((count, (kind, name, size)), (other, other_name, other_size)) = (from, to);
    if kind != other || name == other_name {
        return None;
    }
    let result = among((kind, name, size), other_size, count);
    let name = match name {
        _ if count != 1.0 => name,
        "feet" => "foot",
        "inches" => "inch",
        "tonnes" => "tonne",
        name if name.len() > 3 && !name.contains('/') => name.trim_end_matches('s'),
        name => name,
    };
    Some(format!("{} {name} is {} {other_name}.", shown(count), shown(result)))
}

/// Four digits that count, and no zero at the end. A whole number stays whole.
pub fn shown(number: f64) -> String {
    let size = if number == 0.0 { 0 } else { number.abs().log10().floor() as i32 };
    let digits = if number.fract().abs() < 1e-9 { 0 } else { (3 - size).clamp(0, 9) as usize };
    let text = format!("{number:.digits$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_is_told_in_another() {
        for (text, wanted) in [
            ("5 miles in km", "5 miles is 8.047 km."),
            ("5 feet 11 in cm", "5.917 feet is 180.3 cm."),
            ("1 hour 20 minutes in minutes", "1.333 hours is 80 minutes."),
            ("5'11 in cm", "5.917 feet is 180.3 cm."),
            ("km is 5 miles", "5 miles is 8.047 km."),
            ("km are in 5 miles", "5 miles is 8.047 km."),
            ("minutes are in 3 days", "3 days is 4320 minutes."),
            ("seconds are there in a day", "1 day is 86400 seconds."),
            ("days in a leap year", "1 leap year is 366 days."),
            ("minutes in a week", "1 week is 10080 minutes."),
            ("20 c in fahrenheit", "20 \u{b0}C is 68 \u{b0}F."),
            ("350 degrees fahrenheit to celsius", "350 \u{b0}F is 176.7 \u{b0}C."),
            ("70f in c", "70 \u{b0}F is 21.11 \u{b0}C."),
            ("30cm to inches", "30 cm is 11.81 inches."),
            ("half a cup in ml", "0.5 cups is 118.3 ml."),
            ("180 lbs to kg", "180 pounds is 81.65 kg."),
            ("1.5 tb in gb", "1.5 TB is 1500 GB."),
            ("6 ounces of chocolate in grams", "6 ounces is 170.1 g."),
            ("3 and a half cups in ml", "3.5 cups is 828.1 ml."),
        ] {
            assert_eq!(answer(text).as_deref(), Some(wanted), "{text}");
        }
        for text in [
            "5 miles",
            "km",
            "5 miles in kg",
            "2 cups of flour in grams",
            "5 miles in the bar",
            "100 usd in euros",
            "apps in 3 windows",
            "days until friday",
            "5 in 3",
            "c in a bar",
            "3 days in days",
            "in",
            "",
        ] {
            assert_eq!(answer(text), None, "{text}");
        }
    }
}

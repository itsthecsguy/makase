//! Reads by how much something should change, or to what: "turn up the volume 20",
//! "a bit quieter, maybe 10 less", "mic to 80", "the text twice as big".
//!
//! It comes after the phrases, for what fits none of them. As in `values.rs` each
//! word has to be known, and there is one thing and one amount. The plan then has
//! the value it comes to, worked out from the one there is now.

use crate::cards::Here;
use crate::hints::{close_edge, open_edge};
use crate::journal::{self, Undo};
use crate::{look, outside, phrase, request, settings, slot, wish};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Thing {
    Sound,
    Microphone,
    Light,
    Text,
    Gaps,
    KeyLight,
    Everything,
}

/// How much, before it is known how much there is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Amount {
    To(i64),
    /// As little as there is, or as much.
    Least,
    Most,
    /// A number that stands apart from the way, as in "a bit louder, 60". Where
    /// that is no way up, it is by so much.
    Toward {
        n: i64,
        way: i64,
    },
    /// So many more, or fewer below 0.
    By(i64),
    /// So many parts out of a hundred of what there is now.
    Share(i64),
    /// A step, as the cards without a number take it.
    Step(i64),
    /// What it was before Makase changed it.
    Before,
}

/// What a request comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Level {
    /// A card and its value.
    Card(&'static str, Option<String>),
    /// The same as this order. The number in the request does not fit it.
    Near(&'static str),
    /// Why there is no plan, as a sentence for the user.
    Out(String),
}

const MIC: &str = "mic microphone mike micro";
const SOUND: &str = "volume vol sound audio loudness speaker speakers headphones headphone headset";
const LOUD: &str = "loud louder quiet quieter soft softer";
const LIGHT: &str = "brightness backlight bright brighter brighten dim dimmer dark darker darken";
const TEXT: &str = "text font fonts letters fontsize textsize lettering";
const GAPS: &str = "gap gaps";
const SPACE: &str = "space spaces spacing room";
const KEYS: &str = "keyboard keys";
const ALL: &str = "everything things icons";

const UP: &str = "up louder brighter brighten higher more raise increase boost bump crank plus bigger larger enlarge grow wider lift";
const DOWN: &str = "down quieter softer dimmer dim darker darken lower less decrease reduce minus smaller shrink narrower tighter knock";
/// These take something away without a number: "cut the mic", "drop the mic".
const CUTS: &str = "cut drop";
/// What says what is wrong. The way is the other one.
const TOO_MUCH: &str = "loud bright big high large huge wide";
const TOO_LITTLE: &str = "quiet soft dark dim small tiny low narrow faint";

const PARTS: &str = "half halve halved halves double doubled twice third quarter thirds quarters times";
const MAY: &str = "level levels gain setting settings size sizes percent points point than is be currently present about around roughly maybe exactly approx say something \
    its what how as bring take get keep pixels px wide everywhere db percentage by with to at on up of from them me people others call meeting again still too so not \
    enough back was before restore return like off current currently max maximum full minimum lowest highest quietest loudest dimmest brightest biggest largest smallest tiniest possible entirely";
const STEPS: &str = "step steps notch notches tick ticks click clicks";

fn has(list: &str, word: &str) -> bool {
    request::in_list(list, word)
}

struct Said {
    words: Vec<String>,
    /// A comma or the like stands behind it.
    ends: Vec<bool>,
}

impl Said {
    fn any(&self, list: &str) -> bool {
        self.words.iter().any(|word| has(list, word))
    }

    fn at(&self, at: usize) -> &str {
        self.words.get(at).map_or("", String::as_str)
    }

    fn before(&self, at: usize) -> &str {
        at.checked_sub(1).map_or("", |at| self.at(at))
    }
}

/// The words in small letters, each number in digits with its sign and without
/// "percent".
fn said(request: &str) -> Said {
    let mut said = Said {
        words: Vec::new(),
        ends: Vec::new(),
    };
    for typed in request.split_whitespace() {
        let ends = typed.ends_with([',', '.', '!', ';', ':']);
        let bare = close_edge(open_edge(typed)).to_lowercase();
        // `plain` takes the sign for a dash.
        let signed = bare.strip_prefix(['+', '-']).filter(|rest| is_number(rest));
        if let Some(number) = signed {
            said.words.push(if bare.starts_with('+') { "plus" } else { "minus" }.into());
            said.ends.push(false);
            said.words.push(number.trim_end_matches('%').into());
            said.ends.push(ends);
            continue;
        }
        let word = phrase::plain(&bare);
        if word.is_empty() || ["%", "percent", "pct"].contains(&word.as_str()) {
            if let Some(last) = said.ends.last_mut() {
                *last |= ends;
            }
            continue;
        }
        for word in word.split(' ') {
            let word = slot::number_word(word).unwrap_or(if word == "zero" { "0" } else { word });
            let word = if is_number(word) { word.trim_end_matches('%') } else { word };
            // "Thirty five" is one number.
            let tens = said
                .words
                .last()
                .and_then(|last| last.parse::<i64>().ok())
                .filter(|last| (20..100).contains(last) && last % 10 == 0);
            match (tens, word.parse::<i64>()) {
                (Some(tens), Ok(one)) if (1..10).contains(&one) && !said.ends.last().is_some_and(|ends| *ends) => {
                    *said.words.last_mut().expect("there is one") = (tens + one).to_string();
                    *said.ends.last_mut().expect("there is one") = ends;
                }
                _ => {
                    said.words.push(word.into());
                    said.ends.push(ends);
                }
            }
        }
    }
    said
}

fn is_number(word: &str) -> bool {
    let digits = word.trim_end_matches('%');
    !digits.is_empty() && digits.len() < 5 && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// What a request asks a level to be. `None` if it is about no level, or if it has
/// more in it than that.
pub fn read(request: &str, here: &Here) -> Option<Level> {
    let (thing, amount) = asked(request)?;
    resolved(thing, amount, here).unwrap_or_else(|why| Some(Level::Out(why)))
}

fn asked(request: &str) -> Option<(Thing, Amount)> {
    if request.trim_end().ends_with('?') && !["can ", "could ", "would ", "will "].iter().any(|asks| request.to_lowercase().starts_with(asks)) {
        return None;
    }
    let said = said(request);
    let words: Vec<&str> = said.words.iter().map(String::as_str).collect();
    if words.len() < 2 || words.len() > 18 || wish::is_question(&words) {
        return None;
    }
    // "Some music, volume 30" wants music as well.
    if words.windows(2).any(|two| two[0] == "some" && ["music", "song", "noise"].contains(&two[1])) {
        return None;
    }
    let (thing, own) = thing(&said)?;
    let lists = [own, UP, DOWN, CUTS, TOO_MUCH, TOO_LITTLE, PARTS, MAY, STEPS];
    let known = |word: &&str| is_number(word) || wish::is_idle(word) || lists.iter().any(|list| has(list, word));
    if !words.iter().all(known) {
        return None;
    }
    let amount = amount(&said, thing)?;
    // Between two windows is one of the two gaps, and a part of it goes for both.
    if thing == Thing::Gaps && said.any("between around") && !matches!(amount, Amount::Share(_)) {
        return None;
    }
    Some((thing, amount))
}

/// What it is about, with the words that only this thing takes.
fn thing(said: &Said) -> Option<(Thing, &'static str)> {
    let windows = said.any("windows window") && said.any(SPACE);
    let named = [
        (said.any(KEYS) && said.any("light lights backlight lighting brightness"), Thing::KeyLight),
        (said.any(MIC), Thing::Microphone),
        (said.any(TEXT), Thing::Text),
        (said.any(GAPS) || windows, Thing::Gaps),
    ];
    let first = named.iter().find(|(is_it, _)| *is_it).map(|(_, thing)| *thing);
    let (loud, light) = (said.any(SOUND) || said.any(LOUD), said.any(LIGHT));
    Some(match first {
        Some(Thing::KeyLight) => (Thing::KeyLight, "keyboard keys light lights backlight lighting brightness bright brightest"),
        // "My mic is too loud" is about the microphone, and "the text brighter" about nothing here.
        Some(Thing::Microphone) if !light && !said.any(TEXT) => (Thing::Microphone, "mic microphone mike micro volume sound input loud louder quiet quieter loudness hear"),
        Some(Thing::Text) if !loud && !light => (Thing::Text, "text font fonts letters fontsize textsize lettering screen terminal"),
        Some(Thing::Gaps) if !loud && !light => (Thing::Gaps, "gap gaps space spaces spacing room window windows between around"),
        Some(_) => return None,
        None if loud && light => return None,
        None if loud => (
            Thing::Sound,
            "volume vol sound audio loudness speaker speakers headphones headphone headset music song film movie video noise loud louder quiet quieter soft softer everything",
        ),
        None if light => (
            Thing::Light,
            "brightness backlight bright brighter brighten dim dimmer dark darker darken screen display monitor light",
        ),
        None if said.any(ALL) && said.any("bigger smaller larger") => (Thing::Everything, "everything things icons screen display desktop"),
        // "Turn it down 10" and "bump it up 5 percent". What goes up and down by a
        // number is the sound.
        None => {
            let turns = said.any("turn bump crank knock notch") && said.any("it that") && said.any("up down") && said.words.iter().any(|word| is_number(word));
            return turns.then_some((Thing::Sound, "it that"));
        }
    })
}

fn amount(said: &Said, thing: Thing) -> Option<Amount> {
    let words = &said.words;
    // "Mic back on, volume 60" turns it on as well, and "off" is a switch.
    let switches = |at: usize| match words[at].as_str() {
        "on" => !is_number(said.at(at + 1)) && !has("the my this screen full max", said.at(at + 1)),
        "off" => !is_number(said.before(at)),
        _ => false,
    };
    // "Not so loud, 20" says what is wrong. "Set it to 0, not" takes it back.
    let is_wrong = |next: &str| has("so as that quite enough", next) || [UP, DOWN, TOO_MUCH, TOO_LITTLE].iter().any(|list| has(list, next));
    if (0..words.len()).any(|at| words[at] == "not" && !is_wrong(said.at(at + 1))) {
        return None;
    }
    if thing != Thing::Sound && (0..words.len()).any(switches) || said.any("off") && !words.iter().any(|word| is_number(word)) {
        return None;
    }
    let way = way(said);
    let numbers: Vec<usize> = (0..words.len()).filter(|at| is_number(&words[*at])).collect();
    // "From 30 to 50" names where it is now.
    let numbers: Vec<usize> = match numbers[..] {
        [from, to] if said.before(from) == "from" && said.before(to) == "to" => vec![to],
        _ => numbers,
    };
    if let Some(at) = words.iter().position(|word| has(PARTS, word)) {
        return part(said, at, &numbers, way, thing);
    }
    let steps = words.iter().position(|word| has(STEPS, word));
    match numbers[..] {
        [] if said.any("was before") => said.any("back restore return like as").then_some(Amount::Before),
        [] if said.any("minimum lowest quietest dimmest smallest tiniest") => Some(Amount::Least),
        [] if said.any("max maximum full highest loudest brightest biggest largest") => Some(Amount::Most),
        // "Mic all the way up".
        [] if said.any("entirely") || said.any("all") && said.any("way") => way.map(|way| if way > 0 { Amount::Most } else { Amount::Least }),
        [] => (thing == Thing::Microphone || steps.is_some()).then_some(Amount::Step(way?)),
        [at] => {
            let n: i64 = words[at].parse().ok()?;
            let next = said.at(at + 1);
            let before = said.before(at);
            let apart = at > 0 && said.ends[at - 1];
            if steps == Some(at + 1) {
                return (n < 10).then_some(Amount::Step(way? * n));
            }
            // "10 less", "5 points up" and "20 percent more".
            let behind = if has("points point db sizes size pixels px", next) { said.at(at + 2) } else { next };
            let counted = has(UP, behind) || has(DOWN, behind);
            // "I am 71" is no size, and "the screen is 2 bright" has a slang word for too.
            if has("im am its", before) || n < 5 && (has(TOO_MUCH, next) || has(TOO_LITTLE, next)) {
                return None;
            }
            if next == "of" && said.any("now current currently what") {
                return Some(Amount::Share(n));
            }
            // "Take 15 off the volume".
            if next == "off" {
                return has("take knock cut", &words[0]).then_some(Amount::By(-n));
            }
            // "Turn up the volume 20" has the way first and no word for where to.
            let led = has("by with plus minus", before) || has("up down", before) && !apart;
            // "Turn the sound down at 10" is for later.
            if before == "at" && (said.any(UP) || said.any(DOWN)) {
                return None;
            }
            if has("to at it", before) && !counted {
                return Some(Amount::To(n));
            }
            match way {
                Some(way) if counted || led || !apart && !said.any("to at") => Some(Amount::By(way * n)),
                Some(way) => Some(Amount::Toward { n, way }),
                None if counted || led => None,
                None => Some(Amount::To(n)),
            }
        }
        _ => None,
    }
}

/// Up, down, or what is too much or too little the other way round.
fn way(said: &Said) -> Option<i64> {
    let cuts = said.any(CUTS) && said.words.iter().any(|word| is_number(word) || has(PARTS, word));
    let (up, down) = (said.any(UP), said.any(DOWN) || cuts);
    let wrong = said.any("too so way not very");
    match (up, down) {
        (true, false) => Some(1),
        (false, true) => Some(-1),
        (true, true) => None,
        _ if wrong && !said.any("not") => match (said.any(TOO_MUCH), said.any(TOO_LITTLE)) {
            (true, false) => Some(-1),
            (false, true) => Some(1),
            _ => None,
        },
        _ => None,
    }
}

/// "Half the gaps", "twice as big", "down by a quarter" and "three quarters volume".
fn part(said: &Said, at: usize, numbers: &[usize], way: Option<i64>, thing: Thing) -> Option<Amount> {
    let word = said.at(at);
    if said.words.iter().filter(|word| has(PARTS, word)).count() > 1 {
        return None;
    }
    let count = match numbers {
        [] => 1,
        [one] if one + 1 == at => said.at(*one).parse().ok()?,
        _ => return None,
    };
    // "Turn the volume up twice" is two times a step.
    if word == "twice" && !has("as the that what it this", said.at(at + 1)) {
        return None;
    }
    let share = match (word, count) {
        ("double" | "doubled" | "twice", 1) | ("times", 2) => return Some(Amount::Share(200)),
        ("times", 3) => return Some(Amount::Share(300)),
        ("half" | "halve" | "halved" | "halves", 1) => 50,
        ("third", 1) => 33,
        ("thirds", 2) => 66,
        ("quarter", 1) => 25,
        ("quarters", 3) => 75,
        _ => return None,
    };
    let before = said.before(at);
    let lead = if ["a", "1", "about", "around"].contains(&before) {
        at.checked_sub(2).map_or("", |at| said.at(at))
    } else {
        before
    };
    // A percentage has a middle. Half of the text is half of what it is now.
    let has_middle = matches!(thing, Thing::Sound | Thing::Microphone | Thing::Light | Thing::KeyLight);
    let of_now = word.starts_with("halve")
        || lead == "in"
        || said.at(at + 1) == "as"
        || !has("to at", lead) && has("the my this of", said.at(at + 1)) && !word.ends_with("rters") && !word.ends_with("thirds");
    Some(match way {
        Some(way) if lead == "by" => Amount::Share(100 + way * share),
        // "Turn it down a quarter" may be either.
        Some(_) if has_middle && !has("to at in", lead) && !of_now => return None,
        _ if has_middle && !of_now => Amount::To(share),
        _ => Amount::Share(share),
    })
}

/// The card for it, or why not.
fn resolved(thing: Thing, amount: Amount, here: &Here) -> Result<Option<Level>, String> {
    let set = |card, value: i64| Ok(Some(Level::Card(card, Some(value.to_string()))));
    let plain = |card| Ok(Some(Level::Card(card, None)));
    match thing {
        Thing::Sound | Thing::Microphone | Thing::Light => {
            let (card, name, least, step) = match thing {
                Thing::Sound => ("sound.set", "The volume", 0, 5),
                Thing::Microphone => ("mic.set", "The microphone", 0, 10),
                _ => ("light.set", "The brightness", 1, 10),
            };
            match amount {
                Amount::Least => return set(card, if thing == Thing::Sound { step } else { least }),
                Amount::Most => return set(card, 100),
                _ => {}
            }
            if let (Thing::Sound, Amount::By(by)) = (thing, amount) {
                let room = look::level_now(card, here).map_or(100, |now| 100 - now);
                // "Turn up the volume 80" at 40 can only be to 80.
                return match by {
                    1..=100 if by > room && by > 100 - room => set(card, by),
                    1..=100 => set("sound.more", by),
                    -100..=-1 => set("sound.less", -by),
                    _ => Ok(None),
                };
            }
            if let Amount::To(to) = amount {
                return if (least..=100).contains(&to) {
                    set(card, to)
                } else {
                    Err(format!("{name} goes from {least}% to 100%."))
                };
            }
            let now = match thing {
                Thing::Microphone => outside::mic_level(here.sys)?,
                _ => look::level_now(card, here)?,
            };
            let to = match amount {
                Amount::Toward { n, way } if (n - now) * way >= 0 => n,
                Amount::Toward { n, way } => now + way * n,
                Amount::By(by) if by > now && now + by > 100 && by <= 100 => by,
                Amount::By(by) => now + by,
                Amount::Step(steps) => now + steps * step,
                Amount::Share(share) => (now * share + 50) / 100,
                Amount::Before => match thing {
                    Thing::Sound => volume_before(now, here),
                    _ => None,
                }
                .ok_or("Makase does not know what it was before. To set it, say a number from 0 to 100.")?,
                Amount::To(to) => to,
                Amount::Least | Amount::Most => now,
            };
            set(card, to.clamp(least, 100))
        }
        Thing::Text => {
            const USUAL: i64 = 12;
            let (least, most) = (*look::SIZES.start(), *look::SIZES.end());
            let now = look::text_now(here).ok_or("Makase could not read how big the text is.")?;
            let to = match amount {
                Amount::Toward { n, way } if (n - now) * way >= 0 => n,
                Amount::Toward { n, way } => now + way * n,
                // More than any size is a percentage of the usual one.
                Amount::To(to) if (50..=170).contains(&to) => (USUAL * to + 50) / 100,
                Amount::To(to) => to,
                // "20 percent bigger".
                Amount::By(by) if by.abs() >= 10 => now + by.signum() * ((now * by.abs() + 50) / 100).max(1),
                Amount::By(by) | Amount::Step(by) => now + by,
                Amount::Share(share) => (now * share + 50) / 100,
                Amount::Before => return Ok(Some(Level::Near("text size back to normal"))),
                Amount::Least => least,
                Amount::Most => most,
            };
            if look::SIZES.contains(&to) {
                set("text.set", to)
            } else {
                Err(format!("The text size goes from {least} to {most}, and it is {now} now."))
            }
        }
        Thing::Gaps => match amount {
            Amount::Share(50) => plain("gaps.half"),
            Amount::Share(200) => plain("gaps.double"),
            Amount::Step(steps) => plain(if steps > 0 { "gaps.wider" } else { "gaps.narrower" }),
            Amount::To(to) if (0..=50).contains(&to) => set("gaps.set", to),
            Amount::To(_) => Err("The window gaps go from 0 to 50.".into()),
            Amount::By(by @ 1..=50) => set("gaps.more", by),
            Amount::By(by @ -50..=-1) => set("gaps.less", -by),
            _ => Ok(None),
        },
        Thing::KeyLight => match amount {
            Amount::Step(1) => plain("keylight.up"),
            Amount::Step(-1) => plain("keylight.down"),
            Amount::To(0) | Amount::Least => plain("keylight.off"),
            Amount::To(to) if (1..=100).contains(&to) => set("keylight.set", to),
            Amount::Most => set("keylight.set", 100),
            _ => Err("The keyboard light goes up or down a step, or to a number. Type: keyboard light up, or keyboard light to 50%".into()),
        },
        Thing::Everything => match amount {
            Amount::By(by) => Ok(Some(Level::Near(if by > 0 { "make everything bigger" } else { "make everything smaller" }))),
            Amount::Share(share) => Ok(Some(Level::Near(if share > 100 { "make everything bigger" } else { "make everything smaller" }))),
            _ => Ok(None),
        },
    }
}

/// What the volume was before Makase changed it last.
fn volume_before(now: i64, here: &Here) -> Option<i64> {
    let changes = journal::changes(here.paths);
    changes.iter().rev().find_map(|entry| match entry.undo.as_slice() {
        [Undo::Run { argv: then }, Undo::Run { argv: first }] => settings::volume_set_by(first, then),
        [Undo::Run { argv }] => match argv.as_slice() {
            [audio, output, volume, by] if [audio, output, volume] == ["audio", "output", "volume"] => Some(now + by.parse::<i64>().ok()?),
            _ => None,
        },
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;

    /// Sound at 40, the microphone at 60, the screen at 50 and the text at 14.
    fn comes_to(request: &str) -> String {
        let kit = Kit::new();
        kit.sys
            .reply("wpctl get-volume @DEFAULT_AUDIO_SINK@", "Volume: 0.40\n")
            .reply("wpctl get-volume @DEFAULT_AUDIO_SOURCE@", "Volume: 0.60\n")
            .reply("omarchy brightness display", "50%\n")
            .reply("omarchy display text size", "text size: 14 px\n");
        match read(request, &kit.here()) {
            None => "none".into(),
            Some(Level::Card(card, value)) => value.map_or_else(|| card.to_string(), |value| format!("{card} {value}")),
            Some(Level::Near(order)) => format!("{order}?"),
            Some(Level::Out(why)) => why,
        }
    }

    fn all_come_to(wanted: &[(&str, &str)]) {
        let wrong: Vec<String> = wanted
            .iter()
            .filter(|(request, want)| comes_to(request) != *want)
            .map(|(request, want)| format!("{request}: {}, not {want}", comes_to(request)))
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_number_behind_a_way_is_by_so_much() {
        all_come_to(&[
            ("turn up the volume 20", "sound.more 20"),
            ("turn down the volume 10", "sound.less 10"),
            ("turn the sound down by 15 percent", "sound.less 15"),
            ("volume +12", "sound.more 12"),
            ("volume minus 5", "sound.less 5"),
            ("a bit quieter, maybe 10 less", "sound.less 10"),
            ("10 percent louder please", "sound.more 10"),
            ("raise the volume 5 points", "sound.more 5"),
            ("turn it down 10", "sound.less 10"),
            ("bump it up 5 percent", "sound.more 5"),
            ("sound one tick up", "sound.set 45"),
            ("brightness down two steps", "light.set 30"),
            ("increase brightness 10", "light.set 60"),
            ("turn the volume down 60", "sound.less 60"),
            // There is no such way up, so it is to there.
            ("take 15 off the volume", "sound.less 15"),
            ("volume up 20", "sound.more 20"),
            ("volume up 70", "sound.set 70"),
            ("turn up the volume 80", "sound.set 80"),
        ]);
    }

    #[test]
    fn a_number_that_stands_apart_is_how_it_should_be() {
        all_come_to(&[
            ("a bit louder, 60", "sound.set 60"),
            ("louder please, 70 percent", "sound.set 70"),
            ("too loud, 15", "sound.set 15"),
            // Louder than 40 is not 10.
            ("a bit louder, 10", "sound.set 50"),
            ("volume up from 30 to 45", "sound.set 45"),
            ("turn the volume up to 20", "sound.set 20"),
            ("volume three quarters", "sound.set 75"),
            ("volume to two thirds", "sound.set 66"),
            ("turn the volume down by a quarter", "sound.set 30"),
            ("three quarters of the volume", "sound.set 75"),
            ("volume to 75 percent of what it is now", "sound.set 30"),
            ("lowest volume", "sound.set 5"),
        ]);
    }

    #[test]
    fn the_microphone_has_a_level_too() {
        all_come_to(&[
            ("mic to 80", "mic.set 80"),
            ("my microphone at eighty five percent", "mic.set 85"),
            ("mic down 10", "mic.set 50"),
            ("microphone louder by 10", "mic.set 70"),
            ("lower my mic", "mic.set 50"),
            ("my mic is too quiet", "mic.set 70"),
            ("my mic is too quiet, make it 90", "mic.set 90"),
            ("half the mic level", "mic.set 30"),
            ("double my mic gain", "mic.set 100"),
            ("mic volume at full", "mic.set 100"),
            ("microphone to 200%", "The microphone goes from 0% to 100%."),
            ("my microphone is too loud, 60 please", "mic.set 60"),
            ("mic all the way up", "mic.set 100"),
            ("mic back on and volume 60", "none"),
            ("mic back on, volume 60", "none"),
            ("mic off", "none"),
            ("drop the mic", "none"),
            ("cut my mic", "none"),
            ("is my mic at 50", "none"),
            ("use the usb mic", "none"),
        ]);
    }

    #[test]
    fn text_and_gaps_go_by_parts() {
        all_come_to(&[
            ("set the text to 125 percent", "text.set 15"),
            ("text 20 percent bigger", "text.set 17"),
            ("bigger font in the terminal, 16", "text.set 16"),
            ("fontsize 14 in the terminal", "text.set 14"),
            ("make the text twice as big", "The text size goes from 9 to 20, and it is 14 now."),
            ("half the gap between windows", "gaps.half"),
            ("make the gaps half as wide", "gaps.half"),
            ("gaps 8", "gaps.set 8"),
            ("gaps 2 smaller", "gaps.less 2"),
            ("increase the gaps by 4", "gaps.more 4"),
            ("gap between windows 15", "none"),
            ("smallest font", "text.set 9"),
            ("biggest text possible", "text.set 20"),
            ("make the gaps twice as big", "gaps.double"),
            ("everything 20 percent bigger", "make everything bigger?"),
            ("keyboard light down a notch", "keylight.down"),
        ]);
    }

    #[test]
    fn what_has_more_in_it_comes_to_nothing() {
        for request in [
            "dont turn the volume up 20",
            "volume 20 at 5 pm",
            "turn the volume up 20 in spotify",
            "volume 20 and brightness 30",
            "turn the headphones volume and the speakers to 20 and 30",
            "is the volume at 40?",
            "make the song 20 percent faster",
            "text anna 20",
            "the top half of the screen",
            "turn it up",
            "turn the volume up twice",
            "turn the sound on twice",
            "turn the brightness down and turn it up to 20",
            "the bar is too big and too bright",
            "the screen is 2 bright",
            "one dark",
            "bigger text please im 71",
            "turn the sound down at 10",
            "make it 10 bigger",
            "i need some music, volume 30",
        ] {
            assert_eq!(comes_to(request), "none", "{request}");
        }
    }

    #[test]
    fn back_to_what_it_was_is_the_volume_before() {
        let kit = Kit::new();
        kit.sys.reply("wpctl get-volume @DEFAULT_AUDIO_SINK@", "Volume: 0.40\n");
        let volume = |by: &str| Undo::Run {
            argv: ["audio", "output", "volume", by].map(String::from).to_vec(),
        };
        let back = |kit: &Kit| read("volume back to what it was", &kit.here());
        assert!(matches!(back(&kit), Some(Level::Out(_))));
        for (id, undo, was) in [
            ("a1", vec![volume("+25"), volume("-100")], "25"),
            ("a2", vec![volume("-15")], "25"),
            ("a3", vec![volume("+5")], "45"),
        ] {
            journal::record_applied(&kit.paths, journal::Entry::new(id.into(), "Volume", undo.into_iter().map(Into::into).collect()), &[]).unwrap();
            assert_eq!(back(&kit), Some(Level::Card("sound.set", Some(was.into()))), "{id}");
        }
    }
}

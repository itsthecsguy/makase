//! "A bit more", "no, the left" and "make it 12", right after a change.
//!
//! The model reads each request on its own and has no way to know what "it"
//! is. The box says which plan it applied last, and while it stays open these
//! few ways to go on from there are read here, from the words alone. Anything
//! else is a request like any other.

use crate::action::Action;
use crate::cards::{self, Value, Way};
use crate::journal;
use crate::policy;
use crate::settings::{self, Kind};
use crate::slot::Took;
use crate::switch::{self, Switch};
use crate::timers;

#[derive(Debug, PartialEq)]
pub enum Follow {
    Actions(Vec<Action>),
    /// A card and what goes in its slots.
    Card(&'static str, Vec<Value>),
    /// Words to read.
    Say(&'static str),
}

const BACK: &str = "To reverse the last change, type undo.";

/// The answer to "put it back how it was", which names nothing for the model.
/// It needs no plan before it, as the change may be from another day.
pub fn back(text: &str) -> Option<&'static str> {
    // "That was not what I wanted. Put it back as it was."
    let (text, regrets) = match text.trim_end_matches(['.', '!', '?']).rsplit_once(['.', '!', '?', ',']) {
        Some((before, last)) if is_a_regret(before) => (last, true),
        _ => (text, false),
    };
    let line = bare(text).join(" ");
    // The box takes "undo that" itself. Here are the ways to say it with more words.
    const UNDOES: &[&str] = &[
        "undo that",
        "undo it",
        "undo this",
        "undo what you did",
        "undo what you just did",
        "undo what i just did",
        "revert that",
        "never mind",
        "nevermind",
        "nvm",
        "forget it",
        "forget that",
        "forget about it",
        "that's not what i wanted",
        "thats not what i wanted",
        "that is not what i wanted",
        "that's not what i meant",
        "thats not what i meant",
        "that wasn't what i wanted",
        "that wasnt what i wanted",
        "that was not what i wanted",
        "not what i wanted",
        "not what i meant",
        "i didn't want that",
        "i didnt want that",
        "i didn't mean that",
        "i didnt mean that",
        "that was wrong",
        "that was a mistake",
        "go back to how it was",
        "go back to how it was before",
        "go back to the way it was",
        "go back to what it was",
        "can you undo that",
        "could you undo that",
    ];
    if UNDOES.contains(&line.as_str()) || regrets && ["go back", "put it back", "turn it back", "set it back", "undo"].contains(&line.as_str()) {
        return Some(BACK);
    }
    let rest = ["put", "change", "set", "turn", "bring"]
        .iter()
        .find_map(|verb| line.strip_prefix(&format!("{verb} ")))
        .unwrap_or(&line);
    let rest = ["it ", "that ", "this ", "everything ", "things "]
        .iter()
        .find_map(|what| rest.strip_prefix(what))
        .unwrap_or(rest);
    let was = [
        "back how it was",
        "back to how it was",
        "back the way it was",
        "back to the way it was",
        "back as it was",
        "back as it was before",
        "back to what it was",
        "back to what it was before",
        "how it was",
        "how it was before",
        "back how it was before",
        "back to how it was before",
    ];
    (was.contains(&rest) || line == "change it back").then_some(BACK)
}

/// True for words that only say the last change was not wanted.
fn is_a_regret(text: &str) -> bool {
    const SAYS: &[&str] = &[
        "not what i",
        "not it",
        "wrong",
        "dont like",
        "don't like",
        "do not like",
        "oops",
        "whoops",
        "oh no",
        "oh dear",
        "worse",
        "mistake",
        "hate it",
        "hate that",
        "awful",
        "ugly",
    ];
    let line = text.to_lowercase().replace('\u{2019}', "'");
    line.split_whitespace().count() <= 12 && SAYS.iter().any(|says| line.contains(says))
}

/// Words in front of what is meant, and behind it.
const LEADS: &[&str] = &[
    "no", "ok", "okay", "but", "oops", "whoops", "oh", "actually", "and", "now", "hmm", "wait", "please", "even", "just", "then", "yes",
];
const TAILS: &[&str] = &["please", "instead", "then", "now", "rather"];

fn bare(text: &str) -> Vec<String> {
    let text = text.to_lowercase().replace('\u{2019}', "'");
    let edge = |c: char| ",.!?;:\"".contains(c);
    let mut said: Vec<String> = text
        .split_whitespace()
        .map(|word| word.trim_matches(edge).to_string())
        .filter(|word| !word.is_empty())
        .collect();
    // "No, more" has a lead and "no more" has none.
    let raw: Vec<&str> = text.split_whitespace().collect();
    let enough = raw.windows(2).any(|pair| pair[0] == "no" && ["more", "further"].contains(&pair[1].trim_matches(edge)));
    while said.len() > 1 && LEADS.contains(&said[0].as_str()) && !(enough && said[0] == "no") {
        said.remove(0);
    }
    while said.len() > 1 && said.last().is_some_and(|word| TAILS.contains(&word.as_str())) {
        said.pop();
    }
    said
}

/// The pairs a value turns into when it goes the other way.
const WAYS: &[(&str, &str)] = &[("up", "down"), ("raise", "lower"), ("+10%", "10%-")];
const SIDES: &[&str] = &["top", "bottom", "left", "right"];

/// `value` one step on in the same way, or back. `None` for one that is
/// no step.
fn stepped(value: &str, on: bool) -> Option<String> {
    let first = value.split(' ').next().unwrap_or("");
    let (up, down) = WAYS.iter().find(|(up, down)| first == *up || first == *down)?;
    let turned = if first == *up { down } else { up };
    Some(value.replacen(first, if on { first } else { turned }, 1))
}

fn turned(value: &str) -> Option<&'static str> {
    match value {
        "on" => Some("off"),
        "off" => Some("on"),
        _ => None,
    }
}

/// `action` with another last word, if the rules allow it.
fn with(action: &Action, value: &str) -> Option<Action> {
    match action {
        Action::Cmd { argv } => {
            let rule = policy::find(argv)?;
            let mut argv = argv.clone();
            *argv.last_mut()? = value.to_string();
            (argv.len() > rule.prefix.len() && policy::check(rule, &argv).is_ok()).then_some(Action::Cmd { argv })
        }
        Action::Set { key, .. } => {
            let setting = settings::find(key)?;
            settings::check(setting, value).ok()?;
            Some(Action::Set {
                key: key.clone(),
                to: value.to_string(),
            })
        }
        _ => None,
    }
}

fn value(action: &Action) -> Option<&str> {
    match action {
        Action::Cmd { argv } => argv.last().map(String::as_str),
        Action::Set { to, .. } => Some(to),
        _ => None,
    }
}

/// Every action changed the same way, or none.
fn all(last: &[Action], change: impl Fn(&Action) -> Option<Action>) -> Option<Follow> {
    last.iter().map(change).collect::<Option<Vec<Action>>>().map(Follow::Actions)
}

/// A number as this action takes it: `40` is `40%` for the volume.
fn numbered(action: &Action, said: &str) -> Option<Action> {
    let digits = said.trim_end_matches("px").trim_end_matches('%');
    digits.parse::<f64>().ok()?;
    // It takes the place of a number or a step, never of a name.
    let now = value(action)?;
    let counts = now.chars().all(|c| c.is_ascii_digit() || "+-.%".contains(c)) || stepped(now, true).is_some();
    if !counts || crate::request::is_reminder(action) {
        return None;
    }
    let percent = format!("{digits}%");
    match action {
        // The volume keys of Omarchy go by steps, and the level is a setting.
        Action::Cmd { argv } if argv[..argv.len() - 1] == ["audio", "output", "volume"] => with(
            &Action::Set {
                key: "audio.volume".into(),
                to: percent.clone(),
            },
            &percent,
        ),
        Action::Set { key, .. } if settings::find(key).is_some_and(|setting| matches!(setting.kind, Kind::Percent)) => with(action, &percent),
        Action::Set { .. } if said.ends_with('%') => with(action, said),
        _ => with(action, digits).or_else(|| with(action, &percent)),
    }
}

/// How a timer that was just set goes on: with another time, or with none. Turning
/// do not disturb on goes on to an end for it.
fn timed(said: &[String], last: &[Action]) -> Option<Follow> {
    let [last] = last else { return None };
    if matches!(last, Action::Do { card, .. } if card == "wake.at") {
        return woken(said);
    }
    let on = Switch::DoNotDisturb.spelled(true);
    let (long, until, ends) = match last {
        Action::Do { card, .. } if card.starts_with("quiet.for") => ("quiet.for", "quiet.for_until", "quiet.off"),
        Action::Do { card, .. } if card.starts_with("power.later") => ("power.later", "power.later_at", "power.keep"),
        Action::Cmd { argv } if *argv == on => ("quiet.for", "quiet.for_until", "quiet.off"),
        _ => return None,
    };
    let line = said.join(" ");
    const ENDS: &[&str] = &["turn", "switch", "cancel", "end", "stop", "call", "drop", "forget"];
    let what = said.iter().skip(1).all(|word| ["it", "that", "off", "this", "again"].contains(&word.as_str()));
    if ENDS.contains(&said[0].as_str()) && what && (!["turn", "switch", "call"].contains(&said[0].as_str()) || line.contains("off")) || line == "off" {
        return Some(Follow::Card(ends, Vec::new()));
    }
    let words: Vec<&str> = said.iter().map(String::as_str).collect();
    if let Some(minutes) = by_more(&words).and_then(|more| Some(more + minutes_of(last)?)) {
        // An end that would be over by then is none to plan.
        return match timers::length(&[&minutes.max(0).to_string(), "minutes"]) {
            Took::Yes(value) => Some(Follow::Card(long, vec![value])),
            _ => Some(Follow::Say("That can be from 1 minute to 24 hours.")),
        };
    }
    let leads = words
        .iter()
        .take_while(|word| ["make", "it", "that", "set", "to", "change", "only", "for", "in", "about"].contains(word))
        .count();
    let rest = &words[leads..];
    // "Make it 40" is about the same minutes, and "at 10" is a time of day.
    let minutes = |digits: &str| (*last != Action::Cmd { argv: on.clone() } && digits.bytes().all(|byte| byte.is_ascii_digit())).then(|| format!("{digits} minutes"));
    let length = match rest {
        [digits] if minutes(digits).is_some() => timers::length(&[*digits, "minutes"]),
        rest => timers::length(rest),
    };
    let value = match (length, rest) {
        (Took::Yes(value), _) => return Some(Follow::Card(long, vec![value])),
        (_, ["until" | "till" | "at" | "by", rest @ ..]) => timers::clock(rest),
        _ => return None,
    };
    match value {
        Took::Yes(value) => Some(Follow::Card(until, vec![value])),
        _ => None,
    }
}

/// How an alarm that was just set goes on: "make it 8", "no, half past 7", "cancel it".
/// The one that is there moves, so that there are not two.
fn woken(said: &[String]) -> Option<Follow> {
    const LEADS: &[&str] = &["no", "make", "it", "that", "set", "to", "change", "move", "at", "better"];
    let alarm = Value {
        id: timers::ALARM.into(),
        says: timers::ALARM.into(),
    };
    let words: Vec<&str> = said.iter().map(String::as_str).collect();
    if matches!(
        words[..],
        ["cancel" | "stop" | "end" | "drop" | "forget", "it" | "that"] | ["call" | "turn" | "switch", "it" | "that", "off"]
    ) {
        return Some(Follow::Card("timer.stop", vec![alarm]));
    }
    let leads = words.iter().take_while(|word| LEADS.contains(word)).count();
    let rest = words[leads..].strip_suffix(&["instead"]).unwrap_or(&words[leads..]);
    if rest.is_empty() {
        return None;
    }
    // "Me at 8" is 8 in the morning.
    match timers::clock(&[&["me", "at"], rest].concat()) {
        Took::Yes(value) => Some(Follow::Card("timer.move", vec![value, alarm])),
        _ => None,
    }
}

/// How many minutes more these words ask for, or less: "10 minutes longer", "add
/// half an hour", "15 more minutes", "5 minutes less".
fn by_more(words: &[&str]) -> Option<i64> {
    const MORE: &[&str] = &["more", "longer", "later", "another", "extra", "add", "extend", "delay", "postpone", "push"];
    const LESS: &[&str] = &["less", "shorter", "earlier", "sooner"];
    const SMALL: &[&str] = &["make", "it", "that", "by", "give", "me", "to", "for", "back", "on", "the", "timer"];
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    let (more, less) = (has(MORE), has(LESS));
    let rest: Vec<&str> = words.iter().copied().filter(|word| ![MORE, LESS, SMALL].iter().any(|list| list.contains(word))).collect();
    let is_number = matches!(rest[..], [digits] if digits.bytes().all(|byte| byte.is_ascii_digit()));
    let rest = if is_number { vec![rest[0], "minutes"] } else { rest };
    let Took::Yes(value) = timers::length(&rest) else { return None };
    let minutes = value.id.parse::<i64>().ok()? / 60;
    (more != less).then_some(if less { -minutes } else { minutes })
}

/// How many minutes a timer has from now that was just set.
fn minutes_of(action: &Action) -> Option<i64> {
    let Action::Do { card, with, .. } = action else { return None };
    let value = with.first()?.parse::<i64>().ok()?;
    let is_end = card.ends_with("_until") || card.ends_with("_at");
    let seconds = if is_end { value - journal::now() as i64 } else { value };
    Some((seconds + 30) / 60)
}

/// "Bluetooth too" and "same for the mic" after something was turned off, as "turn
/// off bluetooth".
fn same_for(said: &[String], last: &[Action]) -> Option<String> {
    const FRONT: &[&[&str]] = &[
        &["do", "the", "same", "with"],
        &["do", "the", "same", "for"],
        &["do", "the", "same", "to"],
        &["the", "same", "for"],
        &["the", "same", "with"],
        &["same", "for"],
        &["same", "with"],
        &["same", "thing", "for"],
        &["same", "thing", "with"],
        &["also"],
    ];
    const BACK: &[&[&str]] = &[&["too"], &["as", "well"], &["also"]];
    let words: Vec<&str> = said.iter().map(String::as_str).collect();
    let front = FRONT.iter().filter(|front| words.starts_with(front)).map(|front| front.len()).max().unwrap_or(0);
    let back = BACK.iter().find(|back| words.ends_with(back)).map_or(0, |back| back.len());
    let thing = words.get(front..words.len() - back).filter(|thing| front + back > 0 && (1..4).contains(&thing.len()))?;
    // "It too" and "that one too" name nothing, and a verb makes it another order.
    const NONE: &[&str] = &[
        "it",
        "that",
        "this",
        "them",
        "one",
        "everything",
        "turn",
        "switch",
        "on",
        "off",
        "up",
        "down",
        "make",
        "open",
        "close",
        "mute",
        "unmute",
        "hide",
        "show",
    ];
    let [last] = last else { return None };
    let way = match last {
        Action::Cmd { argv } => match switch::of(argv) {
            Some((switch, _)) if *argv == switch.spelled(true) => Some("on"),
            Some((switch, _)) if *argv == switch.spelled(false) => Some("off"),
            _ => value(last).filter(|value| turned(value).is_some()),
        },
        Action::Set { .. } => value(last).filter(|value| turned(value).is_some()),
        Action::Do { card, .. } => cards::find(card).and_then(|card| match card.way {
            Way::On => Some("on"),
            Way::Off => Some("off"),
            _ => None,
        }),
        _ => None,
    };
    let verb = match last {
        // To mute is to turn a switch on, and it takes the sound away.
        Action::Cmd { argv } if [Switch::Speakers, Switch::Microphone].iter().any(|one| *argv == one.spelled(true)) => "mute".to_string(),
        Action::Cmd { argv } if [Switch::Speakers, Switch::Microphone].iter().any(|one| *argv == one.spelled(false)) => "unmute".to_string(),
        _ => format!("turn {}", way?),
    };
    (!thing.iter().any(|word| NONE.contains(word))).then(|| format!("{verb} {}", thing.join(" ")))
}

/// "Hide it" and "make it transparent" after a change of the bar, with the bar named.
/// The words alone are about the window in use.
pub fn named(text: &str, last: &[Action]) -> Option<String> {
    if let Some(order) = same_for(&bare(text), last) {
        return Some(order);
    }
    let [Action::Cmd { argv }] = last else { return None };
    let thing = match argv[0].as_str() {
        "bar" => "the bar",
        "dock" => "the dock",
        _ if *argv == Switch::Bar.spelled(true) || *argv == Switch::Bar.spelled(false) => "the bar",
        _ => return None,
    };
    let said = bare(text);
    let is_it = |word: &String| ["it", "that"].contains(&word.as_str());
    (said.len() <= 6 && said.iter().filter(|word| is_it(word)).count() == 1)
        .then(|| said.iter().map(|word| if is_it(word) { thing } else { word.as_str() }).collect::<Vec<_>>().join(" "))
}

/// The value one step on from a number that was set. A setting that knows steps of
/// its own takes one of those.
fn beyond(action: &Action, up: bool) -> Option<Action> {
    let now = value(action).filter(|now| now.starts_with(|c: char| c.is_ascii_digit()))?;
    let number: f64 = now.trim_end_matches('%').parse().ok()?;
    if crate::request::is_reminder(action) {
        return None;
    }
    if now.ends_with('%') {
        return with(action, &format!("{}%", settings::number((number + if up { 10.0 } else { -10.0 }).clamp(0.0, 100.0))));
    }
    let step = with(action, if up { "up" } else { "down" });
    step.or_else(|| with(action, &settings::number(number + if up { 1.0 } else { -1.0 })))
}

/// Whether these turn something on or off. "It" can be the mute or what was
/// muted, so the user reads which one is meant before Enter counts.
pub fn turns(actions: &[Action]) -> bool {
    actions.iter().any(|action| {
        let is_switch = matches!(action, Action::Cmd { argv } if switch::of(argv).is_some());
        is_switch || value(action).and_then(turned).is_some()
    })
}

/// What `text` asks for when `last` is what was just changed.
pub fn follow(text: &str, last: &[Action]) -> Option<Follow> {
    let said = bare(text);
    // Two things changed are gone on with only when they are one to the user.
    if last.is_empty() || last.len() > 1 && crate::plan::changes(last) > 1 || said.len() > 6 {
        return None;
    }
    let line = said.join(" ");
    if let Some(next) = timed(&said, last) {
        return Some(next);
    }
    match line.as_str() {
        "back to how it was" | "go back" | "put it back" | "back to normal" | "change it back" | "never mind" | "nevermind" | "back" | "i don't like it" | "i dont like it"
        | "no more" | "no further" => {
            return Some(Follow::Say(BACK));
        }
        "more" | "a bit more" | "a little more" | "bit more" | "some more" | "more of that" | "further" | "a bit further" | "again" | "once more" | "one more time"
        | "same again" | "do that again" | "do it again" | "not enough" | "keep going" => {
            let steps = all(last, |action| match stepped(value(action)?, true) {
                Some(next) => with(action, &next),
                // "Again" after an exact number is no step.
                None => beyond(action, true).filter(|_| line.contains("more") && line != "once more" || line == "not enough"),
            });
            return steps.or_else(|| {
                let next = |action: &Action| matches!(action, Action::Cmd { argv } if ["next", "switch"].contains(&argv.last().map_or("", String::as_str)));
                last.iter().all(next).then(|| Follow::Actions(last.to_vec()))
            });
        }
        "another one" | "try another one" | "another" | "next" | "next one" | "try another" | "the next one" | "different one" | "a different one" => {
            let next = |action: &Action| matches!(action, Action::Cmd { argv } if argv.last().is_some_and(|word| word == "next"));
            return last.iter().all(next).then(|| Follow::Actions(last.to_vec()));
        }
        "bigger" | "larger" | "wider" | "thicker" | "a bit bigger" | "a bit larger" | "a little bigger" | "a bit wider" | "a bit thicker" => {
            return all(last, |action| beyond(action, true))
        }
        "smaller" | "narrower" | "thinner" | "a bit smaller" | "a little smaller" | "a bit narrower" | "a bit thinner" => return all(last, |action| beyond(action, false)),
        "less" | "a bit less" | "a little less" | "too much" | "that's too much" | "thats too much" | "not that much" | "not so much" | "back a bit" | "the other way"
        | "other way" | "the opposite" => {
            return all(last, |action| {
                let now = value(action)?;
                // On and off are not more or less of anything.
                let flip = line.contains("other way") || line.contains("opposite");
                if let Some(next) = beyond(action, false).filter(|_| !flip) {
                    return Some(next);
                }
                with(action, &stepped(now, false).or_else(|| turned(now).filter(|_| flip).map(String::from))?)
            });
        }
        _ => {}
    }
    // "Turn it off", "off again" and "turn that back on".
    let small = ["turn", "it", "that", "them", "back", "again", "switch", "make"];
    let rest: Vec<&str> = said.iter().map(String::as_str).filter(|word| !small.contains(word)).collect();
    if let [way @ ("on" | "off")] = rest[..] {
        return all(last, |action| {
            if let Action::Cmd { argv } = action {
                if let Some((switch, _)) = switch::of(argv) {
                    return Some(Action::Cmd {
                        argv: switch.spelled(way == "on"),
                    });
                }
            }
            turned(value(action)?)?;
            with(action, way)
        });
    }
    // "Make it 12", "actually 15", "left", "to the right side".
    let small = [
        "make", "it", "that", "set", "to", "the", "side", "at", "on", "try", "put", "move", "go", "with", "them", "both", "back",
    ];
    let rest: Vec<&str> = said.iter().map(String::as_str).filter(|word| !small.contains(word)).collect();
    match rest[..] {
        // "No, 4" after going to a workspace.
        [word] if matches!(last, [Action::Do { card, .. }] if card == "ws.go") => {
            let number = word.parse::<u32>().ok().filter(|number| (1..=10).contains(number))?.to_string();
            let value = Value { id: number.clone(), says: number };
            Some(Follow::Card("ws.go", vec![value]))
        }
        [word] if word.starts_with(|c: char| c.is_ascii_digit()) => all(last, |action| numbered(action, word)),
        [side] if SIDES.contains(&side) => all(last, |action| {
            SIDES.contains(&value(action)?).then_some(())?;
            with(action, side)
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(line: &str) -> Action {
        Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        }
    }

    fn set(key: &str, to: &str) -> Action {
        Action::Set { key: key.into(), to: to.into() }
    }

    #[test]
    fn it_goes_on_from_the_last_change() {
        for (last, text, next) in [
            (cmd("brightness display 10%-"), "a bit more", cmd("brightness display 10%-")),
            (cmd("brightness display 10%-"), "too much", cmd("brightness display +10%")),
            (cmd("audio output volume lower"), "more", cmd("audio output volume lower")),
            (cmd("audio output volume lower"), "make it 40", set("audio.volume", "40%")),
            (cmd("audio output volume lower"), "no, the other way", cmd("audio output volume raise")),
            (set("audio.volume", "30%"), "actually 50", set("audio.volume", "50%")),
            (set("input.sensitivity", "up"), "again", set("input.sensitivity", "up")),
            (set("input.sensitivity", "up 10%"), "a bit less", set("input.sensitivity", "down 10%")),
            (cmd("display text size 14"), "make it 12", cmd("display text size 12")),
            (cmd("display text size 14"), "13 instead", cmd("display text size 13")),
            (cmd("bar position bottom"), "no, left", cmd("bar position left")),
            (cmd("bar position bottom"), "now the right side", cmd("bar position right")),
            (cmd("dock position left"), "Right instead!", cmd("dock position right")),
            (cmd("toggle nightlight on"), "turn it off", cmd("toggle nightlight off")),
            (cmd("audio input muted on"), "off again", cmd("audio input muted off")),
            (cmd("bluetooth power off"), "turn it back on", cmd("bluetooth power on")),
            (set("decoration.blur.enabled", "off"), "on", set("decoration.blur.enabled", "on")),
            (cmd("theme bg next"), "try another one", cmd("theme bg next")),
        ] {
            assert_eq!(follow(text, std::slice::from_ref(&last)), Some(Follow::Actions(vec![next])), "{text}");
        }
        let gaps = |to: &str| vec![set("general.gaps_in", to), set("general.gaps_out", to)];
        assert_eq!(follow("make it 12", &gaps("5")), Some(Follow::Actions(gaps("12"))));
        assert_eq!(follow("back to how it was", &gaps("5")), Some(Follow::Say(BACK)));
        // "No, more" goes on and "no more" does not.
        let up = [cmd("brightness display +10%")];
        for text in ["no, more", "more", "no, a bit more", "no even more", "ok, no, more please"] {
            assert_eq!(follow(text, &up), Some(Follow::Actions(up.to_vec())), "{text}");
        }
        for text in ["no more", "No more.", "no more please", "ok no more", "please, no more", "no further"] {
            for last in ["brightness display +10%", "audio output volume raise", "theme bg next"] {
                assert_eq!(follow(text, &[cmd(last)]), Some(Follow::Say(BACK)), "{text}");
            }
        }
    }

    #[test]
    fn an_exact_number_goes_up_and_down() {
        for (last, text, next) in [
            (set("audio.volume", "30%"), "a bit more", set("audio.volume", "40%")),
            (set("audio.volume", "30%"), "less", set("audio.volume", "20%")),
            (set("audio.volume", "95%"), "more", set("audio.volume", "100%")),
            (set("audio.volume", "40%"), "back to 30", set("audio.volume", "30%")),
            (cmd("display text size 16"), "bigger", cmd("display text size 17")),
            (cmd("display text size 16"), "a bit smaller", cmd("display text size 15")),
            (set("general.border_size", "3"), "more", set("general.border_size", "up")),
            (set("general.border_size", "3"), "thinner", set("general.border_size", "down")),
        ] {
            assert_eq!(follow(text, std::slice::from_ref(&last)), Some(Follow::Actions(vec![next])), "{text}");
        }
        for (last, text) in [(set("audio.volume", "30%"), "again"), (cmd("reminder 10"), "more"), (cmd("theme set Nord"), "bigger")] {
            assert_eq!(follow(text, &[last]), None, "{text}");
        }
    }

    #[test]
    fn a_timer_goes_on() {
        let deed = |card: &str, with: &str| Action::Do {
            card: card.into(),
            with: vec![with.into()],
            on: None,
        };
        let next = |text: &str, last: Action| match follow(text, &[last]) {
            Some(Follow::Card(card, values)) => format!("{card} {}", values.iter().map(|value| value.id.as_str()).collect::<String>())
                .trim_end()
                .to_string(),
            other => format!("{other:?}"),
        };
        let quiet = || deed("quiet.for", "3600");
        let later = || deed("power.later", "1200");
        let on = || Action::Cmd {
            argv: Switch::DoNotDisturb.spelled(true),
        };
        for (last, text, want) in [
            (quiet(), "make it 2 hours", "quiet.for 7200"),
            (quiet(), "no, 30 minutes", "quiet.for 1800"),
            (quiet(), "turn it off", "quiet.off"),
            (quiet(), "end it", "quiet.off"),
            (later(), "make it 40 minutes", "power.later 2400"),
            (later(), "make it 40", "power.later 2400"),
            (later(), "cancel it", "power.keep"),
            (later(), "cancel that", "power.keep"),
            (later(), "call it off", "power.keep"),
            (on(), "for an hour", "quiet.for 3600"),
            (on(), "turn it off", "quiet.off"),
            (quiet(), "make it 10 minutes longer", "quiet.for 4200"),
            (quiet(), "add half an hour", "quiet.for 5400"),
            (quiet(), "15 more minutes", "quiet.for 4500"),
            (quiet(), "another 20 minutes", "quiet.for 4800"),
            (quiet(), "20 minutes less", "quiet.for 2400"),
            (later(), "10 minutes later", "power.later 1800"),
            (later(), "push it back by 5 minutes", "power.later 1500"),
            (deed("power.later_at", &(journal::now() + 1200).to_string()), "add 10 minutes", "power.later 1800"),
            (later(), "30 minutes less", "Some(Say(\"That can be from 1 minute to 24 hours.\"))"),
        ] {
            assert_eq!(next(text, last), want, "{text}");
        }
        assert!(next("until 7 am", on()).starts_with("quiet.for_until "));
        let alarm = || deed("wake.at", "1893456000");
        assert!(next("make it 8", alarm()).starts_with("timer.move "));
        assert!(next("no, half past 7", alarm()).starts_with("timer.move "));
        assert_eq!(next("cancel it", alarm()), "timer.stop the alarm");
        assert!(next("at 11 pm instead", later()).starts_with("power.later_at "));
        for text in ["turn it up", "turn off the bar", "cancel my reminders", "stop the music", "end"] {
            assert!(!next(text, later()).starts_with("power.keep") || text == "end", "{text}");
        }
        assert_eq!(next("for an hour", cmd("bar position left")), "None");
    }

    #[test]
    fn it_is_the_bar_right_after_a_change_of_the_bar() {
        assert_eq!(named("hide it", &[cmd("bar position left")]).as_deref(), Some("hide the bar"));
        assert_eq!(named("make it transparent", &[cmd("bar position left")]).as_deref(), Some("make the bar transparent"));
        assert_eq!(named("hide it", &[cmd("dock position left")]).as_deref(), Some("hide the dock"));
        assert_eq!(named("hide it", &[cmd("theme set Nord")]), None);
        assert_eq!(named("hide the window", &[cmd("bar position left")]), None);
    }

    #[test]
    fn the_same_is_done_to_another_thing() {
        let wifi = || Action::Do {
            card: "net.wifi_off".into(),
            with: Vec::new(),
            on: None,
        };
        for (last, text, want) in [
            (wifi(), "bluetooth too", Some("turn off bluetooth")),
            (wifi(), "and the same for bluetooth", Some("turn off bluetooth")),
            (cmd("audio output muted on"), "the mic as well", Some("mute the mic")),
            (cmd("audio input muted off"), "do the same with the sound", Some("unmute the sound")),
            (cmd("toggle nightlight on"), "also bluetooth", Some("turn on bluetooth")),
            (cmd("toggle bar hidden"), "the dock too", Some("turn off the dock")),
            (wifi(), "bluetooth", None),
            (wifi(), "turn up the volume too", None),
            (cmd("theme set Nord"), "the wallpaper too", None),
        ] {
            assert_eq!(named(text, &[last]).as_deref(), want, "{text}");
        }
    }

    #[test]
    fn another_number_is_another_workspace() {
        let go = |to: &str| Action::Do {
            card: "ws.go".into(),
            with: vec![to.into()],
            on: None,
        };
        let four = Follow::Card("ws.go", vec![Value { id: "4".into(), says: "4".into() }]);
        for text in ["no, 4", "make it 4", "4"] {
            assert_eq!(follow(text, &[go("3")]).as_ref(), Some(&four), "{text}");
        }
        assert_eq!(follow("make it 40", &[go("3")]), None);
    }

    #[test]
    fn what_goes_on_or_off_is_to_be_read() {
        for line in ["audio input muted off", "toggle nightlight on", "bluetooth power on", "toggle bar hidden"] {
            assert!(turns(&[cmd(line)]), "{line}");
        }
        assert!(turns(&[set("decoration.blur.enabled", "on")]));
        for line in ["brightness display +10%", "bar position left", "theme bg next"] {
            assert!(!turns(&[cmd(line)]), "{line}");
        }
    }

    #[test]
    fn how_it_was_needs_no_plan() {
        for text in [
            "put it back how it was",
            "Put everything back to how it was.",
            "back the way it was",
            "change it back please",
        ] {
            assert_eq!(back(text), Some(BACK), "{text}");
        }
        for text in [
            "That was not what I wanted. Put it back as it was.",
            "oops, put it back how it was",
            "no, undo that",
            "actually never mind",
            "oops wrong one, go back",
            "that's not what i wanted",
            "go back to how it was",
        ] {
            assert_eq!(back(text), Some(BACK), "{text}");
        }
        for text in [
            "hide the bar, then put it back how it was",
            "put it back",
            "bring back the bar",
            "how was it",
            "make it how i like it",
        ] {
            assert_eq!(back(text), None, "{text}");
        }
    }

    #[test]
    fn anything_else_is_a_request_of_its_own() {
        for (last, text) in [
            (cmd("theme set Nord"), "a bit more"),
            (cmd("theme set Nord"), "12"),
            (cmd("bar position top"), "off"),
            (cmd("bar position top"), "nord"),
            (cmd("reminder 10"), "make it 20"),
            (cmd("display text size 14"), "make it 400"),
            (cmd("display text size 14"), "left"),
            (cmd("toggle nightlight on"), "turn it up"),
            (cmd("toggle nightlight on"), "too much"),
            (cmd("system lock"), "again"),
            (cmd("bluetooth power off"), "turn off the bar"),
            (cmd("brightness display +10%"), "no more notifications"),
        ] {
            assert_eq!(follow(text, &[last]), None, "{text}");
        }
        assert_eq!(follow("make it 12", &[]), None);
        assert_eq!(follow("make it 12", &[set("audio.volume", "3%"), set("decoration.rounding", "8")]), None);
    }
}

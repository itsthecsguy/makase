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
    /// A card with one slot, and the words for it. Only the desktop knows whether
    /// they are a value, such as the name of a sound output.
    Words(&'static str, Vec<String>),
    /// The sound outputs besides this one.
    Others(String),
    /// The size or the rate of the screen next to the one it has, up or down.
    Next(&'static str, bool),
}

const BACK: &str = "To reverse the last change, type undo.";
const NO_REDO: &str = "Makase cannot redo a change that was undone. Ask for it again.";
const ONE_BY_ONE: &str = "Undo takes back one change at a time. Type undo, and then undo again for the one before it.";
const STAYS: &str = "It stays that way. To reverse it, type undo.";
const ONE_WAY: &str = "The last change has no other way. To reverse it, type undo.";
const SCREEN_STAYS: &str = "A change of the screen stays only when you keep it within 15 seconds. After that, ask for it again.";
const WHICH_TIME: &str = "Type the new time, such as \"make it 8\" or \"10 minutes later\".";
const NO_LATER: &str = "Do not disturb starts at once and cannot wait. For how long it lasts, type \"for 10 minutes\".";
/// The reminder that was set last, as `Slot::Reminder` has it.
const LAST: &str = "last";

/// The answer to "put it back how it was", which names nothing for the model.
/// It needs no plan before it, as the change may be from another day.
pub fn back(text: &str) -> Option<&'static str> {
    // "That was not what I wanted. Put it back as it was."
    let (text, regrets) = match text.trim_end_matches(['.', '!', '?']).rsplit_once(['.', '!', '?', ',']) {
        Some((before, last)) if is_a_regret(before) => (last, true),
        Some((before, last)) if takes_back(&bare(last).join(" ")) && before.split_whitespace().count() < 7 && !before.split_whitespace().any(crate::reader::starts_an_order) => {
            (last, false)
        }
        // "Undo that please, whatever I did" says the same twice.
        Some((before, last)) if takes_back(&bare(before).join(" ")) && (bare(last).join(" ").contains("did") || takes_back(&bare(last).join(" "))) => (before, false),
        _ => (text, false),
    };
    let line = bare(text).join(" ");
    // While a change of the screen waits to be kept, the box takes these itself.
    let kept = ["keep this ", "keep that ", "keep the new "].iter().find_map(|keep| line.strip_prefix(keep));
    if kept.is_some_and(|what| ["resolution", "screen size", "screen resolution", "refresh rate", "display size"].contains(&what)) {
        return Some(SCREEN_STAYS);
    }
    // The box takes "undo that" itself. Here are the ways to say it with more words.
    const UNDOES: &[&str] = &[
        "undo that",
        "undo it",
        "undo this",
        "undo the last thing",
        "undo this change",
        "undo that change",
        "revert this",
        "revert this change",
        "revert that change",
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
        "ctrl z",
        "ctrl+z",
        "control z",
    ];
    // "No no, put it back".
    let small = text.trim_start().to_lowercase();
    let regrets = regrets || ["no no", "no, ", "no put", "nope", "nah", "oops", "whoops"].iter().any(|no| small.starts_with(no));
    if line.starts_with("redo") && line.split(' ').count() < 4 && ["redo", "redo that", "redo it", "redo the last", "redo this"].contains(&line.as_str()) {
        return Some(NO_REDO);
    }
    if UNDOES.contains(&line.as_str()) || regrets && ["go back", "put it back", "turn it back", "set it back", "return it", "undo"].contains(&line.as_str()) {
        return Some(BACK);
    }
    // "Undo the font change" says which one, and there is only the last.
    let one = ["undo", "revert"].iter().find_map(|verb| line.strip_prefix(verb)?.trim_start().strip_suffix(" change"));
    if one.is_some_and(|what| what.split(' ').count() <= 3) {
        return Some(BACK);
    }
    if let Some(says) = is_undoing(&line).or_else(|| is_the_old_one(&line)) {
        return Some(says);
    }
    let rest = ["put", "change", "set", "turn", "bring"]
        .iter()
        .find_map(|verb| line.strip_prefix(&format!("{verb} ")))
        .unwrap_or(&line);
    let rest = ["it ", "that ", "this ", "everything ", "things "]
        .iter()
        .find_map(|what| rest.strip_prefix(what))
        .unwrap_or_else(|| behind_its_name(rest));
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
    (was.contains(&rest) || line == "change it back" || takes_back(&line)).then_some(BACK)
}

/// The ways to ask for the state from before that name no thing: "take that back",
/// "undo the last one", "make it like it was before", "i liked it better before".
fn takes_back(line: &str) -> bool {
    const COURTESY: &[&str] = &[
        "please", "pls", "plz", "ok", "okay", "no", "nah", "nope", "oops", "whoops", "hmm", "hm", "ah", "oh", "sorry", "wait", "can", "could", "would", "you", "u", "we", "i",
        "want", "wanna", "to", "id", "i'd", "like", "need", "lets", "let's", "just", "now", "thanks",
    ];
    const UNDO: &[&str] = &["undo", "revert", "reverse", "rollback"];
    // What the last change is called, with every other word left out.
    const LAST: &[&str] = &[
        "",
        "that",
        "it",
        "this",
        "last",
        "that one",
        "this one",
        "that last",
        "last one",
        "last thing",
        "last change",
        "last action",
        "last step",
        "last command",
        "last move",
        "last setting",
        "last edit",
        "previous",
        "previous one",
        "previous change",
        "previous action",
        "previous step",
        "what did",
        "what happened",
        "last did",
        "last thing did",
        "thing did",
        "change",
        "changes",
        "last changes",
        "everything did",
        "whatever did",
        "whatever that was",
        "what changed",
        "last thing changed",
        "that again",
        "it again",
        "last two changes",
        "last 2 changes",
        "that whatever did",
        "it whatever did",
        "what was that",
        "everything",
        "undo",
    ];
    const SMALL: &[&str] = &["the", "my", "your", "you", "i", "just", "again", "now", "there", "all"];
    let words: Vec<&str> = line.split(' ').collect();
    let start = words.iter().take_while(|word| COURTESY.contains(word)).count();
    let end = words.len()
        - words
            .iter()
            .rev()
            .take_while(|word| ["please", "pls", "plz", "thanks", "now", "quick", "quickly"].contains(word))
            .count();
    let Some(rest) = words.get(start..end).filter(|rest| !rest.is_empty()) else {
        return false;
    };
    let is_last = |what: &[&str]| LAST.contains(&what.iter().copied().filter(|word| !SMALL.contains(word)).collect::<Vec<_>>().join(" ").as_str());
    let undoes = match rest {
        [verb, what @ ..] if UNDO.contains(verb) => is_last(what),
        ["roll" | "take", "back", what @ ..] => is_last(what),
        ["roll" | "take", what @ .., "back"] => !what.is_empty() && is_last(what),
        // A timer is cancelled by its own cards, and "it" may be one.
        ["cancel", what @ ..] => what.contains(&"last") && is_last(what),
        _ => false,
    };
    if undoes {
        return true;
    }
    let line = format!(" {} ", rest.join(" "));
    // "It was nicer before" and "I liked the old one better".
    let is_liked = |word: &&str| ["better", "nicer", "more", "best"].contains(word);
    let liked = ["i liked ", "i preferred ", "liked ", "preferred "]
        .iter()
        .any(|start| line.trim_start().starts_with(start));
    let was_nicer = ["it", "that", "this", "everything"].contains(&rest[0]) && rest.get(1) == Some(&"was") && rest.iter().any(is_liked);
    if matches!(rest, ["prefer" | "preferred" | "liked" | "miss", "how" | "what" | "the", .., "was"]) {
        return true;
    }
    // "Put it all back" and "nah put the old theme back".
    if matches!(
        rest,
        ["put" | "turn" | "set" | "change" | "bring", "it" | "that", "all", "back"] | ["put" | "turn" | "set" | "change", "everything" | "all", "back"]
    ) {
        return true;
    }
    const LOOKS: &[&str] = &["theme", "wallpaper", "background", "font", "look", "colors", "colours", "color", "colour"];
    let named = rest.iter().position(|word| LOOKS.contains(word));
    let is_old = named.is_some_and(|at| at > 1 && ["old", "previous", "former"].contains(&rest[at - 1]) && at + 2 >= rest.len());
    let had = named.is_some_and(|at| matches!(&rest[at + 1..], ["i" | "we", "had"] | ["i" | "we", "had", "before"] | ["from", "before"] | ["before"]));
    if rest.len() < 9 && rest.contains(&"back") && (is_old || had) {
        return true;
    }
    let before = [" before ", " how it was ", " the way it was ", " the old one ", " the other one "]
        .iter()
        .any(|old| line.contains(old));
    if rest.len() < 9 && before && (was_nicer || liked || words.starts_with(&["i", "liked"]) || words.starts_with(&["i", "preferred"])) {
        return true;
    }
    // "Return it to how it was", "make like it was", "back as before".
    const VERBS: &[&str] = &[
        "put", "change", "set", "turn", "bring", "switch", "get", "go", "return", "restore", "make", "leave", "move", "have", "give", "back", "reset",
    ];
    const IT: &[&str] = &["it", "that", "this", "everything", "things", "all", "them", "me", "back", "again", "stuff"];
    const WAS: &[&str] = &[
        "how it was",
        "how it used to be",
        "how they were",
        "how things were",
        "how everything was",
        "what it was",
        "the way it was",
        "the way they were",
        "the way things were",
        "as it was",
        "like it was",
        "as they were",
        "like they were",
        "where it was",
        "as before",
        "like before",
        "how i had it",
        "the way i had it",
        "as i had it",
        "like i had it",
        "the previous state",
        "the previous setting",
        "the previous settings",
        "the old setting",
        "the old settings",
        "the state before",
        "the old state",
        "the last state",
        "the previous one",
        "the one before",
        "what i had",
    ];
    let Some(at) = rest.iter().position(|word| !VERBS.contains(word) && !IT.contains(word)) else {
        return false;
    };
    let state = rest[at..].join(" ");
    let state = state.strip_prefix("to ").or_else(|| state.strip_prefix("exactly ")).unwrap_or(&state);
    let state = WAS.iter().filter_map(|was| state.strip_prefix(was)).min_by_key(|left| left.len());
    const WHEN: &[&str] = &[
        "",
        "before",
        "earlier",
        "a minute ago",
        "a moment ago",
        "a second ago",
        "just now",
        "previously",
        "originally",
        "at first",
        "first",
        "in the beginning",
    ];
    let is_ago = |left: &str| left.ends_with(" ago") && left.split(' ').count() < 5;
    // "Before" alone says when, and "go to the one before" may be a window or a song.
    let has_verb = at > 0 || words.contains(&"want");
    let points =
        ["the previous one", "the one before", "what i had"].iter().any(|one| rest[at..].join(" ").ends_with(one)) && !line.contains(" it was ") && !line.contains(" i had it ");
    let is_enough = !points || rest.contains(&"it") || rest.contains(&"that") || rest.contains(&"everything") || rest.contains(&"back") && !line.contains(" one ");
    has_verb && is_enough && state.is_some_and(|left| WHEN.contains(&left.trim()) || is_ago(left.trim()))
}

/// What a change can be about. "Undo the line I typed" is about another program.
#[rustfmt::skip]
const CHANGED: &[&str] = &[
    "theme", "font", "wallpaper", "background", "color", "colors", "colour", "colours", "volume", "brightness", "resolution", "scale", "scaling",
    "size", "gaps", "gap", "border", "borders", "corners", "cursor", "pointer", "dock", "bar", "screen", "text", "sound", "output", "setting", "settings",
];

/// "Can you undo the last change you made". Every word has to be one of these, as
/// undo in another program is nothing that Makase does.
fn is_undoing(line: &str) -> Option<&'static str> {
    const ASKS: &[&str] = &[
        "can you ",
        "could you ",
        "would you ",
        "how do i ",
        "how can i ",
        "how to ",
        "i want to ",
        "i'd like to ",
        "let's ",
        "lets ",
    ];
    const LAST: &[&str] = &[
        "last", "latest", "previous", "recent", "most", "thing", "things", "change", "changes", "one", "action", "step", "steps",
    ];
    const WORDS: &[&str] = &[
        "the", "my", "that", "this", "it", "these", "those", "what", "whatever", "you", "i", "we", "just", "did", "made", "changed", "have", "of", "again", "now", "today", "to",
        "about",
    ];
    const MANY: &[&str] = &["two", "2", "three", "3", "four", "4", "both", "all", "everything", "few", "couple", "a"];
    let line = ASKS.iter().find_map(|asks| line.strip_prefix(asks)).unwrap_or(line);
    let rest: Vec<&str> = match line.strip_prefix("take ") {
        Some(rest) => rest.strip_prefix("back ").or_else(|| rest.strip_suffix(" back"))?.split(' ').collect(),
        // "Cancel that" may be about a timer that is set.
        None if line.ends_with(" change") && line.starts_with("cancel ") => line.split(' ').skip(1).collect(),
        None => ["undo ", "revert ", "reverse "].iter().find_map(|verb| line.strip_prefix(verb))?.split(' ').collect(),
    };
    // What was set last is what "undo the reminder" means.
    if let ["the" | "my" | "that", "reminder" | "timer" | "alarm"] = rest[..] {
        return Some(BACK);
    }
    let is_in = |lists: &[&[&str]], word: &&str| lists.iter().any(|list| list.contains(word));
    // "Undo the border" may be for the border itself, and names no change.
    let says_which = rest
        .iter()
        .any(|word| is_in(&[LAST, &["that", "this", "it", "what", "whatever", "everything", "all", "both"]], word));
    let all_known = rest.iter().all(|word| is_in(&[LAST, WORDS, MANY, CHANGED], word));
    let many = rest.iter().any(|word| is_in(&[MANY], word));
    (says_which && all_known).then_some(if many { ONE_BY_ONE } else { BACK })
}

/// "The screen back to how it was" without what it names, if a change can be about that.
fn behind_its_name(line: &str) -> &str {
    let rest = ["the ", "my "].iter().find_map(|the| line.strip_prefix(the)).unwrap_or(line);
    rest.split_once(' ').filter(|(name, _)| CHANGED.contains(name)).map_or(line, |(_, rest)| rest)
}

/// "Go back to the font I had before", "bring back the old wallpaper". Undo knows
/// what there was, and nothing else does.
fn is_the_old_one(line: &str) -> Option<&'static str> {
    const AGAIN: &[&str] = &[
        "go back to ",
        "revert to ",
        "switch back to ",
        "change back to ",
        "bring back ",
        "give me back ",
        "give me ",
        "restore ",
        "put back ",
        "i want ",
        "return to ",
        "back to ",
    ];
    let mut rest: Vec<&str> = AGAIN.iter().find_map(|again| line.strip_prefix(again))?.split(' ').collect();
    if rest.last() == Some(&"back") {
        rest.pop();
    }
    // "The previous screen" may be one more screen, and "the last text" a message.
    let alone = |word: &&str| ["screen", "text", "sound", "output"].contains(word);
    let is_thing = |words: &[&str]| words.len() <= 2 && words.iter().all(|word| CHANGED.contains(word)) && !words.iter().all(alone);
    let is_old = match &rest[..] {
        ["the" | "my", "old" | "previous" | "last" | "earlier" | "former", thing @ ..] => is_thing(thing),
        ["the", thing @ .., "i" | "we", "had"] | ["the", thing @ .., "i" | "we", "had", "before" | "earlier"] => is_thing(thing),
        ["the", thing @ .., "from", "before"] => is_thing(thing),
        _ => false,
    };
    is_old.then_some(BACK)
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
        "better before",
        "nicer before",
        "did not want",
        "didn't want",
        "didnt want",
        "what did i do",
        "what have i done",
        "looks bad",
        "looks weird",
        "looks strange",
        "changed my mind",
        "dont want",
        "don't want",
    ];
    let line = text.to_lowercase().replace('\u{2019}', "'");
    line.split_whitespace().count() <= 12 && SAYS.iter().any(|says| line.contains(says))
}

/// Words in front of what is meant, and behind it.
const LEADS: &[&str] = &[
    "no", "nah", "nope", "na", "sorry", "hm", "um", "uh", "well", "or", "maybe", "ok", "okay", "but", "oops", "whoops", "oh", "actually", "and", "now", "hmm", "wait", "please",
    "even", "just", "then", "yes",
];
const TAILS: &[&str] = &["please", "pls", "plz", "thanks", "instead", "then", "now", "rather"];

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

/// "I don't need it anymore" right behind a timer is about the timer.
fn is_not_needed(line: &str) -> bool {
    let line = line.replace('\'', "");
    let rest = ["i dont need ", "dont need ", "i do not need ", "i no longer need ", "no longer need "]
        .iter()
        .find_map(|start| line.strip_prefix(start));
    rest.is_some_and(|rest| {
        ["it", "that"]
            .iter()
            .any(|it| ["", " anymore", " any more", " now"].iter().any(|end| rest == format!("{it}{end}")))
    })
}

/// How a timer that was just set goes on: with another time, or with none. Turning
/// do not disturb on goes on to an end for it.
fn timed(said: &[String], last: &[Action]) -> Option<Follow> {
    let [last] = last else { return None };
    let on = Switch::DoNotDisturb.spelled(true);
    let (long, until, ends) = match last {
        Action::Do { card, .. } if card.starts_with("quiet.for") => ("quiet.for", "quiet.for_until", "quiet.off"),
        Action::Do { card, .. } if card.starts_with("power.later") => ("power.later", "power.later_at", "power.keep"),
        Action::Cmd { argv } if *argv == on => ("quiet.for", "quiet.for_until", "quiet.off"),
        _ => return None,
    };
    let line = said.join(" ");
    const ENDS: &[&str] = &["turn", "switch", "cancel", "end", "stop", "call", "drop", "forget", "dont", "don't"];
    let what = said.iter().skip(1).all(|word| ["it", "that", "off", "this", "again"].contains(&word.as_str()));
    if ENDS.contains(&said[0].as_str()) && what && (!["turn", "switch", "call"].contains(&said[0].as_str()) || line.contains("off")) || line == "off" || is_not_needed(&line) {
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
    // A shutdown comes in 10 minutes. Do not disturb would start then.
    if words[..leads].contains(&"in") && long == "quiet.for" && matches!(timers::length(rest), Took::Yes(_)) {
        return Some(Follow::Say(NO_LATER));
    }
    // "Make it 11" after "shut down at 10pm" is an hour too.
    if let (Some(old), [digits]) = (set_for(last), rest) {
        if digits.parse::<u32>().is_ok_and(|hour| (1..24).contains(&hour)) {
            return match timers::clock_near(rest, old) {
                Took::Yes(value) => Some(Follow::Card(until, vec![value])),
                _ => None,
            };
        }
    }
    // "Make it 40" is about the same minutes, and "at 10" is a time of day.
    let minutes = |digits: &str| (*last != Action::Cmd { argv: on.clone() } && digits.bytes().all(|byte| byte.is_ascii_digit())).then(|| format!("{digits} minutes"));
    let length = match rest {
        [digits] if minutes(digits).is_some() => timers::length(&[*digits, "minutes"]),
        rest => timers::length(rest),
    };
    let value = match (length, rest) {
        (Took::Yes(value), _) => return Some(Follow::Card(long, vec![value])),
        (_, ["until" | "till" | "at" | "by", rest @ ..]) => match set_for(last) {
            Some(old) => timers::clock_near(rest, old),
            None => timers::clock(rest),
        },
        _ => return None,
    };
    match value {
        Took::Yes(value) => Some(Follow::Card(until, vec![value])),
        _ => None,
    }
}

/// The time of day that the last change was for, in unix time.
fn set_for(action: &Action) -> Option<u64> {
    let Action::Do { card, with, .. } = action else { return None };
    let is_clock = card.ends_with("_until") || card.ends_with("_at") || ["wake.at", "timer.move"].contains(&card.as_str());
    with.first().filter(|_| is_clock)?.parse().ok()
}

/// How an alarm or a reminder that was just set goes on: at another time, or not at
/// all. It is changed by the cards for one that is set, and the plan says which.
fn reminded(said: &[String], last: &[Action]) -> Option<Follow> {
    let [last] = last else { return None };
    let now = journal::now();
    // When it comes, if that is known, and how many minutes were asked for.
    let (old, asked) = match last {
        Action::Do { card, .. } if ["wake.at", "timer.move"].contains(&card.as_str()) => (set_for(last), None),
        Action::Do { card, with, .. } if card == "timer.reset" => (None, with.first()?.parse::<u64>().ok().map(|seconds| seconds / 60)),
        Action::Do { card, .. } if ["timer.more", "timer.longer", "timer.shorter", "timer.again"].contains(&card.as_str()) => (None, None),
        Action::Cmd { argv } if argv[0] == "reminder" => (None, Some(argv.get(1)?.parse::<u64>().ok()?)),
        _ => return None,
    };
    // One that came is set no more, and the last one is another.
    if old.is_some_and(|old| old <= now) {
        return None;
    }
    // An alarm is the one at its time. Somebody may have taken it out by hand, and
    // the last one is another then.
    // "In 20 minutes" comes in the middle of a minute, and no clock shows that.
    let name = old.filter(|old| old % 60 == 0).and_then(timers::by_its_time).unwrap_or(LAST.into());
    let which = || Value {
        id: name.clone(),
        says: name.clone(),
    };
    let words: Vec<&str> = said.iter().map(String::as_str).collect();
    let small = ["it", "that", "this", "off", "the", "alarm", "reminder"];
    let (first, rest) = words.split_first()?;
    let is_end = match *first {
        "cancel" | "stop" | "delete" | "remove" | "drop" | "clear" | "end" => true,
        "turn" | "switch" | "call" => rest.contains(&"off"),
        "off" => rest.is_empty(),
        _ => false,
    };
    if is_end && rest.iter().all(|word| small.contains(word)) || is_not_needed(&said.join(" ")) {
        return Some(Follow::Card("timer.stop", vec![which()]));
    }
    if let Some(more) = by_more(&words).filter(|more| *more != 0) {
        let card = if more > 0 { "timer.longer" } else { "timer.shorter" };
        return match timers::length(&[&more.abs().to_string(), "minutes"]) {
            Took::Yes(value) => Some(Follow::Card(card, vec![value, which()])),
            _ => Some(Follow::Say("That can be from 1 minute to 24 hours.")),
        };
    }
    let bare: Vec<&str> = words.iter().copied().filter(|word| !["a", "bit", "little", "make", "it"].contains(word)).collect();
    if let ["later" | "earlier" | "sooner" | "more" | "less" | "longer" | "shorter"] = bare[..] {
        return Some(Follow::Say(WHICH_TIME));
    }
    let leads = words
        .iter()
        .take_while(|word| ["make", "it", "that", "set", "to", "change", "move", "only", "for", "in", "about", "at", "by", "until"].contains(word))
        .count();
    let rest = &words[leads..];
    let is_number = matches!(rest, [digits] if digits.len() < 4 && digits.bytes().all(|byte| byte.is_ascii_digit()));
    // "In 20 minutes" goes on with minutes, and one for 15:00 was turned into
    // minutes that nobody says.
    let counts = old.is_none() && asked.is_none_or(|minutes| minutes <= 90 && minutes % 5 == 0);
    let length = match rest {
        [digits] if is_number && counts => timers::length(&[*digits, "minutes"]),
        _ if is_number => Took::No,
        rest => timers::length(rest),
    };
    if let Took::Yes(value) = length {
        return Some(Follow::Card("timer.reset", vec![value, which()]));
    }
    match timers::clock_near(rest, old.or(asked.map(|minutes| now + minutes * 60)).unwrap_or(now)) {
        Took::Yes(value) => Some(Follow::Card("timer.move", vec![value, which()])),
        _ => None,
    }
}

/// What words without a value want of the last change.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    /// The same once more: "more", "again".
    On,
    /// A step back: "a bit less", "too much".
    Back,
    Bigger,
    Smaller,
    /// "The other way".
    Other,
}

fn step(said: &[String]) -> Option<Step> {
    const SMALL: &[&str] = &[
        "make", "it", "a", "bit", "little", "tad", "even", "still", "much", "slightly", "somewhat", "that", "that's", "thats", "it's", "its", "is", "one", "step", "size", "lot",
        "way", "lots", "far", "side",
    ];
    let line = said.join(" ");
    let line = line.strip_suffix(" around").or(line.strip_suffix(" round")).unwrap_or(&line);
    match line {
        "too much" | "that's too much" | "thats too much" | "not so much" | "not that much" | "back a bit" => return Some(Step::Back),
        "other way"
        | "the other way"
        | "the opposite"
        | "opposite"
        | "the opposite way"
        | "the other direction"
        | "other direction"
        | "turn it the other way"
        | "other side"
        | "the other side"
        | "opposite side"
        | "the opposite side" => return Some(Step::Other),
        "not enough" | "keep going" | "once more" | "one more time" | "same again" | "do that again" | "do it again" => return Some(Step::On),
        _ => {}
    }
    let rest: Vec<&str> = said.iter().map(String::as_str).filter(|word| !SMALL.contains(word)).collect();
    Some(match rest[..] {
        ["more" | "further" | "again"] | ["some", "more"] => Step::On,
        ["less"] => Step::Back,
        ["bigger" | "larger", "again"] => Step::Bigger,
        ["smaller", "again"] => Step::Smaller,
        ["bigger" | "larger"] | ["too", "small" | "tiny"] | ["not", "big", "enough"] => Step::Bigger,
        ["smaller"] | ["too", "big" | "large" | "huge"] | ["not", "small", "enough"] => Step::Smaller,
        _ => return None,
    })
}

/// Cards that turn each other around. The first ten go on in steps.
const PAIRS: &[(&str, &str)] = &[
    ("cursor.bigger", "cursor.smaller"),
    ("window.bigger", "window.smaller"),
    ("window.wider", "window.narrower"),
    ("window.taller", "window.shorter"),
    ("window.left", "window.right"),
    ("window.up", "window.down"),
    ("window.full", "window.unfull"),
    ("window.float", "window.tile"),
    ("window.pin", "window.unpin"),
    ("window.glass", "window.solid"),
    ("window.beside", "window.stacked"),
    ("window.split", "window.split"),
    ("ws.next", "ws.prev"),
    ("net.wifi_on", "net.wifi_off"),
];

/// How a change goes on that Makase made itself: the cursor, the screen, the sound
/// output and the window.
fn deeds(said: &[String], last: &[Action]) -> Option<Follow> {
    let (card, with) = match last {
        [Action::Do { card, with, .. }] => (card.as_str(), with.first()),
        // It does not say which output it went to.
        [Action::Cmd { argv }] if *argv == ["audio", "output", "switch"] => ("sound.next", None),
        _ => return None,
    };
    let card_of = |card: &'static str| Some(Follow::Card(card, Vec::new()));
    let step = step(said);
    let other = PAIRS.iter().find_map(|(one, other)| {
        if *one == card {
            Some((*one, *other))
        } else {
            (*other == card).then_some((*other, *one))
        }
    });
    let line = said.join(" ");
    let is_before = [
        "go back",
        "go back 1",
        "go back one",
        "back",
        "back one",
        "previous",
        "the previous one",
        "previous one",
        "the one before",
        "one before",
        "the one before that",
        "the last one",
    ]
    .contains(&line.as_str());
    match (card, step) {
        ("media.next" | "media.prev", Some(Step::On)) => return card_of(if card == "media.next" { "media.next" } else { "media.prev" }),
        ("media.next", Some(Step::Other)) => return card_of("media.prev"),
        ("media.next", _) if is_before => return card_of("media.prev"),
        ("net.wifi_on" | "net.wifi_off", _) => {
            let rest: Vec<&str> = said
                .iter()
                .map(String::as_str)
                .filter(|word| !["turn", "switch", "it", "that", "back", "again"].contains(word))
                .collect();
            match rest[..] {
                ["on"] => return card_of("net.wifi_on"),
                ["off"] => return card_of("net.wifi_off"),
                _ => {}
            }
        }
        ("window.float" | "window.tile" | "window.center", Some(Step::Bigger)) => return card_of("window.bigger"),
        ("window.float" | "window.tile" | "window.center", Some(Step::Smaller)) => return card_of("window.smaller"),
        _ => {}
    }
    match (step, other) {
        (Some(Step::Bigger), _) if card.starts_with("cursor.") => return card_of("cursor.bigger"),
        (Some(Step::Smaller), _) if card.starts_with("cursor.") => return card_of("cursor.smaller"),
        (Some(Step::On), _) if card == "cursor.set" => return card_of("cursor.bigger"),
        (Some(Step::Back), _) if card == "cursor.set" => return card_of("cursor.smaller"),
        (Some(Step::Other), Some((_, other))) => return card_of(other),
        (Some(step @ (Step::On | Step::Back)), Some((same, other))) if cards::find(same).is_some_and(|card| [Way::Up, Way::Down].contains(&card.way)) => {
            return card_of(if step == Step::On { same } else { other });
        }
        _ => {}
    }
    const LEADS: &[&str] = &[
        "make", "it", "that", "set", "to", "the", "use", "try", "put", "move", "play", "send", "switch", "change", "back", "go", "with", "on", "at", "in", "turn", "through",
        "from", "over", "my",
    ];
    let rest = &said[said.iter().take_while(|word| LEADS.contains(&word.as_str())).count()..];
    let words: Vec<&str> = rest.iter().map(String::as_str).collect();
    let about = |card, lead: &str| (!rest.is_empty()).then(|| Follow::Words(card, [&[lead.to_string()], rest].concat()));
    match card {
        "cursor.bigger" | "cursor.smaller" | "cursor.set" => {
            let number = words.iter().filter(|word| !["size", "pixels", "px"].contains(word)).collect::<Vec<_>>();
            let [number] = number[..] else { return None };
            let number = number.trim_end_matches("px").parse::<i64>().ok()?.to_string();
            Some(Follow::Words("cursor.set", vec![number]))
        }
        "sound.output" | "sound.next" => {
            let is_other = matches!(words[..], ["other"] | ["other", "one" | "output" | "speaker" | "device"]) || step == Some(Step::Other);
            match with {
                Some(name) if is_other => Some(Follow::Others(name.clone())),
                None if is_other => card_of("sound.next"),
                _ if matches!(words[..], ["next"] | ["next", "one" | "output"] | ["another" | "different", "one"]) => card_of("sound.next"),
                _ => about("sound.output", "on"),
            }
        }
        "sound.input" => {
            let is_other = step == Some(Step::Other) || matches!(words[..], ["other" | "next"] | ["other" | "next", "one" | "mic" | "microphone"]);
            match is_other {
                true => Some(Follow::Words("sound.input", vec!["other".into(), "mic".into()])),
                false => about("sound.input", "to"),
            }
        }
        "screen.turn" => {
            let turn = match (step, with?.as_str()) {
                (Some(Step::Other), "90") => "right",
                (Some(Step::Other), "270") => "left",
                (Some(Step::Other), "0") => "upside down",
                (Some(Step::Other), _) => "upright",
                (Some(_), _) => return None,
                (None, _) => return about("screen.turn", "to"),
            };
            Some(Follow::Words("screen.turn", vec![turn.into()]))
        }
        "screen.size" | "screen.rate" => {
            let (card, lead) = if card == "screen.size" {
                ("screen.size", "resolution")
            } else {
                ("screen.rate", "rate")
            };
            match (step, &words[..]) {
                (Some(Step::On | Step::Bigger), _) | (_, ["higher" | "faster"]) => Some(Follow::Next(card, true)),
                (Some(Step::Back | Step::Smaller), _) | (_, ["lower" | "slower"]) => Some(Follow::Next(card, false)),
                (Some(Step::Other), _) => None,
                _ => about(card, lead),
            }
        }
        _ => None,
    }
}

/// Words that leave the last change as it is, take it back, or turn around what has
/// no other way. Without an answer here they are about the window in use.
fn settled(said: &[String], last: &[Action]) -> Option<Follow> {
    let is_screen = matches!(last, [Action::Do { card, .. }] if ["screen.size", "screen.rate", "screen.turn"].contains(&card.as_str()));
    let line = said.join(" ");
    const AS_IT_IS: &[&str] = &["", " like that", " like this", " that way", " this way", " as it is"];
    let keeps = ["keep it", "keep this", "keep that", "leave it"]
        .iter()
        .any(|what| line.strip_prefix(what).is_some_and(|rest| AS_IT_IS.contains(&rest)));
    match line.as_str() {
        _ if keeps || line == "keep" => Some(Follow::Say(if is_screen { SCREEN_STAYS } else { STAYS })),
        "cancel" | "cancel it" | "cancel that" | "cancel this" | "take it back" | "switch back" | "switch it back" => Some(Follow::Say(BACK)),
        "no" | "nope" if is_screen => Some(Follow::Say(BACK)),
        _ if step(said) == Some(Step::Other) => Some(Follow::Say(ONE_WAY)),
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
        // `bare` takes the first word of "and the speakers" away, see `named`.
        &["and"],
    ];
    const BACK: &[&[&str]] = &[&["too"], &["as", "well"], &["also"]];
    let words: Vec<&str> = said.iter().map(String::as_str).collect();
    let [last] = last else { return None };
    // "And at 6 to call dad" behind a reminder is another one.
    if let (Action::Cmd { argv }, ["and", when @ ("at" | "in"), rest @ ..]) = (last, &words[..]) {
        return (argv[0] == "reminder" && rest.iter().any(|word| ["to", "that", "for", "about"].contains(word))).then(|| format!("remind me {when} {}", rest.join(" ")));
    }
    // "And the same for bluetooth" has two of them.
    let words = match words.strip_prefix(&["and"]) {
        Some(rest) if FRONT.iter().any(|front| rest.starts_with(front)) => rest,
        _ => &words[..],
    };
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
        "pause",
        "play",
        "stop",
        "set",
        "put",
        "lock",
        "now",
        "then",
        "to",
        "at",
        "no",
        "not",
        "a",
        "an",
        "another",
        "more",
        "less",
        "bigger",
        "smaller",
        "louder",
        "quieter",
        "brighter",
        "darker",
        "center",
        "move",
        "go",
        "do",
        "dont",
        "don't",
    ];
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
    // "And Spotify" behind "open Firefox".
    let opens = matches!(last, Action::Do { card, .. } if ["open.app", "close.app"].contains(&card.as_str())).then(|| match last {
        Action::Do { card, .. } if card == "close.app" => "close",
        _ => "open",
    });
    let verb = match last {
        // To mute is to turn a switch on, and it takes the sound away.
        Action::Cmd { argv } if [Switch::Speakers, Switch::Microphone].iter().any(|one| *argv == one.spelled(true)) => "mute".to_string(),
        Action::Cmd { argv } if [Switch::Speakers, Switch::Microphone].iter().any(|one| *argv == one.spelled(false)) => "unmute".to_string(),
        _ if opens.is_some() => opens?.to_string(),
        // The bar and the dock are hidden, and "turn off" is more than that for the dock.
        Action::Cmd { argv } if *argv == Switch::Bar.spelled(false) || argv.ends_with(&["visibility".into(), "hidden".into()]) => "hide".to_string(),
        Action::Cmd { argv } if *argv == Switch::Bar.spelled(true) || argv.ends_with(&["visibility".into(), "always".into()]) => "show".to_string(),
        _ => format!("turn {}", way?),
    };
    (!thing.iter().any(|word| NONE.contains(word) || crate::reader::starts_an_order(word))).then(|| format!("{verb} {}", thing.join(" ")))
}

/// What "it" is after a change of the bar or the dock.
pub fn thing(last: &[Action]) -> Option<&'static str> {
    let [Action::Cmd { argv }] = last else { return None };
    match argv[0].as_str() {
        "bar" => Some("the bar"),
        "dock" => Some("the dock"),
        _ if *argv == Switch::Bar.spelled(true) || *argv == Switch::Bar.spelled(false) => Some("the bar"),
        _ => None,
    }
}

/// "Hide it" and "make it transparent" after a change of the bar, with the bar named.
/// The words alone are about the window in use.
pub fn named(text: &str, last: &[Action]) -> Option<String> {
    let said = bare(text);
    let is_and = text.trim_start().to_lowercase().starts_with("and ");
    let whole = if is_and { [vec!["and".to_string()], said.clone()].concat() } else { said };
    if let Some(order) = same_for(&whole, last) {
        return Some(order);
    }
    // "Another one" behind a theme that was set by its name.
    const OTHER: &[&str] = &[
        "another",
        "another one",
        "a different one",
        "different one",
        "try another",
        "try another one",
        "next one",
        "the next one",
    ];
    if matches!(last, [Action::Cmd { argv }] if argv.starts_with(&["theme".into(), "set".into()])) && OTHER.contains(&bare(text).join(" ").as_str()) {
        return Some("another theme".into());
    }
    let thing = thing(last)?;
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

/// What the journal keeps of a change, so that a box that is opened again can go on
/// from it. Nothing is kept of one that has words of the user in it, such as a name or
/// an address, and nothing of one about a window. A reminder is kept without its text,
/// as the one that was set last.
pub fn kept(actions: &[Action]) -> Vec<Action> {
    let plain = |action: &Action| match action {
        Action::Cmd { argv } if argv[0] == "reminder" => argv
            .get(1)
            .filter(|minutes| minutes.parse::<u32>().is_ok())
            .map(|_| Action::Cmd { argv: argv[..2].to_vec() }),
        Action::Cmd { argv } => {
            let is_plain = ["audio", "brightness", "display", "bar", "dock", "toggle", "bluetooth"].contains(&argv[0].as_str()) || switch::of(argv).is_some();
            is_plain.then(|| action.clone())
        }
        Action::Set { .. } => Some(action.clone()),
        Action::Do { card, with, on } if ["timer.move", "timer.reset", "timer.longer", "timer.shorter", "timer.more", "timer.again"].contains(&card.as_str()) => {
            let mut with = with.clone();
            *with.last_mut()? = LAST.into();
            Some(Action::Do {
                card: card.clone(),
                with,
                on: on.clone(),
            })
        }
        Action::Do { card, .. } => {
            let is_plain = ["cursor.", "screen.", "sound.", "wake.", "quiet.", "power."].iter().any(|start| card.starts_with(start));
            is_plain.then(|| action.clone())
        }
        _ => None,
    };
    let all: Option<Vec<Action>> = actions.iter().map(plain).collect();
    all.filter(|_| crate::plan::changes(actions) < 2).unwrap_or_default()
}

/// What `text` asks for when `last` is what was just changed.
pub fn follow(text: &str, last: &[Action]) -> Option<Follow> {
    let said = bare(text);
    // Two things changed are gone on with only when they are one to the user.
    if last.is_empty() || last.len() > 1 && crate::plan::changes(last) > 1 || said.len() > 6 {
        return None;
    }
    // "Wake me at 7" says all of it and is another alarm. "No, wake me at 7" is the
    // same one at another time.
    let corrects = text
        .to_lowercase()
        .split(|c: char| !c.is_alphabetic())
        .any(|word| ["no", "instead", "rather", "actually"].contains(&word));
    // "Up a bit" is no time to get up.
    let is_a_step = said.iter().all(|word| ["up", "a", "bit", "little"].contains(&word.as_str()));
    if !corrects && !is_a_step && timers::wakes(&said.iter().map(String::as_str).collect::<Vec<_>>()) {
        return None;
    }
    let next = timed(&said, last).or_else(|| reminded(&said, last)).or_else(|| deeds(&said, last));
    // "Keep it" is no name of a sound output, so the words that may be one come last.
    let is_open = matches!(&next, Some(Follow::Words(..))) && step(&said).is_none();
    let (next, open) = if is_open { (None, next) } else { (next, None) };
    next.or_else(|| changed(&said, last)).or_else(|| settled(&said, last)).or(open)
}

/// The same for a command or a setting.
fn changed(said: &[String], last: &[Action]) -> Option<Follow> {
    let line = said.join(" ");
    // "Make it bigger" is about the text or the gaps, and not about the window. No
    // volume is big.
    let is_big = |action: &Action| value(action).is_some_and(|now| !now.ends_with('%'));
    if let (Some(step @ (Step::Bigger | Step::Smaller)), true) = (step(said), last.iter().all(is_big)) {
        if let Some(next) = all(last, |action| beyond(action, step == Step::Bigger)) {
            return Some(next);
        }
    }
    match line.as_str() {
        "go back one" | "go back 1" | "back one" | "the one before" | "one before" | "the previous one" | "previous one" | "previous" if last.len() == 1 => {
            return Some(Follow::Say(BACK));
        }
        "dont" | "don't" | "do not" | "dont do that" | "don't do that" => return Some(Follow::Say(BACK)),
        "unmute" | "unmute it" | "unmute it again" | "unmute again" | "unmute that" | "mute" | "mute it" | "mute it again" | "mute again" => {
            return all(last, |action| {
                let Action::Cmd { argv } = action else { return None };
                let (switch, _) = switch::of(argv).filter(|(switch, _)| [Switch::Speakers, Switch::Microphone].contains(switch))?;
                Some(Action::Cmd {
                    argv: switch.spelled(line.starts_with("mute")),
                })
            });
        }
        "none" | "zero" | "none at all" | "no gaps" | "nothing" => return all(last, |action| numbered(action, "0")),
        "back to how it was" | "the old one" | "old one" | "go back" | "put it back" | "back to normal" | "change it back" | "never mind" | "nevermind" | "back"
        | "i don't like it" | "i dont like it" | "no more" | "no further" => {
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
        "up" | "up a bit" | "up a little" | "a bit up" | "a little up" | "bit up" => return all(last, |action| beyond(action, true)),
        "down" | "down a bit" | "down a little" | "a bit down" | "a little down" | "bit down" => return all(last, |action| beyond(action, false)),
        "bigger" | "larger" | "wider" | "thicker" | "a bit bigger" | "a bit larger" | "a little bigger" | "a bit wider" | "a bit thicker" => {
            return all(last, |action| beyond(action, true))
        }
        "smaller" | "narrower" | "thinner" | "a bit smaller" | "a little smaller" | "a bit narrower" | "a bit thinner" => return all(last, |action| beyond(action, false)),
        "less" | "a bit less" | "a little less" | "too much" | "that's too much" | "thats too much" | "not that much" | "not so much" | "back a bit" | "the other way"
        | "other way" | "the opposite" | "other side" | "the other side" | "the opposite side" => {
            return all(last, |action| {
                let now = value(action)?;
                // On and off are not more or less of anything.
                let flip = ["other way", "other side", "opposite"].iter().any(|way| line.contains(way));
                // "Left" has an other side, and so has a switch.
                if let Some((one, other)) = SIDES.chunks(2).map(|pair| (pair[0], pair[1])).find(|(one, other)| flip && [*one, *other].contains(&now)) {
                    return with(action, if now == one { other } else { one });
                }
                if let (true, Action::Cmd { argv }) = (flip, action) {
                    if let Some((switch, on)) = switch::of(argv) {
                        return Some(Action::Cmd { argv: switch.spelled(!on) });
                    }
                }
                if let Some(next) = beyond(action, false).filter(|_| !flip) {
                    return Some(next);
                }
                with(action, &stepped(now, false).or_else(|| turned(now).filter(|_| flip).map(String::from))?)
            });
        }
        _ => {}
    }
    // "Bring them back" behind something that was turned off.
    let is_off = |action: &Action| match action {
        Action::Cmd { argv } if switch::of(argv).is_some_and(|(switch, _)| *argv == switch.spelled(false)) => true,
        _ => value(action) == Some("off"),
    };
    let brings = ["bring", "get", "put", "i want"]
        .iter()
        .any(|verb| [" it back", " them back"].iter().any(|it| line == format!("{verb}{it}")));
    let said = if brings && last.iter().all(is_off) { &["on".to_string()] } else { said };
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
        "make", "it", "that", "set", "to", "the", "side", "at", "on", "try", "put", "move", "go", "with", "them", "both", "back", "i", "meant", "mean", "was", "is", "better",
        "nicer", "fine", "enough", "use", "like", "said", "should", "be",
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
    fn undo_is_asked_for_in_many_words() {
        for yes in [
            "undo the last one",
            "take that back",
            "can you take that back please",
            "roll that back",
            "reverse what you just did",
            "cancel the last thing you did",
            "undo that please, whatever I did",
            "no no put it back",
            "i liked it better before",
            "it was nicer before, change it back",
            "i want it how it was before",
            "return it to how it was",
            "put everything back like before",
            "can we go back to how it was five minutes ago",
            "make it like it was",
            "back as before please",
            "i did not want this, return it",
            "ctrl z",
            "nope dont want that, revert",
            "i changed my mind, undo",
            "put it all back",
            "restore the previous setting",
            "i prefer how it was",
            "nah put the old theme back",
            "go back to the theme i had before",
        ] {
            assert_eq!(back(yes), Some(BACK), "{yes}");
        }
        assert_eq!(back("redo that"), Some(NO_REDO));
        for no in [
            "undo the last thing i did in gimp",
            "take me back",
            "go back to the window i was in before",
            "go to the one before",
            "put the big window back how it was",
            "bring it back",
            "make it bigger",
            "cancel it",
            "roll back omarchy",
            "play the one before this again",
            "the song was better before",
            "wake me before 7",
            "put it back with the others",
        ] {
            assert_eq!(back(no), None, "{no}");
        }
    }

    #[test]
    fn a_short_word_goes_on_from_the_last_change() {
        let deed = |card: &str| Action::Do {
            card: card.into(),
            with: Vec::new(),
            on: None,
        };
        for (last, text, next) in [
            (set("audio.volume", "40%"), "i meant 60", set("audio.volume", "60%")),
            (set("audio.volume", "40%"), "sorry, 45", set("audio.volume", "45%")),
            (cmd("display text size 16"), "14 was better", cmd("display text size 14")),
            (cmd("bar position bottom"), "nah top", cmd("bar position top")),
            (cmd("bar position bottom"), "or maybe on the left", cmd("bar position left")),
            (cmd("bar position bottom"), "the other side", cmd("bar position top")),
            (cmd("toggle nightlight on"), "nope, turn it off", cmd("toggle nightlight off")),
            (cmd("audio input muted on"), "unmute it again", cmd("audio input muted off")),
            (cmd("hyprland window gaps off"), "bring them back", cmd("hyprland window gaps on")),
            (set("general.gaps_in", "10"), "none", set("general.gaps_in", "0")),
            (set("general.gaps_in", "10"), "down a bit", set("general.gaps_in", "down")),
            (cmd("brightness display 40%"), "up a bit", cmd("brightness display 50%")),
        ] {
            assert_eq!(follow(text, &[last]), Some(Follow::Actions(vec![next])), "{text}");
        }
        for (last, text, next) in [
            ("media.next", "again", "media.next"),
            ("media.next", "no, the one before", "media.prev"),
            ("window.bigger", "a lot more", "window.bigger"),
            ("window.float", "and bigger", "window.bigger"),
            ("net.wifi_off", "ok back on", "net.wifi_on"),
        ] {
            assert_eq!(follow(text, &[deed(last)]), Some(Follow::Card(next, Vec::new())), "{text}");
        }
        assert_eq!(follow("go back one", &[cmd("theme bg next")]), Some(Follow::Say(BACK)));
        for (last, text, order) in [
            (cmd("bluetooth power off"), "and the wifi", "turn off the wifi"),
            (cmd("audio input muted on"), "and the speakers", "mute the speakers"),
            (cmd("reminder 20 call mum"), "and at 6 to call dad", "remind me at 6 to call dad"),
        ] {
            assert_eq!(named(text, &[last]).as_deref(), Some(order), "{text}");
        }
        assert_eq!(named("and dim the screen", &[cmd("bluetooth power off")]), None);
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
        for (last, text) in [(set("audio.volume", "30%"), "again"), (cmd("theme set Nord"), "bigger")] {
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
        assert!(next("at 11 pm instead", later()).starts_with("power.later_at "));
        for text in ["turn it up", "turn off the bar", "cancel my reminders", "stop the music", "end"] {
            assert!(!next(text, later()).starts_with("power.keep") || text == "end", "{text}");
        }
        assert_eq!(next("for an hour", cmd("bar position left")), "None");
    }

    fn deed(card: &str, with: &[&str]) -> Action {
        Action::Do {
            card: card.into(),
            with: with.iter().map(|value| value.to_string()).collect(),
            on: None,
        }
    }

    /// What comes of it, short enough for a table.
    fn then(text: &str, last: Action) -> String {
        match follow(text, &[last]) {
            Some(Follow::Card(card, values)) => [card].into_iter().chain(values.iter().map(|value| value.id.as_str())).collect::<Vec<_>>().join(" "),
            Some(Follow::Words(card, words)) => format!("{card}? {}", words.join(" ")),
            Some(Follow::Others(name)) => format!("not {name}"),
            Some(Follow::Next(card, up)) => format!("{card} {}", if up { "up" } else { "down" }),
            Some(Follow::Say(says)) => says.into(),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn the_cursor_goes_on() {
        let (bigger, smaller) = (|| deed("cursor.bigger", &[]), || deed("cursor.smaller", &[]));
        let forty = || deed("cursor.set", &["40"]);
        for (last, text, want) in [
            (bigger(), "more", "cursor.bigger"),
            (bigger(), "even bigger", "cursor.bigger"),
            (bigger(), "make it a bit bigger", "cursor.bigger"),
            (bigger(), "a bit less", "cursor.smaller"),
            (bigger(), "that's too big", "cursor.smaller"),
            (bigger(), "the other way", "cursor.smaller"),
            (bigger(), "make it 32", "cursor.set? 32"),
            (bigger(), "no, 48px", "cursor.set? 48"),
            (bigger(), "cancel it", BACK),
            (bigger(), "keep it", STAYS),
            (smaller(), "a bit more", "cursor.smaller"),
            (smaller(), "too small", "cursor.bigger"),
            (forty(), "more", "cursor.bigger"),
            (forty(), "less", "cursor.smaller"),
            (forty(), "the other way", ONE_WAY),
        ] {
            assert_eq!(then(text, last), want, "{text}");
        }
        for text in ["louder", "left", "make it nicer", "turn it off"] {
            assert_eq!(then(text, bigger()), "None", "{text}");
        }
    }

    #[test]
    fn the_sound_output_goes_on() {
        let tv = || deed("sound.output", &["hdmi"]);
        for (text, want) in [
            ("the other one", "not hdmi"),
            ("no, use the other one", "not hdmi"),
            ("the other way", "not hdmi"),
            ("the next one", "sound.next"),
            ("no, the bath speaker", "sound.output? on bath speaker"),
            ("back to the headphones", "sound.output? on headphones"),
            ("switch back", BACK),
            ("go back", BACK),
            ("keep it", STAYS),
        ] {
            assert_eq!(then(text, tv()), want, "{text}");
        }
        assert_eq!(then("the other one", cmd("audio output switch")), "sound.next");
        // And so does the microphone.
        for (text, want) in [
            ("the other one", "sound.input? other mic"),
            ("no, the webcam", "sound.input? to webcam"),
            ("keep it", STAYS),
        ] {
            assert_eq!(then(text, deed("sound.input", &["alsa_input.usb"])), want, "{text}");
        }
    }

    #[test]
    fn an_alarm_and_a_reminder_go_on() {
        // It comes an hour from now, whatever that is on the clock.
        let hour = (journal::now() / 60 + 60) * 60;
        let wake = || deed("wake.at", &[&hour.to_string()]);
        let at = timers::by_its_time(hour).unwrap();
        for (last, text, want) in [
            (wake(), "cancel it", "timer.stop last"),
            (wake(), "turn it off", "timer.stop last"),
            (wake(), "delete that", "timer.stop last"),
            (wake(), "half an hour later", "timer.longer 1800 last"),
            (wake(), "15 minutes earlier", "timer.shorter 900 last"),
            (wake(), "make it in 20 minutes", "timer.reset 1200 last"),
            (wake(), "a bit more", WHICH_TIME),
            (wake(), "later", WHICH_TIME),
            (wake(), "keep it", STAYS),
            (cmd("reminder 20 tea"), "make it 30", "timer.reset 1800 last"),
            (cmd("reminder 20 tea"), "cancel it", "timer.stop last"),
            (deed("timer.reset", &["1800", "last"]), "make it 40", "timer.reset 2400 last"),
            (deed("wake.at", &["1000"]), "cancel it", BACK),
            (deed("wake.at", &[&(hour + 7).to_string()]), "cancel it", "timer.stop last"),
        ] {
            let want = if last == wake() { want.replace(" last", &format!(" {at}")) } else { want.into() };
            assert_eq!(then(text, last), want, "{text}");
        }
        for (last, text) in [
            (wake(), "make it 8"),
            (wake(), "half past 6"),
            (wake(), "no, at 7:30"),
            (cmd("reminder 137 tea"), "make it 8"),
        ] {
            let said = then(text, last);
            assert!(said.starts_with("timer.move ") && [" last", &at].iter().any(|end| said.ends_with(end)), "{text}: {said}");
        }
        assert!(then("no, wake me at 6", wake()).starts_with("timer.move "));
        for text in [
            "turn it up",
            "cancel my meeting",
            "make it 99",
            "wake me at 7",
            "wake me up at 7:30",
            "get me up at 6",
            "wake me in 20 minutes",
            "set an alarm for 8",
            "set a timer for 20 minutes",
            "alarm at 8",
            "remind me at 8",
            "timer 10 minutes",
        ] {
            assert_eq!(then(text, wake()), "None", "{text}");
        }
    }

    #[test]
    fn a_shutdown_at_ten_moves_to_eleven() {
        let soon = (journal::now() + 3600).to_string();
        assert!(then("make it 11", deed("power.later_at", &[&soon])).starts_with("power.later_at "));
        assert!(then("make it 8", deed("quiet.for_until", &[&soon])).starts_with("quiet.for_until "));
        assert_eq!(then("make it 11", deed("power.later", &["1200"])), "power.later 660");
        // This is when it would start, and not how long it lasts.
        assert_eq!(then("in 10 minutes", deed("quiet.for", &["3600"])), NO_LATER);
        assert_eq!(then("for 10 minutes", deed("quiet.for", &["3600"])), "quiet.for 600");
    }

    #[test]
    fn the_screen_goes_on() {
        let (size, rate) = (|| deed("screen.size", &["1920x1080"]), || deed("screen.rate", &["60.00"]));
        let turn = |to: &str| deed("screen.turn", &[to]);
        for (last, text, want) in [
            (size(), "make it 1440p", "screen.size? resolution 1440p"),
            (size(), "more", "screen.size up"),
            (size(), "a bit less", "screen.size down"),
            (size(), "the other way", ONE_WAY),
            (size(), "keep it", SCREEN_STAYS),
            (size(), "cancel it", BACK),
            (size(), "no", BACK),
            (rate(), "make it 144", "screen.rate? rate 144"),
            (rate(), "higher", "screen.rate up"),
            (turn("90"), "the other way", "screen.turn? right"),
            (turn("270"), "no, the other way around", "screen.turn? left"),
            (turn("180"), "the other way", "screen.turn? upright"),
            (turn("90"), "no, right", "screen.turn? to right"),
        ] {
            assert_eq!(then(text, last), want, "{text}");
        }
    }

    #[test]
    fn the_other_way_is_about_the_last_change() {
        for (last, want) in [
            (cmd("bar position left"), cmd("bar position right")),
            (cmd("audio input muted on"), cmd("audio input muted off")),
            (
                Action::Cmd {
                    argv: Switch::Speakers.spelled(true),
                },
                Action::Cmd {
                    argv: Switch::Speakers.spelled(false),
                },
            ),
        ] {
            assert_eq!(follow("the other way", &[last]), Some(Follow::Actions(vec![want])));
        }
        for (last, want) in [
            (deed("window.bigger", &[]), "window.smaller"),
            (deed("window.split", &[]), "window.split"),
            (deed("window.close", &[]), ONE_WAY),
            (set("general.gaps_in", "12"), ONE_WAY),
            (cmd("theme set Nord"), ONE_WAY),
        ] {
            assert_eq!(then("the other way", last), want);
        }
        assert_eq!(then("more", deed("window.bigger", &[])), "window.bigger");
        assert_eq!(then("more", deed("window.full", &[])), "None");
        assert_eq!(follow("the other way", &[]), None);
    }

    #[test]
    fn the_journal_keeps_what_a_box_can_go_on_from() {
        for one in [
            cmd("audio output volume raise"),
            set("general.gaps_in", "5"),
            deed("cursor.bigger", &[]),
            deed("wake.at", &["7"]),
        ] {
            let one = [one];
            assert_eq!(kept(&one), one);
        }
        let sam = deed("timer.move", &["1767200000", "sam"]);
        assert_eq!(kept(&[sam]), [deed("timer.move", &["1767200000", LAST])]);
        assert_eq!(kept(&[cmd("reminder 10 call-sam")]), [cmd("reminder 10")]);
        for one in [
            cmd("reminder show"),
            deed("timer.stop", &["sam"]),
            deed("open.search", &["a secret"]),
            deed("window.close", &[]),
        ] {
            assert_eq!(kept(&[one]), []);
        }
        assert_eq!(kept(&[cmd("toggle nightlight on"), deed("cursor.bigger", &[])]), []);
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
            (cmd("toggle bar hidden"), "the dock too", Some("hide the dock")),
            (cmd("dock visibility hidden"), "and the bar too", Some("hide the bar")),
            (cmd("theme set Nord"), "try another one", Some("another theme")),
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
            "undo the last thing",
            "revert that change",
            "undo the font change",
            "undo the screen size change",
            "take that back",
            "can you undo the font change",
            "could you take back what you just did",
            "how do I undo that",
            "please revert the latest change you made",
            "undo my last action",
            "bring back the old theme",
            "go back to the font i had before",
            "i want my old wallpaper back",
            "switch back to the previous text size",
            "undo the theme change pls",
            "cancel the last change",
            "undo my last change to the bar",
            "undo that reminder",
            "screen back to how it was",
            "put the dock back how it was",
        ] {
            assert_eq!(back(text), Some(BACK), "{text}");
        }
        for text in ["keep this resolution", "please keep the new screen size"] {
            assert_eq!(back(text), Some(SCREEN_STAYS), "{text}");
        }
        for text in [
            "undo the last two things",
            "undo everything",
            "undo everything you did today",
            "can you undo all my changes",
            "revert the last 3 changes",
        ] {
            assert_eq!(back(text), Some(ONE_BY_ONE), "{text}");
        }
        for text in [
            "hide the bar, then put it back how it was",
            "put it back",
            "bring back the bar",
            "how was it",
            "make it how i like it",
            "undo border",
            "undo the last thing i did in gimp",
            "undo what i typed",
            "cancel the last reminder",
            "how was the screen back then",
            "take the dock back",
            "take me back",
            "go back to the last song",
            "go back to the window i had before",
            "bring back the last window",
            "i want the old version of firefox",
            "i want the last screen",
            "undo the bar at the bottom and change the theme",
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
            (cmd("display text size 14"), "make it 400"),
            (cmd("display text size 14"), "left"),
            (cmd("toggle nightlight on"), "turn it up"),
            (cmd("toggle nightlight on"), "too much"),
            (cmd("system lock"), "again"),
            (cmd("theme set Nord"), "make it bigger"),
            (set("audio.volume", "30%"), "make it bigger"),
            (cmd("bluetooth power off"), "turn off the bar"),
            (cmd("brightness display +10%"), "no more notifications"),
        ] {
            assert_eq!(follow(text, &[last]), None, "{text}");
        }
        assert_eq!(follow("make it 12", &[]), None);
        assert_eq!(follow("make it 12", &[set("audio.volume", "3%"), set("decoration.rounding", "8")]), None);
    }
}

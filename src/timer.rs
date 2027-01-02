//! Times and timers in the words people use.
//!
//! `clock.rs` reads "at 15:30" in a request with "remind" in it. Here "half past
//! 3" and "515" get that form, and "set an alarm for" and "wake me at" become a
//! reminder. "Pasta, 11 minutes" has no such word at all, so that is a guess.

use crate::clock;
use crate::cover;
use crate::hints::{close_edge, open_edge};
use crate::phrase::plain;

const LONGEST: u32 = crate::policy::LONGEST_REMINDER as u32;

/// One word as it is compared. "Twelve" is 12 here too.
fn small(word: &str) -> String {
    let word = plain(close_edge(open_edge(word)).trim_end_matches('?'));
    match word.as_str() {
        "eleven" => "11".into(),
        "twelve" => "12".into(),
        "fifteen" => "15".into(),
        "twenty" => "20".into(),
        "thirty" => "30".into(),
        "forty" => "40".into(),
        "fortyfive" => "45".into(),
        "sixty" => "60".into(),
        _ => word,
    }
}

fn number(word: &str) -> Option<u32> {
    (word.len() < 5 && word.bytes().all(|byte| byte.is_ascii_digit())).then(|| word.parse().ok()).flatten()
}

fn is_unit(word: &str) -> bool {
    ["min", "mins", "minute", "minutes", "hour", "hours", "hr", "hrs", "sec", "secs", "second", "seconds"].contains(&word)
}

/// True for a word that is a time of day on its own: "3:30", "5pm".
fn is_clock(word: &str) -> bool {
    let bare = word.trim_end_matches("am").trim_end_matches("pm");
    let parts: Vec<&str> = bare.split(':').collect();
    let all = parts
        .iter()
        .all(|part| !part.is_empty() && part.len() < 3 && part.bytes().all(|byte| byte.is_ascii_digit()));
    all && (parts.len() == 2 || parts.len() == 1 && bare.len() < word.len())
}

/// "In 10 minutes" says how long, and then any time of day is a part of the text.
fn says_how_long(said: &[String]) -> bool {
    said.windows(3).any(|three| {
        ["in", "after"].contains(&three[0].as_str())
            && (number(&three[1]).is_some() || ["a", "an", "half"].contains(&three[1].as_str()))
            && three[2..].iter().any(|word| is_unit(word) || word == "an")
    })
}

/// A request for a reminder with its time in digits: "remind me at half past 3" as
/// "remind me at 3:30". "Wake me at 7" is a reminder too. Anything else stays as it
/// is.
pub fn in_digits(request: &str) -> String {
    let told = as_tell(request);
    let request = told.as_deref().unwrap_or(request);
    let turned = when_it_is(request);
    let request = turned.as_deref().unwrap_or(request);
    let typed: Vec<&str> = request.split(' ').collect();
    let said: Vec<String> = typed.iter().map(|word| small(word)).collect();
    if !is_for_later(&typed, &said) || request.starts_with('/') {
        return request.into();
    }
    // The time is a number of minutes already, and any other is in the text.
    if says_how_long(&said) {
        let typed: Vec<String> = typed.iter().map(|word| (*word).into()).collect();
        return as_a_reminder(&typed).unwrap_or_else(|| request.into());
    }
    as_a_reminder(&with_hours(&typed, &said)).unwrap_or_else(|| request.into())
}

/// What asks to be told, with "me" behind it. Many learners say "say me".
const TELLS: &[&str] = &["tell", "ping", "warn", "nudge", "alert", "say", "buzz", "poke", "prod", "notify"];

/// "Give me a shout in 45 minutes" as "remind me in 45 minutes", and "don't let me
/// forget to call at 5" as "remind me to call at 5".
fn as_tell(request: &str) -> Option<String> {
    const CALLS: &[&str] = &["shout", "nudge", "poke", "ping", "buzz", "prod", "warning", "headsup", "beep"];
    let typed: Vec<&str> = request.split(' ').collect();
    let said: Vec<String> = typed.iter().map(|word| small(word)).collect();
    let words: Vec<&str> = said.iter().map(String::as_str).collect();
    let polite = |from: usize| words[..from].iter().all(|word| ["please", "pls", "hey", "ok", "can", "could", "you"].contains(word));
    let (from, long) = (0..words.len()).filter(|at| polite(*at)).find_map(|at| match words[at..] {
        ["give", "me", "a", "heads", "up", ..] => Some((at, 5)),
        ["give", "me", "a", call, ..] if CALLS.contains(&call) => Some((at, 4)),
        ["dont", "let", "me", "forget", "to" | "about" | "that" | "the" | "my", ..] => Some((at, 4)),
        ["do", "not", "let", "me", "forget", "to" | "about" | "that" | "the" | "my", ..] => Some((at, 5)),
        _ => None,
    })?;
    Some([&typed[..from], &["remind", "me"], &typed[from + long..]].concat().join(" "))
}

/// "Tell me when it's 5 o'clock" as "tell me at 5 o'clock".
fn when_it_is(request: &str) -> Option<String> {
    let typed: Vec<&str> = request.split(' ').collect();
    let said: Vec<String> = typed.iter().map(|word| small(word)).collect();
    let words: Vec<&str> = said.iter().map(String::as_str).collect();
    let (at, long) = (0..words.len()).find_map(|at| match words[at..] {
        ["when", "its", ..] => Some((at, 2)),
        ["when", "it", "is", ..] => Some((at, 3)),
        _ => None,
    })?;
    let next = *words.get(at + long)?;
    let is_time = is_clock(next)
        || ["noon", "midnight"].contains(&next)
        || number(next).is_some_and(|hour| hour < 25) && !words.get(at + long + 1).is_some_and(|unit| is_unit(unit) || unit.starts_with("deg"));
    (at > 0 && is_time).then(|| [&typed[..at], &["at"], &typed[at + long..]].concat().join(" "))
}

/// True for what rings later: a reminder, an alarm, "wake me" and "tell me at 5".
fn is_for_later(typed: &[&str], said: &[String]) -> bool {
    said.iter().any(|word| word.starts_with("remind") || word == "alarm") || call(typed, said).is_some()
}

/// Where "wake me" or "tell me" stands, if it asks for one thing at one time. In
/// "don't wake me at 7", "shut down at 10 and wake me at 7" and "wake me if it
/// rains" it is no reminder.
fn call(typed: &[&str], said: &[String]) -> Option<usize> {
    const LEADS: &[&str] = &[
        "please", "pls", "can", "could", "would", "will", "you", "hey", "hi", "ok", "okay", "and", "then", "also", "just", "so", "i", "want", "need", "to", "have", "kindly",
    ];
    const ELSE: &[&str] = &["if", "when", "unless", "until", "till", "not", "dont", "every", "each", "week", "month", "days"];
    // "The nurse comes at 3, tell me five minutes before".
    let is_ahead = |at: usize| {
        let long = matches!(said.get(at).map(String::as_str), Some("half" | "a" | "an")) || said.get(at).is_some_and(|word| number(word).is_some());
        let unit = (at + 1..said.len().min(at + 5)).find(|at| is_unit(&said[*at]));
        long && unit.and_then(|unit| said.get(unit + 1)).is_some_and(|word| clock::AHEAD.contains(&word.as_str()))
    };
    let is_time = says_how_long(said) || said.iter().any(|word| word == "at") || (0..said.len()).any(is_ahead);
    let at = said
        .windows(2)
        .position(|pair| pair[1] == "me" && (pair[0] == "wake" || is_time && TELLS.contains(&pair[0].as_str())))?;
    let (front, rest) = (&said[..at], &said[at + 2..]);
    // "Tell me a joke at 5" wants something told.
    let names = said[at] != "wake"
        && !is_ahead(at + 2)
        && rest
            .first()
            .is_some_and(|word| !["at", "in", "by", "around", "to", "that", "about", "after", "tomorrow", "tonight", "when", "please"].contains(&word.as_str()));
    let is_led = front.iter().all(|word| LEADS.contains(&word.as_str()))
        // "In 25 minutes tell me" and "the nurse comes at 3, tell me at 2".
        || front.first().is_some_and(|word| ["in", "at", "after", "tomorrow", "tonight"].contains(&word.as_str()))
        // "My break is over in 15 minutes, tell me".
        || says_how_long(front) && typed[at - 1].ends_with(',') && rest.iter().all(|word| ["then", "please", "pls", "ok"].contains(&word.as_str()))
        || is_ahead(at + 2) && typed[at - 1].ends_with([',', '.', ';', '!'])
        || typed[at - 1].ends_with([',', '.', ';', '!']) && !front.iter().any(|word| word.contains(|c: char| c.is_ascii_digit()));
    let is_odd = rest.iter().any(|word| ELSE.contains(&word.as_str())) || rest.windows(2).any(|pair| pair == ["day", "after"]);
    // "Wake me at 7, no, at 8".
    let is_anew = (at..typed.len()).any(|at| said[at] == "no" && typed[at - 1].ends_with(','));
    (is_led && !is_odd && !is_anew && !names).then_some(at)
}

/// True for a request with such a "wake me" or "tell me" in it.
pub fn calls(request: &str) -> bool {
    let typed: Vec<&str> = request.split(' ').collect();
    let said: Vec<String> = typed.iter().map(|word| small(word)).collect();
    call(&typed, &said).is_some()
}

/// The words with each time of day in digits.
fn with_hours(typed: &[&str], said: &[String]) -> Vec<String> {
    let word = |at: usize| said.get(at).map_or("", String::as_str);
    let hour = |at: usize| number(word(at)).filter(|hour| (1..=12).contains(hour) && !is_unit(word(at + 1)) && word(at + 1) != "past");
    let led = |at: usize| at > 0 && ["at", "for", "by", "around", "about", "me", "tomorrow", "tonight", "reminder", "alarm"].contains(&word(at - 1));
    let ends = |at: usize| {
        at >= said.len()
            || typed[at - 1].ends_with([',', '.', ';', '!'])
            || ["to", "about", "that", "for", "and", "am", "pm", "in", "tomorrow", "tonight", "today", "please"].contains(&word(at))
    };
    let mut out: Vec<String> = Vec::new();
    let mut at = 0;
    while at < typed.len() {
        // "A quarter past" has an article that the digits do not need.
        let from = at + usize::from(word(at) == "a" && word(at + 1) == "quarter");
        let found = match (word(from), word(from + 1)) {
            ("half", "past") => hour(from + 2).map(|hour| (hour, 30, 3)),
            ("half", _) if led(at) => hour(from + 1).map(|hour| (hour, 30, 2)),
            ("quarter", "past" | "after") => hour(from + 2).map(|hour| (hour, 15, 3)),
            ("quarter", "to" | "til" | "till" | "before") => hour(from + 2).map(|hour| (if hour == 1 { 12 } else { hour - 1 }, 45, 3)),
            (minutes, "past") => number(minutes)
                .filter(|minutes| (1..60).contains(minutes))
                .and_then(|minutes| Some((hour(from + 2)?, minutes, 3))),
            // "For 515" and "at 0730".
            (digits, _) if (3..5).contains(&digits.len()) && at > 0 && ["at", "for", "by"].contains(&word(at - 1)) && ends(from + 1) => {
                number(digits).map(|all| (all / 100, all % 100, 1)).filter(|(hour, minute, _)| *hour < 24 && *minute < 60)
            }
            _ => None,
        };
        if let Some((hour, minute, long)) = found {
            let end = from + long;
            let last = typed[end - 1];
            let mark = &last[close_edge(last).len()..];
            if at == 0 || !["at", "for", "by"].contains(&word(at - 1)) {
                out.push("at".into());
            }
            out.push(format!("{hour}:{minute:02}{mark}"));
            at = end;
            continue;
        }
        let before = at.checked_sub(1).map_or("", word);
        let now = word(at);
        // "Remind me 2:45 school run" has no "at".
        if is_clock(now) && (before == "me" || before.starts_with("remind") || before == "alarm") {
            out.push("at".into());
        }
        // "At ten", and "in afternoon" of somebody who learns the language.
        let is_word = before == "at" && number(now).is_some_and(|hour| (1..=12).contains(&hour)) && ends(at + 1) && !typed[at].starts_with(|c: char| c.is_ascii_digit());
        if before == "in" && ["morning", "afternoon", "evening"].contains(&now) {
            out.push("the".into());
        }
        out.push(if is_word { typed[at].replace(close_edge(typed[at]), now) } else { typed[at].into() });
        at += 1;
    }
    with_an_hour(out)
}

/// "Tomorrow morning" alone is 9 o'clock, and so on. The plan shows the wait.
fn with_an_hour(words: Vec<String>) -> Vec<String> {
    let said: Vec<String> = words.iter().map(|word| small(word)).collect();
    let has_time = said
        .windows(2)
        .any(|pair| ["at", "by", "for"].contains(&pair[0].as_str()) && pair[1].starts_with(|c: char| c.is_ascii_digit()))
        || said.iter().any(|word| is_clock(word) || ["noon", "midday", "midnight"].contains(&word.as_str()));
    let part = said
        .windows(2)
        .position(|pair| pair[0] == "tomorrow" && ["morning", "afternoon", "evening"].contains(&pair[1].as_str()));
    let Some(at) = part.filter(|_| !has_time) else { return words };
    let hour = match said[at + 1].as_str() {
        "morning" => "9am",
        "afternoon" => "3pm",
        _ => "7pm",
    };
    let mark = &words[at + 1][close_edge(&words[at + 1]).len()..];
    let time = ["tomorrow".to_string(), "at".into(), format!("{hour}{mark}")];
    [&words[..at], &time, &words[at + 2..]].concat()
}

/// "Set an alarm for 7:00" and "wake me at 7:00" with "remind" in them.
fn as_a_reminder(words: &[String]) -> Option<String> {
    let said: Vec<String> = words.iter().map(|word| small(word)).collect();
    if said.iter().any(|word| word.starts_with("remind")) {
        return Some(words.join(" "));
    }
    let is = |at: usize, one: &[&str]| said.get(at).is_some_and(|word| one.contains(&word.as_str()));
    let typed: Vec<&str> = words.iter().map(String::as_str).collect();
    let called = call(&typed, &said);
    if let Some(at) = called.filter(|at| is(*at, &["wake"])) {
        let rest = at + 2 + usize::from(is(at + 2, &["up"]));
        // "Wake me in 20 minutes, I'm just resting my eyes".
        const TELLS_WHY: &[&str] = &["i", "im", "ive", "i'm", "i've", "its", "it's", "just", "because", "cause"];
        let end = (rest + 1..said.len())
            .find(|at| typed[at - 1].ends_with([',', '.', ';']) && is(*at, TELLS_WHY))
            .unwrap_or(said.len());
        let after = words[rest..end].join(" ").trim_end_matches([',', '.', ';']).to_string();
        let after = after.strip_prefix("after ").map_or(after.clone(), |time| format!("in {time}"));
        // "Wake me at 7 for work" says what for, and the text is that.
        let says_why = said[rest..end].iter().any(|word| ["for", "to", "because", "so"].contains(&word.as_str()));
        let text = if says_why { "" } else { " to wake up" };
        return Some([&words[..at], &["remind me".into(), format!("{after}{text}")]].concat().join(" "));
    }
    if let Some(at) = called {
        return Some([&words[..at], &["remind".into()], &words[at + 1..]].concat().join(" "));
    }
    // "Cancel the alarm" sets none.
    let at = said.iter().position(|word| word == "alarm")?;
    let sets = at < 4
        && said[..at]
            .iter()
            .all(|word| ["set", "an", "a", "make", "put", "the", "my", "me", "please", "add", "create", "give", "can", "you"].contains(&word.as_str()));
    let timed = is(at + 1, &["for", "at", "in", "tomorrow"]);
    (sets && timed).then(|| {
        let front: Vec<String> = words[..at]
            .iter()
            .filter(|word| !["an", "a", "the", "my"].contains(&word.to_lowercase().as_str()))
            .cloned()
            .collect();
        let front = if front.is_empty() { vec!["set".into()] } else { front };
        [&front[..], &["a reminder".into()], &words[at + 1..]].concat().join(" ")
    })
}

/// The minutes and the text of a part that is a reminder of its own: "wake me at
/// 4", "remind me in 10 minutes to call". `None` for anything else.
pub fn reminder(part: &str) -> Option<(u32, String)> {
    let clock = clock::as_minutes(&in_digits(part), clock::now()?);
    let words: Vec<&str> = clock.split(' ').collect();
    let said: Vec<String> = words.iter().map(|word| small(word)).collect();
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    let start = match &said[..] {
        ["remind", "me", ..] => 2,
        ["set", "a", "reminder" | "timer", ..] => 3,
        ["reminder" | "timer", ..] => 1,
        _ => return None,
    };
    let (at, minutes, long) = (start..said.len()).find_map(|at| length(&said, at).map(|(minutes, long)| (at, minutes, long)))?;
    let from = if at > start && ["in", "for"].contains(&said[at - 1]) { at - 1 } else { at };
    // One time more is for another reminder.
    if (at + long..said.len()).any(|at| length(&said, at).is_some()) {
        return None;
    }
    let text = [&words[start..from], &words[at + long..]].concat();
    let skip = usize::from(text.first().is_some_and(|word| ["to", "about", "that", "for", "of"].contains(&small(word).as_str())));
    Some((minutes, close_edge(&text[skip..].join(" ")).to_string()))
}

/// How many minutes the words from `at` on say, and how many words that takes.
fn length(said: &[&str], at: usize) -> Option<(u32, usize)> {
    let word = |at: usize| said.get(at).copied().unwrap_or("");
    let each = |unit: &str| match unit {
        "min" | "mins" | "minute" | "minutes" => Some(1),
        "hour" | "hours" | "hr" | "hrs" => Some(60),
        _ => None,
    };
    let found = match (word(at), word(at + 1), word(at + 2)) {
        ("half", "an", "hour") => Some((30, 3)),
        ("an", "hour", _) => Some((60, 2)),
        (glued, ..) if glued.starts_with(|c: char| c.is_ascii_digit()) && glued.ends_with(|c: char| c.is_ascii_lowercase()) => {
            let end = glued.find(|c: char| !c.is_ascii_digit())?;
            let unit = if glued[end..] == *"m" { "min" } else { &glued[end..] };
            Some((number(&glued[..end])? * each(unit)?, 1))
        }
        (digits, unit, _) => number(digits).and_then(|count| Some((count.checked_mul(each(unit)?)?, 2))),
    };
    found.filter(|(minutes, _)| (1..=LONGEST).contains(minutes))
}

/// A timer that nobody called one: "pasta, 11 minutes", "another for the potatoes,
/// 20 minutes", "nap time, 40 minutes then beep", "20 past 7 bath time give me a
/// shout". The rest of the words is the text.
pub fn unsaid(request: &str) -> Option<(u32, String)> {
    // Any of these wants something else of a time, or asks.
    const OTHER: &[&str] = &[
        "every", "each", "ago", "last", "until", "till", "before", "after", "ahead", "back", "forward", "left", "away", "long", "how", "what", "when", "if", "off", "down", "more",
        "less", "add", "extend", "extra", "longer", "cancel", "delete", "scrap", "forget", "drop", "remove", "clear", "stop", "pause", "resume", "skip", "turn", "switch", "mute",
        "lock", "shut", "play", "open", "close", "show", "timer", "alarm", "move", "make", "change", "is", "are", "was", "has", "took", "takes", "lasts", "need", "needs", "have",
        "within", "only", "dont", "not", "no", "keep", "put", "go", "from", "rewind", "restart", "sleep", "search", "find", "push", "snooze", "shutdown", "disturb", "quiet",
        "silence", "wait", "same", "again", "but", "block", "book", "order", "buy", "run", "send", "charge", "ban", "limit", "use", "allow", "download", "record", "film", "watch",
        "wake",
    ];
    // What asks for a sound at the end of it, and what stands between.
    const RINGS: &[&str] = &[
        "beep",
        "ring",
        "buzz",
        "shout",
        "ping",
        "tell",
        "say",
        "alert",
        "timer",
        "clock",
        "another",
        "countdown",
        "nudge",
        "alarm",
        "remember",
        "warn",
        "heads",
    ];
    const AROUND: &[&str] = &[
        "in",
        "and",
        "another",
        "1",
        "a",
        "an",
        "the",
        "for",
        "then",
        "beep",
        "ring",
        "buzz",
        "start",
        "clock",
        "timer",
        "give",
        "me",
        "shout",
        "tell",
        "let",
        "know",
        "ping",
        "please",
        "pls",
        "set",
        "when",
        "its",
        "it",
        "done",
        "up",
        "now",
        "countdown",
        "alert",
        "say",
        "that",
        "to",
        "at",
        "about",
        "one",
        "of",
        "nudge",
        "alarm",
        "with",
        "also",
        "remember",
        "warn",
        "heads",
        "starts",
        "begins",
    ];
    let typed: Vec<&str> = request.split(' ').filter(|word| !word.is_empty()).collect();
    let said: Vec<String> = typed.iter().map(|word| small(word)).collect();
    // "Tell me in 10 minutes to eat" is a reminder, which the model reads.
    let is_call = call(&typed, &said).is_some();
    if is_call || request.ends_with('?') || said.iter().any(|word| OTHER.contains(&word.as_str()) || word.starts_with("remind")) {
        return None;
    }
    // "A 24 hour clock" is a way to show the time.
    let has = |one: &str| said.iter().any(|word| word == one);
    if has("clock") && ["12", "24", "12h", "24h"].iter().any(|hours| has(hours)) {
        return None;
    }
    let rings = said.iter().any(|word| RINGS.contains(&word.as_str()));
    let words: Vec<&str> = said.iter().map(String::as_str).collect();
    let mut found: Vec<(usize, u32, usize)> = (0..words.len()).filter_map(|at| length(&words, at).map(|(minutes, long)| (at, minutes, long))).collect();
    // "Half an hour" has "an hour" in it.
    found.dedup_by(|new, old| new.0 < old.0 + old.2);
    let (start, end, minutes) = match &found[..] {
        [(at, minutes, long)] => (*at, at + long, *minutes),
        [] if rings => by_the_clock(&typed, &said)?,
        _ => return None,
    };
    let is_around = |at: &usize| AROUND.contains(&words[*at]);
    let trimmed = |from: usize, to: usize| {
        let first = (from..to).find(|at| !is_around(at))?;
        let last = (from..to).rev().find(|at| !is_around(at))?;
        Some(close_edge(&typed[first..=last].join(" ")).to_string())
    };
    let text: Vec<String> = [trimmed(0, start), trimmed(end, words.len())].into_iter().flatten().collect();
    // With nothing that rings it has to be as short as a note, with the time at one end.
    let is_note = words.len() < 7 && !text.is_empty() && (start == 0 || end == words.len());
    let text = text.join(" ");
    ((rings || is_note) && text.split(' ').count() < 8 && cover::names_nothing(&text)).then_some((minutes, text))
}

/// "Set a timer for half an hour, tyre sealant", "timer 20 min bread" and "start a 90
/// min timer for the dough": how long, and what stands beside it as the text. The
/// model copies the whole request or has no answer. `None` for a timer without a name.
pub fn labeled(request: &str) -> Option<(u32, String)> {
    const SETS: &[&str] = &[
        "set", "start", "put", "give", "make", "add", "create", "run", "need", "want", "begin", "get", "do", "please", "pls", "can", "could", "you", "i", "me", "on", "a", "an",
        "the", "another", "new", "up", "ok", "hey", "so", "and", "now", "quick", "us",
    ];
    const NAMES: &[&str] = &["timer", "timers", "alarm", "countdown", "reminder"];
    // Any of these makes more of it than a name.
    const MORE: &[&str] = &[
        "extend", "shorten", "pause", "resume", "reset", "restart", "change", "delete", "remove", "clear", "check", "show", "snooze", "skip", "end", "move", "push", "kill",
        "first", "last", "other", "second", "both", "two", "running", "current", "every", "each", "when", "if", "until", "till", "before", "after", "then", "and", "or", "not",
        "dont", "no", "cancel", "stop", "to", "from", "longer", "more", "left", "turn", "open", "mute", "play", "close", "lock", "remind", "at", "by", "tomorrow", "twice",
        "again", "instead", "wait",
    ];
    let typed: Vec<&str> = request.split(' ').filter(|word| !word.is_empty()).collect();
    let said: Vec<String> = typed.iter().map(|word| small(word)).collect();
    let words: Vec<&str> = said.iter().map(String::as_str).collect();
    let name = words.iter().position(|word| NAMES.contains(word))?;
    let (at, minutes, long) = (0..words.len()).find_map(|at| length(&words, at).map(|(minutes, long)| (at, minutes, long)))?;
    // The two stand side by side: "timer for 20 minutes" or "20 minute timer".
    let (start, end) = if at > name { (name, at + long) } else { (at, name + 1) };
    let between = if at > name { &words[name + 1..at] } else { &words[at + long..name] };
    let rest = &words[end..];
    // "Pasta timer 9 minutes" has the name in front.
    let front = words[..start].iter().take_while(|word| SETS.contains(word)).count();
    if rest.is_empty() && at > name && (1..4).contains(&(start - front)) && between.iter().all(|word| ["for", "of", "in", "on"].contains(word)) {
        let called = &words[front..start];
        let is_name = called
            .iter()
            .all(|word| !MORE.contains(word) && !SETS.contains(word) && !["this", "that", "my", "is", "much", "how", "long"].contains(word) && word.len() > 2);
        return (is_name && cover::names_nothing(&called.join(" "))).then(|| (minutes, close_edge(&typed[front..start].join(" ")).to_string()));
    }
    if !words[..start].iter().all(|word| SETS.contains(word))
        || !between.iter().all(|word| ["for", "of", "in", "on", "with", "about"].contains(word))
        || rest.is_empty()
        || rest
            .iter()
            .any(|word| MORE.contains(word) || word.starts_with(|c: char| c.is_ascii_digit()) || is_unit(word) || NAMES.contains(word))
    {
        return None;
    }
    let skip = rest
        .iter()
        .take_while(|word| ["please", "pls", "for", "the", "my", "called", "named", "labeled", "labelled", "about", "on", "its"].contains(word))
        .count();
    // "For the cake please" is about the cake.
    let last = said.iter().rposition(|word| !["please", "pls", "thanks"].contains(&word.as_str())).map_or(0, |at| at + 1);
    let text = close_edge(&typed[(end + skip).min(last)..last].join(" ")).to_string();
    let why = ["please", "pls", "thanks", "now", "i", "im", "ive", "quick"].contains(&rest.get(skip).copied().unwrap_or(""));
    (!text.is_empty() && !why && rest.len() - skip < 7 && !text.contains([',', '.', ';', '?'])).then_some((minutes, text))
}

/// Where a time of day is in these words, and how many minutes away.
fn by_the_clock(typed: &[&str], said: &[String]) -> Option<(usize, usize, u32)> {
    let all = with_hours(typed, said);
    let clocks: Vec<usize> = (0..all.len()).filter(|at| is_clock(&small(&all[*at]))).collect();
    let [at] = clocks[..] else { return None };
    let (minutes, _) = reminder(&format!("remind me at {} to wake", small(&all[at])))?;
    // The words behind it are the same in both.
    let end = typed.len() - (all.len() - at - 1);
    let start = (0..end)
        .rev()
        .find(|from| with_hours(&typed[*from..end], &said[*from..end]).iter().any(|word| is_clock(&small(word))))?;
    Some((start, end, minutes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_in_words_gets_digits() {
        for (typed, wanted) in [
            ("remind me at half past 1 to send it", "remind me at 1:30 to send it"),
            ("tell me when it's 5 o'clock", "remind me at 5 o'clock"),
            ("tell me when it is 30 degrees", "tell me when it is 30 degrees"),
            ("remind me at half 6 about parents evening", "remind me at 6:30 about parents evening"),
            ("at half past three in afternoon remind me to call", "at 3:30 in the afternoon remind me to call"),
            ("remind me tomorrow morning at ten to call", "remind me tomorrow morning at 10 to call"),
            ("remind me 2:45 school run", "remind me at 2:45 school run"),
            ("remind me tomorrow morning to pay", "remind me tomorrow at 9am to pay"),
            ("set an alarm for 515", "set a reminder for 5:15"),
            ("wake me up at quarter to 7", "remind me at 6:45 to wake up"),
            ("wake me at half past three for my programme", "remind me at 3:30 for my programme"),
            ("tell me at quarter to 4 that i have to leave", "remind me at 3:45 that i have to leave"),
            // These stay as they are.
            (
                "remind me in 10 minutes that it starts at half past 8",
                "remind me in 10 minutes that it starts at half past 8",
            ),
            ("cancel the alarm", "cancel the alarm"),
            ("make the window half as wide", "make the window half as wide"),
            ("remind me at 5pm to leave", "remind me at 5pm to leave"),
            ("remind me in half an hour to eat", "remind me in half an hour to eat"),
            ("wake me up in 20 min", "remind me in 20 min to wake up"),
            ("ping me in 20 minutes to check the run", "remind me in 20 minutes to check the run"),
            ("in 25 minutes say me that the tea is ready", "in 25 minutes remind me that the tea is ready"),
            ("tell me how long it takes", "tell me how long it takes"),
            ("nap, wake me after 30 minutes", "nap, remind me in 30 minutes to wake up"),
            ("wake me in 20 minutes, im just resting my eyes", "remind me in 20 minutes to wake up"),
            ("could you wake me at 7", "could you remind me at 7 to wake up"),
            ("don't wake me at 7", "don't wake me at 7"),
            ("wake me if it rains at 7", "wake me if it rains at 7"),
            ("wake me the day after tomorrow at 7", "wake me the day after tomorrow at 7"),
            ("wake me at 7, no, at 8", "wake me at 7, no, at 8"),
            ("shut down at 22:00 and wake me at 7", "shut down at 22:00 and wake me at 7"),
            ("my note says wake me at 7", "my note says wake me at 7"),
            ("tell me a joke at 5", "tell me a joke at 5"),
            ("poke me in 20 minutes about the laundry", "remind me in 20 minutes about the laundry"),
            ("give me a shout in 45 minutes, the glue is dry", "remind me in 45 minutes, the glue is dry"),
            ("don't let me forget to call dad at 7", "remind me to call dad at 7"),
            ("don't let me sleep", "don't let me sleep"),
            ("give me a beep", "remind me"),
            ("my break is over in 15 minutes, tell me", "my break is over in 15 minutes, remind me"),
            ("the nurse comes at 3, tell me five minutes before", "the nurse comes at 3, remind me five minutes before"),
        ] {
            assert_eq!(in_digits(typed), wanted);
        }
    }

    #[test]
    fn a_timer_with_a_name_keeps_it() {
        for (typed, minutes, text) in [
            ("set a timer for half an hour, tyre sealant", 30, "tyre sealant"),
            ("start a 90 min timer for the bulk ferment", 90, "bulk ferment"),
            ("5 min timer, tea", 5, "tea"),
            ("timer 20 min bread", 20, "bread"),
            ("pasta timer 9 min", 9, "pasta"),
            ("timer: 30 minutes, nap", 30, "nap"),
        ] {
            assert_eq!(labeled(typed), Some((minutes, text.to_string())), "{typed}");
        }
        for typed in [
            "set a timer for 10 minutes",
            "extend my timer 10 minutes",
            "extend timer 10 minutes",
            "last timer 10 minutes",
            "timer 10 minutes and mute the sound",
            "timer 5 minutes and another for 10",
            "cancel the 10 minute timer for the eggs",
            "set a timer for 10 minutes please",
            "set a timer for 10 minutes, i need a break",
            "timer 7 mins eggs, and turn the sound up",
        ] {
            assert_eq!(labeled(typed), None, "{typed}");
        }
    }

    #[test]
    fn a_note_with_a_time_is_a_timer() {
        for (typed, minutes, text) in [
            ("pasta, 11 minutes", 11, "pasta"),
            ("and another one for piano 30 min", 30, "piano"),
            ("and another for the potatoes, 20 minutes", 20, "potatoes"),
            ("nap time, 40 minutes then beep", 40, "nap time"),
            ("15 minutes reading, start the clock", 15, "reading"),
            ("in 25 minutes say me that the tea is ready", 0, ""),
            ("half an hour for the cake and then ring", 30, "cake"),
            ("my class starts in ten minutes, warn me then", 10, "my class"),
            ("my meeting starts in 15 minutes, give me a heads up", 15, "my meeting"),
        ] {
            let wanted = (minutes > 0).then(|| (minutes, text.to_string()));
            assert_eq!(unsaid(typed), wanted, "{typed}");
        }
        for typed in [
            "add 10 minutes to the timer",
            "mute for 10 minutes",
            "skip 2 minutes",
            "the meeting is 30 minutes",
            "how long is 90 minutes",
            "volume 30",
            "screen off in 10 minutes",
            "cancel the 10 minute timer",
            "10 more minutes",
        ] {
            assert_eq!(unsaid(typed), None, "{typed}");
        }
        assert!(unsaid("20 past 7 bath time give me a shout").is_some_and(|(_, text)| text == "bath time"));
    }

    #[test]
    fn a_reminder_in_a_list_has_its_minutes_and_its_text() {
        assert_eq!(reminder("remind me in 10 minutes to call Sam"), Some((10, "call Sam".into())));
        assert_eq!(reminder("timer 5 minutes"), Some((5, String::new())));
        assert!(reminder("wake me at 4").is_some_and(|(_, text)| text == "wake up"));
        assert_eq!(reminder("mute the sound"), None);
        assert_eq!(reminder("remind me to call"), None);
    }
}

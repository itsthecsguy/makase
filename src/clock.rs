//! "Remind me at 20:15" as a number of minutes from now.
//!
//! A reminder in Omarchy takes minutes and no time of day, and that is all the
//! model was taught. So a time in a reminder is written as "in 40 minutes"
//! before anything else reads the request. The plan shows the wait, which
//! tells the user which 8 o'clock was understood.

use crate::guard;
use crate::hints::{close_edge, open_edge};
use crate::timer;

const DAY: u32 = 24 * 60;

/// The time of day in minutes since midnight, and the second.
pub fn now() -> Option<(u32, u32)> {
    extern "C" {
        fn localtime_r(time: *const i64, tm: *mut u64) -> *mut u64;
    }
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    // `struct tm` starts with the second, the minute and the hour, as three
    // 32-bit numbers, and takes less than half of this room.
    let mut tm = [0u64; 16];
    // SAFETY: both pointers are valid for the call, and `tm` is larger than
    // the struct and aligned for it. `time_t` has 64 bits on every platform
    // Makase is built for.
    if unsafe { localtime_r(&seconds, tm.as_mut_ptr()) }.is_null() {
        return None;
    }
    // SAFETY: a `u64` array holds twice as many `i32`, all of them set.
    let fields = unsafe { std::slice::from_raw_parts(tm.as_ptr().cast::<i32>(), 3) };
    let [second, minute, hour] = [fields[0], fields[1], fields[2]].map(|n| n.unsigned_abs());
    (hour < 24 && minute < 60).then_some((hour * 60 + minute, second))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Half {
    Am,
    Pm,
    /// 24-hour time, as in `20:15` and `08:15`.
    Full,
    Unsaid,
}

/// `5pm`, `8:15`, `20.15`, `noon`: the hour, the minute, and what it says
/// about the half of the day. A number alone counts, as in "at 5".
fn time_in(word: &str) -> Option<(u32, u32, Half, bool)> {
    match word {
        "noon" | "midday" => return Some((12, 0, Half::Full, true)),
        "midnight" => return Some((0, 0, Half::Full, true)),
        _ => {}
    }
    let (digits, half) = [("a.m", Half::Am), ("p.m", Half::Pm), ("am", Half::Am), ("pm", Half::Pm)]
        .iter()
        .find_map(|(end, half)| word.strip_suffix(end).map(|rest| (rest, *half)))
        .unwrap_or((word, Half::Unsaid));
    let (hour, minute) = match digits.split_once([':', '.']) {
        Some((hour, minute)) if minute.len() == 2 => (hour, Some(minute)),
        Some(_) => return None,
        None => (digits, None),
    };
    let number = |text: &str| {
        (!text.is_empty() && text.len() <= 2 && text.bytes().all(|b| b.is_ascii_digit()))
            .then(|| text.parse::<u32>().ok())
            .flatten()
    };
    let (h, m) = (number(hour)?, minute.map_or(Some(0), number)?);
    let half = match half {
        Half::Unsaid if h > 12 || h == 0 || hour.starts_with('0') => Half::Full,
        Half::Am | Half::Pm if h == 0 || h > 12 => return None,
        other => other,
    };
    (h < 24 && m < 60).then_some((h, m, half, minute.is_some() || half != Half::Unsaid))
}

/// What the words beside a time say about its day.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Day {
    tomorrow: Option<bool>,
    /// `morning`, `evening` or `night`.
    part: Option<&'static str>,
}

impl Day {
    /// Both, unless they say the same kind of thing twice.
    fn and(self, other: Day) -> Option<Day> {
        let twice = self.tomorrow.is_some() && other.tomorrow.is_some() || self.part.is_some() && other.part.is_some();
        (!twice).then_some(Day {
            tomorrow: self.tomorrow.or(other.tomorrow),
            part: self.part.or(other.part),
        })
    }
}

/// The day that starts at word `at`, as in "tomorrow evening", and how many
/// words it takes.
fn day_in(read: &[String], at: usize) -> Option<(Day, usize)> {
    let word = |at: usize| read.get(at).map_or("", String::as_str);
    let part = |word: &str| match word {
        "morning" => Some("morning"),
        "afternoon" | "evening" => Some("evening"),
        "night" => Some("night"),
        _ => None,
    };
    let (tomorrow, part, used) = match (word(at), word(at + 1), word(at + 2)) {
        ("tomorrow", next, _) => (Some(true), part(next), 1 + usize::from(part(next).is_some())),
        ("tonight", ..) => (Some(false), Some("night"), 1),
        ("today", ..) => (Some(false), None, 1),
        ("this", next @ ("morning" | "afternoon" | "evening"), _) => (Some(false), part(next), 2),
        ("in", "the", next @ ("morning" | "afternoon" | "evening")) => (None, part(next), 3),
        ("at", "night", _) => (None, Some("night"), 2),
        _ => return None,
    };
    Some((Day { tomorrow, part }, used))
}

/// Minutes from `now` until that time.
fn wait(said: &Clock, day: Day, now: (u32, u32)) -> u32 {
    let Clock { hour, minute, before, .. } = *said;
    // "10 to midnight" is late on the same day.
    let earlier = |at: u32| if at < before { at + DAY - before } else { at - before };
    let am = earlier((hour % 12) * 60 + minute);
    let pm = earlier((hour % 12) * 60 + minute + DAY / 2);
    // The next time the clock shows it. A few seconds past counts as past.
    let until = |at: u32| match (at + DAY - now.0) % DAY {
        0 => DAY,
        n => n,
    };
    let tomorrow = day.tomorrow == Some(true);
    let at = match (said.half, day.part) {
        (Half::Full, _) => earlier(hour * 60 + minute),
        // "Tomorrow morning at 12" is noon.
        (Half::Unsaid, Some("morning")) if tomorrow && hour == 12 => pm,
        (Half::Am, _) | (Half::Unsaid, Some("morning")) => am,
        (Half::Pm, _) | (Half::Unsaid, Some("evening")) => pm,
        (Half::Unsaid, Some(_)) if (5..12).contains(&hour) => pm,
        (Half::Unsaid, Some(_)) => am,
        // Nobody means 3 at night without saying so.
        (Half::Unsaid, None) if tomorrow && (7..12).contains(&hour) => am,
        (Half::Unsaid, None) if tomorrow => pm,
        (Half::Unsaid, None) => return until(am).min(until(pm)),
    };
    if !tomorrow {
        return until(at);
    }
    // One o'clock tomorrow night is after the next midnight.
    let late = day.part == Some("night") && at < 5 * 60;
    at + if late { 2 * DAY } else { DAY } - now.0
}

/// "Tmrw" and "tomorow" as the day they are. Passed over, 8 o'clock was today.
fn in_full(word: &str) -> String {
    const TOMORROW: &[&str] = &[
        "tmrw",
        "tmr",
        "tmw",
        "tmrrw",
        "tmoro",
        "tmrow",
        "tomoz",
        "tomo",
        "tomorow",
        "tomorrrow",
        "tommorow",
        "tommorrow",
        "tomorro",
        "tommorro",
        "tomorrw",
        "tomrrow",
        "tomarrow",
        "2moro",
        "2morrow",
        "2mrw",
        "morrow",
    ];
    if TOMORROW.contains(&word) { "tomorrow" } else { word }.into()
}

/// What asks to be told something at a time. "Tell me" does, and "tell Sam" does not.
fn reminds(request: &str, read: &[String]) -> bool {
    read.iter().any(|word| word.starts_with("remind") || word == "alarm") || timer::calls(request)
}

/// A reminder with the time as the clock shows it: "half past three" as 3:30,
/// "quarter to five" as 4:45, and "at 745" as 7:45. `None` if it has none of these.
fn in_digits(request: &str) -> Option<String> {
    const HOURS: [&str; 12] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    const PAST: &[(&str, u32)] = &[("five", 5), ("ten", 10), ("quarter", 15), ("twenty", 20), ("half", 30)];
    let typed: Vec<&str> = request.split(' ').collect();
    let read: Vec<String> = typed.iter().map(|word| close_edge(open_edge(word)).to_lowercase()).collect();
    if request.starts_with('/') || !reminds(request, &read) {
        return None;
    }
    let word = |at: usize| read.get(at).map_or("", String::as_str);
    let hour = |at: usize| {
        let word = word(at);
        HOURS
            .iter()
            .position(|hour| *hour == word)
            .map(|at| at as u32 + 1)
            .or_else(|| word.parse().ok().filter(|hour| (1..=12).contains(hour)))
    };
    let is_unit = |at: usize| ["min", "sec", "hour", "hr"].iter().any(|unit| word(at).starts_with(unit));
    let led = |at: usize| at > 0 && ["at", "for", "by"].contains(&word(at - 1));
    let (mut out, mut at, mut found) = (Vec::new(), 0, false);
    while at < typed.len() {
        // "A quarter past 3".
        let from = at + usize::from(word(at) == "a" && word(at + 1) == "quarter");
        let minutes = PAST
            .iter()
            .find(|(name, _)| *name == word(from))
            .map(|(_, n)| *n)
            .or_else(|| word(from).parse().ok().filter(|n| (1..30).contains(n)));
        let time = match (minutes, word(from + 1), hour(from + 2)) {
            (Some(minute), "past", Some(hour)) => Some((hour, minute, from + 3)),
            // "10 to 5" in digits may be a span, and `phrase` reads it.
            (Some(minute), "to", Some(hour)) if minute < 30 && word(from).parse::<u32>().is_err() && (led(at) || minute == 15) => {
                Some((if hour == 1 { 12 } else { hour - 1 }, 60 - minute, from + 3))
            }
            // "At half 6" is half past six.
            (Some(30), _, _) if led(at) && hour(at + 1).is_some() && !is_unit(at + 2) => hour(at + 1).map(|hour| (hour, 30, at + 2)),
            _ => None,
        };
        // "At 6 30" and "at 745", and not "at 200 people".
        let time = time.or_else(|| {
            let two = |text: &str| (text.len() == 2).then(|| text.parse::<u32>().ok()).flatten().filter(|n| n % 5 == 0 && *n < 60);
            let (digits, ends) = (word(at), |at: usize| {
                at >= read.len() || ["to", "about", "that", "for", "and", "tomorrow", "tonight", "am", "pm", "in", "please"].contains(&word(at))
            });
            if !led(at) || digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            match digits.len() {
                1 | 2 => Some((digits.parse().ok().filter(|hour| *hour < 24)?, two(word(at + 1))?, at + 2)).filter(|(.., end)| ends(*end)),
                3 | 4 => {
                    let (hour, minute) = digits.split_at(digits.len() - 2);
                    Some((hour.parse().ok().filter(|hour| *hour < 24)?, two(minute)?, at + 1)).filter(|(.., end)| ends(*end))
                }
                _ => None,
            }
        });
        let time = time.or_else(|| {
            // "At five" and "at seven o'clock". In "at five people" it counts.
            let clear =
                at + 1 == read.len() || ["to", "about", "that", "o'clock", "oclock", "tomorrow", "tonight", "in", "am", "pm"].contains(&word(at + 1)) || typed[at].ends_with(',');
            let named = HOURS.contains(&word(at)) && led(at) && word(at - 1) != "for" && clear && word(at + 2) != "minutes";
            named.then(|| hour(at).map(|hour| (hour, 60, at + 1))).flatten()
        });
        match time {
            None if word(at) != "tomorrow" && in_full(word(at)) == "tomorrow" => {
                let last = typed[at];
                out.push(format!("tomorrow{}", &last[close_edge(last).len()..]));
                (at, found) = (at + 1, true);
            }
            Some((hour, minute, end)) => {
                let last = typed[end - 1];
                let mark = &last[close_edge(last).len()..];
                // 60 stands for a time that says no minutes.
                out.push(if minute == 60 { format!("{hour}{mark}") } else { format!("{hour}:{minute:02}{mark}") });
                (at, found) = (end, true);
            }
            None => {
                out.push(typed[at].into());
                at += 1;
            }
        }
    }
    found.then(|| out.join(" "))
}

/// What to say to a reminder that Makase cannot set or change as it was asked:
/// a part of the day and no time, more time for one that runs, or one of several.
pub fn cannot(request: &str) -> Option<String> {
    const TIMER: &[&str] = &["timer", "reminder", "alarm", "countdown"];
    const ENDS: &[&str] = &["scrap", "drop", "forget", "cancel", "remove", "delete", "clear", "stop", "take", "kill", "lose", "end"];
    // These say no name. "The last timer" and "the running one" may be the only one.
    const ANY: &[&str] = &[
        "the", "my", "this", "that", "a", "all", "every", "any", "each", "last", "running", "current", "whole", "stupid", "damn", "other", "set",
    ];
    const SMALL: &[&str] = &[
        "please", "pls", "can", "could", "you", "off", "away", "out", "now", "ok", "rid", "of", "get", "anymore", "for", "me",
    ];
    let read: Vec<String> = request
        .split_whitespace()
        .map(|word| in_full(&close_edge(open_edge(word)).to_lowercase().replace('\'', "")))
        .collect();
    let words: Vec<&str> = read.iter().map(String::as_str).collect();
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    let pair = |first: &[&str], then: &[&str]| words.windows(2).any(|pair| first.contains(&pair[0]) && then.contains(&pair[1]));
    let is_minutes = |word: &str| word.starts_with("min") || word.starts_with("hour") || word.starts_with("sec");
    let is_number = |word: &str| word.starts_with(|c: char| c.is_ascii_digit()) || ["a", "an", "one", "two", "five", "ten", "fifteen", "twenty", "few", "couple"].contains(&word);
    let told = words.iter().any(|word| word.starts_with("remind"));
    // "Remind me tomorrow morning to pay the rent". Which hour that is, only the user knows.
    if told
        && !has(ENDS)
        && !words.iter().any(|word| word.starts_with(|c: char| c.is_ascii_digit()))
        && !in_digits(request).is_some_and(|said| said.contains(|c: char| c.is_ascii_digit()))
        && !has(&["noon", "midday", "midnight", "if", "when", "every"])
    {
        let days = [
            ["tomorrow", "morning"],
            ["tomorrow", "evening"],
            ["tomorrow", "afternoon"],
            ["this", "evening"],
            ["this", "afternoon"],
            ["this", "morning"],
        ];
        let day = days.iter().find(|day| words.windows(2).any(|pair| pair == *day)).map(|day| day.join(" "));
        let day = day.or_else(|| {
            ["tonight", "tomorrow"]
                .iter()
                .find(|day| pair(&["me"], &[**day]) || words[0] == **day)
                .map(|day| day.to_string())
        });
        let waits = words
            .windows(3)
            .any(|all| all[0] == "in" && is_number(all[1]) && (is_minutes(all[2]) || all[2] == "of" || all[2] == "an"));
        if let Some(day) = day.filter(|_| !waits) {
            let hour = if day.ends_with("evening") {
                7
            } else if day.ends_with("afternoon") {
                3
            } else {
                9
            };
            return Some(format!("What time {day}? Type it with the time, such as: remind me {day} at {hour}"));
        }
    }
    // "Set two timers, 5 and 10 minutes" came out as one.
    let several = pair(&["two", "three", "2", "3", "both"], &["timers", "reminders", "alarms"]);
    // "5 min for the intro and 20 for the talk" says which is which.
    let named = words.windows(2).any(|pair| pair[0] == "for" && !is_number(pair[1]));
    if several && !named && ["set", "start", "make", "give", "add", "two", "three", "2", "3"].contains(&words[0]) {
        return Some("Makase sets them one by one. Type it like this: timer 5 minutes and timer 10 minutes".into());
    }
    if now().is_some_and(|now| lacks_its_time(request, now)) {
        return Some("Makase does not know when that is. Type it with the time, such as: remind me at 2:50".into());
    }
    // "Add 10 minutes to the timer", "give it 5 more minutes", "5 more min on the pizza".
    let more = words.windows(3).any(|all| is_number(all[0]) && all[1] == "more" && is_minutes(all[2])) && (has(&["on", "it"]) || has(TIMER));
    let added = has(&["add"]) && words.iter().any(|word| is_minutes(word)) && has(TIMER) && has(&["to"]);
    let another = has(TIMER) && words.windows(3).any(|all| all[0] == "another" && is_number(all[1]) && is_minutes(all[2])) && has(&["give"]);
    // "Make the timer 30 minutes". "Make a timer of 30 minutes" is a new one.
    let other_length = pair(&["make", "change", "set"], &["the", "that", "my"]) && !has(&["for", "called", "a", "to", "of"]) && {
        let at = words.iter().position(|word| TIMER.contains(word));
        at.is_some_and(|at| {
            at >= 2
                && words.get(at + 1).is_some_and(|word| is_number(word))
                && words.get(at + 2).is_some_and(|word| is_minutes(word))
                && ["make", "change"].contains(&words[at - 2])
        })
    };
    let longer = has(TIMER) && has(&["longer", "shorter"]) && !has(&["how"]);
    if (more || added || another || longer || other_length) && words.len() < 14 && !has(&["remind", "if", "when"]) {
        return Some("Makase cannot change a timer that runs. To set another one, type: timer 10 minutes".into());
    }
    // "Scrap the label reminder". The name stands right before the word.
    let at = words.iter().position(|word| TIMER.contains(word))?;
    let name = words[..at].iter().rev().take_while(|word| !ANY.contains(word) && !ENDS.contains(word)).count();
    let named = (1..4).contains(&name) && at > name && !has(&["set", "start", "add", "new", "if", "when"]);
    let points = pair(&["take"], &["that", "this"]) && name == 0 && has(&["off", "away"]);
    // "Forget the alarm for the bins".
    if ENDS.contains(&words[0]) && at < 3 && matches!(words[at + 1..], ["for" | "about", _, ..]) && words.len() < at + 6 && !has(&["now", "today", "me", "and"]) {
        return Some(guard::ONE_REMINDER.into());
    }
    let all_known = words[at + 1..].iter().all(|word| SMALL.contains(word) || ENDS.contains(word));
    ((named || points) && has(ENDS) && all_known && at < 9).then(|| guard::ONE_REMINDER.into())
}

/// "Remind me 10 minutes before the call". When the call is, only the user knows, and
/// the model would take the 10 minutes for the wait.
fn lacks_its_time(request: &str, now: (u32, u32)) -> bool {
    let request = timer::in_digits(request);
    let typed: Vec<&str> = request.split(' ').collect();
    let read: Vec<String> = typed.iter().map(|word| in_full(&close_edge(open_edge(word)).to_lowercase())).collect();
    read.iter().any(|word| word.starts_with("remind")) && ahead(&typed, &read).is_some() && timed(&request, now) == in_digits(&request).unwrap_or(request)
}

/// "And another for the potatoes, 20 minutes" in the words the model knows.
fn another(read: &[String]) -> Option<String> {
    let words: Vec<&str> = read.iter().map(String::as_str).collect();
    let words = words.strip_prefix(&["and"]).unwrap_or(&words);
    let rest = [
        &["another", "one"][..],
        &["another", "timer"],
        &["one", "more", "timer"],
        &["one", "more"],
        &["a", "second", "one"],
        &["another"],
    ]
    .iter()
    .find_map(|start| words.strip_prefix(*start))?;
    let rest = rest.strip_prefix(&["for"]).unwrap_or(rest);
    let at = rest
        .windows(2)
        .position(|pair| pair[0].bytes().all(|byte| byte.is_ascii_digit()) && (pair[1].starts_with("min") || pair[1].starts_with("hour")))?;
    // "1 hour and a half" is longer than the hour.
    if rest.get(at + 2) == Some(&"and") {
        return None;
    }
    let (number, unit) = (rest[at], rest[at + 1]);
    let about = [&rest[..at], rest[at + 2..].strip_prefix(&["for"]).unwrap_or(&rest[at + 2..])].concat();
    let about: Vec<&str> = about.into_iter().filter(|word| !["the", "in", "a"].contains(word) && !word.is_empty()).collect();
    let unit = if unit.starts_with("hour") { "hours" } else { "minutes" };
    match about.len() {
        0 => Some(format!("remind me in {number} {unit}")),
        1..=3 => Some(format!("remind me in {number} {unit} about the {}", about.join(" "))),
        _ => None,
    }
}

/// What stands behind a length of time that is taken off: "ten minutes before".
pub const AHEAD: &[&str] = &["before", "early", "earlier", "beforehand", "ahead", "prior"];

/// "The dentist is at 3, remind me half an hour before": the minutes to take off,
/// and the request without them. `None` for anything else.
fn ahead(typed: &[&str], read: &[String]) -> Option<(u32, String)> {
    let word = |at: usize| read.get(at).map_or("", String::as_str);
    let at = (1..read.len()).find(|at| AHEAD.contains(&word(*at)))?;
    let unit = match word(at - 1) {
        one if one.starts_with("min") => 1,
        one if one.starts_with("hour") => 60,
        _ => return None,
    };
    let from = at.checked_sub(2)?;
    let (from, minutes) = match (from.checked_sub(1).map_or("", word), word(from)) {
        ("half", "an" | "a") => (from - 1, 30),
        // "A quarter of an hour".
        ("of", "an") if from > 1 && word(from - 2) == "quarter" => (from - 2 - usize::from(from > 2 && word(from - 3) == "a"), 15),
        (_, "half") => (from, 30),
        (_, "a" | "an") => (from, unit),
        (_, count) => {
            let count: u32 = crate::slot::number_word(count).unwrap_or(count).parse().ok()?;
            (from, count.checked_mul(unit)?)
        }
    };
    // "Tell me in 10 minutes" says when, and "10 minutes before the train at 6"
    // what it is for.
    let rest = at + 1 + usize::from(["that", "it", "then"].contains(&word(at + 1)));
    let about: &[&str] = if rest == at + 1 && ["the", "my", "a", "our"].contains(&word(rest)) {
        &["about"]
    } else {
        &[]
    };
    let is_end = typed[at].ends_with([',', '.', ';', '!']);
    let whole = rest >= read.len() || is_end || !about.is_empty() || ["to", "that", "about"].contains(&word(rest));
    (whole && minutes > 0).then(|| (minutes, [&typed[..from], about, &typed[rest.min(typed.len())..]].concat().join(" ")))
}

/// `request` with each time of day in it as minutes from `now`. A request that
/// is not for a reminder, or that says "in 20 minutes" already, stays as it is.
pub fn as_minutes(request: &str, now: (u32, u32)) -> String {
    let timed = timed(request, now);
    text_behind(&timed).unwrap_or(timed)
}

/// "I have to leave in 20 minutes, remind me" and "remind me in 45 minutes, the glue
/// is dry" as "remind me in 20 minutes that i have to leave". The model loses a text
/// that stands anywhere else.
fn text_behind(timed: &str) -> Option<String> {
    const LEADS: &[&str] = &["can", "could", "would", "will", "you", "please", "pls", "so", "and", "then", "also", "just"];
    const WHO: &[&str] = &["the", "my", "our", "i", "im", "ive", "we", "its", "it", "he", "she", "they"];
    let typed: Vec<&str> = timed.split(' ').collect();
    let read: Vec<String> = typed.iter().map(|word| close_edge(open_edge(word)).to_lowercase().replace('\'', "")).collect();
    let word = |at: usize| read.get(at).map_or("", String::as_str);
    let mut all = (0..typed.len()).filter(|at| word(*at) == "in" && word(at + 1).parse::<u32>().is_ok() && word(at + 2).starts_with("minute"));
    let at = all.next().filter(|_| all.next().is_none())?;
    let call = (0..typed.len()).find(|at| word(*at) == "remind" && word(at + 1) == "me")?;
    // The model reads "in 1364 minutes remind me of the meeting" as no time at all.
    if at == 0 && call == 3 && word(1).len() > 3 && typed.len() > 5 {
        return Some(format!("remind me in {} minutes {}", word(1), typed[5..].join(" ")));
    }
    let time = format!("remind me in {} minutes", word(at + 1));
    if call + 2 == at && call == 0 && typed[at + 2].ends_with(',') {
        let text = &typed[at + 3..];
        return (text.len() > 2 && WHO.contains(&word(at + 3)) && !text.iter().any(|word| word.ends_with([',', '.', ';']))).then(|| format!("{time} that {}", text.join(" ")));
    }
    // What stands behind "remind me" is the text already.
    let is_last = (call + 2..typed.len()).all(|at| ["please", "pls", "then", "thanks", "ok"].contains(&word(at)));
    let comma = (at + 2..call).rev().find(|at| typed[*at].ends_with([',', '.', ';']))?;
    if !is_last || !(comma + 1..call).all(|at| LEADS.contains(&word(at))) {
        return None;
    }
    let text = if at > 0 { &typed[..at] } else { &typed[at + 3..=comma] };
    let text = close_edge(&text.join(" ")).to_string();
    // "The dentist is at 3" leaves the name of a thing.
    let (link, text) = text.strip_suffix(" is").map_or(("that", text.as_str()), |thing| ("about", thing));
    (text.contains(' ') && !text.contains([',', '.', ';'])).then(|| format!("{time} {link} {text}"))
}

/// The same with the words where they stand.
fn timed(request: &str, now: (u32, u32)) -> String {
    const DAYS: &[&str] = &[
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
        "mondays",
        "tuesdays",
        "wednesdays",
        "thursdays",
        "fridays",
        "saturdays",
        "sundays",
        "week",
        "month",
        "weekend",
        "weekday",
        "weekdays",
    ];
    let digits = in_digits(request);
    let request = digits.as_deref().unwrap_or(request);
    let typed: Vec<&str> = request.split(' ').collect();
    let read: Vec<String> = typed
        .iter()
        .map(|word| in_full(&close_edge(open_edge(word)).trim_end_matches('?').to_lowercase()))
        .collect();
    let word = |at: usize| read.get(at).map_or("", String::as_str);
    if let Some(again) = another(&read) {
        return again;
    }
    if !reminds(request, &read) || request.starts_with('/') {
        return request.to_string();
    }
    if let Some((less, short)) = ahead(&typed, &read) {
        let out = timed(&short, now);
        let words: Vec<&str> = out.split(' ').collect();
        let at = (0..words.len().saturating_sub(2)).find(|at| words[*at] == "in" && words[at + 2].starts_with("minute"));
        // Without a time of day there is nothing to take it off.
        let left = at
            .filter(|_| out != short)
            .and_then(|at| Some((at, words[at + 1].parse::<u32>().ok()?.checked_sub(less).filter(|left| *left > 0)?)));
        return left.map_or_else(
            || request.to_string(),
            |(at, left)| [&words[..=at], &[left.to_string().as_str()], &words[at + 2..]].concat().join(" "),
        );
    }
    let unit = |word: &str| ["min", "sec", "hour", "hr"].iter().any(|unit| word.starts_with(unit));
    let number = |word: &str| word.starts_with(|c: char| c.is_ascii_digit()) || ["a", "an", "one", "two", "five", "ten", "half"].contains(&word);
    // "in 5" is five minutes, and "in two hours" says so.
    let digit = |word: &str| word.starts_with(|c: char| c.is_ascii_digit());
    let says_how_long = (0..read.len()).any(|at| match word(at) {
        "in" if digit(word(at + 1)) => true,
        "in" | "after" => number(word(at + 1)) && (at + 2..at + 5).any(|at| unit(word(at))),
        _ => false,
    });
    // Which Monday, and every day, are more than a reminder can hold.
    let another_day =
        (1..read.len()).any(|at| DAYS.contains(&word(at)) && ["on", "next", "this", "every"].contains(&word(at - 1))) || read.iter().any(|word| word == "every" || word == "daily");
    if says_how_long || another_day {
        return request.to_string();
    }

    let mut out: Vec<String> = Vec::new();
    // "Remind me tomorrow to call Sam at 9" has the day in front, away from
    // the time.
    let mut day = Day::default();
    let mut day_words = 0..0;
    // "Remind me at 10 that the meeting starts at 11" is for 10, and the rest is
    // what it says.
    let (mut is_set, mut is_told) = (false, false);
    let mut found = false;
    let mut at = 0;
    while at < typed.len() {
        is_told = is_set && (is_told || ["to", "that", "about"].contains(&word(at)));
        // "And at 6 to eat" is for a second one. So is ", at 6 to eat".
        if at > 0 && (["and", "then"].contains(&word(at - 1)) || typed[at - 1].ends_with(',') && ["at", "in"].contains(&word(at))) {
            (is_set, is_told) = (false, false);
        }
        if is_told {
            out.push(typed[at].into());
            at += 1;
            continue;
        }
        // "Tomorrow to buy milk and at 5pm to leave" says no day for the 5pm.
        let anew = !day_words.is_empty() && at > 0 && ["and", "then"].contains(&word(at - 1));
        // "Remind me at 10:45 that the meeting starts at 11" has one time. The other
        // one is what the reminder says, unless it starts a part of its own.
        let is_said = found && !(at > 0 && (["and", "then"].contains(&word(at - 1)) || typed[at - 1].ends_with(',') || word(at - 1).starts_with("remind")));
        let is_said = is_said && day == Day::default() && !(at > 1 && word(at - 1) == "me");
        match phrase(&read, &typed, at, if anew { Day::default() } else { day }, now).filter(|_| !is_said) {
            Some((end, minutes, held)) => {
                if held {
                    out.drain(day_words);
                }
                (day, day_words) = (Day::default(), 0..0);
                let last = typed[end - 1];
                let mark = if last.ends_with(',') { "," } else { "" };
                let unit = if minutes == 1 { "minute" } else { "minutes" };
                (is_set, is_told) = (true, false);
                out.extend(["in".into(), minutes.to_string(), format!("{unit}{mark}")]);
                (at, found) = (end, true);
            }
            None => {
                // "A reminder for tomorrow", and not "a table for tomorrow".
                let after = |last: &str| at > 1 && word(at - 1) == last && word(at - 2).starts_with("remind");
                let leads = at == 0 || typed[at - 1].ends_with(',') || word(at - 1).starts_with("remind") || ["and", "then"].contains(&word(at - 1)) || after("me") || after("for");
                // "Tomorrow is a holiday" is the message and not when to ring.
                let goes_on = |next: &str| ["to", "about", "that", "for"].contains(&next) || next.starts_with("remind");
                let used = match day_in(&read, at).filter(|(_, used)| leads && goes_on(word(at + used))) {
                    Some((said, used)) => {
                        day = said;
                        day_words = out.len() - usize::from(after("for"))..out.len() + used;
                        used
                    }
                    None => 1,
                };
                out.extend(typed[at..at + used].iter().map(|word| word.to_string()));
                at += used;
            }
        }
    }
    // "Wake me up in 9 minutes" went into the text as "me up".
    let out = out.join(" ");
    if !found {
        return out;
    }
    [
        ("wake me up ", "remind me "),
        ("Wake me up ", "Remind me "),
        ("wake me ", "remind me "),
        ("Wake me ", "Remind me "),
    ]
    .iter()
    .find(|(from, _)| out.contains(from))
    .map_or(out.clone(), |(from, to)| out.replacen(from, to, 1))
}

/// A time as it is said, and what comes with it.
struct Clock {
    hour: u32,
    minute: u32,
    half: Half,
    /// It can only be a time, and not a number of something.
    sure: bool,
    /// Minutes to take off, as in "10 to 5".
    before: u32,
    day: Day,
    /// The word behind it.
    end: usize,
}

/// `5`, `5 pm` or `5 tomorrow evening`, at word `at`. `day` stood in front.
fn clock(read: &[String], at: usize, mut day: Day) -> Option<Clock> {
    let word = |at: usize| read.get(at).map_or("", String::as_str);
    let (hour, minute, mut half, mut sure) = time_in(word(at).trim_start_matches('@'))?;
    let mut at = at + 1;
    // "A reminder for 20 minutes" is no reminder for 20:00.
    if half != Half::Am && half != Half::Pm && ["min", "sec", "hour", "hr"].iter().any(|unit| word(at).starts_with(unit)) {
        return None;
    }
    match word(at) {
        "am" | "a.m" if half == Half::Unsaid => (half, sure, at) = (Half::Am, true, at + 1),
        "pm" | "p.m" if half == Half::Unsaid => (half, sure, at) = (Half::Pm, true, at + 1),
        "o'clock" | "oclock" => (sure, at) = (true, at + 1),
        _ => {}
    }
    // "at 5 in the morning" ends there.
    while let Some((both, used)) = day_in(read, at).and_then(|(more, used)| Some((day.and(more)?, used))) {
        (day, sure, at) = (both, true, at + used);
    }
    Some(Clock {
        hour,
        minute,
        half,
        sure,
        before: 0,
        day,
        end: at,
    })
}

/// A time of day that starts at word `start`, with the day beside it: where
/// it ends, how many minutes away it is, and whether `day`, which was said
/// before, is a part of it.
fn phrase(read: &[String], typed: &[&str], start: usize, day: Day, now: (u32, u32)) -> Option<(usize, u32, bool)> {
    let word = |at: usize| read.get(at).map_or("", String::as_str);
    // "today at 5", "tonight at 8", "tomorrow at noon"
    let (beside, mut at) = day_in(read, start).map_or((Day::default(), start), |(beside, used)| (beside, start + used));
    // "for 6pm" is a time and "for 6" may be six people.
    let clear = |word: &str| time_in(word).is_some_and(|(.., sure)| sure);
    let led = ["at", "@", "by"].contains(&word(at)) || word(at) == "for" && clear(word(at + 1));
    at += usize::from(led);
    // "@5pm"
    let glued = typed.get(at).is_some_and(|word| word.starts_with('@') && word.len() > 1);
    let bare = word(at).trim_start_matches('@');
    let named = matches!(bare, "noon" | "midday" | "midnight");
    // "look at 5 photos" is not a time, and "the 3pm call" says which call.
    let ends = |at: usize| at >= read.len() || typed[at - 1].ends_with([',', '.', ';', '!']) || ["to", "about", "that", "for", "and", "remind"].contains(&word(at));
    // "At 10 to 5 to leave", but not "at 10 to 5 people", and "8 to 9" is an hour.
    let minutes_to = bare.parse().ok().filter(|n| (led || glued) && [5, 10, 15, 20, 25].contains(n) && word(at + 1) == "to");
    let to = minutes_to
        .and_then(|before| {
            Some(Clock {
                before,
                ..clock(read, at + 2, beside)?
            })
        })
        .filter(|to| to.sure || ends(to.end));
    let said = to.or_else(|| clock(read, at, beside))?;
    let ends = ends(said.end);
    let dated = said.day != Day::default();
    let is_when =
        led || glued || start > 0 && word(start - 1).starts_with("remind") || start > 1 && word(start - 2).starts_with("remind") && word(start - 1) == "me" || start == 0 || dated;
    if !is_when || !(said.sure || ends) || (named && !led && !dated && !ends) || !(ends || led || glued || dated || said.sure && start > 1 && word(start - 2).starts_with("remind"))
    {
        return None;
    }
    // "Tonight" says nothing of "9am tomorrow".
    let mut both = said.day.and(day).filter(|_| day != Day::default());
    // "Tomorrow to go for my morning run at 6". Only a message between the two
    // can say so. After "tomorrow at 6" it is about something else.
    if let Some(both) = both.as_mut().filter(|both| both.part.is_none()) {
        let early = |word: &String| ["morning", "breakfast", "sunrise", "wake"].contains(&word.as_str());
        both.part = read[..start].iter().rev().take_while(|word| *word != "tomorrow").any(early).then_some("morning");
    }
    // Who sets an alarm for tomorrow wants to get up.
    let mut said = said;
    if said.day.tomorrow == Some(true) && said.day.part.is_none() && (4..12).contains(&said.hour) && read.iter().any(|word| word == "alarm" || word == "wake") {
        said.day.part = Some("morning");
    }
    let minutes = wait(&said, both.unwrap_or(said.day), now);
    // Half a minute and more counts as past, so the wait is not too long.
    let minutes = if now.1 >= 30 && minutes > 1 { minutes - 1 } else { minutes };
    Some((said.end, minutes, both.is_some()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 14:46, a few seconds in.
    const NOW: (u32, u32) = (14 * 60 + 46, 5);

    fn at(text: &str) -> String {
        as_minutes(text, NOW)
    }

    #[test]
    fn a_time_of_day_becomes_a_wait() {
        for (typed, wanted) in [
            ("remind me at 20:15 to call mom", "remind me in 329 minutes to call mom"),
            ("remind me at 5pm to leave", "remind me in 134 minutes to leave"),
            ("Remind me at 5 PM to leave", "Remind me in 134 minutes to leave"),
            ("remind me to call Sam at 8:15 pm", "remind me to call Sam in 329 minutes"),
            ("remind me to stretch at 3", "remind me to stretch in 14 minutes"),
            ("remind me at 5 o'clock to leave", "remind me in 134 minutes to leave"),
            ("remind me @5pm to leave", "remind me in 134 minutes to leave"),
            ("remind me 5pm to leave", "remind me in 134 minutes to leave"),
            ("at 5pm remind me to leave", "in 134 minutes remind me to leave"),
            ("at 5 remind me to leave", "in 134 minutes remind me to leave"),
            ("remind me at 5 p.m. to leave", "remind me in 134 minutes to leave"),
            ("set a reminder at midnight to sleep", "set a reminder in 554 minutes to sleep"),
            ("set a reminder for 6pm", "set a reminder in 194 minutes"),
            ("remind me at noon to eat", "remind me in 1274 minutes to eat"),
            // 2 is next at 2 in the morning, and 14:46 has only just been.
            ("remind me at 2 to sleep", "remind me in 674 minutes to sleep"),
            ("remind me at 14:46 to sleep", "remind me in 1440 minutes to sleep"),
            ("remind me at 14:47 to look", "remind me in 1 minute to look"),
            ("remind me at 08:15 to get up", "remind me in 1049 minutes to get up"),
            ("remind me at 8:15 to get up", "remind me in 329 minutes to get up"),
            ("remind me tonight at 8 to call", "remind me in 314 minutes to call"),
            ("remind me at 8 tonight to call", "remind me in 314 minutes to call"),
            ("remind me at 12 tonight to sleep", "remind me in 554 minutes to sleep"),
            ("remind me at 7 in the morning to run", "remind me in 974 minutes to run"),
            ("remind me tomorrow at 9 to run", "remind me in 1094 minutes to run"),
            ("remind me tmrw at 9 to run", "remind me in 1094 minutes to run"),
            ("remind me tomorow at 9am to run", "remind me in 1094 minutes to run"),
            ("remind me at 9am tomorrow to run", "remind me in 1094 minutes to run"),
            ("remind me tomorrow at 1pm to eat", "remind me in 1334 minutes to eat"),
            // More than a day, which the planner refuses with the range.
            ("remind me tomorrow at 5pm to eat", "remind me in 1574 minutes to eat"),
            ("remind me at 5pm to leave and at 6pm to eat", "remind me in 134 minutes to leave and in 194 minutes to eat"),
            ("remind me at 5pm about the 6pm call", "remind me in 134 minutes about the 6pm call"),
            ("remind me at 5pm that it starts at 6", "remind me in 134 minutes that it starts at 6"),
            ("tomorrow at 10 remind me of the meeting", "remind me in 1154 minutes of the meeting"),
            ("remind me at 5pm, to leave", "remind me in 134 minutes, to leave"),
            // The half of the day that is said goes before the rule for tomorrow.
            ("remind me tomorrow morning at 6 to run", "remind me in 914 minutes to run"),
            ("remind me at 6 tomorrow morning to run", "remind me in 914 minutes to run"),
            ("remind me tomorrow at 6 in the morning to run", "remind me in 914 minutes to run"),
            ("remind me tomorrow at 6 to run", "remind me in 1634 minutes to run"),
            ("remind me tomorrow evening at 8 to call", "remind me in 1754 minutes to call"),
            ("remind me at 8 tomorrow evening to call", "remind me in 1754 minutes to call"),
            ("remind me tomorrow afternoon at 2 to call", "remind me in 1394 minutes to call"),
            ("remind me tomorrow afternoon at 12:30 to call", "remind me in 1304 minutes to call"),
            ("remind me tomorrow evening at 8am to call", "remind me in 1034 minutes to call"),
            ("remind me tomorrow night at 9 to call", "remind me in 1814 minutes to call"),
            ("remind me tomorrow morning at 12 to eat", "remind me in 1274 minutes to eat"),
            ("remind me tomorrow night at 1 to sleep", "remind me in 2054 minutes to sleep"),
            ("remind me this evening at 8 to call", "remind me in 314 minutes to call"),
            // The day may stand away from the time.
            ("remind me tomorrow to call sam at 9", "remind me to call sam in 1094 minutes"),
            ("tomorrow, remind me to call sam at 9", "remind me to call sam in 1094 minutes"),
            // The message says which 6 it is.
            ("remind me tomorrow to go for my morning run at 6", "remind me to go for my morning run in 914 minutes"),
            ("remind me tomorrow to wake up at 6", "remind me to wake up in 914 minutes"),
            ("remind me tomorrow to go for my morning run at 6pm", "remind me to go for my morning run in 1634 minutes"),
            ("remind me tomorrow to go for my run at 6 in the evening", "remind me to go for my run in 1634 minutes"),
            ("remind me tomorrow morning to run at 6", "remind me to run in 914 minutes"),
            ("remind me tonight to call sam at 9", "remind me to call sam in 374 minutes"),
            ("remind me in the morning to call sam at 9", "remind me to call sam in 1094 minutes"),
            ("remind me today to call sam at 9", "remind me to call sam in 374 minutes"),
            (
                "remind me at 5pm to leave and tomorrow to call sam at 9",
                "remind me in 134 minutes to leave and to call sam in 1094 minutes",
            ),
            ("remind me tonight to call sam at 9am tomorrow", "remind me tonight to call sam in 1094 minutes"),
            // In the message it says what the reminder is about.
            ("remind me at 9 to call sam tomorrow", "remind me in 374 minutes to call sam tomorrow"),
            ("remind me at 10 to 5 to leave", "remind me in 124 minutes to leave"),
            ("remind me at 5 to 6 to leave", "remind me in 189 minutes to leave"),
            ("remind me at 10 to 5pm to leave", "remind me in 124 minutes to leave"),
            ("remind me to leave at 10 to 5", "remind me to leave in 124 minutes"),
            ("remind me at 20 to 1 to eat", "remind me in 594 minutes to eat"),
            ("remind me at 10 to noon to eat", "remind me in 1264 minutes to eat"),
            ("remind me at 10 to midnight to sleep", "remind me in 544 minutes to sleep"),
            ("remind me tomorrow at 10 to 8 to run", "remind me in 1024 minutes to run"),
            ("remind me at 10 to 5 tomorrow morning to fly", "remind me in 844 minutes to fly"),
            ("remind me at 10 to 5 people a letter", "remind me in 434 minutes to 5 people a letter"),
            ("remind me at 10 to leave", "remind me in 434 minutes to leave"),
            ("remind me at 10 to 5pm call sam", "remind me in 124 minutes call sam"),
            // An hour that starts at 8.
            ("remind me at 8 to 9 to rest", "remind me in 314 minutes to 9 to rest"),
            ("remind me at 7 to 8pm to stretch", "remind me in 254 minutes to 8pm to stretch"),
            ("set a reminder for tomorrow to call sam at 9", "set a reminder to call sam in 1094 minutes"),
            (
                "remind me to book a table for tomorrow with sam at 5pm",
                "remind me to book a table for tomorrow with sam in 134 minutes",
            ),
            // Here the day is what the reminder says.
            ("remind me today is garbage day at 5pm", "remind me today is garbage day in 134 minutes"),
            ("remind me tonight is the big game at 8pm", "remind me tonight is the big game in 314 minutes"),
            ("remind me tomorrow is a holiday at 6pm", "remind me tomorrow is a holiday in 194 minutes"),
            ("remind me tomorrow we leave early at 9pm", "remind me tomorrow we leave early in 374 minutes"),
            ("remind me tomorrow i have a flight at 9", "remind me tomorrow i have a flight in 374 minutes"),
            ("remind me tomorrow the shop closes at 9", "remind me tomorrow the shop closes in 374 minutes"),
            (
                "remind me to ask bob to visit me tomorrow to eat at 9",
                "remind me to ask bob to visit me tomorrow to eat in 374 minutes",
            ),
            // The day is for the first time and not for a time in the message.
            (
                "remind me tomorrow at 9 to buy tickets for the show at 8pm",
                "remind me in 1094 minutes to buy tickets for the show at 8pm",
            ),
            // From 10 on, for as long as it takes.
            ("remind me tomorrow 10 to 5 to water the plants", "remind me in 1154 minutes to 5 to water the plants"),
            (
                "remind me tomorrow to buy milk and at 5pm to leave",
                "remind me tomorrow to buy milk and in 134 minutes to leave",
            ),
        ] {
            assert_eq!(at(typed), wanted, "{typed}");
        }
        // What is taken off for "ten minutes before".
        for (typed, minutes) in [
            ("the dentist is at 5pm, remind me half an hour before", "remind me in 104 minutes about the dentist"),
            ("my train goes at 5pm, remind me a quarter of an hour before", "remind me in 119 minutes that my train goes"),
            ("remind me 10 minutes before the train at 5pm", "remind me about the train in 124 minutes"),
            ("i have to go at 5pm, remind me ten minutes early", "remind me in 124 minutes that i have to go"),
            ("the film is at 5pm, remind me an hour before that", "remind me in 74 minutes about the film"),
            (
                "i have to take my pills at 5pm and i always forget, can you remind me",
                "remind me in 134 minutes that i have to take my pills",
            ),
            ("in 45 minutes the glue is dry, remind me please", "remind me in 45 minutes that the glue is dry"),
            ("remind me in 45 minutes, the glue is dry by then", "remind me in 45 minutes that the glue is dry by then"),
            ("remind me in 45 minutes, please", "remind me in 45 minutes, please"),
        ] {
            assert_eq!(as_minutes(typed, (14 * 60 + 46, 0)), minutes);
        }
        // The seconds that have gone by come off.
        assert_eq!(as_minutes("remind me at 5pm to go", (14 * 60 + 46, 45)), "remind me in 133 minutes to go");
        assert_eq!(as_minutes("remind me at 14:47 to go", (14 * 60 + 46, 45)), "remind me in 1 minute to go");
    }

    #[test]
    fn a_time_in_words_is_read_as_the_clock_shows_it() {
        for (typed, wanted) in [
            ("remind me at half past 5 to leave", "remind me in 164 minutes to leave"),
            (
                "could you wake me at half past three for my programme",
                "could you remind me in 44 minutes for my programme",
            ),
            ("remind me at quarter to five to pick up the kids", "remind me in 119 minutes to pick up the kids"),
            ("tell me at a quarter to 4 that i have to leave", "tell me in 59 minutes that i have to leave"),
            ("remind me at ten past six to eat", "remind me in 204 minutes to eat"),
            ("remind me at half 6 about parents evening", "remind me in 224 minutes about parents evening"),
            ("remind me at 15:45 that the meeting starts at 4", "remind me in 59 minutes that the meeting starts at 4"),
            ("set an alarm for 745", "set an alarm in 299 minutes"),
            ("alarm at 6 30 tomorrow", "alarm in 944 minutes"),
            ("remind me 5:45 school run", "remind me in 179 minutes school run"),
            ("remind me at four o'clock that the plumber is coming", "remind me in 74 minutes that the plumber is coming"),
            ("and another for the potatoes, 20 minutes", "remind me in 20 minutes about the potatoes"),
            ("one more timer, 2 hours", "remind me in 2 hours"),
            ("remind me tmrw at 8 to bring my shoes", "remind me in 1034 minutes to bring my shoes"),
        ] {
            assert_eq!(at(typed), wanted, "{typed}");
        }
        for typed in [
            "remind me in half an hour to eat",
            "an alarm in 10 minutes",
            "tell me the time",
            "another window",
            "remind me to call 745 people",
            "another terminal for 2 hours of work and play",
        ] {
            assert_eq!(at(typed), typed);
        }
    }

    #[test]
    fn what_a_reminder_cannot_do_is_said() {
        for (request, start) in [
            ("remind me tomorrow morning to pay the rent", "What time tomorrow morning?"),
            ("remind me tonight to call mum", "What time tonight?"),
            ("add 10 minutes to the timer", "Makase cannot change"),
            ("give it 5 more minutes", "Makase cannot change"),
            ("make the timer 10 minutes longer", "Makase cannot change"),
            ("remind me 10 minutes before the call", "Makase does not know when that is"),
            ("remind me an hour before the match", "Makase does not know when that is"),
            ("set two timers, 5 and 10 minutes", "Makase sets them one by one"),
            ("scrap the label reminder", "Makase cannot change or take away"),
            ("the dentist reminder take away", "Makase cannot change or take away"),
            ("dentist is done, take that reminder off", "Makase cannot change or take away"),
            ("forget the egg timer", "Makase cannot change or take away"),
            ("forget the alarm for the bins", "Makase cannot change or take away"),
            ("give the timer another 5 minutes", "Makase cannot change"),
            ("actually make the timer 30 minutes", "Makase cannot change"),
        ] {
            assert!(cannot(request).is_some_and(|said| said.starts_with(start)), "{request}: {:?}", cannot(request));
        }
        for request in [
            "remind me tomorrow morning at 9 to run",
            "remind me in 20 minutes to call mum tonight",
            "remind me in half an hour to cancel the dentist",
            "remind me in 10 minutes to stop the timer",
            "cancel the timer",
            "cancel all my reminders",
            "stop the last timer",
            "get rid of the alarm",
            "set a pizza timer for 10 minutes",
            "remind me at half past five tomorrow to leave",
            "how much longer does the timer run",
        ] {
            assert_eq!(cannot(request), None, "{request}");
        }
    }

    #[test]
    fn a_reminder_ahead_of_something_needs_its_time() {
        for (request, lacks) in [
            ("remind me 10 minutes before the call", true),
            ("remind me five minutes early about the 3pm call", true),
            // It is 14:46, and that is too late.
            ("the call is at 14:50, remind me 10 minutes before", true),
            ("remind me 10 minutes before the call at 5", false),
            ("the call is at 5, remind me 10 minutes before", false),
            ("remind me in 10 minutes to leave", false),
            ("remind me at 5 to eat before the film", false),
        ] {
            assert_eq!(lacks_its_time(request, NOW), lacks, "{request}");
        }
    }

    #[test]
    fn everything_else_stays_as_typed() {
        for typed in [
            "remind me in 20 minutes that the meeting is at 3pm",
            "remind me in 1 hour to be at gate 5 at 6",
            "remind me in 5 to eat at 6pm",
            "remind me to look at 5 photos",
            "remind me on monday at 5pm to leave",
            "remind me every day at 5pm to leave",
            "remind me about the 3pm call",
            "remind me tomorrow to call sam",
            "remind me tomorrow to look at 5 photos",
            "remind me to book a table for 6",
            "set a reminder for 20 minutes",
            "a reminder for 15 minutes please",
            "remind me to leave",
            "remind me at 25:00 to leave",
            "remind me at 13pm to leave",
            "turn on the night light at 8pm",
            "volume 40",
            "show my reminders",
        ] {
            assert_eq!(at(typed), typed);
        }
    }

    #[test]
    fn the_machine_knows_what_time_it_is() {
        let (minutes, second) = now().unwrap();
        assert!(minutes < DAY && second <= 60);
        // `date` reads the same clock.
        let out = std::process::Command::new("date").arg("+%H %M").output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        let (h, m) = text.trim().split_once(' ').unwrap();
        let theirs = h.parse::<u32>().unwrap() * 60 + m.parse::<u32>().unwrap();
        assert!((theirs + DAY - minutes) % DAY <= 1, "{theirs} {minutes}");
    }
}

//! "Remind me at 20:15" as a number of minutes from now.
//!
//! A reminder in Omarchy takes minutes and no time of day, and that is all the
//! model was taught. So a time in a reminder is written as "in 40 minutes"
//! before anything else reads the request. The plan shows the wait, which
//! tells the user which 8 o'clock was understood.

use crate::hints::{close_edge, open_edge};

const DAY: u32 = 24 * 60;

/// The time of day in minutes since midnight, and the second.
pub fn now() -> Option<(u32, u32)> {
    let tm = local(crate::journal::now())?;
    // SAFETY: a `u64` array holds twice as many `i32`, all of them set.
    let fields = unsafe { std::slice::from_raw_parts(tm.as_ptr().cast::<i32>(), 3) };
    let [second, minute, hour] = [fields[0], fields[1], fields[2]].map(|n| n.unsigned_abs());
    (hour < 24 && minute < 60).then_some((hour * 60 + minute, second))
}

/// `struct tm` for a unix time, in the time zone of this computer. It starts with
/// the second, the minute and the hour, as three 32-bit numbers. Six more follow,
/// and then the seconds that the zone is ahead of Greenwich, as the sixth `u64`.
fn local(unix: u64) -> Option<[u64; 16]> {
    extern "C" {
        fn localtime_r(time: *const i64, tm: *mut u64) -> *mut u64;
    }
    // It takes less than half of this room.
    let mut tm = [0u64; 16];
    let seconds = unix as i64;
    // SAFETY: both pointers are valid for the call, and `tm` is larger than
    // the struct and aligned for it. `time_t` has 64 bits on every platform
    // Makase is built for.
    (!unsafe { localtime_r(&seconds, tm.as_mut_ptr()) }.is_null()).then_some(tm)
}

/// How many seconds the clocks here are ahead of Greenwich at a unix time.
pub fn ahead(unix: u64) -> i64 {
    local(unix).map_or(0, |tm| tm[5] as i64)
}

/// What the clock here shows at a unix time, in seconds since 1970 began here.
pub fn wall(unix: u64) -> Option<i64> {
    local(unix).map(|tm| unix as i64 + tm[5] as i64)
}

/// How many seconds the clocks here go forward between two unix times. That is an
/// hour in the night when summer time starts, and an hour less when it ends.
pub fn moved(from: u64, to: u64) -> i64 {
    ahead(to) - ahead(from)
}

/// The unix time at which the clocks here show so many minutes more than at `from`.
pub fn later(from: u64, minutes: u32) -> u64 {
    later_by(&ahead, from, minutes)
}

fn later_by(ahead: &dyn Fn(u64) -> i64, from: u64, minutes: u32) -> u64 {
    let at = from + u64::from(minutes) * 60;
    let right = at.saturating_add_signed(ahead(from) - ahead(at));
    // In the night when the clocks go forward there is no half past two.
    if ahead(right) == ahead(at) {
        right
    } else {
        at
    }
}

/// A word as the rest of this file reads it: in small letters, and with the short and
/// the wrong ways to write "tomorrow" as that.
pub fn plain(word: &str) -> String {
    let small = word.to_lowercase();
    if is_tomorrow(&small) {
        return "tomorrow".into();
    }
    small
}

pub fn is_tomorrow(word: &str) -> bool {
    const TOMORROW: &[&str] = &[
        "tmrw",
        "tmr",
        "tmrrw",
        "tmw",
        "tomo",
        "tomoz",
        "2moro",
        "2morrow",
        "tomorow",
        "tommorow",
        "tommorrow",
        "tomorro",
        "tommorro",
        "tomorrrow",
        "tomorroww",
    ];
    word.starts_with(['t', '2']) && (word == "tomorrow" || TOMORROW.contains(&word))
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
    // "23h" and "15h30" are times. "1h30" may be how long.
    if let Some((hour, minute)) = word.split_once('h').filter(|(hour, _)| hour.len() == 2) {
        let minute = if minute.is_empty() { "00" } else { minute };
        return time_in(&format!("{hour}:{minute}")).filter(|(hour, ..)| *hour > 12);
    }
    let (digits, half) = [("a.m", Half::Am), ("p.m", Half::Pm), ("am", Half::Am), ("pm", Half::Pm)]
        .iter()
        .find_map(|(end, half)| word.strip_suffix(end).map(|rest| (rest, *half)))
        .unwrap_or((word, Half::Unsaid));
    let (hour, minute) = match digits.split_once([':', '.']) {
        Some((hour, minute)) if minute.len() == 2 => (hour, Some(minute)),
        Some(_) => return None,
        // "630am" and "1130pm". Without the half it may be any number.
        None if half != Half::Unsaid && (3..5).contains(&digits.len()) && digits.is_ascii() => {
            let (hour, minute) = digits.split_at(digits.len() - 2);
            (hour, Some(minute))
        }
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

/// An hour that is no such word: "six", "1530", or "9 30" in two words. Also how
/// many words it takes.
fn hour_at(read: &[String], at: usize) -> Option<((u32, u32, Half, bool), usize)> {
    let word = |at: usize| read.get(at).map_or("", String::as_str);
    let digits = |word: &str, count: usize| word.len() == count && word.bytes().all(|byte| byte.is_ascii_digit());
    let first = word(at).trim_start_matches('@');
    if digits(first, 4) {
        return time_in(&format!("{}:{}", &first[..2], &first[2..])).map(|(hour, minute, half, _)| ((hour, minute, half, false), 1));
    }
    // "At 745", "wake me 515" and "515 pm" in two words, and not "call 745 people".
    let leads = at > 0 && ["at", "for", "by"].contains(&word(at - 1));
    let is_half = ["am", "pm"].contains(&word(at + 1));
    let is_round = first.ends_with(['0', '5']) && (leads || word(at + 1).is_empty());
    if digits(first, 3) && !first.starts_with('0') && (is_half || is_round) {
        return time_in(&format!("{}:{}", &first[..1], &first[1..])).map(|(hour, minute, half, _)| ((hour, minute, half, false), 1));
    }
    if let Some(hour) = crate::slot::number_word(first).and_then(|hour| hour.parse().ok()).filter(|hour| *hour < 13) {
        return Some(((hour, 0, Half::Unsaid, false), 1));
    }
    let said = time_in(first)?;
    // "At 9 30 to start", and not "at 9 30 people".
    let minute = Some(word(at + 1)).filter(|next| digits(first, first.len().min(2)) && digits(next, 2) && *next < "60");
    match minute.and_then(|minute| minute.parse().ok()) {
        Some(minute) if said.1 == 0 => Some(((said.0, minute, said.2, false), 2)),
        _ => Some((said, 1)),
    }
}

/// "Half past six", "quarter to 3", "twenty past 4" and "half 9".
struct Around {
    /// Minutes after the hour, and minutes before it.
    after: u32,
    before: u32,
    /// How many words it takes up to the hour.
    used: usize,
    /// "Ten to four" can be something else, and "half past 4" cannot.
    sure: bool,
}

/// `led` is for a time behind "at". Without it "10 to 5" is from 10 to 5.
fn around(read: &[String], at: usize, led: bool) -> Option<Around> {
    let word = |at: usize| read.get(at).map_or("", String::as_str);
    let yes = |after, before, used, sure| Some(Around { after, before, used, sure });
    let start = at + usize::from(word(at) == "a" && word(at + 1) == "quarter");
    let front = start - at;
    match (word(start), word(start + 1)) {
        ("half", "past") => return yes(30, 0, 2, true),
        ("half", _) => return yes(30, 0, 1, false),
        ("quarter", "past" | "after") => return yes(15, 0, front + 2, true),
        ("quarter", "to" | "before" | "of" | "till" | "til") => return yes(0, 15, front + 2, true),
        _ => {}
    }
    let (count, mut used) = match (word(start), word(start + 1)) {
        ("twenty", "five") => (25, 2),
        (said, _) => (crate::slot::number_word(said).unwrap_or(said).parse().ok().filter(|n| [5, 10, 15, 20, 25].contains(n))?, 1),
    };
    used += usize::from(["minutes", "min", "mins"].contains(&word(start + used)));
    match word(start + used) {
        "past" => yes(count, 0, used + 1, true),
        "to" if led => yes(0, count, used + 1, false),
        _ => None,
    }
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
        ("in", "the", next @ ("morning" | "afternoon" | "evening" | "night")) => (None, part(next), 3),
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

/// Minutes from `now` until the time that these words are from end to end, such
/// as "7 am", "half past 7" or "tomorrow at 7".
pub fn wait_for(words: &[&str], now: (u32, u32)) -> Option<u32> {
    let read: Vec<String> = words.iter().map(|word| plain(word)).collect();
    let (day, start) = day_in(&read, 0).unwrap_or_default();
    let start = start + usize::from(["at", "by", "@"].contains(&read.get(start)?.as_str()));
    let fits = |said: &Clock| said.end == read.len();
    let said = clock(&read, start, day, true).filter(fits).or_else(|| clock(&read, start, day, false).filter(fits))?;
    Some(wait(&said, said.day, now))
}

/// The end of the day, for "the rest of the day" and "the end of the day".
pub fn ends_the_day(words: &[&str]) -> bool {
    let read: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    let read: Vec<&str> = read.iter().map(String::as_str).filter(|word| *word != "the" && *word != "of").collect();
    matches!(read[..], ["rest" | "end", "day" | "evening" | "today"] | ["rest", "tonight"])
}

/// "At six thirty" and "until nine" with the hour in digits: "at 6:30". `None` if
/// there is none, and for a number of something, such as "in two hours".
pub fn in_digits(request: &str) -> Option<String> {
    const LEADS: &[&str] = &["at", "by", "until", "till", "til", "for", "to", "past", "me", "up"];
    const MINUTES: &[(&str, &str)] = &[
        ("five", "05"),
        ("ten", "10"),
        ("fifteen", "15"),
        ("twenty", "20"),
        ("thirty", "30"),
        ("forty", "40"),
        ("fifty", "50"),
        ("10", "10"),
        ("15", "15"),
        ("20", "20"),
        ("30", "30"),
        ("40", "40"),
        ("45", "45"),
        ("50", "50"),
    ];
    let typed: Vec<&str> = request.split(' ').collect();
    let bare: Vec<String> = typed.iter().map(|word| close_edge(word).to_lowercase()).collect();
    let word = |at: usize| bare.get(at).map_or("", String::as_str);
    // Behind an hour comes its day, its half or the next part, and no thing to count.
    let ends = |at: usize| {
        const AFTER: &[&str] = &[
            "", "am", "pm", "a.m", "p.m", "o'clock", "oclock", "in", "tomorrow", "tonight", "today", "this", "to", "and", "then", "please", "sharp", "about", "that", "for",
        ];
        typed[at - 1].ends_with([',', '.', '!', '?']) || AFTER.contains(&word(at))
    };
    let mut out: Vec<String> = Vec::new();
    let (mut at, mut is_any) = (0, false);
    while at < typed.len() {
        let said = (at > 0 && LEADS.contains(&word(at - 1))).then(|| word(at));
        let hour = said.and_then(|said| crate::slot::number_word(said).or_else(|| Some(said).filter(|said| said.len() < 3 && said.bytes().all(|byte| byte.is_ascii_digit()))));
        let hour = hour.and_then(|hour| hour.parse::<u32>().ok()).filter(|hour| (1..=12).contains(hour));
        let minute = MINUTES.iter().find(|(name, _)| *name == word(at + 1)).map(|(_, minute)| *minute);
        let (minute, used) = match minute {
            Some(tens @ ("20" | "30" | "40" | "50")) if word(at + 2) == "five" => (Some(format!("{}5", &tens[..1])), 3),
            Some(minute) => (Some(minute.to_string()), 2),
            None => (None, 1),
        };
        let edge = |last: usize| &typed[last][close_edge(typed[last]).len()..];
        match (hour, minute) {
            (Some(hour), Some(minute)) if ends(at + used) => {
                out.push(format!("{hour}:{minute}{}", edge(at + used - 1)));
                (at, is_any) = (at + used, true);
            }
            (Some(hour), None) if ends(at + 1) && word(at) != hour.to_string() => {
                out.push(format!("{hour}{}", edge(at)));
                (at, is_any) = (at + 1, true);
            }
            _ => {
                out.push(typed[at].into());
                at += 1;
            }
        }
    }
    is_any.then(|| out.join(" "))
}

/// `request` with each time of day in it as minutes from `now`. A request that
/// is not for a reminder, or that says "in 20 minutes" already, stays as it is.
pub fn as_minutes(request: &str, now: (u32, u32)) -> String {
    let unix = crate::journal::now();
    // Omarchy counts minutes, and the night the clocks change has more or fewer.
    in_minutes(request, now, &|minutes| ((later(unix, minutes) - unix) / 60) as u32)
}

fn in_minutes(request: &str, now: (u32, u32), real: &dyn Fn(u32) -> u32) -> String {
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
    let typed: Vec<&str> = request.split(' ').collect();
    let read: Vec<String> = typed.iter().map(|word| plain(close_edge(open_edge(word)).trim_end_matches('?'))).collect();
    let word = |at: usize| read.get(at).map_or("", String::as_str);
    if !read.iter().any(|word| word.starts_with("remind")) || request.starts_with('/') {
        return request.to_string();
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
    let another_day = (1..read.len()).any(|at| DAYS.contains(&word(at)) && ["on", "next", "this", "every"].contains(&word(at - 1)))
        || read.iter().any(|word| word == "every" || word == "daily")
        || !dates(&read).is_empty();
    if says_how_long || another_day {
        return request.to_string();
    }

    let mut out: Vec<String> = Vec::new();
    // "Remind me tomorrow to call Sam at 9" has the day in front, away from
    // the time.
    let mut day = Day::default();
    let mut day_words = 0..0;
    let mut at = 0;
    while at < typed.len() {
        // "Tomorrow to buy milk and at 5pm to leave" says no day for the 5pm.
        let anew = !day_words.is_empty() && at > 0 && ["and", "then"].contains(&word(at - 1));
        match phrase(&read, &typed, at, if anew { Day::default() } else { day }, now) {
            Some((end, minutes, held)) => {
                if held {
                    out.drain(day_words);
                }
                (day, day_words) = (Day::default(), 0..0);
                let minutes = real(minutes);
                let last = typed[end - 1];
                let mark = if last.ends_with(',') { "," } else { "" };
                let unit = if minutes == 1 { "minute" } else { "minutes" };
                out.extend(["in".into(), minutes.to_string(), format!("{unit}{mark}")]);
                at = end;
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
    out.join(" ")
}

/// The minutes until the time of day that starts at word `at`, behind a word such as
/// "at" or alone, and the word behind it.
pub fn time_at(read: &[String], typed: &[&str], at: usize, now: (u32, u32)) -> Option<(u32, usize)> {
    phrase(read, typed, at, Day::default(), now).map(|(end, minutes, _)| (minutes, end))
}

/// So many minutes on the clock in minutes that pass. They differ in the night when
/// the clocks change.
pub fn passing(minutes: u32) -> u32 {
    let unix = crate::journal::now();
    ((later(unix, minutes) - unix) / 60) as u32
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

/// `5`, `5 pm` or `5 tomorrow evening`, at word `at`. `day` stood in front. With
/// `led` it may be "10 to 5" as well.
fn clock(read: &[String], at: usize, mut day: Day, led: bool) -> Option<Clock> {
    let word = |at: usize| read.get(at).map_or("", String::as_str);
    let around = around(read, at, led);
    let at = at + around.as_ref().map_or(0, |around| around.used);
    let ((hour, mut minute, mut half, mut sure), used) = hour_at(read, at)?;
    let mut before = 0;
    if let Some(around) = &around {
        if minute > 0 || hour > 12 && around.sure {
            return None;
        }
        (minute, before) = (around.after, around.before);
        sure |= around.sure;
    }
    let mut at = at + used;
    // "A reminder for 20 minutes" is no reminder for 20:00.
    // "At 18 hours" is how the clock is read in other languages.
    let is_hours = led
        && minute == 0
        && at > used
        && word(at - used - 1) == "at"
        && ["hours", "hour", "hrs", "h"].contains(&word(at))
        && !["before", "after", "later", "earlier"].contains(&word(at + 1));
    if half != Half::Am && half != Half::Pm && !is_hours && ["min", "sec", "hour", "hr"].iter().any(|unit| word(at).starts_with(unit)) {
        return None;
    }
    // "At 7 and a half".
    let halves: [&[&str]; 3] = [&["and", "a", "half"], &["and", "half"], &["and", "thirty"]];
    if let Some(more) = halves
        .iter()
        .find(|more| led && minute == 0 && around.is_none() && more.iter().enumerate().all(|(ahead, one)| word(at + ahead) == *one))
    {
        (minute, sure, at) = (30, true, at + more.len());
    }
    match word(at) {
        _ if is_hours => (half, sure, at) = (if hour > 12 { Half::Full } else { half }, true, at + 1),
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
        before,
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
    let led = ["at", "@", "by", "around"].contains(&word(at)) || word(at) == "for" && (clear(word(at + 1)) || around(read, at + 1, false).is_some_and(|around| around.sure));
    at += usize::from(led);
    // "@5pm"
    let glued = typed.get(at).is_some_and(|word| word.starts_with('@') && word.len() > 1);
    let bare = word(at).trim_start_matches('@');
    let named = matches!(bare, "noon" | "midday" | "midnight");
    // "look at 5 photos" is not a time, and "the 3pm call" says which call.
    let ends = |at: usize| at >= read.len() || typed[at - 1].ends_with([',', '.', ';', '!']) || ["to", "about", "that", "for", "and", "sharp", "remind"].contains(&word(at));
    // "At 10 to 5 to leave", but not "at 10 to 5 people", and "8 to 9" is an hour.
    let to = Some(led || glued).filter(|led| *led).and_then(|led| clock(read, at, beside, led));
    let said = to.filter(|to| to.sure || ends(to.end)).or_else(|| clock(read, at, beside, false))?;
    let ends = ends(said.end);
    let dated = said.day != Day::default();
    let is_when =
        led || glued || start > 0 && word(start - 1).starts_with("remind") || start > 1 && word(start - 2).starts_with("remind") && word(start - 1) == "me" || start == 0 || dated;
    if !is_when || !(said.sure || ends) || (named && !led && !dated && !ends) || !(ends || led || glued || dated) {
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
    let mut day = both.unwrap_or(said.day);
    // Who sets an alarm for tomorrow wants to get up.
    if day.tomorrow == Some(true) && day.part.is_none() && said.half == Half::Unsaid && (4..12).contains(&said.hour) && read.iter().any(|word| word == "alarm" || word == "wake") {
        day.part = Some("morning");
    }
    let minutes = wait(&said, day, now);
    // "Remind me at 3 to send the contract", said at eight in the evening, is about
    // the next day's work. The plan shows the time.
    let hour = (now.0 + minutes) / 60 % 24;
    let sleeps = || read.iter().any(|word| ["sleep", "bed", "night", "nap", "midnight"].contains(&word.as_str()));
    let is_odd = said.half == Half::Unsaid && day == Day::default() && (1..6).contains(&hour) && (6..22).contains(&(now.0 / 60)) && !sleeps();
    let minutes = if is_odd { minutes + DAY / 2 } else { minutes };
    // Counted from the minute that has begun, so that the reminder comes in the minute
    // that was asked for, and never in the one before.
    Some((said.end, minutes, both.is_some()))
}

/// A day that is named in a request, such as "on friday" and "the 14th of january".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Date {
    /// Its words, with the part of the day behind it.
    pub start: usize,
    pub end: usize,
    /// So many days from today.
    pub ahead: u32,
    /// The part of the day, when it is said and has no hour.
    pub part: Option<&'static str>,
    /// "In 3 days" is at this time of day, and "on friday" is not.
    pub counts: bool,
}

impl Date {
    /// The time of day when none was said, in minutes since midnight. The plan shows it.
    pub fn usual(&self, now: u32) -> u32 {
        match self.part {
            Some("morning") => 9 * 60,
            Some("afternoon") => 15 * 60,
            Some("evening") => 19 * 60,
            Some(_) => 21 * 60,
            None if self.counts => now,
            None => 9 * 60,
        }
    }

    /// From when on an hour counts that has no am or pm: "at 2" on Friday is 14:00. Who
    /// wants to get up has early ones as well.
    pub fn from(&self, gets_up: bool) -> u32 {
        match self.part {
            Some("morning") => 0,
            Some(_) => 12 * 60 - 1,
            None if gets_up => 5 * 60 - 1,
            None => 7 * 60 - 1,
        }
    }
}

/// The day that starts at word `start`. Only another day than today and tomorrow, which
/// have a place of their own in this file.
pub fn date_at(read: &[String], start: usize) -> Option<Date> {
    const WEEKDAYS: &[&str] = &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
    const SHORT: &[&str] = &["mon", "tue", "tues", "wed", "thu", "thur", "thurs", "fri", "sat", "sun"];
    const UNITS: &[&str] = &["day", "days", "week", "weeks", "fortnight", "month", "months", "week's", "days'", "weeks'"];
    let word = |at: usize| read.get(at).map_or("", String::as_str);
    let before = |back: usize| start.checked_sub(back).map_or("", word);
    let on = word(start) == "on";
    // "Book a table for friday" says what to do, and "a reminder for friday" says when.
    let led = on || word(start) == "for" && (start == 0 || ["reminder", "alarm", "timer", "me", "one"].contains(&before(1)));
    let first = start + usize::from(led);
    let (end, ahead, counts) = (first + 1..=read.len().min(first + 5)).rev().find_map(|end| {
        let words: Vec<&str> = read[first..end].iter().map(String::as_str).collect();
        let counts = words.iter().any(|word| UNITS.contains(word));
        let fits = match words[..] {
            [day] => WEEKDAYS.contains(&day) || on && SHORT.contains(&day) || led && ["christmas", "halloween"].contains(&day),
            ["next", "week"] => return (!led).then_some((end, 7, true)),
            ["next" | "this" | "coming", day] => WEEKDAYS.contains(&day) || SHORT.contains(&day) || ["month", "weekend"].contains(&day),
            ["the", "weekend"] => led || before(1) == "at" || before(1) == "over",
            ["the", _] => on || led,
            ["last" | "for" | "after" | "since", ..] | ["today" | "yesterday" | "tomorrow", ..] => false,
            // "May 5" and "the 5th of may", and no month alone.
            _ => words.iter().any(|word| word.starts_with(|c: char| c.is_ascii_digit())) || counts || words.contains(&"tomorrow") || words.contains(&"next"),
        };
        let counts = counts && !words.contains(&"tomorrow");
        let ahead = fits.then(|| crate::days::ahead(&words)).flatten().filter(|ahead| *ahead <= 400)?;
        Some((end, ahead, counts))
    })?;
    if ["every", "each", "last", "by", "until", "since", "before", "after"].contains(&before(1)) {
        return None;
    }
    let (part, more) = match (word(end), word(end + 1), word(end + 2)) {
        ("morning", ..) => (Some("morning"), 1),
        ("afternoon", ..) => (Some("afternoon"), 1),
        ("evening", ..) => (Some("evening"), 1),
        ("night", ..) => (Some("night"), 1),
        ("in", "the", "morning") => (Some("morning"), 3),
        ("in", "the", "afternoon") => (Some("afternoon"), 3),
        ("in", "the", "evening") => (Some("evening"), 3),
        _ => (None, 0),
    };
    let end = end + more;
    // "The friday report", "monday mornings" and "the tuesday call" name a thing.
    let goes_on = [
        "", "at", "to", "about", "that", "by", "around", "noon", "midday", "remind", "reminder", "for", "@", "and", "i", "please", "wake", "tell", "of",
    ];
    let fits = led || counts || goes_on.contains(&word(end)) || time_in(word(end)).is_some() || ["half", "quarter"].contains(&word(end));
    let is_thing = !on && ["the", "my", "a", "this", "our", "of"].contains(&before(1));
    (fits && !is_thing).then_some(Date { start, end, ahead, part, counts })
}

/// All of them.
pub fn dates(read: &[String]) -> Vec<Date> {
    let mut all = Vec::new();
    let mut at = 0;
    while at < read.len() {
        match date_at(read, at) {
            Some(date) => {
                at = date.end;
                all.push(date);
            }
            None => at += 1,
        }
    }
    all
}

/// Minutes from `now` until a day and a time of day that are all of `words`: "friday at
/// 7" and "7 am on the 14th of january".
pub fn wait_for_a_day(words: &[&str], now: u32, gets_up: bool) -> Option<u32> {
    let read: Vec<String> = words.iter().map(|word| plain(word)).collect();
    let [date] = dates(&read)[..] else { return None };
    if date.start > 0 && date.end < read.len() {
        return None;
    }
    let rest: Vec<&str> = read[..date.start].iter().chain(&read[date.end..]).map(String::as_str).collect();
    let minute = match rest[..] {
        [] if date.part.is_some() => date.usual(now),
        [] => return None,
        _ => {
            let from = date.from(gets_up);
            (from + wait_for(&rest, (from, 0))?) % DAY
        }
    };
    (date.ahead * DAY + minute).checked_sub(now).filter(|wait| *wait > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minutes_in(request: &str, now: (u32, u32)) -> String {
        in_minutes(request, now, &|minutes| minutes)
    }

    #[test]
    fn the_night_the_clocks_change_is_an_hour_longer_or_shorter() {
        let hour = 3600;
        // They change three hours from now.
        let forward = |at: u64| if at < 1_000_000 + 3 * hour { 3600 } else { 7200 };
        let back = |at: u64| if at < 1_000_000 + 3 * hour { 7200 } else { 3600 };
        for (minutes, in_spring, in_autumn) in [(60, 60, 60), (480, 420, 540), (1440, 1380, 1500)] {
            assert_eq!(later_by(&forward, 1_000_000, minutes), 1_000_000 + in_spring * 60, "{minutes}");
            assert_eq!(later_by(&back, 1_000_000, minutes), 1_000_000 + in_autumn * 60, "{minutes}");
        }
        // There is no such time that night, and the next one counts.
        assert_eq!(later_by(&forward, 1_000_000, 200), 1_000_000 + 200 * 60);
        assert_eq!(moved(1_000_000, 1_000_000), 0);
    }

    /// 14:46, a few seconds in.
    const NOW: (u32, u32) = (14 * 60 + 46, 5);

    fn at(text: &str) -> String {
        minutes_in(text, NOW)
    }

    #[test]
    fn a_time_of_day_becomes_a_wait() {
        for (typed, wanted) in [
            ("remind me at 20:15 to call mom", "remind me in 329 minutes to call mom"),
            ("remind me at 5pm to leave", "remind me in 134 minutes to leave"),
            ("remind me at 515 to leave", "remind me in 149 minutes to leave"),
            ("remind me at 530pm to leave", "remind me in 164 minutes to leave"),
            ("remind me tmrw at 9 to run", "remind me in 1094 minutes to run"),
            ("remind me tomorow at 9 to run", "remind me in 1094 minutes to run"),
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
            ("remind me at 9am tomorrow to run", "remind me in 1094 minutes to run"),
            ("remind me tomorrow at 1pm to eat", "remind me in 1334 minutes to eat"),
            // More than a day, which the planner refuses with the range.
            ("remind me tomorrow at 5pm to eat", "remind me in 1574 minutes to eat"),
            ("remind me at 5pm to leave and at 6pm to eat", "remind me in 134 minutes to leave and in 194 minutes to eat"),
            ("remind me at 5pm about the 6pm call", "remind me in 134 minutes about the 6pm call"),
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
            ("remind me at half past 5 to leave", "remind me in 164 minutes to leave"),
            ("remind me at quarter to three to leave", "remind me in 1439 minutes to leave"),
            ("remind me at a quarter past four to leave", "remind me in 89 minutes to leave"),
            ("remind me at twenty to nine to leave", "remind me in 354 minutes to leave"),
            ("remind me at twenty five past 6 to leave", "remind me in 219 minutes to leave"),
            ("remind me tomorrow at half 9 to leave", "remind me in 1124 minutes to leave"),
            ("remind me at nine to leave", "remind me in 374 minutes to leave"),
            ("remind me at 1530 to leave", "remind me in 44 minutes to leave"),
            ("remind me at 15h30 to leave", "remind me in 44 minutes to leave"),
            ("remind me at 9 30 to leave", "remind me in 404 minutes to leave"),
            ("remind me around 4 to leave", "remind me in 74 minutes to leave"),
            ("remind me to leave at half past six", "remind me to leave in 224 minutes"),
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
                "remind me in 1094 minutes to buy tickets for the show in 314 minutes",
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
        // In 134 minutes it is 17:00:45, and in 133 it is not five yet.
        assert_eq!(minutes_in("remind me at 5pm to go", (14 * 60 + 46, 45)), "remind me in 134 minutes to go");
        assert_eq!(minutes_in("remind me at 14:47 to go", (14 * 60 + 46, 45)), "remind me in 1 minute to go");
    }

    #[test]
    fn nobody_is_reminded_of_work_at_night() {
        for (typed, now, minutes) in [
            ("remind me at 3 to send the contract", 20, 19 * 60),
            ("remind me at 3 to send the contract", 10, 5 * 60),
            ("remind me at 3 to go to sleep", 20, 7 * 60),
            ("remind me at 3am to send the contract", 20, 7 * 60),
            ("remind me tonight at 3 to send the contract", 20, 7 * 60),
            ("remind me at 1 to check the build", 23, 2 * 60),
            ("remind me at 7 to get up", 20, 11 * 60),
        ] {
            let read = minutes_in(typed, (now * 60, 0));
            assert!(read.contains(&format!("in {minutes} minutes")), "{typed} at {now}: {read}");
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
            "remind me at 75 past 5 to leave",
            "remind me to look at half the photos",
            "set a reminder for 1h30",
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

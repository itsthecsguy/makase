//! Days and times to count to: "how many days until march 31", "what time is it
//! in 50 minutes" and "what day is the 24th".
//!
//! The card is `ask.day`, and it fills `Slot::When`. It counts on the calendar and
//! on the clock of this computer, and asks nobody.

use crate::cards::Value;
use crate::clock;
use crate::request::{length_of, spoken_minutes};
use crate::slot::{number_word, Took};

/// Ways to say one, for the checks.
pub const SAMPLES: &[&str] = &["march 31", "in 50 minutes", "next friday"];

const DAY: i64 = 24 * 60 * 60;
/// Nobody asks about more than this, in days.
const FAR: i64 = 400 * 366;

const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Days with a name that are on the same date every year.
const FEASTS: &[(&[&str], &str, u32, u32)] = &[
    (&["christmas", "xmas", "christmas day", "xmas day"], "Christmas", 12, 25),
    (&["christmas eve", "xmas eve"], "Christmas Eve", 12, 24),
    (&["boxing day"], "Boxing Day", 12, 26),
    (&["new years eve", "new year's eve"], "New Year's Eve", 12, 31),
    (
        &["new year", "new years", "new year's", "new years day", "new year's day", "the new year"],
        "New Year",
        1,
        1,
    ),
    (&["halloween"], "Halloween", 10, 31),
    (&["valentines day", "valentine's day", "valentines"], "Valentine's Day", 2, 14),
    (&["st patricks day", "st patrick's day"], "St Patrick's Day", 3, 17),
    (&["leap day"], "Leap day", 2, 29),
];

/// What a text stands for.
#[derive(Debug, Clone, PartialEq)]
enum When {
    /// A day, counted from 1970, and what it is called if the date alone does not say it.
    Day(i64, Option<String>),
    /// So many minutes from now.
    After(i64),
    /// A time of day, so many minutes from now.
    Clock(i64),
    /// The week of the year that this is.
    Week,
    /// From one day to another.
    Between(i64, i64),
    /// How many days a month has.
    Month(i64, u32),
    /// How many days a year has.
    Year(i64),
    /// So many minutes after a time of day, which is in minutes since midnight.
    Later(i64, i64),
}

/// "march 31", "next friday", "in 50 minutes", "half past nine". The id is the text
/// as it was typed, because an answer counts from the moment it is given.
pub fn when(words: &[&str]) -> Took {
    let Some(wall) = clock::wall(crate::journal::now()) else { return Took::No };
    match read(words, wall) {
        Some(_) => {
            let typed = words.join(" ");
            Took::Yes(Value { id: typed.clone(), says: typed })
        }
        None => Took::No,
    }
}

/// The sentence for it. `None` for a text that is none.
pub fn answer(typed: &str) -> Option<String> {
    let words: Vec<&str> = typed.split_whitespace().collect();
    let now = crate::journal::now();
    let wall = clock::wall(now)?;
    let found = read(&words, wall)?;
    // The clocks may change before then.
    let later = |minutes: i64| match found {
        When::After(_) => clock::wall(now.saturating_add_signed(minutes * 60)),
        _ => None,
    };
    Some(told(&found, wall, later))
}

/// The minutes since midnight of a time of day, such as "3pm". `None` for anything else.
pub fn time_of_day(typed: &str) -> Option<i64> {
    let words: Vec<&str> = typed.split_whitespace().collect();
    let wall = clock::wall(crate::journal::now())?;
    match read(&words, wall)? {
        When::Clock(minutes) => Some((wall.div_euclid(60) + minutes).rem_euclid(DAY / 60)),
        _ => None,
    }
}

/// `wall` is what the clock here shows, in seconds since 1970 began here.
fn told(when: &When, wall: i64, later: impl Fn(i64) -> Option<i64>) -> String {
    let today = wall.div_euclid(DAY);
    match when {
        When::Day(day, name) => {
            let date = match name {
                Some(name) => format!("{name} is on {}", date_of(*day)),
                None => format!("That is {}", date_of(*day)),
            };
            match day - today {
                0 if name.is_none() => format!("Today is {}.", date_of(*day)),
                0 => format!("{date}. That is today."),
                ahead @ 1.. => format!("{date}, {} from now.", days(ahead)),
                back => format!("{date}, {} ago.", days(-back)),
            }
        }
        When::Clock(minutes) => {
            let at = wall - wall.rem_euclid(60) + minutes * 60;
            let day = if at.div_euclid(DAY) > today { " tomorrow" } else { "" };
            format!("It is {} until {}{day}.", spoken_minutes(*minutes as u32), time(at))
        }
        When::Week => {
            let (week, year) = week(today);
            format!("It is week {week} of {year}. {}.", date_of(today))
        }
        When::Between(from, to) => format!("From {} to {} it is {}.", date_of(*from), date_of(*to), days(to - from)),
        When::Month(year, month) => format!("{} {year} has {} days.", MONTHS[*month as usize - 1], length_of_month(*year, *month)),
        When::Year(year) => match length_of_month(*year, 2) {
            29 => format!("{year} has 366 days. It is a leap year."),
            _ => format!("{year} has 365 days. It is no leap year."),
        },
        When::Later(minutes, from) => {
            let at = from + minutes;
            let day = match at / (24 * 60) {
                0 => "",
                1 => " on the next day",
                _ => " two days later",
            };
            format!("{} after {} is {}{day}.", spoken_minutes(*minutes as u32), time(from * 60), time(at * 60))
        }
        When::After(minutes) => {
            let at = later(*minutes).unwrap_or(wall + minutes * 60);
            let on = if at.div_euclid(DAY) == today {
                String::new()
            } else {
                format!(" on {}", date_of(at.div_euclid(DAY)))
            };
            match minutes {
                0.. => format!("In {} it is {}{on}.", spoken_minutes(*minutes as u32), time(at)),
                _ => format!("{} ago it was {}{on}.", spoken_minutes(-*minutes as u32), time(at)),
            }
        }
    }
}

/// The date so many days from today, as in "Monday, 4 January 2027".
pub fn date_in_days(ahead: u32) -> Option<String> {
    Some(date_of(clock::wall(crate::journal::now())?.div_euclid(DAY) + i64::from(ahead)))
}

/// How many days it is until the day that these words are from end to end, such as
/// "friday", "the 14th of january" or "in 3 days". `None` for one that has been.
pub fn ahead(words: &[&str]) -> Option<u32> {
    let today = clock::wall(crate::journal::now())?.div_euclid(DAY);
    let at = match span(words, today) {
        Some(When::Day(at, _)) => at,
        Some(_) => return None,
        None => day(words, today)?.0,
    };
    u32::try_from(at - today).ok()
}

/// "14:05 on Friday, 1 January 2027", for what the clock on the wall shows.
pub fn moment(wall: i64) -> String {
    format!("{} on {}", time(wall), date_of(wall.div_euclid(DAY)))
}

fn time(wall: i64) -> String {
    format!("{:02}:{:02}", wall.rem_euclid(DAY) / 3600, wall.rem_euclid(3600) / 60)
}

/// "1 day" and "89 days, which is 12 weeks and 5 days".
fn days(n: i64) -> String {
    let some = |n: i64, unit: &str| if n == 1 { format!("1 {unit}") } else { format!("{n} {unit}s") };
    match (n / 7, n % 7) {
        (0 | 1, _) => some(n, "day"),
        (weeks, 0) => format!("{} or {}", some(n, "day"), some(weeks, "week")),
        (weeks, rest) => format!("{} or {} and {}", some(n, "day"), some(weeks, "week"), some(rest, "day")),
    }
}

fn read(words: &[&str], wall: i64) -> Option<When> {
    let text = words.join(" ").to_lowercase().replace('\u{2019}', "'");
    let text = text.trim_end_matches(['?', '!', '.', ',']).replace(',', "");
    let words: Vec<&str> = text.split_whitespace().collect();
    let words = match words[..] {
        [] => return None,
        // "On friday" and "on the 24th".
        ["on", ref rest @ ..] if !rest.is_empty() => rest,
        _ => &words[..],
    };
    let today = wall.div_euclid(DAY);
    if let Some(at) = span(words, today) {
        return Some(at);
    }
    // "12 hours 30 minutes after 19:15"
    if let Some(at) = words.iter().position(|word| *word == "after").filter(|at| *at > 0) {
        let minutes = length_of(&words[..at].join(" "))?.round() as i64;
        let now = wall.rem_euclid(DAY);
        let from = now / 60 + i64::from(clock::wait_for(&words[at + 1..], ((now / 60) as u32, (now % 60) as u32))?);
        return (1..=48 * 60).contains(&minutes).then_some(When::Later(minutes, from % (24 * 60)));
    }
    if let Some(found) = counted_days(words, today) {
        return Some(found);
    }
    match words {
        ["week", "number"] | ["calendar", "week"] => return Some(When::Week),
        ["this", "month" | "year" | "week"] => return None,
        ["week" | "calendar", rest @ ..] if THIS_WEEK.contains(&rest.join(" ").as_str()) => return Some(When::Week),
        // "Many days has it been since december 1", behind "how".
        ["long" | "many" | "much", ref rest @ ..] => {
            const BETWEEN: &str = "time days weeks months years hours is has it been";
            // "How many days are left this month" counts to its end.
            let left = rest.iter().position(|word| ["left", "remain", "remaining"].contains(word));
            if let Some(span @ ["this" | "the", "month" | "year"]) = left.map(|at| &rest[at + 1..]) {
                return read(&["in", span[0], span[1]], wall);
            }
            let at = rest.iter().position(|word| *word == "since")?;
            let is_fine = rest[..at].iter().all(|word| BETWEEN.split(' ').any(|one| one == *word));
            return if is_fine { read(&rest[at..], wall) } else { None };
        }
        // "How long ago was december 1" asks for the one that has been.
        ["since", rest @ ..] | ["ago" | "it", "was", rest @ ..] | ["was", "it", rest @ ..] | ["was", rest @ ..] => {
            // "What date was 3 weeks ago".
            if rest.last() == Some(&"ago") {
                return span(rest, today);
            }
            let (at, name) = day(rest, today)?;
            let (year, month, date) = date(at);
            let back = match () {
                _ if at <= today || rest.iter().any(|word| word.len() == 4 && word.bytes().all(|byte| byte.is_ascii_digit())) => at,
                _ if at - today <= 7 && of_week(at) == day_named(rest).unwrap_or(7) => at - 7,
                _ if rest.contains(&"easter") => easter(year - 1),
                _ => number_of(year - 1, month, date)?,
            };
            return (back <= today).then_some(When::Day(back, name));
        }
        // "How many days are left in january".
        ["in", rest @ ..] => {
            let at = match rest.join(" ").as_str() {
                "this month" | "the month" => day(&["end", "of", "the", "month"], today)?.0,
                "this year" | "the year" => day(&["end", "of", "the", "year"], today)?.0,
                _ => {
                    let [name] = rest else { return None };
                    let (now, this_month, _) = date(today);
                    let month = month_of(name)?;
                    let year = now + i64::from(month < this_month);
                    number_of(year, month, length_of_month(year, month))?
                }
            };
            return Some(When::Day(at, None));
        }
        // "My trip on june 3".
        [_, rest @ ..] if words.len() <= 7 && rest.iter().position(|word| *word == "on").is_some_and(|at| at < 3) => {
            let at = rest.iter().position(|word| *word == "on")?;
            let named = words[..=at].iter().all(|word| word.bytes().all(|byte| byte.is_ascii_alphabetic())) && day(&words[..=at], today).is_none();
            let (day, _) = day(&rest[at + 1..], today).filter(|_| named)?;
            return Some(When::Day(day, None));
        }
        // "Lunch at 12:30" and "my flight at 6pm".
        [_, rest @ ..] if words.len() <= 6 => {
            if let Some(at) = rest.iter().position(|word| *word == "at").filter(|at| *at < 3) {
                let first = words[..=at].iter().all(|word| word.bytes().all(|byte| byte.is_ascii_alphabetic()));
                if first && day(&words[..=at], today).is_none() {
                    return read(&rest[at + 1..], wall).filter(|when| matches!(when, When::Clock(_)));
                }
            }
        }
        _ => {}
    }
    if let Some((day, name)) = day(words, today) {
        return Some(When::Day(day, name));
    }
    let second = wall.rem_euclid(DAY);
    // A number alone is an hour, as in "until 5".
    let wait = clock::wait_for(words, ((second / 60) as u32, (second % 60) as u32))?;
    Some(When::Clock(i64::from(wait)))
}

/// "Many days between 3 march and 20 april", "many days in february" and "many days
/// in 2028", as they stand behind "how".
fn counted_days(words: &[&str], today: i64) -> Option<When> {
    let rest = words.strip_prefix(&["many"])?;
    let rest = rest.strip_prefix(&["days"]).or_else(|| rest.strip_prefix(&["weeks"]))?;
    let rest = rest.strip_prefix(&["are"]).or_else(|| rest.strip_prefix(&["is"])).unwrap_or(rest);
    let rest = rest.strip_prefix(&["there"]).or_else(|| rest.strip_prefix(&["it"])).unwrap_or(rest);
    let year_of = |word: &str| word.parse::<i64>().ok().filter(|year| word.len() == 4 && (1583..=9999).contains(year));
    match rest {
        ["between" | "from", all @ ..] => {
            let at = all.iter().position(|word| ["and", "to", "till", "until"].contains(word))?;
            let (from, _) = day(&all[..at], today)?;
            let (mut to, _) = day(&all[at + 1..], today)?;
            // "From 20 december to 3 january" ends in the year after.
            if to < from {
                let (year, month, date) = date(to);
                let has_year = all.iter().any(|word| year_of(word).is_some());
                to = number_of(year + 1, month, date).filter(|_| !has_year)?;
            }
            Some(When::Between(from, to))
        }
        ["in" | "does" | "has", month, ref more @ ..] => {
            let more = more.strip_suffix(&["have"]).unwrap_or(more);
            if let (Some(year), []) = (year_of(month), more) {
                return Some(When::Year(year));
            }
            let (now, this_month, _) = date(today);
            let month = month_of(month)?;
            match more {
                [] => Some(When::Month(now + i64::from(month < this_month), month)),
                [year] => Some(When::Month(year_of(year)?, month)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// What stands behind "week" in "what week number is it".
const THIS_WEEK: &[&str] = &["is", "are", "number is", "number are", "of the year is", "of the year are", "week is"];

/// The week of the year as most calendars count it, and the year it belongs to.
/// The first one has the first Thursday.
fn week(today: i64) -> (i64, i64) {
    let thursday = today - of_week(today) + 3;
    let (year, ..) = date(thursday);
    let first = number_of(year, 1, 1).unwrap_or(thursday);
    ((thursday - first) / 7 + 1, year)
}

/// Which day of the week a text names, if that is all it does.
fn day_named(words: &[&str]) -> Option<i64> {
    let [word] = words else { return None };
    WEEKDAYS.iter().position(|name| name.eq_ignore_ascii_case(word)).map(|at| at as i64)
}

/// "In 10 days", "50 minutes from now" and "2 weeks ago".
fn span(words: &[&str], today: i64) -> Option<When> {
    let (length, sign) = match words {
        ["in" | "after" | "for", length @ ..] => (length, 1),
        [length @ .., "from", "now" | "today"] | [length @ .., "later"] => (length, 1),
        [length @ .., "ago"] => (length, -1),
        _ => return None,
    };
    let length = length.strip_suffix(&["time"]).unwrap_or(length);
    if let [count, unit] = length {
        let count = match *count {
            "a" | "an" | "one" => Some(1),
            word => number_word(word).unwrap_or(word).parse::<i64>().ok().filter(|n| (0..=FAR).contains(n)),
        };
        // "A week's time".
        let unit = unit.trim_end_matches("'s").trim_end_matches('\'').trim_end_matches('s');
        let months = |n: i64| {
            let (year, month, date) = date(today);
            let at = year * 12 + i64::from(month) - 1 + sign * n;
            let (year, month) = (at.div_euclid(12), at.rem_euclid(12) as u32 + 1);
            number_of(year, month, date.min(length_of_month(year, month)))
        };
        let day = match unit {
            "day" => Some(today + sign * count?),
            "week" => Some(today + sign * count? * 7),
            "fortnight" => Some(today + sign * count? * 14),
            "month" => months(count?),
            "year" => months(count? * 12),
            _ => None,
        };
        if let Some(day) = day.filter(|day| (day - today).abs() <= FAR) {
            return Some(When::Day(day, None));
        }
    }
    let minutes = length_of(&length.join(" "))?.round() as i64;
    (1..=FAR * 24 * 60).contains(&minutes).then_some(When::After(sign * minutes))
}

/// A day of the calendar, and its name.
fn day(words: &[&str], today: i64) -> Option<(i64, Option<String>)> {
    let text = words.join(" ");
    let weekday = |word: &str| {
        // "Last saturday's date".
        let word = word.trim_end_matches("'s").trim_end_matches('s');
        WEEKDAYS
            .iter()
            .position(|name| name.eq_ignore_ascii_case(word) || word.len() >= 3 && word.trim_end_matches('.').len() <= 4 && starts(name, word))
    };
    let (this_year, this_month, this_date) = date(today);
    // The next such date. Today is one.
    let next = |month: u32, date: u32| (this_year..this_year + 9).filter_map(|year| number_of(year, month, date)).find(|day| *day >= today);
    match text.as_str() {
        "today" => return Some((today, None)),
        "tomorrow" => return Some((today + 1, None)),
        "yesterday" => return Some((today - 1, None)),
        "the day after tomorrow" | "day after tomorrow" | "overmorrow" => return Some((today + 2, None)),
        "the day before yesterday" => return Some((today - 2, None)),
        "the weekend" | "weekend" | "the next weekend" | "next weekend" => return Some((today + (5 - of_week(today)).rem_euclid(7), None)),
        "easter" | "easter sunday" => {
            let day = (this_year..).take(2).map(easter).find(|day| *day >= today)?;
            return Some((day, Some("Easter".into())));
        }
        "the end of the month" | "end of the month" | "the end of this month" => return Some((number_of(this_year, this_month, length_of_month(this_year, this_month))?, None)),
        "the end of the year" | "end of the year" | "the end of this year" => return Some((number_of(this_year, 12, 31)?, None)),
        "next month" => return Some((number_of(this_year + i64::from(this_month / 12), this_month % 12 + 1, 1)?, None)),
        "next year" => return Some((number_of(this_year + 1, 1, 1)?, None)),
        "thanksgiving" | "black friday" => {
            // The fourth Thursday of November, and the day after it.
            let of = |year| number_of(year, 11, 22).map(|from| from + (3 - of_week(from)).rem_euclid(7));
            let more = i64::from(text == "black friday");
            let day = (this_year..).take(2).filter_map(of).map(|day| day + more).find(|day| *day >= today)?;
            return Some((day, Some(if more == 1 { "Black Friday" } else { "Thanksgiving" }.into())));
        }
        _ => {}
    }
    if let Some((_, name, month, date)) = FEASTS.iter().find(|(names, ..)| names.contains(&text.as_str())) {
        return Some((next(*month, *date)?, Some((*name).into())));
    }
    match words {
        [day] | ["next" | "this" | "coming", day] | ["the", "next" | "coming", day] => {
            if let Some(day) = weekday(day) {
                // On a Friday, "friday" is the one in a week.
                let ahead = (day as i64 - of_week(today) - 1).rem_euclid(7) + 1;
                return Some((today + ahead, None));
            }
        }
        ["last", day] => {
            let day = weekday(day)?;
            return Some((today - (of_week(today) - day as i64 - 1).rem_euclid(7) - 1, None));
        }
        _ => {}
    }
    if let [iso] = words {
        let parts: Vec<&str> = iso.split('-').collect();
        if let [year, month, date] = parts[..] {
            if year.len() == 4 {
                return Some((number_of(year.parse().ok()?, month.parse().ok()?, date.parse().ok()?)?, None));
            }
        }
    }
    // "The 24th" is the next one.
    if let ["the", one] = words {
        let date = ordinal(one)?;
        let months = (0..3).map(|more| this_month - 1 + more + u32::from(date < this_date));
        return months
            .filter_map(|month| number_of(this_year + i64::from(month / 12), month % 12 + 1, date))
            .next()
            .map(|day| (day, None));
    }
    let (rest, year) = match words {
        [rest @ .., year] if year.len() == 4 && year.bytes().all(|byte| byte.is_ascii_digit()) => (rest, year.parse::<i64>().ok()),
        _ => (words, None),
    };
    let rest: Vec<&str> = rest.iter().copied().filter(|word| !["the", "of"].contains(word)).collect();
    let (month, date) = match rest[..] {
        // "May" alone is another word too often, and a question has it in a place of its own.
        [month] => (month_of(month)?, 1),
        [one, other] => match (month_of(one), month_of(other)) {
            (Some(month), None) => (month, date_in(other)?),
            (None, Some(month)) => (month, date_in(one)?),
            _ => return None,
        },
        _ => return None,
    };
    let day = match year {
        Some(year) => number_of(year, month, date)?,
        None => next(month, date)?,
    };
    ((day - today).abs() <= FAR).then_some((day, None))
}

fn starts(name: &str, word: &str) -> bool {
    let word = word.trim_end_matches('.');
    name.get(..word.len()).is_some_and(|start| start.eq_ignore_ascii_case(word))
}

fn month_of(word: &str) -> Option<u32> {
    let at = MONTHS
        .iter()
        .position(|name| name.eq_ignore_ascii_case(word) || word == "sept" || word.trim_end_matches('.').len() == 3 && starts(name, word))?;
    Some(if word == "sept" { 9 } else { at as u32 + 1 })
}

/// "24th" and "first".
fn ordinal(word: &str) -> Option<u32> {
    const WORDS: &[&str] = &["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"];
    if let Some(at) = WORDS.iter().position(|one| *one == word) {
        return Some(at as u32 + 1);
    }
    let digits = ["st", "nd", "rd", "th"].iter().find_map(|end| word.strip_suffix(end))?;
    digits.parse().ok().filter(|date| (1..=31).contains(date))
}

fn date_in(word: &str) -> Option<u32> {
    ordinal(word).or_else(|| word.trim_end_matches('.').parse().ok().filter(|date| (1..=31).contains(date)))
}

/// Monday is 0. The first day of 1970 was a Thursday.
fn of_week(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

fn date_of(day: i64) -> String {
    let (year, month, date) = date(day);
    format!("{}, {date} {} {year}", WEEKDAYS[of_week(day) as usize], MONTHS[month as usize - 1])
}

/// The year, the month and the day of the month. The count is in eras of 400
/// years that start in March, so that a leap day is the last one of its year.
fn date(day: i64) -> (i64, u32, u32) {
    let day = day + 719_468;
    let (era, of_era) = (day.div_euclid(146_097), day.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let date = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (year + era * 400 + i64::from(month <= 2), month as u32, date as u32)
}

/// `None` for a day that is on no calendar, such as 30 February.
fn number_of(year: i64, month: u32, date: u32) -> Option<i64> {
    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=length_of_month(year, month)).contains(&date) {
        return None;
    }
    let (month, date) = (i64::from(month), i64::from(date));
    let from_march = year - i64::from(month <= 2);
    let (era, of_era) = (from_march.div_euclid(400), from_march.rem_euclid(400));
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + date - 1;
    Some(era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468)
}

fn length_of_month(year: i64, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Easter Sunday of the western churches.
fn easter(year: i64) -> i64 {
    let (a, b, c) = (year % 19, year / 100, year % 100);
    let d = (19 * a + b - b / 4 - (b - (b + 8) / 25 + 1) / 3 + 15) % 30;
    let e = (32 + 2 * (b % 4) + 2 * (c / 4) - d - c % 4) % 7;
    let m = (a + 11 * d + 22 * e) / 451;
    let at = d + e - 7 * m + 114;
    number_of(year, (at / 31) as u32, (at % 31 + 1) as u32).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Friday, 1 January 2027, 20:10:30.
    fn wall() -> i64 {
        number_of(2027, 1, 1).unwrap() * DAY + 20 * 3600 + 10 * 60 + 30
    }

    fn says(text: &str) -> String {
        let words: Vec<&str> = text.split(' ').collect();
        read(&words, wall()).map_or("no".into(), |when| told(&when, wall(), |_| None))
    }

    #[test]
    fn days_are_counted_on_the_calendar() {
        for (day, wanted) in [(0, (1970, 1, 1)), (11_016, (2000, 2, 29)), (-1, (1969, 12, 31)), (20_819, (2027, 1, 1))] {
            assert_eq!(date(day), wanted);
        }
        for day in (-200_000..200_000).step_by(97) {
            let (year, month, date) = date(day);
            assert_eq!(number_of(year, month, date), Some(day));
        }
        assert_eq!((number_of(2027, 2, 29), number_of(2028, 2, 29).is_some()), (None, true));
        for (year, month, date) in [(2026, 4, 5), (2027, 3, 28), (2028, 4, 16), (2038, 4, 25)] {
            assert_eq!(Some(easter(year)), number_of(year, month, date));
        }
    }

    #[test]
    fn a_day_or_a_time_is_told_with_how_far_it_is() {
        for (text, wanted) in [
            ("march 31", "That is Wednesday, 31 March 2027, 89 days or 12 weeks and 5 days from now."),
            ("the 31st of March", "That is Wednesday, 31 March 2027, 89 days or 12 weeks and 5 days from now."),
            ("31 mar 2027?", "That is Wednesday, 31 March 2027, 89 days or 12 weeks and 5 days from now."),
            ("2027-01-02", "That is Saturday, 2 January 2027, 1 day from now."),
            ("december 31", "That is Friday, 31 December 2027, 364 days or 52 weeks from now."),
            ("december 31, 2026", "That is Thursday, 31 December 2026, 1 day ago."),
            ("christmas", "Christmas is on Saturday, 25 December 2027, 358 days or 51 weeks and 1 day from now."),
            ("new year", "New Year is on Friday, 1 January 2027. That is today."),
            ("easter", "Easter is on Sunday, 28 March 2027, 86 days or 12 weeks and 2 days from now."),
            ("thanksgiving", "Thanksgiving is on Thursday, 25 November 2027, 328 days or 46 weeks and 6 days from now."),
            ("the end of the month", "That is Sunday, 31 January 2027, 30 days or 4 weeks and 2 days from now."),
            ("the 24th", "That is Sunday, 24 January 2027, 23 days or 3 weeks and 2 days from now."),
            ("today", "Today is Friday, 1 January 2027."),
            ("tomorrow", "That is Saturday, 2 January 2027, 1 day from now."),
            ("next friday", "That is Friday, 8 January 2027, 7 days from now."),
            ("monday", "That is Monday, 4 January 2027, 3 days from now."),
            ("last thursday", "That is Thursday, 31 December 2026, 1 day ago."),
            ("the weekend", "That is Saturday, 2 January 2027, 1 day from now."),
            ("in 10 days", "That is Monday, 11 January 2027, 10 days from now."),
            ("two weeks ago", "That is Friday, 18 December 2026, 14 days or 2 weeks ago."),
            ("in a month", "That is Monday, 1 February 2027, 31 days or 4 weeks and 3 days from now."),
            ("in 50 minutes", "In 50 minutes it is 21:00."),
            ("3 hours from now", "In 3 hours it is 23:10."),
            ("in 5 hours", "In 5 hours it is 01:10 on Saturday, 2 January 2027."),
            ("2 hours ago", "2 hours ago it was 18:10."),
            ("21:30", "It is 1 hour 20 minutes until 21:30."),
            ("5", "It is 8 hours 50 minutes until 05:00 tomorrow."),
            ("noon", "It is 15 hours 50 minutes until 12:00 tomorrow."),
            (
                "many days between 3 march and 20 april",
                "From Wednesday, 3 March 2027 to Tuesday, 20 April 2027 it is 48 days or 6 weeks and 6 days.",
            ),
            (
                "many days from 20 december to 3 january",
                "From Monday, 20 December 2027 to Monday, 3 January 2028 it is 14 days or 2 weeks.",
            ),
            ("many days in february", "February 2027 has 28 days."),
            ("many days in february 2028", "February 2028 has 29 days."),
            ("many days does april have", "April 2027 has 30 days."),
            ("many days in 2028", "2028 has 366 days. It is a leap year."),
            ("many days in 2100", "2100 has 365 days. It is no leap year."),
            ("12 hours 30 minutes after 19:15", "12 hours 30 minutes after 19:15 is 07:45 on the next day."),
            ("2 hours 15 minutes after 14:10", "2 hours 15 minutes after 14:10 is 16:25."),
        ] {
            assert_eq!(says(text), wanted, "{text}");
        }
    }

    #[test]
    fn what_has_been_and_what_is_left_is_told_apart() {
        assert_eq!(says("was 3 weeks ago"), says("3 weeks ago"));
        assert_eq!(says("my trip on june 3"), says("june 3"));
        assert_eq!(says("many days are left this month"), says("the end of the month"));
        for text in ["many days since december 1", "long has it been since december 1", "since december 1", "was december 1"] {
            assert!(says(text).contains(" ago."), "{text}: {}", says(text));
        }
        assert!(says("since monday").contains(" ago."), "{}", says("since monday"));
        assert!(says("week number is").starts_with("It is week "), "{}", says("week number is"));
        assert!(
            says("lunch at 12:30").ends_with("12:30.") || says("lunch at 12:30").ends_with("tomorrow."),
            "{}",
            says("lunch at 12:30")
        );
        assert!(says("in december").contains("31 December"), "{}", says("in december"));
        // 1 January 2027 is a Friday, in the last week of 2026.
        assert_eq!(week(number_of(2027, 1, 1).unwrap()), (53, 2026));
        assert_eq!(week(number_of(2027, 1, 4).unwrap()), (1, 2027));
    }

    #[test]
    fn other_words_are_no_day() {
        for text in [
            "my birthday",
            "february 30",
            "the 32nd",
            "the bar",
            "in the bar",
            "in tokyo",
            "mars",
            "the party",
            "",
            "in 9999999999 days",
            "march 31 and april 2",
            "friday night",
            "the 2nd screen",
        ] {
            assert_eq!(says(text), "no", "{text}");
        }
    }
}

//! Reads a reminder or a timer without the model: "ping me in 40", "1h20 timer,
//! render", "5 minutes before 10:30" and "set two timers, 5 and 10 minutes".
//!
//! The words have to fit from end to end, apart from the text of the reminder. What
//! has a condition, comes more than once or has an order for the desktop in it fits
//! nothing here, and goes on to the model as before.

use crate::action::Action;
use crate::cards::{self, Evidence, Here, How, Read, Reading, Value};
use crate::clock;
use crate::cover;
use crate::hints::{close_edge, open_edge};
use crate::reader;
use crate::request::{is_slip, length_of, spoken_minutes};
use crate::timers;

/// In front of "in 10 minutes" or "at 5", or behind it.
const HEADS: &[&str] = &[
    "remind me",
    "reminder",
    "a reminder",
    "set a reminder",
    "set me a reminder",
    "set up a reminder",
    "make a reminder",
    "create a reminder",
    "add a reminder",
    "give me a reminder",
    "i need a reminder",
    "i want a reminder",
    "ping me",
    "nudge me",
    "poke me",
    "buzz me",
    "beep me",
    "beep",
    "ring me",
    "ring",
    "shout",
    "yell",
    "alert me",
    "warn me",
    "notify me",
    "tell me",
    "let me know",
    "shout at me",
    "yell at me",
    "give me a shout",
    "give me a nudge",
    "give me a ping",
    "give me a poke",
    "give me a buzz",
    "give me a sign",
    "give me a signal",
    "give me a warning",
    "give me an alert",
    "give me a heads up",
    "give me a heads-up",
    "a heads up",
    "heads up",
    "don't let me forget",
    "dont let me forget",
    "do not let me forget",
    "make sure i don't forget",
    "make sure i dont forget",
    "make sure i remember",
    "help me remember",
    // The same in the English of somebody who learned it later.
    "advise me",
    "say me",
    "say to me",
    "remember me",
    "to remember me",
    "inform me",
    "signal me",
    "prompt me",
    "give me notice",
    "send me a reminder",
    "put a reminder",
    "put me a reminder",
    "make me a reminder",
    "schedule a reminder",
    "call me",
    "call me back",
    "leave me a reminder",
];
const RINGS: &[&str] = &[
    "timer",
    "countdown",
    "reminder",
    "alarm",
    "pomodoro",
    "count down",
    "stopwatch",
    "focus session",
    "work session",
    "study session",
    "on the clock",
];
/// In front of a timer.
const SETS: &[&str] = &[
    "set", "set up", "set me", "start", "start me", "make", "make me", "create", "add", "give me", "i need", "i want", "i'd like", "put on", "put", "run", "begin", "do", "get me",
    "new",
];
const ARTICLES: &[&str] = &["a", "an", "the", "my", "another", "one more", "one", "new", "quick", "short"];
/// Between the time and the text.
const LINKS: &[&str] = &[
    "to",
    "about",
    "that",
    "for",
    "of",
    "called",
    "named",
    "labeled",
    "labelled",
    "titled",
    "saying",
    "because",
    "cause",
    "with the name",
    "with the text",
    "with the label",
    "with the title",
    "with the message",
    "so i can",
];
/// A text without a link in front of it does not start with these. They say more about
/// the time, or that it has a condition.
const NO_TEXT: &[&str] = &[
    "if", "when", "whenever", "unless", "once", "before", "after", "until", "till", "til", "while", "every", "each", "or", "and", "then", "but", "not", "from", "instead", "on",
    "next", "in", "at", "by", "past", "more", "ago", "later", "earlier", "ahead", "left", "please", "than", "long", "longer", "shorter", "is", "are", "was", "has", "have", "does",
];
/// It comes more than once, or on a day that is too far away.
const AGAIN: &[&str] = &[
    "every",
    "each",
    "daily",
    "weekly",
    "hourly",
    "nightly",
    "monthly",
    "everyday",
    "weekdays",
    "weekends",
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
];
/// What a timer is never called, because these are orders and questions about one.
const NO_NAME: &[&str] = &[
    "cancel", "stop", "delete", "remove", "clear", "pause", "resume", "restart", "reset", "change", "move", "extend", "shorten", "show", "list", "which", "what", "what's",
    "whats", "how", "is", "are", "when", "no", "don't", "dont", "not", "never", "kill", "end", "last", "next", "forget", "drop", "open", "close", "sleep", "shutdown", "why",
    "where", "who", "can", "could", "does", "did", "push", "delay", "snooze", "turn", "switch", "mute", "timer", "reminder", "alarm", "and", "then", "to", "if", "every", "all",
    "any", "wake", "wake-up", "screen", "lock", "use",
];
const RANGE: &str = "A reminder can be from 1 minute to 400 days away, in whole minutes.";
/// A day, in minutes. Omarchy's own command is for less.
const DAY: f64 = 1440.0;
const LONGEST: f64 = 400.0 * DAY;
const OTHERS: &str = "Makase can only remind you, on this computer. Start with \"remind me\".";
const LATER: &str = "Makase can remind you later, but it cannot do this at a later time.";
const ONCE: &str = "A reminder comes once. Makase cannot repeat it or keep to a schedule.";
/// The length of a pomodoro.
const POMODORO: f64 = 25.0;

#[derive(Debug, Clone, PartialEq)]
struct Set {
    minutes: f64,
    text: String,
}

/// The words of a request, with the marks between them.
struct Words {
    typed: Vec<String>,
    /// In small letters and without marks.
    read: Vec<String>,
    /// A comma or another mark stands behind it.
    stops: Vec<bool>,
}

impl Words {
    fn of(request: &str) -> Words {
        let mut words = Words {
            typed: Vec::new(),
            read: Vec::new(),
            stops: Vec::new(),
        };
        for word in request.split_whitespace() {
            let bare = close_edge(open_edge(word)).trim_end_matches(['?', ':']);
            if !bare.chars().any(char::is_alphanumeric) {
                // A dash on its own is a mark.
                if let Some(stop) = words.stops.last_mut() {
                    *stop = true;
                }
                continue;
            }
            // "At 5ish" is at 5, and the plan shows the time.
            let about = bare.strip_suffix("ish").filter(|time| time.ends_with(|c: char| c.is_ascii_digit()));
            words.typed.push(about.unwrap_or(word).into());
            let small = clock::plain(about.unwrap_or(bare)).replace('\u{2019}', "'");
            // "Set a remidner for 3pm".
            words.read.push(if is_slip(&small, &["reminder"]) { "reminder".into() } else { small });
            words.stops.push(word.ends_with([',', '.', ';', ':', '!', '?', '-']));
        }
        words
    }

    /// The same without the courtesy around it. "Tell me" counts as that in front of a
    /// question, and here it does not.
    fn bare(self) -> Words {
        if self.head(0).is_some() {
            return self;
        }
        let all: Vec<&str> = self.read.iter().map(String::as_str).collect();
        let bare = reader::bare(&all)[0].words;
        let start = (0..all.len()).find(|at| all[*at..].starts_with(bare)).unwrap_or(0);
        self.part(start, start + bare.len())
    }

    fn part(&self, start: usize, end: usize) -> Words {
        Words {
            typed: self.typed[start..end].to_vec(),
            read: self.read[start..end].to_vec(),
            stops: self.stops[start..end].to_vec(),
        }
    }

    /// The same with other words from `start` to `end`.
    fn put(&self, start: usize, end: usize, new: &[&str]) -> Words {
        let mut words = self.part(0, self.len());
        let stop = end > 0 && self.stops[end - 1];
        words.typed.splice(start..end, new.iter().map(|word| word.to_string()));
        words.read.splice(start..end, new.iter().map(|word| word.to_string()));
        words.stops.splice(start..end, new.iter().map(|_| false));
        if let Some(last) = (start + new.len()).checked_sub(1).filter(|_| stop) {
            words.stops[last] = true;
        }
        words
    }

    fn len(&self) -> usize {
        self.read.len()
    }

    fn at(&self, at: usize) -> &str {
        self.read.get(at).map_or("", String::as_str)
    }

    fn is_one(&self, at: usize, list: &[&str]) -> bool {
        list.contains(&self.at(at))
    }

    /// Where the longest of `list` ends that starts at word `at`.
    fn eat(&self, at: usize, list: &[&str]) -> Option<usize> {
        let fits = |one: &&&str| one.split(' ').enumerate().all(|(ahead, word)| self.at(at + ahead) == word);
        list.iter().filter(fits).map(|one| at + one.split(' ').count()).max()
    }

    fn head(&self, at: usize) -> Option<usize> {
        // "Remid me" and "remider".
        let slipped = is_slip(self.at(at), &["remind", "reminder"]).then_some(());
        let slipped = slipped.and_then(|()| match self.at(at + 1) {
            "me" => Some(at + 2),
            _ => None,
        });
        let end = self.eat(at, HEADS).or(slipped)?;
        // "Warn me when it gets late" has no time behind it, and neither has this.
        Some(end + usize::from(self.is_one(end, &["again"])))
    }

    fn stops_before(&self, at: usize) -> bool {
        at == 0 || self.stops.get(at - 1).copied().unwrap_or(true)
    }

    /// The words from `start` to `end` as they were typed, without the last mark.
    fn text(&self, start: usize, end: usize) -> String {
        let text = self.typed[start..end].join(" ");
        text.trim_end_matches([',', ';', ':', ' ']).trim_matches('"').into()
    }

    /// A length of time at word `at`, and where it ends.
    fn length(&self, at: usize) -> Option<(f64, usize)> {
        // Who says this does not count them, and the plan shows the number.
        if let Some(end) = self.eat(at, &["a few minutes", "few minutes", "a few mins"]) {
            return Some((5.0, end));
        }
        if let Some(end) = self.eat(at, &["a few hours", "few hours"]) {
            return Some((180.0, end));
        }
        if let Some(end) = self.eat(
            at,
            &["one quarter of hour", "a quarter of hour", "quarter of hour", "one quarter of an hour", "one quarter hour"],
        ) {
            return Some((15.0, end));
        }
        if let Some(end) = self.eat(at, &["half hour", "one half hour", "half of hour"]) {
            return Some((30.0, end));
        }
        (at + 1..=self.len().min(at + 7)).rev().find_map(|end| {
            // "An hour, 30 pushups" ends at the comma.
            let breaks = self.stops[at..end - 1].iter().any(|stop| *stop);
            let text = self.read[at..end].join(" ");
            length_of(&text).filter(|_| !breaks).map(|minutes| (minutes, end))
        })
    }

    /// "In 40" is minutes, if nothing behind it is counted.
    fn number(&self, at: usize) -> Option<(f64, usize)> {
        let end = (at + 1..=self.len().min(at + 2)).rev().find_map(|end| {
            let words = &self.read[at..end];
            let counts = !["a", "an", "few"].contains(&words[0].as_str()) && !words.iter().any(|word| word.contains(':'));
            length_of(&format!("{} minutes", words.join(" "))).filter(|_| counts).map(|minutes| (minutes, end))
        });
        end.filter(|(_, end)| self.ends(*end) || self.eat(*end, LINKS).is_some() || self.is_one(*end, &["then", "please"]))
    }

    fn ends(&self, at: usize) -> bool {
        at >= self.len() || self.stops_before(at)
    }
}

/// What the parts of a request are read with.
struct Reader<'a> {
    words: &'a Words,
    now: (u32, u32),
    /// Minutes on the clock as minutes that pass.
    passing: &'a dyn Fn(u32) -> u32,
}

impl Reader<'_> {
    fn clock(&self, at: usize) -> Option<(f64, usize)> {
        // In "at 7 remind me" and "at 5 if it rains" the 7 and the 5 are no numbers of
        // something, so the time is read without what comes behind it.
        let cut = (at + 1..self.words.len()).find(|at| self.words.is_one(*at, &["if", "unless"]) || self.words.head(*at).is_some());
        let cut = cut.unwrap_or(self.words.len());
        let typed: Vec<&str> = self.words.typed[..cut].iter().map(String::as_str).collect();
        let (minutes, end) = clock::time_at(&self.words.read[..cut], &typed, at, self.now)?;
        Some((f64::from((self.passing)(minutes)), end))
    }

    /// "In 20 minutes", "at 5", "5 minutes before 10:30" or "when it's noon", and where
    /// it ends. `bare` is for a place where a length stands alone: "timer 5 minutes".
    fn when(&self, start: usize, bare: bool) -> Option<(f64, usize)> {
        let (minutes, end) = self.when_bare(start, bare)?;
        let more = &["sharp", "on the dot", "at the latest", "exactly", "or so", "at most"];
        Some((minutes, self.words.eat(end, more).unwrap_or(end)))
    }

    fn when_bare(&self, start: usize, bare: bool) -> Option<(f64, usize)> {
        let words = self.words;
        const LEADS: &[&str] = &["in", "after", "within", "for", "of", "to", "from", "with", "on"];
        const SOME: &[&str] = &["about", "around", "roughly", "approximately", "exactly", "just", "another", "like", "say", "the next"];
        let lead = words.at(start);
        let has_lead = LEADS[..3].contains(&lead) || bare && LEADS.contains(&lead);
        let mut at = start + usize::from(has_lead);
        at = words.eat(at, SOME).filter(|_| has_lead || bare).unwrap_or(at);
        if let Some((minutes, end)) = words.length(at) {
            if let Some(time) = words
                .eat(end, &["before", "ahead of", "prior to", "until", "till", "to"])
                .filter(|_| words.is_one(end, &["before", "ahead", "prior"]))
            {
                let (until, end) = self.clock(time).or_else(|| self.behind_at(time))?;
                return Some(((until - minutes).max(0.0), end));
            }
            let from_now = words.eat(end, &["from now"]);
            if has_lead || bare || from_now.is_some() {
                return Some((minutes, from_now.unwrap_or(end)));
            }
            return None;
        }
        // "Ping me 5 before 12".
        let early = words.at(at).parse::<f64>().ok().filter(|_| words.is_one(at + 1, &["before"]));
        if let Some((early, (until, end))) = early.zip(self.behind_at(at + 2)) {
            return Some(((until - early).max(0.0), end));
        }
        if let Some((minutes, end)) = words.number(at).filter(|_| has_lead && ["in", "after", "for"].contains(&lead)) {
            return Some((minutes, end));
        }
        const SHOWS: &[&str] = &[
            "when it's",
            "when its",
            "when it is",
            "when the clock says",
            "once it's",
            "once it is",
            "as soon as it's",
            "when it turns",
            "when it hits",
        ];
        if let Some(at) = words.eat(start, SHOWS) {
            return self.behind_at(at);
        }
        if let Some(end) = words.eat(start, &["at the top of the hour", "at the top of the next hour", "at the next full hour", "on the hour"]) {
            return Some((f64::from(60 - self.now.0 % 60), end));
        }
        // "Reminder 17:45 gym".
        let is_time = |word: &str| word.contains(':') || word.starts_with(|c: char| c.is_ascii_digit()) && word.ends_with('m');
        self.clock(start)
            .or_else(|| self.behind_at(start).filter(|_| lead.contains(':') || bare && is_time(lead)))
            .or_else(|| self.morning(start))
    }

    /// "Tomorrow morning" alone is 9. The plan shows the time. One that comes later in
    /// the request is the better one.
    fn morning(&self, start: usize) -> Option<(f64, usize)> {
        const DAY: u32 = 24 * 60;
        let end = self.words.eat(start, &["tomorrow morning"])?;
        let minutes = DAY + 9 * 60 - self.now.0;
        let is_said = (end..self.words.len()).any(|at| self.clock(at).is_some());
        (!is_said).then(|| (f64::from((self.passing)(minutes)), end))
    }

    /// A time of day as if "at" stood in front of it.
    fn behind_at(&self, at: usize) -> Option<(f64, usize)> {
        let words = self.words;
        let typed: Vec<&str> = ["at"].into_iter().chain(words.typed[at.min(words.len())..].iter().map(String::as_str)).collect();
        let read: Vec<String> = ["at".to_string()].into_iter().chain(words.read[at.min(words.len())..].iter().cloned()).collect();
        let (minutes, end) = clock::time_at(&read, &typed, 0, self.now)?;
        Some((f64::from((self.passing)(minutes)), at + end - 1))
    }

    /// The text from word `at` to the end. `loose` is for a place where it may stand
    /// without a link.
    fn text(&self, at: usize, loose: bool) -> Option<String> {
        let words = self.words;
        let mut at = at;
        while let Some(end) = words.eat(at, &["please", "pls", "thanks", "for me"]) {
            at = end;
        }
        if at >= words.len() {
            return Some(String::new());
        }
        // "Remind me at 4 if Sam has not called": the reminder comes in any case, and says
        // what to look at.
        if ["if", "unless"].contains(&words.at(at)) && words.len() > at + 2 {
            return Some(words.text(at, words.len()));
        }
        let linked = words.eat(at, LINKS);
        if linked.is_none() && (!loose && !words.stops_before(at) || words.is_one(at, NO_TEXT)) {
            return None;
        }
        let start = linked.unwrap_or(at);
        if start >= words.len() || words.length(start).is_some_and(|(_, end)| end == words.len()) || self.clock(start).is_some_and(|(_, end)| end == words.len()) {
            return None;
        }
        // "5 minutes for 3" is nothing to read.
        let is_word = |word: &String| word.chars().any(char::is_alphabetic);
        words.read[start..].iter().any(is_word).then(|| words.text(start, words.len()))
    }

    /// "Ping me in 25 to call Sam", and "remind me to call Sam at 5".
    fn head_first(&self) -> Option<Set> {
        let words = self.words;
        let end = words.head(0)?;
        // "Tell me when 20 minutes are up".
        if let Some(at) = words.eat(end, &["when", "once", "after", "as soon as"]) {
            let at = words.eat(at, &["the", "my"]).unwrap_or(at);
            let over = &[
                "are up",
                "is up",
                "are over",
                "is over",
                "are done",
                "is done",
                "have passed",
                "has passed",
                "passed",
                "are gone",
                "up",
                "have gone by",
                "are through",
            ];
            if let Some((minutes, end)) = words.length(at) {
                if words.eat(end, over) == Some(words.len()) {
                    return Some(Set { minutes, text: String::new() });
                }
            }
        }
        // "Reminder: 20 min, stretch" and "set a reminder for 5 minutes".
        let rings = words.at(end - 1) == "reminder";
        if let Some((minutes, at)) = self.when(end, rings) {
            let loose = rings || words.at(0).starts_with("remi");
            return self.text(at, loose).map(|text| Set { minutes, text });
        }
        let forgets = words.is_one(end - 1, &["forget", "remember"]);
        let start = words.eat(end, &["to", "about", "that", "of"]).or(forgets.then_some(end))?;
        // The time is at the end, and the longest one counts.
        (start + 1..words.len()).find_map(|at| {
            let (minutes, _) = self.when(at, false).filter(|(_, end)| *end == words.len())?;
            Some(Set {
                minutes,
                text: words.text(start, at),
            })
        })
    }

    /// "In 10 minutes remind me to call Sam", and "20 minutes, then tell me".
    fn time_first(&self) -> Option<Set> {
        let words = self.words;
        let (minutes, mut at) = self.when(0, true).filter(|_| !words.is_one(0, &["for", "of", "to", "from", "with", "on"]))?;
        while let Some(end) = words.eat(at, &["and", "then", "please"]) {
            at = end;
        }
        let end = words.head(at)?;
        self.text(end, true).map(|text| Set { minutes, text })
    }

    /// "Set a 20 minute timer for the roast", "egg timer 6 minutes" and "pomodoro".
    fn timer(&self) -> Option<Set> {
        let words = self.words;
        let set = words.eat(0, SETS).unwrap_or(0);
        let mut at = set;
        while let Some(end) = words.eat(at, ARTICLES) {
            at = end;
        }
        let named = |minutes: f64, name: String, at: usize| {
            let text = self.text(at, true)?;
            let text = if text.is_empty() { name } else { text };
            Some(Set { minutes, text })
        };
        let rest = |ring: usize| if words.at(ring - 1) == "pomodoro" { "take a break".to_string() } else { String::new() };
        if let Some((minutes, end)) = words.length(at) {
            let ring = words.eat(end, RINGS)?;
            return named(minutes, rest(ring), ring);
        }
        // Up to three words say what it is for.
        let (start, ring) = (at..words.len().min(at + 4)).find_map(|end| Some((end, words.eat(end, RINGS)?)))?;
        if words.read[at..start]
            .iter()
            .any(|word| NO_NAME.contains(&word.as_str()) || word.starts_with(|c: char| c.is_ascii_digit()))
        {
            return None;
        }
        let name = if start > at { words.text(at, start) } else { rest(ring) };
        let ring = words.eat(ring, &["session", "clock"]).unwrap_or(ring);
        // "A timer that rings in 11 minutes".
        let ring = words.eat(ring, &["that rings", "that goes off", "that ends", "to ring", "to go off"]).unwrap_or(ring);
        if words.at(ring - 1) == "pomodoro" && ring == words.len() || words.is_one(ring - 1, &["session"]) && ring == words.len() {
            return Some(Set { minutes: POMODORO, text: name });
        }
        let counted = || words.number(ring + usize::from(words.at(ring) == "for"));
        if let Some((minutes, end)) = self.when(ring, true).or_else(counted) {
            return named(minutes, name, end);
        }
        // "Timer for the cake, 35 minutes".
        let start = words.eat(ring, LINKS).or(words.stops_before(ring).then_some(ring)).filter(|_| name.is_empty())?;
        let end = (start + 1..words.len().min(start + 6)).find(|at| self.when(*at, true).is_some_and(|(_, end)| end == words.len()))?;
        let says_more = |word: &String| NO_NAME.contains(&word.as_str()) || NO_TEXT.contains(&word.as_str());
        let (minutes, _) = self.when(end, true).filter(|_| !words.read[start..end].iter().any(says_more))?;
        Some(Set {
            minutes,
            text: words.text(start, end),
        })
    }

    /// "Pasta, 11 minutes" and "nap time, 40 minutes then beep".
    fn named(&self) -> Option<Set> {
        let words = self.words;
        let at = (1..words.len().min(4)).find(|at| words.stops_before(*at))?;
        let says_more = |word: &String| {
            let word = word.as_str();
            NO_NAME.contains(&word) || NO_TEXT.contains(&word) || reader::starts_an_order(word) || word.starts_with(|c: char| c.is_ascii_digit())
        };
        if words.read[..at].iter().any(says_more) {
            return None;
        }
        let (minutes, end) = words.length(at)?;
        let end = words
            .eat(end, &["then beep", "then ring", "and beep", "and ring", "timer", "please", "then tell me"])
            .unwrap_or(end);
        (end == words.len()).then(|| Set { minutes, text: words.text(0, at) })
    }

    /// "Time me for 2 minutes" and "a 20 minute nap, wake me".
    fn timed(&self) -> Option<Set> {
        let words = self.words;
        if let Some(at) = words.eat(0, &["time me for", "time me", "time", "time out", "can you time"]) {
            let (minutes, end) = words.length(at)?;
            let end = words.eat(end, &["for me"]).unwrap_or(end);
            return (end == words.len()).then_some(Set { minutes, text: String::new() });
        }
        const TAKES: &[&str] = &[
            "i want to",
            "i'm going to",
            "im going to",
            "i am going to",
            "i'll",
            "i will",
            "i'm gonna",
            "gonna",
            "going to",
            "going for",
            "taking",
            "i'm taking",
            "im taking",
            "take",
            "have",
            "a",
            "for",
            "need",
            "i need",
            "i'm having",
            "lie down for",
            "let me",
            "i'll",
            "sleep",
            "nap",
        ];
        let mut at = 0;
        while let Some(end) = words.eat(at, TAKES) {
            at = end;
        }
        let (minutes, end) = words.length(at)?;
        // "Let me sleep for 30 minutes, then wake me".
        let sleeps = words.read[..at].iter().any(|word| ["sleep", "nap"].contains(&word.as_str()));
        let end = words.eat(end, &["nap", "power nap", "snooze", "lie down", "rest"]).or(sleeps.then_some(end))?;
        let wakes = words.eat(
            end,
            &[
                "and wake me up",
                "wake me up",
                "wake me",
                "and wake me",
                "then wake me up",
                "then wake me",
                "wake me after",
                "wake me up after",
            ],
        )?;
        let wakes = words.eat(wakes, &["please", "then", "afterwards", "after that"]).unwrap_or(wakes);
        (wakes == words.len()).then(|| Set { minutes, text: "wake up".into() })
    }

    /// "I have a call at 2, remind me 10 minutes before".
    fn told_first(&self) -> Option<Set> {
        let words = self.words;
        let at = (2..words.len()).find(|at| (words.stops_before(*at) || words.at(at - 1) == "so") && words.head(*at).is_some())?;
        let end = words.head(at)?;
        let front = at - usize::from(words.at(at - 1) == "so");
        // "In 20 minutes I must leave, warn me".
        if let Some(set) = self
            .when(0, false)
            .or_else(|| self.behind_at(0))
            .and_then(|(minutes, at)| self.event(minutes, at, front, end))
        {
            return Some(set);
        }
        if words.is_one(0, NO_TEXT) {
            return None;
        }
        if let Some(set) = self.done_in(front, end) {
            return Some(set);
        }
        let (start, minutes) = self.ends_in_a_time(1, front)?;
        let has = &[
            "i have an",
            "i have a",
            "i have to",
            "i have",
            "i've got an",
            "i've got a",
            "i've got to",
            "i've got",
            "ive got a",
            "ive got",
            "i need to",
            "i must",
            "i should",
            "i gotta",
            "i got to",
            "we have a",
            "we have to",
            "we have",
            "we need to",
            "there is a",
            "there's a",
            "theres a",
            "there is",
            "there's",
            "the",
            "my",
            "i'm",
            "i am",
        ];
        let first = words.eat(0, has).filter(|first| *first < start).unwrap_or(0);
        // "My flight is at 9".
        let last = start - usize::from(start > first + 1 && words.is_one(start - 1, &["is", "are"]));
        let text = words.text(first, last);
        // "We meet at noon, remind me at half past eleven" has a time of its own.
        if let Some((minutes, _)) = self.when(end, false).filter(|(_, ends)| *ends == words.len()) {
            return Some(Set { minutes, text });
        }
        let early = match words.length(end) {
            _ if end == words.len() => 0.0,
            Some((early, end)) => {
                let end = words.eat(
                    end,
                    &["before", "before that", "before it", "earlier", "ahead", "in advance", "beforehand", "early", "before then"],
                )?;
                (end == words.len()).then_some(early)?
            }
            None => return None,
        };
        Some(Set {
            minutes: (minutes - early).max(0.0),
            text,
        })
    }

    /// An event from word `at` to `front` that comes in so many minutes, with "warn me"
    /// or "tell me five minutes before" behind it, which ends at `end`.
    fn event(&self, minutes: f64, at: usize, front: usize, end: usize) -> Option<Set> {
        let words = self.words;
        let at = words
            .eat(
                at,
                &[
                    "i have to",
                    "i must",
                    "i need to",
                    "i should",
                    "i gotta",
                    "i've got to",
                    "we have to",
                    "we must",
                    "the",
                    "my",
                ],
            )
            .unwrap_or(at);
        let names = at < front && !words.is_one(at, NO_TEXT) && !words.is_one(at, NO_NAME);
        let early = match words.length(end) {
            _ if end == words.len() || words.eat(end, &["then", "about it", "please"]) == Some(words.len()) => 0.0,
            Some((early, end)) => words
                .eat(end, &["before", "before that", "before it", "earlier", "ahead", "in advance", "early"])
                .filter(|end| *end == words.len())
                .map(|_| early)?,
            None => return None,
        };
        names.then(|| Set {
            minutes: (minutes - early).max(0.0),
            text: words.text(at, front),
        })
    }

    /// Where a time starts between `start` and `end` that reaches the end.
    fn ends_in_a_time(&self, start: usize, end: usize) -> Option<(usize, f64)> {
        (start..end).find_map(|at| self.when(at, false).filter(|(_, ends)| *ends == end).map(|(minutes, _)| (at, minutes)))
    }

    /// "The dough needs 45 minutes, tell me when it's done".
    fn done_in(&self, front: usize, head: usize) -> Option<Set> {
        let words = self.words;
        let at = (1..front).find(|at| words.is_one(*at, &["needs", "need", "takes", "take"]))?;
        let (minutes, _) = words.length(at + 1).filter(|(_, end)| *end == front)?;
        let end = words.eat(head, &["when it's", "when its", "when it is", "when they're", "when they are", "once it's", "once it is"])?;
        let end = words.eat(end, &["done", "ready", "over", "finished", "up", "time"])?;
        let start = words.eat(0, ARTICLES).unwrap_or(0);
        (end == words.len() && start < at).then(|| Set {
            minutes,
            text: words.text(start, at),
        })
    }

    /// "If Sam has not called by 4 remind me to call him". Nothing here can tell whether
    /// he has, so the reminder comes at 4 and says to look.
    fn on_condition(&self) -> Option<Set> {
        let words = self.words;
        if !words.is_one(0, &["if", "unless"]) {
            return None;
        }
        let at = (3..words.len()).find(|at| words.head(*at).is_some())?;
        let end = words.head(at)?;
        let (minutes, front, rest) = match self.ends_in_a_time(2, at) {
            Some((front, minutes)) => (minutes, front, end),
            None => {
                let (minutes, rest) = self.when(end, false)?;
                (minutes, at, rest)
            }
        };
        let what = Some(self.text(rest, false)?).filter(|what| !what.is_empty());
        let only = words.text(0, front);
        Some(Set {
            minutes,
            text: what.map_or(only.clone(), |what| format!("{what}, {}{}", only[..1].to_lowercase(), &only[1..])),
        })
    }

    /// "Remind me at 4 to call Sam and at 5 to call Ana".
    fn each_with_a_time(&self) -> Option<Vec<Set>> {
        let words = self.words;
        words.head(0)?;
        (2..words.len()).find_map(|at| {
            let start = words.eat(at, &["and then", "and", "then", "plus"]).or(words.stops_before(at).then_some(at))?;
            let start = words.eat(start, &["again"]).unwrap_or(start);
            // The second part has a time of its own in front.
            let is_led = words.is_one(start, &["in", "at", "after"]) && self.when(start, false).is_some();
            if !is_led && words.head(start).is_none() {
                return None;
            }
            let front = words.part(0, at);
            let mut first = Reader { words: &front, ..*self }.one()?;
            let mut rest = words.part(start, words.len());
            if is_led {
                for (place, word) in ["remind", "me"].into_iter().enumerate() {
                    rest.typed.insert(place, word.into());
                    rest.read.insert(place, word.into());
                    rest.stops.insert(place, false);
                }
            }
            let rest = Reader { words: &rest, ..*self };
            let others = rest.each_with_a_time().or_else(|| rest.one().map(|set| vec![set]))?;
            // "In 10 minutes and in 20 minutes to check the oven" is one text for both.
            if first.text.is_empty() {
                first.text = others[0].text.clone();
            }
            Some([vec![first], others].concat()).filter(|sets| sets.len() < 6)
        })
    }

    fn one(&self) -> Option<Set> {
        self.head_first()
            .or_else(|| self.on_condition())
            .or_else(|| self.time_first())
            .or_else(|| self.timer())
            .or_else(|| self.timed())
            .or_else(|| self.told_first())
    }

    /// "Screen time: 30 minutes then tell me" has its text in front.
    fn titled(&self) -> Option<Set> {
        let words = self.words;
        let at = (1..words.len().min(5)).find(|at| words.typed[at - 1].ends_with(':'))?;
        if words.read[..at].iter().any(|word| NO_TEXT.contains(&word.as_str())) {
            return None;
        }
        let rest = words.part(at, words.len());
        let set = Reader { words: &rest, ..*self }.one()?;
        set.text.is_empty().then(|| Set { text: words.text(0, at), ..set })
    }

    /// Several timers: "set two timers, 5 minutes and 10 minutes", and "timer 5 min for
    /// tidying up, then 10 for teeth", where the second starts when the first is over.
    fn several(&self) -> Option<Vec<Set>> {
        let words = self.words;
        const LEAD: &[&str] = &[
            "set",
            "start",
            "make",
            "give",
            "me",
            "run",
            "do",
            "two",
            "three",
            "2",
            "3",
            "both",
            "a",
            "an",
            "the",
            "for",
            "of",
            "with",
            "and",
            "timer",
            "timers",
            "countdown",
            "countdowns",
            "reminder",
            "reminders",
            "pomodoro",
            "remind",
            "one",
            "please",
        ];
        // "Two timers, 5 minutes" has a number that is no length.
        let is_pomodoro = words.read.iter().take(4).any(|word| word == "pomodoro");
        let first = (0..words.len()).find(|at| {
            is_pomodoro && words.at(*at).parse::<u32>().is_ok()
                || words.length(*at).is_some()
                // "Two timers, 6 and 9 minutes".
                || words.at(*at).parse::<u32>().is_ok() && words.at(at + 1) == "and"
                || words.number(*at).is_some() && !words.is_one(at + 1, &["timers", "reminders", "countdowns"]) && at + 1 < words.len()
        })?;
        let lead = &words.read[..first];
        if !lead.iter().all(|word| LEAD.contains(&word.as_str()) || word == "in") {
            return None;
        }
        // "An hour and ten minutes" is one length, if the request does not count two.
        let counts_two = lead
            .iter()
            .any(|word| ["two", "three", "2", "3", "both", "timers", "reminders", "countdowns"].contains(&word.as_str()));
        let one_ends = words.length(first).map_or(first, |(_, end)| end);
        let is_named = lead
            .iter()
            .any(|word| ["timer", "timers", "countdown", "countdowns", "reminder", "reminders", "pomodoro", "remind"].contains(&word.as_str()));
        // Where a part starts, and whether it waits for the one before.
        let mut starts = vec![(first, false)];
        for at in first + 1..words.len() {
            let joins = |at: usize| words.is_one(at, &["and", "then", "&", "plus", "followed"]);
            if !joins(at) && !words.stops_before(at) || joins(at - 1) || !counts_two && at < one_ends {
                continue;
            }
            let mut start = at;
            let mut waits = false;
            while words.is_one(
                start,
                &[
                    "and", "then", "&", "plus", "followed", "by", "a", "another", "one", "timer", "for", "in", "set", "start", "after", "that", "the", "second",
                ],
            ) {
                waits |= words.is_one(start, &["then", "followed", "after"]);
                start += 1;
            }
            let counts = words.length(start).is_some() || words.read.get(start).is_some_and(|word| word.len() < 4 && word.bytes().all(|byte| byte.is_ascii_digit()));
            if counts {
                starts.push((start, waits));
            }
        }
        if starts.len() < 2 || starts.len() > 5 || !is_named && !starts[1..].iter().all(|(_, waits)| *waits) {
            return None;
        }
        // "Remind me in 10 minutes to buy 2 apples and 3 for Tom" has one time.
        if lead.iter().any(|word| word == "remind") && starts[1..].iter().any(|(start, _)| words.length(*start).is_none()) {
            return None;
        }
        // In "1 and 2 hours" the 1 is an hour, too.
        let is_long = words.read.iter().any(|word| word.contains("hour") || word.ends_with("hr") || word.ends_with("hrs"));
        let bare = starts.iter().filter(|(start, _)| words.length(*start).is_none()).count();
        let is_apart = starts.windows(2).any(|two| two[1].0 > two[0].0 + 2);
        if is_long && bare > 0 && (is_apart || bare + 1 < starts.len()) {
            return None;
        }
        // "Remind me in 10 minutes to buy 2 apples and 3 for Tom" counts apples.
        if bare > 0 && starts[0].0 + 2 < starts[1].0 && lead.iter().any(|word| word == "remind") {
            return None;
        }
        let unit = if is_long { 60.0 } else { 1.0 };
        let (mut sets, mut before) = (Vec::<Set>::new(), 0.0);
        for (n, (start, waits)) in starts.iter().enumerate() {
            let next = starts.get(n + 1).map_or(words.len(), |(next, _)| *next);
            // What joins it to the next one is no part of it.
            let small = |word: &str| {
                [
                    "and", "then", "&", "plus", "followed", "by", "a", "another", "one", "timer", "for", "in", "set", "start", "after", "that", "the", "second",
                ]
                .contains(&word)
            };
            let end = (*start + 1..=next).rev().find(|end| n + 1 == starts.len() || !small(words.at(end - 1)))?;
            let part = words.part(*start, end);
            let reader = Reader { words: &part, ..*self };
            let count = || {
                let n: f64 = part.at(0).parse().ok()?;
                Some((n * unit, 1))
            };
            let (minutes, at) = part.length(0).or_else(count)?;
            let at = part.eat(at, RINGS).unwrap_or(at);
            let at = part.eat(at, &["remind me", "tell me"]).unwrap_or(at);
            let text = reader.text(at, true)?;
            if text.split(' ').count() > 5 {
                return None;
            }
            let minutes = if *waits { before + minutes } else { minutes };
            before = minutes;
            sets.push(Set { minutes, text });
        }
        Some(sets)
    }
}

fn read_at(request: &str, now: (u32, u32), passing: &dyn Fn(u32) -> u32) -> Option<Vec<Set>> {
    let words = Words::of(request);
    if words.read.iter().any(|word| AGAIN.contains(&word.as_str())) {
        return None;
    }
    let words = words.bare();
    if words.len() == 0 || words.len() > 40 {
        return None;
    }
    let reader = Reader { words: &words, now, passing };
    let sets = reader
        .several()
        .or_else(|| reader.each_with_a_time())
        .or_else(|| reader.one().or_else(|| reader.titled()).or_else(|| reader.named()).map(|set| vec![set]))?;
    // "20 min timer for the rice, 35 for the chicken" is no text with a number in it, and
    // "a second one" is no second.
    let counts = |set: &Set| set.text.contains(|c: char| c.is_ascii_digit());
    if sets.len() == 1 && counts(&sets[0]) || sets.iter().any(|set| set.minutes < 1.0) {
        let one = |part: &String| read_at(part, now, passing).filter(|sets| sets.len() == 1)?.pop();
        let each = reader::each_timed(request).and_then(|each| each.iter().map(one).collect::<Option<Vec<Set>>>());
        return Some(each.unwrap_or(sets));
    }
    Some(sets)
}

/// A reminder on another day: "remind me on friday at 2pm to send the invoice", and
/// "remind me tomorrow to call Sam", which has no hour. The plan shows the time.
fn dated(request: &str, now: (u32, u32)) -> Option<Set> {
    const DAY: u32 = 24 * 60;
    let words = Words::of(request).bare();
    // "On mondays" comes more than once. "Every" alone may be in the text.
    let repeats = |word: &String| {
        ["daily", "weekly", "hourly", "nightly", "monthly", "everyday", "weekdays", "weekends"].contains(&word.as_str()) || word.ends_with("days") && AGAIN.contains(&word.as_str())
    };
    let again = (0..words.len()).any(|at| words.is_one(at, &["every", "each"])) || words.read.iter().any(repeats);
    let asks = (0..words.len()).any(|at| words.head(at).is_some() || words.is_one(at, &["reminder", "alarm"]));
    if again || !asks || words.len() > 40 {
        return None;
    }
    let soon = || {
        let at = (0..words.len()).find(|at| words.is_one(*at, &["tomorrow", "tonight"]) || words.eat(*at, &["this evening", "this afternoon", "later today"]).is_some())?;
        let (ahead, part, end) = match words.at(at) {
            "tomorrow" => match words.at(at + 1) {
                part @ ("morning" | "afternoon" | "evening" | "night") => (1, Some(part), at + 2),
                _ => (1, None, at + 1),
            },
            "tonight" => (0, Some("evening"), at + 1),
            _ if words.at(at + 1) == "afternoon" => (0, Some("afternoon"), at + 2),
            _ => (0, Some("evening"), at + 2),
        };
        // "For tomorrow" and "about tomorrow's call".
        let start = at - usize::from(at > 0 && words.at(at - 1) == "for" && at > 1 && (words.is_one(at - 2, &["reminder", "alarm", "me"])));
        let ends = words.ends(end) || words.is_one(end, LINKS) || words.head(end).is_some() || words.is_one(end, &["please", "at", "by", "around"]);
        // "Tonight" is 8 o'clock here, and at nine the box asks.
        let part = part.map(|part| if part == "morning" || part == "afternoon" || part == "night" { part } else { "evening" });
        ends.then_some(clock::Date {
            start,
            end,
            ahead,
            part: part.and_then(|part| ["morning", "afternoon", "evening", "night"].into_iter().find(|one| *one == part)),
            counts: false,
        })
    };
    let dates = clock::dates(&words.read);
    let (date, is_soon) = match dates[..] {
        [date]
            if !words.read.iter().any(|word| ["tonight", "today", "tomorrow"].contains(&word.as_str())) || words.read[date.start..date.end].contains(&"tomorrow".to_string()) =>
        {
            (date, false)
        }
        [] => (soon()?, true),
        _ => return None,
    };
    let gets_up = words.read.iter().any(|word| ["alarm", "wake"].contains(&word.as_str()));
    let from = date.from(gets_up);
    let identity = |minutes: u32| minutes;
    let one = |words: &Words, now: u32| {
        let reader = Reader {
            words,
            now: (now, 0),
            passing: &identity,
        };
        reader.one().or_else(|| reader.titled())
    };
    let rest = words.put(date.start, date.end, &[]);
    // "In 20 minutes to book Friday" has its time already.
    if (0..rest.len()).any(|at| rest.is_one(at, &["in", "after"]) && rest.length(at + 1).is_some()) {
        return None;
    }
    let reader = Reader {
        words: &rest,
        now: (from, 0),
        passing: &identity,
    };
    let times = |from: usize, to: usize| (from..to).any(|at| reader.when(at, false).is_some());
    let minute = match one(&rest, from) {
        // "At 5 about the meeting on friday" is at 5 today.
        // `all_at` has these, if the text names no day of its own.
        Some(_) if is_soon && !words.read.iter().any(|word| AGAIN.contains(&word.as_str())) => return None,
        Some(set) => {
            let link = (0..rest.len()).find(|at| rest.is_one(*at, &["to", "about", "that"])).unwrap_or(rest.len());
            if date.start > link && times(0, link) {
                return None;
            }
            (set.text, (from + set.minutes as u32) % DAY)
        }
        None if times(0, rest.len()) => return None,
        None => {
            let minute = if is_soon && date.ahead == 0 && date.part == Some("evening") {
                20 * 60
            } else {
                date.usual(now.0)
            };
            let time = format!("{:02}:{:02}", minute / 60, minute % 60);
            let set = one(&words.put(date.start, date.end, &["at", &time]), 0)?;
            (set.text, minute)
        }
    };
    let (text, minute) = minute;
    let wait = (date.ahead * DAY + minute).checked_sub(now.0).filter(|wait| *wait > 0)?;
    Some(Set { minutes: f64::from(wait), text })
}

/// The same, and "20 min timer for the rice, 35 for the chicken" as two. In one piece
/// the second is in the text of the first.
fn all_at(request: &str, now: (u32, u32), passing: &dyn Fn(u32) -> u32) -> Option<Vec<Set>> {
    let sets = read_at(request, now, passing)?;
    let each = || {
        let parts = reader::each_timed(request).filter(|_| sets.len() == 1)?;
        let all: Option<Vec<Vec<Set>>> = parts.iter().map(|part| read_at(part, now, passing)).collect();
        // "An hour and ten minutes" is one length.
        Some(all?.concat()).filter(|all| all[0].minutes == sets[0].minutes)
    };
    Some(each().unwrap_or(sets))
}

/// Whether a part of a text is an order of its own, as in "to call Sam and mute the
/// sound". Nobody can tell then whose it is, so the whole is left to the model.
fn has_an_order(text: &str, here: &Here) -> bool {
    let mut rest = text.to_string();
    for mark in [" and then ", " and ", " then ", ", ", "; ", ". ", " & ", " plus "] {
        rest = rest.replace(mark, "\n");
    }
    let now = clock::now().unwrap_or_default();
    rest.lines().skip(1).filter(|part| !part.trim().is_empty()).any(|part| {
        let first = part.split(' ').next().unwrap_or_default();
        reader::starts_an_order(first) || reader::read(part, here) != Read::No || read_at(part, now, &|minutes| minutes).is_some()
    })
}

/// "Remind Petra to send the file" is for somebody else.
fn is_for_another(request: &str) -> bool {
    let words: Vec<&str> = request.split_whitespace().skip_while(|word| word.eq_ignore_ascii_case("please")).collect();
    let [first, who, _, ..] = words[..] else { return false };
    // "Remind my brother to call", and "remind my at 5" is a slip.
    let is_kin = || {
        ["my", "our", "the", "his"].contains(&who.to_lowercase().as_str())
            && words.get(3).is_some_and(|word| ["to", "about", "that", "at", "in"].contains(word))
            && !NO_TEXT.contains(&words[2])
    };
    let is_name = || who.starts_with(char::is_uppercase) && who.chars().skip(1).all(char::is_lowercase) && who.len() > 2;
    let small = who.to_lowercase();
    let says_more = LINKS.contains(&small.as_str()) || NO_TEXT.contains(&small.as_str()) || ["me", "us", "myself", "tomorrow", "tonight"].contains(&small.as_str());
    first.eq_ignore_ascii_case("remind") && !says_more && (is_name() || is_kin() || ["him", "her", "them", "everyone", "everybody"].contains(&small.as_str()))
}

/// A question with no word for a reminder in it. What time or length it has is a part
/// of the question: "battery ok for a 2 hour movie?", "when I set a timer does it beep".
pub fn is_about_something_else(request: &str) -> bool {
    const ASKS: &[&str] = &[
        "when", "what", "what's", "whats", "how", "why", "where", "who", "which", "is", "are", "was", "does", "do", "did", "will", "would", "should", "am",
    ];
    let words = Words::of(request);
    // "Does it beep" is no "beep in 5".
    let heads = |at: usize| words.head(at).is_some_and(|end| at == 0 || end > at + 1);
    let sets = (0..words.len()).any(heads) || words.eat(0, SETS).is_some();
    let rings = words.read.iter().any(|word| RINGS.contains(&word.as_str()));
    !sets && (words.is_one(0, ASKS) && words.len() > 3 || request.trim_end().ends_with('?') && !rings)
}

/// "Turn on the night light at 7": an order that the cards know, and a time for it.
/// Gives the order alone.
fn order_for_later(request: &str, now: (u32, u32)) -> Option<String> {
    /// "Volume at 10" is no time.
    const MEASURED: &[&str] = &[
        "volume",
        "brightness",
        "size",
        "text",
        "font",
        "workspace",
        "scale",
        "zoom",
        "opacity",
        "transparency",
        "gaps",
        "warmth",
        "limit",
    ];
    let words = Words::of(request).bare();
    if words.len() < 3 || (0..words.len()).any(|at| words.head(at).is_some() || words.is_one(at, RINGS)) {
        return None;
    }
    let is_measured = (0..words.len()).any(|at| words.is_one(at, MEASURED));
    // "Show the clock in 24h" is a way to show the time.
    if words.read.iter().any(|word| word == "clock") && words.read.iter().any(|word| ["24h", "12h", "24", "12"].contains(&word.as_str())) {
        return None;
    }
    let is_when = |start: usize, end: usize| {
        let part = words.part(start, end);
        if is_measured && part.len() == 2 && part.at(1).bytes().all(|byte| byte.is_ascii_digit()) {
            return false;
        }
        let reader = Reader {
            words: &part,
            now,
            passing: &|minutes| minutes,
        };
        // "From 2 to 4".
        let spans = part.is_one(0, &["from", "between"]);
        let (from, led) = if spans {
            (reader.behind_at(1), true)
        } else {
            (reader.when(0, false), part.is_one(0, &["in", "at", "tonight", "tomorrow"]))
        };
        let until = |at: usize| reader.behind_at(part.eat(at, &["to", "until", "till", "and"])?).map(|(_, end)| end);
        let end = from.map(|(_, end)| until(end).filter(|_| spans).unwrap_or(end));
        led && end == Some(part.len())
    };
    let order = match (2..words.len().min(8)).rev().find(|end| is_when(0, *end)) {
        Some(end) => (end, words.len()),
        None => (0, (1..words.len()).find(|at| is_when(*at, words.len()))?),
    };
    Some(words.text(order.0, order.1)).filter(|text| !text.is_empty())
}

fn later(request: &str, now: (u32, u32), here: &Here) -> Option<String> {
    // "Show the clock in 24h" is about how it looks.
    let says = |list: &str| request.split_whitespace().any(|word| crate::request::in_list(list, &word.to_lowercase()));
    if says("clock format") && says("12h 24h 12hr 24hr 12 24") {
        return None;
    }
    let order = order_for_later(request, now)?;
    let first = order.split(' ').next().unwrap_or_default();
    let starts = reader::starts_an_order(first) || ["do", "don't", "dnd", "no", "silence"].contains(&first.to_lowercase().as_str());
    // An answer is for now, and "the time at 7" is a question of its own.
    let tells = |reading: &Reading| reading.card.is_some_and(|card| matches!(card.how, How::Tell(_)));
    // "Close everything" can ask a question of its own, and is no less an order.
    let acts = ["close", "open", "play", "stop", "pause", "mute", "unmute", "restart"].contains(&first.to_lowercase().as_str()) && order.contains(' ');
    let is_read = starts && matches!(reader::read(&order, here), Read::One(reading) if !tells(&reading));
    // Whether it can be done at all is not known here: "turn on the gizmo at 7".
    let turns = ["turn", "switch"].contains(&first.to_lowercase().as_str());
    match is_read || acts {
        true => Some(format!("{LATER} To do it now, type: {order}")),
        false => turns.then(|| LATER.into()),
    }
}

/// One part of a list that sets one reminder or one timer. What is between commas or
/// behind "and" has no other order in its text.
pub fn part(part: &str) -> Option<Reading> {
    let sets = read_at(part, clock::now()?, &clock::passing)?;
    let is_possible = sets.len() == 1 && (1.0..=1440.0).contains(&sets[0].minutes) && sets[0].minutes.fract() == 0.0;
    (is_possible && !is_for_another(part)).then(|| reading(&sets, Evidence::Likely))
}

/// A timer that nobody called one: "pasta, 11 minutes", "another for the potatoes,
/// 20 minutes" and "20 past 7 bath time give me a shout". The other words are its
/// text, and the plan is a guess.
pub fn unsaid(request: &str) -> Option<Reading> {
    let now = clock::now()?;
    let fits = |set: &Set| (1.0..=1440.0).contains(&set.minutes);
    // "10 minutes and another for 20".
    if request.contains(" another ") {
        let sets = all_at(&format!("set a timer for {request}"), now, &clock::passing);
        if let Some(sets) = sets.filter(|sets| sets.len() > 1 && sets.iter().all(fits)) {
            return Some(reading(&sets, Evidence::Guess));
        }
    }
    let set = unsaid_at(request, now, &clock::passing)?;
    // "Tea 4 minutes" can be little else, and the plan says what it is.
    let is_short = request.split_whitespace().count() < 5 && !set.text.contains(|c: char| c.is_ascii_digit());
    let evidence = if is_short { Evidence::Likely } else { Evidence::Guess };
    fits(&set).then(|| reading(&[set], evidence))
}

fn unsaid_at(request: &str, now: (u32, u32), passing: &dyn Fn(u32) -> u32) -> Option<Set> {
    // Any of these wants something else of a time, or asks.
    const OTHER: &str = "every each ago last until till before after ahead back forward left away long how what when if off down more less add extend extra longer cancel delete scrap forget \
        drop remove clear stop pause resume skip turn switch mute lock shut play open close show timer alarm move make change is are was has took takes lasts need needs have within only don't dont \
        not no keep put go from rewind restart sleep search find push snooze shutdown disturb quiet silence wait same again but block book order buy run send charge ban limit use allow download \
        record film watch wake remind reminder reminders size mode slept worked waited airplane";
    // What asks for a sound at the end of it, and what stands between.
    const CALLS: &str = "beep ring buzz shout ping tell say alert clock another countdown nudge remember";
    const AROUND: &str = "in and another 1 a an the for then beep ring buzz start clock give me shout tell let know ping please pls set its it's it done up now countdown alert say that to at about one of \
        nudge with also remember";
    let words = Words::of(request);
    let is_one = |at: usize, list: &str| crate::request::in_list(list, words.at(at));
    let any = |list: &str| (0..words.len()).any(|at| is_one(at, list));
    // "A 24 hour clock" is a way to show the time.
    if request.trim_end().ends_with('?') || any(OTHER) || any("clock") && any("12 24 12h 24h") {
        return None;
    }
    let calls = any(CALLS);
    let mut found: Vec<(usize, f64, usize)> = Vec::new();
    for at in 0..words.len() {
        // "Half an hour" has "an hour" in it.
        if let Some((minutes, end)) = words.length(at).filter(|_| found.last().is_none_or(|(.., end)| at >= *end)) {
            found.push((at, minutes, end));
        }
    }
    let reader = Reader { words: &words, now, passing };
    let (start, minutes, end) = match found[..] {
        [one] => one,
        [] if calls => (0..words.len()).find_map(|at| reader.behind_at(at).map(|(minutes, end)| (at, minutes, end)))?,
        _ => return None,
    };
    let text = |from: usize, to: usize| {
        let first = (from..to).find(|at| !is_one(*at, AROUND))?;
        let last = (from..to).rev().find(|at| !is_one(*at, AROUND))?;
        Some(words.text(first, last + 1))
    };
    let text = [text(0, start), text(end, words.len())].into_iter().flatten().collect::<Vec<_>>().join(" ");
    // With nothing that calls it has to be as short as a note, with the time at one end.
    let is_note = words.len() < 7 && !text.is_empty() && (start == 0 || end == words.len());
    ((calls || is_note) && text.split(' ').count() < 8 && cover::names_nothing(&text)).then_some(Set { minutes, text })
}

/// The reminder or the timers a request asks for. `Read::No` for any other.
pub fn read(request: &str, here: &Here) -> Read {
    if is_for_another(request) {
        return Read::Out(OTHERS.into());
    }
    let Some(now) = clock::now() else { return Read::No };
    // "In an hour every day" is no reminder in an hour.
    let front = |word: &&str| request.split_once(word).filter(|(front, _)| read_at(front.trim_end(), now, &clock::passing).is_some());
    if [" every ", " each ", " daily", " weekly", " hourly"].iter().any(|word| front(word).is_some()) && !request.contains(" to ") {
        return Read::Out(ONCE.into());
    }
    let on_a_day = || {
        let set = dated(request, now)?;
        let minutes = f64::from(clock::passing(set.minutes as u32));
        Some(vec![Set { minutes, ..set }])
    };
    let Some(sets) = on_a_day().or_else(|| all_at(request, now, &clock::passing)) else {
        if let Some(reading) = note_at(request, now, here) {
            return Read::One(reading);
        }
        return later(request, now, here).map_or(Read::No, Read::Out);
    };
    if sets.iter().any(|set| has_an_order(&set.text, here)) {
        return Read::No;
    }
    if sets.iter().any(|set| !(1.0..=LONGEST).contains(&set.minutes) || set.minutes.fract() != 0.0) {
        return Read::Out(RANGE.into());
    }
    Read::One(reading(&sets, Evidence::Likely))
}

/// "At half past six feed the cat", "5pm call mum" and "15 minutes from now: move the
/// car". Nobody said "remind", and what is left names nothing of this computer.
fn note_at(request: &str, now: (u32, u32), here: &Here) -> Option<Reading> {
    let words = Words::of(request).bare();
    let reader = Reader {
        words: &words,
        now,
        passing: &clock::passing,
    };
    // "At 9 take the pills" has the hour alone.
    let alone = || {
        let time = words.part(0, words.len().min(2));
        let minutes = Reader { words: &time, ..reader }.when(0, false).filter(|(_, end)| *end == 2)?.0;
        (words.at(0) == "at" && words.len() > 3).then_some((minutes, 2))
    };
    let found = reader.when(0, true).or_else(|| reader.behind_at(0)).or_else(alone);
    let (minutes, end) = found.filter(|_| !words.is_one(0, &["for", "of", "to", "from", "with", "on", "within"]))?;
    let text = words.text(end, words.len());
    let count = words.len() - end;
    // These go on away from the computer more often than on it.
    const AWAY: &[&str] = &["call", "feed", "move", "take", "pick", "bring", "get", "check", "start"];
    // "6pm football".
    let is_clock = words.at(0).contains(':') || words.at(0).ends_with('m') && words.at(0).starts_with(|c: char| c.is_ascii_digit());
    let calls = (0..words.len()).any(|at| words.head(at).is_some());
    let is_note = !calls
        && (if is_clock { 1..=6 } else { 2..=6 }).contains(&count)
        && !words.is_one(end, NO_TEXT)
        && (words.is_one(end, AWAY) || !words.is_one(end, NO_NAME))
        && !request.trim_end().ends_with('?');
    let is_ours = || {
        let is_away = words.is_one(end, AWAY);
        !is_away && (reader::starts_an_order(words.at(end)) || cover::cannot(&text, true).is_some()) || !cover::names_nothing(&text) || reader::read(&text, here) != Read::No
    };
    let fits = (1.0..=DAY).contains(&minutes) && minutes.fract() == 0.0;
    (is_note && fits && !is_ours()).then(|| reading(&[Set { minutes, text }], Evidence::Likely))
}

/// Whether the words fit one of the ways to say it that have a word of time more than
/// the plan shows: "when 20 minutes are up", and "a nap of 20 minutes, wake me after".
pub fn fits_whole(request: &str, actions: &[Action]) -> bool {
    let Some(now) = clock::now() else { return false };
    let words = Words::of(request).bare();
    let reader = Reader {
        words: &words,
        now,
        passing: &clock::passing,
    };
    let whole = || {
        let end = words.head(0).filter(|end| words.is_one(*end, &["when", "once", "after", "as"]))?;
        reader.head_first().filter(|set| set.text.is_empty() && end > 0)
    };
    let hours = || {
        let at = (1..words.len()).find(|at| words.is_one(*at, &["hours"]) && *at > 1 && words.at(at - 2) == "at")?;
        reader.head_first().filter(|_| at > 0)
    };
    let set = whole().or_else(|| reader.timed()).or_else(hours);
    set.is_some_and(|set| reading(&[set], Evidence::Likely).actions == actions)
}

fn reading(sets: &[Set], evidence: Evidence) -> Reading {
    let card = cards::find("remind.on");
    // Omarchy's command counts minutes, and that is no good for another week.
    let far = |set: &Set| {
        let at = crate::journal::now() + set.minutes as u64 * 60;
        let text = if set.text.is_empty() { "Reminder".to_string() } else { set.text.clone() };
        [(at - at % 60).to_string(), text]
    };
    if let ([set], Some(card)) = (sets, card.filter(|_| sets.iter().any(|set| set.minutes > DAY))) {
        let [at, text] = far(set);
        let says = at.parse().map_or_else(|_| at.clone(), timers::day_and_time);
        let values = vec![Value { id: at, says }, Value { id: text.clone(), says: text }];
        return Reading {
            card: Some(card),
            actions: vec![Action::Do {
                card: card.id.into(),
                with: values.iter().map(|value| value.id.clone()).collect(),
                on: None,
            }],
            title: cards::fill(card.title, card, &values),
            done: cards::fill(card.done, card, &values),
            values,
            evidence,
        };
    }
    let action = |set: &Set| {
        if set.minutes > DAY {
            return Action::Do {
                card: "remind.on".into(),
                with: far(set).to_vec(),
                on: None,
            };
        }
        let text = Some(set.text.clone()).filter(|text| !text.is_empty());
        Action::Cmd {
            argv: ["reminder".to_string(), set.minutes.to_string()].into_iter().chain(text).collect(),
        }
    };
    let actions: Vec<Action> = sets.iter().map(action).collect();
    let title = sets
        .iter()
        .map(|set| format!("Remind me in {}", spoken_minutes(set.minutes as u32)))
        .collect::<Vec<_>>()
        .join("\n");
    let done = match &actions[..] {
        [Action::Cmd { argv }] => timers::comes_at(argv).map_or_else(String::new, |comes| format!("The reminder is set. {comes}")),
        several => format!("{} reminders are set.", several.len()),
    };
    Reading {
        card: None,
        values: Vec::new(),
        actions,
        title,
        done,
        evidence,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;

    /// 14:46.
    const NOW: (u32, u32) = (14 * 60 + 46, 0);

    fn said(request: &str) -> String {
        let sets = all_at(request, NOW, &|minutes| minutes);
        let shown = |set: &Set| format!("{} {}", set.minutes, set.text).trim_end().to_string();
        sets.map_or("no".into(), |sets| sets.iter().map(shown).collect::<Vec<_>>().join("; "))
    }

    #[test]
    fn reminders_are_read_from_end_to_end() {
        for (request, wanted) in [
            ("remind me in 10 minutes to call Sam", "10 call Sam"),
            ("remind me to call Sam in 10 minutes", "10 call Sam"),
            ("in 10 minutes remind me to call Sam", "10 call Sam"),
            ("Remid me in 10 minutes to call Sam", "10 call Sam"),
            ("set a reminder for 5 minutes: polish the chimney", "5 polish the chimney"),
            ("15 minute reminder to unclog the sink", "15 unclog the sink"),
            ("reminder 45 min", "45"),
            ("reminder in 12 minutes", "12"),
            ("reminder: 20 min, stretch", "20 stretch"),
            ("ping me in 40", "40"),
            ("nudge me in a quarter of an hour", "15"),
            ("please give me a shout in 15 minutes", "15"),
            ("tell me when 20 minutes are up", "20"),
            ("in half an hour tell me to check the oven", "30 check the oven"),
            ("45 minutes then tell me", "45"),
            ("screen time: 30 minutes then tell me", "30 screen time"),
            ("20 minutes, then remind me to flip the bread", "20 flip the bread"),
            ("don't let me forget the washing in 40 minutes", "40 the washing"),
            ("remind me in about 2 hours to eat", "120 eat"),
            ("remind me in 1h20 to eat", "80 eat"),
            ("remind me 10 minutes from now to eat", "10 eat"),
            ("remind me in an hour please", "60"),
            ("remind me in a few minutes to check the soup", "5 check the soup"),
        ] {
            assert_eq!(said(request), wanted, "{request}");
        }
    }

    #[test]
    fn a_time_of_day_is_read_with_what_is_around_it() {
        for (request, wanted) in [
            ("remind me at 5pm to leave", "134 leave"),
            ("set a remidner for 5pm to leave", "134 leave"),
            ("remind me tmrw at 9 to run", "1094 run"),
            ("remind me 3:45 school run", "59 school run"),
            // 9 in the morning, unless the text has a time.
            ("remind me tomorrow morning to send the invoice", "1094 send the invoice"),
            ("remind me tomorrow morning at ten to run", "1154 run"),
            ("remind me at quarter to three to pick up Emil", "1439 pick up Emil"),
            ("remind me to call the bank at half past four", "104 call the bank"),
            ("remind me tomorrow at 9 to run", "1094 run"),
            ("remind me tmrw at 8 to bring my shoes", "1034 bring my shoes"),
            ("remind me at 745 to eat", "299 eat"),
            ("remind me at half 6 about parents evening", "224 parents evening"),
            ("remind me at 5ish to start cooking", "134 start cooking"),
            ("remind me at the top of the hour to stand up", "14 stand up"),
            ("let me know when it's 5 o'clock", "134"),
            ("tell me when it's half past three", "44"),
            ("give me a heads up 5 minutes before 10:30", "459"),
            ("warn me 15 minutes before 18:00", "179"),
            ("remind me 5 min before 3pm about the standup", "9 the standup"),
            ("i have a call at 4, remind me 10 minutes before", "64 call"),
            ("i need to leave at 5, remind me", "134 leave"),
            ("my flight is at 9pm, remind me 3 hours before", "194 flight"),
            ("we're meeting at 5, remind me at half past four", "104 we're meeting"),
            ("at 7 remind me to preheat the oven", "254 preheat the oven"),
            ("remind me at 5 if the parcel hasn't come", "134 if the parcel hasn't come"),
            ("reminder 17:45 gym", "179 gym"),
            ("set a reminder for 16:20, pick up the parcel", "94 pick up the parcel"),
        ] {
            assert_eq!(said(request), wanted, "{request}");
        }
    }

    #[test]
    fn a_note_with_a_time_is_a_timer() {
        let said = |request: &str| unsaid_at(request, NOW, &|minutes| minutes).map_or("no".into(), |set| format!("{} {}", set.minutes, set.text));
        for (request, wanted) in [
            ("pasta, 11 minutes", "11 pasta"),
            ("and another one for piano 30 min", "30 piano"),
            ("and another for the potatoes, 20 minutes", "20 potatoes"),
            ("nap time, 40 minutes then beep", "40 nap time"),
            ("15 minutes reading, start the clock", "15 reading"),
            ("half an hour for the cake and then ring", "30 cake"),
            ("20 past 7 bath time give me a shout", "274 bath time"),
        ] {
            assert_eq!(said(request), wanted, "{request}");
        }
        for request in [
            "add 10 minutes to the timer",
            "mute for 10 minutes",
            "skip 2 minutes",
            "the meeting is 30 minutes",
            "how long is 90 minutes",
            "volume 30",
            "screen off in 10 minutes",
            "cancel the 10 minute timer",
            "10 more minutes",
            "a 24 hour clock",
        ] {
            assert_eq!(said(request), "no", "{request}");
        }
    }

    #[test]
    fn timers_are_read_with_their_names() {
        for (request, wanted) in [
            ("25 min timer for the invoice stuff", "25 the invoice stuff"),
            ("1h20 timer, render", "80 render"),
            ("timer 1h30", "90"),
            ("one more timer, 1 hour and a half", "90"),
            ("a timer that rings in 11 minutes", "11"),
            ("20 min timer for the rice, 35 for the chicken", "20 the rice; 35 the chicken"),
            ("set a timer for 1:30 hours", "90"),
            ("set a timer for an hour and a half", "90"),
            ("set a timer for 50 minutes called logo draft", "50 logo draft"),
            ("set a timer for 12 minutes pasta", "12 pasta"),
            ("egg timer 6 minutes", "6 egg"),
            ("pasta, 11 minutes", "11 pasta"),
            ("nap time, 40 minutes then beep", "40 nap time"),
            ("mute, 10 minutes", "no"),
            ("countdown 5 minutes", "5"),
            ("start a countdown of 3 minutes", "3"),
            ("half hour timer", "30"),
            ("timer for 10 minutes please, pizza", "10 pizza"),
            ("timer 20", "20"),
            ("pomodoro", "25 take a break"),
            ("start a pomodoro", "25 take a break"),
            ("can you time 12 minutes for me", "12"),
            ("i want to take a 20 minute nap, wake me", "20 wake up"),
            ("set two timers, 5 minutes and 10 minutes", "5; 10"),
            ("timer 5 min eggs and timer 12 min pasta", "5 eggs; 12 pasta"),
            ("20 min timer for the rice, 35 for the chicken", "20 the rice; 35 the chicken"),
            ("timer for 12 minutes and a second one for 25 minutes", "12; 25"),
            ("remind me in 10 minutes to buy 2 apples and 3 for tom", "10 buy 2 apples and 3 for tom"),
            ("timer 5 min for tidying up, then 10 for teeth", "5 tidying up; 15 teeth"),
            ("pomodoro: 25 work then 5 break", "25 work; 30 break"),
            ("25 minutes of focus then a 5 minute break", "25 focus; 30 break"),
            ("remind me in 5 minutes and in 10 minutes", "5; 10"),
            ("timer for the cake, 35 minutes", "35 the cake"),
            ("timer: cake, 35 minutes", "35 cake"),
            ("the dough needs 45 minutes, tell me when it's done", "45 dough"),
            ("let me sleep for 30 minutes then wake me", "30 wake up"),
            ("shout when 8 minutes are over", "8"),
            ("start a 25 minute focus session", "25"),
            ("put 8 minutes on the clock", "8"),
            ("remind me at 5 sharp to join", "134 join"),
            ("ping me 5 before 5", "129"),
            ("i have a call at 3, remind me 20 minutes before", "0 call"),
        ] {
            assert_eq!(said(request), wanted, "{request}");
        }
    }

    #[test]
    fn a_second_time_is_a_second_reminder() {
        for (request, wanted) in [
            ("remind me at 4 to call Sam and at 5 to call Ana", "74 call Sam; 134 call Ana"),
            ("remind me to call Sam at 4 and remind me to call Ana at 5", "74 call Sam; 134 call Ana"),
            ("remind me in 10 minutes and again in 20 minutes to check the oven", "10 check the oven; 20 check the oven"),
            ("remind me in an hour and ten minutes to refill the meter", "70 refill the meter"),
            ("timer for an hour and 10 minutes", "70"),
            ("two timers please, 6 and 9 minutes", "6; 9"),
            ("remind me in 10 minutes to buy 2 apples and 3 for Tom", "10 buy 2 apples and 3 for Tom"),
            ("remind me in 5 and 10 minutes", "5; 10"),
            ("set a timer for 8 and one for 12 minutes", "8; 12"),
            ("two timers, 1 and 2 hours", "60; 120"),
            ("set a timer for 8 and one for 2 hours", "no"),
            ("set two timers, 1 hour and 10 minutes", "60; 10"),
            ("remind me in 3/4 of an hour to eat", "45 eat"),
            ("remind me at 5 about the gym and the towel", "134 the gym and the towel"),
        ] {
            assert_eq!(said(request), wanted, "{request}");
        }
    }

    #[test]
    fn a_condition_is_part_of_the_text() {
        for (request, wanted) in [
            ("if the client hasnt replied by 4 remind me to chase them", "74 chase them, if the client hasnt replied"),
            ("remind me in 5 minutes if the oven is still on", "5 if the oven is still on"),
            ("If it rains remind me at 5 to close the window", "134 close the window, if it rains"),
        ] {
            assert_eq!(said(request), wanted, "{request}");
        }
        for request in ["remind Petra at 5 to send the file", "please remind her to eat at 5", "remind my brother to call at 5"] {
            assert!(is_for_another(request), "{request}");
        }
        for request in ["remind me at 5", "Remind Me at 5", "remind to eat at 5", "remind At 5 to eat"] {
            assert!(!is_for_another(request), "{request}");
        }
    }

    #[test]
    fn what_is_more_than_a_reminder_is_left_alone() {
        for request in [
            "remind me to call Sam",
            "remind me every day at 9 to take my pills",
            "remind me on friday to pay the rent",
            "remind me to pay the rent on friday at 9",
            "remind me if it rains",
            "if it rains remind me to close the window",
            "remind me when i get home to eat",
            "don't remind me at 5",
            "cancel the 10 minute timer",
            "stop the pasta timer",
            "how long is the timer",
            "add 5 minutes to the timer",
            "make the timer 5 minutes longer",
            "set a timer",
            "tell me the time in Tokyo",
            "tell me about 3 apps",
            "the match is 90 minutes long",
            "play music for 30 minutes",
            "what was i doing 10 minutes ago",
            "5 more minutes",
            "timer 10 min and mute the sound",
            "shut down in 10 minutes",
            "the tv timer is 10 minutes too long",
            "why did my timer not ring yesterday",
            "volume 40",
        ] {
            assert_eq!(said(request), "no", "{request}");
        }
    }

    #[test]
    fn an_order_for_later_is_told_apart_from_its_time() {
        for (request, order) in [
            ("turn on the night mode at 7", "turn on the night mode"),
            ("at 7 turn on the night light", "turn on the night light"),
            ("close Firefox in 10 minutes", "close Firefox"),
            ("in half an hour mute the sound", "mute the sound"),
            ("do not disturb from 2 to 4", "do not disturb"),
            ("play the music tonight at 8", "play the music"),
        ] {
            assert_eq!(order_for_later(request, NOW).as_deref(), Some(order), "{request}");
        }
        for request in [
            "volume at 10",
            "turn the volume up at 10",
            "remind me at 5",
            "lock the screen after 5 minutes",
            "turn on the night light",
            "skip ahead 30 seconds",
            "play music for 30 minutes",
            "cancel the timer at 5",
            "move this to workspace 4",
        ] {
            assert_eq!(order_for_later(request, NOW), None, "{request}");
        }
        let kit = Kit::new();
        let says = |request: &str| later(request, NOW, &kit.here());
        assert!(says("turn on the night light at 7").is_some_and(|says| says.ends_with("type: turn on the night light")));
        assert_eq!(says("we eat at 7"), None);
        assert!(says("turn on the night mode at 7").is_some_and(|says| says.ends_with("type: turn on the night mode")));
        // Nobody knows here whether that can be done at all.
        assert_eq!(says("turn on the gizmo at 7").as_deref(), Some(LATER));
    }

    #[test]
    fn a_question_with_a_length_asks_for_no_reminder() {
        for request in ["battery ok for a 2 hour movie?", "when i set a timer does it beep", "how hot is an oven after 10 minutes"] {
            assert!(is_about_something_else(request), "{request}");
        }
        for request in [
            "can you remind me in 10 minutes?",
            "timer for 10 minutes?",
            "set 10 minutes?",
            "rice 12 minutes",
            "when it's 5 remind me to leave",
        ] {
            assert!(!is_about_something_else(request), "{request}");
        }
    }

    #[test]
    fn a_text_with_an_order_in_it_is_left_to_the_model() {
        let kit = Kit::new();
        let actions = |request: &str| match read(request, &kit.here()) {
            Read::One(reading) => reading.actions.len(),
            Read::Out(why) => {
                assert_eq!(why, RANGE);
                99
            }
            _ => 0,
        };
        assert_eq!(actions("remind me in 10 minutes to buy milk and eggs"), 1);
        assert_eq!(actions("remind me in 10 minutes to call Sam and mute the sound"), 0);
        assert_eq!(actions("remind me in 10 minutes to eat and in 20 minutes remind me to drink"), 2);
        assert_eq!(actions("timer for 30 seconds"), 99);
        assert!(matches!(read("remind me in an hour every day", &kit.here()), Read::Out(why) if why == ONCE));
        assert_eq!(actions("remind me in 500 days to renew the pass"), 99);
    }

    #[test]
    fn a_reminder_can_be_on_another_day() {
        // So many days from today, and the time.
        let said = |request: &str| {
            let now = clock::now().unwrap().0;
            let set = dated(request, (now, 0));
            set.map_or("no".into(), |set| {
                let at = now + set.minutes as u32;
                format!("{} {:02}:{:02} {}", at / 1440, at / 60 % 24, at % 60, set.text).trim_end().to_string()
            })
        };
        for (request, wanted) in [
            ("remind me in 3 days at 10 to call the bank", "3 10:00 call the bank"),
            ("remind me the day after tomorrow at 8 to take out the bins", "2 08:00 take out the bins"),
            ("remind me the day after tomorrow to take out the bins", "2 09:00 take out the bins"),
            ("in 2 weeks at 2 remind me to renew the passport", "14 14:00 renew the passport"),
            ("remind me in 2 weeks in the evening to write Ana", "14 19:00 write Ana"),
            ("remind me to call the dentist the day after tomorrow at 5pm", "2 17:00 call the dentist"),
            ("remind me tomorrow to buy stamps", "1 09:00 buy stamps"),
            ("tomorrow afternoon remind me to charge the camera", "1 15:00 charge the camera"),
            ("reminder for tomorrow: rent", "1 09:00 rent"),
            // These have a time of today or tomorrow, come more than once, or name a thing.
            ("remind me tomorrow at 9 to buy stamps", "no"),
            ("remind me tomorrow at 3pm to call about the friday delivery", "1 15:00 call about the friday delivery"),
            ("remind me in 20 minutes to book friday", "no"),
            ("remind me at 5 about the meeting on friday", "no"),
            ("remind me at 5 about the friday meeting", "no"),
            ("remind me every friday at 5 to go", "no"),
            ("remind me on fridays at 5 to go", "no"),
            ("do not disturb on friday", "no"),
        ] {
            assert_eq!(said(request), wanted, "{request}");
        }
        for (request, text) in [
            ("remind me friday at 2pm to send the invoice", "14:00 send the invoice"),
            ("remind me on friday at 2 to send the invoice", "14:00 send the invoice"),
            ("next tuesday 9am remind me about the standup notes", "09:00 the standup notes"),
            ("remind me to call the dentist on monday", "09:00 call the dentist"),
            ("remind me monday evening to write Ana", "19:00 write Ana"),
            ("reminder for the 14th of january: rent", "09:00 rent"),
            ("remind me on 20 january at noon to cancel the trial", "12:00 cancel the trial"),
        ] {
            let said = said(request);
            assert_eq!(said.split_once(' ').map(|(_, rest)| rest), Some(text), "{request}");
        }
    }

    #[test]
    fn a_reminder_on_another_day_is_a_deed() {
        let kit = Kit::new();
        let Read::One(reading) = read("remind me in 3 days to renew the pass", &kit.here()) else {
            panic!()
        };
        let [Action::Do { card, with, .. }] = &reading.actions[..] else {
            panic!("{:?}", reading.actions)
        };
        assert_eq!((card.as_str(), with[1].as_str(), with[0].parse::<u64>().unwrap() % 60), ("remind.on", "renew the pass", 0));
    }

    #[test]
    fn a_note_with_a_time_in_front_is_a_reminder() {
        let kit = Kit::new();
        for (request, text) in [
            ("at half past six feed the cat", "feed the cat"),
            ("5pm call mum", "call mum"),
            ("call me back in 40 minutes about the cake", "the cake"),
            ("at 9 take the pills", "take the pills"),
            ("6pm football", "football"),
            ("15 minutes from now: move the car", "move the car"),
            ("in 20 minutes i must leave, warn me", "leave"),
            ("in an hour i have to get the bread out, tell me", "get the bread out"),
            ("quarter past three the nurse comes, tell me five minutes before", "nurse comes"),
            ("in one quarter of hour say me to go out", "go out"),
        ] {
            let Read::One(reading) = read(request, &kit.here()) else { panic!("{request}") };
            assert!(
                matches!(&reading.actions[..], [Action::Cmd { argv }] if argv[0] == "reminder" && argv[2] == text),
                "{request}: {:?}",
                reading.actions
            );
        }
        for request in ["at 7 turn off the lights", "in 10 minutes close firefox", "at 5 close the window", "at 8 play jazz"] {
            assert!(!matches!(read(request, &kit.here()), Read::One(_)), "{request}");
        }
    }
}

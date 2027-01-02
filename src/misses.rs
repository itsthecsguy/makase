//! The list of requests that came to nothing. It is off until the user turns it
//! on, and it never leaves this computer.
//!
//! Its switch is the empty file `misses.on` in the state folder, and only
//! `makase misses on` makes that. The list is `misses.jsonl` beside it, which
//! only the user can read. What could be private is not written down. That is
//! told by single words, so it leaves out more than it has to, and it cannot
//! know every way to say something private.

use crate::request::distance;
use crate::state::PASSWORDS;
use crate::system::{open_private, private_dir, Paths};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// The list holds no more requests than this, and none that is older.
const MOST: usize = 200;
const DAYS: i64 = 30;

/// The words of `missed` in a session, and of `why` in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    Refused,
    Unsure,
    NotTaken,
    OtherRow,
    Undone,
}

impl Why {
    fn says(self) -> &'static str {
        match self {
            Why::Refused => "Makase could not do it",
            Why::Unsure => "Makase was not sure, and you left the plan",
            Why::NotTaken => "you left the plan",
            Why::OtherRow => "you picked another row",
            Why::Undone => "you reversed it",
        }
    }
}

/// One line of the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Miss {
    /// By the clock of Greenwich, `2027-01-14`.
    day: String,
    version: String,
    text: String,
    why: Why,
    /// The ids of the cards that came near.
    #[serde(default)]
    near: Vec<String>,
}

fn switch(paths: &Paths) -> PathBuf {
    paths.state_dir.join("misses.on")
}

fn list(paths: &Paths) -> PathBuf {
    paths.state_dir.join("misses.jsonl")
}

/// True while the list is on. Its switch is an empty file.
pub fn is_on(paths: &Paths) -> bool {
    switch(paths).exists()
}

/// Writes a request down with the ids of the cards that came near. Does nothing
/// while the list is off.
pub fn note(text: &str, why: Why, near: &[String], paths: &Paths) {
    if !is_on(paths) || text.trim().is_empty() || is_private(text, near) {
        return;
    }
    let today = today();
    let mut all = kept(paths, today);
    all.push(Miss {
        day: day_of(today),
        version: env!("CARGO_PKG_VERSION").into(),
        text: text.trim().into(),
        why,
        near: near.to_vec(),
    });
    // The box has nobody to tell if this fails, and the request is over.
    let _ = write(&all, paths);
}

/// `makase misses on`, `off`, `show` and `clear`. Returns what to tell the user.
pub fn run(args: &[String], paths: &Paths) -> Result<String, String> {
    let failed = |what: &str, why: std::io::Error| format!("could not {what} the list of failed requests: {why}");
    let gone = |file: PathBuf| match std::fs::remove_file(file) {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    };
    // A line that is too old goes now, and not only with the next one.
    if is_too_old(paths) {
        write(&kept(paths, today()), paths).map_err(|why| failed("shorten", why))?;
    }
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["on"] => {
            let made = private_dir(&paths.state_dir).and_then(|()| open_private(&switch(paths), true));
            made.map_err(|why| failed("turn on", why))?;
            Ok(format!(
                "The list of failed requests is on. It is in {} and is never sent anywhere. Makase keeps the last {MOST} for {DAYS} days.",
                list(paths).display()
            ))
        }
        ["off"] => {
            gone(switch(paths)).map_err(|why| failed("turn off", why))?;
            let still = match kept(paths, today()).len() {
                0 => "There is nothing in it.".to_string(),
                n => format!("It still holds {}. To delete them, type /misses clear or run makase misses clear.", requests(n)),
            };
            Ok(format!("The list of failed requests is off. {still}"))
        }
        ["clear"] => {
            gone(list(paths)).map_err(|why| failed("clear", why))?;
            let on = if is_on(paths) { " It stays on." } else { "" };
            Ok(format!("The list of failed requests is empty now.{on}"))
        }
        [] | ["show"] => Ok(shown(usize::MAX, paths)),
        _ => Err("usage: makase misses on, off, show or clear".into()),
    }
}

/// Whether the list is on, and the last requests in it, up to `most` of them.
pub fn shown(most: usize, paths: &Paths) -> String {
    let all = kept(paths, today());
    let state = match is_on(paths) {
        true => "The list of failed requests is on.",
        false => "The list of failed requests is off.",
    };
    if all.is_empty() {
        return format!("{state} There is nothing in it.");
    }
    let last = &all[all.len().saturating_sub(most)..];
    let mut lines = vec![format!("{state} It holds {}.", requests(all.len()))];
    if last.len() < all.len() {
        lines.push(format!("The last {}, and makase misses show has them all:", last.len()));
    }
    lines.extend(last.iter().map(|miss| format!("{}  {}  ({})", miss.day, plain(&miss.text), miss.why.says())));
    lines.join("\n")
}

fn requests(n: usize) -> String {
    if n == 1 {
        "1 request".into()
    } else {
        format!("{n} requests")
    }
}

/// A request goes to a terminal too, and there a control letter is a command.
fn plain(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// What is in the list and not too old. A line nobody can read is left out.
fn kept(paths: &Paths, today: i64) -> Vec<Miss> {
    let text = std::fs::read_to_string(list(paths)).unwrap_or_default();
    let all = text.lines().filter_map(|line| serde_json::from_str::<Miss>(line).ok());
    all.filter(|miss| days_of(&miss.day).is_some_and(|day| today - day <= DAYS)).collect()
}

/// Whether the file holds a line that `kept` leaves out.
fn is_too_old(paths: &Paths) -> bool {
    let text = std::fs::read_to_string(list(paths)).unwrap_or_default();
    text.lines().filter(|line| !line.is_empty()).count() > kept(paths, today()).len()
}

/// Puts the last `MOST` in place of the list, whole or not at all.
fn write(all: &[Miss], paths: &Paths) -> std::io::Result<()> {
    private_dir(&paths.state_dir)?;
    let lines: Vec<String> = all[all.len().saturating_sub(MOST)..].iter().filter_map(|miss| serde_json::to_string(miss).ok()).collect();
    let new = paths.state_dir.join(format!("misses.{}.new", std::process::id()));
    let done = open_private(&new, false)
        .and_then(|mut file| writeln!(file, "{}", lines.join("\n")))
        .and_then(|()| std::fs::rename(&new, list(paths)));
    if done.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    done
}

/// The days since 1970, by the clock of Greenwich.
fn today() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| (since.as_secs() / 86_400) as i64)
}

/// The days from 1970 to the first of March of a year. The year starts there,
/// so that a leap day is its last.
fn march(year: i64) -> i64 {
    year * 365 + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) - 719_468
}

/// The days from the first of March to the first of a month, March being 0.
fn before(month: i64) -> i64 {
    (153 * month + 2) / 5
}

fn day_of(days: i64) -> String {
    // A year is never longer than 366 days, so this is at most one too low.
    let guess = (days + 719_468) / 366;
    let year = (guess..).take_while(|year| march(*year) <= days).last().unwrap_or(guess);
    let left = days - march(year);
    let month = (0..12).take_while(|month| before(*month) <= left).last().unwrap_or(0);
    let (number, year) = if month < 10 { (month + 3, year) } else { (month - 9, year + 1) };
    format!("{year:04}-{number:02}-{:02}", left - before(month) + 1)
}

fn days_of(day: &str) -> Option<i64> {
    let mut parts = day.splitn(3, '-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1970..10_000).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (month, year) = if month > 2 { (month - 3, year) } else { (month + 9, year - 1) };
    Some(march(year) + before(month) + day - 1)
}

/// The cards whose requests name what the user looks for, or where.
const SEARCHES: &[&str] = &["open.search", "open.videos", "open.address"];

/// Words of a secret. They count inside another word too.
const SECRET: &[&str] = &["password", "passphrase", "passcode", "passwd", "pincode", "token", "secret", "credential"];
const SECRETS: &[&[&str]] = &[&["key", "is"], &["keys", "are"], &["pass", "word"], &["pass", "phrase"], &["pass", "code"]];

/// These are words of their own: "the passes" and "psktool" hold no secret. `state`
/// has the same ones, and a few more stand for a code.
const SHORT: &[&str] = &["passkey", "psk", "wpa", "wpa2", "wpa3", "otp", "2fa", "mfa"];

/// Words of a search.
const SEARCH: &[&str] = &[
    "search",
    "searches",
    "searching",
    "find",
    "lookup",
    "online",
    "google",
    "youtube",
    "duckduckgo",
    "ddg",
    "bing",
    "kagi",
    "wikipedia",
];
const SEARCHED: &[&[&str]] = &[&["on", "the", "web"], &["on", "the", "internet"], &["on", "the", "net"]];

/// Words of a reminder, and words that make one in front of "me".
const REMINDS: &[&str] = &["remind", "reminder", "alarm", "timer", "forget", "remember"];
const TO_ME: &[&str] = &["ping", "buzz", "beep", "nudge", "poke", "alert", "notify", "warn", "wake", "text", "message"];
const TELLS: &[&[&str]] = &[&["tell", "me", "to"], &["tell", "me", "that"], &["tell", "me", "when"], &["let", "me", "know"]];

/// What a request about reminders can hold without a text of the user's.
const REMINDER: &[&str] = &[
    "remind", "reminder", "alarm", "timer", "wake", "me", "a", "an", "the", "my", "all", "any", "every", "in", "at", "for", "set", "start", "add", "make", "show", "list", "clear",
    "delete", "remove", "cancel", "stop", "please", "can", "you", "i", "have", "do", "what", "are", "minute", "min", "hour", "half", "one", "two", "three", "five", "ten", "am",
    "pm", "tomorrow", "and", "of", "to", "get", "rid",
];

/// A request with a time in it may be a reminder without any word that says so.
/// It is none if all of its words are about the computer.
const COMPUTER: &[&str] = &[
    "after",
    "until",
    "when",
    "if",
    "it",
    "this",
    "is",
    "not",
    "don",
    "t",
    "turn",
    "switch",
    "put",
    "go",
    "on",
    "off",
    "up",
    "down",
    "shut",
    "shutdown",
    "restart",
    "reboot",
    "sleep",
    "suspend",
    "lock",
    "log",
    "out",
    "dim",
    "pause",
    "play",
    "mute",
    "unmute",
    "screen",
    "display",
    "monitor",
    "computer",
    "laptop",
    "pc",
    "desktop",
    "window",
    "workspace",
    "sound",
    "volume",
    "music",
    "wifi",
    "bluetooth",
    "night",
    "light",
    "dark",
    "mode",
    "theme",
    "brightness",
    "battery",
    "notification",
    "disturb",
    "idle",
    "screensaver",
    "auto",
    "timeout",
    "inactive",
    "inactivity",
    "clock",
    "use",
    "with",
    "s",
    "weather",
    "percent",
    "second",
    "sec",
];

const UNITS: &[&str] = &["m", "min", "minute", "h", "hr", "hour", "s", "sec", "second", "day", "week", "am", "pm", "oclock"];
const NUMBERS: &[&str] = &[
    "a", "an", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "fifteen", "twenty", "thirty", "forty", "fifty", "sixty", "half", "couple", "few",
];
const DAYS_TO_COME: &[&str] = &["tomorrow", "tonight", "noon", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

/// The same word, or more than one of it.
fn is(word: &str, wanted: &str) -> bool {
    word == wanted || wanted.len() > 1 && word.strip_suffix('s') == Some(wanted)
}

/// The same word, or one with a slip in it. A shorter one would be near to too
/// many others, as "timer" is to "time".
fn is_near(word: &str, wanted: &str) -> bool {
    is(word, wanted) || wanted.len() > 5 && distance(word, wanted) <= 1
}

fn is_digits(word: &str) -> bool {
    word.bytes().all(|b| b.is_ascii_digit())
}

/// "In 10 minutes", "at 7", "20min", "on friday".
fn has_time(words: &[&str]) -> bool {
    let unit = |word: &str| UNITS.iter().any(|unit| is_near(word, unit));
    let number = |word: &str| is_digits(word) || NUMBERS.contains(&word);
    let joined = |word: &str| {
        let letters = word.trim_start_matches(|c: char| c.is_ascii_digit());
        letters.len() < word.len() && unit(letters)
    };
    words.iter().any(|word| joined(word) || DAYS_TO_COME.iter().any(|day| is_near(word, day)))
        // "A second window" is no time.
        || words.windows(2).any(|two| number(two[0]) && unit(two[1]) && two != ["a", "second"])
        // Nor is "at 50%".
        || (1..words.len()).any(|at| {
            let clock = ["in", "at", "by"].contains(&words[at - 1]) && number(words[at]) && !["a", "an", "one"].contains(&words[at]);
            clock && words.get(at + 1) != Some(&"percent")
        })
}

/// True for a request that may hold what is nobody's business: the text of a
/// reminder, a search, an address, something in quotes or a secret. A request
/// that failed often has a slip in it, so one letter may be off.
fn is_private(text: &str, near: &[String]) -> bool {
    let text = text.to_lowercase().replace('%', " percent ");
    // An apostrophe stands inside a word or behind it, and a quote before one.
    let opens = |mark: char| text.split_whitespace().any(|word| word.trim_start_matches(['(', '[']).starts_with(mark));
    let quoted = text.contains(['"', '`', '\u{201c}', '\u{201d}', '\u{201e}', '\u{2018}', '\u{ab}', '\u{bb}']) || opens('\'');
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    let any = |wanted: &[&str]| words.iter().any(|word| wanted.iter().any(|wanted| is_near(word, wanted)));
    let run = |said: &[&[&str]]| said.iter().any(|said| words.windows(said.len()).any(|run| run == *said));
    // "Look up knee pain", "look knee pain up".
    let looks = words.iter().position(|word| is(word, "look"));
    let looks = looks.is_some_and(|at| words[at..].iter().any(|word| ["up", "for", "into"].contains(word)));
    let searches = looks || any(SEARCH) || run(SEARCHED) || near.iter().any(|card| SEARCHES.contains(&card.as_str()));

    let closed: String = text.split_whitespace().collect();
    let shows_key = ["key:", "key=", "keys:"].iter().any(|key| closed.contains(key));
    let secret = shows_key || SECRET.iter().any(|secret| text.contains(secret)) || any(SECRET) || any(&["pin"]) || run(SECRETS);
    // "Code 993311", and "my code is 993311".
    let is_code = |at: usize| is(words[at], "code") && words[at + 1..].iter().take(2).any(|word| is_digits(word) && word.len() > 3);
    let secret = secret || words.iter().any(|word| SHORT.contains(word) || PASSWORDS.contains(word)) || (0..words.len()).any(is_code);

    // A time has at most four digits. More of them are a number to call.
    let has_text = |known: &[&[&str]]| {
        let is_known = |word: &str| known.iter().any(|list| list.iter().any(|known| is(word, known)));
        words.iter().any(|word| if is_digits(word) { word.len() > 4 } else { !is_known(word) })
    };
    let to_me = words.windows(2).any(|two| two[1] == "me" && TO_ME.iter().any(|verb| is_near(two[0], verb)));
    let reminds = (any(REMINDS) || to_me || run(TELLS)) && has_text(&[REMINDER]);
    let timed = has_time(&words) && has_text(&[REMINDER, COMPUTER, UNITS, NUMBERS, DAYS_TO_COME]);
    quoted || searches || secret || reminds || timed || text.split_whitespace().any(is_address)
}

/// `youtube.com/watch`, `me@example.org`, `10.0.0.1`, `localhost:3000`. The name
/// of a file and the way to one count too.
fn is_address(word: &str) -> bool {
    let word = word.trim_matches(['(', ')', '[', ']', ',', ';', '!', '?']);
    if ["://", "@", "localhost", "::"].iter().any(|part| word.contains(part)) || word.starts_with("www.") {
        return true;
    }
    // `/misses` is a command of Makase, and `/home/sam` is a folder.
    if ["~/", "./", "../"].iter().any(|start| word.starts_with(start)) || word.starts_with('/') && word.matches('/').count() > 1 {
        return true;
    }
    let has_letter = |part: &str| part.contains(char::is_alphabetic);
    // `nas:8080`, and not `gaps:12`.
    let has_port = |host: &str, port: &str| has_letter(host) && port.len() > 3 && is_digits(port);
    word.split(['/', '?', '#']).any(|part| {
        let (host, port) = part.split_once(':').unwrap_or((part, ""));
        let parts: Vec<&str> = host.trim_end_matches('.').split('.').collect();
        let end = parts.last().copied().unwrap_or_default();
        let all_numbers = parts.len() == 4 && parts.iter().all(|part| part.parse::<u8>().is_ok());
        // `notes.txt` and `film.mp4`, and neither `2.5` nor `2.5x`.
        let named = end.chars().count() > 1 && (end.chars().all(char::is_alphabetic) || has_letter(end) && has_letter(parts[0]));
        has_port(host, port) || parts.len() > 1 && parts.iter().all(|part| !part.is_empty()) && (all_numbers || named)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::temp_paths;
    use crate::system::words;
    use std::os::unix::fs::PermissionsExt;

    fn ask(word: &str, paths: &Paths) -> String {
        run(&words(&[word]), paths).unwrap()
    }

    fn lines(paths: &Paths) -> Vec<Miss> {
        let text = std::fs::read_to_string(list(paths)).unwrap_or_default();
        text.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
    }

    fn texts(paths: &Paths) -> Vec<String> {
        lines(paths).into_iter().map(|miss| miss.text).collect()
    }

    #[test]
    fn the_list_is_off_until_its_switch_is_there() {
        let paths = temp_paths();
        assert!(!is_on(&paths));
        std::fs::write(paths.state_dir.join("misses.on"), "").unwrap();
        assert!(is_on(&paths));
        assert_eq!(serde_json::from_str::<Why>("\"not_taken\"").unwrap(), Why::NotTaken);
    }

    #[test]
    fn nothing_but_its_command_makes_the_file() {
        let paths = temp_paths();
        let files = || std::fs::read_dir(&paths.state_dir).unwrap().count();
        for why in [Why::Refused, Why::Unsure, Why::NotTaken, Why::OtherRow, Why::Undone] {
            note("make it cozy", why, &words(&["night.on"]), &paths);
        }
        for word in ["off", "show", "clear"] {
            ask(word, &paths);
        }
        assert!(run(&[], &paths).unwrap().contains("is off"));
        for odd in [&["ON"][..], &["on", "please"], &["yes"], &[""]] {
            assert!(run(&words(odd), &paths).unwrap_err().starts_with("usage"), "{odd:?}");
        }
        for asked in ["", "show", "on", "off", "clear", "now"] {
            crate::slash::misses(asked, Some(&paths));
        }
        assert_eq!((files(), is_on(&paths)), (0, false));

        ask("on", &paths);
        assert_eq!((files(), is_on(&paths)), (1, true));
        note("make it cozy", Why::NotTaken, &[], &paths);
        assert_eq!(texts(&paths), ["make it cozy"]);
        // Off again, it keeps what it has and takes nothing more.
        assert!(ask("off", &paths).contains("still holds 1 request."));
        note("make it bright", Why::Refused, &[], &paths);
        assert_eq!((texts(&paths), is_on(&paths)), (vec!["make it cozy".to_string()], false));
    }

    #[test]
    fn a_line_has_the_day_the_version_and_the_cards() {
        let paths = temp_paths();
        ask("on", &paths);
        ask("on", &paths);
        note(" make it cozy ", Why::NotTaken, &words(&["night.on", "theme.dark"]), &paths);
        let text = std::fs::read_to_string(list(&paths)).unwrap();
        let day = day_of(today());
        let version = env!("CARGO_PKG_VERSION");
        assert_eq!(
            text,
            format!("{{\"day\":\"{day}\",\"version\":\"{version}\",\"text\":\"make it cozy\",\"why\":\"not_taken\",\"near\":[\"night.on\",\"theme.dark\"]}}\n")
        );
        let mode = |file: PathBuf| std::fs::metadata(file).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(list(&paths)), mode(switch(&paths))), (0o600, 0o600));
        assert_eq!(std::fs::read_dir(&paths.state_dir).unwrap().count(), 2);
        assert_eq!(
            ask("show", &paths),
            format!("The list of failed requests is on. It holds 1 request.\n{day}  make it cozy  (you left the plan)")
        );
        assert_eq!(ask("clear", &paths), "The list of failed requests is empty now. It stays on.");
        assert!(!list(&paths).exists() && is_on(&paths));
        assert_eq!(ask("show", &paths), "The list of failed requests is on. There is nothing in it.");
    }

    #[test]
    fn it_holds_two_hundred_requests_of_thirty_days() {
        let paths = temp_paths();
        ask("on", &paths);
        let miss = |text: &str, ago: i64| {
            let day = day_of(today() - ago);
            format!("{{\"day\":\"{day}\",\"version\":\"0.7.0\",\"text\":\"{text}\",\"why\":\"refused\"}}\n")
        };
        std::fs::write(list(&paths), [&miss("too old", 31), "no line of ours\n", &miss("old", 30)].concat()).unwrap();
        assert!(!ask("show", &paths).contains("too old"));
        assert_eq!(texts(&paths), ["old"], "the file still has it");
        for n in 0..MOST - 1 {
            note(&format!("request {n}"), Why::Refused, &[], &paths);
        }
        let all = texts(&paths);
        assert_eq!((all.len(), all[0].as_str(), all[1].as_str()), (200, "old", "request 0"));
        note("one more", Why::Refused, &[], &paths);
        let all = texts(&paths);
        assert_eq!((all.len(), all[0].as_str(), all[199].as_str()), (200, "request 0", "one more"));
        // The box has room for a few.
        let short = shown(2, &paths);
        assert_eq!(short.lines().count(), 4);
        assert!(short.contains("The last 2, and") && short.contains("one more") && !short.contains("request 197"), "{short}");
    }

    #[test]
    fn what_could_be_private_is_never_written_down() {
        for request in [
            "remind me in 10 minutes to call mom",
            "remnd me to call mom",
            "set a reminder for the dentist",
            "reminder 5 tea",
            "don't let me forget the milk",
            "search for knee pain",
            "google flights to rome",
            "serch the web for divorce lawyers",
            "look up my ex",
            "cats on youtube",
            "open example.com",
            "go to https://example.com/a?b=c",
            "open www.example.com.",
            "write to me@example.org",
            "connect to 192.168.0.12",
            "call it \"my diary\"",
            "call it 'my diary'",
            "call it \u{201c}my diary\u{201d}",
            "my password is hunter2",
            "the passwrd hunter2",
            "show the wifipassword",
            "use the Passphrase correct horse",
            "the api key is abc",
            "set the token abc",
            "a secret thing",
            "secrets",
            "my pin is 1234",
            "PIN 1234",
            "pass word hunter2",
            "the key: abc123",
            "my api key = abc123",
            "join cafe with pw hunter2",
            "connect to cafe pw hunter2",
            "psk hunter2",
            "my pwd is hunter2",
            "set my wifi pw to hunter2",
            "connect to wifi cafe pass hunter2",
            "sudo pw hunter2",
            "the wpa key hunter2",
            "my passkey hunter2",
            "my 2fa code is 993311",
            "code 993311",
            "the code is 993311",
            "otp 993311",
            // Reminders in the words that Makase takes for one.
            "nudge me in an hour to call the lawyer",
            "ping me in 5 min about the clinic",
            "wake me at 7 for the court hearing",
            "notfy me about the clinic",
            "tell me to take my insulin",
            "let me know when the test results are due",
            "in 10 minutes tell me to take my insulin",
            "in 10 minutes take my insulin",
            "in 5 check the oven",
            "call the lawyer in half an hour",
            "insulin at 7",
            "insulin 20min",
            "court hearing tomorrow",
            "pay the lawyer on friday",
            "don't forget the milk",
            "remember to call mom",
            "remind me in 10 minutes 0612345678",
            "remind me in 10 minutes cancer",
            "remind me in 10 minutes to turn off the oven",
            // Searches and places.
            "find knee pain online",
            "duckduckgo knee pain",
            "look knee pain up",
            "knee pain on the web",
            "open localhost:3000/admin",
            "open nas:8080",
            "open ~/Documents/divorce.pdf",
            "open Documents/divorce.pdf",
            "play divorce.mp4",
            "open /home/sam/letters",
        ] {
            assert!(is_private(request, &[]), "{request}");
        }
        assert!(is_private("knee pain", &words(&["open.search"])) && !is_private("knee pain", &[]));
        for request in [
            "make it cozy",
            "remind me in 10 minutes",
            "show my reminders",
            "clear every reminder",
            "don't dim it",
            "turn off the kids' wifi",
            "i'm too cold",
            "volume 2.5",
            "set the scale to 1.25",
            "press the key",
            "stop the spinning",
            "pineapple theme",
            "turn everything off.",
            "make it dark...",
            "24/7 mode",
            "remind me at 7:30",
            "wake me at 7",
            "set a timer for 10 minutes",
            "shut down in 20 minutes",
            "turn the screen off after 10 minutes",
            "pause the music at 10 pm",
            "open a second window",
            "tell me the battery",
            "look nicer",
            "zoom in",
            "make it 2.5x bigger",
            "gaps:12",
            "turn wifi/bluetooth off",
            "/theme nord",
            "move this to workspace 3",
            "set the volume to 50",
            "lower the volume by 10%",
            "screen at 50 percent",
            "use a 24 hour clock",
            "auto lock after 5 minutes",
            "make firefox my default browser",
            "change the auto lock time",
            "repeat delay 250ms",
            "make everything bigger",
            "open vs code",
            "open code on workspace 3",
        ] {
            assert!(!is_private(request, &[]), "{request}");
        }
        let paths = temp_paths();
        ask("on", &paths);
        note("my password is hunter2", Why::Refused, &[], &paths);
        note("knee pain", Why::OtherRow, &words(&["night.on", "open.search"]), &paths);
        note("  ", Why::Refused, &[], &paths);
        assert!(!list(&paths).exists());
    }

    #[test]
    fn days_go_to_dates_and_back() {
        for (days, day) in [
            (0, "1970-01-01"),
            (58, "1970-02-28"),
            (59, "1970-03-01"),
            (11_016, "2000-02-29"),
            (11_017, "2000-03-01"),
            (20_788, "2026-12-01"),
            (20_818, "2026-12-31"),
            (20_819, "2027-01-01"),
        ] {
            assert_eq!((day_of(days).as_str(), days_of(day)), (day, Some(days)));
        }
        for days in 0..80_000 {
            assert_eq!(days_of(&day_of(days)), Some(days));
        }
        for odd in ["", "2027", "2027-13-01", "2027-00-10", "x-y-z", "2027-01-01-5", "999999999999999-01-01"] {
            assert_eq!(days_of(odd), None, "{odd}");
        }
    }

    #[test]
    fn a_request_cannot_write_to_the_terminal() {
        let paths = temp_paths();
        ask("on", &paths);
        note("make\u{1b}[2Jit cozy", Why::Refused, &[], &paths);
        assert!(!ask("show", &paths).contains('\u{1b}'));
    }
}

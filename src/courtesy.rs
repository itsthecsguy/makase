//! The words around an order that ask for nothing: "I was wondering if you could
//! possibly", "sorry to bother you, but can you", "hey Siri". And what somebody
//! takes back: "volume to 40, no, 50".
//!
//! All words come in the form `phrase::plain` gives.

use crate::hints::{close_edge, open_edge};
use crate::phrase::plain;

/// These may stand anywhere in front of an order and change nothing.
const SOFT: &[&str] = &[
    "really", "so", "very", "much", "just", "please", "pls", "plz", "maybe", "possibly", "perhaps", "kindly", "quickly", "also", "truly", "greatly",
];
/// What comes before "if you could", "you could" or "for you to".
const OPENERS: &[&str] = &[
    "i was wondering",
    "i am wondering",
    "im wondering",
    "i wonder",
    "i was hoping",
    "i am hoping",
    "im hoping",
    "i hope",
    "i would appreciate it",
    "id appreciate it",
    "i would like it",
    "id like it",
    "i would love it",
    "id love it",
    "i would be grateful",
    "id be grateful",
    "i would be happy",
    "id be happy",
    "i would be glad",
    "i would be thankful",
    "it would be great",
    "it would be nice",
    "it would be good",
    "it would be lovely",
    "it would be awesome",
    "it would be cool",
    "it would be helpful",
    "it would help",
    "itd be great",
    "itd be nice",
    "itd be good",
    "itd be lovely",
    "itd be awesome",
    "itd be cool",
    "would it be possible",
    "would it be ok",
    "would it be okay",
    "is it possible",
    "is there any way",
    "is there a way",
    "is there any chance",
    "is there a chance",
    "any chance",
    "any way",
    "do you think",
    "do you reckon",
    "do you suppose",
    "see",
];
const IFS: &[&str] = &["if", "that", "whether"];
const MODALS: &[&str] = &["could", "can", "would", "will", "might", "may", "should"];
const YOU: &[&str] = &["you", "u", "ya", "yu", "we"];
/// What may follow "can you" and "I want you to".
const DOING: &[&str] = &[
    "be able to",
    "be so kind as to",
    "be so good as to",
    "be so kind and",
    "be kind enough to",
    "be good enough to",
    "be a dear and",
    "be a darling and",
    "do me a favor and",
    "do me a favour and",
    "do me a favor",
    "do me a favour",
    "do me a solid and",
    "help me out and",
    "help me to",
    "help me",
    "go ahead and",
    "go and",
    "try to",
    "try and",
    "manage to",
    "find a way to",
    "make sure to",
];
/// "I would like you to", "id love for you to".
const WANTS: &[&str] = &[
    "i want",
    "i need",
    "i would like",
    "i would love",
    "i would prefer",
    "i should like",
    "id like",
    "id love",
    "id prefer",
    "id want",
    "we need",
    "we want",
    "could i ask",
    "can i ask",
    "may i ask",
    "might i ask",
    "could i get",
    "can i get",
    "could i trouble",
    "may i trouble",
    "can i trouble",
    "can i bother",
    "could i bother",
];

/// How many words at the start are one of `list`, the longest of them.
fn starts(words: &[&str], list: &[&str]) -> usize {
    let long = |one: &&str| one.split(' ').count();
    let fits = |one: &&&str| one.split(' ').enumerate().all(|(at, word)| words.get(at) == Some(&word));
    list.iter().filter(fits).map(long).max().unwrap_or(0)
}

/// How many words in front only ask nicely: "could you possibly", "I'd really
/// love for you to", "is there any way you could". 0 for none.
pub fn front(words: &[&str]) -> usize {
    let soft = |mut at: usize| {
        while words.get(at).is_some_and(|word| SOFT.contains(word)) {
            at += 1;
        }
        at
    };
    // The soft words may stand between any two: "I would really like it".
    let take = |from: usize, list: &[&str]| -> Option<usize> {
        let start = soft(from);
        let first = words.get(start)?;
        let ways = list.iter().filter(|one| one.starts_with(first)).filter_map(|one| {
            let mut at = start;
            for word in one.split(' ') {
                at = soft(at);
                if words.get(at) != Some(&word) {
                    return None;
                }
                at += 1;
            }
            Some(at)
        });
        ways.max()
    };
    let you_can = |from: usize| take(take(from, YOU)?, MODALS);
    let for_you_to = |from: usize| take(take(take(from, &["for"]).unwrap_or(from), YOU)?, &["to"]);
    let opened = || {
        let at = take(0, OPENERS)?;
        you_can(take(at, IFS).unwrap_or(at)).or_else(|| for_you_to(at))
    };
    let asked = || take(take(0, MODALS)?, YOU);
    let wanted = || for_you_to(take(0, WANTS)?);
    let first = opened().or_else(asked).or_else(wanted).or_else(|| you_can(take(0, &["if"]).unwrap_or(0)));
    let mut at = first.unwrap_or(0);
    while let Some(next) = take(at, DOING) {
        at = next;
    }
    if at == 0 {
        0
    } else {
        soft(at)
    }
}

/// How many words at the start of a request call a helper by a name: "hey Siri",
/// "ok Google,", "Dear computer,". "Computer" and "Google" alone are not one
/// without a mark behind them.
pub fn called(words: &[&str]) -> usize {
    const HELLO: &[&str] = &["hey", "hi", "hello", "ok", "okay", "yo", "dear", "oi"];
    const NAMES: &[&str] = &["siri", "alexa", "cortana", "jarvis", "makase", "omarchy"];
    const THINGS: &[&str] = &["google", "computer", "laptop", "pc", "assistant", "machine", "linux", "desktop", "bot", "robot"];
    let said = |at: usize| words.get(at).map_or(String::new(), |word| plain(close_edge(open_edge(word))));
    let ends = |at: usize| words.get(at).is_some_and(|word| word.ends_with([',', '!', '.', ':', ';']));
    let at = usize::from(HELLO.contains(&said(0).as_str()));
    let name = said(at);
    let is_name = NAMES.contains(&name.as_str()) || THINGS.contains(&name.as_str()) && (at > 0 && name != "desktop" || ends(at));
    if is_name && words.len() > at + 1 {
        at + 1
    } else {
        0
    }
}

/// What somebody said, and what they said in its place.
#[derive(Debug, PartialEq, Eq)]
pub struct Corrected {
    /// Empty if the request starts with the correction: "no, I meant the sound".
    pub before: String,
    pub after: String,
}

/// "Open Chrome, no wait, Firefox" in two. `None` if nothing is taken back.
pub fn corrected(request: &str) -> Option<Corrected> {
    /// These take something back wherever they stand.
    const CLEAR: &[&str] = &[
        "no wait",
        "wait no",
        "no sorry",
        "sorry no",
        "oh wait",
        "oops no",
        "i mean",
        "i meant",
        "i actually meant",
        "or rather",
        "scratch that",
        "no i mean",
        "no i meant",
        "no make it",
        "no make that",
        "sorry i mean",
        "sorry i meant",
        "wait i mean",
        "wait i meant",
        "no i said",
        "no actually",
        "actually no",
        "wait actually",
        "actually make it",
        "actually make that",
    ];
    /// And these only behind a mark. "No gaps no borders" is a list.
    const MARKED: &[&str] = &["no", "nope", "wait", "sorry", "actually", "oops", "nah", "rather", "correction", "oh no"];
    /// A "no" with no mark behind it takes something back only in front of these.
    /// "Mute the sound, no notifications" wants both.
    const GOES_ON: &[&str] = &["to", "at", "on", "in", "up", "down", "left", "right", "off", "top", "bottom", "the", "make", "only", "just"];
    /// In front of everything a "no" is about the plan from before.
    const FIRST: &[&str] = &[
        "i said",
        "i meant",
        "i mean",
        "what i meant was",
        "what i mean is",
        "what i meant is",
        "not that",
        "not that 1",
        "no not that",
        "no not that 1",
        "no i said",
        "no i meant",
        "no i mean",
        "sorry i meant",
        "sorry i mean",
        "oops i meant",
        "not that i meant",
        "not that i mean",
        "oh i meant",
        "ah i meant",
        "no wait",
        "wait no",
        "wait i meant",
        "i was talking about",
        "i asked for",
        "i asked you to",
        "i told you to",
        "i wanted",
        "i wanted you to",
        "i wanted to",
        "i meant to",
        "oops i meant to",
        "i was trying to",
        "i said to",
        "what i wanted was",
        "what i want is",
        "i was asking for",
    ];
    let words: Vec<&str> = request.split(' ').collect();
    let said: Vec<String> = words.iter().map(|word| plain(close_edge(open_edge(word)))).collect();
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    let is_marked = |at: usize| words[at].ends_with([',', '.', ';', '!', '?', '-', '\u{2026}', ':']) || ["-", "--"].contains(&words[at]);
    let text = |from: usize, to: usize| words[from..to].join(" ").trim_end_matches([',', '.', ';', '-', ' ', '\u{2026}']).to_string();
    let first = starts(&said, FIRST).max(usize::from(["no", "nope", "nah"].contains(&said[0]) && is_marked(0)));
    if first > 0 && first < words.len() {
        return Some(Corrected {
            before: String::new(),
            after: text(first, words.len()),
        });
    }
    // The last one counts: "volume 30, no, 40, no, 50".
    (1..words.len()).rev().find_map(|at| {
        let goes_on = || {
            said.get(at + 1)
                .is_some_and(|next| GOES_ON.contains(next) || next.starts_with(|c: char| c.is_ascii_digit()))
        };
        let is_back = is_marked(at - 1) && (said[at] != "no" || is_marked(at) || goes_on());
        // "Make the text bigger no smaller".
        const OTHER: &[&str] = &[
            "bigger", "smaller", "louder", "quieter", "brighter", "darker", "left", "right", "top", "bottom", "up", "down", "higher", "lower",
        ];
        let is_back = is_back || said[at] == "no" && at + 2 == said.len() && at > 1 && OTHER.contains(&said[at + 1]) && said[0] != "no";
        let long = starts(&said[at..], CLEAR).max(if is_back { starts(&said[at..], MARKED) } else { 0 });
        let behind = at + long;
        (long > 0 && behind < words.len()).then(|| Corrected {
            before: text(0, at),
            after: text(behind, words.len()),
        })
    })
}

/// The verb of "turning" and "closing", if it is one of `verbs`.
pub fn verb_of<'a>(doing: &str, verbs: &[&'a str]) -> Option<&'a str> {
    let stem = doing.strip_suffix("ing").or_else(|| doing.strip_suffix("in")).filter(|stem| stem.len() > 1)?;
    let doubled = {
        let letters: Vec<char> = stem.chars().collect();
        letters.len() > 2 && letters[letters.len() - 1] == letters[letters.len() - 2]
    };
    let is = |verb: &&&str| **verb == stem || verb.strip_suffix('e') == Some(stem) || doubled && **verb == &stem[..stem.len() - 1];
    verbs.iter().find(is).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn courtesy_has_many_forms() {
        for (said, rest) in [
            ("could you possibly make it dark", "make it dark"),
            ("i would really like it if you could pause", "pause"),
            ("is there any way you could dim it", "dim it"),
            ("id love for you to skip this", "skip this"),
            ("would you be able to lock it", "lock it"),
            ("can you do me a favour and mute it", "mute it"),
            ("i was just wondering if you could maybe open it", "open it"),
            ("you can close it", "close it"),
            ("do me a favor and lock it", "lock it"),
            ("see if you can find it", "find it"),
            // None of these is courtesy.
            ("is there a way to dim it", "is there a way to dim it"),
            ("i want to see it", "i want to see it"),
            ("do you think it is dark", "do you think it is dark"),
            ("see my files", "see my files"),
        ] {
            let words: Vec<&str> = said.split(' ').collect();
            assert_eq!(words[front(&words)..].join(" "), rest, "{said}");
        }
    }

    #[test]
    fn a_helper_has_a_name() {
        let rest = |request: &str| {
            let words: Vec<&str> = request.split(' ').collect();
            words[called(&words)..].join(" ")
        };
        for (request, wanted) in [
            ("hey Siri open it", "open it"),
            ("ok google turn it on", "turn it on"),
            ("alexa volume up", "volume up"),
            ("computer, mute", "mute"),
            ("Dear computer, lock", "lock"),
            ("computer off", "computer off"),
            ("google cats", "google cats"),
            ("hey, lock it", "hey, lock it"),
            ("siri", "siri"),
        ] {
            assert_eq!(rest(request), wanted, "{request}");
        }
    }

    #[test]
    fn what_is_taken_back() {
        for (request, wanted) in [
            ("open chrome, no wait, firefox", Some(("open chrome", "firefox"))),
            ("volume to 40, no, 50", Some(("volume to 40", "50"))),
            ("turn off the wifi, i mean the bluetooth", Some(("turn off the wifi", "the bluetooth"))),
            ("no, the other window", Some(("", "the other window"))),
            ("no i said louder", Some(("", "louder"))),
            ("sorry i meant brightness", Some(("", "brightness"))),
            ("no gaps no borders", None),
            ("no gaps, no borders", None),
            ("mute the sound, no notifications", None),
            ("bar to the left, no to the right", Some(("bar to the left", "to the right"))),
            ("wait for me", None),
            ("turn it up", None),
        ] {
            let got = corrected(request);
            assert_eq!(got.as_ref().map(|got| (got.before.as_str(), got.after.as_str())), wanted, "{request}");
        }
    }

    #[test]
    fn a_verb_is_found_behind_its_ing() {
        const VERBS: &[&str] = &["turn", "close", "put", "dim", "mute"];
        for (doing, verb) in [
            ("turning", Some("turn")),
            ("closing", Some("close")),
            ("putting", Some("put")),
            ("dimming", Some("dim")),
            ("ring", None),
            ("evening", None),
        ] {
            assert_eq!(verb_of(doing, VERBS), verb, "{doing}");
        }
    }
}

//! Questions about the desktop, and true answers to them.
//!
//! "Is the night light on" used to plan turning it on. A question is told
//! from its words before any plan is made, and is answered with what the
//! desktop says when it is asked. Nothing here changes anything, and what
//! cannot be read is said to be unread.
//!
//! An answer names what it is about, "The night light is off", so a question
//! that was taken for another one shows.

use crate::action::Action;
use crate::apps;
use crate::bind;
use crate::cards;
use crate::deed;
use crate::facts;
use crate::find::{key_lines, split, stem, told};
use crate::grammar::Lists;
use crate::hypr;
use crate::look;
use crate::media::clean;
use crate::outside;
use crate::request::{is_near, is_no_word, is_slip};
use crate::screen;
use crate::settings;
use crate::slot::Took;
use crate::switch::{flag, Switch};
use crate::system::{words, Paths, System};
use crate::timers;

mod menus;
mod told;
mod ways;

/// What the words of a request make of it.
#[derive(Debug, PartialEq)]
pub enum Asked {
    /// A change to make, as far as the words say.
    Change,
    /// How something is.
    State,
    /// How to do something, and what.
    HowTo(String),
    /// Which keys do something, and what.
    KeysFor(String),
    /// What a key does.
    Key(String),
    /// What a thing is, or anything else this desktop has no answer to, and
    /// what Makase can do.
    What,
    Makase,
    /// The password of a Wi-Fi network.
    Password,
}

/// The question in small letters, one space between words, and no more of
/// "what's" than "what is". A remark around it is left out.
pub fn plain(text: &str) -> String {
    let text = text.to_lowercase().replace('\u{2019}', "'");
    let mut out: Vec<String> = Vec::new();
    // The words that a new part of the sentence starts with.
    let mut starts: Vec<usize> = Vec::new();
    for word in text.split_whitespace() {
        let mark = |c: char| ",.!?;:\"".contains(c);
        let mut bare = word.trim_matches(mark);
        // In `super+,` the comma is the key.
        if bare.ends_with('+') {
            bare = word.trim_start_matches(mark).trim_end_matches(['?', '!']);
        }
        let forms = [
            ("what's", "what is"),
            ("whats", "what is"),
            ("wats", "what is"),
            ("what're", "what are"),
            ("wat", "what"),
            ("wut", "what"),
            ("wht", "what"),
            ("which's", "which is"),
            ("wich", "which"),
            ("whch", "which"),
            ("where's", "where is"),
            ("wheres", "where is"),
            ("how's", "how is"),
            ("how'd", "how do"),
            ("when's", "when is"),
            ("whens", "when is"),
            ("who's", "who is"),
            ("why's", "why is"),
            ("hows", "how is"),
            ("howto", "how to"),
            ("hw", "how"),
            ("i've", "i have"),
            ("there's", "there is"),
            ("wi-fi", "wifi"),
            ("colour", "color"),
            ("colours", "colors"),
            ("bat", "battery"),
            ("%", "percent"),
        ];
        match forms.iter().find(|(short, _)| *short == bare) {
            Some((_, long)) => out.extend(long.split(' ').map(String::from)),
            None if bare.is_empty() || bare == "-" => {}
            None => out.push(crate::reader::in_full(bare).to_string()),
        }
        if word.ends_with([',', '.', '!', '?', ';', ':']) || ["-", "but", "so", "and", "idk"].contains(&bare) {
            starts.push(out.len());
        }
    }
    let first = out.len();
    while out.len() > 1
        && [
            "hey", "hi", "hello", "ok", "okay", "so", "um", "uh", "and", "please", "makase", "omarchy", "wait", "quick", "question", "yo", "hmm", "sorry", "excuse", "btw",
            "morning", "evening", "afternoon", "hiya", "heya", "oh", "ah", "err", "erm", "well", "also", "oi",
        ]
        .contains(&out[0].as_str())
        // "Makase version" is about Makase.
        && !(out[0] == "makase" && out[1] == "version")
    {
        // "Excuse me" is two words.
        let more = usize::from(out[0] == "excuse" && out[1] == "me" && out.len() > 2);
        out.drain(..=more);
    }
    // "At how many hertz does my screen run" and "on which workspace am i".
    if out.len() > 3 && ["at", "on", "in", "from", "to", "for"].contains(&out[0].as_str()) && ["what", "which", "how"].contains(&out[1].as_str()) {
        out.remove(0);
    }
    let gone = first - out.len();
    let starts: Vec<usize> = starts.into_iter().filter_map(|at| at.checked_sub(gone)).filter(|at| (1..out.len()).contains(at)).collect();
    let text = without_remark(&out, &starts).unwrap_or_else(|| out.join(" "));
    let text = without_end(&text);
    let text = without_manners(text).map_or_else(|| text.to_string(), |text| without_end(&text).to_string());
    if is_about_being_heard(&text) {
        return "is my microphone muted".into();
    }
    text
}

/// What is only said around a question, at its end.
fn without_end(text: &str) -> &str {
    const ENDS: &[&str] = &[
        "please",
        "pls",
        "plz",
        "thanks",
        "thank you",
        "thx",
        "at the moment",
        "at present",
        "right now",
        "rn",
        "by any chance",
        "mate",
        "buddy",
        "bro",
        "dude",
        "man",
        "anyway",
        "exactly",
        "though",
        "i forgot",
        "i forget",
        "i keep forgetting",
        "i always forget",
        "on this thing",
        "on here",
        "in here",
        "up here",
        "over here",
        "on omarchy",
        "in omarchy",
        "on linux",
        "in linux",
        "on this computer",
        "on this laptop",
        "on this machine",
        "on this pc",
        "on my computer",
        "on my laptop",
        "on my pc",
        "on my machine",
        "on this desktop",
        "on this system",
        "without the mouse",
        "without a mouse",
        "without using the mouse",
    ];
    let mut text = text;
    while let Some(rest) = ENDS
        .iter()
        .find_map(|end| text.strip_suffix(end)?.strip_suffix(' '))
        .filter(|rest| rest.contains(' ') || ["time", "date", "battery"].contains(rest))
    {
        text = rest;
    }
    text
}

/// "Can they hear me" asks how the microphone is. "They can't hear me" wants it on.
fn is_about_being_heard(text: &str) -> bool {
    const WHO: &[&str] = &["they", "people", "anyone", "anybody", "everyone", "everybody", "others", "he", "she", "someone", "somebody"];
    let words: Vec<&str> = text
        .split(' ')
        .filter(|word| !["now", "right", "the", "still", "currently", "even", "actually"].contains(word))
        .collect();
    matches!(words[..], ["can" | "do" | "does" | "could" | "will", who, "hear", "me"] if WHO.contains(&who))
}

/// The question of "I'm in a meeting, is my mic muted" and of "is my mic on? They
/// can't hear me". Only a part that tells something is left out, never one that
/// could be an order.
fn without_remark(said: &[String], starts: &[usize]) -> Option<String> {
    const TELLS: &str = "need needs because cause no i i'm im i've ive i'll my the it it's its this that that's they they're we he she everyone everybody nobody someone somebody people sorry just there";
    const FIRM: &[&[&str]] = &[
        &["how", "do", "i"],
        &["how", "do", "you"],
        &["how", "can", "i"],
        &["how", "to"],
        &["what", "is", "my"],
        &["what", "is", "the"],
        &["am", "i"],
        &["do", "i", "have"],
    ];
    const SOFT: &[&str] = &["is", "are", "what", "which", "how", "where", "when", "why", "who", "does", "did", "do", "am"];
    let tells = |words: &[String]| words.first().is_some_and(|word| TELLS.split(' ').any(|one| one == word));
    // "Laptop feels warm, what temp is it". Words in front of a comma that say how
    // something is.
    let is_remark = starts.first().is_some_and(|end| {
        let says = ["is", "are", "feels", "feel", "seems", "looks", "sounds", "keeps", "gets", "got"];
        let waits = ["if", "when", "once", "while", "after", "as", "until", "make", "turn", "set", "remind"];
        let (first, more) = (said[0].as_str(), &said[1..*end]);
        more.iter().any(|word| says.contains(&word.as_str())) && !waits.contains(&first) && !SOFT.contains(&first)
    });
    let at = if tells(said) || is_remark {
        let firm = |at: &usize| FIRM.iter().any(|lead| said[*at..].iter().map(String::as_str).take(lead.len()).eq(lead.iter().copied()));
        // "I want to know what is my" is no remark but the question itself.
        let knows = [
            "know",
            "ask",
            "wondering",
            "wonder",
            "remember",
            "forgot",
            "forget",
            "figure",
            "sure",
            "idea",
            "see",
            "check",
            "tell",
        ];
        let is_held = |at: &usize| said[..*at].iter().rev().take(2).any(|word| knows.contains(&word.as_str()));
        let soft = |at: &&usize| SOFT.contains(&said[**at].as_str()) && said.len() > **at + 1;
        starts.iter().find(soft).copied().or_else(|| (2..said.len()).find(firm)).filter(|at| !is_held(at))?
    } else {
        // A remark behind the question. "A friend is asking" is one, too.
        let is_why = |words: &[String]| {
            let says = ["is", "are", "wants", "want", "needs", "asks", "asked"];
            let who = ["a", "someone", "somebody", "his", "her", "our", "got", "need", "want"];
            (2..=7).contains(&words.len()) && who.contains(&words[0].as_str()) && (words[0] == "need" || words[1..].iter().any(|word| says.contains(&word.as_str())))
        };
        let end = starts.iter().find(|at| tells(&said[**at..]) || is_why(&said[**at..]))?;
        return (SOFT.contains(&said[0].as_str()) && *end > 1).then(|| said[..*end].join(" "));
    };
    let question = said[at..].join(" ");
    // "My bar disappeared, how do I get it back" is about the bar.
    let verbs = "is are was has went disappeared keeps got looks vanished won't wont doesn't doesnt seems just";
    let is_in = |list: &str, word: &str| list.split(' ').any(|one| one == word);
    let before: Vec<&str> = said[..at].iter().map(String::as_str).collect();
    let from = before.iter().position(|word| ["my", "the", "this"].contains(word));
    let thing = from.and_then(|from| {
        // "I can't find the taskbar" names it at the end.
        let long = match from {
            0 => before.iter().position(|word| is_in(verbs, word))?,
            _ if is_in("find see lost hid lose", before[from - 1]) => before.len() - from,
            _ => return None,
        };
        (2..=4).contains(&long).then(|| before[from..from + long].join(" "))
    });
    match thing {
        Some(thing) if question.starts_with("how ") => {
            let it = |word: &str| if ["it", "them"].contains(&word) { thing.clone() } else { word.into() };
            Some(question.split(' ').map(it).collect::<Vec<_>>().join(" "))
        }
        _ => Some(question),
    }
}

/// Whether the question is too long to be about one fact.
pub fn is_long(question: &str) -> bool {
    plain(question).split(' ').count() > 10
}

/// The question in "could you tell me which theme this is" and in "please check
/// whether the mic is muted". `None` if there is none behind such words.
/// "Tell me when the battery is full" is a wish for later.
fn without_manners(text: &str) -> Option<String> {
    const LEADS: &[&str] = &[
        "please",
        "kindly",
        "could you",
        "can you",
        "would you",
        "will you",
        "tell me",
        "check",
        "check for me",
        "see",
        "find out",
        "look up",
        "may i ask",
        "might i ask",
        "can i ask",
        "could i ask",
        "i would like to know",
        "i should like to know",
        "i'd like to know",
        "i want to know",
        "do you know",
        "do you happen to know",
        "any idea",
        "anyone know",
        "does anyone know",
        "anybody know",
        "any clue",
        "no idea",
        "not sure",
        "i am not sure",
        "i'm not sure",
        "im not sure",
        "idk",
        "i do not know",
        "i don't know",
        "i dont know",
        "i forgot",
        "i forget",
        "i can't remember",
        "i cant remember",
        "i cannot remember",
        "i don't remember",
        "i can't figure out",
        "i cant figure out",
        "i need to know",
        "just curious",
        "curious",
        "let me know",
        "say",
        "show me",
        "teach me",
        "explain to me",
        "explain",
        "remind me",
        "me",
        "how do i know",
        "how can i know",
        "how do i tell",
        "how can i tell",
        "how do i check",
        "how can i check",
        "how do i see",
        "how can i see",
        "how do i find out",
        "how can i find out",
        "i wonder",
        "i was wondering",
    ];
    const IS: &[&str] = &["is", "are", "am", "was", "has", "does", "did"];
    let mut rest = text;
    while let Some(left) = after(rest, LEADS) {
        rest = left;
    }
    if rest.len() == text.len() {
        return None;
    }
    let words: Vec<&str> = rest.split(' ').collect();
    // "Remind me what to buy" is a reminder, and so is "remind me how to cook rice
    // in 20 minutes".
    let is_way = words[0] == "how" && ["to", "do", "can"].contains(words.get(1).unwrap_or(&""));
    let is_later = words
        .iter()
        .any(|word| word.starts_with(|c: char| c.is_ascii_digit()) || ["minute", "minutes", "hour", "hours", "tomorrow", "tonight", "later", "noon", "midnight"].contains(word));
    // "Remind me what my wifi is called" asks.
    let is_known = matches!(words[..], ["what" | "which", "my" | "the", ..]) && ["is", "am", "are"].iter().any(|is| words.contains(is)) && !words.contains(&"to");
    if text.contains("remind me") && (!is_way && !is_known || is_later) {
        return None;
    }
    // The card shows them, and here it would only be how many there are.
    if text.starts_with("show me") && words.iter().any(|word| word.starts_with("reminder")) {
        return None;
    }
    // "How do I see what is running" is about the way there.
    if text.starts_with("how ") && !matches!(words[..], ["if" | "whether" | "which" | "how", ..] | ["what", _, "i" | "my" | "this", ..]) {
        return None;
    }
    match words[..] {
        ["if" | "whether", "its" | "it's", _, ..] => Some(format!("is it {}", words[2..].join(" "))),
        ["if" | "whether", "i'm" | "im", _, ..] => Some(format!("am i {}", words[2..].join(" "))),
        ["what" | "which" | "who" | "whose" | "where" | "how" | "why", _, ..] | ["when", "does" | "is" | "do" | "will" | "did", _, ..] => Some(rest.into()),
        ["whether" | "if", _, ..] => {
            let at = words.iter().position(|word| IS.contains(word))?;
            Some([&[words[at]], &words[1..at], &words[at + 1..]].concat().join(" "))
        }
        // "Do you know the time"
        ["the" | "my", _, ..]
            if ["know", "ask", "out", "tell me"]
                .iter()
                .any(|verb| text[..text.len() - rest.len()].trim_end().ends_with(verb)) =>
        {
            Some(format!("what is {rest}"))
        }
        _ => None,
    }
}

/// The menu of Omarchy that "where do I choose the font" is about, by its id.
pub fn menu_for(request: &str, what: &str) -> Option<&'static str> {
    const CHOOSES: &str = "choose change pick select set switch edit configure adjust";
    // The first that is named counts: the language of the keyboard is the keyboard's.
    const MENUS: &[(&str, &str)] = &[
        ("keyboard", "setup.keyboard"),
        ("browser", "setup.default.browser"),
        ("links", "setup.default.browser"),
        ("terminal", "setup.default.terminal"),
        ("editor", "setup.default.editor"),
        ("font", "appearance.font"),
        ("fonts", "appearance.font"),
        ("theme", "appearance.theme"),
        ("themes", "appearance.theme"),
        ("wallpaper", "appearance.background"),
        ("background", "appearance.background"),
        ("timezone", "setup.region.timezone"),
        ("time-zone", "setup.region.timezone"),
        ("zone", "setup.region.timezone"),
        ("language", "setup.region.language"),
        ("default", "setup.default"),
        ("defaults", "setup.default"),
    ];
    let words: Vec<&str> = what.split(' ').collect();
    let is_asked = plain(request).starts_with("where ") && CHOOSES.split(' ').any(|verb| verb == words[0]);
    let found = || MENUS.iter().find(|(name, _)| words.contains(name));
    let is_size = words
        .iter()
        .any(|word| ["size", "bigger", "smaller", "color", "shortcut", "shortcuts", "profile"].contains(word));
    (is_asked && !is_size).then(found).flatten().map(|(_, id)| *id)
}

fn after<'a>(text: &'a str, starts: &[&str]) -> Option<&'a str> {
    starts
        .iter()
        .find_map(|start| text.strip_prefix(start).filter(|rest| rest.is_empty() || rest.starts_with(' ')).map(str::trim_start))
}

/// The chord a question names, such as `super+k` or `super shift y`. In "is
/// the super key remapped" the word after the modifier is no key. In
/// `super+pause` and "what does super pause open" it is one, whether Makase has
/// a name for it or not.
fn chord(text: &str) -> Option<String> {
    let modifier = |word: &str| ["super", "win", "cmd", "meta", "ctrl", "control", "alt", "shift"].contains(&word);
    let parts: Vec<&str> = text.split([' ', '+', '-']).filter(|part| !part.is_empty() && *part != "plus").collect();
    let start = parts.iter().position(|part| modifier(part))?;
    let mut keys: Vec<&str> = parts[start..].iter().copied().take_while(|part| modifier(part)).collect();
    let key = parts.get(start + keys.len())?;
    keys.push(bind::mark_key(key).unwrap_or(key));
    let named = keys.iter().map(|key| if ["win", "cmd", "meta"].contains(key) { "super" } else { key });
    let chord = bind::normal_form(&named.collect::<Vec<_>>().join("+")).ok()?;
    let is_joined = text.split(' ').any(|word| word.ends_with(&format!("+{key}")));
    let is_asked = match (&parts[..start], &parts[start + keys.len()..]) {
        ([.., "does"], [_, ..]) | ([.., "press" | "hit"], []) => true,
        (["what", "is"] | ["what", "key", "is"] | ["what", "is", _, "to"], []) | (["what", "is"], [_, "to"]) => true,
        (["is"], [then, ..]) => ["taken", "bound", "used", "free"].contains(then),
        _ => false,
    };
    let is_word = ["key", "keys", "button", "modifier", "combo"].contains(key);
    (is_joined || is_key(&chord) || is_asked && !is_word).then_some(chord)
}

fn is_key(chord: &str) -> bool {
    chord.rsplit(" + ").next().is_some_and(bind::is_key)
}

/// "The 3rd".
fn is_date(word: &str) -> bool {
    let number = ["st", "nd", "rd", "th"].iter().find_map(|end| word.strip_suffix(end));
    number.is_some_and(|number| number.parse::<u8>().is_ok_and(|day| (1..=31).contains(&day)))
}

/// A question that words of the topics turn up in by chance. "What's 17 times
/// 23" and "what time is it in Tokyo" were both told the time here.
fn is_beyond(text: &str) -> bool {
    const NOW: &str = "or we are am what which how is the it late time times date day today todays now current currently local here exactly exact right rn of in this week month year \
        do does you i have got please pls and on computer laptop pc machine desktop system screen clock moment at tell me to know makase omarchy again actually \
        already yet really just still even then so anyway a monday tuesday wednesday thursday friday saturday sunday weekend weekday holiday january december my your say says show give check can could would quick quickly thanks thank mate buddy bro dude man";
    const OPERATORS: &[&str] = &["times", "plus", "minus", "over", "divided", "multiplied", "x", "*", "/", "+", "-", "of", "^"];
    const AROUND: &str = "what is how much calculate compute work out the sum product by percent equals equal to = please pls tell me";
    let said: Vec<&str> = text.split(' ').collect();
    let has = |word: &str| said.contains(&word);
    let is_in = |list: &str, word: &str| list.split_whitespace().any(|known| known == word);
    let is_number = |word: &str| word.starts_with(|c: char| c.is_ascii_digit()) && word.trim_end_matches('%').parse::<f64>().is_ok();
    let numbers = said.iter().filter(|word| is_number(word)).count();
    let joined = |word: &str| {
        let sides: Vec<&str> = word.split(['*', '/', '+', '-', 'x']).collect();
        sides.len() > 1 && sides.iter().all(|side| is_number(side))
    };
    let operators = said.iter().any(|word| OPERATORS.contains(word)) && numbers > 1;
    // "Is 440 hz an a" is about a tone. The screen has to be in it, or this computer.
    let is_rate = said.windows(2).any(|pair| is_number(pair[0]) && is_in("hz hertz khz", pair[1]));
    if is_rate
        && !said.iter().any(|word| {
            is_in(
                "screen screens monitor monitors display displays refresh rate running run it this my tv projector on set",
                word,
            )
        })
    {
        return true;
    }
    if (operators || said.len() > 1 && said.iter().any(|word| joined(word)))
        && said.iter().all(|word| is_number(word) || joined(word) || OPERATORS.contains(word) || is_in(AROUND, word))
    {
        return true;
    }
    // "Time in Tokyo", and not "show the time in the bar".
    if let Some(at) = said.iter().position(|word| *word == "in").filter(|at| at + 1 < said.len()) {
        let asks = said[..at]
            .iter()
            .all(|word| is_in("what is the current time it tell me show now right local do you know", word));
        let here = "the my a an this that 12 24 12-hour 24-hour hour hours bar clock format minutes seconds here \
            am pm am/pm a.m p.m 12h 24h 12hr 24hr military standard digital panel topbar";
        if asks && said[..at].contains(&"time") && !said[at + 1..].iter().any(|word| is_in(here, word)) {
            return true;
        }
    }
    let asks = ["what", "which", "how", "who", "when", "do", "is"].contains(&said[0]);
    let known: Vec<&str> = NOW.split_whitespace().collect();
    // "How do I change the time zone" wants no clock read out.
    let is_way = said[0] == "how" && ["do", "to", "can", "could", "should", "would", "does"].contains(said.get(1).unwrap_or(&""));
    asks && !is_way
        && match topic(text) {
            // "What's on today" is about a calendar.
            Some(Now) if text.starts_with("what is on ") => true,
            // "What's today's date" is about today.
            Some(Now) => !said
                .iter()
                .map(|word| word.trim_end_matches("'s"))
                .all(|word| known.contains(&word) || is_slip(word, &known) || is_date(word)),
            // Whether they are silenced is no answer to how many there are.
            Some(Switched(Switch::DoNotDisturb)) => text.starts_with("how many") || has("who") || has("from"),
            _ => false,
        }
}

/// What people call a password. `misses` writes down nothing with one of these.
pub const PASSWORDS: &[&str] = &["password", "passwords", "passphrase", "passcode", "passwd", "password?", "pw", "pwd", "pass", "psk"];

/// "Is 440 hz an a" is about the number. "Is 5 ghz on" is about this desktop.
fn is_about_a_number(text: &str) -> bool {
    let said: Vec<&str> = text.split(' ').collect();
    let ["is" | "are", number, rest @ ..] = &said[..] else { return false };
    let sets = ["on", "set", "enabled", "active", "used", "selected", "ghz", "hour", "available"];
    number.starts_with(|c: char| c.is_ascii_digit()) && !rest.iter().any(|word| sets.contains(word)) && !number.ends_with("ghz")
}

/// "What's the wifi password", "wifi pw?" and "I forgot the network password".
/// Who wants to change it, or to join with it, asks for something else.
fn is_about_a_password(text: &str) -> bool {
    const NETWORKS: &[&str] = &["wifi", "wi-fi", "wireless", "network", "internet", "router", "ssid"];
    const OTHERWISE: &[&str] = &["change", "set", "reset", "join", "connect", "enter", "type", "remind", "bind", "new", "remove", "delete"];
    let has = |list: &[&str]| text.split(' ').any(|word| list.contains(&word));
    has(PASSWORDS) && has(NETWORKS) && !has(OTHERWISE)
}

/// The password of the neighbour's Wi-Fi. The one of this computer is no answer to that.
pub fn is_of_others(request: &str) -> bool {
    const OTHERS: &[&str] = &[
        "neighbour",
        "neighbor",
        "neighbours",
        "neighbors",
        "someone",
        "somebody",
        "else",
        "other",
        "another",
        "nearby",
        "upstairs",
        "downstairs",
        "door",
        "stranger",
    ];
    // "Someone needs the wifi password" is about this one.
    let text = plain(request);
    let is_near = |pair: &[&str]| {
        OTHERS.contains(&pair[0].trim_end_matches("'s").trim_end_matches('\'')) && ["wifi", "network", "internet", "router", "wireless"].contains(&pair[1].trim_end_matches("'s"))
    };
    let of_them = ["wifi of ", "network of ", "router of ", "internet of "]
        .iter()
        .filter_map(|lead| text.split_once(lead))
        .any(|(_, who)| who.split(' ').take(3).any(|word| OTHERS.contains(&word.trim_end_matches("'s"))));
    text.split(' ').collect::<Vec<_>>().windows(2).any(is_near) || of_them
}

/// Whether a question is about the weather, wherever and whenever. The card for it
/// has read the ones it can answer before this.
pub fn asks_for_weather(question: &str) -> bool {
    const WEATHER: &[&str] = &["weather", "forecast", "rain", "raining", "rainy", "snow", "snowing", "sunny", "umbrella"];
    let text = plain(question);
    // "Is the weather in the bar" is about the bar.
    let is_here = ["bar", "panel", "widget", "module", "theme", "background", "wallpaper"];
    let has = |list: &[&str]| text.split(' ').any(|word| list.contains(&word));
    let words: Vec<&str> = text.split(' ').collect();
    // "How hot is it in dubai", and not "how hot is it in there".
    let is_elsewhere = has(&["hot", "cold", "warm", "temperature", "windy", "sunny"])
        && words.iter().rposition(|word| *word == "in").is_some_and(|at| {
            let days = ["today", "tomorrow", "now", "tonight"];
            let end = words.iter().rposition(|word| !days.contains(word)).map_or(0, |last| last + 1);
            at + 1 < end && !matches!(facts::city(&words[at + 1..end]), Took::No)
        });
    // "Will it be cold tonight" and "how warm will it get today".
    let is_ahead = has(&[
        "cold", "colder", "warm", "warmer", "hot", "hotter", "cool", "cooler", "freezing", "chilly", "windy", "cloudy", "stormy", "foggy", "icy", "dry", "wet", "nice",
    ]) && has(&[
        "today",
        "tonight",
        "tomorrow",
        "later",
        "weekend",
        "week",
        "morning",
        "afternoon",
        "evening",
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ]) && matches!(words[..], ["will" | "is", "it", ..] | ["how", _, "will" | "is", "it", ..]);
    // "How warm is it gonna get" and "will I need a coat" are about later as well.
    let is_ahead = is_ahead
        || matches!(
            words[..],
            ["how", "cold" | "warm" | "hot" | "cool" | "windy", "is" | "will", "it", "gonna" | "going" | "get" | "be", ..]
        )
        || matches!(words[..], ["will" | "do", "i", "need", ..]) && has(&["coat", "jacket", "sunscreen", "scarf", "gloves", "raincoat", "sweater"]);
    (has(WEATHER) || is_elsewhere || is_ahead) && !has(&is_here)
}

/// "Weather on mars" and "will it rain tomorrow" ask, with no word that opens a
/// question. The card takes the weather of here and now, and nothing has an
/// answer to the others. "Weather in the bar" and "weather off" may be orders,
/// and so may be a list that starts with it. So it takes a place or a day.
fn is_weather(text: &str) -> bool {
    const DAYS: &str = "today tonight tomorrow now later monday tuesday wednesday thursday friday saturday sunday weekend week morning afternoon evening";
    // What is on the screen or sets how the weather is shown. None is a place.
    const SHOWN: &str = "top bottom left right side middle center centre corner bar topbar panel dock desktop screen display monitor workspace window widget module icon \
        app website site page menu browser terminal firefox chrome chromium click hover startup login boot super ctrl control alt shift win key \
        celsius fahrenheit metric imperial";
    // The places that have a "the" of their own.
    const THE: &str = "hague netherlands uk us usa philippines bahamas maldives alps";
    let is_in = |list: &str, word: &str| list.split_whitespace().any(|known| known == word);
    let mut said: Vec<&str> = text.split(' ').collect();
    while said.last().is_some_and(|word| ["please", "pls", "thanks"].contains(word)) {
        said.pop();
    }
    if said.iter().any(|word| ["and", "then"].contains(word) || word.contains('+')) || matches!(said[..], [.., "on" | "off"]) {
        return false;
    }
    let is_day = |words: &[&str]| match words {
        [before @ .., day] => is_in(DAYS, day) && before.iter().all(|word| is_in(DAYS, word) || is_in("this next on for the", word)),
        [] => true,
    };
    let is_place = |words: &[&str]| match words {
        [] | ["a" | "an" | "my" | "this" | "that", ..] => false,
        ["the", place, ..] => is_in(THE, place),
        place => !place.iter().any(|word| is_in(SHOWN, word)),
    };
    match said[..] {
        ["will", "it", "rain" | "snow", ..] | ["any", "rain" | "snow", ..] => true,
        ["temperature", "in", ref place @ ..] => !matches!(facts::city(place), Took::No),
        ["weather", "forecast", ref rest @ ..] | ["weather" | "forecast", ref rest @ ..] => match rest {
            rest if is_day(rest) => true,
            ["in" | "on" | "for" | "at", place @ ..] => is_place(place),
            place => !matches!(facts::city(place), Took::No),
        },
        _ => false,
    }
}

pub fn asked(typed: &str) -> Asked {
    let text = plain(typed);
    let text = text.as_str();
    // "My brother needs the wifi password, what is it" names it in the remark.
    let named_before = || {
        let whole: String = typed.to_lowercase().chars().filter(|c| !",.!?;:".contains(*c)).collect();
        let is_it = text == "what is it" || text.starts_with("what is ") && text.split(' ').any(|word| PASSWORDS.contains(&word));
        is_it && is_about_a_password(&whole)
    };
    if is_about_a_password(text) || named_before() {
        return Asked::Password;
    }
    // "Where can i find my recordings" is no way to do something.
    let finds = after(text, &["where can i", "where do i"]).is_some_and(|rest| after(rest, &["find", "see", "look for"]).is_some());
    let unplugs = text.contains(" i unplug") && topic(text) == Some(Battery);
    // "Can I make it two hours on this battery".
    let lasts = text.starts_with("can i ") && ["on battery", "on this battery", "on the battery", "on this charge"].iter().any(|on| text.contains(on));
    if asks_if_it_fits(text) || unplugs || lasts || finds && matches!(topic(text), Some(Recordings | Downloads | Screenshots)) {
        return Asked::State;
    }
    if is_beyond(text) || is_about_a_number(text) {
        return Asked::What;
    }
    const KEYS: &str = "key keys shortcut shortcuts hotkey hotkeys keybinding keybindings keybind binding combo chord";
    let is_key = |word: &str| KEYS.split(' ').any(|key| key == word);
    if [
        "what can you do",
        "what can i do",
        "what else can you do",
        "what can i ask",
        "what can i say",
        "what can i type",
        "what do you do",
        "what can makase do",
        "what can you help",
        "what can you help with",
        "what do i type",
        "what should i type",
        "what should i ask",
        "what does this do",
        "what is this",
        "what is makase",
        "what is this app",
        "what is this box",
        "what are you",
        "who are you",
        "who is this",
        "are you an ai",
        "are you a bot",
        "are you chatgpt",
        "is this ai",
        "is this an ai",
        "how do you work",
        "how does this work",
        "how does makase work",
        "how do i use this",
        "how do i use you",
        "how do i use makase",
        "how to use this",
        "how to use makase",
        "help",
        "help me",
    ]
    .iter()
    .any(|start| {
        let rest = after(text, &[start]);
        rest.is_some_and(|rest| {
            [
                "",
                "here",
                "you",
                "for me",
                "with this",
                "with you",
                "with",
                "me with",
                "to you",
                "in here",
                "box",
                "app",
                "thing",
                "for",
                "thing for",
                "app for",
                "box for",
                "thing do",
            ]
            .contains(&rest)
        })
    }) {
        return Asked::Makase;
    }
    let how = [
        "how do i",
        "how does one",
        "how might one",
        "how would one",
        "how can one",
        "how would you",
        "how does someone",
        "how do i go about",
        "how do people",
        "how might i",
        "how am i supposed to",
        "what do i do to",
        "what do i press to",
        "what should i press to",
        "what do i need to press to",
        "what do i hit to",
        "what do i have to press to",
        "what do i type to",
        "what is the easiest way to",
        "what is the quickest way to",
        "what is the fastest way to",
        "what is a way to",
        "what is the trick to",
        "how do you",
        "how can i",
        "how could i",
        "how would i",
        "how should i",
        "how to",
        "how do we",
        "how can you",
        "can i",
        "could i",
        "is there a way to",
        "is there any way to",
        "is it possible to",
        "any way to",
        "what is the way to",
        "what is the best way to",
        "is there a setting to",
        "where do i",
        "where can i",
        // The order of other languages.
        "how i can",
        "how i could",
        "how i do",
        "how i",
        "where i can",
        "where i",
        "what i press to",
        "what i have to press to",
        "what must i press to",
        "which key i press to",
    ];
    if let Some(what) = after(
        text,
        &[
            "what do i press for",
            "what do i hit for",
            "what should i press for",
            "what do i have to press for",
            "what i have to press for",
            "what i press for",
        ],
    )
    .filter(|what| !what.is_empty())
    {
        return Asked::KeysFor(what.into());
    }
    // "What is the proper way to shut down"
    let long = after(text, &["what is"])
        .and_then(|rest| rest.split_once(" way to "))
        .filter(|(before, _)| before.split(' ').count() <= 3);
    if let Some(rest) = after(text, &how).filter(|rest| !rest.is_empty()).or(long.map(|(_, rest)| rest)) {
        // Why somebody wants it changes nothing. A condition would.
        let whys = [" before i ", " because ", " so that ", " so nobody ", " so no one ", " since i "];
        let rest = whys.iter().find_map(|why| rest.split_once(why)).map_or(rest, |(rest, _)| rest);
        // "How do I lock the screen with the keyboard" asks for the keys.
        let with = ["with", "from", "using", "on"]
            .iter()
            .flat_map(|with| ["the", "my", "a"].map(|the| format!(" {with} {the} keyboard")));
        if let Some(what) = with.chain([" with a key".into(), " with keys".into()]).find_map(|with| rest.strip_suffix(with.as_str())) {
            return Asked::KeysFor(what.into());
        }
        // "How do I go to the next workspace", and "how do I quickly mute".
        let rest = after(rest, &["quickly", "easily", "actually", "properly", "then", "even"])
            .filter(|rest| !rest.is_empty())
            .unwrap_or(rest);
        return Asked::HowTo(rest.to_string());
    }
    // "How screenshot", and not "how much battery" or "how loud".
    if let Some(rest) = after(text, &["how"]) {
        const MEASURES: &str =
            "much many long far big small large tall heavy deep hard little loud quiet old new bright dark fast slow strong weak high low full hot warm cold good bad soon often dim late is are was do does did \
            can could would should will am about come the my your wide thick transparent charged busy";
        let first = rest.split(' ').next().unwrap_or("");
        // "How round are the corners" asks for a measure, whatever the word is.
        let is_measure = ["is", "are", "was", "does", "do", "did"].contains(&rest.split(' ').nth(1).unwrap_or(""));
        if rest.contains(' ') && !is_measure && !MEASURES.split_whitespace().any(|word| word == first) || ["screenshot", "lock"].contains(&rest) {
            return Asked::HowTo(after(rest, &["2"]).unwrap_or(rest).to_string());
        }
    }
    // Nobody wants a French keyboard with "can you understand French".
    if after(text, &["can you", "could you", "do you"]).is_some_and(|rest| ["understand", "speak", "think", "feel", "hear", "know"].contains(&rest.split(' ').next().unwrap_or("")))
        || text.starts_with("do you like ")
    {
        return Asked::What;
    }
    // Orders that are worded as questions.
    if after(
        text,
        &[
            "can you",
            "could you",
            "would you",
            "will you",
            "can we",
            "can u",
            "what about",
            "how about",
            "why don't you",
            "why not",
        ],
    )
    .is_some()
    {
        return Asked::Change;
    }
    let mut parts = text.split(' ');
    let (first, second) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let opens = match first {
        "is" | "are" | "does" | "did" | "what" | "which" | "why" | "who" | "whose" | "was" | "were" | "has" | "isn't" | "aren't" | "should" => true,
        "am" => second == "i",
        "got" => ["the", "any"].contains(&second),
        "any" | "anything" => matches!(topic(text), Some(Reminders | Updates | Windows | Music)),
        // "Will you" was an order already.
        "will" => ["i", "my", "the", "it", "this", "that", "there"].contains(&second),
        // "Can someone turn the music off" is an order.
        "can" => {
            ["people", "they", "anyone", "anybody", "others", "everyone", "he", "she", "someone", "somebody"].contains(&second)
                && ["hear", "see", "listen", "watch", "record"].contains(&text.split(' ').nth(2).unwrap_or(""))
        }
        "do" => ["i", "you", "my", "we"].contains(&second),
        "have" => second == "i",
        // "When I type, hide the pointer" is an order.
        "when" => ["does", "do", "will", "is", "did", "was", "are"].contains(&second),
        "where" => ["is", "are", "does", "do", "did", "will"].contains(&second),
        "how" => true,
        _ => false,
    };
    let asks = opens || typed.trim_end().ends_with('?');
    // "Current font" and "tell me the theme" ask, too.
    let told = after(
        text,
        &[
            "show me the current",
            "show the current",
            "show my current",
            "show current",
            "what the current",
            "tell me",
            "current",
            "my current",
        ],
    );
    // "Tell me when I'm offline" is a wish for later, and "tell me when the screen
    // locks" is none.
    let is_later = |rest: &str| rest.starts_with("when ") && !rest.ends_with(" is") && topic(rest) != Some(IdleTimes);
    if told.is_some_and(|rest| !is_later(rest) && topic(rest).is_some()) || !opens && asks_without_a_verb(text) {
        return Asked::State;
    }
    if !opens && (is_weather(text) || topic(text) == Some(Makase)) {
        return Asked::State;
    }
    // "Shortcut for Discord" wants a new one, as there is none, and "keybinding for"
    // is what people say who make one.
    let is_there = |what: &&str| ways::has(what) && !text.starts_with("keybind") || typed.trim_end().ends_with('?') && !what.contains('+');
    if let Some(what) = key_named(text).filter(is_there).filter(|_| !opens) {
        return Asked::KeysFor(what.into());
    }
    // "Nord?" and "bar at the bottom?" are orders said softly. "Bluetooth
    // on?" has nothing in it to change to.
    if !opens {
        let bare = |word: &str| ["on", "off", "size", "muted", "enabled", "disabled", "hidden", "now", "the", "my", "current", "level"].contains(&word) || topic(word).is_some();
        // "Battery ok for a 2 hour movie?" has nothing in it to change either.
        let is_fact = |word: &str| matches!(topic(word), Some(Battery | Disk | Memory | Heat | Uptime | Processor | Address));
        let tells = is_fact(first) || ["enough", "much", "still"].contains(&first) && text.split(' ').any(is_fact);
        if asks && tells {
            return Asked::State;
        }
        let known = asks && topic(text).is_some() && text.split(' ').all(bare);
        return if known { Asked::State } else { Asked::Change };
    }
    let has_key = text.split(' ').any(is_key) || ["which button", "what button", "what is the button"].iter().any(|lead| text.starts_with(lead));
    let is_key = |word: &str| is_key(word) || word == "button";
    if let Some(chord) = chord(text) {
        return Asked::Key(chord);
    }
    let which = matches!(first, "what" | "which" | "is" | "where" | "does" | "do");
    if which && has_key {
        // "Which key is the app launcher" and "is there a key for sound".
        let skip = [
            "what", "which", "is", "are", "the", "do", "does", "i", "there", "a", "an", "any", "have", "where", "to", "for", "my", "of", "will", "can", "press", "use", "should",
        ];
        let rest: Vec<&str> = text.split(' ').skip_while(|word| skip.contains(word) || is_key(word)).collect();
        // "What are the keyboard shortcuts" asks for all of them.
        if rest.is_empty() {
            return Asked::KeysFor("keybindings".into());
        }
        return Asked::KeysFor(rest.join(" "));
    }
    // "Where is the start menu", and not "where is my phone".
    if let Some(rest) = after(text, &["where is", "where are"]).filter(|rest| topic(text).is_none() && ways::has(rest)) {
        return Asked::KeysFor(rest.to_string());
    }
    if let Some(rest) = after(text, &["what opens", "what launches", "what starts"]).filter(|rest| !rest.is_empty()) {
        return Asked::KeysFor(rest.to_string());
    }
    // Here the verb says which key it is.
    if let Some(rest) = after(text, &["what"]).filter(|rest| rest.starts_with("closes ")) {
        return Asked::KeysFor(rest.to_string());
    }
    // "What if I turn off the wifi" is not about how it is now.
    if after(text, &["what if", "what happens if"]).is_some() {
        return Asked::What;
    }
    // What a thing is or does. It has no value to tell.
    if first == "what" && (text.split(' ').skip(1).take(2).any(|word| ["a", "an"].contains(&word)) || text.ends_with(" do") || text.ends_with(" mean")) {
        return Asked::What;
    }
    Asked::State
}

/// What "shortcut for the browser" and "lock screen shortcut" want the key for.
fn key_named(text: &str) -> Option<&str> {
    const MAKES: &[&str] = &[
        "add", "make", "create", "new", "remove", "delete", "change", "set", "bind", "unbind", "assign", "use", "show", "open", "edit", "disable", "my", "custom", "keyboard",
        "super", "turn", "list", "all",
    ];
    const FRONT: &[&str] = &[
        "shortcut for",
        "shortcut to",
        "hotkey for",
        "hotkey to",
        "key for",
        "key to",
        "keys for",
        "keys to",
        "keybind for",
        "keybinding for",
        "button for",
        "button to",
        "keyboard shortcut for",
        "keyboard shortcut to",
    ];
    const BEHIND: &[&str] = &[" keyboard shortcut", " shortcut", " shortcuts", " hotkey", " keybinding", " keybind"];
    let is_wish = text.split(' ').any(|word| ["want", "need", "new", "different", "another", "own"].contains(&word));
    if is_wish {
        return None;
    }
    let is_free = |what: &&str| !what.is_empty() && !MAKES.contains(&what.split(' ').next().unwrap_or("")) && what.split(' ').count() <= 5;
    let front = after(text, FRONT).filter(|what| !what.is_empty());
    front.or_else(|| BEHIND.iter().find_map(|end| text.strip_suffix(end)).filter(is_free))
}

/// "Battery percentage", "mic status" and "name of the theme" ask as well. Every
/// word has to be for the thing or for how it is, so "performance mode" and
/// "battery saver" are no questions.
fn asks_without_a_verb(text: &str) -> bool {
    const HOW: &str = "status level percentage percent current life name number version reading strength signal";
    const ORDERS: &str = "on off up down in to set saver mode limit bar change need want use off all full 12 24";
    if ["show me the time", "show me the date"].contains(&text) {
        return true;
    }
    let Some(topic) = topic(text) else { return false };
    let said: Vec<&str> = text.split(' ').collect();
    // "Mic on or off", and not "turn the mic on or off".
    if text.ends_with(" on or off") && !["turn", "switch", "toggle", "set"].contains(&said[0]) {
        return beside(text, topic).is_empty();
    }
    let has = |list: &str| said.iter().any(|word| list.split(' ').any(|one| one == *word));
    let shows = ["show", "see", "check", "view"].contains(&said[0]);
    // "Browser left notes right" puts them there.
    let is_rest = has("left remaining") && !has("right") && matches!(topic, Battery | Disk | Memory | Reminders);
    let is_told = (has(HOW) || is_rest) && !(shows && has("percentage")) || matches!(topic, Battery | Now | Version | Heat | Uptime | Kernel | Zone) && !said.contains(&"show");
    let is_set = said.iter().any(|word| word.chars().any(|c| c.is_ascii_digit()));
    // Whether it is on is not its name.
    let is_its_name = has("name") && matches!(topic, Switched(_) | Bluetooth);
    is_told && !is_its_name && !is_set && !has(ORDERS) && beside(text, topic).is_empty()
}

/// The same question as a card takes it, for one that no phrase of the cards fits.
pub fn fact_asked(request: &str) -> Option<String> {
    let text = plain(request);
    if let Some(place) = told::weather_wanted(&text) {
        return Some(format!("set the weather place to {place}"));
    }
    told::asked(&text).map(String::from).or_else(|| Some(format!("installed here {}", told::app_asked(&text)?)))
}

/// The entries of the menu, the newest Omarchy's first, for "where is the setting for
/// the mouse speed". `None` for what is no setting.
pub fn menus_for(request: &str) -> Option<&'static [&'static str]> {
    menus::ids(menus::looked_for(&plain(request))?)
}

/// The same for "how do I" of something nothing here can do.
pub fn menus_of(what: &str) -> Option<&'static [&'static str]> {
    menus::ids(what)
}

/// The key of a panel that holds the settings somebody looks for.
pub fn panel_for(request: &str, listing: &str) -> Option<String> {
    let text = plain(request);
    ways::known(menus::looked_for(&text)?, listing)
}

/// The keys for something, by what people call it, by the order of a card that
/// has one, or by what Omarchy says each key does.
pub fn known_keys(what: &str, listing: &str) -> Option<String> {
    ways::known(what, listing).or_else(|| ways::known(&ways::as_order(what)?, listing))
}

/// The same with the first word as an order, if it is none yet.
pub fn order_of(what: &str) -> String {
    ways::as_order(what).unwrap_or_else(|| what.into())
}

/// The keys for something, by what Omarchy says each key does.
pub fn keys_for(what: &str, listing: &str) -> Option<String> {
    // Words that go with any key, on either side.
    const IDLE: &[&str] = &[
        "open",
        "launch",
        "take",
        "press",
        "hit",
        "do",
        "another",
        "different",
        "other",
        "opens",
        "launches",
        "takes",
        "next",
        "menu",
        "app",
        "current",
        "active",
        "universal",
        "toggle",
    ];
    let what = match what.trim().trim_start_matches("the ").trim_start_matches("my ") {
        "app launcher" | "launcher" | "application launcher" | "app menu" | "apps menu" => "apps",
        "file explorer" | "files" | "file browser" => "file manager",
        "wallpaper" | "change wallpaper" | "change the wallpaper" | "wallpaper switcher" => "background switcher",
        "wifi" | "wi-fi" => "network",
        "mutes the sound" | "mutes the audio" | "mutes the volume" | "mutes sound" => "mute",
        "mutes the mic" | "mutes the microphone" | "mutes my mic" | "mutes my microphone" => "mute microphone",
        other => other,
    };
    let idle = |word: &String| IDLE.iter().any(|idle| stem(idle) == *word);
    let mut need = told(what);
    if need.iter().any(|word| !idle(word)) {
        need.retain(|word| !idle(word));
    }
    if need.is_empty() {
        return None;
    }
    let said: Vec<String> = split(what).iter().map(|word| stem(word)).collect();
    // The fewest words that were not asked for, then the most that were.
    // Of ten workspaces, the first.
    type Rank = (usize, usize, bool);
    let mut best: Option<(Rank, &str, Vec<&str>)> = None;
    for (keys, does) in key_lines(listing) {
        let has: Vec<String> = split(does).iter().map(|word| stem(word)).collect();
        if !need.iter().all(|word| has.contains(word)) {
            continue;
        }
        let number = |word: &String| word.chars().all(|c| c.is_ascii_digit());
        let extra = told(does).iter().filter(|word| !need.contains(word) && !idle(word) && !number(word)).count();
        let shared = has.iter().filter(|word| said.contains(word)).count();
        let numbered = does.ends_with(|c: char| c.is_ascii_digit());
        let rank = (extra, usize::MAX - shared, numbered && !does.ends_with(" 1"));
        match &mut best {
            Some((held, same, all)) if *held == rank && *same == does => all.push(keys),
            Some((held, ..)) if *held <= rank => {}
            _ => best = Some((rank, does, vec![keys])),
        }
    }
    let ((extra, ..), does, mut keys) = best?;
    // "Change my password" is not done by opening Passwords, and no panel of the
    // bar brings the bar back.
    const MAKES: &[&str] = &[
        "change", "add", "create", "remove", "delete", "reset", "rename", "edit", "make", "install", "fix", "get", "bring", "move", "turn", "disable", "enable", "set", "put",
        "stop",
    ];
    let first = split(what).first().cloned().unwrap_or_default();
    let is_place = told(does).len() == 1 && !["menu", "switcher"].iter().any(|word| does.to_lowercase().contains(word)) || does.starts_with("Bar panel");
    // What swaps or shrinks a window is no answer to who did not ask for that.
    const ACTS: &[&str] = &["swap", "expand", "shrink", "dismiss", "cycle", "clear", "resize", "close", "former", "scroll", "reveal"];
    let acts = split(does).first().cloned().unwrap_or_default();
    let is_other = ACTS.contains(&acts.as_str()) && !said.contains(&stem(&acts));
    // "Reset everything" and "close the menu" have a verb that was found, and a
    // thing that was not. The key to mute is for all the sound, not for one app.
    let things = || {
        split(what)
            .into_iter()
            .skip(1)
            .filter(|word| !["it", "this", "that", "the", "a"].contains(&word.as_str()))
            .count()
    };
    let is_only_the_verb = extra > 0 && need.len() == 1 && need[0] == stem(&first) && things() > 0;
    let is_all_sound = does == "Mute" && split(what).iter().any(|word| ["app", "apps", "one", "tab"].contains(&word.as_str()));
    if is_only_the_verb || is_all_sound {
        return None;
    }
    if extra > 1 || is_other || (is_place || extra > 0) && MAKES.contains(&first.as_str()) && !split(does).contains(&first) {
        return None;
    }
    // A media key is only worth a word when there is no other.
    if keys.iter().any(|key| !key.contains("XF86")) {
        keys.retain(|key| !key.contains("XF86"));
    }
    keys.truncate(2);
    let more = if does.ends_with(" 1") { ", and so on" } else { "" };
    Some(format!("{does}: {}{more}", ways::in_words(&keys.join(" or ").replace(" / ", " or "))))
}

/// What one chord does now.
pub fn key_does(keys: &str, listing: &str) -> String {
    match bind::find_conflict(listing, keys) {
        Some(does) => format!("{keys}: {does}."),
        None if !is_key(keys) => format!("{keys} is not in the list of keybindings."),
        None => format!("{keys} does nothing yet."),
    }
}

/// Omarchy's own key for what an action does, and what it calls it. Only
/// where the key does the very same thing.
pub fn shortcut(action: &Action, listing: &str) -> Option<(String, String)> {
    const SAME: &[(&str, &str)] = &[
        ("system lock", "Lock system"),
        ("capture screenshot", "Screenshot"),
        ("toggle bar", "Toggle top bar"),
        ("hyprland window gaps toggle", "Toggle window gaps"),
        ("hyprland window single square aspect toggle", "Toggle single-window square aspect"),
        ("hyprland window close all", "Close all windows"),
        ("hyprland workspace layout toggle", "Cycle workspace layout"),
        ("hyprland monitor scaling up", "Monitor scaling up"),
        ("hyprland monitor scaling down", "Monitor scaling down"),
        ("hyprland monitor internal toggle", "Toggle laptop display"),
        ("toggle notification silencing", "Toggle silencing notifications"),
        ("shell notifications dismissAll", "Dismiss all notifications"),
        ("shell notifications dismissOne", "Dismiss last notification"),
        ("shell notifications showHistory", "Open notification history"),
        ("reminder show", "Show reminders"),
        ("reminder clear", "Clear reminders"),
        ("menu summon root", "Omarchy menu"),
        ("menu summon apps", "Apps"),
        ("menu summon capture", "Capture menu"),
        ("menu summon toggle", "Toggle menu"),
        ("menu summon hardware", "Hardware menu"),
        ("menu summon system", "System menu"),
        ("menu summon background", "Background switcher"),
        ("menu summon theme", "Theme menu"),
        ("menu summon share", "Share"),
        ("shell shell toggle omarchy.clipboard", "Clipboard manager"),
        ("shell shell toggle omarchy.emojis", "Emojis"),
        ("shell shell toggle omarchy.audio", "Audio"),
        ("shell shell toggle omarchy.bluetooth", "Bluetooth"),
        ("shell shell toggle omarchy.monitor", "Display"),
        ("shell shell toggle omarchy.network", "Network"),
        ("shell shell toggle omarchy.power", "Power"),
    ];
    let Action::Cmd { argv } = action else { return None };
    // Turning it on or off is the same key, which flips it.
    let line = crate::switch::of(argv).map_or_else(|| argv.clone(), |(switch, _)| switch.toggle()).join(" ");
    let (_, does) = SAME.iter().find(|(command, _)| *command == line)?;
    let (keys, does) = key_lines(listing).find(|(keys, named)| named == does && !keys.contains("XF86"))?;
    Some((does.to_string(), keys.split(" / ").next().unwrap_or(keys).to_string()))
}

pub fn asks_why(question: &str) -> bool {
    plain(question).starts_with("why ")
}

/// The answer to a "why". How the thing is now helps only if the question is
/// about that and no other: "why is the fan on all the time" got the time.
pub fn not_why(question: &str, topic: Topic, told: &str) -> String {
    const WHY: &str = "Makase cannot tell why.";
    let text = plain(question);
    let more = beside(&text, topic).join(" ");
    match topic {
        Now => WHY.into(),
        // "Why is the fan so loud".
        Volume | Brightness if !["", "why"].contains(&more.as_str()) => WHY.into(),
        _ if crate::cover::names_nothing(&more) => format!("{WHY} {told}"),
        _ => WHY.into(),
    }
}

/// Whether what somebody wants to find out is how this desktop is: "my ip
/// address" and "how much space is left". "How long an iPhone battery lasts"
/// is for the web.
pub fn is_about_here(what: &str) -> bool {
    let question = plain(&format!("find out {what}"));
    let Some(topic) = topic(&question).filter(|_| matches!(asked(&question), Asked::State)) else {
        return false;
    };
    let mine = question.split(' ').any(|word| ["my", "this", "i", "me"].contains(&word));
    let more = beside(&question, topic).iter().any(|word| *word != "why");
    // "Why the fan is so loud" is about no volume.
    !more || (mine || question.starts_with("why the ")) && !matches!(topic, Volume | Brightness)
}

/// Something the desktop can be asked about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Topic {
    Switched(Switch),
    Setting(&'static str),
    Theme,
    Themes,
    Fonts,
    Font,
    TextSize,
    Background,
    BarPosition,
    BarBackground,
    DockPosition,
    DockVisibility,
    Corners,
    Transparency,
    Layout,
    Gaps,
    Animations,
    Volume,
    Bluetooth,
    Network,
    Band,
    Dns,
    Awake,
    IdleTimes,
    Brightness,
    Power,
    Battery,
    BatteryLimit,
    Version,
    Browser,
    Terminal,
    Editor,
    Scaling,
    Resolution,
    Reminders,
    ClockStyle,
    Now,
    Touchpad,
    Touchscreen,
    Workspace,
    Windows,
    Recording,
    Screenshots,
    Updates,
    Music,
    Disk,
    Memory,
    Address,
    Makase,
    Airplane,
    Shutdown,
    Mode,
    Vpn,
    Heat,
    Uptime,
    Processor,
    Name,
    Kernel,
    Zone,
    Output,
    Input,
    Devices,
    Recordings,
    Downloads,
}

use Topic::*;

/// The words that name each. All words of one entry have to be there, and
/// the entry with the most of them counts. Of two the same, the first.
const NAMED: &[(Topic, &[&str])] = &[
    (Themes, &["themes", "what themes", "which themes", "themes installed", "theme installed"]),
    (Fonts, &["fonts", "fonts installed", "which fonts", "what fonts"]),
    (TextSize, &["text size", "font size", "text big", "font big", "text large"]),
    (Theme, &["theme", "color theme", "color scheme", "colorscheme"]),
    (Font, &["font", "typeface"]),
    (BarBackground, &["bar background", "bar transparent", "bar glassy", "bar opaque"]),
    (Background, &["wallpaper", "background", "picture desktop", "image desktop", "photo desktop"]),
    (Switched(Switch::Bar), &["bar hidden", "bar shown", "bar visible", "bar showing", "bar on", "bar off"]),
    (
        BarPosition,
        &[
            "bar",
            "which side bar",
            "what side bar",
            "which edge bar",
            "where bar on",
            "bar on left",
            "bar on right",
            "bar on top",
            "bar on bottom",
        ],
    ),
    (
        DockVisibility,
        &[
            "dock hidden",
            "dock on",
            "dock off",
            "dock visible",
            "dock shown",
            "dock autohide",
            "dock auto-hide",
            "dock",
        ],
    ),
    (
        DockPosition,
        &[
            "where dock",
            "which side dock",
            "what side dock",
            "dock position",
            "dock on left",
            "dock on right",
            "dock on top",
            "dock on bottom",
            "dock side",
            "dock left",
            "dock right",
            "dock bottom",
            "dock top",
        ],
    ),
    (Corners, &["corner", "corners radius", "rounding", "windows rounded", "window corners"]),
    (Transparency, &["transparency", "windows transparent", "window transparent", "windows opaque"]),
    (Layout, &["workspace layout", "window layout", "tiling layout", "default layout", "layout"]),
    (Gaps, &["gaps", "window gaps"]),
    (Switched(Switch::Square), &["square window", "square aspect"]),
    (Animations, &["animations"]),
    (
        Switched(Switch::Microphone),
        &[
            "mic",
            "microphone",
            "mic muted",
            "microphone muted",
            "mic on",
            "mic off",
            "i muted",
            "hear me",
            "people hear",
            "they hear",
            "anyone hear",
        ],
    ),
    (
        Switched(Switch::Speakers),
        &[
            "sound muted",
            "volume muted",
            "audio muted",
            "muted",
            "speakers muted",
            "sound on",
            "sound off",
            "i hear",
            "audio on",
            "audio off",
            "sound",
        ],
    ),
    (Volume, &["volume", "loud", "loud sound", "loud audio", "sound level", "audio level", "loud speakers"]),
    (Switched(Switch::NightLight), &["night light", "nightlight", "blue light", "night mode", "night shift"]),
    (
        Switched(Switch::DoNotDisturb),
        &[
            "not disturb",
            "dnd",
            "notifications silenced",
            "notifications",
            "notifications muted",
            "notifications on",
            "notifications off",
        ],
    ),
    (
        IdleTimes,
        &[
            "screen lock",
            "lock when",
            "lock",
            "locks",
            "idle",
            "lock timeout",
            "screensaver start",
            "when screensaver",
            "how long screensaver",
            "screen turn off",
            "screen go dark",
            "screen goes dark",
            "screen going dark",
            "screen turn dark",
            "screen black",
            "screen blank",
            "screen sleep",
            "when screen off",
        ],
    ),
    (Switched(Switch::Screensaver), &["screensaver", "screensaver on", "screensaver off"]),
    (Awake, &["stay awake", "caffeine", "keep awake", "stay awake on"]),
    (Bluetooth, &["bluetooth"]),
    (Band, &["wifi band", "network band"]),
    (
        Network,
        &[
            "wifi",
            "network",
            "internet",
            "online",
            "offline",
            "ssid",
            "ethernet",
            "ethernet plugged in",
            "cable plugged in",
            "connected",
            "wifi signal",
        ],
    ),
    (Dns, &["dns"]),
    (
        Setting("input.kb_layout"),
        &["keyboard layout", "keyboard language", "layout keyboard use", "keyboard set", "keyboard english"],
    ),
    (Setting("keyboard.caps_lock"), &["caps lock", "capslock", "caps"]),
    (Setting("input.repeat_rate"), &["key repeat", "repeat rate"]),
    (Setting("input.repeat_delay"), &["repeat delay"]),
    (Setting("input.touchpad.natural_scroll"), &["natural scrolling", "natural scroll", "scroll direction"]),
    (Setting("input.touchpad.tap_to_click"), &["tap click", "tap to click"]),
    (
        Setting("input.sensitivity"),
        &["mouse speed", "pointer speed", "cursor speed", "mouse sensitivity", "pointer sensitivity", "mouse fast"],
    ),
    (Setting("input.accel_profile"), &["mouse acceleration", "pointer acceleration", "acceleration"]),
    (Setting("input.follow_mouse"), &["focus follow", "focus follows mouse"]),
    (Setting("general.border_size"), &["border", "border size", "border width", "border thick"]),
    (Setting("general.col.active_border"), &["border color", "color border"]),
    (Setting("decoration.blur.enabled"), &["blur", "blur on"]),
    (Setting("decoration.shadow.enabled"), &["shadows", "shadow"]),
    (Setting("decoration.dim_inactive"), &["dimming", "windows dim", "inactive dim"]),
    (Setting("misc.vrr"), &["vrr", "variable refresh", "adaptive sync", "freesync", "variable refresh rate"]),
    (Setting("general.allow_tearing"), &["tearing"]),
    (Setting("cursor.zoom_factor"), &["screen zoom", "zoom"]),
    (Brightness, &["brightness", "screen bright", "screen dark", "screen dim", "bright"]),
    (
        Power,
        &[
            "power profile",
            "power mode",
            "performance mode",
            "power saver",
            "performance",
            "power saving",
            "power plan",
            "battery saver",
            "battery saving",
            "eco mode",
        ],
    ),
    (BatteryLimit, &["charge limit", "battery limit", "charging limit"]),
    (
        Battery,
        &[
            "battery",
            "charging",
            "charge",
            "power level",
            "battery level",
            "battery left",
            "plugged in",
            "laptop last",
            "computer last",
            "laptop die",
            "juice left",
            "power left",
            "unplugged",
        ],
    ),
    (Makase, &["makase version", "version makase"]),
    (
        Heat,
        &[
            "temperature",
            "temperatures",
            "temp",
            "temps",
            "overheating",
            "hot computer",
            "hot laptop",
            "hot cpu",
            "hot processor",
            "hot gpu",
            "warm computer",
            "warm laptop",
            "warm cpu",
            "how hot",
            "how warm",
            "cpu temp",
            "gpu temp",
        ],
    ),
    (
        Uptime,
        &[
            "uptime",
            "how long computer on",
            "how long laptop on",
            "how long computer running",
            "how long laptop running",
            "how long computer up",
            "last restart",
            "last restarted",
            "last reboot",
            "last rebooted",
            "last boot",
            "last booted",
            "when restart",
            "when reboot",
            "when boot",
            "last turned on",
            "last shut down",
            "since when computer",
            "since when laptop",
        ],
    ),
    (Processor, &["processor", "cpu", "cores", "threads"]),
    (
        Name,
        &[
            "hostname",
            "username",
            "user name",
            "computer name",
            "computer called",
            "laptop called",
            "which user",
            "what user",
            "logged in",
            "signed in",
            "name computer",
            "name laptop",
        ],
    ),
    (Kernel, &["kernel", "kernel version", "linux version", "linux kernel"]),
    (Zone, &["time zone", "timezone"]),
    (
        Output,
        &[
            "sound output",
            "audio output",
            "which output",
            "what output",
            "which speakers",
            "which speaker",
            "what speakers",
            "what speaker",
            "output device",
            "sound coming",
            "audio coming",
            "sound go",
            "sound going",
            "music coming",
            "music going",
            "sound headphones",
            "sound through",
            "sound device",
            "audio device",
            "where sound",
            "where audio",
            "where music",
        ],
    ),
    (
        Input,
        &[
            "which mic",
            "what mic",
            "which microphone",
            "what microphone",
            "audio input",
            "sound input",
            "input device",
            "which input",
            "what input",
        ],
    ),
    (
        Devices,
        &[
            "bluetooth devices",
            "devices connected",
            "devices paired",
            "headphones connected",
            "headset connected",
            "mouse connected",
            "keyboard connected",
            "bluetooth connected",
            "connected bluetooth",
            "anything connected",
        ],
    ),
    (
        Recordings,
        &[
            "where recordings",
            "where recording",
            "where recorded",
            "recordings saved",
            "recording saved",
            "recordings stored",
            "recordings go",
            "recordings folder",
            "where screencasts",
            "where video saved",
        ],
    ),
    (Airplane, &["airplane mode", "aeroplane mode", "flight mode"]),
    (
        Shutdown,
        &[
            "shutdown scheduled",
            "shutdown set",
            "shutdown planned",
            "shutdown timer",
            "shutdown pending",
            "any shutdown",
            "when shut down",
            "when shutdown",
            "how long shut down",
            "how long shutdown",
        ],
    ),
    (Mode, &["dark mode", "light mode", "dark theme on", "light theme on"]),
    (Vpn, &["vpn", "vpn on", "vpn off", "vpn connected", "connected vpn", "which vpn"]),
    (
        Version,
        &[
            "omarchy version",
            "version omarchy",
            "version",
            "what omarchy",
            "which omarchy",
            "desktop environment",
            "which linux",
            "what linux",
            "operating system",
            "what os",
            "which os",
            "distro",
        ],
    ),
    (Browser, &["default browser", "browser default", "browser"]),
    (Terminal, &["default terminal", "terminal"]),
    (Editor, &["default editor", "editor"]),
    (Scaling, &["scaling", "scale", "display scale", "monitor scale"]),
    (
        Resolution,
        &[
            "resolution",
            "refresh rate",
            "monitor resolution",
            "hz",
            "screen resolution",
            "many monitors",
            "many screens",
            "many displays",
            "monitors connected",
            "screens connected",
            "monitor connected",
            "monitor detected",
            "external monitor",
            "second monitor",
            "other monitor",
            "which monitors",
            "which screens",
            "what monitors",
            "what screens",
            "monitor plugged in",
            "screen plugged in",
        ],
    ),
    (Reminders, &["reminder", "reminders", "reminders set", "timer", "timers", "alarm", "alarms", "countdown"]),
    (
        Music,
        &[
            "music playing",
            "music on",
            "music off",
            "this music",
            "song name",
            "current song",
            "song playing",
            "anything playing",
            "what playing",
            "who sing",
            "who singing",
            "what song",
            "which song",
            "what track",
            "what tune",
            "this song",
            "this tune",
            "this track",
            "which artist",
            "what artist",
            "what album",
            "which album",
        ],
    ),
    (
        Workspace,
        &[
            "workspace",
            "workspaces",
            "what desktop",
            "which desktop",
            "desktop on",
            "virtual desktop",
            "workspace number",
            "workspace on",
            "workspace i",
        ],
    ),
    (
        Windows,
        &[
            "windows open",
            "apps open",
            "programs open",
            "what open",
            "windows running",
            "how many windows",
            "many apps",
            "window open",
            "what open workspace",
            "what on workspace",
            "windows workspace",
            "app open",
        ],
    ),
    (
        Recording,
        &[
            "i recording",
            "we recording",
            "it recording",
            "recording stop",
            "screen recorded",
            "screen recording",
            "recording started",
            "recording stopped",
            "recording screen",
            "recording running",
            "recording on",
            "being recorded",
            "recording me",
            "anything recording",
            "anyone recording",
            "still recording",
        ],
    ),
    (
        Screenshots,
        &[
            "where screenshots",
            "where screenshot",
            "screenshots saved",
            "screenshots go",
            "screenshot saved",
            "screenshots stored",
            "screenshots folder",
        ],
    ),
    (
        Updates,
        &[
            "update",
            "updates",
            "up to date",
            "updates available",
            "newest version",
            "newer version",
            "newer omarchy",
            "latest version",
            "new version",
            "omarchy outdated",
            "system outdated",
        ],
    ),
    (ClockStyle, &["clock format", "time format", "24 hour clock", "12 hour clock", "clock"]),
    (
        Now,
        &[
            "what time",
            "time is it",
            "how late",
            "what time is it",
            "what date",
            "what day",
            "date today",
            "what year",
            "what month",
            "which month",
            "which year",
            "which day",
            "what is today",
            "the time",
            "the date",
        ],
    ),
    (
        Disk,
        &[
            "disk",
            "disk space",
            "disk full",
            "free space",
            "space left",
            "storage",
            "storage left",
            "hard drive",
            "drive full",
            "ssd",
            "room left",
            "much space",
            "enough space",
            "enough room",
            "space for",
            "room for",
            "there space",
            "there room",
            "have space",
            "have room",
        ],
    ),
    (Memory, &["memory", "ram", "memory used", "ram used", "memory free", "ram free", "memory left", "ram left"]),
    (Address, &["ip", "ip address", "local ip", "local ip address"]),
    (Touchscreen, &["touchscreen", "touch screen"]),
    (Touchpad, &["touchpad", "trackpad", "touchpad on", "touchpad off", "touchpad disabled"]),
    (Switched(Switch::Suspend), &["suspend menu", "suspend"]),
];

/// What a question is about, by its words. One of them may have a slip in it.
pub fn topic(question: &str) -> Option<Topic> {
    // "Why is there no sound in the room" asks for no room on the disk.
    let text = plain(question).replace("wi-fi", "wifi").replace(" in the room", "");
    // "Is Firefox open". Whether it is an app shows when the windows are read.
    let asks_for_one = || {
        let said: Vec<&str> = text.split(' ').collect();
        matches!(said[..], ["is" | "are", .., _, "open" | "running"]).then_some(Windows)
    };
    // Which one is the default says nothing about whether it is open, and the
    // workspace you are on nothing about where an app is.
    let said: Vec<&str> = text.split(' ').collect();
    match said[..] {
        ["which" | "what", "workspace" | "desktop", "is", one, .., "on" | "in"] if !["this", "it"].contains(&one) => return Some(Windows),
        ["which" | "what", "workspace" | "desktop", "has", _, ..] => return Some(Windows),
        ["is" | "are", .., "browser" | "terminal" | "editor", "open" | "running"] => return Some(Windows),
        _ => {}
    }
    // Where the browser went is not which one is the default, and the name of the
    // computer is not that of its network.
    let has = |list: &[&str]| said.iter().any(|word| list.contains(word));
    let is_gone = said[0] == "where" && has(&["browser", "terminal", "editor"]) && !has(&["change", "set", "default"]);
    // "Where is my charger" is about no charge.
    let is_lost = said[0] == "where" && has(&["charger", "cable"]);
    let is_named = has(&["called", "name", "named", "hostname"]) && has(&["computer", "laptop", "pc", "machine", "hostname"]) && !has(&["wifi"]);
    if is_gone || is_lost {
        return None;
    }
    if is_named {
        return Some(Name);
    }
    if has(&["wifi", "network"]) && has(&["called", "name", "named"]) {
        return Some(Network);
    }
    if asks_if_it_fits(&text) {
        return Some(Disk);
    }
    if let Some(topic) = topic_by_form(&said) {
        return Some(topic);
    }
    // On its own it is a question, and in "what is my screen time" it is not.
    if ["time", "date", "time and date", "date and time"].contains(&text.as_str()) {
        return Some(Now);
    }
    topic_by(&text).or_else(asks_for_one).or_else(|| {
        let names = || NAMED.iter().flat_map(|(_, entries)| entries.iter()).flat_map(|entry| entry.split(' '));
        // "Time" is no slip for "timer".
        let is_fine = |word: &str| word == "time" || ANY.split_whitespace().any(|known| known == word);
        let right = |word: &str| names().find(|name| !is_fine(word) && is_no_word(word) && is_near(word, name)).unwrap_or(word).to_string();
        topic_by(&text.split(' ').map(right).collect::<Vec<_>>().join(" "))
    })
}

/// "Can I fit 50 gigs on here", "will 100 gb fit" and "got enough space for a 40 gb
/// game". The size is what makes it about the disk.
fn asks_if_it_fits(text: &str) -> bool {
    const SIZES: &[&str] = &["gb", "gbs", "gig", "gigs", "gigabyte", "gigabytes", "tb", "terabyte", "terabytes", "mb", "megabytes"];
    let said: Vec<&str> = text.split(' ').collect();
    let has = |list: &[&str]| said.iter().any(|word| list.contains(word));
    let is_size = |word: &&str| SIZES.contains(&word.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.'));
    let is_big = said.iter().any(is_size) || has(&["download", "backup", "game", "movie", "photos", "files"]);
    let asks = ["can", "could", "will", "would", "does", "do", "is", "got", "enough", "have", "any"].contains(&said[0]);
    asks && is_big && has(&["fit", "fits", "room", "space"]) && !has(&["memory", "ram", "screen", "window"])
}

/// Questions whose form says what they are about, with any name for the thing.
fn topic_by_form(said: &[&str]) -> Option<Topic> {
    let has = |list: &str| said.iter().any(|word| list.split_whitespace().any(|one| one == *word));
    let starts = |lead: &[&str]| said.starts_with(lead);
    const SCREENS: &str = "screen screens monitor monitors display displays projector beamer tv television hdmi";
    const NETS: &str = "wifi wi-fi network internet online vpn ethernet lan server web wireless router cable power charger adapter";
    const LOUD: &str = "volume sound brightness bright loud screen zoom";
    const GRAPHICS: &str = "gpu graphics card video nvidia geforce radeon arc";
    const LINKED: &str = "connected paired plugged detected linked recognized recognised hooked";
    // "How long left on the logo one" and "how long for the pasta". What has a charge
    // or fills up is no timer.
    const LASTING: &str = "battery charge charging charged power juice disk space storage laptop computer plug unplugged full ram memory screen screensaver lock sleep idle \
        video song movie film track download update meeting ago restart reboot uptime";
    let is_long = starts(&["how", "long"]) || starts(&["how", "much", "time"]) || starts(&["how", "much", "longer"]) || starts(&["how", "many", "minutes"]);
    if is_long
        && !has(LASTING)
        && (has("left remaining timer timers alarm reminder countdown")
            || matches!(said, [_, _, "for" | "on", "the" | "my", ..]) && said.len() <= 7
            || said == ["how", "much", "longer"])
    {
        return Some(Reminders);
    }
    // In a call it is the microphone that is muted.
    if matches!(said, ["are", "we", "muted", ..]) {
        return Some(Switched(Switch::Microphone));
    }
    // "Is it tuesday" is told with the date, and so is "is it monday yet".
    let said = said.strip_suffix(&["yet"]).or_else(|| said.strip_suffix(&["already"])).unwrap_or(said);
    if let ["is", "it" | "today", day] | ["is", "it", "a", day] | ["is", "it", day, "today"] | ["is", "today", "a", day] = said {
        if [
            "monday",
            "tuesday",
            "wednesday",
            "thursday",
            "friday",
            "saturday",
            "sunday",
            "weekend",
            "weekday",
            "holiday",
            "late",
            "january",
            "december",
        ]
        .contains(day)
        {
            return Some(Now);
        }
    }
    // "Is it the 2nd or the 3rd today"
    if matches!(said, ["is", "it" | "today", "the", day, ..] if is_date(day)) && said.len() <= 8 {
        return Some(Now);
    }
    // "How long till it's full" and "will it last till 5".
    if is_long && said.len() <= 7 && has("it its it's") && has("full dead dies die empty charged") || matches!(said, ["will" | "can", "it", "last", ..]) {
        return Some(Battery);
    }
    // "What percent am I on"
    if matches!(
        said,
        ["what" | "which" | "how", "percent" | "percentage" | "many", .., "am", "i", "on" | "at"] | ["what" | "which", "percent" | "percentage", "am", "i", ..]
    ) && has("percent percentage")
    {
        return Some(Battery);
    }
    // "Is it wednesday or thursday today"
    if matches!(said, ["is", "it", _, "or", day] | ["is", "it", _, "or", day, "today"] | ["is", "today", _, "or", day] if day.ends_with("day")) {
        return Some(Now);
    }
    // "Is the charger connected" and "do i need to plug in soon"
    let is_need = starts(&["do", "i", "need"]) || starts(&["should", "i"]);
    let is_power = has("charger") || matches!(said, ["is", _, "power" | "charging", "cable" | "cord" | "adapter", ..]);
    if matches!(said, ["can" | "should" | "may" | "could", "i", "unplug", ..]) && said.len() <= 7 && !has("headphones headset mouse keyboard screen monitor drive usb") {
        return Some(Battery);
    }
    if said.len() <= 8 && (is_power && has("connected plugged in need on working") && ["is", "do", "should"].contains(&said[0]) || is_need && has("plug charge recharge")) {
        return Some(Battery);
    }
    if said.len() <= 8 && has("remember") && (has("anything something") || starts(&["what", "do", "i"])) {
        return Some(Reminders);
    }
    // "Is it an amd or intel"
    if said.len() <= 8 && ["is", "do", "which", "what"].contains(&said[0]) && has("amd intel ryzen xeon arm") && !has(GRAPHICS) {
        return Some(Processor);
    }
    // "Is it at 100 percent yet" and "is it fully charged".
    if matches!(said, ["is", "it" | "this", ..]) && said.len() <= 7 && has("percent charged charging") && !has(LOUD) {
        return Some(Battery);
    }
    if matches!(said, ["how", "many", "gigs" | "gb" | "gigabytes", ..]) && has("left free remaining") && !has("ram memory") {
        return Some(Disk);
    }
    // "Is the sound on the tv or on the laptop"
    const PLACES: &str = "tv television laptop headphones headset speakers speaker earbuds airpods monitor hdmi projector beamer";
    if said[0] == "is" && has("sound audio music") && has("on through from playing coming going") && has(PLACES) && !has("loud muted") {
        return Some(Output);
    }
    // "Will my laptop go to sleep by itself"
    if ["will", "does", "when", "can"].contains(&said[0]) && has("sleep lock suspend") && has("itself own automatically alone when") && !has("lid how") {
        return Some(IdleTimes);
    }
    if starts(&["how", "many", "percent"]) && has("left remaining") && said.len() <= 8 {
        return Some(Battery);
    }
    if matches!(said, ["what", "is", "the" | "my" | "its", "percent" | "percentage" | "charge"] | ["percent" | "percentage"]) {
        return Some(Battery);
    }
    if has("where") && has("recording recordings recorded screencast screencasts screenrecording screenrecordings") {
        return Some(Recordings);
    }
    if said[0] == "where" && has("downloads download downloaded") && !has("speed limit") {
        return Some(Downloads);
    }
    let is_asked = ["is", "are", "did"].contains(&said[0]);
    if is_asked && has(LINKED) && !has(NETS) && said.len() <= 8 {
        return if has(SCREENS) {
            Some(Resolution)
        } else if has("connected paired linked") || has("headphones headset mouse keyboard controller earbuds") {
            // "Am I connected" and "is it connected" are about the network.
            (!matches!(said, ["is" | "are", "it" | "this" | "we" | "you", ..])).then_some(Devices)
        } else if has("plugged") && !has("i it this laptop computer pc machine battery") {
            // "Is a usb stick plugged in" is not about the charger.
            Some(Devices)
        } else {
            None
        };
    }
    // "How much battery do my headphones have"
    if has("battery charge charged charging") && has("headphones headset earbuds earphones airpods buds mouse keyboard controller gamepad speaker pen stylus clicker phone") {
        return Some(Devices);
    }
    None
}

/// Words that any question may have, and that ask for nothing more.
const ANY: &str =
    "thing stuff anything something many two three even myself rocking what which how is are was were am do does did has have had can could should would will be being been \
    the a an my its yet your our this that these those there it i we you me us one ones of for to with by as and or in on at from \
    i'm now right currently current moment today still already really actually exactly just even ever anyway here again so \
    set setting settings using use used uses active activated enabled disabled running turned switched \
    computer laptop pc machine desktop system omarchy makase \
    please pls thanks thank tell show know see check say says find out let want need \
    got get getting much value kind sort type name named called status state look looks like \
    rn atm u ur r im ive pls plz no not n't off up down left any some all yes ok hey btw whether if about currently";

/// Words for what the sentence about each tells, next to the words in `NAMED`.
/// A question with another word wants to know more: how old the battery is, or
/// when the night light starts.
const TELLS: &[(Topic, &str)] = &[
    (Theme, "scheme color applied picked chosen"),
    (Themes, "many installed available there list choose pick from names"),
    (Fonts, "many installed available there list choose pick from names"),
    (Font, "text terminal family"),
    (TextSize, "high size text font big large small letters pt point points px pixels"),
    (Background, "photo wallpaper picture image desktop behind"),
    (BarPosition, "where side edge top bottom right position screen taskbar panel located hidden visible shown"),
    (BarBackground, "transparent opaque solid see-through glassy background"),
    (DockPosition, "where side edge top bottom right position screen located"),
    (DockVisibility, "when hide hides hidden show shows visible autohide auto-hide always"),
    (Corners, "big round rounded sharp square radius windows window"),
    (Transparency, "see-through transparent opaque solid glassy windows window"),
    (Layout, "tiling tiled floating workspaces windows window new default"),
    (Gaps, "many big high window windows between edge screen size space wide large pixels px"),
    (Animations, "window windows"),
    (Volume, "music song video movie tv high low level loud sound audio speakers speaker percent percentage muted volume quiet"),
    (Bluetooth, "blue-tooth on"),
    (Network, "called high low level wi-fi wifi wireless internet online connection connected ssid signal strength strong good bad weak cable ethernet offline network reception working works down up ok okay fine any here"),
    (Band, "ghz 5ghz 2.4ghz 2.4 5 6 wi-fi"),
    (Dns, "server servers provider"),
    (Awake, "sleep computer screen keep kept staying"),
    (
        IdleTimes,
        "when long until till before after screen display lock locks locking sleep sleeps black blank blanks itself automatically auto turn turns go goes dark minutes minute seconds time timeout \
         soon own alone suspend start starts kick kicks idle screensaver fast quickly take takes",
    ),
    (Brightness, "high low level screen display monitor bright brightness percent percentage dim dark"),
    (Power, "battery saver saving performance balanced eco profile mode plan full power"),
    (
        Battery,
        "go going on holding can doing do another full unplug cable adapter cord connected should life high low level left remaining remain percent percentage charge charged charging charges full empty long last lasts time hours hour minutes until till juice power plugged in dead dies die \
         run runs unplugged more fully enough ok okay nearly almost empty soon when without charger need needs plug last lasting good rest day charger",
    ),
    (BatteryLimit, "limit charging charge stop stops stopping capped full 80 80%"),
    (Makase, "version release number installed"),
    (Airplane, "flight"),
    (Shutdown, "when long until till time scheduled planned set pending going go happen by itself automatically shutdown"),
    (Mode, "theme"),
    (Vpn, "connected connection"),
    (Version, "operating os installed release number desktop environment linux distro"),
    (Browser, "default main web opens link links click when pages sites"),
    (Terminal, "default main emulator"),
    (Editor, "default main text code"),
    (Scaling, "big high level screen display monitor percent percentage factor zoom"),
    (
        Resolution,
        "run runs high screen display monitor monitors screens displays refresh rate hz hertz pixels wide native fps many connected plugged hooked attached detected external second \
         other found seen recognized recognised there hdmi size big tv television projector beamer native",
    ),
    (
        Reminders,
        "many set pending coming upcoming active long longer until till left time next when go goes off ring rings remaining more minutes minute hours hour ends end finish done over there have long",
    ),
    (Heat, "hot warm cpu processor gpu graphics card computer laptop fan temp too very getting inside core degrees overheated overheats celsius fahrenheit"),
    (Uptime, "days day hours week weeks today yesterday long last when since start started boot booted reboot rebooted restart restarted turned been restarting shut"),
    (Processor, "cpu processor cores core threads name model inside many chip fast intel amd ryzen arm installed"),
    (Name, "host user account login name called logged signed who whose network"),
    (Kernel, "linux kernel version newest"),
    (Zone, "zone timezone"),
    (
        Output,
        "sound audio music output device speaker speakers headphones headset earbuds airpods hdmi coming come comes going go goes through out playing play plays where default laptop tv monitor screen built-in \
         bluetooth into selected picked",
    ),
    (Input, "mic microphone input audio sound device default listening listens listen picked selected recording record talking speaking into headset webcam"),
    (Devices, "connected paired bluetooth device devices headphones headset mouse keyboard still over by via hooked linked battery charge"),
    (Downloads, "where saved save saves stored store go goes kept keep put folder end located download downloads downloaded file files browser chrome firefox stuff things"),
    (Recordings, "where saved save saves stored store go goes kept keep put folder end located screen recording recordings recorded record screencast screencasts video videos find files file"),
    (Music, "music song track tune artist album band singer sing sings singing sang play plays playing title listening hearing spotify who made by"),
    (Workspace, "number many open virtual desktop desktops"),
    (Windows, "many open opened windows window apps app programs program workspace workspaces"),
    (Recording, "me anything anyone somebody someone started stopped start stop recording recorded record screen screenrecording capture captured desktop"),
    (Screenshots, "where saved save saves stored store go goes kept keep put folder end located screenshot screenshots find files take taken"),
    (Updates, "update updates up-to-date date available new newer newest latest version outdated pending there ready waiting due install"),
    (ClockStyle, "12 24 12-hour 24-hour hour format seconds bar show shows am pm"),
    (Now, "a or monday tuesday wednesday thursday friday saturday sunday weekend weekday holiday late january december time date day week month year clock hour todays today's"),
    (Disk, "gigs gbs doing enough any much space free full left room storage hard drive disk used available size big gb gigabytes"),
    (Memory, "gigs gbs gig doing enough ram use used using usage free left available full gb gigabytes being now currently"),
    (Address, "address local computer network wifi wi-fi internet now current"),
    (Touchpad, "track-pad touch-pad working"),
    (Touchscreen, "screen working"),
    (Switched(Switch::Bar), "screen top visible hidden shown taskbar"),
    (
        Switched(Switch::Microphone),
        "working works muted unmuted live open hear hot mute listening recording able people they anyone anybody others everyone everybody someone somebody he she",
    ),
    (Switched(Switch::Speakers), "muted unmuted speakers speaker audio volume mute silent hear anything"),
    (Switched(Switch::NightLight), "mode shift filter warm screen light"),
    (Switched(Switch::DoNotDisturb), "silenced muted silent quiet paused mode blocked when long until till time end ends ending over stop stops finish finished more"),
    (Switched(Switch::Screensaver), "saver"),
    (Switched(Switch::Gaps), "window windows"),
    (Switched(Switch::Suspend), "menu system"),
    (Setting("keyboard.caps_lock"), "remapped mapped key escape esc ctrl control"),
    (Setting("input.kb_layout"), "layout language english american british german french spanish us uk qwerty qwertz azerty"),
    (Setting("input.repeat_rate"), "high low fast slow speed"),
    (Setting("input.repeat_delay"), "long short before"),
    (Setting("input.sensitivity"), "high low fast slow speed sensitive"),
    (Setting("input.touchpad.natural_scroll"), "way"),
    (Setting("general.border_size"), "big thick thin wide windows window border borders"),
    (Setting("general.col.active_border"), "windows window border borders active focused"),
    (Setting("decoration.blur.enabled"), "blurred blurry windows window behind"),
    (Setting("decoration.dim_inactive"), "dimmed inactive unfocused other"),
    (Setting("cursor.zoom_factor"), "big level zoomed screen magnified far"),
];

/// The words of a question that the sentence about its topic is no answer to.
fn beside(text: &str, topic: Topic) -> Vec<&str> {
    let named = NAMED.iter().filter(|(other, _)| *other == topic).flat_map(|(_, entries)| entries.iter().copied());
    let setting = match topic {
        Setting(key) => settings::find(key).map_or("", |setting| setting.name),
        _ => "",
    };
    let tells = TELLS.iter().filter(|(other, _)| *other == topic).map(|(_, words)| *words);
    let known: Vec<&str> = named.chain(tells).chain([ANY, setting]).flat_map(str::split_whitespace).collect();
    let stems: Vec<String> = known.iter().map(|word| stem(&word.to_lowercase())).collect();
    // A switch is on or off. "What does the bar show" asks for more.
    let asks_more = |word: &str| matches!(topic, Switched(_)) && ["what", "which"].contains(&word) && !["state", "status"].iter().any(|word| text.contains(word));
    // These two are for all windows.
    let is_one = matches!(topic, Layout | Transparency) && ["this window", "this app", "the current window"].iter().any(|one| text.contains(one));
    let is_known = |word: &str| {
        let is_listed = known.contains(&word) || stems.contains(&stem(word)) || is_slip(word, &known);
        let is_number = word.chars().all(|c| c.is_ascii_digit() || "%.:x".contains(c)) || topic == Now && is_date(word);
        !asks_more(word) && (is_listed || is_number) && !(is_one && word == "this")
    };
    text.split(' ').filter(|word| !is_known(word)).collect()
}

/// Whether the desktop has the whole answer to a question: how something is, and no
/// word in it asks for more.
pub fn is_told(question: &str) -> bool {
    let text = plain(question);
    topic(&text).is_some_and(|topic| beside(&text, topic).is_empty()) && matches!(asked(question), Asked::State)
}

/// The one word a question is about by its form: the car of "is my car charged", the
/// people of "how many people are on my wifi" and the "who" of "who is on my wifi".
fn asks_for(text: &str, topic: Topic) -> Option<&str> {
    const BEFORE: &[&str] = &["my", "the", "our", "your", "his", "her", "their", "a", "an", "this", "that", "any", "still", "really"];
    // What may follow the thing. "Is the office wifi down" has the wifi behind it.
    const STATES: &str = "on off up down online offline connected charged charging charge full empty low high hot warm open locked lock working running ready free left muted \
        loud bright dark plugged in out at still already now here there over";
    let said: Vec<&str> = text.split(' ').collect();
    match said[..] {
        ["who" | "whose", ..] => (!matches!(topic, Name | Music | Recording | Switched(_))).then_some(said[0]),
        // A count of these is another way to say how long or how much.
        ["how", "many", "days" | "weeks" | "hours" | "minutes" | "gigs" | "gb" | "gigabytes" | "hertz" | "hz" | "degrees" | "percent", ..] => None,
        ["how", "many", thing, ..] => Some(thing),
        ["is" | "are" | "was" | "were" | "did" | "does" | "has" | "have" | "will" | "can", ref rest @ ..] => {
            let at = rest.iter().position(|word| !BEFORE.contains(word))?;
            let ends = rest.get(at + 1).is_none_or(|next| STATES.split_whitespace().any(|state| state == *next));
            ends.then_some(rest[at])
        }
        _ => None,
    }
}

const SAME: &str = "shows the same";

/// The screens that show what another one does. Hyprland leaves them out of its
/// short list.
fn mirrors(sys: &dyn System) -> Vec<String> {
    let all = sys.hypr("j/monitors all").ok().and_then(|said| serde_json::from_str::<Vec<serde_json::Value>>(&said).ok());
    let name = |screen: serde_json::Value| screen::is_mirrored(&screen).then(|| Some(clean(screen["name"].as_str()?)))?;
    all.unwrap_or_default().into_iter().filter_map(name).collect()
}

/// What to add when only one screen is on.
pub fn no_other_screen(told: &str) -> &'static str {
    let is_more = told.contains(" screens are on") || told.contains(SAME);
    if is_more {
        ""
    } else {
        " No other screen is on."
    }
}

/// A question without what the thing is wanted for, which stands at its end.
fn without_purpose(text: &str) -> String {
    let words: Vec<&str> = text.split(' ').collect();
    let at = (2..words.len()).find(|at| ["for", "so", "if", "before", "until", "till", "through", "while", "during", "because"].contains(&words[*at]));
    match at {
        // "How much memory is used for files" asks what it is used for.
        Some(at) if words[at] != "for" || !["used", "needed"].contains(&words[at - 1]) => words[..at].join(" "),
        _ => text.into(),
    }
}

/// "Is the sound loud enough" and "is the volume too high for my ears".
fn is_about_itself(text: &str) -> bool {
    let ends = |rest: &str| rest.is_empty() || rest.starts_with(' ') && !rest.starts_with(" of ");
    ["volume", "sound", "screen", "display", "brightness"].iter().any(|thing| {
        ["is the ", "is my ", "how loud is the ", "how bright is the "]
            .iter()
            .any(|lead| text.strip_prefix(lead).and_then(|rest| rest.strip_prefix(thing)).is_some_and(ends))
    })
}

/// What the desktop told, and that it is not all that was asked for when the
/// question has words the sentence says nothing about.
pub fn as_far_as(question: &str, topic: Topic, told: &str) -> String {
    let text = plain(question);
    // How much is free says whether it fits.
    if topic == Disk && asks_if_it_fits(&text) {
        return told.into();
    }
    // What it is for changes nothing: "is there space for the holiday photos".
    let text = match topic {
        Battery | Disk | Memory => without_purpose(&text),
        _ => text,
    };
    match topic {
        // These say what they leave out, whatever the thing is called.
        Devices | Reminders if text.split(' ').count() <= 10 && !text.starts_with("why ") => return told.into(),
        // The projector and the TV are screens, and each screen is named.
        Resolution if topic_by_form(&text.split(' ').collect::<Vec<_>>()) == Some(Resolution) => {
            let others = no_other_screen(told);
            return format!("{told}{others}");
        }
        Address if text.split(' ').any(|word| ["public", "external", "outside"].contains(&word)) => {
            return format!("{told} Sites see another one, which Makase cannot tell.");
        }
        _ => {}
    }
    // "Is this Tokyo Night" and "is Firefox open" are answered by the name.
    let names: Vec<String> = split(told);
    let mut more = beside(&text, topic);
    more.retain(|word| matches!(topic, Switched(_)) || word.len() < 3 || !names.contains(&word.to_string()));
    // Which microphone it is has nothing to do with whether it is on.
    if matches!(topic, Switched(_))
        && ["which ", "what "].iter().any(|lead| text.starts_with(lead))
        && !["what is", "what does", "what are", "what state", "what status"].iter().any(|lead| text.starts_with(lead))
    {
        return "Makase cannot tell that.".into();
    }
    // "When does do not disturb end", and nothing ends it.
    if topic == Switched(Switch::DoNotDisturb) && told.ends_with(" is on.") && text.split(' ').any(|word| ["when", "long", "until", "end", "ends"].contains(&word)) {
        return format!("{} It has no end, so it stays on until you turn it off.", told);
    }
    // Who uses it is another question than how it is.
    if matches!(topic, Network | Battery | Bluetooth | Disk)
        && matches!(text.split(' ').collect::<Vec<_>>()[..], ["what" | "who" | "which", "is" | "uses" | "used", ..] | ["which" | "what", "app" | "apps" | "program" | "programs" | "process", ..] if text.contains(" using ") || text.contains(" uses ") || text.contains(" used "))
    {
        return "Makase cannot tell that.".into();
    }
    if topic == Battery
        && told.ends_with(" left.")
        && (text.starts_with("is ") || text.starts_with("am i ") || text.contains(" is "))
        && ["charging", "plugged"].iter().any(|word| text.contains(word))
    {
        return format!("It is not charging. {told}");
    }
    // What is off has no connection, so that is told too.
    if told.ends_with(" is off.") {
        more.retain(|word| !["connected", "paired", "connection"].contains(word));
    }
    if more.is_empty() {
        told.into()
    } else if matches!(topic, Windows | Updates)
        || matches!(topic, Volume | Brightness) && !is_about_itself(&text)
        || asks_for(&text, topic).is_some_and(|thing| more.contains(&thing))
    {
        // "Is the shop open" is about no window, and Firefox not about Omarchy. "How loud
        // is a jet engine" is about no volume here, and "is my car charged" not about the
        // charge of this computer.
        "Makase cannot tell that.".into()
    } else if crate::cover::names_nothing(&more.join(" ")) {
        format!("Makase cannot tell all of that. {told}")
    } else {
        // "Is my headset connected" is about no network.
        "Makase cannot tell that.".into()
    }
}

fn topic_by(text: &str) -> Option<Topic> {
    let said: Vec<&str> = text.split(' ').collect();
    // A timer is no time, and Docker no dock.
    let stem = |word: &str| {
        if ["timer", "timers", "docker"].contains(&word) {
            word.trim_end_matches('s').to_string()
        } else {
            stem(word)
        }
    };
    let stems: Vec<String> = split(text).iter().map(|word| stem(word)).collect();
    // `themes` is another question than `theme`, so an entry that has the
    // very words goes first.
    let mut best: Option<((usize, usize), Topic)> = None;
    for (topic, entries) in NAMED {
        for entry in *entries {
            let words: Vec<&str> = entry.split(' ').collect();
            if !words.iter().all(|word| stems.contains(&stem(word))) {
                continue;
            }
            let exact = words.iter().filter(|word| said.contains(word)).count();
            // The plural of these is the list of them.
            if matches!(topic, Themes | Fonts) && exact < words.len() {
                continue;
            }
            let rank = (words.len(), exact);
            if best.is_none_or(|(held, _)| rank > held) {
                best = Some((rank, *topic));
            }
        }
    }
    best.map(|(_, topic)| topic)
}

/// What an action of the model is about, for a question whose words did not
/// say.
pub fn topic_of(action: &Action) -> Option<Topic> {
    let argv = match action {
        Action::Cmd { argv } => argv,
        Action::Set { key, .. } => {
            return match key.as_str() {
                "general.gaps_in" | "general.gaps_out" => Some(Gaps),
                "idle.lock" | "idle.screensaver" => Some(IdleTimes),
                "audio.volume" => Some(Volume),
                key if key.starts_with("clock.") => Some(ClockStyle),
                key => settings::find(key).filter(|setting| !settings::is_theme_color(setting)).map(|setting| Setting(setting.key)),
            }
        }
        _ => return None,
    };
    if let Some(switch) = Switch::ALL.iter().find(|switch| switch.toggle() == *argv) {
        return Some(if *switch == Switch::Gaps { Gaps } else { Switched(*switch) });
    }
    let line = argv.join(" ");
    let table = [
        ("theme set", Theme),
        ("theme bg", Background),
        ("font set", Font),
        ("display text size", TextSize),
        ("bar position", BarPosition),
        ("bar background", BarBackground),
        ("dock position", DockPosition),
        ("dock autohide", DockVisibility),
        ("hyprland corners", Corners),
        ("hyprland window transparency", Transparency),
        ("hyprland workspace layout", Layout),
        ("hyprland monitor scaling", Scaling),
        ("toggle animations", Animations),
        ("toggle idle", Awake),
        ("toggle touchpad", Touchpad),
        ("toggle touchscreen", Touchscreen),
        ("brightness display", Brightness),
        ("audio output volume", Volume),
        ("bluetooth power", Bluetooth),
        ("network band", Band),
        ("dns", Dns),
        ("powerprofiles", Power),
        ("reminder show", Reminders),
        ("default browser", Browser),
        ("default terminal", Terminal),
        ("default editor", Editor),
        ("launch about", Version),
    ];
    table.iter().find(|(start, _)| after(&line, &[start]).is_some()).map(|(_, topic)| *topic)
}

/// The desktop, for the length of one question.
pub struct Desktop<'a> {
    pub sys: &'a dyn System,
    pub paths: &'a Paths,
    pub lists: &'a Lists,
}

fn length(secs: i64) -> String {
    let some = |n: i64, unit: &str| match n {
        0 => String::new(),
        1 => format!("1 {unit}"),
        n => format!("{n} {unit}s"),
    };
    let all = [some(secs / 3600, "hour"), some(secs % 3600 / 60, "minute"), some(secs % 60, "second")];
    all.iter().filter(|part| !part.is_empty()).cloned().collect::<Vec<_>>().join(" ")
}

/// "1, 2 and 3".
fn list(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [before @ .., last] => format!("{} and {last}", before.join(", ")),
    }
}

/// The open windows by workspace. Only the app is named, as a title may be private.
fn opened(windows: &[hypr::Window]) -> String {
    // `org.gnome.Nautilus` is Nautilus, and `chrome-web.whatsapp.com__-Default` is a page.
    let name = |class: &str| {
        let class = class.split("__").next().unwrap_or(class);
        let page = ["chrome-", "chromium-", "brave-"]
            .iter()
            .find_map(|start| class.strip_prefix(start))
            .filter(|page| page.contains('.'));
        let last = class.rsplit('.').next().unwrap_or(class);
        let name: String = page.unwrap_or(last).chars().filter(|c| !c.is_control()).take(40).collect();
        if name.is_empty() {
            "a window without a name".into()
        } else {
            name
        }
    };
    let mut places: Vec<i64> = windows.iter().map(|window| window.workspace).collect();
    places.sort_by_key(|at| (*at < 0, *at));
    places.dedup();
    let on = |at: &i64| {
        let mut names: Vec<String> = Vec::new();
        for window in windows.iter().filter(|window| window.workspace == *at) {
            let name = name(&window.id.class);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let place = if *at > 0 { format!("on workspace {at}") } else { "out of sight".into() };
        format!("{} {place}", list(&names))
    };
    match windows.len() {
        0 => "No windows are open.".into(),
        1 => format!("One window is open: {}.", on(&places[0])),
        n => format!("{n} windows are open: {}.", list(&places.iter().map(on).collect::<Vec<_>>())),
    }
}

impl Desktop<'_> {
    fn run(&self, program: &str, args: &str) -> Option<String> {
        let args: Vec<&str> = args.split(' ').collect();
        let out = self.sys.ask(program, &words(&args)).ok().filter(|out| out.ok)?;
        let text = out.stdout.trim().to_string();
        (!text.is_empty()).then_some(text)
    }

    /// One line from an `omarchy` command that prints how a thing is.
    fn says(&self, args: &str) -> Option<String> {
        self.run("omarchy", args).filter(|text| !text.contains('\n') && text.len() < 200)
    }

    /// The same, but one of these words and nothing else.
    fn one_of(&self, args: &str, known: &[&str]) -> Option<String> {
        self.says(args).filter(|word| known.contains(&word.as_str()))
    }

    fn json(&self, program: &str, args: &str) -> Option<serde_json::Value> {
        serde_json::from_str(&self.run(program, args)?).ok()
    }

    /// What a card of `facts.rs` or `media.rs` answers.
    fn card(&self, id: &str) -> Option<String> {
        let card = cards::find(id)?;
        Some(deed::tell(&deed::Deed { card, with: &[], on: None }, self.sys, self.paths).ok()?.text)
    }

    fn setting(&self, key: &str) -> Option<String> {
        settings::now(settings::find(key)?, self.sys, self.paths)
    }

    /// A sentence that is true now, or `None` when the desktop does not say.
    pub fn tells(&self, topic: Topic) -> Option<String> {
        const SIDES: &[&str] = &["top", "bottom", "left", "right"];
        let on = |on: bool| if on { "on" } else { "off" };
        Some(match topic {
            Switched(switch) => {
                let on = switch.is_on(self.sys)?;
                let ends = Some(switch)
                    .filter(|switch| on && *switch == Switch::DoNotDisturb)
                    .and_then(|_| timers::quiet_ends(self.sys, self.paths));
                format!("{}{}.", switch.being(on), ends.map_or(String::new(), |time| format!(" until {time}")))
            }
            Setting(key) => {
                let setting = settings::find(key)?;
                format!("{}: {}.", setting.name, settings::now(setting, self.sys, self.paths)?)
            }
            Theme => format!("The theme is {}.", self.says("theme current").filter(|name| name != "Unknown")?),
            Themes if self.lists.themes.is_empty() => return None,
            Themes => {
                let now = self.says("theme current").map_or(String::new(), |now| format!(" The one in use is {now}."));
                format!("{} themes are installed: {}.{now}", self.lists.themes.len(), self.lists.themes.join(", "))
            }
            Fonts if self.lists.fonts.is_empty() => return None,
            Fonts => format!("{} fonts are installed: {}.", self.lists.fonts.len(), self.lists.fonts.join(", ")),
            Font => format!("The font is {}.", self.says("font current")?),
            TextSize => {
                // The lines below it are about GTK and the terminal.
                let text = self.run("omarchy", "display text size")?;
                let size: String = text.lines().next()?.strip_prefix("text size:")?.chars().filter(char::is_ascii_digit).collect();
                if size.is_empty() {
                    return None;
                }
                format!("The text size is {size}.")
            }
            Background => format!("The background is {}.", self.says("theme bg current").filter(|name| name != "Unknown")?),
            BarPosition => {
                let hidden = if Switch::Bar.is_on(self.sys) == Some(false) { ", and hidden" } else { "" };
                format!("The bar is at the {}{hidden}.", self.one_of("bar position", SIDES)?)
            }
            BarBackground => match self.one_of("bar background", &["opaque", "glassy", "none"])?.as_str() {
                "none" => "The bar has no background.".into(),
                kind => format!("The bar background is {kind}."),
            },
            DockPosition => format!("The dock is at the {}.", self.one_of("dock position", SIDES)?),
            DockVisibility => match self.says("dock visibility")?.as_str() {
                "always" => "The dock always shows.".into(),
                "first-app" => "The dock shows until a workspace has a window, then hides.".into(),
                "hidden" => "The dock is hidden until you point at the edge.".into(),
                "off" => "The dock is off.".into(),
                _ => return None,
            },
            Corners => {
                let kind = self.one_of("hyprland corners", &["theme", "sharp", "rounded"]);
                let radius = self.setting("decoration.rounding");
                match (kind.as_deref(), radius) {
                    (Some("theme"), Some(radius)) => format!("The theme sets the window corners, with a radius of {radius} now."),
                    (Some("theme"), None) => "The theme sets the window corners.".into(),
                    (Some(kind), Some(radius)) => format!("Window corners are {kind}, with a radius of {radius}."),
                    (Some(kind), None) => format!("Window corners are {kind}."),
                    (None, Some(radius)) => format!("The corner radius is {radius}."),
                    (None, None) => return None,
                }
            }
            Transparency => format!("Windows are {}.", self.one_of("hyprland window transparency", &["opaque", "transparent", "glassy"])?),
            Layout => format!(
                "New workspaces use the {} layout.",
                self.one_of("hyprland workspace layout default", &["dwindle", "scrolling", "floating"])?
            ),
            Gaps => {
                if Switch::Gaps.is_on(self.sys) == Some(false) {
                    return Some("Window gaps are off.".into());
                }
                let (inner, outer) = (self.setting("general.gaps_in")?, self.setting("general.gaps_out")?);
                format!("Gaps are {inner} between windows and {outer} at the screen edge.")
            }
            Animations => format!("Animations are {}.", on(!flag(self.sys, &["hyprland", "toggle", "enabled", "no-animations"])?)),
            Volume => {
                let volume = self.setting("audio.volume")?;
                let muted = if Switch::Speakers.is_on(self.sys) == Some(true) { ", and muted" } else { "" };
                format!("The volume is {volume}{muted}.")
            }
            // Omarchy waits 2 seconds for an adapter that is not there.
            Bluetooth => format!("Bluetooth is {}.", on(self.sys.has_bluetooth() && flag(self.sys, &["bluetooth", "power", "is-on"])?)),
            Network => {
                let line = self.run("omarchy", "network status")?;
                let mut fields = line.lines().next()?.split('\t');
                // Somebody else gave the network its name.
                let (kind, name) = (fields.next()?, clean(fields.next().unwrap_or("")));
                match (kind, name.as_str()) {
                    ("wifi", name) if !name.is_empty() => match fields.next().filter(|signal| !signal.is_empty()) {
                        Some(signal) => format!("You are on the Wi-Fi network {name}, with a signal of {}%.", signal.trim_end_matches('%')),
                        None => format!("You are on the Wi-Fi network {name}."),
                    },
                    ("ethernet", _) => "You are connected by cable.".into(),
                    ("disconnected", _) => "You are not connected to a network.".into(),
                    _ => return None,
                }
            }
            Band => format!("The Wi-Fi band is {}.", self.one_of("network band", &["auto", "2.4", "5", "6"])?),
            Dns => format!("DNS is set to {}.", self.says("dns")?),
            Awake => match self.json("omarchy", "toggle idle status")?["enabled"].as_bool()? {
                true => "The computer stays awake. It does not lock by itself.".into(),
                false => "Stay awake is off, so the computer locks when idle.".into(),
            },
            IdleTimes => {
                let config = std::fs::read_to_string(self.paths.shell_json()).ok()?;
                let config: serde_json::Value = serde_json::from_str(&config).ok()?;
                let lock = length(config["idle"]["lock"].as_i64().filter(|secs| *secs > 0)?);
                let awake = self.json("omarchy", "toggle idle status").and_then(|status| status["enabled"].as_bool());
                if awake == Some(true) {
                    return Some(format!("Stay awake is on, so the screen does not lock by itself. Without it, it locks after {lock}."));
                }
                match config["idle"]["screensaver"].as_i64().filter(|secs| *secs > 0) {
                    Some(secs) if Switch::Screensaver.is_on(self.sys) != Some(false) => {
                        format!("The screen locks after {lock}, and the screensaver starts after {}.", length(secs))
                    }
                    _ => format!("The screen locks after {lock}."),
                }
            }
            Brightness => {
                let level = self.says("brightness display")?;
                let level: u32 = level.trim_end_matches('%').parse().ok()?;
                format!("The screen is at {level}% brightness.")
            }
            Power => {
                let profile = self.run("powerprofilesctl", "get")?;
                match profile.as_str() {
                    "power-saver" | "balanced" | "performance" => format!("The power profile is {profile}."),
                    _ => return None,
                }
            }
            Battery => {
                let text = self.run("omarchy", "battery status --shell")?;
                let field = |name: &str| {
                    text.lines()
                        .find_map(|line| line.strip_prefix(name)?.strip_prefix('\t'))
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                };
                let percent = field("percentage")?.trim_end_matches('%');
                let (state, time) = (field("state").unwrap_or(""), field("time"));
                match (state, time) {
                    ("discharging", Some(time)) => format!("The battery is at {percent}%, with {time} left."),
                    ("charging", Some(time)) => format!("The battery is at {percent}% and full in {time}."),
                    ("charging", None) => format!("The battery is at {percent}% and charging."),
                    _ => format!("The battery is at {percent}%."),
                }
            }
            BatteryLimit => match self.says("battery limit status")?.as_str() {
                "on" => "The battery stops charging at its limit.".into(),
                "off" => "The battery charges all the way.".into(),
                "once" => "The battery charges all the way this once, then keeps to its limit.".into(),
                "unsupported" => "This computer has no charge limit for the battery.".into(),
                _ => return None,
            },
            Version => format!("This is Omarchy {}.", self.says("version")?),
            Makase => format!("This is Makase {}.", env!("CARGO_PKG_VERSION")),
            Airplane => format!("Airplane mode is {}.", on(timers::is_plane_on(self.sys, self.paths)?)),
            Shutdown => match timers::shuts_down_at(self.sys).ok()? {
                Some(time) => format!("The computer shuts down at {time}. To stop that, type: don't shut down"),
                None => "No shutdown is set.".into(),
            },
            Mode => {
                let kind = if look::is_dark(self.paths)? { "dark" } else { "light" };
                format!("The theme in use is a {kind} one.")
            }
            Vpn => match outside::vpns_up(self.sys)?.as_slice() {
                [] => "No VPN is connected.".into(),
                all => format!("You are connected to {}.", list(all)),
            },
            Browser => format!("The default browser is {}.", self.says("default browser")?),
            Terminal => format!("The default terminal is {}.", self.says("default terminal")?),
            Editor => format!("The default editor is {}.", self.says("default editor")?),
            Scaling => format!(
                "The display scaling is {}.",
                self.says("hyprland monitor scaling").filter(|scale| scale.parse::<f64>().is_ok())?
            ),
            Resolution => {
                let monitors = self.json("hyprctl", "monitors -j")?;
                let one = |monitor: &serde_json::Value| {
                    let (name, wide, high) = (monitor["name"].as_str()?, monitor["width"].as_u64()?, monitor["height"].as_u64()?);
                    Some(format!("{name} is {wide} by {high} at {} Hz", monitor["refreshRate"].as_f64()?.round()))
                };
                let all: Vec<String> = monitors.as_array()?.iter().filter_map(one).collect();
                let same = mirrors(self.sys).into_iter().map(|name| format!(" {name} {SAME}.")).collect::<String>();
                match all.len() {
                    0 => return None,
                    1 => format!("{}.{same}", all[0]),
                    n => format!("{n} screens are on: {}.{same}", all.join(", and ")),
                }
            }
            Reminders => timers::all_told(self.sys, self.paths).ok()?,
            ClockStyle => {
                let format = self.says("bar get omarchy.clock format")?;
                let hours = if format.contains("AP") || format.contains("ap") { "12-hour" } else { "24-hour" };
                let seconds = if format.contains("ss") { ", with seconds" } else { "" };
                format!("The bar has a {hours} clock{seconds}.")
            }
            Now => {
                let out = self.sys.run("date", &words(&["+%H:%M on %A, %-d %B %Y"])).ok().filter(|out| out.ok)?;
                let now = out.stdout.trim();
                if now.is_empty() {
                    return None;
                }
                format!("It is {now}.")
            }
            Workspace => {
                let now = hypr::workspace(self.sys).ok().filter(|now| *now > 0)?;
                let mut others: Vec<i64> = hypr::windows(self.sys)
                    .ok()?
                    .iter()
                    .map(|window| window.workspace)
                    .filter(|at| *at > 0 && *at != now)
                    .collect();
                others.sort_unstable();
                others.dedup();
                match others.len() {
                    0 => format!("You are on workspace {now}. No other workspace has windows."),
                    1 => format!("You are on workspace {now}. Workspace {} has windows too.", others[0]),
                    _ => format!(
                        "You are on workspace {now}. Workspaces {} have windows too.",
                        list(&others.iter().map(i64::to_string).collect::<Vec<_>>())
                    ),
                }
            }
            Windows => opened(&hypr::windows(self.sys).ok()?),
            Recording => match flag(self.sys, &["capture", "screenrecording", "--status"])? {
                true => "The screen is being recorded.".into(),
                false => "The screen is not being recorded.".into(),
            },
            Screenshots => {
                let path = apps::folder("screenshots", self.sys, self.paths)?;
                format!("Screenshots are in {}.", apps::short(&path, self.paths))
            }
            // The cards for these tell the same.
            Music => self.card("media.what")?,
            Disk => self.card("ask.disk")?,
            Memory => self.card("ask.memory")?,
            Address => self.card("ask.address")?,
            Heat => self.card("ask.heat")?,
            Uptime => self.card("ask.uptime")?,
            Processor => self.card("ask.processor")?,
            Name => self.card("ask.name")?,
            Kernel => self.card("ask.kernel")?,
            Zone => self.card("ask.zone")?,
            Output => self.card("ask.output")?,
            Input => self.card("ask.input")?,
            Devices => self.card("ask.devices")?,
            Downloads => {
                let path = apps::folder("downloads", self.sys, self.paths)?;
                format!("Downloads are in {}.", apps::short(&path, self.paths))
            }
            Recordings => {
                let path = apps::folder("videos", self.sys, self.paths)?;
                format!("Screen recordings are in {}.", apps::short(&path, self.paths))
            }
            Updates => "To see whether updates are ready, type: any updates. To install them, type: update omarchy".into(),
            Touchpad | Touchscreen => {
                let kind = if topic == Touchpad { "touchpad" } else { "touchscreen" };
                self.says(&format!("hw {kind}"))?;
                let off = self.paths.home.join(format!(".local/state/omarchy/toggles/hypr/{kind}-disabled-name")).exists();
                format!("The {kind} is {}.", on(!off))
            }
        })
    }

    /// What was asked about, for when it could not be read.
    pub fn called(topic: Topic) -> String {
        match topic {
            Switched(Switch::Microphone) => "whether the microphone is muted".into(),
            Switched(Switch::Speakers) => "whether the sound is muted".into(),
            Switched(Switch::NightLight) => "whether the night light is on".into(),
            Switched(Switch::DoNotDisturb) => "whether do not disturb is on".into(),
            Switched(Switch::Screensaver) => "whether the screensaver is on".into(),
            Switched(Switch::Suspend) => "whether Suspend is in the system menu".into(),
            Switched(Switch::Bar) | BarPosition => "where the bar is".into(),
            Switched(Switch::Gaps) | Gaps => "the window gaps".into(),
            Switched(Switch::Square) => "the shape of a window on its own".into(),
            Setting(key) => settings::find(key).map_or_else(|| "that setting".into(), |setting| format!("this setting: {}", setting.name)),
            other => match other {
                Theme => "the theme",
                Themes => "the themes",
                Fonts => "the fonts",
                Font => "the font",
                TextSize => "the text size",
                Background => "the background",
                BarBackground => "the bar background",
                DockPosition => "where the dock is",
                DockVisibility => "when the dock shows",
                Corners => "the window corners",
                Transparency => "how transparent windows are",
                Layout => "the workspace layout",
                Animations => "whether animations are on",
                Volume => "the volume",
                Bluetooth => "whether Bluetooth is on",
                Network => "the network",
                Band => "the Wi-Fi band",
                Dns => "the DNS setting",
                Awake => "whether the computer stays awake",
                IdleTimes => "when the screen locks",
                Brightness => "the brightness of this screen",
                Power => "the power profile",
                Battery => "a battery on this computer",
                BatteryLimit => "the charge limit",
                Version => "the version of Omarchy",
                Makase => "the version of Makase",
                Airplane => "whether airplane mode is on",
                Shutdown => "whether a shutdown is set",
                Mode => "whether the theme is dark",
                Vpn => "whether a VPN is connected",
                Browser => "the default browser",
                Terminal => "the default terminal",
                Editor => "the default editor",
                Scaling => "the display scaling",
                Resolution => "the resolution",
                Reminders => "the reminders",
                ClockStyle => "the clock",
                Now => "the time",
                Touchpad => "the touchpad",
                Touchscreen => "the touchscreen",
                Workspace => "the workspaces",
                Windows => "which windows are open",
                Recording => "whether the screen is being recorded",
                Screenshots => "where the screenshots are",
                Updates => "the updates",
                Music => "what is playing",
                Disk => "how full the disk is",
                Memory => "how much memory is in use",
                Heat => "how hot this computer is",
                Uptime => "how long this computer has been on",
                Processor => "which processor this computer has",
                Name => "the name of this computer",
                Kernel => "the version of the kernel",
                Zone => "the time zone",
                Output => "where the sound comes out",
                Input => "which microphone is in use",
                Devices => "what is connected over Bluetooth",
                Recordings => "where the recordings are",
                Downloads => "where the downloads are",
                Address => "the IP address",
                _ => "that",
            }
            .into(),
        }
    }
}

/// For a wording that no phrase of `ask.wifi_password` fits.
pub const PASSWORD: &str = "Type \"wifi password\" to see the one for the Wi-Fi you are on.";

pub const ABOUT: &str = "Type a change in plain words, such as \"bar at the bottom\", \"night light on\" or \"bind super+y to youtube\". \
    You can also ask how something is set, or which key does something. /settings lists what Makase can change.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::{temp_paths, FakeSystem};

    const KEYS: &str = include_str!("../tests/fixtures/keys-4.6.2.txt");

    /// A desktop that answers the way Omarchy 4.6.2 did in a virtual machine.
    fn desktop() -> (FakeSystem, Paths, Lists) {
        let sys = FakeSystem::default();
        for (line, out) in [
            (
                "free -b",
                "       total  used\nMem: 17179869184 4294967296 1073741824 30000000 12884901888 12884901888\nSwap: 0 0 0\n",
            ),
            ("ip -4 -j route get 1.1.1.1", "[{\"dst\":\"1.1.1.1\",\"dev\":\"wlan0\",\"prefsrc\":\"192.168.1.23\"}]"),
            ("omarchy theme current", "Tokyo Night\n"),
            ("omarchy font current", "JetBrainsMono Nerd Font\n"),
            ("omarchy theme bg current", "Sunset Lake\n"),
            (
                "omarchy display text size",
                "text size: 12 (default) px\ngtk text-scaling-factor: 1.0\nterminal font: 9 pt\n",
            ),
            ("omarchy bar position", "top\n"),
            ("omarchy bar background", "none\n"),
            ("omarchy dock position", "bottom\n"),
            ("omarchy dock visibility", "first-app\n"),
            ("omarchy hyprland corners", "theme\n"),
            ("omarchy hyprland window transparency", "opaque\n"),
            ("omarchy hyprland workspace layout default", "dwindle\n"),
            ("omarchy toggle nightlight --status", "{\"enabled\":false,\"temperature\":null}\n"),
            ("omarchy-shell notifications isDnd", "off\n"),
            ("omarchy toggle idle status", "{\"enabled\":false}\n"),
            ("omarchy brightness display", "60%\n"),
            ("powerprofilesctl get", "balanced\n"),
            ("omarchy battery status --shell", "percentage\t82\nstate\tdischarging\ntime\t4h 10m\n"),
            ("omarchy network status", "wifi\tHome\t70\t5180\n"),
            ("omarchy version", "4.6.2-1\n"),
            ("omarchy default browser", "chrome\n"),
            ("omarchy default terminal", "foot\n"),
            ("omarchy dns", "DHCP\n"),
            ("omarchy hyprland monitor scaling", "1.25\n"),
            ("omarchy reminder show --json", "{\"count\":0,\"reminders\":[]}\n"),
            ("systemctl --user list-timers --all --output=json makase-*.timer", "[]"),
            ("omarchy bar get omarchy.clock format", "dddd HH:mm\n"),
            ("omarchy hw touchpad", "elan-touchpad\n"),
            ("omarchy audio output sink", "alsa_output.pci\n"),
            ("env LC_ALL=C pactl get-sink-mute alsa_output.pci", "Mute: no\n"),
            ("wpctl get-volume @DEFAULT_AUDIO_SINK@", "Volume: 0.45\n"),
            ("wpctl get-volume @DEFAULT_AUDIO_SOURCE@", "Volume: 1.00 [MUTED]\n"),
            ("hyprctl getoption general:gaps_in -j", "{\"option\":\"general:gaps_in\",\"css\":\"5 5 5 5\",\"set\":true}"),
            (
                "hyprctl getoption general:gaps_out -j",
                "{\"option\":\"general:gaps_out\",\"css\":\"10 10 10 10\",\"set\":true}",
            ),
            ("hyprctl getoption general:border_size -j", "{\"option\":\"general:border_size\",\"int\":2,\"set\":true}"),
            ("hyprctl getoption decoration:rounding -j", "{\"option\":\"decoration:rounding\",\"int\":0,\"set\":true}"),
            (
                "hyprctl getoption decoration:blur:enabled -j",
                "{\"option\":\"decoration:blur:enabled\",\"bool\":true,\"set\":true}",
            ),
            ("hyprctl getoption input:kb_layout -j", "{\"option\":\"input:kb_layout\",\"str\":\"us\",\"set\":true}"),
            (
                "hyprctl getoption input:kb_options -j",
                "{\"option\":\"input:kb_options\",\"str\":\"caps:escape\",\"set\":true}",
            ),
            ("hyprctl getoption input:repeat_rate -j", "{\"option\":\"input:repeat_rate\",\"int\":40,\"set\":true}"),
            ("hyprctl getoption input:touchpad:natural_scroll -j", "{\"option\":\"x\",\"bool\":true,\"set\":true}"),
            ("hyprctl getoption input:touchpad:tap-to-click -j", "{\"option\":\"x\",\"bool\":true,\"set\":true}"),
            ("hyprctl getoption misc:vrr -j", "{\"option\":\"misc:vrr\",\"int\":0,\"set\":false}"),
            ("hyprctl monitors -j", "[{\"name\":\"eDP-1\",\"width\":2880,\"height\":1800,\"refreshRate\":120.002}]"),
            ("date +%H:%M on %A, %-d %B %Y", "14:05 on Thursday, 24 December 2026\n"),
        ] {
            sys.reply(line, out);
        }
        // Nothing hidden, no flag for off set.
        for flag in ["screensaver-off", "suspend-off", "bar-off"] {
            sys.fail(&format!("omarchy toggle enabled {flag}"), "");
        }
        for flag in ["window-no-gaps", "single-window-aspect-ratio", "no-animations"] {
            sys.fail(&format!("omarchy hyprland toggle enabled {flag}"), "");
        }
        let paths = temp_paths();
        std::fs::create_dir_all(&paths.omarchy_dir).unwrap();
        std::fs::write(paths.shell_json(), "{\"idle\":{\"lock\":300,\"screensaver\":150}}").unwrap();
        let lists = Lists {
            themes: vec!["Nord".into(), "Tokyo Night".into()],
            fonts: vec!["JetBrainsMono Nerd Font".into()],
        };
        (sys, paths, lists)
    }

    /// The answer the words alone lead to. `None` is left to the model.
    fn reply(question: &str) -> Option<String> {
        let (sys, paths, lists) = desktop();
        let desk = Desktop {
            sys: &sys,
            paths: &paths,
            lists: &lists,
        };
        match asked(question) {
            Asked::Change => panic!("{question}: taken for a change"),
            Asked::State => topic(question).and_then(|topic| Some(as_far_as(question, topic, &desk.tells(topic)?))),
            Asked::Key(chord) => Some(key_does(&chord, KEYS)),
            Asked::KeysFor(what) | Asked::HowTo(what) => known_keys(&what, KEYS).or_else(|| keys_for(&what, KEYS)),
            Asked::Makase => Some(ABOUT.into()),
            Asked::Password => Some(PASSWORD.into()),
            Asked::What => None,
        }
    }

    #[test]
    fn a_question_is_known_by_its_form() {
        for (question, wanted) in [
            ("is the projector connected", Some(Resolution)),
            ("is the tv plugged in", Some(Resolution)),
            ("is my new clicker connected", Some(Devices)),
            ("how much battery do my headphones have", Some(Devices)),
            ("is the charger plugged in", Some(Battery)),
            ("am i connected", Some(Network)),
            ("is it connected", Some(Network)),
            ("how long left on the logo one", Some(Reminders)),
            ("how long for the pasta", Some(Reminders)),
            ("how long will the battery last", Some(Battery)),
            ("is it tuesday", Some(Now)),
            ("is it an amd or intel", Some(Processor)),
            ("is it at 100 percent yet", Some(Battery)),
            ("how many gigs are free", Some(Disk)),
            ("is it monday yet", Some(Now)),
            ("can i unplug it yet", Some(Battery)),
            ("are we muted in here", Some(Switched(Switch::Microphone))),
            ("how many gigs of ram are free", Some(Memory)),
            ("is the sound on the tv or on the laptop", Some(Output)),
            ("is the sound on", Some(Switched(Switch::Speakers))),
            ("will my laptop go to sleep by itself", Some(IdleTimes)),
            ("at how many hertz does my screen run", Some(Resolution)),
            ("where do my downloads end up", Some(Downloads)),
            ("how much time on the egg timer", Some(Reminders)),
            ("whats the percent", Some(Battery)),
            ("is there space for the holiday photos", Some(Disk)),
            ("where are my recordings saved", Some(Recordings)),
        ] {
            assert_eq!(topic(question), wanted, "{question}");
        }
        for question in [
            "battery ok for a 2 hour movie?",
            "morning, how much battery have i got",
            "evening, is the battery low",
            "enough disk for this?",
        ] {
            assert_eq!(asked(question), Asked::State, "{question}");
        }
        assert_eq!(reply("is there space for the holiday photos"), None);
        assert_eq!(reply("battery ok for a 2 hour movie?").as_deref(), Some("The battery is at 82%, with 4h 10m left."));
        assert_eq!(reply("is the beamer connected").as_deref(), Some("eDP-1 is 2880 by 1800 at 120 Hz. No other screen is on."));
    }

    #[test]
    fn a_screen_that_shows_the_same_is_on_too() {
        let sys = FakeSystem::default();
        assert!(mirrors(&sys).is_empty());
        sys.reply(
            "hypr j/monitors all",
            r#"[{"name":"eDP-1","mirrorOf":"none"},{"name":"HDMI-A-1","mirrorOf":"0"},{"name":"DP-2","mirrorOf":"0","disabled":true}]"#,
        );
        assert_eq!(mirrors(&sys), ["HDMI-A-1"]);
        assert_eq!(no_other_screen("eDP-1 is 1920 by 1080 at 60 Hz. HDMI-A-1 shows the same."), "");
        assert_eq!(no_other_screen("eDP-1 is 1920 by 1080 at 60 Hz."), " No other screen is on.");
    }

    #[test]
    fn a_mirrored_screen_is_told_beside_the_others() {
        let (sys, paths, lists) = desktop();
        let all = r#"[{"name":"eDP-1","mirrorOf":"none"},{"name":"DP-1","mirrorOf":"0"},{"name":"DP-2","mirrorOf":"0","disabled":true}]"#;
        sys.reply("hypr j/monitors all", all);
        let desktop = Desktop {
            sys: &sys,
            paths: &paths,
            lists: &lists,
        };
        let told = desktop.tells(Resolution).unwrap();
        assert_eq!(told, "eDP-1 is 2880 by 1800 at 120 Hz. DP-1 shows the same.");
        assert_eq!(as_far_as("is the projector connected", Resolution, &told), told);
    }

    #[test]
    fn a_fact_about_this_computer_is_no_answer_about_another_thing() {
        for question in [
            "is my car charged",
            "is my sister online",
            "is my door locked",
            "who is on my wifi",
            "how many people are on my wifi",
        ] {
            assert_eq!(reply(question).as_deref(), Some("Makase cannot tell that."), "{question}");
        }
        for question in ["is the office wifi down", "is my battery draining fast", "is this thing charged"] {
            assert!(reply(question).is_some_and(|told| !told.ends_with("cannot tell that.")), "{question}");
        }
    }

    #[test]
    fn what_is_to_fit_is_about_the_disk() {
        for question in [
            "can i fit 50 gigs on here",
            "will 100 gb fit",
            "got enough space for a 40 gb game",
            "any room for a 20gb download?",
        ] {
            assert_eq!((asked(question), topic(question)), (Asked::State, Some(Disk)), "{question}");
        }
        for question in ["make the window fit", "will this window fit on the screen", "is there a space between windows"] {
            assert!(!asks_if_it_fits(&plain(question)), "{question}");
        }
    }

    #[test]
    fn a_remark_before_a_comma_is_left_out() {
        assert_eq!(plain("laptop feels warm, what temp is it"), "what temp is it");
        assert_eq!(plain("whats the code for the wifi, a friend is asking"), "what is the code for the wifi");
        for question in ["my brother needs the wifi password, whats the password", "someone wants the wifi password, what is it"] {
            assert_eq!(asked(question), Asked::Password, "{question}");
        }
        for question in [
            "temperature in rome",
            "can i unplug it yet",
            "is it monday yet",
            "anything i need to remember",
            "where can i find my recordings",
            "what day are we",
            "which day is it",
        ] {
            assert_eq!(asked(question), Asked::State, "{question}");
        }
        assert!(plain("if the battery is low, what should i do").starts_with("if "));
        for question in ["will it be cold tonight", "how warm will it get today", "is it warmer tomorrow"] {
            assert!(asks_for_weather(question), "{question}");
        }
        for question in ["is the laptop hot today", "how hot is it in there", "is the night light warmer today"] {
            assert!(!asks_for_weather(question), "{question}");
        }
    }

    #[test]
    fn the_weather_of_another_place_is_a_question() {
        for question in [
            "weather on mars",
            "Weather in Paris",
            "weather in san francisco please",
            "weather in the hague",
            "weather paris",
            "weather forecast",
            "weather tomorrow please",
            "weather on friday",
            "weather this weekend",
            "weather for the next week",
            "forecast for tomorrow",
            "weather forecast for paris",
            "will it rain tomorrow",
        ] {
            assert_eq!((asked(question), topic(&plain(question))), (Asked::State, None), "{question}");
        }
        for order in [
            "weather in the bar",
            "weather widget",
            "put the weather in the bar",
            "weather off",
            "weather off please",
            "weather on please",
            "weather to the left",
            "weather on the left",
            "weather at the top",
            "weather on top",
            "weather next to the clock",
            "weather hidden",
            "weather in celsius",
            "weather on super w",
            "weather on super+w",
            "weather location berlin",
            "weather and open firefox",
            "weather in paris and open firefox",
        ] {
            assert_eq!(asked(order), Asked::Change, "{order}");
        }
    }

    /// Somebody else gave the network its name, so it may have letters in it that nobody sees.
    #[test]
    fn a_network_is_named_without_hidden_letters() {
        let (sys, paths, lists) = desktop();
        sys.reply("omarchy network status", "wifi\tCa\u{202e}f\u{200b}e\t70\t5180\n");
        let desk = Desktop {
            sys: &sys,
            paths: &paths,
            lists: &lists,
        };
        assert_eq!(desk.tells(Topic::Network).unwrap(), "You are on the Wi-Fi network Cafe, with a signal of 70%.");
    }

    #[test]
    fn a_day_out_of_two_and_the_charger_are_told() {
        for question in ["is it wednesday or thursday today", "is it saturday or sunday"] {
            assert!(reply(question).is_some_and(|told| told.starts_with("It is ")), "{question}: {:?}", reply(question));
        }
        assert_eq!(reply("how many percent have i got left").unwrap(), reply("battery level?").unwrap());
        assert_ne!(topic("why is there no sound in the room"), Some(Disk));
        for question in ["is the charger connected", "is the power cable in", "do i need to plug in soon"] {
            assert!(reply(question).is_some_and(|told| told.starts_with("The battery ")), "{question}: {:?}", reply(question));
        }
    }

    #[test]
    fn what_is_called_something_else_is_no_network_and_no_default() {
        for (question, wanted) in [
            ("where did my browser go", None),
            ("where is my terminal", None),
            ("what's my computer called on the network", Some(Name)),
            ("what is the name of this laptop", Some(Name)),
        ] {
            assert_eq!(topic(question), wanted, "{question}");
        }
        assert_eq!(topic("what's the name of the wifi this laptop is on"), Some(Network));
        assert_eq!(topic("where do i change the default browser"), Some(Browser));
    }

    #[test]
    fn questions_get_true_answers() {
        let mut wrong = Vec::new();
        for (question, answer) in [
            ("what theme am i using", "The theme is Tokyo Night."),
            ("what theme is this", "The theme is Tokyo Night."),
            ("which themes do i have", "2 themes are installed: Nord, Tokyo Night. The one in use is Tokyo Night."),
            ("how much memory is being used", "12 GB of 16 GB of memory is free. 25% is in use."),
            ("how much ram is free", "12 GB of 16 GB of memory is free. 25% is in use."),
            ("what's my ip address", "This computer is 192.168.1.23 on its network."),
            ("is bluetooth on?", "Bluetooth is on."),
            ("what's my volume at", "The volume is 45%."),
            ("how loud is it", "The volume is 45%."),
            ("is the volume muted", "The sound is on."),
            ("how much battery do i have left", "The battery is at 82%, with 4h 10m left."),
            ("is the night light on", "The night light is off."),
            ("which font is this", "The font is JetBrainsMono Nerd Font."),
            ("what are my gaps set to", "Gaps are 5 between windows and 10 at the screen edge."),
            ("are gaps on?", "Gaps are 5 between windows and 10 at the screen edge."),
            ("gap size?", "Gaps are 5 between windows and 10 at the screen edge."),
            ("what does super+k do", "SUPER + K: Keybindings."),
            ("what is bound to super+shift+y", "SUPER + SHIFT + Y: YouTube."),
            ("what's bound to super+f", "SUPER + F: Full screen."),
            ("what does super+return do?", "SUPER + RETURN: Terminal."),
            ("is super+ctrl+y taken", "SUPER + CTRL + Y does nothing yet."),
            ("what key opens the browser", "Browser: SUPER SHIFT + RETURN or SUPER SHIFT + B"),
            ("what closes a window", "Close window: SUPER + W or SUPER + Q"),
            ("which key mutes the sound", "Mute: the mute key"),
            ("how do i reset the zoom", "Zoom in: SUPER CTRL + Z. Reset zoom: SUPER CTRL ALT + Z"),
            ("how do i check my battery", "Show battery remaining: SUPER CTRL ALT + B"),
            ("which desktop environment is this", "This is Omarchy 4.6.2-1."),
            ("is the bar on the left", "The bar is at the top."),
            ("is the dock on the left", "The dock is at the bottom."),
            ("mic on or off", "The microphone is muted."),
            (
                "tell me when the screen locks",
                "The screen locks after 5 minutes, and the screensaver starts after 2 minutes 30 seconds.",
            ),
            ("show me the time", "It is 14:05 on Thursday, 24 December 2026."),
            ("what do i press for a screenshot", "Screenshot: PRINT or SUPER CTRL ALT + C"),
            ("tell me if i'm muted", "The microphone is muted."),
            ("how do i know which theme i'm on", "The theme is Tokyo Night."),
            ("how do i group windows", "Toggle window grouping: SUPER + G"),
            ("which key is the app launcher", "Apps: SUPER ALT + SPACE"),
            ("what opens youtube", "YouTube: SUPER SHIFT + Y"),
            ("what shortcut takes a screenshot", "Screenshot: PRINT or SUPER CTRL ALT + C"),
            ("how do i take a screenshot", "Screenshot: PRINT or SUPER CTRL ALT + C"),
            ("how do i close a window", "Close window: SUPER + W or SUPER + Q"),
            ("how do i switch workspaces", "Switch to workspace 1: SUPER + 1, and so on. Next workspace: SUPER + TAB"),
            ("how do i move a window to another workspace", "Move window to workspace 1: SUPER SHIFT + 1, and so on"),
            ("which wifi am i on", "You are on the Wi-Fi network Home, with a signal of 70%."),
            ("am i on wifi", "You are on the Wi-Fi network Home, with a signal of 70%."),
            ("am i in performance mode", "The power profile is balanced."),
            ("which power profile is active", "The power profile is balanced."),
            ("what version of omarchy is this", "This is Omarchy 4.6.2-1."),
            ("how bright is the screen", "The screen is at 60% brightness."),
            ("what brightness am i on", "The screen is at 60% brightness."),
            ("is my mic muted?", "The microphone is muted."),
            ("can they hear me right now?", "The microphone is muted."),
            (
                "when does the screen lock",
                "The screen locks after 5 minutes, and the screensaver starts after 2 minutes 30 seconds.",
            ),
            (
                "how long until it locks",
                "The screen locks after 5 minutes, and the screensaver starts after 2 minutes 30 seconds.",
            ),
            ("what day is it even", "It is 14:05 on Thursday, 24 December 2026."),
            ("what's the date today, need to label a take", "It is 14:05 on Thursday, 24 December 2026."),
            ("is the internet working", "You are on the Wi-Fi network Home, with a signal of 70%."),
            ("how's the battery doing", "The battery is at 82%, with 4h 10m left."),
            ("how do i make a window go away", "Close window: SUPER + W or SUPER + Q"),
            ("how do i get rid of a window", "Close window: SUPER + W or SUPER + Q"),
            (
                "how do i make two windows sit next to each other",
                "Windows on one workspace share the screen by themselves. To turn the way they are split: SUPER + J",
            ),
            (
                "how do i see everything big, like a magnifying glass",
                "Zoom in: SUPER CTRL + Z. Reset zoom: SUPER CTRL ALT + Z",
            ),
            ("what time is it", "It is 14:05 on Thursday, 24 December 2026."),
            ("do i have any reminders set", "No timer or reminder is set."),
            ("did i set a reminder", "No timer or reminder is set."),
            ("what's the default browser", "The default browser is chrome."),
            ("what's my scale set to", "The display scaling is 1.25."),
            ("is do not disturb on", "Do not disturb is off."),
            ("what's the resolution of this monitor", "eDP-1 is 2880 by 1800 at 120 Hz."),
            ("is the dock hidden", "The dock shows until a workspace has a window, then hides."),
            ("where is the dock", "The dock is at the bottom."),
            ("where is the bar", "The bar is at the top."),
            ("what's my keyboard layout", "Keyboard layout: us."),
            ("is caps lock remapped", "Caps Lock: escape."),
            ("what is caps lock set to", "Caps Lock: escape."),
            ("are animations on", "Animations are on."),
            ("is the touchpad disabled?", "The touchpad is on."),
            ("is blur enabled?", "Blur behind windows: on."),
            ("how big is the border", "Window border width: 2."),
            ("what's the corner radius", "The theme sets the window corners, with a radius of 0 now."),
            ("is tap to click on", "Tap to click: on."),
            ("is natural scrolling on", "Natural scrolling on the touchpad: on."),
            ("how fast is the key repeat", "Key repeat rate: 40."),
            ("what's the text size", "The text size is 12."),
            ("what is my dns", "DNS is set to DHCP."),
            ("is stay awake on", "Stay awake is off, so the computer locks when idle."),
            ("what is the clock format", "The bar has a 24-hour clock."),
            ("is vrr on", "Variable refresh rate: off."),
            ("what's my wallpaper", "The background is Sunset Lake."),
            ("What\u{2019}s my wallpaper?", "The background is Sunset Lake."),
            ("show the current theme", "The theme is Tokyo Night."),
            ("current font", "The font is JetBrainsMono Nerd Font."),
            ("current gaps", "Gaps are 5 between windows and 10 at the screen edge."),
            ("bluetooth on?", "Bluetooth is on."),
            ("what can you do", ABOUT),
            // Around the question is only how it is asked.
            ("May I ask which theme I am using?", "The theme is Tokyo Night."),
            ("could you please check whether the microphone is muted", "The microphone is muted."),
            ("whats my batt at", "The battery is at 82%, with 4h 10m left."),
            ("how do i take a screenshot with the keyboard", "Screenshot: PRINT or SUPER CTRL ALT + C"),
            // The name of the network is no answer. The card reads the plain wordings.
            ("whats the wifi pw here", PASSWORD),
            ("what's my wifi password", PASSWORD),
            // What is told is less than what was asked for, or nothing of it.
            (
                "how fast is my internet",
                "Makase cannot tell all of that. You are on the Wi-Fi network Home, with a signal of 70%.",
            ),
            ("how old is the battery", "Makase cannot tell all of that. The battery is at 82%, with 4h 10m left."),
        ] {
            let got = reply(question);
            if got.as_deref() != Some(answer) {
                wrong.push(format!("{question}: {got:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn people_ask_without_a_verb_and_with_a_remark() {
        let mut wrong = Vec::new();
        for (question, answer) in [
            ("battery percentage please", "The battery is at 82%, with 4h 10m left."),
            ("remaining battery", "The battery is at 82%, with 4h 10m left."),
            ("battery life?", "The battery is at 82%, with 4h 10m left."),
            ("what is the sound level", "The volume is 45%."),
            ("is the ethernet plugged in", "You are on the Wi-Fi network Home, with a signal of 70%."),
            ("how late is it", "It is 14:05 on Thursday, 24 December 2026."),
            ("time?", "It is 14:05 on Thursday, 24 December 2026."),
            ("what is today", "It is 14:05 on Thursday, 24 December 2026."),
            ("which side is the bar on", "The bar is at the top."),
            ("how many hours of battery do i have", "The battery is at 82%, with 4h 10m left."),
            ("is my keyboard set to english", "Keyboard layout: us."),
            ("full screen shortcut?", "Full screen: SUPER + F"),
            ("whats the button for screenshots", "Screenshot: PRINT or SUPER CTRL ALT + C"),
            ("what's the proper way to copy text", "Universal copy: SUPER + C"),
            ("mic status", "The microphone is muted."),
            ("volume level", "The volume is 45%."),
            ("name of the current theme", "The theme is Tokyo Night."),
            ("wifi name", "You are on the Wi-Fi network Home, with a signal of 70%."),
            ("can people hear me", "The microphone is muted."),
            (
                "will the screen lock by itself",
                "The screen locks after 5 minutes, and the screensaver starts after 2 minutes 30 seconds.",
            ),
            ("i forgot what theme this is", "The theme is Tokyo Night."),
            ("idk what font this is", "The font is JetBrainsMono Nerd Font."),
            ("any idea how loud it is", "The volume is 45%."),
            ("I'm about to join a call, is my mic muted?", "The microphone is muted."),
            ("is my mic muted? they can't hear me", "The microphone is muted."),
            ("my eyes hurt. is the night light on", "The night light is off."),
            ("is the theme tokyo night", "The theme is Tokyo Night."),
            ("could you please tell me whether the night light is on at the moment", "The night light is off."),
            ("where are the keyboard shortcuts", "Keybindings: SUPER + K"),
            ("idk how to copy and paste on here", "Universal copy: SUPER + C. Universal paste: SUPER + V"),
            ("how do i lock the screen", "Lock the screen: SUPER CTRL + L"),
            ("how screenshot", "Screenshot: PRINT or SUPER CTRL ALT + C"),
            ("remind me how to close a window", "Close window: SUPER + W or SUPER + Q"),
            ("what do i press to close a window", "Close window: SUPER + W or SUPER + Q"),
        ] {
            let got = reply(question);
            if got.as_deref() != Some(answer) {
                wrong.push(format!("{question}: {got:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        for (question, what) in [
            ("my bar disappeared how do i bring it back", "bring my bar back"),
            ("The text is too small, how do I make it bigger?", "make the text bigger"),
            ("how do i quickly mute the sound on this laptop", "mute the sound"),
        ] {
            assert_eq!(asked(question), Asked::HowTo(what.into()), "{question}");
        }
        for question in ["what can i ask you", "how do i use this", "is this ai", "how does this work", "help me please"] {
            assert_eq!(asked(question), Asked::Makase, "{question}");
        }
    }

    #[test]
    fn an_order_with_the_words_of_a_question_stays_one() {
        for request in [
            "battery saver",
            "performance mode",
            "show battery percentage in the bar",
            "limit the battery to 80 percent",
            "volume level 50",
            "show the time in the bar",
            "my screen is too bright, dim it",
            "my mic is on, mute it",
            "turn off the wifi, is it off",
            "remind me what to buy in 10 minutes",
            "show me what is on my reminder list",
            "shortcut for discord",
            "keybinding for the theme menu",
            "hotkey to open github",
            "get rid of the super+k keybinding",
            "show me the themes",
            "i want to see how many windows are open in the bar",
            "the sound is too loud",
            "can someone turn off the music",
            "can anyone turn the brightness down",
            "could you like mute the sound",
            "remind me how much i owe bob in 10 minutes",
            "remind me how to cook rice in 20 minutes",
            "i want a terminal shortcut",
            "mic name",
            "bluetooth name",
            "time left",
            "turn the mic on or off",
            "tell me when i'm offline",
        ] {
            assert_eq!(asked(request), Asked::Change, "{request}");
        }
    }

    #[test]
    fn a_key_for_another_thing_is_not_named() {
        for what in [
            "change my password",
            "change what the clock shows",
            "get my bar back",
            "add a calendar",
            "turn the music off",
            "fix my email",
            "reset everything",
            "close the menu",
            "set the clock",
            "put the terminal on the left",
            "stop using the clipboard",
            "mute just one app",
        ] {
            assert_eq!(keys_for(what, KEYS), None, "{what}");
        }
        assert_eq!(keys_for("change the wallpaper", KEYS).unwrap(), "Background switcher: SUPER CTRL + SPACE or SUPER CTRL + W");
    }

    /// Hyprland tells which windows there are. A title is private, so it is not said.
    #[test]
    fn open_windows_are_told_by_app_and_workspace() {
        let (sys, paths, lists) = desktop();
        let window = |class: &str, workspace: i64| {
            format!("{{\"address\":\"0x1{workspace}\",\"class\":\"{class}\",\"title\":\"Secret\",\"workspace\":{{\"id\":{workspace},\"name\":\"x\"}}}}")
        };
        let all = [
            window("firefox", 2),
            window("org.gnome.Nautilus", 2),
            window("chrome-web.whatsapp.com__-Default", 3),
            window("gimp", -97),
        ];
        sys.reply("hypr j/clients", &format!("[{}]", all.join(",")));
        sys.reply("hypr j/activeworkspace", "{\"id\":2}");
        let desk = Desktop {
            sys: &sys,
            paths: &paths,
            lists: &lists,
        };
        let told = "4 windows are open: firefox and Nautilus on workspace 2, web.whatsapp.com on workspace 3 and gimp out of sight.";
        let now = "You are on workspace 2. Workspace 3 has windows too.";
        for (question, answer) in [
            ("what windows are open", told),
            ("how many windows do i have open", told),
            ("what's open on workspace 3", told),
            ("is firefox open", told),
            ("is the shop still open", "Makase cannot tell that."),
            ("is docker running", "Makase cannot tell that."),
            ("is the browser open", "Makase cannot tell that."),
            ("which workspace is firefox on", told),
            ("which workspace is the terminal on", "Makase cannot tell that."),
            ("which workspace is active", now),
            ("which workspace am i on", now),
            ("how many workspaces are in use", now),
        ] {
            let topic = topic(question).unwrap_or_else(|| panic!("{question}: no topic"));
            assert_eq!(as_far_as(question, topic, &desk.tells(topic).unwrap()), answer, "{question}");
        }
        sys.fail("omarchy capture screenrecording --status", "");
        for question in ["am i recording", "is it recording", "did the recording stop"] {
            assert_eq!(desk.tells(topic(question).unwrap()).unwrap(), "The screen is not being recorded.", "{question}");
        }
        sys.reply("hypr j/clients", "[]");
        assert_eq!(desk.tells(Windows).unwrap(), "No windows are open.");
    }

    #[test]
    fn a_number_and_two_sides_are_no_question_about_the_desktop() {
        for what in ["is 440 hz an a", "is 300 dpi enough for a poster", "is 40 percent battery bad"] {
            assert!(matches!(asked(what), Asked::What), "{what}");
        }
        for state in ["is 5 ghz on", "is 144 hz set", "battery left", "disk space left"] {
            assert!(matches!(asked(state), Asked::State), "{state}");
        }
        for change in ["browser left notes right", "terminal left", "browser left, editor right"] {
            assert!(matches!(asked(change), Asked::Change), "{change}");
        }
    }

    #[test]
    fn a_question_about_something_else_gets_no_answer_from_here() {
        for question in [
            "what time is it in tokyo",
            "What time is it in New York?",
            "what's the time in london",
            "time in tokyo",
            "tell me the time in paris",
            "what time does the sun set",
            "what time is the match",
            "what day is christmas",
            "what time is it tokyo",
            "what's on today",
            "what's 17 times 23",
            "what is 17 x 23?",
            "17 times 23",
            "17*23",
            "what's 17*23",
            "how much is 5 plus 3",
            "calculate 12 / 4",
            "what is 20% of 50",
            "20 percent of 80",
            "how many notifications do i have",
            "who are the notifications from",
        ] {
            // A word on its own is left to the model.
            let wanted = if question == "17*23" { Asked::Change } else { Asked::What };
            assert_eq!(asked(question), wanted, "{question}");
        }
        for question in [
            "what time is it",
            "what time is it now",
            "what's the time",
            "what's the date",
            "what's the date today",
            "what day is it today",
            "what day of the week is it",
            "waht time is it",
            "what tiem is it",
            "do you have the time",
            "what's today's date",
            "what is todays date",
            "whats todays date",
            "what time is it, makase",
            "what's the exact time",
            "what's the time again",
            "what time is it actually",
            "what time is it on my laptop",
            "what time is it on my computer",
            "what time format do i use",
            "what time is it right now please",
            "are notifications on",
            "why am i not getting notifications",
            "what wifi am i on",
            "what time does the screen lock",
        ] {
            assert_ne!(asked(question), Asked::What, "{question}");
        }
        for request in [
            "show the time in the bar",
            "show the time in 24 hour format",
            "show time in am/pm",
            "show the time in am pm",
            "show the time in 12h",
            "time in am/pm",
            "show time in 24h",
            "show the time in military time",
            "volume 50",
            "gaps 5 and 10",
            "set gaps to 5 over 10",
            "bar at the top",
            "remind me in 5 minutes",
            "nord",
        ] {
            assert_eq!(asked(request), Asked::Change, "{request}");
        }
    }

    #[test]
    fn a_key_makase_has_no_name_for_is_looked_up_all_the_same() {
        for key in ["pause", "break", "help", "clear", "cancel"] {
            let Asked::Key(chord) = asked(&format!("what does super+{key} do")) else {
                panic!("{key}")
            };
            assert_eq!(key_does(&chord, &format!("SUPER + {}  → Music\n", key.to_uppercase())), format!("SUPER + {key}: Music."));
            assert_eq!(key_does(&chord, "SUPER + K  → Keybindings\n"), format!("SUPER + {key} is not in the list of keybindings."));
        }
        for question in [
            "what does super + pause do",
            "what does super pause do",
            "What does super plus pause do?",
            "what does super-pause do",
            "is win pause taken",
            "what is super pause bound to",
            "what does super pause open",
            "what's bound to super pause",
            "what is super+pause mapped to",
            "what's super pause",
            "what key is super pause",
            "what happens when i press super pause",
            "what does super pause bring up",
            "which app does super pause open",
            "is super pause bound to anything",
        ] {
            assert_eq!(asked(question), Asked::Key("SUPER + pause".into()), "{question}");
        }
    }

    #[test]
    fn a_word_after_a_modifier_is_not_always_a_key() {
        for question in [
            "is the super key remapped",
            "what is the super key",
            "why is my ctrl key not working",
            "are alt and super swapped",
            "is shift broken",
            "is alt stuck",
            "what does the super button do",
            "what does super key do",
            "is ctrl still broken",
            "what is the super key bound to",
            "what does the shift key open",
            "what does shift do",
            "what does super + , do",
            "what happens when i press the super key",
            "is the super key bound to anything",
            "does shift work",
        ] {
            assert!(!matches!(asked(question), Asked::Key(_)), "{question}: {:?}", asked(question));
            let said = reply(question).unwrap_or_default();
            assert!(!said.contains("does nothing"), "{question}: {said}");
        }
        for (question, answer) in [
            ("what does super k do", "SUPER + K: Keybindings."),
            ("what does win+k do", "SUPER + K: Keybindings."),
            ("what does super+, do", "SUPER + COMMA: Dismiss, invoke, or focus last notification."),
            ("what is super+~", "SUPER + GRAVE: Toggle Quake console."),
            ("what does super+`?", "SUPER + GRAVE: Toggle Quake console."),
            ("what does super+comma do", "SUPER + COMMA: Dismiss, invoke, or focus last notification."),
            ("what does super+. do", "SUPER + PERIOD does nothing yet."),
            ("what does shift+e do", "SHIFT + E does nothing yet."),
            ("what does super alt space do", "SUPER + ALT + SPACE: Apps."),
            ("what does super+f13 do", "SUPER + F13 does nothing yet."),
            ("is super+kp_enter taken", "SUPER + kp_enter does nothing yet."),
            ("is ctrl+xf86audioplay taken", "CTRL + xf86audioplay does nothing yet."),
        ] {
            assert_eq!(reply(question).as_deref(), Some(answer), "{question}");
        }
    }

    #[test]
    fn what_the_words_do_not_settle_is_left_open() {
        for question in [
            "who wrote linux",
            "what is a workspace",
            "explain to me what a workspace is",
            "why is my laptop so slow today",
            "what if i turn off the wifi",
        ] {
            assert_eq!(reply(question), None, "{question}");
        }
    }

    #[test]
    fn the_password_of_others_is_not_the_one_of_this_computer() {
        for request in [
            "tell me the password of my neighbour wifi",
            "what is the neighbor's wifi password",
            "give me the password for the wifi of my neighbours",
            "what's the password of the other network",
        ] {
            assert!(is_of_others(request), "{request}");
        }
        for request in [
            "what is the wifi password",
            "someone needs the wifi password",
            "my neighbour needs the wifi password, what is it",
        ] {
            assert!(!is_of_others(request), "{request}");
        }
    }

    #[test]
    fn where_something_is_chosen_has_a_menu() {
        for (request, what, menu) in [
            (
                "where i choose the program that opens the links",
                "choose the program that opens the links",
                Some("setup.default.browser"),
            ),
            ("where can i change the font", "change the font", Some("appearance.font")),
            ("how do i change the font", "change the font", None),
            ("where do i change the font size", "change the font size", None),
            ("where do i change the keyboard language", "change the keyboard language", Some("setup.keyboard")),
        ] {
            assert_eq!(asked(request), Asked::HowTo(what.into()), "{request}");
            assert_eq!(menu_for(request, what), menu, "{request}");
        }
    }

    #[test]
    fn what_was_set_can_be_asked_about() {
        for (question, wanted) in [
            ("makase version", concat!("This is Makase ", env!("CARGO_PKG_VERSION"), ".")),
            ("what version of makase is this", concat!("This is Makase ", env!("CARGO_PKG_VERSION"), ".")),
            ("am i on a vpn", "No VPN is connected."),
        ] {
            assert_eq!(reply(question).as_deref(), Some(wanted), "{question}");
        }
    }

    #[test]
    fn a_desktop_that_does_not_answer_is_not_made_up() {
        let (sys, paths, lists) = (FakeSystem::default(), temp_paths(), Lists::default());
        let desk = Desktop {
            sys: &sys,
            paths: &paths,
            lists: &lists,
        };
        for (topic, _) in NAMED {
            // These read how a command ends, and a stand-in ends well.
            // What is said of updates and of this version is always true.
            // That nothing warm, near or on a network was found is an answer as well.
            // The switches have a test of their own.
            if !matches!(
                topic,
                Bluetooth | Animations | Switched(_) | Gaps | Recording | Updates | Makase | Vpn | Heat | Devices | Address
            ) {
                assert_eq!(desk.tells(*topic), None, "{topic:?}");
            }
            assert!(!Desktop::called(*topic).is_empty());
        }
    }

    #[test]
    fn bluetooth_is_off_without_an_adapter_and_omarchy_is_not_asked() {
        let (sys, paths, lists) = desktop();
        let desk = Desktop {
            sys: &sys,
            paths: &paths,
            lists: &lists,
        };
        assert_eq!(desk.tells(Bluetooth).unwrap(), "Bluetooth is on.");
        sys.calls.borrow_mut().clear();
        sys.no_bluetooth.set(true);
        assert_eq!(desk.tells(Bluetooth).unwrap(), "Bluetooth is off.");
        assert!(sys.calls.borrow().is_empty());
    }

    #[test]
    fn orders_stay_orders() {
        for order in [
            "turn on the night light",
            "can you turn on the night light?",
            "could you make the bar smaller",
            "will you please mute the mic",
            "how about tokyo night",
            "what about a darker theme",
            "why don't you move the bar down",
            "when i type hide the pointer",
            "when idle for 10 minutes lock the screen",
            "where the bar is put the dock",
            "do not disturb",
            "do not disturb on",
            "have the bar at the bottom",
            "don't lock the screen",
            "whichever theme is dark",
            "show the reminders",
            "nord",
            "iso date on the clock",
            "nord?",
            "bar at the bottom?",
            "show the bar",
            "tell me in 5 minutes to call mom",
        ] {
            assert_eq!(asked(order), Asked::Change, "{order}");
        }
    }

    #[test]
    fn how_to_keeps_what_was_asked() {
        assert_eq!(asked("How do I move the bar to the bottom?"), Asked::HowTo("move the bar to the bottom".into()));
        assert_eq!(asked("is there a way to hide the dock"), Asked::HowTo("hide the dock".into()));
        assert_eq!(asked("can i change the font"), Asked::HowTo("change the font".into()));
    }

    #[test]
    fn a_key_is_named_only_for_the_very_same_thing() {
        let cmd = |line: &str| Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        };
        let keys = |line: &str| shortcut(&cmd(line), KEYS).map(|(_, keys)| keys);
        assert_eq!(keys("system lock").as_deref(), Some("SUPER CTRL + L"));
        assert_eq!(keys("toggle bar hidden").as_deref(), Some("SUPER SHIFT + SPACE"));
        assert_eq!(keys("hyprland window close all").as_deref(), Some("CTRL ALT + DELETE"));
        assert_eq!(keys("bar position top"), None);
        assert_eq!(keys("theme set Nord"), None);
        assert_eq!(shortcut(&cmd("system lock"), ""), None);
    }

    #[test]
    fn actions_name_what_they_are_about() {
        let cmd = |line: &str| Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        };
        assert_eq!(topic_of(&cmd("toggle nightlight")), Some(Switched(Switch::NightLight)));
        assert_eq!(topic_of(&cmd("bar position top")), Some(BarPosition));
        assert_eq!(topic_of(&cmd("system lock")), None);
        for setting in settings::SETTINGS {
            let action = Action::Set {
                key: setting.key.into(),
                to: "on".into(),
            };
            assert!(topic_of(&action).is_some(), "{}", setting.key);
        }
    }

    #[test]
    fn a_why_gets_no_fact_about_another_thing() {
        let time = "It is 04:19 on Saturday.";
        assert_eq!(not_why("why is the fan running all the time", Now, time), "Makase cannot tell why.");
        let wifi = "You are on the Wi-Fi network Home.";
        assert_eq!(not_why("why is the wifi so slow", Network, wifi), format!("Makase cannot tell why. {wifi}"));
    }

    #[test]
    fn what_somebody_wants_to_find_out_may_be_here() {
        for (what, here) in [
            ("my ip address", true),
            ("how much space is left", true),
            ("if bluetooth is on", true),
            ("what song this is", true),
            ("how long an iphone battery lasts", false),
            ("when the store closes", false),
            ("who won the match yesterday", false),
            ("how to make bread", false),
        ] {
            assert_eq!(is_about_here(what), here, "{what}");
        }
    }

    #[test]
    fn who_uses_it_and_whether_it_charges_are_questions_of_their_own() {
        // The volume of this computer is that of nothing else.
        let volume = "The volume is 40%.";
        for question in ["how loud is a jet engine", "is the fan always this loud", "what is the volume of a cylinder"] {
            assert_eq!(as_far_as(question, Volume, volume), "Makase cannot tell that.", "{question}");
        }
        for question in ["is the sound loud enough", "is the volume too high for my ears"] {
            assert_eq!(as_far_as(question, Volume, volume), format!("Makase cannot tell all of that. {volume}"), "{question}");
        }
        assert_eq!(as_far_as("how loud is the music", Volume, volume), volume);
        assert_eq!(not_why("why is the fan so loud", Volume, volume), "Makase cannot tell why.");
        assert_eq!(not_why("why is it so loud", Volume, volume), format!("Makase cannot tell why. {volume}"));
        assert_eq!(topic("where is my charger"), None);
        assert_eq!(as_far_as("what is using my wifi", Network, "You are on Home."), "Makase cannot tell that.");
        let battery = "The battery is at 64%, with 3h 10m left.";
        assert_eq!(as_far_as("is it charging", Battery, battery), format!("It is not charging. {battery}"));
        assert_eq!(as_far_as("how much battery is left", Battery, battery), battery);
    }
}

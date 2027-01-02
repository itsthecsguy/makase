//! Reads a request with the cards, without the model.

use crate::action::Action;
use crate::apps::{self, Shelf};
use crate::cards::{self, Evidence, Here, How, Leaves, Read, Reading, Slot, Way};
use crate::catalog::Catalog;
use crate::clock;
use crate::courtesy;
use crate::cover;
use crate::deed::{self, Deed};
use crate::enter;
use crate::gist;
use crate::grammar::Lists;
use crate::guard;
use crate::hints::{close_edge, open_edge};
use crate::hypr::{self, Window};
use crate::level;
use crate::lists::{self, Sources};
use crate::look;
use crate::monitors;
use crate::opening;
use crate::pair;
use crate::phrase::{self, Fit, Fits, Kind, Phrase, Said};
use crate::plan::MOST;
use crate::remind;
use crate::request;
use crate::routes;
use crate::screen;
use crate::slot;
use crate::spaces;
use crate::sums;
use crate::system::{Paths, System, Told};
use crate::talkback;
use crate::timers;
use crate::values;
use crate::wish;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// What people say before a request and after it, and mean nothing by. In the
/// form `phrase::plain` gives. "Again", "always", "never", "every", "all",
/// "other" and "not" change a request, so they are not here.
const BEFORE: &[&str] = &[
    "please",
    "pls",
    "plz",
    "can you",
    "can u",
    "could you",
    "could u",
    "would you",
    "would u",
    "will you",
    "will u",
    "would you be so kind as to",
    "would you be so good as to",
    "could you be so kind as to",
    "if you would be so kind",
    "be so good as to",
    "be so kind as to",
    "do you think you might",
    "could i trouble you to",
    "may i trouble you to",
    "might i trouble you to",
    "might i ask you to",
    "may i ask you to",
    "i should like to",
    "i should like you to",
    "i would like you to",
    "i would be grateful if you could",
    "id be grateful if you could",
    "i would appreciate it if you could",
    "may i ask",
    "might i ask",
    "can i ask",
    "tell me",
    "do you know",
    "do you happen to know",
    "i would like to know",
    "i should like to know",
    "id like to know",
    "i want to know",
    "oh dear",
    "dear me",
    "my dear",
    "can we",
    "could we",
    "can ya",
    "why dont you",
    "i want to",
    "i wanna",
    "want to",
    "i want u to",
    "i need u to",
    "id appreciate it if you could",
    "id like it if you could",
    "do me a favor and",
    "be so kind and",
    "be a dear and",
    "do you think you could",
    "do you think you can",
    "i was wondering if you could",
    "i wonder if you could",
    "i was hoping you could",
    "it would be great if you could",
    "it would be nice if you could",
    "itd be great if you could",
    "itd be nice if you could",
    "i want you to",
    "id like to",
    "id like you to",
    "i would like to",
    "id love to",
    "i need to",
    "i need you to",
    "help me",
    "help me to",
    "lets",
    "let us",
    "go ahead and",
    "try to",
    "maybe",
    "actually",
    "so",
    "oops",
    "whoops",
    "omg",
    "jesus",
    "damn",
    "gosh",
    "you may",
    "you can",
    "feel free to",
    "well",
    "alright",
    "alrighty",
    "right then",
    "um",
    "uh",
    "ugh",
    "oh",
    "yeah",
    "yes",
    "man",
    "dude",
    "sorry",
    "quick",
    "real quick",
    "brb",
    "hey",
    "hi",
    "hello",
    "yo",
    "ok",
    "okay",
    "just",
    "quickly",
    "kindly",
    "now",
    "hi there",
    "thanks",
    "thank you",
    "thx",
    "ay",
    "aye",
    "ayo",
    "oi",
    "eh",
    "aight",
    "gn",
    "goodnight",
    "good night",
    "hey there",
    "hello there",
    "good morning",
    "good afternoon",
    "good evening",
    "good day",
    "excuse me",
    "pardon me",
    "sorry to bother you",
    "sorry to bother you again",
    "sorry to bother you but",
    "sorry to trouble you but",
    "sorry to disturb you but",
    "sorry for bothering you but",
    "im sorry but",
    "sorry but",
    "i hate to ask but",
    "if its not too much trouble",
    "if it is not too much trouble",
    "if its no trouble",
    "if it isnt too much trouble",
    "if it isnt too much bother",
    "if its not too much bother",
    "if its not a bother",
    "would it trouble you to",
    "would it bother you to",
    "no no",
    "no no no",
    "if its ok",
    "if its okay",
    "if its alright",
    "if its possible",
    "if possible",
    "if you can",
    "if you could",
    "if you dont mind",
    "if you have a moment",
    "if you have a second",
    "if you have a minute",
    "if you have time",
    "whenever you can",
    "whenever you like",
    "whenever you have a moment",
    "when you can",
    "no rush",
    "no hurry",
    "no rush but",
    "no hurry but",
    "there is no hurry",
    "there is no rush",
    "theres no hurry",
    "theres no rush",
    "there is no hurry at all",
    "there is no rush at all",
    "at your convenience",
    "when you have a moment",
    "when you have a second",
    "when you have a minute",
    "when you get a chance",
    "would you please",
    "be a dear",
    "firstly",
    "first of all",
    "first off",
    "you know what",
    "hmm",
    "hm",
    "erm",
    "er",
    "argh",
    "ahh",
    "ah",
    "aw",
    "ow",
    "ouch",
    "wow",
    "whoa",
    "omg",
    "omfg",
    "wtf",
    "ffs",
    "jeez",
    "geez",
    "gosh",
    "god",
    "oh god",
    "oh my god",
    "oh no",
    "damn",
    "dammit",
    "damn it",
    "yikes",
    "nah",
    "yep",
    "yup",
    "yea",
    "bro",
    "bruh",
    "buddy",
    "mate",
    "pal",
    "guys",
    "my friend",
    "really",
    "possibly",
    "perhaps",
    "honestly",
    "basically",
    "anyway",
    "anyways",
    "also",
    "and",
    "then",
    "and then",
    "shh",
    "shhh",
    "sshh",
    "shush",
    "phew",
    "hiya",
    "night night",
    "nighty night",
    "finally",
];
const BEHIND: &[&str] = &[
    "please",
    "pls",
    "plz",
    "thanks",
    "thx",
    "thank you",
    "thank u",
    "for me",
    "now",
    "right now",
    "rn",
    "right away",
    "straight away",
    "immediately",
    "asap",
    "as soon as you can",
    "quickly",
    "quick",
    "real quick",
    "real fast",
    "for now",
    "for the moment",
    "at the moment",
    "if you can",
    "if you could",
    "if possible",
    "if thats possible",
    "if you dont mind",
    "if you would",
    "if you please",
    "if you would be so kind",
    "if its not too much trouble",
    "if it is not too much trouble",
    "many thanks",
    "brb",
    "bbl",
    "afk",
    "gtg",
    "g2g",
    "already",
    "when you can",
    "ok",
    "okay",
    "cheers",
    "ty",
    "tysm",
    "thanks a lot",
    "thank you so much",
    "thank you very much",
    "pretty please",
    "can you",
    "could you",
    "man",
    "dude",
    "bro",
    "buddy",
    "mate",
    "makase",
    "lol",
    "on this computer",
    "on my computer",
    "on this laptop",
    "on my laptop",
    "on this pc",
    "on my pc",
    "will you",
    "would you",
    "will u",
    "would u",
    "in here",
    "around here",
    "for my taste",
    "for my liking",
    "for my eyes",
    "for my ears",
    "until i say otherwise",
    "until i say so",
    "until further notice",
    "if thats ok",
    "if thats okay",
    "if thats alright",
    "if its ok",
    "if its okay",
    "if its possible",
    "if its not too much to ask",
    "if it isnt too much trouble",
    "if its no trouble",
    "if you have a moment",
    "if you have a second",
    "when you have a moment",
    "when you have a second",
    "when you have a minute",
    "when you have a chance",
    "when you get a chance",
    "thank you kindly",
    "thank you in advance",
    "thanks in advance",
    "thanks so much",
    "thanks very much",
    "thank you so very much",
    "much appreciated",
    "id appreciate it",
    "i would appreciate it",
    "that would be great",
    "that would be nice",
    "that would be lovely",
    "thatd be great",
    "thatd be nice",
    "ta",
    "tyvm",
    "haha",
    "hahaha",
    "lmao",
    "omg",
    "ffs",
    "tbh",
    "honestly",
    "fam",
    "bruh",
    "pal",
    "my friend",
    "sir",
    "alright",
    "then",
    "instead",
    "as well",
    "too",
    "also",
    "i guess",
    "real soon",
    "on here",
    "over here",
    "if its there",
    "if it is there",
    "if its installed",
    "if it is installed",
    "if thats installed",
    "if installed",
    "if its available",
    "if available",
    "if you have it",
    "if you have that",
    "if i have it",
    "if we have it",
    "if it exists",
    "if thats a thing",
    "if you know how",
    "if thats something you can do",
    "on this machine",
    "on my machine",
    "on this thing",
    "on the computer",
    "on the laptop",
    "in the computer",
    "in my computer",
    "in this computer",
    "in omarchy",
    "on omarchy",
    "k thx",
    "k",
    "danke",
    "gracias",
    "merci",
    "obrigado",
    "before i forget",
    "before i forget it",
    "when you get a sec",
    "when you get a second",
    "when you get a minute",
    "i beg you",
    "thanks a bunch",
    "thanks a million",
    "youre the best",
    "youre a star",
    "or whatever",
    "or something",
    "or something like that",
    "or so",
    "or anything",
];
/// These say nothing on their own, and in front of an order. "Cool theme" and
/// "first workspace" are about a theme and a workspace.
const ALONE: &[&str] = &[
    "first",
    "listen",
    "look",
    "right",
    "sure",
    "cool",
    "great",
    "perfect",
    "nice",
    "shit",
    "crap",
    "fine",
    "good",
    "no",
    "morning",
    "afternoon",
    "evening",
    "night",
    "bye",
    "goodbye",
    "tea",
    "coffee",
    "lunch",
    "dinner",
    "enough",
    "ok enough",
    "thats enough",
    "night night",
    "can that be done",
    "is that possible",
    "can you do that",
    "if that is possible",
];
/// The ones of them that are courtesy behind a search too. "Apocalypse now" is
/// a film.
const BEHIND_TEXT: &[&str] = &[
    "please",
    "pls",
    "plz",
    "thanks",
    "thx",
    "thank you",
    "thank u",
    "if its there",
    "if its installed",
    "if installed",
    "if you have it",
];

/// What people write in a chat, and the same in full.
const SHORT: &[(&str, &str)] = &[
    ("gimme", "give me"),
    ("lemme", "let me"),
    ("gotta", "have to"),
    ("wanna", "want to"),
    ("u", "you"),
    ("ur", "your"),
    ("thru", "through"),
    ("w/o", "without"),
    ("w/", "with"),
    ("bg", "background"),
    ("vol", "volume"),
    ("pic", "picture"),
    ("pics", "pictures"),
    ("ss", "screenshot"),
    ("fs", "fullscreen"),
    ("ws", "workspace"),
    ("kbd", "keyboard"),
    ("notifs", "notifications"),
    ("prev", "previous"),
    ("rec", "recording"),
    ("anims", "animations"),
    ("ff", "fast-forward"),
    ("powersave", "power save"),
    ("n", "and"),
    ("nd", "and"),
    ("r", "are"),
    ("yt", "youtube"),
    ("jst", "just"),
    ("nxt", "next"),
    ("dwn", "down"),
    ("smol", "small"),
    ("ded", "dead"),
    ("bt", "bluetooth"),
    ("bck", "back"),
    ("b4", "before"),
    ("othr", "other"),
    ("wrkspace", "workspace"),
    ("wrkspc", "workspace"),
    ("em", "them"),
    ("lil", "little"),
    ("calc", "calculator"),
    ("batt", "battery"),
    ("notif", "notification"),
    ("scrn", "screen"),
    ("kb", "keyboard"),
    ("txt", "text"),
    ("vid", "video"),
    ("vids", "videos"),
    ("docs", "documents"),
    ("dl", "download"),
    ("dls", "downloads"),
    ("opn", "open"),
    ("trn", "turn"),
    ("til", "until"),
    ("abt", "about"),
    ("smth", "something"),
    ("da", "the"),
    ("teh", "the"),
    ("hte", "the"),
    ("th", "the"),
    ("yu", "you"),
    ("yuo", "you"),
    ("ya", "you"),
    ("cn", "can"),
    ("cna", "can"),
    ("cud", "could"),
    ("cld", "could"),
    ("wud", "would"),
    ("wld", "would"),
    ("shud", "should"),
    ("hav", "have"),
    ("hv", "have"),
    ("wana", "want to"),
    ("wnna", "want to"),
    ("gona", "going to"),
    ("gonna", "going to"),
    ("dis", "this"),
    ("dat", "that"),
    ("thsi", "this"),
    ("tihs", "this"),
    ("taht", "that"),
    ("plese", "please"),
    ("pleas", "please"),
    ("pleaze", "please"),
    ("plase", "please"),
    ("plaese", "please"),
    ("pelase", "please"),
    ("toggel", "toggle"),
    ("swithc", "switch"),
    ("plss", "please"),
    ("abit", "a bit"),
    ("alot", "a lot"),
    ("alittle", "a little"),
    ("rly", "really"),
    ("wat", "what"),
    ("wut", "what"),
    ("wht", "what"),
    ("bc", "because"),
    ("coz", "because"),
    ("becuase", "because"),
    ("nite", "night"),
    ("lite", "light"),
    ("brite", "bright"),
    ("briter", "brighter"),
    ("lowd", "loud"),
    ("lowder", "louder"),
    ("musik", "music"),
    ("muzik", "music"),
    ("skreen", "screen"),
    ("sreen", "screen"),
    ("sond", "sound"),
    ("soudn", "sound"),
    ("tunr", "turn"),
    ("trun", "turn"),
    ("tun", "turn"),
    ("turnoff", "turn off"),
    ("turnon", "turn on"),
    ("switchoff", "switch off"),
    ("shutoff", "shut off"),
    ("mor", "more"),
    ("evrything", "everything"),
    ("everythin", "everything"),
    ("wrk", "work"),
    ("bri", "brightness"),
    ("desktp", "desktop"),
    ("wndow", "window"),
    ("windo", "window"),
    ("tho", "though"),
    ("paus", "pause"),
    ("pase", "pause"),
    ("nigth", "night"),
    ("nihgt", "night"),
    ("ligth", "light"),
    ("lihgt", "light"),
    ("hole", "whole"),
    ("ths", "this"),
    ("trak", "track"),
    ("mke", "make"),
    ("mak", "make"),
    ("clos", "close"),
    ("al", "all"),
    ("skrinshot", "screenshot"),
    ("dnd", "do not disturb"),
    ("wify", "wifi"),
    ("pleese", "please"),
    ("litle", "little"),
    ("percnt", "percent"),
    ("precent", "percent"),
    ("ngiht", "night"),
    ("notfis", "notifications"),
    ("workspce", "workspace"),
    ("wallpapr", "wallpaper"),
    ("bluethooth", "bluetooth"),
    ("kinda", "a bit"),
    ("noo", "no"),
    ("widnow", "window"),
    ("moev", "move"),
    ("mvoe", "move"),
    ("oepn", "open"),
    ("clsoe", "close"),
    ("colse", "close"),
    ("swich", "switch"),
    ("volme", "volume"),
    ("opne", "open"),
    ("tomorow", "tomorrow"),
    ("tommorow", "tomorrow"),
    ("tommorrow", "tomorrow"),
    ("tomorrw", "tomorrow"),
    ("tmrw", "tomorrow"),
    ("tmr", "tomorrow"),
    ("tmrrw", "tomorrow"),
    ("remidner", "reminder"),
    ("remider", "reminder"),
    ("reminderr", "reminder"),
    ("remidn", "remind"),
    ("remimd", "remind"),
    ("remnid", "remind"),
    ("mintues", "minutes"),
    ("minuts", "minutes"),
    ("minuets", "minutes"),
    ("tiemr", "timer"),
    ("timre", "timer"),
    ("tmier", "timer"),
    ("itmer", "timer"),
    ("alrm", "alarm"),
    ("alram", "alarm"),
    ("aint", "isnt"),
    ("scren", "screen"),
    ("sceen", "screen"),
    ("scrren", "screen"),
    ("screeen", "screen"),
    ("adn", "and"),
    ("nad", "and"),
    ("plsae", "please"),
    ("mial", "mail"),
    ("nitelight", "night light"),
    ("donw", "down"),
    ("musik", "music"),
    ("darkmode", "dark mode"),
    ("lightmode", "light mode"),
    ("lockscreen", "lock the screen"),
    ("donotdisturb", "do not disturb"),
];

/// What people say in front of a thing they want to have, or before an order
/// that could be a question too.
const WISHES: &[&str] = &[
    "is there a way to",
    "is it possible to",
    "would it be possible to",
    "want",
    "need",
    "i want",
    "i need",
    "i want to have",
    "i would like",
    "i would like to have",
    "i should like",
    "i should like to have",
    "may i have",
    "might i have",
    "id like",
    "id like to have",
    "id love",
    "id prefer",
    "i prefer",
    "id rather have",
    "give me",
    "can i have",
    "could i have",
    "can i get",
    "could i get",
    "can we have",
    "let me have",
    "lets have",
    "i could use",
    "how about",
    "i wish",
    "it would be great if",
    "it would be nice if",
    "itd be great if",
    "itd be nice if",
    "it would be nice to",
    "it would be lovely if",
    "it would be good if",
    "it would be cool if",
    "it would be awesome if",
    "itd be lovely if",
    "itd be good if",
    "i want to hear",
    "i would like to hear",
    "i should like to hear",
    "id like to hear",
    "id love to hear",
    "let me hear",
    "it would be nice to have",
    "it would be good to have",
    "it would be great to have",
    "itd be nice to have",
    "itd be great to have",
    "i would love",
    "i would love to have",
    "id love to have",
    "i would prefer",
    "get me",
    "can you get me",
    "let me get",
    "what about",
    "hows about",
    "time for",
    "its time for",
    "we need",
    "we want",
    "make sure",
    "i think",
    "i think i want",
    "i think i need",
    "back to",
    "go back to",
    "take me back to",
    "bring me back to",
    "im in the mood for",
    "i feel like",
];
/// How somebody says what they do not want.
const NO_WISHES: &[&str] = &[
    "i dont want",
    "i do not want",
    "i dont want any",
    "i dont want to have",
    "i dont want to see",
    "i dont want to see any",
    "i dont need",
    "i do not need",
    "i dont need any",
    "i dont like",
    "i do not like",
    "i dont want to hear",
    "no more",
    "without",
    "enough of",
    "enough with",
    "get rid of",
    "i can do without",
];

/// What the cards make of a request. Anything but a whole fit is `No`.
///
/// The request is read as it was typed first, then with slips put right, then
/// as a list of several, and last with its grammar made plain, see `others`.
pub fn read(request: &str, here: &Here) -> Read {
    read_with(phrase::all(), request, here)
}

fn read_with(phrases: &[Phrase], request: &str, here: &Here) -> Read {
    SEEN.set(Some(HashMap::new()));
    phrase::keep(true);
    let sys = Told::new(here.sys);
    let here = &Here { sys: &sys, ..*here };
    let read = match read_in_turn(phrases, request, here) {
        Read::One(reading) if does_what_is_forbidden(phrases, request, &reading, here) => Read::Out(guard::SAID_NOT_TO.into()),
        Read::One(_) if guard::is_taken_back(request) => Read::Out(guard::SAID_NOT_TO.into()),
        Read::One(_) | Read::No if says_how_it_is(request) => Read::Out(guard::TOLD.into()),
        // To stop charging at 80 is for Omarchy to wait for.
        Read::One(reading) if waits_for_it(request) && !reading.card.is_some_and(|card| card.id.starts_with("charge.")) => Read::No,
        Read::One(reading) => match held_to_what_it_says(phrases, request, reading, here) {
            Read::One(reading) if names_a_song(request, &reading) => Read::One(guessed(reading)),
            read => read,
        },
        Read::No if forbids_it_ever(phrases, request, here) => Read::Out(guard::SAID_NOT_TO.into()),
        read => read,
    };
    phrase::keep(false);
    SEEN.set(None);
    read
}

/// "Mute the sound as soon as the lecture starts" is for later. "As soon as you can" is
/// for now.
fn waits_for_it(request: &str) -> bool {
    let words: Vec<String> = request.split_whitespace().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let waits = |four: &[String]| four[..3] == ["as", "soon", "as"] && !["you", "u", "possible", "ya"].contains(&four[3].as_str());
    words.windows(4).any(waits)
}

/// "Put the music on that I played last friday" wants that music, and the plan only
/// plays what is there.
fn names_a_song(request: &str, reading: &Reading) -> bool {
    const WHO: &[&str] = &["i", "we", "you", "he", "she", "they", "my", "was"];
    let words: Vec<String> = request.split_whitespace().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let says = |pair: &[String]| ["that", "which"].contains(&pair[0].as_str()) && WHO.contains(&pair[1].as_str());
    reading.evidence != Evidence::Whole && reading.card.is_some_and(|card| card.id == "media.play") && words.windows(2).skip(1).any(says)
}

/// A plan that leaves out the word that decides: the music of last Friday, a button
/// in a search of the web, an app that should only be there. What is the user's own
/// in a search is for `guard::held`.
fn held_to_what_it_says(phrases: &[Phrase], request: &str, reading: Reading, here: &Here) -> Read {
    const WAS_CLOSED: &str = "Makase does not know what was closed. It can open an app again by its name, for example: open the browser";
    const WHICH_MUSIC: &str = "Makase does not know what played before. To go on with what is loaded, type: play the music";
    let plain: Vec<String> = request.split_whitespace().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let words: Vec<&str> = plain.iter().map(String::as_str).collect();
    // "Do my maths homework" is one thing to do, and no app and a file.
    let looks = || reading.actions.iter().any(|action| matches!(action, Action::Do { card, .. } if card == "open.look"));
    if reading.card.is_none() && parts(request).len() == 1 && looks() {
        return Read::No;
    }
    if !timers::says_timer(request) {
        // "Tell me when the download is done" and "stop the music after this one" name
        // none that is set.
        let is_named = |reading: &Reading| reading.values.last().is_some_and(|name| timers::is_set(&name.id, here.sys));
        let id = reading.card.map_or("", |card| card.id);
        if (id == "timer.stop" || id == "timer.left_of" && words.first() == Some(&"tell")) && !is_named(&reading) {
            return Read::No;
        }
        // "Open the notes and delete the last one" is about a note. Alone it may be a timer.
        let stops = |action: &Action| matches!(action, Action::Do { card, .. } if card == "timer.stop");
        let is_last = request.to_lowercase().trim_end_matches(['.', '!', ' ']).ends_with(" one");
        if is_last && reading.actions.iter().any(stops) {
            return match reading.card {
                Some(_) => Read::One(guessed(reading)),
                None => Read::No,
            };
        }
    }
    // "The volume is at max, that's too much" says how it is.
    if reading.card.is_some_and(|card| ["sound.set", "light.set"].contains(&card.id)) && words.contains(&"is") {
        let way = match words.windows(2).find(|two| two[0] == "too").map(|two| two[1]) {
            Some("much" | "loud" | "high" | "bright" | "strong") => Some(["turn the volume down", "make the screen darker"]),
            Some("quiet" | "low" | "dark" | "little" | "dim") => Some(["turn the volume up", "make the screen brighter"]),
            _ => None,
        };
        if let Some([sound, light]) = way {
            let is_sound = reading.card.is_some_and(|card| card.id == "sound.set");
            return one(phrases, if is_sound { sound } else { light }, here);
        }
    }
    // "Open Notion and write down the plan" wants it written there.
    if reading.card.is_none() && reading.actions.iter().any(|action| matches!(action, Action::Do { card, .. } if card == "open.write")) {
        return Read::No;
    }
    // "Note to self, buy bread in 20 minutes" wants a reminder.
    let is_number = |word: &str| ["a", "an", "one", "two", "five", "ten", "half", "noon"].contains(&word) || word.starts_with(|c: char| c.is_ascii_digit());
    let is_length = |word: &str| ["sec", "min", "hour", "hr"].iter().any(|unit| word.starts_with(unit));
    let rings = words.windows(3).any(|three| three[0] == "in" && is_number(three[1]) && is_length(three[2])) || words.windows(2).any(|two| two[0] == "at" && is_number(two[1]));
    if rings && reading.card.is_some_and(|card| card.id == "open.write") {
        return Read::No;
    }
    // "I need the PDF and the essay side by side" wants two windows that are open.
    // The file manager puts no files there.
    let is_looked_for = |action: &Action| matches!(action, Action::Do { card, .. } if card == "open.look");
    if words.windows(3).any(|three| three[0] == "side" && three[1] == "by" && three[2] == "side") && reading.actions.iter().any(is_looked_for) {
        return two_windows(request, here).map_or(Read::No, Read::One);
    }
    match reading.card.map_or("", |card| card.id) {
        "ws.go" => match one_workspace_on(&words).map(|way| one(phrases, &format!("{way} workspace"), here)) {
            Some(Read::One(next)) => Read::One(next),
            _ => Read::One(reading),
        },
        // "It's cold in here, make it warmer" is about the heating.
        "night.on" | "night.off" if words.windows(2).any(|two| ["in here", "in this", "outside"].contains(&two.join(" ").as_str())) && is_cold_or_warm(&words) => Read::No,
        // "The one I was in before this" is a window.
        "media.prev" if words.windows(3).any(|three| three[0] == "i" && three[1] == "was" && ["in", "on", "at"].contains(&three[2])) => {
            part_read(phrases, "go back to the window i was in", here).map_or(Read::No, |back| Read::One(guessed(back)))
        }
        // Chrome and Steam have an entry of their own in the menu.
        "app.remove" => match reading.values.first().and_then(|app| own_removal(&app.says)) {
            Some(route) => Read::One(Reading {
                actions: vec![Action::Cmd {
                    argv: ["menu", "summon", route].map(String::from).to_vec(),
                }],
                ..reading
            }),
            None => Read::One(reading),
        },
        // "Too many tabs, close this one" is about a tab.
        "window.close" | "all.close" if words.iter().any(|word| ["tab", "tabs"].contains(word)) => Read::No,
        // "Close the last one I opened" and "close the floating one" may be another.
        "window.close" if words.contains(&"opened") && words.contains(&"last") => Read::No,
        "window.close" if words.contains(&"floating") && !words.iter().any(|word| ["this", "that"].contains(word)) => Read::No,
        // "I closed the wrong window, bring it back" is about no minimized one.
        "window.restore" if words.iter().any(|word| ["closed", "close", "shut", "quit"].contains(word)) => Read::Out(WAS_CLOSED.into()),
        // "The white balance is wrong" is no theme.
        "theme.set" if reading.values.first().is_some_and(|theme| names_something_else(&words, &theme.id)) => Read::No,
        "media.play" if says_which_music(&words) => Read::Out(WHICH_MUSIC.into()),
        "open.search" if !words.iter().any(|word| ["web", "internet", "online", "google"].contains(word)) => {
            let text = reading.values.first().map_or("", |value| value.id.as_str());
            let text: Vec<String> = text.split_whitespace().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
            let text: Vec<&str> = text.iter().map(String::as_str).collect();
            // "Look up the word serendipity" is for a dictionary.
            let defines = words.starts_with(&["look", "up"]) && matches!(text[..], [_, "word", _]);
            if !defines && matches!(text[..], ["the" | "that" | "my", "button" | "tab" | "cell" | "paragraph" | "line" | "word", ..]) {
                return Read::Out(cover::INSIDE.into());
            }
            if let Some(both) = with_an_order_behind(phrases, request, here) {
                return Read::One(both);
            }
            // "Search on eBay" says where and not what for.
            let on_it = match text[..] {
                ["on" | "in", ref site @ ..] if (1..4).contains(&site.len()) => one(phrases, &format!("open {}", site.join(" ")), here),
                _ => Read::No,
            };
            match on_it {
                Read::One(open) if open.card.is_some_and(|card| card.id == "open.site") => Read::One(guessed(open)),
                _ => Read::One(reading),
            }
        }
        // "The YouTube homepage" is the site, and no search.
        "open.videos"
            if reading
                .values
                .first()
                .is_some_and(|text| ["homepage", "home page", "site", "website"].contains(&phrase::plain(&text.id).as_str())) =>
        {
            one(phrases, "open youtube", here)
        }
        // "YouTube on the big screen" looks for nothing.
        "open.videos" if reading.values.first().is_some_and(|text| is_a_place(&text.id)) => match one(phrases, "open youtube", here) {
            Read::One(open) => Read::One(guessed(open)),
            _ => Read::No,
        },
        // "Bring the calculator up" opens it when it has no window. "Where is it" asks.
        "focus.app"
            if !words
                .iter()
                .take(2)
                .any(|word| ["where", "where's", "wheres", "find", "lost", "can't", "cant", "cannot", "is", "which", "what"].contains(word)) =>
        {
            let open = || cards::act(cards::find("open.app")?, reading.values.clone(), reading.evidence.min(Evidence::Likely), here).ok();
            Read::One(if has_no_window(&reading, here) { open().unwrap_or(reading) } else { reading })
        }
        // "I want to have WhatsApp on here" says nothing of its size.
        "app.max" if !words.iter().any(|word| SIZES.contains(word)) => match reading.values.first().map(|app| one(phrases, &format!("open {}", app.says), here)) {
            Some(Read::One(open)) => Read::One(guessed(open)),
            _ => Read::One(reading),
        },
        _ => Read::One(reading),
    }
}

/// The entry of Omarchy's menu that removes this app, such as Remove > Gaming > Steam.
fn own_removal(app: &str) -> Option<&'static str> {
    let words = |name: &str| -> Vec<String> { name.to_lowercase().split_whitespace().filter(|word| *word != "desktop").map(String::from).collect() };
    let app = words(app);
    let fits = |label: &str| label.split(" > ").nth(2).is_some_and(|name| words(name).iter().all(|word| app.contains(word)));
    let all = routes::ROUTES
        .iter()
        .filter(|(id, label, _)| id.starts_with("remove.") && !id.contains(".development.") && fits(label));
    // "Brave Origin" fits Brave as well.
    all.max_by_key(|(_, label, _)| label.len()).map(|(id, ..)| *id)
}

/// "On the big screen" and "in a new window" say where, and name no video.
fn is_a_place(text: &str) -> bool {
    const PLACES: &[&str] = &[
        "screen",
        "monitor",
        "display",
        "tv",
        "window",
        "workspace",
        "desktop",
        "left",
        "right",
        "side",
        "here",
        "tab",
        "browser",
        "background",
    ];
    let words: Vec<String> = text.split_whitespace().map(|word| phrase::plain(close_edge(word))).collect();
    let leads = words.first().is_some_and(|first| ["on", "in", "to", "at"].contains(&first.as_str()));
    leads && words.len() < 6 && words.last().is_some_and(|last| PLACES.contains(&last.as_str()))
}

/// "The white noise is annoying": the name of the theme is only what kind of noise.
fn names_something_else(words: &[&str], theme: &str) -> bool {
    const LOOK: &[&str] = &[
        "theme",
        "look",
        "looks",
        "one",
        "background",
        "wallpaper",
        "screen",
        "desktop",
        "mode",
        "style",
        "colors",
        "colours",
        "color",
        "colour",
        "design",
        "skin",
    ];
    let theme = theme.to_lowercase();
    words
        .windows(3)
        .any(|three| three[0] == theme && !LOOK.contains(&three[1]) && ["is", "are", "was", "looks", "keeps"].contains(&three[2]))
}

/// "Find a recipe for pancakes and open Spotify" is a search and an order.
fn with_an_order_behind(phrases: &[Phrase], request: &str, here: &Here) -> Option<Reading> {
    let parts = request::parts(request);
    let (order, before) = parts.split_last().filter(|(_, before)| !before.is_empty())?;
    let is_clear = order.split(' ').next().is_some_and(starts_an_order);
    let order = match held(phrases, order, here, Kind::Say) {
        Read::One(reading) if is_clear && !reading.card.is_some_and(has_text) && !reading.actions.is_empty() => reading,
        _ => return None,
    };
    let Read::One(search) = one(phrases, &before.join(" and "), here) else { return None };
    let part = |reading: Reading| Part {
        reading,
        kind: Kind::Say,
        said: Vec::new(),
    };
    joined(vec![part(search), part(order)]).map(guessed)
}

/// "Back one workspace" counts from here, and is no workspace 1.
fn one_workspace_on(words: &[&str]) -> Option<&'static str> {
    let is_one = |two: &[&str]| ["one", "1", "a"].contains(&two[0]) && ["workspace", "desktop"].contains(&two[1]);
    if !words.windows(2).any(is_one) {
        return None;
    }
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    match () {
        () if has(&["back", "backwards", "left"]) => Some("previous"),
        () if has(&["forward", "forwards", "further", "ahead", "on", "over", "right"]) => Some("next"),
        () => None,
    }
}

/// True if it says how warm the room is, and not the colors.
fn is_cold_or_warm(words: &[&str]) -> bool {
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    has(&["cold", "warm", "hot", "freezing", "chilly"]) && !has(&["screen", "display", "light", "colors", "colours", "tone", "eyes", "blue"])
}

/// What somebody says who wants a window to be large.
const SIZES: &[&str] = &[
    "big",
    "bigger",
    "biggest",
    "large",
    "larger",
    "max",
    "maximum",
    "maximize",
    "maximise",
    "maximized",
    "maximised",
    "fill",
    "fills",
    "whole",
    "full",
    "entire",
    "all",
    "cover",
    "covers",
    "screen",
    "space",
    "room",
    "huge",
    "out",
    "fullscreen",
    "complete",
    "monitor",
    "display",
    "occupy",
];

/// "The music that I played last Friday" and "the song from yesterday".
fn says_which_music(words: &[&str]) -> bool {
    const HEARD: &[&str] = &["played", "heard", "listened", "liked", "had", "used", "watched", "saw"];
    const DAYS: &[&str] = &[
        "night",
        "week",
        "month",
        "year",
        "time",
        "weekend",
        "summer",
        "winter",
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    let heard = words.windows(2).any(|two| two[0] != "the" && HEARD.contains(&two[1]));
    let then = words.contains(&"yesterday") || words.windows(2).any(|two| two[0] == "last" && DAYS.contains(&two[1]));
    then && (heard || words.contains(&"from") || words.contains(&"yesterday"))
}

/// A white desktop that hurts, or a sun that is brighter than the screen.
fn too_much_light(phrases: &[Phrase], request: &str, here: &Here) -> Option<Reading> {
    let cure = match request {
        white if is_blinded(white) => "use a dark theme",
        sunny if is_in_the_sun(sunny) => "make the screen brighter",
        _ => return None,
    };
    plainly(phrases, cure, here).map(guessed)
}

/// "Light mode is burning my eyes" and "my eyes hurt from all this white".
fn is_blinded(request: &str) -> bool {
    const HURTS: &[&str] = &[
        "hurt", "hurts", "hurting", "burn", "burns", "burning", "blind", "blinds", "blinding", "killing", "kills", "stings",
    ];
    let words: Vec<String> = request.split(' ').map(phrase::plain).filter(|word| !word.is_empty()).collect();
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    let is_light = has(&["white"])
        || words
            .windows(2)
            .any(|two| ["light", "bright"].contains(&two[0].as_str()) && ["mode", "theme", "background", "colors"].contains(&two[1].as_str()));
    is_light
        && has(HURTS)
        && words.len() < 14
        && !has(&[
            "not",
            "dont",
            "doesnt",
            "like",
            "remind",
            "search",
            "why",
            "text",
            "letters",
            "noise",
            "wallpaper",
            "please",
            "want",
            "give",
        ])
}

/// "The sun is right on my screen, I can't read anything".
fn is_in_the_sun(request: &str) -> bool {
    let words: Vec<String> = request.split(' ').map(phrase::plain).filter(|word| !word.is_empty()).collect();
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    let is_order = |word: &String| starts_an_order(word) || WHEN.contains(&word.as_str());
    has(&["sun", "sunlight", "sunshine", "glare"])
        && has(&["screen", "display", "see", "read", "laptop"])
        && words.len() < 16
        && !words.iter().any(is_order)
        && !has(&["wallpaper", "theme", "picture", "background", "about"])
}

/// "It's freezing in here" and "it's hot today" are about the room. Alone "it is
/// freezing" is about a program.
fn is_about_the_room(part: &str) -> bool {
    const WEATHER: &[&str] = &["noisy", "freezing", "cold", "hot", "warm", "boiling", "chilly", "stuffy", "raining", "snowing", "windy"];
    let words: Vec<String> = part.split(' ').map(phrase::plain).filter(|word| !word.is_empty()).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let is_it = matches!(words[..], ["its", ..] | ["it", "is", ..] | ["so", ..]) && words.iter().any(|word| WEATHER.contains(word));
    is_it
        && words.len() < 8
        && matches!(
            words[..],
            [.., "in", "here"] | [.., "outside"] | [.., "today"] | [.., "tonight"] | [.., "in", "this", "room"]
        )
}

/// "On a call in two minutes" and "my class starts at 9": what is about to happen.
/// It is why, and no time for the order beside it.
fn is_about_to_start(words: &[String]) -> bool {
    const EVENTS: &[&str] = &[
        "call",
        "meeting",
        "talk",
        "class",
        "lesson",
        "lecture",
        "presentation",
        "interview",
        "show",
        "film",
        "movie",
        "match",
        "exam",
        "guests",
        "visitors",
        "train",
        "bus",
        "taxi",
        "flight",
        "appointment",
        "standup",
        "webinar",
        "rehearsal",
        "session",
    ];
    const NONE: &[&str] = &[
        "remind", "tell", "warn", "wake", "ping", "timer", "alarm", "reminder", "before", "after", "when", "until", "till", "if", "unless", "then", "every", "move", "cancel",
        "book", "join", "open", "stop", "mute", "turn", "want", "set", "start", "text", "email", "mail", "send", "message", "ask", "add", "put",
    ];
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let is_when = |at: usize| ["in", "at"].contains(&words[at]) && words.get(at + 1).is_some_and(|word| is_a_time(word));
    // "At the meeting at 3" is a time, and "the meeting at 3" is a thing.
    let tells = match words.first() {
        Some(&("the" | "a" | "this" | "that")) => words
            .iter()
            .any(|word| ["is", "starts", "starting", "begins", "leaves", "departs", "arrives", "comes"].contains(word)),
        Some(first) => {
            // "Zoom call in 5 minutes".
            let is_second = words.get(1).is_some_and(|next| EVENTS.contains(next)) && ![ORDERS, MORE, POLITE].iter().any(|list| list.contains(first));
            is_second
                || EVENTS.contains(first)
                || [
                    "i", "im", "ive", "we", "were", "weve", "my", "our", "his", "her", "on", "in", "got", "have", "theres", "video",
                ]
                .contains(first)
        }
        None => false,
    };
    tells
        && words.len() < 11
        && words.iter().any(|word| EVENTS.contains(word))
        && !words.iter().any(|word| NONE.contains(word))
        && (1..words.len()).any(|at| is_when(at) || ["soon", "starting", "starts"].contains(&words[at]))
}

/// Words between a "not" and its verb: "do not ever", "don't you dare", "never
/// again just".
const BETWEEN: &[&str] = &[
    "ever",
    "really",
    "just",
    "even",
    "only",
    "actually",
    "simply",
    "you",
    "dare",
    "again",
    "please",
    "now",
    "yet",
    "also",
    "want",
    "wanna",
    "need",
    "to",
    "think",
    "should",
    "time",
    "go",
    "and",
    "i",
    "we",
    "accidentally",
    "suddenly",
    "always",
    "immediately",
    "automatically",
    "completely",
];

/// "Do not ever mute the sound" and "I hope you don't turn off Bluetooth": an order
/// behind a "not" that only forbids it, and nothing else in the sentence. "Don't
/// show the bar" and "never lock the screen" want something, and "it does not
/// close" tells.
fn forbids_it_ever(phrases: &[Phrase], request: &str, here: &Here) -> bool {
    const NOES: &[&str] = &["dont", "not", "never"];
    const EVER: &[&str] = &["ever", "really", "just", "even", "actually", "you", "dare"];
    const AUX: &[&str] = &["do", "will", "should", "must", "would", "can", "could"];
    const WANTS: &[&str] = &["show", "let", "use", "play", "start", "keep", "lock", "dim", "give", "get", "set", "save"];
    const SAYS: &[&str] = &["said", "maybe", "please", "rather", "so", "and"];
    if request.trim_end_matches(['.', '!', ' ']).contains([',', '.', ';', '!', '?', '"']) {
        return false;
    }
    let plain: Vec<String> = request.split_whitespace().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let is = |at: usize, list: &[&str]| plain.get(at).is_some_and(|word| list.contains(&word.as_str()));
    let Some(no) = (0..plain.len()).find(|at| is(*at, NOES)) else { return false };
    let start = (no + 1..plain.len()).find(|at| !is(*at, EVER)).unwrap_or(plain.len());
    let who = (0..no).rev().find(|at| !is(*at, AUX));
    let is_to_makase = who.is_none_or(|who| is(who, SAYS) || is(who, &["you"]) && !(who > 0 && is(who - 1, &["why", "can", "if"])));
    // Without any of these the model has read a great many such requests.
    let is_more = start > no + 1 || who.is_some_and(|who| !is(who, POLITE));
    if !is_to_makase || !is_more || is(start, WANTS) || (0..no).any(|at| is(at, ORDERS)) || !plain.get(start).is_some_and(|word| starts_an_order(word)) {
        return false;
    }
    match one(phrases, &plain[start..].join(" "), here) {
        Read::One(reading) => !reading.card.is_some_and(has_text),
        Read::Out(why) => why.ends_with("already."),
        _ => false,
    }
}

/// The last look at a plan: true if it does what the request says not to do, in
/// whatever words that stands. "I hope you do not mute it" has a whole order
/// behind its "not". "Don't let the screen turn off" wants something else, and its
/// plan is not the one for what is behind the "not".
fn does_what_is_forbidden(phrases: &[Phrase], request: &str, reading: &Reading, here: &Here) -> bool {
    const LONGEST: usize = 10;
    const NOES: &[&str] = &["dont", "not", "never", "didnt", "wont", "shouldnt", "nobody", "wouldnt"];
    if reading.actions.is_empty() || reading.card.is_some_and(has_text) || request.contains(['"', '\u{201c}']) {
        return false;
    }
    let words: Vec<&str> = request.split_whitespace().collect();
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let is = |at: usize, list: &[&str]| plain.get(at).is_some_and(|word| list.contains(&word.as_str()));
    // "Why don't you lock the screen" asks for it.
    // "Not so loud" is a wish of its own, and "connected or not" asks.
    let forbids = |at: &usize| is(*at, NOES) && !is(at + 1, &["disturb", "so", "too", "as", "that", "very"]) && !(*at > 0 && is(at - 1, &["why", "if", "or"]));
    (0..words.len()).filter(forbids).any(|no| {
        let start = (no + 1..words.len()).find(|at| !is(*at, BETWEEN)).unwrap_or(words.len());
        let end = (start..words.len())
            .find(|at| words[*at].ends_with([',', '.', ';', '!', '?']))
            .map_or(words.len(), |at| at + 1);
        (start + 1..=end.min(start + LONGEST)).rev().any(|end| {
            let order = words[start..end].iter().map(|word| close_edge(open_edge(word))).collect::<Vec<_>>().join(" ");
            matches!(one(phrases, &order, here), Read::One(other) if other.actions.iter().any(|action| reading.actions.contains(action)))
        })
    })
}

fn read_in_turn(phrases: &[Phrase], request: &str, here: &Here) -> Read {
    let request = called(request);
    let request = with_its_number(&request).or_else(|| with_dots(&request)).unwrap_or(request);
    // In "all I want is a dark screen" nobody says how the screen is.
    let small = request.to_lowercase();
    let wish = ["all i want is ", "what i want is ", "all i need is ", "what i need is "]
        .iter()
        .find(|wish| small.starts_with(**wish) && small.len() == request.len());
    let request = wish.map_or_else(
        || request.clone(),
        |wish| format!("{} {}", if wish.contains("want") { "i want" } else { "i need" }, &request[wish.len()..]),
    );
    if let Some(read) = on_another_screen(phrases, &request, here) {
        return read;
    }
    if let Some(reading) = to_a_screen(phrases, &request, here) {
        return Read::One(reading);
    }
    // "Set the second monitor to 1080p, the text is tiny".
    if let [order, why] = &parts(&request)[..] {
        if let Some(Read::One(reading)) = on_another_screen(phrases, order, here).filter(|_| may_be_left_out(why)) {
            return Read::One(guessed(reading));
        }
    }
    if let Some(reading) = side_by_side(phrases, &beside_it(&request).unwrap_or_else(|| request.clone()), here) {
        return Read::One(reading);
    }
    if let Some((place, text)) = searched(&request, here) {
        match one(phrases, &format!("search {place} for {text}"), here) {
            // "My files" is no text for a search, and "the web for my files" is none either.
            Read::One(reading) if reading.values.iter().any(|value| value.id == text) => return Read::One(reading),
            _ => {}
        }
    }
    if let Some(open) = talkback::unnamed(&request) {
        return Read::Needs(open);
    }
    match one(phrases, &request, here) {
        Read::No => {}
        // A panel is for what no card of its own sets, see `valued`.
        Read::One(reading) if reading.evidence == Evidence::Likely && is_value_panel(&reading) => {
            return valued(phrases, &request, here).unwrap_or(Read::One(reading));
        }
        // "Back to normal size" is about the window only when that fills the screen.
        Read::One(reading) if reading.evidence == Evidence::Likely && reading.card.is_some_and(|card| card.id == "window.unfull") => {
            return valued(phrases, &request, here).unwrap_or(Read::One(reading));
        }
        // "The headphones instead of the speakers" is no name of an output.
        Read::Out(why) => {
            return match valued(phrases, &request, here) {
                Some(Read::One(reading)) => Read::One(reading),
                _ => Read::Out(why),
            };
        }
        read => return read,
    }
    if let Some(read) = valued(phrases, &request, here) {
        return read;
    }
    if let Some(read @ (Read::One(_) | Read::Out(_))) = with_hz_apart(&request).map(|request| one(phrases, &request, here)) {
        return read;
    }
    if let Some(Read::One(reading)) = clock::in_digits(&request).map(|request| one(phrases, &request, here)) {
        return Read::One(Reading {
            evidence: Evidence::Likely,
            ..reading
        });
    }
    match for_how_long(phrases, &request, here) {
        // "For a while and lock". `mixed` names the part that needs an end.
        Read::No
            if parts(&request)
                .iter()
                .any(|part| one(phrases, part, here) == Read::No && matches!(for_how_long(phrases, part, here), Read::Needs(_))) =>
        {
            return Read::No
        }
        Read::No => {}
        read => return read,
    }
    let request = for_each(&request).unwrap_or(request);
    if crate::guard::is_taken_back(&request) {
        return Read::Out(crate::guard::SAID_NOT_TO.into());
    }
    match corrected(phrases, &request, here) {
        Read::No => {}
        read => return read,
    }
    if let Some(reading) = a_timer_beside(&parts(&request)) {
        return Read::One(reading);
    }
    match several(phrases, &parts(&request), here) {
        Read::No => {}
        Read::One(reading) if is_a_text_before_more(&reading, &parts(&request)) => return Read::One(guessed(reading)),
        read => return read,
    }
    // A "scrren shot" is no list of two apps.
    match written_out(&request).map(|long| one(phrases, &long, here)) {
        Some(Read::One(reading)) if !reading.card.is_some_and(has_text) => {
            return Read::One(Reading {
                evidence: Evidence::Likely,
                ..reading
            })
        }
        _ => {}
    }
    // "Mute n lock" is a list too.
    if let Some(Read::One(reading)) = written_out(&request).map(|long| several(phrases, &parts(&long), here)) {
        return Read::One(Reading {
            evidence: Evidence::Likely,
            ..reading
        });
    }
    if let Some(reading) = off_and_on(phrases, &request, here) {
        return Read::One(reading);
    }
    if let Some(reading) = opened(phrases, &request, here) {
        return Read::One(reading);
    }
    if let Some(Read::One(reading)) = airplane(&request).map(|order| one(phrases, order, here)) {
        return Read::One(Reading {
            evidence: Evidence::Likely,
            ..reading
        });
    }
    if let Some(Read::One(reading)) = or_the_like(&request).map(|first| one(phrases, &first, here)) {
        if reading.card.is_some_and(is_an_opening) && !reading.card.is_some_and(has_text) {
            return Read::One(Reading {
                evidence: Evidence::Likely,
                ..reading
            });
        }
    }
    match others(phrases, &request, here) {
        Read::No => match talkback::needs(phrases, &request, here) {
            Read::No => too_much_light(phrases, &request, here)
                .or_else(|| two_windows(&request, here))
                .or_else(|| the_other_one(phrases, &request, here))
                .or_else(|| soon_told(&parts(&request)))
                .or_else(|| loosely(phrases, &request, here))
                .or_else(|| by_what_is_done(phrases, &request, here))
                .map(Read::One)
                .or_else(|| {
                    let less = in_fewer_words(&request)?;
                    match read_in_turn(phrases, &less, here) {
                        Read::One(reading) => Some(guessed(reading))
                            .filter(|reading| !reading.card.is_some_and(has_text) && !reading.actions.is_empty() && may_be_guessed(reading))
                            .map(Read::One),
                        Read::Out(why) if why.ends_with("already.") => Some(Read::Out(why)),
                        _ => None,
                    }
                })
                .unwrap_or(Read::No),
            needs => needs,
        },
        read => read,
    }
}

/// "Can they still hear me?" beside "kill the mic" says why.
fn is_heard(words: &[String]) -> bool {
    let words: Vec<&str> = words
        .iter()
        .map(String::as_str)
        .filter(|word| !["still", "now", "all", "maybe", "even", "really"].contains(word))
        .collect();
    matches!(
        words[..],
        ["can" | "could" | "do", .., "hear" | "see", "me" | "us"] | ["can" | "could" | "do", .., "hear" | "see", "me" | "us", "here" | "typing" | "talking"]
    ) && words.len() < 8
}

/// "Move this to the other workspace, number 3" with the number in its place.
fn with_its_number(request: &str) -> Option<String> {
    const PLACES: &[&str] = &["workspace", "desktop", "desk"];
    const SMALL: &[&str] = &["the", "number", "nr", "no", "one", "workspace", "desktop", "desk", "please", "pls"];
    const COUNTED: &[&str] = &["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"];
    const NUMBERS: &[&str] = &["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
    let (order, which) = request.split_once(',').filter(|(_, which)| !which.contains(','))?;
    let words: Vec<String> = which.split_whitespace().map(|word| close_edge(open_edge(word)).to_lowercase()).collect();
    let number = |word: &String| {
        let place = |list: &[&str]| list.iter().position(|one| one == word).map(|at| at + 1);
        word.parse().ok().filter(|n| (1..=10).contains(n)).or_else(|| place(COUNTED)).or_else(|| place(NUMBERS))
    };
    let (found, rest): (Vec<&String>, Vec<&String>) = words.iter().partition(|word| number(word).is_some() && (words.len() == 1 || *word != "one"));
    let ([n], true) = (&found[..], rest.iter().all(|word| SMALL.contains(&word.as_str()))) else {
        return None;
    };
    let mut order: Vec<&str> = order.split(' ').collect();
    let place = order.pop().filter(|place| PLACES.contains(&place.to_lowercase().as_str()))?;
    order.pop().filter(|which| ["other", "another", "different"].contains(&which.to_lowercase().as_str()))?;
    if order.last().is_some_and(|word| ["the", "a", "my"].contains(word)) {
        order.pop();
    }
    Some(format!("{} {place} {}", order.join(" "), number(n)?))
}

/// "Reddit dot com" as it is typed.
fn with_dots(request: &str) -> Option<String> {
    const ENDS: &[&str] = &["com", "org", "net", "io", "dev", "de", "co", "app", "tv", "edu", "gov"];
    let words: Vec<&str> = request.split(' ').collect();
    let at = (1..words.len().saturating_sub(1)).find(|at| words[*at].eq_ignore_ascii_case("dot") && ENDS.contains(&close_edge(words[at + 1]).to_lowercase().as_str()))?;
    let address = format!("{}.{}", words[at - 1], words[at + 1]);
    Some([&words[..at - 1], &[address.as_str()], &words[at + 2..]].concat().join(" "))
}

/// "Set the external monitor to 1080p" and "60 hz on the old one": the words are read
/// as if that screen were in use, and the plan names it.
fn on_another_screen(phrases: &[Phrase], request: &str, here: &Here) -> Option<Read> {
    let words: Vec<String> = words_of(request).iter().map(|word| close_edge(open_edge(word)).to_lowercase()).collect();
    let (rest, which) = monitors::elsewhere(&words.iter().map(String::as_str).collect::<Vec<_>>(), here.sys)?;
    let is_for_one =
        |card: Option<&'static cards::Card>| card.is_some_and(|card| ["screen.size", "screen.rate", "screen.turn"].contains(&card.id) || spaces::for_one(card.id).is_some());
    let name = match &which {
        monitors::Which::Is(name) => name.as_str(),
        _ => "",
    };
    let sys = monitors::From { sys: here.sys, name };
    let there = match &which {
        monitors::Which::Is(_) => Here { sys: &sys, ..*here },
        _ => *here,
    };
    // What was read so far is about the screen in use.
    let before = SEEN.replace(Some(HashMap::new()));
    let some = |read: Read| match read {
        Read::No => None,
        Read::One(reading) if is_value_panel(&reading) => None,
        read => Some(read),
    };
    let read = phrase::apart(|| {
        some(one(phrases, &rest, &there))
            .or_else(|| some(one(phrases, &with_hz_apart(&rest)?, &there)))
            .or_else(|| some(valued(phrases, &rest, &there)?))
            .unwrap_or(Read::No)
    });
    SEEN.set(before);
    let is_one = match &read {
        Read::One(reading) => is_for_one(reading.card),
        Read::Which(all) => all.iter().all(|reading| is_for_one(reading.card)),
        Read::Out(why) => why.starts_with("This screen can do ") || why.contains("this screen can do "),
        Read::Needs(open) => is_for_one(Some(open.card)),
        Read::No => false,
    };
    if !is_one {
        return None;
    }
    let renamed = |reading: Reading| {
        let card = reading.card?;
        if let Some(card) = spaces::for_one(card.id).and_then(cards::find) {
            let screen = cards::Value {
                id: name.into(),
                says: name.into(),
            };
            return cards::act(card, [vec![screen], reading.values].concat(), reading.evidence, here).ok();
        }
        let values = reading.values.iter().map(|value| cards::Value {
            id: screen::for_screen(name, &value.id),
            says: value.says.clone(),
        });
        let (title, done) = screen::named_for(card.id, name, &reading.values.first()?.says);
        let reading = cards::act(card, values.collect(), reading.evidence, here).ok()?;
        Some(Reading { title, done, ..reading })
    };
    match (&which, read) {
        (monitors::Which::Says(why), _) => Some(Read::Out(why.clone())),
        (monitors::Which::InUse(_), read) => Some(read),
        (_, Read::One(reading)) => renamed(reading).map(Read::One),
        (_, Read::Which(all)) => all.into_iter().map(renamed).collect::<Option<Vec<Reading>>>().map(Read::Which),
        (_, Read::Out(why)) => Some(Read::Out(why.replacen("This screen", name, 1).replacen("this screen", name, 1))),
        // The answer to the question would be for the screen in use.
        _ => None,
    }
}

/// "Go to the laptop screen" and "move this to the HDMI monitor": what "the other
/// screen" would get, with the screen that is named. The one in use is said to be so.
fn to_a_screen(phrases: &[Phrase], request: &str, here: &Here) -> Option<Reading> {
    const NAMED: &[(&str, &str)] = &[
        ("screen.next", "screen.go"),
        ("window.to_screen", "window.to_named"),
        ("app.to_screen", "app.to_named"),
        ("space.to_screen", "space.to_named"),
    ];
    let words: Vec<String> = words_of(request).iter().map(|word| close_edge(open_edge(word)).to_lowercase()).collect();
    let (rest, name) = monitors::somewhere(&words.iter().map(String::as_str).collect::<Vec<_>>(), here.sys)?;
    let Read::One(reading) = one(phrases, &rest, here) else { return None };
    let card = reading.card?;
    let (_, named) = NAMED.iter().find(|(of_other, _)| *of_other == card.id)?;
    let screen = cards::Value { id: name.clone(), says: name };
    cards::act(cards::find(named)?, [reading.values, vec![screen]].concat(), reading.evidence, here).ok()
}

/// An order that words alone made a question, or a start that became an end:
/// "turn on the tv" asks for no list of screens, "10 minutes" is no time of day, and
/// "do not disturb in 10 minutes" is for later.
fn reads_too_much(plain: &[String], reading: &Reading) -> bool {
    const ASKS_FOR: &[&str] = &["show", "tell", "give", "check", "find", "see", "read", "list", "get"];
    let Some(card) = reading.card else { return false };
    let first = plain.first().map_or("", String::as_str);
    let orders = starts_an_order(first) && !ASKS_FOR.contains(&first);
    let has = |said: &str| plain.iter().any(|word| word == said);
    card.id == "ask.day" || card.id.starts_with("ask.") && orders || card.id.starts_with("quiet.for") && has("in") && !has("for") && !has("until")
}

/// "My class starts in ten minutes, warn me then".
fn soon_told(parts: &[String]) -> Option<Reading> {
    let [event, order] = parts else { return None };
    let small = |part: &String| part.split(' ').map(phrase::plain).collect::<Vec<_>>();
    let (event, order) = (small(event), small(order).join(" "));
    let asks = [
        "warn me",
        "tell me",
        "remind me",
        "let me know",
        "alert me",
        "ping me",
        "give me a shout",
        "call me",
        "dont let me forget",
        "remind me then",
        "warn me then",
        "tell me then",
    ];
    if !is_about_to_start(&event) || !asks.contains(&order.trim_end_matches(" please")) {
        return None;
    }
    let at = (1..event.len()).find(|at| ["in", "at"].contains(&event[*at].as_str()) && event.get(at + 1).is_some_and(|word| is_a_time(word)))?;
    a_reminder(&format!("remind me {} that {}", event[at..].join(" "), event[..at].join(" "))).map(guessed)
}

/// The request without what says where somebody sits, what something is for or how
/// far back it goes, and with a few roundabout words said plainly. `None` if there
/// is nothing of that. It is asked last, so the plan is a guess.
fn in_fewer_words(request: &str) -> Option<String> {
    let before = request.split(' ').map(phrase::plain).collect::<Vec<_>>().join(" ");
    /// What changes nothing at the end of a part.
    const ENDS: &[&str] = &[
        "on here",
        "in here",
        "on there",
        "over here",
        "that are on here",
        "that are here",
        "that there are",
        "there are",
        "that i have",
        "i have",
        "at this time of night",
        "at this time of day",
        "at this time of the day",
        "at this hour",
        "for this hour",
        "for this time of night",
        "for this time of day",
        "for this time of the day",
        "at this late hour",
        "to save battery",
        "to save the battery",
        "to save some battery",
        "to save power",
        "to save energy",
        "in everything",
        "on everything",
        "everywhere",
        "in all apps",
        "in all programs",
        "in every app",
        "that makes noise",
        "that makes a noise",
        "that makes any noise",
        "that makes sound",
        "that makes a sound",
        "either",
        "for a change",
        "for once",
        "for me to read",
        "for me to see",
        "for my eyes",
        "for the eyes",
        "for my ears",
        "if you can",
        "if possible",
        "if thats possible",
        "somehow",
        "on the screen now",
    ];
    /// And what does so up to the end of the part, once it starts.
    const STARTS: &[&str] = &[
        "so i can",
        "so that i can",
        "so we can",
        "so that we can",
        "so he can",
        "so she can",
        "so they can",
        "so everyone can",
        "so everybody can",
        "so i dont have to",
        "with the sun",
        "with all this sun",
        "with this sun",
        "with the light from",
        "with all this light",
        "from where i",
        "from where we",
        "from where it",
    ];
    const PLAINLY: &[(&str, &str)] = &[
        ("every thing", "everything"),
        ("emoji thing", "emoji panel"),
        ("emoji thingy", "emoji panel"),
        ("emoji stuff", "emoji panel"),
        ("clipboard thing", "clipboard panel"),
        ("clipboard thingy", "clipboard panel"),
        ("just this bit of the screen", "a part of the screen"),
        ("this bit of the screen", "a part of the screen"),
        ("this part of the screen", "a part of the screen"),
        ("this piece of the screen", "a part of the screen"),
        ("this corner of the screen", "a part of the screen"),
        ("this 1 corner of the screen", "a part of the screen"),
        ("this one corner of the screen", "a part of the screen"),
        ("that corner of the screen", "a part of the screen"),
        ("only this bit", "a part of the screen"),
        ("just this bit", "a part of the screen"),
        ("back to", "to"),
        ("play the audio again", "resume the music"),
        ("play the sound again", "resume the music"),
        ("be quiet", "mute the sound"),
        ("be silent", "mute the sound"),
        ("the orange thing", "the night light"),
        ("the orange stuff", "the night light"),
        ("that orange thing", "the night light"),
        ("the yellow thing", "the night light"),
        ("the orange", "the night light"),
        ("this little video", "this window"),
        ("this video", "this window"),
        ("this little player", "this window"),
        ("all next to each other", "next to each other"),
        ("a little", "a bit"),
        ("right up", "all the way up"),
        ("bit too", "too"),
        ("use some quiet", "use silence"),
        ("want some quiet", "want silence"),
        ("need some quiet", "need silence"),
        ("night thing", "night light"),
        ("lock this thing", "lock the computer"),
        ("lock this up", "lock the computer"),
        ("lock it up", "lock the computer"),
        ("the icons are", "everything is"),
        ("want on the", "want to go on the"),
    ];
    let request = without_scorn(request);
    let request = without_first(&request).unwrap_or(request);
    let request = all_alike(&request).or_else(|| same_number(&request)).unwrap_or(request);
    let request = left_in_peace(&request).unwrap_or(request);
    let request = where_it_was(&request).unwrap_or(request);
    let request = black_not_white(&request).unwrap_or(request);
    let typed = request.split(' ').map(phrase::plain).collect::<Vec<_>>().join(" ");
    let all: Vec<String> = request.split(", ").map(|part| part.split(' ').map(phrase::plain).collect::<Vec<_>>().join(" ")).collect();
    let less = |part: &String| {
        let mut line = format!(" {part} ");
        for (run, usual) in PLAINLY {
            line = line.replace(&format!(" {run} "), &format!(" {usual} "));
        }
        if let Some(at) = STARTS.iter().filter_map(|start| line.find(&format!(" {start} "))).filter(|at| *at > 0).min() {
            line.truncate(at + 1);
        }
        let end = ENDS.iter().filter(|end| line.ends_with(&format!(" {end} "))).map(|end| end.len()).max();
        if let Some(end) = end.filter(|end| line.trim().len() > end + 1) {
            line.truncate(line.len() - end - 1);
        }
        line.replace(" on here ", " ").trim().to_string()
    };
    let short: Vec<String> = all.iter().map(less).collect();
    let is_new = short != all || typed != before;
    (is_new && short.iter().all(|part| !part.is_empty())).then(|| short.join(", "))
}

/// "That awful music" and "the radio music" are the music. What somebody thinks of a
/// thing says nothing about what to do with it. Two words in one are two again.
fn without_scorn(request: &str) -> String {
    const SCORN: &[&str] = &[
        "awful",
        "horrible",
        "terrible",
        "stupid",
        "annoying",
        "damn",
        "damned",
        "bloody",
        "silly",
        "ugly",
        "fucking",
        "freaking",
        "goddamn",
        "wretched",
        "irritating",
        "obnoxious",
        "blasted",
        "ridiculous",
        "dumb",
        "dreadful",
        "lousy",
        "nasty",
    ];
    const KINDS: &[&str] = &["radio", "background", "loud"];
    const FIRST: &[&str] = &[
        "volume",
        "brightness",
        "screen",
        "sound",
        "music",
        "wifi",
        "bluetooth",
        "dark",
        "light",
        "night",
        "next",
        "previous",
        "close",
        "open",
        "turn",
        "mute",
        "play",
        "pause",
        "skip",
        "lock",
        "stop",
        "take",
    ];
    const LAST: &[&str] = &[
        "up",
        "down",
        "off",
        "on",
        "mode",
        "song",
        "track",
        "window",
        "browser",
        "terminal",
        "files",
        "theme",
        "music",
        "sound",
        "computer",
        "screen",
        "screenshot",
        "this",
        "it",
    ];
    let words: Vec<&str> = request.split(' ').collect();
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let goes = |at: usize| {
        let (word, next) = (plain[at].as_str(), plain.get(at + 1).map_or("", String::as_str));
        let is_thing = !next.is_empty() && !["1", "ones", "it", "and"].contains(&next);
        at > 0 && !words[at].ends_with(',') && (SCORN.contains(&word) && is_thing || KINDS.contains(&word) && ["music", "song", "songs"].contains(&next))
    };
    let apart = |word: &str| {
        let first = FIRST.iter().find(|first| word.strip_prefix(**first).is_some_and(|rest| LAST.contains(&rest)))?;
        (word != "lockdown").then(|| format!("{first} {}", &word[first.len()..]))
    };
    let kept = (0..words.len()).filter(|at| !goes(*at));
    kept.map(|at| apart(&plain[at]).map_or_else(|| words[at].into(), |two| words[at].replace(close_edge(open_edge(words[at])), &two)))
        .collect::<Vec<_>>()
        .join(" ")
}

/// "First take a screenshot, then close the window" is a list as it is without its "first".
fn without_first(request: &str) -> Option<String> {
    let rest = request.strip_prefix("first ").or_else(|| request.strip_prefix("First "))?;
    rest.contains(" then ")
        .then(|| rest.replace(", then ", ", ").replace(" and then ", ", ").replace(" then ", ", "))
}

/// "The files and the browser, both open" and "wifi, bluetooth, both off" with the last
/// word for each of them.
fn all_alike(request: &str) -> Option<String> {
    let (things, end) = request.rsplit_once(", ")?;
    let end: Vec<String> = end.split(' ').map(phrase::plain).collect();
    let end: Vec<&str> = end.iter().map(String::as_str).collect();
    let state = match end[..] {
        ["both" | "all", state] | ["all", _, state] | ["all", "of", "them", state] | [state, "both" | "all"] => state,
        _ => return None,
    };
    let things: Vec<&str> = things.split(", ").flat_map(|some| some.split(" and ")).collect();
    let is_order = |thing: &&str| thing.split(' ').next().is_some_and(|first| starts_an_order(&phrase::plain(first)));
    if !["open", "on", "off", "up", "down"].contains(&state) || things.iter().any(is_order) {
        return None;
    }
    let verb = if state == "open" { "open".into() } else { format!("turn {state}") };
    Some(things.iter().map(|thing| format!("{verb} {thing}")).collect::<Vec<_>>().join(", "))
}

/// "Set the volume to 20 and the brightness too" with the number for both.
fn same_number(request: &str) -> Option<String> {
    let parts = parts(request);
    let [first, then] = &parts[..] else { return None };
    let then = then.strip_suffix(" too").or_else(|| then.strip_suffix(" as well")).or_else(|| then.strip_suffix(" also"))?;
    let (_, number) = first.rsplit_once(" to ")?;
    let is_thing = then.split(' ').count() < 4 && !cover::names_nothing(then) && !then.split(' ').next().is_some_and(|first| starts_an_order(&phrase::plain(first)));
    (is_thing && number.starts_with(|c: char| c.is_ascii_digit())).then(|| format!("{first}, set {then} to {number}"))
}

/// "Stop bugging me with popups" wants none of them, and "stop bothering me" wants quiet.
fn left_in_peace(request: &str) -> Option<String> {
    const BOTHERS: &[&str] = &[
        "bugging",
        "bothering",
        "annoying",
        "spamming",
        "disturbing",
        "interrupting",
        "pestering",
        "distracting",
        "pinging",
        "nagging",
    ];
    let plain: Vec<String> = request.split(' ').map(phrase::plain).collect();
    let at = plain
        .windows(3)
        .position(|three| three[0] == "stop" && BOTHERS.contains(&three[1].as_str()) && three[2] == "me")?;
    let (before, rest) = (plain[..at].join(" "), &plain[at + 3..]);
    let order = match rest {
        [] => "turn on do not disturb".into(),
        [with, things @ ..] if with == "with" && !things.is_empty() => format!("no more {}", things.join(" ")),
        _ => return None,
    };
    Some(format!("{before} {order}").trim().into())
}

/// "The other desktop where the recipe was" is the other desktop. Only for going there:
/// what to close or move has to be the right one.
fn where_it_was(request: &str) -> Option<String> {
    const GOES: &[&str] = &["go", "switch", "jump", "take", "bring", "get", "return", "back"];
    let plain: Vec<String> = request.split(' ').map(phrase::plain).collect();
    let at = plain.iter().position(|word| word == "where")?;
    let is_place = at > 2 && ["desktop", "workspace", "window", "screen"].contains(&plain[at - 1].as_str());
    let rest = if at > 0 && plain[at - 1] == "window" { " i was in" } else { "" };
    // "The window where the video is" has to be found, and Makase cannot see into it.
    let is_over = plain[at..].iter().any(|word| ["was", "were", "had"].contains(&word.as_str()));
    (is_place && is_over && GOES.contains(&plain[0].as_str()) && !request.contains(',')).then(|| format!("{}{rest}", plain[..at].join(" ")))
}

/// "I want everything dark not white" is for a dark theme.
fn black_not_white(request: &str) -> Option<String> {
    const DARK: &[&str] = &["dark", "black"];
    const LIGHT: &[&str] = &["white", "light", "bright"];
    const ALL: &[&str] = &[
        "everything",
        "it",
        "this",
        "all",
        "screen",
        "windows",
        "background",
        "colors",
        "colours",
        "desktop",
        "computer",
    ];
    let plain: Vec<String> = request
        .split(' ')
        .map(phrase::plain)
        .filter(|word| !["please", "pls", "and"].contains(&word.as_str()))
        .collect();
    let [before @ .., how, not, other] = &plain[..] else { return None };
    let (how, other) = (how.as_str(), other.as_str());
    let is_all = before.len() < 7 && before.iter().any(|word| ALL.contains(&word.as_str()));
    match (
        is_all && not == "not",
        DARK.contains(&how) && LIGHT.contains(&other),
        LIGHT.contains(&how) && DARK.contains(&other),
    ) {
        (true, true, _) => Some("dark theme".into()),
        (true, _, true) => Some("light theme".into()),
        _ => None,
    }
}

/// What a request is for that names it by what somebody did or is about to do: the
/// clipboard for "I copied something earlier and need it back", and the editor for
/// "somewhere to jot down a phone number".
fn by_what_is_done(phrases: &[Phrase], request: &str, here: &Here) -> Option<Reading> {
    const AGAIN: &[&str] = &[
        "back", "again", "where", "wheres", "show", "find", "need", "want", "see", "get", "lost", "what", "paste", "gone",
    ];
    const FILES: &[&str] = &[
        "file", "files", "folder", "usb", "drive", "disk", "stick", "into", "if", "when", "dont", "not", "never", "delete", "clear", "remove", "send",
    ];
    const WRITES: &[&str] = &["write", "type", "jot", "note", "scribble", "scrawl"];
    const NOTES: &[&str] = &["jot", "note", "scribble", "scrawl"];
    const OTHER: &[&str] = &[
        "email", "mail", "message", "letter", "password", "command", "commands", "address", "url", "search", "remind", "if", "when", "dont", "not", "code", "answer", "reply",
        "chat", "in", "at",
    ];
    let plain: Vec<String> = request
        .split(' ')
        .map(|word| phrase::plain(close_edge(open_edge(word))))
        .filter(|word| !word.is_empty())
        .collect();
    let has = |list: &[&str]| plain.iter().any(|word| list.contains(&word.as_str()));
    let follows = |runs: &[&[&str]]| runs.iter().find_map(|run| plain.windows(run.len()).position(|some| some == *run).map(|at| at + run.len()));
    if plain.len() > 14 || request.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    // "How do I see what I copied" is answered with the key.
    let asks_how = plain.starts_with(&["how".into(), "do".into(), "i".into()]);
    if !asks_how && plain.iter().any(|word| word == "copied") && has(&["i", "ive", "id"]) && has(AGAIN) && !has(FILES) {
        return plainly(phrases, "show the clipboard history", here).map(guessed);
    }
    // "This thing went to sleep again, stop it from doing that".
    if let [told, order] = &parts(request)[..] {
        let words: Vec<String> = told.split(' ').map(phrase::plain).collect();
        let is = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
        let order = order.split(' ').map(phrase::plain).collect::<Vec<_>>().join(" ");
        let stops = [
            "stop it",
            "stop that",
            "stop this",
            "stop it from doing that",
            "stop it doing that",
            "stop doing that",
            "make it stop",
            "make it stop doing that",
        ];
        let sleeps =
            is(&["sleep", "asleep", "black", "dark", "locks", "locking", "locked"]) && is(&["went", "goes", "going", "keeps", "fell", "falls", "turns", "locks", "locked"]);
        if sleeps && is(&["it", "thing", "screen", "computer", "laptop", "display", "monitor", "pc"]) && stops.contains(&order.trim_end_matches(" please")) {
            return plainly(phrases, "keep the screen awake", here).map(guessed);
        }
    }
    const PLACES: &[&[&str]] = &[
        &["somewhere", "to"],
        &["somewhere", "i", "can"],
        &["someplace", "to"],
        &["place", "to"],
        &["something", "to"],
        &["where", "can", "i"],
        &["where", "do", "i"],
        &["where", "could", "i"],
    ];
    const WISHES: &[&[&str]] = &[&["need", "to"], &["want", "to"], &["have", "to"], &["like", "to"], &["let", "me"], &["gotta"], &["wanna"]];
    let is_next = |at: usize, list: &[&str]| {
        plain[at..]
            .iter()
            .find(|word| !["quickly", "just"].contains(&word.as_str()))
            .is_some_and(|word| list.contains(&word.as_str()))
    };
    let writes = follows(PLACES).is_some_and(|at| is_next(at, WRITES)) || follows(WISHES).is_some_and(|at| is_next(at, NOTES));
    let is_other =
        plain.iter().enumerate().any(|(at, word)| at + 1 < plain.len() && OTHER.contains(&word.as_str())) || plain.last().is_some_and(|last| OTHER[..17].contains(&last.as_str()));
    (writes && !is_other).then(|| plainly(phrases, "open the text editor", here)).flatten().map(guessed)
}

/// What is left of a request that no rule reads as it stands: its words in
/// another order, or one order beside something that only tells. The plan is a
/// guess, so the box says that it is not sure and waits for a second Enter.
fn loosely(phrases: &[Phrase], request: &str, here: &Here) -> Option<Reading> {
    // A question is no order, and these have a word that says when.
    let plain: Vec<String> = request.split(' ').map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    const ASKS: &[&str] = &[
        "what", "whats", "which", "who", "whos", "where", "wheres", "when", "why", "how", "is", "are", "am", "was", "has", "does", "did", "do", "should",
    ];
    let asks = |first: &String| ASKS.contains(&first.as_str()) && !plain.join(" ").starts_with("do not disturb");
    if let Some(reading) = turned_round(phrases, request, here) {
        return Some(reading);
    }
    if plain.first().is_some_and(asks) {
        return None;
    }
    let found = in_other_words(phrases, request, here)
        .filter(may_be_guessed)
        .or_else(|| beside_a_remark(phrases, request, &parts(request), here))
        .or_else(|| before_a_remark(phrases, request, here))
        .or_else(|| forbids_one(phrases, &parts(request), here))
        .or_else(|| at_the_end_of_the_day(phrases, &parts(request), here))
        .or_else(|| opened_again(phrases, &parts(request), here))
        .or_else(|| with_the_verb_last(phrases, request, here))
        .or_else(|| part_by_part(phrases, &parts(request), here))
        .or_else(|| list_beside_a_remark(phrases, &parts(request), here));
    let found = found.filter(|reading| !reads_too_much(&plain, reading));
    // "The text in the terminal is tiny, make it bigger" without the place.
    found.or_else(|| {
        let short = without_place(request)?;
        let read = match several(phrases, &parts(&short), here) {
            Read::No => part_read(phrases, &short, here),
            Read::One(reading) => Some(reading),
            _ => None,
        };
        let found = read.or_else(|| beside_a_remark(phrases, &short, &parts(&short), here))?;
        // A window goes to the place that is named, and that is more than a remark.
        let moves = |card: &cards::Card| ["window.", "app.", "ws.", "open.", "focus."].iter().any(|of| card.id.starts_with(of));
        (!found.card.is_none_or(moves) && may_be_guessed(&found)).then(|| guessed(found))
    })
}

/// One order that stands behind what it is about, or behind a question: "the sound
/// settings i need", "where are my photos, show me the pictures folder", "not this
/// song, the one before".
fn turned_round(phrases: &[Phrase], request: &str, here: &Here) -> Option<Reading> {
    const LAST: &[(&str, &str)] = &[
        (" where can i open", "show me the"),
        (" where can i find", "open"),
        (" where can i see", "open"),
        (" i want to know", "tell me"),
        (" i want to see", "show me"),
        (" i want to open", "open"),
        (" i need", "i need"),
        (" i want", "i want"),
    ];
    const FIRST: &[(&str, &str)] = &[("i only want ", "i want"), ("i only need ", "i need"), ("i just want ", "i want")];
    let parts = parts(request);
    let plain = |part: &String| part.split(' ').map(phrase::plain).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    let all: Vec<String> = parts.iter().map(plain).collect();
    let order = |text: &str| {
        let found = plainly(phrases, text, here).or_else(|| reworded(phrases, text, here, &mut None).map(|(reading, _)| reading));
        found
            .filter(|reading| !reading.card.is_some_and(has_text) && !reading.actions.is_empty() && may_be_guessed(reading))
            .map(guessed)
    };
    match &all[..] {
        // "No, not this one, skip".
        [no @ .., then] if !no.is_empty() && is_skipped(&no.join(" "), then) => order("next song"),
        [part] => {
            let last = LAST.iter().find_map(|(end, verb)| part.strip_suffix(end).map(|thing| format!("{verb} {thing}")));
            let first = || FIRST.iter().find_map(|(start, verb)| part.strip_prefix(start).map(|thing| format!("{verb} {thing}")));
            let text = last.or_else(first)?;
            order(&text).or_else(|| in_other_words(phrases, &text, here).filter(may_be_guessed))
        }
        [first, then] => {
            let words: Vec<&str> = first.split(' ').collect();
            let is_song = words.iter().any(|word| ["song", "track"].contains(word));
            let dislikes = first.starts_with("not this") || first.contains("dont like") || first.contains("hate");
            let has = |list: &[&str]| then.split(' ').any(|word| list.contains(&word));
            if is_song && (dislikes || first.contains("before")) {
                if has(&["before", "previous", "back", "again"]) {
                    return order("previous song");
                }
                if dislikes && has(&["next", "other", "another", "skip", "over", "different"]) {
                    return order("next song");
                }
            }
            // The order says what the question is after.
            let asks = ["where", "wheres"].contains(&words[0]);
            if asks && then.split(' ').next().is_some_and(starts_an_order) && !points(then) {
                return order(then);
            }
            None
        }
        _ => None,
    }
}

/// True for "no not this one" and "nah don't like it" with "skip" or "next one" behind.
fn is_skipped(no: &str, then: &str) -> bool {
    let no: Vec<&str> = no.split(' ').skip_while(|word| ["no", "nah", "nope", "ugh", "i", "ew", "oh"].contains(word)).collect();
    let then: Vec<&str> = then.split(' ').filter(|word| !["please", "pls", "the", "to", "just"].contains(word)).collect();
    let is_no = matches!(
        no[..],
        ["not" | "hate", "this" | "that", "1" | "one"] | ["dont", "like", "this" | "that" | "it"] | ["dont", "like", "this" | "that", "1" | "one"]
    );
    is_no && matches!(then[..], ["skip"] | ["skip", "it" | "this" | "that"] | ["next"] | ["next", "1" | "one"])
}

/// What a guess may do. Nothing is closed or ended by one.
fn may_be_guessed(reading: &Reading) -> bool {
    const ENDS: &[&str] = &["close.", "window.close", "window.kill", "shutdown", "restart", "logout"];
    reading.card.is_none_or(|card| !card.effect.is_risky() && !ENDS.iter().any(|end| card.id.starts_with(end)))
}

fn guessed(reading: Reading) -> Reading {
    Reading {
        evidence: Evidence::Guess,
        ..reading
    }
}

/// One order in words that somebody writes who is new to the language: "make more
/// low the volume", "put the music in pause", "the bar hide it please".
fn in_other_words(phrases: &[Phrase], request: &str, here: &Here) -> Option<Reading> {
    let words: Vec<&str> = request.split(' ').map(|word| close_edge(open_edge(word))).filter(|word| !word.is_empty()).collect();
    let words: Vec<&str> = bare(&words)[0].words.to_vec();
    let words: Vec<String> = words.iter().map(|word| phrase::plain(word)).collect();
    let long = written_out(&words.join(" ")).unwrap_or_else(|| words.join(" "));
    let long: Vec<&str> = long.split(' ').collect();
    let usual = in_usual_words(&long);
    let usual: Option<Vec<&str>> = usual.as_ref().map(|usual| usual.split(' ').collect());
    for words in usual.iter().chain([&long]) {
        let text = words.join(" ");
        if words != &long {
            let found = plainly(phrases, &text, here).or_else(|| reworded(phrases, &text, here, &mut None).map(|(reading, _)| reading));
            if let Some(reading) = found.filter(|reading| !reading.card.is_some_and(has_text)) {
                return Some(guessed(reading));
            }
        }
        // "Output to headphones and volume 30" is two orders.
        let is_list = words.iter().any(|word| ["and", "then"].contains(word)) && parts(request).len() > 1;
        if let Some(reading) = in_any_order(phrases, words, here).filter(|_| !is_list) {
            return Some(reading);
        }
    }
    before_a_purpose(phrases, &long, here).or_else(|| in_a_kind_of_window(phrases, &long, here))
}

/// "Put my plugin window on the other screen" is about this window, if the word
/// before it is no app and does not say which one.
fn in_a_kind_of_window(phrases: &[Phrase], words: &[&str], here: &Here) -> Option<Reading> {
    const WHICH: &[&str] = &[
        "other",
        "next",
        "last",
        "previous",
        "left",
        "right",
        "top",
        "bottom",
        "upper",
        "lower",
        "middle",
        "first",
        "second",
        "third",
        "new",
        "private",
        "incognito",
        "floating",
        "minimized",
        "hidden",
        "browser",
        "terminal",
        "editor",
        "files",
        "settings",
        "music",
        "mail",
        "email",
        "chat",
        "whole",
        "entire",
        "active",
        "current",
        "focused",
        "closed",
        "biggest",
        "smallest",
        "1",
        "2",
        "3",
        "every",
        "single",
        "open",
        "lost",
        "same",
        "old",
    ];
    let is_kind = |three: &[&str]| ["my", "the", "this", "that"].contains(&three[0]) && ["window", "app"].contains(&three[2]) && !WHICH.contains(&three[1]);
    let at = words.windows(3).position(is_kind)?;
    let kind = words[at + 1];
    if apps::is_known(kind) || !here.apps.named(&[kind]).is_empty() || !cover::names_nothing(kind) || starts_an_order(kind) {
        return None;
    }
    let text = [&words[..at], &["this"], &words[at + 2..]].concat().join(" ");
    let found = plainly(phrases, &text, here).or_else(|| reworded(phrases, &text, here, &mut None).map(|(reading, _)| reading));
    found
        .filter(|reading| reading.card.is_some_and(|card| card.id.starts_with("window.") || card.id.starts_with("shot.")))
        .map(guessed)
}

/// "Hide the top bar for the demo" without what it is for. "Turn off notifications
/// for Slack" says which ones, so nothing that is here may be in the end of it.
fn before_a_purpose(phrases: &[Phrase], words: &[&str], here: &Here) -> Option<Reading> {
    const WHOSE: &[&str] = &["the", "a", "an", "my", "our", "his", "her", "him", "them", "us"];
    const HERE: &[&str] = &[
        "app",
        "apps",
        "window",
        "windows",
        "screen",
        "monitor",
        "display",
        "workspace",
        "sound",
        "music",
        "browser",
        "terminal",
        "keyboard",
        "mouse",
        "touchpad",
        "editor",
        "minute",
        "minutes",
        "hour",
        "hours",
        "while",
        "moment",
        "second",
        "seconds",
        "day",
        "week",
        "bit",
        "only",
        "all",
        "every",
        "left",
        "right",
        "other",
        "calls",
        "messages",
    ];
    let is_why = |at: &usize| {
        let (why, tail) = (words[*at], &words[at + 1..]);
        let is_for = why == "for" && WHOSE.contains(&tail[0]) || why == "so" && ["i", "we", "he", "she", "they", "you"].contains(&tail[0]);
        // Impress is a "presentation" as well, and nobody means it here.
        const EVENTS: &[&str] = &[
            "presentation",
            "meeting",
            "call",
            "demo",
            "film",
            "movie",
            "game",
            "video",
            "recording",
            "photo",
            "lesson",
            "class",
        ];
        let is_named = |word: &str| !EVENTS.contains(&word) && (HERE.contains(&word) || apps::is_known(word));
        is_for
            && tail.len() < 9
            && !tail
                .iter()
                .any(|word| is_named(word) || WHEN.contains(word) || word.starts_with(|c: char| c.is_ascii_digit()))
    };
    let at = (2..words.len().saturating_sub(1)).find(is_why)?;
    let order = words[..at].join(" ");
    let found = match held(phrases, &order, here, Kind::Say) {
        Read::One(reading) => Some(reading),
        _ => reworded(phrases, &order, here, &mut None).map(|(reading, _)| reading),
    };
    found.filter(|reading| !reading.card.is_some_and(has_text) && !reading.actions.is_empty()).map(guessed)
}

/// "The calculator bring up" and "this window close", in the order of words of
/// somebody who learns the language.
fn with_the_verb_last(phrases: &[Phrase], request: &str, here: &Here) -> Option<Reading> {
    const VERBS: &[&[&str]] = &[
        &["open"],
        &["close"],
        &["show"],
        &["show", "me"],
        &["start"],
        &["launch"],
        &["begin"],
        &["play"],
        &["lock"],
        &["mute"],
        &["hide"],
        &["remove"],
        &["clear"],
        &["pause"],
        &["stop"],
        &["change"],
        &["skip"],
        &["restart"],
        &["minimize"],
        &["maximize"],
        &["bring", "up"],
        &["bring", "back"],
        &["take", "away"],
    ];
    // With one of these in front it tells or asks something.
    const TELLS: &[&str] = &[
        "i", "im", "you", "it", "its", "he", "she", "we", "they", "there", "how", "what", "when", "if", "to", "no", "not", "dont", "keep", "leave", "want", "on", "go",
    ];
    let words: Vec<&str> = request.split(' ').map(|word| close_edge(open_edge(word))).filter(|word| !word.is_empty()).collect();
    let words: Vec<String> = bare(&words)[0].words.iter().map(|word| phrase::plain(word)).collect();
    let long = written_out(&words.join(" ")).unwrap_or_else(|| words.join(" "));
    let words: Vec<&str> = long.split(' ').collect();
    let verb = VERBS
        .iter()
        .filter(|verb| words.len() > verb.len() && words.ends_with(verb))
        .max_by_key(|verb| verb.len())?;
    let thing = &words[..words.len() - verb.len()];
    let is_state = |word: &&str| ["is", "are", "was", "will", "wont", "cant", "doesnt", "didnt", "dont", "not", "never", "to", "should", "has"].contains(word);
    // Of one word only an app is clear: "Spotify close".
    if thing.len() == 1 && !apps::is_known(thing[0]) {
        return None;
    }
    if thing.len() > 8 || TELLS.contains(&thing[0]) || starts_an_order(thing[0]) || thing.iter().any(is_state) {
        return None;
    }
    let said = match verb {
        ["begin"] => "start",
        ["take", "away"] => "remove",
        _ => &verb.join(" "),
    };
    let text = format!("{said} {}", thing.join(" "));
    let found = plainly(phrases, &text, here).or_else(|| reworded(phrases, &text, here, &mut None).map(|(reading, _)| reading));
    found.filter(|reading| !reading.card.is_some_and(has_text) && !reading.actions.is_empty()).map(guessed)
}

/// "That's me done for today, turn it off" is about the computer.
fn at_the_end_of_the_day(phrases: &[Phrase], parts: &[String], here: &Here) -> Option<Reading> {
    const OFF: &[&str] = &[
        "turn it off",
        "turn it all off",
        "turn everything off",
        "turn off everything",
        "everything off",
        "all off",
        "switch it off",
        "switch it all off",
        "power it off",
        "power it down",
        "shut it down",
        "shut it off",
        "shut it all down",
        "shut everything down",
        "turn off",
        "shut it",
        "turn this off",
        "turn this thing off",
        "shut this down",
        "shut this thing down",
    ];
    const DONE: &[&str] = &[
        "done for today",
        "done for tonight",
        "done for the day",
        "done for now",
        "done for the night",
        "finished for today",
        "finished for tonight",
        "finished for the day",
        "see you tomorrow",
        "see you monday",
        "until tomorrow",
        "off to bed",
        "going to bed",
        "going to sleep",
        "going home",
        "off home",
        "time for bed",
        "bed time",
        "bedtime",
        "home time",
        "end of shift",
        "end of the day",
        "shift over",
        "shift is over",
        "enough for today",
        "enough for tonight",
        "call it a day",
        "calling it a day",
        "calling it a night",
        "night",
        "good night",
        "goodnight",
        "night night",
        "clocking off",
        "work is done",
        "work is over",
    ];
    let text = |part: &String| {
        let words: Vec<&str> = part.split(' ').collect();
        let (start, end) = without_courtesy(&words, BEHIND);
        words[start..end].iter().map(|word| phrase::plain(word)).collect::<Vec<_>>().join(" ")
    };
    let ends = |part: &String| {
        let line = part.split(' ').map(phrase::plain).collect::<Vec<_>>().join(" ");
        DONE.iter().any(|done| line == *done || done.contains(' ') && line.ends_with(done))
    };
    let (orders, rest): (Vec<&String>, Vec<&String>) = parts.iter().partition(|part| OFF.contains(&text(part).as_str()));
    let fits = orders.len() == 1 && !rest.is_empty() && rest.iter().any(|part| ends(part)) && rest.iter().all(|part| ends(part) || is_remark(part) && cover::names_nothing(part));
    fits.then(|| plainly(phrases, "shut down the computer", here)).flatten().map(guessed)
}

/// "I closed the browser by mistake, can you get it back" opens it again.
fn opened_again(phrases: &[Phrase], parts: &[String], here: &Here) -> Option<Reading> {
    const BACK: &[&str] = &[
        "get it back",
        "bring it back",
        "open it again",
        "open it",
        "reopen it",
        "i want it back",
        "i need it back",
        "can i have it back",
        "can i get it back",
        "put it back",
        "undo that",
        "restore it",
    ];
    const BY_MISTAKE: &[&str] = &[" by mistake", " by accident", " accidentally", " again", " just now"];
    let plain = |part: &String| {
        let words: Vec<&str> = part.split(' ').collect();
        let (start, end) = without_courtesy(&words, BEHIND);
        words[start..end].iter().map(|word| phrase::plain(word)).collect::<Vec<_>>().join(" ")
    };
    // "The browser isn't opening, open it again".
    const WENT: &[&str] = &[
        " isnt opening",
        " is not opening",
        " wont open",
        " didnt open",
        " closed itself",
        " just closed",
        " closed by itself",
        " quit",
        " is gone",
        " disappeared",
    ];
    if let [told, order] = parts {
        let told = plain(told);
        let gone = WENT.iter().find_map(|end| told.strip_suffix(end)).filter(|_| BACK.contains(&plain(order).as_str()));
        if let Some(found) = gone.and_then(|what| plainly(phrases, &format!("open {what}"), here)) {
            return found.card.is_some_and(is_an_opening).then(|| guessed(found));
        }
    }
    let (told, order) = match parts {
        [told, order] => (plain(told), Some(plain(order))),
        [told] => (plain(told), None),
        _ => return None,
    };
    let what = ["i closed ", "i just closed ", "i accidentally closed ", "ive closed "]
        .iter()
        .find_map(|start| told.strip_prefix(start))?;
    let slip = BY_MISTAKE.iter().find_map(|end| what.strip_suffix(end));
    if order.as_ref().is_some_and(|order| !BACK.contains(&order.as_str())) || order.is_none() && slip.is_none() {
        return None;
    }
    let found = plainly(phrases, &format!("open {}", slip.unwrap_or(what)), here)?;
    found.card.is_some_and(is_an_opening).then(|| guessed(found))
}

/// A list whose parts are all orders, some of them in words that only a guess can
/// read: "the lights down on the screen and sound to 70".
fn part_by_part(phrases: &[Phrase], parts: &[String], here: &Here) -> Option<Reading> {
    if !(2..=5).contains(&parts.len()) || parts.iter().any(|part| points(part) && part.split(' ').count() > 1) {
        return None;
    }
    // "But keep the music playing" says what stays, and starts nothing.
    if parts.iter().any(|part| is_to_stay(part)) {
        return None;
    }
    let tells = |part: &String| is_short_aside(part) || is_told(&told_words(part)) && may_be_left_out(part);
    let mut all: Vec<Part> = Vec::new();
    for part in parts {
        match part_read(phrases, part, here).or_else(|| a_reminder(part)) {
            Some(reading) if !reading.card.is_some_and(has_text) && !reading.actions.is_empty() => all.push(Part {
                reading,
                kind: Kind::Say,
                said: part.split(' ').map(String::from).collect(),
            }),
            None if tells(part) => {}
            _ => return None,
        }
    }
    if all.len() < 2 || !all.iter().all(|part| may_be_guessed(&part.reading)) {
        return None;
    }
    joined(all).map(guessed)
}

/// "On a plane, turn wifi and bluetooth off": the parts of the list need each other, so
/// what only tells goes first.
fn list_beside_a_remark(phrases: &[Phrase], parts: &[String], here: &Here) -> Option<Reading> {
    let tells = |part: &String| is_short_aside(part) || is_told(&told_words(part)) && may_be_left_out(part);
    let orders: Vec<String> = parts.iter().filter(|part| !tells(part)).cloned().collect();
    if orders.len() < 2 || orders.len() == parts.len() {
        return None;
    }
    listed(phrases, &orders, here).filter(may_be_guessed).map(guessed)
}

/// "Tea break", "films on" and "recording time": two or three words beside an order
/// that name nothing here and ask for nothing.
fn is_short_aside(part: &str) -> bool {
    const ASKS: &[&str] = &[
        "no", "not", "dont", "on", "off", "up", "down", "same", "again", "more", "less", "both", "all", "only", "except", "unless", "until", "and", "with", "without", "then",
    ];
    let words = told_words(part);
    if is_back_soon(&words) {
        return true;
    }
    let is_order = |word: &String| ASKS.contains(&word.as_str()) || WHEN.contains(&word.as_str()) || starts_an_order(word);
    // "Podcast time" and "lunch break" say what somebody is about to do.
    let is_time = words.len() > 1
        && (words.last().is_some_and(|last| ["time", "break"].contains(&last.as_str())) || words.len() == 2 && ["night", "session", "party"].contains(&words[1].as_str()))
        && !["what", "the", "next", "first", "last", "a"].contains(&words[0].as_str());
    if is_time && words.len() < 4 && !words.iter().any(is_order) {
        return true;
    }
    (1..4).contains(&words.len()) && !words.iter().any(is_order) && !part.contains(|c: char| c.is_ascii_digit()) && cover::names_nothing(part) && !apps::is_known(&words[0])
}

/// A part of a list that is a reminder: "timer 5 minutes".
fn a_reminder(part: &str) -> Option<Reading> {
    remind::part(part).or_else(|| remind::part(&with_the_name_behind(part)?))
}

/// "A 25 minute focus timer" as "set a timer for 25 minute for focus".
fn with_the_name_behind(part: &str) -> Option<String> {
    const UNITS: &[&str] = &["min", "mins", "minute", "minutes", "hour", "hours"];
    const FRONT: &[&str] = &["set", "start", "a", "an", "me", "give", "make", "i", "need", "want", "run", "put", "on", "begin"];
    let all: Vec<&str> = part.split(' ').collect();
    let (start, end) = without_courtesy(&all, BEHIND);
    let words: Vec<String> = all[start..end].iter().map(|word| phrase::plain(word)).collect();
    let (last, words) = words.split_last().filter(|(last, _)| *last == "timer")?;
    let at = words.iter().position(|word| UNITS.contains(&word.as_str())).filter(|at| *at > 0)?;
    let (name, front) = (&words[at + 1..], &words[..at - 1]);
    let is_named = (1..3).contains(&name.len()) && !name.iter().any(|word| starts_an_order(word) || WHEN.contains(&word.as_str()));
    let is_number = words[at - 1].bytes().all(|byte| byte.is_ascii_digit());
    (is_named && is_number && front.iter().all(|word| FRONT.contains(&word.as_str()))).then(|| format!("set a {last} for {} {} for {}", words[at - 1], words[at], name.join(" ")))
}

/// "Pasta, 11 minutes".
pub fn a_timer(request: &str) -> Option<Reading> {
    remind::unsaid(written_out(request).as_deref().unwrap_or(request))
}

/// True for a list with the text of a reminder before its end. "Remind me in 10
/// minutes to buy milk and lock" may have the lock in the text.
/// "A 20 minute nap timer" and "a timer for the eggs" have a name, and no order in it.
fn is_a_text_before_more(reading: &Reading, parts: &[String]) -> bool {
    let is_timer = |part: &String| !part.to_lowercase().contains("remind") && part.split(' ').any(|word| phrase::plain(word) == "timer");
    let timers = parts.iter().filter(|part| is_timer(part)).count();
    let is_name = |text: &str| timers == 1 && text.split(' ').count() < 3;
    let has_text = |action: &Action| matches!(action, Action::Cmd { argv } if argv[0] == "reminder" && argv.get(2).is_some_and(|text| !is_name(text)));
    reading.actions.split_last().is_some_and(|(_, before)| before.iter().any(has_text))
}

/// The request without the words that only say where something is: "in the
/// corner", "on this new monitor", "in the terminal". `None` if there are none.
fn without_place(request: &str) -> Option<String> {
    const WHERE: &[&str] = &["on", "in", "at", "from"];
    const WHOSE: &[&str] = &["the", "my", "this", "that", "a", "all"];
    const PLACES: &[&str] = &["screen", "monitor", "display", "corner", "desktop", "computer", "laptop", "terminal", "system", "room"];
    const OTHER: &[&str] = &["other", "second", "external", "left", "right", "only", "next", "1", "2", "big", "small"];
    let words: Vec<&str> = request.split(' ').collect();
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let plain: Vec<&str> = plain.iter().map(String::as_str).collect();
    let end = |at: usize| {
        let whose = usize::from(WHOSE.contains(plain.get(at + 1)?));
        let place = (at + 1 + whose..=at + 2 + whose).find(|place| plain.get(*place).is_some_and(|word| PLACES.contains(word)))?;
        (!OTHER.contains(&plain[place - 1]) && (whose > 0 || plain[place] == "terminal")).then_some(place)
    };
    let (at, end) = (1..words.len())
        .filter(|at| WHERE.contains(&plain[*at]) && !["turn", "switch"].contains(&plain[at - 1]))
        .find_map(|at| Some((at, end(at)?)))?;
    // The mark behind the place stays: "in the terminal, make it bigger".
    let mark = &words[end][close_edge(words[end]).len()..];
    let before = format!("{}{mark}", words[..at].join(" "));
    Some([&[before.as_str()], &words[end + 1..]].concat().join(" "))
}

/// A request in the words people who grew up with English use. `None` if there is
/// nothing to change.
fn in_usual_words(words: &[&str]) -> Option<String> {
    const MORE: &[(&str, &str)] = &[
        ("big", "bigger"),
        ("large", "larger"),
        ("small", "smaller"),
        ("tiny", "smaller"),
        ("loud", "louder"),
        ("quiet", "quieter"),
        ("soft", "softer"),
        ("low", "lower"),
        ("high", "higher"),
        ("bright", "brighter"),
        ("light", "lighter"),
        ("clear", "lighter"),
        ("little", "smaller"),
        ("dark", "darker"),
        ("dim", "dimmer"),
        ("fast", "faster"),
        ("quick", "faster"),
        ("slow", "slower"),
        ("warm", "warmer"),
        ("cold", "cooler"),
        ("wide", "wider"),
        ("narrow", "narrower"),
        ("thick", "thicker"),
        ("thin", "thinner"),
        ("strong", "louder"),
    ];
    const LESS: &[(&str, &str)] = &[
        ("big", "smaller"),
        ("large", "smaller"),
        ("small", "bigger"),
        ("loud", "quieter"),
        ("quiet", "louder"),
        ("low", "higher"),
        ("high", "lower"),
        ("bright", "darker"),
        ("dark", "brighter"),
        ("fast", "slower"),
        ("slow", "faster"),
        ("wide", "narrower"),
        ("narrow", "wider"),
        ("thick", "thinner"),
        ("thin", "thicker"),
        ("strong", "quieter"),
    ];
    /// What somebody does, behind "i want" without its "to".
    const DOES: &[&str] = &["make", "see", "have", "record", "take", "hear", "listen", "change", "go", "work", "write", "put", "remove"];
    let of = |list: &[(&str, &'static str)], word: &str| list.iter().find(|(one, _)| *one == word).map(|(_, other)| *other);
    const THE: &[&str] = &["the", "my", "this", "that"];
    // What is said in several words, or in the ones of another language.
    const RUNS: &[(&str, &str)] = &[
        ("in all the screen", "full screen"),
        ("on all the screen", "full screen"),
        ("in the whole screen", "full screen"),
        ("on the whole screen", "full screen"),
        ("over the whole screen", "full screen"),
        ("in the entire screen", "full screen"),
        ("make a video of", "record"),
        ("make video of", "record"),
        ("take a video of", "record"),
        ("do a video of", "record"),
        ("block the screen", "lock the screen"),
        ("block my screen", "lock the screen"),
        ("block the computer", "lock the computer"),
        ("block my computer", "lock the computer"),
        ("block the laptop", "lock the computer"),
        ("put to sleep the computer", "put the computer to sleep"),
        ("put to sleep the laptop", "put the laptop to sleep"),
        ("dark background", "dark theme"),
        ("black background", "dark theme"),
        ("light background", "light theme"),
        ("white background", "light theme"),
        ("keep the messages away", "turn on do not disturb"),
        ("keep messages away", "turn on do not disturb"),
        ("keep the notifications away", "turn on do not disturb"),
        ("rounder corners", "round corners"),
        ("way down", "down"),
        ("way up", "up"),
        ("too small to read", "too small"),
        ("too small to see", "too small"),
        ("too tiny to read", "too small"),
        ("too tiny to see", "too small"),
        ("too dark to read", "too dark"),
        ("too dark to see", "too dark"),
        ("too quiet to hear", "too quiet"),
        ("close the notifications", "clear the notifications"),
        ("close the popups", "clear the notifications"),
        ("close all the notifications", "clear the notifications"),
        ("close all notifications", "clear the notifications"),
        ("close the notification", "clear the notifications"),
        ("close these notifications", "clear the notifications"),
        ("close my notifications", "clear the notifications"),
        ("delete the notifications", "clear the notifications"),
        ("delete all notifications", "clear the notifications"),
        ("erase the notifications", "clear the notifications"),
        ("bluetooth speaker", "bluetooth"),
        ("bluetooth speakers", "bluetooth"),
        ("bluetooth headphones", "bluetooth"),
        ("bluetooth headset", "bluetooth"),
        ("bluetooth earbuds", "bluetooth"),
        ("bluetooth mouse", "bluetooth"),
        ("bluetooth keyboard", "bluetooth"),
        ("number 1", "1"),
        ("number 2", "2"),
        ("number 3", "3"),
        ("number 4", "4"),
        ("number 5", "5"),
    ];
    let line = RUNS.iter().fold(format!(" {} ", words.join(" ")), |line, (run, usual)| {
        line.replace(&format!(" {run} "), &format!(" {usual} "))
    });
    let typed = words.join(" ");
    let mut words: Vec<&str> = line.split_whitespace().collect();
    // "Low the volume" and "quit the animations".
    const LOOKS: &[&str] = &["gaps", "borders", "animations", "blur", "shadows", "bar", "dock", "sound"];
    match &words[..] {
        ["low", the, _, ..] if THE.contains(the) => words[0] = "lower",
        ["raise" | "lower", "up" | "down", ..] => drop(words.remove(1)),
        // "Brighter it must be".
        [how @ .., "it" | "he" | "she", "must" | "should" | "has", "be"] if (1..3).contains(&how.len()) => words = [&["make", "it"], how].concat(),
        ["quit", thing @ ..] if thing.last().is_some_and(|last| LOOKS.contains(last)) => words.splice(..1, ["turn", "off"]).for_each(drop),
        [.., "with", "sound" | "audio"] if words.contains(&"record") => words.truncate(words.len() - 2),
        _ => {}
    }
    // "In workspace 3 open Firefox" has the place in front.
    if let (["in" | "on", ..], Some(at)) = (&words[..], words.iter().take(4).position(|word| *word == "workspace")) {
        let has_number = words.get(at + 1).is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()));
        if has_number && words.len() > at + 3 {
            words.rotate_left(at + 2);
            words.retain(|word| *word != "the");
        }
    }
    // "Turn off the animation when windows open" says which one.
    let moves = words.iter().any(|word| ["animation", "animations"].contains(word));
    if moves {
        words.retain(|word| !["little", "small", "tiny", "silly", "stupid", "annoying", "damn", "fancy"].contains(word));
    }
    let when = words.iter().position(|word| *word == "when").filter(|when| moves && *when > 2);
    let words = &words[..when.unwrap_or(words.len())];
    // "Reset the gaps to how they came".
    let to = words
        .iter()
        .position(|word| *word == "to")
        .filter(|to| *to > 1 && ["reset", "restore"].contains(&words[0]) && words.len() > to + 1);
    let words = &words[..to.unwrap_or(words.len())];
    // They are on as Omarchy comes.
    let words = &match words {
        ["reset" | "restore", thing @ ..] if thing.iter().any(|word| ["gaps", "borders", "animations"].contains(word)) => [&["bring", "back"], thing].concat(),
        words => words.to_vec(),
    }[..];
    let mut out: Vec<String> = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let next = words.get(at + 1).copied().unwrap_or("");
        let compared = match words[at] {
            "more" => of(MORE, next).or_else(|| MORE.iter().find(|(_, more)| *more == next).map(|(_, more)| *more)),
            "less" => of(LESS, next),
            _ => None,
        };
        if let Some(how) = compared {
            out.push(how.into());
            at += 2;
            continue;
        }
        let wants = at > 0 && ["want", "need", "like"].contains(&words[at - 1]) && ["i", "we"].contains(&words[at.saturating_sub(2)]);
        if wants && (ORDERS.contains(&words[at]) || DOES.contains(&words[at])) && !(words[at] == "light" || words[at] == "dim") {
            out.push("to".into());
        }
        // "In the left" is where people mean "on the left".
        if words[at] == "in" && (THE.contains(&next) && at + 3 == words.len() && ["left", "right", "top", "bottom"].contains(&words[at + 2])) {
            out.push("on".into());
            at += 1;
            continue;
        }
        out.push(words[at].into());
        at += 1;
    }
    let said: Vec<&str> = out.iter().map(String::as_str).collect();
    let said = match &said[..] {
        // "I want to make a video".
        ["i" | "we", "want" | "need" | "like", "to", rest @ ..] => rest,
        rest => rest,
    };
    // "Put the music in pause" and "put my microphone on mute".
    let moved = match said {
        ["put" | "set" | "leave" | "turn", thing @ .., "in" | "on" | "to" | "at", "pause" | "paused"] if !thing.is_empty() => Some(format!("pause {}", thing.join(" "))),
        ["put" | "set" | "leave" | "turn", thing @ .., "in" | "on" | "to" | "at", "mute" | "muted" | "silent" | "silence"] if !thing.is_empty() => {
            Some(format!("mute {}", thing.join(" ")))
        }
        // "Put again the last song".
        [verb, "again", thing @ ..] if thing.len() > 1 && !["turn", "switch"].contains(verb) => {
            let verb = if *verb == "put" { "play" } else { *verb };
            Some(format!("{verb} {} again", thing.join(" ")))
        }
        // "Make bigger the text".
        ["make" | "put" | "turn" | "do", how, the, thing @ ..]
            if THE.contains(the) && !thing.is_empty() && [MORE, LESS].iter().any(|list| list.iter().any(|(_, more)| more == how)) =>
        {
            Some(format!("make {the} {} {how}", thing.join(" ")))
        }
        ["put", "the" | "some" | "my", "music"] | ["put", "music"] => Some("play music".into()),
        // "Screen dark", and "make it bright again".
        [thing @ ("screen" | "display" | "sound" | "music" | "volume" | "text" | "letters"), how]
        | ["the", thing @ ("screen" | "display" | "sound" | "music" | "text" | "letters"), how] => of(MORE, how).map(|more| format!("make the {thing} {more}")),
        ["make", thing @ .., how @ ("bright" | "loud" | "quiet" | "big" | "small" | "large")]
        | ["make", thing @ .., how @ ("bright" | "loud" | "quiet" | "big" | "small" | "large"), "again"]
            if (1..4).contains(&thing.len()) =>
        {
            of(MORE, how).map(|more| format!("make {} {more}", thing.join(" ")))
        }
        _ => None,
    };
    let text = moved.unwrap_or_else(|| said.join(" "));
    (text != typed).then_some(text)
}

/// The card whose phrase has the same words in another order.
fn in_any_order(phrases: &[Phrase], words: &[&str], here: &Here) -> Option<Reading> {
    let said = Said::new(words, here);
    // Where a "not" stands says what it is for, and "the music is paused" tells.
    const NOES: &[&str] = &["dont", "not", "never", "without", "isnt", "cant", "wont", "no", "is", "are", "was", "were", "gone"];
    // "I have Firefox open" tells how it is.
    let tells = matches!(words, ["i", does, ..] if !["want", "need", "would", "like", "wish"].contains(does)) || matches!(words, ["im" | "ive", ..]);
    if tells || !words.contains(&"disturb") && words.iter().any(|word| NOES.contains(word)) {
        return None;
    }
    // One word alone says too little, and a long sentence says more than an order.
    if !(2..=6).contains(&said.telling()) || words.len() > 14 {
        return None;
    }
    let mut found: Vec<Found> = Vec::new();
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    // "Put the game down" moves it, and "another layout" asks which.
    // "This picture" is one that Makase does not know, and "a third" is no 3.
    let is_this = has(&["picture", "image", "photo"]) && has(&["this", "that"]);
    if is_this || has(&["another", "third", "quarter"]) || words[0] == "put" && has(&["up", "down"]) {
        return None;
    }
    let (is_thing, opens) = (is_a_thing(words), has(&["open", "start", "launch", "run"]));
    let names_app = words.iter().any(|word| apps::is_known(word));
    // "The volume up by 20" is no volume of 20, and "music at 8" is a time.
    let is_step = has(&["up", "down", "raise", "lower", "increase", "decrease", "reduce", "more", "less", "by", "half", "at"]);
    let fits = |card: &cards::Card| {
        let has_slot = |is: fn(&Slot) -> bool| card.slots.iter().any(|(_, slot)| is(slot));
        !(is_thing && is_of_an_app(card))
            // The 5 in "make sure I get 5" is no time.
            && !has_slot(|slot| matches!(slot, Slot::Clock))
            // Only a small word and its place tell "set a timer to 5 minutes" from
            // "set the timer to 5 minutes".
            && !has_slot(|slot| matches!(slot, Slot::Reminder))
            && (opens || !is_an_opening(card))
            // "Mute Discord" is not about the microphone.
            && (!names_app || has_slot(|slot| matches!(slot, Slot::App | Slot::Site)))
            && !(is_step && has_slot(|slot| matches!(slot, Slot::Number { .. } | Slot::Percent { .. })))
    };
    // A `may` phrase is often what is wrong: "the volume is low" asks for more.
    for phrase in phrase::with_words(phrases, &said)
        .into_iter()
        .filter(|phrase| phrase.kind == Kind::Say && fits(phrase.card))
    {
        if let Some(fit) = phrase::in_any_order(phrase, &said).filter(|fit| fit.literal > 0) {
            add(&mut found, Found::new(phrase, fit, words.len(), true));
        }
    }
    match settle(found, here) {
        Read::One(reading) => Some(guessed(reading)),
        _ => None,
    }
}

/// True for a part that may stand beside an order and asks for nothing itself. It
/// is asked only for what nothing could read.
fn may_be_left_out(part: &str) -> bool {
    // These take the order back, or say how far it goes.
    const MORE: &[&str] = &[
        "mind",
        "mean",
        "meant",
        "wrong",
        "wait",
        "kidding",
        "joking",
        "jk",
        "cancel",
        "forget",
        "nevermind",
        "nvm",
        "except",
        "unless",
        "until",
        "till",
        "only",
        "instead",
        "if",
        "when",
        "whenever",
        "or",
        "but",
        "remind",
        "same",
        "max",
        "maximum",
        "minimum",
        "half",
        "full",
    ];
    // And these say when or how long. "I have guests tonight" does not.
    const TIMES: &[&str] = &[
        "before", "after", "later", "tomorrow", "tonight", "once", "never", "every", "always", "minute", "minutes", "min", "mins", "hour", "hours", "second", "seconds", "oclock",
        "also", "too", "without",
    ];
    let words = told_words(part);
    let (Some(first), true) = (words.first(), words.len() > 1) else { return false };
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    if is_back_soon(&words) || is_about_to_start(&words) || is_a_place_to_be(&words) {
        return true;
    }
    // "Can they still hear me? Mute the mic".
    let is_about_them = |word: &String| ["they", "he", "she", "everyone", "everybody", "people", "anyone", "anybody", "someone", "somebody"].contains(&word.as_str());
    if ["can", "could", "do", "does", "will"].contains(&first.as_str()) && is_about_them(&words[1]) && words.len() < 8 && !has(MORE) && !has_an_order(&words[1..]) {
        return true;
    }
    // "It's messing with the 2.4 mic" has a number that is for nothing here.
    let is_number = |word: &String| word.starts_with(|c: char| c.is_ascii_digit());
    let counts = |pair: &[String]| is_number(&pair[1]) && ["to", "at", "by", "in", "for", "is", "be"].contains(&pair[0].as_str());
    let has_number = part.contains(|c: char| c.is_ascii_digit()) && (!is_told(&words) || words.last().is_some_and(is_number) || words.windows(2).any(counts));
    if has_number || has(MORE) || starts_an_order(first) {
        return false;
    }
    if takes_it_back(part) {
        return false;
    }
    if is_told(&words) {
        return true;
    }
    // "Order a pizza" is for somebody else, and "the neighbours one" says which.
    const DOES: &[&str] = &[
        "order",
        "send",
        "print",
        "install",
        "uninstall",
        "remove",
        "delete",
        "download",
        "upload",
        "call",
        "text",
        "email",
        "mail",
        "write",
        "read",
        "book",
        "buy",
        "find",
        "search",
        "google",
        "tell",
        "add",
        "create",
        "connect",
        "disconnect",
        "check",
        "translate",
        "copy",
        "paste",
        "type",
        "click",
        "say",
        "ask",
        "watch",
        "update",
        "upgrade",
        "share",
        "record",
        "scroll",
        "zoom",
        "rename",
        "rotate",
        "flip",
        "swap",
        "feed",
        "cook",
        "log",
        "sign",
        "sort",
        "run",
        "launch",
        "scan",
        "draw",
        "explain",
    ];
    if DOES.contains(&first.as_str()) || words.last().is_some_and(|last| ["1", "ones"].contains(&last.as_str())) {
        return false;
    }
    // "I need my glasses" wants nothing that is here.
    if matches!(words.iter().map(String::as_str).collect::<Vec<_>>()[..], ["i", "need" | "want", "my", _, ..]) && words.len() < 7 && cover::names_nothing(part) {
        return !has_an_order(&words) && !has(TIMES);
    }
    // "Like on Windows" says where somebody has seen it.
    if is_wish(&words) || first == "like" {
        return !is_wish(&words) && words.len() < 6;
    }
    // "No plug anywhere near me" tells, and "no gaps" is an order.
    let is_no = first == "no" && words.len() < 4 || ["not", "dont", "do", "and", "with", "on", "off", "up", "down"].contains(&first.as_str());
    !is_no && !has(TIMES) && !has_an_order(&words)
}

/// "Back in 5" and "I'll be back in a minute" say nothing that is to be done.
fn is_back_soon(words: &[String]) -> bool {
    let line = words.join(" ");
    let starts = [
        "back in ",
        "be back in ",
        "ill be back in ",
        "im back in ",
        "gone for ",
        "ill be gone for ",
        "right back in ",
        "be right back in ",
    ];
    words.len() < 8 && starts.iter().any(|start| line.starts_with(start))
}

/// "On the train" and "at my desk" say where somebody is. "On the left" is for a window.
fn is_a_place_to_be(words: &[String]) -> bool {
    const SIDES: &[&str] = &[
        "left",
        "right",
        "top",
        "bottom",
        "corner",
        "side",
        "middle",
        "center",
        "centre",
        "front",
        "back",
        "way",
        "end",
        "screen",
        "monitor",
        "same",
        "other",
        "next",
        "morning",
        "evening",
        "afternoon",
        "night",
        "meantime",
        "future",
        "moment",
        "weekend",
    ];
    let words: Vec<&str> = words.iter().map(String::as_str).skip_while(|word| ["im", "still", "now", "back"].contains(word)).collect();
    matches!(words[..], ["on" | "in" | "at", "the" | "a" | "my" | "an", _, ..])
        && words.len() < 6
        && !words
            .iter()
            .any(|word| SIDES.contains(word) || word.starts_with(|c: char| c.is_ascii_digit()) || starts_an_order(word))
        && cover::names_nothing(&words.join(" "))
}

/// The words of a part without the "since", "because" or "ok" in front of them.
fn told_words(part: &str) -> Vec<String> {
    const BEFORE: &[&str] = &[
        "since", "because", "cause", "as", "so", "well", "ok", "okay", "oh", "ugh", "argh", "hm", "hmm", "man", "wow", "damn", "gosh", "alright",
    ];
    let words = part.split(' ').map(phrase::plain).filter(|word| !word.is_empty());
    words.skip_while(|word| BEFORE.contains(&word.as_str())).collect()
}

/// True for a sentence about somebody or something: "they eat my screen", "my kid
/// will use this computer", "off to the gym".
fn is_told(words: &[String]) -> bool {
    const WHO: &[&str] = &[
        "i",
        "im",
        "ive",
        "we",
        "were",
        "he",
        "hes",
        "she",
        "shes",
        "they",
        "theyre",
        "it",
        "its",
        "everyone",
        "everybody",
        "someone",
        "somebody",
        "people",
        "there",
        "theres",
    ];
    const WHOSE: &[&str] = &["my", "our", "this", "that", "the", "these"];
    const DOES: &[&str] = &[
        "is", "are", "was", "had", "will", "has", "have", "wants", "needs", "takes", "gets", "makes", "hurts", "burns", "keeps", "cant", "wont", "doesnt", "just",
    ];
    const NO_DOING: &[&str] = &["nothing", "something", "anything", "everything", "evening", "morning", "string", "during", "setting"];
    if is_wish(words) {
        return false;
    }
    if is_a_place_to_be(words) {
        return true;
    }
    if words.is_empty() {
        return false;
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    // "White hurts" and "the white theme hurts".
    const COMPLAINS: &[&str] = &["hurts", "burns", "sucks", "stinks", "blinds", "helps"];
    if (2..6).contains(&words.len()) && words.last().is_some_and(|last| COMPLAINS.contains(last)) {
        return true;
    }
    // "Customer on the phone", "a student is coming in" and "loads of plugins today".
    let line = words.join(" ");
    let is_there = ["on the phone", "on the line", "at the door", "in the room", "in the house", "is here", "are here"]
        .iter()
        .any(|end| line.ends_with(end));
    let is_somebody = ["a", "an"].contains(&words[0]) && words.iter().skip(2).any(|word| ["is", "was", "has", "wants", "needs", "just"].contains(word));
    let is_much = matches!(words[..], ["loads" | "lots" | "tons" | "plenty", "of", ..]);
    if words.len() < 8 && (is_there || is_somebody || is_much) && !starts_an_order(words[0]) {
        return true;
    }
    // "No sound again" says what went wrong once more.
    if let ["no", _, "again"] | ["no", _, _, "again"] = words[..] {
        return true;
    }
    // "Just sat down".
    const DID: &[&str] = &["sat", "got", "woke", "came", "finished", "arrived", "started", "moved", "switched", "bought"];
    if let ["just" | "finally", did, ..] = words[..] {
        return DID.contains(&did);
    }
    // "Recording vocals" and "done with it". In "turning off" the word is an order.
    const WAYS: &[&str] = &["on", "off", "up", "down", "mode", "again", "window", "app", "theme"];
    if let [first, next, ..] = words[..] {
        let is_doing = first.len() > 5 && first.ends_with("ing") && !NO_DOING.contains(&first) && courtesy::verb_of(first, ORDERS).is_none();
        if is_doing && words.len() < 4 && !WAYS.contains(&next) || ["done", "finished"].contains(&first) && ["with", "for"].contains(&next) {
            return true;
        }
    }
    let [first, next, _, ..] = words[..] else { return false };
    // "You can't see anything on the projector".
    if first == "you" && ["cant", "cannot", "barely", "hardly", "never"].contains(&next) || first == "you" && next == "can" && ["barely", "hardly"].contains(&words[2]) {
        return true;
    }
    // "This old laptop chokes on them". In "the gaps wider" nothing happens.
    let does = |at: usize, word: &str| DOES.contains(&word) || at > 0 && first != "the" && word.len() > 3 && (word.ends_with('s') || word.ends_with("ed"));
    let tells = || WHOSE.contains(&first) && words.iter().skip(1).take(4).enumerate().any(|(at, word)| does(at, word));
    let is_so = words.windows(2).any(|two| ["is", "are"].contains(&two[0]) && ["too", "so"].contains(&two[1]));
    // "Compiling the kernel tonight", "never use it anyway" and "off to the gym".
    let is_doing = first.len() > 5 && first.ends_with("ing") && !NO_DOING.contains(&first) && courtesy::verb_of(first, ORDERS).is_none();
    // "Back to normal" asks for something.
    let is_so = is_so || ["too", "so", "such", "many"].contains(&first);
    let goes = ["off", "out"].contains(&first) && ["to", "at", "for"].contains(&next) || first == "back" && ["at", "from"].contains(&next);
    let is_never = first == "never" && words.iter().any(|word| ["it", "them", "that"].contains(word));
    WHO.contains(&first) || tells() || is_so || is_doing || goes || is_never
}

/// True for what somebody wants to have: "I want it on the left", "it needs to
/// come back", "so this is below". "I want every pixel" and "I want to focus"
/// only say why.
fn is_wish(words: &[String]) -> bool {
    const WISHES: &[&str] = &["want", "need", "needs", "like", "love", "wish", "said", "should", "must", "prefer"];
    const SIDES: &[&str] = &["below", "above", "underneath", "beside", "stacked"];
    let (Some(says), Some(last)) = (words.get(1), words.last()) else { return false };
    let is_why = words.get(2).is_some_and(|what| what == "every") || says_what_for(&words.join(" "));
    SIDES.contains(&last.as_str()) || WISHES.contains(&says.as_str()) && !is_why
}

/// What a phrase makes of it. A dark theme that is there already is one.
fn plainly(phrases: &[Phrase], text: &str, here: &Here) -> Option<Reading> {
    match one(phrases, text, here) {
        Read::One(reading) => Some(reading),
        Read::Out(why) if why.ends_with("already.") => stays(phrases, text, here),
        _ => None,
    }
}

/// One part of a request with whatever reads it. Its evidence is what was found.
fn part_read(phrases: &[Phrase], part: &str, here: &Here) -> Option<Reading> {
    let found = plainly(phrases, part, here).or_else(|| reworded(phrases, part, here, &mut None).map(|(reading, _)| reading));
    let found = found.or_else(|| match look(part, here) {
        Read::One(reading) => Some(reading),
        _ => None,
    });
    found.or_else(|| in_other_words(phrases, part, here))
}

/// "Kill the gaps, I want every pixel" and "ok standup time, unmute my mic": one
/// part is an order, and the others tell something in whatever words.
fn beside_a_remark(phrases: &[Phrase], request: &str, parts: &[String], here: &Here) -> Option<Reading> {
    if !(2..=5).contains(&parts.len()) {
        return None;
    }
    // "Wi-Fi goes off all the time, stop it" wants it to stay on.
    if parts.last().is_some_and(|order| order.to_lowercase().starts_with("stop ") && points(order)) && parts[..parts.len() - 1].iter().any(|part| goes_off(part)) {
        return None;
    }
    // "The gaps are gone, bring them back" and "the bar bothers me, hide it".
    if let Some((order, remarks)) = parts.split_last().filter(|(order, _)| points(order) || wants_another(order)) {
        let is_order = |part: &String| part.split(' ').next().is_some_and(starts_an_order) || held(phrases, part, here, Kind::Say) != Read::No;
        // "The bar bothers me, hide it" with the bar in the place of "it".
        let named = |remark: &String| {
            let thing = cover::only_thing(remark)?;
            let full = if wants_another(order) {
                format!("change the {thing}")
            } else {
                with_named(order, &thing)?
            };
            let found = plainly(phrases, &full, here).or_else(|| reworded(phrases, &full, here, &mut None).map(|(reading, _)| reading));
            // "No wifi here, so turn it off".
            let has_none = |words: &[String]| words.len() < 6 && words.first().is_some_and(|first| first == "no");
            found.filter(|_| is_told(&told_words(remark)) || has_none(&told_words(remark)))
        };
        let about = |remark: &String| repeated(phrases, remark, order, here).or_else(|| named(remark));
        if let Some(reading) = remarks.iter().rev().find_map(about).filter(|_| !remarks.iter().any(is_order)) {
            return Some(guessed(reading));
        }
    }
    // "I want to focus" beside an order is why, even where it would do alone.
    let is_why = |part: &str| says_what_for(part) && may_be_left_out(part);
    let read = |(at, part): (usize, &String)| Some((at, part_read(phrases, part, here)?));
    let mut orders: Vec<(usize, Reading)> = parts.iter().enumerate().filter_map(read).collect();
    if orders.iter().any(|(at, _)| !is_why(&parts[*at])) {
        orders.retain(|(at, _)| !is_why(&parts[*at]));
    }
    // "Just sat down, bluetooth on and open Spotify" is a list beside a remark.
    if orders.len() > 1 && orders.len() < parts.len() && orders.iter().all(|(_, reading)| reading.evidence != Evidence::Guess) {
        let is_order = |at: usize| orders.iter().any(|(other, _)| *other == at);
        let (all, rest): (Vec<usize>, Vec<usize>) = (0..parts.len()).partition(|at| is_order(*at));
        if rest
            .iter()
            .all(|at| is_short_aside(&parts[*at]) || is_told(&told_words(&parts[*at])) && may_be_left_out(&parts[*at]))
        {
            let all: Vec<String> = all.iter().map(|at| parts[*at].clone()).collect();
            let cards: Vec<&cards::Card> = orders.iter().filter_map(|(_, reading)| reading.card).collect();
            let rest: Vec<&String> = rest.iter().map(|at| &parts[*at]).collect();
            if let Some(reading) = listed(phrases, &all, here) {
                let is_clear = cards.len() == orders.len() && only_tells_why(&rest, &cards);
                return Some(if is_clear { reading } else { guessed(reading) });
            }
        }
    }
    let thing = |reading: &Reading| reading.card.and_then(|card| card.things.first());
    // "Output to headphones, volume 30" is two orders.
    let is_name = |value: &cards::Value| value.id.parse::<f64>().is_err();
    let (order, reading) = match &orders[..] {
        [(at, reading)] => (*at, reading.clone()),
        [(_, one), (at, other)] if one.card == other.card && one.actions == other.actions => (*at, other.clone()),
        // "Something lighter, maybe Catppuccin Latte" ends in the name of one.
        [(_, one), (at, other)] if thing(one) == thing(other) && one.values.is_empty() && other.values.iter().any(is_name) => (*at, other.clone()),
        _ => return None,
    };
    let card = reading.card?;
    // Free text and a name alone would take words that are for something else.
    let has_tabs = |part: &str| part.split(' ').any(|word| ["tab", "tabs"].contains(&phrase::plain(word).as_str()));
    let of_others = |(at, part): (usize, &String)| at == order || !has_tabs(part) && cover::names_nothing(&without_windows(part));
    // "I copy from one window to the other, put them side by side" names them.
    let has_windows = |(at, part): (usize, &String)| at != order && part.split(' ').any(|word| ["windows", "window"].contains(&phrase::plain(word).as_str()));
    let is_here = || points_here(&parts[order]) || card.id == "window.beside" && parts.iter().enumerate().any(has_windows);
    let is_this_window = || card.things.first() == Some(&"window") && is_here() && parts.iter().enumerate().all(of_others);
    if has_text(card)
        || reading.actions.is_empty()
        || points(&parts[order])
            && !is_this_window()
            && !(parts[order].split(' ').count() > 3 && cover::thing_of(&parts[order], card).is_some())
            && !is_known_alone(
                phrases,
                &parts[order],
                here,
                parts.iter().enumerate().all(|(at, part)| at == order || cover::names_nothing(&without_shows(part))),
            )
    {
        return None;
    }
    let plain = |part: &String| told_words(part);
    const US: &[&str] = &["i", "im", "me", "my", "we", "us", "he", "she", "they"];
    let is_about_us = |part: &String| plain(part).iter().any(|word| US.contains(&word.as_str()));
    // "Mute the sound and order a pizza" has two orders.
    let small = request.split(' ').map(|word| close_edge(word).to_lowercase()).collect::<Vec<_>>().join(" ");
    let small = format!(" {small} ");
    let is_joined = |part: &String| {
        let (part, order) = (part.to_lowercase(), parts[order].to_lowercase());
        [format!(" and {part} "), format!(" then {part} "), format!(" {part} and {order} ")]
            .iter()
            .any(|both| small.contains(both))
    };
    let is_beside = |part: &String| {
        may_be_left_out(part) && (!is_joined(part) || is_told(&plain(part))) && (is_about_us(part) || is_told(&plain(part)) || cover::names_nothing(part))
            || is_short_aside(part) && !is_joined(part) && (!part.contains(' ') || may_be_left_out(part))
    };
    let others: Vec<&String> = parts
        .iter()
        .enumerate()
        .filter(|(at, _)| *at != order && !orders.iter().any(|(other, _)| other == at))
        .map(|(_, part)| part)
        .collect();
    // In "I want to write something down, lock the screen" the two do not go
    // together. Only an opening is for what is said before it.
    let is_aim = |(at, part): (usize, &String)| at < order && says_what_for(part) && !is_an_opening(card);
    let is_beside = |part: &String| is_beside(part) || !is_joined(part) && is_what_for(part);
    if !others.iter().all(|part| is_beside(part)) || parts.iter().enumerate().any(is_aim) {
        return None;
    }
    // An order that is clear alone stays clear beside what names nothing of the desktop.
    // And "this" is the window in use.
    let is_window = card.id.starts_with("window.") && matches!(one(phrases, &parts[order], here), Read::One(_));
    let is_clear = is_window || matches!(held(phrases, &parts[order], here, Kind::Say), Read::One(_)) || reading.evidence == Evidence::Whole;
    let says_why = |part: &&String| cover::names_nothing(&without_shows(part)) && !part.contains(|c: char| c.is_ascii_digit());
    // "A student is coming in, lock the screen" has a mark between why and the order.
    let marked = request.split([',', '.', ';', '!', '?']).filter(|part| part.contains(char::is_alphanumeric)).count() == parts.len();
    let is_told_why = |part: &&String| part.split(' ').count() > 2 && cover::names_nothing(part);
    let is_marked = marked && reading.evidence == Evidence::Whole && orders.len() == 1 && others.iter().all(is_told_why);
    let asks =
        held(phrases, &parts[order], here, Kind::Say) != Read::No || parts[order].split(' ').next().is_some_and(starts_an_order) && one(phrases, &parts[order], here) != Read::No;
    let is_reason = asks && reading.evidence != Evidence::Guess && others.len() + 1 == parts.len() && only_tells_why(&others, &[card]);
    Some(if is_reason || (is_clear && order == 0 || is_marked) && others.iter().all(says_why) {
        Reading {
            evidence: Evidence::Likely,
            ..reading
        }
    } else {
        guessed(reading)
    })
}

/// What people watch, look at and work on. In "movie time" and "kids movie" it is why
/// something is asked for.
fn without_shows(part: &str) -> String {
    const SHOWS: &[&str] = &[
        "song", "songs", "track", "music", "video", "videos", "movie", "movies", "film", "podcast", "photo", "photos", "picture", "pictures", "book", "mail", "mails", "game",
        "message", "messages", "file", "files", "chat", "call", "document", "page",
    ];
    // "I need some music" asks for it, and "I need to watch a movie" says why.
    if let [_, "need" | "want", next, ..] = part.to_lowercase().split(' ').collect::<Vec<_>>()[..] {
        if next != "to" {
            return part.into();
        }
    }
    let words = part.split(' ').filter(|word| !SHOWS.contains(&phrase::plain(close_edge(word)).as_str()));
    words.collect::<Vec<_>>().join(" ")
}

/// True for a few words that only name what an order is for: "movie time", "kids
/// movie", "tutorial video". A side, a number or a name of something here says more.
fn is_what_for(part: &str) -> bool {
    const MORE: &[&str] = &[
        "no", "not", "dont", "on", "off", "up", "down", "same", "again", "more", "less", "both", "all", "only", "except", "unless", "until", "and", "or", "with", "without",
        "then", "left", "right", "top", "bottom", "middle", "half", "full", "max", "min", "one", "1", "ones", "other", "another", "next", "last", "first", "second", "third",
        "wrong", "instead", "too", "also", "to", "in", "at", "by", "from", "like", "every", "always", "never", "bit", "little", "much", "please",
    ];
    // "Email Bob" and "keep the music" are orders, and "this is below" says how it should be.
    const DOES: &[&str] = &[
        "order",
        "send",
        "print",
        "install",
        "uninstall",
        "remove",
        "delete",
        "download",
        "upload",
        "call",
        "text",
        "email",
        "mail",
        "write",
        "read",
        "book",
        "buy",
        "find",
        "search",
        "google",
        "tell",
        "add",
        "create",
        "connect",
        "disconnect",
        "check",
        "translate",
        "copy",
        "paste",
        "type",
        "click",
        "say",
        "ask",
        "watch",
        "update",
        "share",
        "record",
        "scroll",
        "zoom",
        "rename",
        "rotate",
        "flip",
        "swap",
        "feed",
        "cook",
        "log",
        "sign",
        "sort",
        "run",
        "launch",
        "scan",
        "draw",
        "explain",
        "cancel",
        "forget",
        "keep",
        "leave",
        "stop",
        "remind",
        "wake",
        "use",
        "try",
        "mind",
        "wait",
        "order",
        "pay",
        "message",
        "ring",
        "post",
        "save",
    ];
    const SIDES: &[&str] = &["below", "above", "underneath", "beside", "behind", "stacked", "under", "there", "here"];
    let words = told_words(part);
    if words.first().is_some_and(|first| DOES.contains(&first.as_str())) || words.last().is_some_and(|last| SIDES.contains(&last.as_str())) {
        return false;
    }
    let is_more = |word: &String| MORE.contains(&word.as_str()) || WHEN.contains(&word.as_str()) || ORDERS.contains(&word.as_str()) || apps::is_known(word);
    (2..4).contains(&words.len()) && !words.iter().any(is_more) && !part.contains(|c: char| c.is_ascii_digit()) && cover::names_nothing(&without_shows(part))
}

/// "Can I have others" and "give me something else".
fn wants_another(order: &str) -> bool {
    let words: Vec<String> = order.split(' ').map(phrase::plain).collect();
    let line = words.join(" ");
    let wish = WISHES
        .iter()
        .chain(&["show me", "use", "try"])
        .filter_map(|wish| line.strip_prefix(wish))
        .min_by_key(|rest| rest.len());
    [
        "others",
        "other 1s",
        "other ones",
        "another",
        "another 1",
        "something else",
        "different ones",
        "different 1s",
        "a different 1",
        "some others",
        "some other ones",
    ]
    .contains(&wish.unwrap_or(&line).trim())
}

/// True if everything beside an order only tells why: "movie time", "a student is
/// coming in". Each part is somebody's news or a few words, names nothing that
/// another card is about, and has no look of an order that Makase does not know.
fn only_tells_why(others: &[&String], cards: &[&cards::Card]) -> bool {
    const WHO: &[&str] = &[
        "the", "a", "an", "my", "me", "him", "her", "them", "us", "it", "some", "our", "his", "their", "this", "that", "every", "all",
    ];
    const TELLS: &[&str] = &[
        "i", "im", "ive", "we", "were", "weve", "he", "hes", "she", "shes", "they", "theyre", "my", "our", "everyone", "someone", "somebody",
    ];
    others.iter().all(|part| {
        let words = told_words(part);
        let Some(first) = words.first() else { return true };
        // "Feed the cat" is for somebody else, and the plan has to say that it is not in it.
        let has_who = words.get(1).is_some_and(|next| WHO.contains(&next.as_str()));
        let is_doing = first.len() > 4 && first.ends_with("ing");
        let is_news = is_told(&words) && may_be_left_out(part) && (TELLS.contains(&first.as_str()) || cover::names_nothing(part));
        let is_time = words.len() < 4 && words.len() > 1 && words.last().is_some_and(|last| ["time", "break", "day", "night"].contains(&last.as_str()));
        let is_short = is_short_aside(part) && (is_time || is_doing) || is_back_soon(&words) || is_about_to_start(&words);
        let is_negated = words.iter().any(|word| ["not", "dont", "no", "never", "too", "but"].contains(&word.as_str()));
        (is_news || is_short)
            && !(has_who && !is_told(&words))
            && !is_negated
            && !is_wish(&words)
            && !says_what_for(part)
            && cover::cannot(part, false).is_none()
            && (is_short || cards.iter().all(|card| !cover::names_another(part, card)))
    })
}

/// True for an order in one word that is clear, such as "mute" and "night light".
/// `is_only_thing` is true if nothing beside it names a thing it could be about.
fn is_known_alone(phrases: &[Phrase], order: &str, here: &Here, is_only_thing: bool) -> bool {
    let has_it = order.split(' ').any(|word| ["it", "that", "them", "this", "one"].contains(&phrase::plain(word).as_str()));
    !has_it && held(phrases, order, here, if is_only_thing { Kind::May } else { Kind::Say }) != Read::No
}

/// The same without a mark between them: "lock the screen i go to lunch".
fn before_a_remark(phrases: &[Phrase], request: &str, here: &Here) -> Option<Reading> {
    const STARTS: &[&str] = &[
        "i",
        "im",
        "my",
        "we",
        "its",
        "he",
        "shes",
        "hes",
        "she",
        "they",
        "theyre",
        "because",
        "theres",
        "ive",
        "ill",
        "were",
        "weve",
        "someone",
        "somebody",
        "everyone",
        "everybody",
        "mum",
        "mom",
        "dad",
    ];
    // "The window I opened" says which one.
    const WHICH: &[&str] = &[
        "window",
        "app",
        "one",
        "song",
        "theme",
        "file",
        "picture",
        "tab",
        "thing",
        "font",
        "wallpaper",
        "workspace",
        "folder",
        "page",
        "site",
        "video",
        "photo",
        "document",
        "game",
        "tabs",
        "windows",
        "apps",
        "files",
    ];
    let words: Vec<&str> = request.split(' ').collect();
    let (start, end) = without_courtesy(&words, BEHIND);
    let words = &words[start..end];
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    // In "a terminal in my projects folder" it says where.
    const LINKS: &[&str] = &[
        "in", "on", "at", "to", "of", "for", "from", "with", "into", "onto", "by", "under", "over", "all", "and", "or", "if", "when", "until", "the", "like", "than",
    ];
    let goes_on = |word: &str| WHICH.contains(&word) || LINKS.contains(&word) || starts_an_order(word);
    // "Turn Bluetooth off it always adds latency".
    let it_does = |at: usize| plain[at] == "it" && plain.get(at + 1).is_some_and(|next| next.len() > 3 && next.ends_with('s'));
    let fits = |at: &usize| (STARTS.contains(&plain[*at].as_str()) || it_does(*at)) && words.len() - at > 2 && !goes_on(&plain[at - 1]);
    (2..words.len()).filter(fits).find_map(|at| {
        let (order, rest) = (words[..at].join(" "), words[at..].join(" "));
        // "Screen way down pls" has more than one thing that is not quite a phrase.
        let is_clear = matches!(held(phrases, &order, here, Kind::Say), Read::One(_));
        let in_words = || {
            in_other_words(phrases, &order, here)
                .or_else(|| part_read(phrases, &order, here))
                .is_some_and(|reading| may_be_guessed(&reading))
        };
        if !is_clear && !(at > 2 && !points(&order) && parts(request).len() == 1 && in_words()) {
            return None;
        }
        beside_a_remark(phrases, "", &[order, rest], here)
    })
}

/// What a part says to leave as it is: "don't play the music", "leave the bar
/// alone", "not the brightness".
fn refused(part: &str) -> Option<Vec<String>> {
    let words: Vec<String> = part.split(' ').map(phrase::plain).collect();
    match &words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["leave" | "keep", thing @ .., "alone"] | ["leave" | "keep", thing @ .., "as", "it", "is"] | ["not", thing @ ..] if !thing.is_empty() => {
            Some(thing.iter().map(|word| String::from(*word)).collect())
        }
        _ => forbidden(part),
    }
}

/// "Don't play the music, only open Spotify": one part says what not to do, and
/// the other one what to do in its place.
fn forbids_one(phrases: &[Phrase], parts: &[String], here: &Here) -> Option<Reading> {
    const JUST: &[&str] = &["only", "just", "simply", "rather", "but", "instead"];
    const SMALL: &[&str] = &["the", "a", "my", "this", "that", "to", "on", "in"];
    const MORE: &[&str] = &["else", "all", "everything", "other", "every"];
    let (noes, orders): (Vec<&String>, Vec<&String>) = parts.iter().partition(|part| refused(part).is_some());
    let ([no], [order]) = (&noes[..], &orders[..]) else { return None };
    // "Mute the sound but not the alarm" makes an exception.
    if no.to_lowercase().starts_with("not ") && parts[0] != **no {
        return None;
    }
    let no = refused(no)?;
    let words: Vec<&str> = order.split(' ').skip_while(|word| JUST.contains(&phrase::plain(word).as_str())).collect();
    // The two may share a verb and no more: "don't open Chrome, open Firefox".
    let is_shared = |word: &String| !SMALL.contains(&word.as_str()) && words.iter().any(|other| phrase::plain(other) == *word);
    let order = words.join(" ");
    if no.is_empty() || words.is_empty() || points(&order) && words.len() > 1 || no.iter().skip(1).any(is_shared) || no.iter().any(|word| MORE.contains(&word.as_str())) {
        return None;
    }
    let clear = |text: &str| match held(phrases, text, here, Kind::Say) {
        Read::One(reading) => Some(reading),
        _ => None,
    };
    // "Don't change the theme, just the wallpaper".
    let verb = |long: usize| (no.len() > long).then(|| clear(&format!("{} {order}", no[..long].join(" ")))).flatten();
    let reading = clear(&order).or_else(|| verb(2)).or_else(|| clear(&format!("{} {order}", no[0])))?;
    let other = part_read(phrases, &no.join(" "), here);
    let is_same = other.is_some_and(|other| other.card == reading.card && other.values == reading.values || other.actions == reading.actions);
    (!is_same && !reading.card.is_some_and(has_text) && !reading.actions.is_empty()).then(|| guessed(reading))
}

/// "Pass this window" for moving it. Pass is an app as well.
fn spelled_as_meant(words: &[&str]) -> String {
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let next = |at: usize| plain.get(at + 1).map_or("", String::as_str);
    let mut out: Vec<String> = Vec::new();
    for (at, word) in words.iter().enumerate() {
        out.push(match plain[at].as_str() {
            // "Turn the wifi of and on again".
            "of" if at > 1 && next(at) == "and" && plain[0..at].iter().any(|word| ["turn", "switch"].contains(&word.as_str())) => "off".into(),
            "pass" if next(at) == "to" && at + 2 < plain.len() => "go".into(),
            "pass" if ["the", "this"].contains(&next(at)) && ["song", "track"].contains(&next(at + 1)) => "skip".into(),
            "pass" if ["this", "the", "my", "it"].contains(&next(at)) && plain[at + 1..].iter().any(|word| word == "to") => "move".into(),
            _ => (*word).into(),
        });
    }
    out.join(" ")
}

/// "Dont disturb" and "no disturb" are the name of a mode, unless somebody is not
/// to be disturbed. As it is typed it would forbid something, and be left out.
fn without_a_slip_in_quiet(words: &[&str]) -> String {
    const WHO: &[&str] = &["me", "us", "him", "her", "them", "anyone", "anybody", "my", "the", "you"];
    let small: Vec<String> = words.iter().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let is_mode = |at: usize| {
        let (word, next) = (small[at].as_str(), small.get(at + 1).map_or("", String::as_str));
        let who = small.get(at + 2).map_or("", String::as_str);
        ["dont", "no", "not"].contains(&word) && next == "disturb" && !WHO.contains(&who) && !(word == "not" && at > 0 && small[at - 1] == "do")
    };
    let words = words.iter().enumerate().map(|(at, word)| if is_mode(at) { "do not" } else { word });
    words.collect::<Vec<_>>().join(" ")
}

fn is_value_panel(reading: &Reading) -> bool {
    reading.card.is_some_and(|card| ["panel.screen", "panel.sound"].contains(&card.id))
}

/// A request about a value in an unusual order of words, see `values`. A question
/// about what it leaves open keeps the request as it was typed.
fn valued(phrases: &[Phrase], request: &str, here: &Here) -> Option<Read> {
    let request = written_out(request).unwrap_or_else(|| request.into());
    let Some(values::Order { text: order, guess }) = values::plainly(&request, here) else {
        // "It's too bright and too quiet" is two orders, and none may get lost.
        let Some((orders, guess)) = values::wishes(&request, here) else {
            return values::half_told(&request).then_some(Read::No);
        };
        return listed(phrases, &orders, here).map(|reading| {
            Read::One(Reading {
                evidence: if guess { Evidence::Guess } else { Evidence::Likely },
                ..reading
            })
        });
    };
    let read = match one(phrases, &order, here) {
        Read::One(reading) if is_value_panel(&reading) => return None,
        Read::One(reading) => Read::One(Reading {
            evidence: if guess { Evidence::Guess } else { Evidence::Likely },
            ..reading
        }),
        Read::No => talkback::needs(phrases, &order, here),
        read => read,
    };
    match read {
        Read::No => None,
        Read::Needs(open) => Some(Read::Needs(talkback::Open { said: request, ..open })),
        read => Some(read),
    }
}

/// "60hz" as "60 hz", as the phrases have it. `None` if no word is one of these.
fn with_hz_apart(request: &str) -> Option<String> {
    let apart = |word: &str| {
        let number = close_edge(word).to_lowercase().strip_suffix("hz")?.to_string();
        number.parse::<f64>().ok().map(|_| format!("{number} hz"))
    };
    let words: Vec<(&str, Option<String>)> = request.split(' ').map(|word| (word, apart(word))).collect();
    let has_one = words.iter().any(|(_, apart)| apart.is_some());
    has_one.then(|| words.into_iter().map(|(word, apart)| apart.unwrap_or(word.into())).collect::<Vec<_>>().join(" "))
}

/// "Do not disturb for a while" and "until Monday" say that it ends, and not when.
/// Makase can end it, so it asks, and never turns it on without an end.
fn for_how_long(phrases: &[Phrase], request: &str, here: &Here) -> Read {
    const VAGUE: &[&str] = &[
        "a while",
        "a little while",
        "a bit",
        "a little",
        "a little bit",
        "some time",
        "a moment",
        "a few minutes",
        "a few hours",
        "a couple hours",
        "a couple of hours",
        "the day",
        "the night",
        "the morning",
        "the afternoon",
        "the evening",
        "today",
        "tonight",
    ];
    // These name no end on purpose, and "until tomorrow" asks for the time.
    const OPEN: &[&str] = &["i ", "further notice", "tomorrow"];
    let words = words_of(request);
    let words: Vec<String> = bare(&words)[0].words.iter().map(|word| phrase::plain(word)).collect();
    let Some(at) = (1..words.len())
        .rev()
        .find(|at| ["for", "until", "till", "til", "all", "during"].contains(&words[*at].as_str()))
    else {
        return Read::No;
    };
    // "Do not disturb till 3, I'm writing" has an end and then a reason.
    if request.split(' ').rev().take(words.len() - at).skip(1).any(|word| word.ends_with([',', '.', ';'])) {
        return Read::No;
    }
    let (before, word, rest) = (words[..at].join(" "), words[at].as_str(), words[at + 1..].join(" "));
    let rest = rest.strip_prefix("just ").unwrap_or(&rest);
    let is_number = word == "for" && rest.parse::<f64>().is_ok();
    let is_vague = match word {
        "for" => is_number || VAGUE.contains(&rest) || rest.starts_with("the rest of ") || rest.starts_with("rest of "),
        "all" => ["day", "night", "morning", "afternoon", "evening"].contains(&rest),
        // "Until 5 and set the gaps to 12" has an end, and then one more wish.
        _ if ends_then_goes_on(&words[at + 1..]) => false,
        _ => !rest.is_empty() && !OPEN.iter().any(|open| rest.starts_with(open)),
    };
    let is_quiet = |read: &Read| matches!(read, Read::One(reading) if reading.card.is_some_and(|card| card.id == "quiet.on"));
    if !is_vague || !is_quiet(&one(phrases, &before, here)) {
        return Read::No;
    }
    // "For 30" is as many minutes, and "for 2" may be hours.
    if is_number && rest.parse::<f64>().is_ok_and(|n| n >= 5.0) {
        return match one(phrases, &format!("{before} for {rest} minutes"), here) {
            Read::One(reading) => Read::One(Reading {
                evidence: Evidence::Likely,
                ..reading
            }),
            read => read,
        };
    }
    cards::find("quiet.for").map_or(Read::No, |card| {
        Read::Needs(talkback::Open {
            card,
            values: Vec::new(),
            empty: 0,
            said: request.to_string(),
        })
    })
}

/// A time of day with "and" or "then" behind it.
fn ends_then_goes_on(words: &[String]) -> bool {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let and = words.iter().position(|word| ["and", "then"].contains(word)).filter(|and| *and > 0);
    and.is_some_and(|and| matches!(timers::clock(&words[..and]), slot::Took::Yes(_)))
}

/// The request in one line, without the greeting in front of it.
fn called(request: &str) -> String {
    let request = request.split_whitespace().collect::<Vec<_>>().join(" ").replace(" per cent", "%");
    let is_yt = |word: &str| close_edge(open_edge(word)).eq_ignore_ascii_case("yt");
    let named: Vec<&str> = request.split(' ').collect();
    let called = named[request::greeting(&request).max(courtesy::called(&named))..].iter().copied();
    let called: Vec<&str> = called.map(|word| if is_yt(word) { "youtube" } else { word }).collect();
    let called = without_this_computer(called);
    let called = with_everything(&called.join(" ")).unwrap_or_else(|| called.join(" "));
    let called = without_a_slip_in_quiet(&called.split(' ').collect::<Vec<_>>());
    spelled_as_meant(&called.split(' ').collect::<Vec<_>>())
}

/// "Close all of it" and "shut them all" as "close everything". Behind another
/// thing "all of them" may be that, so this is only for the start of a request.
fn with_everything(request: &str) -> Option<String> {
    const CLOSES: &[&str] = &["close", "shut", "quit", "exit"];
    const ALL: &[&[&str]] = &[
        &["all", "of", "it"],
        &["all", "of", "them"],
        &["all", "of", "this"],
        &["all", "of", "these"],
        &["it", "all"],
        &["them", "all"],
        &["this", "all"],
        &["the", "whole", "lot"],
        &["the", "lot"],
    ];
    let words: Vec<&str> = request.split(' ').collect();
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let plain: Vec<&str> = plain.iter().map(String::as_str).collect();
    let at = words[..words.len().min(4)]
        .iter()
        .position(|word| word.ends_with(',') || ["and", "then"].contains(word) || CLOSES.contains(&phrase::plain(word).as_str()))
        .filter(|at| CLOSES.contains(&plain[*at]))?;
    let long = ALL.iter().find(|all| plain[at + 1..].starts_with(all))?.len();
    // "Shut it all down" ends the computer.
    let rest = &words[at + 1 + long..];
    let is_end = !matches!(plain.get(at + 1 + long), Some(&("down" | "off" | "up")));
    let mark = if words[at + long].ends_with(',') { "," } else { "" };
    is_end.then(|| [&words[..at], &["close", &format!("everything{mark}")], rest].concat().join(" "))
}

/// "Turn the volume on the laptop down" is for the volume. Taken apart behind "on"
/// it was an order to shut the laptop down.
fn without_this_computer(mut words: Vec<&str>) -> Vec<&str> {
    let small: Vec<String> = words.iter().map(|word| phrase::plain(close_edge(word))).collect();
    let is = |at: usize, list: &[&str]| small.get(at).is_some_and(|word| list.contains(&word.as_str()));
    let place = (3..small.len()).find(|at| {
        is(*at, &["on", "of"]) && is(at + 1, &["the", "my", "this"]) && is(at + 2, &["computer", "laptop", "pc", "machine", "notebook"]) && is(at + 3, &["up", "down", "off", "on"])
    });
    let turns = |at: usize| (0..at).any(|at| is(at, &["turn", "switch", "put"]));
    // The screen of the laptop is one of several.
    if let Some(at) = place.filter(|at| turns(*at) && !is(at - 1, &["screen", "display", "monitor"])) {
        words.drain(at..at + 3);
    }
    words
}

/// "Make my laptop go in flight mode" in the words the phrases have.
fn airplane(request: &str) -> Option<&'static str> {
    let words: Vec<String> = request.split(' ').map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let words: Vec<&str> = bare(&words)[0]
        .words
        .iter()
        .copied()
        .filter(|word| !["the", "in", "to", "go", "put", "my", "computer", "laptop"].contains(word))
        .collect();
    const ON: &[&str] = &["turn", "switch", "on", "enable", "activate", "start", "enter", "use"];
    const OFF: &[&str] = &["off", "disable", "stop", "exit", "leave", "end", "deactivate", "out", "of"];
    let at = words
        .windows(2)
        .position(|two| ["airplane", "aeroplane", "flight", "plane", "aircraft"].contains(&two[0]) && two[1] == "mode")?;
    let rest: Vec<&str> = words[..at].iter().chain(&words[at + 2..]).copied().collect();
    if !rest.iter().all(|word| ON.contains(word) || OFF.contains(word)) {
        return None;
    }
    let is_off = rest.iter().any(|word| OFF.contains(word));
    Some(if is_off { "turn off airplane mode" } else { "turn on airplane mode" })
}

/// "Turn Bluetooth off and then on" restarts it.
fn off_and_on(phrases: &[Phrase], request: &str, here: &Here) -> Option<Reading> {
    let words: Vec<&str> = request.split(' ').map(|word| close_edge(open_edge(word))).filter(|word| !word.is_empty()).collect();
    let small: Vec<String> = bare(&words)[0].words.iter().map(|word| phrase::plain(word)).collect();
    let small: Vec<&str> = small.iter().map(String::as_str).collect();
    let ["turn" | "switch", rest @ ..] = &small[..] else { return None };
    let at = rest.iter().position(|word| *word == "off")?;
    let (before, behind) = (&rest[..at], &rest[at + 1..]);
    // "Turn off Bluetooth and then on again" has it behind.
    let and = behind.iter().position(|word| ["and", "then"].contains(word))?;
    let thing = [before, &behind[..and]].concat();
    const AGAIN: &[&str] = &["then", "back", "again", "it", "turn", "switch", "right", "quickly"];
    let back: Vec<&&str> = behind[and + 1..].iter().filter(|word| !AGAIN.contains(word)).collect();
    if thing.is_empty() || back != [&"on"] {
        return None;
    }
    match held(phrases, &format!("restart {}", thing.join(" ")), here, Kind::Say) {
        Read::One(reading) => Some(Reading {
            evidence: Evidence::Likely,
            ..reading
        }),
        _ => None,
    }
}

/// "Open Paint or something like it" asks for Paint, and "open Edge or whatever
/// browser there is" for the browser.
fn or_the_like(request: &str) -> Option<String> {
    const LIKE: &[&str] = &["something", "anything", "whatever", "whichever", "any", "another", "some", "similar", "the", "a", "one"];
    const SAYS: &[&str] = &["like", "similar", "whatever", "whichever", "any", "another", "other", "else"];
    const KINDS: &[&str] = &["browser", "terminal", "editor", "music"];
    let words: Vec<&str> = request.split(' ').map(close_edge).collect();
    let small: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    let at = (2..small.len().saturating_sub(1)).find(|at| small[*at] == "or" && LIKE.contains(&small[at + 1].as_str()))?;
    let tail = &small[at + 1..];
    if !tail.iter().any(|word| SAYS.contains(&word.as_str())) || tail.iter().any(|word| ORDERS.contains(&word.as_str()) && word != "open") {
        return None;
    }
    let kind = KINDS.iter().find(|kind| tail.iter().any(|word| word == *kind));
    Some(kind.map_or_else(|| words[..at].join(" "), |kind| format!("open the {kind}")))
}

/// Several things to open, or one with more said around it, see `opening`.
fn opened(phrases: &[Phrase], request: &str, here: &Here) -> Option<Reading> {
    let words: Vec<&str> = request.split(' ').collect();
    let said = bare(&words)[0].words;
    let start = words.len() - words.iter().skip_while(|word| !said.first().is_some_and(|first| first == *word)).count();
    let bare = words[start..start + said.len()].join(" ");
    // "Ff" is Firefox here, and not to skip a part.
    let seen = RefCell::new(HashMap::<String, opening::Names>::new());
    let look = |name: &str| match held(phrases, &format!("open {name}"), here, Kind::May) {
        Read::One(reading) if reading.card.is_some_and(|card| (is_an_opening(card) || card.id.starts_with("panel.")) && !has_text(card)) => match &reading.values[..] {
            [app] if apps::is_open(&app.id, here) => opening::Names::Runs,
            _ => opening::Names::Opens,
        },
        _ => opening::Names::Nothing,
    };
    let names = |name: &str| *seen.borrow_mut().entry(name.into()).or_insert_with(|| look(name));
    let is_order = |text: &str| one(phrases, text, here) != Read::No;
    let in_named = in_browser(&bare, here);
    let bare = in_named.as_deref().unwrap_or(&bare);
    // "Turn off dark mode in Firefox" is not about the whole desktop.
    let opens = |reading: &Reading| reading.card.is_some_and(is_an_opening);
    match in_named.as_deref().map(|text| one(phrases, text, here)) {
        Some(Read::One(reading)) if opens(&reading) => {
            return Some(Reading {
                evidence: Evidence::Likely,
                ..reading
            })
        }
        _ => {}
    }
    let orders = opening::orders(bare, &names, &is_order).or_else(|| opening::orders(&written_out(bare)?, &names, &is_order))?;
    let reading = match &orders[..] {
        // Three terminals are three windows, and a list has each thing once.
        all if all.len() <= MOST && (1..all.len()).any(|at| all[..at].contains(&all[at])) => {
            let read = |order: &String| match one(phrases, order, here) {
                Read::One(reading) if !reading.actions.is_empty() => Some(reading),
                _ => None,
            };
            let all = all.iter().map(read).collect::<Option<Vec<Reading>>>()?;
            let mut done: Vec<&str> = all.iter().map(|one| one.done.as_str()).collect();
            done.dedup();
            Some(Reading {
                card: None,
                values: Vec::new(),
                title: all.iter().map(|one| one.title.as_str()).collect::<Vec<_>>().join("\n"),
                done: done.join(" "),
                actions: all.iter().flat_map(|one| one.actions.clone()).collect(),
                evidence: Evidence::Likely,
            })
        }
        [only] => match one(phrases, only, here) {
            Read::One(reading) => Some(reading),
            _ => None,
        },
        orders => listed(phrases, orders, here),
    };
    reading.map(|reading| Reading {
        evidence: Evidence::Likely,
        ..reading
    })
}

/// "Get Firefox up and put my notes next to it" with a side for each.
fn beside_it(request: &str) -> Option<String> {
    let parts = parts(request);
    let [.., first, other] = &parts[..] else { return None };
    let small = |part: &String| part.split(' ').map(phrase::plain).collect::<Vec<_>>().join(" ");
    let (first, other) = (small(first), small(other));
    let verbs = ["open up ", "open ", "start ", "launch ", "get ", "show me ", "bring up ", "pull up ", "show "];
    let first = verbs.iter().find_map(|verb| first.strip_prefix(verb))?;
    let first = first.strip_suffix(" up").or_else(|| first.strip_suffix(" open")).unwrap_or(first);
    let other = ["put ", "open ", "place ", "have ", "set ", "show "].iter().find_map(|verb| other.strip_prefix(verb))?;
    let other = [
        " next to it",
        " beside it",
        " alongside it",
        " right next to it",
        " by its side",
        " to the right of it",
        " on the right of it",
    ]
    .iter()
    .filter_map(|end| other.strip_suffix(end))
    .min_by_key(|other| other.len())?;
    Some(format!("{first} on the left and {other} on the right"))
}

const BESIDE: &str = "put these windows side by side";

/// The two windows, if they are the only ones that share the room here.
fn alone_here<'a>(windows: &'a [Option<Window>; 2], here: &Here) -> Option<[&'a Window; 2]> {
    let [Some(a), Some(b)] = windows else { return None };
    let all = hypr::windows(here.sys).ok()?;
    let tiled = all.iter().filter(|window| window.workspace == a.workspace && !window.floating).count();
    (tiled == 2 && a.id != b.id && !a.floating && !b.floating && a.full + b.full == 0).then_some([a, b])
}

/// Two things that should stand beside each other. One that is open comes to this
/// workspace, and one that is not is opened. Where a new window lands is for the
/// layout.
fn side_by_side(phrases: &[Phrase], request: &str, here: &Here) -> Option<Reading> {
    let pair::Pair { left, right, on_screens } = pair::of(request)?;
    let opens = |reading: &Reading| {
        reading
            .card
            .is_some_and(|card| (is_an_opening(card) || card.id == "panel.calendar") && !has_text(card) && card.id != "open.look")
    };
    let order = |name: &str| {
        // The small calendar of the bar stands beside nothing.
        let page = if name.eq_ignore_ascii_case("calendar") { "google calendar" } else { name };
        let orders = [format!("open {page}"), format!("open {name}"), format!("open my {name}"), format!("show my {name}")];
        orders.into_iter().find_map(|order| match held(phrases, &order, here, Kind::May) {
            Read::One(reading) if opens(&reading) => Some(order),
            _ => None,
        })
    };
    // Its window, if it has one. "Browser" is an app here too.
    let window = |name: &str| match held(phrases, &format!("bring {name} here"), here, Kind::May) {
        Read::One(reading) if reading.card.is_some_and(|card| card.id == "app.here") => {
            let window = apps::window_of(&reading.values.first()?.id, here.sys, here.paths).ok()?;
            window.ok()
        }
        _ => None,
    };
    let now = hypr::workspace(here.sys).ok();
    let (one, other) = (order(&left)?, order(&right)?);
    let windows = [window(&left), window(&right)];
    let places = windows.each_ref().map(|window| window.as_ref().map(|window| window.workspace));
    if on_screens && places.iter().any(Option::is_none) {
        return None;
    }
    let orders: Vec<String> = if on_screens {
        vec![format!("move {left} to the left screen"), format!("move {right} to the right screen")]
    } else if places[0].is_some() && places.iter().all(|place| *place == now) {
        let to_the_left = format!("move {left} to the left");
        match alone_here(&windows, here) {
            // Omarchy turns the one above into the one on the left.
            Some([a, b]) if a.at[0] == b.at[0] && a.at[1] < b.at[1] => vec![BESIDE.into()],
            Some([a, b]) if a.at[0] == b.at[0] => vec![BESIDE.into(), to_the_left],
            // The other one takes the place that this one leaves.
            Some(_) => vec![to_the_left],
            None => vec![to_the_left, format!("move {right} to the right")],
        }
    } else {
        // One that is open comes here, and no second window of it opens.
        let all = [(&left, places[0], one), (&right, places[1], other)];
        let order = |(name, place, open): (&String, Option<i64>, String)| match place {
            None => Some(open),
            // The plan says that this one is here already.
            Some(_) => Some(format!("bring {name} here")),
        };
        all.into_iter().filter_map(order).collect()
    };
    let reading = match &orders[..] {
        [only] => part_read(phrases, only, here),
        orders => listed(phrases, orders, here),
    };
    // A window that comes here or opens lands to the right of the one in use. So one
    // that was here first ends up on the left, and that may not be its side.
    let is_side = |word: &str| ["left", "right", "half"].contains(&phrase::plain(word).as_str());
    let named = request.split(' ').any(is_side) || request.to_lowercase().contains("one side");
    let is_swapped = !on_screens && named && places[1].is_some() && places[0] != now && (places[0].is_none() || places[1] == now);
    reading.map(|reading| Reading {
        evidence: if is_swapped { Evidence::Guess } else { Evidence::Likely },
        ..reading
    })
}

/// "Go back to the other desktop where the recipe was". What is on it only tells
/// the other one from this one.
fn the_other_one(phrases: &[Phrase], request: &str, here: &Here) -> Option<Reading> {
    let words: Vec<&str> = request.split(' ').collect();
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(close_edge(word))).collect();
    let is_place = |at: &usize| {
        plain[at - 1] == "other"
            && ["workspace", "desktop", "screen", "monitor", "display"].contains(&plain[*at].as_str())
            && ["where", "with", "that", "which", "i"].contains(&plain[at + 1].as_str())
    };
    let at = (1..plain.len().saturating_sub(1)).find(is_place)?;
    let found = plainly(phrases, &words[..=at].join(" "), here)?;
    found.card.is_some_and(|card| ["ws.last", "screen.next"].contains(&card.id)).then(|| guessed(found))
}

/// "The pdf and the essay side by side": one of the two is no app, so they can
/// only be windows that are open. Which ones they are is for the user to see.
fn two_windows(request: &str, here: &Here) -> Option<Reading> {
    // "Movie at 8, dim the lights on the screen" has an order of its own.
    let pair = pair::of(request).filter(|pair| !pair.on_screens && !request.contains(|c: char| c == ',' || c.is_ascii_digit()))?;
    let is_app = |name: &str| {
        let words: Vec<&str> = name.split(' ').collect();
        words.iter().any(|word| apps::is_known(word)) || !here.apps.named(&words).is_empty()
    };
    // "Battery next to the clock" is about the bar.
    const PARTS: &[&str] = &[
        "bar",
        "dock",
        "clock",
        "battery",
        "icon",
        "icons",
        "tray",
        "menu",
        "widget",
        "widgets",
        "notifications",
        "volume",
        "wifi",
        "bluetooth",
        "workspaces",
    ];
    let is_part = |name: &str| name.split(' ').any(|word| PARTS.contains(&word));
    let names = [&pair.left, &pair.right];
    if names.iter().all(|name| is_app(name)) || names.iter().any(|name| is_part(name)) {
        return None;
    }
    let reading = cards::act(cards::find("window.beside")?, Vec::new(), Evidence::Guess, here).ok()?;
    Some(guessed(reading))
}

/// "Open YouTube in Firefox" and "a private Firefox window" without the browser,
/// if that is the one that opens anyway.
fn in_browser(request: &str, here: &Here) -> Option<String> {
    let words: Vec<&str> = request.split(' ').collect();
    let is_browser = |word: &str| match (slot::take(Slot::App, &[word], here), slot::take(Slot::App, &["browser"], here)) {
        (slot::Took::Yes(app), slot::Took::Yes(browser)) => app.id == browser.id,
        _ => false,
    };
    let at = words.iter().rposition(|word| is_browser(word))?;
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(word)).collect();
    if plain.iter().any(|word| ["private", "incognito"].contains(&word.as_str())) {
        const AROUND: &[&str] = &[
            "open",
            "start",
            "launch",
            "a",
            "an",
            "new",
            "in",
            "with",
            "window",
            "mode",
            "tab",
            "the",
            "my",
            "private",
            "incognito",
            "i",
            "need",
            "want",
            "give",
            "me",
        ];
        let is_all = (0..words.len()).all(|other| other == at || AROUND.contains(&plain[other].as_str()));
        return is_all.then(|| "open a private window".into());
    }
    let is_end = at + 1 == words.len() && at > 1 && ["in", "with", "on", "using"].contains(&plain[at - 1].as_str());
    is_end.then(|| words[..at - 1].join(" "))
}

/// What a request in no known order of words says about a window, see `gist`.
fn about_a_window(request: &str, here: &Here) -> Option<Reading> {
    let long = written_out(request);
    let request = long.as_deref().unwrap_or(request);
    let words: Vec<&str> = request.split(' ').map(|word| close_edge(open_edge(word))).filter(|word| !word.is_empty()).collect();
    let reading = gist::read(bare(&words)[0].words, here)?;
    Some(opened_there(&reading, here).unwrap_or(reading))
}

/// The request in other words that mean the same, and what the cards make of
/// those. It is an order with a word or two in an unusual place, so it is never
/// more than likely.
fn others(phrases: &[Phrase], request: &str, here: &Here) -> Read {
    let mut why_not = None;
    if let Some((reading, _)) = reworded(phrases, request, here, &mut why_not) {
        return Read::One(reading);
    }
    if let Some(reading) = unmarked(phrases, request, here).and_then(|parts| listed(phrases, &parts, here)) {
        return Read::One(reading);
    }
    // What is left takes a request apart, and "so they're stacked" is no remark.
    if let Some(reading) = about_a_window(request, here) {
        return Read::One(reading);
    }
    match look(request, here) {
        Read::No => {}
        read => return read,
    }
    match run_on(phrases, written_out(request).as_deref().unwrap_or(request), here) {
        // Such as that the theme is a dark one already.
        Read::No => why_not.map_or(Read::No, Read::Out),
        read => read,
    }
}

/// An order for one thing in other words, with the words that fit. `why_not` is
/// why a card that fits cannot run.
fn reworded(phrases: &[Phrase], request: &str, here: &Here, why_not: &mut Option<String>) -> Option<(Reading, String)> {
    let words = words_of(request);
    let words: Vec<String> = bare(&words)[0].words.iter().map(|word| phrase::plain(word)).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let likely = |reading: Reading| Reading {
        evidence: Evidence::Likely,
        ..reading
    };
    // A text to search for is never touched.
    let mut order = |text: &str, kind: Kind| match held(phrases, text, here, kind) {
        Read::One(reading) if !reading.card.is_some_and(has_text) => Some((likely(reading), String::from(text))),
        Read::Out(why) => {
            why_not.get_or_insert(why);
            None
        }
        _ => None,
    };
    if let Some(reading) = placed(phrases, &words, here) {
        return Some((likely(reading), words.join(" ")));
    }
    let long = written_out(&words.join(" "));
    let long = long
        .as_deref()
        .and_then(|long| spelled_out(&long.split(' ').collect::<Vec<_>>()))
        .or(long)
        .or_else(|| spelled_out(&words));
    if let Some(found) = long.as_deref().and_then(|long| order(long, Kind::May)) {
        return Some(found);
    }
    let words: Vec<&str> = long.as_deref().map_or(words, |long| long.split(' ').collect());
    // "So loud" says what is wrong. In "so, lock it" the "so" says nothing.
    if let ["so" | "So", quality] = request.split(' ').collect::<Vec<_>>()[..] {
        if let Some(found) = order(&format!("its too {}", phrase::plain(close_edge(quality))), Kind::May) {
            return Some(found);
        }
    }
    // "Turn the keyboard light on" and "turn on the keyboard light" are the same.
    if let Some(found) = turned(&words).and_then(|text| order(&text, Kind::Say)) {
        return Some(found);
    }
    // "This little window" is this window.
    if let Some(found) = without_size(&words).and_then(|text| order(&text, Kind::May)) {
        return Some(found);
    }
    let (start, end) = without_courtesy(&words, BEHIND);
    let words = &words[start..end];
    let plainer = plainer(words);
    if let Some(found) = plainer.as_ref().and_then(|words| order(&words.join(" "), Kind::May)) {
        return Some(found);
    }
    let words = plainer.as_deref().unwrap_or(words);
    // Nobody puts it back after "a while", so the user reads what the plan is.
    if let [before @ .., "for", "a", "while" | "bit" | "moment" | "second" | "sec" | "minute" | "min"] = words {
        // "Go on for a minute" wants the music to stop behind it. Do not disturb can
        // end by itself, see `for_how_long`.
        let ends = |found: &(Reading, String)| found.0.card.is_some_and(|card| ["media.play", "quiet.on"].contains(&card.id));
        if let Some(found) = order(&before.join(" "), Kind::May).filter(|found| !ends(found)) {
            return Some(found);
        }
    }
    // "Like on Windows" only says where somebody has seen it.
    let like = |at: &usize| matches!(words[*at..], ["like", "on" | "in", "windows" | "mac" | "macos" | "my" | "a" | "the", ..]);
    // The list of time zones opens for "set the time zone to Lisbon" as well.
    let is_zone = |at: &usize| words[*at] == "to" && ["zone", "timezone"].contains(&words[at - 1]);
    let is_keys = |at: &usize| *at + 2 == words.len() && words[*at] == "like" && words[at + 1].contains('+');
    let words = (2..words.len()).find(|at| like(at) || is_keys(at) || is_zone(at)).map_or(words, |at| &words[..at]);
    // "Grab a bit of the screen to paste in Slack" and "take a screenshot for my
    // teacher" say what the picture is for.
    let is_for = |at: &usize| match words[*at..] {
        ["to", does, ..] => ["paste", "show", "use", "keep", "have", "look", "explain"].contains(&does),
        ["for", _, ..] => !words[*at..].iter().any(|word| WHEN.contains(word) || is_a_time(word)),
        _ => false,
    };
    if let Some(at) = (2..words.len().saturating_sub(1)).find(is_for) {
        let shows = |found: &(Reading, String)| {
            found
                .0
                .card
                .is_some_and(|card| card.id.starts_with("shot.") || ["pick.color", "read.text"].contains(&card.id))
        };
        if let Some(found) = order(&words[..at].join(" "), Kind::Say).filter(shows) {
            return Some(found);
        }
    }
    // "I want the bar at the top again". What plays again starts over, so there it
    // is no order for the same as without the word.
    let (words, again) = match words {
        [before @ .., last @ ("again" | "anymore")] if before.len() > 1 => (before, *last == "again"),
        [before @ .., "off" | "away", "completely" | "entirely" | "altogether" | "fully"] if !before.is_empty() => (&words[..words.len() - 1], false),
        _ => (words, false),
    };
    let plays = |found: &(Reading, String)| found.0.card.is_some_and(|card| card.things.contains(&"music"));
    if let Some(found) = order(&words.join(" "), Kind::Say).filter(|found| !(again && plays(found))) {
        return Some(found);
    }
    // "Pause the music while I answer the phone" is an order for now.
    // "Turn the touchpad off while I type" is one for always.
    const ALWAYS: &[&str] = &["type", "typing", "write", "writing", "click", "scroll", "scrolling", "drag", "press", "hold", "move"];
    let meanwhile = |at: &usize| matches!(words[*at..], ["while", "i" | "im" | "ive" | "we" | "were", does, ..] if !ALWAYS.contains(&does));
    if let Some(at) = (1..words.len()).find(meanwhile) {
        if let Some(found) = order(&words[..at].join(" "), Kind::Say) {
            return Some(found);
        }
    }
    // "Lock it before the kids get here" is in time when it is done now.
    if let Some(found) = in_time(words).and_then(|words| order(&words.join(" "), Kind::May)) {
        return Some(found);
    }
    // "Lights out on the screen".
    if let ["lights" | "light", "out" | "off", "on" | "for" | "in", thing @ ..] = words {
        let is_screen = |found: &(Reading, String)| found.0.card.is_some_and(|card| card.id == "screen.off");
        if let Some(found) = order(&format!("turn off {}", thing.join(" ")), Kind::Say).filter(is_screen) {
            return Some(found);
        }
    }
    if let Some(found) = with_is(words).and_then(|text| order(&text, Kind::May)) {
        return Some(found);
    }
    if let Some(found) = complaints(words).iter().find_map(|text| order(text, Kind::May)) {
        return Some(found);
    }
    // "Volume's too low".
    const HOW: &[&str] = &["too", "so", "way", "far", "much", "a", "really", "not", "gone", "broken", "still"];
    if let Some((thing, next)) = words
        .iter()
        .position(|word| HOW.contains(word))
        .filter(|at| (1..3).contains(at))
        .and_then(|at| Some((words[at - 1].strip_suffix('s')?, at)))
    {
        let words = [&words[..next - 1], &[thing, "is"], &words[next..]].concat();
        let ways = [vec![words.join(" ")], complaints(&words)].concat();
        if let Some(found) = ways.iter().filter(|_| thing.len() > 2).find_map(|text| order(text, Kind::May)) {
            return Some(found);
        }
    }
    if let Some(found) = without_a_bit(words).and_then(|words| order(&words.join(" "), Kind::May)) {
        return Some(found);
    }
    // "Bigger text".
    const MORE_OF: &[&str] = &[
        "bigger", "smaller", "larger", "louder", "quieter", "brighter", "darker", "softer", "slower", "faster", "thinner", "thicker", "warmer",
    ];
    if let [more, thing @ ..] = words {
        if MORE_OF.contains(more) && (1..4).contains(&thing.len()) {
            if let Some(found) = order(&format!("make the {} {more}", thing.join(" ")), Kind::Say) {
                return Some(found);
            }
        }
    }
    // And "screen brighter".
    if let [thing @ .., more] = words {
        let is_thing = (1..3).contains(&thing.len())
            && !thing.iter().any(|word| {
                [ORDERS, MORE, &["a", "bit", "much", "its", "is", "even", "way", "little", "no", "not"]]
                    .iter()
                    .any(|list| list.contains(word))
            });
        if MORE_OF.contains(more) && is_thing {
            let thing = thing.strip_prefix(&["the"]).unwrap_or(thing).join(" ");
            if let Some(found) = order(&format!("make the {thing} {more}"), Kind::Say) {
                return Some(found);
            }
        }
    }
    let wishes = wished(words);
    let found = wishes.iter().find_map(|text| order(text, Kind::Say));
    // "I want some music" has no verb for it.
    let found = found.or_else(|| wishes.first().and_then(|text| order(text, Kind::May)));
    found.filter(|found| !(again && plays(found)))
}

/// An order without the "before" behind it that says why it is in a hurry: "mute it
/// before the baby wakes up". `None` for a time, and for something else to do.
fn in_time<'a, 'b>(words: &'b [&'a str]) -> Option<&'b [&'a str]> {
    const TIMES: &[&str] = &[
        "noon", "midnight", "morning", "evening", "night", "tonight", "tomorrow", "today", "dawn", "dusk", "sunset", "sunrise", "oclock", "am", "pm", "then", "that",
    ];
    let at = words.iter().position(|word| *word == "before").filter(|at| *at > 0)?;
    let rest = &words[at + 1..];
    let is_time = |word: &&str| TIMES.contains(word) || word.contains(|c: char| c.is_ascii_digit());
    let is_doing = || rest[0] == "you" || courtesy::verb_of(rest[0], ORDERS).or_else(|| courtesy::verb_of(rest[0], MORE)).is_some();
    let has_when = words[..at]
        .iter()
        .any(|word| WHEN.contains(word) || ["only", "just", "dont", "not", "minutes", "minute", "hour", "hours"].contains(word));
    (rest.len() > 1 && !has_when && !rest.iter().any(is_time) && !is_doing()).then(|| &words[..at])
}

/// "Turn the light on" as "turn on the light", and the other way round.
fn turned(words: &[&str]) -> Option<String> {
    const TURNS: &[&str] = &["turn", "switch", "put", "get", "flip"];
    const ENDS: &[&str] = &["on", "off"];
    match words {
        [verb, end, thing @ ..] if TURNS.contains(verb) && ENDS.contains(end) && !thing.is_empty() => Some(format!("turn {} {end}", thing.join(" "))),
        [verb, thing @ .., end] if TURNS.contains(verb) && ENDS.contains(end) && !thing.is_empty() => Some(format!("turn {end} {}", thing.join(" "))),
        _ => None,
    }
}

/// "This tiny window" without what it is like. "The small window" may be another.
fn without_size(words: &[&str]) -> Option<String> {
    const SIZES: &[&str] = &[
        "little", "small", "tiny", "big", "huge", "large", "giant", "stupid", "annoying", "damn", "whole", "entire", "silly", "ugly",
    ];
    const WINDOWS: &[&str] = &["window", "app", "program", "thing"];
    let at = words
        .windows(3)
        .position(|three| ["this", "that"].contains(&three[0]) && SIZES.contains(&three[1]) && WINDOWS.contains(&three[2]))?;
    Some([&words[..=at], &words[at + 2..]].concat().join(" "))
}

/// A theme by its name, beside other words that ask for a theme and no more:
/// "something darker, Tokyo Night or whatever", "put the Nord one back on".
fn theme_named(words: &[&str], here: &Here) -> Option<Reading> {
    let (at, long, theme) = (1..=3.min(words.len())).rev().find_map(|long| {
        (0..=words.len() - long).find_map(|at| match slot::take(Slot::Theme, &words[at..at + long], here) {
            slot::Took::Yes(theme) if slug(&theme.id) == words[at..at + long].join("-") => Some((at, long, theme)),
            _ => None,
        })
    })?;
    let rest = [&words[..at], &words[at + long..]].concat();
    let reading = cards::act(cards::find("theme.set")?, vec![theme], Evidence::Likely, here).ok()?;
    wish::is_about_a_theme(&rest).then_some(reading)
}

fn slug(name: &str) -> String {
    name.trim().to_lowercase().replace(' ', "-")
}

/// A wish about the look that fits no phrase, by its words. See `wish.rs`.
fn look(request: &str, here: &Here) -> Read {
    let request = written_out(request).unwrap_or_else(|| request.into());
    let words: Vec<String> = request
        .split(' ')
        .map(|word| phrase::plain(close_edge(open_edge(word))))
        .filter(|word| !word.is_empty())
        .collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if let Some(reading) = theme_named(&words, here).filter(|_| !wish::is_too_light(&words)) {
        return Read::One(reading);
    }
    if let Some(stays) = until(&words, here) {
        return wished_for(stays, here);
    }
    let Some(said) = wish::read(&words).or_else(|| wish_behind_a_remark(&request)) else {
        return Read::No;
    };
    wished_for(said, here)
}

/// "Do not disturb until the meeting is over". Makase turns it on and cannot turn it
/// off again, and these cards say so.
fn until(words: &[&str], here: &Here) -> Option<&'static str> {
    let at = words.iter().position(|word| ["until", "till", "til"].contains(word))?;
    let (order, end) = (&words[..at], &words[at + 1..]);
    // "Until tomorrow" and "until 5" have an end, and `timers` reads those or asks.
    if cover::names_a_time(&end.join(" ")) {
        return None;
    }
    let order = order.strip_suffix(&["from", "now"]).unwrap_or(order);
    if order.is_empty() || end.is_empty() || end.len() > 10 || end.iter().any(|word| ["and", "then", "not", "dont"].contains(word)) {
        return None;
    }
    let Read::One(reading) = one(phrase::all(), &order.join(" "), here) else { return None };
    match reading.card?.id {
        "quiet.on" | "quiet.stays" => Some("quiet.stays"),
        "awake.on" | "awake.stays" => Some("awake.stays"),
        _ => None,
    }
}

/// "Half of what it is now". It comes before the phrases, as "half the volume" is
/// none of them and "half volume" is 50%.
fn measured(words: &[&str], here: &Here) -> Option<Read> {
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(word)).collect();
    wish::measured(&plain.iter().map(String::as_str).collect::<Vec<_>>()).map(|said| wished_for(said, here))
}

/// The card of a wish, with its value.
fn wished_for(said: &str, here: &Here) -> Read {
    let (id, value) = said.split_once('=').unwrap_or((said, ""));
    let value = match look::level(id, value, here) {
        Ok(value) => value,
        Err(why) => return Read::Out(why),
    };
    let values = Some(value)
        .filter(|value| !value.is_empty())
        .into_iter()
        .map(|value| cards::Value { id: value.clone(), says: value });
    match cards::find(id).map(|card| cards::act(card, values.collect(), Evidence::Likely, here)) {
        Some(Ok(reading)) => Read::One(reading),
        Some(Err(why)) => Read::Out(why),
        None => Read::No,
    }
}

/// "I have lost my glasses, give me big letters".
fn wish_behind_a_remark(request: &str) -> Option<&'static str> {
    let parts = parts(request);
    let tells = |part: &&String| is_remark(part) && cover::names_nothing(part);
    let orders: Vec<&String> = parts.iter().filter(|part| !tells(part)).collect();
    if orders.is_empty() || orders.len() == parts.len() {
        return None;
    }
    let words: Vec<String> = orders.iter().flat_map(|part| part.split(' ')).map(phrase::plain).collect();
    wish::read(&words.iter().map(String::as_str).collect::<Vec<_>>())
}

/// The words without the small ones that change nothing where they are: "turn the
/// volume to about 30", "bar at the top please so I can see it". `None` if there
/// are none.
fn plainer<'a>(words: &[&'a str]) -> Option<Vec<&'a str>> {
    const SMALL: &[&str] = &[
        "please", "pls", "just", "really", "actually", "maybe", "possibly", "kindly", "perhaps", "simply", "quickly", "somehow",
    ];
    const ABOUT: &[&str] = &["about", "around", "roughly", "approximately", "exactly", "like", "say", "circa", "precisely"];
    let is_number =
        |word: &&str| word.starts_with(|c: char| c.is_ascii_digit()) || ["half", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"].contains(word);
    let is_small = |at: usize| SMALL.contains(&words[at]) || ABOUT.contains(&words[at]) && words.get(at + 1).is_some_and(is_number);
    let kept: Vec<&str> = (0..words.len()).filter(|at| !is_small(*at)).map(|at| words[at]).collect();
    (kept.len() < words.len() && !kept.is_empty()).then_some(kept)
}

/// What the cards make of a request that takes something back: "volume to 40, no,
/// 50", "no, I meant the sound", "mute the mic, not the sound".
fn corrected(phrases: &[Phrase], request: &str, here: &Here) -> Read {
    let long = written_out(request);
    let request = long.as_deref().unwrap_or(request);
    let likely = |read: Read| match read {
        Read::One(reading) if !reading.card.is_some_and(has_text) => Read::One(Reading {
            evidence: Evidence::Likely,
            ..reading
        }),
        Read::Out(why) => Read::Out(why),
        _ => Read::No,
    };
    let Some(said) = courtesy::corrected(request) else {
        return contrasted(request).map_or(Read::No, |kept| likely(one(phrases, &kept, here)));
    };
    let plain: Vec<String> = said.after.split(' ').map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let after = contrasted(&said.after).unwrap_or_else(|| said.after.clone());
    // "No, 40 is better".
    const BETTER: &[&str] = &[" is better", " is enough", " is fine", " will do", " would be better", " instead", " rather", " please"];
    let after = BETTER.iter().find_map(|better| after.strip_suffix(better)).map(String::from).unwrap_or(after);
    if said.before.is_empty() {
        return match likely(one(phrases, &after, here)) {
            Read::No => {
                let found = reworded(phrases, &after, here, &mut None);
                // "I wanted the light theme".
                let says_which_way = plain.len() > 1
                    && plain
                        .last()
                        .is_some_and(|word| ["up", "down", "on", "off", "left", "right", "top", "bottom"].contains(&word.as_str()));
                let found = found.or_else(|| {
                    // "I meant the microphone" does not say what to do with it.
                    let names = |reading: &Reading| reading.card.is_some_and(|card| card.id.starts_with("theme.") || is_an_opening(card)) || says_which_way;
                    reworded(phrases, &format!("i want {after}"), here, &mut None).filter(|(reading, _)| names(reading))
                });
                found.map_or(Read::No, |(reading, _)| Read::One(reading))
            }
            read => read,
        };
    }
    // "Remind me to restart, I mean shut down" is still a reminder, and "at 7,
    // actually, mute the sound" is still for later.
    const LATER: &[&str] = &["remind", "reminder", "timer", "alarm", "later", "tomorrow", "tonight", "soon"];
    let before: Vec<String> = said.before.split(' ').map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let says_when = |(at, word): (usize, &String)| {
        let word = word.as_str();
        let is_in = || ["in", "at"].contains(&word) && before.get(at + 1).is_some_and(|next| is_a_time(next));
        WHEN.contains(&word) || LATER.contains(&word) || is_in()
    };
    if before.iter().enumerate().any(says_when) {
        return Read::No;
    }
    // "Mute it, no wait, just turn it down to 10": both are about the sound.
    let heard = |text: &str| match one(phrases, text, here) {
        Read::One(reading) => reading
            .card
            .filter(|card| card.id.starts_with("sound.") || card.id.starts_with("light."))
            .map(|card| (card.things.first(), reading)),
        _ => None,
    };
    let short = plain
        .iter()
        .skip_while(|word| ["just", "only", "please"].contains(&word.as_str()))
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    if let (Some((thing, _)), Some((other, reading))) = (heard(&said.before), heard(&short)) {
        if thing == other {
            return likely(Read::One(reading));
        }
    }
    // In "open Firefox, I mean close it" nothing says which window that is.
    if plain.iter().any(|word| ["it", "them"].contains(&word.as_str())) {
        return Read::No;
    }
    // The new words take the place of the last ones: "volume to 40" and "50".
    let before: Vec<&str> = said.before.split(' ').collect();
    let ways = (1..before.len()).rev().take(6).map(|end| format!("{} {after}", before[..end].join(" ")));
    // "Open a terminal on 7, no, 8" goes to 8 first.
    let there = |way: &String| placed(phrases, &way.split(' ').collect::<Vec<_>>(), here).map(|reading| likely(Read::One(reading)));
    // "More see-through... no, less, solid" ends in what it should be.
    let last = after.rsplit_once(", ").map(|(_, last)| last.to_string());
    let last = last.iter().flat_map(|last| (1..before.len()).rev().map(move |end| (end, last)));
    let last: Vec<String> = last.map(|(end, last)| format!("{} {last}", before[..end].join(" "))).collect();
    let ways: Vec<String> = [after.clone()].into_iter().chain(ways).chain(last).collect();
    let clear = ways.iter().map(|way| likely(held(phrases, way, here, Kind::Say))).find(|read| *read != Read::No);
    clear.or_else(|| ways.iter().find_map(there)).unwrap_or_else(|| likely(one(phrases, &after, here)))
}

/// True for the word behind "in" or "at" when that is a time: "in ten minutes".
fn is_a_time(word: &str) -> bool {
    const TIMES: &[&str] = &[
        "a", "an", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "fifteen", "twenty", "thirty", "half", "noon", "midnight", "night",
    ];
    word.starts_with(|c: char| c.is_ascii_digit()) || TIMES.contains(&word)
}

/// "Mute the mic, not the sound" without the thing it is not about. `None` for
/// anything else. "Mute everything, not Spotify" makes an exception.
fn contrasted(request: &str) -> Option<String> {
    const NOT: &[&[&str]] = &[&["and", "not"], &["but", "not"], &["not"], &["rather", "than"], &["instead", "of"]];
    const ALL: &[&str] = &[
        "all",
        "every",
        "everything",
        "everywhere",
        "any",
        "do",
        "does",
        "did",
        "is",
        "are",
        "was",
        "if",
        "when",
        "why",
        "its",
        "im",
    ];
    let words: Vec<&str> = request.split(' ').collect();
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let said: Vec<&str> = plain.iter().map(String::as_str).collect();
    let (at, long) = (1..said.len()).find_map(|at| NOT.iter().find(|not| said[at..].starts_with(not)).map(|not| (at, not.len())))?;
    let (kept, other) = (&said[..at], &said[at + long..]);
    let is_order = |word: &&str| ORDERS.contains(word) || MORE.contains(word) || WHEN.contains(word);
    // "Turn the song down, not off" says twice which way.
    const LESS: &[&str] = &["down", "lower", "dim", "quieter", "softer", "darker", "smaller"];
    let is_less = kept.iter().any(|word| LESS.contains(word)) && !kept.iter().any(|word| ["dont", "not", "never"].contains(word));
    if is_less
        && matches!(
            other,
            ["off"] | ["completely"] | ["all", "the", "way"] | ["completely", "off"] | ["all", "the", "way", "off"]
        )
    {
        return Some(words[..at].join(" "));
    }
    // To mute the sound but not the alarm is more than Makase can do.
    const SOUNDS: &[&str] = &[
        "alarm",
        "alarms",
        "reminder",
        "reminders",
        "timer",
        "timers",
        "call",
        "calls",
        "music",
        "song",
        "video",
        "videos",
        "game",
        "notifications",
        "messages",
        "app",
        "meeting",
    ];
    let is_part = || {
        other.iter().any(|word| SOUNDS.contains(word))
            && kept
                .iter()
                .any(|word| ["sound", "sounds", "audio", "volume", "speakers", "notifications", "alerts", "popups", "computer"].contains(word))
    };
    let other_is_app = || other.iter().any(|word| apps::is_known(word)) && !kept.iter().any(|word| apps::is_known(word));
    let fits = (1..=4).contains(&other.len())
        && !other.iter().any(is_order)
        && !kept.iter().any(|word| ALL.contains(word))
        && (!cover::names_nothing(&other.join(" ")) || other.ends_with(&["1"]) || other.iter().any(|word| apps::is_known(word)));
    (fits && !other_is_app() && !is_part()).then(|| words[..at].join(" "))
}

/// Words for a time or a condition. What they are in is more than an order.
const WHEN: &[&str] = &[
    "when", "whenever", "if", "until", "till", "unless", "except", "before", "after", "while", "every", "always", "never", "once",
];

fn has_text(card: &cards::Card) -> bool {
    card.slots.iter().any(|(_, slot)| *slot == Slot::Text)
}

/// A word of a chat in full, or the word itself.
pub fn in_full(word: &str) -> &str {
    SHORT.iter().find(|(short, _)| *short == word).map_or(word, |(_, long)| long)
}

/// A request with the short forms of a chat written out, and its marks where they
/// were. `None` without one. "R" is a letter and a language as well, and the Calc
/// of an office is no calculator.
pub fn written_out(request: &str) -> Option<String> {
    let words: Vec<&str> = request.split_whitespace().collect();
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    // In "super shift n" it is a key.
    const KEYS: &[&str] = &[
        "super", "shift", "ctrl", "control", "alt", "win", "cmd", "meta", "key", "letter", "plus", "button", "press", "hit", "bind", "to",
    ];
    let fits = |at: usize| {
        let (before, after) = (at.checked_sub(1).map_or("", |at| plain[at].as_str()), plain.get(at + 1).map_or("", String::as_str));
        if plain[at].len() == 1 && KEYS.contains(&before) {
            return false;
        }
        match plain[at].as_str() {
            "n" | "nd" => !before.is_empty() && !after.is_empty(),
            "r" => after.ends_with("ing") || ["too", "so", "not", "my", "the", "gone"].contains(&after),
            "calc" => !before.contains("office"),
            // These are words too: "fill the hole", "call Al", "a diss track".
            "hole" => ["screen", "thing", "desktop"].contains(&after),
            "al" => ["the", "my", "windows", "apps", "sound", "sounds", "notifications"].contains(&after),
            "dis" => after != "track",
            "lite" => ["nite", "night", "keyboard"].contains(&before) || ["theme", "mode"].contains(&after),
            _ => true,
        }
    };
    let full = |at: usize| {
        let after = plain.get(at + 1).map_or("", String::as_str);
        let is_number = || after.trim_end_matches('%').bytes().all(|byte| byte.is_ascii_digit()) && !after.is_empty();
        // "Go 2 worksapce 3".
        let is_slip = || at + 3 == plain.len() && after.len() > 7 && plain[at + 2].bytes().all(|byte| byte.is_ascii_digit());
        let is_mode = || matches!(plain.get(at + 2).map(String::as_str), Some("mode" | "theme"));
        // "Move this 2 workspace 4" and "the screen is 2 bright".
        let long = match plain[at].as_str() {
            "2" if at > 0 && (["workspace", "ws", "the", "my", "max", "full"].contains(&after) || is_number() || is_mode() || is_slip()) => "to",
            "2" if ["bright", "dark", "loud", "quiet", "small", "big", "tiny", "dim", "hot", "slow", "fast", "much"].contains(&after) => "too",
            // "Go too workspace 5".
            "too" if at > 0 && (["workspace", "the", "my", "desktop"].contains(&after) || is_number()) => "to",
            word => in_full(word),
        };
        (long != plain[at] && fits(at)).then(|| words[at].replace(close_edge(open_edge(words[at])), long))
    };
    let all: Vec<Option<String>> = (0..words.len()).map(full).collect();
    let said = all.iter().zip(&words).map(|(long, word)| long.clone().unwrap_or_else(|| (*word).into()));
    all.iter().any(Option::is_some).then(|| said.collect::<Vec<_>>().join(" "))
}

/// A request as the model should get it: in full words, without the courtesy around
/// it and without the remarks that are no part of the order. "No gaps no borders"
/// gets its comma.
pub fn tidied(request: &str) -> String {
    // What somebody is reminded of or looks for stays as it was typed.
    const TEXT: &[&str] = &[
        "remind",
        "reminder",
        "reminders",
        "search",
        "google",
        "look",
        "find",
        "say",
        "says",
        "type",
        "write",
        "note",
        "message",
        "bind",
        "call",
    ];
    let long = written_out(request).unwrap_or_else(|| request.into());
    let long = for_each(&long).or_else(|| with_everything(&long)).unwrap_or(long);
    let words: Vec<&str> = long.split_whitespace().collect();
    let words = &words[courtesy::called(&words)..];
    let bare: Vec<&str> = words.iter().map(|word| close_edge(open_edge(word))).collect();
    let (start, end) = without_courtesy(&bare, BEHIND_TEXT);
    let small: Vec<String> = bare.iter().map(|word| phrase::plain(word)).collect();
    let has_text = small.iter().any(|word| TEXT.contains(&word.as_str())) || request.contains(['"', ':']);
    let mut out: Vec<String> = Vec::new();
    for at in start..end {
        let again = small[at] == "no" && small[start] == "no" && at > start + 1;
        if let Some(last) = out.last_mut().filter(|last| again && !has_text && !last.ends_with(',')) {
            last.push(',');
        }
        out.push(words[at].into());
    }
    let text = out.join(" ").trim_end_matches([',', ' ']).to_string();
    if has_text {
        return text;
    }
    let all = parts(&text);
    let (remarks, orders): (Vec<String>, Vec<String>) = all.iter().cloned().partition(|part| is_remark(part) || is_all_courtesy(part) && !is_other_side(part, &all));
    if remarks.is_empty() || orders.is_empty() || orders.iter().any(|order| points(order)) {
        return text;
    }
    orders.join(" and ")
}

/// The words with the short forms of a chat written out. `None` without one.
fn spelled_out(words: &[&str]) -> Option<String> {
    let long = |word: &&str| {
        let found = SHORT.iter().find(|(short, _)| short == word).map(|(_, long)| String::from(*long));
        // "30s" is 30 seconds.
        let number = ["s", "sec", "secs"].iter().find_map(|end| word.strip_suffix(end));
        let number = number.filter(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()));
        found.or_else(|| number.map(|number| format!("{number} seconds")))
    };
    let all: Vec<String> = words.iter().map(|word| long(word).unwrap_or_else(|| (*word).into())).collect();
    words.iter().any(|word| long(word).is_some()).then(|| all.join(" "))
}

/// "Screen too bright" and "wifi not working" with the "is" that a note leaves
/// out. `None` if there is a verb.
fn with_is(words: &[&str]) -> Option<String> {
    const VERBS: &[&str] = &[
        "is", "are", "was", "be", "its", "thats", "am", "im", "make", "looks", "feels", "seems", "has", "do", "does", "dont", "if", "when", "not",
    ];
    const STATES: &[&str] = &["too", "not", "broken", "gone", "stuck", "dead", "frozen"];
    let at = words.iter().position(|word| STATES.contains(word)).filter(|at| *at > 0)?;
    let at = if ["way", "far", "much"].contains(&words[at - 1]) { at - 1 } else { at };
    let (thing, rest) = words.split_at(at);
    let fits = !thing.is_empty() && !thing.iter().any(|word| VERBS.contains(word));
    fits.then(|| [thing, &["is"], rest].concat().join(" "))
}

/// What is wrong, in the words the phrases have: "the screen is so dim" and "why
/// is it so loud" as "the screen is too dim" and "its too loud".
fn complaints(words: &[&str]) -> Vec<String> {
    const SEEMS: &[&[&str]] = &[
        &["i", "think"],
        &["i", "find"],
        &["i", "feel", "like"],
        &["it", "seems", "like"],
        &["it", "seems"],
        &["seems", "like"],
        &["it", "looks", "like"],
        &["looks", "like"],
        &["i", "guess"],
    ];
    const MUCH: &[&str] = &[
        "way", "far", "much", "a", "bit", "little", "really", "still", "super", "very", "pretty", "rather", "quite", "always", "just", "kind", "sort", "of",
    ];
    const IS: &[&str] = &["is", "are", "was", "looks", "look", "feels", "seems", "sounds", "gets", "got"];
    const IT: &[&str] = &["it", "this", "that", "its", "thats", "theyre", "these", "those"];
    const ALIKE: &[(&str, &str)] = &[
        ("tiny", "small"),
        ("little", "small"),
        ("huge", "big"),
        ("large", "big"),
        ("dim", "dark"),
        ("low", "quiet"),
        ("soft", "quiet"),
        ("noisy", "loud"),
        ("high", "loud"),
    ];
    let cut = SEEMS.iter().find(|seems| words.starts_with(seems)).map_or(0, |seems| seems.len());
    let words = &words[cut..];
    // "Can't hear a thing".
    if let ["cant" | "cannot" | "can", rest @ ..] = words {
        let text = rest.join(" ").replace("a thing", "anything");
        return if words[0] != "can" || ["barely", "hardly"].iter().any(|word| rest.first() == Some(word)) {
            vec![format!("i {} {text}", words[0])]
        } else {
            Vec::new()
        };
    }
    let asked = match words {
        ["why", "is" | "are", rest @ ..] => Some(rest),
        _ => None,
    };
    let words = asked.unwrap_or(words);
    // "It's a little loud" and "the text is pretty small".
    let (words, much) = match words {
        [before @ .., "bit" | "little" | "pretty" | "really" | "very" | "quite" | "rather" | "super", quality] if !before.is_empty() => (before, Some(*quality)),
        _ => (words, None),
    };
    let words = &much.map_or(words.to_vec(), |quality| [words, &["too", quality]].concat())[..];
    let [before @ .., how @ ("too" | "so"), quality] = words else {
        return if cut > 0 { vec![words.join(" ")] } else { Vec::new() };
    };
    let long = before.iter().rposition(|word| !MUCH.contains(word)).map_or(0, |last| last + 1);
    let before = &before[..long];
    let (thing, is) = match before {
        [thing @ .., is] if IS.contains(is) => (thing, *is),
        _ => (before, "is"),
    };
    if *how == "so" && thing.is_empty() && asked.is_none() {
        return Vec::new();
    }
    let all = [Some(*quality), ALIKE.iter().find(|(one, _)| one == quality).map(|(_, other)| *other)];
    let say = |quality: &str| match thing {
        [] => format!("its too {quality}"),
        [it] if IT.contains(it) => format!("its too {quality}"),
        _ => format!("{} {is} too {quality}", thing.join(" ")),
    };
    all.into_iter().flatten().map(say).collect()
}

/// "Make it a little less bright" without how much. `None` if it does not say.
fn without_a_bit<'a>(words: &[&'a str]) -> Option<Vec<&'a str>> {
    const BITS: &[&[&str]] = &[
        &["just", "a", "little", "bit"],
        &["a", "little", "bit"],
        &["a", "tiny", "bit"],
        &["a", "wee", "bit"],
        &["a", "little"],
        &["a", "bit"],
        &["a", "tad"],
        &["a", "touch"],
        &["a", "notch"],
        &["slightly"],
        &["somewhat"],
        &["by", "a", "bit"],
        &["ever", "so", "slightly"],
    ];
    let (at, long) = (0..words.len()).find_map(|at| BITS.iter().filter(|bit| words[at..].starts_with(bit)).map(|bit| (at, bit.len())).max())?;
    (long < words.len()).then(|| [&words[..at], &words[at + long..]].concat())
}

/// A wish as an order: "I want the bar hidden", "the sound should be off",
/// "can the text be bigger", "would you mind turning the music down".
fn wished(words: &[&str]) -> Vec<String> {
    const SHOULD: &[&[&str]] = &[
        &["should", "be"],
        &["needs", "to", "be"],
        &["need", "to", "be"],
        &["must", "be"],
        &["has", "to", "be"],
        &["have", "to", "be"],
        &["ought", "to", "be"],
        &["could", "be"],
        &["should", "go"],
        &["needs", "to", "go"],
    ];
    // "Would you" is courtesy, and gone by now.
    let doing = match words {
        ["would" | "do", "you", "mind", doing, rest @ ..] | ["mind" | "try", doing, rest @ ..] | ["how" | "what", "about", doing, rest @ ..] => Some((doing, rest)),
        _ => None,
    };
    if let Some((verb, rest)) = doing.and_then(|(doing, rest)| Some((courtesy::verb_of(doing, ORDERS).or_else(|| courtesy::verb_of(doing, MORE))?, rest))) {
        return vec![[&[verb], rest].concat().join(" ")];
    }
    // "I would like to hear the next song", without what is courtesy.
    if let ["hear", thing @ ..] = words {
        return vec![format!("play {}", thing.join(" "))];
    }
    // "I don't want the gaps", "no more animations".
    let no = NO_WISHES.iter().map(|wish| wish.split(' ').collect::<Vec<_>>());
    if let Some(long) = no.filter(|wish| words.starts_with(wish)).map(|wish| wish.len()).max().filter(|long| *long < words.len()) {
        let thing = words[long..].join(" ");
        return ["turn off", "hide", "stop", "disable"].iter().map(|verb| format!("{verb} {thing}")).collect();
    }
    // "Shut the notifications up".
    if let ["shut", thing @ .., "up"] | ["shut", "up", thing @ ..] = words {
        if !thing.is_empty() {
            return ["turn off", "mute"].iter().map(|verb| format!("{verb} {}", thing.join(" "))).collect();
        }
    }
    // "Make the sound stop", "make the bar go away".
    for ends in [&["stop"][..], &["go", "away"], &["disappear"], &["shut", "up"], &["be", "quiet"]] {
        if let Some(thing) = words
            .strip_prefix(&["make"])
            .and_then(|rest| rest.strip_suffix(ends))
            .filter(|thing| !thing.is_empty() && *thing != ["everything"])
        {
            let thing = thing.join(" ");
            return ["turn off", "mute", "stop", "hide"].iter().map(|verb| format!("{verb} {thing}")).collect();
        }
    }
    // "Should be louder", with nothing said about what.
    if let ["should" | "must", "be", how @ ..] | ["needs" | "has" | "ought", "to", "be", how @ ..] = words {
        return vec![format!("make it {}", how.join(" "))];
    }
    // "All the way down with the volume", "off with the lights".
    if let Some(at) = words
        .iter()
        .position(|word| *word == "with")
        .filter(|at| *at > 0 && ["up", "down", "off", "on"].contains(&words[at - 1]))
    {
        let (how, thing) = (words[..at].join(" "), words[at + 1..].join(" "));
        return if ORDERS.contains(&words[0]) { Vec::new() } else { vec![format!("turn {thing} {how}")] };
    }
    // "The bar would look better at the bottom", "a darker theme would be nice".
    let words = words.strip_prefix(&["i", "think"]).unwrap_or(words);
    let better = (1..words.len()).find(|at| {
        matches!(
            words[*at..],
            [
                "would" | "might" | "could" | "should",
                "look" | "be" | "work" | "feel",
                "better" | "nicer" | "nice" | "good" | "great" | "best" | "cool" | "lovely",
                ..
            ]
        ) && !matches!(words[*at + 3..], ["if" | "to", ..])
    });
    if let Some(at) = better {
        let (thing, how) = (words[..at].join(" "), words[at + 3..].join(" "));
        return if how.is_empty() {
            vec![format!("use {thing}"), format!("give me {thing}"), format!("switch to {thing}"), thing]
        } else {
            ["move", "make", "put"].iter().map(|verb| format!("{verb} {thing} {how}")).collect()
        };
    }
    let wish = WISHES.iter().map(|wish| wish.split(' ').collect::<Vec<_>>());
    let wish = wish.filter(|wish| words.starts_with(wish)).map(|wish| wish.len()).max();
    let mut out = Vec::new();
    // What is wanted, and how it should be.
    let (thing, how): (Vec<&str>, Vec<&str>) = match (wish, words) {
        (Some(wish), _) => {
            let rest = &words[wish..];
            out.push(rest.join(" "));
            // "I need bluetooth", "time for some music", "I could use bigger text".
            let has = rest.join(" ");
            out.extend(["open", "turn on", "play", "show", "take", "use"].iter().map(|verb| format!("{verb} {has}")));
            if let ["listening", "to", thing @ ..] = rest {
                out.push(format!("play {}", thing.join(" ")));
            }
            if let [more, thing @ ..] = rest {
                out.push(format!("make the {} {more}", thing.join(" ")));
            }
            // "I want this window to float", "I want the bar to move to the left".
            if let Some(at) = rest
                .iter()
                .position(|word| *word == "to")
                .filter(|at| *at > 0 && *at + 1 < rest.len() && rest[*at + 1] != "be")
            {
                let (thing, does, how) = (rest[..at].join(" "), rest[at + 1], rest[at + 2..].join(" "));
                out.push(format!("{does} {thing} {how}").trim_end().into());
                out.push(format!("make {thing} {does} {how}").trim_end().into());
                return out;
            }
            // "I want the sound turned off".
            let rest: Vec<&str> = rest
                .iter()
                .copied()
                .filter(|word| !["turned", "switched", "set", "moved", "placed"].contains(word))
                .collect();
            // "Make sure the wifi is off" is an order. "I think it is off" is none.
            let is_now = |word: &str| words.starts_with(&["make", "sure"]) && ["is", "are"].contains(&word);
            let is_was = |at: &usize| ["was", "were"].contains(&rest[*at]) || is_now(rest[*at]);
            let to_be = rest.windows(2).position(|pair| pair == ["to", "be"]).map(|at| (at, 2));
            match to_be.or_else(|| (1..rest.len()).find(is_was).map(|at| (at, 1))) {
                Some((at, long)) => (rest[..at].to_vec(), rest[at + long..].to_vec()),
                None => match rest.split_last() {
                    Some((last, thing)) => (thing.to_vec(), vec![*last]),
                    None => return out,
                },
            }
        }
        // "Can the text be bigger"
        (None, ["can" | "could", rest @ ..]) => match rest.iter().position(|word| ["be", "go", "move"].contains(word)) {
            Some(at) => (rest[..at].to_vec(), rest[at + 1..].to_vec()),
            None => return out,
        },
        (None, _) => {
            let found = (1..words.len()).find_map(|at| SHOULD.iter().find(|should| words[at..].starts_with(should)).map(|should| (at, should.len())));
            match found {
                Some((at, long)) => (words[..at].to_vec(), words[at + long..].to_vec()),
                None => return out,
            }
        }
    };
    if thing.is_empty() || how.is_empty() || thing.contains(&"not") || how.contains(&"not") {
        return out;
    }
    // "Give me a minute" asks for no move by a minute.
    const TIMES: &[&str] = &["second", "seconds", "sec", "secs", "minute", "minutes", "min", "mins", "moment", "hour", "hours"];
    if how.iter().any(|word| TIMES.contains(word)) {
        return out;
    }
    let (thing, how) = (thing.join(" "), how.join(" "));
    match how.as_str() {
        "on" | "off" => out.extend([format!("turn {thing} {how}"), format!("turn {how} {thing}")]),
        "back" | "back on" => out.push(format!("bring {thing} back")),
        "gone" | "hidden" | "away" | "invisible" => out.push(format!("hide {thing}")),
        "visible" | "shown" => out.push(format!("show {thing}")),
        "open" => out.push(format!("open {thing}")),
        "closed" => out.push(format!("close {thing}")),
        "muted" | "silent" | "quiet" => out.push(format!("mute {thing}")),
        _ => out.extend([
            format!("make {thing} {how}"),
            format!("move {thing} {how}"),
            format!("set {thing} {how}"),
            format!("{thing} {how}"),
        ]),
    }
    out
}

/// "Open Spotify on workspace 5" goes there first. A new window opens on the
/// workspace in use.
fn placed(phrases: &[Phrase], words: &[&str], here: &Here) -> Option<Reading> {
    let at = words.iter().rposition(|word| ["on", "in"].contains(word)).filter(|at| *at > 0)?;
    let (order, place) = (words[..at].join(" "), words[at + 1..].join(" "));
    let goes = |id: &str| id == "screen.next" || id.starts_with("ws.") && id != "ws.scratch";
    let go = match held(phrases, &format!("go to {place}"), here, Kind::Say) {
        Read::One(go) if go.card.is_some_and(|card| goes(card.id)) => format!("go to {place}"),
        _ => return None,
    };
    match one(phrases, &order, here) {
        Read::One(open) if open.card.is_some_and(|card| is_an_opening(card) && !has_text(card)) => listed(phrases, &[go, order], here),
        _ => None,
    }
}

/// The words an order starts with.
const ORDERS: &[&str] = &[
    "turn", "switch", "make", "set", "put", "open", "close", "start", "stop", "mute", "unmute", "pause", "play", "lock", "hide", "show", "fix", "kill", "move", "bring", "restart",
    "raise", "lower", "dim", "use", "enable", "disable",
];
/// These start an order only behind a remark.
const MORE: &[&str] = &[
    "get", "skip", "go", "take", "give", "next", "unpause", "resume", "bring", "let", "keep", "minimize", "maximize", "float", "save", "shut", "stop", "pause", "unmute", "leave",
    "exit",
];
const POLITE: &[&str] = &["please", "pls", "can", "could"];

pub fn starts_an_order(word: &str) -> bool {
    [ORDERS, MORE, POLITE].iter().any(|list| list.contains(&phrase::plain(word).as_str()))
}

/// True if there is an order among the words of a remark: "my head hurts lock the
/// screen". "It won't close" and "the mic is open" have none.
fn has_an_order(words: &[String]) -> bool {
    const NONE_BEHIND: &[&str] = &[
        "wont", "cant", "cannot", "doesnt", "dont", "didnt", "isnt", "not", "never", "to", "will", "can", "could", "barely", "hardly", "the", "a", "an", "my", "no", "is", "are",
        "be", "was", "too", "so", "very", "stays", "keeps",
    ];
    // "I have Firefox open" ends in one that is no order.
    const STATES: &[&str] = &["open", "close", "set", "start", "show", "play", "use"];
    let is_order = |at: usize| {
        let word = words[at].as_str();
        ORDERS.contains(&word) && !NONE_BEHIND.contains(&words[at - 1].as_str()) && !(at + 1 == words.len() && STATES.contains(&word))
    };
    (1..words.len()).any(is_order)
}

/// Words between somebody or something and what is said of it.
const LINKS: &[&str] = &[
    "is", "are", "was", "were", "am", "be", "been", "being", "its", "im", "hes", "shes", "theyre", "thats", "youre", "looks", "seems", "feels", "gets", "got",
];
/// And how much of it: "we are so close".
const HOW_MUCH: &[&str] = &[
    "so", "very", "really", "quite", "pretty", "too", "almost", "nearly", "just", "super", "kinda", "rather", "already", "still", "always", "ever", "also",
];

/// The words up to the last one that says how much.
fn without_how_much(words: &[String]) -> &[String] {
    &words[..words.iter().rposition(|word| !HOW_MUCH.contains(&word.as_str())).map_or(0, |at| at + 1)]
}

/// True if the words of a remark need the ones behind them, so the two are one
/// sentence and no remark beside an order: "we are so close", "my book is called
/// shut down", "I was about to lock it" and "I hope you do not mute it".
fn goes_on_in(before: &[String], order: &[String]) -> bool {
    // What these start is never over with them.
    const OPEN: &[&str] = &[
        "the", "a", "an", "my", "your", "our", "his", "their", "of", "called", "named", "titled", "labeled", "labelled", "says", "say", "reads", "read", "word", "not", "never",
        "ever", "dont", "didnt", "wont", "cant", "doesnt", "to", "almost", "nearly", "you", "they", "he", "she", "and", "or", "if", "when", "like", "about", "should", "would",
        "could", "will",
    ];
    // "The tv is on mute" and "I am in close".
    const PLACES: &[&str] = &["on", "in", "at", "for", "with", "by"];
    let plain: Vec<String> = before.iter().map(|word| phrase::plain(word)).collect();
    let end = without_how_much(&plain).len();
    let Some(last) = plain[..end].last().map(String::as_str) else { return true };
    // "I can't read make the text bigger".
    if ["read", "say"].contains(&last) && plain.iter().any(|word| ["cant", "cannot", "barely", "hardly", "to"].contains(&word.as_str())) {
        return false;
    }
    let is_no = plain.iter().any(|word| ["not", "never", "dont", "nobody"].contains(&word.as_str()));
    // "It's time to lock the screen" and "I think you should restart" ask for it.
    // "I love you" is over.
    const ASKS: &[[&str; 2]] = &[
        ["time", "to"],
        ["you", "should"],
        ["you", "could"],
        ["can", "you"],
        ["could", "you"],
        ["would", "you"],
        ["will", "you"],
        ["love", "you"],
        ["thank", "you"],
    ];
    let asks = !is_no && ASKS.iter().any(|asks| plain.ends_with(&asks.map(String::from)));
    let is_short = order.len() == 1 || order.len() == 2 && ["now", "again"].contains(&phrase::plain(&order[1]).as_str());
    !asks && (LINKS.contains(&last) || OPEN.contains(&last) || end < plain.len() && OPEN.contains(&plain[plain.len() - 1].as_str()) || is_short && PLACES.contains(&last))
}

/// "That is close" and "my favorite song is pause": the last word is an order
/// anywhere else, and here it says how something is.
fn says_how_it_is(request: &str) -> bool {
    const LAST: &[&str] = &["close", "play", "pause", "mute", "lock", "skip", "stop", "restart"];
    let plain: Vec<String> = request.split_whitespace().map(|word| phrase::plain(close_edge(open_edge(word)))).collect();
    let has = |list: &[&str]| plain.iter().any(|word| list.contains(&word.as_str()));
    let is_one_sentence = !request.trim_end_matches(['.', '!', '?', ' ']).contains([',', '.', ';', '!', '?', ':']);
    let Some((last, before)) = plain.split_last() else { return false };
    let asks = before.first().is_none_or(|first| ORDERS.contains(&first.as_str())) || has(&["want", "need", "please", "can", "could", "would", "will", "lets", "whatever"]);
    is_one_sentence
        && !asks
        && LAST.contains(&last.as_str())
        && without_how_much(before)
            .last()
            .is_some_and(|is| LINKS.contains(&is.as_str()) || ["called", "named", "titled"].contains(&is.as_str()))
}

/// Two sentences without a mark between them: "it's too loud turn it down".
/// One of them has to be a remark, and the other one an order.
fn run_on(phrases: &[Phrase], request: &str, here: &Here) -> Read {
    const REMARKS: &[&str] = &[
        "its",
        "it's",
        "i",
        "i'm",
        "im",
        "the",
        "my",
        "there's",
        "theres",
        "this",
        "that's",
        "thats",
        "because",
        "cause",
        "cuz",
        "cant",
        "can't",
        "cannot",
        "bc",
        "cos",
        "coz",
        "since",
        "he's",
        "hes",
        "she's",
        "shes",
        "they're",
        "theyre",
        "we're",
        "someone",
        "someone's",
        "someones",
        "somebody",
        "somebody's",
        "people",
    ];
    const WHO: &[&str] = &["i", "he", "she", "we", "they", "it", "everyone", "everybody", "my", "the", "that", "this", "too", "so"];
    const THEY: &[&str] = &["i", "he", "she", "we", "they", "you"];
    // What an order ends with that no "I" goes on to describe.
    const ENDS: &[&str] = &[
        "on",
        "off",
        "up",
        "down",
        "bit",
        "little",
        "please",
        "pls",
        "me",
        "now",
        "back",
        "it",
        "this",
        "again",
        "louder",
        "quieter",
        "softer",
        "seconds",
        "secs",
        "sec",
        "minute",
        "minutes",
        "pause",
        "mute",
        "unmute",
        "skip",
        "next",
        "mic",
        "microphone",
        "volume",
        "sound",
        "1",
    ];
    // "Pause the music dad is asleep". Any word may start that.
    const IS: &[&str] = &["is", "are", "has", "keeps"];
    const WHICH: &[&str] = &["that", "that's", "thats", "which", "who"];
    const OPEN: &[&str] = &[
        "window",
        "windows",
        "app",
        "apps",
        "program",
        "programs",
        "tab",
        "one",
        "ones",
        "thing",
        "everything",
        "anything",
    ];
    const WHOM: &[&str] = &["mom", "mum", "dad", "baby", "everyone", "everybody", "someone", "somebody", "boss", "grandma", "grandpa"];
    const NOES: &[&str] = &["dont", "don't"];
    const JUST: &[&str] = &["just", "only", "instead", "rather"];
    let words: Vec<&str> = request.split(' ').collect();
    let low: Vec<String> = words.iter().map(|word| close_edge(word).to_lowercase()).collect();
    let mut loose = None;
    for at in 1..words.len() {
        let (before, after) = (words[..at].join(" "), words[at..].join(" "));
        let small = low[at].as_str();
        let told_first = at > 1 && [ORDERS, POLITE, MORE].iter().any(|list| list.contains(&small)) && is_remark(&before);
        let is = at + 2 < words.len() && IS.contains(&words[at + 1].to_lowercase().as_str());
        // "The song I liked yesterday", "the window I just opened" and "the window that is frozen" say which one.
        let says_which = THEY.contains(&small)
            && !["am", "are", "cant", "can't", "cannot", "need", "hate", "gotta"].contains(&words.get(at + 1).map_or("", |word| word).to_lowercase().as_str())
            && (words.len() - at < 4 || ["was", "were", "had", "just"].contains(&words[at + 1].to_lowercase().as_str()));
        let names_one = |at: usize| WHICH.contains(&low[at].as_str()) && OPEN.contains(&low[at - 1].as_str());
        let says_which = says_which || small == "whatever" || (at..words.len()).any(names_one);
        // "Pause button is broken" is about a button. "Mute mom is calling" has an order.
        let is = is && (at > 1 || WHOM.contains(&small));
        let told_first = told_first && !goes_on_in(&low[..at], &low[at..]);
        let told_last = at + 1 < words.len() && !says_which && (REMARKS.contains(&small) || is) && is_remark(&after);
        // "Close the window I opened" says which one. "Mute me I have to sneeze" says why.
        let is_done = small == "it" || ENDS.contains(&phrase::plain(close_edge(words[at - 1])).as_str());
        let told_last = told_last || is_done && parts(&before).len() == 1 && WHO.contains(&small) && (is_remark(&after) || is_aside(&after) || says_what_for(&after));
        // "I want to write open Obsidian". Only an opening is for that, see `several`.
        let told_aim = at > 2 && ["open", "start", "launch"].contains(&small) && says_what_for(&before);
        // "Don't close it just minimize it".
        // In "don't open Firefox" the order is the one that is forbidden.
        let is_order = [ORDERS, POLITE, MORE, JUST].iter().any(|list| list.contains(&small));
        let told_no = at > 2 && is_order && is_a_no(&before) || NOES.contains(&small) && is_a_no(&after);
        if told_first || told_last || told_aim || told_no {
            // Nothing is dropped with the remark, and the rest may be a list.
            match several(phrases, &[parts(&before), parts(&after)].concat(), here) {
                Read::No => {}
                read => return read,
            }
            // "Light mode is burning my eyes make it stop".
            if told_first && loose.is_none() && parts(request).len() == 1 {
                loose = beside_a_remark(phrases, "", &[before, after], here);
            }
        }
    }
    loose.map_or(Read::No, Read::One)
}

/// "Play some jazz on youtube" with the site in front, and the same for a search
/// of the web: where to look and what for. What to search for can only be the end
/// of a phrase.
fn searched(request: &str, here: &Here) -> Option<(&'static str, String)> {
    const SHOWS: &[&[&str]] = &[&["play"], &["play", "me"], &["watch"], &["i", "want", "to", "watch"], &["put", "on"]];
    const FINDS: &[&[&str]] = &[
        &["find"],
        &["find", "me"],
        &["show", "me"],
        &["look", "up"],
        &["look", "for"],
        &["search"],
        &["search", "me"],
        &["search", "for"],
        &["search", "up"],
        &["get", "me"],
        &["i", "want", "to", "find"],
        &["i", "need", "to", "find"],
    ];
    const WEB: &[&[&str]] = &[
        &["online"],
        &["on", "google"],
        &["on", "the", "web"],
        &["on", "the", "internet"],
        &["on", "the", "net"],
        &["with", "google"],
        &["in", "google"],
        &["using", "google"],
        &["in", "the", "web"],
        &["in", "the", "internet"],
        &["in", "internet"],
        &["in", "the", "net"],
    ];
    // In "who is online" it says how somebody is, and "find out" is one verb.
    const STATES: &[&str] = &[
        "is", "are", "was", "were", "be", "been", "am", "im", "go", "goes", "get", "gets", "come", "comes", "stay", "back", "not", "still",
    ];
    let words: Vec<&str> = request.split(' ').collect();
    let said: Vec<&str> = words.iter().map(|word| close_edge(open_edge(word))).collect();
    let (start, end) = without_courtesy(&said, BEHIND);
    let words = &words[start..end];
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(close_edge(word))).collect();
    let plain: Vec<&str> = plain.iter().map(String::as_str).collect();
    // "Wikipedia Alan Turing" and "stack overflow borrow checker".
    const PAGES: &[&[&str]] = &[&["wikipedia"], &["imdb"], &["stackoverflow"], &["stack", "overflow"], &["arch", "wiki"], &["archwiki"]];
    if let Some(page) = PAGES.iter().find(|page| plain.starts_with(page) && plain.len() > page.len()) {
        const SITE: &[&str] = &["page", "site", "website", "app", "please", "for", "is", "and", "or", "in", "on", "not", "open"];
        let text = words[page.len()..].join(" ");
        let is_text = !SITE.contains(&plain[page.len()]) && request::parts(&text).len() == 1;
        return is_text.then(|| ("the web", format!("{text} on {}", page.join(" "))));
    }
    // "Directions to the airport" and "show me the route to Utrecht".
    let way = plain
        .windows(2)
        .position(|two| ["directions", "route"].contains(&two[0]) && two[1] == "to")
        .filter(|at| *at < 5);
    if let Some(at) = way.filter(|at| at + 2 < plain.len()) {
        const LEADS: &[&str] = &[
            "show", "give", "get", "find", "me", "look", "up", "open", "the", "a", "i", "need", "want", "for", "search", "driving", "walking",
        ];
        let text = words[at + 2..].join(" ");
        let fits = plain[..at].iter().all(|word| LEADS.contains(word)) && request::parts(&text).len() == 1;
        return fits.then(|| ("the web", format!("{text} on google maps")));
    }
    // "Open the wikipedia page about bees".
    const ABOUT: &[&str] = &["about", "on", "for", "of"];
    let paged = plain.iter().position(|word| *word == "wikipedia").filter(|at| *at < 4);
    if let Some(at) =
        paged.filter(|at| plain.get(at + 1).is_some_and(|word| ["page", "article", "entry"].contains(word)) && plain.get(at + 2).is_some_and(|word| ABOUT.contains(word)))
    {
        const LEADS: &[&str] = &["open", "find", "show", "me", "get", "the", "a", "read", "go", "to", "up", "pull", "bring"];
        let text = words[at + 3..].join(" ");
        let fits = !text.is_empty() && plain[..at].iter().all(|word| LEADS.contains(word)) && request::parts(&text).len() == 1;
        return fits.then(|| ("the web", format!("{text} on wikipedia")));
    }
    // "Open youtube and search for jazz" is one search, and not one of the web.
    if let ["open", site @ ("youtube" | "google"), "and", rest @ ..] | ["go", "to", site @ ("youtube" | "google"), "and", rest @ ..] = &plain[..] {
        let verb = FINDS
            .iter()
            .chain(SHOWS.iter().filter(|_| *site == "youtube"))
            .filter(|verb| rest.len() > verb.len() && rest.starts_with(verb))
            .map(|verb| verb.len())
            .max()?;
        let text = words[words.len() - rest.len() + verb..].join(" ");
        let place = if *site == "youtube" { "youtube" } else { "the web" };
        return (request::parts(&text).len() == 1).then_some((place, text));
    }
    // "Search in google cheap flights" and "find pasta in youtube". The place may
    // come before what to look for and behind it, and many say "in" for "on".
    const IN: &[&str] = &["in", "on", "at", "with", "using", "through", "via"];
    const OWN: &[&str] = &["google", "web", "internet", "online", "net"];
    const OTHERS: &[&str] = &[
        "github",
        "gitlab",
        "stackoverflow",
        "imdb",
        "etsy",
        "aur",
        "archwiki",
        "arch wiki",
        "steam",
        "pinterest",
        "tiktok",
        "youtube music",
        "google maps",
        "google images",
        "spotify",
        "maps",
    ];
    let is_site = |site: &str| OTHERS.contains(&site) || matches!(slot::take(Slot::Site, &site.split(' ').collect::<Vec<_>>(), here), slot::Took::Yes(_));
    let without_the = |at: usize| at + usize::from(plain.get(at) == Some(&"the"));
    // "Go on ebay and search for a bike rack".
    let goes = [&["open"][..], &["go", "to"], &["go", "on"]].into_iter().find(|goes| plain.starts_with(goes));
    if let Some(from) = goes.map(|goes| without_the(goes.len())) {
        let and = (from + 1..from + 3).find(|at| plain.get(*at) == Some(&"and") && is_site(&plain[from..*at].join(" ")));
        let verb = |at: usize| {
            FINDS
                .iter()
                .filter(|verb| plain.len() > at + verb.len() && plain[at..].starts_with(verb))
                .map(|verb| verb.len())
                .max()
        };
        if let Some((and, verb)) = and.and_then(|and| Some((and, verb(and + 1)?))) {
            let text = words[and + 1 + verb..].join(" ");
            let site = words[from..and].join(" ");
            let is_one = request::parts(&text).len() == 1;
            return is_one.then(|| {
                if site.eq_ignore_ascii_case("youtube") {
                    ("youtube", text)
                } else {
                    ("the web", format!("{text} on {site}"))
                }
            });
        }
    }
    let verb = FINDS.iter().filter(|verb| plain.len() > verb.len() && plain.starts_with(verb)).map(|verb| verb.len()).max();
    if let Some(at) = verb.or((plain[0] == "look").then_some(1)).filter(|at| plain.get(*at).is_some_and(|word| IN.contains(word))) {
        let from = without_the(at + 1);
        let named = |to: &usize| plain.get(from..*to).is_some_and(|site| OWN.contains(&site.join(" ").as_str()) || is_site(&site.join(" ")));
        // With nothing behind the place, it is what to look for.
        if let Some(to) = (from + 1..=from + 2).rev().filter(|to| *to < plain.len()).find(named) {
            let site = plain[from..to].join(" ");
            let text = words[to + usize::from(["for", "about"].contains(&plain[to]))..].join(" ");
            let found = match site.as_str() {
                _ if text.is_empty() => None,
                // "Get me on the youtube page" wants the site itself.
                _ if ["site", "website", "page", "app"].contains(&text.as_str()) => None,
                "youtube" => Some(("youtube", text)),
                site if OWN.contains(&site) => Some(("the web", text)),
                // "Look at the map to see where the hospital is" wants the hospital.
                "map" | "maps" | "google maps" if text.starts_with("to ") => {
                    let what = ["to see where ", "to find out where ", "to check where ", "to find ", "to look for "];
                    let what = what.iter().find_map(|aim| text.strip_prefix(aim))?;
                    Some(("the web", format!("{} on google maps", what.strip_suffix(" is").unwrap_or(what))))
                }
                // "Look at Amazon to see what it costs" opens Amazon.
                _ if text.starts_with("to ") => return None,
                _ => Some(("the web", format!("{text} on {}", words[from..to].join(" ")))),
            };
            return found.filter(|(_, text)| request::parts(text).len() == 1);
        }
        if plain.starts_with(&["get", "me"]) && from < plain.len() && named(&plain.len()) {
            return None;
        }
    }
    if ["search", "check", "google"].contains(&plain[0]) {
        let from = without_the(1 + usize::from(plain.get(1) == Some(&"on")));
        let to = plain
            .iter()
            .position(|word| *word == "for")
            .filter(|to| *to + 1 < plain.len() && (from..from + 3).contains(to));
        let site = to.map(|to| plain[from..to].join(" "));
        let text = |to: usize| words[to + 1..].join(" ");
        let found = match (to, site.as_deref()) {
            (Some(to), Some("")) if plain[0] == "google" => Some(("the web", text(to))),
            (Some(to), Some("youtube")) => Some(("youtube", text(to))),
            (Some(to), Some(site)) if OWN.contains(&site) => Some(("the web", text(to))),
            (Some(to), Some(site)) if is_site(site) => Some(("the web", format!("{} on {}", text(to), words[from..to].join(" ")))),
            _ => None,
        };
        if let Some((place, text)) = found {
            return (request::parts(&text).len() == 1).then_some((place, text));
        }
    }
    // "On youtube search for jazz".
    if let ["on", "youtube", rest @ ..] = &plain[..] {
        let verb = FINDS.iter().filter(|verb| rest.len() > verb.len() && rest.starts_with(verb)).map(|verb| verb.len()).max()?;
        let text = words[2 + verb..].join(" ");
        return (request::parts(&text).len() == 1).then_some(("youtube", text));
    }
    let (place, long, video) = if matches!(plain[..], [.., "on" | "in" | "at", "youtube"]) {
        ("youtube", 2, true)
    } else {
        // In "find usb cables on amazon" the site is a part of what to look for.
        let on = plain.iter().rposition(|word| ["on", "in", "at"].contains(word)).filter(|on| *on + 1 < plain.len());
        let site = on.is_some_and(|on| is_site(&plain[without_the(on + 1)..].join(" "))).then_some(0);
        ("the web", WEB.iter().filter(|end| plain.ends_with(end)).map(|end| end.len()).max().or(site)?, false)
    };
    let text = &plain[..plain.len() - long];
    let verbs = FINDS.iter().chain(SHOWS.iter().filter(|_| video));
    let verb = verbs.filter(|verb| text.len() > verb.len() && text.starts_with(verb)).map(|verb| verb.len()).max()?;
    let is_state = plain.ends_with(&["online"]) && text.last().is_some_and(|word| STATES.contains(word));
    if is_state || text[verb] == "out" {
        return None;
    }
    let text = words[verb..text.len()].join(" ");
    // A list is more than one search.
    (request::parts(&text).len() == 1).then_some((place, text))
}

/// The parts of a request that may be a list. A new sentence starts one too,
/// and so does a reason: "it's dark, so turn the brightness up".
fn parts(request: &str) -> Vec<String> {
    const EVERY: &[&str] = &["everything", "all", "every", "everyone", "everybody", "anything", "nothing"];
    const IS: &[&str] = &[
        "is", "are", "was", "were", "been", "its", "im", "am", "thats", "whats", "looks", "feels", "seems", "not", "too",
    ];
    // Things of the windows that are never one thing side by side.
    const LOOKS: &[&str] = &["gaps", "borders", "animations", "shadows", "blur", "rounding", "transparency", "corners"];
    let is_no = |word: &str| ["no", "without"].contains(&phrase::plain(word).as_str());
    let end_part = |words: &mut Vec<String>| {
        if let Some(last) = words.last_mut().filter(|last| !last.ends_with(',') && !["and", "then", "&", "n"].contains(&last.as_str())) {
            last.push(',');
        }
    };
    // This is one look, and no black screen with the theme White.
    if request.to_lowercase().contains("black and white") {
        return vec![request.into()];
    }
    // "Movie time: sound up, notifications off".
    let request = match request.split_once(": ").filter(|(before, _)| is_short_aside(before)) {
        Some((before, rest)) => joined_by_and(&format!("{before}, {rest}")),
        None => joined_by_and(request),
    };
    let mut words: Vec<String> = Vec::new();
    for word in request.split(' ') {
        let small = word.to_lowercase();
        let reason = ["because", "cause", "cuz", "bc", "cos", "coz", "since"].contains(&small.as_str());
        // "It is so loud" goes on.
        // "Mute everything but Spotify" is no order to open it.
        let is_but = small == "but" && words.iter().any(|word| EVERY.contains(&phrase::plain(close_edge(word)).as_str()));
        let is_how = is_but || small == "so" && words.last().is_some_and(|word| IS.contains(&phrase::plain(word).as_str()));
        if reason || !is_how && ["so", "but"].contains(&small.as_str()) {
            if let Some(last) = words.last_mut() {
                last.push(',');
            }
            if !reason {
                continue;
            }
        }
        let before = words.last().map(|word| phrase::plain(close_edge(word)));
        match before.as_deref() {
            // "No gaps no borders", and "no gaps, borders or rounding".
            Some(_) if is_no(&words[0]) && ["no", "without"].contains(&small.as_str()) => end_part(&mut words),
            Some("no") => {}
            Some(_) if is_no(&words[0]) && ["or", "nor"].contains(&small.as_str()) => {
                end_part(&mut words);
                if !request.to_lowercase().split(' ').skip_while(|word| *word != small).nth(1).is_some_and(is_no) {
                    words.push("no".into());
                }
                continue;
            }
            // "Gaps borders and rounded corners off".
            Some(before) if LOOKS.contains(&before) && LOOKS.contains(&phrase::plain(close_edge(word)).as_str()) => end_part(&mut words),
            _ => {}
        }
        let bare = word.trim_end_matches(['.', '!', '?']);
        words.push(if bare.len() < word.len() && !bare.is_empty() { format!("{bare},") } else { word.into() });
    }
    // "Gaps, borders and round corners should all go".
    for go in [
        &["should", "all", "go"][..],
        &["should", "go"],
        &["should", "all", "be", "gone"],
        &["should", "be", "gone"],
        &["should", "all", "be", "off"],
    ] {
        let end: Vec<String> = words.iter().rev().take(go.len()).rev().map(|word| phrase::plain(close_edge(word))).collect();
        if words.len() > go.len() && end == go {
            words.truncate(words.len() - go.len());
            words.push("off".into());
            break;
        }
    }
    // "Gaps, borders, rounding all off".
    if let [.., all, end] = &words[..] {
        if all == "all" && ["on", "off"].contains(&end.as_str()) {
            words.remove(words.len() - 2);
        }
    }
    let is_list = |words: &[String]| request::parts(&words.join(" ")).len() > 1;
    let mut all = request::parts(&words.join(" "));
    // "And lock the screen after" only says that it is the last one.
    if let Some(last) = all.last_mut().filter(|_| is_list(&words)) {
        let end = [" after", " afterwards", " at the end", " at last"].iter().find_map(|end| last.strip_suffix(end));
        if let Some(short) = end.filter(|short| short.contains(' ')) {
            *last = short.into();
        }
    }
    // "No sound" alone says that the sound is broken. Beside "no popups" it is a wish.
    let small: Vec<String> = all.iter().map(|part| part.to_lowercase()).collect();
    if all.len() > 1 && small.iter().all(|part| part.starts_with("no ")) {
        for (part, _) in all
            .iter_mut()
            .zip(&small)
            .filter(|(_, small)| ["no sound", "no audio", "no sounds"].contains(&small.as_str()))
        {
            *part = "mute the sound".into();
        }
    }
    all
}

/// "I don't want gaps or borders" with the first words for each of them. Without
/// them the second would be something to have. `None` if that is not so.
fn for_each(request: &str) -> Option<String> {
    let small = request.split(' ').map(|word| phrase::plain(close_edge(word))).collect::<Vec<_>>().join(" ");
    let starts = ["neither", "no"].iter().chain(NO_WISHES).filter(|no| small.starts_with(&format!("{no} ")));
    let no = starts.max_by_key(|no| no.len())?;
    let words: Vec<&str> = request.split(' ').skip(no.split(' ').count()).collect();
    let is_or = |word: &str| ["or", "nor"].contains(&word) || !["no", "without"].contains(no) && word == "and";
    let things: Vec<String> = words
        .split(|word| is_or(word))
        .flat_map(|some| some.join(" ").split(", ").map(String::from).collect::<Vec<_>>())
        .collect();
    let is_order = |word: &str| {
        [ORDERS, MORE, WHEN, &["no", "not", "dont", "want", "it", "them"]]
            .iter()
            .any(|list| list.contains(&phrase::plain(word).as_str()))
    };
    // "No gaps, rounded corners" asks for the corners.
    let wants_round = |thing: &String| !words.iter().any(|word| is_or(word)) && ["round ", "rounded "].iter().any(|start| thing.to_lowercase().starts_with(start));
    // "No bar please, watching a movie" says why.
    let is_doing = |thing: &String| {
        thing
            .split(' ')
            .next()
            .is_some_and(|word| word.len() > 5 && word.ends_with("ing") && !["rounding", "floating"].contains(&word))
    };
    let fits = things.len() > 1
        && !things.iter().skip(1).any(is_doing)
        && !things.iter().skip(1).any(wants_round)
        && things
            .iter()
            .all(|thing| !thing.is_empty() && thing.split(' ').count() < 4 && !thing.split(' ').any(is_order));
    let no = if *no == "neither" { &"no" } else { no };
    fits.then(|| things.iter().map(|thing| format!("{no} {}", close_edge(thing))).collect::<Vec<_>>().join(", "))
}

/// "Remind me in 10 minutes to call mum and in an hour to leave" and "a timer for 5
/// minutes and one for 15" as a request for each of them. In one piece the second
/// time is a part of what to remind of. `None` if that is not so.
pub fn each_timed(request: &str) -> Option<Vec<String>> {
    const ONE: &[&str] = &["another", "one", "1", "a", "an", "second", "2nd", "third", "other", "the", "timer", "reminder", "also"];
    let parts = request::parts(request);
    let (first, others) = parts.split_first().filter(|(_, others)| !others.is_empty())?;
    if !cover::asks_for_a_reminder(first) {
        return None;
    }
    let is_digits = |word: &str| !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit());
    // "For 5" is a length too, and here it is the start of "for 5 minutes".
    let is_led = |words: &[&str]| words.first().is_some_and(|word| ["in", "for"].contains(&phrase::plain(word).as_str()));
    let length_at = |words: &[&str]| {
        let most = if is_led(words) { 0 } else { words.len().min(5) };
        (1..=most).rev().find(|long| matches!(timers::length(&words[..*long]), slot::Took::Yes(_)))
    };
    let said: Vec<&str> = first.split(' ').collect();
    // "Timers for 5, 10 and 15 minutes" has the unit once, at the end.
    if let (Some(number), Some((last, between))) = (said.last().filter(|word| is_digits(word)), others.split_last()) {
        let (digits, unit) = last.split_once(' ')?;
        let is_list = is_digits(digits) && between.iter().all(|part| is_digits(part)) && matches!(timers::length(&[digits, unit]), slot::Took::Yes(_));
        let all = [*number].into_iter().chain(between.iter().map(String::as_str)).chain([digits]);
        return is_list.then(|| all.map(|number| format!("set a timer for {number} {unit}")).collect());
    }
    let clock_at = |words: &[&str]| {
        (2..=words.len().min(4))
            .rev()
            .find(|long| words[0] == "at" && matches!(timers::clock(&words[1..*long]), slot::Took::Yes(_)))
    };
    let length = (0..said.len()).find_map(|at| length_at(&said[at..]).map(|long| &said[at..at + long]));
    if length.is_none() && !(0..said.len()).any(|at| clock_at(&said[at..]).is_some()) {
        return None;
    }
    let reminds = said.iter().any(|word| phrase::plain(word) == "remind");
    // "For 5" is a length as well, and its unit is the next word.
    let has_unit = |long: &usize, at: usize| !is_digits(said[at + long - 1]);
    let unit = (0..said.len())
        .find_map(|at| length_at(&said[at..]).filter(|long| has_unit(long, at)).map(|long| said[at + long - 1]))
        .map_or("minutes", |unit| unit.trim_start_matches(|c: char| c.is_ascii_digit()));
    let full = |part: &String| {
        let words: Vec<&str> = part.split(' ').collect();
        if let Some(long) = clock_at(&words).filter(|long| words.get(*long) == Some(&"to")) {
            return Some(format!("remind me {} {}", words[..long].join(" "), words[long..].join(" ")));
        }
        let small: Vec<String> = words.iter().map(|word| phrase::plain(word)).collect();
        let named = small.iter().take_while(|word| ONE.contains(&word.as_str())).count();
        let named = if small.get(named).is_some_and(|word| ["for", "in", "of"].contains(&word.as_str())) {
            named
        } else {
            0
        };
        let is_led = named > 0 || small[0] == "in";
        let rest = &words[if is_led { named + 1 } else { 0 }..];
        // "Buy 2 apples and 3 for Tom" is one reminder.
        let is_bare = || !reminds && small[0] != "in" && matches!(rest.get(1), None | Some(&("for" | "to")));
        let (length, rest) = match (length_at(rest), rest.first()) {
            (Some(long), _) => (rest[..long].join(" "), &rest[long..]),
            (None, Some(digits)) if is_digits(digits) && is_bare() => (format!("{digits} {unit}"), &rest[1..]),
            _ => return None,
        };
        // "And an hour later" says how long behind the first.
        if rest.first().is_some_and(|word| ["later", "after", "before", "more", "longer"].contains(word)) {
            return None;
        }
        let rest = rest.join(" ");
        Some(match rest.split(' ').next().unwrap_or_default() {
            "to" | "that" | "about" => format!("remind me in {length} {rest}"),
            "" => format!("set a timer for {length}"),
            "for" => format!("set a timer for {length} {rest}"),
            _ => format!("set a timer for {length} for {rest}"),
        })
    };
    let others = others.iter().map(full).collect::<Option<Vec<String>>>()?;
    Some([vec![first.clone()], others].concat())
}

/// "As well as" and the like as "and", and "both" left out.
fn joined_by_and(request: &str) -> String {
    const ANDS: &[&[&str]] = &[
        &["as", "well", "as"],
        &["along", "with"],
        &["together", "with"],
        &["in", "addition", "to"],
        &["followed", "by"],
        &["and", "after", "that"],
        &["and", "while", "youre", "at", "it"],
        &["and", "while", "you're", "at", "it"],
        &["while", "youre", "at", "it"],
        &["while", "you're", "at", "it"],
        &["and", "can", "you"],
        &["and", "could", "you"],
        &["and", "please"],
        &["oh", "and"],
        &["after", "that"],
        &["and", "then"],
        &["and", "also"],
        &["+"],
    ];
    let words: Vec<&str> = request.split(' ').collect();
    let small: Vec<String> = words.iter().map(|word| close_edge(word).to_lowercase()).collect();
    let small: Vec<&str> = small.iter().map(String::as_str).collect();
    let is_list = small.contains(&"and");
    let mut out: Vec<&str> = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let long = ANDS.iter().filter(|and| at > 0 && small[at..].starts_with(and)).map(|and| and.len()).max();
        match long {
            Some(long) => {
                out.push("and");
                at += long;
            }
            None => {
                if !(is_list && small[at] == "both") {
                    out.push(words[at]);
                }
                at += 1;
            }
        }
    }
    out.join(" ")
}

/// What the cards make of a request for one thing.
fn one(phrases: &[Phrase], request: &str, here: &Here) -> Read {
    held(phrases, request, here, Kind::May)
}

thread_local! {
    /// What `held` found for the request at hand. A list is taken apart in many
    /// ways, and most of its parts turn up in several of them.
    static SEEN: RefCell<Option<HashMap<(String, bool), Read>>> = const { RefCell::new(None) };
}

/// The same with only the `say` phrases, or with both kinds for `May`.
fn held(phrases: &[Phrase], request: &str, here: &Here, kind: Kind) -> Read {
    let key = (request.to_string(), kind == Kind::May);
    if let Some(read) = SEEN.with_borrow(|seen| seen.as_ref()?.get(&key).cloned()) {
        return read;
    }
    let read = held_anew(phrases, request, here, kind);
    SEEN.with_borrow_mut(|seen| seen.as_mut().map(|seen| seen.insert(key, read.clone())));
    read
}

fn held_anew(phrases: &[Phrase], request: &str, here: &Here, kind: Kind) -> Read {
    let words = words_of(request);
    if let Some(request) = toggled(&words, here) {
        return held(phrases, request, here, kind);
    }
    if is_weather(&words) {
        return Read::No;
    }
    if let Some(read) = measured(&words, here) {
        return read;
    }
    // "Dark mode?" may ask how it is. "Can you go dark?" does not.
    let asks = request.trim_end_matches(['"', '\'', ')', '!']).ends_with('?');
    let asks = asks && !words.windows(2).any(|pair| pair[1].eq_ignore_ascii_case("you"));
    let is_here = words.iter().any(|word| word.eq_ignore_ascii_case("here"));
    let ways = bare(&words);
    let said: Vec<Said> = ways.iter().map(|way| Said::new(way.words, here)).collect();
    let mut out = None;
    let slips = said.iter().map(Said::slips).max().unwrap_or(0);
    for mend in 0..=slips.min(phrase::SLIPS) {
        // Of two ways to take the courtesy, a clear order counts more.
        let mut likely: Option<Vec<Found>> = None;
        for (way, said) in ways.iter().zip(&said) {
            let mut found: Vec<Found> = Vec::new();
            // "Here" is courtesy behind most orders. Not when it says which windows go.
            let takes = |phrase: &&Phrase| phrase.kind <= kind && !(way.cuts && phrase.takes_text()) && !(is_here && phrase.card.id == "all.close");
            for phrase in phrase::starting(phrases, said, mend).into_iter().filter(takes) {
                for fits in phrase::every(phrase, said, mend) {
                    match fits {
                        Fits::Out(why) => {
                            out.get_or_insert(why);
                        }
                        Fits::Yes(fit) if is_a_plain_word(phrase, &fit, way.words, here) => {}
                        Fits::Yes(_) if is_of_an_app(phrase.card) && is_a_thing(way.words) => {}
                        Fits::Yes(fit) => add(&mut found, Found::new(phrase, fit, way.words.len(), asks)),
                    }
                }
            }
            // The panel is for what no card of its own sets here, and "4k" on a screen
            // without it is told and not looked up there.
            let is_last = |one: &Found| one.evidence == Evidence::Likely && ["panel.screen", "panel.sound"].contains(&one.card.id);
            if out.is_some() || !found.iter().all(is_last) {
                found.retain(|one| !is_last(one));
            }
            if found.iter().any(|one| one.evidence == Evidence::Whole) {
                return settle(found, here);
            }
            // "Screnshot" is near the name of a folder, and nearer to an order. A
            // name that was put right counts as a slip like any other.
            let waits = mend == 0 && slips > 0 && found.iter().all(|one| one.repaired);
            if !found.is_empty() && !waits {
                likely.get_or_insert(found);
            }
        }
        if let Some(found) = likely {
            return settle(found, here);
        }
        if let Some(why) = out {
            return Read::Out(why);
        }
    }
    by_how_much(phrases, request, here, kind)
}

/// "Turn up the volume 20", "mic to 80" and "half the gaps". See `level`.
fn by_how_much(phrases: &[Phrase], request: &str, here: &Here, kind: Kind) -> Read {
    let (id, value) = match level::read(request, here) {
        None => return Read::No,
        Some(level::Level::Out(why)) => return Read::Out(why),
        Some(level::Level::Near(order)) => {
            return match held(phrases, order, here, kind) {
                Read::One(reading) => Read::One(guessed(reading)),
                read => read,
            }
        }
        Some(level::Level::Card(id, value)) => (id, value),
    };
    let values = value.into_iter().map(|value| cards::Value { id: value.clone(), says: value });
    match cards::find(id).map(|card| cards::act(card, values.collect(), Evidence::Likely, here)) {
        Some(Ok(reading)) => Read::One(reading),
        Some(Err(why)) => Read::Out(why),
        None => Read::No,
    }
}

/// "It's freezing in here" is about the room. Without the last two words it is
/// about a window that hangs.
fn is_weather(words: &[&str]) -> bool {
    const FEELS: &[&str] = &["freezing", "cold", "hot", "warm", "boiling", "chilly", "stuffy", "roasting"];
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(word)).collect();
    let plain: Vec<&str> = plain.iter().map(String::as_str).collect();
    let is_place = [&["in", "here"][..], &["outside"], &["in", "this", "room"], &["today"]]
        .iter()
        .any(|end| plain.ends_with(end));
    is_place && plain.len() < 8 && ["its", "it", "im", "i", "so", "too"].contains(&plain[0]) && plain.iter().any(|word| FEELS.contains(word))
}

/// The words of a request without the punctuation around them.
pub fn words_of(request: &str) -> Vec<&str> {
    let is_sum = sums::has_brackets(request);
    let words = request.split(' ').map(|word| if is_sum { word } else { close_edge(open_edge(word)) });
    words.filter(|word| !word.is_empty()).collect()
}

/// A request with some of its courtesy taken off.
pub struct Bare<'a, 'b> {
    pub words: &'b [&'a str],
    /// Words are gone that could be the end of a text to search for.
    cuts: bool,
}

/// The words without the courtesy around them, then with less of it taken
/// off, for a request such as "search for thank you".
pub fn bare<'a, 'b>(words: &'b [&'a str]) -> Vec<Bare<'a, 'b>> {
    let (start, end) = without_courtesy(words, BEHIND);
    let (_, text_end) = without_courtesy(words, BEHIND_TEXT);
    let mut ways = vec![Bare {
        words: &words[start..end],
        cuts: end < text_end,
    }];
    for way in [&words[start..text_end], &words[start..], words] {
        if ways.last().is_some_and(|last| last.words.len() < way.len()) {
            ways.push(Bare { words: way, cuts: false });
        }
    }
    ways
}

/// What is said, each by the one of its words that is looked at first. These
/// lists are long, and every part of a request is held against them.
type ByWord = HashMap<&'static str, Vec<Vec<&'static str>>>;

fn by_word(list: &[&'static str], of: fn(&[&'static str]) -> &'static str) -> ByWord {
    let mut all = ByWord::new();
    for said in list.iter().map(|said| said.split(' ').collect::<Vec<_>>()) {
        all.entry(of(&said)).or_default().push(said);
    }
    all
}

/// Where a request starts and ends without the courtesy around it. `behind` is
/// what counts as courtesy at its end, `BEHIND` or `BEHIND_TEXT`.
fn without_courtesy(words: &[&str], behind: &[&str]) -> (usize, usize) {
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(word)).collect();
    let plain: Vec<&str> = plain.iter().map(String::as_str).collect();
    static LISTS: OnceLock<[ByWord; 3]> = OnceLock::new();
    let [front_words, back_words, text_words] = LISTS.get_or_init(|| {
        let first = |said: &[&'static str]| said[0];
        let last = |said: &[&'static str]| said[said.len() - 1];
        [by_word(BEFORE, first), by_word(BEHIND, last), by_word(BEHIND_TEXT, last)]
    });
    let back_words = if behind == BEHIND_TEXT { text_words } else { back_words };
    // How many words are courtesy at one end. Something has to be left.
    let count = |list: &ByWord, at: Option<&&str>, is: &dyn Fn(&[&str]) -> bool, all: usize| {
        let said = at.and_then(|word| list.get(word)).into_iter().flatten();
        said.filter(|said| said.len() < all && is(said)).map(|said| said.len()).max().unwrap_or(0)
    };
    let (mut start, mut end) = (0, words.len());
    loop {
        let left = &plain[start..end];
        let front = count(front_words, left.first(), &|said| left.starts_with(said), left.len());
        let front = front.max(Some(courtesy::front(left)).filter(|front| *front < left.len()).unwrap_or(0));
        let front = front.max(usize::from(
            matches!(left, [word, next, ..] if ALONE.contains(word) && *word != "no" && ORDERS.contains(next)),
        ));
        let back = count(back_words, left.last(), &|said| left.ends_with(said), left.len());
        if front > 0 {
            start += front;
        } else if back > 0 {
            end -= back;
        } else {
            return (start, end);
        }
    }
}

/// True for a part such as "sorry to bother you" or "hi there".
fn is_all_courtesy(part: &str) -> bool {
    let words: Vec<&str> = part.split(' ').collect();
    let (start, end) = without_courtesy(&words, BEHIND);
    let left: Vec<String> = words[start..end].iter().map(|word| phrase::plain(word)).collect();
    BEFORE.iter().chain(BEHIND).chain(ALONE).any(|said| left.iter().eq(said.split(' ')))
}

/// In "move the bar to the left and right" the "right" is the other side and no
/// courtesy. In "right, turn the bar off and the volume up" it is.
fn is_other_side(part: &str, parts: &[String]) -> bool {
    const SIDES: &[&str] = &["left", "top", "bottom"];
    let names_one = |other: &String| other.split(' ').any(|word| SIDES.contains(&phrase::plain(word).as_str()));
    phrase::plain(part) == "right" && parts.iter().take_while(|other| *other != part).any(names_one)
}

/// A card that fits.
struct Found {
    card: &'static cards::Card,
    fit: Fit,
    evidence: Evidence,
    /// A word of it was put right.
    repaired: bool,
    /// See `rank`.
    rank: (usize, usize),
}

impl Found {
    fn new(phrase: &Phrase, fit: Fit, words: usize, asks: bool) -> Found {
        let card = phrase.card;
        let asks = asks && !matches!(card.how, How::Tell(_));
        let whole = phrase.kind == Kind::Say && !fit.repaired && !asks;
        Found {
            card,
            evidence: if whole { Evidence::Whole } else { Evidence::Likely },
            // "Google Chrome" is one name, and no search for chrome.
            repaired: fit.repaired,
            rank: rank(card, if is_a_name(card, &fit) { 1 } else { words - fit.literal }),
            fit,
        }
    }
}

/// A list or a panel where somebody can look the answer up. A card that tells the
/// answer itself goes before it, as in "are my headphones connected".
pub fn only_shows(card: &cards::Card) -> bool {
    card.id.starts_with("panel.") || ["alerts.show", "reminders.show", "open.activity"].contains(&card.id)
}

/// Of two cards that fit, the one with the lower rank is meant. First comes how
/// many words are in slots, then how loose the loosest slot is.
pub fn rank(card: &cards::Card, in_slots: usize) -> (usize, usize) {
    let loose = |slot: &Slot| match slot {
        Slot::Folder => 0,
        Slot::App => 1,
        Slot::Site => 2,
        Slot::Text => 4,
        // The ones no other slot is taken for stand beside the themes.
        Slot::File | Slot::Theme | Slot::Font | Slot::Address | Slot::Side | Slot::Number { .. } | Slot::Percent { .. } => 3,
        Slot::Length
        | Slot::Clock
        | Slot::More
        | Slot::Size
        | Slot::Rate
        | Slot::Turn
        | Slot::Screen
        | Slot::Scale
        | Slot::Output
        | Slot::Input
        | Slot::City
        | Slot::Sum
        | Slot::When => 3,
        Slot::Reminder => 4,
    };
    (in_slots, card.slots.iter().map(|(_, slot)| loose(slot)).max().unwrap_or(0))
}

/// Two phrases of one card that fill it alike are one find. The better one counts.
fn add(all: &mut Vec<Found>, new: Found) {
    let same = |old: &Found| old.card.id == new.card.id && old.fit.values == new.fit.values;
    match all.iter_mut().find(|old| same(old)) {
        Some(old) => {
            old.evidence = old.evidence.max(new.evidence);
            old.rank = old.rank.min(new.rank);
        }
        None => all.push(new),
    }
}

/// The card that is meant, or the ones to ask about.
fn settle(mut found: Vec<Found>, here: &Here) -> Read {
    let told = found
        .iter()
        .filter(|one| matches!(one.card.how, How::Tell(_)) && !has_text(one.card))
        .map(|one| one.evidence)
        .max();
    found.retain(|one| !only_shows(one.card) || told.is_none_or(|told| told < one.evidence));
    let best = found.iter().map(|one| one.rank).min();
    found.retain(|one| Some(one.rank) == best);
    let mut readings = Vec::new();
    let mut why_not = None;
    for Found { card, fit, evidence, .. } in found {
        match cards::act(card, fit.values, evidence, here) {
            Ok(reading) => readings.push(reading),
            // Such as that the text is as big as it gets.
            Err(why) => why_not = why_not.or(Some(why)),
        }
    }
    match (readings.len(), why_not) {
        (1, None) => {
            let only = readings.remove(0);
            Read::One(opened_there(&only, here).unwrap_or(only))
        }
        // The other one that fits cannot run here.
        (1, Some(_)) => {
            let mut only = readings.remove(0);
            only.evidence = Evidence::Likely;
            Read::One(only)
        }
        (0, Some(why)) => Read::Out(why),
        (0, None) => Read::No,
        _ => there_or_new(&readings, here).map_or(Read::Which(readings), Read::One),
    }
}

/// "Bring up Spotify" means its window, or opens Spotify if it has none. With
/// something else in question it is for the user to say.
fn there_or_new(readings: &[Reading], here: &Here) -> Option<Reading> {
    let [one, other] = readings else { return None };
    let id = |reading: &Reading| reading.card.map_or("", |card| card.id);
    let (there, new) = match (id(one), id(other)) {
        ("focus.app", "open.app") => (one, other),
        ("open.app", "focus.app") => (other, one),
        _ => return None,
    };
    if there.values != new.values {
        return None;
    }
    Some(if has_no_window(there, here) { new.clone() } else { there.clone() })
}

/// Whether the app to go to is there and has no window.
fn has_no_window(there: &Reading, here: &Here) -> bool {
    let with: Vec<String> = there.values.iter().map(|value| value.id.clone()).collect();
    let plan = Deed::of("focus.app", &with, None).and_then(|deed| deed::plan(&deed, here.sys, here.paths));
    plan.is_ok_and(|plan| plan.already.is_some_and(|why| why.ends_with("is not open.")))
}

/// "Toggle full screen" is a request to leave it for a window that has it.
fn toggled(words: &[&str], here: &Here) -> Option<&'static str> {
    let text = words.join(" ").to_lowercase().replace('-', " ").replace("fullscreen", "full screen");
    if !matches!(text.trim_end_matches(" mode"), "toggle full screen" | "toggle the full screen") {
        return None;
    }
    let leaves = Deed::of("window.unfull", &[], None).and_then(|deed| deed::plan(&deed, here.sys, here.paths));
    Some(if leaves.is_ok_and(|plan| plan.already.is_none()) {
        "leave full screen"
    } else {
        "full screen"
    })
}

/// "Put Spotify on workspace 5" opens it there when it has no window to move, and
/// "bring Spotify here" opens it.
fn opened_there(reading: &Reading, here: &Here) -> Option<Reading> {
    let card = reading.card.filter(|card| ["app.to_ws", "app.here"].contains(&card.id))?;
    let with: Vec<String> = reading.values.iter().map(|value| value.id.clone()).collect();
    let deed = Deed::of(card.id, &with, None).ok()?;
    let is_closed = deed::plan(&deed, here.sys, here.paths).is_ok_and(|plan| plan.already.is_some_and(|why| why.ends_with(" is not open.")));
    let (app, number) = reading.values.split_first().filter(|_| is_closed)?;
    let act = |id: &str, values: &[cards::Value]| cards::act(cards::find(id)?, values.to_vec(), reading.evidence, here).ok();
    let open = act("open.app", std::slice::from_ref(app))?;
    if number.is_empty() {
        return Some(open);
    }
    let part = |reading: Reading| Part {
        reading,
        kind: Kind::Say,
        said: Vec::new(),
    };
    joined(vec![part(act("ws.go", number)?), part(open)])
}

/// A list is one plan when every part of it fits a card, or only says why.
fn several(phrases: &[Phrase], parts: &[String], here: &Here) -> Read {
    if parts.len() < 2 {
        return Read::No;
    }
    // "Thank you. Please stop the music."
    if parts.iter().any(|part| is_other_side(part, parts)) {
        return Read::Out(guard::BOTH_WAYS.into());
    }
    let says_nothing = |part: &String| is_all_courtesy(part) || is_about_the_room(part);
    let without: Vec<String> = parts.iter().filter(|part| !says_nothing(part)).cloned().collect();
    if without.len() < parts.len() {
        return match &without[..] {
            [] => Read::No,
            [only] => match one(phrases, only, here) {
                // "Tea, 4 minutes" asks for no day.
                Read::No => {
                    let plain: Vec<String> = only.split(' ').map(phrase::plain).collect();
                    let found = part_read(phrases, only, here).filter(|reading| !reads_too_much(&plain, reading));
                    found.map_or(Read::No, |reading| Read::One(guessed(reading)))
                }
                read => read,
            },
            parts => several(phrases, parts, here),
        };
    }
    if parts.iter().any(|part| is_a_no(part)) {
        return without_noes(phrases, parts, here);
    }
    // "Sound off but leave the screen" closes no app with the name Screen.
    if parts.iter().any(|part| leaves_a_thing(part)) {
        return without_what_stays(phrases, parts, here).map_or(Read::No, Read::One);
    }
    if let Some(reading) = without_what_stays(phrases, parts, here) {
        return Read::One(reading);
    }
    // "Workspace 3, the spreadsheet is there" says what the place is for.
    if let [order, why] = parts {
        let why = why.to_lowercase();
        let is_there = ["there", "there already", "in there", "on there", "on that one"]
            .iter()
            .any(|end| why.ends_with(&format!(" {end}")))
            && has_an_is(&why);
        match one(phrases, order, here) {
            Read::One(reading) if is_there && reading.card.is_some_and(|card| card.id.starts_with("ws.") || card.id == "open.folder") => {
                return Read::One(Reading {
                    evidence: Evidence::Likely,
                    ..reading
                })
            }
            _ => {}
        }
    }
    // "I don't need Steam any more, remove it" takes it off the computer.
    if let [remark, order] = parts {
        const GOES: &[&str] = &["remove it", "uninstall it", "delete it", "remove that", "uninstall that", "delete that"];
        let app = remark
            .split(' ')
            .find(|word| apps::is_known(&phrase::plain(word)))
            .filter(|_| GOES.contains(&order.to_lowercase().as_str()));
        if let Some(Read::One(reading)) = app.map(|app| one(phrases, &format!("uninstall {app}"), here)) {
            return Read::One(Reading {
                evidence: Evidence::Likely,
                ..reading
            });
        }
    }
    // "Suspend but keep the wifi on".
    let ends = |part: &String| matches!(one(phrases, part, here), Read::One(reading) if puts_out(&reading));
    if parts.iter().any(|part| is_to_stay(part)) && parts.iter().any(ends) {
        return Read::No;
    }
    // "Sound off but leave the screen" says it in fewer words.
    let (stay, others): (Vec<String>, Vec<String>) = parts.iter().cloned().partition(|part| leaves_it(part));
    if !stay.is_empty() && !parts.iter().any(|part| is_to_stay(part)) {
        const ALL: &[&str] = &["everything", "all", "every", "anything", "everyone"];
        let is_all = others.iter().any(|part| part.split(' ').any(|word| ALL.contains(&phrase::plain(word).as_str())));
        let read = match &others[..] {
            [] => Read::No,
            _ if is_all => Read::No,
            [order] => one(phrases, order, here),
            orders => listed(phrases, orders, here).map_or(Read::No, Read::One),
        };
        return match read {
            Read::One(reading) => Read::One(guessed(reading)),
            _ => Read::No,
        };
    }
    // "Log me out and shut down" is one end, and nobody can both sleep and shut down.
    if let Some(read) = two_ends(phrases, parts, here) {
        return read;
    }
    // "Too quiet in here, get the music going again" says why, and wants no more volume.
    if let [remark, order] = parts {
        let words = told_words(remark);
        let words: Vec<&str> = words.iter().map(String::as_str).filter(|word| !["in", "here", "way", "a", "bit"].contains(word)).collect();
        let is_quiet = matches!(words[..], ["too", "quiet" | "silent"] | ["its", "too", "quiet" | "silent"]);
        if let Some(reading) = is_quiet.then(|| part_read(phrases, order, here)).flatten() {
            if reading.card.is_some_and(|card| ["media.play", "open.music"].contains(&card.id)) {
                return Read::One(guessed(reading));
            }
        }
    }
    // "Too many windows, close this one".
    if let [remark, order] = parts {
        let words = told_words(remark);
        let words: Vec<&str> = words
            .iter()
            .map(String::as_str)
            .skip_while(|word| ["ok", "okay", "way", "far", "there", "are", "theres", "i", "have", "got"].contains(word))
            .collect();
        let is_many = matches!(words[..], ["too" | "so", "many", "windows" | "window" | "apps" | "programs" | "things", ..]) && words.len() < 6;
        let order = order.split(' ').map(phrase::plain).collect::<Vec<_>>().join(" ");
        if is_many && ["close this 1", "close this one", "close this", "close that 1", "close that one"].contains(&order.trim_end_matches(" please")) {
            if let Read::One(reading) = held(phrases, "close this window", here, Kind::Say) {
                return Read::One(guessed(reading));
            }
        }
    }
    // "This window I don't need any more, close" has the verb alone.
    if let [remark, order] = parts {
        let line = remark.split(' ').map(phrase::plain).collect::<Vec<_>>().join(" ");
        let verb = phrase::plain(order);
        let is_this = ["this window ", "this app ", "this program "].iter().any(|this| line.starts_with(this));
        if is_this && ["close", "minimize", "hide", "maximize", "float", "pin", "kill"].contains(&verb.as_str()) {
            if let Read::One(reading) = held(phrases, &format!("{verb} this window"), here, Kind::Say) {
                return Read::One(guessed(reading));
            }
        }
    }
    // "It's too bright and too quiet" has two things wrong.
    if let Some(wrong) = all_wrong(parts) {
        let each = |text: &String| match one(phrases, text, here) {
            Read::One(reading) => Some(reading),
            _ => reworded(phrases, text, here, &mut None).map(|(reading, _)| reading),
        };
        let part = |text: &String| {
            Some(Part {
                reading: each(text)?,
                kind: Kind::Say,
                said: text.split(' ').map(String::from).collect(),
            })
        };
        let read: Vec<Option<Part>> = wrong.iter().map(part).collect();
        let is_half = read.iter().any(Option::is_none);
        let mut read: Vec<Part> = read.into_iter().flatten().collect();
        // "The bar is too big and too bright" is half done by a darker screen.
        let reading = match read.len() {
            1 => read.pop().map(|one| one.reading),
            _ => joined(read),
        };
        if let Some(reading) = reading {
            return Read::One(if is_half { guessed(reading) } else { reading });
        }
    }
    // "The screen is all orange, put it back to normal" is about no window.
    if let [remark, order] = parts {
        let about = |reading: &Reading| reading.card.is_some_and(|card| !card.id.starts_with("window."));
        if is_back_to_normal(order) {
            if let Some(reading) = repeated(phrases, remark, order, here).filter(about) {
                return Read::One(reading);
            }
        }
    }
    if let Some(reading) = listed(phrases, parts, here) {
        return Read::One(reading);
    }
    // "Show the bar and the dock again" says "again" for both.
    if let Some((before, last)) = parts.split_last().and_then(|(last, before)| Some((before, last.strip_suffix(" again")?))) {
        let plays = |reading: &Reading| reading.actions.iter().any(|action| matches!(action, Action::Do { card, .. } if card.starts_with("media.")));
        if let Some(reading) = listed(phrases, &[before, &[last.to_string()]].concat(), here).filter(|reading| !plays(reading)) {
            return Read::One(reading);
        }
    }
    if let Some(reading) = framed(phrases, parts, here).and_then(|parts| listed(phrases, &parts, here)) {
        return Read::One(reading);
    }
    if let Some(reading) = put_there(phrases, parts, here) {
        return Read::One(reading);
    }
    // A part in other words, as the ones that fit: "I don't want the gaps".
    let fitting: Vec<String> = parts.iter().map(|part| fitting(phrases, part, here)).collect();
    // "Night light and dark mode please" wants both on.
    let is_bare = |part: &String| {
        part.split(' ').count() < 4
            && !part.split(' ').any(|word| {
                [ORDERS, MORE, &["no", "on", "off", "up", "down"]]
                    .iter()
                    .any(|list| list.contains(&phrase::plain(word).as_str()))
            })
    };
    let fitting: Vec<String> = if parts.iter().all(is_bare) {
        let on = |part: &String| Some(format!("turn on {part}")).filter(|full| one(phrases, part, here) == Read::No && held(phrases, full, here, Kind::Say) != Read::No);
        fitting.iter().map(|part| on(part).unwrap_or_else(|| part.clone())).collect()
    } else {
        fitting
    };
    if fitting != parts {
        if let Some(reading) = listed(phrases, &fitting, here) {
            return Read::One(reading);
        }
    }
    let parts = &fitting[..];
    if let Some(reading) = without_what_stays(phrases, parts, here) {
        return Read::One(reading);
    }
    if let Some(reading) = told_to_stop(phrases, parts, here) {
        return Read::One(reading);
    }
    // "I want to write something down, open Obsidian" says what for.
    // "I need to see the real colors" names one and wants none changed.
    let looks = |part: &str| {
        part.split(' ')
            .skip(2)
            .take(2)
            .any(|word| ["see", "hear", "read", "watch", "sleep", "focus", "concentrate", "think"].contains(&phrase::plain(word).as_str()))
    };
    let aims = |part: &str| says_what_for(part) && !is_remark(part) && (cover::names_nothing(part) || looks(part)) && one(phrases, part, here) == Read::No && !is_own_plan(part);
    let aimed: Vec<&String> = parts.iter().filter(|part| aims(part)).collect();
    let (remarks, orders): (Vec<&String>, Vec<&String>) = parts
        .iter()
        .partition(|part| is_remark(part) || aimed.contains(part) || is_aside(part) || is_own_plan(part) && one(phrases, part, here) == Read::No);
    if remarks.is_empty() || orders.is_empty() {
        return Read::No;
    }
    if let ([remark], [order]) = (&remarks[..], &orders[..]) {
        // In "Firefox and Spotify are slow" both are slow, and none is asked for.
        let is_name = held(phrases, order, here, Kind::Say) == Read::No && !order.contains(' ');
        if is_name && remark.split(' ').next().is_some_and(|word| apps::is_known(&phrase::plain(word))) {
            return Read::No;
        }
    }
    if let [order] = &orders[..] {
        if let Some(reading) = remarks.iter().find_map(|remark| repeated(phrases, remark, order, here)) {
            return Read::One(reading);
        }
    }
    if let ([remark], [order]) = (&remarks[..], &orders[..]) {
        // "Spotify is annoying, close it" is about its window, and not this one.
        let app = remark.split(' ').find(|word| apps::is_known(&phrase::plain(word)));
        if let Some(full) = app.and_then(|app| with_thing(order, app)) {
            let about = |card: Option<&cards::Card>| card.is_some_and(|card| card.things.iter().any(|thing| ["app", "window"].contains(thing)));
            let named = one(phrases, &full, here);
            if matches!(&named, Read::One(reading) if about(reading.card)) {
                return named;
            }
            if matches!(one(phrases, order, here), Read::One(reading) if about(reading.card)) {
                return Read::No;
            }
        }
        // "Everything is huge, make it smaller" is about no window.
        let all = with_thing(order, "everything").filter(|_| remark.to_lowercase().starts_with("everything "));
        let clear = |all: String| match held(phrases, &all, here, Kind::Say) {
            Read::One(reading) => Some(reading),
            _ => reworded(phrases, &all, here, &mut None).map(|(reading, _)| reading),
        };
        if let Some(reading) = all.and_then(clear) {
            return Read::One(Reading {
                evidence: Evidence::Likely,
                ..reading
            });
        }
    }
    // "It keeps staying on top, stop that" is about no music.
    if let Some(reading) = about_a_window(&parts.join(" "), here) {
        return Read::One(reading);
    }
    let orders: Vec<String> = orders.into_iter().cloned().collect();
    if let [order] = &orders[..] {
        if let Read::Out(why) = one(phrases, order, here) {
            return Read::Out(why);
        }
    }
    let read = match &orders[..] {
        [order] => one(phrases, order, here),
        orders => listed(phrases, orders, here).map_or(Read::No, Read::One),
    };
    // In "this song is too loud, kill it" the order alone names nothing. Then
    // what is said before tells what it is about.
    let says_it = |order: &String| !points(order) && one(phrases, order, here) != Read::No;
    let fits = |remark: &&String, card: Option<&cards::Card>| match card {
        // "This song" is what one hears, so it is about the sound as well.
        Some(card) if ["sound.", "media."].iter().any(|of| card.id.starts_with(of)) => !cover::names_another(&without_songs(&without_sleep(remark)), card),
        Some(card) => !cover::names_another(&without_sleep(remark), card),
        None => cover::names_nothing(&without_sleep(remark)) || needs_room(&with_its_is(remark)),
    };
    let read = match read {
        Read::One(reading) if orders.iter().all(says_it) || remarks.iter().all(|remark| fits(remark, reading.card)) => Read::One(Reading {
            evidence: Evidence::Likely,
            ..reading
        }),
        _ => Read::No,
    };
    // Only an app or a page is opened for something. Behind a clear order it is why:
    // "turn the volume up, I want to hear the lyrics".
    let opens = |read: &Read| matches!(read, Read::One(reading) if reading.card.is_some_and(is_an_opening));
    let is_whole = |order: &String, kind: Kind| matches!(held(phrases, order, here, kind), Read::One(reading) if reading.evidence == Evidence::Whole);
    let is_clear = |order: &String| is_whole(order, Kind::Say) || !points(order) && held(phrases, order, here, Kind::May) != Read::No;
    let is_why = orders.iter().all(is_clear) && matches!(&aimed[..], [why] if parts.last() == Some(*why) && !why.contains(|c: char| c.is_ascii_digit()));
    if !aimed.is_empty() && !opens(&read) && !is_why {
        return Read::No;
    }
    match (&remarks[..], &orders[..]) {
        // The last remark that names a thing is the one the order is about.
        (_, [order]) if read == Read::No => remarks.iter().rev().find_map(|remark| pointed(phrases, remark, order, here)).map_or(Read::No, Read::One),
        _ => read,
    }
}

fn has_an_is(part: &str) -> bool {
    part.split(' ')
        .any(|word| ["is", "are", "be", "its", "it's", "was", "were", "lives", "have"].contains(&word) || word.ends_with("'s"))
}

/// A computer that sleeps or is off keeps nothing going.
fn puts_out(reading: &Reading) -> bool {
    let is_system = |action: &Action| matches!(action, Action::Cmd { argv } if argv.iter().any(|word| word.contains("system.")));
    reading.actions.iter().any(is_system)
}

/// "Turn the screen off but leave the music on" without what stays as it is. `None`
/// if the order would touch that, because then it makes an exception.
fn without_what_stays(phrases: &[Phrase], parts: &[String], here: &Here) -> Option<Reading> {
    // "Leave the sound on" alone is an order, and next to another one it is what stays.
    const KEPT_ON: &[&str] = &["sound.unmute", "mic.unmute", "net.wifi_on"];
    let is_kept = |part: &String| match one(phrases, part, here) {
        Read::No => true,
        Read::One(reading) => reading.card.is_some_and(|card| KEPT_ON.contains(&card.id)),
        _ => false,
    };
    let (stays, orders): (Vec<&String>, Vec<&String>) = parts.iter().partition(|part| leaves_a_thing(part) || is_to_stay(part) && is_kept(part));
    if stays.is_empty() || orders.is_empty() {
        return None;
    }
    // These end or silence more than the thing they are named for.
    const WIDE: &[&str] = &["power.later", "close.", "plane.", "quiet.", "lock"];
    for order in &orders {
        let Read::One(reading) = one(phrases, order, here) else { return None };
        let card = reading.card?;
        // A theme brings its own wallpaper.
        let is_wide = WIDE.iter().any(|wide| card.id.starts_with(wide)) || card.things.contains(&"theme");
        // To mute the microphone leaves everything that one hears.
        let is_heard = |stay: &String| {
            ["sound", "speaker", "music", "audio", "song", "video", "podcast", "movie", "film", "call"]
                .iter()
                .any(|word| stay.contains(word))
        };
        let ends = puts_out(&reading);
        // "Close Firefox but keep Spotify" ends one of two apps.
        let is_app = |stay: &String| {
            stay.split(' ')
                .map(phrase::plain)
                .any(|word| apps::is_known(&word) && !order.split(' ').any(|said| phrase::plain(said) == word))
        };
        let is_other = |stay: &String| match card.id {
            "close.app" => is_app(stay),
            _ if card.id.starts_with("mic.") && is_heard(stay) => true,
            _ => !is_wide && !ends && !(card.things.contains(&"sound") && is_heard(stay)) && cover::names_another(stay, card),
        };
        if !stays.iter().all(|stay| is_other(stay)) {
            return None;
        }
    }
    let orders: Vec<String> = orders.into_iter().cloned().collect();
    let read = match &orders[..] {
        [order] => one(phrases, order, here),
        orders => listed(phrases, orders, here).map_or(Read::No, Read::One),
    };
    match read {
        Read::One(reading) => Some(Reading {
            evidence: Evidence::Likely,
            ..reading
        }),
        _ => None,
    }
}

/// True if a part of the request names what is left as it is: "keep the music
/// playing" and "but not the sound". What the reader then plans leaves that alone.
pub fn says_what_stays(request: &str) -> bool {
    let low = request.to_lowercase();
    low.contains(" but not ") || parts(request).iter().any(|part| is_to_stay(part) || is_a_no(part))
}

/// True for "leave the screen" and "keep the music", with nothing behind it.
fn leaves_a_thing(part: &str) -> bool {
    const THINGS: &[&str] = &[
        "screen",
        "display",
        "sound",
        "volume",
        "music",
        "brightness",
        "bar",
        "dock",
        "text",
        "wallpaper",
        "theme",
        "notifications",
    ];
    let words: Vec<String> = part
        .split(' ')
        .map(phrase::plain)
        .filter(|word| !["but", "just", "please", "the", "my"].contains(&word.as_str()))
        .collect();
    matches!(&words[..], [verb, thing] if ["leave", "keep"].contains(&verb.as_str()) && THINGS.contains(&thing.as_str()))
}

/// True for "keep the music playing", "leave the wifi on" and "the music stays on".
fn is_to_stay(part: &str) -> bool {
    const STATES: &[&str] = &["on", "playing", "running", "going", "alone", "open"];
    let words: Vec<String> = part
        .split(' ')
        .map(phrase::plain)
        .filter(|word| !["but", "just", "please", "still", "should", "can"].contains(&word.as_str()))
        .collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match &words[..] {
        ["keep" | "leave" | "let", thing @ .., state] if STATES.contains(state) => !thing.is_empty(),
        [thing @ .., "stays" | "stay" | "keeps", state] => !thing.is_empty() && STATES.contains(state),
        // "Hide the bar but keep the dock".
        ["keep" | "leave", "the" | "my", thing @ ..] => (1..3).contains(&thing.len()),
        ["keep" | "leave", app] => apps::is_known(app),
        _ => false,
    }
}

/// "The screen goes dark every time I read something, stop that": what is wrong and
/// when, and then only that it should end. The cure is the one for what is wrong.
fn told_to_stop(phrases: &[Phrase], parts: &[String], here: &Here) -> Option<Reading> {
    let (order, wrong) = parts.split_last().filter(|(_, wrong)| wrong.len() == 1)?;
    let verb = order.split(' ').map(phrase::plain).find(|word| word != "please")?;
    if !["stop", "fix"].contains(&verb.as_str()) {
        return None;
    }
    let words: Vec<&str> = wrong[0].split(' ').collect();
    let small: Vec<String> = words.iter().map(|word| phrase::plain(word)).collect();
    let is_when = |at: &usize| match small[*at].as_str() {
        "every" | "each" | "all" => small.get(at + 1).is_some_and(|word| word == "time" || word == "the"),
        word => ["whenever", "when", "while", "always"].contains(&word),
    };
    let at = (2..words.len()).find(is_when)?;
    let wrong = words[..at].join(" ");
    let plain: Vec<&str> = small[..at].iter().map(String::as_str).collect();
    let keeps = match &plain[..] {
        [thing @ .., "goes" | "gets" | "turns", how] if !thing.is_empty() => Some(format!("{} keeps going {how}", thing.join(" "))),
        _ => None,
    };
    [Some(wrong), keeps]
        .into_iter()
        .flatten()
        .filter(|wrong| !has_an_order(&wrong.split(' ').map(phrase::plain).collect::<Vec<_>>()))
        .find_map(|wrong| repeated(phrases, &wrong, order, here))
}

/// "The bus leaves in 20 minutes, set a timer for 15" has two times, and the order says
/// which one it is. "Timer 30 minutes, nap" says what it is for.
fn a_timer_beside(parts: &[String]) -> Option<Reading> {
    const RESTS: &[&str] = &["nap", "a nap", "power nap", "a power nap", "rest", "a rest"];
    let [first, then] = parts else { return None };
    let sets = |part: &String| part.split(' ').any(|word| phrase::plain(close_edge(word)) == "timer");
    if sets(first) && RESTS.contains(&then.to_lowercase().as_str()) {
        return remind::part(&format!("{first} for {then}"));
    }
    let words: Vec<String> = first.split(' ').map(phrase::plain).collect();
    let tells = is_about_to_start(&words) || is_remark(first) || is_aside(first);
    remind::part(then).filter(|_| sets(then) && tells && !sets(first))
}

/// A list of two ways to end the session. To log out is a part of the others. Which
/// of two others is meant is for the user to say.
fn two_ends(phrases: &[Phrase], parts: &[String], here: &Here) -> Option<Read> {
    const ENDS: &[&str] = &["shutdown", "restart", "sleep", "hibernate", "logout"];
    let [first, then] = parts else { return None };
    // "Time for bed" is why, and no order to sleep.
    let end = |part: &String| match one(phrases, part, here) {
        Read::One(reading) if !is_remark(part) && reading.card.is_some_and(|card| ENDS.contains(&card.id)) => Some(reading),
        _ => None,
    };
    let (first, then) = (end(first)?, end(then)?);
    let is = |reading: &Reading, id: &str| reading.card.is_some_and(|card| card.id == id);
    Some(match (is(&first, "logout"), is(&then, "logout")) {
        _ if first.card == then.card => Read::One(then),
        (true, _) => Read::One(then),
        (_, true) => Read::One(first),
        _ => Read::Which(vec![first, then]),
    })
}

/// "Leave the screen on" and "keep the rest as it is". "Leave full screen" is an order.
fn leaves_it(part: &str) -> bool {
    const ENDS: &[&str] = &["on", "alone", "open", "running", "there", "is", "be", "playing", "visible"];
    let words: Vec<String> = part
        .split(' ')
        .map(phrase::plain)
        .filter(|word| !["please", "but", "just"].contains(&word.as_str()))
        .collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let is_full = words.contains(&"full") || words.contains(&"fullscreen");
    match &words[..] {
        // "Ah no, leave it" takes the order back.
        ["leave", "it" | "them" | "that" | "this"] => false,
        // "The volume is fine but the screen is too bright".
        [thing @ .., "is" | "are", "fine" | "ok" | "okay" | "good" | "perfect" | "great"] => (1..4).contains(&thing.len()),
        ["leave", "the" | "my" | "it" | "them", ..] => !is_full,
        ["leave", _, .., last] => ENDS.contains(last) && !is_full,
        ["keep", "the" | "my" | "it" | "them", .., last] => ENDS.contains(last) && *last != "on" && *last != "open",
        // "Screen off, music stays on".
        [thing @ .., "stays" | "stay", last] => {
            (1..5).contains(&thing.len()) && ENDS.contains(last) && !thing.iter().any(|word| starts_an_order(word) || ["let", "sure", "want", "so", "that", "it"].contains(word))
        }
        _ => false,
    }
}

/// Parts that each say what is wrong, with what the later ones leave out: "it's too
/// bright and too quiet". `None` if one of them says something else.
fn all_wrong(parts: &[String]) -> Option<Vec<String>> {
    let wrong = |part: &String| {
        let words: Vec<String> = part.split(' ').map(phrase::plain).collect();
        match &words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            ["its", "too" | "so", how] | ["it", "is", "too" | "so", how] | ["too", how] => Some(format!("its too {how}")),
            [.., "is" | "are", "too" | "so", _] => Some(words.join(" ")),
            [thing @ .., "too", how] if thing.len() < 4 && !thing.iter().any(|word| starts_an_order(word)) => Some(format!("{} is too {how}", thing.join(" "))),
            _ => None,
        }
    };
    parts.iter().map(wrong).collect()
}

/// The words of a part that a card knows, for one that no card fits as it is.
fn fitting(phrases: &[Phrase], part: &str, here: &Here) -> String {
    if is_remark(part) || one(phrases, part, here) != Read::No {
        return part.into();
    }
    // "I need a browser" can be what the order behind it is for.
    let is_order = |text: &String| held(phrases, text, here, Kind::Say) != Read::No;
    // "Turn it down to like 30".
    let words: Vec<String> = part.split(' ').map(phrase::plain).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if let Some(text) = plainer(&words).map(|words| words.join(" ")).filter(|text| one(phrases, text, here) != Read::No) {
        return text;
    }
    let found = reworded(phrases, part, here, &mut None).map(|(_, text)| text);
    // "Swap to the headphones" in a list, see `values`.
    let value = || values::plainly(part, here).filter(|order| !order.guess).map(|order| order.text);
    found.filter(is_order).or_else(|| value().filter(is_order)).unwrap_or_else(|| part.into())
}

/// "Open Signal, then put it on workspace 4" goes there first, see `placed`.
fn put_there(phrases: &[Phrase], parts: &[String], here: &Here) -> Option<Reading> {
    let [open, put] = parts else { return None };
    let put: Vec<String> = put.split(' ').map(phrase::plain).collect();
    let put: Vec<&str> = put.iter().map(String::as_str).collect();
    let ["put" | "move" | "send" | "place" | "throw" | "stick", "it", "on" | "to" | "in" | "onto", place @ ..] = &put[..] else {
        return None;
    };
    // One that runs already has a window to move.
    let name = open.split_once(' ').filter(|(verb, _)| ["open", "start", "launch"].contains(&verb.to_lowercase().as_str()));
    let moved = name.map(|(_, name)| one(phrases, &format!("move {name} to {}", place.join(" ")), here));
    match moved {
        Some(Read::One(reading)) if reading.card.is_some_and(|card| card.id == "app.to_ws") => return Some(reading),
        _ => {}
    }
    let words: Vec<&str> = open.split(' ').chain(["on"]).chain(place.iter().copied()).collect();
    placed(phrases, &words, here)
}

/// True for an order that does not say what it is about. "Next one" is a song, a
/// wallpaper or a theme.
fn points(order: &str) -> bool {
    const ENDS: &[&str] = &["this", "that", "these", "those", "next", "another", "other"];
    // "One" is a number in plain words.
    const POINTS: &[&str] = &["it", "them", "1", "ones", "thing"];
    let words: Vec<String> = order.split(' ').map(phrase::plain).filter(|word| word != "please").collect();
    let ends = words.last().is_some_and(|last| ENDS.contains(&last.as_str()));
    ends || words.len() < 2 || words.iter().any(|word| POINTS.contains(&word.as_str()))
}

/// A remark without the words for windows and where they are. "Too many windows"
/// and "my desktop is a mess" are about nothing else. A tab is inside of one.
fn without_windows(part: &str) -> String {
    const WINDOWS: &[&str] = &["window", "windows", "apps", "programs", "desktop", "desktops", "workspace", "workspaces", "screen"];
    part.split(' ')
        .filter(|word| !WINDOWS.contains(&phrase::plain(word).as_str()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// True for "close this one", which is about what the user looks at. "It" is
/// whatever was named before.
fn points_here(order: &str) -> bool {
    let words: Vec<String> = order.split(' ').map(phrase::plain).collect();
    words.iter().any(|word| word == "this") && !words.iter().any(|word| ["it", "them", "these"].contains(&word.as_str()))
}

/// The "don't" in front of an order that forbids something.
fn forbidden(part: &str) -> Option<Vec<String>> {
    let words: Vec<String> = part
        .split(' ')
        .map(phrase::plain)
        .filter(|word| !["please", "but", "and"].contains(&word.as_str()))
        .collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match &words[..] {
        // "Volume at 30 and dont disturb" asks for quiet.
        ["do", "not", "disturb", ..] | ["dont", "disturb", ..] => None,
        ["dont", rest @ ..] | ["do", "not", rest @ ..] => Some(rest.iter().map(|word| String::from(*word)).collect()),
        _ => None,
    }
}

/// True for "don't close it" and "do not close this window". It forbids one thing
/// to what the rest is about, so the rest alone is what to do. "Don't mute
/// Discord" makes an exception, which is more than that.
fn is_a_no(part: &str) -> bool {
    const IT: &[&str] = &[
        "it",
        "this",
        "that",
        "them",
        "the",
        "window",
        "app",
        "off",
        "down",
        "up",
        "on",
        "away",
        "completely",
        "fully",
        "entirely",
    ];
    let is_it = |words: &[String]| words.last().is_none_or(|last| last != "the") && words.iter().all(|word| IT.contains(&word.as_str()));
    // "Do not ever" is half of a sentence, and "don't do it" takes an order back.
    let is_verb = |word: &String| word != "do" && !BETWEEN.contains(&word.as_str());
    forbidden(part).is_some_and(|rest| matches!(&rest[..], [verb, what @ ..] if is_verb(verb) && is_it(what)))
}

/// "Don't close it, just minimize it" without what it forbids. `No` if the rest
/// has the same verb, or comes to what was forbidden.
fn without_noes(phrases: &[Phrase], parts: &[String], here: &Here) -> Read {
    let (noes, orders): (Vec<String>, Vec<String>) = parts.iter().cloned().partition(|part| is_a_no(part));
    let noes: Vec<Vec<String>> = noes.iter().filter_map(|part| forbidden(part)).collect();
    let says = |verb: &String| orders.iter().any(|order| order.split(' ').any(|word| phrase::plain(word) == *verb));
    if noes.iter().any(|no| says(&no[0])) {
        return Read::No;
    }
    let read = match &orders[..] {
        [] => Read::No,
        [order] => one(phrases, order, here),
        orders => listed(phrases, orders, here).map_or(Read::No, Read::One),
    };
    let Read::One(reading) = read else { return Read::No };
    let is_it = |no: &Vec<String>| matches!(one(phrases, &no.join(" "), here), Read::One(other) if other.card == reading.card || other.actions == reading.actions);
    if noes.iter().any(is_it) {
        return Read::No;
    }
    Read::One(Reading {
        evidence: Evidence::Likely,
        ..reading
    })
}

/// "The mic is off, turn it on" says what "it" is. The order is read with that
/// in its place, if the first part names one thing and no more.
fn pointed(phrases: &[Phrase], remark: &str, order: &str, here: &Here) -> Option<Reading> {
    let full = with_named(order, &cover::only_thing(remark)?)?;
    if goes_off(remark) && order.to_lowercase().starts_with("stop ") {
        return None;
    }
    match held(phrases, &full, here, Kind::Say) {
        Read::One(reading) => Some(Reading {
            evidence: Evidence::Likely,
            ..reading
        }),
        _ => None,
    }
}

/// "Wi-Fi goes off all the time" tells what should not be.
fn goes_off(part: &str) -> bool {
    let words = told_words(part);
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    has(&["goes", "going", "turns", "turning", "switches", "switching", "shuts", "shutting", "keeps"]) && has(&["off", "away", "out", "disconnecting", "dropping", "cutting"])
}

/// What is wrong and then "fix it". It is the cure that the first part has a
/// card for. "Turn it off" has to go that way too.
fn repeated(phrases: &[Phrase], remark: &str, order: &str, here: &Here) -> Option<Reading> {
    let order: Vec<&str> = order.split(' ').collect();
    let order: Vec<String> = bare(&order)[0].words.iter().map(|word| phrase::plain(word)).collect();
    let (verb, rest) = order.split_first()?;
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    let way = match (verb.as_str(), &rest[..]) {
        _ if is_back_to_normal(&order.join(" ")) => None,
        ("make", ["it" | "that" | "this", "stop"]) => None,
        ("fix" | "change", ["it" | "that" | "this"]) => None,
        // "The screen keeps going dark, stop that" is to keep it on.
        ("stop", ["it" | "that" | "this"]) => None,
        ("turn" | "switch", ["it" | "that" | "this", "off"]) => Some(Way::Off),
        // "It's too loud, could you lower it".
        ("lower" | "reduce" | "decrease" | "dim", ["it" | "that" | "this", ..]) => Some(Way::Down),
        ("raise" | "increase" | "boost" | "bump" | "enlarge" | "crank" | "pump", ["it" | "that" | "this", ..]) => Some(Way::Up),
        // "The text is tiny, make it bigger".
        ("make", ["it" | "that" | "this" | "them", .., "bigger" | "larger" | "louder" | "brighter" | "higher" | "faster" | "big" | "large" | "readable"]) => Some(Way::Up),
        ("make", ["it" | "that" | "this" | "them", .., "smaller" | "quieter" | "softer" | "darker" | "dimmer" | "lower" | "slower" | "small"]) => Some(Way::Down),
        ("shrink", ["it" | "that" | "this"]) => Some(Way::Down),
        ("do", ["something"] | ["something", "about", "it" | "that" | "this"]) | ("fix" | "help", []) | ("solve" | "sort", ["it" | "that" | "this", ..]) => None,
        ("get", ["rid", "of", "it" | "that" | "them"]) | ("remove" | "hide", ["it" | "that" | "them"]) => Some(Way::Off),
        ("turn" | "bring" | "put", ["it" | "that" | "this", "down", ..] | ["down"]) => Some(Way::Down),
        ("turn" | "bring" | "put", ["it" | "that" | "this", "up", ..] | ["up"]) => Some(Way::Up),
        // "Firefox is frozen, kill it".
        ("close" | "quit" | "kill", ["it" | "that"]) => Some(Way::Close),
        // "Where did the bar go, bring it back".
        ("bring" | "put" | "get", ["it" | "them", "back"]) | ("show", ["it" | "them"]) => Some(Way::On),
        _ => return None,
    };
    // "The screen goes black after a few minutes" says how often.
    const OFTEN: &[&str] = &[
        " after a few minutes",
        " after a while",
        " every few minutes",
        " after some minutes",
        " after some time",
        " all the time",
        " constantly",
        " every time",
        " by itself",
        " on its own",
        " when i read",
        " while i read",
    ];
    let remark = OFTEN.iter().find_map(|often| remark.strip_suffix(often)).unwrap_or(remark);
    let reading = match one(phrases, remark, here) {
        Read::One(reading) => reading,
        _ => reworded(phrases, remark, here, &mut None)?.0,
    };
    // "This song is annoying, make it stop" is no order for the next one.
    if rest == ["it", "stop"] && reading.card.is_some_and(|card| card.id.starts_with("media.")) {
        return None;
    }
    if goes_off(remark) && reading.card.is_some_and(|card| card.way == Way::Off) {
        return None;
    }
    let fits = reading
        .card
        .is_some_and(|card| way.is_none_or(|way| card.way == way || way == Way::On && card.way == Way::Show));
    fits.then_some(Reading {
        evidence: Evidence::Likely,
        ..reading
    })
}

/// "Put it back to normal" and "make that normal again".
fn is_back_to_normal(order: &str) -> bool {
    let order: Vec<&str> = order.split(' ').collect();
    let order: Vec<String> = bare(&order)[0].words.iter().map(|word| phrase::plain(word)).collect();
    let words: Vec<&str> = order.iter().map(String::as_str).filter(|word| !["back", "again", "to"].contains(word)).collect();
    matches!(words[..], ["put" | "make" | "get" | "bring" | "turn" | "set" | "change", "it" | "that" | "this", "normal"])
}

/// True for a part that says what the user is about to do.
fn says_what_for(part: &str) -> bool {
    const STARTS: &[&str] = &[
        "i want to ",
        "i wanna ",
        "i need to ",
        "i have to ",
        "i would like to ",
        "id like to ",
        "i should like to ",
        "i would love to ",
        "i shall ",
        "i will ",
        "ill ",
        "im going to ",
        "im about to ",
        "i am going to ",
        "i am about to ",
        "about to ",
        "time to ",
        "lets ",
        "want to ",
        "wanna ",
        "need to ",
        "gotta ",
        "have to ",
        "got to ",
        "trying to ",
        "im trying to ",
    ];
    let line = part.split(' ').map(phrase::plain).collect::<Vec<_>>().join(" ");
    STARTS.iter().any(|start| line.starts_with(start))
}

/// True for what the user is about to do, and not the computer: "I will sleep", "I
/// need to check photos". Beside a clear order it is why.
fn is_own_plan(part: &str) -> bool {
    const WILL: &[&str] = &["i will ", "ill ", "i am going to ", "im going to ", "im about to ", "i am about to "];
    const MUST: &[&str] = &["i need to ", "i have to ", "i want to ", "i must ", "i gotta ", "i wanna "];
    const SELF: &[&str] = &[
        "sleep",
        "rest",
        "nap",
        "eat",
        "work",
        "study",
        "focus",
        "concentrate",
        "think",
        "talk",
        "present",
        "relax",
        "cook",
        "shower",
        "sing",
        "practice",
        "practise",
    ];
    const LOOKS: &[&str] = &["go", "leave", "check", "see", "look", "read", "watch", "hear", "listen", "finish", "judge", "compare"];
    let line = part.split(' ').map(phrase::plain).collect::<Vec<_>>().join(" ");
    let does = |starts: &[&str], verbs: &[&str]| {
        let rest = starts.iter().find_map(|start| line.strip_prefix(start));
        rest.and_then(|rest| rest.split(' ').next()).is_some_and(|verb| verbs.contains(&verb))
    };
    let looks = || (does(WILL, LOOKS) || does(MUST, LOOKS)) && cover::names_nothing(&line);
    line.split(' ').count() < 9 && (does(WILL, SELF) || does(MUST, SELF) || looks())
}

/// True for a part of a list that is only why the user asks for the rest. "My head
/// hurts" alone asks for the night light. In "mute the sound, my head hurts" it
/// does not. "I'm done with Spotify, open Steam" names what to close.
fn is_reason(part: &Part) -> bool {
    const PEACE: &[&str] = &["focus", "concentrate", "quiet", "silence", "peace"];
    const WANTS: &[&str] = &["i need ", "i want ", "i have to ", "id like ", "i would like ", "time to "];
    let line = part.said.iter().map(|word| phrase::plain(word)).collect::<Vec<_>>().join(" ");
    let wants_peace = || WANTS.iter().any(|start| line.starts_with(start)) && line.split(' ').any(|word| PEACE.contains(&word));
    part.kind == Kind::May && part.reading.values.is_empty() && (is_remark(&line) || wants_peace()) || opens_for_no_order(part, &line)
}

/// "I need to check photos" and "editing pictures" alone open something for it. Next to
/// an order they are why it is given, unless they say to open something.
fn opens_for_no_order(part: &Part, line: &str) -> bool {
    const OPENS: &[&str] = &[
        "open", "start", "launch", "run", "go", "switch", "play", "listen", "hear", "search", "google", "find", "visit", "put", "get", "have", "use",
    ];
    const DOES: &[&str] = &[
        "editing",
        "checking",
        "reading",
        "writing",
        "watching",
        "drawing",
        "sorting",
        "looking",
        "working",
        "answering",
        "browsing",
    ];
    let words: Vec<&str> = line.split(' ').collect();
    let is_doing = DOES.contains(&words[0]) && words.len() > 1;
    // "Open Steam, I want to play" plays no music, and "Bluetooth off, I need to save
    // battery" has its order.
    if says_what_for(line) && (line.ends_with(" play") || line.contains(" save ") && ["battery", "power"].contains(words.last().unwrap_or(&""))) {
        return true;
    }
    part.reading.card.is_some_and(is_an_opening) && (is_doing || says_what_for(line)) && !words.iter().any(|word| OPENS.contains(word))
}

/// The words of a remark, with "battery's" as "battery is".
fn with_its_is(part: &str) -> Vec<String> {
    const OWN: &[&str] = &[
        "it", "that", "there", "let", "what", "where", "who", "he", "she", "someone", "somebody", "everyone", "mom", "mum", "dad",
    ];
    let words = part.split(' ').filter(|word| !word.is_empty());
    let long = words.flat_map(|word| match word.strip_suffix("'s").or_else(|| word.strip_suffix("\u{2019}s")) {
        Some(whose) if !OWN.contains(&whose.to_lowercase().as_str()) => vec![phrase::plain(whose), "is".into()],
        _ => vec![phrase::plain(word)],
    });
    long.collect()
}

/// A wish, a time or a condition has one of these.
const MORE_THAN_A_REMARK: &[&str] = &[
    "want", "wanna", "need", "wish", "should", "must", "like", "when", "whenever", "if", "until", "till", "unless", "except", "only", "instead", "before", "after", "while",
    "every", "always", "never", "again", "please", "later", "tomorrow", "tonight", "once",
];

/// "I need the memory" is why something is to be closed.
fn needs_room(words: &[String]) -> bool {
    const SCARCE: &[&str] = &["ram", "memory", "space", "room", "cpu", "bandwidth", "peace", "rest", "practice", "money"];
    let needs = match words {
        [first, ..] if first == "need" => true,
        [first, next, ..] => first == "i" && ["need", "want"].contains(&next.as_str()),
        _ => false,
    };
    needs && words.len() < 6 && words.last().is_some_and(|last| SCARCE.contains(&last.as_str()))
}

/// True for a part that is no remark but the end of an order: "I was joking".
fn takes_it_back(part: &str) -> bool {
    let words: Vec<String> = part.split(' ').map(phrase::plain).filter(|word| !word.is_empty()).collect();
    guard::takes_back(&words.iter().map(String::as_str).collect::<Vec<_>>()).is_some()
}

/// True for a part that says how things are and asks for nothing: "I have a
/// mouse", "it's too dark". A wish, a time or a condition is more than that.
fn is_remark(part: &str) -> bool {
    const STARTS: &[&str] = &[
        "its",
        "it is",
        "it looks",
        "it feels",
        "it hurts",
        "this is",
        "that is",
        "thats",
        "theres",
        "there is",
        "there are",
        "im",
        "i am",
        "ive",
        "i have",
        "i forgot",
        "i lost",
        "i cant",
        "i cannot",
        "cant",
        "cannot",
        "i find",
        "i dont care",
        "i do not care",
        "i dont like",
        "i do not like",
        "i dont need",
        "i do not need",
        "i no longer",
        "i missed",
        "i shall be",
        "i will be",
        "ill be",
        "i was",
        "i keep",
        "i just",
        "we are",
        "theyre",
        "they are",
        "going to bed",
        "going to sleep",
        "about to sleep",
        "gotta go",
        "got to go",
        "have to go",
        "need to go",
        "done for",
        "time for",
        "time to sleep",
        "its time",
        "bedtime",
        "going out",
        "going home",
        "leaving",
        "this one",
        "this ones",
        "that one",
        "that ones",
        "i can barely",
        "i can hardly",
        "i dont have",
        "i hate",
        "i think",
        "im going",
        "someone",
        "someones",
        "somebody",
        "somebodys",
        "people",
        "they can",
        "they cant",
        "where did",
        "where is",
        "wheres",
        "what happened to",
        "goodnight",
        "good night",
        "good morning",
        "good evening",
        "bye",
        "goodbye",
        "because",
        "cause",
        "cuz",
        "bc",
        "cos",
        "coz",
        "since",
        "hes",
        "shes",
        "nothing",
        "no one",
        "nobody",
    ];
    const SAYS: &[&str] = &[
        "made",
        "changed",
        "pressed",
        "hit",
        "moved",
        "did",
        "messed",
        "clicked",
        "pulled",
        "made",
        "muted",
        "can",
        "keep",
        "sucks",
        "stinks",
        "starts",
        "started",
        "ends",
        "ended",
        "is",
        "are",
        "isnt",
        "arent",
        "was",
        "looks",
        "look",
        "seems",
        "feels",
        "keeps",
        "wont",
        "doesnt",
        "dont",
        "stopped",
        "sounds",
        "hurt",
        "hurts",
        "has",
        "broke",
        "died",
        "froze",
        "crashed",
        "rang",
        "rings",
        "came",
        "comes",
        "called",
        "calls",
        "left",
        "woke",
        "wants",
        "needs",
        "went",
        "goes",
        "got",
        "gets",
        "turned",
        "disappeared",
        "vanished",
        "jumped",
        "fell",
    ];
    const ASKS: &[&str] = &["what", "whats", "which", "who", "whose", "where", "when", "why", "how", "is", "are", "if"];
    let words = with_its_is(part);
    // "I changed my mind" takes the order back.
    if words.iter().any(|word| word == "changed") && words.iter().any(|word| word == "mind") || takes_it_back(part) {
        return false;
    }
    // Nobody left in "bar left, gaps 5".
    if matches!(
        words.iter().map(String::as_str).collect::<Vec<_>>()[..],
        [.., "bar" | "taskbar" | "panel" | "dock" | "window", "left"]
    ) {
        return false;
    }
    if needs_room(&words) {
        return true;
    }
    // "I need a break" wants nothing that is here.
    if words.join(" ").starts_with("i need ") && words.len() < 6 && cover::names_nothing(part) && !has_an_order(&words) && !words.last().is_some_and(|word| apps::is_known(word)) {
        return ["a", "an", "some", "to", "more", "the", "my", "it"].contains(&words[2].as_str());
    }
    // "Make room, close Obsidian" says why.
    if matches!(
        words.iter().map(String::as_str).collect::<Vec<_>>()[..],
        ["make" | "free", "up" | "some" | "more", "room" | "space" | "memory"] | ["make", "room" | "space"]
    ) {
        return true;
    }
    // "I like this song" is no wish, and neither is "I don't need it".
    match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["i", "like" | "love", ..] | ["love" | "loving", "this", ..] if words.len() < 8 && !has_an_order(&words) && !words.iter().any(|word| WHEN.contains(&word.as_str())) => {
            return true
        }
        // "So I can sleep" is what the order is for.
        ["i" | "we" | "he" | "she" | "they" | "people" | "everyone", "can", next, ..]
            if !["barely", "hardly"].contains(&next) && !has_an_order(&words) && !words.iter().any(|word| WHEN.contains(&word.as_str())) =>
        {
            return true
        }
        // "They want it again" is why the order is given.
        [who, ..] if wants_for(who, &words) && cover::names_nothing(&without_songs(part)) => return true,
        ["heard" | "seen" | "had" | "sick" | "tired" | "bored", "it" | "this" | "that" | "them" | "enough" | "of", ..]
            if words.len() < 9 && !has_an_order(&words) && cover::names_nothing(&without_songs(part)) =>
        {
            return true
        }
        // "Ugh, the glare".
        ["ugh" | "argh" | "ouch" | "ow" | "oof" | "damn" | "dang" | "jeez" | "yikes" | "gosh" | "wow", _, ..]
            if words.len() < 6 && !has_an_order(&words[1..]) && cover::names_nothing(part) =>
        {
            return true
        }
        // "Pause and lock, lunch time".
        [.., last] if is_time_for(last, &words) && cover::names_nothing(part) => return true,
        ["i", "dont", "need", "it" | "that" | "this", ..] if words.len() < 9 && !has_an_order(&words) && !words.iter().any(|word| WHEN.contains(&word.as_str())) => return true,
        _ => {}
    }
    // "Battery is at 10, save power".
    let small: Vec<&str> = words.iter().map(String::as_str).filter(|word| !["the", "my", "only", "percent"].contains(word)).collect();
    if let ["battery", "is" | "at", number] | ["battery", "is", "at" | "down" | "under" | "below", number] = small[..] {
        return number.trim_end_matches('%').bytes().all(|byte| byte.is_ascii_digit());
    }
    if part.contains(|c: char| c.is_ascii_digit()) || words.iter().any(|word| MORE_THAN_A_REMARK.contains(&word.as_str())) || has_an_order(&words) {
        return false;
    }
    // "Change the layout so this is below" says how it should be.
    if matches!(words.last().map_or("", String::as_str), "below" | "above" | "underneath" | "beside" | "stacked") {
        return false;
    }
    if is_about_somebody(&words) && cover::names_nothing(part) {
        return true;
    }
    let text = format!("{} ", words.join(" "));
    let starts = STARTS.iter().any(|start| text.starts_with(&format!("{start} ")));
    let first = words.first().map_or("", String::as_str);
    // "Phone is ringing". In "what is" and "where is" it is a question.
    let is = words
        .get(1)
        .is_some_and(|word| ["is", "are", "isnt", "arent", "has", "keeps", "wont"].contains(&word.as_str()));
    // "Delivery guy is at the door".
    let is_later = || {
        let at = (2..words.len().min(5)).find(|at| ["is", "are", "has", "keeps"].contains(&words[*at].as_str()));
        at.is_some_and(|at| at + 1 < words.len() && !MORE.contains(&first) && !POLITE.contains(&first) && cover::names_nothing(&words[..at].join(" ")))
    };
    let tells = (is || is_later()) && !ASKS.contains(&first) && !ORDERS.contains(&first);
    let says = ["the", "my", "this", "that", "these", "everything"].contains(&first)
        || (!cover::names_nothing(first) || apps::is_known(first)) && !ORDERS.contains(&first) && !MORE.contains(&first);
    // "The left" in "close the one on the left" is a side.
    let told = |(at, word): (usize, &String)| SAYS.contains(&word.as_str()) && !(word == "left" && ["the", "to", "my", "far"].contains(&words[at - 1].as_str()));
    // "The colors in the deck look orange" has its verb further on. What is said of a
    // window or its text is for the rules on those.
    const OPENED: &[&str] = &["window", "windows", "app", "program", "terminal", "browser", "text", "letters", "writing", "font", "1"];
    let is_long = words.len() > 6
        && ["in", "on", "of", "from"].iter().any(|link| words[..4].iter().any(|word| word == link))
        && !words[..5].iter().any(|word| OPENED.contains(&word.as_str()));
    let far = if is_long { 6 } else { 4 };
    starts || tells || says && words.iter().enumerate().skip(1).take(far).any(told)
}

/// True for "they want it again" and "my daughter needs to sleep". With "the other
/// one" or "louder" it says more about the order.
fn wants_for(who: &str, words: &[String]) -> bool {
    const WHO: &[&str] = &["they", "he", "she", "everyone", "everybody", "people", "someone", "somebody"];
    const WHOSE: &[&str] = &["my", "our", "his", "her", "the"];
    const WANTS: &[&str] = &["want", "wants", "need", "needs", "like", "likes", "love", "loves", "hate", "hates"];
    const MORE: &[&str] = &[
        "other",
        "another",
        "different",
        "instead",
        "only",
        "1",
        "else",
        "off",
        "on",
        "up",
        "down",
        "back",
        "too",
        "also",
        "not",
        "never",
        "dont",
        "new",
        "next",
    ];
    let at = usize::from(!WHO.contains(&who));
    let wants = (WHO.contains(&who) || WHOSE.contains(&who)) && words.get(at + 1).is_some_and(|word| WANTS.contains(&word.as_str()));
    let is_more =
        |word: &String| MORE.contains(&word.as_str()) || WHEN.contains(&word.as_str()) || word.len() > 4 && word.ends_with("er") || word.contains(|c: char| c.is_ascii_digit());
    wants && words.len() < 9 && !has_an_order(words) && !words.iter().any(is_more)
}

/// True for "lunch time", "nap time" and "naptime".
fn is_time_for(last: &str, words: &[String]) -> bool {
    const WHICH: &[&str] = &[
        "what", "whats", "which", "this", "that", "next", "last", "any", "every", "some", "long", "first", "the", "real", "same", "screen", "each", "all", "more", "no",
    ];
    const WHOLE: &[&str] = &["lunchtime", "naptime", "bedtime", "dinnertime", "playtime", "teatime", "storytime", "showtime", "gametime"];
    match words {
        [_] => WHOLE.contains(&last),
        [first, .., _] => words.len() < 4 && last == "time" && !WHICH.contains(&first.as_str()) && !ORDERS.contains(&first.as_str()) && !MORE.contains(&first.as_str()),
        [] => false,
    }
}

/// "They are sleeping" without the sleep. It is no word about the computer there.
fn without_sleep(part: &str) -> String {
    const SLEEPS: &[&str] = &["sleeping", "sleep", "sleeps", "asleep", "nap", "napping"];
    const MINE: &[&str] = &["it", "its", "screen", "computer", "laptop", "display", "pc", "monitor", "machine"];
    let words: Vec<String> = part.split(' ').map(phrase::plain).collect();
    if words.iter().any(|word| MINE.contains(&word.as_str())) {
        return part.into();
    }
    part.split(' ').filter(|word| !SLEEPS.contains(&phrase::plain(word).as_str())).collect::<Vec<_>>().join(" ")
}

/// True for "my mom's calling", "I forgot my glasses" and "so I can read it": what
/// somebody does or did, and nothing of the desktop is named in it.
fn is_about_somebody(words: &[String]) -> bool {
    const WHO: &[&str] = &[
        "i",
        "im",
        "ive",
        "ill",
        "id",
        "we",
        "were",
        "weve",
        "he",
        "hes",
        "she",
        "shes",
        "they",
        "theyre",
        "theyve",
        "you",
        "youre",
        "everyone",
        "everybody",
        "everyones",
        "nobody",
        "somebody",
        "someone",
        "it",
        "its",
        "love",
        "loving",
        "hate",
        "going",
        "gotta",
        "finished",
        "leaving",
        "heading",
    ];
    // In "close the curtains" the last two say nothing about anybody.
    const WHOSE: &[&str] = &["my", "our", "his", "her", "their", "the", "there", "theres"];
    const DOES: &[&str] = &[
        "is", "are", "was", "has", "have", "can", "cant", "wont", "hurt", "hurts", "wants", "sleeps", "came", "said", "called", "left",
    ];
    // "I said the other one" and "I mean it" are about the order.
    const NONE: &[&str] = &[
        "said", "say", "mean", "meant", "told", "asked", "ask", "think", "prefer", "rather", "not", "dont", "wanted", "tried",
    ];
    let words: Vec<&str> = words
        .iter()
        .map(String::as_str)
        .skip_while(|word| ["so", "that", "because", "as", "since", "and", "but"].contains(word))
        .collect();
    let Some((first, rest)) = words.split_first() else { return false };
    let does = || {
        rest.iter()
            .skip(1)
            .take(4)
            .any(|word| DOES.contains(word) || word.len() > 5 && (word.ends_with("ing") || word.ends_with("ed")))
            && !words.ends_with(&["the", "left"])
    };
    // "It needs to come back in an hour" says how long.
    const TIMES: &[&str] = &["hour", "hours", "minute", "minutes", "min", "mins", "second", "seconds", "needs"];
    if words.iter().any(|word| TIMES.contains(word)) {
        return false;
    }
    !rest.is_empty() && (WHO.contains(first) || WHOSE.contains(first) && does()) && !words.iter().take(3).any(|word| NONE.contains(word))
}

/// The parts of a request without a mark between them: "volume up brightness
/// down", "no gaps no borders". Every one has to be a clear order. `None` if they
/// are not, or if there is only one.
fn unmarked(phrases: &[Phrase], request: &str, here: &Here) -> Option<Vec<String>> {
    const LONGEST: usize = 12;
    let long = written_out(request);
    let parts = parts(long.as_deref().unwrap_or(request));
    let mut out: Vec<String> = Vec::new();
    for part in &parts {
        let words: Vec<&str> = part.split(' ').collect();
        let (start, end) = without_courtesy(&words, BEHIND);
        let words = &words[start..end];
        if words.len() > LONGEST || words.iter().any(|word| WHEN.contains(&word.to_lowercase().as_str()) || ["need", "want"].contains(word)) {
            return None;
        }
        let verb = out.last().and_then(|before| verb_before(before)).map(String::from);
        out.extend(split(phrases, words, verb, parts.len() > 1, here)?);
    }
    (out.len() > parts.len()).then_some(out)
}

/// The words in front that a list shares: "turn off" of "turn off the wifi".
fn verb_before(order: &str) -> Option<&str> {
    const TWO: &[&str] = &["turn off", "turn on", "switch off", "switch on", "get rid of", "turn up", "turn down"];
    let small = order.to_lowercase();
    let two = TWO.iter().find(|two| small.starts_with(&format!("{two} "))).map(|two| &order[..two.len()]);
    two.or_else(|| {
        order.split_once(' ').map(|(verb, _)| verb).filter(|verb| {
            [ORDERS, &["no", "quit", "launch", "exit", "silence", "run"]]
                .iter()
                .any(|list| list.contains(&verb.to_lowercase().as_str()))
        })
    })
}

/// These words as orders one behind the other, each as long as it can be. One
/// without a verb takes the one from before. As "turn off notification sounds" is
/// one thing, two things need an "and" somewhere, or a "the", or to be three.
fn split(phrases: &[Phrase], words: &[&str], verb: Option<String>, is_list: bool, here: &Here) -> Option<Vec<String>> {
    // `ends` has the words from which there was no way on, by how many were left.
    type Ends = HashSet<(usize, Option<String>)>;
    fn on(words: &[&str], verb: Option<String>, fits: &mut dyn FnMut(&str, bool) -> bool, bare: usize, ends: &mut Ends) -> Option<(Vec<String>, usize)> {
        if words.is_empty() {
            return Some((Vec::new(), bare));
        }
        if ends.contains(&(words.len(), verb.clone())) {
            return None;
        }
        for end in (1..=words.len()).rev() {
            let text = words[..end].join(" ");
            let has_the = ["the", "my"].contains(&words[0].to_lowercase().as_str());
            let full = verb.as_ref().filter(|_| end <= 3).map(|verb| format!("{verb} {text}"));
            let ways = [(Some(text), 0, false), (full, usize::from(!has_the), true)];
            for (way, more, is_full) in ways.into_iter().filter_map(|(way, more, is_full)| Some((way?, more, is_full))) {
                if !fits(&way, is_full) {
                    continue;
                }
                let next = verb_before(&way).map(String::from).or_else(|| verb.clone());
                if let Some((rest, bare)) = on(&words[end..], next, fits, bare + more, ends) {
                    return Some(([vec![way], rest].concat(), bare));
                }
            }
        }
        ends.insert((words.len(), verb));
        None
    }
    // "Firefox settings" is one thing, and no Firefox and its settings.
    const PARTS: &[&str] = &["settings", "window", "windows", "app", "page", "folder", "playlist", "tab", "tabs", "menu"];
    let mut known: HashMap<(String, bool), bool> = HashMap::new();
    let mut fits = |text: &str, is_full: bool| {
        let last = phrase::plain(text.split(' ').next_back().unwrap_or(text));
        let is_one = |reading: &Reading| match reading.card {
            Some(card) if ["open.app", "open.site", "close.app"].contains(&card.id) => {
                !is_full || apps::is_known(&last) || !PARTS.contains(&last.as_str()) && !here.apps.named(&[&last]).is_empty()
            }
            Some(card) => !has_text(card) && !["open.folder", "focus.app"].contains(&card.id),
            None => false,
        };
        let kind = if text.to_lowercase().starts_with("no ") { Kind::May } else { Kind::Say };
        *known
            .entry((text.into(), is_full))
            .or_insert_with(|| matches!(held(phrases, text, here, kind), Read::One(reading) if is_one(&reading)) || is_dark_already(phrases, text, here))
    };
    let (found, bare) = on(words, verb, &mut fits, 0, &mut Ends::new())?;
    (bare == 0 || is_list || found.len() > 2).then_some(found)
}

fn is_dark_already(phrases: &[Phrase], text: &str, here: &Here) -> bool {
    matches!(held(phrases, text, here, Kind::Say), Read::Out(why) if why.ends_with("already."))
}

/// "Set brightness and volume to 50" and "turn the volume and the brightness down"
/// with the words in front and behind for every part. `None` if they are for one.
fn framed(phrases: &[Phrase], parts: &[String], here: &Here) -> Option<Vec<String>> {
    let (first, last) = (parts.first()?, parts.last()?);
    let (first, last): (Vec<&str>, Vec<&str>) = (first.split(' ').collect(), last.split(' ').collect());
    let fits = |text: &str| matches!(held(phrases, text, here, Kind::Say), Read::One(reading) if !reading.card.is_some_and(has_text)) || is_dark_already(phrases, text, here);
    if parts.len() > 4 || fits(&parts[0]) {
        return None;
    }
    let verbs = (0..first.len().min(3)).rev();
    let ends = || (1..last.len().min(4)).rev();
    verbs.flat_map(|verb| ends().map(move |end| (verb, end))).find_map(|(verb, end)| {
        if verb == 0 && ORDERS.contains(&first[0].to_lowercase().as_str()) {
            return None;
        }
        let full = |(at, part): (usize, &String)| {
            let words: Vec<&str> = part.split(' ').collect();
            let thing = &words[if at == 0 { verb } else { 0 }..if at + 1 == parts.len() { words.len() - end } else { words.len() }];
            let text = [&first[..verb], thing, &last[last.len() - end..]].concat().join(" ");
            (!thing.is_empty() && fits(&text)).then_some(text)
        };
        parts.iter().enumerate().map(full).collect::<Option<Vec<String>>>()
    })
}

/// A remark without the words for what is playing: "I love this song".
fn without_songs(part: &str) -> String {
    const HEARD: &[&str] = &["song", "track", "music", "video", "movie", "podcast", "sound"];
    part.split(' ')
        .filter(|word| !HEARD.contains(&phrase::plain(close_edge(word)).as_str()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// True for a part that only tells something, in whatever words: "my kid hates
/// this one", "class started", "too slow". It names nothing the desktop has. This
/// takes more than `is_remark`, so there has to be a mark before it, or an order
/// that is complete.
fn is_aside(part: &str) -> bool {
    const WHO: &[&str] = &["i", "he", "she", "we", "they", "everyone", "everybody", "nobody", "someone", "somebody", "people"];
    const WHOSE: &[&str] = &["my", "the", "this", "that", "our", "his", "her", "their"];
    const HAPPENS: &[&str] = &[
        "woke", "started", "starts", "starting", "arrived", "rang", "ringing", "called", "calling", "left", "ended", "finished", "came", "coming", "cried", "crying", "sleeps",
        "sleeping", "asleep", "talking", "over", "here", "died", "fell",
    ];
    let words: Vec<String> = part.split(' ').map(phrase::plain).filter(|word| !word.is_empty()).collect();
    if is_back_soon(&words) || is_about_to_start(&words) || is_heard(&words) {
        return true;
    }
    // "Turn it up, I mean down" and "I changed my mind" take the order back.
    let takes_back = words.iter().any(|word| ["mean", "meant", "mind", "wrong"].contains(&word.as_str())) || words.len() > 1 && words[0] == "i" && words[1] == "said";
    if takes_back || takes_it_back(part) {
        return false;
    }
    let is_more = |word: &String| MORE_THAN_A_REMARK.contains(&word.as_str());
    // "Cooking, play some music", "lock it, getting coffee" and "open the terminal,
    // got some work to do".
    const NO_DOING: &[&str] = &[
        "nothing",
        "something",
        "anything",
        "everything",
        "evening",
        "morning",
        "during",
        "bring",
        "string",
        "spring",
        "king",
        "thing",
        "ring",
    ];
    const TIMES: &[&str] = &["hour", "hours", "minute", "minutes", "min", "mins", "second", "seconds"];
    let first = words.first().map_or("", String::as_str);
    let is_doing = first.len() > 4 && first.ends_with("ing") && !NO_DOING.contains(&first)
        || first == "got" && words.get(1).is_some_and(|word| ["a", "an", "some", "my", "work", "to"].contains(&word.as_str()));
    if words.iter().any(|word| TIMES.contains(&word.as_str())) {
        return false;
    }
    if words.len() < 2 && !is_doing
        || part.contains(|c: char| c.is_ascii_digit())
        || words.iter().any(is_more)
        || has_an_order(&words)
        || !cover::names_nothing(&without_songs(part))
    {
        return false;
    }
    if is_doing {
        return true;
    }
    // "My kid hates this one". In "the lights too" nothing happens.
    let does = |at: usize| words.len() > at + 1 && words[at].len() > 3 && words[at].ends_with(['s', 'd']);
    // "The left" in "the one on the left" is a side.
    let is_side = |at: usize| words[at] == "left" && ["the", "to", "my", "far"].contains(&words[at - 1].as_str());
    let happened = |at: usize| HAPPENS.contains(&words[at].as_str()) && !is_side(at);
    let happens = (1..words.len().min(4)).any(happened);
    // "My neighbour complains" ends with it.
    let complains = ["my", "our", "his", "her"].contains(&first) && words.len() == 3 && words[2].len() > 4 && words[2].ends_with(['s', 'd']);
    // "It makes me sad". "It to Tom" is the end of an order.
    let it_does = first == "it" && (words[1].ends_with(['s', 'd']) || ["got", "went", "will", "wont", "doesnt"].contains(&words[1].as_str()));
    WHO.contains(&first)
        || it_does
        || complains
        || WHOSE.contains(&first) && (happens || does(2) || does(3))
        || (happened(1) || words.len() > 2 && ["just", "has", "finally", "already"].contains(&words[1].as_str()) && happened(2)) && !ORDERS.contains(&first) && !MORE.contains(&first)
        || ["too", "so", "very"].contains(&first) && words.len() < 4
        // "Do not disturb, exam in progress".
        || words.len() < 5 && words.join(" ").ends_with(" in progress")
}

/// One reading for these parts, if every one of them fits a card.
fn listed(phrases: &[Phrase], parts: &[String], here: &Here) -> Option<Reading> {
    if parts.len() > MOST {
        return None;
    }
    // "No sound" alone is a complaint. In "no sound, no notifications" it is a wish.
    let wants_none = parts.len() > 1 && parts.iter().all(|part| part.to_lowercase().starts_with("no "));
    let off = |part: &String| match part.to_lowercase().as_str() {
        "no sound" | "no audio" => "mute the sound".into(),
        "no wifi" | "no wi-fi" | "no internet" => "turn off wifi".into(),
        _ => part.clone(),
    };
    let without: Vec<String> = if wants_none { parts.iter().map(off).collect() } else { parts.to_vec() };
    let parts = &without[..];
    let shared = end_for_all(phrases, parts, here);
    let parts = shared.as_deref().unwrap_or(parts);
    let mut readings: Vec<Part> = Vec::new();
    // The part before, with its verb.
    let mut before: Vec<String> = Vec::new();
    for part in parts {
        let there = readings
            .last()
            .and_then(|before| there(part, &before.reading).or_else(|| of_it(phrases, part, before, here)));
        let (reading, said) = part_of(phrases, there.as_ref().unwrap_or(part), &before, here)?;
        if there.is_none() && readings.last().is_some_and(|before| is_another_it(part, &before.reading, &reading)) {
            return None;
        }
        let kind = match reading.evidence {
            Evidence::Whole => Kind::Say,
            // A slip makes a `say` phrase no less of an order.
            _ if held(phrases, &said.join(" "), here, Kind::Say) != Read::No => Kind::Say,
            _ => Kind::May,
        };
        before.clone_from(&said);
        readings.push(Part { reading, kind, said });
    }
    // In "music and wifi off" nobody asks for the folder.
    let is_bare_folder = |part: &Part| part.kind == Kind::May && part.reading.card.is_some_and(|card| card.id == "open.folder");
    let opens = |part: &Part| part.reading.card.is_some_and(is_an_opening);
    if readings.iter().any(is_bare_folder) && !readings.iter().all(opens) {
        return None;
    }
    let all = joined(readings.clone())?;
    // Where "it" was not put in words yet, it may be for the thing before. The
    // windows have rules of their own, see `is_another_it`.
    // To lock it is to lock the computer, whatever comes before.
    let locks = |part: &Part| part.reading.card.is_some_and(|card| card.id == "lock");
    // The same goes for the sound. An app before it is for `is_another_it`.
    let mutes = |part: &Part| part.reading.card.is_some_and(|card| ["sound.mute", "sound.unmute"].contains(&card.id));
    let is_it = |part: &Part| !locks(part) && !mutes(part) && part.said.iter().any(|word| ["it", "them"].contains(&word.to_lowercase().as_str()));
    let said: Vec<String> = readings.iter().map(|part| part.said.join(" ")).collect();
    // "Skip this one and turn it up" and "start Spotify and turn it down to 20".
    let is_loud = |part: &Part| part.reading.card.is_some_and(|card| ["sound.up", "sound.down", "sound.set"].contains(&card.id));
    let is_heard = |part: &Part| {
        part.reading
            .card
            .is_some_and(|card| card.id.starts_with("media.") || is_an_opening(card) || card.id.starts_with("sound."))
    };
    let all_heard = readings.iter().all(|part| is_loud(part) || is_heard(part) && !is_it(part));
    if !all_heard && readings.iter().any(|part| is_it(part) && !is_window(part)) && cover::takes_it_for_another(&said.join(", "), &all.actions) {
        return None;
    }
    let (reasons, orders): (Vec<Part>, Vec<Part>) = readings.into_iter().partition(is_reason);
    if reasons.is_empty() || orders.is_empty() {
        return Some(all);
    }
    // "This theme is ugly, next one" is no song.
    let says = |part: &Part| part.said.join(" ");
    let is_other = |order: &Part| {
        points(&says(order))
            && order
                .reading
                .card
                .is_some_and(|card| reasons.iter().all(|reason| cover::names_another(&says(reason), card)))
    };
    if orders.iter().any(is_other) {
        return None;
    }
    joined(orders)
}

/// True if "it" is taken for the window and the part before names another thing.
/// "Move the dock to the right and make it bigger" is about the dock. What nobody
/// can see has no size, and "make it full screen" behind it is the window.
/// "Pause Spotify and close it" is about the player, and never the window in use.
fn is_another_it(part: &str, before: &Reading, new: &Reading) -> bool {
    const UNSEEN: &[&str] = &[
        "sound",
        "microphone",
        "wifi",
        "bluetooth",
        "vpn",
        "power",
        "battery",
        "nightlight",
        "brightness",
        "sleep",
        "quiet",
    ];
    const SIZES: &[&str] = &["window.bigger", "window.smaller"];
    const GONE: &[&str] = &["window.close", "window.kill", "window.min", "window.to_ws", "window.to_screen"];
    let (Some(card), Some(new)) = (before.card, new.card) else { return false };
    let thing = card.things.first().copied().unwrap_or_default();
    // The app that was moved may not be the window in use.
    if card.id.starts_with("app.") && new.id.starts_with("window.") {
        return with_thing(part, thing).is_some();
    }
    // "Open Spotify and mute it" is not about all of the sound.
    if new.id == "sound.mute" && ["window", "app", "site", "recording"].contains(&thing) {
        return with_thing(part, thing).is_some();
    }
    let is_gone = GONE.contains(&new.id);
    let is_other = !["window", "app", "workspace", "site", "folder"].contains(&thing) && (is_gone || thing != "music");
    let fits = is_gone || SIZES.contains(&new.id) || new.id.starts_with("window.") && !UNSEEN.contains(&thing);
    is_other && fits && with_thing(part, thing).is_some()
}

/// "Wifi and bluetooth off" turns both off. The parts with the last word in full,
/// or `None` if it is for the last one only. A part that is an order on its own
/// keeps its words.
fn end_for_all(phrases: &[Phrase], parts: &[String], here: &Here) -> Option<Vec<String>> {
    let (last, others) = parts.split_last()?;
    let words: Vec<&str> = last.split(' ').collect();
    let last = &words[..without_courtesy(&words, BEHIND).1].join(" ");
    let (thing, end) = last.rsplit_once(' ')?;
    // "Mute the sound and turn bluetooth off" has a verb for each.
    let is_bare = |part: &str| held(phrases, part, here, Kind::Say) == Read::No;
    // "Round corners" alone asks for them, and "gaps and round corners off" does not.
    let is_look = |part: &str| {
        end.eq_ignore_ascii_case("off") && matches!(held(phrases, part, here, Kind::Say), Read::One(reading) if reading.card.is_some_and(|card| card.id == "corners.round"))
    };
    let fits = ["on", "off", "up", "down"].contains(&end.to_lowercase().as_str()) && (is_bare(thing) || is_look(thing)) && held(phrases, last, here, Kind::Say) != Read::No;
    if !fits {
        return None;
    }
    let full = |part: &String| {
        let full = format!("{part} {end}");
        // "25 minute timer, notifications off" starts one.
        (is_bare(part) && a_reminder(part).is_none() && held(phrases, &full, here, Kind::Say) != Read::No).then_some(full)
    };
    let all: Vec<Option<String>> = others.iter().map(full).collect();
    let whole = all.iter().zip(others).map(|(full, part)| full.clone().unwrap_or_else(|| part.clone()));
    all.iter().any(Option::is_some).then(|| whole.chain([last.clone()]).collect())
}

/// "Go there" behind a window that was moved, as an order of its own.
fn there(part: &str, before: &Reading) -> Option<String> {
    const THERE: &[&str] = &[
        "go there",
        "go there too",
        "take me there",
        "switch there",
        "follow it",
        "follow",
        "go with it",
        "take me with it",
        "take me along",
        "bring me along",
        "go to it",
        "switch to it",
    ];
    // "Go to workspace 3 and open the terminal there".
    if before.card.is_some_and(|card| ["ws.go", "ws.empty"].contains(&card.id)) {
        if let Some(order) = [" there", " on it", " on that one"]
            .iter()
            .find_map(|end| part.strip_suffix(end))
            .filter(|order| order.contains(' '))
        {
            return Some(order.into());
        }
    }
    let card = before.card.filter(|_| THERE.contains(&part.to_lowercase().as_str()))?;
    match (card.id, &before.values[..]) {
        ("window.to_ws", [number]) | ("app.to_ws", [_, number]) => Some(format!("go to workspace {}", number.id)),
        ("window.to_screen" | "app.to_screen", _) => Some("go to the other screen".into()),
        _ => None,
    }
}

/// "Hide it" behind "move the dock to the left", with the dock in the place of
/// "it". `None` if no clear order comes of that, or if it may be a window.
fn of_it(phrases: &[Phrase], part: &str, before: &Part, here: &Here) -> Option<String> {
    let card = before.reading.card?;
    let thing = card.things.first()?;
    // "Move Spotify to workspace 4 and make it full screen" is about Spotify.
    if card.id.starts_with("app.") {
        let full = with_thing(part, &before.reading.values.first()?.says)?;
        let about = |reading: &Reading| reading.card.is_some_and(|card| card.things.contains(&"app"));
        return matches!(held(phrases, &full, here, Kind::Say), Read::One(reading) if about(&reading)).then_some(full);
    }
    if ["window", "app", "workspace", "site", "folder"].contains(thing) {
        return None;
    }
    let said = before.said.join(" ");
    let named = cover::only_thing(&said).or_else(|| cover::thing_of(&said, card))?;
    // "Turn Bluetooth on and open its settings".
    let words: Vec<&str> = part.split(' ').collect();
    if let [verb, "its", what @ ("settings" | "panel" | "menu" | "options")] = words[..] {
        let full = format!("{verb} the {named} {what}");
        return (held(phrases, &full, here, Kind::Say) != Read::No).then_some(full);
    }
    let full = with_named(part, &named)?;
    // A font that should be bigger is the text.
    let thing = if *thing == "font" { &["font", "text"][..] } else { std::slice::from_ref(thing) };
    let about = |reading: &Reading| reading.card.is_some_and(|card| card.things.iter().any(|other| thing.contains(other)));
    matches!(held(phrases, &full, here, Kind::Say), Read::One(reading) if about(&reading)).then_some(full)
}

/// The same for a thing that has a name, and for "the next one" too.
fn with_named(part: &str, named: &str) -> Option<String> {
    let words: Vec<&str> = part.split(' ').collect();
    let is_one = |pair: &[&str]| ["next", "another", "other", "new", "different"].contains(&pair[0].to_lowercase().as_str()) && pair[1].eq_ignore_ascii_case("one");
    match words.windows(2).position(is_one) {
        Some(at) => Some([&words[..=at], &[named], &words[at + 2..]].concat().join(" ")),
        None => with_thing(part, &format!("the {named}")),
    }
}

/// A part of a list with a thing in the place of "it". `None` if there is none,
/// or more than one.
fn with_thing(part: &str, thing: &str) -> Option<String> {
    let words: Vec<&str> = part.split(' ').collect();
    let is_it = |word: &&&str| ["it", "them", "that"].contains(&word.to_lowercase().as_str());
    let full = || words.iter().map(|word| if is_it(&word) { thing } else { *word }).collect::<Vec<_>>().join(" ");
    (words.iter().filter(is_it).count() == 1).then(full)
}

/// A dark theme stays when one is asked for in a list and there is one. Alone,
/// such a request is answered with that.
fn stays(phrases: &[Phrase], part: &str, here: &Here) -> Option<Reading> {
    let words: Vec<&str> = part.split(' ').collect();
    let said = Said::new(bare(&words)[0].words, here);
    let fits = |phrase: &&Phrase| ["theme.dark", "theme.light"].contains(&phrase.card.id) && !phrase::every(phrase, &said, false).is_empty();
    let card = phrases.iter().find(fits)?.card;
    let now = std::fs::read_to_string(here.paths.omarchy_state.join("current/theme.name")).ok()?;
    let slot::Took::Yes(theme) = slot::take(Slot::Theme, &now.trim().split('-').collect::<Vec<_>>(), here) else {
        return None;
    };
    let set = Action::Cmd {
        argv: vec!["theme".into(), "set".into(), theme.id],
    };
    Some(Reading {
        card: Some(card),
        values: Vec::new(),
        actions: vec![set],
        title: card.title.into(),
        done: card.done.into(),
        evidence: Evidence::Likely,
    })
}

/// A thing with "too" behind it goes the way of the part before.
fn goes_the_same_way(phrases: &[Phrase], words: &[String], before: &[String], here: &Here) -> Option<(Reading, Vec<String>)> {
    let small: Vec<String> = words.iter().map(|word| phrase::plain(word)).collect();
    let thing = match &small.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [thing @ .., "too" | "also"] | [thing @ .., "as", "well"] | ["also", thing @ ..] => thing.join(" "),
        _ => return None,
    };
    let is_order = |word: &String| starts_an_order(word) || ["on", "off", "up", "down", "no"].contains(&word.as_str());
    if thing.is_empty() || small.iter().any(is_order) {
        return None;
    }
    let way = before
        .iter()
        .rev()
        .map(|word| phrase::plain(word))
        .find(|word| ["on", "off", "up", "down"].contains(&word.as_str()))?;
    let full = format!("turn {way} {thing}");
    match held(phrases, &full, here, Kind::Say) {
        Read::One(reading) => Some((reading, full.split(' ').map(String::from).collect())),
        _ => None,
    }
}

/// What one part of a list asks for, and its words in full.
///
/// "Bluetooth" alone may open its panel. In "turn off wifi and bluetooth" it
/// is to be turned off. So a part that is no order on its own is read with the
/// first words of the part before it.
fn part_of(phrases: &[Phrase], part: &str, before: &[String], here: &Here) -> Option<(Reading, Vec<String>)> {
    let words: Vec<String> = part.split(' ').map(String::from).collect();
    if let Some(full) = with_frame(phrases, &words, before, here) {
        if let Read::One(reading) = held(phrases, &full.join(" "), here, Kind::Say) {
            return Some((reading, full));
        }
    }
    let alone = match one(phrases, part, here) {
        Read::One(reading) => Some(reading),
        Read::Out(why) if why.ends_with("already.") => stays(phrases, part, here),
        _ => None,
    };
    // "Wifi off while I work, and night light too" turns both off.
    if let Some(found) = goes_the_same_way(phrases, &words, before, here) {
        return Some(found);
    }
    // "Close my notes and the browser" opens none.
    const ENDS: &[&str] = &["close", "quit", "shut", "kill", "exit", "minimize", "hide"];
    let ends = before
        .iter()
        .find(|word| ENDS.contains(&phrase::plain(word).as_str()))
        .filter(|_| !starts_an_order(&words[0]));
    if let Some(verb) = ends {
        let full = [std::slice::from_ref(verb), &words[..]].concat();
        match one(phrases, &full.join(" "), here) {
            Read::One(reading) if reading.card.is_some_and(|card| ["close.app", "app.min"].contains(&card.id)) => return Some((reading, full)),
            _ => {}
        }
    }
    // In "turn off the gaps and the rounded corners" both go. "No gaps, rounded
    // corners" and "hide the bar, rounded corners" ask for the corners.
    const TAKES: &[&str] = &["off", "disable", "remove", "rid", "kill", "drop", "hide", "lose", "ditch", "away"];
    const LOOKS: &[&str] = &["gap", "gaps", "border", "borders", "animations", "shadows", "blur", "transparency"];
    let said = |list: &[&str]| before.iter().any(|word| list.contains(&phrase::plain(word).as_str()));
    let taken = said(TAKES) && !starts_an_order(&words[0]);
    let is_wanted = |card: &cards::Card| card.id == "corners.round" && !said(LOOKS) && !words[0].eq_ignore_ascii_case("the");
    let may_go = |reading: &Reading| taken && reading.card.is_some_and(|card| card.way == Way::On && !is_wanted(card));
    let other_way = |reading: &Reading, off: &Reading| match (reading.card, off.card) {
        (Some(on), Some(off)) => off.way == Way::Off && on.things == off.things,
        _ => false,
    };
    // "Change the time zone and set an alarm" has a verb for each, and "stop the music
    // and mute" an order of its own behind the "and".
    const DOES: &[&str] = &["mute", "unmute", "silence", "pause", "resume", "lock", "restart", "reboot", "suspend"];
    let first = words.first().map(|word| phrase::plain(word)).unwrap_or_default();
    let has_verb = alone.is_some() && (ORDERS.contains(&first.as_str()) || words.len() == 1 && DOES.contains(&first.as_str()));
    if !has_verb && !alone.as_ref().is_some_and(|reading| reading.evidence == Evidence::Whole && !may_go(reading)) {
        for end in (1..before.len()).rev() {
            let full = [&before[..end], &words].concat();
            match one(phrases, &full.join(" "), here) {
                Read::One(reading) if reading.evidence == Evidence::Whole && alone.as_ref().is_none_or(|alone| alone.evidence != Evidence::Whole || other_way(alone, &reading)) => {
                    return Some((reading, full))
                }
                _ => {}
            }
        }
    }
    // "Turn of wifi and bluetooth" has a slip in the verb they share.
    if !has_verb && alone.is_some() && held(phrases, part, here, Kind::Say) == Read::No {
        for end in (1..before.len()).rev() {
            let full = [&before[..end], &words].concat();
            if let Read::One(reading) = held(phrases, &full.join(" "), here, Kind::Say) {
                return Some((reading, full));
            }
        }
    }
    let alone = alone.or_else(|| match look(part, here) {
        Read::One(reading) => Some(reading),
        _ => None,
    });
    alone.or_else(|| a_reminder(part)).map(|reading| (reading, words))
}

/// "Bluetooth too" behind "turn the wifi off" as "turn off bluetooth". `None` for a
/// part that says itself what to do.
fn with_frame(phrases: &[Phrase], words: &[String], before: &[String], here: &Here) -> Option<Vec<String>> {
    let plain = |words: &[String]| words.iter().map(|word| phrase::plain(word)).collect::<Vec<_>>();
    let (small, said) = (plain(words), plain(before));
    let line = small.join(" ");
    let more = [" too", " as well", " also"]
        .into_iter()
        .find(|more| line.ends_with(more))
        .map_or(0, |more| more.split(' ').count() - 1);
    let thing = &words[..words.len() - more];
    let (verb, rest) = said.split_first()?;
    let end = rest.last().filter(|end| rest.len() > 1 && ["on", "off", "up", "down"].contains(&end.as_str()))?;
    let has_own = |word: &String| ["on", "off", "up", "down", "no", "it", "them"].contains(&word.as_str()) || word.contains(|c: char| c.is_ascii_digit());
    if !["turn", "switch"].contains(&verb.as_str()) || thing.len() > 3 || starts_an_order(&thing[0]) || small.iter().any(has_own) {
        return None;
    }
    // "Turn the bar off and dark mode" wants the dark mode.
    let is_order = held(phrases, &thing.join(" "), here, Kind::Say) != Read::No;
    (more > 0 || !is_order).then(|| [&[verb.clone(), end.clone()], thing].concat())
}

/// What one part of a list came to.
#[derive(Clone)]
struct Part {
    reading: Reading,
    kind: Kind,
    /// Its words, with the verb of the part before when it has none.
    said: Vec<String>,
}

/// One reading for all parts, or `None` if they do not go together.
fn joined(all: Vec<Part>) -> Option<Reading> {
    let mut kept: Vec<Part> = Vec::new();
    for new in all {
        // "I don't need Spotify anymore, close it" closes one thing.
        let is = |part: &Part, ids: &[&str]| part.reading.card.is_some_and(|card| ids.contains(&card.id));
        let it = new.said.last().is_some_and(|word| ["it", "that"].contains(&word.to_lowercase().as_str()));
        if it && is(&new, &["window.close", "window.kill"]) && kept.iter().any(|before| is(before, &["close.app"])) {
            continue;
        }
        // "No sound, volume up" has what is wrong in front. To unmute is an order.
        let is_order = |part: &Part| part.kind == Kind::Say || part.said.first().is_some_and(|word| phrase::plain(word) == "unmute");
        let orders = |before: &Part| is_order(before) && is_order(&new);
        let clash = |before: &Part| quarrel(&before.reading, &new.reading) || !orders(before) && is_about_one(&before.reading, &new.reading);
        if kept.iter().any(clash) {
            return None;
        }
        // "Louder, louder" is two steps. To mute twice is to mute, and "it's too
        // loud, volume down" is one step with its reason.
        let same = |before: &&Part| before.reading.card == new.reading.card && before.reading.actions == new.reading.actions;
        let again = kept.iter().find(same);
        if again.is_none_or(|before| before.said == new.said && new.reading.card.is_some_and(is_a_step)) {
            kept.push(new);
        }
    }
    // "A timer for 10 minutes and another for 20" sets two, and `remind` reads both.
    let sets = |part: &Part| matches!(part.reading.actions[..], [Action::Cmd { ref argv }] if argv[0] == "reminder" && argv.len() > 1);
    let changes = |part: &Part| part.reading.card.is_some_and(|card| card.id.starts_with("timer."));
    if kept.iter().any(sets) && kept.iter().any(changes) {
        return None;
    }
    // An answer and a change do not fit in one event.
    if kept.iter().any(|part| part.reading.actions.is_empty()) {
        return None;
    }
    let readings = in_turn(this_first(kept).into_iter().map(|part| part.reading).collect())?;
    let (last, others) = readings.split_last()?;
    if others.is_empty() {
        return Some(Reading {
            evidence: Evidence::Likely,
            ..last.clone()
        });
    }
    let lines = |of: fn(&Reading) -> &str, between: &str| readings.iter().map(of).collect::<Vec<_>>().join(between);
    Some(Reading {
        card: None,
        values: Vec::new(),
        title: lines(|reading| &reading.title, "\n"),
        done: lines(|reading| &reading.done, " "),
        evidence: Evidence::Likely,
        actions: readings.into_iter().flat_map(|reading| reading.actions).collect(),
    })
}

/// "Open my downloads, then minimize this window" means the window that is in use
/// now. Nobody opens something to put it away at once. So that comes first.
fn this_first(mut parts: Vec<Part>) -> Vec<Part> {
    // A window leaves full screen when it is moved or floats.
    const FULL: &[&str] = &["window.full", "window.max"];
    let is_full = |part: &Part| part.reading.card.is_some_and(|card| FULL.contains(&card.id));
    if parts.iter().all(is_window) {
        parts.sort_by_key(is_full);
    }
    let is_this = |part: &Part| {
        let says = part.said.iter().any(|word| ["this", "current"].contains(&word.to_lowercase().as_str()));
        says && part.reading.card.is_some_and(|card| ["window.min", "window.close", "window.kill"].contains(&card.id))
    };
    let opens = |part: &Part| part.reading.card.is_some_and(is_an_opening);
    if parts.iter().all(|part| is_this(part) || !is_window(part) || opens(part)) && parts.iter().any(opens) {
        parts.sort_by_key(|part| !is_this(part));
    }
    parts
}

fn is_window(part: &Part) -> bool {
    part.reading.card.is_some_and(|card| card.id.starts_with("window."))
}

/// One part of a list that the cards cannot read whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Card(Reading),
    /// No card fits these words, so the model gets them alone. In `asked` they have
    /// the verb of the part before, when they have none.
    Other {
        asked: String,
        said: String,
    },
    /// A question, or an order with a value missing. Neither has a place in a plan,
    /// so it only says that this was left out.
    Left(String),
}

/// A list with parts for the cards and parts for the model: "open Firefox and set
/// the gaps to 12". `None` for anything else, and for a list whose parts say
/// something about each other. Alone they would mean something else.
pub fn mixed(request: &str, here: &Here) -> Option<Vec<Piece>> {
    mixed_with(phrase::all(), request, here)
}

fn mixed_with(phrases: &[Phrase], request: &str, here: &Here) -> Option<Vec<Piece>> {
    /// What points at another part.
    const BOUND: &[&str] = &[
        "it",
        "them",
        "that",
        "there",
        "these",
        "those",
        "ones",
        "both",
        "instead",
        "between",
        "swap",
        "respectively",
    ];
    /// What says when or what not, for this part or for all of them. A card that
    /// reads the whole part knows, as in "do not disturb until 5".
    const TURNS: &[&str] = &[
        "if", "when", "whenever", "while", "unless", "until", "till", "before", "after", "every", "except", "only", "not", "dont", "never", "without",
    ];
    /// "But keep the Wi-Fi" asks for no change, and "off and on again" is one order.
    const STAYS: &[&str] = &["keep", "leave", "on", "off", "back", "again"];
    const SHARED: &[&[&str]] = &[
        &["turn", "off"],
        &["turn", "on"],
        &["switch", "off"],
        &["switch", "on"],
        &["disable"],
        &["enable"],
        &["hide"],
        &["show"],
        &["no"],
        &["turn", "up"],
        &["turn", "down"],
        &["increase"],
        &["decrease"],
        &["reduce"],
        &["raise"],
        &["lower"],
    ];
    const VERBS: &[&str] = &[
        "change", "increase", "decrease", "reduce", "bind", "unbind", "install", "remove", "remind", "add", "round", "give", "apply", "double", "halve",
    ];
    let request = called(request);
    if let Some(each) = each_timed(&request) {
        let piece = |asked: String| Piece::Other { said: asked.clone(), asked };
        return Some(each.into_iter().map(piece).collect());
    }
    let plain_words = |part: &str| part.split(' ').map(phrase::plain).filter(|word| !word.is_empty()).collect::<Vec<_>>();
    let is_courtesy = |part: &String| BEFORE.iter().chain(BEHIND).any(|said| plain_words(part).iter().map(String::as_str).eq(said.split(' ')));
    // "It's dark in here, open Firefox and ..." asks for nothing with its first part.
    let parts: Vec<String> = parts(&request)
        .into_iter()
        .filter(|part| !is_courtesy(part) && !(is_remark(part) && cover::names_nothing(part)) && !is_own_plan(part))
        .collect();
    let said: Vec<Vec<String>> = parts.iter().map(|part| plain_words(part)).collect();
    let is_bound = |words: &Vec<String>| words.iter().any(|word| BOUND.contains(&word.as_str()));
    // `plain` makes a digit of this one.
    let points = |part: &String| part.to_lowercase().split(' ').any(|word| word == "one");
    if !(2..=MOST).contains(&parts.len()) {
        return None;
    }
    let mut pieces = Vec::new();
    // The part before, with its verb.
    let mut before: Vec<String> = Vec::new();
    for (at, (part, words)) in parts.iter().zip(&said).enumerate() {
        let is_last = at + 1 == parts.len();
        // "Mute everything until then" has an end, and no card can wait for it here. A
        // "then" at the end may be gone by now.
        let ends = words
            .iter()
            .rposition(|word| word != "then")
            .is_some_and(|last| last > 0 && ["until", "till", "til"].contains(&words[last].as_str()));
        if ends {
            pieces.push(Piece::Left(part.clone()));
            continue;
        }
        // What only may be an order is left to the model. "Wifi" alone opens the
        // panel, and in "wifi and blur off" nobody asks for that.
        let card =
            part_of(phrases, part, &before, here).filter(|(reading, full)| reading.evidence == Evidence::Whole || held(phrases, &full.join(" "), here, Kind::Say) != Read::No);
        // An answer and a change do not fit in one event. In "what time is it" the
        // "it" points at nothing.
        if let Some((_, full)) = card.as_ref().filter(|(reading, _)| reading.card.is_some_and(|card| matches!(card.how, How::Tell(_)))) {
            before.clone_from(full);
            pieces.push(Piece::Left(part.clone()));
            continue;
        }
        // "Save it" is what a reminder is about, when the part behind has a time of its own.
        let reminds = cover::asks_for_a_reminder(part) && parts.get(at + 1).is_some_and(|next| is_timed(phrases, next, here));
        if (is_bound(words) || points(part)) && !reminds {
            return None;
        }
        if let Some((reading, full)) = card {
            // "Search for cats and dogs" goes on behind the "and".
            if reading.actions.is_empty() || !is_last && reading.card.is_some_and(has_text) {
                return None;
            }
            before = full;
            pieces.push(Piece::Card(reading));
            continue;
        }
        if [for_how_long, talkback::needs].iter().any(|ask| matches!(ask(phrases, part, here), Read::Needs(_))) {
            before = part.split(' ').map(String::from).collect();
            pieces.push(Piece::Left(part.clone()));
            continue;
        }
        if !reminds && words.iter().any(|word| TURNS.contains(&word.as_str())) {
            return None;
        }
        let first = words.iter().map(String::as_str).find(|word| !POLITE.contains(word)).unwrap_or_default();
        if STAYS.contains(&first) {
            return None;
        }
        let has_verb = [ORDERS, MORE, VERBS].iter().any(|list| list.contains(&first)) || part.contains(|c: char| c.is_ascii_digit());
        let shared = before.iter().map(|word| phrase::plain(word)).collect::<Vec<_>>();
        let shared = SHARED
            .iter()
            .find(|verb| !has_verb && shared.len() > verb.len() && shared.iter().map(String::as_str).take(verb.len()).eq(verb.iter().copied()));
        let full = match shared {
            Some(verb) => format!("{} {part}", verb.join(" ")),
            // It may get its verb or its value from the part behind it.
            None if !has_verb && !is_last => return None,
            None => part.clone(),
        };
        before = full.split(' ').map(String::from).collect();
        pieces.push(Piece::Other { asked: full, said: part.clone() });
    }
    let count = |is: fn(&Piece) -> bool| pieces.iter().filter(|piece| is(piece)).count();
    let (cards, left) = (count(|piece| matches!(piece, Piece::Card(_))), count(|piece| matches!(piece, Piece::Left(_))));
    (cards + left > 0 && cards < pieces.len() && left < pieces.len()).then_some(pieces)
}

/// An order with a length or a time of day of its own, such as "do not disturb for
/// an hour". Behind a reminder it is no part of what to remind of.
fn is_timed(phrases: &[Phrase], part: &str, here: &Here) -> bool {
    matches!(one(phrases, part, here), Read::One(reading) if has_a_time(&reading))
}

pub fn has_a_time(reading: &Reading) -> bool {
    let is_timed = |card: &cards::Card| card.slots.iter().any(|(_, slot)| [Slot::Length, Slot::Clock].contains(slot));
    // A list has no card of its own.
    let does = |action: &Action| matches!(action, Action::Do { card, .. } if cards::find(card).is_some_and(is_timed));
    reading.card.is_some_and(is_timed) || reading.actions.iter().any(does)
}

/// The first part behind another one that is such an order.
pub fn timed_part(request: &str, here: &Here) -> Option<String> {
    parts(&called(request)).into_iter().skip(1).find(|part| is_timed(phrase::all(), part, here))
}

/// The actions of all parts in the order they have to run. A reading without a
/// card is what the model made of a part. `None` if the parts do not go together.
pub fn together(readings: Vec<Reading>) -> Option<Vec<Action>> {
    for (at, new) in readings.iter().enumerate() {
        let is_same_place = |before: &Reading| {
            let places = || before.actions.iter().filter_map(place);
            new.actions.iter().filter_map(place).any(|new| places().any(|before| before == new))
        };
        let quarrels = |before: &Reading| match before.card.is_some() && new.card.is_some() {
            true => quarrel(before, new),
            false => is_same_place(before),
        };
        if readings[..at].iter().any(quarrels) {
            return None;
        }
    }
    Some(in_turn(readings)?.into_iter().flat_map(|reading| reading.actions).collect())
}

/// The parts in the order they have to run, or `None` if they get in each
/// other's way. What the box has to be gone for comes last.
fn in_turn(readings: Vec<Reading>) -> Option<Vec<Reading>> {
    // Another window has the keyboard after these, or none has it.
    let turns = |reading: &Reading| {
        reading
            .card
            .is_some_and(|card| card.leaves == Leaves::Goes || ["focus.app", "close.app", "window.close", "window.kill"].contains(&card.id))
    };
    let stays = |reading: &Reading| match reading.card {
        Some(card) => card.leaves == Leaves::Stays,
        None => reading.actions.iter().all(|action| enter::leaves(action) == Leaves::Stays),
    };
    let moves = |reading: &Reading| reading.card.is_some_and(|card| card.leaves == Leaves::Goes && !is_an_opening(card));
    for (at, reading) in readings.iter().enumerate() {
        let before = &readings[..at];
        // In "open Firefox and make it full screen" the window is not there yet,
        // and "this window" is another one on the next workspace.
        let other_window = reading.card.is_some_and(|card| card.id.starts_with("window.")) && before.iter().any(turns);
        // Where the new window should be is not said.
        let other_place = moves(reading) && before.iter().any(|before| before.card.is_some_and(|card| is_an_opening(card) || card.id == "focus.app"));
        // "The last screenshot" would be the one from before.
        let too_early = reading.card.is_some_and(|card| card.id == "open.shot") && before.iter().any(|before| before.card.is_some_and(|card| card.id.starts_with("shot.")));
        // A picture is taken last, and by then the window in it would be gone.
        let gone = reading
            .card
            .is_some_and(|card| ["window.close", "window.kill", "close.app", "all.close"].contains(&card.id))
            && before.iter().any(|before| before.card.is_some_and(|card| card.id.starts_with("shot.")));
        if other_window || other_place || too_early || gone {
            return None;
        }
    }
    // "Take a screenshot and open my pictures" has the folder in the picture, if that
    // comes first.
    let is_shot = |reading: &Reading| reading.card.is_some_and(|card| card.id.starts_with("shot."));
    let shots = readings
        .iter()
        .take_while(|reading| is_shot(reading) || stays(reading))
        .filter(|reading| is_shot(reading))
        .count();
    let (mut all, mut rest): (Vec<Reading>, Vec<Reading>) = readings.into_iter().partition(stays);
    if shots == 1 && rest.len() > 1 {
        all.push(rest.remove(0));
    }
    let (away, mut last): (Vec<Reading>, Vec<Reading>) = rest.into_iter().partition(turns);
    // Of a lock and a panel only one can have the screen. A dark screen can be locked,
    // and the lock would turn it on again.
    let is = |reading: &Reading, id: &str| reading.card.is_some_and(|card| card.id == id);
    if last.len() > 2 || last.len() == 2 && !["lock", "screen.off"].iter().all(|id| last.iter().any(|reading| is(reading, id))) {
        return None;
    }
    last.sort_by_key(|reading| !is(reading, "lock"));
    all.extend(away);
    all.extend(last);
    Some(all)
}

/// True for a card that opens something in a window of its own.
fn is_an_opening(card: &cards::Card) -> bool {
    card.id.starts_with("open.")
}

/// True if doing a card twice goes twice as far.
fn is_a_step(card: &cards::Card) -> bool {
    // A look was worked out from how the desktop is now.
    let goes_on = !matches!(card.how, How::Look(_));
    goes_on && matches!(card.way, Way::Up | Way::Down | Way::Left | Way::Right | Way::Next | Way::Back)
}

/// True if two parts of a list want the same thing in two ways, such as
/// "volume 30 and 50". Which one is meant is not for a card to say.
fn quarrel(one: &Reading, other: &Reading) -> bool {
    let (Some(card), Some(new)) = (one.card, other.card) else { return false };
    if card.id == new.id {
        // "Open Spotify and Obsidian" wants both. "Spotify on 2 and Signal on 3"
        // is about two windows.
        if card.id.starts_with("app.") && one.values.first() != other.values.first() {
            return false;
        }
        return one.values != other.values && !is_an_opening(card) && card.id != "close.app";
    }
    let opposite = matches!(
        (card.way, new.way),
        (Way::On, Way::Off)
            | (Way::Off, Way::On)
            | (Way::Up, Way::Down)
            | (Way::Down, Way::Up)
            | (Way::Left, Way::Right)
            | (Way::Right, Way::Left)
            | (Way::Open, Way::Close)
            | (Way::Close, Way::Open)
            | (Way::Next, Way::Back)
            | (Way::Back, Way::Next)
    );
    if undoes(card.id, new.id) || undoes(new.id, card.id) {
        return true;
    }
    // A window has many switches, so "unpin it" and "float it" go together.
    opposite && card.things == new.things && !card.things.contains(&"window")
        || one
            .actions
            .iter()
            .any(|action| other.actions.iter().any(|new| place(action).is_some_and(|at| place(new) == Some(at))))
}

/// True if a window cannot be both. `window::first` takes one back to do the
/// other: a pin ends full screen, and only a tile changes places.
fn undoes(one: &str, other: &str) -> bool {
    const PLACES: &[&str] = &["window.left", "window.right", "window.up", "window.down"];
    const SIZES: &[&str] = &["window.center", "window.bigger", "window.smaller"];
    let (places, sizes) = (PLACES.contains(&other), SIZES.contains(&other));
    match one {
        "window.full" => places || sizes || ["window.pin", "window.tile", "window.max"].contains(&other),
        "window.max" => places || sizes || ["window.pin", "window.tile"].contains(&other),
        "window.min" => places || sizes || ["window.full", "window.max", "window.pin", "window.float", "window.tile"].contains(&other),
        "window.float" | "window.center" => places || other == "window.tile",
        "window.pin" => places || ["window.tile", "window.to_ws", "window.to_screen"].contains(&other),
        _ => false,
    }
}

/// True for two cards about the same thing. When one of them is only a `may`
/// phrase, it can be what is wrong and not an order: "no sound, volume up".
fn is_about_one(one: &Reading, other: &Reading) -> bool {
    let (Some(card), Some(new)) = (one.card, other.card) else { return false };
    let thing = card.things.first();
    // "I'm done with Spotify, open Steam" is about two apps.
    let two_apps = card.id == "close.app" && new.id == "open.app" && one.values != other.values;
    card.id != new.id && thing == new.things.first() && thing != Some(&"window") && !two_apps
}

/// What a command or a setting changes, without what it is changed to.
fn place(action: &Action) -> Option<&[String]> {
    match action {
        // This one ends in what is restarted, and two reminders are no two values of one.
        Action::Cmd { argv } if ["restart", "reminder"].contains(&argv[0].as_str()) => None,
        Action::Cmd { argv } => argv.split_last().map(|(_, before)| before),
        Action::Set { key, .. } => Some(std::slice::from_ref(key)),
        _ => None,
    }
}

/// True if the request is only the name of an app, and that is a plain word. It
/// can be one for an app with a longer name, such as `photos` for Google Photos.
fn is_a_plain_word(phrase: &Phrase, fit: &Fit, words: &[&str], here: &Here) -> bool {
    // "Music" alone is rather something to hear than a folder.
    if phrase.card.id == "open.folder" && fit.literal == 0 && fit.values.iter().any(|folder| folder.id == "music") {
        return true;
    }
    // "Hey" alone greets, and "keep" alone is half of an order.
    let is_word = |word: &str| word.len() < 4 || ["keep", "drive", "meet"].contains(&word) || apps::is_plain(word);
    if phrase.card.id == "open.site" && fit.literal == 0 && matches!(words, [word] if is_word(&phrase::plain(word))) {
        return true;
    }
    // "I want to code, open Firefox" says why.
    if phrase.card.id == "open.app" && matches!(words, [first, .., to, word] if first.eq_ignore_ascii_case("i") && *to == "to" && apps::is_plain(&phrase::plain(word))) {
        return true;
    }
    let is_plain = matches!(words, [word] if apps::is_plain(&phrase::plain(word)));
    is_a_name(phrase.card, fit) && fit.values.iter().any(|app| is_plain || here.apps.needs_a_verb(&app.id))
}

/// A card for the window of an app, or one that ends the app.
fn is_of_an_app(card: &cards::Card) -> bool {
    card.id.starts_with("app.") || ["close.app", "focus.app"].contains(&card.id)
}

/// True for "make the cursor bigger" and "restore my files". Cursor and Files are
/// apps as well, but a request like these is about the thing. "The Cursor window"
/// is about the app.
pub fn is_a_thing(words: &[&str]) -> bool {
    const THINGS: &[&str] = &["cursor", "code", "text", "characters", "fonts", "clock", "disks"];
    let plain: Vec<String> = words.iter().map(|word| phrase::plain(word)).collect();
    let has = |words: &[&str]| plain.iter().any(|word| words.contains(&word.as_str()));
    let names = |pair: &[String]| ["the", "my", "your", "our", "this", "that", "a"].contains(&pair[0].as_str()) && THINGS.contains(&pair[1].as_str());
    let is_file = has(&["files"]) && has(&["hide", "restore", "recover", "lost"]);
    !has(&["window", "app", "program", "editor"]) && (is_file || plain.windows(2).any(names))
}

/// True if there is nothing in the request but the name of an app.
fn is_a_name(card: &cards::Card, fit: &Fit) -> bool {
    fit.literal == 0 && matches!(card.slots, [(_, Slot::App)])
}

/// `makase words <file>`: what `read` makes of each line of the file. It needs
/// no desktop. Where there is none, no theme, font or app is known.
pub fn words(file: &str, sys: &dyn System) -> Result<(), String> {
    use std::io::Write;
    let text = std::fs::read_to_string(file).map_err(|e| format!("could not read {file}: {e}"))?;
    let paths = Paths::from_env()?;
    let (catalog, lists) = match lists::read(sys, &paths, &Sources::from_env(&paths)) {
        Ok(read) => (read.catalog, read.lists),
        Err(_) => (Catalog::from_json(r#"{"commands":[]}"#)?, Lists::default()),
    };
    let here = Here {
        lists: &lists,
        catalog: &catalog,
        apps: &Shelf::read(&paths),
        sys,
        paths: &paths,
    };
    let mut out = std::io::stdout().lock();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let _ = writeln!(out, "{}", told(line, &read(line, &here)));
    }
    Ok(())
}

fn told(text: &str, read: &Read) -> Value {
    let one = match read {
        Read::One(reading) => Some(reading),
        _ => None,
    };
    let which = match read {
        Read::Which(readings) => readings.iter().filter_map(|reading| Some(reading.card?.id)).collect(),
        _ => Vec::new(),
    };
    let out = match read {
        Read::Out(why) => Some(why),
        _ => None,
    };
    let needs = match read {
        Read::Needs(open) => Some(open.card.id),
        _ => None,
    };
    json!({
        "text": text,
        "card": one.and_then(|reading| reading.card).map(|card| card.id),
        "evidence": one.map(|reading| reading.evidence),
        "values": one.map(|reading| &reading.values),
        "actions": one.map(|reading| &reading.actions),
        "which": which,
        "out": out,
        "needs": needs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;

    use crate::apps::App;
    use crate::cards::{Card, Effect, Enter, Owner};
    use crate::switch::Switch;
    use std::sync::OnceLock;

    const N: &[(&str, Slot)] = &[("n", Slot::Number { min: 1, max: 10 })];
    const SECONDS: &[(&str, Slot)] = &[("n", Slot::Number { min: 1, max: 600 })];
    const VOLUME: &[(&str, Slot)] = &[("n", Slot::Percent { min: 0, max: 100 })];
    const SIDE: &[(&str, Slot)] = &[("side", Slot::Side)];

    const fn card(id: &'static str, title: &'static str, how: How, way: Way, things: &'static [&'static str], slots: &'static [(&'static str, Slot)]) -> Card {
        Card {
            id,
            title,
            done: title,
            how,
            effect: Effect::Back,
            at_most: Enter::Now,
            leaves: Leaves::Stays,
            way,
            things,
            slots,
        }
    }

    const fn leaving(card: Card, leaves: Leaves) -> Card {
        Card { leaves, ..card }
    }

    /// Cards like the real ones, which other modules fill. Half of them have a slot.
    pub static CARDS: &[Card] = &[
        card("sound.mute", "Mute the sound", How::Switch(Switch::Speakers, true), Way::Off, &["sound"], &[]),
        card("sound.up", "Turn the volume up", How::Cmd("audio output volume raise"), Way::Up, &["sound"], &[]),
        card("sound.unmute", "Unmute the sound", How::Switch(Switch::Speakers, false), Way::On, &["sound"], &[]),
        card("sound.set", "Set the volume to {n}%", How::Set("audio.volume", "{}%"), Way::Set, &["sound"], VOLUME),
        card("mic.mute", "Mute the microphone", How::Switch(Switch::Microphone, true), Way::Off, &["microphone"], &[]),
        card(
            "theme.set",
            "Use the theme {theme}",
            How::Cmd("theme set {}"),
            Way::Set,
            &["theme"],
            &[("theme", Slot::Theme)],
        ),
        card("font.set", "Use the font {font}", How::Cmd("font set {}"), Way::Set, &["font"], &[("font", Slot::Font)]),
        card("bar.hide", "Hide the bar", How::Switch(Switch::Bar, false), Way::Off, &["bar"], &[]),
        card("bar.place", "Move the bar to the {side}", How::Cmd("bar position {}"), Way::Set, &["bar"], SIDE),
        card("dock.place", "Move the dock to the {side}", How::Cmd("dock position {}"), Way::Set, &["dock"], SIDE),
        card("night.on", "Turn the night light on", How::Switch(Switch::NightLight, true), Way::On, &["nightlight"], &[]),
        card(
            "night.off",
            "Turn the night light off",
            How::Switch(Switch::NightLight, false),
            Way::Off,
            &["nightlight"],
            &[],
        ),
        card("bt.on", "Turn Bluetooth on", How::Cmd("bluetooth power on"), Way::On, &["bluetooth"], &[]),
        card("bt.off", "Turn Bluetooth off", How::Cmd("bluetooth power off"), Way::Off, &["bluetooth"], &[]),
        leaving(
            card(
                "panel.bluetooth",
                "Open the Bluetooth panel",
                How::Cmd("shell shell toggle omarchy.bluetooth"),
                Way::Open,
                &["bluetooth"],
                &[],
            ),
            Leaves::First,
        ),
        leaving(card("lock", "Lock the screen", How::Cmd("system lock"), Way::On, &["lock", "screen"], &[]), Leaves::First),
        card("wifi.off", "Turn Wi-Fi off", How::Do(Owner::Test), Way::Off, &["wifi"], &[]),
        card("window.full", "Make this window full screen", How::Do(Owner::Test), Way::On, &["window", "screen"], &[]),
        card("music.ahead", "Skip ahead {n} seconds", How::Do(Owner::Test), Way::Next, &["music"], SECONDS),
        card("music.what", "What is playing", How::Tell(Owner::Test), Way::Show, &["music", "song"], &[]),
        leaving(card("ws.go", "Go to workspace {n}", How::Do(Owner::Test), Way::Set, &["workspace"], N), Leaves::Goes),
        leaving(
            card("open.app", "Open {app}", How::Do(Owner::Test), Way::Open, &["app"], &[("app", Slot::App)]),
            Leaves::Goes,
        ),
        leaving(
            card(
                "open.search",
                "Search the web for {text}",
                How::Do(Owner::Test),
                Way::Open,
                &["search"],
                &[("text", Slot::Text)],
            ),
            Leaves::Goes,
        ),
    ];

    const PHRASES: &str = "\
sound.mute	say	mute <my> [sound|audio|speakers]
sound.mute	say	mute
sound.mute	say	turn <my> sound off
sound.mute	may	no sound
sound.up	say	volume up
sound.up	may	louder
sound.up	say	turn up <my> volume
sound.mute	say	<off> <my> sound
sound.unmute	say	unmute <my> [sound|audio|speakers]
sound.unmute	say	unmute
sound.unmute	say	turn <my> sound on
sound.set	say	(set|turn) <my> volume (to) {n}
sound.set	say	volume at {n}
mic.mute	say	mute <my> [mic|microphone]
mic.mute	say	<off> <my> [mic|microphone]
theme.set	say	use (the) {theme} (theme)
theme.set	say	(the) {theme} theme
theme.set	may	{theme}
font.set	say	use (the) {font} (font)
font.set	say	(the) {font} font
bar.hide	say	hide <my> bar
bar.hide	say	<off> <my> bar
bar.place	say	[move|put] <my> bar (to|on|at) (the) {side}
bar.place	say	bar (on|at) (the) {side}
dock.place	say	[move|put] <my> dock (to|on|at) (the) {side}
dock.place	say	dock (on|at) (the) {side}
night.on	say	<on> <my> night-light
night.on	say	night-light on
night.off	say	<off> <my> night-light
night.off	say	night-light off
bt.on	say	<on> <my> bluetooth
bt.on	say	bluetooth on
bt.off	say	<off> <my> bluetooth
bt.off	say	bluetooth off
panel.bluetooth	say	<open> bluetooth [settings|panel]
panel.bluetooth	say	bluetooth settings
panel.bluetooth	may	bluetooth
lock	say	lock <my> [screen|computer]
lock	say	lock
lock	say	lock up <computer>
lock	say	lights-out now
lock	may	lights-out
wifi.off	say	<off> <my> wifi
wifi.off	say	wifi off
window.full	say	make <window> (go) full-screen
window.full	say	full-screen <window>
window.full	may	full-screen
music.ahead	say	skip (ahead) {n} [seconds|sec]
music.ahead	say	go {n} seconds ahead
music.what	say	what song is this
music.what	say	what's playing
ws.go	say	(go|switch|take me) to [workspace|desktop] {n}
ws.go	say	workspace {n}
open.app	say	<open> (the) {app}
open.app	say	start up {app}
open.app	may	{app}
open.search	say	search (the web) for {text}
open.search	say	google {text}
open.search	may	look for {text}
";

    /// The cards above with their phrases.
    fn phrases() -> &'static [Phrase] {
        static ALL: OnceLock<Vec<Phrase>> = OnceLock::new();
        let find = |id: &str| CARDS.iter().find(|card| card.id == id);
        ALL.get_or_init(|| phrase::read(PHRASES, &find).into_iter().map(Result::unwrap).collect())
    }

    fn app(id: &str, name: &str) -> App {
        App {
            id: id.into(),
            name: name.into(),
            exec: name.to_lowercase(),
            class: None,
            web: None,
            own: false,
        }
    }

    /// Two programs here have one name, and one has the name of a theme.
    fn desktop() -> Kit {
        let mut kit = Kit::new();
        kit.apps = Shelf::of(vec![
            app("firefox.desktop", "Firefox"),
            app("files.desktop", "Files"),
            app("org.files.desktop", "Files"),
            app("nord.desktop", "Nord"),
            app("cat.desktop", "Cat Videos"),
            app("google-chrome.desktop", "Google Chrome"),
            app("photos.google.com.desktop", "Google Photos"),
        ]);
        kit
    }

    fn made(request: &str) -> Read {
        thread_local!(static DESKTOP: Kit = desktop());
        DESKTOP.with(|kit| read_with(phrases(), request, &kit.here()))
    }

    /// The card, its values and how sure it is: `ws.go=4 Whole`.
    fn short(request: &str) -> String {
        let one = |reading: &Reading| {
            let values: Vec<&str> = reading.values.iter().map(|value| value.id.as_str()).collect();
            let id = reading.card.map_or("list", |card| card.id);
            if values.is_empty() {
                id.to_string()
            } else {
                format!("{id}={}", values.join(","))
            }
        };
        match made(request) {
            Read::No => "no".into(),
            Read::Out(why) => why,
            Read::Needs(open) => open.question().into(),
            Read::Which(readings) => readings.iter().map(one).collect::<Vec<_>>().join(" or "),
            Read::One(reading) => format!("{} {:?}", one(&reading), reading.evidence),
        }
    }

    fn all_are(wanted: &[(&str, &str)]) {
        for (request, wanted) in wanted {
            assert_eq!(short(request), *wanted, "{request}");
        }
    }

    #[test]
    fn mute_behind_a_stop_is_an_order_of_its_own() {
        assert_eq!(short("wifi goes off all the time, stop it"), "no");
        let title = |request: &str| match made(request) {
            Read::One(reading) => reading.title,
            _ => String::new(),
        };
        assert_eq!(title("stop the music and mute"), "Pause the music\nMute the sound");
        assert_eq!(title("turn off wifi and bluetooth"), "Turn Wi-Fi off\nTurn Bluetooth off");
    }

    /// What is forbidden, told or taken back is no order, and no rule may drop the
    /// half of the sentence that says so.
    #[test]
    fn a_dropped_half_never_turns_a_sentence_into_an_order() {
        for request in [
            "do not ever mute the sound",
            "please do not ever lock the screen",
            "do not really mute the sound",
            "please do not just lock the screen",
            "do not ever turn off bluetooth",
            "i hope you do not mute the sound",
            "i was about to mute the sound",
            "i used to mute the sound",
            "she wants me to lock the screen",
            "it is not time to lock the screen",
            "my book is called lock the screen",
            "the button is labeled mute the sound",
            "i read lock the screen",
            "my favorite song is mute",
            "that is mute",
            "he was so mute",
            "mute button is broken",
            "mute the sound, i was joking",
            "mute the sound, it's fine as it is",
            "mute the sound no dont do it",
            "move the bar to the left and right",
            "move the bar left and right",
            "move the bar to the bottom, right",
        ] {
            let read = made(request);
            assert!(!matches!(&read, Read::One(reading) if reading.evidence != Evidence::Guess), "{request}: {read:?}");
        }
        for request in [
            "do not ever mute the sound",
            "i hope you don't turn off bluetooth",
            "i said do not mute the sound",
            "don't you dare mute the sound",
        ] {
            assert_eq!(made(request), Read::Out(guard::SAID_NOT_TO.into()), "{request}");
        }
        for request in [
            "the sound does not mute",
            "don't mute the sound",
            "never lock the screen",
            "why don't you ever mute the sound",
        ] {
            assert!(!matches!(made(request), Read::Out(_)), "{request}");
        }
        for request in [
            "it's too loud mute the sound",
            "my dad is asleep mute the sound",
            "mute the sound dad is asleep",
            "mute the sound i can't think",
            "mute the sound, i'm on a call",
            "it's time to lock the screen",
            "i think you should lock the screen",
            "i love you lock the screen",
            "my head is so heavy lock the screen",
            "move the bar to the left, ok",
            "mute the sound, right",
            "so lock the screen",
        ] {
            assert!(matches!(made(request), Read::One(_)), "{request}");
        }
    }

    #[test]
    fn one_word_too_many_is_not_whole() {
        for phrase in phrases() {
            for said in phrase::spelled(phrase, 20) {
                for more in ["twice", "again", "every", "never", "other", "not"] {
                    for request in [format!("{said} {more}"), format!("{more} {said}")] {
                        // "Again" puts a thing back to how it was, so that is read first.
                        let got = short(&request);
                        let fits = got == "no" || more == "again" && got.ends_with(" Likely");
                        assert!(fits, "{request}: {got}");
                    }
                }
            }
        }
        all_are(&[
            ("don't mute the sound", "no"),
            ("mute the sound when the song ends", "no"),
            ("turn off the wifi at 7", "no"),
            ("go to workspace 4 and wait", "no"),
        ]);
    }

    #[test]
    fn a_repaired_word_is_likely() {
        all_are(&[
            ("make this window full screen", "window.full Whole"),
            ("make this windw full screen", "window.full Likely"),
            ("make this windoow full screen", "window.full Likely"),
            ("mute the soumd", "sound.mute Likely"),
            ("serch for cats", "open.search=cats Likely"),
            ("go to workspce 4", "ws.go=4 Likely"),
            // Two words and no more.
            ("mkae this windw full screen", "window.full Likely"),
            ("mkae this windw full screan", "no"),
            ("turn of the bluetoth", "bt.off Likely"),
            ("move the bar to the rigth", "bar.place=right Likely"),
            // In a short word only two swapped letters are a slip.
            ("lokc", "lock Likely"),
            ("mutw the sound", "no"),
            // A word people use, and the name of an app, are what they are.
            ("make this widow full screen", "no"),
        ]);
    }

    #[test]
    fn never_repairs_on_to_off() {
        for (request, never) in [
            ("bluetooth of", "bt.off"),
            ("bluetooth onn", "bt.on"),
            ("turn the sound of bluetooth on", "bt.off"),
            ("bluetooth offf", "bt.off"),
            ("wifi oof", "wifi.off"),
            ("night light o", "night.on"),
        ] {
            assert!(!short(request).contains(never), "{request}");
        }
        // Not when the word is long enough for a slip either.
        let side = phrase::read("bar.hide\tsay\tshove <my> bar right", &|_| CARDS.iter().find(|card| card.id == "bar.hide"));
        let side: Vec<Phrase> = side.into_iter().map(Result::unwrap).collect();
        let kit = desktop();
        assert!(matches!(read_with(&side, "shove the bar right", &kit.here()), Read::One(_)));
        assert!(matches!(read_with(&side, "shovee the bar right", &kit.here()), Read::One(_)));
        assert_eq!(read_with(&side, "shove the bar rightt", &kit.here()), Read::No);
    }

    #[test]
    fn a_number_out_of_range_says_the_range() {
        all_are(&[
            ("workspace 14", "Workspaces go from 1 to 10."),
            ("please go to workspace 0", "Workspaces go from 1 to 10."),
            ("volume at 130%", "The volume goes from 0% to 100%."),
            ("skip ahead 900 seconds", "Give a number from 1 to 600."),
            ("go to workspace ten", "ws.go=10 Whole"),
            ("set the volume to 130 tomorrow", "no"),
        ]);
    }

    #[test]
    fn two_that_fit_are_asked_about() {
        all_are(&[
            // Two apps with one name.
            ("open files", "open.app=files.desktop or open.app=org.files.desktop"),
            // Fewer words in slots.
            ("search for firefox", "open.search=firefox Whole"),
            // An app before a theme, and both before free text.
            ("nord", "open.app=nord.desktop Likely"),
            ("the nord theme", "theme.set=Nord Whole"),
        ]);
        let Read::Which(readings) = made("open files") else { panic!() };
        assert_eq!(
            (readings[0].title.as_str(), readings[1].title.as_str()),
            ("Open Files, files.desktop", "Open Files, org.files.desktop")
        );

        let twice = "sound.mute\tsay\tquiet down\nbar.hide\tmay\tquiet down\nlock\tsay\tquiet down\nlock\tmay\tquiet (down)";
        let find = |id: &str| CARDS.iter().find(|card| card.id == id);
        let twice: Vec<Phrase> = phrase::read(twice, &find).into_iter().map(Result::unwrap).collect();
        let Read::Which(readings) = read_with(&twice, "quiet down", &desktop().here()) else {
            panic!()
        };
        let ids: Vec<&str> = readings.iter().filter_map(|reading| Some(reading.card?.id)).collect();
        assert_eq!(ids, ["sound.mute", "bar.hide", "lock"], "each card once");
    }

    #[test]
    fn a_name_alone_opens_an_app_unless_it_is_a_plain_word() {
        all_are(&[
            ("firefox", "open.app=firefox.desktop Likely"),
            ("google chrome", "open.app=google-chrome.desktop Likely"),
            ("google firefox", "open.search=firefox Whole"),
            ("files", "no"),
            // This is the app that is called Google Photos.
            ("photos", "no"),
            ("open photos", "open.app=photos.google.com.desktop Whole"),
            ("google photos", "open.app=photos.google.com.desktop Likely"),
        ]);
    }

    #[test]
    fn the_narrower_slot_wins() {
        let ranks = ["folder", "app", "site", "theme", "text"].map(|name| {
            let slots: &'static [(&str, Slot)] = match name {
                "folder" => &[("x", Slot::Folder)],
                "app" => &[("x", Slot::App)],
                "site" => &[("x", Slot::Site)],
                "theme" => &[("x", Slot::Theme)],
                _ => &[("x", Slot::Text)],
            };
            rank(&Card { slots, ..CARDS[0] }, 1)
        });
        assert!(ranks.is_sorted_by(|a, b| a < b), "{ranks:?}");
        assert!(rank(&CARDS[0], 0) < ranks[0]);
    }

    #[test]
    fn a_list_of_two_cards_is_one_plan() {
        let Read::One(list) = made("mute the sound and turn on night light") else { panic!() };
        assert_eq!((list.card, list.evidence), (None, Evidence::Likely));
        assert_eq!(list.title, "Mute the sound\nTurn the night light on");
        let argv = |action: &Action| match action {
            Action::Cmd { argv } => argv.join(" "),
            other => format!("{other:?}"),
        };
        assert_eq!(list.actions.iter().map(argv).collect::<Vec<_>>(), ["audio output muted on", "toggle nightlight on"]);

        for (request, titles) in [
            ("hide the bar, mute, lock", "Hide the bar\nMute the sound\nLock the screen"),
            // What the box has to be gone for comes last.
            ("lock the screen and mute the sound", "Mute the sound\nLock the screen"),
            ("open firefox and mute the sound", "Mute the sound\nOpen Firefox"),
            ("open firefox and cat videos", "Open Firefox\nOpen Cat Videos"),
            ("go to workspace 4 and open firefox", "Go to workspace 4\nOpen Firefox"),
            ("please mute the sound and then lock the screen, thanks", "Mute the sound\nLock the screen"),
            // The second has no verb of its own.
            ("turn off night light and bluetooth", "Turn the night light off\nTurn Bluetooth off"),
            ("turn off night light, wifi and bluetooth", "Turn the night light off\nTurn Wi-Fi off\nTurn Bluetooth off"),
            ("mute the mic and the sound", "Mute the microphone\nMute the sound"),
            ("mute the sound and bluetooth", "Mute the sound\nOpen the Bluetooth panel"),
            // One that could mean something else, beside another thing.
            ("no sound and turn on night light", "Mute the sound\nTurn the night light on"),
            ("louder and hide the bar", "Turn the volume up\nHide the bar"),
            ("louder, louder", "Turn the volume up\nTurn the volume up"),
            ("louder please, turn up the volume", "Turn the volume up"),
            // Twice as far, and no further.
            ("volume up, volume up", "Turn the volume up\nTurn the volume up"),
            ("volume up, up, up", "Turn the volume up\nTurn the volume up\nTurn the volume up"),
            ("mute the sound, mute the sound and hide the bar", "Mute the sound\nHide the bar"),
            ("mute the sound and mute", "Mute the sound"),
        ] {
            let Read::One(list) = made(request) else { panic!("{request}: {}", short(request)) };
            assert_eq!(list.title, titles, "{request}");
            assert_eq!(list.actions.len(), titles.lines().count(), "{request}");
        }
    }

    #[test]
    fn a_list_with_one_unknown_part_goes_to_the_model() {
        all_are(&[
            ("mute the sound and order a pizza", "no"),
            ("turn off the wifi and the lights", "no"),
            ("open files and mute the sound", "no"),
            ("go to workspace 14 and mute the sound", "no"),
            // That is not the window that is in use now.
            ("open firefox and make this window full screen", "no"),
            // The first is a complaint.
            ("no sound, volume up", "no"),
            ("no sound", "sound.mute Likely"),
            ("no sonud, volume up", "no"),
            // Both of these cannot be.
            ("volume at 30 and volume at 50", "no"),
            ("volume at 30 and 50", "no"),
            ("move the bar to the top and left", "no"),
            ("mute the sound and unmute the sound", "no"),
            ("turn on bluetooth and turn off bluetooth", "no"),
            // Where that window should open is not said.
            ("open firefox and go to workspace 4", "no"),
            ("lock the screen and open the bluetooth panel", "no"),
            // An answer is no change.
            ("mute the sound and what song is this", "no"),
            // A whole request is not taken apart.
            ("search for cats and dogs", "open.search=cats and dogs Whole"),
        ]);
    }

    #[test]
    fn courtesy_changes_nothing() {
        for (request, wanted) in [
            ("mute the sound", "sound.mute Whole"),
            ("full screen", "window.full Likely"),
            ("workspace 4", "ws.go=4 Whole"),
        ] {
            for polite in [
                "{}",
                "please {}",
                "{} please",
                "Can you {}?",
                "could you please {} for me?",
                "hey makase, {}",
                "Hey, {}!",
                "ok now {} right now, thank you",
                "I'd like to {}",
                "I\u{2019}d like to {}",
                "let's just {}",
                "I need to {} now please.",
                "pls {}",
                "{} plz",
                "can u {} asap",
                "i wanna {}, thx",
                "yo, {}",
                "help me {}",
            ] {
                let request = polite.replace("{}", request);
                assert_eq!(short(&request), wanted, "{request}");
            }
        }
        all_are(&[
            // Words of the user's own stay when nothing else is left.
            ("search for thank you", "open.search=thank you Whole"),
            ("search for cats please", "open.search=cats Whole"),
            // These could be part of the text.
            ("google apocalypse now", "open.search=apocalypse now Whole"),
            ("please google apocalypse now, thanks", "open.search=apocalypse now Whole"),
            ("search for a gift for me", "open.search=a gift for me Whole"),
            // Here "now" makes an order of it.
            ("lights out now please", "lock Whole"),
            ("lights out please", "lock Likely"),
            ("please", "no"),
            ("hey", "no"),
            // These say something.
            ("always mute the sound", "no"),
            ("mute the sound again", "sound.mute Likely"),
            ("mute all the sound", "no"),
        ]);
    }

    #[test]
    fn a_site_may_come_last() {
        let kit = desktop();
        for (request, search) in [
            ("play some jazz on youtube", Some("search youtube for some jazz")),
            ("Watch Cat Videos on YouTube!", Some("search youtube for Cat Videos")),
            ("show me \u{130}stanbul on youtube", Some("search youtube for \u{130}stanbul")),
            ("play on youtube", None),
            ("youtube", None),
            ("please look up cat videos on youtube, thanks", Some("search youtube for cat videos")),
            ("find me a dentist on the internet", Some("search the web for a dentist")),
            ("search for cats online", Some("search the web for cats")),
            // Nothing is played on the web at large.
            ("play some jazz on google", None),
            ("find on the web", None),
            ("play jazz on youtube and lock the screen", None),
            ("play jazz and lock the screen on youtube", None),
            // These say how somebody is, and "find out" is one verb.
            ("show me who is online", None),
            ("find out if my brother is online", None),
            ("find out what's on tv online", None),
        ] {
            let found = searched(request, &kit.here()).map(|(place, text)| format!("search {place} for {text}"));
            assert_eq!(found.as_deref(), search, "{request}");
        }
    }

    #[test]
    fn what_is_only_told_is_passed_over() {
        all_are(&[
            ("turn off bluetooth, i have a cable", "bt.off Likely"),
            ("It's late. Lock the screen.", "lock Likely"),
            ("lock the screen because i am leaving", "lock Likely"),
            ("the room is dark so turn on night light", "night.on Likely"),
            ("good night, lock", "lock Whole"),
            // What "it" is stands in the first part.
            ("i think the bar is ugly, hide it", "bar.hide Likely"),
            ("the mic is open, mute it", "mic.mute Likely"),
            ("the bar is over the dock, hide it", "no"),
            // A wish, a time or a condition is no remark.
            ("turn off bluetooth, i want some music", "no"),
            // What somebody is about to do is none for the computer.
            ("turn off bluetooth, i want to sleep", "bt.off Likely"),
            ("lock the screen, getting a coffee", "lock Likely"),
            ("cooking, turn off bluetooth", "bt.off Likely"),
            ("lock the screen, i am leaving at 7", "no"),
            ("mute the sound but not the mic", "sound.mute Likely"),
            ("mute everything but not the mic", "no"),
            ("the song is over, when it is mute the sound", "no"),
            // "Louder" alone could be for anything.
            ("the battery is old, louder", "no"),
            // Nobody locks a screen to write something down.
            ("i want to write something down, lock the screen", "no"),
            // Nothing is asked for.
            ("it is late, the room is dark", "no"),
        ]);
    }

    #[test]
    fn what_is_wrong_and_then_fix_it() {
        let card = |request: &str| match read(request, &Kit::new().here()) {
            Read::One(reading) => format!("{} {:?}", reading.card.map_or("list", |card| card.id), reading.evidence),
            _ => "no".into(),
        };
        for (request, wanted) in [
            ("the screen is too orange, turn that off", "night.off Likely"),
            ("the wifi isn't working, fix it", "wifi.restart Likely"),
            ("there's no sound at all, restart the audio", "sound.restart Likely"),
            ("this app is frozen, kill it", "window.kill Likely"),
            // That would turn nothing off.
            ("it's too dark, turn it off", "no"),
            ("move this to workspace 3 and go there", "list Likely"),
            ("go there", "no"),
        ] {
            assert_eq!(card(request), wanted, "{request}");
        }
    }

    #[test]
    fn a_short_form_is_written_out() {
        all_are(&[
            ("lock ur screen", "lock Likely"),
            ("lemme go to ws 4", "ws.go=4 Likely"),
            ("go to ws 4", "ws.go=4 Likely"),
            ("unmute the vol", "no"),
            ("turn up the vol pls", "sound.up Likely"),
            ("skip 30s", "music.ahead=30 Likely"),
            ("skip 30sec", "music.ahead=30 Likely"),
            ("make this window fs", "window.full Likely"),
            // What to search for stays as it was typed.
            ("search for vol 2", "open.search=vol 2 Whole"),
        ]);
    }

    #[test]
    fn a_wish_is_an_order() {
        all_are(&[
            ("i want the bar hidden", "bar.hide Likely"),
            ("the bar should be hidden", "bar.hide Likely"),
            ("can the sound be off", "sound.mute Likely"),
            ("bluetooth needs to be off", "bt.off Likely"),
            ("would you mind turning bluetooth off", "no"),
            ("would you mind muting the sound", "sound.mute Likely"),
            ("i wish the sound was off", "sound.mute Likely"),
            ("i want firefox open", "open.app=firefox.desktop Likely"),
            ("i want the bar to be at the top", "bar.place=top Likely"),
            // This may ask how.
            ("is there a way to hide the bar", "bar.hide Likely"),
            // These want it the other way, or only some of the time.
            ("i don't want the bar hidden", "no"),
            ("the bar should not be hidden", "no"),
            ("i want the bar hidden at night", "no"),
            ("the sound was off", "no"),
            ("i want to know if the sound is off", "no"),
        ]);
    }

    #[test]
    fn a_note_may_leave_out_the_verb() {
        let words = |text: &str| with_is(&text.split(' ').collect::<Vec<_>>());
        for (said, full) in [
            ("screen too bright", Some("screen is too bright")),
            ("text way too small", Some("text is way too small")),
            ("wifi not working", Some("wifi is not working")),
            ("the screen is too bright", None),
            ("dont make it too bright", None),
            ("too bright", None),
        ] {
            assert_eq!(words(said).as_deref(), full, "{said}");
        }
        let kit = Kit::new();
        let card = |text: &str| match read(text, &kit.here()) {
            Read::One(reading) => (reading.card.map_or("list", |card| card.id), reading.evidence),
            other => panic!("{text}: {other:?}"),
        };
        assert_eq!(card("screen too bright"), ("light.down", Evidence::Likely));
    }

    #[test]
    fn a_place_to_open_something_comes_first() {
        let titles = |request: &str| match made(request) {
            Read::One(reading) => reading.title,
            _ => "no".into(),
        };
        assert_eq!(titles("open firefox on workspace 4"), "Go to workspace 4\nOpen Firefox");
        assert_eq!(titles("please open firefox in workspace four"), "Go to workspace 4\nOpen Firefox");
        // Nothing opens there, or it is no place.
        for no in [
            "mute the sound on workspace 4",
            "open firefox on workspace 14",
            "open firefox on my phone",
            "open firefox on workspace 4 at 7",
        ] {
            assert_eq!(titles(no), "no", "{no}");
        }
        assert_eq!(short("search for cats on workspace 4"), "open.search=cats on workspace 4 Whole");
    }

    #[test]
    fn the_last_word_can_be_for_every_part() {
        for (request, titles) in [
            ("night light and bluetooth off", "Turn the night light off\nTurn Bluetooth off"),
            ("wifi, night light and bluetooth off", "Turn Wi-Fi off\nTurn the night light off\nTurn Bluetooth off"),
            // The first is an order already.
            ("mute the sound and bluetooth off", "Mute the sound\nTurn Bluetooth off"),
            ("turn on bluetooth and wifi off", "Turn Bluetooth on\nTurn Wi-Fi off"),
        ] {
            let Read::One(list) = made(request) else { panic!("{request}: {}", short(request)) };
            assert_eq!(list.title, titles, "{request}");
        }
        assert_eq!(short("the lights and bluetooth off"), "no");
    }

    #[test]
    fn two_sentences_may_have_no_mark_between_them() {
        all_are(&[
            ("i am leaving lock the screen", "lock Likely"),
            ("lock the screen i am leaving", "lock Likely"),
            ("the mic is open mute it", "mic.mute Likely"),
            ("i want to lock the screen when i am leaving", "no"),
            ("lock the screen i am leaving at 7", "no"),
        ]);
    }

    #[test]
    fn a_pronoun_in_a_list_is_the_thing_before() {
        for (request, titles) in [
            ("move the bar to the left and hide it", "Move the bar to the left\nHide the bar"),
            ("turn bluetooth on and turn it off", "no"),
            ("turn the mic off and unmute it", "no"),
            ("turn up the volume and mute the mic", "Turn the volume up\nMute the microphone"),
        ] {
            let title = match made(request) {
                Read::One(reading) => reading.title,
                _ => "no".into(),
            };
            assert_eq!(title, titles, "{request}");
        }
        let kit = Kit::new();
        let Read::One(list) = read("move the dock to the left and keep it in view", &kit.here()) else {
            panic!()
        };
        assert_eq!(list.title, "Move the dock to the left\nKeep the dock in view");
        // That could be any window.
        assert_eq!(with_thing("hide it and it", "the bar"), None);
    }

    /// The cards as they ship: what a request does, in the order it runs.
    fn shipped(request: &str) -> String {
        let kit = Kit::new();
        kit.sys.reply("omarchy display text size", "text size: 14 px\n");
        match read(request, &kit.here()) {
            Read::One(reading) => reading.title.replace('\n', " + "),
            Read::No => "no".into(),
            other => format!("{other:?}"),
        }
    }

    /// What a list and the words around it come to with all phrases.
    fn shipped_are(wanted: &[(&str, &str)]) {
        for (request, wanted) in wanted {
            assert_eq!(shipped(request), *wanted, "{request}");
        }
    }

    #[test]
    fn why_it_is_in_a_hurry_or_wanted_is_no_part_of_the_order() {
        shipped_are(&[
            ("lock the computer before little fingers get to it", "Lock the screen"),
            ("mute it before the baby wakes up", "Mute the sound"),
            ("lock the screen before 5", "no"),
            ("lock the screen before closing firefox", "no"),
            ("lock the screen before tomorrow", "no"),
            ("previous song, they want it again", "Song before this one"),
            ("next song, they want it louder", "no"),
            ("skip this one, heard it a thousand times", "Next song"),
            ("pause and lock, lunch time", "Pause the music + Lock the screen"),
            ("ugh the glare, brightness up", "Make the screen brighter"),
            ("turn it down, they are sleeping", "Turn the volume down"),
            ("its freezing in here and the screen is too bright", "Make the screen darker"),
        ]);
    }

    #[test]
    fn what_stays_as_it_is_is_no_exception() {
        shipped_are(&[
            ("lights out on the screen but leave the music on", "Turn the screen off"),
            ("screen off but keep the music playing", "Turn the screen off"),
            ("turn wifi off but keep bluetooth on", "Turn Wi-Fi off"),
            ("mute the mic but leave the speakers on", "Mute the microphone"),
            ("mute the sound but leave the mic on", "Mute the sound"),
            ("suspend but keep the wifi on", "no"),
            ("turn bluetooth off and leave the wifi on", "Turn Bluetooth off"),
            ("hide the bar but keep the dock", "Hide the bar"),
            ("mute the sound but keep the music playing", "no"),
            ("turn on dark mode but keep the wallpaper on", "no"),
            ("turn off bluetooth but keep the wifi on and mute", "Turn Bluetooth off + Mute the sound"),
            ("turn the sound down but not off", "Turn the volume down"),
            ("close firefox but keep spotify", "Close Firefox"),
        ]);
    }

    #[test]
    fn a_thing_alone_gets_the_order_around_the_one_before() {
        shipped_are(&[
            ("turn the wifi off and bluetooth too", "Turn Wi-Fi off + Turn Bluetooth off"),
            ("turn bluetooth on and the wifi as well", "Turn Bluetooth on + Turn Wi-Fi on"),
            ("turn bluetooth off and then on", "Restart Bluetooth"),
            ("turn the screen off and on", "no"),
            ("lock it and turn off the screen", "Lock the screen + Turn the screen off"),
            ("turn off the screen and lock", "Lock the screen + Turn the screen off"),
            ("take a screenshot and open the pictures folder", "Take a screenshot + Open the Pictures folder"),
        ]);
    }

    #[test]
    fn stop_that_is_about_what_is_wrong() {
        shipped_are(&[
            ("the screen goes dark every time i read something long, stop that", "Keep the screen awake"),
            ("the sound cuts out every time i call, fix it", "no"),
        ]);
    }

    #[test]
    fn a_kind_of_thing_is_asked_about() {
        for (request, asks) in [
            ("close an app", "Which app?"),
            ("open an app please", "Which app?"),
            ("switch workspaces", "Which workspace?"),
        ] {
            let kit = Kit::new();
            match read(request, &kit.here()) {
                Read::Needs(open) => assert_eq!(open.question(), asks, "{request}"),
                other => panic!("{request}: {other:?}"),
            }
        }
    }

    #[test]
    fn every_time_has_a_reminder_of_its_own() {
        for (request, wanted) in [
            (
                "remind me in 10 minutes to call mum and in an hour to leave",
                "remind me in 10 minutes to call mum + remind me in an hour to leave",
            ),
            ("remind me at 5 to call mum and at 6 to cook", "remind me at 5 to call mum + remind me at 6 to cook"),
            ("set a timer for 5 minutes and one for 15", "set a timer for 5 minutes + set a timer for 15 minutes"),
            ("timer 3 min tea, 10 min eggs", "timer 3 min tea + set a timer for 10 min for eggs"),
            (
                "timers for 5, 10 and 15 minutes",
                "set a timer for 5 minutes + set a timer for 10 minutes + set a timer for 15 minutes",
            ),
            ("remind me in 10 minutes to buy 2 apples and 3 for tom", "one"),
            ("remind me in 10 minutes to save and lock", "one"),
            ("remind me to buy milk and eggs in 10 minutes", "one"),
            ("timer for 5 minutes and mute the sound", "one"),
        ] {
            assert_eq!(each_timed(request).map_or("one".into(), |all| all.join(" + ")), wanted, "{request}");
        }
    }

    /// Its words in any order are those for a change of one that is set.
    #[test]
    fn a_new_reminder_changes_none_that_is_set() {
        shipped_are(&[
            ("set a timer for 5 minutes", "no"),
            ("set a 20 minute reminder", "no"),
            ("reminder in 12 minutes", "no"),
            ("15 minute reminder to unclog the sink", "no"),
            ("set a reminder for 40 minutes: polish the shoes", "no"),
            ("change the timer to 5 minutes", "Set the timer to 5 minutes from now"),
        ]);
    }

    #[test]
    fn all_of_it_is_everything() {
        for (request, wanted) in [
            ("close all of it and lock", "close everything and lock"),
            ("mute spotify and close all of it", "mute spotify and close all of it"),
            // Nobody left here, and an app is no break.
            ("bar left, gaps 5", "bar left, gaps 5"),
            ("i need the calculator, gaps 5", "i need the calculator, gaps 5"),
            ("i need a break, gaps 5", "gaps 5"),
        ] {
            assert_eq!(tidied(request), wanted, "{request}");
        }
    }

    #[test]
    fn a_reason_is_no_second_order() {
        for (request, wanted) in [
            ("mute the sound, my head hurts", "Mute the sound"),
            ("i need to focus, lock the screen", "Lock the screen"),
            ("close this window, i'm done focusing", "Close this window"),
            ("i'm low on battery, turn down the brightness", "Make the screen darker"),
            ("the windows are too close together, hide the bar", "Hide the bar"),
            // The same without a mark between them.
            ("turn off the screen my eyes hurt", "Turn the screen off"),
            ("pause the music i can't hear anything", "Pause the music"),
            ("the wifi is slow turn off bluetooth", "Turn Bluetooth off"),
            ("my ears hurt mute the sound and lock the screen", "Mute the sound + Lock the screen"),
            // An order is not dropped with the reason.
            ("my eyes are tired, close everything and lock the screen", "Close every window + Lock the screen"),
            ("it is late, order a pizza and lock the screen", "no"),
            ("my head hurts mute the sound, lock the screen", "Mute the sound + Lock the screen"),
            ("the sound doesn't play, restart the audio", "Restart the sound"),
            ("i have firefox open, lock the screen", "Lock the screen"),
            // "So" starts no reason here.
            ("my fan is so loud, lock the screen", "Lock the screen"),
            ("it's so dark turn the brightness up", "Make the screen brighter"),
            // "It" is still what the reason is about.
            ("my computer is slow restart it", "Restart the computer"),
            ("the wifi isn't working, restart it", "Restart Wi-Fi"),
            // Alone or beside another complaint it is a wish.
            ("my head hurts", "Turn the night light on"),
            ("my eyes hurt and it's too loud", "Turn the night light on + Turn the volume down"),
            // Two orders are two orders.
            ("save power, turn down the brightness", "Save power + Make the screen darker"),
        ] {
            assert_eq!(shipped(request), wanted, "{request}");
        }
        let kit = Kit::new();
        let dir = &kit.paths.app_dirs[0];
        std::fs::create_dir_all(dir).unwrap();
        for name in ["Spotify", "Steam"] {
            std::fs::write(
                dir.join(format!("{name}.desktop")),
                format!("[Desktop Entry]\nType=Application\nName={name}\nExec={name}\n"),
            )
            .unwrap();
        }
        let apps = Shelf::read(&kit.paths);
        let here = Here { apps: &apps, ..kit.here() };
        let Read::One(both) = read("i'm done with spotify, open steam", &here) else { panic!() };
        assert_eq!(both.title, "Close Spotify\nOpen Steam", "the first names what to close");
    }

    #[test]
    fn it_is_no_window_behind_another_thing() {
        for (request, wanted) in [
            ("move the dock to the right and make it bigger", "no"),
            ("hide the dock and make it smaller", "no"),
            ("move the bar to the left and shrink it", "no"),
            ("change the wallpaper and make it bigger", "no"),
            ("turn up the volume and make it bigger", "no"),
            ("hide the bar and close it", "no"),
            ("hide the bar and move it to the left", "Hide the bar + Move the bar to the left"),
            ("change the font to hack and make it bigger", "Use the font Hack Nerd Font + Make the text bigger"),
            ("pause spotify and close it", "no"),
            ("pause the music and minimize it", "no"),
            ("turn off bluetooth and close it", "no"),
            ("pause the music and close the window", "Pause the music + Close this window"),
            // Nobody sees the sound, so this is the window.
            ("mute the sound and make it full screen", "Mute the sound + Make this window full screen"),
            ("pause the music and make it smaller", "Pause the music + Make this window smaller"),
            (
                "move this window to the left and make it bigger",
                "Swap this window with the one on the left + Make this window bigger",
            ),
        ] {
            assert_eq!(shipped(request), wanted, "{request}");
        }
    }

    #[test]
    fn what_looks_like_an_order_and_is_none() {
        for (request, wanted) in [
            // A wish for time.
            ("give me a minute", "no"),
            ("i need a minute", "no"),
            ("can i have 30 seconds", "no"),
            // A folder is opened when it is the whole request, or beside another.
            ("music and wifi off", "Pause the music + Turn Wi-Fi off"),
            ("downloads and wifi off", "no"),
            ("downloads", "Open the Downloads folder"),
            ("downloads and documents", "Open the Downloads folder + Open the Documents folder"),
            ("music", "no"),
            ("music please", "Play the music"),
            ("don't hide this window", "no"),
            ("play this song again", "Start from the beginning"),
            ("what was that song", "What is playing"),
            ("everything is too bright", "Make the screen darker"),
            ("everything is too dark", "Make the screen brighter"),
            // One step is not a lot.
            ("turn the volume up a lot", "no"),
            ("make the text a lot bigger", "no"),
            ("find stuff on my desktop", "no"),
            ("find something about my computer", "no"),
            ("find out about my laptop", "no"),
            // No search for "the web for my files".
            ("search my files online", "Search the web for my files online"),
            ("show me my files on google", "no"),
            ("show me my calendar online", "no"),
            ("get me back online", "Turn Wi-Fi on"),
            ("open youtube and search for jazz", "Search YouTube for jazz"),
            ("open google and search for train times", "Search the web for train times"),
            ("search for jobs at google", "Search the web for jobs at google"),
            ("go to youtube and play some jazz please", "Search YouTube for some jazz"),
            ("open youtube and mute the sound", "Mute the sound + Open YouTube"),
            ("where are my screenshots", "Open the Screenshots folder"),
            ("find out if my brother is online", "Search the web for if my brother is online"),
            ("find a cheap flight online", "Search the web for a cheap flight"),
        ] {
            assert_eq!(shipped(request), wanted, "{request}");
        }
    }

    #[test]
    fn black_and_white_is_one_look() {
        let mut kit = Kit::new();
        kit.lists.themes.push("White".into());
        for request in ["make the screen black and white", "turn my screen black and white"] {
            assert!(matches!(read(request, &kit.here()), Read::No), "{request}");
        }
        assert!(matches!(read("make the screen black and mute the sound", &kit.here()), Read::One(_)));
    }

    #[test]
    fn this_window_is_the_one_from_before() {
        let titles = |request: &str| match read(request, &desktop().here()) {
            Read::One(reading) => reading.title,
            _ => "no".into(),
        };
        assert_eq!(titles("open firefox and minimize this window"), "Minimize this window\nOpen Firefox");
        assert_eq!(titles("open firefox and minimize it"), "no");
        // Each of them has the screen when its turn comes.
        assert_eq!(titles("take a screenshot and lock the screen"), "Take a screenshot\nLock the screen");
        assert_eq!(titles("take a screenshot and open the last screenshot"), "no");
    }

    #[test]
    fn bringing_an_app_up_goes_to_it_or_opens_it() {
        let mut kit = Kit::new();
        let dir = &kit.paths.app_dirs[0];
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("firefox.desktop"), "[Desktop Entry]\nType=Application\nName=Firefox\nExec=firefox %u\n").unwrap();
        kit.apps = Shelf::read(&kit.paths);
        let window = r#"{"address":"0xb","pid":7,"class":"firefox","title":"News","workspace":{"id":1,"name":"1"},"tags":[]}"#;
        kit.sys.reply("hypr j/activewindow", "{}");
        for (windows, id) in [(window, "focus.app"), ("", "open.app")] {
            kit.sys.reply("hypr j/clients", &format!("[{windows}]"));
            let Read::One(reading) = read("bring up firefox", &kit.here()) else { panic!("{id}") };
            assert_eq!(reading.card.map(|card| card.id), Some(id));
        }
        // The same for one that should come to a workspace.
        for (windows, here, there) in [
            (window, "Bring Firefox to this workspace", "Move Firefox to workspace 5"),
            ("", "Open Firefox", "Go to workspace 5\nOpen Firefox"),
        ] {
            kit.sys.reply("hypr j/clients", &format!("[{windows}]"));
            for (request, wanted) in [("bring firefox over here", here), ("put firefox on workspace 5", there)] {
                let Read::One(reading) = read(request, &kit.here()) else { panic!("{request}") };
                assert_eq!(reading.title, wanted, "{request}");
            }
        }
    }

    #[test]
    fn a_dark_theme_stays_in_a_list() {
        let kit = Kit::new();
        kit.sys.reply("omarchy theme list", "Nord\nTokyo Night\n");
        kit.sys.reply("omarchy theme current", "Tokyo Night\n");
        for name in ["nord", "tokyo-night"] {
            let theme = kit.paths.omarchy_dir.join("themes").join(name);
            std::fs::create_dir_all(&theme).unwrap();
            std::fs::write(theme.join("colors.toml"), "mode = \"dark\"\n").unwrap();
        }
        std::fs::create_dir_all(kit.paths.omarchy_state.join("current")).unwrap();
        std::fs::write(kit.paths.omarchy_state.join("current/theme.name"), "tokyo-night\n").unwrap();
        let Read::One(list) = read("dark mode and hide the bar", &kit.here()) else { panic!() };
        let theme = Action::Cmd {
            argv: ["theme", "set", "Tokyo Night"].map(String::from).to_vec(),
        };
        assert_eq!((list.actions.len(), &list.actions[0]), (2, &theme));
        // Alone it is answered.
        assert_eq!(read("dark mode", &kit.here()), Read::Out("Tokyo Night is a dark theme already.".into()));
    }

    /// The phrases as they ship. What could mean something else is never a whole fit.
    #[test]
    fn what_people_say_finds_its_card() {
        let kit = Kit::new();
        let card = |request: &str| match read(request, &kit.here()) {
            Read::One(reading) => format!("{} {:?}", reading.card.map_or("list", |card| card.id), reading.evidence),
            Read::No => "no".into(),
            other => format!("{other:?}"),
        };
        for (request, wanted) in [
            ("don't bother me", "quiet.on Whole"),
            ("hide the bar for a while", "bar.hide Likely"),
            ("hide the bar for an hour", "no"),
            ("i want my notifications back", "quiet.off Whole"),
            ("mouse sensitivity up", "pointer.faster Whole"),
            ("the mouse is way too fast", "pointer.slower Likely"),
            ("my eyes hurt", "night.on Likely"),
            ("everything on the screen is too small", "scale.up Likely"),
            ("make everything smaller", "scale.down Whole"),
            ("scrolling goes the wrong way", "scroll.touchpad Likely"),
            ("reverse the scroll direction of my mouse", "scroll.mouse Whole"),
            ("take a screenshot", "shot.any Whole"),
            ("let me choose a theme", "theme.pick Whole"),
            ("show me all my wallpapers", "wall.pick Whole"),
            ("which fonts do i have", "font.pick Whole"),
            ("send this photo to my phone", "share.file Whole"),
            ("no sound please", "sound.mute Whole"),
            ("no sound", "sound.restart Likely"),
            ("bring up my email", "open.site Likely"),
            ("open the folder with my pictures", "open.folder Whole"),
            ("make this window bigger", "window.bigger Whole"),
            ("make it bigger", "window.bigger Likely"),
            // These ask for something else, or for more.
            ("don't bother me for 20 minutes", "quiet.for Likely"),
            ("turn notifications off for spotify", "no"),
            ("make the mouse bigger", "cursor.bigger Whole"),
            ("scroll down", "no"),
            ("take a screenshot every hour", "no"),
            ("send a file to bob by email", "no"),
            ("pick a theme", "no"),
            ("restart spotify", "no"),
        ] {
            assert_eq!(card(request), wanted, "{request}");
        }
    }

    #[test]
    fn a_question_mark_asks() {
        all_are(&[
            ("bluetooth on?", "bt.on Likely"),
            ("could you turn bluetooth on?", "bt.on Likely"),
            ("could you turn on bluetooth?", "bt.on Whole"),
            ("what song is this?", "music.what Whole"),
        ]);
    }

    #[test]
    fn a_theme_with_a_slip_is_likely() {
        all_are(&[("use tokyo night", "theme.set=Tokyo Night Whole"), ("use tokyonight theme", "theme.set=Tokyo Night Likely")]);
    }

    /// Times reading with 150 phrases. Run it by name on a machine that is idle:
    /// `cargo test --release reading_takes -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement"]
    fn reading_takes_under_a_millisecond() {
        let find = |id: &str| CARDS.iter().find(|card| card.id == id);
        let many: Vec<Phrase> = PHRASES.repeat(4).lines().filter_map(|line| phrase::read(line, &find).pop()?.ok()).take(150).collect();
        assert_eq!(many.len(), 150);
        let mut kit = desktop();
        kit.apps = Shelf::of((0..300).map(|n| app(&format!("{n}.desktop"), &format!("Program Number {n}"))).collect());
        let here = kit.here();
        for request in [
            "mute the sound",
            "could you please make this windw full screen for me",
            "search for a long list of words that nobody has in a name",
            "mute the sound, turn off bluetooth, hide the bar and go to workspace 4",
            "what does the man in the red coat want from the two of us tonight",
        ] {
            let mut took: Vec<f64> = (0..200)
                .map(|_| {
                    let start = std::time::Instant::now();
                    std::hint::black_box(read_with(&many, request, &here));
                    start.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            took.sort_by(f64::total_cmp);
            println!("{:.3} ms median, {:.3} ms at most: {request}", took[100], took[199]);
            assert!(took[100] < 1.0, "{request}");
        }
    }

    fn reading(request: &str) -> Option<(Vec<Action>, Evidence)> {
        match read(request, &Kit::new().here()) {
            Read::One(reading) => Some((reading.actions, reading.evidence)),
            Read::No => None,
            other => panic!("{request}: {other:?}"),
        }
    }

    #[test]
    fn a_phrase_of_a_deed_gives_its_action() {
        let flip = Action::Do {
            card: "test.flip".into(),
            with: Vec::new(),
            on: None,
        };
        assert_eq!(reading("Flip the test switch."), Some((vec![flip.clone()], Evidence::Whole)));
        assert_eq!(reading("flip it for the test"), Some((vec![flip], Evidence::Likely)));
        for no in ["", "flip", "flip the test switch twice", "don't flip the test switch"] {
            assert_eq!(reading(no), None, "{no}");
        }
    }

    /// The titles of what the real cards make of each request. `no` is for the model.
    fn say_all(wanted: &[(&str, &str)]) {
        let mut kit = Kit::new();
        kit.apps = desktop().apps;
        for (request, wanted) in wanted {
            let title = match read(request, &kit.here()) {
                Read::One(reading) => reading.title,
                Read::No => "no".into(),
                other => format!("{other:?}"),
            };
            assert_eq!(title, *wanted, "{request}");
        }
    }

    #[test]
    fn no_complaint_gets_lost_and_what_is_left_alone_stays() {
        let kit = Kit::new();
        let title = |request: &str| match read(request, &kit.here()) {
            Read::One(reading) => reading.title.replace('\n', " + "),
            _ => "none".into(),
        };
        assert_eq!(title("it's too bright and too quiet"), "Make the screen darker + Turn the volume up");
        assert_eq!(title("it's too small and too quiet"), "none");
        assert_eq!(title("sound off but leave the screen"), "Mute the sound");
        assert_eq!(title("turn off wifi and leave the music"), "Turn Wi-Fi off");
    }

    #[test]
    fn a_normal_size_is_one_of_the_window_only_when_that_fills_the_screen() {
        let kit = Kit::new();
        kit.sys.reply("omarchy display text size", "text size: 14 px\n");
        let card = |request: &str| match read(request, &kit.here()) {
            Read::One(reading) => reading.card.map(|card| card.id),
            other => panic!("{request}: {other:?}"),
        };
        assert_eq!(card("back to normal size"), Some("size.usual"));
        assert_eq!(card("leave full screen"), Some("window.unfull"));
    }

    #[test]
    fn the_short_forms_of_a_chat_are_read_in_any_place() {
        say_all(&[
            ("mute n lock", "Mute the sound\nLock the screen"),
            ("move this 2 workspace 4", "Move this window to workspace 4"),
            ("set brightness 2 50", "Set the brightness to 50%"),
            ("the screen is 2 bright", "Make the screen darker"),
            ("vol up n brightness down", "Turn the volume up\nMake the screen darker"),
            // That one is a key.
            ("super shift n opens firefox", "no"),
        ]);
    }

    #[test]
    fn a_slip_in_an_order_is_no_name_of_a_folder() {
        say_all(&[("screnshot", "Take a screenshot"), ("opne the downlods folder", "Open the Downloads folder")]);
    }

    #[test]
    fn a_site_is_searched_by_any_of_its_names() {
        say_all(&[
            ("search yt for eigenvectors lecture", "Search YouTube for eigenvectors lecture"),
            ("yt search for cats", "Search YouTube for cats"),
            ("search on youtube for cats", "Search YouTube for cats"),
            ("on youtube search for cats", "Search YouTube for cats"),
            ("search the arch wiki for bluetooth", "Search the web for bluetooth on arch wiki"),
            ("search google for cats", "Search the web for cats"),
            ("google for cats", "Search the web for cats"),
            ("search duckduckgo for cats", "Search the web for cats on duckduckgo"),
            ("find usb cables on amazon", "Search the web for usb cables on amazon"),
            ("search for cats", "Search the web for cats"),
            ("yt", "Open YouTube"),
            ("youtube", "Open YouTube"),
            ("get me on the youtube page", "Open YouTube"),
            ("get me on the youtube", "Open YouTube"),
            ("put the song to the top", "Start from the beginning"),
            ("turn the music to the top", "Set the volume to 100%"),
            ("shut down everything", "Shut down the computer"),
            // Alone it greets.
            ("hey", "no"),
        ]);
    }

    #[test]
    fn what_is_forbidden_is_not_done() {
        say_all(&[
            ("don't close it, just minimize it", "Minimize this window"),
            ("dont close this just hide it", "Minimize this window"),
            ("minimize dont close", "Minimize this window"),
            // The whole of it is forbidden.
            ("don't open firefox", "no"),
            ("don't pause the music", "no"),
            ("don't close that firefox window", "no"),
            ("don't turn it off", "no"),
            ("don't close it, close it", "no"),
            ("turn on do not disturb", "Turn do not disturb on"),
        ]);
    }

    #[test]
    fn the_way_to_a_place_is_looked_for_on_the_map() {
        say_all(&[
            ("directions to the airport", "Search the web for the airport on google maps"),
            ("show me the route to utrecht", "Search the web for utrecht on google maps"),
            ("look at the map to see where the hospital is", "Search the web for the hospital on google maps"),
            ("search on ebay", "Open eBay"),
            ("search wikipedia", "Open Wikipedia"),
            ("i need the pdf and the essay side by side", "Put the windows here side by side"),
        ]);
    }

    #[test]
    fn a_remark_in_front_needs_no_mark() {
        say_all(&[
            ("phone is ringing mute it", "Mute the sound"),
            ("boss is coming close this window", "Close this window"),
            ("i need a break lock the screen", "Lock the screen"),
            // A browser is a thing that is here.
            ("i need a browser open firefox", "no"),
            ("time for bed shut it down", "Shut down the computer"),
            ("i want to code open firefox", "Open Firefox"),
            // Only an app or a page is opened for something.
            ("i want to code lock the screen", "no"),
            ("i have firefox open", "no"),
            ("what is open", "Say which windows are open"),
            ("the baby is sleeping mute everything", "Mute the sound"),
            ("im recording turn on do not disturb", "Turn do not disturb on"),
        ]);
    }

    #[test]
    fn it_is_what_the_remark_is_about() {
        say_all(&[
            ("firefox is annoying close it", "Close Firefox"),
            ("firefox is annoying make it bigger", "Make the window of Firefox bigger"),
            ("everything is huge make it smaller", "Make everything smaller"),
            ("the screen keeps going dark stop that", "Keep the screen awake"),
            ("the mic is on turn it off", "Mute the microphone"),
            ("this wallpaper is boring next one", "Show the next background"),
            ("this song is boring next one", "Next song"),
            // There is no next one of these.
            ("the gaps are ugly next one", "no"),
            ("the bar is annoying hide it", "Hide the bar"),
        ]);
    }

    #[test]
    fn two_things_go_side_by_side() {
        say_all(&[
            ("minimize the right one", "Minimize the right window"),
            ("right window a little narrower", "Make the right window narrower"),
            ("shrink the left one", "Make the left window smaller"),
            ("docs on the left youtube on the right", "Open Google Docs\nOpen YouTube"),
            ("youtube on the left half and docs on the right half", "Open YouTube\nOpen Google Docs"),
            (
                "open the videos folder and the pictures one next to each other",
                "Open the Videos folder\nOpen the Pictures folder",
            ),
            ("email on the left and calendar on the right please", "Open Gmail\nOpen Google Calendar"),
            ("this desktop is a mess, close everything on it", "Close every window on this workspace"),
            ("send the right window to the other screen", "Move the right window to the other screen"),
            ("the right one is too small", "Make the right window bigger"),
            ("i want the call window to stay on top", "Keep this window on top"),
            ("browser left terminal right", "Open the browser\nOpen the terminal"),
            ("don't put firefox and the terminal side by side", "no"),
            ("bar on the left and dock on the right", "Move the bar to the left\nMove the dock to the right"),
        ]);
    }

    #[test]
    fn two_open_apps_go_side_by_side_from_where_they_are() {
        let mut kit = Kit::new();
        let dir = &kit.paths.app_dirs[0];
        std::fs::create_dir_all(dir).unwrap();
        for name in ["Painter", "Catcher"] {
            let file = format!("[Desktop Entry]\nType=Application\nName={name}\nExec={}\n", name.to_lowercase());
            std::fs::write(dir.join(format!("{}.desktop", name.to_lowercase())), file).unwrap();
        }
        kit.apps = Shelf::read(&kit.paths);
        let window = |name: &str, at: [i64; 2], workspace: i64| {
            json!({ "address": format!("0x{}", name.len() + at[0] as usize + at[1] as usize), "pid": 7, "class": name, "title": name, "workspace": { "id": workspace, "name": workspace.to_string() },
                "at": at, "size": [600, 300], "floating": false, "fullscreen": 0, "tags": [] })
        };
        let (c, p) = ("catcher", "painter");
        const BOTH: &str = "Put the windows here side by side";
        const LEFT: &str = "Swap Catcher with the window on the left";
        for (windows, now, wanted) in [
            // One above the other.
            (vec![window(c, [10, 40], 1), window(p, [10, 400], 1)], 1, BOTH.to_string()),
            (vec![window(p, [10, 40], 1), window(c, [10, 400], 1)], 1, format!("{BOTH}\n{LEFT}")),
            // Beside each other, and the other way around.
            (vec![window(p, [10, 40], 1), window(c, [700, 40], 1)], 1, LEFT.to_string()),
            (
                vec![window(p, [10, 40], 1), window(c, [700, 40], 1), window("foot", [700, 400], 1)],
                1,
                format!("{LEFT}\nSwap Painter with the window on the right"),
            ),
            // One is open, and no second window of it opens.
            (vec![window(p, [10, 40], 1)], 3, "Bring Painter to this workspace\nOpen Catcher".to_string()),
            (vec![window(c, [10, 40], 1)], 3, "Bring Catcher to this workspace\nOpen Painter".to_string()),
            // The plan says of one that is here that it is.
            (vec![window(p, [10, 40], 3)], 3, "Bring Painter to this workspace\nOpen Catcher".to_string()),
            (
                vec![window(p, [10, 40], 1), window(c, [10, 40], 3)],
                3,
                "Bring Catcher to this workspace\nBring Painter to this workspace".to_string(),
            ),
            (vec![], 3, "Open Catcher\nOpen Painter".to_string()),
        ] {
            kit.sys.reply("hypr j/clients", &serde_json::to_string(&windows).unwrap());
            kit.sys.reply("hypr j/activeworkspace", &format!("{{\"id\":{now},\"name\":\"{now}\"}}"));
            for request in ["catcher on the left and painter on the right", "put catcher and painter side by side"] {
                let Read::One(reading) = read(request, &kit.here()) else {
                    panic!("{request} {windows:?}")
                };
                assert_eq!(reading.title, wanted, "{request} {windows:?}");
                // Painter was there first, so Catcher lands on its right.
                let is_swapped = request.contains("left") && wanted.ends_with("Open Catcher") && windows.len() == 1;
                assert_eq!(reading.evidence == Evidence::Guess, is_swapped, "{request} {windows:?}");
            }
        }
    }

    #[test]
    fn windows_are_moved_and_found_in_everyday_words() {
        say_all(&[
            ("chuck this on my external monitor", "Move this window to the other screen"),
            ("get this onto the next desktop", "Move this window to the next workspace"),
            ("put this on its own workspace", "Move this window to an empty workspace"),
            ("chuck this window on 3 but keep me here", "Move this window to workspace 3"),
            ("this is way too narrow", "Make this window wider"),
            ("make both windows the same size", "Give both windows here the same size"),
            ("split the other way", "Turn the split of this window the other way"),
            ("alt tab", "Go to the window from before"),
            ("turn the windows so they're stacked", "Put the windows here one above the other"),
            ("it keeps staying on top, stop that", "Stop keeping this window on top"),
            ("close the one on the left", "Close the left window"),
            ("give the left side more room", "Make the left window bigger"),
            ("move the window on the right to workspace 6", "Move the right window to workspace 6"),
            ("put this on the left monitor", "Move this window to the left screen"),
            ("close everything on here please", "Close every window on this workspace"),
            ("all windows on this desktop close", "Close every window on this workspace"),
            ("close all of it, fresh start", "Close every window"),
            ("close it all down", "Close every window"),
            ("go fullscreen and hide everything else", "Make this window full screen"),
            ("window floating on top please", "Keep this window on top"),
            ("throw the plugin window on the second monitor", "Move this window to the other screen"),
            ("take me back to the first desk, where the browser was", "Go to workspace 1"),
            ("minimize the one on the right", "Minimize the right window"),
            ("change the layout so this is below", "no"),
            ("unhide firefox", "Go to Firefox"),
            ("go back to where i just was", "Go back to the last workspace"),
            ("pull firefox into this workspace", "Bring Firefox to this workspace"),
            ("i can't find my firefox window", "Go to Firefox"),
            ("reset the window sizes", "Give both windows here the same size"),
            ("take me bck to the window i was jst in", "Go to the window from before"),
            ("go to the window on the left", "Go to the window on the left"),
            ("keep firefox on top of everything", "Keep Firefox on top"),
            ("i'm stuck in full screen", "Leave full screen"),
            ("minimize everything", "Go to an empty workspace"),
            ("which desktop am i on", "Say which workspace this is"),
            ("move firefox to workspace 2 and go there", "Move Firefox to workspace 2\nGo to workspace 2"),
            ("firefox on workspace 2 and calculator on 3", "Move Firefox to workspace 2\nMove Calculator to workspace 3"),
            ("toggle full screen", "Make this window full screen"),
            ("close what froze", "End this program by force"),
            ("switch focus to the other window", "Go to the next window"),
            ("stop this from staying on top", "Stop keeping this window on top"),
            ("move focus to firefox", "Go to Firefox"),
            ("get rid of this window for now", "Minimize this window"),
            ("don't let this window go behind others", "Keep this window on top"),
            ("firefox to 2 and take me with it", "no"),
            ("move firefox over to 2 and take me with it", "Move Firefox to workspace 2\nGo to workspace 2"),
            ("change window", "Go to the next window"),
            // None of these is about a window.
            ("put spotify in the dock", "no"),
            ("put firefox in the dock", "no"),
            ("make the cursor bigger", "Make the cursor bigger"),
            // Cursor is an app as well, but "your cursor" is the arrow.
            ("put your cursor to 5", r#"Out("Give a number from 12 to 128.")"#),
            ("my cursor is stuck", "no"),
            ("restore my files", "no"),
            ("change my cursor", "no"),
            ("don't minimize everything", "no"),
            ("make the bar wider", "no"),
            ("bind alt tab to the last window", "no"),
            ("what does alt f4 do", "no"),
            ("split the bill", "no"),
        ]);
    }

    #[test]
    fn the_areas_work_side_by_side() {
        say_all(&[
            ("no sound no notifications", "Mute the sound\nTurn do not disturb on"),
            ("firefox on workspace 2 and mute the sound", "Move Firefox to workspace 2\nMute the sound"),
            (
                "no gaps, and put this window on the left",
                "Turn window gaps off\nSwap this window with the one on the left",
            ),
            // These say which one, and a part left out would change another one.
            ("close the window i opened before lunch", "no"),
            ("close the app i have open", "no"),
            ("open the folder i made yesterday", "Open the file manager to look for the folder i made yesterday"),
            ("go back", "no"),
            ("turn everything down", "no"),
        ]);
    }

    #[test]
    fn it_in_a_list_is_the_thing_before() {
        say_all(&[
            ("put the bar on the left and make it transparent", "Move the bar to the left\nMake the bar see-through"),
            ("make the bar transparent and move it to the bottom", "Make the bar see-through\nMove the bar to the bottom"),
            ("put the dock on the left and hide it", "Move the dock to the left\nHide the dock until you need it"),
            // The sound is for all apps.
            ("open the calculator and mute it", "no"),
            // The model read this one as the switch, which mutes a sound that is on.
            ("leave the sound on", "Unmute the sound"),
            ("float it and center it", "Let this window float\nCenter this window"),
            ("float this and make it full screen", "Let this window float\nMake this window full screen"),
            ("make this full screen and then back to normal", "no"),
            ("move the bar to the top and make it smaller", "no"),
        ]);
    }

    #[test]
    fn what_is_done_while_something_else_is_no_list() {
        say_all(&[
            ("pause the music while i answer the phone", "Pause the music"),
            // That is for always.
            ("turn the touchpad off while i type", "no"),
        ]);
    }

    #[test]
    fn thanks_are_no_part_of_a_list() {
        say_all(&[
            ("Thank you. Please stop the music.", "Pause the music"),
            ("Good morning. Please open Firefox.", "Open Firefox"),
        ]);
    }

    #[test]
    fn a_line_of_words_says_what_was_read() {
        let kit = Kit::new();
        let line = |text: &str| told(text, &read(text, &kit.here()));
        assert_eq!(
            line("flip the test switch"),
            json!({ "text": "flip the test switch", "card": "test.flip", "evidence": "whole", "values": [], "actions": [{ "type": "do", "card": "test.flip", "with": [], "on": null }], "which": [], "out": null, "needs": null })
        );
        assert_eq!(
            line("nothing of this"),
            json!({ "text": "nothing of this", "card": null, "evidence": null, "values": null, "actions": null, "which": [], "out": null, "needs": null })
        );
        assert_eq!(line("turn the test switch")["needs"], "test.turn");
    }

    #[test]
    fn a_list_of_two_kinds_is_taken_apart() {
        let kit = Kit::new();
        // What a card reads stands in brackets.
        let pieces = |request: &str| {
            let pieces = mixed(request, &kit.here())?;
            let told = pieces.into_iter().map(|piece| match piece {
                Piece::Card(reading) => format!("[{}]", reading.card.unwrap().id),
                Piece::Other { asked, .. } => asked,
                Piece::Left(part) => format!("({part})"),
            });
            Some(told.collect::<Vec<_>>().join(" + "))
        };
        for (request, wanted) in [
            ("flip the test switch and set the border to 3", "[test.flip] + set the border to 3"),
            ("Set the border to 3, then flip the test switch please", "Set the border to 3 + [test.flip]"),
            ("flip the test switch and order a pizza", "[test.flip] + order a pizza"),
            ("border 3 and flip the test switch", "border 3 + [test.flip]"),
            ("turn off bluetooth and blur", "[bt.off] + turn off blur"),
            ("thanks. flip the test switch. set the border to 3", "[test.flip] + set the border to 3"),
            ("it's so late, flip the test switch and set the border to 3", "[test.flip] + set the border to 3"),
            // A card that reads a "not" or an "until" knows what it is for.
            ("do not disturb for an hour and set the border to 3", "[quiet.for] + set the border to 3"),
            ("do not disturb until 5 and set the border to 3", "[quiet.for_until] + set the border to 3"),
            ("do not disturb until half past 3 and set the border to 3", "[quiet.for_until] + set the border to 3"),
            ("set the border to 3 and do not disturb until 5", "set the border to 3 + [quiet.for_until]"),
            // An answer and a change, and a change that lacks its value.
            ("what is the test word and set the border to 3", "(what is the test word) + set the border to 3"),
            ("flip the test switch, what time is it in tokyo", "[test.flip] + (what time is it in tokyo)"),
            ("flip the test switch and tell me the test word", "[test.flip] + (tell me the test word)"),
            ("turn the test switch and set the border to 3", "(turn the test switch) + set the border to 3"),
            ("do not disturb for a while and set the border to 3", "(do not disturb for a while) + set the border to 3"),
            (
                "set the border to 3 and flip the test switch until then",
                "set the border to 3 + (flip the test switch until)",
            ),
        ] {
            assert_eq!(pieces(request).as_deref(), Some(wanted), "{request}");
        }
        for request in [
            // One of a kind, and one thing.
            "flip the test switch and mute the sound",
            "set the border to 3 and order a pizza",
            "flip the test switch",
            // A part that is about another one, or says when or what not.
            "flip the test switch and make it 12 wide",
            "flip the test switch when the battery is low and set the border to 3",
            "don't flip the test switch and set the border to 3",
            "flip the test switch and set the border to another one",
            // The end may be for both.
            "the blur and bluetooth off",
            "search the web for cats and order a pizza",
            // What stays as it is, and one order in two halves.
            "turn off bluetooth but keep the gaps",
            "turn the computer off and on again",
            "what is the test word and turn the test switch",
        ] {
            assert_eq!(pieces(request), None, "{request}");
        }
    }

    #[test]
    fn the_parts_of_both_kinds_run_in_turn() {
        let kit = Kit::new();
        let card = |id: &str| cards::act(cards::find(id).unwrap(), Vec::new(), Evidence::Whole, &kit.here()).unwrap();
        let cmd = |line: &str| Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        };
        let model = |line: &str| Reading {
            card: None,
            actions: vec![cmd(line)],
            ..card("test.flip")
        };
        let flip = card("test.flip").actions[0].clone();
        assert_eq!(
            together(vec![card("test.flip"), model("bar position left")]),
            Some(vec![flip.clone(), cmd("bar position left")])
        );
        // The lock comes last, whoever read it.
        let lock = cmd("system lock");
        assert_eq!(together(vec![card("lock"), model("bar position left")]), Some(vec![cmd("bar position left"), lock.clone()]));
        assert_eq!(together(vec![model("system lock"), card("test.flip")]), Some(vec![flip, lock]));
        // One thing in two ways, and the screen for two things.
        assert_eq!(together(vec![card("sound.up"), model("audio output volume lower")]), None);
        assert_eq!(together(vec![card("lock"), model("capture screenshot region")]), None);
    }

    /// The real cards, on a desktop with a few apps.
    #[test]
    fn long_courtesy_changes_nothing() {
        for polite in [
            "hi there, would you mind turning down the volume for me please",
            "hello, i would really like it if you could turn down the volume",
            "can you do me a favour and turn down the volume",
            "if its not too much trouble could you turn down the volume",
            "Good evening. Please be so kind as to turn down the volume.",
            "sorry to bother you but can you turn down the volume",
            "I'd love for you to turn down the volume",
            "is there any way you could turn down the volume",
            "hey siri turn down the volume",
            "Dear computer, turn down the volume, thank you very much",
            "would you be able to turn down the volume so i can sleep",
        ] {
            say_all(&[(polite, "Turn the volume down")]);
        }
    }

    #[test]
    fn what_is_taken_back_is_not_done() {
        say_all(&[
            ("volume to 40, no, 50", "Set the volume to 50%"),
            ("open spotify, no wait, firefox", "Open Firefox"),
            ("turn off the wifi, i mean the bluetooth", "Turn Bluetooth off"),
            ("move the bar to the left, no, to the right", "Move the bar to the right"),
            ("no i said louder", "Turn the volume up"),
            ("mute the mic, not the speakers", "Mute the microphone"),
            // These want both, make an exception, or do not say what to do.
            ("no gaps, no animations", "Turn window gaps off\nTurn animations off"),
            ("mute everything but not spotify", "no"),
            ("open firefox, i mean close it", "no"),
            // The first words still say when.
            ("remind me to restart, i mean shut down", "no"),
            ("in ten minutes, actually, lock the screen", "no"),
            ("when the song ends, no wait, mute the sound", "no"),
            // And these leave something out that Makase cannot leave out.
            ("mute the sound but not the alarm", "no"),
            ("mute everything but spotify", "no"),
            ("i wanted to mute the mic", "Mute the microphone"),
            ("make sure the wifi is off", "Turn Wi-Fi off"),
            ("i think the wifi is off", "no"),
            ("thanks, now hide the bar", "Hide the bar"),
            ("not that, i meant the microphone", "no"),
            ("do not disturb", "Turn do not disturb on"),
        ]);
    }

    #[test]
    fn a_list_needs_no_commas() {
        say_all(&[
            ("no bar no gaps no animations", "Hide the bar\nTurn window gaps off\nTurn animations off"),
            ("volume up brightness down", "Turn the volume up\nMake the screen darker"),
            ("turn off wifi bluetooth and notifications", "Turn Wi-Fi off\nTurn Bluetooth off\nTurn do not disturb on"),
            ("set brightness and volume to 50", "Set the brightness to 50%\nSet the volume to 50%"),
            ("turn the volume and the brightness down", "Turn the volume down\nMake the screen darker"),
            ("start firefox as well as spotify", "Open Firefox\nOpen Spotify"),
            ("i don't want gaps or animations", "Turn window gaps off\nTurn animations off"),
            ("bluetooth and wifi on please", "Turn Bluetooth on\nTurn Wi-Fi on"),
            ("no sound and no notifications", "Mute the sound\nTurn do not disturb on"),
            // Here the slip is in the verb for both.
            ("turn of wify and blutooth", "Turn Wi-Fi off\nTurn Bluetooth off"),
            // One thing with two names is no list.
            ("turn off notification sounds", "no"),
            ("open firefox settings", "no"),
        ]);
    }

    #[test]
    fn a_complaint_is_an_order() {
        say_all(&[
            ("why is it so loud", "Turn the volume down"),
            ("the screen is so dim", "Make the screen brighter"),
            ("i think it's too loud", "Turn the volume down"),
            ("it's a bit too loud for my taste, could you lower it", "Turn the volume down"),
            ("the volume's too low", "Turn the volume up"),
            ("it's a little loud", "Turn the volume down"),
            ("so loud", "Turn the volume down"),
            ("so bright", "Make the screen darker"),
            ("so lock", "Lock the screen"),
            ("the screen is pretty dark", "Make the screen brighter"),
            ("it would be nice if the bar was hidden", "Hide the bar"),
            ("i don't want to hear the music anymore", "Pause the music"),
            ("is the screen very bright", "no"),
            ("it's not very loud", "no"),
            ("the screen is so beautiful", "no"),
            ("it isn't too loud", "no"),
            ("do you think the screen is too bright", "no"),
        ]);
    }

    #[test]
    fn a_remark_is_no_second_order() {
        say_all(&[
            ("turn off the wifi, i dont need it right now", "Turn Wi-Fi off"),
            ("pause the music for a sec, my mom's calling", "Pause the music"),
            ("love this song, turn it up", "Turn the volume up"),
            ("mute the sound, it needs to come back in an hour", "no"),
            ("turn on night light, i like it every evening", "no"),
            ("close the curtains", "no"),
            ("lock the front door, i'm going out", "no"),
            ("i don't want the wifi to turn off", "no"),
            ("i want the bar gone at night", "no"),
        ]);
    }

    #[test]
    fn a_name_for_a_kind_of_thing_and_a_reason_are_read() {
        say_all(&[
            ("flight mode", "Turn airplane mode on"),
            ("airplane mode off please", "Turn airplane mode off"),
            ("turn airplane mode on and open my documents", "Turn airplane mode on\nOpen the Documents folder"),
            ("turn the keyboard light on", "Turn the keyboard light up"),
            ("keep this little window above the rest", "Keep this window on top"),
            ("open clipboard history like win+v", "Open the clipboard history"),
            ("set the time zone to lisbon", "Open the list of time zones"),
            ("open edge or whatever browser is on here", "Open the browser"),
            ("open youtube or netflix", "no"),
            ("skip this one and turn it up a bit", "Next song\nTurn the volume up"),
            ("turn the brightness down and turn it up to 20", "no"),
            ("open netflix and go full screen", "Open Netflix full screen"),
            ("night light off, i need to see the real colors", "Turn the night light off"),
            ("restart the sound, nothing comes out of the speakers", "Restart the sound"),
            ("mute the sound, i need it back in an hour", "no"),
            ("the kids pressed something and the bar vanished, show it again", "Show the bar"),
            ("grab a bit of the screen to paste in slack", "Take a screenshot of an area"),
        ]);
    }

    #[test]
    fn the_model_gets_the_order_alone() {
        for (request, wanted) in [
            ("hi there, could you make the borders thinner, my eyes hurt", "make the borders thinner"),
            ("no gaps no borders no rounding", "no gaps, no borders, no rounding"),
            ("neither gaps nor borders", "no gaps, no borders"),
            ("remind me to call mom, she's sick", "remind me to call mom, she's sick"),
            ("remind me in 20 minutes to fill the hole", "remind me in 20 minutes to fill the hole"),
            ("use the Nord theme", "use the Nord theme"),
        ] {
            assert_eq!(tidied(request), wanted, "{request}");
        }
    }

    /// What the real phrases make of a request, and how sure that is.
    fn real(request: &str, kit: &Kit) -> Option<(&'static str, Evidence)> {
        match super::read(request, &kit.here()) {
            Read::One(reading) => Some((reading.card.map_or("several", |card| card.id), reading.evidence)),
            _ => None,
        }
    }

    /// A laptop with a monitor beside it.
    fn two_screens() -> Kit {
        let one = |name: &str, about: &str, is_here: bool, x: i64| {
            json!({
                "id": x, "name": name, "description": about, "width": 1920, "height": 1080, "refreshRate": 60.0, "x": x, "y": 0, "scale": 1.0, "transform": 0,
                "focused": is_here, "activeWorkspace": { "id": 1, "name": "1" }, "dpmsStatus": true, "mirrorOf": "none",
                "availableModes": ["1920x1080@60.00Hz", "1920x1080@75.00Hz", "1280x1024@60.02Hz"],
            })
        };
        let kit = Kit::new();
        let both = json!([one("eDP-1", "BOE 0x1", true, 0), one("DP-3", "Dell Inc. P2419H", false, 1920)]);
        kit.sys.reply("hypr j/monitors", &both.to_string());
        kit
    }

    #[test]
    fn a_screen_that_is_named_is_the_one_that_changes() {
        let kit = two_screens();
        for (request, wanted) in [
            ("set the external monitor to 1280x1024", "Set DP-3 to 1280x1024"),
            ("60hz on the old one pls", "Run DP-3 at 60 Hz"),
            ("put the dell at 75 hertz", "Run DP-3 at 75 Hz"),
            ("turn the second screen upside down", "Turn DP-3 upside down"),
            ("rotate the vga monitor to the left", "Turn DP-3 to the left"),
            ("set dp-3 to 1280x1024", "Set DP-3 to 1280x1024"),
            // This is the one in use.
            ("set the laptop screen to 1280x1024", "Set the screen to 1280x1024"),
            ("set the monitor to 1280x1024", "Set the screen to 1280x1024"),
        ] {
            match super::read(request, &kit.here()) {
                Read::One(reading) => assert_eq!(reading.title, wanted, "{request}"),
                read => panic!("{request}: {read:?}"),
            }
        }
        assert!(matches!(super::read("turn the vga monitor sideways", &kit.here()), Read::Which(ways) if ways.iter().all(|way| way.title.starts_with("Turn DP-3 "))));
        assert!(matches!(super::read("set the other monitor to 4k", &kit.here()), Read::Out(why) if why.starts_with("DP-3 can do ")));
        assert!(matches!(super::read("set edp-7 to 1280x1024", &kit.here()), Read::Out(why) if why.starts_with("No screen is called that")));
    }

    #[test]
    fn a_reason_is_no_second_step() {
        let mut kit = desktop();
        kit.apps = Shelf::of(vec![
            app("steam.desktop", "Steam"),
            app("spotify.desktop", "Spotify"),
            app("calc.desktop", "LibreOffice Calc"),
        ]);
        for (request, id, evidence) in [
            ("normal colors again, i need to check photos", "night.off", Evidence::Likely),
            ("night light off, editing pictures", "night.off", Evidence::Likely),
            ("night light off and open photos", "several", Evidence::Likely),
            ("open steam, i want to play", "open.app", Evidence::Likely),
            ("bluetooth off, i need to save battery", "bt.off", Evidence::Likely),
            ("make this fullscreen, movie time", "window.full", Evidence::Likely),
            ("pin this window, tutorial video", "window.pin", Evidence::Likely),
            ("workspace 3, the spreadsheet is there", "ws.go", Evidence::Likely),
            ("move this window to the other workspace, number 3", "window.to_ws", Evidence::Whole),
            ("uninstall spotify, i dont use it", "app.remove", Evidence::Likely),
            ("only use the big screen, laptop panel off", "laptop.off", Evidence::Likely),
            ("open report.pdf", "open.look", Evidence::Likely),
            ("open reddit dot com", "open.address", Evidence::Whole),
        ] {
            assert_eq!(real(request, &kit), Some((id, evidence)), "{request}");
        }
    }

    #[test]
    fn an_order_beside_a_remark_in_any_words_is_read() {
        let kit = Kit::new();
        for (request, card) in [
            ("kill the gaps, i want every pixel", "gaps.off"),
            ("kill the borders, they eat my screen", "borders.off"),
            ("ok standup time, unmute my mic", "mic.unmute"),
            ("battery saver please, no plug anywhere near me", "power.save"),
            ("block the screen, i go to lunch", "lock"),
            ("turn off the wifi i want to focus", "net.wifi_off"),
            ("my kid will use this computer now, so please mute the sound", "sound.mute"),
            ("the screen keeps going black after a few minutes, stop that", "awake.on"),
            ("since it's so late and everybody is asleep, turn the volume way down", "sound.down"),
        ] {
            assert_eq!(real(request, &kit).map(|(id, _)| id), Some(card), "{request}");
        }
        // The order is clear alone, and what is beside it names nothing of the desktop.
        for request in [
            "turn off the wifi i want to focus",
            "battery saver please, no plug anywhere near me",
            "mute the sound, a student is coming in",
        ] {
            assert_eq!(real(request, &kit).map(|(_, evidence)| evidence), Some(Evidence::Likely), "{request}");
        }
    }

    #[test]
    fn a_second_order_is_never_taken_for_a_remark() {
        let kit = Kit::new();
        for request in [
            "don't",
            "don't, mute the sound",
            "mute the sound, don't",
            "make the screen dark",
            "music at 8",
            "mute the sound and order a pizza",
            "make the volume 50 and read me the news",
            "mute the sound, order a pizza",
            "rounded corners, glassy windows",
            "another layout",
            "lock the screen, send mom a message",
            "turn the wifi off, the neighbours one",
            "the gaps are gone",
            "the music is paused",
            "mute the sound, never mind",
            "mute the sound, just kidding",
            "turn off the wifi, but only at night",
            "no gaps, but only on the external monitor",
            "lock the screen, unless i am back",
            "pause the music, or the video",
        ] {
            assert_eq!(real(request, &kit), None, "{request}");
        }
    }

    #[test]
    fn the_words_of_an_order_may_stand_in_any_order() {
        let kit = Kit::new();
        for (request, card) in [
            ("put the music in pause", "media.pause"),
            ("make more low the volume", "sound.down"),
            ("low the volume", "sound.down"),
            ("volume more high", "sound.up"),
            ("window more small", "window.smaller"),
            ("put my microphone in mute", "mic.mute"),
            ("the bluetooth turn on", "bt.on"),
            ("the screen lock now", "lock"),
            ("window in all the screen", "window.max"),
            ("put again the last song", "media.prev"),
            ("don't change the theme, just the wallpaper", "wall.next"),
            ("leave the bar alone, just hide the dock", "dock.hide"),
            ("the bar on my screen bothers me, hide it", "bar.hide"),
            ("dont put the music, only open the calculator", "open.app"),
        ] {
            let read = real(request, &kit);
            assert!(read.is_some_and(|(id, _)| id == card), "{request}: {read:?}");
        }
    }

    #[test]
    fn two_things_that_are_wrong_are_two_orders() {
        let kit = desktop();
        for (request, wanted) in [
            ("it's too bright and too quiet", 2),
            ("too loud and too bright", 2),
            ("sound too low and screen too bright", 2),
            ("it's too loud", 1),
        ] {
            let read = read(request, &kit.here());
            assert!(matches!(&read, Read::One(reading) if reading.actions.len() == wanted), "{request}: {read:?}");
        }
    }

    #[test]
    fn what_is_short_and_beside_an_order_is_left_out() {
        let kit = desktop();
        for (request, id, evidence) in [
            ("bluetooth off, it keeps grabbing my 2.4 dongle", "bt.off", Evidence::Likely),
            ("turn off notifications, recording vocals", "quiet.on", Evidence::Likely),
            ("open the text editor i need to write a list before i forget", "open.editor", Evidence::Likely),
            ("hide the top bar for the demo", "bar.hide", Evidence::Likely),
            ("that's me done for today, turn it off", "shutdown", Evidence::Guess),
            ("turn it off, night", "shutdown", Evidence::Likely),
            ("the terminal open please", "open.terminal", Evidence::Guess),
            ("shut the notifications up", "quiet.on", Evidence::Likely),
            ("volume to 70, no, 40 is better", "sound.set", Evidence::Likely),
            ("close firefox, i need the memory", "close.app", Evidence::Likely),
            ("i closed the browser by mistake, can you get it back", "open.browser", Evidence::Guess),
            ("throw the plugin window on the second monitor", "window.to_screen", Evidence::Likely),
            ("brighter it must be, the sun comes in", "light.up", Evidence::Likely),
        ] {
            assert_eq!(real(request, &kit), Some((id, evidence)), "{request}");
        }
        // These say which ones, how long or what stays, and that is more than a reason.
        for request in [
            "turn off notifications for slack",
            "open firefox, ah no, leave it",
            "block instagram for 2 hours",
            "mute for 10 minutes",
            "turn it off",
            "mute everything but leave the music",
        ] {
            assert_eq!(real(request, &desktop()), None, "{request}");
        }
    }

    #[test]
    fn an_order_may_stand_behind_what_it_is_about() {
        let kit = desktop();
        for (request, id, evidence) in [
            ("settings of sound where can i open", "panel.sound", Evidence::Guess),
            ("where are all my photos, show me the pictures folder", "open.folder", Evidence::Likely),
            ("not this song, the one before", "media.prev", Evidence::Likely),
            ("this song i dont like, jump over", "media.next", Evidence::Likely),
        ] {
            assert_eq!(real(request, &kit), Some((id, evidence)), "{request}");
        }
        assert_eq!(real("where can i buy milk", &kit), None);
        assert_eq!(real("my dog i need to walk", &kit), None);
    }

    #[test]
    fn a_list_may_have_a_reminder_in_it() {
        let kit = desktop();
        let read = |request: &str| match read(request, &kit.here()) {
            Read::One(reading) => Some((reading.actions.len(), reading.evidence)),
            _ => None,
        };
        assert_eq!(read("mute and wake me at 4 and lock it"), Some((3, Evidence::Likely)));
        assert_eq!(read("mute everything and remind me in 15 minutes to call the vet"), Some((2, Evidence::Likely)));
        assert_eq!(read("use a 24 hour clock"), None);
        assert_eq!(read("12 hour clock with am and pm"), None);
        // One reminder alone is for the model.
        assert_eq!(read("remind me in 15 minutes to call the vet and the bank"), None);
        assert_eq!(read("add 10 minutes to the timer"), Some((1, Evidence::Whole)));
    }

    #[test]
    fn a_question_or_a_no_is_no_order_in_other_words() {
        let kit = Kit::new();
        for request in [
            "is my microphone muted",
            "is do not disturb on",
            "dont turn of the sound",
            "my cursor is too big",
            "the sound must not be off",
            // It asks for the lock, and "the screen locks after 10 minutes" for none.
            "lock the screen after 10 minutes",
        ] {
            assert_eq!(real(request, &kit).filter(|(_, evidence)| *evidence == Evidence::Guess), None, "{request}");
        }
    }

    #[test]
    fn a_request_asks_the_desktop_once() {
        let kit = Kit::new();
        kit.sys.reply("omarchy display text size", "text size: 14 px\n");
        let request = "the writing on here is small, i cant read it, make the text bigger and make the text bigger please";
        let asked = || kit.sys.calls.borrow().iter().filter(|call| *call == "omarchy display text size").count();
        read(request, &kit.here());
        assert_eq!(asked(), 1);
        // The next one sees what has changed since.
        read(request, &kit.here());
        assert_eq!(asked(), 2);
    }

    /// A look at what says nothing for the plan: where somebody sits, what is about
    /// to start, what a thing is for.
    #[test]
    fn roundabout_sentences_are_read() {
        let mut kit = desktop();
        kit.apps = Shelf::of(vec![
            app("firefox.desktop", "Firefox"),
            app("obsidian.desktop", "Obsidian"),
            app("spotify.desktop", "Spotify"),
        ]);
        let theme = kit.paths.omarchy_dir.join("themes/nord");
        std::fs::create_dir_all(&theme).unwrap();
        std::fs::write(theme.join("colors.toml"), "mode = \"dark\"\n").unwrap();
        let card = |request: &str| match read(request, &kit.here()) {
            Read::One(reading) => format!("{} {:?}", reading.title.replace('\n', " + "), reading.evidence),
            Read::No => "no".into(),
            other => format!("{other:?}"),
        };
        for (request, wanted) in [
            (
                "meeting in two minutes, mute the sound and turn off notifications",
                "Mute the sound + Turn do not disturb on Likely",
            ),
            ("my lesson starts in ten minutes, warn me then", "Remind me in 10 minutes Guess"),
            ("it's freezing in here and the music is too loud", "Turn the volume down Likely"),
            ("open firefox and put my notes beside it", "Open Firefox + Open Obsidian Likely"),
            ("the display is all orange, make it normal again", "Turn the night light off Likely"),
            ("make the windows more see-through... no, solid", "Make windows solid Likely"),
            ("mute it, no wait, just turn it down to 10", "Set the volume to 10% Likely"),
            ("turn the wifi of and on again", "Restart Wi-Fi Whole"),
            ("turn bluetooth on and open its settings", "Turn Bluetooth on + Open the Bluetooth panel Likely"),
            ("no wifi here so turn it off", "Turn Wi-Fi off Guess"),
            ("turn bluetooth off it always adds latency", "Turn Bluetooth off Likely"),
            ("white mode burns my eyes, the light theme is blinding", "Use a dark theme Likely"),
            ("sun is right on my screen, i cant read anything", "Make the screen brighter Likely"),
            ("its far too bright in here at this time of night", "Make the screen darker Likely"),
            ("take a picture of just this bit of the screen", "Take a screenshot of an area Likely"),
            ("show me all the apps that are on here", "Open the list of apps Likely"),
            ("don't turn off the wifi, just the bluetooth", "Turn Bluetooth off Guess"),
            ("the one i was in before this", "Go to the window from before Guess"),
            ("full scren", "Make this window full screen Likely"),
            ("back one workspace", "Go to the previous workspace Likely"),
            ("screen brighter, sound louder", "Make the screen brighter + Turn the volume up Likely"),
            // One step is not a lot, so that is for the model.
            ("make the sound a lot quieter", "no"),
            ("opne firefox adn mute the sound", "Mute the sound + Open Firefox Likely"),
            (
                "find a recipe for pancakes and open spotify",
                "Search the web for a recipe for pancakes + Open Spotify Guess",
            ),
            // A sentence that only looks like one of these.
            ("it's freezing", "End this program by force Likely"),
            ("it's cold in here make it warmer", "no"),
            ("mute the music and text nan dinner is at 6", "no"),
            ("mute the sound at the meeting at 3", "no"),
            ("remind me to write about the sun on my screen", "no"),
        ] {
            assert_eq!(card(request), wanted, "{request}");
        }
        for request in [
            "put the music on that i played last friday",
            "find the button to send the mail",
            "play the film we watched last night",
        ] {
            assert!(matches!(read(request, &kit.here()), Read::Out(_)), "{request}");
        }
        for request in ["find photos of cats", "find out how whales sleep", "play the music"] {
            assert!(matches!(read(request, &kit.here()), Read::One(_)), "{request}");
        }
        assert_eq!(card("youtube on the big screen"), "Open YouTube Guess");
        assert_eq!(card("youtube cats on a skateboard"), "Search YouTube for cats on a skateboard Likely");
        assert_eq!(card("the white noise is annoying"), "no");
    }

    /// A remark about windows beside an order, the other workspace by what was on
    /// it, and two windows by what is in them.
    #[test]
    fn what_is_said_around_a_window_is_no_order() {
        let mut kit = desktop();
        kit.apps = Shelf::of(vec![
            app("firefox.desktop", "Firefox"),
            app("obsidian.desktop", "Obsidian"),
            app("signal.desktop", "Signal"),
        ]);
        let card = |request: &str| match read(request, &kit.here()) {
            Read::One(reading) => format!("{} {:?}", reading.title.replace('\n', " + "), reading.evidence),
            Read::No => "no".into(),
            other => format!("{other:?}"),
        };
        for (request, wanted) in [
            ("ok too many windows, close this one", "Close this window Guess"),
            ("ugh my desktop is a mess, close this one", "Close this window Guess"),
            // These are about something else, or about some windows only.
            ("this song is bad, close this", "no"),
            ("the bar is ugly, hide this", "no"),
            ("too many tabs, close this one", "no"),
            ("close the last one i opened", "no"),
            ("close the floating one", "no"),
            ("i closed the browser by mistake, can you get it back", "Open the browser Guess"),
            ("close every window i don't need", "no"),
            ("close everything else", "no"),
            ("go back to the other desktop where the recipe was", "Go back to the last workspace Guess"),
            ("go to the other screen where the film is", "Go to the other screen Guess"),
            ("i need the pdf and the essay side by side", "Put the windows here side by side Guess"),
            ("battery next to the clock", "no"),
            ("close signal and the browser", "Close Signal + Close Firefox Likely"),
            ("close this window and the browser", "Close this window + Close Firefox Likely"),
            ("move one workspace over", "Go to the next workspace Likely"),
            ("show me all the windows i have open", "Say which windows are open Likely"),
            ("everything is gone where are my windows", "Say which windows are open Likely"),
        ] {
            assert_eq!(card(request), wanted, "{request}");
        }
        for (request, wanted) in [
            ("the window is off the screen", "Center this window Likely"),
            ("go back to the workspace where i was", "Go back to the last workspace Whole"),
            ("movie at 8, dim the lights on the screen", "Make the screen darker Guess"),
            ("mute the sound but not the mic", "Mute the sound Likely"),
            ("not so loud please", "Turn the volume down Likely"),
            ("note to self buy bread in 20 minutes", "no"),
            ("look in my documents for the lease", "Open the file manager to look for lease Whole"),
        ] {
            assert_eq!(card(request), wanted, "{request}");
        }
        assert!(matches!(read("i closed the wrong window, bring it back", &kit.here()), Read::Out(_)));
    }

    #[test]
    fn what_stands_around_an_order_is_left_out_in_more_words() {
        let kit = desktop();
        for (request, card) in [
            ("lock it, delivery guy is at the door", "lock"),
            ("lock this thing, the boss is walking over", "lock"),
            ("ok too many windows, close this one", "window.close"),
            ("make room, close firefox", "close.app"),
            ("on the train, turn on battery saver", "power.save"),
            ("dentist appointment in 10 minutes, lock the screen", "lock"),
            ("everything is so tiny i need my glasses", "scale.up"),
            ("way too bright for this hour", "light.down"),
            ("screen off, music stays on", "screen.off"),
            ("can they still hear me? kill the mic", "mic.mute"),
            ("too quiet in here, get the music going again", "media.play"),
            ("no not this one, skip", "media.next"),
            ("turn that awful music off", "media.pause"),
            ("turn the radio music off", "media.pause"),
            ("stop bugging me with popups", "quiet.on"),
            ("this thing went to sleep again, stop it from doing that", "awake.on"),
            ("the browser isn't opening, open it again", "open.browser"),
            ("go back to the other desktop where the recipe was", "ws.last"),
            ("log me out and shut down", "shutdown"),
            ("everything off, good night", "shutdown"),
            ("donotdisturb", "quiet.on"),
            ("stop charging as soon as it hits 80", "charge.limit_to"),
        ] {
            let read = real(request, &kit);
            assert!(read.is_some_and(|(id, _)| id == card), "{request}: {read:?}");
        }
        // A side is for a window, a wait is no order for now, and the last two name another thing.
        for request in [
            "on the left, turn on battery saver",
            "mute the sound as soon as the lecture starts",
            "the writing in the black window is tiny, can you make it larger",
            "close the window where the recipe was",
            "switch to the window where the video is",
        ] {
            assert_eq!(real(request, &kit), None, "{request}");
        }
        assert!(matches!(read("turn off everything and go to sleep", &kit.here()), Read::Which(both) if both.len() == 2));
    }

    #[test]
    fn what_somebody_did_or_wants_to_do_names_the_card() {
        let kit = desktop();
        for (request, card) in [
            ("i copied something earlier and need it back", "panel.clipboard"),
            ("i had copied an address, can i get it back", "panel.clipboard"),
            ("i need somewhere to type down an order", "open.editor"),
            ("where can i jot down a number", "open.editor"),
            ("need to scribble something down quick", "open.editor"),
            ("i gotta note down an idea", "open.editor"),
        ] {
            let read = real(request, &kit);
            assert!(read.is_some_and(|(id, _)| id == card), "{request}: {read:?}");
        }
        for request in [
            "where are the files i copied",
            "delete what i copied, i dont need it",
            "where can i type a command",
            "i need to write an email",
            "i need somewhere to write an email",
        ] {
            assert!(!matches!(real(request, &kit), Some(("panel.clipboard" | "open.editor", _))), "{request}");
        }
    }

    #[test]
    fn one_word_is_for_every_part_of_a_list() {
        let kit = desktop();
        let titles = |request: &str| match read(request, &kit.here()) {
            Read::One(reading) => reading.title,
            read => panic!("{request}: {read:?}"),
        };
        for (request, wanted) in [
            ("wifi, bluetooth, both off", "Turn Wi-Fi off\nTurn Bluetooth off"),
            ("the volume and the brightness, both down", "Turn the volume down\nMake the screen darker"),
            ("on a plane, turn wifi and bluetooth off", "Turn Wi-Fi off\nTurn Bluetooth off"),
            ("set the volume to 20 and the brightness too", "Set the volume to 20%\nSet the brightness to 20%"),
            ("the bus leaves in 20 min, set a timer for 15", "Remind me in 15 minutes"),
            ("timer: 30 minutes, nap", "Remind me in 30 minutes"),
            ("go on youtube and search for red shoes", "Search YouTube for red shoes"),
        ] {
            assert_eq!(titles(request), wanted, "{request}");
        }
        // A picture is taken last, and then the window would be gone.
        assert_eq!(real("take a screenshot then close this window", &kit), None);
    }

    #[test]
    fn what_is_said_of_the_volume_or_of_a_note_is_no_order_for_it() {
        let kit = desktop();
        for (request, wanted) in [
            ("the volume is at max thats too much", "sound.down"),
            ("the volume is at 10 that's too quiet", "sound.up"),
            ("set the volume to max", "sound.set"),
            ("bluetooth should be off", "bt.off"),
            ("no sound please", "sound.mute"),
        ] {
            let read = read(request, &kit.here());
            assert!(
                matches!(&read, Read::One(reading) if reading.card.is_some_and(|card| card.id == wanted)),
                "{request}: {read:?}"
            );
        }
        for request in [
            "open the notes and delete the last one",
            "tell me when the download is done",
            "stop the music after this one",
        ] {
            assert_eq!(read(request, &kit.here()), Read::No, "{request}");
        }
    }

    #[test]
    fn a_mark_alone_and_a_task_are_no_order() {
        for request in ["Hmm.", "...", "do my maths homework"] {
            assert_eq!(read(request, &desktop().here()), Read::No, "{request}");
        }
    }
}

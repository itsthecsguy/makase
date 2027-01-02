//! From the words of a request to the event the box shows: a plan, an answer
//! to a question, or where to find what Makase does not do.

use crate::action::Action;
use crate::cards::{self, Basis, Card, Evidence, Here, How, Owner, Read, Reading};
use crate::cover::{self, Left};
use crate::find::{self, Index, Place, Row};
use crate::fit;
use crate::grammar::{Lists, StaticGrammar};
use crate::model::{Model, Timing};
use crate::notices::{self, Sorted};
use crate::plan::{changes, is_half};
use crate::policy::Tier;
use crate::reader::Piece;
use crate::request::{self, Request};
use crate::state::{self, Asked, Desktop, Topic};
use crate::switch::{self, plain, Switch};
use crate::system::{words, Paths, RealSystem, System};
use crate::wire::{self, is_talk};
use crate::{about, asks, bind, clock, facts, fast, guard, menu, pick, reader, remind, slash};
use serde::Serialize;
use serde_json::{json, Value};
use std::cell::OnceCell;
use std::path::PathBuf;

/// Below this the model may have written something else than was meant. On
/// the test files 3 in 100 right replies are below it, and most replies to
/// requests that Makase cannot carry out.
const SURE: f64 = 0.9;

/// Below this a plan that leaves a word of the request over is not shown at all.
const NEAR: f64 = 0.55;

/// Whether a search is in something that is open or on the disk.
fn names_a_place(what: &str) -> bool {
    const PLACES: &[&str] = &["page", "file", "files", "folder", "folders", "document", "documents", "app", "window", "terminal", "here"];
    what.split(' ').any(|word| PLACES.contains(&word))
}

/// The reply when the model is not sure of the one it has.
const NO_IDEA: &str = "Makase is not sure what you meant, so nothing was planned.";

/// In front of a question of a model that was not sure.
const NOT_SURE: &str = "Not sure what you meant.";

/// What the model says of much that is for neither files nor a terminal: "mark
/// all my mail as read". It gets the sentence below.
const RUNS: &str = "Makase does not run commands or touch files.";
const NOTHING: &str = "Makase changes the desktop, opens things and moves windows. It has nothing for that.";

fn names_a_file(text: &str) -> bool {
    const FILES: &[&str] = &[
        "file", "folder", "director", "download", "document", "picture", "photo", "disk", "drive", "trash", "bin", "zip", "pdf", "usb", "command", "terminal", "script", "git",
        "run", "code", "ssh", "sudo", "server", "delete", "copy", "save", "rename",
    ];
    plain(text).iter().any(|word| FILES.iter().any(|file| word.starts_with(file)))
}

/// "Save this page as pdf" and "copy the address from the site" are for the browser.
fn is_on_a_page(text: &str) -> bool {
    let said = plain(text);
    said.windows(2)
        .any(|two| ["this", "the", "that"].contains(&two[0].as_str()) && ["page", "site", "website", "article", "email", "mail", "chat"].contains(&two[1].as_str()))
}

/// What a question back of the model is about. One about a thing that the request does
/// not name is no help: "teach my wife how to use this" got "Which browser?".
fn asks_beside(text: &str, question: &str) -> bool {
    const ABOUT: &[(&str, &[&str])] = &[
        ("Which browser", &["brows", "web", "internet", "link", "default", "firefox", "chrom", "brave"]),
        ("Which color", &["colo", "border", "outline", "tint", "hue"]),
        ("Which theme", &["theme", "dark", "light", "look", "colo", "style", "skin"]),
        (
            "Up, down or mute",
            &["vol", "sound", "audio", "music", "loud", "quiet", "mute", "speaker", "headphone", "noise", "noisy"],
        ),
    ];
    let said = plain(text);
    let named = |list: &[&str]| said.iter().any(|word| list.iter().any(|start| word.starts_with(start)));
    ABOUT.iter().any(|(start, list)| question.starts_with(start) && !named(list))
}

/// Why a request has no actions.
pub enum Failed {
    /// The model could not run.
    Model(String),
    /// Its reply was not in the reply form. This is the reply.
    Reply(String, String, Timing),
    /// What the request asks for is refused, and this says why.
    Refused(String, Timing),
}

fn names_a_part(text: &str) -> bool {
    const PARTS: &[&str] = &["bit", "part", "piece", "corner", "section", "area", "portion", "region"];
    let said = plain(text);
    (1..said.len()).any(|at| PARTS.contains(&said[at].as_str()) && !(said[at] == "bit" && said[at - 1] == "a"))
}

/// What the model adds to a plan that nobody asked for. "Restart pipewire, no sound
/// again" turned the sound off as well, and "only use the big screen, laptop panel
/// off" set a scale.
fn without_extras(text: &str, actions: &mut Vec<Action>) {
    let said = plain(text);
    let says = |list: &[&str]| said.iter().any(|word| list.iter().any(|start| word.starts_with(start)));
    let runs = |action: &Action, start: &[&str]| matches!(action, Action::Cmd { argv } if argv.starts_with(&words(start)));
    if actions.len() < 2 {
        return;
    }
    let restarts = actions.iter().any(|action| runs(action, &["restart"]));
    if restarts && !says(&["mut", "unmut", "silen", "quiet", "off"]) {
        actions.retain(|action| !runs(action, &["audio", "output", "volume", "mute-toggle"]));
    }
    let has_a_scale = says(&["scal", "zoom", "bigger", "smaller", "larger", "size", "everything", "resol"]) || text.contains(|c: char| c.is_ascii_digit());
    if !has_a_scale && actions.iter().any(|action| !runs(action, &["hyprland", "monitor", "scaling"])) {
        actions.retain(|action| !runs(action, &["hyprland", "monitor", "scaling"]));
    }
}

/// "Just this bit of the screen" is for an area that the user draws. The model
/// takes the word screen for all of it.
fn only_a_part(text: &str, actions: &mut [Action]) {
    for action in actions.iter_mut().filter(|_| names_a_part(text)) {
        if let Action::Cmd { argv } = action {
            if argv.starts_with(&words(&["capture", "screenshot", "fullscreen"])) {
                argv[2] = "region".into();
            }
        }
    }
}

/// What the model made of a request.
pub struct Understood {
    pub actions: Vec<Action>,
    pub timing: Timing,
    /// A part of the request that the actions say nothing about.
    pub left: Option<String>,
    /// A number of the request is in no action.
    pub lost: bool,
    /// The actions are about something else than the request names.
    pub strays: bool,
}

/// True when the model wrote these and was not sure of them. No steps means
/// no model was asked.
fn is_unsure(timing: &Timing) -> bool {
    timing.steps > 0 && timing.sureness < SURE
}

fn says_nothing(actions: &[Action]) -> bool {
    actions.is_empty() || actions.iter().any(is_talk)
}

/// True for a plan of the model's that nothing speaks against.
fn is_clear(text: &str, understood: &Result<Understood, Failed>) -> bool {
    understood
        .as_ref()
        .is_ok_and(|understood| !says_nothing(&understood.actions) && doubt(text, understood).is_none())
}

/// True if all that the cards want is in the plan of the model's.
fn agrees(pieces: &[Piece], understood: &Result<Understood, Failed>) -> bool {
    let Ok(understood) = understood else { return false };
    let has = |action: &Action| understood.actions.contains(action);
    pieces.iter().all(|piece| !matches!(piece, Piece::Card(reading) if !reading.actions.iter().all(has)))
}

/// What becomes of a card that the model picked. A guess shows nothing private and
/// asks nobody on the internet. The user takes the row.
fn of_a_guess(reading: Reading) -> Read {
    match Read::One(reading.clone()) {
        read if facts::on_enter(&read).is_some() => Read::Which(vec![reading]),
        read => read,
    }
}

/// Adds the actions that are not there yet.
fn add(all: &mut Vec<Action>, actions: Vec<Action>) {
    for action in actions {
        if !all.contains(&action) {
            all.push(action);
        }
    }
}

/// What a request asks for, settled against its words. The model reads it, but
/// for the parts about notifications, which it was never taught. `here` says
/// which programs this machine has, and `dirs` where it has them.
pub fn understand(typed: &str, model: &Model, lists: &Lists, grammar: &StaticGrammar, here: &dyn Fn(&str) -> bool, dirs: &[PathBuf]) -> Result<Understood, Failed> {
    let read = |text: &str| -> Result<Understood, Failed> {
        let mut understood = one_shot(text, understand_all(text, model, lists, grammar, here, dirs)?);
        only_a_part(text, &mut understood.actions);
        without_extras(text, &mut understood.actions);
        let strays = about::strays(&Request::read(text, lists, here).text, &understood.actions);
        Ok(Understood { strays, ..understood })
    };
    match notices::sort(typed) {
        None => read(typed),
        Some(sorted) => {
            let rest = sorted.rest.as_deref().map(read);
            joined(sorted, rest)
        }
    }
}

/// The parts about notifications, put together with what the model made of the
/// others.
fn joined(sorted: Sorted, read: Option<Result<Understood, Failed>>) -> Result<Understood, Failed> {
    let Sorted { before, after, waits, rest } = sorted;
    let nothing = before.is_empty() && after.is_empty();
    let mut understood = match read {
        Some(Ok(understood)) => understood,
        Some(Err(why)) if nothing || matches!(why, Failed::Model(_)) => return Err(why),
        None => Understood {
            actions: Vec::new(),
            timing: Timing::default(),
            left: None,
            lost: false,
            strays: false,
        },
        Some(Err(Failed::Reply(_, _, timing) | Failed::Refused(_, timing))) => Understood {
            actions: Vec::new(),
            timing,
            left: None,
            lost: false,
            strays: false,
        },
        Some(Err(Failed::Model(why))) => return Err(Failed::Model(why)),
    };
    // A question back is passed on, and its answer makes the rest. What was
    // refused or not understood is named beside what can be done.
    let refused = |action: &Action| matches!(action, Action::Handoff { .. });
    if !nothing && (understood.actions.is_empty() || understood.actions.iter().any(refused)) {
        understood.actions = [before, after].concat();
        understood.left = rest;
    } else if !says_nothing(&understood.actions) {
        understood.actions = [before, understood.actions, after].concat();
    }
    understood.left = understood.left.or(waits);
    Ok(understood)
}

/// How a part keeps a picture that was named before it: "copy it to the
/// clipboard", "save it". Every word has to be known.
fn keeps(part: &str) -> Option<&'static str> {
    const SMALL: &[&str] = &[
        "it",
        "that",
        "this",
        "the",
        "my",
        "to",
        "on",
        "in",
        "into",
        "and",
        "then",
        "put",
        "send",
        "a",
        "as",
        "please",
        "also",
        "image",
        "picture",
        "screenshot",
    ];
    let said = plain(part);
    let has = |list: &[&str]| said.iter().any(|word| list.contains(&word.as_str()));
    const COPY: &[&str] = &["copy", "clipboard"];
    const SAVE: &[&str] = &["save", "file", "disk"];
    let known = said.iter().all(|word| [SMALL, COPY, SAVE].iter().any(|list| list.contains(&word.as_str())));
    match (known, has(COPY), has(SAVE)) {
        (true, true, false) => Some("copy"),
        (true, false, true) => Some("save"),
        _ => None,
    }
}

const SHOTS: &[&str] = &["screenshot", "screenshots", "screengrab", "screencap", "capture", "snip", "snap", "grab", "shot", "picture"];

/// "Screenshot and copy to clipboard" is one picture. The model reads its
/// second half as another one, or the first half as left out.
fn one_shot(text: &str, mut understood: Understood) -> Understood {
    let parts = request::parts(text);
    let names_one = |part: &String| plain(part).iter().any(|word| SHOTS.contains(&word.as_str()));
    let taken: Vec<&String> = parts.iter().filter(|part| names_one(part) && keeps(part).is_none()).collect();
    let kept = parts.windows(2).find_map(|two| keeps(&two[1]).filter(|_| names_one(&two[0]) && keeps(&two[0]).is_none()));
    let ([_], Some(how)) = (taken.as_slice(), kept) else { return understood };
    let shoots = |action: &Action| matches!(action, Action::Cmd { argv } if argv.starts_with(&words(&["capture", "screenshot"])));
    let shots: Vec<usize> = (0..understood.actions.len()).filter(|at| shoots(&understood.actions[*at])).collect();
    if shots.is_empty() || shots.len() > 2 {
        return understood;
    }
    let area = |at: usize| match &understood.actions[at] {
        Action::Cmd { argv } => argv.get(2).cloned(),
        _ => None,
    };
    let said = plain(text);
    let says_where = said
        .iter()
        .any(|word| ["whole", "full", "fullscreen", "entire", "screen", "region", "area", "part", "window"].contains(&word.as_str()));
    // The area of the second picture is a guess of the model's, unless the
    // request names one.
    let first = area(shots[0]);
    let area = first.or_else(|| shots.get(1).filter(|_| says_where).and_then(|at| area(*at)));
    understood.actions[shots[0]] = Action::Cmd {
        argv: words(&["capture", "screenshot", area.as_deref().unwrap_or("smart"), how]),
    };
    if let Some(second) = shots.get(1) {
        understood.actions.remove(*second);
    }
    // Both halves are in the plan now.
    let is_half = |left: &String| keeps(left).is_some() || names_one(left);
    understood.left = understood.left.filter(|left| !is_half(left));
    understood
}

fn understand_all(typed: &str, model: &Model, lists: &Lists, grammar: &StaticGrammar, here: &dyn Fn(&str) -> bool, dirs: &[PathBuf]) -> Result<Understood, Failed> {
    let one = |request: &Request| -> Result<(Vec<Action>, Timing), Failed> {
        let (reply, timing) = model.reply(lists, &grammar.for_request(&request.hints), &request.text).map_err(Failed::Model)?;
        let actions = wire::parse_as(model.wire_version(), &reply, timing.ended != 0).map_err(|why| Failed::Reply(why, reply, timing))?;
        let actions = request.settle(actions, dirs).map_err(|why| Failed::Refused(why, timing))?;
        Ok((actions, timing))
    };
    // Each part comes back in later requests while the rest is typed. The model
    // reads it once and keeps the reply.
    let read = |part: &str| one(&Request::read(part, lists, here));
    let request = Request::read(typed, lists, here);
    let whole = |actions: Vec<Action>, timing| {
        Ok(Understood {
            lost: request.lost_a_number(&actions),
            actions,
            timing,
            left: None,
            strays: false,
        })
    };
    let parts = request.clauses();
    // "No sound, restart audio" and "the wifi is stuck, restart it" say what
    // is wrong and then what to do about it.
    let complains = parts.len() == 2 && {
        let (first, last) = (plain(&parts[0]), plain(&parts[1]));
        let ails = first[0] == "no" || first.iter().any(|word| ["is", "are", "isn't", "too", "keeps"].contains(&word.as_str()));
        ails && (first[0] == "no" || last.iter().any(|word| ["it", "them", "restart"].contains(&word.as_str())))
    };
    // The reply to the whole would most likely be thrown away here, so the
    // parts are read first. The rest of this function takes over when one is
    // not clear.
    if !complains && request.outgrows_a_reply(&parts) {
        let mut all: Vec<Action> = Vec::new();
        let mut timing = Timing::default();
        let mut clear = true;
        for part in &parts {
            match read(part) {
                Ok((actions, more)) if !is_unsure(&more) && !says_nothing(&actions) && !actions.iter().any(request::is_reminder) => {
                    timing.add(&more);
                    add(&mut all, actions);
                }
                Err(Failed::Model(why)) => return Err(Failed::Model(why)),
                _ => {
                    clear = false;
                    break;
                }
            }
        }
        // With three parts it is the pair of settings that leaves no room.
        if clear && (parts.len() != 3 || request.shares_a_verb() || all.iter().any(is_half)) {
            timing.sureness = 1.0;
            return whole(all, timing);
        }
    }
    let (actions, mut timing) = one(&request)?;
    // One reply holds three settings, so a longer list is read part by part.
    // So is one where the reply has fewer changes than the request has parts.
    let fits = !request.shares_a_verb()
        && !request.lost_a_number(&actions)
        && !says_nothing(&actions)
        && changes(&actions) >= parts.len()
        && !is_unsure(&timing)
        && request.left_out(&actions).is_none();
    if parts.len() < 2 || fits || actions.iter().any(request::is_reminder) {
        return whole(actions, timing);
    }
    if complains && !says_nothing(&actions) && !is_unsure(&timing) {
        return whole(actions, timing);
    }
    let sureness = timing.sureness;
    // Each part of the list, what it came to and whether that is unsure.
    type Reply = Option<(Vec<Action>, bool)>;
    let mut replies: Vec<(String, Reply)> = Vec::new();
    for part in parts {
        let reply = match read(&part) {
            Ok((actions, more)) => {
                timing.add(&more);
                Some((actions, !is_unsure(&more)))
            }
            Err(Failed::Model(why)) => return Err(Failed::Model(why)),
            Err(_) => None,
        };
        replies.push((part, reply));
    }
    // Each part was understood on its own.
    if replies
        .iter()
        .all(|(_, reply)| reply.as_ref().is_some_and(|(actions, sure)| *sure && !says_nothing(actions)))
    {
        let mut all: Vec<Action> = Vec::new();
        for (actions, _) in replies.into_iter().filter_map(|(_, reply)| reply) {
            add(&mut all, actions);
        }
        // The parts were sure, whatever the reply to the whole was.
        timing.sureness = 1.0;
        return whole(all, timing);
    }
    timing.sureness = sureness;
    if request.left_out(&actions).is_some() {
        let replies = replies.into_iter().map(|(part, reply)| (part, reply.map(|(actions, _)| actions))).collect();
        return whole(request.together(actions, replies), timing);
    }
    // The reply says there is too much. The part that was not clear is the
    // one to look at.
    if request::is_too_many(&actions) {
        let unclear = replies
            .iter()
            .find(|(_, reply)| !reply.as_ref().is_some_and(|(actions, sure)| *sure && !says_nothing(actions)));
        if let Some((part, _)) = unclear {
            return whole(vec![request::not_understood(part)], timing);
        }
    }
    // A part that means something of its own and is not in the plan.
    let left = replies.into_iter().find_map(|(part, reply)| match reply {
        Some((own, true)) if !says_nothing(&actions) && !own.iter().all(|action| actions.contains(action)) => Some(part),
        _ => None,
    });
    Ok(Understood {
        lost: request.lost_a_number(&actions),
        actions,
        timing,
        left,
        strays: false,
    })
}

/// Has the model read a request that is not typed to its end yet. It keeps the
/// reply for when it is. Nothing is planned and nothing is said about it.
pub fn read_ahead(request: &str, model: &Model, lists: &Lists, grammar: &StaticGrammar, paths: &Paths) {
    if matches!(state::asked(request), Asked::Change) {
        let request = in_minutes(request);
        let _ = understand(&request, model, lists, grammar, &|name| bind::is_here(name, &paths.app_dirs), &paths.app_dirs);
    }
}

/// The model knows minutes and no time of day.
fn in_minutes(request: &str) -> String {
    let digits = clock::in_digits(request).filter(|_| cover::asks_for_a_reminder(request));
    let request = digits.as_deref().unwrap_or(request);
    clock::now().map_or_else(|| request.to_string(), |now| clock::as_minutes(request, now))
}

/// Why the user should look twice at a plan.
#[derive(Debug, Clone, PartialEq)]
pub enum Doubt {
    /// The model was not sure.
    Guess,
    /// The request says what not to do, which the model reads past.
    Not,
    /// A part of the request is not in the plan.
    Left(String),
}

impl Doubt {
    pub fn write(&self, event: &mut Value) {
        event["unsure"] = match self {
            Doubt::Guess => "guess",
            Doubt::Not => "not",
            Doubt::Left(_) => "left",
        }
        .into();
        if let Doubt::Left(part) = self {
            event["left"] = part.as_str().into();
        }
        // The box asks for a second Enter. One from before this version does
        // too, as it goes by the tier.
        event["tier"] = json!(Tier::Confirm);
        event["once"] = false.into();
    }
}

/// True for an action that turns something off or leaves it be, as a request
/// with a "no" in it most often asks for.
fn turns_off(text: &str, action: &Action) -> bool {
    match action {
        Action::Cmd { argv } => {
            let off = ["off", "disable", "stay-awake", "opaque", "none", "sharp", "always", "hidden", "default"];
            let ends = ["stop", "clear"];
            switch::of(argv).is_some()
                || argv.last().is_some_and(|word| ends.iter().any(|end| word.ends_with(end)))
                || argv.last().is_some_and(|word| off.contains(&word.as_str()))
                || argv.first().is_some_and(|word| word == "dock")
                || argv.starts_with(&words(&["shell", "notifications"]))
                // "I don't like this wallpaper".
                || argv.last().is_some_and(|word| word == "next") && text.to_lowercase().contains("like")
                || Switch::ALL.iter().any(|switch| switch.toggle() == *argv && switch.wanted(text).is_some())
        }
        Action::Set { to, .. } => ["off", "0", "0s", "auto", "flat", "reset"].contains(&to.as_str()) || to.starts_with('-') || to.starts_with("down") || to == "default",
        Action::Unbind { .. } => true,
        _ => false,
    }
}

/// True for an action that carries a name or a text of the request as it was
/// typed. The model is often unsure where such a text ends or how a name it
/// has never seen goes on, and what it copied is there to read.
fn copies(text: &str, action: &Action) -> bool {
    let text = text.to_lowercase();
    let there = |word: &str| word.len() > 2 && text.contains(&word.to_lowercase());
    match action {
        Action::Cmd { argv } => {
            let line = argv.join(" ");
            let named = ["reminder ", "dock pin ", "dock unpin ", "theme install ", "theme bg set "]
                .iter()
                .any(|start| line.starts_with(start));
            named && argv.last().is_some_and(|word| there(word)) && (!line.starts_with("reminder") || text.contains("remind"))
        }
        Action::Bind { label, .. } => there(label),
        _ => false,
    }
}

/// Whether the request says what not to do in a way the plan may have missed.
pub fn negated(text: &str, actions: &[Action]) -> bool {
    let said = plain(text);
    let has = |word: &str| said.iter().any(|other| other == word);
    let runs = |phrase: &str| {
        let phrase: Vec<&str> = phrase.split(' ').collect();
        said.windows(phrase.len()).any(|words| words == phrase)
    };
    if [
        "anything but",
        "everything but",
        "all but",
        "but not",
        "except",
        "apart from",
        "leave alone",
        "without touching",
        "without changing",
        "instead of",
        "rather than",
    ]
    .iter()
    .any(|phrase| runs(phrase))
        || has("leave") && has("alone")
    {
        return true;
    }
    // "No", "without" and "disable" name what to turn off, which the model
    // was taught.
    let not = ["don't", "dont", "never", "stop", "shouldn't", "won't"].iter().any(|word| has(word))
        || runs("no longer")
        || said.windows(3).any(|words| words[0] == "do" && words[1] == "not" && words[2] != "disturb")
        || said
            .windows(2)
            .any(|words| ["should", "must", "can", "but", ""].contains(&words[0].as_str()) && words[1] == "not")
        || said.first().is_some_and(|word| word == "not");
    // In quotes, or after "remind me to", the words are the user's own text.
    not && !actions.iter().any(request::is_reminder) && !actions.iter().all(|action| turns_off(text, action))
}

/// True when the request says what is wrong and not what to do, and the plan
/// is more than the usual cure. "The touchpad stopped working" came out as
/// turning it off.
fn only_complains(text: &str, actions: &[Action]) -> bool {
    let said = plain(text);
    let has = |list: &[&str]| said.iter().any(|word| list.contains(&word.as_str()));
    let ails = has(&[
        "won't",
        "wont",
        "isn't",
        "isnt",
        "aren't",
        "doesn't",
        "doesnt",
        "can't",
        "cant",
        "stopped",
        "missing",
        "disappeared",
        "broken",
        "keeps",
        "gone",
    ]);
    let states = has(&["is", "are"]) && !has(&["should", "when", "that", "which"]);
    let too = has(&["too"]);
    if !ails && !states && !too {
        return false;
    }
    let cures = |action: &Action| match action {
        Action::Cmd { argv } => {
            let last = argv.last().map_or("", String::as_str);
            argv[0] == "restart" || argv[0] == "reminder" || too && ["up", "down", "raise", "lower", "+10%", "10%-"].contains(&last)
        }
        Action::Set { to, .. } => too && (to.starts_with("up") || to.starts_with("down")),
        _ => true,
    };
    !actions.iter().all(cures)
}

/// Why the user should look twice at a plan of the model's. The words of the
/// request are held against it last.
pub fn doubt(text: &str, understood: &Understood) -> Option<Doubt> {
    doubts(text, understood).1
}

/// What the model gives to doubt, and the doubt that counts for its plan.
fn doubts(text: &str, understood: &Understood) -> (Option<Doubt>, Option<Doubt>) {
    // The light of a screen that is named, and the plan is for the one in use.
    let dims = |action: &Action| matches!(action, Action::Cmd { argv } if argv.starts_with(&words(&["brightness", "display"])));
    if let Some(screen) = cover::other_screen(text).filter(|_| understood.actions.iter().any(dims)) {
        let own = doubt_of_model(text, understood).filter(|doubt| *doubt == Doubt::Guess);
        return (own, Some(Doubt::Left(screen)));
    }
    let own = doubt_of_model(text, understood);
    let all = own.clone().or_else(|| over(text, understood));
    (own, all)
}

/// What the plan leaves over of the request, as a doubt.
fn over(text: &str, understood: &Understood) -> Option<Doubt> {
    match says_nothing(&understood.actions) {
        true => None,
        false => doubt_of_left(&cover::left_over(text, &understood.actions)),
    }
}

/// A word for a thing or a way is the name `cover` has for it and not what the
/// user typed, so none of them is shown.
fn doubt_of_left(left: &Left) -> Option<Doubt> {
    match left {
        left if left.is_empty() => None,
        Left { not: true, .. } => Some(Doubt::Not),
        Left { order: Some(part), .. } => Some(Doubt::Left(part.clone())),
        _ => Some(Doubt::Guess),
    }
}

/// Plans the model falls back to, each with what a request for it says. Without
/// such a word they were right in none of the labeled requests. Where it says
/// `true` only a plan in doubt counts.
const FALLBACKS: &[(&str, &[&str], bool)] = &[
    ("trigger.capture.screenrecord", &["rec", "film", "captur", "clip", "cast", "video", "footage"], false),
    (
        "remove.",
        &[
            "unins", "remov", "delet", "rid", "throw", "kick", "purg", "drop", "wipe", "trash", "ditch", "nuke", "get", "take",
        ],
        false,
    ),
    // "Change the channel" is for a TV.
    (
        "update.channel",
        &["update", "omarchy", "release", "dev", "stable", "edge", "rc", "branch", "version"],
        false,
    ),
    (
        "mute-toggle",
        &["mut", "silen", "quiet", "off", "shut", "kill", "hush", "noise", "stop", "no ", "turn of"],
        true,
    ),
];

/// Whether this is such a plan and no word of the request asks for it.
fn falls_back(text: &str, action: &Action, in_doubt: bool) -> bool {
    let text = text.to_lowercase();
    let argv = match action {
        Action::Cmd { argv } => argv,
        Action::Set { key, .. } => return in_doubt && is_for_another_wish(&text, std::slice::from_ref(key)),
        _ => return false,
    };
    let says = |asks: &[&str]| asks.iter().any(|ask| text.contains(ask)) || plain(&text).iter().any(|word| request::is_slip(word, &["record", "recording", "remove", "uninstall"]));
    let does = |name: &str| argv.last().is_some_and(|last| last.starts_with(name));
    FALLBACKS.iter().any(|(name, asks, needs_doubt)| does(name) && (in_doubt || !needs_doubt) && !says(asks)) || in_doubt && is_for_another_wish(&text, argv)
}

/// Guesses that were wrong whenever the request had none of these words. A plan
/// in doubt needs more than the name in it: "put Steam on 5" installs nothing,
/// and "put Discord on the other workspace" is not about the dock.
const NEEDS: &[(&str, &[&str])] = &[
    (
        "menu summon install.",
        &["install", "get ", "download", "set up", "setup", "add", "need", "want", "have ", "instal"],
    ),
    ("menu summon update.", &["updat", "upgrad", "latest", "newest", "version", "refresh", "password", "clock"]),
    (
        "toggle nightlight on",
        &["night", "warm", "eye", "blue", "orange", "yellow", "amber", "red", "sleep", "evening", "late"],
    ),
    (
        "toggle idle stay-awake",
        &[
            "awake", "sleep", "lock", "screen", "monitor", "display", "dark", "black", "off", "idle", "stay", "blank", "saver", "suspend", "wake", "nap", "doze", "caffein",
            "alive",
        ],
    ),
    ("misc.focus_on_activate", &["app", "window", "steal", "activ", "jump"]),
    ("dock pin ", &["dock", "pin", "favo", "launcher"]),
    ("dock unpin ", &["dock", "pin", "favo", "launcher"]),
    (
        "restart audio",
        &[
            "restart", "reset", "reload", "reboot", "fix", "work", "broke", "stuck", "crack", "stutter", "glitch", "dead", "gone", "no sound", "hear", "on again",
        ],
    ),
];

fn is_for_another_wish(text: &str, argv: &[String]) -> bool {
    let line = argv.join(" ");
    let lacks = NEEDS.iter().any(|(start, asks)| line.starts_with(start) && !asks.iter().any(|ask| text.contains(ask)));
    // "Pin this video so it stays in view".
    let pins_nothing = ["dock pin this", "dock pin it", "dock pin that"].contains(&line.as_str());
    // "Delete all his games" came out as the entry for the Xbox controllers.
    let names_entry = |entry: &str| {
        let together: String = text.split_whitespace().collect();
        entry.split(['.', '-']).any(|name| name.len() < 3 || together.contains(name.trim_end_matches('s')))
    };
    let entry = line.strip_prefix("menu summon remove.").and_then(|route| route.split_once('.')).map(|(_, entry)| entry);
    lacks || pins_nothing || entry.is_some_and(|entry| !names_entry(entry))
}

/// "Bluetooth goes off all the time stop it" came out as Bluetooth off, and "it never
/// goes to sleep" as staying awake. Both plan what the request complains about.
fn is_the_trouble(text: &str, actions: &[Action]) -> bool {
    let said = plain(text);
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    let has = |list: &[&str]| said.iter().any(|word| list.contains(word));
    let ends_in = |list: &[&str]| {
        actions
            .iter()
            .any(|action| matches!(action, Action::Cmd { argv } if argv.last().is_some_and(|last| list.contains(&last.as_str()))))
    };
    let wants_an_end = matches!(said[..], [.., "stop", "it" | "that" | "this"]);
    let goes_off = has(&["goes", "turns", "switches", "shuts", "keeps"]) && has(&["off"]);
    let never_sleeps = said.windows(2).any(|pair| pair[0] == "never" && ["goes", "sleeps", "falls"].contains(&pair[1]));
    wants_an_end && goes_off && ends_in(&["off", "mute"]) || never_sleeps && ends_in(&["stay-awake"])
}

/// Why there is no plan, for a request that asks for something Makase cannot do
/// or that the model only guessed at. `None` leaves the reply as it is.
fn refusal(text: &str, understood: &Understood, doubt: Option<&Doubt>) -> Option<String> {
    if let Some(why) = cover::elsewhere(text) {
        return Some(why);
    }
    let actions = &understood.actions;
    let guessed = is_unsure(&understood.timing);
    let in_doubt = doubt.is_some();
    let is_fallback = actions.iter().any(|action| falls_back(text, action, in_doubt));
    // The model was sure of Retro 82 for "you don't need to change the theme".
    if cover::wants_nothing(text) || cover::takes_back(text) {
        return Some(guard::SAID_NOT_TO.into());
    }
    if let Some(why) = cover::no_new_reminder(text, actions)
        .or_else(|| cover::no_package(text, actions))
        .or_else(|| cover::no_such_thing(text, actions))
    {
        return Some(why.into());
    }
    if is_the_trouble(text, actions) {
        return Some(NO_IDEA.into());
    }
    if !says_nothing(actions) && !in_doubt && !is_fallback {
        if let Some(why) = cover::stays_as_set(text).filter(|_| actions.iter().any(request::is_reminder)) {
            return Some(why.into());
        }
        let is_elsewhere = actions.iter().any(|action| matches!(action, Action::Bind { .. })) && cover::is_key_of_a_program(text);
        if is_elsewhere {
            return Some(cover::INSIDE.into());
        }
        if cover::is_once_later(text) && cover::is_timed(actions) {
            return cover::cannot(text, false);
        }
        if let Some(why) = cover::surely_cannot(text) {
            return Some(why.into());
        }
        // "Add a calculator widget" came out as the list of packages.
        let is_package = |action: &Action| matches!(action, Action::Cmd { argv } if argv.last().is_some_and(|route| route == "install.package"));
        if let Some(why) = cover::not_on_linux(text).filter(|_| actions.iter().any(is_package)) {
            return Some(why);
        }
        // "Download this video" opened it too.
        // "Delete the old drafts from downloads" came out as the list of apps.
        let removes = |action: &Action| matches!(action, Action::Cmd { argv } if argv.last().is_some_and(|route| route.starts_with("remove.")));
        if plain(text).iter().any(|word| word == "download") && actions.iter().any(is_package) || actions.iter().any(removes) {
            if let Some(why) = cover::cannot(text, false) {
                return Some(why);
            }
        }
        let widget = plain(text).into_iter().find(|word| ["widget", "widgets"].contains(&word.as_str()));
        return widget.filter(|_| actions.iter().any(is_package)).map(|word| format!("Makase has nothing for \"{word}\"."));
    }
    // A setting such as "keep the pointer still when windows change" is about the
    // condition, and the model being unsure of it changes nothing there.
    let are_settings = actions.iter().all(|action| matches!(action, Action::Set { .. }));
    // "Stay awake unless I walk away" wants somebody to look whether I do.
    let keeps_awake = actions
        .iter()
        .any(|action| matches!(action, Action::Cmd { argv } if argv.starts_with(&words(&["toggle", "idle"]))));
    let has_an_end = keeps_awake && cover::has_an_exception(text);
    let is_timed = (!guessed || are_settings) && cover::is_timed(actions) && !cover::is_once_later(text) && !has_an_end;
    if let Some(why) = cover::not_on_linux(text) {
        return Some(why);
    }
    if let Some(why) = cover::cannot(text, is_timed) {
        // "Take a screenshot and mail it to Lena" gets its first half, and the
        // box names the other.
        let rest = |part: &String| text.to_lowercase().replacen(&part.to_lowercase(), "", 1);
        let is_named = matches!(doubt, Some(Doubt::Left(part)) if !guessed && cover::cannot(part, false).is_some() && cover::left_over(&rest(part), actions).is_empty());
        return (!is_named).then_some(why);
    }
    // "I'm cold, don't turn the fan off" came out as keeping the screen awake.
    if in_doubt && cover::only_forbids(text) && leaves_as_is(text) {
        return Some(guard::SAID_NOT_TO.into());
    }
    // A question back is no answer to "please don't restart now", and neither is
    // "not sure what you meant".
    let gives_nothing = says_nothing(actions);
    // "I don't like this wallpaper" and "I don't need the bar" do ask for something.
    let complains = ["i don't ", "i dont ", "i do not "].iter().any(|start| text.to_lowercase().contains(start));
    if gives_nothing && !complains && cover::only_forbids(text) {
        return Some(guard::SAID_NOT_TO.into());
    }
    if says_nothing(actions) {
        return None;
    }
    // "Do not turn off the bluetooth, my mouse needs it" came out as turning it off.
    let ends_it = |action: &Action| match action {
        Action::Cmd { argv } => argv
            .last()
            .is_some_and(|last| ["off", "disable", "hidden", "close"].contains(&last.as_str()) || last.ends_with(".stop")),
        Action::Set { to, .. } => to == "off",
        _ => false,
    };
    let says_off = || plain(text).iter().any(|word| ["off", "disable", "hide", "close", "stop", "end"].contains(&word.as_str()));
    let does_it = says_off() && actions.iter().any(ends_it);
    if doubt == Some(&Doubt::Not) && (negated(text, actions) || does_it) && cover::only_forbids(text) {
        return Some(guard::SAID_NOT_TO.into());
    }
    // The list of packages is what the model falls back to for "add milk to my
    // shopping list". It says so itself when it is not sure.
    let said = plain(text);
    let lists_packages = |action: &Action| {
        let named = ["install", "uninstall", "remove", "package", "app", "program", "software"];
        matches!(action, Action::Cmd { argv } if argv.last().is_some_and(|route| ["install.package", "remove.package"].contains(&route.as_str())))
            && !said.iter().any(|word| named.contains(&word.as_str()))
            // "Get me docker", and not "get rid of it".
            && !said.windows(2).any(|two| two[0] == "get" && two[1] != "rid")
    };
    // It makes a reminder of what it cannot place, too. "Hang up" became one in
    // ten minutes. "Battery ok for a 2 hour movie?" has a length and wants none.
    let makes_up_a_time = |action: &Action| {
        matches!(action, Action::Cmd { argv } if argv.len() > 1 && argv[0] == "reminder" && argv[1].starts_with(|c: char| c.is_ascii_digit()))
            && (!cover::names_a_time(text) || remind::is_about_something_else(text))
    };
    // "Don't pause the film" wants nothing, whatever the model made of it.
    let no_idea = || if !complains && cover::only_forbids(text) { guard::SAID_NOT_TO } else { NO_IDEA };
    // "Battery ok for a 2 hour movie?" asks, and the time in it is for no reminder.
    let asks = text.trim_end().ends_with('?') && !cover::asks_for_a_reminder(text) && actions.iter().any(request::is_reminder);
    // "Move lunch with Tom to friday" came out as a key for a program called so.
    let has_a_key = || {
        const KEYS: &[&str] = &[
            "super",
            "ctrl",
            "control",
            "alt",
            "shift",
            "key",
            "keys",
            "keybind",
            "keybinding",
            "shortcut",
            "hotkey",
            "bind",
            "map",
            "press",
            "button",
            "combo",
            "win",
        ];
        text.contains('+')
            || said
                .iter()
                .any(|word| KEYS.contains(&word.as_str()) || word.starts_with('f') && word[1..].parse::<u8>().is_ok())
    };
    let binds = actions.iter().any(|action| matches!(action, Action::Bind { .. })) && !has_a_key();
    if is_fallback || asks || binds || actions.iter().any(|action| lists_packages(action) || makes_up_a_time(action)) {
        return Some(no_idea().into());
    }
    // The model had something else in mind, and a word of the request is for
    // nothing in its plan. Such a plan was wrong far more often than right.
    let asks_for_it = || {
        let left = cover::left_over(text, actions);
        // "Keep awake until the download is done" asks for it in front, and the
        // rest says how long.
        let lower = text.to_lowercase();
        let front = [" until ", " till ", " while "].iter().find_map(|word| lower.split_once(word)).map(|(front, _)| front);
        if actions.iter().all(request::is_reminder) && cover::asks_for_a_reminder(text) || front.is_some_and(|front| cover::left_over(front, actions).is_empty()) {
            return true;
        }
        // "Take a picture of just this bit of the screen" names no other thing.
        let is_area = |action: &Action| matches!(action, Action::Cmd { argv } if argv.starts_with(&words(&["capture", "screenshot", "region"])));
        if names_a_part(text) && actions.iter().all(is_area) && left.things.iter().all(|thing| SHOTS.contains(&thing.as_str()) || thing == "screen") {
            return true;
        }
        // The parts of a list are read on their own, and the sureness is of the whole.
        let is_list = actions.len() > 1 && matches!(doubt, Some(Doubt::Left(_)));
        let is_near = (understood.timing.sureness >= NEAR || is_list) && doubt != Some(&Doubt::Not);
        left.is_empty() || is_near && cover::is_asked_for(text, actions, &left) || actions.iter().all(|action| copies(text, action))
    };
    (guessed && !asks_for_it()).then(|| no_idea().into())
}

/// Whether what is forbidden takes no change to keep off. "Don't lock the screen"
/// does, because the screen locks on its own.
fn leaves_as_is(text: &str) -> bool {
    const VERBS: &[&str] = &["turn", "switch", "mute", "unmute", "close", "quit", "restart", "reboot", "raise", "lower", "pause"];
    const ON_ITS_OWN: &[&str] = &[
        "screen",
        "screens",
        "monitor",
        "display",
        "lock",
        "sleep",
        "suspend",
        "idle",
        "awake",
        "light",
        "login",
        "startup",
        "boot",
        "automatically",
        "itself",
    ];
    let all = plain(text);
    let forbids = all
        .windows(2)
        .any(|two| ["don't", "dont", "never", "not"].contains(&two[0].as_str()) && VERBS.contains(&two[1].as_str()));
    forbids && !all.iter().any(|word| ON_ITS_OWN.contains(&word.as_str()))
}

/// True if all of it changes one thing. Of "bar left" and "bar right" the plan
/// keeps one, and "brighter and darker" comes to nothing.
fn is_one_thing(actions: &[Action]) -> bool {
    let place = |action: &Action| match action {
        Action::Cmd { argv } => argv.split_last().map(|(_, place)| place.to_vec()),
        _ => None,
    };
    actions.len() == 1
        || actions
            .first()
            .and_then(place)
            .is_some_and(|first| actions.iter().all(|action| place(action).as_ref() == Some(&first)))
}

fn doubt_of_model(text: &str, understood: &Understood) -> Option<Doubt> {
    if says_nothing(&understood.actions) {
        None
    } else if cover::elsewhere(text).is_some() || cover::may_be_elsewhere(text) {
        Some(Doubt::Guess)
    } else if negated(text, &understood.actions) {
        Some(Doubt::Not)
    } else if let Some(part) = &understood.left {
        Some(Doubt::Left(part.clone()))
    } else if let Some(part) = guard::no_install(text, &understood.actions) {
        Some(Doubt::Left(part))
    } else if let Some(part) = guard::second_wish(text).filter(|_| is_one_thing(&understood.actions)) {
        Some(Doubt::Left(part))
    } else {
        let is_off = only_complains(text, &understood.actions) || guard::misses_a_screen(text, &understood.actions);
        if understood.lost
            || understood.strays
            || is_off
            || guard::only_tells(text)
            || guard::reminds_again(text, &understood.actions)
            || guard::wants_to_wake(text)
            || guard::mutes_at(text, &understood.actions)
            || guard::keeps_who_awake(text, &understood.actions)
        {
            return Some(Doubt::Guess);
        }
        let copied = understood.actions.iter().all(|action| copies(text, action));
        (is_unsure(&understood.timing) && !copied).then_some(Doubt::Guess)
    }
}

/// The keys of this desktop and the search over them, the menu and the
/// manual. Reading the keys takes Omarchy a while, so a session starts on it
/// as the box opens.
pub struct Near {
    /// The cards a request is most like. Empty for a model without the form of `pick`.
    pub cards: Vec<&'static Card>,
    /// The request is still typed, so a private answer has to wait.
    pub typing: bool,
    /// The session gives the answers that take long itself. It finds them in `slow`.
    pub leaves_slow: bool,
    pub slow: Option<Read>,
    /// What the cards asked in the last answer. The session keeps it open.
    pub asks: Option<Read>,
    reading: Option<std::thread::JoinHandle<Option<String>>>,
    keys: OnceCell<Option<String>>,
    index: OnceCell<Index>,
}

fn read_keys(sys: &dyn System) -> Option<String> {
    let out = sys.run("omarchy", &words(&["menu", "keybindings", "--print"])).ok()?;
    (out.ok && !out.stdout.trim().is_empty()).then_some(out.stdout)
}

impl Near {
    /// Nothing is read until it is asked for.
    pub fn later() -> Near {
        Near {
            reading: None,
            cards: Vec::new(),
            typing: false,
            leaves_slow: false,
            slow: None,
            asks: None,
            keys: OnceCell::new(),
            index: OnceCell::new(),
        }
    }

    pub fn soon() -> Near {
        Near {
            reading: std::thread::Builder::new().spawn(|| read_keys(&RealSystem)).ok(),
            leaves_slow: true,
            ..Near::later()
        }
    }

    /// Whether the thread still reads the keys.
    fn is_reading(&self) -> bool {
        self.reading.as_ref().is_some_and(|thread| !thread.is_finished())
    }

    /// The keys, if they are here by now. A plan does not wait for them.
    fn at_hand(&mut self) -> Option<&str> {
        if self.reading.as_ref().is_some_and(std::thread::JoinHandle::is_finished) {
            let read = self.reading.take().and_then(|thread| thread.join().ok()).flatten();
            let _ = self.keys.set(read);
        }
        self.keys.get()?.as_deref()
    }

    fn keys(&mut self, sys: &dyn System) -> Option<&str> {
        if let Some(thread) = self.reading.take() {
            let _ = self.keys.set(thread.join().ok().flatten());
        }
        self.keys.get_or_init(|| read_keys(sys)).as_deref()
    }

    /// The keys as they are now. One may have been bound since the box opened.
    fn fresh_keys(&mut self, sys: &dyn System) -> Option<&str> {
        // The first reading is still under way, so it is new.
        if !self.is_reading() {
            if let Some(keys) = read_keys(sys) {
                *self = Near {
                    keys: OnceCell::from(Some(keys)),
                    cards: std::mem::take(&mut self.cards),
                    typing: self.typing,
                    leaves_slow: self.leaves_slow,
                    ..Near::later()
                };
            }
        }
        self.keys(sys)
    }

    pub fn search(&mut self, text: &str, sys: &dyn System, paths: &Paths) -> Vec<Row> {
        self.keys(sys);
        let keys = self.keys.get().and_then(|keys| keys.as_deref());
        self.index.get_or_init(|| Index::new(paths, keys)).search(text)
    }
}

/// Whether a question back, or a reason, is about something that the request does
/// not name. The model asked "Which app?" for a sign that is on no key.
fn is_beside(request: &str, said: &str) -> bool {
    const ABOUT: &[(&str, &[&str])] = &[
        (
            "Which theme?",
            &["them", "look", "dark", "light", "style", "mode", "skin", "color", "colour", "appear", "white", "black"],
        ),
        (
            "What should it do?",
            &["key", "bind", "super", "ctrl", "control", "alt", "button", "map", "press", "shortcut", "+"],
        ),
        (
            "Which keys?",
            &["key", "bind", "super", "ctrl", "control", "alt", "button", "map", "press", "shortcut", "+"],
        ),
        ("Escape, Ctrl, Super or Backspace?", &["caps", "lock", "key", "map"]),
        (
            "Which app?",
            &[
                "app", "program", "open", "start", "launch", "run", "install", "remove", "pin", "dock", "key", "close", "default",
            ],
        ),
        (
            "In how many minutes?",
            &[
                "remind", "timer", "alarm", "minute", "hour", "wake", "ping", "tell", "nudge", "note", "later", "shout", "poke", "beep",
            ],
        ),
        ("Which image?", &["image", "picture", "photo", "background", "wallpaper", "backdrop"]),
        ("Makase can close this window", &["clos", "quit", "kill", "exit", "hide", "end", "shut", "rid"]),
    ];
    let said = said.trim_start_matches("Not sure what you meant. ");
    let all = plain(request);
    let about = ABOUT.iter().find(|(start, _)| said.starts_with(start));
    about.is_some_and(|(_, starts)| {
        !all.iter()
            .any(|word| starts.iter().any(|start| word.starts_with(start) || *start == "+" && word.contains('+')))
    })
}

/// What answered a request. `MAKASE_TIMING` and `makase eval` name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    /// It goes on from the plan applied last.
    Follow,
    /// A slash command, a color, a notification or a name.
    Words,
    Cards,
    /// The desktop, for a question about it.
    Desktop,
    Model,
    /// The model, which picked one of the cards it was given.
    Pick,
}

/// The card that answers what somebody asks how to see: "find out my IP address".
pub fn told_by(what: &str, here: &Here) -> Option<Read> {
    const SEES: &[&str] = &["find out", "look up", "find", "see", "check", "know", "tell", "get", "view", "look at", "read"];
    let rest = SEES.iter().find_map(|sees| what.strip_prefix(sees)?.strip_prefix(' '))?;
    // "Which GPU I have" in the order of a question.
    let asked = ["i have", "i am on", "i'm on"].iter().find_map(|end| {
        let front = rest.strip_suffix(end)?;
        Some(format!("{front}{}", if *end == "i have" { "do i have" } else { "am i on" }))
    });
    // "What 12 times 12 is".
    let asked = asked.or_else(|| Some(format!("what is {}", rest.strip_prefix("what ")?.strip_suffix(" is")?)));
    let ways = [asked.unwrap_or_else(|| rest.to_string()), format!("what is {rest}"), format!("show me {rest}")];
    ways.iter().map(|way| crate::read_cards(way, here)).find(|read| {
        let tells = |reading: &Reading| reading.card.is_some_and(|card| matches!(card.how, How::Tell(_)));
        matches!(read, Read::One(reading) if tells(reading))
    })
}

/// What it takes to answer one request.
pub struct Desk<'a> {
    pub model: &'a Model,
    pub grammar: &'a StaticGrammar,
    pub here: Here<'a>,
    pub near: &'a mut Near,
    /// The box has the rows of this request already.
    pub has_rows: bool,
    /// The rows in the event, with what they do, which the event does not say.
    pub rows: Vec<Row>,
}

/// Words to read, and nothing to apply. A box from before answers shows it as
/// it shows a question.
pub fn answer(text: &str) -> Value {
    json!({ "event": "question", "kind": "answer", "text": text })
}

/// Omarchy moves and drops things between releases. What is gone from its
/// place may still be somewhere else.
pub fn is_gone(why: &str) -> bool {
    why.starts_with("this Omarchy")
}

pub fn gone(why: &str) -> Value {
    json!({ "event": "handoff", "reason": why.replacen('t', "T", 1) + "." })
}

impl Desk<'_> {
    fn found(&mut self, text: &str, mut event: Value) -> Value {
        if self.has_rows {
            return event;
        }
        let rows = self.near.search(text, self.here.sys, self.here.paths);
        if !rows.is_empty() {
            event["found"] = json!(rows);
        }
        event
    }

    /// One request through the model and the planner. Returns the event that
    /// goes to the box. A plan is saved on the way, as the one on screen.
    pub fn answer(&mut self, request: &str) -> Result<(Value, Timing, By), String> {
        if asks::is_exchange(request) {
            let event = answer("Makase does not know exchange rates. They are not on this computer.");
            return Ok((event, Timing::default(), By::Desktop));
        }
        if let Some(event) = self.each(request)? {
            return Ok((event, Timing::default(), By::Desktop));
        }
        if let Some(way) = asks::by_topic(request) {
            return self.question(&way, Asked::State).map(|(event, timing)| (event, timing, By::Desktop));
        }
        match state::asked(request) {
            Asked::Change => self.change(request),
            question => self.question(request, question).map(|(event, timing)| (event, timing, By::Desktop)),
        }
    }

    /// The answers to several questions in one request. `None` unless there is one to
    /// each of them, because half an answer looks like a whole one.
    fn each(&mut self, request: &str) -> Result<Option<Value>, String> {
        let Some(parts) = asks::several(request) else { return Ok(None) };
        let mut told: Vec<String> = Vec::new();
        for part in &parts {
            let read = crate::read_cards(part, &self.here);
            let tells = |reading: &Reading| reading.card.is_some_and(|card| matches!(card.how, How::Tell(_)));
            let event = match &read {
                // What waits for Enter is asked for on its own.
                read if facts::on_enter(read).is_some() => None,
                Read::One(reading) if tells(reading) => crate::by_card(read.clone(), &self.here)?,
                Read::No if state::is_told(part) => Some(self.question(part, Asked::State)?.0),
                _ => None,
            };
            let Some(text) = event.as_ref().and_then(|event| event["text"].as_str()) else {
                return Ok(None);
            };
            if !told.iter().any(|one| one == text) {
                told.push(text.into());
            }
        }
        Ok(Some(answer(&told.join(" "))))
    }

    /// The menu in which somebody chooses what "where do I change" asks about.
    fn place(&self, request: &str, what: &str) -> Option<Value> {
        self.in_menu(&[state::menu_for(request, what)?])
    }

    /// The first of these entries that the menu of this Omarchy has, with a row that
    /// opens it.
    fn in_menu(&self, ids: &[&str]) -> Option<Value> {
        let entries = menu::entries(self.here.paths);
        let (opens, path) = ids.iter().find_map(|id| find::around(id, &entries))?;
        let row = Row {
            open: Some(format!("menu:{opens}")),
            ..Row::new(Place::Menu, path.join(" > "))
        };
        let mut event = answer(&format!("That is in the Omarchy menu, under {}.", path.join(" > ")));
        event["found"] = json!([row]);
        Some(event)
    }

    fn question(&mut self, request: &str, question: Asked) -> Result<(Value, Timing), String> {
        // "Tell me when the battery is full" wants to hear of it later.
        let waits = ["tell me when ", "tell me once ", "tell me as soon ", "let me know ", "warn me ", "notify me "];
        let is_for_later = matches!(question, Asked::State) && waits.iter().any(|start| request.to_lowercase().starts_with(start));
        if is_for_later || matches!(question, Asked::What) {
            if let Some(why) = cover::cannot(request, false) {
                return Ok((self.found(request, answer(&why)), Timing::default()));
            }
        }
        // "How do I know which GPU I have" has the order of no question.
        // The cards have read the words as they were typed. Without a remark around the
        // question one of them may fit after all.
        let has_remark = request.split_whitespace().count() > state::plain(request).replace("what is", "whats").split(' ').count() + 1;
        if matches!(question, Asked::What | Asked::State) && (has_remark || state::topic(request).is_none()) {
            if let Some(read) = told_by(&format!("know {}", state::plain(request)), &self.here) {
                if let Some(event) = self.by_card(&read)? {
                    return Ok((event, Timing::default()));
                }
            }
        }
        // "Where do I change the mouse speed" asks for the place, and not for a speed.
        if !matches!(question, Asked::Change | Asked::Password | Asked::Key(_)) {
            if let Some(event) = state::menus_for(request).and_then(|ids| self.in_menu(ids)) {
                return Ok((event, Timing::default()));
            }
            if let Some(line) = state::panel_for(request, self.near.keys(self.here.sys).unwrap_or("")) {
                return Ok((answer(&line), Timing::default()));
            }
        }
        match question {
            Asked::Change => self.change(request).map(|(event, timing, _)| (event, timing)),
            Asked::Makase => Ok((answer(state::ABOUT), Timing::default())),
            // "What's the wifi password here so I can share it" has its card after all.
            Asked::Password if state::is_of_others(request) => Ok((answer("Makase only knows the password of the Wi-Fi you are on."), Timing::default())),
            Asked::Password => {
                const WANTS: &[&str] = &["which", "what", "what's", "whats", "see", "show", "give", "tell", "need", "forgot", "get", "find", "have"];
                let is_wanted = request.to_lowercase().split_whitespace().any(|word| WANTS.contains(&word) || word == "wants");
                let card = is_wanted.then(|| crate::read_cards("wifi password", &self.here));
                let event = card.map(|read| self.by_card(&read)).transpose()?.flatten();
                Ok((event.unwrap_or_else(|| answer(state::PASSWORD)), Timing::default()))
            }
            // A key may have been bound a moment ago, so this one is not kept.
            Asked::Key(chord) => match read_keys(self.here.sys) {
                Some(keys) => Ok((answer(&state::key_does(&chord, &keys)), Timing::default())),
                None => Err("could not read the current keybindings".into()),
            },
            Asked::KeysFor(what) => {
                if let Some(line) = self.keys_by_name(&what)? {
                    return Ok((answer(&line), Timing::default()));
                }
                let (known, timing) = self.known(&what)?;
                let keys = self.near.keys(self.here.sys).unwrap_or("");
                let line = known
                    .iter()
                    .find_map(|action| state::shortcut(action, keys).map(|(does, chord)| format!("{does}: {chord}")));
                let event = match line {
                    Some(line) => answer(&line),
                    None => self.found(&what, answer("No key for that was found.")),
                };
                Ok((event, timing))
            }
            Asked::HowTo(what) => {
                // "How do I find out my IP address" wants the address.
                if let Some(read) = told_by(&what, &self.here) {
                    if let Some(event) = self.by_card(&read)? {
                        return Ok((event, Timing::default()));
                    }
                }
                // No key does "set the resolution to 1080p", and a card does. Nor does one
                // answer what the card asks for. "Close an app" and "cancel a timer" have
                // a key all the same.
                let has_no_key = |card: &crate::cards::Card| matches!(card.how, How::Do(Owner::Screen | Owner::Timer)) && card.id != "timer.stop";
                let sets = match crate::read_cards(&what, &self.here) {
                    Read::One(reading) => !reading.values.is_empty() && reading.card.is_some_and(has_no_key),
                    Read::Needs(open) => has_no_key(open.card),
                    _ => false,
                };
                if let Some(line) = if sets { None } else { self.keys_by_name(&what)? } {
                    return Ok((answer(&line), Timing::default()));
                }
                if let Some(event) = self.place(request, &what) {
                    return Ok((event, Timing::default()));
                }
                let (event, timing) = match self.card_for(&what)? {
                    Some(event) => (event, Timing::default()),
                    None => self.change(&what).map(|(event, timing, _)| (event, timing))?,
                };
                // Enter on a question should not lock the screen. With a key
                // to name, the key is the answer.
                Ok(match (event["summary"].as_str(), event["shortcut"].as_str()) {
                    (Some(does), Some(keys)) => (answer(&format!("{does}: {keys}")), timing),
                    // A guess at a change says nothing about how it is done.
                    // Nor is "search in this page" one for the web.
                    _ if event["card"] == "open.search" && names_a_place(&what) => (answer("Makase cannot tell how to do that."), timing),
                    // "How do I fix a flat tire" got "Which side" for an answer.
                    _ if event["unsure"] == "guess"
                        || event["text"] == request::WHAT
                        || event["reason"] == NO_IDEA
                        || event["text"].as_str().is_some_and(|text| text.starts_with(NOT_SURE)) =>
                    {
                        let place = state::menus_of(&what).and_then(|ids| self.in_menu(ids));
                        (place.unwrap_or_else(|| self.found(&what, answer("Makase cannot tell how to do that."))), timing)
                    }
                    _ => (event, timing),
                })
            }
            // One fact about the desktop is no answer to a whole story.
            // `wttr.in` is asked about here and now, and nothing else knows the weather.
            Asked::What | Asked::State if state::asks_for_weather(request) => {
                const HERE: &str = "Makase only knows the weather here and now. For that, type: weather";
                let is_there = request.to_lowercase().split_whitespace().any(|word| ["in", "for", "at"].contains(&word));
                let more = if is_there { ". To set it to another city, type: set the weather place to Lisbon" } else { "" };
                let event = answer(&format!("{HERE}{more}"));
                Ok((event, Timing::default()))
            }
            Asked::State if state::is_long(request) => {
                let event = self.found(request, answer("Makase only answers short questions about how this desktop is set."));
                Ok((event, Timing::default()))
            }
            Asked::What => {
                let event = self.found(request, answer("Makase cannot answer that."));
                Ok((event, Timing::default()))
            }
            Asked::State => self.state(request),
        }
    }

    /// The key for something, as it is bound now. A card knows more ways to say a
    /// thing than the names of the keys do, so it goes before those.
    fn keys_by_name(&mut self, what: &str) -> Result<Option<String>, String> {
        if let Some(line) = self.near.fresh_keys(self.here.sys).and_then(|keys| state::known_keys(what, keys)) {
            return Ok(Some(line));
        }
        let keys = self.near.keys(self.here.sys).unwrap_or("");
        if let Read::One(Reading { actions, title, .. }) = crate::read_cards(&state::order_of(what), &self.here) {
            if let [action] = &actions[..] {
                if let Some((_, keys)) = state::shortcut(action, keys) {
                    return Ok(Some(format!("{title}: {keys}")));
                }
            }
        }
        Ok(state::keys_for(what, keys))
    }

    /// The plan of the card for what somebody asks how to do, with its key. It
    /// was a question, so the plan is to be read first.
    fn card_for(&mut self, what: &str) -> Result<Option<Value>, String> {
        // "Maximize a window" is about any, and the plan for it about this one.
        let this = format!("{what} ").replace(" a window ", " this window ").replace(" an app ", " this app ");
        let read = |text: &str| match crate::read_cards(text, &self.here) {
            read @ (Read::One(_) | Read::Needs(_) | Read::Which(_)) => Some(read),
            _ => None,
        };
        let reading = match read(what).or_else(|| read(this.trim_end())) {
            Some(Read::One(reading)) => reading,
            // The answer to it is the next request.
            Some(asks) => {
                self.rows = crate::rows_for(&asks, &self.here);
                let event = crate::by_card(asks.clone(), &self.here);
                self.near.asks = Some(asks);
                return event;
            }
            None => return Ok(None),
        };
        let reading = Reading {
            evidence: reading.evidence.min(Evidence::Likely),
            ..reading
        };
        let read = Read::One(reading.clone());
        let Some(mut event) = self.by_card(&read)? else {
            return Ok(None);
        };
        if event.get("rows").is_some() {
            self.rows = crate::rows_for(&read, &self.here);
        }
        let keys = self.near.keys(self.here.sys).unwrap_or("");
        if let ("proposal", [action]) = (event["event"].as_str().unwrap_or(""), &reading.actions[..]) {
            if let Some((_, keys)) = state::shortcut(action, keys) {
                event["shortcut"] = keys.into();
            }
        }
        Ok(Some(event))
    }

    /// An answer that is private or takes long waits for Enter, and then the
    /// session gets it, so that it can hear a newer request meanwhile.
    fn by_card(&mut self, read: &Read) -> Result<Option<Value>, String> {
        match facts::on_enter(read).filter(|_| self.near.typing || self.near.leaves_slow) {
            None => crate::by_card(read.clone(), &self.here),
            waits => {
                self.near.slow = (!self.near.typing).then(|| read.clone());
                Ok(waits)
            }
        }
    }

    fn understand(&self, text: &str) -> Result<Understood, Failed> {
        let dirs = &self.here.paths.app_dirs;
        understand(text, self.model, self.here.lists, self.grammar, &|name| bind::is_here(name, dirs), dirs)
    }

    /// The model's actions for a question, when it is sure of them.
    fn known(&self, text: &str) -> Result<(Vec<Action>, Timing), String> {
        match self.understand(text) {
            Ok(understood) if !is_unsure(&understood.timing) => Ok((understood.actions, understood.timing)),
            Ok(Understood { timing, .. }) | Err(Failed::Reply(_, _, timing) | Failed::Refused(_, timing)) => Ok((Vec::new(), timing)),
            Err(Failed::Model(why)) => Err(why),
        }
    }

    fn state(&mut self, request: &str) -> Result<(Value, Timing), String> {
        let (topic, timing) = match state::topic(request) {
            Some(topic) => (Some(topic), Timing::default()),
            None => {
                let (known, timing) = self.known(request)?;
                (known.iter().find_map(state::topic_of), timing)
            }
        };
        // The card looks for them, which takes a moment.
        if topic == Some(Topic::Updates) && state::is_told(request) && !state::plain(request).starts_with("what is new") {
            if let Some(event) = self.by_card(&crate::read_cards("any updates", &self.here))? {
                return Ok((event, timing));
            }
        }
        let desktop = Desktop {
            sys: self.here.sys,
            paths: self.here.paths,
            lists: self.here.lists,
        };
        let event = match topic.map(|topic| (topic, desktop.tells(topic))) {
            Some((topic, Some(told))) if state::asks_why(request) => answer(&state::not_why(request, topic, &told)),
            Some((topic, Some(told))) => answer(&state::as_far_as(request, topic, &told)),
            Some((topic, None)) => {
                let text = format!("Makase could not read {}.", Desktop::called(topic));
                self.found(request, answer(&text))
            }
            None => {
                let files = cover::cannot(request, false).filter(|why| why == cover::NO_SEARCH);
                self.found(request, answer(files.as_deref().unwrap_or("Makase cannot answer that.")))
            }
        };
        Ok((event, timing))
    }

    fn change(&mut self, asked: &str) -> Result<(Value, Timing, By), String> {
        let asked = &cover::only_the_other_screen(asked).map_or_else(|| reader::tidied(asked), String::from);
        let request = in_minutes(asked);
        let pieces = Some(asked.as_str()).filter(|asked| fast::enabled() && !slash::is(asked));
        let mut pieces = pieces.and_then(|asked| reader::mixed(asked, &self.here));
        // The model was never taught these, so it is not asked about the whole. It
        // reads past a question and says nothing.
        let is_own = |piece: &Piece| match piece {
            Piece::Card(reading) => reading.actions.iter().any(Action::is_own),
            Piece::Left(_) => true,
            Piece::Other { .. } => false,
        };
        // Two reminders are two requests. In one piece the second is in the text of the first.
        let is_reminder = |piece: &Piece| matches!(piece, Piece::Other { asked, .. } if cover::asks_for_a_reminder(asked));
        let is_each = pieces.as_ref().is_some_and(|pieces| pieces.iter().all(is_reminder));
        if is_each || pieces.iter().flatten().any(is_own) {
            if let Some((event, timing)) = self.mixed(asked, pieces.take().unwrap_or_default())? {
                return Ok((event, timing, By::Model));
            }
        }
        let understood = self.understand(&request);
        // What it reads in one piece it reads best. Where it is not sure, leaves
        // something out or wants another thing than a card, the cards take their parts.
        let is_clear = is_clear(&request, &understood);
        if let Some(pieces) = pieces.filter(|pieces| !is_clear || !agrees(pieces, &understood)) {
            if let Some((event, timing)) = self.mixed(asked, pieces)? {
                if !is_clear || !event["unsure"].is_string() {
                    return Ok((event, timing, By::Model));
                }
            }
        }
        if let Some((event, timing)) = self.picked(asked, &understood)? {
            return Ok((event, timing, By::Pick));
        }
        match understood {
            Ok(understood) => {
                let timing = understood.timing;
                // "Remind me to save and shut down at 5" may be one thing or two.
                let reminds = understood.actions.iter().any(request::is_reminder);
                let swallowed = reminds.then(|| reader::timed_part(asked, &self.here)).flatten();
                let mut event = self.planned(&request, understood)?;
                if let Some(part) = swallowed.filter(|_| event["event"] == "proposal" && !event["unsure"].is_string()) {
                    Doubt::Left(part).write(&mut event);
                }
                Ok((event, timing, By::Model))
            }
            // "Make this photo black and white" was refused for want of a picture
            // called black.
            Err(Failed::Refused(why, timing)) => match cover::cannot(&request, false) {
                Some(why) => Ok((self.found(&request, json!({ "event": "handoff", "reason": why })), timing, By::Model)),
                None => Err(why),
            },
            Err(Failed::Model(why) | Failed::Reply(why, ..)) => Err(why),
        }
    }

    /// The plan for a list with parts for the cards and parts for the model. A part
    /// that nothing reads is named beside what can be done. `None` if the parts do
    /// not make a plan.
    fn mixed(&mut self, request: &str, pieces: Vec<Piece>) -> Result<Option<(Value, Timing)>, String> {
        let Here { catalog, sys, .. } = self.here;
        let mut timing = Timing {
            sureness: 1.0,
            ..Timing::default()
        };
        let (mut readings, mut left): (Vec<Reading>, Vec<String>) = (Vec::new(), Vec::new());
        let last = pieces.len() - 1;
        let is_timed = |piece: &Piece| match piece {
            Piece::Card(reading) => reader::has_a_time(reading),
            // The next of two reminders, see `reader::mixed`.
            Piece::Other { asked, .. } => cover::asks_for_a_reminder(asked),
            Piece::Left(_) => false,
        };
        let ends_there: Vec<bool> = pieces.iter().skip(1).map(is_timed).collect();
        for (at, piece) in pieces.into_iter().enumerate() {
            let (typed, part) = match piece {
                Piece::Card(reading) => {
                    readings.push(reading);
                    continue;
                }
                Piece::Other { asked, said } => (in_minutes(&asked), said),
                Piece::Left(part) => {
                    left.push(part);
                    continue;
                }
            };
            let understood = match self.understand(&typed) {
                Ok(understood) => understood,
                Err(Failed::Model(why)) => return Err(why),
                Err(Failed::Reply(_, _, more) | Failed::Refused(_, more)) => {
                    timing.add(&more);
                    left.push(part);
                    continue;
                }
            };
            timing.add(&understood.timing);
            // The parts behind it may be what to remind of. An order with a time of its
            // own is none, and then the reminder has all it needs in front of that.
            let reminds = understood.actions.iter().any(request::is_reminder);
            let waits = says_nothing(&understood.actions) && cover::asks_for_a_reminder(&typed);
            if at < last && (waits || reminds && !ends_there[at]) {
                return Ok(None);
            }
            let is_clear = !says_nothing(&understood.actions) && doubt(&typed, &understood).is_none();
            let actions = match is_clear {
                true => fit::fit(&typed, notices::settled(&typed, understood.actions, sys), catalog).unwrap_or_default(),
                false => Vec::new(),
            };
            if says_nothing(&actions) {
                left.push(part);
                continue;
            }
            readings.push(Reading {
                card: None,
                values: Vec::new(),
                actions,
                title: String::new(),
                done: String::new(),
                evidence: Evidence::Likely,
            });
        }
        let Some(actions) = reader::together(readings) else { return Ok(None) };
        let doubt = match left.is_empty() {
            true => negated(request, &actions).then_some(Doubt::Not),
            false => Some(Doubt::Left(left.join(", "))),
        };
        let basis = if doubt.is_some() { Basis::GUESS } else { Basis::LIKELY };
        // What this Omarchy lacks is said of the whole, as for any other list.
        let Ok(mut event) = crate::outcome(&actions, &basis, catalog, sys) else {
            return Ok(None);
        };
        match (event["event"].as_str(), doubt) {
            (Some("proposal"), Some(doubt)) => doubt.write(&mut event),
            (Some("proposal"), None) => {}
            // All of it is so already, or the parts cannot run in one plan.
            (Some("question"), _) => {
                let text = event["text"].as_str().unwrap_or_default();
                if !left.is_empty() {
                    event["text"] = format!("{text} This leaves out \"{}\".", left.join(", ")).into();
                }
            }
            _ => return Ok(None),
        }
        Ok(Some((event, timing)))
    }

    /// The plan of the card that the model picks, for a request it has no sure
    /// reply to.
    fn picked(&mut self, request: &str, understood: &Result<Understood, Failed>) -> Result<Option<(Value, Timing)>, String> {
        let mut timing = match understood {
            _ if !pick::can(self.model) => return Ok(None),
            Ok(understood) if is_unsure(&understood.timing) || says_nothing(&understood.actions) => understood.timing,
            Err(Failed::Reply(_, _, timing) | Failed::Refused(_, timing)) => *timing,
            Ok(_) | Err(Failed::Model(_)) => return Ok(None),
        };
        let Some(picked) = pick::pick(request, &self.near.cards, self.model, &self.here)? else {
            return Ok(None);
        };
        timing.add(&picked.timing);
        // Such as that the text is as big as it gets.
        let Ok(reading) = cards::act(picked.card, picked.values, Evidence::Guess, &self.here) else {
            return Ok(None);
        };
        let read = of_a_guess(reading);
        let event = self.by_card(&read)?;
        if event.as_ref().is_some_and(|event| event.get("rows").is_some()) {
            self.rows = crate::rows_for(&read, &self.here);
        }
        // No word of the request decided this, so it is to be looked at twice, also
        // when nothing is left over.
        Ok(event.map(|mut event| {
            if event["event"] == "proposal" {
                Doubt::Guess.write(&mut event);
            }
            (event, timing)
        }))
    }

    /// "Open the browser and preheat the oven": the cards read one part, and
    /// nothing reads the other. Says which, in place of a reason that fits neither.
    fn names_the_part(&self, request: &str, why: &str) -> Option<String> {
        let is_plain = why == NO_IDEA || why == NOTHING || why == RUNS || why == crate::talk::told("Makase does not open apps or files.");
        let parts = request::parts(request);
        if !is_plain || parts.len() < 2 || parts.len() > 3 {
            return None;
        }
        let reads = |part: &String| matches!(crate::read_cards(part, &self.here), Read::One(reading) if reading.evidence > Evidence::Guess && !reading.actions.is_empty());
        // "The colors look orange" tells something and is no part to do.
        let tells = |part: &String| {
            plain(part)
                .first()
                .is_none_or(|first| ["the", "my", "this", "that", "i", "i'm", "im", "it", "it's", "its", "a", "an", "too", "so", "many", "way"].contains(&first.as_str()))
        };
        let (done, left): (Vec<&String>, Vec<&String>) = parts.iter().partition(|part| reads(part));
        // One word says too little to be called a part.
        match left[..] {
            [left] if !done.is_empty() && left.split_whitespace().count() > 1 && !tells(left) => {
                Some(format!("Makase does not know how to do this part: {left}. Ask for the rest on its own."))
            }
            _ => None,
        }
    }

    /// The event for what the model understood.
    fn planned(&mut self, request: &str, understood: Understood) -> Result<Value, String> {
        let Here { catalog, sys, .. } = self.here;
        let (own_doubt, doubt) = doubts(request, &understood);
        if let Some(why) = refusal(request, &understood, doubt.as_ref()) {
            return Ok(self.found(request, json!({ "event": "handoff", "reason": why })));
        }
        // The model was taught a limit of three, and this one is higher.
        let read = if request::is_too_many(&understood.actions) {
            vec![Action::Handoff {
                reason: request::ONE_BY_ONE.into(),
            }]
        } else {
            notices::settled(request, understood.actions, sys)
        };
        let actions = match fit::fit(request, read, catalog) {
            Ok(actions) => actions,
            Err(why) => return Ok(json!({ "event": "handoff", "reason": why })),
        };
        // How sure the model was counts for its questions and refusals too.
        // "That font is not installed" is no answer to a request about
        // something else.
        let unsure = own_doubt == Some(Doubt::Guess) || is_unsure(&understood.timing);
        let basis = if doubt.is_some() { Basis::GUESS } else { Basis::LIKELY };
        let mut event = match crate::outcome(&actions, &basis, catalog, sys) {
            Err(_) if unsure => json!({ "event": "handoff", "reason": NO_IDEA }),
            Err(why) if is_gone(&why) => gone(&why),
            // "Zip these photos and send them to Paul" looked for a picture called Paul.
            Err(why) => match cover::cannot(request, false) {
                Some(why) => json!({ "event": "handoff", "reason": why }),
                None => return Err(why),
            },
            Ok(event) => event,
        };
        let kind = event["event"].as_str().unwrap_or("").to_string();
        if unsure && kind == "handoff" {
            event["reason"] = NO_IDEA.into();
        } else if unsure && kind == "question" && asks_beside(request, event["text"].as_str().unwrap_or("")) {
            event = json!({ "event": "handoff", "reason": NO_IDEA });
        } else if kind == "handoff" && event["reason"] == RUNS && !names_a_file(request) {
            event["reason"] = NOTHING.into();
        } else if kind == "handoff" && event["reason"] == RUNS && is_on_a_page(request) {
            event["reason"] = cover::INSIDE.into();
        } else if kind == "handoff" && is_beside(request, event["reason"].as_str().unwrap_or("")) {
            event["reason"] = NO_IDEA.into();
        } else if unsure && kind == "question" && is_beside(request, event["text"].as_str().unwrap_or("")) {
            event = json!({ "event": "handoff", "reason": NO_IDEA });
        } else if unsure && kind == "question" && event["text"] != request::WHAT {
            event["text"] = format!("{NOT_SURE} {}", event["text"].as_str().unwrap_or("")).into();
        }
        let kind = event["event"].as_str().unwrap_or("").to_string();
        if kind == "handoff" {
            if let Some(why) = self.names_the_part(request, event["reason"].as_str().unwrap_or("")) {
                event["reason"] = why.into();
            }
        }
        // With no idea at all the question back is no help on its own.
        let blank = kind == "question" && event["text"] == request::WHAT;
        if kind == "proposal" {
            if let Some(doubt) = &doubt {
                doubt.write(&mut event);
            } else if let [action] = actions.as_slice() {
                if let Some((_, keys)) = self.near.at_hand().and_then(|keys| state::shortcut(action, keys)) {
                    event["shortcut"] = keys.into();
                }
            }
        }
        let event = if kind == "handoff" || blank || doubt == Some(Doubt::Guess) {
            self.found(request, event)
        } else {
            event
        };
        Ok(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_is_about_what_was_said() {
        assert!(is_beside("i need a § sign", "Which app?"));
        assert!(is_beside("where can i see what does what", "What should it do?"));
        assert!(!is_beside("make the letters bigger", "What size, from 9 to 20?"));
        assert!(!is_beside("nicer wallpaper", "Which image?"));
        assert!(!is_beside("open something for notes", "Which app?"));
        assert!(!is_beside(
            "close some of them",
            "Makase can close this window, an app by its name or every window, but not some of them."
        ));
    }

    fn cmd(line: &str) -> Action {
        Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        }
    }

    fn set(key: &str, to: &str) -> Action {
        Action::Set { key: key.into(), to: to.into() }
    }

    #[test]
    fn a_no_that_the_plan_may_have_missed_is_seen() {
        for (text, actions, missed) in [
            ("don't restart, just log out", vec![cmd("system reboot"), cmd("system logout")], true),
            ("don't mute the mic", vec![cmd("audio input mute")], true),
            ("stop opening slack at startup", vec![Action::Start { program: "slack".into() }], true),
            ("leave the bar alone but turn the gaps off", vec![cmd("toggle fullscreen desktop off")], true),
            ("anything but tokyo night", vec![cmd("theme set Tokyo Night")], true),
            ("mute everything but the music", vec![cmd("audio output muted on")], true),
            ("don't use the performance profile", vec![cmd("powerprofiles set autodetect performance")], true),
            ("don't lock the screen", vec![cmd("toggle idle stay-awake")], false),
            ("i don't want blur", vec![set("decoration.blur.enabled", "off")], false),
            ("stop dimming inactive windows", vec![set("decoration.dim_inactive", "off")], false),
            ("do not show the bar", vec![cmd("toggle bar")], false),
            ("don't hide the cursor", vec![set("cursor.hide_on_key_press", "off")], false),
            ("i no longer want super+m to open music", vec![Action::Unbind { keys: "SUPER + M".into() }], false),
            ("stop hiding the dock", vec![cmd("dock autohide off")], false),
            ("do not disturb on", vec![cmd("toggle notification silencing")], false),
            ("turn on do not disturb", vec![cmd("toggle notification silencing")], false),
            (
                "clear notifications and don't disturb me",
                vec![cmd("shell notifications dismissAll"), cmd("toggle notification silencing")],
                false,
            ),
            (
                "clear notifications and don't lock the screen",
                vec![cmd("shell notifications dismissAll"), cmd("system lock")],
                true,
            ),
            ("remind me in 5 minutes to not forget the oven", vec![cmd("reminder 5 not")], false),
            ("remind me in 5 minutes don't forget the oven", vec![cmd("reminder 5 oven")], false),
            ("don't change my wallpaper", vec![cmd("theme bg next")], true),
            ("i don't like this wallpaper", vec![cmd("theme bg next")], false),
            ("move the bar to the bottom", vec![cmd("bar position bottom")], false),
            ("no animations", vec![cmd("toggle animations off")], false),
            // One "not" that is about when, and one that is about hiding.
            ("when not in use hide the bar", vec![cmd("toggle bar")], false),
            ("when i'm working i don't want the dock to hide", vec![cmd("dock autohide off")], false),
            ("never change the keyboard to german", vec![set("input.kb_layout", "de")], true),
            ("don't use dvorak", vec![set("input.kb_layout", "dvorak")], true),
            ("never change the keyboard to swedish", vec![set("input.kb_layout", "se")], true),
            ("don't show the date in the clock", vec![set("clock.style", "date")], true),
            ("don't remap caps lock", vec![set("keyboard.caps_lock", "default")], false),
            ("stop making the pointer so fast", vec![set("input.sensitivity", "down")], false),
            ("i don't want such big gaps", vec![set("general.gaps_in", "down 50%")], false),
            ("don't accelerate the pointer", vec![set("input.sensitivity", "-0.5")], false),
        ] {
            assert_eq!(negated(text, &actions), missed, "{text}");
        }
    }

    fn guessed(line: &str, sureness: f64) -> Understood {
        let timing = Timing {
            steps: 5,
            sureness,
            ..Timing::default()
        };
        Understood {
            timing,
            ..understood(vec![cmd(line)], None)
        }
    }

    fn refused(text: &str, understood: &Understood) -> Option<String> {
        refusal(text, understood, doubt(text, understood).as_ref())
    }

    #[test]
    fn a_wrong_guess_is_no_plan() {
        for (text, line, sureness) in [
            ("turn on my controller", "audio output volume mute-toggle", 0.57),
            ("make voices clearer", "audio output volume mute-toggle", 0.78),
            ("put a weather widget on the desktop", "menu summon install.package", 0.73),
            ("rgb to red", "theme set Ristretto", 0.13),
            ("turn the sound down only when the ads play", "audio output volume lower", 0.97),
            ("mute notifications except discord", "toggle notification silencing on", 1.0),
            ("lock the front door", "system lock", 0.99),
            ("hang up", "reminder 10 hang-up", 0.99),
            ("do not turn off the bluetooth, my mouse needs it", "bluetooth power off", 0.99),
            ("no need to lock it, i'm only grabbing water", "toggle idle stay-awake", 0.8),
            ("rounded corners just on the laptop display", "hyprland corners rounded", 1.0),
            ("turn up the contrast of this photo and save it", "capture screenshot fullscreen save", 0.8),
            ("turn off ads", "menu summon remove.package", 0.99),
            ("use the webcam mic", "menu summon trigger.capture.screenrecord.webcam", 0.99),
            ("put steam on 5 and take me there", "menu summon install.gaming.steam", 0.8),
            ("put the old theme back", "menu summon update.themes", 0.8),
            ("delete all his games", "menu summon remove.gaming.xbox-controllers", 0.8),
            ("put discord on the other workspace", "dock pin discord", 0.8),
            ("pin this little video so it stays in view", "dock pin this", 0.8),
            ("play the audio again from where we stopped", "restart audio", 0.8),
            ("i cant see a thing with the sun coming in", "toggle nightlight on", 0.8),
            ("bring the window with the council minutes to the front", "reminder 30 council", 0.8),
            ("don't stop the recording", "menu summon trigger.capture.screenrecord.stop", 0.8),
            ("warm the soup", "toggle idle stay-awake", 0.8),
            ("bluetooth goes off all the time stop it", "bluetooth power off", 1.0),
            ("my mic turns itself off all the time stop that", "audio input mute", 0.8),
            ("the computer never sleeps", "toggle idle stay-awake", 1.0),
            ("hdmi sound please", "audio output volume mute-toggle", 0.99),
            ("let people reach me again", "reminder 100 reach", 0.3),
            ("give vlc its own volume", "menu summon install.package", 0.99),
            ("add a calculator widget", "menu summon install.package", 0.99),
            ("add 5 minutes to the timer", "reminder 5", 0.99),
            ("battery ok for a 2 hour movie?", "reminder 120 battery", 0.6),
            ("change the channel", "menu summon update.channel.dev", 0.99),
            ("keep the screen on unless i walk away", "toggle idle stay-awake", 1.0),
            ("stay awake but only if it is plugged in", "toggle idle stay-awake", 0.8),
            ("mute everyone in the meeting", "audio output volume mute-toggle", 1.0),
            ("turn off my wifes laptop", "system shutdown", 1.0),
            ("make the dock glassy", "dock pin glassy", 1.0),
            ("change my region", "capture screenshot region", 1.0),
        ] {
            assert!(refused(text, &guessed(line, sureness)).is_some(), "{text}");
        }
        assert_eq!(refused("make voices clearer", &guessed("audio output volume mute-toggle", 0.78)).as_deref(), Some(NO_IDEA));
        assert_eq!(
            refused("dont mute me", &guessed("audio output volume mute-toggle", 1.0)).as_deref(),
            Some(guard::SAID_NOT_TO)
        );
    }

    #[test]
    fn a_part_of_the_screen_is_no_whole_screen() {
        for (text, area) in [
            ("take a picture of just this bit of the screen", "region"),
            ("screenshot this corner of the screen", "region"),
            ("take a screenshot of the whole screen", "fullscreen"),
            ("wait a bit, then take a screenshot of the screen", "fullscreen"),
        ] {
            let mut actions = vec![cmd("capture screenshot fullscreen")];
            only_a_part(text, &mut actions);
            assert_eq!(actions, vec![cmd(&format!("capture screenshot {area}"))], "{text}");
        }
    }

    #[test]
    fn a_request_that_only_forbids_says_so() {
        let lost = Understood {
            actions: vec![Action::Handoff { reason: RUNS.into() }],
            ..guessed("system lock", 0.4)
        };
        assert_eq!(refused("please do not close the browser", &lost).as_deref(), Some(guard::SAID_NOT_TO));
        assert_eq!(refused("don't pause the film", &guessed("restart audio", 0.5)).as_deref(), Some(guard::SAID_NOT_TO));
        assert_eq!(refused("take a picture of just this bit of the screen", &guessed("capture screenshot region", 0.6)), None);
        assert_eq!(refused("close the curtain in the game", &lost), None);
        assert!(names_a_file("run git push") && !names_a_file("mark it as read"));
    }

    #[test]
    fn a_right_plan_in_doubt_stays() {
        for (text, line, sureness) in [
            // Nothing is left over, so the doubt is the model's alone.
            ("turn on the night light", "toggle nightlight on", 0.7),
            // A word more than the plan has a use for.
            ("no popups while im presenting", "toggle notification silencing on", 0.75),
            ("never let it sleep", "toggle idle stay-awake", 1.0),
            ("bluetooth keeps turning on, switch it off", "bluetooth power off", 1.0),
            ("get me docker", "menu summon install.package", 0.7),
            ("my friend said i should update it", "menu summon update.omarchy", 0.8),
            ("my eyes hurt, warm the screen up", "toggle nightlight on", 0.8),
            ("the sound is stuck, restart it", "restart audio", 0.8),
            ("poke me in 15", "reminder 15 poke", 0.7),
            ("note to self, buy bread, 20 min", "reminder 20 bread", 0.7),
            ("shout at me in 10 min", "reminder 10 shout", 0.7),
            ("keep awake until the download is done", "toggle idle stay-awake", 0.5),
            ("keep the screen on unless i say otherwise", "toggle idle stay-awake", 1.0),
            ("reord my screen", "menu summon trigger.capture.screenrecord", 0.99),
            ("no sound", "audio output volume mute-toggle", 0.7),
            ("remid me to call mom tonight", "reminder 60 call", 0.9),
            ("shh, mute it", "audio output muted on", 0.7),
            ("trun on the nigth light", "toggle nightlight", 0.86),
            ("pair a new bluetooth mouse", "shell shell toggle omarchy.bluetooth", 0.88),
            ("lock it brb getting coffee", "system lock", 1.0),
            ("keep the screen awake while the download runs", "toggle idle stay-awake", 1.0),
            ("gg shut it down", "system shutdown", 1.0),
        ] {
            assert_eq!(refused(text, &guessed(line, sureness)), None, "{text}");
        }
        let list = Understood {
            actions: vec![cmd("theme bg next"), cmd("display text size 10")],
            left: Some("text a bit smaller".into()),
            ..guessed("system lock", 0.01)
        };
        assert_eq!(refused("wallpaper next and text a bit smaller", &list), None);
        // The box names the half that cannot be done.
        let half = Understood {
            left: Some("mail it to lena".into()),
            ..guessed("capture screenshot smart", 1.0)
        };
        assert_eq!(refused("take a screenshot and mail it to lena", &half), None);
    }

    fn understood(actions: Vec<Action>, left: Option<&str>) -> Understood {
        Understood {
            actions,
            timing: Timing::default(),
            left: left.map(String::from),
            lost: false,
            strays: false,
        }
    }

    #[test]
    fn a_picture_that_is_copied_is_one_picture() {
        let copied = || cmd("capture screenshot fullscreen copy");
        let two = || vec![cmd("capture screenshot"), copied()];
        let region = || vec![cmd("capture screenshot region"), copied()];
        for (text, actions, left, comes_to) in [
            ("screenshot and copy to clipboard", two(), None, "smart copy"),
            ("take a screenshot and copy it", two(), None, "smart copy"),
            ("screenshot the whole screen and copy it", two(), None, "fullscreen copy"),
            ("take a screenshot of a region and copy to clipboard", region(), None, "region copy"),
            ("capture a region and copy it to the clipboard", region(), None, "region copy"),
            ("snip the screen and copy to clipboard", region(), None, "region copy"),
            (
                "take a screenshot, copy it",
                vec![cmd("capture screenshot smart copy")],
                Some("take a screenshot"),
                "smart copy",
            ),
            (
                "screenshot this window and copy it",
                vec![cmd("capture screenshot windows copy")],
                Some("screenshot this window"),
                "windows copy",
            ),
            ("take a screenshot and save it", vec![cmd("capture screenshot")], Some("save it"), "smart save"),
        ] {
            let got = one_shot(text, understood(actions, left));
            assert_eq!(got.actions, vec![cmd(&format!("capture screenshot {comes_to}"))], "{text}");
            assert_eq!(got.left, None, "{text}");
        }
        // Two pictures, something else to copy, or something else left out.
        for (text, actions, left) in [
            ("take a screenshot and another screenshot to copy", two(), None),
            ("screenshot", region(), None),
            ("take a screenshot and copy the link", two(), Some("copy the link")),
        ] {
            let got = one_shot(text, understood(actions.clone(), left));
            assert_eq!((got.actions, got.left.as_deref()), (actions, left), "{text}");
        }
        let got = one_shot("take a screenshot, copy it and order a pizza", understood(two(), Some("order a pizza")));
        assert_eq!(got.left.as_deref(), Some("order a pizza"));
    }

    #[test]
    fn the_parts_about_notifications_join_the_others() {
        let (clear, lock) = (cmd("shell notifications dismissAll"), cmd("system lock"));
        let refused = || vec![Action::Handoff { reason: "No.".into() }];
        let join = |request: &str, read: Option<Result<Understood, Failed>>| joined(notices::sort(request).unwrap(), read);
        let fine = |request: &str, read| {
            let Ok(got) = join(request, read) else { panic!("{request}") };
            (got.actions, got.left)
        };
        let ok = |actions: Vec<Action>| Some(Ok(understood(actions, None)));
        let pizza = Some("order a pizza".to_string());

        assert_eq!(fine("clear notifications", None), (vec![clear.clone()], None));
        let both = "clear notifications and lock the screen";
        assert_eq!(fine(both, ok(vec![lock.clone()])), (vec![clear.clone(), lock.clone()], None));
        let turned = "lock the screen and clear notifications";
        assert_eq!(fine(turned, ok(vec![lock.clone()])), (vec![lock.clone(), clear.clone()], None));
        // What cannot be done is named, however that was found out.
        let odd = "clear notifications and order a pizza";
        assert_eq!(fine(odd, ok(refused())), (vec![clear.clone()], pizza.clone()));
        assert_eq!(fine(odd, ok(Vec::new())), (vec![clear.clone()], pizza.clone()));
        let failed = Some(Err(Failed::Refused("No.".into(), Timing::default())));
        assert_eq!(fine(odd, failed), (vec![clear.clone()], pizza.clone()));
        let lost = Some(Ok(understood(vec![lock.clone()], Some("order a pizza"))));
        assert_eq!(fine("clear notifications, lock and order a pizza", lost).1, pizza);
        // A question back stands on its own.
        let question = vec![Action::Ask { question: "Which one?".into() }];
        assert_eq!(fine(both, ok(question.clone())), (question, None));
        // Without the model nothing is done.
        assert!(matches!(join(both, Some(Err(Failed::Model("gone".into())))), Err(Failed::Model(_))));
        // What has to wait is left out of the plan and named.
        let later = "at login start firefox and clear notifications";
        let start = Action::Start { program: "firefox".into() };
        assert_eq!(fine(later, ok(vec![start.clone()])), (vec![start], Some("clear notifications".into())));
        assert_eq!(fine(later, ok(refused())).0, refused());
        assert!(join(later, Some(Err(Failed::Refused("No.".into(), Timing::default())))).is_err());
    }

    #[test]
    fn a_key_bound_since_the_box_opened_is_found() {
        use crate::system::fake::FakeSystem;
        let sys = FakeSystem::default();
        let print = "omarchy menu keybindings --print";
        sys.reply(print, "SUPER + B → Browser\n");
        let mut near = Near::later();
        assert_eq!(near.fresh_keys(&sys), Some("SUPER + B → Browser\n"));
        sys.reply(print, "SUPER SHIFT + Y → Spotify\n");
        assert_eq!(near.fresh_keys(&sys), Some("SUPER SHIFT + Y → Spotify\n"));
        assert_eq!(near.at_hand(), Some("SUPER SHIFT + Y → Spotify\n"));
        // The search goes by the same list.
        assert_eq!(near.search("spotify", &sys, &crate::system::fake::temp_paths())[0].title, "Spotify");
        // An Omarchy that does not answer now is not one without keys.
        sys.fail(print, "");
        assert_eq!(near.fresh_keys(&sys), Some("SUPER SHIFT + Y → Spotify\n"));
    }

    #[test]
    fn a_complaint_is_no_order() {
        for (text, action, missed) in [
            ("touchpad stopped working", cmd("toggle touchpad off"), true),
            ("bluetooth won't connect", cmd("bluetooth power off"), true),
            ("windows are see through", cmd("hyprland window transparency transparent"), true),
            ("the touchpad is too sensitive", cmd("toggle touchpad off"), true),
            ("the wifi is stuck", cmd("restart wifi"), false),
            ("the screen is too bright", cmd("brightness display 10%-"), false),
            ("the pointer is too slow", set("input.sensitivity", "up"), false),
            ("turn off the touchpad", cmd("toggle touchpad off"), false),
        ] {
            assert_eq!(only_complains(text, &[action]), missed, "{text}");
        }
    }

    #[test]
    fn a_doubt_asks_for_a_second_enter() {
        let mut event = json!({ "event": "proposal", "tier": "apply" });
        Doubt::Left("dim it".into()).write(&mut event);
        assert_eq!(event, json!({ "event": "proposal", "tier": "confirm", "unsure": "left", "left": "dim it", "once": false }));
        let read = |sureness: f64, steps: i32| Understood {
            actions: vec![cmd("system lock")],
            timing: Timing {
                sureness,
                steps,
                ..Timing::default()
            },
            left: None,
            lost: false,
            strays: false,
        };
        assert_eq!(doubt("lock", &read(0.5, 3)), Some(Doubt::Guess));
        assert_eq!(doubt("lock", &read(0.95, 3)), None);
        let side = |side: &str| Action::Cmd {
            argv: words(&["bar", "position", side]),
        };
        let both = Understood {
            actions: vec![side("left"), side("right")],
            ..read(0.95, 3)
        };
        assert_eq!(doubt("put the bar on the left and right", &both), Some(Doubt::Left("and right".into())));
        // No model was asked.
        assert_eq!(doubt("lock", &read(0.0, 0)), None);
    }

    #[test]
    fn a_plan_with_a_word_left_over_is_unsure() {
        let some = |word: &str| vec![word.to_string()];
        let left = |left: Left| doubt_of_left(&left);
        assert_eq!(left(Left::default()), None);
        for part in [
            Left {
                things: some("sound"),
                ..Left::default()
            },
            Left {
                ways: some("off"),
                ..Left::default()
            },
            Left {
                numbers: some("7"),
                ..Left::default()
            },
            Left { when: true, ..Left::default() },
        ] {
            assert_eq!(left(part), Some(Doubt::Guess));
        }
        let not = Left {
            not: true,
            things: some("sound"),
            ..Left::default()
        };
        assert_eq!(left(not), Some(Doubt::Not));
        let order = Left {
            order: Some("mute the sound".into()),
            ..Left::default()
        };
        assert_eq!(left(order), Some(Doubt::Left("mute the sound".into())));
        // Two presses of Enter, whatever the plan said before.
        for doubt in [Doubt::Guess, Doubt::Not] {
            let mut event = json!({ "event": "proposal", "tier": "apply", "once": true, "unsure": false });
            doubt.write(&mut event);
            assert_eq!((&event["tier"], &event["once"]), (&json!("confirm"), &json!(false)));
            assert!(event["unsure"].is_string());
        }
    }

    #[test]
    fn every_plan_of_the_model_is_held_against_the_words() {
        let text = "lock the screen with the sound off";
        let read = |sureness: f64, steps: i32| Understood {
            actions: vec![cmd("system lock")],
            timing: Timing {
                sureness,
                steps,
                ..Timing::default()
            },
            left: None,
            lost: false,
            strays: false,
        };
        let understood = read(0.95, 3);
        assert_eq!(doubt_of_model(text, &understood), None, "the model itself was sure");
        assert_eq!(doubt(text, &understood), Some(Doubt::Guess), "nothing is done about the sound");
        assert_eq!(doubt("lock the screen", &understood), None);
    }

    /// The same for the plan that goes to the box.
    #[cfg(not(feature = "llama"))]
    #[test]
    fn a_plan_goes_out_with_every_doubt_about_it() {
        let kit = crate::cards::tests::Kit::new();
        let mut desk = Desk {
            model: &Model,
            grammar: &StaticGrammar::of(1, &kit.lists),
            here: kit.here(),
            near: &mut Near::later(),
            has_rows: true,
            rows: Vec::new(),
        };
        for (text, left, unsure) in [
            ("dim the screen", None, json!(false)),
            ("dim the screen and order a pizza", Some("order a pizza"), json!("left")),
            ("never make the screen brighter, dim it", None, json!("not")),
            // Only `cover` sees what is wrong with these.
            ("dim the screen with the music paused", None, json!("guess")),
        ] {
            let event = desk.planned(text, understood(vec![cmd("brightness display 10%-")], left)).unwrap();
            let tier = if unsure == false { "apply" } else { "confirm" };
            assert_eq!((&event["event"], &event["unsure"], &event["tier"]), (&json!("proposal"), &unsure, &json!(tier)), "{text}");
            assert_eq!(event.get("left").and_then(Value::as_str), left, "{text}");
            assert!(unsure == false || event["once"] == false, "{text}");
        }
        for (text, why) in [
            ("don't dim the screen", guard::SAID_NOT_TO),
            (
                "make the screen dimmer when the battery is low",
                "Makase acts right away. It cannot wait for something to happen first.",
            ),
        ] {
            let event = desk.planned(text, understood(vec![cmd("brightness display 10%-")], None)).unwrap();
            assert_eq!(event, json!({ "event": "handoff", "reason": why }), "{text}");
        }
    }

    /// "How do I see ..." finds the card too, and answers while it is typed.
    #[cfg(not(feature = "llama"))]
    #[test]
    fn a_private_answer_waits_when_it_is_asked_for_in_a_question() {
        let kit = crate::cards::tests::Kit::new();
        kit.sys.reply("test state", "sesame");
        kit.sys.reply("omarchy menu keybindings --print", "SUPER + F → Full screen\n");
        let ask = |typing: bool| {
            let mut desk = Desk {
                model: &Model,
                grammar: &StaticGrammar::of(1, &kit.lists),
                here: kit.here(),
                near: &mut Near { typing, ..Near::later() },
                has_rows: true,
                rows: Vec::new(),
            };
            desk.answer("how do i see the test word").unwrap().0
        };
        assert_eq!(ask(true)["on_enter"], "Reading the test word");
        assert!(!kit.sys.ran("test state"));
        assert_eq!((&ask(false)["text"], &ask(false)["secret"]), (&json!("sesame"), &json!(true)));
    }

    /// `MAKASE_MODEL=<file> cargo test --release --features llama -- --ignored a_part_of_a_list`
    #[cfg(feature = "llama")]
    #[test]
    #[ignore = "needs the model"]
    fn a_part_of_a_list_is_read_once() {
        let model = Model::open(None).unwrap();
        let lists = |theme: &str| Lists {
            themes: vec![theme.into()],
            fonts: vec!["Hack Nerd Font".into()],
        };
        let read = |typed: &str, lists: &Lists| understand(typed, &model, lists, &StaticGrammar::of(model.wire_version(), lists), &|_| false, &[]);
        let ask = |typed: &str, theme: &str| {
            let Ok(understood) = read(typed, &lists(theme)) else { panic!("{typed}") };
            (understood.actions, understood.timing.output_tokens)
        };
        let mut wanted = vec![
            set("general.gaps_in", "12"),
            set("general.gaps_out", "12"),
            set("general.border_size", "3"),
            set("decoration.rounding", "8"),
        ];
        let three = "gaps 12, border 3 and rounding 8";
        let (actions, first) = ask(three, "Nord");
        assert_eq!(actions, wanted);
        assert!(first > 0);
        assert_eq!(ask(three, "Nord"), (wanted.clone(), 0));
        // Only the last part is new.
        wanted.push(cmd("bar position bottom"));
        let (actions, last) = ask("gaps 12, border 3, rounding 8 and bar at the bottom", "Nord");
        assert_eq!(actions, wanted);
        assert!(0 < last && last < first, "{last} of {first}");
        // Other names may change a reply.
        assert_eq!(ask(three, "White").1, first);
        // Kept replies make no plan for words that are out of date.
        let stopped = model.unless(&mut || true, || read(three, &lists("White")));
        assert!(matches!(stopped, Err(Failed::Model(why)) if why == crate::model::STOPPED));
    }

    /// A list of two kinds, with a desk whose model gives no reply to anything.
    #[cfg(not(feature = "llama"))]
    #[test]
    fn a_part_that_nothing_reads_is_named_beside_the_rest() {
        let kit = crate::cards::tests::Kit::new();
        kit.sys.reply("test state", "flat");
        let mut desk = Desk {
            model: &Model,
            grammar: &StaticGrammar::of(1, &kit.lists),
            here: kit.here(),
            near: &mut Near::later(),
            has_rows: true,
            rows: Vec::new(),
        };
        let flip = || Piece::Card(cards::act(cards::find("test.flip").unwrap(), Vec::new(), Evidence::Whole, &kit.here()).unwrap());
        let other = |part: &str| Piece::Other {
            asked: part.into(),
            said: part.into(),
        };
        // Notifications are read without the model.
        let (event, _) = desk
            .mixed("flip the test switch and clear notifications", vec![flip(), other("clear notifications")])
            .unwrap()
            .unwrap();
        let steps: Vec<&str> = event["steps"].as_array().unwrap().iter().map(|step| step["detail"].as_str().unwrap()).collect();
        assert_eq!((steps.len(), steps[0], &event["unsure"], &event["once"]), (2, "test flip", &json!(false), &json!(false)));
        // A question has no place in a plan, and nobody asks the model about it.
        let asks = || vec![flip(), Piece::Left("what time is it".into())];
        let (event, _) = desk.mixed("flip the test switch and what time is it", asks()).unwrap().unwrap();
        assert_eq!(
            (&event["unsure"], &event["left"], &event["once"]),
            (&json!("left"), &json!("what time is it"), &json!(false))
        );
        kit.sys.reply("test state", "flipped");
        let (event, _) = desk.mixed("flip the test switch and what time is it", asks()).unwrap().unwrap();
        assert_eq!(event["text"], "The test switch is flipped already. This leaves out \"what time is it\".");
        kit.sys.reply("test state", "flat");
        // At login only programs start, so the rest of that part is left out.
        let later = "at login clear notifications";
        let (event, _) = desk.mixed(later, vec![flip(), other(later)]).unwrap_or_default().unwrap_or_default();
        assert!(event.is_null() || event["left"] == later, "{event}");
        // Nobody can do a list whose model does not run.
        assert!(desk.mixed("", vec![flip(), other("set the gaps to 12")]).is_err());
    }

    /// Every card whose answer is private or goes over the internet.
    #[test]
    fn a_guess_of_the_model_never_shows_the_password() {
        let kit = crate::cards::tests::Kit::new();
        for id in ["ask.wifi_password", "ask.notification", "ask.weather"] {
            let reading = cards::act(cards::find(id).unwrap(), Vec::new(), Evidence::Guess, &kit.here()).unwrap();
            let read = of_a_guess(reading);
            let event = crate::by_card(read.clone(), &kit.here()).unwrap().unwrap();
            assert_eq!((&event["text"], &event["rows"][0]["card"]), (&json!("Which one?"), &json!(id)));
            assert!(matches!(&read, Read::Which(rows) if rows.len() == 1) && event.get("secret").is_none());
        }
        assert!(kit.sys.calls.borrow().is_empty(), "nobody was asked");
    }

    #[test]
    fn a_plan_is_clear_when_nothing_speaks_against_it() {
        let lock = || vec![cmd("system lock")];
        assert!(is_clear("lock the screen", &Ok(understood(lock(), None))));
        assert!(!is_clear("lock the screen and order a pizza", &Ok(understood(lock(), Some("order a pizza")))));
        assert!(!is_clear("lock the screen", &Ok(understood(Vec::new(), None))));
        assert!(!is_clear("lock the screen", &Err(Failed::Refused("No.".into(), Timing::default()))));
        let kit = crate::cards::tests::Kit::new();
        let card = Piece::Card(cards::act(cards::find("lock").unwrap(), Vec::new(), Evidence::Whole, &kit.here()).unwrap());
        assert!(agrees(
            std::slice::from_ref(&card),
            &Ok(understood(vec![cmd("bar position left"), cmd("system lock")], None))
        ));
        assert!(!agrees(&[card], &Ok(understood(vec![cmd("bar position left")], None))));
    }
}

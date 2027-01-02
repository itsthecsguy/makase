//! Some changes cost the user their work or do the opposite of what they
//! said. The request has to ask for those in so many words.
//!
//! The model always writes the nearest thing it knows. For "turn it off" that
//! was a shutdown, for "stop spotify from starting at login" it was a line
//! that starts Spotify at login. So the words of the request are held against
//! the reply here, and where they do not fit the user gets a sentence instead
//! of a plan. A keybinding does nothing when it is made and is not checked.

use crate::about;
use crate::action::Action;
use crate::cards::{Evidence, Read, Reading};
use crate::cover;
use crate::notices;
use crate::pair;
use crate::reader;
use crate::request::{distance, parts};
use crate::switch::plain;
use std::sync::OnceLock;

mod aside;
mod left;
mod meant;
mod web;

pub use aside::{keeps_who_awake, no_install};
pub use left::{left_by, reminds_again};
pub use meant::{clears_more, in_full, is_about_one_reminder, skipped_part, BOTH_WAYS, ONE_REMINDER, TOLD};

const NO_COMMAND: &str = "Makase has no command for that.";
pub const SAID_NOT_TO: &str = "Makase did not plan that, because you said not to.";
const ALL_WINDOWS: &str = "Makase can close this window, an app by its name or every window, but not some of them. For every window, type: close all windows";
const ONE_SCREEN: &str = "Makase cannot do that for one screen or one workspace. It can only do it for all of them.";
const ONE_MIC: &str = "Makase turns the microphone on or off for every app. It cannot do that for one app alone.";
const OTHER_WINDOW: &str = "Makase does that for the window in use or for an app by its name. Go to the other window first, for example: go to the window on the left";
const WHICH_WINDOW: &str = "Makase is not sure what to close or hide. For the window in use, type: close this window";
const AUTOSTART: &str = "Makase cannot take a program out of autostart. Its line is in ~/.config/hypr/autostart.lua.";
const OFF_THE_BAR: &str = "Makase cannot take things off the bar. In a terminal, omarchy plugin list names them and omarchy plugin disable takes one off.";
const SAVE_AS: &str = "Makase cannot save a setup yet.";
const TURN_OFF: &str = "Turn what off?";
const TURN_ON: &str = "Turn what on?";
/// What `answer` says of a guess.
const NOT_SURE: &str = "Makase is not sure what you meant, so nothing was planned.";
const HOW_LONG: &str = "In how many minutes?";
/// One of `talk::QUESTIONS`.
const RESTART: &str = "Restart what: Wi-Fi, Bluetooth, audio, the shell or the computer?";

const READ_OUT: &str = "Makase cannot read anything to you or go through it. It can open it.";
const OWN_THINGS: &str = "Makase searches the web. It cannot search your files, your mail or what is on a page.";
const LETTERS: &str = "A letter or sign that is on no key takes Caps Lock and then two keys, such as ' and e for é, unless you changed that. For the emoji picker, type: emoji";
const FIND_OUT: &str = "Makase cannot find that out on this computer. To look it up on the web, start with: search the web for";

const COMPUTER: &str = "computer laptop pc machine system desktop notebook workstation box thinkpad framework macbook omarchy linux os";
/// Words between the ones that count.
const FILLER: &str = "a the my this that it its me us you your our to let please pls just ever whole entire thing stuff from automatically want need do of out down off right now again can could would i for so all go ahead and";
const NOTICES: &str = "notification notifications notif notifs popup popups toast toasts alert alerts";
const NOT: &str = "don't dont not never no without cancel abort stop avoid prevent won't can't cannot";

type Words = Vec<String>;

fn words(part: &str) -> Words {
    plain(part).into_iter().filter(|word| !word.is_empty()).collect()
}

fn one_of(word: &str, list: &str) -> bool {
    crate::request::in_list(list, word)
}

/// One of `list`, with a typing slip forgiven in a longer word.
fn meant(word: &str, list: &str) -> bool {
    list.split(' ')
        .any(|right| right == word || right.len() >= 6 && word.len() >= 5 && distance(word, right) == 1)
}

/// Where a word of `first` stands with a word of `second` at most `gap` words
/// behind it, as in "shut the laptop down". Gives both places.
fn pair(part: &Words, first: &str, second: &str, gap: usize) -> Option<(usize, usize)> {
    (0..part.len()).filter(|at| one_of(&part[*at], first)).find_map(|at| {
        let end = part.len().min(at + gap + 2);
        (at + 1..end).find(|other| one_of(&part[*other], second)).map(|other| (at, other))
    })
}

fn has(part: &Words, list: &str) -> bool {
    part.iter().any(|word| one_of(word, list))
}

/// Whether the words in front of `at` turn it around: "do not let it reboot".
/// "Do not forget to reboot" does not.
fn negated(part: &Words, at: usize) -> bool {
    part[..at]
        .iter()
        .rev()
        .find(|word| !one_of(word, FILLER) && !one_of(word, COMPUTER))
        .is_some_and(|word| one_of(word, NOT))
}

const TURN: &str = "turn switch turning switching turned";

/// Where a part asks to shut the computer down.
fn shutdown(part: &Words) -> Option<usize> {
    // "turn my laptop screen off" is about something else.
    const OTHER: &str = "screen display monitor screens monitors wifi wi-fi bluetooth keyboard touchpad touchscreen sound audio speakers mic microphone webcam camera backlight dock bar animations tray notifications lights light";
    let one = part
        .iter()
        .position(|word| meant(word, "shutdown shutdowns shut-down poweroff power-off powerdown power-down"));
    let two = pair(part, "shut shuts shutting", "down", 4).or_else(|| pair(part, "power powers powering", "off down", 4));
    let turn = pair(part, TURN, "off", 4).or_else(|| pair(part, "shut", "off", 4)).filter(|_| has(part, COMPUTER));
    one.or_else(|| two.or(turn).filter(|_| !has(part, OTHER)).map(|(at, _)| at))
}

/// Where a part asks to restart the computer.
fn reboot(part: &Words) -> Option<usize> {
    if let Some(at) = part.iter().position(|word| word.starts_with("reboot") || meant(word, "re-boot reboot")) {
        return Some(at);
    }
    pair(part, "power", "cycle", 0)
        .map(|(at, _)| at)
        .or_else(|| restart(part).filter(|at| restarts_computer(part, *at)))
}

fn restart(part: &Words) -> Option<usize> {
    part.iter().position(|word| word.starts_with("restart") || meant(word, "restart"))
}

/// "restart the computer" and "restart now", but not "restart firefox".
fn restarts_computer(part: &Words, at: usize) -> bool {
    const AFTER: &str = "when after because if in with once time quickly immediately asap everything device hyprland";
    let next = part[at + 1..].iter().find(|word| !one_of(word, FILLER));
    next.is_none_or(|word| one_of(word, AFTER) || meant(word, COMPUTER)) || has(part, COMPUTER)
}

/// Where a part asks to log out.
fn logout(part: &Words) -> Option<usize> {
    let one = part.iter().position(|word| meant(word, "logout logoff log-out log-off signout sign-out"));
    let two = pair(part, "log logs logging logged sign signs signing", "out off", 3);
    let session = pair(part, "end exit quit leave close finish kill terminate", "session hyprland omarchy", 3);
    one.or(two.or(session).map(|(at, _)| at))
}

/// Where a part has a word for closing.
fn closing(part: &Words) -> Option<usize> {
    const CLOSE: &str = "close closes closing kill quit exit shut clear end terminate nuke dismiss";
    part.iter().position(|word| one_of(word, CLOSE))
}

/// Where a part asks to close every window. "Close all windows but this one",
/// "close all firefox windows" and "close all the windows I don't need" do not.
fn close_all(part: &Words) -> Option<usize> {
    const SOME: &str =
        "else need needed use used using unused touched opened looked old older since yesterday ago don't dont haven't havent didn't didnt isn't isnt aren't arent not";
    const NOT_ALL: &str = "except but other others workspace current focused active besides apart monitor screen minimized hidden tab tabs";
    const BETWEEN: &str = "open opened running of the my these those them single this at once now please down up out";
    const WINDOWS: &str = "window windows app apps application applications program programs things thing stuff";
    let at = closing(part)?;
    // "Close all windows, I don't need them anymore" tells why.
    let tells_why = part.windows(2).any(|two| one_of(&two[0], "need needed use using") && one_of(&two[1], "them any"));
    if has(part, NOT_ALL) || !tells_why && has(&part[at..].to_vec(), SOME) {
        return None;
    }
    if has(part, "everything") {
        return Some(at);
    }
    let all = part.iter().position(|word| one_of(word, "all every each"))?;
    let next = part[all + 1..].iter().find(|word| !one_of(word, BETWEEN));
    next.is_none_or(|word| meant(word, WINDOWS)).then_some(at)
}

/// Whether a part takes a program out of autostart rather than putting it in.
fn stops_starting(part: &Words, program: &str) -> bool {
    const LOGIN: &str = "login log startup start-up autostart auto-start autostarting boot start starts starting launch launches launching open opening";
    const OUT: &str = "stop stops remove disable delete cancel prevent never don't dont not no without drop unset keeps kill exclude doesn't shouldn't";
    let about = has(part, LOGIN) || part.iter().any(|word| word == program);
    let out = has(part, OUT) || pair(part, TURN, "off", 2).is_some() || pair(part, "take get kick", "out off rid", 4).is_some();
    about && out && !has(part, "forget fail")
}

/// The same for a whole request. "don't start spotify, start slack at login"
/// is right about Slack, so a part that names the program goes first.
fn stopped(parts: &[Words], program: &str) -> bool {
    let named: Vec<&Words> = parts.iter().filter(|part| part.iter().any(|word| word == program)).collect();
    let about = if named.is_empty() { parts.iter().collect() } else { named };
    about.iter().any(|part| stops_starting(part, program))
}

/// Whether a part takes something off the bar: "remove bluetooth from the bar".
fn off_the_bar(part: &Words) -> bool {
    const ARTICLES: &str = "the my a of rid off out this that please";
    let verb = part
        .iter()
        .position(|word| one_of(word, "remove hide take delete drop disable get kick clear don't dont stop"));
    let verb = verb.or_else(|| pair(part, TURN, "off", 0).map(|(_, off)| off));
    let Some(verb) = verb else { return false };
    let bar = |word: &String| one_of(word, "bar topbar menubar statusbar");
    (verb + 2..part.len())
        .any(|at| one_of(&part[at], "from off in on out") && part[at + 1..].iter().take(4).any(bar) && part[verb + 1..at].iter().any(|word| !one_of(word, ARTICLES) && !bar(word)))
}

fn is_about_the_bar(action: &Action) -> bool {
    match action {
        Action::Cmd { argv } => argv.starts_with(&["bar".to_string(), "background".to_string()]),
        Action::Set { key, .. } => key.starts_with("clock."),
        // A question or a refusal is the model's own way out.
        Action::Ask { .. } | Action::Handoff { .. } => true,
        _ => false,
    }
}

/// "save this look as work", "store my current setup".
fn saves_a_setup(all: &Words) -> bool {
    const SETUP: &str = "look setup layout config configuration settings arrangement state session profile desktop style theme";
    let mut all = all.iter().skip_while(|word| one_of(word, "please pls can could you hey makase"));
    if !all.next().is_some_and(|word| one_of(word, "save store remember keep")) {
        return false;
    }
    let rest: Vec<&str> = all.map(String::as_str).collect();
    let this = rest.first().is_some_and(|word| one_of(word, "this my the current it everything that"));
    this && (rest.iter().take(4).any(|word| one_of(word, SETUP)) || rest.get(1) == Some(&"as"))
}

fn runs(action: &Action, command: &str) -> bool {
    matches!(action, Action::Cmd { argv } if argv.iter().map(String::as_str).eq(command.split(' ')))
}

/// "No gaps, but only on the external monitor". Omarchy has nothing for one
/// screen, so the command would change every one of them.
fn for_one_screen(all: &Words) -> bool {
    const BETWEEN: &str = "the my this that other external second left right big small laptop new main first current";
    let only = all.iter().position(|word| one_of(word, "only just"));
    let place = all.iter().enumerate().position(|(at, word)| {
        let next = all[at + 1..].iter().find(|word| !one_of(word, BETWEEN));
        one_of(word, "on for in") && next.is_some_and(|word| one_of(word, "monitor screen display workspace desktop tv projector"))
    });
    matches!((only, place), (Some(only), Some(place)) if only + 1 == place || only > place)
}

/// True for a change of the look that is the same on every screen.
fn is_everywhere(action: &Action) -> bool {
    match action {
        Action::Cmd { argv } => matches!(
            argv.iter().map(String::as_str).collect::<Vec<_>>()[..],
            ["hyprland", "window", "gaps", ..] | ["hyprland", "corners", ..] | ["toggle", "animations", ..] | ["theme", ..]
        ),
        Action::Set { key, .. } => ["general.", "decoration.", "animations."].iter().any(|start| key.starts_with(start)),
        _ => false,
    }
}

/// Why `actions` do something else with the thing that was named.
fn takes_it_for_another(request: &str, actions: &[Action]) -> Option<&'static str> {
    [
        (meant::records_anew(request, actions), meant::OLD_RECORDING),
        (meant::wants_the_camera(request, actions), meant::NO_CAMERA),
        (meant::reminds_somebody_else(request, actions), meant::NOT_YOU),
    ]
    .into_iter()
    .find_map(|(is, why)| is.then_some(why))
}

/// What the user gets instead of `actions`, or `None` when they fit `text`.
pub fn check(text: &str, actions: &[Action]) -> Option<Action> {
    let handoff = |reason: &str| Some(Action::Handoff { reason: reason.into() });
    let ask = |question: &str| Some(Action::Ask { question: question.into() });
    let all = words(text);
    let parts: Vec<Words> = parts(&text.to_lowercase()).iter().map(|part| words(part)).collect();

    // "turn it off" on its own names nothing, whatever the model made of it.
    const NOTHING_NAMED: &str = "it that this thing the please pls can could you now again just ok okay hey back";
    let bare = |last: &str| has(&all, last) && all.iter().all(|word| word == last || one_of(word, TURN) || word == "shut" || one_of(word, NOTHING_NAMED));
    if bare("off") {
        return ask(TURN_OFF);
    }
    if bare("on") {
        return ask(TURN_ON);
    }

    if for_one_screen(&all) && actions.iter().any(is_everywhere) {
        return handoff(ONE_SCREEN);
    }
    if meant::makes_another_reminder(text, actions) {
        return handoff(meant::ONE_REMINDER);
    }
    if meant::makes_up_the_time(text, actions) {
        let asks = cover::asks_for_a_reminder(text);
        return if asks { ask(HOW_LONG) } else { handoff(NOT_SURE) };
    }
    if actions.iter().any(|action| !matches!(action, Action::Ask { .. } | Action::Handoff { .. })) {
        if meant::only_names(text) {
            return handoff(meant::TOLD);
        }
        if let Some(why) = meant::names_both_sides(&all, actions) {
            return handoff(why);
        }
    }
    if let Some(why) = takes_it_for_another(text, actions) {
        return handoff(why);
    }
    let removes = |action: &Action| matches!(action, Action::Cmd { argv } if argv.last().is_some_and(|route| route.starts_with("remove.")));
    if actions.iter().any(removes) && meant::deletes_files(text) {
        return handoff(meant::FILES_STAY);
    }
    if actions.iter().any(mutes) && meant::mutes_other_people(text) {
        return handoff(meant::OTHER_PEOPLE);
    }

    // Each finds the place in a part that asks for the action.
    let asked = |find: &dyn Fn(&Words) -> Option<usize>, otherwise: Action| -> Option<Action> {
        let mut said = parts.iter().filter_map(|part| find(part).map(|at| negated(part, at))).peekable();
        if said.peek().is_none() {
            return Some(otherwise);
        }
        said.all(|not| not).then(|| Action::Handoff { reason: SAID_NOT_TO.into() })
    };
    let no_command = || Action::Handoff { reason: NO_COMMAND.into() };
    for action in actions {
        let instead = if runs(action, "system shutdown") {
            let says_off = has(&all, "off");
            asked(&shutdown, if says_off { Action::Ask { question: TURN_OFF.into() } } else { no_command() })
        } else if runs(action, "system reboot") {
            // "turn it off and on again"
            let cycle = all.windows(3).any(|three| three == ["off", "and", "on"]);
            let something = parts.iter().any(|part| restart(part).is_some());
            let otherwise = if something { Action::Ask { question: RESTART.into() } } else { no_command() };
            if cycle {
                None
            } else {
                asked(&reboot, otherwise)
            }
        } else if runs(action, "system logout") {
            asked(&logout, no_command())
        } else if runs(action, "hyprland window close all") {
            let forbidden = parts.iter().any(|part| closing(part).is_some_and(|at| negated(part, at)));
            let reason = if forbidden { SAID_NOT_TO } else { ALL_WINDOWS };
            asked(&close_all, Action::Handoff { reason: reason.into() })
        } else if about::harms(text, action) {
            let named = parts.iter().any(|part| has(part, NOTICES));
            Some(Action::Handoff {
                reason: if named { notices::SOME } else { NO_COMMAND }.into(),
            })
        } else if let Action::Start { program } = action {
            stopped(&parts, program).then(|| Action::Handoff { reason: AUTOSTART.into() })
        } else {
            None
        };
        if instead.is_some() {
            return instead;
        }
    }
    // The menu can hide the percentage, and nothing else of the battery.
    // Every word has to be known, because a mouse has a battery as well.
    let hides_percent = |part: &Words| {
        const HIDES: &str = "hide remove take drop disable get turn";
        const NOTS: &str = "don't dont not no never stop";
        const OTHERS: &str =
            "please can could you i do want to show display rid the my this laptop laptop's battery battery's percentage percent in from on off of out top bar topbar";
        let percent = has(part, "percentage percent") || text.split(' ').any(|word| ["%", "battery%"].contains(&word));
        let known = |word: &String| [HIDES, NOTS, OTHERS].iter().any(|list| one_of(word, list));
        // "Don't show it" hides it, and "don't hide it" does not.
        percent
            && has(part, "battery")
            && part.iter().all(known)
            && has(part, HIDES) != has(part, NOTS)
            && actions
                .iter()
                .any(|action| runs(action, "menu summon appearance.top-bar.indicators.battery-percentage-off"))
    };
    if parts.iter().any(|part| off_the_bar(part) && !hides_percent(part)) && !actions.iter().any(is_about_the_bar) {
        return handoff(OFF_THE_BAR);
    }
    let kept = |action: &Action| match action {
        Action::Cmd { argv } => argv[0] == "capture" || argv[0] == "reminder",
        Action::Ask { .. } | Action::Handoff { .. } => true,
        _ => false,
    };
    if saves_a_setup(&all) && !actions.iter().any(kept) {
        return handoff(SAVE_AS);
    }
    None
}

/// Words in front of an order.
const POLITE: &str = "please pls plz can could would will you u hey hi ok okay makase just now i i'd id want wanna need like to let let's lets me and then quickly kindly";

/// The request without the polite words in front.
pub fn order(request: &str) -> &str {
    let mut rest = request.trim();
    while let Some((first, more)) = rest.split_once(' ') {
        if !one_of(first.trim_end_matches(','), POLITE) {
            break;
        }
        rest = more.trim_start();
    }
    rest
}

/// "Why is my fan so loud" and "what makes it slow". "Why not lock the screen"
/// is an order.
fn asks_why(all: &[String]) -> bool {
    match all {
        [why, next, ..] if one_of(why, "why why's whys") => !one_of(next, "not don't dont"),
        [how, come, ..] if how == "how" => come == "come",
        [what, makes, ..] if one_of(what, "what what's whats") => {
            one_of(makes, "makes making causes causing slowing") || makes == "is" && all.get(2).is_some_and(|word| one_of(word, "making causing slowing"))
        }
        _ => false,
    }
}

/// "Read me my mail", "read it aloud" and "sum up this page". "Read my mail" is
/// what somebody does on their own.
fn wants_a_reader(all: &[String]) -> bool {
    match all {
        [read, out, ..] if one_of(read, "read reread") && one_of(out, "me out aloud us") => true,
        [read, .., last] if one_of(read, "read reread") && one_of(last, "aloud loud loudly me") => true,
        [sum, up, ..] if sum == "sum" => up == "up",
        [verb, _, ..] => one_of(verb, "summarize summarise translate transcribe recite narrate proofread"),
        _ => false,
    }
}

/// What the search would go through is on this computer and not on the web.
fn is_own(text: &[String]) -> bool {
    const KEPT: &str = "file files folder folders document documents doc docs pdf pdfs photo photos picture pictures image images scan scans resume cv invoice invoices receipt receipts mail mails \
        email emails message messages note notes contact contacts calendar chat chats download downloads screenshot screenshots recording recordings passport contract spreadsheet presentation \
        shift shifts rota roster timetable schedule appointment appointments booking bookings bill bills payslip payslips homework grades tickets orders prescription prescriptions letter letters";
    const OPEN: &str = "page tab site website document file pdf window text folder email mail";
    let text = match text {
        [place, rest @ ..] if one_of(place, "in on through inside") => rest,
        _ => text,
    };
    match text {
        [this, thing, ..] if one_of(this, "this current open") => one_of(thing, OPEN),
        [whose, rest @ ..] if one_of(whose, "my our") => rest.iter().take(3).any(|word| one_of(word, KEPT)),
        [the, thing, who, ..] if the == "the" => one_of(thing, KEPT) && one_of(who, "i that from with called named for"),
        _ => false,
    }
}

/// A question about what runs here: "which process is using port 3000".
fn is_about_this_computer(text: &[String]) -> bool {
    const ASKS: &str = "what what's which who who's where if whether why how";
    const INSIDE: &str = "port process processes cpu gpu ram memory disk wifi wi-fi network battery fan fans driver drivers kernel service services app apps program programs package packages mic microphone \
        camera webcam printer usb drive storage space computer laptop pc machine";
    const DOES: &str = "using uses use used eats eating hogging hogs running runs runs drains draining blocking blocks listening taking takes connected slow slows slowing open installed left owns holds locking crashed \
        crashes crashing woke wakes waking keeps loud noisy hot warm";
    const ADVICE: &str = "best better good cheapest how should to can";
    let asks = text.first().is_some_and(|word| one_of(word, ASKS));
    let has = |list: &str| text.iter().any(|word| one_of(word, list));
    let mine = has("my this") || text.iter().skip(1).any(|word| one_of(word, "i me"));
    let advised = text.iter().skip(1).any(|word| one_of(word, ADVICE));
    asks && has(INSIDE) && (has(DOES) || mine) && !advised
}

/// One of several screens, for a change that goes for all of them: "hide the
/// dock on the other monitor".
fn names_one_screen(request: &str) -> bool {
    const WHICH: &str = "other second third external left right laptop laptop's big small main primary internal left-hand right-hand";
    words(request)
        .windows(4)
        .any(|four| one_of(&four[0], "on of for at in") && one_of(&four[1], "the my") && one_of(&four[2], WHICH) && one_of(&four[3], "screen monitor display"))
}

/// Whether the request is about one screen and the change goes for all of them.
pub fn misses_a_screen(request: &str, actions: &[Action]) -> bool {
    // These are for one window or one screen.
    const PLACED: &[&str] = &["open.", "focus.", "close.", "window.", "ws.", "app.", "screen.", "space.", "place.", "bright.", "scaled."];
    let has_a_place = |action: &Action| match action {
        Action::Cmd { argv } => ["capture", "reminder", "menu", "shell"].contains(&argv[0].as_str()) || argv.iter().any(|word| word == "monitor"),
        Action::Set { .. } => false,
        Action::Do { card, .. } => PLACED.iter().any(|of| card.starts_with(of)),
        _ => true,
    };
    !actions.is_empty() && !actions.iter().any(has_a_place) && names_one_screen(request)
}

/// "Mute the sound, nah" and "open Firefox, never mind". Who takes an order back
/// in the same line wants nothing done. A change of mind has an order behind the
/// "no", and a question may end with one.
pub fn is_taken_back(request: &str) -> bool {
    const NOES: &str = "no nah nope naw dont don't";
    const AROUND: &str = "oh hmm hm wait actually oops ah um uh ok okay sorry please pls thanks thank you";
    const BACK: &[&str] = &[
        "never mind",
        "nevermind",
        "nvm",
        "cancel",
        "cancel that",
        "cancel it",
        "forget it",
        "forget that",
        "forget about it",
        "scratch that",
    ];
    // A name or a text may end like this.
    const TEXTS: &str = "search google find look play remind write type say call name remember note translate";
    const NAMES: &str = "or yes say says said called named saying";
    let request = request.trim();
    if request.ends_with('?') || request.contains(['"', '“']) {
        return false;
    }
    let all: Vec<&str> = request.split_whitespace().collect();
    let plain: Vec<String> = all.iter().map(|word| words(word).join(" ")).collect();
    let run = plain.iter().rev().take_while(|word| word.is_empty() || one_of(word, NOES) || one_of(word, AROUND)).count();
    // What is left in front has to be an order.
    let is_apart = |at: usize| (1..plain.len()).contains(&at) && (all[at - 1].ends_with([',', '.', ';', '!', '…', ':', '-', '–', '—']) || plain[at].is_empty());
    let has_text = plain.iter().find(|word| !one_of(word, POLITE)).is_none_or(|first| one_of(first, TEXTS));
    let start = plain.len() - run;
    // "Turn the screen off if I don't".
    let goes_on = start > 0 && one_of(&plain[start - 1], "i you we he she they who") && plain.get(start).is_some_and(|word| one_of(word, "dont don't"));
    if start > 0 && !goes_on && plain[start..].iter().any(|word| one_of(word, NOES)) && !one_of(&plain[start - 1], NAMES) {
        // "Turn on light mode oh no" needs no comma.
        return !has_text || (start..plain.len()).any(is_apart);
    }
    // "Don't shut down, cancel it" says the same twice, and takes back a timer.
    let first = plain.iter().position(|word| !one_of(word, POLITE) && !one_of(word, AROUND)).unwrap_or(0);
    let verb = plain.get(first).map_or("", String::as_str);
    if one_of(verb, "don't dont cancel stop abort") || verb == "do" && plain.get(first + 1).is_some_and(|next| next == "not") {
        return false;
    }
    // "Actually, forget it" has small words in front.
    let said = |at: usize| {
        plain[at..]
            .iter()
            .skip_while(|word| word.is_empty() || one_of(word, AROUND))
            .cloned()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let is_back = |at: usize| is_apart(at) && BACK.contains(&said(at).trim());
    if (1..plain.len()).any(is_back) || meant::is_called_off(&plain, &is_apart, has_text) || cover::takes_back(request) {
        return true;
    }
    // "Should I lock it or not" asks, and "I said don't" and "the one that is not" go on.
    const ASKS: &str = "what what's which who where when why how is are am was should does did if";
    const GOES_ON: &str = "i you we he she they it who that which if to why i'd you'd would could said says say called named";
    let Some(first) = plain
        .iter()
        .position(|word| !one_of(word, POLITE) && !one_of(word, AROUND))
        .filter(|first| !one_of(&plain[*first], ASKS))
    else {
        return false;
    };
    let orders = reader::starts_an_order(&plain[first]);
    // "Bluetooth is connected or not" asks as well.
    if !orders && matches!(&plain[..], [.., or, not] if or == "or" && one_of(not, "not no")) {
        return false;
    }
    (first + 1..plain.len()).any(|at| {
        // A mark with nothing around it is a word of no letters.
        let end: Vec<&str> = plain[at..].iter().map(String::as_str).filter(|word| !word.is_empty()).collect();
        let back = takes_back(&end);
        let goes_on = || one_of(&plain[at - 1], GOES_ON);
        match back {
            Some(Back::Clear) => is_apart(at) || !has_text && !goes_on(),
            Some(Back::Apart) => (is_apart(at) && orders || one_of(end[0], "or no actually wait") && !one_of(&plain[at - 1], "to into on in and")) && !has_text,
            None => false,
        }
    })
}

/// How clear it is that the words at the end of a request take it back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Back {
    Clear,
    /// Only behind a mark, and behind an order: "mute the sound, stop".
    Apart,
}

/// "No don't", "I was only joking" and "it's fine as it is": words that are for
/// taking an order back, and nothing beside them. "It's fine if it's bright" says
/// more.
pub fn takes_back(words: &[&str]) -> Option<Back> {
    const CLEAR: &[&str] = &[
        "dont",
        "do not",
        "dont do it",
        "dont do that",
        "dont do this",
        "do not do it",
        "do not do that",
        "joking",
        "kidding",
        "jk",
        "that was a joke",
        "it was a joke",
        "thats a joke",
        "its a joke",
        "just a joke",
        "only a joke",
        "i joked",
        "never mind",
        "nevermind",
        "nvm",
        "forget it",
        "forget that",
        "forget about it",
        "scratch that",
        "strike that",
        "cancel that",
        "i take that back",
        "i take it back",
        "changed my mind",
        "i changed my mind",
        "i have changed my mind",
        "ive changed my mind",
        "on second thought no",
        "on second thought dont",
        "on second thoughts no",
        "or not",
        "maybe not",
        "perhaps not",
        "rather not",
        "better not",
        "id rather not",
        "its fine",
        "it is fine",
        "its fine as it is",
        "it is fine as it is",
        "its fine as is",
        "its fine like this",
        "its fine like that",
        "its fine the way it is",
        "its good as it is",
        "its ok as it is",
        "its okay as it is",
        "no need to",
    ];
    const APART: &[&str] = &[
        "stop",
        "stop it",
        "stop that",
        "wait",
        "cancel",
        "cancel it",
        "leave it",
        "leave it as it is",
        "leave it as is",
        "leave it alone",
        "leave it be",
        "leave it on",
        "keep it",
        "its ok",
        "its okay",
        "it is ok",
        "it is okay",
        "all good",
        "its all good",
        "no need",
        "not really",
        "you dont have to",
        "you dont need to",
        "dont bother",
        "not now",
    ];
    const AROUND: &[&str] = &[
        "no",
        "nah",
        "nope",
        "oh",
        "ah",
        "um",
        "uh",
        "hmm",
        "wait",
        "actually",
        "sorry",
        "please",
        "pls",
        "lol",
        "haha",
        "ha",
        "lmao",
        "just",
        "only",
        "or",
        "well",
        "ok",
        "okay",
        "now",
        "then",
        "thanks",
        "really",
        "but",
        "and",
        "i was",
        "i am",
        "im",
        "that was",
        "thats",
        "it was",
        "maybe",
        "on second thought",
        "on second thoughts",
        "i mean",
        "again",
    ];
    static ALL: OnceLock<Vec<(Vec<&str>, Option<Back>)>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let lists = [(CLEAR, Some(Back::Clear)), (APART, Some(Back::Apart)), (AROUND, None)];
        lists.iter().flat_map(|(list, is)| list.iter().map(|said| (said.split(' ').collect(), *is))).collect()
    });
    let words: Vec<String> = words.iter().map(|word| word.replace(['\'', '’'], "")).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    // The best that the words up to each place come to. `None` is a place that
    // nothing reaches.
    let mut best: Vec<Option<Option<Back>>> = vec![None; words.len() + 1];
    best[0] = Some(None);
    let clearer = |one: Option<Back>, other: Option<Back>| match (one, other) {
        (Some(Back::Clear), _) | (_, Some(Back::Clear)) => Some(Back::Clear),
        (one, other) => one.or(other),
    };
    for at in 0..words.len() {
        let Some(so_far) = best[at] else { continue };
        for (said, is) in all {
            if words[at..].starts_with(said) {
                let end = &mut best[at + said.len()];
                *end = Some(clearer(end.flatten(), clearer(so_far, *is)));
            }
        }
    }
    best[words.len()].flatten()
}

/// What a request asks for beside the one thing in its plan, in its own words:
/// the other one of two choices, a second side or a second time.
pub fn second_wish(request: &str) -> Option<String> {
    other_choice(request)
        .or_else(|| other_side(request))
        .or_else(|| left::second_time(request))
        .or_else(|| aside::stays_behind(request))
        .or_else(|| aside::in_the_picture(request))
}

/// "And right" in "put the bar on the left and right". One thing is on one side,
/// and "right" is no courtesy there. "From the left to the right" names one.
fn other_side(request: &str) -> Option<String> {
    const SIDES: &str = "left right top bottom";
    const WAYS: &[&str] = &["brighter darker", "louder quieter", "bigger smaller", "up down"];
    let all: Vec<&str> = request.split_whitespace().collect();
    let plain: Vec<String> = all.iter().map(|word| words(word).join(" ")).collect();
    let last = plain.iter().rposition(|word| !one_of(word, "please pls thanks"))?;
    let small = plain[..last].iter().rev().take_while(|word| one_of(word, "to on at the")).count();
    let before = (last - small).checked_sub(1)?;
    let joined = one_of(&plain[before], "and then");
    let side = if joined { before.checked_sub(1)? } else { before };
    let both = |list: &str| one_of(&plain[last], list) && one_of(&plain[side], list);
    let is_two = (both(SIDES) || WAYS.iter().any(|ways| both(ways))) && plain[last] != plain[side];
    (is_two && (joined || all[side].ends_with(','))).then(|| all[side + 1..=last].join(" ").trim_end_matches(['.', '!', ',']).to_string())
}

/// "Or pause the music" in "mute the sound or pause the music". Makase does one
/// thing of the two, so the box names the other. `None` for "or something" and
/// for what should be gone: "no gaps or borders".
fn other_choice(request: &str) -> Option<String> {
    const TEXTS: &str = "search google find look remind reminder note write type say call name translate timer alarm whether";
    const NOES: &str = "no not don't dont never without neither either";
    const LOOSE: &str = "so something anything whatever whichever somewhere similar less more else not don't dont rather maybe any some other another the";
    const PAIRS: &[(&str, &str)] = &[
        ("up", "down"),
        ("left", "right"),
        ("top", "bottom"),
        ("on", "off"),
        ("dark", "light"),
        ("louder", "quieter"),
        ("brighter", "darker"),
        ("bigger", "smaller"),
    ];
    if request.trim_end().ends_with('?') || request.contains(['"', '“']) {
        return None;
    }
    let all: Vec<&str> = request.split_whitespace().collect();
    let plain: Vec<String> = all.iter().map(|word| words(word).join(" ")).collect();
    let at = (1..all.len().saturating_sub(1)).find(|at| plain[*at] == "or")?;
    let (before, after) = (&plain[..at], &plain[at + 1..]);
    if before.iter().any(|word| one_of(word, TEXTS) || one_of(word, NOES)) {
        return None;
    }
    let has = |list: &[String], word: &str| list.iter().any(|other| other == word);
    let is_pair = || {
        PAIRS
            .iter()
            .any(|(one, other)| has(before, one) && after[0] == *other || has(before, other) && after[0] == *one)
    };
    let just = after.iter().position(|word| !one_of(word, "just only simply better even")).unwrap_or(0);
    let is_order = reader::starts_an_order(&after[just]) && !(after.len() == 1 && after[0] == "so");
    let is_number = after[0].starts_with(|c: char| c.is_ascii_digit()) && before.iter().any(|word| word.contains(|c: char| c.is_ascii_digit()));
    let is_name = || !one_of(&after[0], LOOSE) && after.len() < 4 && (crate::apps::is_known(&after[0]) || !cover::names_nothing(&after.join(" ")));
    (is_order || is_pair() || is_number || is_name()).then(|| all[at..].join(" ").trim_end_matches(['.', '!', ',']).to_string())
}

/// "For a minute" in a request, as it was typed. What Makase turns off stays off.
pub fn span(request: &str) -> Option<String> {
    const UNITS: &str = "second seconds sec secs moment moments minute minutes min mins bit while hour hours";
    let all: Vec<&str> = request.split_whitespace().collect();
    let plain: Vec<String> = all.iter().map(|word| words(word).join(" ")).collect();
    let from = plain.iter().position(|word| word == "for")?;
    let to = (from + 1..plain.len().min(from + 6)).find(|at| one_of(&plain[*at], UNITS))?;
    Some(all[from..=to].join(" ").trim_end_matches([',', '.', '!', '?']).to_string())
}

/// "Mute the mic in Discord" is about one app. "I am in Zoom" says why.
fn is_for_one_app(all: &[String]) -> bool {
    let is_app = |word: &String| crate::apps::is_known(word) || one_of(word, "zoom teams slack discord meet skype webex");
    // "I am on Discord, mute the mic" has the same "on".
    let is_in = |three: &[String]| one_of(&three[1], "in inside for") && !one_of(&three[0], "im i'm am are we're is he's she's they're already live");
    let is_on = |three: &[String]| three[1] == "on" && one_of(&three[0], "mic microphone mike me myself");
    all.windows(3).any(|three| is_app(&three[2]) && (is_in(three) || is_on(three)))
}

/// "The door is open, close it" is about no window. An app by its name is not
/// looked at here, as its card closes that app.
fn is_about_no_window(all: &[String]) -> bool {
    const WINDOWS: &str = "window windows app apps application program popup popups page tab dialog message thing screen one video site website file document terminal browser editor player game movie folder \
        picture photo image pdf tool settings panel menu";
    const WHICH: &str = "the my this that our damn stupid annoying old new current last other big small whole little";
    let end = all.iter().rposition(|word| !one_of(word, "please pls thanks now ok okay for me"));
    let Some(end) = end.filter(|end| *end > 3) else { return false };
    let orders = one_of(&all[end - 1], "close hide kill quit minimize minimise shut end") && one_of(&all[end], "it that them this");
    let is = all.iter().position(|word| one_of(word, "is are was keeps has looks seems isn't wont won't"));
    let Some(is) = is.filter(|is| *is > 1 && *is < end - 1) else { return false };
    let about = &all[..is];
    let names = || about.iter().all(|word| one_of(word, WHICH) || one_of(word, WINDOWS)) || about.iter().any(|word| crate::apps::is_known(word));
    orders && one_of(&about[0], "the my this that our his her") && !names()
}

/// "Move the window on the left to workspace 3". The cards move the window in use.
fn moves_another(all: &[String]) -> bool {
    let window = all
        .windows(4)
        .position(|four| one_of(&four[0], "window one app") && one_of(&four[1], "on at") && four[2] == "the" && one_of(&four[3], "left right top bottom"));
    let is_verb = |word: &String| one_of(word, "move send put bring throw pass take push shift get");
    window.is_some_and(|at| all[..at].iter().any(is_verb) && all[at + 4..].iter().any(|word| one_of(word, "to on over here onto")))
}

/// "I just muted the mic" and "I might close this window" tell something. "I
/// would like" and "I just want" ask.
fn is_told(all: &[String]) -> bool {
    const DONE: &str = "muted unmuted closed paused stopped turned opened locked switched changed hid moved disabled enabled set emptied";
    const ASKS: &str = "like love want prefer need rather use appreciate be have wish enjoy";
    let [who, rest @ ..] = all else { return false };
    if !one_of(who, "i we he she they i've we've somebody someone") {
        return false;
    }
    let skipped = rest.iter().take_while(|word| one_of(word, "just have had has already also both")).count();
    let Some(verb) = rest.get(skipped) else { return false };
    let tells = one_of(verb, "always usually often sometimes never might may would could") && rest.get(skipped + 1).is_some_and(|next| !one_of(next, ASKS));
    // "I was about to mute the sound".
    let nearly = || {
        let rest = rest.join(" ");
        ["was about to ", "was going to ", "almost ", "nearly "].iter().any(|start| rest.starts_with(start))
    };
    one_of(verb, DONE) || tells || nearly()
}

/// The same for the whole request. "I muted myself by accident, unmute me" has
/// its order behind the comma.
pub fn only_tells(request: &str) -> bool {
    let is_list = request.trim_end_matches(['.', '!', '?', ' ']).contains([',', '.', ';', '!']);
    !is_list && (is_told(&words(request)) || has_it_from_somebody(&words(request)))
}

/// "She told me to mute the mic", "the button says lock the screen" and "I was
/// about to close it" have the words of an order, and it is the order of nobody
/// who types here. "I told you to lock it" and "I want it to lock" ask.
fn has_it_from_somebody(all: &[String]) -> bool {
    const TELLS: &[&str] = &[
        "called",
        "named",
        "titled",
        "labeled",
        "labelled",
        "says",
        "said",
        "reads",
        "told me to",
        "asked me to",
        "wants me to",
        "want me to",
        "tells me to",
        "told us to",
        "asked us to",
        "was about to",
        "was going to",
        "were going to",
        "were about to",
        "used to",
        "almost",
        "nearly",
        "forgot to",
    ];
    let line = all.iter().map(|word| word.replace('\'', "")).collect::<Vec<_>>();
    let said = |at: usize| {
        TELLS
            .iter()
            .find(|tells| line[at..].starts_with(&tells.split(' ').map(String::from).collect::<Vec<_>>()))
            .map(|tells| (at, tells.split(' ').count()))
    };
    let Some((at, long)) = (1..line.len()).find_map(said) else { return false };
    let mine = at == 1 && line[0] == "i" && line[at] == "said";
    let asks = one_of(&line[0], "if when what which who where why how is are") || reader::starts_an_order(&line[0]);
    !mine && !asks && line.get(at + long).is_some_and(|next| reader::starts_an_order(next))
}

/// "The terminal" in "bigger text in the terminal". Makase changes the text, and
/// how windows let the background through, for everything at once.
pub fn place_of_all(request: &str) -> Option<String> {
    let all: Vec<&str> = request.split_whitespace().collect();
    let plain: Vec<String> = all.iter().map(|word| words(word).join(" ")).collect();
    let at = plain.iter().position(|word| one_of(word, "terminal terminals console bar"))?;
    let from = (at.saturating_sub(2)..at).find(|from| {
        let whose = plain[from + 1..at].iter().all(|word| one_of(word, "the my this"));
        one_of(&plain[*from], "in on of inside for") && whose
    });
    Some(all[from.unwrap_or(at)..=at].join(" ").trim_end_matches([',', '.', '!', '?']).to_string())
}

/// "Wake me up at 7", which the model reads as "remind me at 7 to wake up". A
/// reminder is a note on the screen, and that may wake nobody, so its plan is one
/// to read.
pub fn wants_to_wake(request: &str) -> bool {
    words(request).windows(2).any(|pair| pair[0] == "wake" && ["me", "up"].contains(&pair[1].as_str()))
}

/// "Mute the sound at 10" is about a time, and the model read a volume of 10%.
pub fn mutes_at(request: &str, actions: &[Action]) -> bool {
    let sets = |action: &Action| matches!(action, Action::Set { key, .. } if key == "audio.volume");
    let all = words(request);
    let mutes = all.iter().position(|word| one_of(word, "mute silence"));
    actions.iter().any(sets) && mutes.is_some_and(|mutes| all[mutes..].iter().any(|word| word == "at"))
}

fn mutes(action: &Action) -> bool {
    matches!(action, Action::Cmd { argv } if argv[0] == "audio" && argv.iter().any(|word| word.starts_with("mute")))
}

/// Why a request that the cards read, or did not, is none for a plan at all.
fn is_no_order(request: &str, read: &Read) -> Option<String> {
    let all = words(request);
    let (actions, card): (&[Action], &str) = match read {
        Read::One(reading) => (&reading.actions, reading.card.map_or("", |card| card.id)),
        Read::No => (&[], ""),
        _ => return None,
    };
    let is_read = !actions.is_empty();
    let opens = ["open.", "focus."].iter().any(|of| card.starts_with(of));
    if (!is_read || card == "open.search") && web::asks_for_a_letter(&all) {
        return Some(LETTERS.into());
    }
    let why = if (!is_read || actions.iter().any(mutes)) && meant::mutes_other_people(request) {
        meant::OTHER_PEOPLE
    } else if (!is_read || card == "ask.wifi_password") && aside::is_another_network(&all) {
        aside::ANOTHER_NETWORK
    } else if card == "power.later" && aside::is_off_for(request) {
        aside::OFF_FOR
    } else if card == "window.close" && aside::is_about_the_room(&all) {
        WHICH_WINDOW
    } else if (!is_read || card == "window.close") && meant::says_near(&all) || meant::only_names(request) {
        meant::TOLD
    } else if is_read && meant::forbids_it_all(request) {
        SAID_NOT_TO
    } else if opens && meant::wants_it_gone(&all) {
        WHICH_WINDOW
    } else if card == "window.unfull" && meant::is_no_full_screen(request) {
        NOT_SURE
    } else if card.starts_with("media.") && meant::presses_a_button(&all) {
        cover::INSIDE
    } else if card == "media.play" && meant::plays_a_film(&all) {
        cover::PLAYS
    } else if let Some(why) = takes_it_for_another(request, actions) {
        why
    } else {
        let waits = meant::first_waits(request).and_then(|order| cover::cannot(&order, false));
        let both = || meant::names_both_sides(&all, actions).map(String::from);
        return waits.or_else(both);
    };
    Some(why.into())
}

/// The bar or the dock goes for one picture, and nothing brings it back.
fn hides_for_a_picture(all: &[String], actions: &[Action]) -> bool {
    let takes = actions.iter().any(|action| runs(action, "capture screenshot"));
    let hides = |action: &Action| ["toggle bar hidden", "dock visibility hidden"].iter().any(|hides| runs(action, hides));
    takes && all.iter().any(|word| one_of(word, "without no minus except excluding")) && actions.iter().any(hides)
}

/// Two steps that set the same thing to something else. Only the last one stays.
fn sets_it_twice(actions: &[Action]) -> bool {
    let same = |one: &Action, other: &Action| matches!((one, other), (Action::Set { key, to }, Action::Set { key: again, to: then }) if key == again && to != then);
    actions.iter().enumerate().any(|(at, one)| actions[..at].iter().any(|before| same(before, one)))
}

/// What the cards made of a request, held against what it asks for. A phrase
/// may take in words that want something else, and then the plan is a guess,
/// or there is none and a sentence says why.
pub fn held(request: &str, read: Read) -> Read {
    if let Some(why) = is_no_order(request, &read) {
        return Read::Out(why);
    }
    let Read::One(reading) = read else { return read };
    if reading.actions.is_empty() {
        return Read::One(reading);
    }
    let all = words(request);
    let start = all.iter().take_while(|word| one_of(word, POLITE)).count();
    let all = &all[start.min(all.len().saturating_sub(1))..];
    let opens = |action: &Action| matches!(action, Action::Do { card, .. } if card.starts_with("open.") || card == "focus.app");
    let guess = |reading: Reading| {
        Read::One(Reading {
            evidence: Evidence::Guess,
            ..reading
        })
    };
    if reading.actions.iter().all(opens) && wants_a_reader(all) {
        return Read::Out(READ_OUT.into());
    }
    if reading.card.is_some_and(|card| card.id == "open.search") {
        return web::searched(request, all, reading);
    }
    // "Can I have the video on the whole screen" is about how large it plays.
    const MAKES: &str = "record recording recorded film filming filmed capture capturing take make shoot start begin screencast";
    let is_large = all
        .windows(3)
        .any(|three| three[0] == "on" && one_of(&three[1], "the my whole full entire") && one_of(&three[2], "whole full entire screen"));
    if reading.card.is_some_and(|card| card.id == "record.start") && is_large && !all.iter().any(|word| one_of(word, MAKES)) {
        return Read::No;
    }
    // "Download the new Firefox" opened the downloads and Firefox.
    const FETCHES: &str = "download upload update upgrade uninstall delete send print rename share email copy move";
    // "Email on the left and calendar on the right" names two things to open.
    if all.len() > 1 && one_of(&all[0], FETCHES) && reading.actions.iter().all(opens) && pair::of(request).is_none() {
        return Read::No;
    }
    // "Volume 30 on the headphones and 50 on the speakers" sets one thing twice.
    // "A screenshot without the bar" leaves the bar hidden.
    // The list of what runs is the answer to "why is this so slow".
    let asks_why = asks_why(all) && reading.card.is_none_or(|card| card.id != "open.activity");
    let needs_a_look = reading.card.is_some_and(|card| aside::needs_a_look(all, card.id));
    if needs_a_look || asks_why || sets_it_twice(&reading.actions) || hides_for_a_picture(all, &reading.actions) {
        return guess(reading);
    }
    let done: Vec<&str> = reading
        .actions
        .iter()
        .filter_map(|action| match action {
            Action::Do { card, .. } => Some(card.as_str()),
            _ => None,
        })
        .collect();
    let mutes = |action: &Action| matches!(action, Action::Cmd { argv } if argv.starts_with(&["audio".into(), "input".into(), "muted".into()]));
    if reading.actions.iter().any(mutes) && is_for_one_app(all) {
        return Read::Out(ONE_MIC.into());
    }
    if done.iter().any(|card| ["window.close", "window.min", "window.kill"].contains(card)) && is_about_no_window(all) {
        return Read::Out(WHICH_WINDOW.into());
    }
    if done.iter().any(|card| card.starts_with("window.")) && moves_another(all) {
        return Read::Out(OTHER_WINDOW.into());
    }
    // A guess is worth less than a sentence that says why it cannot be done.
    if reading.evidence == Evidence::Guess && cover::cannot(request, reader::has_a_time(&reading)).is_some() {
        return Read::No;
    }
    // "Move this to workspace 3 and Spotify too" moves both.
    let goes_along = all.last().is_some_and(|last| one_of(last, "too also well")) && !all.iter().any(|word| one_of(word, "open start launch run"));
    if goes_along && done.iter().any(|card| card.starts_with("window.to_")) && done.contains(&"open.app") {
        return guess(reading);
    }
    // "I can't close this window" may also be about one that should stay.
    let forces = done.contains(&"window.kill") && one_of(&all[0], "cannot can't cant") && !all.iter().any(|word| one_of(word, "kill force end quit"));
    // The "would" of "I would mute the sound" is among the polite words.
    if forces || only_tells(request) {
        return guess(reading);
    }
    if misses_a_screen(request, &reading.actions) {
        return guess(reading);
    }
    // A condition, one app alone or an exception that a card read past.
    // In "the microphone off but not the sound" the reader has looked at what stays.
    if reading.evidence == Evidence::Likely && !reading.actions.iter().any(opens) {
        let card = reading.card.map_or("", |card| card.id);
        let why = cover::cannot(request, reader::has_a_time(&reading));
        if why.is_some_and(|why| cover::is_read_past(&why, card) && !(cover::is_exception(&why) && reader::says_what_stays(request))) {
            return guess(reading);
        }
    }
    // The words say what is wrong, and the order was worked out from that.
    let evidence = if meant::less_orange(request).is_some() {
        reading.evidence.min(Evidence::Likely)
    } else {
        reading.evidence
    };
    Read::One(Reading { evidence, ..reading })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(line: &str) -> Action {
        Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        }
    }

    fn said(text: &str, action: &Action) -> String {
        match check(text, std::slice::from_ref(action)) {
            None => "ok".into(),
            Some(Action::Ask { question }) => question,
            Some(Action::Handoff { reason }) => reason,
            Some(other) => panic!("{other:?}"),
        }
    }

    fn all(action: &Action, wanted: &str, requests: &[&str]) {
        for text in requests {
            assert_eq!(said(text, action), wanted, "{text}");
        }
    }

    #[test]
    fn an_order_can_be_taken_back_in_the_same_line() {
        for yes in [
            "mute the sound, nah",
            "mute the sound, no",
            "mute the sound, actually no",
            "pause the music, no thanks",
            "turn on light mode oh no",
            "close this window, no no",
            "mute it actually no leave it",
            "shut down, actually no leave it on",
            "mute the sound, no wait, leave it on",
            "restart the computer... wait no, nothing",
            "lock it, no, dont",
            "open firefox, ah no, leave it",
            "shut down no wait dont im still talking to someone",
            "restart the computer. no forget it, i havent saved",
            "open the browser. oh no, never mind, I will do it later",
            "restart no dont im in the middle of something",
            "mute the sound no dont do it",
            "restart, ignore that",
            "turn off bluetooth, i was joking",
            "dim the screen, oh it's fine actually",
            "mute the sound, it's fine as it is",
            "pause the music, just kidding",
            "shut down the computer, no not yet, I still have to save my letter",
            "close everything, hang on not yet",
            "all windows close, hmm no, better not do it",
            "restart the computer... wait no, nothing",
            "the monitor turn off, no wait, i still read",
            "shut down the computer hmm no not yet",
            "close everything no stop dont do that",
            "shut down. no wait i need to save first",
            "open firefox. never mind",
            "hide the bar, cancel that",
            "go to workspace 3 - no",
            "search for cheap flights, nah",
            "set a timer for 10 min, actually forget it",
            "mute the sound no don't",
            "mute the sound no dont do it",
            "open firefox, actually don't",
            "airplane mode, joking",
            "mute the sound jk",
            "turn off bluetooth, i was joking",
            "turn off bluetooth, strike that",
            "turn off bluetooth never mind",
            "open obsidian, i changed my mind",
            "lock the screen, or rather not",
            "volume 30 or actually leave it",
            "mute the sound, stop",
            "dim the screen, oh it's fine actually",
            "lock the screen it's fine actually",
            "restart the computer, that was a joke",
        ] {
            assert!(is_taken_back(yes), "{yes}");
        }
        for no in [
            "no",
            "no thanks",
            "never mind",
            "mute the sound",
            "mute the sound, no, pause the music",
            "no gaps",
            "is the mic muted, no?",
            "search for hell no",
            "play never mind",
            "cancel the reminder",
            "open firefox please, thank you",
            "remind me in 5 minutes to say no",
            "is the wifi on, yes or no",
            "actually don't shut down, cancel it",
            "don't shut down after all, never mind",
            "volume 50 no wait dont, make it 30",
            "volume to 40, no, 50",
            "close this, no, the other one",
            "open the terminal no wait i want the files",
            "close firefox, forget it, open spotify instead",
            "don't close it, just minimize it",
            "mute it, don't pause it",
            "open firefox and leave it on the left",
            "close this window, it's fine, i saved",
            "remind me in 5 minutes to say no dont",
            "never mind the music, lock it",
            "oh never mind i was wrong",
            "is the update done or not yet",
            "should i restart or not",
            "bluetooth is connected or not",
            "don't",
            "please don't",
            "stop",
            "make it stop",
            "put my song into wait",
            "turn it up, it's fine if it's loud",
            "search for i changed my mind",
            "play just kidding",
            "tell me a joke",
            "remind me in 5 minutes to cancel",
            "turn off bluetooth, i don't need it",
            "stop the music, it's ok we are done",
            "turn the screen off if i don't",
            "i said don't",
            "tell me a joke",
        ] {
            assert!(!is_taken_back(no), "{no}");
        }
    }

    #[test]
    fn the_other_one_of_two_choices_is_named() {
        for (request, other) in [
            ("mute the sound or pause the music", "or pause the music"),
            ("turn it up or down", "or down"),
            ("volume 30 or 40", "or 40"),
            ("open firefox or spotify.", "or spotify"),
            ("mute the sound or just turn it down", "or just turn it down"),
        ] {
            assert_eq!(other_choice(request).as_deref(), Some(other), "{request}");
        }
        for request in [
            "open a browser or something",
            "no gaps or borders",
            "turn it down 5 or so",
            "is it on or off?",
            "search for cats or dogs",
            "remind me to eat or sleep",
            "don't mute or pause it",
            "mute the sound",
        ] {
            assert_eq!(other_choice(request), None, "{request}");
        }
        for (request, other) in [
            ("put the bar on the left and right", Some("and right")),
            ("move the bar to the bottom, right", Some("right")),
            ("brighter and darker", Some("and darker")),
            ("move the bar to the left and to the right please", Some("and to the right")),
            ("move the bar from the left to the right", None),
            ("put the bar on the right, right", None),
            ("put it at the top left", None),
        ] {
            assert_eq!(second_wish(request).as_deref(), other, "{request}");
        }
    }

    #[test]
    fn words_of_somebody_else_are_told() {
        for yes in [
            "she told me to mute the mic",
            "the button says lock the screen",
            "i was about to close this window",
            "my book is called shut down",
        ] {
            assert!(only_tells(yes), "{yes}");
        }
        for no in [
            "i said mute the sound",
            "i told you to lock the screen",
            "i want you to mute it",
            "open the app called play",
            "mute the sound",
        ] {
            assert!(!only_tells(no), "{no}");
        }
    }

    #[test]
    fn a_card_is_held_against_who_and_what_it_is_about() {
        let all = |request: &str| words(request);
        for (request, is) in [
            ("mute the mic in discord", true),
            ("turn off the microphone in zoom", true),
            ("mute my mic on discord", true),
            ("mute the mic, i'm in zoom", false),
            ("mute the mic, i'm on zoom", false),
            ("mute the mic for now", false),
        ] {
            assert_eq!(is_for_one_app(&all(request)), is, "{request}");
        }
        for (request, is) in [
            ("the door is open, close it", true),
            ("the kitchen window is open, close it", true),
            ("my brother is annoying, close it please", true),
            ("this window is annoying, close it", false),
            ("the damn popup is in the way, hide it", false),
            ("firefox is slow, close it", false),
            ("this is annoying, close it", false),
        ] {
            assert_eq!(is_about_no_window(&all(request)), is, "{request}");
        }
        for (request, is) in [
            ("move the window on the left to workspace 3", true),
            ("send the window on the right to the other screen", true),
            ("move this window to the left", false),
            ("go to the window on the left", false),
        ] {
            assert_eq!(moves_another(&all(request)), is, "{request}");
        }
        for (request, is) in [
            ("i just muted the mic", true),
            ("i have muted the mic", true),
            ("we muted the sound", true),
            ("i might close this window", true),
            ("i always mute the sound", true),
            ("i would like to mute the sound", false),
            ("i just want the sound off", false),
            ("i could use some music", false),
            ("i have to mute the sound", false),
        ] {
            assert_eq!(is_told(&all(request)), is, "{request}");
        }
        assert_eq!(span("mute the sound for a minute, please").as_deref(), Some("for a minute"));
        assert_eq!(span("no popups for the next 20 minutes").as_deref(), Some("for the next 20 minutes"));
        assert_eq!(span("search for a while loop"), Some("for a while".into()));
        assert_eq!(span("dark mode for the evening"), None);
    }

    #[test]
    fn the_look_of_one_screen_is_not_the_look_of_all() {
        let gaps = [Action::Cmd {
            argv: ["hyprland", "window", "gaps", "off"].map(String::from).to_vec(),
        }];
        for no in [
            "no gaps, but only on the external monitor",
            "turn off the gaps on this workspace only",
            "gaps off just for the tv",
        ] {
            assert_eq!(check(no, &gaps), Some(Action::Handoff { reason: ONE_SCREEN.into() }), "{no}");
        }
        for yes in ["turn off the gaps", "no gaps, i only have a small screen", "just turn off the gaps on my screen"] {
            assert_eq!(check(yes, &gaps), None, "{yes}");
        }
    }

    #[test]
    fn a_shutdown_has_to_be_asked_for() {
        let action = cmd("system shutdown");
        all(
            &action,
            "ok",
            &[
                "shut down",
                "shutdown",
                "shut it down",
                "shut the whole thing down",
                "power off",
                "power it off",
                "power down the machine",
                "poweroff",
                "turn off the computer",
                "turn my laptop off",
                "switch the pc off now",
                "please shut down, thanks",
                "mute and shut down",
                "don't forget to shut down",
                "Shut Down!",
                "shutdwn the laptop",
                "lock and then power off",
                "shut down my computer at once",
            ],
        );
        all(
            &action,
            TURN_OFF,
            &[
                "off",
                "turn off",
                "turn it off",
                "Turn that off.",
                "switch it off",
                "shut it off",
                "please turn this off",
                "turn my laptop screen off",
                "turn the lamp off",
            ],
        );
        all(&action, NO_COMMAND, &["my computer is slow", "sleep", "bye", "goodnight"]);
        all(
            &action,
            SAID_NOT_TO,
            &[
                "do not shut down",
                "don't turn off the computer",
                "don\u{2019}t shut down",
                "never let my laptop shut down",
                "cancel the shutdown",
                "stop the computer from shutting down",
            ],
        );
    }

    #[test]
    fn a_restart_and_a_logout_have_to_be_asked_for() {
        let action = cmd("system reboot");
        all(
            &action,
            "ok",
            &[
                "reboot",
                "restart",
                "restart the computer",
                "restart my machine now",
                "reboot this thing",
                "rebooting time",
                "restart it",
                "restart because of the update",
                "power cycle",
                "turn it off and on again",
                "please reboot",
                "restart omarchy",
                "restart the compter",
            ],
        );
        all(&action, NO_COMMAND, &["my computer is slow", "fix it"]);
        all(&action, RESTART, &["restart firefox", "restart the printer"]);
        all(
            &action,
            SAID_NOT_TO,
            &[
                "do not reboot",
                "don't restart",
                "stop rebooting",
                "update without rebooting",
                "never restart the computer automatically",
            ],
        );

        let action = cmd("system logout");
        all(
            &action,
            "ok",
            &[
                "log out",
                "logout",
                "log me out",
                "log me out of the session",
                "sign out",
                "log off",
                "end this session",
                "exit hyprland",
                "sign me out please",
            ],
        );
        all(&action, NO_COMMAND, &["save my current desktop as presentation mode", "change user"]);
        all(&action, SAID_NOT_TO, &["do not log out", "don't log me out"]);
    }

    #[test]
    fn closing_every_window_has_to_be_asked_for() {
        let action = cmd("hyprland window close all");
        all(
            &action,
            "ok",
            &[
                "close all windows",
                "close all my windows",
                "close everything",
                "kill all windows",
                "close every window",
                "close all the open apps",
                "quit all programs",
                "close them all",
                "close all",
                "shut all windows down",
            ],
        );
        all(
            &action,
            ALL_WINDOWS,
            &[
                "close this window",
                "close the window",
                "close windows",
                "close all other windows",
                "close all windows on this workspace",
                "close everything but firefox",
                "close all firefox windows",
                "close everything else",
                "close all the windows i dont need",
                "close every window that i haven't used since yesterday",
                "quit",
            ],
        );
        all(&action, SAID_NOT_TO, &["don't close this window", "please do not close the window"]);
        all(&action, SAID_NOT_TO, &["don't close all windows", "never close everything"]);
    }

    #[test]
    fn starting_a_program_at_login_is_not_the_way_to_stop_it() {
        let action = Action::Start { program: "spotify".into() };
        all(
            &action,
            AUTOSTART,
            &[
                "stop spotify from starting at login",
                "don't start spotify at login",
                "remove spotify from startup",
                "disable autostart for spotify",
                "turn off autostart for spotify",
                "spotify should no longer start at login",
                "take spotify out of autostart",
                "spotify keeps starting when i log in",
                "never launch spotify at boot",
            ],
        );
        all(
            &action,
            "ok",
            &[
                "start spotify at login",
                "autostart spotify",
                "launch spotify when i log in",
                "don't forget to start spotify at login",
                "stop the music and start spotify at login",
                "don't start slack at login, start spotify at login",
            ],
        );
    }

    #[test]
    fn a_widget_is_not_taken_off_the_bar_by_turning_the_thing_off() {
        all(
            &cmd("bluetooth power off"),
            OFF_THE_BAR,
            &[
                "remove bluetooth from the bar",
                "take bluetooth off my top bar",
                "get rid of the bluetooth icon in the bar",
                "hide bluetooth on the bar",
            ],
        );
        all(
            &cmd("bluetooth power off"),
            "ok",
            &["turn off bluetooth", "turn off bluetooth and move the bar", "bluetooth off"],
        );
        all(&cmd("toggle bar"), OFF_THE_BAR, &["hide the battery from the bar"]);
        all(
            &cmd("toggle bar"),
            "ok",
            &[
                "hide the bar",
                "turn off the bar",
                "take the bar off the screen",
                "hide the top bar on this monitor",
                "remove the bar",
            ],
        );
        all(&cmd("bar background none"), "ok", &["remove the background from the bar"]);
        let clock = Action::Set {
            key: "clock.seconds".into(),
            to: "off".into(),
        };
        all(&clock, "ok", &["remove the seconds from the bar", "hide the date in the bar"]);
        // The menu has an entry for this one.
        let percentage = |way: &str| cmd(&format!("menu summon appearance.top-bar.indicators.battery-percentage-{way}"));
        let requests = &[
            "hide the battery percentage in the bar",
            "remove the battery percentage from the bar",
            "remove battery percentage from the top bar",
            "don't show the battery percentage in the bar",
            "take the battery % off the bar",
        ];
        all(&percentage("off"), "ok", requests);
        all(&percentage("on"), OFF_THE_BAR, requests);
        all(&percentage("off"), OFF_THE_BAR, &["remove the battery from the bar", "hide the battery icon in the bar"]);
        all(&percentage("on"), "ok", &["show the battery percentage in the bar"]);
        all(&cmd("menu summon setup.input"), OFF_THE_BAR, requests);
        all(
            &percentage("off"),
            OFF_THE_BAR,
            &[
                "remove the volume percentage from the bar",
                "hide the battery icon but not the percentage in the bar",
                // The menu knows the battery of the computer and no other.
                "hide the mouse battery percentage in the bar",
                "hide the keyboard battery percentage in the bar",
                "remove the battery percentage of my headphones from the bar",
                "don't hide the battery percentage in the bar",
                "don't remove the battery percentage from the bar",
                "never remove the battery percentage from the bar",
                "stop hiding the battery percentage and don't take the battery % off the bar",
                "remove the battery from the bar at 20%",
            ],
        );
    }

    #[test]
    fn a_setup_cannot_be_saved() {
        all(
            &cmd("theme set kanagawa"),
            SAVE_AS,
            &["save this look as work", "save my current setup", "please save this as home", "remember this layout"],
        );
        all(&cmd("capture screenshot"), "ok", &["save this screen as a picture"]);
        all(
            &cmd("reminder 10 call mom"),
            "ok",
            &["remember to call mom in 10 minutes", "remember my session in 10 minutes"],
        );
        all(
            &cmd("powerprofiles set battery power-saver"),
            "ok",
            &["save battery", "save my battery", "save as much power as possible"],
        );
    }

    #[test]
    fn on_and_off_alone_are_a_question_whatever_the_model_made_of_them() {
        all(&cmd("bluetooth power off"), TURN_OFF, &["off", "turn it off", "okay turn it off now"]);
        all(&cmd("toggle nightlight"), TURN_ON, &["on", "turn it on", "turn that back on"]);
        all(&cmd("toggle nightlight"), "ok", &["night light on", "turn on the night light", "warm"]);
    }

    /// What the cards made of a request and what is left of it here.
    fn by_cards(request: &str) -> String {
        let kit = crate::cards::tests::Kit::new();
        match held(request, crate::reader::read(request, &kit.here())) {
            Read::No => "no".into(),
            Read::Out(why) => why,
            Read::One(reading) => {
                let guess = if reading.evidence == Evidence::Guess { "? " } else { "" };
                format!("{guess}{}", reading.title.replace('\n', " + "))
            }
            other => format!("{other:?}"),
        }
    }

    fn come_to(wanted: &[(&str, &str)]) {
        for (request, wanted) in wanted {
            assert_eq!(by_cards(request), *wanted, "{request}");
        }
    }

    #[test]
    fn what_is_on_this_computer_is_not_searched_on_the_web() {
        come_to(&[
            ("find out which process is using port 3000", FIND_OUT),
            ("find out what is using port 8080", FIND_OUT),
            ("find out which program is using the camera", FIND_OUT),
            ("search for what is eating my cpu", FIND_OUT),
            ("search for my passport scan", "Open the file manager to look for my passport scan"),
            ("search this page for the word budget", OWN_THINGS),
            ("search in this tab for price", OWN_THINGS),
            ("search for the invoice from march", "Open the file manager to look for the invoice from march"),
            // The desktop knows these.
            ("find out my ip address", "no"),
            ("find out how much space is left", "no"),
            ("find out why the wifi is slow", "no"),
            ("look up which version of omarchy i have", "no"),
            // And these are for the web.
            ("find out how tall the eiffel tower is", "? Search the web for how tall the eiffel tower is"),
            ("find out how long an iphone battery lasts", "? Search the web for how long an iphone battery lasts"),
            ("find out which app is best for notes", "? Search the web for which app is best for notes"),
            ("search for my chemical romance", "Search the web for my chemical romance"),
            ("google what is using port 3000", "Search the web for what is using port 3000"),
            ("search the web for my passport", "Search the web for my passport"),
            ("search for wifi routers", "Search the web for wifi routers"),
            ("look up the opening hours of the library", "Search the web for the opening hours of the library"),
            ("find me a banana bread recipe", "Search the web for a banana bread recipe"),
            ("find a good podcast about history", "Search the web for a good podcast about history"),
            ("search for songs that make me cry", "? Search the web for songs that make me cry"),
            // Nobody named the web here.
            ("find out when the next full moon is", "? Search the web for when the next full moon is"),
            ("find the button to print", cover::INSIDE),
            ("find out what is making that noise", "? Search the web for what is making that noise"),
            ("find out how i can renew my passport", "? Search the web for how i can renew my passport"),
            ("find out who keeps mailing me", FIND_OUT),
            ("find out when my passport runs out", FIND_OUT),
            ("look up how many hours i worked last week", FIND_OUT),
            ("find out which of my friends is online", "no"),
            ("find the file worksheet_past_tense", OWN_THINGS),
            ("find budget_2026_final.xlsx", "Open the file manager to look for budget_2026_final.xlsx"),
            ("find the tab with the train times", cover::INSIDE),
            (
                "find the video we made at the birthday",
                "Open the file manager to look for the video we made at the birthday",
            ),
            ("look up the phone number of my mother", OWN_THINGS),
            ("look for an email from tax office", OWN_THINGS),
            ("look for the folder holiday 2024", OWN_THINGS),
            ("search for invoice 2291", OWN_THINGS),
            ("search the page for refund", OWN_THINGS),
            ("look up marias number", "? Search the web for marias number"),
            ("look up the lyrics of that song", web::SHOWN),
            ("google the error on my screen", web::SHOWN),
            ("look up that actor", web::SHOWN),
            ("search for my airpods", web::HOUSE),
            ("find the charger", web::HOUSE),
            ("search for a letter of complaint", "Search the web for a letter of complaint"),
            ("search for the file manager of omarchy", "Search the web for the file manager of omarchy"),
            ("look up the phone number of the town hall", "Search the web for the phone number of the town hall"),
            ("find out why the fan is so loud", FIND_OUT),
            ("where do i find the degree sign", LETTERS),
            ("i need an é, where do i find special characters", LETTERS),
        ]);
    }

    #[test]
    fn a_screen_that_looks_wrong_is_no_full_screen() {
        for yes in [
            "the screen is all orange, put it back to normal",
            "turn the orange thing off",
            "everything went yellow, fix that please",
        ] {
            assert_eq!(in_full(yes).as_deref(), Some("turn the night light off"), "{yes}");
        }
        come_to(&[
            ("my screen is black and white, make it normal", NOT_SURE),
            ("it all looks washed out, make it normal", NOT_SURE),
        ]);
        for no in ["use the orange theme", "make the borders orange", "turn the orange light on", "i don't want an orange bar"] {
            assert_eq!(in_full(no), None, "{no}");
        }
    }

    #[test]
    fn one_thing_set_twice_is_a_guess() {
        let volume = |to: &str| Action::Set {
            key: "audio.volume".into(),
            to: to.into(),
        };
        assert!(sets_it_twice(&[volume("30%"), volume("50%")]));
        assert!(!sets_it_twice(&[volume("30%"), cmd("system lock")]));
        let both = [cmd("toggle bar hidden"), cmd("capture screenshot")];
        assert!(hides_for_a_picture(&words("take a screenshot without the bar"), &both));
        assert!(!hides_for_a_picture(&words("hide the bar and take a screenshot"), &both));
    }

    #[test]
    fn a_plan_names_what_it_leaves_out() {
        let music = |request: &str| left_by(request, Some("media.play"), "");
        for (request, left) in [
            ("put the music on that i played last friday in the van", Some("that i played last friday in the van")),
            ("play the song my daughter likes", Some("my daughter likes")),
            ("play the music from my wedding.", Some("from my wedding")),
            ("play the radio", Some("the radio")),
            ("play some music", None),
            ("play the music that was on before", None),
            ("play what i was listening to", None),
            ("put the music on, i am bored", None),
            ("play the song from the start", None),
        ] {
            assert_eq!(music(request).as_deref(), left, "{request}");
        }
        let reminds = |request: &str| left_by(request, None, "omarchy reminder 60 pills");
        assert_eq!(
            reminds("remind me at 6 and again at 7 to take the pills").as_deref(),
            Some("and again at 7 to take the pills")
        );
        assert_eq!(reminds("remind me at 6 to eat and drink"), None);
        let two = [cmd("reminder 648"), cmd("reminder 10 call")];
        assert!(reminds_again("remind me at 9 and then again at 10 to call", &two));
        assert!(!reminds_again("remind me at 3 to call mum and at 5 to eat", &two));
        let detail = "omarchy reminder 300 call mum\nomarchy reminder 420 eat";
        assert_eq!(left_by("remind me at 3 to call mum and at 5 to eat", None, detail), None);
        for (request, left) in [
            ("remind me at 8 and 20 to take my pill", Some("one of 8 and 20")),
            ("remind me in 569 minutes and 21 to take the drops", Some("and 21")),
            ("remind me in 5 minutes and 30 seconds to eat", None),
            ("remind me in 1 hour and 30 minutes to eat", None),
            ("remind me at 5 and 2 people come", None),
        ] {
            assert_eq!(left_by(request, None, "omarchy reminder 530 x").as_deref(), left, "{request}");
        }
        assert_eq!(music("put my playlist on").as_deref(), Some("my playlist"));
        let web = "omarchy-launch-browser https://www.google.com/search?q=x";
        let search = |request: &str| left_by(request, Some("open.search"), web);
        for (request, left) in [
            ("search the library catalogue for dune", Some("library catalogue itself")),
            ("search Bibsys for hand hygiene", Some("Bibsys itself")),
            ("search wikipedia for the battle of hastings", None),
            ("search stack overflow for borrow checker error", None),
            ("search the web for cheap flights", None),
            ("search for a letter of complaint for a shop", None),
        ] {
            assert_eq!(search(request).as_deref(), left, "{request}");
        }
        // The plan goes to the site itself.
        let scholar = "omarchy-launch-browser https://scholar.google.com/scholar?q=x";
        assert_eq!(left_by("search google scholar for proportionality test", Some("open.search"), scholar), None);
        let panel = "omarchy shell shell toggle omarchy.clock";
        assert_eq!(left_by("put calendar and mail side by side", None, panel).as_deref(), Some("side by side"));
        assert_eq!(left_by("put calendar and mail side by side", None, "omarchy launch browser"), None);
    }

    #[test]
    fn email_is_also_a_thing_with_a_side() {
        come_to(&[
            ("email on the left and calendar on the right please", "Open Gmail + Open Google Calendar"),
            ("email and calendar side by side", "Open Gmail + Open Google Calendar"),
            ("download the new firefox", "no"),
        ]);
    }

    #[test]
    fn a_place_to_search_is_no_part_of_the_search() {
        come_to(&[
            ("search in google cheap flights to lisbon", "Search the web for cheap flights to lisbon"),
            ("search in youtube how to cook feijoada", "Search YouTube for how to cook feijoada"),
            ("search on youtube guitar lessons", "Search YouTube for guitar lessons"),
            ("find in google how tall is the eiffel tower", "Search the web for how tall is the eiffel tower"),
            ("search in the web for cheap hotels", "Search the web for cheap hotels"),
            ("find lofi beats in youtube", "Search YouTube for lofi beats"),
            ("look in wikipedia for the roman empire", "Search the web for the roman empire on wikipedia"),
            ("search in reddit best budget laptop", "Search the web for best budget laptop on reddit"),
            ("look for running shoes in amazon", "Search the web for running shoes in amazon"),
            // A place of another kind stays.
            ("search for jobs in lisbon", "Search the web for jobs in lisbon"),
            ("search for restaurants on the beach", "Search the web for restaurants on the beach"),
        ]);
    }

    #[test]
    fn a_question_is_no_order_to_open_or_change_something() {
        come_to(&[
            ("why is my fan so loud", "Show what is running"),
            ("what makes my fan so loud", "Show what is running"),
            ("show what is running", "Show what is running"),
            ("read me my new emails", READ_OUT),
            ("please read my emails to me", READ_OUT),
            ("open my emails", "Open Gmail"),
        ]);
    }

    #[test]
    fn a_part_that_looks_forbidden_is_not_left_out() {
        come_to(&[
            ("volume at 30, next song and dont disturb", "Set the volume to 30% + Next song + Turn do not disturb on"),
            ("mute, lock and don't disturb", "Mute the sound + Turn do not disturb on + Lock the screen"),
            ("no disturb please", "Turn do not disturb on"),
            ("dont disturb me", "Turn do not disturb on"),
            ("next song and dont mute", "Next song"),
        ]);
    }

    #[test]
    fn back_to_the_previous_workspace_is_the_one_from_before() {
        let kit = crate::cards::tests::Kit::new();
        for (request, card) in [
            ("jump back to the previous workspace", "ws.last"),
            ("go back to the previous desktop", "ws.last"),
            ("return to the previous workspace", "ws.last"),
            ("back to my previous workspace", "ws.last"),
            ("go to the previous workspace", "ws.prev"),
            ("previous workspace", "ws.prev"),
            ("the workspace before this one", "ws.prev"),
            ("go back one workspace", "ws.prev"),
        ] {
            let Read::One(reading) = crate::reader::read(request, &kit.here()) else {
                panic!("{request}")
            };
            assert_eq!(reading.card.map(|card| card.id), Some(card), "{request}");
        }
    }

    #[test]
    fn a_change_for_every_screen_is_a_guess_for_one() {
        for (request, line, misses) in [
            ("hide the dock on the other monitor", "dock visibility hidden", true),
            ("night light on the left screen", "toggle nightlight on", true),
            ("hide the dock", "dock visibility hidden", false),
            ("hide the dock on my screen", "dock visibility hidden", false),
            ("turn off the picture on the laptop screen", "hyprland monitor internal off", false),
        ] {
            assert_eq!(misses_a_screen(request, &[cmd(line)]), misses, "{request}");
        }
    }
}

//! makase: type what you want changed on an Omarchy desktop, and it changes.
//!
//! The text box in `plugin/ui/Makase.qml` runs this binary and reads one JSON
//! event per line from stdout.

mod about;
mod action;
mod alike;
mod answer;
mod apply;
mod apps;
mod asks;
mod bind;
mod cache;
mod cards;
mod catalog;
mod clock;
mod courtesy;
mod cover;
mod days;
mod deed;
mod desk;
// Only the model is given guesses.
#[cfg(any(feature = "llama", test))]
mod draft;
mod enter;
mod facts;
mod fast;
mod files;
mod find;
mod fit;
mod follow;
mod gist;
mod grammar;
mod guard;
mod hints;
mod hypr;
mod journal;
mod level;
mod lists;
mod look;
mod lua;
mod media;
mod menu;
mod misses;
mod model;
mod monitors;
mod notices;
mod opening;
mod outside;
mod pair;
mod phrase;
mod pick;
mod plan;
mod policy;
mod prompt;
mod reader;
mod remind;
mod renames;
mod request;
mod routes;
mod rows;
mod screen;
mod session;
mod settings;
mod setup;
mod sift;
mod slash;
mod slot;
mod state;
mod sums;
mod switch;
mod system;
mod talk;
mod talkback;
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
mod threads;
mod timers;
mod told;
mod turn;
mod typing;
mod units;
mod values;
mod window;
mod wire;
mod wish;

use action::Action;
use answer::{understand, By, Doubt, Failed};
use cards::{Basis, Effect, Enter, Evidence, Here, How, Leaves, Owner, Read, Reading, Way};
use catalog::Catalog;
use grammar::{Lists, StaticGrammar};
use hints::Hints;
use lists::Sources;
use model::Model;
use plan::Outcome;
use policy::Tier;
use serde_json::json;
use setup::ModelState;
use state::{Asked, Desktop};
use std::io::IsTerminal;
use std::time::Instant;
use system::{words, NoDesktop, Paths, RealSystem, System};

const USAGE: &str = "\
makase ask <request>          Plan a change from plain English. With no request,
                              reads one line piped to standard input
makase propose <action-json>  Plan a change from an action, skipping the model
makase apply <plan-id>        Carry out a plan
makase undo                   Reverse the last change
makase setup                  Download the model and bind a key to open the box
                              Options: --key \"SUPER + Y\", --replace, --no-key, --model-only
makase setup --remove         Take out the key, the model and the undo history
makase updates                Say whether a newer Makase is out. Also: check, on, off
makase misses                 Show the list of failed requests. It is off until you
                              turn it on. Also: on, off, clear
makase doctor                 Check this machine
makase --version";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let sys = RealSystem;
    let command = args.first().map(String::as_str);
    // The text box sends the request on standard input, where the process
    // list does not show it to other users. A terminal can pass it as words.
    let asked = match command {
        Some("ask") if args.len() > 1 => Some(prompt::request(&args[1..].join(" "))),
        Some("ask") if !std::io::stdin().is_terminal() => Some(prompt::request(&read_line())),
        _ => None,
    };
    let undoing = command == Some("undo") && args.len() == 1 || asked.as_deref().is_some_and(is_undo_request);
    if undoing || matches!(command, Some("apply" | "keep")) {
        finish_what_started();
        // Someone at a terminal reads how it went there.
        if let Ok(paths) = Paths::from_env() {
            if !std::io::stdout().is_terminal() {
                told::begin(&paths);
            }
        }
    }
    let result = match command {
        Some(_) if undoing => undo(&sys),
        Some("ask") if asked.is_some() => ask(&asked.unwrap_or_default(), &sys),
        Some("propose") if args.len() > 1 => propose_json(&args[1], &sys),
        Some("apply") if args.len() == 2 => apply_plan(&args[1], false, &sys),
        // What the box sends when Enter came before the plan did.
        Some("apply") if args.len() == 3 && args[2] == "--unread" => apply_plan(&args[1], true, &sys),
        // What the box sends when a change that goes back by itself may stay.
        Some("keep") if args.len() == 2 => keep(&args[1], &sys),
        Some("setup") => setup::run(&args[1..], &sys, || {
            if let Ok(paths) = Paths::from_env() {
                timers::set_far_again(&sys, &paths);
            }
            let _ = prime(&sys);
        }),
        Some("updates") if args.len() <= 2 => setup::updates(args.get(1).map(String::as_str), &sys),
        Some("doctor") => std::process::exit(doctor(&sys)),
        // Not in the usage text. The text box runs this as it opens and
        // sends each request to it.
        Some("session") => session::run(&args[1..], &sys),
        // What the box of 0.3.2 and earlier ran as it opened. An update
        // swaps the binary under a box that is still loaded.
        Some("warm") if args.len() == 1 => warm(&sys),
        // Nor are these. They are for training and measuring the model.
        Some("eval") if args.len() == 2 => eval(&args[1]),
        Some("pick") if args.len() == 2 => pick::run(&args[1]),
        // A row the box shows under something Makase does not do.
        Some("open") if args.len() == 2 => open(&args[1], &sys),
        Some("policy") => {
            println!("{}", serde_json::to_string_pretty(&policy::export()).unwrap_or_default());
            return;
        }
        Some("check") if args.len() == 2 => check(&args[1]),
        Some("accepts") if args.len() == 2 => accepts(&args[1]),
        Some("words") if args.len() == 2 => reader::words(&args[1], &sys),
        Some("cards") if args.len() == 1 => {
            cards::list();
            return;
        }
        // What a change leaves running until the box is gone.
        // What a timer asks before it shuts the computer down.
        Some("ends") if args.len() == 2 => timers::ends(&args[1]),
        Some("focus-new") => apps::focus_new(&args[1..], &sys),
        Some("focus-screen") => window::focus_screen(&args[1..], &sys),
        // How the last change ended, for a box that the change took away.
        Some("told") => Paths::from_env().and_then(|paths| told::run(&args[1..], &paths)).map(|news| {
            if let Some(event) = news {
                tell(event);
            }
        }),
        Some("misses") => Paths::from_env().and_then(|paths| misses::run(&args[1..], &paths)).map(|said| println!("{said}")),
        Some("--version" | "-V") => {
            println!("makase {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };
    if let Err(message) = result {
        // The text box reads JSON lines. A person at a terminal gets plain words.
        if std::io::stdout().is_terminal() {
            eprintln!("makase: {message}");
        } else {
            tell(json!({ "event": "error", "message": message }));
        }
        std::process::exit(1);
    }
}

/// The plan for "set the resolution to 1080p" opens the panel of the screen and
/// no more, and "make this half the width" takes one step. "Mute the sound for a
/// minute" does not end by itself. So each says what is not in it.
fn left_to_do(request: &str, mut event: serde_json::Value, sys: &dyn System) -> serde_json::Value {
    if event["event"] == "proposal" && event["unsure"] == false {
        let other = || guard::second_wish(request).filter(|_| event["card"].is_string()).map(Doubt::Left);
        // Where one is set, all of them is that one.
        let is_all = || event["card"] == "reminders.clear" && timers::is_one_set(sys);
        // The plan says by itself that a site is not searched.
        let told = event["about"].as_str().is_some_and(|about| about.starts_with("This searches the web"));
        let by_card = guard::left_by(request, event["card"].as_str(), event["detail"].as_str().unwrap_or(""))
            .filter(|_| !told)
            .map(Doubt::Left);
        if let Some(left) = by_card.or_else(|| leaves_out(request, event["card"].as_str()).filter(|_| !is_all())).or_else(other) {
            left.write(&mut event);
        } else if guard::wants_to_wake(request) && !event["summary"].as_str().is_some_and(|plan| plan.contains("Wake you up")) {
            // `wake.at` rings. Any other reminder is a note that may wake nobody.
            Doubt::Guess.write(&mut event);
        }
    }
    let words: Vec<&str> = request.split_whitespace().collect();
    let is_left = |word: &&str| match event["card"].as_str() {
        Some("panel.screen") => word.starts_with(|c: char| c.is_ascii_digit()),
        Some("window.narrower" | "window.wider" | "window.smaller" | "window.bigger") => ["half", "double", "twice", "third", "quarter"].contains(&word.to_lowercase().as_str()),
        _ => false,
    };
    if let (Some("proposal"), Some(left)) = (event["event"].as_str(), words.iter().position(is_left)) {
        let has_to = left > 0 && words[left - 1].eq_ignore_ascii_case("to");
        Doubt::Left(words[left - usize::from(has_to)..].join(" ")).write(&mut event);
    }
    // "Get rid of steam" may be for good.
    if let (true, Some(closed)) = (
        request.to_lowercase().starts_with("get rid of "),
        event["text"].as_str().and_then(|text| text.strip_suffix(" is not open.")),
    ) {
        event["text"] = format!("{closed} is not open. To take it off this computer, type: uninstall {closed}").into();
    }
    // "Open word" opens another program, and the user reads that first.
    if event["event"] == "proposal" && event["unsure"] == false && event["about"].is_null() {
        if let Some(about) = apps::stands_in(request, event["detail"].as_str().unwrap_or("")) {
            event["about"] = about.into();
            event["once"] = false.into();
        }
    }
    event
}

/// What a card leaves out that turns something on or off for a while, or changes
/// everything where one place was named. A card of its own for a while, such as
/// `quiet.stays`, may also have read "until i'm done".
fn leaves_out(request: &str, card: Option<&str>) -> Option<Doubt> {
    // A card with a timer ends by itself, and it read the time.
    let card = cards::find(card?).filter(|card| !matches!(card.how, How::Do(Owner::Timer)))?;
    let stays = ["quiet.stays", "awake.stays", "night.usual"].contains(&card.id);
    let ends = matches!(card.effect, Effect::Back | Effect::Cuts) || ["media.pause", "lock", "sleep", "screen.off"].contains(&card.id);
    let place = ["ws.", "focus.", "open.", "window.", "app."].iter().any(|of| card.id.starts_with(of));
    let all_at_once = ["text.bigger", "text.smaller", "glass.on", "glass.off"].contains(&card.id);
    let left = if card.id == "media.ahead" {
        guard::skipped_part(request)
    } else if ["open.site", "open.address"].contains(&card.id) {
        // The browser decides whether it opens a tab or a window.
        let in_a_window = ["in a new window", "in a separate window", "in its own window", "in another window"];
        let left = in_a_window.iter().find(|place| request.to_lowercase().contains(*place));
        // "How's the weather" asks, and a page that opens is no answer yet.
        let asks = ["how", "hows", "how's", "what", "whats", "what's", "will", "is", "when", "who", "why", "does"];
        let first = request.split_whitespace().next().unwrap_or("").to_lowercase();
        let asks = asks.contains(&first.as_str()).then_some(Doubt::Guess);
        return left.map(|place| Doubt::Left((*place).into())).or(asks);
    } else if card.id.starts_with("theme.") {
        // "Do we have a pink theme" asks whether there is one.
        let asks = ["do we have", "do i have", "have we got", "is there", "are there"];
        let small = request.to_lowercase();
        return asks.iter().any(|start| small.starts_with(start)).then_some(Doubt::Guess);
    } else if card.id == "reminders.clear" {
        // The plan is for every one of them.
        return guard::clears_more(request).then(|| Doubt::Left("only that one".into()));
    } else if all_at_once {
        guard::place_of_all(request)
    } else {
        guard::span(request).filter(|_| stays || ends && !place || card.id == "window.glass")
    };
    left.map(Doubt::Left).or(stays.then_some(Doubt::Guess))
}

/// The event for a request that needs no model, or `None` when the model
/// should read it. See `slash`, `fast` and `reader`. A plan is built and saved
/// as for any other request.
fn shortcut(request: &str, here: &Here) -> Result<Option<serde_json::Value>, String> {
    match by_words(request, here)? {
        None => Ok(by_card(read_cards(request, here), here)?.map(|event| left_to_do(request, event, here.sys))),
        event => Ok(event),
    }
}

/// "Turn the wifi off for 10 minutes" as the cards read the rest of it. Only for
/// what `leaves_out` then says something about.
fn without_time(request: &str, here: &Here) -> Read {
    let Some(span) = guard::span(request) else { return Read::No };
    let rest = request.replacen(&span, "", 1);
    match read_cards(rest.trim(), here) {
        Read::One(reading) if reading.evidence != Evidence::Guess && leaves_out(request, reading.card.map(|card| card.id)).is_some() => Read::One(reading),
        _ => Read::No,
    }
}

/// "Zoom call in 5 minutes, open Zoom" as the cards read what is behind the comma.
fn without_reason(request: &str, here: &Here) -> Read {
    match cover::without_what_is_soon(request).map(|rest| reader::read(rest, here)) {
        Some(Read::One(reading)) if reading.evidence > Evidence::Guess => Read::One(cards::Reading {
            evidence: Evidence::Likely,
            ..reading
        }),
        _ => Read::No,
    }
}

/// What the cards make of a request. Nothing with `MAKASE_FAST=off`, and
/// nothing of a slash command.
fn read_cards(request: &str, here: &Here) -> Read {
    match read_by_rule(request, here) {
        // No card has a phrase for it. A question may still name what one tells.
        Read::No if fast::enabled() && !slash::is(request) => state::fact_asked(request).map_or(Read::No, |way| reader::read(&way, here)),
        read => read,
    }
}

fn read_by_rule(request: &str, here: &Here) -> Read {
    if !fast::enabled() || slash::is(request) {
        return Read::No;
    }
    if let Some(why) = cover::elsewhere(request)
        .or_else(|| cover::partly_elsewhere(request))
        .or_else(|| cover::comes_after(request).map(String::from))
    {
        return Read::Out(why);
    }
    if timers::stays(request) {
        return Read::Out(guard::SAID_NOT_TO.into());
    }
    let stays = cover::stays(request);
    if stays == Some(cover::Stays::Surely) {
        return Read::Out(cover::AS_IT_IS.into());
    }
    // No order, and the model would turn the computer off.
    if timers::names_the_shutdown(request) == Some(timers::Names::Shutdown) {
        let told = cards::find("power.when").map(|card| cards::act(card, Vec::new(), Evidence::Likely, here));
        return told.map_or(Read::No, |told| told.map_or_else(Read::Out, Read::One));
    }
    if let Some(read) = timers::set_to(request, here) {
        return read;
    }
    // The numbers of a little story would be taken for the minutes of a timer.
    if let Some(way) = asks::counted(request) {
        if let read @ Read::One(_) = reader::read(&way, here) {
            return read;
        }
    }
    // "The night light, is it on" was taken for the order to turn it on.
    if asks::of_a_thing(request).is_some() {
        return asked_otherwise(request, here);
    }
    let in_full = guard::in_full(request).map(|full| reader::read(&full, here));
    // "Remove the yellow" has its answer when the night light is off already.
    let fits = |read: &Read| matches!(read, Read::One(_)) || matches!(read, Read::Out(why) if why.ends_with("already."));
    let read = in_full.filter(fits).unwrap_or_else(|| reader::read(request, here));
    // "Find out my IP address" is no search when a card has the answer.
    if matches!(&read, Read::One(reading) if reading.card.is_some_and(|card| card.id == "open.search")) {
        // "Find the recipe I saved on Sunday" asks for no day.
        let is_a_day = |told: &Read| matches!(told, Read::One(reading) if reading.card.is_some_and(|card| card.id == "ask.day"));
        let finds_out = request.to_lowercase().contains("find out");
        if let Some(told) = answer::told_by(guard::order(&request.to_lowercase()), here).filter(|told| finds_out || !is_a_day(told)) {
            return told;
        }
    }
    // "How long do the eggs have" and "which speakers is it playing on" get an answer
    // from `state`, and no window to look it up in.
    let asks = || {
        let first = request.split_whitespace().next().unwrap_or("").to_lowercase();
        ["how", "what", "what's", "whats", "which", "where"].contains(&first.as_str())
    };
    let is_told = |card: &cards::Card| ["reminders.show", "panel.sound"].contains(&card.id);
    let read = match read {
        Read::One(reading) if reading.evidence != Evidence::Whole && reading.card.is_some_and(is_told) && asks() => Read::No,
        read => read,
    };
    let read = match guard::held(request, read) {
        Read::No => remind::read(request, here),
        // "My class starts in ten minutes, warn me then" is a guess of the reader.
        Read::One(reading) if reading.evidence == Evidence::Guess && reading.actions.iter().all(request::is_reminder) => match remind::read(request, here) {
            read @ Read::One(_) => read,
            _ => Read::One(reading),
        },
        read => read,
    };
    let read = match read {
        Read::No => match reader::a_timer(request) {
            // "Call it a day" and "message Sam in 20 minutes" have a length in them too.
            Some(_) if cover::cannot(request, true).is_some() => Read::No,
            Some(reading) => Read::One(reading),
            // The model takes what is left for a new one.
            None if guard::is_about_one_reminder(request) => Read::Out(guard::ONE_REMINDER.into()),
            None => Read::No,
        },
        read => read,
    };
    let read = match read {
        Read::No => match without_time(request, here) {
            Read::No => without_reason(request, here),
            read => read,
        },
        // "Close the tabs I read" guesses at the window, "mute the tab" at all of the
        // sound, and "mute it as soon as the lecture starts" at now. A guess with any other
        // sentence keeps its plan and its warning.
        Read::One(reading) => {
            let is_guess = reading.evidence == Evidence::Guess;
            match cover::cannot(request, false) {
                Some(why) if cover::outweighs(&why, reading.card.map_or("", |card| card.id), is_guess) => Read::Out(why),
                _ => Read::One(reading),
            }
        }
        read => read,
    };
    // "Skip the ad" reads like an order for this desktop and may be none. A plan for the
    // text says itself that the change is everywhere.
    // The TV in "put this on the TV" is a screen of this computer.
    let says_so = |reading: &Reading| reading.card.is_some_and(|card| card.id.ends_with("_all") || card.things.contains(&"monitor"));
    let read = match read {
        Read::One(reading) if cover::may_be_elsewhere(request) && !says_so(&reading) => Read::One(Reading {
            evidence: Evidence::Guess,
            ..reading
        }),
        read => read,
    };
    // "If nobody calls remind me in 30 minutes" has the condition in its text.
    if let Read::One(reading) = &read {
        if let Some(why) = cover::no_new_reminder(request, &reading.actions) {
            return Read::Out(why.into());
        }
    }
    match read {
        // "Set an alarm for 515" is not one in 515 minutes.
        Read::One(reading) if cover::has_a_stray(request, &reading.actions) && !remind::fits_whole(request, &reading.actions) => Read::One(Reading {
            evidence: Evidence::Guess,
            ..reading
        }),
        // No card keeps it the way it is, and the model would change it.
        Read::One(reading) if stays.is_some() && reading.evidence == Evidence::Guess => Read::Out(cover::AS_IT_IS.into()),
        Read::No if stays.is_some() => Read::Out(cover::AS_IT_IS.into()),
        Read::No => asked_otherwise(request, here),
        read => timers::told_which(read, here),
    }
}

/// The answer of a card to the same question in other words. See `asks`. Only what
/// tells something or shows it counts, and not on the first Enter.
fn asked_otherwise(request: &str, here: &Here) -> Read {
    let shows = |reading: &Reading| {
        reading
            .card
            .is_some_and(|card| matches!(card.how, How::Tell(_)) || ["open.activity", "open.folder", "open.shot", "panel.clipboard"].contains(&card.id))
    };
    let read = asks::otherwise(request)
        .iter()
        .map(|way| reader::read(way, here))
        .find(|read| matches!(read, Read::One(reading) if shows(reading)));
    match read {
        Some(Read::One(reading)) => Read::One(Reading {
            evidence: reading.evidence.min(Evidence::Likely),
            ..reading
        }),
        _ => Read::No,
    }
}

/// The event for a slash command, a theme color, a notification or a name.
fn by_words(request: &str, here: &Here) -> Result<Option<serde_json::Value>, String> {
    let &Here { lists, catalog, sys, paths, .. } = here;
    if slash::is(request) {
        let current = || std::fs::read_to_string(paths.omarchy_state.join("current/theme.name")).ok();
        let summary = || settings::theme_color_summary(paths);
        let colors: Option<&dyn Fn() -> String> = if catalog.sets_theme_colors() { Some(&summary) } else { None };
        return match slash::reply(request, lists, &current, colors) {
            // A listing goes to the box the way a question does: words to read, and nothing to apply.
            Some(slash::Reply::Text(text)) => Ok(Some(json!({ "event": "question", "text": text }))),
            Some(slash::Reply::Actions(actions)) => outcome(&actions, &Basis::WHOLE, catalog, sys).map(Some),
            None => Ok(None),
        };
    }
    if guard::is_taken_back(request) {
        return Ok(Some(answer::answer(guard::SAID_NOT_TO)));
    }
    // Theme colors in plain words, on an Omarchy with a command that sets
    // one. The model was never taught them, so they are read here.
    if catalog.sets_theme_colors() {
        if let Some((key, to)) = settings::parse_theme_color_request(request, &lists.themes) {
            return outcome(&[Action::Set { key: key.into(), to }], &Basis::WHOLE, catalog, sys).map(Some);
        }
    }
    if let Some(text) = follow::back(request) {
        return Ok(Some(answer::answer(text)));
    }
    // "What did the last notification say" has an answer, and a listing is none.
    let is_told = |read: &Read| matches!(read, Read::One(reading) if reading.card.is_some_and(|card| matches!(card.how, How::Tell(_))));
    if let Some(actions) = notices::whole(request).filter(|_| !is_told(&read_cards(request, here))) {
        let actions = notices::settled(request, actions, sys);
        return planned(&actions, &Basis::WHOLE, catalog, sys).map(Some);
    }
    if let Some(actions) = fast::for_machine(request, lists, &|prefix| catalog.supports(prefix)) {
        return outcome(&actions, &Basis::WHOLE, catalog, sys).map(Some);
    }
    Ok(None)
}

/// The event for what the cards made of a request.
fn by_card(read: Read, here: &Here) -> Result<Option<serde_json::Value>, String> {
    from_card(&read, false, here)
}

/// The same. `picked` is true for a row that the user took.
fn from_card(read: &Read, picked: bool, here: &Here) -> Result<Option<serde_json::Value>, String> {
    let rows = |event: &mut serde_json::Value| {
        let rows = rows_for(read, here);
        if event["event"] == "question" && !rows.is_empty() {
            event["rows"] = json!(rows);
        }
    };
    Ok(Some(match read {
        Read::No => return Ok(None),
        Read::One(reading) => match reading.card {
            Some(card) if matches!(card.how, How::Tell(_)) => {
                let with: Vec<String> = reading.values.iter().map(|value| value.id.clone()).collect();
                let told = deed::tell(&deed::Deed { card, with: &with, on: None }, here.sys, here.paths)?;
                let mut event = answer::answer(&told.text);
                if told.secret {
                    event["secret"] = true.into();
                }
                event
            }
            _ => {
                let basis = Basis { picked, ..reading.basis() };
                let mut event = planned(&reading.actions, &basis, here.catalog, here.sys)?;
                // A row that somebody took is no guess any more.
                if reading.evidence == Evidence::Guess && !picked && event["event"] == "proposal" {
                    Doubt::Guess.write(&mut event);
                }
                rows(&mut event);
                event
            }
        },
        Read::Which(_) => {
            let mut event = json!({ "event": "question", "text": "Which one?" });
            rows(&mut event);
            // A name or "the second one" is an answer as well as a row.
            event["asks"] = true.into();
            event
        }
        Read::Out(range) => answer::answer(range),
        Read::Needs(open) => json!({ "event": "question", "text": open.question(), "asks": true }),
    }))
}

/// The rows under a question of the cards: the ones to choose from, or what
/// there is in place of an app that is not open or not there. The event has
/// them without what they do, which a session has to keep.
fn rows_for(read: &Read, here: &Here) -> Vec<find::Row> {
    match read {
        Read::Which(readings) => readings.iter().map(find::Row::of).collect(),
        Read::One(reading) if matches!(reading.card.map(|card| card.how), Some(How::Do(Owner::Apps))) => apps::instead(reading, here),
        _ => Vec::new(),
    }
}

/// True for a request that `shortcut` answers. A slash command that is not
/// known counts too, as nobody can tell yet what it will be.
fn is_shortcut(request: &str, here: &Here) -> bool {
    let &Here { lists, catalog, .. } = here;
    slash::is(request)
        || catalog.sets_theme_colors() && settings::parse_theme_color_request(request, &lists.themes).is_some()
        || guard::is_taken_back(request)
        || follow::back(request).is_some()
        || notices::whole(request).is_some()
        || fast::for_machine(request, lists, &|prefix| catalog.supports(prefix)).is_some()
        || read_cards(request, here) != Read::No
}

/// The event for a request that does not have to wait for the model to be
/// downloaded, or `None`.
fn without_model(request: &str, sys: &dyn System, paths: &Paths, sources: &Sources) -> Result<Option<serde_json::Value>, String> {
    // Omarchy may be what fails here. The download does not need it, and an
    // error in its place would leave the box with no model.
    let Ok(lists::Read { catalog, lists, .. }) = lists::read(sys, paths, sources) else {
        return Ok(None);
    };
    let here = Here {
        lists: &lists,
        catalog: &catalog,
        apps: &apps::Shelf::read(paths),
        sys,
        paths,
    };
    Ok(shortcut(request, &here)?.or_else(|| told_by_desktop(request, &lists, sys, paths)))
}

/// The answer to a question that only the desktop is needed for, in the words
/// `answer::Desk` has for it. `None` when the model should read it.
fn told_by_desktop(request: &str, lists: &Lists, sys: &dyn System, paths: &Paths) -> Option<serde_json::Value> {
    let keys = || {
        let out = sys.run("omarchy", &words(&["menu", "keybindings", "--print"])).ok()?;
        (out.ok && !out.stdout.trim().is_empty()).then_some(out.stdout)
    };
    let text = match state::asked(request) {
        Asked::Makase => state::ABOUT.to_string(),
        Asked::Key(chord) => state::key_does(&chord, &keys()?),
        Asked::KeysFor(what) | Asked::HowTo(what) => {
            let keys = keys()?;
            state::known_keys(&what, &keys).or_else(|| state::keys_for(&what, &keys))?
        }
        // A longer one and a "why" get another answer from the desk.
        Asked::State if !state::is_long(request) && !state::asks_why(request) => {
            let topic = state::topic(request)?;
            state::as_far_as(request, topic, &Desktop { sys, paths, lists }.tells(topic)?)
        }
        Asked::Password => state::PASSWORD.to_string(),
        _ => return None,
    };
    Some(answer::answer(&text))
}

/// Opens a menu or a page of the manual that a search found.
fn open(what: &str, sys: &dyn System) -> Result<(), String> {
    let argv = find::opening(what, &Paths::from_env()?)?;
    let out = sys.launch("omarchy", &argv).map_err(|why| format!("could not start omarchy: {why}"))?;
    if !out.ok {
        return Err(format!("omarchy {} did not work", argv.join(" ")));
    }
    tell(json!({ "event": "opened" }));
    Ok(())
}

/// What `MAKASE_TIMING` prints for one request, and what answered it. `at` is
/// when the request started, when the lists were in hand, when the model was,
/// and the end.
fn report_timing(by: By, timing: &model::Timing, kept: bool, at: [Instant; 4]) {
    if std::env::var_os("MAKASE_TIMING").is_none() {
        return;
    }
    eprintln!("answered by: {}", json!(by).as_str().unwrap_or_default());
    let ms = |from: Instant, to: Instant| to.duration_since(from).as_secs_f64() * 1000.0;
    eprintln!(
        "prompt {} tokens ({} cached) in {:.0} ms, reply {} tokens in {:.0} ms",
        timing.prompt_tokens, timing.cached_tokens, timing.prompt_ms, timing.output_tokens, timing.decode_ms
    );
    eprintln!(
        "lists {:.1} ms ({}), model load {:.1} ms, model and plan {:.1} ms",
        ms(at[0], at[1]),
        if kept { "kept" } else { "asked Omarchy" },
        ms(at[1], at[2]),
        ms(at[2], at[3])
    );
    if timing.threads > 0 {
        eprintln!("threads {}, {} runs, {} tokens of the request kept", timing.threads, timing.steps, timing.kept_tokens);
    }
    if let Some(peak) = std::fs::read_to_string("/proc/self/status").ok().and_then(|status| peak_memory_mb(&status)) {
        eprintln!("peak memory {peak:.1} MB");
    }
}

/// The most memory this process has held at once, from the kernel's own
/// count in `/proc/self/status`. It is the number `/usr/bin/time -v` reports
/// as the maximum resident set size, and it needs no other program.
fn peak_memory_mb(status: &str) -> Option<f64> {
    let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"))?;
    let kb: f64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kb / 1024.0)
}

fn is_undo_request(request: &str) -> bool {
    const FRONT: &[&str] = &["ok", "okay", "oh", "no", "oops", "whoops", "please", "pls"];
    // `/undo` is the same request, with the one slash the text box allows. The box
    // knows the same words by `isUndo` in Makase.qml.
    let words = request.trim();
    let is_slash = words.starts_with('/');
    let normalized = words.strip_prefix('/').unwrap_or(words).trim_end_matches(['.', '!', '?']).to_ascii_lowercase();
    let mut said: Vec<&str> = normalized.split_whitespace().collect();
    while !is_slash && said.len() > 1 && FRONT.contains(&said[0].trim_end_matches([',', '!', '.'])) {
        said.remove(0);
    }
    if said.len() > 1 && said.last().is_some_and(|last| ["please", "pls", "thanks"].contains(last)) {
        said.pop();
        if let Some(last) = said.last_mut() {
            *last = last.trim_end_matches(',');
        }
    }
    let Some(("undo" | "revert", what)) = said.split_first().map(|(verb, what)| (*verb, what)) else {
        return false;
    };
    matches!(
        what,
        [] | ["that" | "it" | "this" | "change" | "last"] | ["last", "change" | "one" | "thing"] | ["the" | "my", "last", "change" | "one" | "thing"]
    )
}

/// One line of standard input, and no more of it than a request can be.
fn read_line() -> String {
    use std::io::{BufRead, Read};
    let mut line = Vec::new();
    let _ = std::io::stdin().lock().take(16 * 1024).read_until(b'\n', &mut line);
    String::from_utf8_lossy(&line).into_owned()
}

/// `request` has been through `prompt::request` already.
fn ask(request: &str, sys: &dyn System) -> Result<(), String> {
    if request.is_empty() {
        return Err("type what you want changed".into());
    }
    let paths = Paths::from_env()?;
    // A slash command needs no model, so it answers before one is asked for.
    if slash::is(request) {
        let lists::Read { catalog, lists, .. } = lists::read(sys, &paths, &Sources::from_env(&paths))?;
        let here = Here {
            lists: &lists,
            catalog: &catalog,
            apps: &apps::Shelf::empty(),
            sys,
            paths: &paths,
        };
        if let Some(event) = shortcut(request, &here)? {
            println!("{event}");
            return Ok(());
        }
    }
    match setup::model_state() {
        ModelState::Missing => {
            if let Some(event) = without_model(request, sys, &paths, &Sources::from_env(&paths))? {
                println!("{event}");
                return Ok(());
            }
            // The text box answers this by running `makase setup --model-only`
            // and then asking again.
            println!("{}", json!({ "event": "setup", "need": "model", "bytes": setup::MODEL_BYTES }));
            eprintln!("The model is not downloaded yet. Run: makase setup");
            return Ok(());
        }
        // After an update the model from the release before answers, and the
        // new one downloads behind it.
        ModelState::Earlier => setup::fetch_in_background(),
        ModelState::Current => {}
    }
    setup::check_for_updates_in_background(&paths);
    let started = Instant::now();
    // Kept from an earlier request unless something on disk has changed.
    let lists::Read { catalog, lists, kept } = lists::read(sys, &paths, &Sources::from_env(&paths))?;
    let listed = Instant::now();
    let here = Here {
        lists: &lists,
        catalog: &catalog,
        apps: &apps::Shelf::read(&paths),
        sys,
        paths: &paths,
    };
    // The model file is never opened for these two.
    let quick = match by_words(request, &here)? {
        Some(event) => Some((event, By::Words)),
        None => by_card(read_cards(request, &here), &here)?.map(|event| (left_to_do(request, event, here.sys), By::Cards)),
    };
    if let Some((event, by)) = quick {
        println!("{event}");
        report_timing(by, &model::Timing::default(), kept, [started, listed, listed, Instant::now()]);
        return Ok(());
    }
    let model = Model::open(Some(&paths))?;
    let loaded = Instant::now();
    let mut near = answer::Near::later();
    if pick::can(&model) {
        near.cards = alike::Alike::load().nearest(request);
    }
    let (event, timing, by) = answer::Desk {
        model: &model,
        grammar: &StaticGrammar::of(model.wire_version(), &lists),
        here,
        near: &mut near,
        has_rows: false,
        rows: Vec::new(),
    }
    .answer(request)?;
    println!("{event}");
    report_timing(by, &timing, kept, [started, listed, loaded, Instant::now()]);
    Ok(())
}

/// Gets the next request ready while it is being typed: the lists, if a
/// file they come from has changed, and the model back into memory.
fn warm(sys: &dyn System) -> Result<(), String> {
    let paths = Paths::from_env()?;
    let _ = lists::read(sys, &paths, &Sources::from_env(&paths));
    // Works out which model this is once, if no request has yet.
    if setup::model_state() != ModelState::Missing {
        model::page_in(&paths);
    }
    Ok(())
}

/// What the background service adds at login and after an update: the lists
/// straight from Omarchy, and one run of the model. That run reads the model
/// file into memory and saves the state of the fixed part of the prompt, the
/// two things that made the first request slower than the ones after it.
fn prime(sys: &dyn System) -> Result<(), String> {
    let paths = Paths::from_env()?;
    let before = lists::last(&paths);
    let read = lists::refresh(sys, &paths, &Sources::from_env(&paths))?;
    if setup::model_state() == ModelState::Missing {
        return Ok(());
    }
    // A request or an open text box ran the model moments ago and saved the
    // state for these same lists. There is nothing left to get ready.
    if before.as_ref() == Some(&read.lists) && model::primed_lately(&paths, PRIMED_FOR) {
        return Ok(());
    }
    // A box that was open meanwhile may have read only some of the names before
    // it was closed.
    while !Model::read_ahead(&paths, &read.lists)? {
        if model::primed_lately(&paths, PRIMED_FOR) || lists::last(&paths).as_ref() != Some(&read.lists) {
            break;
        }
    }
    Ok(())
}

/// How long a saved prompt state counts as fresh to the background service.
const PRIMED_FOR: std::time::Duration = std::time::Duration::from_secs(30);

fn propose_json(action_json: &str, sys: &dyn System) -> Result<(), String> {
    // One action, or a list of up to three.
    let actions: Vec<Action> = match serde_json::from_str::<Vec<Action>>(action_json) {
        Ok(list) => list,
        Err(_) => vec![serde_json::from_str(action_json).map_err(|e| format!("that is not a valid action: {e}"))?],
    };
    // Only Makase makes these, from a card or from a key of this desktop.
    if actions.iter().any(Action::is_own) {
        return Err("that is not a valid action".into());
    }
    println!("{}", outcome(&actions, &Basis::LIKELY, &Catalog::load(sys)?, sys)?);
    Ok(())
}

/// Reads a file of `{"answer", "themes", "fonts"}` training lines and reports
/// every answer the binary would refuse. A model cannot learn its way out of
/// a wrong label, so this runs before any training.
fn check(file: &str) -> Result<(), String> {
    #[derive(serde::Deserialize)]
    struct Row {
        answer: String,
        #[serde(default)]
        request: String,
        #[serde(default)]
        themes: Vec<String>,
        #[serde(default)]
        fonts: Vec<String>,
    }
    fn command(argv: &[String], row: &Row) -> Result<(), String> {
        let rule = policy::find(argv).ok_or("no rule")?;
        policy::check(rule, argv)?;
        for (value, spec) in argv[rule.prefix.len()..].iter().zip(rule.args) {
            // Free text is copied from the request, so a row whose text is not there can never be produced.
            if matches!(spec, policy::Arg::Free { .. }) && !row.request.is_empty() && !Hints::from_request(&prompt::request(&row.request)).copies(value) {
                return Err(format!("`{value}` is not a run of the request's words"));
            }
            let names = match spec {
                policy::Arg::Listed(policy::List::Themes) => &row.themes,
                policy::Arg::Listed(policy::List::Fonts) => &row.fonts,
                _ => continue,
            };
            if !names.contains(value) {
                return Err(format!("`{value}` is not in this row's list"));
            }
        }
        Ok(())
    }
    fn normal_keys(keys: &str) -> Result<(), String> {
        if bind::normalize_keys(keys)? != keys {
            return Err(format!("keys are not in the normal form: {keys}"));
        }
        Ok(())
    }
    fn verdict(row: &Row) -> Result<(), String> {
        let actions = wire::parse(&row.answer)?;
        // The planner reads a reply the same way, so a row must survive the trip.
        if wire::render(&actions) != row.answer {
            return Err("not in the normal form".into());
        }
        // A row must also survive the trip through the compact form, which
        // is what a model of wire version 2 is trained to write.
        let short = wire::render_v2(&actions).map_err(|why| format!("no compact form: {why}"))?;
        if wire::parse_v2(&short).ok().as_ref() != Some(&actions) {
            return Err(format!("the compact form `{short}` reads back as something else"));
        }
        for action in &actions {
            match action {
                Action::Ask { question } if !talk::QUESTIONS.contains(&question.as_str()) => return Err("not a question Makase asks".into()),
                Action::Handoff { reason } if !talk::REASONS.contains(&reason.as_str()) => return Err("not a reason Makase gives".into()),
                Action::Ask { .. } | Action::Handoff { .. } => {}
                Action::Cmd { argv } => command(argv, row)?,
                Action::Bind { keys, label, target } => {
                    normal_keys(keys)?;
                    bind::check_label(label)?;
                    bind::check_target(target)?;
                    if let action::BindTarget::Run(argv) = target {
                        command(argv, row)?;
                    }
                }
                Action::Unbind { keys } => normal_keys(keys)?,
                Action::Set { key, to } => {
                    let setting = settings::find(key).ok_or(format!("`{key}` is not a setting"))?;
                    settings::check(setting, to)?;
                }
                Action::Start { program } => bind::check_program(program)?,
                Action::Do { .. } | Action::Own { .. } => return Err("not something the model may say".into()),
            }
        }
        Ok(())
    }
    let text = std::fs::read_to_string(file).map_err(|e| format!("could not read {file}: {e}"))?;
    let (mut rows, mut bad) = (0, 0);
    for (number, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        rows += 1;
        let row: Row = serde_json::from_str(line).map_err(|e| format!("line {}: {e}", number + 1))?;
        if let Err(why) = verdict(&row) {
            bad += 1;
            println!("line {}: {} ({why})", number + 1, row.answer);
        }
    }
    println!("{rows} rows, {bad} bad");
    if bad > 0 {
        return Err(format!("{bad} answers would be refused"));
    }
    Ok(())
}

/// Reads a file of training lines and reports every answer the grammar
/// would not let this model write, in the reply form the model was trained
/// for. Such a row teaches the model something it can never say. The check
/// needs the model only for its vocabulary, so it is quick.
fn accepts(file: &str) -> Result<(), String> {
    #[derive(serde::Deserialize)]
    struct Row {
        request: String,
        answer: String,
        #[serde(default)]
        themes: Vec<String>,
        #[serde(default)]
        fonts: Vec<String>,
    }
    let text = std::fs::read_to_string(file).map_err(|e| format!("could not read {file}: {e}"))?;
    let model = Model::open(None)?;
    let (mut rows, mut bad) = (0, 0);
    // Rows come in runs with the same lists, and the fixed part is built once for a run.
    let mut kept: Option<(Lists, StaticGrammar)> = None;
    for (number, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        rows += 1;
        let row: Row = serde_json::from_str(line).map_err(|e| format!("line {}: {e}", number + 1))?;
        let lists = prompt::clean(&Lists {
            themes: row.themes,
            fonts: row.fonts,
        });
        if kept.as_ref().is_none_or(|(known, _)| *known != lists) {
            kept = Some((lists.clone(), StaticGrammar::of(model.wire_version(), &lists)));
        }
        let Some((_, grammar)) = &kept else { continue };
        let hints = Hints::from_request(&prompt::request(&row.request));
        let written = match model.wire_version() {
            2 => wire::parse(&row.answer).and_then(|actions| wire::render_v2(&actions)),
            _ => Ok(row.answer.clone()),
        };
        let fits = match &written {
            Ok(written) => model.accepts(&grammar.for_request(&hints), written)?,
            Err(_) => false,
        };
        if !fits {
            bad += 1;
            println!("line {}: {} ({})", number + 1, row.answer, written.unwrap_or_else(|why| why));
        }
    }
    println!("{rows} rows, {bad} the grammar refuses");
    if bad > 0 {
        return Err(format!("{bad} answers cannot be written under the grammar"));
    }
    Ok(())
}

/// Runs the model over a file of `{"request", "themes", "fonts"}` lines and
/// prints its raw reply for each, with what answered. Every rule is on offer,
/// whatever this machine has installed, and no desktop is asked anything, so
/// scores do not depend on where the test runs.
fn eval(file: &str) -> Result<(), String> {
    #[derive(serde::Deserialize)]
    struct Case {
        request: String,
        #[serde(default)]
        themes: Vec<String>,
        #[serde(default)]
        fonts: Vec<String>,
    }
    let text = std::fs::read_to_string(file).map_err(|e| format!("could not read {file}: {e}"))?;
    let model = Model::open(None)?;
    let (catalog, apps, paths) = (every_command()?, apps::Shelf::empty(), Paths::nowhere());
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let case: Case = serde_json::from_str(line).map_err(|e| format!("bad line in {file}: {e}"))?;
        let lists = prompt::clean(&Lists {
            themes: case.themes,
            fonts: case.fonts,
        });
        let typed = prompt::request(&case.request);
        // Score what the user would get, so a request that needs no model
        // and the fix-ups around the model count too. Whatever form the model
        // writes, the score is taken on the JSON form, which the test files
        // are written in. No program counts as installed here.
        let mut unsure = false;
        let here = Here {
            lists: &lists,
            catalog: &catalog,
            apps: &apps,
            sys: &NoDesktop,
            paths: &paths,
        };
        let words = notices::whole(&typed).or_else(|| fast::for_machine(&typed, &lists, &|_| true));
        let quick = match words {
            Some(actions) => Some((wire::render(&actions), By::Words)),
            None => card_reply(&read_cards(&typed, &here)).map(|reply| (reply, By::Cards)),
        };
        let mut by = By::Model;
        let (reply, timing) = match quick {
            Some((reply, quick)) => {
                by = quick;
                (reply, model::Timing::default())
            }
            None => {
                let grammar = StaticGrammar::of(model.wire_version(), &lists);
                match understand(&typed, &model, &lists, &grammar, &|_| false, &[]) {
                    Ok(understood) => {
                        unsure = answer::doubt(&typed, &understood).is_some();
                        (wire::render(&understood.actions), understood.timing)
                    }
                    Err(Failed::Refused(why, timing)) => (json!({ "refused": why }).to_string(), timing),
                    Err(Failed::Reply(_, reply, timing)) => (reply, timing),
                    Err(Failed::Model(why)) => return Err(why),
                }
            }
        };
        println!(
            "{}",
            json!({
                "reply": reply,
                "prompt_tokens": timing.prompt_tokens,
                "output_tokens": timing.output_tokens,
                "prompt_ms": timing.prompt_ms,
                "decode_ms": timing.decode_ms,
                "threads": timing.threads,
                "steps": timing.steps,
                "kept_tokens": timing.kept_tokens,
                "sureness": timing.sureness,
                "unsure": unsure,
                "kernel": model.kernel(),
                "by": by,
            })
        );
    }
    Ok(())
}

/// An Omarchy that has each command of the policy.
fn every_command() -> Result<Catalog, String> {
    let route = |rule: &policy::Rule| json!({ "route": format!("omarchy {}", policy::route(rule).join(" ")) });
    let commands: Vec<serde_json::Value> = policy::RULES.iter().map(route).collect();
    Catalog::from_json(&json!({ "commands": commands }).to_string())
}

/// What `eval` prints for a request that the cards answer. Only a plan is in
/// the form of a reply, so that nothing else can pass for one.
fn card_reply(read: &Read) -> Option<String> {
    let told = |reading: &cards::Reading| reading.card.map(|card| card.id);
    Some(match read {
        Read::No => return None,
        Read::One(reading) if reading.actions.is_empty() => json!({ "card": told(reading) }).to_string(),
        Read::One(reading) => wire::render(&reading.actions),
        Read::Which(readings) => json!({ "which": readings.iter().map(told).collect::<Vec<_>>() }).to_string(),
        Read::Out(why) => json!({ "out": why }).to_string(),
        Read::Needs(open) => json!({ "needs": open.card.id }).to_string(),
    })
}

/// What the box does around a plan.
fn leaves(plan: &plan::Plan, basis: &Basis) -> Leaves {
    let steps = plan.steps.iter().map(|step| enter::leaves(&step.action));
    let all: Vec<Leaves> = steps.chain(basis.card.map(|card| card.leaves)).collect();
    [Leaves::First, Leaves::Goes].into_iter().find(|one| all.contains(one)).unwrap_or(Leaves::Stays)
}

/// The event that puts a plan on screen. `changed` marks one that takes the
/// place of a preview the desktop has moved on from.
fn proposal(plan: &plan::Plan, basis: &Basis, changed: bool) -> serde_json::Value {
    let steps: Vec<serde_json::Value> = plan
        .steps
        .iter()
        .map(|step| json!({ "tier": step.tier, "summary": step.summary, "detail": step.detail, "replaces": step.replaces }))
        .collect();
    let about: Vec<&str> = plan.steps.iter().filter_map(|step| step.about.as_deref()).collect();
    let leaves = leaves(plan, basis);
    // The top-level fields hold every step, one per line, for a text box
    // that shows the plan as a whole.
    let mut event = json!({
        "event": "proposal",
        "id": plan.id,
        "tier": if plan.enter == Enter::Twice { Tier::Confirm } else { plan.tier },
        "summary": plan.summary,
        "detail": plan.detail,
        "replaces": plan.replaces,
        "steps": steps,
        "once": plan.enter == Enter::Now,
        "leaves": leaves,
        "card": basis.card.map(|card| card.id),
        "about": (!about.is_empty()).then(|| about.join("\n")),
        "picked": basis.picked,
        "changed": changed,
        // The box closes before this plan runs, not after. One from before
        // `leaves` reads this.
        "hides": leaves == Leaves::First,
        // `answer` puts the reason here when it has one.
        "unsure": false,
    });
    if changed {
        // For a box that holds newer words by now and cannot show this plan.
        event["message"] = "not done, because your desktop changed first. Ask again".into();
    }
    event
}

/// True for a step such as "Discord is not installed". A list with one is half of
/// what was asked for. What is that way already is done, and so is closing what
/// is not open.
fn cannot_be_done(step: &plan::Step) -> bool {
    let ends = || matches!(&step.action, Action::Do { card, .. } if cards::find(card).is_some_and(|card| matches!(card.way, Way::Off | Way::Close)));
    step.already && !step.summary.ends_with("already") && !ends()
}

/// Plans `actions` and returns the event for the box: a question, a handoff
/// or a proposal. A proposal's plan is saved for `makase apply`.
fn outcome(actions: &[Action], basis: &Basis, catalog: &Catalog, sys: &dyn System) -> Result<serde_json::Value, String> {
    let paths = Paths::from_env()?;
    Ok(match plan::build(&plan::new_id(), actions, catalog, sys, &paths)? {
        Outcome::Question(text) => json!({ "event": "question", "text": text }),
        Outcome::Handoff(reason) => json!({ "event": "handoff", "reason": talk::told(&reason) }),
        Outcome::Plan(mut plan) => {
            let half = plan.steps.iter().any(cannot_be_done);
            let basis = if half {
                Basis {
                    evidence: Evidence::Guess,
                    ..*basis
                }
            } else {
                *basis
            };
            settle(&mut plan, &basis);
            plan::save(&paths, &plan)?;
            // Only the plan on screen can be applied.
            plan::drop_others(&paths, &plan.id);
            let mut event = proposal(&plan, &basis, false);
            if half {
                Doubt::Guess.write(&mut event);
            }
            event
        }
    })
}

/// Puts in a new plan what its request says about it: which Enter it takes, and
/// the sentences of its card.
fn settle(plan: &mut plan::Plan, basis: &Basis) {
    plan.enter = match basis.picked {
        true => enter::picked(plan, basis.card),
        false => enter::of(plan, basis.evidence, basis.card, false),
    };
    // The card promises one way. A switch that could not be read may go the other
    // one, and then the sentence of the step says so.
    if plan.goes_either_way() {
        plan.done = None;
        return;
    }
    plan.done = basis.done.filter(|_| plan.does_all_it_says()).map(String::from);
    // A setting says more than its card does: "Volume: 65% to 40%".
    let says_less = matches!(plan.steps.as_slice(), [step] if !matches!(step.action, Action::Set { .. }));
    if let (Some(_), Some(title), true) = (basis.card, basis.title, says_less) {
        plan.summary = title.into();
    }
}

/// `outcome` for actions that need no model. What this Omarchy lacks is named.
fn planned(actions: &[Action], basis: &Basis, catalog: &Catalog, sys: &dyn System) -> Result<serde_json::Value, String> {
    match outcome(actions, basis, catalog, sys) {
        Err(why) if answer::is_gone(&why) => Ok(answer::gone(&why)),
        other => other,
    }
}

/// Omarchy unloads the text box when it closes, and that kills the process
/// the box started. A change that stops halfway is worse than one that
/// finishes, so apply and undo do their work in a second process with its own
/// session. This one only waits for it and passes on how it ended. If this
/// one is killed, the work still runs to the end.
///
/// Called first thing in `main`, while there is one thread and nothing has
/// been printed.
fn finish_what_started() {
    extern "C" fn carry_on(_: i32) {}
    extern "C" {
        fn fork() -> i32;
        fn setsid() -> i32;
        fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
        fn signal(signum: i32, handler: Option<extern "C" fn(i32)>) -> usize;
    }
    const SIGHUP: i32 = 1;
    const SIGTERM: i32 = 15;
    // SAFETY: the process has one thread, so fork leaves the child whole.
    let child = unsafe { fork() };
    if child > 0 {
        let mut status = 0;
        // SAFETY: `status` outlives the call.
        while unsafe { waitpid(child, &mut status, 0) } < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {}
        let exited = status & 0x7f == 0;
        std::process::exit(if exited { (status >> 8) & 0xff } else { 1 });
    }
    // In the worker, or in the only process if fork failed. A handler that
    // does nothing, not SIG_IGN, so the commands it starts keep the default
    // and can still be stopped.
    // SAFETY: setsid takes no arguments, and the handler does nothing.
    unsafe {
        if child == 0 {
            setsid();
        }
        signal(SIGHUP, Some(carry_on));
        signal(SIGTERM, Some(carry_on));
    }
}

/// Prints one event. The box may be gone by now, and that must not turn a
/// finished change into a crash.
fn tell(event: serde_json::Value) {
    use std::io::Write;
    let heard = writeln!(std::io::stdout(), "{event}").is_ok();
    told::end(&event, heard);
}

/// `unread` is for an Enter that came before the plan, so nobody may have read it.
fn apply_plan(id: &str, unread: bool, sys: &dyn System) -> Result<(), String> {
    let paths = Paths::from_env()?;
    let event = applied(id, unread, sys, &paths, &Sources::from_env(&paths))?;
    let is_done = event["event"] == "applied" && event["undoable"] == true;
    tell(event);
    if is_done {
        apply::note_value(id, sys, &paths);
    }
    Ok(())
}

/// Carries out a saved plan and returns the event for the box. When the user has
/// to look first, nothing runs and the event is the plan again.
fn applied(id: &str, unread: bool, sys: &dyn System, paths: &Paths, sources: &Sources) -> Result<serde_json::Value, String> {
    let saved = plan::load(paths, id)?;
    if unread && saved.enter != Enter::Now {
        return Err("that plan has to be read first".into());
    }
    // The saved file is not trusted. Every action goes through every check
    // again. The command list is the kept one while the scripts it was read
    // from are unchanged, and Omarchy's own answer when they are not.
    let catalog = lists::read(sys, paths, sources)?.catalog;
    let mut plan = match plan::build(&saved.id, &saved.actions(), &catalog, sys, paths)? {
        Outcome::Plan(plan) => plan,
        // Muted by hand since the preview, for one. There is nothing left to do.
        Outcome::Question(text) => {
            plan::discard(paths, id);
            return Ok(json!({ "event": "question", "text": text }));
        }
        Outcome::Handoff(_) => return Err("there is nothing to apply".into()),
    };
    // The plan is built again against the desktop as it is now. If a key got
    // bound, a file moved or a setting changed since the preview, the user
    // said yes to something else. They get the new preview and a new Enter.
    let is_same = plan.reads_like(&saved) && (!unread || enter::picked(&plan, None) == Enter::Now);
    if !is_same {
        // What asked for two presses before still does.
        plan.enter = enter::of(&plan, Basis::LIKELY.evidence, None, true).min(saved.enter);
        let now = if let [step] = plan.steps.as_slice() { step.done.clone() } else { None };
        plan.done = saved.done.filter(|_| plan.does_all_it_says()).map(|said| now.unwrap_or(said));
        plan::save(paths, &plan)?;
        return Ok(proposal(&plan, &Basis::LIKELY, true));
    }
    // What its request said about it. The steps read the same, so it still holds.
    (plan.enter, plan.done, plan.summary) = (saved.enter, saved.done, saved.summary);
    let done = match unread {
        false => Some(apply::apply(&plan, sys, paths)?),
        true => apply::apply_unread(&plan, sys, paths)?,
    };
    let Some(done) = done else {
        plan.enter = Enter::Twice;
        plan::save(paths, &plan)?;
        let mut event = proposal(&plan, &Basis::WHOLE, false);
        event["message"] = "Undo cannot reverse this. Press Enter to do it anyway.".into();
        return Ok(event);
    };
    plan::discard(paths, id);
    let mut event = json!({
        "event": "applied",
        "summary": done.summary,
        "done": plan.done,
        "undoable": done.undoable,
        "note": done.note,
        "opened": done.opened || leaves(&plan, &Basis::LIKELY) == Leaves::Goes,
    });
    if let Some(seconds) = done.keep {
        event["keep"] = seconds.into();
    }
    Ok(event)
}

/// Lets a change stay that would go back by itself. `id` is that of its plan.
fn keep(id: &str, sys: &dyn System) -> Result<(), String> {
    tell(answer::answer(&screen::keep(id, sys, &Paths::from_env()?)?));
    Ok(())
}

fn undo(sys: &dyn System) -> Result<(), String> {
    let paths = Paths::from_env()?;
    let summary = apply::undo(sys, &paths)?;
    tell(json!({ "event": "undone", "summary": summary }));
    Ok(())
}

/// Plain text for a person, not JSON. Returns the exit code.
fn doctor(sys: &dyn System) -> i32 {
    let mut failed = false;
    let mut line = |ok: bool, text: String| {
        println!("{} {text}", if ok { "ok  " } else { "FAIL" });
        failed |= !ok;
    };

    match sys.run("omarchy", &words(&["version"])) {
        Ok(out) if out.ok => line(true, format!("Omarchy {}", out.stdout.trim())),
        _ => line(false, "omarchy is not on PATH".into()),
    }
    match Catalog::load(sys) {
        Ok(catalog) => {
            line(true, format!("{} Omarchy commands found", catalog.len()));
            // Omarchy A has a short list of its own, so what it lacks is no fault there.
            let port = catalog.read_from_programs();
            if port {
                line(true, "this Omarchy cannot list its commands, so Makase read them from its omarchy- programs".into());
                let there = policy::RULES.iter().filter(|rule| catalog.supports(policy::route(rule))).count();
                line(true, format!("{there} of the {} commands Makase knows are there", policy::RULES.len()));
                line(true, format!("theme colors can{} be changed", if catalog.sets_theme_colors() { "" } else { "not" }));
            }
            // Shows drift between this allowlist and the installed Omarchy.
            for rule in policy::RULES {
                if !port && !catalog.supports(policy::route(rule)) {
                    line(false, format!("this Omarchy has no `omarchy {}`", rule.prefix.join(" ")));
                }
            }
            for rename in renames::RENAMES {
                if catalog.renamed(rename.old).is_some() {
                    line(true, format!("`omarchy {}` runs as `omarchy {}` here", rename.old.join(" "), rename.new.join(" ")));
                }
            }
            for name in policy::LAUNCHERS {
                if !port && !catalog.supports(&["launch", name]) {
                    line(false, format!("this Omarchy has no `omarchy launch {name}`"));
                }
            }
        }
        Err(e) => line(false, e),
    }
    match sys.run("hyprctl", &words(&["version"])) {
        Ok(out) if out.ok => line(true, "hyprctl answers".into()),
        _ => line(false, "hyprctl is not answering".into()),
    }
    match Paths::from_env() {
        Ok(paths) => {
            let files = ["bindings.lua", "input.lua", "looknfeel.lua", "autostart.lua"].map(|name| paths.hypr_dir.join(name));
            for file in files.iter().chain([&paths.shell_json()]) {
                line(file.is_file(), format!("{} exists", file.display()));
            }
            println!("     state lives in {}", paths.state_dir.display());
        }
        Err(e) => line(false, e),
    }
    match (model::model_path(), setup::model_state()) {
        (Ok(path), ModelState::Current) => line(cfg!(feature = "llama"), format!("model at {}", path.display())),
        (Ok(path), ModelState::Earlier) => line(
            cfg!(feature = "llama"),
            format!(
                "model at {} is from an earlier release. It works, and `makase setup` fetches the new one now",
                path.display()
            ),
        ),
        (Ok(path), ModelState::Missing) => line(false, format!("{} is not a model Makase shipped. Run `makase setup` to download one", path.display())),
        (Err(e), _) => line(false, e),
    }
    if let Some(newer) = Paths::from_env().ok().and_then(|paths| setup::known_update(&paths)) {
        println!("     Makase {newer} is out. Update with: {}", setup::UPDATE_COMMAND);
    }
    match sys.run("omarchy", &words(&["plugin", "list", "--json"])) {
        Ok(out) if out.ok && out.stdout.contains(bind::SELF_PANEL) => line(true, "the text box plugin is installed".into()),
        _ => line(false, format!("the text box plugin `{}` is not installed", bind::SELF_PANEL)),
    }
    if !cfg!(feature = "llama") {
        line(false, "this build has no model in it. Rebuild with --features llama".into());
    }
    i32::from(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_answers_as_its_reading_says() {
        let kit = cards::tests::Kit::new();
        let here = kit.here();
        let flip = || match reader::read("flip the test switch", &here) {
            Read::One(reading) => reading,
            other => panic!("{other:?}"),
        };
        let event = by_card(Read::Which(vec![flip(), flip()]), &here).unwrap().unwrap();
        let row = json!({ "place": "do", "title": "Flip the test switch", "card": "test.flip" });
        assert_eq!(event, json!({ "event": "question", "text": "Which one?", "rows": [row, row], "asks": true }));
        let event = by_card(Read::Out("Give a number from 1 to 10.".into()), &here).unwrap().unwrap();
        assert_eq!((event["event"].as_str(), event["text"].as_str()), (Some("question"), Some("Give a number from 1 to 10.")));
        assert_eq!(by_card(Read::No, &here), Ok(None));
        // It is that way already, so there is no plan to save.
        kit.sys.reply("test state", "flipped");
        let event = shortcut("flip the test switch", &here).unwrap().unwrap();
        assert_eq!(event["text"], "The test switch is flipped already.");
    }

    #[test]
    fn a_question_about_the_empty_slot_and_a_secret_say_so() {
        let kit = cards::tests::Kit::new();
        let event = |request: &str| shortcut(request, &kit.here()).unwrap().unwrap();
        assert!(is_shortcut("turn the test switch", &kit.here()));
        assert_eq!(event("turn the test switch"), json!({ "event": "question", "text": "Which side?", "asks": true }));
        assert!(wire::parse(&card_reply(&read_cards("turn the test switch", &kit.here())).unwrap()).is_err());
        // Only the event holds it, and no plan is saved.
        kit.sys.reply("test state", "sesame");
        assert_eq!(
            event("what is the test word"),
            json!({ "event": "question", "kind": "answer", "text": "sesame", "secret": true })
        );
        assert!(!kit.paths.pending("x").parent().unwrap().exists() && !kit.paths.journal().exists());
    }

    #[test]
    fn a_number_that_the_panel_does_not_set_is_named() {
        let kit = cards::tests::Kit::new();
        let plan = json!({ "event": "proposal", "card": "panel.screen", "once": true });
        assert_eq!(left_to_do("set the resolution to 1080p", plan.clone(), &kit.sys)["left"], "to 1080p");
        assert_eq!(left_to_do("change my resolution", plan.clone(), &kit.sys), plan);
        let step = json!({ "event": "proposal", "card": "window.narrower", "once": true });
        assert_eq!(left_to_do("make this half the width", step.clone(), &kit.sys)["left"], "half the width");
        assert_eq!(left_to_do("make this less wide", step.clone(), &kit.sys), step);
        let other = json!({ "event": "proposal", "card": "sound.set" });
        assert_eq!(left_to_do("volume to 20", other.clone(), &kit.sys), other);
    }

    /// What the cards make of a request: the actions, or the sentence.
    fn meant(request: &str, kit: &cards::tests::Kit) -> String {
        match read_cards(request, &kit.here()) {
            Read::One(reading) => {
                let says = |action: &Action| match action {
                    Action::Cmd { argv } => argv.join(" "),
                    Action::Do { card, .. } => card.clone(),
                    Action::Set { key, to } => format!("{key} {to}"),
                    other => format!("{other:?}"),
                };
                let guess = if reading.evidence == Evidence::Guess { "? " } else { "" };
                format!("{guess}{}", reading.actions.iter().map(says).collect::<Vec<_>>().join(" + "))
            }
            Read::Out(why) => why,
            Read::Which(_) => "which".into(),
            Read::Needs(_) => "needs".into(),
            Read::No => "no".into(),
        }
    }

    #[test]
    fn a_request_is_read_for_what_it_means() {
        let kit = kit();
        for (request, want) in [
            ("it's too bright and too quiet", "brightness display 10%- + audio output volume raise"),
            ("it's too quiet and too bright", "audio output volume raise + brightness display 10%-"),
            ("turn wifi off while i track and night light too", "net.wifi_off + toggle nightlight off"),
            ("sound off but leave the screen", "audio output muted on"),
            ("do not ever let it sleep", "toggle idle stay-awake"),
            ("dont just mute it, pause it", "media.pause"),
            ("cancel the timer", "timer.stop"),
            ("mute everything", "audio output muted on"),
            ("close", "window.close"),
            ("night light on and do not disturb as well", "toggle nightlight on + toggle notification silencing on"),
            ("right window is too narrow", "side.wider"),
            ("i was about to mute the sound", "no"),
            ("call it a day", "no"),
            ("find the recipe i saved on sunday", "open.look"),
            ("10 minutes and another for 20", "? reminder 10 + reminder 20"),
            ("message Sam in 20 minutes", "no"),
            ("i'm in class for an hour, mute notifications", "quiet.for"),
            ("mute the mic but not the sound", "audio input muted on"),
            ("rotate the picture clockwise", "screen.turn"),
            ("shut down for 20 minutes", "Makase can shut the computer down, but it cannot turn it on again"),
            ("close the window, it is cold in here", "Makase is not sure what to close or hide"),
            ("take a screenshot of the whole thing", "capture screenshot fullscreen"),
            ("lock the screen, a student is coming in", "system lock"),
            ("do not disturb in 10 minutes", "Makase can remind you later, but it cannot do this at a later time"),
            ("turn on the tv", "no"),
            ("can i have the video on the whole screen", "no"),
            ("take a video on my whole screen", "menu summon trigger.capture.screenrecord"),
            ("10 minutes", "no"),
            ("pasta, 11 minutes", "reminder 11 pasta"),
            ("for 5 minutes", "no"),
            ("the bar is too big and too bright", "? brightness display 10%-"),
            ("not so loud", "audio output volume lower"),
            ("not so bright and not so loud", "brightness display 10%- + audio output volume lower"),
            ("", "no"),
            ("ping me in 15 minutes", "reminder 15"),
            ("in 20 minutes tell me to check the oven", "reminder 20 check the oven"),
            ("set a timer for 10 minutes and another for 20", "reminder 10 + reminder 20"),
            ("timer 20 min then another 5 min", "reminder 20 + reminder 25"),
            ("airplane mode for an hour", "no"),
            ("take that reminder away", "timer.stop"),
            ("do not ever lock the screen", guard::SAID_NOT_TO),
            ("leave the bluetooth on", cover::AS_IT_IS),
            ("no dont restart", cover::AS_IT_IS),
            ("leave the music playing and dim the screen", "brightness display 10%-"),
            ("i hope you do not mute the sound", guard::SAID_NOT_TO),
            ("scrap the dentist reminder", "timer.stop"),
            ("mute everyone else on the call", "Makase cannot do that for other people in a call"),
            ("we were so close", "That does not sound like"),
            ("the movie is called play", "That does not sound like"),
            ("ok youtube away now, homework", "Makase is not sure what to close"),
            ("download is finished then computer shut down", "Makase acts right away"),
            ("put the bar on the left and right", "Makase cannot do both"),
            ("on this video a like put", "Makase cannot work inside"),
            ("look up my shifts for next week", "Makase searches the web. It cannot"),
        ] {
            let got = meant(request, &kit);
            let is_sentence = want.starts_with(|c: char| c.is_uppercase());
            assert!(got == want || is_sentence && got.starts_with(want), "{request}: {got}");
        }
        assert_eq!(leaves_out("cancel the timer", Some("reminders.clear")), Some(Doubt::Left("only that one".into())));
        assert_eq!(leaves_out("cancel all timers", Some("reminders.clear")), None);
        assert_eq!(leaves_out("skip the intro", Some("media.ahead")), Some(Doubt::Left("the end of the intro".into())));
    }

    #[test]
    fn a_slash_command_is_never_read_as_a_card() {
        let kit = cards::tests::Kit::new();
        assert!(is_shortcut("flip the test switch", &kit.here()));
        assert_eq!(read_cards("/flip the test switch", &kit.here()), Read::No);
        let event = shortcut("/flip the test switch", &kit.here()).unwrap().unwrap();
        assert!(event["text"].as_str().unwrap().starts_with("There is no /flip command."), "{event}");
    }

    #[test]
    fn a_reply_of_the_cards_passes_for_a_plan_only_when_it_is_one() {
        let kit = cards::tests::Kit::new();
        let read = |text: &str| reader::read(text, &kit.here());
        let Read::One(flip) = read("flip the test switch") else { panic!() };
        assert_eq!(card_reply(&Read::No), None);
        let reply = card_reply(&Read::One(flip.clone())).unwrap();
        assert_eq!(serde_json::from_str::<Vec<Action>>(&format!("[{reply}]")).unwrap(), flip.actions);
        for other in [Read::Which(vec![flip.clone(), flip]), Read::Out("Give a number from 1 to 10.".into())] {
            assert!(wire::parse(&card_reply(&other).unwrap()).is_err(), "{other:?}");
        }
    }

    #[test]
    fn the_desktop_of_eval_has_every_command_and_says_nothing() {
        let catalog = every_command().unwrap();
        for rule in policy::RULES {
            assert!(catalog.supports(policy::route(rule)), "{:?}", rule.prefix);
        }
        assert!(NoDesktop.run("omarchy", &[]).is_err() && NoDesktop.ask("omarchy", &[]).is_err() && NoDesktop.hypr("j/monitors").is_err());
    }

    #[test]
    fn a_picked_card_says_so() {
        let kit = cards::tests::Kit::new();
        let event = |picked| from_card(&reader::read("flip the test switch", &kit.here()), picked, &kit.here()).unwrap().unwrap();
        assert_eq!((&event(true)["picked"], &event(false)["picked"]), (&json!(true), &json!(false)));
    }

    #[test]
    fn what_a_card_can_tell_is_not_searched_on_the_web() {
        let kit = kit();
        for (request, id) in [
            ("find out the weather", "ask.weather"),
            ("look up what time it is in london", "ask.city"),
            ("find out what 12 times 12 is", "ask.sum"),
            ("please look up 15 percent of 80", "ask.sum"),
            ("find out which gpu i have", "ask.graphics"),
            ("look up my ip address", "ask.address"),
            ("find out my wifi password", "ask.wifi_password"),
            ("find out how tall the eiffel tower is", "open.search"),
            ("look up the weather in bergen", "open.search"),
            ("search the web for the weather", "open.search"),
        ] {
            let Read::One(reading) = read_cards(request, &kit.here()) else { panic!("{request}") };
            assert_eq!(reading.card.map(|card| card.id), Some(id), "{request}");
        }
    }

    #[test]
    fn what_ends_by_itself_for_the_user_says_that_it_does_not() {
        let kit = kit();
        let card = |request: &str| match read_cards(request, &kit.here()) {
            Read::One(reading) => reading.card.map(|card| card.id),
            _ => None,
        };
        for (request, id, left) in [
            ("mute the sound for a minute", "sound.mute", "for a minute"),
            ("mute the sound for 10 minutes please", "sound.mute", "for 10 minutes"),
            ("pause the music for a while", "media.pause", "for a while"),
            ("turn off the wifi for 10 minutes", "net.wifi_off", "for 10 minutes"),
        ] {
            assert_eq!((card(request), leaves_out(request, card(request))), (Some(id), Some(Doubt::Left(left.into()))), "{request}");
        }
        assert_eq!(leaves_out("do not disturb until i get back", Some("quiet.stays")), Some(Doubt::Guess));
        // This one has a timer.
        assert_eq!(card("no notifications for 30 minutes"), Some("quiet.for"));
        assert_eq!(leaves_out("no notifications for 30 minutes", Some("quiet.for")), None);
        assert_eq!(leaves_out("mute the sound", Some("sound.mute")), None);
        let terminal = Some(Doubt::Left("in the terminal".into()));
        assert_eq!(leaves_out("bigger text in the terminal please", Some("text.bigger")), terminal);
        assert_eq!(leaves_out("make the text bigger", Some("text.bigger")), None);
        assert_eq!(leaves_out("hide the bar", Some("bar.hide")), None);
        assert_eq!(leaves_out("go to workspace 3 for a second", Some("ws.go")), None);
        let event = shortcut("mute the sound, nah", &kit.here()).unwrap().unwrap();
        assert_eq!(event["text"], guard::SAID_NOT_TO);
        let sure = |request: &str| matches!(read_cards(request, &kit.here()), Read::One(reading) if reading.evidence != Evidence::Guess);
        for request in [
            "i might close this window",
            "i could close this window",
            "i would mute the sound",
            "i can't close this window",
        ] {
            assert!(!sure(request), "{request}");
        }
        for request in [
            "can you close this window",
            "i would like to mute the sound",
            "force this window to close",
            "i have muted myself by accident, unmute me",
            // That is a clock, and no number of minutes.
            "set an alarm for 515",
            "volume 20 and then youtube open",
        ] {
            assert!(sure(request), "{request}");
        }
        assert_eq!(card("actually don't shut down, cancel it"), Some("power.keep"));
        // A list with a timer keeps its time.
        assert!(sure("mute the sound and shut down in 20 minutes"));
        // The panel is where the other part is picked, so the plan is one to read.
        assert!(!sure("output to headphones and volume 30"));
        assert!(!sure("i have to leave at 5 remind me at 10 to"));
        assert!(matches!(read_cards("if nobody calls remind me in 30 minutes", &kit.here()), Read::Out(_)));
        assert!(matches!(read_cards("the download is complete then shut down", &kit.here()), Read::Out(_)));
        // Each has a sentence that says why not, and the cards only guessed.
        for request in [
            "mute the meeting",
            "turn off animations when on battery",
            "make this picture my wallpaper",
            "call the office",
        ] {
            assert!(matches!(read_cards(request, &kit.here()), Read::No), "{request}");
        }
    }

    /// The plan of a request with a card, as `outcome` makes and saves it.
    fn plan_of(request: &str, kit: &cards::tests::Kit) -> (plan::Plan, serde_json::Value) {
        let Read::One(reading) = reader::read(request, &kit.here()) else { panic!("{request}") };
        let Outcome::Plan(mut plan) = plan::build("ab12", &reading.actions, &kit.catalog, &kit.sys, &kit.paths).unwrap() else {
            panic!("{request}")
        };
        settle(&mut plan, &reading.basis());
        plan::save(&kit.paths, &plan).unwrap();
        assert_eq!(plan.done.as_deref(), Some(reading.done.as_str()));
        let event = proposal(&plan, &reading.basis(), false);
        (plan, event)
    }

    #[test]
    fn what_no_card_reads_may_be_a_reminder_or_have_an_end() {
        let kit = cards::tests::Kit::new();
        let first = |request: &str| match read_cards(request, &kit.here()) {
            Read::One(reading) => reading.actions.into_iter().next(),
            _ => None,
        };
        let reminds = |words: &[&str]| Some(Action::Cmd { argv: system::words(words) });
        assert_eq!(first("set a 20 minute reminder"), reminds(&["reminder", "20"]));
        assert_eq!(first("15 minute reminder to unclog the sink"), reminds(&["reminder", "15", "unclog the sink"]));
        assert_eq!(first("turn the wifi off for 10 minutes"), first("turn the wifi off"));
        assert!(first("turn the wifi off").is_some());
        assert_eq!(first("mute everyone in the meeting for 10 minutes"), None);
    }

    /// A desktop that `applied` can read its commands from.
    fn kit() -> cards::tests::Kit {
        let kit = cards::tests::Kit::new();
        kit.sys.reply("omarchy commands --all --json", include_str!("../tests/fixtures/commands-4.6.0.json"));
        kit.sys.reply("test state", "flat");
        kit
    }

    fn run(unread: bool, kit: &cards::tests::Kit) -> Result<serde_json::Value, String> {
        applied("ab12", unread, &kit.sys, &kit.paths, &Sources::default())
    }

    #[test]
    fn a_plan_of_a_card_has_its_sentences_and_its_enter() {
        let kit = kit();
        kit.sys.reply("hypr j/activewindow", r#"{"address":"0x55d0","class":"foot","title":"~","pid":77}"#);
        let (_, flip) = plan_of("flip the test switch", &kit);
        assert_eq!(
            (&flip["summary"], &flip["detail"], &flip["card"]),
            (&json!("Flip the test switch"), &json!("test flip"), &json!("test.flip"))
        );
        assert_eq!((&flip["about"], &flip["tier"], &flip["leaves"]), (&json!("foot: ~"), &json!("apply"), &json!("stays")));
        for no in ["picked", "changed", "hides", "unsure"] {
            assert_eq!(flip[no], false, "{no}");
        }
        // It fits from end to end, and then only the sense of it.
        assert_eq!(flip["once"], true);
        let (_, likely) = plan_of("flip it for the test", &kit);
        assert_eq!((&likely["once"], &likely["tier"]), (&json!(false), &json!("apply")));
        let (_, lose) = plan_of("lose the test switch", &kit);
        assert_eq!((&lose["once"], &lose["tier"]), (&json!(false), &json!("confirm")));
    }

    #[test]
    fn a_list_with_a_step_that_cannot_be_done_is_half_of_it() {
        let kit = kit();
        let (plan, _) = plan_of("flip the test switch", &kit);
        let step = |already, summary: &str, card: &str| plan::Step {
            already,
            summary: summary.into(),
            action: Action::Do {
                card: card.into(),
                with: Vec::new(),
                on: None,
            },
            ..plan.steps[0].clone()
        };
        assert!(cannot_be_done(&step(true, "Discord is not installed", "open.app")));
        for fine in [
            step(false, "Open Steam", "open.app"),
            step(true, "The sound is muted already", "sound.mute"),
            step(true, "Discord is not open", "close.app"),
        ] {
            assert!(!cannot_be_done(&fine), "{}", fine.summary);
        }
    }

    #[test]
    fn two_presses_show_even_when_the_steps_are_mild() {
        let kit = kit();
        let wifi = [Action::Cmd {
            argv: words(&["restart", "wifi"]),
        }];
        let Outcome::Plan(mut plan) = plan::build("ab12", &wifi, &kit.catalog, &kit.sys, &kit.paths).unwrap() else {
            panic!("no plan")
        };
        for basis in [Basis::WHOLE, Basis { picked: true, ..Basis::WHOLE }] {
            settle(&mut plan, &basis);
            let event = proposal(&plan, &basis, false);
            assert_eq!((&event["once"], &event["tier"]), (&json!(false), &json!("confirm")));
            assert_eq!((plan.tier, &event["steps"][0]["tier"]), (Tier::Apply, &json!("apply")));
        }
    }

    #[test]
    fn what_opens_something_closes_the_box() {
        let kit = kit();
        let (plan, _) = plan_of("flip the test switch", &kit);
        let flip = *cards::find("test.flip").as_ref().unwrap();
        for leaves in [Leaves::Stays, Leaves::Goes, Leaves::First] {
            let card: &'static cards::Card = Box::leak(Box::new(cards::Card { leaves, ..*flip }));
            let event = proposal(&plan, &Basis { card: Some(card), ..Basis::WHOLE }, false);
            assert_eq!((&event["leaves"], &event["hides"]), (&json!(leaves), &json!(leaves == Leaves::First)));
        }
    }

    #[test]
    fn unread_needs_a_plan_for_now() {
        let kit = kit();
        for request in ["flip it for the test", "lose the test switch"] {
            let (plan, _) = plan_of(request, &kit);
            assert_ne!(plan.enter, Enter::Now, "{request}");
            let calls = kit.sys.calls.borrow().len();
            assert_eq!(run(true, &kit), Err("that plan has to be read first".into()), "{request}");
            assert_eq!(kit.sys.calls.borrow().len(), calls, "nothing ran, and nothing was asked");
            // The plan is still there for the Enter that comes after it.
            assert_eq!(run(false, &kit).unwrap()["event"], "applied", "{request}");
        }
        plan_of("flip the test switch", &kit);
        let event = run(true, &kit).unwrap();
        let wanted = json!({
            "event": "applied", "summary": "Flip the test switch", "done": "Flipped the test switch.",
            "undoable": true, "note": null, "opened": false,
        });
        assert_eq!(event, wanted);
        assert!(run(true, &kit).unwrap_err().contains("expired"));
        // One that goes back by itself says when.
        plan_of("turn the test switch to the left", &kit);
        assert_eq!(run(false, &kit).unwrap()["keep"], 15);

        // Somebody wrote `now` into the file of a plan that takes two presses.
        let (mut plan, _) = plan_of("lose the test switch", &kit);
        plan.enter = Enter::Now;
        plan::save(&kit.paths, &plan).unwrap();
        let before = kit.sys.calls.borrow().iter().filter(|call| *call == "test lose").count();
        let event = run(true, &kit).unwrap();
        assert_eq!((&event["event"], &event["once"], &event["tier"]), (&json!("proposal"), &json!(false), &json!("confirm")));
        assert_eq!(kit.sys.calls.borrow().iter().filter(|call| *call == "test lose").count(), before);
    }

    #[test]
    fn a_plan_without_a_way_back_comes_back() {
        let kit = kit();
        let (_, event) = plan_of("stick the test switch", &kit);
        assert_eq!((&event["once"], &event["tier"]), (&json!(true), &json!("apply")));
        let again = run(true, &kit).unwrap();
        assert!(!kit.sys.ran("test stick"));
        assert_eq!((&again["event"], &again["id"], &again["changed"]), (&json!("proposal"), &json!("ab12"), &json!(false)));
        assert_eq!((&again["once"], &again["tier"]), (&json!(false), &json!("confirm")));
        assert_eq!(again["message"], "Undo cannot reverse this. Press Enter to do it anyway.");
        assert_eq!((&again["summary"], &again["detail"]), (&event["summary"], &event["detail"]));
        // An Enter that did not see this does nothing. One that did runs it.
        assert!(run(true, &kit).is_err());
        let done = run(false, &kit).unwrap();
        assert!(kit.sys.ran("test stick"));
        assert_eq!((&done["done"], &done["undoable"]), (&json!("The test switch is stuck."), &json!(false)));
    }

    #[test]
    fn a_changed_plan_is_read_again() {
        let kit = kit();
        let volume = |level: &str| {
            kit.sys.reply("wpctl get-volume @DEFAULT_AUDIO_SINK@", &format!("Volume: {level}\n"));
        };
        let save = |basis: &Basis| {
            volume("0.65");
            let set = [Action::Set {
                key: "audio.volume".into(),
                to: "40%".into(),
            }];
            let Outcome::Plan(mut plan) = plan::build("ab12", &set, &kit.catalog, &kit.sys, &kit.paths).unwrap() else {
                panic!("no plan")
            };
            settle(&mut plan, basis);
            plan::save(&kit.paths, &plan).unwrap();
            volume("0.50");
            plan.enter
        };
        let said = Some("The volume is 40% now.");
        let (whole, guess) = (Basis { done: said, ..Basis::WHOLE }, Basis { done: said, ..Basis::GUESS });
        for (basis, was, now) in [(whole, Enter::Now, Enter::Read), (guess, Enter::Twice, Enter::Twice)] {
            assert_eq!(save(&basis), was);
            let event = run(was == Enter::Now, &kit).unwrap();
            assert_eq!((&event["event"], &event["changed"], &event["once"]), (&json!("proposal"), &json!(true), &json!(false)));
            assert_eq!(event["tier"], if now == Enter::Twice { "confirm" } else { "apply" });
            assert!(event["summary"].as_str().unwrap().contains("50% to 40%"), "{event}");
            assert!(!kit.sys.calls.borrow().iter().any(|call| call.contains("volume +") || call.contains("volume -")));
            assert_eq!(plan::load(&kit.paths, "ab12").unwrap().enter, now);
            assert_eq!(run(true, &kit), Err("that plan has to be read first".into()));
        }
        // What its card says of it in the end is still true.
        let done = run(false, &kit).unwrap();
        assert_eq!((done["event"].as_str(), done["done"].as_str()), (Some("applied"), said));
    }

    /// It was made the evening before, and then it was "tomorrow".
    #[test]
    fn a_time_of_day_is_told_anew_after_midnight() {
        let kit = kit();
        kit.sys.reply("omarchy-shell notifications isDnd", "off\n");
        kit.sys.reply("systemctl --user list-timers --all --output=json makase-quiet.timer", "[]");
        let until = Action::Do {
            card: "quiet.for_until".into(),
            with: vec![(journal::now() + 1800).to_string()],
            on: None,
        };
        let Outcome::Plan(mut plan) = plan::build("ab12", &[until], &kit.catalog, &kit.sys, &kit.paths).unwrap() else {
            panic!("no plan")
        };
        let now = plan.steps[0].done.clone().unwrap();
        let before = |text: &str| text.replacen(':', "+1 day:", 1);
        (plan.steps[0].summary, plan.steps[0].detail) = (before(&plan.summary), before(&plan.detail));
        plan.done = Some("Do not disturb is on until 07:00 tomorrow.".into());
        plan::save(&kit.paths, &plan).unwrap();
        assert_eq!(run(false, &kit).unwrap()["changed"], true);
        assert!(now.starts_with("Do not disturb is on until "), "{now}");
        assert_eq!(plan::load(&kit.paths, "ab12").unwrap().done, Some(now));
    }

    #[test]
    fn a_switch_nobody_could_read_promises_nothing() {
        let kit = kit();
        let card: &'static cards::Card = Box::leak(Box::new(cards::Card {
            id: "mic.mute",
            how: cards::How::Switch(switch::Switch::Microphone, true),
            ..**cards::find("test.flip").as_ref().unwrap()
        }));
        let basis = Basis {
            card: Some(card),
            // Not in the words of the step, to tell the two apart.
            title: Some("Silence the microphone"),
            done: Some("Silenced the microphone."),
            ..Basis::WHOLE
        };
        let mute = Action::Cmd {
            argv: words(&["audio", "input", "muted", "on"]),
        };
        let save = |actions: &[Action]| {
            let Outcome::Plan(mut plan) = plan::build("ab12", actions, &kit.catalog, &kit.sys, &kit.paths).unwrap() else {
                panic!("no plan")
            };
            settle(&mut plan, &basis);
            plan::save(&kit.paths, &plan).unwrap();
            (plan.done.clone(), proposal(&plan, &basis, false))
        };
        let microphone = |said: &str| {
            kit.sys.reply("wpctl get-volume @DEFAULT_AUDIO_SOURCE@", said);
        };
        let flips = || kit.sys.calls.borrow().iter().filter(|call| *call == "omarchy audio input mute").count();
        let warning = "Mute or unmute the microphone. Makase could not read which it is now";

        microphone("");
        let (done, event) = save(std::slice::from_ref(&mute));
        assert_eq!((done, &event["summary"]), (None, &json!(warning)));
        assert_eq!((&event["once"], &event["tier"], &event["card"]), (&json!(false), &json!("confirm"), &json!("mic.mute")));
        assert!(run(true, &kit).is_err());
        let event = run(false, &kit).unwrap();
        assert_eq!((&event["event"], &event["summary"], &event["done"]), (&json!("applied"), &json!(warning), &json!(null)));
        assert_eq!(flips(), 1);

        // It could be read for the preview, and not when Enter came.
        microphone("Volume: 0.40\n");
        let (done, event) = save(std::slice::from_ref(&mute));
        assert_eq!((done.as_deref(), &event["summary"]), (basis.done, &json!(basis.title)));
        microphone("");
        let event = run(true, &kit).unwrap();
        assert_eq!((&event["changed"], &event["summary"], &event["tier"]), (&json!(true), &json!(warning), &json!("confirm")));
        assert_eq!(flips(), 1);
        assert_eq!(run(false, &kit).unwrap()["done"], json!(null));
        assert_eq!(flips(), 2);

        // While it can be read, the sentences of the card hold to the end.
        microphone("Volume: 0.40\n");
        save(std::slice::from_ref(&mute));
        let event = run(true, &kit).unwrap();
        assert_eq!((&event["summary"], &event["done"]), (&json!(basis.title), &json!(basis.done)));
        assert_eq!(flips(), 3);
        microphone("");

        // One such step is enough in a list.
        let nord = Action::Cmd {
            argv: words(&["theme", "set", "nord"]),
        };
        let both = [nord, mute];
        assert_eq!(save(&both).0, None);
        // Nor does Makase say that it muted what was mute before.
        microphone("Volume: 0.40 [MUTED]\n");
        assert_eq!(save(&both).0, None);
        assert_eq!(run(false, &kit).unwrap()["done"], json!(null));
        microphone("Volume: 0.40\n");
        assert_eq!(save(&both).0.as_deref(), basis.done);
    }

    #[test]
    fn a_proposed_deed_is_refused() {
        let sys = system::fake::FakeSystem::default();
        for action in [r#"{"type":"do","card":"test.flip"}"#, r#"[{"type":"own","place":"key","id":"SUPER + K","hash":"00"}]"#] {
            assert_eq!(propose_json(action, &sys), Err("that is not a valid action".into()));
        }
        assert!(sys.calls.borrow().is_empty());
    }

    #[test]
    fn peak_memory_is_read_from_the_kernels_count() {
        let status = "Name:\tmakase\nVmPeak:\t  400000 kB\nVmHWM:\t  153600 kB\nVmRSS:\t  100000 kB\n";
        assert_eq!(peak_memory_mb(status), Some(150.0));
        assert_eq!(peak_memory_mb("Name:\tmakase\nVmRSS:\t 1 kB\n"), None);
        assert_eq!(peak_memory_mb("VmHWM:\t lots\n"), None);
        assert_eq!(peak_memory_mb(""), None);
    }

    #[test]
    fn a_failing_omarchy_does_not_stop_the_download() {
        use system::fake::{temp_paths, FakeSystem};
        let (paths, sources) = (temp_paths(), Sources::default());
        let sys = FakeSystem::default();
        sys.fail("omarchy commands --all --json", "");
        for request in ["move the bar to the bottom", "tokyo night", "is bluetooth on"] {
            assert_eq!(without_model(request, &sys, &paths, &sources), Ok(None), "{request}");
        }
        let sys = FakeSystem::default();
        sys.reply("omarchy commands --all --json", catalog::tests::FIXTURE);
        sys.reply("omarchy theme list", "Nord\nTokyo Night\n");
        let event = without_model("tokyo night", &sys, &paths, &sources).unwrap().unwrap();
        assert_eq!(event["detail"], "omarchy theme set Tokyo Night");
    }

    #[test]
    fn a_plan_that_changed_says_that_nothing_was_done() {
        let plan = plan::Plan {
            id: "ab12".into(),
            steps: Vec::new(),
            tier: Tier::Apply,
            summary: "Lock the screen".into(),
            detail: String::new(),
            replaces: None,
            enter: Enter::Read,
            done: None,
        };
        assert!(proposal(&plan, &Basis::LIKELY, true)["message"].as_str().is_some_and(|text| text.starts_with("not done")));
        assert_eq!(proposal(&plan, &Basis::LIKELY, false).get("message"), None);
    }

    #[test]
    fn a_plan_hides_the_box_for_any_step_that_needs_the_screen() {
        use system::fake::{temp_paths, FakeSystem};
        let sys = FakeSystem::default();
        sys.reply("omarchy commands --all --json", catalog::tests::FIXTURE);
        let catalog = Catalog::load(&sys).unwrap();
        let hides = |actions: &str| {
            let actions: Vec<Action> = serde_json::from_str(actions).unwrap();
            match plan::build("ab12", &actions, &catalog, &sys, &temp_paths()).unwrap() {
                Outcome::Plan(plan) => proposal(&plan, &Basis::LIKELY, false)["hides"].clone(),
                _ => panic!("no plan"),
            }
        };
        let (bar, lock) = (r#"{"type":"cmd","argv":["bar","position","top"]}"#, r#"{"type":"cmd","argv":["system","lock"]}"#);
        assert_eq!(hides(&format!("[{bar}]")), false);
        assert_eq!(hides(&format!("[{bar},{lock}]")), true);
    }

    #[test]
    fn a_list_beside_a_reason_is_read_whole() {
        let mut kit = cards::tests::Kit::new();
        kit.lists.themes.push("Gruvbox".into());
        let here = kit.here();
        for (request, title) in [
            ("unmute, volume 60", "Unmute the sound\nSet the volume to 60%"),
            ("nord theme and the bar at the bottom", "Use the theme Nord\nMove the bar to the bottom"),
            (
                "dim the screen, mute it and turn bluetooth off",
                "Make the screen darker\nMute the sound\nTurn Bluetooth off",
            ),
            ("brightness down and lock the screen after", "Make the screen darker\nLock the screen"),
            ("25 minute timer, notifications off", "Remind me in 25 minutes\nTurn do not disturb on"),
            ("set a 20 min nap timer and mute notifications", "Remind me in 20 minutes\nTurn do not disturb on"),
            ("tea break, pause the music and lock the screen", "Pause the music\nLock the screen"),
            ("make this fullscreen, movie time", "Make this window full screen"),
            ("lock the screen, a student is coming in", "Lock the screen"),
            ("i will sleep, turn off the computer", "Shut down the computer"),
        ] {
            let read = read_cards(request, &here);
            assert!(
                matches!(&read, Read::One(reading) if reading.title == title && reading.evidence != Evidence::Guess),
                "{request}: {read:?}"
            );
        }
        // An alarm beside another order is no change of one that is set.
        let Read::One(both) = read_cards("change time zone to sao paulo and set an alarm for 6:30", &here) else {
            panic!("not read")
        };
        assert!(both.title.contains("Wake you up at "), "{}", both.title);
        // What may be an order of its own is looked at twice, or not read here.
        for request in [
            "pause the music, feed the cat",
            "mute the sound, order pizza",
            "remind me in 10 minutes to buy milk and lock the screen",
        ] {
            assert!(
                !matches!(read_cards(request, &here), Read::One(reading) if reading.evidence != Evidence::Guess),
                "{request}"
            );
        }
    }

    #[test]
    fn recognizes_natural_undo_phrases() {
        for yes in [
            "undo",
            "Undo last",
            "undo that!",
            "undo the last change.",
            "revert",
            "revert last",
            "/undo",
            "/Undo that",
            "/revert",
            "please undo",
            "ok, undo that",
            "undo it pls",
            "Undo the last one",
            "no no undo that, please",
        ] {
            assert!(is_undo_request(yes), "{yes}");
        }
        for no in [
            "undo border",
            "switch to nord",
            "reset theme colors",
            "/undo border",
            "/themes",
            "/",
            "//undo",
            "undo that in gimp",
            "/please undo",
            "please",
        ] {
            assert!(!is_undo_request(no), "{no}");
        }
    }
}

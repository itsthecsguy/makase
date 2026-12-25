//! makase: type what you want changed on an Omarchy desktop, and it changes.
//!
//! The text box in `plugin/ui/Makase.qml` runs this binary and reads one JSON
//! event per line from stdout.

mod action;
mod answer;
mod apply;
mod bind;
mod cache;
mod catalog;
mod clock;
// Only the model is given guesses.
#[cfg(any(feature = "llama", test))]
mod draft;
mod fast;
mod files;
mod find;
mod fit;
mod follow;
mod grammar;
mod guard;
mod hints;
mod journal;
mod lists;
mod lua;
mod menu;
mod model;
mod plan;
mod policy;
mod prompt;
mod renames;
mod request;
mod routes;
mod session;
mod settings;
mod setup;
mod slash;
mod state;
mod switch;
mod system;
mod talk;
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
mod threads;
mod wire;

use action::Action;
use answer::{understand, Failed};
use catalog::Catalog;
use grammar::{Lists, StaticGrammar};
use hints::Hints;
use lists::Sources;
use model::Model;
use plan::Outcome;
use request::Request;
use serde_json::json;
use setup::ModelState;
use state::{Asked, Desktop};
use std::io::IsTerminal;
use std::time::Instant;
use system::{words, Paths, RealSystem, System};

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
    if undoing || command == Some("apply") {
        finish_what_started();
    }
    let result = match command {
        Some(_) if undoing => undo(&sys),
        Some("ask") if asked.is_some() => ask(&asked.unwrap_or_default(), &sys),
        Some("propose") if args.len() > 1 => propose_json(&args[1], &sys),
        Some("apply") if args.len() == 2 => apply_plan(&args[1], &sys),
        Some("setup") => setup::run(&args[1..], &sys).map(|()| {
            // The background service. Once setup is through, it gets the
            // first request of this login ready.
            if args.iter().any(|arg| arg == "--auto") {
                let _ = prime(&sys);
            }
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
        Some("grammar") if args.get(1).is_some_and(|arg| arg == "--wire") => {
            let wire = args.get(2).and_then(|n| n.parse().ok()).filter(|n| wire::VERSIONS.contains(n)).unwrap_or(1);
            grammar_for_this_machine(&sys, wire, &args.get(3..).unwrap_or_default().join(" "))
        }
        Some("grammar") => grammar_for_this_machine(&sys, 1, args.get(1).map(String::as_str).unwrap_or("")),
        Some("eval") if args.len() == 2 => eval(&args[1]),
        // A row the box shows under something Makase does not do.
        Some("open") if args.len() == 2 => open(&args[1], &sys),
        Some("find") if args.len() > 1 => find_out(&args[1..].join(" "), &sys),
        Some("policy") => {
            println!("{}", serde_json::to_string_pretty(&policy::export()).unwrap_or_default());
            return;
        }
        Some("check") if args.len() == 2 => check(&args[1]),
        Some("compact") if args.len() == 2 => compact(&args[1]),
        Some("accepts") if args.len() == 2 => accepts(&args[1]),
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

/// The grammar offers every command Makase knows, also one this Omarchy
/// lacks. The planner then says that it is missing. Left out of the grammar,
/// "turn off the touchpad" became the nearest command that was still there,
/// which put the desktop in full screen. `wire` is the reply form the model
/// writes.
pub fn grammar_for(wire: u32, lists: &Lists) -> StaticGrammar {
    StaticGrammar::of(wire, lists, &|_| true)
}

/// The event for a request that needs no model, or `None` when the model
/// should read it. See `slash` and `fast`. A plan is built and saved as for
/// any other request.
fn shortcut(request: &str, lists: &Lists, catalog: &Catalog, sys: &dyn System) -> Result<Option<serde_json::Value>, String> {
    if slash::is(request) {
        let paths = Paths::from_env()?;
        let current = || std::fs::read_to_string(paths.omarchy_state.join("current/theme.name")).ok();
        let summary = || settings::theme_color_summary(&paths);
        let colors: Option<&dyn Fn() -> String> = if catalog.sets_theme_colors() { Some(&summary) } else { None };
        return match slash::reply(request, lists, &current, colors) {
            // A listing goes to the box the way a question does: words to read, and nothing to apply.
            Some(slash::Reply::Text(text)) => Ok(Some(json!({ "event": "question", "text": text }))),
            Some(slash::Reply::Actions(actions)) => outcome(&actions, catalog, sys).map(Some),
            None => Ok(None),
        };
    }
    // Theme colors in plain words, on an Omarchy with a command that sets
    // one. The model was never taught them, so they are read here.
    if catalog.sets_theme_colors() {
        if let Some((key, to)) = settings::parse_theme_color_request(request, &lists.themes) {
            return outcome(&[Action::Set { key: key.into(), to }], catalog, sys).map(Some);
        }
    }
    match fast::for_machine(request, lists, &|prefix| catalog.supports(prefix)) {
        Some(actions) => outcome(&actions, catalog, sys).map(Some),
        None => Ok(None),
    }
}

/// The event for a request that does not have to wait for the model to be
/// downloaded, or `None`.
fn without_model(request: &str, sys: &dyn System, paths: &Paths, sources: &Sources) -> Result<Option<serde_json::Value>, String> {
    // Omarchy may be what fails here. The download does not need it, and an
    // error in its place would leave the box with no model.
    let Ok(lists::Read { catalog, lists, .. }) = lists::read(sys, paths, sources) else {
        return Ok(None);
    };
    Ok(shortcut(request, &lists, &catalog, sys)?.or_else(|| told_by_desktop(request, &lists, sys, paths)))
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
        Asked::KeysFor(what) | Asked::HowTo(what) => state::keys_for(&what, &keys()?)?,
        // A longer one and a "why" get another answer from the desk.
        Asked::State if request.split_whitespace().count() <= 10 && !state::asks_why(request) => Desktop { sys, paths, lists }.tells(state::topic(request)?)?,
        _ => return None,
    };
    Some(answer::answer(&text))
}

/// Opens a menu or a page of the manual that a search found.
fn open(what: &str, sys: &dyn System) -> Result<(), String> {
    let argv = find::opening(what, &Paths::from_env()?)?;
    let out = sys.run("omarchy", &argv).map_err(|why| format!("could not start omarchy: {why}"))?;
    if !out.ok {
        return Err(format!("omarchy {} did not work", argv.join(" ")));
    }
    tell(json!({ "event": "opened" }));
    Ok(())
}

/// Prints what the search finds for a few words, with the scores.
fn find_out(text: &str, sys: &dyn System) -> Result<(), String> {
    let keys = sys.run("omarchy", &words(&["menu", "keybindings", "--print"])).ok().filter(|out| out.ok);
    let index = find::Index::new(&Paths::from_env()?, keys.as_ref().map(|out| out.stdout.as_str()));
    for text in text.split(" / ") {
        println!("{text}");
        for (score, row) in index.scored(text) {
            println!("  {score:5.1} {:?} {} {}", row.place, row.title, row.keys.as_deref().or(row.open.as_deref()).unwrap_or(""));
        }
    }
    Ok(())
}

/// What `MAKASE_TIMING` prints for one request. `at` is when the request
/// started, when the lists were in hand, when the model was, and the end.
fn report_timing(timing: &model::Timing, kept: bool, at: [Instant; 4]) {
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
    // `/undo` is the same request, with the one slash the text box allows.
    let words = request.trim();
    let normalized = words.strip_prefix('/').unwrap_or(words).trim_end_matches(['.', '!', '?']).to_ascii_lowercase();
    matches!(
        normalized.as_str(),
        "undo"
            | "undo last"
            | "undo that"
            | "undo it"
            | "undo change"
            | "undo last change"
            | "undo the last change"
            | "revert"
            | "revert last"
            | "revert that"
            | "revert last change"
            | "revert the last change"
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
        if let Some(event) = shortcut(request, &lists, &catalog, sys)? {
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
    if let Some(event) = shortcut(request, &lists, &catalog, sys)? {
        // The model file is never opened for this one.
        println!("{event}");
        if std::env::var_os("MAKASE_TIMING").is_some() {
            report_timing(&model::Timing::default(), kept, [started, listed, listed, Instant::now()]);
        }
        return Ok(());
    }
    let model = Model::open(Some(&paths))?;
    let loaded = Instant::now();
    let (event, timing) = answer::Desk {
        model: &model,
        lists: &lists,
        grammar: &grammar_for(model.wire_version(), &lists),
        catalog: &catalog,
        sys,
        near: &mut answer::Near::later(),
    }
    .answer(request)?;
    println!("{event}");
    if std::env::var_os("MAKASE_TIMING").is_some() {
        report_timing(&timing, kept, [started, listed, loaded, Instant::now()]);
    }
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
    Model::open(Some(&paths))?.prime(&read.lists).map(|_| ())
}

/// How long a saved prompt state counts as fresh to the background service.
const PRIMED_FOR: std::time::Duration = std::time::Duration::from_secs(30);

fn propose_json(action_json: &str, sys: &dyn System) -> Result<(), String> {
    // One action, or a list of up to three.
    let actions: Vec<Action> = match serde_json::from_str::<Vec<Action>>(action_json) {
        Ok(list) => list,
        Err(_) => vec![serde_json::from_str(action_json).map_err(|e| format!("that is not a valid action: {e}"))?],
    };
    propose(&actions, &Catalog::load(sys)?, sys)
}

/// Prints the grammar this machine would use for `request`, for a model
/// that writes reply form `wire`.
fn grammar_for_this_machine(sys: &dyn System, wire: u32, request: &str) -> Result<(), String> {
    let paths = Paths::from_env()?;
    let read = lists::read(sys, &paths, &Sources::from_env(&paths))?;
    let request = Request::read(&prompt::request(request), &read.lists, &|name| bind::is_here(name, &paths.app_dirs));
    print!("{}", grammar_for(wire, &read.lists).for_request(&request.hints));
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

/// Prints the compact form of every answer in a file of training lines, one
/// JSON string a line, so `train/wire.py` can be held to it row for row.
fn compact(file: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("could not read {file}: {e}"))?;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let row: serde_json::Value = serde_json::from_str(line).map_err(|e| format!("bad line in {file}: {e}"))?;
        let answer = row["answer"].as_str().ok_or("a line has no answer")?;
        let short = wire::parse(answer).and_then(|actions| wire::render_v2(&actions));
        println!("{}", json!(short.unwrap_or_default()));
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
            kept = Some((lists.clone(), StaticGrammar::of(model.wire_version(), &lists, &|_| true)));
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
/// prints its raw reply for each. Every rule is on offer, whatever this
/// machine has installed, so scores do not depend on where the test runs.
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
        let (reply, timing) = match fast::for_machine(&typed, &lists, &|_| true) {
            Some(actions) => (wire::render(&actions), model::Timing::default()),
            None => {
                let grammar = StaticGrammar::of(model.wire_version(), &lists, &|_| true);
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
            })
        );
    }
    Ok(())
}

/// The event that puts a plan on screen. `changed` marks one that takes the
/// place of a preview the desktop has moved on from.
fn proposal(plan: &plan::Plan, changed: bool) -> serde_json::Value {
    let steps: Vec<serde_json::Value> = plan
        .steps
        .iter()
        .map(|step| json!({ "tier": step.tier, "summary": step.summary, "detail": step.detail, "replaces": step.replaces }))
        .collect();
    // The top-level fields hold every step, one per line, for a text box
    // that shows the plan as a whole.
    let mut event = json!({
        "event": "proposal",
        "id": plan.id,
        "tier": plan.tier,
        "summary": plan.summary,
        "detail": plan.detail,
        "replaces": plan.replaces,
        "steps": steps,
        "changed": changed,
    });
    if changed {
        // For a box that holds newer words by now and cannot show this plan.
        event["message"] = "not done, because your desktop changed first. Ask again".into();
    }
    event
}

/// Plans `actions` and returns the event for the box: a question, a handoff
/// or a proposal. A proposal's plan is saved for `makase apply`.
fn outcome(actions: &[Action], catalog: &Catalog, sys: &dyn System) -> Result<serde_json::Value, String> {
    let paths = Paths::from_env()?;
    Ok(match plan::build(&plan::new_id(), actions, catalog, sys, &paths)? {
        Outcome::Question(text) => json!({ "event": "question", "text": text }),
        Outcome::Handoff(reason) => json!({ "event": "handoff", "reason": reason }),
        Outcome::Plan(plan) => {
            plan::save(&paths, &plan)?;
            // Only the plan on screen can be applied.
            plan::drop_others(&paths, &plan.id);
            proposal(&plan, false)
        }
    })
}

fn propose(actions: &[Action], catalog: &Catalog, sys: &dyn System) -> Result<(), String> {
    println!("{}", outcome(actions, catalog, sys)?);
    Ok(())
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
        fn signal(signum: i32, handler: extern "C" fn(i32)) -> usize;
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
        signal(SIGHUP, carry_on);
        signal(SIGTERM, carry_on);
    }
}

/// Prints one event. The box may be gone by now, and that must not turn a
/// finished change into a crash.
fn tell(event: serde_json::Value) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout(), "{event}");
}

fn apply_plan(id: &str, sys: &dyn System) -> Result<(), String> {
    let paths = Paths::from_env()?;
    let saved = plan::load(&paths, id)?;
    // The saved file is not trusted. Every action goes through every check
    // again. The command list is the kept one while the scripts it was read
    // from are unchanged, and Omarchy's own answer when they are not.
    let catalog = lists::read(sys, &paths, &Sources::from_env(&paths))?.catalog;
    let plan = match plan::build(&saved.id, &saved.actions(), &catalog, sys, &paths)? {
        Outcome::Plan(plan) => plan,
        // Muted by hand since the preview, for one. There is nothing left to do.
        Outcome::Question(text) => {
            plan::discard(&paths, id);
            tell(json!({ "event": "question", "text": text }));
            return Ok(());
        }
        Outcome::Handoff(_) => return Err("there is nothing to apply".into()),
    };
    // The plan is built again against the desktop as it is now. If a key got
    // bound, a file moved or a setting changed since the preview, the user
    // said yes to something else. They get the new preview and a new Enter.
    if !plan.reads_like(&saved) {
        plan::save(&paths, &plan)?;
        tell(proposal(&plan, true));
        return Ok(());
    }
    let done = apply::apply(&plan, sys, &paths)?;
    plan::discard(&paths, id);
    tell(json!({ "event": "applied", "summary": done.summary, "undoable": done.undoable, "note": done.note }));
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
    fn peak_memory_is_read_from_the_kernels_count() {
        let status = "Name:\tmakase\nVmPeak:\t  400000 kB\nVmHWM:\t  153600 kB\nVmRSS:\t  100000 kB\n";
        assert_eq!(peak_memory_mb(status), Some(150.0));
        assert_eq!(peak_memory_mb("Name:\tmakase\nVmRSS:\t 1 kB\n"), None);
        assert_eq!(peak_memory_mb("VmHWM:\t lots\n"), None);
        assert_eq!(peak_memory_mb(""), None);
    }

    #[test]
    fn a_plan_that_changed_says_that_nothing_was_done() {
        let plan = plan::Plan {
            id: "ab12".into(),
            steps: Vec::new(),
            tier: policy::Tier::Apply,
            summary: "Lock the screen".into(),
            detail: String::new(),
            replaces: None,
        };
        assert!(proposal(&plan, true)["message"].as_str().is_some_and(|text| text.starts_with("not done")));
        assert_eq!(proposal(&plan, false).get("message"), None);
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
        ] {
            assert!(is_undo_request(yes), "{yes}");
        }
        for no in ["undo border", "switch to nord", "reset theme colors", "/undo border", "/themes", "/", "//undo"] {
            assert!(!is_undo_request(no), "{no}");
        }
    }
}

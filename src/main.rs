//! makase: type what you want changed on an Omarchy desktop, and it changes.
//!
//! The text box in `plugin/Makase.qml` runs this binary and reads one JSON
//! event per line from stdout.

mod action;
mod apply;
mod bind;
mod catalog;
mod grammar;
mod hints;
mod journal;
mod model;
mod plan;
mod policy;
mod prompt;
mod routes;
mod settings;
mod setup;
mod system;
mod talk;
mod wire;

use action::Action;
use catalog::Catalog;
use grammar::Lists;
use hints::Hints;
use model::Model;
use plan::Outcome;
use serde_json::json;
use std::io::IsTerminal;
use system::{words, Paths, RealSystem, System};

const USAGE: &str = "\
makase ask <request>          Plan a change from plain English
makase propose <action-json>  Plan a change from an action, skipping the model
makase apply <plan-id>        Carry out a plan
makase undo                   Reverse the last change
makase setup                  Download the model and bind a key to open the box
                              Options: --key \"SUPER + Y\", --replace, --no-key, --model-only
makase setup --remove         Take out the key, the model and the undo history
makase doctor                 Check this machine
makase --version";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let sys = RealSystem;
    if matches!(args.first().map(String::as_str), Some("apply" | "undo")) {
        finish_what_started();
    }
    let result = match args.first().map(String::as_str) {
        Some("ask") if args.len() > 1 => ask(&args[1..].join(" "), &sys),
        Some("propose") if args.len() > 1 => propose_json(&args[1], &sys),
        Some("apply") if args.len() == 2 => apply_plan(&args[1], &sys),
        Some("undo") if args.len() == 1 => undo(&sys),
        Some("setup") => setup::run(&args[1..], &sys),
        Some("doctor") => std::process::exit(doctor(&sys)),
        // Not in the usage text. These are for training and measuring the model.
        Some("grammar") => grammar_for_this_machine(&sys, args.get(1).map(String::as_str).unwrap_or("")),
        Some("eval") if args.len() == 2 => eval(&args[1]),
        Some("policy") => {
            println!("{}", serde_json::to_string_pretty(&policy::export()).unwrap_or_default());
            return;
        }
        Some("check") if args.len() == 2 => check(&args[1]),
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

/// One name per line, as `omarchy theme list` and `omarchy font list` print them.
fn names(sys: &dyn System, list: &[&str]) -> Vec<String> {
    match sys.run("omarchy", &words(list)) {
        Ok(out) if out.ok => out.stdout.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect(),
        _ => Vec::new(),
    }
}

fn read_lists(sys: &dyn System) -> Lists {
    prompt::clean(&Lists {
        themes: names(sys, &["theme", "list"]),
        fonts: names(sys, &["font", "list"]),
    })
}

/// The grammar offers a command only if this Omarchy has it and Makase may run it.
fn grammar_for(lists: &Lists, catalog: &Catalog, hints: &Hints) -> String {
    grammar::build(lists, &|prefix| catalog.supports(prefix), hints)
}

fn is_undo_request(request: &str) -> bool {
    let normalized = request.trim().trim_end_matches(['.', '!', '?']).to_ascii_lowercase();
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

fn ask(request: &str, sys: &dyn System) -> Result<(), String> {
    let request = prompt::request(request);
    if request.is_empty() {
        return Err("type what you want changed".into());
    }
    if is_undo_request(&request) {
        return undo(sys);
    }
    let paths = Paths::from_env()?;
    if setup::model_needed() {
        // The text box answers this by running `makase setup --model-only`
        // and then asking again.
        println!("{}", json!({ "event": "setup", "need": "model", "bytes": setup::MODEL_BYTES }));
        eprintln!("The model is not downloaded yet. Run: makase setup");
        return Ok(());
    }
    let catalog = Catalog::load(sys)?;
    let lists = read_lists(sys);
    let model = Model::open(Some(&paths))?;
    let hints = Hints::from_request(&request);
    let (reply, timing) = model.reply(&lists, &grammar_for(&lists, &catalog, &hints), &request)?;
    if std::env::var_os("MAKASE_TIMING").is_some() {
        eprintln!(
            "prompt {} tokens ({} cached) in {:.0} ms, reply {} tokens in {:.0} ms",
            timing.prompt_tokens, timing.cached_tokens, timing.prompt_ms, timing.output_tokens, timing.decode_ms
        );
    }
    let actions: Vec<Action> = wire::parse(&reply)?.into_iter().map(|action| hints.tidy(action)).collect();
    propose(&request, &actions, &catalog, sys)
}

fn propose_json(action_json: &str, sys: &dyn System) -> Result<(), String> {
    // One action, or a list of up to three.
    let actions: Vec<Action> = match serde_json::from_str::<Vec<Action>>(action_json) {
        Ok(list) => list,
        Err(_) => vec![serde_json::from_str(action_json).map_err(|e| format!("that is not a valid action: {e}"))?],
    };
    propose("", &actions, &Catalog::load(sys)?, sys)
}

/// Prints the grammar this machine would use for `request`.
fn grammar_for_this_machine(sys: &dyn System, request: &str) -> Result<(), String> {
    let lists = read_lists(sys);
    let hints = Hints::from_request(&prompt::request(request));
    print!("{}", grammar_for(&lists, &Catalog::load(sys)?, &hints));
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
        let request = prompt::request(&case.request);
        let hints = Hints::from_request(&request);
        let (reply, timing) = model.reply(&lists, &grammar::build(&lists, &|_| true, &hints), &request)?;
        // Score what the user would get, so the label fix-up counts too.
        let reply = wire::parse(&reply)
            .map(|actions| wire::render(&actions.into_iter().map(|a| hints.tidy(a)).collect::<Vec<_>>()))
            .unwrap_or(reply);
        println!(
            "{}",
            json!({
                "reply": reply,
                "prompt_tokens": timing.prompt_tokens,
                "output_tokens": timing.output_tokens,
                "prompt_ms": timing.prompt_ms,
                "decode_ms": timing.decode_ms,
            })
        );
    }
    Ok(())
}

fn propose(request: &str, actions: &[Action], catalog: &Catalog, sys: &dyn System) -> Result<(), String> {
    let paths = Paths::from_env()?;
    match plan::build(&plan::new_id(), request, actions, catalog, sys, &paths)? {
        Outcome::Question(text) => println!("{}", json!({ "event": "question", "text": text })),
        Outcome::Handoff(reason) => println!("{}", json!({ "event": "handoff", "reason": reason })),
        Outcome::Plan(plan) => {
            // Only the plan on screen can be applied. Older ones are dropped.
            let _ = std::fs::remove_dir_all(paths.state_dir.join("pending"));
            plan::save(&paths, &plan)?;
            let steps: Vec<serde_json::Value> = plan
                .steps
                .iter()
                .map(|step| json!({ "tier": step.tier, "summary": step.summary, "detail": step.detail, "replaces": step.replaces }))
                .collect();
            // The top-level fields hold every step, one per line, for a
            // text box that shows the plan as a whole.
            println!(
                "{}",
                json!({
                    "event": "proposal",
                    "id": plan.id,
                    "tier": plan.tier,
                    "summary": plan.summary,
                    "detail": plan.detail,
                    "replaces": plan.replaces,
                    "steps": steps,
                })
            );
        }
    }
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
    // The saved file is not trusted. Every action goes through every check again.
    let catalog = Catalog::load(sys)?;
    let Outcome::Plan(plan) = plan::build(&saved.id, &saved.request, &saved.actions(), &catalog, sys, &paths)? else {
        return Err("there is nothing to apply".into());
    };
    let done = apply::apply(&plan, sys, &paths)?;
    plan::discard(&paths, id);
    tell(json!({ "event": "applied", "summary": done.summary, "undoable": done.undoable }));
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
            // Shows drift between this allowlist and the installed Omarchy.
            for rule in policy::RULES {
                if !catalog.supports(policy::route(rule)) {
                    line(false, format!("this Omarchy has no `omarchy {}`", rule.prefix.join(" ")));
                }
            }
            for name in policy::LAUNCHERS {
                if !catalog.supports(&["launch", name]) {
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
    match model::model_path() {
        Ok(_) if setup::model_needed() => line(false, "the model is an older one. Run `makase setup` to update it".into()),
        Ok(path) => line(cfg!(feature = "llama"), format!("model at {}", path.display())),
        Err(e) => line(false, e),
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
    fn recognizes_natural_undo_phrases() {
        for yes in ["undo", "Undo last", "undo that!", "undo the last change.", "revert", "revert last"] {
            assert!(is_undo_request(yes), "{yes}");
        }
        for no in ["undo border", "switch to nord", "reset theme colors"] {
            assert!(!is_undo_request(no), "{no}");
        }
    }
}

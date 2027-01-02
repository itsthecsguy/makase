//! Carries out a plan and records how to reverse it.

use crate::action::{Action, OwnPlace};
use crate::bind::{self, Place};
use crate::cards::{self, Effect, Owner, Slot};
use crate::deed::{self, Deed, Done};
use crate::desk;
use crate::enter;
use crate::files;
use crate::follow;
use crate::hypr;
use crate::journal::{self, Back, Entry, Undo, Way, Window};
use crate::lua;
use crate::outside;
use crate::plan::{self, Plan, Step};
use crate::policy::{self, Revert, Rule};
use crate::renames::Rename;
use crate::screen;
use crate::settings::{self, Edit, Kind, LineEdit, Setting, Store};
use crate::style;
use crate::switch::{self, Switch};
use crate::system::{finish_left, words, App, Output, Paths, System};
use crate::timers;
use std::cell::RefCell;
use std::fs::File;
use std::path::{Path, PathBuf};

pub struct Applied {
    pub summary: String,
    pub undoable: bool,
    /// Something the user should know about a change that was made.
    pub note: Option<String>,
    /// The change goes on in a window that opened, such as a terminal that
    /// installs an app.
    pub opened: bool,
    /// See `deed::Done`.
    pub keep: Option<u32>,
}

fn omarchy(sys: &dyn System, argv: &[String]) -> Result<String, String> {
    start(sys, argv, true).map(|out| out.stdout)
}

/// Runs a command of Omarchy to its end, or else only until it opens a window.
fn start(sys: &dyn System, argv: &[String], to_end: bool) -> Result<Output, String> {
    if argv == ["bluetooth", "power", "on"] && !sys.has_bluetooth() {
        // Omarchy waits 9 seconds for an adapter that is not there. What it
        // does first still counts for one that is plugged in later.
        let _ = sys.run("rfkill", &words(&["unblock", "bluetooth"]));
        return Err("found no Bluetooth adapter".into());
    }
    went(
        argv,
        match to_end {
            true => sys.run("omarchy", argv),
            false => sys.launch("omarchy", argv),
        },
    )
}

/// What came of `omarchy <argv>`, or why that failed.
fn went(argv: &[String], out: std::io::Result<Output>) -> Result<Output, String> {
    let out = out.map_err(|e| format!("could not run omarchy: {e}"))?;
    if out.ok {
        Ok(out)
    } else {
        let why = if out.stderr.trim().is_empty() { out.stdout.trim() } else { out.stderr.trim() };
        // Some commands fail without a word.
        let why = if why.is_empty() {
            String::from(", and it does not say why")
        } else {
            format!(": {why}")
        };
        Err(format!("`omarchy {}` failed{why}", argv.join(" ")))
    }
}

/// Tells `Job::end` whether the change is through. See there.
type IsSo<'a> = Box<dyn FnMut(bool) -> bool + 'a>;

/// How to see that `omarchy <argv>` has made its change, when it goes on after
/// that with a notice or a redraw. The box is part of the desktop that draws
/// those, so it would show late that the change is made. `None` for a command
/// that is only through when it ends.
///
/// This looks at what the command leaves behind and never at how far it is. A
/// command that leaves it elsewhere is waited for to its end.
fn is_made<'a>(argv: &[String], sys: &'a dyn System, paths: &Paths) -> Option<IsSo<'a>> {
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    match argv[..] {
        // The shell reads this file when it changes. With the dock off it also
        // brings back windows, and that can fail.
        [part @ ("bar" | "dock"), what @ ("position" | "visibility"), value] if value != "off" => {
            let (file, at, value) = (paths.shell_json(), format!("/{part}/{what}"), value.to_string());
            let mut before = std::fs::read(&file).ok()?;
            Some(Box::new(move |over| {
                let now = std::fs::read(&file).ok().filter(|now| *now != before);
                let is_set = now.is_some_and(|now| {
                    let json = serde_json::from_slice::<serde_json::Value>(&now).ok();
                    before = now;
                    json.is_some_and(|json| json.pointer(&at).and_then(serde_json::Value::as_str) == Some(&value))
                });
                over || is_set
            }))
        }
        // One file for each, and then Hyprland reads its config again.
        ["hyprland", "corners", to] => {
            let (to, toggles) = (to.to_string(), paths.omarchy_state.join("toggles/hypr"));
            let mut news = sys.news()?;
            let is_set = move || {
                ["sharp", "rounded"]
                    .iter()
                    .all(|corners| toggles.join(format!("corners-{corners}.lua")).is_file() == (*corners == to))
            };
            Some(Box::new(move |over| over || news.has_reloaded() && is_set()))
        }
        _ => None,
    }
}

/// How to see that the sound is on and at `level`.
fn is_at(level: i64, sys: &dyn System) -> IsSo<'_> {
    let read = |program: &str, args: &[&str]| sys.ask(program, &words(args)).ok().filter(|out| out.ok).map(|out| out.stdout);
    let sink = std::cell::OnceCell::new();
    Box::new(move |over| {
        // The same output for as long as this takes.
        let sink = sink.get_or_init(|| read("omarchy", &["audio", "output", "sink"]).unwrap_or_default().trim().to_string());
        let ask = |what: &str| read("env", &["LC_ALL=C", "pactl", what, sink]).unwrap_or_default();
        let is_set = || {
            let levels = ask("get-sink-volume");
            let levels = levels.lines().next().unwrap_or_default().split_whitespace();
            levels.filter_map(|word| word.strip_suffix('%')?.parse::<i64>().ok()).max() == Some(level)
        };
        over || sink.starts_with(|c: char| c.is_ascii_alphanumeric()) && is_set() && ask("get-sink-mute").trim() == "Mute: no"
    })
}

/// Runs a command of Omarchy until its change is made.
fn make(sys: &dyn System, argv: &[String], is_so: Option<IsSo>) -> Result<(), String> {
    match is_so {
        Some(mut is_so) => went(argv, sys.begin("omarchy", argv).and_then(|job| job.end(&mut is_so))).map(|_| ()),
        None => omarchy(sys, argv).map(|_| ()),
    }
}

/// Works out the undo step before the change runs, while the old value is
/// still there to read. Any doubt gives `Undo::None`, never a guess.
///
/// `argv` and the rule use the old words of a renamed command. Its probe runs
/// under the new name, and the undo is stored with the new name.
fn revert_for(rule: &Rule, argv: &[String], renamed: Option<&Rename>, sys: &dyn System, paths: &Paths) -> Undo {
    let modern = |argv: &[String]| renamed.map_or_else(|| argv.to_vec(), |r| r.to_new(argv));
    let back_value = |value: &str| renamed.map_or(Some(value.to_string()), |r| r.old_value(value).map(String::from));
    match revert_old_words(rule, argv, &modern, &back_value, sys, paths) {
        Undo::Run { argv } => Undo::Run { argv: modern(&argv) },
        other => other,
    }
}

fn revert_old_words(rule: &Rule, argv: &[String], modern: &dyn Fn(&[String]) -> Vec<String>, back_value: &dyn Fn(&str) -> Option<String>, sys: &dyn System, paths: &Paths) -> Undo {
    let prefix: Vec<String> = rule.prefix.iter().map(|s| s.to_string()).collect();
    // The command that undoes this one goes through the same checks.
    let checked = |back: Vec<String>| match policy::find(&back) {
        Some(rule) if policy::check(rule, &back).is_ok() => Undo::Run { argv: back },
        _ => Undo::None,
    };
    let with_value = |value: &str| {
        let mut back = prefix.clone();
        back.push(value.to_string());
        checked(back)
    };
    match &rule.revert {
        Revert::None => Undo::None,
        Revert::SelfInverse => Undo::Run { argv: argv.to_vec() },
        Revert::Swap(pairs) => {
            let Some(value) = argv.get(rule.prefix.len()) else {
                return Undo::Run { argv: argv.to_vec() };
            };
            // At its smallest the display stays as it is, and one step up would
            // make everything bigger. So the way back is the size it had.
            if prefix.ends_with(&words(&["monitor", "scaling"])) {
                let had = omarchy(sys, &modern(&prefix)).map_or(Undo::None, |out| with_value(out.trim()));
                if had != Undo::None {
                    return had;
                }
            }
            // A step that hit the end of the range moved by less than the one back
            // would. So the way back is what it moved.
            if rule.prefix == ["audio", "output", "volume"] {
                if let Some(argv) = settings::volume_step_back(value, sys) {
                    return Undo::Run { argv };
                }
            }
            match pairs.iter().find(|(from, _)| from == value) {
                Some((_, to)) => with_value(to),
                None => Undo::None,
            }
        }
        // When it was that way before, there is nothing to take back.
        Revert::Flag { flag, there, gone } => match switch::flag(sys, &["hyprland", "toggle", "enabled", flag]) {
            Some(is_there) => {
                let had = if is_there { there } else { gone };
                if argv.last().is_some_and(|asked| asked == had) {
                    Undo::None
                } else {
                    with_value(had)
                }
            }
            None => Undo::None,
        },
        Revert::ProbeSelf => match omarchy(sys, &modern(&prefix)) {
            Ok(out) => back_value(out.trim()).map_or(Undo::None, |value| with_value(&value)),
            Err(_) => Undo::None,
        },
        Revert::ProbeLabel(label) => match omarchy(sys, &prefix) {
            Ok(out) => out
                .lines()
                .next()
                .and_then(|line| line.trim().strip_prefix(label))
                .and_then(|rest| rest.split_whitespace().next())
                .map_or(Undo::None, with_value),
            Err(_) => Undo::None,
        },
        Revert::Probe(route) => match omarchy(sys, &words(route)) {
            Ok(out) => with_value(out.trim()),
            Err(_) => Undo::None,
        },
        Revert::With(other) => checked(other.iter().map(|s| s.to_string()).chain(argv[rule.prefix.len()..].iter().cloned()).collect()),
        Revert::Run(fixed) => Undo::Run { argv: words(fixed) },
        Revert::Background => match std::fs::canonicalize(paths.background()) {
            Ok(old) => with_value(&old.to_string_lossy()),
            Err(_) => Undo::None,
        },
    }
}

/// Has Hyprland read its config again, and returns what it has against it, one
/// line each. Empty when it accepted all of it.
///
/// Both go in one request. Hyprland 0.57 forgets the errors of its config when
/// it gets a `hyprctl eval`, and the desktop sends one after each reload. Asked
/// a moment later, it often says that all is well.
///
/// `open` are the files that were replaced. Hyprland also reads its config by
/// itself when one of them is gone, and it is gone once nobody has it open. By
/// staying open until here they save it from doing all of that twice.
fn reload_hyprland(open: Vec<File>, sys: &dyn System) -> Result<Vec<String>, String> {
    reload_and_look(open, &[], sys).map(|(errors, _)| errors)
}

/// The name of an option of Hyprland, and what `getoption` says of it.
type Look = Vec<(&'static str, String)>;

/// As `reload_hyprland`, and asks in the same request how these options are now.
/// Hyprland is busy right after a reload, and a request of its own has to wait.
fn reload_and_look(open: Vec<File>, options: &[&'static str], sys: &dyn System) -> Result<(Vec<String>, Look), String> {
    let ask = |options: &[&'static str]| {
        let all = options
            .iter()
            .fold("reload ; configerrors".to_string(), |all, option| format!("{all} ; j/getoption {option}"));
        let said = hyprctl(&["--batch", &all], sys)?;
        // `hyprctl --batch` ends well even when Hyprland did not answer.
        match said.strip_prefix("ok\n\n\n") {
            Some(rest) => Ok(split_answer(rest, options)),
            None => Err(format!("hyprctl could not check the config: {}", said.trim())),
        }
    };
    let answer = match ask(options)? {
        Some(answer) => answer,
        // Nobody can tell the errors from the rest, so they are asked for alone.
        None => ask(&[])?.unwrap_or_default(),
    };
    drop(open);
    Ok(answer)
}

/// Takes the errors and the options apart. An option this Hyprland has no answer
/// for is left out. `None` when the parts are not what was asked for.
fn split_answer(said: &str, options: &[&'static str]) -> Option<(Vec<String>, Look)> {
    // From the end, because an error can have empty lines in it.
    let mut parts: Vec<&str> = said.rsplitn(options.len() + 1, "\n\n\n").collect();
    let errors = parts.pop().filter(|_| parts.len() == options.len())?;
    let mut look = Look::new();
    for (option, part) in options.iter().zip(parts.into_iter().rev()) {
        let part = part.trim();
        match serde_json::from_str::<serde_json::Value>(part) {
            Ok(json) if json["option"] == *option => look.push((option, part.into())),
            _ if ["", "no such option"].contains(&part) => {}
            _ => return None,
        }
    }
    Some((lines_of(errors), look))
}

/// What Hyprland said of its config while a plan is carried out.
#[derive(Default)]
struct Config {
    /// The errors it is known to have.
    known: Vec<String>,
    /// The options to ask for with the next reload.
    asks: Vec<&'static str>,
    /// How those were after the last reload. Empty once something else ran.
    look: Look,
}

/// Answers for the options in `look`, and asks the machine for the rest.
struct Looked<'a> {
    look: &'a Look,
    sys: &'a dyn System,
}

impl Looked<'_> {
    fn answer(&self, program: &str, args: &[String]) -> Option<Output> {
        let [what, option, _] = args else { return None };
        let asked = self.look.iter().find(|(name, _)| program == "hyprctl" && what == "getoption" && name == option);
        asked.map(|(_, said)| Output {
            ok: true,
            stdout: said.clone(),
            ..Default::default()
        })
    }
}

impl System for Looked<'_> {
    fn run(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
        self.answer(program, args).map_or_else(|| self.sys.run(program, args), Ok)
    }

    fn ask(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
        self.answer(program, args).map_or_else(|| self.sys.ask(program, args), Ok)
    }
}

/// The errors the config has before a change. Hyprland may have forgotten them,
/// see `reload_hyprland`. When Makase saw some at its last change, the config is
/// read again to find out. Otherwise `try_lines` finds them, which takes longer.
fn config_errors(sys: &dyn System, paths: &Paths) -> Result<Vec<String>, String> {
    let errors = lines_of(&hyprctl(&["configerrors"], sys)?);
    if errors.is_empty() && had_errors(paths).exists() {
        return reload_hyprland(Vec::new(), sys);
    }
    Ok(errors)
}

/// Is there while the config has errors that no change of Makase brought in.
fn had_errors(paths: &Paths) -> PathBuf {
    paths.state_dir.join("config-has-errors")
}

fn note_errors(errors: &[String], paths: &Paths) {
    let _ = if errors.is_empty() {
        std::fs::remove_file(had_errors(paths))
    } else {
        std::fs::write(had_errors(paths), "")
    };
}

fn hyprctl(args: &[&str], sys: &dyn System) -> Result<String, String> {
    match sys.run("hyprctl", &words(args)) {
        Ok(out) if out.ok => Ok(out.stdout),
        Ok(out) => Err(format!("hyprctl could not check the config: {}", out.stderr.trim())),
        Err(e) => Err(format!("hyprctl could not run: {e}")),
    }
}

fn lines_of(said: &str) -> Vec<String> {
    said.lines().map(str::trim).filter(|line| !line.is_empty()).map(String::from).collect()
}

/// The lines of `after` that `before` does not have. Line numbers are not
/// compared, because a new line in a file moves the ones below it.
fn new_errors(before: &[String], after: &[String]) -> Vec<String> {
    let bare = |line: &String| line.chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
    let mut known: Vec<String> = before.iter().map(bare).collect();
    let fresh = |line: &&String| match known.iter().position(|old| *old == bare(line)) {
        Some(at) => {
            known.swap_remove(at);
            false
        }
        None => true,
    };
    after.iter().filter(fresh).cloned().collect()
}

/// What a step changed, and what the user should know about it.
#[derive(Debug, Default)]
struct Landed {
    ways: Vec<Way>,
    note: Option<String>,
    opened: Option<App>,
    /// A deed opened something. It is no app that `opened` could name.
    shown: bool,
    keep: Option<u32>,
}

impl From<Vec<Way>> for Landed {
    fn from(ways: Vec<Way>) -> Self {
        Landed { ways, ..Default::default() }
    }
}

impl From<Vec<Undo>> for Landed {
    fn from(undo: Vec<Undo>) -> Self {
        undo.into_iter().map(Way::from).collect::<Vec<_>>().into()
    }
}

/// A file as it was and as it is to be, and the edits that take the change back.
struct Draft {
    path: PathBuf,
    old: String,
    new: String,
    back: Vec<LineEdit>,
}

impl Draft {
    /// Takes the change out of the file and returns the file it replaced, if it
    /// had to write. When another program has saved the file in the meantime,
    /// only the lines of Makase come out and the rest stays as it is.
    fn take_out(&self, sys: &dyn System) -> Result<Option<File>, String> {
        for _ in 0..SAVE_TRIES {
            let now = std::fs::read_to_string(&self.path).map_err(|e| e.to_string())?;
            let text = if now == self.new {
                self.old.clone()
            } else {
                let mut edits = self.back.iter().rev();
                edits.try_fold(now.clone(), |text, edit| swap_line(&text, edit, sys).map(|(text, _)| text))?
            };
            if text == now {
                return Ok(None);
            }
            let old = files::replace(&self.path, &now, &text).map_err(|e| e.to_string())?;
            if old.is_some() {
                return Ok(old);
            }
        }
        Err("another program keeps saving it".into())
    }
}

/// How often Makase starts again when another program saves a file between
/// reading and writing it.
const SAVE_TRIES: usize = 5;

/// `text` with `edit` made in it, and the edit that takes it back. A new line
/// goes at the end, or in front of the `return` a file ends with. Everything
/// else in the file stays as it is, to the byte. A line that is not just as
/// Makase wrote it is not touched.
fn swap_line(text: &str, edit: &LineEdit, sys: &dyn System) -> Result<(String, LineEdit), String> {
    let room = lua::room_for_a_line(text).ok_or(lua::BROKEN)?;
    let mut back = LineEdit {
        line: None,
        wrote: edit.line.clone(),
        under: None,
        does: None,
        ..edit.clone()
    };
    // 0.5.0 did not note what it wrote, so a copy cannot be told from its line.
    if edit.wrote.is_none() && edit.line.is_none() && !edit.marker.starts_with("-- makase:set:") && lua::count(text, &edit.marker) > 1 {
        return Err(format!("more than one line ends in \"{}\", so they were left alone. Change them by hand", edit.marker));
    }
    // The line of a key the box left is gone. One with its comment by now is a
    // copy of the user's.
    let found = lua::marked(text, &edit.marker, edit.wrote.as_deref()).filter(|_| edit.under.is_none());
    if let Some(at) = found {
        let old = text[at.clone()].trim_end_matches(['\r', '\n']);
        if edit.line.as_deref() == Some(old) {
            // It was there before, so undo has nothing to take out.
            back.line = Some(old.into());
            return Ok((text.into(), back));
        }
        let own = bind::own_line(old).filter(|_| edit.wrote.as_ref().is_none_or(|wrote| wrote == old.trim()));
        let own = own.ok_or_else(|| {
            let line = lua::line_of(text, at.start);
            format!("line {line} is not as Makase wrote it, so it was left alone. Change it by hand")
        })?;
        let new = edit.line.as_ref().map(|line| format!("{line}\n")).unwrap_or_default();
        let next = format!("{}{new}{}", &text[..at.start], &text[at.end..]);
        back.line = Some(old.into());
        back.under = own.box_key().map(|keys| said_of(&next, keys).1);
        return Ok((next, back));
    }
    let Some(line) = &edit.line else { return Ok((text.into(), back)) };
    if let (Some(under), Some(keys)) = (&edit.under, bind::own_line(line).as_ref().and_then(bind::Own::box_key)) {
        let (places, now) = said_of(text, keys);
        // The file may not show it, but Omarchy's list does. With no note of what
        // it said then, a key that was free has to be free.
        let does = bind::conflicts(&plan::keys_now(sys)?, keys);
        let is_same = edit.does.as_ref().map_or(line.contains("unbind(") || does.is_empty(), |then| *then == does);
        if now != *under || !is_same {
            let new = places.iter().find(|place| !under.contains(place.text));
            let at = new.map_or(String::new(), |place| format!(" at line {}", place.line));
            return Err(format!(
                "what {keys} does has changed{at}, so Makase did not take it back. Pick a key in a terminal: makase setup --key \"SUPER + Y\""
            ));
        }
    }
    let (before, after) = text.split_at(room);
    let gap = if before.is_empty() || before.ends_with('\n') { "" } else { "\n" };
    Ok((format!("{before}{gap}{line}\n{after}"), back))
}

/// The places in a file of bindings that are about `keys` or may be, and all of
/// their text.
fn said_of<'a>(text: &'a str, keys: &str) -> (Vec<Place<'a>>, String) {
    let mut places = bind::places(text).unwrap_or_default();
    places.retain(|place| place.is_about(keys));
    let said: Vec<&str> = places.iter().map(|place| place.text).collect();
    let said = said.join("\n");
    (places, said)
}

/// Puts files back the way they were. Returns what to tell the user of one that
/// could not be, and the errors the config has without the change. Hyprland may
/// have read a new file by itself, so it is told.
fn put_back(files: &[Draft], sys: &dyn System) -> (String, Vec<String>) {
    if files.is_empty() {
        return Default::default();
    }
    let (mut open, mut stuck) = (Vec::new(), String::new());
    for file in files {
        match file.take_out(sys) {
            Ok(old) => open.extend(old),
            Err(e) => stuck += &format!(". {} could not be put back: {e}", file.path.display()),
        }
    }
    let errors = reload_hyprland(open, sys).unwrap_or_default();
    // With a new file still there, nobody can tell whose errors they are.
    let errors = if stuck.is_empty() { errors } else { Vec::new() };
    (stuck, errors)
}

fn adds_key(edit: &LineEdit) -> bool {
    edit.line.as_ref().is_some_and(|line| line.contains("bind("))
}

/// Told how to take lines out again, right before they are written.
type Note<'a> = &'a dyn Fn(&[Way]) -> Result<(), String>;

/// What was written, the old files for `reload_hyprland`, and how it landed.
type Written = (Vec<Draft>, Vec<File>, Landed);

/// Makes all of `edits` in memory, asks Lua whether it can read what comes out,
/// and then writes each file once. When any of it cannot be done, no file is
/// changed.
fn write_lines(edits: &[LineEdit], tell: Note, sys: &dyn System) -> Result<Written, String> {
    for _ in 0..SAVE_TRIES {
        if let Some(written) = try_write(edits, tell, sys)? {
            return Ok(written);
        }
    }
    Err("another program keeps saving your Hyprland files, so nothing was changed. Try again in a moment".into())
}

/// As `write_lines`, but gives `None` when another program saved a file since it
/// was read. No file has the change in it then.
fn try_write(edits: &[LineEdit], tell: Note, sys: &dyn System) -> Result<Option<Written>, String> {
    let mut files: Vec<Draft> = Vec::new();
    let mut ways = Vec::new();
    for edit in edits {
        let name = edit.path.display();
        // One of the user's files can be a link to another.
        let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.into());
        let at = match files.iter().position(|file| real(&file.path) == real(&edit.path)) {
            Some(at) => at,
            None => {
                let text = std::fs::read_to_string(&edit.path).map_err(|_| format!("{name} is missing. Is this an Omarchy desktop?"))?;
                files.push(Draft {
                    path: edit.path.clone(),
                    old: text.clone(),
                    new: text,
                    back: Vec::new(),
                });
                files.len() - 1
            }
        };
        // A key that works is not given up for one that Lua may never get to.
        if edit.line.is_none() && edits.iter().any(|other| other.path == edit.path && adds_key(other)) {
            let goes = lua::marked(&files[at].new, &edit.marker, edit.wrote.as_deref());
            if let Some(line) = goes.and_then(|goes| lua::may_leave(&files[at].new, goes.start)) {
                return Err(format!(
                    "{name}: Lua may leave the file at line {line}, before it gets to the other key, so nothing was changed"
                ));
            }
        }
        let (next, back) = swap_line(&files[at].new, edit, sys).map_err(|why| format!("{name}: {why}"))?;
        files[at].new = next;
        files[at].back.push(back.clone());
        ways.push(Undo::Line(back).into());
    }
    files.retain(|file| file.old != file.new);
    let mut note = None;
    for Draft { path, new, .. } in &files {
        note = note.or(lua::accepts(path, new, sys)?);
    }
    if !files.is_empty() {
        tell(&ways)?;
    }
    let mut open = Vec::new();
    for (n, Draft { path, old, new, .. }) in files.iter().enumerate() {
        let why = match files::replace(path, old, new) {
            Ok(Some(file)) => {
                open.push(file);
                continue;
            }
            Ok(None) => None,
            Err(e) => Some(e.to_string()),
        };
        let stuck = put_back(&files[..n], sys).0;
        if why.is_none() && stuck.is_empty() {
            return Ok(None);
        }
        let why = why.unwrap_or("another program saved it".into());
        return Err(format!("could not write {}: {why}{stuck}", path.display()));
    }
    let landed = Landed { ways, note, ..Default::default() };
    Ok(Some((files, open, landed)))
}

/// Writes lines into the user's Hyprland files, then asks Hyprland whether it
/// still likes its config. If not, every file goes back the way it was. An
/// error that was there before is not held against the change, but it can keep
/// the change from working.
///
/// `config` is brought up to date.
fn edit_lines(edits: &[LineEdit], tell: Note, config: &mut Config, sys: &dyn System, paths: &Paths) -> Result<Landed, String> {
    if config.known.is_empty() {
        config.known = config_errors(sys, paths).unwrap_or_default();
    }
    for _ in 0..2 {
        if let Some(landed) = try_lines(edits, tell, config, sys, paths)? {
            return Ok(landed);
        }
    }
    Err("Hyprland gives other errors each time it reads its config, so the change was taken back out".into())
}

/// As `edit_lines`, but gives `None` when the config turns out to have an older
/// error that was not in `known`. It is by then, and the files are as they were.
fn try_lines(edits: &[LineEdit], tell: Note, config: &mut Config, sys: &dyn System, paths: &Paths) -> Result<Option<Landed>, String> {
    let (files, open, mut landed) = write_lines(edits, tell, sys)?;
    let refused = |why: &str, stuck: &str| format!("Hyprland rejected the change, so it was taken back out: {why}{stuck}");
    // If the config cannot be checked, treat the edit as unsafe.
    let said = reload_and_look(open, &config.asks, sys);
    let (errors, look) = said.map_err(|why| refused(&why, &put_back(&files, sys).0))?;
    if files.is_empty() {
        // Nothing was written, so every error is an older one.
        config.known.clone_from(&errors);
    }
    if !new_errors(&config.known, &errors).is_empty() {
        let (stuck, old) = put_back(&files, sys);
        note_errors(&old, paths);
        let fresh = new_errors(&old, &errors);
        if !fresh.is_empty() {
            return Err(refused(&fresh.join("\n"), &stuck));
        }
        config.known = old;
        return Ok(None);
    }
    let older = config.known.first().map(|error| {
        format!(
            "Your Hyprland config already had an error in it, which can keep this from working: {}",
            error.chars().take(200).collect::<String>()
        )
    });
    note_errors(&errors, paths);
    (config.known, config.look) = (errors, look);
    landed.note = older.or(landed.note);
    if landed.note.is_none() && edits.iter().any(adds_key) {
        landed.note = files.iter().find_map(|Draft { path, new, .. }| {
            let at = lua::may_leave(new, 0)?;
            Some(format!("If Lua leaves {} at line {at}, it never gets to the key.", path.display()))
        });
    }
    Ok(Some(landed))
}

/// Takes lines out, or puts them back, whatever Hyprland says of the rest.
pub fn put_lines(edits: &[LineEdit], sys: &dyn System) -> Result<(), String> {
    let (_, open, _) = write_lines(edits, &|_| Ok(()), sys)?;
    let _ = reload_hyprland(open, sys);
    Ok(())
}

/// Sets `keys` in a JSON file to `value`, or removes the key for `None`.
/// Returns what was there.
fn set_json(path: &Path, keys: &[String], value: Option<&serde_json::Value>) -> Result<Option<serde_json::Value>, String> {
    let name = path.display();
    for _ in 0..SAVE_TRIES {
        let text = std::fs::read_to_string(path).map_err(|_| format!("{name} is missing. Is this an Omarchy desktop?"))?;
        let mut root: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{name} is not valid JSON, so Makase left it alone: {e}"))?;
        let (last, parents) = keys.split_last().ok_or("no key to set")?;
        let mut at = &mut root;
        for key in parents {
            let map = at.as_object_mut().ok_or(format!("{name} has an unexpected shape"))?;
            at = map.entry(key.clone()).or_insert_with(|| serde_json::json!({}));
        }
        let map = at.as_object_mut().ok_or(format!("{name} has an unexpected shape"))?;
        let old = match value {
            Some(value) => map.insert(last.clone(), value.clone()),
            None => map.shift_remove(last),
        };
        let mut out = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
        out.push('\n');
        if files::replace(path, &text, &out).map_err(|e| format!("could not write {name}: {e}"))?.is_some() {
            return Ok(old);
        }
    }
    Err(format!("another program keeps saving {name}, so nothing was changed. Try again in a moment"))
}

/// A new line of Lua in one of the user's Hyprland files, tagged so undo
/// can find it.
fn new_line(path: PathBuf, lua: &str, tag: &str) -> LineEdit {
    let marker = format!("-- makase:{tag}");
    LineEdit {
        path,
        line: Some(format!("{lua} {marker}")),
        marker,
        ..Default::default()
    }
}

/// A step that can run: it went through the checks, and its way back is known.
enum Ready<'a> {
    /// The desktop is that way now.
    Already,
    Cmd(Way),
    /// One flip away from the way it should be.
    Flip,
    Edit(Edit),
    /// With the way back that was found.
    Deed(Deed<'a>, Back),
    Own {
        place: OwnPlace,
        id: &'a str,
        hash: &'a str,
    },
}

impl Ready<'_> {
    /// Whether undo can reverse the step once it ran.
    fn goes_back(&self) -> bool {
        match self {
            Ready::Already | Ready::Flip | Ready::Edit(Edit::Lines(_) | Edit::Json { .. }) => true,
            Ready::Cmd(way) => way.goes_back(),
            Ready::Edit(Edit::Run { undo, .. }) => !undo.is_empty(),
            Ready::Deed(_, back) => Way::from(back.clone()).goes_back(),
            Ready::Own { .. } => false,
        }
    }
}

/// The switch that an action turns, and which way.
fn switch_of(action: &Action) -> Option<(Switch, bool)> {
    match action {
        Action::Cmd { argv } => switch::of(argv),
        _ => None,
    }
}

/// The way back of a command whose opposite is no command of the rules. An older
/// Makase does not know it, and does what it did before.
fn better_back(argv: &[String], runs: &[String], sys: &dyn System) -> Option<Back> {
    match argv.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["shell", "shell", "toggle", _] => outside::panel_back(runs),
        ["audio", "output", "switch"] => screen::sound_back(sys),
        _ => None,
    }
}

/// Checks a step again and works out its way back. It changes nothing.
fn get_ready<'a>(step: &'a Step, tag: &str, sys: &dyn System, paths: &Paths) -> Result<Ready<'a>, String> {
    let line = |path: PathBuf| Ready::Edit(Edit::Lines(vec![new_line(path, &step.detail, tag)]));
    Ok(match &step.action {
        _ if step.already => Ready::Already,
        action if switch_of(action).is_some() => Ready::Flip,
        Action::Cmd { argv } => {
            let rule = policy::find(argv).ok_or("that command is no longer allowed")?;
            policy::check(rule, argv)?;
            if step.runs.is_empty() {
                return Err("that plan was not built on this machine".into());
            }
            if let Some(why) = argv.starts_with(&words(&["hyprland", "monitor", "scaling"])).then(|| screen::may_go_back(sys)).flatten() {
                return Err(why);
            }
            let way = Way::from(revert_for(rule, argv, step.renamed, sys, paths));
            Ready::Cmd(better_back(argv, &step.runs, sys).map_or(way.clone(), |back| Way { back, ..way }))
        }
        Action::Bind { .. } | Action::Unbind { .. } => line(paths.bindings()),
        Action::Start { .. } => line(paths.hypr_dir.join("autostart.lua")),
        Action::Set { key, to } => {
            let setting = settings::find(key).ok_or("that setting is no longer known")?;
            Ready::Edit(settings::plan(setting, to, sys, paths)?.edit)
        }
        Action::Do { card, with, on } => {
            let deed = Deed::of(card, with, on.as_ref())?;
            let back = deed::way_back(&deed, sys, paths)?;
            Ready::Deed(deed, back)
        }
        Action::Own { place, id, hash } => Ready::Own { place: *place, id, hash },
        Action::Ask { .. } | Action::Handoff { .. } => return Err("there is nothing to apply".into()),
    })
}

/// Carries out one step. The ways back come in the order the changes were made.
fn run_step(step: &Step, ready: Ready, tell: Note, config: &mut Config, to_end: bool, sys: &dyn System, paths: &Paths) -> Result<Landed, String> {
    // What the step before this one left may be about the same thing.
    finish_left();
    // A command can change what Hyprland said before it.
    config.look.clear();
    match ready {
        Ready::Already => Ok(Landed::default()),
        Ready::Flip => {
            // An end that it has is gone once it is off.
            let ends = switch_of(&step.action) == Some((Switch::DoNotDisturb, false));
            let ends = ends.then(|| timers::quiet_back(sys, paths)).flatten();
            make(sys, &step.runs, is_flipped(step, sys))?;
            Ok(Landed {
                ways: vec![ends.map_or_else(|| flip_back(step), Way::from)],
                ..Default::default()
            })
        }
        Ready::Cmd(mut way) => {
            let since = journal::now();
            let is_so = is_made(&step.runs, sys, paths);
            let opened = match to_end || is_so.is_some() {
                true => make(sys, &step.runs, is_so).map(|()| None)?,
                false => start(sys, &step.runs, false)?.opened,
            };
            // Which reminder it is shows once it is there.
            if let Some(back) = timers::set_since(&step.runs, since, sys) {
                way.back = back;
            }
            Ok(Landed {
                ways: vec![way],
                opened,
                ..Default::default()
            })
        }
        Ready::Edit(Edit::Lines(edits)) => edit_lines(&edits, tell, config, sys, paths),
        Ready::Edit(Edit::Json { path, keys, value }) => {
            let old = set_json(&path, &keys, Some(&value))?;
            let null = old.as_ref().is_some_and(serde_json::Value::is_null);
            Ok(vec![Undo::Json { path, keys, value: old, null }].into())
        }
        Ready::Edit(Edit::Run { run, undo }) => {
            for (n, argv) in run.iter().enumerate() {
                let is_so = exact_volume(&step.action).filter(|_| n + 1 == run.len()).map(|level| is_at(level, sys));
                let Err(why) = make(sys, argv, is_so) else { continue };
                // An exact volume goes to 0 and then up. When only the
                // first half works, the old level is put back.
                return Err(match n {
                    0 => why,
                    _ if !undo.is_empty() && undo.iter().all(|argv| omarchy(sys, argv).is_ok()) => format!("{why}. The old value was put back"),
                    _ => format!("{why}. The old value could not be put back"),
                });
            }
            if undo.is_empty() {
                return Ok(vec![Undo::None].into());
            }
            // Undo walks its list backwards, so store these reversed.
            Ok(undo.into_iter().rev().map(|argv| Undo::Run { argv }).collect::<Vec<_>>().into())
        }
        Ready::Deed(deed, back) => Ok(did(deed::run(&deed, sys, paths)?, back)),
        Ready::Own { place, id, hash } => Ok(did(desk::run(place, id, hash, sys, paths)?, Back::None)),
    }
}

/// The level a step sets the volume to, if it names one.
fn exact_volume(action: &Action) -> Option<i64> {
    let Action::Set { key, to } = action else { return None };
    to.strip_suffix('%')?.parse().ok().filter(|_| key == "audio.volume")
}

/// How to see that a switch is as `step` wants it. `None` for one that goes the
/// other way, whichever that is.
fn is_flipped<'a>(step: &Step, sys: &'a dyn System) -> Option<IsSo<'a>> {
    let (switch, on) = switch_of(&step.action).filter(|_| !step.either_way)?;
    Some(outside::is_turned(switch, on, sys))
}

fn flip_back(step: &Step) -> Way {
    let way = Way::from(Undo::Run { argv: step.runs.clone() });
    // An older Makase reads the first half, which flips it whatever it is.
    let to = switch_of(&step.action).filter(|_| !step.either_way);
    let back = to.map_or(way.back, |(switch, on)| outside::switch_back(on, &step.runs, switch));
    Way { back, ..way }
}

/// What came of a deed. `back` is the way back that was found before it ran.
fn did(done: Done, back: Back) -> Landed {
    Landed {
        ways: vec![done.back.unwrap_or(back).into()],
        note: done.note,
        shown: done.opened,
        keep: done.keep,
        ..Default::default()
    }
}

/// How far undoing a list of changes got.
struct RolledBack {
    /// How many entries of the list, counted from its start, are still to be
    /// undone. 0 when all went well.
    left: usize,
    result: Result<(), String>,
}

/// The level that two undo records in a row bring the volume back to.
fn volume_back(then: &Way, first: &Way) -> Option<i64> {
    let (Undo::Run { argv: then }, Undo::Run { argv: first }) = (&then.undo, &first.undo) else {
        return None;
    };
    settings::volume_set_by(first, then)
}

/// Reverses changes, last one first, and stops at the first that fails. Lines
/// that come one after the other go in one write, all of them or none. So do
/// the two halves of an exact volume.
fn roll_back(ways: &[Way], sys: &dyn System, paths: &Paths) -> RolledBack {
    let mut left = ways.len();
    let mut result = Ok(());
    let is_line = |way: &Way| matches!(way.undo, Undo::Line(_));
    for steps in ways.chunk_by(|one, next| is_line(one) && is_line(next) || volume_back(one, next).is_some()).rev() {
        finish_left();
        result = reverse(steps, sys, paths);
        if result.is_err() {
            break;
        }
        left -= steps.len();
    }
    RolledBack { left, result }
}

/// Reverses one change, some that are all of lines, or an exact volume.
fn reverse(steps: &[Way], sys: &dyn System, paths: &Paths) -> Result<(), String> {
    if let Some(level) = steps.get(1).and_then(|first| volume_back(&steps[0], first)) {
        let run = settings::volume_to(level, sys);
        return run
            .iter()
            .enumerate()
            .try_for_each(|(n, argv)| make(sys, argv, (n + 1 == run.len()).then(|| is_at(level, sys))));
    }
    if let Back::Deed { owner, what, on, was } = &steps[0].back {
        // One from a newer Makase may not be known here, and so has no way back.
        let owner = Owner::named(owner).filter(|owner| deed::knows(*owner, what));
        return owner.map_or(Ok(()), |owner| deed::back(owner, what, on.as_ref(), was, sys, paths));
    }
    match &steps[0].undo {
        Undo::None => Ok(()),
        Undo::Run { argv } => {
            outside::let_it_count(argv);
            make(sys, argv, is_made(argv, sys, paths))
        }
        Undo::Line(_) => {
            let edit = |step: &Way| if let Undo::Line(edit) = &step.undo { Some(edit.clone()) } else { None };
            put_lines(&steps.iter().rev().filter_map(edit).collect::<Vec<_>>(), sys)
        }
        Undo::Json { path, keys, value, null } => {
            let value = value.clone().or(null.then_some(serde_json::Value::Null));
            set_json(path, keys, value.as_ref()).map(|_| ())
        }
    }
}

/// What a setting of Hyprland should read once it was written. `None` for one
/// that cannot be told from what it reads.
struct Wanted {
    setting: &'static Setting,
    option: &'static str,
    value: String,
}

fn wanted(action: &Action) -> Option<Wanted> {
    let Action::Set { key, to } = action else { return None };
    let setting = settings::find(key)?;
    let Store::Hypr { option, .. } = setting.store else { return None };
    let value = match setting.kind {
        Kind::Int { .. } | Kind::Float { .. } => settings::number(to.parse().ok()?),
        Kind::Bool if to == "on" || to == "off" => to.clone(),
        _ => return None,
    };
    Some(Wanted { setting, option, value })
}

/// What to tell the user when a setting was written and Hyprland still says
/// something else, most often because another file sets it as well.
fn not_in_effect(action: &Action, look: &Look, sys: &dyn System, paths: &Paths) -> Option<String> {
    let Wanted { setting, value, .. } = wanted(action)?;
    // Hyprland answers a reload, on its socket or through `hyprctl`, once it has
    // read its files, so there is nothing to wait for.
    let now = settings::now(setting, &Looked { look, sys }, paths)?;
    if now == value {
        return None;
    }
    if setting.key.starts_with("general.gaps") && Switch::Gaps.is_on(sys) == Some(false) {
        return Some("Window gaps are turned off, so this shows once they are back on. For that, type: turn on the gaps".into());
    }
    Some(format!("{} still reads {now}, so something else in your Hyprland config sets it too.", setting.name))
}

/// The lines of the settings that `steps` starts with, one for each step, when
/// there are several to write together. Stops at the first step that has to
/// see the ones before it carried out. One that sets the same thing again
/// counts from the new value. The keyboard options share a line, and are left
/// out too.
fn lines_in_a_row(steps: &[Step], config: &mut Config, sys: &dyn System, paths: &Paths) -> Option<Vec<LineEdit>> {
    let mut row: Vec<(&Setting, &String)> = Vec::new();
    for step in steps {
        let Action::Set { key, to } = &step.action else { break };
        let Some(setting) = settings::find(key).filter(|setting| matches!(setting.store, Store::Hypr { .. })) else {
            break;
        };
        if row.iter().any(|(earlier, _)| earlier.key == setting.key) {
            break;
        }
        row.push((setting, to));
    }
    // With an error in the config already, each has to be looked at alone. One
    // could clear that error and another bring it back, and the two together
    // look like no change.
    if row.len() < 2 {
        return None;
    }
    if config.known.is_empty() {
        config.known = config_errors(sys, paths).ok()?;
    }
    if !config.known.is_empty() {
        return None;
    }
    let mut lines = Vec::new();
    for (setting, to) in row {
        // An error here comes up again when the step is run by itself.
        let Ok(Edit::Lines(edits)) = settings::plan(setting, to, sys, paths).map(|change| change.edit) else {
            return None;
        };
        lines.extend(edits);
    }
    Some(lines)
}

pub fn apply(plan: &Plan, sys: &dyn System, paths: &Paths) -> Result<Applied, String> {
    with_notes(plan, Vec::new(), sys, paths)
}

/// For an Enter that came before the plan. Gives `None` and changes nothing when
/// a step that undo should reverse has no way back here.
pub fn apply_unread(plan: &Plan, sys: &dyn System, paths: &Paths) -> Result<Option<Applied>, String> {
    let mut ready = Vec::new();
    for (n, step) in plan.steps.iter().enumerate() {
        let one = get_ready(step, &tag(plan, n), sys, paths)?;
        if enter::effect(&step.action) == Effect::Back && !one.goes_back() {
            return Ok(None);
        }
        ready.push(one);
    }
    with_notes(plan, ready, sys, paths).map(Some)
}

/// What the journal says a plan did. What somebody searched for, and an address
/// they typed, are not kept.
fn kept_summary(plan: &Plan) -> String {
    let private = |step: &Step| {
        let Action::Do { card, .. } = &step.action else { return None };
        let card = cards::find(card)?;
        let says = card.slots.iter().find_map(|(_, slot)| match slot {
            Slot::Text => Some("something"),
            Slot::Address => Some("an address"),
            Slot::File => Some("a file"),
            _ => None,
        })?;
        let value = cards::Value {
            id: String::new(),
            says: says.into(),
        };
        Some(cards::fill(card.title, card, &[value]))
    };
    if !plan.steps.iter().any(|step| private(step).is_some()) {
        return plan.summary.clone();
    }
    let all = plan.steps.iter().map(|step| private(step).unwrap_or_else(|| step.summary.clone()));
    all.collect::<Vec<_>>().join("\n")
}

/// A part of the desktop that has nothing to do with the others. A command that
/// is about one part touches no file and asks no program of another one.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Sound,
    Light,
    Hyprland,
    /// The bar and the dock, which share a file.
    Shell,
}

/// The parts a step is about. `None` when that is not known.
fn parts_of(step: &Step) -> Option<&'static [Part]> {
    let switch = switch_of(&step.action).map(|(switch, _)| switch);
    match (&step.action, switch) {
        (_, Some(Switch::Speakers | Switch::Microphone)) => Some(&[Part::Sound]),
        (_, Some(Switch::NightLight)) => Some(&[Part::Light]),
        (_, Some(Switch::Gaps | Switch::Square)) => Some(&[Part::Hyprland]),
        (_, Some(Switch::Bar)) => Some(&[Part::Shell]),
        // The others decide whether the notices of the rest are seen.
        (_, Some(_)) => None,
        (Action::Set { key, .. }, _) => match settings::find(key)?.store {
            Store::Volume => Some(&[Part::Sound]),
            Store::Hypr { .. } => Some(&[Part::Hyprland]),
            _ => None,
        },
        (Action::Cmd { .. }, _) => match [step.runs.first()?.as_str(), step.runs.get(1)?.as_str()] {
            ["bar" | "dock", "position"] => Some(&[Part::Shell]),
            // The blur behind the dock is a file that Hyprland reads.
            ["dock", "visibility"] => Some(&[Part::Shell, Part::Hyprland]),
            ["hyprland", "corners"] => Some(&[Part::Hyprland]),
            _ => None,
        },
        _ => None,
    }
}

/// Whether the steps of a plan can run side by side.
fn are_apart(steps: &[Step]) -> bool {
    let Some(parts) = steps.iter().map(parts_of).collect::<Option<Vec<_>>>() else {
        return false;
    };
    let parts = parts.concat();
    steps.len() > 1 && parts.iter().enumerate().all(|(n, part)| !parts[..n].contains(part))
}

/// Carries out steps that are apart, all at the same time. Gives what they
/// changed, in the order of the plan, and the first thing to tell the user. When
/// one fails, the others are taken back.
fn all_at_once<'a>(plan: &'a Plan, ready: Vec<Ready<'a>>, noted: &RefCell<Vec<Entry>>, config: &mut Config, sys: &'a dyn System, paths: &Paths) -> Result<Landed, String> {
    // The commands start, and the rest is done while they go on.
    let (mut begun, mut waits, mut others) = (Vec::new(), Vec::new(), Vec::new());
    for (n, (step, ready)) in plan.steps.iter().zip(ready).enumerate() {
        // It looks at how things are before the command starts.
        let (way, is_so) = match ready {
            Ready::Flip => (flip_back(step), is_flipped(step, sys)),
            Ready::Cmd(way) => (way, is_made(&step.runs, sys, paths)),
            other => {
                others.push((n, other));
                continue;
            }
        };
        begun.push(way);
        waits.push((n, sys.begin("omarchy", &step.runs), is_so.unwrap_or_else(|| Box::new(|over| over))));
    }
    // In the journal too, should this process be killed on the way.
    let tell = |lines: &[Way]| note_lines(plan, &[&begun, lines].concat(), noted, paths);
    let mut all = Vec::new();
    for (n, ready) in others {
        all.push((n, run_step(&plan.steps[n], ready, &tell, config, true, sys, paths)));
    }
    for ((n, job, mut is_so), way) in waits.into_iter().zip(&begun) {
        let out = job.and_then(|job| job.end(&mut is_so));
        all.push((n, went(&plan.steps[n].runs, out).map(|_| vec![way.clone()].into())));
    }
    all.sort_by_key(|(n, _)| *n);
    let (mut done, mut failed) = (Landed::default(), None);
    for (_, landed) in all {
        match landed {
            Ok(landed) => {
                done.ways.extend(landed.ways);
                done.note = done.note.or(landed.note);
            }
            Err(why) => failed = failed.or(Some(why)),
        }
    }
    match failed {
        None => Ok(done),
        Some(why) if done.ways.is_empty() => Err(why),
        Some(why) => Err(taken_back(&why, &done.ways, sys, paths)),
    }
}

/// Takes back the steps that went through when another one failed.
fn taken_back(why: &str, ways: &[Way], sys: &dyn System, paths: &Paths) -> String {
    match roll_back(ways, sys, paths).result {
        Ok(()) if ways.iter().all(Way::goes_back) => format!("{why}. The earlier steps were undone"),
        _ => format!("{why}. Some earlier steps could not be undone"),
    }
}

/// Puts lines in the journal that are about to go in a file, with `ways` of the
/// whole plan so far.
fn note_lines(plan: &Plan, ways: &[Way], noted: &RefCell<Vec<Entry>>, paths: &Paths) -> Result<(), String> {
    let note = Entry::new(plan::new_id(), &kept_summary(plan), ways.to_vec());
    journal::record_applied(paths, note.clone(), &noted.replace(vec![note]))
}

/// What marks the lines of a step in the user's files.
fn tag(plan: &Plan, n: usize) -> String {
    format!("{}.{n}", plan.id)
}

fn with_notes<'a>(plan: &'a Plan, ready: Vec<Ready<'a>>, sys: &'a dyn System, paths: &Paths) -> Result<Applied, String> {
    let noted = RefCell::new(Vec::new());
    let done = carry_out(plan, ready, &noted, sys, paths);
    // The change has its own entry by now, or it is out of the files again.
    for note in noted.take() {
        let _ = journal::record_undone(paths, &note.id);
    }
    done
}

/// Hyprland can take a while over a change, and Makase may be killed meanwhile,
/// as when the machine is out of memory. So a line goes in the journal before it
/// goes in a file, and that entry is in `noted` until the change is through.
/// Undoing one that never got into the file changes nothing.
///
/// `ready` are the steps, when somebody has looked at them already.
fn carry_out<'a>(plan: &'a Plan, mut ready: Vec<Ready<'a>>, noted: &RefCell<Vec<Entry>>, sys: &'a dyn System, paths: &Paths) -> Result<Applied, String> {
    let mut ways: Vec<Way> = Vec::new();
    let mut note = None;
    let mut config = Config::default();
    let (mut opened, mut window, mut keep) = (false, None, None);
    let mut n = 0;
    if are_apart(&plan.steps) {
        if ready.is_empty() {
            ready = plan
                .steps
                .iter()
                .enumerate()
                .map(|(n, step)| get_ready(step, &tag(plan, n), sys, paths))
                .collect::<Result<_, _>>()?;
        }
        config.asks = plan.steps.iter().filter_map(|step| wanted(&step.action)).map(|wanted| wanted.option).collect();
        let landed = all_at_once(plan, std::mem::take(&mut ready), noted, &mut config, sys, paths)?;
        (ways, note) = (landed.ways, landed.note);
        n = plan.steps.len();
    }
    // What was read for a later step may not hold once the first one ran.
    let mut first = ready.into_iter().next();
    while n < plan.steps.len() {
        let tell = |lines: &[Way]| note_lines(plan, &[&ways, lines].concat(), noted, paths);
        let looked_at = first.take();
        let row = lines_in_a_row(&plan.steps[n..], &mut config, sys, paths);
        let steps = row.as_ref().map_or(1, Vec::len);
        // The last reload has to tell of each setting up to here.
        for option in plan.steps[..n + steps].iter().filter_map(|step| wanted(&step.action)).map(|wanted| wanted.option) {
            if !config.asks.contains(&option) {
                config.asks.push(option);
            }
        }
        let landed = match row {
            Some(lines) => match try_lines(&lines, &tell, &mut config, sys, paths).transpose() {
                Some(landed) => landed,
                // There is an older error after all, so each goes alone.
                None => continue,
            },
            // Pacman does one install at a time, and a second one fails.
            None => {
                let to_end = plan.steps[n + 1..].iter().any(|step| may_install(&step.runs));
                let step = &plan.steps[n];
                let ready = looked_at.map_or_else(|| get_ready(step, &tag(plan, n), sys, paths), Ok);
                ready.and_then(|ready| run_step(step, ready, &tell, &mut config, to_end, sys, paths))
            }
        };
        match landed {
            Ok(landed) => {
                // Two windows swap in one step, and then the second one is there
                // already. That is what the plan said, and no news.
                let is_news = |note: &String| ways.is_empty() || !note.ends_with(" already.");
                note = note.or(landed.note.filter(is_news));
                ways.extend(landed.ways);
                opened |= landed.shown;
                keep = keep.or(landed.keep);
                if let Some(app) = landed.opened {
                    opened = true;
                    let argv = plan.steps[n].runs.clone();
                    window = (plan.steps.len() == 1).then_some(Window { argv, app });
                }
                n += steps;
            }
            // A plan lands whole or not at all.
            Err(why) if n == 0 => return Err(why),
            Err(why) => {
                return Err(taken_back(&why, &ways, sys, paths));
            }
        }
    }
    let note = note.or_else(|| plan.steps.iter().find_map(|step| not_in_effect(&step.action, &config.look, sys, paths)));
    let entry = Entry {
        window,
        did: follow::kept(&plan.actions()),
        ..Entry::new(plan.id.clone(), &kept_summary(plan), ways)
    };
    Ok(Applied {
        summary: plan.summary.clone(),
        undoable: record(entry, &[], sys, paths)?,
        note,
        opened,
        keep,
    })
}

/// Gives the text box its key. In one write `line` goes in and the lines `gone`
/// go out. With `over` that is for good: `makase undo` steps over it, and those
/// older changes are given up. Returns what the user should know about it.
pub fn give_key(keys: &str, line: Option<&str>, gone: &[&Place], over: Option<&[Entry]>, sys: &dyn System, paths: &Paths) -> Result<Option<String>, String> {
    let id = plan::new_id();
    let mut edits: Vec<LineEdit> = line.iter().map(|line| new_line(paths.bindings(), line, &format!("{id}.0"))).collect();
    edits.extend(gone_lines(gone, paths));
    let Landed { mut ways, note, .. } = edit_lines(&edits, &|_| Ok(()), &mut Config::default(), sys, paths)?;
    if over.is_none() {
        note_does(&mut ways, keys, sys);
    }
    let entry = Entry {
        setup: over.is_some(),
        ..Entry::new(id, &format!("Bind {keys} to Makase"), ways)
    };
    record(entry, over.unwrap_or_default(), sys, paths)?;
    Ok(note)
}

/// Notes what the keys that the box left do now. Undo asks again before it takes
/// one back. Hyprland gets a moment to read its files. When the list never has
/// the box on `keys`, it says nothing about the others either.
fn note_does(ways: &mut [Way], keys: &str, sys: &dyn System) {
    let left = |way: &Way| match &way.undo {
        Undo::Line(edit) if edit.under.is_some() => bind::own_line(edit.line.as_deref()?)?.box_key().map(String::from),
        _ => None,
    };
    if ways.iter().all(|way| left(way).is_none()) {
        return;
    }
    let lists = [0, 60, 200].into_iter().filter_map(|wait| {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        plan::keys_now(sys).ok()
    });
    let Some(list) = lists.into_iter().find(|list| bind::conflicts(list, keys) == ["Makase"]) else {
        return;
    };
    for step in ways {
        let does = left(step).map(|key| bind::conflicts(&list, &key));
        if let Undo::Line(edit) = &mut step.undo {
            edit.does = does;
        }
    }
}

/// The edits that take out these lines, which setup wrote.
pub fn gone_lines(places: &[&Place], paths: &Paths) -> Vec<LineEdit> {
    let gone = |place: &&Place| LineEdit {
        path: paths.bindings(),
        marker: place.setups.unwrap_or_default().into(),
        wrote: Some(place.text.trim().into()),
        ..Default::default()
    };
    places.iter().map(gone).collect()
}

/// Notes a change that was made, for undo, and gives up the ones in `over`.
/// Returns whether undo can reverse it.
fn record(entry: Entry, over: &[Entry], sys: &dyn System, paths: &Paths) -> Result<bool, String> {
    let ways = entry.ways();
    let undoable = !ways.is_empty() && ways.iter().all(Way::goes_back);
    let Err(why) = journal::record_applied(paths, entry, over) else {
        return Ok(undoable);
    };
    // A change nobody can undo later is taken back now. One that cannot
    // be taken back has happened, and is not reported as a failure.
    if !undoable {
        return Ok(false);
    }
    Err(match roll_back(&ways, sys, paths).result {
        Ok(()) => format!("{why}. The change was undone"),
        Err(_) => format!("{why}. The change was made and cannot be undone from here"),
    })
}

/// How often an undo may fail in a row before undo goes on to the change before
/// it. A busy desktop may do it the next time. An old theme that was deleted
/// never comes back, and it must not be in the way for good.
const UNDO_TRIES: usize = 3;

/// A summary as part of a sentence. One of several steps has a line for each.
fn quoted(summary: &str) -> String {
    format!("\"{}\"", summary.replace('\n', ", "))
}

/// Two sentences, where the first may end in a period of its own.
fn and_then(one: &str, other: &str) -> String {
    format!("{}. {other}", one.trim_end_matches('.'))
}

/// Whether this command installs the app when it is not there.
fn may_install(argv: &[String]) -> bool {
    argv.first().is_some_and(|word| word == "default")
}

/// Whether Omarchy says that `argv`, which went on in a window, did not make its
/// app the default. The user called the install off, or it is not through yet.
fn not_made(argv: &[String], sys: &dyn System) -> bool {
    let [_, _, app] = argv else { return false };
    // Omarchy answers with the name of the program.
    let program = match app.as_str() {
        "zed" => "zeditor",
        "sublime_text" => "subl",
        same => same,
    };
    let other = |now: String| !["", app, program].contains(&now.trim());
    may_install(argv) && omarchy(sys, &argv[..2]).is_ok_and(other)
}

/// The command that would bring back the value there is now, for a change that
/// undo takes back by its value. It reads the value the way it was read before
/// the change, so the two can be compared.
fn back_to_now(ways: &[Way], sys: &dyn System, paths: &Paths) -> Option<Undo> {
    let [Way {
        undo: Undo::Run { argv },
        back: Back::Same,
    }] = ways
    else {
        return None;
    };
    let rule = policy::find(argv)?;
    let reads = matches!(rule.revert, Revert::ProbeSelf | Revert::ProbeLabel(_) | Revert::Probe(_) | Revert::Background);
    let now = reads.then(|| revert_for(rule, argv, None, sys, paths))?;
    (now != Undo::None).then_some(now)
}

/// A setting that undo puts back by its value, where in the change it is, and the
/// value it had if that can be told.
struct Held {
    key: &'static str,
    at: std::ops::RangeInclusive<usize>,
    was: Option<String>,
}

/// An exact volume and the gaps of the windows, which undo puts back whatever they
/// are by then.
fn held(undo: &[Undo]) -> Vec<Held> {
    let to_zero = words(&["audio", "output", "volume", "-100"]);
    let one = |at: usize| match &undo[at] {
        Undo::Run { argv } if *argv == to_zero => {
            let level = match at.checked_sub(1).map(|at| &undo[at]) {
                Some(Undo::Run { argv: then }) => settings::volume_set_by(argv, then),
                _ => None,
            };
            Some(Held {
                key: "audio.volume",
                at: at - usize::from(level.is_some())..=at,
                was: Some(format!("{}%", level.unwrap_or(0))),
            })
        }
        Undo::Line(edit) => {
            let key = ["general.gaps_in", "general.gaps_out"].into_iter().find(|key| edit.marker == settings::mark(key))?;
            Some(Held { key, at: at..=at, was: None })
        }
        _ => None,
    };
    (0..undo.len()).filter_map(one).collect()
}

/// Takes out of `ways` what is no longer as the change left it, and says so. Back at
/// the old volume there is nothing to lose. True if there was any.
///
/// A gap may be set in another line of the file, by a key or by the theme. Hyprland
/// tells the one that counts.
fn leave_what_was_set_since(entry: &Entry, ways: &mut [Way], sys: &dyn System, paths: &Paths) -> bool {
    let mut is_changed = false;
    for held in held(&entry.undo) {
        let left = entry.held.iter().find(|(key, _)| key == held.key).map(|(_, left)| left);
        let now = left.and_then(|_| settings::now(settings::find(held.key)?, sys, paths));
        let (Some(left), Some(now)) = (left, now) else { continue };
        if *left == now || held.was.is_some_and(|was| was == now) {
            continue;
        }
        let says = match held.key {
            "audio.volume" => "The volume was changed since, so it stays as it is",
            _ => "The gaps were changed since, so they stay as they are",
        };
        ways[held.at].fill(Back::Nothing { says: says.into() }.into());
        is_changed = true;
    }
    is_changed
}

/// Notes the value a change has led to, so that undo can tell whether somebody
/// set another one since. The box has its answer by then, and nobody waits.
pub fn note_value(id: &str, sys: &dyn System, paths: &Paths) {
    let Some(entry) = journal::changes(paths).pop().filter(|entry| entry.id == id) else {
        return;
    };
    let now = |held: Held| Some((held.key.to_string(), settings::now(settings::find(held.key)?, sys, paths)?));
    let now: Vec<_> = held(&entry.undo).into_iter().filter_map(now).collect();
    if !now.is_empty() {
        let _ = journal::record_held(paths, id, now);
    }
    if let Some(now) = back_to_now(&entry.ways(), sys, paths).filter(|now| *now != entry.undo[0]) {
        let _ = journal::record_became(paths, id, now);
    }
}

/// Why parts of a change are still there after undo, one sentence each.
fn what_stays(ways: &[Way]) -> Vec<&str> {
    let mut all: Vec<&str> = ways.iter().filter_map(Way::says).collect();
    all.dedup();
    if ways.iter().any(|way| !way.goes_back() && way.says().is_none()) {
        all.push("One part of it has no automatic undo");
    }
    all
}

/// Reverses the most recent change and returns its summary. For one that leaves
/// nothing to take back, the error says so. The user meant that one, so undo does
/// not go on to an older change before it is asked again.
///
/// A change whose undo keeps failing is still tried first every time. Only when
/// it fails again is the one before it undone. Once any of that one is, the
/// failed one is given up: its old value would be the wrong one by then.
pub fn undo(sys: &dyn System, paths: &Paths) -> Result<String, String> {
    let mut changes = journal::changes(paths);
    let mut stuck: Vec<Entry> = Vec::new();
    let mut first_error = None;
    while let Some(entry) = changes.pop() {
        if let Some(window) = entry.window.as_ref().filter(|window| not_made(&window.argv, sys)) {
            // The change before it is older than the one the user thinks of.
            if sys.is_open(&window.app) {
                return Err(format!(
                    "{} is not made yet, and its window is still open. Close that window to call it off",
                    quoted(&entry.summary)
                ));
            }
            continue;
        }
        let mut ways = entry.ways();
        let mut is_changed = false;
        // At the old value there is nothing to lose, and undo says that it is done.
        if let Some(became) = &entry.became {
            if back_to_now(&ways, sys, paths).is_some_and(|now| now != *became && now != entry.undo[0]) {
                let says = "That was changed since, so it stays as it is".into();
                ways = vec![Back::Nothing { says }.into()];
                is_changed = true;
            }
        }
        is_changed |= leave_what_was_set_since(&entry, &mut ways, sys, paths);
        for way in &mut ways {
            let changed = screen::changed_since(&way.back, sys)
                .or_else(|| outside::changed_since(&way.back, sys))
                .or_else(|| style::changed_since(&way.back, sys, paths));
            if let Some(says) = changed.or_else(|| timers::is_gone(&way.back, sys)) {
                *way = Back::Nothing { says }.into();
                is_changed = true;
            }
        }
        if !ways.iter().any(Way::goes_back) {
            // Step past it so the next undo reaches the change before.
            journal::record_undone(paths, &entry.id)?;
            let says = ways.iter().any(|way| way.says().is_some()).then(|| what_stays(&ways));
            let says = says.and_then(|all| all.into_iter().map(String::from).reduce(|said, more| and_then(&said, &more)));
            let says = says.map(|says| {
                if is_changed {
                    and_then(&says, "Type undo once more for the change before it")
                } else {
                    says
                }
            });
            return Err(says.unwrap_or_else(|| format!("{} has no automatic undo", quoted(&entry.summary))));
        }
        if let Some(says) = screen::is_over(&entry.back, sys, paths) {
            journal::record_undone(paths, &entry.id)?;
            return Err(says.into());
        }
        let RolledBack { left, result } = roll_back(&ways, sys, paths);
        let got_further = ways[left..].iter().any(Way::goes_back);
        let passed = if got_further { stuck.as_slice() } else { &[] };
        let past = |said: String| {
            let all = passed.iter().map(|gone| format!("{} could not be undone and is passed over", quoted(&gone.summary)));
            all.fold(said, |said, more| and_then(&said, &more))
        };
        let Err(why) = result else {
            journal::record_tried(paths, &entry.id, 0, passed)?;
            let said = what_stays(&ways).into_iter().fold(entry.summary, |said, more| and_then(&said, more));
            return Ok(past(said));
        };
        if why == hypr::GONE {
            // It never comes back, so what was done to it is settled.
            let left = left - 1;
            journal::record_tried(paths, &entry.id, left, passed)?;
            return Err(past(why));
        }
        if entry.failed >= UNDO_TRIES && !got_further {
            first_error.get_or_insert(why);
            stuck.push(entry);
            continue;
        }
        // What was undone stays undone. The next undo carries on from here,
        // so a switch that was flipped back is not flipped a second time.
        if let Err(unnoted) = journal::record_tried(paths, &entry.id, left, passed) {
            return Err(and_then(&why, &unnoted));
        }
        return Err(match changes.last() {
            Some(before) if entry.failed + 1 == UNDO_TRIES && !got_further => {
                let next = format!("If it fails once more, undo goes on to the change before it, {}", quoted(&before.summary));
                and_then(&why, &next)
            }
            _ => past(why),
        });
    }
    Err(first_error.unwrap_or_else(|| "there is nothing to undo".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::BindTarget;
    use crate::catalog::{tests::FIXTURE, Catalog};
    use crate::plan::{build, Outcome};
    use crate::system::fake::{temp_paths, FakeSystem, RELOAD};
    use crate::system::{Job, News, Paths, RealSystem};

    fn plan_on(json: &str, id: &str, actions: &[Action], sys: &FakeSystem, paths: &Paths) -> Plan {
        let catalog = Catalog::from_json(json).unwrap();
        match build(id, actions, &catalog, sys, paths).unwrap() {
            Outcome::Plan(p) => p,
            other => panic!("expected a plan, got {other:?}"),
        }
    }

    fn plan_for(id: &str, action: Action, sys: &FakeSystem) -> Plan {
        plan_on(FIXTURE, id, &[action], sys, &temp_paths())
    }

    /// Planned against the command list of a real Omarchy 4.5.0.
    fn plan_45(id: &str, actions: &[Action], sys: &FakeSystem, paths: &Paths) -> Plan {
        plan_on(include_str!("../tests/fixtures/commands-4.5.0.json"), id, actions, sys, paths)
    }

    fn set(key: &str, to: &str) -> Action {
        Action::Set { key: key.into(), to: to.into() }
    }

    fn read(path: std::path::PathBuf) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    fn cmd(s: &str) -> Action {
        Action::Cmd {
            argv: s.split_whitespace().map(String::from).collect(),
        }
    }

    fn deed(card: &str) -> Action {
        Action::Do {
            card: card.into(),
            with: Vec::new(),
            on: None,
        }
    }

    /// A desktop whose test switch is flat, and does not say how it is after that.
    fn with_switch() -> (FakeSystem, Paths) {
        let sys = FakeSystem::default();
        sys.reply("test state", "flat\n").reply("omarchy theme current", "Old\n");
        (sys, temp_paths())
    }

    fn last_call(sys: &FakeSystem) -> String {
        sys.calls.borrow().last().unwrap().clone()
    }

    /// Notes a change as if it had been made.
    fn note_change(id: &str, ways: Vec<Way>, paths: &Paths) {
        journal::record_applied(paths, Entry::new(id.into(), &format!("Change {id}"), ways), &[]).unwrap();
    }

    fn nothing(says: &str) -> Way {
        Back::Nothing { says: says.into() }.into()
    }

    #[test]
    fn a_deed_is_carried_out_and_goes_back() {
        let (sys, paths) = with_switch();
        let done = apply(&plan_45("ab12", &[deed("test.flip")], &sys, &paths), &sys, &paths).unwrap();
        assert!(done.undoable && !done.opened);
        // How it was is read right before the change.
        assert!(sys.calls.borrow().ends_with(&words(&["test state", "test flip"])), "{:?}", sys.calls.borrow());
        let journal = read(paths.journal());
        assert!(
            journal.contains(r#""undo":[{"kind":"none"}],"back":[{"kind":"deed","owner":"test","what":"flip","on":null,"was":{"state":"flat"}}]"#),
            "{journal}"
        );
        assert_eq!(undo(&sys, &paths).unwrap(), "Flip the test switch");
        assert_eq!(last_call(&sys), "test back flat");
        assert_eq!(undo(&sys, &paths).unwrap_err(), "there is nothing to undo");

        // A change without a deed is written as before.
        apply(&plan_45("ab13", &[cmd("theme set nord")], &sys, &paths), &sys, &paths).unwrap();
        assert!(!read(paths.journal()).lines().last().unwrap().contains("back"));
        // One without a way back says so.
        assert!(!apply(&plan_45("ab14", &[deed("test.lose")], &sys, &paths), &sys, &paths).unwrap().undoable);
        assert_eq!(undo(&sys, &paths).unwrap_err(), "\"Lose the test switch\" has no automatic undo");
        sys.fail("test lose", "no");
        let why = apply(&plan_45("ab15", &[deed("test.lose")], &sys, &paths), &sys, &paths);
        assert_eq!(why.err().as_deref(), Some("no"));
        assert_eq!(undo(&sys, &paths).unwrap(), "Set the theme to nord");
    }

    #[test]
    fn a_switch_that_is_back_already_is_not_flipped() {
        let (sys, paths) = with_switch();
        let light = |on: &str| sys.reply("omarchy toggle nightlight --status", &format!("{{\"enabled\": {on}}}"));
        for (now, flips) in [("false", 1), ("true", 2)] {
            light("false");
            let before = times(&sys, "omarchy toggle nightlight");
            apply(&plan_45("s1", &[cmd("toggle nightlight on")], &sys, &paths), &sys, &paths).unwrap();
            // A release before this one reads the first list, and flips it.
            let journal = read(paths.journal());
            assert!(
                journal.contains(r#""undo":[{"kind":"run","argv":["toggle","nightlight"]}],"back":[{"kind":"deed","owner":"outside","what":"switch""#),
                "{journal}"
            );
            // A key of Omarchy's turned it, or it is as Makase left it.
            light(now);
            undo(&sys, &paths).unwrap();
            assert_eq!(times(&sys, "omarchy toggle nightlight") - before, flips, "{now}");
        }
    }

    #[test]
    fn undo_goes_past_a_window_that_closed() {
        let (sys, paths) = with_switch();
        let of_window = |address: &str| -> Way {
            Back::Deed {
                owner: Owner::Window.name().into(),
                what: "was".into(),
                on: serde_json::from_value(serde_json::json!({ "address": address, "pid": 1, "class": "foot" })).unwrap(),
                was: serde_json::json!({ "full": 0 }),
            }
            .into()
        };
        sys.reply("hypr j/clients", "[]");
        let theme = || {
            Way::from(Undo::Run {
                argv: words(&["theme", "set", "Old"]),
            })
        };
        note_change("w1", vec![theme()], &paths);
        note_change("w2", vec![theme(), of_window("0x1")], &paths);
        note_change("w3", vec![of_window("0x2")], &paths);
        // It is said once for each, and nothing else of the change is lost.
        assert_eq!(undo(&sys, &paths).unwrap_err(), hypr::GONE);
        assert_eq!(undo(&sys, &paths).unwrap_err(), hypr::GONE);
        assert_eq!(undo(&sys, &paths).unwrap(), "Change w2");
        assert_eq!(undo(&sys, &paths).unwrap(), "Change w1");
    }

    #[test]
    fn what_is_known_only_after_it_ran_is_the_way_back() {
        let (before, after) = (Back::Nothing { says: "before".into() }, Back::Nothing { says: "after".into() });
        let ran = |back: Option<Back>| did(Done { back, ..Default::default() }, before.clone()).ways;
        assert_eq!((ran(None), ran(Some(after.clone()))), (vec![before.clone().into()], vec![after.into()]));
    }

    #[test]
    fn a_list_that_fails_half_way_goes_back_through_both_lists() {
        let (sys, paths) = with_switch();
        sys.fail("omarchy toggle nightlight", "no lamp");
        let three = [cmd("theme set nord"), deed("test.flip"), cmd("toggle nightlight")];
        let why = apply(&plan_45("f1", &three, &sys, &paths), &sys, &paths).err().unwrap();
        assert!(why.ends_with("no lamp. The earlier steps were undone"), "{why}");
        let calls = sys.calls.borrow().clone();
        assert!(calls.ends_with(&words(&["test back flat", "omarchy theme set Old"])), "{calls:?}");
        assert!(journal::last_change(&paths).is_none());
        // One of them has no way back, and the others still go back.
        let three = [deed("test.stuck"), deed("test.flip"), cmd("toggle nightlight")];
        let why = apply(&plan_45("f2", &three, &sys, &paths), &sys, &paths).err().unwrap();
        assert!(why.ends_with("no lamp. Some earlier steps could not be undone"), "{why}");
        assert_eq!(last_call(&sys), "test back flat");
    }

    #[test]
    fn no_way_back_runs_nothing() {
        let (sys, paths) = with_switch();
        sys.reply("omarchy bar position", "no idea\n");
        for action in [deed("test.stuck"), cmd("brightness display 30%"), cmd("bar position bottom"), set("audio.volume", "40%")] {
            let plan = plan_45("n1", std::slice::from_ref(&action), &sys, &paths);
            let before = sys.calls.borrow().len();
            assert!(apply_unread(&plan, &sys, &paths).unwrap().is_none(), "{action:?}");
            // Only questions were asked.
            let asked = sys.calls.borrow()[before..].to_vec();
            for change in ["test stick", "omarchy brightness display 30%", "omarchy bar position bottom"] {
                assert!(!asked.iter().any(|call| call == change), "{asked:?}");
            }
            assert!(!asked.iter().any(|call| call.contains("volume -") || call.contains("volume +")), "{asked:?}");
            assert!(journal::last_change(&paths).is_none());
            // With a plan that was read it runs as before.
            assert!(!apply(&plan, &sys, &paths).unwrap().undoable);
            assert_eq!(journal::changes(&paths).len(), 1);
            assert!(undo(&sys, &paths).is_err());
        }

        // What can go back runs, and so does what loses nothing.
        for (id, action) in [("y1", deed("test.flip")), ("y2", cmd("brightness display +10%")), ("y3", cmd("theme set nord"))] {
            let plan = plan_45(id, &[action], &sys, &paths);
            assert!(apply_unread(&plan, &sys, &paths).unwrap().unwrap().undoable, "{id}");
        }
        let plan = plan_45("y4", &[cmd("audio output switch")], &sys, &paths);
        assert!(!apply_unread(&plan, &sys, &paths).unwrap().unwrap().undoable);
        // The old value is read once.
        assert_eq!(times(&sys, "omarchy theme current"), 1);
    }

    #[test]
    fn a_later_step_reads_its_old_value_once_the_first_one_ran() {
        let (sys, paths) = with_switch();
        let two = [cmd("toggle nightlight"), cmd("theme set nord")];
        apply_unread(&plan_45("r1", &two, &sys, &paths), &sys, &paths).unwrap().unwrap();
        let calls = sys.calls.borrow().clone();
        assert!(
            calls.ends_with(&words(&["omarchy toggle nightlight", "omarchy theme current", "omarchy theme set nord"])),
            "{calls:?}"
        );
        undo(&sys, &paths).unwrap();
        let calls = sys.calls.borrow().clone();
        assert!(calls.ends_with(&words(&["omarchy theme set Old", "omarchy toggle nightlight"])), "{calls:?}");

        // Settings in a row go in one write. What was looked at for the first is
        // not taken for the step after them.
        std::fs::write(paths.hypr_dir.join("looknfeel.lua"), "").unwrap();
        let three = [set("general.gaps_in", "4"), set("general.border_size", "3"), cmd("theme set gruvbox")];
        apply_unread(&plan_45("r2", &three, &sys, &paths), &sys, &paths).unwrap().unwrap();
        assert!(sys.ran("omarchy theme set gruvbox"));
    }

    #[test]
    fn undo_says_why_it_stops() {
        let (sys, paths) = with_switch();
        apply(&plan_45("u1", &[cmd("theme set nord")], &sys, &paths), &sys, &paths).unwrap();
        let opened = "Opening Firefox cannot be undone. Close it with SUPER + W.";
        note_change("u2", vec![nothing(opened)], &paths);
        let before = sys.calls.borrow().len();
        assert_eq!(undo(&sys, &paths).unwrap_err(), opened);
        // Not the older change, which the user did not mean.
        assert_eq!(sys.calls.borrow().len(), before);

        // In a list the rest goes back.
        let flip = |state: &str| -> Way {
            let was = serde_json::json!({ "state": state });
            let (owner, what) = ("test".to_string(), "flip".to_string());
            Back::Deed { owner, what, on: None, was }.into()
        };
        note_change("u3", vec![flip("flat"), nothing(opened), Undo::None.into()], &paths);
        assert_eq!(undo(&sys, &paths).unwrap(), format!("Change u3. {opened} One part of it has no automatic undo"));
        assert_eq!(last_call(&sys), "test back flat");
        note_change("u4", vec![Undo::None.into(), nothing(opened), nothing("The song went on.")], &paths);
        let said = undo(&sys, &paths).unwrap_err();
        assert_eq!(said, format!("{opened} The song went on. One part of it has no automatic undo"));
    }

    #[test]
    fn a_search_and_an_address_are_not_kept() {
        let (sys, paths) = with_switch();
        sys.reply("hypr j/clients", "[]");
        let opens = |card: &str, with: &str| Action::Do {
            card: card.into(),
            with: words(&[with]),
            on: None,
        };
        let asked = [
            ("k1", vec![opens("open.search", "a rash on my arm")], "Search the web for something"),
            ("k2", vec![opens("open.address", "https://example.org/private")], "Open an address"),
            (
                "k3",
                vec![cmd("theme set nord"), opens("open.videos", "a rash on my arm")],
                "Set the theme to nord\nSearch YouTube for something",
            ),
        ];
        for (id, actions, kept) in asked {
            let plan = plan_45(id, &actions, &sys, &paths);
            let done = apply(&plan, &sys, &paths).unwrap();
            // The user reads it in full.
            assert_eq!(done.summary, plan.summary);
            assert!(done.opened && !done.undoable);
            assert_eq!(journal::last_change(&paths).unwrap().summary, kept);
        }
        let journal = read(paths.journal());
        assert!(!journal.contains("rash") && !journal.contains("example.org"), "{journal}");
    }

    #[test]
    fn the_next_undo_goes_on() {
        let (sys, paths) = with_switch();
        apply(&plan_45("g1", &[cmd("theme set nord")], &sys, &paths), &sys, &paths).unwrap();
        note_change("g2", vec![nothing("Opening Firefox cannot be undone.")], &paths);
        // An owner from a newer Makase.
        let (owner, what) = ("robot".to_string(), "arm".to_string());
        let was = serde_json::json!(1);
        note_change("g3", vec![Back::Deed { owner, what, on: None, was }.into(), Back::Unknown.into()], &paths);
        assert_eq!(undo(&sys, &paths).unwrap_err(), "\"Change g3\" has no automatic undo");
        assert!(undo(&sys, &paths).unwrap_err().starts_with("Opening Firefox"));
        assert_eq!(undo(&sys, &paths).unwrap(), "Set the theme to nord");
        assert_eq!(last_call(&sys), "omarchy theme set Old");
        assert_eq!(undo(&sys, &paths).unwrap_err(), "there is nothing to undo");
    }

    #[test]
    fn undo_runs_nothing_for_a_way_back_it_does_not_know() {
        let (sys, paths) = with_switch();
        let run = |line: &str| Undo::Run {
            argv: line.split(' ').map(String::from).collect(),
        };
        let robot = Back::Deed {
            owner: "robot".into(),
            what: "arm".into(),
            on: None,
            was: serde_json::json!(1),
        };
        // A newer Makase may have put something in both lists.
        let both = |line: &str, back: Back| Way { undo: run(line), back };
        let ways = vec![
            run("toggle nightlight").into(),
            both("theme set nord", Back::Unknown),
            both("bar position top", Back::None),
            both("dock position left", nothing("The dock stays.").back),
            both("bar position left", robot),
        ];
        note_change("k1", ways, &paths);
        let said = undo(&sys, &paths).unwrap();
        assert_eq!(said, "Change k1. The dock stays. One part of it has no automatic undo");
        assert_eq!(*sys.calls.borrow(), ["omarchy toggle nightlight"]);
        // Nor does it take half of an exact volume for a whole one.
        sys.calls.borrow_mut().clear();
        note_change("k2", vec![both("audio output volume +40", Back::Unknown), run("audio output volume -100").into()], &paths);
        undo(&sys, &paths).unwrap();
        assert_eq!(*sys.calls.borrow(), ["omarchy audio output volume -100"]);
    }

    #[test]
    fn a_deed_that_does_not_go_back_is_tried_again_from_there() {
        let (sys, paths) = with_switch();
        sys.fail("test back flat", "stuck");
        let two = [deed("test.flip"), cmd("toggle nightlight")];
        apply(&plan_45("h1", &two, &sys, &paths), &sys, &paths).unwrap();
        for _ in 0..2 {
            assert_eq!(undo(&sys, &paths).unwrap_err(), "stuck");
        }
        assert_eq!(times(&sys, "omarchy toggle nightlight"), 2);
        sys.reply("test back flat", "");
        assert_eq!(undo(&sys, &paths).unwrap(), "Flip the test switch\nToggle the night light");
        assert_eq!(undo(&sys, &paths).unwrap_err(), "there is nothing to undo");
    }

    #[test]
    fn a_setting_that_was_there_already_stays_after_undo() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let look = paths.hypr_dir.join("looknfeel.lua");
        let old = "-- mine\nhl.config({ general = { gaps_in = 12 } }) -- makase:set:general.gaps_in\n";
        std::fs::write(&look, old).unwrap();
        let settings = [set("general.gaps_in", "12"), set("general.gaps_out", "12")];
        apply(&plan_45("s1", &settings, &sys, &paths), &sys, &paths).unwrap();
        assert!(read(look.clone()).contains("gaps_out = 12"));
        undo(&sys, &paths).unwrap();
        assert_eq!(read(look), old);
    }

    #[cfg(unix)]
    #[test]
    fn two_names_for_one_file_are_one_file() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let (look, input) = (paths.hypr_dir.join("looknfeel.lua"), paths.hypr_dir.join("input.lua"));
        std::fs::write(&look, "-- mine\n").unwrap();
        let _ = std::fs::remove_file(&input);
        std::os::unix::fs::symlink(&look, &input).unwrap();
        let settings = [set("general.gaps_in", "12"), set("input.sensitivity", "0.5")];
        apply(&plan_45("l1", &settings, &sys, &paths), &sys, &paths).unwrap();
        let text = read(look.clone());
        assert!(text.contains("gaps_in = 12") && text.contains("sensitivity = 0.5"), "{text}");
        undo(&sys, &paths).unwrap();
        assert_eq!(read(look), "-- mine\n");
    }

    #[test]
    fn theme_change_remembers_the_old_theme() {
        let sys = FakeSystem::default();
        sys.reply("omarchy theme current", "Tokyo Night\n");
        let paths = temp_paths();
        let done = apply(&plan_for("a1", cmd("theme set nord"), &sys), &sys, &paths).unwrap();
        assert!(done.undoable);
        assert!(sys.ran("omarchy theme set nord"));

        assert_eq!(undo(&sys, &paths).unwrap(), "Set the theme to nord");
        assert!(sys.ran("omarchy theme set Tokyo Night"));
        assert_eq!(undo(&sys, &paths).unwrap_err(), "there is nothing to undo");
    }

    #[test]
    fn a_setting_that_did_not_take_is_said_so() {
        let paths = temp_paths();
        std::fs::write(paths.hypr_dir.join("looknfeel.lua"), "").unwrap();
        let reads = |sys: &FakeSystem, n: u32| {
            sys.reply(
                "hyprctl getoption general:border_size -j",
                &format!("{{\"option\":\"general:border_size\",\"int\":{n},\"set\":true}}"),
            );
        };
        let sys = FakeSystem::default();
        reads(&sys, 3);
        let plan = plan_45("b1", &[set("general.border_size", "3")], &sys, &paths);
        assert_eq!(apply(&plan, &sys, &paths).unwrap().note, None);
        reads(&sys, 2);
        let note = apply(&plan, &sys, &paths).unwrap().note.unwrap();
        assert!(note.starts_with("Window border width still reads 2"), "{note}");
        // The switch for no gaps wins over any size of them.
        sys.reply("hyprctl getoption general:gaps_in -j", "{\"option\":\"general:gaps_in\",\"css\":\"0 0 0 0\",\"set\":true}");
        let plan = plan_45("b2", &[set("general.gaps_in", "5")], &sys, &paths);
        assert!(apply(&plan, &sys, &paths).unwrap().note.unwrap().contains("turn on the gaps"));
    }

    /// What Hyprland 0.57 says to a reload with two options after it.
    const JOINT: &str = "ok\n\n\n\n\n\n\n{\"option\": \"general:border_size\", \"int\": 3, \"set\": true }\n\n\n{\"option\": \"decoration:rounding\", \"int\": 8, \"set\": true }";

    #[test]
    fn the_look_is_in_the_reload() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        std::fs::write(paths.hypr_dir.join("looknfeel.lua"), "").unwrap();
        let two = plan_45("j1", &[set("general.border_size", "3"), set("decoration.rounding", "8")], &sys, &paths);
        let joint = format!("{RELOAD} ; j/getoption general:border_size ; j/getoption decoration:rounding");
        let asked = || sys.calls.borrow().iter().filter(|call| call.contains("getoption")).cloned().collect::<Vec<_>>();
        let run = |said: &str| {
            sys.reply(&joint, said);
            sys.calls.borrow_mut().clear();
            apply(&two, &sys, &paths).unwrap().note
        };
        assert_eq!(run(JOINT), None);
        assert_eq!((asked(), times(&sys, RELOAD)), (vec![joint.clone()], 0));
        // Another file sets it as well.
        let note = run(&JOINT.replace("\"int\": 8", "\"int\": 2")).unwrap();
        assert!(note.contains(" still reads 2"), "{note}");
        assert_eq!((asked().len(), times(&sys, &joint)), (1, 1));
        // An option it has no answer for is asked for alone, as before.
        sys.reply("hyprctl getoption decoration:rounding -j", "{\"option\":\"decoration:rounding\",\"int\":8}");
        assert_eq!(
            run(&JOINT.replace("{\"option\": \"decoration:rounding\", \"int\": 8, \"set\": true }", "no such option")),
            None
        );
        assert_eq!((asked().len(), times(&sys, RELOAD)), (2, 0));
        // An error comes out of it as from a plain reload.
        sys.reply(&joint, &JOINT.replacen("ok\n\n\n", "ok\n\n\nlooknfeel.lua:1: no\n\n\n\nmore", 1));
        std::fs::write(paths.hypr_dir.join("looknfeel.lua"), "").unwrap();
        let why = apply(&two, &sys, &paths).err().unwrap();
        assert!(why.contains("looknfeel.lua:1: no") && why.contains("more") && !why.contains("option"), "{why}");

        // When it cannot be taken apart, the old way is there.
        sys.reply("hyprctl getoption general:border_size -j", "{\"option\":\"general:border_size\",\"int\":3}");
        for broken in [
            "ok\n\n\n\n",
            "ok\n\n\n\n\n\n\n{\"option\": \"a\"}\n\n\n{\"option\": \"b\"}",
            "ok\n\n\n\n\n\n\n{\"opt\n\n\nion\": 1}",
        ] {
            assert_eq!(run(broken), None, "{broken}");
            assert_eq!((asked().len(), times(&sys, RELOAD)), (3, 1), "{broken}");
        }
    }

    #[test]
    fn a_command_after_the_reload_makes_the_look_an_old_one() {
        let (sys, paths) = with_switch();
        std::fs::write(paths.hypr_dir.join("looknfeel.lua"), "").unwrap();
        let border = |n: u32| sys.reply("hyprctl getoption general:border_size -j", &format!("{{\"option\":\"general:border_size\",\"int\":{n}}}"));
        border(3);
        let asks = |id: &str, steps: &[Action]| {
            sys.calls.borrow_mut().clear();
            assert_eq!(apply(&plan_45(id, steps, &sys, &paths), &sys, &paths).unwrap().note, None);
            times(&sys, "hyprctl getoption general:border_size -j")
        };
        // The plan itself asks once.
        let plain = asks("o1", &[set("general.border_size", "3")]);
        assert_eq!(asks("o2", &[set("general.border_size", "3"), cmd("theme set nord")]), plain + 1);
        assert_eq!(asks("o3", &[cmd("theme set nord"), set("general.border_size", "3")]), plain);
        // The reload of the last setting tells of the ones before it as well.
        let three = [set("general.border_size", "3"), cmd("theme set nord"), set("decoration.rounding", "8")];
        apply(&plan_45("o4", &three, &sys, &paths), &sys, &paths).unwrap();
        let joint = format!("{RELOAD} ; j/getoption general:border_size ; j/getoption decoration:rounding");
        assert_eq!(times(&sys, &joint), 1);
    }

    #[test]
    fn a_volume_step_at_an_end_goes_back_to_the_level_it_had() {
        for (level, step, back) in [
            ("0.98", "raise", "-2"),
            ("1.00", "raise", "+0"),
            ("1.20", "raise", "+20"),
            ("0.03", "lower", "+3"),
            ("0.00", "lower", "+0"),
            ("0.50", "raise", "-5"),
            ("0.50", "lower", "+5"),
            // Nobody says how loud it is.
            ("?", "raise", "lower"),
        ] {
            let (sys, paths) = (FakeSystem::default(), temp_paths());
            sys.reply("wpctl get-volume @DEFAULT_AUDIO_SINK@", &format!("Volume: {level}\n"));
            let plan = plan_45("v1", &[cmd(&format!("audio output volume {step}"))], &sys, &paths);
            assert!(apply(&plan, &sys, &paths).unwrap().undoable);
            undo(&sys, &paths).unwrap();
            assert_eq!(last_call(&sys), format!("omarchy audio output volume {back}"), "{level} {step}");
        }
    }

    /// Undo said "Reversed" for a reminder that was not there any more.
    #[test]
    fn undo_says_that_a_timer_is_gone() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let list = "systemctl --user list-timers --all --output=json omarchy-reminder-20m-7.timer";
        sys.reply(list, "[]");
        let was = serde_json::json!({ "unit": "omarchy-reminder-20m-7", "was": { "unit": "omarchy-reminder-10m-5", "message": "tea", "minutes": 10, "at": journal::now() + 500 } });
        let back = Back::Deed {
            owner: "timer".into(),
            what: "reminder".into(),
            on: None,
            was,
        };
        journal::record_applied(&paths, Entry::new("t1".into(), "Add 10 minutes to \"tea\"", vec![back.into()]), &[]).unwrap();
        let why = "That reminder is not set any more. Type undo once more for the change before it";
        assert_eq!(undo(&sys, &paths).unwrap_err(), why);
        assert_eq!(undo(&sys, &paths).unwrap_err(), "there is nothing to undo");
    }

    #[test]
    fn a_reminder_that_was_just_set_goes_out_again() {
        let set = |ids: &[u64]| {
            let rows: Vec<_> = ids
                .iter()
                .map(|id| serde_json::json!({ "unit": format!("omarchy-reminder-20m-{id}.timer"), "next": (id + 1200) * 1_000_000 }))
                .collect();
            serde_json::to_string(&rows).unwrap()
        };
        let list = |like: &str| format!("systemctl --user list-timers --all --output=json {like}.timer");
        // One of the same length was there before.
        let (old, new) = (journal::now() - 60, journal::now() + 1);
        let unit = format!("omarchy-reminder-20m-{new}");
        for is_there in [true, false] {
            let (sys, paths) = (FakeSystem::default(), temp_paths());
            sys.reply(&list("omarchy-reminder-20m-*"), &set(&[old, new]));
            assert!(apply(&plan_45("r1", &[cmd("reminder 20 tea")], &sys, &paths), &sys, &paths).unwrap().undoable);
            sys.reply(&list(&unit), "[]");
            let stop = format!("systemctl --user stop {unit}.timer");
            if is_there {
                // Once for the look before it, once in front of the stop.
                sys.once(&list(&unit), &set(&[new])).once(&list(&unit), &set(&[new]));
                assert_eq!(undo(&sys, &paths).unwrap(), "Remind me in 20 minutes: tea");
            } else {
                let why = "That reminder is not set any more. Type undo once more for the change before it";
                assert_eq!(undo(&sys, &paths).unwrap_err(), why);
            }
            assert_eq!(sys.ran(&stop), is_there);
        }
        // Without a timer to see there is none to take out.
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply(&list("omarchy-reminder-20m-*"), &set(&[old]));
        assert!(!apply(&plan_45("r2", &[cmd("reminder 20 tea")], &sys, &paths), &sys, &paths).unwrap().undoable);
    }

    #[test]
    fn undo_closes_a_panel_and_never_opens_it() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        assert!(
            apply(&plan_45("p1", &[cmd("shell shell toggle omarchy.network")], &sys, &paths), &sys, &paths)
                .unwrap()
                .undoable
        );
        undo(&sys, &paths).unwrap();
        assert_eq!(last_call(&sys), "omarchy shell shell hide omarchy.network");
        assert_eq!(times(&sys, "omarchy shell shell toggle omarchy.network"), 1);
    }

    #[test]
    fn the_next_sound_output_goes_back_to_the_one_before() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("pactl get-default-sink", "alsa_output.one\n");
        assert!(apply(&plan_45("o1", &[cmd("audio output switch")], &sys, &paths), &sys, &paths).unwrap().undoable);
        undo(&sys, &paths).unwrap();
        assert!(!sys.calls.borrow().iter().any(|call| call.contains("set-default")), "it is there again already");
        // Nobody says where the sound comes from.
        sys.reply("pactl get-default-sink", "");
        assert!(!apply(&plan_45("o2", &[cmd("audio output switch")], &sys, &paths), &sys, &paths).unwrap().undoable);
    }

    #[test]
    fn a_value_set_by_hand_since_stays() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let sink = |name: &str| serde_json::json!({ "index": 1, "name": name, "description": name, "ports": [], "active_port": null, "properties": {} });
        let (one, two, three) = ("alsa_output.one", "alsa_output.two", "alsa_output.three");
        sys.reply("env LC_ALL=C pactl -f json list sinks", &serde_json::json!([sink(one), sink(two), sink(three)]).to_string());
        sys.reply("pactl get-default-sink", three);
        let moved = || -> Way {
            Back::Deed {
                owner: "screen".into(),
                what: "output".into(),
                on: None,
                was: serde_json::json!({ "name": one, "to": two }),
            }
            .into()
        };
        let flip = || {
            Way::from(Undo::Run {
                argv: words(&["toggle", "nightlight"]),
            })
        };
        note_change("z1", vec![flip()], &paths);
        note_change("z2", vec![moved()], &paths);
        note_change("z3", vec![flip(), moved()], &paths);
        // The rest of a list goes back.
        assert_eq!(undo(&sys, &paths).unwrap(), "Change z3. The sound output was changed since, so it stays as it is");
        assert_eq!(times(&sys, "omarchy toggle nightlight"), 1);
        assert_eq!(
            undo(&sys, &paths).unwrap_err(),
            "The sound output was changed since, so it stays as it is. Type undo once more for the change before it"
        );
        assert_eq!(times(&sys, "omarchy toggle nightlight"), 1);
        assert_eq!(undo(&sys, &paths).unwrap(), "Change z1");
        assert!(!sys.calls.borrow().iter().any(|call| call.contains("set-default")));
    }

    #[test]
    fn a_value_that_a_command_set_stays_when_it_was_set_by_hand_since() {
        for (change, asks, [old, new, hand], back) in [
            ("theme set nord", "omarchy theme current", ["Old\n", "Nord\n", "Gruvbox\n"], "omarchy theme set Old"),
            ("bar position left", "omarchy bar position", ["top\n", "left\n", "right\n"], "omarchy bar position top"),
            (
                "display text size 14",
                "omarchy display text size",
                ["text size: 12 (default) px\n", "text size: 14 px\n", "text size: 17 px\n"],
                "omarchy display text size 12",
            ),
        ] {
            for (now, is_noted, goes_back) in [(new, true, true), (old, true, true), (hand, true, false), (hand, false, true)] {
                let (sys, paths) = (FakeSystem::default(), temp_paths());
                sys.reply(asks, old);
                apply(&plan_45("h1", &[cmd(change)], &sys, &paths), &sys, &paths).unwrap();
                sys.reply(asks, new);
                if is_noted {
                    note_value("h1", &sys, &paths);
                    note_value("another", &sys, &paths);
                }
                sys.reply(asks, now);
                let said = undo(&sys, &paths);
                assert_eq!((said.is_ok(), sys.ran(back)), (goes_back, goes_back), "{change} {now}");
                if !goes_back {
                    let why = "That was changed since, so it stays as it is. Type undo once more for the change before it";
                    assert_eq!(said.unwrap_err(), why);
                }
                assert_eq!(undo(&sys, &paths).unwrap_err(), "there is nothing to undo");
            }
        }
    }

    #[test]
    fn a_volume_that_was_set_by_hand_since_stays() {
        const ASKS: &str = "wpctl get-volume @DEFAULT_AUDIO_SINK@";
        for (now, is_noted, goes_back) in [("0.40", true, true), ("0.65", true, true), ("0.90", true, false), ("0.90", false, true)] {
            let (sys, paths) = (FakeSystem::default(), temp_paths());
            sys.reply(ASKS, "Volume: 0.65\n");
            apply(&plan_45("v1", &[set("audio.volume", "40%")], &sys, &paths), &sys, &paths).unwrap();
            sys.reply(ASKS, "Volume: 0.40\n");
            if is_noted {
                note_value("v1", &sys, &paths);
            }
            sys.reply(ASKS, &format!("Volume: {now}\n"));
            let said = undo(&sys, &paths);
            assert_eq!((said.is_ok(), sys.ran("omarchy audio output volume +65")), (goes_back, goes_back), "{now}");
            if !goes_back {
                let why = "The volume was changed since, so it stays as it is. Type undo once more for the change before it";
                assert_eq!(said.unwrap_err(), why);
            }
            assert_eq!(undo(&sys, &paths).unwrap_err(), "there is nothing to undo");
        }
    }

    #[test]
    fn gaps_that_were_set_by_hand_since_stay() {
        let asks = |gap: &str| format!("hyprctl getoption general:gaps_{gap} -j");
        let says = |n: i64| format!("{{\"css\":\"{n} {n} {n} {n}\",\"set\":true}}");
        for (inner, outer, stays) in [(12, 12, 0), (20, 20, 2), (12, 30, 1)] {
            let (sys, paths) = (FakeSystem::default(), temp_paths());
            let file = paths.hypr_dir.join("looknfeel.lua");
            std::fs::create_dir_all(&paths.hypr_dir).unwrap();
            std::fs::write(&file, "-- mine\n").unwrap();
            sys.reply(&asks("in"), &says(5)).reply(&asks("out"), &says(5));
            let both = [set("general.gaps_in", "12"), set("general.gaps_out", "12")];
            apply(&plan_45("g1", &both, &sys, &paths), &sys, &paths).unwrap();
            sys.reply(&asks("in"), &says(12)).reply(&asks("out"), &says(12));
            note_value("g1", &sys, &paths);
            sys.reply(&asks("in"), &says(inner)).reply(&asks("out"), &says(outer));
            let said = undo(&sys, &paths);
            let text = said.as_ref().map_or_else(Clone::clone, Clone::clone);
            assert_eq!(text.contains("The gaps were changed since, so they stay as they are"), stays > 0, "{text}");
            assert_eq!(said.is_ok(), stays < 2, "{text}");
            assert_eq!(read(file).matches("makase:set").count(), stays, "{text}");
        }
    }

    #[test]
    fn bluetooth_without_an_adapter_is_not_waited_for() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.no_bluetooth.set(true);
        let why = apply(&plan_45("b1", &[cmd("bluetooth power on")], &sys, &paths), &sys, &paths).err().unwrap();
        assert_eq!(why, "found no Bluetooth adapter");
        assert!(sys.ran("rfkill unblock bluetooth") && !sys.ran("omarchy bluetooth power on"));
        // Off takes no time, and it holds for an adapter that comes later.
        apply(&plan_45("b2", &[cmd("bluetooth power off")], &sys, &paths), &sys, &paths).unwrap();
        assert!(sys.ran("omarchy bluetooth power off"));
        sys.no_bluetooth.set(false);
        sys.fail("omarchy bluetooth power is-on", "");
        apply(&plan_45("b3", &[cmd("bluetooth power on")], &sys, &paths), &sys, &paths).unwrap();
        assert!(sys.ran("omarchy bluetooth power on"));
    }

    #[test]
    fn undo_steps_over_an_install_that_was_called_off() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let make = |id: &str, act: &str| apply(&plan_45(id, &[cmd(act)], &sys, &paths), &sys, &paths).unwrap();
        sys.opens("omarchy default editor zed").reply("omarchy default editor", "nvim\n");
        sys.opens("omarchy default browser firefox").reply("omarchy default browser", "chrome\n");
        sys.reply("omarchy theme current", "Tokyo Night\n");
        assert!(!make("w1", "theme set nord").opened);
        assert!(make("w2", "default editor zed").opened && make("w3", "default browser firefox").opened);
        // The terminal still asks for the password. An older change is not what
        // the user thinks of now.
        assert!(undo(&sys, &paths).unwrap_err().contains("firefox the default browser\" is not made yet"));
        assert!(!sys.ran("omarchy theme set Tokyo Night"));
        sys.close();
        // Both were called off, so nothing is there to take back.
        assert_eq!(undo(&sys, &paths).unwrap(), "Set the theme to nord");
        assert!(!sys.ran("omarchy default browser chrome"));
        assert_eq!(undo(&sys, &paths).unwrap_err(), "there is nothing to undo");
        // Another editor that was set by hand since then is not theirs either.
        sys.reply("omarchy default editor", "vim\n");
        assert_eq!(undo(&sys, &paths).unwrap_err(), "there is nothing to undo");
        // The installs were only slow and went through after all.
        sys.reply("omarchy default browser", "firefox\n");
        assert_eq!(undo(&sys, &paths).unwrap(), "Make firefox the default browser");
        assert!(sys.ran("omarchy default browser chrome"));
        sys.reply("omarchy default editor", "zeditor\n");
        assert!(undo(&sys, &paths).unwrap_err().contains("no automatic undo"));
    }

    #[test]
    fn a_second_install_waits_for_the_first() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let make = |id: &str, acts: &[Action]| apply(&plan_45(id, acts, &sys, &paths), &sys, &paths).unwrap();
        let (editor, browser) = (cmd("default editor zed"), cmd("default browser firefox"));
        make("i1", &[editor.clone(), browser]);
        assert_eq!(*sys.launched.borrow(), ["omarchy default browser firefox"]);
        // Nothing after it installs anything.
        make("i2", &[cmd("toggle nightlight on"), editor]);
        assert_eq!(sys.launched.borrow().last().unwrap(), "omarchy default editor zed");
    }

    #[test]
    fn a_default_app_that_is_there_already_is_undone_as_before() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("omarchy default browser", "chrome\n");
        assert!(!apply(&plan_45("w1", &[cmd("default browser brave")], &sys, &paths), &sys, &paths).unwrap().opened);
        // No window came up, so nobody asks whether it was called off.
        assert_eq!(undo(&sys, &paths).unwrap(), "Make brave the default browser");
        // A plan that also changed something else is never stepped over.
        sys.opens("omarchy default editor zed");
        let both = [cmd("default editor zed"), cmd("toggle nightlight on")];
        assert!(apply(&plan_45("w2", &both, &sys, &paths), &sys, &paths).unwrap().opened);
        assert!(undo(&sys, &paths).unwrap().starts_with("Make zed the default editor"));
    }

    #[test]
    fn an_unreadable_old_value_means_no_undo_rather_than_a_guess() {
        let sys = FakeSystem::default();
        sys.reply("omarchy bar position", "Bar position: top\n");
        let paths = temp_paths();
        let done = apply(&plan_for("a3", cmd("bar position bottom"), &sys), &sys, &paths).unwrap();
        assert!(!done.undoable);
        assert!(undo(&sys, &paths).unwrap_err().contains("no automatic undo"));
    }

    #[test]
    fn a_display_gets_its_old_size_back() {
        for (says, back) in [("1.25\n", "1.25"), ("1.33\n", "up"), ("no display\n", "up")] {
            let (sys, paths) = (FakeSystem::default(), temp_paths());
            sys.reply("omarchy hyprland monitor scaling", says);
            assert!(apply(&plan_for("a7", cmd("hyprland monitor scaling down"), &sys), &sys, &paths).unwrap().undoable);
            undo(&sys, &paths).unwrap();
            assert_eq!(sys.calls.borrow().last().unwrap(), &format!("omarchy hyprland monitor scaling {back}"), "{says}");
        }
    }

    #[test]
    fn text_size_undo_reads_the_labelled_line() {
        let sys = FakeSystem::default();
        sys.reply(
            "omarchy display text size",
            "text size: 12 (default) px\ngtk text-scaling-factor: 1.0\nterminal font: 9 pt\n",
        );
        let paths = temp_paths();
        let done = apply(&plan_for("a6", cmd("display text size 16"), &sys), &sys, &paths).unwrap();
        assert!(done.undoable);
        undo(&sys, &paths).unwrap();
        assert!(sys.ran("omarchy display text size 12"));
    }

    fn plan_46(id: &str, actions: &[Action], sys: &FakeSystem, paths: &Paths) -> Plan {
        plan_on(include_str!("../tests/fixtures/commands-4.6.0.json"), id, actions, sys, paths)
    }

    #[test]
    fn a_dock_that_was_always_there_comes_back_that_way() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("omarchy dock visibility", "always\n");
        let done = apply(&plan_46("v1", &[cmd("dock visibility off")], &sys, &paths), &sys, &paths).unwrap();
        assert!(done.undoable && sys.ran("omarchy dock visibility off"));
        undo(&sys, &paths).unwrap();
        assert!(sys.ran("omarchy dock visibility always"));
    }

    #[test]
    fn muting_flips_it_once_and_undo_flips_it_back() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let flips = || sys.calls.borrow().iter().filter(|line| *line == "omarchy audio input mute").count();
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SOURCE@", "Volume: 0.40\n");
        assert!(apply(&plan_46("m1", &[cmd("audio input muted on")], &sys, &paths), &sys, &paths).unwrap().undoable);
        assert_eq!(flips(), 1);
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SOURCE@", "Volume: 0.40 [MUTED]\n");
        undo(&sys, &paths).unwrap();
        assert_eq!(flips(), 2);

        // Muted already, so only the other change is made and undone.
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SOURCE@", "Volume: 0.40 [MUTED]\n");
        let plan = plan_46("m2", &[cmd("audio input muted on"), cmd("toggle nightlight")], &sys, &paths);
        assert!(apply(&plan, &sys, &paths).unwrap().undoable);
        undo(&sys, &paths).unwrap();
        assert_eq!(flips(), 2);
        assert_eq!(sys.calls.borrow().iter().filter(|line| *line == "omarchy toggle nightlight").count(), 2);
    }

    #[test]
    fn a_renamed_command_runs_and_undoes_under_its_new_name() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let plan = plan_46("r1", &[cmd("toggle touchpad off")], &sys, &paths);
        assert_eq!(plan.detail, "omarchy device touchpad off");
        apply(&plan, &sys, &paths).unwrap();
        assert!(sys.ran("omarchy device touchpad off"));
        assert!(!sys.ran("omarchy toggle touchpad off"));
        undo(&sys, &paths).unwrap();
        assert!(sys.ran("omarchy device touchpad on"));
    }

    #[test]
    fn a_renamed_command_keeps_its_old_name_where_it_still_exists() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let plan = plan_45("r2", &[cmd("toggle touchpad off")], &sys, &paths);
        assert_eq!(plan.detail, "omarchy toggle touchpad off");
        apply(&plan, &sys, &paths).unwrap();
        assert!(sys.ran("omarchy toggle touchpad off"));
    }

    #[test]
    fn dock_autohide_becomes_dock_visibility() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("omarchy dock visibility", "first-app\n");
        let plan = plan_46("r3", &[cmd("dock autohide on")], &sys, &paths);
        assert_eq!(plan.detail, "omarchy dock visibility hidden");
        assert!(apply(&plan, &sys, &paths).unwrap().undoable);
        assert!(sys.ran("omarchy dock visibility hidden"));
        undo(&sys, &paths).unwrap();
        assert!(sys.ran("omarchy dock visibility first-app"));
    }

    #[test]
    fn a_dock_setting_the_old_switch_cannot_name_has_no_undo() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("omarchy dock visibility", "always\n");
        let done = apply(&plan_46("r4", &[cmd("dock autohide on")], &sys, &paths), &sys, &paths).unwrap();
        assert!(!done.undoable);
    }

    #[test]
    fn on_and_off_undo_each_other() {
        let sys = FakeSystem::default();
        let paths = temp_paths();
        sys.fail("omarchy hyprland toggle enabled no-animations", "");
        apply(&plan_for("a4", cmd("toggle animations off"), &sys), &sys, &paths).unwrap();
        undo(&sys, &paths).unwrap();
        assert!(sys.ran("omarchy toggle animations on"));
    }

    #[test]
    fn a_screen_goes_back_to_what_it_was_and_not_to_the_opposite() {
        const FLAG: &str = "omarchy hyprland toggle enabled internal-monitor-";
        for (line, flag, is_there, back) in [
            ("mirror on", "mirror", Some(false), Some("mirror off")),
            ("mirror off", "mirror", Some(true), Some("mirror on")),
            ("mirror toggle", "mirror", Some(true), Some("mirror on")),
            ("mirror off", "mirror", Some(false), None),
            ("mirror on", "mirror", Some(true), None),
            ("off", "disable", Some(false), Some("on")),
            ("on", "disable", Some(true), Some("off")),
            ("on", "disable", Some(false), None),
            // Nobody says how it was.
            ("mirror off", "mirror", None, None),
        ] {
            let (sys, paths) = (FakeSystem::default(), temp_paths());
            let argv = words(&format!("hyprland monitor internal {line}").split(' ').collect::<Vec<_>>());
            match is_there {
                Some(true) => sys.reply(&format!("{FLAG}{flag}"), ""),
                Some(false) => sys.fail(&format!("{FLAG}{flag}"), ""),
                None => sys.reply(&format!("{FLAG}{flag}"), "what?"),
            };
            let undo = revert_for(policy::find(&argv).unwrap(), &argv, None, &sys, &paths);
            let wanted = back.map_or(Undo::None, |back| Undo::Run {
                argv: words(&format!("hyprland monitor internal {back}").split(' ').collect::<Vec<_>>()),
            });
            assert_eq!(undo, wanted, "{line} {is_there:?}");
        }
    }

    #[test]
    fn a_failed_command_is_not_journaled() {
        let sys = FakeSystem::default();
        sys.fail("omarchy theme set nord", "Theme 'nord' does not exist");
        let paths = temp_paths();
        let err = apply(&plan_for("a5", cmd("theme set nord"), &sys), &sys, &paths).err().unwrap();
        assert!(err.contains("does not exist"), "{err}");
        assert!(journal::last_change(&paths).is_none());
    }

    fn bind_action() -> Action {
        Action::Bind {
            keys: "SUPER + SHIFT + E".into(),
            label: "Email".into(),
            target: BindTarget::Webapp("https://app.hey.com".into()),
        }
    }

    #[test]
    fn binding_is_appended_and_undo_removes_only_that_line() {
        let sys = FakeSystem::default();
        let paths = temp_paths();
        std::fs::write(paths.bindings(), "-- mine\no.bind(\"SUPER + X\", \"X\", { launch = \"x\" })").unwrap();
        apply(&plan_for("b1", bind_action(), &sys), &sys, &paths).unwrap();

        let text = std::fs::read_to_string(paths.bindings()).unwrap();
        assert!(text.ends_with("o.bind(\"SUPER + SHIFT + E\", \"Email\", { webapp = \"https://app.hey.com\" }) -- makase:b1.0\n"));
        assert!(sys.ran(RELOAD));

        // A hand edit made after the binding survives the undo.
        std::fs::write(paths.bindings(), format!("{text}-- added later\n")).unwrap();
        undo(&sys, &paths).unwrap();
        assert_eq!(
            std::fs::read_to_string(paths.bindings()).unwrap(),
            "-- mine\no.bind(\"SUPER + X\", \"X\", { launch = \"x\" })\n-- added later\n"
        );
    }

    #[test]
    fn a_binding_hyprland_rejects_is_rolled_back() {
        let sys = FakeSystem::default();
        let paths = temp_paths();
        std::fs::write(paths.bindings(), "-- mine\n").unwrap();
        let plan = plan_for("b2", bind_action(), &sys);
        sys.once(RELOAD, "ok\n\n\nbindings.lua:2: attempt to call a nil value\n");

        let err = apply(&plan, &sys, &paths).err().unwrap();
        assert!(err.contains("taken back out"), "{err}");
        assert_eq!(std::fs::read_to_string(paths.bindings()).unwrap(), "-- mine\n");
        assert!(journal::last_change(&paths).is_none());
    }

    #[test]
    fn two_remaps_land_together_and_leave_together() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        std::fs::write(paths.bindings(), "-- mine\n").unwrap();
        let key = |keys: &str, sends: &str| Action::Bind {
            keys: keys.into(),
            label: String::new(),
            target: BindTarget::Key(sends.into()),
        };
        let plan = plan_45("c1", &[key("CTRL + A", "HOME"), key("CTRL + E", "END")], &sys, &paths);
        assert!(apply(&plan, &sys, &paths).unwrap().undoable);
        let text = read(paths.bindings());
        assert_eq!(text.lines().count(), 3);
        assert!(text.lines().nth(1).unwrap().starts_with("o.bind(\"CTRL + A\", \"Send HOME\", function()"), "{text}");
        assert!(text.lines().nth(1).unwrap().ends_with("-- makase:c1.0"), "{text}");
        assert!(text.lines().nth(2).unwrap().ends_with("{ repeating = true }) -- makase:c1.1"), "{text}");
        undo(&sys, &paths).unwrap();
        assert_eq!(read(paths.bindings()), "-- mine\n");
    }

    #[test]
    fn a_setting_writes_one_tagged_line_and_a_second_change_replaces_it() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let input = paths.hypr_dir.join("input.lua");
        std::fs::write(&input, "-- mine\n").unwrap();
        sys.reply("hyprctl getoption input:sensitivity -j", r#"{"option": "input:sensitivity", "float": 0.0, "set": true}"#);
        apply(&plan_45("d1", &[set("input.sensitivity", "up 50%")], &sys, &paths), &sys, &paths).unwrap();
        assert_eq!(
            read(input.clone()),
            "-- mine\nhl.config({ input = { sensitivity = 0.5 } }) -- makase:set:input.sensitivity\n"
        );
        assert!(sys.ran(RELOAD));

        std::fs::write(&input, format!("{}-- later\n", read(input.clone()))).unwrap();
        apply(&plan_45("d2", &[set("input.sensitivity", "-0.2")], &sys, &paths), &sys, &paths).unwrap();
        assert_eq!(
            read(input.clone()),
            "-- mine\nhl.config({ input = { sensitivity = -0.2 } }) -- makase:set:input.sensitivity\n-- later\n"
        );

        // Undo walks back to the earlier Makase value, then to none at all.
        undo(&sys, &paths).unwrap();
        assert_eq!(
            read(input.clone()),
            "-- mine\nhl.config({ input = { sensitivity = 0.5 } }) -- makase:set:input.sensitivity\n-- later\n"
        );
        undo(&sys, &paths).unwrap();
        assert_eq!(read(input), "-- mine\n-- later\n");
    }

    #[test]
    fn an_error_that_was_in_the_config_before_does_not_block_a_change() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let look = paths.hypr_dir.join("looknfeel.lua");
        std::fs::write(&look, "-- mine\n").unwrap();
        let old = "monitors.lua:4: unknown option misc.old_thing\n";
        sys.reply("hyprctl configerrors", old);
        sys.reply(RELOAD, &format!("ok\n\n\n{old}"));
        let done = apply(&plan_45("d4", &[set("decoration.rounding", "8")], &sys, &paths), &sys, &paths).unwrap();
        assert!(done.undoable && read(look.clone()).contains("rounding = 8"));
        assert!(done.note.unwrap().contains("misc.old_thing"));
        undo(&sys, &paths).unwrap();
        assert_eq!(read(look.clone()), "-- mine\n");

        // The same beside a step that is made at the same time.
        sys.reply("omarchy bar position", "top\n");
        for both in [
            [set("decoration.rounding", "8"), cmd("bar position bottom")],
            [cmd("bar position bottom"), set("decoration.rounding", "8")],
        ] {
            let plan = plan_45("d7", &both, &sys, &paths);
            assert!(are_apart(&plan.steps));
            assert!(apply(&plan, &sys, &paths).unwrap().note.unwrap().contains("misc.old_thing"));
            undo(&sys, &paths).unwrap();
        }

        // A new one next to it still takes the change out.
        sys.once(RELOAD, &format!("ok\n\n\n{old}looknfeel.lua:2: bad value\n"));
        let why = apply(&plan_45("d5", &[set("decoration.rounding", "9")], &sys, &paths), &sys, &paths).err().unwrap();
        assert!(why.contains("bad value") && !why.contains("old_thing"), "{why}");
        assert_eq!(read(look), "-- mine\n");
    }

    #[test]
    fn errors_are_compared_without_their_line_numbers() {
        let lines = |text: &str| text.lines().map(String::from).collect::<Vec<_>>();
        let before = lines("a.lua:4: bad value\nb.lua:9: no such key");
        assert!(new_errors(&before, &lines("a.lua:5: bad value\nb.lua:9: no such key")).is_empty());
        // The same mistake a second time is a new one.
        assert_eq!(new_errors(&before, &lines("a.lua:4: bad value\na.lua:8: bad value")), ["a.lua:8: bad value"]);
        assert!(new_errors(&before, &[]).is_empty());
    }

    #[test]
    fn a_config_that_cannot_be_checked_after_the_change_is_put_back() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let look = paths.hypr_dir.join("looknfeel.lua");
        std::fs::write(&look, "-- mine\n").unwrap();
        let plan = plan_45("d6", &[set("decoration.rounding", "8")], &sys, &paths);
        sys.fail(RELOAD, "no answer");
        assert!(apply(&plan, &sys, &paths).err().unwrap().contains("no answer"));
        assert_eq!(read(look.clone()), "-- mine\n");
        // `hyprctl --batch` says that all went well and prints why it did not.
        for said in ["Couldn't connect to .socket.sock. (4)\n", "\n", "ok"] {
            sys.reply(RELOAD, said);
            let why = apply(&plan, &sys, &paths).err().unwrap();
            assert!(why.contains(&format!("could not check the config: {}", said.trim())), "{why}");
            assert_eq!(read(look.clone()), "-- mine\n");
        }
    }

    #[test]
    fn an_idle_time_edits_one_key_and_keeps_the_rest_of_the_file() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let before = "{\n  \"bar\": {\n    \"position\": \"top\"\n  },\n  \"idle\": {\n    \"screensaver\": 150,\n    \"lock\": 300\n  },\n  \"zeta\": true\n}\n";
        std::fs::write(paths.shell_json(), before).unwrap();
        assert!(apply(&plan_45("e1", &[set("idle.lock", "10m")], &sys, &paths), &sys, &paths).unwrap().undoable);
        assert_eq!(read(paths.shell_json()), before.replace("300", "600"));
        undo(&sys, &paths).unwrap();
        assert_eq!(read(paths.shell_json()), before);

        // A key that was not there is added, and undo takes it out again.
        std::fs::write(paths.shell_json(), "{}\n").unwrap();
        apply(&plan_45("e2", &[set("idle.screensaver", "2m")], &sys, &paths), &sys, &paths).unwrap();
        assert_eq!(read(paths.shell_json()), "{\n  \"idle\": {\n    \"screensaver\": 120\n  }\n}\n");
        undo(&sys, &paths).unwrap();
        assert_eq!(read(paths.shell_json()), "{\n  \"idle\": {}\n}\n");

        // One that was there and empty comes back that way, from the journal too.
        let empty = "{\n  \"idle\": {\n    \"lock\": null\n  }\n}\n";
        std::fs::write(paths.shell_json(), empty).unwrap();
        apply(&plan_45("e4", &[set("idle.lock", "10m")], &sys, &paths), &sys, &paths).unwrap();
        undo(&sys, &paths).unwrap();
        assert_eq!(read(paths.shell_json()), empty);

        std::fs::write(paths.shell_json(), "not json").unwrap();
        let err = apply(&plan_45("e3", &[set("idle.lock", "10m")], &sys, &paths), &sys, &paths).err().unwrap();
        assert!(err.contains("left it alone"), "{err}");
        assert_eq!(read(paths.shell_json()), "not json");
    }

    #[test]
    fn an_exact_volume_is_undone_in_the_right_order() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SINK@", "Volume: 0.65\n");
        apply(&plan_45("f1", &[set("audio.volume", "40%")], &sys, &paths), &sys, &paths).unwrap();
        let ran = |sys: &FakeSystem| sys.calls.borrow().iter().filter(|c| c.contains(" volume ")).cloned().collect::<Vec<_>>();
        assert_eq!(ran(&sys), ["omarchy audio output volume -100", "omarchy audio output volume +40"]);
        undo(&sys, &paths).unwrap();
        assert_eq!(ran(&sys)[2..], ["omarchy audio output volume -100", "omarchy audio output volume +65"]);
    }

    #[test]
    fn an_exact_volume_is_undone_in_one_move_from_where_it_is() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let level = |n: u32| {
            sys.reply("omarchy audio output sink", "alsa_output.pci\n");
            sys.reply("env LC_ALL=C pactl get-sink-volume alsa_output.pci", &format!("Volume: mono: 1 / {n}% / -9 dB\n"));
        };
        let ran = || {
            sys.calls
                .borrow()
                .iter()
                .filter_map(|c| c.strip_prefix("omarchy audio output volume ").map(String::from))
                .collect::<Vec<_>>()
        };
        level(80);
        apply(&plan_45("f2", &[set("audio.volume", "20%")], &sys, &paths), &sys, &paths).unwrap();
        // Somebody turned it up since. Back by as much as it went down would
        // be 100.
        level(70);
        // A failed undo is still there for the next try.
        sys.fail("omarchy audio output volume +10", "no sink");
        assert!(undo(&sys, &paths).unwrap_err().contains("no sink"));
        level(75);
        undo(&sys, &paths).unwrap();
        assert_eq!(ran(), ["-60", "+10", "+5"]);
    }

    #[test]
    fn the_old_background_comes_back_on_undo() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let pictures = paths.home.join("Pictures");
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::create_dir_all(paths.omarchy_state.join("current")).unwrap();
        for name in ["old.png", "new.png"] {
            std::fs::write(pictures.join(name), "x").unwrap();
        }
        std::os::unix::fs::symlink(pictures.join("old.png"), paths.background()).unwrap();
        let action = Action::Cmd {
            argv: vec!["theme".into(), "bg".into(), "set".into(), "new".into()],
        };
        assert!(apply(&plan_45("g1", &[action], &sys, &paths), &sys, &paths).unwrap().undoable);
        assert!(sys.ran(&format!("omarchy theme bg set {}", pictures.join("new.png").display())));
        undo(&sys, &paths).unwrap();
        assert!(sys.ran(&format!("omarchy theme bg set {}", pictures.join("old.png").canonicalize().unwrap().display())));
    }

    /// A desktop whose commands that change something are scripts of a shell. The
    /// words of the command name them, and `$1` is a folder for their marks.
    struct Scripts {
        fake: FakeSystem,
        paths: Paths,
        scripts: Vec<(&'static str, String)>,
    }

    impl Scripts {
        fn new(scripts: &[(&'static str, &str)]) -> Self {
            let (fake, paths) = (FakeSystem::default(), temp_paths());
            std::fs::write(paths.shell_json(), "{\"bar\": {\"position\": \"top\"}}").unwrap();
            fake.reply("omarchy bar position", "top\n").reply("omarchy hyprland corners", "theme\n");
            fake.reply("omarchy toggle nightlight --status", "{\"enabled\": false}");
            let scripts = scripts.iter().map(|(line, script)| (*line, script.to_string())).collect();
            Scripts { fake, paths, scripts }
        }

        fn has(&self, mark: &str) -> bool {
            self.paths.home.join(mark).exists()
        }

        /// What Omarchy's command does, which ends well when it does nothing.
        fn flip_mute(&self) {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis();
            let last = std::fs::read_to_string(outside::last_mute()).map_or(0, |last| last.trim().parse().unwrap());
            if now - last < 250 {
                return;
            }
            std::fs::write(outside::last_mute(), format!("{now}\n")).unwrap();
            let muted = self.paths.home.join("muted");
            match muted.exists() {
                true => std::fs::remove_file(muted).unwrap(),
                false => std::fs::write(muted, "").unwrap(),
            }
        }
    }

    impl System for Scripts {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
            // So that a test sees what was through by then.
            assert!(!self.has("going"), "{args:?} runs beside a command that goes on");
            if args.iter().any(|arg| arg == "get-sink-mute") {
                let stdout = if self.has("muted") { "Mute: yes\n" } else { "Mute: no\n" };
                return Ok(Output {
                    ok: true,
                    stdout: stdout.into(),
                    ..Default::default()
                });
            }
            if *args == Switch::Speakers.toggle() {
                self.flip_mute();
            }
            self.fake.run(program, args)
        }

        fn begin(&self, program: &str, args: &[String]) -> std::io::Result<Job> {
            let Some((_, script)) = self.scripts.iter().find(|(line, _)| *line == args.join(" ")) else {
                return self.run(program, args).map(Job::Ended);
            };
            self.fake.run(program, args)?;
            let (home, json) = (self.paths.home.display().to_string(), self.paths.shell_json().display().to_string());
            RealSystem.begin("sh", &words(&["-c", script, "sh", &home, &json]))
        }

        fn news(&self) -> Option<News> {
            News::open(&self.paths.home.join("news"))
        }
    }

    const MOVES_THE_BAR: &str = "echo '{\"bar\": {\"position\": \"bottom\"}}' > \"$2.new\" && mv \"$2.new\" \"$2\"";

    #[test]
    fn a_bar_that_moved_is_done_before_the_rest_of_its_command() {
        let desk = Scripts::new(&[("bar position bottom", &format!("sleep 0.2; touch \"$1/going\"; {MOVES_THE_BAR}; sleep 1; rm \"$1/going\""))]);
        let plan = plan_45("w1", &[cmd("bar position bottom")], &desk.fake, &desk.paths);
        assert!(apply(&plan, &desk, &desk.paths).unwrap().undoable);
        assert!(read(desk.paths.shell_json()).contains("bottom"), "it was done too early");
        assert!(desk.has("going"), "it was waited for to its end");
        // Undo is about the same file, so it waits.
        assert_eq!(undo(&desk, &desk.paths).unwrap(), "Move the bar to the bottom");
        assert_eq!(last_call(&desk.fake), "omarchy bar position top");
        assert!(!desk.has("going"));
    }

    #[test]
    fn corners_are_done_once_hyprland_has_read_them() {
        // Hyprland may read its config for somebody else just before.
        let reload = |n: u32| format!("touch \"$1/reload-{n}\"; for n in $(seq 400); do [ -e \"$1/told-{n}\" ] && break; sleep 0.02; done");
        let rest = format!(
            "{}; sleep 0.3; touch \"$1/going\" \"$0\"; sleep 0.2; touch \"$1/written\"; {}; sleep 1; rm \"$1/going\"",
            reload(1),
            reload(2)
        );
        let mut desk = Scripts::new(&[("hyprland corners rounded", "")]);
        let toggles = desk.paths.omarchy_state.join("toggles/hypr");
        std::fs::create_dir_all(&toggles).unwrap();
        desk.scripts[0].1 = rest.replace("$0", &toggles.join("corners-rounded.lua").display().to_string());
        let hyprland = std::os::unix::net::UnixListener::bind(desk.paths.home.join("news")).unwrap();
        let home = desk.paths.home.clone();
        let tells = std::thread::spawn(move || {
            let (mut to, _) = hyprland.accept().unwrap();
            for n in [1, 2] {
                let started = std::time::Instant::now();
                while !home.join(format!("reload-{n}")).exists() && started.elapsed().as_secs() < 20 {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                std::io::Write::write_all(&mut to, b"configreloaded>>\n").unwrap();
                std::fs::write(home.join(format!("told-{n}")), "").unwrap();
            }
        });
        let plan = plan_45("w7", &[cmd("hyprland corners rounded")], &desk.fake, &desk.paths);
        assert!(apply(&plan, &desk, &desk.paths).unwrap().undoable);
        assert!(desk.has("written") && desk.has("reload-2"), "Hyprland had not read it yet");
        assert!(desk.has("going"), "it was waited for to its end");
        tells.join().unwrap();
    }

    #[test]
    fn a_command_that_leaves_it_elsewhere_is_waited_for() {
        // Another file, or another value, as another program may write one.
        for says in ["touch \"$1/elsewhere\"", "echo '{\"bar\": {\"position\": \"left\"}}' > \"$2\""] {
            let desk = Scripts::new(&[("bar position bottom", &format!("{says}; sleep 0.3; touch \"$1/end\""))]);
            let plan = plan_45("w2", &[cmd("bar position bottom")], &desk.fake, &desk.paths);
            apply(&plan, &desk, &desk.paths).unwrap();
            assert!(desk.has("end"), "{says}");
        }
        let desk = Scripts::new(&[("bar position bottom", "echo no jq >&2; exit 1")]);
        let plan = plan_45("w3", &[cmd("bar position bottom")], &desk.fake, &desk.paths);
        assert_eq!(apply(&plan, &desk, &desk.paths).err().unwrap(), "`omarchy bar position bottom` failed: no jq");
    }

    #[test]
    fn parts_that_have_nothing_to_do_with_each_other_change_at_once() {
        // Each waits for the other, and gives up after a while.
        let meets = |own: &str, other: &str| format!("touch \"$1/{own}\"; n=0; while [ ! -e \"$1/{other}\" ]; do n=$((n+1)); [ $n -lt 400 ] || exit 1; sleep 0.05; done");
        let desk = Scripts::new(&[
            ("bar position bottom", &format!("{}; {MOVES_THE_BAR}", meets("a", "b"))),
            ("toggle nightlight", &meets("b", "a")),
        ]);
        let both = [cmd("bar position bottom"), cmd("toggle nightlight on")];
        desk.fake.once("omarchy toggle nightlight --status", "{\"enabled\": false}");
        let plan = plan_45("w4", &both, &desk.fake, &desk.paths);
        desk.fake.reply("omarchy toggle nightlight --status", "{\"enabled\": true}");
        let done = apply(&plan, &desk, &desk.paths).unwrap();
        assert!(done.undoable);
        // Undo goes through them in the order of the plan, from its end.
        desk.fake.calls.borrow_mut().clear();
        let status = "omarchy toggle nightlight --status";
        desk.fake.once(status, "{\"enabled\": true}").reply(status, "{\"enabled\": false}");
        undo(&desk, &desk.paths).unwrap();
        let calls = desk.fake.calls.borrow();
        let ran: Vec<&String> = calls.iter().filter(|call| !call.ends_with("--status")).collect();
        assert_eq!(ran, ["omarchy toggle nightlight", "omarchy bar position top"]);
    }

    #[test]
    fn when_one_of_several_at_once_fails_the_others_are_taken_back() {
        let desk = Scripts::new(&[
            ("bar position bottom", &format!("touch \"$1/going\"; {MOVES_THE_BAR}; sleep 1; rm \"$1/going\"")),
            ("hyprland corners rounded", "sleep 0.5; echo disk full; exit 1"),
        ]);
        let both = [cmd("bar position bottom"), cmd("hyprland corners rounded")];
        let plan = plan_45("w5", &both, &desk.fake, &desk.paths);
        desk.fake.calls.borrow_mut().clear();
        let why = apply(&plan, &desk, &desk.paths).err().unwrap();
        assert_eq!(why, "`omarchy hyprland corners rounded` failed: disk full. The earlier steps were undone");
        let calls = desk.fake.calls.borrow();
        let tail = &calls[calls.len() - 3..];
        assert_eq!(tail, ["omarchy bar position bottom", "omarchy hyprland corners rounded", "omarchy bar position top"]);
        assert!(journal::last_change(&desk.paths).is_none());
    }

    /// Omarchy does not mute or unmute twice in a quarter of a second. This runs in
    /// a process of its own, because the time of the last one is in a folder that
    /// the environment names.
    #[test]
    fn a_mute_beside_a_step_that_fails_is_taken_back() {
        const INSIDE: &str = "MAKASE_TEST_MUTES";
        if std::env::var_os(INSIDE).is_none() {
            let mut this = std::process::Command::new(std::env::current_exe().unwrap());
            this.args(["--exact", "apply::tests::a_mute_beside_a_step_that_fails_is_taken_back"]);
            let out = this.env(INSIDE, "1").env("XDG_RUNTIME_DIR", temp_paths().home).output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
            return;
        }
        let desk = Scripts::new(&[("bar position bottom", "echo disk full; exit 1")]);
        desk.fake.reply("omarchy audio output sink", "alsa_output.pci\n");
        desk.fake.reply("env LC_ALL=C pactl get-sink-mute alsa_output.pci", "Mute: no\n");
        let (bar, mute) = (cmd("bar position bottom"), cmd("audio output muted on"));
        for both in [[bar.clone(), mute.clone()], [mute, bar]] {
            let _ = std::fs::remove_file(outside::last_mute());
            let plan = plan_45("w8", &both, &desk.fake, &desk.paths);
            let why = apply(&plan, &desk, &desk.paths).err().unwrap();
            assert_eq!(why, "`omarchy bar position bottom` failed: disk full. The earlier steps were undone");
            assert!(!desk.has("muted"));
        }

        // So does a flip that went whichever way it was not.
        let _ = std::fs::remove_file(outside::last_mute());
        desk.flip_mute();
        assert!(desk.has("muted"));
        reverse(&[Undo::Run { argv: Switch::Speakers.toggle() }.into()], &desk, &desk.paths).unwrap();
        assert!(!desk.has("muted"));
    }

    #[test]
    fn only_steps_about_different_parts_are_apart() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("omarchy toggle enabled bar-off", "").fail("omarchy toggle enabled bar-off", "");
        sys.reply("omarchy toggle nightlight --status", "{\"enabled\": false}");
        let are = |actions: &[Action]| are_apart(&plan_46("w6", actions, &sys, &paths).steps);
        let (bar, corners, gaps) = (cmd("bar position bottom"), cmd("hyprland corners rounded"), set("general.gaps_in", "12"));
        let (night, volume) = (cmd("toggle nightlight on"), set("audio.volume", "30%"));
        assert!(are(&[bar.clone(), corners.clone()]) && are(&[gaps.clone(), bar.clone(), night.clone(), volume.clone()]));
        let dock = cmd("dock visibility always");
        assert!(are(&[dock.clone(), night.clone(), volume.clone()]));
        // One alone, two that Hyprland reads its config for, two about the same
        // file, and one that nothing is known of.
        for together in [
            vec![bar.clone()],
            vec![dock.clone()],
            vec![dock.clone(), gaps.clone()],
            vec![corners.clone(), night.clone(), dock.clone()],
            vec![dock, bar.clone()],
            vec![corners, gaps],
            vec![bar.clone(), cmd("toggle bar hidden")],
            vec![bar.clone(), cmd("theme set nord")],
            vec![bar, night, set("idle.lock", "10m")],
        ] {
            assert!(!are(&together), "{together:?}");
        }
    }

    #[test]
    fn an_exact_volume_is_done_once_the_sound_is_there() {
        let sys = FakeSystem::default();
        sys.reply("omarchy audio output sink", "alsa_output.pci\n");
        let levels = |left: u32, right: u32| format!("Volume: front-left: 9 / {left}% / -9 dB,   front-right: 9 / {right}% / -9 dB\n        balance 0.00\n");
        let (level, muted) = ("env LC_ALL=C pactl get-sink-volume alsa_output.pci", "env LC_ALL=C pactl get-sink-mute alsa_output.pci");
        sys.reply(level, &levels(20, 30)).reply(muted, "Mute: yes\n");
        let mut is_so = is_at(30, &sys);
        assert!(!is_so(false), "it is still muted");
        sys.reply(muted, "Mute: no\n");
        assert!(is_so(false));
        sys.reply(level, &levels(20, 29));
        assert!(!is_so(false));
        // At the end of the command that says how it went.
        assert!(is_so(true));
        assert_eq!(times(&sys, "omarchy audio output sink"), 1);
    }

    #[test]
    fn a_plan_lands_whole_or_not_at_all() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        std::fs::write(paths.hypr_dir.join("looknfeel.lua"), "-- mine\n").unwrap();
        sys.reply("omarchy bar position", "top\n");
        sys.fail("omarchy theme set nord", "Theme 'nord' does not exist");
        let plan = plan_45("h1", &[cmd("bar position bottom"), set("general.gaps_in", "0"), cmd("theme set nord")], &sys, &paths);
        let err = apply(&plan, &sys, &paths).err().unwrap();
        assert!(err.contains("does not exist") && err.ends_with("The earlier steps were undone"), "{err}");
        assert!(sys.ran("omarchy bar position top"));
        assert_eq!(read(paths.hypr_dir.join("looknfeel.lua")), "-- mine\n");
        assert!(journal::last_change(&paths).is_none());
    }

    #[test]
    fn pinning_to_the_dock_is_undone_by_unpinning() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        apply(&plan_45("i1", &[cmd("dock pin firefox")], &sys, &paths), &sys, &paths).unwrap();
        undo(&sys, &paths).unwrap();
        assert!(sys.ran("omarchy dock unpin firefox"));
        apply(&plan_45("i2", &[cmd("hyprland workspace layout toggle")], &sys, &paths), &sys, &paths).unwrap();
        undo(&sys, &paths).unwrap();
        assert!(sys.ran("omarchy hyprland workspace layout toggle back"));
    }

    #[test]
    fn autostart_gets_one_line() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let auto = paths.hypr_dir.join("autostart.lua");
        let plan = plan_45("j1", &[Action::Start { program: "slack".into() }], &sys, &paths);
        assert!(apply(&plan, &sys, &paths).err().unwrap().contains("is missing"));
        std::fs::write(&auto, "").unwrap();
        apply(&plan, &sys, &paths).unwrap();
        assert_eq!(read(auto.clone()), "o.launch_on_start(\"slack\") -- makase:j1.0\n");
        undo(&sys, &paths).unwrap();
        assert_eq!(read(auto), "");
    }

    /// `swap_line` with an edit to the line that ends in `marker`.
    fn swapped(text: &str, marker: &str, line: Option<&str>) -> Result<(String, Option<String>), String> {
        let edit = LineEdit {
            marker: marker.into(),
            line: line.map(String::from),
            ..Default::default()
        };
        swap_line(text, &edit, &FakeSystem::default()).map(|(next, back)| (next, back.line))
    }

    #[test]
    fn a_new_line_goes_before_a_return_that_spans_lines() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let look = paths.hypr_dir.join("looknfeel.lua");
        let before = "local M = {}\nreturn {\n  a = 1,\n  b = function() return 2 end,\n}\n";
        std::fs::write(&look, before).unwrap();
        apply(&plan_45("k1", &[set("decoration.rounding", "8")], &sys, &paths), &sys, &paths).unwrap();
        assert_eq!(
            read(look.clone()),
            before.replace("return {\n", "hl.config({ decoration = { rounding = 8 } }) -- makase:set:decoration.rounding\nreturn {\n")
        );
        undo(&sys, &paths).unwrap();
        assert_eq!(read(look), before);
    }

    #[test]
    fn the_rest_of_the_file_is_kept_to_the_byte() {
        let text = "-- mine\r\nhl.x(1) -- makase:set:x\r\n\r\n-- no newline at the end";
        let (next, old) = swapped(text, "-- makase:set:x", Some("y -- makase:set:x")).unwrap();
        assert_eq!(old.as_deref(), Some("hl.x(1) -- makase:set:x"));
        assert_eq!(next, "-- mine\r\ny -- makase:set:x\n\r\n-- no newline at the end");
        assert_eq!(swapped(text, "-- makase:set:other", None).unwrap(), (text.to_string(), None));
    }

    #[test]
    fn a_file_that_is_already_broken_is_left_alone() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let before = "o.bind(\"SUPER + X\", {\n";
        std::fs::write(paths.bindings(), before).unwrap();
        let err = apply(&plan_for("k2", bind_action(), &sys), &sys, &paths).err().unwrap();
        assert!(err.contains("bindings.lua: it has a Lua error in it already"), "{err}");
        assert_eq!(read(paths.bindings()), before);
        assert!(!sys.ran(RELOAD));
    }

    /// Answers like the machine underneath, except that Lua reads a file up
    /// to the change and not after it.
    struct LuaBreaksOn<'a>(&'a FakeSystem, &'a str);

    impl System for LuaBreaksOn<'_> {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
            let out = self.0.run(program, args)?;
            if program == "luac" && std::fs::read_to_string(args.last().unwrap()).unwrap().contains(self.1) {
                return Ok(Output {
                    ok: false,
                    stderr: "luac: looknfeel.lua:2: unexpected symbol\n".into(),
                    ..Default::default()
                });
            }
            Ok(out)
        }
    }

    /// How each call starts that has Hyprland read its config again.
    const RELOAD_ARGS: &str = "--batch reload ; configerrors";

    /// The answer to a reload with more errors in it. What else was asked for
    /// comes after them.
    fn and_errors(out: Output, errors: &str) -> Output {
        let stdout = out.stdout.replacen("ok\n\n\n", &format!("ok\n\n\n{errors}"), 1);
        Output { stdout, ..out }
    }

    /// Answers like the machine underneath, except that Hyprland tells the
    /// corner radius from the file, and does not take one of 9.
    struct ReadsRounding<'a>(&'a FakeSystem, &'a Paths);

    impl System for ReadsRounding<'_> {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
            let out = self.0.run(program, args)?;
            let text = read(self.1.hypr_dir.join("looknfeel.lua"));
            let radius = text.rsplit_once("rounding = ").map_or("0", |(_, rest)| rest.split(' ').next().unwrap());
            Ok(match args.join(" ").as_str() {
                "getoption decoration:rounding -j" => Output {
                    stdout: format!("{{\"option\":\"decoration:rounding\",\"int\":{radius}}}"),
                    ..out
                },
                all if all.starts_with(RELOAD_ARGS) && radius == "9" => and_errors(out, "looknfeel.lua:4: bad radius\n"),
                _ => out,
            })
        }
    }

    fn times(sys: &FakeSystem, line: &str) -> usize {
        sys.calls.borrow().iter().filter(|call| *call == line).count()
    }

    #[test]
    fn one_refused_setting_of_several_takes_them_all_back_out() {
        let (fake, paths) = (FakeSystem::default(), temp_paths());
        let sys = ReadsRounding(&fake, &paths);
        let (look, input) = (paths.hypr_dir.join("looknfeel.lua"), paths.hypr_dir.join("input.lua"));
        let old = "hl.config({ general = { border_size = 1 } }) -- makase:set:general.border_size\nreturn {}\n";
        std::fs::write(&look, old).unwrap();
        std::fs::write(&input, "-- mine").unwrap();
        fake.reply("omarchy bar position", "top\n");
        let settings = [
            set("general.border_size", "3"),
            set("input.sensitivity", "0.5"),
            set("decoration.rounding", "9"),
            set("general.gaps_in", "4"),
        ];
        let plan = plan_45("p1", &settings, &fake, &paths);
        let why = apply(&plan, &sys, &paths).err().unwrap();
        assert!(why.contains("bad radius") && why.contains("taken back out"), "{why}");
        assert_eq!((read(look.clone()), read(input.clone())), (old.into(), "-- mine".into()));
        // Hyprland is told about the old files as well.
        assert_eq!(times(&fake, RELOAD), 2);
        assert!(journal::last_change(&paths).is_none());

        // A step in front of them is undone, and one after them never runs.
        let steps = [&[cmd("bar position bottom")], &settings[..], &[cmd("theme set nord")]].concat();
        let why = apply(&plan_45("p2", &steps, &fake, &paths), &sys, &paths).err().unwrap();
        assert!(why.contains("bad radius") && why.ends_with("The earlier steps were undone"), "{why}");
        assert!(fake.ran("omarchy bar position top") && !fake.ran("omarchy theme set nord"));
        assert_eq!((read(look.clone()), read(input.clone())), (old.into(), "-- mine".into()));

        // The same when one of the files cannot be written. Hyprland may have
        // read the other one by itself by then.
        let good = [set("general.border_size", "3"), set("input.sensitivity", "0.5")];
        let good = plan_45("p3", &good, &fake, &paths);
        let before = times(&fake, RELOAD);
        let closed = |is: bool| {
            let mut mode = std::fs::metadata(&input).unwrap().permissions();
            mode.set_readonly(is);
            std::fs::set_permissions(&input, mode).unwrap();
        };
        closed(true);
        let why = apply(&good, &sys, &paths).err().unwrap();
        assert!(why.contains("could not write") && why.contains("input.lua"), "{why}");
        assert_eq!((read(look.clone()), read(input.clone())), (old.into(), "-- mine".into()));
        assert_eq!(times(&fake, RELOAD), before + 1);
        closed(false);

        // Nothing is written at all when one of them is not there.
        std::fs::remove_file(&input).unwrap();
        let before = times(&fake, RELOAD);
        let why = apply(&plan, &sys, &paths).err().unwrap();
        assert!(why.contains("input.lua is missing"), "{why}");
        assert_eq!(read(look), old);
        assert_eq!(times(&fake, RELOAD), before);
        assert!(journal::last_change(&paths).is_none());
    }

    /// Notes, at each call, how many files in the folder of Hyprland's config
    /// are open under a name that is gone.
    #[cfg(target_os = "linux")]
    struct SeesOldFiles<'a>(&'a FakeSystem, &'a Paths, std::cell::RefCell<Vec<(String, usize)>>);

    #[cfg(target_os = "linux")]
    impl System for SeesOldFiles<'_> {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
            let open = std::fs::read_dir("/proc/self/fd").unwrap().filter_map(|fd| std::fs::read_link(fd.ok()?.path()).ok());
            let gone = |file: &PathBuf| file.starts_with(&self.1.hypr_dir) && file.to_string_lossy().ends_with(" (deleted)");
            self.2.borrow_mut().push((args.join(" "), open.filter(gone).count()));
            self.0.run(program, args)
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_old_files_stay_open_until_hyprland_was_asked() {
        let (fake, paths) = (FakeSystem::default(), temp_paths());
        let sys = SeesOldFiles(&fake, &paths, Default::default());
        for name in ["looknfeel.lua", "input.lua"] {
            std::fs::write(paths.hypr_dir.join(name), "").unwrap();
        }
        let two = plan_45("h1", &[set("input.sensitivity", "0.5"), set("decoration.rounding", "8")], &fake, &paths);
        let at_reload = || {
            let seen = std::mem::take(&mut *sys.2.borrow_mut());
            seen.into_iter().filter(|(call, _)| call.contains("reload")).map(|(_, open)| open).collect::<Vec<_>>()
        };
        apply(&two, &sys, &paths).unwrap();
        assert_eq!(at_reload(), [2]);
        undo(&sys, &paths).unwrap();
        assert_eq!(at_reload(), [2]);
        // Refused, and put back.
        fake.once(RELOAD, "ok\n\n\ninput.lua:1: no\n");
        assert!(apply(&two, &sys, &paths).is_err());
        assert_eq!(at_reload(), [2, 2]);
    }

    /// Answers like the machine underneath, except that Hyprland says the same
    /// of a border of 9 and of a corner radius of 9. With `true` it is Hyprland
    /// 0.57, which has forgotten its errors when it is asked for them alone.
    struct SaysTheSame<'a>(&'a FakeSystem, &'a Paths, bool);

    impl System for SaysTheSame<'_> {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
            let out = self.0.run(program, args)?;
            let text = read(self.1.hypr_dir.join("looknfeel.lua"));
            let bad = text.lines().enumerate().filter(|(_, line)| line.contains(" = 9 "));
            let bad: String = bad.map(|(n, _)| format!("looknfeel.lua:{}: value out of range\n", n + 1)).collect();
            Ok(match args.join(" ").as_str() {
                "configerrors" if !self.2 => Output { stdout: bad, ..out },
                all if all.starts_with(RELOAD_ARGS) => and_errors(out, &bad),
                _ => out,
            })
        }
    }

    #[test]
    fn a_refused_setting_does_not_hide_behind_an_error_that_another_one_clears() {
        for forgets in [false, true] {
            hides_behind(forgets);
        }
    }

    fn hides_behind(forgets: bool) {
        let (fake, paths) = (FakeSystem::default(), temp_paths());
        let sys = SaysTheSame(&fake, &paths, forgets);
        let look = paths.hypr_dir.join("looknfeel.lua");
        let old = "hl.config({ general = { border_size = 9 } }) -- makase:set:general.border_size\n";
        for (id, border) in [("t1", "3"), ("t2", "reset")] {
            std::fs::write(&look, old).unwrap();
            let plan = plan_45(id, &[set("general.border_size", border), set("decoration.rounding", "9")], &fake, &paths);
            let why = apply(&plan, &sys, &paths).err().unwrap();
            assert!(why.contains("value out of range") && why.contains("taken back out"), "{why}");
            assert_eq!(read(look.clone()), old);
            assert!(journal::last_change(&paths).is_none());
        }
        // Two good ones land, and the user hears of the error that was there. It
        // is gone by then, so with a Hyprland that forgets nobody ever saw it.
        let plan = plan_45("t3", &[set("general.border_size", "3"), set("decoration.rounding", "8")], &fake, &paths);
        let note = apply(&plan, &sys, &paths).unwrap().note;
        assert_eq!(note.is_some_and(|note| note.contains("already had an error")), !forgets);
        assert!(read(look.clone()).contains("border_size = 3") && read(look.clone()).contains("rounding = 8"));
        undo(&sys, &paths).unwrap();
        assert_eq!(read(look), old);
    }

    #[test]
    fn an_older_error_that_hyprland_forgot_is_told_from_a_new_one() {
        let (fake, paths) = (FakeSystem::default(), temp_paths());
        let sys = SaysTheSame(&fake, &paths, true);
        let (look, input) = (paths.hypr_dir.join("looknfeel.lua"), paths.hypr_dir.join("input.lua"));
        let old = "x = 9 \n";
        std::fs::write(&look, old).unwrap();
        std::fs::write(&input, "").unwrap();
        let plan = |id, to| plan_45(id, &[set("decoration.rounding", to)], &fake, &paths);
        // Read with the change, without it, and with it again.
        assert!(!had_errors(&paths).exists());
        let done = apply(&plan("o1", "8"), &sys, &paths).unwrap();
        assert!(done.note.unwrap().contains("already had an error"));
        assert!(read(look.clone()).starts_with(old) && read(look.clone()).contains("rounding = 8"));
        assert_eq!(times(&fake, RELOAD), 3);
        // The next change asks for the older ones first.
        let done = apply(&plan("o2", "7"), &sys, &paths).unwrap();
        assert!(done.note.unwrap().contains("already had an error"));
        assert_eq!(times(&fake, RELOAD), 5);
        undo(&sys, &paths).unwrap();
        undo(&sys, &paths).unwrap();
        assert_eq!(read(look.clone()), old);

        // A new error next to it still takes the change out.
        let why = apply(&plan("o3", "9"), &sys, &paths).err().unwrap();
        assert!(why.contains("taken back out") && why.matches("out of range").count() == 1, "{why}");
        assert_eq!(read(look.clone()), old);
        // Also when nobody knew of the older one, which is not named then.
        std::fs::remove_file(had_errors(&paths)).unwrap();
        let why = apply(&plan("o3", "9"), &sys, &paths).err().unwrap();
        assert!(why.contains("looknfeel.lua:2") && why.matches("out of range").count() == 1, "{why}");
        assert_eq!(read(look.clone()), old);

        // Several at once go one at a time then.
        std::fs::remove_file(had_errors(&paths)).unwrap();
        let before = times(&fake, RELOAD);
        let two = [set("input.sensitivity", "0.5"), set("decoration.rounding", "8")];
        let done = apply(&plan_45("o4", &two, &fake, &paths), &sys, &paths).unwrap();
        assert!(done.undoable && done.note.unwrap().contains("already had an error"));
        assert!(read(look.clone()).contains("rounding = 8") && read(input.clone()).contains("sensitivity = 0.5"));
        assert_eq!(times(&fake, RELOAD), before + 4);
        undo(&sys, &paths).unwrap();
        assert_eq!((read(look.clone()), read(input)), (old.into(), String::new()));

        // A line that is there already is not written, so the errors are older.
        let line = "hl.config({ decoration = { rounding = 8 } }) -- makase:set:decoration.rounding\n";
        std::fs::write(&look, format!("{old}{line}")).unwrap();
        std::fs::remove_file(had_errors(&paths)).unwrap();
        let done = apply(&plan("o5", "8"), &sys, &paths).unwrap();
        assert!(done.note.unwrap().contains("already had an error"));

        // Once the user has mended the file, one reload is enough again.
        std::fs::write(&look, "").unwrap();
        apply(&plan("o6", "8"), &sys, &paths).unwrap();
        assert!(!had_errors(&paths).exists());
        let before = times(&fake, RELOAD);
        apply(&plan("o7", "7"), &sys, &paths).unwrap();
        assert_eq!(times(&fake, RELOAD), before + 1);
    }

    /// Answers like the machine underneath, except that another program adds a
    /// line to a file just before a call that has this word in it, so many times.
    struct SavesMeanwhile<'a>(&'a dyn System, PathBuf, &'a str, std::cell::Cell<usize>);

    impl System for SavesMeanwhile<'_> {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
            if self.3.get() > 0 && format!("{program} {}", args.join(" ")).contains(self.2) {
                self.3.set(self.3.get() - 1);
                std::fs::write(&self.1, read(self.1.clone()) + "-- saved meanwhile\n").unwrap();
            }
            self.0.run(program, args)
        }
    }

    #[test]
    fn what_another_program_saves_meanwhile_is_kept() {
        let (fake, paths) = (FakeSystem::default(), temp_paths());
        let hyprland = SaysTheSame(&fake, &paths, true);
        let look = paths.hypr_dir.join("looknfeel.lua");
        let own = "hl.config({ general = { border_size = 1 } }) -- makase:set:general.border_size\n";
        // The config has an older error, so the change goes in, out and in again.
        std::fs::write(&look, format!("x = 9 \n{own}")).unwrap();
        let sys = SavesMeanwhile(&hyprland, look.clone(), "reload", 1.into());
        apply(&plan_45("m1", &[set("general.border_size", "3")], &fake, &paths), &sys, &paths).unwrap();
        let text = read(look.clone());
        assert_eq!(text, format!("x = 9 \n{}-- saved meanwhile\n", own.replace("= 1", "= 3")));
        assert_eq!(times(&fake, RELOAD), 3);

        // Hyprland refuses one of two, and both come out.
        std::fs::write(&look, own).unwrap();
        let sys = SavesMeanwhile(&hyprland, look.clone(), "reload", 1.into());
        let two = [set("general.border_size", "3"), set("decoration.rounding", "9")];
        let why = apply(&plan_45("m2", &two, &fake, &paths), &sys, &paths).err().unwrap();
        assert!(why.contains("taken back out") && !why.contains("could not be put back"), "{why}");
        assert_eq!(read(look.clone()), format!("{own}-- saved meanwhile\n"));

        // A line somebody changed by then is left alone, and the user is told.
        struct Changes<'a>(&'a dyn System, PathBuf);
        impl System for Changes<'_> {
            fn run(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
                if args.iter().any(|arg| arg.contains("reload")) {
                    std::fs::write(&self.1, read(self.1.clone()).replace("rounding = 9 ", "rounding = 9 + 0 ")).unwrap();
                }
                self.0.run(program, args)
            }
        }
        std::fs::write(&look, "").unwrap();
        fake.once(RELOAD, "ok\n\n\nlooknfeel.lua:1: no\n");
        let sys = Changes(&fake, look.clone());
        let why = apply(&plan_45("m3", &two[1..], &fake, &paths), &sys, &paths).err().unwrap();
        assert!(why.contains("could not be put back: line 1 is not as Makase wrote it"), "{why}");
        assert!(read(look).contains("rounding = 9 + 0 "));
    }

    /// Ends in the middle of the call with this number, as Makase does when it is
    /// killed there.
    struct Killed<'a>(&'a dyn System, std::cell::Cell<usize>);

    impl System for Killed<'_> {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
            let left = self.1.get().checked_sub(1).unwrap_or_else(|| std::panic::resume_unwind(Box::new("killed")));
            self.1.set(left);
            self.0.run(program, args)
        }
    }

    #[test]
    fn undo_knows_of_a_change_that_stayed_when_makase_was_killed() {
        for older in ["", "x = 9 \n"] {
            let mut stayed = 0;
            for call in 0.. {
                let (fake, paths) = (FakeSystem::default(), temp_paths());
                let sys = SaysTheSame(&fake, &paths, true);
                let (look, input) = (paths.hypr_dir.join("looknfeel.lua"), paths.hypr_dir.join("input.lua"));
                let old = format!("{older}hl.config({{ general = {{ border_size = 1 }} }}) -- makase:set:general.border_size\n");
                std::fs::write(&look, &old).unwrap();
                std::fs::write(&input, "").unwrap();
                let two = [set("general.border_size", "3"), set("input.sensitivity", "0.5")];
                let plan = plan_45("k1", &two, &fake, &paths);
                let killed = Killed(&sys, call.into());
                let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| apply(&plan, &killed, &paths).unwrap()));
                if run.is_ok() {
                    // One entry is left of all that were made.
                    assert_eq!(journal::changes(&paths).len(), 1);
                    assert!(stayed > 0);
                    break;
                }
                let changed = |path: &PathBuf, was: &str| read(path.clone()) != was;
                if changed(&look, &old) || changed(&input, "") {
                    stayed += 1;
                    assert_eq!(undo(&sys, &paths).unwrap(), plan.summary);
                } else if journal::last_change(&paths).is_some() {
                    undo(&sys, &paths).unwrap();
                }
                assert!(!changed(&look, &old) && !changed(&input, ""), "killed at call {call}");
                assert_eq!(undo(&sys, &paths).unwrap_err(), "there is nothing to undo");
            }
        }
    }

    #[test]
    fn a_file_saved_while_the_change_is_made_is_read_again() {
        let (fake, paths) = (FakeSystem::default(), temp_paths());
        let (look, input) = (paths.hypr_dir.join("looknfeel.lua"), paths.hypr_dir.join("input.lua"));
        let empty = || [&look, &input].map(|file| std::fs::write(file, "").unwrap());
        // Lua is asked after a file is read and before it is written. The other
        // file is written first, comes out and goes in again.
        let two = [set("decoration.rounding", "8"), set("input.sensitivity", "0.5")];
        let two = plan_45("w1", &two, &fake, &paths);
        for (file, reloads) in [(&look, 1), (&input, 2)] {
            empty();
            let before = times(&fake, RELOAD);
            apply(&two, &SavesMeanwhile(&fake, file.clone(), "luac", 1.into()), &paths).unwrap();
            assert!(read(look.clone()).contains("rounding = 8") && read(input.clone()).contains("sensitivity = 0.5"));
            assert_eq!(read(file.clone()).matches("-- saved meanwhile\n").count(), 1);
            assert_eq!(times(&fake, RELOAD), before + reloads);
        }
        // One that never stops wins, and nothing is changed.
        empty();
        let sys = SavesMeanwhile(&fake, look.clone(), "luac", usize::MAX.into());
        let why = apply(&two, &sys, &paths).err().unwrap();
        assert!(why.contains("keeps saving"), "{why}");
        assert!(read(look.clone()).replace("-- saved meanwhile\n", "").is_empty() && read(input).is_empty());
    }

    #[test]
    fn settings_in_a_row_are_written_together_and_undone_to_the_byte() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let (look, input) = (paths.hypr_dir.join("looknfeel.lua"), paths.hypr_dir.join("input.lua"));
        let old = "hl.config({ general = { border_size = 1 } }) -- makase:set:general.border_size\nreturn {}\n";
        std::fs::write(&look, old).unwrap();
        std::fs::write(&input, "-- mine\n").unwrap();
        let settings = [
            set("general.gaps_in", "4"),
            set("input.sensitivity", "0.5"),
            set("general.border_size", "reset"),
            set("decoration.rounding", "8"),
        ];
        assert!(apply(&plan_45("q1", &settings, &sys, &paths), &sys, &paths).unwrap().undoable);
        assert_eq!(
            read(look.clone()),
            "hl.config({ general = { gaps_in = 4 } }) -- makase:set:general.gaps_in\n\
             hl.config({ decoration = { rounding = 8 } }) -- makase:set:decoration.rounding\nreturn {}\n"
        );
        assert!(read(input.clone()).ends_with("sensitivity = 0.5 } }) -- makase:set:input.sensitivity\n"));
        assert_eq!(times(&sys, RELOAD), 1);
        let undone: Vec<String> = journal::last_change(&paths).unwrap().undo.iter().map(|step| format!("{step:?}")).collect();
        let order = ["set:general.gaps_in", "set:input.sensitivity", "set:general.border_size", "set:decoration.rounding"];
        assert!(undone.len() == 4 && undone.iter().zip(order).all(|(step, key)| step.contains(key)), "{undone:?}");
        assert!(undone[2].contains("border_size = 1"), "{undone:?}");
        undo(&sys, &paths).unwrap();
        // A line that was taken out comes back in front of the `return`.
        assert_eq!((read(look), read(input)), (old.into(), "-- mine\n".into()));
    }

    #[test]
    fn a_setting_that_builds_on_the_one_before_it_waits_for_it() {
        let (fake, paths) = (FakeSystem::default(), temp_paths());
        let sys = ReadsRounding(&fake, &paths);
        let (look, input) = (paths.hypr_dir.join("looknfeel.lua"), paths.hypr_dir.join("input.lua"));
        std::fs::write(&look, "").unwrap();
        std::fs::write(&input, "").unwrap();
        fake.reply("hyprctl getoption decoration:rounding -j", "{\"option\":\"decoration:rounding\",\"int\":0}");
        fake.reply("hyprctl getoption input:kb_options -j", "{\"option\":\"input:kb_options\",\"str\":\"\"}");
        let twice = [set("decoration.rounding", "up 3"), set("general.gaps_in", "4"), set("decoration.rounding", "up 3")];
        apply(&plan_45("r1", &twice, &fake, &paths), &sys, &paths).unwrap();
        assert!(read(look.clone()).contains("rounding = 6 "), "{}", read(look));
        assert_eq!(times(&fake, RELOAD), 2);
        undo(&sys, &paths).unwrap();
        assert_eq!(read(look), "");

        // Two keyboard options are one line.
        let keys = [set("keyboard.caps_lock", "escape"), set("keyboard.compose", "ralt")];
        apply(&plan_45("r2", &keys, &fake, &paths), &sys, &paths).unwrap();
        let text = read(input.clone());
        assert!(text.lines().count() == 1 && text.contains("caps:escape") && text.contains("compose:ralt"), "{text}");
        undo(&sys, &paths).unwrap();
        assert_eq!(read(input), "");
    }

    #[test]
    fn a_change_that_lua_cannot_read_is_taken_back_out() {
        let (fake, paths) = (FakeSystem::default(), temp_paths());
        let look = paths.hypr_dir.join("looknfeel.lua");
        std::fs::write(&look, "-- mine\n").unwrap();
        let plan = plan_45("k3", &[set("decoration.rounding", "8")], &fake, &paths);
        // Hyprland says nothing about it, as in issue 9.
        let err = apply(&plan, &LuaBreaksOn(&fake, "rounding = 8"), &paths).err().unwrap();
        assert!(err.contains("Lua could not read") && err.contains("unexpected symbol"), "{err}");
        assert_eq!(read(look.clone()), "-- mine\n");
        assert!(journal::last_change(&paths).is_none());

        // A file Lua could not read before either is left for Hyprland to judge.
        std::fs::write(&look, "-- odd\n").unwrap();
        let applied = apply(&plan, &LuaBreaksOn(&fake, "-- odd"), &paths).unwrap();
        assert!(applied.note.unwrap().contains("unexpected symbol"));
        assert!(read(look).contains("rounding = 8"));
    }

    #[test]
    fn lua_is_asked_before_the_file_is_written() {
        /// Notes what is in the file whenever a program runs.
        struct Watches<'a>(&'a FakeSystem, PathBuf, std::cell::RefCell<Vec<(String, String)>>);
        impl System for Watches<'_> {
            fn run(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
                self.2.borrow_mut().push((program.into(), read(self.1.clone())));
                self.0.run(program, args)
            }
        }
        let (fake, paths) = (FakeSystem::default(), temp_paths());
        std::fs::write(paths.bindings(), "-- mine\n").unwrap();
        let sys = Watches(&fake, paths.bindings(), Default::default());
        apply(&plan_for("w1", bind_action(), &fake), &sys, &paths).unwrap();
        let after = read(paths.bindings());
        let seen = sys.2.take();
        assert_eq!(seen.iter().filter(|(program, text)| program == "luac" && text == "-- mine\n").count(), 2);
        assert!(seen.iter().all(|(program, text)| program != "luac" || *text != after));
        assert_eq!(std::fs::read_dir(&paths.hypr_dir).unwrap().count(), 1, "the copy is gone");
    }

    #[test]
    fn undo_leaves_a_line_that_was_changed_by_hand() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        std::fs::write(paths.bindings(), "-- mine\n").unwrap();
        apply(&plan_for("w2", bind_action(), &sys), &sys, &paths).unwrap();
        let wrote = read(paths.bindings());
        for text in [wrote.replace("app.hey.com", "mail.example.com"), format!("{} a note\n", wrote.trim_end())] {
            std::fs::write(paths.bindings(), &text).unwrap();
            let why = undo(&sys, &paths).unwrap_err();
            assert!(why.contains("bindings.lua: line 2 is not as Makase wrote it"), "{why}");
            assert_eq!(read(paths.bindings()), text);
        }
        // A copy with another key in it is the user's, wherever it is.
        let copy = wrote.lines().last().unwrap().replace("SUPER + ", "ALT + ");
        std::fs::write(paths.bindings(), format!("{wrote}{copy}\n")).unwrap();
        undo(&sys, &paths).unwrap();
        assert_eq!(read(paths.bindings()), format!("-- mine\n{copy}\n"));
    }

    #[test]
    fn an_undo_noted_by_an_older_release_does_not_guess_between_copies() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        std::fs::write(paths.bindings(), "-- mine\n").unwrap();
        apply(&plan_for("w4", bind_action(), &sys), &sys, &paths).unwrap();
        let mut old = journal::last_change(&paths).unwrap();
        for undo in &mut old.undo {
            if let Undo::Line(edit) = undo {
                edit.wrote = None;
            }
        }
        std::fs::remove_file(paths.journal()).unwrap();
        journal::record_applied(&paths, old, &[]).unwrap();
        let wrote = read(paths.bindings());
        let text = format!("{wrote}{}\n", wrote.lines().last().unwrap().replace("SUPER + ", "ALT + "));
        std::fs::write(paths.bindings(), &text).unwrap();
        assert!(undo(&sys, &paths).unwrap_err().contains("more than one line ends in"));
        assert_eq!(read(paths.bindings()), text);
        std::fs::write(paths.bindings(), wrote).unwrap();
        undo(&sys, &paths).unwrap();
        assert_eq!(read(paths.bindings()), "-- mine\n");
    }

    #[test]
    fn a_key_that_lua_may_never_get_to_is_bound_with_a_note() {
        for (text, is_noted) in [
            ("-- mine\nif laptop then return end\n", true),
            ("for i = 1, 3 do\n  goto continue\n  ::continue::\nend\n", false),
        ] {
            let (sys, paths) = (FakeSystem::default(), temp_paths());
            std::fs::write(paths.bindings(), text).unwrap();
            let applied = apply(&plan_for("w3", bind_action(), &sys), &sys, &paths).unwrap();
            assert!(read(paths.bindings()).starts_with(&format!("{text}o.bind(")));
            assert_eq!(applied.note.is_some_and(|note| note.contains("bindings.lua at line 2")), is_noted);
        }
    }

    #[test]
    fn a_setting_still_applies_where_no_lua_compiler_is_installed() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        for name in ["luac", "luac5.5", "luac5.4", "luajit"] {
            sys.missing(name);
        }
        std::fs::write(paths.bindings(), "-- mine\n").unwrap();
        assert!(apply(&plan_for("k4", bind_action(), &sys), &sys, &paths).unwrap().undoable);
    }

    #[test]
    fn a_change_that_cannot_be_recorded_is_not_made() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        std::fs::write(paths.bindings(), "-- mine\n").unwrap();
        // Nothing can be written to a folder.
        std::fs::create_dir_all(paths.journal()).unwrap();
        let why = apply(&plan_for("j1", bind_action(), &sys), &sys, &paths).err().unwrap();
        assert!(why.contains("could not open the journal"), "{why}");
        assert!(read(paths.bindings()) == "-- mine\n" && !sys.ran(RELOAD));
        // This one has happened, and there is no way back from it.
        assert!(!apply(&plan_for("j2", cmd("system lock"), &sys), &sys, &paths).unwrap().undoable);
        assert!(sys.ran("omarchy system lock"));
    }

    #[test]
    fn a_file_that_cannot_be_written_stops_the_plan_and_puts_the_others_back() {
        use std::os::unix::fs::PermissionsExt;
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let (first, second) = (paths.bindings(), paths.hypr_dir.join("input.lua"));
        std::fs::write(&first, "-- first\n").unwrap();
        std::fs::write(&second, "-- second\n").unwrap();
        std::fs::set_permissions(&second, std::fs::Permissions::from_mode(0o444)).unwrap();
        let edit = |path: &std::path::PathBuf| LineEdit {
            path: path.clone(),
            marker: "-- makase:k5".into(),
            line: Some("x() -- makase:k5".into()),
            ..Default::default()
        };
        let err = edit_lines(&[edit(&first), edit(&second)], &|_| Ok(()), &mut Config::default(), &sys, &paths).unwrap_err();
        assert!(err.contains("could not write") && err.contains("read-only"), "{err}");
        assert_eq!((read(first), read(second)), ("-- first\n".into(), "-- second\n".into()));
    }

    #[test]
    fn a_volume_that_only_goes_to_zero_is_put_back() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SINK@", "Volume: 0.65\n");
        let plan = plan_45("l1", &[set("audio.volume", "40%")], &sys, &paths);
        sys.fail("omarchy audio output volume +40", "no sink");
        let err = apply(&plan, &sys, &paths).err().unwrap();
        assert!(err.contains("no sink") && err.ends_with("The old value was put back"), "{err}");
        assert_eq!(sys.calls.borrow().last().unwrap(), "omarchy audio output volume +65");
        assert!(journal::last_change(&paths).is_none());

        // Nothing changed when the first half fails, so nothing is put back.
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SINK@", "Volume: 0.65\n");
        sys.fail("omarchy audio output volume -100", "no sink");
        let err = apply(&plan_45("l2", &[set("audio.volume", "40%")], &sys, &paths), &sys, &paths).err().unwrap();
        assert!(err.ends_with("no sink"), "{err}");
        assert!(!sys.ran("omarchy audio output volume +65"));

        // With the old level unknown, or the way back blocked too, it says so.
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.fail("omarchy audio output volume +40", "no sink");
        let err = apply(&plan_45("l3", &[set("audio.volume", "40%")], &sys, &paths), &sys, &paths).err().unwrap();
        assert!(err.ends_with("could not be put back"), "{err}");
    }

    #[test]
    fn an_undo_that_stops_halfway_carries_on_from_there() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("omarchy theme current", "Tokyo Night\n");
        let plan = plan_45("m1", &[cmd("theme set nord"), cmd("toggle nightlight")], &sys, &paths);
        apply(&plan, &sys, &paths).unwrap();
        let toggles = |sys: &FakeSystem| sys.calls.borrow().iter().filter(|c| *c == "omarchy toggle nightlight").count();
        sys.fail("omarchy theme set Tokyo Night", "busy");
        for _ in 0..2 {
            assert!(undo(&sys, &paths).unwrap_err().contains("busy"));
            // Once to apply it and once to undo it, however often undo is tried.
            assert_eq!(toggles(&sys), 2);
        }
        sys.reply("omarchy theme set Tokyo Night", "");
        assert_eq!(undo(&sys, &paths).unwrap(), "Set the theme to nord\nToggle the night light");
        assert_eq!(toggles(&sys), 2);
        assert_eq!(undo(&sys, &paths).unwrap_err(), "there is nothing to undo");
    }

    /// Goes through changes and undos in turn, until none is left to undo.
    fn story(lines: &str) {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("omarchy bar position", "top\n");
        for (n, line) in lines.split(['\n', ';']).enumerate() {
            let (what, rest) = line.trim().split_once(": ").unwrap();
            let failed = || undo(&sys, &paths).unwrap_err();
            match what {
                "theme now" => drop(sys.reply("omarchy theme current", rest)),
                "do" => {
                    let plan = plan_45(&format!("s{n}"), &rest.split(", ").map(cmd).collect::<Vec<_>>(), &sys, &paths);
                    apply(&plan, &sys, &paths).unwrap();
                }
                "breaks" => drop(sys.fail(&format!("omarchy {rest}"), "busy.")),
                "works" => drop(sys.reply(&format!("omarchy {rest}"), "")),
                "undone" => assert_eq!(undo(&sys, &paths).unwrap().replace('\n', ", "), rest, "{n}"),
                "fails" => assert_eq!(failed(), format!("`omarchy {rest}` failed: busy."), "{n}"),
                "warns" => assert!(
                    failed().ends_with(&format!("busy. If it fails once more, undo goes on to the change before it, \"{rest}\"")),
                    "{n}"
                ),
                "gives up" => assert!(failed().ends_with(&format!("busy. \"{rest}\" could not be undone and is passed over")), "{n}"),
                "last" => assert_eq!(sys.calls.borrow().last().unwrap(), &format!("omarchy {rest}"), "{n}"),
                _ => panic!("{line}"),
            }
        }
        assert_eq!(undo(&sys, &paths).unwrap_err(), "there is nothing to undo");
    }

    #[test]
    fn an_undo_that_keeps_failing_is_passed_over_and_not_before() {
        story(
            "theme now: Old; do: bar position bottom, toggle nightlight; do: theme set nord; breaks: theme set Old
            fails: theme set Old; fails: theme set Old; warns: Move the bar to the bottom, Toggle the night light
            undone: Move the bar to the bottom, Toggle the night light. \"Set the theme to nord\" could not be undone and is passed over",
        );
        // With nothing before it, there is nothing to go on to. With something
        // before it, it still comes first once it works.
        story(
            "theme now: Old; do: theme set nord; breaks: theme set Old
            fails: theme set Old; fails: theme set Old; fails: theme set Old; fails: theme set Old
            works: theme set Old; undone: Set the theme to nord
            do: toggle nightlight; do: theme set nord; breaks: theme set Old
            fails: theme set Old; fails: theme set Old; warns: Toggle the night light
            works: theme set Old; undone: Set the theme to nord; undone: Toggle the night light",
        );
        // Two of them.
        story(
            "theme now: Old; do: toggle nightlight; do: bar position bottom; do: theme set nord
            breaks: theme set Old; breaks: bar position top
            fails: theme set Old; fails: theme set Old; warns: Move the bar to the bottom
            fails: bar position top; fails: bar position top; warns: Toggle the night light
            undone: Toggle the night light. \"Set the theme to nord\" could not be undone and is passed over. \"Move the bar to the bottom\" could not be undone and is passed over",
        );
    }

    #[test]
    fn failures_are_counted_anew_after_a_change_and_when_an_undo_gets_further() {
        story(
            "theme now: Old; do: toggle nightlight; do: theme set nord; breaks: theme set Old
            fails: theme set Old; fails: theme set Old
            do: bar position bottom; undone: Move the bar to the bottom
            fails: theme set Old; fails: theme set Old; warns: Toggle the night light
            works: theme set Old; undone: Set the theme to nord; undone: Toggle the night light",
        );
        story(
            "theme now: Old; do: toggle nightlight; do: theme set nord, bar position bottom; breaks: bar position top
            fails: bar position top; fails: bar position top
            works: bar position top; breaks: theme set Old
            fails: theme set Old; fails: theme set Old; warns: Toggle the night light
            undone: Toggle the night light. \"Set the theme to nord, Move the bar to the bottom\" could not be undone and is passed over",
        );
    }

    #[test]
    fn a_change_is_given_up_once_part_of_an_older_one_is_undone() {
        story(
            "theme now: Old; do: bar position bottom, theme set nord; theme now: Nord; do: theme set gruvbox
            breaks: theme set Nord; breaks: bar position top
            fails: theme set Nord; fails: theme set Nord; warns: Move the bar to the bottom, Set the theme to nord
            gives up: Set the theme to gruvbox
            works: theme set Nord; works: bar position top
            undone: Move the bar to the bottom, Set the theme to nord; last: bar position top",
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_undo_is_told_even_when_it_cannot_be_noted() {
        use std::os::unix::fs::PermissionsExt;
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        apply(&plan_45("d1", &[cmd("toggle nightlight")], &sys, &paths), &sys, &paths).unwrap();
        sys.fail("omarchy toggle nightlight", "busy");
        // The journal is read as before, and takes no new line.
        let journal = std::fs::read(paths.journal()).unwrap();
        std::fs::set_permissions(paths.journal(), std::fs::Permissions::from_mode(0o444)).unwrap();
        for _ in 0..4 {
            let why = undo(&sys, &paths).unwrap_err();
            assert!(why.contains("busy") && why.contains("could not open the journal"), "{why}");
        }
        assert_eq!(std::fs::read(paths.journal()).unwrap(), journal);
    }

    #[test]
    fn a_moved_menu_entry_is_opened_by_its_new_id() {
        let (sys, paths) = (FakeSystem::default(), crate::menu::tests::with_menu(crate::menu::tests::MENU_4_6));
        apply(&plan_46("n1", &[cmd("menu summon update.timezone")], &sys, &paths), &sys, &paths).unwrap();
        assert!(sys.ran("omarchy menu summon setup.region.timezone"));
        assert!(!sys.ran("omarchy menu summon update.timezone"));
    }
}

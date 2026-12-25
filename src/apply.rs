//! Carries out a plan and records how to reverse it.

use crate::action::Action;
use crate::bind;
use crate::files;
use crate::journal::{self, Entry, Undo};
use crate::lua;
use crate::plan::{Plan, Step};
use crate::policy::{self, Revert, Rule};
use crate::renames::Rename;
use crate::settings::{self, Edit, Kind, LineEdit, Setting, Store};
use crate::switch::{self, Switch};
use crate::system::{words, Paths, System};
use std::path::Path;

pub struct Applied {
    pub summary: String,
    pub undoable: bool,
    /// Something the user should know about a change that was made.
    pub note: Option<String>,
}

fn omarchy(sys: &dyn System, argv: &[String]) -> Result<String, String> {
    let out = sys.run("omarchy", argv).map_err(|e| format!("could not run omarchy: {e}"))?;
    if out.ok {
        Ok(out.stdout)
    } else {
        let why = if out.stderr.trim().is_empty() { out.stdout.trim() } else { out.stderr.trim() };
        Err(format!("`omarchy {}` failed: {why}", argv.join(" ")))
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
            match pairs.iter().find(|(from, _)| from == value) {
                Some((_, to)) => with_value(to),
                None => Undo::None,
            }
        }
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

fn reload_hyprland(sys: &dyn System) {
    let _ = sys.run("hyprctl", &words(&["reload"]));
}

/// What Hyprland has against its config, one line each. Empty when it
/// accepted all of it.
fn config_errors(sys: &dyn System) -> Result<Vec<String>, String> {
    match sys.run("hyprctl", &words(&["configerrors"])) {
        Ok(out) if out.ok => Ok(out.stdout.lines().map(str::trim).filter(|line| !line.is_empty()).map(String::from).collect()),
        Ok(out) => Err(format!("hyprctl could not check the config: {}", out.stderr.trim())),
        Err(e) => Err(format!("hyprctl could not run: {e}")),
    }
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
    undo: Vec<Undo>,
    note: Option<String>,
}

impl From<Vec<Undo>> for Landed {
    fn from(undo: Vec<Undo>) -> Self {
        Landed { undo, note: None }
    }
}

/// `text` with the line ending in `marker` swapped for `line`, or with
/// `line` added if no line has the marker. A new line goes at the end, or in
/// front of the `return` a file ends with. Returns the old line. Everything
/// else in the file stays as it is, to the byte.
fn swap_line(text: &str, marker: &str, line: Option<&str>) -> Result<(String, Option<String>), String> {
    if let Some(at) = lua::marked(text, marker) {
        let old = text[at.clone()].trim_end_matches(['\r', '\n']).to_string();
        let new = line.map(|line| format!("{line}\n")).unwrap_or_default();
        return Ok((format!("{}{new}{}", &text[..at.start], &text[at.end..]), Some(old)));
    }
    let Some(line) = line else { return Ok((text.to_string(), None)) };
    let at = lua::room_for_a_line(text).ok_or(lua::BROKEN)?;
    let (before, after) = text.split_at(at);
    let gap = if before.is_empty() || before.ends_with('\n') { "" } else { "\n" };
    Ok((format!("{before}{gap}{line}\n{after}"), None))
}

/// Writes lines into the user's Hyprland files, each file once, then asks Lua
/// whether it still loads and Hyprland whether it still likes its config. If
/// not, every file goes back the way it was. An error that was there before is
/// not held against the change, but it can keep the change from working.
fn edit_lines(edits: &[LineEdit], sys: &dyn System) -> Result<Landed, String> {
    edit_lines_with(&config_errors(sys).unwrap_or_default(), edits, sys)
}

/// As `edit_lines`, with the errors that are in the config already.
fn edit_lines_with(known: &[String], edits: &[LineEdit], sys: &dyn System) -> Result<Landed, String> {
    let mut originals: Vec<(&Path, String)> = Vec::new();
    // Says so when a file could not be put back. The user has to know. Hyprland
    // may have read a new file by itself, so it is told about the old ones.
    let put_back = |originals: &[(&Path, String)], why: String| {
        let stuck: Vec<String> = originals
            .iter()
            .rev()
            .filter_map(|(path, text)| files::replace(path, text).err().map(|e| format!("{} could not be put back: {e}", path.display())))
            .collect();
        if !originals.is_empty() {
            reload_hyprland(sys);
        }
        if stuck.is_empty() {
            why
        } else {
            format!("{why}. {}", stuck.join(". "))
        }
    };
    let mut olds: Vec<Option<String>> = vec![None; edits.len()];
    for edit in edits {
        let path = edit.path.as_path();
        // All lines of a file go in with the first of them.
        if originals.iter().any(|(done, _)| *done == path) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(path) else {
            return Err(put_back(&originals, format!("{} is missing. Is this an Omarchy desktop?", path.display())));
        };
        let mut next = text.clone();
        for (edit, old) in edits.iter().zip(&mut olds).filter(|(edit, _)| edit.path == path) {
            (next, *old) = match swap_line(&next, &edit.marker, edit.line.as_deref()) {
                Ok(swapped) => swapped,
                Err(why) => return Err(put_back(&originals, format!("{}: {why}", path.display()))),
            };
        }
        if let Err(why) = lua::replace(path, &text, &next, sys) {
            return Err(put_back(&originals, why));
        }
        originals.push((path, text));
    }
    reload_hyprland(sys);
    let errors = match config_errors(sys) {
        Ok(errors) => new_errors(known, &errors).join("\n"),
        // If the config cannot be checked, treat the edit as unsafe.
        Err(why) => why,
    };
    if !errors.is_empty() {
        return Err(put_back(&originals, format!("Hyprland rejected the change, so it was taken back out: {errors}")));
    }
    let note = known.first().map(|error| {
        format!(
            "Your Hyprland config already had an error in it, which can keep this from working: {}",
            error.chars().take(200).collect::<String>()
        )
    });
    let undo = edits.iter().zip(olds).map(|(edit, line)| Undo::Line {
        path: edit.path.clone(),
        marker: edit.marker.clone(),
        line,
        under: None,
    });
    Ok(Landed { undo: undo.collect(), note })
}

/// Sets `keys` in a JSON file to `value`, or removes the key for `None`.
/// Returns what was there.
fn set_json(path: &Path, keys: &[String], value: Option<&serde_json::Value>) -> Result<Option<serde_json::Value>, String> {
    let name = path.display();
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
    files::replace(path, &out).map_err(|e| format!("could not write {name}: {e}"))?;
    Ok(old)
}

/// A new line of Lua in one of the user's Hyprland files, tagged so undo
/// can find it.
fn add_line(path: std::path::PathBuf, lua: &str, tag: &str, sys: &dyn System) -> Result<Landed, String> {
    let marker = format!("-- makase:{tag}");
    edit_lines(
        &[LineEdit {
            path,
            line: Some(format!("{lua} {marker}")),
            marker,
        }],
        sys,
    )
}

/// Carries out one step. The undo records come back in the order the changes
/// were made.
fn run_step(step: &Step, tag: &str, sys: &dyn System, paths: &Paths) -> Result<Landed, String> {
    match &step.action {
        _ if step.already => Ok(Landed::default()),
        // One flip away from the way it should be.
        Action::Cmd { argv } if switch::of(argv).is_some() => {
            omarchy(sys, &step.runs)?;
            Ok(vec![Undo::Run { argv: step.runs.clone() }].into())
        }
        Action::Cmd { argv } => {
            let rule = policy::find(argv).ok_or("that command is no longer allowed")?;
            policy::check(rule, argv)?;
            if step.runs.is_empty() {
                return Err("that plan was not built on this machine".into());
            }
            let undo = revert_for(rule, argv, step.renamed, sys, paths);
            omarchy(sys, &step.runs)?;
            Ok(vec![undo].into())
        }
        Action::Bind { .. } | Action::Unbind { .. } => add_line(paths.bindings(), &step.detail, tag, sys),
        Action::Start { .. } => add_line(paths.hypr_dir.join("autostart.lua"), &step.detail, tag, sys),
        Action::Set { key, to } => {
            let setting = settings::find(key).ok_or("that setting is no longer known")?;
            match settings::plan(setting, to, sys, paths)?.edit {
                Edit::Lines(edits) => edit_lines(&edits, sys),
                Edit::Json { path, keys, value } => {
                    let old = set_json(&path, &keys, Some(&value))?;
                    Ok(vec![Undo::Json { path, keys, value: old }].into())
                }
                Edit::Run { run, undo } => {
                    for (n, argv) in run.iter().enumerate() {
                        let Err(why) = omarchy(sys, argv) else { continue };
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
            }
        }
        Action::Ask { .. } | Action::Handoff { .. } => Err("there is nothing to apply".into()),
    }
}

/// How far undoing a list of changes got.
struct RolledBack {
    /// How many entries of the list, counted from its start, are still to be
    /// undone. 0 when all went well.
    left: usize,
    result: Result<(), String>,
}

/// Reverses changes, last one first, and stops at the first that fails.
fn roll_back(undo: &[Undo], sys: &dyn System) -> RolledBack {
    // Looked at first, so that half a change of keys is not left behind.
    if let Err(why) = undo.iter().try_for_each(is_as_written) {
        return RolledBack {
            left: undo.len(),
            result: Err(why),
        };
    }
    let mut touched_hyprland = false;
    let mut left = undo.len();
    let mut result = Ok(());
    for step in undo.iter().rev() {
        result = reverse(step, undo, sys);
        if result.is_err() {
            break;
        }
        touched_hyprland |= matches!(step, Undo::Line { .. });
        left -= 1;
    }
    if touched_hyprland {
        reload_hyprland(sys);
    }
    RolledBack { left, result }
}

/// Refuses a line of key bindings that holds more than Makase wrote. All of the
/// line would go, and what the user put on it with it.
fn is_as_written(undo: &Undo) -> Result<(), String> {
    let Undo::Line { path, marker, .. } = undo else { return Ok(()) };
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let Some(at) = lua::marked(&text, marker) else { return Ok(()) };
    let line = text[..at.start].matches('\n').count();
    if bind::calls(&text).iter().flatten().any(|call| call.line == line && call.mark.is_none()) {
        return Err(format!(
            "line {} of {} has more on it than Makase wrote, so it was left alone. Take out what you do not want by hand",
            line + 1,
            path.display()
        ));
    }
    Ok(())
}

/// Whether undo puts back a line that gave the text box its key and is no
/// longer in the file. Two lines on one key would both run at one press.
///
/// The lines the same undo is about do not count as a key the box has.
fn gives_back(text: &str, line: &str, under: Option<&str>, all: &[Undo], sys: &dyn System) -> Result<bool, String> {
    let Some(old) = bind::setups_call(line) else { return Ok(true) };
    let keys = old.key();
    let calls = bind::calls(text).ok_or(lua::BROKEN)?;
    if let Some(odd) = calls.iter().find(|call| !call.sure && call.names(keys)) {
        return Err(format!("Makase cannot tell what line {} does to {keys}, so it left the file alone", odd.line + 1));
    }
    let taken = match bind::on(&calls, keys).last() {
        Some(now) => under != Some(&now.text),
        // The key was free when setup bound it. The file may not show that it
        // is taken by now, but Omarchy's list does.
        None if !line.contains("unbind(") => {
            let list = omarchy(sys, &words(&["menu", "keybindings", "--print"])).unwrap_or_default();
            bind::conflicts(&list, keys).iter().any(|does| does != "Makase")
        }
        None => false,
    };
    let goes = |call: &bind::Call| all.iter().any(|undo| matches!(undo, Undo::Line { marker, .. } if Some(marker) == call.mark.as_ref()));
    if !taken {
        return Ok(true);
    }
    if bind::box_calls(&calls).any(|call| call.sure && !goes(call)) {
        return Ok(false);
    }
    Err(format!(
        "{keys} does something else now, so this would leave no key for Makase. Pick one in a terminal: makase setup --key \"SUPER + Y\""
    ))
}

/// Reverses one change of `all` that are undone together.
fn reverse(step: &Undo, all: &[Undo], sys: &dyn System) -> Result<(), String> {
    match step {
        Undo::None => Ok(()),
        Undo::Run { argv } => omarchy(sys, argv).map(|_| ()),
        Undo::Line { path, marker, line, under } => {
            let text = std::fs::read_to_string(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
            let at_path = |why: String| format!("{}: {why}", path.display());
            if let Some(line) = line.as_deref().filter(|_| lua::marked(&text, marker).is_none()) {
                if !gives_back(&text, line, under.as_deref(), all, sys).map_err(at_path)? {
                    return Ok(());
                }
            }
            let (next, _) = swap_line(&text, marker, line.as_deref()).map_err(at_path)?;
            if next == text {
                return Ok(());
            }
            lua::replace(path, &text, &next, sys)
        }
        Undo::Json { path, keys, value } => set_json(path, keys, value.as_ref()).map(|_| ()),
    }
}

/// What to tell the user when a setting was written and Hyprland still says
/// something else, most often because another file sets it as well.
fn not_in_effect(action: &Action, sys: &dyn System, paths: &Paths) -> Option<String> {
    let Action::Set { key, to } = action else { return None };
    let setting = settings::find(key).filter(|setting| matches!(setting.store, Store::Hypr { .. }))?;
    let wanted = match setting.kind {
        Kind::Int { .. } | Kind::Float { .. } => settings::number(to.parse().ok()?),
        Kind::Bool if to == "on" || to == "off" => to.clone(),
        _ => return None,
    };
    // It gets a moment to read its files again.
    for wait in [0, 60, 200] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        if settings::now(setting, sys, paths)? == wanted {
            return None;
        }
    }
    if key.starts_with("general.gaps") && Switch::Gaps.is_on(sys) == Some(false) {
        return Some("Window gaps are turned off, so this shows once they are back on. For that, type: turn on the gaps".into());
    }
    let now = settings::now(setting, sys, paths)?;
    Some(format!("{} still reads {now}, so something else in your Hyprland config sets it too.", setting.name))
}

pub fn apply(plan: &Plan, sys: &dyn System, paths: &Paths) -> Result<Applied, String> {
    carry_out(plan, false, Vec::new(), sys, paths)
}

/// The lines of the settings that `steps` starts with, one for each step, when
/// there are several to write together. Stops at the first step that has to
/// see the ones before it carried out. One that sets the same thing again
/// counts from the new value. The keyboard options share a line, and are left
/// out too.
fn lines_in_a_row(steps: &[Step], sys: &dyn System, paths: &Paths) -> Option<Vec<LineEdit>> {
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
    if row.len() < 2 || config_errors(sys) != Ok(Vec::new()) {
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

/// As `apply`. With `setup` it is for the key that setup binds to open the box,
/// which `makase undo` steps over. `gone` is for a change that makes other lines
/// needless: the caller takes those out after it, and undo puts them back.
pub fn carry_out(plan: &Plan, setup: bool, gone: Vec<Undo>, sys: &dyn System, paths: &Paths) -> Result<Applied, String> {
    let mut undo: Vec<Undo> = Vec::new();
    let mut note = None;
    let mut n = 0;
    while n < plan.steps.len() {
        let (steps, landed) = match lines_in_a_row(&plan.steps[n..], sys, paths) {
            Some(lines) => (lines.len(), edit_lines_with(&[], &lines, sys)),
            None => (1, run_step(&plan.steps[n], &format!("{}.{n}", plan.id), sys, paths)),
        };
        match landed {
            Ok(landed) => {
                undo.extend(landed.undo);
                note = note.or(landed.note);
                n += steps;
            }
            // A plan lands whole or not at all.
            Err(why) if n == 0 => return Err(why),
            Err(why) => {
                return Err(match roll_back(&undo, sys).result {
                    Ok(()) if undo.iter().all(|u| *u != Undo::None) => format!("{why}. The earlier steps were undone"),
                    _ => format!("{why}. Some earlier steps could not be undone"),
                });
            }
        }
    }
    undo.extend(gone);
    let note = note.or_else(|| plan.steps.iter().find_map(|step| not_in_effect(&step.action, sys, paths)));
    let mut undoable = !undo.is_empty() && undo.iter().all(|u| *u != Undo::None);
    let entry = Entry {
        id: plan.id.clone(),
        at: journal::now(),
        summary: plan.summary.clone(),
        undo,
        setup,
        failed: 0,
    };
    if let Err(why) = journal::record_applied(paths, entry.clone()) {
        // A change nobody can undo later is taken back now. One that cannot
        // be taken back has happened, and is not reported as a failure.
        if undoable {
            return Err(match roll_back(&entry.undo, sys).result {
                Ok(()) => format!("{why}. The change was undone"),
                Err(_) => format!("{why}. The change was made and cannot be undone from here"),
            });
        }
        undoable = false;
    }
    Ok(Applied {
        summary: plan.summary.clone(),
        undoable,
        note,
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

/// Reverses the most recent change and returns its summary.
///
/// A change whose undo keeps failing is still tried first every time. Only when
/// it fails again is the one before it undone. Once any of that one is, the
/// failed one is given up: its old value would be the wrong one by then.
pub fn undo(sys: &dyn System, paths: &Paths) -> Result<String, String> {
    let mut changes = journal::changes(paths);
    let mut stuck: Vec<Entry> = Vec::new();
    let mut first_error = None;
    while let Some(entry) = changes.pop() {
        if entry.undo.iter().all(|u| *u == Undo::None) {
            // Step past it so the next undo reaches the change before.
            journal::record_undone(paths, &entry.id)?;
            return Err(format!("{} has no automatic undo", quoted(&entry.summary)));
        }
        let RolledBack { left, result } = roll_back(&entry.undo, sys);
        let got_further = entry.undo[left..].iter().any(|undo| *undo != Undo::None);
        let passed = if got_further { stuck.as_slice() } else { &[] };
        let past = |said: String| {
            let all = passed.iter().map(|gone| format!("{} could not be undone and is passed over", quoted(&gone.summary)));
            all.fold(said, |said, more| and_then(&said, &more))
        };
        let Err(why) = result else {
            journal::record_tried(paths, &entry.id, 0, passed)?;
            let part = if entry.undo.contains(&Undo::None) {
                ". One part of it has no automatic undo"
            } else {
                ""
            };
            return Ok(past(format!("{}{part}", entry.summary)));
        };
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
    use crate::system::fake::{temp_paths, FakeSystem};
    use crate::system::Paths;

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

    #[test]
    fn a_setter_is_probed_by_running_it_bare() {
        let sys = FakeSystem::default();
        sys.reply("omarchy bar position", "top\n");
        let paths = temp_paths();
        apply(&plan_for("a2", cmd("bar position bottom"), &sys), &sys, &paths).unwrap();
        undo(&sys, &paths).unwrap();
        assert!(sys.ran("omarchy bar position top"));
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
        apply(&plan_for("a4", cmd("toggle animations off"), &sys), &sys, &paths).unwrap();
        undo(&sys, &paths).unwrap();
        assert!(sys.ran("omarchy toggle animations on"));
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
        assert!(sys.ran("hyprctl reload") && sys.ran("hyprctl configerrors"));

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
        sys.once("hyprctl configerrors", "\n\n");
        sys.reply("hyprctl configerrors", "bindings.lua:2: attempt to call a nil value\n");

        let err = apply(&plan, &sys, &paths).err().unwrap();
        assert!(err.contains("taken back out"), "{err}");
        assert_eq!(std::fs::read_to_string(paths.bindings()).unwrap(), "-- mine\n");
        assert!(journal::last_change(&paths).is_none());
    }

    #[test]
    fn binding_needs_an_omarchy_config() {
        let sys = FakeSystem::default();
        let paths = temp_paths();
        let err = apply(&plan_for("b3", bind_action(), &sys), &sys, &paths).err().unwrap();
        assert!(err.contains("is missing"), "{err}");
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
        assert!(sys.ran("hyprctl reload") && sys.ran("hyprctl configerrors"));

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
    fn a_setting_hyprland_rejects_is_rolled_back() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let look = paths.hypr_dir.join("looknfeel.lua");
        std::fs::write(&look, "-- mine\n").unwrap();
        let plan = plan_45("d3", &[set("decoration.rounding", "8")], &sys, &paths);
        sys.once("hyprctl configerrors", "\n\n");
        sys.reply("hyprctl configerrors", "looknfeel.lua:2: bad value\n");
        assert!(apply(&plan, &sys, &paths).err().unwrap().contains("taken back out"));
        assert_eq!(read(look), "-- mine\n");
        assert!(journal::last_change(&paths).is_none());
    }

    #[test]
    fn an_error_that_was_in_the_config_before_does_not_block_a_change() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let look = paths.hypr_dir.join("looknfeel.lua");
        std::fs::write(&look, "-- mine\n").unwrap();
        let old = "monitors.lua:4: unknown option misc.old_thing\n";
        sys.reply("hyprctl configerrors", old);
        let done = apply(&plan_45("d4", &[set("decoration.rounding", "8")], &sys, &paths), &sys, &paths).unwrap();
        assert!(done.undoable && read(look.clone()).contains("rounding = 8"));
        assert!(done.note.unwrap().contains("misc.old_thing"));
        undo(&sys, &paths).unwrap();
        assert_eq!(read(look.clone()), "-- mine\n");

        // A new one next to it still takes the change out.
        sys.once("hyprctl configerrors", old);
        sys.once("hyprctl configerrors", &format!("{old}looknfeel.lua:2: bad value\n"));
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
        sys.fail("hyprctl configerrors", "no answer");
        assert!(apply(&plan, &sys, &paths).err().unwrap().contains("no answer"));
        assert_eq!(read(look), "-- mine\n");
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
    fn the_old_background_comes_back_on_undo() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let pictures = paths.home.join("Pictures");
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::create_dir_all(paths.omarchy_state.join("current")).unwrap();
        for name in ["old.png", "new.png"] {
            std::fs::write(pictures.join(name), "x").unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(pictures.join("old.png"), paths.background()).unwrap();
        let action = Action::Cmd {
            argv: vec!["theme".into(), "bg".into(), "set".into(), "new".into()],
        };
        assert!(apply(&plan_45("g1", &[action], &sys, &paths), &sys, &paths).unwrap().undoable);
        assert!(sys.ran(&format!("omarchy theme bg set {}", pictures.join("new.png").display())));
        undo(&sys, &paths).unwrap();
        assert!(sys.ran(&format!("omarchy theme bg set {}", pictures.join("old.png").canonicalize().unwrap().display())));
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

    #[test]
    fn a_new_line_goes_before_a_trailing_return() {
        // Nothing may follow `return` in Lua, so appending after it would
        // stop the whole file from parsing. Comments after it stay put.
        let text = "local animation = {}\nreturn animation\n-- the end\n\n";
        let (next, old) = swap_line(text, "-- makase:set:x", Some("hl.config({}) -- makase:set:x")).unwrap();
        assert_eq!(old, None);
        assert_eq!(next, "local animation = {}\nhl.config({}) -- makase:set:x\nreturn animation\n-- the end\n\n");

        // A bare return, and one returning a table, count too.
        for text in ["x = 1\nreturn\n", "x = 1\nreturn { a = 1 }\n"] {
            let (next, _) = swap_line(text, "-- makase:set:x", Some("y = 2 -- makase:set:x")).unwrap();
            assert!(next.starts_with("x = 1\ny = 2 -- makase:set:x\nreturn"), "{next}");
        }
    }

    #[test]
    fn a_new_line_still_appends_without_a_trailing_return() {
        for text in [
            "-- mine\n",
            // An indented return belongs to an inner block.
            "if x then\n  return\nend\n",
            // An assignment to a name starting with `return` is not one.
            "returning = 1\n",
        ] {
            let (next, old) = swap_line(text, "-- makase:set:x", Some("y = 2 -- makase:set:x")).unwrap();
            assert_eq!(old, None);
            assert_eq!(next, format!("{text}y = 2 -- makase:set:x\n"), "{text}");
        }
    }

    #[test]
    fn a_marked_line_before_a_return_is_swapped_in_place() {
        let text = "hl.config({ a = 1 }) -- makase:set:x\nreturn animation\n";
        let (next, old) = swap_line(text, "-- makase:set:x", Some("hl.config({ a = 2 }) -- makase:set:x")).unwrap();
        assert_eq!(old.as_deref(), Some("hl.config({ a = 1 }) -- makase:set:x"));
        assert_eq!(next, "hl.config({ a = 2 }) -- makase:set:x\nreturn animation\n");

        // Undoing it removes the line and leaves the return alone.
        let (next, _) = swap_line(&next, "-- makase:set:x", None).unwrap();
        assert_eq!(next, "return animation\n");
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
        let text = "-- mine\r\nx = 1 -- makase:set:x\r\n\r\n-- no newline at the end";
        let (next, old) = swap_line(text, "-- makase:set:x", Some("y -- makase:set:x")).unwrap();
        assert_eq!(old.as_deref(), Some("x = 1 -- makase:set:x"));
        assert_eq!(next, "-- mine\r\ny -- makase:set:x\n\r\n-- no newline at the end");
        assert_eq!(swap_line(text, "-- makase:set:other", None).unwrap(), (text.to_string(), None));
    }

    #[test]
    fn a_file_that_is_already_broken_is_left_alone() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let before = "o.bind(\"SUPER + X\", {\n";
        std::fs::write(paths.bindings(), before).unwrap();
        let err = apply(&plan_for("k2", bind_action(), &sys), &sys, &paths).err().unwrap();
        assert!(err.contains("bindings.lua: it has a Lua error in it already"), "{err}");
        assert_eq!(read(paths.bindings()), before);
        assert!(!sys.ran("hyprctl reload"));
    }

    /// Answers like the machine underneath, except that Lua reads a file up
    /// to the change and not after it.
    struct LuaBreaksOn<'a>(&'a FakeSystem, &'a str);

    impl System for LuaBreaksOn<'_> {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<crate::system::Output> {
            let out = self.0.run(program, args)?;
            if program == "luac" && std::fs::read_to_string(args.last().unwrap()).unwrap().contains(self.1) {
                return Ok(crate::system::Output {
                    ok: false,
                    stderr: "luac: looknfeel.lua:2: unexpected symbol\n".into(),
                    ..Default::default()
                });
            }
            Ok(out)
        }
    }

    /// Answers like the machine underneath, except that Hyprland tells the
    /// corner radius from the file, and does not take one of 9.
    struct ReadsRounding<'a>(&'a FakeSystem, &'a Paths);

    impl System for ReadsRounding<'_> {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<crate::system::Output> {
            let out = self.0.run(program, args)?;
            let text = read(self.1.hypr_dir.join("looknfeel.lua"));
            let radius = text.rsplit_once("rounding = ").map_or("0", |(_, rest)| rest.split(' ').next().unwrap());
            let stdout = match args.join(" ").as_str() {
                "getoption decoration:rounding -j" => format!("{{\"option\":\"decoration:rounding\",\"int\":{radius}}}"),
                "configerrors" if radius == "9" => "looknfeel.lua:4: bad radius\n".into(),
                _ => return Ok(out),
            };
            Ok(crate::system::Output { stdout, ..out })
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
        assert_eq!(times(&fake, "hyprctl reload"), 2);
        assert!(journal::last_change(&paths).is_none());

        // A step in front of them is undone, and one after them never runs.
        let steps = [&[cmd("bar position bottom")], &settings[..], &[cmd("theme set nord")]].concat();
        let why = apply(&plan_45("p2", &steps, &fake, &paths), &sys, &paths).err().unwrap();
        assert!(why.contains("bad radius") && why.ends_with("The earlier steps were undone"), "{why}");
        assert!(fake.ran("omarchy bar position top") && !fake.ran("omarchy theme set nord"));
        assert_eq!((read(look.clone()), read(input.clone())), (old.into(), "-- mine".into()));

        // The same when one of the files is not there. Hyprland may have read
        // the other one by itself by then.
        std::fs::remove_file(&input).unwrap();
        let before = times(&fake, "hyprctl reload");
        let why = apply(&plan, &sys, &paths).err().unwrap();
        assert!(why.contains("input.lua is missing"), "{why}");
        assert_eq!(read(look), old);
        assert_eq!(times(&fake, "hyprctl reload"), before + 1);
        assert!(journal::last_change(&paths).is_none());
    }

    /// Answers like the machine underneath, except that Hyprland says the same
    /// of a border of 9 and of a corner radius of 9.
    struct SaysTheSame<'a>(&'a FakeSystem, &'a Paths);

    impl System for SaysTheSame<'_> {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<crate::system::Output> {
            let out = self.0.run(program, args)?;
            if args.join(" ") != "configerrors" {
                return Ok(out);
            }
            let text = read(self.1.hypr_dir.join("looknfeel.lua"));
            let bad = text.lines().enumerate().filter(|(_, line)| line.contains(" = 9 "));
            let stdout = bad.map(|(n, _)| format!("looknfeel.lua:{}: value out of range\n", n + 1)).collect();
            Ok(crate::system::Output { stdout, ..out })
        }
    }

    #[test]
    fn a_refused_setting_does_not_hide_behind_an_error_that_another_one_clears() {
        let (fake, paths) = (FakeSystem::default(), temp_paths());
        let sys = SaysTheSame(&fake, &paths);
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
        // Two good ones land, and the user hears of the error that was there.
        let plan = plan_45("t3", &[set("general.border_size", "3"), set("decoration.rounding", "8")], &fake, &paths);
        let note = apply(&plan, &sys, &paths).unwrap().note.unwrap();
        assert!(note.contains("already had an error"), "{note}");
        assert!(read(look.clone()).contains("border_size = 3") && read(look.clone()).contains("rounding = 8"));
        undo(&sys, &paths).unwrap();
        assert_eq!(read(look), old);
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
        assert_eq!((times(&sys, "hyprctl reload"), times(&sys, "hyprctl configerrors")), (1, 2));
        // Once before the one write of the file and once after it.
        assert_eq!(times(&sys, &format!("luac -p -- {}", look.display())), 2);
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
        assert_eq!(times(&fake, "hyprctl reload"), 2);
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
        apply(&plan, &LuaBreaksOn(&fake, "-- odd"), &paths).unwrap();
        assert!(read(look).contains("rounding = 8"));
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
    fn a_change_that_cannot_be_recorded_is_taken_back() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        std::fs::write(paths.bindings(), "-- mine\n").unwrap();
        // Nothing can be written to a folder.
        std::fs::create_dir_all(paths.journal()).unwrap();
        let why = apply(&plan_for("j1", bind_action(), &sys), &sys, &paths).err().unwrap();
        assert!(why.ends_with("The change was undone"), "{why}");
        assert_eq!(read(paths.bindings()), "-- mine\n");
        // This one has happened, and there is no way back from it.
        assert!(!apply(&plan_for("j2", cmd("system lock"), &sys), &sys, &paths).unwrap().undoable);
        assert!(sys.ran("omarchy system lock"));
    }

    #[cfg(unix)]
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
        };
        let err = edit_lines(&[edit(&first), edit(&second)], &sys).unwrap_err();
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

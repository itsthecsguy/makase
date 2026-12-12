//! Carries out a plan and records how to reverse it.

use crate::action::Action;
use crate::journal::{self, Entry, Undo};
use crate::plan::{Plan, Step};
use crate::policy::{self, Revert, Rule};
use crate::renames::Rename;
use crate::settings::{self, Edit, LineEdit};
use crate::system::{words, Paths, System};
use std::path::Path;

pub struct Applied {
    pub summary: String,
    pub undoable: bool,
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

/// `None` when Hyprland accepted the config.
fn config_errors(sys: &dyn System) -> Option<String> {
    match sys.run("hyprctl", &words(&["configerrors"])) {
        Ok(out) if out.ok && out.stdout.trim().is_empty() => None,
        Ok(out) if out.ok => Some(out.stdout.trim().to_string()),
        // If the config cannot be checked, treat the edit as unsafe.
        Ok(out) => Some(format!("hyprctl could not check the config: {}", out.stderr.trim())),
        Err(e) => Some(format!("hyprctl could not run: {e}")),
    }
}

/// `text` with the line ending in `marker` swapped for `line`, or with
/// `line` added at the end if no line has the marker. Returns the old line.
fn swap_line(text: &str, marker: &str, line: Option<&str>) -> (String, Option<String>) {
    let mut old = None;
    let mut out = String::with_capacity(text.len() + 80);
    for current in text.lines() {
        if old.is_none() && current.trim_end().ends_with(marker) {
            old = Some(current.to_string());
            if let Some(line) = line {
                out.push_str(line);
                out.push('\n');
            }
        } else {
            out.push_str(current);
            out.push('\n');
        }
    }
    if let (None, Some(line)) = (&old, line) {
        out.push_str(line);
        out.push('\n');
    }
    (out, old)
}

/// Writes lines into the user's Hyprland files and asks Hyprland whether it
/// still likes its config. If not, every file goes back the way it was.
fn edit_lines(edits: &[LineEdit], sys: &dyn System) -> Result<Vec<Undo>, String> {
    let mut originals: Vec<(&Path, String)> = Vec::new();
    let mut undo = Vec::new();
    let put_back = |originals: &[(&Path, String)]| {
        for (path, text) in originals.iter().rev() {
            let _ = std::fs::write(path, text);
        }
    };
    for edit in edits {
        let path = edit.path.as_path();
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(_) => {
                put_back(&originals);
                return Err(format!("{} is missing. Is this an Omarchy desktop?", path.display()));
            }
        };
        let (next, old) = swap_line(&text, &edit.marker, edit.line.as_deref());
        if let Err(e) = std::fs::write(path, next) {
            put_back(&originals);
            return Err(format!("could not write {}: {e}", path.display()));
        }
        originals.push((path, text));
        undo.push(Undo::Line {
            path: edit.path.clone(),
            marker: edit.marker.clone(),
            line: old,
        });
    }
    reload_hyprland(sys);
    if let Some(errors) = config_errors(sys) {
        put_back(&originals);
        reload_hyprland(sys);
        return Err(format!("Hyprland rejected the change, so it was taken back out: {errors}"));
    }
    Ok(undo)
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
    std::fs::write(path, out).map_err(|e| format!("could not write {name}: {e}"))?;
    Ok(old)
}

/// A new line of Lua in one of the user's Hyprland files, tagged so undo
/// can find it.
fn add_line(path: std::path::PathBuf, lua: &str, tag: &str, sys: &dyn System) -> Result<Vec<Undo>, String> {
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
fn run_step(step: &Step, tag: &str, sys: &dyn System, paths: &Paths) -> Result<Vec<Undo>, String> {
    match &step.action {
        Action::Cmd { argv } => {
            let rule = policy::find(argv).ok_or("that command is no longer allowed")?;
            policy::check(rule, argv)?;
            let undo = revert_for(rule, argv, step.renamed, sys, paths);
            omarchy(sys, &step.renamed.map_or_else(|| argv.clone(), |r| r.to_new(argv)))?;
            Ok(vec![undo])
        }
        Action::Bind { .. } | Action::Unbind { .. } => add_line(paths.bindings(), &step.detail, tag, sys),
        Action::Start { .. } => add_line(paths.hypr_dir.join("autostart.lua"), &step.detail, tag, sys),
        Action::Set { key, to } => {
            let setting = settings::find(key).ok_or("that setting is no longer known")?;
            match settings::plan(setting, to, sys, paths)?.edit {
                Edit::Lines(edits) => edit_lines(&edits, sys),
                Edit::Json { path, keys, value } => {
                    let old = set_json(&path, &keys, Some(&value))?;
                    Ok(vec![Undo::Json { path, keys, value: old }])
                }
                Edit::Run { run, undo } => {
                    for argv in &run {
                        omarchy(sys, argv)?;
                    }
                    if undo.is_empty() {
                        return Ok(vec![Undo::None]);
                    }
                    // Undo walks its list backwards, so store these reversed.
                    Ok(undo.into_iter().rev().map(|argv| Undo::Run { argv }).collect())
                }
            }
        }
        Action::Ask { .. } | Action::Handoff { .. } => Err("there is nothing to apply".into()),
    }
}

/// Reverses changes, last one first. Returns whether any Hyprland file changed.
fn roll_back(undo: &[Undo], sys: &dyn System) -> Result<bool, String> {
    let mut touched_hyprland = false;
    for step in undo.iter().rev() {
        match step {
            Undo::None => {}
            Undo::Run { argv } => {
                omarchy(sys, argv)?;
            }
            Undo::Line { path, marker, line } => {
                let text = std::fs::read_to_string(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
                let (next, _) = swap_line(&text, marker, line.as_deref());
                std::fs::write(path, next).map_err(|e| format!("could not write {}: {e}", path.display()))?;
                touched_hyprland = true;
            }
            Undo::Json { path, keys, value } => {
                set_json(path, keys, value.as_ref())?;
            }
        }
    }
    if touched_hyprland {
        reload_hyprland(sys);
    }
    Ok(touched_hyprland)
}

pub fn apply(plan: &Plan, sys: &dyn System, paths: &Paths) -> Result<Applied, String> {
    let mut undo: Vec<Undo> = Vec::new();
    for (n, step) in plan.steps.iter().enumerate() {
        match run_step(step, &format!("{}.{n}", plan.id), sys, paths) {
            Ok(more) => undo.extend(more),
            // A plan lands whole or not at all.
            Err(why) if n == 0 => return Err(why),
            Err(why) => {
                return Err(match roll_back(&undo, sys) {
                    Ok(_) if undo.iter().all(|u| *u != Undo::None) => format!("{why}. The earlier steps were undone"),
                    _ => format!("{why}. Some earlier steps could not be undone"),
                });
            }
        }
    }
    let undoable = !undo.is_empty() && undo.iter().all(|u| *u != Undo::None);
    journal::record_applied(
        paths,
        Entry {
            id: plan.id.clone(),
            at: journal::now(),
            summary: plan.summary.clone(),
            undo,
        },
    )?;
    Ok(Applied {
        summary: plan.summary.clone(),
        undoable,
    })
}

/// Reverses the most recent change and returns its summary.
pub fn undo(sys: &dyn System, paths: &Paths) -> Result<String, String> {
    let entry = journal::last_change(paths).ok_or("there is nothing to undo")?;
    if entry.undo.iter().all(|u| *u == Undo::None) {
        // Step past it so the next undo reaches the change before.
        journal::record_undone(paths, &entry.id)?;
        return Err(format!("\"{}\" has no automatic undo", entry.summary));
    }
    roll_back(&entry.undo, sys)?;
    journal::record_undone(paths, &entry.id)?;
    if entry.undo.contains(&Undo::None) {
        return Ok(format!("{}. One part of it has no automatic undo", entry.summary));
    }
    Ok(entry.summary)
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
        sys.reply("hyprctl configerrors", "looknfeel.lua:2: bad value\n");
        assert!(apply(&plan, &sys, &paths).err().unwrap().contains("taken back out"));
        assert_eq!(read(look), "-- mine\n");
        assert!(journal::last_change(&paths).is_none());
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
        let ran = |sys: &FakeSystem| sys.calls.borrow().iter().filter(|c| c.starts_with("omarchy audio")).cloned().collect::<Vec<_>>();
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
}

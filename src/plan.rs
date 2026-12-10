//! Turns the model's actions into a plan the user can read and approve, or
//! refuses them.

use crate::action::{Action, BindTarget};
use crate::bind;
use crate::catalog::Catalog;
use crate::policy::{self, Arg, Rule, Tier};
use crate::renames::Rename;
use crate::settings;
use crate::system::{words, Paths, System};
use crate::wire::{is_talk, MAX_ACTIONS};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// One change. A plan has up to three, applied in order.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    pub action: Action,
    pub tier: Tier,
    /// One plain sentence.
    pub summary: String,
    /// The exact command or config line.
    pub detail: String,
    /// For a keybinding, what the keys do today.
    pub replaces: Option<String>,
    /// For a command this Omarchy knows under a newer name, that name. Worked
    /// out each time the plan is built, never read back from a saved plan.
    #[serde(skip)]
    pub renamed: Option<&'static Rename>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub id: String,
    pub steps: Vec<Step>,
    /// The highest tier of any step.
    pub tier: Tier,
    /// The steps' summaries, one per line. So are `detail` and `replaces`.
    pub summary: String,
    pub detail: String,
    pub replaces: Option<String>,
}

impl Plan {
    pub fn actions(&self) -> Vec<Action> {
        self.steps.iter().map(|step| step.action.clone()).collect()
    }

    /// True when this plan would show the user what `other` showed them:
    /// the same steps with the same wording, commands and warnings.
    pub fn reads_like(&self, other: &Plan) -> bool {
        let shown = |plan: &Plan| {
            let steps: Vec<_> = plan.steps.iter().map(|s| (s.tier, s.summary.clone(), s.detail.clone(), s.replaces.clone())).collect();
            (plan.tier, plan.summary.clone(), plan.detail.clone(), plan.replaces.clone(), steps)
        };
        shown(self) == shown(other)
    }
}

#[derive(Debug)]
pub enum Outcome {
    Plan(Plan),
    Question(String),
    Handoff(String),
}

const MAX_WORDS: usize = 8;
const MEDIA_TYPES: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp", "avif", "jxl", "mp4", "webm", "mkv", "mov"];

fn short(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(300).collect()
}

fn is_media(path: &Path) -> bool {
    let known = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| MEDIA_TYPES.contains(&e.to_ascii_lowercase().as_str()));
    known && path.is_file()
}

/// Letters and digits only, so `Tokyo Sunset` finds `tokyo-sunset.jpg`.
fn loose(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Where a background named without a path may live, best match first.
fn media_dirs(paths: &Paths) -> Vec<PathBuf> {
    let mut dirs = vec![paths.omarchy_state.join("current/theme/backgrounds")];
    if let Ok(theme) = std::fs::read_to_string(paths.omarchy_state.join("current/theme.name")) {
        let theme = theme.trim();
        if !theme.is_empty() && !theme.contains('/') && !theme.starts_with('.') {
            dirs.push(paths.omarchy_dir.join("backgrounds").join(theme));
        }
    }
    dirs.extend([
        paths.omarchy_dir.join("backgrounds"),
        paths.home.join("Pictures/Wallpapers"),
        paths.home.join("Pictures"),
        paths.home.join("Downloads"),
    ]);
    dirs
}

/// Turns what the user called a background into the path of a file that
/// exists. Omarchy would accept any path, so this is where a typo stops.
fn find_media(value: &str, paths: &Paths) -> Result<String, String> {
    let given = match value.strip_prefix("~/") {
        Some(rest) => paths.home.join(rest),
        None => PathBuf::from(value),
    };
    if given.is_absolute() {
        return if is_media(&given) {
            Ok(given.canonicalize().unwrap_or(given).to_string_lossy().into_owned())
        } else if given.exists() {
            Err(format!("{} is not a picture or a video", given.display()))
        } else {
            Err(format!("there is no file at {}", given.display()))
        };
    }
    let wanted = loose(value);
    if value.contains('/') || wanted.is_empty() {
        return Err(format!("`{value}` needs to be a full path or the name of a picture"));
    }
    let mut partial: Vec<PathBuf> = Vec::new();
    for dir in media_dirs(paths) {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| is_media(p)).collect();
        files.sort();
        for file in files {
            let name = loose(&file.file_name().unwrap_or_default().to_string_lossy());
            let stem = loose(&file.file_stem().unwrap_or_default().to_string_lossy());
            if name == wanted || stem == wanted {
                return Ok(file.to_string_lossy().into_owned());
            }
            if stem.contains(&wanted) && !partial.contains(&file) {
                partial.push(file);
            }
        }
    }
    match partial.as_slice() {
        [only] => Ok(only.to_string_lossy().into_owned()),
        [] => Err(format!("no picture called `{value}` in your backgrounds, Pictures or Downloads")),
        many => {
            let names: Vec<String> = many.iter().take(4).map(|p| p.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
            Err(format!("several pictures match `{value}`: {}. Say which one", names.join(", ")))
        }
    }
}

/// Checks a command against the allowlist and this machine, and fills in
/// the path of a background named without one.
fn command(argv: &[String], catalog: &Catalog, paths: &Paths) -> Result<(Vec<String>, &'static Rule), String> {
    if argv.is_empty() || argv.len() > MAX_WORDS {
        return Err("that is not a command Makase can run".into());
    }
    for word in argv {
        policy::clean_word(word, 200)?;
    }
    let rule = policy::find(argv).ok_or(format!("Makase does not run `omarchy {}`", argv.join(" ")))?;
    policy::check(rule, argv)?;
    if !catalog.supports(policy::route(rule)) {
        return Err(format!("this Omarchy version has no `omarchy {}`", rule.prefix.join(" ")));
    }
    let mut argv = argv.to_vec();
    for (value, spec) in argv[rule.prefix.len()..].iter_mut().zip(rule.args) {
        if matches!(spec, Arg::Media) {
            *value = find_media(value, paths)?;
        }
    }
    Ok((argv, rule))
}

/// Reads the current keybindings, once per plan.
fn listing<'a>(cache: &'a mut Option<String>, sys: &dyn System) -> Result<&'a str, String> {
    if cache.is_none() {
        // Without the current bindings there is no way to tell a new binding
        // from a replacement, so stop instead of guessing.
        let out = sys
            .run("omarchy", &words(&["menu", "keybindings", "--print"]))
            .ok()
            .filter(|o| o.ok)
            .ok_or("could not read the current keybindings")?;
        *cache = Some(out.stdout);
    }
    Ok(cache.as_deref().unwrap_or(""))
}

fn step(action: &Action, catalog: &Catalog, sys: &dyn System, paths: &Paths, bindings: &mut Option<String>) -> Result<Step, String> {
    match action {
        Action::Ask { .. } | Action::Handoff { .. } => Err("a question cannot be mixed with changes".into()),
        Action::Cmd { argv } => {
            let (argv, rule) = command(argv, catalog, paths)?;
            Ok(Step {
                tier: policy::tier(rule, &argv),
                summary: policy::summary(rule, &argv),
                // The action keeps the words the rules know; the plan shows
                // the command that will run.
                detail: format!("omarchy {}", catalog.modern(&argv).join(" ")),
                replaces: None,
                renamed: catalog.renamed(&argv),
                action: Action::Cmd { argv },
            })
        }
        Action::Bind { keys, label, target } => {
            let keys = bind::normalize_keys(keys)?;
            let target = match target {
                BindTarget::Run(argv) => BindTarget::Run(command(argv, catalog, paths)?.0),
                other => other.clone(),
            };
            bind::check_target(&target)?;
            // A target that names itself gets its own label, whatever came in.
            let label = bind::label_for(&target).unwrap_or_else(|| label.clone());
            bind::check_label(&label)?;
            let target = bind::settle_program(target, &paths.app_dirs);
            if let BindTarget::Omarchy(name) = &target {
                if !catalog.supports(&["launch", name]) {
                    return Err(format!("this Omarchy version has no `omarchy launch {name}`"));
                }
            }
            let summary = match &target {
                BindTarget::Key(chord) if *chord == keys => return Err(format!("{keys} already presses {chord}")),
                // The binding lives in the window manager, so no app sees the old key.
                BindTarget::Key(chord) => format!("{keys} presses {chord}, in every app"),
                _ => format!("Bind {keys} to {label}"),
            };
            let replaces = bind::find_conflict(listing(bindings, sys)?, &keys);
            // The binding outlives this plan, so it names the command the way
            // this Omarchy does.
            let written = match &target {
                BindTarget::Run(argv) => BindTarget::Run(catalog.modern(argv)),
                BindTarget::Omarchy(name) => match catalog.modern(&words(&["launch", name.as_str()])).as_slice() {
                    [_, new] => BindTarget::Omarchy(new.clone()),
                    _ => target.clone(),
                },
                other => other.clone(),
            };
            Ok(Step {
                tier: Tier::Confirm,
                summary,
                detail: bind::render(&keys, &label, &written, replaces.is_some()),
                replaces,
                renamed: None,
                action: Action::Bind { keys, label, target },
            })
        }
        Action::Unbind { keys } => {
            let keys = bind::normalize_keys(keys)?;
            let replaces = bind::find_conflict(listing(bindings, sys)?, &keys).ok_or(format!("nothing is bound to {keys}"))?;
            Ok(Step {
                tier: Tier::Confirm,
                summary: format!("Unbind {keys}"),
                detail: bind::render_unbind(&keys),
                replaces: Some(replaces),
                renamed: None,
                action: Action::Unbind { keys },
            })
        }
        Action::Set { key, to } => {
            let mut setting = settings::find(key).ok_or(format!("`{key}` is not a setting Makase knows"))?;
            // Theme colors are for an Omarchy with a command that sets one,
            // which is Omarchy A. There a Hyprland border color, which that
            // desktop does not have, becomes the theme color nearest to it.
            if catalog.sets_theme_colors() {
                setting = settings::theme_color_for(setting, paths).unwrap_or(setting);
            } else if settings::is_theme_color(setting) {
                return Err("this Omarchy has no command that changes one color of a theme".into());
            }
            let change = settings::plan(setting, to, sys, paths)?;
            Ok(Step {
                tier: setting.tier,
                summary: change.summary,
                detail: change.detail,
                replaces: None,
                renamed: None,
                action: Action::Set {
                    key: setting.key.into(),
                    to: to.clone(),
                },
            })
        }
        Action::Start { program } => {
            bind::check_program(program)?;
            Ok(Step {
                tier: Tier::Confirm,
                summary: format!("Start {program} at every login"),
                detail: format!("o.launch_on_start({})", bind::lua_string(program)),
                replaces: None,
                renamed: None,
                action: action.clone(),
            })
        }
    }
}

fn bound_keys(action: &Action) -> Option<&str> {
    match action {
        Action::Bind { keys, .. } | Action::Unbind { keys } => Some(keys),
        _ => None,
    }
}

pub fn build(id: &str, actions: &[Action], catalog: &Catalog, sys: &dyn System, paths: &Paths) -> Result<Outcome, String> {
    match actions {
        [] => return Err("there is nothing to do".into()),
        [Action::Ask { question }] => return Ok(Outcome::Question(short(question))),
        [Action::Handoff { reason }] => return Ok(Outcome::Handoff(short(reason))),
        _ if actions.len() > MAX_ACTIONS || actions.iter().any(is_talk) => {
            return Err(format!("Makase makes up to {MAX_ACTIONS} changes at a time"));
        }
        _ => {}
    }
    let mut bindings = None;
    let mut steps: Vec<Step> = Vec::new();
    for action in actions {
        let next = step(action, catalog, sys, paths, &mut bindings)?;
        if let Some(keys) = bound_keys(&next.action) {
            if steps.iter().any(|earlier| bound_keys(&earlier.action) == Some(keys)) {
                return Err(format!("{keys} is used twice"));
            }
        }
        steps.push(next);
    }
    let lines = |pick: fn(&Step) -> Option<&str>| steps.iter().filter_map(pick).collect::<Vec<_>>().join("\n");
    let replaces = lines(|s| s.replaces.as_deref());
    Ok(Outcome::Plan(Plan {
        id: id.into(),
        tier: if steps.iter().any(|s| s.tier == Tier::Confirm) { Tier::Confirm } else { Tier::Apply },
        summary: lines(|s| Some(&s.summary)),
        detail: lines(|s| Some(&s.detail)),
        replaces: (!replaces.is_empty()).then_some(replaces),
        steps,
    }))
}

/// Plan ids become file names, so only hex is accepted.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn new_id() -> String {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{:x}{:04x}", nanos, std::process::id() & 0xffff)
}

pub fn save(paths: &Paths, plan: &Plan) -> Result<(), String> {
    use std::io::Write;
    let path = paths.pending(&plan.id);
    // The plan names apps, sites and files, so nobody else gets to read it.
    crate::system::private_dir(&paths.state_dir).map_err(|e| e.to_string())?;
    crate::system::private_dir(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let json = serde_json::to_string(plan).map_err(|e| e.to_string())?;
    crate::system::open_private(&path, false)
        .and_then(|mut file| file.write_all(json.as_bytes()))
        .map_err(|e| format!("could not save the plan: {e}"))
}

pub fn load(paths: &Paths, id: &str) -> Result<Plan, String> {
    if !valid_id(id) {
        return Err("that is not a plan id".into());
    }
    let json = std::fs::read_to_string(paths.pending(id)).map_err(|_| "that plan has expired. Ask again".to_string())?;
    serde_json::from_str(&json).map_err(|e| format!("the saved plan is unreadable: {e}"))
}

pub fn discard(paths: &Paths, id: &str) {
    if valid_id(id) {
        let _ = std::fs::remove_file(paths.pending(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::BindTarget;
    use crate::catalog::tests::FIXTURE;
    use crate::system::fake::{temp_paths, FakeSystem};

    const OMARCHY_4_5: &str = include_str!("../tests/fixtures/commands-4.5.0.json");

    fn cmd(s: &str) -> Action {
        Action::Cmd {
            argv: s.split_whitespace().map(String::from).collect(),
        }
    }

    fn key(keys: &str, sends: &str) -> Action {
        Action::Bind {
            keys: keys.into(),
            label: String::new(),
            target: BindTarget::Key(sends.into()),
        }
    }

    fn set(key: &str, to: &str) -> Action {
        Action::Set { key: key.into(), to: to.into() }
    }

    fn build_on(json: &str, actions: &[Action], sys: &FakeSystem, paths: &Paths) -> Result<Outcome, String> {
        build("abc", actions, &Catalog::from_json(json).unwrap(), sys, paths)
    }

    /// Omarchy A, by the list Makase reads from its programs.
    const OMARCHY_A: &str = r#"{"from_programs":true,"commands":[{"route":"omarchy theme set"},{"route":"omarchy theme color set"}]}"#;

    #[test]
    fn theme_colors_are_planned_only_where_a_command_sets_them() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let theme = paths.omarchy_state.join("current/theme");
        std::fs::create_dir_all(&theme).unwrap();
        std::fs::write(theme.join("colors.toml"), "accent = \"#c2aaf4\"\n").unwrap();

        for omarchy in [FIXTURE, OMARCHY_4_5] {
            let err = build_on(omarchy, &[set("theme.color.accent", "#9933ff")], &sys, &paths).unwrap_err();
            assert!(err.contains("no command that changes one color"), "{err}");
            // A border color is a line in the Hyprland config there, as ever.
            let Ok(Outcome::Plan(p)) = build_on(omarchy, &[set("general.col.active_border", "purple")], &sys, &paths) else {
                panic!("expected a plan");
            };
            assert!(p.detail.starts_with("looknfeel.lua:"), "{}", p.detail);
            assert_eq!(p.steps[0].action, set("general.col.active_border", "purple"));
        }

        let Ok(Outcome::Plan(p)) = build_on(OMARCHY_A, &[set("theme.color.accent", "#9933ff")], &sys, &paths) else {
            panic!("expected a plan");
        };
        assert_eq!(p.summary, "Theme accent color: #c2aaf4 to #9933ff");
        assert_eq!(p.detail, "omarchy theme color-set accent #9933ff");
        assert_eq!(p.tier, Tier::Apply);
        // Omarchy A has no Hyprland, so the border color becomes the accent.
        let Ok(Outcome::Plan(p)) = build_on(OMARCHY_A, &[set("general.col.active_border", "purple")], &sys, &paths) else {
            panic!("expected a plan");
        };
        assert_eq!(p.detail, "omarchy theme color-set accent #9933ff");
        assert_eq!(p.steps[0].action, set("theme.color.accent", "purple"));
        assert!(sys.calls.borrow().is_empty());
    }

    fn build_one(action: &Action, sys: &FakeSystem) -> Result<Outcome, String> {
        build_on(FIXTURE, std::slice::from_ref(action), sys, &temp_paths())
    }

    fn plan_of(actions: &[Action], sys: &FakeSystem, paths: &Paths) -> Plan {
        match build_on(OMARCHY_4_5, actions, sys, paths) {
            Ok(Outcome::Plan(p)) => p,
            other => panic!("expected a plan, got {other:?}"),
        }
    }

    #[test]
    fn plans_an_allowed_command() {
        let Ok(Outcome::Plan(p)) = build_one(&cmd("theme set nord"), &FakeSystem::default()) else {
            panic!("expected a plan");
        };
        assert_eq!(p.tier, Tier::Apply);
        assert_eq!(p.summary, "Set the theme to nord");
        assert_eq!(p.detail, "omarchy theme set nord");
        assert_eq!(p.steps.len(), 1);
    }

    #[test]
    fn refuses_commands_outside_the_allowlist() {
        let sys = FakeSystem::default();
        // In the catalog, marked sudo.
        assert!(build_one(&cmd("reinstall"), &sys).is_err());
        // In the catalog, hidden.
        assert!(build_one(&cmd("apply hardware"), &sys).is_err());
        // In the catalog and harmless, but no rule allows it.
        assert!(build_one(&cmd("menu keybindings"), &sys).is_err());
        assert!(sys.calls.borrow().is_empty(), "refusing must not run anything");
    }

    #[test]
    fn refuses_a_command_this_omarchy_does_not_have() {
        // A rule allows `dock position`, but the fixture catalog has no dock command.
        let err = build_one(&cmd("dock position left"), &FakeSystem::default()).unwrap_err();
        assert!(err.contains("this Omarchy version has no"), "{err}");
    }

    #[test]
    fn a_new_binding_uses_bind() {
        let sys = FakeSystem::default();
        sys.reply("omarchy menu keybindings --print", "SUPER + F  → Full screen\tfullscreen\t0\n");
        let action = Action::Bind {
            keys: "super + shift + e".into(),
            label: "Email".into(),
            target: BindTarget::Webapp("https://app.hey.com".into()),
        };
        let Ok(Outcome::Plan(p)) = build_one(&action, &sys) else {
            panic!("expected a plan");
        };
        assert_eq!(p.tier, Tier::Confirm);
        assert_eq!(p.replaces, None);
        assert_eq!(p.summary, "Bind SUPER + SHIFT + E to Email");
        assert!(p.detail.starts_with("o.bind(\"SUPER + SHIFT + E\""), "{}", p.detail);
    }

    #[test]
    fn a_renamed_launcher_is_bound_under_its_new_name() {
        let action = Action::Bind {
            keys: "SUPER + SHIFT + F".into(),
            label: "Files".into(),
            target: BindTarget::Omarchy("nautilus".into()),
        };
        let detail = |json: &str| match build_on(json, std::slice::from_ref(&action), &FakeSystem::default(), &temp_paths()) {
            Ok(Outcome::Plan(p)) => p.detail,
            other => panic!("expected a plan, got {other:?}"),
        };
        assert!(detail(include_str!("../tests/fixtures/commands-4.6.0.json")).contains("omarchy = \"files\""));
        assert!(detail(OMARCHY_4_5).contains("omarchy = \"nautilus\""));
    }

    #[test]
    fn a_program_with_a_desktop_entry_is_bound_the_way_the_entry_says() {
        let sys = FakeSystem::default();
        let paths = temp_paths();
        std::fs::create_dir_all(&paths.app_dirs[0]).unwrap();
        std::fs::write(paths.app_dirs[0].join("obsidian.desktop"), "[Desktop Entry]\nExec=obsidian %U\nTerminal=false\n").unwrap();
        let action = Action::Bind {
            keys: "SUPER + SHIFT + O".into(),
            label: "Obsidian".into(),
            target: BindTarget::Tui("obsidian".into()),
        };
        let Ok(Outcome::Plan(p)) = build_on(OMARCHY_4_5, &[action], &sys, &paths) else {
            panic!("expected a plan");
        };
        assert!(p.detail.contains("{ launch = \"obsidian\" }"), "{}", p.detail);
    }

    #[test]
    fn a_taken_key_is_unbound_first_and_the_plan_says_what_it_replaces() {
        let sys = FakeSystem::default();
        sys.reply("omarchy menu keybindings --print", "SUPER + F  → Full screen\tfullscreen\t0\n");
        let action = Action::Bind {
            keys: "SUPER + F".into(),
            label: "Files".into(),
            target: BindTarget::Omarchy("nautilus".into()),
        };
        let Ok(Outcome::Plan(p)) = build_one(&action, &sys) else {
            panic!("expected a plan");
        };
        assert_eq!(p.replaces.as_deref(), Some("Full screen"));
        assert!(p.detail.starts_with("hl.unbind(\"SUPER + F\") o.bind("), "{}", p.detail);

        // The same action planned again reads the same. Once the key is free,
        // it is a different plan from the one the user saw.
        let Ok(Outcome::Plan(again)) = build_one(&action, &sys) else {
            panic!("expected a plan");
        };
        assert!(again.reads_like(&p));
        let Ok(Outcome::Plan(now_free)) = build_one(&action, &FakeSystem::default()) else {
            panic!("expected a plan");
        };
        assert!(!now_free.reads_like(&p));
    }

    #[test]
    fn binding_stops_when_current_keys_are_unknown() {
        let sys = FakeSystem::default();
        sys.fail("omarchy menu keybindings --print", "boom");
        let action = Action::Bind {
            keys: "SUPER + F".into(),
            label: "Files".into(),
            target: BindTarget::Omarchy("nautilus".into()),
        };
        assert!(build_one(&action, &sys).is_err());
    }

    #[test]
    fn two_remaps_make_one_plan() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let p = plan_of(&[key("ctrl+a", "HOME"), key("ctrl+e", "END")], &sys, &paths);
        assert_eq!(p.summary, "CTRL + A presses HOME, in every app\nCTRL + E presses END, in every app");
        assert_eq!(p.steps.len(), 2);
        assert!(p.steps[1].detail.contains("key = \"END\""), "{}", p.steps[1].detail);
        assert!(matches!(&p.steps[0].action, Action::Bind { keys, label, .. } if keys == "CTRL + A" && label == "Send HOME"));
        // The keybinding list is read once, not once per step.
        assert_eq!(sys.calls.borrow().iter().filter(|c| c.contains("keybindings")).count(), 1);

        let err = build_on(OMARCHY_4_5, &[key("CTRL + A", "HOME"), key("ctrl + a", "END")], &sys, &paths).unwrap_err();
        assert_eq!(err, "CTRL + A is used twice");
        assert!(build_on(OMARCHY_4_5, &[key("HOME", "HOME")], &sys, &paths).unwrap_err().contains("already presses"));
        assert!(build_on(OMARCHY_4_5, &[key("CTRL + A", "XF86Launch1")], &sys, &paths).is_err());
    }

    #[test]
    fn a_binding_can_run_an_allowed_command_and_nothing_else() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let run = |words: &[&str]| Action::Bind {
            keys: "SUPER + N".into(),
            label: "whatever the caller said".into(),
            target: BindTarget::Run(words.iter().map(|w| w.to_string()).collect()),
        };
        let p = plan_of(&[run(&["toggle", "nightlight"])], &sys, &paths);
        assert_eq!(p.summary, "Bind SUPER + N to Toggle the night light");
        assert_eq!(p.detail, r#"o.bind("SUPER + N", "Toggle the night light", "omarchy toggle nightlight")"#);
        assert!(build_on(OMARCHY_4_5, &[run(&["pkg", "add", "x"])], &sys, &paths).is_err());
        assert!(build_on(OMARCHY_4_5, &[run(&["update"])], &sys, &paths).is_err());
    }

    #[test]
    fn unbinding_needs_something_to_unbind() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let unbind = Action::Unbind { keys: "super + f".into() };
        assert_eq!(
            build_on(OMARCHY_4_5, std::slice::from_ref(&unbind), &sys, &paths).unwrap_err(),
            "nothing is bound to SUPER + F"
        );
        sys.reply("omarchy menu keybindings --print", "SUPER + F  → Full screen\tfullscreen\t0\n");
        let p = plan_of(&[unbind], &sys, &paths);
        assert_eq!((p.summary.as_str(), p.detail.as_str()), ("Unbind SUPER + F", "hl.unbind(\"SUPER + F\")"));
        assert_eq!(p.replaces.as_deref(), Some("Full screen"));
    }

    #[test]
    fn a_setting_is_planned_from_the_table() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("hyprctl getoption input:sensitivity -j", r#"{"option": "input:sensitivity", "float": 0.0, "set": true}"#);
        let p = plan_of(&[set("input.sensitivity", "up 50%")], &sys, &paths);
        assert_eq!(p.summary, "Pointer speed: 0 to 0.5");
        assert_eq!(p.tier, Tier::Apply);
        sys.reply(
            "hyprctl getoption input:kb_options -j",
            r#"{"option": "input:kb_options", "str": "omarchy:shift_caps_compose", "set": true}"#,
        );
        assert_eq!(plan_of(&[set("keyboard.caps_lock", "escape")], &sys, &paths).tier, Tier::Confirm);
        assert!(build_on(OMARCHY_4_5, &[set("exec", "rm")], &sys, &paths).unwrap_err().contains("not a setting"));
        assert!(build_on(OMARCHY_4_5, &[set("general.gaps_in", "os.execute()")], &sys, &paths).is_err());
    }

    #[test]
    fn several_changes_share_one_plan_and_the_highest_tier() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let p = plan_of(
            &[cmd("bar position bottom"), set("general.gaps_in", "0"), Action::Start { program: "slack".into() }],
            &sys,
            &paths,
        );
        assert_eq!(p.summary, "Move the bar to the bottom\nGaps between windows: 0\nStart slack at every login");
        assert_eq!(p.steps.iter().map(|s| s.tier).collect::<Vec<_>>(), [Tier::Apply, Tier::Apply, Tier::Confirm]);
        assert_eq!(p.tier, Tier::Confirm);
        assert_eq!(p.steps[2].detail, "o.launch_on_start(\"slack\")");
        assert_eq!(p.replaces, None);

        let four = vec![cmd("toggle nightlight"); 4];
        assert!(build_on(OMARCHY_4_5, &four, &sys, &paths).unwrap_err().contains("up to 3"));
        let mixed = [cmd("toggle nightlight"), Action::Ask { question: "ok?".into() }];
        assert!(build_on(OMARCHY_4_5, &mixed, &sys, &paths).is_err());
        assert!(build_on(OMARCHY_4_5, &[], &sys, &paths).is_err());
        assert!(build_on(OMARCHY_4_5, &[Action::Start { program: "rm -rf ~".into() }], &sys, &paths).is_err());
    }

    #[test]
    fn a_menu_entry_that_installs_asks_first() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let p = plan_of(&[cmd("menu summon install.editor.zed")], &sys, &paths);
        assert_eq!((p.summary.as_str(), p.tier), ("Menu: Install > Editor > Zed", Tier::Confirm));
        assert_eq!(plan_of(&[cmd("menu summon appearance.theme")], &sys, &paths).tier, Tier::Apply);
        assert_eq!(
            plan_of(&[cmd("shell shell toggle omarchy.network")], &sys, &paths).summary,
            "Open or close the omarchy.network panel"
        );
    }

    fn background(words: &[&str]) -> Action {
        let mut argv = vec!["theme".to_string(), "bg".into(), "set".into()];
        argv.extend(words.iter().map(|w| w.to_string()));
        Action::Cmd { argv }
    }

    #[test]
    fn a_background_is_found_by_name_or_by_path() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let pictures = paths.home.join("Pictures");
        let theme = paths.omarchy_state.join("current/theme/backgrounds");
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::create_dir_all(&theme).unwrap();
        for file in [
            pictures.join("tokyo-sunset.JPG"),
            pictures.join("notes.txt"),
            theme.join("1-mountains.png"),
            theme.join("2-mountain-lake.png"),
        ] {
            std::fs::write(file, "x").unwrap();
        }
        let path_of = |p: &Plan| match &p.steps[0].action {
            Action::Cmd { argv } => argv[3].clone(),
            _ => panic!(),
        };
        let p = plan_of(&[background(&["Tokyo Sunset"])], &sys, &paths);
        assert_eq!(p.summary, "Set the background to tokyo-sunset.JPG");
        assert_eq!(path_of(&p), pictures.join("tokyo-sunset.JPG").to_string_lossy());
        assert_eq!(p.detail, format!("omarchy theme bg set {}", path_of(&p)));

        // A full path, and one that starts at home.
        let full = pictures.join("tokyo-sunset.JPG").canonicalize().unwrap();
        assert_eq!(path_of(&plan_of(&[background(&[&full.to_string_lossy()])], &sys, &paths)), full.to_string_lossy());
        std::fs::write(paths.home.join("wall.webp"), "x").unwrap();
        assert!(path_of(&plan_of(&[background(&["~/wall.webp"])], &sys, &paths)).ends_with("/home/wall.webp"));
        assert_eq!(
            path_of(&plan_of(&[background(&["lake"])], &sys, &paths)),
            theme.join("2-mountain-lake.png").to_string_lossy()
        );

        let fails = |name: &str| build_on(OMARCHY_4_5, &[background(&[name])], &sys, &paths).unwrap_err();
        assert!(fails("mountain").contains("several pictures match"), "{}", fails("mountain"));
        assert!(fails("beach").contains("no picture called"));
        assert!(fails("notes").contains("no picture called"));
        assert!(fails("/etc/passwd").contains("not a picture"));
        assert!(fails("/nope/x.png").contains("there is no file"));
        assert!(fails("Pictures/tokyo-sunset.JPG").contains("full path"));
        assert!(build_on(OMARCHY_4_5, &[background(&["a", "b"])], &sys, &paths).is_err());
    }

    #[test]
    fn plan_ids_cannot_escape_the_state_dir() {
        assert!(valid_id("18a3f0c2"));
        assert!(!valid_id("../../etc/passwd"));
        assert!(!valid_id(""));
    }
}

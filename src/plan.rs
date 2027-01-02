//! Turns the model's actions into a plan the user can read and approve, or
//! refuses them.

use crate::action::{Action, BindTarget};
use crate::bind;
use crate::cards::{self, Effect, Enter};
use crate::catalog::Catalog;
use crate::deed::{self, Deed, Planned};
use crate::desk;
use crate::menu;
use crate::notices;
use crate::policy::{self, Arg, Rule, Tier};
use crate::renames::Rename;
use crate::screen;
use crate::settings;
use crate::switch::{self, Switch};
use crate::system::{words, Paths, System};
use crate::timers;
use crate::wire::is_talk;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The most changes in one plan. One reply of the model holds three, and a
/// longer request is read part by part.
pub const MOST: usize = 8;

/// One change. A plan has a few of them, applied in order.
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
    /// For a command, the words that run here. They are the action's own
    /// unless this Omarchy renamed the command or moved the menu entry.
    #[serde(skip)]
    pub runs: Vec<String>,
    /// The desktop is that way now, so there is nothing to run.
    #[serde(skip)]
    pub already: bool,
    /// The command only flips something, and how that is now could not be read.
    /// So it may go the other way than the user asked for.
    #[serde(skip)]
    pub either_way: bool,
    /// For a card of Makase's own, its sentence for afterwards as it is now. "07:00
    /// tomorrow" is "07:00" once midnight has passed.
    #[serde(skip)]
    pub done: Option<String>,
    /// The window it is about, such as `Firefox: Inbox`. An app or a web page
    /// wrote some of that, so it is shown and never read.
    #[serde(default)]
    pub about: Option<String>,
    /// The Enter it gets at best, when there is a reason here to hold it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_most: Option<Enter>,
}

impl Step {
    fn new(tier: Tier, summary: String, detail: String, action: Action) -> Step {
        Step {
            action,
            tier,
            summary,
            detail,
            replaces: None,
            renamed: None,
            runs: Vec::new(),
            already: false,
            either_way: false,
            done: None,
            about: None,
            at_most: None,
        }
    }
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
    /// Which Enter it takes.
    #[serde(default)]
    pub enter: Enter,
    /// What the box says once it is done, for a plan of a card.
    #[serde(default)]
    pub done: Option<String>,
}

impl Plan {
    pub fn actions(&self) -> Vec<Action> {
        self.steps.iter().map(|step| step.action.clone()).collect()
    }

    /// True when nobody can say before it runs which way one of its steps goes.
    pub fn goes_either_way(&self) -> bool {
        self.steps.iter().any(|step| step.either_way)
    }

    /// True when every step does what the words of its card say was done. In a
    /// list, one step may find the desktop that way already, or nothing there.
    pub fn does_all_it_says(&self) -> bool {
        !self.steps.iter().any(|step| step.either_way || step.already)
    }

    /// True when this plan would show the user what `other` showed them:
    /// the same steps with the same wording, commands and warnings. The title
    /// of a window can change at any moment, so `about` does not count.
    pub fn reads_like(&self, other: &Plan) -> bool {
        let shown = |plan: &Plan| -> Vec<_> { plan.steps.iter().map(|s| (s.tier, s.summary.clone(), s.detail.clone(), s.replaces.clone())).collect() };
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
        // The names come first. A folder can hold thousands of photos, and only
        // the ones that fit are worth a look at the file.
        let fits = |file: PathBuf| {
            let name = loose(&file.file_name()?.to_string_lossy());
            let stem = loose(&file.file_stem()?.to_string_lossy());
            let whole = name == wanted || stem == wanted;
            (whole || stem.contains(&wanted)).then_some((file, whole))
        };
        let mut files: Vec<(PathBuf, bool)> = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|e| fits(e.path())).collect();
        files.sort();
        for (file, whole) in files.into_iter().filter(|(file, _)| is_media(file)) {
            if whole {
                return Ok(file.to_string_lossy().into_owned());
            }
            // Each folder is read once, so no file comes up twice.
            partial.push(file);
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

/// What every key does now, as Omarchy lists it. Without that there is no way to
/// tell a new binding from a replacement, so stop instead of guessing.
pub fn keys_now(sys: &dyn System) -> Result<String, String> {
    let out = sys.run("omarchy", &words(&["menu", "keybindings", "--print"])).ok().filter(|o| o.ok);
    Ok(out.ok_or("could not read the current keybindings")?.stdout)
}

/// Reads the current keybindings, once per plan.
fn listing<'a>(cache: &'a mut Option<String>, sys: &dyn System) -> Result<&'a str, String> {
    if cache.is_none() {
        *cache = Some(keys_now(sys)?);
    }
    Ok(cache.as_deref().unwrap_or(""))
}

/// A command that has been checked, in the words this Omarchy has for it.
fn spelled_here(argv: &[String], catalog: &Catalog, paths: &Paths) -> Result<Vec<String>, String> {
    if let [first, second, route] = argv {
        if first == "menu" && second == "summon" {
            let here = menu::entry_here(route, paths).ok_or_else(|| {
                let label = policy::menu_label(route).unwrap_or(route);
                format!("this Omarchy version has no menu entry {label}")
            })?;
            return Ok(words(&["menu", "summon", here.as_str()]));
        }
        if first == "shell" && second == "notifications" && !notices::is_here(route, paths) {
            return Err(format!("this Omarchy version has no `omarchy {}`", argv.join(" ")));
        }
    }
    Ok(catalog.modern(argv))
}

/// Turns something on or off that Omarchy can only flip. The command runs when
/// it is the other way now, and nothing runs when it is that way already.
fn switch_step(action: &Action, switch: Switch, on: bool, catalog: &Catalog, sys: &dyn System, paths: &Paths) -> Result<Step, String> {
    let (toggle, rule) = command(&switch.toggle(), catalog, paths)?;
    let state = switch.is_on(sys);
    if state == Some(on) {
        let ends = (on && switch == Switch::DoNotDisturb).then(|| timers::quiet_ends(sys, paths)).flatten();
        let ends = ends.map_or(String::new(), |time| format!(", and it ends at {time}"));
        let summary = format!("{} already{ends}", switch.being(on));
        return Ok(Step {
            already: true,
            ..Step::new(Tier::Apply, summary, "nothing to run".into(), action.clone())
        });
    }
    // Unread, it may go the wrong way, and the user should know.
    let tier = if state.is_none() { Tier::Confirm } else { policy::tier(rule, &toggle) };
    let summary = match state {
        Some(_) => switch.doing(on).into(),
        None => format!("{}. Makase could not read which it is now", switch.unread()),
    };
    let detail = format!("omarchy {}", toggle.join(" "));
    Ok(Step {
        runs: toggle,
        either_way: state.is_none(),
        ..Step::new(tier, summary, detail, action.clone())
    })
}

/// A step that Makase carries out itself. `summary` is its sentence.
fn own_step(planned: Planned, summary: String, effect: Effect, action: Action) -> Step {
    let tier = if effect.is_risky() { Tier::Confirm } else { Tier::Apply };
    let (about, at_most) = (planned.about, planned.at_most);
    match planned.already {
        Some(says) => Step {
            already: true,
            about,
            // The full stop comes back where these are put together.
            ..Step::new(Tier::Apply, says.trim_end_matches('.').into(), "nothing to run".into(), action)
        },
        None => Step {
            about,
            at_most,
            ..Step::new(tier, summary, planned.detail, action)
        },
    }
}

/// Settings that one word in a request sets together, such as "gaps 12".
const PAIRS: &[[&str; 2]] = &[["general.gaps_in", "general.gaps_out"], ["decoration.active_opacity", "decoration.inactive_opacity"]];

/// True for a setting that often comes with another one.
pub fn is_half(action: &Action) -> bool {
    matches!(action, Action::Set { key, .. } if PAIRS.iter().flatten().any(|half| half == key))
}

/// What to say when the desktop is the way this command would make it. Undo
/// turns these around without a look at how it was, so a second "turn on
/// Bluetooth" would leave it off after an undo. `None` also when nobody can say.
fn already(argv: &[String], sys: &dyn System) -> Option<&'static str> {
    if let ["hyprland", "monitor", "internal", "mirror", to] = argv.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        return screen::why_no_mirror(to, sys);
    }
    if let ["hyprland", "monitor", "scaling", to] = argv.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        let now = || sys.ask("omarchy", &argv[..3]).ok().filter(|out| out.ok)?.stdout.trim().parse::<f64>().ok();
        if to.parse::<f64>().is_ok_and(|to| now() == Some(to)) {
            return Some("The screen has that scale already");
        }
    }
    let stays_awake = || {
        let out = sys.ask("omarchy", &words(&["toggle", "idle", "status"])).ok().filter(|out| out.ok)?;
        serde_json::from_str::<serde_json::Value>(&out.stdout).ok()?["enabled"].as_bool()
    };
    let is_still = || switch::flag(sys, &["hyprland", "toggle", "enabled", "no-animations"]);
    let prints = |line: &[&str]| sys.ask("omarchy", &words(line)).ok().filter(|out| out.ok).map(|out| out.stdout.trim().to_string());
    let said = argv.iter().map(String::as_str).collect::<Vec<_>>().join(" ");
    let (is_so, says) = match said.as_str() {
        "toggle idle stay-awake" => (stays_awake()?, "The screen stays awake already"),
        "toggle idle allow-idle" => (!stays_awake()?, "The screen may sleep already"),
        "toggle animations on" => (!is_still()?, "Animations are on already"),
        "toggle animations off" => (is_still()?, "Animations are off already"),
        "bar background none" => (prints(&["bar", "background"])? == "none", "The bar is see-through already"),
        // Its steps go from 1 to 4.
        "hyprland monitor scaling down" => (
            prints(&["hyprland", "monitor", "scaling"])?.parse::<f64>().ok()? <= 1.0,
            "Everything is as small as it gets already",
        ),
        "hyprland monitor scaling up" => (
            prints(&["hyprland", "monitor", "scaling"])?.parse::<f64>().ok()? >= 4.0,
            "Everything is as big as it gets already",
        ),
        // It closes itself again at once.
        "shell shell toggle omarchy.power" => (!sys.has_battery(), "This computer has no battery, and the power panel of Omarchy only opens with one"),
        // Omarchy waits 2 seconds for an adapter that is not there.
        "bluetooth power on" => (sys.has_bluetooth() && switch::flag(sys, &["bluetooth", "power", "is-on"])?, "Bluetooth is on already"),
        _ => return None,
    };
    is_so.then_some(says)
}

/// How many changes the user would count. The gaps between windows and at the
/// screen edge are two settings, and one change when both get the same value.
pub fn changes(actions: &[Action]) -> usize {
    let value = |wanted: &str| {
        actions.iter().find_map(|action| match action {
            Action::Set { key, to } if key == wanted => Some(to),
            _ => None,
        })
    };
    let pairs = PAIRS.iter().filter(|[one, other]| value(one).is_some_and(|to| value(other) == Some(to)));
    actions.len() - pairs.count()
}

fn step(action: &Action, catalog: &Catalog, sys: &dyn System, paths: &Paths, bindings: &mut Option<String>) -> Result<Step, String> {
    match action {
        Action::Ask { .. } | Action::Handoff { .. } => Err("a question cannot be mixed with changes".into()),
        Action::Cmd { argv } => {
            if let Some((switch, on)) = switch::of(argv) {
                return switch_step(action, switch, on, catalog, sys, paths);
            }
            let (argv, rule) = command(argv, catalog, paths)?;
            if let Some(says) = already(&argv, sys) {
                return Ok(Step {
                    already: true,
                    ..Step::new(Tier::Apply, says.into(), "nothing to run".into(), Action::Cmd { argv })
                });
            }
            // "Cleared every reminder" is no answer when there was none.
            let clears = (argv == ["reminder", "clear"]).then(|| timers::cleared(sys)).flatten();
            if let Some(Err(says)) = clears {
                return Ok(Step {
                    already: true,
                    ..Step::new(Tier::Apply, says.into(), "nothing to run".into(), Action::Cmd { argv })
                });
            }
            let runs = spelled_here(&argv, catalog, paths)?;
            // The action keeps the words the rules know; the plan shows
            // the command that will run.
            let detail = format!("omarchy {}", runs.join(" "));
            Ok(Step {
                renamed: catalog.renamed(&argv),
                runs,
                about: clears.and_then(Result::ok).or_else(|| timers::comes_at(&argv)),
                ..Step::new(policy::tier(rule, &argv), policy::summary(rule, &argv), detail, Action::Cmd { argv })
            })
        }
        Action::Bind { keys, label, target } => {
            let keys = bind::keys_to_bind(keys)?;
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
                BindTarget::Run(argv) => BindTarget::Run(spelled_here(argv, catalog, paths)?),
                BindTarget::Omarchy(name) => match catalog.modern(&words(&["launch", name.as_str()])).as_slice() {
                    [_, new] => BindTarget::Omarchy(new.clone()),
                    _ => target.clone(),
                },
                other => other.clone(),
            };
            let detail = bind::render(&keys, &label, &written, replaces.is_some());
            Ok(Step {
                replaces,
                ..Step::new(Tier::Confirm, summary, detail, Action::Bind { keys, label, target })
            })
        }
        Action::Unbind { keys } => {
            let keys = bind::normal_form(keys)?;
            let replaces = bind::find_conflict(listing(bindings, sys)?, &keys).ok_or(format!("nothing is bound to {keys}"))?;
            Ok(Step {
                replaces: Some(replaces),
                ..Step::new(Tier::Confirm, format!("Unbind {keys}"), bind::render_unbind(&keys), Action::Unbind { keys })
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
            let (key, to) = (setting.key.into(), to.clone());
            Ok(Step::new(setting.tier, change.summary, change.detail, Action::Set { key, to }))
        }
        Action::Start { program } => {
            bind::check_program(program)?;
            let summary = format!("Start {program} at every login");
            let detail = format!("o.launch_on_start({})", bind::lua_string(program));
            Ok(Step::new(Tier::Confirm, summary, detail, action.clone()))
        }
        Action::Do { card, with, on } => {
            let deed = Deed::of(card, with, on.as_ref())?;
            let planned = deed::plan(&deed, sys, paths)?;
            let values: Vec<cards::Value> = with
                .iter()
                .zip(&planned.says)
                .map(|(id, says)| cards::Value {
                    id: id.clone(),
                    says: says.clone(),
                })
                .collect();
            let (summary, done) = planned
                .named
                .clone()
                .unwrap_or_else(|| (cards::fill(deed.card.title, deed.card, &values), cards::fill(deed.card.done, deed.card, &values)));
            let effect = planned.effect.map_or(deed.card.effect, |here| deed.card.effect.worse(here));
            let action = Action::Do {
                card: card.clone(),
                with: with.clone(),
                on: planned.on.clone(),
            };
            Ok(Step {
                done: Some(done),
                ..own_step(planned, summary, effect, action)
            })
        }
        Action::Own { place, id, hash } => {
            let (planned, label) = desk::plan(*place, id, hash, sys, paths)?;
            // Without a word on what it costs, it may cost anything.
            let effect = planned.effect.unwrap_or(Effect::Loses);
            Ok(own_step(planned, label, effect, action.clone()))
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
        _ if changes(actions) > MOST || actions.iter().any(is_talk) => {
            return Err(format!("Makase makes up to {MOST} changes at a time"));
        }
        _ => {}
    }
    if let Some(why) = screen::goes_alone(actions) {
        return Ok(Outcome::Question(why));
    }
    let mut bindings = None;
    let mut steps: Vec<Step> = Vec::new();
    for action in actions {
        let next = step(action, catalog, sys, paths, &mut bindings)?;
        if let Some(keys) = bound_keys(&next.action) {
            if steps.iter().any(|earlier| bound_keys(&earlier.action).is_some_and(|taken| bind::same_chord(taken, keys))) {
                return Err(format!("{keys} is used twice"));
            }
        }
        steps.push(next);
    }
    if steps.iter().all(|step| step.already) {
        let said: Vec<String> = steps.iter().map(|step| format!("{}.", step.summary)).collect();
        return Ok(Outcome::Question(said.join(" ")));
    }
    let lines = |pick: fn(&Step) -> Option<&str>| steps.iter().filter_map(pick).collect::<Vec<_>>().join("\n");
    let replaces = lines(|s| s.replaces.as_deref());
    Ok(Outcome::Plan(Plan {
        id: id.into(),
        tier: if steps.iter().any(|s| s.tier == Tier::Confirm) { Tier::Confirm } else { Tier::Apply },
        summary: lines(|s| Some(&s.summary)),
        detail: lines(|s| Some(&s.detail)),
        replaces: (!replaces.is_empty()).then_some(replaces),
        enter: Enter::default(),
        done: None,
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

/// Drops every saved plan, for when none is on screen. A box that closed leaves the
/// last one behind, and it may name what somebody typed.
pub fn drop_all(paths: &Paths) {
    drop_others(paths, "");
}

/// Drops every saved plan but this one. The folder stays, because another
/// Makase may be about to put its own plan in it.
pub fn drop_others(paths: &Paths, id: &str) {
    let kept = paths.pending(id);
    for entry in std::fs::read_dir(paths.state_dir.join("pending")).into_iter().flatten().flatten() {
        if entry.path() != kept {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub fn load(paths: &Paths, id: &str) -> Result<Plan, String> {
    if !valid_id(id) {
        return Err("that is not a plan id".into());
    }
    let json = std::fs::read_to_string(paths.pending(id)).map_err(|_| "that plan has expired. Ask again".to_string())?;
    serde_json::from_str(&json).map_err(|e| format!("the saved plan is unreadable: {e}"))
}

pub fn discard(paths: &Paths, id: &str) {
    let _ = std::fs::remove_file(paths.pending(id));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::tests::FIXTURE;
    use crate::system::fake::{temp_paths, FakeSystem};

    #[test]
    fn a_microphone_that_is_muted_is_not_unmuted_by_muting_it() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let catalog = Catalog::from_json(OMARCHY_4_5).unwrap();
        let (mute, unmute) = (cmd("audio input muted on"), cmd("audio input muted off"));
        let plan = |actions: &[Action]| build("a1", actions, &catalog, &sys, &paths).unwrap();
        let said = |outcome: Outcome| match outcome {
            Outcome::Plan(plan) => format!("{} | {} | {:?}", plan.summary, plan.detail, plan.tier),
            Outcome::Question(text) | Outcome::Handoff(text) => text,
        };
        // The desktop does not say how it is.
        assert_eq!(
            said(plan(std::slice::from_ref(&mute))),
            "Mute or unmute the microphone. Makase could not read which it is now | omarchy audio input mute | Confirm"
        );
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SOURCE@", "Volume: 0.40\n");
        assert_eq!(said(plan(std::slice::from_ref(&mute))), "Mute the microphone | omarchy audio input mute | Apply");
        assert_eq!(said(plan(std::slice::from_ref(&unmute))), "The microphone is on already.");
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SOURCE@", "Volume: 0.40 [MUTED]\n");
        assert_eq!(said(plan(std::slice::from_ref(&mute))), "The microphone is muted already.");
        assert_eq!(said(plan(std::slice::from_ref(&unmute))), "Unmute the microphone | omarchy audio input mute | Apply");
        // Beside another change it says so and does nothing.
        assert_eq!(
            said(plan(&[mute, cmd("toggle bar")])),
            "The microphone is muted already\nShow or hide the bar | nothing to run\nomarchy toggle bar | Apply"
        );
    }

    #[test]
    fn no_plan_outlives_the_box_it_was_for() {
        let paths = temp_paths();
        let folder = paths.pending("1a").parent().unwrap().to_path_buf();
        std::fs::create_dir_all(&folder).unwrap();
        for id in ["1a", "2b"] {
            std::fs::write(paths.pending(id), "{}").unwrap();
        }
        drop_all(&paths);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
        drop_all(&temp_paths());
    }

    #[test]
    fn what_is_that_way_already_is_not_turned_around_by_undo() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let catalog = Catalog::from_json(OMARCHY_4_5).unwrap();
        let said = |line: &str| match build("a1", &[cmd(line)], &catalog, &sys, &paths).unwrap() {
            Outcome::Plan(plan) => plan.detail,
            Outcome::Question(text) | Outcome::Handoff(text) => text,
        };
        let lines = [
            "toggle idle stay-awake",
            "toggle idle allow-idle",
            "toggle animations on",
            "toggle animations off",
            "bluetooth power on",
        ];
        // Nothing says how it is, so each of them runs.
        for flag in ["hyprland toggle enabled no-animations", "bluetooth power is-on"] {
            sys.reply(&format!("omarchy {flag}"), "no such flag");
        }
        for line in lines {
            assert_eq!(said(line), format!("omarchy {line}"));
        }
        let desktop = |awake: bool, still: bool, bluetooth: bool| {
            sys.reply("omarchy toggle idle status", &format!("{{\"enabled\":{awake}}}"));
            for (flag, is_so) in [("hyprland toggle enabled no-animations", still), ("bluetooth power is-on", bluetooth)] {
                match is_so {
                    true => sys.reply(&format!("omarchy {flag}"), ""),
                    false => sys.fail(&format!("omarchy {flag}"), ""),
                };
            }
        };
        desktop(true, true, true);
        assert_eq!(
            lines.map(said),
            [
                "The screen stays awake already.",
                "omarchy toggle idle allow-idle",
                "omarchy toggle animations on",
                "Animations are off already.",
                "Bluetooth is on already.",
            ]
        );
        desktop(false, false, false);
        assert_eq!(
            lines.map(said),
            [
                "omarchy toggle idle stay-awake",
                "The screen may sleep already.",
                "Animations are on already.",
                "omarchy toggle animations off",
                "omarchy bluetooth power on",
            ]
        );
        sys.reply("omarchy hyprland monitor scaling", "1\n");
        sys.reply("omarchy bar background", "none\n");
        assert_eq!(said("hyprland monitor scaling down"), "Everything is as small as it gets already.");
        assert_eq!(said("hyprland monitor scaling 1"), "The screen has that scale already.");
        assert_eq!(said("hyprland monitor scaling 1.25"), "omarchy hyprland monitor scaling 1.25");
        assert_eq!(said("bar background none"), "The bar is see-through already.");
        // Bluetooth is never said to be off already, as an adapter that is slow looks the same.
        assert_eq!(said("bluetooth power off"), "omarchy bluetooth power off");
        for (to, flag, screens, says) in [
            ("on", false, r#"[{"name":"eDP-1"}]"#, "No other screen is connected"),
            ("on", false, r#"[{"name":"DP-1"},{"name":"HDMI-A-1"}]"#, "Omarchy can only mirror the built-in screen"),
            ("on", false, r#"[{"name":"DP-1"}]"#, "Omarchy can only mirror the built-in screen"),
            ("on", false, r#"[{"name":"DP-1","disabled":true},{"name":"eDP-1"}]"#, "The other screen is off"),
            ("on", false, r#"[{"name":"DP-1","mirrorOf":"none"},{"name":"eDP-1","mirrorOf":"none"}]"#, "omarchy hyprland"),
            (
                "on",
                true,
                r#"[{"name":"DP-1","mirrorOf":"0"},{"name":"eDP-1","mirrorOf":"none"}]"#,
                "Mirroring is on already",
            ),
            (
                "on",
                true,
                r#"[{"name":"DP-1","mirrorOf":"0"},{"name":"DP-2"},{"name":"eDP-1"}]"#,
                "Mirroring is on already",
            ),
            // Nobody knows, so Omarchy is asked.
            ("on", false, "", "omarchy hyprland"),
            ("off", true, r#"[{"name":"DP-1","mirrorOf":"0"},{"name":"eDP-1","mirrorOf":"none"}]"#, "omarchy hyprland"),
            (
                "off",
                false,
                r#"[{"name":"DP-1","mirrorOf":"none"},{"name":"eDP-1","mirrorOf":"none"}]"#,
                "Mirroring is off already",
            ),
            (
                "off",
                false,
                r#"[{"name":"DP-1","mirrorOf":"1"},{"name":"DP-2"}]"#,
                "Omarchy did not turn this mirroring on",
            ),
        ] {
            let sys = FakeSystem::default();
            let line = "omarchy hyprland toggle enabled internal-monitor-mirror";
            if flag {
                sys.reply(line, "");
            } else {
                sys.fail(line, "");
            }
            sys.reply("hypr j/monitors all", screens);
            let argv = words(&["hyprland", "monitor", "internal", "mirror", to]);
            let said = already(&argv, &sys).unwrap_or("omarchy hyprland");
            assert!(said.starts_with(says), "{to} {screens}: {said}");
        }
        // That panel closes itself at once on a computer without a battery.
        assert_eq!(said("shell shell toggle omarchy.power"), "omarchy shell shell toggle omarchy.power");
        sys.no_battery.set(true);
        assert!(said("shell shell toggle omarchy.power").starts_with("This computer has no battery"));
    }

    #[test]
    fn one_gap_for_both_sides_counts_as_one_change() {
        let both = [
            set("general.gaps_in", "12"),
            set("general.gaps_out", "12"),
            set("general.border_size", "3"),
            set("decoration.rounding", "8"),
        ];
        assert_eq!((changes(&both), changes(&both[1..]), changes(&[])), (3, 3, 0));
        let apart = [set("general.gaps_in", "5"), both[1].clone(), both[2].clone(), both[3].clone()];
        assert_eq!(changes(&apart), 4);
        let opacity = [set("decoration.active_opacity", "90%"), set("decoration.inactive_opacity", "90%")];
        assert_eq!((changes(&opacity), changes(&[&both[..], &opacity].concat())), (1, 4));

        let (sys, paths) = (FakeSystem::default(), temp_paths());
        std::fs::write(paths.hypr_dir.join("looknfeel.lua"), "").unwrap();
        let catalog = Catalog::from_json(OMARCHY_4_5).unwrap();
        assert!(matches!(build("a1", &both, &catalog, &sys, &paths), Ok(Outcome::Plan(plan)) if plan.steps.len() == 4));
        assert!(matches!(build("a1", &apart, &catalog, &sys, &paths), Ok(Outcome::Plan(plan)) if plan.steps.len() == 4));
    }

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
    fn a_notification_command_the_shell_lacks_is_refused_by_name() {
        let sys = FakeSystem::default();
        let paths = temp_paths();
        let plugin = paths.shells[0].join("plugins/notifications");
        std::fs::create_dir_all(&plugin).unwrap();
        std::fs::write(plugin.join("Service.qml"), "function dismissAll(): string {}").unwrap();
        let clear = build_on(OMARCHY_4_5, &[cmd("shell notifications dismissAll")], &sys, &paths);
        assert!(matches!(clear, Ok(Outcome::Plan(_))), "{clear:?}");
        let err = build_on(OMARCHY_4_5, &[cmd("shell notifications showHistory")], &sys, &paths).unwrap_err();
        assert_eq!(err, "this Omarchy version has no `omarchy shell notifications showHistory`");
        // A key for it would do nothing either.
        let bind = Action::Bind {
            keys: "super + n".into(),
            label: "History".into(),
            target: BindTarget::Run(words(&["shell", "notifications", "showHistory"])),
        };
        assert!(build_on(OMARCHY_4_5, &[bind], &sys, &paths).is_err());
        // An Omarchy from before `omarchy shell`.
        let err = build_one(&cmd("shell notifications dismissAll"), &sys).unwrap_err();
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
        // The order of the modifiers makes no other key of it.
        for (one, other) in [("SUPER+SHIFT+Z", "SHIFT+SUPER+Z"), ("ctrl+alt+pgup", "alt+control+Page_Up")] {
            let err = build_on(OMARCHY_4_5, &[key(one, "HOME"), key(other, "END")], &sys, &paths).unwrap_err();
            assert!(err.ends_with("is used twice"), "{err}");
        }
        for (one, other) in [("SUPER+SHIFT+Z", "SUPER+Z"), ("SUPER+Z", "ALT+Z"), ("SUPER+SHIFT+Z", "SUPER+SHIFT+X")] {
            assert_eq!(plan_of(&[key(one, "HOME"), key(other, "END")], &sys, &paths).steps.len(), 2);
        }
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

        // A key that should never have been bound can still be let go.
        sys.reply("omarchy menu keybindings --print", "COMMA  → Terminal\nSUPER + ~  → Toggle Quake console\n");
        let p = plan_of(&[Action::Unbind { keys: "comma".into() }], &sys, &paths);
        assert_eq!((p.detail.as_str(), p.replaces.as_deref()), ("hl.unbind(\"COMMA\")", Some("Terminal")));
        let p = plan_of(&[Action::Unbind { keys: "super+grave".into() }], &sys, &paths);
        assert!(p.detail.contains("\"SUPER + code:49\""), "{}", p.detail);
        assert_eq!(p.replaces.as_deref(), Some("Toggle Quake console"));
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

        let nine = vec![cmd("toggle nightlight"); MOST + 1];
        assert!(build_on(OMARCHY_4_5, &nine, &sys, &paths).unwrap_err().contains("up to 8"));
        assert!(build_on(OMARCHY_4_5, &nine[1..], &sys, &paths).is_ok());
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
    fn pictures_come_in_the_order_of_their_folders_and_names() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let theme = paths.omarchy_state.join("current/theme/backgrounds");
        let (pictures, downloads) = (paths.home.join("Pictures"), paths.home.join("Downloads"));
        let picture = |dir: &Path, name: &str| {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(name), "x").unwrap();
        };
        let set = |name: &str| match build_on(OMARCHY_4_5, &[background(&[name])], &sys, &paths) {
            Ok(Outcome::Plan(plan)) => plan.detail,
            Ok(_) => panic!("expected a plan"),
            Err(why) => why,
        };
        picture(&downloads, "a-lake.png");
        picture(&pictures, "lake-2.png");
        picture(&pictures, "lake-1.png");
        picture(&pictures, "lake.txt");
        picture(&theme, "z-lake.png");
        assert_eq!(set("lake"), "several pictures match `lake`: z-lake.png, lake-1.png, lake-2.png, a-lake.png. Say which one");
        // A whole name in a later folder wins over a part of one before it.
        picture(&downloads, "lake.webp");
        assert_eq!(set("lake"), format!("omarchy theme bg set {}", downloads.join("lake.webp").display()));

        // A folder and a dead link are no pictures, whatever their names say.
        // A link to a picture is one.
        std::fs::create_dir(pictures.join("storm.png")).unwrap();
        std::os::unix::fs::symlink("/nowhere/storm.png", pictures.join("storm-1.png")).unwrap();
        assert!(set("storm").contains("no picture called"));
        std::os::unix::fs::symlink(downloads.join("lake.webp"), pictures.join("storm-2.png")).unwrap();
        assert_eq!(set("storm"), format!("omarchy theme bg set {}", pictures.join("storm-2.png").display()));
    }

    fn deed(card: &str) -> Action {
        Action::Do {
            card: card.into(),
            with: Vec::new(),
            on: None,
        }
    }

    #[test]
    fn do_not_disturb_that_is_on_says_when_it_ends() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("omarchy-shell notifications isDnd", "on\n");
        let said = || match build_on(OMARCHY_4_5, &[cmd("toggle notification silencing on")], &sys, &paths) {
            Ok(Outcome::Question(said)) => said,
            _ => panic!("it is on"),
        };
        let timers = "systemctl --user list-timers --all --output=json makase-quiet.timer";
        sys.reply(timers, "[]");
        assert_eq!(said(), "Do not disturb is on already.");
        let next = (crate::journal::now() + 3600) * 1_000_000;
        sys.reply(timers, &format!(r#"[{{"next":{next},"unit":"makase-quiet.timer"}}]"#));
        assert!(said().starts_with("Do not disturb is on already, and it ends at "), "{}", said());
    }

    #[test]
    fn a_deed_is_planned_from_its_card() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("test state", "flat");
        sys.reply("hypr j/activewindow", r#"{"address":"0x55d0","class":"foot","title":"~","pid":77}"#);
        let p = plan_of(&[deed("test.flip")], &sys, &paths);
        assert_eq!((p.summary.as_str(), p.detail.as_str(), p.tier), ("Flip the test switch", "test flip", Tier::Apply));
        assert_eq!(p.steps[0].about.as_deref(), Some("foot: ~"));
        // The window is in the plan from now on.
        assert!(matches!(&p.steps[0].action, Action::Do { on: Some(window), .. } if window.pid == 77));
        assert_eq!(plan_of(&[deed("test.lose")], &sys, &paths).tier, Tier::Confirm);
        assert!(!sys.ran("test flip"), "a plan changes nothing");

        // Another title is the same plan.
        sys.reply("hypr j/activewindow", r#"{"address":"0x55d0","class":"foot","title":"vim","pid":77}"#);
        assert!(plan_of(&p.actions(), &sys, &paths).reads_like(&p));

        sys.reply("test state", "flipped");
        let Ok(Outcome::Question(said)) = build_on(OMARCHY_4_5, &[deed("test.flip")], &sys, &paths) else {
            panic!("there is nothing to do");
        };
        assert_eq!(said, "The test switch is flipped already.");
        let p = plan_of(&[deed("test.flip"), deed("test.lose")], &sys, &paths);
        assert_eq!((p.detail.as_str(), p.steps[0].already), ("nothing to run\ntest lose", true));

        assert!(build_on(OMARCHY_4_5, &[deed("test.nothing")], &sys, &paths).is_err());
        assert!(build_on(OMARCHY_4_5, &[deed("sound.mute")], &sys, &paths).is_err());
        let own = Action::Own {
            place: crate::action::OwnPlace::Key,
            id: "SUPER + K".into(),
            hash: "00".into(),
        };
        assert!(build_on(OMARCHY_4_5, &[own], &sys, &paths).is_err(), "there is no such key");
    }

    #[test]
    fn a_plan_of_an_older_makase_is_read() {
        let old = r#"{"id":"ab12","steps":[{"action":{"type":"cmd","argv":["toggle","nightlight"]},"tier":"apply","summary":"s","detail":"d","replaces":null}],"tier":"apply","summary":"s","detail":"d","replaces":null}"#;
        let plan: Plan = serde_json::from_str(old).unwrap();
        assert_eq!((plan.enter, plan.done, &plan.steps[0].about), (Enter::Twice, None, &None));
    }

    #[test]
    fn plan_ids_cannot_escape_the_state_dir() {
        assert!(valid_id("18a3f0c2"));
        assert!(!valid_id("../../etc/passwd"));
        assert!(!valid_id(""));
    }

    #[test]
    fn a_menu_entry_opens_under_the_id_this_omarchy_has() {
        use crate::menu::tests::{with_menu, MENU_4_5, MENU_4_6};
        let sys = FakeSystem::default();
        let ollama = cmd("menu summon install.ai.ollama");
        for (menu, id) in [(MENU_4_5, "install.ai.ollama"), (MENU_4_6, "install.ai.cli.ollama")] {
            let paths = with_menu(menu);
            let p = plan_of(std::slice::from_ref(&ollama), &sys, &paths);
            assert_eq!(p.detail, format!("omarchy menu summon {id}"));
            // The rules know the entry by its old id, and it still installs something.
            assert_eq!((p.summary.as_str(), p.tier), ("Menu: Install > AI > Ollama", Tier::Confirm));
            assert_eq!(p.steps[0].action, ollama);

            let key = Action::Bind {
                keys: "SUPER + ALT + O".into(),
                label: String::new(),
                target: BindTarget::Run(vec!["menu".into(), "summon".into(), "install.ai.ollama".into()]),
            };
            assert!(plan_of(&[key], &sys, &paths).detail.contains(&format!("omarchy menu summon {id}")));
        }
        let err = build_on(OMARCHY_4_5, &[cmd("menu summon setup.monitors")], &sys, &with_menu(MENU_4_6)).unwrap_err();
        assert_eq!(err, "this Omarchy version has no menu entry Setup > Monitors");
    }

    #[test]
    fn plans_saved_at_once_do_not_get_in_each_others_way() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let one = plan_of(&[cmd("bar position top")], &sys, &paths);
        std::thread::scope(|scope| {
            for thread in 0..4 {
                let (one, paths) = (&one, &paths);
                scope.spawn(move || {
                    for n in 0..100 {
                        let plan = Plan {
                            id: format!("{thread}a{n}"),
                            ..one.clone()
                        };
                        save(paths, &plan).unwrap();
                        drop_others(paths, &plan.id);
                    }
                });
            }
        });
        // One at a time, only the last one is left.
        save(&paths, &one).unwrap();
        drop_others(&paths, &one.id);
        assert_eq!(load(&paths, &one.id).unwrap().summary, one.summary);
        assert_eq!(std::fs::read_dir(paths.pending("x").parent().unwrap()).unwrap().count(), 1);
    }
}

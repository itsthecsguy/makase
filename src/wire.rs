//! The short form the model writes. Every token the model has to write costs
//! time on a laptop CPU, so its reply is a trimmed spelling of one to three
//! actions, one per line:
//!
//! ```text
//! ["bar","position","bottom"]
//! {"bind":"SUPER + SHIFT + E","label":"Email","webapp":"https://app.hey.com"}
//! {"bind":"CTRL + A","key":"HOME"}
//! {"bind":"SUPER + Q","do":"close-window"}
//! {"bind":"SUPER + N","run":["toggle","nightlight"]}
//! {"unbind":"SUPER + F"}
//! {"set":"input.sensitivity","to":"up 50%"}
//! {"start":"slack"}
//! {"ask":"Which theme?"}
//! {"handoff":"Editing files is outside what Makase changes."}
//! ```
//!
//! A question or a handoff is always the whole reply. A binding that presses
//! a key, moves a window or runs a command carries no label, because its
//! target names it.
//!
//! `train/wire.py` writes the same form, and `tests/fixtures/wire.json` pins
//! the two together.

use crate::action::{Action, BindTarget};
use crate::bind;
use crate::policy::{self, Arg, Rule, PANELS, RULES};
use crate::routes::ROUTES;
use crate::settings::SETTINGS;
use crate::talk::{QUESTIONS, REASONS};
use serde_json::{Map, Value};

const INCOMPLETE: &str = "the model did not finish its answer. Try rephrasing";

/// The most changes one request can make.
pub const MAX_ACTIONS: usize = 3;

fn text(map: &Map<String, Value>, key: &str) -> Option<String> {
    map.get(key).and_then(Value::as_str).map(String::from)
}

fn words(value: &Value) -> Option<Vec<String>> {
    value.as_array()?.iter().map(|w| w.as_str().map(String::from)).collect()
}

fn parse_bind(keys: String, map: &Map<String, Value>) -> Option<Action> {
    if map.len() == 2 {
        let target = if let Some(chord) = text(map, "key") {
            BindTarget::Key(chord)
        } else if let Some(name) = text(map, "do") {
            BindTarget::Do(name)
        } else {
            BindTarget::Run(words(map.get("run")?)?)
        };
        // An unknown target gets an empty label here and a plain refusal
        // from the planner.
        let label = bind::label_for(&target).unwrap_or_default();
        return Some(Action::Bind { keys, label, target });
    }
    let (Some(label), 3) = (text(map, "label"), map.len()) else {
        return None;
    };
    let target = [
        ("omarchy", BindTarget::Omarchy as fn(String) -> BindTarget),
        ("launch", BindTarget::Launch),
        ("webapp", BindTarget::Webapp),
        ("tui", BindTarget::Tui),
        ("menu", BindTarget::Menu),
        ("panel", BindTarget::Panel),
    ]
    .into_iter()
    .find_map(|(kind, make)| text(map, kind).map(make))?;
    Some(Action::Bind { keys, label, target })
}

fn parse_one(line: &str) -> Option<Action> {
    match serde_json::from_str::<Value>(line).ok()? {
        Value::Array(list) => Some(Action::Cmd {
            argv: words(&Value::Array(list))?,
        }),
        Value::Object(map) => {
            if let Some(keys) = text(&map, "bind") {
                return parse_bind(keys, &map);
            }
            if let (2, Some(key), Some(to)) = (map.len(), text(&map, "set"), text(&map, "to")) {
                return Some(Action::Set { key, to });
            }
            if map.len() != 1 {
                return None;
            }
            let (kind, value) = map.iter().next()?;
            let value = value.as_str()?.to_string();
            match kind.as_str() {
                "ask" => Some(Action::Ask { question: value }),
                "handoff" => Some(Action::Handoff { reason: value }),
                "unbind" => Some(Action::Unbind { keys: value }),
                "start" => Some(Action::Start { program: value }),
                _ => None,
            }
        }
        _ => None,
    }
}

/// True for the two replies that change nothing.
pub fn is_talk(action: &Action) -> bool {
    matches!(action, Action::Ask { .. } | Action::Handoff { .. })
}

/// Reads the model's reply. The grammar already fixes the shape, so a failure
/// here means the reply was cut short.
pub fn parse(reply: &str) -> Result<Vec<Action>, String> {
    read_lines(reply.trim(), |line| parse_one(line.trim()))
}

fn read_lines(reply: &str, one: fn(&str) -> Option<Action>) -> Result<Vec<Action>, String> {
    let lines: Vec<&str> = reply.split('\n').collect();
    if lines.len() > MAX_ACTIONS {
        return Err(INCOMPLETE.into());
    }
    let actions: Vec<Action> = lines.into_iter().map(one).collect::<Option<_>>().ok_or(INCOMPLETE)?;
    if actions.len() > 1 && actions.iter().any(is_talk) {
        return Err(INCOMPLETE.into());
    }
    Ok(actions)
}

fn render_one(action: &Action) -> String {
    use serde_json::json;
    // Written by hand because the key order is part of the format.
    match action {
        Action::Cmd { argv } => json!(argv).to_string(),
        Action::Ask { question } => format!("{{\"ask\":{}}}", json!(question)),
        Action::Handoff { reason } => format!("{{\"handoff\":{}}}", json!(reason)),
        Action::Unbind { keys } => format!("{{\"unbind\":{}}}", json!(keys)),
        Action::Set { key, to } => format!("{{\"set\":{},\"to\":{}}}", json!(key), json!(to)),
        Action::Start { program } => format!("{{\"start\":{}}}", json!(program)),
        // No reply has these, and `parse` reads neither.
        Action::Do { .. } | Action::Own { .. } => json!(action).to_string(),
        Action::Bind { keys, label, target } => {
            let (kind, value) = match target {
                BindTarget::Key(chord) => return format!("{{\"bind\":{},\"key\":{}}}", json!(keys), json!(chord)),
                BindTarget::Do(name) => return format!("{{\"bind\":{},\"do\":{}}}", json!(keys), json!(name)),
                BindTarget::Run(argv) => return format!("{{\"bind\":{},\"run\":{}}}", json!(keys), json!(argv)),
                BindTarget::Omarchy(v) => ("omarchy", v),
                BindTarget::Launch(v) => ("launch", v),
                BindTarget::Webapp(v) => ("webapp", v),
                BindTarget::Tui(v) => ("tui", v),
                BindTarget::Menu(v) => ("menu", v),
                BindTarget::Panel(v) => ("panel", v),
            };
            format!("{{\"bind\":{},\"label\":{},\"{kind}\":{}}}", json!(keys), json!(label), json!(value))
        }
    }
}

/// The short form of a reply. `eval` prints it, and so do the tests and the
/// training fixtures.
pub fn render(actions: &[Action]) -> String {
    actions.iter().map(render_one).collect::<Vec<_>>().join("\n")
}

// The compact form, wire version 2.
//
// A model trained for it says so in its file, under `makase.wire_version`,
// and the models of 0.1 to 0.3.2 keep the JSON form above. A reply is still
// one to three lines. Each line starts with a letter for its kind and then
// holds the same words as the JSON form with the quotes, brackets and field
// names gone, so the model writes about nine tokens where the JSON form took
// twenty-six:
//
// ```text
// C bar position bottom             ["bar","position","bottom"]
// C reminder 45 check the oven      ["reminder","45","check the oven"]
// M install.editor.zed              ["menu","summon","install.editor.zed"]
// S input.sensitivity up 50%        {"set":"input.sensitivity","to":"up 50%"}
// Bk CTRL+A|HOME                    {"bind":"CTRL + A","key":"HOME"}
// Bd SUPER+Q|close-window           {"bind":"SUPER + Q","do":"close-window"}
// Br SUPER+N|C toggle nightlight    {"bind":"SUPER + N","run":["toggle","nightlight"]}
// Bl SUPER+P|pavucontrol            label Pavucontrol, launch pavucontrol
// Bw SUPER+Y|youtube                label YouTube, webapp https://youtube.com
// Bw SUPER+E|https://app.acme.io|Mail
// U SUPER+F                         {"unbind":"SUPER + F"}
// A slack                           {"start":"slack"}
// Q1                                {"ask":"Which theme?"}
// H4                                {"handoff":"Makase has no command for that."}
// ```
//
// The second letter of a binding is its kind: k a key, d a window action, r
// a command, o an Omarchy launcher, l an app, t a terminal program, w a web
// app, m a menu and p a panel. A binding carries a label only when it is not
// the one `bind::default_label` gives its target.
//
// A question or a reason is a sentence, so it goes by its place in the
// tables `makase policy` prints. Commands, menu entries, settings and window
// actions go by name. A first try numbered those too, `C9 bottom` for the
// first line above. The same training run then missed 22 of the 752
// hand-written requests where the JSON form missed 18, most of them a wrong
// number, so the names stayed.
//
// `train/wire.py` writes the same form, and `tests/fixtures/wire_v2.json`
// pins the two together, along with the order of the two numbered tables. A
// numbered table that changes order changes what a trained model means, so
// that needs a new wire version.

/// The versions of the reply form this binary reads.
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
pub const VERSIONS: std::ops::RangeInclusive<u32> = 1..=2;

/// Reads a reply in the form its model was trained to write. `ended` says
/// whether the model stopped by itself or ran into the token limit.
///
/// A JSON line that was cut off lacks its closing bracket and fails to read.
/// A compact line has no closing mark, so the start of one is often a whole
/// line too: `S general.gaps_in 1` is what is left of a 10. A compact reply
/// therefore counts only if the model ended it.
pub fn parse_as(version: u32, reply: &str, ended: bool) -> Result<Vec<Action>, String> {
    match version {
        2 if ended => parse_v2(reply),
        2 => Err(INCOMPLETE.into()),
        _ => parse(reply),
    }
}

fn is_menu_rule(rule: &Rule) -> bool {
    matches!(rule.args, [Arg::Route])
}

/// True when the value may hold spaces, and so has to come last.
fn takes_the_rest(spec: &Arg) -> bool {
    matches!(spec, Arg::Listed(_) | Arg::Free { .. } | Arg::Media)
}

fn keys_v2(keys: &str) -> String {
    keys.replace(" + ", "+")
}

fn keys_from_v2(keys: &str) -> Option<String> {
    (!keys.is_empty() && !keys.contains(' ')).then(|| keys.split('+').collect::<Vec<_>>().join(" + "))
}

/// A number with no sign, no space and no leading zero, as the tables are counted.
fn index(text: &str, len: usize) -> Option<usize> {
    let plain = !text.is_empty() && text.len() <= 4 && text.bytes().all(|b| b.is_ascii_digit()) && (text == "0" || !text.starts_with('0'));
    text.parse::<usize>().ok().filter(|n| plain && *n < len)
}

fn command_v2(argv: &[String]) -> Result<String, String> {
    let rule = policy::find(argv).ok_or("no rule for that command")?;
    let args = &argv[rule.prefix.len()..];
    if args.len() > rule.args.len() {
        return Err("too many values for that command".into());
    }
    if is_menu_rule(rule) {
        let route = args
            .first()
            .filter(|name| ROUTES.iter().any(|(route, _, _)| *route == name.as_str()))
            .ok_or("not a menu entry")?;
        return Ok(format!("M {route}"));
    }
    let mut out = format!("C {}", rule.prefix.join(" "));
    for (i, (value, spec)) in args.iter().zip(rule.args).enumerate() {
        let last = i + 1 == rule.args.len();
        if value.is_empty() || value.contains('\n') || (value.contains(' ') && !(last && takes_the_rest(spec))) {
            return Err("a value the compact form cannot hold".into());
        }
        out.push(' ');
        out.push_str(value);
    }
    // A value that begins like the rest of a longer rule would read back as
    // that rule.
    if parse_command_v2(&out).as_deref() != Some(argv) {
        return Err("a value the compact form cannot hold".into());
    }
    Ok(out)
}

fn parse_command_v2(text: &str) -> Option<Vec<String>> {
    let words = |list: &[&str]| list.iter().map(|w| w.to_string()).collect::<Vec<String>>();
    if let Some(name) = text.strip_prefix("M ") {
        let (route, _, _) = ROUTES.iter().find(|(route, _, _)| *route == name)?;
        let rule = RULES.iter().find(|rule| is_menu_rule(rule))?;
        let mut argv = words(rule.prefix);
        argv.push(route.to_string());
        return Some(argv);
    }
    let rest = text.strip_prefix("C ")?;
    // The rule with the most leading words, as `policy::find` picks it.
    let (rule, values) = RULES
        .iter()
        .filter_map(|rule| {
            let after = rest.strip_prefix(rule.prefix.join(" ").as_str())?;
            match after {
                "" => Some((rule, None)),
                _ => after.strip_prefix(' ').map(|values| (rule, Some(values))),
            }
        })
        .max_by_key(|(rule, _)| rule.prefix.len())?;
    if is_menu_rule(rule) {
        return None;
    }
    let mut argv = words(rule.prefix);
    if let Some(values) = values {
        let n = rule.args.len();
        if n == 0 {
            return None;
        }
        let pieces: Vec<&str> = values.splitn(n, ' ').collect();
        for (i, piece) in pieces.iter().enumerate() {
            let rest_of_line = i + 1 == n && takes_the_rest(&rule.args[i]);
            if piece.is_empty() || (piece.contains(' ') && !rest_of_line) || piece.starts_with(' ') || piece.ends_with(' ') {
                return None;
            }
            argv.push(piece.to_string());
        }
    }
    Some(argv)
}

fn render_one_v2(action: &Action) -> Result<String, String> {
    let listed = |list: &[&str], text: &str, what: &str| list.iter().position(|item| *item == text).ok_or(format!("not {what} Makase knows"));
    Ok(match action {
        Action::Do { .. } | Action::Own { .. } => return Err("not something the model may say".into()),
        Action::Cmd { argv } => command_v2(argv)?,
        Action::Ask { question } => format!("Q{}", listed(QUESTIONS, question, "a question")?),
        Action::Handoff { reason } => format!("H{}", listed(REASONS, reason, "a reason")?),
        Action::Unbind { keys } => format!("U {}", keys_v2(keys)),
        Action::Set { key, to } => {
            if !SETTINGS.iter().any(|setting| setting.key == key) {
                return Err("not a setting".into());
            }
            format!("S {key} {to}")
        }
        Action::Start { program } => format!("A {program}"),
        Action::Bind { keys, label, target } => {
            let keys = keys_v2(keys);
            let (kind, value) = match target {
                BindTarget::Key(chord) => return Ok(format!("Bk {keys}|{}", keys_v2(chord))),
                BindTarget::Do(name) => {
                    if !bind::action_names().contains(name) {
                        return Err("not a window action".into());
                    }
                    return Ok(format!("Bd {keys}|{name}"));
                }
                BindTarget::Run(argv) => return Ok(format!("Br {keys}|{}", command_v2(argv)?)),
                BindTarget::Webapp(link) => {
                    // A web app Makase knows goes by its short name.
                    if let Some((slug, _, _)) = bind::WEBAPP_ALIASES.iter().find(|(_, known, to)| to == link && known == label) {
                        return Ok(format!("Bw {keys}|{slug}"));
                    }
                    ('w', link.as_str())
                }
                BindTarget::Omarchy(v) => ('o', v.as_str()),
                BindTarget::Launch(v) => ('l', v.as_str()),
                BindTarget::Tui(v) => ('t', v.as_str()),
                BindTarget::Menu(v) => ('m', v.as_str()),
                BindTarget::Panel(v) => ('p', v.strip_prefix("omarchy.").filter(|_| PANELS.contains(&v.as_str())).unwrap_or(v)),
            };
            if value.is_empty() || value.contains(['|', '\n']) || label.contains('\n') {
                return Err("a binding the compact form cannot hold".into());
            }
            if bind::default_label(target).as_deref() == Some(label.as_str()) {
                format!("B{kind} {keys}|{value}")
            } else {
                format!("B{kind} {keys}|{value}|{label}")
            }
        }
    })
}

/// The compact form of a reply, or why it has none: an action the tables do
/// not hold cannot be written this way.
pub fn render_v2(actions: &[Action]) -> Result<String, String> {
    Ok(actions.iter().map(render_one_v2).collect::<Result<Vec<_>, _>>()?.join("\n"))
}

fn parse_bind_v2(kind: char, rest: &str) -> Option<Action> {
    let (keys, rest) = rest.split_once('|')?;
    let keys = keys_from_v2(keys)?;
    let unlabeled = |target: BindTarget| {
        let label = bind::label_for(&target).unwrap_or_default();
        Action::Bind {
            keys: keys.clone(),
            label,
            target,
        }
    };
    match kind {
        'k' => return Some(unlabeled(BindTarget::Key(keys_from_v2(rest)?))),
        'd' => return bind::action_names().into_iter().find(|name| name == rest).map(|name| unlabeled(BindTarget::Do(name))),
        'r' => return Some(unlabeled(BindTarget::Run(parse_command_v2(rest)?))),
        _ => {}
    }
    let (value, label) = match rest.split_once('|') {
        Some((value, label)) => (value, Some(label.to_string())),
        None => (rest, None),
    };
    if value.is_empty() {
        return None;
    }
    let target = match kind {
        'o' => BindTarget::Omarchy(value.into()),
        'l' => BindTarget::Launch(value.into()),
        't' => BindTarget::Tui(value.into()),
        'm' => BindTarget::Menu(value.into()),
        'p' if PANELS.contains(&format!("omarchy.{value}").as_str()) => BindTarget::Panel(format!("omarchy.{value}")),
        'p' => BindTarget::Panel(value.into()),
        'w' if value.starts_with("https://") => BindTarget::Webapp(value.into()),
        'w' => {
            let (known, link) = bind::webapp(value)?;
            let label = label.unwrap_or_else(|| known.to_string());
            return Some(Action::Bind {
                keys,
                label,
                target: BindTarget::Webapp(link.into()),
            });
        }
        _ => return None,
    };
    let label = label.or_else(|| bind::default_label(&target)).or_else(|| host_label(&target))?;
    Some(Action::Bind { keys, label, target })
}

/// The label for a web address whose host has no dot in it, such as
/// `https://localhost:3000`. There is no site name to take one from, and the
/// grammar still lets the model leave the label out, so the host stands in.
/// `render_v2` always writes the label of such a binding.
fn host_label(target: &BindTarget) -> Option<String> {
    let BindTarget::Webapp(link) = target else {
        return None;
    };
    let host = link.strip_prefix("https://")?;
    let host = &host[..host.find(['/', '?', '#', ':']).unwrap_or(host.len())];
    (!host.is_empty() && !host.contains('.')).then(|| crate::hints::capital(host))
}

fn parse_one_v2(line: &str) -> Option<Action> {
    let mut chars = line.chars();
    let (first, rest) = (chars.next()?, chars.as_str());
    match first {
        'C' | 'M' => Some(Action::Cmd { argv: parse_command_v2(line)? }),
        'S' => {
            let (key, to) = rest.strip_prefix(' ')?.split_once(' ')?;
            let setting = SETTINGS.iter().find(|setting| setting.key == key)?;
            (!to.is_empty()).then(|| Action::Set {
                key: setting.key.to_string(),
                to: to.to_string(),
            })
        }
        'Q' => Some(Action::Ask {
            question: QUESTIONS[index(rest, QUESTIONS.len())?].to_string(),
        }),
        'H' => Some(Action::Handoff {
            reason: REASONS[index(rest, REASONS.len())?].to_string(),
        }),
        'U' => Some(Action::Unbind {
            keys: keys_from_v2(rest.strip_prefix(' ')?)?,
        }),
        'A' => rest
            .strip_prefix(' ')
            .filter(|program| !program.is_empty() && !program.contains(' '))
            .map(|program| Action::Start { program: program.to_string() }),
        'B' => {
            let kind = chars.next()?;
            parse_bind_v2(kind, chars.as_str().strip_prefix(' ')?)
        }
        _ => None,
    }
}

/// Reads a reply in the compact form. As with `parse`, the grammar already
/// fixes the shape, so a failure means the reply was cut short.
pub fn parse_v2(reply: &str) -> Result<Vec<Action>, String> {
    read_lines(reply.trim_matches(['\n', '\r']), parse_one_v2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Pair {
        actions: Vec<Action>,
        wire: String,
    }

    /// The same file is checked by `train/wire.py`.
    #[test]
    fn matches_the_shared_fixture() {
        let pairs: Vec<Pair> = serde_json::from_str(include_str!("../tests/fixtures/wire.json")).unwrap();
        assert!(pairs.len() >= 16);
        for pair in pairs {
            assert_eq!(render(&pair.actions), pair.wire);
            assert_eq!(parse(&pair.wire).unwrap(), pair.actions, "{}", pair.wire);
        }
    }

    #[derive(serde::Deserialize)]
    struct Compact {
        tables: Tables,
        pairs: Vec<CompactPair>,
        none: Vec<String>,
        bad: Vec<String>,
        reads: Vec<CompactPair>,
    }

    #[derive(serde::Deserialize)]
    struct Tables {
        rules: Vec<String>,
        routes: Vec<String>,
        settings: Vec<String>,
        #[serde(rename = "do")]
        actions: Vec<String>,
        questions: Vec<String>,
        reasons: Vec<String>,
        launchers: Vec<(String, String)>,
        menus: Vec<(String, String)>,
        panels: Vec<(String, String)>,
        webapps: Vec<(String, String, String)>,
    }

    #[derive(serde::Deserialize)]
    struct CompactPair {
        json: String,
        wire: String,
    }

    fn compact_fixture() -> Compact {
        serde_json::from_str(include_str!("../tests/fixtures/wire_v2.json")).unwrap()
    }

    /// A model of wire version 2 writes the place of a question or a reason,
    /// not its words. A table that is reordered or shortened would give those
    /// numbers a new meaning under a model already on people's disks. The
    /// other tables go by name, and a name a model learned has to stay.
    #[test]
    fn the_tables_keep_what_a_trained_model_writes() {
        fn held(name: &str, now: Vec<String>, pinned: &[String]) {
            assert!(now.len() >= pinned.len(), "{name} lost entries");
            for (at, (now, pinned)) in now.iter().zip(pinned).enumerate() {
                assert_eq!(now, pinned, "{name} entry {at} changed. That needs a new wire version");
            }
            assert_eq!(now.len(), pinned.len(), "{name} grew. Add the new entries to tests/fixtures/wire_v2.json, at the end");
        }
        fn kept(name: &str, now: Vec<String>, pinned: &[String]) {
            for entry in pinned {
                assert!(now.contains(entry), "{name} lost {entry}. A trained model still writes it");
            }
            assert_eq!(now.len(), pinned.len(), "{name} grew. Add the new entries to tests/fixtures/wire_v2.json");
        }
        let tables = compact_fixture().tables;
        let pairs = |names: &[&str], labels: &[&str]| names.iter().zip(labels).map(|(a, b)| format!("{a} = {b}")).collect::<Vec<_>>();
        let pinned = |list: &[(String, String)]| list.iter().map(|(a, b)| format!("{a} = {b}")).collect::<Vec<_>>();
        kept("rules", RULES.iter().map(|rule| rule.prefix.join(" ")).collect(), &tables.rules);
        kept("routes", ROUTES.iter().map(|(route, _, _)| route.to_string()).collect(), &tables.routes);
        kept("settings", SETTINGS.iter().map(|setting| setting.key.to_string()).collect(), &tables.settings);
        kept("do", bind::action_names(), &tables.actions);
        held("questions", QUESTIONS.iter().map(|q| q.to_string()).collect(), &tables.questions);
        held("reasons", REASONS.iter().map(|r| r.to_string()).collect(), &tables.reasons);
        assert_eq!(
            (policy::LAUNCHERS.len(), policy::MENUS.len(), PANELS.len()),
            (bind::LAUNCHER_LABELS.len(), bind::MENU_LABELS.len(), bind::PANEL_LABELS.len())
        );
        kept("launchers", pairs(policy::LAUNCHERS, bind::LAUNCHER_LABELS), &pinned(&tables.launchers));
        kept("menus", pairs(policy::MENUS, bind::MENU_LABELS), &pinned(&tables.menus));
        kept("panels", pairs(PANELS, bind::PANEL_LABELS), &pinned(&tables.panels));
        let sites = |list: Vec<(String, String, String)>| list.into_iter().map(|(a, b, c)| format!("{a} = {b} = {c}")).collect::<Vec<_>>();
        let now = bind::WEBAPP_ALIASES.iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect();
        kept("webapps", sites(now), &sites(tables.webapps));
    }

    /// The same file is checked by `train/wire.py`.
    #[test]
    fn the_compact_form_matches_the_shared_fixture() {
        let fixture = compact_fixture();
        assert!(fixture.pairs.len() >= 40);
        for pair in &fixture.pairs {
            let actions = parse(&pair.json).unwrap();
            assert_eq!(render_v2(&actions).as_deref(), Ok(pair.wire.as_str()), "{}", pair.json);
            assert_eq!(parse_v2(&pair.wire).as_ref(), Ok(&actions), "{}", pair.wire);
            assert_eq!(parse_as(2, &pair.wire, true).as_ref(), Ok(&actions));
            assert_eq!(parse_as(1, &pair.json, true).as_ref(), Ok(&actions));
            // The JSON form shows by itself when it was cut off. The compact
            // form does not, so a reply the model did not end is refused.
            assert_eq!(parse_as(1, &pair.json, false).as_ref(), Ok(&actions));
            assert!(parse_as(2, &pair.wire, false).is_err(), "{}", pair.wire);
            // Each form is refused where the other is expected.
            assert!(parse_as(1, &pair.wire, true).is_err(), "{}", pair.wire);
            assert!(parse_as(2, &pair.json, true).is_err(), "{}", pair.json);
        }
        // Lines the model may write that `render_v2` never does.
        assert!(!fixture.reads.is_empty());
        for pair in &fixture.reads {
            let actions = parse(&pair.json).unwrap();
            assert_eq!(parse_v2(&pair.wire).as_ref(), Ok(&actions), "{}", pair.wire);
            assert_ne!(render_v2(&actions).as_deref(), Ok(pair.wire.as_str()), "{}", pair.wire);
        }
        for json in &fixture.none {
            assert!(render_v2(&parse(json).unwrap()).is_err(), "{json}");
        }
        for bad in &fixture.bad {
            assert!(parse_v2(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn every_rule_fits_the_compact_form() {
        for (at, rule) in RULES.iter().enumerate() {
            // A value that may hold spaces takes the rest of the line, so
            // nothing can follow it.
            for (i, spec) in rule.args.iter().enumerate() {
                assert!(!takes_the_rest(spec) || i + 1 == rule.args.len(), "rule {at}: a value with spaces must come last");
                if let Arg::OneOf(choices) = spec {
                    assert!(choices.iter().all(|c| !c.is_empty() && !c.contains([' ', '\n'])), "rule {at}: a choice has a space in it");
                }
                if let Arg::IntOr { word, .. } = spec {
                    assert!(!word.contains(' '));
                }
                if let Arg::PercentOr(words) = spec {
                    assert!(words.iter().all(|w| !w.contains(' ')));
                }
            }
            // Its name leads back to it. No word of it holds a space, or
            // the line could not be split back into words.
            assert!(rule.prefix.iter().all(|word| !word.is_empty() && !word.contains([' ', '\n', '|'])), "rule {at}");
            let argv: Vec<String> = rule.prefix.iter().map(|w| w.to_string()).collect();
            if is_menu_rule(rule) {
                assert_eq!(RULES.iter().filter(|r| is_menu_rule(r)).count(), 1);
                assert_eq!(parse_command_v2(&format!("C {}", rule.prefix.join(" "))), None);
                continue;
            }
            let short = format!("C {}", rule.prefix.join(" "));
            assert_eq!(command_v2(&argv).as_deref(), Ok(short.as_str()));
            assert_eq!(parse_command_v2(&short), Some(argv));
        }
        for (route, _, _) in ROUTES {
            assert!(!route.contains([' ', '\n', '|']), "{route}");
            let argv = parse_command_v2(&format!("M {route}")).unwrap();
            assert_eq!(argv.last().map(String::as_str), Some(*route));
            assert_eq!(command_v2(&argv), Ok(format!("M {route}")));
            assert!(policy::find(&argv).is_some_and(is_menu_rule));
        }
    }

    /// `reminder` takes a number and `reminder show` takes nothing, so a
    /// line is read as the rule with the most words, the way a command is.
    #[test]
    fn a_line_is_read_as_the_longest_rule_it_starts_with() {
        let argv = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<String>>();
        assert_eq!(parse_command_v2("C reminder show"), Some(argv(&["reminder", "show"])));
        assert_eq!(parse_command_v2("C reminder 5 show me"), Some(argv(&["reminder", "5", "show me"])));
        assert_eq!(parse_command_v2("C system lock"), Some(argv(&["system", "lock"])));
        assert_eq!(parse_command_v2("C system reboot"), Some(argv(&["system", "reboot"])));
        assert_eq!(parse_command_v2("C theme bg set a b.png"), Some(argv(&["theme", "bg", "set", "a b.png"])));
        assert_eq!(parse_command_v2("C theme set bg next"), Some(argv(&["theme", "set", "bg next"])));
        // A rule that takes no value is not the start of a longer line.
        assert_eq!(parse_command_v2("C reminder show me"), None);
        // Part of a word is not the word.
        assert_eq!(parse_command_v2("C themes set nord"), None);
        assert_eq!(parse_command_v2("C theme setnord"), None);
        for (rule, longer) in RULES.iter().flat_map(|a| RULES.iter().map(move |b| (a, b))) {
            if longer.prefix.len() > rule.prefix.len() && longer.prefix.starts_with(rule.prefix) {
                // Written with the longer rule's next word as its value, the
                // shorter rule reads back as the longer one, as it does in
                // the JSON form. Nothing is lost, because `policy::find`
                // makes the same choice.
                let argv: Vec<String> = longer.prefix.iter().map(|w| w.to_string()).collect();
                assert!(std::ptr::eq(policy::find(&argv).unwrap(), longer));
                assert_eq!(parse_command_v2(&command_v2(&argv).unwrap()), Some(argv));
            }
        }
    }

    #[test]
    fn every_table_entry_has_a_compact_form_that_reads_back() {
        let both_ways = |action: Action| {
            let short = render_v2(std::slice::from_ref(&action)).unwrap();
            assert_eq!(parse_v2(&short), Ok(vec![action]), "{short}");
            short
        };
        for setting in SETTINGS {
            assert!(!setting.key.contains([' ', '\n']), "{}", setting.key);
            let short = both_ways(Action::Set {
                key: setting.key.into(),
                to: "reset".into(),
            });
            assert_eq!(short, format!("S {} reset", setting.key));
        }
        for (at, question) in QUESTIONS.iter().enumerate() {
            assert_eq!(both_ways(Action::Ask { question: question.to_string() }), format!("Q{at}"));
        }
        for (at, reason) in REASONS.iter().enumerate() {
            assert_eq!(both_ways(Action::Handoff { reason: reason.to_string() }), format!("H{at}"));
        }
        let bound = |label: &str, target: BindTarget| Action::Bind {
            keys: "SUPER + F1".into(),
            label: label.into(),
            target,
        };
        for name in bind::action_names() {
            assert!(!name.contains([' ', '\n', '|']), "{name}");
            let target = BindTarget::Do(name.clone());
            let label = bind::label_for(&target).unwrap();
            assert_eq!(both_ways(bound(&label, target)), format!("Bd SUPER+F1|{name}"));
        }
        for (slug, label, link) in bind::WEBAPP_ALIASES {
            assert!(slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) && !slug.is_empty(), "{slug}");
            assert!(link.starts_with("https://") && bind::check_target(&BindTarget::Webapp(link.to_string())).is_ok(), "{link}");
            assert!(bind::check_label(label).is_ok());
            assert_eq!(bind::WEBAPP_ALIASES.iter().filter(|(s, _, l)| s == slug || l == link).count(), 1, "{slug} is listed twice");
            assert_eq!(both_ways(bound(label, BindTarget::Webapp(link.to_string()))), format!("Bw SUPER+F1|{slug}"));
            // Under another label it is spelled by its address.
            assert!(both_ways(bound("Mine", BindTarget::Webapp(link.to_string()))).ends_with("|Mine"));
        }
        for (names, labels, kind, make) in [
            (policy::LAUNCHERS, bind::LAUNCHER_LABELS, 'o', BindTarget::Omarchy as fn(String) -> BindTarget),
            (policy::MENUS, bind::MENU_LABELS, 'm', BindTarget::Menu),
            (PANELS, bind::PANEL_LABELS, 'p', BindTarget::Panel),
        ] {
            for (name, label) in names.iter().zip(labels) {
                let short = both_ways(bound(label, make(name.to_string())));
                assert_eq!(short, format!("B{kind} SUPER+F1|{}", name.strip_prefix("omarchy.").unwrap_or(name)));
                assert!(both_ways(bound("Mine", make(name.to_string()))).ends_with("|Mine"));
            }
        }
        // The text box's own panel is not in the list and keeps its full name.
        both_ways(bound("Makase", BindTarget::Panel(bind::SELF_PANEL.into())));
    }

    #[test]
    fn a_binding_without_a_label_is_named_by_its_target() {
        let got = parse("{\"bind\":\"CTRL + A\",\"key\":\"HOME\"}\n{\"bind\":\"CTRL + E\",\"key\":\"END\"}").unwrap();
        let labels: Vec<&str> = got
            .iter()
            .map(|a| match a {
                Action::Bind { label, .. } => label.as_str(),
                _ => panic!(),
            })
            .collect();
        assert_eq!(labels, ["Send HOME", "Send END"]);
        let got = parse("{\"bind\":\"SUPER + N\",\"run\":[\"toggle\",\"nightlight\"]}").unwrap();
        assert!(matches!(&got[0], Action::Bind { label, .. } if label == "Toggle the night light"));
    }

    #[test]
    fn refuses_cut_off_and_odd_replies() {
        for bad in [
            "",
            "[\"bar\",\"position\"",
            "[\"bar\",3]",
            "{\"ask\":\"x\",\"handoff\":\"y\"}",
            "{\"bind\":\"SUPER + E\",\"label\":\"x\"}",
            "{\"bind\":\"SUPER + E\",\"label\":\"x\",\"exec\":\"rm -rf ~\"}",
            "{\"bind\":\"SUPER + E\",\"label\":\"x\",\"launch\":\"a\",\"tui\":\"b\"}",
            "{\"bind\":\"SUPER + E\",\"exec\":\"rm -rf ~\"}",
            "{\"bind\":\"SUPER + E\",\"run\":\"toggle nightlight\"}",
            "{\"set\":\"general.gaps_in\"}",
            "{\"set\":\"general.gaps_in\",\"to\":5}",
            "{\"shell\":\"rm -rf ~\"}",
            "\"bar\"",
            // Talk is the whole reply or no part of it.
            "[\"toggle\",\"nightlight\"]\n{\"ask\":\"Anything else?\"}",
            "{\"handoff\":\"a\"}\n{\"handoff\":\"b\"}",
            // Four changes is one too many.
            "[\"toggle\",\"bar\"]\n[\"toggle\",\"bar\"]\n[\"toggle\",\"bar\"]\n[\"toggle\",\"bar\"]",
            "[\"toggle\",\"bar\"]\n",
            "[\"toggle\",\"bar\"]\n\n[\"toggle\",\"nightlight\"]",
        ] {
            let got = parse(bad);
            // A trailing newline is trimmed, so that one reply is fine.
            if bad == "[\"toggle\",\"bar\"]\n" {
                assert_eq!(got.unwrap().len(), 1);
            } else {
                assert!(got.is_err(), "{bad}");
            }
        }
    }
}

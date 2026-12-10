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
    let lines: Vec<&str> = reply.trim().split('\n').collect();
    if lines.len() > MAX_ACTIONS {
        return Err(INCOMPLETE.into());
    }
    let actions: Vec<Action> = lines.iter().map(|line| parse_one(line.trim())).collect::<Option<_>>().ok_or(INCOMPLETE)?;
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

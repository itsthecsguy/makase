//! The only things the model may say. Its reply is one to three of these.
//!
//! The model never writes shell or Lua. `plan` checks an action against the
//! policy and settings tables, and `apply` turns it into a command or a
//! config line.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    /// Run `omarchy <argv...>`. The words must match a policy rule.
    Cmd { argv: Vec<String> },
    /// Add a keybinding to `~/.config/hypr/bindings.lua`.
    Bind { keys: String, label: String, target: BindTarget },
    /// Take a keybinding away without putting anything in its place.
    Unbind { keys: String },
    /// Change a setting from `settings::SETTINGS`. `to` is a value such as
    /// `12`, `on`, `up 50%` or `reset`.
    Set { key: String, to: String },
    /// Start a program at every login.
    Start { program: String },
    /// The request was ambiguous. Ask one question instead of guessing.
    Ask { question: String },
    /// The request is real but outside what Makase does. Pass it to an agent.
    Handoff { reason: String },
}

/// What a keybinding does. There is no raw command variant on purpose: it
/// would let the model write shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum BindTarget {
    /// An Omarchy launcher: `browser`, `editor`, `nautilus`.
    Omarchy(String),
    /// A desktop app by its command name.
    Launch(String),
    /// An https URL opened as a web app.
    Webapp(String),
    /// A terminal program run in the default terminal.
    Tui(String),
    /// An Omarchy menu route.
    Menu(String),
    /// A shell panel id such as `omarchy.network`.
    Panel(String),
    /// Press another key instead: `HOME`, or `CTRL + LEFT`.
    Key(String),
    /// A window manager action from `bind::DO`, such as `close-window`.
    Do(String),
    /// An allowlisted Omarchy command, checked like a `Cmd`.
    Run(Vec<String>),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_type_and_extra_fields() {
        assert!(serde_json::from_str::<Action>(r#"{"type":"shell","argv":["rm"]}"#).is_err());
        assert!(serde_json::from_str::<Action>(r#"{"type":"cmd","argv":[],"sudo":true}"#).is_err());
        assert!(serde_json::from_str::<Action>(r#"{"type":"bind","keys":"SUPER + E","label":"x","target":{"kind":"exec","value":"rm -rf ~"}}"#).is_err());
    }
}

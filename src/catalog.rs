//! The machine's own list of Omarchy commands, from `omarchy commands --all --json`.
//!
//! A command the model names must exist here. That is what stops a model
//! trained on one Omarchy release from running a route a later release removed.

use crate::system::{words, System};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Command {
    pub route: String,
    #[serde(default)]
    pub requires_sudo: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub routes: Vec<String>,
    /// The usage text, such as `position [top|bottom] | autohide [on|off]`.
    #[serde(default)]
    pub args: String,
}

#[derive(Deserialize)]
struct Raw {
    commands: Vec<Command>,
}

pub struct Catalog {
    commands: Vec<Command>,
}

impl Catalog {
    pub fn from_json(json: &str) -> Result<Self, String> {
        let raw: Raw = serde_json::from_str(json).map_err(|e| format!("could not read the Omarchy command list: {e}"))?;
        Ok(Catalog { commands: raw.commands })
    }

    /// What `omarchy commands --all --json` prints on this machine, right now.
    pub fn ask(sys: &dyn System) -> Result<String, String> {
        let out = sys
            .run("omarchy", &words(&["commands", "--all", "--json"]))
            .map_err(|e| format!("could not run omarchy: {e}"))?;
        if !out.ok {
            return Err(format!("omarchy commands failed: {}", out.stderr.trim()));
        }
        Ok(out.stdout)
    }

    /// Omarchy's own answer, never a kept copy. Everything that runs a
    /// command is checked against this one.
    pub fn load(sys: &dyn System) -> Result<Self, String> {
        Self::from_json(&Self::ask(sys)?)
    }

    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// True when this Omarchy has the command a rule starts with and Makase
    /// may run it.
    ///
    /// A rule such as `bar position` is a subcommand of the `bar` route, so
    /// every word past the route must show up in that command's usage text.
    /// That keeps a rule for a subcommand this release lacks off the menu.
    pub fn supports(&self, prefix: &[&str]) -> bool {
        let argv: Vec<String> = prefix.iter().map(|w| w.to_string()).collect();
        let Some((cmd, matched)) = self.resolve_len(&argv) else {
            return false;
        };
        if cmd.hidden || cmd.requires_sudo {
            return false;
        }
        let usage: Vec<&str> = cmd.args.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).collect();
        prefix[matched..].iter().all(|word| usage.contains(word))
    }

    /// The command whose route is the longest word prefix of `argv`.
    #[cfg(test)]
    pub fn resolve(&self, argv: &[String]) -> Option<&Command> {
        self.resolve_len(argv).map(|(cmd, _)| cmd)
    }

    fn resolve_len(&self, argv: &[String]) -> Option<(&Command, usize)> {
        let mut best: Option<(&Command, usize)> = None;
        for cmd in &self.commands {
            for route in std::iter::once(&cmd.route).chain(cmd.routes.iter()) {
                let route_words = route_words(route);
                if route_words.is_empty() || route_words.len() > argv.len() {
                    continue;
                }
                if route_words.iter().zip(argv).all(|(r, a)| r == a) && best.is_none_or(|(_, n)| route_words.len() > n) {
                    best = Some((cmd, route_words.len()));
                }
            }
        }
        best
    }
}

/// Routes may or may not carry the leading `omarchy` word. Accept both.
fn route_words(route: &str) -> Vec<&str> {
    let mut words: Vec<&str> = route.split_whitespace().collect();
    if words.first() == Some(&"omarchy") {
        words.remove(0);
    }
    words
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub const FIXTURE: &str = include_str!("../tests/fixtures/commands.json");

    fn argv(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn resolves_longest_route() {
        let cat = Catalog::from_json(FIXTURE).unwrap();
        assert_eq!(cat.resolve(&argv("theme set nord")).unwrap().route, "omarchy theme set");
        assert_eq!(cat.resolve(&argv("system lock")).unwrap().route, "omarchy system lock");
        assert_eq!(cat.resolve(&argv("system reboot")).unwrap().route, "omarchy system");
        // `bar` is one command that takes subcommands as arguments.
        assert_eq!(cat.resolve(&argv("bar position bottom")).unwrap().route, "omarchy bar");
        assert!(cat.resolve(&argv("nonsense now")).is_none());
    }

    #[test]
    fn accepts_routes_with_omarchy_prefix() {
        let cat = Catalog::from_json(r#"{"ok":true,"commands":[{"route":"omarchy font set"}]}"#).unwrap();
        assert!(cat.resolve(&argv("font set Hack")).is_some());
    }

    #[test]
    fn resolves_aliases_in_routes() {
        let cat = Catalog::from_json(r#"{"ok":true,"commands":[{"route":"a b-c","routes":["a b c","a b-c"]}]}"#).unwrap();
        assert_eq!(cat.resolve(&argv("a b c on")).unwrap().route, "a b-c");
    }

    /// The command list a real Omarchy 4.5.0 laptop printed. Every rule and
    /// launcher has to hold up against it.
    #[test]
    fn every_rule_exists_on_omarchy_4_5() {
        let cat = Catalog::from_json(include_str!("../tests/fixtures/commands-4.5.0.json")).unwrap();
        for rule in crate::policy::RULES {
            assert!(cat.supports(crate::policy::route(rule)), "omarchy {}", rule.prefix.join(" "));
        }
        for name in crate::policy::LAUNCHERS {
            assert!(cat.supports(&["launch", name]), "omarchy launch {name}");
        }
        assert!(!cat.supports(&["dock", "visibility"]));
        assert!(!cat.supports(&["update"]));
    }

    #[test]
    fn supports_only_what_this_release_has() {
        let cat = Catalog::from_json(FIXTURE).unwrap();
        assert!(cat.supports(&["theme", "set"]));
        // Subcommands named in the usage text of a wider command.
        assert!(cat.supports(&["bar", "position"]));
        assert!(cat.supports(&["reminder", "show"]));
        // `bar` exists, but this release has no such subcommand.
        assert!(!cat.supports(&["bar", "visibility"]));
        assert!(!cat.supports(&["dock", "position"]));
        // Present, but needs sudo or is hidden.
        assert!(!cat.supports(&["update"]));
        assert!(!cat.supports(&["apply", "hardware"]));
    }
}

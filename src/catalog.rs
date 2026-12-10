//! The machine's own list of Omarchy commands, from `omarchy commands --all --json`.
//!
//! A command the model names must exist here. That is what stops a model
//! trained on one Omarchy release from running a route a later release removed.

use crate::renames::{Rename, RENAMES};
use crate::system::{words, System};
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// What the `omarchy` of Omarchy A prints for a command it does not route.
/// Omarchy A is the port to Apple tablets and phones. Its `omarchy` is a
/// short script that cannot list its commands, so on that port alone the
/// list is read from the `omarchy-*` programs it installs. See `programs`.
const PORT_REFUSAL: &str = "Unsupported Omarchy CLI command in this labwc port";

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
    /// Set by `programs`, never by Omarchy.
    #[serde(default)]
    from_programs: bool,
}

pub struct Catalog {
    commands: Vec<Command>,
    from_programs: bool,
}

impl Catalog {
    pub fn from_json(json: &str) -> Result<Self, String> {
        let raw: Raw = serde_json::from_str(json).map_err(|e| format!("could not read the Omarchy command list: {e}"))?;
        Ok(Catalog {
            commands: raw.commands,
            from_programs: raw.from_programs,
        })
    }

    /// What `omarchy commands --all --json` prints on this machine, right now.
    pub fn ask(sys: &dyn System) -> Result<String, String> {
        // Omarchy A's `omarchy` sets the same default for `OMARCHY_PATH`.
        let root = std::env::var_os("OMARCHY_PATH").map(PathBuf::from).unwrap_or_else(|| "/usr/share/omarchy".into());
        Self::ask_in(sys, &[root.join("bin"), "/usr/bin".into()])
    }

    /// `dirs` is where the `omarchy-*` programs of Omarchy A are. No other
    /// Omarchy has them read.
    fn ask_in(sys: &dyn System, dirs: &[PathBuf]) -> Result<String, String> {
        let out = sys
            .run("omarchy", &words(&["commands", "--all", "--json"]))
            .map_err(|e| format!("could not run omarchy: {e}"))?;
        if out.ok {
            return Ok(out.stdout);
        }
        if out.stderr.contains(PORT_REFUSAL) {
            if let Some(list) = programs(dirs) {
                return Ok(list);
            }
        }
        Err(format!("omarchy commands failed: {}", out.stderr.trim()))
    }

    /// Omarchy's own answer, never a kept copy. Everything that runs a
    /// command is checked against this one.
    pub fn load(sys: &dyn System) -> Result<Self, String> {
        Self::from_json(&Self::ask(sys)?)
    }

    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// True when Omarchy could not list its commands and Makase read them
    /// from the programs on disk. That happens on Omarchy A only.
    pub fn read_from_programs(&self) -> bool {
        self.from_programs
    }

    /// True on an Omarchy with a command that changes one color of the theme
    /// in use. Omarchy A has it, as `omarchy theme color-set`. Omarchy itself
    /// has `omarchy theme color`, which only prints a color.
    pub fn sets_theme_colors(&self) -> bool {
        self.supports(&["theme", "color", "set"]) || self.supports(&["theme", "color-set"])
    }

    /// True when this Omarchy has the command a rule starts with and Makase
    /// may run it, under its own name or under the name a newer Omarchy gave it.
    pub fn supports(&self, prefix: &[&str]) -> bool {
        self.has(prefix) || self.renamed(prefix).is_some()
    }

    /// The rename this Omarchy needs for a command: it hides or lacks the old
    /// name and has the new one.
    pub fn renamed<S: AsRef<str>>(&self, argv: &[S]) -> Option<&'static Rename> {
        RENAMES.iter().find(|r| r.applies_to(argv) && !self.has(r.old) && self.has(r.new))
    }

    /// `argv` as this Omarchy names it.
    pub fn modern(&self, argv: &[String]) -> Vec<String> {
        self.renamed(argv).map_or_else(|| argv.to_vec(), |r| r.to_new(argv))
    }

    /// True when this Omarchy has the command under exactly this name.
    ///
    /// A rule such as `bar position` is a subcommand of the `bar` route, so
    /// every word past the route must show up in that command's usage text.
    /// That keeps a rule for a subcommand this release lacks off the menu.
    fn has(&self, prefix: &[&str]) -> bool {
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

/// The command list of an Omarchy that cannot print one, in the form
/// `omarchy commands --all --json` has. Every `omarchy-<words>` program in
/// `dirs` is the command `omarchy <words>`, which is how Omarchy names them.
///
/// Omarchy's scripts say in their first lines whether they are hidden or
/// need sudo, and what arguments they take. Those lines are read here, so a
/// hidden command stays off the menu on this port too. A script without
/// them counts as an ordinary command.
fn programs(dirs: &[PathBuf]) -> Option<String> {
    let mut commands = std::collections::BTreeMap::new();
    for dir in dirs {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(rest) = name.strip_prefix("omarchy-") else { continue };
            if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                continue;
            }
            let route = format!("omarchy {}", rest.replace('-', " "));
            // The first folder wins, as it does on the search path.
            if commands.contains_key(&route) {
                continue;
            }
            let head = head(&entry.path());
            let says = |key: &str| head.lines().find_map(|line| line.trim().strip_prefix("# omarchy:")?.strip_prefix(key)?.strip_prefix('='));
            let command = serde_json::json!({
                "route": route,
                "requires_sudo": says("requires-sudo").map(str::trim) == Some("true"),
                "hidden": says("hidden").map(str::trim) == Some("true"),
                "args": says("args").unwrap_or("").trim(),
            });
            commands.insert(route, command);
        }
    }
    if commands.is_empty() {
        return None;
    }
    Some(serde_json::json!({ "from_programs": true, "commands": commands.into_values().collect::<Vec<_>>() }).to_string())
}

/// The start of a file, which is where a script keeps its `# omarchy:` lines.
fn head(path: &Path) -> String {
    use std::io::Read;
    let mut bytes = Vec::new();
    if let Ok(file) = std::fs::File::open(path) {
        let _ = file.take(4096).read_to_end(&mut bytes);
    }
    String::from_utf8_lossy(&bytes).into_owned()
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

    use crate::system::fake::FakeSystem;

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

    /// Omarchy A as it is with its `omarchy` taught to route these commands.
    fn omarchy_a(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("makase-test-programs-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let script = |name: &str, lines: &str| std::fs::write(dir.join(name), format!("#!/bin/bash\n{lines}\nexit 0\n")).unwrap();
        script("omarchy-theme-set", "# omarchy:summary=Set a theme\n# omarchy:args=<theme-name>");
        script("omarchy-theme-color", "# omarchy:args=(--all | <key>)\n# omarchy:hidden=true");
        script("omarchy-theme-color-set", "# Live-edit a color key");
        script("omarchy-update", "# omarchy:requires-sudo=true");
        script("omarchy-bar", "# omarchy:args=position [top|bottom] | autohide [on|off]");
        script("omarchy-", "");
        script("omarchy-not a command", "");
        script("labwc", "");
        dir
    }

    fn refuses(stderr: &str) -> FakeSystem {
        let sys = FakeSystem::default();
        sys.fail("omarchy commands --all --json", stderr);
        sys
    }

    #[test]
    fn omarchy_a_has_its_commands_read_from_its_programs() {
        let dir = omarchy_a("read");
        let list = Catalog::ask_in(&refuses("Unsupported Omarchy CLI command in this labwc port\n"), &[dir.clone(), dir]).unwrap();
        let cat = Catalog::from_json(&list).unwrap();
        assert!(cat.read_from_programs());
        assert_eq!(cat.len(), 5, "{list}");
        assert!(cat.supports(&["theme", "set"]));
        assert!(cat.supports(&["bar", "position"]));
        assert!(!cat.supports(&["bar", "visibility"]));
        // The scripts' own first lines are kept to.
        assert!(!cat.supports(&["theme", "color"]));
        assert!(!cat.supports(&["update"]));
        assert!(!cat.supports(&["font", "set"]));
        assert!(cat.sets_theme_colors());
    }

    #[test]
    fn no_other_omarchy_has_its_programs_read() {
        let dir = omarchy_a("other");
        for stderr in ["", "omarchy: command not found", "Unknown command: commands", "Unsupported"] {
            let err = Catalog::ask_in(&refuses(stderr), std::slice::from_ref(&dir)).unwrap_err();
            assert!(err.starts_with("omarchy commands failed"), "{stderr}: {err}");
        }
        // An Omarchy that answers is taken at its word, whatever is on disk.
        let sys = FakeSystem::default();
        sys.reply("omarchy commands --all --json", FIXTURE);
        let cat = Catalog::from_json(&Catalog::ask_in(&sys, std::slice::from_ref(&dir)).unwrap()).unwrap();
        assert!(!cat.read_from_programs());
        assert!(!cat.sets_theme_colors());
        // Omarchy A with none of its programs where they should be.
        let empty = dir.join("nothing-here");
        assert!(Catalog::ask_in(&refuses("Unsupported Omarchy CLI command in this labwc port"), &[empty]).is_err());
    }

    /// Omarchy has `omarchy theme color`, which prints a color. Nothing in
    /// 4.5.0 sets one, so theme colors stay off there.
    #[test]
    fn omarchy_itself_sets_no_theme_colors() {
        let cat = Catalog::from_json(include_str!("../tests/fixtures/commands-4.5.0.json")).unwrap();
        assert!(!cat.sets_theme_colors());
        assert!(!cat.read_from_programs());
    }

    /// The command list of Omarchy 4.6.0, which renamed four commands Makase
    /// runs. Every rule and launcher still has to be on offer.
    #[test]
    fn every_rule_exists_on_omarchy_4_6() {
        let cat = Catalog::from_json(include_str!("../tests/fixtures/commands-4.6.0.json")).unwrap();
        for rule in crate::policy::RULES {
            assert!(cat.supports(crate::policy::route(rule)), "omarchy {}", rule.prefix.join(" "));
        }
        for name in crate::policy::LAUNCHERS {
            assert!(cat.supports(&["launch", name]), "omarchy launch {name}");
        }
    }

    #[test]
    fn renames_only_where_the_old_name_is_gone() {
        let old = Catalog::from_json(include_str!("../tests/fixtures/commands-4.5.0.json")).unwrap();
        let new = Catalog::from_json(include_str!("../tests/fixtures/commands-4.6.0.json")).unwrap();
        for rename in crate::renames::RENAMES {
            assert!(old.renamed(rename.old).is_none(), "4.5 still has omarchy {}", rename.old.join(" "));
            assert!(new.renamed(rename.old).is_some(), "4.6 renamed omarchy {}", rename.old.join(" "));
        }
        assert_eq!(new.modern(&argv("toggle touchpad off")), argv("device touchpad off"));
        assert_eq!(old.modern(&argv("toggle touchpad off")), argv("toggle touchpad off"));
        assert_eq!(new.modern(&argv("theme set nord")), argv("theme set nord"));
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

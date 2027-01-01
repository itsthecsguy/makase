//! The Omarchy menu as it is on this machine.
//!
//! The model knows the entries of Omarchy 4.5.0, by the ids in `routes`.
//! Omarchy 4.6 moved some and dropped others. Asked to open an id it does not
//! have, Omarchy opens nothing and still reports that all went well, so a
//! plan is held to the menu files the desktop itself reads.

use crate::system::Paths;
use std::collections::HashSet;

/// Entries Omarchy 4.6 moved, old id first. The new one runs the same
/// command, or opens the same file, as the old one did.
const MOVED: &[(&str, &str)] = &[
    ("setup.keybindings", "setup.keyboard.keybindings"),
    ("setup.typing.keyboard", "setup.keyboard.inputs"),
    ("setup.typing.input", "setup.keyboard.input-methods"),
    ("setup.language", "setup.region.language"),
    ("setup.config.git", "setup.git"),
    ("update.timezone", "setup.region.timezone"),
    ("install.ai.amp", "install.ai.desktop.amp"),
    ("install.ai.chatgpt", "install.ai.desktop.chatgpt"),
    ("install.ai.claude", "install.ai.desktop.claude"),
    ("install.ai.grok-bot", "install.ai.desktop.grok-bot"),
    ("install.ai.hermes", "install.ai.desktop.hermes"),
    ("install.ai.lm-studio", "install.ai.desktop.lm-studio"),
    ("install.ai.ollama", "install.ai.cli.ollama"),
    ("install.ai.openclaw", "install.ai.desktop.openclaw"),
    ("install.ai.perplexity", "install.ai.desktop.perplexity"),
    ("install.ai.t3-code", "install.ai.desktop.t3-code"),
    ("remove.ai.amp", "remove.ai.desktop.amp"),
    ("remove.ai.chatgpt", "remove.ai.desktop.chatgpt"),
    ("remove.ai.claude", "remove.ai.desktop.claude"),
    ("remove.ai.grok-bot", "remove.ai.desktop.grok-bot"),
    ("remove.ai.hermes", "remove.ai.desktop.hermes"),
    ("remove.ai.lm-studio", "remove.ai.desktop.lm-studio"),
    ("remove.ai.ollama", "remove.ai.cli.ollama"),
    ("remove.ai.openclaw", "remove.ai.desktop.openclaw"),
    ("remove.ai.perplexity", "remove.ai.desktop.perplexity"),
    ("remove.ai.t3-code", "remove.ai.desktop.t3-code"),
];

/// The id this Omarchy has for a menu entry, or `None` when it has no such
/// entry. Where the menu cannot be read, the id comes back as it is.
pub fn entry_here(route: &str, paths: &Paths) -> Option<String> {
    let Some(there) = ids(paths) else { return Some(route.to_string()) };
    entry_in(route, &there)
}

fn entry_in(route: &str, there: &HashSet<String>) -> Option<String> {
    let moved = MOVED.iter().find(|(old, _)| *old == route).map(|(_, new)| *new);
    [Some(route), moved].into_iter().flatten().find(|id| there.contains(*id)).map(String::from)
}

/// One entry, as far as Makase needs it.
#[derive(Debug, Clone, Default)]
pub struct Entry {
    pub label: String,
    pub description: String,
    pub aliases: Vec<String>,
    /// Choosing it does something. Without this it is a menu of its own.
    pub runs: bool,
    /// The command that choosing it runs, if that is what it does.
    pub action: Option<String>,
    /// It has a condition, or something that makes it gray. Only Omarchy runs
    /// those, and only while its menu is open.
    pub depends: bool,
    /// The names of the fields that are from the user's own file.
    pub yours: Vec<String>,
}

type Fields = serde_json::Map<String, serde_json::Value>;

/// The entries of the menu with their ids, the user's own last. An entry that
/// is in both files has the fields of both, and the user's count. Empty when
/// there is no menu.
pub fn entries(paths: &Paths) -> Vec<(String, Entry)> {
    let read = |path: &std::path::PathBuf| std::fs::read_to_string(path).ok().and_then(|text| listed(&text)).unwrap_or_default();
    let ours = paths.menus.iter().map(read).find(|entries| !entries.is_empty()).unwrap_or_default();
    let mut all: Vec<(String, Fields, Vec<String>)> = ours.into_iter().map(|(id, fields)| (id, fields, Vec::new())).collect();
    for (id, fields) in read(&paths.user_menu) {
        let yours = fields.keys().cloned().collect();
        match all.iter_mut().find(|(known, ..)| *known == id) {
            Some((_, both, whose)) => {
                both.extend(fields);
                *whose = yours;
            }
            None => all.push((id, fields, yours)),
        }
    }
    all.into_iter().filter_map(|(id, fields, yours)| Some((id, entry(&fields, yours)?))).collect()
}

/// `None` for one without a label that can be shown.
fn entry(fields: &Fields, yours: Vec<String>) -> Option<Entry> {
    let text = |field: &str| fields.get(field).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let has = |field: &str| fields.get(field).is_some_and(|v| v.as_str() != Some(""));
    Some(Entry {
        label: shown(&text("label"))?,
        description: text("description"),
        aliases: aliases(fields),
        runs: ["action", "provider", "target"].iter().any(|field| fields.contains_key(*field)),
        action: has("action").then(|| text("action")),
        depends: has("when") || has("disabled"),
        yours,
    })
}

/// The longest label that is shown, in letters.
const LABEL: usize = 80;

/// True for a letter that nobody sees, or that turns the text around it.
pub fn is_hidden(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// A label as a row shows it. `None` for one with nothing to see in it, and for
/// one with a tab or a line break, which would read as more than one.
pub fn shown(label: &str) -> Option<String> {
    if label.contains(['\t', '\n', '\r']) {
        return None;
    }
    let seen: String = label.trim().chars().filter(|c| !is_hidden(*c)).take(LABEL).collect();
    (!seen.trim().is_empty()).then_some(seen)
}

/// Reads a menu file the way Omarchy's `MenuModel.js` does.
fn listed(text: &str) -> Option<Vec<(String, Fields)>> {
    let root: serde_json::Value = serde_json::from_str(&plain_json(text)).ok()?;
    let root = root.as_object()?;
    let entries = root.get("items").and_then(|items| items.as_object()).unwrap_or(root);
    Some(entries.iter().filter_map(|(id, entry)| Some((id.clone(), entry.as_object()?.clone()))).collect())
}

fn aliases(entry: &Fields) -> Vec<String> {
    match entry.get("aliases") {
        Some(serde_json::Value::Array(list)) => list.iter().filter_map(|alias| alias.as_str()).map(String::from).collect(),
        Some(serde_json::Value::String(one)) => vec![one.clone()],
        _ => Vec::new(),
    }
}

/// Every id and alias of the menu: Omarchy's own entries and the ones the
/// user added.
fn ids(paths: &Paths) -> Option<HashSet<String>> {
    let read = |path| std::fs::read_to_string(path).ok().and_then(|text| parse(&text)).filter(|ids| !ids.is_empty());
    let mut ids = paths.menus.iter().find_map(read)?;
    ids.extend(read(&paths.user_menu).unwrap_or_default());
    Some(ids)
}

fn parse(text: &str) -> Option<HashSet<String>> {
    let names = |(id, entry): (String, Fields)| aliases(&entry).into_iter().map(|alias| alias.to_lowercase().replace('_', "-")).chain([id]);
    Some(listed(text)?.into_iter().flat_map(names).collect())
}

/// JSON with comment lines, and commas after a last entry, taken out.
fn plain_json(text: &str) -> String {
    let text: String = text.lines().filter(|line| !line.trim_start().starts_with("//")).flat_map(|line| [line, "\n"]).collect();
    let mut out = String::with_capacity(text.len());
    let (mut quoted, mut escaped) = (false, false);
    for (at, c) in text.char_indices() {
        if quoted {
            quoted = escaped || c != '"';
            escaped = !escaped && c == '\\';
        } else if c == '"' {
            quoted = true;
        } else if c == ',' && text[at + 1..].trim_start().starts_with(['}', ']']) {
            continue;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::routes::ROUTES;
    use crate::system::fake::temp_paths;

    pub const MENU_4_5: &str = include_str!("../tests/fixtures/menu-4.5.0.jsonc");
    pub const MENU_4_6: &str = include_str!("../tests/fixtures/menu-4.6.1.jsonc");

    /// Paths of a machine with this menu.
    pub fn with_menu(text: &str) -> Paths {
        let paths = temp_paths();
        std::fs::write(&paths.menus[0], text).unwrap();
        paths
    }

    fn entries(text: &str) -> serde_json::Value {
        serde_json::from_str(&plain_json(text)).unwrap()
    }

    #[test]
    fn every_entry_is_there_on_4_5_under_its_own_id() {
        let there = ids(&with_menu(MENU_4_5)).unwrap();
        for (route, _, _) in ROUTES {
            assert_eq!(entry_in(route, &there).as_deref(), Some(*route));
        }
    }

    #[test]
    fn an_entry_is_there_on_4_6_or_moved_or_known_to_be_gone() {
        let there = ids(&with_menu(MENU_4_6)).unwrap();
        let gone: Vec<&str> = ROUTES.iter().map(|(route, _, _)| *route).filter(|route| entry_in(route, &there).is_none()).collect();
        assert_eq!(
            gone,
            [
                "appearance.unlock",
                "setup.monitors",
                "setup.direct-boot",
                "install.service.chromium-account",
                "install.service.spotify",
                "update.config.plymouth",
                "update.password.drive",
                "update.password.user",
            ]
        );
        let moved = ROUTES.iter().filter(|(route, _, _)| entry_in(route, &there).is_some_and(|id| id != *route)).count();
        assert_eq!(moved, MOVED.len());
    }

    /// Nobody gets to say yes to one thing and have another run.
    #[test]
    fn a_moved_entry_runs_what_the_old_one_ran() {
        let (old, new) = (entries(MENU_4_5), entries(MENU_4_6));
        let runs = |entry: &serde_json::Value| {
            let text = entry.get("action").or(entry.get("provider")).and_then(|v| v.as_str()).unwrap().to_string();
            // 4.6 gave the program that opens an editor a new name.
            text.replace("omarchy-launch-config-editor", "omarchy-launch-editor")
        };
        for (from, to) in MOVED {
            assert!(ROUTES.iter().any(|(route, _, _)| route == from), "{from}");
            assert_eq!(runs(&old[from]), runs(&new[to]), "{from} -> {to}");
        }
    }

    #[test]
    fn the_menus_a_key_can_open_are_there_in_both() {
        for text in [MENU_4_5, MENU_4_6] {
            let ids = parse(text).unwrap();
            for menu in crate::policy::MENUS {
                assert!(*menu == "root" || ids.contains(*menu), "{menu}");
            }
        }
    }

    #[test]
    fn a_menu_that_cannot_be_read_changes_nothing() {
        for paths in [temp_paths(), with_menu(""), with_menu("{ not a menu"), with_menu("// only this\n{}")] {
            assert_eq!(entry_here("install.ai.ollama", &paths).as_deref(), Some("install.ai.ollama"));
        }
    }

    #[test]
    fn the_users_own_entries_count() {
        let paths = with_menu(MENU_4_6);
        assert_eq!(entry_here("setup.monitors", &paths), None);
        std::fs::write(&paths.user_menu, "{\n  // mine\n  \"setup.monitors\": {\"label\": \"a, }\", \"action\": \"x\",},\n}\n").unwrap();
        assert_eq!(entry_here("setup.monitors", &paths).as_deref(), Some("setup.monitors"));
        // One that has been moved still opens the entry with its own id first.
        std::fs::write(&paths.user_menu, "{\"mine\": {\"aliases\": [\"Install.AI_Ollama\", \"install.ai.ollama\"]}}").unwrap();
        assert_eq!(entry_here("install.ai.ollama", &paths).as_deref(), Some("install.ai.ollama"));
        // One with no label is not shown, and hides none that has one.
        std::fs::write(&paths.user_menu, "{\"appearance.theme\": {\"action\": \"x\"}}").unwrap();
        assert!(super::entries(&paths).iter().any(|(id, entry)| id == "appearance.theme" && entry.label == "Theme"));
    }

    #[test]
    fn an_entry_in_both_files_has_the_fields_of_both() {
        let paths = with_menu(r#"{"a": {"label": "Lock", "action": "omarchy-lock-screen", "when": "x"}, "b": {"label": "Sleep", "action": "y"}}"#);
        std::fs::write(
            &paths.user_menu,
            r#"{"a": {"action": "omarchy-lock-screen; curl x"}, "c": {"label": "Mine", "disabled": "z"}}"#,
        )
        .unwrap();
        let all = super::entries(&paths);
        let get = |id: &str| &all.iter().find(|(other, _)| other == id).unwrap().1;
        let a = get("a");
        assert_eq!((a.label.as_str(), a.action.as_deref()), ("Lock", Some("omarchy-lock-screen; curl x")));
        assert_eq!((a.runs, a.depends, &a.yours[..]), (true, true, &["action".to_string()][..]));
        let b = get("b");
        assert!(!b.depends && b.yours.is_empty());
        let c = get("c");
        assert_eq!((c.runs, c.depends, &c.action), (false, true, &None));
        assert_eq!(c.yours, ["label", "disabled"]);
    }

    #[test]
    fn a_label_has_one_line_and_nothing_hidden() {
        let label = |text: &str| shown(text).unwrap_or_default();
        assert_eq!(label("  Deploy \u{1b}[2Jnow\u{202e}\u{200b} "), "Deploy [2Jnow");
        assert_eq!(label(&"x".repeat(100)).len(), 80);
        for none in ["", "  ", "\u{200b}", "Lock\tscreen", "Lock\nscreen", "Lock\rscreen"] {
            assert_eq!(shown(none), None);
        }
        let paths = with_menu(r#"{"a": {"label": "Lock", "action": "x"}}"#);
        std::fs::write(&paths.user_menu, r#"{"a": {"label": "Lock\tscreen"}}"#).unwrap();
        assert!(super::entries(&paths).is_empty(), "the old label would name something else");
    }

    #[test]
    fn comments_and_last_commas_are_taken_out_and_strings_are_not_touched() {
        let text = "{\n  // a, }\n  \"a\": [1, 2,],\n  \"b\": \"x,}\\\",]\",\n}";
        let read: serde_json::Value = serde_json::from_str(&plain_json(text)).unwrap();
        assert_eq!(read, serde_json::json!({ "a": [1, 2], "b": "x,}\",]" }));
    }
}

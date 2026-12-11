//! Requests that start with a slash.
//!
//! `/themes`, `/fonts` and `/settings` list what there is to choose from on
//! this machine, `/theme <name>` and `/font <name>` pick one, and `/help`
//! lists the commands. None of them reaches the model, so they answer with
//! no model on disk and say the same thing every time.
//!
//! A listing changes nothing and goes back as text. `/theme` and `/font`
//! come out as ordinary actions, and go through the same planner and the
//! same policy as a reply from the model. `/undo` is not here. It changes
//! the desktop, so `main` and the text box send it to `makase undo` as they
//! do "undo that".

use crate::action::Action;
use crate::fast;
use crate::grammar::Lists;
use crate::settings;

/// What a slash command comes to.
#[derive(Debug, PartialEq)]
pub enum Reply {
    /// Words for the box to show. Nothing is planned.
    Text(String),
    /// Actions for the planner, as the model would have written them.
    Actions(Vec<Action>),
}

const HELP: &str = "\
/themes  the installed themes
/theme <name>  switch to one of them
/fonts  the installed fonts
/font <name>  switch to one of them
/settings  the settings Makase can change
/undo  reverse the last change
Or say what you want changed in plain words.";

/// True for a request that `reply` answers.
pub fn is(request: &str) -> bool {
    request.trim_start().starts_with('/')
}

/// The answer to a slash command, or `None` for any other request.
/// `current_theme` reads the name Omarchy keeps of the theme in use. It is
/// only called for `/themes`.
pub fn reply(request: &str, lists: &Lists, current_theme: &dyn Fn() -> Option<String>) -> Option<Reply> {
    let rest = request.trim().strip_prefix('/')?;
    let mut words = rest.split_whitespace();
    let command = words.next().unwrap_or("help").to_ascii_lowercase();
    let name = words.collect::<Vec<_>>().join(" ");
    let text = match (command.as_str(), name.is_empty()) {
        ("help" | "?", _) => HELP.to_string(),
        ("themes", _) | ("theme", true) => themes(lists, current_theme().as_deref()),
        ("fonts", _) | ("font", true) => listing("Installed fonts", &lists.fonts, "/font <name> switches."),
        ("theme", false) => match pick(&name, &lists.themes).or_else(|| fast::theme_named(&name, lists)) {
            Some(theme) => return Some(set("theme", theme)),
            None => format!("No theme called {name} is installed. /themes lists the ones that are."),
        },
        ("font", false) => match pick(&name, &lists.fonts).or_else(|| fast::font_named(&name, lists)) {
            Some(font) => return Some(set("font", font)),
            None => format!("No font called {name} is installed. /fonts lists the ones that are."),
        },
        ("settings", _) => {
            let names: Vec<String> = settings::SETTINGS.iter().map(|setting| setting.name.to_string()).collect();
            listing("Settings Makase can change", &names, "Ask for one in plain words, such as \"make the pointer faster\".")
        }
        (other, _) => format!("There is no /{other} command. /help lists the ones there are."),
    };
    Some(Reply::Text(text))
}

fn set(what: &str, name: String) -> Reply {
    Reply::Actions(vec![Action::Cmd {
        argv: vec![what.into(), "set".into(), name],
    }])
}

/// The entry of `list` that `name` spells, whatever its case, and with
/// dashes where the entry has spaces: `tokyo-night` for `Tokyo Night`.
fn pick(name: &str, list: &[String]) -> Option<String> {
    let wanted = slug(name);
    list.iter().find(|entry| slug(entry) == wanted).cloned()
}

fn slug(name: &str) -> String {
    name.to_lowercase().split([' ', '-', '_']).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-")
}

fn listing(title: &str, entries: &[String], then: &str) -> String {
    if entries.is_empty() {
        return format!("{title}: none found.");
    }
    format!("{title} ({}): {}\n{then}", entries.len(), entries.join(", "))
}

/// Omarchy keeps the current theme by its folder name, such as
/// `tokyo-night`. The list has it as `Tokyo Night`, and that is the name shown.
fn themes(lists: &Lists, current: Option<&str>) -> String {
    let all = listing("Installed themes", &lists.themes, "/theme <name> switches.");
    match current.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => format!("Current theme: {}\n{all}", pick(name, &lists.themes).unwrap_or_else(|| name.to_string())),
        None => all,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists() -> Lists {
        Lists {
            themes: ["Catppuccin", "Kanagawa", "Nord", "Tokyo Night"].map(String::from).to_vec(),
            fonts: ["Hack Nerd Font", "JetBrainsMono Nerd Font"].map(String::from).to_vec(),
        }
    }

    fn ask(request: &str) -> Option<Reply> {
        reply(request, &lists(), &|| Some("tokyo-night\n".into()))
    }

    fn text(request: &str) -> String {
        match ask(request) {
            Some(Reply::Text(text)) => text,
            other => panic!("{request}: {other:?}"),
        }
    }

    fn sets(request: &str) -> Vec<String> {
        match ask(request) {
            Some(Reply::Actions(actions)) => match &actions[..] {
                [Action::Cmd { argv }] => argv.clone(),
                other => panic!("{request}: {other:?}"),
            },
            other => panic!("{request}: {other:?}"),
        }
    }

    #[test]
    fn only_a_leading_slash_makes_a_command() {
        for request in ["nord", "switch to nord", "what is 1/2?", "open ~/notes.txt"] {
            assert_eq!(ask(request), None, "{request}");
            assert!(!is(request), "{request}");
        }
        assert!(is("/themes"));
        assert!(is("  /help"));
    }

    #[test]
    fn help_names_every_command_and_a_bare_slash_is_help() {
        let help = text("/help");
        for command in ["/themes", "/theme <name>", "/fonts", "/font <name>", "/settings", "/undo"] {
            assert!(help.contains(command), "{command}");
        }
        assert_eq!(text("/"), help);
        assert_eq!(text("/?"), help);
        assert_eq!(text("/HELP me"), help);
    }

    #[test]
    fn themes_are_listed_with_the_one_in_use_by_its_listed_name() {
        assert_eq!(
            text("/themes"),
            "Current theme: Tokyo Night\nInstalled themes (4): Catppuccin, Kanagawa, Nord, Tokyo Night\n/theme <name> switches."
        );
        // `/theme` with no name asks for the same list.
        assert_eq!(text("/theme"), text("/themes"));
        // A name the list does not have is shown as Omarchy wrote it.
        let odd = reply("/themes", &lists(), &|| Some("my-own".into()));
        assert!(matches!(odd, Some(Reply::Text(text)) if text.starts_with("Current theme: my-own\n")));
        let none = reply("/themes", &lists(), &|| None);
        assert!(matches!(none, Some(Reply::Text(text)) if text.starts_with("Installed themes (4)")));
    }

    #[test]
    fn a_theme_is_set_by_its_name_its_folder_name_or_one_slip_away() {
        for request in ["/theme tokyo night", "/theme Tokyo Night", "/theme tokyo-night", "/THEME tokio night", "/theme tokyonight"] {
            assert_eq!(sets(request), ["theme", "set", "Tokyo Night"], "{request}");
        }
        assert_eq!(sets("/theme nord"), ["theme", "set", "Nord"]);
    }

    #[test]
    fn a_theme_that_is_not_installed_is_never_set() {
        for request in ["/theme dracula", "/theme tokyo light", "/theme nord and kanagawa", "/theme hack nerd font"] {
            assert!(text(request).starts_with("No theme called "), "{request}");
        }
    }

    #[test]
    fn fonts_are_listed_and_set_only_by_an_installed_name() {
        assert_eq!(text("/fonts"), "Installed fonts (2): Hack Nerd Font, JetBrainsMono Nerd Font\n/font <name> switches.");
        assert_eq!(text("/font"), text("/fonts"));
        assert_eq!(sets("/font hack nerd font"), ["font", "set", "Hack Nerd Font"]);
        assert_eq!(sets("/font jetbrainsmono-nerd-font"), ["font", "set", "JetBrainsMono Nerd Font"]);
        assert!(text("/font comic sans").starts_with("No font called comic sans"));
        assert!(text("/font nord").starts_with("No font called nord"));
    }

    #[test]
    fn settings_are_listed_by_the_names_a_plan_uses() {
        let settings = text("/settings");
        assert!(settings.starts_with(&format!("Settings Makase can change ({}): ", settings::SETTINGS.len())));
        assert!(settings.contains("Pointer speed"));
        assert!(!settings.contains("input.sensitivity"));
    }

    /// What `/theme` and `/font` come to is planned like a reply from the
    /// model: the same plan for the same action, through the same policy.
    #[test]
    fn a_pick_is_planned_like_the_models() {
        use crate::catalog::Catalog;
        use crate::plan::{build, Outcome};
        use crate::system::fake::{temp_paths, FakeSystem};
        let catalog = Catalog::from_json(include_str!("../tests/fixtures/commands-4.5.0.json")).unwrap();
        let paths = temp_paths();
        let plan = |actions: &[Action]| match build("abc", actions, &catalog, &FakeSystem::default(), &paths) {
            Ok(Outcome::Plan(plan)) => serde_json::to_value(&plan).unwrap(),
            other => panic!("expected a plan, got {other:?}"),
        };
        for (request, from_model) in [
            ("/theme tokyo-night", r#"["theme","set","Tokyo Night"]"#),
            ("/font hack nerd font", r#"["font","set","Hack Nerd Font"]"#),
        ] {
            let Some(Reply::Actions(picked)) = ask(request) else { panic!("{request}") };
            let from_model = crate::wire::parse(from_model).unwrap();
            assert_eq!(picked, from_model, "{request}");
            assert_eq!(plan(&picked), plan(&from_model), "{request}");
        }
    }

    #[test]
    fn empty_lists_say_so() {
        let empty = Lists { themes: vec![], fonts: vec![] };
        assert_eq!(reply("/fonts", &empty, &|| None), Some(Reply::Text("Installed fonts: none found.".into())));
        assert_eq!(reply("/themes", &empty, &|| None), Some(Reply::Text("Installed themes: none found.".into())));
    }

    #[test]
    fn an_unknown_command_points_at_help_and_plans_nothing() {
        assert_eq!(text("/colors"), "There is no /colors command. /help lists the ones there are.");
        assert_eq!(text("/Reset everything"), "There is no /reset command. /help lists the ones there are.");
    }
}

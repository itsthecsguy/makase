//! Requests that start with a slash.
//!
//! `/themes`, `/fonts` and `/settings` list what there is to choose from on
//! this machine, `/theme <name>` and `/font <name>` pick one, and `/help`
//! lists the commands. None of them reaches the model, so they answer with
//! no model on disk and say the same thing every time.
//!
//! `/colors`, `/color <name> <color>` and `/reset` show and change the colors
//! of the theme in use. They exist only on an Omarchy with a command for
//! that, which is Omarchy A. Anywhere else they are unknown commands.
//!
//! A listing changes nothing and goes back as text. `/theme`, `/font` and
//! `/color` come out as ordinary actions, and go through the same planner
//! and the same policy as a reply from the model. `/undo` is not here. It changes
//! the desktop, so `main` and the text box send it to `makase undo` as they
//! do "undo that".
//!
//! `/misses` shows the list of failed requests. `/misses on`, `off` and `clear`
//! change it, and they are answered while they are still being typed. So here
//! they only say what they would do. The text box runs `makase misses on` once
//! Enter is pressed.

use crate::action::Action;
use crate::fast;
use crate::grammar::Lists;
use crate::misses;
use crate::settings;
use crate::system::Paths;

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
/misses  the requests that came to nothing, if you keep a list of them
Or say what you want changed in plain words.";

/// The lines `/help` gains where theme colors can be changed.
const COLOR_HELP: &str = "\
/colors  the colors of the theme in use
/color <name> <color>  change one of them
/reset  put the theme's own colors back
";

/// True for a request that `reply` answers.
pub fn is(request: &str) -> bool {
    request.trim_start().starts_with('/')
}

/// The answer to a slash command, or `None` for any other request.
/// `current_theme` reads the name Omarchy keeps of the theme in use. It is
/// only called for `/themes`. `colors` is there on a machine that can change
/// theme colors, and returns what `/colors` shows.
pub fn reply(request: &str, lists: &Lists, current_theme: &dyn Fn() -> Option<String>, colors: Option<&dyn Fn() -> String>) -> Option<Reply> {
    let rest = request.trim().strip_prefix('/')?;
    let mut words = rest.split_whitespace();
    let command = words.next().unwrap_or("help").to_ascii_lowercase();
    let name = words.collect::<Vec<_>>().join(" ");
    let text = match (command.as_str(), name.is_empty()) {
        ("help" | "?", _) if colors.is_some() => HELP.replace("/settings", &format!("{COLOR_HELP}/settings")),
        ("help" | "?", _) => HELP.to_string(),
        ("colors", _) | ("color" | "colour", true) if colors.is_some() => colors.map(|show| show()).unwrap_or_default(),
        ("reset", true) if colors.is_some() => return Some(color("accent", "reset")),
        ("color" | "colour", false) if colors.is_some() => return Some(color_named(&name)),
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
        ("misses", _) => misses(&name, Paths::from_env().ok().as_ref()),
        (other, _) => format!("There is no /{other} command. /help lists the ones there are."),
    };
    Some(Reply::Text(text))
}

/// How many of the failed requests the box has room for.
const MISSES: usize = 5;

/// What `/misses` says with the words behind it. Nothing changes here.
pub fn misses(words: &str, paths: Option<&Paths>) -> String {
    match words.to_ascii_lowercase().as_str() {
        "on" => "Keeps a list of the requests that come to nothing. It stays on this computer and is never sent anywhere. The command is: makase misses on".into(),
        "off" => "Stops the list of failed requests. What is in it stays. The command is: makase misses off".into(),
        "clear" => "Deletes what is in the list of failed requests. The command is: makase misses clear".into(),
        "" | "show" => match paths {
            Some(paths) => format!("{}\n/misses on, /misses off and /misses clear change it.", misses::shown(MISSES, paths)),
            None => "There is no home folder to keep a list in.".into(),
        },
        other => format!("There is no /misses {other}. It takes on, off, show or clear."),
    }
}

fn color(key: &str, to: &str) -> Reply {
    Reply::Actions(vec![Action::Set {
        key: format!("theme.color.{key}"),
        to: to.into(),
    }])
}

/// `/color accent purple`, `/color bg #0d1117` or `/color reset`.
fn color_named(words: &str) -> Reply {
    let words: Vec<&str> = words.split_whitespace().collect();
    let is_reset = |word: &str| matches!(word.to_ascii_lowercase().as_str(), "reset" | "default");
    let text = match words[..] {
        [word] if is_reset(word) => return color("accent", "reset"),
        [name, value] => {
            // A reset is of the whole theme, whichever color it is asked of.
            let to = if is_reset(value) { Some("reset".into()) } else { settings::resolve_color(value) };
            match (settings::theme_color_named(name), to) {
                (None, _) => format!("There is no theme color called {name}. /colors lists the ones there are."),
                (Some(setting), Some(to)) => return Reply::Actions(vec![Action::Set { key: setting.key.into(), to }]),
                (Some(_), None) => format!("Makase does not know the color {value}. Give a name such as purple, or a value such as #9933ff."),
            }
        }
        _ => "Give a theme color and what to make it, such as /color accent purple. /colors lists the theme colors.".to_string(),
    };
    Reply::Text(text)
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
    use crate::system::fake::temp_paths;

    fn lists() -> Lists {
        Lists {
            themes: ["Catppuccin", "Kanagawa", "Nord", "Tokyo Night"].map(String::from).to_vec(),
            fonts: ["Hack Nerd Font", "JetBrainsMono Nerd Font"].map(String::from).to_vec(),
        }
    }

    fn ask(request: &str) -> Option<Reply> {
        reply(request, &lists(), &|| Some("tokyo-night\n".into()), None)
    }

    /// The same on a machine that can change theme colors.
    fn ask_with_colors(request: &str) -> Option<Reply> {
        reply(request, &lists(), &|| Some("tokyo-night\n".into()), Some(&|| "the colors".to_string()))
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
        for command in ["/themes", "/theme <name>", "/fonts", "/font <name>", "/settings", "/undo", "/misses"] {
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
        let odd = reply("/themes", &lists(), &|| Some("my-own".into()), None);
        assert!(matches!(odd, Some(Reply::Text(text)) if text.starts_with("Current theme: my-own\n")));
        let none = reply("/themes", &lists(), &|| None, None);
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

    #[test]
    fn theme_color_commands_exist_only_where_colors_can_be_changed() {
        for request in ["/colors", "/color", "/color accent purple", "/colour bg red", "/reset"] {
            assert!(text(request).starts_with("There is no /"), "{request}");
        }
        assert!(!text("/help").contains("color"));

        let Some(Reply::Text(help)) = ask_with_colors("/help") else { panic!("help is text") };
        for line in ["/colors  ", "/color <name> <color>  ", "/reset  ", "/settings  ", "/undo  "] {
            assert!(help.lines().any(|l| l.starts_with(line)), "{line}: {help}");
        }
        assert_eq!(help.lines().count(), text("/help").lines().count() + 3);

        let set = |key: &str, to: &str| {
            Some(Reply::Actions(vec![Action::Set {
                key: format!("theme.color.{key}"),
                to: to.into(),
            }]))
        };
        for request in ["/colors", "/color", "/colour"] {
            assert_eq!(ask_with_colors(request), Some(Reply::Text("the colors".into())), "{request}");
        }
        assert_eq!(ask_with_colors("/color accent purple"), set("accent", "#9933ff"));
        assert_eq!(ask_with_colors("/color BG #0D1117"), set("background", "#0d1117"));
        assert_eq!(ask_with_colors("/colour text crimson"), set("foreground", "#dc143c"));
        for request in ["/reset", "/color reset", "/color default"] {
            assert_eq!(ask_with_colors(request), set("accent", "reset"), "{request}");
        }
        assert_eq!(ask_with_colors("/color muted reset"), set("muted", "reset"));
        for request in ["/color wat red", "/color accent reddish", "/color accent", "/color accent red blue", "/color accent #12345"] {
            assert!(matches!(ask_with_colors(request), Some(Reply::Text(_))), "{request}");
        }
        // The commands that were there before answer as they did.
        assert_eq!(ask_with_colors("/themes"), ask("/themes"));
        assert_eq!(ask_with_colors("/theme nord"), ask("/theme nord"));
    }

    #[test]
    fn misses_only_says_what_it_would_do() {
        let paths = temp_paths();
        let said = |words: &str| misses(words, Some(&paths));
        for word in ["on", "off", "clear"] {
            assert!(said(word).ends_with(&format!("The command is: makase misses {word}")), "{word}");
            assert_eq!((said(&word.to_uppercase()), text(&format!("/misses {word}"))), (said(word), said(word)));
        }
        assert_eq!(said("show"), said(""));
        assert!(said("").starts_with("The list of failed requests is off. There is nothing in it.\n/misses on"));
        assert_eq!(said("now"), "There is no /misses now. It takes on, off, show or clear.");
        assert_eq!(std::fs::read_dir(&paths.state_dir).unwrap().count(), 0);
        crate::misses::run(&["on".to_string()], &paths).unwrap();
        for n in 0..9 {
            crate::misses::note(&format!("request {n}"), crate::misses::Why::Refused, &[], &paths);
        }
        assert!(said("").contains("is on. It holds 9 requests.\nThe last 5"));
        assert!(said("").contains("request 4") && !said("").contains("request 3"));
    }

    #[test]
    fn empty_lists_say_so() {
        let empty = Lists { themes: vec![], fonts: vec![] };
        assert_eq!(reply("/fonts", &empty, &|| None, None), Some(Reply::Text("Installed fonts: none found.".into())));
        assert_eq!(reply("/themes", &empty, &|| None, None), Some(Reply::Text("Installed themes: none found.".into())));
    }

    #[test]
    fn an_unknown_command_points_at_help_and_plans_nothing() {
        assert_eq!(text("/colors"), "There is no /colors command. /help lists the ones there are.");
        assert_eq!(text("/Reset everything"), "There is no /reset command. /help lists the ones there are.");
    }
}

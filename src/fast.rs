//! Requests that need no model.
//!
//! "nord", "switch to tokyo night" and "set the font to Hack Nerd Font" each
//! name one installed theme or font and ask for nothing else. Looking the
//! name up in the lists takes microseconds, and the answer cannot be wrong
//! the way a model's can. Anything less plain goes to the model: a second
//! change in the same request, a key to bind, something to install or remove,
//! a name that is not installed. Missing a request here costs a few
//! milliseconds. Catching one that meant something else would be a wrong
//! plan, so the rules lean towards missing.
//!
//! What comes out is an ordinary action. It goes through the same planner
//! and the same policy as a reply from the model.

use crate::action::Action;
use crate::grammar::Lists;

/// A request with any of these in it asks for more than one theme or font
/// by name, or for something else entirely.
const NOT_PLAIN: &[&str] = &[" and ", " then ", ",", ";", "bind", "unbind", "install", "remove", "delete", "wallpaper", "background"];

/// Words in front of a theme's name that change nothing about the request.
const THEME_LEADS: &[&str] = &[
    "please ",
    "can you use ",
    "could you use ",
    "can you please use ",
    "could you please use ",
    "i want to use ",
    "i'd like to use ",
    "set the theme to ",
    "set theme to ",
    "change the theme to ",
    "change theme to ",
    "switch the theme to ",
    "switch theme to ",
    "switch to ",
    "change to ",
    "theme to ",
    "theme ",
    "use ",
    "the ",
];

/// The same for a font. Each of these has the word `font` in it, or follows
/// one that has, so a font is only ever set when the request says font.
const FONT_LEADS: &[&str] = &[
    "please ",
    "can you use ",
    "could you use ",
    "can you please use ",
    "could you please use ",
    "i want to use ",
    "i'd like to use ",
    "set the font to ",
    "set font to ",
    "change the font to ",
    "change font to ",
    "switch the font to ",
    "switch font to ",
    "font to ",
    "font ",
    "use ",
    "the ",
];

/// A theme name this short is not matched with a typing slip in it.
const SLIP_FROM: usize = 6;

/// `MAKASE_FAST=off` sends every request to the model, to measure the model alone.
pub fn enabled() -> bool {
    std::env::var("MAKASE_FAST").map_or(true, |value| value != "off")
}

/// `fast_path` for one machine. `has` says whether this Omarchy has a
/// command, given its leading words. A command
/// the machine lacks is left to the model, and the planner refuses it.
pub fn for_machine(request: &str, lists: &Lists, has: &dyn Fn(&[&str]) -> bool) -> Option<Vec<Action>> {
    if !enabled() {
        return None;
    }
    let actions = fast_path(request, lists)?;
    let there = actions
        .iter()
        .all(|action| matches!(action, Action::Cmd { argv } if argv.len() == 3 && has(&[argv[0].as_str(), argv[1].as_str()])));
    there.then_some(actions)
}

/// The actions for a request that names one installed theme or font and
/// nothing else, or `None` when the model should read it.
pub fn fast_path(request: &str, lists: &Lists) -> Option<Vec<Action>> {
    let text = plain(request)?;
    if text.is_empty() || NOT_PLAIN.iter().any(|word| text.contains(word)) {
        return None;
    }
    let has = |word: &str| text.split(' ').any(|w| w == word || w.strip_suffix('s') == Some(word));
    if has("font") {
        if has("theme") {
            return None;
        }
        let name = named(&text, FONT_LEADS, " font", &lists.fonts, &[], false)?;
        return Some(vec![Action::Cmd {
            argv: vec!["font".into(), "set".into(), name],
        }]);
    }
    // A request that says theme means a theme. One that only gives a name
    // may mean the font of that name, so then the fonts are looked at too.
    let fonts: &[String] = if has("theme") { &[] } else { &lists.fonts };
    let name = named(&text, THEME_LEADS, " theme", &lists.themes, fonts, true)?;
    Some(vec![Action::Cmd {
        argv: vec!["theme".into(), "set".into(), name],
    }])
}

/// The installed theme that `name` spells, with one typing slip forgiven.
/// For a caller that already knows a theme is meant, such as `/theme`.
pub fn theme_named(name: &str, lists: &Lists) -> Option<String> {
    named(&plain(name)?, &[], " theme", &lists.themes, &[], true)
}

/// The installed font that `name` spells.
pub fn font_named(name: &str, lists: &Lists) -> Option<String> {
    named(&plain(name)?, &[], " font", &lists.fonts, &[], false)
}

/// Lower case, single spaces, and no full stop at the end. `None` for a
/// question: "tokyo night?" asks something, and what it asks is not known here.
fn plain(request: &str) -> Option<String> {
    if request.contains('?') {
        return None;
    }
    let lower = request.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    Some(words.join(" ").trim_end_matches(['.', '!']).trim().to_string())
}

/// The entry of `list` that `text` names once the filler words are gone.
///
/// The text is tried as it stands first, then with each leading filler taken
/// off in turn, so a theme called `The Grid` is found before `Grid` is. Each
/// is tried with and without the trailing word, because `JetBrainsMono Nerd
/// Font` ends in one.
///
/// `others` is the list the request might mean instead. Words that name an
/// entry there too settle nothing, and the model reads the request.
///
/// With `slips`, a name one typing slip away counts when it is the only
/// entry of either list that close.
fn named(text: &str, leads: &[&str], tail: &str, list: &[String], others: &[String], slips: bool) -> Option<String> {
    let mut readings = vec![text];
    let mut rest = text;
    while let Some(shorter) = leads.iter().find_map(|lead| rest.strip_prefix(lead)) {
        rest = shorter;
        readings.push(rest);
    }
    let mut tries: Vec<&str> = Vec::new();
    for reading in readings {
        let reading = reading.strip_suffix(" please").unwrap_or(reading);
        for candidate in [Some(reading), reading.strip_suffix(tail)].into_iter().flatten() {
            if !candidate.is_empty() && !tries.contains(&candidate) {
                tries.push(candidate);
            }
        }
    }
    let is = |name: &String, candidate: &str| name.to_lowercase() == candidate;
    if tries.iter().any(|candidate| others.iter().any(|other| is(other, candidate))) {
        return None;
    }
    for candidate in &tries {
        if let Some(name) = list.iter().find(|name| is(name, candidate)) {
            return Some(name.clone());
        }
    }
    if !slips {
        return None;
    }
    for candidate in &tries {
        let close: Vec<&String> = list.iter().chain(others).filter(|name| one_slip(&name.to_lowercase(), candidate)).collect();
        match close[..] {
            [] => continue,
            [name] if name.chars().count() >= SLIP_FROM && list.contains(name) => return Some(name.clone()),
            _ => return None,
        }
    }
    None
}

/// True when `a` becomes `b` by one typing slip that keeps the word what it
/// is: two neighbours swapped (`nihgt`), a space missing or extra
/// (`tokyonight`), a letter typed twice or a double typed once (`kanagawaa`,
/// `catpuccin`), or an `i` for a `y` (`tokio`).
///
/// Any other wrong, missing or extra letter is left to the model, because
/// that is also how one real word becomes another. `tokyo light` is one
/// letter from `Tokyo Night` and asks for something else, and so do `rose
/// pink` beside `Rose Pine` and `lost horizon` beside `Last Horizon`.
fn one_slip(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (short, long) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    if long.len() - short.len() > 1 || a == b {
        return false;
    }
    let same = short.iter().zip(long.iter()).take_while(|(x, y)| x == y).count();
    if short.len() == long.len() {
        let swapped = same + 1 < short.len() && short[same] == long[same + 1] && short[same + 1] == long[same] && short[same + 2..] == long[same + 2..];
        let i_for_y = matches!((short[same], long[same]), ('i', 'y') | ('y', 'i')) && short[same + 1..] == long[same + 1..];
        return swapped || i_for_y;
    }
    // `long` has one more. It is a space, or the letter before it again.
    let extra = long[same];
    let again = same > 0 && long[same - 1] == extra;
    (extra == ' ' || again) && short[same..] == long[same + 1..]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists() -> Lists {
        Lists {
            themes: [
                "Catppuccin",
                "Catppuccin Latte",
                "Everforest",
                "Gruvbox",
                "Kanagawa",
                "Matte Black",
                "Nord",
                "Rose Pine",
                "Tokyo Night",
                "White",
            ]
            .map(String::from)
            .to_vec(),
            fonts: ["Adwaita Mono", "Hack Nerd Font", "JetBrainsMono Nerd Font", "Victor Mono"].map(String::from).to_vec(),
        }
    }

    fn theme(request: &str) -> Option<String> {
        match fast_path(request, &lists())?.as_slice() {
            [Action::Cmd { argv }] if argv[..2] == ["theme", "set"] && argv.len() == 3 => Some(argv[2].clone()),
            other => panic!("{request}: {other:?}"),
        }
    }

    fn font(request: &str) -> Option<String> {
        match fast_path(request, &lists())?.as_slice() {
            [Action::Cmd { argv }] if argv[..2] == ["font", "set"] && argv.len() == 3 => Some(argv[2].clone()),
            other => panic!("{request}: {other:?}"),
        }
    }

    #[test]
    fn a_theme_by_its_name_needs_no_model() {
        for request in [
            "nord",
            "Nord",
            "NORD.",
            "  nord  ",
            "switch to nord",
            "use nord",
            "use the nord theme",
            "nord theme",
            "set theme to nord",
            "Set the theme to Nord!",
            "change theme to nord",
            "please switch to nord",
            "theme nord",
            "switch to nord please",
        ] {
            assert_eq!(theme(request).as_deref(), Some("Nord"), "{request}");
        }
        assert_eq!(theme("tokyo night").as_deref(), Some("Tokyo Night"));
        assert_eq!(theme("switch   to  Tokyo   Night").as_deref(), Some("Tokyo Night"));
        assert_eq!(theme("catppuccin latte").as_deref(), Some("Catppuccin Latte"));
        assert_eq!(theme("catppuccin").as_deref(), Some("Catppuccin"));
        // The name comes back as Omarchy lists it, whatever case it was typed in.
        assert_eq!(theme("use MATTE BLACK").as_deref(), Some("Matte Black"));
    }

    #[test]
    fn one_typing_slip_in_a_long_theme_name_is_forgiven() {
        assert_eq!(theme("tokio night theme").as_deref(), Some("Tokyo Night"));
        assert_eq!(theme("set the theme to tokio night").as_deref(), Some("Tokyo Night"));
        assert_eq!(theme("tokyo nihgt").as_deref(), Some("Tokyo Night"));
        assert_eq!(theme("tokyonight").as_deref(), Some("Tokyo Night"));
        assert_eq!(theme("tokyo  nig ht").as_deref(), Some("Tokyo Night"));
        assert_eq!(theme("to kyo nig ht"), None);
        assert_eq!(theme("use kanagawaa").as_deref(), Some("Kanagawa"));
        assert_eq!(theme("catpuccin").as_deref(), Some("Catppuccin"));
        assert_eq!(theme("catppuccin late").as_deref(), Some("Catppuccin Latte"));
        assert_eq!(theme("evreforest theme").as_deref(), Some("Everforest"));
        // Two slips are a different word.
        assert_eq!(theme("tokio nite"), None);
        assert_eq!(theme("tokio nihgt"), None);
        assert_eq!(theme("tokio"), None);
        // A short name must be typed right: `nrod` is not `Nord`, `whitee` is not `White`.
        for request in ["word", "nort", "nrod", "nordd", "whit", "whitee", "wihte", "switch to cord"] {
            assert_eq!(fast_path(request, &lists()), None, "{request}");
        }
    }

    /// A wrong, missing or extra letter can be another word that means
    /// another thing. These all sit one letter from an installed theme.
    #[test]
    fn a_letter_that_makes_another_word_goes_to_the_model() {
        let stock = Lists {
            themes: [
                "Catppuccin Latte",
                "Flexoki Light",
                "Jade Horse",
                "Last Horizon",
                "Matte Black",
                "Rose Pine",
                "Tokyo Night",
                "Gruvbox",
            ]
            .map(String::from)
            .to_vec(),
            fonts: vec![],
        };
        for request in [
            "tokyo light",
            "flexoki night",
            "catppuccin matte",
            "latte black",
            "rose pink",
            "rose wine",
            "rose pin",
            "lost horizon",
            "jade house",
            "switch to tokyo fight",
            "gruvbx",
            "gruvbox2",
            "catppuccin lattes",
            "!gruvbox",
            "-gruvbox",
            "~gruvbox",
        ] {
            assert_eq!(fast_path(request, &stock), None, "{request}");
        }
        assert!(fast_path("tokio night", &stock).is_some());
    }

    #[test]
    fn a_question_goes_to_the_model() {
        for request in ["tokyo night?", "nord?", "use the nord theme?", "hack nerd font?", "is it tokyo night?", "nord ?", "?"] {
            assert_eq!(fast_path(request, &lists()), None, "{request}");
        }
        assert!(fast_path("tokyo night!", &lists()).is_some());
    }

    #[test]
    fn a_name_that_is_a_theme_and_a_font_needs_the_word() {
        let lists = Lists {
            themes: ["Hack", "Victor Moon", "Nord"].map(String::from).to_vec(),
            fonts: ["Hack", "Victor Mono", "Nordic Sans"].map(String::from).to_vec(),
        };
        let set = |what: &str, name: &str| {
            Some(vec![Action::Cmd {
                argv: vec![what.into(), "set".into(), name.into()],
            }])
        };
        for request in ["hack", "switch to hack", "use hack", "use the hack"] {
            assert_eq!(fast_path(request, &lists), None, "{request}");
        }
        assert_eq!(fast_path("hack theme", &lists), set("theme", "Hack"));
        assert_eq!(fast_path("use the hack theme", &lists), set("theme", "Hack"));
        assert_eq!(fast_path("hack font", &lists), set("font", "Hack"));
        assert_eq!(fast_path("set the font to hack", &lists), set("font", "Hack"));
        // A font's exact name is never read as a slip of a theme's.
        assert_eq!(fast_path("victor mono", &lists), None);
        assert_eq!(fast_path("switch to victor mono", &lists), None);
        assert_eq!(fast_path("victor moon", &lists), set("theme", "Victor Moon"));
        assert_eq!(fast_path("nord", &lists), set("theme", "Nord"));
    }

    #[test]
    fn the_whole_text_is_tried_before_its_filler_is_taken_off() {
        let lists = Lists {
            themes: ["The Grid", "Grid", "Use Case", "Theme Park", "Park", "Focus"].map(String::from).to_vec(),
            fonts: vec![],
        };
        let theme = |request: &str| match fast_path(request, &lists).as_deref() {
            Some([Action::Cmd { argv }]) => Some(argv[2].clone()),
            _ => None,
        };
        assert_eq!(theme("the grid").as_deref(), Some("The Grid"));
        assert_eq!(theme("grid").as_deref(), Some("Grid"));
        assert_eq!(theme("switch to the grid").as_deref(), Some("The Grid"));
        for request in [
            "use the grid",
            "please use the grid",
            "could you use the grid",
            "can you please use the grid theme",
            "i'd like to use the grid",
            "i want to use the grid",
            "use the grid theme",
            "set theme to the grid",
            "use the the grid theme",
        ] {
            assert_eq!(theme(request).as_deref(), Some("The Grid"), "{request}");
        }
        assert_eq!(theme("use grid").as_deref(), Some("Grid"));
        // Without "use" these say what the user wants to do.
        for request in ["i want to focus", "i'd like to focus", "can you focus", "could you please focus"] {
            assert_eq!(theme(request), None, "{request}");
        }
        assert_eq!(theme("focus").as_deref(), Some("Focus"));
        assert_eq!(theme("use the park theme").as_deref(), Some("Park"));
        let fonts = Lists {
            themes: vec![],
            fonts: ["The Mono", "Mono", "Hack"].map(String::from).to_vec(),
        };
        let font = |name: &str| {
            Some(vec![Action::Cmd {
                argv: vec!["font".into(), "set".into(), name.into()],
            }])
        };
        assert_eq!(fast_path("use the mono font", &fonts), font("The Mono"));
        assert_eq!(fast_path("use mono font", &fonts), font("Mono"));
        assert_eq!(fast_path("use the hack font", &fonts), font("Hack"));
        assert_eq!(theme("use case").as_deref(), Some("Use Case"));
        assert_eq!(theme("theme park").as_deref(), Some("Theme Park"));
        assert_eq!(theme("park theme").as_deref(), Some("Park"));
    }

    #[test]
    fn a_slip_that_fits_two_names_goes_to_the_model() {
        let lists = Lists {
            themes: ["Solarized", "Kyoto Sky", "Kioto Ski", "Nord", "Nordic", "Moody", "Mooodi", "Sky Line"]
                .map(String::from)
                .to_vec(),
            fonts: ["Skyline"].map(String::from).to_vec(),
        };
        assert_eq!(fast_path("solariezd", &lists).map(|a| a.len()), Some(1));
        // An exact name wins over a slip of another.
        assert_eq!(fast_path("kioto ski", &lists).map(|a| a.len()), Some(1));
        // One letter from each of two.
        assert_eq!(fast_path("kioto sky", &lists), None);
        assert_eq!(fast_path("kyoto ski", &lists), None);
        // A short name counts as a second one, though it is never the answer.
        assert_eq!(fast_path("nordiic", &lists).map(|a| a.len()), Some(1));
        assert_eq!(fast_path("noordic", &lists).map(|a| a.len()), Some(1));
        assert_eq!(fast_path("mooody", &lists), None);
        assert_eq!(fast_path("nordd", &lists), None);
        // The other name may be a font.
        assert_eq!(fast_path("skyline", &lists), None);
        assert_eq!(fast_path("sky line", &lists).map(|a| a.len()), Some(1));
        assert_eq!(
            fast_path("solarized", &lists),
            Some(vec![Action::Cmd {
                argv: vec!["theme".into(), "set".into(), "Solarized".into()]
            }])
        );
    }

    #[test]
    fn a_font_is_set_only_when_the_request_says_font() {
        for request in [
            "font to adwaita mono",
            "set the font to Adwaita Mono",
            "set font to adwaita mono",
            "change the font to adwaita mono.",
            "use the adwaita mono font",
            "adwaita mono font",
            "font adwaita mono",
        ] {
            assert_eq!(font(request).as_deref(), Some("Adwaita Mono"), "{request}");
        }
        // A name that ends in the word font is found with and without it.
        assert_eq!(font("set the font to hack nerd font").as_deref(), Some("Hack Nerd Font"));
        assert_eq!(font("use hack nerd font").as_deref(), Some("Hack Nerd Font"));
        assert_eq!(font("use the JetBrainsMono Nerd Font font").as_deref(), Some("JetBrainsMono Nerd Font"));
        // Without the word, a font's name alone is left to the model.
        assert_eq!(fast_path("adwaita mono", &lists()), None);
        assert_eq!(fast_path("switch to victor mono", &lists()), None);
        // No slips for fonts, and no part names.
        for request in [
            "set the font to adwaita mon",
            "font to jetbrains mono",
            "font to hack",
            "use a bigger font",
            "font size 12",
            "make the font bigger",
            "what fonts are there",
            "fonts",
        ] {
            assert_eq!(fast_path(request, &lists()), None, "{request}");
        }
    }

    #[test]
    fn anything_less_plain_goes_to_the_model() {
        for request in [
            "",
            "   ",
            "use the dracula theme",
            "dracula",
            "switch to nord and hide bar",
            "nord, then move the bar to the bottom",
            "nord; bar bottom",
            "nord then tokyo night",
            "bind super n to nord",
            "unbind nord",
            "install nord",
            "install the nord theme",
            "remove the nord theme",
            "delete nord",
            "nord wallpaper",
            "nord background",
            "next theme",
            "theme",
            "the theme",
            "dark theme",
            "light",
            "make it nord",
            "i like nord",
            "nord or gruvbox",
            "is nord installed",
            "what themes are there",
            "nord font",
            "set the font to nord",
            "nord theme and hack nerd font",
            "set the theme font to nord",
            "themes",
            "super shift n opens nord",
            "undo",
            "move the bar to the bottom",
            "turn on night light",
            "white balance",
            "rose",
            "pine",
        ] {
            assert_eq!(fast_path(request, &lists()), None, "{request}");
        }
        // With no lists there is nothing to match.
        assert_eq!(fast_path("nord", &Lists::default()), None);
    }

    #[test]
    fn a_command_this_omarchy_lacks_goes_to_the_model() {
        let all = |_: &[&str]| true;
        let no_fonts = |prefix: &[&str]| prefix != ["font", "set"];
        assert!(for_machine("nord", &lists(), &all).is_some());
        assert!(for_machine("font to adwaita mono", &lists(), &all).is_some());
        assert!(for_machine("nord", &lists(), &no_fonts).is_some());
        assert_eq!(for_machine("font to adwaita mono", &lists(), &no_fonts), None);
        assert_eq!(for_machine("nord", &lists(), &|_| false), None);
        assert_eq!(for_machine("move the bar to the bottom", &lists(), &all), None);
    }

    /// What comes out is planned like a reply from the model: the same plan
    /// for the same words, through the same policy.
    #[test]
    fn a_fast_answer_is_planned_like_the_models() {
        use crate::catalog::Catalog;
        use crate::plan::{build, Outcome};
        use crate::system::fake::{temp_paths, FakeSystem};
        let catalog = Catalog::from_json(include_str!("../tests/fixtures/commands-4.5.0.json")).unwrap();
        let paths = temp_paths();
        let plan = |actions: &[Action]| match build("abc", actions, &catalog, &FakeSystem::default(), &paths) {
            Ok(Outcome::Plan(plan)) => serde_json::to_value(&plan).unwrap(),
            other => panic!("expected a plan, got {other:?}"),
        };
        let has = |prefix: &[&str]| catalog.supports(prefix);
        for (request, reply) in [
            ("switch to tokyo night", r#"["theme","set","Tokyo Night"]"#),
            ("tokio night theme", r#"["theme","set","Tokyo Night"]"#),
            ("set the font to hack nerd font", r#"["font","set","Hack Nerd Font"]"#),
        ] {
            let fast = for_machine(request, &lists(), &has).unwrap();
            let from_model = crate::wire::parse(reply).unwrap();
            assert_eq!(fast, from_model, "{request}");
            assert_eq!(plan(&fast), plan(&from_model), "{request}");
        }
        assert!(plan(&for_machine("nord", &lists(), &has).unwrap())["detail"].as_str().unwrap().contains("theme set"));
    }

    #[test]
    fn a_slip_keeps_the_letters_of_the_word() {
        for (a, b) in [
            ("tokyo", "tokio"),
            ("night", "nihgt"),
            ("tokyo night", "tokyonight"),
            ("tokyo night", "tokyo  night"),
            ("kanagawa", "kanagawaa"),
            ("catppuccin", "catpuccin"),
            ("latte", "late"),
            ("ab", "ba"),
            ("i", "y"),
            ("a", "aa"),
        ] {
            assert!(one_slip(a, b) && one_slip(b, a), "{a} {b}");
        }
        for (a, b) in [
            ("night", "night"),
            ("", ""),
            ("night", "light"),
            ("night", "nigh"),
            ("night", "nights"),
            ("night", "knight"),
            ("night", "nite"),
            ("pine", "pink"),
            ("horse", "house"),
            ("abc", "cab"),
            ("abcd", "badc"),
            ("night", "nightly"),
            ("ab", "cd"),
            ("a", "b"),
            ("", "a"),
            ("tokyo", "tokii"),
            ("yiyi", "iyiy"),
        ] {
            assert!(!one_slip(a, b) && !one_slip(b, a), "{a} {b}");
        }
    }
}

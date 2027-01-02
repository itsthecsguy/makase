//! The allowlist. A command runs only if a rule here matches it, with
//! arguments the rule accepts. Everything else is refused.
//!
//! The risk tier and the undo method come from this table and never from the
//! model, so no prompt can talk its way into a riskier action.

use crate::routes::ROUTES;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    /// Cosmetic and reversible.
    Apply,
    /// Changes behavior the user relies on. Always needs an explicit yes.
    Confirm,
}

pub enum Arg {
    OneOf(&'static [&'static str]),
    Int {
        min: i64,
        max: i64,
    },
    /// A number in range, or one fixed word such as `reset`.
    IntOr {
        min: i64,
        max: i64,
        word: &'static str,
    },
    /// `1%` to `100%`, or one of a few fixed steps such as `+10%`.
    PercentOr(&'static [&'static str]),
    /// Free text such as a reminder message. Still screened by `clean_word`.
    Free {
        max_len: usize,
    },
    /// One of the names this machine reports, such as an installed theme.
    Listed(List),
    /// A plain program or desktop entry name, copied from the request.
    Id,
    /// A picture or video, by path or by name. The planner turns it into the
    /// path of a file that exists.
    Media,
    /// An https address typed out in the request.
    Url,
    /// An entry of the Omarchy menu, from `routes::ROUTES`.
    Route,
}

/// A set of names read from the machine when a request comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Themes,
    Fonts,
}

/// How to put things back.
pub enum Revert {
    None,
    /// Running the same command again undoes it.
    SelfInverse,
    /// Run again with the paired value. A missing value counts as `toggle`.
    Swap(&'static [(&'static str, &'static str)]),
    /// Run again with the value it had. Omarchy keeps a flag for it, and each of
    /// these is the value that the flag stands for when it is there and when not.
    Flag {
        flag: &'static str,
        there: &'static str,
        gone: &'static str,
    },
    /// The command prints its current value when run with no value.
    ProbeSelf,
    /// As `ProbeSelf`, but the value is the first word after this label on
    /// the first line, as in `text size: 14 px`.
    ProbeLabel(&'static str),
    /// Another command prints the current value.
    Probe(&'static [&'static str]),
    /// Run this other command with the same values, as `dock unpin` undoes
    /// `dock pin`.
    With(&'static [&'static str]),
    /// Run exactly this.
    Run(&'static [&'static str]),
    /// Set the background back to the file the current one links to.
    Background,
}

pub struct Rule {
    pub prefix: &'static [&'static str],
    pub args: &'static [Arg],
    pub min_args: usize,
    pub tier: Tier,
    pub revert: Revert,
    /// Shown to the user. `{}` becomes the arguments.
    pub summary: &'static str,
}

const SIDES: &[&str] = &["top", "bottom", "left", "right"];
const SWITCH: Arg = Arg::OneOf(&["toggle", "on", "off"]);
const ON_OFF: Revert = Revert::Swap(&[("on", "off"), ("off", "on"), ("toggle", "toggle")]);
/// The flag of the laptop screen is there while that screen is off.
const LAPTOP: Revert = Revert::Flag {
    flag: "internal-monitor-disable",
    there: "off",
    gone: "on",
};
const MIRROR: Revert = Revert::Flag {
    flag: MIRRORED,
    there: "on",
    gone: "off",
};
/// The flag that is there while Omarchy mirrors the laptop screen.
pub const MIRRORED: &str = "internal-monitor-mirror";
const UP_DOWN: Revert = Revert::Swap(&[("up", "down"), ("down", "up")]);

macro_rules! rule {
    ($prefix:expr, $args:expr, $min:expr, $tier:expr, $revert:expr, $summary:expr) => {
        Rule {
            prefix: $prefix,
            args: $args,
            min_args: $min,
            tier: $tier,
            revert: $revert,
            summary: $summary,
        }
    };
}

use Tier::{Apply, Confirm};

/// What a keybinding may open by name. `omarchy = "browser"` runs
/// `omarchy launch browser`, so the planner refuses a launcher this Omarchy lacks.
pub const LAUNCHERS: &[&str] = &["browser", "terminal", "editor", "nautilus", "spotify", "signal", "1password"];
pub const MENUS: &[&str] = &["root", "apps", "capture", "toggle", "hardware", "system", "background", "theme", "share"];
pub const PANELS: &[&str] = &[
    "omarchy.clipboard",
    "omarchy.emojis",
    "omarchy.audio",
    "omarchy.bluetooth",
    "omarchy.monitor",
    "omarchy.clock",
    "omarchy.network",
    "omarchy.power",
];

/// Every route, value and no-argument reply here was read off Omarchy 4.5.0.
/// The planner refuses a rule for a route the installed Omarchy lacks.
pub static RULES: &[Rule] = &[
    // Look
    rule!(
        &["theme", "set"],
        &[Arg::Listed(List::Themes)],
        1,
        Apply,
        Revert::Probe(&["theme", "current"]),
        "Set the theme to {}"
    ),
    rule!(&["theme", "bg", "next"], &[], 0, Apply, Revert::None, "Switch to the next background"),
    rule!(&["theme", "bg", "set"], &[Arg::Media], 1, Apply, Revert::Background, "Set the background to {}"),
    rule!(
        &["theme", "bg", "intro"],
        &[Arg::OneOf(&["enable", "disable", "toggle"])],
        1,
        Apply,
        Revert::Swap(&[("enable", "disable"), ("disable", "enable"), ("toggle", "toggle")]),
        "Background intros: {}"
    ),
    // A theme is a folder of config files from someone else's repository.
    rule!(&["theme", "install"], &[Arg::Url], 1, Confirm, Revert::None, "Install the theme at {}"),
    rule!(&["theme", "remove"], &[Arg::Listed(List::Themes)], 1, Confirm, Revert::None, "Remove the {} theme"),
    rule!(
        &["font", "set"],
        &[Arg::Listed(List::Fonts)],
        1,
        Apply,
        Revert::Probe(&["font", "current"]),
        "Set the font to {}"
    ),
    rule!(
        &["display", "text", "size"],
        &[Arg::IntOr { min: 9, max: 20, word: "reset" }],
        1,
        Apply,
        Revert::ProbeLabel("text size:"),
        "Set text size to {}"
    ),
    rule!(
        &["font", "cjk"],
        &[Arg::OneOf(&["jp", "kr", "sc", "tc", "hk", "default"])],
        1,
        Apply,
        Revert::ProbeSelf,
        "Chinese, Japanese and Korean glyphs: {}"
    ),
    // Bar and dock
    rule!(&["bar", "position"], &[Arg::OneOf(SIDES)], 1, Apply, Revert::ProbeSelf, "Move the bar to the {}"),
    rule!(
        &["bar", "background"],
        &[Arg::OneOf(&["opaque", "glassy", "none"])],
        1,
        Apply,
        Revert::ProbeSelf,
        "Make the bar background {}"
    ),
    // `omarchy toggle bar on` sets a flag named bar-off, so on and off are easy
    // to get backwards. Only the plain toggle is offered.
    rule!(&["toggle", "bar"], &[], 0, Apply, Revert::SelfInverse, "Show or hide the bar"),
    rule!(&["dock", "position"], &[Arg::OneOf(SIDES)], 1, Apply, Revert::ProbeSelf, "Move the dock to the {}"),
    rule!(&["dock", "autohide"], &[Arg::OneOf(&["on", "off"])], 1, Apply, Revert::ProbeSelf, "Dock auto-hide: {}"),
    rule!(&["dock", "pin"], &[Arg::Id], 1, Apply, Revert::With(&["dock", "unpin"]), "Pin {} to the dock"),
    rule!(&["dock", "unpin"], &[Arg::Id], 1, Apply, Revert::With(&["dock", "pin"]), "Unpin {} from the dock"),
    rule!(&["bar", "reset"], &[], 0, Confirm, Revert::None, "Go back to the built-in bar"),
    rule!(
        &["shell", "shell", "toggle"],
        &[Arg::OneOf(PANELS)],
        1,
        Apply,
        Revert::SelfInverse,
        "Open or close the {} panel"
    ),
    rule!(&["menu", "summon"], &[Arg::Route], 1, Apply, Revert::None, "Menu: {}"),
    rule!(&["launch", "about"], &[], 0, Apply, Revert::None, "Show the About window"),
    // Windows
    rule!(
        &["hyprland", "corners"],
        &[Arg::OneOf(&["theme", "sharp", "rounded"])],
        1,
        Apply,
        Revert::ProbeSelf,
        "Window corners: {}"
    ),
    rule!(
        &["hyprland", "window", "transparency"],
        &[Arg::OneOf(&["opaque", "transparent", "glassy"])],
        1,
        Apply,
        Revert::ProbeSelf,
        "Windows: {}"
    ),
    rule!(&["hyprland", "window", "gaps", "toggle"], &[], 0, Apply, Revert::SelfInverse, "Toggle window gaps"),
    rule!(
        &["hyprland", "workspace", "layout", "default"],
        &[Arg::OneOf(&["dwindle", "scrolling", "floating"])],
        1,
        Apply,
        Revert::ProbeSelf,
        "Default workspace layout: {}"
    ),
    rule!(
        &["hyprland", "workspace", "layout", "toggle"],
        &[],
        0,
        Apply,
        Revert::Run(&["hyprland", "workspace", "layout", "toggle", "back"]),
        "Switch this workspace to the next layout"
    ),
    rule!(
        &["hyprland", "window", "single", "square", "aspect", "toggle"],
        &[],
        0,
        Apply,
        Revert::SelfInverse,
        "Toggle the square shape for a window on its own"
    ),
    rule!(&["hyprland", "window", "close", "all"], &[], 0, Confirm, Revert::None, "Close every window"),
    rule!(
        &["hyprland", "monitor", "scaling"],
        &[Arg::OneOf(&["up", "down", "1", "1.25", "1.5", "1.6", "1.75", "2", "2.5", "3", "4"])],
        1,
        Confirm,
        UP_DOWN,
        "Display scaling: {}"
    ),
    rule!(
        &["hyprland", "monitor", "internal"],
        &[Arg::OneOf(&["on", "off", "toggle"])],
        1,
        Confirm,
        LAPTOP,
        "Laptop screen: {}"
    ),
    rule!(
        &["hyprland", "monitor", "internal", "mirror"],
        &[Arg::OneOf(&["on", "off", "toggle"])],
        1,
        Confirm,
        MIRROR,
        "Mirror the laptop screen: {}"
    ),
    rule!(&["toggle", "animations"], &[SWITCH], 0, Apply, ON_OFF, "Animations: {}"),
    rule!(&["toggle", "fullscreen", "desktop"], &[SWITCH], 0, Apply, ON_OFF, "Full screen desktop: {}"),
    // Screen, sound and devices
    rule!(&["toggle", "nightlight"], &[], 0, Apply, Revert::SelfInverse, "Toggle the night light"),
    rule!(
        &["brightness", "display"],
        &[Arg::PercentOr(&["+10%", "10%-"])],
        1,
        Apply,
        Revert::Swap(&[("+10%", "10%-"), ("10%-", "+10%")]),
        "Screen brightness: {}"
    ),
    rule!(
        &["brightness", "keyboard"],
        &[Arg::OneOf(&["up", "down", "off"])],
        1,
        Apply,
        UP_DOWN,
        "Keyboard backlight: {}"
    ),
    rule!(
        &["audio", "output", "volume"],
        &[Arg::OneOf(&["raise", "lower", "mute-toggle"])],
        1,
        Apply,
        Revert::Swap(&[("raise", "lower"), ("lower", "raise"), ("mute-toggle", "mute-toggle")]),
        "Volume: {}"
    ),
    rule!(&["audio", "input", "mute"], &[], 0, Apply, Revert::SelfInverse, "Toggle the microphone mute"),
    rule!(&["audio", "output", "switch"], &[], 0, Apply, Revert::None, "Switch to the next audio output"),
    // Turning these off can cut off the device used to turn them back on.
    rule!(&["bluetooth", "power"], &[SWITCH], 1, Confirm, ON_OFF, "Bluetooth: {}"),
    rule!(&["toggle", "touchpad"], &[SWITCH], 0, Confirm, ON_OFF, "Touchpad: {}"),
    rule!(&["toggle", "touchscreen"], &[SWITCH], 0, Confirm, ON_OFF, "Touchscreen: {}"),
    // These can drop the connection the user is on.
    rule!(
        &["network", "band"],
        &[Arg::OneOf(&["auto", "2.4", "5", "6"])],
        1,
        Confirm,
        Revert::ProbeSelf,
        "Wi-Fi band: {}"
    ),
    rule!(&["dns"], &[Arg::OneOf(&["Cloudflare", "Google", "DHCP"])], 1, Confirm, Revert::ProbeSelf, "DNS: {}"),
    rule!(
        &["powerprofiles", "set"],
        &[Arg::OneOf(&["autodetect", "ac", "battery"]), Arg::OneOf(&["power-saver", "balanced", "performance"])],
        2,
        Apply,
        Revert::None,
        "Power profile: {}"
    ),
    rule!(
        &["capture", "screenshot"],
        &[Arg::OneOf(&["smart", "region", "windows", "fullscreen"]), Arg::OneOf(&["copy", "save"])],
        0,
        Apply,
        Revert::None,
        "Take a screenshot"
    ),
    // Behavior
    rule!(
        &["toggle", "idle"],
        &[Arg::OneOf(&["toggle", "stay-awake", "allow-idle"])],
        0,
        Apply,
        Revert::Swap(&[("stay-awake", "allow-idle"), ("allow-idle", "stay-awake"), ("toggle", "toggle")]),
        "Idle: {}"
    ),
    rule!(&["toggle", "notification", "silencing"], &[], 0, Apply, Revert::SelfInverse, "Toggle do not disturb"),
    rule!(&["toggle", "screensaver"], &[], 0, Apply, Revert::SelfInverse, "Turn the screensaver on or off"),
    rule!(&["toggle", "suspend"], &[], 0, Apply, Revert::SelfInverse, "Show or hide Suspend in the system menu"),
    rule!(
        &["reminder"],
        &[Arg::Int { min: 1, max: 1440 }, Arg::Free { max_len: 120 }],
        1,
        Apply,
        Revert::None,
        "Remind me in {} minutes"
    ),
    rule!(&["reminder", "show"], &[], 0, Apply, Revert::None, "Show the reminders"),
    rule!(&["reminder", "clear"], &[], 0, Confirm, Revert::None, "Clear every reminder"),
    // These install the app first if it is missing, so they always ask.
    rule!(
        &["default", "browser"],
        &[Arg::OneOf(&["chromium", "chrome", "brave", "brave-origin", "edge", "firefox", "zen"])],
        1,
        Confirm,
        Revert::ProbeSelf,
        "Make {} the default browser"
    ),
    rule!(
        &["default", "terminal"],
        &[Arg::OneOf(&["alacritty", "foot", "ghostty", "kitty"])],
        1,
        Confirm,
        Revert::None,
        "Make {} the default terminal"
    ),
    rule!(
        &["default", "editor"],
        &[Arg::OneOf(&["code", "cursor", "zed", "sublime_text", "helix", "vim", "emacs", "nvim"])],
        1,
        Confirm,
        Revert::None,
        "Make {} the default editor"
    ),
    // Session
    rule!(&["system", "lock"], &[], 0, Apply, Revert::None, "Lock the screen"),
    rule!(&["system"], &[Arg::OneOf(&["logout", "reboot", "shutdown"])], 1, Confirm, Revert::None, "System: {}"),
    rule!(&["launch", "screensaver"], &[], 0, Apply, Revert::None, "Start the screensaver"),
    // Fixes
    rule!(&["restart", "wifi"], &[], 0, Apply, Revert::None, "Restart Wi-Fi"),
    rule!(&["restart", "bluetooth"], &[], 0, Apply, Revert::None, "Restart Bluetooth"),
    rule!(&["restart", "audio"], &[], 0, Apply, Revert::None, "Restart audio"),
    rule!(&["restart", "shell"], &[], 0, Apply, Revert::None, "Restart the desktop shell"),
];

/// Commands Makase turns a reply or the words of a request into. The model was
/// never taught them, so they are no part of the grammar, the reply form or
/// the training export.
pub static LATER: &[Rule] = &[
    rule!(
        &["dock", "visibility"],
        &[Arg::OneOf(&["always", "first-app", "hidden", "off"])],
        1,
        Apply,
        Revert::ProbeSelf,
        "Show the dock: {}"
    ),
    // These cannot be undone. Omarchy keeps what was dismissed and the third
    // one shows the last six, but without their buttons, and a card its sender
    // marked as transient is not kept.
    rule!(&["shell", "notifications", "dismissAll"], &[], 0, Apply, Revert::None, "Clear every notification"),
    rule!(&["shell", "notifications", "dismissOne"], &[], 0, Apply, Revert::None, "Dismiss the last notification"),
    rule!(&["shell", "notifications", "showHistory"], &[], 0, Apply, Revert::None, "Show the last notifications again"),
];

/// The whole table as JSON. The training scripts build their examples from
/// this, so they cannot drift from what the binary accepts.
pub fn export() -> serde_json::Value {
    use serde_json::json;
    let rules: Vec<serde_json::Value> = RULES
        .iter()
        .map(|rule| {
            let args: Vec<serde_json::Value> = rule
                .args
                .iter()
                .map(|arg| match arg {
                    Arg::OneOf(values) => json!({ "kind": "one_of", "values": values }),
                    Arg::Int { min, max } => json!({ "kind": "int", "min": min, "max": max }),
                    Arg::IntOr { min, max, word } => json!({ "kind": "int_or", "min": min, "max": max, "word": word }),
                    Arg::PercentOr(words) => json!({ "kind": "percent_or", "words": words }),
                    Arg::Free { max_len } => json!({ "kind": "free", "max_len": max_len }),
                    Arg::Listed(List::Themes) => json!({ "kind": "listed", "list": "themes" }),
                    Arg::Listed(List::Fonts) => json!({ "kind": "listed", "list": "fonts" }),
                    Arg::Id => json!({ "kind": "id" }),
                    Arg::Media => json!({ "kind": "media" }),
                    Arg::Url => json!({ "kind": "url" }),
                    Arg::Route => json!({ "kind": "route" }),
                })
                .collect();
            json!({
                "prefix": rule.prefix,
                "args": args,
                "min_args": rule.min_args,
                "tier": rule.tier,
                "summary": rule.summary,
            })
        })
        .collect();
    let routes: Vec<serde_json::Value> = ROUTES.iter().map(|(route, label, confirm)| json!([route, label, confirm])).collect();
    let settings = crate::settings::export();
    json!({
        "rules": rules,
        "launchers": LAUNCHERS,
        "menus": MENUS,
        "panels": PANELS,
        "routes": routes,
        "keys": crate::bind::NAMED_KEYS,
        "do": crate::bind::action_names(),
        "settings": settings["settings"],
        "colors": settings["colors"],
        "layouts": settings["layouts"],
        "questions": crate::talk::QUESTIONS,
        "reasons": crate::talk::REASONS,
        // What the compact reply form needs on top of the tables above. It
        // names an entry of `rules`, `routes`, `settings`, `do`, `questions`
        // and `reasons` by its place in the list, counted from 0.
        "launcher_labels": crate::bind::LAUNCHER_LABELS,
        "menu_labels": crate::bind::MENU_LABELS,
        "panel_labels": crate::bind::PANEL_LABELS,
        "webapps": crate::bind::WEBAPP_ALIASES.iter().map(|(slug, label, link)| json!([slug, label, link])).collect::<Vec<_>>(),
    })
}

/// The words the command list must have for a rule to be on offer. A panel
/// is opened through `omarchy shell`, whose usage text names no panels.
pub fn route(rule: &Rule) -> &'static [&'static str] {
    if rule.prefix.first() == Some(&"shell") {
        &rule.prefix[..1]
    } else {
        rule.prefix
    }
}

/// A plain name: letters, digits, dots, dashes and underscores.
pub fn is_id(word: &str) -> bool {
    !word.is_empty() && word.len() <= 64 && !word.starts_with('-') && word.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn menu_entry(route: &str) -> Option<&'static (&'static str, &'static str, bool)> {
    ROUTES.iter().find(|(name, _, _)| *name == route)
}

/// A menu entry as people find it, such as `Setup > Language`.
pub fn menu_label(route: &str) -> Option<&'static str> {
    menu_entry(route).map(|(_, label, _)| *label)
}

/// A rule's tier, raised for a menu entry that installs or removes something.
pub fn tier(rule: &Rule, argv: &[String]) -> Tier {
    let risky = argv[rule.prefix.len().min(argv.len())..]
        .iter()
        .zip(rule.args)
        .any(|(value, spec)| matches!(spec, Arg::Route) && menu_entry(value).is_some_and(|(_, _, confirm)| *confirm));
    if risky {
        Tier::Confirm
    } else {
        rule.tier
    }
}

/// Whether a command puts something of its own on the screen. The box would
/// lie in front of it, or be in the picture it takes.
pub fn needs_the_screen(argv: &[String]) -> bool {
    find(argv).is_some_and(|rule| {
        matches!(
            rule.prefix,
            ["shell", "shell", "toggle"]
                | ["shell", "notifications", "showHistory"]
                | ["menu", "summon"]
                | ["launch", "about" | "screensaver"]
                | ["capture", "screenshot"]
                | ["system", "lock"]
        )
    })
}

/// The rule with the longest prefix matching `argv`.
pub fn find(argv: &[String]) -> Option<&'static Rule> {
    RULES
        .iter()
        .chain(LATER)
        .filter(|r| r.prefix.len() <= argv.len() && r.prefix.iter().zip(argv).all(|(p, a)| p == a))
        .max_by_key(|r| r.prefix.len())
}

/// Screens one word before it goes anywhere near a command line.
pub fn clean_word(word: &str, max_len: usize) -> Result<(), String> {
    if word.is_empty() {
        return Err("an argument is empty".into());
    }
    if word.chars().count() > max_len {
        return Err(format!("an argument is longer than {max_len} characters"));
    }
    if word.starts_with('-') {
        return Err(format!("flags are not allowed: {word}"));
    }
    if word.chars().any(char::is_control) {
        return Err("an argument contains control characters".into());
    }
    Ok(())
}

/// Checks the words after the rule's prefix against its argument specs.
pub fn check(rule: &Rule, argv: &[String]) -> Result<(), String> {
    let args = &argv[rule.prefix.len()..];
    if args.len() < rule.min_args {
        return Err(format!("`{}` needs a value", rule.prefix.join(" ")));
    }
    if args.len() > rule.args.len() {
        return Err(format!("`{}` got too many values", rule.prefix.join(" ")));
    }
    for (value, spec) in args.iter().zip(rule.args) {
        match spec {
            Arg::OneOf(choices) => {
                if !choices.contains(&value.as_str()) {
                    return Err(format!("`{value}` is not one of: {}", choices.join(", ")));
                }
            }
            // The model was trained on 1440, so its rule stays. Tomorrow may end later.
            Arg::Int { min, .. } if rule.prefix == ["reminder"] => check_int(value, *min, LONGEST_REMINDER)?,
            Arg::Int { min, max } => check_int(value, *min, *max)?,
            Arg::IntOr { min, max, word } => {
                if value != word {
                    check_int(value, *min, *max)?;
                }
            }
            Arg::PercentOr(words) => {
                if !words.contains(&value.as_str()) {
                    let number = value.strip_suffix('%').ok_or(format!("`{value}` must be a percentage"))?;
                    if check_int(number, 1, 100).is_err() {
                        return Err(format!("`{value}` is out of range. Give a number from 1% to 100%"));
                    }
                }
            }
            Arg::Free { max_len } => clean_word(value, *max_len)?,
            // The grammar offers only installed names, and Omarchy refuses
            // unknown ones, so this only screens the word.
            Arg::Listed(_) => clean_word(value, 80)?,
            Arg::Id => {
                if !is_id(value) {
                    return Err(format!("`{value}` is not a plain app name"));
                }
            }
            Arg::Media => clean_word(value, 200)?,
            Arg::Url => crate::bind::check_url(value)?,
            Arg::Route => {
                if menu_entry(value).is_none() {
                    return Err(format!("`{value}` is not a menu entry Makase opens"));
                }
            }
        }
    }
    Ok(())
}

/// In minutes. At 3 in the morning 9 o'clock tomorrow is 30 hours away, and the end of
/// tomorrow is always less than 48.
pub const LONGEST_REMINDER: i64 = 48 * 60 - 1;

fn check_int(value: &str, min: i64, max: i64) -> Result<(), String> {
    match value.parse::<i64>() {
        // Rust reads `+40` as a number. A command may read it as 40 more.
        Ok(n) if (min..=max).contains(&n) && !value.starts_with('+') => Ok(()),
        _ => Err(format!("`{value}` must be a number from {min} to {max}")),
    }
}

pub fn summary(rule: &Rule, argv: &[String]) -> String {
    let shown: Vec<String> = argv[rule.prefix.len()..]
        .iter()
        .enumerate()
        .map(|(i, value)| match rule.args.get(i) {
            Some(Arg::Route) => menu_entry(value).map_or(value.clone(), |(_, label, _)| label.to_string()),
            // A background is shown by its file name, not its whole path.
            Some(Arg::Media) => value.rsplit('/').next().unwrap_or(value).to_string(),
            _ => value.clone(),
        })
        .collect();
    // A reminder reads as a sentence: the minutes, then the message if there is one.
    if rule.prefix == ["reminder"] && !shown.is_empty() {
        let head = format!("Remind me in {}", shown[0].parse().map_or(shown[0].clone(), crate::request::spoken_minutes));
        return if shown.len() > 1 { format!("{head}: {}", shown[1..].join(" ")) } else { head };
    }
    if rule.prefix == ["dock", "visibility"] {
        return match shown.first().map(String::as_str) {
            Some("always") => "Keep the dock in view",
            Some("first-app") => "Show the dock until a window opens",
            Some("hidden") => "Hide the dock until you point at the edge",
            _ => "Turn the dock off",
        }
        .into();
    }
    let args = shown.join(" ");
    let filled = if args.is_empty() { "toggle".to_string() } else { args };
    rule.summary.replace("{}", &filled)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(s: &str) -> Vec<String> {
        // Three words, then everything else as one value, so a path with a
        // space in it stays one argument.
        if let Some(rest) = s.strip_prefix("theme bg set ") {
            return vec!["theme".into(), "bg".into(), "set".into(), rest.into()];
        }
        s.split_whitespace().map(String::from).collect()
    }

    fn verdict(s: &str) -> Result<(), String> {
        let argv = argv(s);
        let rule = find(&argv).ok_or("no rule")?;
        check(rule, &argv)
    }

    #[test]
    fn the_box_hides_for_what_needs_the_screen() {
        for (line, needs) in [
            ("capture screenshot", true),
            ("capture screenshot fullscreen copy", true),
            ("menu summon appearance.theme", true),
            ("shell shell toggle omarchy.audio", true),
            ("launch about", true),
            ("launch screensaver", true),
            ("system lock", true),
            ("shell notifications showHistory", true),
            ("shell notifications dismissAll", false),
            ("shell notifications dismissOne", false),
            ("system reboot", false),
            ("toggle screensaver", false),
            ("restart shell", false),
        ] {
            assert_eq!(verdict(line), Ok(()), "{line}");
            assert_eq!(needs_the_screen(&argv(line)), needs, "{line}");
        }
    }

    #[test]
    fn the_exported_table_is_checked_in() {
        let saved: serde_json::Value = serde_json::from_str(include_str!("../train/policy.json")).unwrap();
        assert_eq!(saved, export(), "run `makase policy > train/policy.json`");
    }

    #[test]
    fn a_number_is_digits_and_nothing_more() {
        for bad in ["brightness display +40%", "reminder +5", "display text size +14", "reminder -5"] {
            assert!(verdict(bad).is_err(), "{bad}");
        }
        for ok in ["brightness display 40%", "reminder 5", "display text size 14", "display text size reset", "reminder 2879"] {
            assert_eq!(verdict(ok), Ok(()), "{ok}");
        }
        assert!(verdict("reminder 2880").is_err());
    }

    #[test]
    fn allows_known_commands() {
        for ok in [
            "theme set catppuccin",
            "bar position bottom",
            "hyprland corners sharp",
            "hyprland window gaps toggle",
            "toggle nightlight",
            "toggle animations off",
            "toggle animations",
            "toggle fullscreen desktop on",
            "display text size 14",
            "display text size reset",
            "reminder 15",
            "reminder show",
            "brightness display 40%",
            "brightness display +10%",
            "brightness display 10%-",
            "audio output volume mute-toggle",
            "system lock",
            "system reboot",
            "default editor nvim",
            "theme bg set sunset.jpg",
            "theme bg set /home/me/Pictures/My Wall.png",
            "theme install https://github.com/example/omarchy-example-theme.git",
            "dock pin firefox",
            "menu summon install.editor.zed",
            "shell shell toggle omarchy.network",
            "shell notifications dismissAll",
            "shell notifications dismissOne",
            "shell notifications showHistory",
            "hyprland monitor scaling 1.5",
            "hyprland monitor internal mirror on",
            "dns Cloudflare",
            "network band 5",
            "powerprofiles set autodetect performance",
            "capture screenshot",
            "capture screenshot region copy",
            "toggle touchscreen",
        ] {
            assert_eq!(verdict(ok), Ok(()), "{ok}");
        }
    }

    #[test]
    fn refuses_everything_else() {
        for bad in [
            "reinstall",
            "remove preinstalls",
            "security fingerprint",
            "update",
            "refresh hyprland",
            "pkg add firefox",
            "theme",
            "bar use local.neon",
            "menu toggle",
            "shell bar reload",
            "shell notifications",
            "shell notifications toggleDnd",
            "toggle hybrid gpu",
            "sudo passwordless",
            "install browser firefox",
        ] {
            assert_eq!(verdict(bad), Err("no rule".into()), "{bad}");
        }
    }

    #[test]
    fn refuses_bad_arguments() {
        for bad in [
            "bar position diagonal",
            "bar position bottom extra",
            "theme set",
            "theme set --help",
            "display text size 400",
            "display text size big",
            "reminder 0",
            "toggle nightlight --status",
            "brightness display 0%",
            "brightness display 140%",
            "brightness display 40",
            "system format",
            "default browser netscape",
            "dock autohide",
            "dock autohide toggle",
            "theme bg set",
            "theme bg set -rf",
            "theme install git@github.com:a/b.git",
            "theme install http://plain.example/a.git",
            "dock pin a;b",
            "menu summon setup.reset",
            "menu summon setup.security.passwordless-sudo",
            "shell shell toggle other.panel",
            "shell shell toggle",
            "hyprland monitor scaling 9",
            "dns Custom",
            "powerprofiles set performance",
        ] {
            let got = verdict(bad);
            assert!(got.is_err() && got != Err("no rule".into()), "{bad}: {got:?}");
        }
    }

    #[test]
    fn every_rule_prefix_is_unique() {
        for (i, a) in RULES.iter().enumerate() {
            for b in &RULES[i + 1..] {
                assert_ne!(a.prefix, b.prefix);
            }
        }
    }

    #[test]
    fn summaries_read_well() {
        let a = argv("bar position bottom");
        assert_eq!(summary(find(&a).unwrap(), &a), "Move the bar to the bottom");
        let a = argv("toggle nightlight");
        assert_eq!(summary(find(&a).unwrap(), &a), "Toggle the night light");
        let a = argv("toggle animations");
        assert_eq!(summary(find(&a).unwrap(), &a), "Animations: toggle");
        let a = argv("system lock");
        assert_eq!(summary(find(&a).unwrap(), &a), "Lock the screen");
        let a = argv("reminder 10");
        assert_eq!(summary(find(&a).unwrap(), &a), "Remind me in 10 minutes");
        let a: Vec<String> = ["reminder", "1", "call mom"].iter().map(|s| s.to_string()).collect();
        assert_eq!(summary(find(&a).unwrap(), &a), "Remind me in 1 minute: call mom");
        let a = argv("system shutdown");
        assert_eq!(summary(find(&a).unwrap(), &a), "System: shutdown");
        let a = argv("menu summon install.editor.zed");
        assert_eq!(summary(find(&a).unwrap(), &a), "Menu: Install > Editor > Zed");
        let a = argv("theme bg set /home/me/Pictures/My Wall.png");
        assert_eq!(summary(find(&a).unwrap(), &a), "Set the background to My Wall.png");
    }

    #[test]
    fn every_menu_entry_has_a_plain_name() {
        for (route, label, _) in ROUTES {
            assert!(route.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-'), "{route}");
            assert!(!label.is_empty());
        }
    }
}

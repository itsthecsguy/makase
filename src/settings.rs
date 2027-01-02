//! Settings that take a value: gap sizes, pointer speed, the clock, the idle
//! timers, the keyboard layout.
//!
//! The model names a setting from this table and a value in a small fixed
//! syntax, such as `12`, `on`, `up 50%` or `reset`. Everything else happens
//! here: reading what the value is now, the arithmetic for "50% faster", the
//! range check, and the exact line or command that makes the change. The
//! model never writes Lua and never does the sums.

use crate::bind::lua_string;
use crate::policy::Tier;
use crate::system::{words, Paths, System};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Which of the user's Hyprland files a setting lives in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum File {
    Input,
    Look,
}

pub enum Kind {
    Int {
        min: i64,
        max: i64,
        step: i64,
    },
    /// `unit` is what 100% means for a setting on a fixed scale, such as
    /// pointer speed from -1 to 1. Without it a percentage is taken of the
    /// value the setting has now.
    Float {
        min: f64,
        max: f64,
        step: f64,
        unit: Option<f64>,
    },
    Bool,
    /// Words the user can pick from, each with the value it is stored as.
    Choice(&'static [(&'static str, &'static str)]),
    Color,
    /// Keyboard layouts: `de` replaces, `+de` adds, `-de` removes.
    Layouts,
    /// A length of time such as `90s`, `10m` or `1h`.
    Seconds {
        min: i64,
        max: i64,
    },
    /// `40%`, or `up 10%` and `down 10%`.
    Percent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clock {
    Hours,
    Seconds,
    Style,
}

pub enum Store {
    /// A Hyprland option, set with one `hl.config` line in a user file.
    Hypr { file: File, option: &'static str },
    /// One group of XKB options inside `input.kb_options`.
    Xkb,
    /// `input.kb_layout` and its variants.
    Layout,
    /// A touchpad gesture line.
    Gesture,
    /// A key in `~/.config/omarchy/shell.json`.
    Shell(&'static [&'static str]),
    /// The bar clock's format string.
    Clock(Clock),
    /// The output volume, through `omarchy audio output volume`.
    Volume,
    /// One color of the theme in use, through `omarchy theme color-set`.
    /// Only Omarchy A has that command. See `THEME_COLORS`.
    ThemeColor(&'static str),
}

pub struct Setting {
    pub key: &'static str,
    /// What the plan calls it.
    pub name: &'static str,
    pub kind: Kind,
    pub store: Store,
    pub tier: Tier,
}

const ON_OFF: Kind = Kind::Choice(&[("on", "1"), ("off", "0")]);
const FINGERS: &[(&str, &str)] = &[("off", "0"), ("3", "1"), ("4", "2")];

const fn hypr(file: File, option: &'static str) -> Store {
    Store::Hypr { file, option }
}

const fn int(min: i64, max: i64, step: i64) -> Kind {
    Kind::Int { min, max, step }
}

const fn float(min: f64, max: f64, step: f64, unit: Option<f64>) -> Kind {
    Kind::Float { min, max, step, unit }
}

macro_rules! setting {
    ($key:expr, $name:expr, $kind:expr, $store:expr) => {
        setting!($key, $name, $kind, $store, Tier::Apply)
    };
    ($key:expr, $name:expr, $kind:expr, $store:expr, $tier:expr) => {
        Setting {
            key: $key,
            name: $name,
            kind: $kind,
            store: $store,
            tier: $tier,
        }
    };
}

use File::{Input, Look};

/// Option names and ranges were read off Hyprland 0.56.2, and the keys
/// outside Hyprland off Omarchy 4.5.0.
pub static SETTINGS: &[Setting] = &[
    // Mouse and touchpad
    setting!("input.sensitivity", "Pointer speed", float(-1.0, 1.0, 0.1, Some(1.0)), hypr(Input, "input:sensitivity")),
    setting!(
        "input.accel_profile",
        "Pointer acceleration",
        Kind::Choice(&[("adaptive", "\"adaptive\""), ("flat", "\"flat\"")]),
        hypr(Input, "input:accel_profile")
    ),
    setting!("input.left_handed", "Left-handed mouse", Kind::Bool, hypr(Input, "input:left_handed")),
    setting!("input.natural_scroll", "Natural scrolling on the mouse", Kind::Bool, hypr(Input, "input:natural_scroll")),
    setting!("input.scroll_factor", "Mouse scroll speed", float(0.1, 2.0, 0.1, None), hypr(Input, "input:scroll_factor")),
    setting!("input.follow_mouse", "Focus follows the pointer", ON_OFF, hypr(Input, "input:follow_mouse")),
    setting!(
        "input.touchpad.natural_scroll",
        "Natural scrolling on the touchpad",
        Kind::Bool,
        hypr(Input, "input:touchpad:natural_scroll")
    ),
    setting!(
        "input.touchpad.scroll_factor",
        "Touchpad scroll speed",
        float(0.1, 2.0, 0.1, None),
        hypr(Input, "input:touchpad:scroll_factor")
    ),
    setting!("input.touchpad.tap_to_click", "Tap to click", Kind::Bool, hypr(Input, "input:touchpad:tap-to-click")),
    setting!("input.touchpad.tap_and_drag", "Tap and drag", Kind::Bool, hypr(Input, "input:touchpad:tap-and-drag")),
    setting!("input.touchpad.drag_lock", "Drag lock", ON_OFF, hypr(Input, "input:touchpad:drag_lock")),
    setting!(
        "input.touchpad.disable_while_typing",
        "Touchpad off while typing",
        Kind::Bool,
        hypr(Input, "input:touchpad:disable_while_typing")
    ),
    setting!(
        "input.touchpad.clickfinger_behavior",
        "Two-finger click as right click",
        Kind::Bool,
        hypr(Input, "input:touchpad:clickfinger_behavior")
    ),
    setting!(
        "input.touchpad.middle_button_emulation",
        "Middle click with both buttons",
        Kind::Bool,
        hypr(Input, "input:touchpad:middle_button_emulation")
    ),
    setting!(
        "input.touchpad.drag_3fg",
        "Three-finger drag",
        Kind::Choice(FINGERS),
        hypr(Input, "input:touchpad:drag_3fg")
    ),
    setting!(
        "gesture.workspace_swipe",
        "Swipe between workspaces",
        Kind::Choice(&[("off", ""), ("3", "3"), ("4", "4")]),
        Store::Gesture
    ),
    // Keyboard
    setting!("input.repeat_rate", "Key repeat rate", int(1, 100, 5), hypr(Input, "input:repeat_rate")),
    setting!("input.repeat_delay", "Key repeat delay", int(100, 2000, 50), hypr(Input, "input:repeat_delay")),
    setting!("input.numlock_by_default", "Num Lock at startup", Kind::Bool, hypr(Input, "input:numlock_by_default")),
    setting!("input.kb_layout", "Keyboard layout", Kind::Layouts, Store::Layout, Tier::Confirm),
    setting!(
        "keyboard.caps_lock",
        "Caps Lock",
        Kind::Choice(&[
            ("default", ""),
            ("escape", "caps:escape"),
            ("ctrl", "ctrl:nocaps"),
            ("super", "caps:super"),
            ("backspace", "caps:backspace"),
            ("swap_escape", "caps:swapescape"),
            ("swap_ctrl", "ctrl:swapcaps"),
            ("off", "caps:none"),
        ]),
        Store::Xkb,
        Tier::Confirm
    ),
    setting!(
        "keyboard.swap_alt_super",
        "Alt and Super swapped",
        Kind::Choice(&[("on", "altwin:swap_alt_win"), ("off", "")]),
        Store::Xkb,
        Tier::Confirm
    ),
    setting!(
        "keyboard.swap_ctrl_alt",
        "Left Ctrl and left Alt swapped",
        Kind::Choice(&[("on", "ctrl:swap_lalt_lctl"), ("off", "")]),
        Store::Xkb,
        Tier::Confirm
    ),
    setting!(
        "keyboard.compose",
        "Compose key",
        Kind::Choice(&[
            ("default", ""),
            ("ralt", "compose:ralt"),
            ("rsuper", "compose:rwin"),
            ("rctrl", "compose:rctrl"),
            ("menu", "compose:menu")
        ]),
        Store::Xkb
    ),
    setting!(
        "keyboard.layout_switch",
        "Keys that switch layout",
        Kind::Choice(&[
            ("both_alts", "grp:alts_toggle"),
            ("alt_shift", "grp:alt_shift_toggle"),
            ("super_space", "grp:win_space_toggle"),
            ("ctrl_shift", "grp:ctrl_shift_toggle"),
            ("caps_lock", "grp:caps_toggle"),
        ]),
        Store::Xkb
    ),
    // Windows
    setting!("general.gaps_in", "Gaps between windows", int(0, 50, 2), hypr(Look, "general:gaps_in")),
    setting!("general.gaps_out", "Gaps at the screen edge", int(0, 100, 5), hypr(Look, "general:gaps_out")),
    setting!("general.border_size", "Window border width", int(0, 20, 1), hypr(Look, "general:border_size")),
    setting!(
        "general.col.active_border",
        "Border of the active window",
        Kind::Color,
        hypr(Look, "general:col.active_border")
    ),
    setting!(
        "general.col.inactive_border",
        "Border of other windows",
        Kind::Color,
        hypr(Look, "general:col.inactive_border")
    ),
    setting!("general.resize_on_border", "Resize by dragging borders", Kind::Bool, hypr(Look, "general:resize_on_border")),
    setting!("general.snap.enabled", "Snapping for floating windows", Kind::Bool, hypr(Look, "general:snap:enabled")),
    setting!("general.allow_tearing", "Screen tearing", Kind::Bool, hypr(Look, "general:allow_tearing")),
    setting!("decoration.rounding", "Corner radius", int(0, 20, 2), hypr(Look, "decoration:rounding")),
    setting!(
        "decoration.active_opacity",
        "Opacity of the active window",
        float(0.1, 1.0, 0.05, Some(1.0)),
        hypr(Look, "decoration:active_opacity")
    ),
    setting!(
        "decoration.inactive_opacity",
        "Opacity of other windows",
        float(0.1, 1.0, 0.05, Some(1.0)),
        hypr(Look, "decoration:inactive_opacity")
    ),
    setting!("decoration.dim_inactive", "Dimming of other windows", Kind::Bool, hypr(Look, "decoration:dim_inactive")),
    setting!(
        "decoration.dim_strength",
        "Dimming strength",
        float(0.0, 1.0, 0.1, Some(1.0)),
        hypr(Look, "decoration:dim_strength")
    ),
    setting!("decoration.blur.enabled", "Blur behind windows", Kind::Bool, hypr(Look, "decoration:blur:enabled")),
    setting!("decoration.blur.size", "Blur size", int(1, 20, 2), hypr(Look, "decoration:blur:size")),
    setting!("decoration.blur.passes", "Blur passes", int(1, 4, 1), hypr(Look, "decoration:blur:passes")),
    setting!("decoration.shadow.enabled", "Window shadows", Kind::Bool, hypr(Look, "decoration:shadow:enabled")),
    setting!("decoration.shadow.range", "Shadow size", int(0, 50, 4), hypr(Look, "decoration:shadow:range")),
    setting!(
        "scrolling.column_width",
        "Column width in the scrolling layout",
        float(0.1, 1.0, 0.1, Some(1.0)),
        hypr(Look, "scrolling:column_width")
    ),
    setting!(
        "dwindle.force_split",
        "Side new windows open on",
        Kind::Choice(&[("auto", "0"), ("left", "1"), ("right", "2")]),
        hypr(Look, "dwindle:force_split")
    ),
    setting!("dwindle.preserve_split", "Keep window splits as they are", Kind::Bool, hypr(Look, "dwindle:preserve_split")),
    setting!(
        "binds.workspace_back_and_forth",
        "Workspace key pressed twice goes back",
        Kind::Bool,
        hypr(Look, "binds:workspace_back_and_forth")
    ),
    setting!("misc.focus_on_activate", "Apps may take focus", Kind::Bool, hypr(Look, "misc:focus_on_activate")),
    setting!("misc.middle_click_paste", "Middle-click paste", Kind::Bool, hypr(Look, "misc:middle_click_paste")),
    setting!(
        "misc.vrr",
        "Variable refresh rate",
        Kind::Choice(&[("off", "0"), ("on", "1"), ("fullscreen", "2")]),
        hypr(Look, "misc:vrr")
    ),
    setting!(
        "xwayland.force_zero_scaling",
        "Unscaled XWayland apps",
        Kind::Bool,
        hypr(Look, "xwayland:force_zero_scaling")
    ),
    // Pointer
    setting!(
        "cursor.inactive_timeout",
        "Seconds before an idle pointer hides",
        float(0.0, 20.0, 1.0, None),
        hypr(Look, "cursor:inactive_timeout")
    ),
    setting!(
        "cursor.hide_on_key_press",
        "Pointer hidden while typing",
        Kind::Bool,
        hypr(Look, "cursor:hide_on_key_press")
    ),
    setting!("cursor.no_warps", "Pointer stays put on focus changes", Kind::Bool, hypr(Look, "cursor:no_warps")),
    setting!("cursor.zoom_factor", "Screen zoom", float(1.0, 10.0, 0.5, None), hypr(Look, "cursor:zoom_factor")),
    // Shell
    setting!("idle.lock", "Lock when idle for", Kind::Seconds { min: 30, max: 14400 }, Store::Shell(&["idle", "lock"])),
    setting!(
        "idle.screensaver",
        "Screensaver when idle for",
        Kind::Seconds { min: 30, max: 14400 },
        Store::Shell(&["idle", "screensaver"])
    ),
    setting!("clock.hours", "Clock", Kind::Choice(&[("12", "12"), ("24", "24")]), Store::Clock(Clock::Hours)),
    setting!(
        "clock.seconds",
        "Seconds on the clock",
        Kind::Choice(&[("on", "on"), ("off", "off")]),
        Store::Clock(Clock::Seconds)
    ),
    setting!(
        "clock.style",
        "Clock shows",
        Kind::Choice(&[("time", "HH:mm"), ("weekday", "dddd HH:mm"), ("date", "ddd d MMM HH:mm"), ("iso", "yyyy-MM-dd HH:mm")]),
        Store::Clock(Clock::Style)
    ),
    setting!("audio.volume", "Volume", Kind::Percent, Store::Volume),
];

pub const COLORS: &[(&str, &str)] = &[
    ("red", "ff0000"),
    ("orange", "ff8800"),
    ("yellow", "ffdd00"),
    ("green", "00cc44"),
    ("lime", "88ff00"),
    ("teal", "00aaaa"),
    ("cyan", "00ffff"),
    ("blue", "0077ff"),
    ("navy", "001f7f"),
    ("purple", "9933ff"),
    ("violet", "bb66ff"),
    ("magenta", "ff00ff"),
    ("pink", "ff66aa"),
    ("brown", "8b5a2b"),
    ("gold", "ffd700"),
    ("white", "ffffff"),
    ("silver", "c0c0c0"),
    ("gray", "808080"),
    ("black", "000000"),
];

/// Layouts by the name people use: (word, XKB layout, XKB variant).
pub const LAYOUTS: &[(&str, &str, &str)] = &[
    ("us", "us", ""),
    ("us-intl", "us", "intl"),
    ("dvorak", "us", "dvorak"),
    ("colemak", "us", "colemak"),
    ("colemak-dh", "us", "colemak_dh"),
    ("workman", "us", "workman"),
    ("gb", "gb", ""),
    ("ie", "ie", ""),
    ("ca", "ca", ""),
    ("au", "au", ""),
    ("de", "de", ""),
    ("at", "at", ""),
    ("ch", "ch", ""),
    ("fr", "fr", ""),
    ("be", "be", ""),
    ("nl", "nl", ""),
    ("es", "es", ""),
    ("latam", "latam", ""),
    ("pt", "pt", ""),
    ("br", "br", ""),
    ("it", "it", ""),
    ("dk", "dk", ""),
    ("se", "se", ""),
    ("no", "no", ""),
    ("fi", "fi", ""),
    ("is", "is", ""),
    ("pl", "pl", ""),
    ("cz", "cz", ""),
    ("sk", "sk", ""),
    ("hu", "hu", ""),
    ("ro", "ro", ""),
    ("hr", "hr", ""),
    ("si", "si", ""),
    ("ee", "ee", ""),
    ("lv", "lv", ""),
    ("lt", "lt", ""),
    ("tr", "tr", ""),
    ("gr", "gr", ""),
    ("bg", "bg", ""),
    ("rs", "rs", ""),
    ("ru", "ru", ""),
    ("ua", "ua", ""),
    ("il", "il", ""),
    ("ara", "ara", ""),
    ("ir", "ir", ""),
    ("in", "in", ""),
    ("th", "th", ""),
    ("jp", "jp", ""),
    ("kr", "kr", ""),
];

/// Layouts that cannot type Latin letters. Hyprland reads keybindings off the
/// first layout, so one of these alone would break every `SUPER + letter`.
/// The list is Omarchy's own.
const NOT_LATIN: &[&str] = &[
    "af", "am", "ara", "bd", "bg", "by", "et", "ge", "gr", "il", "in", "iq", "ir", "kg", "kh", "kz", "la", "lk", "mk", "mm", "mn", "mv", "np", "rs", "ru", "sy", "th", "tj", "ua",
];

const OPTIONS_MARK: &str = "-- makase:set:input.kb_options";
const DEFAULT_OPTIONS: &str = "omarchy:shift_caps_compose";

/// The colors of the theme in use that Makase changes on Omarchy A, the port
/// to Apple tablets and phones. Its desktop is labwc, so the Hyprland border
/// colors above mean nothing there, and it has `omarchy theme color-set` to
/// change one color of a theme while it is in use.
///
/// These are kept out of `SETTINGS` so the model, its grammar and the
/// training rows never see them. The planner refuses them on an Omarchy
/// without the command.
pub static THEME_COLORS: &[Setting] = &[
    setting!("theme.color.accent", "Theme accent color", Kind::Color, Store::ThemeColor("accent")),
    setting!("theme.color.background", "Theme background color", Kind::Color, Store::ThemeColor("background")),
    setting!("theme.color.foreground", "Theme text color", Kind::Color, Store::ThemeColor("foreground")),
    setting!("theme.color.selection", "Theme selection color", Kind::Color, Store::ThemeColor("selection")),
    setting!("theme.color.muted", "Theme muted color", Kind::Color, Store::ThemeColor("muted")),
];

/// Every color `omarchy theme color-set` takes, from its usage text.
const THEME_KEYS: &[&str] = &[
    "accent",
    "background",
    "foreground",
    "selection",
    "muted",
    "red",
    "yellow",
    "orange",
    "green",
    "cyan",
    "blue",
    "magenta",
    "brown",
];

/// Color names a theme color takes on top of `COLORS`. A theme color is
/// planned from its hex value, so these never reach `check` or the model.
const EXTRA_COLORS: &[(&str, &str)] = &[
    ("grey", "808080"),
    ("indigo", "4b0082"),
    ("crimson", "dc143c"),
    ("coral", "ff7f50"),
    ("lavender", "b57edc"),
    ("mint", "3eb489"),
    ("amber", "ffbf00"),
    ("rose", "ff007f"),
    ("emerald", "50c878"),
    ("sky", "38bdf8"),
    ("turquoise", "40e0d0"),
    ("salmon", "fa8072"),
    ("peach", "ffb07c"),
    ("plum", "dda0dd"),
    ("slate", "708090"),
    ("aqua", "00ffff"),
    ("maroon", "800000"),
    ("olive", "808000"),
];

pub fn find(key: &str) -> Option<&'static Setting> {
    SETTINGS.iter().chain(THEME_COLORS).find(|s| s.key == key)
}

pub fn is_theme_color(setting: &Setting) -> bool {
    matches!(setting.store, Store::ThemeColor(_))
}

/// The theme color that stands in for a Hyprland border color on a desktop
/// with no Hyprland config. A model that answers "make the border purple"
/// with the Hyprland setting still changes something there.
pub fn theme_color_for(setting: &Setting, paths: &Paths) -> Option<&'static Setting> {
    let Store::Hypr { file: which, .. } = &setting.store else {
        return None;
    };
    if file(paths, *which).exists() {
        return None;
    }
    match setting.key {
        "general.col.active_border" => find("theme.color.accent"),
        "general.col.inactive_border" => find("theme.color.muted"),
        _ => None,
    }
}

/// One line in a user file, found by the comment that ends it. The journal
/// keeps the edit that takes one back in the same form.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineEdit {
    pub path: PathBuf,
    pub marker: String,
    /// The whole new line, marker included. `None` takes the line out.
    pub line: Option<String>,
    /// The line as Makase left it. Another one in its place is the user's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrote: Option<String>,
    /// For a line that gave the text box its key: all else that the file said
    /// of the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub under: Option<String>,
    /// And what the key did then, as Omarchy lists it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Lines(Vec<LineEdit>),
    Json {
        path: PathBuf,
        keys: Vec<String>,
        value: serde_json::Value,
    },
    /// `omarchy` commands to run in order, and the ones that put things back.
    Run {
        run: Vec<Vec<String>>,
        undo: Vec<Vec<String>>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub summary: String,
    pub detail: String,
    pub edit: Edit,
}

/// 0.5 prints as `0.5`, 2.0 as `2`.
pub fn number(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    let text = format!("{rounded:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.to_string()
    }
}

enum Amount {
    Step,
    By(f64),
    Percent(f64),
}

enum Wanted {
    Exact(f64),
    /// `80%` of a fixed scale, as in an opacity of 80%.
    Share(f64),
    Move {
        up: bool,
        amount: Amount,
    },
}

fn wanted(to: &str) -> Result<Wanted, String> {
    let mut parts = to.split(' ');
    let first = parts.next().unwrap_or("");
    let rest = parts.next();
    if parts.next().is_some() {
        return Err(format!("`{to}` is not a value Makase understands"));
    }
    let parse = |text: &str| text.parse::<f64>().ok().filter(|n| n.is_finite()).ok_or(format!("`{to}` is not a number"));
    if first == "up" || first == "down" {
        let amount = match rest {
            None => Amount::Step,
            Some(text) => match text.strip_suffix('%') {
                Some(percent) => Amount::Percent(parse(percent)?),
                None => Amount::By(parse(text)?),
            },
        };
        return Ok(Wanted::Move { up: first == "up", amount });
    }
    if rest.is_some() {
        return Err(format!("`{to}` is not a value Makase understands"));
    }
    if let Some(percent) = first.strip_suffix('%') {
        return Ok(Wanted::Share(parse(percent)?));
    }
    Ok(Wanted::Exact(parse(first)?))
}

struct Range {
    min: f64,
    max: f64,
    step: f64,
    unit: Option<f64>,
    whole: bool,
}

fn range(kind: &Kind) -> Option<Range> {
    match kind {
        Kind::Int { min, max, step } => Some(Range {
            min: *min as f64,
            max: *max as f64,
            step: *step as f64,
            unit: None,
            whole: true,
        }),
        Kind::Float { min, max, step, unit } => Some(Range {
            min: *min,
            max: *max,
            step: *step,
            unit: *unit,
            whole: false,
        }),
        _ => None,
    }
}

/// The number a value comes to. `now` is only asked for a relative change.
fn target(name: &str, r: &Range, to: &str, now: &dyn Fn() -> Option<f64>) -> Result<(f64, Option<f64>), String> {
    let fit = |n: f64| if r.whole { n.round() } else { (n * 100.0).round() / 100.0 };
    let exact = match wanted(to)? {
        Wanted::Share(percent) => match r.unit {
            Some(unit) => Wanted::Exact(unit * percent / 100.0),
            None => return Err(format!("{name} is not a percentage. Give a number from {} to {}", number(r.min), number(r.max))),
        },
        other => other,
    };
    match exact {
        Wanted::Share(_) => unreachable!("turned into an exact number above"),
        Wanted::Exact(n) => {
            if n < r.min || n > r.max || (r.whole && n.fract() != 0.0) {
                let whole = if r.whole { "whole " } else { "" };
                return Err(format!("{name} takes a {whole}number from {} to {}", number(r.min), number(r.max)));
            }
            Ok((fit(n), None))
        }
        Wanted::Move { up, amount } => {
            let old = now().ok_or(format!("Makase could not read the current value of {name}. Give an exact number"))?;
            let by = match amount {
                Amount::Step => r.step,
                Amount::By(n) => n,
                Amount::Percent(p) => match r.unit {
                    Some(unit) => unit * p / 100.0,
                    None if old == 0.0 => return Err(format!("{name} is 0 now, so a percentage of it is nothing. Give an exact number")),
                    None => {
                        let by = old.abs() * p / 100.0;
                        if r.whole {
                            by.max(1.0)
                        } else {
                            by
                        }
                    }
                },
            };
            if by <= 0.0 {
                return Err(format!("`{to}` would change nothing"));
            }
            let new = fit((if up { old + by } else { old - by }).clamp(r.min, r.max));
            if (new - old).abs() < 0.005 {
                return Err(format!("{name} is already at its {}, {}", if up { "highest" } else { "lowest" }, number(old)));
            }
            Ok((new, Some(old)))
        }
    }
}

fn seconds(to: &str) -> Option<i64> {
    let (digits, unit) = to.split_at(to.len().checked_sub(1)?);
    let n: i64 = digits.parse().ok().filter(|n| *n > 0 && digits.len() <= 4)?;
    match unit {
        "s" => Some(n),
        "m" => Some(n * 60),
        "h" => Some(n * 3600),
        _ => None,
    }
}

fn spoken(secs: i64) -> String {
    let plural = |n: i64, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    if secs % 3600 == 0 {
        plural(secs / 3600, "hour")
    } else if secs % 60 == 0 {
        plural(secs / 60, "minute")
    } else {
        plural(secs, "second")
    }
}

fn color(to: &str) -> Option<String> {
    if let Some(hex) = to.strip_prefix('#') {
        return (hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit())).then(|| hex.to_ascii_lowercase());
    }
    COLORS.iter().find(|(name, _)| *name == to).map(|(_, hex)| hex.to_string())
}

fn percent(text: &str) -> Option<i64> {
    let n: i64 = text.strip_suffix('%')?.parse().ok()?;
    (0..=100).contains(&n).then_some(n)
}

/// Checks a value's shape and range without looking at the machine. The
/// training rows are held to this, and so is every reply before planning.
pub fn check(setting: &Setting, to: &str) -> Result<(), String> {
    let resets = matches!(setting.store, Store::Hypr { .. } | Store::ThemeColor(_));
    if to == "reset" {
        return if resets {
            Ok(())
        } else {
            Err(format!("{} has no reset. Give it a value", setting.name))
        };
    }
    let bad = || format!("`{to}` is not a value for {}", setting.name);
    match &setting.kind {
        Kind::Int { .. } | Kind::Float { .. } => {
            let r = range(&setting.kind).unwrap();
            // A stand-in current value: only the shape and an exact number's range matter here.
            target(setting.name, &r, to, &|| Some((r.min + r.max) / 2.0)).map(|_| ())
        }
        Kind::Bool => ["on", "off", "toggle"].contains(&to).then_some(()).ok_or_else(bad),
        Kind::Choice(choices) => choices.iter().any(|(word, _)| *word == to).then_some(()).ok_or_else(bad),
        Kind::Color => color(to).map(|_| ()).ok_or_else(bad),
        Kind::Layouts => {
            let word = to.strip_prefix(['+', '-']).unwrap_or(to);
            LAYOUTS.iter().any(|(name, _, _)| *name == word).then_some(()).ok_or_else(bad)
        }
        Kind::Seconds { min, max } => match seconds(to) {
            Some(n) if (*min..=*max).contains(&n) => Ok(()),
            Some(_) => Err(format!("{} takes {} to {}", setting.name, spoken(*min), spoken(*max))),
            None => Err(bad()),
        },
        Kind::Percent => {
            let moved = to.strip_prefix("up ").or_else(|| to.strip_prefix("down "));
            let known = percent(moved.unwrap_or(to)).filter(|n| moved.is_none() || *n > 0);
            known
                .map(|_| ())
                .ok_or_else(|| format!("{} takes 0% to 100%, and `{to}` is not in that range", setting.name))
        }
    }
}

/// What `hyprctl getoption <option> -j` reports, whichever field it uses.
fn hypr_value(sys: &dyn System, option: &str) -> Option<serde_json::Value> {
    let out = sys.run("hyprctl", &words(&["getoption", option, "-j"])).ok().filter(|o| o.ok)?;
    let json: serde_json::Value = serde_json::from_str(&out.stdout).ok()?;
    json.as_object()?
        .iter()
        .find(|(name, _)| !matches!(name.as_str(), "option" | "set"))
        .map(|(_, value)| value.clone())
}

fn hypr_number(sys: &dyn System, option: &str) -> Option<f64> {
    match hypr_value(sys, option)? {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::Bool(b) => Some(f64::from(u8::from(b))),
        // Gaps come back as four numbers, one per side.
        serde_json::Value::String(s) => s.split_whitespace().next()?.parse().ok(),
        _ => None,
    }
}

fn hypr_text(sys: &dyn System, option: &str) -> Option<String> {
    match hypr_value(sys, option)? {
        serde_json::Value::String(s) => Some(s),
        _ => None,
    }
}

/// How a setting is now, in the words a plan would use. `None` when it cannot
/// be read, or has a value Makase has no word for.
pub fn now(setting: &Setting, sys: &dyn System, paths: &Paths) -> Option<String> {
    match (&setting.store, &setting.kind) {
        (Store::Hypr { option, .. }, Kind::Bool) => hypr_number(sys, option).map(|on| if on == 0.0 { "off" } else { "on" }.into()),
        (Store::Hypr { option, .. }, Kind::Int { .. } | Kind::Float { .. }) => hypr_number(sys, option).map(number),
        (Store::Hypr { option, .. }, Kind::Choice(choices)) => {
            let stored = match hypr_value(sys, option)? {
                serde_json::Value::String(text) => lua_string(&text),
                serde_json::Value::Bool(on) => u8::from(on).to_string(),
                other => number(other.as_f64()?),
            };
            choices.iter().find(|(_, value)| *value == stored).map(|(word, _)| word.replace('_', " "))
        }
        (Store::Hypr { option, .. }, Kind::Color) => {
            // `ffcba6f7 0deg`, with how solid it is in front.
            let text = hypr_text(sys, option)?;
            let hex = text.split(|c: char| !c.is_ascii_hexdigit()).find(|part| part.len() == 8)?;
            Some(format!("#{}", &hex[2..]))
        }
        (Store::Xkb, Kind::Choice(choices)) => {
            let tokens = options_now(sys, &file(paths, File::Input)).ok()?;
            let held = choices.iter().find(|(_, token)| !token.is_empty() && tokens.iter().any(|t| t == token));
            held.or_else(|| choices.iter().find(|(_, token)| token.is_empty())).map(|(word, _)| word.replace('_', " "))
        }
        (Store::Layout, _) => {
            let layouts = hypr_text(sys, "input:kb_layout").filter(|text| !text.is_empty())?;
            let variants = hypr_text(sys, "input:kb_variant").unwrap_or_default();
            let mut variants = variants.split(',').map(str::trim);
            let named = layouts.split(',').map(|layout| match variants.next().filter(|variant| !variant.is_empty()) {
                Some(variant) => format!("{} ({variant})", layout.trim()),
                None => layout.trim().to_string(),
            });
            Some(named.collect::<Vec<_>>().join(", "))
        }
        (Store::Volume, _) => volume_now(sys).map(|level| format!("{level}%")),
        _ => None,
    }
}

/// What a program answers, or nothing when it fails.
fn read(sys: &dyn System, program: &str, args: &[&str]) -> Option<String> {
    sys.ask(program, &words(args)).ok().filter(|out| out.ok).map(|out| out.stdout)
}

/// The level of the output Omarchy's own volume command moves. With a filter
/// in front of the speakers that is not the one `wpctl` tells of, so `wpctl`
/// is asked only when the other way gives nothing.
fn volume_now(sys: &dyn System) -> Option<i64> {
    volume_of(&channels(sys), sys)
}

fn volume_of(channels: &[i64], sys: &dyn System) -> Option<i64> {
    channels.iter().copied().max().or_else(|| {
        let out = read(sys, "wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"])?;
        let level: f64 = out.strip_prefix("Volume:")?.split_whitespace().next()?.parse().ok()?;
        Some((level * 100.0).round() as i64)
    })
}

/// The level of each channel of that output, read the way the command does it.
/// Empty when that does not work.
fn channels(sys: &dyn System) -> Vec<i64> {
    let levels = || {
        let sink = read(sys, "omarchy", &["audio", "output", "sink"])?;
        let sink = sink.trim();
        if sink.is_empty() || sink.starts_with('-') || sink.contains(char::is_whitespace) {
            return None;
        }
        let levels = read(sys, "env", &["LC_ALL=C", "pactl", "get-sink-volume", sink])?;
        let levels = levels.lines().next()?.strip_prefix("Volume:")?.split_whitespace();
        Some(levels.filter_map(|word| word.strip_suffix('%')?.parse().ok()).collect())
    };
    levels().unwrap_or_default()
}

fn volume(change: String) -> Vec<String> {
    words(&["audio", "output", "volume", &change])
}

/// What takes back one step of Omarchy's own, `raise` or `lower`. Each goes by 5
/// and stops at 0 and at 100. `None` for anything else, and when the level
/// cannot be read.
pub fn volume_step_back(step: &str, sys: &dyn System) -> Option<Vec<String>> {
    let by = match step {
        "raise" => 5,
        "lower" => -5,
        _ => return None,
    };
    let now = volume_now(sys)?;
    Some(volume(format!("{:+}", now - (now + by).clamp(0, 100))))
}

/// Sets the volume to `level` without knowing where it is. The command only
/// moves it by an amount. Down by 100 gets to 0 unless it was above 100, and
/// up from there to the level.
fn volume_over_zero(level: i64) -> Vec<Vec<String>> {
    let mut run = vec![volume("-100".into())];
    if level > 0 {
        run.push(volume(format!("+{level}")));
    }
    run
}

pub fn volume_to(level: i64, sys: &dyn System) -> Vec<Vec<String>> {
    volume_from(&channels(sys), level, sys)
}

/// Sets the volume to `level` in one move when it is sure where the command
/// starts from. The sound stays on that way, and left and right keep their
/// balance.
fn volume_from(channels: &[i64], level: i64, sys: &dyn System) -> Vec<Vec<String>> {
    let Some(from) = channels.iter().copied().max() else {
        return volume_over_zero(level);
    };
    // Omarchy goes by the loudest channel since 4.6. Before that it went by the
    // first, and made them all even.
    if channels[0] != from && !omarchy_since(4, 6, sys) {
        return volume_over_zero(level);
    }
    vec![volume(format!("{:+}", level - from))]
}

/// The level that two commands in a row set, whatever it was before.
pub fn volume_set_by(first: &[String], then: &[String]) -> Option<i64> {
    let level = then.last()?.strip_prefix('+')?.parse().ok()?;
    (*first == volume("-100".into()) && *then == volume(format!("+{level}"))).then_some(level)
}

/// A checkout of Omarchy tells no version, and counts as older.
fn omarchy_since(major: u32, minor: u32, sys: &dyn System) -> bool {
    let version = read(sys, "omarchy", &["version"]).unwrap_or_default();
    let mut parts = version.trim().split('.').map(|part| part.parse::<u32>().ok());
    matches!((parts.next().flatten(), parts.next().flatten()), (Some(a), Some(b)) if (a, b) >= (major, minor))
}

fn file(paths: &Paths, file: File) -> PathBuf {
    paths.hypr_dir.join(match file {
        File::Input => "input.lua",
        File::Look => "looknfeel.lua",
    })
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The line Makase wrote earlier for `marker`, without the marker.
fn marked(path: &std::path::Path, marker: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let line = &text[crate::lua::marked(&text, marker, None)?];
    line.trim_end().strip_suffix(marker).map(|line| line.trim().to_string())
}

/// The text between `name = "` and the next quote.
fn quoted(line: &str, name: &str) -> Option<String> {
    let rest = &line[line.find(&format!("{name} = \""))? + name.len() + 4..];
    Some(rest[..rest.find('"')?].to_string())
}

/// `hl.config({ a = { b = value } })` for the key `a.b`.
fn config_line(key: &str, value: &str) -> String {
    let parts: Vec<&str> = key.split('.').collect();
    let mut out = format!("{} = {value}", parts[parts.len() - 1]);
    for part in parts[..parts.len() - 1].iter().rev() {
        out = format!("{part} = {{ {out} }}");
    }
    format!("hl.config({{ {out} }})")
}

pub fn mark(key: &str) -> String {
    format!("-- makase:set:{key}")
}

fn lines(path: PathBuf, marker: String, line: Option<String>) -> Edit {
    Edit::Lines(vec![LineEdit {
        path,
        marker: marker.clone(),
        line: line.map(|l| format!("{l} {marker}")),
        ..Default::default()
    }])
}

fn word_for<'a>(choices: &'a [(&'a str, &'a str)], to: &str) -> Result<&'a str, String> {
    choices
        .iter()
        .find(|(word, _)| *word == to)
        .map(|(_, stored)| *stored)
        .ok_or(format!("`{to}` is not one of the choices"))
}

fn options_now(sys: &dyn System, path: &std::path::Path) -> Result<Vec<String>, String> {
    let text = marked(path, OPTIONS_MARK)
        .and_then(|line| quoted(&line, "kb_options"))
        .or_else(|| hypr_text(sys, "input:kb_options"))
        .ok_or("Makase could not read the current keyboard options")?;
    Ok(text.split(',').map(str::trim).filter(|t| !t.is_empty()).map(String::from).collect())
}

fn options_edit(path: &std::path::Path, tokens: &[String]) -> LineEdit {
    let tokens = if tokens.is_empty() { vec![DEFAULT_OPTIONS.to_string()] } else { tokens.to_vec() };
    LineEdit {
        path: path.to_path_buf(),
        marker: OPTIONS_MARK.into(),
        line: Some(format!("{} {OPTIONS_MARK}", config_line("input.kb_options", &lua_string(&tokens.join(","))))),
        ..Default::default()
    }
}

fn clock_format(part: Clock, stored: &str, old: &str) -> Result<String, String> {
    let half = [" AP", " ap"].into_iter().find(|half| old.contains(half));
    let secs = old.contains(":ss");
    let bare = old.replace(half.unwrap_or(" AP"), "").replace("hh:mm", "h:mm");
    let to_12 = |f: &str| {
        let time = if f.contains(":mm:ss") { "h:mm:ss" } else { "h:mm" };
        f.replace("HH:mm", "h:mm").replace(time, &format!("{time}{}", half.unwrap_or(" AP")))
    };
    let with_secs = |f: &str| if f.contains(":ss") { f.to_string() } else { f.replace(":mm", ":mm:ss") };
    // Qt takes any other `a` for AM or PM as well, except between quotes.
    let is_half_odd = bare.split('\'').step_by(2).any(|text| text.contains(['a', 'A']));
    let is_odd = bare.matches(":mm").count() > 1 || is_half_odd;
    let has_time = old.contains("HH:mm") || bare.contains("h:mm");
    if part != Clock::Style && !has_time || part == Clock::Hours && is_odd {
        return Err("the clock has a format of its own, so Makase will not guess how to change it".into());
    }
    Ok(match part {
        Clock::Hours if half.is_some() == (stored == "12") => old.to_string(),
        Clock::Hours if stored == "12" => to_12(&bare),
        Clock::Hours => bare.replace("h:mm", "HH:mm"),
        Clock::Seconds if stored == "on" => with_secs(old),
        Clock::Seconds => old.replace(":ss", ""),
        Clock::Style => {
            let mut format = stored.to_string();
            if secs {
                format = with_secs(&format);
            }
            if half.is_some() || is_half_odd {
                format = to_12(&format);
            }
            format
        }
    })
}

fn theme_colors_file(paths: &Paths) -> PathBuf {
    paths.omarchy_state.join("current/theme/colors.toml")
}

/// The value of `key` in a theme's `colors.toml`, as `#rrggbb` in lower case.
fn theme_color_in(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let value = line.trim().strip_prefix(key)?.trim_start().strip_prefix('=')?.trim();
        let hex = value.strip_prefix('"')?.split('"').next()?.strip_prefix('#')?;
        (hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit())).then(|| format!("#{}", hex.to_ascii_lowercase()))
    })
}

/// The file `omarchy theme color-set reset` copies back: the colors the
/// theme in use came with.
fn theme_own_colors(paths: &Paths) -> Option<String> {
    let name = std::fs::read_to_string(paths.omarchy_state.join("current/theme.name")).ok()?;
    let root = crate::system::env("OMARCHY_PATH").map(PathBuf::from).unwrap_or_else(|| "/usr/share/omarchy".into());
    std::fs::read_to_string(root.join("themes").join(name.trim()).join("colors.toml")).ok()
}

/// The colors a reset is about to lose, each with the value to put back.
/// A reset copies the whole file, so undo has to restore every color that
/// differs from the theme's own. When that file cannot be read, every color
/// in use is put back, which comes to the same desktop.
fn colors_a_reset_loses(now: &str, own: Option<&str>) -> Vec<(&'static str, String)> {
    THEME_KEYS
        .iter()
        .filter_map(|key| Some((*key, theme_color_in(now, key)?)))
        .filter(|(key, value)| own.is_none_or(|own| theme_color_in(own, key).as_ref() != Some(value)))
        .collect()
}

fn theme_color_set(key: &str, value: &str) -> Vec<String> {
    words(&["theme", "color-set", key, value])
}

fn plan_theme_color(name: &str, key: &str, to: &str, paths: &Paths) -> Result<Change, String> {
    let now = std::fs::read_to_string(theme_colors_file(paths)).map_err(|_| "Makase could not read the colors of the theme in use")?;
    if to == "reset" {
        let own = theme_own_colors(paths);
        let lost = colors_a_reset_loses(&now, own.as_deref());
        if own.is_some() && lost.is_empty() {
            return Err("The theme has its own colors already, so there is nothing to reset".into());
        }
        return Ok(Change {
            summary: "Theme colors: back to the theme's own".into(),
            detail: "omarchy theme color-set reset".into(),
            edit: Edit::Run {
                run: vec![words(&["theme", "color-set", "reset"])],
                undo: lost.iter().map(|(key, value)| theme_color_set(key, value)).collect(),
            },
        });
    }
    let shown = format!("#{}", color(to).ok_or("that is not a color Makase knows")?);
    let old = theme_color_in(&now, key);
    Ok(Change {
        summary: match &old {
            Some(old) => format!("{name}: {old} to {shown}"),
            None => format!("{name}: {shown}"),
        },
        detail: format!("omarchy theme color-set {key} {shown}"),
        edit: Edit::Run {
            run: vec![theme_color_set(key, &shown)],
            undo: old.iter().map(|old| theme_color_set(key, old)).collect(),
        },
    })
}

/// A color by name or as `#rrggbb`, in the form a theme color is planned from.
pub fn resolve_color(word: &str) -> Option<String> {
    let word = word.trim().to_ascii_lowercase();
    if word.starts_with('#') {
        return color(&word).map(|hex| format!("#{hex}"));
    }
    COLORS.iter().chain(EXTRA_COLORS).find(|(name, _)| *name == word).map(|(_, hex)| format!("#{hex}"))
}

/// The setting behind a name a person gives a theme color, such as `bg`.
pub fn theme_color_named(name: &str) -> Option<&'static Setting> {
    find(match name.to_ascii_lowercase().as_str() {
        "accent" | "border" => "theme.color.accent",
        "background" | "bg" => "theme.color.background",
        "foreground" | "fg" | "text" => "theme.color.foreground",
        "selection" | "highlight" => "theme.color.selection",
        "muted" | "inactive" => "theme.color.muted",
        _ => return None,
    })
}

/// What `/colors` shows: each theme color Makase changes and its value now.
pub fn theme_color_summary(paths: &Paths) -> String {
    let now = std::fs::read_to_string(theme_colors_file(paths)).unwrap_or_default();
    let uses = [
        ("accent", "borders, focus rings and highlights"),
        ("background", "windows and the terminal"),
        ("foreground", "text"),
        ("selection", "selected text"),
        ("muted", "inactive parts"),
    ];
    let mut lines = vec!["Theme colors".to_string()];
    for (key, used_for) in uses {
        let value = theme_color_in(&now, key).unwrap_or_else(|| "not set".into());
        lines.push(format!("{key} {value}  {used_for}"));
    }
    lines.push("/color <name> <color> changes one, such as /color accent purple or /color accent #9933ff.".into());
    lines.push("/color reset puts the theme's own colors back.".into());
    lines.join("\n")
}

/// A request for a theme color in plain words, such as "change the accent
/// color to purple", "make the background #0d1117" or "reset theme colors".
/// Returns the setting and its value, or `None` for a theme switch and
/// anything else the model should read. Only asked on Omarchy A.
pub fn parse_theme_color_request(request: &str, themes: &[String]) -> Option<(&'static str, String)> {
    let lower = request.to_ascii_lowercase();
    let tokens: Vec<&str> = lower
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | '"' | '\'' | '(' | ')')))
        .filter(|w| !w.is_empty())
        .collect();
    let has = |word: &str| tokens.contains(&word);
    if tokens.is_empty() || ["night", "wallpaper", "photo", "picture", "image", "icon", "icons"].iter().any(|word| has(word)) {
        return None;
    }

    let speaks_of_color = ["color", "colour", "colors", "colours", "palette"].iter().any(|word| has(word));
    let named = if has("background") || has("bg") {
        Some("theme.color.background")
    } else if has("foreground") || has("fg") || has("text") {
        Some("theme.color.foreground")
    } else if has("selection") || has("highlight") {
        Some("theme.color.selection")
    } else if has("muted") || has("inactive") {
        Some("theme.color.muted")
    } else if has("accent") || has("border") || has("borders") {
        Some("theme.color.accent")
    } else {
        None
    };

    // With no color named, the request has to speak of colors and of a
    // change, and must not name an installed theme. Then it is the accent.
    let target = match named {
        Some(target) => target,
        None => {
            let asks_for_change = ["theme", "change", "make", "set", "turn", "reset", "restore"].iter().any(|word| has(word));
            if !speaks_of_color || !asks_for_change || themes.iter().any(|theme| lower.contains(&theme.to_ascii_lowercase())) {
                return None;
            }
            "theme.color.accent"
        }
    };

    // A reset puts every color back, so it has to speak of colors. "Reset
    // the text size" is not one.
    if ["reset", "restore", "original", "default"].iter().any(|word| has(word)) {
        return speaks_of_color.then(|| (target, "reset".into()));
    }
    let hex = tokens.iter().find(|token| token.starts_with('#')).and_then(|token| resolve_color(token));
    hex.or_else(|| tokens.iter().find_map(|token| resolve_color(token))).map(|value| (target, value))
}

/// Works out the change for `to`, reading the machine where the value depends
/// on what is set now. Nothing is written here.
pub fn plan(setting: &Setting, to: &str, sys: &dyn System, paths: &Paths) -> Result<Change, String> {
    check(setting, to)?;
    let name = setting.name;
    match &setting.store {
        Store::Hypr { file: which, option } => {
            let path = file(paths, *which);
            let marker = mark(setting.key);
            if to == "reset" {
                if marked(&path, &marker).is_none() {
                    return Err(format!("Makase has not changed {name}, so there is nothing to reset"));
                }
                return Ok(Change {
                    summary: format!("{name}: back to what it was before Makase set it"),
                    detail: format!("{}: remove the {} line", file_name(&path), setting.key),
                    edit: lines(path, marker, None),
                });
            }
            let (value, shown, old) = match &setting.kind {
                Kind::Int { .. } | Kind::Float { .. } => {
                    let r = range(&setting.kind).unwrap();
                    let (new, old) = target(name, &r, to, &|| hypr_number(sys, option))?;
                    (number(new), number(new), old.map(number))
                }
                Kind::Bool => {
                    let on = match to {
                        "on" => true,
                        "off" => false,
                        _ => hypr_number(sys, option).ok_or(format!("Makase could not read whether {name} is on. Say on or off"))? == 0.0,
                    };
                    (on.to_string(), if on { "on" } else { "off" }.to_string(), None)
                }
                Kind::Choice(choices) => (word_for(choices, to)?.to_string(), to.to_string(), None),
                Kind::Color => {
                    let hex = color(to).ok_or("that is not a color Makase knows")?;
                    (lua_string(&format!("rgb({hex})")), format!("#{hex}"), None)
                }
                _ => return Err(format!("{name} cannot be set this way")),
            };
            let line = config_line(setting.key, &value);
            Ok(Change {
                summary: match old {
                    Some(old) => format!("{name}: {old} to {shown}"),
                    None => format!("{name}: {shown}"),
                },
                detail: format!("{}: {line}", file_name(&path)),
                edit: lines(path, marker, Some(line)),
            })
        }
        Store::Xkb => {
            let Kind::Choice(choices) = &setting.kind else {
                return Err(format!("{name} cannot be set this way"));
            };
            let token = word_for(choices, to)?;
            let path = file(paths, File::Input);
            let mut tokens = options_now(sys, &path)?;
            tokens.retain(|t| !choices.iter().any(|(_, owned)| owned == t));
            if !token.is_empty() {
                tokens.push(token.to_string());
            }
            let edit = options_edit(&path, &tokens);
            Ok(Change {
                summary: format!("{name}: {}", to.replace('_', " ")),
                detail: format!("input.lua: {}", edit.line.as_deref().unwrap_or("").trim_end_matches(OPTIONS_MARK).trim()),
                edit: Edit::Lines(vec![edit]),
            })
        }
        Store::Layout => {
            let path = file(paths, File::Input);
            let marker = mark(setting.key);
            let earlier = marked(&path, &marker);
            let read = |field: &str, option: &str| earlier.as_ref().and_then(|line| quoted(line, field)).or_else(|| hypr_text(sys, option));
            let layouts = read("kb_layout", "input:kb_layout").ok_or("Makase could not read the current keyboard layout")?;
            let variants = read("kb_variant", "input:kb_variant").unwrap_or_default();
            let mut pairs: Vec<(String, String)> = layouts.split(',').map(|l| (l.trim().to_string(), String::new())).filter(|(l, _)| !l.is_empty()).collect();
            for (pair, variant) in pairs.iter_mut().zip(variants.split(',')) {
                pair.1 = variant.trim().to_string();
            }
            let word = to.strip_prefix(['+', '-']).unwrap_or(to);
            let (_, layout, variant) = LAYOUTS.iter().find(|(name, _, _)| *name == word).ok_or(format!("`{word}` is not a layout Makase knows"))?;
            let wanted = (layout.to_string(), variant.to_string());
            if to.starts_with('-') {
                if !pairs.contains(&wanted) {
                    return Err(format!("the {word} layout is not in use"));
                }
                pairs.retain(|p| *p != wanted);
                if pairs.is_empty() {
                    return Err("that is the only layout, so it stays".into());
                }
            } else if to.starts_with('+') {
                if pairs.contains(&wanted) {
                    return Err(format!("the {word} layout is already there"));
                }
                pairs.push(wanted);
            } else {
                pairs = vec![wanted];
            }
            let mut note = String::new();
            if NOT_LATIN.contains(&pairs[0].0.as_str()) {
                pairs.retain(|(l, _)| l != "us");
                pairs.insert(0, ("us".into(), String::new()));
                note = ". US stays first so keybindings keep working".into();
            }
            let join = |pick: fn(&(String, String)) -> &String| pairs.iter().map(pick).cloned().collect::<Vec<_>>().join(",");
            let line = format!(
                "hl.config({{ input = {{ kb_layout = {}, kb_variant = {} }} }})",
                lua_string(&join(|p| &p.0)),
                lua_string(&join(|p| &p.1))
            );
            let mut edits = vec![LineEdit {
                path: path.clone(),
                marker: marker.clone(),
                line: Some(format!("{line} {marker}")),
                ..Default::default()
            }];
            if pairs.len() > 1 {
                let mut tokens = options_now(sys, &path)?;
                if !tokens.iter().any(|t| t.starts_with("grp:")) {
                    tokens.push("grp:alts_toggle".into());
                    edits.push(options_edit(&path, &tokens));
                    note.push_str(". Both Alt keys together switch layout");
                }
            }
            let names: Vec<String> = pairs.iter().map(|(l, v)| if v.is_empty() { l.clone() } else { format!("{l} ({v})") }).collect();
            Ok(Change {
                summary: format!("{name}: {}{note}", names.join(", ")),
                detail: format!("input.lua: {line}"),
                edit: Edit::Lines(edits),
            })
        }
        Store::Gesture => {
            let path = file(paths, File::Input);
            let marker = mark(setting.key);
            if to == "off" {
                if marked(&path, &marker).is_none() {
                    return Err(format!("Makase did not turn {name} on, so it cannot turn it off"));
                }
                return Ok(Change {
                    summary: format!("{name}: off"),
                    detail: "input.lua: remove the gesture line".into(),
                    edit: lines(path, marker, None),
                });
            }
            let line = format!("hl.gesture({{ fingers = {to}, direction = \"horizontal\", action = \"workspace\" }})");
            Ok(Change {
                summary: format!("{name}: {to} fingers"),
                detail: format!("input.lua: {line}"),
                edit: lines(path, marker, Some(line)),
            })
        }
        Store::Shell(keys) => {
            let secs = seconds(to).ok_or("that is not a length of time")?;
            Ok(Change {
                summary: format!("{name} {}", spoken(secs)),
                detail: format!("shell.json: {} = {secs}", keys.join(".")),
                edit: Edit::Json {
                    path: paths.shell_json(),
                    keys: keys.iter().map(|k| k.to_string()).collect(),
                    value: serde_json::json!(secs),
                },
            })
        }
        Store::Clock(part) => {
            let Kind::Choice(choices) = &setting.kind else {
                return Err(format!("{name} cannot be set this way"));
            };
            let stored = word_for(choices, to)?;
            let get = words(&["bar", "get", "omarchy.clock", "format"]);
            let old = sys
                .run("omarchy", &get)
                .ok()
                .filter(|o| o.ok)
                .map(|o| o.stdout.trim_end_matches('\n').to_string())
                .filter(|f| !f.is_empty())
                .ok_or("Makase could not read the clock's format")?;
            let new = clock_format(*part, stored, &old)?;
            if new == old {
                return Err("the clock already looks like that".into());
            }
            let set = |format: &str| vec!["bar".to_string(), "set".into(), "omarchy.clock".into(), "format".into(), format.to_string()];
            Ok(Change {
                summary: format!("{name}: {}", if *part == Clock::Hours { format!("{to}-hour") } else { to.to_string() }),
                detail: format!("omarchy bar set omarchy.clock format \"{new}\""),
                edit: Edit::Run {
                    run: vec![set(&new)],
                    undo: vec![set(&old)],
                },
            })
        }
        Store::ThemeColor(key) => plan_theme_color(name, key, to, paths),
        Store::Volume => {
            let moved = to.strip_prefix("up ").map(|p| (true, p)).or_else(|| to.strip_prefix("down ").map(|p| (false, p)));
            if let Some((up, amount)) = moved {
                let n = percent(amount).ok_or("that is not a percentage")?;
                let there = if up { n } else { -n };
                // The command stops at 0 and at 100, so the way back is as far
                // as the volume moved.
                let back = volume_now(sys).map_or(-there, |old| old - if up { (old + n).min(100) } else { (old - n).max(0) });
                return Ok(Change {
                    summary: format!("{name}: {} by {n}%", if up { "up" } else { "down" }),
                    detail: format!("omarchy audio output volume {there:+}"),
                    edit: Edit::Run {
                        run: vec![volume(format!("{there:+}"))],
                        undo: vec![volume(format!("{back:+}"))],
                    },
                });
            }
            let n = percent(to).ok_or("that is not a percentage")?;
            let channels = channels(sys);
            let old = volume_of(&channels, sys).map(|level| level.clamp(0, 100));
            let run = volume_from(&channels, n, sys);
            Ok(Change {
                summary: match old {
                    Some(old) => format!("{name}: {old}% to {n}%"),
                    None => format!("{name}: {n}%"),
                },
                detail: run.iter().map(|argv| format!("omarchy {}", argv.join(" "))).collect::<Vec<_>>().join(", then "),
                edit: Edit::Run {
                    run,
                    // The volume can move again before the undo, so that finds
                    // its own way to this level.
                    undo: old.map(volume_over_zero).unwrap_or_default(),
                },
            })
        }
    }
}

/// The table as JSON, for the grammar's twin in the training scripts.
pub fn export() -> serde_json::Value {
    use serde_json::json;
    let settings: Vec<serde_json::Value> = SETTINGS
        .iter()
        .map(|s| {
            let kind = match &s.kind {
                Kind::Int { min, max, step } => json!({ "kind": "int", "min": min, "max": max, "step": step }),
                Kind::Float { min, max, step, unit } => json!({ "kind": "float", "min": min, "max": max, "step": step, "unit": unit }),
                Kind::Bool => json!({ "kind": "bool" }),
                Kind::Choice(choices) => json!({ "kind": "choice", "words": choices.iter().map(|(w, _)| *w).collect::<Vec<_>>() }),
                Kind::Color => json!({ "kind": "color" }),
                Kind::Layouts => json!({ "kind": "layouts" }),
                Kind::Seconds { min, max } => json!({ "kind": "seconds", "min": min, "max": max }),
                Kind::Percent => json!({ "kind": "percent" }),
            };
            json!({ "key": s.key, "name": s.name, "value": kind, "reset": matches!(s.store, Store::Hypr { .. }), "tier": s.tier })
        })
        .collect();
    json!({
        "settings": settings,
        "colors": COLORS.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        "layouts": LAYOUTS.iter().map(|(name, _, _)| *name).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::{temp_paths, FakeSystem};

    fn change(key: &str, to: &str, sys: &FakeSystem, paths: &Paths) -> Result<Change, String> {
        plan(find(key).unwrap(), to, sys, paths)
    }

    fn line_of(change: &Change) -> String {
        match &change.edit {
            Edit::Lines(edits) => edits[0].line.clone().unwrap_or_default(),
            other => panic!("expected a line edit, got {other:?}"),
        }
    }

    /// Omarchy A: no Hyprland config, and a theme in use with its colors file.
    fn theme_in_use(paths: &Paths, colors: &str) {
        let dir = paths.omarchy_state.join("current/theme");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("colors.toml"), colors).unwrap();
    }

    #[test]
    fn theme_colors_are_planned_with_the_value_to_put_back() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        theme_in_use(
            &paths,
            "# Cosmos.\nmode = \"dark\"\naccent = \"#C2AAF4\"\ndark_background = \"#0c0b12\"\nbackground = \"#100f17\"\n",
        );

        let c = change("theme.color.accent", "purple", &sys, &paths).unwrap();
        assert_eq!(c.summary, "Theme accent color: #c2aaf4 to #9933ff");
        assert_eq!(c.detail, "omarchy theme color-set accent #9933ff");
        assert_eq!(
            c.edit,
            Edit::Run {
                run: vec![words(&["theme", "color-set", "accent", "#9933ff"])],
                undo: vec![words(&["theme", "color-set", "accent", "#c2aaf4"])],
            }
        );
        // `background`, and not the `dark_background` line above it.
        let c = change("theme.color.background", "#0D1117", &sys, &paths).unwrap();
        assert_eq!(c.summary, "Theme background color: #100f17 to #0d1117");
        // A color the file lacks is set, and there is nothing to put back.
        let c = change("theme.color.muted", "red", &sys, &paths).unwrap();
        assert_eq!(c.summary, "Theme muted color: #ff0000");
        assert!(matches!(c.edit, Edit::Run { ref undo, .. } if undo.is_empty()));

        assert!(change("theme.color.accent", "reddish", &sys, &paths).is_err());
        // With no theme in use there is no color to change.
        assert!(change("theme.color.accent", "red", &sys, &temp_paths()).is_err());
        // Planning reads a file. It runs nothing.
        assert!(sys.calls.borrow().is_empty());
        // The model's settings do not include these.
        assert!(SETTINGS.iter().all(|setting| !is_theme_color(setting)));
    }

    #[test]
    fn a_theme_color_reset_is_undone_color_by_color() {
        let now = "accent = \"#9933ff\"\nbackground = \"#100f17\"\nmuted = \"#111111\"\nmode = \"dark\"\n";
        let own = "accent = \"#c2aaf4\"\nbackground = \"#100f17\"\nmuted = \"#9993ad\"\n";
        assert_eq!(
            colors_a_reset_loses(now, Some(own)),
            vec![("accent", "#9933ff".to_string()), ("muted", "#111111".to_string())]
        );
        assert!(colors_a_reset_loses(own, Some(own)).is_empty());
        // With the theme's own file out of reach, every color is put back.
        assert_eq!(colors_a_reset_loses(now, None).len(), 3);

        let (sys, paths) = (FakeSystem::default(), temp_paths());
        theme_in_use(&paths, now);
        let c = change("theme.color.accent", "reset", &sys, &paths).unwrap();
        assert_eq!(c.summary, "Theme colors: back to the theme's own");
        assert_eq!(c.detail, "omarchy theme color-set reset");
        let Edit::Run { run, undo } = c.edit else { panic!("a reset runs a command") };
        assert_eq!(run, vec![words(&["theme", "color-set", "reset"])]);
        assert_eq!(undo.len(), 3);
        assert_eq!(undo[0], words(&["theme", "color-set", "accent", "#9933ff"]));
    }

    #[test]
    fn theme_color_requests_are_read_in_plain_words() {
        let themes: Vec<String> = ["cosmos", "nord", "tokyo-night"].map(String::from).to_vec();
        let ask = |request: &str| parse_theme_color_request(request, &themes);
        let is = |key: &'static str, to: &str| Some((key, to.to_string()));
        assert_eq!(ask("change the accent color to purple"), is("theme.color.accent", "#9933ff"));
        assert_eq!(ask("make the theme colour crimson"), is("theme.color.accent", "#dc143c"));
        assert_eq!(ask("make the border crimson"), is("theme.color.accent", "#dc143c"));
        assert_eq!(ask("set background to #0d1117"), is("theme.color.background", "#0d1117"));
        assert_eq!(ask("Make the background #0D1117."), is("theme.color.background", "#0d1117"));
        assert_eq!(ask("reset theme colors"), is("theme.color.accent", "reset"));
        for other in [
            "switch to nord",
            "change the color theme to nord",
            "next background",
            "enable night light",
            "set the background to sunset.jpg",
            "make the text bigger",
            "reset the text size",
            "",
        ] {
            assert_eq!(ask(other), None, "{other}");
        }
    }

    #[test]
    fn a_border_color_stands_for_a_theme_color_only_without_hyprland() {
        let paths = temp_paths();
        let border = find("general.col.active_border").unwrap();
        assert_eq!(theme_color_for(border, &paths).unwrap().key, "theme.color.accent");
        assert_eq!(theme_color_for(find("general.col.inactive_border").unwrap(), &paths).unwrap().key, "theme.color.muted");
        assert!(theme_color_for(find("general.gaps_in").unwrap(), &paths).is_none());
        assert!(theme_color_for(find("theme.color.accent").unwrap(), &paths).is_none());
        std::fs::write(paths.hypr_dir.join("looknfeel.lua"), "").unwrap();
        assert!(theme_color_for(border, &paths).is_none());
    }

    #[test]
    fn every_key_is_unique_and_plain() {
        for (i, a) in SETTINGS.iter().enumerate() {
            assert!(a.key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_'), "{}", a.key);
            for b in &SETTINGS[i + 1..] {
                assert_ne!(a.key, b.key);
            }
        }
    }

    #[test]
    fn pointer_speed_up_by_half_is_half_the_scale() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply(
            "hyprctl getoption input:sensitivity -j",
            r#"{"option": "input:sensitivity", "float": 0.000000, "set": true}"#,
        );
        let c = change("input.sensitivity", "up 50%", &sys, &paths).unwrap();
        assert_eq!(c.summary, "Pointer speed: 0 to 0.5");
        assert_eq!(line_of(&c), "hl.config({ input = { sensitivity = 0.5 } }) -- makase:set:input.sensitivity");
        assert_eq!(c.detail, "input.lua: hl.config({ input = { sensitivity = 0.5 } })");

        sys.reply("hyprctl getoption input:sensitivity -j", r#"{"option": "input:sensitivity", "float": 0.8, "set": true}"#);
        assert_eq!(change("input.sensitivity", "up 50%", &sys, &paths).unwrap().summary, "Pointer speed: 0.8 to 1");
        // A bare percentage is that share of the scale, with nothing to read.
        assert_eq!(
            change("decoration.active_opacity", "80%", &sys, &paths).unwrap().summary,
            "Opacity of the active window: 0.8"
        );
        assert!(change("decoration.active_opacity", "140%", &sys, &paths).is_err());
        assert!(change("general.gaps_in", "50%", &sys, &paths).unwrap_err().contains("not a percentage"));
        sys.reply("hyprctl getoption input:sensitivity -j", r#"{"option": "input:sensitivity", "float": 1.0, "set": true}"#);
        assert!(change("input.sensitivity", "up", &sys, &paths).unwrap_err().contains("already at its highest"));
    }

    #[test]
    fn a_percentage_of_a_size_is_of_the_size_now() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("hyprctl getoption general:gaps_in -j", r#"{"option": "general:gaps_in", "custom": "5 5 5 5", "set": true}"#);
        let c = change("general.gaps_in", "up 50%", &sys, &paths).unwrap();
        assert_eq!(c.summary, "Gaps between windows: 5 to 8");
        assert_eq!(line_of(&c), "hl.config({ general = { gaps_in = 8 } }) -- makase:set:general.gaps_in");
        assert_eq!(change("general.gaps_in", "down", &sys, &paths).unwrap().summary, "Gaps between windows: 5 to 3");
        assert_eq!(change("general.gaps_in", "down 4", &sys, &paths).unwrap().summary, "Gaps between windows: 5 to 1");
        assert_eq!(change("general.gaps_in", "12", &sys, &paths).unwrap().summary, "Gaps between windows: 12");
    }

    #[test]
    fn an_exact_number_needs_no_reading_and_must_be_in_range() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        assert!(change("general.gaps_in", "10", &sys, &paths).is_ok());
        assert!(sys.calls.borrow().is_empty());
        assert!(change("general.gaps_in", "400", &sys, &paths).unwrap_err().ends_with(" takes a whole number from 0 to 50"));
        assert_eq!(change("input.sensitivity", "4", &sys, &paths).unwrap_err(), "Pointer speed takes a number from -1 to 1");
        assert!(change("general.gaps_in", "2.5", &sys, &paths).is_err());
        assert!(change("input.sensitivity", "-0.4", &sys, &paths).is_ok());
        for bad in ["", "big", "up lots", "up 5 6", "10px", "up -3", "NaN"] {
            assert!(change("general.gaps_in", bad, &sys, &paths).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_relative_change_fails_plainly_when_the_value_cannot_be_read() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.fail("hyprctl getoption general:gaps_in -j", "no such option");
        assert!(change("general.gaps_in", "up", &sys, &paths).unwrap_err().contains("Give an exact number"));
    }

    #[test]
    fn switches_choices_and_colors_render_as_lua() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let c = change("input.touchpad.tap_to_click", "off", &sys, &paths).unwrap();
        assert_eq!(c.summary, "Tap to click: off");
        assert!(line_of(&c).starts_with("hl.config({ input = { touchpad = { tap_to_click = false } } })"));
        sys.reply("hyprctl getoption input:touchpad:natural_scroll -j", r#"{"option": "x", "int": 0, "set": false}"#);
        assert_eq!(
            change("input.touchpad.natural_scroll", "toggle", &sys, &paths).unwrap().summary,
            "Natural scrolling on the touchpad: on"
        );
        assert!(line_of(&change("input.accel_profile", "flat", &sys, &paths).unwrap()).contains("accel_profile = \"flat\""));
        assert!(line_of(&change("input.follow_mouse", "off", &sys, &paths).unwrap()).contains("follow_mouse = 0"));
        let c = change("general.col.active_border", "red", &sys, &paths).unwrap();
        assert!(
            line_of(&c).starts_with("hl.config({ general = { col = { active_border = \"rgb(ff0000)\" } } })"),
            "{}",
            line_of(&c)
        );
        assert!(line_of(&change("general.col.active_border", "#A1B2C3", &sys, &paths).unwrap()).contains("rgb(a1b2c3)"));
        assert!(change("general.col.active_border", "#12345", &sys, &paths).is_err());
        assert!(change("general.col.active_border", "reddish", &sys, &paths).is_err());
        assert!(change("misc.vrr", "sometimes", &sys, &paths).is_err());
    }

    #[test]
    fn reset_takes_out_only_a_line_makase_wrote() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        assert!(change("decoration.rounding", "reset", &sys, &paths).unwrap_err().contains("nothing to reset"));
        std::fs::write(
            paths.hypr_dir.join("looknfeel.lua"),
            "hl.config({ decoration = { rounding = 8 } }) -- makase:set:decoration.rounding\n",
        )
        .unwrap();
        let c = change("decoration.rounding", "reset", &sys, &paths).unwrap();
        assert_eq!(c.edit, lines(paths.hypr_dir.join("looknfeel.lua"), "-- makase:set:decoration.rounding".into(), None));
        assert!(change("idle.lock", "reset", &sys, &paths).is_err());
    }

    #[test]
    fn caps_lock_swaps_within_its_own_group_of_options() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply(
            "hyprctl getoption input:kb_options -j",
            r#"{"option": "input:kb_options", "str": "omarchy:shift_caps_compose,grp:alts_toggle", "set": true}"#,
        );
        let c = change("keyboard.caps_lock", "escape", &sys, &paths).unwrap();
        assert_eq!(c.summary, "Caps Lock: escape");
        assert_eq!(
            line_of(&c),
            "hl.config({ input = { kb_options = \"omarchy:shift_caps_compose,grp:alts_toggle,caps:escape\" } }) -- makase:set:input.kb_options"
        );
        // The next change builds on the line Makase wrote, not on hyprctl.
        std::fs::write(paths.hypr_dir.join("input.lua"), format!("{}\n", line_of(&c))).unwrap();
        let c = change("keyboard.caps_lock", "ctrl", &sys, &paths).unwrap();
        assert!(line_of(&c).contains("\"omarchy:shift_caps_compose,grp:alts_toggle,ctrl:nocaps\""), "{}", line_of(&c));
        let c = change("keyboard.swap_alt_super", "on", &sys, &paths).unwrap();
        assert!(line_of(&c).contains("grp:alts_toggle,caps:escape,altwin:swap_alt_win\""), "{}", line_of(&c));
        let c = change("keyboard.caps_lock", "default", &sys, &paths).unwrap();
        assert!(line_of(&c).contains("\"omarchy:shift_caps_compose,grp:alts_toggle\""), "{}", line_of(&c));
    }

    #[test]
    fn layouts_add_remove_and_replace() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("hyprctl getoption input:kb_layout -j", r#"{"option": "input:kb_layout", "str": "us", "set": true}"#);
        sys.reply("hyprctl getoption input:kb_variant -j", r#"{"option": "input:kb_variant", "str": "", "set": true}"#);
        sys.reply(
            "hyprctl getoption input:kb_options -j",
            r#"{"option": "input:kb_options", "str": "omarchy:shift_caps_compose", "set": true}"#,
        );
        let c = change("input.kb_layout", "+de", &sys, &paths).unwrap();
        assert_eq!(c.summary, "Keyboard layout: us, de. Both Alt keys together switch layout");
        let Edit::Lines(edits) = &c.edit else { panic!() };
        assert_eq!(
            edits[0].line.as_deref().unwrap(),
            "hl.config({ input = { kb_layout = \"us,de\", kb_variant = \",\" } }) -- makase:set:input.kb_layout"
        );
        assert!(edits[1].line.as_deref().unwrap().contains("omarchy:shift_caps_compose,grp:alts_toggle"));

        let c = change("input.kb_layout", "dvorak", &sys, &paths).unwrap();
        assert_eq!(c.summary, "Keyboard layout: us (dvorak)");
        assert!(line_of(&c).contains("kb_layout = \"us\", kb_variant = \"dvorak\""));
        let c = change("input.kb_layout", "ru", &sys, &paths).unwrap();
        assert!(c.summary.starts_with("Keyboard layout: us, ru. US stays first"), "{}", c.summary);
        assert!(change("input.kb_layout", "-us", &sys, &paths).unwrap_err().contains("only layout"));
        assert!(change("input.kb_layout", "-de", &sys, &paths).unwrap_err().contains("not in use"));
        assert!(change("input.kb_layout", "+us", &sys, &paths).unwrap_err().contains("already there"));
        assert!(change("input.kb_layout", "klingon", &sys, &paths).is_err());
    }

    #[test]
    fn idle_times_are_stored_in_seconds() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let c = change("idle.lock", "10m", &sys, &paths).unwrap();
        assert_eq!(c.summary, "Lock when idle for 10 minutes");
        assert_eq!(
            c.edit,
            Edit::Json {
                path: paths.shell_json(),
                keys: vec!["idle".into(), "lock".into()],
                value: serde_json::json!(600)
            }
        );
        assert_eq!(change("idle.screensaver", "90s", &sys, &paths).unwrap().summary, "Screensaver when idle for 90 seconds");
        assert_eq!(change("idle.lock", "1h", &sys, &paths).unwrap().summary, "Lock when idle for 1 hour");
        for bad in ["10", "5s", "9h", "m", "0m", "ten minutes"] {
            assert!(change("idle.lock", bad, &sys, &paths).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_clock_keeps_what_was_not_asked_about() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("omarchy bar get omarchy.clock format", "dddd HH:mm\n");
        let c = change("clock.hours", "12", &sys, &paths).unwrap();
        assert_eq!(c.summary, "Clock: 12-hour");
        assert_eq!(c.detail, "omarchy bar set omarchy.clock format \"dddd h:mm AP\"");
        let Edit::Run { run, undo } = &c.edit else { panic!() };
        assert_eq!(run[0][4], "dddd h:mm AP");
        assert_eq!(undo[0][4], "dddd HH:mm");
        assert!(change("clock.hours", "24", &sys, &paths).unwrap_err().contains("already"));
        assert!(change("clock.seconds", "on", &sys, &paths).unwrap().detail.contains("dddd HH:mm:ss"));

        sys.reply("omarchy bar get omarchy.clock format", "dddd h:mm:ss AP\n");
        assert!(change("clock.style", "time", &sys, &paths).unwrap().detail.contains("\"h:mm:ss AP\""));
        assert!(change("clock.seconds", "off", &sys, &paths).unwrap().detail.contains("\"dddd h:mm AP\""));
        assert!(change("clock.hours", "24", &sys, &paths).unwrap().detail.contains("\"dddd HH:mm:ss\""));
        sys.reply("omarchy bar get omarchy.clock format", "d MMMM 'W'ww yyyy\n");
        assert!(change("clock.hours", "12", &sys, &paths).unwrap_err().contains("format of its own"));
        assert!(change("clock.style", "iso", &sys, &paths).unwrap().detail.contains("yyyy-MM-dd HH:mm"));
    }

    #[test]
    fn a_clock_format_is_changed_only_where_it_is_plain() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let becomes = |old: &str, key: &str, to: &str| {
            sys.reply("omarchy bar get omarchy.clock format", &format!("{old}\n"));
            match change(key, to, &sys, &paths) {
                Ok(change) => change.detail.split('"').nth(1).unwrap().to_string(),
                Err(why) => why,
            }
        };
        let already = "the clock already looks like that";
        let own = "the clock has a format of its own, so Makase will not guess how to change it";
        for (old, new) in [
            ("hh:mm AP", "HH:mm"),
            ("hh:mm:ss AP", "HH:mm:ss"),
            ("dddd h:mm ap", "dddd HH:mm"),
            ("h:mm a", own),
            ("h:mmap", own),
            ("AP h:mm", own),
            // Quoted text is not part of the time.
            ("'at' h:mm AP", "'at' HH:mm"),
            ("dddd HH:mm", already),
            // With no AM or PM in it, Qt counts `h` to 23 as well.
            ("h:mm", already),
            // A clock that shows two times.
            ("h:mm AP | HH:mm", own),
        ] {
            assert_eq!(becomes(old, "clock.hours", "24"), new, "{old}");
        }
        for (old, new) in [
            ("HH:mm", "h:mm AP"),
            ("dddd HH:mm:ss", "dddd h:mm:ss AP"),
            ("HH:mm 'Uhr'", "h:mm AP 'Uhr'"),
            ("'a day' HH:mm", "'a day' h:mm AP"),
            ("h:mm", "h:mm AP"),
            ("h:mm ap", already),
            ("HH:mm:ss | HH:mm", own),
            ("hh:mm:ss AP", already),
        ] {
            assert_eq!(becomes(old, "clock.hours", "12"), new, "{old}");
        }
        assert_eq!(becomes("h:mm ap", "clock.style", "weekday"), "dddd h:mm ap");
        assert_eq!(becomes("hh:mm:ss AP", "clock.style", "time"), "h:mm:ss AP");
        // A 12-hour clock stays one, however it is written.
        for old in ["dddd h:mmAP", "AP h:mm", "dddd h:mm a"] {
            assert_eq!(becomes(old, "clock.style", "time"), "h:mm AP", "{old}");
        }
        assert_eq!(becomes("'at' HH:mm", "clock.style", "weekday"), "dddd HH:mm");
        assert_eq!(becomes("h:mm ap", "clock.seconds", "on"), "h:mm:ss ap");
    }

    #[test]
    fn an_exact_volume_goes_over_zero_when_the_level_is_not_sure() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SINK@", "Volume: 0.65\n");
        let c = change("audio.volume", "40%", &sys, &paths).unwrap();
        assert_eq!(c.summary, "Volume: 65% to 40%");
        let Edit::Run { run, undo } = &c.edit else { panic!() };
        assert_eq!(run.iter().map(|a| a[3].as_str()).collect::<Vec<_>>(), ["-100", "+40"]);
        assert_eq!(undo.iter().map(|a| a[3].as_str()).collect::<Vec<_>>(), ["-100", "+65"]);
        let c = change("audio.volume", "down 15%", &sys, &paths).unwrap();
        let Edit::Run { run, undo } = &c.edit else { panic!() };
        assert_eq!((run[0][3].as_str(), undo[0][3].as_str()), ("-15", "+15"));
        for bad in ["140%", "40", "up", "up 0%", "loud"] {
            assert!(change("audio.volume", bad, &sys, &paths).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_exact_volume_is_one_move() {
        let paths = temp_paths();
        let moves = |left: &str, right: &str, to: &str, version: &str| {
            let sys = FakeSystem::default();
            sys.reply("omarchy version", version);
            sys.reply("omarchy audio output sink", "alsa_output.pci\n");
            let levels = format!("Volume: front-left: 1 / {left}% / -9 dB,   front-right: 1 / {right}% / -9 dB\n        balance 0.00\n");
            sys.reply("env LC_ALL=C pactl get-sink-volume alsa_output.pci", &levels);
            let c = change("audio.volume", to, &sys, &paths).unwrap();
            let Edit::Run { run, .. } = c.edit else { panic!() };
            let run: Vec<_> = run.iter().map(|argv| argv[3].clone()).collect();
            (c.summary.replace("Volume: ", ""), run.join(" "))
        };
        for (left, right, to, version, summary, run) in [
            ("65", "65", "40%", "", "65% to 40%", "-25"),
            ("40", "40", "65%", "", "40% to 65%", "+25"),
            ("40", "40", "0%", "", "40% to 0%", "-40"),
            // It also takes a mute off, so it runs when the level is there.
            ("40", "40", "40%", "", "40% to 40%", "+0"),
            // Down by 100 and up by 55 would be 85.
            ("130", "130", "55%", "", "100% to 55%", "-75"),
            ("130", "130", "100%", "", "100% to 100%", "-30"),
            // Every Omarchy starts from the left one here, so none is asked for
            // its version.
            ("65", "40", "50%", "", "65% to 50%", "-15"),
            ("150", "20", "50%", "4.5.0-1\n", "100% to 50%", "-100"),
            // Omarchy 4.5 would start from the left one.
            ("40", "65", "50%", "4.6.0-1\n", "65% to 50%", "-15"),
            ("40", "65", "50%", "5.0.0-1\n", "65% to 50%", "-15"),
            ("40", "65", "50%", "4.5.0-1\n", "65% to 50%", "-100 +50"),
            ("40", "65", "50%", "dev (1a2b3c4)\n", "65% to 50%", "-100 +50"),
        ] {
            assert_eq!(moves(left, right, to, version), (summary.to_string(), run.to_string()), "{left} {right} {to} {version}");
        }
    }

    #[test]
    fn a_volume_that_stops_at_an_end_goes_back_by_what_it_moved() {
        let paths = temp_paths();
        let moves = |sys: &FakeSystem, to: &str| {
            let Edit::Run { run, undo } = change("audio.volume", to, sys, &paths).unwrap().edit else {
                panic!()
            };
            (run[0][3].clone(), undo[0][3].clone())
        };
        for (level, to, there, back) in [
            ("0.05", "down 15%", "-15", "+5"),
            ("0.95", "up 10%", "+10", "-5"),
            ("0.65", "up 10%", "+10", "-10"),
            // It moves by nothing and goes back by nothing.
            ("0.00", "down 5%", "-5", "+0"),
            ("1.00", "up 5%", "+5", "+0"),
        ] {
            let sys = FakeSystem::default();
            sys.reply("wpctl get-volume @DEFAULT_AUDIO_SINK@", &format!("Volume: {level}\n"));
            assert_eq!(moves(&sys, to), (there.to_string(), back.to_string()), "{level} {to}");
        }
        // Unread, it goes back by as much as was asked for.
        assert_eq!(moves(&FakeSystem::default(), "down 15%"), ("-15".into(), "+15".into()));

        // With a filter in front of the speakers, the command moves the
        // speakers and `wpctl` tells the level of the filter.
        let sys = FakeSystem::default();
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SINK@", "Volume: 1.00\n");
        sys.reply("omarchy audio output sink", "alsa_output.pci\n");
        sys.reply(
            "env LC_ALL=C pactl get-sink-volume alsa_output.pci",
            "Volume: front-left: 26214 /  40% / -23.88 dB,   front-right: 19661 /  30% / -31.37 dB\n        balance -0.25\n",
        );
        assert_eq!(moves(&sys, "up 10%"), ("+10".into(), "-10".into()));
        assert_eq!(moves(&sys, "down 50%"), ("-50".into(), "+40".into()));
        assert_eq!(change("audio.volume", "20%", &sys, &paths).unwrap().summary, "Volume: 40% to 20%");
    }

    #[test]
    fn a_gesture_can_only_be_removed_if_makase_added_it() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let c = change("gesture.workspace_swipe", "3", &sys, &paths).unwrap();
        assert!(line_of(&c).starts_with("hl.gesture({ fingers = 3, direction = \"horizontal\", action = \"workspace\" })"));
        assert!(change("gesture.workspace_swipe", "off", &sys, &paths).is_err());
    }
}

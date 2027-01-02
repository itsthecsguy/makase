//! What Omarchy has for the look, the keyboard and the notifications and no rule
//! of `policy.rs` covers: icon sets, how the dock looks, what stands on the bar,
//! the keyboard layouts and the notifications.

use crate::cards::{Owner, Value as Filled};
use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::WindowId;
use crate::journal::Back;
use crate::media::clean;
use crate::slot::Took;
use crate::system::{wait, words, Output, Paths, System};
use serde_json::{json, Value};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long the shell gets to write what it was told.
const SOON: Duration = Duration::from_secs(1);
const NEWER: &str = "That needs Omarchy 4.6.";

/// A value with a command that tells it and one that sets it.
struct Setting {
    /// The journal has this name.
    what: &'static str,
    /// What undo calls it.
    says: &'static str,
    read: (&'static str, &'static [&'static str]),
    write: (&'static str, &'static [&'static str]),
    /// What comes behind the value.
    behind: &'static [&'static str],
    /// The value when none was ever set, for a command that fails then. Without
    /// one, a command that fails is of an older Omarchy.
    unset: Option<&'static str>,
}

const ICONS: Setting = Setting {
    what: "icons",
    says: "The icon set was",
    read: ("omarchy-icons-current", &["--id"]),
    write: ("omarchy-icons-set", &[]),
    behind: &[],
    unset: None,
};
const DOCK_LOOK: Setting = Setting {
    what: "dock-look",
    says: "The background of the dock was",
    read: ("omarchy-dock", &["background"]),
    write: ("omarchy-dock", &["background"]),
    behind: &[],
    unset: None,
};
const DOCK_WHEN: Setting = Setting {
    what: "dock-when",
    says: "The dock was",
    read: ("omarchy-dock", &["visibility"]),
    write: ("omarchy-dock", &["visibility"]),
    behind: &[],
    unset: None,
};
const PERCENT: Setting = Setting {
    what: "percent",
    says: "The percentage in the bar was",
    read: ("omarchy-bar", &["get", "omarchy.power", "showPercentage"]),
    write: ("omarchy-bar", &["set", "omarchy.power", "showPercentage"]),
    behind: &["--json"],
    unset: Some("false"),
};
const SIGNS: Setting = Setting {
    what: "signs",
    says: "The signs in the bar were",
    read: ("omarchy-bar", &["get", "omarchy.indicators", "alwaysShow"]),
    write: ("omarchy-bar", &["set", "omarchy.indicators", "alwaysShow"]),
    behind: &["--json"],
    unset: Some("false"),
};
const SETTINGS: &[&Setting] = &[&ICONS, &DOCK_LOOK, &DOCK_WHEN, &PERCENT, &SIGNS];

/// The card, what it sets, the value, and what the box says when it is so already.
const CHOICES: &[(&str, &Setting, &str, &str)] = &[
    ("icons.arcade", &ICONS, "arcade", "The icons are the Arcade set already."),
    ("icons.paper", &ICONS, "papercraft", "The icons are the Papercraft set already."),
    ("icons.original", &ICONS, "original", "Every app has its own icon already."),
    ("dock.glassy", &DOCK_LOOK, "glassy", "The dock is glassy already."),
    ("dock.clear", &DOCK_LOOK, "none", "The dock is see-through already."),
    ("dock.auto", &DOCK_LOOK, "auto", "The dock has its usual background already."),
    ("dock.empty", &DOCK_WHEN, "first-app", "The dock hides already once a window is open."),
    ("percent.on", &PERCENT, "true", "The bar shows the percentage already."),
    ("percent.off", &PERCENT, "false", "The bar does not show the percentage."),
    ("signs.on", &SIGNS, "true", "The signs in the bar always show already."),
    ("signs.off", &SIGNS, "false", "The signs in the bar only show when they are on already."),
];

fn choice(card: &str) -> Option<(&'static Setting, &'static str, &'static str)> {
    CHOICES.iter().find(|(id, ..)| *id == card).map(|(_, setting, to, already)| (*setting, *to, *already))
}

impl Setting {
    /// `None` on an Omarchy that has no such thing.
    fn now(&self, sys: &dyn System) -> Result<Option<String>, String> {
        let (program, args) = self.read;
        match sys.ask(program, &words(args)) {
            Err(why) if why.kind() == ErrorKind::NotFound => Ok(None),
            Err(why) => Err(format!("Omarchy did not say how that is now: {why}")),
            Ok(out) => {
                let said = out.stdout.trim();
                let is_value = out.ok && !said.is_empty() && !said.contains(char::is_whitespace);
                Ok(if is_value { Some(said.into()) } else { self.unset.map(String::from) })
            }
        }
    }

    fn args(&self, to: &str) -> Vec<String> {
        words(&[self.write.1, &[to], self.behind].concat())
    }

    fn set(&self, to: &str, sys: &dyn System) -> Result<(), String> {
        done(sys.run(self.write.0, &self.args(to)), "Omarchy did not change that")
    }
}

/// An error with what the program said, if it failed.
fn done(out: std::io::Result<Output>, what: &str) -> Result<(), String> {
    match out {
        Ok(out) if out.ok => Ok(()),
        Ok(out) => match clean(out.stderr.lines().next().unwrap_or_default()) {
            why if why.is_empty() => Err(format!("{what}.")),
            why => Err(format!("{what}: {why}")),
        },
        Err(why) => Err(format!("{what}: {why}")),
    }
}

/// What can stand on the bar: its id, its name in a sentence, and what people call it.
const WIDGETS: &[(&str, &str, &[&str])] = &[
    (
        "omarchy.weather",
        "the weather",
        &["weather", "forecast", "temperature", "weather forecast", "weather report"],
    ),
    (
        "omarchy.media",
        "the music player",
        &[
            "media",
            "media player",
            "music player",
            "music",
            "song",
            "now playing",
            "player",
            "current song",
            "song title",
            "media controls",
            "music controls",
            "track",
        ],
    ),
    ("omarchy.microphone", "the microphone", &["microphone", "mic"]),
    ("omarchy.bluetooth", "Bluetooth", &["bluetooth"]),
    ("omarchy.audio", "the volume", &["volume", "sound", "audio", "speaker", "volume control"]),
    ("omarchy.network", "the network", &["network", "wifi", "wi-fi", "internet", "wireless"]),
    ("omarchy.power", "the battery", &["battery", "power", "charge"]),
    ("omarchy.monitor", "the screen controls", &["display", "monitor", "screen", "brightness"]),
    ("omarchy.agents", "the agents", &["agents", "ai agents", "agent", "ai", "ai usage"]),
    ("omarchy.elsewhen", "the world clock", &["world clock", "elsewhen", "world time", "world clocks"]),
    (
        "omarchy.workspaces",
        "the workspaces",
        &[
            "workspaces",
            "workspace",
            "workspace numbers",
            "workspace switcher",
            "workspace list",
            "desktops",
            "desktop numbers",
        ],
    ),
    ("omarchy.tray", "the tray", &["tray", "system tray", "tray icons", "app tray"]),
    (
        "omarchy.indicators",
        "the signs for what is on",
        &["indicators", "status icons", "indicator icons", "status indicators"],
    ),
    (
        "omarchy.keyboard-layout",
        "the keyboard layout",
        &["keyboard layout", "keyboard language", "input language", "keyboard", "layout"],
    ),
    (
        "omarchy.active-window",
        "the name of the window",
        &["window title", "active window", "window name", "app name", "title of the window"],
    ),
    ("omarchy.clock", "the clock", &["clock", "time", "date"]),
    ("omarchy.menu", "the menu button", &["omarchy logo", "logo", "menu button", "omarchy menu", "omarchy icon"]),
    ("omarchy.system-update", "the sign for updates", &["update", "updates", "update badge", "update indicator"]),
];

/// Ways to say a widget, for the checks.
pub const SAMPLES: &[&str] = &["weather", "clock"];

/// The id and the name of what can stand on the bar.
pub fn known(id: &str) -> Option<(&'static str, &'static str)> {
    WIDGETS.iter().find(|(known, ..)| *known == id).map(|(id, says, _)| (*id, *says))
}

pub fn widget(said: &[&str]) -> Took {
    let said = said.join(" ").to_lowercase();
    match WIDGETS.iter().find(|(_, _, names)| names.contains(&said.as_str())) {
        Some((id, says, _)) => Took::Yes(Filled {
            id: (*id).into(),
            says: (*says).into(),
        }),
        None => Took::No,
    }
}

/// What a widget is called at the start of a sentence, and whether it is several.
fn called(id: &str) -> Result<(&'static str, String, bool), String> {
    let (id, says) = known(id).ok_or("that is nothing that stands on the bar")?;
    let mut letters = says.chars();
    let first = letters.next().map_or(String::new(), |letter| letter.to_uppercase().collect());
    let many = ["controls", "agents", "workspaces", "on"].iter().any(|end| says.ends_with(end));
    Ok((id, first + letters.as_str(), many))
}

/// The bar of the user, or the one Omarchy ships as long as the user has none.
fn bar(paths: &Paths) -> Result<Value, String> {
    let shipped = paths.menus.iter().filter_map(|menu| Some(menu.ancestors().nth(3)?.join("config/omarchy/shell.json")));
    let mut all = std::iter::once(paths.shell_json()).chain(shipped).filter_map(|file| config(&file).ok());
    let bar = all.find(|all| all["bar"]["layout"].is_object()).ok_or(UNREAD)?;
    Ok(bar["bar"].clone())
}

const UNREAD: &str = "Makase could not read how the bar is set up.";

fn config(file: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(file).map_err(|_| UNREAD)?;
    serde_json::from_str(&text).map_err(|_| UNREAD.into())
}

/// The part of the bar that `id` stands in.
fn part_of<'a>(bar: &'a Value, id: &str) -> Option<&'a str> {
    let is = |entry: &Value| entry.as_str().or_else(|| entry["id"].as_str()) == Some(id);
    let (part, _) = bar["layout"].as_object()?.iter().find(|(_, all)| all.as_array().is_some_and(|all| all.iter().any(is)))?;
    Some(part)
}

/// The side a card moves a widget to, as Omarchy and as people call it.
fn side(card: &str) -> Option<(&'static str, &'static str)> {
    Some(match card {
        "widget.left" => ("left", "on the left"),
        "widget.middle" => ("center", "in the middle"),
        "widget.right" => ("right", "on the right"),
        _ => return None,
    })
}

/// The command for a card that changes what stands on the bar.
fn bar_line(deed: &Deed) -> Result<(&'static str, Vec<String>), String> {
    if deed.card.id == "bar.usual" {
        return Ok(("omarchy-bar", words(&["defaults"])));
    }
    let (id, ..) = called(deed.with.first().map_or("", String::as_str))?;
    Ok(match (deed.card.id, side(deed.card.id)) {
        ("widget.on", _) => ("omarchy-plugin-enable", words(&[id])),
        ("widget.off", _) => ("omarchy-plugin-disable", words(&[id])),
        (_, Some((part, _))) => ("omarchy-bar", words(&["move", id, "--section", part])),
        (id, _) => return Err(format!("`{id}` is nothing that is done with the bar")),
    })
}

/// Why there is nothing to do with the bar.
fn bar_is_so(deed: &Deed, bar: &Value) -> Result<Option<String>, String> {
    let Some(id) = deed.with.first() else { return Ok(None) };
    let (id, name, many) = called(id)?;
    let are = if many { "are" } else { "is" };
    Ok(match (part_of(bar, id), side(deed.card.id)) {
        (None, Some(_)) => Some(format!("{name} {are} not on the bar.")),
        (None, None) if deed.card.id == "widget.off" => Some(format!("{name} {are} not on the bar.")),
        (Some(_), None) if deed.card.id == "widget.on" => Some(format!("{name} {are} on the bar already.")),
        (Some(part), Some((to, says))) if part == to => Some(format!("{name} {are} {says} already.")),
        _ => None,
    })
}

const BAR: &str = "bar";

/// Puts back what stood on the bar. The shell reads the file when it changes.
fn bar_back(was: &Value, paths: &Paths) -> Result<(), String> {
    if !was["layout"].is_object() {
        return Err("How the bar was set up is not known.".into());
    }
    let to = paths.shell_json();
    let mut all = if to.is_file() { config(&to)? } else { json!({}) };
    all["bar"] = was.clone();
    let text = serde_json::to_string_pretty(&all).map_err(|why| why.to_string())? + "\n";
    // A link of somebody who keeps the file elsewhere stays one.
    let to = std::fs::canonicalize(&to).unwrap_or(to);
    crate::cache::write(&to, &text).map_err(|why| format!("The bar did not go back: {why}"))
}

/// The pictures Omarchy goes through with "next background", in its order.
fn pictures(paths: &Paths) -> Vec<PathBuf> {
    const KINDS: &[&str] = &["jpg", "jpeg", "png", "gif", "bmp", "webp", "mp4", "m4v", "mov", "webm", "mkv", "avi"];
    let theme = std::fs::read_to_string(paths.omarchy_state.join("current/theme.name")).unwrap_or_default();
    let folders = [
        paths.omarchy_dir.join("backgrounds").join(theme.trim()),
        paths.omarchy_state.join("current/theme/backgrounds"),
    ];
    let mut all: Vec<PathBuf> = folders
        .iter()
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flat_map(|files| files.flatten().map(|file| file.path()))
        .filter(|file| {
            file.is_file()
                && file
                    .extension()
                    .and_then(|end| end.to_str())
                    .is_some_and(|end| KINDS.contains(&end.to_lowercase().as_str()))
        })
        .collect();
    all.sort();
    all
}

/// The one before the picture in use.
fn picture_before(paths: &Paths) -> Result<PathBuf, String> {
    let all = pictures(paths);
    if all.len() < 2 {
        return Err("This theme has only one background.".into());
    }
    let now = std::fs::read_link(paths.background()).ok();
    let at = all.iter().position(|one| Some(one) == now.as_ref()).unwrap_or(0);
    Ok(all[(at + all.len() - 1) % all.len()].clone())
}

/// The theme `step` places on in Omarchy's own list.
fn theme_by(step: i64, sys: &dyn System) -> Result<(String, String), String> {
    let says = |args: &[&str]| sys.ask("omarchy", &words(args)).ok().filter(|out| out.ok).map(|out| out.stdout.trim().to_string());
    let all = says(&["theme", "list"]).unwrap_or_default();
    let all: Vec<&str> = all.lines().map(str::trim).filter(|name| !name.is_empty()).collect();
    let now = says(&["theme", "current"]).unwrap_or_default();
    let at = all.iter().position(|name| *name == now).ok_or("Omarchy did not say which theme this is.")?;
    if all.len() < 2 {
        return Err("There is only one theme here.".into());
    }
    let to = (at as i64 + step).rem_euclid(all.len() as i64) as usize;
    Ok((now.clone(), all[to].into()))
}

fn step(card: &str) -> i64 {
    if card == "theme.before" {
        -1
    } else {
        1
    }
}

/// The light under the keys: its name, how bright it is and how bright it gets.
fn keylight(sys: &dyn System) -> Result<(String, i64, i64), String> {
    const NONE: &str = "This computer has no keyboard light that can be set.";
    let out = sys.ask("brightnessctl", &words(&["--list", "--machine-readable"])).map_err(|_| NONE)?;
    let line = out.stdout.lines().find(|line| line.split(',').next().is_some_and(|name| name.contains("kbd_backlight")));
    let all: Vec<&str> = line.ok_or(NONE)?.split(',').collect();
    match all[..] {
        [name, _, now, _, most] => match (now.parse(), most.parse()) {
            (Ok(now), Ok(most)) if most > 0 => Ok((name.into(), now, most)),
            _ => Err(NONE.into()),
        },
        _ => Err(NONE.into()),
    }
}

/// The level a card asks for. Half of 1 rounds up, so "on" is never dark.
fn light_wanted(deed: &Deed, most: i64) -> Result<i64, String> {
    let percent = match deed.with.first() {
        None => 50,
        Some(said) => said.parse().ok().filter(|n| (0..=100).contains(n)).ok_or("The keyboard light goes from 0% to 100%.")?,
    };
    Ok((percent * most + 99) / 100)
}

fn set_light(name: &str, to: i64, sys: &dyn System) -> Result<(), String> {
    let args = words(&["--device", name, "set", &to.to_string()]);
    done(sys.run("brightnessctl", &args), "The keyboard light did not change")
}

/// The keyboard layouts that are set up, such as `us` and `de`.
fn layouts(sys: &dyn System, paths: &Paths) -> Vec<String> {
    let setting = crate::settings::find("input.kb_layout");
    let said = setting.and_then(|layout| crate::settings::now(layout, sys, paths)).unwrap_or_default();
    said.split(',').map(str::trim).filter(|one| !one.is_empty()).map(String::from).collect()
}

/// How many input methods there are to go through, such as the one for Japanese.
fn methods(paths: &Paths) -> usize {
    let file = paths.omarchy_dir.with_file_name("fcitx5").join("profile");
    let text = std::fs::read_to_string(file).unwrap_or_default();
    text.lines().filter(|line| line.trim().starts_with("[Groups/0/Items/")).count()
}

const ONE_LAYOUT: &str = "Only one keyboard layout is set up. To pick more, type: choose my keyboard layouts";

/// What runs in a window of its own, because it asks for the password or installs
/// something, and the sentence for undo.
fn in_window(card: &str) -> Option<(&'static str, &'static str)> {
    Some(match card {
        "fkeys.first" => ("omarchy-device-keyboard-toprow fnkeys", "To have the media keys first again, type: media keys first"),
        "fkeys.media" => ("omarchy-device-keyboard-toprow mediakeys", "To have F1 to F12 first again, type: function keys first"),
        "touchpad.again" => ("omarchy-restart-trackpad", "The touchpad was only restarted."),
        "write.japanese" => ("omarchy-setup-input mozc", METHOD),
        "write.korean" => ("omarchy-setup-input hangul", METHOD),
        "write.chinese" => ("omarchy-setup-input pinyin", METHOD),
        "write.zhuyin" => ("omarchy-setup-input chewing", METHOD),
        "write.cangjie" => ("omarchy-setup-input cangjie5", METHOD),
        _ => return None,
    })
}

const METHOD: &str = "To take an input method out again, type: open input methods";
const WINDOW: &str = "omarchy-launch-floating-terminal-with-presentation";

/// The call to Omarchy's notifications that a card makes.
fn call(card: &str) -> Option<&'static str> {
    Some(match card {
        "alerts.open" => "act",
        "alerts.keys" => "keyboard",
        "alerts.drop" => "dismissOne",
        _ => return None,
    })
}

/// How many notifications are on the screen, where the shell says so.
fn alerts(sys: &dyn System) -> Option<u32> {
    sys.ask("omarchy-shell", &words(&["notifications", "count"])).ok()?.stdout.trim().parse().ok()
}

const NO_ALERT: &str = "No notification is on the screen. To see the last few again, type: show my notifications";

pub fn plan(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Planned, String> {
    let says = deed.with.iter().map(|id| known(id).map_or(id.as_str(), |(_, says)| says).to_string());
    let planned = Planned {
        says: says.collect(),
        ..Planned::default()
    };
    let already = |why: &str| {
        let already = Some(why.to_string());
        Ok(Planned { already, ..planned.clone() })
    };
    let runs = |detail: String| Ok(Planned { detail, ..planned.clone() });
    let card = deed.card.id;
    if let Some((setting, to, is_so)) = choice(card) {
        return match setting.now(sys)? {
            None => already(NEWER),
            Some(now) if now == to => already(is_so),
            Some(_) => runs(format!("{} {}", setting.write.0, setting.args(to).join(" "))),
        };
    }
    if card == "bar.usual" || card.starts_with("widget.") {
        let (program, args) = bar_line(deed)?;
        return match bar_is_so(deed, &bar(paths)?)? {
            Some(why) => already(&why),
            None => runs(format!("{program} {}", args.join(" "))),
        };
    }
    if let Some((line, _)) = in_window(card) {
        if card.starts_with("fkeys.") {
            match sys.ask("omarchy-device-keyboard-toprow", &[]) {
                Err(why) if why.kind() == ErrorKind::NotFound => return already(NEWER),
                Err(why) => return Err(format!("Omarchy did not say how the top row is set: {why}")),
                Ok(out) => match out.stdout.trim() {
                    "unsupported" => return already("This keyboard keeps that to itself. Press Fn + Esc to change what the top row does."),
                    now if line.ends_with(&format!(" {now}")) => return already("The top row is that way already."),
                    _ => {}
                },
            }
        }
        return runs(line.into());
    }
    if let Some(call) = call(card) {
        return match alerts(sys) {
            Some(0) => already(NO_ALERT),
            _ => runs(format!("omarchy-shell notifications {call}")),
        };
    }
    if let Some(entry) = menu(card, paths) {
        return entry.map_or_else(|| already(NEWER), |id| runs(format!("omarchy menu summon {id}")));
    }
    match card {
        "layout.next" | "layout.back" if layouts(sys, paths).len().max(methods(paths)) < 2 => already(ONE_LAYOUT),
        "layout.next" => runs("omarchy-input-method cycle next".into()),
        "layout.back" => runs("omarchy-input-method cycle back".into()),
        "wall.before" => match picture_before(paths) {
            Ok(to) => runs(format!("omarchy theme bg set {}", to.display())),
            Err(why) => already(&why),
        },
        "wall.folder" => runs("omarchy-theme-bg-install".into()),
        "keys.tmux" => runs(TMUX.into()),
        "theme.next" | "theme.before" => {
            let (_, to) = theme_by(step(card), sys)?;
            let named = Some((format!("Use the theme {to}"), format!("The theme is {to}.")));
            Ok(Planned {
                named,
                detail: format!("omarchy theme set {to:?}"),
                ..planned.clone()
            })
        }
        "theme.more" => runs(format!("omarchy-launch-browser {MORE_THEMES}")),
        "keylight.on" | "keylight.set" => {
            let (name, now, most) = match keylight(sys) {
                Ok(light) => light,
                Err(why) => return already(&why),
            };
            let to = light_wanted(deed, most)?;
            match now {
                now if card == "keylight.on" && now > 0 => already("The keyboard light is on already."),
                now if now == to => already("The keyboard light is that bright already."),
                _ => runs(format!("brightnessctl --device {name} set {to}")),
            }
        }
        id => Err(format!("`{id}` is nothing that is done with the look")),
    }
}

/// The entries of Omarchy's menu that the model cannot write. Its own list stays
/// as it is.
const MENUS: &[(&str, &str)] = &[
    ("icons.pick", "appearance.icons"),
    ("icons.more", "install.style.icons"),
    ("font.more", "install.style.font"),
    ("brand.saver", "appearance.branding.screensaver.text"),
    ("brand.picture", "appearance.branding.screensaver.image"),
    ("brand.about", "appearance.branding.about"),
    ("keys.herdr", "learn.herdr-keybindings"),
];

/// The menu entry a card opens, and whether this Omarchy has it.
fn menu(card: &str, paths: &Paths) -> Option<Option<String>> {
    let (_, id) = MENUS.iter().find(|(known, _)| *known == card)?;
    Some(crate::menu::entry_here(id, paths))
}

const TMUX: &str = "omarchy-menu-tmux-keybindings";
const MORE_THEMES: &str = "https://omarchy.org/themes/";

pub fn way_back(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Back, String> {
    let card = deed.card.id;
    if let Some((setting, to, _)) = choice(card) {
        let was = setting.now(sys)?.ok_or(NEWER)?;
        return Ok(deed_back(setting.what, json!({ "was": was, "to": to })));
    }
    if let Some((_, says)) = in_window(card) {
        return Ok(Back::Nothing { says: says.into() });
    }
    Ok(match card {
        "bar.usual" | "widget.on" | "widget.off" | "widget.left" | "widget.middle" | "widget.right" => deed_back(BAR, json!({ "was": bar(paths)? })),
        "layout.next" => deed_back("layout", json!({ "way": "back" })),
        "layout.back" => deed_back("layout", json!({ "way": "next" })),
        "wall.before" => match std::fs::read_link(paths.background()) {
            Ok(was) => deed_back("wall", json!({ "was": was, "to": picture_before(paths)? })),
            Err(_) => Back::None,
        },
        "theme.next" | "theme.before" => {
            let (was, to) = theme_by(step(card), sys)?;
            deed_back("theme", json!({ "was": was, "to": to }))
        }
        "keylight.on" | "keylight.set" => {
            let (_, now, most) = keylight(sys)?;
            deed_back("light", json!({ "was": now, "to": light_wanted(deed, most)? }))
        }
        _ if card == "wall.folder" || card == "theme.more" || card == "keys.tmux" || menu(card, paths).is_some() => Back::Nothing {
            says: "That only opened something. Close it with SUPER + W.".into(),
        },
        "alerts.drop" => Back::Nothing {
            says: "To see the last notifications again, type: show my notifications".into(),
        },
        _ => Back::None,
    })
}

pub fn run(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    let card = deed.card.id;
    if let Some((setting, to, _)) = choice(card) {
        setting.set(to, sys)?;
        return Ok(Done::default());
    }
    if card == "bar.usual" || card.starts_with("widget.") {
        let (program, args) = bar_line(deed)?;
        let was = bar(paths)?;
        done(sys.run(program, &args), "The bar did not change")?;
        // The shell answers first and writes the file after that.
        wait(SOON, || Ok(bar(paths).is_ok_and(|now| now != was)))?;
        let back = bar(paths).ok().map(|to| deed_back(BAR, json!({ "was": was, "to": to })));
        return Ok(Done { back, ..Done::default() });
    }
    if let Some((line, _)) = in_window(card) {
        done(sys.launch(WINDOW, &words(&[line])), "The window for it did not open")?;
        return Ok(Done { opened: true, ..Done::default() });
    }
    if let Some(call) = call(card) {
        let out = sys.run("omarchy-shell", &words(&["notifications", call]));
        let none = out.as_ref().is_ok_and(|out| out.stdout.trim() == "none");
        done(out, "Omarchy did not answer")?;
        return if none { Err(NO_ALERT.into()) } else { Ok(Done::default()) };
    }
    if let Some(entry) = menu(card, paths) {
        done(sys.run("omarchy", &words(&["menu", "summon", &entry.ok_or(NEWER)?])), "The menu did not open")?;
        return Ok(Done { opened: true, ..Done::default() });
    }
    match card {
        "layout.next" => cycle("next", sys)?,
        "layout.back" => cycle("back", sys)?,
        "wall.before" => set_picture(&picture_before(paths)?.display().to_string(), sys)?,
        "wall.folder" => {
            done(sys.launch("omarchy-theme-bg-install", &[]), "The folder did not open")?;
            return Ok(Done { opened: true, ..Done::default() });
        }
        "keys.tmux" => {
            done(sys.launch(TMUX, &[]), "The list did not open")?;
            return Ok(Done { opened: true, ..Done::default() });
        }
        "theme.next" | "theme.before" => set_theme(&theme_by(step(card), sys)?.1, sys)?,
        "theme.more" => {
            done(sys.launch("omarchy-launch-browser", &words(&[MORE_THEMES])), "The page did not open")?;
            return Ok(Done { opened: true, ..Done::default() });
        }
        "keylight.on" | "keylight.set" => {
            let (name, _, most) = keylight(sys)?;
            set_light(&name, light_wanted(deed, most)?, sys)?;
        }
        id => return Err(format!("`{id}` is nothing that is done with the look")),
    }
    Ok(Done::default())
}

fn cycle(way: &str, sys: &dyn System) -> Result<(), String> {
    done(sys.run("omarchy-input-method", &words(&["cycle", way])), "The keyboard layout did not change")
}

fn set_picture(to: &str, sys: &dyn System) -> Result<(), String> {
    done(sys.run("omarchy", &words(&["theme", "bg", "set", to])), "The background did not change")
}

fn set_theme(to: &str, sys: &dyn System) -> Result<(), String> {
    done(sys.run("omarchy", &words(&["theme", "set", to])), "The theme did not change")
}

/// What `back` can take back.
pub fn knows(what: &str) -> bool {
    SETTINGS.iter().any(|setting| setting.what == what) || [BAR, "layout", "wall", "theme", "light"].contains(&what)
}

pub fn back(what: &str, _on: Option<&WindowId>, was: &Value, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    const LOST: &str = "How that was set before is not known.";
    if what == BAR {
        return bar_back(&was["was"], paths);
    }
    if what == "light" {
        let (name, _, most) = keylight(sys)?;
        let level = was["was"].as_i64().filter(|level| (0..=most).contains(level)).ok_or(LOST)?;
        return set_light(&name, level, sys);
    }
    let key = if what == "layout" { "way" } else { "was" };
    // It may come from a journal that somebody wrote in.
    let to = was[key]
        .as_str()
        .filter(|to| !to.is_empty() && !to.starts_with('-') && !to.contains(char::is_control))
        .ok_or(LOST)?;
    match (SETTINGS.iter().find(|setting| setting.what == what), what) {
        (Some(setting), _) => setting.set(to, sys),
        (_, "layout") if ["next", "back"].contains(&to) => cycle(to, sys),
        (_, "wall") => set_picture(to, sys),
        (_, "theme") => set_theme(to, sys),
        _ => Err("that is not something that can be taken back".into()),
    }
}

/// Why undo leaves something alone: somebody set it another way since.
pub fn changed_since(back: &Back, sys: &dyn System, paths: &Paths) -> Option<String> {
    let Back::Deed { owner, what, was, .. } = back else { return None };
    if owner != Owner::Style.name() {
        return None;
    }
    let (now, says) = match what.as_str() {
        BAR => (bar(paths).ok()?, "The bar was"),
        "light" => (json!(keylight(sys).ok()?.1), "The keyboard light was"),
        "wall" => (json!(std::fs::read_link(paths.background()).ok()?), "The background was"),
        "theme" => (
            json!(sys.ask("omarchy", &words(&["theme", "current"])).ok().filter(|out| out.ok)?.stdout.trim()),
            "The theme was",
        ),
        what => {
            let setting = SETTINGS.iter().find(|setting| setting.what == what)?;
            (json!(setting.now(sys).ok()??), setting.says)
        }
    };
    (!was["to"].is_null() && now != was["was"] && now != was["to"]).then(|| format!("{says} changed since, so it stays as it is"))
}

fn deed_back(what: &str, was: Value) -> Back {
    Back::Deed {
        owner: Owner::Style.name().into(),
        what: what.into(),
        on: None,
        was,
    }
}

const GESTURES: &str = "Three fingers to the left or right go to the previous or next workspace, up opens the AI console and down the Omarchy menu. \
                        Four fingers to the left or right take the window along, and down makes it full screen.";
const NO_GESTURES: &str = "Makase has no switch for the swipes. To turn them off, open ~/.config/hypr/hyprland.lua and take the two dashes away in front of \
                           omarchy_default_gestures = false.";
const CAPS: &str = "Caps Lock is a normal Caps Lock. Together with Shift it is the compose key, for characters such as \u{e9}.";
const KEPT: &str = "Omarchy keeps notifications for a day. To see the last few again, type: show my notifications";
const HELD: &str = "Do not disturb deletes nothing. It holds notifications back and keeps them for a day, and \"show my notifications\" brings the last few up. \
                    Emergency alerts, codes you asked for and Omarchy's own notices still show.";

pub fn tell(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Told, String> {
    let text = match deed.card.id {
        "ask.icons" => match ICONS.now(sys)? {
            None => "Icon sets need Omarchy 4.6.".into(),
            Some(now) => {
                let all = sys.ask("omarchy-icons-list", &[]).ok().filter(|out| out.ok).map(|out| out.stdout).unwrap_or_default();
                let now = all
                    .lines()
                    .map(str::trim)
                    .find(|name| name.to_lowercase().replace(' ', "-") == now)
                    .unwrap_or(&now)
                    .to_string();
                let others: Vec<String> = all.lines().map(str::trim).filter(|name| !name.is_empty() && *name != now).map(clean).collect();
                let others = if others.is_empty() {
                    String::new()
                } else {
                    format!(" The others are {}.", listed(&others))
                };
                format!("The icon set is {}.{others}", clean(&now))
            }
        },
        "ask.layouts" => match &layouts(sys, paths)[..] {
            [] => return Err("Hyprland did not say which keyboard layouts there are.".into()),
            [one] => format!("One keyboard layout is set up: {one}."),
            several => format!("The keyboard layouts are {}. SUPER + I goes to the next one.", listed(several)),
        },
        "ask.gestures" if !gestures(paths) => "Omarchy's gestures came with 4.6.".into(),
        "ask.gestures" => GESTURES.into(),
        "ask.no_gestures" if !gestures(paths) => "This Omarchy has no touchpad swipes to turn off.".into(),
        "ask.no_gestures" => NO_GESTURES.into(),
        "ask.caps" => {
            let now = crate::settings::find("keyboard.caps_lock").and_then(|caps| crate::settings::now(caps, sys, paths));
            match now.as_deref() {
                None | Some("default") => CAPS.into(),
                Some(now) => format!("Caps Lock is set to {now}."),
            }
        }
        "ask.kept" => KEPT.into(),
        "ask.held" => HELD.into(),
        "ask.keylight" => match keylight(sys) {
            Ok((_, 0, _)) => "The keyboard light is off.".into(),
            Ok((_, now, most)) => format!("The keyboard light is at {}%.", (now * 100 + most / 2) / most),
            Err(why) => why,
        },
        "ask.pictures" => match pictures(paths).len() {
            0 => "This theme has no background of its own.".into(),
            1 => "This theme has one background.".into(),
            n => format!("This theme has {n} backgrounds. To pick one, type: show me the backgrounds"),
        },
        "ask.widgets" => {
            let bar = bar(paths)?;
            let (on, off): (Vec<_>, Vec<_>) = WIDGETS.iter().partition(|(id, ..)| part_of(&bar, id).is_some());
            let names = |all: Vec<&(&str, &str, &[&str])>| all.iter().map(|(_, says, _)| says.to_string()).collect::<Vec<_>>();
            let more = if off.is_empty() {
                String::new()
            } else {
                format!(" You can add {}.", listed(&names(off)))
            };
            format!("The bar has {}.{more}", listed(&names(on)))
        }
        id => return Err(format!("`{id}` is no question")),
    };
    Ok(Told { text, secret: false })
}

/// Omarchy's file for the gestures. Where no file of Omarchy is found, this is not
/// known, and then the newer one counts.
fn gestures(paths: &Paths) -> bool {
    let mut roots = paths
        .menus
        .iter()
        .filter_map(|menu| menu.ancestors().nth(3))
        .map(|root| root.join("default/hypr"))
        .filter(|root| root.is_dir());
    roots.next().is_none_or(|root| root.join("gestures.lua").is_file())
}

/// "a, b and c".
fn listed(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::Read;
    use crate::cards::{self, tests::Kit};
    use crate::reader;

    fn deed<'a>(id: &str, with: &'a [String]) -> Deed<'a> {
        Deed {
            card: cards::find(id).unwrap(),
            with,
            on: None,
        }
    }

    /// Why there is nothing to do, or the command.
    fn planned(kit: &Kit, id: &str, with: &[&str]) -> String {
        match plan(&deed(id, &words(with)), &kit.sys, &kit.paths) {
            Ok(Planned { already: Some(why), .. }) => why,
            Ok(planned) => planned.detail,
            Err(why) => format!("error: {why}"),
        }
    }

    fn undo(back: &Back, kit: &Kit) -> Result<(), String> {
        let Back::Deed { what, was, .. } = back else { panic!("{back:?}") };
        assert!(knows(what), "{what}");
        super::back(what, None, was, &kit.sys, &kit.paths)
    }

    fn read(request: &str) -> String {
        match reader::read(request, &Kit::new().here()) {
            Read::One(reading) => match &reading.values[..] {
                [] => reading.card.unwrap().id.into(),
                values => format!("{} {}", reading.card.unwrap().id, values[0].id),
            },
            Read::Which(readings) => readings.iter().filter_map(|one| Some(one.card?.id)).collect::<Vec<_>>().join(" or "),
            Read::Needs(open) => format!("{}?", open.card.id),
            Read::No => "no".into(),
            Read::Out(why) => why,
        }
    }

    #[test]
    fn requests_lead_to_their_cards() {
        let wrong: Vec<String> = include_str!("data/style-requests.tsv")
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .filter_map(|(request, wanted)| {
                let got = read(request);
                (got != wanted).then(|| format!("{request}: {got}, not {wanted}"))
            })
            .collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_choice_is_made_once_and_goes_back() {
        let kit = Kit::new();
        kit.sys.reply("omarchy-icons-current --id", "original\n");
        assert_eq!(planned(&kit, "icons.arcade", &[]), "omarchy-icons-set arcade");
        assert_eq!(planned(&kit, "icons.original", &[]), "Every app has its own icon already.");
        let back = way_back(&deed("icons.arcade", &[]), &kit.sys, &kit.paths).unwrap();
        run(&deed("icons.arcade", &[]), &kit.sys, &kit.paths).unwrap();
        assert!(kit.sys.ran("omarchy-icons-set arcade"));
        kit.sys.reply("omarchy-icons-current --id", "papercraft\n");
        assert_eq!(changed_since(&back, &kit.sys, &kit.paths).unwrap(), "The icon set was changed since, so it stays as it is");
        kit.sys.reply("omarchy-icons-current --id", "arcade\n");
        assert_eq!(changed_since(&back, &kit.sys, &kit.paths), None);
        undo(&back, &kit).unwrap();
        assert!(kit.sys.ran("omarchy-icons-set original"));
    }

    #[test]
    fn an_older_omarchy_has_no_icon_sets_and_one_dock() {
        let kit = Kit::new();
        kit.sys.missing("omarchy-icons-current");
        kit.sys
            .fail("omarchy-dock background", "no such setting")
            .fail("omarchy-bar get omarchy.power showPercentage", "not set");
        assert_eq!(planned(&kit, "icons.paper", &[]), NEWER);
        assert_eq!(planned(&kit, "dock.glassy", &[]), NEWER);
        // No value was ever set for this one, so it is off.
        assert_eq!(planned(&kit, "percent.off", &[]), "The bar does not show the percentage.");
        assert_eq!(planned(&kit, "percent.on", &[]), "omarchy-bar set omarchy.power showPercentage true --json");
    }

    fn write_bar(kit: &Kit, right: &[&str]) {
        let file = kit.paths.shell_json();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let right: Vec<Value> = right.iter().map(|id| json!({ "id": id })).collect();
        let all = json!({ "idle": { "lock": 600 }, "bar": { "layout": { "left": ["omarchy.menu"], "center": [{ "id": "omarchy.clock" }], "right": right } } });
        std::fs::write(file, all.to_string()).unwrap();
    }

    #[test]
    fn the_bar_goes_back_to_what_stood_on_it() {
        let kit = Kit::new();
        write_bar(&kit, &["omarchy.weather", "omarchy.power"]);
        assert_eq!(planned(&kit, "widget.off", &["omarchy.weather"]), "omarchy-plugin-disable omarchy.weather");
        assert_eq!(planned(&kit, "widget.on", &["omarchy.weather"]), "The weather is on the bar already.");
        assert_eq!(planned(&kit, "widget.left", &["omarchy.media"]), "The music player is not on the bar.");
        assert_eq!(planned(&kit, "widget.middle", &["omarchy.clock"]), "The clock is in the middle already.");
        assert_eq!(planned(&kit, "widget.right", &["omarchy.clock"]), "omarchy-bar move omarchy.clock --section right");
        let was = bar(&kit.paths).unwrap();
        let back = way_back(&deed("widget.off", &words(&["omarchy.weather"])), &kit.sys, &kit.paths).unwrap();
        write_bar(&kit, &["omarchy.power"]);
        undo(&back, &kit).unwrap();
        assert_eq!(bar(&kit.paths).unwrap(), was);
        // What else is in the file stays.
        assert_eq!(config(&kit.paths.shell_json()).unwrap()["idle"]["lock"], 600);
    }

    #[test]
    fn the_keyboard_light_goes_to_a_level() {
        let kit = Kit::new();
        assert_eq!(planned(&kit, "keylight.set", &["50"]), "This computer has no keyboard light that can be set.");
        kit.sys
            .reply("brightnessctl --list --machine-readable", "panel,backlight,500,50%,1000\nx::kbd_backlight,leds,0,0%,3\n");
        assert_eq!(planned(&kit, "keylight.set", &["100"]), "brightnessctl --device x::kbd_backlight set 3");
        assert_eq!(planned(&kit, "keylight.on", &[]), "brightnessctl --device x::kbd_backlight set 2");
        assert_eq!(planned(&kit, "keylight.set", &["0"]), "The keyboard light is that bright already.");
        let back = way_back(&deed("keylight.on", &[]), &kit.sys, &kit.paths).unwrap();
        undo(&back, &kit).unwrap();
        assert!(kit.sys.ran("brightnessctl --device x::kbd_backlight set 0"));
    }

    #[test]
    fn the_layout_goes_on_only_where_there_are_two() {
        let kit = Kit::new();
        let option = "hyprctl getoption input:kb_layout -j";
        kit.sys.reply(option, r#"{"option": "input:kb_layout", "str": "us", "set": true}"#);
        assert_eq!(planned(&kit, "layout.next", &[]), ONE_LAYOUT);
        kit.sys.reply(option, r#"{"option": "input:kb_layout", "str": "us,de", "set": true}"#);
        assert_eq!(planned(&kit, "layout.next", &[]), "omarchy-input-method cycle next");
        let back = way_back(&deed("layout.next", &[]), &kit.sys, &kit.paths).unwrap();
        undo(&back, &kit).unwrap();
        assert!(kit.sys.ran("omarchy-input-method cycle back"));
    }

    #[test]
    fn the_pictures_and_themes_go_around() {
        let kit = Kit::new();
        let folder = kit.paths.omarchy_state.join("current/theme/backgrounds");
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["1.jpg", "2.jpg", "3.png", "notes.txt"] {
            std::fs::write(folder.join(name), "").unwrap();
        }
        std::os::unix::fs::symlink(folder.join("1.jpg"), kit.paths.background()).unwrap();
        assert_eq!(picture_before(&kit.paths).unwrap(), folder.join("3.png"));
        kit.sys.reply("omarchy theme list", "Nord\nRose Pine\nWhite\n").reply("omarchy theme current", "White\n");
        assert_eq!(theme_by(1, &kit.sys).unwrap().1, "Nord");
        assert_eq!(theme_by(-1, &kit.sys).unwrap().1, "Rose Pine");
    }

    #[test]
    fn what_needs_the_password_runs_in_a_window_of_omarchy() {
        let kit = Kit::new();
        for id in [
            "fkeys.first",
            "touchpad.again",
            "write.japanese",
            "write.korean",
            "write.chinese",
            "write.zhuyin",
            "write.cangjie",
        ] {
            assert_eq!(cards::find(id).unwrap().at_most, cards::Enter::Twice, "{id}");
            run(&deed(id, &[]), &kit.sys, &kit.paths).unwrap();
            assert!(kit.sys.launched.borrow().last().unwrap().starts_with(WINDOW), "{id}");
        }
        kit.sys.reply("omarchy-device-keyboard-toprow", "fnkeys\n");
        assert_eq!(planned(&kit, "fkeys.first", &[]), "The top row is that way already.");
        kit.sys.reply("omarchy-device-keyboard-toprow", "unsupported\n");
        assert!(planned(&kit, "fkeys.media", &[]).contains("Fn + Esc"));
    }

    #[test]
    fn a_notification_is_opened_only_when_there_is_one() {
        let kit = Kit::new();
        kit.sys.reply("omarchy-shell notifications count", "0\n");
        assert_eq!(planned(&kit, "alerts.open", &[]), NO_ALERT);
        kit.sys.reply("omarchy-shell notifications count", "2\n");
        assert_eq!(planned(&kit, "alerts.open", &[]), "omarchy-shell notifications act");
        assert_eq!(planned(&kit, "alerts.drop", &[]), "omarchy-shell notifications dismissOne");
    }

    #[test]
    fn questions_say_what_is_there() {
        let kit = Kit::new();
        let told = |id: &str| tell(&deed(id, &[]), &kit.sys, &kit.paths).unwrap().text;
        write_bar(&kit, &["omarchy.power"]);
        assert!(told("ask.widgets").starts_with("The bar has the battery, the clock and the menu button. You can add the weather,"));
        kit.sys
            .reply("omarchy-icons-current --id", "arcade\n")
            .reply("omarchy-icons-list", "Original\nArcade\nPapercraft\n");
        assert_eq!(told("ask.icons"), "The icon set is Arcade. The others are Original and Papercraft.");
        assert_eq!(told("ask.keylight"), "This computer has no keyboard light that can be set.");
        assert!(told("ask.held").contains("deletes nothing"));
    }
}

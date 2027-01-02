//! Places of Omarchy's own that `apps.rs` opens, the programs it uses by default,
//! and how an app gets on this computer.

use super::*;
use crate::cards::{Effect, Names};

/// The menus inside Omarchy's menu. Each Omarchy has its own, so `part` looks first.
pub const MENUS: Names = &[
    ("install", "install", &["install", "installation", "install things", "install stuff", "add software"]),
    ("remove", "remove", &["remove", "uninstall", "removal", "delete", "remove software"]),
    ("update", "update", &["update", "updates", "upgrade"]),
    ("appearance", "appearance", &["appearance", "style", "styling", "look", "looks", "look and feel", "design"]),
    ("trigger", "trigger", &["trigger", "triggers"]),
    ("learn", "learn", &["learn", "learning", "help"]),
    (
        "system",
        "system",
        &["system", "power", "shutdown", "shut down", "power off", "session", "log out", "logout", "restart", "reboot"],
    ),
    ("trigger.capture", "capture", &["capture", "captures", "screen capture", "screenshot"]),
    (
        "trigger.capture.screenrecord",
        "screen recording",
        &["screen recording", "recording", "screenrecord", "record"],
    ),
    ("trigger.toggle", "toggle", &["toggle", "toggles", "switches", "on and off"]),
    ("trigger.hardware", "hardware", &["hardware", "device", "devices"]),
    ("trigger.share", "share", &["share", "sharing"]),
    ("trigger.reminder", "reminder", &["reminder", "reminders"]),
    ("trigger.tests", "speed test", &["speed test", "speed tests", "speedtest"]),
    (
        "setup.default",
        "defaults",
        &[
            "defaults",
            "default",
            "default apps",
            "default app",
            "default applications",
            "default programs",
            "default program",
        ],
    ),
    ("setup.default.browser", "default browser", &["default browser", "default web browser"]),
    ("setup.default.terminal", "default terminal", &["default terminal", "default console"]),
    ("setup.default.editor", "default editor", &["default editor", "default text editor", "default code editor"]),
    ("setup.security", "security", &["security", "security settings"]),
    ("setup.network", "network setup", &["network setup", "network settings", "network"]),
    ("setup.network.dns", "DNS", &["dns", "dns server", "dns servers", "dns settings"]),
    ("setup.plugin", "plugins", &["plugins", "plugin", "extensions", "omarchy plugins"]),
    ("setup.config", "config", &["config", "configuration", "config files"]),
    ("install.browser", "browser install", &["browser install", "install browser"]),
    ("install.editor", "editor install", &["editor install", "install editor"]),
    ("install.terminal", "terminal install", &["terminal install", "install terminal"]),
    (
        "install.service",
        "service install",
        &["service install", "services install", "install services", "install service"],
    ),
    ("install.ai", "AI install", &["ai install", "install ai"]),
    (
        "install.gaming",
        "gaming install",
        &["gaming install", "games install", "game install", "install games", "install gaming"],
    ),
    (
        "install.development",
        "development install",
        &["development install", "dev install", "install development", "programming languages", "developer tools"],
    ),
    ("install.style", "style install", &["style install", "install style"]),
    ("appearance.top-bar", "bar", &["bar", "menu bar", "top bar", "bar settings"]),
    ("appearance.dock", "dock", &["dock", "dock settings"]),
    ("update.channel", "update channel", &["update channel", "channel", "release channel", "channels"]),
];

/// What can be the browser, the terminal and the editor of Omarchy. The value is the
/// word its command takes.
pub const BROWSERS: Names = &[
    ("chromium", "Chromium", &["chromium"]),
    ("chrome", "Chrome", &["chrome", "google chrome"]),
    ("brave", "Brave", &["brave", "brave browser"]),
    ("brave-origin", "Brave Origin", &["brave origin"]),
    ("edge", "Edge", &["edge", "microsoft edge", "ms edge"]),
    ("firefox", "Firefox", &["firefox", "mozilla firefox", "mozilla"]),
    ("zen", "Zen", &["zen", "zen browser"]),
    ("ladybird", "Ladybird", &["ladybird"]),
];
pub const TERMINALS_SET: Names = &[
    ("alacritty", "Alacritty", &["alacritty"]),
    ("foot", "Foot", &["foot"]),
    ("ghostty", "Ghostty", &["ghostty", "ghosty"]),
    ("kitty", "Kitty", &["kitty"]),
];
pub const EDITORS: Names = &[
    ("nvim", "Neovim", &["neovim", "nvim", "neo vim", "lazyvim"]),
    ("code", "VSCode", &["vscode", "vs code", "visual studio code", "code", "visual studio"]),
    ("zed", "Zed", &["zed", "zed editor"]),
    ("sublime_text", "Sublime Text", &["sublime text", "sublime"]),
    ("helix", "Helix", &["helix", "hx"]),
    ("vim", "Vim", &["vim", "vi"]),
    ("emacs", "Emacs", &["emacs"]),
    ("cursor", "Cursor", &["cursor", "cursor editor"]),
    ("plain", "Plain", &["plain", "plain editor", "omarchy plain"]),
];

/// Settings files people change by hand, by their place in the home folder.
pub const CONFIGS: Names = &[
    (
        ".config/hypr/hyprland.lua",
        "the Hyprland settings",
        &["hyprland", "hypr", "hyprland.lua", "window manager"],
    ),
    (
        ".config/hypr/bindings.lua",
        "the key bindings",
        &["bindings", "keybindings", "keybinding", "key bindings", "keybinds", "bindings.lua", "hotkeys"],
    ),
    (".config/hypr/monitors.lua", "the monitor settings", &["monitors", "monitor", "monitors.lua"]),
    (".config/hypr/input.lua", "the input settings", &["input", "input.lua"]),
    (
        ".config/hypr/looknfeel.lua",
        "the look and feel settings",
        &["looknfeel", "looknfeel.lua", "look and feel", "look n feel"],
    ),
    (".config/hypr/autostart.lua", "the autostart file", &["autostart", "autostart.lua", "startup"]),
    (
        ".config/hypr/hyprsunset.conf",
        "the night light settings",
        &["hyprsunset", "hyprsunset.conf", "night light", "nightlight"],
    ),
    (".config/omarchy/shell.json", "the Omarchy shell settings", &["shell.json", "omarchy shell", "bar"]),
    (".bashrc", "the .bashrc", &["bashrc", ".bashrc", "bash", "shell"]),
    (".config/starship.toml", "the Starship prompt", &["starship", "starship.toml", "prompt", "shell prompt"]),
    (".config/tmux/tmux.conf", "the tmux settings", &["tmux", "tmux.conf"]),
    (".config/git/config", "the git settings", &["git", "gitconfig", ".gitconfig"]),
    (".config/alacritty/alacritty.toml", "the Alacritty settings", &["alacritty", "alacritty.toml"]),
    (".config/ghostty/config", "the Ghostty settings", &["ghostty"]),
    (".config/kitty/kitty.conf", "the Kitty settings", &["kitty", "kitty.conf"]),
    (".config/foot/foot.ini", "the Foot settings", &["foot", "foot.ini"]),
    (".config/btop/btop.conf", "the btop settings", &["btop", "btop.conf"]),
    (".XCompose", "the XCompose file", &["xcompose", ".xcompose", "compose key"]),
    (".ssh/config", "the SSH settings", &["ssh", "ssh config"]),
];

/// The address of Omarchy's own key for mail, calendar and a new mail. HEY comes with
/// Omarchy and is a web app.
const CALENDAR: &str = "https://app.hey.com/calendar/weeks/";
const NEW_MAIL: &str = "https://app.hey.com/messages/new?display=standalone&new_window=true";
/// Where a new mail starts, for the web apps of mail people add.
const NEW_MAILS: &[(&str, &str)] = &[
    ("mail.google.com", "https://mail.google.com/mail/?view=cm&fs=1"),
    ("outlook.", "https://outlook.office.com/mail/deeplink/compose"),
    ("app.fastmail.com", "https://app.fastmail.com/mail/compose"),
];
const CALENDARS: &[&str] = &["org.gnome.Calendar.desktop", "org.kde.merkuro.calendar.desktop", "org.kde.korganizer.desktop"];
const MANUAL: &str = "https://omarchy.org/manual/";
const POST: &str = "https://x.com/compose/post";

/// The deed for the cards of this file, or `None` for another one.
pub(super) fn work(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Option<Work>, String> {
    let with = deed.with.first().map_or("", String::as_str);
    Ok(Some(match deed.card.id {
        "open.calendar" => calendar(paths),
        "open.new_mail" => new_mail(paths),
        "open.post" => Work::open(POST),
        "open.passwords" => passwords(paths),
        "open.manual" if has_command("omarchy-launch-manual", paths) => Work::start(&["omarchy-launch-manual"], New::Any),
        "open.manual" => Work::open(MANUAL),
        "open.community" => Work::start(&["omarchy-launch-discord-community"], New::Any),
        "open.tmux" => Work::start(&["omarchy-launch-terminal-tmux"], New::Any),
        "open.docker" if folder_of("lazydocker").is_none() => {
            Work::nothing("lazydocker is not on this computer. To see what installs Docker, type: open the development install menu")
        }
        // It may ask for the password, and then Omarchy's own window does that.
        "open.docker" => Work::start(&["omarchy-launch-tui", "omarchy-launch-docker-tui"], New::Any),
        "open.versions" if has_command("omarchy-launch-versions", paths) => {
            Work::start(&["omarchy-launch-floating-terminal-with-presentation", "omarchy-launch-versions"], New::Any)
        }
        "open.versions" => Work::nothing("This Omarchy has no list of the versions. Ask for one app, such as: which version of Firefox is this"),
        "open.files_here" | "open.terminal_here" => in_the_same_folder(deed.card.id, sys, paths)?,
        "open.part" => part(named(with, MENUS)?, paths),
        "open.config" => config(named(with, CONFIGS)?, paths),
        "default.browser" => default("browser", named(with, BROWSERS)?, sys, paths)?,
        "default.terminal" => default("terminal", named(with, TERMINALS_SET)?, sys, paths)?,
        "default.editor" => default("editor", named(with, EDITORS)?, sys, paths)?,
        _ => return Ok(None),
    }))
}

/// The value and its name. A saved plan may hold another one.
fn named(with: &str, names: Names) -> Result<(&'static str, &'static str), String> {
    let known = names.iter().find(|(id, ..)| *id == with);
    known.map(|(id, says, _)| (*id, *says)).ok_or("that is not something Makase knows".into())
}

fn part((id, says): (&str, &str), paths: &Paths) -> Work {
    summon(id, paths).says(says)
}

/// The app or web app the user has for it, or the calendar of Omarchy's own key.
fn calendar(paths: &Paths) -> Work {
    if let Some(app) = CALENDARS.iter().find(|id| find(id, paths).is_some_and(|entry| !entry.hidden)) {
        return open_app(app, paths);
    }
    match web_app(paths, |link| link.contains("calendar.google.com") || link.contains("/calendar")) {
        Some(app) => open_app(&app, paths),
        None => Work::open(CALENDAR),
    }
}

/// The web app on this computer whose address fits.
fn web_app(paths: &Paths, fits: fn(&str) -> bool) -> Option<String> {
    let all = entries(paths).0;
    all.into_iter()
        .find(|entry| !entry.hidden && entry.app.web.as_deref().is_some_and(fits))
        .map(|entry| entry.app.id)
}

/// A mail app gets an address without anybody in it, and then it shows an empty mail.
fn new_mail(paths: &Paths) -> Work {
    let apps = crate::slot::MAIL_APPS.iter().filter(|id| find(id, paths).is_some_and(|entry| !entry.hidden));
    let apps: Vec<&&str> = apps.collect();
    let set = crate::slot::set_for("email", paths).filter(|set| apps.iter().any(|app| **app == set));
    if let Some(app) = set.or_else(|| apps.first().map(|app| app.to_string())) {
        return Work::start(&["uwsm-app", "--", "gtk-launch", &app, "mailto:"], New::Any);
    }
    let has = |(part, _): &&(&str, &str)| {
        entries(paths)
            .0
            .iter()
            .any(|entry| !entry.hidden && entry.app.web.as_deref().is_some_and(|link| link.contains(part)))
    };
    Work::open(NEW_MAILS.iter().find(has).map_or(NEW_MAIL, |(_, link)| link))
}

/// The one that is there. Omarchy comes without any, and its own key for passwords
/// then opens the window that installs 1Password.
fn passwords(paths: &Paths) -> Work {
    let all = nicknames().filter(|(name, ..)| *name == "password manager");
    let mut here = all.filter(|(_, id, _)| find(id, paths).is_some_and(|entry| !entry.hidden));
    match here.next() {
        Some((_, id, _)) => open_app(id, paths),
        None => Work {
            about: Some("None is on this computer. Omarchy's own is 1Password, and its window installs it first.".into()),
            effect: Some(Effect::Asks),
            ..Work::start(&["omarchy-launch-1password"], New::Any)
        },
    }
}

/// The folder a terminal is in. That is the window in use, if it is one, or else the
/// terminal used last. Omarchy's own command says which folder it is.
fn in_the_same_folder(card: &str, sys: &dyn System, paths: &Paths) -> Result<Work, String> {
    let has_one = |window: &Window| {
        let class = window.id.class.to_lowercase();
        TERMINALS.iter().any(|known| known.eq_ignore_ascii_case(&class)) || class.contains("folio") || class.starts_with("org.omarchy.")
    };
    let active = hypr::active(sys)?.filter(has_one);
    let Some(window) = active.or_else(|| hypr::windows(sys).ok()?.into_iter().find(|window| has_one(window))) else {
        return Ok(Work::nothing("No terminal is open."));
    };
    let said = sys.ask("omarchy-cmd-terminal-cwd", &[window.id.pid.to_string()]).map_err(|why| why.to_string())?;
    let folder = PathBuf::from(said.stdout.trim_end_matches('\n'));
    if !said.ok || !folder.is_absolute() || !folder.is_dir() {
        return Ok(Work::nothing("Makase cannot tell which folder the terminal is in."));
    }
    let work = if card == "open.files_here" {
        Work::show(&folder, paths)
    } else {
        terminal_at(&folder, paths)
    };
    Ok(Work {
        about: Some(short(&folder, paths)),
        ..work
    })
}

/// The editor of Omarchy with a file of the user's. It is not made if it is not there.
fn config((place, says): (&str, &str), paths: &Paths) -> Work {
    let path = paths.home.join(place);
    if !path.is_file() {
        return Work::nothing(format!("There is no ~/{place} here.")).says(says);
    }
    let mut work = Work::start(&["omarchy-launch-editor", &path.to_string_lossy()], New::Any).says(says);
    if let Job::Start { reads, .. } = &mut work.job {
        *reads = Some(format!("omarchy-launch-editor ~/{place}"));
    }
    work
}

/// The program for it, as Omarchy's command looks for it.
fn program_of(value: &str) -> &str {
    match value {
        "chrome" => "google-chrome-stable",
        "edge" => "microsoft-edge-stable",
        "zen" => "zen-browser",
        "zed" => "zeditor",
        "sublime_text" => "subl",
        other => other,
    }
}

/// What is set now, as Omarchy's command says it.
fn default_now(kind: &str, sys: &dyn System) -> Option<String> {
    let said = sys.ask("omarchy", &words(&["default", kind])).ok().filter(|out| out.ok)?;
    let now = said.stdout.trim().to_string();
    // It says `subl` for what it takes as `sublime_text`.
    Some(match now.as_str() {
        "subl" => "sublime_text".into(),
        "zeditor" => "zed".into(),
        _ => now,
    })
}

fn default(kind: &str, (value, says): (&str, &str), sys: &dyn System, paths: &Paths) -> Result<Work, String> {
    let old = (kind == "editor" && value == "plain" && !has_command("omarchy-launch-manual", paths)) || (value == "ladybird" && !has_command("omarchy-launch-manual", paths));
    if old {
        return Ok(Work::nothing(format!("This Omarchy cannot make {says} the default {kind}.")).says(says));
    }
    if default_now(kind, sys).is_some_and(|now| now == value) {
        return Ok(Work::nothing(format!("{says} is the default {kind} already.")).says(says));
    }
    let line = ["omarchy", "default", kind, value];
    if folder_of(program_of(value)).is_none() {
        return Ok(Work {
            about: Some(format!("{says} is not on this computer. Omarchy's own window installs it first.")),
            effect: Some(Effect::Asks),
            ..Work::start(&line, New::Any).says(says)
        });
    }
    // For Chrome it may open a window that asks for the password.
    let work = if value == "chrome" {
        Work::start(&line, New::Any)
    } else {
        Work::new(Job::Set(words(&line)))
    };
    Ok(work.says(says))
}

/// The way back from another default. Nothing if Omarchy did not say what it was.
pub(super) fn default_back(card: &str, sys: &dyn System) -> Back {
    let kind = card.trim_start_matches("default.");
    match default_now(kind, sys) {
        Some(was) => Back::Deed {
            owner: cards::Owner::Apps.name().into(),
            what: DEFAULT.into(),
            on: None,
            was: json!({ "kind": kind, "value": was }),
        },
        None => Back::None,
    }
}

pub(super) const DEFAULT: &str = "default";

pub(super) fn set_back(was: &Value, sys: &dyn System) -> Result<(), String> {
    let kind = was["kind"].as_str().unwrap_or_default();
    let names = match kind {
        "browser" => BROWSERS,
        "terminal" => TERMINALS_SET,
        "editor" => EDITORS,
        _ => return Err("the journal does not say what it was".into()),
    };
    let (value, _) = named(was["value"].as_str().unwrap_or_default(), names)?;
    set(&words(&["omarchy", "default", kind, value]), sys)
}

pub(super) fn set(line: &[String], sys: &dyn System) -> Result<(), String> {
    let out = sys.run(&line[0], &line[1..]).map_err(|why| why.to_string())?;
    if out.ok {
        Ok(())
    } else {
        Err(format!("Omarchy said no: {}", shown(out.stderr.trim())))
    }
}

/// The entry of Omarchy's menu that installs this app, such as Install > Gaming > Steam.
pub fn install_route(app: &cards::Value) -> Option<&'static str> {
    let names = all_names(&app.says, &app.id);
    let fits = |id: &str, label: &str| {
        let last = id.rsplit('.').next().unwrap_or(id);
        let label = label.rsplit(" > ").next().unwrap_or(label);
        [label, last, label.trim_end_matches(" Desktop")].iter().any(|name| names.contains(&squash(name)))
    };
    let kinds = ["browser", "service", "editor", "terminal", "ai", "gaming", "development"];
    let mut all = crate::routes::ROUTES
        .iter()
        .filter(|(id, ..)| id.split('.').nth(1).is_some_and(|kind| id.starts_with("install.") && kinds.contains(&kind)));
    all.find(|(id, label, _)| fits(id, label)).map(|(id, ..)| *id)
}

/// Whether an app is on this computer.
pub(super) fn installed(id: &str, paths: &Paths) -> String {
    match app(id, paths) {
        Ok(entry) => format!("{} is installed.", entry.app.name),
        Err(_) => format!("{} is not installed.", name_of(id)),
    }
}

/// The version of the package an app came with.
pub(super) fn version(id: &str, sys: &dyn System, paths: &Paths) -> Result<String, String> {
    let entry = match app(id, paths) {
        Ok(entry) => entry,
        Err(_) => return Ok(format!("{} is not installed.", name_of(id))),
    };
    let name = &entry.app.name;
    if entry.app.web.is_some() {
        return Ok(format!("{name} is a web app, so it has no version of its own."));
    }
    let file = paths.app_dirs.iter().map(|dir| dir.join(id)).find(|file| file.is_file());
    let file = file.or_else(|| folder_of(entry.words.first()?).map(|bin| bin.join(&entry.words[0])));
    let said = file.and_then(|file| sys.ask("pacman", &words(&["-Qo", &file.to_string_lossy()])).ok()).filter(|out| out.ok);
    // "/usr/share/applications/firefox.desktop is owned by firefox 1:134.0-1"
    let version = said.and_then(|out| {
        let last = out.stdout.split_whitespace().last()?.to_string();
        let bare = last.split_once(':').map_or(last.as_str(), |(_, rest)| rest);
        Some(bare.rsplit_once('-').map_or(bare, |(front, _)| front).to_string())
    });
    Ok(version.map_or_else(
        || format!("Makase cannot tell the version of {name}. It is from no package of this computer."),
        |version| format!("{name} is at version {version}."),
    ))
}

#[cfg(test)]
mod tests {
    use crate::cards::tests::Kit;
    use crate::cards::Read;
    use crate::menu::tests::{with_menu, MENU_4_5, MENU_4_6};

    #[test]
    fn every_menu_is_on_one_of_the_two_omarchys() {
        for menu in [MENU_4_5, MENU_4_6] {
            let there = crate::menu::entries(&with_menu(menu));
            let gone: Vec<&str> = super::MENUS.iter().map(|(id, ..)| *id).filter(|id| !there.iter().any(|(other, _)| other == id)).collect();
            assert!(gone.is_empty(), "{gone:?}");
        }
    }

    #[test]
    fn a_folder_anywhere_opens_when_it_is_there() {
        let kit = Kit::new();
        let card = |request: &str| match crate::reader::read(request, &kit.here()) {
            Read::One(reading) => reading.values.first().map(|value| value.id.clone()).unwrap_or_default(),
            _ => "none".into(),
        };
        assert_eq!(card("open /tmp in files"), "/tmp");
        assert_eq!(card("open the folder /tmp"), "/tmp");
    }
}

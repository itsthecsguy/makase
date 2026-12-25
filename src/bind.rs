//! Keybindings. The model supplies a key combo and a typed target. This
//! module writes the Lua line, so no model text is ever run as code.

use crate::action::{Action, BindTarget};
use crate::lua::{self, Token};
use crate::policy::{self, clean_word, LAUNCHERS, MENUS, PANELS};

const MODIFIERS: &[&str] = &["SUPER", "SHIFT", "CTRL", "ALT"];

/// Keys with a name. This is how a reply spells them, and how Omarchy's own
/// keybinding list prints them.
pub const NAMED_KEYS: &[&str] = &[
    "RETURN",
    "SPACE",
    "TAB",
    "ESCAPE",
    "BACKSPACE",
    "DELETE",
    "INSERT",
    "HOME",
    "END",
    "PAGEUP",
    "PAGEDOWN",
    "LEFT",
    "RIGHT",
    "UP",
    "DOWN",
    "COMMA",
    "PERIOD",
    "SLASH",
    "BACKSLASH",
    "SEMICOLON",
    "APOSTROPHE",
    "GRAVE",
    "MINUS",
    "EQUAL",
    "BRACKETLEFT",
    "BRACKETRIGHT",
    "PRINT",
    "CAPSLOCK",
    "MENU",
];

/// Other things people call those keys.
const KEY_ALIASES: &[(&str, &str)] = &[
    ("ENTER", "RETURN"),
    ("ESC", "ESCAPE"),
    ("DEL", "DELETE"),
    ("INS", "INSERT"),
    ("PGUP", "PAGEUP"),
    ("PGDN", "PAGEDOWN"),
    ("PRIOR", "PAGEUP"),
    ("NEXT", "PAGEDOWN"),
    ("PRINTSCREEN", "PRINT"),
    ("DOT", "PERIOD"),
    ("BACKTICK", "GRAVE"),
];

/// The few names XKB spells in a way no one types.
const XKB_NAMES: &[(&str, &str)] = &[("PAGEUP", "Page_Up"), ("PAGEDOWN", "Page_Down"), ("CAPSLOCK", "Caps_Lock")];

/// Keys that type a mark, by the mark. Omarchy's keybinding list prints GRAVE
/// as `~`.
const MARKS: &[(&str, &str)] = &[
    (",", "COMMA"),
    (".", "PERIOD"),
    ("/", "SLASH"),
    ("\\", "BACKSLASH"),
    (";", "SEMICOLON"),
    ("'", "APOSTROPHE"),
    ("`", "GRAVE"),
    ("~", "GRAVE"),
    ("-", "MINUS"),
    ("=", "EQUAL"),
    ("[", "BRACKETLEFT"),
    ("]", "BRACKETRIGHT"),
];

/// Window manager actions a key can be bound to: (name, label, Lua). The Lua
/// is copied from Omarchy 4.5.0's own default bindings.
pub const DO: &[(&str, &str, &str)] = &[
    ("close-window", "Close window", "hl.dsp.window.close()"),
    ("close-all-windows", "Close all windows", "\"omarchy-hyprland-window-close-all\""),
    ("fullscreen", "Full screen", "hl.dsp.window.fullscreen({ mode = \"fullscreen\" })"),
    ("maximize", "Full width", "hl.dsp.window.fullscreen({ mode = \"maximized\" })"),
    ("toggle-floating", "Toggle window floating/tiling", "hl.dsp.window.float({ action = \"toggle\" })"),
    ("toggle-split", "Toggle window split", "hl.dsp.layout(\"togglesplit\")"),
    ("pop-window", "Pop window out (float & pin)", "\"omarchy-hyprland-window-pop\""),
    ("minimize", "Minimize window to the dock", "\"omarchy-hyprland-window-minimize\""),
    ("focus-left", "Focus on left window", "hl.dsp.focus({ direction = \"l\" })"),
    ("focus-right", "Focus on right window", "hl.dsp.focus({ direction = \"r\" })"),
    ("focus-up", "Focus on above window", "hl.dsp.focus({ direction = \"u\" })"),
    ("focus-down", "Focus on below window", "hl.dsp.focus({ direction = \"d\" })"),
    ("swap-left", "Swap window to the left", "hl.dsp.window.swap({ direction = \"l\" })"),
    ("swap-right", "Swap window to the right", "hl.dsp.window.swap({ direction = \"r\" })"),
    ("swap-up", "Swap window up", "hl.dsp.window.swap({ direction = \"u\" })"),
    ("swap-down", "Swap window down", "hl.dsp.window.swap({ direction = \"d\" })"),
    ("wider", "Make window wider", "hl.dsp.window.resize({ x = 100, y = 0, relative = true })"),
    ("narrower", "Make window narrower", "hl.dsp.window.resize({ x = -100, y = 0, relative = true })"),
    ("taller", "Make window taller", "hl.dsp.window.resize({ x = 0, y = 100, relative = true })"),
    ("shorter", "Make window shorter", "hl.dsp.window.resize({ x = 0, y = -100, relative = true })"),
    ("next-window", "Focus on next window", "hl.dsp.window.cycle_next()"),
    ("previous-window", "Focus on previous window", "hl.dsp.window.cycle_next({ next = false })"),
    ("next-workspace", "Next workspace", "hl.dsp.focus({ workspace = \"m+1\" })"),
    ("previous-workspace", "Previous workspace", "hl.dsp.focus({ workspace = \"m-1\" })"),
    ("last-workspace", "Former workspace", "hl.dsp.focus({ workspace = \"previous_per_monitor\" })"),
    ("next-monitor", "Focus on next monitor", "hl.dsp.focus({ monitor = \"+1\" })"),
    ("previous-monitor", "Focus on previous monitor", "hl.dsp.focus({ monitor = \"-1\" })"),
    ("window-to-left-monitor", "Move window to left monitor", "o.workspaces.move_window_to_monitor(\"l\")"),
    ("window-to-right-monitor", "Move window to right monitor", "o.workspaces.move_window_to_monitor(\"r\")"),
    ("scratchpad", "Toggle scratchpad", "hl.dsp.workspace.toggle_special(\"scratchpad\")"),
    (
        "window-to-scratchpad",
        "Move window to scratchpad",
        "hl.dsp.window.move({ workspace = \"special:scratchpad\", follow = false })",
    ),
    ("toggle-group", "Toggle window grouping", "hl.dsp.group.toggle()"),
    ("cycle-layout", "Cycle workspace layout", "\"omarchy-hyprland-workspace-layout-toggle\""),
    ("color-picker", "Color picker", "\"pkill hyprpicker || hyprpicker -a\""),
    ("show-keybindings", "Keybindings", "\"omarchy-menu-keybindings\""),
    ("play-pause", "Play or pause", "{ ipc = \"media.playPause\" }"),
    ("next-track", "Next track", "{ ipc = \"media.next\" }"),
    ("previous-track", "Previous track", "{ ipc = \"media.previous\" }"),
];

/// `workspace-3` and `window-to-workspace-3` are built, not listed.
fn numbered(name: &str) -> Option<(String, String)> {
    let (label, call, digits) = match name.strip_prefix("window-to-workspace-") {
        Some(n) => ("Move window to workspace", "o.workspaces.move_window", n),
        None => ("Switch to workspace", "o.workspaces.focus", name.strip_prefix("workspace-")?),
    };
    let n = digits.parse::<u8>().ok().filter(|n| (1..=10).contains(n) && digits == n.to_string().as_str())?;
    Some((format!("{label} {n}"), format!("{call}({n})")))
}

/// The label and the Lua for a window manager action.
pub fn action(name: &str) -> Option<(String, String)> {
    numbered(name).or_else(|| DO.iter().find(|(n, _, _)| *n == name).map(|(_, label, lua)| (label.to_string(), lua.to_string())))
}

/// Every name `action` accepts, for the grammar and the training scripts.
pub fn action_names() -> Vec<String> {
    let mut names: Vec<String> = DO.iter().map(|(n, _, _)| n.to_string()).collect();
    for n in 1..=10 {
        names.push(format!("workspace-{n}"));
        names.push(format!("window-to-workspace-{n}"));
    }
    names
}

fn key_name(key: &str) -> String {
    let upper = key.to_uppercase();
    if let Some((_, name)) = KEY_ALIASES.iter().find(|(alias, _)| *alias == upper) {
        return name.to_string();
    }
    // Single letters and named keys read better uppercase. Other names, such
    // as XF86AudioPlay, keep their case.
    if key.len() == 1 || NAMED_KEYS.contains(&upper.as_str()) || is_function_key(&upper) {
        upper
    } else {
        key.to_string()
    }
}

fn is_function_key(upper: &str) -> bool {
    upper.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=24).contains(&n))
}

fn split(keys: &str) -> Result<(Vec<String>, String), String> {
    let parts: Vec<&str> = keys.split('+').map(str::trim).collect();
    if parts.iter().any(|p| p.is_empty()) {
        return Err("a keybinding looks like SUPER + E".into());
    }
    let (key, mods) = parts.split_last().unwrap();
    let mut out: Vec<String> = Vec::new();
    for m in mods {
        let upper = m.to_uppercase();
        let upper = if upper == "CONTROL" { "CTRL".to_string() } else { upper };
        if !MODIFIERS.contains(&upper.as_str()) {
            return Err(format!("`{m}` is not a modifier. Use SUPER, SHIFT, CTRL or ALT"));
        }
        if out.contains(&upper) {
            return Err(format!("`{upper}` appears twice"));
        }
        out.push(upper);
    }
    if key.len() > 24 || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!("`{key}` is not a key name"));
    }
    if MODIFIERS.contains(&key.to_uppercase().as_str()) {
        return Err("the last part must be a key, not a modifier".into());
    }
    Ok((out, key_name(key)))
}

fn join(mods: &[String], key: &str) -> String {
    mods.iter().map(String::as_str).chain([key]).collect::<Vec<_>>().join(" + ")
}

/// Turns `super+shift+e` into `SUPER + SHIFT + E`, or explains what is wrong.
pub fn normal_form(keys: &str) -> Result<String, String> {
    let (mods, key) = split(keys)?;
    Ok(join(&mods, &key))
}

/// The same, with the one rule the training rows and the guesses in `draft` are
/// held to: a letter needs a modifier. It is for keys to bind and to unbind
/// alike, so what else may not be bound is up to `keys_to_bind`.
pub fn normalize_keys(keys: &str) -> Result<String, String> {
    let (mods, key) = split(keys)?;
    if mods.is_empty() && (key.len() == 1 || ["SPACE", "RETURN", "TAB", "BACKSPACE", "DELETE", "ESCAPE"].contains(&key.as_str())) {
        return Err(format!("binding {key} on its own would stop it typing. Add a modifier, like SUPER + {key}"));
    }
    Ok(join(&mods, &key))
}

/// The same for keys that are about to be bound. A key on its own is fine when
/// it is not one people type with, such as F9. Shift is no help with a letter
/// or a mark, because the two of them type as well.
pub fn keys_to_bind(keys: &str) -> Result<String, String> {
    const EDITS: &[&str] = &["SPACE", "RETURN", "TAB", "BACKSPACE", "DELETE", "ESCAPE", "LEFT", "RIGHT", "UP", "DOWN"];
    let (mods, key) = split(keys)?;
    let types = key.len() == 1 || MARKS.iter().any(|(_, name)| *name == key);
    let normal = join(&mods, &key);
    if mods.is_empty() && (types || EDITS.contains(&key.as_str())) || types && mods == ["SHIFT"] {
        return Err(format!(
            "binding {normal} would take it away from every app you type in. Add a modifier, like SUPER + {normal}"
        ));
    }
    Ok(normal)
}

/// The name of the key that types this mark.
pub fn mark_key(mark: &str) -> Option<&'static str> {
    MARKS.iter().find(|(typed, _)| *typed == mark).map(|(_, name)| *name)
}

/// Whether a name out of `normal_form` is a key and not just any word. Names
/// Makase has no list of, such as `XF86AudioPlay` and `KP_Enter`, count too.
pub fn is_key(name: &str) -> bool {
    is_named(name) || name.contains('_') || name.to_uppercase().starts_with("XF86")
}

/// Whether every keyboard layout has a name for this key.
fn is_named(key: &str) -> bool {
    NAMED_KEYS.contains(&key) || is_function_key(key) || (key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// The same form for a key that is sent rather than bound: `HOME`, or
/// `CTRL + LEFT`. Only keys every keyboard layout has a name for.
pub fn normalize_sent(keys: &str) -> Result<String, String> {
    let (mods, key) = split(keys)?;
    if !is_named(&key) {
        return Err(format!("`{key}` is not a key Makase can send"));
    }
    Ok(join(&mods, &key))
}

pub fn check_label(label: &str) -> Result<(), String> {
    clean_word(label, 40).map_err(|e| format!("label: {e}"))
}

/// A plain program name: no spaces, no flags, nothing a shell would read.
pub fn check_program(name: &str) -> Result<(), String> {
    if policy::is_id(name) {
        Ok(())
    } else {
        Err(format!("`{name}` is not a plain program name"))
    }
}

/// How a program runs, as its desktop entry tells it.
#[derive(Debug, PartialEq, Eq)]
enum Runs {
    InAWindow,
    InATerminal,
    /// The entry opens a site with Omarchy's own launcher. No program has the
    /// name of the entry.
    AsAWebApp,
}

/// Reads one `.desktop` file. Returns the program its `Exec` line starts and
/// whether it asks for a terminal.
fn desktop_entry(text: &str) -> Option<(String, bool)> {
    let mut in_main = false;
    let mut exec = None;
    let mut terminal = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
        } else if in_main {
            if let Some(value) = line.strip_prefix("Exec=") {
                // `env FOO=1 /usr/bin/app %U` starts `app`.
                let mut words = value.split_whitespace().skip_while(|word| *word == "env" || word.contains('='));
                let mut program = words.next()?.trim_matches('"').rsplit('/').next()?.to_lowercase();
                // `omarchy launch webapp` is `omarchy-launch-webapp`.
                if program == "omarchy" {
                    for word in words.take_while(|word| word.chars().all(|c| c.is_ascii_lowercase())) {
                        program = format!("{program}-{word}");
                    }
                }
                exec = Some(program);
            } else if let Some(value) = line.strip_prefix("Terminal=") {
                terminal = value.eq_ignore_ascii_case("true");
            }
        }
    }
    exec.map(|program| (program, terminal))
}

/// Whether this machine has a program of this name: a command on the path, or
/// a desktop entry with the name in its file name.
pub fn is_here(name: &str, app_dirs: &[std::path::PathBuf]) -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|dir| dir.join(name).is_file())
        || app_dirs.iter().filter_map(|dir| std::fs::read_dir(dir).ok()).flatten().flatten().any(|entry| {
            let file = entry.file_name().to_string_lossy().to_lowercase();
            file.strip_suffix(".desktop").is_some_and(|stem| stem.split(['.', '-', '_', ' ']).any(|part| part == name))
        })
}

fn how_it_runs(name: &str, app_dirs: &[std::path::PathBuf]) -> Option<Runs> {
    let name = name.to_lowercase();
    let mut found = None;
    for dir in app_dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for file in entries.flatten().map(|entry| entry.path()) {
            if file.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            let Some((program, terminal)) = std::fs::read_to_string(&file).ok().as_deref().and_then(desktop_entry) else {
                continue;
            };
            // `obsidian.desktop`, `md.obsidian.Obsidian.desktop`, or any entry that starts `obsidian`.
            if program == name || stem == name || stem.rsplit('.').next() == Some(name.as_str()) {
                if program.starts_with("omarchy-") && program.contains("webapp") {
                    found = found.or(Some(Runs::AsAWebApp));
                } else if terminal {
                    found = Some(Runs::InATerminal);
                } else {
                    return Some(Runs::InAWindow);
                }
            }
        }
    }
    found
}

/// The model has to guess whether an unfamiliar program opens a window or
/// needs a terminal. When the machine has a desktop entry for it, the entry
/// decides. Without one the model's pick stands.
pub fn settle_program(target: BindTarget, app_dirs: &[std::path::PathBuf]) -> BindTarget {
    let (BindTarget::Launch(name) | BindTarget::Tui(name)) = &target else {
        return target;
    };
    match how_it_runs(name, app_dirs) {
        Some(Runs::InAWindow | Runs::AsAWebApp) => BindTarget::Launch(name.clone()),
        Some(Runs::InATerminal) => BindTarget::Tui(name.clone()),
        None => target,
    }
}

/// Names in `WEBAPP_ALIASES` that are also programs people install. The
/// training rows bind `dropbox` as a program twice as often as a web app, so
/// a reply that names one of these as a program is left alone.
const ALSO_PROGRAMS: &[&str] = &["dropbox", "onedrive", "coda"];

/// The model sometimes answers "bind super+k to kagi" with a program called
/// `kagi`. Kagi is a website, and no training row starts a program of that
/// name. When a binding names a web app Makase knows as if it were a program,
/// and this machine has no desktop entry for such a program, the binding
/// opens the web app. A label that only repeats the name becomes the site's
/// own, and any other label stays.
///
/// `said_terminal` is whether the request has a word for a terminal. With
/// one, a terminal program stays what it is: `claude` and `gemini` are web
/// apps and command-line tools both, and a tool on the PATH has no desktop
/// entry to tell by.
pub fn settle_webapp(action: Action, said_terminal: bool, app_dirs: &[std::path::PathBuf]) -> Action {
    let Action::Bind { keys, label, target } = action else {
        return action;
    };
    let site = match &target {
        BindTarget::Tui(_) if said_terminal => None,
        BindTarget::Launch(name) | BindTarget::Tui(name) if !ALSO_PROGRAMS.contains(&name.as_str()) => {
            let program = |runs| matches!(runs, Runs::InAWindow | Runs::InATerminal);
            webapp(name).filter(|_| !how_it_runs(name, app_dirs).is_some_and(program)).map(|site| (name, site))
        }
        _ => None,
    };
    let Some((name, (known, link))) = site else {
        return Action::Bind { keys, label, target };
    };
    let label = if crate::hints::same(&label, name) || crate::hints::same(&label, known) {
        known.to_string()
    } else {
        label
    };
    Action::Bind {
        keys,
        label,
        target: BindTarget::Webapp(link.to_string()),
    }
}

/// Programs that run in a terminal, by the name people use and, where it is
/// another, the command that starts them. Taken from the package lists of Arch
/// Linux: the description says so, and the command is in the package. `TUIS`
/// in `hints.rs` has the ones the training rows know, and a name on neither
/// list is taken for a desktop app.
fn terminal_program(name: &str) -> Option<&'static str> {
    let trained = crate::hints::TUIS.iter().find(|known| **known == name).copied();
    trained.or_else(|| {
        include_str!("terminal.txt").lines().find_map(|line| {
            let (known, command) = line.split_once(' ').unwrap_or((line, line));
            (known == name).then_some(command)
        })
    })
}

/// Puts a terminal program in a terminal when nothing on this machine says how
/// it runs. A desktop entry, where there is one, is asked later and decides.
pub fn settle_terminal(action: Action, app_dirs: &[std::path::PathBuf]) -> Action {
    match action {
        Action::Bind {
            keys,
            label,
            target: BindTarget::Launch(name),
        } => {
            let command = terminal_program(&name).filter(|_| how_it_runs(&name, app_dirs).is_none());
            Action::Bind {
                keys,
                label,
                target: command.map_or(BindTarget::Launch(name), |command| BindTarget::Tui(command.into())),
            }
        }
        other => other,
    }
}

/// This plugin's own id. `makase setup` binds a key to it. It is not in the
/// grammar, so the model can never pick it.
pub const SELF_PANEL: &str = "io.github.itsthecsguy.makase";

fn known(value: &str, list: &[&str], what: &str) -> Result<(), String> {
    if list.contains(&value) {
        Ok(())
    } else {
        Err(format!("`{value}` is not {what} Makase knows"))
    }
}

pub fn check_target(target: &BindTarget) -> Result<(), String> {
    match target {
        BindTarget::Omarchy(v) => known(v, LAUNCHERS, "an Omarchy app"),
        BindTarget::Menu(v) => known(v, MENUS, "an Omarchy menu"),
        BindTarget::Panel(v) if v == SELF_PANEL => Ok(()),
        BindTarget::Panel(v) => known(v, PANELS, "a panel"),
        BindTarget::Launch(v) | BindTarget::Tui(v) => check_program(v),
        BindTarget::Webapp(url) => check_url(url),
        BindTarget::Key(chord) => match normalize_sent(chord) {
            Ok(normal) if normal == *chord => Ok(()),
            Ok(normal) => Err(format!("write the key as {normal}")),
            Err(e) => Err(e),
        },
        BindTarget::Do(name) => action(name).map(|_| ()).ok_or(format!("`{name}` is not a window action Makase knows")),
        BindTarget::Run(argv) => {
            let rule = policy::find(argv).ok_or(format!("Makase does not run `omarchy {}`", argv.join(" ")))?;
            policy::check(rule, argv)
        }
    }
}

pub fn check_url(url: &str) -> Result<(), String> {
    let ok = url.starts_with("https://") && url.len() <= 200 && url.chars().all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '\'' | '\\' | '`' | '<' | '>'));
    if ok {
        Ok(())
    } else {
        Err("that needs a plain https:// address".into())
    }
}

/// The label for a target that names itself, so the model does not have to
/// make one up. Targets that open an app keep the label the model wrote.
pub fn label_for(target: &BindTarget) -> Option<String> {
    match target {
        BindTarget::Key(chord) => Some(format!("Send {chord}")),
        BindTarget::Do(name) => action(name).map(|(label, _)| label),
        BindTarget::Run(argv) => policy::find(argv).map(|rule| policy::summary(rule, argv).chars().take(40).collect()),
        _ => None,
    }
}

/// What a binding to an Omarchy launcher, a menu or a panel is called when
/// the request gives it no name. In the same order as `LAUNCHERS`, `MENUS`
/// and `PANELS`. The compact reply form leaves a label out when it is the
/// one here, so the model writes a label only when the user asked for one.
pub const LAUNCHER_LABELS: &[&str] = &["Browser", "Terminal", "Editor", "File manager", "Spotify", "Signal", "1Password"];
pub const MENU_LABELS: &[&str] = &[
    "Omarchy menu",
    "Apps",
    "Capture menu",
    "Toggle menu",
    "Hardware menu",
    "System menu",
    "Background menu",
    "Theme menu",
    "Share menu",
];
pub const PANEL_LABELS: &[&str] = &["Clipboard", "Emojis", "Audio", "Bluetooth", "Monitor", "Clock", "Network", "Power"];

/// Web apps people name without an address: a short name the compact reply
/// form writes, the label the binding gets, and where it opens. The model
/// picks a name from this list and never spells one of these addresses.
pub const WEBAPP_ALIASES: &[(&str, &str, &str)] = &[
    ("youtube", "YouTube", "https://youtube.com"),
    ("github", "GitHub", "https://github.com"),
    ("gmail", "Gmail", "https://mail.google.com"),
    ("chatgpt", "ChatGPT", "https://chatgpt.com"),
    ("claude", "Claude", "https://claude.ai"),
    ("grok", "Grok", "https://grok.com"),
    ("x", "X", "https://x.com"),
    ("reddit", "Reddit", "https://reddit.com"),
    ("whatsapp", "WhatsApp", "https://web.whatsapp.com"),
    ("googlecalendar", "Google Calendar", "https://calendar.google.com"),
    ("googlemaps", "Google Maps", "https://maps.google.com"),
    ("googlephotos", "Google Photos", "https://photos.google.com"),
    ("googledrive", "Google Drive", "https://drive.google.com"),
    ("googledocs", "Google Docs", "https://docs.google.com"),
    ("notion", "Notion", "https://notion.so"),
    ("linear", "Linear", "https://linear.app"),
    ("figma", "Figma", "https://figma.com"),
    ("hackernews", "Hacker News", "https://news.ycombinator.com"),
    ("hey", "HEY", "https://app.hey.com"),
    ("basecamp", "Basecamp", "https://basecamp.com"),
    ("netflix", "Netflix", "https://netflix.com"),
    ("twitch", "Twitch", "https://twitch.tv"),
    ("linkedin", "LinkedIn", "https://linkedin.com"),
    ("wikipedia", "Wikipedia", "https://wikipedia.org"),
    ("amazon", "Amazon", "https://amazon.com"),
    ("spotifyweb", "Spotify Web", "https://open.spotify.com"),
    ("discordweb", "Discord Web", "https://discord.com/app"),
    ("telegramweb", "Telegram Web", "https://web.telegram.org"),
    ("protonmail", "Proton Mail", "https://mail.proton.me"),
    ("outlook", "Outlook", "https://outlook.com"),
    ("trello", "Trello", "https://trello.com"),
    ("jira", "Jira", "https://atlassian.net"),
    ("gitlab", "GitLab", "https://gitlab.com"),
    ("stackoverflow", "Stack Overflow", "https://stackoverflow.com"),
    ("vercel", "Vercel", "https://vercel.com"),
    ("cloudflare", "Cloudflare", "https://dash.cloudflare.com"),
    ("huggingface", "Hugging Face", "https://huggingface.co"),
    ("perplexity", "Perplexity", "https://perplexity.ai"),
    ("gemini", "Gemini", "https://gemini.google.com"),
    ("bluesky", "Bluesky", "https://bsky.app"),
    ("mastodon", "Mastodon", "https://mastodon.social"),
    ("instagram", "Instagram", "https://instagram.com"),
    ("facebook", "Facebook", "https://facebook.com"),
    ("messenger", "Messenger", "https://messenger.com"),
    ("duolingo", "Duolingo", "https://duolingo.com"),
    ("todoist", "Todoist", "https://todoist.com"),
    ("fastmail", "Fastmail", "https://app.fastmail.com"),
    ("substack", "Substack", "https://substack.com"),
    ("excalidraw", "Excalidraw", "https://excalidraw.com"),
    ("monkeytype", "Monkeytype", "https://monkeytype.com"),
    ("lichess", "Lichess", "https://lichess.org"),
    ("chesscom", "Chess.com", "https://chess.com"),
    ("applemusic", "Apple Music", "https://music.apple.com"),
    ("youtubemusic", "YouTube Music", "https://music.youtube.com"),
    ("soundcloud", "SoundCloud", "https://soundcloud.com"),
    ("zoomweb", "Zoom Web", "https://app.zoom.us"),
    ("slackweb", "Slack Web", "https://app.slack.com"),
    ("canva", "Canva", "https://canva.com"),
    ("miro", "Miro", "https://miro.com"),
    ("asana", "Asana", "https://app.asana.com"),
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com"),
    ("google", "Google", "https://google.com"),
    ("bing", "Bing", "https://bing.com"),
    ("pinterest", "Pinterest", "https://pinterest.com"),
    ("tiktok", "TikTok", "https://tiktok.com"),
    ("threads", "Threads", "https://threads.net"),
    ("tumblr", "Tumblr", "https://tumblr.com"),
    ("medium", "Medium", "https://medium.com"),
    ("lobsters", "Lobsters", "https://lobste.rs"),
    ("producthunt", "Product Hunt", "https://producthunt.com"),
    ("stripe", "Stripe", "https://dashboard.stripe.com"),
    ("paypal", "PayPal", "https://paypal.com"),
    ("wise", "Wise", "https://wise.com"),
    ("coinbase", "Coinbase", "https://coinbase.com"),
    ("calendly", "Calendly", "https://calendly.com"),
    ("dropbox", "Dropbox", "https://dropbox.com"),
    ("onedrive", "OneDrive", "https://onedrive.live.com"),
    ("icloud", "iCloud", "https://icloud.com"),
    ("protondrive", "Proton Drive", "https://drive.proton.me"),
    ("protoncalendar", "Proton Calendar", "https://calendar.proton.me"),
    ("yahoomail", "Yahoo Mail", "https://mail.yahoo.com"),
    ("googlemeet", "Google Meet", "https://meet.google.com"),
    ("googlekeep", "Google Keep", "https://keep.google.com"),
    ("googlesheets", "Google Sheets", "https://sheets.google.com"),
    ("googleslides", "Google Slides", "https://slides.google.com"),
    ("googletranslate", "Google Translate", "https://translate.google.com"),
    ("googlenews", "Google News", "https://news.google.com"),
    ("deepl", "DeepL", "https://deepl.com"),
    ("wolframalpha", "Wolfram Alpha", "https://wolframalpha.com"),
    ("overleaf", "Overleaf", "https://overleaf.com"),
    ("replit", "Replit", "https://replit.com"),
    ("codepen", "CodePen", "https://codepen.io"),
    ("stackblitz", "StackBlitz", "https://stackblitz.com"),
    ("kaggle", "Kaggle", "https://kaggle.com"),
    ("colab", "Colab", "https://colab.research.google.com"),
    ("arxiv", "arXiv", "https://arxiv.org"),
    ("sentry", "Sentry", "https://sentry.io"),
    ("netlify", "Netlify", "https://app.netlify.com"),
    ("railway", "Railway", "https://railway.app"),
    ("supabase", "Supabase", "https://supabase.com/dashboard"),
    ("firebase", "Firebase", "https://console.firebase.google.com"),
    ("awsconsole", "AWS Console", "https://console.aws.amazon.com"),
    ("azureportal", "Azure Portal", "https://portal.azure.com"),
    ("digitalocean", "DigitalOcean", "https://cloud.digitalocean.com"),
    ("npm", "npm", "https://npmjs.com"),
    ("pypi", "PyPI", "https://pypi.org"),
    ("dockerhub", "Docker Hub", "https://hub.docker.com"),
    ("mdn", "MDN", "https://developer.mozilla.org"),
    ("regex101", "Regex101", "https://regex101.com"),
    ("bitbucket", "Bitbucket", "https://bitbucket.org"),
    ("codeberg", "Codeberg", "https://codeberg.org"),
    ("mistral", "Mistral", "https://chat.mistral.ai"),
    ("copilot", "Copilot", "https://copilot.microsoft.com"),
    ("deepseek", "DeepSeek", "https://chat.deepseek.com"),
    ("poe", "Poe", "https://poe.com"),
    ("openrouter", "OpenRouter", "https://openrouter.ai"),
    ("midjourney", "Midjourney", "https://midjourney.com"),
    ("suno", "Suno", "https://suno.com"),
    ("raindrop", "Raindrop", "https://app.raindrop.io"),
    ("readwise", "Readwise", "https://readwise.io"),
    ("instapaper", "Instapaper", "https://instapaper.com"),
    ("feedly", "Feedly", "https://feedly.com"),
    ("goodreads", "Goodreads", "https://goodreads.com"),
    ("letterboxd", "Letterboxd", "https://letterboxd.com"),
    ("imdb", "IMDb", "https://imdb.com"),
    ("disney", "Disney+", "https://disneyplus.com"),
    ("primevideo", "Prime Video", "https://primevideo.com"),
    ("hulu", "Hulu", "https://hulu.com"),
    ("plex", "Plex", "https://app.plex.tv"),
    ("crunchyroll", "Crunchyroll", "https://crunchyroll.com"),
    ("tidal", "Tidal", "https://listen.tidal.com"),
    ("deezer", "Deezer", "https://deezer.com"),
    ("bandcamp", "Bandcamp", "https://bandcamp.com"),
    ("strava", "Strava", "https://strava.com"),
    ("airbnb", "Airbnb", "https://airbnb.com"),
    ("ebay", "eBay", "https://ebay.com"),
    ("etsy", "Etsy", "https://etsy.com"),
    ("khanacademy", "Khan Academy", "https://khanacademy.org"),
    ("coursera", "Coursera", "https://coursera.org"),
    ("udemy", "Udemy", "https://udemy.com"),
    ("leetcode", "LeetCode", "https://leetcode.com"),
    ("keybr", "Keybr", "https://keybr.com"),
    ("bbc", "BBC", "https://bbc.com"),
    ("theverge", "The Verge", "https://theverge.com"),
    ("arstechnica", "Ars Technica", "https://arstechnica.com"),
    ("windy", "Windy", "https://windy.com"),
    ("speedtest", "Speedtest", "https://speedtest.net"),
    ("photopea", "Photopea", "https://photopea.com"),
    ("tldraw", "tldraw", "https://tldraw.com"),
    ("whimsical", "Whimsical", "https://whimsical.com"),
    ("clickup", "ClickUp", "https://app.clickup.com"),
    ("airtable", "Airtable", "https://airtable.com"),
    ("coda", "Coda", "https://coda.io"),
    ("workflowy", "Workflowy", "https://workflowy.com"),
    ("ticktick", "TickTick", "https://ticktick.com"),
    ("toggl", "Toggl", "https://track.toggl.com"),
    ("loom", "Loom", "https://loom.com"),
    ("teams", "Teams", "https://teams.microsoft.com"),
    ("pocketcasts", "Pocket Casts", "https://pocketcasts.com"),
    ("overcast", "Overcast", "https://overcast.fm"),
    ("zulip", "Zulip", "https://zulipchat.com"),
    ("kagi", "Kagi", "https://kagi.com"),
];

/// The label and address of a web app from `WEBAPP_ALIASES`.
pub fn webapp(slug: &str) -> Option<(&'static str, &'static str)> {
    WEBAPP_ALIASES.iter().find(|(name, _, _)| *name == slug).map(|(_, label, link)| (*label, *link))
}

/// The label a binding gets when the reply names none: the app's own name.
/// `None` for a target that has no name to give.
pub fn default_label(target: &BindTarget) -> Option<String> {
    let listed = |names: &[&str], labels: &[&str], value: &str| names.iter().position(|name| *name == value).and_then(|at| labels.get(at)).map(|label| label.to_string());
    match target {
        BindTarget::Omarchy(name) => listed(LAUNCHERS, LAUNCHER_LABELS, name),
        BindTarget::Menu(name) => listed(MENUS, MENU_LABELS, name),
        BindTarget::Panel(name) => listed(PANELS, PANEL_LABELS, name),
        BindTarget::Launch(id) if !id.is_empty() => Some(crate::hints::capital(id)),
        BindTarget::Tui(id) if !id.is_empty() => Some(id.clone()),
        BindTarget::Webapp(link) => crate::hints::site(link).map(|name| crate::hints::capital(&name)),
        _ => label_for(target),
    }
}

pub fn lua_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// One word of a command line, quoted unless it is plainly safe bare.
fn shell_word(word: &str) -> String {
    if !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || "._%+:/=-".contains(c)) {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

fn xkb(key: &str) -> &str {
    XKB_NAMES.iter().find(|(name, _)| *name == key).map_or(key, |(_, xkb)| xkb)
}

/// `keys` as Hyprland should read them.
fn lua_keys(keys: &str) -> String {
    let (mods, key) = split(keys).unwrap_or_default();
    join(&mods, xkb(&key))
}

/// Pressing `chord` once. Hyprland's one-call send_shortcut can leave the
/// key stuck down, so this is the press-then-release pair Omarchy uses for
/// its own copy and paste keys.
fn send(chord: &str) -> String {
    let (mods, key) = split(chord).unwrap_or_default();
    let (mods, key) = (lua_string(&mods.join(" ")), lua_string(xkb(&key)));
    let state = |s: &str| format!("hl.dispatch(hl.dsp.send_key_state({{ mods = {mods}, key = {key}, state = \"{s}\" }}))");
    format!(
        "function() {} hl.timer(function() {} end, {{ timeout = 50, type = \"oneshot\" }}) end",
        state("down"),
        state("up")
    )
}

/// The keys Omarchy binds by key code: the digit row and the marks around it.
const KEY_CODES: &[(&str, &str)] = &[
    ("1", "code:10"),
    ("2", "code:11"),
    ("3", "code:12"),
    ("4", "code:13"),
    ("5", "code:14"),
    ("6", "code:15"),
    ("7", "code:16"),
    ("8", "code:17"),
    ("9", "code:18"),
    ("0", "code:19"),
    ("MINUS", "code:20"),
    ("EQUAL", "code:21"),
    ("BRACKETLEFT", "code:34"),
    ("BRACKETRIGHT", "code:35"),
    ("GRAVE", "code:49"),
];

/// Every way Hyprland may have this chord on record. It matches an unbind by
/// the text the binding was made with, ignoring case and spaces, so modifier
/// order matters, and so does a key code.
fn spellings(keys: &str) -> Vec<String> {
    let (mods, key) = split(keys).unwrap_or_default();
    let code = KEY_CODES.iter().find(|(name, _)| *name == key).map(|(_, code)| *code);
    let mut orders: Vec<Vec<String>> = vec![Vec::new()];
    for _ in 0..mods.len() {
        orders = orders
            .into_iter()
            .flat_map(|order| {
                mods.iter()
                    .filter(|m| !order.contains(m))
                    .map(|m| order.iter().cloned().chain([m.clone()]).collect())
                    .collect::<Vec<Vec<String>>>()
            })
            .collect();
    }
    let mut out = Vec::new();
    for order in &orders {
        out.push(join(order, xkb(&key)));
        if let Some(code) = code {
            out.push(join(order, code));
        }
    }
    out
}

/// Lua that removes whatever is bound to `keys`.
pub fn render_unbind(keys: &str) -> String {
    let all = spellings(keys);
    if let [only] = all.as_slice() {
        return format!("hl.unbind({})", lua_string(only));
    }
    render_unbind_all(&all)
}

fn render_unbind_all(all: &[String]) -> String {
    let list: Vec<String> = all.iter().map(|k| lua_string(k)).collect();
    format!("for _, keys in ipairs({{ {} }}) do hl.unbind(keys) end", list.join(", "))
}

/// The line added to `bindings.lua`. Inputs must already be validated.
pub fn render(keys: &str, label: &str, target: &BindTarget, replace: bool) -> String {
    let table = |field: &str, value: &str| format!("{{ {field} = {} }}", lua_string(value));
    let (what, options) = match target {
        BindTarget::Omarchy(v) => (table("omarchy", v), ""),
        BindTarget::Launch(v) => (table("launch", v), ""),
        BindTarget::Webapp(v) => (table("webapp", v), ""),
        BindTarget::Tui(v) => (table("tui", v), ""),
        BindTarget::Menu(v) => (table("menu", v), ""),
        BindTarget::Panel(v) => (table("panel", v), ""),
        BindTarget::Key(chord) => (send(chord), ", { repeating = true }"),
        BindTarget::Do(name) => (action(name).map(|(_, lua)| lua).unwrap_or_else(|| "nil".into()), ""),
        BindTarget::Run(argv) => {
            let words: Vec<String> = argv.iter().map(|w| shell_word(w)).collect();
            (lua_string(&format!("omarchy {}", words.join(" "))), "")
        }
    };
    let bind = format!("o.bind({}, {}, {what}{options})", lua_string(&lua_keys(keys)), lua_string(label));
    if replace {
        format!("{} {bind}", render_unbind(keys))
    } else {
        bind
    }
}

/// The keys of a chord under Makase's own names, in one order. A list may
/// have the mark on a key, the name XKB has for it or its code.
fn chord_tokens(chord: &str) -> Vec<String> {
    let named = |token: &str| {
        let xkb = XKB_NAMES.iter().chain(KEY_CODES).find(|(_, xkb)| xkb.eq_ignore_ascii_case(token)).map(|(name, _)| *name);
        let token = mark_key(token).or(xkb).map_or_else(|| token.to_uppercase(), String::from);
        if token == "CONTROL" {
            "CTRL".into()
        } else {
            token
        }
    };
    let mut tokens: Vec<String> = chord.split(|c: char| c == '+' || c.is_whitespace()).filter(|t| !t.is_empty()).map(named).collect();
    tokens.sort();
    tokens
}

/// Whether two chords are the same keys, in whatever order the modifiers are.
pub fn same_chord(one: &str, other: &str) -> bool {
    chord_tokens(one) == chord_tokens(other)
}

/// How the comment at the end of a line of Makase's starts. The id of the
/// change that wrote the line comes after it.
const MARK: &str = "-- makase:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    Unbind,
    OpenTheBox,
    Other,
    /// No call, but a `return` or a `goto` that may skip what comes after it.
    Leave,
}

/// A call in `bindings.lua` that binds a key or lets one go.
#[derive(Debug, Clone)]
pub struct Call {
    /// The number of its line, from 0.
    pub line: usize,
    /// `None` when they are not plain text, so it may be about any key.
    pub keys: Option<Vec<String>>,
    pub does: Does,
    /// Whether Lua is certain to run it, once, when it gets there.
    pub sure: bool,
    pub text: String,
    /// The comment Makase put after it.
    pub mark: Option<String>,
}

impl Call {
    /// The key it binds, where it can be read.
    pub fn key(&self) -> &str {
        self.keys.as_ref().and_then(|keys| keys.first()).map_or("", String::as_str)
    }

    /// Whether it names `keys`, or lets go of every key.
    pub fn names(&self, keys: &str) -> bool {
        self.keys.iter().flatten().any(|own| same_chord(own, keys) || own.eq_ignore_ascii_case("all"))
    }

    /// Whether it may be about `keys`.
    pub fn is_about(&self, keys: &str) -> bool {
        self.names(keys) || self.keys.is_none() && self.does != Does::Leave
    }

    /// Whether it is certain to take away what `earlier` bound.
    fn frees(&self, earlier: &Call) -> bool {
        let bare = |keys: &str| keys.replace(char::is_whitespace, "").to_uppercase();
        let gone = |own: &String| own.eq_ignore_ascii_case("all") || bare(own) == bare(earlier.key());
        self.does == Does::Unbind && self.sure && earlier.keys.is_some() && self.keys.iter().flatten().any(gone)
    }

    /// The change of Makase's that wrote it.
    pub fn change(&self) -> Option<&str> {
        self.mark.as_ref()?.strip_prefix(MARK)?.split_once('.').map(|(id, _)| id)
    }

    /// Whether setup wrote it for the text box.
    pub fn is_setups(&self) -> bool {
        self.does == Does::OpenTheBox && self.mark.is_some()
    }
}

/// Every call in `bindings.lua` that binds or unbinds, in the order Lua reads
/// them. This is all Makase goes by when it says what a key does or takes a line
/// out. `None` when the file cannot be followed to its end.
pub fn calls(text: &str) -> Option<Vec<Call>> {
    let (comments, code): (Vec<Token>, Vec<Token>) = lua::tokens(text)?.into_iter().partition(|t| t.text.starts_with("--"));
    let line = |at: usize| text[..at].matches('\n').count();
    let word = |n: usize| code.get(n).map_or("", |t| t.text);
    let plain = |n: usize| {
        let text = word(n);
        let quoted = || text.strip_prefix(['"', '\''])?.strip_suffix(['"', '\'']);
        let bare = text.strip_prefix("[[").and_then(|rest| rest.strip_suffix("]]")).or_else(quoted)?;
        (!bare.contains('\\')).then(|| bare.to_string())
    };
    let joined = |from: usize, to: usize| code[from..to.min(code.len())].iter().map(|t| t.text).collect::<String>().replace(' ', "");
    let mut out = Vec::new();
    for (n, token) in code.iter().enumerate() {
        let leaves = !token.in_function && (token.text == "return" && token.depth > 0 || token.text == "goto");
        let is_omarchys = n >= 2 && word(n - 1) == "." && ["o", "hl"].contains(&word(n - 2));
        // Lua takes a call with one string without the round brackets.
        let in_brackets = word(n + 1) == "(";
        let is_called = in_brackets || word(n + 1).starts_with(['"', '\'', '[', '{']);
        // `{ bind = 1 }` has nothing to do with keys. `local b = o.bind` may.
        let binds = ["bind", "unbind", "rebind", "bind_toggle", "bind_hold"].contains(&token.text) && (is_omarchys || is_called);
        if !leaves && !binds {
            continue;
        }
        let mut start = n;
        // The mark that closes it is the first one no deeper than its name.
        let mut end = (n + 2..code.len()).find(|&at| code[at].depth <= token.depth).unwrap_or(n);
        let mut keys = None;
        if is_omarchys {
            start = n - 2;
            if !in_brackets {
                keys = plain(n + 1).map(|keys| vec![keys]);
                end = (n + 1).min(code.len() - 1);
            } else if [",", ")"].contains(&word(n + 3)) {
                keys = plain(n + 2).map(|keys| vec![keys]);
            }
            if let Some(from) = code[..n].iter().rposition(|t| t.text == "for").filter(|_| keys.is_none()) {
                // The loop `render_unbind` writes.
                let list: Vec<String> = (from..n).filter_map(&plain).collect();
                if joined(from, n + 5) == render_unbind_all(&list).replace(' ', "") {
                    (start, end, keys) = (from, n + 4, Some(list));
                }
            }
        }
        // A call that is part of something longer may not run at all.
        let before = start.checked_sub(1).map_or(";", &word);
        let stands_alone = before.ends_with(|c: char| c.is_alphanumeric() || "_\"')}];".contains(c)) && !["and", "or", "not", "return"].contains(&before);
        let opens = (n..end).any(|at| word(at) == "panel" && word(at + 1) == "=" && plain(at + 2).as_deref() == Some(SELF_PANEL));
        let call = Call {
            line: line(token.at),
            sure: keys.is_some() && stands_alone && code[start].depth == 0,
            keys,
            does: match token.text {
                _ if leaves => Does::Leave,
                "unbind" => Does::Unbind,
                _ if opens => Does::OpenTheBox,
                _ => Does::Other,
            },
            text: text[code[start].at..code[end].at + code[end].text.len()].to_string(),
            mark: None,
        };
        if token.text == "rebind" {
            out.push(Call {
                does: Does::Unbind,
                ..call.clone()
            });
        }
        out.push(call);
    }
    // A line someone added to is no longer Makase's to take out.
    for comment in comments.iter().filter(|t| t.text.starts_with(MARK)) {
        let (at, mark) = (line(comment.at), comment.text.trim_end());
        let on_it = |call: &&mut Call| call.line == at;
        let mut texts: Vec<String> = out.iter_mut().filter(on_it).map(|call| call.text.clone()).collect();
        // `o.rebind` is two calls in one.
        texts.dedup();
        let whole = text.lines().nth(at).is_some_and(|line| line.trim() == format!("{} {mark}", texts.join(" ")));
        let key = out.iter_mut().rfind(on_it).map(|call| call.key().to_string()).unwrap_or_default();
        if whole && out.iter_mut().filter(on_it).all(|call| call.is_about(&key)) {
            out.iter_mut().filter(on_it).for_each(|call| call.mark = Some(mark.to_string()));
        }
    }
    Some(out)
}

/// The call in a line setup wrote for the text box.
pub fn setups_call(line: &str) -> Option<Call> {
    calls(line)?.into_iter().find(Call::is_setups)
}

/// The calls that bind something, for certain or not, which no later one is
/// certain to take away.
pub fn live(calls: &[Call]) -> impl Iterator<Item = &Call> {
    let binds = |call: &Call| matches!(call.does, Does::OpenTheBox | Does::Other);
    let stays = move |(n, call): &(usize, &Call)| binds(call) && !calls[n + 1..].iter().any(|later| later.frees(call));
    calls.iter().enumerate().filter(stays).map(|(_, call)| call)
}

/// Those that name `keys`. One press runs them all.
pub fn on<'a>(calls: &'a [Call], keys: &str) -> Vec<&'a Call> {
    live(calls).filter(|call| call.names(keys)).collect()
}

/// Whether the file leaves open what `keys` do. A call may not run, or be about
/// any key, or let go of a key in other words than those that bound it.
pub fn is_unclear(calls: &[Call], keys: &str) -> bool {
    let misses = |n: usize, call: &Call| call.does == Does::Unbind && on(&calls[..n], keys).iter().any(|earlier| !call.frees(earlier));
    calls.iter().enumerate().any(|(n, call)| call.is_about(keys) && (!call.sure || misses(n, call)))
}

/// The call that makes `keys` open the box and do nothing else.
pub fn opener<'a>(calls: &'a [Call], keys: &str) -> Option<&'a Call> {
    match on(calls, keys)[..] {
        [only] if only.sure && only.does == Does::OpenTheBox => Some(only),
        _ => None,
    }
}

/// The calls that give the box a key.
pub fn box_calls(calls: &[Call]) -> impl Iterator<Item = &Call> {
    live(calls).filter(|call| call.does == Does::OpenTheBox)
}

/// Looks for `keys` in the output of `omarchy menu keybindings --print` and
/// returns what it is bound to now.
///
/// Each line is `<chord> → <description>`, as in `SUPER SHIFT + B  → Browser`.
/// Two chords for one action share a line as `SUPER + W / SUPER + Q`.
/// Modifier order and spacing vary, so chords compare as token sets.
pub fn find_conflict(listing: &str, keys: &str) -> Option<String> {
    conflicts(listing, keys).into_iter().next()
}

/// All that `keys` are bound to now. One key can do two things.
pub fn conflicts(listing: &str, keys: &str) -> Vec<String> {
    let wanted = chord_tokens(keys);
    let does = |line: &str| {
        let (chords, rest) = line.split_once('→')?;
        let description = rest.split('\t').next().unwrap_or("").trim();
        let named = if description.is_empty() { "another action" } else { description };
        chords.split(" / ").any(|chord| chord_tokens(chord) == wanted).then(|| named.to_string())
    };
    listing.lines().filter_map(does).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_desktop_entry_shows_that_a_program_is_here() {
        let dir = std::env::temp_dir().join(format!("makase-here-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for file in ["com.example.Wrike.desktop", "notes-bin.desktop", "readme.txt"] {
            std::fs::write(dir.join(file), "").unwrap();
        }
        let here = |name: &str| is_here(name, std::slice::from_ref(&dir));
        assert!(here("wrike") && here("notes") && here("sh"));
        assert!(!here("readme") && !here("wrik") && !here("brightnes"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_desktop_entry_settles_window_or_terminal() {
        let dir = std::env::temp_dir().join(format!("makase-apps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let entry = |file: &str, body: &str| std::fs::write(dir.join(file), format!("[Desktop Entry]\nType=Application\n{body}\n")).unwrap();
        entry("md.obsidian.Obsidian.desktop", "Exec=/usr/bin/obsidian %U\nTerminal=false");
        entry("btop.desktop", "Exec=btop\nTerminal=true");
        entry("signal-desktop.desktop", "Exec=env LANG=C signal-desktop --no-sandbox %U");
        entry("vim.desktop", "Exec=vim %F\nTerminal=true\n[Desktop Action new]\nExec=gvim\nTerminal=false");
        entry("notes.txt", "Exec=notes\nTerminal=true");
        let dirs = [dir.join("missing"), dir.clone()];
        let launch = |name: &str| BindTarget::Launch(name.into());
        let tui = |name: &str| BindTarget::Tui(name.into());

        assert_eq!(settle_program(tui("obsidian"), &dirs), launch("obsidian"));
        assert_eq!(settle_program(launch("Obsidian"), &dirs), launch("Obsidian"));
        assert_eq!(settle_program(launch("btop"), &dirs), tui("btop"));
        assert_eq!(settle_program(tui("signal-desktop"), &dirs), launch("signal-desktop"));
        assert_eq!(settle_program(launch("vim"), &dirs), tui("vim"));
        // No entry: the model's pick stands.
        assert_eq!(settle_program(tui("lazygit"), &dirs), tui("lazygit"));
        assert_eq!(settle_program(launch("notes"), &dirs), launch("notes"));
        // A site the user added opens in a window, however the launcher is spelled.
        entry("MySite.desktop", "Exec=omarchy-launch-webapp https://my.site");
        entry("Other.desktop", "Exec=omarchy launch webapp https://other.site\nTerminal=false");
        for name in ["mysite", "other"] {
            assert_eq!(settle_program(tui(name), &dirs), launch(name));
            assert_eq!(settle_program(launch(name), &dirs), launch(name));
        }
        // A program of the same name comes first.
        entry("vim-site.vim.desktop", "Exec=omarchy-launch-webapp https://vim.org");
        assert_eq!(settle_program(launch("vim"), &dirs), tui("vim"));
        // Other targets pass through.
        assert_eq!(
            settle_program(BindTarget::Webapp("https://x.com".into()), &dirs),
            BindTarget::Webapp("https://x.com".into())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_web_app_named_as_a_program_opens_as_the_web_app() {
        let dir = std::env::temp_dir().join(format!("makase-sites-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("notion.desktop"), "[Desktop Entry]\nExec=notion-app %U\n").unwrap();
        let dirs = [dir.clone()];
        let bound = |label: &str, target: BindTarget| Action::Bind {
            keys: "SUPER + K".into(),
            label: label.into(),
            target,
        };
        let launch = |name: &str| BindTarget::Launch(name.into());
        let tui = |name: &str| BindTarget::Tui(name.into());
        let web = |link: &str| BindTarget::Webapp(link.into());

        // The four the 0.3.2 model gets wrong in the hand-written tests.
        assert_eq!(settle_webapp(bound("Kagi", launch("kagi")), false, &dirs), bound("Kagi", web("https://kagi.com")));
        assert_eq!(settle_webapp(bound("linear", tui("linear")), false, &dirs), bound("Linear", web("https://linear.app")));
        assert_eq!(settle_webapp(bound("Claude", launch("claude")), false, &[]), bound("Claude", web("https://claude.ai")));
        assert_eq!(settle_webapp(bound("Notion", launch("notion")), false, &[]), bound("Notion", web("https://notion.so")));
        // A terminal program stays one when the request said terminal. Without
        // the word, the model's own pick of a terminal is not enough to go by.
        assert_eq!(settle_webapp(bound("claude", tui("claude")), true, &[]), bound("claude", tui("claude")));
        assert_eq!(settle_webapp(bound("claude", tui("claude")), false, &[]), bound("Claude", web("https://claude.ai")));
        assert_eq!(settle_webapp(bound("Claude", launch("claude")), true, &[]), bound("Claude", web("https://claude.ai")));
        // The site's own spelling of its name, unless the request gave another label.
        assert_eq!(
            settle_webapp(bound("Chatgpt", launch("chatgpt")), false, &dirs),
            bound("ChatGPT", web("https://chatgpt.com"))
        );
        assert_eq!(
            settle_webapp(bound("hacker news", tui("hackernews")), false, &dirs),
            bound("Hacker News", web("https://news.ycombinator.com"))
        );
        assert_eq!(settle_webapp(bound("Search", launch("kagi")), false, &dirs), bound("Search", web("https://kagi.com")));
        // A program this machine has stays a program.
        assert_eq!(settle_webapp(bound("Notion", launch("notion")), false, &dirs), bound("Notion", launch("notion")));
        // So does one people install under the same name, and anything Makase does not know.
        for name in ["dropbox", "onedrive", "coda", "obsidian", "zellij", "kagi-desktop", "Kagi", ""] {
            assert_eq!(settle_webapp(bound("X", launch(name)), false, &[]), bound("X", launch(name)), "{name}");
            assert_eq!(settle_webapp(bound("X", tui(name)), false, &[]), bound("X", tui(name)), "{name}");
        }
        for name in ALSO_PROGRAMS {
            assert!(webapp(name).is_some(), "{name} is not a web app Makase knows");
        }
        // Omarchy comes with launchers for some sites. Those are no programs.
        for (file, exec) in [
            ("ChatGPT.desktop", "omarchy-launch-webapp https://chatgpt.com"),
            ("HEY.desktop", "omarchy-webapp-handler-hey %u"),
            ("X.desktop", "/usr/bin/omarchy-launch-webapp https://x.com/"),
            ("netflix.desktop", "omarchy-launch-or-focus-webapp Netflix https://www.netflix.com/"),
            ("Trello.desktop", "omarchy launch webapp https://trello.com"),
            ("figma.desktop", "figma-linux %U"),
        ] {
            std::fs::write(dir.join(file), format!("[Desktop Entry]\nExec={exec}\n")).unwrap();
        }
        for (name, label, link) in [
            ("chatgpt", "ChatGPT", "https://chatgpt.com"),
            ("hey", "HEY", "https://app.hey.com"),
            ("x", "X", "https://x.com"),
            ("netflix", "Netflix", "https://netflix.com"),
            ("trello", "Trello", "https://trello.com"),
        ] {
            assert_eq!(settle_webapp(bound(label, launch(name)), false, &dirs), bound(label, web(link)), "{name}");
        }
        assert_eq!(settle_webapp(bound("Figma", launch("figma")), false, &dirs), bound("Figma", launch("figma")));
        // Nothing else is touched.
        for action in [
            bound("Mail", web("https://app.hey.com")),
            bound("Browser", BindTarget::Omarchy("browser".into())),
            bound("Apps", BindTarget::Menu("kagi".into())),
            bound("Toggle the night light", BindTarget::Run(vec!["toggle".into(), "nightlight".into()])),
            Action::Start { program: "kagi".into() },
            Action::Cmd {
                argv: vec!["dock".into(), "pin".into(), "kagi".into()],
            },
            Action::Unbind { keys: "SUPER + K".into() },
        ] {
            assert_eq!(settle_webapp(action.clone(), false, &[]), action);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalizes_keys() {
        assert_eq!(normalize_keys("super+shift+e").unwrap(), "SUPER + SHIFT + E");
        assert_eq!(normalize_keys("SUPER + Return").unwrap(), "SUPER + RETURN");
        assert_eq!(normalize_keys("control + alt + F5").unwrap(), "CTRL + ALT + F5");
        assert_eq!(normalize_keys("super + enter").unwrap(), "SUPER + RETURN");
        assert_eq!(normalize_keys("ctrl + pgdn").unwrap(), "CTRL + PAGEDOWN");
        assert_eq!(normalize_keys("f9").unwrap(), "F9");
        assert_eq!(normalize_keys("XF86AudioPlay").unwrap(), "XF86AudioPlay");
    }

    #[test]
    fn refuses_bad_keys() {
        for bad in [
            "e",
            "SUPER",
            "SUPER + ",
            "HYPER + E",
            "SUPER + SUPER + E",
            "SUPER + SHIFT",
            "SUPER + \")",
            "SUPER + a b",
            "SPACE",
            "7",
            // A mark is typed as well, and so is a capital letter.
            "COMMA",
            "grave",
            "BracketLeft",
            "SHIFT + E",
            "shift+1",
            "SHIFT + SLASH",
            // Every app moves its cursor with these.
            "LEFT",
            "up",
        ] {
            assert!(keys_to_bind(bad).is_err(), "{bad}");
        }
        let good = "PRINT, HOME, CAPSLOCK, MENU, PAGEUP, F1, XF86AudioPlay, SHIFT + F5, SHIFT + PRINT, SHIFT + SPACE, \
                    SHIFT + INSERT, SHIFT + LEFT, SUPER + COMMA, SUPER + SHIFT + E, ALT + E, CTRL + SHIFT + SLASH";
        for good in good.split(", ") {
            assert_eq!(keys_to_bind(good).unwrap(), good);
        }
    }

    #[test]
    fn a_guess_and_a_training_row_may_have_a_key_that_is_not_to_be_bound() {
        // The guesses go to the model, so a rule about binding must not change them.
        for (request, guess) in [
            ("unbind shift+e", "U SHIFT+E"),
            ("make super+j type shift+comma", "Bk SUPER+J|SHIFT+COMMA"),
            ("make f9 press shift+1", "Bk SHIFT+1|F9"),
        ] {
            let all = crate::draft::likely(request, &Default::default());
            assert!(all.lines().any(|line| line == guess), "{request}: {all}");
        }
    }

    #[test]
    fn bindings_are_read_in_order_and_what_is_not_certain_is_said() {
        let ask = |keys: &str| format!("o.bind(\"{keys}\", \"Makase\", {{ panel = \"{SELF_PANEL}\" }})");
        let m = ask("SUPER + M");
        let setups = format!("{m} -- makase:7.0");
        let took = format!("{} -- makase:7.0", render("SUPER + M", "Makase", &BindTarget::Panel(SELF_PANEL.into()), true));
        let digit = format!("{} {} -- makase:7.0", render_unbind("SUPER + 1"), ask("SUPER + 1"));
        // Whether the box alone has the key, whether setup wrote that, and
        // whether the file leaves room for doubt.
        for (text, keys, has, by_setup, doubt) in [
            (setups.clone(), "SUPER + M", true, true, false),
            (took.clone(), "SUPER + M", true, true, false),
            (digit.clone(), "SUPER + 1", true, true, false),
            (m.clone(), "super+m", true, false, false),
            (ask("SUPER + CONTROL + Page_Up"), "CTRL + SUPER + PAGEUP", true, false, false),
            // One line can do both, in either order.
            (format!("{m} hl.unbind(\"SUPER + M\")"), "SUPER + M", false, false, false),
            (format!("{setups}\nhl.unbind(\"SUPER + M\")"), "SUPER + M", false, false, false),
            (format!("{setups}\nhl.unbind(\"all\")"), "SUPER + M", false, false, false),
            (format!("{setups}\n{}", render_unbind("SUPER + M")), "SUPER + M", false, false, false),
            (format!("{setups}\n-- {}", render_unbind("SUPER + M")), "SUPER + M", true, true, false),
            (format!("{setups}\nx = 'hl.unbind(\"SUPER + M\")'"), "SUPER + M", true, true, false),
            (format!("{setups}\no.bind('SUPER + M', 'Music', {{}})"), "SUPER + M", false, false, false),
            (format!("--[[{setups}\n]]"), "SUPER + M", false, false, false),
            // Omarchy's other ways to bind a key.
            (format!("{setups}\no.rebind(\"SUPER + M\", \"Music\", \"music\")"), "SUPER + M", false, false, false),
            (format!("{setups}\no.bind_toggle(\"SUPER + M\", \"Bar\", \"bar\")"), "SUPER + M", false, false, false),
            (
                format!("{setups}\no.bind_hold(\"SUPER + M\", \"Talk\", \"a\", \"Stop\", \"b\")"),
                "SUPER + M",
                false,
                false,
                false,
            ),
            (
                format!("o.bind('SUPER + M', 'Music', {{}})\n{}", m.replace("o.bind", "o.rebind")),
                "SUPER + M",
                true,
                false,
                false,
            ),
            (format!("{setups}\nhl.unbind 'SUPER + M'"), "SUPER + M", false, false, false),
            (format!("{setups}\nhl.unbind([[SUPER + M]])"), "SUPER + M", false, false, false),
            // Two of them would open it and close it again.
            (format!("{setups}\n{m}"), "SUPER + M", false, false, false),
            // Someone put more on the line, and it is theirs now.
            (format!("o.bind(\"SUPER + X\", \"X\", {{}}) {setups}"), "SUPER + M", true, false, false),
            (format!("x() {setups}"), "SUPER + M", true, false, false),
            // It may not run, or may be about any key.
            (format!("if laptop then {m} end"), "SUPER + M", false, false, true),
            (format!("_ = laptop and {m}"), "SUPER + M", false, false, true),
            (format!("{setups}\nfor i = 1, 9 do hl.unbind(\"SUPER + \" .. i) end"), "SUPER + M", true, true, true),
            (format!("{setups}\nlocal b = o.rebind"), "SUPER + M", true, true, true),
            // Hyprland goes by the text, so this may let go of nothing.
            (
                format!("{}\nhl.unbind(\"CTRL + SUPER + M\")", ask("SUPER + CTRL + M")),
                "SUPER + CTRL + M",
                true,
                false,
                true,
            ),
            (format!("{}\nhl.unbind(\"SUPER + code:10\")", ask("SUPER + 1")), "SUPER + 1", true, false, true),
            (
                format!("{}\no.bind(\"SUPER + code:10\", \"One\", {{}})", ask("SUPER + 1")),
                "SUPER + 1",
                false,
                false,
                false,
            ),
            (
                format!("{setups}\nhl.unbind(\"SUPER + code:11\") o.bind(\"SUPER + code:58\", \"x\", {{}})"),
                "SUPER + M",
                true,
                true,
                false,
            ),
            (format!("{setups}\nlocal t = {{ bind = 1 }} t.bind = 2"), "SUPER + M", true, true, false),
            (format!("local off = hl.unbind\n{setups}"), "SUPER + M", true, true, true),
            // These are about another key, or run at some other time.
            (format!("if laptop then hl.unbind(\"SUPER + X\") end\n{setups}"), "SUPER + M", true, true, false),
            (format!("f = function() if x then return end end\n{setups}"), "SUPER + M", true, true, false),
        ] {
            let calls = calls(&text).unwrap();
            let on = opener(&calls, keys);
            let said = (on.is_some(), on.is_some_and(Call::is_setups), is_unclear(&calls, keys));
            assert_eq!(said, (has, by_setup, doubt), "{text}");
        }
        assert!(calls("o.bind(").is_none());
        assert_eq!(setups_call(&took).unwrap().change(), Some("7"));
        // Something else on the key does not take the box off it.
        let both = calls(&format!("{setups}\no.bind('SUPER + M', 'Music', {{}})\n{m} hl.unbind('SUPER + M')\n{m}")).unwrap();
        assert_eq!(box_calls(&both).map(|call| call.line).collect::<Vec<_>>(), [3]);
        assert_eq!(box_calls(&both[..2]).map(|call| call.line).collect::<Vec<_>>(), [0]);
    }

    #[test]
    fn every_line_makase_writes_is_known_for_its_own() {
        let targets = [
            BindTarget::Omarchy("browser".into()),
            BindTarget::Webapp("https://app.hey.com".into()),
            BindTarget::Menu("root".into()),
            BindTarget::Panel(SELF_PANEL.into()),
            BindTarget::Key("CTRL + LEFT".into()),
            BindTarget::Run(vec!["theme".into(), "set".into(), "Tokyo Night".into()]),
        ];
        for target in targets.into_iter().chain(action_names().into_iter().map(BindTarget::Do)) {
            for (keys, replace) in [("F9", true), ("SUPER + 1", true), ("SUPER + SHIFT + PAGEUP", true), ("SUPER + BACKSLASH", false)] {
                for line in [render(keys, "a \"b\" c", &target, replace), render_unbind(keys)] {
                    let calls = calls(&format!("{line} -- makase:7.0\n")).unwrap();
                    assert!(
                        !calls.is_empty() && calls.iter().all(|call| call.sure && call.names(keys) && call.change() == Some("7")),
                        "{line}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_sent_key_must_be_one_makase_can_name() {
        assert_eq!(normalize_sent("home").unwrap(), "HOME");
        assert_eq!(normalize_sent("ctrl+left").unwrap(), "CTRL + LEFT");
        assert_eq!(normalize_sent("a").unwrap(), "A");
        assert!(normalize_sent("XF86AudioPlay").is_err());
        assert!(check_target(&BindTarget::Key("HOME".into())).is_ok());
        assert!(check_target(&BindTarget::Key("home".into())).is_err());
    }

    #[test]
    fn renders_bind_and_rebind() {
        let t = BindTarget::Webapp("https://app.hey.com".into());
        assert_eq!(
            render("SUPER + SHIFT + E", "Email", &t, false),
            r#"o.bind("SUPER + SHIFT + E", "Email", { webapp = "https://app.hey.com" })"#
        );
        let t = BindTarget::Omarchy("nautilus".into());
        assert_eq!(
            render("SUPER + F", "File manager", &t, true),
            r#"hl.unbind("SUPER + F") o.bind("SUPER + F", "File manager", { omarchy = "nautilus" })"#
        );
    }

    #[test]
    fn a_replacement_unbinds_every_spelling_of_the_chord() {
        let line = render("SUPER + SHIFT + 1", "Notes", &BindTarget::Launch("obsidian".into()), true);
        for spelling in [
            "\"SUPER + SHIFT + 1\"",
            "\"SHIFT + SUPER + 1\"",
            "\"SUPER + SHIFT + code:10\"",
            "\"SHIFT + SUPER + code:10\"",
        ] {
            assert!(line.contains(spelling), "{line}");
        }
        assert!(line.ends_with(r#"end o.bind("SUPER + SHIFT + 1", "Notes", { launch = "obsidian" })"#), "{line}");
        assert_eq!(render_unbind("SUPER + W"), r#"hl.unbind("SUPER + W")"#);
        assert_eq!(spellings("SUPER + SHIFT + CTRL + ALT + X").len(), 24);
    }

    #[test]
    fn a_remap_presses_and_releases_the_other_key() {
        let line = render("CTRL + A", "Send HOME", &BindTarget::Key("HOME".into()), false);
        assert_eq!(
            line,
            "o.bind(\"CTRL + A\", \"Send HOME\", function() \
             hl.dispatch(hl.dsp.send_key_state({ mods = \"\", key = \"HOME\", state = \"down\" })) \
             hl.timer(function() hl.dispatch(hl.dsp.send_key_state({ mods = \"\", key = \"HOME\", state = \"up\" })) end, \
             { timeout = 50, type = \"oneshot\" }) end, { repeating = true })"
        );
        let line = render("ALT + B", "Send CTRL + LEFT", &BindTarget::Key("CTRL + LEFT".into()), false);
        assert!(line.contains("mods = \"CTRL\", key = \"LEFT\""), "{line}");
        let line = render("CTRL + V", "Send PAGEDOWN", &BindTarget::Key("PAGEDOWN".into()), false);
        assert!(line.contains("key = \"Page_Down\""), "{line}");
    }

    #[test]
    fn window_actions_and_commands_render() {
        let line = render("SUPER + Q", "Close window", &BindTarget::Do("close-window".into()), false);
        assert_eq!(line, r#"o.bind("SUPER + Q", "Close window", hl.dsp.window.close())"#);
        let line = render("SUPER + 3", "x", &BindTarget::Do("window-to-workspace-3".into()), false);
        assert!(line.ends_with("o.workspaces.move_window(3))"), "{line}");
        assert!(action("workspace-11").is_none() && action("workspace-03").is_none() && action("exec").is_none());
        let run = BindTarget::Run(vec!["theme".into(), "set".into(), "Tokyo Night".into()]);
        assert_eq!(render("F9", "Theme", &run, false), r#"o.bind("F9", "Theme", "omarchy theme set 'Tokyo Night'")"#);
        assert_eq!(
            label_for(&BindTarget::Run(vec!["toggle".into(), "nightlight".into()])).as_deref(),
            Some("Toggle the night light")
        );
        assert_eq!(label_for(&BindTarget::Do("workspace-4".into())).as_deref(), Some("Switch to workspace 4"));
    }

    #[test]
    fn a_bound_command_must_be_on_the_allowlist() {
        assert!(check_target(&BindTarget::Run(vec!["toggle".into(), "nightlight".into()])).is_ok());
        assert!(check_target(&BindTarget::Run(vec!["pkg".into(), "add".into(), "x".into()])).is_err());
        assert!(check_target(&BindTarget::Run(vec!["bar".into(), "position".into(), "diagonal".into()])).is_err());
        assert_eq!(shell_word("it's"), r#"'it'\''s'"#);
    }

    #[test]
    fn label_cannot_break_out_of_the_lua_string() {
        let t = BindTarget::Launch("obsidian".into());
        let line = render("SUPER + O", r#"x", os.execute("id")) --"#, &t, false);
        assert_eq!(line, r#"o.bind("SUPER + O", "x\", os.execute(\"id\")) --", { launch = "obsidian" })"#);
    }

    #[test]
    fn refuses_bad_targets() {
        for bad in [
            BindTarget::Launch("rm -rf ~".into()),
            BindTarget::Launch("a;b".into()),
            BindTarget::Tui("--help".into()),
            BindTarget::Webapp("http://plain.example".into()),
            BindTarget::Webapp("https://x.example/\"})".into()),
            BindTarget::Webapp("javascript:alert(1)".into()),
        ] {
            assert!(check_target(&bad).is_err(), "{bad:?}");
        }
        for bad in [
            BindTarget::Omarchy("files".into()),
            BindTarget::Menu("install".into()),
            BindTarget::Panel("other.panel".into()),
            BindTarget::Do("exec".into()),
        ] {
            assert!(check_target(&bad).is_err(), "{bad:?}");
        }
        assert!(check_target(&BindTarget::Panel("omarchy.network".into())).is_ok());
        assert!(check_target(&BindTarget::Panel(SELF_PANEL.into())).is_ok());
        assert!(!PANELS.contains(&SELF_PANEL));
        assert!(check_target(&BindTarget::Omarchy("browser".into())).is_ok());
    }

    #[test]
    fn finds_conflicts_whatever_the_spacing() {
        let listing = "SUPER + F            → Full screen\tfullscreen\t0\nSUPER SHIFT + B      → Browser\texec\tomarchy-launch-browser\n";
        assert_eq!(find_conflict(listing, "SUPER + F").as_deref(), Some("Full screen"));
        assert_eq!(find_conflict(listing, "SHIFT + SUPER + B").as_deref(), Some("Browser"));
        assert_eq!(find_conflict(listing, "SUPER + SHIFT + F"), None);
        let pair = "SUPER + W / SUPER + Q               → Close window\n";
        assert_eq!(find_conflict(pair, "SUPER + Q").as_deref(), Some("Close window"));
        assert_eq!(find_conflict(pair, "SUPER + W").as_deref(), Some("Close window"));
    }

    #[test]
    fn a_key_is_found_under_the_name_the_list_prints() {
        const KEYS: &str = include_str!("../tests/fixtures/keys-4.6.2.txt");
        for (keys, does) in [
            ("SUPER + GRAVE", Some("Toggle Quake console")),
            ("SHIFT + SUPER + GRAVE", Some("Move window to Quake console")),
            ("SUPER + COMMA", Some("Dismiss, invoke, or focus last notification")),
            ("SUPER + ALT + SLASH", Some("Monitor scaling down")),
            ("SUPER + ALT + HOME", Some("Save window width")),
            ("SUPER + ALT + BRACKETLEFT", Some("Make webcam overlay smaller")),
            ("SUPER + ALT + GRAVE", None),
        ] {
            assert_eq!(find_conflict(KEYS, keys).as_deref(), does, "{keys}");
        }
        // As the list prints a key that was bound under the name XKB has for it.
        let listing = "SUPER + Page_Up  → Louder\nSUPER + PAGE_DOWN  → Quieter\nSUPER SHIFT + Caps_Lock  → Shout\n";
        for (keys, does) in [("PAGEUP", "Louder"), ("Page_Up", "Louder"), ("PAGEDOWN", "Quieter"), ("SHIFT + CAPSLOCK", "Shout")] {
            assert_eq!(find_conflict(listing, &format!("SUPER + {keys}")).as_deref(), Some(does));
        }
        assert_eq!(find_conflict(listing, "SUPER + CAPSLOCK"), None);
        // Omarchy binds these by key code, so that is what has to be unbound.
        for (keys, code) in [("GRAVE", 49), ("BRACKETLEFT", 34), ("BRACKETRIGHT", 35), ("MINUS", 20), ("0", 19), ("9", 18)] {
            let line = render_unbind(&format!("SUPER + {keys}"));
            assert!(
                line.contains(&format!("\"SUPER + code:{code}\"")) && line.contains(&format!("\"SUPER + {keys}\"")),
                "{line}"
            );
        }
    }
}

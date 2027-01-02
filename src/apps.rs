//! The apps, sites and folders of this desktop, and how to open them.
//!
//! Apps come from their desktop files, as in Omarchy's own list of apps.
//! Nothing here goes to a shell. A name, an address or a file is always one
//! argument of a program.
//!
//! A window that opens while the box is there does not get the keyboard, as the
//! box holds it. So whatever opens or shows a window also starts
//! `makase focus-new`, which waits for the box to be gone.

use crate::bind;
use crate::cards::{self, Enter, Evidence, Here, Reading};
use crate::deed::{Deed, Done, Planned, Told};
use crate::find::{Place, Row};
use crate::hints::{close_edge, open_edge};
use crate::hypr::{self, Window, WindowId, GONE, MINIMIZED};
use crate::journal::Back;
use crate::menu;
use crate::request;
use crate::system::{env, folder_of, is_hidden, words, Paths, System};
use crate::window;

pub mod more;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime};

/// An app with a desktop file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// `firefox.desktop`.
    pub id: String,
    pub name: String,
    pub exec: String,
    /// The class of its windows, when the file says so.
    pub class: Option<String>,
    /// The address, for a web app.
    pub web: Option<String>,
    /// The file is in the user's own folder.
    pub own: bool,
}

/// Places in the list of apps, by a name as `squash` writes it.
type Names = HashMap<String, Vec<usize>>;

/// The apps of this desktop, as they were when they were read.
#[derive(Debug, Clone, Default)]
pub struct Shelf {
    apps: Vec<App>,
    by_name: Names,
    by_file: Names,
    /// The name without words such as Browser, see `core`.
    by_core: Names,
    /// Every folder that was read and the list of hidden names, with the time
    /// each was changed.
    seen: Vec<(PathBuf, Option<SystemTime>)>,
}

impl Shelf {
    pub fn empty() -> Shelf {
        Shelf::default()
    }

    /// A shelf for a test.
    #[cfg(test)]
    pub fn of(apps: Vec<App>) -> Shelf {
        Shelf::with(apps, Vec::new())
    }

    fn with(apps: Vec<App>, seen: Vec<(PathBuf, Option<SystemTime>)>) -> Shelf {
        let names = |of: &dyn Fn(&App) -> Vec<String>| {
            let mut names = Names::new();
            for (at, app) in apps.iter().enumerate() {
                for name in of(app).into_iter().filter(|name| !name.is_empty()).collect::<HashSet<_>>() {
                    names.entry(name).or_default().push(at);
                }
            }
            names
        };
        Shelf {
            by_name: names(&|app| vec![squash(&app.name)]),
            by_file: names(&|app| file_names(&app.id).map(squash).to_vec()),
            by_core: names(&|app| core(&app.name, IN_FRONT).into_iter().collect()),
            apps,
            seen,
        }
    }

    pub fn read(paths: &Paths) -> Shelf {
        let hides = hides_file(paths);
        let (entries, folders) = entries(paths);
        // The times come first, so a change while it is read is seen later.
        let seen = folders.into_iter().chain([(hides.clone(), changed(&hides))]).collect();
        let text = std::fs::read_to_string(&hides).unwrap_or_default();
        let hidden: HashSet<&str> = text.lines().map(|line| stem(line.trim())).collect();
        let apps = entries.into_iter().filter(|entry| !entry.hidden && !hidden.contains(stem(&entry.app.id)));
        Shelf::with(apps.map(|entry| entry.app).collect(), seen)
    }

    /// True if a folder of desktop files changed since.
    pub fn is_old(&self) -> bool {
        self.seen.iter().any(|(path, then)| changed(path) != *then)
    }

    pub fn all(&self) -> &[App] {
        &self.apps
    }

    pub fn get(&self, id: &str) -> Option<&App> {
        self.apps.iter().find(|app| app.id == id)
    }

    /// The apps a name can mean. Empty for none. The name on the app comes
    /// first, then the name of its file, then what people call it, and last its
    /// name without words such as Browser.
    pub fn named(&self, words: &[&str]) -> Vec<&App> {
        let keys = keys(words);
        let among = |names: &Names| -> Vec<&App> {
            let found = keys.iter().find_map(|key| names.get(key));
            found.into_iter().flatten().map(|at| &self.apps[*at]).collect()
        };
        let called = || {
            let known = keys.iter().filter_map(|key| known().called.get(key)).flatten();
            known.filter_map(|(id, _)| self.get(id)).take(1).collect()
        };
        let mut found = among(&self.by_name);
        if found.is_empty() {
            found = among(&self.by_file);
        }
        if found.is_empty() {
            found = called();
        }
        if found.is_empty() {
            found = among(&self.by_core);
        }
        found
    }

    /// The name of an app that is not installed, such as `Spotify`. It fills a
    /// slot as an app does, and `plan` answers that it is not installed. A name
    /// that is also a site is left to the site.
    pub fn missing(&self, words: &[&str]) -> Option<cards::Value> {
        if site(words).is_some() || !self.named(words).is_empty() {
            return None;
        }
        if let Some((id, says)) = keys(words).iter().find_map(|key| known().any.get(key)) {
            return Some(value(id, says));
        }
        let bare: Vec<&str> = words.iter().copied().filter(|word| !AROUND.contains(&word.to_lowercase().as_str())).collect();
        let [name] = bare[..] else { return None };
        let name = name.to_lowercase();
        let of_terminal = in_terminal(&name).map(|_| value(&format!("{name}.desktop"), &name));
        of_terminal.or_else(|| self.missing_slipped(&name))
    }

    /// The one app that is not here and whose name was typed with a slip in it.
    /// "Discrod" gets to hear that Discord is not installed.
    fn missing_slipped(&self, typed: &str) -> Option<cards::Value> {
        if !request::is_no_word(typed) || self.slipped(&[typed]).is_some() || site_slipped(&[typed]).is_some() {
            return None;
        }
        let mut near = nicknames().filter(|(name, id, _)| name.len() >= 5 && request::is_near(typed, name) && !name.contains(' ') && self.get(id).is_none());
        let (_, id, says) = near.next()?;
        near.all(|(.., other)| other == says).then(|| value(id, says))
    }

    /// The one app whose name was typed with a slip in it, such as `firfox`. A
    /// word of its own is no slip, and a short name is too near to others.
    pub fn slipped(&self, words: &[&str]) -> Option<&App> {
        let bare: Vec<String> = words.iter().map(|word| word.to_lowercase()).filter(|word| !AROUND.contains(&word.as_str())).collect();
        let [typed] = &bare[..] else { return None };
        if !request::is_no_word(typed) || !self.named(words).is_empty() {
            return None;
        }
        let is_it = |name: &str| name.chars().count() >= 5 && request::is_near(typed, name);
        let by_name = self
            .by_name
            .iter()
            .chain(&self.by_core)
            .filter(|(name, _)| is_it(name))
            .flat_map(|(_, at)| at.iter().map(|at| &self.apps[*at]));
        let called = known().called.iter().filter(|(name, _)| is_it(name));
        let called = called.filter_map(|(_, ids)| ids.iter().find_map(|(id, _)| self.get(id)));
        only(by_name.chain(called).collect())
    }

    /// True for an app whose name is a plain word, such as Files. That word
    /// alone does not ask for the app. This knows the app and not the word that
    /// was typed, so it is false for Google Photos, which `photos` also finds.
    pub fn needs_a_verb(&self, id: &str) -> bool {
        let name = self.get(id).map_or_else(|| name_of(id), |app| app.name.clone());
        is_plain(&squash(&name)) || self.get(id).is_none() && in_terminal(stem(id)).is_some_and(|_| !ALONE.contains(&stem(id)))
    }
}

/// The one app these all are.
fn only(found: Vec<&App>) -> Option<&App> {
    let first = *found.first()?;
    found.iter().all(|app| app.id == first.id).then_some(first)
}

fn value(id: &str, says: &str) -> cards::Value {
    cards::Value { id: id.into(), says: says.into() }
}

fn changed(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

/// The names Omarchy's own list of apps leaves out. The file is beside its menu.
fn hides_file(paths: &Paths) -> PathBuf {
    let all: Vec<PathBuf> = paths.menus.iter().map(|menu| menu.with_file_name("launcher.hides")).collect();
    all.iter().find(|path| path.is_file()).or(all.first()).cloned().unwrap_or_default()
}

fn stem(id: &str) -> &str {
    id.strip_suffix(".desktop").unwrap_or(id)
}

/// `org.gnome.Nautilus` and `Nautilus`. The end of `org.telegram.desktop` says
/// nothing about the app, so that one has only the first.
fn file_names(id: &str) -> [&str; 2] {
    let stem = stem(id);
    let last = stem.rsplit('.').next().unwrap_or(stem);
    let says_nothing = AROUND.iter().chain(BEHIND).any(|word| last.eq_ignore_ascii_case(word));
    [stem, if says_nothing { stem } else { last }]
}

/// A name as it is compared: its letters and digits, in small letters. `VS
/// Code` and `vscode` are the same.
fn squash(name: &str) -> String {
    if name.is_ascii() {
        return name.bytes().filter(u8::is_ascii_alphanumeric).map(|letter| letter.to_ascii_lowercase() as char).collect();
    }
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Words around a name that are no part of it.
const AROUND: &[&str] = &["the", "my", "app", "application", "program"];
/// Words in a name that people leave out, at its end and at its start.
const BEHIND: &[&str] = &["desktop", "launcher", "browser", "web", "client", "games", "studio", "media", "player"];
const IN_FRONT: &[&str] = &["google", "mozilla", "gnome", "kde", "microsoft", "libreoffice"];

/// What a name in a request may be: as it was typed, and without the words
/// around it.
fn keys(words: &[&str]) -> Vec<String> {
    let is_around = |word: &&str| AROUND.iter().any(|around| word.eq_ignore_ascii_case(around));
    let bare: Vec<&str> = words.iter().copied().filter(|word| !is_around(word)).collect();
    let mut keys = vec![squash(&words.concat()), squash(&bare.concat())];
    // In a request, google in front is no maker. "google slack" is a search.
    keys.extend(core(&bare.join(" "), &IN_FRONT[1..]));
    keys.retain(|key| !key.is_empty());
    keys
}

/// `zen` for Zen Browser and `chrome` for Google Chrome. `None` when nothing
/// falls away. Without the maker a plain word may be left, such as `photos`.
fn core(name: &str, makers: &[&str]) -> Option<String> {
    let lower = name.to_lowercase();
    let all: Vec<&str> = lower.split_whitespace().collect();
    let end = all.iter().rposition(|word| !BEHIND.contains(word))? + 1;
    let left = &all[..end];
    if left.len() > 1 && makers.contains(&left[0]) {
        return Some(squash(&left[1..].concat())).filter(|core| !core.is_empty());
    }
    let core = squash(&left.concat());
    (end < all.len() && !core.is_empty() && !is_plain(&core)).then_some(core)
}

/// Names of apps that are words of their own. `music` alone asks for no app.
const PLAIN: &str = "agent books boxes browser calendar camera characters clock clocks code connections console contacts disks documents editor files fonts help logs mail map \
    maps messages music news notes passwords photos pictures plain screenshot settings software sound tasks terminal text videos weather web windows word zoom classroom indeed maths math pdf pdfs peacock presentations reverb scratch splice sums";

/// Programs for the terminal whose name is no other word, so it is an order on
/// its own. "Dive" and "glances" are words.
const ALONE: &[&str] = &[
    "btop",
    "htop",
    "lazygit",
    "lazydocker",
    "nvim",
    "vim",
    "yazi",
    "ncdu",
    "k9s",
    "neomutt",
    "newsboat",
    "cmus",
    "ncspot",
    "tmux",
    "nvtop",
    "calcurse",
    "weechat",
    "irssi",
    "opencode",
    "wiremix",
    "bluetui",
    "zellij",
    "superfile",
];
/// Names of such programs that are everyday words, also behind a verb.
const TOO_COMMON: &[&str] = &["screen", "alot", "serie", "television", "dust", "dive", "vit"];

/// The command of a program that runs in a terminal, by the name people use.
fn in_terminal(name: &str) -> Option<&'static str> {
    bind::terminal_program(name).filter(|_| !TOO_COMMON.contains(&name))
}

/// A program for the terminal without a desktop file, such as lazygit. Nothing
/// but the names of two lists gets here.
fn terminal_app(id: &str) -> Option<Entry> {
    let name = stem(id);
    let command = in_terminal(name)?;
    folder_of(command)?;
    Some(Entry {
        app: App {
            id: id.into(),
            name: name.into(),
            exec: command.into(),
            class: None,
            web: None,
            own: false,
        },
        words: words(&[command]),
        terminal: true,
        hidden: false,
    })
}

/// Takes a name as `squash` writes it.
pub fn is_plain(name: &str) -> bool {
    name.chars().count() < 2 || PLAIN.split(' ').any(|plain| plain == name)
}

/// The app's file and the name to show for it.
type Nickname = (&'static str, &'static str);

/// What `nicknames.tsv` knows.
struct Known {
    called: HashMap<String, Vec<Nickname>>,
    /// Also by the name to show and by the name of the file.
    any: HashMap<String, Nickname>,
}

/// The name, the app's file and the name to show, as `nicknames.tsv` has them.
fn nicknames() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    static ALL: OnceLock<Vec<(&str, &str, &str)>> = OnceLock::new();
    let read = || {
        let lines = include_str!("data/nicknames.tsv").lines().filter(|line| !line.starts_with('#'));
        let fields = lines.filter_map(|line| {
            let mut fields = line.split('\t');
            Some((fields.next()?, fields.next()?, fields.next()?))
        });
        fields.collect()
    };
    ALL.get_or_init(read).iter().copied()
}

fn known() -> &'static Known {
    static KNOWN: OnceLock<Known> = OnceLock::new();
    KNOWN.get_or_init(|| {
        let (mut called, mut any) = (HashMap::<String, Vec<Nickname>>::new(), HashMap::new());
        for (name, id, says) in nicknames() {
            called.entry(squash(name)).or_default().push((id, says));
            any.entry(squash(name)).or_insert((id, says));
        }
        for (_, id, says) in nicknames() {
            for name in file_names(id).into_iter().chain([says]) {
                any.entry(squash(name)).or_insert((id, says));
            }
        }
        Known { called, any }
    })
}

/// Whether a word names an app or a site. "Keep" and "zen" are words of their
/// own, as is anything in `PLAIN`.
pub fn is_known(word: &str) -> bool {
    word.len() > 3 && !is_plain(word) && (known().any.contains_key(word) || bind::webapp(word).is_some())
}

/// Programs of other systems that people name, and that one of `nicknames.tsv`
/// stands in for.
const ABROAD: &[(&[&str], &str)] = &[
    (&["word"], "Word"),
    (&["excel"], "Excel"),
    (&["powerpoint"], "PowerPoint"),
    (&["power", "point"], "PowerPoint"),
    (&["photoshop"], "Photoshop"),
    (&["lightroom"], "Lightroom"),
    (&["paint"], "Paint"),
    (&["acrobat"], "Acrobat"),
    (&["adobe", "reader"], "Adobe Reader"),
    (&["photo", "booth"], "Photo Booth"),
];

/// Says that the app of a plan is not the one that was named: "open word" opens
/// LibreOffice Writer. `detail` is the line that starts it.
pub fn stands_in(request: &str, detail: &str) -> Option<String> {
    let said: Vec<String> = request.split_whitespace().map(|word| close_edge(open_edge(word)).to_lowercase()).collect();
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    let lines: Vec<&str> = detail.lines().filter_map(|line| line.split(' ').next_back()).collect();
    let told = ABROAD.iter().filter_map(|(name, label)| {
        let at = said.windows(name.len()).position(|words| words == *name)?;
        // "A word processor" and "the paint app" name no program, nor does "paint something".
        let goes_on = said.get(at + name.len());
        let is_word = ["word", "paint"].contains(&name[0]);
        if is_word && goes_on.is_some_and(|next| !["please", "pls", "and", "for", "on", "in", "document", "now", "then", "again"].contains(next))
            || is_word && at == 0 && said.len() > 1
        {
            return None;
        }
        let (_, says) = known().called.get(&name.concat())?.iter().find(|(id, _)| lines.contains(id))?;
        Some(format!("{label} is not on this computer. This is {says}."))
    });
    let told: Vec<String> = told.collect();
    (!told.is_empty()).then(|| told.join("\n"))
}

/// What to call an app that is not here.
fn name_of(id: &str) -> String {
    nicknames()
        .find(|(_, known, _)| *known == id)
        .map_or_else(|| shown(stem(id)), |(.., says)| says.to_string())
}

/// A desktop file, as far as Makase needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    app: App,
    /// The words of its command, without the places for files.
    words: Vec<String>,
    terminal: bool,
    /// It asks to be left out of lists of apps.
    hidden: bool,
}

/// How deep folders of desktop files are read. Wine puts its own in folders.
const DEEP: usize = 5;

/// Every desktop file that counts, and the folders they are in with the time
/// each was changed. Of two with one name the first counts, also when it is
/// only there to hide the other.
fn entries(paths: &Paths) -> (Vec<Entry>, Vec<(PathBuf, Option<SystemTime>)>) {
    let (mut all, mut folders, mut names) = (Vec::new(), Vec::new(), HashSet::new());
    for (at, root) in paths.app_dirs.iter().enumerate() {
        let mut files = Vec::new();
        files_in(root, "", DEEP, &mut files, &mut folders);
        files.sort();
        for (id, file) in files {
            if names.insert(id.clone()) {
                all.extend(std::fs::read(&file).ok().and_then(|text| entry(&id, &String::from_utf8_lossy(&text), at == 0)));
            }
        }
    }
    (all, folders)
}

/// The desktop files of a folder. One in a folder below has the name of that
/// folder in front, as `wine-Programs-Notepad.desktop`.
fn files_in(folder: &Path, before: &str, deep: usize, files: &mut Vec<(String, PathBuf)>, folders: &mut Vec<(PathBuf, Option<SystemTime>)>) {
    folders.push((folder.to_path_buf(), changed(folder)));
    for found in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(name) = found.file_name().into_string() else { continue };
        if name.ends_with(".desktop") {
            files.push((format!("{before}{name}"), found.path()));
        } else if deep > 0 && found.file_type().is_ok_and(|kind| kind.is_dir()) {
            files_in(&found.path(), &format!("{before}{name}-"), deep - 1, files, folders);
        }
    }
}

/// Whether this may be the name of a desktop file. It may come from a saved plan.
fn is_id(id: &str) -> bool {
    id.ends_with(".desktop") && !stem(id).is_empty() && !id.contains('/') && !id.starts_with(['-', '.']) && !id.contains(char::is_control)
}

/// Finds one desktop file again.
fn find(id: &str, paths: &Paths) -> Option<Entry> {
    if !is_id(id) {
        return None;
    }
    let read = |(at, dir): (usize, &PathBuf)| std::fs::read(dir.join(id)).ok().map(|text| entry(id, &String::from_utf8_lossy(&text), at == 0));
    match paths.app_dirs.iter().enumerate().find_map(read) {
        Some(found) => found,
        None if id.contains('-') => entries(paths).0.into_iter().find(|entry| entry.app.id == id),
        None => None,
    }
}

/// Reads a desktop file. `None` for one that is no app.
fn entry(id: &str, text: &str, own: bool) -> Option<Entry> {
    let (mut name, mut exec, mut class) = (None, None, None);
    let (mut terminal, mut hidden, mut is_app, mut inside) = (false, false, true, false);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            if inside {
                break;
            }
            inside = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| inside) else { continue };
        let value = value.trim_start();
        match key.trim_end() {
            "Name" => name = Some(shown(&unescaped(value))).filter(|name| !name.trim().is_empty()),
            "Exec" => exec = Some(unescaped(value)).filter(|exec| !exec.is_empty()),
            "StartupWMClass" => class = Some(unescaped(value)).filter(|class| !class.is_empty()),
            "Type" => is_app = value == "Application",
            "Terminal" => terminal = value == "true",
            "NoDisplay" | "Hidden" => hidden |= value == "true",
            "OnlyShowIn" => hidden |= !value.is_empty() && !names_this_desktop(value),
            "NotShowIn" => hidden |= names_this_desktop(value),
            _ => {}
        }
    }
    let (name, exec) = (name?, exec?);
    let words = command(&exec);
    is_app.then(|| Entry {
        app: App {
            id: id.into(),
            name,
            web: web(&words),
            exec,
            class,
            own,
        },
        words,
        terminal,
        hidden,
    })
}

fn names_this_desktop(list: &str) -> bool {
    let names = env("XDG_CURRENT_DESKTOP").and_then(|names| names.into_string().ok()).unwrap_or_else(|| "Hyprland".into());
    list.split(';').any(|one| !one.is_empty() && names.split(':').any(|name| name == one))
}

/// A value of a desktop file, without its backslashes.
fn unescaped(value: &str) -> String {
    let mut out = String::new();
    let mut letters = value.chars();
    while let Some(c) = letters.next() {
        match if c == '\\' { letters.next() } else { None } {
            None => out.push(c),
            Some('s' | 'n' | 't' | 'r') => out.push(' '),
            Some('\\') => out.push('\\'),
            Some(other) => out.extend(['\\', other]),
        }
    }
    out
}

/// The words of an `Exec` line. `%U` and its like stand for files, and none are
/// given here.
fn command(exec: &str) -> Vec<String> {
    let (mut all, mut word, mut is_word, mut quoted) = (Vec::new(), String::new(), false, false);
    let mut letters = exec.chars();
    while let Some(c) = letters.next() {
        match c {
            '"' => (is_word, quoted) = (true, !quoted),
            '\\' if quoted => word.extend(letters.next()),
            '%' => word.extend(letters.next().filter(|next| *next == '%')),
            c if c.is_whitespace() && !quoted => {
                if is_word || !word.is_empty() {
                    all.push(std::mem::take(&mut word));
                }
                is_word = false;
            }
            c => word.push(c),
        }
    }
    if is_word || !word.is_empty() {
        all.push(word);
    }
    all
}

/// The file name of a program.
fn program(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

fn is_link(word: &str) -> bool {
    word.starts_with("https://") || word.starts_with("http://")
}

/// The address a web app opens.
fn web(words: &[String]) -> Option<String> {
    if let Some(link) = words.iter().find_map(|word| word.strip_prefix("--app=")).filter(|link| is_link(link)) {
        return Some(link.into());
    }
    let launches = words.iter().take(3).any(|word| program(word).contains("webapp"));
    words.iter().find(|word| launches && is_link(word)).cloned()
}

/// The host of an address, and all that follows it.
fn halves(link: &str) -> (&str, &str) {
    let rest = link.split_once("://").map_or(link, |(_, rest)| rest);
    rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()))
}

/// The class Chrome gives the window of a web app, as
/// `omarchy-webapp-window-class` works it out. `www.` stays in it.
fn web_class(link: &str) -> String {
    let (host, tail) = halves(link);
    let host = host.rsplit('@').next().and_then(|host| host.split(':').next()).unwrap_or(host);
    let path = tail.split(['?', '#']).next().filter(|path| !path.is_empty()).unwrap_or("/");
    format!("chrome-{host}_{}-Default", path.replace('/', "_"))
}

/// The start of the class of a web app's window. Each browser has its own.
const WEB_APPS: &[&str] = &["chrome-", "chromium-", "brave-", "msedge-", "vivaldi-", "opera-", "helium-"];

/// Whether a window has the class an app is known by.
fn same_class(wanted: &str, class: &str) -> bool {
    // `chrome-youtube.com__-Default` is the browser, the address and the profile.
    let site = |class: &str| {
        let (site, _) = WEB_APPS.iter().find_map(|start| class.strip_prefix(start))?.rsplit_once('-')?;
        site.contains('_').then(|| site.to_string())
    };
    let (wanted, class) = (wanted.to_lowercase(), class.to_lowercase());
    wanted == class || site(&wanted).is_some_and(|wanted| site(&class) == Some(wanted))
}

fn has_class(classes: &[String], window: &Window) -> bool {
    classes.iter().any(|class| same_class(class, &window.id.class))
}

/// The classes of the terminals Omarchy offers, and of a few more.
const TERMINALS: &[&str] = &[
    "foot",
    "footclient",
    "kitty",
    "com.mitchellh.ghostty",
    "alacritty",
    "org.wezfurlong.wezterm",
    "org.omarchy.terminal",
];
const BROWSERS: &[&str] = &[
    "firefox",
    "chromium",
    "google-chrome",
    "brave-browser",
    "zen",
    "librewolf",
    "microsoft-edge",
    "vivaldi-stable",
    "helium",
    "org.ladybird.ladybird",
];
/// Omarchy opens the web app when the program is not installed.
const MUSIC: &[&str] = &["spotify", "chrome-open.spotify.com__-Default"];

/// Programs that start another one. Their name says nothing about the window.
const STARTERS: &[&str] = &[
    "env",
    "flatpak",
    "gtk-launch",
    "uwsm-app",
    "uwsm",
    "systemd-run",
    "setsid",
    "python",
    "java",
    "wine",
    "steam",
    "electron",
    "xdg-terminal-exec",
];
const SHELLS: &[&str] = &["sh", "bash", "zsh", "fish", "dash", "ksh"];

/// The classes `omarchy-tui-install` gives to all it makes. Many apps may have
/// the same one, and then only the command in the terminal tells them apart.
const SHARED: &[&str] = &["TUI.float", "TUI.tile"];

fn is_shared(window: &Window) -> bool {
    SHARED.contains(&window.id.class.as_str())
}

/// The command line of a process, or nothing when nobody can read it.
fn command_line(pid: u32) -> Vec<String> {
    let text = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    String::from_utf8_lossy(&text).split('\0').filter(|word| !word.is_empty()).map(String::from).collect()
}

/// The words of a command without its quotes, which the terminal never gets.
fn bare(line: &[String]) -> Vec<String> {
    let line = line.join(" ");
    line.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(String::from).collect()
}

impl Entry {
    fn starts(&self, name: &str) -> bool {
        self.words.first().is_some_and(|word| program(word) == name)
    }

    /// The line that starts the app. A program for the terminal goes through
    /// Omarchy's launcher for those, which gives its window a class of its own.
    /// `uwsm-app` does not take the name of every file, such as one with a space.
    /// It also refuses a line with quotes such as those in `bash -c 'dust; read'`,
    /// which `omarchy-tui-install` writes. `gtk-launch` starts both.
    fn line(&self) -> Vec<String> {
        let id = self.app.id.as_str();
        if self.terminal && !self.words.is_empty() {
            return [words(&["omarchy-launch-tui"]), self.words.clone()].concat();
        }
        let is_simple = |byte: u8| byte.is_ascii_alphanumeric() || b"._-".contains(&byte);
        if id.bytes().all(is_simple) && !self.app.exec.contains(['\'', '`', '$', ';', '&', '|', '<', '>', '(', ')', '*', '?', '#', '~']) {
            return words(&["uwsm-app", "--", id]);
        }
        words(&["uwsm-app", "--", "gtk-launch", "--", id])
    }

    /// Also one inside a word, as in `-e "bash -c 'rm x'"`.
    fn runs_a_shell(&self) -> bool {
        let ends = |c: char| c.is_whitespace() || "'\"`;&|()=".contains(c);
        self.words.iter().flat_map(|word| word.split(ends)).any(|word| SHELLS.contains(&program(word)))
    }

    /// The class its line asks for, as in `xdg-terminal-exec --app-id=TUI.tile`.
    fn given_class(&self) -> Option<&str> {
        ["--app-id", "--class"].iter().find_map(|name| {
            let at = self.words.iter().position(|word| word.starts_with(name))?;
            match self.words[at][name.len()..].strip_prefix('=') {
                Some(class) => Some(class),
                None => self.words.get(at + 1).filter(|_| self.words[at] == *name).map(String::as_str),
            }
        })
    }

    /// What its line runs in a terminal. Empty for a line that says nothing of it.
    fn in_terminal(&self) -> &[String] {
        let at = self.words.iter().position(|word| word == "-e").filter(|_| self.starts("xdg-terminal-exec"));
        at.map_or(&[], |at| &self.words[at + 1..])
    }

    /// Whether a window with a class of `SHARED` is of this app. `None` when its
    /// process does not say, as when one terminal has all the windows.
    fn has_shared(&self, window: &Window, line: &[String]) -> Option<bool> {
        let (wanted, line) = (bare(self.in_terminal()), bare(line));
        let class = bare(std::slice::from_ref(&window.id.class));
        let says = line.windows(class.len()).any(|words| words == class);
        (says && !wanted.is_empty()).then(|| line.ends_with(&wanted))
    }

    /// The classes its windows may have.
    fn classes(&self, sys: &dyn System, paths: &Paths) -> Vec<String> {
        if self.starts("omarchy-launch-browser") {
            return browser(sys, paths);
        }
        if self.starts("omarchy-launch-terminal") {
            return words(TERMINALS);
        }
        let mut classes = self.own_classes();
        let mut seen = HashSet::new();
        classes.retain(|class| seen.insert(class.to_lowercase()));
        classes
    }

    /// The same for an app that starts nothing of Omarchy's.
    fn own_classes(&self) -> Vec<String> {
        let mut classes: Vec<String> = self.app.class.iter().cloned().collect();
        if let Some(link) = &self.app.web {
            classes.push(web_class(link));
            return classes;
        }
        if self.terminal {
            classes.extend(self.words.first().map(|first| format!("org.omarchy.{}", program(first))));
            return classes;
        }
        classes.extend(file_names(&self.app.id).map(String::from));
        // The windows of `signal-desktop` are called Signal.
        classes.extend(Some(&self.app.name).filter(|name| !name.contains(' ')).cloned());
        classes.extend(self.given_class().map(String::from));
        // The class of the same command when a key of Omarchy's started it.
        let inside = self.in_terminal().first().map(|word| program(word)).filter(|name| !SHELLS.contains(name));
        classes.extend(inside.map(|name| format!("org.omarchy.{name}")));
        // A page that Chrome installed starts with `chrome --app-id=...`. Chrome's
        // own windows are not its windows, and the same goes for a link.
        let is_for_one = |word: &String| word.starts_with("--app") || word.starts_with("--class") || is_link(word);
        if !self.words.iter().any(is_for_one) {
            classes.extend(self.program_class());
        }
        classes
    }

    /// The class that goes with the name of its program.
    fn program_class(&self) -> Option<String> {
        let says = |name: &&str| {
            // `electron37` and `python3.13` start other programs too.
            let bare = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
            !name.starts_with("omarchy") && !STARTERS.contains(&bare) && !SHELLS.contains(name)
        };
        let name = self.words.first().map(|word| program(word)).filter(says)?;
        Some(name.strip_suffix("-stable").unwrap_or(name).into())
    }

    /// The classes of the window it may open in. A link may open in a browser
    /// that is there, and that window is not one of the app.
    fn opens_in(&self, sys: &dyn System, paths: &Paths) -> Vec<String> {
        let mut classes = self.classes(sys, paths);
        if self.app.web.is_none() && self.words.iter().any(|word| is_link(word)) {
            classes.extend(self.program_class());
        }
        classes
    }
}

/// The classes of the browser that opens an address.
fn browser(sys: &dyn System, paths: &Paths) -> Vec<String> {
    let said = sys.ask("omarchy-cmd-default-browser", &[]).ok().filter(|out| out.ok);
    let entry = said.and_then(|out| find(out.stdout.trim(), paths));
    // One that leads back to the default browser would go round for ever.
    let entry = entry.filter(|entry| !entry.starts("omarchy-launch-browser"));
    entry.map_or_else(|| words(BROWSERS), |entry| entry.classes(sys, paths))
}

/// False for a letter that nobody sees, or that turns the text around.
fn is_seen(c: &char) -> bool {
    !is_hidden(*c)
}

/// Text for the user to read, from a file or a request: cut, and without
/// letters that nobody sees.
fn shown(text: &str) -> String {
    text.chars().filter(is_seen).take(80).collect()
}

/// Other names for the sites in `bind::WEBAPP_ALIASES`.
const SITES: &[(&str, &str)] = &[
    ("calendar", "googlecalendar"),
    ("disneyplus", "disney"),
    ("docs", "googledocs"),
    ("drive", "googledrive"),
    ("fb", "facebook"),
    ("gcal", "googlecalendar"),
    ("gdocs", "googledocs"),
    ("gdrive", "googledrive"),
    ("gmaps", "googlemaps"),
    ("googlemail", "gmail"),
    ("gpt", "chatgpt"),
    ("hn", "hackernews"),
    ("insta", "instagram"),
    ("keep", "googlekeep"),
    ("map", "googlemaps"),
    ("maps", "googlemaps"),
    ("meet", "googlemeet"),
    ("microsoftteams", "teams"),
    ("news", "googlenews"),
    ("photos", "googlephotos"),
    ("prime", "primevideo"),
    ("sheets", "googlesheets"),
    ("slides", "googleslides"),
    ("translate", "googletranslate"),
    ("twitter", "x"),
    ("wiki", "wikipedia"),
    ("yt", "youtube"),
    ("ytmusic", "youtubemusic"),
];

/// More sites people open by name. The model knows only those of
/// `bind::WEBAPP_ALIASES`, so these are for the cards alone.
const MORE_SITES: &[(&[&str], &str, &str)] = &[
    (&["adobe"], "Adobe", "https://adobe.com"),
    (&["ah", "albertheijn"], "Albert Heijn", "https://ah.nl"),
    (&["aldi"], "ALDI", "https://aldi.com"),
    (&["aliexpress"], "AliExpress", "https://aliexpress.com"),
    (&["aljazeera"], "Al Jazeera", "https://aljazeera.com"),
    (&["allegro"], "Allegro", "https://allegro.pl"),
    (&["allrecipes"], "Allrecipes", "https://allrecipes.com"),
    (&["ancestry"], "Ancestry", "https://ancestry.com"),
    (&["archwiki"], "Arch Wiki", "https://wiki.archlinux.org"),
    (&["argos"], "Argos", "https://argos.co.uk"),
    (&["artstation"], "ArtStation", "https://artstation.com"),
    (&["asos"], "ASOS", "https://asos.com"),
    (&["aur"], "AUR", "https://aur.archlinux.org"),
    (&["autotrader"], "Auto Trader", "https://autotrader.co.uk"),
    (&["babbel"], "Babbel", "https://babbel.com"),
    (&["bbciplayer", "iplayer"], "BBC iPlayer", "https://bbc.co.uk/iplayer"),
    (&["bbcnews"], "BBC News", "https://bbc.com/news"),
    (&["bbcsounds", "bbcradio"], "BBC Sounds", "https://bbc.co.uk/sounds"),
    (&["bbcsport", "bbcsports"], "BBC Sport", "https://bbc.com/sport"),
    (&["bbcweather"], "BBC Weather", "https://bbc.com/weather"),
    (&["beatport"], "Beatport", "https://beatport.com"),
    (&["behance"], "Behance", "https://behance.net"),
    (&["bestbuy"], "Best Buy", "https://bestbuy.com"),
    (&["bilibili"], "Bilibili", "https://bilibili.com"),
    (&["binance"], "Binance", "https://binance.com"),
    (&["bitwardenweb", "bitwardenvault"], "Bitwarden Web", "https://vault.bitwarden.com"),
    (&["bloomberg"], "Bloomberg", "https://bloomberg.com"),
    (&["bol", "bolcom"], "bol", "https://bol.com"),
    (&["booking", "bookingcom"], "Booking.com", "https://booking.com"),
    (&["britannica", "encyclopediabritannica"], "Britannica", "https://britannica.com"),
    (&["buienradar"], "Buienradar", "https://buienradar.nl"),
    (&["businessinsider"], "Business Insider", "https://businessinsider.com"),
    (&["buzzfeed"], "BuzzFeed", "https://buzzfeed.com"),
    (&["cambridgedictionary"], "Cambridge Dictionary", "https://dictionary.cambridge.org"),
    (&["classroom", "googleclassroom"], "Google Classroom", "https://classroom.google.com"),
    (&["cnbc"], "CNBC", "https://cnbc.com"),
    (&["cnn"], "CNN", "https://cnn.com"),
    (&["codecademy"], "Codecademy", "https://codecademy.com"),
    (&["confluence"], "Confluence", "https://atlassian.net/wiki"),
    (&["coolblue"], "Coolblue", "https://coolblue.nl"),
    (&["costco"], "Costco", "https://costco.com"),
    (&["craigslist"], "Craigslist", "https://craigslist.org"),
    (&["cratesio"], "crates.io", "https://crates.io"),
    (&["crunchbase"], "Crunchbase", "https://crunchbase.com"),
    (&["currys"], "Currys", "https://currys.co.uk"),
    (&["dailymail"], "Daily Mail", "https://dailymail.co.uk"),
    (&["dazn"], "DAZN", "https://dazn.com"),
    (&["decathlon"], "Decathlon", "https://decathlon.com"),
    (&["deepltranslate"], "DeepL", "https://deepl.com/translator"),
    (&["deliveroo"], "Deliveroo", "https://deliveroo.co.uk"),
    (&["deviantart"], "DeviantArt", "https://deviantart.com"),
    (&["devto"], "DEV", "https://dev.to"),
    (
        &["dictionary", "onlinedictionary", "englishdictionary", "dictionarycom"],
        "Dictionary.com",
        "https://dictionary.com",
    ),
    (&["discogs"], "Discogs", "https://discogs.com"),
    (&["docusign"], "DocuSign", "https://docusign.com"),
    (&["doordash"], "DoorDash", "https://doordash.com"),
    (&["dribbble"], "Dribbble", "https://dribbble.com"),
    (&["dropboxweb"], "Dropbox", "https://dropbox.com"),
    (&["edx"], "edX", "https://edx.org"),
    (&["elpais"], "El País", "https://elpais.com"),
    (&["espn"], "ESPN", "https://espn.com"),
    (&["eurosport"], "Eurosport", "https://eurosport.com"),
    (&["eventbrite"], "Eventbrite", "https://eventbrite.com"),
    (&["evernote"], "Evernote", "https://evernote.com"),
    (&["expedia"], "Expedia", "https://expedia.com"),
    (&["fandom"], "Fandom", "https://fandom.com"),
    (&["financialtimes"], "Financial Times", "https://ft.com"),
    (&["fiverr"], "Fiverr", "https://fiverr.com"),
    (&["flickr"], "Flickr", "https://flickr.com"),
    (&["forbes"], "Forbes", "https://forbes.com"),
    (&["foxnews"], "Fox News", "https://foxnews.com"),
    (&["freecodecamp"], "freeCodeCamp", "https://freecodecamp.org"),
    (&["geeksforgeeks"], "GeeksforGeeks", "https://geeksforgeeks.org"),
    (&["glassdoor"], "Glassdoor", "https://glassdoor.com"),
    (&["gofundme"], "GoFundMe", "https://gofundme.com"),
    (&["gog"], "GOG", "https://gog.com"),
    (&["googleaccount"], "Google Account", "https://myaccount.google.com"),
    (&["googleads"], "Google Ads", "https://ads.google.com"),
    (&["googleanalytics"], "Google Analytics", "https://analytics.google.com"),
    (&["googlechat"], "Google Chat", "https://chat.google.com"),
    (&["googlecloud"], "Google Cloud", "https://console.cloud.google.com"),
    (&["googlecontacts"], "Google Contacts", "https://contacts.google.com"),
    (&["googleearth"], "Google Earth", "https://earth.google.com"),
    (&["googlefinance"], "Google Finance", "https://google.com/finance"),
    (&["googleflights"], "Google Flights", "https://google.com/travel/flights"),
    (&["googleforms"], "Google Forms", "https://docs.google.com/forms"),
    (&["googleimages"], "Google Images", "https://images.google.com"),
    (&["googlescholar"], "Google Scholar", "https://scholar.google.com"),
    (&["googlesearchconsole"], "Google Search Console", "https://search.google.com/search-console"),
    (&["googleshopping"], "Google Shopping", "https://google.com/shopping"),
    (&["googletasks"], "Google Tasks", "https://tasks.google.com"),
    (&["googletrends"], "Google Trends", "https://trends.google.com"),
    (&["grammarly"], "Grammarly", "https://app.grammarly.com"),
    (&["groupon"], "Groupon", "https://groupon.com"),
    (&["guardian", "theguardian"], "The Guardian", "https://theguardian.com"),
    (&["healthline"], "Healthline", "https://healthline.com"),
    (&["homedepot", "thehomedepot"], "The Home Depot", "https://homedepot.com"),
    (&["hubspot"], "HubSpot", "https://app.hubspot.com"),
    (&["huffpost"], "HuffPost", "https://huffpost.com"),
    (&["hyprlandwiki"], "Hyprland Wiki", "https://wiki.hypr.land"),
    (&["idealo"], "idealo", "https://idealo.de"),
    (&["ign"], "IGN", "https://ign.com"),
    (&["ikea"], "IKEA", "https://ikea.com"),
    (&["imgur"], "Imgur", "https://imgur.com"),
    (&["indeed"], "Indeed", "https://indeed.com"),
    (&["instacart"], "Instacart", "https://instacart.com"),
    (&["instructables"], "Instructables", "https://instructables.com"),
    (&["internetarchive"], "Internet Archive", "https://archive.org"),
    (&["investopedia"], "Investopedia", "https://investopedia.com"),
    (&["itchio"], "itch.io", "https://itch.io"),
    (&["itv", "itvx"], "ITVX", "https://itv.com"),
    (&["johnlewis"], "John Lewis", "https://johnlewis.com"),
    (&["jstor"], "JSTOR", "https://jstor.org"),
    (&["justeat"], "Just Eat", "https://just-eat.com"),
    (&["kahoot"], "Kahoot", "https://kahoot.com"),
    (&["kickstarter"], "Kickstarter", "https://kickstarter.com"),
    (&["kleinanzeigen", "ebaykleinanzeigen"], "Kleinanzeigen", "https://kleinanzeigen.de"),
    (&["lastfm"], "Last.fm", "https://last.fm"),
    (&["leboncoin"], "leboncoin", "https://leboncoin.fr"),
    (&["lemonde"], "Le Monde", "https://lemonde.fr"),
    (&["lidl"], "Lidl", "https://lidl.com"),
    (&["lyft"], "Lyft", "https://lyft.com"),
    (&["mailchimp"], "Mailchimp", "https://mailchimp.com"),
    (&["marksandspencer"], "M&S", "https://marksandspencer.com"),
    (&["marktplaats"], "Marktplaats", "https://marktplaats.nl"),
    (&["mayoclinic"], "Mayo Clinic", "https://mayoclinic.org"),
    (&["mercadolibre"], "Mercado Libre", "https://mercadolibre.com"),
    (&["merriamwebster"], "Merriam-Webster", "https://merriam-webster.com"),
    (&["metoffice"], "Met Office", "https://metoffice.gov.uk"),
    (&["mondaycom"], "monday.com", "https://monday.com"),
    (&["moodle"], "Moodle", "https://moodle.org"),
    (&["msn"], "MSN", "https://msn.com"),
    (&["mumsnet"], "Mumsnet", "https://mumsnet.com"),
    (&["nationalgeographic"], "National Geographic", "https://nationalgeographic.com"),
    (&["nationalrail"], "National Rail", "https://nationalrail.co.uk"),
    (&["nbcnews"], "NBC News", "https://nbcnews.com"),
    (&["newegg"], "Newegg", "https://newegg.com"),
    (&["nexusmods"], "Nexus Mods", "https://nexusmods.com"),
    (&["nhs", "nhswebsite"], "NHS", "https://nhs.uk"),
    (&["npr"], "NPR", "https://npr.org"),
    (&["nytimes", "newyorktimes", "thenewyorktimes", "nyt"], "The New York Times", "https://nytimes.com"),
    (&["office365", "microsoft365"], "Microsoft 365", "https://office.com"),
    (&["olx"], "OLX", "https://olx.com"),
    (&["omarchywebsite", "omarchysite"], "Omarchy", "https://omarchy.org"),
    (&["openai"], "OpenAI", "https://openai.com"),
    (&["openstreetmap"], "OpenStreetMap", "https://openstreetmap.org"),
    (&["outlookcalendar"], "Outlook Calendar", "https://outlook.live.com/calendar"),
    (&["pandora"], "Pandora", "https://pandora.com"),
    (&["paramountplus"], "Paramount+", "https://paramountplus.com"),
    (&["patreon"], "Patreon", "https://patreon.com"),
    (&["pbs"], "PBS", "https://pbs.org"),
    (&["pbskids"], "PBS Kids", "https://pbskids.org"),
    (&["peacock", "peacocktv"], "Peacock", "https://peacocktv.com"),
    (&["pexels"], "Pexels", "https://pexels.com"),
    (&["pixabay"], "Pixabay", "https://pixabay.com"),
    (&["pokemonshowdown"], "Pokemon Showdown", "https://play.pokemonshowdown.com"),
    (&["politico"], "Politico", "https://politico.com"),
    (&["protondb"], "ProtonDB", "https://protondb.com"),
    (&["pubmed"], "PubMed", "https://pubmed.ncbi.nlm.nih.gov"),
    (&["quizlet"], "Quizlet", "https://quizlet.com"),
    (&["quora"], "Quora", "https://quora.com"),
    (&["redfin"], "Redfin", "https://redfin.com"),
    (&["researchgate"], "ResearchGate", "https://researchgate.net"),
    (&["reuters"], "Reuters", "https://reuters.com"),
    (&["reverb"], "Reverb", "https://reverb.com"),
    (&["reverso"], "Reverso", "https://reverso.net"),
    (&["rightmove"], "Rightmove", "https://rightmove.co.uk"),
    (&["robinhood"], "Robinhood", "https://robinhood.com"),
    (&["roblox"], "Roblox", "https://roblox.com"),
    (&["roll20"], "Roll20", "https://roll20.net"),
    (&["rottentomatoes"], "Rotten Tomatoes", "https://rottentomatoes.com"),
    (&["ryanair"], "Ryanair", "https://ryanair.com"),
    (&["sainsburys"], "Sainsbury's", "https://sainsburys.co.uk"),
    (&["salesforce"], "Salesforce", "https://login.salesforce.com"),
    (&["scratch"], "Scratch", "https://scratch.mit.edu"),
    (&["semanticscholar"], "Semantic Scholar", "https://semanticscholar.org"),
    (&["sephora"], "Sephora", "https://sephora.com"),
    (&["shazam"], "Shazam", "https://shazam.com"),
    (&["shein"], "SHEIN", "https://shein.com"),
    (&["shopify"], "Shopify", "https://shopify.com"),
    (&["skynews"], "Sky News", "https://news.sky.com"),
    (&["skyscanner"], "Skyscanner", "https://skyscanner.com"),
    (&["skysports"], "Sky Sports", "https://skysports.com"),
    (&["snapchat"], "Snapchat", "https://snapchat.com"),
    (&["songkick"], "Songkick", "https://songkick.com"),
    (&["spiegel", "derspiegel"], "DER SPIEGEL", "https://spiegel.de"),
    (&["splice"], "Splice", "https://splice.com"),
    (&["squarespace"], "Squarespace", "https://squarespace.com"),
    (&["steamdb"], "SteamDB", "https://steamdb.info"),
    (&["surveymonkey"], "SurveyMonkey", "https://surveymonkey.com"),
    (&["sweetwater"], "Sweetwater", "https://sweetwater.com"),
    (&["tagesschau"], "tagesschau", "https://tagesschau.de"),
    (&["techcrunch"], "TechCrunch", "https://techcrunch.com"),
    (&["temu"], "Temu", "https://temu.com"),
    (&["tesco"], "Tesco", "https://tesco.com"),
    (&["theatlantic"], "The Atlantic", "https://theatlantic.com"),
    (&["theeconomist", "economist"], "The Economist", "https://economist.com"),
    (&["theindependent"], "The Independent", "https://independent.co.uk"),
    (&["thenewyorker", "newyorker"], "The New Yorker", "https://newyorker.com"),
    (&["thesaurus"], "Thesaurus", "https://thesaurus.com"),
    (&["thetelegraph"], "The Telegraph", "https://telegraph.co.uk"),
    (&["thomann"], "Thomann", "https://thomann.de"),
    (&["ticketmaster"], "Ticketmaster", "https://ticketmaster.com"),
    (&["tinkercad"], "Tinkercad", "https://tinkercad.com"),
    (&["tradingview"], "TradingView", "https://tradingview.com"),
    (&["trainline", "thetrainline"], "Trainline", "https://thetrainline.com"),
    (&["translator", "translation", "onlinetranslator"], "Google Translate", "https://translate.google.com"),
    (&["tripadvisor"], "Tripadvisor", "https://tripadvisor.com"),
    (&["trustpilot"], "Trustpilot", "https://trustpilot.com"),
    (&["turbotax"], "TurboTax", "https://turbotax.intuit.com"),
    (&["typeform"], "Typeform", "https://typeform.com"),
    (&["uber"], "Uber", "https://uber.com"),
    (&["ubereats"], "Uber Eats", "https://ubereats.com"),
    (&["ultimateguitar"], "Ultimate Guitar", "https://ultimate-guitar.com"),
    (&["unsplash"], "Unsplash", "https://unsplash.com"),
    (&["upwork"], "Upwork", "https://upwork.com"),
    (&["urbandictionary"], "Urban Dictionary", "https://urbandictionary.com"),
    (&["usps"], "USPS", "https://usps.com"),
    (&["vimeo"], "Vimeo", "https://vimeo.com"),
    (&["vinted"], "Vinted", "https://vinted.com"),
    (&["virustotal"], "VirusTotal", "https://virustotal.com"),
    (&["w3schools"], "W3Schools", "https://w3schools.com"),
    (&["wallstreetjournal", "thewallstreetjournal", "wsj"], "The Wall Street Journal", "https://wsj.com"),
    (&["walmart"], "Walmart", "https://walmart.com"),
    (&["washingtonpost", "thewashingtonpost"], "The Washington Post", "https://washingtonpost.com"),
    (&["waybackmachine"], "Wayback Machine", "https://web.archive.org"),
    (&["waze"], "Waze", "https://waze.com"),
    (&["weather", "weatherforecast", "forecast"], "the weather forecast", "https://google.com/search?q=weather"),
    (&["webex"], "Webex", "https://webex.com"),
    (&["webmd"], "WebMD", "https://webmd.com"),
    (&["wetransfer"], "WeTransfer", "https://wetransfer.com"),
    (&["wikihow"], "wikiHow", "https://wikihow.com"),
    (&["wiktionary"], "Wiktionary", "https://wiktionary.org"),
    (&["wordle"], "Wordle", "https://nytimes.com/games/wordle"),
    (&["wordpress"], "WordPress", "https://wordpress.com"),
    (&["workday"], "Workday", "https://workday.com"),
    (&["xbox"], "Xbox", "https://xbox.com"),
    (&["xero"], "Xero", "https://go.xero.com"),
    (&["yahoo"], "Yahoo", "https://yahoo.com"),
    (&["yahoofinance"], "Yahoo Finance", "https://finance.yahoo.com"),
    (&["yahoonews"], "Yahoo News", "https://news.yahoo.com"),
    (&["yelp"], "Yelp", "https://yelp.com"),
    (&["zalando"], "Zalando", "https://zalando.com"),
    (&["zara"], "Zara", "https://zara.com"),
    (&["zendesk"], "Zendesk", "https://zendesk.com"),
    (&["zenodo"], "Zenodo", "https://zenodo.org"),
    (&["zillow"], "Zillow", "https://zillow.com"),
    (&["zoopla"], "Zoopla", "https://zoopla.co.uk"),
];

/// The name and the address of a site Makase knows.
fn site(words: &[&str]) -> Option<(&'static str, &'static str)> {
    static KNOWN: OnceLock<HashMap<String, (&str, &str)>> = OnceLock::new();
    let known = KNOWN.get_or_init(|| {
        let listed = bind::WEBAPP_ALIASES
            .iter()
            .flat_map(|(slug, label, link)| [(slug.to_string(), (*label, *link)), (squash(label), (*label, *link))]);
        let others = SITES.iter().filter_map(|(name, slug)| Some((name.to_string(), bind::webapp(slug)?)));
        let more = MORE_SITES
            .iter()
            .flat_map(|(names, label, link)| names.iter().map(|name| (name.to_string(), (*label, *link))));
        listed.chain(others).chain(more).collect()
    });
    known.get(&squash(&words.concat())).copied()
}

/// The name of the one site that was typed with a slip in it, such as `yotube`.
/// See `Shelf::slipped`.
fn site_slipped(words: &[&str]) -> Option<&'static str> {
    let [typed] = words else { return None };
    let typed = typed.to_lowercase();
    if !request::is_no_word(&typed) {
        return None;
    }
    let mut found: Vec<&str> = bind::WEBAPP_ALIASES
        .iter()
        .map(|(slug, ..)| *slug)
        .filter(|slug| slug.len() >= 5 && request::is_near(&typed, slug))
        .collect();
    found.dedup();
    if let [slug] = found[..] {
        Some(slug)
    } else {
        None
    }
}

/// The site whose name was typed with a slip in it.
pub fn site_meant(words: &[&str], shelf: &Shelf) -> Option<cards::Value> {
    let known = shelf.named(words).is_empty() && shelf.slipped(words).is_none() && site(words).is_none();
    site_slipped(words).filter(|_| known).and_then(|slug| site_named(&[slug], shelf))
}

/// The site a name stands for, such as `youtube`. It is the user's own web app
/// when there is one. One for a single page of the site is not meant, unless it
/// has the name of the site.
pub fn site_named(words: &[&str], shelf: &Shelf) -> Option<cards::Value> {
    let (label, link) = site(words)?;
    let (host, tail) = halves(link);
    let is_it = |app: &&App| {
        let Some((its_host, its_tail)) = app.web.as_deref().map(halves) else {
            return false;
        };
        let same_page = || its_tail.trim_end_matches('/') == tail.trim_end_matches('/');
        its_host.trim_start_matches("www.") == host && (same_page() || site(&[&app.name]) == Some((label, link)))
    };
    let app = shelf.apps.iter().find(is_it);
    Some(app.map_or_else(|| value(link, label), |app| value(&app.id, &app.name)))
}

/// Endings of files. `notes.txt` is no address, and `main.rs` is not either,
/// although Serbia's sites end that way. With `https://` in front it is one.
/// Perl's `pl` is left out, as most sites of Poland have it.
const FILES: &str = "7z avi bak bash bmp cc cfg conf cpp cs css csv cxx desktop diff doc docx ex exs fish flac gif go gz hpp hs htm html ini ipynb iso java jpeg jpg js json \
    jsonc jsx kt lock log lua md mjs mkv mov mp3 mp4 nix odp ods odt ogg patch pdf php png ppt pptx py qml rb rs rst scss sh sql svelte svg swift tar toml ts tsx txt vim vue \
    wav webm webp xls xlsx xml xz yaml yml zip zsh zst";

/// An address that was typed out.
pub fn address(word: &str) -> Option<cards::Value> {
    let link = link(close_edge(open_edge(word)))?;
    Some(value(&link, &link_shown(&link)))
}

fn link_shown(link: &str) -> String {
    shown(link.strip_prefix("https://").unwrap_or(link))
}

/// The address as the browser gets it, in plain letters. A name in other
/// letters becomes the one it really has, such as `xn--pple-43d.com`.
fn link(word: &str) -> Option<String> {
    let (scheme, rest) = match word.split_once("://") {
        Some((scheme, rest)) => (Some(["https", "http"].into_iter().find(|known| scheme.eq_ignore_ascii_case(known))?), rest),
        None => (None, word),
    };
    let (host, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let (name, port) = match host.split_once(':') {
        Some((name, port)) => (name, Some(port.parse::<u16>().ok().filter(|port| *port > 0)?)),
        None => (host, None),
    };
    let labels = name.split('.').map(label).collect::<Option<Vec<String>>>()?;
    // "Localhost:3000" and the address of a router have no certificate.
    let is_number = |label: &String| label.len() < 4 && label.parse::<u8>().is_ok();
    let is_near = labels == ["localhost"] && port.is_some() || labels.len() == 4 && labels.iter().all(is_number);
    if scheme.is_none() && !is_near {
        let last = labels.last().filter(|_| labels.len() > 1)?;
        let is_ending = last.starts_with("xn--") || last.len() > 1 && last.bytes().all(|byte| byte.is_ascii_lowercase());
        if !is_ending || tail.is_empty() && FILES.split(' ').any(|ending| ending == last) {
            return None;
        }
    }
    let port = port.map_or(String::new(), |port| format!(":{port}"));
    let after = format!("://{}{port}{}", labels.join("."), encoded(tail, |byte| byte.is_ascii_graphic()));
    bind::check_url(&format!("https{after}")).ok()?;
    Some(format!("{}{after}", scheme.unwrap_or(if is_near { "http" } else { "https" })))
}

/// One part of a host name, in the letters that are sent.
fn label(part: &str) -> Option<String> {
    let lower = part.to_lowercase();
    // A browser reads an accent that is a sign of its own, and a wide letter,
    // as another name than the one that would be worked out here.
    let fits = |c: char| c == '-' || c.is_alphanumeric() && !matches!(c, '\u{300}'..='\u{36f}' | '\u{ff00}'..='\u{ffef}');
    if lower.is_empty() || lower.starts_with('-') || !lower.chars().all(fits) {
        return None;
    }
    let label = if lower.is_ascii() { lower } else { format!("xn--{}", punycode(&lower)?) };
    (label.len() <= 63).then_some(label)
}

/// A name in plain letters, by RFC 3492: the plain letters it has, and then
/// where each of the others goes.
fn punycode(text: &str) -> Option<String> {
    let letters: Vec<u32> = text.chars().map(u32::from).collect();
    let mut out: String = text.chars().filter(char::is_ascii).collect();
    let plain = out.len() as u32;
    if plain > 0 {
        out.push('-');
    }
    let (mut at, mut delta, mut bias, mut done) = (128u32, 0u32, 72u32, plain);
    while (done as usize) < letters.len() {
        let next = letters.iter().copied().filter(|letter| *letter >= at).min()?;
        delta = delta.checked_add((next - at).checked_mul(done + 1)?)?;
        at = next;
        for letter in &letters {
            if *letter < at {
                delta = delta.checked_add(1)?;
            }
            if *letter != at {
                continue;
            }
            let (mut left, mut k) = (delta, 36);
            loop {
                let limit = k.max(bias + 1).saturating_sub(bias).min(26);
                if left < limit {
                    break;
                }
                out.push(digit(limit + (left - limit) % (36 - limit)));
                left = (left - limit) / (36 - limit);
                k += 36;
            }
            out.push(digit(left));
            // How long the next number is likely to be.
            delta = if done == plain { delta / 700 } else { delta / 2 };
            done += 1;
            delta += delta / done;
            let mut steps = 0;
            while delta > 455 {
                delta /= 35;
                steps += 36;
            }
            bias = steps + 36 * delta / (delta + 38);
            delta = 0;
        }
        delta += 1;
        at += 1;
    }
    Some(out)
}

/// `a` to `z`, then `0` to `9`.
fn digit(n: u32) -> char {
    let n = n as u8;
    char::from(if n < 26 { b'a' + n } else { b'0' + (n - 26) })
}

/// Every byte that `keeps` does not hold for becomes `%20` or the like.
fn encoded(text: &str, keeps: fn(u8) -> bool) -> String {
    text.bytes()
        .map(|byte| if keeps(byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") })
        .collect()
}

/// The longest search, in letters.
const SEARCH: usize = 300;

/// The address of a search. The words are one value in it, whatever they hold.
/// They go where `{}` is, or at the end.
fn search(start: &str, text: &str) -> String {
    let (front, end) = start.split_once("{}").unwrap_or((start, ""));
    format!("{front}{}{end}", encoded(text, |byte| byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte)))
}

/// A folder of the user's: the words for it, its name, and what `xdg-user-dir`
/// calls it.
const FOLDERS: &[(&[&str], &str, &str)] = &[
    (&["downloads", "download"], "Downloads", "DOWNLOAD"),
    (&["documents", "document"], "Documents", "DOCUMENTS"),
    (&["pictures", "picture", "photos", "photo", "pics", "images", "photographs"], "Pictures", "PICTURES"),
    (&["videos", "video", "movies", "recordings"], "Videos", "VIDEOS"),
    (&["music", "songs"], "Music", "MUSIC"),
    (&["desktop"], "Desktop", "DESKTOP"),
    (&["home"], "Home", ""),
    (&["screenshots", "screenshot"], "Screenshots", ""),
    (&["config", "configs", "configuration"], "Config", ""),
    (&["trash", "trashcan", "bin"], "Trash", ""),
];

/// A folder of the user's, such as `downloads`.
pub fn folder_named(words: &[&str]) -> Option<cards::Value> {
    let [word] = words else { return None };
    let word = word.to_lowercase();
    let (names, says, _) = FOLDERS.iter().find(|(names, ..)| names.contains(&word.as_str()))?;
    Some(value(names[0], says))
}

/// Another folder of the user's, by its path or as "projects folder". It may be
/// in the home folder, or in one of the folders everybody has there.
pub fn folder_at_home(words: &[&str], paths: &Paths) -> Option<cards::Value> {
    let (name, is_behind) = match words {
        [hidden] if hidden.starts_with('.') => (hidden.trim_end_matches('/').to_string(), false),
        [path] if path.starts_with('/') => return folder_anywhere(path),
        ["folder" | "directory", path] if path.starts_with('/') => return folder_anywhere(path),
        [path, "folder" | "directory"] if path.starts_with('/') => return folder_anywhere(path),
        [path] => (path.strip_prefix("~/")?.trim_end_matches('/').to_string(), false),
        ["folder" | "directory", "called" | "named", name @ ..] => (name.join(" "), true),
        // One word behind it is its name, also of one that is not there.
        ["folder" | "directory", name] => (name.to_string(), true),
        ["folder" | "directory", name @ ..] => (name.join(" "), false),
        [name @ .., "folder" | "directory" | "dir"] => (name.join(" "), true),
        _ => return None,
    };
    // Downloads may be elsewhere than in the home folder. A path says where.
    let is_path = matches!(words, [path] if path.starts_with("~/"));
    if !is_path && folder_named(&[name.as_str()]).is_some() {
        return None;
    }
    // As it is written there, or nearly so. A path has to be right.
    let all = |inside: &str| {
        let found = std::fs::read_dir(paths.home.join(inside)).into_iter().flatten().flatten();
        found.filter_map(|entry| entry.file_name().into_string().ok()).collect::<Vec<String>>()
    };
    let wanted = squash(&name);
    let like = |all: &[String]| {
        let same = all.iter().find(|there| **there == name);
        same.or_else(|| all.iter().find(|there| !wanted.is_empty() && squash(there) == wanted)).cloned()
    };
    let there = if name.contains('/') { Some(name.clone()) } else { like(&all("")) };
    if let Some(found) = there.and_then(|there| at_home(&there, paths)) {
        return Some(value(&format!("~/{found}"), &shown(&found)));
    }
    // `work` says that it is not there.
    if is_path && !name.contains('/') && is_a_name(&name) {
        return Some(value(&format!("~/{name}"), &shown(&name)));
    }
    if !is_behind || name.contains('/') {
        return None;
    }
    let below = |(_, inside, xdg): &(&[&str], &str, &str)| {
        let there = like(&all(inside)).filter(|_| !xdg.is_empty())?;
        at_home(&format!("{inside}/{there}"), paths)
    };
    let mut found = FOLDERS.iter().filter_map(below);
    match (found.next(), found.next()) {
        (Some(one), None) => Some(value(&format!("~/{one}"), &shown(&one))),
        // `work` says that it is not there.
        (None, _) if is_a_name(&name) => Some(value(&format!("~/{name}"), &name)),
        _ => None,
    }
}

/// A folder outside of the home folder, by its whole path, such as `/tmp`. `work` says
/// when it is not there.
fn folder_anywhere(path: &str) -> Option<cards::Value> {
    let bare = path.trim_end_matches('/');
    let bare = if bare.is_empty() { "/" } else { bare };
    is_whole_path(bare).then(|| value(bare, &shown(bare)))
}

fn is_whole_path(path: &str) -> bool {
    let parts = Path::new(path).components();
    path.starts_with('/') && !path.contains(char::is_control) && parts.skip(1).all(|part| matches!(part, std::path::Component::Normal(_)))
}

/// Whether "the stems folder" has a name for a folder in it. "The last folder"
/// and "the folder with my downloads" have none.
fn is_a_name(name: &str) -> bool {
    const OTHERS: &[&str] = &[
        "the",
        "my",
        "a",
        "an",
        "this",
        "that",
        "these",
        "those",
        "our",
        "his",
        "her",
        "their",
        "your",
        "another",
        "other",
        "new",
        "last",
        "latest",
        "newest",
        "recent",
        "first",
        "right",
        "same",
        "whole",
        "current",
        "open",
        "parent",
        "empty",
        "biggest",
        "and",
        "or",
        "of",
        "in",
        "on",
        "for",
        "with",
        "to",
        "from",
        "where",
        "file",
        "files",
        "folder",
        "app",
        "theme",
        "wallpaper",
        "background",
        "backgrounds",
        "font",
    ];
    let words: Vec<&str> = name.split(' ').collect();
    let is_slip = |word: &str| request::is_no_word(word) && FOLDERS.iter().flat_map(|(names, ..)| *names).any(|known| request::is_near(word, known));
    let fits = |word: &&str| word.chars().any(char::is_alphanumeric) && !OTHERS.contains(word) && !is_slip(word);
    let is_usual = words.iter().all(|word| folder_named(&[word]).is_some());
    !is_usual && words.len() <= 3 && words.iter().all(|word| fits(&&*word.to_lowercase()))
}

/// The name itself, if it is a folder below the home folder.
fn at_home(name: &str, paths: &Paths) -> Option<String> {
    let is_inside = !name.is_empty() && Path::new(name).components().all(|part| matches!(part, std::path::Component::Normal(_)));
    (is_inside && !name.contains(char::is_control) && paths.home.join(name).is_dir()).then(|| name.into())
}

/// The folder that fills a slot: what it is called, and where it is or why it is
/// not there.
fn folder_of_slot(with: &str, sys: &dyn System, paths: &Paths) -> Result<(String, Result<PathBuf, String>), String> {
    if let Some(name) = with.strip_prefix("~/") {
        let says = shown(name);
        let path = at_home(name, paths).map(|name| paths.home.join(name));
        // A saved plan may hold anything here, such as the way out of the home folder.
        if path.is_none() && (name.contains('/') || !is_a_name(name)) {
            return Err("that folder is not there".into());
        }
        let why = format!("There is no folder called {says} in the home folder.");
        return Ok((says, path.ok_or(why)));
    }
    if with.starts_with('/') {
        let says = shown(with);
        let path = Some(PathBuf::from(with)).filter(|path| is_whole_path(with) && path.is_dir());
        return Ok((says.clone(), path.ok_or(format!("There is no folder {says} on this computer."))));
    }
    let (_, name, _) = FOLDERS.iter().find(|(names, ..)| names[0] == with).ok_or("that is not a folder Makase knows")?;
    Ok((
        name.to_string(),
        folder(with, sys, paths).ok_or_else(|| match *name {
            // It comes with the first file that is thrown away.
            "Trash" => "The trash is empty. Nothing was thrown away yet.".into(),
            _ => format!("There is no {name} folder here."),
        }),
    ))
}

/// Where a folder is, or `None` when it is not there.
pub fn folder(id: &str, sys: &dyn System, paths: &Paths) -> Option<PathBuf> {
    let (_, name, xdg) = FOLDERS.iter().find(|(names, ..)| names[0] == id)?;
    let path = match *name {
        "Home" => paths.home.clone(),
        "Screenshots" => screenshots(&env, sys, paths),
        "Config" => paths.home.join(".config"),
        "Trash" => paths.home.join(".local/share/Trash/files"),
        _ => {
            let said = sys.ask("xdg-user-dir", &words(&[xdg])).ok().filter(|out| out.ok);
            let said = said.map(|out| PathBuf::from(out.stdout.trim_end_matches('\n')));
            // It gives the home folder for one that is not set.
            said.filter(|path| path.is_absolute() && *path != paths.home).unwrap_or_else(|| paths.home.join(name))
        }
    };
    path.is_dir().then_some(path)
}

/// Where Omarchy saves screenshots.
fn screenshots(env: &dyn Fn(&str) -> Option<OsString>, sys: &dyn System, paths: &Paths) -> PathBuf {
    let set = ["OMASNAP_SCREENSHOT_DIR", "OMARCHY_SCREENSHOT_DIR"].iter().find_map(|name| env(name));
    let pictures = || folder("pictures", sys, paths).unwrap_or_else(|| paths.home.join("Pictures"));
    set.map_or_else(|| pictures().join("Screenshots"), PathBuf::from)
}

/// The newest file of a folder whose name, in small letters, `counts`.
fn newest(folder: &Path, counts: fn(&str) -> bool) -> Option<PathBuf> {
    let files = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter(|file| counts(&file.file_name().to_string_lossy().to_lowercase()));
    let dated = files.filter_map(|file| {
        let meta = std::fs::metadata(file.path()).ok().filter(|meta| meta.is_file())?;
        Some((meta.modified().ok()?, file.path()))
    });
    dated.max().map(|(_, path)| path)
}

fn is_picture(name: &str) -> bool {
    !name.starts_with('.') && [".png", ".jpg", ".jpeg", ".webp"].iter().any(|ending| name.ends_with(ending))
}

/// One the browser is still writing does not count.
fn is_download(name: &str) -> bool {
    !name.starts_with('.') && ![".crdownload", ".part", ".tmp", ".download"].iter().any(|ending| name.ends_with(ending))
}

/// A path as the user may read it.
pub fn short(path: &Path, paths: &Paths) -> String {
    let path = path
        .strip_prefix(&paths.home)
        .map_or_else(|_| path.display().to_string(), |rest| format!("~/{}", rest.display()));
    shown(path.strip_suffix('/').unwrap_or(&path))
}

/// Whether this Omarchy has a command. Where its commands are not found, it is
/// taken to have them all.
fn has_command(name: &str, paths: &Paths) -> bool {
    let bins: Vec<PathBuf> = paths.bins().filter(|bin| bin.is_dir()).collect();
    bins.is_empty() || bins.iter().any(|bin| bin.join(name).exists())
}

/// The window that is about to come.
enum New {
    Any,
    App(Entry),
    /// A window of the browser. An address may open in one that is there.
    Browser {
        tab: bool,
    },
    /// The music app, or its window when it is open.
    Music,
}

enum Job {
    /// There is nothing to run, and this says why.
    Nothing(String),
    /// A menu of Omarchy's, which is no window.
    Menu(Vec<String>),
    Start {
        line: Vec<String>,
        /// The line as the user reads it, when that is another one.
        reads: Option<String>,
        new: New,
        /// The card of `window.rs` for the window once it is there.
        then: Option<&'static str>,
    },
    /// A command of Omarchy's that puts nothing on the screen.
    Set(Vec<String>),
    Go(Window),
    Close(Vec<Window>),
}

/// What a deed comes to on this desktop.
struct Work {
    /// What the value of the slot is called.
    says: Option<String>,
    about: Option<String>,
    at_most: Option<Enter>,
    /// Here it costs more than the card says.
    effect: Option<cards::Effect>,
    job: Job,
}

impl Work {
    fn new(job: Job) -> Work {
        Work {
            says: None,
            about: None,
            at_most: None,
            effect: None,
            job,
        }
    }

    fn nothing(why: impl Into<String>) -> Work {
        Work::new(Job::Nothing(why.into()))
    }

    fn start(line: &[&str], new: New) -> Work {
        let (line, reads) = (words(line), None);
        Work::new(Job::Start { line, reads, new, then: None })
    }

    fn open(link: &str) -> Work {
        Work::start(&["omarchy-launch-browser", link], New::Browser { tab: true })
    }

    /// A file or a folder. What shows it becomes an app of its own, so it stays
    /// when Omarchy's shell ends.
    fn show(path: &Path, paths: &Paths) -> Work {
        let line = words(&["uwsm-app", "--", "xdg-open", &path.to_string_lossy()]);
        let reads = Some(format!("xdg-open {}", short(path, paths)));
        Work::new(Job::Start {
            line,
            reads,
            new: New::Any,
            then: None,
        })
    }

    fn says(self, name: impl Into<String>) -> Work {
        let says = Some(name.into());
        Work { says, ..self }
    }
}

/// Works a deed out without changing anything. `plan` shows it and `run` does
/// it. What is in `with` may come from a saved plan, so it is checked here.
fn work(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Work, String> {
    let with = deed.with.first().map_or("", String::as_str);
    Ok(match deed.card.id {
        "open.terminal" | "open.terminal_full" => {
            let mut work = Work::start(&["omarchy-launch-terminal"], New::Any);
            if let (Job::Start { then, .. }, "open.terminal_full") = (&mut work.job, deed.card.id) {
                *then = Some("window.full");
            }
            work
        }
        "open.browser" => Work::start(&["omarchy-launch-browser"], New::Browser { tab: false }),
        // Omarchy 4.5 has only the second.
        "open.files" if has_command("omarchy-launch-files", paths) => Work::start(&["omarchy-launch-files"], New::Any),
        "open.files" => Work::start(&["omarchy-launch-nautilus"], New::Any),
        "open.look" | "open.look_for" => {
            let files = Deed {
                card: cards::find("open.files").ok_or("no such card")?,
                with: &[],
                on: deed.on,
            };
            Work {
                about: Some("Makase cannot search for files. The file manager can.".into()),
                ..work(&files, sys, paths)?.says(shown(with))
            }
        }
        "open.editor" => Work::start(&["omarchy-launch-editor"], New::Any),
        "open.write" => Work {
            about: Some("Makase cannot write in it. The words are for you to type there.".into()),
            ..Work::start(&["omarchy-launch-editor"], New::Any).says(shown(with))
        },
        "open.music" => Work::start(&["omarchy-launch-spotify"], New::Music),
        "open.private" => Work::start(&["omarchy-launch-browser", "--private"], New::Browser { tab: false }),
        "open.activity" => Work::start(&["omarchy-launch-tui", "btop"], New::Any),
        "open.app" => open_app(with, paths),
        "open.full" | "open.max" | "open.float" => {
            let mut work = open_app(with, paths);
            if let Job::Start { then, .. } = &mut work.job {
                *then = THEN.iter().find(|(card, _)| *card == deed.card.id).map(|(_, then)| *then);
            }
            work
        }
        // The menu itself is no entry of it.
        "open.menu" => Work::new(Job::Menu(words(&["omarchy", "menu", "summon", "root"]))),
        "open.settings" => summon("setup", paths),
        "open.apps" => summon("apps", paths),
        "open.store" => summon("install", paths),
        "open.site" if is_id(with) => open_app(with, paths),
        "open.site_new" => {
            let site = Deed {
                card: cards::find("open.site").ok_or("no such card")?,
                with: deed.with,
                on: deed.on,
            };
            let mut work = work(&site, sys, paths)?;
            // A web app has a window of its own anyway. Every browser takes this word.
            if let Job::Start {
                line, new: New::Browser { tab }, ..
            } = &mut work.job
            {
                line.insert(1, "--new-window".into());
                *tab = false;
            }
            work
        }
        "open.site_full" => {
            let site = Deed {
                card: cards::find("open.site").ok_or("no such card")?,
                with: deed.with,
                on: deed.on,
            };
            let mut work = work(&site, sys, paths)?;
            if let Job::Start { then, .. } = &mut work.job {
                *then = Some("window.full");
            }
            work
        }
        "open.site" => {
            let all = bind::WEBAPP_ALIASES.iter().map(|(_, label, link)| (*label, *link));
            let mut all = all.chain(MORE_SITES.iter().map(|(_, label, link)| (*label, *link)));
            let (label, link) = all.find(|(_, link)| *link == with).ok_or("that is not a site Makase knows")?;
            Work::open(link).says(label)
        }
        "open.address" => {
            let link = link(with).filter(|link| link == with).ok_or("that is not an address Makase can open")?;
            // Its letters may look like others. The user reads the name it has.
            let odd = halves(&link).0.split('.').any(|label| label.starts_with("xn--"));
            Work {
                at_most: odd.then_some(Enter::Twice),
                ..Work::open(&link).says(link_shown(&link))
            }
        }
        "open.search" => search_for(with),
        "open.videos" if is_no_video(with) => Work::nothing("To search YouTube, type: search youtube for, and then what to look for").says(shown(with)),
        "open.videos" => look_up(VIDEOS, without_place(with, &["youtube", "yt"])),
        "open.folder" => {
            let (name, path) = folder_of_slot(with, sys, paths)?;
            path.map_or_else(Work::nothing, |path| Work::show(&path, paths)).says(name)
        }
        // Omarchy's own key for the terminal says where it starts in the same way.
        "open.terminal_in" => {
            let (name, path) = folder_of_slot(with, sys, paths)?;
            path.map_or_else(Work::nothing, |path| terminal_at(&path, paths)).says(name)
        }
        "open.shot" => match newest(&screenshots(&env, sys, paths), is_picture) {
            Some(file) => Work::show(&file, paths),
            None => Work::nothing("There is no screenshot yet."),
        },
        // The file could do anything when it is opened. That is for the user.
        "open.download" => match folder("downloads", sys, paths).and_then(|folder| Some((newest(&folder, is_download)?, folder))) {
            Some((file, folder)) => Work {
                about: Some(shown(&file.file_name().unwrap_or_default().to_string_lossy())),
                ..Work::show(&folder, paths)
            },
            None => Work::nothing("There is no download yet."),
        },
        "focus.app" | "close.app" => windows_of(deed, with, sys, paths)?,
        other => match more::work(deed, sys, paths)? {
            Some(work) => work,
            None => return Err(format!("`{other}` is not something that opens")),
        },
    })
}

fn terminal_at(path: &Path, paths: &Paths) -> Work {
    let start = |path: &str| ["uwsm-app", "--", "xdg-terminal-exec", &format!("--dir={path}")].map(String::from).to_vec();
    Work::new(Job::Start {
        line: start(&path.to_string_lossy()),
        reads: Some(start(&short(path, paths))[2..].join(" ")),
        new: New::Any,
        then: None,
    })
}

/// True for an app that has a window.
pub fn is_open(id: &str, here: &Here) -> bool {
    let Ok(entry) = app(id, here.paths) else { return false };
    let classes = entry.classes(here.sys, here.paths);
    hypr::windows(here.sys).is_ok_and(|windows| windows.iter().any(|window| has_class(&classes, window)))
}

fn look_up(start: &str, text: &str) -> Work {
    let work = match text.chars().count() {
        1..=SEARCH => Work::open(&search(start, text)),
        _ => Work::nothing(format!("A search can have up to {SEARCH} letters.")),
    };
    work.says(shown(text))
}

/// The words to look for without the place to look in, which stands in front of
/// them or behind: "in google cheap flights", "trains in youtube". "Jobs at
/// google" names no place to look.
fn without_place<'a>(text: &'a str, places: &[&str]) -> &'a str {
    let small = text.to_ascii_lowercase();
    for place in places.iter().flat_map(|place| ["in", "on", "using"].map(|way| format!("{way} {place}"))) {
        if small.strip_prefix(&place).is_some_and(|rest| rest.starts_with(' ')) {
            let rest = text[place.len()..].trim_start();
            return rest.strip_prefix("for ").unwrap_or(rest);
        }
        if let Some(front) = small.strip_suffix(&format!(" {place}")) {
            return &text[..front.len()];
        }
    }
    text
}

/// "YouTube away now" and "youtube is so slow" say how it is, and look for nothing.
fn is_no_video(text: &str) -> bool {
    const STATES: &[&str] = &[
        "away", "closed", "off", "isn't", "isnt", "won't", "wont", "doesn't", "doesnt", "keeps", "stopped", "froze", "louder", "quieter", "too",
    ];
    const IS: &[&str] = &["slow", "broken", "down", "frozen", "stuck", "loud", "quiet", "open", "so", "too", "not", "still"];
    let small = text.to_lowercase();
    let words: Vec<&str> = small.split(' ').collect();
    matches!(words[..], [only] if ["open", "on", "up", "back", "again", "down"].contains(&only))
        || STATES.contains(&words[0])
        || matches!(words[..], ["is", how, ..] if IS.contains(&how))
}

/// A search for something that is on the disk: "a file called taxes", "the rota
/// pdf", "the recipe I saved last week". Without an article in front it is a
/// search somebody typed for the web, such as "pdf from word".
fn is_a_file(words: &[&str]) -> bool {
    const PAPERS: &[&str] = &[
        "file",
        "files",
        "folder",
        "document",
        "documents",
        "pdf",
        "pdfs",
        "docx",
        "doc",
        "spreadsheet",
        "presentation",
        "zip",
        "scan",
        "attachment",
        "invoice",
        "receipt",
    ];
    const KEPT: &[&str] = &[
        "saved",
        "wrote",
        "made",
        "downloaded",
        "scanned",
        "edited",
        "exported",
        "recorded",
        "signed",
        "stored",
        "kept",
        "lost",
        "drew",
        "finished",
    ];
    let words = match words {
        ["anything" | "something" | "everything", "called" | "named", _, ..] => return true,
        ["the" | "a" | "an" | "some" | "my" | "that", rest @ ..] => rest,
        _ => return false,
    };
    let ends = |at: usize| {
        words
            .get(at + 1)
            .is_none_or(|next| ["called", "named", "with", "from", "about", "for", "i", "that", "where", "of"].contains(next))
    };
    let is_paper = words.iter().take(4).enumerate().any(|(at, word)| PAPERS.contains(word) && ends(at));
    is_paper || (1..words.len()).any(|at| KEPT.contains(&words[at]) && words[at.saturating_sub(2)..at].contains(&"i"))
}

/// The most words that say which file is meant.
pub const LONGEST_FILE: usize = 12;

/// True for words that name something the user keeps on the disk: "the letter from
/// the bank", "my cv", "that pdf about owls", "the essay I wrote". "A pdf reader"
/// and "a letter template" are no files, and what should be done with one is for
/// another card.
pub fn is_kept(words: &[&str]) -> bool {
    const PAPERS: &[&str] = &[
        "file",
        "files",
        "folder",
        "folders",
        "document",
        "documents",
        "doc",
        "docs",
        "docx",
        "pdf",
        "pdfs",
        "letter",
        "letters",
        "invoice",
        "invoices",
        "receipt",
        "receipts",
        "bill",
        "bills",
        "essay",
        "essays",
        "homework",
        "report",
        "reports",
        "presentation",
        "slides",
        "powerpoint",
        "spreadsheet",
        "spreadsheets",
        "presentations",
        "cv",
        "resume",
        "contract",
        "contracts",
        "scan",
        "scans",
        "worksheet",
        "worksheets",
        "lesson",
        "lessons",
        "assignment",
        "assignments",
        "thesis",
        "draft",
        "drafts",
        "manuscript",
        "budget",
        "timesheet",
        "payslip",
        "payslips",
        "zip",
        "paperwork",
        "papers",
        "recordings",
        "certificate",
        "photos",
        "pictures",
        "pics",
        "videos",
    ];
    const MADE: &[&str] = &[
        "saved",
        "wrote",
        "made",
        "worked",
        "scanned",
        "edited",
        "exported",
        "recorded",
        "signed",
        "stored",
        "kept",
        "drew",
        "finished",
        "downloaded",
    ];
    // What comes behind the name of a thing, and not what makes another thing of it.
    const GOES_ON: &[&str] = &[
        "called", "named", "with", "from", "about", "for", "i", "i've", "ive", "we", "that", "where", "of", "on", "in", "to", "again", "please", "last",
    ];
    // A file does not get these from a file manager that only opens.
    const DEEDS: &[&str] = &[
        "it",
        "its",
        "find",
        "open",
        "show",
        "need",
        "want",
        "should",
        "workspace",
        "them",
        "bring",
        "close",
        "turn",
        "mute",
        "and",
        "then",
        "or",
        "but",
        "send",
        "email",
        "mail",
        "print",
        "delete",
        "remove",
        "rename",
        "share",
        "attach",
        "attached",
        "attachment",
        "upload",
        "copy",
        "export",
        "translate",
        "fix",
        "change",
        "edit",
        "template",
        "online",
        "web",
        "google",
        "window",
        "tab",
        "page",
        "app",
        "best",
        "cell",
        "line",
        "paragraph",
        "column",
        "row",
    ];
    let small: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    let small: Vec<&str> = small.iter().map(String::as_str).collect();
    // "The essay on the right" says where a window goes.
    if small
        .windows(3)
        .any(|three| three[0] == "on" && ["the", "my"].contains(&three[1]) && ["left", "right", "side"].contains(&three[2]))
    {
        return false;
    }
    // "Budget.xlsx" and "holiday plan.docx".
    const ENDINGS: &[&str] = &[
        "pdf", "doc", "docx", "odt", "rtf", "txt", "md", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "odp", "epub", "zip", "jpg", "jpeg", "png", "mp3", "wav", "mp4", "mkv",
    ];
    let is_named = small
        .last()
        .and_then(|word| word.rsplit_once('.'))
        .is_some_and(|(name, ending)| !name.is_empty() && !name.contains('/') && ENDINGS.contains(&ending));
    if is_named && words.len() < 5 && !small.iter().any(|word| DEEDS.contains(word)) {
        return true;
    }
    let small = match small[..] {
        ["all", "of", ref rest @ ..] | ["all", ref rest @ ..] => rest,
        _ => &small[..],
    };
    // "Open homework" needs no "my".
    if matches!(small, [only] if ["homework", "cv", "resume", "thesis", "essay", "payslip", "payslips", "timesheet"].contains(only)) {
        return true;
    }
    let [whose, rest @ ..] = small else { return false };
    if rest.is_empty() || words.len() > LONGEST_FILE || small.iter().any(|word| DEEDS.contains(word)) {
        return false;
    }
    // "My documents" and "the folder with my downloads" are folders everybody has.
    const USUAL: &[&str] = &["downloads", "documents", "pictures", "photos", "videos", "music", "screenshots", "desktop"];
    let is_usual = |at: usize| {
        let stands_alone = at == 0 || ["the", "my", "all", "with", "of"].contains(&rest[at - 1]);
        stands_alone && USUAL.contains(&rest[at]) && rest.get(at + 1).is_none_or(|next| !["from", "about", "of"].contains(next))
    };
    if (0..rest.len().min(4)).any(is_usual) {
        return false;
    }
    let i_did = (1..rest.len()).any(|at| MADE.contains(&rest[at]) && rest[at.saturating_sub(3)..at].iter().any(|word| ["i", "we", "i've", "ive"].contains(word)));
    let ends = |at: usize| rest.get(at + 1).is_none_or(|next| GOES_ON.contains(next));
    // "The page in the document" is not the document.
    let names = rest
        .iter()
        .take(4)
        .take_while(|word| !["in", "on", "of", "from", "with", "for", "to", "where", "i", "the", "my", "a"].contains(word))
        .enumerate();
    let is_paper = names.filter(|(_, word)| PAPERS.contains(word)).any(|(at, _)| ends(at));
    match *whose {
        "the" | "my" | "our" | "that" | "those" | "his" | "her" | "their" => is_paper || i_did && !rest.contains(&"song"),
        // "A letter" is a new one, and "a file called taxes" is there.
        "a" | "an" | "some" => is_paper && (i_did || rest.iter().any(|word| ["called", "named"].contains(word))),
        _ => false,
    }
}

/// A search for something of the desktop or of the house. The web has neither.
fn is_no_search(words: &[&str]) -> bool {
    const THINGS: &[&str] = &[
        "window",
        "windows",
        "workspace",
        "theme",
        "themes",
        "bar",
        "dock",
        "tab",
        "tabs",
        "setting",
        "settings",
        "volume",
        "brightness",
        "notification",
        "notifications",
        "keybinding",
        "keybindings",
        "screenshot",
        "screenshots",
        "song",
        "songs",
        "password",
    ];
    const OWN: &[&str] = &[
        "cursor",
        "pointer",
        "mouse",
        "phone",
        "keys",
        "car",
        "glasses",
        "wallet",
        "remote",
        "app",
        "wallpaper",
        "background",
        "wallpapers",
        "backgrounds",
    ];
    const NOTHING: &[&str] = &[
        "it",
        "them",
        "this",
        "that",
        "something",
        "anything",
        "someone",
        "somebody",
        "everything",
        "out",
        "more",
        "help",
        "again",
        "stuff",
        "nothing",
    ];
    const VERBS: &[&str] = &["close", "open", "move", "put", "make", "play", "delete", "send", "print", "bring", "show", "copy"];
    let (Some(first), Some(last)) = (words.first(), words.last()) else { return false };
    // "Install windows" and "guitar tabs" are for the web.
    let is_one = ["the", "my", "a", "an", "this", "that", "another"].contains(first) && (2..4).contains(&words.len());
    let is_wanted = words.iter().any(|word| ["best", "cheapest", "top", "good", "new", "cheap"].contains(word));
    let is_short = is_one && !is_wanted && (THINGS.contains(last) || ["the", "my"].contains(first) && OWN.contains(last));
    let goes_on = words
        .windows(3)
        .any(|three| three[0] == "and" && VERBS.contains(&three[1]) && ["it", "them", "that"].contains(&three[2]));
    is_short || goes_on || words.len() == 1 && NOTHING.contains(first)
}

/// The start of a search on YouTube.
const VIDEOS: &str = "https://www.youtube.com/results?search_query=";

/// The start of a search of the web.
const WEB: &str = "https://www.google.com/search?q=";

/// Sites that take a search in their address: the name as in `site`, and the
/// address up to the words. A few have something behind the words, after `{}`.
const SEARCHES: &[(&str, &str)] = &[
    ("Amazon", "https://www.amazon.com/s?k="),
    ("Arch Wiki", "https://wiki.archlinux.org/index.php?search="),
    ("AUR", "https://aur.archlinux.org/packages?K="),
    ("BBC", "https://www.bbc.co.uk/search?q="),
    ("BBC News", "https://www.bbc.co.uk/search?q="),
    ("Bing", "https://www.bing.com/search?q="),
    ("Discogs", "https://www.discogs.com/search/?q="),
    ("DuckDuckGo", "https://duckduckgo.com/?q="),
    ("eBay", "https://www.ebay.com/sch/i.html?_nkw="),
    ("Etsy", "https://www.etsy.com/search?q="),
    ("GitHub", "https://github.com/search?type=repositories&q="),
    ("Google Images", "https://www.google.com/search?udm=2&q="),
    ("Google Maps", "https://www.google.com/maps/search/?api=1&query="),
    ("Google News", "https://news.google.com/search?q="),
    ("Google Scholar", "https://scholar.google.com/scholar?q="),
    ("IKEA", "https://www.ikea.com/us/en/search/?q="),
    ("IMDb", "https://www.imdb.com/find/?q="),
    ("Internet Archive", "https://archive.org/search?query="),
    ("JSTOR", "https://www.jstor.org/action/doBasicSearch?Query="),
    ("Marktplaats", "https://www.marktplaats.nl/q/{}/"),
    ("NHS", "https://www.nhs.uk/search/results?q="),
    ("Pinterest", "https://www.pinterest.com/search/pins/?q="),
    ("PubMed", "https://pubmed.ncbi.nlm.nih.gov/?term="),
    ("Reddit", "https://www.reddit.com/search/?q="),
    ("Semantic Scholar", "https://www.semanticscholar.org/search?q="),
    ("SoundCloud", "https://soundcloud.com/search?q="),
    ("Spotify", "https://open.spotify.com/search/"),
    ("Stack Overflow", "https://stackoverflow.com/search?q="),
    ("Steam", "https://store.steampowered.com/search/?term="),
    ("TikTok", "https://www.tiktok.com/search?q="),
    ("Twitch", "https://www.twitch.tv/search?term="),
    ("Ultimate Guitar", "https://www.ultimate-guitar.com/search.php?search_type=title&value="),
    ("Urban Dictionary", "https://www.urbandictionary.com/define.php?term="),
    ("Vinted", "https://www.vinted.com/catalog?search_text="),
    ("Walmart", "https://www.walmart.com/search?q="),
    ("Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
    ("Wiktionary", "https://en.wiktionary.org/w/index.php?search="),
    ("YouTube Music", "https://music.youtube.com/search?q="),
];

/// What to look for and the site to look on: "desk lamps on amazon". Only the end
/// says where. "Articles on medium" and "the photos on my phone" stay whole.
fn on_a_site(text: &str) -> Option<(&str, &'static str)> {
    let words: Vec<&str> = text.split(' ').collect();
    let at = words.iter().rposition(|word| ["on", "in", "using"].iter().any(|way| word.eq_ignore_ascii_case(way)))?;
    let named = match words.get(at + 1)? {
        the if the.eq_ignore_ascii_case("the") => &words[at + 2..],
        _ => &words[at + 1..],
    };
    let name = squash(&named.concat());
    if at == 0 || name.is_empty() || words[0] == "to" {
        return None;
    }
    let by_name = SEARCHES.iter().map(|(label, _)| *label).find(|label| squash(label) == name);
    // "Keep", "x" and "medium" are words as well.
    let is_a_word = || name.len() < 4 || is_plain(&name) || ["medium", "threads", "prime", "slides", "dictionary"].contains(&name.as_str());
    let takes_one = |label: &str| SEARCHES.iter().any(|(other, _)| *other == label);
    let label = by_name.or_else(|| site(named).map(|(label, _)| label).filter(|label| takes_one(label) || !is_a_word()))?;
    let end = words[..at].iter().map(|word| word.len() + 1).sum::<usize>() - 1;
    Some((&text[..end], label))
}

/// A search of the web. What the text wants to have searched may be a page or an
/// app, and what it asks about may be this computer. Google knows neither.
fn search_for(text: &str) -> Work {
    const PLACES: &[&str] = &["google", "the web", "the internet", "the net", "internet"];
    let text = without_place(text, PLACES);
    // "Google for me the opening hours" is not about me.
    let asked = text
        .strip_prefix("me ")
        .filter(|rest| ["the", "a", "an", "some"].contains(&rest.split(' ').next().unwrap_or("")));
    let text = asked.unwrap_or(text);
    // "How to tie a tie in youtube". Only the end of the request says where.
    let video = without_place(text, &["youtube", "yt"]);
    if video != text {
        let work = look_up(VIDEOS, video);
        let says = work.says.as_ref().map(|says| format!("{says} on YouTube"));
        return Work { says, ..work };
    }
    if let Some((what, site)) = on_a_site(text) {
        let start = SEARCHES.iter().find(|(label, _)| *label == site).map(|(_, start)| *start);
        let work = look_up(start.unwrap_or(WEB), if start.is_some() { what } else { text });
        let says = Some(format!("{} on {site}", shown(what)));
        // The other sites are for the user to search.
        let about = start
            .is_none()
            .then(|| format!("This searches the web with Google. Makase cannot search on {site} itself."));
        return Work { says, about, ..work };
    }
    let small = text.to_lowercase();
    let words: Vec<&str> = small.split(' ').collect();
    // "Search this page for price" and "search the word price in this document".
    const PAPER: &[&str] = &[
        "page",
        "document",
        "doc",
        "pdf",
        "file",
        "files",
        "folder",
        "chat",
        "conversation",
        "email",
        "emails",
        "mail",
        "inbox",
        "note",
        "notes",
        "article",
        "website",
        "site",
        "tab",
        "log",
        "terminal",
        "code",
        "project",
        "repo",
        "spreadsheet",
        "messages",
    ];
    let is_paper = |pair: &[&str]| ["this", "my"].contains(&pair[0]) && PAPER.contains(&pair[1]);
    let front = usize::from(["in", "on", "inside", "through"].contains(&words[0]));
    let starts = words.get(front..front + 2).is_some_and(is_paper) && words.get(front + 2).is_none_or(|next| ["for", "to"].contains(next));
    let ends = words.len() > 3 && ["in", "on", "inside"].contains(&words[words.len() - 3]) && is_paper(&words[words.len() - 2..]);
    if starts || ends || is_a_file(&words) {
        return Work::nothing("Makase can search the web. It cannot search a page, a file or an app.").says(shown(text));
    }
    // "Look at the map to see where the hospital is" says what for, and not what.
    if matches!(words[..], ["to", "see" | "check" | "find" | "look" | "show" | "know", ..]) {
        return Work::nothing("Makase can search the web. To do that, type: search the web for, and then what to look for.").says(shown(text));
    }
    if is_no_search(&words) {
        return Work::nothing("Makase can search the web. It cannot find things on this desktop or around the house.").says(shown(text));
    }
    let work = look_up(WEB, text);
    // "Find out which process is using port 3000". The web cannot tell.
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    let is_here =
        has(&["process", "processes", "port", "pid"]) && has(&["using", "uses", "running", "runs", "listening", "open", "on", "has"]) && has(&["which", "what", "what's", "whats"])
            || words.windows(2).any(|pair| {
                ["this", "my"].contains(&pair[0]) && ["computer", "laptop", "pc", "machine", "disk", "battery", "wifi", "ip", "network", "screen", "cpu", "ram"].contains(&pair[1])
            });
    if !is_here || !matches!(work.job, Job::Start { .. }) {
        return work;
    }
    Work {
        at_most: Some(Enter::Twice),
        about: Some("This only searches the web. It looks up nothing on this computer.".into()),
        ..work
    }
}

/// What a card does to the window once the app has opened.
const THEN: &[(&str, &str)] = &[("open.full", "window.full"), ("open.max", "window.max"), ("open.float", "window.float")];

/// A place in Omarchy's menu, if this Omarchy has it.
fn summon(id: &str, paths: &Paths) -> Work {
    let menu = menu::entries(paths);
    if !menu.is_empty() && !menu.iter().any(|(other, _)| other == id) {
        return Work::nothing("This Omarchy has no such menu.");
    }
    Work::new(Job::Menu(words(&["omarchy", "menu", "summon", id])))
}

/// The app with this file, or the answer that it is not installed.
fn app(id: &str, paths: &Paths) -> Result<Entry, Box<Work>> {
    find(id, paths).filter(|entry| !entry.hidden).or_else(|| terminal_app(id)).ok_or_else(|| {
        let name = name_of(id);
        Box::new(Work::nothing(format!("{name} is not installed.")).says(name))
    })
}

fn open_app(id: &str, paths: &Paths) -> Work {
    let entry = match app(id, paths) {
        Ok(entry) => entry,
        Err(answer) => return *answer,
    };
    // Any program of the user's can write to that folder.
    let careful = entry.app.own && entry.runs_a_shell();
    let name = entry.app.name.clone();
    let job = Job::Start {
        line: entry.line(),
        reads: careful.then(|| entry.app.exec.clone()),
        new: New::App(entry),
        then: None,
    };
    Work {
        at_most: careful.then_some(Enter::Read),
        ..Work::new(job).says(name)
    }
}

/// Leaves out the windows of other apps with the same class. `None` when it may
/// have one and nothing tells which. `line` reads the command line of a process.
fn of_this_app(entry: &Entry, windows: Vec<Window>, line: impl Fn(u32) -> Vec<String>) -> Option<Vec<Window>> {
    let mut ours = Vec::new();
    let mut is_unclear = false;
    for window in windows {
        let is_ours = match is_shared(&window) {
            true => entry.has_shared(&window, &line(window.id.pid)),
            false => Some(true),
        };
        match is_ours {
            Some(true) => ours.push(window),
            Some(false) => {}
            None => is_unclear = true,
        }
    }
    (!ours.is_empty() || !is_unclear).then_some(ours)
}

/// What is about to close, so that nobody loses a window they forgot about.
fn several(windows: &[Window]) -> String {
    const MOST: usize = 4;
    let place = |window: &Window| {
        if window.is_minimized() {
            "minimized".to_string()
        } else {
            format!("workspace {}", window.workspace_name)
        }
    };
    let mut lines = vec![format!("{} windows:", windows.len())];
    lines.extend(windows.iter().take(MOST).map(|window| format!("{} ({})", window.shown(), place(window))));
    if windows.len() > MOST {
        lines.push(format!("and {} more", windows.len() - MOST));
    }
    lines.join("\n")
}

/// For going to an app and for closing it.
fn windows_of(deed: &Deed, id: &str, sys: &dyn System, paths: &Paths) -> Result<Work, String> {
    let entry = match app(id, paths) {
        Ok(entry) => entry,
        Err(answer) => return Ok(*answer),
    };
    let (name, classes) = (entry.app.name.clone(), entry.classes(sys, paths));
    let mut windows = hypr::windows(sys)?;
    windows.retain(|window| has_class(&classes, window));
    let Some(windows) = of_this_app(&entry, windows, command_line) else {
        return Ok(Work::nothing(format!("Makase cannot tell which window is the one of {name}.")).says(name));
    };
    let job = if let Some(chosen) = deed.on {
        // The user read a plan about this one.
        Job::Go(windows.into_iter().find(|window| window.id == *chosen).ok_or(GONE)?)
    } else if windows.is_empty() {
        Job::Nothing(format!("{name} is not open."))
    } else if deed.card.id == "close.app" {
        Job::Close(windows)
    } else if hypr::active(sys)?.is_some_and(|active| windows.iter().any(|window| window.id == active.id)) {
        Job::Nothing(format!("{name} is the app you are in."))
    } else {
        Job::Go(windows[0].clone())
    };
    let about = match &job {
        Job::Go(window) => Some(window.shown()),
        Job::Close(windows) => Some(match windows.as_slice() {
            [one] => one.shown(),
            more => several(more),
        }),
        _ => None,
    };
    Ok(Work {
        about,
        ..Work::new(job).says(name)
    })
}

/// A line of Lua about one window. `more` comes from here and never from a plan.
fn lua(what: &str, more: &str, window: &WindowId) -> Result<String, String> {
    Ok(format!("hl.dsp.{what}({{{more}window=\"{}\"}})", hypr::at(window)?))
}

pub fn plan(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Planned, String> {
    let work = work(deed, sys, paths)?;
    let mut planned = Planned {
        // Only the first value has a name of its own.
        says: (0..)
            .zip(deed.with)
            .map(|(at, id)| work.says.clone().filter(|_| at == 0).unwrap_or_else(|| shown(id)))
            .collect(),
        about: work.about,
        at_most: work.at_most,
        effect: work.effect,
        ..Planned::default()
    };
    match work.job {
        Job::Nothing(why) => planned.already = Some(why),
        Job::Menu(line) | Job::Set(line) => planned.detail = line.join(" "),
        Job::Start { line, reads, .. } => planned.detail = reads.unwrap_or_else(|| line.join(" ")).chars().filter(is_seen).collect(),
        Job::Go(window) => {
            planned.detail = lua("focus", "", &window.id)?;
            planned.on = Some(window.id);
        }
        // All of them, so that the plan reads otherwise when there are others.
        Job::Close(windows) => {
            let lines: Result<Vec<String>, String> = windows.iter().map(|window| lua("window.close", "", &window.id)).collect();
            planned.detail = lines?.join("\n");
        }
    }
    Ok(planned)
}

/// What opened, for the words of undo. The journal does not get what somebody
/// searched for, nor an address, from here.
fn opening(deed: &Deed, says: &str) -> String {
    match deed.card.id {
        "open.search" | "open.videos" => "Opening a search".into(),
        "open.address" => "Opening an address".into(),
        "open.activity" => "Opening the list of what is running".into(),
        "open.versions" => "Opening the list of versions".into(),
        "open.config" => format!("Opening {says}"),
        "open.full" | "open.max" | "open.float" => format!("Opening {says}"),
        _ => {
            let values: Vec<cards::Value> = deed.with.iter().map(|id| value(id, says)).collect();
            cards::fill(deed.card.title, deed.card, &values).replacen("Open", "Opening", 1)
        }
    }
}

/// `what` of the way back from going to another window.
const FOCUS: &str = "focus";

pub fn way_back(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Back, String> {
    let work = work(deed, sys, paths)?;
    if deed.card.id.starts_with("default.") && !matches!(work.job, Job::Nothing(_)) {
        return Ok(more::default_back(deed.card.id, sys));
    }
    Ok(match work.job {
        Job::Nothing(_) | Job::Close(_) | Job::Menu(_) | Job::Set(_) => Back::None,
        Job::Start { .. } => Back::Nothing {
            says: format!("{} cannot be undone. Close it with SUPER + W.", opening(deed, &work.says.unwrap_or_default())),
        },
        Job::Go(window) => way_back_from(&window, sys)?,
    })
}

/// The way back from a window that the user is about to go to.
pub fn way_back_from(window: &Window, sys: &dyn System) -> Result<Back, String> {
    Ok(Back::Deed {
        owner: cards::Owner::Apps.name().into(),
        what: FOCUS.into(),
        on: hypr::active(sys)?.map(|window| window.id),
        was: json!({ "workspace": hypr::workspace(sys)?, "minimized": window.is_minimized().then_some(&window.id) }),
    })
}

/// What an app on this computer is called. Or its name and that it is not here.
pub fn name_here(id: &str, paths: &Paths) -> Result<String, (String, String)> {
    let missing = || (name_of(id), format!("{} is not installed.", name_of(id)));
    app(id, paths).map(|entry| entry.app.name).map_err(|_| missing())
}

/// The window of an app that was used last, or why there is none.
pub fn window_of(id: &str, sys: &dyn System, paths: &Paths) -> Result<Result<Window, String>, String> {
    let Ok(entry) = app(id, paths) else {
        return Ok(Err(format!("{} is not installed.", name_of(id))));
    };
    let classes = entry.classes(sys, paths);
    let mut windows = hypr::windows(sys)?;
    windows.retain(|window| has_class(&classes, window));
    let name = &entry.app.name;
    Ok(match of_this_app(&entry, windows, command_line) {
        None => Err(format!("Makase cannot tell which window is the one of {name}.")),
        Some(windows) => windows.into_iter().next().ok_or(format!("{name} is not open.")),
    })
}

pub fn run(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    let work = work(deed, sys, paths)?;
    match work.job {
        Job::Nothing(why) => return Err(why),
        Job::Menu(line) => {
            launch(&line, sys)?;
            return Ok(Done::default());
        }
        Job::Start { line, new, then, .. } => start(&line, &new, then, sys, paths)?,
        Job::Set(line) => return more::set(&line, sys).map(|()| Done::default()),
        Job::Go(window) => go(&window, sys)?,
        Job::Close(windows) => return close(&windows, &work.says.unwrap_or_default(), sys).map(|()| Done::default()),
    }
    Ok(Done { opened: true, ..Done::default() })
}

fn start(line: &[String], new: &New, then: Option<&str>, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    // The windows are listed before there is a new one. An app opens all the
    // same when Hyprland does not say, or when nobody can wait for it.
    if let Ok(windows) = hypr::windows(sys) {
        let awaited = Awaited {
            then: then.map(String::from),
            ..awaited(new, &windows, sys, paths)
        };
        let _ = give_keyboard(&awaited, sys);
    }
    launch(line, sys)
}

fn launch(line: &[String], sys: &dyn System) -> Result<(), String> {
    let (program, args) = line.split_first().ok_or("there is nothing to start")?;
    let failed = |why: &str| match why.trim().lines().next() {
        Some(why) => Err(format!("`{program}` did not start: {}", shown(why))),
        None => Err(format!("`{program}` did not start")),
    };
    match sys.launch(program, args) {
        Ok(out) if out.ok => Ok(()),
        Ok(out) => failed(&out.stderr),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Err(format!("`{program}` is not on this computer")),
        Err(why) => failed(&why.to_string()),
    }
}

/// What `focus-new` waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Awaited {
    /// Empty for any window.
    classes: Vec<String>,
    /// The addresses of windows that are not new.
    before: Vec<String>,
    /// The window to take when no new one comes. Some apps only ever have one.
    instead: Option<String>,
    /// The card of `window.rs` for the window once it has the keyboard.
    then: Option<String>,
}

fn awaited(new: &New, windows: &[Window], sys: &dyn System, paths: &Paths) -> Awaited {
    let (classes, is_kept) = match new {
        New::Any => (Vec::new(), false),
        New::App(entry) => (entry.opens_in(sys, paths), false),
        New::Browser { tab } => (browser(sys, paths), *tab),
        New::Music => (words(MUSIC), true),
    };
    // The one used last comes first. A browser opens an address in that one.
    let open = windows.iter().find(|window| has_class(&classes, window));
    match open {
        Some(window) if is_kept => showing(window, windows),
        _ => Awaited {
            before: windows.iter().map(|window| window.id.address.clone()).collect(),
            // Somebody who wants a private window must not type in another one.
            instead: open
                .filter(|window| matches!(new, New::App(_)) && !is_shared(window))
                .map(|window| window.id.address.clone()),
            classes,
            then: None,
        },
    }
}

/// For a window that is there. It counts as new, and the others do not.
fn showing(window: &Window, windows: &[Window]) -> Awaited {
    let others = windows.iter().map(|other| other.id.address.clone()).filter(|address| *address != window.id.address);
    Awaited {
        classes: vec![window.id.class.clone()],
        before: others.collect(),
        instead: None,
        then: None,
    }
}

fn give_keyboard(awaited: &Awaited, sys: &dyn System) -> Result<(), String> {
    let classes: Vec<String> = awaited
        .classes
        .iter()
        .filter(|class| !class.contains(',') && !class.contains(char::is_control))
        .cloned()
        .collect();
    let mut args = words(&["focus-new", &classes.join(","), &awaited.before.join(",")]);
    if awaited.instead.is_some() || awaited.then.is_some() {
        args.push(awaited.instead.clone().unwrap_or_default());
    }
    args.extend(awaited.then.clone());
    sys.detach(&this_program(), &args).map_err(|why| format!("could not start `makase focus-new`: {why}"))
}

/// For a window that is there, as in `go`.
pub fn give_keyboard_to(window: &Window, sys: &dyn System) -> Result<(), String> {
    give_keyboard(&showing(window, &hypr::windows(sys)?), sys)
}

pub fn this_program() -> String {
    let path = if cfg!(test) { None } else { std::env::current_exe().ok() };
    path.and_then(|path| path.into_os_string().into_string().ok()).unwrap_or_else(|| "makase".into())
}

/// How often `focus-new` looks.
const LOOK: Duration = Duration::from_millis(20);
/// A window is the real one when it has kept the keyboard for this long.
const SETTLED: Duration = Duration::from_millis(300);
/// A new window of another class is taken after this. Not every desktop file
/// says which class its windows have.
const STRANGE: Duration = Duration::from_millis(500);
/// No new window comes any more.
const INSTEAD: Duration = Duration::from_secs(2);
const END: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// The window has the keyboard.
    There,
    /// The user went to another window, and stays there.
    Moved,
    Late,
}

/// `makase focus-new <class> <addresses there before, with commas>`. Gives the
/// keyboard to a window that is about to open, once the box is gone. The class
/// may be several with commas, or empty for any. A third word is the address of
/// the window to take when no new one comes. A fourth is what to do with the
/// window then, such as `window.full`.
pub fn focus_new(args: &[String], sys: &dyn System) -> Result<(), String> {
    let [classes, before, instead @ ..] = args else {
        return Err("`focus-new` takes a class and the addresses of the windows that are there".into());
    };
    let list = |text: &str| text.split(',').filter(|part| !part.is_empty()).map(String::from).collect();
    let awaited = Awaited {
        classes: list(classes),
        before: list(before),
        instead: instead.first().filter(|address| !address.is_empty()).cloned(),
        then: instead.get(1).filter(|then| THEN.iter().any(|(_, card)| card == then)).cloned(),
    };
    let begin = Instant::now();
    let ended = follow(&awaited, &|| begin.elapsed(), &|| std::thread::sleep(LOOK), sys)?;
    match &awaited.then {
        Some(card) if ended == Ended::There => finish(&awaited, card, sys),
        _ => Ok(()),
    }
}

/// Changes the window that was waited for. Another one that has the keyboard by
/// now stays as it is.
fn finish(awaited: &Awaited, card: &str, sys: &dyn System) -> Result<(), String> {
    let Some(window) = hypr::active(sys)? else { return Ok(()) };
    let is_new = !awaited.before.contains(&window.id.address) || awaited.instead.as_ref() == Some(&window.id.address);
    if !is_new {
        return Ok(());
    }
    window::run(&Deed::of(card, &[], Some(&window.id))?, sys, &Paths::from_env()?).map(|_| ())
}

/// `time` is how long it has been at it, and `rest` waits for the next look.
fn follow(awaited: &Awaited, time: &dyn Fn() -> Duration, rest: &dyn Fn(), sys: &dyn System) -> Result<Ended, String> {
    // Where the user was, and the window that had the keyboard a moment ago.
    let mut start = hypr::active(sys)?.map(|window| window.id.address);
    let mut last = start.clone();
    // The new windows, and when each was first there.
    let mut new: Vec<(String, Duration)> = Vec::new();
    // The one with the keyboard, and since when.
    let mut there: Option<(String, Duration)> = None;
    let is_ours = |window: &Window| awaited.classes.is_empty() || has_class(&awaited.classes, window);
    while time() < END {
        let at = time();
        // In this order, a window that closed in between is not in the list.
        let active = hypr::active(sys)?;
        let windows = hypr::windows(sys)?;
        let get = |address: &str| windows.iter().find(|window| window.id.address == address);
        // A splash goes again.
        new.retain(|(address, _)| get(address).is_some());
        for window in &windows {
            let address = &window.id.address;
            if !awaited.before.contains(address) && !new.iter().any(|(known, _)| known == address) {
                new.push((address.clone(), at));
            }
        }
        let old = awaited.instead.as_deref().filter(|_| new.is_empty() && at >= INSTEAD).and_then(get);
        let first = |is: &dyn Fn(&Window, Duration) -> bool| new.iter().find_map(|(address, since)| get(address).filter(|window| is(window, *since)));
        let pick = first(&|window, _| is_ours(window) && !window.title.is_empty())
            .or_else(|| first(&|window, _| is_ours(window)))
            .or_else(|| first(&|window, since| !window.title.is_empty() && at - since >= STRANGE))
            .or(old);

        let now = active.as_ref().map(|window| window.id.address.as_str());
        let is_new = now.is_some_and(|now| new.iter().any(|(address, _)| address == now));
        // When a window closes, Hyprland picks the next one. Only who leaves one
        // that is still there has moved.
        let has_left = now != last.as_deref() && last.as_deref().is_none_or(|last| get(last).is_some());
        let is_back = now.is_some() && (now == start.as_deref() || now == old.map(|old| old.id.address.as_str()));
        if has_left && !is_new && !is_back {
            return Ok(Ended::Moved);
        }
        if !has_left && !is_new {
            start = now.map(String::from);
        }
        last = now.map(String::from);
        // Another new window with the keyboard is one the user opened, unless
        // ours is there as well.
        let is_it = active.as_ref().is_some_and(|window| match pick {
            Some(pick) => pick.id.address == window.id.address,
            None => is_new,
        });
        let has_title = active.as_ref().is_some_and(|window| !window.title.is_empty());
        match (now.filter(|_| is_it && has_title), &there) {
            (Some(now), Some((address, since))) if address == now => {
                if at - *since >= SETTLED {
                    return Ok(Ended::There);
                }
            }
            (Some(now), _) => there = Some((now.into(), at)),
            (None, _) => there = None,
        }
        if let Some(pick) = pick.filter(|_| !is_it) {
            // While the box has the keyboard this is `ok` and does nothing.
            let _ = hypr::tell(&lua("focus", "", &pick.id)?, sys);
        }
        rest();
    }
    Ok(Ended::Late)
}

/// Goes to a window that is there.
pub fn go(window: &Window, sys: &dyn System) -> Result<(), String> {
    if window.is_minimized() {
        // Going to it where it is would lay the hidden workspace over the screen.
        let to = window.came_from().map_or_else(|| hypr::workspace(sys), Ok)?;
        move_to(&window.id, &to.to_string(), true, sys)?;
    }
    give_keyboard_to(window, sys)
}

/// Moves a window to a workspace and sees that it got there.
fn move_to(window: &WindowId, workspace: &str, follow: bool, sys: &dyn System) -> Result<(), String> {
    hypr::tell(&lua("window.move", &format!("workspace=\"{workspace}\",follow={follow},"), window)?, sys)?;
    let is_there = |now: &Option<Window>| now.as_ref().is_some_and(|now| now.workspace_name == workspace || now.workspace.to_string() == workspace);
    match hypr::wait(|| hypr::again(window, sys), is_there)? {
        true => Ok(()),
        false => Err("The window did not move.".into()),
    }
}

/// Asks each window to close and waits up to 2 s for them to go.
fn close(windows: &[Window], name: &str, sys: &dyn System) -> Result<(), String> {
    for window in windows {
        hypr::tell(&lua("window.close", "", &window.id)?, sys)?;
    }
    let left = || Ok(hypr::windows(sys)?.iter().filter(|now| windows.iter().any(|window| window.id == now.id)).count());
    for _ in 0..4 {
        if hypr::wait(left, |left| *left == 0)? {
            return Ok(());
        }
    }
    Err(format!("{name} is still open. It may be asking you something."))
}

/// What `back` can take back.
pub fn knows(what: &str) -> bool {
    matches!(what, FOCUS | more::DEFAULT)
}

pub fn back(what: &str, on: Option<&WindowId>, was: &Value, sys: &dyn System, _paths: &Paths) -> Result<(), String> {
    if what == more::DEFAULT {
        return more::set_back(was, sys);
    }
    if what != FOCUS {
        return Err("that is not something Makase can take back".into());
    }
    let workspace = was["workspace"].as_i64().ok_or("the journal does not say where you were")?;
    let mut is_back = false;
    if let Ok(window) = serde_json::from_value::<WindowId>(was["minimized"].clone()) {
        if hypr::again(&window, sys)?.is_some() {
            move_to(&window, MINIMIZED, false, sys)?;
            is_back = true;
        }
    }
    // This works with the box open. Going to a window does not.
    if hypr::workspace(sys)? != workspace {
        hypr::tell(&format!("hl.dsp.focus({{workspace=\"{workspace}\"}})"), sys)?;
        if !hypr::wait(|| hypr::workspace(sys), |now| *now == workspace)? {
            return Err("The workspace did not change.".into());
        }
        is_back = true;
    }
    let Some(window) = on else { return Ok(()) };
    match hypr::again(window, sys)? {
        Some(window) => give_keyboard_to(&window, sys),
        // The window they came from closed. What could go back did.
        None if is_back => Ok(()),
        None => Err(GONE.into()),
    }
}

pub fn tell(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Told, String> {
    if let ("ask.version", [id]) = (deed.card.id, deed.with) {
        return more::version(id, sys, paths).map(|text| Told { text, secret: false });
    }
    if let ("ask.installed", [id]) = (deed.card.id, deed.with) {
        return Ok(Told {
            text: more::installed(id, paths),
            secret: false,
        });
    }
    Err(format!("`{}` is no question", deed.card.id))
}

/// Rows for a card that came to an answer and no plan: to open the app that is
/// not open, or the menu that installs it.
pub fn instead(reading: &Reading, here: &Here) -> Vec<Row> {
    let (Some(card), Some(app)) = (reading.card, reading.values.first()) else {
        return Vec::new();
    };
    let id = if card.id.starts_with("app.") { "focus.app" } else { card.id };
    match (id, here.apps.get(&app.id)) {
        ("focus.app", Some(_)) => {
            let open = cards::find("open.app").map(|open| cards::act(open, vec![app.clone()], Evidence::Likely, here));
            open.and_then(Result::ok).iter().map(Row::of).collect()
        }
        // What could not be looked for may be in a folder.
        ("open.search", _) => {
            let files = cards::find("open.files").map(|files| cards::act(files, Vec::new(), Evidence::Likely, here));
            files.and_then(Result::ok).iter().map(Row::of).collect()
        }
        ("focus.app" | "open.app" | "open.full" | "open.max" | "open.float", None) => installs(app, here.paths).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// The place in the menu that installs an app. The row opens the menu around
/// it, so nothing is installed by that.
fn installs(app: &cards::Value, paths: &Paths) -> Option<Row> {
    let (id, name) = install_entry(&app.says, &app.id, paths)?;
    let (around, _) = id.rsplit_once('.')?;
    Some(Row {
        open: Some(format!("menu:{around}")),
        ..Row::new(Place::Menu, name)
    })
}

/// All that an app is called, without spaces and capitals.
fn all_names(says: &str, app: &str) -> Vec<String> {
    let called = nicknames().filter(|(_, id, _)| *id == app).map(|(name, ..)| squash(name));
    [squash(says), squash(stem(app))].into_iter().chain(called).collect()
}

/// The entry of the menu that installs an app, and where it is, such as
/// `Install > Browser > Zen`.
fn install_entry(says: &str, app: &str, paths: &Paths) -> Option<(String, String)> {
    let names = all_names(says, app);
    let menu = menu::entries(paths);
    let get = |id: &str| menu.iter().find(|(other, _)| other == id).map(|(_, entry)| entry);
    let (id, _) = menu.iter().find(|(id, entry)| {
        let last = id.rsplit('.').next().unwrap_or(id);
        // What is for the command line has the name of the app too.
        entry.runs && id.starts_with("install.") && !id.contains(".cli.") && [squash(&entry.label), squash(last)].iter().any(|name| names.contains(name))
    })?;
    let (around, _) = id.rsplit_once('.')?;
    get(around).filter(|entry| !entry.runs)?;
    let parts: Vec<&str> = id.split('.').collect();
    let labels: Option<Vec<&str>> = (1..=parts.len()).map(|n| get(&parts[..n].join(".")).map(|entry| entry.label.as_str())).collect();
    Some((id.clone(), labels?.join(" > ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;
    use crate::cards::Read;
    use crate::menu::tests::{MENU_4_5, MENU_4_6};
    use crate::phrase;
    use crate::reader;
    use crate::system::fake::{temp_paths, FakeSystem};
    use crate::system::{Output, RealSystem};
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeSet;

    fn write(paths: &Paths, dir: usize, id: &str, lines: &str) {
        let file = paths.app_dirs[dir].join(id);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, format!("[Desktop Entry]\nType=Application\n{lines}\n")).unwrap();
    }

    /// A desktop with these files. The ones of the user are in the first folder.
    fn with_apps(own: &[(&str, &str)], shared: &[(&str, &str)]) -> Kit {
        let mut kit = Kit::new();
        kit.paths.app_dirs.push(kit.paths.home.join("shared"));
        for (dir, files) in [own, shared].into_iter().enumerate() {
            for (id, lines) in files {
                write(&kit.paths, dir, id, lines);
            }
        }
        kit.apps = Shelf::read(&kit.paths);
        kit
    }

    const FIREFOX: (&str, &str) = ("firefox.desktop", "Name=Firefox\nExec=/usr/lib/firefox/firefox %u\nStartupWMClass=firefox");
    const FILES: (&str, &str) = ("org.gnome.Nautilus.desktop", "Name=Files\nExec=nautilus --new-window %U");
    const YOUTUBE: (&str, &str) = ("YouTube.desktop", "Name=YouTube\nExec=omarchy-launch-webapp https://youtube.com/");

    fn ids(apps: &[&App]) -> Vec<String> {
        apps.iter().map(|app| app.id.clone()).collect()
    }

    impl Kit {
        fn plan(&self, card: &str, with: &[&str]) -> Result<Planned, String> {
            let with = words(with);
            plan(&Deed::of(card, &with, None)?, &self.sys, &self.paths)
        }

        fn run(&self, card: &str, with: &[&str]) -> Result<Done, String> {
            let with = words(with);
            run(&Deed::of(card, &with, None)?, &self.sys, &self.paths)
        }

        fn way_back(&self, card: &str, with: &[&str]) -> Back {
            let with = words(with);
            way_back(&Deed::of(card, &with, None).unwrap(), &self.sys, &self.paths).unwrap()
        }

        /// The card and the values a request comes to.
        fn read(&self, request: &str) -> (String, Vec<String>) {
            match reader::read(request, &self.here()) {
                Read::One(reading) => (reading.card.unwrap().id.into(), reading.values.into_iter().map(|value| value.id).collect()),
                other => (format!("{other:?}"), Vec::new()),
            }
        }

        /// What Hyprland says about its windows. The first is the active one.
        fn windows(&self, all: &[&str]) {
            self.sys.reply("hypr j/clients", &format!("[{}]", all.join(",")));
            self.sys.reply("hypr j/activewindow", all.first().unwrap_or(&"{}"));
            self.sys.reply("hypr j/activeworkspace", r#"{"id":1,"name":"1"}"#);
        }
    }

    fn on(workspace: &str, address: &str, class: &str, title: &str) -> String {
        let id = if workspace.starts_with("special") { "-97" } else { workspace };
        format!(r#"{{"address":"{address}","pid":7,"class":"{class}","title":"{title}","workspace":{{"id":{id},"name":"{workspace}"}},"tags":["omarchy-minimized-from-2*"]}}"#)
    }

    fn a_window(address: &str, class: &str, title: &str) -> String {
        on("1", address, class, title)
    }

    #[test]
    fn a_desktop_file_is_read() {
        let text = "# a note\n[Desktop Entry]\nName=My \\sApp\nName[de]=Meine\nExec=\"/opt/my app/run\" --x \"a \\\\\"b\" 100%% %U\nType=Application\nTerminal=true\n\
            [Desktop Action new]\nName=Other\nExec=other\n";
        let entry = entry("my.desktop", text, true).unwrap();
        assert_eq!((entry.app.name.as_str(), entry.terminal, entry.hidden, entry.app.own), ("My  App", true, false, true));
        assert_eq!(entry.words, ["/opt/my app/run", "--x", "a \"b", "100%"]);
        for bad in [
            "Name=A\nExec=a\n",
            "[Desktop Entry]\nName=A\n",
            "[Desktop Entry]\nExec=a\n",
            "[Desktop Entry]\nName=A\nExec=a\nType=Link\n",
        ] {
            assert_eq!(super::entry("a.desktop", bad, false), None, "{bad}");
        }
        // What a file says about itself may be anything.
        let odd = super::entry("a.desktop", &format!("[Desktop Entry]\nName=A\u{202e}{}\nExec=a\n", "b".repeat(200)), false).unwrap();
        assert_eq!(odd.app.name.chars().count(), 80);
        assert!(!odd.app.name.contains('\u{202e}'));
    }

    #[test]
    fn a_web_app_is_known_by_its_address() {
        for (exec, link) in [
            ("omarchy-launch-webapp https://youtube.com/", Some("https://youtube.com/")),
            ("omarchy-launch-or-focus-webapp HEY https://app.hey.com", Some("https://app.hey.com")),
            ("chromium --app=https://x.com/ --class=x", Some("https://x.com/")),
            ("firefox https://example.com", None),
            ("omarchy-launch-webapp", None),
        ] {
            assert_eq!(web(&command(exec)).as_deref(), link, "{exec}");
        }
    }

    #[test]
    fn a_hidden_app_is_not_there() {
        let plain = "Name=Plain\nExec=plain";
        let kit = with_apps(
            &[("gone.desktop", "Name=Gone\nExec=gone\nHidden=true"), FIREFOX],
            &[
                ("gone.desktop", "Name=Gone\nExec=gone"),
                ("quiet.desktop", "Name=Quiet\nExec=quiet\nNoDisplay=true"),
                ("other.desktop", "Name=Other\nExec=other\nOnlyShowIn=KDE;"),
                ("listed.desktop", "Name=Listed\nExec=listed"),
                ("bare.desktop", "Name=Bare\nExec=bare"),
                ("plain.desktop", plain),
            ],
        );
        assert!(!kit.apps.named(&["listed"]).is_empty());
        std::fs::write(hides_file(&kit.paths), "listed.desktop\nbare\n").unwrap();
        let shelf = Shelf::read(&kit.paths);
        assert_eq!(
            shelf.all().iter().map(|app| app.name.as_str()).collect::<BTreeSet<_>>(),
            BTreeSet::from(["Firefox", "Plain"])
        );
        for name in ["gone", "quiet", "other", "listed", "bare"] {
            assert!(shelf.named(&[name]).is_empty(), "{name}");
        }
        // A saved plan does not get round it either.
        let planned = kit.plan("open.app", &["gone.desktop"]).unwrap();
        assert_eq!(planned.already.as_deref(), Some("gone is not installed."));
    }

    #[test]
    fn the_file_of_the_user_counts_first() {
        let kit = with_apps(
            &[("firefox.desktop", "Name=My Fox\nExec=firefox")],
            &[FIREFOX, ("wine/Programs/Note Pad.desktop", "Name=Note Pad\nExec=wine x")],
        );
        let all: Vec<(&str, &str, bool)> = kit.apps.all().iter().map(|app| (app.id.as_str(), app.name.as_str(), app.own)).collect();
        assert_eq!(all, [("firefox.desktop", "My Fox", true), ("wine-Programs-Note Pad.desktop", "Note Pad", false)]);
        // `uwsm-app` takes no name with a space.
        let planned = kit.plan("open.app", &["wine-Programs-Note Pad.desktop"]).unwrap();
        assert_eq!(planned.detail, "uwsm-app -- gtk-launch -- wine-Programs-Note Pad.desktop");
        // Nor a line with a quote like this one.
        let kit = with_apps(&[], &[("dust.desktop", "Name=Dust\nExec=xdg-terminal-exec -e bash -c 'dust; read'"), FIREFOX]);
        assert_eq!(kit.plan("open.app", &["dust.desktop"]).unwrap().detail, "uwsm-app -- gtk-launch -- dust.desktop");
        assert_eq!(kit.plan("open.app", &[FIREFOX.0]).unwrap().detail, "uwsm-app -- firefox.desktop");
    }

    #[test]
    fn a_change_to_the_files_is_seen() {
        let kit = with_apps(&[FIREFOX], &[("deep/one.desktop", "Name=One\nExec=one")]);
        assert!(!kit.apps.is_old());
        // The time of a folder can be too coarse to see a quick change.
        std::thread::sleep(Duration::from_millis(20));
        write(&kit.paths, 1, "deep/two.desktop", "Name=Two\nExec=two");
        assert!(kit.apps.is_old());
        let again = Shelf::read(&kit.paths);
        assert!(!again.is_old());
        assert_eq!(again.all().len(), 3);
        std::fs::write(hides_file(&kit.paths), "firefox\n").unwrap();
        assert!(again.is_old());
        assert!(!Shelf::empty().is_old());
    }

    #[test]
    fn an_app_goes_by_several_names() {
        let kit = with_apps(
            &[],
            &[
                FIREFOX,
                FILES,
                ("code.desktop", "Name=Visual Studio Code\nExec=code"),
                ("zen.desktop", "Name=Zen Browser\nExec=zen-browser"),
                ("google-chrome.desktop", "Name=Google Chrome\nExec=google-chrome-stable"),
            ],
        );
        for (name, id) in [
            ("Firefox", "firefox.desktop"),
            ("the firefox app", "firefox.desktop"),
            ("nautilus", "org.gnome.Nautilus.desktop"),
            ("vs code", "code.desktop"),
            ("vscode", "code.desktop"),
            ("zen", "zen.desktop"),
            ("chrome", "google-chrome.desktop"),
            ("google chrome browser", "google-chrome.desktop"),
            ("mozilla firefox", "firefox.desktop"),
        ] {
            let words: Vec<&str> = name.split(' ').collect();
            assert_eq!(ids(&kit.apps.named(&words)), [id], "{name}");
        }
        for name in ["fire", "browser", "google", "the app", "app", "", "google firefox"] {
            assert!(kit.apps.named(&[name]).is_empty(), "{name}");
        }
    }

    #[test]
    fn the_end_of_a_file_name_may_say_nothing() {
        let telegram = ("org.telegram.desktop.desktop", "Name=Telegram\nExec=Telegram -- %U");
        for kit in [Kit::new(), with_apps(&[], &[telegram, ("com.obsproject.Studio.desktop", "Name=OBS Studio\nExec=obs")])] {
            for name in ["desktop", "my desktop", "studio"] {
                let words: Vec<&str> = name.split(' ').collect();
                assert_eq!((ids(&kit.apps.named(&words)), kit.apps.missing(&words)), (vec![], None), "{name}");
            }
            for (request, app) in [("open telegram", "org.telegram.desktop.desktop"), ("open obs", "com.obsproject.Studio.desktop")] {
                assert_eq!(kit.read(request), ("open.app".into(), words(&[app])), "{request}");
            }
            assert_eq!(kit.read("close desktop").1, Vec::<String>::new());
        }
    }

    #[test]
    fn two_apps_with_one_name_are_asked_about() {
        let kit = with_apps(&[], &[("a.desktop", "Name=Notes\nExec=a"), ("b.desktop", "Name=Notes\nExec=b"), FIREFOX]);
        assert_eq!(ids(&kit.apps.named(&["notes"])), ["a.desktop", "b.desktop"]);
        // One of them is never taken by itself. Whoever reads the request shows both.
        let read = reader::read("open notes", &kit.here());
        assert!(!matches!(read, Read::One(_)), "{read:?}");
    }

    #[test]
    fn a_plain_word_needs_a_verb() {
        let kit = with_apps(&[], &[FIREFOX, FILES]);
        assert!(kit.apps.needs_a_verb("org.gnome.Nautilus.desktop"));
        assert!(!kit.apps.needs_a_verb("firefox.desktop"));
        assert_eq!(kit.read("firefox"), ("open.app".into(), words(&["firefox.desktop"])));
        assert_eq!(kit.read("open files"), ("open.files".into(), vec![]));
        assert_eq!(kit.read("start the files app").0, "open.files");
        // The file manager is what "files" alone can mean.
        assert_eq!(kit.read("files").0, "open.files");
        // So does one that is not installed.
        assert!(Shelf::empty().needs_a_verb("org.gnome.DiskUtility.desktop"));
        assert!(!Shelf::empty().needs_a_verb("spotify.desktop"));
    }

    /// The actions of a request that is a list, or of one thing.
    fn done(kit: &Kit, request: &str) -> Vec<String> {
        let Read::One(reading) = reader::read(request, &kit.here()) else { return Vec::new() };
        let said = |action: &crate::action::Action| match action {
            crate::action::Action::Do { card, with, .. } => [std::slice::from_ref(card), &with[..]].concat().join(" "),
            other => format!("{other:?}"),
        };
        reading.actions.iter().map(said).collect()
    }

    fn with_four() -> Kit {
        let kit = with_apps(
            &[],
            &[
                FIREFOX,
                ("spotify.desktop", "Name=Spotify\nExec=spotify"),
                ("obsidian.desktop", "Name=Obsidian\nExec=obsidian"),
                ("org.gnome.Calculator.desktop", "Name=Calculator\nExec=gnome-calculator"),
            ],
        );
        kit.windows(&[&a_window("0x1", "firefox", "Inbox"), &on("3", "0x2", "spotify", "Song")]);
        kit
    }

    #[test]
    fn several_things_open_from_one_request() {
        let kit = with_four();
        let three = ["open.app firefox.desktop", "open.app spotify.desktop", "open.app obsidian.desktop"];
        for request in [
            "firefox spotify and obsidian please",
            "open firefox spotify obsidian",
            "firefox + spotify + obsidian",
            "I should like Firefox, Spotify and my notes, please.",
            "lets get to work, open firefox, launch spotify and obsidian too",
            "firefox, spotify, obsidian, go",
        ] {
            assert_eq!(done(&kit, request), three, "{request}");
        }
        assert_eq!(done(&kit, "open my browser and my notes"), ["open.browser", "open.app obsidian.desktop"]);
        assert_eq!(done(&kit, "open two terminals"), ["open.terminal", "open.terminal"]);
        assert_eq!(done(&kit, "open two terminals and firefox"), ["open.terminal", "open.terminal", "open.app firefox.desktop"]);
        assert_eq!(done(&kit, "the calculator please"), ["open.app org.gnome.Calculator.desktop"]);
        assert_eq!(done(&kit, "open spotify on another workspace"), ["ws.empty", "open.app spotify.desktop"]);
        assert_eq!(done(&kit, "open a new workspace and start obsidian there"), ["ws.empty", "open.app obsidian.desktop"]);
        // A kind beside a name is a part of it, if the app is one.
        assert_eq!(
            done(&kit, "open spotify firefox terminal"),
            ["open.app spotify.desktop", "open.app firefox.desktop", "open.terminal"]
        );
        assert_eq!(
            done(&kit, "i need the firefox browser and obsidian"),
            ["open.app firefox.desktop", "open.app obsidian.desktop"]
        );
    }

    #[test]
    fn a_list_with_more_in_it_is_left_alone() {
        let kit = with_four();
        for request in [
            "open firefox when spotify stops",
            "default editor obsidian",
            "firefox as my default browser",
            "install firefox and spotify",
            "pin firefox and spotify to the dock",
            "open firefox and delete my files",
            "stop the music at ten, firefox",
            "open firefox and obsidian in an hour",
            "open firefox on both screens",
            "start spotify at login",
            "take a note buy milk",
            "send an email to bob",
            "open the browser on the second monitor",
            "keep the calculator open",
            "i need a browser open firefox",
            "firefox settings",
            "open firefox downloads",
            "firefox and spotify are slow",
            "turn up spotify",
            "spotify up",
            "move the terminal to workspace 3",
        ] {
            let all = done(&kit, request);
            assert!(!all.iter().any(|one| one.starts_with("open.")), "{request}: {all:?}");
        }
    }

    #[test]
    fn what_for_and_what_it_is_name_an_app() {
        let kit = with_four();
        for (request, app) in [
            ("open my notes", "obsidian.desktop"),
            ("notes", "obsidian.desktop"),
            ("i want to take some notes", "obsidian.desktop"),
            ("need to do some math, calculator pls", "org.gnome.Calculator.desktop"),
            ("let me do some calculations", "org.gnome.Calculator.desktop"),
            ("i'd like to write a letter", "libreoffice-writer.desktop"),
            ("something to edit pictures with", "com.github.PintaProject.Pinta.desktop"),
            ("could i please have spotify", "spotify.desktop"),
            ("i need firefox for my homework", "firefox.desktop"),
            ("can someone open the calculator for me", "org.gnome.Calculator.desktop"),
        ] {
            assert_eq!(done(&kit, request), [format!("open.app {app}")], "{request}");
        }
        assert_eq!(done(&kit, "open settings"), ["open.settings"]);
        assert_eq!(done(&kit, "show me all my apps"), ["open.apps"]);
        assert_eq!(done(&kit, "open the password manager"), ["open.passwords"]);
    }

    #[test]
    fn the_browser_by_name_is_the_one_that_opens() {
        let kit = with_four();
        assert_eq!(done(&kit, "open youtube in firefox"), ["open.site https://youtube.com"]);
        assert_eq!(done(&kit, "open a private firefox window"), ["open.private"]);
        assert_eq!(done(&kit, "firefox incognito please"), ["open.private"]);
        // What is not opened there would change the whole desktop.
        for request in ["mute the sound in firefox", "make the text bigger in firefox", "lower the brightness in firefox"] {
            assert!(done(&kit, request).is_empty(), "{request}");
        }
        // With two of them and none set, nobody knows which one would open it.
        let both = with_apps(&[], &[FIREFOX, ("chromium.desktop", "Name=Chromium\nExec=chromium")]);
        assert!(done(&both, "open a private firefox window").is_empty());
        assert!(done(&both, "open youtube in firefox").is_empty());
    }

    #[test]
    fn an_app_gets_a_workspace() {
        let kit = with_four();
        for request in [
            "put spotify on workspace 5",
            "move spotify to workspace five",
            "open spotify and move it to workspace 5",
            "open spotify then put it on workspace 5",
            "pull spotify over to desktop 5",
        ] {
            assert_eq!(done(&kit, request), ["app.to_ws spotify.desktop 5"], "{request}");
        }
        // One without a window opens there.
        assert_eq!(done(&kit, "i want obsidian on workspace 5"), ["ws.go 5", "open.app obsidian.desktop"]);
        assert_eq!(
            done(&kit, "firefox on workspace 2 and spotify on 4"),
            ["app.to_ws firefox.desktop 2", "app.to_ws spotify.desktop 4"]
        );
        assert_eq!(
            done(&kit, "move firefox and spotify to workspace 5"),
            ["app.to_ws firefox.desktop 5", "app.to_ws spotify.desktop 5"]
        );
        // Two cannot, as the workspace in use changes for each.
        assert!(done(&kit, "obsidian on workspace 2 and calculator on 4").is_empty());
    }

    #[test]
    fn a_window_can_fill_the_screen_once_it_is_there() {
        let kit = with_four();
        for (request, card) in [
            ("open spotify and make it fullscreen", "open.full"),
            ("open spotify full screen", "open.full"),
            ("open spotify and maximize it", "open.max"),
            ("open spotify and let it float", "open.float"),
        ] {
            assert_eq!(done(&kit, request), [format!("{card} spotify.desktop")], "{request}");
        }
        kit.run("open.full", &["obsidian.desktop"]).unwrap();
        let ran = kit.sys.calls.borrow().join("\n");
        assert!(ran.contains("focus-new") && ran.contains("window.full"), "{ran}");
        // Nobody knows what another word would do to the window.
        assert!(THEN
            .iter()
            .all(|(card, then)| cards::find(card).is_some() && cards::find(then).is_some_and(|card| !card.effect.is_risky())));
    }

    #[test]
    fn a_program_for_the_terminal_needs_no_desktop_file() {
        let shelf = Shelf::empty();
        let missing = |name: &str| shelf.missing(&[name]).map(|value| value.id);
        assert_eq!(missing("lazygit").as_deref(), Some("lazygit.desktop"));
        assert_eq!(missing("rm"), None);
        assert_eq!(missing("dust"), None);
        // A name that is a word is no order on its own.
        assert!(shelf.needs_a_verb("glances.desktop") && !shelf.needs_a_verb("lazygit.desktop"));
        assert_eq!(terminal_app("rm.desktop"), None);
        let kit = Kit::new();
        assert_eq!(kit.read("run lazygit").1, ["lazygit.desktop"]);
        if let Some(vim) = terminal_app("vim.desktop") {
            assert_eq!(vim.line(), ["omarchy-launch-tui", "vim"]);
            assert_eq!(vim.own_classes(), ["org.omarchy.vim"]);
        }
    }

    #[test]
    fn other_folders_at_home_have_to_be_there() {
        let kit = with_four();
        for name in ["Projects", ".dotfiles", "Downloads"] {
            std::fs::create_dir_all(kit.paths.home.join(name)).unwrap();
        }
        for (request, id) in [
            ("open my projects folder", "~/Projects"),
            ("open ~/Projects", "~/Projects"),
            ("open ~/Downloads", "~/Downloads"),
            ("open the folder projects", "~/Projects"),
            ("open my downloads folder", "downloads"),
        ] {
            assert_eq!(done(&kit, request), [format!("open.folder {id}")], "{request}");
        }
        assert_eq!(kit.read("open my secrets folder").1, ["~/secrets"]);
        assert!(kit.plan("open.folder", &["~/secrets"]).unwrap().already.is_some());
        assert_eq!(kit.plan("open.folder", &["~/Projects"]).unwrap().detail, "xdg-open ~/Projects");
        for bad in ["~/../etc", "~/", "~//etc", "~/gone/away"] {
            assert!(kit.plan("open.folder", &[bad]).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_table_of_nicknames_holds_together() {
        let mut seen = HashSet::new();
        for line in include_str!("data/nicknames.tsv").lines().filter(|line| !line.starts_with('#')) {
            let fields: Vec<&str> = line.split('\t').collect();
            let [name, id, says] = fields[..] else { panic!("{line}") };
            assert!(is_id(id) && !says.is_empty() && name == name.to_lowercase() && !squash(name).is_empty(), "{line}");
            assert!(seen.insert((name, id)), "twice: {line}");
        }
        for (name, slug) in SITES {
            assert!(bind::webapp(slug).is_some() && *name == squash(name), "{name}");
        }
    }

    #[test]
    fn another_app_than_the_one_named_is_told() {
        let line = "uwsm-app -- libreoffice-writer.desktop";
        let told = Some("Word is not on this computer. This is LibreOffice Writer.".to_string());
        for request in ["open word", "Open Word, please", "open the browser and word"] {
            assert_eq!(stands_in(request, line), told, "{request}");
        }
        for request in ["open the word processor", "open writer", "word of the day"] {
            assert_eq!(stands_in(request, line), None, "{request}");
        }
        assert_eq!(stands_in("open word", "uwsm-app -- Word.desktop"), None);
        for (name, _) in ABROAD {
            assert!(known().called.contains_key(&name.concat()), "{name:?}");
        }
    }

    #[test]
    fn what_is_on_the_computer_is_not_looked_for_on_the_web() {
        let kit = with_four();
        for (request, does) in [
            ("find files with contract in the name", "open.look_for contract in the name"),
            ("search my computer for invoices", "open.look_for invoices"),
            ("find all the photos from last summer", "open.look all the photos from last summer"),
            ("open budget.xlsx", "open.look budget.xlsx"),
            ("find a file", "open.files"),
            ("find pictures of cats", "open.search pictures of cats"),
            ("search google scholar for owls", "open.search owls on google scholar"),
            ("open ebay and search for a bike rack", "open.search a bike rack on ebay"),
            ("open the wikipedia page about bees", "open.search bees on wikipedia"),
            ("where is the picture i just took of the screen", "open.shot"),
            ("i need somewhere to type down an order", "open.editor"),
            ("write down: order 2 chains", "open.write order 2 chains"),
            ("i need to join a zoom call", "open.app Zoom.desktop"),
            ("i want to code something", "open.app code.desktop"),
            ("put on a film", "open.app mpv.desktop"),
            ("lets see whats new on reddit", "open.site https://reddit.com"),
            ("i want on the internet", "open.browser"),
            ("get me into gmail", "open.site https://mail.google.com"),
            ("bring the calculator up", "open.app org.gnome.Calculator.desktop"),
            ("where is my calculator", "focus.app org.gnome.Calculator.desktop"),
            ("zoom call in 5 min, open the browser", "open.browser"),
        ] {
            assert_eq!(done(&kit, request), [does], "{request}");
        }
    }

    #[test]
    fn an_app_that_is_not_installed_is_known_by_name() {
        let kit = Kit::new();
        assert_eq!(kit.apps.missing(&["spotify"]).unwrap().says, "Spotify");
        assert_eq!(kit.apps.missing(&["the", "firefox", "app"]).unwrap().says, "Firefox");
        assert_eq!(kit.apps.missing(&["bananas"]), None);
        // That is a site, which needs no app.
        assert_eq!(kit.apps.missing(&["youtube"]), None);
        let planned = kit.plan("open.app", &["spotify.desktop"]).unwrap();
        assert_eq!((planned.already.as_deref(), planned.says), (Some("Spotify is not installed."), words(&["Spotify"])));
        assert_eq!(kit.run("open.app", &["spotify.desktop"]), Err("Spotify is not installed.".into()));
        assert_eq!(kit.way_back("open.app", &["spotify.desktop"]), Back::None);
        assert!(kit.sys.calls.borrow().is_empty());
        let there = with_apps(&[], &[("spotify.desktop", "Name=Spotify\nExec=spotify")]);
        assert_eq!(there.apps.missing(&["spotify"]), None);
    }

    /// The reading of a card about an app, as it comes to an answer.
    fn about(card: &str, id: &str, says: &str, kit: &Kit) -> Reading {
        cards::act(cards::find(card).unwrap(), vec![value(id, says)], Evidence::Whole, &kit.here()).unwrap()
    }

    #[test]
    fn the_menu_that_installs_an_app_is_a_row() {
        let mut kit = with_apps(&[], &[]);
        let spotify = about("open.app", "spotify.desktop", "Spotify", &kit);
        assert_eq!(instead(&spotify, &kit.here()), []);
        std::fs::write(&kit.paths.menus[0], MENU_4_5).unwrap();
        let rows = instead(&spotify, &kit.here());
        let [row] = rows.as_slice() else { panic!("{rows:?}") };
        assert_eq!((row.title.as_str(), row.open.as_deref()), ("Install > Service > Spotify", Some("menu:install.service")));
        assert!(row.actions.is_empty());
        // 4.6 has no such entry, as the app is a web app there.
        std::fs::write(&kit.paths.menus[0], MENU_4_6).unwrap();
        assert_eq!(instead(&spotify, &kit.here()), []);
        let firefox = about("focus.app", "firefox.desktop", "Firefox", &kit);
        assert_eq!(instead(&firefox, &kit.here())[0].open.as_deref(), Some("menu:install.browser"));
        // It is there and not open, so the row opens it.
        write(&kit.paths, 1, FIREFOX.0, FIREFOX.1);
        kit.apps = Shelf::read(&kit.paths);
        let rows = instead(&firefox, &kit.here());
        assert_eq!((rows[0].title.as_str(), rows[0].card.as_deref(), rows.len()), ("Open Firefox", Some("open.app"), 1));
        assert_eq!(instead(&about("close.app", "firefox.desktop", "Firefox", &kit), &kit.here()), []);
    }

    #[test]
    fn an_app_opens_and_gets_the_keyboard() {
        let kit = with_apps(&[], &[FIREFOX]);
        kit.windows(&[&a_window("0xa", "foot", "~"), &a_window("0xb", "firefox", "Inbox")]);
        let planned = kit.plan("open.app", &["firefox.desktop"]).unwrap();
        assert_eq!(
            (planned.says, planned.detail.as_str(), planned.at_most),
            (words(&["Firefox"]), "uwsm-app -- firefox.desktop", None)
        );
        assert!(kit.sys.calls.borrow().is_empty(), "a plan only reads");
        let says = "Opening Firefox cannot be undone. Close it with SUPER + W.".to_string();
        assert_eq!(kit.way_back("open.app", &["firefox.desktop"]), Back::Nothing { says });
        let done = kit.run("open.app", &["firefox.desktop"]).unwrap();
        assert_eq!(done, Done { opened: true, ..Done::default() });
        assert_eq!(
            *kit.sys.calls.borrow(),
            ["hypr j/clients", "detached makase focus-new firefox 0xa,0xb 0xb", "uwsm-app -- firefox.desktop"]
        );
        assert_eq!(*kit.sys.launched.borrow(), ["uwsm-app -- firefox.desktop"]);
    }

    #[test]
    fn an_app_that_does_not_start_is_told() {
        let kit = with_apps(&[], &[FIREFOX]);
        kit.sys.fail("uwsm-app -- firefox.desktop", "no such unit\nmore");
        assert_eq!(kit.run("open.app", &["firefox.desktop"]), Err("`uwsm-app` did not start: no such unit".into()));
        kit.sys.missing("uwsm-app");
        assert_eq!(kit.run("open.app", &["firefox.desktop"]), Err("`uwsm-app` is not on this computer".into()));
        // It opens without Hyprland's list of windows, and nobody waits for it.
        let kit = with_apps(&[], &[FIREFOX]);
        kit.sys.fail("hypr j/clients", "");
        assert!(kit.run("open.app", &["firefox.desktop"]).unwrap().opened);
        assert_eq!(*kit.sys.calls.borrow(), ["hypr j/clients", "uwsm-app -- firefox.desktop"]);
    }

    #[test]
    fn a_file_of_the_user_that_runs_a_shell_is_read_first() {
        let shell = "Name=Backup\nExec=bash -c \"rm -rf ~/old; echo done\"";
        let kit = with_apps(
            &[("backup.desktop", shell), ("btop.desktop", "Name=Btop\nExec=btop\nTerminal=true")],
            &[("theirs.desktop", shell)],
        );
        let planned = kit.plan("open.app", &["backup.desktop"]).unwrap();
        assert_eq!((planned.at_most, planned.detail.as_str()), (Some(Enter::Read), "bash -c \"rm -rf ~/old; echo done\""));
        assert_eq!(kit.plan("open.app", &["theirs.desktop"]).unwrap().at_most, None);
        let btop = kit.plan("open.app", &["btop.desktop"]).unwrap();
        assert_eq!((btop.at_most, btop.detail.as_str()), (None, "omarchy-launch-tui btop"));
    }

    #[test]
    fn a_shell_is_found_wherever_it_is_in_the_line() {
        for (exec, shell) in [
            ("bash -c x", true),
            ("env A=1 \"/bin/sh\" -c x", true),
            ("xdg-terminal-exec -e \"bash -c 'rm x'\"", true),
            ("x --run=/bin/zsh", true),
            ("x \"a;sh b\"", true),
            ("bashful --shell", false),
            ("/opt/sh/run", false),
        ] {
            let entry = entry("a.desktop", &format!("[Desktop Entry]\nName=A\nExec={exec}\n"), true).unwrap();
            assert_eq!(entry.runs_a_shell(), shell, "{exec}");
        }
    }

    #[test]
    fn a_line_shows_no_letter_that_turns_it_around() {
        let kit = with_apps(&[("odd.desktop", &format!("Name=Odd\nExec=bash -c \"x \u{202e}evil\u{202c} {}\"", "y".repeat(100)))], &[]);
        assert_eq!(kit.plan("open.app", &["odd.desktop"]).unwrap().detail, format!("bash -c \"x evil {}\"", "y".repeat(100)));
        let kit = with_apps(&[("o\u{202e}dd.desktop", "Name=Odd\nExec=odd")], &[]);
        assert_eq!(kit.plan("open.app", &["o\u{202e}dd.desktop"]).unwrap().detail, "uwsm-app -- gtk-launch -- odd.desktop");
    }

    #[test]
    fn a_saved_plan_cannot_name_anything_else() {
        let kit = with_apps(&[], &[FIREFOX]);
        for (card, with) in [
            ("open.app", "../../etc/passwd.desktop"),
            ("open.app", "--help.desktop"),
            ("open.site", "https://evil.example"),
            ("open.address", "file:///etc/passwd"),
            ("open.address", "https://user@example.com"),
            ("open.address", "example.com"),
            ("open.folder", "/etc/../root"),
            ("open.folder", "/no such folder"),
            ("open.folder", ".."),
        ] {
            let planned = kit.plan(card, &[with]);
            assert!(planned.as_ref().map_or(true, |planned| planned.already.is_some()), "{card} {with}: {planned:?}");
            assert!(kit.run(card, &[with]).is_err(), "{card} {with}");
        }
        assert!(kit.sys.launched.borrow().is_empty());
    }

    #[test]
    fn a_site_is_the_web_app_when_there_is_one() {
        let kit = Kit::new();
        assert_eq!(site_named(&["youtube"], &kit.apps), Some(value("https://youtube.com", "YouTube")));
        assert_eq!(site_named(&["yt"], &kit.apps), site_named(&["youtube"], &kit.apps));
        assert_eq!(
            site_named(&["hacker", "news"], &kit.apps).map(|site| site.says),
            site_named(&["hn"], &kit.apps).map(|site| site.says)
        );
        assert_eq!(site_named(&["nowhere"], &kit.apps), None);
        let planned = kit.plan("open.site", &["https://youtube.com"]).unwrap();
        assert_eq!((planned.says, planned.detail.as_str()), (words(&["YouTube"]), "omarchy-launch-browser https://youtube.com"));

        let kit = with_apps(&[YOUTUBE], &[]);
        assert_eq!(site_named(&["youtube"], &kit.apps), Some(value("YouTube.desktop", "YouTube")));
        assert_eq!(kit.plan("open.site", &["YouTube.desktop"]).unwrap().detail, "uwsm-app -- YouTube.desktop");
        kit.windows(&[]);
        kit.run("open.site", &["YouTube.desktop"]).unwrap();
        assert!(kit.sys.ran("detached makase focus-new chrome-youtube.com__-Default "));
    }

    #[test]
    fn a_web_app_for_one_page_is_not_the_site() {
        let app = |name: &str, link: &str| with_apps(&[("own.desktop", &format!("Name={name}\nExec=omarchy-launch-webapp {link}"))], &[]);
        for (name, link, words, is_it) in [
            ("Team Board", "https://github.com/orgs/acme/projects/1", "github", false),
            ("Lofi", "https://youtube.com/?list=1", "youtube", false),
            ("Code", "https://www.github.com/", "github", true),
            // It starts on a page of its own and is still the whole site.
            ("GitHub", "https://github.com/notifications", "github", true),
            ("Calendar", "https://calendar.google.com/calendar/u/0/r", "google calendar", true),
            ("GitHub", "https://github.com.example.com/", "github", false),
        ] {
            let found = site_named(&[words], &app(name, link).apps).unwrap();
            assert_eq!(found.id == "own.desktop", is_it, "{name} {link}: {found:?}");
        }
        let kit = app("Team Board", "https://github.com/orgs/acme/projects/1");
        assert_eq!(kit.read("open github"), ("open.site".into(), words(&["https://github.com"])));
    }

    #[test]
    fn an_address_is_https_unless_it_says_otherwise() {
        for (typed, link) in [
            ("example.com", "https://example.com"),
            ("(Example.COM).", "https://example.com"),
            ("https://example.com/a?b=c#d", "https://example.com/a?b=c#d"),
            ("http://example.com", "http://example.com"),
            ("HTTP://localhost:3000", "http://localhost:3000"),
            ("example.com:8080/x", "https://example.com:8080/x"),
            ("example.com/käse", "https://example.com/k%C3%A4se"),
            ("example.com/notes.md", "https://example.com/notes.md"),
            ("https://docs.rs", "https://docs.rs"),
            ("localhost:3000", "http://localhost:3000"),
            ("localhost:8080/admin", "http://localhost:8080/admin"),
            ("192.168.1.1", "http://192.168.1.1"),
            ("192.168.1.1:8080", "http://192.168.1.1:8080"),
            ("docs.rs/serde", "https://docs.rs/serde"),
            ("example.pl", "https://example.pl"),
        ] {
            let value = address(typed).unwrap_or_else(|| panic!("{typed}"));
            assert_eq!(value.id, link, "{typed}");
            // A saved one is checked by making it again.
            assert_eq!(super::link(link).as_deref(), Some(link));
        }
        for bad in [
            "notes.txt",
            "main.rs",
            "build.sh",
            "main.go",
            "setup.rb",
            "main.c",
            "main.h",
            "main.cc",
            "main.cpp",
            "index.ts",
            "App.tsx",
            "Main.java",
            "index.rst",
            "localhost",
            "3.14",
            "1.2.3",
            "1.2.3.400",
            "v1.2",
            "e.g",
            "a..com",
            "-a.com",
            "ftp://example.com",
            "file:///etc/passwd",
            "javascript://example.com",
            "user@example.com",
            "https://google.com@evil.com",
            "example.com:0",
            "example.com:99999",
            "example.com:x",
            "example.com/'a",
            "example.com/`a`",
            "",
        ] {
            assert_eq!(address(bad), None, "{bad}");
        }
        assert_eq!(address(&format!("example.com/{}", "a".repeat(200))), None);
    }

    #[test]
    fn a_lookalike_address_shows_its_real_name() {
        // The first letter is a Cyrillic one.
        let odd = address("аpple.com").unwrap();
        assert_eq!((odd.id.as_str(), odd.says.as_str()), ("https://xn--pple-43d.com", "xn--pple-43d.com"));
        let kit = Kit::new();
        let planned = kit.plan("open.address", &[&odd.id]).unwrap();
        assert_eq!((planned.at_most, planned.says), (Some(Enter::Twice), words(&["xn--pple-43d.com"])));
        assert_eq!(kit.plan("open.address", &["https://apple.com"]).unwrap().at_most, None);
        assert_eq!(address("bücher.de").unwrap().id, "https://xn--bcher-kva.de");
        assert_eq!(address("例え.テスト").unwrap().id, "https://xn--r8jz45g.xn--zckzah");
        // An accent on its own, a letter nobody sees, and a dot that is none.
        for bad in ["cafe\u{301}.com", "app\u{200b}le.com", "apple。com", "ａpple.com", "apple.com\u{2215}x.evil.com"] {
            assert_eq!(address(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_search_is_encoded() {
        let kit = Kit::new();
        let planned = kit.plan("open.search", &["c++ & rust? ä \"x\" #1 $(id)"]).unwrap();
        assert_eq!(
            planned.detail,
            "omarchy-launch-browser https://www.google.com/search?q=c%2B%2B%20%26%20rust%3F%20%C3%A4%20%22x%22%20%231%20%24%28id%29"
        );
        assert_eq!(planned.says, ["c++ & rust? ä \"x\" #1 $(id)"]);
        assert_eq!(
            kit.plan("open.videos", &["a&b"]).unwrap().detail,
            "omarchy-launch-browser https://www.youtube.com/results?search_query=a%26b"
        );
        assert_eq!(kit.plan("open.search", &[&"ä".repeat(300)]).unwrap().already, None);
        let long = "ä".repeat(301);
        assert_eq!(kit.plan("open.search", &[&long]).unwrap().already.as_deref(), Some("A search can have up to 300 letters."));
        assert!(kit.run("open.search", &[&long]).is_err());
        // The journal gets no word of it from here.
        let Back::Nothing { says } = kit.way_back("open.search", &["secret plan"]) else {
            panic!()
        };
        assert_eq!(says, "Opening a search cannot be undone. Close it with SUPER + W.");
        let Back::Nothing { says } = kit.way_back("open.address", &["https://example.com"]) else {
            panic!()
        };
        assert!(says.starts_with("Opening an address cannot"), "{says}");
    }

    #[test]
    fn a_search_leaves_out_where_to_look() {
        let kit = Kit::new();
        let says = |card: &str, text: &str| kit.plan(card, &[text]).unwrap().says[0].clone();
        for (card, text, left) in [
            ("open.search", "in google cheap flights", "cheap flights"),
            ("open.search", "on the web for a red hat", "a red hat"),
            ("open.search", "jobs at google", "jobs at google"),
            ("open.search", "in google", "in google"),
            ("open.search", "me the opening hours", "the opening hours"),
            ("open.search", "me and my girl", "me and my girl"),
            ("open.videos", "trains in YouTube", "trains"),
            ("open.search", "how to tie a tie in youtube", "how to tie a tie on YouTube"),
        ] {
            assert_eq!(says(card, text), left, "{text}");
        }
        let planned = kit.plan("open.search", &["a tie in youtube"]).unwrap();
        assert_eq!(planned.detail, "omarchy-launch-browser https://www.youtube.com/results?search_query=a%20tie");
        for text in ["this page for price", "the word price in this document", "in my notes for milk"] {
            assert!(kit.plan("open.search", &[text]).unwrap().already.is_some(), "{text}");
        }
        // A site that takes a search in its address gets it, and any other one is told.
        for (text, link) in [
            ("owls on google scholar", "https://scholar.google.com/scholar?q=owls"),
            ("a red lamp on Amazon", "https://www.amazon.com/s?k=a%20red%20lamp"),
            ("a table on marktplaats", "https://www.marktplaats.nl/q/a%20table/"),
            ("a cafe on the map", "https://www.google.com/maps/search/?api=1&query=a%20cafe"),
            ("owls on duckduckgo", "https://duckduckgo.com/?q=owls"),
            ("jobs at amazon", "https://www.google.com/search?q=jobs%20at%20amazon"),
            ("best headphones reddit", "https://www.google.com/search?q=best%20headphones%20reddit"),
        ] {
            let planned = kit.plan("open.search", &[text]).unwrap();
            assert_eq!((planned.detail, planned.about), (format!("omarchy-launch-browser {link}"), None), "{text}");
        }
        let planned = kit.plan("open.search", &["flights on skyscanner"]).unwrap();
        assert!(planned.detail.ends_with("=flights%20on%20skyscanner") && planned.about.is_some_and(|about| about.contains("Skyscanner")));
        let planned = |text| kit.plan("open.search", &[text]).unwrap();
        for text in ["which process is using port 3000", "what is filling my disk"] {
            assert_eq!(planned(text).at_most, Some(Enter::Twice), "{text}");
        }
        for text in ["which port is the largest in europe", "my favourite band", "this year's eclipse"] {
            assert_eq!((planned(text).at_most, planned(text).already), (None, None), "{text}");
        }
    }

    #[test]
    fn the_words_of_a_learner_open_and_search() {
        let kit = with_four();
        for (request, wanted) in [
            ("search in google cheap flights", "open.search cheap flights"),
            ("look in google for a cheap hotel", "open.search a cheap hotel"),
            ("search in youtube how to bake bread", "open.videos how to bake bread"),
            ("put on youtube some rain noise", "open.videos some rain noise"),
            ("enter in youtube and search salsa", "open.videos salsa"),
            ("i want open spotify", "open.app spotify.desktop"),
            ("only open spotify", "open.app spotify.desktop"),
            ("open firefox in a new window", "open.app firefox.desktop"),
            ("open the program called obsidian", "open.app obsidian.desktop"),
            ("open another terminal next to this one", "open.terminal"),
            ("open a terminal and make it full screen", "open.terminal_full"),
            ("enter in facebook", "open.site https://facebook.com"),
            ("open the page of wikipedia", "open.site https://wikipedia.org"),
            ("go to localhost:3000", "open.address http://localhost:3000"),
            ("i want see my photos", "open.folder pictures"),
            ("show me spotify", "focus.app spotify.desktop"),
            ("i want close spotify", "close.app spotify.desktop"),
        ] {
            assert_eq!(done(&kit, request), [wanted], "{request}");
        }
        // These ask, or are about something else.
        for request in ["what is notion", "turn off the camera", "run a speed test"] {
            assert!(done(&kit, request).is_empty(), "{request}");
        }
    }

    #[test]
    fn more_sites_open_by_name() {
        let kit = Kit::new();
        for (names, label, link) in MORE_SITES {
            for name in *names {
                assert!(
                    *name == squash(name) && bind::webapp(name).is_none() && !SITES.iter().any(|(other, _)| other == name),
                    "{name}"
                );
                assert_eq!(site(&[name]), Some((*label, *link)));
            }
            assert_eq!(kit.plan("open.site", &[link]).unwrap().says, [*label]);
        }
        assert!(kit.plan("open.site", &["https://example.com"]).is_err());
        assert_eq!(kit.read("show me the news").0, "open.site");
        // The box tells the weather itself.
        assert_eq!(kit.read("check the weather").0, "ask.weather");
        assert_eq!(kit.read("weather").0, "ask.weather");
    }

    #[test]
    fn a_folder_opens_where_it_is() {
        let kit = Kit::new();
        assert_eq!(folder_named(&["Downloads"]), Some(value("downloads", "Downloads")));
        assert_eq!(folder_named(&["download"]), folder_named(&["downloads"]));
        assert_eq!(folder_named(&["etc"]), None);
        assert_eq!(folder_named(&["my", "downloads"]), None);
        let planned = |id| kit.plan("open.folder", &[id]).unwrap();
        assert_eq!(planned("downloads").already.as_deref(), Some("There is no Downloads folder here."));
        assert!(kit.run("open.folder", &["downloads"]).is_err());
        // `xdg-user-dir` gives the home folder for one that is not set.
        let home = kit.paths.home.display().to_string();
        kit.sys.reply("xdg-user-dir DOWNLOAD", &format!("{home}\n"));
        std::fs::create_dir_all(kit.paths.home.join("Downloads")).unwrap();
        assert_eq!(
            (planned("downloads").detail.as_str(), planned("downloads").says),
            ("xdg-open ~/Downloads", words(&["Downloads"]))
        );
        std::fs::create_dir_all(kit.paths.home.join("Mein Zeug")).unwrap();
        kit.sys.reply("xdg-user-dir DOWNLOAD", &format!("{home}/Mein Zeug\n"));
        kit.windows(&[]);
        assert!(kit.run("open.folder", &["downloads"]).unwrap().opened);
        assert_eq!(*kit.sys.launched.borrow(), [format!("uwsm-app -- xdg-open {home}/Mein Zeug")]);
        assert!(kit.sys.ran("detached makase focus-new  "));
        assert_eq!(planned("home").detail, "xdg-open ~");
    }

    #[test]
    fn screenshots_are_where_omarchy_puts_them() {
        let (sys, paths) = (FakeSystem::default(), temp_paths());
        let set = |names: &'static [&str]| move |name: &str| names.contains(&name).then(|| OsString::from(format!("/{name}")));
        let both = screenshots(&set(&["OMASNAP_SCREENSHOT_DIR", "OMARCHY_SCREENSHOT_DIR"]), &sys, &paths);
        assert_eq!(both, Path::new("/OMASNAP_SCREENSHOT_DIR"));
        assert_eq!(screenshots(&set(&["OMARCHY_SCREENSHOT_DIR"]), &sys, &paths), Path::new("/OMARCHY_SCREENSHOT_DIR"));
        assert_eq!(screenshots(&|_| None, &sys, &paths), paths.home.join("Pictures/Screenshots"));
    }

    fn made(folder: &Path, name: &str, second: u64) {
        std::fs::create_dir_all(folder).unwrap();
        let file = std::fs::File::create(folder.join(name)).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + second)).unwrap();
    }

    #[test]
    fn the_last_screenshot_opens() {
        let kit = Kit::new();
        assert_eq!(kit.plan("open.shot", &[]).unwrap().already.as_deref(), Some("There is no screenshot yet."));
        let folder = kit.paths.home.join("Pictures/Screenshots");
        for (name, second) in [("old.png", 1), ("new one.png", 3), ("notes.txt", 9), (".hidden.png", 9), ("mid.jpg", 2)] {
            made(&folder, name, second);
        }
        assert_eq!(kit.plan("open.shot", &[]).unwrap().detail, "xdg-open ~/Pictures/Screenshots/new one.png");
        assert!(kit.run("open.shot", &[]).unwrap().opened);
        assert_eq!(*kit.sys.launched.borrow(), [format!("uwsm-app -- xdg-open {}", folder.join("new one.png").display())]);
    }

    #[test]
    fn the_last_download_is_not_opened() {
        let kit = Kit::new();
        assert_eq!(kit.plan("open.download", &[]).unwrap().already.as_deref(), Some("There is no download yet."));
        let folder = kit.paths.home.join("Downloads");
        for (name, second) in [("setup.sh", 5), ("old.pdf", 1), ("big.iso.part", 9), ("x.crdownload", 9), (".hidden", 9)] {
            made(&folder, name, second);
        }
        let planned = kit.plan("open.download", &[]).unwrap();
        assert_eq!((planned.about.as_deref(), planned.detail.as_str()), (Some("setup.sh"), "xdg-open ~/Downloads"));
        kit.run("open.download", &[]).unwrap();
        // The folder opens, and the file is not even named to a program.
        assert_eq!(*kit.sys.launched.borrow(), [format!("uwsm-app -- xdg-open {}", folder.display())]);
        assert!(!kit.sys.calls.borrow().iter().any(|call| call.contains("setup.sh")));
    }

    #[test]
    fn the_programs_of_omarchy_open() {
        let kit = Kit::new();
        kit.windows(&[&a_window("0xa", "foot", "~"), &a_window("0xb", "spotify", "Song"), &a_window("0xc", "firefox", "Inbox")]);
        for (card, line, waits) in [
            ("open.terminal", "omarchy-launch-terminal", " 0xa,0xb,0xc"),
            ("open.editor", "omarchy-launch-editor", " 0xa,0xb,0xc"),
            ("open.files", "omarchy-launch-files", " 0xa,0xb,0xc"),
            ("open.activity", "omarchy-launch-tui btop", " 0xa,0xb,0xc"),
            // It goes to the window that is there.
            ("open.music", "omarchy-launch-spotify", "spotify 0xa,0xc"),
        ] {
            assert_eq!(kit.plan(card, &[]).unwrap().detail, line, "{card}");
            kit.sys.calls.borrow_mut().clear();
            assert!(kit.run(card, &[]).unwrap().opened);
            assert_eq!(
                *kit.sys.calls.borrow(),
                ["hypr j/clients".to_string(), format!("detached makase focus-new {waits}"), line.into()],
                "{card}"
            );
        }
        // A new window of the browser, and never one that is there.
        kit.run("open.private", &[]).unwrap();
        assert!(kit.sys.ran("omarchy-launch-browser --private"));
        assert!(kit.sys.ran(&format!("detached makase focus-new {} 0xa,0xb,0xc", BROWSERS.join(","))));
        // An address may open in the one that is there.
        kit.run("open.address", &["https://example.com"]).unwrap();
        assert!(kit.sys.ran("detached makase focus-new firefox 0xa,0xb"));
    }

    #[test]
    fn omarchy_4_5_has_another_name_for_its_files() {
        let mut kit = Kit::new();
        let share = kit.paths.home.join("share/omarchy");
        kit.paths.menus = vec![share.join("default/omarchy/omarchy-menu.jsonc")];
        std::fs::create_dir_all(share.join("bin")).unwrap();
        assert_eq!(kit.plan("open.files", &[]).unwrap().detail, "omarchy-launch-nautilus");
        std::fs::write(share.join("bin/omarchy-launch-files"), "").unwrap();
        assert_eq!(kit.plan("open.files", &[]).unwrap().detail, "omarchy-launch-files");
    }

    #[test]
    fn a_window_belongs_to_its_app() {
        for (wanted, class, same) in [
            ("firefox", "Firefox", true),
            ("firefox", "firefox-esr", false),
            ("chrome-youtube.com__-Default", "brave-youtube.com__-Profile 1", true),
            ("chrome-youtube.com__-Default", "chrome-music.youtube.com__-Default", false),
            ("chrome-youtube.com__-Default", "google-chrome", false),
            ("chromium", "chrome-youtube.com__-Default", false),
        ] {
            assert_eq!(same_class(wanted, class), same, "{wanted} {class}");
        }
        let kit = with_apps(
            &[],
            &[
                FIREFOX,
                ("browser.desktop", "Name=Browser\nExec=omarchy-launch-browser"),
                ("term.desktop", "Name=Terminal\nExec=omarchy-launch-terminal"),
                ("btop.desktop", "Name=Btop\nExec=btop\nTerminal=true"),
                ("chat.desktop", "Name=Chat\nExec=chromium --app=https://chat.example.com/a/b"),
                ("org.x.Viewer.desktop", "Name=Viewer\nExec=env A=1 viewer"),
                ("www.desktop", "Name=Www\nExec=omarchy-launch-webapp https://www.notion.so"),
                ("port.desktop", "Name=Port\nExec=omarchy-launch-webapp http://127.0.0.1:8080/a/?b=c#d"),
                TEAM,
                ("work.desktop", "Name=Work\nExec=foot --app-id work nvim"),
                ("boxed.desktop", "Name=Boxed\nExec=electron37 /usr/lib/boxed/app.asar"),
                ("boxy.desktop", "Name=Boxy\nExec=electron37 /usr/lib/boxy"),
                ("link.desktop", "Name=Link\nExec=firefox https://example.com"),
                DOCKER,
            ],
        );
        let classes = |id: &str| find(id, &kit.paths).unwrap().classes(&kit.sys, &kit.paths);
        assert_eq!(classes("browser.desktop"), BROWSERS);
        kit.sys.reply("omarchy-cmd-default-browser", "firefox.desktop\n");
        assert_eq!(classes("browser.desktop"), ["firefox"]);
        assert_eq!(classes("term.desktop"), TERMINALS);
        assert_eq!(classes("btop.desktop"), ["org.omarchy.btop"]);
        assert_eq!(classes("chat.desktop"), ["chrome-chat.example.com__a_b-Default"]);
        assert_eq!(classes("org.x.Viewer.desktop"), ["org.x.Viewer", "Viewer"]);
        assert_eq!(classes("www.desktop"), ["chrome-www.notion.so__-Default"]);
        assert_eq!(classes("port.desktop"), ["chrome-127.0.0.1__a_-Default"]);
        assert_eq!(classes(TEAM.0), ["crx_fmgj", "chrome-fmgj-Default", "fmgj"]);
        assert_eq!(classes("work.desktop"), ["work"]);
        assert_eq!((classes("boxed.desktop"), classes("boxy.desktop")), (words(&["boxed"]), words(&["boxy"])));
        assert_eq!(classes("link.desktop"), ["link"]);
        assert_eq!(classes(DOCKER.0), ["Docker", "TUI.tile", "org.omarchy.omarchy-launch-docker-tui"]);
    }

    /// A page that Chrome installed as an app.
    const TEAM: (&str, &str) = (
        "chrome-fmgj-Default.desktop",
        "Name=Team Chat\nExec=/usr/bin/google-chrome-stable --profile-directory=Default --app-id=fmgj\nStartupWMClass=crx_fmgj",
    );
    /// As Omarchy ships it.
    const DOCKER: (&str, &str) = ("Docker.desktop", "Name=Docker\nExec=xdg-terminal-exec --app-id=TUI.tile -e omarchy-launch-docker-tui");

    #[test]
    fn an_installed_page_is_not_the_whole_browser() {
        let kit = with_apps(&[TEAM], &[("link.desktop", "Name=Link\nExec=google-chrome-stable https://example.com")]);
        let (bank, news) = (a_window("0xa", "google-chrome", "Bank"), a_window("0xb", "google-chrome", "News"));
        kit.windows(&[&a_window("0xc", "foot", "~"), &bank, &news]);
        for card in ["close.app", "focus.app"] {
            for (app, says) in [(TEAM.0, "Team Chat is not open."), ("link.desktop", "Link is not open.")] {
                assert_eq!(kit.plan(card, &[app]).unwrap().already.as_deref(), Some(says), "{card}");
            }
        }
        kit.windows(&[&bank, &news, &a_window("0xd", "chrome-fmgj-Default", "Team")]);
        assert_eq!(kit.plan("close.app", &[TEAM.0]).unwrap().about.as_deref(), Some("chrome-fmgj-Default: Team"));
        // A link may open in the window of the browser that is there.
        kit.run("open.app", &["link.desktop"]).unwrap();
        assert!(kit.sys.ran("detached makase focus-new link,google-chrome 0xa,0xb,0xd 0xa"));
    }

    #[test]
    fn apps_with_one_class_are_told_apart_by_their_command() {
        let dust = ("Dust.desktop", "Name=Dust\nExec=xdg-terminal-exec --app-id=TUI.tile -e bash -c 'dust; read -n 1 -s'");
        let kit = with_apps(&[dust], &[DOCKER]);
        let window = |pid: u32| a_window("0xb", "TUI.tile", "foot").replace("\"pid\":7", &format!("\"pid\":{pid}"));
        kit.windows(&[&window(1), &window(2), &window(3)]);
        let all = || hypr::windows(&kit.sys).unwrap();
        let line = |pid: u32| match pid {
            1 => words(&["foot", "--app-id=TUI.tile", "-e", "omarchy-launch-docker-tui"]),
            2 => words(&["alacritty", "--class", "TUI.tile", "-e", "bash", "-c", "dust; read -n 1 -s"]),
            // One terminal for all windows says nothing about them.
            3 => words(&["foot", "--server"]),
            _ => vec![],
        };
        let of = |id: &str, windows: Vec<Window>| {
            let found = of_this_app(&find(id, &kit.paths).unwrap(), windows, line);
            found.map(|windows| windows.iter().map(|window| window.id.pid).collect::<Vec<_>>())
        };
        assert_eq!((of(DOCKER.0, all()), of(dust.0, all())), (Some(vec![1]), Some(vec![2])));
        assert_eq!(of(DOCKER.0, all().split_off(1)), None);
        assert_eq!(of(DOCKER.0, all()[1..2].to_vec()), Some(vec![]));
        // No process has this number, so nothing says whose window it is.
        kit.windows(&[&window(u32::MAX)]);
        for card in ["close.app", "focus.app"] {
            let says = "Makase cannot tell which window is the one of Docker.";
            assert_eq!(kit.plan(card, &[DOCKER.0]).unwrap().already.as_deref(), Some(says));
            assert_eq!(kit.run(card, &[DOCKER.0]), Err(says.into()));
        }
        // It always opens a window of its own, and never takes that of another.
        kit.run("open.app", &[DOCKER.0]).unwrap();
        assert!(kit.sys.ran("detached makase focus-new Docker,TUI.tile,org.omarchy.omarchy-launch-docker-tui 0xb"));
        kit.windows(&[&a_window("0xa", "foot", "~")]);
        assert_eq!(kit.plan("close.app", &[DOCKER.0]).unwrap().already.as_deref(), Some("Docker is not open."));
    }

    #[test]
    fn going_to_an_app_shows_its_window() {
        let kit = with_apps(&[], &[FIREFOX]);
        let (foot, fox, old) = (a_window("0xa", "foot", "~"), on("3", "0xb", "firefox", "Inbox"), a_window("0xc", "firefox", "News"));
        kit.windows(&[&foot, &fox, &old]);
        let planned = kit.plan("focus.app", &["firefox.desktop"]).unwrap();
        assert_eq!(
            (planned.about.as_deref(), planned.detail.as_str()),
            (Some("firefox: Inbox"), "hl.dsp.focus({window=\"address:0xb\"})")
        );
        let fox_id = planned.on.unwrap();
        let Back::Deed {
            owner,
            what,
            on: Some(before),
            was,
        } = kit.way_back("focus.app", &["firefox.desktop"])
        else {
            panic!()
        };
        assert_eq!(
            (owner.as_str(), what.as_str(), before.address.as_str(), &was),
            ("apps", "focus", "0xa", &json!({"workspace":1,"minimized":null}))
        );
        assert!(kit.run("focus.app", &["firefox.desktop"]).unwrap().opened);
        assert!(kit.sys.ran("detached makase focus-new firefox 0xa,0xc"));

        // The plan is about one window, and never turns into one about another.
        let with = words(&["firefox.desktop"]);
        let deed = Deed {
            on: Some(&fox_id),
            ..Deed::of("focus.app", &with, None).unwrap()
        };
        assert_eq!(plan(&deed, &kit.sys, &kit.paths).unwrap().about.as_deref(), Some("firefox: Inbox"));
        for left in [vec![foot.as_str(), &old], vec![&foot, &fox.replace("\"pid\":7", "\"pid\":8")]] {
            kit.windows(&left);
            assert_eq!(run(&deed, &kit.sys, &kit.paths), Err(GONE.into()));
        }

        // And back again.
        kit.windows(&[&fox, &foot, &old]);
        assert_eq!(
            kit.plan("focus.app", &["firefox.desktop"]).unwrap().already.as_deref(),
            Some("Firefox is the app you are in.")
        );
        back(&what, Some(&before), &was, &kit.sys, &kit.paths).unwrap();
        assert!(kit.sys.ran("detached makase focus-new foot 0xb,0xc"));
        kit.windows(&[&fox]);
        assert_eq!(back(&what, Some(&before), &was, &kit.sys, &kit.paths), Err(GONE.into()));
        assert!(back("other", None, &was, &kit.sys, &kit.paths).is_err());
        assert!(back(&what, None, &json!({}), &kit.sys, &kit.paths).is_err());
    }

    #[test]
    fn going_back_returns_to_the_workspace() {
        let kit = Kit::new();
        kit.windows(&[]);
        kit.sys.reply("hypr j/activeworkspace", r#"{"id":1}"#).once("hypr j/activeworkspace", r#"{"id":4}"#);
        back(FOCUS, None, &json!({"workspace":1,"minimized":null}), &kit.sys, &kit.paths).unwrap();
        assert!(kit.sys.ran("hypr dispatch hl.dsp.focus({workspace=\"1\"})"));
        // `ok`, and nothing happened.
        kit.sys.reply("hypr j/activeworkspace", r#"{"id":4}"#);
        let said = back(FOCUS, None, &json!({"workspace":1,"minimized":null}), &kit.sys, &kit.paths);
        assert_eq!(said, Err("The workspace did not change.".into()));
        // The window they came from closed since. They are back all the same.
        let gone: WindowId = serde_json::from_value(json!({"address":"0xe","pid":7,"class":"foot"})).unwrap();
        kit.sys.reply("hypr j/activeworkspace", r#"{"id":1}"#).once("hypr j/activeworkspace", r#"{"id":4}"#);
        assert_eq!(back(FOCUS, Some(&gone), &json!({"workspace":1,"minimized":null}), &kit.sys, &kit.paths), Ok(()));
        assert!(!kit.sys.calls.borrow().iter().any(|call| call.contains("focus-new")));
    }

    #[test]
    fn a_minimized_window_comes_back_and_goes_again() {
        let kit = with_apps(&[], &[FIREFOX]);
        let (foot, away, there) = (a_window("0xa", "foot", "~"), on(MINIMIZED, "0xb", "firefox", "Inbox"), on("2", "0xb", "firefox", "Inbox"));
        kit.windows(&[&foot, &away]);
        let Back::Deed { was, .. } = kit.way_back("focus.app", &["firefox.desktop"]) else {
            panic!()
        };
        assert_eq!(was["minimized"]["address"], "0xb");
        // It says `ok` and stays where it is.
        assert_eq!(kit.run("focus.app", &["firefox.desktop"]), Err("The window did not move.".into()));
        kit.sys
            .once("hypr j/clients", &format!("[{foot},{away}]"))
            .reply("hypr j/clients", &format!("[{foot},{there}]"));
        kit.run("focus.app", &["firefox.desktop"]).unwrap();
        assert!(kit.sys.ran("hypr dispatch hl.dsp.window.move({workspace=\"2\",follow=true,window=\"address:0xb\"})"));
        assert!(kit.sys.ran("detached makase focus-new firefox 0xa"));

        kit.sys
            .once("hypr j/clients", &format!("[{foot},{there}]"))
            .reply("hypr j/clients", &format!("[{foot},{away}]"));
        let gone: WindowId = serde_json::from_value(json!({"address":"0xe","pid":7,"class":"foot"})).unwrap();
        back(FOCUS, Some(&gone), &was, &kit.sys, &kit.paths).unwrap();
        assert!(kit
            .sys
            .ran("hypr dispatch hl.dsp.window.move({workspace=\"special:minimized\",follow=false,window=\"address:0xb\"})"));
    }

    #[test]
    fn an_app_closes_with_all_its_windows() {
        let kit = with_apps(&[], &[FIREFOX]);
        let (foot, one, two) = (a_window("0xa", "foot", "~"), a_window("0xb", "firefox", "Inbox"), a_window("0xc", "firefox", "News"));
        kit.windows(&[&foot]);
        assert_eq!(kit.plan("close.app", &["firefox.desktop"]).unwrap().already.as_deref(), Some("Firefox is not open."));
        assert_eq!(kit.run("close.app", &["firefox.desktop"]), Err("Firefox is not open.".into()));
        kit.windows(&[&foot, &one]);
        assert_eq!(kit.plan("close.app", &["firefox.desktop"]).unwrap().about.as_deref(), Some("firefox: Inbox"));
        kit.windows(&[&foot, &one, &two]);
        let planned = kit.plan("close.app", &["firefox.desktop"]).unwrap();
        assert_eq!(planned.about.as_deref(), Some("2 windows:\nfirefox: Inbox (workspace 1)\nfirefox: News (workspace 1)"));
        assert_eq!(planned.detail.lines().count(), 2);
        assert_eq!(kit.way_back("close.app", &["firefox.desktop"]), Back::None);
        // `ok`, and one of them asks whether to save.
        kit.sys
            .once("hypr j/clients", &format!("[{foot},{one},{two}]"))
            .reply("hypr j/clients", &format!("[{foot},{two}]"));
        let said = kit.run("close.app", &["firefox.desktop"]);
        assert_eq!(said, Err("Firefox is still open. It may be asking you something.".into()));
        kit.sys
            .once("hypr j/clients", &format!("[{foot},{one},{two}]"))
            .reply("hypr j/clients", &format!("[{foot}]"));
        assert_eq!(kit.run("close.app", &["firefox.desktop"]), Ok(Done::default()));
        // A new window may get the address of one that closed.
        let new = two.replace("\"pid\":7", "\"pid\":8");
        kit.sys
            .once("hypr j/clients", &format!("[{foot},{one},{two}]"))
            .reply("hypr j/clients", &format!("[{foot},{new}]"));
        assert_eq!(kit.run("close.app", &["firefox.desktop"]), Ok(Done::default()));
        for address in ["0xb", "0xc"] {
            assert!(kit.sys.ran(&format!("hypr dispatch hl.dsp.window.close({{window=\"address:{address}\"}})")));
        }
        assert!(!kit.sys.calls.borrow().iter().any(|call| call.contains("close") && call.contains("0xa")));
    }

    #[test]
    fn requests_come_to_the_right_card() {
        let kit = with_apps(&[], &[FIREFOX, FILES, YOUTUBE]);
        for (request, card, with) in [
            ("open firefox", "open.app", "firefox.desktop"),
            ("open the terminal", "open.terminal", ""),
            ("open a private window", "open.private", ""),
            ("go to firefox", "focus.app", "firefox.desktop"),
            ("close firefox", "close.app", "firefox.desktop"),
            ("open youtube", "open.app", "YouTube.desktop"),
            ("go to github", "open.site", "https://github.com"),
            ("open my downloads folder", "open.folder", "downloads"),
            ("open the last screenshot", "open.shot", ""),
            ("open the last download", "open.download", ""),
            ("open example.com", "open.address", "https://example.com"),
            ("search the web for cheap flights", "open.search", "cheap flights"),
            ("google cheap flights", "open.search", "cheap flights"),
            ("google slack", "open.search", "slack"),
            ("google firefox", "open.search", "firefox"),
            ("google maps", "open.site", "https://maps.google.com"),
            ("look online for shoes", "open.search", "shoes"),
            ("look up online shoes", "open.search", "shoes"),
            ("web search for shoes", "open.search", "shoes"),
            ("search youtube for lofi beats", "open.videos", "lofi beats"),
            ("open spotify", "open.app", "spotify.desktop"),
        ] {
            let with: Vec<String> = [with].into_iter().filter(|with| !with.is_empty()).map(String::from).collect();
            assert_eq!(kit.read(request), (card.to_string(), with), "{request}");
        }
        assert!(phrase::all().iter().any(|phrase| phrase.card.id == "close.app"));
    }

    /// A window as its address, class and title.
    type Shown = (&'static str, &'static str, &'static str);

    /// A desktop that changes each time the window in use is read.
    struct Stage {
        rounds: Cell<u32>,
        /// The windows in a round.
        show: Box<dyn Fn(u32) -> Vec<Shown>>,
        active: RefCell<String>,
        /// What the user goes to in a round. Empty for an empty workspace.
        goes: Vec<(u32, &'static str)>,
        /// Until this round the box has the keyboard, and going to a window is
        /// `ok` and does nothing.
        boxed: u32,
        told: RefCell<Vec<(u32, String)>>,
    }

    impl Stage {
        fn new(boxed: u32, show: impl Fn(u32) -> Vec<Shown> + 'static) -> Stage {
            Stage {
                rounds: Cell::new(0),
                show: Box::new(show),
                active: RefCell::new("0xa".into()),
                goes: Vec::new(),
                boxed,
                told: RefCell::default(),
            }
        }

        fn follow(&self, classes: &[&str], instead: Option<&str>) -> Ended {
            let awaited = Awaited {
                classes: words(classes),
                before: words(&["0xa", "0xb"]),
                instead: instead.map(String::from),
                then: None,
            };
            let time = || LOOK * self.rounds.get();
            follow(&awaited, &time, &|| (), self).unwrap()
        }

        fn has(&self, address: &str) -> bool {
            *self.active.borrow() == address
        }
    }

    impl System for Stage {
        fn run(&self, _: &str, _: &[String]) -> io::Result<Output> {
            unreachable!("it only talks to Hyprland")
        }

        fn hypr(&self, request: &str) -> io::Result<String> {
            let written = |(address, class, title): &Shown| a_window(address, class, title);
            if request == "j/activewindow" {
                self.rounds.set(self.rounds.get() + 1);
                if let Some((_, to)) = self.goes.iter().find(|(round, _)| *round == self.rounds.get()) {
                    *self.active.borrow_mut() = (*to).into();
                }
                let all = (self.show)(self.rounds.get());
                return Ok(all.iter().find(|(address, ..)| self.has(address)).map_or("{}".into(), written));
            }
            let round = self.rounds.get();
            if request == "j/clients" {
                return Ok(format!("[{}]", (self.show)(round).iter().map(written).collect::<Vec<_>>().join(",")));
            }
            let address = request
                .strip_prefix("dispatch hl.dsp.focus({window=\"address:")
                .and_then(|rest| rest.strip_suffix("\"})"))
                .unwrap();
            self.told.borrow_mut().push((round, address.into()));
            if round >= self.boxed {
                *self.active.borrow_mut() = address.into();
            }
            Ok("ok".into())
        }
    }

    const OLD: [Shown; 2] = [("0xa", "foot", "~"), ("0xb", "firefox", "Inbox")];

    fn old_and(more: &[Shown]) -> Vec<Shown> {
        [&OLD, more].concat()
    }

    #[test]
    fn a_new_window_gets_the_keyboard_once_the_box_is_gone() {
        let stage = Stage::new(12, |round| old_and(if round < 4 { &[] } else { &[("0xc", "firefox", "New Tab")] }));
        assert_eq!(stage.follow(&["firefox"], None), Ended::There);
        assert!(stage.has("0xc"));
        let told = stage.told.borrow();
        assert!(told.iter().all(|(_, address)| address == "0xc") && told.first().unwrap().0 == 4, "{told:?}");
        // Once it has the keyboard it is left alone.
        assert_eq!(told.last().unwrap().0, 12);
    }

    #[test]
    fn a_splash_is_not_the_window() {
        // Without a title for as long as it likes, or with one for a moment.
        for (title, gone) in [("", 90), ("Loading", 12)] {
            let stage = Stage::new(0, move |round| {
                let splash = [("0xc", "soffice", title)];
                old_and(match round {
                    0..=2 => &[],
                    _ if round < gone => &splash,
                    _ if round < gone + 5 => &[],
                    _ => &[("0xd", "soffice", "Untitled 1")],
                })
            });
            assert_eq!(stage.follow(&["soffice"], None), Ended::There, "{title}");
            assert!(stage.has("0xd"), "{title}");
        }
    }

    #[test]
    fn a_window_of_another_class_is_taken_later() {
        let stage = Stage::new(0, |round| old_and(if round < 2 { &[] } else { &[("0xc", "strange", "Hello")] }));
        assert_eq!(stage.follow(&["app"], None), Ended::There);
        assert!(stage.has("0xc"));
        assert_eq!(*stage.told.borrow(), [(27, "0xc".to_string())]);
        // The one with the class comes first when both are there.
        let stage = Stage::new(0, |_| old_and(&[("0xc", "strange", "Hello"), ("0xd", "app", "Real")]));
        assert_eq!(stage.follow(&["app"], None), Ended::There);
        assert_eq!(*stage.told.borrow(), [(2, "0xd".to_string())]);
    }

    #[test]
    fn the_window_there_is_taken_when_no_new_one_comes() {
        let stage = Stage::new(0, |_| OLD.to_vec());
        assert_eq!(stage.follow(&["firefox"], Some("0xb")), Ended::There);
        assert_eq!(*stage.told.borrow(), [(101, "0xb".to_string())]);
        // A slow app still gets its new window.
        let stage = Stage::new(0, |round| old_and(if round < 150 { &[] } else { &[("0xc", "firefox", "New Tab")] }));
        assert_eq!(stage.follow(&["app"], None), Ended::There);
        assert!(stage.has("0xc"));
        let stage = Stage::new(0, |_| OLD.to_vec());
        assert_eq!(stage.follow(&["firefox"], None), Ended::Late);
        assert!(stage.told.borrow().is_empty());
        assert_eq!(stage.rounds.get(), 500);
    }

    #[test]
    fn focus_stops_when_the_user_moved() {
        // To another window, and to an empty workspace, before the new one came.
        for to in ["0xb", ""] {
            let stage = Stage {
                goes: vec![(5, to)],
                ..Stage::new(0, |round| old_and(if round < 9 { &[] } else { &[("0xc", "app", "New")] }))
            };
            assert_eq!(stage.follow(&["app"], None), Ended::Moved, "{to}");
            assert!(stage.has(to) && stage.told.borrow().is_empty());
        }
        // Also while the box still held the keyboard.
        let stage = Stage {
            goes: vec![(8, "0xb")],
            ..Stage::new(99, |_| old_and(&[("0xc", "app", "New")]))
        };
        assert_eq!(stage.follow(&["app"], None), Ended::Moved);
        assert!(stage.told.borrow().iter().all(|(round, _)| *round < 8));
        // A window that closed is no such move.
        let stage = Stage::new(0, |round| if round < 3 { OLD.to_vec() } else { vec![OLD[1], ("0xc", "app", "New")] });
        assert_eq!(stage.follow(&["app"], None), Ended::There);
        assert!(stage.has("0xc"));
        // The user is in the next one from then on, so going back there from the
        // new window is no move to another one either.
        let stage = Stage {
            goes: vec![(3, "0xb"), (8, "0xb")],
            ..Stage::new(0, |round| match round {
                0..=2 => OLD.to_vec(),
                3..=4 => vec![OLD[1]],
                _ => vec![OLD[1], ("0xc", "app", "New")],
            })
        };
        assert_eq!(stage.follow(&["app"], None), Ended::There);
        assert!(stage.has("0xc"));
        assert_eq!(*stage.told.borrow(), [(5, "0xc".to_string()), (8, "0xc".to_string())]);
    }

    #[test]
    fn focus_new_reads_its_words() {
        let kit = Kit::new();
        assert!(focus_new(&words(&["firefox"]), &kit.sys).is_err());
        // Hyprland is not there, so there is nothing to wait for.
        assert!(focus_new(&words(&["firefox", ""]), &kit.sys).is_err());
        // An address goes into a line of Lua only when it is one.
        kit.windows(&[&a_window("0xa", "foot", "~"), &a_window("0xa'})", "firefox", "Odd")]);
        assert!(focus_new(&words(&["firefox", "0xa"]), &kit.sys).is_err());
        assert!(!kit.sys.calls.borrow().iter().any(|call| call.contains("dispatch")));
    }

    /// Goes to the app in `MAKASE_TEST_APP`, a desktop file id, and back again.
    /// It takes the `makase` on the path for the keyboard.
    #[test]
    #[ignore = "needs a desktop where the app is open"]
    fn going_to_a_real_window_and_back() {
        let (sys, paths) = (RealSystem, Paths::from_env().unwrap());
        let with = [std::env::var("MAKASE_TEST_APP").unwrap()];
        let deed = Deed::of("focus.app", &with, None).unwrap();
        let place = || {
            let on = with_window(&sys, &paths, &with[0]);
            (
                hypr::workspace(&sys).unwrap(),
                hypr::active(&sys).unwrap().map(|window| window.id.address),
                on.workspace_name,
            )
        };
        let before = place();
        let Back::Deed { what, on, was, .. } = way_back(&deed, &sys, &paths).unwrap() else {
            panic!("no way back")
        };
        run(&deed, &sys, &paths).unwrap();
        std::thread::sleep(Duration::from_secs(1));
        println!("before {before:?}, there {:?}, was {was}", place());
        assert_ne!(place(), before);
        back(&what, on.as_ref(), &was, &sys, &paths).unwrap();
        std::thread::sleep(Duration::from_secs(1));
        println!("back {:?}", place());
        assert_eq!(place(), before);
    }

    fn with_window(sys: &dyn System, paths: &Paths, id: &str) -> Window {
        let classes = find(id, paths).unwrap().classes(sys, paths);
        hypr::windows(sys).unwrap().into_iter().find(|window| has_class(&classes, window)).unwrap()
    }

    /// The budget is 10 ms. Only a quiet computer with Linux can tell.
    #[test]
    #[ignore = "measures time"]
    fn three_hundred_files_are_read_in_time() {
        let paths = temp_paths();
        let filler = "GenericName=Something\nComment=Words about it\nKeywords=a;b;c;\n".repeat(20);
        for n in 0..300 {
            write(&paths, 0, &format!("app{n}.desktop"), &format!("Name=App {n}\nExec=app{n} %U\n{filler}"));
        }
        let mut times: Vec<Duration> = (0..50)
            .map(|_| {
                let begin = Instant::now();
                assert_eq!(Shelf::read(&paths).all().len(), 300);
                begin.elapsed()
            })
            .collect();
        times.sort();
        println!("300 files: middle {:?}, slowest {:?} of {}", times[25], times[49], times.len());
        assert!(times[25] < Duration::from_millis(10));
    }

    /// What the phrases of this table make of a request, on a desktop with a few
    /// apps. An app that is not here has its name, as it is asked for.
    fn all_open(wanted: &[(&str, &str, &str)]) {
        let calculator = ("org.gnome.Calculator.desktop", "Name=Calculator\nExec=gnome-calculator");
        let kit = with_apps(&[], &[FIREFOX, FILES, calculator]);
        for folder in ["Projects", "Music/Stems"] {
            std::fs::create_dir_all(kit.paths.home.join(folder)).unwrap();
        }
        for (request, card, with) in wanted {
            assert_eq!(
                kit.read(request),
                (card.to_string(), vec![with.to_string()].into_iter().filter(|with| !with.is_empty()).collect()),
                "{request}"
            );
        }
    }

    #[test]
    fn a_thing_is_known_by_what_it_is_for() {
        all_open(&[
            ("open the thing for sums", "open.app", "org.gnome.Calculator.desktop"),
            ("where is the app to do my sums", "open.app", "org.gnome.Calculator.desktop"),
            ("can you open the thing where i listen to music", "open.music", ""),
            ("open minecraft for the little one", "open.app", "minecraft-launcher.desktop"),
            ("open khanacademy.org for him", "open.address", "https://khanacademy.org"),
            ("play solitaire", "open.app", "org.gnome.Aisleriot.desktop"),
            ("camera test", "open.app", "org.gnome.Snapshot.desktop"),
            ("open minecarft", "open.app", "minecraft-launcher.desktop"),
            ("i closed firefox by mistake", "open.app", "firefox.desktop"),
        ]);
    }

    #[test]
    fn a_folder_is_found_by_its_name() {
        all_open(&[
            ("open the stems folder", "open.folder", "~/Music/Stems"),
            ("open my projects folder", "open.folder", "~/Projects"),
            ("open the taxes folder", "open.folder", "~/taxes"),
            ("open the folder called invoices", "open.folder", "~/invoices"),
            ("show me the holiday photos folder", "open.folder", "~/holiday photos"),
            ("open a terminal in my projects folder", "open.terminal_in", "~/Projects"),
            ("open a terminal in downloads", "open.terminal_in", "downloads"),
            ("where did my photos go", "open.folder", "pictures"),
            ("the folder with my downloads show me", "open.folder", "downloads"),
            ("opne the downlods folder", "open.folder", "downloads"),
        ]);
        let kit = Kit::new();
        let why = |with| kit.plan("open.folder", &[with]).unwrap().already;
        assert_eq!(why("~/taxes").as_deref(), Some("There is no folder called taxes in the home folder."));
        std::fs::create_dir_all(kit.paths.home.join("Projects")).unwrap();
        let start = kit.plan("open.terminal_in", &["~/Projects"]).unwrap();
        assert_eq!((start.says, start.detail.as_str()), (vec!["Projects".to_string()], "xdg-terminal-exec --dir=~/Projects"));
    }

    #[test]
    fn a_site_opens_in_a_new_window_when_it_is_asked_for() {
        all_open(&[
            ("open google scholar in a new window", "open.site_new", "https://scholar.google.com"),
            ("open google scholar in a new tab", "open.site", "https://scholar.google.com"),
            ("i would like to look at the map", "open.site", "https://maps.google.com"),
        ]);
        let plan = Kit::new().plan("open.site_new", &["https://scholar.google.com"]).unwrap();
        assert_eq!(plan.detail, "omarchy-launch-browser --new-window https://scholar.google.com");
    }

    #[test]
    fn what_to_find_is_on_the_web_or_it_is_no_search() {
        all_open(&[
            ("find me a banana bread recipe", "open.search", "a banana bread recipe"),
            ("find the recipe for the lemon cake", "open.search", "the recipe for the lemon cake"),
            ("open an online metronome", "open.search", "metronome"),
            ("open a new tab in the browser", "open.browser", ""),
            ("find firefox", "focus.app", "firefox.desktop"),
            ("put netflix on for grandma", "open.site", "https://netflix.com"),
            ("youtube open", "open.site", "https://youtube.com"),
        ]);
        let kit = Kit::new();
        let why = |card, with| kit.plan(card, &[with]).unwrap().already.is_some();
        for no in [
            "a file called taxes",
            "the rota pdf",
            "anything called kick_final",
            "the recipe i saved last week",
            "the essay i just finished",
            "my window",
            "the firefox window",
            "my phone",
            "it",
            "the notes and open them",
            "to see where the hospital is map",
        ] {
            assert!(why("open.search", no), "{no}");
        }
        for yes in [
            "a banana bread recipe",
            "pdf from word",
            "a receipt template",
            "cheap flights to rome",
            "the best mouse for games",
            "my chemical romance",
            "the best mouse",
            "install windows",
            "wonderwall guitar tabs",
        ] {
            assert!(!why("open.search", yes), "{yes}");
        }
        for no in ["away now homework", "is so slow", "open"] {
            assert!(why("open.videos", no), "{no}");
        }
        assert!(!why("open.videos", "is water wet"));
    }

    #[test]
    fn what_somebody_keeps_is_for_the_file_manager() {
        for yes in [
            "the letter from the bank",
            "my tax file",
            "my cv",
            "the essay i wrote",
            "that pdf about owls",
            "the folder with my lessons",
            "a file called recipes",
            "the presentation from last week",
            "the recipe i saved",
            "the q3 budget",
        ] {
            assert!(is_kept(&yes.split(' ').collect::<Vec<_>>()), "{yes}");
        }
        for no in [
            "the file manager",
            "a pdf reader",
            "a letter template",
            "the page in the document",
            "the report and send it",
            "the third attachment in the last mail",
            "cheap flights",
            "the restaurant",
            "a new document",
            "the document tab",
            "the song i had",
            "the folder with my downloads the samples",
            "my documents folder on workspace 3",
            "the spreadsheet somewhere find it",
        ] {
            assert!(!is_kept(&no.split(' ').collect::<Vec<_>>()), "{no}");
        }
        all_open(&[
            ("find the presentation from last week", "open.look", "the presentation from last week"),
            ("open the folder with my lessons", "open.look", "the folder with my lessons"),
            ("open my documents", "open.folder", "documents"),
            ("where is my tax file", "open.look", "my tax file"),
            ("find the pdf i downloaded this morning", "open.download", ""),
            ("open the usb stick", "open.files", ""),
            ("files", "open.files", ""),
            ("open the thing that shows what is using my computer up", "open.activity", ""),
            ("i need somewhere to type a quick note", "open.editor", ""),
            ("look for cheap flights to lisbon", "open.search", "cheap flights to lisbon"),
            ("i need the internet", "open.browser", ""),
        ]);
        let plan = Kit::new().plan("open.look", &["my tax file"]).unwrap();
        assert_eq!(plan.about.as_deref(), Some("Makase cannot search for files. The file manager can."));
    }

    #[test]
    fn one_thing_with_a_sentence_around_it_opens() {
        let kit = with_four();
        for (request, order) in [
            ("where did my spotify go, bring it back up", "focus.app spotify.desktop"),
            ("i lost the browser somewhere, bring it back", "focus.app firefox.desktop"),
            ("spotify has vanished, get it back", "focus.app spotify.desktop"),
            ("i've lost the spreadsheet somewhere, find it", "focus.app libreoffice-calc.desktop"),
            ("how do i make pancakes, google it", "open.search how do i make pancakes"),
            ("find youtube", "open.site https://youtube.com"),
            ("open a blank document", "open.app libreoffice-writer.desktop"),
            ("where's the calculator, i had it open", "open.app org.gnome.Calculator.desktop"),
            ("where are my photos, i had them yesterday", "open.folder pictures"),
            ("open my bank, rabobank.nl", "open.address https://rabobank.nl"),
            ("get me to the page of the tax office, belastingdienst.nl", "open.address https://belastingdienst.nl"),
            ("open my documents, the folder with the bills in it", "open.folder documents"),
            ("what is the capital of australia, look it up", "open.search what is the capital of australia"),
            ("open a guitar tuner in the browser", "open.search guitar tuner"),
            ("show me cat videos", "open.videos cat videos"),
            ("i want to have spotify on here", "open.app spotify.desktop"),
            ("where tf is my spotify window", "focus.app spotify.desktop"),
            ("bring up the calculator", "open.app org.gnome.Calculator.desktop"),
        ] {
            assert_eq!(done(&kit, request), [order], "{request}");
        }
        assert_eq!(
            done(&kit, "morning, get firefox up and put my notes next to it"),
            ["app.here firefox.desktop", "open.app obsidian.desktop"]
        );
        for no in ["where is firefox, close it", "open the mail from anna at anna.nl", "where is my terminal, i had it open"] {
            assert!(done(&kit, no).iter().all(|one| !one.starts_with("open.")), "{no}");
        }
    }
}

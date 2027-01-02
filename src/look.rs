//! Looks that depend on what this desktop has: a dark theme, a light one, one of
//! a color, a step of text size, the two ways to keep a dock. And the ones that
//! take two settings, such as wider gaps.

use crate::action::Action;
use crate::cards::Here;
use crate::journal::{self, Undo};
use crate::settings;
use crate::system::{words, Paths, System};
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Dark,
    Light,
    AnyTheme,
    /// The one before Makase changed it.
    LastTheme,
    /// A theme people call by this color.
    Colored(Hue),
    TextBigger,
    TextSmaller,
    /// The size that things had before it was changed last.
    UsualSize,
    /// The same for the scale of the screen alone.
    UsualScale,
    GapsWider,
    GapsNarrower,
    GapsHalf,
    GapsDouble,
    /// Omarchy 4.6 has more ways to show a dock than the switch of 4.5.
    DockShown,
    DockHidden,
    DockOff,
}

/// The colors people ask for a theme by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hue {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Pink,
    Brown,
    Black,
    Gray,
}

/// What people call the themes of Omarchy by, as the accent does not tell. The
/// one of Gruvbox is blue, and nobody would say so.
const CALLED: &[(&str, &[Hue])] = &[
    ("catppuccin", &[Hue::Purple, Hue::Blue, Hue::Pink]),
    ("catppuccin-latte", &[Hue::Purple, Hue::Blue, Hue::Pink]),
    ("ethereal", &[Hue::Blue, Hue::Purple]),
    ("everforest", &[Hue::Green]),
    ("flexoki-light", &[Hue::Yellow, Hue::Brown]),
    ("gruvbox", &[Hue::Orange, Hue::Brown, Hue::Yellow]),
    ("hackerman", &[Hue::Green]),
    ("kanagawa", &[Hue::Blue, Hue::Purple]),
    ("matte-black", &[Hue::Black, Hue::Gray, Hue::Red]),
    ("miasma", &[Hue::Green, Hue::Brown]),
    ("nord", &[Hue::Blue, Hue::Gray]),
    ("osaka-jade", &[Hue::Green]),
    ("ristretto", &[Hue::Brown, Hue::Red, Hue::Orange]),
    ("rose-pine", &[Hue::Pink, Hue::Purple]),
    ("tokyo-night", &[Hue::Blue, Hue::Purple]),
    ("vantablack", &[Hue::Black]),
    ("white", &[Hue::Gray]),
];

/// The sizes `omarchy display text size` takes. One step is 1.
pub const SIZES: std::ops::RangeInclusive<i64> = 9..=20;

/// The actions here, or why not. The reason is a sentence for the user.
pub fn resolve(pick: Pick, here: &Here) -> Result<Vec<Action>, String> {
    let argv = match pick {
        Pick::Dark => set_theme(theme(Mode::Dark, here)?),
        Pick::Light => set_theme(theme(Mode::Light, here)?),
        Pick::LastTheme => {
            changed_back(here, &[&["theme", "set"]]).ok_or("Makase has not changed the theme, so it does not know the one before. To pick one, type: show me the themes")?
        }
        Pick::AnyTheme => set_theme(any_theme(here)?),
        Pick::Colored(hue) => set_theme(colored(hue, here)?),
        Pick::GapsWider => return Ok(gaps("up")),
        Pick::GapsNarrower => return Ok(gaps("down")),
        Pick::GapsHalf => return Ok(gaps("down 50%")),
        Pick::GapsDouble => return Ok(gaps("up 100%")),
        Pick::TextBigger => text_size(1, here)?,
        Pick::TextSmaller => text_size(-1, here)?,
        Pick::UsualSize => usual_size(here)?,
        Pick::UsualScale => changed_back(here, &[SCALE]).ok_or("Makase has not changed the scale. To set one, type \"scale\" and a number from 1 to 4.")?,
        Pick::DockShown => dock(true, here),
        Pick::DockHidden => dock(false, here),
        Pick::DockOff if here.catalog.supports(&["dock", "visibility"]) => words(&["dock", "visibility", "off"]),
        Pick::DockOff => return Err(crate::fit::NO_DOCK_OFF.into()),
    };
    Ok(vec![Action::Cmd { argv }])
}

/// The value of a wish such as `half`, as a percentage of what the sound or the
/// light of the screen has now. A number stays as it is.
pub fn level(card: &str, value: &str, here: &Here) -> Result<String, String> {
    let (times, by) = match value {
        "half" => (1, 2),
        "third" => (1, 3),
        "quarter" => (1, 4),
        "double" => (2, 1),
        "more" => (3, 2),
        _ => return Ok(value.into()),
    };
    let now = level_now(card, here)?;
    // Half of 1 rounds up, so the screen never goes dark.
    Ok(((now * times + by / 2) / by).clamp(i64::from(!card.starts_with("sound.")), 100).to_string())
}

/// How loud or how bright it is now, in percent.
pub fn level_now(card: &str, here: &Here) -> Result<i64, String> {
    let is_sound = card.starts_with("sound.");
    let now = if is_sound {
        settings::find("audio.volume").and_then(|volume| settings::now(volume, here.sys, here.paths))
    } else {
        let out = here.sys.ask("omarchy", &words(&["brightness", "display"])).ok().filter(|out| out.ok);
        out.map(|out| out.stdout.trim().to_string())
    };
    now.and_then(|now| now.trim_end_matches('%').parse().ok())
        .ok_or(format!("Makase could not read how {} it is now.", if is_sound { "loud" } else { "bright" }))
}

fn set_theme(name: &str) -> Vec<String> {
    words(&["theme", "set", name])
}

/// Both the gaps between windows and the one at the edge of the screen.
fn gaps(to: &str) -> Vec<Action> {
    let set = |key: &str| Action::Set { key: key.into(), to: to.into() };
    vec![set("general.gaps_in"), set("general.gaps_out")]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Dark,
    Light,
}

/// The theme to use for "go dark". One that is dark stays.
fn theme<'a>(wanted: Mode, here: &Here<'a>) -> Result<&'a str, String> {
    let (word, first) = match wanted {
        Mode::Dark => ("dark", "tokyo-night"),
        Mode::Light => ("light", "catppuccin-latte"),
    };
    let fits = |folder: &str| mode_of(folder, here.paths) == Some(wanted);
    let now = theme_now(here.paths).filter(|now| mode_now(now, here.paths) == Some(wanted));
    if let Some(now) = now.as_deref() {
        let name = installed(now, here).unwrap_or(now);
        return Err(format!("{name} is a {word} theme already."));
    }
    let used = used_before(here.paths);
    let known = used
        .iter()
        .map(String::as_str)
        .chain([first])
        .find(|folder| fits(folder) && installed(folder, here).is_some());
    let any = || here.lists.themes.iter().map(String::as_str).find(|name| fits(&folder_of(name)));
    known
        .and_then(|folder| installed(folder, here))
        .or_else(any)
        .ok_or(format!("There is no {word} theme on this computer."))
}

/// The name of a theme's folder. `Tokyo Night` is in `tokyo-night`.
fn folder_of(name: &str) -> String {
    name.trim().to_lowercase().replace(' ', "-")
}

/// How Omarchy lists the theme in this folder, if it does.
fn installed<'a>(folder: &str, here: &Here<'a>) -> Option<&'a str> {
    here.lists.themes.iter().map(String::as_str).find(|name| folder_of(name) == folder)
}

/// The folder of the theme in use.
fn theme_now(paths: &Paths) -> Option<String> {
    let name = std::fs::read_to_string(paths.omarchy_state.join("current/theme.name")).ok()?;
    Some(folder_of(&name)).filter(|name| !name.is_empty())
}

/// The themes Makase took down and that nobody put back, the last one first.
/// What undoes a change of theme names the one before it.
fn used_before(paths: &Paths) -> Vec<String> {
    let changes = journal::changes(paths);
    let undo = changes.iter().rev().flat_map(|entry| entry.undo.iter().rev());
    let theme = |undo: &Undo| match undo {
        Undo::Run { argv } => match argv.as_slice() {
            [theme, set, name] if theme == "theme" && set == "set" => Some(folder_of(name)),
            _ => None,
        },
        _ => None,
    };
    undo.filter_map(theme).collect()
}

/// Where the files of this theme may be. Omarchy lays those of the user over
/// its own, one by one, so a file counts where it is found first.
fn theme_dirs(folder: &str, paths: &Paths) -> Vec<PathBuf> {
    let roots = paths.shells.iter().filter_map(|shell| shell.parent());
    let dir = |root: &Path| root.join("themes").join(folder);
    // Of the places Omarchy may be in, only one is in use.
    let stock = roots.map(dir).find(|dir| dir.is_dir());
    [dir(&paths.omarchy_dir)].into_iter().chain(stock).collect()
}

/// The mode of the theme in use. Omarchy keeps what it made of its files, and
/// takes a theme that tells nothing for dark.
fn mode_now(folder: &str, paths: &Paths) -> Option<Mode> {
    let made = [paths.omarchy_state.join("current/theme")];
    if made[0].join("colors.toml").is_file() {
        return mode_in(&made).or(Some(Mode::Dark));
    }
    mode_of(folder, paths)
}

/// Whether the theme in use is a dark one.
pub fn is_dark(paths: &Paths) -> Option<bool> {
    Some(mode_now(&theme_now(paths)?, paths)? == Mode::Dark)
}

fn mode_of(folder: &str, paths: &Paths) -> Option<Mode> {
    // The name may come from the journal, and it goes into a path.
    if folder.is_empty() || folder.starts_with('.') || folder.contains('/') {
        return None;
    }
    mode_in(&theme_dirs(folder, paths))
}

/// Whether a theme is dark or light, in the order Omarchy goes by: the theme
/// says so, or it has a file named `light.mode`, or its background tells.
fn mode_in(dirs: &[PathBuf]) -> Option<Mode> {
    let colors = dirs.iter().find_map(|dir| std::fs::read_to_string(dir.join("colors.toml")).ok()).unwrap_or_default();
    let first = |keys: &[&str]| keys.iter().find_map(|key| text_of(&colors, key));
    match first(&["mode", "theme_type"]) {
        Some("light") => return Some(Mode::Light),
        // Omarchy takes any other word for dark.
        Some(_) => return Some(Mode::Dark),
        None => {}
    }
    if dirs.iter().any(|dir| dir.join("light.mode").is_file()) {
        return Some(Mode::Light);
    }
    // The other two are names from older themes.
    let sum: u32 = rgb(first(&["background", "bg", "color0"])?)?.iter().sum();
    Some(if sum > 3 * 255 / 2 { Mode::Light } else { Mode::Dark })
}

/// The text a `colors.toml` gives `key`, read as `omarchy-theme-color` does:
/// in either kind of quotes or in none, and the last line counts.
fn text_of<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    const QUOTES: [char; 2] = ['"', '\''];
    let value = text.lines().rev().find_map(|line| {
        let (name, value) = line.split_once('=')?;
        let is_it = name.chars().filter(|c| *c != ' ' && !QUOTES.contains(c)).eq(key.chars());
        is_it.then(|| match value.split_once(QUOTES) {
            Some((_, rest)) => rest.split(QUOTES).next().unwrap_or_default(),
            None => value.trim(),
        })
    });
    value.filter(|value| !value.is_empty())
}

/// Any theme but the one in use.
fn any_theme<'a>(here: &Here<'a>) -> Result<&'a str, String> {
    let now = theme_now(here.paths);
    let others: Vec<&str> = here.lists.themes.iter().map(String::as_str).filter(|name| Some(folder_of(name)) != now).collect();
    if others.is_empty() {
        return Err("There is no other theme on this computer.".into());
    }
    // Each of these starts from a number nobody can guess.
    let number = std::collections::hash_map::RandomState::new().build_hasher().finish();
    Ok(others[(number % others.len() as u64) as usize])
}

/// A theme of this color, and not the one in use. One that is as dark or as light
/// as the one in use comes first, then one that is best known for the color.
fn colored<'a>(hue: Hue, here: &Here<'a>) -> Result<&'a str, String> {
    let word = format!("{hue:?}").to_lowercase();
    let now = theme_now(here.paths);
    let mode = now.as_deref().and_then(|now| mode_now(now, here.paths));
    let rank = |name: &str| {
        let folder = folder_of(name);
        let called = CALLED.iter().find(|(theme, _)| *theme == folder);
        // Where nobody said what a theme is called by, its accent tells.
        let at = match called {
            Some((_, hues)) => hues.iter().position(|one| *one == hue)?,
            None => (accent(&folder, here.paths)? == hue).then_some(1)?,
        };
        Some((mode_of(&folder, here.paths) != mode, at))
    };
    let (mut best, mut is_on) = (None, None);
    for name in here.lists.themes.iter().map(String::as_str) {
        let Some(rank) = rank(name) else { continue };
        if Some(folder_of(name)) == now {
            is_on = Some(name);
        } else if best.is_none_or(|(before, _)| rank < before) {
            best = Some((rank, name));
        }
    }
    match (best, is_on) {
        (Some((_, name)), _) => Ok(name),
        (None, Some(name)) => Err(format!("{name} is the only {word} theme on this computer.")),
        (None, None) => Err(format!("No theme on this computer is {word}. To see them all, type: themes")),
    }
}

/// The color of a theme's accent.
fn accent(folder: &str, paths: &Paths) -> Option<Hue> {
    if folder.is_empty() || folder.starts_with('.') || folder.contains('/') {
        return None;
    }
    let colors = theme_dirs(folder, paths).iter().find_map(|dir| std::fs::read_to_string(dir.join("colors.toml")).ok())?;
    hue_of(rgb(text_of(&colors, "accent")?)?)
}

/// What a color is called. `None` for one that is nearly gray.
fn hue_of(parts: [u32; 3]) -> Option<Hue> {
    let [red, green, blue] = parts.map(f64::from);
    let (most, least) = (red.max(green).max(blue), red.min(green).min(blue));
    let spread = most - least;
    if spread < 0.15 * most || most < 40.0 {
        return None;
    }
    let angle = if most == red {
        (green - blue) / spread * 60.0
    } else if most == green {
        (blue - red) / spread * 60.0 + 120.0
    } else {
        (red - green) / spread * 60.0 + 240.0
    };
    Some(match angle.rem_euclid(360.0) as u32 {
        15..=39 if most < 160.0 => Hue::Brown,
        15..=39 => Hue::Orange,
        40..=69 => Hue::Yellow,
        70..=169 => Hue::Green,
        170..=254 => Hue::Blue,
        255..=299 => Hue::Purple,
        300..=344 => Hue::Pink,
        _ => Hue::Red,
    })
}

/// `#1a1b26` in its three parts.
fn rgb(text: &str) -> Option<[u32; 3]> {
    let hex = text.strip_prefix('#').filter(|hex| hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))?;
    let part = |at: usize| u32::from_str_radix(&hex[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

const TEXT: &[&str] = &["display", "text", "size"];
const SCALE: &[&str] = &["hyprland", "monitor", "scaling"];

/// What takes back the last change that one of these commands made.
pub fn changed_back(here: &Here, commands: &[&[&str]]) -> Option<Vec<String>> {
    let changes = journal::changes(here.paths);
    let mut undo = changes.iter().rev().flat_map(|entry| entry.undo.iter().rev());
    undo.find_map(|undo| match undo {
        Undo::Run { argv } => commands.iter().any(|command| argv.starts_with(&words(command))).then(|| argv.clone()),
        _ => None,
    })
}

/// What puts the size of things back. The last change of it tells whether that
/// was the letters or all of the screen. Without one, only the letters have a
/// size that is the usual one everywhere.
fn usual_size(here: &Here) -> Result<Vec<String>, String> {
    if let Some(argv) = changed_back(here, &[TEXT, SCALE]) {
        return Ok(argv);
    }
    match text_now(here) {
        Some(now) if now != USUAL => Ok(words(&["display", "text", "size", "reset"])),
        _ => Err("Makase has changed no size, and the text has its usual one. For the size of everything, type \"scale\" and a number from 1 to 4.".into()),
    }
}

/// The size of the letters when nobody set one.
const USUAL: i64 = 12;

/// How big the letters are now.
pub fn text_now(here: &Here) -> Option<i64> {
    size_kept(here.paths).or_else(|| size_now(here.sys))
}

fn text_size(step: i64, here: &Here) -> Result<Vec<String>, String> {
    let now = text_now(here).ok_or("Makase could not read how big the text is.")?;
    let size = now + step;
    if !SIZES.contains(&size) {
        return Err(format!("The text is as {} as it gets.", if step > 0 { "big" } else { "small" }));
    }
    Ok(words(&["display", "text", "size", &size.to_string()]))
}

/// The size from the file that `omarchy display text size` keeps it in. The
/// command itself takes 100 ms, as it asks the terminal and GTK for theirs too.
/// An Omarchy whose command has other words for it may keep it elsewhere.
fn size_kept(paths: &Paths) -> Option<i64> {
    let command = paths.bins().find_map(|bin| std::fs::read_to_string(bin.join("omarchy-display-text-size")).ok())?;
    if !["shell.toml", "[font]", "base-size", "12 (default)"].iter().all(|word| command.contains(word)) {
        return None;
    }
    let text = match std::fs::read_to_string(paths.omarchy_dir.join("shell.toml")) {
        Ok(text) => text,
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Some(USUAL),
        Err(_) => return None,
    };
    let mut is_font = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            is_font = line.split_whitespace().next() == Some("[font]");
        } else if let Some((_, value)) = line.split_once('=').filter(|(name, _)| is_font && name.trim() == "base-size") {
            return value.split('#').next()?.trim().parse().ok();
        }
    }
    Some(USUAL)
}

/// From a first line such as `text size: 12 (default) px`.
fn size_now(sys: &dyn System) -> Option<i64> {
    let out = sys.ask("omarchy", &words(&["display", "text", "size"])).ok().filter(|out| out.ok)?;
    let said = out.stdout.lines().next()?.trim().strip_prefix("text size:")?;
    said.split_whitespace().next()?.trim_end_matches("px").parse().ok()
}

/// Omarchy 4.5 only hides the dock or not. In 4.6 that switch is gone, and
/// what stands for it when off hides the dock once a window is open.
fn dock(shown: bool, here: &Here) -> Vec<String> {
    match (here.catalog.supports(&["dock", "visibility"]), shown) {
        (true, true) => words(&["dock", "visibility", "always"]),
        (true, false) => words(&["dock", "visibility", "hidden"]),
        (false, true) => words(&["dock", "autohide", "off"]),
        (false, false) => words(&["dock", "autohide", "on"]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;
    use crate::catalog::Catalog;
    use crate::journal::Entry;

    /// A desktop with these themes of Omarchy's own, and one of them in use.
    fn desktop(themes: &[(&str, &str)], now: &str) -> Kit {
        let mut kit = Kit::new();
        kit.lists.themes = themes.iter().map(|(name, _)| name.to_string()).collect();
        let root = kit.paths.shells[0].parent().unwrap().to_path_buf();
        for (name, colors) in themes {
            add(&root, name, colors);
        }
        std::fs::create_dir_all(kit.paths.omarchy_state.join("current")).unwrap();
        std::fs::write(kit.paths.omarchy_state.join("current/theme.name"), format!("{}\n", folder_of(now))).unwrap();
        kit
    }

    fn add(root: &Path, name: &str, colors: &str) {
        let dir = root.join("themes").join(folder_of(name));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("colors.toml"), colors).unwrap();
    }

    const DARK: &str = "mode = \"dark\"\nbackground = \"#1a1b26\"\n";
    const LIGHT: &str = "mode = \"light\"\nbackground = \"#eff1f5\"\n";
    const STOCK: &[(&str, &str)] = &[("Catppuccin Latte", LIGHT), ("Gruvbox", DARK), ("Nord", DARK), ("Tokyo Night", DARK), ("White", LIGHT)];

    fn picked(pick: Pick, kit: &Kit) -> String {
        match resolve(pick, &kit.here()) {
            Ok(actions) => match actions.as_slice() {
                [Action::Cmd { argv }] => argv.join(" "),
                other => panic!("{other:?}"),
            },
            Err(why) => why,
        }
    }

    /// Notes that Makase changed the theme from `before` to another one.
    fn changed_from(before: &str, id: &str, kit: &Kit) {
        took_down(set_theme(before), id, kit);
    }

    /// A change that this command takes back.
    fn took_down(argv: Vec<String>, id: &str, kit: &Kit) {
        let entry = Entry {
            id: id.into(),
            at: 1,
            summary: "Use a light theme".into(),
            undo: vec![Undo::Run { argv }],
            back: Vec::new(),
            setup: false,
            window: None,
            did: Vec::new(),
            failed: 0,
            became: None,
            held: Vec::new(),
        };
        journal::record_applied(&kit.paths, entry, &[]).unwrap();
    }

    #[test]
    fn the_size_goes_back_to_what_it_was_before() {
        let kit = desktop(STOCK, "Nord");
        kit.sys.reply("omarchy display text size", "text size: 15 px\n");
        // Nobody knows the scale of this screen, and the letters have a usual size.
        assert!(picked(Pick::UsualScale, &kit).starts_with("Makase has not changed the scale."));
        assert_eq!(picked(Pick::UsualSize, &kit), "display text size reset");
        took_down(words(&["hyprland", "monitor", "scaling", "1.25"]), "a1", &kit);
        assert_eq!(picked(Pick::UsualSize, &kit), "hyprland monitor scaling 1.25");
        took_down(words(&["display", "text", "size", "13"]), "a2", &kit);
        assert_eq!(picked(Pick::UsualSize, &kit), "display text size 13");
        assert_eq!(picked(Pick::UsualScale, &kit), "hyprland monitor scaling 1.25");
        let kit = desktop(STOCK, "Nord");
        kit.sys.reply("omarchy display text size", "text size: 12 (default) px\n");
        assert!(picked(Pick::UsualSize, &kit).starts_with("Makase has changed no size"));
    }

    #[test]
    fn half_is_half_of_what_it_is_now() {
        let kit = Kit::new();
        kit.sys.reply("wpctl get-volume @DEFAULT_AUDIO_SINK@", "Volume: 0.65\n");
        kit.sys.reply("omarchy brightness display", "60%\n");
        let of = |card: &str, value: &str| level(card, value, &kit.here());
        assert_eq!(of("sound.set", "half"), Ok("33".into()));
        assert_eq!(of("sound.set", "double"), Ok("100".into()));
        assert_eq!(of("light.set", "half"), Ok("30".into()));
        assert_eq!(of("light.set", "quarter"), Ok("15".into()));
        assert_eq!(of("light.set", "40"), Ok("40".into()));
        // A screen that does not tell its light.
        let kit = Kit::new();
        assert!(level("light.set", "half", &kit.here()).is_err());
    }

    #[test]
    fn dark_keeps_a_dark_theme() {
        let kit = desktop(STOCK, "Nord");
        changed_from("Gruvbox", "a1", &kit);
        assert_eq!(picked(Pick::Dark, &kit), "Nord is a dark theme already.");
        assert_eq!(picked(Pick::Light, &kit), "theme set Catppuccin Latte");
        let kit = desktop(STOCK, "White");
        assert_eq!(picked(Pick::Light, &kit), "White is a light theme already.");
    }

    #[test]
    fn dark_takes_the_last_dark_one() {
        let kit = desktop(STOCK, "White");
        assert_eq!(picked(Pick::Dark, &kit), "theme set Tokyo Night");
        changed_from("Nord", "a1", &kit);
        changed_from("Gruvbox", "a2", &kit);
        changed_from("Catppuccin Latte", "a3", &kit);
        assert_eq!(picked(Pick::Dark, &kit), "theme set Gruvbox");
        // One that was undone was not in use last, and one that is gone is no choice.
        journal::record_undone(&kit.paths, "a2").unwrap();
        assert_eq!(picked(Pick::Dark, &kit), "theme set Nord");
        changed_from("Ristretto", "a4", &kit);
        changed_from("../../etc", "a5", &kit);
        assert_eq!(picked(Pick::Dark, &kit), "theme set Nord");
    }

    #[test]
    fn a_color_takes_a_theme_people_call_by_it() {
        let accent = |hex: &str| format!("{DARK}accent = \"{hex}\"\n");
        let (own, gray) = (accent("#e040c0"), accent("#8d8d8d"));
        let themes = &[STOCK, &[("Everforest", DARK), ("Bubblegum", &own), ("Fog", &gray)]].concat();
        let kit = desktop(themes, "Nord");
        assert_eq!(picked(Pick::Colored(Hue::Green), &kit), "theme set Everforest");
        assert_eq!(picked(Pick::Colored(Hue::Orange), &kit), "theme set Gruvbox");
        // One that Makase has never heard of goes by its accent.
        assert_eq!(picked(Pick::Colored(Hue::Pink), &kit), "theme set Bubblegum");
        // Nord is blue, and somebody who has it wants another one.
        assert_eq!(picked(Pick::Colored(Hue::Blue), &kit), "theme set Tokyo Night");
        let light = desktop(themes, "White");
        assert_eq!(picked(Pick::Colored(Hue::Blue), &light), "theme set Catppuccin Latte");
        assert_eq!(picked(Pick::Colored(Hue::Black), &kit), "No theme on this computer is black. To see them all, type: themes");
        let kit = desktop(themes, "Everforest");
        assert_eq!(picked(Pick::Colored(Hue::Green), &kit), "Everforest is the only green theme on this computer.");
    }

    #[test]
    fn a_color_has_the_name_people_give_it() {
        for (hex, hue) in [
            ("#7aa2f7", Some(Hue::Blue)),
            ("#82fb9c", Some(Hue::Green)),
            ("#e68e0d", Some(Hue::Orange)),
            ("#f7768e", Some(Hue::Red)),
            ("#bb9af7", Some(Hue::Purple)),
            ("#f5c2e7", Some(Hue::Pink)),
            ("#f9e2af", Some(Hue::Yellow)),
            ("#8d8d8d", None),
        ] {
            assert_eq!(hue_of(rgb(hex).unwrap()), hue, "{hex}");
        }
        assert_eq!(rgb("#12"), None);
    }

    #[test]
    fn without_the_usual_one_the_first_that_fits_is_taken() {
        let kit = desktop(&[("Lupine", LIGHT), ("Nord", DARK), ("Ristretto", DARK)], "Lupine");
        assert_eq!(picked(Pick::Dark, &kit), "theme set Nord");
        let kit = desktop(&[("Lupine", LIGHT), ("White", LIGHT)], "Lupine");
        assert_eq!(picked(Pick::Dark, &kit), "There is no dark theme on this computer.");
    }

    #[test]
    fn a_theme_without_a_word_on_it_is_told_by_its_background() {
        let kit = desktop(
            &[("Paper", "background = \"#ffffff\"\n"), ("Ink", "mode_of_old = \"light\"\nbackground = \"#101010\"\n")],
            "Ink",
        );
        assert_eq!(picked(Pick::Light, &kit), "theme set Paper");
        assert_eq!(picked(Pick::Dark, &kit), "Ink is a dark theme already.");
        let root = kit.paths.shells[0].parent().unwrap().to_path_buf();
        for (colors, wanted) in [
            ("theme_type = \"light\"\nbackground = \"#000000\"", Some(Mode::Light)),
            ("background = \"#808080\"", Some(Mode::Light)),
            ("background = \"#7f7f7f\"", Some(Mode::Dark)),
            ("background = \"#\u{e9}\u{e9}\u{e9}\"", None),
            ("background = \"white\"", None),
            ("background = \"#+f+f+f\"", None),
            ("", None),
            // The ways to write one that Omarchy takes.
            ("mode = 'light'\nbackground = '#000000'", Some(Mode::Light)),
            ("mode = light\nbackground = \"#000000\"", Some(Mode::Light)),
            ("  \"mode\"=\"light\" # by day\nbackground = \"#000000\"", Some(Mode::Light)),
            ("mode = \"dark\"\nmode = \"light\"", Some(Mode::Light)),
            ("mode = \"\"\ntheme_type = \"light\"", Some(Mode::Light)),
            ("mode = \"night\"\nbackground = \"#ffffff\"", Some(Mode::Dark)),
            ("# mode = \"light\"\nbackground = #101010", Some(Mode::Dark)),
            ("bg = \"#ffffff\"", Some(Mode::Light)),
            ("color0 = \"#101010\"", Some(Mode::Dark)),
        ] {
            add(&root, "Odd", colors);
            assert_eq!(mode_of("odd", &kit.paths), wanted, "{colors}");
        }
        std::fs::write(root.join("themes/odd/light.mode"), "").unwrap();
        assert_eq!(mode_of("odd", &kit.paths), Some(Mode::Light));
        add(&root, "Odd", "");
        assert_eq!(mode_of("odd", &kit.paths), Some(Mode::Light));
        // The user's own file of that name is the one in use.
        add(&kit.paths.omarchy_dir, "Odd", DARK);
        assert_eq!(mode_of("odd", &kit.paths), Some(Mode::Dark));
    }

    /// What Omarchy made of the theme it set.
    fn made(colors: &str, kit: &Kit) {
        let dir = kit.paths.omarchy_state.join("current/theme");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("colors.toml"), colors).unwrap();
    }

    #[test]
    fn what_omarchy_made_of_the_theme_tells_how_it_is() {
        // Its own folder tells nothing, such as that of an old theme with
        // colors for a terminal only.
        let kit = desktop(&[("Catppuccin Latte", LIGHT), ("Old", ""), ("Tokyo Night", DARK)], "Old");
        for (colors, dark, light) in [
            (DARK, "Old is a dark theme already.", "theme set Catppuccin Latte"),
            ("background = \"#101010\"", "Old is a dark theme already.", "theme set Catppuccin Latte"),
            (LIGHT, "theme set Tokyo Night", "Old is a light theme already."),
            // Omarchy takes it for dark.
            ("accent = \"#ffffff\"", "Old is a dark theme already.", "theme set Catppuccin Latte"),
        ] {
            made(colors, &kit);
            assert_eq!((picked(Pick::Dark, &kit).as_str(), picked(Pick::Light, &kit).as_str()), (dark, light), "{colors}");
        }
    }

    #[test]
    fn a_folder_of_the_user_lies_over_the_one_of_omarchy() {
        for now in ["Nord", "White"] {
            let kit = desktop(&[("Nord", DARK), ("White", LIGHT)], now);
            for name in ["nord", "white"] {
                std::fs::create_dir_all(kit.paths.omarchy_dir.join("themes").join(name).join("backgrounds")).unwrap();
            }
            let dark = if now == "Nord" { "Nord is a dark theme already." } else { "theme set Nord" };
            assert_eq!(picked(Pick::Dark, &kit), dark);
        }
    }

    #[test]
    fn any_theme_is_another_one() {
        let kit = desktop(STOCK, "Nord");
        let mut seen: Vec<String> = (0..200).map(|_| picked(Pick::AnyTheme, &kit)).collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen, ["theme set Catppuccin Latte", "theme set Gruvbox", "theme set Tokyo Night", "theme set White"]);
        assert_eq!(picked(Pick::AnyTheme, &desktop(&[("Nord", DARK)], "Nord")), "There is no other theme on this computer.");
    }

    #[test]
    fn text_grows_by_one_until_it_cannot() {
        let kit = Kit::new();
        for (said, bigger, smaller) in [
            ("text size: 12 px\nGTK factor: 1.0\n", "display text size 13", "display text size 11"),
            ("text size: 12 (default) px\n", "display text size 13", "display text size 11"),
            ("text size: 20 px\n", "The text is as big as it gets.", "display text size 19"),
            ("text size: 9 px\n", "display text size 10", "The text is as small as it gets."),
            (
                "something else\n",
                "Makase could not read how big the text is.",
                "Makase could not read how big the text is.",
            ),
        ] {
            kit.sys.reply("omarchy display text size", said);
            assert_eq!((picked(Pick::TextBigger, &kit).as_str(), picked(Pick::TextSmaller, &kit).as_str()), (bigger, smaller));
        }
    }

    #[test]
    fn the_size_comes_from_the_file_where_the_command_keeps_it() {
        let mut kit = Kit::new();
        let share = kit.paths.menus[0].with_file_name("share");
        kit.paths.menus = vec![share.join("default/omarchy/omarchy-menu.jsonc")];
        kit.sys.reply("omarchy display text size", "text size: 18 px\n");
        // The command is not there to read, so it is asked.
        assert_eq!(picked(Pick::TextBigger, &kit), "display text size 19");
        let bin = kit.paths.bins().next().unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&kit.paths.omarchy_dir).unwrap();
        let command = bin.join("omarchy-display-text-size");
        std::fs::write(&command, "~/.config/omarchy/shell.toml [font] base-size size=\"${cur:-12 (default)}\"").unwrap();
        let calls = kit.sys.calls.borrow().len();
        assert_eq!(picked(Pick::TextBigger, &kit), "display text size 13");
        for (text, size) in [
            ("[font]\nbase-size = 16\n", "17"),
            ("[bar]\nbase-size = 9\n\n[font] # mine\n  base-size=14 # px\n", "15"),
            ("[font]\nfamily = \"x\"\n", "13"),
        ] {
            std::fs::write(kit.paths.omarchy_dir.join("shell.toml"), text).unwrap();
            assert_eq!(picked(Pick::TextBigger, &kit), format!("display text size {size}"), "{text}");
        }
        assert_eq!(kit.sys.calls.borrow().len(), calls, "nothing was asked");
        // What cannot be read, and a command that keeps it elsewhere.
        std::fs::write(kit.paths.omarchy_dir.join("shell.toml"), "[font]\nbase-size = big\n").unwrap();
        assert_eq!(picked(Pick::TextBigger, &kit), "display text size 19");
        std::fs::write(&command, "hyprctl").unwrap();
        assert_eq!(picked(Pick::TextBigger, &kit), "display text size 19");
    }

    #[test]
    fn the_dock_is_kept_in_view_on_both_releases() {
        let mut kit = Kit::new();
        assert_eq!(
            (picked(Pick::DockShown, &kit), picked(Pick::DockHidden, &kit)),
            ("dock visibility always".into(), "dock visibility hidden".into())
        );
        kit.catalog = Catalog::from_json(include_str!("../tests/fixtures/commands-4.5.0.json")).unwrap();
        assert_eq!(
            (picked(Pick::DockShown, &kit), picked(Pick::DockHidden, &kit)),
            ("dock autohide off".into(), "dock autohide on".into())
        );
        // Off is off, and not out of sight. Omarchy 4.5 has no way to do it.
        assert!(picked(Pick::DockOff, &kit).ends_with("type: hide the dock"));
        assert_eq!(picked(Pick::DockOff, &Kit::new()), "dock visibility off");
    }
}

//! The screen, the cursor and where the sound comes out.
//!
//! The cards are in `src/cards/values.rs`, and they fill `Slot::Size`, `Rate`,
//! `Turn`, `Output` and `Input` with what this desktop has. A size, a rate or a turn that
//! is wrong for the screen leaves the user with nothing to read. So it goes back
//! by itself unless `makase keep` says that it may stay.
//!
//! A timer of systemd holds the command that puts the old values back. It starts
//! before anything changes, and it needs neither the box nor Makase. Until
//! somebody keeps the change, no file has it. So a power cut or a reload of
//! Hyprland brings the old values back as well.

use crate::action::Action;
use crate::cards::{Owner, Value};
use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::WindowId;
use crate::journal::{self, Back};
use crate::media::clean;
use crate::policy;
use crate::slot::Took;
use crate::switch;
use crate::system::{wait, words, Paths, System};
use crate::{files, lua};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How many seconds a change of the screen stays when nobody keeps it. It is
/// `Done::keep` of such a change, and the box asks "Keep this?" that long.
pub const KEEP: u32 = 15;

/// One way to say each turn that `turn` takes, for the checks.
pub const TURNS: &[&str] = &["left", "right", "upside down", "upright"];

/// How long the screen gets to do what it was told.
const SOON: Duration = Duration::from_secs(3);

/// The timer that puts the old values back, and what it starts.
const TIMER: &str = "makase-screen.timer";
const SERVICE: &str = "makase-screen.service";

/// What the deeds are called in the journal.
const SCREEN: &str = "screen";
const CURSOR: &str = "cursor";
const OUTPUT: &str = "output";
const INPUT: &str = "input";

/// A screen as Hyprland has it now, with all that a change of it can move. It is
/// in the journal like this too.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Screen {
    name: String,
    size: [u32; 2],
    /// As the list of modes has it, such as `74.99`.
    rate: String,
    at: [i64; 2],
    scale: f64,
    /// Quarter turns, and 4 more for a mirrored picture.
    turn: u8,
    #[serde(skip)]
    focused: bool,
    #[serde(skip)]
    modes: Vec<Mode>,
}

#[derive(Debug, Clone, PartialEq)]
struct Mode {
    size: [u32; 2],
    rate: String,
}

impl Mode {
    /// Of `1920x1080@60.00Hz`.
    fn of(text: &str) -> Option<Mode> {
        let (size, rate) = text.strip_suffix("Hz").unwrap_or(text).split_once('@')?;
        number(rate)?;
        Some(Mode {
            size: size_of(size)?,
            rate: rate.into(),
        })
    }
}

/// Of `1920x1080`.
fn size_of(text: &str) -> Option<[u32; 2]> {
    let (wide, high) = text.split_once('x')?;
    let side = |side: &str| side.parse().ok().filter(|side| (1..100_000).contains(side));
    Some([side(wide)?, side(high)?])
}

/// A number that can go into a command.
fn number(text: &str) -> Option<f64> {
    let plain = text.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.');
    text.parse().ok().filter(|_| plain)
}

fn rate_of(text: &str) -> f64 {
    number(text).unwrap_or(0.0)
}

/// What the user calls a rate: `75` for 74.99, and `59.94`.
fn hz(rate: &str) -> String {
    let (exact, whole) = (rate_of(rate), rate_of(rate).round());
    if (exact - whole).abs() < 0.055 {
        return whole.to_string();
    }
    format!("{exact:.2}").trim_end_matches('0').trim_end_matches('.').into()
}

fn spelled(size: [u32; 2]) -> String {
    format!("{}x{}", size[0], size[1])
}

fn size_at(size: [u32; 2], rate: &str) -> String {
    format!("{} at {} Hz", spelled(size), hz(rate))
}

/// "60 and 75", "a, b and c".
pub fn listed(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// Every screen that shows a picture of its own.
fn screens(sys: &dyn System) -> Result<Vec<Screen>, String> {
    let silent = |_| "Hyprland did not say which screens there are.".to_string();
    let said = sys.hypr("j/monitors").map_err(|_| silent(()))?;
    let all: Vec<Json> = serde_json::from_str(&said).map_err(|_| silent(()))?;
    let alone = |one: &&Json| one["mirrorOf"].as_str().is_none_or(|of| of == "none");
    Ok(all.iter().filter(alone).filter_map(screen).collect())
}

/// Why Omarchy's command for mirroring would change nothing. It shows the screen
/// of the laptop on the others. When it cannot, it says so only in a notification
/// and ends as a failure. `None` when it has something to do, or nobody can say.
pub fn why_no_mirror(to: &str, sys: &dyn System) -> Option<&'static str> {
    let is_on = || switch::flag(sys, &["hyprland", "toggle", "enabled", policy::MIRRORED]);
    let said = sys.hypr("j/monitors all").unwrap_or_default();
    let all: Vec<Json> = serde_json::from_str(&said).unwrap_or_default();
    let is_own = |one: &&Json| {
        ["eDP-", "LVDS-", "DSI-"]
            .iter()
            .any(|start| one["name"].as_str().is_some_and(|name| name.starts_with(start)))
    };
    let (own, others): (Vec<&Json>, Vec<&Json>) = all.iter().partition(is_own);
    let lit = others.iter().filter(|one| one["disabled"] != true).count();
    let mirrored = others.iter().filter(|one| is_mirrored(one)).count();
    match to {
        "on" if all.is_empty() => None,
        "on" if own.is_empty() => Some("Omarchy can only mirror the built-in screen of a laptop, and this computer has none"),
        "on" if others.is_empty() => Some("No other screen is connected, so there is nothing to mirror to"),
        "on" if lit == 0 => Some("The other screen is off, so there is nothing to mirror to"),
        // On Omarchy 4.5 only one of the others is mirrored to.
        "on" if mirrored == lit || mirrored > 0 && is_on() == Some(true) => Some("Mirroring is on already"),
        "off" if is_on()? => None,
        "off" if mirrored > 0 => Some("Omarchy did not turn this mirroring on, so Makase cannot turn it off"),
        "off" => Some("Mirroring is off already"),
        _ => None,
    }
}

/// True for a screen that shows what another one does.
pub fn is_mirrored(one: &Json) -> bool {
    one["disabled"] != true && one["mirrorOf"].as_str().is_some_and(|of| !["", "none"].contains(&of))
}

fn screen(from: &Json) -> Option<Screen> {
    let side = |name: &str| from[name].as_u64().and_then(|side| u32::try_from(side).ok());
    let size = [side("width")?, side("height")?];
    let modes: Vec<Mode> = from["availableModes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|mode| Mode::of(mode.as_str()?))
        .collect();
    // It runs at 74.994 and the list says 74.99.
    let exact = from["refreshRate"].as_f64()?;
    let near = modes.iter().filter(|mode| mode.size == size && (rate_of(&mode.rate) - exact).abs() < 0.02);
    let near = near.min_by(|a, b| (rate_of(&a.rate) - exact).abs().total_cmp(&(rate_of(&b.rate) - exact).abs()));
    Some(Screen {
        name: from["name"].as_str()?.into(),
        size,
        rate: near.map_or_else(|| format!("{exact}"), |mode| mode.rate.clone()),
        at: [from["x"].as_i64().unwrap_or(0), from["y"].as_i64().unwrap_or(0)],
        scale: from["scale"].as_f64().unwrap_or(1.0),
        turn: from["transform"].as_u64().unwrap_or(0) as u8,
        focused: from["focused"] == true,
        modes,
    })
}

/// The screen in use. Without a list of what it can do there is none.
fn in_use(sys: &dyn System) -> Option<Screen> {
    screens(sys).ok()?.into_iter().find(|screen| screen.focused && !screen.modes.is_empty())
}

impl Screen {
    /// The sizes it can do, the largest first.
    fn sizes(&self) -> Vec<[u32; 2]> {
        let mut all: Vec<[u32; 2]> = self.modes.iter().map(|mode| mode.size).collect();
        all.sort_by_key(|size| std::cmp::Reverse((u64::from(size[0]) * u64::from(size[1]), size[0])));
        all.dedup();
        all
    }

    /// The rates of a size, the fastest first.
    fn rates(&self, size: [u32; 2]) -> Vec<&str> {
        let mut all: Vec<&str> = self.modes.iter().filter(|mode| mode.size == size).map(|mode| mode.rate.as_str()).collect();
        all.sort_by(|a, b| rate_of(b).total_cmp(&rate_of(a)));
        all.dedup();
        all
    }

    /// The rate of a size that is nearest to this one.
    fn rate_near(&self, size: [u32; 2], asked: f64) -> Option<&str> {
        let off = |rate: &str| (rate_of(rate) - asked).abs();
        let near = self.rates(size).into_iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
        (off(near) < 0.6).then_some(near)
    }

    /// Whether it shows its picture like `other`. A screen can have both 60 and
    /// 59.94 Hz, and 24 and 23.98, so those are not alike.
    fn is_like(&self, other: &Screen) -> bool {
        self.size == other.size && self.turn == other.turn && (rate_of(&self.rate) - rate_of(&other.rate)).abs() < 0.015
    }

    /// The same with where it is and how big things are on it.
    fn is(&self, other: &Screen) -> bool {
        self.is_like(other) && self.at == other.at && self.has_scale_of(other)
    }

    fn has_scale_of(&self, other: &Screen) -> bool {
        (self.scale - other.scale).abs() < 0.011
    }

    /// Its name and its numbers go into a line of Lua. They may come from the
    /// journal, and a screen may call itself anything.
    fn is_plain(&self) -> bool {
        let letter = |byte: u8| byte.is_ascii_alphanumeric() || b"._-".contains(&byte);
        !self.name.is_empty() && self.name.bytes().all(letter) && number(&self.rate).is_some() && self.scale.is_finite() && self.scale > 0.0 && self.turn < 8
    }

    /// The line of Lua that sets it up like this. Hyprland keeps what the line
    /// leaves out, such as the number of colors.
    fn line(&self, place: &str) -> String {
        format!(
            "hl.monitor({{ output = \"{}\", mode = \"{}@{}\", position = \"{place}\", scale = {}, transform = {} }})",
            self.name,
            spelled(self.size),
            self.rate,
            exact_scale(self.scale, self.size),
            self.turn
        )
    }

    fn place(&self) -> String {
        format!("{}x{}", self.at[0], self.at[1])
    }
}

/// Hyprland counts a scale in 120ths and says it with two digits, so 1.33 is
/// 160/120. Of those that read alike, it takes the one that leaves whole pixels.
fn exact_scale(said: f64, size: [u32; 2]) -> f64 {
    let middle = (said * 120.0).round() as u64;
    let whole = |part: &u64| *part > 0 && size.iter().all(|side| (u64::from(*side) * 120).is_multiple_of(*part));
    let reads_alike = |part: &u64| (*part as f64 / 120.0 - said).abs() < 0.0051;
    let near = [middle, middle.saturating_sub(1), middle + 1].into_iter().filter(reads_alike).find(whole);
    let part = near.unwrap_or(middle.max(1));
    (part as f64 / 120.0 * 1e6).round() / 1e6
}

/// "1080p", "2560x1440", "1080p at 60 hz". The id is as `availableModes` has it,
/// with the rate only where one was asked for. What this screen lacks is
/// `Took::Says` with what it has.
///
/// The four functions here are called for every run of up to eight words, also
/// while somebody types. So the words come first, and the desktop is asked only
/// for words that can be a value. They do not see the rest of the request, so a
/// word that is about something else as well counts only with a word beside it
/// that tells. The phrases leave that word to the slot.
pub fn size(words: &[&str], sys: &dyn System) -> Took {
    let text = words.join(" ").to_lowercase();
    let (text, rate) = with_rate(&text).map_or((text.as_str(), None), |(text, rate)| (text, Some(rate)));
    let Some(asked) = Size::of(text) else { return Took::No };
    let Some(screen) = in_use(sys) else { return Took::No };
    let all = screen.sizes();
    let found = match asked {
        Size::Is(size) => Some(size),
        // A wide screen has 3440x1440 for 1440p.
        Size::High(wide, high) if !all.contains(&[wide, high]) => all.iter().find(|size| size[1] == high).copied(),
        Size::High(wide, high) => Some([wide, high]),
        Size::Most => all.first().copied(),
        // A screen names the one it is made for first.
        Size::Own => screen.modes.first().map(|mode| mode.size),
    };
    let Some(size) = found.filter(|size| all.contains(size)) else {
        return Took::Says(format!("This screen can do {}.", some_of(&all)));
    };
    let Some(rate) = rate else {
        return Took::Yes(Value {
            id: spelled(size),
            says: spelled(size),
        });
    };
    match screen.rate_near(size, rate) {
        Some(rate) => Took::Yes(Value {
            id: format!("{}@{rate}", spelled(size)),
            says: size_at(size, rate),
        }),
        None => Took::Says(format!("At {} this screen can do {} Hz.", spelled(size), rates_of(&screen, size))),
    }
}

/// Whether these words are a size, with or without a rate. It asks nobody.
pub fn is_size(words: &[String]) -> bool {
    let text = words.join(" ");
    let size = with_rate(&text).map_or(text.as_str(), |(size, _)| size);
    Size::of(size).is_some()
}

/// The rates of a size for the user, the slowest first.
fn rates_of(screen: &Screen, size: [u32; 2]) -> String {
    let mut all: Vec<String> = screen.rates(size).into_iter().rev().map(hz).collect();
    all.dedup();
    listed(&all)
}

/// A size and the rate behind it: "1080p at 60", "1080p 60hz", "1080p and the
/// refresh rate to 60".
fn with_rate(text: &str) -> Option<(&str, f64)> {
    const NAMED: &[&str] = &[" refresh rate to", " refresh rate of", " refresh rate at", " refresh rate", " rate to", " rate of"];
    const JOINS: &[&str] = &[" and set the", " and the", " and a", " with the", " with a", " at a", " and", " with", " at"];
    let bare = UNITS.iter().find_map(|unit| text.strip_suffix(unit));
    let (size, rate) = bare.unwrap_or(text).trim_end().rsplit_once([' ', '@'])?;
    let rate = a_rate(rate)?;
    let named = NAMED.iter().find_map(|name| size.strip_suffix(name));
    let size = named.unwrap_or(size).trim_end_matches([' ', '@']);
    // "1920 1080" is no rate.
    let sure = bare.is_some() || named.is_some() || text.contains('@') || size.ends_with(" at");
    let size = JOINS.iter().find_map(|join| size.strip_suffix(join)).unwrap_or(size);
    sure.then_some((size, rate))
}

const UNITS: &[&str] = &["hertz", "hz", "fps"];

fn a_rate(text: &str) -> Option<f64> {
    number(text).filter(|rate| (10.0..=1000.0).contains(rate))
}

/// The first of these that `text` starts with, taken off.
fn without<'a>(text: &'a str, starts: &[&str]) -> Option<&'a str> {
    starts.iter().find_map(|start| text.strip_prefix(start))
}

/// How many sizes are named before the rest is only counted.
const NAMED: usize = 6;

fn some_of(sizes: &[[u32; 2]]) -> String {
    let mut named: Vec<String> = sizes.iter().take(NAMED).map(|size| spelled(*size)).collect();
    match sizes.len().saturating_sub(NAMED) {
        0 => {}
        1 => named.extend(sizes.last().map(|size| spelled(*size))),
        more => named.push(format!("{more} smaller sizes")),
    }
    listed(&named)
}

/// A size in words.
enum Size {
    Is([u32; 2]),
    /// By its height, with the width that most screens have with it.
    High(u32, u32),
    Most,
    Own,
}

impl Size {
    fn of(text: &str) -> Option<Size> {
        const RESOLUTION: &[&str] = &["resolution ", "screen resolution ", "display resolution ", "monitor resolution "];
        let named = without(text, RESOLUTION);
        let text = named.unwrap_or(text);
        let placed = without(text, &["to ", "at ", "in "]);
        let text = placed.unwrap_or(text);
        let text = without(text, &["the ", "a ", "its "]).unwrap_or(text);
        let noun = [" resolution", " pixels", " mode"].into_iter().find(|noun| text.ends_with(noun));
        let text = noun.and_then(|noun| text.strip_suffix(noun)).unwrap_or(text);
        // "Use the default" and "set the screen to max" are about anything.
        let is_size = named.is_some() || noun == Some(" resolution");
        // "Go to 720" is no screen.
        let is_number = is_size || placed.is_some() || noun.is_some();
        Some(match text {
            "720" | "1080" | "1440" | "2160" if !is_number => return None,
            "720p" | "720" => Size::High(1280, 720),
            "1080p" | "1080" | "full hd" | "fullhd" | "fhd" => Size::High(1920, 1080),
            "1440p" | "1440" | "qhd" | "quad hd" | "wqhd" | "2k" => Size::High(2560, 1440),
            "2160p" | "2160" | "4k" | "uhd" | "ultra hd" => Size::High(3840, 2160),
            "5k" => Size::High(5120, 2880),
            "highest" | "largest" | "biggest" | "maximum" | "max" | "best" if is_size => Size::Most,
            "native" | "recommended" | "default" | "preferred" if is_size => Size::Own,
            // "12 * 4" is a sum.
            _ if !is_number && text.contains('*') => return None,
            _ => {
                let size = size_of(&text.replace([' ', '\u{d7}', '*'], "x").replace("xbyx", "x").replace("xxx", "x"))?;
                (is_number || size.iter().all(|side| *side >= 480)).then_some(Size::Is(size))?
            }
        })
    }
}

/// "60", "144 hz". As `size`.
pub fn rate(words: &[&str], sys: &dyn System) -> Took {
    let text = words.join(" ").to_lowercase();
    // "Rate to max" of "set the refresh rate to max".
    let named = without(&text, &["rate to ", "rate at ", "rate "]);
    let text = named.unwrap_or(&text);
    let text = without(text, &["the ", "its "]).unwrap_or(text);
    let noun = [" refresh", " refresh rate"].iter().find_map(|noun| text.strip_suffix(noun));
    let text = noun.unwrap_or(text);
    // "Set the screen to max" is about its light.
    let most = (named.is_some() || noun.is_some()) && matches!(text, "highest" | "fastest" | "maximum" | "max" | "best");
    let asked = a_rate(UNITS.iter().find_map(|unit| text.strip_suffix(unit)).unwrap_or(text).trim_end());
    if !most && asked.is_none() {
        return Took::No;
    }
    let Some(screen) = in_use(sys) else { return Took::No };
    let all = screen.rates(screen.size);
    match asked.map_or(all.first().copied(), |asked| screen.rate_near(screen.size, asked)) {
        Some(rate) => Took::Yes(Value { id: rate.into(), says: hz(rate) }),
        None if all.is_empty() => Took::No,
        None => Took::Says(format!("This screen can do {} Hz.", rates_of(&screen, screen.size))),
    }
}

/// One of `TURNS`, in the words people use. The id is 0, 90, 180 or 270.
pub fn turn(words: &[&str]) -> Took {
    let text = words.join(" ").to_lowercase().replace('-', " ");
    // "Screen back to normal" of "rotate the screen back to normal".
    let named = without(&text, &["screen ", "display ", "monitor "]);
    let text = named.unwrap_or(&text);
    let text = without(text, &["back ", "by "]).unwrap_or(text);
    let text = without(text, &["90 degrees "]).unwrap_or(text);
    let text = without(text, &["to the ", "to "]).unwrap_or(text);
    let turned = |id: &str| {
        TURNED.iter().find(|(turn, _)| *turn == id).map(|(id, says)| Value {
            id: (*id).into(),
            says: (*says).into(),
        })
    };
    let id = match text {
        "left" | "on its left side" | "counterclockwise" | "counter clockwise" | "anticlockwise" | "anti clockwise" => LEFT,
        "right" | "on its right side" | "clockwise" => RIGHT,
        // "Set the display to 90" is about its light, and "normal mode" about anything.
        "90" | "270" | "180" | "0" | "normal" if named.is_none() => return Took::No,
        // A number without a side is the one of Omarchy's command.
        "90" | "90 degrees" => LEFT,
        "270" | "270 degrees" => RIGHT,
        "upside down" | "on its head" | "180" | "180 degrees" | "around" | "half way around" => "180",
        "normal" | "normal way" | "landscape" | "upright" | "straight" | "horizontal" | "right side up" | "right way up" | "the right way up" | "0" | "0 degrees" => "0",
        // It stands up either way. This is the 90 of Omarchy's command, and the
        // plan says which way that is. A wrong one goes back by itself.
        "portrait" | "vertical" | "sideways" | "on its side" => LEFT,
        _ => return Took::No,
    };
    turned(id).map_or(Took::No, Took::Yes)
}

/// Omarchy's 90 puts the top of the picture on the left side of the screen. That is
/// right for a screen that somebody turned clockwise.
const LEFT: &str = "90";
const RIGHT: &str = "270";
/// By quarter turns, as Hyprland counts them.
const TURNED: &[(&str, &str)] = &[("0", "upright"), (LEFT, "to the left"), ("180", "upside down"), (RIGHT, "to the right")];

/// "headphones", "on the tv", "the tv for sound". The id is the name of a sink.
/// Two that fit are `Took::Which`.
///
/// Asking for the outputs takes 8 ms, so one of the words has to name a kind of
/// device or a maker of them. "Switch to monitor" is about a screen. So a word
/// such as `monitor` counts only with "on" or the like in front of it, which only
/// the phrases about sound leave to the slot, or with "for sound" behind it.
pub fn output(words: &[&str], sys: &dyn System) -> Took {
    let text = words
        .join(" ")
        .to_lowercase()
        .replace('-', " ")
        .replace("sound bar", "soundbar")
        .replace("built in", "built");
    let (text, for_sound) = without_purpose(&text).map_or((text.as_str(), false), |text| (text, true));
    let placed = without(text, PLACES);
    let about = for_sound || placed.is_some();
    let text = placed.unwrap_or(text);
    let article = without(text, ARTICLES);
    let text = article.unwrap_or(text);
    let mut asked: Vec<&str> = text.split_whitespace().filter(|word| !FILLER.contains(word)).collect();
    // The output of a screen calls itself by its plug, and nobody else does.
    if asked.iter().any(|word| SHOWS.contains(word)) {
        asked.retain(|word| !ALOUD.contains(word));
    }
    let has = |list: &[&str]| asked.iter().any(|word| list.contains(word));
    let plays = has(EARS) || has(ALOUD);
    if !(plays || has(MAKERS) || about && has(PLUGS)) {
        return Took::No;
    }
    let Ok(all) = sinks(sys) else { return Took::No };
    let mut fit: Vec<&Sink> = all.iter().filter(|sink| asked.iter().all(|word| sink.is(word))).collect();
    if let Some(one) = fit.iter().find(|sink| sink.says.to_lowercase() == text) {
        fit = vec![one];
    }
    // A box on USB seldom says that it is a speaker. The plug tells which one it is.
    let plugs: Vec<&str> = asked.iter().filter(|word| !ALOUD.contains(word)).copied().collect();
    if fit.is_empty() && has(ALOUD) && !plugs.is_empty() && plugs.iter().all(|word| PLUGS.contains(word)) {
        fit = all.iter().filter(|sink| !sink.is("headphones") && plugs.iter().all(|word| sink.is(word))).collect();
    }
    let value = |sink: &&Sink| Value {
        id: sink.name.clone(),
        says: sink.says.clone(),
    };
    // With more words behind the device it is about something else, such as
    // "my headphones as microphone". A maker may have any word for a name.
    let ends_there = asked
        .last()
        .is_some_and(|word| EARS.contains(word) || ALOUD.contains(word) || about && MAKERS.contains(word));
    // "Move the sound to the interface" names one, whether it is there or not.
    let ends_there = ends_there || placed.is_some() && !for_sound && asked.iter().all(|word| is_output(word));
    let ends_there = ends_there && !has(&["to", "on", "from", "with", "for", "as", "and", "or", "not"]);
    match fit[..] {
        [one] => Took::Yes(value(&one)),
        [] if !ends_there => Took::No,
        [] if all.is_empty() => Took::Says("There is no sound output here.".into()),
        [] => {
            let names: Vec<String> = all.iter().map(|sink| sink.says.clone()).collect();
            let (verb, s) = if names.len() == 1 { ("is", "") } else { ("are", "s") };
            Took::Says(format!("No sound output is called that. The output{s} here {verb} {}.", listed(&names)))
        }
        _ => Took::Which(fit.iter().map(value).collect()),
    }
}

/// The sound outputs besides the one called `name`. With one left, "the other one" is
/// that.
pub fn other_outputs(name: &str, sys: &dyn System) -> Took {
    let Ok(all) = sinks(sys) else { return Took::No };
    let others = all.into_iter().filter(|sink| sink.name != name);
    let mut others: Vec<Value> = others.map(|sink| Value { id: sink.name, says: sink.says }).collect();
    match others.len() {
        0 => Took::Says("There is no other sound output here.".into()),
        1 => Took::Yes(others.remove(0)),
        _ => Took::Which(others),
    }
}

/// The size or the rate next to the one the screen has, for "more" and "a bit less".
/// A size keeps the shape of the picture if one does.
pub fn next_to(card: &str, up: bool, sys: &dyn System) -> Took {
    let Some(screen) = in_use(sys) else { return Took::No };
    let end = |what: &str| Took::Says(format!("This is the {what} that the screen can do."));
    if card == "screen.rate" {
        let (now, rates) = (rate_of(&screen.rate), screen.rates(screen.size));
        let found = match up {
            true => rates.iter().rfind(|rate| rate_of(rate) > now + 0.5),
            false => rates.iter().find(|rate| rate_of(rate) < now - 0.5),
        };
        return match found {
            Some(rate) => Took::Yes(Value {
                id: rate.to_string(),
                says: hz(rate),
            }),
            None => end(if up { "highest rate" } else { "lowest rate" }),
        };
    }
    let dots = |size: &[u32; 2]| u64::from(size[0]) * u64::from(size[1]);
    let all = screen.sizes();
    let beside = |fits: &dyn Fn(&[u32; 2]) -> bool| match up {
        true => all.iter().rfind(|size| dots(size) > dots(&screen.size) && fits(size)).copied(),
        false => all.iter().find(|size| dots(size) < dots(&screen.size) && fits(size)).copied(),
    };
    let shape = |size: &[u32; 2]| f64::from(size[0]) / f64::from(size[1]);
    let same = |size: &[u32; 2]| (shape(size) - shape(&screen.size)).abs() < 0.02;
    match beside(&same).or_else(|| beside(&|_| true)) {
        Some(size) => Took::Yes(Value {
            id: spelled(size),
            says: spelled(size),
        }),
        None => end(if up { "largest size" } else { "smallest size" }),
    }
}

/// The change of the screen that goes back unless somebody keeps it, and how many
/// seconds are left, for a box that was opened after it was made.
pub fn waiting(sys: &dyn System, paths: &Paths) -> Option<(String, u32)> {
    let last = journal::newest(paths)?;
    let is_screen = |back: &Back| matches!(back, Back::Deed { owner, what, .. } if owner == Owner::Screen.name() && what == SCREEN);
    // The timer started a moment before the change was noted.
    let left = u64::from(KEEP).checked_sub(journal::now().saturating_sub(last.at) + 1).filter(|left| *left > 0)?;
    (last.back.iter().any(is_screen) && is_active(TIMER, sys)).then_some((last.id, left as u32))
}

/// "The usb mic", "to the headset", "my headset as the microphone". The id is the
/// name of a source. Asking for them costs as much as for the outputs, so one of
/// the words has to be about a microphone, or the phrase is and leaves its "to".
pub fn input(words: &[&str], sys: &dyn System) -> Took {
    let text = words.join(" ").to_lowercase().replace('-', " ").replace("built in", "built");
    let (text, as_one) = match text.split_once(" as ") {
        Some((what, role)) if role.split(' ').all(|word| MICS.contains(&word) || ["the", "my", "a", "sound", "audio"].contains(&word)) => (what, true),
        Some(_) => return Took::No,
        None => (text.as_str(), false),
    };
    let placed = without(text, &["to ", "through ", "into ", "with ", "from ", "on ", "via "]);
    let text = placed.unwrap_or(text);
    let text = without(text, ARTICLES).unwrap_or(text);
    let named = text.split(' ').any(|word| MICS.contains(&word));
    let asked: Vec<&str> = text
        .split_whitespace()
        .filter(|word| !MICS.contains(word) && !FILLER.contains(word) && *word != "one")
        .collect();
    let known = |word: &&str| is_output(word) || OTHERS.contains(word) || ["webcam", "camera", "cam"].contains(word);
    if !(named || as_one || placed.is_some()) || asked.is_empty() || !(named || asked.iter().any(known)) {
        return Took::No;
    }
    let Ok(all) = sources(sys) else { return Took::No };
    let mut fit: Vec<&Sink> = all.iter().filter(|source| asked.iter().all(|word| source.is(word))).collect();
    // "The other mic" is clear where there are two.
    if matches!(asked[..], [word] if OTHERS.contains(&word)) {
        let Ok(now) = default_of(Kind::In, sys) else { return Took::No };
        fit = all.iter().filter(|source| source.name != now).collect();
        if fit.is_empty() {
            return Took::Says("There is no other microphone here.".into());
        }
    }
    let value = |source: &&Sink| Value {
        id: source.name.clone(),
        says: source.says.clone(),
    };
    match fit[..] {
        [one] => Took::Yes(value(&one)),
        // "The mic up" and "the mic for the call" name none.
        [] if !asked.iter().all(known) => Took::No,
        [] if all.is_empty() => Took::Says("There is no microphone here.".into()),
        [] => {
            let names: Vec<String> = all.iter().map(|source| source.says.clone()).collect();
            let (verb, s) = if names.len() == 1 { ("is", "") } else { ("are", "s") };
            Took::Says(format!("No microphone is called that. The microphone{s} here {verb} {}.", listed(&names)))
        }
        _ => Took::Which(fit.iter().map(value).collect()),
    }
}

const MICS: &[&str] = &["mic", "mics", "microphone", "microphones", "input"];
const OTHERS: &[&str] = &["other", "next", "second", "different"];

/// What is used "for sound" or "as the audio output".
fn without_purpose(text: &str) -> Option<&str> {
    let (what, purpose) = [" for ", " as "].iter().find_map(|join| text.rsplit_once(join))?;
    let purpose = without(purpose, &["the ", "my "]).unwrap_or(purpose);
    let about = ["sound", "audio", "music", "sound output", "audio output", "output"];
    about.contains(&purpose).then_some(what)
}

/// What stands in front of an output in a phrase about sound.
const PLACES: &[&str] = &["on ", "in ", "through ", "from ", "over ", "out of ", "to ", "via ", "onto "];
const ARTICLES: &[&str] = &["the ", "my ", "this ", "our "];
const FILLER: &[&str] = &["sound", "audio", "output", "device", "connected", "pair", "of"];
/// What has speakers of its own and a picture.
const SHOWS: &[&str] = &["tv", "television", "projector", "monitor", "hdmi", "displayport"];
const EARS: &[&str] = &["headphones", "headphone", "headset", "earphones", "earbuds", "earbud", "buds", "airpods"];
const ALOUD: &[&str] = &["speakers", "speaker", "soundbar", "loudspeakers", "loudspeaker"];
/// What the sound goes through. Each may be about something else as well.
#[rustfmt::skip]
const PLUGS: &[&str] = &[
    "hdmi", "displayport", "tv", "television", "monitor", "screen", "display", "projector", "bluetooth", "wireless", "usb", "dock", "laptop",
    "built", "internal", "analog", "jack", "dac", "receiver", "amp", "amplifier", "stereo", "interface",
];
#[rustfmt::skip]
const MAKERS: &[&str] = &[
    "sony", "bose", "jbl", "sennheiser", "jabra", "beats", "sonos", "marshall", "logitech", "razer", "steelseries", "hyperx", "corsair", "focusrite",
    "scarlett", "anker", "soundcore", "audeze", "beyerdynamic", "akg", "harman", "edifier", "creative",
];

/// True for a word that can name an output: a kind of device, or a maker.
pub fn is_output(word: &str) -> bool {
    word == "builtin" || [EARS, ALOUD, PLUGS, MAKERS].iter().any(|list| list.contains(&word))
}

/// True for a word that names one and nothing else.
pub fn is_speaker(word: &str) -> bool {
    EARS.contains(&word) || ALOUD.contains(&word)
}

/// A way for the sound to come out.
struct Sink {
    name: String,
    /// The number that Omarchy's command takes beside the name.
    node: String,
    says: String,
    /// All that it says of itself, in small letters.
    about: String,
    /// `headset`, `speaker`, `internal` and the like.
    form: String,
    bluetooth: bool,
}

/// Which way the sound goes. Omarchy has a command for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Out,
    In,
}

impl Kind {
    fn of(card: &str) -> Kind {
        if card == "sound.input" {
            Kind::In
        } else {
            Kind::Out
        }
    }

    /// As sentences have it.
    fn says(self) -> &'static str {
        match self {
            Kind::Out => "sound output",
            Kind::In => "microphone",
        }
    }
}

fn devices(kind: Kind, sys: &dyn System) -> Result<Vec<Sink>, String> {
    match kind {
        Kind::Out => sinks(sys),
        Kind::In => sources(sys),
    }
}

/// What the sound server has of one kind, as it tells it.
fn sound_list(kind: &str, sys: &dyn System) -> Option<Vec<Json>> {
    let out = sys.ask("env", &words(&["LC_ALL=C", "pactl", "-f", "json", "list", kind])).ok()?;
    serde_json::from_str(&out.stdout).ok()
}

/// The microphones that something is plugged into. Each output has a source of
/// its own too, which hears what plays there. That is no microphone.
fn sources(sys: &dyn System) -> Result<Vec<Sink>, String> {
    let all = sound_list("sources", sys).ok_or("The sound server did not say which microphones there are.")?;
    let hears_an_output = |source: &Json| source["properties"]["device.class"] == "monitor" || source["name"].as_str().is_some_and(|name| name.ends_with(".monitor"));
    Ok(all.iter().filter(|source| !hears_an_output(source)).filter_map(sink).collect())
}

/// The outputs that something is plugged into. Omarchy leaves the others out of
/// its list too.
fn sinks(sys: &dyn System) -> Result<Vec<Sink>, String> {
    let all = sound_list("sinks", sys).ok_or("The sound server did not say which outputs there are.")?;
    let tuned = all.iter().any(|sink| sink["name"] == TUNING);
    let mut sinks: Vec<Sink> = all.iter().filter_map(sink).collect();
    if tuned {
        // It stands in front of the speakers, and they would play without it.
        let behind = sys.ask("omarchy-audio-tuning", &words(&["fronted-sink"])).map(|out| out.stdout).unwrap_or_default();
        sinks.retain(|sink| sink.name != behind.trim());
    }
    Ok(sinks)
}

const TUNING: &str = "omarchy_speaker_tuning";
/// What plays into nothing when there is no output at all.
const NOTHING: &str = "auto_null";

fn sink(from: &Json) -> Option<Sink> {
    let name = from["name"].as_str().filter(|name| is_sink(name) && *name != NOTHING)?;
    let ports: Vec<&Json> = from["ports"].as_array().into_iter().flatten().collect();
    if !ports.is_empty() && ports.iter().all(|port| port["availability"] == "not available") {
        return None;
    }
    let more = &from["properties"];
    let text = |value: &Json| value.as_str().map(clean).filter(|text| !text.is_empty());
    let says = text(&from["description"]).or(text(&more["device.description"])).unwrap_or_else(|| name.into());
    // Only the plug in use. Speakers with headphones plugged in are silent.
    let active = ports.iter().find(|port| port["name"] == from["active_port"]);
    let port = |key: &str| active.and_then(|port| text(&port[key])).unwrap_or_default();
    let told = ["device.product.name", "device.alias", "node.nick", "alsa.card_name", "device.profile.description"].map(|key| text(&more[key]).unwrap_or_default());
    let node = text(&more["object.id"]).or(from["index"].as_u64().map(|index| index.to_string()))?;
    Some(Sink {
        name: name.into(),
        node: if node.bytes().all(|byte| byte.is_ascii_digit()) { node } else { "0".into() },
        about: format!("{says} {name} {} {} {}", told.join(" "), port("description"), port("type")).to_lowercase(),
        form: text(&more["device.form_factor"]).unwrap_or_default().to_lowercase(),
        bluetooth: more["device.bus"] == "bluetooth" || name.starts_with("bluez_"),
        says,
    })
}

/// A name may come from the journal, so it is checked before it goes into a command.
fn is_sink(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('-') && name.bytes().all(|byte| byte.is_ascii_graphic())
}

impl Sink {
    fn says_any(&self, words: &[&str]) -> bool {
        words.iter().any(|word| self.about.contains(word))
    }

    fn is(&self, word: &str) -> bool {
        let named = self.about.split(|c: char| !c.is_alphanumeric()).any(|own| own == word);
        let on_ears = self.says_any(&["headphone", "headset", "earbud", "earphone", "airpods"]) || ["headphone", "headset", "hands-free"].contains(&self.form.as_str());
        named
            || match word {
                _ if EARS.contains(&word) => on_ears,
                "soundbar" => self.says_any(&["sound bar", "soundbar"]),
                _ if ALOUD.contains(&word) => !on_ears && (self.says_any(&["speaker", "soundbar"]) || ["speaker", "internal", "portable"].contains(&self.form.as_str())),
                "hdmi" | "displayport" | "tv" | "television" | "monitor" | "screen" | "display" | "projector" => self.says_any(&["hdmi", "displayport"]),
                "bluetooth" | "wireless" => self.bluetooth,
                "usb" | "dock" | "dac" => self.says_any(&["usb"]),
                "laptop" | "built" | "internal" => self.form == "internal" || self.says_any(&["built-in", "internal"]),
                "jack" => self.says_any(&["analog"]),
                "webcam" | "camera" | "cam" => self.form == "webcam" || self.says_any(&["webcam", "camera"]),
                _ => false,
            }
    }
}

/// What a change of the screen needs to go back. This is `was` in the journal.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Before {
    /// Every screen, because Omarchy moves the others when one gets another size.
    screens: Vec<Screen>,
    /// The same right after the change.
    after: Vec<Screen>,
    /// What keeps it over a restart. `keep` writes it, and nothing before that.
    file: Lasts,
    lines: Vec<Line>,
    /// How big apps without a scale of their own are. It goes with the lowest scale.
    gdk: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Lasts {
    /// The file where Omarchy 4.6 has a line for each screen that was set up.
    #[default]
    Saved,
    /// Before that it is a line of Lua in the user's `monitors.lua`.
    Lua,
}

impl Before {
    /// How each screen of `now` is to be. What the change did goes back. What
    /// somebody did to another screen since then stays, and so does a screen
    /// that somebody moved.
    fn goal(&self, now: &[Screen]) -> Vec<Screen> {
        let find = |all: &[Screen], name: &str| all.iter().find(|screen| screen.name == name).cloned();
        let goal = |now: &Screen| {
            let old = find(&self.screens, &now.name)?;
            let Some(after) = find(&self.after, &now.name) else { return Some(old) };
            let picture = if after.is_like(&old) && after.has_scale_of(&old) { now.clone() } else { old.clone() };
            let at = if now.at == after.at { old.at } else { now.at };
            Some(Screen { at, ..picture })
        };
        now.iter().filter_map(goal).collect()
    }
}

/// A line of a file before the change and after it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Line {
    /// The screen as the file calls it, or the comment at the end of the line.
    of: String,
    old: Option<String>,
    new: Option<String>,
}

/// One change of the screen in use.
struct Change {
    screen: Screen,
    /// How it is to be.
    to: Screen,
    /// `None` before Omarchy 4.6.
    command: Option<Vec<String>>,
}

const RESOLUTION: &str = "omarchy-hyprland-monitor-resolution";
const ROTATE: &str = "omarchy-hyprland-monitor-rotate";

/// The value of a change with the screen it is for: `HDMI-A-1:1920x1080`. Without a
/// name it is the one in use.
pub fn for_screen(name: &str, value: &str) -> String {
    format!("{name}:{value}")
}

/// What such a change and its end are called.
pub fn named_for(card: &str, name: &str, says: &str) -> (String, String) {
    match card {
        "screen.size" => (format!("Set {name} to {says}"), format!("{name} is {says}.")),
        "screen.rate" => (format!("Run {name} at {says} Hz"), format!("{name} runs at {says} Hz.")),
        _ => (format!("Turn {name} {says}"), format!("{name} is turned {says}.")),
    }
}

fn on_screen(value: &str) -> (Option<&str>, &str) {
    value.split_once(':').map_or((None, value), |(name, value)| (Some(name), value))
}

fn change(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Change, String> {
    let all = screens(sys)?;
    let with = deed.with.first().map(String::as_str).unwrap_or_default();
    let (named, with) = on_screen(with);
    let screen = match named {
        Some(name) => all.iter().find(|screen| screen.name == name).ok_or_else(|| format!("{name} is not connected."))?.clone(),
        None => all.iter().find(|screen| screen.focused).ok_or("Hyprland did not say which screen is in use.")?.clone(),
    };
    if !screen.is_plain() {
        return Err("This screen has a name that Makase does not use in a command.".into());
    }
    let mut to = screen.clone();
    match deed.card.id {
        "screen.size" => {
            let (size, rate) = with.split_once('@').map_or((with, None), |(size, rate)| (size, Some(rate)));
            let size = size_of(size).ok_or("That is no size for a screen.")?;
            let rates = screen.rates(size);
            let found = match rate {
                Some(asked) => rates.into_iter().find(|rate| *rate == asked).ok_or("This screen does not have that rate at that size.")?,
                None => screen
                    .rate_near(size, rate_of(&screen.rate))
                    .or(rates.first().copied())
                    .ok_or("This screen does not have that size.")?,
            };
            to.rate = found.into();
            to.size = size;
        }
        "screen.rate" => {
            let rates = screen.rates(screen.size);
            to.rate = rates
                .into_iter()
                .find(|rate| *rate == with)
                .ok_or("This screen does not have that rate at this size.")?
                .into();
        }
        "screen.turn" => {
            to.turn = TURNED.iter().position(|(turn, _)| *turn == with).ok_or("That is no way to turn a screen.")? as u8;
        }
        id => return Err(format!("`{id}` is nothing for the screen")),
    }
    // A change of the rate keeps the size, and Omarchy has one command for both.
    let (program, value) = match deed.card.id {
        "screen.turn" => (ROTATE, with.to_string()),
        _ => (RESOLUTION, format!("{}@{}", spelled(to.size), to.rate)),
    };
    let has_it = paths.bins().any(|bin| bin.join(program).is_file());
    let command = has_it.then(|| words(&[program, "--monitor", &screen.name, &value]));
    Ok(Change { screen, to, command })
}

impl Change {
    /// The line of Lua for an Omarchy without a command.
    fn line(&self, all: &[Screen]) -> String {
        let place = if all.len() < 2 { "auto".into() } else { self.to.place() };
        self.to.line(&place)
    }
}

/// Why a list with a change of the screen in it cannot run. There is one timer,
/// so there is one change at a time. Another step may have Hyprland read its files
/// again, which ends the change, and Escape would undo that step as well.
pub fn goes_alone(actions: &[Action]) -> Option<String> {
    let turns_over = |action: &Action| matches!(action, Action::Do { card, .. } if ["screen.size", "screen.rate", "screen.turn"].contains(&card.as_str()));
    (actions.len() > 1 && actions.iter().any(turns_over)).then(|| {
        let all = "The screen changes alone, because it goes back unless you keep it. Ask for one thing at a time.";
        format!("{all} A size and a rate go together, as in \"1080p at 60 Hz\".")
    })
}

pub fn plan(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Planned, String> {
    let with = deed.with.first().map(String::as_str).unwrap_or_default();
    match deed.card.id {
        "screen.size" | "screen.rate" | "screen.turn" => {
            let change = change(deed, sys, paths)?;
            let Change { screen, to, .. } = &change;
            let says = match deed.card.id {
                "screen.size" if with.contains('@') => size_at(to.size, &to.rate),
                "screen.size" => spelled(to.size),
                "screen.rate" => hz(&to.rate),
                _ => TURNED[usize::from(to.turn)].1.into(),
            };
            let named = on_screen(with).0.map(|name| named_for(deed.card.id, name, &says));
            let the_screen = on_screen(with).0.unwrap_or("The screen");
            let now = size_at(screen.size, &screen.rate);
            let detail = change
                .command
                .as_ref()
                .map_or_else(|| screens(sys).map(|all| change.line(&all)), |command| Ok(command.join(" ")))?;
            Ok(Planned {
                already: to.is_like(screen).then(|| match deed.card.id {
                    "screen.size" => format!("{the_screen} is {says} already."),
                    "screen.rate" => format!("{the_screen} runs at {says} Hz already."),
                    _ => format!("{the_screen} is turned {says} already."),
                }),
                detail,
                about: Some(format!("{}, now {now}. It goes back after {KEEP} seconds unless you keep it.", screen.name)),
                says: vec![says],
                named,
                ..Planned::default()
            })
        }
        "cursor.bigger" | "cursor.smaller" | "cursor.set" => {
            let now = cursor(sys)?.size;
            let Some(to) = cursor_to(deed, now)? else {
                let end = if deed.card.id == "cursor.bigger" { "bigger" } else { "smaller" };
                return Ok(Planned {
                    already: Some(format!("The cursor is at {now}, and Makase does not make it {end}.")),
                    ..Planned::default()
                });
            };
            Ok(Planned {
                says: deed.with.to_vec(),
                detail: cursor_line(to),
                about: (to != now).then(|| format!("The cursor is at {now} and goes to {to}.")),
                already: (to == now).then(|| format!("The cursor is at {now} already.")),
                ..Planned::default()
            })
        }
        "sound.output" | "sound.input" => {
            let kind = Kind::of(deed.card.id);
            let all = devices(kind, sys)?;
            let sink = all.iter().find(|sink| sink.name == with).ok_or_else(|| format!("That {} is gone.", kind.says()))?;
            let (set, comes) = match kind {
                Kind::Out => (SET_SINK, "The sound comes from"),
                Kind::In => (SET_SOURCE, "The microphone in use is"),
            };
            Ok(Planned {
                already: (default_of(kind, sys)? == sink.name).then(|| format!("{comes} {} already.", sink.says)),
                detail: format!("{set} {} {}", sink.node, sink.name),
                says: vec![sink.says.clone()],
                ..Planned::default()
            })
        }
        id => Err(format!("`{id}` is nothing for the screen")),
    }
}

pub fn way_back(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Back, String> {
    Ok(match deed.card.id {
        "screen.size" | "screen.rate" | "screen.turn" => {
            let screens = screens(sys)?;
            screen_back(&Before { screens, ..Before::default() })
        }
        "cursor.bigger" | "cursor.smaller" | "cursor.set" => deed_back(CURSOR, json!(cursor(sys)?)),
        "sound.output" | "sound.input" => device_back(Kind::of(deed.card.id), deed.with.first(), sys)?,
        _ => Back::None,
    })
}

/// Back to the device in use. `to` is the one that comes, when that is known.
fn device_back(kind: Kind, to: Option<&String>, sys: &dyn System) -> Result<Back, String> {
    Ok(match default_of(kind, sys)? {
        // Without a microphone the sound server names what an output plays.
        name if is_sink(&name) && name != NOTHING && !name.ends_with(".monitor") => deed_back(if kind == Kind::In { INPUT } else { OUTPUT }, json!({ "name": name, "to": to })),
        _ => Back::None,
    })
}

/// The way back from Omarchy's step to the next sound output.
pub fn sound_back(sys: &dyn System) -> Option<Back> {
    device_back(Kind::Out, None, sys).ok().filter(|back| *back != Back::None)
}

pub fn run(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    match deed.card.id {
        "screen.size" | "screen.rate" | "screen.turn" => turn_over(&change(deed, sys, paths)?, sys, paths),
        "cursor.bigger" | "cursor.smaller" | "cursor.set" => {
            let now = cursor(sys)?;
            let to = cursor_to(deed, now.size)?.ok_or("The cursor is at the end already.")?;
            resize(&now, to, sys, paths)
        }
        "sound.output" | "sound.input" => {
            let with = deed.with.first().map(String::as_str).unwrap_or_default();
            switch_to(Kind::of(deed.card.id), with, sys)?;
            Ok(Done::default())
        }
        id => Err(format!("`{id}` is nothing for the screen")),
    }
}

/// What `back` can take back.
pub fn knows(what: &str) -> bool {
    matches!(what, SCREEN | CURSOR | OUTPUT | INPUT)
}

pub fn back(what: &str, _on: Option<&WindowId>, was: &Json, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    match what {
        SCREEN => put_back(&serde_json::from_value(was.clone()).map_err(|_| "How the screen was is not known.")?, sys, paths),
        CURSOR => cursor_back(&serde_json::from_value(was.clone()).map_err(|_| "How big the cursor was is not known.")?, sys, paths),
        OUTPUT | INPUT => {
            let kind = if what == INPUT { Kind::In } else { Kind::Out };
            let name = was["name"].as_str().filter(|name| is_sink(name)).ok_or("Where the sound came from is not known.")?;
            if default_of(kind, sys)? == name {
                return Ok(());
            }
            switch_to(kind, name, sys)
        }
        _ => Err("that is not something the screen can take back".into()),
    }
}

pub fn tell(deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Told, String> {
    Err(format!("`{}` is no question", deed.card.id))
}

fn deed_back(what: &str, was: Json) -> Back {
    Back::Deed {
        owner: Owner::Screen.name().into(),
        what: what.into(),
        on: None,
        was,
    }
}

fn screen_back(before: &Before) -> Back {
    deed_back(SCREEN, json!(before))
}

/// Runs a command that changes something, and says what it said if it failed.
fn done(program: &str, args: &[String], what: &str, sys: &dyn System) -> Result<(), String> {
    let why = match sys.run(program, args) {
        Ok(out) if out.ok => return Ok(()),
        Ok(out) => clean(out.stderr.lines().next().unwrap_or_default()),
        Err(why) => why.to_string(),
    };
    Err(if why.is_empty() { format!("{what}.") } else { format!("{what}: {why}") })
}

/// Has Hyprland run a line of Lua.
fn eval(line: &str, what: &str, sys: &dyn System) -> Result<(), String> {
    match sys.run("hyprctl", &words(&["eval", line])) {
        Ok(out) if out.ok && out.stdout.trim() == "ok" => Ok(()),
        Ok(out) => {
            let said = [&out.stdout, &out.stderr].map(|text| clean(text.lines().next().unwrap_or_default()));
            Err(format!(
                "{what}: {}",
                said.into_iter().find(|said| !said.is_empty()).unwrap_or("Hyprland did not answer".into())
            ))
        }
        Err(why) => Err(format!("{what}: {why}")),
    }
}

/// Variables that Hyprland gives to what it starts. No request reads them, so a
/// line of Lua ends in an error that has them in it.
fn given<const N: usize>(names: [&str; N], sys: &dyn System) -> [Option<String>; N] {
    let each = names.map(|name| format!("tostring(os.getenv(\"{name}\"))")).join(" .. \"|\" .. ");
    let said = sys.run("hyprctl", &words(&["eval", &format!("error(\"{GIVEN}\" .. {each} .. \"|\")")]));
    let said = said.map(|out| out.stdout + &out.stderr).unwrap_or_default();
    // The start of the line of Lua is in the error too.
    let mut all = said.rsplit_once(GIVEN).map(|(_, all)| all.split('|')).into_iter().flatten();
    names.map(|_| all.next().filter(|value| !value.is_empty() && *value != "nil").map(String::from))
}

const GIVEN: &str = "makase reads ";

/// The line of Lua that makes the screens like this.
fn line_of(screens: &[Screen]) -> String {
    let plain = screens.iter().filter(|screen| screen.is_plain());
    plain.map(|screen| screen.line(&screen.place())).collect::<Vec<_>>().join(" ")
}

/// Changes the screen for as long as the timer runs.
fn turn_over(change: &Change, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    let all = screens(sys)?;
    if !all.iter().all(Screen::is_plain) {
        return Err("A screen has a name that Makase does not use in a command.".into());
    }
    if let Some(why) = may_go_back(sys) {
        return Err(why);
    }
    let mut before = Before {
        screens: all,
        ..Before::default()
    };
    let old = line_of(&before.screens);
    start_timer(&old, sys)?;
    let changed = match &change.command {
        Some(command) => omarchy(command, &mut before, sys, paths),
        None => {
            let line = change.line(&before.screens);
            let of = format!("{MARK}{}", change.screen.name);
            let old = std::fs::read_to_string(monitors_lua(paths))
                .ok()
                .and_then(|text| Some(text[lua::marked(&text, &of, None)?].trim().to_string()));
            let new = Some(format!("{line} {of}"));
            before.file = Lasts::Lua;
            before.lines = vec![Line { of, old, new }];
            eval(&line, "The screen did not change", sys)
        }
    };
    let after = RefCell::default();
    let changed = changed.and_then(|()| {
        let is_so = || {
            let now = screens(sys)?;
            let is_so = now.iter().any(|screen| screen.name == change.to.name && screen.is_like(&change.to));
            after.replace(now);
            Ok(is_so)
        };
        match wait(SOON, is_so)? {
            true => Ok(()),
            false => Err("The screen did not take that.".to_string()),
        }
    });
    if let Err(why) = changed {
        // A slow screen may still do it, and then it looks as before right now.
        // So it is told all the same, and the timer stays and tells it once more.
        return Err(eval(&old, "The screen did not go back", sys).err().map_or(why.clone(), |more| format!("{why} {more}")));
    }
    before.after = after.into_inner();
    Ok(Done {
        back: Some(screen_back(&before)),
        keep: Some(KEEP),
        ..Done::default()
    })
}

/// Why the screen takes no other change right now. The one before it would take the
/// new one back as well.
pub fn may_go_back(sys: &dyn System) -> Option<String> {
    is_active(TIMER, sys).then(|| format!("The last change of the screen can still go back. Ask again in {KEEP} seconds."))
}

/// The sentence for a change of the screen that is not there any more: nobody kept
/// it, or somebody set the screen another way since. Undoing it would take away
/// what the user has now.
pub fn is_over(back: &[Back], sys: &dyn System, paths: &Paths) -> Option<&'static str> {
    let [Back::Deed { owner, what, was, .. }] = back else { return None };
    if owner != Owner::Screen.name() || what != SCREEN || is_active(TIMER, sys) {
        return None;
    }
    let before: Before = serde_json::from_value(was.clone()).ok()?;
    let file = match before.file {
        Lasts::Lua => monitors_lua(paths),
        Lasts::Saved => paths.omarchy_state.join("monitors/settings"),
    };
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let is_kept = before.lines.iter().filter_map(|line| line.new.as_deref()).any(|new| text.contains(new));
    let now = screens(sys).ok()?;
    let is_there = before.after.iter().all(|after| {
        now.iter()
            .find(|screen| screen.name == after.name)
            .is_none_or(|screen| screen.is_like(after) && screen.has_scale_of(after))
    });
    (!is_kept && !is_there).then_some("The screen is not that way any more, so nothing changed. Type undo once more for the change before it.")
}

/// Why this part of a change is left alone: somebody set the value another way
/// since, and undo would take that away. An output that is gone was not changed
/// by anybody, the sound had to go somewhere. `None` too when nobody noted what
/// the value became.
pub fn changed_since(back: &Back, sys: &dyn System) -> Option<String> {
    let Back::Deed { owner, what, was, .. } = back else { return None };
    if owner != Owner::Screen.name() {
        return None;
    }
    let (what, is_changed) = match what.as_str() {
        OUTPUT | INPUT => {
            let kind = if what == INPUT { Kind::In } else { Kind::Out };
            let (had, got) = (was["name"].as_str()?, was["to"].as_str()?);
            let now = default_of(kind, sys).ok()?;
            let is_there = devices(kind, sys).ok()?.iter().any(|sink| sink.name == got);
            (kind.says(), is_there && now != had && now != got)
        }
        CURSOR => {
            let was: Cursor = serde_json::from_value(was.clone()).ok()?;
            let got = was.to?;
            let now = cursor(sys).ok()?;
            ("size of the cursor", ![was.size, got].contains(&now.size) || ![was.apps, got].contains(&now.apps))
        }
        _ => return None,
    };
    is_changed.then(|| format!("The {what} was changed since, so it stays as it is"))
}

/// The old values come back from here, whether the box is open or not and whether
/// Makase runs or not. Without it nothing changes.
fn start_timer(old: &str, sys: &dyn System) -> Result<(), String> {
    let after = format!("--on-active={KEEP}s");
    let args = words(&[
        "--user",
        "--collect",
        "--unit=makase-screen",
        &after,
        // A timer may be a minute late without this.
        "--timer-property=AccuracySec=100ms",
        "--setenv=HYPRLAND_INSTANCE_SIGNATURE",
        "--setenv=XDG_RUNTIME_DIR",
        "hyprctl",
        "eval",
        old,
    ]);
    done("systemd-run", &args, "Nothing changed, because the timer that puts the screen back did not start", sys)
}

fn is_active(unit: &str, sys: &dyn System) -> bool {
    sys.ask("systemctl", &words(&["--user", "is-active", unit]))
        .is_ok_and(|out| matches!(out.stdout.trim(), "active" | "activating" | "deactivating"))
}

/// Stops the timer. False if it went off before, or was never there.
fn stop_timer(sys: &dyn System) -> bool {
    sys.run("systemctl", &words(&["--user", "stop", TIMER])).is_ok_and(|out| out.ok)
}

/// Runs Omarchy's command. It saves what it does, for every time the desktop
/// starts. So it gets a folder of its own to save it in, and `keep` copies what
/// it wrote.
fn omarchy(command: &[String], before: &mut Before, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    let folder = paths.state_dir.join("screen");
    let (own, real) = (folder.join("omarchy/monitors"), paths.omarchy_state.join("monitors"));
    let text = |path: PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let prepared = std::fs::remove_dir_all(&folder).or(Ok(())).and_then(|()| std::fs::create_dir_all(&own)).and_then(|()| {
        // The other one has the names that the lines go by.
        ["settings", "workspaces"].iter().try_for_each(|name| std::fs::write(own.join(name), text(real.join(name))))
    });
    prepared.map_err(|why| format!("The screen did not change: {why}"))?;
    [before.gdk] = given(["GDK_SCALE"], sys);
    let args = [&[format!("XDG_STATE_HOME={}", folder.display())], command].concat();
    let ran = done("env", &args, "The screen did not change", sys);
    before.lines = differing(&text(real.join("settings")), &text(own.join("settings")));
    let _ = std::fs::remove_dir_all(&folder);
    ran
}

/// The lines of two such files that are not the same. Each ends in the name of
/// its screen.
fn differing(old: &str, new: &str) -> Vec<Line> {
    let find = |text: &str, of: &str| text.lines().find(|line| screen_of(line) == of).map(String::from);
    let mut all: Vec<Line> = Vec::new();
    for of in new.lines().chain(old.lines()).map(screen_of).filter(|of| !of.is_empty()) {
        let line = Line {
            of: of.into(),
            old: find(old, of),
            new: find(new, of),
        };
        if line.old != line.new && !all.contains(&line) {
            all.push(line);
        }
    }
    all
}

fn screen_of(line: &str) -> &str {
    line.rsplit('\t').next().unwrap_or_default()
}

/// The comment at the end of Makase's line for a screen, before its name.
const MARK: &str = "-- makase:screen:";

fn monitors_lua(paths: &Paths) -> PathBuf {
    paths.hypr_dir.join("monitors.lua")
}

/// Puts the new lines where the old ones are, or the other way around. A line
/// that somebody changed since is left alone. Gives how many it wrote.
fn exchange(before: &Before, forth: bool, sys: &dyn System, paths: &Paths) -> Result<usize, String> {
    let mut wrote = 0;
    for line in &before.lines {
        let (from, to) = if forth { (&line.old, &line.new) } else { (&line.new, &line.old) };
        if [from, to].into_iter().flatten().any(|text| text.contains(['\n', '\r'])) {
            return Err("The line to write is broken.".into());
        }
        wrote += usize::from(match before.file {
            Lasts::Lua => swap_lua(&monitors_lua(paths), &line.of, from.as_deref(), to.as_deref(), sys)?,
            Lasts::Saved => swap_saved(&paths.omarchy_state.join("monitors/settings"), &line.of, from.as_deref(), to.as_deref())?,
        });
    }
    Ok(wrote)
}

/// The line of a screen in the file of Omarchy 4.6.
fn swap_saved(path: &Path, of: &str, from: Option<&str>, to: Option<&str>) -> Result<bool, String> {
    let wrong = |why: std::io::Error| format!("could not write {}: {why}", path.display());
    if !path.exists() {
        if from.is_some() {
            return Ok(false);
        }
        path.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(path, ""))
            .map_err(wrong)?;
    }
    for _ in 0..3 {
        let text = std::fs::read_to_string(path).map_err(wrong)?;
        if text.lines().find(|line| screen_of(line) == of) != from {
            return Ok(false);
        }
        let others = text.lines().filter(|line| screen_of(line) != of).chain(to);
        let next: String = others.flat_map(|line| [line, "\n"]).collect();
        if files::replace(path, &text, &next).map_err(wrong)?.is_some() {
            return Ok(true);
        }
    }
    Err(format!("Something else keeps writing {}.", path.display()))
}

/// The line that ends in the comment `mark`, in a file of the user.
fn swap_lua(path: &Path, mark: &str, from: Option<&str>, to: Option<&str>, sys: &dyn System) -> Result<bool, String> {
    let name = path.display();
    // Without the file the line is gone too.
    if from.is_some() && !path.exists() {
        return Ok(false);
    }
    for _ in 0..3 {
        let text = std::fs::read_to_string(path).map_err(|why| format!("could not read {name}: {why}"))?;
        let at = lua::marked(&text, mark, from);
        if at.clone().map(|at| text[at].trim()) != from {
            return Ok(false);
        }
        let room = || {
            lua::room_for_a_line(&text)
                .map(|at| at..at)
                .ok_or(format!("Makase cannot tell where a line goes in {name}."))
        };
        let at = at.map_or_else(room, Ok)?;
        let (head, tail) = (&text[..at.start], &text[at.end..]);
        let gap = if head.is_empty() || head.ends_with('\n') || to.is_none() { "" } else { "\n" };
        let next = format!("{head}{gap}{}{tail}", to.map(|line| format!("{line}\n")).unwrap_or_default());
        lua::accepts(path, &next, sys)?;
        if files::replace(path, &text, &next).map_err(|why| format!("could not write {name}: {why}"))?.is_some() {
            return Ok(true);
        }
    }
    Err(format!("Something else keeps writing {name}."))
}

/// Makes the screen as it was. It is no error when the timer did that before.
fn put_back(before: &Before, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    let now = screens(sys)?;
    let goal = if is_active(TIMER, sys) {
        // Nobody kept it yet, so it goes back the way the timer does it.
        Before {
            after: Vec::new(),
            ..before.clone()
        }
        .goal(&now)
    } else {
        before.goal(&now)
    };
    let is_so = |now: &[Screen], like: fn(&Screen, &Screen) -> bool| {
        goal.iter()
            .all(|goal| now.iter().find(|screen| screen.name == goal.name).is_none_or(|screen| like(screen, goal)))
    };
    if !is_so(&now, Screen::is) {
        eval(&line_of(&goal), "The screen did not go back", sys)?;
        // Hyprland may move a screen a little, so only the picture counts here.
        if !wait(SOON, || Ok(is_so(&screens(sys)?, Screen::is_like)))? {
            return Err("The screen did not go back.".into());
        }
    }
    // Only a change that somebody kept is in the file.
    let kept = exchange(before, false, sys, paths)? > 0;
    if let Some(gdk) = before.gdk.as_deref().filter(|gdk| kept && number(gdk).is_some()) {
        let _ = eval(&format!("hl.env(\"GDK_SCALE\", \"{gdk}\")"), "", sys);
    }
    // Last, because it goes off if the lines above fail.
    stop_timer(sys);
    Ok(())
}

/// Omarchy's own way to bring that up to date after its file changed.
const GDK: &str = "if o.monitor_settings and o.monitor_settings.update_gdk_scale then o.monitor_settings.update_gdk_scale() end";

/// `makase keep <plan id>`: stops the timer that would put the screen back.
/// Gives the sentence for the box.
pub fn keep(id: &str, sys: &dyn System, paths: &Paths) -> Result<String, String> {
    let of = |entry: journal::Entry| {
        let was = entry.back.iter().find_map(|back| match back {
            Back::Deed { owner, what, was, .. } if owner == Owner::Screen.name() && what == SCREEN => Some(was.clone()),
            _ => None,
        })?;
        Some((entry.id, was))
    };
    // The timer belongs to the last one.
    let last = journal::changes(paths).into_iter().filter_map(of).next_back();
    let was = last.filter(|(last, _)| last == id).ok_or("There is nothing to keep.")?.1;
    let before: Before = serde_json::from_value(was).map_err(|_| "How the screen was is not known.")?;
    const LATE: &str = "That was too late. The screen is as it was before.";
    // It may have gone off right before that. Then the screen goes back, however it
    // is at this moment.
    if !stop_timer(sys) || is_active(SERVICE, sys) {
        return Ok(LATE.into());
    }
    let now = screens(sys)?;
    if before.screens.iter().all(|old| now.iter().any(|screen| screen.name == old.name && screen.is_like(old))) {
        return Ok(LATE.into());
    }
    let not_saved = |why: &str| Ok(format!("The screen stays this way until Hyprland starts again. Makase could not save it: {why}"));
    match exchange(&before, true, sys, paths) {
        Err(why) => return not_saved(&why),
        Ok(wrote) if wrote < before.lines.len() => return not_saved("something else has changed how this screen is set up."),
        Ok(_) => {}
    }
    if before.file == Lasts::Saved {
        let _ = eval(GDK, "", sys);
    }
    Ok("The screen stays this way.".into())
}

/// The sizes that "bigger" and "smaller" go through.
const SIZES: &[u32] = &[16, 24, 32, 48, 64, 96];
const CURSOR_MARK: &str = "-- makase:cursor";
const DESKTOP: &str = "org.gnome.desktop.interface";

/// The cursor as it is now. This is `was` in the journal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Cursor {
    size: u32,
    /// What apps of GTK go by.
    apps: u32,
    theme: String,
    /// Makase's line in the user's file, before the change and after it.
    line: Option<Line>,
    /// The size it got. A release before 0.8.0 does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to: Option<u32>,
}

fn cursor(sys: &dyn System) -> Result<Cursor, String> {
    let setting = |name: &str| {
        sys.ask("gsettings", &words(&["get", DESKTOP, name]))
            .ok()
            .filter(|out| out.ok)
            .map(|out| out.stdout.trim().trim_matches('\'').to_string())
    };
    let [own, x11, theme, x11_theme] = given(["HYPRCURSOR_SIZE", "XCURSOR_SIZE", "HYPRCURSOR_THEME", "XCURSOR_THEME"], sys);
    let size = |text: Option<String>| text.and_then(|text| text.parse().ok()).filter(|size| (1..=512).contains(size));
    let apps = size(setting("cursor-size"));
    let now = size(own).or(size(x11)).or(apps).ok_or("The desktop did not say how big the cursor is.")?;
    let theme = theme.or(x11_theme).or(setting("cursor-theme")).filter(|theme| !theme.is_empty());
    let theme = theme.unwrap_or("default".into());
    if !is_theme(&theme) {
        return Err("The cursor has a theme with a name that Makase does not use in a command.".into());
    }
    Ok(Cursor {
        size: now,
        apps: apps.unwrap_or(now),
        theme,
        line: None,
        to: None,
    })
}

/// A name that can go into a request. The last word there is the size and all
/// before it is the name, so it may have single spaces in it. What comes before a
/// `/` would change what Hyprland answers.
fn is_theme(name: &str) -> bool {
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b" ._-+()".contains(&byte);
    !name.is_empty() && name.bytes().all(plain) && name.split(' ').all(|word| !word.is_empty())
}

/// The size a card asks for. `None` at the end of `SIZES`.
fn cursor_to(deed: &Deed, now: u32) -> Result<Option<u32>, String> {
    Ok(match deed.card.id {
        "cursor.bigger" => SIZES.iter().find(|size| **size > now).copied(),
        "cursor.smaller" => SIZES.iter().rfind(|size| **size < now).copied(),
        _ => {
            let size = deed.with.first().and_then(|size| size.parse().ok()).filter(|size| (CURSOR_MIN..=CURSOR_MAX).contains(size));
            Some(size.ok_or("That is no size for a cursor.")? as u32)
        }
    })
}

/// What Omarchy sets.
pub const CURSOR_USUAL: i64 = 24;
pub const CURSOR_MIN: i64 = 12;
pub const CURSOR_MAX: i64 = 128;

fn cursor_line(size: u32) -> String {
    format!("hl.env(\"XCURSOR_SIZE\", \"{size}\") hl.env(\"HYPRCURSOR_SIZE\", \"{size}\")")
}

fn cursor_file(paths: &Paths) -> PathBuf {
    paths.hypr_dir.join("looknfeel.lua")
}

fn resize(now: &Cursor, to: u32, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    let path = cursor_file(paths);
    let text = std::fs::read_to_string(&path).map_err(|why| format!("could not read {}: {why}", path.display()))?;
    let old = lua::marked(&text, CURSOR_MARK, None).map(|at| text[at].trim().to_string());
    let new = format!("{} {CURSOR_MARK}", cursor_line(to));
    swap_lua(&path, CURSOR_MARK, old.as_deref(), Some(&new), sys)?;
    let before = Cursor {
        line: Some(Line {
            of: CURSOR_MARK.into(),
            old,
            new: Some(new),
        }),
        to: Some(to),
        ..now.clone()
    };
    if let Err(why) = show_cursor(to, to, &now.theme, sys) {
        return Err(cursor_back(&before, sys, paths).err().map_or(why.clone(), |more| format!("{why} {more}")));
    }
    Ok(Done {
        back: Some(deed_back(CURSOR, json!(before))),
        ..Done::default()
    })
}

/// The cursor on the screen now, in the apps that are open and in those that
/// open later.
fn show_cursor(size: u32, apps: u32, theme: &str, sys: &dyn System) -> Result<(), String> {
    let said = sys.hypr(&format!("setcursor {theme} {size}")).map_err(|why| format!("The cursor did not change: {why}"))?;
    if said.trim() != "ok" {
        return Err(format!("The cursor did not change: {}", clean(&said)));
    }
    eval(&cursor_line(size), "The cursor did not change", sys)?;
    let args = words(&["set", DESKTOP, "cursor-size", &apps.to_string()]);
    done("gsettings", &args, "The cursor did not change in every app", sys)
}

fn cursor_back(was: &Cursor, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    if !is_theme(&was.theme) {
        return Err("How the cursor looked is not known.".into());
    }
    if let Some(Line { old, new, .. }) = &was.line {
        swap_lua(&cursor_file(paths), CURSOR_MARK, new.as_deref(), old.as_deref(), sys)?;
    }
    show_cursor(was.size, was.apps, &was.theme, sys)
}

const SET_SINK: &str = "omarchy-audio-output-set-default";
const SET_SOURCE: &str = "omarchy-audio-input-set-default";

/// The name of the output or the microphone in use.
fn default_of(kind: Kind, sys: &dyn System) -> Result<String, String> {
    let (ask, silent) = match kind {
        Kind::Out => ("get-default-sink", "The sound server did not say where the sound comes out."),
        Kind::In => ("get-default-source", "The sound server did not say which microphone is in use."),
    };
    match sys.ask("pactl", &words(&[ask])) {
        Ok(out) if out.ok => Ok(out.stdout.trim().into()),
        _ => Err(silent.into()),
    }
}

/// Omarchy's command moves what plays or records now too. It says nothing of a
/// name that is wrong, so the answer comes from the sound server.
fn switch_to(kind: Kind, name: &str, sys: &dyn System) -> Result<(), String> {
    let all = devices(kind, sys)?;
    let sink = all.iter().find(|sink| sink.name == name).ok_or_else(|| format!("That {} is gone.", kind.says()))?;
    let set = if kind == Kind::In { SET_SOURCE } else { SET_SINK };
    done(set, &words(&[&sink.node, &sink.name]), &format!("The {} did not change", kind.says()), sys)?;
    if wait(Duration::from_secs(1), || Ok(default_of(kind, sys)? == name))? {
        return Ok(());
    }
    Err(match kind {
        Kind::Out => format!("The sound does not come from {}.", sink.says),
        Kind::In => format!("The microphone in use is not {}.", sink.says),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{self, tests::Kit, Read};
    use crate::journal::{Entry, Undo, Way};
    use crate::plan::{self, Outcome};
    use crate::reader;
    use crate::system::fake::temp_paths;
    use crate::system::Output;
    use std::cell::Cell;
    use std::collections::BTreeMap;

    /// A desktop that does what it is told.
    struct Desk {
        screens: RefCell<Vec<Json>>,
        /// What the timer starts when it goes off.
        timer: RefCell<Option<String>>,
        /// The next look at what the timer runs finds it at work.
        goes_back: Cell<bool>,
        /// What Hyprland gives to what it starts.
        given: RefCell<BTreeMap<String, String>>,
        settings: RefCell<BTreeMap<String, String>>,
        /// As `setcursor` got it.
        cursor: RefCell<String>,
        sinks: RefCell<Json>,
        default: RefCell<String>,
        sources: RefCell<Json>,
        mic: RefCell<String>,
        /// A call with this in it says `ok` and does nothing.
        stuck: Cell<&'static str>,
        /// A call with this in it fails.
        broken: Cell<&'static str>,
        calls: RefCell<Vec<String>>,
    }

    fn a_screen(name: &str, at: i64, focused: bool) -> Json {
        json!({
            "name": name, "description": format!("Maker {name}"), "width": 2560, "height": 1440, "refreshRate": 143.998, "x": at, "y": 0,
            "scale": 1.33, "transform": 0, "focused": focused, "mirrorOf": "none",
            "availableModes": ["2560x1440@144.00Hz", "2560x1440@59.95Hz", "1920x1080@144.00Hz", "1920x1080@60.00Hz", "1920x1080@59.94Hz", "3440x1440@74.99Hz"],
        })
    }

    fn a_sink(index: u32, name: &str, says: &str, more: Json) -> Json {
        let mut sink = json!({ "index": index, "name": name, "description": says, "ports": [], "active_port": null, "properties": {} });
        sink.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        sink
    }

    fn desk() -> Desk {
        let pairs = |list: &[(&str, &str)]| list.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect();
        let port = |name: &str, kind: &str, there: &str| json!({ "name": name, "description": kind, "type": kind, "availability": there });
        Desk {
            screens: RefCell::new(vec![a_screen("DP-1", 0, true)]),
            timer: RefCell::default(),
            goes_back: Cell::default(),
            given: RefCell::new(pairs(&[("GDK_SCALE", "2"), ("XCURSOR_SIZE", "24"), ("HYPRCURSOR_SIZE", "24")])),
            settings: RefCell::new(pairs(&[("cursor-size", "24"), ("cursor-theme", "'default'")])),
            cursor: RefCell::default(),
            sinks: RefCell::new(json!([
                a_sink(
                    50,
                    "alsa_output.pci-0000_00_1f.3.analog-stereo",
                    "Built-in Audio Analog Stereo",
                    json!({
                        "ports": [port("speaker", "Speaker", "availability unknown"), port("plug", "Headphones", "not available")], "active_port": "speaker",
                        "properties": { "device.form_factor": "internal" },
                    })
                ),
                a_sink(
                    51,
                    "alsa_output.pci-0000_01_00.1.hdmi-stereo",
                    "GPU HDMI",
                    json!({ "ports": [port("hdmi", "HDMI", "available")], "active_port": "hdmi" })
                ),
                a_sink(
                    52,
                    "bluez_output.AA_BB.1",
                    "Sony WH-1000XM4",
                    json!({ "properties": { "device.form_factor": "headphone", "device.bus": "bluetooth", "object.id": "91" } })
                ),
                a_sink(53, "alsa_output.usb-Dock.analog", "Dock", json!({ "ports": [port("line", "Line", "not available")] })),
            ])),
            default: RefCell::new("alsa_output.pci-0000_00_1f.3.analog-stereo".into()),
            sources: RefCell::new(json!([
                a_sink(
                    60,
                    "alsa_output.pci-0000_00_1f.3.analog-stereo.monitor",
                    "Monitor of Built-in Audio Analog Stereo",
                    json!({ "properties": { "device.class": "monitor" } })
                ),
                a_sink(
                    61,
                    "alsa_input.pci-0000_00_1f.3.analog-stereo",
                    "Built-in Audio Analog Stereo",
                    json!({ "properties": { "device.form_factor": "internal" } })
                ),
                a_sink(
                    62,
                    "alsa_input.usb-Blue_Yeti-00.analog-stereo",
                    "Yeti Stereo Microphone",
                    json!({ "properties": { "object.id": "70" } })
                ),
                a_sink(
                    63,
                    "alsa_input.usb-Logitech_C920-02.analog-stereo",
                    "HD Pro Webcam C920",
                    json!({ "properties": { "device.form_factor": "webcam" } })
                ),
                a_sink(
                    64,
                    "bluez_input.AA_BB.0",
                    "Jabra Evolve",
                    json!({ "properties": { "device.form_factor": "headset", "device.bus": "bluetooth" } })
                ),
            ])),
            mic: RefCell::new("alsa_input.pci-0000_00_1f.3.analog-stereo".into()),
            stuck: Cell::new("nothing"),
            broken: Cell::new("nothing"),
            calls: RefCell::default(),
        }
    }

    /// The value of `name = "..."` in a table of Lua, or of `name = 5`.
    fn field<'a>(table: &'a str, name: &str) -> &'a str {
        let rest = &table[table.find(&format!("{name} = ")).unwrap() + name.len() + 3..];
        let rest = rest.strip_prefix('"').unwrap_or(rest);
        &rest[..rest.find(['"', ',', ' ']).unwrap()]
    }

    impl Desk {
        fn set(&self, name: &str, mode: &str, turn: Option<u64>) {
            let mode = Mode::of(mode).unwrap();
            for screen in self.screens.borrow_mut().iter_mut().filter(|screen| screen["name"] == name) {
                screen["width"] = json!(mode.size[0]);
                screen["height"] = json!(mode.size[1]);
                screen["refreshRate"] = json!(rate_of(&mode.rate));
                screen["transform"] = json!(turn.unwrap_or(screen["transform"].as_u64().unwrap()));
            }
        }

        fn eval(&self, line: &str) -> String {
            if let Some(read) = line.strip_prefix(&format!("error(\"{GIVEN}\" .. ")) {
                let names = read.split("os.getenv(\"").skip(1).map(|rest| rest.split('"').next().unwrap());
                let given = self.given.borrow();
                let values: String = names.map(|name| format!("{}|", given.get(name).map_or("nil", String::as_str))).collect();
                return format!("error: [string \"return error(\"{GIVEN}\" .. tostring(os.g...\"]:1: {GIVEN}{values}");
            }
            for table in line.split("hl.monitor(").skip(1) {
                self.set(field(table, "output"), field(table, "mode"), field(table, "transform").parse().ok());
            }
            for call in line.split("hl.env(\"").skip(1) {
                let [name, value] = [0, 2].map(|at| call.split('"').nth(at).unwrap().to_string());
                self.given.borrow_mut().insert(name, value);
            }
            "ok".into()
        }

        /// Fifteen seconds go by.
        fn goes_off(&self) {
            if let Some(line) = self.timer.take() {
                self.eval(&line);
            }
        }

        fn shows(&self) -> String {
            let screen = self.screens.borrow()[0].clone();
            format!("{}x{} {} {}", screen["width"], screen["height"], screen["refreshRate"], screen["transform"])
        }

        fn ran(&self, what: &str) -> bool {
            self.calls.borrow().iter().any(|call| call.contains(what))
        }
    }

    impl System for Desk {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let line = format!("{program} {}", args.join(" "));
            self.calls.borrow_mut().push(line.clone());
            let ok = |stdout: String| {
                Ok(Output {
                    ok: true,
                    stdout,
                    ..Output::default()
                })
            };
            let fails = |stderr: &str| {
                let stderr = stderr.to_string();
                Ok(Output { stderr, ..Output::default() })
            };
            if line.contains(self.broken.get()) {
                return fails("it broke");
            }
            if line.contains(self.stuck.get()) {
                return ok("ok".into());
            }
            match (program, args.as_slice()) {
                ("systemd-run", [.., "hyprctl", "eval", old]) => {
                    *self.timer.borrow_mut() = Some(old.to_string());
                    ok(String::new())
                }
                ("systemctl", ["--user", "is-active", TIMER]) if self.timer.borrow().is_some() => ok("active\n".into()),
                ("systemctl", ["--user", "is-active", SERVICE]) if self.goes_back.take() => ok("activating\n".into()),
                ("systemctl", ["--user", "is-active", _]) => fails("inactive"),
                ("systemctl", ["--user", "stop", TIMER]) => match self.timer.take() {
                    Some(_) => ok(String::new()),
                    None => fails("Unit makase-screen.timer not loaded."),
                },
                ("hyprctl", ["eval", line]) => ok(self.eval(line)),
                ("env", [state, command, "--monitor", name, value]) => {
                    let mode = |screen: &Json| format!("{}x{}@{}", screen["width"], screen["height"], screen["refreshRate"]);
                    if *command == RESOLUTION {
                        self.set(name, value, None);
                    } else {
                        let now = mode(&self.screens.borrow()[0]);
                        self.set(name, &now, Some(value.parse::<u64>().unwrap() / 90));
                    }
                    let path = Path::new(state.strip_prefix("XDG_STATE_HOME=").unwrap()).join("omarchy/monitors/settings");
                    let own = format!("Maker {name}");
                    let saved = std::fs::read_to_string(&path).unwrap();
                    let screen = self.screens.borrow()[0].clone();
                    let others = saved.lines().filter(|line| screen_of(line) != own).map(|line| format!("{line}\n"));
                    let new = format!("{}\t\t1.333333\t{}\t{own}\n", mode(&screen), screen["transform"]);
                    std::fs::write(&path, others.chain([new]).collect::<String>()).unwrap();
                    ok(String::new())
                }
                ("gsettings", ["get", _, name]) => ok(format!("{}\n", self.settings.borrow()[*name])),
                ("gsettings", ["set", _, name, value]) => {
                    self.settings.borrow_mut().insert(name.to_string(), value.to_string());
                    ok(String::new())
                }
                ("env", ["LC_ALL=C", "pactl", .., "sources"]) => ok(self.sources.borrow().to_string()),
                ("env", ["LC_ALL=C", "pactl", ..]) => ok(self.sinks.borrow().to_string()),
                ("pactl", ["get-default-source"]) => ok(format!("{}\n", self.mic.borrow())),
                (SET_SOURCE, [_, name]) => {
                    *self.mic.borrow_mut() = name.to_string();
                    ok(String::new())
                }
                ("pactl", ["get-default-sink"]) => ok(format!("{}\n", self.default.borrow())),
                (SET_SINK, [_, name]) => {
                    *self.default.borrow_mut() = name.to_string();
                    ok(String::new())
                }
                ("omarchy-audio-tuning", _) => ok("alsa_output.pci-0000_00_1f.3.analog-stereo\n".into()),
                // There is no compiler for Lua here.
                _ => Err(std::io::ErrorKind::NotFound.into()),
            }
        }

        fn hypr(&self, request: &str) -> std::io::Result<String> {
            self.calls.borrow_mut().push(request.into());
            if request == "j/monitors" {
                return Ok(json!(*self.screens.borrow()).to_string());
            }
            *self.cursor.borrow_mut() = request.strip_prefix("setcursor ").unwrap().into();
            Ok("ok".into())
        }
    }

    /// Omarchy 4.6, with the saved line of another screen.
    fn paths() -> Paths {
        let mut paths = temp_paths();
        let root = paths.home.join("omarchy");
        paths.menus = vec![root.join("default/omarchy/omarchy-menu.jsonc")];
        for name in [RESOLUTION, ROTATE] {
            std::fs::create_dir_all(root.join("bin")).unwrap();
            std::fs::write(root.join("bin").join(name), "").unwrap();
        }
        std::fs::create_dir_all(paths.omarchy_state.join("monitors")).unwrap();
        std::fs::write(saved(&paths), OTHER).unwrap();
        paths
    }

    const OTHER: &str = "3840x2160@60\t\t2\t0\tMaker of another\n";

    fn saved(paths: &Paths) -> PathBuf {
        paths.omarchy_state.join("monitors/settings")
    }

    fn read(path: PathBuf) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    fn planned(card: &str, with: &str, desk: &Desk, paths: &Paths) -> Result<Planned, String> {
        let with: Vec<String> = [with].iter().filter(|with| !with.is_empty()).map(|with| with.to_string()).collect();
        crate::deed::plan(&Deed::of(card, &with, None)?, desk, paths)
    }

    /// As `apply` does it, with an entry in the journal at the end.
    fn does(card: &str, with: &str, id: &str, desk: &Desk, paths: &Paths) -> Result<(Done, Back), String> {
        let with: Vec<String> = [with].iter().filter(|with| !with.is_empty()).map(|with| with.to_string()).collect();
        let deed = Deed::of(card, &with, None)?;
        let back = way_back(&deed, desk, paths)?;
        let done = run(&deed, desk, paths)?;
        let back = done.back.clone().unwrap_or(back);
        let way = Way {
            undo: Undo::None,
            back: back.clone(),
        };
        journal::record_applied(paths, Entry::new(id.into(), "x", vec![way]), &[])?;
        Ok((done, back))
    }

    fn undo(way: &Back, desk: &Desk, paths: &Paths) -> Result<(), String> {
        let Back::Deed { what, was, .. } = way else { panic!("{way:?}") };
        assert!(knows(what));
        // It went through the journal.
        let was: Json = serde_json::from_str(&was.to_string()).unwrap();
        back(what, None, &was, desk, paths)
    }

    const AS_IT_WAS: &str = "2560x1440 143.998 0";
    const WENT_BACK: &str = "2560x1440 144.0 0";

    #[test]
    fn the_timer_is_there_before_the_change_and_brings_the_old_values_back() {
        for new in [true, false] {
            let (desk, paths) = (desk(), if new { paths() } else { temp_paths() });
            let (done, way) = does("screen.size", "1920x1080", "a", &desk, &paths).unwrap();
            assert_eq!((done.keep, desk.shows().as_str()), (Some(KEEP), "1920x1080 144.0 0"));
            let calls = desk.calls.borrow().clone();
            let place = |what: &str| calls.iter().position(|call| call.contains(what)).unwrap();
            let change = if new {
                "omarchy-hyprland-monitor-resolution --monitor DP-1 1920x1080@144.00"
            } else {
                "hyprctl eval hl.monitor"
            };
            let timer = place("systemd-run --user --collect --unit=makase-screen --on-active=15s ");
            assert!(
                calls[timer].contains("mode = \"2560x1440@144.00\", position = \"0x0\", scale = 1.333333, transform = 0"),
                "{}",
                calls[timer]
            );
            assert!(timer < calls.iter().rposition(|call| call.contains(change)).unwrap(), "{calls:#?}");
            // Nothing that outlives the desktop has it yet.
            assert_eq!(std::fs::read_to_string(saved(&paths)).unwrap_or_default(), if new { OTHER } else { "" });

            desk.goes_off();
            assert_eq!(desk.shows(), WENT_BACK);
            assert_eq!(keep("a", &desk, &paths), Ok("That was too late. The screen is as it was before.".into()));
            assert_eq!(journal::changes(&paths).len(), 1, "the journal still has it");
            desk.calls.borrow_mut().clear();
            assert_eq!(undo(&way, &desk, &paths), Ok(()));
            assert!(!desk.ran("eval"), "{:?}", desk.calls);
        }
    }

    #[test]
    fn nothing_changes_without_the_timer() {
        let (desk, paths) = (desk(), paths());
        desk.broken.set("systemd-run");
        let why = does("screen.size", "1920x1080", "a", &desk, &paths).unwrap_err();
        assert_eq!(why, "Nothing changed, because the timer that puts the screen back did not start: it broke");
        assert_eq!(desk.shows(), AS_IT_WAS);
        assert!(!desk.ran("omarchy") && !desk.calls.borrow().iter().any(|call| call.starts_with("hyprctl")));
    }

    #[test]
    fn one_that_is_kept_stays_and_goes_back_with_undo() {
        let (desk, paths) = (desk(), paths());
        let (_, way) = does("screen.rate", "59.95", "a", &desk, &paths).unwrap();
        assert!(desk.ran("monitor-resolution --monitor DP-1 2560x1440@59.95"));
        assert_eq!(keep("b", &desk, &paths), Err("There is nothing to keep.".into()));
        assert_eq!(keep("a", &desk, &paths), Ok("The screen stays this way.".into()));
        desk.goes_off();
        assert_eq!(desk.shows(), "2560x1440 59.95 0");
        assert_eq!(read(saved(&paths)), format!("{OTHER}2560x1440@59.95\t\t1.333333\t0\tMaker DP-1\n"));
        assert!(desk.ran("update_gdk_scale") && !paths.state_dir.join("screen").exists());
        desk.given.borrow_mut().insert("GDK_SCALE".into(), "1".into());

        assert_eq!(undo(&way, &desk, &paths), Ok(()));
        assert_eq!((desk.shows().as_str(), read(saved(&paths)).as_str()), (WENT_BACK, OTHER));
        assert_eq!(desk.given.borrow()["GDK_SCALE"], "2");
    }

    #[test]
    fn before_omarchy_4_6_it_lasts_by_a_line_in_the_users_file() {
        let (desk, paths) = (desk(), temp_paths());
        std::fs::write(monitors_lua(&paths), "-- mine\n").unwrap();
        let (_, way) = does("screen.turn", "90", "a", &desk, &paths).unwrap();
        assert_eq!((desk.shows().as_str(), read(monitors_lua(&paths)).as_str()), ("2560x1440 144.0 1", "-- mine\n"));
        keep("a", &desk, &paths).unwrap();
        let line = |rest: &str| format!("-- mine\nhl.monitor({{ output = \"DP-1\", mode = \"2560x1440@{rest} }}) -- makase:screen:DP-1\n");
        let turned = line("144.00\", position = \"auto\", scale = 1.333333, transform = 1");
        assert_eq!(read(monitors_lua(&paths)), turned);

        let (_, second) = does("screen.turn", "180", "b", &desk, &paths).unwrap();
        keep("b", &desk, &paths).unwrap();
        assert_eq!(read(monitors_lua(&paths)), turned.replace("transform = 1", "transform = 2"));
        undo(&second, &desk, &paths).unwrap();
        assert_eq!((desk.shows().as_str(), read(monitors_lua(&paths))), ("2560x1440 144.0 1", turned));
        undo(&way, &desk, &paths).unwrap();
        assert_eq!((desk.shows().as_str(), read(monitors_lua(&paths)).as_str()), (WENT_BACK, "-- mine\n"));

        // Without the file it still stays for now, and the box says so.
        std::fs::remove_file(monitors_lua(&paths)).unwrap();
        let (_, way) = does("screen.turn", "90", "c", &desk, &paths).unwrap();
        let said = keep("c", &desk, &paths).unwrap();
        assert!(said.starts_with("The screen stays this way until Hyprland starts again."), "{said}");
        assert_eq!(undo(&way, &desk, &paths), Ok(()));
    }

    #[test]
    fn escape_goes_back_at_once_and_stops_the_timer() {
        let (desk, paths) = (desk(), paths());
        let (_, way) = does("screen.turn", "180", "a", &desk, &paths).unwrap();
        assert_eq!(undo(&way, &desk, &paths), Ok(()));
        assert!(desk.timer.borrow().is_none());
        assert_eq!((desk.shows().as_str(), read(saved(&paths)).as_str()), (WENT_BACK, OTHER));
        // When that fails, the timer is still there to do it.
        let (_, way) = does("screen.turn", "180", "b", &desk, &paths).unwrap();
        desk.broken.set("hyprctl eval");
        assert_eq!(undo(&way, &desk, &paths), Err("The screen did not go back: it broke".into()));
        assert!(desk.timer.borrow().is_some());
        desk.goes_off();
        assert_eq!(desk.shows(), WENT_BACK);
    }

    /// Undo is then for the change before it, and takes nothing away.
    #[test]
    fn one_that_nobody_kept_is_over() {
        for new in [true, false] {
            let (desk, paths) = (desk(), if new { paths() } else { temp_paths() });
            let (_, way) = does("screen.size", "1920x1080", "a", &desk, &paths).unwrap();
            let is_over = || is_over(std::slice::from_ref(&way), &desk, &paths).is_some();
            assert!(!is_over(), "it can still be kept");
            desk.goes_off();
            assert!(is_over());
            let why = crate::apply::undo(&desk, &paths).unwrap_err();
            assert!(why.contains("Type undo once more"), "{why}");
            assert!(journal::last_change(&paths).is_none(), "the one before it is next");
        }
        let (desk, paths) = (desk(), paths());
        let (_, way) = does("screen.size", "1920x1080", "a", &desk, &paths).unwrap();
        keep("a", &desk, &paths).unwrap();
        desk.goes_off();
        assert_eq!(is_over(&[way], &desk, &paths), None, "it was kept");
    }

    /// Hyprland has its order by then, and the screen takes a moment more.
    #[test]
    fn one_that_goes_back_at_this_moment_is_not_kept() {
        let (desk, paths) = (desk(), paths());
        does("screen.size", "1920x1080", "a", &desk, &paths).unwrap();
        desk.goes_back.set(true);
        assert_eq!(keep("a", &desk, &paths), Ok("That was too late. The screen is as it was before.".into()));
        assert_eq!(read(saved(&paths)), OTHER);
    }

    #[test]
    fn a_second_change_waits_for_the_first() {
        let (desk, paths) = (desk(), paths());
        does("screen.size", "1920x1080", "a", &desk, &paths).unwrap();
        let why = does("screen.turn", "180", "b", &desk, &paths).unwrap_err();
        assert_eq!(why, "The last change of the screen can still go back. Ask again in 15 seconds.");
        assert_eq!(desk.shows(), "1920x1080 144.0 0");
    }

    #[test]
    fn a_screen_that_says_ok_and_does_nothing_is_an_error() {
        for (stuck, broken, says) in [
            (RESOLUTION, "nothing", "The screen did not take that."),
            ("nothing", RESOLUTION, "The screen did not change: it broke"),
        ] {
            let (desk, paths) = (desk(), paths());
            desk.stuck.set(stuck);
            desk.broken.set(broken);
            assert_eq!(does("screen.size", "1920x1080", "a", &desk, &paths).unwrap_err(), says);
            assert!(journal::changes(&paths).is_empty());
            // It may come late. The screen was told to go back, and the timer is
            // there to tell it again.
            assert!(desk.ran("hyprctl eval hl.monitor"));
            desk.set("DP-1", "1920x1080@144.00", None);
            desk.goes_off();
            assert_eq!((desk.shows().as_str(), read(saved(&paths)).as_str()), (WENT_BACK, OTHER));
        }
    }

    #[test]
    fn the_plan_of_a_screen_says_what_is_there_now() {
        let (desk, paths) = (desk(), paths());
        let plan = planned("screen.size", "1920x1080", &desk, &paths).unwrap();
        assert_eq!(plan.detail, "omarchy-hyprland-monitor-resolution --monitor DP-1 1920x1080@144.00");
        assert_eq!(
            plan.about.as_deref(),
            Some("DP-1, now 2560x1440 at 144 Hz. It goes back after 15 seconds unless you keep it.")
        );
        // The rate it has, where the size has it, and the fastest where not.
        assert!(planned("screen.size", "3440x1440", &desk, &paths).unwrap().detail.ends_with("3440x1440@74.99"));
        let so = |card, with| planned(card, with, &desk, &paths).unwrap().already;
        assert_eq!(so("screen.size", "2560x1440").as_deref(), Some("The screen is 2560x1440 already."));
        assert_eq!(so("screen.rate", "144.00").as_deref(), Some("The screen runs at 144 Hz already."));
        assert_eq!(so("screen.turn", "0").as_deref(), Some("The screen is turned upright already."));
        assert_eq!(planned("screen.turn", "270", &desk, &paths).unwrap().says, ["to the right"]);
        let both = planned("screen.size", "1920x1080@59.94", &desk, &paths).unwrap();
        assert!(both.says == ["1920x1080 at 59.94 Hz"] && both.detail.ends_with("1920x1080@59.94"), "{both:?}");
        assert!(planned("screen.size", "1920x1080@75", &desk, &paths).is_err());
        // A saved plan may name anything.
        for (card, with) in [("screen.size", "1x1"), ("screen.size", "x"), ("screen.rate", "60\" })"), ("screen.turn", "45")] {
            assert!(planned(card, with, &desk, &paths).is_err() && does(card, with, "a", &desk, &paths).is_err(), "{with}");
        }
        desk.screens.borrow_mut()[0]["name"] = json!("DP-1\" }) os.exit()");
        assert!(planned("screen.turn", "90", &desk, &paths).is_err() && does("screen.turn", "90", "a", &desk, &paths).is_err());
        assert!(!desk.ran("systemd-run"));
    }

    #[test]
    fn two_rates_that_are_near_each_other_are_two() {
        let (desk, paths) = (desk(), paths());
        desk.set("DP-1", "1920x1080@60.00", None);
        assert_eq!(planned("screen.rate", "59.94", &desk, &paths).unwrap().already, None);
        assert!(planned("screen.rate", "60.00", &desk, &paths).unwrap().already.is_some());
        let (_, way) = does("screen.rate", "59.94", "a", &desk, &paths).unwrap();
        keep("a", &desk, &paths).unwrap();
        assert_eq!(desk.shows(), "1920x1080 59.94 0");
        undo(&way, &desk, &paths).unwrap();
        assert_eq!(desk.shows(), "1920x1080 60.0 0");
        // Another size keeps the rate that is nearest.
        desk.set("DP-1", "2560x1440@59.95", None);
        assert!(planned("screen.size", "1920x1080", &desk, &paths).unwrap().detail.ends_with("1920x1080@59.94"));
        // One that did nothing did not do the other.
        desk.set("DP-1", "1920x1080@60.00", None);
        desk.stuck.set(RESOLUTION);
        assert_eq!(does("screen.rate", "59.94", "b", &desk, &paths).unwrap_err(), "The screen did not take that.");
    }

    #[test]
    fn a_change_of_the_screen_is_no_part_of_a_list() {
        let kit = Kit::new();
        let deed = |card: &str, with: &str| Action::Do {
            card: card.into(),
            with: vec![with.into()],
            on: None,
        };
        let build = |actions: &[Action]| plan::build("ab12", actions, &kit.catalog, &desk(), &paths()).unwrap();
        let turn = deed("screen.turn", "90");
        for other in [deed("screen.size", "1920x1080"), deed("cursor.set", "32")] {
            let Outcome::Question(why) = build(&[other, turn.clone()]) else { panic!() };
            assert!(why.starts_with("The screen changes alone, because it goes back unless you keep it."), "{why}");
        }
        assert!(matches!(build(&[turn]), Outcome::Plan(_)));
    }

    #[test]
    fn all_screens_go_back_when_one_changes() {
        let (desk, paths) = (desk(), paths());
        desk.screens.borrow_mut().push(a_screen("DP-2", 1920, false));
        let (_, way) = does("screen.size", "1920x1080", "a", &desk, &paths).unwrap();
        desk.screens.borrow_mut()[1]["x"] = json!(1440);
        let line = desk.timer.borrow().clone().unwrap();
        assert!(line.contains("output = \"DP-2\", mode = \"2560x1440@144.00\", position = \"1920x0\""), "{line}");
        undo(&way, &desk, &paths).unwrap();
        assert!(desk
            .calls
            .borrow()
            .iter()
            .any(|call| call.starts_with("hyprctl eval") && call.contains("position = \"1920x0\"")));
        // One that was unplugged since gets no line.
        desk.screens.borrow_mut().pop();
        does("screen.size", "1920x1080", "b", &desk, &paths).unwrap();
        desk.calls.borrow_mut().clear();
        undo(&way, &desk, &paths).unwrap();
        assert!(!desk.ran("DP-2") && desk.shows() == WENT_BACK);
    }

    #[test]
    fn undo_of_one_that_was_kept_leaves_the_other_screen_alone() {
        // Each screen as `shows` has it, and where it is.
        let all = |desk: &Desk| -> Vec<String> {
            let one = |screen: &Json| format!("{}x{} {} at {}", screen["width"], screen["height"], screen["transform"], screen["x"]);
            desk.screens.borrow().iter().map(one).collect()
        };
        let (desk, paths) = (desk(), paths());
        desk.screens.borrow_mut().push(a_screen("DP-2", 1920, false));
        let (_, way) = does("screen.size", "1920x1080", "a", &desk, &paths).unwrap();
        keep("a", &desk, &paths).unwrap();
        desk.set("DP-2", "1920x1080@60.00", Some(1));
        undo(&way, &desk, &paths).unwrap();
        assert_eq!(all(&desk), ["2560x1440 0 at 0", "1920x1080 1 at 1920"]);

        // While nobody kept it, all goes back, as the timer does it.
        let (_, way) = does("screen.size", "1920x1080", "b", &desk, &paths).unwrap();
        desk.set("DP-2", "2560x1440@144.00", Some(0));
        undo(&way, &desk, &paths).unwrap();
        assert_eq!(all(&desk), ["2560x1440 0 at 0", "1920x1080 1 at 1920"]);
    }

    #[test]
    fn a_screen_goes_back_to_its_place_unless_somebody_moved_it() {
        let at = |x: i64, size: u32, turn: u8| Screen {
            size: [size, 1440],
            turn,
            at: [x, 0],
            ..screen(&a_screen("DP-2", x, false)).unwrap()
        };
        let before = Before {
            screens: vec![at(1920, 2560, 0)],
            after: vec![at(1440, 2560, 0)],
            ..Before::default()
        };
        for (now, goal) in [
            // Omarchy moved it, because the one beside it got smaller.
            (at(1440, 2560, 0), at(1920, 2560, 0)),
            // Somebody set it up since. It still has to make room.
            (at(1440, 1920, 1), at(1920, 1920, 1)),
            (at(3000, 2560, 0), at(3000, 2560, 0)),
        ] {
            assert_eq!(before.goal(std::slice::from_ref(&now)), [goal], "{now:?}");
        }
    }

    #[test]
    fn a_line_that_somebody_changed_since_stays() {
        let (desk, paths) = (desk(), paths());
        let (_, way) = does("screen.size", "1920x1080", "a", &desk, &paths).unwrap();
        keep("a", &desk, &paths).unwrap();
        let theirs = read(saved(&paths)).replace("1.333333", "1.5");
        std::fs::write(saved(&paths), &theirs).unwrap();
        undo(&way, &desk, &paths).unwrap();
        assert_eq!(read(saved(&paths)), theirs);

        // The same between the change and `keep`, which must not say it is saved.
        does("screen.size", "1920x1080", "b", &desk, &paths).unwrap();
        let theirs = theirs.replace("1.5", "2");
        std::fs::write(saved(&paths), &theirs).unwrap();
        assert_eq!(
            keep("b", &desk, &paths).unwrap(),
            "The screen stays this way until Hyprland starts again. Makase could not save it: something else has changed how this screen is set up."
        );
        assert_eq!((desk.shows().as_str(), read(saved(&paths))), ("1920x1080 144.0 0", theirs));
    }

    #[test]
    fn a_scale_is_read_back_from_two_digits() {
        for (said, size, scale) in [
            (1.33, [2560, 1440], 1.333333),
            (1.25, [2560, 1440], 1.25),
            (1.67, [2560, 1600], 1.666667),
            (1.0, [1366, 768], 1.0),
            (1.07, [1920, 1080], 1.066667),
        ] {
            assert_eq!(exact_scale(said, size), scale, "{said}");
        }
    }

    /// What a slot makes of some words: `=` and the ids, or the sentence.
    fn took(took: Took) -> String {
        match took {
            Took::No => "no".into(),
            Took::Yes(value) => format!("={}", value.id),
            Took::Which(all) => format!("={}", all.iter().map(|one| one.id.as_str()).collect::<Vec<_>>().join(" or ")),
            Took::Says(why) => why,
            Took::Out => "out".into(),
        }
    }

    fn split(text: &str) -> Vec<&str> {
        text.split(' ').collect()
    }

    #[test]
    fn a_size_comes_from_the_list_of_the_screen() {
        let desk = desk();
        for (words, is) in [
            ("1080p", "=1920x1080"),
            ("Full HD", "=1920x1080"),
            ("1920x1080", "=1920x1080"),
            ("1920 x 1080", "=1920x1080"),
            ("1920 by 1080", "=1920x1080"),
            ("1440p", "=2560x1440"),
            ("the highest resolution", "=3440x1440"),
            ("max resolution", "=3440x1440"),
            ("resolution to max", "=3440x1440"),
            ("to 1080", "=1920x1080"),
            ("1080p at 60 hz", "=1920x1080@60.00"),
            ("1080p 59.94hz", "=1920x1080@59.94"),
            ("1920x1080@144", "=1920x1080@144.00"),
            ("1080p and the refresh rate to 60", "=1920x1080@60.00"),
            ("1080p with a refresh rate of 60", "=1920x1080@60.00"),
            ("1080p at 75", "At 1920x1080 this screen can do 59.94, 60 and 144 Hz."),
            // These are about anything.
            ("the highest", "no"),
            ("the default", "no"),
            ("the default mode", "no"),
            ("1080", "no"),
            ("1080p 60", "no"),
            ("12 * 4", "no"),
            ("12 x 4", "no"),
            ("the native resolution", "=2560x1440"),
            ("4k", "This screen can do 3440x1440, 2560x1440 and 1920x1080."),
            ("to 1x1", "This screen can do 3440x1440, 2560x1440 and 1920x1080."),
            ("max", "no"),
            ("tokyo night", "no"),
            ("60", "no"),
        ] {
            assert_eq!(took(size(&split(words), &desk)), is, "{words}");
        }
        // A wide screen has no 2560x1440.
        desk.screens.borrow_mut()[0]["availableModes"] = json!(["3440x1440@60.00Hz"]);
        assert_eq!(took(size(&["1440p"], &desk)), "=3440x1440");
        let many: Vec<String> = (1..=9).map(|n| format!("{n}00x100@60.00Hz")).collect();
        desk.screens.borrow_mut()[0]["availableModes"] = json!(many);
        assert_eq!(
            took(size(&["4k"], &desk)),
            "This screen can do 900x100, 800x100, 700x100, 600x100, 500x100, 400x100 and 3 smaller sizes."
        );
        // Without a list there is nothing to choose from.
        desk.screens.borrow_mut()[0]["availableModes"] = json!([]);
        assert_eq!((took(size(&["4k"], &desk)), took(rate(&["60"], &desk))), ("no".into(), "no".into()));
        desk.calls.borrow_mut().clear();
        assert_eq!(took(size(&["nord"], &desk)) + &took(rate(&["nord"], &desk)), "nono");
        assert!(desk.calls.borrow().is_empty(), "the words come first");
    }

    #[test]
    fn a_rate_comes_from_the_list_of_the_screen() {
        let desk = desk();
        for (words, is) in [
            ("144", "=144.00"),
            ("144hz", "=144.00"),
            ("144 Hertz", "=144.00"),
            ("60", "=59.95"),
            ("the fastest refresh", "=144.00"),
            ("rate to max", "=144.00"),
            ("the fastest", "no"),
            ("75 hz", "This screen can do 60 and 144 Hz."),
            ("5", "no"),
            ("fast", "no"),
        ] {
            assert_eq!(took(rate(&split(words), &desk)), is, "{words}");
        }
        desk.set("DP-1", "1920x1080@60.00", None);
        // Two rates that are near each other stay two.
        assert_eq!((took(rate(&["60"], &desk)), took(rate(&["59.94"], &desk))), ("=60.00".into(), "=59.94".into()));
        assert_eq!(took(rate(&["75"], &desk)), "This screen can do 59.94, 60 and 144 Hz.");
    }

    #[test]
    fn a_turn_comes_in_words() {
        for (words, is) in [
            ("left", "=90"),
            ("to the right", "=270"),
            ("90 degrees clockwise", "=270"),
            ("90 degrees", "=90"),
            ("screen 90", "=90"),
            ("screen by 180", "=180"),
            ("90", "no"),
            ("to 0", "no"),
            ("upside-down", "=180"),
            ("screen back to normal", "=0"),
            ("normal", "no"),
            ("the right", "no"),
            ("the right way up", "=0"),
            ("landscape", "=0"),
            ("portrait", "=90"),
            ("off", "no"),
            ("on", "no"),
        ] {
            assert_eq!(took(turn(&split(words))), is, "{words}");
        }
        assert!(TURNS.iter().all(|one| took(turn(&split(one))).starts_with('=')));
    }

    #[test]
    fn a_sound_output_goes_by_what_it_is() {
        let desk = desk();
        const INSIDE: &str = "=alsa_output.pci-0000_00_1f.3.analog-stereo";
        const HDMI: &str = "=alsa_output.pci-0000_01_00.1.hdmi-stereo";
        const SONY: &str = "=bluez_output.AA_BB.1";
        for (words, is) in [
            ("headphones", SONY),
            ("my Sony headphones", SONY),
            ("on bluetooth", SONY),
            ("the speakers", INSIDE),
            ("built-in speakers", INSIDE),
            ("the built in speakers", INSIDE),
            ("to hdmi", HDMI),
            // These are headphones.
            (
                "the bluetooth speakers",
                "No sound output is called that. The outputs here are Built-in Audio Analog Stereo, GPU HDMI and Sony WH-1000XM4.",
            ),
            ("on the tv", HDMI),
            ("the tv for sound", HDMI),
            // Without a word about sound these are a screen and a computer.
            ("tv", "no"),
            ("the tv", "no"),
            ("monitor", "no"),
            ("laptop", "no"),
            (
                "the kitchen speaker",
                "No sound output is called that. The outputs here are Built-in Audio Analog Stereo, GPU HDMI and Sony WH-1000XM4.",
            ),
            ("headphones as microphone", "no"),
            ("headset microphone", "no"),
            ("creative", "no"),
            ("on", "no"),
            // Nothing is plugged into that one.
            ("dock", "no"),
            ("spotify", "no"),
            ("other", "no"),
        ] {
            assert_eq!(took(output(&split(words), &desk)), is, "{words}");
        }
        desk.calls.borrow_mut().clear();
        assert_eq!(took(output(&["firefox"], &desk)), "no");
        assert!(desk.calls.borrow().is_empty(), "the words come first");

        let second = a_sink(60, "bluez_output.CC_DD.1", "Kitchen speaker", json!({}));
        desk.sinks.borrow_mut().as_array_mut().unwrap().push(second);
        assert_eq!(took(output(&["speakers"], &desk)), format!("{INSIDE} or bluez_output.CC_DD.1"));
        assert_eq!(took(output(&["kitchen", "speaker"], &desk)), "=bluez_output.CC_DD.1");
        // The tuning stands in front of the speakers inside.
        let tuning = a_sink(61, TUNING, "Speakers", json!({}));
        desk.sinks.borrow_mut().as_array_mut().unwrap().push(tuning);
        assert_eq!(took(output(&["speakers"], &desk)), format!("={TUNING}"));
        desk.sinks.replace(json!([a_sink(1, NOTHING, "Dummy Output", json!({}))]));
        assert_eq!(took(output(&["headphones"], &desk)), "There is no sound output here.");
    }

    #[test]
    fn a_microphone_goes_by_what_it_is() {
        let desk = desk();
        const INSIDE: &str = "=alsa_input.pci-0000_00_1f.3.analog-stereo";
        const YETI: &str = "=alsa_input.usb-Blue_Yeti-00.analog-stereo";
        const CAM: &str = "=alsa_input.usb-Logitech_C920-02.analog-stereo";
        const JABRA: &str = "=bluez_input.AA_BB.0";
        for (words, is) in [
            ("the headset mic", JABRA),
            ("the headset", "no"),
            ("to the headset", JABRA),
            ("my headset as the microphone", JABRA),
            ("the yeti mic", YETI),
            ("the webcam microphone", CAM),
            ("the built-in mic", INSIDE),
            ("the laptop mic", INSIDE),
            ("the usb mic", "=alsa_input.usb-Blue_Yeti-00.analog-stereo or alsa_input.usb-Logitech_C920-02.analog-stereo"),
            (
                "the tv mic",
                "No microphone is called that. The microphones here are Built-in Audio Analog Stereo, Yeti Stereo Microphone, HD Pro Webcam C920 and Jabra Evolve.",
            ),
            ("the mic", "no"),
            ("the mic up", "no"),
            ("the headset as a hat", "no"),
            ("to spotify", "no"),
        ] {
            assert_eq!(took(input(&split(words), &desk)), is, "{words}");
        }
        desk.calls.borrow_mut().clear();
        assert_eq!(took(input(&["firefox"], &desk)), "no");
        assert!(desk.calls.borrow().is_empty(), "the words come first");
        desk.sources.borrow_mut().as_array_mut().unwrap().truncate(3);
        assert_eq!(took(input(&["the", "other", "mic"], &desk)), YETI);
        assert_eq!(took(input(&["the", "usb", "mic"], &desk)), YETI);
        // What an output plays is no microphone.
        desk.sources.borrow_mut().as_array_mut().unwrap().truncate(1);
        assert_eq!(took(input(&["the", "usb", "mic"], &desk)), "There is no microphone here.");
    }

    #[test]
    fn another_microphone_is_used_and_the_old_one_again() {
        let (desk, paths) = (desk(), paths());
        const YETI: &str = "alsa_input.usb-Blue_Yeti-00.analog-stereo";
        let plan = planned("sound.input", YETI, &desk, &paths).unwrap();
        assert_eq!(plan.detail, format!("{SET_SOURCE} 70 {YETI}"));
        assert_eq!(plan.says, ["Yeti Stereo Microphone"]);
        let (_, way) = does("sound.input", YETI, "a", &desk, &paths).unwrap();
        assert_eq!(*desk.mic.borrow(), YETI);
        assert_eq!(
            planned("sound.input", YETI, &desk, &paths).unwrap().already.as_deref(),
            Some("The microphone in use is Yeti Stereo Microphone already.")
        );
        assert_eq!(undo(&way, &desk, &paths), Ok(()));
        assert!(desk.mic.borrow().starts_with("alsa_input.pci"));
        desk.stuck.set(SET_SOURCE);
        assert_eq!(
            does("sound.input", YETI, "b", &desk, &paths).unwrap_err(),
            "The microphone in use is not Yeti Stereo Microphone."
        );
        assert_eq!(planned("sound.input", "gone", &desk, &paths), Err("That microphone is gone.".into()));
    }

    #[test]
    fn speakers_go_by_their_plug_when_they_do_not_say_what_they_are() {
        let sys = crate::system::fake::FakeSystem::default();
        let sink = |name: &str, says: &str| a_sink(1, name, says, json!({ "ports": [], "active_port": null, "properties": {} }));
        let all = [
            sink("alsa_output.in", "Built-in Audio Analog Stereo"),
            sink("alsa_output.usb", "QEMU USB Audio Analog Stereo"),
        ];
        sys.reply("env LC_ALL=C pactl -f json list sinks", &json!(all).to_string());
        for (words, is) in [
            ("the usb speakers", "=alsa_output.usb"),
            ("usb speaker", "=alsa_output.usb"),
            (
                "the kitchen speakers",
                "No sound output is called that. The outputs here are Built-in Audio Analog Stereo and QEMU USB Audio Analog Stereo.",
            ),
        ] {
            assert_eq!(took(output(&split(words), &sys)), is, "{words}");
        }
    }

    #[test]
    fn the_sound_goes_to_another_output_and_back() {
        let (desk, paths) = (desk(), paths());
        const SONY: &str = "bluez_output.AA_BB.1";
        let plan = planned("sound.output", SONY, &desk, &paths).unwrap();
        assert_eq!(
            (plan.says[0].as_str(), plan.detail.as_str()),
            ("Sony WH-1000XM4", "omarchy-audio-output-set-default 91 bluez_output.AA_BB.1")
        );
        let (_, way) = does("sound.output", SONY, "a", &desk, &paths).unwrap();
        assert_eq!(*desk.default.borrow(), SONY);
        assert_eq!(
            planned("sound.output", SONY, &desk, &paths).unwrap().already.as_deref(),
            Some("The sound comes from Sony WH-1000XM4 already.")
        );
        assert_eq!(undo(&way, &desk, &paths), Ok(()));
        assert!(desk.default.borrow().starts_with("alsa_output.pci"));
        assert_eq!(undo(&way, &desk, &paths), Ok(()), "it is there already");
        // Where it was and where it went are no change by hand.
        let changed = |way: &Back| changed_since(way, &desk);
        assert_eq!(changed(&way), None);
        *desk.default.borrow_mut() = SONY.into();
        assert_eq!(changed(&way), None);
        *desk.default.borrow_mut() = "alsa_output.pci-0000_01_00.1.hdmi-stereo".into();
        assert!(changed(&way).is_some_and(|why| why.contains("sound output was changed since")));
        // A release before this one did not note where it went.
        let Back::Deed { was, .. } = &way else { panic!("{way:?}") };
        assert_eq!(changed(&deed_back(OUTPUT, json!({ "name": was["name"] }))), None);
        // The headphones were put away, and nobody chose what came after them.
        let all = desk.sinks.borrow().clone();
        desk.sinks.borrow_mut().as_array_mut().unwrap().retain(|sink| sink["name"] != SONY);
        assert_eq!(changed(&way), None);
        *desk.sinks.borrow_mut() = all;
        // The command says nothing when it did nothing.
        desk.stuck.set(SET_SINK);
        assert_eq!(does("sound.output", SONY, "b", &desk, &paths).unwrap_err(), "The sound does not come from Sony WH-1000XM4.");
        assert_eq!(planned("sound.output", "gone", &desk, &paths), Err("That sound output is gone.".into()));
    }

    #[test]
    fn the_cursor_grows_for_every_app_and_goes_back() {
        let (desk, paths) = (desk(), paths());
        let file = cursor_file(&paths);
        std::fs::write(&file, "-- mine").unwrap();
        let (_, first) = does("cursor.bigger", "", "a", &desk, &paths).unwrap();
        let line = |size: u32| format!("-- mine\nhl.env(\"XCURSOR_SIZE\", \"{size}\") hl.env(\"HYPRCURSOR_SIZE\", \"{size}\") -- makase:cursor\n");
        assert_eq!((desk.cursor.borrow().as_str(), read(file.clone())), ("default 32", line(32)));
        assert_eq!((desk.given.borrow()["XCURSOR_SIZE"].as_str(), desk.settings.borrow()["cursor-size"].as_str()), ("32", "32"));
        let (_, second) = does("cursor.set", "40", "b", &desk, &paths).unwrap();
        assert_eq!(read(file.clone()), line(40));
        assert_eq!(planned("cursor.set", "40", &desk, &paths).unwrap().already.as_deref(), Some("The cursor is at 40 already."));
        assert_eq!(
            planned("cursor.smaller", "", &desk, &paths).unwrap().about.as_deref(),
            Some("The cursor is at 40 and goes to 32.")
        );
        undo(&second, &desk, &paths).unwrap();
        assert_eq!((desk.cursor.borrow().as_str(), read(file.clone())), ("default 32", line(32)));
        undo(&first, &desk, &paths).unwrap();
        assert_eq!((desk.cursor.borrow().as_str(), read(file.clone()).as_str()), ("default 24", "-- mine\n"));
        assert_eq!(desk.settings.borrow()["cursor-size"], "24");

        // A name may have spaces in it. Another one is not put in its place.
        desk.settings.borrow_mut().insert("cursor-theme".into(), "'Capitaine Cursors'".into());
        let (_, third) = does("cursor.bigger", "", "x", &desk, &paths).unwrap();
        assert_eq!(changed_since(&third, &desk), None);
        for (at, by_hand) in [(&desk.settings, "cursor-size"), (&desk.given, "HYPRCURSOR_SIZE")] {
            let set = at.borrow_mut().insert(by_hand.into(), "40".into()).unwrap();
            assert!(changed_since(&third, &desk).is_some_and(|why| why.contains("size of the cursor")), "{by_hand}");
            at.borrow_mut().insert(by_hand.into(), set);
        }
        assert_eq!(*desk.cursor.borrow(), "Capitaine Cursors 32");
        undo(&third, &desk, &paths).unwrap();
        assert_eq!(*desk.cursor.borrow(), "Capitaine Cursors 24");
        for name in ["j/one", "two  spaces", " one", "one\ntwo"] {
            desk.given.borrow_mut().insert("XCURSOR_THEME".into(), name.into());
            assert!(does("cursor.bigger", "", "y", &desk, &paths).is_err(), "{name}");
        }
        desk.given.borrow_mut().insert("XCURSOR_THEME".into(), "default".into());
        assert_eq!(*desk.cursor.borrow(), "Capitaine Cursors 24");

        // An app that could not be told is an error, and the rest goes back.
        desk.broken.set("gsettings set org.gnome.desktop.interface cursor-size 32");
        assert_eq!(
            does("cursor.bigger", "", "c", &desk, &paths).unwrap_err(),
            "The cursor did not change in every app: it broke"
        );
        assert_eq!((desk.cursor.borrow().as_str(), read(file).as_str()), ("default 24", "-- mine\n"));
        for name in ["XCURSOR_SIZE", "HYPRCURSOR_SIZE"] {
            desk.given.borrow_mut().insert(name.into(), "96".into());
        }
        let plan = planned("cursor.bigger", "", &desk, &paths).unwrap();
        assert_eq!(plan.already.as_deref(), Some("The cursor is at 96, and Makase does not make it bigger."));
    }

    #[test]
    fn a_request_finds_its_card() {
        let mut kit = Kit::new();
        kit.sys.reply("hypr j/monitors", &json!([a_screen("DP-1", 0, true)]).to_string());
        kit.sys.reply("env LC_ALL=C pactl -f json list sinks", &desk().sinks.borrow().to_string());
        kit.paths = paths();
        let read = |request: &str| match reader::read(request, &kit.here()) {
            Read::One(one) => format!(
                "{} {}",
                one.card.unwrap().id,
                one.values.iter().map(|value| value.id.as_str()).collect::<Vec<_>>().join(" ")
            )
            .trim()
            .to_string(),
            Read::Needs(open) => format!("{}?", open.card.id),
            Read::Out(why) => why,
            Read::Which(all) => all.iter().map(|one| one.title.as_str()).collect::<Vec<_>>().join(" / "),
            Read::No => "no".into(),
        };
        for (request, is) in [
            ("set the resolution to 1080p", "screen.size 1920x1080"),
            ("set the display to 2560x1440", "screen.size 2560x1440"),
            ("make the resolution 1920 by 1080", "screen.size 1920x1080"),
            ("set the resolution to 4k", "This screen can do 3440x1440, 2560x1440 and 1920x1080."),
            ("lower the resolution", "screen.size?"),
            ("change the resolution", "screen.size?"),
            ("change the refresh rate", "screen.rate?"),
            ("set the monitor refresh rate", "screen.rate?"),
            ("set the refresh rate to 60", "screen.rate 59.95"),
            ("set my monitor to 144 hz", "screen.rate 144.00"),
            ("set my monitor to 144hz", "screen.rate 144.00"),
            ("set the refresh rate to 75", "This screen can do 60 and 144 Hz."),
            ("rotate the screen", "screen.turn?"),
            ("rotate the screen to the left", "screen.turn 90"),
            ("turn my monitor upside down", "screen.turn 180"),
            ("turn the display sideways", "Turn the screen to the left / Turn the screen to the right"),
            ("turn the screen off", "screen.off"),
            ("make the cursor bigger", "cursor.bigger"),
            ("larger cursor", "cursor.bigger"),
            ("make the mouse pointer a bit smaller", "cursor.smaller"),
            ("cursor size 32", "cursor.set 32"),
            ("switch the sound to my headphones", "sound.output bluez_output.AA_BB.1"),
            ("send the audio to my sony headphones", "sound.output bluez_output.AA_BB.1"),
            ("play music through the tv", "sound.output alsa_output.pci-0000_01_00.1.hdmi-stereo"),
            ("switch to the tv", "screen.next"),
            ("use the bluetooth headphones", "sound.output bluez_output.AA_BB.1"),
            ("i want the sound to come out of my headphones", "sound.output bluez_output.AA_BB.1"),
            ("i'd like my music to play on the tv", "sound.output alsa_output.pci-0000_01_00.1.hdmi-stereo"),
            ("put it on my headphones", "sound.output bluez_output.AA_BB.1"),
            ("switch to the headphones instead", "sound.output bluez_output.AA_BB.1"),
            (
                "switch the audio to the sonos speaker",
                "No sound output is called that. The outputs here are Built-in Audio Analog Stereo, GPU HDMI and Sony WH-1000XM4.",
            ),
            ("switch the sound output", "sound.next"),
            ("1080p at 60hz", "screen.size 1920x1080@60.00"),
            ("set the resolution to 1080p and the refresh rate to 60", "screen.size 1920x1080@60.00"),
            ("set the resolution to max", "screen.size 3440x1440"),
            ("use the native resolution", "screen.size 2560x1440"),
            ("highest refresh rate", "screen.rate 144.00"),
            ("rotate the screen 90", "screen.turn 90"),
            ("rotate the screen back to normal", "screen.turn 0"),
            ("landscape mode", "screen.turn 0"),
            ("switch the sound to the monitor", "sound.output alsa_output.pci-0000_01_00.1.hdmi-stereo"),
            ("use the tv for sound", "sound.output alsa_output.pci-0000_01_00.1.hdmi-stereo"),
            ("set the display to 0", "The brightness goes from 1% to 100%."),
            ("set my monitor to 90", "light.set 90"),
        ] {
            assert_eq!(read(request), is, "{request}");
        }
    }

    /// None of these says what it is about, or it is not the screen or the sound.
    #[test]
    fn a_word_that_is_about_anything_changes_nothing() {
        let mut kit = Kit::new();
        kit.sys.reply("hypr j/monitors", &json!([a_screen("DP-1", 0, true)]).to_string());
        kit.sys.reply("env LC_ALL=C pactl -f json list sinks", &desk().sinks.borrow().to_string());
        kit.paths = paths();
        for request in [
            "switch to monitor",
            "move to monitor",
            "switch to screen",
            "change to screen",
            "switch to display",
            "switch to tv screen",
            "move to hdmi monitor",
            "move to laptop",
            "switch to laptop",
            "play it on the tv",
            "go back to normal",
            "back to normal",
            "normal mode",
            "go to the left",
            "go to the right",
            "switch to right",
            "switch to vertical",
            "switch the screen to the right",
            "use the default",
            "switch to default",
            "go to the biggest",
            "go to the fastest",
            "use my headphones as microphone",
        ] {
            // An app with that name is none of these cards.
            let changes = match reader::read(request, &kit.here()) {
                Read::One(one) => one.card.is_some_and(|card| matches!(card.how, cards::How::Do(Owner::Screen))),
                read => read != Read::No,
            };
            assert!(!changes, "{request}");
        }
    }

    #[test]
    fn the_other_output_is_one_that_is_not_in_use() {
        let desk = desk();
        let hdmi = "alsa_output.pci-0000_01_00.1.hdmi-stereo";
        assert!(matches!(other_outputs(hdmi, &desk), Took::Which(others) if others.len() == 2 && others.iter().all(|other| other.id != hdmi)));
        desk.sinks.borrow_mut().as_array_mut().unwrap().remove(0);
        assert!(matches!(other_outputs(hdmi, &desk), Took::Yes(other) if other.says == "Sony WH-1000XM4"));
        desk.sinks.borrow_mut().as_array_mut().unwrap().remove(1);
        assert_eq!(took(other_outputs(hdmi, &desk)), "There is no other sound output here.");
    }

    #[test]
    fn more_of_the_screen_is_the_next_size_or_rate() {
        let desk = desk();
        assert_eq!(took(next_to("screen.size", false, &desk)), "=1920x1080");
        assert_eq!(took(next_to("screen.rate", false, &desk)), "=59.95");
        assert_eq!(took(next_to("screen.rate", true, &desk)), "This is the highest rate that the screen can do.");
        // None larger has the same shape.
        assert_eq!(took(next_to("screen.size", true, &desk)), "=3440x1440");
    }

    #[test]
    fn a_box_that_is_opened_again_hears_of_a_change_that_waits() {
        let (desk, paths) = (desk(), paths());
        assert_eq!(waiting(&desk, &paths), None);
        let (_, way) = does("screen.size", "1920x1080", "a", &desk, &paths).unwrap();
        let (id, left) = waiting(&desk, &paths).unwrap();
        assert!(id == "a" && (1..KEEP).contains(&left), "{left}");
        undo(&way, &desk, &paths).unwrap();
        assert_eq!(waiting(&desk, &paths), None);
    }

    #[test]
    fn two_outputs_that_fit_are_asked_about() {
        let kit = Kit::new();
        let mut sinks = desk().sinks.borrow().clone();
        sinks.as_array_mut().unwrap().push(a_sink(60, "bluez_output.CC_DD.1", "Kitchen speaker", json!({})));
        kit.sys.reply("env LC_ALL=C pactl -f json list sinks", &sinks.to_string());
        let Read::Which(all) = reader::read("switch the sound to the speakers", &kit.here()) else {
            panic!()
        };
        assert_eq!(
            all.iter().map(|one| one.title.as_str()).collect::<Vec<_>>(),
            ["Play sound on Built-in Audio Analog Stereo", "Play sound on Kitchen speaker"]
        );
        assert!(cards::find("sound.output").is_some());
    }
}

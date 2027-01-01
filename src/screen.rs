//! The screen, the cursor and where the sound comes out.
//!
//! The cards are in `src/cards/values.rs`, and they fill `Slot::Size`, `Rate`,
//! `Turn` and `Output` with what this desktop has. A size, a rate or a turn that
//! is wrong for the screen leaves the user with nothing to read. So it goes back
//! by itself unless `makase keep` says that it may stay.
//!
//! A timer of systemd holds the command that puts the old values back. It starts
//! before anything changes, and it needs neither the box nor Makase. Until
//! somebody keeps the change, no file has it. So a power cut or a reload of
//! Hyprland brings the old values back as well.

use crate::cards::{Owner, Value};
use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::WindowId;
use crate::journal::{self, Back};
use crate::media::clean;
use crate::slot::Took;
use crate::system::{wait, words, Paths, System};
use crate::{files, lua};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How many seconds a change of the screen stays when nobody keeps it. It is
/// `Done::keep` of such a change, and the box asks "Keep this?" that long.
pub const KEEP: u32 = 15;

/// One way to say each turn that `turn` takes, for the checks.
pub const TURNS: &[&str] = &["left", "right", "upside down", "normal"];

/// How long the screen gets to do what it was told.
const SOON: Duration = Duration::from_secs(3);

/// The timer that puts the old values back, and what it starts.
const TIMER: &str = "makase-screen.timer";
const SERVICE: &str = "makase-screen.service";

/// What the deeds are called in the journal.
const SCREEN: &str = "screen";
const CURSOR: &str = "cursor";
const OUTPUT: &str = "output";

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

/// "60 and 75", "a, b and c".
fn listed(all: &[String]) -> String {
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

    /// The rate that is nearest to what somebody asked for.
    fn rate_near(&self, asked: f64) -> Option<&str> {
        let off = |rate: &str| (rate_of(rate) - asked).abs();
        let near = self.rates(self.size).into_iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
        (off(near) < 0.6).then_some(near)
    }

    /// Whether it shows its picture like `other`.
    fn is_like(&self, other: &Screen) -> bool {
        self.size == other.size && self.turn == other.turn && (rate_of(&self.rate) - rate_of(&other.rate)).abs() < 0.1
    }

    /// The same with where it is and how big things are on it.
    fn is(&self, other: &Screen) -> bool {
        self.is_like(other) && self.at == other.at && (self.scale - other.scale).abs() < 0.011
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

/// "1080p", "2560x1440". The id is as `availableModes` has it. One that this
/// screen lacks is `Took::Says` with the ones it has.
///
/// The four functions here are called for every run of up to eight words, also
/// while somebody types. So the words come first, and the desktop is asked only
/// for words that can be a value.
pub fn size(words: &[&str], sys: &dyn System) -> Took {
    let Some(asked) = Size::of(words) else { return Took::No };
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
    match found.filter(|size| all.contains(size)) {
        Some(size) => Took::Yes(Value {
            id: spelled(size),
            says: spelled(size),
        }),
        None => Took::Says(format!("This screen can do {}.", some_of(&all))),
    }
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
    fn of(words: &[&str]) -> Option<Size> {
        let text = words.join(" ").to_lowercase();
        let text = ["the ", "a ", "its "].iter().find_map(|article| text.strip_prefix(article)).unwrap_or(&text);
        let (text, noun) = [" resolution", " pixels", " mode", " size"]
            .iter()
            .find_map(|noun| text.strip_suffix(noun))
            .map_or((text, false), |text| (text, true));
        Some(match text {
            "720p" | "720" => Size::High(1280, 720),
            "1080p" | "1080" | "full hd" | "fullhd" | "fhd" => Size::High(1920, 1080),
            "1440p" | "1440" | "qhd" | "quad hd" | "wqhd" | "2k" => Size::High(2560, 1440),
            "2160p" | "2160" | "4k" | "uhd" | "ultra hd" => Size::High(3840, 2160),
            "5k" => Size::High(5120, 2880),
            "highest" | "largest" | "biggest" => Size::Most,
            // "Set the screen to max" is about its light.
            "maximum" | "max" | "best" if noun => Size::Most,
            "native" | "recommended" | "default" | "preferred" => Size::Own,
            _ => Size::Is(size_of(&text.replace([' ', '\u{d7}', '*'], "x").replace("xbyx", "x").replace("xxx", "x"))?),
        })
    }
}

/// "60", "144 hz". As `size`.
pub fn rate(words: &[&str], sys: &dyn System) -> Took {
    let text = words.join(" ").to_lowercase();
    let text = ["the ", "its "].iter().find_map(|article| text.strip_prefix(article)).unwrap_or(&text);
    let text = [" refresh rate", " rate", " possible"].iter().find_map(|noun| text.strip_suffix(noun)).unwrap_or(text);
    let most = matches!(text, "highest" | "fastest" | "maximum" | "max" | "best");
    let bare = ["hertz", "hz", "fps"].iter().find_map(|unit| text.strip_suffix(unit)).unwrap_or(text).trim_end();
    let asked = number(bare).filter(|asked| (10.0..1000.0).contains(asked));
    if !most && asked.is_none() {
        return Took::No;
    }
    let Some(screen) = in_use(sys) else { return Took::No };
    let all = screen.rates(screen.size);
    match asked.map_or(all.first().copied(), |asked| screen.rate_near(asked)) {
        Some(rate) => Took::Yes(Value { id: rate.into(), says: hz(rate) }),
        None if all.is_empty() => Took::No,
        None => {
            let mut all: Vec<String> = all.into_iter().rev().map(hz).collect();
            all.dedup();
            Took::Says(format!("This screen can do {} Hz.", listed(&all)))
        }
    }
}

/// One of `TURNS`, in the words people use. The id is 0, 90, 180 or 270.
pub fn turn(words: &[&str]) -> Took {
    let text = words.join(" ").to_lowercase().replace('-', " ");
    let text = text.strip_prefix("90 degrees ").unwrap_or(&text);
    let text = ["to the ", "the "].iter().find_map(|article| text.strip_prefix(article)).unwrap_or(text);
    let turned = |id: &str| {
        TURNED.iter().find(|(turn, _)| *turn == id).map(|(id, says)| Value {
            id: (*id).into(),
            says: (*says).into(),
        })
    };
    let id = match text {
        "left" | "on its left side" | "counterclockwise" | "counter clockwise" | "anticlockwise" | "anti clockwise" => LEFT,
        "right" | "on its right side" | "clockwise" => RIGHT,
        // A number alone is the one of Omarchy's command.
        "90" | "90 degrees" => LEFT,
        "270" | "270 degrees" => RIGHT,
        "upside down" | "on its head" | "180" | "180 degrees" | "around" | "half way around" => "180",
        "normal" | "normal way" | "landscape" | "upright" | "straight" | "horizontal" | "right side up" | "right way up" | "0" | "0 degrees" => "0",
        // It stands up either way.
        "portrait" | "vertical" | "sideways" | "on its side" => return Took::Which([LEFT, RIGHT].into_iter().filter_map(turned).collect()),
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

/// "headphones". The id is the name of a sink. Two that fit are `Took::Which`.
///
/// Asking for the outputs takes 8 ms, so one of the words has to name a kind of
/// device or a maker of them.
pub fn output(words: &[&str], sys: &dyn System) -> Took {
    let text = words.join(" ").to_lowercase().replace('-', " ").replace("sound bar", "soundbar");
    let (article, text) = match ARTICLES.iter().find_map(|article| text.strip_prefix(article)) {
        Some(text) => (true, text),
        None => (false, text.as_str()),
    };
    let asked: Vec<&str> = text.split_whitespace().filter(|word| !FILLER.contains(word)).collect();
    let sure = asked.iter().any(|word| EARS.contains(word) || ALOUD.contains(word) || MAKERS.contains(word));
    // The phrases about sound take "the" themselves. So "the tv" with it comes
    // from "switch to the tv", and that is about the screen.
    if !sure && (article || !asked.iter().any(|word| PLUGS.contains(word))) {
        return Took::No;
    }
    let Ok(all) = sinks(sys) else { return Took::No };
    let mut fit: Vec<&Sink> = all.iter().filter(|sink| asked.iter().all(|word| sink.is(word))).collect();
    if let Some(one) = fit.iter().find(|sink| sink.says.to_lowercase() == text) {
        fit = vec![one];
    }
    let value = |sink: &&Sink| Value {
        id: sink.name.clone(),
        says: sink.says.clone(),
    };
    match fit[..] {
        [one] => Took::Yes(value(&one)),
        [] if !sure => Took::No,
        [] if all.is_empty() => Took::Says("There is no sound output here.".into()),
        [] => {
            let names: Vec<String> = all.iter().map(|sink| sink.says.clone()).collect();
            let (verb, s) = if names.len() == 1 { ("is", "") } else { ("are", "s") };
            Took::Says(format!("No sound output is called that. The output{s} here {verb} {}.", listed(&names)))
        }
        _ => Took::Which(fit.iter().map(value).collect()),
    }
}

const ARTICLES: &[&str] = &["the ", "my ", "this ", "our "];
const FILLER: &[&str] = &["sound", "audio", "output", "device", "connected", "pair", "of"];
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

/// The outputs that something is plugged into. Omarchy leaves the others out of
/// its list too.
fn sinks(sys: &dyn System) -> Result<Vec<Sink>, String> {
    let silent = || "The sound server did not say which outputs there are.".to_string();
    let out = sys.ask("env", &words(&["LC_ALL=C", "pactl", "-f", "json", "list", "sinks"])).map_err(|_| silent())?;
    let all: Vec<Json> = serde_json::from_str(&out.stdout).map_err(|_| silent())?;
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
                // The other half of "built in".
                "in" => self.says_any(&["built-in"]),
                "jack" => self.says_any(&["analog"]),
                _ => false,
            }
    }
}

/// What a change of the screen needs to go back. This is `was` in the journal.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Before {
    /// Every screen, because Omarchy moves the others when one gets another size.
    screens: Vec<Screen>,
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

fn change(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Change, String> {
    let all = screens(sys)?;
    let screen = all.iter().find(|screen| screen.focused).ok_or("Hyprland did not say which screen is in use.")?.clone();
    if !screen.is_plain() {
        return Err("This screen has a name that Makase does not use in a command.".into());
    }
    let with = deed.with.first().map(String::as_str).unwrap_or_default();
    let mut to = screen.clone();
    match deed.card.id {
        "screen.size" => {
            let size = size_of(with).ok_or("That is no size for a screen.")?;
            let rates = screen.rates(size);
            let same = rates.iter().find(|rate| (rate_of(rate) - rate_of(&screen.rate)).abs() < 0.1);
            to.rate = same.or(rates.first()).ok_or("This screen does not have that size.")?.to_string();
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

pub fn plan(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Planned, String> {
    let with = deed.with.first().map(String::as_str).unwrap_or_default();
    match deed.card.id {
        "screen.size" | "screen.rate" | "screen.turn" => {
            let change = change(deed, sys, paths)?;
            let Change { screen, to, .. } = &change;
            let says = match deed.card.id {
                "screen.size" => spelled(to.size),
                "screen.rate" => hz(&to.rate),
                _ => TURNED[usize::from(to.turn)].1.into(),
            };
            let now = format!("{} at {} Hz", spelled(screen.size), hz(&screen.rate));
            let detail = change
                .command
                .as_ref()
                .map_or_else(|| screens(sys).map(|all| change.line(&all)), |command| Ok(command.join(" ")))?;
            Ok(Planned {
                already: to.is_like(screen).then(|| match deed.card.id {
                    "screen.size" => format!("The screen is {says} already."),
                    "screen.rate" => format!("The screen runs at {says} Hz already."),
                    _ => format!("The screen is turned {says} already."),
                }),
                detail,
                about: Some(format!("{}, now {now}. It goes back after {KEEP} seconds unless you keep it.", screen.name)),
                says: vec![says],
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
        "sound.output" => {
            let all = sinks(sys)?;
            let sink = all.iter().find(|sink| sink.name == with).ok_or("That sound output is gone.")?;
            Ok(Planned {
                already: (default_sink(sys)? == sink.name).then(|| format!("The sound comes from {} already.", sink.says)),
                detail: format!("{SET_SINK} {} {}", sink.node, sink.name),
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
        "sound.output" => match default_sink(sys)? {
            name if is_sink(&name) && name != NOTHING => deed_back(OUTPUT, json!({ "name": name })),
            _ => Back::None,
        },
        _ => Back::None,
    })
}

pub fn run(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    match deed.card.id {
        "screen.size" | "screen.rate" | "screen.turn" => turn_over(&change(deed, sys, paths)?, sys, paths),
        "cursor.bigger" | "cursor.smaller" | "cursor.set" => {
            let now = cursor(sys)?;
            let to = cursor_to(deed, now.size)?.ok_or("The cursor is at the end already.")?;
            resize(&now, to, sys, paths)
        }
        "sound.output" => {
            let with = deed.with.first().map(String::as_str).unwrap_or_default();
            play_on(with, sys)?;
            Ok(Done::default())
        }
        id => Err(format!("`{id}` is nothing for the screen")),
    }
}

/// What `back` can take back.
pub fn knows(what: &str) -> bool {
    matches!(what, SCREEN | CURSOR | OUTPUT)
}

pub fn back(what: &str, _on: Option<&WindowId>, was: &Json, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    match what {
        SCREEN => put_back(&serde_json::from_value(was.clone()).map_err(|_| "How the screen was is not known.")?, sys, paths),
        CURSOR => cursor_back(&serde_json::from_value(was.clone()).map_err(|_| "How big the cursor was is not known.")?, sys, paths),
        OUTPUT => {
            let name = was["name"].as_str().filter(|name| is_sink(name)).ok_or("Where the sound came from is not known.")?;
            if default_sink(sys)? == name {
                return Ok(());
            }
            play_on(name, sys)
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

/// The line of Lua that makes the screens as they were.
fn old_line(screens: &[Screen], now: &[Screen]) -> String {
    let there = screens.iter().filter(|old| old.is_plain() && now.iter().any(|screen| screen.name == old.name));
    there.map(|old| old.line(&old.place())).collect::<Vec<_>>().join(" ")
}

/// Changes the screen for as long as the timer runs.
fn turn_over(change: &Change, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    let all = screens(sys)?;
    if !all.iter().all(Screen::is_plain) {
        return Err("A screen has a name that Makase does not use in a command.".into());
    }
    if is_active(TIMER, sys) {
        return Err(format!("The last change of the screen can still go back. Keep it, or ask again in {KEEP} seconds."));
    }
    let mut before = Before {
        screens: all,
        ..Before::default()
    };
    let old = old_line(&before.screens, &before.screens);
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
    let changed = changed.and_then(|()| {
        let is_so = || Ok(screens(sys)?.iter().any(|screen| screen.name == change.to.name && screen.is_like(&change.to)));
        match wait(SOON, is_so)? {
            true => Ok(()),
            false => Err("The screen did not take that.".to_string()),
        }
    });
    if let Err(why) = changed {
        // If this fails too, the timer does it once more.
        return Err(put_back(&Before { lines: Vec::new(), ..before }, sys, paths)
            .err()
            .map_or(why.clone(), |more| format!("{why} {more}")));
    }
    Ok(Done {
        back: Some(screen_back(&before)),
        keep: Some(KEEP),
        ..Done::default()
    })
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
/// that somebody changed since is left alone. True if it wrote something.
fn exchange(before: &Before, forth: bool, sys: &dyn System, paths: &Paths) -> Result<bool, String> {
    let mut wrote = false;
    for line in &before.lines {
        let (from, to) = if forth { (&line.old, &line.new) } else { (&line.new, &line.old) };
        if [from, to].into_iter().flatten().any(|text| text.contains(['\n', '\r'])) {
            return Err("The line to write is broken.".into());
        }
        wrote |= match before.file {
            Lasts::Lua => swap_lua(&monitors_lua(paths), &line.of, from.as_deref(), to.as_deref(), sys)?,
            Lasts::Saved => swap_saved(&paths.omarchy_state.join("monitors/settings"), &line.of, from.as_deref(), to.as_deref())?,
        };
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
    let is_old = |now: &[Screen]| {
        before
            .screens
            .iter()
            .all(|old| now.iter().find(|screen| screen.name == old.name).is_none_or(|screen| screen.is(old)))
    };
    if !is_old(&now) {
        eval(&old_line(&before.screens, &now), "The screen did not go back", sys)?;
        // Hyprland may move a screen a little, so only the picture counts here.
        let shows = || {
            let now = screens(sys)?;
            Ok(before
                .screens
                .iter()
                .all(|old| now.iter().find(|screen| screen.name == old.name).is_none_or(|screen| screen.is_like(old))))
        };
        if !wait(SOON, shows)? {
            return Err("The screen did not go back.".into());
        }
    }
    // Only a change that somebody kept is in the file.
    let kept = exchange(before, false, sys, paths)?;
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
    if !stop_timer(sys) {
        return Ok(LATE.into());
    }
    // It may have gone off right before that.
    let over = wait(SOON, || Ok(!is_active(SERVICE, sys)))?;
    let now = screens(sys)?;
    if !over || before.screens.iter().all(|old| now.iter().any(|screen| screen.name == old.name && screen.is_like(old))) {
        return Ok(LATE.into());
    }
    if let Err(why) = exchange(&before, true, sys, paths) {
        return Ok(format!("The screen stays this way until Hyprland starts again. Makase could not save it: {why}"));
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
    let theme = theme.or(x11_theme).or(setting("cursor-theme")).filter(|theme| is_theme(theme));
    Ok(Cursor {
        size: now,
        apps: apps.unwrap_or(now),
        theme: theme.unwrap_or("default".into()),
        line: None,
    })
}

/// A name that can go into a request with words on both sides of it.
fn is_theme(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-+".contains(&byte))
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

fn default_sink(sys: &dyn System) -> Result<String, String> {
    match sys.ask("pactl", &words(&["get-default-sink"])) {
        Ok(out) if out.ok => Ok(out.stdout.trim().into()),
        _ => Err("The sound server did not say where the sound comes out.".into()),
    }
}

/// Omarchy's command moves what plays now too. It says nothing of a name that is
/// wrong, so the answer comes from the sound server.
fn play_on(name: &str, sys: &dyn System) -> Result<(), String> {
    let all = sinks(sys)?;
    let sink = all.iter().find(|sink| sink.name == name).ok_or("That sound output is gone.")?;
    done(SET_SINK, &words(&[&sink.node, &sink.name]), "The sound output did not change", sys)?;
    if wait(Duration::from_secs(1), || Ok(default_sink(sys)? == name))? {
        Ok(())
    } else {
        Err(format!("The sound does not come from {}.", sink.says))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{self, tests::Kit, Read};
    use crate::journal::{Entry, Undo, Way};
    use crate::reader;
    use crate::system::fake::temp_paths;
    use crate::system::Output;
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;

    /// A desktop that does what it is told.
    struct Desk {
        screens: RefCell<Vec<Json>>,
        /// What the timer starts when it goes off.
        timer: RefCell<Option<String>>,
        /// What Hyprland gives to what it starts.
        given: RefCell<BTreeMap<String, String>>,
        settings: RefCell<BTreeMap<String, String>>,
        /// As `setcursor` got it.
        cursor: RefCell<String>,
        sinks: RefCell<Json>,
        default: RefCell<String>,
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
                ("env", ["LC_ALL=C", "pactl", ..]) => ok(self.sinks.borrow().to_string()),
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

    #[test]
    fn a_second_change_waits_for_the_first() {
        let (desk, paths) = (desk(), paths());
        does("screen.size", "1920x1080", "a", &desk, &paths).unwrap();
        let why = does("screen.turn", "180", "b", &desk, &paths).unwrap_err();
        assert_eq!(why, "The last change of the screen can still go back. Keep it, or ask again in 15 seconds.");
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
            assert!(desk.timer.borrow().is_none() && journal::changes(&paths).is_empty());
            assert_eq!((desk.shows().as_str(), read(saved(&paths)).as_str()), (AS_IT_WAS, OTHER));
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
        // A saved plan may name anything.
        for (card, with) in [("screen.size", "1x1"), ("screen.size", "x"), ("screen.rate", "60\" })"), ("screen.turn", "45")] {
            assert!(planned(card, with, &desk, &paths).is_err() && does(card, with, "a", &desk, &paths).is_err(), "{with}");
        }
        desk.screens.borrow_mut()[0]["name"] = json!("DP-1\" }) os.exit()");
        assert!(planned("screen.turn", "90", &desk, &paths).is_err() && does("screen.turn", "90", "a", &desk, &paths).is_err());
        assert!(!desk.ran("systemd-run"));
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
    fn a_line_that_somebody_changed_since_stays() {
        let (desk, paths) = (desk(), paths());
        let (_, way) = does("screen.size", "1920x1080", "a", &desk, &paths).unwrap();
        keep("a", &desk, &paths).unwrap();
        let theirs = read(saved(&paths)).replace("1.333333", "1.5");
        std::fs::write(saved(&paths), &theirs).unwrap();
        undo(&way, &desk, &paths).unwrap();
        assert_eq!(read(saved(&paths)), theirs);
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
            ("the highest", "=3440x1440"),
            ("max resolution", "=3440x1440"),
            ("the native resolution", "=2560x1440"),
            ("4k", "This screen can do 3440x1440, 2560x1440 and 1920x1080."),
            ("1x1", "This screen can do 3440x1440, 2560x1440 and 1920x1080."),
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
            ("the fastest", "=144.00"),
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
            ("upside-down", "=180"),
            ("normal", "=0"),
            ("landscape", "=0"),
            ("portrait", "=90 or 270"),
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
            ("bluetooth", SONY),
            ("the speakers", INSIDE),
            ("built-in speakers", INSIDE),
            ("hdmi", HDMI),
            ("tv", HDMI),
            ("the tv", "no"),
            (
                "headphones with",
                "No sound output is called that. The outputs here are Built-in Audio Analog Stereo, GPU HDMI and Sony WH-1000XM4.",
            ),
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
            (
                "switch the audio to the sonos speaker",
                "No sound output is called that. The outputs here are Built-in Audio Analog Stereo, GPU HDMI and Sony WH-1000XM4.",
            ),
            ("switch the sound output", "sound.next"),
        ] {
            assert_eq!(read(request), is, "{request}");
        }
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

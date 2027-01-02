//! Things outside Omarchy's commands: the network, the screen's light, the
//! battery's limit and dictation.

use crate::cards::{Effect, Owner};
use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::{self, WindowId};
use crate::journal::Back;
use crate::media::clean;
use crate::switch::{self, Switch};
use crate::system::{self, wait, words, Paths, System};
use serde_json::{json, Value};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How long the network manager and the battery get to do what they were told.
const SOON: Duration = Duration::from_secs(1);

pub fn plan(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Planned, String> {
    let planned = Planned {
        says: deed.with.to_vec(),
        ..Planned::default()
    };
    let already = |why: &str| {
        let already = Some(why.to_string());
        Ok(Planned { already, ..planned.clone() })
    };
    let runs = |detail: String| Ok(Planned { detail, ..planned.clone() });
    match deed.card.id {
        "net.wifi_off" | "net.wifi_on" => {
            let on = deed.card.id == "net.wifi_on";
            match (radio(sys)?, on) {
                (true, _) if !has_wifi(sys)? => already("This computer has no Wi-Fi."),
                (true, true) => already("Wi-Fi is on already."),
                (false, false) => already("Wi-Fi is off already."),
                _ => runs(format!("nmcli radio wifi {}", on_off(on))),
            }
        }
        "net.vpn_off" => {
            let all = vpns(sys)?;
            if all.is_empty() {
                return already("No VPN is connected in the network settings.");
            }
            let lines = all.iter().map(|vpn| format!("nmcli connection down uuid {}", vpn.uuid));
            Ok(Planned {
                detail: lines.collect::<Vec<_>>().join("\n"),
                about: Some(all.iter().map(|vpn| vpn.name.as_str()).collect::<Vec<_>>().join(", ")),
                ..planned.clone()
            })
        }
        "screen.off" => runs(DARK.into()),
        "charge.limit" | "charge.limit_to" | "charge.full" => {
            let asked = percent(deed)?;
            let on = deed.card.id != "charge.full" && asked != Some(FULL);
            let now = limit(sys)?;
            match (now.as_str(), on) {
                ("missing", _) => return already("A limit for charging needs Omarchy 4.6."),
                ("unsupported", _) => return already("This computer cannot limit charging."),
                ("on", true) if asked.is_some() => return already(&format!("Charging is limited already. {HARDWARE}")),
                ("on", true) => return already("Charging is limited already."),
                ("off", false) => return already("The battery charges to the top already."),
                ("once", false) => return already("The battery charges to the top this once already."),
                // The card says that it limits charging, and this would not.
                (_, false) if asked.is_some() => return already("At 100% there is no limit. Ask for \"charge to the top\" to take it off."),
                _ => {}
            }
            let mixed = now == "mixed";
            let about = [(mixed, MIXED), (on, HARDWARE)].into_iter().filter(|(is_so, _)| *is_so).map(|(_, says)| says);
            let about = about.collect::<Vec<_>>().join(" ");
            Ok(Planned {
                detail: format!("omarchy-battery-limit {}", on_off(on)),
                about: Some(about).filter(|about| !about.is_empty()),
                effect: mixed.then_some(Effect::Loses),
                ..planned.clone()
            })
        }
        "mic.set" => {
            let (to, now) = (mic_wanted(deed)?, mic_level(sys)?);
            if now == to {
                return already(&format!("The microphone is at {to}% already."));
            }
            Ok(Planned {
                detail: format!("wpctl {}", mic_words(to).join(" ")),
                about: Some(format!("It is at {now}% now.")),
                ..planned.clone()
            })
        }
        "dictation" => match sys.ask("omarchy-default-dictation", &[]) {
            Err(why) if why.kind() == ErrorKind::NotFound => already("Dictation needs Omarchy 4.6."),
            Ok(out) if out.ok && !out.stdout.trim().is_empty() => runs("omarchy-dictation start".into()),
            Ok(_) => already("Dictation is not set up. Choose one in the Omarchy menu, under Setup, Defaults, Dictation."),
            Err(why) => Err(format!("Omarchy did not say how dictation is set up: {why}")),
        },
        id => Err(format!("`{id}` is nothing that is done outside Omarchy")),
    }
}

pub fn way_back(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Back, String> {
    Ok(match deed.card.id {
        "net.wifi_off" | "net.wifi_on" => deed_back("wifi", json!({ "on": radio(sys)? })),
        "net.vpn_off" => vpns_back(&vpns(sys)?),
        "screen.off" => Back::Nothing {
            says: "The screen comes back on when you press a key or move the mouse.".into(),
        },
        "charge.limit" | "charge.limit_to" | "charge.full" => match limit(sys)?.as_str() {
            was @ ("on" | "off" | "once") => deed_back("charge", json!({ "limit": was })),
            // Two batteries that are not set the same. No command does that.
            _ => Back::None,
        },
        "mic.set" => deed_back(MIC, json!({ "level": mic_level(sys)?, "to": mic_wanted(deed)? })),
        "dictation" => Back::Nothing {
            says: "Undo does not stop dictation. Press the dictation key for that.".into(),
        },
        _ => Back::None,
    })
}

pub fn run(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Done, String> {
    match deed.card.id {
        "net.wifi_off" => set_radio(false, sys)?,
        "net.wifi_on" => set_radio(true, sys)?,
        "net.vpn_off" => return leave(&vpns(sys)?, sys),
        "screen.off" => dark(sys)?,
        "charge.limit_to" if percent(deed)? == Some(FULL) => return Err("At 100% there is no limit.".into()),
        "charge.limit" | "charge.limit_to" => set_limit("on", sys)?,
        "charge.full" => set_limit("off", sys)?,
        "mic.set" => {
            set_mic(mic_wanted(deed)?, sys)?;
            let note = (Switch::Microphone.is_on(sys) == Some(true)).then(|| "It is still muted.".into());
            return Ok(Done { note, ..Done::default() });
        }
        "dictation" => dictate(sys)?,
        id => return Err(format!("`{id}` is nothing that is done outside Omarchy")),
    }
    Ok(Done::default())
}

/// A switch of `switch.rs`. Its command flips it whichever way it is.
const SWITCH: &str = "switch";

/// The way back for a switch that was turned to `to`. A key may turn it back
/// before undo comes, and then there is nothing to do. `runs` flips it.
pub fn switch_back(to: bool, runs: &[String], switch: Switch) -> Back {
    deed_back(SWITCH, json!({ "was": switch.spelled(!to), "runs": runs }))
}

/// A panel that the user may have closed by now.
const PANEL: &str = "panel";

/// The way back for a panel that `runs` opens. Undo closes it. The same command
/// again would open it once more for somebody who has closed it by hand.
pub fn panel_back(runs: &[String]) -> Option<Back> {
    let [shell, same, toggle, panel] = runs else { return None };
    (shell == "shell" && same == "shell" && toggle == "toggle" && is_panel(panel)).then(|| deed_back(PANEL, json!({ "panel": panel })))
}

fn is_panel(name: &str) -> bool {
    name.strip_prefix("omarchy.")
        .is_some_and(|name| !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_lowercase()))
}

/// For how many milliseconds Omarchy does not mute or unmute a second time.
const MUTES_ONCE_IN: u64 = 250;

/// Where Omarchy notes when it muted or unmuted the sound last, in milliseconds.
pub fn last_mute() -> PathBuf {
    let dir = system::env("XDG_RUNTIME_DIR").map_or("/tmp".into(), PathBuf::from);
    dir.join("omarchy-audio-output-volume-mute-toggle.last")
}

/// Waits until `omarchy <argv>` does what it says. The command that mutes does
/// nothing right after it ran, and ends well all the same. So a mute that is taken
/// back because another step failed would stay.
pub fn let_it_count(argv: &[String]) {
    if argv != Switch::Speakers.toggle() {
        return;
    }
    let last = std::fs::read_to_string(last_mute()).ok().and_then(|last| last.trim().parse::<u64>().ok());
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |now| now.as_millis() as u64);
    // A time still to come is from a clock that was set back.
    if let Some(ago) = last.and_then(|last| now.checked_sub(last)) {
        std::thread::sleep(Duration::from_millis(MUTES_ONCE_IN.saturating_sub(ago)));
    }
}

/// Tells `Job::end` whether the command that flips `switch` has turned it to `on`.
/// It is made before that command starts.
///
/// The commands go on with a notice, and for these switches there is a quick way
/// to see that the change is through before that. The others are looked at once
/// their command has ended, if that is quick too.
pub fn is_turned<'a>(switch: Switch, on: bool, sys: &'a dyn System) -> Box<dyn FnMut(bool) -> bool + 'a> {
    // One that cannot be read goes by how its command ended.
    let now = move |over: bool| switch.is_on(sys).map_or(over, |is| is == on);
    match switch {
        Switch::Speakers => {
            // Omarchy writes this file right before it mutes, and not when it does
            // nothing because the key was pressed a moment ago.
            let file = last_mute();
            let read = move || std::fs::read(&file).ok();
            let (before, mut begun) = (read(), false);
            Box::new(move |over| {
                begun |= over || read() != before;
                begun && now(over)
            })
        }
        Switch::NightLight => {
            let runs = sys.warmth().is_some();
            Box::new(move |over| match sys.warmth().filter(|_| runs && !over) {
                // Omarchy's own line between on and off.
                Some(warmth) => (warmth < 6000) == on,
                None => over && now(over),
            })
        }
        Switch::Microphone | Switch::Screensaver | Switch::Suspend | Switch::Bar => Box::new(now),
        // Hyprland has to read the flag first, which the command waits for.
        Switch::Gaps | Switch::Square => Box::new(move |over| over && now(over)),
        Switch::DoNotDisturb => Box::new(|over| over),
    }
}

/// What `back` can take back.
pub fn knows(what: &str) -> bool {
    matches!(what, "wifi" | "vpn" | "charge" | MIC | PANEL | SWITCH)
}

pub fn back(what: &str, _on: Option<&WindowId>, was: &Value, sys: &dyn System, _paths: &Paths) -> Result<(), String> {
    match what {
        "wifi" => set_radio(was["on"].as_bool().ok_or("Whether Wi-Fi was on is not known.")?, sys),
        "vpn" => {
            let known = |vpn: &Value| Vpn::known(vpn["uuid"].as_str()?, vpn["name"].as_str()?);
            let all: Vec<Vpn> = was.as_array().into_iter().flatten().filter_map(known).collect();
            if all.is_empty() {
                return Err("Which VPN was connected is not known.".into());
            }
            join(&all, sys)
        }
        "charge" => match was["limit"].as_str() {
            Some(limit @ ("on" | "off" | "once")) => set_limit(limit, sys),
            _ => Err("How charging was limited is not known.".into()),
        },
        MIC => match was["level"].as_i64().filter(|level| (0..=MIC_MOST).contains(level)) {
            Some(level) => set_mic(level, sys),
            None => Err("How loud the microphone was is not known.".into()),
        },
        PANEL => {
            let panel = was["panel"].as_str().filter(|panel| is_panel(panel)).ok_or("Which panel that was is not known.")?;
            let out = sys.run("omarchy", &words(&["shell", "shell", "hide", panel]));
            let out = out.map_err(|why| format!("could not start omarchy: {why}"))?;
            out.ok.then_some(()).ok_or_else(|| format!("omarchy did not close that: {}", clean(&out.stderr)))
        }
        SWITCH => {
            let line = |name: &str| serde_json::from_value::<Vec<String>>(was[name].clone()).map_err(|_| "How that was set before is not known.");
            let (switch, on) = switch::of(&line("was")?).ok_or("How that was set before is not known.")?;
            let runs = line("runs")?;
            let_it_count(&runs);
            if switch.is_on(sys) == Some(on) {
                return Ok(());
            }
            let mut is_so = is_turned(switch, on, sys);
            let out = sys
                .begin("omarchy", &runs)
                .and_then(|job| job.end(&mut is_so))
                .map_err(|why| format!("could not start omarchy: {why}"))?;
            out.ok.then_some(()).ok_or_else(|| format!("omarchy did not turn that back: {}", clean(&out.stderr)))
        }
        _ => Err("that is not something that can be taken back".into()),
    }
}

pub fn tell(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Told, String> {
    if deed.card.id != "ask.mic_level" {
        return Err(format!("`{}` is no question", deed.card.id));
    }
    let muted = if Switch::Microphone.is_on(sys) == Some(true) { ", and it is muted" } else { "" };
    Ok(Told {
        text: format!("The microphone is at {}%{muted}.", mic_level(sys)?),
        secret: false,
    })
}

/// The level of the microphone in use.
const MIC: &str = "mic";
/// The sound server goes above 100%, and the level may be up there already.
const MIC_MOST: i64 = 150;

fn mic_wanted(deed: &Deed) -> Result<i64, String> {
    let wanted = deed.with.first().and_then(|said| said.parse().ok()).filter(|n| (0..=FULL).contains(n));
    wanted.ok_or_else(|| "The microphone goes from 0% to 100%.".into())
}

/// How loud the microphone is, in percent. It says so while it is muted too.
pub fn mic_level(sys: &dyn System) -> Result<i64, String> {
    let out = sys.ask("wpctl", &words(&["get-volume", "@DEFAULT_AUDIO_SOURCE@"])).ok().filter(|out| out.ok);
    let level: Option<f64> = out.and_then(|out| out.stdout.trim().strip_prefix("Volume:")?.split_whitespace().next()?.parse().ok());
    // With no microphone wpctl prints an error and still ends well.
    level.map(|level| (level * 100.0).round() as i64).ok_or_else(|| "There is no microphone in use.".into())
}

fn mic_words(to: i64) -> Vec<String> {
    words(&["set-volume", "@DEFAULT_AUDIO_SOURCE@", &format!("{to}%")])
}

fn set_mic(to: i64, sys: &dyn System) -> Result<(), String> {
    done(sys.run("wpctl", &mic_words(to)), "The level of the microphone did not change")?;
    if wait(SOON, || Ok((mic_level(sys)? - to).abs() <= 1))? {
        Ok(())
    } else {
        Err("The level of the microphone did not change.".into())
    }
}

/// Why undo leaves the microphone alone: somebody set another level since.
pub fn changed_since(back: &Back, sys: &dyn System) -> Option<String> {
    let Back::Deed { owner, what, was, .. } = back else { return None };
    if owner != Owner::Outside.name() || what != MIC {
        return None;
    }
    let (had, got) = (was["level"].as_i64()?, was["to"].as_i64()?);
    let now = mic_level(sys).ok()?;
    (![had, got].iter().any(|one| (one - now).abs() <= 1)).then(|| "The level of the microphone was changed since, so it stays as it is".into())
}

fn deed_back(what: &str, was: Value) -> Back {
    Back::Deed {
        owner: Owner::Outside.name().into(),
        what: what.into(),
        on: None,
        was,
    }
}

fn on_off(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

/// An error with what the program said, if it failed.
fn done(out: std::io::Result<crate::system::Output>, what: &str) -> Result<(), String> {
    match out {
        Ok(out) if out.ok => Ok(()),
        Ok(out) => match clean(out.stderr.lines().next().unwrap_or_default()) {
            why if why.is_empty() => Err(format!("{what}.")),
            why => Err(format!("{what}: {why}")),
        },
        Err(why) => Err(format!("{what}: {why}")),
    }
}

/// What Omarchy starts says why it did not as JSON on standard output, such as
/// that there is no microphone.
fn dictate(sys: &dyn System) -> Result<(), String> {
    let out = sys.run("omarchy-dictation", &words(&["start"])).map(|mut out| {
        if let Some(why) = serde_json::from_str::<Value>(&out.stdout).ok().and_then(|said| said["error"].as_str().map(String::from)) {
            out.stderr = why;
        }
        out
    });
    done(out, "Dictation did not start")
}

/// The network manager's answer, in English.
fn nmcli(args: &[&str], sys: &dyn System) -> Result<String, String> {
    match sys.ask("env", &words(&[&["LC_ALL=C", "nmcli"], args].concat())) {
        Ok(out) if out.ok => Ok(out.stdout),
        _ => Err("The network manager did not answer.".into()),
    }
}

/// Changes something. It may take a while, so nothing stops it half way.
fn nmcli_change(args: &[&str], what: &str, sys: &dyn System) -> Result<(), String> {
    done(sys.run("env", &words(&[&["LC_ALL=C", "nmcli"], args].concat())), what)
}

/// Whether Wi-Fi is on. A computer without any says on.
fn radio(sys: &dyn System) -> Result<bool, String> {
    match nmcli(&["radio", "wifi"], sys)?.trim() {
        "enabled" => Ok(true),
        "disabled" => Ok(false),
        _ => Err("The network manager did not say whether Wi-Fi is on.".into()),
    }
}

fn has_wifi(sys: &dyn System) -> Result<bool, String> {
    Ok(nmcli(&["-t", "-f", "TYPE", "device"], sys)?.lines().any(|kind| kind.trim() == "wifi"))
}

fn set_radio(on: bool, sys: &dyn System) -> Result<(), String> {
    if radio(sys)? == on {
        return Ok(());
    }
    nmcli_change(&["radio", "wifi", on_off(on)], &format!("Wi-Fi did not go {}", on_off(on)), sys)?;
    if wait(SOON, || Ok(radio(sys)? == on))? {
        Ok(())
    } else {
        Err(format!("Wi-Fi is still {}.", on_off(!on)))
    }
}

#[derive(Debug, Clone)]
struct Vpn {
    uuid: String,
    name: String,
}

impl Vpn {
    /// `None` for an id that is none. It goes into a command, and it may come
    /// from the journal.
    fn known(uuid: &str, name: &str) -> Option<Vpn> {
        let is_id = uuid.len() == 36 && uuid.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b'-') && !uuid.starts_with('-');
        is_id.then(|| Vpn {
            uuid: uuid.into(),
            name: clean(name),
        })
    }

    fn is_up(&self, sys: &dyn System) -> Result<bool, String> {
        Ok(vpns(sys)?.iter().any(|vpn| vpn.uuid == self.uuid))
    }
}

/// The VPNs that are connected now.
fn vpns(sys: &dyn System) -> Result<Vec<Vpn>, String> {
    let all = nmcli(&["-t", "-f", "UUID,TYPE,NAME", "connection", "show", "--active"], sys)?;
    let vpn = |line: &str| {
        let mut parts = line.splitn(3, ':');
        let (uuid, kind, name) = (parts.next()?, parts.next()?, parts.next()?);
        // It writes a colon in a name as `\:`.
        matches!(kind, "vpn" | "wireguard").then(|| Vpn::known(uuid, &name.replace("\\:", ":").replace("\\\\", "\\")))?
    };
    Ok(all.lines().filter_map(vpn).collect())
}

/// The names of those, to tell them. `None` when that is not known.
pub fn vpns_up(sys: &dyn System) -> Option<Vec<String>> {
    Some(vpns(sys).ok()?.iter().map(|vpn| clean(&vpn.name)).collect())
}

fn vpns_back(all: &[Vpn]) -> Back {
    if all.is_empty() {
        return Back::None;
    }
    deed_back("vpn", all.iter().map(|vpn| json!({ "uuid": vpn.uuid, "name": vpn.name })).collect())
}

/// Takes every one of them down. If one stays, those before it come back.
fn leave(all: &[Vpn], sys: &dyn System) -> Result<Done, String> {
    for (at, vpn) in all.iter().enumerate() {
        let left = nmcli_change(&["connection", "down", "uuid", &vpn.uuid], &format!("{} did not disconnect", vpn.name), sys)
            .and_then(|()| wait(SOON, || Ok(!vpn.is_up(sys)?)))
            .and_then(|gone| if gone { Ok(()) } else { Err(format!("{} is still connected.", vpn.name)) });
        if let Err(why) = left {
            return Err(match join(&all[..at], sys) {
                Ok(()) => why,
                Err(more) => format!("{why} {more}"),
            });
        }
    }
    Ok(Done {
        back: Some(vpns_back(all)),
        ..Done::default()
    })
}

/// Connects them again. One that fails does not keep the others away.
fn join(all: &[Vpn], sys: &dyn System) -> Result<(), String> {
    let mut failed = Vec::new();
    for vpn in all {
        if vpn.is_up(sys)? {
            continue;
        }
        let up = nmcli_change(&["connection", "up", "uuid", &vpn.uuid], &format!("{} did not connect", vpn.name), sys)
            .and_then(|()| wait(SOON, || vpn.is_up(sys)))
            .and_then(|there| if there { Ok(()) } else { Err(format!("{} did not connect.", vpn.name)) });
        failed.extend(up.err());
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join(" "))
    }
}

const DARK: &str = "hl.dsp.dpms({action=\"disable\"})";
/// Hyprland lights the screen for every key, and Enter comes up after the box
/// has closed.
const ENTER_IS_UP: Duration = Duration::from_millis(400);
const DARK_SOON: Duration = Duration::from_millis(250);

fn dark(sys: &dyn System) -> Result<(), String> {
    for _ in 0..2 {
        std::thread::sleep(ENTER_IS_UP);
        hypr::tell(DARK, sys)?;
        // A key that was still down would light it again right after.
        std::thread::sleep(DARK_SOON);
        if hypr::monitors(sys)?.iter().all(|monitor| !monitor.on) {
            return Ok(());
        }
    }
    Err("The screen did not stay off.".into())
}

const FULL: i64 = 100;
const HARDWARE: &str = "The hardware sets where charging stops, often near 80%.";
const MIXED: &str = "The batteries are not set the same now, and undo cannot bring that back.";

/// The number of `charge.limit_to`. The other cards have none.
fn percent(deed: &Deed) -> Result<Option<i64>, String> {
    let Some(said) = deed.with.first() else { return Ok(None) };
    let known = said.parse().ok().filter(|n| (1..=FULL).contains(n));
    known.map(Some).ok_or(format!("`{said}` is no limit for charging"))
}

/// `unsupported`, `on`, `off`, `once`, or `mixed` with two batteries. `missing`
/// without the command, which came with Omarchy 4.6.
fn limit(sys: &dyn System) -> Result<String, String> {
    match sys.ask("omarchy-battery-limit", &words(&["status"])) {
        Ok(out) if out.ok => Ok(out.stdout.trim().to_string()),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok("missing".into()),
        _ => Err("Omarchy did not say how charging is limited.".into()),
    }
}

fn set_limit(to: &str, sys: &dyn System) -> Result<(), String> {
    done(sys.run("omarchy-battery-limit", &words(&[to])), "The limit for charging did not change")?;
    if wait(SOON, || Ok(limit(sys)? == to))? {
        Ok(())
    } else {
        Err("The limit for charging did not change.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::temp_paths;
    use crate::system::Output;
    use std::cell::{Cell, RefCell};

    const WORK: &str = "0b0a6f6e-1111-4222-8333-444455556666";
    const HOME: &str = "3edb60d9-0193-4742-9c7a-11fe4d425883";

    /// A computer that does what it is told, unless it is `stuck`.
    struct Desk {
        /// The level of the microphone. Below 0 there is none.
        mic: Cell<i64>,
        wifi: Cell<bool>,
        has_wifi: bool,
        /// The id of each VPN and whether it is up.
        vpns: RefCell<Vec<(&'static str, &'static str, bool)>>,
        limit: RefCell<String>,
        dictation: &'static str,
        /// How often a key lights the screen again.
        keys: Cell<u32>,
        lit: Cell<bool>,
        /// A command with this in it says `ok` and does nothing.
        stuck: &'static str,
        calls: RefCell<Vec<String>>,
    }

    fn desk() -> Desk {
        Desk {
            mic: Cell::new(40),
            wifi: Cell::new(true),
            has_wifi: true,
            vpns: RefCell::new(vec![(WORK, "Work\\: Oslo", true), (HOME, "home", true)]),
            limit: RefCell::new("off".into()),
            dictation: "voxtype",
            keys: Cell::new(0),
            lit: Cell::new(true),
            stuck: "nothing",
            calls: RefCell::default(),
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
            if line.contains(self.stuck) {
                return ok(String::new());
            }
            match (program, args.as_slice()) {
                ("env", ["LC_ALL=C", "nmcli", rest @ ..]) => match rest {
                    ["radio", "wifi"] => ok(if self.wifi.get() { "enabled\n" } else { "disabled\n" }.into()),
                    ["radio", "wifi", to] => {
                        self.wifi.set(*to == "on");
                        ok(String::new())
                    }
                    ["-t", "-f", "TYPE", "device"] => ok(if self.has_wifi { "ethernet\nwifi\nloopback\n" } else { "ethernet\nloopback\n" }.into()),
                    ["-t", "-f", "UUID,TYPE,NAME", "connection", "show", "--active"] => {
                        let vpns = self.vpns.borrow();
                        let lines = vpns.iter().filter(|vpn| vpn.2).map(|(id, name, _)| format!("{id}:wireguard:{name}\n"));
                        ok(lines.chain(["aa0b6f6e-1111-4222-8333-444455556666:802-3-ethernet:Wired\n".into()]).collect())
                    }
                    ["connection", way, "uuid", id] => match self.vpns.borrow_mut().iter_mut().find(|vpn| vpn.0 == *id) {
                        Some(vpn) => {
                            vpn.2 = *way == "up";
                            ok(String::new())
                        }
                        None => fails("Error: not an active connection.\n"),
                    },
                    other => panic!("{other:?}"),
                },
                ("wpctl", ["get-volume", "@DEFAULT_AUDIO_SOURCE@"]) if self.mic.get() < 0 => ok(String::new()),
                ("wpctl", ["get-volume", "@DEFAULT_AUDIO_SOURCE@"]) => ok(format!("Volume: {:.2}\n", self.mic.get() as f64 / 100.0)),
                ("wpctl", ["set-volume", "@DEFAULT_AUDIO_SOURCE@", to]) => {
                    self.mic.set(to.trim_end_matches('%').parse().unwrap());
                    ok(String::new())
                }
                ("omarchy-battery-limit", ["status"]) if self.limit.borrow().is_empty() => Err(ErrorKind::NotFound.into()),
                ("omarchy-battery-limit", ["status"]) => ok(format!("{}\n", self.limit.borrow())),
                ("omarchy-battery-limit", [to]) => {
                    *self.limit.borrow_mut() = to.to_string();
                    ok(String::new())
                }
                ("omarchy-default-dictation", []) => match self.dictation {
                    "" => fails("No dictation backend configured.\n"),
                    "4.5" => Err(ErrorKind::NotFound.into()),
                    name => ok(format!("{name}\n")),
                },
                ("omarchy-dictation", ["start"]) if self.dictation == "superwhisper" => Ok(Output {
                    stdout: "{\"error\":\"No available microphone\"}\n".into(),
                    ..Output::default()
                }),
                ("omarchy-dictation", ["start"]) => ok(String::new()),
                other => panic!("{other:?}"),
            }
        }

        fn hypr(&self, request: &str) -> std::io::Result<String> {
            self.calls.borrow_mut().push(format!("hypr {request}"));
            if request == "j/monitors" {
                if !self.lit.get() && self.keys.get() > 0 {
                    self.keys.set(self.keys.get() - 1);
                    self.lit.set(true);
                }
                return Ok(json!([{ "id": 0, "name": "eDP-1", "dpmsStatus": self.lit.get() }]).to_string());
            }
            assert_eq!(request, r#"dispatch hl.dsp.dpms({action="disable"})"#);
            self.lit.set(false);
            Ok("ok".into())
        }
    }

    impl Desk {
        fn ran(&self, line: &str) -> usize {
            self.calls.borrow().iter().filter(|call| *call == line).count()
        }

        fn plan(&self, card: &str) -> Planned {
            let with = with(card);
            plan(&Deed::of(card, &with, None).unwrap(), self, &temp_paths()).unwrap()
        }

        fn already(&self, card: &str) -> String {
            self.plan(card).already.expect("there is something to do")
        }

        /// Runs it as `apply` does, and gives the way back.
        fn apply(&self, card: &str) -> Result<Back, String> {
            let with = with(card);
            let deed = Deed::of(card, &with, None).unwrap();
            assert_eq!(self.plan(card).already, None);
            let way = way_back(&deed, self, &temp_paths())?;
            let done = run(&deed, self, &temp_paths())?;
            Ok(done.back.unwrap_or(way))
        }

        fn undo(&self, way: Back) -> Result<(), String> {
            let Back::Deed { owner, what, on, was } = way else { panic!("{way:?}") };
            assert_eq!(owner, "outside");
            back(&what, on.as_ref(), &was, self, &temp_paths())
        }

        fn up(&self) -> Vec<bool> {
            self.vpns.borrow().iter().map(|vpn| vpn.2).collect()
        }
    }

    fn with(card: &str) -> Vec<String> {
        words(if card == "charge.limit_to" { &["60"] } else { &[] })
    }

    #[test]
    fn a_switch_is_turned_when_the_desktop_says_so() {
        use crate::system::fake::FakeSystem;
        let sys = FakeSystem::default();
        let (bar, gaps) = ("omarchy toggle enabled bar-off", "omarchy hyprland toggle enabled window-no-gaps");
        sys.fail(bar, "").fail(gaps, "");
        let turned = |switch, over| is_turned(switch, false, &sys)(over);
        assert!(!turned(Switch::Bar, false) && !turned(Switch::Bar, true), "nothing happened");
        sys.reply(bar, "").reply(gaps, "");
        assert!(turned(Switch::Bar, false));
        // Hyprland has not read that yet.
        assert!(!turned(Switch::Gaps, false) && turned(Switch::Gaps, true));
        // The shell is asked with a command that takes as long as the change.
        let asked = sys.calls.borrow().len();
        assert!(!turned(Switch::DoNotDisturb, false) && turned(Switch::DoNotDisturb, true));
        // No command of Omarchy has started to mute anything.
        assert!(!is_turned(Switch::Speakers, true, &sys)(false));
        assert_eq!(sys.calls.borrow().len(), asked);
        // At its end the sound says how it is. What says nothing goes by the end.
        sys.reply("omarchy audio output sink", "alsa_output.pci");
        let muted = "env LC_ALL=C pactl get-sink-mute alsa_output.pci";
        for (says, is_so) in [("Mute: no", false), ("Mute: yes", true), ("", true)] {
            sys.reply(muted, says);
            assert_eq!(is_turned(Switch::Speakers, true, &sys)(true), is_so, "{says}");
        }
    }

    /// The light says on its socket how warm it is, and Omarchy's command is not
    /// asked. One that still starts is waited for.
    #[test]
    fn a_night_light_is_asked_how_warm_it_is() {
        struct Light(Cell<Option<u32>>);
        impl System for Light {
            fn run(&self, _: &str, _: &[String]) -> std::io::Result<Output> {
                Err(ErrorKind::NotFound.into())
            }
            fn warmth(&self) -> Option<u32> {
                self.0.get()
            }
        }
        let light = Light(Cell::new(Some(6500)));
        let (mut on, mut off) = (is_turned(Switch::NightLight, true, &light), is_turned(Switch::NightLight, false, &light));
        assert!(!on(false) && off(false));
        light.0.set(Some(4000));
        assert!(on(false) && !off(false));
        light.0.set(None);
        let mut young = is_turned(Switch::NightLight, true, &light);
        light.0.set(Some(4000));
        assert!(!young(false) && young(true));
    }

    #[test]
    fn wifi_goes_off_and_comes_back() {
        let desk = desk();
        assert_eq!(desk.plan("net.wifi_off").detail, "nmcli radio wifi off");
        assert_eq!(desk.already("net.wifi_on"), "Wi-Fi is on already.");
        let way = desk.apply("net.wifi_off").unwrap();
        assert!(!desk.wifi.get());
        assert_eq!(desk.already("net.wifi_off"), "Wi-Fi is off already.");
        desk.undo(way).unwrap();
        assert!(desk.wifi.get());
        desk.wifi.set(false);
        let way = desk.apply("net.wifi_on").unwrap();
        assert!(desk.wifi.get());
        desk.undo(way).unwrap();
        assert!(!desk.wifi.get());
    }

    #[test]
    fn a_computer_without_wifi_says_so() {
        let desk = Desk { has_wifi: false, ..desk() };
        assert_eq!(desk.already("net.wifi_on"), "This computer has no Wi-Fi.");
        assert_eq!(desk.already("net.wifi_off"), "This computer has no Wi-Fi.");
    }

    #[test]
    fn what_says_ok_and_does_nothing_is_an_error() {
        let stuck = |stuck| Desk { stuck, ..desk() };
        assert_eq!(stuck("radio wifi off").apply("net.wifi_off").unwrap_err(), "Wi-Fi is still on.");
        assert_eq!(stuck("connection down").apply("net.vpn_off").unwrap_err(), "Work: Oslo is still connected.");
        assert_eq!(stuck("battery-limit on").apply("charge.limit").unwrap_err(), "The limit for charging did not change.");
        let lit = desk();
        lit.keys.set(2);
        assert_eq!(lit.apply("screen.off").unwrap_err(), "The screen did not stay off.");
    }

    #[test]
    fn every_vpn_goes_down_and_comes_back() {
        let desk = desk();
        let planned = desk.plan("net.vpn_off");
        assert_eq!(planned.about.as_deref(), Some("Work: Oslo, home"));
        assert_eq!(planned.detail, format!("nmcli connection down uuid {WORK}\nnmcli connection down uuid {HOME}"));
        let way = desk.apply("net.vpn_off").unwrap();
        assert_eq!(desk.up(), [false, false]);
        assert_eq!(desk.already("net.vpn_off"), "No VPN is connected in the network settings.");
        // One that the user connected again is left alone.
        desk.vpns.borrow_mut()[1].2 = true;
        desk.undo(way).unwrap();
        assert_eq!(desk.up(), [true, true]);
        assert_eq!(desk.ran(&format!("env LC_ALL=C nmcli connection up uuid {HOME}")), 0);
    }

    #[test]
    fn a_vpn_that_stays_brings_the_others_back() {
        let desk = Desk {
            stuck: "connection down uuid 3edb",
            ..desk()
        };
        assert_eq!(desk.apply("net.vpn_off").unwrap_err(), "home is still connected.");
        assert_eq!(desk.up(), [true, true]);
        assert_eq!(desk.ran(&format!("env LC_ALL=C nmcli connection up uuid {WORK}")), 1);
    }

    #[test]
    fn the_screen_goes_dark_also_when_enter_lights_it_once() {
        let desk = desk();
        let way = desk.apply("screen.off").unwrap();
        assert!(matches!(way, Back::Nothing { .. }) && !desk.lit.get());
        assert_eq!(desk.ran(&format!("hypr dispatch {DARK}")), 1);
        desk.lit.set(true);
        desk.keys.set(1);
        desk.apply("screen.off").unwrap();
        assert!(!desk.lit.get());
        assert_eq!(desk.ran(&format!("hypr dispatch {DARK}")), 3);
    }

    #[test]
    fn charging_is_limited_and_back_to_what_it_was() {
        let desk = desk();
        for (was, card, now) in [("off", "charge.limit", "on"), ("once", "charge.limit_to", "on"), ("on", "charge.full", "off")] {
            *desk.limit.borrow_mut() = was.into();
            let way = desk.apply(card).unwrap();
            assert_eq!(*desk.limit.borrow(), now);
            desk.undo(way).unwrap();
            assert_eq!(*desk.limit.borrow(), was);
        }
        // A number has no say in it, and the plan tells so.
        let planned = desk.plan("charge.full");
        assert_eq!((planned.detail.as_str(), planned.about), ("omarchy-battery-limit off", None));
        *desk.limit.borrow_mut() = "off".into();
        let planned = desk.plan("charge.limit_to");
        assert_eq!((planned.says, planned.detail.as_str()), (words(&["60"]), "omarchy-battery-limit on"));
        assert!(planned.about.unwrap().starts_with("The hardware sets where charging stops"));

        for (limit, card, says) in [
            ("on", "charge.limit", "Charging is limited already."),
            (
                "on",
                "charge.limit_to",
                "Charging is limited already. The hardware sets where charging stops, often near 80%.",
            ),
            ("off", "charge.full", "The battery charges to the top already."),
            ("once", "charge.full", "The battery charges to the top this once already."),
            ("unsupported", "charge.limit", "This computer cannot limit charging."),
            ("unsupported", "charge.full", "This computer cannot limit charging."),
        ] {
            *desk.limit.borrow_mut() = limit.into();
            assert_eq!(desk.already(card), says);
        }
        // Two batteries that differ. They cannot be put back to that, so it
        // costs more than the card says.
        for (card, now) in [("charge.limit", "on"), ("charge.limit_to", "on"), ("charge.full", "off")] {
            *desk.limit.borrow_mut() = "mixed".into();
            let planned = desk.plan(card);
            assert_eq!(planned.effect, Some(Effect::Loses), "{card}");
            assert!(planned.about.unwrap().starts_with(MIXED), "{card}");
            assert_eq!(desk.apply(card).unwrap(), Back::None);
            assert_eq!(*desk.limit.borrow(), now);
        }
        *desk.limit.borrow_mut() = "once".into();
        assert_eq!(desk.plan("charge.limit").effect, None);
        // No command at all.
        *desk.limit.borrow_mut() = String::new();
        assert_eq!(desk.already("charge.limit"), "A limit for charging needs Omarchy 4.6.");
    }

    #[test]
    fn a_limit_of_all_of_it_is_no_limit() {
        let desk = desk();
        let all = words(&["100"]);
        let deed = Deed::of("charge.limit_to", &all, None).unwrap();
        for (limit, says) in [
            ("off", "The battery charges to the top already."),
            ("once", "The battery charges to the top this once already."),
            ("on", "At 100% there is no limit. Ask for \"charge to the top\" to take it off."),
            ("mixed", "At 100% there is no limit. Ask for \"charge to the top\" to take it off."),
            ("unsupported", "This computer cannot limit charging."),
        ] {
            *desk.limit.borrow_mut() = limit.into();
            assert_eq!(plan(&deed, &desk, &temp_paths()).unwrap().already.as_deref(), Some(says));
            assert!(run(&deed, &desk, &temp_paths()).is_err());
            assert_eq!(*desk.limit.borrow(), limit);
        }
        // What the answer tells the user to ask for is an order for that card.
        let kit = crate::cards::tests::Kit::new();
        let full = |phrase: &&crate::phrase::Phrase| phrase.card.id == "charge.full" && phrase.kind == crate::phrase::Kind::Say;
        let asked = ["charge", "to", "the", "top"];
        let here = kit.here();
        let said = crate::phrase::Said::new(&asked, &here);
        let fits = |phrase| matches!(crate::phrase::every(phrase, &said, false)[..], [crate::phrase::Fits::Yes(_)]);
        assert!(crate::phrase::all().iter().filter(full).any(fits));
        // A saved plan may hold anything.
        for wrong in ["0", "101", "all", ""] {
            let with = words(&[wrong]);
            let deed = Deed::of("charge.limit_to", &with, None).unwrap();
            assert!(plan(&deed, &desk, &temp_paths()).is_err() && run(&deed, &desk, &temp_paths()).is_err(), "{wrong}");
        }
    }

    #[test]
    fn dictation_starts_where_it_is_set_up() {
        let desk = desk();
        assert!(matches!(desk.apply("dictation").unwrap(), Back::Nothing { .. }));
        assert_eq!(desk.ran("omarchy-dictation start"), 1);
        assert!(Desk { dictation: "", ..self::desk() }.already("dictation").starts_with("Dictation is not set up."));
        let deaf = Desk {
            dictation: "superwhisper",
            ..self::desk()
        };
        assert_eq!(deaf.apply("dictation").unwrap_err(), "Dictation did not start: No available microphone");
        let old = Desk { dictation: "4.5", ..self::desk() };
        assert_eq!(old.already("dictation"), "Dictation needs Omarchy 4.6.");
    }

    #[test]
    fn the_microphone_gets_a_level_and_goes_back_unless_it_was_set_since() {
        let (desk, paths, to) = (desk(), temp_paths(), [String::from("70")]);
        let deed = Deed::of("mic.set", &to, None).unwrap();
        let planned = plan(&deed, &desk, &paths).unwrap();
        assert_eq!((planned.already, planned.about.as_deref()), (None, Some("It is at 40% now.")));
        let way = way_back(&deed, &desk, &paths).unwrap();
        run(&deed, &desk, &paths).unwrap();
        assert_eq!(desk.mic.get(), 70);
        assert_eq!(plan(&deed, &desk, &paths).unwrap().already.as_deref(), Some("The microphone is at 70% already."));
        assert_eq!(changed_since(&way, &desk), None);
        desk.mic.set(20);
        assert!(changed_since(&way, &desk).is_some());
        desk.mic.set(70);
        let Back::Deed { what, was, .. } = &way else { panic!("{way:?}") };
        back(what, None, was, &desk, &paths).unwrap();
        assert_eq!(desk.mic.get(), 40);
        assert_eq!(changed_since(&way, &desk), None);
        desk.mic.set(-1);
        assert_eq!(plan(&deed, &desk, &paths).unwrap_err(), "There is no microphone in use.");
    }

    #[test]
    fn what_the_journal_holds_is_checked() {
        let desk = desk();
        for (what, was) in [
            ("wifi", json!({})),
            ("vpn", json!([])),
            ("vpn", json!([{ "uuid": "--help", "name": "x" }])),
            ("vpn", json!([{ "uuid": "id 3edb60d9-0193-4742-9c7a-11fe4d4258", "name": "x" }])),
            ("charge", json!({ "limit": "mixed" })),
            ("fly", json!({})),
        ] {
            assert!(back(what, None, &was, &desk, &temp_paths()).is_err(), "{what} {was}");
        }
        assert!(desk.calls.borrow().is_empty());
        // One that is gone does not keep the other away.
        desk.vpns.borrow_mut()[1].2 = false;
        let gone = json!([{ "uuid": "9edb60d9-0193-4742-9c7a-11fe4d425883", "name": "old" }, { "uuid": HOME, "name": "home" }]);
        assert_eq!(
            back("vpn", None, &gone, &desk, &temp_paths()).unwrap_err(),
            "old did not connect: Error: not an active connection."
        );
        assert_eq!(desk.up(), [true, true]);
    }
}

//! More questions about this computer: what is saved, paired, set up and plugged
//! in, and what Omarchy does by itself.
//!
//! Most of it is read at the moment it is asked for. Three answers say what Omarchy's
//! manual says, because nothing on the computer tells it: what closing the lid does,
//! what do not disturb does with a message, and what the fingers do on the touchpad.

use super::{amount, clean, flag, is_tunnel, read, shortened, words};
use crate::apps::{self, Shelf};
use crate::cards;
use crate::hypr;
use crate::system::{Paths, System};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

/// The answer of a card, or `None` if it is not one of these.
pub fn tell(card: &cards::Card, given: &str, sys: &dyn System, paths: &Paths) -> Option<Result<String, String>> {
    Some(match card.id {
        "ask.saved_wifi" => saved_wifi(sys),
        "ask.near_wifi" => near_wifi(sys),
        "ask.cable" => cable(sys),
        "ask.paired" => paired(sys),
        "ask.router" => router(sys),
        "ask.mac" => hardware_address(sys),
        "ask.tailscale" => tailscale(sys),
        "ask.ssh" => ssh(sys),
        "ask.firewall" => firewall(sys),
        "ask.busy" => busy(sys),
        "ask.swap" => swap(sys),
        "ask.drives" => drives(sys),
        "ask.encrypted" => encrypted(sys),
        "ask.battery_health" => battery_health(sys),
        "ask.channel" => channel(sys),
        "ask.updated" => updated(sys),
        "ask.snapshots" => Ok(snapshots(Path::new(SNAPSHOTS), sys)),
        "ask.language" => language(sys),
        "ask.hibernate" => hibernate(sys),
        "ask.lid" => Ok(lid(sys)),
        "ask.fingerprint" => fingerprint(sys),
        "ask.printers" => printers(sys),
        "ask.agent" => agent(sys),
        "ask.dictation" => dictation(sys),
        "ask.files_app" => files_app(sys, paths),
        "ask.installed" => installed(given, sys, paths),
        "ask.app_version" => app_version(given, sys, paths),
        "ask.config" => Ok(config(paths)),
        "ask.icons" => icons(sys),
        "ask.icon_sets" => icon_sets(sys),
        "ask.layout" => layout(sys),
        "ask.turned" => turned(sys),
        "ask.mirrored" => mirrored(sys),
        "ask.webcam" => webcam(sys),
        "ask.plugins" => plugins(sys),
        "ask.screen_here" => screen_here(sys),
        "ask.window" => window(sys),
        "ask.scratchpad" => scratchpad(sys),
        "ask.night_times" => Ok(night_times(paths)),
        "ask.alerts_kept" => Ok("Omarchy keeps old notifications for a day. To see the last ones, type: show my notifications".into()),
        "ask.quiet_keeps" => Ok(
            "No, nothing is lost. Do not disturb only keeps notifications off the screen, and Omarchy has them for a day. To see the last ones, type: \
                                 show my notifications"
                .into(),
        ),
        "ask.alerts" => Ok(alerts(paths)),
        "ask.gestures" => Ok(gestures(sys)),
        "ask.weather_place" => weather_place(sys, paths),
        _ => return None,
    })
}

/// "A, B and C". Not more than `most`, and then how many there are besides.
fn listed(all: &[String], most: usize) -> String {
    if all.len() > most {
        return format!("{} and {} more", all[..most].join(", "), all.len() - most);
    }
    match all {
        [one] => one.clone(),
        [front @ .., last] => format!("{} and {last}", front.join(", ")),
        [] => String::new(),
    }
}

/// The same in English, for a program that says it in the language of the desktop.
fn in_english(program: &str, args: &[&str], sys: &dyn System) -> Option<String> {
    let all: Vec<&str> = ["LC_ALL=C", program].iter().chain(args).copied().collect();
    read("env", &all, sys)
}

/// A name as `nmcli -t` writes it, with `\:` for a colon.
fn network_name(said: &str) -> String {
    clean(&said.replace("\\:", ":").replace("\\\\", "\\"))
}

fn saved_wifi(sys: &dyn System) -> Result<String, String> {
    let said = in_english("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show"], sys).ok_or("Makase could not read the saved networks.")?;
    let name = |line: &str| line.strip_suffix(":802-11-wireless").map(network_name).filter(|name| !name.is_empty());
    let all: Vec<String> = said.lines().filter_map(name).collect();
    Ok(match all.len() {
        0 => "No Wi-Fi network is saved.".into(),
        1 => format!("One Wi-Fi network is saved: {}.", all[0]),
        n => format!("{n} Wi-Fi networks are saved: {}.", listed(&all, 20)),
    })
}

/// What the last look around found. A new one takes seconds.
fn near_wifi(sys: &dyn System) -> Result<String, String> {
    let fields = ["-t", "-f", "IN-USE,SIGNAL,DEVICE,SSID", "device", "wifi", "list", "--rescan", "no"];
    let said = in_english("nmcli", &fields, sys).ok_or("Makase could not read which networks are near.")?;
    let mut all: Vec<String> = Vec::new();
    for line in said.lines() {
        let mut parts = line.splitn(4, ':').skip(1);
        let (Some(signal), Some(name)) = (parts.next(), parts.nth(1).map(network_name)) else {
            continue;
        };
        // One network has several boxes that send it, and the strongest comes first.
        let is_new = !name.is_empty() && !all.iter().any(|one| one.starts_with(&format!("{name} at ")));
        if is_new && signal.parse::<u8>().is_ok() {
            all.push(format!("{name} at {signal}%"));
        }
    }
    Ok(match &all[..] {
        [] => "No Wi-Fi network is in range, or Wi-Fi is off.".into(),
        all => format!("Wi-Fi networks in range: {}.", listed(all, 10)),
    })
}

fn cable(sys: &dyn System) -> Result<String, String> {
    let said = in_english("nmcli", &["-t", "-f", "TYPE,STATE,DEVICE", "device"], sys).ok_or("Makase could not read the network ports.")?;
    let ports: Vec<(&str, &str)> = said.lines().filter_map(|line| line.strip_prefix("ethernet:")?.split_once(':')).collect();
    let is = |starts: &[&str]| ports.iter().find(|(state, _)| starts.iter().any(|start| state.starts_with(start)));
    Ok(match (is(&["connected"]), is(&["disconnected", "connecting", "deactivating"])) {
        _ if ports.is_empty() => "This computer has no port for a network cable.".into(),
        (Some((_, port)), _) => format!("Yes, a network cable is plugged in and connected, on {}.", clean(port)),
        (None, Some((_, port))) => format!("A network cable is plugged in on {}, and it is not connected.", clean(port)),
        (None, None) => "No network cable is plugged in.".into(),
    })
}

/// The devices that this computer knows over Bluetooth, and which of them are connected.
fn paired(sys: &dyn System) -> Result<String, String> {
    if !sys.has_bluetooth() {
        return Ok("This computer has no Bluetooth.".into());
    }
    let list = |kind: &str| {
        let said = read("bluetoothctl", &["devices", kind], sys)?;
        let name = |line: &str| Some(shortened(line.trim().strip_prefix("Device ")?.split_once(' ')?.1, 60));
        Some(said.lines().filter_map(name).filter(|name| !name.is_empty()).collect::<Vec<String>>())
    };
    let all = list("Paired").ok_or("Makase could not read what is paired over Bluetooth.")?;
    let is_off = flag(sys, &["bluetooth", "power", "is-on"]) == Some(false);
    let now = if is_off { Vec::new() } else { list("Connected").unwrap_or_default() };
    let how = match &now[..] {
        _ if is_off => "Bluetooth is off now.".into(),
        [] => "None of them is connected now.".into(),
        now => format!("Connected now: {}.", listed(now, 12)),
    };
    Ok(match &all[..] {
        [] => "Nothing is paired over Bluetooth.".into(),
        all => format!("Paired over Bluetooth: {}. {how}", listed(all, 12)),
    })
}

fn router(sys: &dyn System) -> Result<String, String> {
    // Nothing is sent there. This is how the way to it would start.
    let said = sys
        .ask("ip", &words(&["-4", "-j", "route", "get", "1.1.1.1"]))
        .map_err(|_| "Makase could not read the network.")?;
    let said: Value = serde_json::from_str(&said.stdout).unwrap_or_default();
    Ok(match said[0]["gateway"].as_str().map(clean) {
        Some(router) => format!("The router is {router}."),
        None => "This computer has no way to a router now.".into(),
    })
}

/// The address that is burned into a network card. Wi-Fi may use another one.
fn hardware_address(sys: &dyn System) -> Result<String, String> {
    let said = read("ip", &["-d", "-j", "address"], sys).ok_or("Makase could not read the network cards.")?;
    let all: Vec<Value> = serde_json::from_str(&said).map_err(|_| "Makase could not read the network cards.")?;
    let is_card = |one: &&Value| one["link_type"] == "ether" && one["linkinfo"]["info_kind"].is_null() && !is_tunnel(one);
    let mut cards: Vec<&Value> = all.iter().filter(is_card).collect();
    cards.sort_by_key(|one| one["operstate"] != "UP");
    let one = |card: &&Value| Some(format!("{} on {}", clean(card["address"].as_str()?), clean(card["ifname"].as_str()?)));
    let all: Vec<String> = cards.iter().filter_map(one).collect();
    Ok(match &all[..] {
        [] => "This computer has no network card.".into(),
        [one] => format!("The MAC address is {one}."),
        all => format!("The MAC addresses are {}.", listed(all, 4)),
    })
}

fn tailscale(sys: &dyn System) -> Result<String, String> {
    let Ok(out) = sys.ask("tailscale", &words(&["status", "--json"])) else {
        return Ok("Tailscale is not installed here.".into());
    };
    let said: Value = serde_json::from_str(&out.stdout).unwrap_or_default();
    Ok(match said["BackendState"].as_str() {
        Some("Running") => "Tailscale is connected.".into(),
        Some("Stopped") => "Tailscale is installed and not connected.".into(),
        Some("NeedsLogin") => "Tailscale is installed, and nobody is signed in to it.".into(),
        _ => "Tailscale is installed and does not run.".into(),
    })
}

/// Whether a service runs. `None` if systemd does not say.
fn runs(service: &str, sys: &dyn System) -> Option<bool> {
    // It fails for one that does not run, and says so all the same.
    let out = sys.ask("systemctl", &words(&["is-active", service])).ok()?;
    match out.stdout.trim() {
        "active" | "reloading" | "activating" => Some(true),
        "inactive" | "failed" | "deactivating" | "unknown" => Some(false),
        _ => None,
    }
}

fn ssh(sys: &dyn System) -> Result<String, String> {
    Ok(match runs("sshd", sys).ok_or("Makase could not read whether SSH is on.")? {
        true => "SSH is on, so you can sign in here from another computer.".into(),
        false => "SSH is off, so nobody can sign in here from another computer. It is in the Omarchy menu, under Setup > Security > SSHD.".into(),
    })
}

fn firewall(sys: &dyn System) -> Result<String, String> {
    const NO: &str = "Makase could not read whether the firewall is on.";
    let said = read("cat", &["/etc/ufw/ufw.conf"], sys).ok_or(NO)?;
    let is_enabled = said.lines().map(str::trim).any(|line| line.eq_ignore_ascii_case("ENABLED=yes"));
    Ok(match is_enabled && runs("ufw", sys).ok_or(NO)? {
        true => "The firewall is on. It blocks what other computers send here unasked, except for LocalSend and what you allowed.".into(),
        false => "The firewall is off.".into(),
    })
}

/// How long the processor is watched.
const WATCHED: Duration = Duration::from_millis(if cfg!(test) { 0 } else { 400 });

fn busy(sys: &dyn System) -> Result<String, String> {
    // The time since the start in all, and the part of it with nothing to do.
    // What `ask` was told once it says again, and here the second look counts.
    let times = || {
        let said = sys.run("cat", &words(&["/proc/stat"])).ok()?.stdout;
        let numbers: Vec<f64> = said.lines().next()?.strip_prefix("cpu ")?.split_whitespace().filter_map(|word| word.parse().ok()).collect();
        // The last two are in the first two already.
        (numbers.len() >= 5).then(|| (numbers[..numbers.len().min(8)].iter().sum::<f64>(), numbers[3] + numbers[4]))
    };
    let before = times();
    std::thread::sleep(WATCHED);
    let part = before.zip(times()).filter(|(before, now)| now.0 > before.0);
    let part = part.map(|(before, now)| 100.0 - 100.0 * (now.1 - before.1) / (now.0 - before.0));
    let part = part.ok_or("Makase could not read how busy the processor is.")?.clamp(0.0, 100.0);
    Ok(format!("The processor is {part:.0}% busy. To see what uses it, type: what is running"))
}

fn swap(sys: &dyn System) -> Result<String, String> {
    let said = read("free", &["-b"], sys);
    let numbers = said.as_deref().and_then(|said| said.lines().nth(2));
    let numbers: Vec<f64> = numbers.map_or(Vec::new(), |line| line.split_whitespace().filter_map(|word| word.parse().ok()).collect());
    let [all, used, ..] = numbers[..] else {
        return Err("Makase could not read how much swap is in use.".into());
    };
    let size = |bytes: f64| amount(bytes / f64::from(1 << 30), "GB");
    Ok(if all == 0.0 {
        "This computer has no swap.".into()
    } else {
        format!("{} of {} of swap is in use.", size(used), size(all))
    })
}

fn drives(sys: &dyn System) -> Result<String, String> {
    let said = read("lsblk", &["-J", "-b", "-d", "-o", "NAME,SIZE,TYPE,TRAN,MODEL"], sys);
    let said: Value = said
        .and_then(|said| serde_json::from_str(&said).ok())
        .ok_or("Makase could not read which drives there are.")?;
    let one = |drive: &Value| {
        let size = drive["size"].as_f64().or_else(|| drive["size"].as_str()?.parse().ok()).filter(|size| *size > 0.0)?;
        // The memory that Omarchy uses as swap looks like a drive.
        let is_drive = drive["type"] == "disk" && !drive["name"].as_str()?.starts_with("zram");
        let name = drive["model"].as_str().map(|name| shortened(name, 40)).filter(|name| !name.is_empty());
        let name = name.unwrap_or_else(|| clean(drive["name"].as_str().unwrap_or("A drive")));
        let size = if size < 1e12 { amount(size / 1e9, "GB") } else { amount(size / 1e12, "TB") };
        let by = if drive["tran"] == "usb" { " over USB" } else { "" };
        is_drive.then(|| format!("{name} with {size}{by}"))
    };
    let all: Vec<String> = said["blockdevices"].as_array().into_iter().flatten().filter_map(one).collect();
    Ok(match &all[..] {
        [] => "No drive was found.".into(),
        [one] => format!("One drive is connected: {one}."),
        all => format!("{} drives are connected: {}.", all.len(), listed(all, 8)),
    })
}

fn encrypted(sys: &dyn System) -> Result<String, String> {
    const NO: &str = "Makase could not read whether the disk is encrypted.";
    let root = read("findmnt", &["-n", "-o", "SOURCE", "/"], sys).ok_or(NO)?;
    // `/dev/mapper/root[/@]` names the part of the disk as well.
    let root = root.trim().split('[').next().filter(|root| root.starts_with("/dev/")).ok_or(NO)?;
    let under = read("lsblk", &["-n", "-s", "-o", "TYPE", root], sys).ok_or(NO)?;
    let is_locked = under.split_whitespace().any(|kind| kind.ends_with("crypt"));
    Ok(if is_locked { "Yes, the disk is encrypted." } else { "No, the disk is not encrypted." }.into())
}

fn battery_health(sys: &dyn System) -> Result<String, String> {
    const NAMES: &[&str] = &["BAT0", "BAT1", "BATT", "macsmc-battery"];
    const FILES: &[&str] = &["energy_full", "energy_full_design", "charge_full", "charge_full_design", "cycle_count"];
    if !sys.has_battery() {
        return Ok("This computer has no battery.".into());
    }
    let files = NAMES.iter().flat_map(|name| FILES.iter().map(move |file| format!("/sys/class/power_supply/{name}/{file}")));
    let args: Vec<String> = ["-s", "-H", ""].map(String::from).into_iter().chain(files).collect();
    // It fails for the files that are not there, and reads the others.
    let said = sys.ask("grep", &args).map(|out| out.stdout).unwrap_or_default();
    let number = |file: &str| {
        let line = said.lines().find_map(|line| line.split_once(&format!("/{file}:")));
        line.and_then(|(_, number)| number.trim().parse::<f64>().ok()).filter(|number| *number > 0.0)
    };
    let part = |kind: &str| number(&format!("{kind}_full")).zip(number(&format!("{kind}_full_design")));
    let (full, new) = part("energy").or_else(|| part("charge")).ok_or("This battery does not say how worn it is.")?;
    let times = number("cycle_count").map_or(String::new(), |times| format!(" It has been through {times:.0} charges."));
    Ok(format!("The battery holds {:.0}% of what it held when it was new.{times}", 100.0 * full / new))
}

fn channel(sys: &dyn System) -> Result<String, String> {
    let said = read("omarchy-channel-current", &[], sys).ok_or("Makase could not read the update channel.")?;
    Ok(match said.trim() {
        "rc" => "Omarchy is on the release candidate channel, called rc.".into(),
        "dev" => "Omarchy runs from a copy of its source, which is the dev channel.".into(),
        channel @ ("stable" | "edge") => format!("Omarchy is on the {channel} channel."),
        _ => "Omarchy does not know which channel it is on.".into(),
    })
}

fn updated(sys: &dyn System) -> Result<String, String> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let said = read("grep", &["-a", "starting full system upgrade", "/var/log/pacman.log"], sys);
    // `[2026-12-20T10:11:12+0100] [PACMAN] starting full system upgrade`
    let day = said.as_deref().and_then(|said| said.lines().last()?.trim_start().strip_prefix('[')?.get(..10));
    let day = day.and_then(|day| {
        let mut parts = day.splitn(3, '-').map(|part| part.parse::<usize>().ok());
        let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
        Some(format!("{day} {} {year}", MONTHS.get(month.checked_sub(1)?)?))
    });
    Ok(match day {
        Some(day) => format!("This computer was last updated on {day}. To see whether updates are ready, type: any updates"),
        None => "There is no update in the list of what was installed.".into(),
    })
}

/// What Omarchy can start from, where it uses systemd-boot. Everybody may read it.
const SNAPSHOTS: &str = "/var/lib/omarchy/boot/entries";

fn snapshots(list: &Path, sys: &dyn System) -> String {
    const MORE: &str = "Omarchy makes one before each update.";
    let Ok(said) = std::fs::read_to_string(list) else {
        let has = sys.ask("snapper", &words(&["--version"])).is_ok();
        return match has {
            true => format!("{MORE} The list of them needs the password, so Makase cannot read it. You see it in a terminal with: omarchy snapshot list"),
            false => "This computer makes no snapshots.".into(),
        };
    };
    // `snapshot-12<tab>entry<tab>title`
    let mut all: Vec<(u32, String)> = said
        .lines()
        .filter_map(|line| {
            let (number, rest) = line.strip_prefix("snapshot-")?.split_once('\t')?;
            Some((number.parse().ok()?, shortened(rest.split_once('\t')?.1, 60)))
        })
        .collect();
    all.sort_by_key(|(number, _)| std::cmp::Reverse(*number));
    match &all[..] {
        [] => format!("There is no snapshot to go back to yet. {MORE}"),
        [(_, newest), rest @ ..] => {
            let count = if rest.is_empty() {
                "One snapshot is".into()
            } else {
                format!("{} snapshots are", all.len())
            };
            format!("{count} there. The newest is {newest}. To start one, open the Omarchy menu and go to System > Snapshots.")
        }
    }
}

fn language(sys: &dyn System) -> Result<String, String> {
    const NAMES: &[(&str, &str)] = &[
        ("en", "English"),
        ("de", "German"),
        ("es", "Spanish"),
        ("es-MX", "Mexican Spanish"),
        ("fr", "French"),
        ("it", "Italian"),
        ("pt", "Portuguese"),
        ("pt-BR", "Brazilian Portuguese"),
        ("nl", "Dutch"),
        ("da", "Danish"),
        ("no", "Norwegian"),
        ("sv", "Swedish"),
        ("fi", "Finnish"),
        ("pl", "Polish"),
        ("cs", "Czech"),
        ("uk", "Ukrainian"),
        ("ru", "Russian"),
        ("tr", "Turkish"),
        ("ja", "Japanese"),
        ("ko", "Korean"),
        ("zh-CN", "Chinese"),
        ("zh-TW", "Taiwanese Chinese"),
    ];
    let said = read("omarchy-language", &[], sys).ok_or("Makase could not read the language of Omarchy.")?;
    let code = shortened(&said, 12);
    if code.is_empty() {
        return Err("Makase could not read the language of Omarchy.".into());
    }
    let name = NAMES.iter().find(|(one, _)| *one == code).map_or(code.as_str(), |(_, name)| name);
    Ok(format!("The language of Omarchy is {name}."))
}

fn hibernate(sys: &dyn System) -> Result<String, String> {
    let out = sys
        .ask("omarchy-hibernation-available", &[])
        .map_err(|_| "Makase could not read whether this computer can hibernate.")?;
    Ok(if out.ok {
        "Yes, hibernation is set up. It is in the Omarchy menu, under System > Hibernate."
    } else {
        "No, hibernation is not set up. To set it up, type this in a terminal: omarchy hibernation setup"
    }
    .into())
}

/// True on Omarchy 4.5, which does less by itself.
fn is_4_5(sys: &dyn System) -> bool {
    read("omarchy", &["version"], sys).is_some_and(|said| said.trim().trim_start_matches('v').starts_with("4.5"))
}

fn lid(sys: &dyn System) -> String {
    let alone = if is_4_5(sys) {
        "Closing the lid locks the computer and puts it to sleep."
    } else {
        "Closing the lid locks the computer. On battery it goes to sleep as well, and on the charger it stays on."
    };
    format!("{alone} With another screen connected, only the laptop screen turns off.")
}

fn fingerprint(sys: &dyn System) -> Result<String, String> {
    let has_reader = sys.ask("omarchy-hw-fingerprint", &[]).is_ok_and(|out| out.ok);
    if !has_reader {
        return Ok("Omarchy found no fingerprint reader in this computer.".into());
    }
    let user = read("id", &["-un"], sys)
        .map(|user| user.trim().to_string())
        .ok_or("Makase could not read the fingerprints.")?;
    // ` - #0: right-index-finger`
    let said = in_english("fprintd-list", &[&user], sys).unwrap_or_default();
    let fingers = said.lines().filter(|line| line.trim_start().starts_with("- #")).count();
    Ok(match fingers {
        0 => "No fingerprint is set up. It is in the Omarchy menu, under Setup > Security > Fingerprint.".into(),
        1 => "Yes, one finger is set up.".into(),
        n => format!("Yes, {n} fingers are set up."),
    })
}

fn printers(sys: &dyn System) -> Result<String, String> {
    const NONE: &str = "No printer is set up. To add one, type: open print settings";
    let said = in_english("lpstat", &["-e"], sys).unwrap_or_default();
    let all: Vec<String> = said.lines().map(|name| shortened(name, 60)).filter(|name| !name.is_empty()).collect();
    // `system default destination: Brother`
    let first = in_english("lpstat", &["-d"], sys).unwrap_or_default();
    let first = first.split_once("destination: ").map(|(_, name)| shortened(name, 60)).filter(|name| all.contains(name));
    Ok(match &all[..] {
        [] => NONE.into(),
        [one] => format!("One printer is set up: {one}."),
        all => {
            let first = first.map_or(String::new(), |name| format!(" {name} is the default."));
            format!("{} printers are set up: {}.{first}", all.len(), listed(all, 8))
        }
    })
}

fn agent(sys: &dyn System) -> Result<String, String> {
    let said = read("omarchy-default-agent", &[], sys).ok_or("Makase could not read the default AI agent.")?;
    Ok(match shortened(&said, 40).as_str() {
        "" => "No AI agent is set as the default.".into(),
        "local" => "The default AI agent is a model on this computer.".into(),
        name => format!("The default AI agent is {name}."),
    })
}

fn dictation(sys: &dyn System) -> Result<String, String> {
    let out = sys.ask("omarchy-default-dictation", &[]).map_err(|_| "Makase could not read what dictation uses.")?;
    Ok(match shortened(&out.stdout, 40).as_str() {
        name if out.ok && !name.is_empty() => format!("Dictation uses {name}."),
        _ => "Dictation is not set up. It is in the Omarchy menu, under Setup > Defaults > Dictation.".into(),
    })
}

fn files_app(sys: &dyn System, paths: &Paths) -> Result<String, String> {
    let said = read("xdg-mime", &["query", "default", "inode/directory"], sys).unwrap_or_default();
    let id = said.trim().trim_end_matches(".desktop");
    let shelf = Shelf::read(paths);
    let name = shelf.all().iter().find(|app| app.id == id).map(|app| app.name.clone());
    let name = name
        .or_else(|| Some(clean(id)).filter(|id| !id.is_empty()))
        .ok_or("Makase could not read which app opens folders.")?;
    Ok(format!("Folders open in {name}."))
}

/// The version of the package that owns a file, or of the one with that name.
fn package(args: &[&str], sys: &dyn System) -> Option<(String, String)> {
    let said = in_english("pacman", args, sys)?;
    let line = said.lines().next()?;
    // `/usr/share/applications/gimp.desktop is owned by gimp 3.0.4-1`
    let (name, version) = line.rsplit_once(" is owned by ").map_or(line, |(_, package)| package).trim().split_once(' ')?;
    // What is behind the dash only counts how often the same version was packed.
    let version = version.rsplit_once('-').map_or(version, |(version, _)| version);
    let version = version.split_once(':').map_or(version, |(_, version)| version);
    Some((clean(name), clean(version)))
}

/// The package behind an app.
fn package_of(id: &str, sys: &dyn System) -> Option<(String, String)> {
    let is_name = id.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-+".contains(&byte));
    is_name.then(|| package(&["-Qo", &format!("/usr/share/applications/{id}.desktop")], sys)).flatten()
}

fn installed(given: &str, sys: &dyn System, paths: &Paths) -> Result<String, String> {
    let said: Vec<&str> = given.split_whitespace().collect();
    let shelf = Shelf::read(paths);
    if let [app, ..] = shelf.named(&said)[..] {
        let version = package_of(&app.id, sys).map_or(String::new(), |(_, version)| format!(", version {version}"));
        return Ok(format!("Yes, {} is installed{version}.", app.name));
    }
    let name = said.join("-").to_lowercase();
    let is_name = !name.starts_with('-') && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-+@".contains(&byte));
    Ok(match is_name.then(|| package(&["-Q", &name], sys)).flatten() {
        Some((name, version)) => format!("Yes, {name} is installed, version {version}."),
        None => format!("No app called {} is installed here.", shortened(given, 60)),
    })
}

fn app_version(id: &str, sys: &dyn System, paths: &Paths) -> Result<String, String> {
    let shelf = Shelf::read(paths);
    let Some(app) = shelf.all().iter().find(|app| app.id == id) else {
        return installed(id, sys, paths);
    };
    if app.web.is_some() {
        return Ok(format!("{} is a web app, so it has no version here.", app.name));
    }
    Ok(match package_of(&app.id, sys) {
        Some((_, version)) => format!("{} is version {version}.", app.name),
        None => format!("{} came from no package, so Makase cannot tell its version.", app.name),
    })
}

/// Where the settings are kept. Only the files that are there.
fn config(paths: &Paths) -> String {
    const FILES: &[(&str, &str)] = &[
        ("bindings.lua", "the keys"),
        ("monitors.lua", "the screens"),
        ("input.lua", "the keyboard and the mouse"),
        ("looknfeel.lua", "the look of windows"),
        ("autostart.lua", "what starts at login"),
    ];
    let folder = paths.home.join(".config/hypr");
    let there = FILES.iter().filter(|(file, _)| folder.join(file).is_file());
    let there: Vec<String> = there.map(|(file, what)| format!("{file} for {what}")).collect();
    let more = if there.is_empty() { String::new() } else { format!(", such as {}", listed(&there, 9)) };
    let shell = apps::short(&paths.shell_json(), paths);
    format!(
        "Hyprland's settings are in {}{more}. The bar, the dock and the lock times are in {shell}.",
        apps::short(&folder, paths)
    )
}

fn icons(sys: &dyn System) -> Result<String, String> {
    match sys.ask("omarchy-icons-current", &[]) {
        Ok(out) if out.ok && !out.stdout.trim().is_empty() => Ok(format!("The icon set is {}.", shortened(&out.stdout, 60))),
        Ok(_) => Err("Makase could not read the icon set.".into()),
        Err(_) => Ok("This Omarchy has no icon sets to choose from.".into()),
    }
}

fn icon_sets(sys: &dyn System) -> Result<String, String> {
    let Ok(out) = sys.ask("omarchy-icons-list", &[]) else {
        return Ok("This Omarchy has no icon sets to choose from.".into());
    };
    let all: Vec<String> = out.stdout.lines().map(|name| shortened(name, 60)).filter(|name| !name.is_empty()).collect();
    if all.is_empty() {
        return Err("Makase could not read the icon sets.".into());
    }
    let now = icons(sys).map_or(String::new(), |now| format!(" {now}"));
    Ok(format!("{} icon sets are installed: {}.{now}", all.len(), listed(&all, 20)))
}

fn layout(sys: &dyn System) -> Result<String, String> {
    let said = read("omarchy-hyprland-workspace-layout-current", &[], sys).unwrap_or_default();
    let how = match said.trim() {
        "dwindle" => "the tiling layout, called dwindle, which shows all windows side by side",
        "scrolling" => "the scrolling layout, with the windows in one long row",
        "floating" => "the floating layout, where windows lie over each other",
        _ => return Err("Makase could not read the layout of this workspace.".into()),
    };
    let here = hypr::workspace(sys)
        .ok()
        .filter(|now| *now > 0)
        .map_or("This workspace".into(), |now| format!("Workspace {now}"));
    Ok(format!("{here} uses {how}."))
}

fn turned(sys: &dyn System) -> Result<String, String> {
    let said = read("hyprctl", &["monitors", "-j"], sys);
    let all: Vec<Value> = said.and_then(|said| serde_json::from_str(&said).ok()).unwrap_or_default();
    let one = |screen: &Value| {
        let how = match screen["transform"].as_i64()? {
            0 => "is upright",
            1 => "is turned by 90 degrees",
            2 => "is upside down",
            3 => "is turned by 270 degrees",
            _ => "is mirrored like a page in a window",
        };
        Some(format!("{} {how}", clean(screen["name"].as_str()?)))
    };
    let all: Vec<String> = all.iter().filter_map(one).collect();
    if all.is_empty() {
        return Err("Makase could not read which way up the screen is.".into());
    }
    Ok(format!("{}.", listed(&all, 9)))
}

/// Hyprland leaves a screen that shows the same as another out of its usual list.
fn mirrored(sys: &dyn System) -> Result<String, String> {
    let said = read("hyprctl", &["monitors", "all", "-j"], sys);
    let all: Vec<Value> = said.and_then(|said| serde_json::from_str(&said).ok()).unwrap_or_default();
    if all.is_empty() {
        return Err("Makase could not read which screens there are.".into());
    }
    let same = |screen: &&Value| screen["disabled"] != true && screen["mirrorOf"].as_str().is_some_and(|of| !["", "none"].contains(&of));
    let same: Vec<String> = all.iter().filter(same).filter_map(|screen| Some(clean(screen["name"].as_str()?))).collect();
    Ok(match &same[..] {
        [] if all.len() == 1 => "No, there is only one screen.".into(),
        [] => "No, each screen shows its own picture.".into(),
        [one] => format!("Yes, {one} shows the same as another screen."),
        all => format!("Yes, {} show the same as another screen.", listed(all, 6)),
    })
}

fn webcam(sys: &dyn System) -> Result<String, String> {
    let out = sys.ask("omarchy-capture-webcam-list", &[]).map_err(|_| "Makase could not read which webcams there are.")?;
    // `/dev/video0  Laptop Camera: Laptop Camera (usb-0000:00:14.0-6):`
    let name = |line: &str| {
        let name = line.trim().split_once(' ')?.1.split(" (usb-").next()?;
        let name = name.split_once(": ").map_or(name, |(name, _)| name);
        Some(shortened(name.trim().trim_end_matches(':'), 60)).filter(|name| !name.is_empty())
    };
    let all: Vec<String> = out.stdout.lines().filter_map(name).collect();
    Ok(match &all[..] {
        [] => "No webcam is connected.".into(),
        [one] => format!("One webcam is connected: {one}."),
        all => format!("{} webcams are connected: {}.", all.len(), listed(all, 6)),
    })
}

/// The plugins that are on. Most of them are parts of Omarchy itself.
fn plugins(sys: &dyn System) -> Result<String, String> {
    let said = read("omarchy", &["plugin", "list", "--json"], sys);
    let all: Vec<Value> = said.and_then(|said| serde_json::from_str(&said).ok()).unwrap_or_default();
    if all.is_empty() {
        return Err("Makase could not read the plugins.".into());
    }
    let on = |own: bool| all.iter().filter(move |one| one["enabled"] == true && (one["firstParty"] == true) == own);
    let added: Vec<String> = on(false).filter_map(|one| Some(shortened(one["name"].as_str().or(one["id"].as_str())?, 40))).collect();
    let own = match on(true).count() {
        1 => "one of Omarchy's own is on".to_string(),
        own => format!("{own} of Omarchy's own are on"),
    };
    Ok(match &added[..] {
        [] => format!("No plugin was added, or none of them is on, and {own}."),
        added => format!("Plugins that were added and are on: {}. Besides them {own}.", listed(added, 12)),
    })
}

fn screen_here(sys: &dyn System) -> Result<String, String> {
    let said = read("hyprctl", &["monitors", "-j"], sys);
    let all: Vec<Value> = said.and_then(|said| serde_json::from_str(&said).ok()).unwrap_or_default();
    let here = all.iter().find(|screen| screen["focused"] == true).and_then(|screen| screen["name"].as_str());
    let here = here.map(clean).ok_or("Makase could not read which screen is in use.")?;
    let more = if all.len() == 1 { " It is the only one that is on." } else { "" };
    Ok(format!("You are on the screen {here}.{more}"))
}

fn window(sys: &dyn System) -> Result<String, String> {
    let Some(window) = hypr::active(sys)? else {
        return Ok("No window is in use.".into());
    };
    let how = match window.full {
        0 if window.pinned => "It floats and stays on top on every workspace",
        0 if window.floating => "It floats",
        0 => "It is tiled",
        1 => "It is as wide as the screen",
        _ => "It is full screen",
    };
    let place = if window.workspace > 0 {
        format!(", on workspace {}", window.workspace)
    } else {
        String::new()
    };
    Ok(format!("You are in {}. {how}{place}.", shortened(&window.shown(), 120)))
}

fn scratchpad(sys: &dyn System) -> Result<String, String> {
    let all = hypr::windows(sys)?;
    let inside: Vec<String> = all
        .iter()
        .filter(|window| window.workspace_name == "special:scratchpad" && !window.is_minimized())
        .map(|window| shortened(&window.shown(), 80))
        .collect();
    Ok(match &inside[..] {
        [] => "The scratchpad is empty.".into(),
        all => format!("In the scratchpad: {}.", listed(all, 8)),
    })
}

/// When `hyprsunset` warms the screen by the clock, as its file says.
fn night_times(paths: &Paths) -> String {
    let said = std::fs::read_to_string(paths.home.join(".config/hypr/hyprsunset.conf")).unwrap_or_default();
    let mut warm: Vec<String> = Vec::new();
    for block in said.split("profile").skip(1) {
        let lines: Vec<&str> = block.lines().map(str::trim).filter(|line| !line.starts_with('#')).collect();
        let value = |name: &str| lines.iter().find_map(|line| line.strip_prefix(name)?.trim_start().strip_prefix('=')).map(str::trim);
        let is_time = |time: &&str| time.len() <= 5 && time.bytes().all(|byte| byte.is_ascii_digit() || byte == b':');
        if let (Some(time), Some(_)) = (value("time").filter(is_time), value("temperature")) {
            warm.push(time.into());
        }
    }
    match &warm[..] {
        [] => "Omarchy has no time set for the night light, so it comes on when you turn it on. You can type a time, such as: night light on at 9 pm".into(),
        all => format!("The night light changes at {}, as ~/.config/hypr/hyprsunset.conf says.", listed(all, 6)),
    }
}

/// How many notifications Omarchy has of the last day.
fn alerts(paths: &Paths) -> String {
    let count = |file: &str| {
        let text = std::fs::read_to_string(paths.omarchy_state.join("notifications").join(file)).ok()?;
        let all: Vec<Value> = serde_json::from_str(&text).ok()?;
        // Omarchy's own tips are among them.
        Some(all.iter().filter(|one| one["app"] != "omarchy-action").count())
    };
    const SEE: &str = "To see the last ones, type: show my notifications";
    match count("live.json").unwrap_or(0) + count("history.json").unwrap_or(0) {
        0 => "Omarchy kept no notification from the last day.".into(),
        1 => format!("Omarchy has one notification from the last day. {SEE}"),
        n => format!("Omarchy has {n} notifications from the last day. {SEE}"),
    }
}

fn gestures(sys: &dyn System) -> String {
    if is_4_5(sys) {
        return "This Omarchy has no gestures for the touchpad until you add them in ~/.config/hypr/input.lua.".into();
    }
    "Three fingers to the left or right change the workspace, up opens the console, and down opens the Omarchy menu. Four fingers to the left or right take the window \
     along, and down makes it full screen."
        .into()
}

/// Where Omarchy keeps the place of the weather, when somebody set one.
pub fn weather_file(paths: &Paths) -> std::path::PathBuf {
    paths.omarchy_state.join("settings/weather.json")
}

/// The name, where it is on the globe, and its country, as Omarchy wrote them.
pub fn weather_set(paths: &Paths) -> Option<Value> {
    let said: Value = serde_json::from_str(&std::fs::read_to_string(weather_file(paths)).ok()?).ok()?;
    said["name"].as_str().is_some_and(|name| !name.trim().is_empty()).then_some(said)
}

fn weather_place(sys: &dyn System, paths: &Paths) -> Result<String, String> {
    const CHANGE: &str = "To change that, type: set the weather place to Lisbon";
    if let Some(name) = weather_set(paths).and_then(|set| set["name"].as_str().map(|name| shortened(name, 60))) {
        return Ok(format!("The weather is for {name}, which is set in Omarchy. {CHANGE}"));
    }
    let said = read("omarchy-weather-location", &[], sys).map(|said| shortened(&said, 60)).filter(|name| !name.is_empty());
    Ok(match said {
        Some(name) => format!("The weather is for {name}. No place is set, so Omarchy takes the one this computer seems to be in. {CHANGE}"),
        None => format!("No place is set for the weather, and Omarchy could not find out where this computer is. {CHANGE}"),
    })
}

/// A place as it may be given to Omarchy. It becomes an argument and part of an address.
pub fn place_named(given: &str) -> Result<String, String> {
    let name = given.split_whitespace().collect::<Vec<_>>().join(" ");
    let is_name = |c: char| c.is_alphabetic() || " .,'-\u{2019}".contains(c);
    let is_place = name.chars().count() <= 60 && name.starts_with(char::is_alphabetic) && name.chars().all(is_name);
    if !is_place {
        return Err("Makase takes the name of a town for that, such as Lisbon.".into());
    }
    if name.chars().any(char::is_uppercase) {
        return Ok(name);
    }
    let big = |word: &str| word.chars().take(1).flat_map(char::to_uppercase).chain(word.chars().skip(1)).collect::<String>();
    Ok(name.split(' ').map(big).collect::<Vec<_>>().join(" "))
}

/// What `omarchy-weather-location` takes to set what was set.
pub fn place_args(set: &Value) -> Option<Vec<String>> {
    let mut args = vec!["--set".to_string(), place_named(set["name"].as_str()?).ok()?];
    if let (Some(north), Some(east)) = (set["latitude"].as_f64(), set["longitude"].as_f64()) {
        args.push(format!("{north},{east}"));
    }
    // Only Omarchy 4.6 writes it, and only that one takes it.
    if let Some(country) = set["country"].as_str().filter(|code| code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_uppercase())) {
        args.extend(["--country".into(), country.into()]);
    }
    Some(args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{find, tests::Kit, Read};
    use crate::reader;

    fn text(kit: &Kit, id: &str) -> String {
        tell(find(id).unwrap(), "", &kit.sys, &kit.paths).unwrap().unwrap_or_else(|why| format!("error: {why}"))
    }

    #[test]
    fn what_is_asked_finds_its_card() {
        for (request, wanted) in [
            ("what networks has this laptop saved", "ask.saved_wifi"),
            ("which wifi networks do i know", "ask.saved_wifi"),
            ("what wifi networks are near me", "ask.near_wifi"),
            ("is the ethernet cable plugged in", "ask.cable"),
            ("do i have a wired link", "ask.cable"),
            ("what bluetooth devices are paired", "ask.paired"),
            ("what's paired over bluetooth", "ask.paired"),
            ("which bluetooth devices are connected", "ask.devices"),
            ("what's my router's ip", "ask.router"),
            ("what's my mac address", "ask.mac"),
            ("is tailscale on", "ask.tailscale"),
            ("is ssh enabled", "ask.ssh"),
            ("is the firewall on", "ask.firewall"),
            ("how busy is the cpu right now", "ask.busy"),
            ("what percent of my ram is used", "ask.memory"),
            ("how much swap am i using", "ask.swap"),
            ("is my usb stick detected", "ask.drives"),
            ("is my disk encrypted", "ask.encrypted"),
            ("is my battery healthy", "ask.battery_health"),
            ("what update channel am i on", "ask.channel"),
            ("when did i last update", "ask.updated"),
            ("is there a snapshot i can go back to", "ask.snapshots"),
            ("what language is the system in", "ask.language"),
            ("can this laptop hibernate", "ask.hibernate"),
            ("what happens when i close the lid", "ask.lid"),
            ("is fingerprint login set up", "ask.fingerprint"),
            ("what printers do i have", "ask.printers"),
            ("what ai agent is the default", "ask.agent"),
            ("which dictation tool is set up", "ask.dictation"),
            ("what's my default file manager", "ask.files_app"),
            ("installed here htop", "ask.installed"),
            ("is my screen mirrored", "ask.mirrored"),
            ("do i have a webcam", "ask.webcam"),
            ("which shell plugins are on", "ask.plugins"),
            ("where is the hyprland config", "ask.config"),
            ("what icon theme am i using", "ask.icons"),
            ("what icon themes do i have", "ask.icon_sets"),
            ("what layout does this workspace have", "ask.layout"),
            ("is my screen rotated", "ask.turned"),
            ("which monitor am i on", "ask.screen_here"),
            ("is this window floating", "ask.window"),
            ("what's in the scratchpad", "ask.scratchpad"),
            ("when does the night light come on", "ask.night_times"),
            ("how long are notifications kept", "ask.alerts_kept"),
            ("does do not disturb delete my notifications", "ask.quiet_keeps"),
            ("how many notifications did i miss", "ask.alerts"),
            ("what touchpad gestures are there", "ask.gestures"),
            ("which city is the weather for", "ask.weather_place"),
            ("set the weather city to lisbon", "weather.place"),
            ("use my location for the weather", "weather.here"),
        ] {
            match reader::read(request, &Kit::new().here()) {
                Read::One(reading) => assert_eq!(reading.card.unwrap().id, wanted, "{request}"),
                _ => panic!("{request} is not for {wanted}"),
            }
        }
    }

    #[test]
    fn the_network_is_told_as_it_is() {
        let kit = Kit::new();
        kit.sys
            .reply(
                "env LC_ALL=C nmcli -t -f NAME,TYPE connection show",
                "Home:802-11-wireless\nCaf\\:e:802-11-wireless\nWired:802-3-ethernet\n",
            )
            .reply(
                "env LC_ALL=C nmcli -t -f IN-USE,SIGNAL,DEVICE,SSID device wifi list --rescan no",
                "*:70:wlan0:Home\n :40:wlan0:Home\n :30:wlan0:\n :20:wlan0:Next door\n",
            )
            .reply("env LC_ALL=C nmcli -t -f TYPE,STATE,DEVICE device", "wifi:connected:wlan0\nethernet:unavailable:enp3s0\n")
            .reply("ip -4 -j route get 1.1.1.1", r#"[{"gateway":"192.168.1.1","dev":"wlan0"}]"#)
            .reply(
                "ip -d -j address",
                r#"[{"ifname":"lo","link_type":"loopback","address":"00:00:00:00:00:00"},{"ifname":"wlan0","link_type":"ether","address":"3c:21:9c:10:20:30"}]"#,
            );
        assert_eq!(text(&kit, "ask.saved_wifi"), "2 Wi-Fi networks are saved: Home and Caf:e.");
        assert_eq!(text(&kit, "ask.near_wifi"), "Wi-Fi networks in range: Home at 70% and Next door at 20%.");
        assert_eq!(text(&kit, "ask.cable"), "No network cable is plugged in.");
        assert_eq!(text(&kit, "ask.router"), "The router is 192.168.1.1.");
        assert_eq!(text(&kit, "ask.mac"), "The MAC address is 3c:21:9c:10:20:30 on wlan0.");
    }

    #[test]
    fn what_is_paired_is_not_what_is_connected() {
        let kit = Kit::new();
        kit.sys
            .reply("omarchy bluetooth power is-on", "")
            .reply("bluetoothctl devices Paired", "Device 00:11:22:33:44:55 Buds\nDevice 00:11:22:33:44:66 Mouse\n")
            .reply("bluetoothctl devices Connected", "Device 00:11:22:33:44:66 Mouse\n");
        assert_eq!(text(&kit, "ask.paired"), "Paired over Bluetooth: Buds and Mouse. Connected now: Mouse.");
    }

    #[test]
    fn the_processor_is_watched_for_a_moment() {
        let kit = Kit::new();
        kit.sys
            .once("cat /proc/stat", "cpu  100 0 0 900 0 0 0 0 0 0\n")
            .reply("cat /proc/stat", "cpu  140 0 0 960 0 0 0 0 0 0\n");
        assert!(text(&kit, "ask.busy").starts_with("The processor is 40% busy."));
    }

    #[test]
    fn what_cannot_be_read_is_not_made_up() {
        for id in [
            "ask.busy",
            "ask.swap",
            "ask.encrypted",
            "ask.language",
            "ask.layout",
            "ask.turned",
            "ask.mirrored",
            "ask.plugins",
        ] {
            let text = text(&Kit::new(), id);
            assert!(text.starts_with("error: Makase could not read"), "{id}: {text}");
        }
    }

    #[test]
    fn a_disk_under_a_lock_is_encrypted() {
        let kit = Kit::new();
        kit.sys
            .reply("findmnt -n -o SOURCE /", "/dev/mapper/root[/@]\n")
            .reply("lsblk -n -s -o TYPE /dev/mapper/root", "crypt\npart\ndisk\n");
        assert_eq!(text(&kit, "ask.encrypted"), "Yes, the disk is encrypted.");
        let kit = Kit::new();
        kit.sys
            .reply("findmnt -n -o SOURCE /", "/dev/sda2\n")
            .reply("lsblk -n -s -o TYPE /dev/sda2", "part\ndisk\n");
        assert_eq!(text(&kit, "ask.encrypted"), "No, the disk is not encrypted.");
    }

    #[test]
    fn a_place_is_a_name_and_no_option() {
        assert_eq!(place_named("new york").as_deref(), Ok("New York"));
        assert_eq!(place_named("McAllen").as_deref(), Ok("McAllen"));
        for bad in ["", "--clear", "12", "a;b", "lisbon\u{0}", "../x", "a&b=c"] {
            assert!(place_named(bad).is_err(), "{bad}");
        }
        let set = serde_json::json!({"name": "Lisbon", "latitude": 38.7, "longitude": -9.1, "country": "PT"});
        assert_eq!(place_args(&set).unwrap(), ["--set", "Lisbon", "38.7,-9.1", "--country", "PT"]);
    }
}

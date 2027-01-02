//! Networks and what is connected without a cable: Wi-Fi networks, Bluetooth
//! devices, the wired connection, VPNs and Tailscale.
//!
//! The cards are in `src/cards/net.rs`. Turning Wi-Fi off and on is older and in
//! `outside.rs`.
//!
//! No password passes through here. A network that wants one is chosen in
//! Omarchy's own panel, and the password is typed there.

use crate::cards::{Effect, Owner, Value as Filled};
use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::WindowId;
use crate::journal::Back;
use crate::media::clean;
use crate::screen::listed;
use crate::slot::Took;
use crate::switch::flag;
use crate::system::{wait, words, Paths, System};
use serde_json::{json, Value};
use std::io::ErrorKind;
use std::time::Duration;

/// How long the network manager and BlueZ get to do what they were told.
const SOON: Duration = Duration::from_secs(2);
/// A device over Bluetooth takes longer to answer.
const DEVICE_SOON: Duration = Duration::from_secs(8);
/// How many names one answer has.
const MOST: usize = 12;

const WIFI_PANEL: &str = "omarchy.network";
const BLUETOOTH_PANEL: &str = "omarchy.bluetooth";
const TAILSCALE_PANEL: &str = "omarchy.tailscale";

pub fn plan(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Planned, String> {
    let given = deed.with.first().map_or("", String::as_str);
    let planned = Planned {
        says: deed.with.to_vec(),
        ..Planned::default()
    };
    let already = |why: String| {
        let already = Some(why);
        Ok(Planned { already, ..planned.clone() })
    };
    let runs = |detail: String| Planned { detail, ..planned.clone() };
    match deed.card.id {
        "net.wifi_flip" => {
            let on = !radio(sys)?;
            if !devices(sys)?.iter().any(|one| one.kind == "wifi") {
                return already("This computer has no Wi-Fi.".into());
            }
            let (to, was) = if on { ("on", "off") } else { ("off", "on") };
            Ok(Planned {
                about: Some(format!("It is {was} now.")),
                effect: (!on).then_some(Effect::Cuts),
                named: Some((format!("Turn Wi-Fi {to}"), format!("Wi-Fi is {to}."))),
                ..runs(format!("nmcli radio wifi {to}"))
            })
        }
        "bt.flip" => {
            let on = !is_powered(sys)?;
            let (to, was) = if on { ("on", "off") } else { ("off", "on") };
            Ok(Planned {
                about: Some(format!("It is {was} now.")),
                effect: (!on).then_some(Effect::Cuts),
                named: Some((format!("Turn Bluetooth {to}"), format!("Bluetooth is {to}."))),
                ..runs(format!("omarchy bluetooth power {to}"))
            })
        }
        "net.join" => {
            let link = saved_wifi(given, sys)?;
            if link.active {
                return already(format!("You are on {} already.", link.name));
            }
            let now = joined(sys)?;
            Ok(Planned {
                says: vec![link.name.clone()],
                about: now.as_ref().map(|now| format!("This leaves {}.", now.name)),
                effect: now.map(|_| Effect::Cuts),
                ..runs(up(&link))
            })
        }
        "net.find" => {
            let name = named(given)?;
            let seen = in_range(sys).unwrap_or_default().into_iter().find(|one| folded(&one.name) == folded(&name));
            let says = vec![name.clone()];
            if let Some(open) = seen.as_ref().filter(|one| one.is_open) {
                let now = joined(sys)?;
                let leaves = now.as_ref().map_or(String::new(), |now| format!(" This leaves {}.", now.name));
                return Ok(Planned {
                    says: vec![open.name.clone()],
                    about: Some(format!("It has no password, so everybody near can read what is sent without one.{leaves}")),
                    effect: now.map(|_| Effect::Cuts),
                    ..runs(format!("nmcli device wifi connect {}", open.name))
                });
            }
            let why = match seen {
                Some(_) => format!("{name} is not saved here and wants a password. Choose it in the panel and type the password there."),
                None => format!("{name} is not saved here and not in range as far as Makase sees. The panel looks for it again, and a password is typed there."),
            };
            Ok(Planned {
                says,
                about: Some(why),
                named: Some((format!("Open the Wi-Fi panel to join {name}"), "Opened the Wi-Fi panel.".into())),
                ..runs(summon(WIFI_PANEL))
            })
        }
        "net.leave" | "net.leave_from" => {
            let Some(now) = joined(sys)? else {
                return already("This computer is on no Wi-Fi network.".into());
            };
            if deed.card.id == "net.leave_from" && now.uuid != given {
                let name = saved_wifi(given, sys)?.name;
                return already(format!("This computer is not on {name}. It is on {}.", now.name));
            }
            let device = device_of("wifi", sys)?.ok_or("The network manager did not say which device Wi-Fi is on.")?;
            Ok(Planned {
                says: deed.with.iter().map(|_| now.name.clone()).collect(),
                about: Some("Wi-Fi stays on, and it does not join a network again by itself until you choose one.".into()),
                named: Some((format!("Leave the Wi-Fi network {}", now.name), format!("Left {}. Wi-Fi is still on.", now.name))),
                ..runs(format!("nmcli device disconnect {}", device.name))
            })
        }
        "net.forget" | "net.forget_this" => {
            let link = match deed.card.id {
                "net.forget" => saved_wifi(given, sys)?,
                _ => match joined(sys)? {
                    Some(now) => now,
                    None => return already("This computer is on no Wi-Fi network.".into()),
                },
            };
            let now = if link.active { " You are on it now." } else { "" };
            Ok(Planned {
                says: deed.with.iter().map(|_| link.name.clone()).collect(),
                about: Some(format!("Its password is gone with it.{now}")),
                named: Some((format!("Forget the Wi-Fi network {}", link.name), format!("Forgot {}.", link.name))),
                ..runs(format!("nmcli connection delete uuid {}", link.uuid))
            })
        }
        "net.wired_off" => match device_of("ethernet", sys)? {
            Some(wired) if wired.is_up() => Ok(Planned {
                about: joined(sys)?.is_none().then(|| "There is no other connection, so this takes the computer offline.".into()),
                ..runs(format!("nmcli device disconnect {}", wired.name))
            }),
            Some(_) => already("The wired connection is off already.".into()),
            None => already("This computer has no socket for a network cable.".into()),
        },
        "net.wired_on" => match device_of("ethernet", sys)? {
            Some(wired) if wired.is_up() => already("The wired connection is on already.".into()),
            Some(wired) if wired.state == "unavailable" => already("No network cable is plugged in.".into()),
            Some(wired) => Ok(runs(format!("nmcli device connect {}", wired.name))),
            None => already("This computer has no socket for a network cable.".into()),
        },
        "net.vpn_on" | "net.vpn_join" => {
            let all = vpns(sys)?;
            let one = match deed.card.id {
                "net.vpn_join" => all.iter().find(|vpn| vpn.uuid == given).ok_or("That VPN is not set up any more.")?,
                _ => match &all[..] {
                    [] => return already("No VPN is set up in the network settings. Type \"install tailscale\" or \"install nordvpn\" to add one.".into()),
                    [only] => only,
                    _ if all.iter().any(|vpn| vpn.active) => all.iter().find(|vpn| vpn.active).unwrap_or(&all[0]),
                    _ => {
                        let names: Vec<String> = all.iter().map(|vpn| vpn.name.clone()).collect();
                        return already(format!(
                            "Several VPNs are set up: {}. Name one, such as \"connect to the {} vpn\".",
                            listed(&names),
                            names[0]
                        ));
                    }
                },
            };
            if one.active {
                return already(format!("The VPN {} is connected already.", one.name));
            }
            Ok(Planned {
                says: deed.with.iter().map(|_| one.name.clone()).collect(),
                named: Some((format!("Connect the VPN {}", one.name), format!("Connected the VPN {}.", one.name))),
                ..runs(up(one))
            })
        }
        "net.tailscale_on" | "net.tailscale_off" => {
            let on = deed.card.id == "net.tailscale_on";
            match (tailscale(sys)?.as_str(), on) {
                ("missing", _) => already("Tailscale is not installed. Type \"install tailscale\" for that.".into()),
                ("NeedsLogin" | "NeedsMachineAuth", _) => already("Tailscale is not signed in. Type \"open tailscale\" for that.".into()),
                ("Running", true) => already("Tailscale is connected already.".into()),
                ("Running", false) => Ok(Planned {
                    effect: Some(Effect::Cuts),
                    ..runs("tailscale down".into())
                }),
                (_, true) => Ok(runs("tailscale up".into())),
                (_, false) => already("Tailscale is not connected.".into()),
            }
        }
        "net.tailscale" => match tailscale(sys)?.as_str() {
            "missing" => already("Tailscale is not installed. Type \"install tailscale\" for that.".into()),
            _ => Ok(runs(summon(TAILSCALE_PANEL))),
        },
        "net.portal" => Ok(Planned {
            about: Some("It asks a page of Omarchy whether this network wants a sign-in, and opens the page that answers.".into()),
            ..runs("omarchy network captive-portal".into())
        }),
        "bt.connect" | "bt.disconnect" | "bt.forget" => {
            if !has_bluetooth(sys) {
                return already("This computer has no Bluetooth.".into());
            }
            let one = device(given, sys)?;
            let (is_on, name) = (is_powered(sys)?, one.name.clone());
            let says = vec![name.clone()];
            match deed.card.id {
                "bt.connect" if one.connected => already(format!("{name} is connected already.")),
                "bt.connect" => Ok(Planned {
                    says,
                    about: (!is_on).then(|| "Bluetooth is off now. This turns it on.".into()),
                    ..runs(format!("omarchy bluetooth connect \"{name}\""))
                }),
                "bt.disconnect" if !one.connected => already(format!("{name} is not connected.")),
                "bt.disconnect" => Ok(Planned {
                    says,
                    ..runs(format!("omarchy bluetooth disconnect \"{name}\""))
                }),
                _ => Ok(Planned {
                    says,
                    about: Some("To use it again you have to pair it again.".into()),
                    ..runs(format!("omarchy bluetooth forget \"{name}\""))
                }),
            }
        }
        "bt.disconnect_all" => {
            let all: Vec<String> = known(sys)?.into_iter().filter(|one| one.connected).map(|one| one.name).collect();
            if all.is_empty() {
                return already("Nothing is connected over Bluetooth.".into());
            }
            Ok(Planned {
                about: Some(format!("Connected now: {}. Bluetooth stays on.", listed(&all))),
                ..runs(all.iter().map(|name| format!("omarchy bluetooth disconnect \"{name}\"")).collect::<Vec<_>>().join("\n"))
            })
        }
        "bt.find" => {
            let name = named(given)?;
            if !has_bluetooth(sys) {
                return already("This computer has no Bluetooth.".into());
            }
            let off = if is_powered(sys)? { "" } else { " Bluetooth is off now, and this turns it on." };
            Ok(Planned {
                says: vec![name.clone()],
                about: Some(format!(
                    "No device with that name is paired with this computer. The panel looks for it, and you choose it there.{off}"
                )),
                named: Some((format!("Open the Bluetooth panel to connect {name}"), "Opened the Bluetooth panel.".into())),
                ..runs(summon(BLUETOOTH_PANEL))
            })
        }
        "bt.scan" => {
            let long = seconds(given)?;
            if !has_bluetooth(sys) {
                return already("This computer has no Bluetooth.".into());
            }
            Ok(Planned {
                about: (!is_powered(sys)?).then(|| "Bluetooth is off now. This turns it on.".into()),
                ..runs(format!("omarchy bluetooth scan --timeout {long}"))
            })
        }
        id => Err(format!("`{id}` is nothing that is done to a network")),
    }
}

pub fn way_back(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Back, String> {
    let given = deed.with.first().map_or("", String::as_str);
    let panel = |name: &str| deed_back(PANEL, json!({ "panel": name }));
    Ok(match deed.card.id {
        "net.wifi_flip" => deed_back(RADIO, json!({ "on": radio(sys)? })),
        "bt.flip" | "bt.scan" => deed_back(POWER, json!({ "on": is_powered(sys)? })),
        "net.join" | "net.leave" | "net.leave_from" => network_back(&joined(sys)?),
        "net.find" => match in_range(sys).unwrap_or_default().iter().any(|one| one.is_open && folded(&one.name) == folded(given)) {
            true => network_back(&joined(sys)?),
            false => panel(WIFI_PANEL),
        },
        "net.wired_off" | "net.wired_on" => {
            let wired = device_of("ethernet", sys)?.ok_or("This computer has no socket for a network cable.")?;
            deed_back(WIRED, json!({ "on": wired.is_up() }))
        }
        "net.vpn_join" => deed_back(VPN, json!({ "uuid": given })),
        "net.vpn_on" => match vpns(sys)?.iter().find(|vpn| !vpn.active) {
            Some(vpn) => deed_back(VPN, json!({ "uuid": vpn.uuid })),
            None => Back::None,
        },
        "net.tailscale_on" | "net.tailscale_off" => deed_back(TAILSCALE, json!({ "on": tailscale(sys)? == "Running" })),
        "net.tailscale" => panel(TAILSCALE_PANEL),
        "net.portal" => Back::Nothing {
            says: "Nothing was changed. Close the sign-in window to go back.".into(),
        },
        "bt.connect" | "bt.disconnect" => devices_back(&[device(given, sys)?], is_powered(sys)?),
        "bt.disconnect_all" => {
            let all: Vec<Near> = known(sys)?.into_iter().filter(|one| one.connected).collect();
            devices_back(&all, is_powered(sys)?)
        }
        "bt.find" => panel(BLUETOOTH_PANEL),
        // A password or a pairing that is gone.
        _ => Back::None,
    })
}

pub fn run(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Done, String> {
    let given = deed.with.first().map_or("", String::as_str);
    match deed.card.id {
        "net.wifi_flip" => set_radio(!radio(sys)?, sys)?,
        "bt.flip" => set_power(!is_powered(sys)?, sys)?,
        "net.join" => {
            let (link, before) = (saved_wifi(given, sys)?, joined(sys)?);
            if let Err(why) = bring_up(&link, sys) {
                // The network before it was left for this one.
                if let Some(before) = before.filter(|_| !matches!(joined(sys), Ok(Some(_)))) {
                    bring_up(&before, sys).ok();
                }
                return Err(why);
            }
        }
        "net.find" => {
            let name = named(given)?;
            let open = in_range(sys)?.into_iter().find(|one| one.is_open && folded(&one.name) == folded(&name));
            let Some(open) = open else { return show(WIFI_PANEL, sys) };
            change(&["device", "wifi", "connect", &open.name], &format!("{} did not connect", open.name), sys)?;
            if !wait(SOON, || Ok(joined(sys)?.is_some_and(|now| folded(&now.name) == folded(&open.name))))? {
                return Err(format!("{} did not connect.", open.name));
            }
        }
        "net.leave" | "net.leave_from" => {
            let device = device_of("wifi", sys)?.ok_or("This computer has no Wi-Fi.")?;
            change(&["device", "disconnect", &device.name], "Wi-Fi did not disconnect", sys)?;
            if !wait(SOON, || Ok(joined(sys)?.is_none()))? {
                return Err("Wi-Fi is still connected.".into());
            }
        }
        "net.forget" | "net.forget_this" => {
            let link = if deed.card.id == "net.forget" {
                saved_wifi(given, sys)?
            } else {
                joined(sys)?.ok_or("This computer is on no Wi-Fi network.")?
            };
            change(&["connection", "delete", "uuid", &link.uuid], &format!("{} is still saved", link.name), sys)?;
            if saved(sys)?.iter().any(|one| one.uuid == link.uuid) {
                return Err(format!("{} is still saved.", link.name));
            }
        }
        "net.wired_off" => set_wired(false, sys)?,
        "net.wired_on" => set_wired(true, sys)?,
        "net.vpn_on" | "net.vpn_join" => {
            let all = vpns(sys)?;
            let one = match (deed.card.id, &all[..]) {
                ("net.vpn_join", _) => all.iter().find(|vpn| vpn.uuid == given),
                (_, [only]) => Some(only),
                _ => None,
            };
            bring_up(one.ok_or("That VPN is not set up any more.")?, sys)?;
        }
        "net.tailscale_on" => set_tailscale(true, sys)?,
        "net.tailscale_off" => set_tailscale(false, sys)?,
        "net.tailscale" => return show(TAILSCALE_PANEL, sys),
        // It stays until somebody has signed in.
        "net.portal" => {
            let started = sys.launch("omarchy", &words(&["network", "captive-portal"]));
            started.map_err(|why| format!("could not start omarchy: {why}"))?;
        }
        "bt.connect" => set_device(&device(given, sys)?, true, sys)?,
        "bt.disconnect" => set_device(&device(given, sys)?, false, sys)?,
        "bt.disconnect_all" => {
            for one in known(sys)?.iter().filter(|one| one.connected) {
                set_device(one, false, sys)?;
            }
        }
        "bt.forget" => {
            let one = device(given, sys)?;
            control("forget", &one, sys)?;
            if !wait(SOON, || Ok(known(sys)?.iter().all(|other| other.address != one.address)))? {
                return Err(format!("{} is still paired.", one.name));
            }
        }
        "bt.find" => {
            if !is_powered(sys)? {
                set_power(true, sys)?;
            }
            return show(BLUETOOTH_PANEL, sys);
        }
        "bt.scan" => return scan(seconds(given)?, sys),
        id => return Err(format!("`{id}` is nothing that is done to a network")),
    }
    Ok(Done::default())
}

const RADIO: &str = "radio";
const POWER: &str = "power";
const NETWORK: &str = "network";
const WIRED: &str = "wired";
const VPN: &str = "vpn";
const TAILSCALE: &str = "tailscale";
const DEVICES: &str = "devices";
const PANEL: &str = "panel";

/// What `back` can take back.
pub fn knows(what: &str) -> bool {
    matches!(what, RADIO | POWER | NETWORK | WIRED | VPN | TAILSCALE | DEVICES | PANEL)
}

pub fn back(what: &str, _on: Option<&WindowId>, was: &Value, sys: &dyn System, _paths: &Paths) -> Result<(), String> {
    let was_on = || was["on"].as_bool().ok_or("How that was before is not known.");
    match what {
        RADIO => set_radio(was_on()?, sys),
        POWER => set_power(was_on()?, sys),
        WIRED => set_wired(was_on()?, sys),
        TAILSCALE => set_tailscale(was_on()?, sys),
        NETWORK => {
            let now = joined(sys)?;
            let Some(uuid) = was["uuid"].as_str() else {
                // It was on none.
                let Some(now) = now else { return Ok(()) };
                let device = device_of("wifi", sys)?.ok_or("This computer has no Wi-Fi.")?;
                return change(&["device", "disconnect", &device.name], &format!("{} did not disconnect", now.name), sys);
            };
            if now.is_some_and(|now| now.uuid == uuid) {
                return Ok(());
            }
            bring_up(&saved_wifi(uuid, sys)?, sys)
        }
        VPN => {
            let uuid = was["uuid"].as_str().unwrap_or_default();
            match vpns(sys)?.iter().find(|vpn| vpn.uuid == uuid && vpn.active) {
                None => Ok(()),
                Some(vpn) => change(&["connection", "down", "uuid", &vpn.uuid], &format!("{} did not disconnect", vpn.name), sys),
            }
        }
        DEVICES => {
            let all = known(sys)?;
            for one in was["devices"].as_array().into_iter().flatten() {
                let (address, connected) = (one["address"].as_str().unwrap_or_default(), one["connected"].as_bool().unwrap_or_default());
                let now = all.iter().find(|now| now.address == address).ok_or("That device is not paired any more.")?;
                set_device(now, connected, sys)?;
            }
            if was["power"] == json!(false) {
                set_power(false, sys)?;
            }
            Ok(())
        }
        PANEL => {
            let panel = [WIFI_PANEL, BLUETOOTH_PANEL, TAILSCALE_PANEL].into_iter().find(|panel| was["panel"] == *panel);
            let panel = panel.ok_or("Which panel that was is not known.")?;
            omarchy(&["shell", "shell", "hide", panel], "The panel did not close", sys)
        }
        _ => Err("that is not something that can be taken back".into()),
    }
}

pub fn tell(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Told, String> {
    let text = match deed.card.id {
        "ask.saved_wifi" => {
            let mut all: Vec<Link> = saved(sys)?.into_iter().filter(|link| link.kind == WIFI).collect();
            all.sort_by_key(|link| (!link.active, std::cmp::Reverse(link.last)));
            let now = all
                .first()
                .filter(|link| link.active)
                .map_or(String::new(), |link| format!(" You are on {} now.", link.name));
            match some(all.into_iter().map(|link| link.name).collect()) {
                None => "No Wi-Fi network is saved on this computer.".into(),
                Some(names) => format!("Saved Wi-Fi networks: {names}.{now}"),
            }
        }
        "ask.near_wifi" => near_wifi(sys)?,
        "ask.cable" => cable(sys)?,
        "ask.vpns" => {
            let (up, down): (Vec<Link>, Vec<Link>) = vpns(sys)?.into_iter().partition(|vpn| vpn.active);
            let names = |all: Vec<Link>| some(all.into_iter().map(|vpn| vpn.name).collect());
            match (names(up), names(down)) {
                (None, None) => "No VPN is set up in the network settings.".into(),
                (Some(up), None) => format!("VPNs that are set up: {up}. It is connected."),
                (None, Some(down)) => format!("VPNs that are set up: {down}. None is connected."),
                (Some(up), Some(down)) => format!("Connected: {up}. Set up and not connected: {down}."),
            }
        }
        "ask.tailscale" => match tailscale(sys)?.as_str() {
            "missing" => "Tailscale is not installed.".into(),
            "Running" => "Tailscale is connected.".into(),
            "NeedsLogin" | "NeedsMachineAuth" => "Tailscale is installed and not signed in.".into(),
            _ => "Tailscale is not connected.".into(),
        },
        "ask.router" => {
            let said = ask("ip", &["-j", "route", "show", "default"], sys).and_then(|said| serde_json::from_str::<Value>(&said).ok());
            match said.as_ref().and_then(|said| said[0]["gateway"].as_str()) {
                Some(router) => format!("The router is {}.", clean(router)),
                None => "There is no router, because this computer is on no network.".into(),
            }
        }
        "ask.mac" => mac(sys)?,
        "ask.paired" => paired(sys)?,
        id => return Err(format!("`{id}` is no question about a network")),
    };
    Ok(Told { text, secret: false })
}

/// The names in one line, at most `MOST` of them. `None` for none.
fn some(names: Vec<String>) -> Option<String> {
    match names.len() {
        0 => None,
        many if many > MOST => Some(format!("{} and {} more", names[..MOST].join(", "), many - MOST)),
        _ => Some(listed(&names)),
    }
}

fn near_wifi(sys: &dyn System) -> Result<String, String> {
    if !radio(sys)? {
        return Ok("Wi-Fi is off, so this computer sees no networks. Type \"wifi on\" first.".into());
    }
    let all = in_range(sys)?;
    let said = |one: &Seen| {
        let open = if one.is_open { " and no password" } else { "" };
        format!("{} at {}%{open}", one.name, one.signal)
    };
    Ok(match some(all.iter().map(said).collect()) {
        None => "No Wi-Fi network is in range.".into(),
        Some(names) => {
            let best = all
                .first()
                .filter(|one| all.len() > 1 && !one.now)
                .map_or(String::new(), |one| format!(" {} is the strongest.", one.name));
            format!("Wi-Fi networks in range: {names}.{best}")
        }
    })
}

fn cable(sys: &dyn System) -> Result<String, String> {
    let Some(wired) = device_of("ethernet", sys)? else {
        return Ok("This computer has no socket for a network cable.".into());
    };
    if wired.state == "unavailable" {
        return Ok("No network cable is plugged in.".into());
    }
    if !wired.is_up() {
        return Ok("A network cable is plugged in, and the wired connection is off.".into());
    }
    let speed = ask("cat", &[&format!("/sys/class/net/{}/speed", wired.name)], sys);
    let speed = speed.and_then(|speed| speed.trim().parse::<i64>().ok()).filter(|speed| *speed > 0);
    Ok(match speed {
        Some(speed) => format!("The network cable is connected, at {speed} Mbit/s."),
        None => "The network cable is connected.".into(),
    })
}

fn mac(sys: &dyn System) -> Result<String, String> {
    let said = nmcli(&["-t", "-e", "no", "-f", "GENERAL.TYPE,GENERAL.HWADDR", "device", "show"], sys)?;
    let mut kind = "";
    let mut all = Vec::new();
    for line in said.lines() {
        match line.split_once(':') {
            Some(("GENERAL.TYPE", now)) => kind = now,
            Some(("GENERAL.HWADDR", address)) if kind == "wifi" && is_address(address) => all.push(format!("Wi-Fi has the hardware address {address}")),
            Some(("GENERAL.HWADDR", address)) if kind == "ethernet" && is_address(address) => all.push(format!("the cable has {address}")),
            _ => {}
        }
    }
    Ok(match &all[..] {
        [] => "This computer has no network card that says its address.".into(),
        [one] if one.starts_with("the cable has ") => one.replace("the cable has ", "The cable has the hardware address ") + ".",
        all => format!("{}.", listed(all)),
    })
}

fn paired(sys: &dyn System) -> Result<String, String> {
    if !has_bluetooth(sys) {
        return Ok("This computer has no Bluetooth.".into());
    }
    let (up, down): (Vec<Near>, Vec<Near>) = known(sys)?.into_iter().partition(|one| one.connected);
    let names = |all: Vec<Near>| some(all.into_iter().map(|one| one.name).collect());
    let off = if is_powered(sys)? { "" } else { " Bluetooth is off now." };
    Ok(match (names(up), names(down)) {
        (None, None) => format!("No Bluetooth device is paired with this computer.{off}"),
        (Some(up), None) => format!("Paired over Bluetooth: {up}, connected now."),
        (None, Some(down)) => format!("Paired over Bluetooth: {down}. None is connected.{off}"),
        (Some(up), Some(down)) => format!("Paired over Bluetooth and connected: {up}. Paired and not connected: {down}."),
    })
}

fn deed_back(what: &str, was: Value) -> Back {
    Back::Deed {
        owner: Owner::Net.name().into(),
        what: what.into(),
        on: None,
        was,
    }
}

/// The network that was joined before, or none.
fn network_back(now: &Option<Link>) -> Back {
    deed_back(NETWORK, now.as_ref().map_or(json!({}), |now| json!({ "uuid": now.uuid })))
}

fn devices_back(all: &[Near], power: bool) -> Back {
    let all: Vec<Value> = all.iter().map(|one| json!({ "address": one.address, "connected": one.connected })).collect();
    deed_back(DEVICES, json!({ "devices": all, "power": power }))
}

// What the programs say.

fn ask(program: &str, args: &[&str], sys: &dyn System) -> Option<String> {
    sys.ask(program, &words(args)).ok().filter(|out| out.ok).map(|out| out.stdout)
}

/// The network manager's answer, in English.
fn nmcli(args: &[&str], sys: &dyn System) -> Result<String, String> {
    ask("env", &[&["LC_ALL=C", "nmcli"], args].concat(), sys).ok_or_else(|| "The network manager did not answer.".into())
}

/// Runs something to its end. The first line of its error tells why it failed.
fn to_end(program: &str, args: &[&str], what: &str, sys: &dyn System) -> Result<(), String> {
    match sys.run(program, &words(args)) {
        Ok(out) if out.ok => Ok(()),
        Ok(out) => match clean(out.stderr.lines().next().unwrap_or_default()) {
            why if why.is_empty() => Err(format!("{what}.")),
            why => Err(format!("{what}: {why}")),
        },
        Err(why) => Err(format!("{what}: {why}")),
    }
}

fn change(args: &[&str], what: &str, sys: &dyn System) -> Result<(), String> {
    to_end("env", &[&["LC_ALL=C", "nmcli", "-w", "30"], args].concat(), what, sys)
}

fn omarchy(args: &[&str], what: &str, sys: &dyn System) -> Result<(), String> {
    to_end("omarchy", args, what, sys)
}

/// The columns of a line, where a colon in a name is written as `\:`.
fn columns(line: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => all.last_mut().unwrap().extend(letters.next()),
            ':' => all.push(String::new()),
            _ => all.last_mut().unwrap().push(letter),
        }
    }
    all
}

const WIFI: &str = "802-11-wireless";

/// A connection the network manager knows.
#[derive(Debug, Clone, PartialEq)]
struct Link {
    uuid: String,
    kind: String,
    active: bool,
    /// When it was used last, in seconds.
    last: u64,
    name: String,
}

fn saved(sys: &dyn System) -> Result<Vec<Link>, String> {
    let said = nmcli(&["-t", "-f", "UUID,TYPE,ACTIVE,TIMESTAMP,NAME", "connection", "show"], sys)?;
    let link = |line: &str| match &columns(line)[..] {
        [uuid, kind, active, last, name] if is_uuid(uuid) => Some(Link {
            uuid: uuid.clone(),
            kind: kind.clone(),
            active: active == "yes",
            last: last.parse().unwrap_or(0),
            name: clean(name),
        }),
        _ => None,
    };
    Ok(said.lines().filter_map(link).collect())
}

fn is_uuid(text: &str) -> bool {
    text.len() == 36 && !text.starts_with('-') && text.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
}

fn saved_wifi(uuid: &str, sys: &dyn System) -> Result<Link, String> {
    let found = saved(sys)?.into_iter().find(|link| link.uuid == uuid && link.kind == WIFI);
    found.ok_or_else(|| "That Wi-Fi network is not saved any more.".into())
}

/// The Wi-Fi network this computer is on.
fn joined(sys: &dyn System) -> Result<Option<Link>, String> {
    Ok(saved(sys)?.into_iter().find(|link| link.active && link.kind == WIFI))
}

fn vpns(sys: &dyn System) -> Result<Vec<Link>, String> {
    Ok(saved(sys)?.into_iter().filter(|link| ["vpn", "wireguard"].contains(&link.kind.as_str())).collect())
}

fn up(link: &Link) -> String {
    format!("nmcli connection up uuid {}", link.uuid)
}

fn bring_up(link: &Link, sys: &dyn System) -> Result<(), String> {
    if let Err(why) = change(&["connection", "up", "uuid", &link.uuid], &format!("{} did not connect", link.name), sys) {
        let wants = ["Secrets were required", "password"].iter().any(|word| why.contains(word));
        return Err(match wants {
            true => format!("{} did not take the password that is saved. Open the Wi-Fi panel and choose it there.", link.name),
            false => why,
        });
    }
    match wait(SOON, || Ok(saved(sys)?.iter().any(|one| one.uuid == link.uuid && one.active)))? {
        true => Ok(()),
        false => Err(format!("{} did not connect.", link.name)),
    }
}

/// A network card.
#[derive(Debug)]
struct Plug {
    name: String,
    kind: String,
    state: String,
}

impl Plug {
    fn is_up(&self) -> bool {
        self.state.starts_with("connected") || self.state.starts_with("connecting")
    }
}

fn devices(sys: &dyn System) -> Result<Vec<Plug>, String> {
    let said = nmcli(&["-t", "-f", "DEVICE,TYPE,STATE", "device"], sys)?;
    let plug = |line: &str| match &columns(line)[..] {
        [name, kind, state] if is_plug(name) => Some(Plug {
            name: name.clone(),
            kind: kind.clone(),
            state: state.clone(),
        }),
        _ => None,
    };
    Ok(said.lines().filter_map(plug).collect())
}

/// It goes into a command and into a path.
fn is_plug(name: &str) -> bool {
    !name.is_empty() && !name.starts_with(['-', '.']) && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

/// The one of this kind, and of several the one in use.
fn device_of(kind: &str, sys: &dyn System) -> Result<Option<Plug>, String> {
    let mut all: Vec<Plug> = devices(sys)?.into_iter().filter(|plug| plug.kind == kind && plug.state != "unmanaged").collect();
    all.sort_by_key(|plug| (!plug.is_up(), plug.state == "unavailable"));
    Ok(all.into_iter().next())
}

fn set_wired(on: bool, sys: &dyn System) -> Result<(), String> {
    let wired = device_of("ethernet", sys)?.ok_or("This computer has no socket for a network cable.")?;
    if wired.is_up() == on {
        return Ok(());
    }
    let (way, what) = if on {
        ("connect", "The cable did not connect")
    } else {
        ("disconnect", "The cable did not disconnect")
    };
    change(&["device", way, &wired.name], what, sys)?;
    let is_so = || Ok(devices(sys)?.iter().any(|plug| plug.name == wired.name && plug.is_up() == on));
    wait(SOON, is_so)?.then_some(()).ok_or_else(|| format!("{what}."))
}

/// A Wi-Fi network in range.
#[derive(Debug, Clone, PartialEq)]
struct Seen {
    name: String,
    signal: u32,
    is_open: bool,
    now: bool,
}

/// The networks that were in range when somebody looked last, the strongest
/// first and each once. It looks for none itself, which would take seconds.
fn in_range(sys: &dyn System) -> Result<Vec<Seen>, String> {
    let said = nmcli(&["-t", "-f", "IN-USE,SIGNAL,SECURITY,SSID", "device", "wifi", "list", "--rescan", "no"], sys)?;
    let seen = |line: &str| match &columns(line)[..] {
        [now, signal, guard, name] if !name.trim().is_empty() => Some(Seen {
            name: clean(name),
            signal: signal.parse().unwrap_or(0),
            is_open: ["", "--"].contains(&guard.trim()),
            now: now.trim() == "*",
        }),
        _ => None,
    };
    let mut all: Vec<Seen> = said.lines().filter_map(seen).collect();
    all.sort_by_key(|one| std::cmp::Reverse(one.signal));
    let mut each: Vec<Seen> = Vec::new();
    for one in all {
        match each.iter_mut().find(|other| other.name == one.name) {
            Some(other) => other.now |= one.now,
            None => each.push(one),
        }
    }
    Ok(each)
}

fn radio(sys: &dyn System) -> Result<bool, String> {
    match nmcli(&["radio", "wifi"], sys)?.trim() {
        "enabled" => Ok(true),
        "disabled" => Ok(false),
        _ => Err("The network manager did not say whether Wi-Fi is on.".into()),
    }
}

fn set_radio(on: bool, sys: &dyn System) -> Result<(), String> {
    if radio(sys)? == on {
        return Ok(());
    }
    let to = if on { "on" } else { "off" };
    change(&["radio", "wifi", to], &format!("Wi-Fi did not go {to}"), sys)?;
    wait(SOON, || Ok(radio(sys)? == on))?.then_some(()).ok_or_else(|| format!("Wi-Fi did not go {to}."))
}

/// `missing`, or what Tailscale calls its state: `Running`, `Stopped`, `NeedsLogin`.
fn tailscale(sys: &dyn System) -> Result<String, String> {
    match sys.ask("tailscale", &words(&["status", "--json", "--peers=false"])) {
        Err(why) if why.kind() == ErrorKind::NotFound => Ok("missing".into()),
        Err(_) => Err("Tailscale did not say whether it is connected.".into()),
        Ok(out) => {
            let said: Value = serde_json::from_str(&out.stdout).unwrap_or_default();
            said["BackendState"]
                .as_str()
                .map(String::from)
                .ok_or_else(|| "Tailscale did not say whether it is connected.".into())
        }
    }
}

fn set_tailscale(on: bool, sys: &dyn System) -> Result<(), String> {
    if (tailscale(sys)? == "Running") == on {
        return Ok(());
    }
    // With an option behind it, `up` wants every other one that is set as well.
    let (way, what) = if on {
        ("up", "Tailscale did not connect")
    } else {
        ("down", "Tailscale did not disconnect")
    };
    to_end("tailscale", &[way], what, sys)?;
    wait(SOON, || Ok((tailscale(sys)? == "Running") == on))?.then_some(()).ok_or_else(|| format!("{what}."))
}

fn summon(panel: &str) -> String {
    format!("omarchy shell shell summon {panel}")
}

fn show(panel: &str, sys: &dyn System) -> Result<Done, String> {
    omarchy(&["shell", "shell", "summon", panel], "The panel did not open", sys)?;
    Ok(Done::default())
}

/// A device that is known over Bluetooth.
#[derive(Debug, Clone, PartialEq)]
struct Near {
    address: String,
    name: String,
    /// What BlueZ takes it for, such as `audio-headset`.
    icon: String,
    connected: bool,
    paired: bool,
}

fn is_address(text: &str) -> bool {
    text.len() == 17 && text.bytes().enumerate().all(|(at, byte)| if at % 3 == 2 { byte == b':' } else { byte.is_ascii_hexdigit() })
}

/// Whether there is an adapter. One that is switched off may be gone from BlueZ,
/// and one in a virtual machine may be there only.
fn has_bluetooth(sys: &dyn System) -> bool {
    sys.has_bluetooth() || objects(sys).is_ok_and(|all| all.iter().any(|object| object["org.bluez.Adapter1"].is_object()))
}

/// Everything BlueZ knows, in one answer.
fn objects(sys: &dyn System) -> Result<Vec<Value>, String> {
    let call = [
        "--system",
        "--json=short",
        "--timeout=2",
        "call",
        "org.bluez",
        "/",
        "org.freedesktop.DBus.ObjectManager",
        "GetManagedObjects",
    ];
    let said = ask("busctl", &call, sys).ok_or("Bluetooth did not say which devices it knows.")?;
    let said: Value = serde_json::from_str(&said).map_err(|_| "Bluetooth did not say which devices it knows.")?;
    Ok(said["data"][0].as_object().into_iter().flat_map(|all| all.values()).cloned().collect())
}

fn bluez(sys: &dyn System) -> Result<Vec<Near>, String> {
    let one = |object: &Value| {
        let about = &object["org.bluez.Device1"];
        let text = |name: &str| about[name]["data"].as_str().unwrap_or_default();
        let is = |name: &str| about[name]["data"].as_bool().unwrap_or_default();
        let address = text("Address").to_uppercase();
        let name = [text("Alias"), text("Name"), text("Address")].into_iter().map(clean).find(|name| !name.is_empty())?;
        is_address(&address).then(|| Near {
            address,
            name,
            icon: text("Icon").into(),
            connected: is("Connected"),
            paired: is("Paired") || is("Trusted") || is("Connected"),
        })
    };
    Ok(objects(sys)?.iter().filter_map(one).collect())
}

/// The ones that were paired with this computer, those in use first.
fn known(sys: &dyn System) -> Result<Vec<Near>, String> {
    let mut all: Vec<Near> = bluez(sys)?.into_iter().filter(|one| one.paired).collect();
    all.sort_by_key(|one| (!one.connected, one.name.to_lowercase()));
    Ok(all)
}

fn device(address: &str, sys: &dyn System) -> Result<Near, String> {
    let found = known(sys)?.into_iter().find(|one| one.address == address);
    found.ok_or_else(|| "That device is not paired with this computer.".into())
}

fn is_powered(sys: &dyn System) -> Result<bool, String> {
    flag(sys, &["bluetooth", "power", "is-on"]).ok_or_else(|| "Omarchy did not say whether Bluetooth is on.".into())
}

fn set_power(on: bool, sys: &dyn System) -> Result<(), String> {
    if is_powered(sys)? == on {
        return Ok(());
    }
    let to = if on { "on" } else { "off" };
    omarchy(&["bluetooth", "power", to], &format!("Bluetooth did not go {to}"), sys)?;
    wait(SOON, || Ok(is_powered(sys)? == on))?
        .then_some(())
        .ok_or_else(|| format!("Bluetooth did not go {to}."))
}

/// Omarchy's own command for one device. The one of 4.5 has another name, and ends
/// well also when nothing came of it.
fn control(way: &str, one: &Near, sys: &dyn System) -> Result<(), String> {
    let what = format!("{} did not {way}", one.name);
    match sys.run("omarchy-bluetooth", &words(&[way, "--", &one.address])) {
        Err(why) if why.kind() == ErrorKind::NotFound => to_end("omarchy-bluetooth-device", &[way, &one.address], &what, sys),
        Ok(out) if out.ok => Ok(()),
        Ok(out) => Err(match clean(out.stderr.lines().next().unwrap_or_default()) {
            why if why.is_empty() => format!("{what}. Is it on and near?"),
            why => format!("{what}: {why}"),
        }),
        Err(why) => Err(format!("{what}: {why}")),
    }
}

fn set_device(one: &Near, on: bool, sys: &dyn System) -> Result<(), String> {
    let is_so = || Ok(known(sys)?.iter().any(|now| now.address == one.address && now.connected) == on);
    if is_so()? {
        return Ok(());
    }
    if on {
        set_power(true, sys)?;
    }
    control(if on { "connect" } else { "disconnect" }, one, sys)?;
    let what = if on { "did not connect. Is it on and near?" } else { "is still connected." };
    wait(DEVICE_SOON, is_so)?.then_some(()).ok_or_else(|| format!("{} {what}", one.name))
}

fn seconds(given: &str) -> Result<u32, String> {
    given
        .parse()
        .ok()
        .filter(|long| (1..=60).contains(long))
        .ok_or_else(|| "Bluetooth looks for 1 to 60 seconds.".into())
}

/// Looks for devices and names the new ones.
fn scan(long: u32, sys: &dyn System) -> Result<Done, String> {
    set_power(true, sys)?;
    to_end("bluetoothctl", &["--timeout", &long.to_string(), "scan", "on"], "Bluetooth did not look for devices", sys)?;
    // One without a name is a beacon or something that hides.
    let has_name = |one: &Near| !is_address(&one.name.replace('-', ":"));
    let names: Vec<String> = bluez(sys)?.into_iter().filter(|one| !one.paired && has_name(one)).map(|one| one.name).collect();
    let note = match some(names) {
        Some(names) => format!("Found: {names}."),
        None => "Found no new device that says its name.".into(),
    };
    Ok(Done {
        note: Some(note),
        ..Done::default()
    })
}

// What the user calls them.

/// A name as it is compared: small letters, and a space for what stands between words.
fn folded(name: &str) -> String {
    let plain: String = name
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '\'' | '\u{2019}'))
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Words that are around a name and no part of it.
const AROUND: &[&str] = &["the", "my", "our", "a", "an", "saved", "called", "named", "over", "via", "by", "using"];
/// Words for any network. One of these alone names none.
const ANY: &[&str] = &[
    "wifi",
    "wi",
    "fi",
    "wireless",
    "network",
    "networks",
    "internet",
    "hotspot",
    "net",
    "connection",
    "router",
    "vpn",
    "vpns",
    "ethernet",
    "cable",
    "lan",
    "other",
    "another",
    "same",
    "last",
    "new",
    "different",
    "this",
    "that",
    "it",
    "one",
    "all",
    "here",
    "web",
    "online",
    "bluetooth",
    "device",
    "devices",
];

/// The words that say which one, without those around them.
fn asked(words: &[&str]) -> Vec<String> {
    let all = folded(&words.join(" "));
    let all = all.split(' ').filter(|word| !word.is_empty()).map(String::from);
    all.skip_while(|word| AROUND.contains(&word.as_str())).collect()
}

/// The one of these names that was said. All of it counts before a part, and a
/// part has to be whole words.
fn which(asked: &[String], names: &[(String, String)]) -> Took {
    let text = asked.join(" ");
    let value = |(id, name): &(String, String)| Filled {
        id: id.clone(),
        says: name.clone(),
    };
    let same = |name: &str| folded(name) == text || folded(name).replace(' ', "") == text.replace(' ', "");
    let has = |name: &str| {
        let name = folded(name);
        asked.iter().all(|word| name.split(' ').any(|own| own == word))
    };
    let mut fit: Vec<&(String, String)> = names.iter().filter(|(_, name)| same(name)).collect();
    if fit.is_empty() {
        fit = names.iter().filter(|(_, name)| has(name)).collect();
    }
    match fit[..] {
        [] => Took::No,
        [one] => Took::Yes(value(one)),
        _ => Took::Which(fit.into_iter().map(value).collect()),
    }
}

fn is_any(asked: &[String]) -> bool {
    asked.iter().all(|word| ANY.contains(&word.as_str()))
}

/// A Wi-Fi network that is saved here. The id is the one of the connection.
pub fn network(words: &[&str], sys: &dyn System) -> Took {
    let asked = asked(words);
    if is_any(&asked) {
        return Took::No;
    }
    let all = saved(sys).unwrap_or_default().into_iter().filter(|link| link.kind == WIFI);
    which(&asked, &all.map(|link| (link.uuid, link.name)).collect::<Vec<_>>())
}

/// A VPN that is set up here.
pub fn vpn(words: &[&str], sys: &dyn System) -> Took {
    let asked = asked(words);
    if is_any(&asked) {
        return Took::No;
    }
    let all = vpns(sys).unwrap_or_default().into_iter();
    which(&asked, &all.map(|link| (link.uuid, link.name)).collect::<Vec<_>>())
}

/// What people call a device, the start of its `icon` in BlueZ and what such a
/// device has in its name.
const KINDS: &[(&[&str], &[&str], &[&str])] = &[
    (
        &["headphones", "headphone", "headset", "earphones", "earbuds", "buds", "earpods", "cans"],
        &["audio-head"],
        &["headphone", "headset", "buds", "airpods"],
    ),
    (&["airpods", "airpod"], &[], &["airpods"]),
    (
        &["speaker", "speakers", "soundbar", "boombox"],
        &["audio-card", "audio-speakers", "multimedia-player"],
        &["speaker", "soundbar", "boom"],
    ),
    (&["mouse"], &["input-mouse"], &["mouse"]),
    (&["trackpad", "touchpad"], &["input-tablet", "input-touchpad"], &["trackpad"]),
    (&["keyboard"], &["input-keyboard"], &["keyboard"]),
    (&["controller", "gamepad", "joystick"], &["input-gaming"], &["controller"]),
    (&["phone", "iphone", "android", "smartphone"], &["phone"], &["phone"]),
    (&["tablet", "ipad"], &[], &["tablet", "ipad"]),
    (&["watch", "smartwatch"], &[], &["watch"]),
    (&["printer"], &["printer"], &["printer"]),
];

/// Words that only say that it is a device.
const DEVICE: &[&str] = &["bluetooth", "wireless", "device", "old", "pair"];

/// A device that is paired with this computer, by its name or by what it is. Of two
/// the one counts that is connected, or that is not, as `connected` says.
pub fn paired_device(words: &[&str], connected: bool, sys: &dyn System) -> Took {
    let asked: Vec<String> = asked(words).into_iter().filter(|word| !DEVICE.contains(&word.as_str())).collect();
    if asked.is_empty() || is_any(&asked) {
        return Took::No;
    }
    let all = known(sys).unwrap_or_default();
    let is = |one: &Near, word: &String| {
        let kind = KINDS.iter().find(|(names, ..)| names.contains(&word.as_str()));
        let name = folded(&one.name);
        name.split(' ').any(|own| own == word)
            || kind.is_some_and(|(_, icons, parts)| icons.iter().any(|icon| one.icon.starts_with(icon)) || parts.iter().any(|part| name.contains(part)))
    };
    let pair = |one: &Near| (one.address.clone(), one.name.clone());
    if let Took::Yes(one) = which(&asked, &all.iter().map(pair).collect::<Vec<_>>()) {
        return Took::Yes(one);
    }
    let mut fit: Vec<&Near> = all.iter().filter(|one| asked.iter().all(|word| is(one, word))).collect();
    if fit.iter().any(|one| one.connected == connected) {
        fit.retain(|one| one.connected == connected);
    }
    let value = |one: &Near| Filled {
        id: one.address.clone(),
        says: one.name.clone(),
    };
    match fit[..] {
        [] => Took::No,
        [one] => Took::Yes(value(one)),
        _ => Took::Which(fit.into_iter().map(value).collect()),
    }
}

/// Words that no name of a network or a device has in front or behind, so that what
/// stands there is no name.
const NO_NAME: &[&str] = &[
    "and",
    "or",
    "to",
    "on",
    "off",
    "from",
    "with",
    "for",
    "in",
    "at",
    "as",
    "if",
    "when",
    "while",
    "then",
    "but",
    "so",
    "not",
    "again",
    "now",
    "please",
    "is",
    "are",
    "was",
    "it",
    "them",
    "me",
    "you",
    "please",
    "automatically",
    "anymore",
    "until",
    "without",
    "because",
    "instead",
    "back",
];

/// The name of something that is not known here, as it was typed.
pub fn unknown(words: &[&str]) -> Took {
    let text = words.join(" ");
    let text = text.trim_matches(['"', '\'', '.', '?', '!', ',']).trim();
    let asked = asked(words);
    let wrong = |word: &String| NO_NAME.contains(&word.as_str());
    let is_kind = |word: &String| DEVICE.contains(&word.as_str()) || KINDS.iter().any(|(names, ..)| names.contains(&word.as_str()));
    let starts = words.first().is_some_and(|word| AROUND.contains(&word.to_lowercase().as_str()));
    let is_none = asked.is_empty() || is_any(&asked) || asked.iter().all(|word| is_kind(word) || ANY.contains(&word.as_str()));
    if is_none || starts || words.len() > 5 || asked.iter().any(wrong) || named(text).is_err() {
        return Took::No;
    }
    Took::Yes(Filled {
        id: text.into(),
        says: text.into(),
    })
}

/// A name that may be shown and looked for. It may come from a saved plan.
fn named(text: &str) -> Result<String, String> {
    let name = clean(text);
    let is_name = !name.is_empty() && name == text && name.len() <= 64 && !name.starts_with('-');
    is_name.then_some(name).ok_or_else(|| "That is no name of a network or a device.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;
    use crate::cards::{Enter, Read};
    use crate::reader::read;
    use crate::system::fake::temp_paths;
    use crate::system::Output;
    use std::cell::{Cell, RefCell};

    const HOME: &str = "3edb60d9-0193-4742-9c7a-11fe4d425883";
    const OFFICE: &str = "0b0a6f6e-1111-4222-8333-444455556666";
    const WORK: &str = "aa0b6f6e-1111-4222-8333-444455556666";
    const LUNA: &str = "bb0b6f6e-1111-4222-8333-444455556666";
    const SONY: &str = "00:11:22:33:44:55";
    const MOUSE: &str = "00:11:22:33:44:56";
    const BUDS: &str = "00:11:22:33:44:57";

    /// A computer that does what it is told, unless it is `stuck`.
    struct Desk {
        /// The id, the kind, the name and whether it is up.
        links: RefCell<Vec<(&'static str, &'static str, &'static str, bool)>>,
        /// The address, the name, the icon, paired and connected.
        near: RefCell<Vec<(&'static str, &'static str, &'static str, bool, bool)>>,
        radio: Cell<bool>,
        bluetooth: Cell<bool>,
        cable: Cell<&'static str>,
        tailscale: Cell<&'static str>,
        /// A command with this in it says `ok` and does nothing.
        stuck: &'static str,
        /// Omarchy 4.5 has another command for a device.
        old: bool,
        calls: RefCell<Vec<String>>,
    }

    fn desk() -> Desk {
        Desk {
            links: RefCell::new(vec![
                (HOME, WIFI, "Home", true),
                (OFFICE, WIFI, "Office\\: 5", false),
                (LUNA, WIFI, "Cafe Luna", false),
                (WORK, "wireguard", "work", false),
            ]),
            near: RefCell::new(vec![
                (SONY, "Sony WH-1000XM4", "audio-headset", true, true),
                (MOUSE, "MX Master 3S", "input-mouse", true, false),
                (BUDS, "Galaxy Buds2", "audio-headphones", true, false),
                ("00:11:22:33:44:58", "Living Room TV", "audio-card", false, false),
            ]),
            radio: Cell::new(true),
            bluetooth: Cell::new(true),
            cable: Cell::new("disconnected"),
            tailscale: Cell::new("Stopped"),
            stuck: "nothing",
            old: false,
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
                Ok(Output {
                    stderr: stderr.into(),
                    ..Output::default()
                })
            };
            if line.contains(self.stuck) {
                return ok(String::new());
            }
            let set = |id: &str, up: bool| {
                let mut links = self.links.borrow_mut();
                let Some(at) = links.iter().position(|link| link.0 == id) else { return false };
                // One Wi-Fi network at a time.
                if up && links[at].1 == WIFI {
                    links.iter_mut().filter(|link| link.1 == WIFI).for_each(|link| link.3 = false);
                }
                links[at].3 = up;
                true
            };
            let device = |way: &str, address: &str| {
                let mut near = self.near.borrow_mut();
                match way {
                    "forget" => near.retain(|one| one.0 != address),
                    _ => near.iter_mut().filter(|one| one.0 == address).for_each(|one| one.4 = way == "connect"),
                }
            };
            match (program, &args[..]) {
                ("env", ["LC_ALL=C", "nmcli", "-w", "30", rest @ ..]) => match rest {
                    ["radio", "wifi", to] => self.radio.set(*to == "on"),
                    ["connection", "up", "uuid", LUNA] => return fails("Error: Connection activation failed: Secrets were required, but not provided.\n"),
                    ["connection", way @ ("up" | "down"), "uuid", id] if set(id, *way == "up") => {}
                    ["connection", "delete", "uuid", id] => self.links.borrow_mut().retain(|link| link.0 != *id),
                    ["device", "disconnect", "wlan0"] => self.links.borrow_mut().iter_mut().filter(|link| link.1 == WIFI).for_each(|link| link.3 = false),
                    ["device", way, "enp3s0"] => self.cable.set(if *way == "connect" { "connected" } else { "disconnected" }),
                    ["device", "wifi", "connect", "City Free"] => {
                        set(HOME, false);
                        self.links.borrow_mut().push(("cc0b6f6e-1111-4222-8333-444455556666", WIFI, "City Free", true));
                    }
                    other => panic!("{other:?}"),
                },
                ("env", ["LC_ALL=C", "nmcli", rest @ ..]) => {
                    return ok(match rest {
                        ["radio", "wifi"] => if self.radio.get() { "enabled\n" } else { "disabled\n" }.into(),
                        ["-t", "-f", "UUID,TYPE,ACTIVE,TIMESTAMP,NAME", "connection", "show"] => {
                            let yes = |up: bool| if up { "yes" } else { "no" };
                            let links = self.links.borrow();
                            links.iter().map(|(id, kind, name, up)| format!("{id}:{kind}:{}:7:{name}\n", yes(*up))).collect()
                        }
                        ["-t", "-f", "DEVICE,TYPE,STATE", "device"] => format!("wlan0:wifi:connected\nenp3s0:ethernet:{}\nlo:loopback:unmanaged\n", self.cable.get()),
                        ["-t", "-f", "IN-USE,SIGNAL,SECURITY,SSID", "device", "wifi", "list", ..] => {
                            " :55:WPA2:Hotel\n*:70:WPA2:Home\n :30:WPA2:Hotel\n :40::City Free\n :10:WPA2:\n".into()
                        }
                        ["-t", "-e", "no", "-f", "GENERAL.TYPE,GENERAL.HWADDR", "device", "show"] => {
                            "GENERAL.TYPE:wifi\nGENERAL.HWADDR:3C:58:C2:10:20:30\n\nGENERAL.TYPE:loopback\nGENERAL.HWADDR:00:00:00:00:00:00\n".into()
                        }
                        other => panic!("{other:?}"),
                    })
                }
                ("omarchy", ["bluetooth", "power", "is-on"]) => return if self.bluetooth.get() { ok(String::new()) } else { fails("") },
                ("omarchy", ["bluetooth", "power", to]) => self.bluetooth.set(*to == "on"),
                ("omarchy", ["shell", "shell", "summon" | "hide", _]) => {}
                ("omarchy-bluetooth", _) if self.old => return Err(ErrorKind::NotFound.into()),
                ("omarchy-bluetooth", [way, "--", address]) => device(way, address),
                ("omarchy-bluetooth-device", [way, address]) if self.old => device(way, address),
                ("bluetoothctl", ["--timeout", _, "scan", "on"]) => {}
                ("busctl", _) => {
                    let near = self.near.borrow();
                    let one = |(address, name, icon, paired, connected): &(&str, &str, &str, bool, bool)| {
                        let about = json!({ "Address": { "data": address }, "Alias": { "data": name }, "Icon": { "data": icon }, "Paired": { "data": paired }, "Connected": { "data": *connected && self.bluetooth.get() } });
                        (format!("/org/bluez/hci0/{address}"), json!({ "org.bluez.Device1": about }))
                    };
                    let all: serde_json::Map<String, Value> = near.iter().map(one).collect();
                    return ok(json!({ "data": [all] }).to_string());
                }
                ("tailscale", _) if self.tailscale.get().is_empty() => return Err(ErrorKind::NotFound.into()),
                ("tailscale", ["status", ..]) => return ok(json!({ "BackendState": self.tailscale.get() }).to_string()),
                ("tailscale", [way]) => self.tailscale.set(if *way == "up" { "Running" } else { "Stopped" }),
                ("ip", ["-j", "route", "show", "default"]) => return ok(r#"[{"dst":"default","gateway":"192.168.1.1"}]"#.into()),
                ("cat", ["/sys/class/net/enp3s0/speed"]) => return ok("1000\n".into()),
                other => panic!("{other:?}"),
            }
            ok(String::new())
        }
    }

    impl Desk {
        fn plan(&self, card: &str, with: &[&str]) -> Planned {
            plan(&Deed::of(card, &words(with), None).unwrap(), self, &temp_paths()).unwrap()
        }

        fn already(&self, card: &str, with: &[&str]) -> String {
            self.plan(card, with).already.expect("there is something to do")
        }

        /// Runs it as `apply` does, and gives the way back.
        fn apply(&self, card: &str, with: &[&str]) -> Result<(Back, Done), String> {
            let with = words(with);
            let deed = Deed::of(card, &with, None).unwrap();
            assert_eq!(plan(&deed, self, &temp_paths())?.already, None, "{card}");
            let way = way_back(&deed, self, &temp_paths())?;
            Ok((way, run(&deed, self, &temp_paths())?))
        }

        fn undo(&self, way: Back) {
            let Back::Deed { owner, what, on, was } = way else { panic!("{way:?}") };
            assert!(owner == "net" && knows(&what));
            back(&what, on.as_ref(), &was, self, &temp_paths()).unwrap();
        }

        fn tell(&self, card: &'static str) -> String {
            let card = crate::cards::find(card).unwrap();
            let deed = Deed { card, with: &[], on: None };
            tell(&deed, self, &temp_paths()).unwrap().text
        }

        fn up(&self) -> Vec<&'static str> {
            self.links.borrow().iter().filter(|link| link.3).map(|link| link.2).collect()
        }

        fn connected(&self) -> Vec<&'static str> {
            self.near.borrow().iter().filter(|one| one.4).map(|one| one.0).collect()
        }

        fn ran(&self, part: &str) -> bool {
            self.calls.borrow().iter().any(|call| call.contains(part))
        }
    }

    fn took(took: Took) -> String {
        match took {
            Took::No => "no".into(),
            Took::Yes(value) => value.says,
            Took::Which(all) => all.into_iter().map(|one| one.says).collect::<Vec<_>>().join(" or "),
            _ => "out".into(),
        }
    }

    #[test]
    fn a_saved_network_is_joined_and_the_one_before_comes_back() {
        let desk = desk();
        let planned = desk.plan("net.join", &[OFFICE]);
        assert_eq!(
            (planned.says, planned.about.as_deref(), planned.effect),
            (vec!["Office: 5".into()], Some("This leaves Home."), Some(Effect::Cuts))
        );
        assert_eq!(desk.already("net.join", &[HOME]), "You are on Home already.");
        let (way, _) = desk.apply("net.join", &[OFFICE]).unwrap();
        assert_eq!(desk.up(), ["Office\\: 5"]);
        desk.undo(way);
        assert_eq!(desk.up(), ["Home"]);
        // A password that is wrong by now. Nobody is asked for it here.
        let why = desk.apply("net.join", &[LUNA]).unwrap_err();
        assert!(why.starts_with("Cafe Luna did not take the password"), "{why}");
        assert_eq!(desk.up(), ["Home"]);
        // On no network there is nothing to cut.
        desk.apply("net.leave", &[]).unwrap();
        assert_eq!(desk.plan("net.join", &[OFFICE]).effect, None);
        let (way, _) = desk.apply("net.join", &[OFFICE]).unwrap();
        desk.undo(way);
        assert!(desk.up().is_empty());
    }

    #[test]
    fn a_network_is_left_while_wifi_stays_on() {
        let desk = desk();
        let planned = desk.plan("net.leave", &[]);
        assert_eq!(planned.named.unwrap().0, "Leave the Wi-Fi network Home");
        assert_eq!(desk.already("net.leave_from", &[OFFICE]), "This computer is not on Office: 5. It is on Home.");
        for with in [&[][..], &[HOME]] {
            let card = if with.is_empty() { "net.leave" } else { "net.leave_from" };
            let (way, _) = desk.apply(card, with).unwrap();
            assert!(desk.up().is_empty() && desk.radio.get());
            assert_eq!(desk.already(card, with), "This computer is on no Wi-Fi network.");
            desk.undo(way);
            assert_eq!(desk.up(), ["Home"]);
        }
        let stuck = Desk {
            stuck: "device disconnect",
            ..self::desk()
        };
        assert_eq!(stuck.apply("net.leave", &[]).unwrap_err(), "Wi-Fi is still connected.");
    }

    #[test]
    fn a_network_that_is_not_saved_is_chosen_in_the_panel() {
        let desk = desk();
        let planned = desk.plan("net.find", &["hotel"]);
        assert!(planned.about.unwrap().contains("wants a password") && planned.detail.ends_with("summon omarchy.network"));
        assert!(desk.plan("net.find", &["Zebra"]).about.unwrap().contains("not in range"));
        let (way, _) = desk.apply("net.find", &["Zebra"]).unwrap();
        desk.undo(way);
        assert!(desk.ran("hide omarchy.network") && desk.up() == ["Home"]);
        // One without a password needs none.
        let planned = desk.plan("net.find", &["city free"]);
        assert_eq!((planned.says, planned.effect), (vec!["City Free".into()], Some(Effect::Cuts)));
        let (way, _) = desk.apply("net.find", &["city free"]).unwrap();
        assert_eq!(desk.up(), ["City Free"]);
        desk.undo(way);
        assert_eq!(desk.up(), ["Home"]);
        for wrong in ["--help", "", "a\u{202e}b"] {
            let with = words(&[wrong]);
            assert!(plan(&Deed::of("net.find", &with, None).unwrap(), &desk, &temp_paths()).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn what_is_forgotten_does_not_come_back() {
        let desk = desk();
        assert!(matches!(desk.apply("net.forget", &[OFFICE]).unwrap().0, Back::None));
        assert!(desk.links.borrow().iter().all(|link| link.0 != OFFICE));
        assert!(desk.plan("net.forget_this", &[]).about.unwrap().ends_with("You are on it now."));
        desk.apply("net.forget_this", &[]).unwrap();
        assert!(desk.links.borrow().iter().all(|link| link.0 != HOME));
        assert!(matches!(desk.apply("bt.forget", &[BUDS]).unwrap().0, Back::None));
        assert!(desk.near.borrow().iter().all(|one| one.0 != BUDS));
    }

    #[test]
    fn the_cable_goes_off_and_comes_back() {
        let desk = desk();
        assert_eq!(desk.already("net.wired_off", &[]), "The wired connection is off already.");
        assert_eq!(desk.tell("ask.cable"), "A network cable is plugged in, and the wired connection is off.");
        let (way, _) = desk.apply("net.wired_on", &[]).unwrap();
        assert_eq!(desk.tell("ask.cable"), "The network cable is connected, at 1000 Mbit/s.");
        desk.undo(way);
        assert_eq!(desk.cable.get(), "disconnected");
        desk.cable.set("unavailable");
        assert_eq!(desk.already("net.wired_on", &[]), "No network cable is plugged in.");
        assert_eq!(desk.tell("ask.cable"), "No network cable is plugged in.");
    }

    #[test]
    fn a_vpn_is_connected_and_taken_down_again() {
        let desk = desk();
        for (card, with) in [("net.vpn_on", &[][..]), ("net.vpn_join", &[WORK])] {
            assert_eq!(desk.plan(card, with).named.unwrap().0, "Connect the VPN work");
            let (way, _) = desk.apply(card, with).unwrap();
            assert_eq!(desk.up(), ["Home", "work"]);
            assert_eq!(desk.already(card, with), "The VPN work is connected already.");
            desk.undo(way);
            assert_eq!(desk.up(), ["Home"]);
        }
        desk.links.borrow_mut().push((LUNA, "vpn", "home", false));
        assert!(desk.already("net.vpn_on", &[]).starts_with("Several VPNs are set up: work and home. Name one"));
        desk.links.borrow_mut().retain(|link| link.1 == WIFI);
        assert!(desk.already("net.vpn_on", &[]).starts_with("No VPN is set up"));
        let (way, _) = desk.apply("net.tailscale_on", &[]).unwrap();
        assert_eq!(desk.already("net.tailscale_on", &[]), "Tailscale is connected already.");
        desk.undo(way);
        assert_eq!(desk.tailscale.get(), "Stopped");
        desk.tailscale.set("NeedsLogin");
        assert!(desk.already("net.tailscale_on", &[]).starts_with("Tailscale is not signed in."));
        desk.tailscale.set("");
        assert!(desk.already("net.tailscale", &[]).starts_with("Tailscale is not installed."));
        assert_eq!(desk.tell("ask.tailscale"), "Tailscale is not installed.");
    }

    #[test]
    fn a_device_is_connected_and_disconnected() {
        for old in [false, true] {
            let desk = Desk { old, ..desk() };
            let (way, _) = desk.apply("bt.connect", &[MOUSE]).unwrap();
            assert_eq!(desk.connected(), [SONY, MOUSE]);
            assert_eq!(desk.already("bt.connect", &[MOUSE]), "MX Master 3S is connected already.");
            desk.undo(way);
            assert_eq!(desk.connected(), [SONY]);
            let (way, _) = desk.apply("bt.disconnect", &[SONY]).unwrap();
            assert!(desk.connected().is_empty());
            desk.undo(way);
            let (way, _) = desk.apply("bt.disconnect_all", &[]).unwrap();
            assert!(desk.connected().is_empty());
            desk.undo(way);
            assert_eq!(desk.connected(), [SONY]);
        }
        // Bluetooth goes on for it, and off again with undo.
        let desk = desk();
        desk.bluetooth.set(false);
        assert_eq!(desk.plan("bt.connect", &[MOUSE]).about.as_deref(), Some("Bluetooth is off now. This turns it on."));
        let (way, _) = desk.apply("bt.connect", &[MOUSE]).unwrap();
        assert!(desk.bluetooth.get());
        desk.undo(way);
        assert!(!desk.bluetooth.get());
        let (way, done) = desk.apply("bt.scan", &["15"]).unwrap();
        assert_eq!(done.note.as_deref(), Some("Found: Living Room TV."));
        assert!(desk.ran("bluetoothctl --timeout 15 scan on"));
        desk.undo(way);
        assert!(!desk.bluetooth.get());
    }

    #[test]
    fn a_switch_goes_the_other_way() {
        let desk = desk();
        let (off, on) = (desk.plan("net.wifi_flip", &[]), desk.plan("bt.flip", &[]));
        assert_eq!((off.effect, off.named.unwrap().0), (Some(Effect::Cuts), "Turn Wi-Fi off".into()));
        assert_eq!(on.named.unwrap().0, "Turn Bluetooth off");
        for card in ["net.wifi_flip", "bt.flip"] {
            let (way, _) = desk.apply(card, &[]).unwrap();
            assert!(!(desk.radio.get() && desk.bluetooth.get()));
            desk.undo(way);
            assert!(desk.radio.get() && desk.bluetooth.get());
        }
    }

    #[test]
    fn questions_about_the_network_are_answered() {
        let desk = desk();
        assert_eq!(desk.tell("ask.saved_wifi"), "Saved Wi-Fi networks: Home, Office: 5 and Cafe Luna. You are on Home now.");
        assert_eq!(
            desk.tell("ask.near_wifi"),
            "Wi-Fi networks in range: Home at 70%, Hotel at 55% and City Free at 40% and no password."
        );
        assert_eq!(desk.tell("ask.vpns"), "VPNs that are set up: work. None is connected.");
        assert_eq!(desk.tell("ask.router"), "The router is 192.168.1.1.");
        assert_eq!(desk.tell("ask.mac"), "Wi-Fi has the hardware address 3C:58:C2:10:20:30.");
        assert_eq!(
            desk.tell("ask.paired"),
            "Paired over Bluetooth and connected: Sony WH-1000XM4. Paired and not connected: Galaxy Buds2 and MX Master 3S."
        );
        desk.radio.set(false);
        assert!(desk.tell("ask.near_wifi").starts_with("Wi-Fi is off"));
    }

    #[test]
    fn a_name_is_found_by_what_people_say() {
        let desk = desk();
        let net = |words: &[&str]| took(network(words, &desk));
        assert_eq!(
            (net(&["the", "office"]), net(&["cafe", "luna"]), net(&["CafeLuna"])),
            ("Office: 5".into(), "Cafe Luna".into(), "Cafe Luna".into())
        );
        assert_eq!((net(&["my", "wifi"]), net(&["off"]), net(&["work"])), ("no".into(), "no".into(), "no".into()));
        assert_eq!(took(vpn(&["work"], &desk)), "work");
        let near = |words: &[&str], connected| took(paired_device(words, connected, &desk));
        assert_eq!(near(&["my", "headphones"], true), "Sony WH-1000XM4");
        assert_eq!(near(&["my", "headphones"], false), "Galaxy Buds2");
        assert_eq!(near(&["sony", "headphones"], false), "Sony WH-1000XM4");
        assert_eq!(near(&["the", "bluetooth", "mouse"], false), "MX Master 3S");
        assert_eq!((near(&["keyboard"], false), near(&["living", "room", "tv"], false)), ("no".into(), "no".into()));
        let name = |words: &[&str]| took(unknown(words));
        assert_eq!(
            (name(&["Hotel", "Lobby"]), name(&["the", "Lobby"]), name(&["wifi"])),
            ("Hotel Lobby".into(), "no".into(), "no".into())
        );
        assert_eq!((name(&["Lobby", "again"]), name(&["headphones"])), ("no".into(), "no".into()));
    }

    /// The card a request reaches, with its values.
    fn card(request: &str, desk: &Desk) -> String {
        let kit = Kit::new();
        let here = crate::cards::Here { sys: desk, ..kit.here() };
        match read(request, &here) {
            Read::One(reading) => {
                let values = reading.values.iter().map(|value| value.says.as_str());
                let id = reading.card.map_or("list", |card| card.id);
                std::iter::once(id).chain(values).collect::<Vec<_>>().join(" ")
            }
            Read::Which(all) => format!("which {}", all.len()),
            _ => "none".into(),
        }
    }

    #[test]
    fn networks_and_devices_are_asked_for_in_many_ways() {
        let desk = desk();
        let wrong: Vec<String> = [
            ("connect to the Office 5 wifi", "net.join Office: 5"),
            ("join the wifi called cafe luna", "net.join Cafe Luna"),
            ("use the cafe luna wifi instead", "net.join Cafe Luna"),
            ("connect to the wifi named Hotel Lobby", "net.find Hotel Lobby"),
            ("join saved wifi Zebra77", "net.find Zebra77"),
            ("disconnect from this hotspot", "net.leave"),
            ("leave this wifi network", "net.leave"),
            ("forget the cafe luna wifi", "net.forget Cafe Luna"),
            ("which networks does this laptop remember", "ask.saved_wifi"),
            ("which wifi networks are around me", "ask.near_wifi"),
            ("is my ethernet cable plugged in", "ask.cable"),
            ("turn off ethernet", "net.wired_off"),
            ("reconnect ethernet", "net.wired_on"),
            ("connect to the vpn", "net.vpn_on"),
            ("start the work vpn", "net.vpn_join work"),
            ("turn on tailscale", "net.tailscale_on"),
            ("connect my headphones", "bt.connect Galaxy Buds2"),
            ("disconnect my headphones", "bt.disconnect Sony WH-1000XM4"),
            ("connect my bluetooth device called Zebra", "bt.find Zebra"),
            ("connect my keyboard", "panel.bluetooth"),
            ("unpair the sony headphones", "bt.forget Sony WH-1000XM4"),
            ("what bluetooth devices are paired", "ask.paired"),
            ("scan bluetooth for 15 seconds", "bt.scan 15"),
            ("start bluetooth please", "bt.on"),
            ("get wifi turned on", "net.wifi_on"),
            ("shut bluetooth off", "bt.off"),
            ("use 2.4 ghz only", "band.2"),
            ("use cloudflare for dns", "dns.cloudflare"),
            ("turn wifi off", "net.wifi_off"),
            ("are my headphones connected", "ask.devices"),
            // These are about something else.
            ("connect to the meeting", "none"),
            ("don't forget the milk", "none"),
            ("use the other wifi", "panel.wifi"),
            ("forget it", "none"),
            ("disconnect", "none"),
        ]
        .into_iter()
        .filter_map(|(request, want)| {
            let got = card(request, &desk);
            (got != want).then(|| format!("{request}: {got}, not {want}"))
        })
        .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn what_cuts_or_loses_takes_two_enters() {
        for card in crate::cards::net::CARDS {
            let cuts = ["off", "leave", "disconnect", "forget"].iter().any(|word| card.id.contains(word));
            assert!(!cuts || card.effect.is_risky(), "{}", card.id);
            assert!(!card.id.starts_with("dns.") && !card.id.starts_with("band.") || card.at_most < Enter::Now, "{}", card.id);
        }
    }

    #[test]
    fn what_the_journal_holds_is_checked() {
        let desk = desk();
        for (what, was) in [
            ("radio", json!({})),
            ("network", json!({ "uuid": "--help" })),
            ("devices", json!({ "devices": [{ "address": "--help", "connected": true }] })),
            ("panel", json!({ "panel": "omarchy.lock" })),
            ("fly", json!({})),
        ] {
            assert!(back(what, None, &was, &desk, &temp_paths()).is_err(), "{what} {was}");
        }
        assert!(!desk.ran("-w 30") && !desk.ran("omarchy-bluetooth") && !desk.ran("hide"));
    }
}

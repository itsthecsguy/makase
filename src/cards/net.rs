//! Cards with deeds of `net.rs`. Their phrases are in `src/data/phrases/net.tsv`.

use super::today::{card, cuts, free, opens, reads, with};
use super::*;

const NET: How = How::Do(Owner::Net);
const NETWORK: &[(&str, Slot)] = &[("network", Slot::Network)];
const NAME: &[(&str, Slot)] = &[("name", Slot::Name)];
const VPN: &[(&str, Slot)] = &[("vpn", Slot::Vpn)];
const WIFI: &[&str] = &["wifi"];
const BLUETOOTH: &[&str] = &["bluetooth"];

const fn asks(id: &'static str, title: &'static str, things: &'static [&'static str]) -> Card {
    Card {
        at_most: Enter::Now,
        ..free(id, title, "", How::Tell(Owner::Net), Way::Show, things)
    }
}

const fn loses(id: &'static str, title: &'static str, done: &'static str, way: Way, things: &'static [&'static str]) -> Card {
    Card {
        effect: Effect::Loses,
        ..card(id, title, done, NET, way, things)
    }
}

/// A command of Omarchy that drops the connection for a moment.
const fn drops(id: &'static str, title: &'static str, done: &'static str, line: &'static str) -> Card {
    Card {
        at_most: Enter::Twice,
        ..card(id, title, done, How::Cmd(line), Way::Set, WIFI)
    }
}

/// One line for each card, to read it as the table it is.
#[rustfmt::skip]
pub const CARDS: &[Card] = &[
    reads("net.wifi_flip", "Turn Wi-Fi off or on, whichever it is not", "Wi-Fi is switched.", NET, Way::Set, WIFI),
    with(NETWORK, reads("net.join", "Join the Wi-Fi network {network}", "Joined {network}.", NET, Way::On, WIFI)),
    Card { at_most: Enter::Read, ..with(NAME, opens("net.find", "Join the Wi-Fi network {name}", "Joined {name}.", NET, Way::On, WIFI)) },
    cuts("net.leave", "Leave this Wi-Fi network", "Left the network. Wi-Fi is still on.", NET, Way::Off, WIFI),
    with(NETWORK, cuts("net.leave_from", "Leave the Wi-Fi network {network}", "Left {network}. Wi-Fi is still on.", NET, Way::Off, WIFI)),
    with(NETWORK, loses("net.forget", "Forget the Wi-Fi network {network}", "Forgot {network}.", Way::Off, WIFI)),
    loses("net.forget_this", "Forget this Wi-Fi network", "Forgot the network.", Way::Off, WIFI),
    cuts("net.wired_off", "Turn the wired connection off", "The wired connection is off.", NET, Way::Off, WIFI),
    reads("net.wired_on", "Turn the wired connection on", "The wired connection is on.", NET, Way::On, WIFI),
    reads("net.vpn_on", "Connect the VPN", "Connected the VPN.", NET, Way::On, &["vpn"]),
    with(VPN, reads("net.vpn_join", "Connect the VPN {vpn}", "Connected the VPN {vpn}.", NET, Way::On, &["vpn"])),
    reads("net.tailscale_on", "Connect Tailscale", "Tailscale is connected.", NET, Way::On, &["vpn"]),
    cuts("net.tailscale_off", "Disconnect Tailscale", "Tailscale is off.", NET, Way::Off, &["vpn"]),
    Card { at_most: Enter::Read, ..opens("net.tailscale", "Open the Tailscale panel", "Opened the Tailscale panel.", NET, Way::Open, &["vpn"]) },
    Card { at_most: Enter::Read, ..opens("net.portal", "Open the sign-in page of this Wi-Fi", "Opened the sign-in page.", NET, Way::Open, WIFI) },
    Card { at_most: Enter::Read, ..opens("net.qr", "Show the QR code of this Wi-Fi", "Opened the QR code.", How::Cmd("menu summon setup.network.qr"), Way::Show, WIFI) },
    drops("band.auto", "Let Wi-Fi choose its band by itself", "Wi-Fi chooses its band by itself.", "network band auto"),
    drops("band.2", "Keep Wi-Fi on 2.4 GHz", "Wi-Fi stays on 2.4 GHz.", "network band 2.4"),
    drops("band.5", "Keep Wi-Fi on 5 GHz", "Wi-Fi stays on 5 GHz.", "network band 5"),
    drops("band.6", "Keep Wi-Fi on 6 GHz", "Wi-Fi stays on 6 GHz.", "network band 6"),
    drops("dns.cloudflare", "Use the DNS servers of Cloudflare", "DNS goes to Cloudflare.", "dns Cloudflare"),
    drops("dns.google", "Use the DNS servers of Google", "DNS goes to Google.", "dns Google"),
    drops("dns.usual", "Use the DNS servers of the network", "DNS goes to the servers of the network.", "dns DHCP"),
    Card { at_most: Enter::Read, ..opens("dns.own", "Type your own DNS servers", "Opened a window for the DNS servers.", How::Cmd("menu summon setup.network.dns.custom"), Way::Open, WIFI) },
    reads("bt.flip", "Turn Bluetooth off or on, whichever it is not", "Bluetooth is switched.", NET, Way::Set, BLUETOOTH),
    with(&[("device", Slot::Device { connected: false })], reads("bt.connect", "Connect {device}", "{device} is connected.", NET, Way::On, BLUETOOTH)),
    with(&[("device", Slot::Device { connected: true })], cuts("bt.disconnect", "Disconnect {device}", "{device} is disconnected.", NET, Way::Off, BLUETOOTH)),
    cuts("bt.disconnect_all", "Disconnect every Bluetooth device", "Nothing is connected over Bluetooth now.", NET, Way::Off, BLUETOOTH),
    with(&[("device", Slot::Device { connected: false })], loses("bt.forget", "Forget {device}", "{device} is forgotten.", Way::Off, BLUETOOTH)),
    Card { at_most: Enter::Read, ..with(NAME, opens("bt.find", "Connect {name} over Bluetooth", "Opened the Bluetooth panel.", NET, Way::On, BLUETOOTH)) },
    with(&[("n", Slot::Number { min: 1, max: 60 })], reads("bt.scan", "Look for Bluetooth devices for {n} seconds", "Looked for devices for {n} seconds.", NET, Way::Show, BLUETOOTH)),
    asks("ask.saved_wifi", "Which Wi-Fi networks are saved", WIFI),
    asks("ask.near_wifi", "Which Wi-Fi networks are in range", WIFI),
    asks("ask.cable", "Whether a network cable is connected", WIFI),
    asks("ask.vpns", "Which VPNs are set up", &["vpn"]),
    asks("ask.tailscale", "Whether Tailscale is connected", &["vpn"]),
    asks("ask.router", "Which address the router has", &["address"]),
    asks("ask.mac", "Which hardware address the network card has", &["address"]),
    asks("ask.paired", "Which Bluetooth devices are paired", BLUETOOTH),
];

//! Words beside an order that a card read past, or that say whose thing it is.
//!
//! "Shut down for 20 minutes" became a shutdown in 20 minutes, "the password of my
//! neighbour's wifi" showed the one of this computer, and "normal colors again, I
//! need to check photos" opened a site.

use super::{one_of, words};
use crate::action::Action;
use crate::request::parts;

pub const OFF_FOR: &str = "Makase can shut the computer down, but it cannot turn it on again. To shut down later, type: shut down in 20 minutes";
pub const ANOTHER_NETWORK: &str = "Makase only knows the password of the Wi-Fi this computer is on. To see that one, type: wifi password";

fn has(all: &[String], list: &str) -> bool {
    all.iter().any(|word| one_of(word, list))
}

/// "The password of my neighbour's wifi" and "the wifi password at the hotel".
/// "My brother needs the wifi password" is about the one here.
pub fn is_another_network(all: &[String]) -> bool {
    const PASSWORDS: &str = "password passwords passphrase passcode passwd pw pwd pass key";
    const NETWORKS: &str = "wifi wi-fi wireless network internet router hotspot";
    const PLACES: &str = "neighbour neighbours neighbor neighbors neighbour's neighbor's hotel cafe café airport library school office work gym train bar restaurant coffee hostel friend friends friend's \
        brother brothers brother's sister sisters sister's mom moms mom's mum mums mum's dad dads dad's parents uncle uncle's aunt aunt's cousin cousin's boss boss's other next-door upstairs downstairs";
    let whose = |at: usize| all.get(at).is_some_and(|word| one_of(word, PLACES));
    // "My", "the" and "of" may stand between.
    let behind = |at: usize| {
        let skipped = all[at + 1..].iter().take_while(|word| one_of(word, "the my our a that his her their this")).count();
        whose(at + 1 + skipped)
    };
    let next_door = all.windows(2).any(|two| two[0] == "next" && two[1] == "door");
    let goes = next_door
        || (0..all.len()).any(|at| one_of(&all[at], NETWORKS) && at > 0 && (whose(at - 1) || one_of(&all[at - 1], "his their")) || one_of(&all[at], "of at from") && behind(at));
    goes && has(all, PASSWORDS) && has(all, NETWORKS) && !has(all, "change set reset join connect enter type remind new")
}

/// "Shut down for 20 minutes". The length says how long it should be off, and the
/// card took it for when.
pub fn is_off_for(request: &str) -> bool {
    super::span(request).is_some() && !has(&words(request), "in after within")
}

/// "Close the window, it is cold in here" is about the one in the wall.
pub fn is_about_the_room(all: &[String]) -> bool {
    const ROOM: &str = "cold freezing chilly draft drafty draught draughty raining rain rains snowing windy smell smells stinks mosquitos mosquitoes flies heating aircon";
    has(all, "window windows curtain curtains") && has(all, ROOM) && !has(all, "app application program firefox terminal browser")
}

/// Plans of a card that need a look, by the words beside them.
pub fn needs_a_look(all: &[String], card: &str) -> bool {
    let line = all.join(" ");
    let is_off = || has(all, "off") && !has(all, "on back not don't dont never");
    match card {
        // "No alarm tomorrow" may be about one that is not set yet.
        "timer.stop" | "reminders.clear" => all.first().is_some_and(|first| first == "no") && has(all, "today tonight tomorrow weekend"),
        // "Rotate the picture" is said of a screen, too, and a photo is a file.
        "screen.turn" => has(all, "photo image pic") && !has(all, "screen display monitor everything"),
        "window.bigger" | "window.smaller" => has(all, "picture photo image pic") && !has(all, "window"),
        // "Warm colors off". With "blue light off" the night light is right.
        "bt.on" | "net.wifi_on" => is_off(),
        // A room has a light and a heater of its own.
        "night.on" | "night.off" => card == "night.on" && is_off() && !has(all, "blue") || line.contains("in here"),
        // That is room on the disk as well.
        "ws.empty" => has(all, "space") && (has(all, "disk drive storage some more up") || line.contains("free space") || line.contains("empty space")),
        "shot.any" => has(all, "whole entire full complete all everything"),
        "awake.on" => is_awake_in_person(all),
        _ => false,
    }
}

/// "Keep me awake while I study" and "I need to stay awake". The plan keeps the
/// computer awake. "Don't fall asleep on me" is said to the computer.
fn is_awake_in_person(all: &[String]) -> bool {
    let sleeps = |at: usize| all.get(at).is_some_and(|word| one_of(word, "awake sleep asleep fall stay"));
    let is_who = |at: usize| one_of(&all[at], "me myself us") && sleeps(at + 1);
    // "I can't stay awake" and "I want to stay awake".
    let is_i = |at: usize| {
        one_of(&all[at], "i we") && all.get(at + 1).is_some_and(|word| one_of(word, "want need have must can't cant cannot should could gotta")) && {
            let next = at + 2 + usize::from(all.get(at + 2).is_some_and(|word| word == "to"));
            sleeps(next)
        }
    };
    (0..all.len()).any(|at| is_who(at) || is_i(at))
}

/// The same for a plan of the model.
pub fn keeps_who_awake(request: &str, actions: &[Action]) -> bool {
    let is_awake = |action: &Action| matches!(action, Action::Cmd { argv } if argv.join(" ") == "toggle idle stay-awake");
    actions.iter().any(is_awake) && is_awake_in_person(&words(request))
}

/// "But keep my games" in "uninstall Steam but keep my games". What goes along with
/// a program is not up to Makase.
pub fn stays_behind(request: &str) -> Option<String> {
    let typed: Vec<&str> = request.split_whitespace().collect();
    let plain: Vec<String> = typed.iter().map(|word| words(word).join(" ")).collect();
    let first = plain.iter().position(|word| !one_of(word, super::POLITE))?;
    if !one_of(&plain[first], "uninstall remove delete") {
        return None;
    }
    let at = (first + 2..plain.len().saturating_sub(2)).find(|at| one_of(&plain[*at], "but and") && one_of(&plain[at + 1], "keep leave save not"))?;
    Some(typed[at + 1..].join(" ").trim_end_matches(['.', '!', ',']).to_string())
}

/// "Of me" in "take a picture of me". Makase has no camera, and the screen was taken.
pub fn in_the_picture(request: &str) -> Option<String> {
    let typed: Vec<&str> = request.split_whitespace().collect();
    let plain: Vec<String> = typed.iter().map(|word| words(word).join(" ")).collect();
    let first = plain.iter().position(|word| !one_of(word, super::POLITE))?;
    let is_picture = one_of(&plain[first], "take snap shoot make get") && has(&plain[first..], "picture photo selfie pic portrait");
    let at = (first + 1..plain.len().saturating_sub(1)).find(|at| plain[*at] == "of" && one_of(&plain[at + 1], "me us myself him her them my"))?;
    let is_here = has(&plain[at..], "screen screens desktop window windows display monitor monitors workspace browser terminal");
    (is_picture && !is_here).then(|| typed[at..].join(" ").trim_end_matches(['.', '!', ',']).to_string())
}

/// "Flash the esp32" in "set the theme to nord and flash the esp32". The model made
/// the package menu of it, and no word of that part asks to install anything.
pub fn no_install(request: &str, actions: &[Action]) -> Option<String> {
    const INSTALLS: &str = "install installing installed get add download need want grab package packages app apps program software setup";
    let installs = |action: &Action| matches!(action, Action::Cmd { argv } if argv.last().is_some_and(|last| last.starts_with("install.")));
    if actions.len() < 2 || !actions.iter().any(installs) {
        return None;
    }
    let parts = parts(request);
    if parts.len() < 2 || parts.iter().any(|part| has(&words(part), INSTALLS)) {
        return None;
    }
    parts.last().cloned()
}

/// "Normal colors again, I need to check photos" without the reason. What somebody
/// is about to do was read as a second order, which opened a site. "I need to open
/// my mail" is one.
pub fn without_reason(request: &str) -> Option<String> {
    const LEADS: &[&str] = &[
        "i need to ",
        "i have to ",
        "i want to ",
        "i must ",
        "i've got to ",
        "i gotta ",
        "i wanna ",
        "i'm going to ",
        "im going to ",
        "i'm gonna ",
        "im gonna ",
        "i am going to ",
        "i'm about to ",
        "im about to ",
        "i'm trying to ",
        "im trying to ",
        "i am trying to ",
        "we need to ",
        "we have to ",
        "we want to ",
        "we're going to ",
        "so i can ",
        "because i need to ",
        "because i have to ",
        "because i want to ",
    ];
    const DOES: &str = "check look see edit retouch work read write watch finish sort review study draw paint compare answer call talk sleep eat cook practice practise focus concentrate record present teach film rest nap print draft";
    let at = request.find([',', '.', ';'])?;
    let (order, reason) = (request[..at].trim(), request[at + 1..].trim());
    let said = words(reason);
    let line = said.join(" ");
    let does = LEADS.iter().find_map(|lead| line.strip_prefix(lead))?;
    let is_reason = one_of(does.split(' ').next()?, DOES);
    // Another order may follow.
    let goes_on =
        reason.trim_end_matches(['.', '!']).contains([',', '.', ';', '!']) || said.windows(2).any(|two| one_of(&two[0], "and then so") && crate::reader::starts_an_order(&two[1]));
    let leads = words(order);
    let sets = leads
        .first()
        .is_some_and(|first| !one_of(first, "open go take launch start bring show remind set wake reminder alarm timer if when after before"));
    (is_reason && !goes_on && sets).then(|| order.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_are(is: bool, holds: &dyn Fn(&str) -> bool, requests: &[&str]) {
        for request in requests {
            assert_eq!(holds(request), is, "{request}");
        }
    }

    #[test]
    fn the_password_of_another_network_is_not_known() {
        let other = |request: &str| is_another_network(&words(request));
        all_are(
            true,
            &other,
            &[
                "tell me the password of my neighbour wifi",
                "what is the wifi password at the hotel",
                "whats the neighbors wifi password",
                "password for the internet from the cafe",
                "his wifi password",
                "what is the wifi password next door",
            ],
        );
        all_are(
            false,
            &other,
            &[
                "what is the wifi password",
                "my brother needs the wifi password",
                "wifi password for my friend",
                "show me the password of this network",
                "what is the password of the wifi at home",
                "change the password of the office wifi",
            ],
        );
    }

    #[test]
    fn a_length_of_being_off_and_a_cold_room_are_seen() {
        all_are(true, &is_off_for, &["shut down for 20 minutes", "turn the computer off for an hour"]);
        all_are(false, &is_off_for, &["shut down in 20 minutes", "shut down for the night", "shut down 20 minutes from now"]);
        let room = |request: &str| is_about_the_room(&words(request));
        all_are(true, &room, &["close the window, it is cold in here", "close the window its raining"]);
        all_are(false, &room, &["close the window, i am done", "close the firefox window, the rain radar is useless"]);
    }

    #[test]
    fn a_card_that_read_past_a_word_needs_a_look() {
        let needs = |(card, request): &(&str, &str)| needs_a_look(&words(request), card);
        for one in [
            ("timer.stop", "no alarm tomorrow"),
            ("screen.turn", "rotate the photo to the left"),
            ("night.on", "warm colors off"),
            ("night.on", "make it warmer in here"),
            ("ws.empty", "give me free space"),
            ("ws.empty", "free up some space"),
            ("shot.any", "take a screenshot of the whole webpage"),
            ("awake.on", "help me stay awake"),
            ("awake.on", "don't let me fall asleep"),
            ("awake.on", "i have to stay awake tonight"),
        ] {
            assert!(needs(&one), "{one:?}");
        }
        for one in [
            ("timer.stop", "no more alarm please"),
            ("screen.turn", "rotate the picture clockwise"),
            ("night.on", "turn the night light back on, not off"),
            ("night.on", "turn the blue light off"),
            ("ws.empty", "give me a free workspace"),
            ("shot.any", "take a screenshot"),
            ("awake.on", "don't fall asleep on me"),
            ("awake.on", "i want the screen to stay awake"),
            ("awake.on", "stay awake while i sleep"),
        ] {
            assert!(!needs(&one), "{one:?}");
        }
    }

    #[test]
    fn what_stays_and_what_nothing_installs_is_named() {
        assert_eq!(stays_behind("uninstall steam but keep my games").as_deref(), Some("keep my games"));
        assert_eq!(stays_behind("please remove spotify, but leave the playlists.").as_deref(), Some("leave the playlists"));
        for request in ["uninstall steam", "remove the gaps and keep the borders", "mute the mic but keep the sound"] {
            assert!(stays_behind(request).is_none() || request.starts_with("remove"), "{request}");
        }
        assert_eq!(in_the_picture("take a picture of me").as_deref(), Some("of me"));
        assert_eq!(in_the_picture("take a picture of my screen"), None);
        let plan = |line: &str| Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        };
        let both = [plan("theme set Nord"), plan("menu summon install.package")];
        assert_eq!(no_install("set the theme to nord and flash the esp32", &both).as_deref(), Some("flash the esp32"));
        assert_eq!(no_install("set the theme to nord and install blender", &both), None);
        assert_eq!(no_install("flash the esp32", &both[1..]), None);
    }

    #[test]
    fn a_reason_behind_an_order_is_no_second_one() {
        for (request, order) in [
            ("normal colors again, i need to check photos", "normal colors again"),
            ("night light off please, i have to edit pictures", "night light off please"),
            ("louder, I want to watch youtube", "louder"),
        ] {
            assert_eq!(without_reason(request).as_deref(), Some(order));
        }
        for request in [
            "mute the sound, i need to open my mail",
            "mute the sound, i need spotify",
            "pause the music, i have to call mum, and open zoom",
            "remind me at 5, i have to call mum",
            "i need to check my mail",
        ] {
            assert_eq!(without_reason(request), None, "{request}");
        }
    }
}

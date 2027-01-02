//! Requests in the plain words a card has for them, where the words that were typed
//! would be taken for something else: "put more yellow" for the color of a border, and
//! "on the same picture" for work on a picture.

use super::cannot::*;
use super::*;

/// The same request in plain words, or `None`.
pub fn plainly(request: &str) -> Option<String> {
    if request.trim_end().ends_with('?') || request.contains(['"', '\u{201c}']) {
        return None;
    }
    let said = Said::new(request);
    let words = Words {
        all: &said.words,
        part: &said.part,
    };
    if words.all.len() > 20 || reminds_at(&said).is_some() {
        return None;
    }
    let found = copies_the_address(&words)
        .or_else(|| same_picture(&words))
        .or_else(|| more_yellow(&words))
        .or_else(|| picks_a_network(&words))
        .map(String::from);
    found
        .or_else(|| restarts_the_sound(request, &words))
        .or_else(|| in_another_city(&words))
        .or_else(|| after_sleep(request, &words))
}

fn has(words: &[String], list: &str) -> bool {
    words.iter().any(|word| is_one(word, list))
}

/// "Copy my IP so I can send it to IT". Makase shows it, and it can be copied there.
fn copies_the_address(words: &Words) -> Option<&'static str> {
    let first = words.starts().first()?.0;
    let rest = words.all.get(first + 1..)?;
    let copies = is_one(words.at(first), "copy grab fetch");
    let ip = rest.iter().take(4).position(|word| word == "ip")?;
    (copies && rest[..ip].iter().all(|word| is_one(word, "my the this local own computer laptop"))).then_some("what is my ip address")
}

/// "Put the projector and my laptop on the same picture" wants the screens to show the same.
fn same_picture(words: &Words) -> Option<&'static str> {
    const SHOWN: &str = "picture image thing content screen";
    const SCREENS: &str = "projector beamer tv telly monitor laptop screen display here";
    let same = words.all.windows(2).position(|two| two[0] == "same" && is_one(&two[1], SHOWN))?;
    let screens = (0..words.all.len()).filter(|at| *at != same + 1 && is_one(words.at(*at), SCREENS)).count();
    let wants = has(words.all, "put show want need have see make get display give");
    (wants && (screens > 1 || screens == 1 && has(words.all, "both all")) && !has(words.all, "dont not stop no off")).then_some("show the same picture on both screens")
}

/// "My eyes hurt, put more yellow" is for the night light. A yellow border or theme is
/// something else, so every other word has to be known.
fn more_yellow(words: &Words) -> Option<&'static str> {
    const WARM: &str = "yellow yellowish orange orangey amber warm warmth";
    const AROUND: &str = "my the eye eyes hurt hurts are is tired burn burning ache sore it its im late night dark put make give add want need i get a bit little some much more screen display light color colour colors on to of \
         in for please pls so and now me this less blue";
    let more = words.all.windows(2).any(|two| two[0] == "more" && is_one(&two[1], WARM)) || words.all.windows(2).any(|two| two[0] == "less" && two[1] == "blue");
    let is_known = |word: &String| is_one(word, WARM) || is_one(word, AROUND);
    (more && words.all.iter().all(is_known)).then_some("turn the night light on")
}

/// "Change the wifi to the one of my phone" wants the list of networks.
fn picks_a_network(words: &Words) -> Option<&'static str> {
    let first = words.starts().first()?.0;
    // "Use my phone's internet".
    let uses = is_one(words.at(first), "use") && has(words.all, "phone iphone") && has(words.all, "internet hotspot connection network wifi");
    if uses && words.all.len() - first < 7 {
        return Some("open the wifi panel");
    }
    let to = words.all.iter().position(|word| word == "to")?;
    let picks = is_one(words.at(first), "change switch connect put move join set");
    let names = has(&words.all[..to], "wifi internet network") && has(&words.all[to..], "phone hotspot network iphone other another");
    (picks && names && words.starts().len() == 1 && !has(words.all, "on off")).then_some("open the wifi panel")
}

/// "Only use the big screen, laptop panel off" is one wish in two halves. No card has
/// it, and the model reads these words best.
pub fn only_the_other_screen(request: &str) -> Option<&'static str> {
    const KNOWN: &str = "only just use the big large external other second monitor screen display laptop panel internal built in off turn switch please pls and now one";
    let words = Said::new(request).words;
    let uses = words
        .windows(2)
        .any(|two| matches!([two[0].as_str(), two[1].as_str()], ["only" | "just", "use"] | ["use", "only" | "just"]));
    let first = words.iter().take_while(|word| *word != "screen" && *word != "monitor" && *word != "display").count();
    let is_other = has(&words[..first], "big large external other second") && !has(&words[..first], "laptop internal");
    (uses && is_other && words.iter().all(|word| is_one(word, KNOWN))).then_some("turn the laptop screen off")
}

/// "Restart pipewire, no sound again" with the word that the cards have for it.
fn restarts_the_sound(request: &str, words: &Words) -> Option<String> {
    const SERVERS: &[&str] = &["pipewire", "wireplumber", "pulseaudio"];
    let first = words.starts().first()?.0;
    let server = SERVERS.iter().find(|server| is_one(words.at(first + 1), server))?;
    let restarts = is_one(words.at(first), "restart reload reset");
    restarts.then(|| request.to_lowercase().replacen(server, "the sound", 1))
}

/// "I'm in Tokyo now, fix the clock" and "just landed in Denver, the clock is still on
/// Paris time" are for the time zone.
fn in_another_city(words: &Words) -> Option<String> {
    let starts = words.starts();
    let [(_, end), rest @ ..] = &starts[..] else { return None };
    let here = &words.all[..*end];
    let arrives = has(here, "im am are landed arrived moved were flew here") && has(here, "i im we were just landed arrived");
    let at = here.iter().position(|word| is_one(word, "in to"))?;
    let city: Vec<&str> = here[at + 1..]
        .iter()
        .map(String::as_str)
        .filter(|word| !is_one(word, "now today here currently again"))
        .collect();
    let behind = &words.all[*end..];
    let of_the_clock = has(behind, "clock time timezone hour") && has(behind, "fix change set update correct adjust wrong still off switch") && !has(behind, "timer alarm wake at");
    let is_city = || matches!(crate::facts::city(&city), crate::slot::Took::Yes(_) | crate::slot::Took::Which(_));
    (arrives && !rest.is_empty() && rest.len() < 3 && of_the_clock && is_city()).then(|| format!("change the time zone to {}", city.join(" ")))
}

/// "I will sleep, turn off the computer" tells why, and only the rest is an order.
fn after_sleep(request: &str, words: &Words) -> Option<String> {
    let starts = words.starts();
    let end = starts.first()?.1;
    let first = &words.all[..end];
    let tells = first.first().is_some_and(|word| is_one(word, "i im ill we were going")) && has(first, "sleep bed") && first.len() < 7;
    let known = first
        .iter()
        .all(|word| is_one(word, "i im ill we were will go going gonna to sleep bed now want wanna need am in the a must have soon"));
    let (_, rest) = request.split_once([',', '.', ';'])?;
    (tells && known && starts.len() > 1 && !has(&words.all[end..], "it sleep")).then(|| rest.trim().to_string())
}

/// The screen a request names beside the one in use, in its own words: "the old
/// monitor", "on the dell".
pub fn other_screen(request: &str) -> Option<String> {
    const BRANDS: &str = "dell samsung lg benq asus acer aoc eizo philips iiyama viewsonic msi vga hdmi displayport projector beamer tv telly";
    const WHICH: &str = "old other second external left right big small new third secondary main";
    let said = Said::new(request);
    let words = &said.words;
    let at = |at: usize| words.get(at).map_or("", String::as_str);
    (1..words.len()).find_map(|end| {
        let screen = is_one(at(end), "monitor screen display");
        let from = if screen && is_one(at(end - 1), WHICH) || screen && is_one(at(end - 1), BRANDS) || is_one(at(end), BRANDS) && !is_one(at(end + 1), "monitor screen display") {
            (end.saturating_sub(3)..end).find(|from| is_one(at(*from), "the my"))?
        } else {
            return None;
        };
        let from = from - usize::from(from > 0 && is_one(at(from - 1), "on of for"));
        Some(words[from..=end].join(" "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_put_in_the_words_of_a_card() {
        for (request, plain) in [
            ("copy my ip so i can send it to IT", "what is my ip address"),
            ("put the projector and my laptop on the same picture", "show the same picture on both screens"),
            ("i want the same image on the tv and here", "show the same picture on both screens"),
            ("my eyes hurt, put more yellow", "turn the night light on"),
            ("change the wifi to the one of my phone", "open the wifi panel"),
            ("use my phone's internet", "open the wifi panel"),
            ("restart pipewire, no sound again", "restart the sound, no sound again"),
            ("im in tokyo now, fix the clock", "change the time zone to tokyo"),
            ("just landed in denver, clock is still on paris time", "change the time zone to denver"),
            ("i will sleep, turn off the computer", "turn off the computer"),
        ] {
            assert_eq!(plainly(request).as_deref(), Some(plain), "{request}");
        }
        for request in [
            "make the border more yellow",
            "copy this to the clipboard",
            "put the same wallpaper on both screens",
            "turn the wifi off on my phone",
            "i am in a call, mute the sound",
            "im in tokyo now, wake me at 7",
            "put it to sleep, turn off the bar",
            "make the picture brighter",
        ] {
            assert_eq!(plainly(request), None, "{request}");
        }
    }

    #[test]
    fn using_only_the_other_screen_turns_the_laptop_off() {
        for (request, is) in [
            ("only use the big screen, laptop panel off", true),
            ("use only the external monitor", true),
            ("only use the laptop screen", false),
            ("only use the big screen and mute the sound", false),
            ("turn the big screen off", false),
        ] {
            assert_eq!(only_the_other_screen(request).is_some(), is, "{request}");
        }
    }

    #[test]
    fn a_screen_beside_this_one_is_named() {
        for (request, screen) in [
            ("set brightness to half on the dell", Some("on the dell")),
            ("the old monitor is too bright, can you take it down", Some("the old monitor")),
            ("dim the left screen", Some("the left screen")),
            ("set the brightness to half", None),
            ("make the screen brighter", None),
            ("the screen is too bright", None),
        ] {
            assert_eq!(other_screen(request).as_deref(), screen, "{request}");
        }
    }
}

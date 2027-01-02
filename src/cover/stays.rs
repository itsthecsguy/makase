//! What a request only wants to stay as it is.
//!
//! "Leave the Bluetooth on" has the word for a switch and a way to turn it, and the
//! model makes a switch of it. Here each part of a request has to be one that asks
//! for nothing: something that stays, something forbidden, or a remark beside it.
//! One part with an order of its own, and the request is for the cards.

use super::cannot::*;
use super::*;

/// What is said when a request wants nothing changed.
pub const AS_IT_IS: &str = "That stays as it is, so nothing was planned.";

/// What may stand in front of a part or behind it and says no more.
const AROUND: &str =
    "no nah nope wait please pls plz ok okay hey oh ah actually hmm well sorry just still so and but you can could would for now right again thanks thank makase stop today yet";

/// Verbs that only change something. "Don't show me popups" and "don't let it
/// sleep" want something, and "don't lock" keeps the computer awake.
const DOES: &str = "restart reboot shut shutdown turn switch change touch close quit kill log logout update upgrade install put mute unmute pause stop move remove delete disable enable open start reset \
     raise lower increase decrease";

/// What stays on by keeping the computer awake.
const SCREENS: &str = "screen display monitor computer laptop pc";

const FINE: &str = "fine good great perfect ok okay nice alright right";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stays {
    /// The cards may know better: "leave the screen on" keeps the computer awake.
    Maybe,
    /// It says so in full: "leave the night light how it is".
    Surely,
}

/// Whether nothing in the request asks for a change, and how clear that is.
pub fn stays(request: &str) -> Option<Stays> {
    if request.trim_end().ends_with('?') || request.contains(['"', '\u{201c}']) {
        return None;
    }
    let said = Said::new(request);
    if said.words.is_empty() || said.words.len() > 16 || reminds_at(&said).is_some() {
        return None;
    }
    // "I didn't say close it" has an order in it, and nobody gave it.
    if matches!(
        &said.words.iter().map(String::as_str).collect::<Vec<_>>()[..],
        ["i", "didnt", "say" | "mean" | "ask" | "tell", ..]
    ) && said.words.len() < 9
    {
        return Some(Stays::Surely);
    }
    let mut found: Option<Stays> = None;
    let mut at = 0;
    while at < said.words.len() {
        // "The volume is ok dont turn it down" has no comma.
        let is_next = |other: usize| said.part[other] != said.part[at] || said.words[other] == "dont" && other > at + 1 && is_one(&said.words[other - 1], FINE);
        let end = (at..said.words.len()).find(|other| is_next(*other)).unwrap_or(said.words.len());
        let part = trimmed(&said.words[at..end]);
        // "The caps lock thing, leave it".
        let next = trimmed(&said.words[end..]);
        let is_left = |part: &[&str]| {
            matches!(
                part,
                ["leave" | "keep", "it" | "them" | "that" | "this"] | ["leave" | "keep", "it" | "them" | "that" | "this", "on" | "be"]
            )
        };
        let is_no = said.words[at] == "no" && matches!(part[..], [one] if is_one(one, "update restart reboot shutdown"));
        match of_a_part(&part) {
            _ if is_no => found = Some(Stays::Surely),
            _ if at > 0 && is_left(&part) => found = found.max(Some(Stays::Maybe)),
            Some(stays) => found = found.max(Some(stays)),
            None if is_beside(&part, found.is_some()) => {}
            None if is_left(&next) && is_named(&part) && !part.iter().any(|word| word.starts_with(|c: char| c.is_ascii_digit())) => {}
            None => return None,
        }
        at = end;
    }
    found
}

/// A part without the words around it that say no more.
fn trimmed(part: &[String]) -> Vec<&str> {
    let words: Vec<&str> = part.iter().map(String::as_str).collect();
    let is_around = |word: &&&str| is_one(word, AROUND);
    // "I said don't".
    let words = match &words[..] {
        ["i", "said", rest @ ..] | ["i", "told", "you", rest @ ..] => rest.to_vec(),
        _ => words,
    };
    let start = words.iter().take_while(is_around).count();
    let end = words.len() - words[start..].iter().rev().take_while(is_around).count();
    words[start..end].to_vec()
}

fn of_a_part(part: &[&str]) -> Option<Stays> {
    const STATES: &[&str] = &["on", "off", "open", "running", "playing", "connected", "visible", "muted", "unmuted", "floating", "up"];
    const NEXT: &[&str] = &["instead", "to", "then", "when", "if", "until", "till", "while", "after", "unless", "with", "at", "only"];
    let has = |list: &[&str]| part.iter().any(|word| list.contains(word));
    let asks = |two: &[&str]| is_one(two[0], "only just") && is_one(two[1], "asking asked ask wondering");
    if part.windows(2).any(asks) {
        return Some(Stays::Maybe);
    }
    if has(NEXT)
        && !matches!(
            part,
            ["im", _, "with", ..] | ["i", "dont", "want" | "need", "to", ..] | ["i", "do", "not", "want" | "need", "to", ..]
        )
    {
        return None;
    }
    match part {
        ["leave" | "keep" | "let", thing @ ..] if as_is(thing).is_some_and(|thing| thing > 0) => Some(Stays::Surely),
        ["i", "like", thing @ ..] if as_is(thing).is_some() => Some(Stays::Surely),
        ["keep", "the" | "my", _] => Some(Stays::Maybe),
        // That keeps the computer awake.
        ["leave" | "keep" | "let", thing @ .., "on"] if thing.iter().any(|word| is_one(word, SCREENS)) => None,
        ["leave" | "keep" | "let", thing @ .., state] if STATES.contains(state) => {
            let thing: Vec<&&str> = thing.iter().filter(|word| !["stay", "be"].contains(*word)).collect();
            (!thing.is_empty() && thing.len() < 5 && !thing.iter().any(|word| is_one(word, "me us full"))).then_some(Stays::Maybe)
        }
        // "The wifi can stay on". "The wifi should be on" wants it on.
        [thing @ .., "can" | "should" | "may" | "must" | "will", "stay" | "remain", state] if STATES.contains(state) => {
            (!thing.is_empty() && !thing.iter().any(|word| is_one(word, SCREENS))).then_some(Stays::Maybe)
        }
        ["im", "happy" | "fine" | "ok" | "good", "with", thing @ ..] => is_named(thing).then_some(Stays::Surely),
        ["nothing"] | ["do", "nothing"] | ["dont", "do", "anything"] => Some(Stays::Surely),
        ["skip", "the", thing] | ["maybe", "later", "the", thing] => is_one(thing, "update restart reboot shutdown").then_some(Stays::Surely),
        ["ignore", thing @ ..] | ["dont", "mind", thing @ ..] => is_named(thing).then_some(Stays::Maybe),
        ["never", "mind", thing @ ..] | ["nevermind", thing @ ..] | ["forget", "about", thing @ ..] => is_named(thing).then_some(Stays::Maybe),
        ["not", "the" | "my", thing @ ..] => is_named(thing).then_some(Stays::Maybe),
        ["not", "now" | "yet", "the" | "my", thing @ ..] => (1..4).contains(&thing.len()).then_some(Stays::Surely),
        ["i", "dont", "want" | "need", "to", verb, ..] | ["i", "do", "not", "want" | "need", "to", verb, ..] => is_one(verb, DOES).then_some(Stays::Maybe),
        ["dont" | "not" | "never", rest @ ..] | ["do", "not", rest @ ..] => {
            let verb = rest.iter().position(|word| !is_one(word, "ever you dare even really just go and please"))?;
            // "Don't close my game just mute it" wants the mute.
            let behind = |at: usize| is_one(rest[at], ORDERS) && is_one(rest[at - 1], "just but only better instead rather");
            (is_one(rest[verb], DOES) && !(verb + 2..rest.len()).any(behind)).then_some(Stays::Maybe)
        }
        _ => None,
    }
}

/// How many words stand in front of "as it is", "alone" and the like.
fn as_is(part: &[&str]) -> Option<usize> {
    const ENDS: &[&[&str]] = &[
        &["alone"],
        &["untouched"],
        &["unchanged"],
        &["as", "is"],
        &["as", "it", "is"],
        &["as", "it", "was"],
        &["how", "it", "was"],
        &["like", "it", "was"],
        &["as", "they", "are"],
        &["how", "it", "is"],
        &["how", "they", "are"],
        &["like", "it", "is"],
        &["like", "this"],
        &["like", "that"],
        &["the", "way", "it", "is"],
        &["the", "way", "they", "are"],
        &["where", "it", "is"],
        &["where", "they", "are"],
    ];
    let end = ENDS.iter().filter(|end| part.ends_with(end)).map(|end| end.len()).max()?;
    let thing = &part[..part.len() - end];
    (!thing.iter().any(|word| is_one(word, "me us"))).then_some(thing.len())
}

/// Up to three words for a thing, and no order among them.
fn is_named(thing: &[&str]) -> bool {
    let words: Vec<&&str> = thing.iter().filter(|word| !is_one(word, "the my this that a")).collect();
    !words.is_empty() && words.len() < 4 && !is_one(words[0], ORDERS) && !is_one(words[0], DOES)
}

/// A remark that changes nothing: "it's fine like this", "I only asked", "leave it".
fn is_beside(part: &[&str], behind: bool) -> bool {
    match part {
        [] | ["cancel"] | ["i", "changed", "my", "mind"] => true,
        ["only" | "just", "ask" | "asking" | "asked" | "wondering"] | ["i" | "im", "only" | "just", ..] => {
            part.iter().any(|word| is_one(word, "ask asking asked wondering wondered"))
        }
        ["ask" | "asking" | "asked" | "wondering"] => behind,
        ["i", "like" | "need" | "use", ..] | ["im", ..] | ["ive", ..] | ["because", ..] => !has_an_order(part),
        // "The volume is ok" without its "ok", which may also stand around a part.
        [_, .., "is" | "are"] => !has_an_order(part),
        [.., last] if is_one(last, FINE) => part.iter().any(|word| is_one(word, "its is are")) && !has_an_order(part),
        ["its" | "the" | "my" | "it" | "this" | "that" | "they", ..] => {
            part.iter().any(|word| is_one(word, "its is are was has")) && (behind || as_is(part).is_some()) && !has_an_order(part)
        }
        _ => false,
    }
}

fn has_an_order(part: &[&str]) -> bool {
    part.iter().any(|word| is_one(word, "too want instead make give put turn switch set"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stays_is_no_order() {
        for surely in [
            "leave the night light how it is",
            "never mind the night light, leave it how it is",
            "keep my windows where they are",
            "i like the sound like this",
            "not now the updates",
            "no updates now please",
            "i didn't say close it",
            "im happy with this theme",
            "cancel, don't do anything",
            "skip the update for now",
            "keep everything how it was",
        ] {
            assert_eq!(stays(surely), Some(Stays::Surely), "{surely}");
        }
        for maybe in [
            "leave the bluetooth on",
            "let the wifi stay on",
            "no dont restart",
            "please not restart now",
            "i dont want to turn off, only ask",
            "please dont put dark the screen again",
            "i said dont log me out",
            "no, not the brightness",
            "never mind the volume, leave it",
            "the caps lock thing, leave it",
            "i changed my mind, keep the theme",
            "keep this window floating",
            "the wifi can stay on",
            "i do not want to log out",
            "i was only asking about the restart",
            "the volume is ok dont turn it down",
            "ignore the theme, i like it",
        ] {
            assert_eq!(stays(maybe), Some(Stays::Maybe), "{maybe}");
        }
        for no in [
            "leave the screen on",
            "keep wifi on but turn bluetooth off",
            "leave the music playing and dim the screen",
            "never mind the bar, hide the dock",
            "don't mute it, pause it",
            "don't let the screen turn off",
            "don't show me popups",
            "i don't want to see the bar",
            "leave full screen",
            "keep the bar on top",
            "leave it on and turn it up",
            "turn the wifi off",
            "the wifi should be on",
            "the screen should stay on",
            "not the wifi, the bluetooth off",
            "skip the song",
            "dont close my game just mute it",
            "remind me to leave the light on",
            "keep the music playing until 6",
            "i like this song, turn it up",
            "should i leave the wifi on?",
        ] {
            assert_eq!(stays(no), None, "{no}");
        }
    }
}

//! What the plan of a card leaves out, in the words of the request.
//!
//! "Put the music on that I played last Friday" only goes on with the music, and
//! "remind me at 6 and again at 7" reminds once. The box names the rest.

use super::{has, one_of, words};
use crate::action::Action;

/// Every word as it was typed, with the plain one beside it.
fn both(request: &str) -> (Vec<&str>, Vec<String>) {
    let typed: Vec<&str> = request.split_whitespace().collect();
    let plain = typed.iter().map(|word| words(word).join(" ")).collect();
    (typed, plain)
}

fn shown(words: &[&str]) -> String {
    words.join(" ").trim_end_matches(['.', '!', '?', ',']).to_string()
}

/// "That I played last Friday" and "from my wedding": which music is meant. Makase
/// goes on with what is loaded and cannot pick any.
fn which_music(request: &str) -> Option<String> {
    const MUSIC: &str = "music song songs tune tunes track tracks album playlist podcast radio video movie film episode audiobook mix stuff something one on";
    // What is loaded is what was on.
    const LOADED: &str = "that which i we he she it was were is had have on off playing played play plays listening heard hearing watching to before just now again stopped stop paused left where from the here please back last";
    let (typed, plain) = both(request);
    if let Some(at) = plain.iter().position(|word| word == "radio") {
        return Some(if at > 0 && one_of(&plain[at - 1], "the my a some") {
            shown(&typed[at - 1..=at])
        } else {
            "radio".into()
        });
    }
    let starts = |at: &usize| {
        let clear = one_of(&plain[*at], "that which who") && plain.get(at + 1).is_some_and(|next| !one_of(next, "music song please one"))
            || one_of(&plain[*at], "i we he she they my from by about with of") && plain[*at - 1] != "on";
        clear && one_of(&plain[*at - 1], MUSIC) && !typed[*at - 1].ends_with([',', '.', ';', '!', '-'])
    };
    let at = (1..plain.len()).find(starts)?;
    // "From the start" says where in it.
    let goes = plain[at..].iter().any(|word| one_of(word, "start beginning top"));
    (!goes && plain[at..].iter().any(|word| !one_of(word, LOADED))).then(|| shown(&typed[at..]))
}

/// "And again at 7" behind a reminder. Each one comes once.
pub fn second_time(request: &str) -> Option<String> {
    let (typed, plain) = both(request);
    if !has(&plain, "remind reminder reminders timer alarm wake") {
        return None;
    }
    let number = |at: usize| {
        plain
            .get(at)
            .is_some_and(|word| word.starts_with(|c: char| c.is_ascii_digit()) || one_of(word, "noon midnight half quarter one two three five ten"))
    };
    let is_time =
        |at: usize| plain.get(at).is_some_and(|word| one_of(word, "at in")) && (number(at + 1) || one_of(plain.get(at + 1).map_or("", |word| word), "a an") && number(at + 2));
    let at = (1..plain.len()).find(|at| {
        let skipped = plain[at + 1..].iter().take_while(|word| one_of(word, "again then once more another one also")).count();
        plain[*at] == "and" && is_time(at + 1 + skipped) && (skipped > 0 || plain[..*at].iter().any(|word| one_of(word, "at in")))
    })?;
    Some(shown(&typed[at..]))
}

/// The model makes two reminders of "at 9 and then again at 10", and took the 10
/// for minutes.
pub fn reminds_again(request: &str, actions: &[Action]) -> bool {
    actions.len() > 1 && actions.iter().all(crate::request::is_reminder) && second_time(request).is_some_and(|left| left.contains("again"))
}

/// "Side by side" and "on the left", for a plan that opens a panel. A panel lies
/// on top and takes no place beside a window.
fn beside(request: &str, detail: &str) -> Option<String> {
    const PANELS: &str = "toggle omarchy.";
    const PLACES: &[&str] = &[
        "side by side",
        "next to each other",
        "next to it",
        "beside each other",
        "beside it",
        "on the left",
        "on the right",
        "half and half",
    ];
    let small = request.to_lowercase();
    let place = PLACES.iter().find(|place| small.contains(*place))?;
    detail.contains(PANELS).then(|| (*place).to_string())
}

/// What the plan of `card`, which runs what `detail` says, leaves out.
pub fn left_by(request: &str, card: Option<&str>, detail: &str) -> Option<String> {
    let music = || which_music(request).filter(|_| card == Some("media.play"));
    // "At 3 to call mum and at 5 to eat" has both in its plan.
    second_time(request)
        .filter(|_| detail.matches("omarchy reminder ").count() == 1)
        .or_else(music)
        .or_else(|| beside(request, detail))
}

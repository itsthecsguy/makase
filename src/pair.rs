//! Two things that should stand beside each other: "browser on the left and
//! notes on the right", "Zoom and my notes side by side".
//!
//! Only the two names are found here. What they are, and whether they are open
//! already, is for the reader.

use crate::hints::{close_edge, open_edge};

/// In the order they should stand from left to right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub left: String,
    pub right: String,
    /// The sides are two screens, and not the halves of one.
    pub on_screens: bool,
}

/// What may stand before the two names.
const LEAD: &[&str] = &[
    "i", "id", "we", "want", "need", "would", "like", "love", "to", "can", "could", "you", "may", "please", "pls", "have", "see", "put", "show", "me", "give", "get", "let",
    "lets", "open", "up", "arrange", "place", "set", "tile", "move", "line", "snap", "launch", "start", "both", "then", "now", "ok", "okay", "so", "hey", "and",
];
/// What ties a name to its side.
const TIE: &[&str] = &[
    "on", "to", "in", "at", "onto", "take", "takes", "fill", "fills", "use", "uses", "goes", "go", "should", "be", "is", "over", "the", "my", "one", "upper", "hand", "far",
];
/// What may stand behind a side.
const BEHIND: &[&str] = &[
    "side", "half", "hand", "of", "the", "my", "screen", "monitor", "display", "part", "please", "pls", "one", "now", "thanks",
];
const ARTICLES: &[&str] = &["the", "my", "a", "an", "our", "some", "both"];
const JOINS: &[&str] = &["and", ",", "with", "then", "n", "plus", "but", "while"];
/// No name has one of these in it.
const NO_NAME: &[&str] = &[
    "it", "this", "that", "them", "these", "those", "window", "windows", "not", "dont", "no", "if", "when", "every", "always", "swap", "switch", "close", "left", "right", "side",
    "make", "move", "turn", "put", "open", "bar", "dock", "split", "what", "which", "where", "how", "is", "are", "focus", "volume", "sound",
];
const TOGETHER: &[&[&str]] = &[
    &["side", "by", "side"],
    &["next", "to", "each", "other"],
    &["beside", "each", "other"],
    &["next", "to", "one", "another"],
    &["next", "to", "eachother"],
    &["at", "the", "same", "time"],
    &["at", "once"],
    &["together"],
    &["on", "one", "screen"],
    &["on", "the", "same", "screen"],
    &["on", "screen"],
    &["on", "the", "screen"],
    &["on", "my", "screen"],
    &["in", "split", "screen"],
    &["in", "split", "view"],
    &["half", "and", "half"],
];
/// "Split the screen with Firefox on the left and my notes on the right".
const SPLITS: &[&[&str]] = &[
    &["split", "the", "screen"],
    &["split", "my", "screen"],
    &["split", "screen"],
    &["split", "view"],
    &["share", "the", "screen"],
    &["divide", "the", "screen"],
];
/// "Next to it" and the like, behind the second of two things.
const BY_IT: &[&[&str]] = &[
    &["next", "to", "it"],
    &["next", "to", "that"],
    &["beside", "it"],
    &["alongside", "it"],
    &["alongside"],
    &["to", "the", "right", "of", "it"],
    &["on", "the", "right", "of", "it"],
];

fn words(request: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in request.split_whitespace() {
        // "Side-by-side" is three words.
        let bare = close_edge(open_edge(word)).to_lowercase().replace(['\'', '\u{2019}'], "");
        if bare == "side-by-side" {
            out.extend(["side", "by", "side"].map(String::from));
        } else if bare.chars().any(char::is_alphanumeric) {
            out.push(bare);
        } else {
            out.push(if word == "&" || word == "+" { "and".into() } else { ",".into() });
        }
        if word.ends_with([',', ';', '.']) {
            out.push(",".into());
        }
    }
    out
}

fn is(list: &[&str], word: &str) -> bool {
    list.contains(&word)
}

/// The words of a name, without what stands around it. `None` if it is none.
fn name(words: &[String]) -> Option<String> {
    let from = words.iter().position(|word| !is(ARTICLES, word) && !is(JOINS, word))?;
    let to = words.iter().rposition(|word| !is(JOINS, word))?;
    let name = &words[from..=to];
    let name = (name.len() <= 4 && !name.iter().any(|word| is(NO_NAME, word) || is(JOINS, word))).then(|| name.join(" "))?;
    // The panel with the calendar lies over the windows. It has no side to be on.
    Some(if ["calendar", "calender"].contains(&name.as_str()) {
        "google calendar".into()
    } else {
        name
    })
}

/// Where the request names a side, as the words it takes with what ties it to a
/// name. True is for the left.
fn sides(words: &[String]) -> Vec<(usize, usize, bool)> {
    let mut found: Vec<(usize, usize, bool)> = Vec::new();
    for at in 0..words.len() {
        let is_left = match words[at].as_str() {
            "left" => true,
            "right" => false,
            // "News on one side and my letter on the other".
            "one" if words.get(at + 1).is_some_and(|next| ["side", "half"].contains(&next.as_str())) => true,
            "other" if found.len() == 1 && at > 0 && words[at - 1] == "the" => false,
            _ => continue,
        };
        let from = (0..at).rev().take_while(|before| is(TIE, &words[*before])).last().unwrap_or(at);
        let to = (at + 1..words.len()).take_while(|after| is(BEHIND, &words[*after])).last().unwrap_or(at);
        // "On the left my notes": the word belongs to the name.
        let to = if to + 1 < words.len() && to > at && is(ARTICLES, &words[to]) { to - 1 } else { to };
        found.push((from, to + 1, is_left));
    }
    found
}

/// The two things, if the request is about two and says that they go side by side.
pub fn of(request: &str) -> Option<Pair> {
    const MOST: usize = 24;
    let all = words(request);
    let from = all.iter().position(|word| !is(LEAD, word) && word != ",")?;
    let all = &all[from..];
    if all.len() > MOST {
        return None;
    }
    let starts = |all: &[String], words: &[&str]| all.len() > words.len() && all.iter().zip(words).all(|(one, other)| one == other);
    let split = SPLITS.iter().find(|split| starts(all, split)).map(|split| split.len());
    let all = split.map_or(all, |at| &all[at + usize::from(["with", "between", "into", "for", ","].contains(&all[at].as_str()))..]);
    // "The left half of the screen" is none.
    let is_screen = |two: &[String]| ["left", "right", "hand"].contains(&two[0].as_str()) && ["screen", "monitor", "display"].contains(&two[1].as_str());
    let on_screens = all.windows(2).any(is_screen);
    let pair = |first: &[String], other: &[String]| {
        let left = name(first)?;
        let right = name(other)?;
        // "The videos folder and the pictures one".
        let right = match (right.strip_suffix(" one"), left.rsplit_once(' ')) {
            (Some(what), Some((_, kind))) => format!("{what} {kind}"),
            _ => right,
        };
        (left != right).then_some(Pair { left, right, on_screens })
    };
    if let [(a, b, is_left), (c, d, other)] = sides(all)[..] {
        if is_left == other || b > c {
            return None;
        }
        // The side stands behind each name, or in front of each.
        let found = if a > 0 && d == all.len() {
            pair(&all[..a], &all[b..c])
        } else if a == 0 && d < all.len() {
            pair(&all[b..c], &all[d..])
        } else {
            None
        }?;
        return Some(if is_left {
            found
        } else {
            Pair {
                left: found.right,
                right: found.left,
                on_screens,
            }
        });
    }
    // "Obsidian to the left of Firefox".
    if let Some(at) = all
        .windows(4)
        .position(|four| ["to", "on"].contains(&four[0].as_str()) && four[1] == "the" && ["left", "right"].contains(&four[2].as_str()) && four[3] == "of")
    {
        let (one, other) = (&all[..at], &all[at + 4..]);
        return if all[at + 2] == "left" { pair(one, other) } else { pair(other, one) };
    }
    // "Get Firefox up and put my notes next to it".
    let by_it = BY_IT
        .iter()
        .find(|end| all.len() > end.len() && all.iter().rev().zip(end.iter().rev()).all(|(one, other)| one == other));
    if let Some(end) = by_it {
        let names = &all[..all.len() - end.len()];
        let at = names.iter().position(|word| is(JOINS, word))?;
        let first = names[..at].iter().rposition(|word| word != "up").map_or(&names[..0], |last| &names[..=last]);
        let other = names[at..]
            .iter()
            .position(|word| !is(JOINS, word) && !is(LEAD, word))
            .map_or(&names[..0], |next| &names[at + next..]);
        return pair(first, other);
    }
    let all: Vec<String> = all.iter().filter(|word| !["please", "pls", "both"].contains(&word.as_str())).cloned().collect();
    let end = TOGETHER
        .iter()
        .find(|end| all.len() > end.len() && all.iter().rev().zip(end.iter().rev()).all(|(one, other)| one == other));
    if end.is_some() || split.is_some() {
        let names = &all[..all.len() - end.map_or(0, |end| end.len())];
        let at = names.iter().position(|word| is(JOINS, word))?;
        return pair(&names[..at], &names[at + 1..]);
    }
    // "Discord next to Spotify", and "side by side Firefox and my notes".
    if let Some(at) = all.windows(2).position(|two| two[0] == "next" && two[1] == "to") {
        return pair(&all[..at], &all[at + 2..]);
    }
    if let Some(at) = all.iter().position(|word| ["beside", "alongside"].contains(&word.as_str())) {
        return pair(&all[..at], &all[at + 1..]);
    }
    let start = TOGETHER[0];
    if all.len() > start.len() && all.iter().zip(start).all(|(one, other)| one == other) {
        let names = &all[start.len()..];
        let at = names.iter().position(|word| is(JOINS, word))?;
        return pair(&names[..at], &names[at + 1..]);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_names_and_their_sides_are_found() {
        for (request, left, right) in [
            ("browser left notes right", "browser", "notes"),
            ("docs on the left youtube on the right", "docs", "youtube"),
            ("I want the email on the left and the calendar on the right", "email", "google calendar"),
            ("put my notes on the right half, and firefox on the left half of the screen please", "firefox", "notes"),
            ("Could I have the news on one side and my letter on the other", "news", "letter"),
            ("on the left the terminal and on the right my browser", "terminal", "browser"),
            ("have firefox on one half and obsidian on the other half", "firefox", "obsidian"),
            ("left spotify, right obsidian", "spotify", "obsidian"),
            ("put zoom and the notes side by side", "zoom", "notes"),
            ("spotify and discord next to each other", "spotify", "discord"),
            ("open the videos folder and the pictures one next to each other", "videos folder", "pictures folder"),
            ("firefox next to obsidian", "firefox", "obsidian"),
            ("side by side firefox & obsidian", "firefox", "obsidian"),
            ("get firefox up and put my notes next to it", "firefox", "notes"),
            ("open spotify, and have discord beside it", "spotify", "discord"),
            ("split the screen with spotify on the left and discord on the right", "spotify", "discord"),
            ("split the screen between firefox and my notes", "firefox", "notes"),
            ("i want firefox and obsidian on the same screen", "firefox", "obsidian"),
            ("put obsidian to the left of firefox", "obsidian", "firefox"),
            ("firefox on the right of obsidian", "obsidian", "firefox"),
            ("put calendar and mail side by side", "google calendar", "mail"),
            ("firefox to the left screen, obsidian to the right", "firefox", "obsidian"),
        ] {
            let pair = Pair {
                left: left.into(),
                right: right.into(),
                on_screens: request.contains("left screen"),
            };
            assert_eq!(of(request), Some(pair), "{request}");
        }
    }

    #[test]
    fn nothing_else_is_a_pair() {
        for request in [
            "move this to the left",
            "put them side by side",
            "put this on the left and spotify on the right",
            "bar on the left and dock on the right",
            "don't put firefox and spotify side by side",
            "swap the left and the right window",
            "firefox on the left",
            "the windows side by side",
            "put firefox, spotify and obsidian side by side",
            "focus the window next to this one",
            "left and right",
            "split the screen",
            "split the screen between these two",
            "make this window take the left half",
            "put this next to it",
            "put this to the left of firefox",
        ] {
            assert_eq!(of(request), None, "{request}");
        }
    }
}

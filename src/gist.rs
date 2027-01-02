//! What a request about windows comes to when no phrase fits it.
//!
//! People have more ways to ask for a window than anybody can write down. So
//! here the order of the words does not count. Each card in `data/gists.tsv` has
//! groups of words,
//! and a request needs one of every group. And every other word has to be one
//! that changes nothing, such as "please", or one that belongs to the card. With
//! a single word left over there is no reading, and the model gets the request.
//!
//! A question, a condition and a "don't" are words left over like any other.

use crate::cards::{self, Evidence, Here, Reading, Slot, Value};
use crate::reader;
use crate::slot::{self, Took};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// The words for each card. The file says how it is written.
const GISTS: &str = include_str!("data/gists.tsv");

/// Which window a request has to name.
#[derive(Debug, Clone, Copy, PartialEq)]
enum About {
    /// This one, or an app by its name.
    One,
    /// The same, and it may also be left out.
    Any,
    /// None, as the card is about no single window.
    Nobody,
}

/// Words that do the same. One of them may be several words.
type Group = Vec<Vec<&'static str>>;

#[derive(Debug)]
struct Gist {
    card: &'static str,
    /// The card for the window of an app.
    of_app: Option<&'static str>,
    about: About,
    /// One of each has to be there.
    needs: Vec<Group>,
    /// And these may be.
    may: Group,
}

#[derive(Debug, Default)]
struct All {
    gists: Vec<Gist>,
    /// Words that change nothing.
    plain: Group,
    /// Words for the window in use.
    this: Group,
    /// A request that starts like this asks something, or has a condition.
    asks: Group,
    /// Every word above and of every card. None of them names an app.
    ours: HashSet<&'static str>,
}

fn all() -> &'static All {
    static ALL: OnceLock<All> = OnceLock::new();
    ALL.get_or_init(|| load(GISTS).unwrap_or_default())
}

/// The tests fail for a line that cannot be read.
fn load(text: &'static str) -> Result<All, String> {
    let mut lists: HashMap<&str, Group> = HashMap::new();
    let mut gists = Vec::new();
    for line in text.lines().filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let group = |words: &'static str| -> Result<Group, String> {
            let mut group = Group::new();
            for word in words.split('|').map(str::trim).filter(|word| !word.is_empty()) {
                match word.strip_prefix('<').and_then(|word| word.strip_suffix('>')) {
                    Some(name) => group.extend(lists.get(name).ok_or(format!("no list {name}: {line}"))?.iter().cloned()),
                    None => group.push(word.split(' ').collect()),
                }
            }
            Ok(group)
        };
        match line.split('\t').collect::<Vec<_>>()[..] {
            [name, "list", words] => {
                let words = group(words)?;
                lists.insert(name, words);
            }
            [card, of_app, about, needs, may] => gists.push(Gist {
                card,
                of_app: Some(of_app).filter(|card| *card != "-"),
                about: match about {
                    "one" => About::One,
                    "any" => About::Any,
                    "none" => About::Nobody,
                    _ => return Err(format!("no such window: {line}")),
                },
                needs: needs.split(';').map(group).collect::<Result<_, _>>()?,
                may: group(may)?,
            }),
            _ => return Err(format!("needs three columns or five: {line}")),
        }
    }
    let mut take = |name: &str| lists.remove(name).ok_or(format!("no list {name}"));
    let (plain, this, asks) = (take("plain")?, take("this")?, take("asks")?);
    let groups = gists.iter().flat_map(|gist| gist.needs.iter().chain([&gist.may])).chain([&plain, &this]);
    let ours = groups.flatten().flatten().copied().collect();
    Ok(All { gists, plain, this, asks, ours })
}

/// A word as it is compared, in small letters and without its dashes and
/// apostrophes. "One" stays a word, as "this one" is no number.
fn plain(word: &str) -> String {
    word.to_lowercase().replace(['-', '\'', '\u{2019}'], "")
}

/// True for the group that stands for a number.
fn is_number(group: &Group) -> bool {
    matches!(&group[..], [word] if word[..] == ["#"])
}

/// "More big" as "bigger". People who learn English say it with two words.
fn in_one_word(words: &[String]) -> Vec<String> {
    const ONE: &[(&[&str], &str, &str)] = &[
        (&["big", "large", "bigger", "larger", "huge"], "bigger", "smaller"),
        (&["small", "little", "tiny", "smaller"], "smaller", "bigger"),
        (&["wide", "broad", "wider"], "wider", "narrower"),
        (&["narrow", "thin", "narrower", "slim"], "narrower", "wider"),
        (&["tall", "high", "taller", "higher"], "taller", "shorter"),
        (&["short", "low", "shorter"], "shorter", "taller"),
    ];
    let mut out: Vec<String> = Vec::new();
    for word in words {
        let one = ONE.iter().find(|(words, ..)| words.contains(&word.as_str()));
        match (out.last().map(String::as_str), one) {
            (Some("more"), Some((_, more, _))) => *out.last_mut().unwrap() = (*more).into(),
            (Some("less"), Some((_, _, less))) => *out.last_mut().unwrap() = (*less).into(),
            _ => out.push(word.clone()),
        }
    }
    out
}

/// What says that the person goes along, as in "take this with me to workspace 4".
const ALONG: &[&str] = &[
    "along with me",
    "together with me",
    "with me",
    "come along",
    "come with it",
    "come with me",
    "come too",
    "go with it",
    "go along",
    "go there with it",
    "follow it",
    "follow along",
    "follow there",
    "take me along",
    "take me too",
    "take me with it",
    "bring me along",
];

/// The words without those, and whether they were there. "Bring this along to
/// workspace 5" says it too, and "send this along" does not.
fn without_along<'a>(words: &[&'a str]) -> (Vec<&'a str>, bool) {
    let found = ALONG.iter().filter_map(|said| {
        let said: Vec<&str> = said.split(' ').collect();
        let at = places(&said, words).next()?;
        Some((at, said.len()))
    });
    // "Come with me" has "with me" in it.
    let found = found.max_by_key(|(_, long)| *long);
    let brings = || words.first().is_some_and(|word| ["bring", "take", "carry"].contains(word));
    let found = found.or_else(|| words.iter().position(|word| *word == "along").filter(|_| brings()).map(|at| (at, 1)));
    let Some((at, long)) = found else { return (words.to_vec(), false) };
    // "And" went with them.
    let from = if at > 0 && ["and", "then"].contains(&words[at - 1]) { at - 1 } else { at };
    ([&words[..from], &words[at + long..]].concat(), true)
}

/// The same with a step behind it that goes where the window went.
fn and_go(moved: Reading, here: &Here) -> Option<Reading> {
    let (card, values) = match moved.card?.id {
        "window.to_ws" | "app.to_ws" => ("ws.go", moved.values.last().cloned().into_iter().collect()),
        "window.to_screen" | "app.to_screen" => ("screen.next", Vec::new()),
        _ => return None,
    };
    let go = cards::act(cards::find(card)?, values, Evidence::Likely, here).ok()?;
    Some(Reading {
        card: None,
        values: Vec::new(),
        actions: [moved.actions, go.actions].concat(),
        title: format!("{}\n{}", moved.title, go.title),
        done: format!("{} {}", moved.done, go.done),
        evidence: Evidence::Likely,
    })
}

/// A card and the values for its slots.
type Meant = (&'static str, Vec<Value>);

/// The card that is meant, if the whole request is about a window.
pub fn read(words: &[&str], here: &Here) -> Option<Reading> {
    /// Nobody needs more words for one of these.
    const MOST: usize = 16;
    let words: Vec<String> = in_one_word(&words.iter().map(|word| plain(word)).collect::<Vec<_>>());
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let (mut words, goes_along) = without_along(&words);
    if goes_along {
        // The rest may be an order that a phrase reads, such as "send this to 4".
        return match reader::read(&words.join(" "), here) {
            cards::Read::One(moved) => and_go(moved, here),
            _ => None,
        };
    }
    // "Put it right here" names no side.
    let is_side = |at: usize| words[at] != "right" || !words.get(at + 1).is_some_and(|next| NO_SIDE.contains(next));
    let sides: Vec<bool> = (0..words.len()).map(is_side).collect();
    let mut side = sides.iter();
    words.retain(|_| *side.next().unwrap_or(&true));
    let all = all();
    if words.is_empty() || words.len() > MOST || all.asks.iter().any(|word| words.starts_with(word)) || is_about_a_screen(&words) {
        return None;
    }
    let (app, rest) = app_in(&words, here)?;
    if app.is_some() && reader::is_a_thing(&words) {
        return None;
    }
    let has_this = all.this.iter().any(|word| places(word, &rest).next().is_some());
    // How many words the best one needs, and what it is. Two that need as many
    // leave it open which one is meant.
    let mut best: Option<(usize, Option<Meant>)> = None;
    for gist in &all.gists {
        let card = match (&app, gist.about) {
            (Some(_), About::Nobody) => continue,
            (Some(_), _) => match gist.of_app {
                Some(card) => card,
                None => continue,
            },
            (None, About::One) if !has_this => continue,
            (None, _) => gist.card,
        };
        let Some((needs, number)) = covers(gist, &rest, here) else { continue };
        let values = || app.iter().cloned().chain(number).collect();
        best = match best {
            Some((most, other)) if most == needs => Some((most, other.filter(|(other, _)| *other == card))),
            Some((most, other)) if most > needs => Some((most, other)),
            _ => Some((needs, Some((card, values())))),
        };
    }
    let (card, values) = best?.1?;
    cards::act(cards::find(card)?, values, Evidence::Likely, here).ok()
}

/// The words that "right" makes stronger when they come after it.
const NO_SIDE: &[&str] = &["here", "there", "now", "away", "up", "down", "back", "off", "out", "in", "on"];

/// True for "make this screen bigger", which is about no window.
fn is_about_a_screen(words: &[&str]) -> bool {
    words
        .windows(2)
        .any(|pair| ["this", "that"].contains(&pair[0]) && ["screen", "display", "monitor"].contains(&pair[1]))
}

/// The app that is named, and the words with a gap where its name was. `None`
/// with two of them, as then it is not clear which one is meant.
fn app_in<'a>(words: &[&'a str], here: &Here) -> Option<(Option<Value>, Vec<&'a str>)> {
    let ours = &all().ours;
    let mut rest = words.to_vec();
    let mut app = None;
    for long in (1..=3).rev() {
        for from in 0..(words.len() + 1).saturating_sub(long) {
            let name = &rest[from..from + long];
            if name.iter().any(|word| word.is_empty() || ours.contains(word)) {
                continue;
            }
            if let Took::Yes(value) = slot::take(Slot::App, name, here) {
                if app.replace(value).is_some() {
                    return None;
                }
                rest[from..from + long].fill("");
            }
        }
    }
    Some((app, rest))
}

/// Where these words stand in the request.
fn places<'a>(said: &'a [&str], words: &'a [&str]) -> impl Iterator<Item = usize> + 'a {
    (0..(words.len() + 1).saturating_sub(said.len())).filter(|from| words[*from..].starts_with(said))
}

/// How many words the groups of a card take, and the number if there should be one.
/// `None` when a word is left over or one is missing.
fn covers(gist: &Gist, words: &[&str], here: &Here) -> Option<(usize, Option<Value>)> {
    let mut left: Vec<bool> = words.iter().map(|word| !word.is_empty()).collect();
    let mut number = None;
    let mark = |group: &Group, left: &mut [bool]| {
        let mut found = false;
        for said in group {
            for from in places(said, words) {
                left[from..from + said.len()].fill(false);
                found = true;
            }
        }
        found
    };
    for group in &gist.needs {
        if is_number(group) {
            let value = |word: &str| match slot::take(Slot::Number { min: 1, max: 10 }, &[word], here) {
                Took::Yes(value) => Some(value),
                _ => None,
            };
            let mut all: Vec<(usize, Value)> = words.iter().enumerate().filter_map(|(at, word)| Some((at, value(word)?))).collect();
            // In "move this one to workspace 4" the first is none.
            if all.len() > 1 {
                all.retain(|(at, _)| words[*at] != "one");
            }
            let [(at, value)] = &all[..] else { return None };
            left[*at] = false;
            number = Some(value.clone());
        } else if !mark(group, &mut left) {
            return None;
        }
    }
    let needs = left.iter().zip(words).filter(|(left, word)| !**left && !word.is_empty()).count();
    mark(&gist.may, &mut left);
    mark(&all().plain, &mut left);
    if gist.about != About::Nobody {
        mark(&all().this, &mut left);
    }
    (!left.contains(&true)).then_some((needs, number))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;

    /// The card for each of these, or a dash for none.
    fn cards_of(wanted: &[(&str, &str)]) {
        let kit = Kit::new();
        for (request, wanted) in wanted {
            let reading = read(&request.split(' ').collect::<Vec<_>>(), &kit.here());
            let card = reading.as_ref().and_then(|reading| reading.card).map_or("-", |card| card.id);
            assert_eq!(card, *wanted, "{request}");
            assert!(reading.is_none_or(|reading| reading.evidence == Evidence::Likely), "{request}");
        }
    }

    #[test]
    fn every_line_of_the_file_is_read_and_names_cards_that_are_there() {
        let all = load(GISTS).unwrap();
        assert!(all.gists.len() > 40);
        for gist in &all.gists {
            for card in [Some(gist.card), gist.of_app].into_iter().flatten() {
                assert!(cards::find(card).is_some(), "{card}");
            }
            assert!(gist.needs.iter().all(|group| !group.is_empty()), "{}", gist.card);
            assert!(
                gist.about == About::One || gist.needs.len() > 1 || !gist.needs[0].iter().any(|word| word.len() == 1 && word[0].len() < 4),
                "{}",
                gist.card
            );
        }
    }

    #[test]
    fn a_request_about_a_window_is_read_in_any_order_of_words() {
        cards_of(&[
            ("i'd like this on the tv please", "window.to_screen"),
            ("this needs to be on the big monitor", "window.to_screen"),
            ("i want this one to live on desktop 4", "window.to_ws"),
            ("on desktop 4 is where i want to go", "-"),
            ("desktop 4 show me", "ws.go"),
            ("fullscreen off please", "window.unfull"),
            ("get me out of this full screen thing", "window.unfull"),
            ("windows should be one above the other", "window.stacked"),
            ("turn the windows so they're stacked", "window.stacked"),
            ("this should always be above the rest", "window.pin"),
            ("it keeps staying on top stop that", "window.unpin"),
            ("this thing locked up on me", "window.kill"),
            ("this window is tiny", "window.bigger"),
            ("can you make this tiny", "window.smaller"),
            ("shrink the height of this", "window.shorter"),
            ("resize this window to be bigger", "window.bigger"),
            ("esc full screen", "window.unfull"),
            ("make the window more big", "window.bigger"),
            ("less wide this window please", "window.narrower"),
            ("window in all the screen", "window.max"),
            ("i want this always over the others", "window.pin"),
            ("this should follow me on every workspace", "window.pin"),
            ("increase the size of the window", "window.bigger"),
            ("two windows at the same time", "window.beside"),
            ("change the order of the windows", "window.swap"),
            ("pass this to the other monitor", "window.to_screen"),
        ]);
    }

    #[test]
    fn who_goes_along_gets_there_too() {
        let kit = Kit::new();
        let title = |request: &str| read(&request.split(' ').collect::<Vec<_>>(), &kit.here()).map(|reading| reading.title);
        for request in [
            "take this window with me to 4",
            "move this and go with it to workspace 4",
            "bring this along to workspace 4",
        ] {
            assert_eq!(title(request).as_deref(), Some("Move this window to workspace 4\nGo to workspace 4"), "{request}");
        }
        assert_eq!(title("send this along to workspace 4").as_deref(), Some("Move this window to workspace 4"));
        assert_eq!(title("close this with me"), None);
    }

    #[test]
    fn a_word_about_something_else_leaves_it_to_the_others() {
        cards_of(&[
            ("close the one on the left", "-"),
            ("put it right here", "-"),
            ("bring this right up", "-"),
            ("make this screen bigger", "-"),
            ("this monitor should be on the right", "-"),
            ("make this my main screen", "-"),
            ("switch the main screen to the tv", "-"),
            ("swap the left and right screen", "-"),
            ("make the left window wider", "-"),
            ("shut this down please", "-"),
            ("go to the top of this window", "-"),
            ("make this visible", "-"),
            ("drag this here", "-"),
            ("make the cursor bigger", "-"),
            ("close this document", "-"),
            ("make the text in this window bigger", "-"),
            ("put this picture on the other screen", "-"),
            ("put the bar on the other screen", "-"),
            ("is this window on top", "-"),
            ("if this window is frozen close it", "-"),
            ("every window should be full screen", "-"),
            ("clean up my desktop", "-"),
            ("make the left screen the main one", "-"),
            ("close the full screen app", "-"),
            ("put that dock on the left", "-"),
            ("this window is not full screen", "-"),
            ("this does not stay on top", "-"),
            ("make it bigger and smaller", "-"),
            ("make the text more big", "-"),
            ("increase it", "-"),
            ("switch it up", "-"),
            ("i want to hide this", "window.min"),
            ("", "-"),
        ]);
    }
}

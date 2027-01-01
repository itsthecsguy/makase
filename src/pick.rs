//! The second form of the prompt: five cards with numbers, and the model picks
//! one. It is for a request that no phrase fits and that the first form has no
//! sure plan for.
//!
//! ```text
//! Pick.
//! 1 Turn the night light on
//! 2 Go to {app}
//! > blue light is killing my eyes
//! ```
//!
//! The reply is a number, a number and a value copied from the request, or
//! `none`. `tests/fixtures/pick.json` pins the form, and `train/pick/form.json`
//! is the same file. A pick is never more than a guess, see `answer::Desk`.

use crate::action::Action;
use crate::alike::Alike;
use crate::apps::Shelf;
use crate::cards::{self, Card, Evidence, Here, Slot, Value};
use crate::lists::{self, Sources};
use crate::model::{self, Model, Timing};
use crate::reader::words_of;
use crate::slot::{self, Took};
use crate::system::{Paths, RealSystem};
use crate::{cover, grammar, phrase, prompt, request};
use serde_json::json;
use std::time::Instant;

/// How many cards the model picks from.
pub const LISTED: usize = 5;
/// How many cards `alike` gives for that. A card whose slot nothing in the
/// request fills is left out, so it has to give more than are listed.
pub const NEAR: usize = 20;
/// Below this chance for the number there is no pick, as another title may be as
/// likely.
///
/// Chosen on half `a` of `tests/everyday/dev.tsv` with the first model that
/// knows the form. Today's phrases were written with half `a` in hand and leave
/// nothing there for a pick to add. With the phrases from before that, and of
/// its 300 requests:
///
/// | Limit | Right that were not | Wrong that were not |
/// |---|---|---|
/// | 0.40 | 10 | 1 |
/// | 0.50 | 9 | 0 |
/// | 0.60 | 7 | 0 |
/// | 0.70 | 5 | 0 |
///
/// Another model needs another look at it. The table is from before a pick also
/// had to be sure of its value and `is_unwanted` looked for a "not".
const SURE: f32 = 0.50;
/// The longest value with a name, in words.
const LONGEST_NAME: usize = 8;
/// What stands for the value once it is taken out of a request. It says nothing
/// of a time or a "not", which the value may: "search for never let me go".
const SOMETHING: &str = "something";

/// What the model picked.
#[derive(Debug)]
pub struct Picked {
    pub card: &'static Card,
    /// Copied from the request and read by `slot::take`, one for each slot.
    pub values: Vec<Value>,
    /// The chance of the first token. Nothing outside asks for it yet.
    #[allow(dead_code)]
    pub sure: f32,
    pub timing: Timing,
    /// The request with `SOMETHING` in place of the value.
    around: String,
}

/// Whether this model knows the form. Its file says so in `makase.pick`, and no
/// file through 0.7.0 does.
pub fn can(model: &Model) -> bool {
    model.picks()
}

/// The card for a request out of the first of `near` that it can fill. `None`
/// when the model picks none, is not sure enough or gives a value that does not
/// fit. `answer::Desk` makes a `Guess` of it.
pub fn pick(request: &str, near: &[&'static Card], model: &Model, here: &Here) -> Result<Option<Picked>, String> {
    with(request, near, &|grammar, text, drafts| model.choose(here.lists, grammar, text, drafts), here)
}

/// The same with anything that gives a reply.
fn with(request: &str, near: &[&'static Card], ask: Ask, here: &Here) -> Result<Option<Picked>, String> {
    let shown = listed(request, near, here);
    if shown.is_empty() {
        return Ok(None);
    }
    match tried(request, &shown, ask, here) {
        Ok(tried) => Ok(tried.picked(here)),
        // A newer request has come in, and nothing is said about this one.
        Err(why) if why == model::STOPPED => Err(why),
        // The first form has an answer, and that one stays.
        Err(_) => Ok(None),
    }
}

/// Words that say what not to do, as `phrase::plain` writes them. "Can't" and
/// "doesn't" are not here. They say what is wrong: "i can't hear a thing".
const NOT: &[&str] = &[
    "dont",
    "not",
    "never",
    "shouldnt",
    "mustnt",
    "avoid",
    "except",
    "no need",
    "stop trying",
    "why did you",
    "why do you",
];

/// A card does its thing, once and now. So none is an answer to "make sure you
/// do not log me out" or to "every monday open my calendar". A right card may go
/// this way too, as in "restart the wifi, not the computer".
fn is_unwanted(picked: &Picked, here: &Here) -> bool {
    let words: Vec<String> = words_of(&picked.around).into_iter().map(phrase::plain).collect();
    let says = |no: &&str| words.windows(no.split(' ').count()).any(|run| run.iter().eq(no.split(' ')));
    let says_not = NOT.iter().any(says) || words.iter().any(|word| request::is_slip(word, NOT));
    // `cover` lets some cards come with a time, and it passes over those that
    // only answer. So all are held against one that is for now.
    let now = Action::Do {
        card: "lock".into(),
        with: Vec::new(),
        on: None,
    };
    let does = match cards::act(picked.card, picked.values.clone(), Evidence::Guess, here) {
        Ok(reading) if !reading.actions.is_empty() => reading.actions,
        _ => vec![now.clone()],
    };
    says_not || cover::left_over(&picked.around, &[now]).when || cover::left_over(&picked.around, &does).not
}

/// A card to show, with the words of the request that could fill its slot.
struct Shown {
    card: &'static Card,
    fill: Option<String>,
}

/// The first few of `near` that the model could pick. A card with a slot is one
/// only if something in the request fits there. "Open {app}" is no answer to a
/// request without an app in it.
fn listed(request: &str, near: &[&'static Card], here: &Here) -> Vec<Shown> {
    let words = words_of(request);
    // Three cards take an app, and a look through all of them takes a while.
    let mut known: Vec<(Slot, Option<String>)> = Vec::new();
    let mut fill = |slot: Slot| match known.iter().find(|(other, _)| *other == slot) {
        Some((_, fill)) => fill.clone(),
        None => {
            let found = fills(slot, &words, here);
            known.push((slot, found.clone()));
            found
        }
    };
    let shown = |card: &&'static Card| match card.slots {
        [] => Some(Shown { card, fill: None }),
        // The form has room for one value, and the title has to say where.
        [(name, slot)] if card.title.contains(&format!("{{{name}}}")) => fill(*slot).map(|words| Shown { card, fill: Some(words) }),
        _ => None,
    };
    near.iter().filter_map(shown).take(LISTED).collect()
}

/// Words around a text to search for. They ask for the search and are no part of
/// what is looked for.
const ASKING: &str = "a about am an and anything at back browser can check clip clips could dig do done find for from get go google i im in info information internet know let lets look me my need net \
     of on online out play please pls read say says search see show site some something tell thanks the to up use video videos want watch web website what with you youtube";

fn is_asking(word: &str) -> bool {
    ASKING.split_whitespace().any(|asks| asks == phrase::plain(word))
}

/// The longest run of words that fits into a slot. For a text it is all but the
/// words that ask for the search.
fn fills(slot: Slot, words: &[&str], here: &Here) -> Option<String> {
    if slot == Slot::Text {
        let is_it = |word: &&str| !is_asking(word);
        let text = &words[words.iter().position(is_it)?..=words.iter().rposition(is_it)?];
        return matches!(slot::take(slot, text, here), Took::Yes(_)).then(|| text.join(" "));
    }
    let runs = (1..=words.len().min(LONGEST_NAME)).rev().flat_map(|long| words.windows(long));
    runs.into_iter().find(|run| matches!(slot::take(slot, run, here), Took::Yes(_))).map(|run| run.join(" "))
}

/// A reply of the model and what it comes to.
struct Tried {
    reply: String,
    timing: Timing,
    choice: Option<Choice>,
}

/// The card and the values a reply stands for.
struct Choice {
    card: &'static Card,
    values: Vec<Value>,
    around: String,
}

impl Tried {
    /// What the model picked, if it was sure enough and the request wants it.
    fn picked(self, here: &Here) -> Option<Picked> {
        let sure = self.timing.first as f32;
        // Half or less for some word of the value, so another may be as likely.
        let holds = self.timing.sureness > 0.5;
        let Choice { card, values, around } = self.choice.filter(|_| sure >= SURE && holds)?;
        let picked = Picked {
            card,
            values,
            sure,
            timing: self.timing,
            around,
        };
        (!is_unwanted(&picked, here)).then_some(picked)
    }
}

/// Asks with a grammar, a text and the replies to expect.
type Ask<'a> = &'a dyn Fn(&str, &str, &str) -> Result<(String, Timing), String>;

fn tried(request: &str, shown: &[Shown], ask: Ask, here: &Here) -> Result<Tried, String> {
    let titles: Vec<&str> = shown.iter().map(|shown| shown.card.title).collect();
    let reply = |(at, shown): (usize, &Shown)| match &shown.fill {
        Some(words) => format!("{} {words}\n", at + 1),
        None => format!("{}\n", at + 1),
    };
    let drafts: String = shown.iter().enumerate().map(reply).collect();
    let (reply, timing) = ask(&grammar::pick(&titles), &prompt::pick(request, &titles), &drafts)?;
    let choice = if timing.ended == 1 { chosen(&reply, request, shown, here) } else { None };
    Ok(Tried { reply, timing, choice })
}

/// What a reply stands for. A value has to be in the request, word for word, and
/// it has to fit.
fn chosen(reply: &str, request: &str, shown: &[Shown], here: &Here) -> Option<Choice> {
    let (number, value) = reply.split_once(' ').map_or((reply, None), |(number, value)| (number, Some(value)));
    let card = shown.get(number.parse::<usize>().ok()?.checked_sub(1)?)?.card;
    let said = words_of(request);
    let (values, around) = match (card.slots, value) {
        ([], None) => (Vec::new(), said),
        ([(_, slot)], Some(value)) => {
            let value = words_of(value);
            let same = |run: &[&str]| run.iter().zip(&value).all(|(a, b)| a.to_lowercase() == b.to_lowercase());
            let at = said.windows(value.len().max(1)).position(|run| !value.is_empty() && same(run))?;
            let (before, after) = (&said[..at], &said[at + value.len()..]);
            // A text takes any words, so it has to have all that is asked for.
            if *slot == Slot::Text && !before.iter().chain(after).all(|word| is_asking(word)) {
                return None;
            }
            match slot::take(*slot, &value, here) {
                Took::Yes(value) => (vec![value], [before, &[SOMETHING], after].concat()),
                _ => return None,
            }
        }
        _ => return None,
    };
    Some(Choice {
        card,
        values,
        around: around.join(" "),
    })
}

/// `makase pick <file>`: for each line with a `request`, the cards in front of
/// the model and what it picks. `near` in a line names other cards to show. It
/// is for measuring, as `makase eval` is, and it reads this desktop, because
/// a value has to be something that is here. `card` is there when a reply
/// leads to one. `picked` says whether it stands, as the model may be unsure of
/// it or the request may not want it.
pub fn run(file: &str) -> Result<(), String> {
    #[derive(serde::Deserialize)]
    struct Case {
        request: String,
        #[serde(default)]
        near: Vec<String>,
    }
    let text = std::fs::read_to_string(file).map_err(|why| format!("could not read {file}: {why}"))?;
    let paths = Paths::from_env()?;
    let model = Model::open(Some(&paths))?;
    if !can(&model) {
        return Err("this model was not trained to pick a card".into());
    }
    let lists::Read { catalog, lists, .. } = lists::read(&RealSystem, &paths, &Sources::from_env(&paths))?;
    let (alike, apps) = (Alike::load(), Shelf::read(&paths));
    let here = Here {
        lists: &lists,
        catalog: &catalog,
        apps: &apps,
        sys: &RealSystem,
        paths: &paths,
    };
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let case: Case = serde_json::from_str(line).map_err(|why| format!("bad line in {file}: {why}"))?;
        let request = prompt::request(&case.request);
        let start = Instant::now();
        let near = match &case.near[..] {
            [] => alike.nearest(&request),
            ids => ids.iter().map(|id| cards::find(id).ok_or(format!("there is no card `{id}`"))).collect::<Result<_, _>>()?,
        };
        let shown = listed(&request, &near, &here);
        let list_ms = start.elapsed().as_secs_f64() * 1000.0;
        let ask = |grammar: &str, text: &str, drafts: &str| model.choose(&lists, grammar, text, drafts);
        let tried = tried(&request, &shown, &ask, &here)?;
        let Tried { reply, timing, choice } = &tried;
        let mut line = json!({
            "request": request,
            "shown": shown.iter().map(|shown| shown.card.id).collect::<Vec<_>>(),
            "reply": reply,
            "sure": timing.first,
            "least_sure": timing.sureness,
            "card": choice.as_ref().map(|choice| choice.card.id),
            "values": choice.as_ref().map(|choice| &choice.values),
            "list_ms": list_ms,
            "prompt_tokens": timing.prompt_tokens,
            "cached_tokens": timing.cached_tokens,
            "prompt_ms": timing.prompt_ms,
            "decode_ms": timing.decode_ms,
            "steps": timing.steps,
            "threads": timing.threads,
        });
        line["picked"] = tried.picked(&here).is_some().into();
        println!("{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::App;
    use crate::cards::tests::Kit;
    use std::cell::RefCell;

    fn kit() -> Kit {
        let app = |id: &str, name: &str| App {
            id: id.into(),
            name: name.into(),
            exec: id.into(),
            class: None,
            web: None,
            own: false,
        };
        Kit {
            apps: Shelf::of(vec![app("firefox.desktop", "Firefox"), app("blue.desktop", "Blue Light Lab")]),
            ..Kit::new()
        }
    }

    fn cards_of(ids: &[&str]) -> Vec<&'static Card> {
        ids.iter().map(|id| cards::find(id).unwrap()).collect()
    }

    /// A model that gives one reply and is this sure of its first token.
    fn says(reply: &str, first: f64) -> Result<(String, Timing), String> {
        let timing = Timing {
            first,
            sureness: first,
            ended: 1,
            steps: 1,
            decode_ms: 2.0,
            ..Timing::default()
        };
        Ok((reply.into(), timing))
    }

    const NEAREST: &[&str] = &["night.on", "ws.go", "theme.set", "open.app", "lock", "sleep"];

    /// What comes of a reply, as the card and its values.
    fn picks(request: &str, reply: Result<(String, Timing), String>) -> Result<Option<String>, String> {
        picks_of(NEAREST, request, reply)
    }

    fn picks_of(near: &[&str], request: &str, reply: Result<(String, Timing), String>) -> Result<Option<String>, String> {
        let kit = kit();
        let ask = |_: &str, _: &str, _: &str| reply.clone();
        let picked = with(request, &cards_of(near), &ask, &kit.here())?;
        Ok(picked.map(|picked| {
            let values: Vec<String> = picked.values.into_iter().map(|value| value.id).collect();
            format!("{} {}", picked.card.id, values.join(" ")).trim().to_string()
        }))
    }

    #[test]
    fn a_reply_is_a_card_and_a_value_copied_from_the_request() {
        let request = "put nord on 4";
        // In front of the model: 1 night.on, 2 ws.go, 3 theme.set, 4 lock, 5 sleep.
        for (reply, wanted) in [
            ("1", Some("night.on")),
            ("2 4", Some("ws.go 4")),
            ("3 nord", Some("theme.set Nord")),
            ("3 Nord", Some("theme.set Nord")),
            ("4", Some("lock")),
            ("none", None),
            // There is no such title, or one without the other.
            ("0", None),
            ("6", None),
            ("", None),
            ("2", None),
            ("2 ", None),
            ("1 4", None),
            // Not in the request, not in one piece, or not what fits there.
            ("2 5", None),
            ("3 nord 4", None),
            ("3 tokyo night", None),
            ("2 nord", None),
            ("3 on", None),
        ] {
            assert_eq!(picks(request, says(reply, 0.99)), Ok(wanted.map(String::from)), "{reply}");
        }
        assert_eq!(picks("go to 40", says("2 40", 0.99)), Ok(None), "there are ten workspaces");
    }

    #[test]
    fn a_model_that_is_not_sure_picks_nothing() {
        let sure = f64::from(SURE);
        assert_eq!(picks("dim the light", says("1", sure + 0.01)), Ok(Some("night.on".into())));
        assert_eq!(picks("dim the light", says("1", sure - 0.01)), Ok(None));
        // Sure of the number and not of the value.
        let torn = says("2 4", 0.99).map(|(reply, timing)| (reply, Timing { sureness: 0.5, ..timing }));
        assert_eq!(picks("put nord on 4", torn), Ok(None));
        // Cut off at the token limit, so the value may be half of one.
        let cut = says("1", 0.99).map(|(reply, timing)| (reply, Timing { ended: 0, ..timing }));
        assert_eq!(picks("dim the light", cut), Ok(None));
    }

    #[test]
    fn nothing_is_picked_for_another_time() {
        let none = |near: &[&str], request: &str, reply: &str| assert_eq!(picks_of(near, request, says(reply, 0.99)), Ok(None), "{request}");
        for request in ["every monday lock it", "lock it when i leave", "lock it tomorrow"] {
            none(NEAREST, request, "2");
        }
        assert_eq!(picks("lock it up", says("2", 0.99)), Ok(Some("lock".into())));
        // `cover` takes no offence at a time for these.
        none(&["power.fast"], "go full power when i leave", "1");
        none(&["awake.off"], "let the computer doze off every friday", "1");
        none(&["media.what"], "what is playing tomorrow", "1");
        none(&["sound.set"], "the sound at 40 at 5 pm", "1 40");
        // The value is no time.
        assert_eq!(picks_of(&["sound.set"], "the sound at 40", says("1 40", 0.99)), Ok(Some("sound.set 40".into())));
    }

    #[test]
    fn nothing_is_picked_that_the_request_forbids() {
        for (card, request) in [
            ("logout", "make sure you do not log me out"),
            ("restart", "i don't want you to reboot the box"),
            ("restart", "i don\u{2019}t want you to reboot the box"),
            ("window.kill", "make sure you do not kill this program"),
            ("light.down", "make sure you do not make it darker"),
            ("net.vpn_off", "i don't want you to drop the vpn"),
            ("net.vpn_off", "no need to drop the vpn"),
            ("logout", "stop trying to log me out"),
            ("logout", "why did you log me out"),
            ("lock", "nevr lock it"),
            ("lock", "anything but lock it"),
            ("media.what", "never tell me what is playing"),
        ] {
            assert_eq!(picks_of(&[card], request, says("1", 0.99)), Ok(None), "{request}");
        }
        for (card, request) in [
            ("logout", "log me out"),
            ("sound.up", "i can't hear a thing"),
            ("net.wifi_off", "no more wireless please"),
            ("media.what", "what is playing"),
        ] {
            assert_eq!(picks_of(&[card], request, says("1", 0.99)), Ok(Some(card.into())), "{request}");
        }
    }

    #[test]
    fn a_search_is_for_all_that_is_asked() {
        let near: &[&str] = &["open.search", "open.videos"];
        for (request, reply, wanted) in [
            (
                "dig up a recipe for rye bread on the web",
                "1 recipe for rye bread",
                Some("open.search recipe for rye bread"),
            ),
            (
                "dig up a recipe for rye bread on the web",
                "1 a recipe for rye bread",
                Some("open.search a recipe for rye bread"),
            ),
            ("dig up a recipe for rye bread on the web", "1 rye bread", None),
            ("look for a vegan restaurant near the station with parking online", "1 parking online", None),
            // The words of the search may say anything.
            ("find never let me go on youtube", "2 never let me go", Some("open.videos never let me go")),
            // Cut off where the next word would not fit in `grammar::LONGEST_VALUE`.
            (
                "find out which one is the best pizza place near central station of rotterdam",
                "1 find out which one is the best pizza place near central",
                None,
            ),
            // Nothing to search for.
            ("let me use youtube", "2 youtube", None),
            ("i need to look something up online", "1 something", None),
        ] {
            assert_eq!(picks_of(near, request, says(reply, 0.99)), Ok(wanted.map(String::from)), "{request}");
        }
        let kit = kit();
        let fill = |request: &str| fills(Slot::Text, &words_of(request), &kit.here());
        assert_eq!(fill("dig up a recipe for rye bread on the web").as_deref(), Some("recipe for rye bread"));
        assert_eq!(fill("go back to youtube please"), None);
    }

    #[test]
    fn only_a_newer_request_ends_the_first_one() {
        assert_eq!(picks("dim the light", Err(model::STOPPED.into())), Err(model::STOPPED.into()));
        assert_eq!(picks("dim the light", Err("the request is too long".into())), Ok(None));
    }

    #[test]
    fn the_titles_are_cards_that_the_request_can_fill() {
        let kit = kit();
        let asked = RefCell::new(Vec::new());
        let ask = |grammar: &str, text: &str, drafts: &str| {
            asked.borrow_mut().push((grammar.to_string(), text.to_string(), drafts.to_string()));
            says("none", 0.9)
        };
        let shown = |request: &str, near: &[&str]| {
            let shown = listed(request, &cards_of(near), &kit.here());
            shown.iter().map(|shown| shown.card.id).collect::<Vec<_>>()
        };
        assert_eq!(shown("my eyes hurt", NEAREST), ["night.on", "lock", "sleep"]);
        assert_eq!(shown("open firefox on 3", NEAREST), ["night.on", "ws.go", "open.app", "lock", "sleep"]);
        // Five at most, in the order they came in.
        let many = ["lock", "sleep", "night.on", "night.off", "bt.on", "bt.off"];
        assert_eq!(shown("my eyes hurt", &many), many[..LISTED]);
        // The title says nothing of a number, so there is no place for one.
        assert_eq!(shown("stop at 80", &["charge.limit_to"]), [""; 0]);

        with("open  firefox on 3", &cards_of(NEAREST), &ask, &kit.here()).unwrap();
        let (grammar, text, drafts) = asked.borrow_mut().pop().unwrap();
        assert!(
            text.starts_with("Pick.\n1 Turn ") && text.contains("\n3 Open {app}\n") && text.ends_with("\n> open firefox on 3"),
            "{text}"
        );
        assert!(grammar.contains(" | \"2 \" [^\\n]{1,60} | \"3 \" [^\\n]{1,60} | \"4\" | "), "{grammar}");
        assert_eq!(drafts, "1\n2 3\n3 firefox\n4\n5\n");
        // With nothing to show the model is not asked.
        assert!(with("my eyes hurt", &cards_of(&["ws.go"]), &ask, &kit.here()).unwrap().is_none());
        assert!(asked.borrow().is_empty());
    }

    #[test]
    fn the_longest_value_that_fits_is_expected() {
        let kit = kit();
        let fill = |slot, request: &str| fills(slot, &words_of(request), &kit.here());
        assert_eq!(fill(Slot::App, "i want blue light lab now").as_deref(), Some("blue light lab"));
        assert_eq!(fill(Slot::Theme, "the looks of tokyo night").as_deref(), Some("tokyo night"));
        assert_eq!(fill(Slot::Theme, "the night is young"), None);
    }

    /// The form is trained with the titles of real cards.
    #[test]
    fn the_form_has_the_titles_of_the_cards() {
        #[derive(serde::Deserialize)]
        struct Row {
            titles: Vec<String>,
        }
        let rows: Vec<Row> = serde_json::from_str(include_str!("../tests/fixtures/pick.json")).unwrap();
        // These cards come in with other parts of 0.8.0. Once one is here its
        // title has to be this one, or the form needs the new title and the model
        // another training.
        const LATER: &[(&str, &str)] = &[("trash.empty", "Empty the trash"), ("ask.sum", "Work out {text}")];
        for title in rows.iter().flat_map(|row| &row.titles) {
            let later = LATER.iter().any(|(id, later)| later == title && cards::find(id).is_none());
            assert!(later || cards::all().any(|card| card.title == title), "{title}");
        }
    }
}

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

use crate::alike::Alike;
use crate::apps::Shelf;
use crate::cards::{self, Card, Here, Slot, Value};
use crate::lists::{self, Sources};
use crate::model::{self, Model, Timing};
use crate::reader::words_of;
use crate::slot::{self, Took};
use crate::system::{Paths, RealSystem};
use crate::{grammar, prompt};
use serde_json::json;

/// How many cards the model picks from.
pub const LISTED: usize = 5;
/// How many cards `alike` gives for that. A card whose slot nothing in the
/// request fills is left out, so it has to give more than are listed.
pub const NEAR: usize = 20;
/// Below this chance for the number there is no pick.
const SURE: f32 = 0.60;
/// The longest value with a name, in words.
const LONGEST_NAME: usize = 8;

/// What the model picked.
#[derive(Debug)]
pub struct Picked {
    pub card: &'static Card,
    /// Copied from the request and read by `slot::take`, one for each slot.
    pub values: Vec<Value>,
    /// The chance of the first token.
    pub sure: f32,
    pub timing: Timing,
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
    let ask = |grammar: &str, text: &str, drafts: &str| model.choose(here.lists, grammar, text, drafts);
    let shown = listed(request, near, here);
    if shown.is_empty() {
        return Ok(None);
    }
    match tried(request, &shown, &ask, here) {
        Ok(tried) => Ok(tried.picked()),
        // A newer request has come in, and nothing is said about this one.
        Err(why) if why == model::STOPPED => Err(why),
        // The first form has an answer, and that one stays.
        Err(_) => Ok(None),
    }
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

/// The longest run of words that fits into a slot.
fn fills(slot: Slot, words: &[&str], here: &Here) -> Option<String> {
    let runs = (1..=words.len().min(LONGEST_NAME)).rev().flat_map(|long| words.windows(long));
    runs.into_iter().find(|run| matches!(slot::take(slot, run, here), Took::Yes(_))).map(|run| run.join(" "))
}

/// A reply of the model and what it comes to.
struct Tried {
    reply: String,
    timing: Timing,
    choice: Option<(&'static Card, Vec<Value>)>,
}

impl Tried {
    /// What the model picked, if it was sure enough.
    fn picked(self) -> Option<Picked> {
        let sure = self.timing.first as f32;
        let (card, values) = self.choice.filter(|_| sure >= SURE)?;
        Some(Picked {
            card,
            values,
            sure,
            timing: self.timing,
        })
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

/// The card and the value a reply stands for. A value has to be in the request,
/// word for word, and it has to fit.
fn chosen(reply: &str, request: &str, shown: &[Shown], here: &Here) -> Option<(&'static Card, Vec<Value>)> {
    let (number, value) = reply.split_once(' ').map_or((reply, None), |(number, value)| (number, Some(value)));
    let card = shown.get(number.parse::<usize>().ok()?.checked_sub(1)?)?.card;
    let values = match (card.slots, value) {
        ([], None) => Vec::new(),
        ([(_, slot)], Some(value)) => {
            let (said, value) = (words_of(request), words_of(value));
            let same = |run: &[&str]| run.iter().zip(&value).all(|(a, b)| a.to_lowercase() == b.to_lowercase());
            if value.is_empty() || !said.windows(value.len()).any(same) {
                return None;
            }
            match slot::take(*slot, &value, here) {
                Took::Yes(value) => vec![value],
                _ => return None,
            }
        }
        _ => return None,
    };
    Some((card, values))
}

/// `makase pick <file>`: for each line with a `request`, the cards in front of
/// the model and what it picks. `near` in a line names other cards to show. It
/// is for measuring, as `makase eval` is, and it reads this desktop, because
/// a value has to be something that is here. `card` is there when a reply
/// leads to one, however unsure the model was of it.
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
        let near = match &case.near[..] {
            [] => alike.nearest(&request),
            ids => ids.iter().map(|id| cards::find(id).ok_or(format!("there is no card `{id}`"))).collect::<Result<_, _>>()?,
        };
        let shown = listed(&request, &near, &here);
        let ask = |grammar: &str, text: &str, drafts: &str| model.choose(&lists, grammar, text, drafts);
        let Tried { reply, timing, choice } = tried(&request, &shown, &ask, &here)?;
        println!(
            "{}",
            json!({
                "request": request,
                "shown": shown.iter().map(|shown| shown.card.id).collect::<Vec<_>>(),
                "reply": reply,
                "sure": timing.first,
                "card": choice.as_ref().map(|(card, _)| card.id),
                "values": choice.as_ref().map(|(_, values)| values),
                "prompt_tokens": timing.prompt_tokens,
                "cached_tokens": timing.cached_tokens,
                "prompt_ms": timing.prompt_ms,
                "decode_ms": timing.decode_ms,
                "steps": timing.steps,
                "threads": timing.threads,
            })
        );
    }
    Ok(())
}

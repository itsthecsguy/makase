//! Answers to questions about the computer and a few about the world.
//!
//! The cards are in `src/cards/questions.rs`. Each is a `How::Tell` and runs
//! nothing that changes something.
// place: questions fills this file and takes the next line out.
#![allow(dead_code)]

use crate::cards::Read;
use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::WindowId;
use crate::journal::Back;
use crate::slot::Took;
use crate::system::{Paths, System};
use serde_json::{json, Value};

/// Cities that are no time zone. Two columns with tabs: name, zone.
const CITIES: &str = include_str!("data/cities.tsv");

/// Ways to say a city, for the checks.
pub const SAMPLES: &[&str] = &["tokyo", "new york"];

/// The questions that are answered only after Enter, because the answer is
/// private or takes long. Each has what the box says before Enter and while it
/// waits. What is private has `Told::secret` as well.
const ON_ENTER: &[(&str, &str, &str)] = &[
    ("ask.weather", "Press Enter to ask wttr.in for the weather.", "Asking for the weather"),
    ("ask.wifi_password", "Press Enter to see the Wi-Fi password.", "Reading the password"),
    ("ask.notification", "Press Enter to see the last notification.", "Reading the last notification"),
    #[cfg(test)]
    ("test.secret", "Press Enter to see the test word.", "Reading the test word"),
];

/// What a request that is still typed gets in place of such an answer. `None`
/// for any other. The box sends the request again once Enter is pressed, and
/// shows the words of `on_enter` until the answer is there.
pub fn on_enter(read: &Read) -> Option<Value> {
    let Read::One(reading) = read else { return None };
    let card = reading.card?;
    let (_, before, waits) = ON_ENTER.iter().find(|(id, ..)| *id == card.id)?;
    let mut event = crate::answer::answer(before);
    event["on_enter"] = json!(waits);
    Some(event)
}

/// "tokyo", "new york". The id is a time zone, such as `Asia/Tokyo`. It is
/// called for every run of up to eight words, also while somebody types.
pub fn city(_words: &[&str]) -> Took {
    Took::No
}

fn unknown<T>(deed: &Deed) -> Result<T, String> {
    Err(format!("`{}` is no question Makase answers", deed.card.id))
}

pub fn tell(deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Told, String> {
    unknown(deed)
}

// A question changes nothing, so the rest has nothing to do.

pub fn plan(deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Planned, String> {
    unknown(deed)
}

pub fn way_back(_deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Back, String> {
    Ok(Back::None)
}

pub fn run(deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Done, String> {
    unknown(deed)
}

pub fn knows(_what: &str) -> bool {
    false
}

pub fn back(_what: &str, _on: Option<&WindowId>, _was: &Value, _sys: &dyn System, _paths: &Paths) -> Result<(), String> {
    Err("a question changes nothing that could go back".into())
}

//! The screen, the cursor and where the sound comes out.
//!
//! The cards are in `src/cards/values.rs`, and they fill `Slot::Size`, `Rate`,
//! `Turn` and `Output` with what this desktop has. A size, a rate or a turn that
//! is wrong for the screen leaves the user with nothing to read. So it goes back
//! by itself unless `makase keep` says that it may stay.
// place: screen-values fills this file and takes the next line out.
#![allow(dead_code)]

use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::WindowId;
use crate::journal::Back;
use crate::slot::Took;
use crate::system::{Paths, System};
use serde_json::Value;

/// How many seconds a change of the screen stays when nobody keeps it. It is
/// `Done::keep` of such a change, and the box asks "Keep this?" that long.
pub const KEEP: u32 = 15;

/// One way to say each turn that `turn` takes, for the checks.
pub const TURNS: &[&str] = &["left", "right", "upside down", "normal"];

/// "1080p", "2560x1440". The id is as `availableModes` has it. One that this
/// screen lacks is `Took::Says` with the ones it has.
///
/// The four functions here are called for every run of up to eight words, also
/// while somebody types. So the words come first, and the desktop is asked only
/// for words that can be a value.
pub fn size(_words: &[&str], _sys: &dyn System) -> Took {
    Took::No
}

/// "60", "144 hz". As `size`.
pub fn rate(_words: &[&str], _sys: &dyn System) -> Took {
    Took::No
}

/// One of `TURNS`, in the words people use. The id is 0, 90, 180 or 270.
pub fn turn(_words: &[&str]) -> Took {
    Took::No
}

/// "headphones". The id is the name of a sink. Two that fit are `Took::Which`.
pub fn output(_words: &[&str], _sys: &dyn System) -> Took {
    Took::No
}

/// `makase keep <plan id>`: stops the timer that would put the screen back.
/// Gives the sentence for the box.
pub fn keep(_id: &str, _sys: &dyn System, _paths: &Paths) -> Result<String, String> {
    Err("There is nothing to keep.".into())
}

fn unknown<T>(deed: &Deed) -> Result<T, String> {
    Err(format!("`{}` is nothing for the screen", deed.card.id))
}

pub fn plan(deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Planned, String> {
    unknown(deed)
}

pub fn way_back(deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Back, String> {
    unknown(deed)
}

pub fn run(deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Done, String> {
    unknown(deed)
}

/// What `back` can take back.
pub fn knows(_what: &str) -> bool {
    false
}

pub fn back(_what: &str, _on: Option<&WindowId>, _was: &Value, _sys: &dyn System, _paths: &Paths) -> Result<(), String> {
    Err("that is not something the screen can take back".into())
}

pub fn tell(deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Told, String> {
    unknown(deed)
}

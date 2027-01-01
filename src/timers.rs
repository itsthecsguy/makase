//! What happens later or for a while, airplane mode and the trash.
//!
//! The cards are in `src/cards/timed.rs`, and they fill `Slot::Length` and
//! `Slot::Clock`. A timer is a unit of systemd, because Makase is gone by then.
// place: timed-and-power fills this file and takes the next line out.
#![allow(dead_code)]

use crate::cards::Value as Filled;
use crate::clock;
use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::WindowId;
use crate::journal::{self, Back};
use crate::request::{length_of, spoken_minutes};
use crate::slot::Took;
use crate::system::{Paths, System};
use serde_json::Value;

/// A day, in minutes. Nothing here waits longer.
const LONGEST: f64 = 1440.0;

/// Ways to say a length and a time, for the checks.
pub const LENGTHS: &[&str] = &["10 minutes", "an hour"];
pub const CLOCKS: &[&str] = &["7 am", "half past 7"];

/// "an hour and a half". The id is the length in seconds.
pub fn length(words: &[&str]) -> Took {
    let Some(minutes) = length_of(&words.join(" ")) else { return Took::No };
    if !(1.0..=LONGEST).contains(&minutes) {
        return Took::Says("That can be from 1 minute to 24 hours.".into());
    }
    let minutes = minutes.round() as u32;
    Took::Yes(Filled {
        id: (minutes * 60).to_string(),
        says: spoken_minutes(minutes),
    })
}

/// "7 am", "half past 7", "7 tomorrow". The id is the next such time as unix
/// time, in seconds.
pub fn clock(words: &[&str]) -> Took {
    clock_at(words, clock::now(), journal::now())
}

/// The same with the time of day and the unix time it is now.
fn clock_at(words: &[&str], now: Option<(u32, u32)>, unix: u64) -> Took {
    let Some((time, second)) = now else { return Took::No };
    let Some(wait) = clock::wait_for(words, (time, second)) else { return Took::No };
    let at = (time + wait) % (24 * 60);
    Took::Yes(Filled {
        id: (unix - u64::from(second) + u64::from(wait) * 60).to_string(),
        says: format!("{:02}:{:02}", at / 60, at % 60),
    })
}

/// A sentence when something was to end and its timer is gone, as after a
/// restart. `session` asks once, as the box opens.
pub fn lost(_sys: &dyn System, _paths: &Paths) -> Option<String> {
    None
}

fn unknown<T>(deed: &Deed) -> Result<T, String> {
    Err(format!("`{}` is nothing with a timer", deed.card.id))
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
    Err("that is not something a timer can take back".into())
}

pub fn tell(deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Told, String> {
    unknown(deed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(took: Took) -> (String, String) {
        match took {
            Took::Yes(value) => (value.id, value.says),
            Took::Says(why) => ("says".into(), why),
            _ => ("no".into(), String::new()),
        }
    }

    fn split(text: &str) -> Vec<&str> {
        text.split(' ').collect()
    }

    #[test]
    fn a_length_is_read_in_seconds() {
        for (text, id, says) in [
            ("10 minutes", "600", "10 minutes"),
            ("an hour", "3600", "1 hour"),
            ("an hour and a half", "5400", "1 hour 30 minutes"),
            ("2h30m", "9000", "2 hours 30 minutes"),
            ("24 hours", "86400", "24 hours"),
            ("25 hours", "says", "That can be from 1 minute to 24 hours."),
            ("5 seconds", "says", "That can be from 1 minute to 24 hours."),
        ] {
            assert_eq!(said(length(&split(text))), (id.into(), says.into()), "{text}");
        }
        for text in ["10", "an", "hour", "10 minutes please", "the 10 minutes", "a while"] {
            assert_eq!(said(length(&split(text))).0, "no", "{text}");
        }
    }

    #[test]
    fn a_time_of_day_is_the_next_one() {
        // 14:46 and 5 seconds.
        let at = |text: &str| said(clock_at(&split(text), Some((14 * 60 + 46, 5)), 1_000_005));
        for (text, minutes, says) in [
            ("7 am", 16 * 60 + 14, "07:00"),
            ("3pm", 14, "15:00"),
            ("half past 7", 4 * 60 + 44, "19:30"),
            ("20:15", 5 * 60 + 29, "20:15"),
            ("noon", 21 * 60 + 14, "12:00"),
            ("7 tomorrow morning", 16 * 60 + 14, "07:00"),
            ("tomorrow at 7", 16 * 60 + 14, "07:00"),
        ] {
            assert_eq!(at(text), ((1_000_000 + minutes * 60).to_string(), says.into()), "{text}");
        }
        for text in ["tomorrow", "7 photos", "sunrise", "25:00", "7 am please"] {
            assert_eq!(at(text).0, "no", "{text}");
        }
    }

    #[test]
    fn the_samples_are_read() {
        assert!(LENGTHS.iter().all(|text| matches!(length(&split(text)), Took::Yes(_))));
        assert!(CLOCKS.iter().all(|text| matches!(clock(&split(text)), Took::Yes(_))));
    }
}

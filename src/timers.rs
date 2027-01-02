//! What happens later or for a while, airplane mode and the trash.
//!
//! The cards are in `src/cards/timed.rs`, and they fill `Slot::Length` and
//! `Slot::Clock`. A timer is a unit of systemd, because Makase is gone by then.
//! It does not outlive a restart or a logout, and do not disturb does, see
//! `lost`.
//!
//! A timer waits for a time of day and not for a number of seconds, because
//! seconds stand still while the computer sleeps. One whose time came in its
//! sleep goes off as it wakes up. That is right for do not disturb, and wrong
//! for a shutdown, see `LATE`.

use crate::action::Action;
use crate::cache;
use crate::cards::{self, Card, Enter, Evidence, Here, How, Owner, Read, Reading, Slot, Value as Filled};
use crate::clock;
use crate::deed::{self, Deed, Done, Planned, Told};
use crate::hypr::WindowId;
use crate::journal::{self, Back};
use crate::media::clean;
use crate::request::{length_of, spoken_minutes};
use crate::slot::Took;
use crate::switch::{self, Switch};
use crate::system::{private_dir, wait, words, Paths, System};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A day, in minutes. A length is no longer than that.
const DAY: u32 = 24 * 60;
/// A reminder can wait for so many days.
const FAR: u32 = 400;

/// Ways to say a length and a time, for the checks.
pub const LENGTHS: &[&str] = &["10 minutes", "an hour"];
pub const CLOCKS: &[&str] = &["7 am", "half past 7"];
pub const MORE: &[&str] = &["5 more minutes", "another 10 minutes"];

/// "an hour and a half", and "the next hour". The id is the length in seconds.
pub fn length(words: &[&str]) -> Took {
    let is = |at: usize, word: &str| words.get(at).is_some_and(|said| said.eq_ignore_ascii_case(word));
    let (next, words) = if is(0, "the") && is(1, "next") { (true, &words[2..]) } else { (false, words) };
    let text = words.join(" ");
    // "Shut down in 45" and "dnd for 90" are minutes. "For 2" may be hours.
    let least = if is(0, "in") { 1 } else { 5 };
    let counted = |n: &&str| n.len() < 4 && n.parse::<u32>().is_ok_and(|n| n >= least);
    let text = match words {
        [lead, n] if ["in", "for"].iter().any(|one| lead.eq_ignore_ascii_case(one)) && counted(n) => format!("{n} minutes"),
        _ => text,
    };
    let one = || length_of(&format!("1 {text}")).filter(|_| next && words.len() == 1);
    let Some(minutes) = length_of(&text).or_else(one) else { return Took::No };
    if !(1.0..=f64::from(DAY)).contains(&minutes) {
        return Took::Says("That can be from 1 minute to 24 hours.".into());
    }
    let minutes = minutes.round() as u32;
    Took::Yes(Filled {
        id: (minutes * 60).to_string(),
        says: spoken_minutes(minutes),
    })
}

/// "5 more minutes", "another 5 minutes" and "5 minutes longer", with a word that says
/// it is added to something.
pub fn more(words: &[&str]) -> Took {
    const ADDS: &[&str] = &["more", "another", "extra", "additional", "longer"];
    let adds = |word: &&&str| ADDS.iter().any(|one| word.eq_ignore_ascii_case(one));
    if words.iter().filter(adds).count() != 1 {
        return Took::No;
    }
    let rest: Vec<&str> = words.iter().filter(|word| !adds(word)).copied().collect();
    // "An extra 5 minutes".
    match rest[..] {
        ["a" | "an" | "An" | "A", ref rest @ ..] if matches!(length(rest), Took::Yes(_)) => length(rest),
        // "Another hour", and no "more minutes".
        [unit] if !unit.ends_with('s') => length(&["one", unit]),
        _ => length(&rest),
    }
}

/// The value of `Slot::Reminder` when the request names none.
pub const ONLY: &str = "the only one";
/// The same for "the alarm" and "the reminder", which a shutdown is not.
pub const ALARM: &str = "the alarm";
pub const REMINDER: &str = "the reminder";
/// "No alarm tomorrow" is for an alarm and for no other reminder.
pub const WAKING: &str = "the wake-up alarm";

/// The words for one of the reminders that are set. Which one it is shows when the
/// plan is made, because this is asked for every few words at each key.
pub fn which(words: &[&str]) -> Took {
    /// "All reminders" are no single one, and a shutdown has its own cards.
    const OTHER: &[&str] = &[
        "all",
        "every",
        "any",
        "each",
        "both",
        "no",
        "me",
        "i",
        "we",
        "you",
        "reminder",
        "reminders",
        "timer",
        "timers",
        "alarm",
        "alarms",
        "countdown",
        "countdowns",
        "shutdown",
        "shut",
        "off",
        "sleep",
        "airplane",
        "disturb",
        "dnd",
        "screen",
        "and",
        "then",
        "again",
        "twice",
        "when",
        "if",
        "except",
        "or",
        "not",
        "notification",
        "notifications",
        "it",
        // "Add 2 hours to the project in my time tracker".
        "in",
        "my",
        "project",
        // "Turn off the screen but keep the timer".
        "keep",
        "leave",
        "but",
        // "Change the time zone to Paris and set an alarm for 7".
        "set",
        "zone",
        "timezone",
        // "How much is left on the disk".
        "disk",
        "drive",
        "ssd",
        "storage",
        "battery",
        "memory",
        "ram",
        "phone",
        "data",
    ];
    const LEADS: &[&str] = &["the", "my", "that", "this", "about", "for", "to", "of", "called", "named"];
    /// "Turn that timer off" names none.
    const ORDERS: &[&str] = &["turn", "switch", "set", "start", "cancel", "stop", "never", "nevermind"];
    let words: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    let mut rest = &words[words.iter().take_while(|word| LEADS.contains(&word.as_str())).count()..];
    // "The pasta one" and "the pasta anymore".
    while let [before @ .., last] = rest {
        if before.is_empty() || !["one", "anymore"].contains(&last.as_str()) {
            break;
        }
        rest = before;
    }
    if rest.is_empty() || ORDERS.contains(&rest[0].as_str()) || rest.iter().any(|word| OTHER.contains(&word.as_str())) {
        return Took::No;
    }
    let name = rest.join(" ");
    // "Cancel a timer" names none either.
    let id = if ["a", "an", "one"].contains(&name.as_str()) { ONLY.into() } else { name.clone() };
    Took::Yes(Filled { id, says: name })
}

/// "7 am", "half past 7", "7 tomorrow". The id is the next such time as unix
/// time, in seconds.
///
/// "Me up at 7" is 7 in the morning. The phrases of `wake.at` leave those words
/// to the slot, see `waking`, because only they tell that nobody gets up at 19:00.
pub fn clock(words: &[&str]) -> Took {
    clock_at(words, clock::now(), journal::now())
}

/// The same with the time of day and the unix time it is now.
fn clock_at(words: &[&str], now: Option<(u32, u32)>, unix: u64) -> Took {
    let Some((time, second)) = now else { return Took::No };
    let rest = waking(words);
    let (wakes, words) = (rest.is_some(), rest.unwrap_or(words));
    if let (true, Some((first, rest))) = (wakes, words.split_first()) {
        // "Wake me in 20 minutes" is a time as well, and so is "wake me in 45".
        let bare = || matches!(rest, [word] if word.len() < 4 && word.bytes().all(|byte| byte.is_ascii_digit()));
        let long = if bare() { length(&[rest, &["minutes"]].concat()) } else { length(rest) };
        if let (true, Took::Yes(long)) = (first.eq_ignore_ascii_case("in"), long) {
            let seconds: u64 = long.id.parse().unwrap_or_default();
            return Took::Yes(Filled {
                id: (unix + seconds).to_string(),
                says: shown(time + (seconds as u32 + second) / 60),
            });
        }
    }
    let wait = |words: &[&str]| {
        clock::wait_for(words, (time, second))
            .or_else(|| clock::ends_the_day(words).then(|| DAY - time))
            .or_else(|| clock::wait_for_a_day(words, time, wakes))
    };
    // One that says "pm", "tonight" or "19:00" says more than waking does. At
    // noon and in the small hours people get up from a nap.
    // So is "an alarm for 6 tomorrow", and the end of a quiet night.
    let is_morning = wakes || words.iter().any(|word| clock::plain(word) == "tomorrow");
    let early = || wait(&[words, &["in", "the", "morning"]].concat()).filter(|wait| is_morning && (5..12).contains(&((time + wait) % DAY / 60)));
    let Some(wait) = early().or_else(|| wait(words)) else { return Took::No };
    Took::Yes(Filled {
        id: clock::later(unix - u64::from(second), wait).to_string(),
        says: shown(time + wait),
    })
}

/// The new time for something that is set for `old`, in unix time. "8" alone is the 8
/// o'clock that is nearest to it, in the morning or the evening.
pub fn clock_near(words: &[&str], old: u64) -> Took {
    const SAYS: &[&str] = &["tomorrow", "today", "tonight", "morning", "afternoon", "evening", "night", "noon", "midnight"];
    let plain = clock(words);
    let says = |word: &&str| SAYS.contains(word) || word.ends_with('m');
    if words.iter().any(says) || !matches!(plain, Took::Yes(_)) {
        return plain;
    }
    let ways: [&[&str]; 5] = [&["am"], &["pm"], &["tomorrow"], &["am", "tomorrow"], &["pm", "tomorrow"]];
    let others = ways.iter().map(|way| clock(&[words, way].concat()));
    let times = [plain].into_iter().chain(others).filter_map(|took| match took {
        Took::Yes(time) => Some((time.id.parse::<u64>().ok()?, time)),
        _ => None,
    });
    times.min_by_key(|(at, _)| at.abs_diff(old)).map_or(Took::No, |(_, time)| Took::Yes(time))
}

/// The name of a reminder by when it comes, such as "7:00 am", as `named` reads it.
pub fn by_its_time(at: u64) -> Option<String> {
    let minutes = minutes_to(at)? % DAY;
    let (hour, half) = (minutes / 60, if minutes < DAY / 2 { "am" } else { "pm" });
    Some(format!("{}:{:02} {half}", (hour + 11) % 12 + 1, minutes % 60))
}

/// Whether this asks to be woken, as "wake me at 7" and "get me up at 6" do.
pub fn wakes(words: &[&str]) -> bool {
    waking(words).is_some()
}

/// What stands behind "me up", "wake up" or "get me up" in a slot. `None` if it
/// does not start with one of these. "Get 5" and "be at 5" are none.
fn waking<'a, 'b>(words: &'b [&'a str]) -> Option<&'b [&'a str]> {
    let is = |at: usize, all: &[&str]| words.get(at).is_some_and(|said| all.iter().any(|word| said.eq_ignore_ascii_case(word)));
    let (wake, other) = (is(0, &["wake"]), is(0, &["get", "be", "am"]));
    let me = usize::from(wake || other);
    let up = me + usize::from(is(me, &["me"]));
    let end = up + usize::from(is(up, &["up"]));
    (end > up || end > 0 && !other).then(|| &words[end..])
}

/// "15:10" or "15:10 tomorrow", for so many minutes after the last midnight.
fn shown(minutes: u32) -> String {
    let time = format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60);
    match minutes / DAY {
        0 => time,
        1 => format!("{time} tomorrow"),
        2 => format!("{time} the day after tomorrow"),
        days => crate::days::date_in_days(days).map_or_else(|| format!("{time} in {days} days"), |date| format!("{time} on {date}")),
    }
}

const QUIET: &str = "makase-quiet";
const SHUTDOWN: &str = "makase-shutdown";

/// So many seconds after its time a shutdown does not happen any more. The
/// computer slept then, and whoever woke it up is at work.
const LATE: u64 = 60;

/// When something ends or starts.
struct When {
    /// Unix time, in seconds.
    at: u64,
    /// What the value of the card is called.
    says: String,
    /// The same for the plan, where it stays as it is until Enter.
    shown: String,
}

/// The one value of a card, which may come from a saved plan. `Ok(None)` for a
/// time that has passed.
fn when(deed: &Deed) -> Result<Option<When>, String> {
    let [id] = deed.with else { return Err(format!("`{}` takes one time", deed.card.id)) };
    let wrong = || format!("`{id}` is no time for that");
    let value: u64 = id.parse().map_err(|_| wrong())?;
    let now = journal::now();
    let day = u64::from(DAY) * 60;
    if deed.card.slots[0].1 == Slot::Length {
        if !(60..=day).contains(&value) || !value.is_multiple_of(60) {
            return Err(wrong());
        }
        return Ok(Some(When {
            at: now + value,
            says: spoken_minutes((value / 60) as u32),
            shown: format!("<in {}>", spoken_minutes((value / 60) as u32)),
        }));
    }
    if value > now + u64::from(FAR + 2) * day {
        return Err(wrong());
    }
    let says = shown(minutes_to(value).ok_or("The time of day is not known.")?);
    Ok((value > now).then(|| When {
        at: value,
        shown: format!("<{says}>"),
        says,
    }))
}

/// How many minutes a unix time to come is from the last midnight.
fn minutes_to(at: u64) -> Option<u32> {
    let ((time, second), now) = (clock::now()?, journal::now());
    // The minute that has begun counts, so that 07:00 is not 06:59.
    let minutes = (at.saturating_sub(now) + u64::from(second)).saturating_add_signed(clock::moved(now, at)) / 60;
    Some(time + u32::try_from(minutes).ok()?)
}

pub fn day_and_time(at: u64) -> String {
    minutes_to(at).map_or("a time that is not known".into(), shown)
}

const PASSED: &str = "That time has passed.";
const NOT_SAVED: &str = "Work that is not saved is lost then.";

pub fn plan(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Planned, String> {
    let already = |says: Vec<String>, why: &str| {
        let already = Some(why.to_string());
        Ok(Planned {
            says,
            already,
            ..Planned::default()
        })
    };
    match deed.card.id {
        "quiet.for" | "quiet.for_until" => {
            let Some(when) = when(deed)? else { return already(deed.with.to_vec(), PASSED) };
            let (ends, was) = (day_and_time(when.at), Hush::now(sys, paths)?);
            let about = match (was.on, was.until) {
                (false, _) => format!("It ends at {ends}."),
                (true, None) => format!("It is on already. Now it ends at {ends}."),
                (true, Some(at)) => format!("It is on already, until {}. Now it ends at {ends}.", day_and_time(at)),
            };
            Ok(Planned {
                says: vec![when.says],
                // What the timer does with the note for `lost` is left out here.
                detail: format!("omarchy-shell notifications setDnd on\n{}", shown_timer(QUIET, &when.shown, QUIET_RUNS)),
                about: Some(about),
                // An end is new for one that was on, so that has to be read.
                at_most: was.on.then_some(Enter::Read),
                ..Planned::default()
            })
        }
        "quiet.longer" | "quiet.longer_by" => {
            let (was, seconds) = (Hush::now(sys, paths)?, seconds_of(deed)?);
            // Without an end to move it is as good as "for 20 minutes".
            let (at, shown) = match was.until {
                Some(until) => (until + seconds, format!("<{}>", day_and_time(until + seconds))),
                None => (journal::now() + seconds, format!("<in {}>", spoken_seconds(seconds))),
            };
            let ends = day_and_time(at);
            Ok(Planned {
                says: vec![spoken_seconds(seconds)],
                detail: format!("omarchy-shell notifications setDnd on\n{}", shown_timer(QUIET, &shown, QUIET_RUNS)),
                about: Some(match was.until {
                    Some(until) => format!("It ends at {ends}, and not at {}.", day_and_time(until)),
                    None => format!("It ends at {ends}."),
                }),
                at_most: Some(Enter::Read),
                ..Planned::default()
            })
        }
        "timer.stop_all" => plan_end(sys, paths),
        id if id.starts_with("timer.") => plan_reminder(deed, sys, paths),
        "power.later" | "power.later_at" => {
            let Some(when) = when(deed)? else { return already(deed.with.to_vec(), PASSED) };
            let instead = ends_at(SHUTDOWN, sys)?.map(|at| format!(" This replaces the one at {}, and undo brings that one back.", day_and_time(at)));
            Ok(Planned {
                says: vec![when.says],
                detail: shown_timer(SHUTDOWN, &when.shown, SHUTDOWN_RUNS),
                about: Some(format!(
                    "The computer shuts down at {}. {NOT_SAVED} If it is asleep at that time, it does not shut down.{}",
                    day_and_time(when.at),
                    instead.unwrap_or_default()
                )),
                ..Planned::default()
            })
        }
        "power.longer" => {
            let (was, seconds) = (ends_at(SHUTDOWN, sys)?, seconds_of(deed)?);
            let says = vec![spoken_seconds(seconds)];
            let Some(was) = was else { return already(says, "No shutdown is set.") };
            let at = was + seconds;
            if at > journal::now() + u64::from(DAY) * 60 {
                return already(says, "A shutdown can be 24 hours away at most.");
            }
            let ends = day_and_time(at);
            Ok(Planned {
                says,
                detail: shown_timer(SHUTDOWN, &format!("<{ends}>"), SHUTDOWN_RUNS),
                about: Some(format!("The computer shuts down at {ends}, and not at {}. {NOT_SAVED}", day_and_time(was))),
                ..Planned::default()
            })
        }
        // The time in "don't shut down at 11pm" may be another one than the one
        // that was set, or may have passed. There is one shutdown at most, so
        // that is the one meant, and the plan says when it was to be.
        "power.keep" | "power.keep_in" | "power.keep_at" => match ends_at(SHUTDOWN, sys)? {
            None => already(deed.with.to_vec(), "No shutdown is set."),
            Some(at) => Ok(Planned {
                says: deed.with.to_vec(),
                detail: format!("systemctl --user stop {SHUTDOWN}.timer"),
                about: Some(format!("It was set for {}.", day_and_time(at))),
                ..Planned::default()
            }),
        },
        "wake.at" => {
            let Some(when) = when(deed)? else { return already(deed.with.to_vec(), PASSED) };
            // "Wake at 7" is at 19:00 in the afternoon, and few mean that.
            let odd = minutes_to(when.at).is_none_or(|minutes| !(5..17).contains(&(minutes / 60 % 24)));
            Ok(Planned {
                detail: format!("omarchy reminder <minutes until {}> \"{WAKE}\"", when.says),
                says: vec![when.says],
                about: Some("It is a reminder on the screen, so the computer has to be on and awake. The screensaver covers it.".into()),
                at_most: odd.then_some(Enter::Read),
                ..Planned::default()
            })
        }
        "remind.on" => {
            let (at, text) = far(deed)?;
            let says = vec![day_and_time(at), clean(text)];
            if at <= journal::now() {
                return already(says, PASSED);
            }
            Ok(Planned {
                detail: shown_timer("omarchy-reminder", &format!("<{}>", says[0]), &["omarchy-notification-send", &format!("\"{}\"", says[1])]),
                says,
                about: Some(format!(
                    "It stays set over a restart. If the computer is off at that time, it comes at the next login.{}",
                    if depends(text) {
                        " It comes in any case, because Makase cannot check the condition."
                    } else {
                        ""
                    }
                )),
                at_most: Some(Enter::Read),
                ..Planned::default()
            })
        }
        "plane.on" => {
            let was = Radios::now(sys, paths)?;
            if was == Radios::default() {
                return already(Vec::new(), "Wi-Fi and Bluetooth are off already.");
            }
            Ok(Planned {
                detail: was.lines("off"),
                ..Planned::default()
            })
        }
        "plane.off" => {
            let now = Radios::now(sys, paths)?;
            let kept = Radios::kept(now, paths);
            match kept.map(|kept| kept.but(now)) {
                Some(off) if off != Radios::default() => Ok(Planned {
                    detail: off.lines("on"),
                    about: Some("This turns on what was on before airplane mode.".into()),
                    ..Planned::default()
                }),
                None if !now.wifi => already(
                    Vec::new(),
                    "Makase did not turn airplane mode on, so it does not know what was on before. Type \"turn on wifi\" for Wi-Fi.",
                ),
                _ => already(Vec::new(), "Airplane mode is off already."),
            }
        }
        "trash.empty" => match in_trash(sys)? {
            0 => already(Vec::new(), "The trash is empty."),
            n => {
                let many = if n == 1 { "1 file or folder".into() } else { format!("{n} files and folders") };
                Ok(Planned {
                    // A plan whose command reads differently by now is shown
                    // again, so the number is in here as well.
                    detail: format!("gio trash --empty ({many})"),
                    about: Some(format!("{many} will be gone for good.")),
                    ..Planned::default()
                })
            }
        },
        _ => unknown(deed),
    }
}

pub fn way_back(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Back, String> {
    Ok(match deed.card.id {
        "quiet.for" | "quiet.for_until" | "quiet.longer" | "quiet.longer_by" => timer_back("quiet", json!(Hush::now(sys, paths)?)),
        "timer.stop_all" => timer_back("timers", json!({ "was": every(sys, paths)? })),
        id if id.starts_with("timer.") => timer_back("reminder", json!({ "unit": null, "was": one_of(deed, sys, paths)?? })),
        "power.later" | "power.later_at" | "power.longer" => timer_back("shutdown", json!({ "until": ends_at(SHUTDOWN, sys)? })),
        "power.keep" | "power.keep_in" | "power.keep_at" => Back::Nothing {
            says: "The shutdown was called off. Ask again if you want one.".into(),
        },
        // Which reminder it is shows once it is there, and `run` gives that.
        "wake.at" | "remind.on" => timer_back("wake", json!({ "unit": null })),
        "plane.on" => {
            let was = Radios::now(sys, paths)?;
            timer_back("plane", json!({ "on": true, "these": was, "kept": Radios::kept(was, paths) }))
        }
        "plane.off" => {
            let now = Radios::now(sys, paths)?;
            let kept = Radios::kept(now, paths);
            let these = kept.unwrap_or_default().but(now);
            timer_back("plane", json!({ "on": false, "these": these, "kept": kept }))
        }
        _ => Back::None,
    })
}

pub fn run(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    match deed.card.id {
        "quiet.for" | "quiet.for_until" => {
            let (when, was) = (when(deed)?.ok_or(PASSED)?, Hush::now(sys, paths)?);
            hush_until(when.at, was.on, sys, paths).map_err(|why| or_else(why, was.put_back(sys, paths)))?;
        }
        "quiet.longer" | "quiet.longer_by" => {
            let was = Hush::now(sys, paths)?;
            let at = was.until.unwrap_or_else(journal::now) + seconds_of(deed)?;
            hush_until(at, was.on, sys, paths).map_err(|why| or_else(why, was.put_back(sys, paths)))?;
        }
        "timer.stop_all" => {
            let failed: Vec<String> = every(sys, paths)?.iter().filter_map(|one| one.end(sys, paths).err()).collect();
            show_reminders(sys);
            if !failed.is_empty() {
                return Err(failed.join(" "));
            }
        }
        id if id.starts_with("timer.") => return change_reminder(deed, sys, paths),
        "power.later" | "power.later_at" => {
            let (when, was) = (when(deed)?.ok_or(PASSED)?, ends_at(SHUTDOWN, sys)?);
            stop(SHUTDOWN, sys, paths)?;
            shut_down_at(when.at, sys, paths).map_err(|why| or_else(why, start_again(was, sys, paths)))?;
        }
        "power.longer" => {
            let was = ends_at(SHUTDOWN, sys)?.ok_or("No shutdown is set.")?;
            let at = was + seconds_of(deed)?;
            stop(SHUTDOWN, sys, paths)?;
            shut_down_at(at, sys, paths).map_err(|why| or_else(why, start_again(Some(was), sys, paths)))?;
        }
        "power.keep" | "power.keep_in" | "power.keep_at" => stop(SHUTDOWN, sys, paths)?,
        "wake.at" => return wake(when(deed)?.ok_or(PASSED)?.at, WAKE, sys, paths),
        "remind.on" => {
            let (at, text) = far(deed)?;
            if at <= journal::now() {
                return Err(PASSED.into());
            }
            return wake(at, text, sys, paths);
        }
        "plane.on" => {
            let was = Radios::now(sys, paths)?;
            let kept = Radios::kept(was, paths);
            // Written first, so that airplane mode can be turned off also when
            // this is stopped half way. What a note says already stays in it. The
            // user may have turned Wi-Fi on by hand since then, for the plane has it.
            Radios::keep(Some(was.and(kept.unwrap_or_default())), paths)?;
            was.turn(false, sys, paths).map_err(|why| {
                let back = was.turn(true, sys, paths).and_then(|()| Radios::keep(kept, paths));
                or_else(why, back)
            })?;
        }
        "plane.off" => {
            let kept = Radios::kept(Radios::now(sys, paths)?, paths).ok_or("What was on before airplane mode is not known.")?;
            kept.turn(true, sys, paths)?;
            Radios::keep(None, paths)?;
        }
        "trash.empty" => {
            done(sys.run("gio", &words(&["trash", "--empty"])), "The trash was not emptied")?;
            match in_trash(sys)? {
                0 => {}
                n => return Err(format!("The trash still has {n} in it.")),
            }
        }
        _ => return unknown(deed),
    }
    Ok(Done::default())
}

/// What `back` can take back.
pub fn knows(what: &str) -> bool {
    matches!(what, "quiet" | "shutdown" | "wake" | "reminder" | "timers" | "plane")
}

pub fn back(what: &str, _on: Option<&WindowId>, was: &Value, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    let unknown = || "How that was before is not known.".to_string();
    match what {
        "quiet" => Hush::deserialize(was).map_err(|_| unknown())?.put_back(sys, paths),
        // Without its timer it was called off, or a restart ended it. Then the one
        // before it does not come back either.
        "shutdown" => match ends_at(SHUTDOWN, sys)? {
            None => Ok(()),
            Some(_) => {
                stop(SHUTDOWN, sys, paths)?;
                start_again(was["until"].as_u64(), sys, paths)
            }
        },
        "wake" => {
            let unit = was["unit"].as_str().filter(|unit| is_reminder(unit)).ok_or("Which reminder that was is not known.")?;
            stop(unit, sys, paths)?;
            show_reminders(sys);
            Ok(())
        }
        "reminder" => {
            let old = Option::<Reminder>::deserialize(&was["was"]).map_err(|_| unknown())?.ok_or_else(unknown)?;
            let new = was["unit"].as_str();
            if let Some(unit) = new.filter(|unit| is_reminder(unit) || old.unit == *unit) {
                // It came by now, and the one before it would come a second time.
                if ends_at(unit, sys)?.is_none() {
                    return Err(NOT_SET.into());
                }
                stop(unit, sys, paths)?;
            } else if new.is_some() {
                return Err(unknown());
            }
            old.set_again(sys, paths)?;
            show_reminders(sys);
            Ok(())
        }
        "timers" => {
            let all = Vec::<Reminder>::deserialize(&was["was"]).map_err(|_| unknown())?;
            let failed: Vec<String> = all.iter().filter_map(|one| one.set_again(sys, paths).err()).collect();
            show_reminders(sys);
            failed.is_empty().then_some(()).ok_or(failed.join(" "))
        }
        "plane" => {
            let radios = |name: &str| Option::<Radios>::deserialize(&was[name]).map_err(|_| unknown());
            let these = radios("these")?.ok_or_else(unknown)?;
            these.turn(was["on"].as_bool().ok_or_else(unknown)?, sys, paths)?;
            Radios::keep(radios("kept")?, paths)
        }
        _ => Err("that is not something a timer can take back".into()),
    }
}

const NOT_SET: &str = "That reminder is not set any more";

/// Why there is nothing left for undo to take back, for a timer that came by now or that
/// somebody took out. Undo says this then, and not that it reversed something.
pub fn is_gone(back: &Back, sys: &dyn System) -> Option<String> {
    const PAST: &str = "Its time has passed by now, so it is not set again";
    let Back::Deed { owner, what, was, .. } = back else { return None };
    if owner != Owner::Timer.name() {
        return None;
    }
    let is_gone = |unit: &str| ends_at(unit, sys).is_ok_and(|at| at.is_none());
    let is_past = |one: &Value| one["at"].as_u64().is_some_and(|at| at <= journal::now());
    let says = match (what.as_str(), was["unit"].as_str()) {
        ("shutdown", _) => is_gone(SHUTDOWN).then_some("That shutdown is not set any more"),
        ("wake" | "reminder", Some(unit)) => is_gone(unit).then_some(match unit {
            SHUTDOWN => "That shutdown is not set any more",
            QUIET => "Do not disturb has no end any more",
            _ => NOT_SET,
        }),
        ("reminder", None) if is_past(&was["was"]) => Some(PAST),
        ("reminder", None) if was["was"]["unit"] == SHUTDOWN && !is_gone(SHUTDOWN) => Some("Another shutdown is set by now, and that one stays"),
        ("timers", _) => was["was"].as_array().is_some_and(|all| all.iter().all(is_past)).then_some(PAST),
        ("quiet", _) => (was["on"] == false && Switch::DoNotDisturb.is_on(sys) == Some(false) && is_gone(QUIET)).then_some("Do not disturb is off already"),
        _ => None,
    };
    says.map(String::from)
}

pub fn tell(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Told, String> {
    let text = match deed.card.id {
        "timer.left" => all_told(sys, paths)?,
        "timer.left_of" => {
            let all = every(sys, paths)?;
            match &fitting(deed, &all)?[..] {
                [] => none_fits(deed, &all),
                some => left(some),
            }
        }
        "quiet.at" => "Makase cannot turn do not disturb on at a later time. It can turn it on now until a time. Type: do not disturb until 5".into(),
        "quiet.off_at" => "Makase cannot turn do not disturb off at a later time. It can turn it on now until a time. Type: do not disturb until 5".into(),
        "quiet.left" => match Hush::now(sys, paths)? {
            Hush { on: false, .. } => "Do not disturb is off.".into(),
            Hush { until: Some(until), .. } => format!("Do not disturb is on until {}.", day_and_time(until)),
            _ => "Do not disturb is on. It has no end, so it stays on until you turn it off.".into(),
        },
        "power.when" => match ends_at(SHUTDOWN, sys)? {
            Some(at) => format!("The computer shuts down at {}. To stop that, type: don't shut down", day_and_time(at)),
            None => "No shutdown is set.".into(),
        },
        "power.no_at" | "power.no_in" => "Makase can only shut the computer down at a later time. It cannot lock, restart or suspend it then. Type: shut down in 20 minutes".into(),
        "timer.pause" | "timer.pause_of" => "Makase cannot pause a timer. To end it, type: cancel the timer".into(),
        _ => return unknown(deed),
    };
    Ok(Told { text, secret: false })
}

fn unknown<T>(deed: &Deed) -> Result<T, String> {
    Err(format!("`{}` is nothing with a timer", deed.card.id))
}

fn timer_back(what: &str, was: Value) -> Back {
    Back::Deed {
        owner: Owner::Timer.name().into(),
        what: what.into(),
        on: None,
        was,
    }
}

/// Why it failed, and why it could not be put back either.
fn or_else(why: String, back: Result<(), String>) -> String {
    match back {
        Ok(()) => why,
        Err(more) => format!("{why} {more}"),
    }
}

/// An error with what the program said, if it failed.
fn done(out: std::io::Result<crate::system::Output>, what: &str) -> Result<(), String> {
    let why = match out {
        Ok(out) if out.ok => return Ok(()),
        Ok(out) => clean(out.stderr.lines().next().unwrap_or_default()),
        Err(why) => why.to_string(),
    };
    Err(if why.is_empty() { format!("{what}.") } else { format!("{what}: {why}") })
}

// Timers

/// The timers with a name like this, and the unix time each goes off. That is 0
/// for one that goes off right now.
fn timers(like: &str, sys: &dyn System) -> Result<Vec<(String, u64)>, String> {
    #[derive(Deserialize)]
    struct Row {
        unit: String,
        next: Option<u64>,
    }
    let out = sys.ask("systemctl", &words(&["--user", "list-timers", "--all", "--output=json", &format!("{like}.timer")]));
    let rows = out.ok().filter(|out| out.ok).and_then(|out| serde_json::from_str::<Vec<Row>>(&out.stdout).ok());
    let rows = rows.ok_or("systemd did not say which timers there are.")?;
    let timer = |row: Row| Some((row.unit.strip_suffix(".timer")?.to_string(), row.next.unwrap_or(0) / 1_000_000));
    Ok(rows.into_iter().filter_map(timer).collect())
}

fn ends_at(unit: &str, sys: &dyn System) -> Result<Option<u64>, String> {
    Ok(timers(unit, sys)?.into_iter().find(|(name, _)| name == unit).map(|(_, at)| at))
}

/// The command for a timer as the plan shows it.
fn shown_timer(unit: &str, when: &str, runs: &[&str]) -> String {
    format!("systemd-run --user --collect --unit={unit} --on-calendar={when} {}", runs.join(" "))
}

/// Has systemd run `runs` at a unix time. `more` are its other options.
fn start(unit: &str, at: u64, more: &[String], runs: &[&str], sys: &dyn System) -> Result<(), String> {
    let mut args = words(&["--user", "--collect", &format!("--unit={unit}"), &format!("--on-calendar=@{at}")]);
    // It may be a minute late without this.
    args.extend(words(&["--quiet", "--timer-property=AccuracySec=1s"]));
    args.extend_from_slice(more);
    args.extend(words(runs));
    done(sys.run("systemd-run", &args), "The timer did not start")?;
    ends_at(unit, sys)?.map(|_| ()).ok_or("The timer did not start.".into())
}

/// Nothing happens if it went off already.
fn stop(unit: &str, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    if ends_at(unit, sys)?.is_none() {
        Kept::forget(unit, paths);
        return Ok(());
    }
    let out = sys.run("systemctl", &words(&["--user", "stop", &format!("{unit}.timer")]));
    // It may have gone off in between, and then there is nothing to stop.
    if ends_at(unit, sys)?.is_none() {
        Kept::forget(unit, paths);
        if is_reminder(unit) {
            let _ = std::fs::remove_file(message_file(unit, paths));
        }
        return Ok(());
    }
    done(out, "The timer did not stop")?;
    Err("The timer did not stop.".into())
}

// Do not disturb

const QUIET_RUNS: &[&str] = &["omarchy-shell", "notifications", "setDnd", "off"];

/// The way back from turning do not disturb off, for one that was to end by itself.
/// Without an end, turning it on again is all there is to it.
pub fn quiet_back(sys: &dyn System, paths: &Paths) -> Option<Back> {
    let was = Hush::now(sys, paths).ok()?;
    (was.on && was.until.is_some()).then(|| timer_back("quiet", json!(was)))
}

/// Whether airplane mode is on, as far as Makase turned it on.
pub fn is_plane_on(sys: &dyn System, paths: &Paths) -> Option<bool> {
    let now = Radios::now(sys, paths).ok()?;
    Some(Radios::kept(now, paths).is_some())
}

/// When the computer shuts down by Makase's timer. `Ok(None)` without one.
pub fn shuts_down_at(sys: &dyn System) -> Result<Option<String>, String> {
    Ok(ends_at(SHUTDOWN, sys)?.map(day_and_time))
}

/// Ends what would go on without Makase, for when it is removed. Gives a sentence
/// for each. Do not disturb goes off, because nothing else would end it.
pub fn end_all(sys: &dyn System, paths: &Paths) -> Vec<String> {
    let mut said = Vec::new();
    if ends_at(SHUTDOWN, sys).is_ok_and(|at| at.is_some()) && stop(SHUTDOWN, sys, paths).is_ok() {
        said.push("Called off the shutdown that was set".into());
    }
    let quiet = Hush::now(sys, paths).is_ok_and(|now| now.on && now.until.is_some());
    if quiet && set_hush(false, sys).is_ok() {
        said.push("Turned off do not disturb, which was to end by itself".into());
    }
    let _ = stop(QUIET, sys, paths);
    said
}

/// How do not disturb is, and when Makase's timer ends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Hush {
    on: bool,
    until: Option<u64>,
}

impl Hush {
    fn now(sys: &dyn System, paths: &Paths) -> Result<Hush, String> {
        Ok(Hush {
            on: Switch::DoNotDisturb.is_on(sys).ok_or("The desktop did not say whether do not disturb is on.")?,
            until: ends_at(QUIET, sys)?.filter(|_| !was_turned(paths)),
        })
    }

    fn put_back(self, sys: &dyn System, paths: &Paths) -> Result<(), String> {
        match self.until {
            Some(at) if self.on && at > journal::now() => {
                let is_on = Switch::DoNotDisturb.is_on(sys) == Some(true);
                return hush_until(at, is_on, sys, paths);
            }
            _ => stop(QUIET, sys, paths)?,
        }
        forget(paths);
        // One that had a timer would have ended by now.
        set_hush(self.on && self.until.is_none(), sys)
    }
}

/// When Makase's timer ends do not disturb, such as "15:10 tomorrow".
pub fn quiet_ends(sys: &dyn System, paths: &Paths) -> Option<String> {
    Hush::now(sys, paths).ok()?.until.filter(|at| *at > journal::now()).map(day_and_time)
}

fn set_hush(on: bool, sys: &dyn System) -> Result<(), String> {
    let to = if on { "on" } else { "off" };
    done(
        sys.run("omarchy-shell", &words(&["notifications", "setDnd", to])),
        &format!("Do not disturb did not go {to}"),
    )?;
    match Switch::DoNotDisturb.is_on(sys) {
        Some(now) if now == on => Ok(()),
        _ => Err(format!("Do not disturb did not go {to}.")),
    }
}

fn hush_until(at: u64, is_on: bool, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    // The note comes first. If this is stopped half way, `lost` still finds out.
    let note = Note { set: journal::now() };
    let file = note_file(paths);
    private_dir(&paths.state_dir)
        .and_then(|()| cache::write(&file, &json!(note).to_string()))
        .map_err(|why| format!("Makase could not note that: {why}"))?;
    let theirs = || changed(&omarchys_note(paths));
    let before = theirs();
    set_hush(true, sys)?;
    // Omarchy writes that down a quarter of a second later. If the computer went
    // to sleep in between, it would look as if the user had turned it. Without
    // that file there is nothing to wait for.
    if !is_on && before.is_some() {
        wait(Duration::from_secs(1), || Ok(theirs() != before))?;
    }
    let newer = std::fs::File::options()
        .write(true)
        .open(&file)
        .and_then(|note| note.set_modified(SystemTime::now() + SETTLES));
    newer.map_err(|why| format!("Makase could not note that: {why}"))?;
    stop(QUIET, sys, paths)?;
    // Without these it ends all the same, and the note stays.
    let more = match (plain_path(&file), plain_path(&omarchys_note(paths))) {
        (Some(note), Some(theirs)) => vec![
            "--property=Type=oneshot".into(),
            // See `was_turned`.
            format!("--property=ExecCondition=test ! {theirs} -nt {note}"),
            // The timer takes the note away. One that is left is from a timer
            // that never went off.
            format!("--property=ExecStartPost=rm -f {note}"),
        ],
        _ => Vec::new(),
    };
    start(QUIET, at, &more, QUIET_RUNS, sys)
}

/// A path that systemd reads as one word.
fn plain_path(path: &Path) -> Option<&str> {
    path.to_str().filter(|path| path.chars().all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c)))
}

/// Omarchy may have been too busy to write in time, so the next seconds count as
/// before.
const SETTLES: Duration = Duration::from_secs(5);

/// Where Omarchy keeps it. It writes only when it changes.
fn omarchys_note(paths: &Paths) -> PathBuf {
    paths.omarchy_state.join("notifications/quiet.json")
}

fn changed(file: &Path) -> Option<SystemTime> {
    std::fs::metadata(file).and_then(|file| file.modified()).ok()
}

/// True if somebody turned do not disturb off or on since Makase set the timer.
/// Whoever did that does not want it to end by itself any more, so the timer
/// asks for the same before it does anything.
fn was_turned(paths: &Paths) -> bool {
    changed(&omarchys_note(paths)).zip(changed(&note_file(paths))).is_some_and(|(theirs, ours)| theirs > ours)
}

/// That Makase turned do not disturb on for a while. It is there as long as the
/// timer is.
#[derive(Serialize, Deserialize)]
struct Note {
    set: u64,
}

fn note_file(paths: &Paths) -> PathBuf {
    paths.state_dir.join("quiet.json")
}

fn forget(paths: &Paths) {
    let _ = std::fs::remove_file(note_file(paths));
}

/// What ended without Makase.
pub struct Lost {
    pub says: String,
    pub what: Gone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gone {
    /// The timer of do not disturb, with `Note::set` of its note.
    Quiet(u64),
    Timer(Kept),
}

fn note(paths: &Paths) -> Option<Note> {
    serde_json::from_str(&std::fs::read_to_string(note_file(paths)).ok()?).ok()
}

/// Takes the note away that `lost` read. Another one by now is for a new timer,
/// which needs it. False when that is so, and then the sentence is not true either.
pub fn forget_lost(what: &Gone, paths: &Paths) -> bool {
    match what {
        Gone::Quiet(set) => {
            let is_it = note(paths).is_some_and(|note| note.set == *set);
            if is_it {
                forget(paths);
            }
            is_it
        }
        Gone::Timer(one) => {
            let is_it = Kept::all(paths).contains(one);
            if is_it {
                Kept::forget(&one.unit, paths);
            }
            is_it
        }
    }
}

/// A sentence for each timer that a restart or a logout took away. `session` asks as
/// the box opens. Once a sentence goes out it calls `forget_lost`, so that it comes once.
pub fn lost(sys: &dyn System, paths: &Paths) -> Vec<Lost> {
    lost_quiet(sys, paths).into_iter().chain(lost_timers(sys, paths)).collect()
}

fn lost_quiet(sys: &dyn System, paths: &Paths) -> Option<Lost> {
    /// So many seconds may pass between the note and its timer.
    const SETTING: u64 = 10;
    let note = note(paths)?;
    let now = journal::now();
    if (note.set..note.set + SETTING).contains(&now) || ends_at(QUIET, sys).ok()?.is_some() {
        return None;
    }
    let on = Switch::DoNotDisturb.is_on(sys)? && !was_turned(paths);
    if !on {
        forget_lost(&Gone::Quiet(note.set), paths);
    }
    on.then(|| Lost {
        says: "Do not disturb is still on. It was to end by itself, and a restart or a logout took its timer away. To end it, type: turn off do not disturb".into(),
        what: Gone::Quiet(note.set),
    })
}

/// A shutdown or an alarm that is set, for when a restart takes its timer away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    unit: String,
    at: u64,
    /// When the systemd of this login started. Another one has none of its timers.
    since: u64,
    /// What a reminder on another day says. Such a one is set again after a restart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

impl Kept {
    fn file(paths: &Paths) -> PathBuf {
        paths.state_dir.join("timers.json")
    }

    fn all(paths: &Paths) -> Vec<Kept> {
        let read = std::fs::read_to_string(Kept::file(paths)).ok();
        read.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
    }

    fn write(all: &[Kept], paths: &Paths) {
        // Without the note nobody hears of it after a restart, and the timer is the
        // same.
        let _ = match all {
            [] => std::fs::remove_file(Kept::file(paths)),
            some => private_dir(&paths.state_dir).and_then(|()| cache::write(&Kept::file(paths), &json!(some).to_string())),
        };
    }

    fn note(unit: &str, at: u64, sys: &dyn System, paths: &Paths) {
        Kept::note_with(unit, at, None, sys, paths);
    }

    fn note_with(unit: &str, at: u64, text: Option<&str>, sys: &dyn System, paths: &Paths) {
        let Some(since) = login(sys) else { return };
        let mut all = Kept::all(paths);
        all.retain(|one| one.unit != unit);
        all.push(Kept {
            unit: unit.into(),
            at,
            since,
            text: text.map(String::from),
        });
        Kept::write(&all, paths);
    }

    fn forget(unit: &str, paths: &Paths) {
        let all = Kept::all(paths);
        let others: Vec<Kept> = all.iter().filter(|one| one.unit != unit).cloned().collect();
        if others.len() < all.len() {
            Kept::write(&others, paths);
        }
    }
}

/// When the user's systemd started, as unix time.
fn login(sys: &dyn System) -> Option<u64> {
    let out = sys.ask("systemctl", &words(&["--user", "show", "--property=UserspaceTimestamp", "--timestamp=unix"]));
    let out = out.ok().filter(|out| out.ok)?;
    out.stdout.trim().strip_prefix("UserspaceTimestamp=@")?.parse().ok()
}

/// The shutdown and the alarms that were to come after this login began, and were set
/// before it. One whose time came earlier was there for it, or the computer was off.
fn lost_timers(sys: &dyn System, paths: &Paths) -> Vec<Lost> {
    let all = Kept::all(paths);
    if all.is_empty() {
        return Vec::new();
    }
    let Some(login) = login(sys) else { return Vec::new() };
    let mut lost = Vec::new();
    for one in all {
        if one.since == login {
            // It came, or somebody ended it with another program.
            if one.at < journal::now() || ends_at(&one.unit, sys).is_ok_and(|at| at.is_none()) {
                Kept::forget(&one.unit, paths);
            }
            continue;
        }
        // `set_far_again` is for these.
        if one.text.is_some() {
            continue;
        }
        if one.at <= login {
            Kept::forget(&one.unit, paths);
            continue;
        }
        let (what, again) = if one.unit == SHUTDOWN { ("shutdown", "shut down") } else { ("alarm", "wake me") };
        let says = match one.at > journal::now() {
            true => {
                let time = day_and_time(one.at);
                format!("The {what} for {time} is not set any more. A restart or a logout took it away. To set it again, type: {again} at {time}")
            }
            false => format!("The {what} that was set did not come. A restart or a logout took it away."),
        };
        lost.push(Lost { says, what: Gone::Timer(one) });
    }
    lost
}

// Shutting down

const SHUTDOWN_RUNS: &[&str] = &["omarchy-system", "shutdown"];

fn shut_down_at(at: u64, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    // systemd skips the rest when a condition ends with 1. It also skips it if
    // there is no awk, and then the computer stays on.
    let in_time = format!("--property=ExecCondition=awk \"BEGIN {{ exit systime() > {} }}\"", at + LATE);
    // Only a Makase with this command can call a shutdown off. Without one, as after
    // going back to 0.6.1, the computer stays on.
    let exe = std::env::current_exe().ok();
    let is_there = exe.as_deref().and_then(plain_path).map(|exe| format!("--property=ExecCondition={exe} ends {SHUTDOWN}"));
    let more: Vec<String> = [Some(in_time), is_there].into_iter().flatten().collect();
    start(SHUTDOWN, at, &more, SHUTDOWN_RUNS, sys)?;
    Kept::note(SHUTDOWN, at, sys, paths);
    Ok(())
}

/// `makase ends <timer>`: whether this Makase can end a timer of that name. A timer
/// asks before it does something that nobody could have stopped.
pub fn ends(unit: &str) -> Result<(), String> {
    [QUIET, SHUTDOWN].contains(&unit).then_some(()).ok_or(format!("`{unit}` is no timer of Makase's"))
}

/// The shutdown that was set before, if its time is still to come.
fn start_again(was: Option<u64>, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    was.filter(|at| *at > journal::now()).map_or(Ok(()), |at| shut_down_at(at, sys, paths))
}

// Waking

const WAKE: &str = "Wake up";

/// The name Omarchy gives to the timer of a reminder.
fn is_reminder(unit: &str) -> bool {
    let rest = unit.strip_prefix("omarchy-reminder-").unwrap_or_default();
    !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit() || b"m-".contains(&byte))
}

fn reminders(sys: &dyn System) -> Result<Vec<String>, String> {
    let all = timers("omarchy-reminder-*", sys)?.into_iter().map(|(unit, _)| unit);
    Ok(all.filter(|unit| is_reminder(unit)).collect())
}

/// Omarchy counts whole minutes from now. This many end within the minute of the
/// clock that `at` is in, so an alarm for 7:00 never comes and never shows as 6:59.
fn minutes_until(at: u64, now: u64) -> u64 {
    (at - at % 60).saturating_sub(now).div_ceil(60).max(1)
}

/// Sets a reminder and gives the name of its timer. Omarchy takes minutes, and does
/// not say what it called it.
fn remind_at(at: u64, text: Option<&str>, sys: &dyn System, paths: &Paths) -> Result<String, String> {
    let now = journal::now();
    if at > now + u64::from(DAY) * 60 {
        let text = text.unwrap_or("Reminder");
        return remind_later(at, text, sys, paths);
    }
    let before = reminders(sys)?;
    let minutes = minutes_until(at, now).to_string();
    let args: Vec<&str> = ["reminder", &minutes].into_iter().chain(text).collect();
    done(sys.run("omarchy", &words(&args)), "The reminder was not set")?;
    let new = reminders(sys)?.into_iter().find(|unit| !before.contains(unit)).ok_or("The reminder was not set.")?;
    if text == Some(WAKE) {
        Kept::note(&new, at, sys, paths);
    }
    Ok(new)
}

/// The time and the text of a reminder on another day, which may come from a saved plan.
fn far<'a>(deed: &Deed<'a>) -> Result<(u64, &'a str), String> {
    let [at, text] = deed.with else {
        return Err(format!("`{}` takes a time and a text", deed.card.id));
    };
    let latest = journal::now() + u64::from(FAR + 2) * u64::from(DAY) * 60;
    let at: u64 = at.parse().ok().filter(|at| *at <= latest).ok_or(format!("`{at}` is no time for that"))?;
    let fits = !text.trim().is_empty() && text.chars().count() <= 120 && !text.chars().any(char::is_control);
    fits.then_some((at, text.as_str())).ok_or("That text does not fit a reminder.".into())
}

/// Sets a reminder that is more than a day away. Omarchy counts minutes, and that count
/// stands still while the computer sleeps, so this one waits for a time on the clock.
fn remind_later(at: u64, text: &str, sys: &dyn System, paths: &Paths) -> Result<String, String> {
    let minutes = minutes_until(at, journal::now()) as u32;
    let one = Reminder {
        unit: new_name(minutes, sys)?,
        message: text.into(),
        minutes,
        at: at - at % 60,
    };
    remind_as(&one, sys, paths)?;
    Ok(one.unit)
}

/// Sets the reminders again that a restart or a logout took away. One whose time has
/// passed by now comes in a minute. Setup runs this at every login.
pub fn set_far_again(sys: &dyn System, paths: &Paths) {
    let all = Kept::all(paths);
    if all.iter().all(|one| one.text.is_none()) {
        return;
    }
    let Some(login) = login(sys) else { return };
    for one in all.iter().filter(|one| one.since != login) {
        let Some(text) = &one.text else { continue };
        let at = one.at.max(journal::now() + 60);
        if remind_at(at, Some(text), sys, paths).is_ok_and(|new| new != one.unit) {
            Kept::forget(&one.unit, paths);
        }
    }
}

/// The way back for a reminder that `runs` has set, or `None` for another command.
/// Omarchy puts the minutes and the unix time in the name of its timer.
pub fn set_since(runs: &[String], since: u64, sys: &dyn System) -> Option<Back> {
    let [what, minutes, ..] = runs else { return None };
    let minutes: u32 = minutes.parse().ok().filter(|_| what == "reminder")?;
    let start = format!("omarchy-reminder-{minutes}m-");
    let set_at = |unit: &str| unit.strip_prefix(&start)?.parse::<u64>().ok().filter(|at| *at >= since);
    let all = timers(&format!("{start}*"), sys).ok()?;
    let (_, unit) = all.into_iter().filter_map(|(unit, _)| Some((set_at(&unit)?, unit))).max()?;
    Some(timer_back("wake", json!({ "unit": unit })))
}

/// What goes off when a reminder comes that Makase set. Omarchy's own does the same, so
/// Omarchy lists this one and clears it like its own. The text is in the file, because
/// systemd would read a `$` in a command itself. One without a text has no file.
const RINGS: &str = r#"omarchy-notification-send -g 󰢌 "$(omarchy-i18n reminder.title)" "$(cat "$1" 2>/dev/null || omarchy-i18n --count "$2" reminder.minutesUp "$2")"; rm -f "$1"; omarchy-shell -q omarchy.indicators refresh >/dev/null 2>&1 || true"#;

/// Where Omarchy keeps what a reminder says.
fn message_file(unit: &str, paths: &Paths) -> PathBuf {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").filter(|_| !cfg!(test)).map(PathBuf::from);
    let none = || if cfg!(test) { paths.state_dir.clone() } else { "/tmp".into() };
    runtime.unwrap_or_else(none).join(format!("omarchy-reminders/{unit}.message"))
}

/// Sets a reminder for a second on the clock and under this name. Omarchy counts whole
/// minutes from now and always takes a new name. Undo needs the old one: the change
/// before it knows the reminder by that.
fn remind_as(one: &Reminder, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    let file = message_file(&one.unit, paths);
    if let Some(text) = one.text() {
        let written = std::fs::create_dir_all(file.parent().unwrap_or(&file)).and_then(|()| std::fs::write(&file, text));
        written.map_err(|why| format!("The reminder was not set: {why}."))?;
    }
    let runs = ["bash", "-c", RINGS, "bash", &file.to_string_lossy(), &one.minutes.to_string()];
    start(&one.unit, one.at, &[], &runs, sys).inspect_err(|_| {
        let _ = std::fs::remove_file(&file);
    })?;
    // One that is far away has to be set again after a restart, and that needs its text.
    if one.at > journal::now() + u64::from(DAY) * 60 {
        Kept::note_with(&one.unit, one.at, Some(one.text().unwrap_or("Reminder")), sys, paths);
    } else if one.text() == Some(WAKE) {
        Kept::note(&one.unit, one.at, sys, paths);
    }
    Ok(())
}

/// A name for a new reminder, as Omarchy makes them: how long it takes and when it was
/// set. Two may be set in one second.
fn new_name(minutes: u32, sys: &dyn System) -> Result<String, String> {
    let (taken, now) = (reminders(sys)?, journal::now());
    let mut names = (now..now + 60).map(|at| format!("omarchy-reminder-{minutes}m-{at}"));
    names.find(|name| !taken.contains(name)).ok_or("The reminder was not set.".into())
}

fn wake(at: u64, text: &str, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    let new = remind_at(at, Some(text), sys, paths)?;
    Ok(Done {
        back: Some(timer_back("wake", json!({ "unit": new }))),
        ..Done::default()
    })
}

/// The bar has a sign for reminders, which looks only when it is told to.
fn show_reminders(sys: &dyn System) {
    let _ = sys.run("omarchy-shell", &words(&["-q", "omarchy.indicators", "refresh"]));
}

// What is set: reminders, a shutdown and the end of do not disturb

const NONE_SET: &str = "No timer or reminder is set.";

/// One of them. Omarchy lists the reminders like this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Reminder {
    unit: String,
    /// Empty for one without words.
    #[serde(default)]
    message: String,
    /// How long it was to take when it was set.
    #[serde(default)]
    minutes: u32,
    at: u64,
}

impl Reminder {
    fn text(&self) -> Option<&str> {
        Some(self.message.trim()).filter(|text| !text.is_empty())
    }

    /// `"pasta"`, or "the 10 minute timer".
    fn name(&self) -> String {
        match (self.unit.as_str(), self.text()) {
            (SHUTDOWN, _) => "the shutdown".into(),
            (QUIET, _) => "do not disturb".into(),
            (_, Some(WAKE)) => "the alarm".into(),
            (_, Some(text)) => format!("\"{}\"", clean(text)),
            (_, None) => format!("the timer of {}", spoken_minutes(self.minutes)),
        }
    }

    fn shown(&self) -> String {
        let until = if self.unit == QUIET { "until" } else { "at" };
        format!("{} {until} {}", self.name(), day_and_time(self.at))
    }

    /// The words that somebody may name it by.
    fn words(&self) -> String {
        match self.unit.as_str() {
            SHUTDOWN => "shutdown shut down power off turn computer laptop pc machine that".into(),
            QUIET => "do not disturb dnd quiet focus silent".into(),
            _ => self.message.to_lowercase(),
        }
    }

    fn end(&self, sys: &dyn System, paths: &Paths) -> Result<(), String> {
        stop(&self.unit, sys, paths)?;
        if self.unit == QUIET {
            forget(paths);
            set_hush(false, sys)?;
        }
        Ok(())
    }

    /// Lets it go off at another time, and gives the name of its timer. There is always
    /// one, also when this fails. `minutes` is how long it takes then, in all.
    fn move_to(&self, at: u64, minutes: u32, sys: &dyn System, paths: &Paths) -> Result<String, String> {
        match self.unit.as_str() {
            SHUTDOWN => {
                stop(SHUTDOWN, sys, paths)?;
                shut_down_at(at, sys, paths).map_err(|why| or_else(why, start_again(Some(self.at), sys, paths)))?;
                Ok(SHUTDOWN.into())
            }
            QUIET => {
                hush_until(at, true, sys, paths).map_err(|why| or_else(why, self.set_again(sys, paths)))?;
                Ok(QUIET.into())
            }
            _ => {
                let new = Reminder {
                    unit: new_name(minutes, sys)?,
                    message: self.message.clone(),
                    minutes,
                    at,
                };
                remind_as(&new, sys, paths)?;
                stop(&self.unit, sys, paths).map_err(|why| or_else(why, stop(&new.unit, sys, paths)))?;
                Ok(new.unit)
            }
        }
    }

    /// Sets it as it was, under the name it had, if its time is still to come.
    fn set_again(&self, sys: &dyn System, paths: &Paths) -> Result<(), String> {
        match self.unit.as_str() {
            // Another one may have been set since then, and that is the newer wish.
            SHUTDOWN if ends_at(SHUTDOWN, sys)?.is_some() => Ok(()),
            SHUTDOWN => start_again(Some(self.at), sys, paths),
            QUIET => Hush { on: true, until: Some(self.at) }.put_back(sys, paths),
            _ if self.at > journal::now() && ends_at(&self.unit, sys)?.is_none() => remind_as(self, sys, paths),
            _ => Ok(()),
        }
    }
}

/// All reminders, the next one first.
fn all_set(sys: &dyn System) -> Result<Vec<Reminder>, String> {
    #[derive(Deserialize)]
    struct Listed {
        reminders: Vec<Reminder>,
    }
    let out = sys.ask("omarchy", &words(&["reminder", "show", "--json"])).ok().filter(|out| out.ok);
    let listed: Option<Listed> = out.and_then(|out| serde_json::from_str(&out.stdout).ok());
    let mut all = listed.ok_or("Omarchy did not say which reminders are set.")?.reminders;
    all.retain(|one| is_reminder(&one.unit));
    all.sort_by_key(|one| one.at);
    Ok(all)
}

/// True if there is one reminder and no more.
pub fn is_one_set(sys: &dyn System) -> bool {
    all_set(sys).is_ok_and(|all| all.len() == 1)
}

/// The reminders and Makase's own timers, the next one first. To the user all of
/// them are timers.
fn every(sys: &dyn System, paths: &Paths) -> Result<Vec<Reminder>, String> {
    let mut all = all_set(sys)?;
    for (unit, at) in timers("makase-*", sys)? {
        // One that somebody turned by hand since then has no end any more.
        if unit == SHUTDOWN || unit == QUIET && Hush::now(sys, paths)?.on && !was_turned(paths) {
            all.push(Reminder {
                unit,
                message: String::new(),
                minutes: 0,
                at,
            });
        }
    }
    all.sort_by_key(|one| one.at);
    Ok(all)
}

/// All that is set and how long each takes, in words.
pub fn all_told(sys: &dyn System, paths: &Paths) -> Result<String, String> {
    let all = every(sys, paths)?;
    Ok(if all.is_empty() { NONE_SET.into() } else { left(&all) })
}

/// Those a card is about.
fn fitting(deed: &Deed, all: &[Reminder]) -> Result<Vec<Reminder>, String> {
    let said = deed.with.last().ok_or("no reminder was named")?.as_str();
    let some = |fits: &dyn Fn(&Reminder) -> bool| all.iter().filter(|one| fits(one)).cloned().collect::<Vec<_>>();
    let reminders = some(&|one| is_reminder(&one.unit));
    // Nobody knows how long the others were to take.
    let all = if deed.card.id == "timer.again" { &reminders[..] } else { all };
    Ok(match said {
        // More time is mostly for the pasta. Without such a timer it is for what there is.
        ONLY if reminders.is_empty() || ["timer.stop", "timer.left_of"].contains(&deed.card.id) => all.to_vec(),
        ONLY | REMINDER => reminders,
        WAKING => some(&|one| one.text() == Some(WAKE)),
        ALARM if deed.card.id == "timer.left_of" => some(&|one| one.text() == Some(WAKE)),
        // Each reminder is an alarm to somebody who set no other.
        ALARM => Some(some(&|one| one.text() == Some(WAKE))).filter(|alarms| !alarms.is_empty()).unwrap_or(reminders),
        unit if is_unit(unit) => some(&|one| one.unit == unit),
        _ => named(said, all),
    })
}

/// True for a request with a word for a timer in it.
pub fn says_timer(request: &str) -> bool {
    const SAYS: &[&str] = &["timer", "remind", "alarm", "countdown", "wake"];
    let small = request.to_lowercase();
    SAYS.iter().any(|word| small.contains(word))
}

/// True if a reminder with this name is set.
pub fn is_set(said: &str, sys: &dyn System) -> bool {
    all_set(sys).is_ok_and(|all| !named(said, &all).is_empty())
}

/// The name of a timer, which a row has in place of words.
fn is_unit(said: &str) -> bool {
    is_reminder(said) || [SHUTDOWN, QUIET].contains(&said)
}

fn none_fits(deed: &Deed, all: &[Reminder]) -> String {
    let said = deed.with.last().map_or("", String::as_str);
    let what = match said {
        _ if all.is_empty() => return NONE_SET.into(),
        ALARM | WAKING => "No alarm is set.".into(),
        ONLY | REMINDER => "No reminder is set.".into(),
        unit if is_unit(unit) => "That one is not set any more.".into(),
        _ => format!("No reminder for \"{}\" is set.", clean(said)),
    };
    format!("{what} Set: {}.", shown_all(all))
}

/// The one that is meant, or a sentence for the user when that cannot be told.
fn one_of(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Result<Reminder, String>, String> {
    let all = every(sys, paths)?;
    let fitting = fitting(deed, &all)?;
    Ok(match &fitting[..] {
        [one] => Ok(one.clone()),
        [] => Err(none_fits(deed, &all)),
        several => Err(format!("{} timers fit: {}. Name the one you mean.", several.len(), shown_all(several))),
    })
}

/// True for a card that changes one of the timers that are set.
fn changes_one(card: &Card) -> bool {
    matches!(card.how, How::Do(_)) && card.slots.last().is_some_and(|(_, slot)| *slot == Slot::Reminder)
}

/// The same change for this timer.
fn about(one: &Reminder, says: String, reading: &Reading, card: &'static Card, here: &Here) -> Option<Reading> {
    let mut values = reading.values.clone();
    values.pop();
    values.push(Filled { id: one.unit.clone(), says });
    cards::act(card, values, reading.evidence, here).ok()
}

/// A change of a timer with the timer in its sentences. When several fit, these are
/// the rows to choose from.
pub fn told_which(read: Read, here: &Here) -> Read {
    /// More rows than this are no help.
    const MOST: usize = 6;
    let Read::One(reading) = &read else { return read };
    let Some(card) = reading.card.filter(|card| changes_one(card)) else { return read };
    // It was looked up already.
    if reading.values.last().is_some_and(|value| is_unit(&value.id)) {
        return read;
    }
    let with: Vec<String> = reading.values.iter().map(|value| value.id.clone()).collect();
    let found = every(here.sys, here.paths).and_then(|all| fitting(&Deed { card, with: &with, on: None }, &all));
    let Ok(found) = found else { return read };
    let about = |one: &Reminder, says: String| about(one, says, reading, card, here);
    match &found[..] {
        [one] => about(one, one.name()).map_or(read, Read::One),
        [_, _, ..] if found.len() <= MOST => Read::Which(found.iter().filter_map(|one| about(one, one.shown())).collect()),
        _ => read,
    }
}

/// The timers to choose from, when a change named one that is not set or fits too many
/// for rows. The plan says so, and the next words may be a name.
pub fn others(read: &Read, here: &Here) -> Option<Vec<Reading>> {
    let Read::One(reading) = read else { return None };
    let card = reading.card.filter(|card| changes_one(card))?;
    let with: Vec<String> = reading.values.iter().map(|value| value.id.clone()).collect();
    let all = every(here.sys, here.paths).ok()?;
    let fits = fitting(&Deed { card, with: &with, on: None }, &all).ok()?;
    let all = match fits.len() {
        0 => all,
        1 => return None,
        _ => fits,
    };
    (!all.is_empty()).then(|| all.iter().filter_map(|one| about(one, one.shown(), reading, card, here)).collect())
}

/// The one of `readings` that an answer to "which one?" names, such as "green tea", "the
/// 30 minute one" or "the shutdown". Which timers there are is looked up again.
pub fn chosen(request: &str, readings: &[Reading], here: &Here) -> Option<Reading> {
    let unit = |reading: &Reading| reading.values.last().filter(|_| reading.card.is_some_and(changes_one)).map(|value| value.id.clone());
    let units: Vec<String> = readings.iter().filter_map(unit).collect();
    let (words, ..) = answer_of(request);
    if units.is_empty() || words.is_empty() {
        return None;
    }
    let all = every(here.sys, here.paths).ok()?;
    let there: Vec<Reminder> = all.into_iter().filter(|one| units.contains(&one.unit)).collect();
    let [one] = &named(&words.join(" "), &there)[..] else { return None };
    let found = readings.iter().find(|reading| unit(reading).as_deref() == Some(&one.unit))?;
    Some(Reading {
        evidence: found.evidence.min(Evidence::Likely),
        ..found.clone()
    })
}

/// "No, I meant the pasta one" without the words around the name, and those on each side.
fn answer_of(request: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    const LEADS: &[&str] = &[
        "no", "oh", "sorry", "i", "mean", "meant", "want", "just", "only", "ok", "okay", "please", "it's", "its", "is", "and", "the", "my", "that", "this", "for", "about",
    ];
    const TAILS: &[&str] = &["one", "timer", "reminder", "alarm", "countdown", "please", "instead", "then"];
    let small = request.to_lowercase().replace('\u{2019}', "'");
    let edge = |c: char| !c.is_alphanumeric();
    let words: Vec<&str> = small.split_whitespace().map(|word| word.trim_matches(edge)).filter(|word| !word.is_empty()).collect();
    let leads = words.iter().take_while(|word| LEADS.contains(word)).count();
    let tails = words[leads..].iter().rev().take_while(|word| TAILS.contains(word)).count();
    let part = |from: usize, to: usize| words[from..to].iter().map(|word| word.to_string()).collect();
    let end = words.len() - tails;
    (part(leads, end), part(0, leads), part(end, words.len()))
}

/// How a request speaks of a shutdown that is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Names {
    /// "The shutdown" and "the one that turns the computer off", which are no order.
    Shutdown,
    /// "Shut down", "shutdown" and "the computer". After something about a timer these mean
    /// the shutdown that is set.
    Maybe,
}

pub fn names_the_shutdown(request: &str) -> Option<Names> {
    const THE: &[&str] = &["the", "my", "that", "this"];
    const THING: &[&str] = &["computer", "laptop", "pc", "machine"];
    const SAYS: &[&str] = &[
        "shutdown",
        "shut-down",
        "shut down",
        "power off",
        "power-off",
        "poweroff",
        "power down",
        "turn off",
        "switch off",
        "shutting down",
        "powering off",
        "turning off",
    ];
    // "The one that", "the timer which".
    const ONE: &[&str] = &["one", "timer", "countdown", "alarm"];
    let small = request.to_lowercase().replace('\u{2019}', "'");
    if small.trim_end().ends_with('?') || crate::slash::is(request) {
        return None;
    }
    let (rest, leads, tails) = answer_of(request);
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    let has_the = leads.last().is_some_and(|word| THE.contains(&word.as_str()));
    let is_one = tails.iter().any(|word| ONE.contains(&word.as_str()));
    let rest = match rest[..] {
        ["planned" | "scheduled" | "timed" | "pending", ref rest @ ..] => rest,
        ref rest => rest,
    };
    let line = rest.join(" ");
    if THING.contains(&line.as_str()) {
        return (has_the || is_one).then_some(Names::Maybe);
    }
    if SAYS.contains(&line.as_str()) {
        return Some(if has_the || is_one { Names::Shutdown } else { Names::Maybe });
    }
    // "One that shuts down the computer", with "the" in front.
    let [one, "that" | "which" | "to" | "for", ref does @ ..] = rest[..] else { return None };
    let verb = |word: &&str| {
        [
            "shut",
            "shuts",
            "turn",
            "turns",
            "switch",
            "switches",
            "power",
            "powers",
            "shutting",
            "turning",
            "switching",
            "powering",
        ]
        .contains(word)
    };
    let small = |word: &&str| verb(word) || THE.contains(word) || THING.contains(word) || ["off", "down", "everything", "it", "shutdown"].contains(word);
    let ends = does.iter().any(|word| ["off", "down", "shutdown"].contains(word));
    let is_computer =
        does.iter().any(|word| THING.contains(word)) || ["shut", "shuts", "shutting", "power", "powers", "powering"].contains(does.first()?) || ends && does.len() == 1;
    (ONE.contains(&one) && ends && is_computer && does.iter().all(small)).then_some(Names::Shutdown)
}

/// "The shutdown", right after something about a timer: the same change for the shutdown.
/// It never turns the computer off. `after` is the card of that change and its values,
/// and `is_done` says that the user pressed Enter on it.
pub fn for_the_shutdown(request: &str, after: &Subject, is_done: bool, here: &Here) -> Option<Read> {
    let names = names_the_shutdown(request)?;
    let is_set = ends_at(SHUTDOWN, here.sys).ok()?.is_some();
    if !is_set {
        return match names {
            Names::Maybe if !is_done => None,
            _ => Some(Read::Out("No shutdown is set. To turn the computer off now, type: shut down the computer".into())),
        };
    }
    let (card, mut values) = match after {
        // Nobody knows how long a shutdown was to take.
        Subject { card, values } if changes_one(card) && card.id != "timer.again" => (*card, values.clone()),
        _ => (
            cards::find("timer.stop")?,
            vec![Filled {
                id: String::new(),
                says: String::new(),
            }],
        ),
    };
    *values.last_mut()? = Filled {
        id: SHUTDOWN.into(),
        says: "the shutdown".into(),
    };
    Some(cards::act(card, values, Evidence::Likely, here).map_or_else(Read::Out, Read::One))
}

/// Whether this can only be an order to turn the computer off now, also right behind
/// something about a timer.
pub fn orders_a_shutdown(request: &str) -> bool {
    const SAYS: &[&str] = &["computer", "laptop", "pc", "machine", "system", "now", "everything"];
    request.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|word| SAYS.contains(&word))
}

/// For words right behind something about a timer that read as an order to shut down.
pub const NO_SHUTDOWN_NOW: &str = "Makase is not sure what you meant, so nothing was planned. To turn the computer off now, type: shut down the computer";

/// "No, the 30 minute one" right after a change of a timer: the same for another one.
pub fn another(request: &str, after: &Subject, here: &Here) -> Option<Reading> {
    let (name, leads, tails) = answer_of(request);
    let is_name = !name.is_empty() && !leads.is_empty() && !tails.is_empty() && changes_one(after.card);
    let all = every(here.sys, here.paths).ok().filter(|_| is_name)?;
    let [one] = &named(&name.join(" "), &all)[..] else { return None };
    let reading = Reading {
        card: Some(after.card),
        values: after.values.clone(),
        actions: Vec::new(),
        title: String::new(),
        done: String::new(),
        evidence: Evidence::Likely,
    };
    about(one, one.name(), &reading, after.card, here)
}

/// A change of a timer, or a question about one, that the next words may go on from.
#[derive(Debug, Clone)]
pub struct Subject {
    card: &'static Card,
    values: Vec<Filled>,
}

impl Subject {
    pub fn of(read: &Read) -> Option<Subject> {
        let reading = match read {
            Read::One(reading) => reading,
            Read::Which(readings) => readings.first()?,
            _ => return None,
        };
        let card = reading.card.filter(|card| is_about_timers(card.id))?;
        Some(Subject {
            card,
            values: reading.values.clone(),
        })
    }

    /// The same for a plan that was applied.
    pub fn done(actions: &[Action]) -> Option<Subject> {
        actions.iter().find_map(|action| match action {
            Action::Do { card, with, .. } if is_about_timers(card) => {
                let card = cards::find(card)?;
                let values = with.iter().zip(card.slots).map(|(id, (_, slot))| Filled {
                    id: id.clone(),
                    says: in_words(*slot, id),
                });
                Some(Subject { card, values: values.collect() })
            }
            Action::Cmd { argv } if argv == &["reminder", "clear"] => Some(Subject {
                card: cards::find("reminders.clear")?,
                values: Vec::new(),
            }),
            _ => None,
        })
    }
}

/// A value as the sentences of a plan say it. What was done notes only the id.
fn in_words(slot: Slot, id: &str) -> String {
    let number = id.parse::<u64>().ok();
    match (slot, number) {
        (Slot::Length | Slot::More, Some(seconds)) => spoken_minutes((seconds / 60) as u32),
        (Slot::Clock, Some(at)) => day_and_time(at),
        _ => id.into(),
    }
}

fn is_about_timers(card: &str) -> bool {
    card.starts_with("timer.") || card == "reminders.clear"
}

/// "Set the pasta timer to 10 minutes", when one of that name is set. Without one it asks
/// for a new timer, and `remind` reads that.
pub fn set_to(request: &str, here: &Here) -> Option<Read> {
    const RINGS: &[&str] = &["timer", "reminder", "alarm", "countdown"];
    let small = request.to_lowercase().replace('\u{2019}', "'");
    let edge = |c: char| ",.!?;:\"".contains(c);
    let words: Vec<&str> = small
        .split_whitespace()
        .map(|word| word.trim_matches(edge))
        .filter(|word| !word.is_empty() && *word != "please")
        .collect();
    let ["set" | "put", "the" | "my" | "that", ref rest @ ..] = words[..] else {
        return None;
    };
    let to = rest.iter().rposition(|word| ["to", "for", "at"].contains(word))?;
    let (named_by, long) = (&rest[..to], &rest[to + 1..]);
    let name = match named_by {
        [name @ .., ring] if RINGS.contains(ring) => name,
        [ring, "for" | "about" | "called" | "named", name @ ..] if RINGS.contains(ring) => name,
        _ => return None,
    };
    let (Took::Yes(long), Took::Yes(name)) = (length(long), which(name)) else { return None };
    let card = cards::find("timer.reset")?;
    let with = [long.id.clone(), name.id.clone()];
    let all = every(here.sys, here.paths).ok()?;
    let is_set = fitting(&Deed { card, with: &with, on: None }, &all).is_ok_and(|fits| fits.iter().any(|one| is_reminder(&one.unit)));
    let read = is_set.then(|| cards::act(card, vec![long, name], Evidence::Whole, here))?;
    Some(told_which(read.map_or_else(Read::Out, Read::One), here))
}

/// "Don't cancel the timer", which asks for nothing. Without this it reads like a text
/// to be reminded of.
pub fn stays(request: &str) -> bool {
    const ENDS: &[&str] = &[
        "cancel", "stop", "delete", "remove", "clear", "end", "kill", "drop", "turn", "switch", "reset", "restart", "pause", "change", "move", "touch",
    ];
    const RINGS: &[&str] = &["timer", "timers", "reminder", "reminders", "alarm", "alarms", "countdown"];
    let small = request.to_lowercase().replace('\u{2019}', "'");
    let words: Vec<&str> = small.split_whitespace().filter(|word| *word != "please").collect();
    let rest = match words[..] {
        ["don't" | "dont" | "never", ref rest @ ..] | ["do", "not", ref rest @ ..] => rest,
        _ => return false,
    };
    let more = |word: &&str| ["and", "but", "then"].contains(word) || word.ends_with(',');
    let last = rest.iter().rev().find(|word| !["off", "yet", "now"].contains(word));
    rest.len() > 1 && ENDS.contains(&rest[0]) && !rest.iter().any(more) && last.is_some_and(|word| RINGS.contains(&word.trim_end_matches(['.', '!'])))
}

/// How a sentence calls what a request did not name.
pub fn called(said: &str) -> &str {
    match said {
        ONLY => "the timer",
        "last" => "the last one",
        "next" => "the next one",
        said => said,
    }
}

fn shown_all(all: &[Reminder]) -> String {
    const MOST: usize = 5;
    let mut shown: Vec<String> = all.iter().take(MOST).map(Reminder::shown).collect();
    if all.len() > MOST {
        shown.push(format!("{} more", all.len() - MOST));
    }
    shown.join(", ")
}

/// "This ends the shutdown at 22:00, "pasta" at 15:10.", for the command that clears the
/// reminders. `Err` when none is set.
pub fn cleared(sys: &dyn System) -> Option<Result<String, &'static str>> {
    let all = all_set(sys).ok()?;
    Some(if all.is_empty() {
        Err("No reminder is set")
    } else {
        Ok(format!("This ends {}.", shown_all(&all)))
    })
}

fn plan_end(sys: &dyn System, paths: &Paths) -> Result<Planned, String> {
    let all = every(sys, paths)?;
    let lines: Vec<String> = all.iter().map(ends_by).collect();
    Ok(Planned {
        detail: lines.join("\n"),
        about: Some(format!("This ends {}.", shown_all(&all))),
        already: all.is_empty().then(|| NONE_SET.into()),
        ..Planned::default()
    })
}

/// The commands that end one.
fn ends_by(one: &Reminder) -> String {
    let stops = format!("systemctl --user stop {}.timer", one.unit);
    match one.unit.as_str() {
        QUIET => format!("omarchy-shell notifications setDnd off\n{stops}"),
        _ => stops,
    }
}

/// Those with these words in their text, of this length or at this time.
fn named(said: &str, all: &[Reminder]) -> Vec<Reminder> {
    const SMALL: &[&str] = &["the", "my", "a", "an", "about", "for", "to", "of", "at", "one"];
    let words: Vec<&str> = said.split(' ').filter(|word| !SMALL.contains(word)).collect();
    let some = |fits: &dyn Fn(&Reminder) -> bool| all.iter().filter(|one| fits(one)).cloned().collect::<Vec<_>>();
    match words[..] {
        [] => return Vec::new(),
        ["next" | "first"] => return all.first().cloned().into_iter().collect(),
        // The name ends in the time it was set.
        ["last" | "latest" | "newest"] => {
            return all
                .iter()
                .max_by_key(|one| one.unit.rsplit('-').next().and_then(|at| at.parse::<u64>().ok()))
                .cloned()
                .into_iter()
                .collect()
        }
        _ => {}
    }
    // "Tea" is the one that says tea and no more, also beside a green tea.
    let in_full = some(&|one| one.text().is_some_and(|text| text.to_lowercase() == said));
    if in_full.len() == 1 {
        return in_full;
    }
    let is_same = |one: &str, other: &str| one == other || one.len().min(other.len()) > 2 && (one.starts_with(other) || other.starts_with(one));
    let in_text = some(&|one| {
        let text: Vec<String> = one.words().split(|c: char| !c.is_alphanumeric()).map(String::from).collect();
        words.iter().all(|word| text.iter().any(|other| !other.is_empty() && is_same(word, other)))
    });
    if !in_text.is_empty() {
        return in_text;
    }
    if let Some(minutes) = length_of(said) {
        return some(&|one| f64::from(one.minutes) == minutes);
    }
    // "The 5pm one" is the one that comes when the clock shows that next. An alarm at 7
    // may come later than the next 7.
    const HALF: u64 = 12 * 60 * 60;
    let Took::Yes(time) = clock(&words) else { return Vec::new() };
    let next = time.id.parse::<u64>().unwrap_or_default();
    let at = |at: u64| some(&|one| one.at.abs_diff(at) < 60);
    Some(at(next)).filter(|some| !some.is_empty()).unwrap_or_else(|| at(next + HALF))
}

/// How long they still take, in words.
fn left(all: &[Reminder]) -> String {
    const MOST: usize = 5;
    let now = journal::now();
    let wait = |one: &Reminder| match one.at.saturating_sub(now) {
        seconds if seconds < 60 => "less than a minute".into(),
        seconds => spoken_minutes(((seconds + 30) / 60) as u32),
    };
    let line = |one: &Reminder| {
        let comes = if one.unit == QUIET { "ends" } else { "comes" };
        let line = format!("{} {comes} in {}, at {}.", one.name(), wait(one), day_and_time(one.at));
        let first = line.chars().next().map(|first| first.to_uppercase().collect::<String>()).unwrap_or_default();
        first + line.get(1..).unwrap_or_default()
    };
    let more = all.len().checked_sub(MOST + 1).map(|more| format!("{} more are set.", more + 1));
    all.iter().take(MOST).map(line).chain(more).collect::<Vec<_>>().join(" ")
}

/// The seconds in the first value of a card, which may come from a saved plan.
fn seconds_of(deed: &Deed) -> Result<u64, String> {
    let given = deed.with.first().and_then(|id| id.parse().ok());
    given
        .filter(|seconds| (60..=u64::from(DAY) * 60).contains(seconds))
        .ok_or(format!("`{}` takes a length", deed.card.id))
}

fn spoken_seconds(seconds: u64) -> String {
    spoken_minutes((seconds / 60) as u32)
}

/// When a reminder comes after the change, or why it cannot. `None` for one that goes.
fn moved_to(deed: &Deed, one: &Reminder) -> Result<Option<u64>, String> {
    let now = journal::now();
    let at = match deed.card.id {
        "timer.stop" => return Ok(None),
        "timer.more" | "timer.longer" => one.at + seconds_of(deed)?,
        "timer.shorter" => one.at.saturating_sub(seconds_of(deed)?),
        "timer.reset" => now + seconds_of(deed)?,
        "timer.again" => now + u64::from(one.minutes) * 60,
        _ => deed.with[0].parse().map_err(|_| format!("`{}` is no time for that", deed.with[0]))?,
    };
    // Omarchy's own range.
    if at < now + 30 {
        return Err(format!(
            "{} comes in {} already.",
            one.shown(),
            if one.at < now + 90 { "a minute".into() } else { spoken_seconds(one.at - now) }
        ));
    }
    let (most, far) = if is_reminder(&one.unit) {
        (FAR, "That can be 400 days away at most.")
    } else {
        (1, "That can be 24 hours away at most.")
    };
    if at > now + u64::from(most * DAY) * 60 {
        return Err(far.into());
    }
    Ok(Some(at))
}

/// How many minutes it takes after the change, counted from when it was set. That is the
/// name of a timer without words.
fn length_then(deed: &Deed, one: &Reminder, at: u64) -> u32 {
    match deed.card.id {
        "timer.reset" => seconds_of(deed).map_or(one.minutes, |seconds| (seconds / 60) as u32),
        "timer.again" => one.minutes,
        _ => {
            let more = (at as i64 - one.at as i64 + 30).div_euclid(60);
            one.minutes.saturating_add_signed(more as i32).max(1)
        }
    }
}

fn plan_reminder(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Planned, String> {
    let mut says = deed.with.to_vec();
    if deed.card.slots.len() > 1 {
        says[0] = match deed.card.slots[0].1 {
            Slot::Clock => deed.with[0].parse().ok().map_or(String::new(), day_and_time),
            _ => spoken_seconds(seconds_of(deed)?),
        };
    }
    let already = |says: Vec<String>, why: String| Planned {
        says,
        already: Some(why),
        ..Planned::default()
    };
    let one = match one_of(deed, sys, paths)? {
        Ok(one) => one,
        Err(why) => return Ok(already(says, why)),
    };
    if let Some(last) = says.last_mut() {
        *last = one.name();
    }
    let to = match moved_to(deed, &one) {
        Ok(to) => to,
        Err(why) => return Ok(already(says, why)),
    };
    let stops = ends_by(&one);
    let text = one.text().map_or(String::new(), |text| format!(" \"{}\"", clean(text)));
    // A wait from now would be another one by the time Enter comes.
    let fixed = !matches!(deed.card.id, "timer.reset" | "timer.again");
    Ok(Planned {
        says,
        detail: match to {
            None => stops,
            Some(at) if one.unit == SHUTDOWN => shown_timer(SHUTDOWN, &format!("<{}>", day_and_time(at)), SHUTDOWN_RUNS),
            Some(at) if one.unit == QUIET => shown_timer(QUIET, &format!("<{}>", day_and_time(at)), QUIET_RUNS),
            Some(at) => {
                let when = if fixed {
                    day_and_time(at)
                } else {
                    format!("in {}", spoken_minutes(length_then(deed, &one, at)))
                };
                format!("{}{text}\n{stops}", shown_timer("omarchy-reminder", &format!("<{when}>"), &["omarchy-notification-send"]))
            }
        },
        about: Some(match to {
            None => format!("This is {}.", one.shown()),
            Some(at) if one.unit == QUIET => format!("This is {}. It ends at {} then.", one.shown(), day_and_time(at)),
            Some(at) => format!("This is {}. It comes at {} then.", one.shown(), day_and_time(at)),
        }),
        ..Planned::default()
    })
}

/// The new one is set before the old one goes, so that there is always one.
fn change_reminder(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    let one = one_of(deed, sys, paths)??;
    let new = match moved_to(deed, &one)? {
        Some(at) => Some(one.move_to(at, length_then(deed, &one, at), sys, paths)?),
        None => {
            one.end(sys, paths)?;
            None
        }
    };
    show_reminders(sys);
    Ok(Done {
        back: Some(timer_back("reminder", json!({ "unit": new, "was": one }))),
        ..Done::default()
    })
}

/// Whether a text to be reminded of has a condition in it.
fn depends(text: &str) -> bool {
    text.split(' ').any(|word| ["if", "unless"].contains(&word))
}

/// "It comes at 15:10.", for the command that sets a reminder. The wait alone does not
/// say which 3 o'clock was understood.
pub fn comes_at(argv: &[String]) -> Option<String> {
    let [reminder, minutes, text @ ..] = argv else { return None };
    let minutes: u64 = minutes.parse().ok().filter(|_| reminder == "reminder")?;
    let time = day_and_time(journal::now() + minutes * 60);
    // Nothing here can look whether that is so.
    let depends = text.iter().any(|text| depends(text));
    // "Email Jonas when it goes off" is only a text here.
    let verbs = ["email", "mail", "message", "send", "post", "text", "reply"];
    let sends = |text: &String| {
        let words: Vec<String> = text.to_lowercase().split(' ').map(String::from).collect();
        // "Leave and text home" has it behind the first thing.
        (0..words.len()).any(|at| verbs.contains(&words[at].as_str()) && (at == 0 || ["and", "then"].contains(&words[at - 1].as_str())))
    };
    Some(match depends {
        true => format!("It comes at {time} in any case, because Makase cannot check the condition."),
        false if text.iter().any(sends) => format!("It comes at {time}. Makase sends nothing itself."),
        false => format!("It comes at {time}."),
    })
}

// Airplane mode

/// Which of the two are meant, or are on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Radios {
    wifi: bool,
    bluetooth: bool,
}

impl Radios {
    /// A computer without one of them has it off.
    fn now(sys: &dyn System, paths: &Paths) -> Result<Radios, String> {
        Ok(Radios {
            wifi: deed::plan(&wifi("net.wifi_off")?, sys, paths)?.already.is_none(),
            // Omarchy waits 2 seconds for an adapter that is not there.
            bluetooth: sys.has_bluetooth() && switch::flag(sys, &["bluetooth", "power", "is-on"]).ok_or("Omarchy did not say whether Bluetooth is on.")?,
        })
    }

    fn file(paths: &Paths) -> PathBuf {
        paths.state_dir.join("airplane.json")
    }

    /// What was on before airplane mode, if Makase turned that on and it still is.
    /// Once the user has turned all of it on by hand, that flight is over, and its
    /// note says nothing about the next one.
    fn kept(now: Radios, paths: &Paths) -> Option<Radios> {
        let kept: Radios = serde_json::from_str(&std::fs::read_to_string(Radios::file(paths)).ok()?).ok()?;
        if kept.but(now) == Radios::default() {
            let _ = Radios::keep(None, paths);
            return None;
        }
        Some(kept)
    }

    fn keep(was: Option<Radios>, paths: &Paths) -> Result<(), String> {
        let file = Radios::file(paths);
        let kept = match was {
            Some(was) => private_dir(&paths.state_dir).and_then(|()| cache::write(&file, &json!(was).to_string())),
            None => std::fs::remove_file(&file).or_else(|why| if why.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(why) }),
        };
        kept.map_err(|why| format!("Makase could not note what was on before: {why}"))
    }

    fn and(self, other: Radios) -> Radios {
        Radios {
            wifi: self.wifi || other.wifi,
            bluetooth: self.bluetooth || other.bluetooth,
        }
    }

    /// Those of them that are not in `other`.
    fn but(self, other: Radios) -> Radios {
        Radios {
            wifi: self.wifi && !other.wifi,
            bluetooth: self.bluetooth && !other.bluetooth,
        }
    }

    fn lines(self, to: &str) -> String {
        let wifi = self.wifi.then(|| format!("nmcli radio wifi {to}"));
        let bluetooth = self.bluetooth.then(|| format!("omarchy bluetooth power {to}"));
        wifi.into_iter().chain(bluetooth).collect::<Vec<_>>().join("\n")
    }

    /// Turns these on or off and leaves the other one alone. One that fails does
    /// not keep the other from it.
    fn turn(self, on: bool, sys: &dyn System, paths: &Paths) -> Result<(), String> {
        let wifi = || -> Result<(), String> { deed::run(&wifi(if on { "net.wifi_on" } else { "net.wifi_off" })?, sys, paths).map(|_| ()) };
        let wifi = if self.wifi { wifi() } else { Ok(()) };
        let bluetooth = if self.bluetooth { turn_bluetooth(on, sys) } else { Ok(()) };
        match (wifi, bluetooth) {
            (Err(why), bluetooth) => Err(or_else(why, bluetooth)),
            (Ok(()), bluetooth) => bluetooth,
        }
    }
}

fn wifi(card: &str) -> Result<Deed<'static>, String> {
    Deed::of(card, &[], None)
}

fn turn_bluetooth(on: bool, sys: &dyn System) -> Result<(), String> {
    let is = || switch::flag(sys, &["bluetooth", "power", "is-on"]);
    if is() == Some(on) {
        return Ok(());
    }
    let to = if on { "on" } else { "off" };
    done(sys.run("omarchy", &words(&["bluetooth", "power", to])), &format!("Bluetooth did not go {to}"))?;
    match wait(Duration::from_secs(1), || Ok(is() == Some(on)))? {
        true => Ok(()),
        false => Err(format!("Bluetooth did not go {to}.")),
    }
}

// The trash

/// How many files and folders are in it, also on other disks. A name with a line
/// break in it is written in another way in front.
fn in_trash(sys: &dyn System) -> Result<usize, String> {
    let out = sys.ask("gio", &words(&["trash", "--list"])).ok().filter(|out| out.ok);
    let out = out.ok_or("The trash could not be read.")?;
    Ok(out.stdout.lines().filter(|line| line.starts_with("trash:///")).count())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;
    use crate::reader;
    use crate::system::fake::temp_paths;
    use crate::system::Output;
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;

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
    fn a_plan_for_a_reminder_says_when_it_comes_and_what_it_does_not_do() {
        let says = |text: &str| comes_at(&["reminder", "20", text].map(String::from)).unwrap();
        assert!(says("call him").starts_with("It comes at ") && !says("call him").contains("Makase"));
        assert!(says("leave and text home").ends_with("Makase sends nothing itself."));
        assert!(!says("read the text").contains("Makase"));
        assert!(says("call him, if he has not called").contains("in any case"));
        assert!(says("email Jonas").ends_with("Makase sends nothing itself."));
        assert_eq!(comes_at(&["reminder", "show"].map(String::from)), None);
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
            ("7 am", 16 * 60 + 14, "07:00 tomorrow"),
            ("3pm", 14, "15:00"),
            ("half past 7", 4 * 60 + 44, "19:30"),
            ("20:15", 5 * 60 + 29, "20:15"),
            ("515", 2 * 60 + 29, "17:15"),
            ("515 pm", 2 * 60 + 29, "17:15"),
            ("630am", 15 * 60 + 44, "06:30 tomorrow"),
            ("1130pm", 8 * 60 + 44, "23:30"),
            ("half past three", 44, "15:30"),
            ("7am tmrw", 16 * 60 + 14, "07:00 tomorrow"),
            ("noon", 21 * 60 + 14, "12:00 tomorrow"),
            ("7 tomorrow morning", 16 * 60 + 14, "07:00 tomorrow"),
            ("tomorrow at 7", 16 * 60 + 14, "07:00 tomorrow"),
            ("1 tomorrow night", 34 * 60 + 14, "01:00 the day after tomorrow"),
        ] {
            assert_eq!(at(text), ((1_000_000 + minutes * 60).to_string(), says.into()), "{text}");
        }
        for text in ["tomorrow", "7 photos", "sunrise", "25:00", "7 am please"] {
            assert_eq!(at(text).0, "no", "{text}");
        }
    }

    #[test]
    fn nobody_is_woken_in_the_evening_unless_they_say_so() {
        let at = |text: &str, hour: u32| said(clock_at(&split(text), Some((hour * 60, 0)), 1_000_000));
        for (text, hour, minutes, says) in [
            ("me up at 7", 8, 23 * 60, "07:00 tomorrow"),
            ("me up at 7", 14, 17 * 60, "07:00 tomorrow"),
            ("me at 7", 14, 17 * 60, "07:00 tomorrow"),
            ("up at half past 6", 14, 16 * 60 + 30, "06:30 tomorrow"),
            ("wake at 7", 14, 17 * 60, "07:00 tomorrow"),
            ("wake up at 7", 14, 17 * 60, "07:00 tomorrow"),
            ("get up at 7", 14, 17 * 60, "07:00 tomorrow"),
            ("be up by 7", 14, 17 * 60, "07:00 tomorrow"),
            ("am up at 7", 14, 17 * 60, "07:00 tomorrow"),
            ("get me up at 7", 14, 17 * 60, "07:00 tomorrow"),
            ("Me up at 7", 5, 2 * 60, "07:00"),
            ("me up at 7 pm", 14, 5 * 60, "19:00"),
            ("me up at 19:00", 14, 5 * 60, "19:00"),
            ("me up at 2", 13, 60, "14:00"),
            ("me up at noon", 14, 22 * 60, "12:00 tomorrow"),
            ("me up tomorrow at 7", 14, 17 * 60, "07:00 tomorrow"),
            // Without those words the next one counts.
            ("7", 14, 5 * 60, "19:00"),
        ] {
            assert_eq!(at(text, hour), ((1_000_000 + minutes * 60).to_string(), says.into()), "{text} at {hour}");
        }
        // At 14:00:40.
        let nap = said(clock_at(&split("me up in 20 minutes"), Some((14 * 60, 40)), 1_000_000));
        assert_eq!(nap, ("1001200".into(), "14:20".into()));
        let late = said(clock_at(&split("me in 20 minutes"), Some((23 * 60 + 50, 0)), 1_000_000));
        assert_eq!(late, ("1001200".into(), "00:10 tomorrow".into()));
        for text in ["me up", "me", "up", "me up at 7 photos", "in 20 minutes", "me in 20 photos", "me up in", "get", "wake"] {
            assert_eq!(at(text, 14).0, "no", "{text}");
        }
        // These are about something else.
        for text in ["get 5", "be at 5", "be 5", "am 5", "get me 5", "get in 20 minutes"] {
            assert_eq!(at(text, 14).0, "no", "{text}");
        }
    }

    #[test]
    fn the_next_hour_is_a_length() {
        for (text, id) in [("the next hour", "3600"), ("the next 30 minutes", "1800"), ("the next minute", "60")] {
            assert_eq!(said(length(&split(text))).0, id, "{text}");
        }
        for text in ["the next", "the next one", "next hour", "the hour"] {
            assert_eq!(said(length(&split(text))).0, "no", "{text}");
        }
    }

    #[test]
    fn the_samples_are_read() {
        assert!(LENGTHS.iter().all(|text| matches!(length(&split(text)), Took::Yes(_))));
        assert!(CLOCKS.iter().all(|text| matches!(clock(&split(text)), Took::Yes(_))));
    }

    /// A desktop with timers that never go off.
    struct Desk {
        quiet: Cell<bool>,
        /// The name of each, and its unix time.
        timers: RefCell<BTreeMap<String, u64>>,
        /// What each reminder says, with those that are gone.
        texts: RefCell<BTreeMap<String, String>>,
        wifi: Cell<bool>,
        bluetooth: Cell<bool>,
        has_bluetooth: bool,
        trash: Cell<usize>,
        /// Omarchy takes its time to note that do not disturb changed.
        writes_late: bool,
        /// A command with this in it says `ok` and does nothing.
        stuck: Cell<&'static str>,
        calls: RefCell<Vec<String>>,
        /// When the systemd of this login started.
        login: Cell<u64>,
        paths: Paths,
    }

    fn desk() -> Desk {
        Desk {
            quiet: Cell::new(false),
            timers: RefCell::default(),
            texts: RefCell::default(),
            wifi: Cell::new(true),
            bluetooth: Cell::new(true),
            has_bluetooth: true,
            trash: Cell::new(3),
            writes_late: false,
            stuck: Cell::new("nothing"),
            calls: RefCell::default(),
            login: Cell::new(1000),
            paths: temp_paths(),
        }
    }

    impl System for Desk {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let line = format!("{program} {}", args.join(" "));
            self.calls.borrow_mut().push(line.clone());
            let ends = |ok: bool, stdout: &str| {
                Ok(Output {
                    ok,
                    stdout: stdout.into(),
                    ..Output::default()
                })
            };
            if line.contains(self.stuck.get()) {
                return ends(true, "");
            }
            match (program, args.as_slice()) {
                ("omarchy-shell", ["notifications", "isDnd"]) => ends(true, if self.quiet.get() { "on\n" } else { "off\n" }),
                ("omarchy-shell", ["notifications", "setDnd", to]) => {
                    if self.quiet.replace(*to == "on") != (*to == "on") {
                        self.omarchy_writes(0);
                    }
                    ends(true, "")
                }
                ("omarchy-shell", ["-q", "omarchy.indicators", "refresh"]) => ends(true, ""),
                ("systemctl", ["--user", "list-timers", "--all", "--output=json", like]) => {
                    let like = like.strip_suffix(".timer").unwrap();
                    let fits = |name: &str| like.strip_suffix('*').map_or(name == like, |start| name.starts_with(start));
                    let timers = self.timers.borrow();
                    let rows = timers.iter().filter(|(name, _)| fits(name));
                    let rows =
                        rows.map(|(name, at)| json!({ "next": at * 1_000_000, "left": 1, "last": 0, "unit": format!("{name}.timer"), "activates": format!("{name}.service") }));
                    ends(true, &Value::from(rows.collect::<Vec<_>>()).to_string())
                }
                ("systemctl", ["--user", "show", "--property=UserspaceTimestamp", "--timestamp=unix"]) => ends(true, &format!("UserspaceTimestamp=@{}\n", self.login.get())),
                ("systemctl", ["--user", "stop", unit]) => ends(self.timers.borrow_mut().remove(unit.strip_suffix(".timer").unwrap()).is_some(), ""),
                ("systemd-run", _) => {
                    let option = |name: &str| args.iter().find_map(|arg| arg.strip_prefix(name)).unwrap();
                    let at = option("--on-calendar=@").parse().unwrap();
                    let new = self.timers.borrow_mut().insert(option("--unit=").into(), at).is_none();
                    // systemd takes no second unit of one name.
                    ends(new, "")
                }
                ("omarchy", ["reminder", "show", "--json"]) => {
                    let (timers, texts) = (self.timers.borrow(), self.texts.borrow());
                    let text = |name: &str| std::fs::read_to_string(message_file(name, &self.paths)).ok().or(texts.get(name).cloned());
                    let all = timers.iter().filter(|(name, _)| is_reminder(name));
                    let minutes = |name: &str| name["omarchy-reminder-".len()..].split('m').next().unwrap().parse::<u32>().unwrap();
                    let all = all.map(|(name, at)| json!({ "unit": name, "message": text(name).unwrap_or_default(), "minutes": minutes(name), "at": at, "label": "x" }));
                    ends(true, &json!({ "count": 1, "reminders": all.collect::<Vec<_>>() }).to_string())
                }
                ("omarchy", ["reminder", minutes, text @ ..]) => {
                    let seconds = minutes.parse::<u64>().unwrap() * 60;
                    let name = format!("omarchy-reminder-{minutes}m-{}", 100 + self.texts.borrow().len());
                    self.texts.borrow_mut().insert(name.clone(), text.concat());
                    self.timers.borrow_mut().insert(name, journal::now() + seconds);
                    ends(true, "")
                }
                ("omarchy", ["bluetooth", "power", "is-on"]) => ends(self.bluetooth.get(), ""),
                ("omarchy", ["bluetooth", "power", to]) => {
                    self.bluetooth.set(*to == "on");
                    ends(true, "")
                }
                ("env", ["LC_ALL=C", "nmcli", "radio", "wifi"]) => ends(true, if self.wifi.get() { "enabled\n" } else { "disabled\n" }),
                ("env", ["LC_ALL=C", "nmcli", "radio", "wifi", to]) => {
                    self.wifi.set(*to == "on");
                    ends(true, "")
                }
                ("env", ["LC_ALL=C", "nmcli", "-t", "-f", "TYPE", "device"]) => ends(true, "wifi\nloopback\n"),
                ("gio", ["trash", "--list"]) => ends(true, &"trash:///a.txt\t/home/me/a.txt\n".repeat(self.trash.get())),
                ("gio", ["trash", "--empty"]) => {
                    self.trash.set(0);
                    ends(true, "")
                }
                other => panic!("{other:?}"),
            }
        }

        fn has_bluetooth(&self) -> bool {
            self.has_bluetooth
        }
    }

    impl Desk {
        fn plan(&self, card: &str, with: &[&str]) -> Planned {
            plan(&Deed::of(card, &words(with), None).unwrap(), self, &self.paths).unwrap()
        }

        fn about(&self, card: &str, with: &[&str]) -> String {
            self.plan(card, with).about.unwrap_or_default()
        }

        fn told(&self, card: &str, with: &[&str]) -> String {
            let deed = Deed {
                card: crate::cards::find(card).unwrap(),
                with: &words(with),
                on: None,
            };
            tell(&deed, self, &self.paths).unwrap().text
        }

        fn already(&self, card: &str) -> String {
            self.plan(card, &[]).already.expect("there is something to do")
        }

        /// Runs it as `apply` does, and gives the way back after a trip through
        /// the journal.
        fn apply(&self, card: &str, with: &[&str]) -> Result<Back, String> {
            let with = words(with);
            let deed = Deed::of(card, &with, None).unwrap();
            assert_eq!(self.plan(card, &with.iter().map(String::as_str).collect::<Vec<_>>()).already, None);
            let way = way_back(&deed, self, &self.paths)?;
            let done = run(&deed, self, &self.paths)?;
            let way = done.back.unwrap_or(way);
            Ok(serde_json::from_str(&serde_json::to_string(&way).unwrap()).unwrap())
        }

        fn undo(&self, way: Back) -> Result<(), String> {
            if let Some(says) = is_gone(&way, self) {
                return Err(says);
            }
            let Back::Deed { owner, what, on, was } = way else { panic!("{way:?}") };
            assert!(owner == "timer" && knows(&what));
            back(&what, on.as_ref(), &was, self, &self.paths)
        }

        /// Omarchy notes that do not disturb changed, so many seconds from now.
        fn omarchy_writes(&self, seconds: u64) {
            let file = omarchys_note(&self.paths);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            if self.writes_late && file.exists() {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(100));
                    std::fs::write(file, "{}").unwrap();
                });
                return;
            }
            std::fs::write(&file, "{}").unwrap();
            let file = std::fs::File::options().write(true).open(file).unwrap();
            file.set_modified(SystemTime::now() + Duration::from_secs(seconds)).unwrap();
        }

        /// The last command that set a timer.
        fn set_by(&self) -> String {
            self.calls.borrow().iter().rfind(|call| call.starts_with("systemd-run")).unwrap().clone()
        }

        fn ran(&self, line: &str) -> bool {
            self.calls.borrow().iter().any(|call| call.starts_with(line))
        }

        /// The seconds until a timer goes off, rounded to ten.
        fn left(&self, unit: &str) -> Option<u64> {
            let left = self.timers.borrow().get(unit)?.saturating_sub(journal::now());
            Some((left + 5) / 10 * 10)
        }

        /// Is airplane mode's own file there?
        fn kept(&self) -> Option<Radios> {
            serde_json::from_str(&std::fs::read_to_string(Radios::file(&self.paths)).ok()?).ok()
        }

        fn radios(&self) -> (bool, bool) {
            (self.wifi.get(), self.bluetooth.get())
        }
    }

    #[test]
    fn a_new_time_is_the_one_near_the_old_one() {
        let day = u64::from(DAY) * 60;
        let hour_of = |took: Took| match took {
            Took::Yes(time) => minutes_to(time.id.parse().unwrap()).unwrap() / 60 % 24,
            _ => panic!("no time"),
        };
        let id = |took: Took| match took {
            Took::Yes(time) => time.id.parse::<u64>().unwrap(),
            _ => panic!("no time"),
        };
        for (old, new, hour) in [
            ("7 am", "8", 8),
            ("7 pm", "8", 20),
            ("11 am", "1", 13),
            ("10 pm", "11", 23),
            ("7 am", "half past 6", 6),
            ("7 am", "8 pm", 20),
        ] {
            let old = id(clock(&old.split(' ').collect::<Vec<_>>()));
            let new: Vec<&str> = new.split(' ').collect();
            assert_eq!(hour_of(clock_near(&new, old)), hour, "{new:?}");
            if new != ["8", "pm"] {
                assert!(id(clock_near(&new, old)).abs_diff(old) < day / 4, "{new:?}");
            }
        }
        assert!(matches!(clock_near(&["nord"], 0), Took::No));
    }

    #[test]
    fn a_reminder_is_found_by_its_time() {
        let now = journal::now();
        for hours in 1..24 {
            let one = |unit: &str, at: u64| Reminder {
                unit: unit.into(),
                message: "Wake up".into(),
                minutes: 7,
                at,
            };
            let at = (now / 60 + hours * 60) * 60;
            let all = [one("a", now + 300), one("b", at + 20), one("c", at + 1200)];
            let name = by_its_time(at).unwrap();
            let found: Vec<String> = named(&name, &all).into_iter().map(|one| one.unit).collect();
            assert_eq!(found, ["b"], "{name}");
        }
    }

    /// The reminders that are set, as minutes until each and its text.
    fn all_left(desk: &Desk) -> Vec<String> {
        let now = journal::now();
        all_set(desk)
            .unwrap()
            .iter()
            .map(|one| format!("{} {}", (one.at - now + 30) / 60, one.message).trim_end().into())
            .collect()
    }

    fn remind(desk: &Desk, minutes: &str, text: &str) {
        desk.run("omarchy", &words(&["reminder", minutes, text])).unwrap();
    }

    #[test]
    fn a_reminder_that_is_set_goes_moves_and_comes_back() {
        for (card, with, after) in [
            ("timer.stop", vec!["pasta"], vec!["20 laundry"]),
            ("timer.stop", vec!["10 minute"], vec!["20 laundry"]),
            ("timer.stop", vec!["next"], vec!["20 laundry"]),
            ("timer.stop", vec!["last"], vec!["10 cook the Pasta"]),
            ("timer.more", vec!["300", "pasta"], vec!["15 cook the Pasta", "20 laundry"]),
            ("timer.longer", vec!["3600", "the laundry"], vec!["10 cook the Pasta", "80 laundry"]),
            ("timer.shorter", vec!["300", "pasta"], vec!["5 cook the Pasta", "20 laundry"]),
            ("timer.reset", vec!["1800", "pasta"], vec!["20 laundry", "30 cook the Pasta"]),
            ("timer.again", vec!["pasta"], vec!["10 cook the Pasta", "20 laundry"]),
        ] {
            let desk = desk();
            remind(&desk, "10", "cook the Pasta");
            remind(&desk, "20", "laundry");
            assert!(desk.about(card, &with).starts_with("This is \""), "{card}");
            let way = desk.apply(card, &with).unwrap();
            assert_eq!(all_left(&desk), after, "{card} {with:?}");
            desk.undo(way).unwrap();
            assert_eq!(all_left(&desk), ["10 cook the Pasta", "20 laundry"], "{card} {with:?}");
        }
    }

    #[test]
    fn a_second_undo_finds_the_reminder_that_the_first_one_set_again() {
        let pasta = || vec!["10 pasta".to_string(), "20 laundry".into()];
        for (first, then) in [
            (("timer.more", vec!["300", "pasta"]), ("timer.stop", vec!["pasta"])),
            (("timer.more", vec!["300", "pasta"]), ("timer.more", vec!["600", "pasta"])),
            (("timer.longer", vec!["3600", "pasta"]), ("timer.shorter", vec!["600", "pasta"])),
        ] {
            let desk = desk();
            remind(&desk, "10", "pasta");
            remind(&desk, "20", "laundry");
            // Each change is taken back twice, and the last time by way of two new names.
            for _ in 0..2 {
                let one = desk.apply(first.0, &first.1).unwrap();
                let between = all_left(&desk);
                let other = desk.apply(then.0, &then.1).unwrap();
                desk.undo(other).unwrap();
                assert_eq!(all_left(&desk), between, "{first:?} {then:?}");
                desk.undo(one).unwrap();
                assert_eq!(all_left(&desk), pasta(), "{first:?} {then:?}");
            }
        }
    }

    #[test]
    fn a_reminder_moves_to_a_time_of_day() {
        let desk = desk();
        remind(&desk, "10", "");
        let at = (journal::now() + 7200).to_string();
        assert!(desk.about("timer.move", &[&at, ONLY]).starts_with("This is the timer of 10 minutes at "));
        desk.apply("timer.move", &[&at, ONLY]).unwrap();
        assert_eq!(all_left(&desk), ["120"]);
    }

    #[test]
    fn a_reminder_that_cannot_be_told_is_asked_about() {
        let desk = desk();
        let already = |card: &str, with: &[&str]| desk.plan(card, with).already.unwrap();
        assert_eq!(already("timer.stop", &["pasta"]), NONE_SET);
        assert_eq!(already("timer.more", &["300", ONLY]), NONE_SET);
        remind(&desk, "10", "pasta");
        remind(&desk, "20", "pasta sauce");
        assert!(already("timer.stop", &["laundry"]).starts_with("No reminder for \"laundry\" is set. Set: \"pasta\" at "));
        assert!(already("timer.more", &["300", ONLY]).starts_with("2 timers fit: \"pasta\" at "));
        assert!(already("timer.shorter", &["900", "10 minute"]).contains("already"));
        // More than a day away is no reason to refuse it.
        assert_eq!(desk.plan("timer.more", &["86400", "sauce"]).already, None);
    }

    #[test]
    fn an_undo_after_the_reminder_came_sets_no_second_one() {
        let desk = desk();
        remind(&desk, "10", "pasta");
        let way = desk.apply("timer.more", &["300", ONLY]).unwrap();
        desk.timers.borrow_mut().clear();
        assert_eq!(desk.undo(way).unwrap_err(), NOT_SET);
        assert!(all_left(&desk).is_empty());
    }

    /// Each undo sets the reminder again under the name it had, and the change before
    /// that one knows it by this name.
    #[test]
    fn each_change_of_one_reminder_goes_back_by_itself() {
        let later = (journal::now() / 60 * 60 + 7200).to_string();
        for steps in [
            vec![("timer.longer", vec!["600", "pasta"]), ("timer.stop", vec!["pasta"])],
            vec![("timer.more", vec!["600", "pasta"]), ("timer.more", vec!["300", "pasta"])],
            vec![
                ("timer.move", vec![later.as_str(), "pasta"]),
                ("timer.shorter", vec!["600", "pasta"]),
                ("timer.stop", vec!["pasta"]),
            ],
            vec![("timer.reset", vec!["1800", "pasta"]), ("timer.again", vec!["pasta"]), ("timer.stop_all", vec![])],
        ] {
            let desk = desk();
            remind(&desk, "20", "pasta");
            remind(&desk, "35", "");
            let mut ways = Vec::new();
            for (card, with) in &steps {
                let before = all_set(&desk).unwrap();
                ways.push((before, desk.apply(card, with).unwrap()));
            }
            for (before, way) in ways.into_iter().rev() {
                desk.undo(way).unwrap();
                assert_eq!(all_set(&desk).unwrap(), before, "{steps:?}");
            }
        }
    }

    #[test]
    fn undo_reverses_no_timer_that_is_gone() {
        let desk = desk();
        remind(&desk, "10", "pasta");
        let canceled = desk.apply("timer.stop", &["pasta"]).unwrap();
        let Back::Deed { owner, what, on, mut was } = canceled else { panic!() };
        was["was"]["at"] = (journal::now() - 5).into();
        let canceled = Back::Deed { owner, what, on, was };
        assert_eq!(desk.undo(canceled).unwrap_err(), "Its time has passed by now, so it is not set again");
        // The timer that a card counted on was taken out with another program.
        desk.apply("power.later", &["1200"]).unwrap();
        let way = desk.apply("timer.more", &["300", "shutdown"]).unwrap();
        desk.timers.borrow_mut().clear();
        assert_eq!(desk.undo(way).unwrap_err(), "That shutdown is not set any more");
        desk.apply("power.later", &["1200"]).unwrap();
        let way = desk.apply("timer.stop", &["shutdown"]).unwrap();
        desk.apply("power.later", &["2400"]).unwrap();
        assert_eq!(desk.undo(way).unwrap_err(), "Another shutdown is set by now, and that one stays");
        assert_eq!(desk.left(SHUTDOWN), Some(2400));
        let way = desk.apply("quiet.for", &["600"]).unwrap();
        desk.timers.borrow_mut().clear();
        desk.quiet.set(false);
        assert_eq!(desk.undo(way).unwrap_err(), "Do not disturb is off already");
    }

    /// Omarchy counts whole minutes, and the seconds added up.
    #[test]
    fn a_change_is_exact_and_leaves_no_file() {
        let desk = desk();
        remind(&desk, "20", "pasta");
        let at = |desk: &Desk| all_set(desk).unwrap()[0].at;
        *desk.timers.borrow_mut().values_mut().next().unwrap() -= 77;
        let old = at(&desk);
        desk.apply("timer.more", &["300", "pasta"]).unwrap();
        assert_eq!(at(&desk), old + 300);
        desk.apply("timer.shorter", &["600", "pasta"]).unwrap();
        assert_eq!(at(&desk), old - 300);
        let files = || std::fs::read_dir(desk.paths.state_dir.join("omarchy-reminders")).unwrap().count();
        assert_eq!(files(), 1);
        desk.apply("timer.stop", &["pasta"]).unwrap();
        assert_eq!(files(), 0);
    }

    #[test]
    fn a_timer_without_words_keeps_its_length_as_its_name() {
        let desk = desk();
        remind(&desk, "20", "");
        *desk.timers.borrow_mut().values_mut().next().unwrap() -= 7 * 60;
        let way = desk.apply("timer.stop", &["20 minute"]).unwrap();
        desk.undo(way).unwrap();
        let way = desk.apply("timer.more", &["600", "20 minute"]).unwrap();
        assert!(desk.about("timer.stop", &["30 minute"]).starts_with("This is the timer of 30 minutes at "));
        desk.undo(way).unwrap();
        assert!(desk.about("timer.stop", &["20 minute"]).starts_with("This is the timer of 20 minutes at "));
    }

    #[test]
    fn a_reminder_that_says_no_more_than_the_word_comes_first() {
        let desk = desk();
        remind(&desk, "20", "Tea");
        remind(&desk, "30", "green tea");
        assert!(desk.about("timer.stop", &["tea"]).starts_with("This is \"Tea\" at "));
        assert!(desk.about("timer.stop", &["green"]).starts_with("This is \"green tea\" at "));
        remind(&desk, "40", "tea");
        assert!(desk.plan("timer.stop", &["tea"]).already.unwrap().starts_with("3 timers fit: "));
    }

    #[test]
    fn an_answer_names_one_of_the_timers() {
        let kit = Kit::new();
        let desk = desk();
        let here = Here {
            sys: &desk,
            paths: &desk.paths,
            ..kit.here()
        };
        for (minutes, text) in [("20", "tea"), ("30", "green tea"), ("40", "tea with anna"), ("50", "")] {
            remind(&desk, minutes, text);
        }
        desk.apply("power.later", &["7200"]).unwrap();
        let ask = |request: &str| match crate::read_cards(request, &here) {
            Read::Which(readings) => readings,
            read => others(&read, &here).unwrap_or_else(|| panic!("{request}: {read:?}")),
        };
        for (request, answer, name) in [
            ("cancel the timer", "green tea", "\"green tea\""),
            ("cancel the timer", "no, the green tea one", "\"green tea\""),
            ("cancel the timer", "the 30 minute one", "\"green tea\""),
            ("cancel the timer", "the one with anna", "\"tea with anna\""),
            ("cancel the timer", "the 50 minute timer", "the timer of 50 minutes"),
            ("cancel the timer", "i meant the shutdown", "the shutdown"),
            ("cancel the timer", "the one that shuts down", "the shutdown"),
            ("cancel the timer", "the computer one", "the shutdown"),
            ("cancel the coffee timer", "just tea", "\"tea\""),
            ("add 5 minutes to the coffee timer", "tea", "\"tea\""),
        ] {
            let one = chosen(answer, &ask(request), &here).unwrap_or_else(|| panic!("{request}, {answer}"));
            assert!(one.title.contains(name) && one.evidence <= Evidence::Likely, "{request}, {answer}: {}", one.title);
        }
        for answer in ["tokyo night", "cancel the tea timer", "the coffee one", "the timer", "volume 40"] {
            assert!(chosen(answer, &ask("cancel the timer"), &here).is_none(), "{answer}");
        }
    }

    #[test]
    fn the_shutdown_is_never_an_order_to_shut_down() {
        for (text, names) in [
            ("the shutdown", Some(Names::Shutdown)),
            ("The shut down.", Some(Names::Shutdown)),
            ("no, i meant the shutdown", Some(Names::Shutdown)),
            ("the scheduled shutdown", Some(Names::Shutdown)),
            ("the shutdown one please", Some(Names::Shutdown)),
            ("shutdown timer", Some(Names::Shutdown)),
            ("the one that shuts down", Some(Names::Shutdown)),
            ("the one that turns the computer off", Some(Names::Shutdown)),
            ("the timer that shuts the computer down", Some(Names::Shutdown)),
            ("the one for shutting down", Some(Names::Shutdown)),
            ("shutdown", Some(Names::Maybe)),
            ("shut down", Some(Names::Maybe)),
            ("the computer", Some(Names::Maybe)),
            ("the computer one", Some(Names::Maybe)),
            ("shut down the computer", None),
            ("shut down now", None),
            ("turn off the computer", None),
            ("shut down in 20 minutes", None),
            ("the shutdown is annoying", None),
            ("the one that turns off the lamp", None),
            ("computer", None),
            ("the timer", None),
            ("when is the shutdown?", None),
        ] {
            assert_eq!(names_the_shutdown(text), names, "{text}");
        }
        let kit = Kit::new();
        let desk = desk();
        let here = Here {
            sys: &desk,
            paths: &desk.paths,
            ..kit.here()
        };
        for text in ["the shutdown", "the shutdown timer", "i meant the shutdown"] {
            let Read::One(read) = crate::read_cards(text, &here) else { panic!("{text}") };
            assert_eq!((read.card.unwrap().id, read.actions.len()), ("power.when", 0), "{text}");
        }
    }

    #[test]
    fn a_shutdown_behind_something_about_a_timer_is_the_one_that_is_set() {
        let kit = Kit::new();
        let desk = desk();
        let here = Here {
            sys: &desk,
            paths: &desk.paths,
            ..kit.here()
        };
        let subject = |request: &str| Subject::of(&crate::read_cards(request, &here)).unwrap();
        let (stop, more) = (subject("cancel the timer"), subject("add 5 minutes to the timer"));
        let clear = Subject::done(&[Action::Cmd {
            argv: words(&["reminder", "clear"]),
        }])
        .unwrap();
        let says = |text: &str, on: &Subject, is_done: bool| match for_the_shutdown(text, on, is_done, &here) {
            None => "no".to_string(),
            Some(Read::One(read)) => format!(
                "{} {}",
                read.card.unwrap().id,
                read.values.iter().map(|value| value.id.as_str()).collect::<Vec<_>>().join(" ")
            ),
            Some(Read::Out(why)) => why.split('.').next().unwrap().into(),
            Some(read) => panic!("{read:?}"),
        };
        assert_eq!(says("shutdown", &stop, false), "no", "nobody pressed Enter, and it may be an order");
        assert_eq!(says("shutdown", &stop, true), "No shutdown is set");
        assert_eq!(says("the shutdown", &stop, false), "No shutdown is set");
        desk.apply("power.later", &["7200"]).unwrap();
        for text in ["shutdown", "shut down", "the shutdown", "the computer one", "the one that turns the computer off"] {
            for (on, wanted) in [
                (&stop, "timer.stop makase-shutdown"),
                (&clear, "timer.stop makase-shutdown"),
                (&more, "timer.more 300 makase-shutdown"),
            ] {
                let is = says(text, on, false);
                assert!(is == wanted || is == wanted.replace("more", "longer"), "{text}: {is}");
            }
        }
        assert_eq!(says("shut down the computer", &stop, true), "no");
    }

    #[test]
    fn the_same_change_goes_to_another_timer() {
        let kit = Kit::new();
        let desk = desk();
        let here = Here {
            sys: &desk,
            paths: &desk.paths,
            ..kit.here()
        };
        remind(&desk, "30", "green tea");
        remind(&desk, "40", "tea with anna");
        let on = Subject::done(&[Action::Do {
            card: "timer.longer".into(),
            with: words(&["300", "last"]),
            on: None,
        }])
        .unwrap();
        for (request, wanted) in [
            ("the 30 minute one", "Add 5 minutes to \"green tea\""),
            ("no, i meant the anna one", "Add 5 minutes to \"tea with anna\""),
            ("the tea one", "no"),
            ("green tea", "no"),
            ("another one", "no"),
        ] {
            assert_eq!(another(request, &on, &here).map_or("no".into(), |reading| reading.title), wanted, "{request}");
        }
    }

    #[test]
    fn a_timer_that_is_set_is_set_to_another_length() {
        let kit = Kit::new();
        let desk = desk();
        let here = Here {
            sys: &desk,
            paths: &desk.paths,
            ..kit.here()
        };
        let is = |request: &str| match set_to(request, &here) {
            Some(Read::One(read)) => read.title,
            None => "no".into(),
            read => panic!("{read:?}"),
        };
        assert_eq!(is("set the pasta timer to 10 minutes"), "no", "there is none to change");
        remind(&desk, "40", "pasta");
        remind(&desk, "50", "call mum");
        for request in [
            "set the pasta timer to 10 minutes",
            "Put my pasta timer at 10 minutes, please",
            "set the timer for the pasta to 10 minutes",
        ] {
            assert!(is(request).contains("\"pasta\"") && is(request).contains("10 minutes"), "{}", is(request));
        }
        for request in [
            "set a pasta timer for 10 minutes",
            "set the timer to 10 minutes",
            "set the rice timer to 10 minutes",
            "set the pasta timer to loud",
        ] {
            assert_eq!(is(request), "no", "{request}");
        }
    }

    #[test]
    fn a_bit_longer_asks_how_much() {
        let kit = Kit::new();
        for (request, card, which) in [
            ("make the pasta timer a bit longer", "timer.longer", "pasta"),
            ("make the timer longer", "timer.longer", ONLY),
            ("snooze the timer for a bit", "timer.longer", ONLY),
            ("give the pasta timer some more time", "timer.longer", "pasta"),
            ("make the pasta timer a little shorter", "timer.shorter", "pasta"),
            ("do not disturb for a bit longer", "quiet.longer_by", ""),
            ("keep do not disturb on a while longer", "quiet.longer_by", ""),
        ] {
            let Read::Needs(open) = crate::read_cards(request, &kit.here()) else {
                panic!("{request}")
            };
            assert_eq!((open.card.id, open.question()), (card, "By how many minutes?"), "{request}");
            assert_eq!(open.values.last().map_or("", |value| value.id.as_str()), which, "{request}");
        }
    }

    #[test]
    fn what_is_left_is_told() {
        let desk = desk();
        let told = |card: &str, with: &[&str]| desk.told(card, with);
        assert_eq!(told("timer.left", &[]), NONE_SET);
        remind(&desk, "10", "pasta");
        remind(&desk, "20", "");
        let all = told("timer.left", &[]);
        assert!(
            all.starts_with("\"pasta\" comes in 10 minutes, at ") && all.contains(" The timer of 20 minutes comes in 20 minutes, at ") || all.contains(" the timer of 20"),
            "{all}"
        );
        assert!(told("timer.left_of", &["the pasta"]).starts_with("\"pasta\" comes in 10 minutes, at "));
        assert!(told("timer.left_of", &[ALARM]).starts_with("No alarm is set. Set: \"pasta\" at "));
        assert!(told("timer.left_of", &["eggs"]).starts_with("No reminder for \"eggs\" is set."));
    }

    #[test]
    fn a_longer_quiet_goes_on_from_its_end() {
        let desk = desk();
        assert_eq!(desk.told("quiet.left", &[]), "Do not disturb is off.");
        desk.apply("quiet.for", &["600"]).unwrap();
        assert!(desk.told("quiet.left", &[]).starts_with("Do not disturb is on until "));
        let way = desk.apply("quiet.longer", &["1200"]).unwrap();
        assert_eq!(desk.left(QUIET), Some(1800));
        desk.undo(way).unwrap();
        assert_eq!(desk.left(QUIET), Some(600));
    }

    #[test]
    fn words_for_one_reminder_and_for_more_time() {
        for (text, id) in [
            ("the pasta", "pasta"),
            ("my 10 minute", "10 minute"),
            ("about the bins", "bins"),
            ("last", "last"),
            ("a", ONLY),
            ("all", "no"),
            ("the disk", "no"),
            ("the sleep", "no"),
            ("the", "no"),
            ("it", "no"),
        ] {
            assert_eq!(said(which(&split(text))).0, id, "{text}");
        }
        for (text, id) in [
            ("5 more minutes", "300"),
            ("another 10 minutes", "600"),
            ("an extra half hour", "1800"),
            ("ten minutes longer", "600"),
            ("5 minutes", "no"),
            ("more", "no"),
            ("5 more", "no"),
        ] {
            assert_eq!(said(more(&split(text))).0, id, "{text}");
        }
    }

    #[test]
    fn do_not_disturb_ends_by_itself_and_undo_ends_it_now() {
        let desk = desk();
        let planned = desk.plan("quiet.for", &["3600"]);
        assert_eq!(planned.says, ["1 hour"]);
        assert!(planned.about.unwrap().starts_with("It ends at "));
        let detail = "omarchy-shell notifications setDnd on\nsystemd-run --user --collect --unit=makase-quiet --on-calendar=<in 1 hour> omarchy-shell notifications setDnd off";
        assert_eq!(planned.detail, detail);
        let way = desk.apply("quiet.for", &["3600"]).unwrap();
        assert_eq!((desk.quiet.get(), desk.left(QUIET)), (true, Some(3600)));
        assert!(note_file(&desk.paths).exists());
        desk.undo(way).unwrap();
        assert_eq!((desk.quiet.get(), desk.left(QUIET)), (false, None));
        assert!(!note_file(&desk.paths).exists());
    }

    #[test]
    fn do_not_disturb_that_was_on_gets_an_end_and_keeps_its_old_one() {
        let desk = desk();
        desk.quiet.set(true);
        assert!(desk.about("quiet.for", &["600"]).starts_with("It is on already. Now it ends at "));
        let first = desk.apply("quiet.for", &["600"]).unwrap();
        assert_eq!(desk.left(QUIET), Some(600));
        assert!(desk.about("quiet.for", &["7200"]).starts_with("It is on already, until "));
        let second = desk.apply("quiet.for", &["7200"]).unwrap();
        assert_eq!(desk.left(QUIET), Some(7200));
        desk.undo(second).unwrap();
        assert_eq!((desk.quiet.get(), desk.left(QUIET)), (true, Some(600)));
        // It was on without an end, and is so again.
        desk.undo(first).unwrap();
        assert_eq!((desk.quiet.get(), desk.left(QUIET)), (true, None));
    }

    #[test]
    fn an_undo_after_the_old_end_leaves_do_not_disturb_off() {
        let desk = desk();
        desk.quiet.set(true);
        let was = json!({ "on": true, "until": journal::now() - 5 });
        back("quiet", None, &was, &desk, &desk.paths).unwrap();
        assert!(!desk.quiet.get());
    }

    #[test]
    fn do_not_disturb_goes_back_when_its_timer_does_not_start() {
        let desk = desk();
        desk.stuck.set("systemd-run");
        assert_eq!(desk.apply("quiet.for", &["600"]).unwrap_err(), "The timer did not start.");
        assert!(!desk.quiet.get() && !note_file(&desk.paths).exists());
        desk.stuck.set("setDnd on");
        assert_eq!(desk.apply("quiet.for", &["600"]).unwrap_err(), "Do not disturb did not go on.");
        assert!(desk.timers.borrow().is_empty() && !note_file(&desk.paths).exists());
    }

    /// As on a full disk. What was there stays, the older end included.
    #[test]
    fn nothing_changes_when_no_note_can_be_written() {
        let desk = desk();
        desk.apply("quiet.for", &["600"]).unwrap();
        // A folder where the new file has to go, with something in it.
        let in_the_way = |file: PathBuf| std::fs::create_dir_all(format!("{}.{}.new/x", file.display(), std::process::id())).unwrap();
        in_the_way(note_file(&desk.paths));
        in_the_way(Radios::file(&desk.paths));
        let why = desk.apply("quiet.for", &["7200"]).unwrap_err();
        assert!(why.starts_with("Makase could not note that: "), "{why}");
        assert_eq!((desk.quiet.get(), desk.left(QUIET), note_file(&desk.paths).exists()), (true, Some(600), true));
        assert!(desk.apply("plane.on", &[]).unwrap_err().starts_with("Makase could not note what was on before: "));
        assert_eq!(desk.radios(), (true, true));
    }

    #[test]
    fn a_shutdown_says_when_and_what_it_costs() {
        let desk = desk();
        assert_eq!(desk.already("power.keep"), "No shutdown is set.");
        let planned = desk.plan("power.later", &["1200"]);
        assert_eq!(planned.says, ["20 minutes"]);
        assert_eq!(
            planned.detail,
            "systemd-run --user --collect --unit=makase-shutdown --on-calendar=<in 20 minutes> omarchy-system shutdown"
        );
        let about = planned.about.unwrap();
        assert!(
            about.starts_with("The computer shuts down at ") && about.ends_with(". Work that is not saved is lost then. If it is asleep at that time, it does not shut down."),
            "{about}"
        );

        let first = desk.apply("power.later", &["1200"]).unwrap();
        assert_eq!(desk.left(SHUTDOWN), Some(1200));
        let about = desk.about("power.later", &["3600"]);
        assert!(
            about.contains(" This replaces the one at ") && about.ends_with(", and undo brings that one back."),
            "{about}"
        );
        let second = desk.apply("power.later", &["3600"]).unwrap();
        assert_eq!(desk.left(SHUTDOWN), Some(3600));
        desk.undo(second).unwrap();
        assert_eq!(desk.left(SHUTDOWN), Some(1200));
        desk.undo(first).unwrap();
        assert_eq!(desk.left(SHUTDOWN), None);

        desk.apply("power.later", &["1200"]).unwrap();
        assert!(desk.about("power.keep", &[]).starts_with("It was set for "));
        assert!(matches!(desk.apply("power.keep", &[]).unwrap(), Back::Nothing { .. }));
        assert_eq!(desk.left(SHUTDOWN), None);
        assert!(!desk.ran("omarchy-system"));
    }

    /// A shutdown that nobody wants any more has to stay away.
    #[test]
    fn undo_sets_no_older_shutdown_once_the_newer_one_is_gone() {
        for restart in [false, true] {
            let desk = desk();
            let first = desk.apply("power.later", &["1200"]).unwrap();
            let second = desk.apply("power.later", &["3600"]).unwrap();
            if restart {
                desk.timers.borrow_mut().clear();
            } else {
                desk.apply("power.keep", &[]).unwrap();
            }
            for way in [second, first] {
                assert_eq!(desk.undo(way).unwrap_err(), "That shutdown is not set any more");
                assert_eq!(desk.left(SHUTDOWN), None);
            }
        }
    }

    #[test]
    fn a_shutdown_is_called_off_whatever_time_is_said() {
        let desk = desk();
        let at = (journal::now() + 1800).to_string();
        for (card, with) in [("power.keep_in", "1200"), ("power.keep_at", at.as_str())] {
            assert_eq!(desk.plan(card, &[with]).already.as_deref(), Some("No shutdown is set."));
            desk.apply("power.later", &["2400"]).unwrap();
            assert!(desk.about(card, &[with]).starts_with("It was set for "));
            assert!(matches!(desk.apply(card, &[with]).unwrap(), Back::Nothing { .. }));
            assert_eq!(desk.left(SHUTDOWN), None);
        }
    }

    #[test]
    fn a_shutdown_is_put_off() {
        let desk = desk();
        assert_eq!(desk.plan("power.longer", &["1200"]).already.as_deref(), Some("No shutdown is set."));
        assert_eq!(desk.told("power.when", &[]), "No shutdown is set.");
        desk.apply("power.later", &["2400"]).unwrap();
        assert!(desk.told("power.when", &[]).starts_with("The computer shuts down at "));
        assert!(desk.about("power.longer", &["1200"]).contains(", and not at "));
        assert_eq!(desk.plan("power.longer", &["86400"]).already.as_deref(), Some("A shutdown can be 24 hours away at most."));
        let way = desk.apply("power.longer", &["1200"]).unwrap();
        assert_eq!(desk.left(SHUTDOWN), Some(3600));
        desk.undo(way).unwrap();
        assert_eq!(desk.left(SHUTDOWN), Some(2400));
    }

    /// The whole commands, for the plan shows only a part of them.
    #[test]
    fn the_timers_run_what_they_should() {
        let desk = desk();
        let at = journal::now() + 1800;
        desk.apply("power.later_at", &[&at.to_string()]).unwrap();
        let late = at + 60;
        assert_eq!(
            desk.set_by(),
            format!(
                "systemd-run --user --collect --unit=makase-shutdown --on-calendar=@{at} --quiet --timer-property=AccuracySec=1s \
                 --property=ExecCondition=awk \"BEGIN {{ exit systime() > {late} }}\" --property=ExecCondition={} ends makase-shutdown omarchy-system shutdown",
                std::env::current_exe().unwrap().display()
            )
        );
        desk.apply("quiet.for_until", &[&at.to_string()]).unwrap();
        let (note, theirs) = (note_file(&desk.paths), omarchys_note(&desk.paths));
        let (note, theirs) = (note.display(), theirs.display());
        assert_eq!(
            desk.set_by(),
            format!(
                "systemd-run --user --collect --unit=makase-quiet --on-calendar=@{at} --quiet --timer-property=AccuracySec=1s \
                 --property=Type=oneshot --property=ExecCondition=test ! {theirs} -nt {note} --property=ExecStartPost=rm -f {note} \
                 omarchy-shell notifications setDnd off"
            )
        );
        // A length is a time of day too.
        desk.apply("power.later", &["1200"]).unwrap();
        let by = desk.set_by();
        let set: u64 = by.split("--on-calendar=@").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
        assert!((journal::now() + 1190..=journal::now() + 1200).contains(&set), "{by}");
        assert!(by.contains(&format!("> {} ", set + 60)), "{by}");
    }

    #[test]
    fn a_path_with_a_space_is_left_out_of_the_timer() {
        let desk = Desk {
            paths: Paths {
                state_dir: temp_paths().state_dir.join("a b"),
                ..temp_paths()
            },
            ..desk()
        };
        desk.apply("quiet.for", &["600"]).unwrap();
        assert!(desk.set_by().ends_with("AccuracySec=1s omarchy-shell notifications setDnd off"));
    }

    /// A sleep between the two would make the late one look like a turn by hand.
    #[test]
    fn the_note_waits_for_what_omarchy_writes_late() {
        let desk = Desk { writes_late: true, ..desk() };
        desk.omarchy_writes(0);
        let file = omarchys_note(&desk.paths);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(SystemTime::UNIX_EPOCH).unwrap();
        desk.apply("quiet.for", &["600"]).unwrap();
        assert!(changed(&file) > Some(SystemTime::UNIX_EPOCH), "it was written before the timer was set");
        assert!(!was_turned(&desk.paths));
    }

    /// Off and on again means that it is to stay on.
    #[test]
    fn a_turn_by_hand_ends_the_end_of_do_not_disturb() {
        let desk = desk();
        desk.apply("quiet.for", &["3600"]).unwrap();
        assert!(desk.about("quiet.for", &["600"]).starts_with("It is on already, until "));
        let condition = || {
            let by = desk.set_by();
            let test: Vec<String> = by
                .split("ExecCondition=test ")
                .nth(1)
                .unwrap()
                .split(" --")
                .next()
                .unwrap()
                .split(' ')
                .map(String::from)
                .collect();
            std::process::Command::new("test").args(test).status().unwrap().success()
        };
        assert!(condition(), "what Omarchy writes for Makase does not count");
        desk.omarchy_writes(60);
        assert!(!condition());
        assert!(desk.about("quiet.for", &["600"]).starts_with("It is on already. Now it ends at "));
        let way = desk.apply("quiet.for", &["600"]).unwrap();
        desk.undo(way).unwrap();
        assert_eq!((desk.quiet.get(), desk.left(QUIET)), (true, None));

        desk.apply("quiet.for", &["3600"]).unwrap();
        desk.timers.borrow_mut().clear();
        desk.omarchy_writes(60);
        cache::write(&note_file(&desk.paths), &json!({ "set": journal::now() - 600 }).to_string()).unwrap();
        assert_eq!(told(&desk), None, "it was not to end any more");
        assert!(!note_file(&desk.paths).exists());
    }

    #[test]
    fn what_was_not_expected_has_to_be_read() {
        let desk = desk();
        assert_eq!(desk.plan("quiet.for", &["600"]).at_most, None);
        desk.quiet.set(true);
        assert_eq!(desk.plan("quiet.for", &["600"]).at_most, Some(Enter::Read));
        let Some((time, _)) = clock::now() else { return };
        // Until the next day at 6:30 and at 19:30.
        for (wanted, enter) in [(6 * 60 + 30, None), (19 * 60 + 30, Some(Enter::Read))] {
            let at = journal::now() + u64::from(DAY + wanted - time) * 60;
            assert_eq!(desk.plan("wake.at", &[&at.to_string()]).at_most, enter);
        }
    }

    #[test]
    fn a_shutdown_that_cannot_be_moved_or_stopped_is_an_error() {
        let desk = desk();
        desk.apply("power.later", &["1200"]).unwrap();
        desk.stuck.set("systemctl --user stop");
        assert_eq!(desk.apply("power.keep", &[]).unwrap_err(), "The timer did not stop.");
        assert_eq!(desk.apply("power.later", &["3600"]).unwrap_err(), "The timer did not stop.");
        assert_eq!(desk.left(SHUTDOWN), Some(1200));
        // Without an answer nothing is planned, for there may be one.
        desk.stuck.set("list-timers");
        for (card, with) in [("power.keep", &[][..]), ("power.later", &["600"]), ("quiet.for", &["600"])] {
            let with = words(with);
            let why = plan(&Deed::of(card, &with, None).unwrap(), &desk, &desk.paths).unwrap_err();
            assert_eq!(why, "systemd did not say which timers there are.");
        }
    }

    #[test]
    fn a_time_of_day_sets_the_timer_that_long() {
        let desk = desk();
        let at = (journal::now() + 1800).to_string();
        for (card, unit, runs) in [
            ("quiet.for_until", QUIET, "omarchy-shell notifications setDnd off"),
            ("power.later_at", SHUTDOWN, "omarchy-system shutdown"),
        ] {
            let planned = desk.plan(card, &[&at]);
            let says = &planned.says[0];
            assert!(planned.detail.ends_with(&format!("--unit={unit} --on-calendar=<{says}> {runs}")), "{}", planned.detail);
            desk.apply(card, &[&at]).unwrap();
            assert_eq!(desk.left(unit), Some(1800));
        }
    }

    #[test]
    fn a_time_that_has_passed_is_refused() {
        let desk = desk();
        let past = (journal::now() - 60).to_string();
        for card in ["quiet.for_until", "power.later_at", "wake.at"] {
            assert_eq!(desk.plan(card, &[&past]).already.as_deref(), Some("That time has passed."));
            let with = words(&[&past]);
            assert!(run(&Deed::of(card, &with, None).unwrap(), &desk, &desk.paths).is_err());
        }
        assert!(desk.timers.borrow().is_empty() && !desk.quiet.get());
    }

    #[test]
    fn a_reminder_on_another_day_stays_over_a_restart() {
        let desk = desk();
        let at = journal::now() / 60 * 60 + 3 * 86_400;
        desk.apply("remind.on", &[&at.to_string(), "pay 50% of $RENT"]).unwrap();
        let timer = desk.set_by();
        assert!(timer.contains(&format!("--on-calendar=@{at}")) && !timer.contains("RENT"), "{timer}");
        let name = desk.timers.borrow().keys().next().unwrap().clone();
        assert!(is_reminder(&name), "{name}");
        let said = std::fs::read_to_string(message_file(&name, &desk.paths));
        assert_eq!(said.unwrap(), "pay 50% of $RENT");
        // In the same login it is there, and nothing is done.
        set_far_again(&desk, &desk.paths);
        assert_eq!(desk.timers.borrow().len(), 1);
        // A restart takes the timer away.
        desk.timers.borrow_mut().clear();
        desk.login.set(2000);
        assert_eq!(lost(&desk, &desk.paths).len(), 0);
        set_far_again(&desk, &desk.paths);
        assert_eq!(desk.timers.borrow().values().copied().collect::<Vec<_>>(), [at]);
        assert_eq!(Kept::all(&desk.paths).iter().map(|one| (one.since, one.at)).collect::<Vec<_>>(), [(2000, at)]);
        // One whose time came while the computer was off comes now.
        desk.timers.borrow_mut().clear();
        desk.login.set(3000);
        let old: Vec<Kept> = Kept::all(&desk.paths).into_iter().map(|one| Kept { at: 2500, ..one }).collect();
        Kept::write(&old, &desk.paths);
        set_far_again(&desk, &desk.paths);
        assert!(desk.ran("omarchy reminder 1 pay 50% of $RENT"));
        assert_eq!(Kept::all(&desk.paths), []);
    }

    #[test]
    fn a_value_from_a_changed_file_is_refused() {
        let desk = desk();
        let far = (journal::now() + 500 * 86_400).to_string();
        for (card, with) in [
            ("quiet.for", "59"),
            ("quiet.for", "61"),
            ("power.later", "86460"),
            ("power.later", "-60"),
            ("power.later", "600s ; reboot"),
            ("power.later_at", "18446744073709551615"),
            ("wake.at", &far),
            ("wake.at", ""),
        ] {
            let with = words(&[with]);
            let deed = Deed::of(card, &with, None).unwrap();
            assert!(plan(&deed, &desk, &desk.paths).is_err() && run(&deed, &desk, &desk.paths).is_err(), "{card} {with:?}");
        }
        for (what, was) in [
            ("quiet", json!({ "on": "yes" })),
            ("wake", json!({ "unit": null })),
            ("wake", json!({ "unit": "sshd" })),
            ("wake", json!({ "unit": "omarchy-reminder-" })),
            ("wake", json!({ "unit": "omarchy-reminder-*" })),
            ("plane", json!({ "on": true })),
            ("plane", json!({ "these": { "wifi": true, "bluetooth": true }, "kept": null })),
            ("reboot", json!({})),
        ] {
            assert!(back(what, None, &was, &desk, &desk.paths).is_err(), "{what} {was}");
        }
        assert!(desk.timers.borrow().is_empty() && desk.radios() == (true, true));
    }

    #[test]
    fn waking_is_a_reminder_and_undo_takes_only_that_one() {
        let desk = desk();
        let other = "omarchy-reminder-5m-99".to_string();
        desk.timers.borrow_mut().insert(other.clone(), journal::now() + 300);
        // A minute of the clock. Less than 30 whole minutes are left, and Omarchy gets 30.
        let at = ((journal::now() / 60 + 30) * 60).to_string();
        let planned = desk.plan("wake.at", &[&at]);
        assert_eq!(planned.detail, format!("omarchy reminder <minutes until {}> \"Wake up\"", planned.says[0]));
        assert!(planned.about.unwrap().ends_with("so the computer has to be on and awake. The screensaver covers it."));
        let way = desk.apply("wake.at", &[&at]).unwrap();
        assert!(desk.ran("omarchy reminder 30 Wake up"));
        assert_eq!(desk.timers.borrow().len(), 2);
        desk.undo(way).unwrap();
        assert_eq!(desk.timers.borrow().keys().collect::<Vec<_>>(), [&other]);
        assert!(desk.ran("omarchy-shell -q omarchy.indicators refresh"));
        desk.stuck.set("omarchy reminder");
        assert_eq!(desk.apply("wake.at", &[&at]).unwrap_err(), "The reminder was not set.");
    }

    #[test]
    fn a_time_of_tomorrow_says_so() {
        let Some((time, _)) = clock::now() else { return };
        // One minute less than a day is tomorrow, but for the first minutes of a day.
        if !(2..DAY - 2).contains(&time) {
            return;
        }
        let desk = desk();
        let tomorrow = (journal::now() + 86_400 - 60).to_string();
        assert!(desk.plan("wake.at", &[&tomorrow]).says[0].ends_with(" tomorrow"));
        assert!(desk.about("power.later_at", &[&tomorrow]).contains(" tomorrow. Work that is not saved"));
    }

    #[test]
    fn airplane_mode_turns_on_only_what_was_on() {
        for (was, off, on) in [
            (
                (true, true),
                "nmcli radio wifi off\nomarchy bluetooth power off",
                "nmcli radio wifi on\nomarchy bluetooth power on",
            ),
            ((true, false), "nmcli radio wifi off", "nmcli radio wifi on"),
            ((false, true), "omarchy bluetooth power off", "omarchy bluetooth power on"),
        ] {
            let desk = desk();
            desk.wifi.set(was.0);
            desk.bluetooth.set(was.1);
            assert_eq!(desk.plan("plane.on", &[]).detail, off);
            let way_on = desk.apply("plane.on", &[]).unwrap();
            assert_eq!(desk.radios(), (false, false));
            assert_eq!(desk.already("plane.on"), "Wi-Fi and Bluetooth are off already.");
            assert_eq!(desk.plan("plane.off", &[]).detail, on);
            let way_off = desk.apply("plane.off", &[]).unwrap();
            assert_eq!((desk.radios(), desk.kept()), (was, None));
            desk.undo(way_off).unwrap();
            assert_eq!(desk.radios(), (false, false));
            assert!(desk.kept().is_some());
            desk.undo(way_on).unwrap();
            assert_eq!((desk.radios(), desk.kept()), (was, None));
        }
    }

    #[test]
    fn airplane_mode_off_needs_to_know_what_was_on() {
        let desk = desk();
        assert_eq!(desk.already("plane.off"), "Airplane mode is off already.");
        desk.wifi.set(false);
        assert!(desk.already("plane.off").starts_with("Makase did not turn airplane mode on"));
        desk.wifi.set(true);
        desk.apply("plane.on", &[]).unwrap();
        // The user turned Wi-Fi on by hand, for the plane has it.
        desk.wifi.set(true);
        assert_eq!(desk.plan("plane.off", &[]).detail, "omarchy bluetooth power on");
        let way = desk.apply("plane.off", &[]).unwrap();
        assert_eq!(desk.radios(), (true, true));
        desk.undo(way).unwrap();
        assert_eq!(desk.radios(), (true, false));
    }

    #[test]
    fn airplane_mode_asked_for_twice_keeps_what_was_on_first() {
        let desk = desk();
        desk.apply("plane.on", &[]).unwrap();
        desk.wifi.set(true);
        let second = desk.apply("plane.on", &[]).unwrap();
        assert_eq!(desk.plan("plane.off", &[]).detail, "nmcli radio wifi on\nomarchy bluetooth power on");
        desk.undo(second).unwrap();
        assert_eq!(desk.radios(), (true, false));
        desk.apply("plane.off", &[]).unwrap();
        assert_eq!((desk.radios(), desk.kept()), ((true, true), None));
    }

    #[test]
    fn a_computer_without_bluetooth_is_not_asked_about_it() {
        let desk = Desk { has_bluetooth: false, ..desk() };
        assert_eq!(desk.plan("plane.on", &[]).detail, "nmcli radio wifi off");
        let way = desk.apply("plane.on", &[]).unwrap();
        desk.undo(way).unwrap();
        assert_eq!(desk.radios(), (true, true));
        assert!(!desk.ran("omarchy bluetooth"));
    }

    #[test]
    fn a_flight_that_ended_by_hand_says_nothing_about_the_next_one() {
        let desk = desk();
        desk.apply("plane.on", &[]).unwrap();
        desk.wifi.set(true);
        desk.bluetooth.set(true);
        assert_eq!(desk.already("plane.off"), "Airplane mode is off already.");
        // Weeks later the user turns Bluetooth off.
        desk.bluetooth.set(false);
        assert_eq!(desk.already("plane.off"), "Airplane mode is off already.");
        assert_eq!(is_plane_on(&desk, &desk.paths), Some(false));
        desk.apply("plane.on", &[]).unwrap();
        assert_eq!(is_plane_on(&desk, &desk.paths), Some(true));
        assert_eq!(desk.plan("plane.off", &[]).detail, "nmcli radio wifi on");
    }

    #[test]
    fn do_not_disturb_turned_off_gets_its_end_back() {
        let desk = desk();
        assert_eq!(quiet_back(&desk, &desk.paths), None, "it is off");
        desk.apply("quiet.for", &["3600"]).unwrap();
        let way = quiet_back(&desk, &desk.paths).unwrap();
        set_hush(false, &desk).unwrap();
        desk.undo(way).unwrap();
        assert!(desk.quiet.get());
        assert_eq!(desk.left(QUIET), Some(3600));
    }

    #[test]
    fn what_goes_on_without_makase_ends_with_it() {
        let desk = desk();
        assert!(end_all(&desk, &desk.paths).is_empty());
        desk.apply("quiet.for", &["3600"]).unwrap();
        desk.apply("power.later", &["3600"]).unwrap();
        assert_eq!(end_all(&desk, &desk.paths).len(), 2);
        assert!(!desk.quiet.get() && desk.timers.borrow().is_empty());
    }

    #[test]
    fn airplane_mode_that_fails_half_way_goes_back() {
        for (stuck, why) in [("bluetooth power off", "Bluetooth did not go off."), ("radio wifi off", "Wi-Fi is still on.")] {
            let desk = desk();
            desk.stuck.set(stuck);
            assert_eq!(desk.apply("plane.on", &[]).unwrap_err(), why);
            assert_eq!((desk.radios(), desk.kept()), ((true, true), None));
        }
    }

    #[test]
    fn the_trash_says_how_many_files_go() {
        let desk = desk();
        let planned = desk.plan("trash.empty", &[]);
        assert_eq!(planned.about.as_deref(), Some("3 files and folders will be gone for good."));
        assert_eq!(planned.detail, "gio trash --empty (3 files and folders)");
        desk.trash.set(1);
        assert_eq!(desk.about("trash.empty", &[]), "1 file or folder will be gone for good.");
        desk.stuck.set("--empty");
        assert_eq!(desk.apply("trash.empty", &[]).unwrap_err(), "The trash still has 1 in it.");
        desk.stuck.set("nothing");
        assert_eq!(desk.apply("trash.empty", &[]).unwrap(), Back::None);
        assert_eq!(desk.already("trash.empty"), "The trash is empty.");
    }

    /// What the next session would say.
    fn told(desk: &Desk) -> Option<String> {
        let all: Vec<String> = lost(desk, &desk.paths).into_iter().map(|lost| lost.says).collect();
        (!all.is_empty()).then(|| all.join(" "))
    }

    #[test]
    fn do_not_disturb_without_its_timer_is_told_once() {
        let desk = desk();
        assert_eq!(told(&desk), None);
        desk.apply("quiet.for", &["3600"]).unwrap();
        let age = |seconds: u64| {
            let file = note_file(&desk.paths);
            cache::write(&file, &json!({ "set": journal::now() - seconds }).to_string()).unwrap();
            // As `hush_until` does. The time a file gets by itself can be a few
            // milliseconds old, and then Omarchy's file would be the newer one.
            let note = std::fs::File::options().write(true).open(file).unwrap();
            note.set_modified(SystemTime::now() + SETTLES).unwrap();
        };
        age(600);
        assert_eq!(told(&desk), None, "the timer is there");
        desk.timers.borrow_mut().clear();
        age(1);
        assert_eq!(told(&desk), None, "another Makase may be setting it right now");
        age(600);
        desk.stuck.set("list-timers");
        assert_eq!(told(&desk), None, "systemd did not say");
        desk.stuck.set("nothing");
        assert!(told(&desk).unwrap().starts_with("Do not disturb is still on."));
        let found = lost(&desk, &desk.paths).pop().expect("the box may have closed before it was said");
        // Somebody sets a new end before the sentence is out.
        let way = desk.apply("quiet.for", &["3600"]).unwrap();
        assert!(!forget_lost(&found.what, &desk.paths) && note_file(&desk.paths).exists());
        desk.undo(way).unwrap();
        desk.quiet.set(true);
        age(600);
        assert!(forget_lost(&lost(&desk, &desk.paths).pop().unwrap().what, &desk.paths));
        assert_eq!(told(&desk), None, "it was said");
        // The user ended it by hand.
        age(600);
        desk.quiet.set(false);
        assert_eq!(told(&desk), None);
        assert!(!note_file(&desk.paths).exists());
    }

    /// A desk with a shutdown, a quiet time, an alarm and a reminder.
    fn full() -> Desk {
        let desk = desk();
        desk.apply("power.later", &["3000"]).unwrap();
        desk.apply("quiet.for", &["1200"]).unwrap();
        desk.apply("wake.at", &[&(journal::now() + 7200).to_string()]).unwrap();
        remind(&desk, "10", "pasta");
        desk
    }

    fn names(desk: &Desk) -> Vec<String> {
        every(desk, &desk.paths).unwrap().iter().map(Reminder::name).collect()
    }

    #[test]
    fn a_cancel_ends_what_is_set_and_says_what() {
        for (card, with, name) in [
            ("power.later", "3000", "the shutdown"),
            ("quiet.for", "3000", "do not disturb"),
            ("wake.at", "", "the alarm"),
        ] {
            let desk = desk();
            let at = (journal::now() + 3000).to_string();
            desk.apply(card, &[if with.is_empty() { &at } else { with }]).unwrap();
            let plan = desk.plan("timer.stop", &[ONLY]);
            assert_eq!(plan.says, [name]);
            assert!(plan.about.unwrap().starts_with(&format!("This is {name} ")), "{name}");
            let way = desk.apply("timer.stop", &[ONLY]).unwrap();
            assert!(names(&desk).is_empty() && !desk.quiet.get(), "{name}");
            desk.undo(way).unwrap();
            assert_eq!(names(&desk), [name]);
            assert_eq!(desk.quiet.get(), card == "quiet.for");
        }
    }

    #[test]
    fn a_cancel_asks_when_several_are_set() {
        let desk = full();
        assert_eq!(names(&desk), ["\"pasta\"", "do not disturb", "the shutdown", "the alarm"]);
        assert!(desk.plan("timer.stop", &[ONLY]).already.unwrap().starts_with("4 timers fit: \"pasta\" at "));
        for (said, name) in [
            (ALARM, "the alarm"),
            ("quiet", "do not disturb"),
            ("shutdown", "the shutdown"),
            (QUIET, "do not disturb"),
            ("wake up", "the alarm"),
        ] {
            assert_eq!(desk.plan("timer.stop", &[said]).says, [name], "{said}");
        }
        // A reminder is no shutdown.
        assert!(desk.plan("timer.stop", &[REMINDER]).already.unwrap().starts_with("2 timers fit: \"pasta\""));
        let way = desk.apply("timer.stop_all", &[]).unwrap();
        assert!(names(&desk).is_empty() && !desk.quiet.get());
        desk.undo(way).unwrap();
        assert_eq!(names(&desk).len(), 4);
        assert!(desk.quiet.get());
        assert_eq!(
            desk.plan("timer.stop", &["omarchy-reminder-9m-9"]).already.unwrap().split(" Set: ").next(),
            Some("That one is not set any more.")
        );
    }

    #[test]
    fn several_timers_are_rows_and_a_word_picks_one() {
        let kit = Kit::new();
        let at = journal::now() + 3600;
        let reminders = |all: Value| kit.sys.reply("omarchy reminder show --json", &json!({ "reminders": all }).to_string());
        let list = |all: Value| kit.sys.reply("systemctl --user list-timers --all --output=json makase-*.timer", &all.to_string());
        let pasta = json!({ "unit": "omarchy-reminder-20m-1", "message": "pasta", "minutes": 20, "at": at });
        reminders(json!([pasta]));
        list(json!([]));
        let Read::One(reading) = crate::read_cards("cancel the timer", &kit.here()) else {
            panic!("there is only one")
        };
        assert_eq!((reading.title.as_str(), reading.done.as_str()), ("Cancel \"pasta\"", "Canceled \"pasta\"."));
        list(json!([{ "unit": "makase-shutdown.timer", "next": (at + 60) * 1_000_000 }]));
        let Read::Which(readings) = crate::read_cards("cancel the timer", &kit.here()) else {
            panic!("there are two")
        };
        assert!(readings[0].title.starts_with("Cancel \"pasta\" at ") && readings[1].title.starts_with("Cancel the shutdown at "));
        for (answer, unit) in [("the shutdown", SHUTDOWN), ("the pasta", "omarchy-reminder-20m-1"), ("the second one", SHUTDOWN)] {
            assert_eq!(crate::talkback::chosen(answer, &readings).unwrap().values[0].id, unit, "{answer}");
        }
        // More time is for the pasta.
        assert!(matches!(crate::read_cards("add 5 minutes to the timer", &kit.here()), Read::One(reading) if reading.title == "Add 5 minutes to \"pasta\""));
    }

    #[test]
    fn an_alarm_comes_in_the_minute_it_is_set_for() {
        let seven = (24 + 7) * 3600;
        for before in [60, 61, 89, 90, 91, 119, 3600, 79_757] {
            let comes = seven - before + 60 * minutes_until(seven, seven - before);
            assert_eq!(comes / 60, seven / 60, "{before} seconds before");
        }
        // A length keeps its length, and what undo sets again keeps its minute.
        for second in 0..60 {
            assert_eq!(minutes_until(6000 + second + 300, 6000 + second), 5);
            let comes = 6000 + second + 60 * minutes_until(9027, 6000 + second);
            assert_eq!(comes / 60, 9027 / 60);
        }
        assert_eq!(minutes_until(100, 130), 1);
    }

    #[test]
    fn a_timer_that_is_to_stay_is_left_alone() {
        for request in ["don't cancel the timer", "Do not stop my timers!", "dont turn the alarm off"] {
            assert!(stays(request), "{request}");
        }
        for request in ["cancel the timer", "don't remind me", "don't stop the music", "don't cancel the timer, add 5 minutes"] {
            assert!(!stays(request), "{request}");
        }
    }

    #[test]
    fn all_timers_are_told_together() {
        let desk = desk();
        assert_eq!(all_told(&desk, &desk.paths).unwrap(), NONE_SET);
        let told = all_told(&full(), &full().paths).unwrap();
        for part in [
            "\"pasta\" comes in 10 minutes, at ",
            "Do not disturb ends in 20 minutes, at ",
            "The shutdown comes in 50 minutes, at ",
            "The alarm comes in 2 hours, at ",
        ] {
            assert!(told.contains(part), "{told}");
        }
    }

    #[test]
    fn a_change_of_the_timer_moves_a_shutdown_when_there_is_no_reminder() {
        let desk = desk();
        desk.apply("power.later", &["1200"]).unwrap();
        desk.apply("timer.longer", &["600", ONLY]).unwrap();
        assert_eq!(desk.left(SHUTDOWN), Some(1800));
        remind(&desk, "10", "pasta");
        let way = desk.apply("timer.longer", &["600", ONLY]).unwrap();
        assert_eq!((desk.left(SHUTDOWN), all_left(&desk)), (Some(1800), vec!["20 pasta".to_string()]));
        desk.undo(way).unwrap();
        assert_eq!(all_left(&desk), ["10 pasta"]);
    }

    #[test]
    fn a_shutdown_and_an_alarm_that_a_restart_took_are_told_once() {
        let desk = full();
        assert_eq!(told(&desk), None);
        assert_eq!(Kept::all(&desk.paths).len(), 2);
        desk.login.set(journal::now() - 5);
        desk.timers.borrow_mut().clear();
        desk.quiet.set(false);
        let says = told(&desk).unwrap();
        assert!(
            says.contains("The shutdown for ") && says.contains("type: shut down at ") && says.contains("The alarm for ") && says.contains("type: wake me at "),
            "{says}"
        );
        for lost in lost(&desk, &desk.paths) {
            assert!(forget_lost(&lost.what, &desk.paths));
        }
        assert_eq!(told(&desk), None);
        assert!(!Kept::file(&desk.paths).exists());
    }

    #[test]
    fn a_shutdown_that_came_or_was_called_off_is_not_told() {
        let desk = desk();
        desk.apply("power.later", &["1200"]).unwrap();
        desk.apply("power.keep", &[]).unwrap();
        assert!(Kept::all(&desk.paths).is_empty());
        desk.apply("power.later", &["1200"]).unwrap();
        // The computer starts again after it.
        desk.timers.borrow_mut().clear();
        desk.login.set(journal::now() + 1300);
        assert_eq!(told(&desk), None);
        assert!(Kept::all(&desk.paths).is_empty());
        // Somebody cleared the reminders with Omarchy.
        desk.login.set(1000);
        desk.apply("wake.at", &[&(journal::now() + 7200).to_string()]).unwrap();
        desk.timers.borrow_mut().clear();
        assert_eq!(told(&desk), None);
        assert!(Kept::all(&desk.paths).is_empty());
    }

    #[test]
    fn only_a_makase_that_can_call_a_shutdown_off_lets_it_happen() {
        assert!(ends(SHUTDOWN).is_ok() && ends(QUIET).is_ok() && ends("other").is_err());
    }

    /// The card, its values and how sure that is, for a request.
    fn made(request: &str) -> String {
        match reader::read(request, &Kit::new().here()) {
            Read::One(reading) => {
                let card = reading.card.map_or("list", |card| card.id);
                let likely = if reading.evidence == Evidence::Whole { "" } else { " likely" };
                let lengths = reading.values.iter().filter(|_| card.ends_with("for") || card.ends_with("later"));
                format!("{card}{}{likely}", lengths.map(|value| format!(" {}", value.id)).collect::<String>())
            }
            Read::Needs(open) => format!("needs {}", open.card.id),
            Read::Out(why) => why,
            Read::Which(readings) => format!("{} readings", readings.len()),
            Read::No => "no".into(),
        }
    }

    #[test]
    fn requests_reach_their_cards() {
        for (request, wanted) in [
            ("do not disturb for an hour", "quiet.for 3600"),
            ("Don't disturb me for 30 minutes please", "quiet.for 1800"),
            ("no notifications for the next hour", "quiet.for 3600"),
            ("mute notifications for 2 hours", "quiet.for 7200"),
            ("silence my alerts for an hour and a half", "quiet.for 5400"),
            ("turn on dnd for 45 min", "quiet.for 2700"),
            ("for 20 minutes turn off notifications", "quiet.for 1200"),
            ("do not disturb until 5pm", "quiet.for_until"),
            ("no notifications until tomorrow morning at 8", "quiet.for_until"),
            ("do not disturb for a while", "needs quiet.for"),
            ("don't bother me for a while", "needs quiet.for"),
            ("do not disturb for 30 hours", "That can be from 1 minute to 24 hours."),
            ("shut down in 20 minutes", "power.later 1200"),
            ("turn off the computer in an hour", "power.later 3600"),
            ("in half an hour shut down the laptop", "power.later 1800"),
            ("shut down at 11pm", "power.later_at"),
            ("power off at midnight", "power.later_at"),
            ("shut down later", "needs power.later"),
            ("shut down tonight", "needs power.later_at"),
            ("turn off the computer this evening", "needs power.later_at"),
            ("shut down tomorrow", "needs power.later_at"),
            ("shut the computer down tomorrow", "needs power.later_at"),
            ("shut down the computer tonight", "needs power.later_at"),
            // These were reminders about the shutdown.
            ("add 20 minutes to the shutdown timer", "power.longer"),
            ("give the shutdown 10 minutes", "power.longer"),
            ("add 5 minutes to do not disturb", "quiet.longer_by"),
            ("don't shut down", "power.keep"),
            ("kill the shutdown timer", "power.keep"),
            ("don't shut down tonight", "power.keep"),
            ("don't shut down in 20 minutes", "power.keep_in"),
            ("do not turn off the computer in an hour", "power.keep_in"),
            ("don't shut down at 11pm", "power.keep_at"),
            ("cancel the shutdown at 11pm", "power.keep_at"),
            ("cancel the 11pm shutdown", "power.keep_at"),
            ("cancel the shutdown", "power.keep"),
            ("abort the scheduled shutdown", "power.keep"),
            ("wake me at 7", "wake.at"),
            ("wake me at 515", "wake.at"),
            ("wake me tmrw at 630am", "wake.at"),
            ("set an alarm for half past three", "wake.at likely"),
            ("shut down at 1130pm", "power.later_at"),
            ("cancel the timer", "timer.stop"),
            ("turn off the alarm", "timer.stop"),
            ("cancel all timers", "timer.stop_all"),
            ("what timers do i have", "timer.left"),
            ("do i have any timers", "timer.left"),
            ("when do you wake me", "timer.left_of"),
            ("cancel all my reminders", "reminders.clear"),
            ("wake me up at 6:30", "wake.at"),
            ("wake me up tomorrow at 7", "wake.at"),
            ("get me up at half past 6", "wake.at likely"),
            ("i need to get up at 7", "wake.at"),
            ("i have to be up by 6:30", "wake.at"),
            ("i want to wake at 7", "wake.at"),
            ("make sure i am up at 7", "wake.at"),
            ("wake at 7", "wake.at"),
            ("set a wake-up call for 7 am", "wake.at"),
            ("wake me in 20 minutes", "wake.at"),
            ("wake me up", "needs wake.at"),
            ("no notifications until tomorrow", "needs quiet.for_until"),
            ("do not disturb during my exam", "needs quiet.for"),
            ("turn on airplane mode", "plane.on"),
            ("put the laptop in flight mode", "plane.on"),
            ("airplane mode off", "plane.off"),
            ("no wifi and no bluetooth", "plane.on likely"),
            ("leave airplane mode", "plane.off"),
            ("empty the trash", "trash.empty"),
            ("empty my recycle bin", "trash.empty"),
            ("delete everything in the trash", "trash.empty"),
        ] {
            assert_eq!(made(request), wanted, "{request}");
        }
        for request in [
            "turn off airplane mode for an hour",
            "don't empty the trash",
            "shut down",
            "open the trash",
            "wake the computer",
            "don't wake me at 7",
            "i have to get 5",
            "i want to get 3",
            "i need to be 5",
            "i want to be at 5",
            "make sure i get 5",
            "get 5",
        ] {
            let made = made(request);
            assert!(
                ["power.", "quiet.", "wake.", "plane.", "trash."].iter().all(|start| !made.contains(start)),
                "{request}: {made}"
            );
        }
    }

    #[test]
    fn the_title_says_the_value() {
        let title = |request: &str| match reader::read(request, &Kit::new().here()) {
            Read::One(reading) => reading.title,
            other => panic!("{other:?}"),
        };
        assert_eq!(title("do not disturb for an hour"), "Do not disturb for 1 hour");
        // Each of these may be tomorrow.
        assert!(title("shut down at 23:00").starts_with("Shut down at 23:00"));
        // Also in the afternoon.
        assert!(title("wake me up at 7").starts_with("Wake you up at 07:00"));
        assert!(title("shut down tomorrow at 7").starts_with("Shut down at 07:00 tomorrow"));
    }

    /// The plan and the undo come through `deed`, which asks the owner.
    #[test]
    fn the_cards_come_here() {
        let desk = desk();
        let with = words(&["600"]);
        assert!(deed::plan(&Deed::of("quiet.for", &with, None).unwrap(), &desk, &desk.paths).is_ok());
        assert!(deed::knows(Owner::Timer, "quiet") && !deed::knows(Owner::Timer, "net"));
    }
}

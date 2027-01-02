//! When a request that is still being typed is worth a plan.
//!
//! The box sends the text after every key. Through 0.5.1 it waited 100 ms for
//! the next one first, and every version still waits that long at most. A known
//! word is worked out at once. In the middle of a word the model reads in the
//! meantime what the word will most likely be.
//!
//! That is work for nothing when the next key comes before the model is done.
//! So all of this is for letters that come slower than the model reads, and
//! somebody who types faster gets what 0.5.1 did.
//!
//! What is decided here is only when a version is worked out, never how.

use crate::grammar::Lists;
use std::time::{Duration, Instant};

/// How long a version waits for the next key when it does not look finished.
/// The box of 0.5.1 waited as long after every key, so no plan is later than it was.
const HOLD: Duration = Duration::from_millis(100);
/// Fewer milliseconds than this from one letter of a word to the next are fast.
const FAST: f64 = 110.0;
/// With more than this a word that is in no list does not wait. It could be
/// over at any letter.
const SLOW: f64 = 150.0;

/// Words after which more has to come. `src/common.txt` has them too.
const MORE: &str = "a add an and are as at be bind by can change decrease delete disable enable for from get give go hide i increase \
                    install into is its launch let make me move my of onto open opens or our pick put reduce remap remind remove run set \
                    should show start stop switch take than the to toggle turn unbind uninstall use via want with your";
/// The keys that are held down with another one, which can be a single letter.
const HELD: &str = "super shift ctrl alt";
/// The words of two letters that a request can end in.
const TWO: &str = "am hz in ip it no on pc pm px tv ui uk up us";

fn is_in(list: &str, word: &str) -> bool {
    list.split(' ').any(|other| other == word)
}

/// The words of the training phrases, the most frequent first. `train/common.py`
/// writes the list.
fn common() -> impl Iterator<Item = &'static str> {
    include_str!("common.txt").lines()
}

/// The words in the names of the installed themes and fonts.
fn names(lists: &Lists) -> impl Iterator<Item = String> + '_ {
    lists.themes.iter().chain(&lists.fonts).flat_map(|name| name.split(' ')).map(str::to_lowercase)
}

/// What the last word of a request is.
#[derive(Debug, PartialEq)]
enum Ending {
    /// A known word, a number or a key.
    Whole,
    /// Only the start of a known word, or a word after which more has to come.
    Half,
    /// No known word starts like it.
    New,
}

fn ending(text: &str, lists: &Lists) -> Ending {
    let lower = text.to_lowercase().replace('+', " ");
    let mut words = lower.split_whitespace().rev();
    let Some(last) = words.next() else { return Ending::Half };
    let word = last.trim_matches(|c: char| !c.is_alphanumeric());
    if word.chars().count() == 1 && words.next().is_some_and(|before| is_in(HELD, before)) {
        return Ending::Whole;
    }
    if word.is_empty() || last.ends_with([',', ';', ':']) || is_in(MORE, word) || is_in(HELD, word) {
        return Ending::Half;
    }
    if word.contains(|c: char| c.is_ascii_digit()) || is_in(TWO, word) {
        return Ending::Whole;
    }
    if word.chars().count() < 3 {
        return Ending::Half;
    }
    if common().any(|other| other == word) || names(lists).any(|other| other == word) {
        return Ending::Whole;
    }
    if common().any(|other| other.starts_with(word)) || names(lists).any(|other| other.starts_with(word)) {
        return Ending::Half;
    }
    Ending::New
}

/// `text` with its last word written out as the most frequent word that starts
/// like it. `None` when there is no such word, or none that a request ends in,
/// or when the word before is a new one. Then it may be another language.
pub fn finished(text: &str, lists: &Lists) -> Option<String> {
    let (before, start) = text.rsplit_once(' ').unwrap_or(("", text));
    if start.len() < 2 || ending(before, lists) == Ending::New {
        return None;
    }
    let word = common()
        .find(|word| word.starts_with(start))
        .map(String::from)
        .or_else(|| names(lists).find(|name| name.starts_with(start)))?;
    let whole = format!("{text}{}", &word[start.len()..]);
    (word != start && ending(&whole, lists) == Ending::Whole).then_some(whole)
}

/// One key of a request that is being typed.
#[derive(Clone)]
pub struct Key {
    pub at: Instant,
    /// The usual milliseconds from one letter to the next.
    gap: f64,
}

impl Key {
    /// Whether the next key will likely be there before the model has read
    /// this version. `reading` is how many milliseconds it took the last time.
    pub fn is_fast(&self, reading: f64) -> bool {
        self.gap < reading.max(FAST)
    }

    /// How long after the key the version it made waits for the next one.
    pub fn wait(&self, text: &str, lists: &Lists, reading: f64) -> Duration {
        let ready = match ending(text, lists) {
            Ending::Whole => true,
            Ending::Half => false,
            Ending::New => self.gap >= SLOW,
        };
        if ready && !self.is_fast(reading) {
            Duration::ZERO
        } else {
            HOLD
        }
    }
}

/// How fast somebody types.
pub struct Pace {
    /// When the last version came and how long it was.
    last: Option<(Instant, usize)>,
    gap: f64,
}

impl Pace {
    pub fn new() -> Self {
        // Fast until the keys say otherwise.
        Pace { last: None, gap: 90.0 }
    }

    /// Takes in a version of `length` characters that came at `at`.
    pub fn key(&mut self, at: Instant, length: usize) -> Key {
        if let Some((last, before)) = self.last.replace((at, length)) {
            let gap = at.duration_since(last).as_secs_f64() * 1000.0;
            // A space before a new word is a key too, so only versions one
            // letter apart tell the time between two. A long one is a pause,
            // and says little about the keys after it.
            if length.abs_diff(before) == 1 {
                self.gap = self.gap * 0.7 + gap.min(2.0 * self.gap) * 0.3;
            }
        }
        Key { at, gap: self.gap }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists() -> Lists {
        Lists {
            themes: vec!["Tokyo Night".into(), "Everforest".into()],
            fonts: vec!["Hack Nerd Font".into()],
        }
    }

    #[test]
    fn a_word_that_is_cut_short_goes_on() {
        for text in [
            "mov",
            "move the",
            "move the bar to",
            "gaps 12,",
            "gaps 12 and",
            "turn on bluetoo",
            "switch to toky",
            "x",
            "super+",
            "super+sh",
            "unbind super shift",
            "Turn On Wi",
        ] {
            assert_eq!(ending(text, &lists()), Ending::Half, "{text}");
        }
        for text in [
            "move the bar",
            "gaps 1",
            "gaps 12",
            "turn on bluetooth",
            "switch to tokyo",
            "mute",
            "turn it up",
            "super+k",
            "unbind super shift q",
            "unbind super a",
            "Turn On Wifi",
        ] {
            assert_eq!(ending(text, &lists()), Ending::Whole, "{text}");
        }
        for text in ["remind me in 5 min to call zoltan", "mach die leiste", "größer"] {
            assert_eq!(ending(text, &lists()), Ending::New, "{text}");
        }
    }

    #[test]
    fn a_word_is_finished_with_the_most_frequent_one() {
        for (text, whole) in [
            ("move the bar to the bott", "move the bar to the bottom"),
            ("turn on blu", "turn on bluetooth"),
            ("use everf", "use everforest"),
        ] {
            assert_eq!(finished(text, &lists()).as_deref(), Some(whole));
        }
        // Nothing starts that way, it is a whole word, more would have to
        // come after it, one letter could be anything, or the word before is
        // not known.
        for text in ["call zolt", "gaps 1", "", "turn on ", "move th", "move the", "turn on b", "größ", "mach die bott"] {
            assert_eq!(finished(text, &lists()), None, "{text}");
        }
    }

    #[test]
    fn how_long_a_version_waits_goes_by_its_last_word_and_the_pace() {
        let start = Instant::now();
        let after = |ms: u64| start + Duration::from_millis(ms);
        let typed = |gap: u64| {
            let mut pace = Pace::new();
            (0..12).map(|n| pace.key(after(n * gap), n as usize)).last().unwrap()
        };
        let waits = |gap: u64, reading: f64| ["move the bar", "call zoltan", "move the ba"].map(|text| typed(gap).wait(text, &lists(), reading).as_millis());
        assert_eq!([waits(80, 40.0), waits(120, 40.0), waits(180, 40.0)], [[100, 100, 100], [0, 100, 100], [0, 0, 100]]);
        // Words of two letters can be the last one too.
        let short = |text: &str| typed(120).wait(text, &lists(), 40.0).as_millis();
        assert_eq!(["play music on the tv", "60 hz", "play music on th"].map(short), [0, 0, 100]);
        // A model that takes longer than the next key is not asked early.
        assert_eq!([waits(180, 170.0), waits(180, 250.0)], [[0, 0, 100], [100, 100, 100]]);
        // Neither a pause nor the first letter of a word is slow typing.
        let mut pace = Pace::new();
        for n in 0..12 {
            pace.key(after(n * 60), n as usize);
        }
        assert!(pace.key(after(800), 13).is_fast(0.0));
        assert!(pace.key(after(9000), 14).is_fast(0.0));
    }
}

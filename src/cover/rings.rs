//! What a plan with a name, a text or a time in it needs from the request.
//!
//! The model makes a new reminder of anything that has the word in it. "Scrap the
//! label reminder" set one, in ten minutes that nobody had named. The other checks
//! pass over such a plan, as its text may hold any word. So the time, the day and
//! each word beside the text are looked at here, and the names that a list, a menu
//! or a search was given.

use super::cannot::{is_one, reminds_at, Words, DOCK_LOOK, FILES, REGION, SET, WAITS};
use super::*;

const RINGS: &str = "reminder timer alarm countdown";
const NO_TIME: &str = "Makase found no time for a reminder in that. Type for example: remind me in 10 minutes to stretch";
/// What ends a reminder that is there, or makes another one of it.
const ENDS_IT: &str = "scrap bin drop toss lose delete remove cancel kill rename forget skip ditch nix erase clear stop end dismiss dump axe trash swap replace silence unset undo";
const SETS_IT: &str = "set start make create add give put begin run remind ping nudge tell wake new another";
const TOMORROW: &str = "tomorrow tmrw tmr tmrrw tmw tomoz tomo 2moro 2morrow 2mrw tomorow tommorow tommorrow";
const DONE: &str = "finished done over complete completed ready full finishes ends stops loaded";

/// A new reminder in a plan: in how many minutes, and the words of its text.
fn new_one(action: &Action) -> Option<(f64, Vec<String>)> {
    let Action::Cmd { argv } = action else { return None };
    let [reminder, minutes, text @ ..] = &argv[..] else { return None };
    let minutes = minutes.parse().ok().filter(|_| reminder == "reminder")?;
    Some((minutes, text.iter().flat_map(|text| text.split_whitespace()).map(plain).collect()))
}

/// Whether the word says when: "20", "twelve", "tonight" and "hour". "A" and "one"
/// say so only in front of such a word.
fn is_when(word: &str) -> bool {
    const COUNTS: &str = "two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty thirty forty fifty \
         sixty ninety hundred half quarter couple few dozen";
    const TIMES: &str =
        "second sec minute min hour hr h night morning evening afternoon noon midnight tonight monday tuesday wednesday thursday friday saturday sunday lunch lunchtime pomodoro";
    let is_part = |word: &str| is_one(word, COUNTS) || is_one(word, TIMES);
    word.contains(|c: char| c.is_ascii_digit())
        || word.split('-').any(is_part)
        || is_one(word, TOMORROW)
        // "Minuts" is in the list of words the model knows.
        || word.len() > 4 && ["minutes", "minute"].iter().any(|right| request::is_near(word, right))
        || request::is_slip(word, &["hour", "hours", "quarter", "tomorrow", "tonight", "twenty", "thirty", "fifteen"],
        )
}

fn is_tomorrow(word: &str) -> bool {
    is_one(word, TOMORROW) || request::is_slip(word, &["tomorrow"])
}

/// The minute of the day of "6", "18:30" and "6pm".
fn minute_of(clock: &str) -> Option<f64> {
    let bare = clock.trim_end_matches(['a', 'p', 'm']);
    let (hour, minute) = bare.split_once([':', '.']).unwrap_or((bare, "0"));
    let (hour, minute): (u32, u32) = (hour.parse().ok()?, minute.parse().ok()?);
    (hour < 24 && minute < 60).then(|| f64::from(hour * 60 + minute))
}

impl Words<'_> {
    /// "Scrap the label reminder" and "take that reminder away". What stands behind
    /// "to" and "about" is a text, and a text may end anything.
    fn ends_a_reminder(&self, start: usize, end: usize) -> bool {
        let text = (start..end)
            .find(|at| is_one(self.at(*at), "to about that") && !is_one(self.at(at + 1), RINGS))
            .unwrap_or(end);
        let Some(ring) = (start + 1..text).find(|at| is_one(self.at(*at), RINGS)) else {
            return false;
        };
        let takes = is_one(self.at(start), "take get throw put turn") && (ring..end).chain(start + 1..ring).any(|at| is_one(self.at(at), "away off out rid down"));
        is_one(self.at(start), ENDS_IT) || takes
    }

    /// "The download is finished then shut down" waits as much as one with "when".
    pub(super) fn waits_then(&self) -> bool {
        (2..self.all.len()).any(|then| {
            let start = (0..then).rev().take_while(|at| self.part[*at] == self.part[then - 1]).last().unwrap_or(then);
            // "I'm done then lock the screen" is no wait.
            let is_me = is_one(self.at(start), "im ive i");
            !is_me
                && self.at(then) == "then"
                && is_one(self.at(then - 1), DONE)
                && then - start > 1
                && !crate::reader::starts_an_order(self.at(start))
                && self.at(then + 1) != "remind"
        })
    }
}

/// Why no new reminder comes of this request, for a plan that has one. It asks to
/// end one that is set, it names no time, or it has a condition.
pub fn no_new_reminder(request: &str, actions: &[Action]) -> Option<&'static str> {
    if !actions.iter().any(|action| new_one(action).is_some()) {
        return None;
    }
    let said = Said::new(request);
    let words = Words {
        all: &said.words,
        part: &said.part,
    };
    let parts = words.starts();
    let (ends, others): (Vec<(usize, usize)>, Vec<_>) = parts.into_iter().partition(|(start, end)| words.ends_a_reminder(*start, *end));
    let times = |(start, end): &(usize, usize)| (*start..*end).any(|at| is_when(words.at(at)));
    let sets = |part: &(usize, usize)| times(part) && (part.0..part.1).any(|at| is_one(words.at(at), SETS_IT) || is_one(words.at(at), RINGS));
    if !ends.is_empty() && !others.iter().any(sets) {
        return Some(SET);
    }
    // "Post happy birthday" has no word for a reminder, and is refused for that.
    let asks = reminds_at(&said)?;
    let is_if = |at: usize| is_one(words.at(at), "if unless") && !is_one(words.before(at), "as even see know");
    let waits = |at: usize| is_if(at) || words.waits_at(at) && !said.words[..asks].iter().any(|word| is_when(word));
    if (0..asks).any(waits) {
        return Some(WAITS);
    }
    if !said.words.iter().any(|word| is_when(word)) {
        let is_set = |at: usize| is_one(words.at(at), "the my that this") && (at + 1..at + 5).any(|at| is_one(words.at(at), RINGS));
        return Some(if (0..said.words.len()).any(is_set) { SET } else { NO_TIME });
    }
    None
}

/// The same for a plan that no model wrote. What reads a list and what reads a timer
/// each look at their own words.
pub fn has_a_stray(request: &str, actions: &[Action]) -> bool {
    let does: Vec<Does> = actions.iter().filter_map(Does::of).collect();
    unexplained(request, actions, &does, clock::now().map(|now| now.0)).is_some()
}

/// Why an order behind "the download is finished then" has to wait.
pub fn comes_after(request: &str) -> Option<&'static str> {
    let said = Said::new(request);
    let words = Words {
        all: &said.words,
        part: &said.part,
    };
    (words.waits_then() && reminds_at(&said).is_none()).then_some(WAITS)
}

/// Why a request to delete files does not end in the list of packages to remove.
pub fn no_package(request: &str, actions: &[Action]) -> Option<&'static str> {
    const FOLDERS: &str = "download document picture photo music video desktop folder usb drive disk inbox";
    const HELD: &str = "file folder photo picture document screenshot download invoice video song homework";
    let removes = |action: &Action| matches!(action, Action::Cmd { argv } if argv.last().is_some_and(|last| last == "remove.package"));
    let said = Said::new(request);
    let has = |list: &str| said.words.iter().any(|word| is_one(word, list));
    let from = || {
        let is_from = |at: usize| is_one(&said.words[at], "from in") && said.words[at + 1..].iter().take(2).any(|word| is_one(word, FOLDERS));
        (0..said.words.len()).any(is_from)
    };
    (actions.iter().any(removes) && !has("uninstall package app application program software") && (has(HELD) || from())).then_some(FILES)
}

/// Why a plan is for nothing of this sort. Of the dock the model knows where it is
/// and what is pinned to it. So "make the dock glassy" pinned an app called glassy.
/// The only region it knows is one of the screen, to take a picture of, and for a
/// region with a country it took the keyboard of that country.
pub fn no_such_thing(request: &str, actions: &[Action]) -> Option<&'static str> {
    const LOOKS: &str =
        "glass glassy transparent translucent see see-through seethrough solid opaque blur blurry blurred frosted clear dark darker light lighter color colored colour coloured \
         background look style big bigger larger small smaller tiny thin thinner thick thicker round rounded rounder flat";
    const CLEAR: &str = "glass glassy transparent translucent see-through seethrough blur blurry blurred frosted";
    const KEYS: &str = "keyboard key keys layout language type typing letters";
    const PICTURES: &str = "screenshot shot shoot snapshot picture image capture snap snip grab photo screengrab screencap clip cut crop select copy save screen area part";
    let said = Said::new(request);
    let has = |list: &str| said.words.iter().any(|word| is_one(word, list));
    let runs = |start: &[&str]| {
        actions
            .iter()
            .any(|action| matches!(action, Action::Cmd { argv } if argv.iter().take(start.len()).eq(start.iter())))
    };
    let pins_a_look = |action: &Action| matches!(action, Action::Cmd { argv } if matches!(&argv[..], [dock, pin, app] if dock == "dock" && pin.ends_with("pin") && is_one(app, LOOKS) && !crate::apps::is_known(app)));
    let hides = || (runs(&["dock", "visibility"]) || runs(&["dock", "autohide"])) && has(CLEAR) && !has("hide hidden show");
    if has("dock") && !has("pin unpin") && (actions.iter().any(pins_a_look) || hides()) {
        return Some(DOCK_LOOK);
    }
    let sets_keys = || actions.iter().any(|action| matches!(action, Action::Set { key, .. } if key == "input.kb_layout"));
    (has("region") && (runs(&["capture", "screenshot"]) && !has(PICTURES) || sets_keys() && !has(KEYS))).then_some(REGION)
}

/// A word of the request that a name, a text or a time of the plan does not
/// explain. `now` is the minute of the day.
pub(super) fn unexplained(request: &str, actions: &[Action], does: &[Does], now: Option<u32>) -> Option<String> {
    let said = Said::new(request);
    let made: Vec<(f64, Vec<String>)> = actions.iter().filter_map(new_one).collect();
    let time = || said.time_of_another(&made, now);
    time()
        .or_else(|| said.beside_the_text(&made, does))
        .or_else(|| said.one_of_all_reminders(does))
        .or_else(|| said.no_package(does))
        .or_else(|| actions.iter().find_map(|action| said.no_name(action)))
}

impl Said {
    /// The time that no reminder of these is at: the day that was dropped, a clock
    /// that was read as minutes, and minutes before something that has its own time.
    fn time_of_another(&self, made: &[(f64, Vec<String>)], now: Option<u32>) -> Option<String> {
        let in_text = |word: &str| made.iter().any(|(_, text)| text.iter().any(|one| one == word));
        let word = |at: usize| self.words.get(at).map_or("", String::as_str);
        let is_today = |minutes: f64| now.is_some_and(|now| now >= 4 * 60 && f64::from(now) + minutes < 24.0 * 60.0);
        let is_unit = |word: &str| is_one(word, "minute min m second sec hour hr h") || ["minutes", "minute"].iter().any(|right| request::is_near(word, right));
        let lost = |at: usize| {
            let said = word(at);
            // "Remind me tomorow at 9" came out as today at 9.
            if is_tomorrow(said) && !in_text(said) && made.iter().all(|(minutes, _)| is_today(*minutes)) {
                return true;
            }
            // "An alarm for 515" came out as one in 515 minutes. "Timer 120" has minutes.
            let digits: String = said.chars().filter(char::is_ascii_digit).collect();
            let is_clock = (3..=4).contains(&digits.len())
                && said.chars().all(|c| c.is_ascii_digit() || c == ':' || c == '.')
                && digits.parse::<u32>().is_ok_and(|clock| clock / 100 < 24 && clock % 100 < 60);
            let of_timer = at > 0 && is_one(word(at - 1), "timer countdown in") || is_one(word(at + 1), "timer countdown");
            if is_clock && !of_timer && !is_unit(word(at + 1)) && made.iter().any(|(minutes, _)| digits.parse() == Ok(*minutes)) {
                return true;
            }
            // "The meeting is at 3, remind me 10 minutes before" came out as in 10 minutes.
            let count = |at: usize| match word(at) {
                "a" | "an" if at > 0 && word(at - 1) == "half" => Some(0.5),
                "a" | "an" if at > 1 && word(at - 2) == "quarter" => Some(0.25),
                "a" | "an" => Some(1.0),
                "half" => Some(0.5),
                word => word.parse::<f64>().ok(),
            };
            let long = if is_one(word(at.wrapping_sub(1)), "hour hr h") { 60.0 } else { 1.0 };
            let before = is_one(said, "before beforehand prior") && at > 1 && is_unit(word(at - 1)) && (at < 3 || word(at - 3) != "in");
            if let Some(early) = at.checked_sub(2).and_then(count).filter(|_| before).map(|count| count * long) {
                let clock = (0..self.words.len()).filter(|at| is_one(word(*at), "at before")).find_map(|at| minute_of(word(at + 1)));
                // A clock may be in the morning or in the evening, and a minute may pass.
                let is_right = |minutes: f64| match (clock, now) {
                    (Some(clock), Some(now)) => (clock - early - f64::from(now) - minutes + 1.0).rem_euclid(12.0 * 60.0) <= 2.0,
                    _ => minutes != early,
                };
                return !made.iter().any(|(minutes, _)| is_right(*minutes));
            }
            // "I have to leave at 5, remind me at 10 to" has two times, and a reminder one.
            let is_time = |at: usize| word(at) == "at" && word(at + 1).starts_with(|c: char| c.is_ascii_digit()) && !in_text(word(at + 1));
            made.len() == 1 && is_time(at) && (0..at).any(is_time)
        };
        (!made.is_empty()).then(|| (0..self.words.len()).find(|at| lost(*at)))?.map(|at| self.words[at].clone())
    }

    /// A word of the part that asks for the reminder, when it is neither in the text
    /// nor about the time. "Remind me the dentist to call" has the text "call".
    fn beside_the_text(&self, made: &[(f64, Vec<String>)], does: &[Does]) -> Option<String> {
        const ASKS: &str = "shout yell buzz beep poke nudge ping notify alert warn let know forget remember create quick short called named label labeled title titled saying text \
             message note clock count down stopwatch session focus work study call countdown away past til till until every ring heads sign signal exactly around about roughly hence before beforehand prior";
        let [(_, text)] = made else { return None };
        if does.len() != 1 {
            return None;
        }
        let asks = reminds_at(self)?;
        let in_a_remark = self.remarks();
        let explains = |word: &String| {
            // "The next one" has a number in the text, as it is compared here.
            ["*", "one"].contains(&word.as_str())
                || asked::is_passed_over(word)
                || is_when(word)
                || [ASKS, RINGS, SETS_IT].iter().any(|list| is_one(word, list))
                || request::is_slip(word, &["remind", "reminder", "timer", "alarm", "please", "about"])
                || text
                    .iter()
                    .any(|one| one == word || one.contains(word.as_str()) || request::is_near(word, one) || request::is_near(one, word))
        };
        // "The daily standup" is still the standup.
        let is_of_the_text = |at: usize| self.words.get(at + 1).is_some_and(|next| text.contains(next));
        // "Before bed" and "after lunch".
        let is_a_moment = |at: usize| at > 0 && is_one(&self.words[at - 1], "before after by");
        let beside = |(at, word): &(usize, &String)| {
            self.part[*at] == self.part[asks] && !in_a_remark.contains(&self.part[*at]) && !explains(word) && !is_of_the_text(*at) && !is_a_moment(*at)
        };
        self.words.iter().enumerate().find(beside).map(|(_, word)| word.clone())
    }

    /// "Clear every reminder" is too much for "get rid of the alarm for work".
    fn one_of_all_reminders(&self, does: &[Does]) -> Option<String> {
        let clears = does.iter().any(|does| does.line == "reminder clear");
        let one = self.words.iter().any(|word| ["reminder", "timer", "alarm"].contains(&word.as_str()));
        let all = self.words.iter().any(|word| is_one(word, "all every everything any"));
        let about = self
            .words
            .windows(2)
            .find(|two| is_one(&two[0], "for about") && !is_one(&two[1], "me today now good tonight ever the"));
        about.filter(|_| clears && one && !all).map(|two| two[1].clone())
    }

    /// What should be removed, when it is a thing with "the" or "my" in front and no
    /// app anybody knows. The list of packages has apps.
    fn no_package(&self, does: &[Does]) -> Option<String> {
        if !does.iter().any(|does| does.line == "menu summon remove.package") || self.words.iter().any(|word| is_one(word, "uninstall package app application program software")) {
            return None;
        }
        let held = self
            .words
            .windows(3)
            .find(|three| is_one(&three[0], "remove delete rid of drop erase wipe") && is_one(&three[1], "the my this that these those old all"))?;
        (!crate::apps::is_known(&held[2])).then(|| held[2].clone())
    }

    /// The name or the text that a card got, when it is a word of the desktop or of
    /// the order: an app called "screen", and a search for "open".
    fn no_name(&self, action: &Action) -> Option<String> {
        const ORDERS: &str = "open close show hide away off on play start stop launch now again back";
        let Action::Do { card, with, .. } = action else { return None };
        let name = with.first()?.to_lowercase();
        let has = |word: &str| self.words.iter().any(|said| said == word);
        if [".app", "app."].iter().any(|of| card.contains(of)) {
            let name = name.strip_suffix(".desktop")?;
            let is_thing = THINGS.iter().any(|(_, names)| names.contains(&name));
            return (is_thing && has(name) && !crate::apps::is_known(name)).then(|| name.to_string());
        }
        let is_text = ["open.search", "open.videos", "open.music", "open.maps"].contains(&card.as_str());
        let says_nothing = !name.is_empty() && name.split(' ').all(|word| is_one(word, ORDERS));
        (is_text && says_nothing).then_some(name)
    }

    /// With the slips in the names of things put right: "open my calender".
    pub(super) fn spelled(mut self) -> Said {
        let names = || THINGS.iter().flat_map(|(_, names)| names.iter()).filter(|name| !name.contains(' '));
        for word in &mut self.words {
            if word.len() > 3 && request::is_no_word(word) {
                if let Some(right) = names().find(|name| request::is_near(word, name)) {
                    *word = right.to_string();
                }
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(words: &[&str]) -> Action {
        Action::Cmd {
            argv: words.iter().map(|word| word.to_string()).collect(),
        }
    }

    fn card(card: &str, with: &[&str]) -> Action {
        Action::Do {
            card: card.into(),
            with: with.iter().map(|word| word.to_string()).collect(),
            on: None,
        }
    }

    /// At seven in the morning.
    fn stray(request: &str, action: Action) -> Option<String> {
        let does = Does::of(&action).unwrap();
        unexplained(request, &[action], &[does], Some(7 * 60))
    }

    #[test]
    fn a_reminder_that_is_set_is_no_new_one() {
        for request in [
            "scrap the label reminder",
            "scrap the 6.30 reminder",
            "delete the bio reminder",
            "never mind the plumber, he has already been, take that reminder away",
            "the plumber came already so lose that reminder",
            "swap the gym reminder for a swim one",
            "the dentist reminder take away",
            "rename the dentist reminder to doctor",
            "the homework reminder isnt needed",
        ] {
            assert_eq!(no_new_reminder(request, &[cmd(&["reminder", "10", "x"])]), Some(SET), "{request}");
        }
        for request in [
            "set a reminder to cancel the gym in 20 minutes",
            "remind me in 15 minutes to delete the old photos",
            "remind me at 3 to drop the timer off",
            "cancel the pasta timer and set a timer for 10 minutes",
            "set the oven timer to 20 minutes",
            "reminder in 20 minutes, drop the kids off",
            "get a timer going for 5 minutes",
            "put a reminder in for an hour from now",
            "half an hour timer",
            "remind me tonight to call mum",
        ] {
            assert_eq!(no_new_reminder(request, &[cmd(&["reminder", "20", "x"])]), None, "{request}");
        }
        assert_eq!(no_new_reminder("scrap the label reminder", &[cmd(&["reminder", "clear"])]), None);
    }

    #[test]
    fn a_reminder_needs_a_time_and_no_condition() {
        let made = [cmd(&["reminder", "10", "x"])];
        assert_eq!(no_new_reminder("remind me to call mum", &made), Some(NO_TIME));
        for request in [
            "if it rains remind me to close the window in 10 minutes",
            "if im still in a call at 5 push my reminders back half an hour",
            "when the pasta timer goes turn the music down",
        ] {
            assert_eq!(no_new_reminder(request, &made), Some(WAITS), "{request}");
        }
        assert_eq!(no_new_reminder("post happy birthday on the wall of my friend", &made), None);
        assert_eq!(no_new_reminder("remind me in 10 minutes to ask if it rains", &made), None);
    }

    #[test]
    fn a_reminder_is_at_the_time_that_was_named() {
        for (request, minutes, text, word) in [
            ("remind me tmrw at 8 to bring my shoes", "60", "bring my shoes", "tomorrow"),
            ("remind me tomorow at 9 to ring the dentist", "120", "ring the dentist", "tomorrow"),
            ("set an alarm for 515", "515", "", "515"),
            ("set a reminder for 9:30 to call mum", "930", "call mum", "9:30"),
            ("meeting with sam at 3 remind me 10 minutes before", "10", "meeting with sam", "before"),
            ("train at 6 remind me 20 minutes before", "60", "train", "before"),
            ("i have to leave at 5 remind me at 10 to", "180", "leave", "at"),
        ] {
            assert_eq!(stray(request, cmd(&["reminder", minutes, text])).as_deref(), Some(word), "{request}");
        }
        for (request, minutes, text) in [
            ("remind me tomorow at 9 to ring the dentist", "1560", "ring the dentist"),
            ("remind me in 10 minutes about tomorrow", "10", "tomorrow"),
            ("timer for 200 minutes", "200", ""),
            ("timer 130", "130", ""),
            ("remind me at 9:30 to call mum", "150", "call mum"),
            ("meeting at 3 remind me 10 minutes before", "470", "meeting"),
            ("the match starts at 8, ping me half an hour before", "750", "match starts"),
            ("remind me 5 minutes before 10:30", "205", ""),
            ("remind me at 10:45 that the meeting starts at 11", "225", "the meeting starts at 11"),
        ] {
            assert_eq!(stray(request, cmd(&["reminder", minutes, text])), None, "{request}");
        }
    }

    #[test]
    fn every_word_beside_the_text_is_for_the_time() {
        for (request, text, word) in [
            ("remind me the dentist to call in 20 minutes", "call", "dentist"),
            ("remind me in 20 minutes about the invoice", "20", "invoice"),
        ] {
            assert_eq!(stray(request, cmd(&["reminder", "20", text])).as_deref(), Some(word), "{request}");
        }
        for (request, text) in [
            ("remind me in 20 minutes to birng my shoes", "bring my shoes"),
            ("remind me in 20 minuts to stretch", "stretch"),
            ("can you give me a shout in 20 mins please", ""),
            ("the kettle is on, tell me in 20 minutes", ""),
            ("remind me in 20 min to eat before the next one", "eat before the next one"),
            ("one more timer, 20 minutes", ""),
            ("remind me before bed in 20 minutes to lock the door", "lock the door"),
            ("set a timer for 20 min im having a nap", "im having a nap"),
        ] {
            assert_eq!(stray(request, cmd(&["reminder", "20", text])), None, "{request}");
        }
    }

    #[test]
    fn a_slip_hides_no_order_in_a_text() {
        for (request, text) in [
            ("remind me at half 6 about parents evening and open my calender", "parents evening and open my calender"),
            ("remind me in an hour to stretch and mute the sund", "stretch and mute the sund"),
        ] {
            assert!(left_over(request, &[cmd(&["reminder", "60", text])]).order.is_some(), "{request}");
        }
    }

    #[test]
    fn packages_are_no_files() {
        let list = || cmd(&["menu", "summon", "remove.package"]);
        assert_eq!(no_package("delete the old checkpoints from downloads", &[list()]), Some(FILES));
        assert_eq!(stray("remove the old checkpoints", list()).as_deref(), Some("old"));
        for request in ["uninstall gimp", "remove spotify", "delete discord", "uninstall the calculator app", "get rid of ripgrep"] {
            assert_eq!(no_package(request, &[list()]), None, "{request}");
            assert_eq!(stray(request, list()), None, "{request}");
        }
    }

    #[test]
    fn a_look_is_no_app_and_a_region_may_be_a_country() {
        let pin = |app: &str| [cmd(&["dock", "pin", app])];
        for (request, app) in [
            ("make the dock glassy", "glassy"),
            ("glassy dock", "glassy"),
            ("give the dock a transparent background", "transparent"),
            ("i want a smaller dock", "smaller"),
        ] {
            assert_eq!(no_such_thing(request, &pin(app)), Some(DOCK_LOOK), "{request}");
        }
        for (request, app) in [
            ("pin glassy to the dock", "glassy"),
            ("put firefox in the dock", "firefox"),
            ("add spotify to the dock", "spotify"),
        ] {
            assert_eq!(no_such_thing(request, &pin(app)), None, "{request}");
        }
        let shot = [cmd(&["capture", "screenshot", "region"])];
        for request in ["change my region", "set the region to germany", "region settings"] {
            assert_eq!(no_such_thing(request, &shot), Some(REGION), "{request}");
        }
        let keys = |to: &str| {
            [Action::Set {
                key: "input.kb_layout".into(),
                to: to.into(),
            }]
        };
        assert_eq!(no_such_thing("set my region to germany", &keys("de")), Some(REGION));
        assert_eq!(no_such_thing("set the keyboard region to uk", &keys("gb")), None);
        let hidden = [cmd(&["dock", "visibility", "hidden"])];
        assert_eq!(no_such_thing("make the dock blurry", &hidden), Some(DOCK_LOOK));
        assert_eq!(no_such_thing("hide the dock", &hidden), None);
        for request in ["screenshot a region", "capture a region", "snip this region", "take a picture of a region", "grab an area"] {
            assert_eq!(no_such_thing(request, &shot), None, "{request}");
        }
    }

    #[test]
    fn a_word_of_the_desktop_is_no_name() {
        assert_eq!(stray("sound off but leave the screen", card("close.app", &["screen.desktop"])).as_deref(), Some("screen"));
        assert_eq!(stray("volume 20 and then youtube open", card("open.videos", &["open"])).as_deref(), Some("open"));
        assert_eq!(stray("close firefox", card("close.app", &["firefox.desktop"])), None);
        assert_eq!(stray("search youtube for open mic night", card("open.videos", &["open mic night"])), None);
        assert_eq!(stray("the alarm for work, get rid of it", cmd(&["reminder", "clear"])).as_deref(), Some("work"));
        assert_eq!(stray("clear all the reminders for today", cmd(&["reminder", "clear"])), None);
    }

    #[test]
    fn what_is_done_first_is_a_condition() {
        for request in ["download is finished then computer shut down", "the upload is done, then lock the computer"] {
            assert_eq!(surely_cannot(request), Some(WAITS), "{request}");
        }
        // Whoever says "I am done" is done by now.
        for request in ["mute the sound then lock the computer", "i am done then lock it"] {
            assert_eq!(surely_cannot(request), None, "{request}");
        }
    }
}

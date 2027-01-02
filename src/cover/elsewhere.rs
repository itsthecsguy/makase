//! Requests about something that is not this desktop: a person in a call, a part
//! of a document, a TV, a window that is gone.
//!
//! They use the words of the desktop. "Mute everyone in the meeting" has the word
//! for the sound, and "make the font on slide 4 bigger" the one for the text size.
//! So a card or a sure model makes a plan of them. What is looked at here comes
//! before both, and each rule needs the verb and the other thing in one part of
//! the request. "Mute the sound, everyone in the meeting hears it" is an order for
//! the desktop with a reason behind it.

use super::cannot::*;
use super::*;

const PEOPLE: &str = "Makase cannot do that for other people in a call. It only changes the sound of this computer.";
const CLOSED: &str = "Makase cannot bring back what was closed. Say the name of an app to open it again.";
const CLOSED_TAB: &str = "Makase cannot bring back what was closed. In most browsers Ctrl+Shift+T opens the last tab again.";
const DELETED: &str = "Makase cannot bring back what was deleted. It may still be in the trash, so type: open the trash";
const RINGS: &str = "Makase can set a timer, but it cannot do something else when the timer ends.";

/// Verbs that change how something looks, sounds or stands.
const CHANGES: &str =
    "make change set turn switch put add remove increase decrease raise lower enlarge shrink resize center centre align rotate highlight underline delete hide color colour \
     replace insert swap crop give use reduce get crank mute unmute dim brighten double halve blur split";

/// The small words in front of a noun.
const LEADS: &str =
    "the a an my our your his her their this that these those all every each first second third fourth fifth last next previous whole new old big small front back left right top bottom other video 1 2 3 4 5 6 7 8 9 10";

/// What holds text and pictures in another program.
const PAPERS: &str =
    "slide slideshow page paragraph chapter heading headline title caption footer footnote header column row cell table chart graph spreadsheet presentation deck document doc \
     essay email mail article pdf poem resume cv report diagram figure layer newsletter invoice poster flyer brochure website webpage";
/// Parts of these. None of them is ever a window of its own.
const PARTS: &str = "heading headline paragraph footnote subtitle column row cell layer";
/// The places of this desktop. "Put the slides on the other screen" moves a window.
const DESK: &str = "window workspace monitor screen display fullscreen desktop bar dock terminal";

/// People that somebody is in a call or a room with.
const FOLK: &str = "everyone everybody people person participant guest presenter audience class student teacher professor colleague coworker boss client customer team crowd caller host attendee \
     moderator guy woman lady man kid others him her";
const CALLS: &str = "call meeting class classroom lesson lecture webinar conference zoom teams meet discord lobby channel chat server huddle session standup";

/// Whose a computer can be when it is not this one.
const FAMILY: &str =
    "wife husband partner mom mum mother dad father son daughter kid child brother sister grandma grandpa friend neighbor neighbour roommate boss colleague coworker client \
     guest";

/// Machines with a sound or a screen of their own.
const MACHINES: &str = "tv telly television projector beamer soundbar stereo radio receiver phone iphone tablet ipad alexa console xbox playstation ps5 switch chromecast";

impl Words<'_> {
    /// The first of `list` behind one of `before`, with only small words between:
    /// "on the second slide".
    fn placed(&self, part: (usize, usize), before: &str, list: &str) -> Option<usize> {
        (part.0..part.1).filter(|at| is_one(self.at(*at), before)).find_map(|at| {
            let noun = (at + 1..part.1).find(|at| !is_one(self.at(*at), LEADS))?;
            is_one(self.at(noun), list).then_some(noun)
        })
    }

    fn part_has(&self, part: (usize, usize), list: &str) -> bool {
        (part.0..part.1).any(|at| is_one(self.at(at), list))
    }

    /// Somebody else, and not this computer: "turn the presenter up", "the mic of
    /// the guest".
    fn is_for_people(&self, part: (usize, usize)) -> bool {
        let verb = self.at(part.0);
        let object = self.object(part.0);
        let folk = object.clone().find(|at| is_one(self.at(*at), FOLK));
        let in_call = self.placed(part, "in on from of at", CALLS).is_some();
        if ["mute", "unmute", "silence"].contains(&verb) {
            // "Mute everyone" alone may mean the sound.
            return folk.is_some_and(|at| in_call || self.at(at + 1) == "else" || !is_one(self.at(at), "everyone everybody people him her"));
        }
        let sounds = "volume mic microphone sound audio voice camera webcam";
        if !is_one(verb, "turn make set lower raise crank reduce increase") {
            return false;
        }
        let louder = self.part_has(part, "up down louder quieter softer loud quiet") || is_one(verb, "lower raise");
        let of_folk = self.part_has(part, sounds) && self.placed(part, "of for from", FOLK).is_some();
        let first = object.clone().find(|at| !is_one(self.at(*at), LEADS));
        of_folk || louder && folk.is_some() && folk == first
    }

    /// A part of a page or a slide, or something on one.
    fn is_on_paper(&self, part: (usize, usize)) -> bool {
        if !is_one(self.at(part.0), CHANGES) || self.part_has(part, DESK) || self.part_has(part, "full") {
            return false;
        }
        // "Make a backup of my documents" is about files.
        if self.part_has(part, "backup copy folder file") {
            return false;
        }
        let parts = self.object(part.0).any(|at| is_one(self.at(at), PARTS) || self.at(at) == "slide" && at > part.0 + 1);
        // "Turn the page background yellow", "change the background of my video call".
        let of_a_page = (part.0..part.1).any(|at| is_one(self.at(at), PAPERS) && is_one(self.at(at + 1), "background color colour font text margin"));
        let in_a_call = self.part_has(part, "background") && self.placed(part, "in of for on", CALLS).is_some();
        // "Set this photo as the wallpaper" is for the desktop, and so is a brighter screen.
        let is_photo = self
            .object(part.0)
            .any(|at| is_one(self.at(at), "photo photograph selfie") || is_one(self.at(at), "picture image") && is_one(self.at(at + 1), "brighter darker sharper lighter"))
            && !is_one(self.at(part.0), "set use put change add get turn")
            && !self.part_has(part, "background wallpaper");
        let is_profile =
            (part.0..part.1).any(|at| self.at(at) == "profile" && is_one(self.at(at + 1), "picture photo pic image") || self.at(at) == "status" && self.before(at) == "my");
        parts || of_a_page || in_a_call || is_photo || is_profile || self.placed(part, "on in of at from around under above below inside behind", PAPERS).is_some()
    }

    /// The sound or the light of another machine, or a room with its own.
    fn is_of_a_machine(&self, part: (usize, usize)) -> Option<String> {
        let verb = self.at(part.0);
        if !is_one(verb, CHANGES) {
            return None;
        }
        if self.placed(part, "with use using", "remote").is_some() || verb == "use" && self.part_has(part, "remote") {
            return Some("a remote".into());
        }
        // "Change the wifi to the one of my phone" picks a network.
        if self.part_has(part, "wifi network internet") && self.part_has(part, "to") {
            return None;
        }
        // "Put my phone on silent".
        let is_put_on = verb == "put" && self.part_has(part, "silent mute vibrate disturb dnd airplane charge charger");
        if let Some(at) = self.object(part.0).next().filter(|at| is_put_on && is_one(self.at(*at), MACHINES)) {
            return Some(format!("the {}", self.at(at)));
        }
        let adjusts = self.part_has(
            part,
            "volume sound audio wifi bluetooth notification brightness channel bass louder quieter brighter dimmer",
        ) || is_one(verb, "mute unmute");
        // "Switch the sound to the tv" is another output, and "put it on the tv" a screen.
        if adjusts && !is_one(verb, "put switch use") {
            if let Some(at) = self.placed(part, "on of for from", MACHINES) {
                return Some(format!("the {}", self.at(at)));
            }
        }
        let room = self.placed(part, "in", "kitchen bedroom bathroom garage garden hallway basement attic living porch balcony room");
        let is_heard = adjusts || self.part_has(part, "light lamp radio music speaker heating temperature");
        if let Some(at) = room.filter(|_| is_heard) {
            let room = if self.at(at) == "living" { "living room" } else { self.at(at) };
            return Some(format!("what is in the {room}"));
        }
        // "Dim the lights" alone may mean the screen. The keyboard has some, too.
        let lights = (part.0 + 1..part.1).find(|at| self.at(*at) == "lights" && is_one(self.before(*at), "the my all these our"));
        let is_screen = part.1 - part.0 <= 4 && is_one(verb, "dim lower turn") && !self.part_has(part, "on off");
        let names_a_key = self.part_has(part, "keyboard key");
        lights.filter(|_| !is_screen && !names_a_key).map(|_| "the lights".into())
    }

    /// "Turn off my wife's laptop" is no order for this one.
    fn is_another_computer(&self, part: (usize, usize)) -> bool {
        let owned = |at: usize| is_one(self.before(at), FAMILY) || is_one(self.before(at), "other another second his her their");
        let orders = "turn switch shut power restart reboot lock unlock suspend hibernate log sleep wake put start close";
        // "Put Spotify on the other desktop" is about a workspace.
        let may_be = |at: usize| self.at(at) != "desktop" || is_one(self.at(part.0), "turn switch shut power restart reboot suspend hibernate");
        let is_server = self.object(part.0).any(|at| self.at(at) == "server");
        is_one(self.at(part.0), orders) && is_server
            || is_one(self.at(part.0), orders)
                && (part.0 + 1..part.1).any(|at| is_one(self.at(at), "computer laptop pc machine macbook notebook desktop") && owned(at) && may_be(at))
    }

    /// "Put the baby to sleep".
    fn is_for_a_sleeper(&self, part: (usize, usize)) -> bool {
        let who = self
            .object(part.0)
            .next()
            .is_some_and(|at| is_one(self.at(at), FAMILY) || is_one(self.at(at), "baby toddler him her them kiddo dog cat"));
        is_one(self.at(part.0), "put get send") && who && self.part_has(part, "sleep bed up awake")
    }

    /// "Switch off the coffee machine".
    fn is_an_appliance(&self, part: (usize, usize)) -> bool {
        const KINDS: &str = "coffee espresso washing drying sewing fax answering slot ice";
        (part.0 + 1..part.1).any(|at| self.at(at) == "machine" && is_one(self.before(at), KINDS))
    }

    /// "Get the window back that I just closed", "undo closing the tab".
    fn is_gone(&self, part: (usize, usize)) -> Option<&'static str> {
        const BACK: &str = "get bring give restore reopen open undo recover undelete unclose find retrieve want need return";
        if !is_one(self.at(part.0), BACK) && self.at(part.1 - 1) != "back" {
            return None;
        }
        let names_an_app = (part.0..part.1).any(|at| crate::apps::is_known(self.at(at)) && !is_one(self.at(at), "files notes photos mail calendar music"));
        let was = |list: &str| {
            (part.0 + 1..part.1).any(|at| {
                let by_me = || (at.saturating_sub(3)..at).any(|at| is_one(self.at(at), "i we he she they just accidentally last recently got was my"));
                is_one(self.at(at), list) && self.at(at + 1) != "captions" && by_me()
            })
        };
        let undoes = |word: &str| is_one(self.at(part.0), "undo") && (part.0 + 1..part.1).any(|at| self.at(at) == word);
        if was("deleted erased trashed") || undoes("deleting") {
            return Some(DELETED);
        }
        if names_an_app || !(was("closed quit killed") || undoes("closing")) {
            return None;
        }
        Some(if self.part_has(part, "tab page site website browser") { CLOSED_TAB } else { CLOSED })
    }
}

fn not_ours(what: &str) -> String {
    format!("Makase only works on this desktop. It cannot control {what}.")
}

/// What a request is about, if that is no part of this desktop, in one sentence.
/// A list gets one only when none of its orders is for the desktop.
pub fn elsewhere(request: &str) -> Option<String> {
    found(request, false)
}

/// The same for a list in which another order is for the desktop. Read part by part,
/// "mute everyone in the meeting" behind a timer would mute this computer.
pub fn partly_elsewhere(request: &str) -> Option<String> {
    let why = found(request, true)?;
    // In "mute Jonas, his mic is so loud" there is no rest to ask for.
    let said = Said::new(request);
    let words = Words {
        all: &said.words,
        part: &said.part,
    };
    let orders = |part: &(usize, usize)| crate::reader::starts_an_order(words.at(part.0)) || words.part_has(*part, "timer alarm countdown");
    Some(match words.starts().iter().filter(|part| orders(part)).count() {
        0 | 1 => why,
        _ => format!("{why} Ask for the rest alone."),
    })
}

fn found(request: &str, in_part: bool) -> Option<String> {
    let said = Said::new(request);
    let words = Words {
        all: &said.words,
        part: &said.part,
    };
    if said
        .words
        .iter()
        .any(|word| word.contains('+') || is_one(word, "super ctrl alt bind rebind keybind shortcut key"))
    {
        return None;
    }
    if ends_with_a_timer(&words) {
        return Some(RINGS.into());
    }
    // A timer has its name in front of the next order, and a reminder may be about anything.
    let is_timer = |at: usize| in_part && is_one(&said.words[at], "timer alarm countdown");
    if reminds_at(&said).is_some_and(|at| !is_timer(at)) {
        return None;
    }
    let about = |part: (usize, usize)| -> Option<String> {
        if words.is_for_people(part) || of_somebody(request, part.0, &words) {
            return Some(PEOPLE.into());
        }
        if words.is_another_computer(part) {
            return Some(not_ours("another computer"));
        }
        if words.is_for_a_sleeper(part) {
            return Some("Makase only works on this desktop. It cannot do that for a person.".into());
        }
        if words.is_an_appliance(part) {
            return Some(not_ours("that machine"));
        }
        if words.is_on_paper(part) {
            return Some(INSIDE.into());
        }
        if let Some(what) = words.is_of_a_machine(part) {
            return Some(not_ours(&what));
        }
        words.is_gone(part).map(String::from)
    };
    let mut found = None;
    for part in words.starts() {
        match about(part) {
            Some(why) => found = found.or(Some(why)),
            // What is no order tells why.
            None if words.is_told(part.0) || in_part => {}
            None => return None,
        }
    }
    found
}

/// "Marta's volume" and "turn Ben's mic down". A name has nothing else to tell it by.
fn of_somebody(request: &str, start: usize, words: &Words) -> bool {
    const OURS: &str = "its it that thats lets whats computer laptop pc machine system desktop headphone headset speaker earbud airpod today mic music song video game";
    if !is_one(words.at(start), "turn make set lower raise crank reduce increase mute unmute") {
        return false;
    }
    let sounds = "volume mic microphone voice audio sound camera";
    if words.all.windows(2).any(|two| is_one(&two[0], "his her their") && is_one(&two[1], sounds)) {
        return true;
    }
    let typed: Vec<String> = request.split_whitespace().map(|word| word.to_lowercase().replace('\u{2019}', "'")).collect();
    typed.windows(2).any(|two| {
        let owner = two[0].strip_suffix("'s").filter(|owner| !owner.is_empty());
        let has = is_one(two[1].trim_end_matches([',', '.', '!']), sounds);
        has && owner.is_some_and(|owner| !is_one(owner, OURS) && !crate::apps::is_known(owner))
    })
}

/// "20 minute timer and email Jonas when it goes off", "timer for 5 minutes, then
/// shut down". The order would be carried out at once.
fn ends_with_a_timer(words: &Words) -> bool {
    let starts = words.starts();
    let Some(timer) = (0..words.all.len()).find(|at| is_one(words.at(*at), "timer countdown alarm")) else {
        return false;
    };
    let rings = |at: usize| {
        is_one(words.at(at), "when once as after")
            && (at + 1..at + 4).any(|at| is_one(words.at(at), "it timer that thats its"))
            && (at + 2..at + 6).any(|at| is_one(words.at(at), "ring rings goes off done up over ends finishes beeps runs finished expires"))
    };
    let ends_all = |part: (usize, usize)| {
        words.before(part.0) == "then"
            && (is_one(words.at(part.0), "put send go") && words.part_has(part, "sleep hibernate")
                || is_one(words.at(part.0), "shutdown reboot restart suspend hibernate logout") && part.1 - part.0 <= 3
                || is_one(words.at(part.0), "shut turn switch power log")
                    && words.part_has(part, "down off out")
                    && words.part_has(part, "computer laptop pc machine system everything me it down"))
    };
    starts.iter().any(|part| {
        let is_later = (part.0..words.all.len()).any(rings) || ends_all(*part);
        part.0 > timer && is_later && !is_one(words.at(part.0), "remind tell ping wake let notify") && !words.is_told(part.0) && !is_one(words.at(part.0), "when once")
    })
}

/// Words that may mean this desktop or something beside it, so the plan is shown
/// with a doubt: an ad in a page is not skipped by going ahead in the music, and
/// the lights may be those of the room.
pub fn may_be_elsewhere(request: &str) -> bool {
    let said = Said::new(request);
    // "Remind me in 20 minutes to turn off the lights" only says it.
    if reminds_at(&said).is_some() {
        return false;
    }
    let has = |list: &str| said.words.iter().any(|word| is_one(word, list));
    let skips = has("ad advert advertisement commercial") && has("skip past over through forward fastforward");
    let lights = said.words.iter().any(|word| word == "lights") && !has("keyboard key night screen display brightness");
    // The size of the text is for every window.
    let words = Words {
        all: &said.words,
        part: &said.part,
    };
    let one_app = has("text font letters") && has("bigger smaller larger") && words.placed((0, said.words.len()), "in of inside", "terminal editor browser app").is_some();
    skips || lights || one_app
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_say(why: &str, requests: &[&str]) {
        for request in requests {
            assert_eq!(elsewhere(request).as_deref(), Some(why), "{request}");
        }
    }

    fn none_say(requests: &[&str]) {
        for request in requests {
            assert_eq!(elsewhere(request), None, "{request}");
        }
    }

    #[test]
    fn other_people_and_their_sound_are_not_this_computer() {
        all_say(
            PEOPLE,
            &[
                "mute everyone in the meeting",
                "can you mute the other participants",
                "unmute the whole class",
                "turn the presenter up",
                "make the teacher louder",
                "turn Marta's volume down a bit",
                "turn off everyone's camera",
                "make the mic of the guest quieter",
                "mute everybody on this call, they are so loud",
                "silence the guy who keeps coughing",
                "make the other person louder",
                "turn his mic off",
            ],
        );
        none_say(&[
            "mute everyone",
            "mute the sound, everyone in the meeting can hear it",
            "mute me in the meeting",
            "turn the volume down, the presenter is loud",
            "turn the laptop's volume down",
            "turn spotify's volume down",
            "mute the speaker",
            "turn off notifications during the meeting",
            "how do i mute everyone in the meeting",
            "remind me to mute everyone in the meeting",
        ]);
    }

    #[test]
    fn a_part_of_a_document_is_inside_an_app() {
        all_say(
            INSIDE,
            &[
                "make the font on slide 4 bigger",
                "change the font in this document to garamond",
                "make the title on the first slide red",
                "set the background of the third slide to white",
                "put a border around the table",
                "make the heading smaller",
                "delete the second paragraph",
                "turn the page background yellow",
                "blur the background in the meeting",
                "change the background of my video call",
                "double the line spacing in my essay",
                "make this photo brighter",
                "change my profile picture",
            ],
        );
        none_say(&[
            "make the text bigger",
            "make the text in the terminal bigger",
            "make the text bigger, i cant read this page",
            "put the slides on the other screen",
            "move this document to workspace 3",
            "make the window with the slides bigger",
            "make the title bar red",
            "open the document",
            "change the background",
            "put a border around the window",
            "set this photo as my background",
            "make the picture bigger",
            "blur the background of the windows",
            "hide the status bar",
        ]);
    }

    #[test]
    fn another_machine_has_its_own_sound_and_light() {
        for (request, what) in [
            ("turn up the volume on the projector with its remote", "the projector"),
            ("use the remote to switch the projector on", "a remote"),
            ("lower the brightness on the tv", "the tv"),
            ("turn down the radio in the living room", "what is in the living room"),
            ("dim the lights in the room", "what is in the room"),
            ("set the lights to 30 percent", "the lights"),
            ("put my phone on silent", "the phone"),
            ("turn off my wifes laptop", "another computer"),
            ("turn off the other computer", "another computer"),
            ("shut down the server", "another computer"),
            ("switch off the coffee machine", "that machine"),
            ("turn off bluetooth on my phone", "the phone"),
        ] {
            all_say(&format!("Makase only works on this desktop. It cannot control {what}."), &[request]);
        }
        none_say(&[
            "turn the volume down, the tv is on",
            "switch the sound to the tv",
            "put this window on the tv",
            "put spotify on the other desktop",
            "turn up the volume of the headphones",
            "turn off the keyboard lights",
            "dim the lights",
            "turn off my laptop",
            "lock this computer",
            "turn the screen brightness down",
        ]);
        all_say(
            "Makase only works on this desktop. It cannot do that for a person.",
            &["put the baby to sleep", "send him to bed"],
        );
        none_say(&[
            "put the computer to sleep",
            "wake me up in 20 minutes",
            "shut down this machine",
            "turn off bluetooth, my phone connects to it",
        ]);
        assert!(may_be_elsewhere("make the text in the terminal bigger"));
        assert!(!may_be_elsewhere("make the text bigger"));
        assert!(may_be_elsewhere("dim the lights"));
        assert!(!may_be_elsewhere("turn off the keyboard lights"));
    }

    #[test]
    fn what_was_closed_does_not_come_back() {
        all_say(
            CLOSED,
            &[
                "get the window back that i just closed",
                "restore the window i closed a minute ago",
                "undo closing that window",
            ],
        );
        all_say(CLOSED_TAB, &["reopen the tab i just closed"]);
        all_say(DELETED, &["recover the photo i deleted yesterday"]);
        none_say(&[
            "bring back the minimized window",
            "reopen firefox, i closed it by accident",
            "reopen spotify that i just closed",
            "restore the window",
            "turn on closed captions",
            "close the window",
        ]);
    }

    #[test]
    fn nothing_else_happens_when_a_timer_ends() {
        all_say(
            RINGS,
            &[
                "set a 20 minute timer and email Jonas when it goes off",
                "20 minute timer then shut down the pc",
                "set a timer for 30 minutes then put the laptop to sleep",
                "timer for 10 minutes, turn the music off when it rings",
            ],
        );
        none_say(&[
            "set a timer for 15 minutes and mute the sound",
            "set a 10 minute timer then open spotify",
            "set a timer for the oven for 10 minutes",
            "remind me when the timer is done",
            "tell me when the timer is done",
            "shut down in 20 minutes",
        ]);
    }

    #[test]
    fn a_list_with_an_order_for_the_desktop_is_read_on() {
        none_say(&["lock the screen and mute everyone in the meeting", "make the heading bigger and dim the screen"]);
        for request in ["set a timer for 25 minutes and mute everyone in the call", "make the heading bigger and dim the screen"] {
            assert!(partly_elsewhere(request).is_some_and(|why| why.ends_with("Ask for the rest alone.")), "{request}");
        }
        assert_eq!(partly_elsewhere("mute Jonas, his mic is so loud").as_deref(), Some(PEOPLE));
        for request in [
            "remind me in 20 minutes to check the oven and turn off the lights in the kitchen",
            "set a timer for 5 minutes and mute the sound",
            "mute the sound, everyone in the meeting can hear it",
        ] {
            assert_eq!(partly_elsewhere(request), None, "{request}");
        }
    }

    #[test]
    fn the_cards_say_so_and_take_no_laptop_for_an_order() {
        let kit = crate::cards::tests::Kit::new();
        let read = |text: &str| crate::read_cards(text, &kit.here());
        let card = |text: &str| match read(text) {
            crate::cards::Read::One(reading) => (reading.card.map_or("a list", |card| card.id), reading.evidence),
            other => panic!("{text}: {other:?}"),
        };
        use crate::cards::Evidence::Whole;
        // Taken apart behind "on" these shut the laptop down.
        assert_eq!(card("turn the volume on the laptop down"), ("sound.down", Whole));
        assert_eq!(card("turn the bluetooth on my laptop off"), ("bt.off", Whole));
        assert_eq!(read("skip the ad"), crate::cards::Read::Out(crate::cover::INSIDE.into()));
        assert_eq!(read("get the window back that i just closed"), crate::cards::Read::Out(CLOSED.into()));
    }

    #[test]
    fn no_labeled_request_with_a_plan_is_about_something_else() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let read = |path: &std::path::Path| std::fs::read_to_string(path).unwrap();
        let mut seen = 0;
        let mut is_here = |request: &str| {
            seen += 1;
            assert_eq!(elsewhere(request).or_else(|| partly_elsewhere(request)), None, "{request}");
        };
        for file in std::fs::read_dir(root.join("train")).unwrap().flatten().map(|file| file.path()) {
            if file.extension().is_some_and(|end| end == "jsonl") {
                for line in read(&file).lines() {
                    let row: serde_json::Value = serde_json::from_str(line).unwrap();
                    row["request"].as_str().into_iter().for_each(&mut is_here);
                }
            }
        }
        for line in read(&root.join("tests/everyday/dev.tsv")).lines().filter(|line| !line.starts_with('#')) {
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.get(2).is_some_and(|wanted| *wanted != "none") {
                is_here(fields[1]);
            }
        }
        assert!(seen > 2000, "{seen}");
    }
}

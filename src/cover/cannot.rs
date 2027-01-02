//! What a request asks for that no card and no command has.
//!
//! The model writes the nearest thing it knows. "Shut down when the download is
//! done" came out as shutting down now, and "turn on the tv" as Bluetooth. Here
//! the words of a request are searched for the signs of such a wish: something
//! to wait for, something to do again and again, something to leave out, one app
//! alone, a thing at home, or work inside another program. Each has one sentence
//! that says what Makase cannot do.
//!
//! Only a plan that is in doubt is held against this. The cards come first, and
//! a plan that every word asked for stays.

use super::*;

pub(super) const WAITS: &str = "Makase acts right away. It cannot wait for something to happen first.";
const REPEATS: &str = "Makase does a thing once, right away. It cannot repeat it or keep to a schedule.";
pub(super) const SET: &str = "Makase did not read how to change the reminder. Type for example: add 5 minutes to the timer, move the reminder to 6pm, or cancel the timer";
const LATER: &str = "Makase can remind you later, but it cannot do this at a later time.";
const SPARES: &str = "Makase cannot make an exception. It can only do that for everything.";
pub const ONE_SOUND: &str = "Makase changes the sound of the whole computer. It cannot do that for one app or one person.";
const ONE_SENDER: &str = "Makase can turn all notifications off, but not those of one app or one person.";
const ONE_APP: &str = "Makase changes this for the whole desktop. It cannot do that for one app alone.";
const ONE_SCREEN: &str = "Makase changes this for every screen. It cannot do that for one screen alone.";
const ONE_WORKSPACE: &str = "Makase changes this for every workspace. It cannot do that for one workspace alone.";
const EDITS: &str = "Makase cannot edit a picture, a video or a document.";
const RUNS: &str = "Makase does not run commands or touch files.";
/// The sentences about a part of the request, such as a condition or one app. The
/// others are about all of it.
const OF_A_PART: &[&str] = &[
    WAITS,
    REPEATS,
    LATER,
    SPARES,
    ONE_SOUND,
    ONE_SENDER,
    ONE_APP,
    ONE_SCREEN,
    ONE_WORKSPACE,
    ONE_SIDE,
    OTHER_WINDOW,
];

/// Whether a card with this id may have read past what the sentence is about. These
/// cards take in a picture, a send or a move that is for the screen, the sound or a
/// timer: "rotate the picture", "send the sound to the tv", "move the timer".
pub fn is_read_past(why: &str, card: &str) -> bool {
    const TAKEN_IN: &[&str] = &["screen.", "cursor.", "timer.", "text.", "sound.output"];
    OF_A_PART.contains(&why) || !TAKEN_IN.iter().any(|of| card.starts_with(of))
}

/// True for the sentence about an exception.
pub fn is_exception(why: &str) -> bool {
    why == SPARES
}

const LOCKS: &str = "Makase can lock the screen and nothing else.";
const ARRANGES: &str = "Makase cannot change where a screen is beside another one.";
const WORKSPACES: &str = "Makase cannot rename, swap or remove a workspace.";
const KEYBOARD: &str = "Makase cannot turn a keyboard off.";
const ONE_SIDE: &str = "Makase changes the sound of both sides. It cannot do that for one side alone.";
const SENDS: &str = "Makase cannot send, post or share anything, and it cannot call anybody.";
const SIGNS_IN: &str = "Makase cannot sign in or out of a site or an app.";
const ACCOUNTS: &str = "Makase cannot change an account or pay for it.";
const BUYS: &str = "Makase cannot buy, order or book anything.";
const DOWNLOADS: &str = "Makase cannot download anything.";
const BLOCKS: &str = "Makase cannot block a site, an app or a person.";
const PASSWORDS: &str = "Makase cannot see, keep or delete saved passwords.";
const OTHER_WINDOW: &str = "Makase does that for the window in use or for an app by its name. Go to the other window first, for example: go to the window on the left";
const WHICH_APP: &str = "Makase cannot tell which window that is. Say the name of the app, or go to it and type: close this window";
const OTHER_SCREEN: &str = "Makase can turn off every screen, or the one of the laptop. It cannot turn off one other screen.";
pub const PLAYS: &str = "Makase can pause the music and go on with it, but it cannot pick what plays.";
pub const INSIDE: &str = "Makase cannot work inside another app or on a page. It changes the desktop around it.";
const CALENDAR: &str = "Makase cannot read or change a calendar.";
const RECORDS: &str = "Makase records the screen. It cannot record sound alone.";
const RESTARTS: &str = "Makase cannot restart one app. It can close it, and then open it again.";
pub(super) const DOCK_LOOK: &str = "Makase can move the dock and hide it. It cannot change how the dock looks.";
pub(super) const REGION: &str = "Makase cannot change the region, such as how dates and numbers are written.";
pub(super) const FILES: &str = "Makase opens files and folders, but it cannot change, move, delete or print them.";
const PRINTS: &str = "Makase cannot print or scan.";
const DRIVES: &str = "Makase cannot eject, format or wipe a drive.";
const AUTOSTART: &str = "Makase cannot take a program out of autostart. Its line is in ~/.config/hypr/autostart.lua.";
const SOUNDS: &str = "Makase cannot change which sounds the computer makes.";
const ICONS: &str = "Makase cannot put anything on the desktop itself. It can pin an app to the dock.";
const LID: &str = "Makase cannot change what happens when the lid closes.";
pub const SOME_WINDOWS: &str =
    "Makase cannot tell which windows those are. It can close this window, an app by its name or every window. For every window, type: close all windows";
pub const NO_SEARCH: &str = "Makase cannot search for files. The file manager can. To open it, type: open my files";
const CLEANS: &str = "Makase cannot clean up the disk or delete files.";
const REOPENS: &str = "Makase cannot bring back what was closed. It can open the app again by its name.";
const NOTES: &str = "Makase cannot write a note. It can open an editor, or remind you, for example: remind me in 20 minutes to call the shop";

/// Words in front of an order.
const POLITE: &str =
    "please pls plz can could would will you kindly just now then and also so but ok okay hey hi hello yo makase i id want to need lets let us be good thanks maybe yes";

/// Times that come again, and the ones a request can name for later.
const SPANS: &str = "second sec minute min hour hr day night morning evening afternoon noon week weekday weekend month monday tuesday wednesday thursday friday saturday sunday";

/// What is at home or on a desk and is no part of a desktop.
const DEVICES: &str =
    "tv telly television fan heating heater heat radiator thermostat lamp oven kettle microwave fridge dishwasher doorbell door blinds curtains ac aircon phone tablet ipad \
     iphone watch printer scanner controller gamepad joystick console xbox playstation ps5 camera webcam router modem car alexa vacuum hoover projector beamer coffee washing gate";

/// Rooms have lights of their own.
const ROOMS: &str = "kitchen bedroom bathroom garage garden hallway basement attic office living porch balcony";

/// Things in other programs, games and the machine that nothing here changes.
const ABSENT: &str =
    "vsync dlss fsr ray raytracing fps framerate fov hyperthreading overclock overclocking undervolt undervolting bios uefi rgb led polling bass treble equalizer equaliser eq subtitle \
     caption hotspot tethering telemetry registry antivirus firewall widget adblock ping latency playlist spelling crosshair autocorrect spellcheck flashlight torch ringtone numpad stopwatch";

/// Names for what can be mute, and the words around them.
const HEARD: &str = "sound audio volume speaker loudspeaker music song track tune mic microphone me myself it this that them everything all computer laptop pc machine system desktop notification notif \
     ping alert popup headphone headset earbud output input noise beep video movie film podcast thing stuff whole lot now again here entire so my mine media player one * everyone dnd quiet";

/// One of several people, or where they talk.
const SOMEBODY: &str = "else guy man woman girl boy kid bloke dude lad person people player participant caller colleague chat group";

/// What starts a reason or a place behind a name.
const ENDS_A_NAME: &str = "in on at for from while when because since so until and or but i im its";

/// What looks the same on every screen and every workspace, and in every app.
const LOOKS: &str = "gap border corner rounding animation blur shadow transparency opacity transparent opaque wallpaper background theme colour color nightlight light";

/// Words that start an order.
pub(super) const ORDERS: &str = "turn switch make set mute unmute lower raise pause play stop start open close show hide lock put dim shut restart move change go launch bring take tell remind notify ping power suspend beep warn";

/// Words that ask for a reminder.
const REMINDS: &str = "remind reminder timer alarm wake nudge countdown poke beep shout yell buzz";

/// How a part starts that says how something is or why.
const TOLD: &str = "the my this that it its there theres he she they we im ive i id youre people nobody somebody someone because since cause cuz as otherwise before";

pub(super) fn is_one(word: &str, list: &str) -> bool {
    crate::request::in_list(list, word) || word.strip_suffix('s').is_some_and(|one| crate::request::in_list(list, one))
}

/// A number as people write it in front of a time.
fn is_count(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_digit())
        || is_one(
            word,
            "a an one two three four five six seven eight nine ten fifteen twenty thirty forty fifty sixty few couple half other single",
        )
}

/// "10pm", "22:00" or a bare hour.
fn is_clock(word: &str, next: &str) -> bool {
    let bare = word.trim_end_matches(['a', 'p', 'm']);
    let is_hour = !bare.is_empty() && bare.len() <= 5 && bare.bytes().all(|b| b.is_ascii_digit() || b == b':' || b == b'.');
    is_one(word, "noon midnight") || is_hour && (bare.len() < word.len() || bare.contains(':') || is_one(next, "am pm oclock tonight tomorrow in"))
}

/// The words of a request, one list for each of its parts.
pub(super) struct Words<'a> {
    pub(super) all: &'a [String],
    pub(super) part: &'a [usize],
}

impl Words<'_> {
    pub(super) fn at(&self, at: usize) -> &str {
        self.all.get(at).map_or("", String::as_str)
    }

    pub(super) fn before(&self, at: usize) -> &str {
        at.checked_sub(1).map_or("", |at| self.at(at))
    }

    fn has(&self, list: &str) -> bool {
        self.all.iter().any(|word| is_one(word, list))
    }

    /// Where each part starts, behind its polite words, and where it ends.
    pub(super) fn starts(&self) -> Vec<(usize, usize)> {
        let mut all = Vec::new();
        let mut at = 0;
        while at < self.all.len() {
            let end = (at..self.all.len()).find(|other| self.part[*other] != self.part[at]).unwrap_or(self.all.len());
            let is_polite = |at: usize| is_one(self.at(at), POLITE) || self.at(at) == "like" && is_one(self.before(at), "i id would");
            // "So I can send it to Tom" says what it is for.
            let is_why = at > 0 && (self.at(at) == "because" || self.at(at) == "so" && is_one(self.at(at + 1), "i we he she they that nobody my the it its you"));
            let start = (at..end).find(|at| !is_polite(*at) && !is_why);
            all.extend(start.map(|start| (start, end)));
            at = end;
        }
        all
    }

    /// Whether the part that starts there says how something is or why.
    pub(super) fn is_told(&self, start: usize) -> bool {
        is_one(self.at(start), TOLD) || self.before(start) == "so"
    }

    /// Whether what goes with the word there is an order. "The screen goes dark
    /// when I watch a film" tells what is wrong, and nothing is to wait.
    fn is_ordered(&self, at: usize) -> bool {
        const TELLS: &str = "nothing something everything the my this that it its these those there a an he she they we im ive when if once whenever because since whats why how what is are does do did have";
        // "The wifi keeps dropping every hour, restart it."
        const AILS: &str = "keeps is isnt wont stops drops cuts goes disconnects turns gets";
        let starts = self.starts();
        let Some(mine) = starts.iter().position(|(start, end)| (*start..*end).contains(&at)) else {
            return false;
        };
        if starts[mine].0 != at && !(self.at(at) == "soon" && starts[mine].0 + 1 == at) {
            let first = starts[mine].0;
            return !is_one(self.at(first), TELLS) && !AILS.split(' ').any(|word| word == self.at(first + 1));
        }
        // "Restart it, but not before my upload is done."
        if mine > 0 && !is_one(self.at(starts[mine - 1].0), TELLS) {
            return true;
        }
        let next = starts.get(mine + 1).is_some_and(|(start, _)| !is_one(self.at(*start), TELLS) && self.before(*start) != "i");
        next || self.order_behind(at)
    }

    /// "When I plug in my headphones turn the volume to 30", with no comma.
    fn order_behind(&self, at: usize) -> bool {
        // "If nobody uses it turn the screen off". In "make it start" the "it" does.
        let is_done = |at: usize| {
            self.before(at) == "it" && is_one(self.at(at), "turn switch shut lock mute put") && !is_one(self.at(at.saturating_sub(2)), "make let have see want if when once")
        };
        (at + 2..self.all.len()).any(|at| is_one(self.at(at), ORDERS) && (is_done(at) || !is_one(self.before(at), "i to you we they it and or dont not never")))
    }

    /// Whether the part that starts there tells something and orders nothing.
    fn is_remark(&self, start: usize) -> bool {
        const TELLS: &str = "i im ive its it he she they we you your my the this that there because since thanks thank";
        let mine: Vec<usize> = (0..self.all.len()).filter(|at| self.part[*at] == self.part[start]).collect();
        is_one(self.at(mine[0]), TELLS)
            && !mine
                .iter()
                .any(|at| is_one(self.at(*at), ORDERS) && !is_one(self.before(*at), "i you we they he she it to") || is_one(self.at(*at), "want instead"))
    }

    /// Whether the request stops something or wants it to stay away. "Stop the
    /// screen from locking every 5 minutes" is no schedule.
    fn stops(&self) -> bool {
        self.starts().iter().any(|(start, _)| is_one(self.at(*start), "stop dont never prevent avoid keep"))
    }

    /// A condition or an event to wait for.
    fn waits(&self) -> bool {
        let found = (0..self.all.len()).find(|at| self.waits_at(*at) && !self.starts_up(*at));
        // "Then" is the first word of the order itself.
        let goes_on = |at: usize| self.at(at) == "then" && (at + 1..self.all.len()).any(|at| is_one(self.at(at), ORDERS));
        found.is_some_and(|at| goes_on(at) || self.is_ordered(at))
    }

    /// "When I log in" and "when the computer starts". What runs then can be set.
    fn starts_up(&self, at: usize) -> bool {
        let rest = || (at..self.all.len()).filter(|other| self.part[*other] == self.part[at]);
        let says = |list: &str| rest().any(|at| is_one(self.at(at), list));
        let computer = rest().find(|at| is_one(self.at(*at), "computer laptop pc machine system"));
        let starts = |computer: usize| {
            let turned_on = || (computer.saturating_sub(4)..computer).any(|at| is_one(self.at(at), "turn switch power")) && says("on");
            is_one(self.at(computer + 1), "start boot") || (computer.saturating_sub(2)..computer).any(|at| is_one(self.at(at), "start boot")) || turned_on()
        };
        says("login startup boot") || says("log") && says("in") || computer.is_some_and(starts)
    }

    pub(super) fn waits_at(&self, at: usize) -> bool {
        // What somebody does at a moment, and not for a while: "when I open Steam".
        const EVENTS: &str =
            "plug unplug open dock undock walk leave close connect disconnect start get come finish press hold switch launch stop click arrive land step hit tap go \
             quit exit join pick fall put";
        const STATES: &str = "battery plugged charging away home work back gone done monitor docked";
        const SUBJECTS: &str = "the my this that it its a an he she they we someone somebody anyone anybody everyone nobody people no there all any your our i";
        let (word, next, after) = (self.at(at), self.at(at + 1), self.at(at + 2));
        let before = self.before(at);
        let is_mine = || match next {
            // "When I have fallen asleep". "When I have a call" says for how long.
            "i" | "we" if after == "have" => self.at(at + 3).ends_with("en") || self.at(at + 3).ends_with("ed") || is_one(self.at(at + 3), "gone left"),
            "ive" if !(word == "if" && is_one(before, "see check know tell me")) => after.ends_with("ed") || after.ends_with("en") || is_one(after, "gone left done"),
            "i" | "we" if after != "am" => is_one(after, EVENTS),
            "i" | "im" => (at + 2..at + 7).any(|at| is_one(self.at(at), STATES)),
            _ => false,
        };
        // "When it's this bright" tells why.
        let is_why = || {
            ["its", "it", "theres"].contains(&next)
            // "If it gets too loud" waits for it.
            && !is_one(after, "gets goes becomes starts stops turns")
            && (at + 2..at + 4).any(|at| is_one(self.at(at), "this so too like"))
        };
        let is_mild = is_one(
            next,
            "you possible needed necessary not im i we ive so youre ready convenient thats and or please ever even in at",
        ) || next.is_empty()
            || next.ends_with("ing") && self.at(at + 2) != "is";
        // "Use Fira Code if it is installed" and "only until 80 percent".
        let is_there =
            || word == "if" && (at + 1..at + 6).any(|other| self.part.get(other) == self.part.get(at) && is_one(self.at(other), "installed there available exists have"));
        let is_limit = || next == "until" && after.starts_with(|c: char| c.is_ascii_digit()) && !is_clock(after, self.at(at + 3));
        // "The animation when a window opens" says which one.
        let is_which = || {
            let clause = |list: &str| (at + 1..self.all.len()).any(|at| is_one(self.at(at), list));
            word == "when"
                && self.all[..at].iter().any(|word| is_one(word, "animation effect transition fade slide motion"))
                && clause("window workspace menu app")
                && !clause("battery game")
        };
        // "When does my meeting start" asks for a time.
        let asks_when = || {
            word == "when"
                && self.starts().iter().any(|(start, _)| *start == at)
                && (is_one(next, "do does did") || is_one(next, "will should is are was were") && !self.order_behind(at))
        };
        // "Remind me when it's 5" says at what time.
        let hour = if next == "it" && after == "is" { self.at(at + 3) } else { after };
        let rings = self.has("remind tell warn ping wake alert nudge notify alarm");
        let is_hour = rings && ["its", "it"].contains(&next) && hour.starts_with(|c: char| c.is_ascii_digit());
        if is_hour || is_there() || is_limit() || is_which() || asks_when() {
            return false;
        }
        match word {
            "when" | "once" if is_mine() => true,
            "when" if next == "on" => after == "battery",
            "when" => !is_mild && !is_why() && !(is_one(before, "since know until till") && !self.has("let")),
            "once" => !is_mild && !is_one(next, "again more") && (is_one(next, SUBJECTS) || self.all.len() > at + 2 && !is_one(before, "at just only all for")),
            "whenever" => !is_one(next, "you possible convenient") && !next.is_empty(),
            "if" => {
                let asks = is_one(before, "see check know tell wonder wondering as even ask asking unsure what")
                    // "Ask in the chat if they can hear me".
                    || (0..at).any(|at| is_one(self.at(at), "ask asking wondering"))
                    // "Tell me if the doctor has written" asks for it now.
                    || before == "me" && (at + 1..self.all.len()).any(|other| self.part[other] == self.part[at] && is_one(self.at(other), "has have ok okay muted online connected working charging"));
                is_mine()
                    // "If I'm still in a call at 5". "If I'm not mistaken" is no condition.
                    || next == "im" && !asks && !is_one(self.at(at.saturating_sub(2)), "tell ask show") && !is_one(after, "right honest correct allowed not being")
                    || next == "it" && is_one(after, "gets goes becomes starts stops turns")
                    || !asks && (next == "i" || !is_mild && !is_why()) && !(next == "that" && is_one(after, "is works helps makes")) && !(next == "theres" && after == "a")
            }
            "while" => next == "on" && after == "battery",
            "unless" => true,
            "only" | "not" if is_one(next, "when while if during once after until till before b4") => true,
            "every" | "each" if next == "time" => true,
            "soon" => {
                let is_mild = after == "possible" || after == "you" && is_one(self.at(at + 3), "can could like please get have");
                before == "as" && next == "as" && !is_mild
            }
            // "The download is finished then shut down".
            "then" => is_one(before, "finished done over ready complete completed ended finishes ends") && self.at(at + 1) != "i" && !is_one(self.at(0), "i im ive we were"),
            "end" => before == "the" && next == "of" && self.at(at.saturating_sub(2)) == "at",
            // "Lock it the moment I leave". "At the moment I use Firefox" says how it is.
            "moment" | "minute" | "second" | "instant" => before == "the" && is_one(next, SUBJECTS) && !is_one(self.at(at.saturating_sub(2)), "at for in of by"),
            "after" => {
                let is_one_song = is_one(before, "one song track look right") || is_one(next, "this it") && is_one(after, "one and");
                let is_place = (at + 2..at + 5).any(|at| is_one(self.at(at), "paragraph page chapter heading sentence slide line word table"));
                !is_one_song && !is_place && !after.is_empty() && is_one(next, "the this my a it each every i we he she they someone somebody") && !is_clock(next, after)
            }
            _ => false,
        }
    }

    fn repeats(&self) -> bool {
        const AGAIN: &str = "daily hourly weekly nightly monthly weekdays weekends mondays tuesdays wednesdays thursdays fridays saturdays sundays";
        const SKY: &str = "sunset sunrise dawn dusk nightfall sundown night";
        let again = |at: usize| match self.at(at) {
            "every" | "each" => is_one(self.at(at + 1), SPANS) || is_count(self.at(at + 1)) && is_one(self.at(at + 2), SPANS),
            "at" | "after" | "before" | "from" => is_one(self.at(at + 1), SKY),
            "on" => is_one(self.at(at + 1), "weekdays weekends") || self.at(at + 1).ends_with("days") && is_one(self.at(at + 1), SPANS),
            "twice" | "times" => is_one(self.at(at + 1), "a an per") && is_one(self.at(at + 2), SPANS),
            word => crate::request::in_list(AGAIN, word),
        };
        let found = (0..self.all.len()).find(|at| again(*at));
        !self.stops() && found.is_some_and(|at| self.is_ordered(at))
    }

    /// A time of day or a length of time to wait, where nobody asks for a reminder.
    fn is_for_later(&self) -> bool {
        // "When am I there" asks for a sum.
        if (0..self.all.len()).any(|at| self.at(at) == "when" && is_one(self.at(at + 1), "am do does will")) {
            return false;
        }
        // "Do not disturb until the meeting is over at 3" starts now.
        let is_end = |at: usize| (0..at).any(|other| self.part[other] == self.part[at] && is_one(self.at(other), "until till"));
        let later = |at: usize| match self.at(at) {
            _ if is_end(at) => false,
            "from" if self.at(at + 1) == "now" => (at.saturating_sub(3)..at).any(|at| is_one(self.at(at), "minute min hour hr second sec")),
            "at" if is_one(self.at(at + 1), "half quarter") => is_one(self.at(at + 2), "past to"),
            "at" if self.before(at) == "tonight" => is_count(self.at(at + 1)),
            // "Shut down at 11". The volume at 11 is no time.
            "at" if self.at(at + 1).parse::<u8>().is_ok_and(|hour| hour <= 24) && (at + 2 == self.all.len() || self.part[at + 2] != self.part[at]) => {
                let from = (0..at).rev().take_while(|other| self.part[*other] == self.part[at]).last().unwrap_or(at);
                let says = |list: &str| self.all[from..at].iter().any(|word| is_one(word, list));
                let has_no_value =
                    !says("volume vol sound brightness gap text font size opacity scale scaling speed border light temperature charge charging battery limit percent screensaver");
                has_no_value && says("shut lock restart reboot sleep suspend off on mute unmute pause play open close start switch")
            }
            "at" | "after" | "by" | "from" => is_clock(self.at(at + 1), self.at(at + 2)),
            "in" => {
                // "Show the time in 12 hour format" is about the clock itself.
                let far = (at + 2..at + 5).find(|&at| is_one(self.at(at), "minute min hour hr second sec day") && !is_one(self.at(at + 1), "format clock style time notation"));
                // "Lock it, back in a sec" says when somebody comes back.
                (self.before(at) != "back" || self.has("if unless"))
                    && is_count(self.at(at + 1))
                    && far.is_some_and(|far| (at + 2..far).all(|at| is_count(self.at(at)) || is_one(self.at(at), "of and hour minute")))
            }
            _ => false,
        };
        // The part with the time has the order, too: "I have a call at 3pm, mute it".
        let is_order = |at: usize| {
            self.starts().iter().any(|(start, end)| {
                let told = is_one(self.at(*start), "the my this that it its there he she they we im ive") || self.all[..*start].last().is_some_and(|word| word == "i");
                // "Zoom call in 5 minutes, open Zoom" and "class starts at 9, open the browser".
                let told = told || self.is_appointment(*start, *end);
                // "On a call in two minutes, mute the speakers".
                let told = told || is_one(self.at(*start), "on in") && self.at(start + 1) == "a" && !(*start..*end).any(|at| is_one(self.at(at), ORDERS) && self.at(at) != "on");
                (*start..*end).contains(&at) && !told
            })
        };
        (0..self.all.len()).any(|at| later(at) && is_order(at))
    }

    /// Whether the part only says what is soon, and the order is in another part.
    fn is_appointment(&self, start: usize, end: usize) -> bool {
        const SOON: &str =
            "call meeting class lecture lesson exam test train bus flight plane interview movie film show game match stream appointment visitor guest dinner lunch shift break \
             standup presentation session webinar party seminar rehearsal date doctor dentist plumber delivery kid";
        let has_order = |start: usize| is_one(self.at(start), ORDERS) || is_one(self.at(start), "mute unmute find search look connect");
        // "After the meeting at 3, mute it" waits for it.
        let is_named = (start..end).any(|at| is_one(self.at(at), SOON)) && !is_one(self.at(start), "after before when once until till");
        is_named && !has_order(start) && self.starts().iter().any(|(other, _)| *other != start && has_order(*other))
    }

    /// Windows or apps that only somebody can tell apart: "close every window I
    /// haven't used since yesterday", "close the oldest one".
    fn picks_windows(&self) -> Option<&'static str> {
        const MANY: &str = "windows apps programs everything all ones";
        const AGES: &str = "oldest newest unused idle empty inactive duplicate unimportant unneeded";
        // "Close everything I have open" means every window.
        const WHOLE: &str = "open opened running here screen see workspace desktop it them enough done all";
        const TIMES: &str = "today yesterday earlier ago last since morning week first hour minute";
        let many = |at: usize| MANY.split(' ').any(|word| word == self.at(at));
        self.verbs("close quit exit kill minimize minimise hide shut end").find_map(|verb| {
            let end = (verb..self.all.len()).find(|at| self.part[*at] != self.part[verb]).unwrap_or(self.all.len());
            let at = (verb + 1..end).rev().find(|at| many(*at) || is_one(self.at(*at), "window app program one"))?;
            if (verb + 1..at).any(|at| is_one(self.at(at), AGES)) {
                return Some(SOME_WINDOWS);
            }
            let says = |list: &str| (at + 1..end).any(|at| is_one(self.at(at), list));
            let (who, does) = (self.at(at + 1), self.at(at + 2));
            let used = is_one(does, "havent dont didnt wont never used opened touched no") && !says("want");
            let clause = match who {
                "i" | "ive" | "we" | "weve" => used || who.ends_with("ve") && is_one(does, "not never used opened touched"),
                "im" => does == "not",
                "older" | "newer" => does == "than",
                "that" | "which" => true,
                "thats" | "not" => says("use used using needed need"),
                _ => false,
            };
            let is_many = many(at) || (verb + 1..at).any(|at| is_one(self.at(at), "every each all"));
            let whole = says(WHOLE) && !says(TIMES);
            // "Close the window that is frozen" and "close the window with the recipe".
            let is_told_apart = !is_many && is_one(who, "that thats which with where about") && at + 2 < end && is_one(self.at(at), "window app program");
            if whole {
                return None;
            }
            is_told_apart.then_some(WHICH_APP).or((is_many && clause).then_some(SOME_WINDOWS))
        })
    }

    /// "Free up some space" and "get rid of the junk on this computer".
    fn cleans_up(&self) -> bool {
        const PLACES: &str = "disk drive computer laptop pc ssd storage download downloads space";
        let end = self.all.len();
        let behind = |verb: usize, list: &str| (verb + 1..end).any(|at| is_one(self.at(at), list));
        // "Free up the left side" and "clean up this workspace" are about windows.
        let is_room = self.has("window workspace screen desktop dock bar gap side");
        let frees = self.verbs("free clean clear make").any(|verb| {
            let up = self.at(verb + 1) == "up" || is_one(self.at(verb), "free") || is_one(self.at(verb), "make clear") && self.has("space room");
            up && behind(verb, PLACES) && self.at(verb + 1) != "the" && !self.has("memory ram")
        });
        let junk = self.verbs("get delete remove clean clear").any(|verb| behind(verb, "junk clutter rubbish")) && !self.has("mail email inbox");
        !is_room && (frees || junk)
    }

    /// "Put back the window I just closed". "I closed the browser, get it back" says
    /// which app it was.
    fn reopens(&self) -> bool {
        let closed = (0..self.all.len()).find(|at| self.at(*at) == "closed" && (at.saturating_sub(3)..*at).any(|at| self.at(at) == "i"));
        let brings = self.has("back again reopen restore undo bring");
        closed.is_some() && brings && !(0..self.all.len()).any(|at| self.is_app(at) || is_one(self.at(at), "terminal browser music editor"))
    }

    /// "Everything that isn't Firefox" leaves one out as "except" does.
    fn spares_what_is_not(&self) -> bool {
        (1..self.all.len()).any(|at| {
            let not = is_one(self.at(at), "isnt arent") || self.at(at) == "not" && is_one(self.before(at), "is are thats");
            let all = (at.saturating_sub(4)..at).any(|at| is_one(self.at(at), "everything all every any"));
            not && all && (at + 1..at + 4).any(|at| self.is_app(at) || is_one(self.at(at), "this terminal browser music"))
        })
    }

    /// "Find files with contract in the name" and "search my computer for the tax
    /// return". "Find a pdf reader" and "find a pdf of the manual" are for the web.
    fn looks_for_files(&self) -> bool {
        const KINDS: &str = "file document doc pdf photo picture image video spreadsheet folder download paper";
        const PLACES: &str = "computer laptop pc machine disk drive ssd file folder document download home";
        if self.has("web internet online google youtube wikipedia amazon ebay reddit") {
            return false;
        }
        self.verbs("find search look locate").any(|verb| {
            let last = self.all.len();
            let in_place = is_one(self.at(verb), "search look") && {
                let object = (verb + 1..verb + 5).find(|at| !is_one(self.at(*at), "on in through the my this all whole entire hard everywhere"));
                object.is_some_and(|at| is_one(self.at(at), PLACES) && self.at(at + 1) == "for")
            };
            let start = (verb + 1..last).find(|at| !is_one(self.at(*at), "for me up every all any the my that those some old big"));
            let Some(start) = start else { return in_place };
            let any = (verb + 1..start).any(|at| is_one(self.at(at), "every all any the my that those"));
            let kind = (start..start + 3).find(|at| is_one(self.at(*at), KINDS));
            let named = |at: usize| {
                let (word, next) = (self.at(at), self.at(at + 1));
                let goes_on = next.is_empty() || is_one(next, "called named with containing bigger larger over older newer from i we where on in that about of");
                let many = word.ends_with('s') && is_one(word, "file document pdf doc");
                // "Find my files" opens the file manager.
                let is_all = word == "files" && next.is_empty();
                !is_all && goes_on && (many || any) && !(next == "of" && !any)
            };
            // "Find pictures of cats" is for the web, and "find all my pictures" is not.
            in_place || kind.is_some_and(named)
        })
    }

    /// "Tomorrow", "next week" and "on monday" beside an order. "I have a call
    /// tomorrow" is none.
    fn is_for_another_day(&self) -> bool {
        const DAYS: &str = "monday tuesday wednesday thursday friday saturday sunday";
        let day = |at: usize| {
            let (before, next) = (self.before(at), self.at(at + 1));
            match self.at(at) {
                "tomorrow" => !is_one(before, "until till for by before since about") && !is_one(next, "is will"),
                "next" => is_one(next, "week month weekend") || is_one(next, DAYS),
                "on" => is_one(next, DAYS),
                "later" => is_one(next, "today tonight") || next.is_empty() && !is_one(before, "remind for until till"),
                "in" => next == "the" && is_one(self.at(at + 2), "morning evening afternoon"),
                _ => false,
            }
        };
        let is_order = |at: usize| {
            let mine: Vec<usize> = (0..self.all.len()).filter(|other| self.part[*other] == self.part[at]).collect();
            let orders = |&at: &usize| is_one(self.at(at), ORDERS) && !is_one(self.before(at), "i you we they he she it");
            let wants_none = |&at: &usize| self.at(at) == "dont" && is_one(self.at(at + 1), "want need");
            let is_told = is_one(self.at(mine[0]), "the my this that its there he she they we im ive because since");
            !is_told && mine.iter().any(|at| orders(at) || wants_none(at))
        };
        (0..self.all.len()).any(|at| day(at) && is_order(at))
    }

    fn spares(&self) -> bool {
        (0..self.all.len()).any(|at| {
            let (before, next) = (self.before(at), self.at(at + 1));
            match self.at(at) {
                "except" | "excluding" | "besides" => !next.is_empty(),
                "apart" | "aside" => next == "from",
                "other" => next == "than",
                "but" if self.leaves_another_alone(at) => false,
                "but" => {
                    let not = next == "not"
                        && !is_one(
                            self.at(at + 2),
                            "off all too completely fully that so b4 before until till entirely quite silent mute muted gone dark black loud bright",
                        );
                    let all = (at.saturating_sub(4)..at).any(|at| is_one(self.at(at), "everything everyone everybody all anything every any"));
                    let names = !is_one(next, "i im its it dont please keep make turn not then also only if leave") && self.all.len() <= at + 4;
                    let lets = next == "let" && (at + 2..self.all.len()).any(|at| is_one(self.at(at), "through in ring call"));
                    let keeps = next == "keep" && (at + 3..at + 6).any(|at| is_one(self.at(at), "loud on up unmuted playing going open"));
                    // "Sound off but keep the alarm".
                    let rings = next == "keep" && (at + 2..at + 5).any(|at| is_one(self.at(at), "alarm timer call"));
                    not || keeps || rings || all && names || before == "anything" || lets
                }
                _ => false,
            }
        })
    }

    /// "Mute the sound but not the mic" and "close Spotify but not Firefox": the
    /// order names one thing, and what stays as it is is another.
    fn leaves_another_alone(&self, but: usize) -> bool {
        const MIC: &str = "mic microphone";
        const SOUND: &str = "sound speaker audio volume";
        let (front, behind) = (0..but, but + 1..self.all.len().min(but + 6));
        let named = |range: std::ops::Range<usize>, list: &str| range.into_iter().any(|at| is_one(self.at(at), list));
        let an_app = |range: std::ops::Range<usize>| range.into_iter().any(|at| crate::apps::is_known(self.at(at)));
        let stays = is_one(self.at(but + 1), "not keep leave");
        stays
            && !named(front.clone(), "everything everyone everybody all anything every any")
            && (named(front.clone(), SOUND) && named(behind.clone(), MIC)
                || named(front.clone(), MIC) && named(behind.clone(), SOUND)
                || named(front.clone(), "wifi") && named(behind.clone(), "bluetooth")
                || named(front.clone(), "bluetooth") && named(behind.clone(), "wifi")
                || named(front.clone(), "close quit exit kill open start launch minimize minimise hide") && an_app(front) && an_app(behind))
    }

    /// Whether a word is the name of an app, or stands for the one in front.
    fn is_app(&self, at: usize) -> bool {
        let word = self.at(at);
        crate::apps::is_known(word) || word.strip_suffix('s').is_some_and(crate::apps::is_known) || is_one(self.at(at), "game browser zoom teams slack vlc mpv cs chat")
    }

    /// The object of a verb: the words behind it, up to the next small word that
    /// starts something new.
    pub(super) fn object(&self, verb: usize) -> std::ops::Range<usize> {
        const ENDS: &str = "to on in at for from with while when because so as if until till since during and or but then of off into onto by after before im ive its i through";
        let skip = |at: usize| is_one(self.at(at), "on off up down the a an my our this that these those all every new old your some please pls");
        let start = (verb + 1..self.all.len()).find(|at| !skip(*at)).unwrap_or(self.all.len());
        let end = (start..self.all.len())
            .find(|at| is_one(self.at(*at), ENDS) || self.part[*at] != self.part[verb])
            .unwrap_or(self.all.len());
        start..end.max(start)
    }

    fn verbs<'b>(&'b self, list: &'b str) -> impl Iterator<Item = usize> + 'b {
        self.starts()
            .into_iter()
            // "Only mute Discord".
            .map(|(start, _)| start + usize::from(self.at(start) == "only"))
            .filter(move |at| self.before(*at) != "i" && crate::request::in_list(list, self.at(*at)))
    }

    /// One app or one person, for what goes for the whole computer.
    fn is_for_one(&self) -> Option<&'static str> {
        let whole = |word: &str| is_one(word, HEARD) || request::is_slip(word, &["sound", "audio", "volume", "speakers", "music", "microphone", "notifications", "everything"]);
        let mutes = self.verbs("mute unmute silence").any(|at| {
            let object = self.object(at);
            let named = object.clone().any(|at| whole(self.at(at)));
            // "Mute everyone else" and "mute that one guy" have a word for all as well.
            let somebody = (at + 1..self.all.len())
                .take_while(|other| self.part[*other] == self.part[at] && !is_one(self.at(*other), ENDS_A_NAME))
                // "Mute this please someone's calling" tells why.
                .any(|at| is_one(self.at(at), SOMEBODY) && !is_one(self.at(at + 1), "is calling ringing at asleep sleeping"));
            !object.is_empty() && !named || somebody || object.into_iter().any(|at| self.is_app(at) || is_one(self.at(at), "tab"))
        });
        // "Open Zoom, sound on the headphones" has them in two parts.
        let near = |at: usize, list: &str| (at.saturating_sub(1)..at + 2).any(|other| self.part.get(other) == self.part.get(at) && is_one(self.at(other), list));
        let (apps, notes): (Vec<usize>, _) = ((0..self.all.len()).filter(|at| self.is_app(*at)).collect(), "notification notif popup alert");
        let of_app = |list: &str| {
            apps.iter().any(|at| {
                let back = at.saturating_sub(3);
                near(*at, list) || (back..*at).any(|from| is_one(self.at(from), list) && (from + 1..*at).any(|at| is_one(self.at(at), "of for from in on")))
            })
        };
        if of_app(notes) && self.has("mute silence stop hide disable block off turn no never dont") {
            return Some(ONE_SENDER);
        }
        // "Turn the volume down for the other players" and "turn down the man in the call".
        let for_somebody = || {
            self.has("volume sound quieter louder softer quiet loud down up")
                && (1..self.all.len()).any(|at| {
                    let from = (at.saturating_sub(4)..at).rev().take_while(|other| self.part[*other] == self.part[at]).last().unwrap_or(at);
                    is_one(self.at(at), SOMEBODY) && (from..at).any(|at| self.at(at) == "for" || self.at(at) == "turn" && self.has("down up"))
                })
        };
        let turns = || {
            self.verbs("turn make lower raise crank set").any(|verb| {
                let goes = self.has("down up quieter louder softer quiet loud") || is_one(self.at(verb), "lower raise");
                goes && self.object(verb).next().is_some_and(|at| self.is_app(at))
            })
        };
        let apart = || {
            let volume = self.has("volume vol sound audio louder quieter");
            let in_part = |at: usize| (0..self.all.len()).any(|other| self.part[other] == self.part[at] && is_one(self.at(other), "volume vol"));
            volume && apps.iter().any(|at| is_one(self.before(*at), "the for of in") && in_part(*at))
        };
        // "Edge is too loud, turn just that down."
        let only_that = (1..self.all.len()).any(|at| is_one(self.at(at), "that this") && is_one(self.before(at), "only just"));
        let only = !apps.is_empty() && only_that && self.has("loud quiet volume");
        // "Give Discord its own volume".
        let its_own = !apps.is_empty() && self.has("own") && self.has("volume");
        if mutes || its_own || only || for_somebody() || of_app("volume vol sound audio") || turns() || apart() {
            return Some(ONE_SOUND);
        }
        // "Mouse faster only in cs" and "change the font just in vs code".
        let alone = (0..self.all.len()).any(|at| {
            is_one(self.at(at), "only just") && is_one(self.at(at + 1), "in for inside") && !self.at(at + 2).is_empty() && !is_one(self.at(at + 2), "a now this case me")
        });
        // "Transparent windows, but only the terminal".
        let only_app = || (0..self.all.len()).any(|at| is_one(self.at(at), "only just") && (at + 1..at + 3).any(|at| self.is_app(at) || is_one(self.at(at), "terminal browser")));
        // "Make the letters in this window only bigger".
        let here_only = || self.has("only just") && (1..self.all.len()).any(|at| self.at(at) == "window" && self.before(at) == "this") && self.has("text font letters writing");
        (alone || self.has(LOOKS) && only_app() || here_only()).then_some(ONE_APP)
    }

    /// The gaps of one screen or the wallpaper of one workspace.
    fn is_for_one_place(&self) -> Option<&'static str> {
        const SCREENS: &str = "screen monitor display tv";
        const SIDES: &str = "left right other second external first third main primary secondary";
        // One big monitor may be the only screen there is.
        const SIZES: &str = "big small";
        let only = self.has("only just");
        // "Turn the brightness of the second monitor down".
        let is_other = |at: usize| is_one(self.at(at), SCREENS) && is_one(self.before(at), "other second external third secondary left right");
        if self.has("brightness brighter darker dim dimmer") && (1..self.all.len()).any(is_other) {
            return Some(ONE_SCREEN);
        }
        let looks = self.has(LOOKS) || only && self.has("text font letters bar dock");
        if !looks {
            return None;
        }
        // "Can the big monitor have square corners".
        let has_own = |at: usize| {
            is_one(self.at(at), SCREENS) && (is_one(self.before(at), SIDES) || is_one(self.before(at), SIZES)) && is_one(self.at(at + 1), "have has get gets needs need")
        };
        if (1..self.all.len()).any(has_own) {
            return Some(ONE_SCREEN);
        }
        for at in (0..self.all.len()).filter(|at| is_one(self.at(*at), "on in for")) {
            let end = (at + 1..self.all.len()).find(|other| {
                !is_one(self.at(*other), "the my this that a one only just each every laptop internal") && !is_one(self.at(*other), SIDES) && !is_one(self.at(*other), SIZES)
            });
            let (Some(end), says) = (end, |list: &str| (at + 1..end.unwrap_or(at)).any(|at| is_one(self.at(at), list))) else {
                continue;
            };
            let each = self.has("different other another own") && says("each every");
            if is_one(self.at(end), SCREENS) && !is_one(self.at(end + 1), "off") && (only || says(SIDES) || says("one") || each || self.at(end) == "tv") {
                return Some(ONE_SCREEN);
            }
            let numbered = self.at(end + 1).starts_with(|c: char| c.is_ascii_digit());
            if self.at(end) == "workspace" && (numbered || says("this one only just") || each) {
                return Some(ONE_WORKSPACE);
            }
        }
        None
    }

    /// A thing of this computer that stays as it is, whatever somebody says.
    fn is_fixed(&self) -> Option<&'static str> {
        const SCREENS: &str = "screen monitor display";
        let object = |list: &str| self.verbs(list).next().map(|verb| self.object(verb).map(|at| self.at(at)).collect::<Vec<_>>());
        let ends = |list: &str, things: &str| object(list).is_some_and(|object| object.last().is_some_and(|last| is_one(last, things)));
        let names = |list: &str, things: &str| object(list).is_some_and(|object| object.iter().any(|word| is_one(word, things)));
        let near = |ways: &str, things: &str| (1..self.all.len()).any(|at| is_one(self.at(at), things) && is_one(self.before(at), ways));
        if ends("lock", "keyboard dock bar volume brightness file folder app bathroom theme wallpaper") {
            return Some(LOCKS);
        }
        if names("swap put move place arrange", SCREENS)
            && (self.has("left right above below beside order") || ends("swap", SCREENS))
            && !self.has("bar dock window brightness sleep")
        {
            return Some(ARRANGES);
        }
        if names("swap rename name delete remove merge", "workspace") {
            return Some(WORKSPACES);
        }
        if ends("disable", "keyboard") || ends("turn switch", "keyboard") && self.has("off") && !self.has("light backlight lights glow") {
            return Some(KEYBOARD);
        }
        // "The left speaker crackles" says what is wrong.
        let wants_it = self.has("only just no off on in from") || self.verbs(ORDERS).next().is_some();
        (wants_it && near("left right", "ear earbud speaker channel")).then_some(ONE_SIDE)
    }

    /// Work on what a picture or a document shows, and not on its window.
    /// "Put on some lofi" names a kind of music, and no program to install.
    fn puts_music_on(&self) -> bool {
        const KINDS: &str = "jazz lofi lo-fi techno house metal rock punk pop disco funk soul blues reggae rap hiphop hip-hop trap dubstep ambient classical folk country \
             indie grunge salsa opera edm trance dnb synthwave chillout kpop k-pop bossa";
        let kind = |verb: usize| self.at(verb + 1) == "on" && (verb + 2..self.all.len()).any(|at| is_one(self.at(at), KINDS));
        self.verbs("put throw stick chuck").next().is_some_and(kind) && !self.has("youtube yt spotify theme wallpaper background font")
    }

    fn edits(&self) -> bool {
        const VERBS: &str = "make turn change set put add remove crop blur adjust increase decrease raise lower sharpen brighten darken edit fix rotate flip insert replace format align sort merge \
             split invert highlight trim cut bump reduce take give straighten colour color";
        const PICTURES: &str = "photo picture image photograph selfie";
        const PAPERS: &str =
            "slide slideshow presentation spreadsheet excel sheet table document doc pdf email mail letter essay article paragraph sentence heading cell footnote video clip";
        const PLACES: &str = "fullscreen full screen window monitor workspace desktop side corner";
        let end = self.all.len();
        // "Take a picture" makes one, and "take the red out of this picture" does not.
        let is_edit = |verb: &usize| self.at(*verb) != "take" || self.has("out off away");
        let Some(verb) = self.verbs(VERBS).next().filter(|verb| !self.has(PLACES) && is_edit(verb)) else {
            return false;
        };
        // "Turn the image into text" reads the text off the screen, and "set the
        // wallpaper to that picture" is for the desktop.
        if self.has("into") && self.has("text") || self.has("wallpaper") {
            return false;
        }
        // "The same picture on both", and "the pictures from my phone on here", which
        // is about files.
        if self.has("same") || self.has("phone camera usb card stick") && self.has("from") {
            return false;
        }
        let of_this = (1..end).any(|at| is_one(self.at(at), "text word line title") && is_one(self.before(at), "this that selected"));
        if self.has("bold italic underlined") && (of_this || !self.has("text font terminal")) || self.at(verb) == "sort" && self.has("column row") {
            return true;
        }
        let is_held = |at: usize| {
            (at.saturating_sub(3)..at).any(|from| from > verb && is_one(self.at(from), "of in on from to") && !self.all[from + 1..at].iter().any(|word| is_one(word, "a an")))
        };
        let pictures = |at: usize| is_one(self.at(at), PICTURES);
        // "Make this picture my wallpaper" is for the desktop.
        let hangs = |at: usize| (at + 1..end).any(|at| is_one(self.at(at), "wallpaper background screensaver theme behind") || self.at(at) == "back" && self.before(at) == "the");
        let is_shown = |at: usize| is_one(self.at(at), "cell paragraph heading sentence footnote spreadsheet excel slide");
        let cuts = is_one(self.at(verb), "crop rotate trim sharpen brighten darken");
        (verb + 1..end).any(|at| {
            let named = pictures(at) || is_one(self.at(at), PAPERS);
            let whole = pictures(at) && is_one(self.before(at), "this that the my these last") && !self.has("bigger larger smaller");
            named && !hangs(at) && (is_held(at) || whole || is_shown(at) || cuts)
        })
    }

    /// What a developer types into a terminal.
    fn runs(&self) -> bool {
        const PROGRAMS: &str = "git ssh scp rsync npm npx yarn pnpm pip cargo docker kubectl curl wget sudo apt pacman yay systemctl chmod grep rebase deploy compile commit";
        const CODE: &str = "test script build migration cargo npm python pytest server container dependency dependencies linter repo repository branch commit commits rebase pr";
        let first = |list: &str| self.verbs(list).find(|verb| verb + 1 < self.all.len());
        // A speed test is in the menu, and a program can start at every login.
        if self.has("speed login startup boot") || self.all.iter().any(|word| request::is_slip(word, &["speed"])) {
            return false;
        }
        // Python is in the menu.
        if self.all.iter().any(|word| word == "install") && self.has("python") {
            return false;
        }
        let of_code = |verb: usize| {
            self.object(verb)
                .chain(verb + 1..verb + 2)
                .any(|at| is_one(self.at(at), CODE) || self.at(at) == "pull" && is_one(self.at(at + 1), "request"))
        };
        let port = (1..self.all.len()).any(|at| self.at(at - 1) == "port" && self.at(at).starts_with(|c: char| c.is_ascii_digit()));
        first(PROGRAMS).is_some()
            || first("run start restart stop install push pull merge clone checkout open create squash revert build").is_some_and(of_code)
            || first("pull push merge").is_some_and(|verb| self.all[verb..].iter().any(|word| is_one(word, "main master origin upstream")) && !self.has("window monitor screen"))
            || first("kill stop free").is_some() && port
    }

    fn device(&self) -> Option<String> {
        // "Change the wifi to the one of my phone" picks a network.
        if self.has("wifi hotspot network") && self.has("to") && self.has("phone iphone tablet") && !self.has("off") {
            return None;
        }
        let verbs = self.verbs("turn switch power lock unlock open close shut start stop make set dim mute calm charge lower raise crank max enable disable run speed slow quiet reboot restart find mirror put wake update");
        // "Lock it, getting coffee" is about no machine.
        let is_device = |at: usize| is_one(self.at(at), DEVICES) && (!is_one(self.at(at), "coffee washing") || is_one(self.at(at + 1), "machine maker"));
        let mut found = verbs.filter_map(|verb| {
            self.object(verb)
                .find(|at| is_device(*at) && !is_one(self.at(at + 1), "mode app setting layout show series"))
                .map(|at| (verb, at))
        });
        // A camera app and a phone app can be opened.
        if let Some((_, at)) = found.find(|(verb, at)| !(self.at(*verb) == "open" && is_one(self.at(*at), "camera phone webcam printer scanner"))) {
            let machine = if self.at(at + 1) == "machine" { " machine" } else { "" };
            return Some(format!("{}{machine}", self.at(at)));
        }
        // "Turn off bluetooth on my phone".
        let on_it =
            (2..self.all.len()).find(|at| is_one(self.at(*at), "phone iphone tablet ipad watch car") && is_one(self.before(*at), "my the") && is_one(self.at(at - 2), "on of"));
        // "I'm on the phone" says why.
        let calls = |at: &usize| at.checked_sub(3).is_some_and(|at| is_one(self.at(at), "im am is are be was"));
        if let Some(at) = on_it.filter(|at| !calls(at) && !self.has("sound audio music")) {
            return Some(self.at(at).into());
        }
        // "Volume down and the phone also on silent".
        for (start, end) in self.starts() {
            let at = start + usize::from(is_one(self.at(start), "the my"));
            let says = |list: &str| (at + 1..end).any(|at| is_one(self.at(at), list));
            if at > 0 && is_one(self.at(at), DEVICES) && says("on off silent quiet") && end <= at + 5 && !says("is isnt wont was keeps left right side top") {
                return Some(self.at(at).into());
            }
        }
        let first = self.starts().first().map_or(0, |(start, _)| *start);
        if is_one(self.at(first), DEVICES) && is_one(self.at(first + 1), "on off up down") {
            return Some(self.at(first).into());
        }
        let in_room = (1..self.all.len()).any(|at| is_one(self.at(at), ROOMS) && !self.all[..at].iter().any(|word| ["im", "i"].contains(&word.as_str())));
        // "Turn on the lights" came out as the night light.
        let all_lights = || {
            let turns = |verb: usize| {
                self.object(verb)
                    .last()
                    .is_some_and(|at| self.at(at) == "lights" && is_one(self.before(at), "the my all turn switch on off"))
            };
            self.has("on off") && self.verbs("turn switch put").any(turns)
        };
        if in_room && self.has("temperature warmer colder cooler hotter") {
            return Some("heating".into());
        }
        (in_room && self.has("light lamp") || all_lights()).then(|| "lights".into())
    }

    /// What sounds like something to wait for or to leave out, and is for a
    /// program, a person or the lid.
    fn is_set_elsewhere(&self) -> Option<&'static str> {
        const PEOPLE: &str = "kid child children son daughter brother sister friend anyone anybody them him her people";
        let first = |list: &str| self.verbs(list).next();
        let all = || 0..self.all.len();
        let any_app = || all().any(|at| self.is_app(at));
        if first("stop dont never prevent keep").is_some() && any_app() && (self.has("startup login boot autostart") || all().any(|at| self.starts_up(at))) {
            return Some(AUTOSTART);
        }
        let lets = |verb: usize| self.at(verb + 1) == "let" && (verb + 2..verb + 5).any(|at| is_one(self.at(at), PEOPLE));
        if first("dont never").is_some_and(lets) && self.has("use watch play open see visit") {
            return Some(BLOCKS);
        }
        if self.has("lid") && self.has("sleep suspend awake") {
            return Some(LID);
        }
        let its_sound = |verb: usize| self.object(verb).any(|at| is_one(self.at(at), "sound chime jingle"));
        let of_an_event = self.has("startup login boot message notification alert ping") && !self.has("off on output");
        (first("change pick choose replace").is_some_and(its_sound) && of_an_event).then_some(SOUNDS)
    }

    /// "Put a shortcut to my bank on the desktop".
    fn is_on_the_desktop(&self) -> bool {
        let end = self.all.len();
        let makes = self
            .verbs("put add create make place")
            .any(|verb| self.object(verb).any(|at| is_one(self.at(at), "shortcut icon link clock weather widget folder file")));
        makes && end > 3 && self.at(end - 1) == "desktop" && is_one(self.at(end - 2), "the my") && is_one(self.at(end - 3), "on to")
    }

    /// Work in a program that has words of its own: a tab, a mail, a meeting, a
    /// sheet or a playlist.
    fn is_within(&self) -> bool {
        const DESK: &str = "window workspace screen monitor left right dock bar app desktop notification folder file";
        let first = |list: &str| self.verbs(list).next();
        let names = |verb: usize, list: &str| self.object(verb).any(|at| is_one(self.at(at), list));
        let does = |verbs: &str, things: &str| first(verbs).is_some_and(|verb| names(verb, things));
        let is_tab = |at: usize| is_one(self.at(at), "tab") && is_one(self.before(at), "this the that all last next first second third browser other old every");
        if self.has("mute unmute") || self.has(DESK) {
            return false;
        }
        let in_a = |things: &str| (2..self.all.len()).any(|at| is_one(self.at(at), things) && is_one(self.before(at), "the my this") && is_one(self.at(at - 2), "in into"));
        // "Change the language of this page".
        let in_page = (2..self.all.len()).any(|at| is_one(self.at(at), "page site website article") && is_one(self.before(at), "the this") && self.at(at - 2) == "of");
        (1..self.all.len()).any(is_tab) && !self.has("key press super ctrl alt")
            || first("delete remove clear clean empty mark archive throw").is_some() && self.has("mail email inbox")
            || does(
                "move cancel postpone reschedule accept decline push shift delete",
                "meeting appointment event lesson class invite invitation",
            )
            || does("postpone reschedule", "call")
            || first("change set make translate").is_some() && in_page
            || first("move push shift").is_some_and(|verb| self.object(verb).any(|at| is_clock(self.at(at), self.at(at + 1))))
            || does(
                "delete rename remove add insert",
                "paragraph sentence word line row column sheet slide cell track take comment headline",
            )
            || first("take remove delete add put save").is_some() && (self.has("contacts") || self.all.windows(2).any(|two| two[0] == "address" && two[1] == "book"))
            || does("check correct fix", "spelling grammar typo mistake")
            || does("delete clear erase wipe remove forget", "history") && self.has("search browser browsing google chrome firefox youtube")
            || first("copy").is_some() && self.has("paste") && !self.has("image picture photo screenshot")
            || first("sum underline italicize tally").is_some()
            || first("add").is_some_and(|verb| self.at(verb + 1) == "up")
            || first("add make create save").is_some() && self.has("playlist")
            || does("put", "song track") && self.has("playlist")
            || does("set change update", "status")
            || first("make turn set cut boost lower raise fade pan solo").is_some() && in_a("mix session timeline")
            || first("put insert add").is_some() && in_a("report essay letter document paper sheet spreadsheet")
    }

    /// The password of a site, and not the one of this computer.
    fn changes_a_password(&self) -> bool {
        let changes = self.has("change reset update") && self.has("password") && !self.has("wifi network");
        changes && (self.has("bank school website site email mail") || (0..self.all.len()).any(|at| crate::apps::is_known(self.at(at)) && self.at(at) != "password"))
    }

    /// Work in another program, an account or a file.
    fn is_elsewhere(&self) -> Option<&'static str> {
        const PLACES: &str = "window workspace monitor screen display sound audio output music desktop notification bar dock left right over other next back";
        let first = |list: &str| self.verbs(list).next();
        let names = |verb: usize, list: &str| self.object(verb).any(|at| is_one(self.at(at), list));
        let bare = |verb: usize| self.object(verb).is_empty();
        let any = |list: &str, verb: usize| (verb..self.all.len()).any(|at| self.part[at] == self.part[verb] && is_one(self.at(at), list));
        let end = self.all.len();
        if let Some(verb) = first("log sign").filter(|_| !self.has("finger fingerprint face")) {
            let to = (verb + 1..end).find(|at| is_one(self.at(*at), "in out into"));
            let what = to.map(|to| {
                (to + 1..end)
                    .filter(|at| !is_one(self.at(*at), "of to the my a into from now please pls in"))
                    .collect::<Vec<_>>()
            });
            if what.is_some_and(|what| {
                what.first().is_some_and(|at| {
                    !is_one(
                        self.at(*at),
                        "computer laptop pc session desktop system machine hyprland omarchy and then * im i so because",
                    ) && !request::is_slip(self.at(*at), &["session", "computer", "laptop", "desktop", "system", "machine"])
                })
            }) {
                return Some(SIGNS_IN);
            }
        }
        // "Log Petra out" is no end of this session.
        if first("log sign").is_some_and(|verb| {
            let end = (verb + 1..end).find(|at| is_one(self.at(*at), "in out off"));
            end.is_some_and(|end| end > verb + 1 && (verb + 1..end).all(|at| !is_one(self.at(at), "me us myself the my this me from computer session of")))
        }) {
            return Some(SIGNS_IN);
        }
        // "Tell Sarah I am late" and "let my neighbour know".
        let tells = first("tell").is_some_and(|verb| !is_one(self.at(verb + 1), "me us makase it") && verb + 2 < end);
        let lets = (1..end.saturating_sub(1)).any(|at| self.at(at) == "let" && !is_one(self.at(at + 1), "me us") && (at + 2..at + 5).any(|at| self.at(at) == "know"));
        let lets = lets || self.at(0) == "let" && !is_one(self.at(1), "me us") && (2..5).any(|at| self.at(at) == "know");
        if tells
            || lets
            || first("email message").is_some_and(|verb| any("to", verb))
            || first("email mail text forward upload").is_some_and(|verb| verb + 2 == end && is_one(self.at(end - 1), "it this that them"))
        {
            return Some(SENDS);
        }
        // "Write down: the code is 4411".
        let is_down = |verb: usize| self.at(verb + 1) == "down" || is_one(self.at(verb + 1), "this that it something") && self.at(verb + 2) == "down";
        let is_note = || is_one(self.at(0), "note memo") && end > 2 && self.part[0] != self.part[1];
        if first("write note jot").is_some_and(is_down) || is_note() {
            return Some(NOTES);
        }
        // "Email on the left and calendar on the right" is about windows.
        let is_placed = |verb: usize| is_one(self.at(verb + 1), "on at in") && self.at(verb + 2) == "the" && any(PLACES, verb);
        // "Call up the calculator" opens it.
        // and "call it reflection" gives a name.
        // "Call it a day" is for no command, and its day is no time to wait.
        let calls_up = |verb: &usize| !(self.at(*verb) == "call" && is_one(self.at(verb + 1), "up it this that") && self.at(verb + 2) != "a");
        let asks = first("ask").is_some_and(|verb| verb + 2 < end && !is_one(self.at(verb + 1), "me us makase before for first"));
        if asks || first("reply respond").is_some_and(|verb| self.at(verb + 1) == "to") {
            return Some(SENDS);
        }
        if let Some(verb) = first("text email message ring call phone reply tweet invite facetime dm answer").filter(calls_up) {
            // "Text bigger" and "text size 12" are about the letters.
            let is_text = is_placed(verb)
                || is_one(self.at(verb + 1), "link app")
                || self.at(verb) == "text" && is_one(self.at(verb + 1), "size bigger smaller larger too a much scale scaling color colour is way");
            if !bare(verb) && !is_text && self.at(verb + 1) != "to" {
                return Some(SENDS);
            }
        }
        if let Some(verb) = first("send post mail share stream cast broadcast upload forward").filter(|verb| !is_placed(*verb)) {
            let shares = self.at(verb) == "share" && !names(verb, "screen window") || names(verb, "file folder");
            let moves = self.at(verb) == "send" && any(PLACES, verb);
            let has_end = self.has("to with") || (verb + 2 < end);
            if !shares && !moves && has_end {
                return Some(SENDS);
            }
        }
        if first("write").is_some_and(|verb| self.at(verb + 1) == "to") {
            return Some(SENDS);
        }
        // "To my sister send it" has the verb behind, and "put a photo on my
        // facebook" posts it.
        let ends_in = |list: &str| {
            self.starts().into_iter().find(|(start, end)| {
                let last = (*start..*end).rev().find(|at| !is_one(self.at(*at), "it this that them please pls"));
                last.is_some_and(|last| last > *start && is_one(self.at(last), list)) && !is_one(self.at(*start), ORDERS)
            })
        };
        let posts = first("put post").is_some_and(|verb| {
            any("facebook insta instagram twitter tiktok whatsapp linkedin reddit tumblr mastodon bluesky", verb)
                && self.object(verb).any(|at| is_one(self.at(at), "photo picture image video screenshot post story recording"))
        });
        if posts || ends_in("send").is_some_and(|(start, end)| (start.saturating_sub(1)..end).any(|at| self.at(at) == "to") && !any(PLACES, start)) {
            return Some(SENDS);
        }
        if ends_in("delete").is_some_and(|(start, end)| (start..end).any(|at| is_one(self.at(at), "calendar meeting appointment event mail email message"))) {
            return Some(INSIDE);
        }
        // "Type what I say" is for the dictation.
        let dictates = self.has("say speak talk dictate dictation");
        if first("write type press").is_some_and(|verb| !bare(verb)) && !dictates || first("translate summarize summarise proofread draw comment indent refactor debug").is_some() {
            return Some(INSIDE);
        }
        let accounts = first("delete cancel close change switch create remove add pay").is_some_and(|verb| names(verb, "account subscription"));
        if accounts || first("pay").is_some_and(|verb| !bare(verb)) {
            return Some(ACCOUNTS);
        }
        let moves = |verb: usize| any("window workspace monitor screen reminder", verb);
        if first("cancel move reschedule postpone delay push schedule accept decline confirm shift add put create").is_some_and(|verb| {
            !moves(verb)
                && (names(verb, "appointment meeting lunch dinner breakfast interview event birthday standup invite invitation")
                    || any("calendar", verb) && any("to in on into", verb))
        }) {
            return Some(CALENDAR);
        }
        // "Next slide", "go back one page" and "jump to chapter 4".
        if first("next previous go jump turn start advance flip back").is_some_and(|verb| !moves(verb) && any("slide slideshow page chapter paragraph", verb)) {
            return Some(INSIDE);
        }
        let in_a_call = first("raise").is_some_and(|verb| names(verb, "hand"))
            || first("hang").is_some_and(|verb| self.at(verb + 1) == "up")
            || first("kick admit invite").is_some_and(|verb| !bare(verb))
            || first("end leave").is_some_and(|verb| names(verb, "call meeting"));
        let in_a_game = first("save win give let finish beat restart").is_some_and(|verb| any("game round level life lives", verb) && !moves(verb));
        let in_a_text = first("fix correct check finish rewrite sign")
            .is_some_and(|verb| names(verb, "typo spelling grammar essay text paragraph contract document proposal letter homework"))
            || first("search").is_some_and(|verb| names(verb, "note email mail message chat"));
        if in_a_call || in_a_game || in_a_text {
            return Some(INSIDE);
        }
        if first("transfer wire pay").is_some_and(|verb| any("euro euros dollar dollars pound money bucks", verb)) {
            return Some(ACCOUNTS);
        }
        if first("buy order book purchase").is_some_and(|verb| !bare(verb) && !(self.at(verb) == "order" && names(verb, PLACES))) {
            return Some(BUYS);
        }
        if first("get").is_some_and(|verb| names(verb, "ticket pizza taxi cab uber")) {
            return Some(BUYS);
        }
        if first("download torrent").is_some_and(|verb| self.object(verb).all(|at| !self.is_app(at)) && !bare(verb) && !self.has("folder theme background wallpaper")) {
            return Some(DOWNLOADS);
        }
        let is_kept_off = first("keep").is_some_and(|verb| (verb + 2..end).any(|at| self.at(at) == "off" && self.is_app(at + 1)));
        if is_kept_off {
            return Some(BLOCKS);
        }
        if first("block unblock").is_some_and(|verb| !bare(verb) && !names(verb, "notification notif popup alert sound touchpad everything all screen laptop computer pc session"))
        {
            return Some(BLOCKS);
        }
        // "Play something calm by Nils Frahm" and "play the third song again".
        let picks = |verb: usize| {
            let count = self.object(verb).len();
            names(verb, "something") && count > 1 && !names(verb, "else now again")
                || names(verb, "song track") && (names(verb, "second third fourth fifth sixth tenth"))
                || names(verb, "album") && (verb..end).any(|at| self.at(at) == "by")
        };
        if self.verbs("play").any(picks) && !self.has("youtube yt") {
            return Some(PLAYS);
        }
        if self.puts_music_on() {
            return Some(PLAYS);
        }
        let plays = |verb: usize| {
            !self.object(verb).any(|at| {
                is_one(
                    self.at(at),
                    "music it song sound audio this that again next previous last video track media one * pause something now playback",
                ) || self.is_app(at)
            }) && !self.has("youtube yt")
        };
        if self.verbs("play").any(|verb| !bare(verb) && plays(verb)) || first("shuffle repeat loop like").is_some_and(|verb| names(verb, "song album track playlist queue one")) {
            return Some(PLAYS);
        }
        // A file, a page or a picture, and nothing of the desktop.
        const KEPT: &str = "reminder theme trash bin notification clipboard history bar dock screenshot key keybinding shortcut package app program power battery look setup settings window workspace \
             terminal browser mode background wallpaper font layout screen config color qr";
        // "Find my downloads folder" opens it.
        let is_folder = |verb: usize| self.at(verb) == "find" && names(verb, "folder");
        let paper = |verb: usize| !bare(verb) && !is_folder(verb) && !self.object(verb).any(|at| is_one(self.at(at), KEPT) || self.is_app(at));
        let resizes = first("shrink resize compress rotate enlarge sharpen flip").is_some_and(|verb| names(verb, "picture photo photograph image pdf video file"));
        let from_a_file = first("remove").is_some_and(|verb| any("pdf document file", verb) && any("from", verb));
        // "Remove last year's letters from the desktop" and "wipe the usb stick".
        let clears = first("remove").is_some_and(|verb| {
            let object: Vec<&str> = self.object(verb).map(|at| self.at(at)).collect();
            any("desktop downloads documents pictures folder usb drive", verb) && any("from", verb) && !object.is_empty() && paper(verb) && names_nothing(&object.join(" "))
        });
        if first("wipe empty erase eject format unmount").is_some_and(|verb| names(verb, "usb stick drive disk")) {
            return Some(DRIVES);
        }
        if first("print scan").is_some_and(paper) {
            return Some(PRINTS);
        }
        // "Put the pictures from my phone on here".
        let fetches = first("put get take move copy pull bring")
            .is_some_and(|verb| names(verb, "photo picture video file music") && any("from", verb) && any("phone camera usb card stick drive", verb));
        if resizes || from_a_file || clears || fetches {
            return Some(FILES);
        }
        // "Add milk to my shopping list". The dock and the keys are no such list.
        if let Some(verb) = first("add") {
            let to = (verb + 1..end).find(|at| self.at(*at) == "to");
            if to.is_some_and(|to| to + 1 < end && (self.all[to..].contains(&"calendar".to_string()) || names_nothing(&self.all[to + 1..].join(" ")))) {
                return Some(INSIDE);
            }
        }
        // "Delete the screenshot I just took". The menu has one for old themes.
        let shots = first("delete erase trash").is_some_and(|verb| names(verb, "screenshot screenshots recording"));
        if shots
            || first("delete rename zip unzip attach print edit backup format eject duplicate encrypt recover scan crop erase correct").is_some_and(paper)
            || first("back").is_some_and(|verb| self.at(verb + 1) == "up" && verb + 2 < end)
            || first("make create new").is_some_and(|verb| names(verb, "folder file document"))
            || first("save move copy back remove convert sort merge")
                .is_some_and(|verb| names(verb, "file document pdf photo photograph duplicate essay homework letter download usb drive") && paper(verb))
        {
            return Some(FILES);
        }
        // "Save my project first" is for the app that has it open.
        if first("save").is_some_and(|verb| names(verb, "project work progress homework song track mix")) {
            return Some(INSIDE);
        }
        if first("restart relaunch reopen")
            .is_some_and(|verb| self.object(verb).any(|at| crate::apps::is_known(self.at(at))) && !self.has("computer laptop pc wifi bluetooth audio sound shell"))
        {
            return Some(RESTARTS);
        }
        const IN_APPS: &str = "mark unsubscribe join leave accept decline skip bookmark reopen scroll read fill close find highlight archive star";
        let scrolls = |verb: usize| self.at(verb) != "scroll" || is_one(self.at(verb + 1), "down up to back");
        let parts = |verb: usize| {
            // "Leave the messages on".
            !(self.at(verb) == "leave" && self.has("on")) && self.object(verb).any(|at| {
                is_one(
                    self.at(at),
                    "mail inbox cookie invite invitation tab page article email newsletter message channel lobby comment form request ad meeting call chat paragraph document map button box",
                )
            })
        };
        // "Read this text out loud" and "read me the news".
        if first("read").is_some_and(|verb| self.has("loud aloud") || self.at(verb + 1) == "me" && verb + 2 < end && self.at(verb + 2) != "nothing") {
            return Some(INSIDE);
        }
        if first("select").is_some_and(|verb| names(verb, "text word line paragraph page everything all") || is_one(self.at(verb + 1), "all everything")) {
            return Some(INSIDE);
        }
        // "Close this box" is about the window in the way.
        if first("close").is_some_and(|verb| names(verb, "box")) {
            return None;
        }
        if first("scroll click fill submit unsubscribe bookmark refresh")
            .is_some_and(|verb| scrolls(verb) && !self.has("touchpad mouse trackpad key wheel speed direction natural") && !(self.at(verb) == "refresh" && self.has("rate")))
            || first(IN_APPS).is_some_and(parts)
            || (0..end).any(|at| {
                // The tabs of a group are windows.
                is_one(self.at(at), "tab")
                    && is_one(self.before(at), "this the that all last next first second browser other old every")
                    && !self.has("key press super ctrl alt group grouped")
            })
        {
            return Some(INSIDE);
        }
        // "Open the third link", "go back one page" and "play the next episode".
        let steps = first("go turn").is_some_and(|verb| any("page", verb))
            || first("open click play").is_some_and(|verb| names(verb, "link episode chapter")) && !self.has("copied clipboard");
        let hangs_up = first("hang").is_some_and(|verb| self.at(verb + 1) == "up") || first("end leave join").is_some_and(|verb| names(verb, "call meeting"));
        // "Copy this paragraph into the mail" and "undo the last change in the letter".
        let papers = "mail email letter essay report document paper sheet spreadsheet excel word form field chat message";
        let writes_in =
            first("copy paste undo redo").is_some_and(|verb| (verb + 1..end).any(|at| is_one(self.at(at), "in into") && (at + 1..at + 4).any(|at| is_one(self.at(at), papers))));
        // "Add dentist friday at 10" is for the calendar.
        let dates = first("add").is_some_and(|verb| self.has("calendar") && any(SPANS, verb));
        // "Put a footnote after the second paragraph" and "like the first video".
        let in_text = self.has("margin footnote paragraph bullet") && !self.has("window gap screen") || first("highlight underline indent").is_some_and(|verb| !bare(verb));
        let likes = first("like rate").is_some_and(|verb| names(verb, "video post comment photo"));
        if steps || hangs_up || writes_in || dates || in_text || likes {
            return Some(INSIDE);
        }
        if first("record").is_some_and(|verb| any("voice sound audio microphone mic song music myself", verb) && !any("screen with", verb)) {
            return Some(RECORDS);
        }
        // "Blur my background in Zoom". A page can be opened in Firefox.
        // "12 nm in foot pounds" is a sum.
        let is_sum = self.at(0).starts_with(|c: char| c.is_ascii_digit());
        let in_app = !is_sum && (1..end).any(|at| is_one(self.at(at), "in inside") && self.is_app(at + 1) && !self.has("mic microphone"));
        if in_app && first("open search play launch show go find run look pin move put").is_none() || first("zoom").is_some_and(|verb| self.at(verb + 1) == "into") {
            return Some(INSIDE);
        }
        None
    }

    /// A window or a screen beside the one in use: "close the one on the left",
    /// "turn the second monitor off".
    fn beside_this(&self) -> Option<&'static str> {
        const SIDES: &str = "left right other second external first third main primary secondary middle big top bottom";
        const WINDOWS: &str = "window one app program";
        const SCREENS: &str = "screen monitor display";
        let side_of = |at: usize| {
            let behind = is_one(self.at(at + 1), "on to at") && self.at(at + 2) == "the" && is_one(self.at(at + 3), SIDES);
            behind || is_one(self.before(at), SIDES) && !(at > 1 && is_one(self.at(at - 2), "laptop internal"))
        };
        let names = |list: &str| (1..self.all.len()).any(|at| is_one(self.at(at), list) && side_of(at));
        let whole = self.has("only laptop internal built use");
        // "Close the one behind this" and "close the window on workspace 4".
        let is_hidden = |at: usize| {
            is_one(self.at(at), "window one")
                && (self.at(at + 1) == "behind" || self.at(at + 1) == "on" && self.at(at + 2) == "workspace" && self.at(at + 3).starts_with(|c: char| c.is_ascii_digit()))
        };
        if self.verbs("close quit kill").next().is_some() && (1..self.all.len()).any(is_hidden) {
            return Some(OTHER_WINDOW);
        }
        if self
            .verbs("close quit kill minimize minimise hide maximize maximise float pin shrink enlarge")
            .next()
            .is_some()
            && names(WINDOWS)
        {
            return Some(OTHER_WINDOW);
        }
        // "Close the game" names no app, and any window could be meant.
        let is_unnamed = |verb: usize| {
            let object = self.object(verb);
            let text: Vec<&str> = object.map(|at| self.at(at)).collect();
            matches!(text[..], [one] if is_one(one, "game video movie film document photo picture presentation"))
        };
        if self.verbs("close quit exit kill minimize minimise").any(is_unnamed) {
            return Some(WHICH_APP);
        }
        let turns_off = self.verbs("turn switch shut power cut").next().is_some() && self.has("off down") || self.verbs("disable kill blank").next().is_some();
        (turns_off && names(SCREENS) && !whole && !self.has("brightness volume sound light")).then_some(OTHER_SCREEN)
    }

    /// A word for something that nothing here has.
    fn absent(&self) -> Option<&str> {
        // "Ping me" asks for a reminder, and "no pings" is about notifications.
        // "Close Firefox, it is eating my fps" says why.
        let is_why = |at: usize| (1..at).any(|at| is_one(self.at(at), "its it because since cuz"));
        // "Screenshot a part of the screen, I want the eq curve" does so, too.
        let is_wish = |at: usize| {
            let start = (0..at).rev().take_while(|other| self.part[*other] == self.part[at]).last().unwrap_or(at);
            start > 0
                && is_one(self.at(start), "i its the")
                && self
                    .starts()
                    .iter()
                    .any(|(start, _)| is_one(self.at(*start), ORDERS) || is_one(self.at(*start), "screenshot"))
        };
        // "This screen is a torch" and "like a flashlight" say how bright it is.
        let is_like =
            |at: usize| at > 2 && is_one(self.at(at - 1), "a the") && is_one(self.at(at - 2), "is like") && (0..at).any(|at| is_one(self.at(at), "screen display monitor"));
        let is_absent = |at: &usize| !is_like(*at) && !is_wish(*at) && is_one(self.at(*at), ABSENT) && self.at(*at) != "pings" && self.at(at + 1) != "me" && !is_why(*at);
        (0..self.all.len()).find(is_absent).map(|at| self.at(at))
    }
}

/// What the request asks for that Makase cannot do, in one sentence. `timed` is
/// for a plan that is about a time or a condition itself, such as the minutes
/// until the screen locks.
pub fn cannot(request: &str, timed: bool) -> Option<String> {
    if takes_back(request) {
        return Some(crate::guard::SAID_NOT_TO.into());
    }
    let said = Said::new(request);
    // What a reminder says belongs to the user.
    let reminds = reminds_at(&said);
    let text = reminds.and_then(|at| (at..said.words.len()).find(|at| ["to", "that", "about"].contains(&said.words[*at].as_str())));
    let end = match text {
        // "Every monday" behind the text still says how often.
        Some(text) => (text..said.words.len())
            .find(|at| ["every", "each"].contains(&said.words[*at].as_str()) || is_one(&said.words[*at], "daily"))
            .map_or(text, |_| said.words.len()),
        None => said.words.len(),
    };
    let words = Words {
        all: &said.words[..end],
        part: &said.part[..end],
    };
    let keys = || {
        said.words
            .iter()
            .any(|word| word.contains('+') || ["super", "ctrl", "alt", "bind", "rebind", "keybind", "shortcut"].contains(&word.as_str()))
    };
    if words.is_on_the_desktop() {
        return Some(ICONS.into());
    }
    if words.all.is_empty() || keys() {
        return None;
    }
    if changes_a_reminder(&said.words) {
        return Some(SET.into());
    }
    if let Some(why) = words.is_set_elsewhere().filter(|_| reminds.is_none()) {
        return Some(why.into());
    }
    if !timed && (words.waits() || words.waits_then()) {
        return Some(WAITS.into());
    }
    if !timed && words.repeats() {
        return Some(REPEATS.into());
    }
    if let Some(why) = words.picks_windows().filter(|_| reminds.is_none()) {
        return Some(if words.spares_what_is_not() { SPARES } else { why }.into());
    }
    // "Sound off but not the alarm" asks for no alarm.
    let is_spared = reminds.is_some_and(|at| (at.saturating_sub(3)..at).any(|at| is_one(words.at(at), "not except keep but")) && is_one(words.at(at), "alarm timer reminder"));
    if reminds.is_some() && !(is_spared && words.spares()) {
        // "Remind me to take my tablets when I get home" has no other time.
        let whole = Words {
            all: &said.words,
            part: &said.part,
        };
        return (!timed && !names_a_moment(&said.words) && !whole.stops() && whole.waits()).then(|| WAITS.into());
    }
    if words.changes_a_password() {
        return Some(ACCOUNTS.into());
    }
    if words.is_within() {
        let is_dated = words.is_elsewhere() == Some(CALENDAR);
        return Some(if is_dated { CALENDAR } else { INSIDE }.into());
    }
    if words.spares() || words.spares_what_is_not() {
        return Some(SPARES.into());
    }
    if words.cleans_up() {
        return Some(CLEANS.into());
    }
    if words.reopens() {
        return Some(REOPENS.into());
    }
    if words.looks_for_files() {
        return Some(NO_SEARCH.into());
    }
    if let Some(why) = words.is_for_one_place().or_else(|| words.is_fixed()).or_else(|| words.is_for_one()) {
        return Some(why.into());
    }
    if let Some(why) = words.beside_this() {
        return Some(why.into());
    }
    let keeps = "remove delete erase forget export import save store show find see";
    if words.has("password") && !words.has("wifi network manager app file pdf") && words.verbs(keeps).next().is_some() {
        return Some(PASSWORDS.into());
    }
    if let Some(device) = words.device() {
        return Some(format!("Makase only works on this desktop. It cannot control the {device}."));
    }
    if words.runs() {
        return Some(RUNS.into());
    }
    if let Some(why) = words.is_elsewhere() {
        return Some(why.into());
    }
    if words.edits() {
        return Some(EDITS.into());
    }
    if let Some(word) = words.absent() {
        return Some(format!("Makase has nothing for \"{word}\"."));
    }
    (!timed && (words.is_for_later() || words.is_for_another_day()) && !words.has("tell ping know say poke beep")).then(|| LATER.into())
}

/// Whether a request has a time of day or a length of time in it.
fn names_a_moment(all: &[String]) -> bool {
    let counted = all.windows(2).any(|two| is_count(&two[0]) && is_one(&two[1], "second sec minute min hour hr"));
    counted
        || all
            .iter()
            .any(|word| word.starts_with(|c: char| c.is_ascii_digit()) || is_one(word, "noon midnight tonight tomorrow lunch"))
}

/// What is behind the comma of "Zoom call in 5 minutes, open Zoom".
pub fn without_what_is_soon(request: &str) -> Option<&str> {
    let (_, rest) = request.split_once(',')?;
    let said = Said::new(request);
    let words = Words {
        all: &said.words,
        part: &said.part,
    };
    let (start, end) = *words.starts().first()?;
    words.is_appointment(start, end).then_some(rest.trim())
}

/// Whether the sentence of `cannot` is worth more than the plan of a card.
pub fn outweighs(why: &str, card: &str, is_guess: bool) -> bool {
    // The file manager is open for a search of its own.
    if why == NO_SEARCH {
        return card == "open.search";
    }
    // "Free disk space" asks how much there is.
    if why == CLEANS || why == SOME_WINDOWS {
        return !card.starts_with("ask.");
    }
    // "Find out when the shop opens" waits for nothing.
    let asks_when = why == WAITS && card == "open.search";
    is_guess && !asks_when && [INSIDE, NOTES, ONE_SOUND, PLAYS, WAITS, REPEATS, SPARES].contains(&why)
}

/// The same for a plan that nothing speaks against. A few wishes are clear enough
/// to stop that, too: "rounded corners just on the laptop display".
pub fn surely_cannot(request: &str) -> Option<&'static str> {
    let said = Said::new(request);
    let words = Words {
        all: &said.words,
        part: &said.part,
    };
    if reminds_at(&said).is_some() {
        return None;
    }
    // "If I am still in a call, turn it down" has its condition in front.
    let is_first = words.starts().first().is_some_and(|(start, _)| is_one(words.at(*start), "if once whenever unless")) || words.all.windows(2).any(|two| two[1] == "then");
    if is_first && words.waits() {
        return Some(WAITS);
    }
    words
        .is_for_one_place()
        .or_else(|| words.waits_then().then_some(WAITS))
        .or_else(|| words.is_fixed())
        .or_else(|| words.edits().then_some(EDITS))
        .or_else(|| words.runs().then_some(RUNS))
        .or_else(|| words.puts_music_on().then_some(PLAYS))
}

/// "Lock the screen in 20 minutes" is for once, and no time to lock after.
pub fn is_once_later(request: &str) -> bool {
    let said = Said::new(request);
    let words = Words {
        all: &said.words,
        part: &said.part,
    };
    let is_in = (1..said.words.len()).any(|at| words.at(at) == "in" && is_count(words.at(at + 1)) && is_one(words.at(at + 2), "minute min hour hr"));
    let starts = words.verbs("lock sleep suspend turn switch shut").next().is_some();
    starts && is_in && words.is_for_later() && !words.has("idle inactive inactivity away nothing nobody always")
}

/// "Keep the screen on unless I walk away", "stay awake only if it is plugged in".
/// A length of time behind it is one the idle settings know.
pub fn has_an_exception(request: &str) -> bool {
    let said = Said::new(request);
    let words = &said.words;
    let only = |two: &[String]| two[0] == "only" && is_one(&two[1], "if when while");
    let has_a_span = words.iter().any(|word| is_one(word, "second minute min hour"));
    // "Unless I say otherwise" ends with the next request.
    let says_so = words
        .windows(3)
        .any(|three| three[0] == "unless" && is_one(&three[1], "i we") && is_one(&three[2], "say tell ask need want"));
    !has_a_span && !says_so && (words.iter().any(|word| word == "unless") || words.windows(2).any(only))
}

/// Another program than the ones Linux has, which a request asks to install.
pub fn not_on_linux(request: &str) -> Option<String> {
    const NOT: &[(&str, &str)] = &[
        ("photoshop", "Photoshop"),
        ("illustrator", "Illustrator"),
        ("lightroom", "Lightroom"),
        ("indesign", "InDesign"),
        ("premiere pro", "Premiere Pro"),
        ("after effects", "After Effects"),
        ("adobe", "Adobe's programs"),
        ("itunes", "iTunes"),
        ("imovie", "iMovie"),
        ("garageband", "GarageBand"),
        ("final cut", "Final Cut"),
        ("logic pro", "Logic Pro"),
        ("fortnite", "Fortnite"),
        ("valorant", "Valorant"),
        ("league of legends", "League of Legends"),
        ("notepad++", "Notepad++"),
    ];
    let text = request.to_lowercase();
    let asks = ["install", "get", "download", "set up", "add"].iter().any(|verb| text.contains(verb));
    let found = NOT.iter().find(|(name, _)| text.contains(name)).filter(|_| asks)?;
    Some(format!("There is no version of {} for Linux, so Omarchy cannot install it.", found.1))
}

/// Whether a key is to do something in one program: "remap w to jump in
/// Minecraft". A key that opens one is for the desktop.
pub fn is_key_of_a_program(request: &str) -> bool {
    let words = Said::new(request).words;
    let opens = words.iter().any(|word| is_one(word, "open launch start run go focus"));
    let [.., before, last] = &words[..] else { return false };
    !opens && before == "in" && !is_one(last, "background terminal browser fullscreen general app everywhere workspace desktop it there makase")
}

/// Whether the request only says what not to do. "Don't mute me, just turn it
/// down" has an order of its own, and "I'm still reading" behind it is none.
pub fn only_forbids(request: &str) -> bool {
    let said = Said::new(request);
    let words = Words {
        all: &said.words,
        part: &said.part,
    };
    let starts = words.starts();
    let forbids = |at: usize| is_one(words.at(at), "dont never") || words.at(at) == "do" && words.at(at + 1) == "not" && words.at(at + 2) != "disturb";
    // "No don't mute it" and "I'm not done yet don't close Firefox".
    let told = (0..said.words.len()).find(|at| forbids(*at) && !is_one(words.before(*at), "i you we they it that and or but to if so"));
    if let Some(at) = told.filter(|at| *at > 0) {
        let front = (0..at).all(|at| is_one(words.at(at), "no nah nope hey wait stop oh ok please"))
            || is_one(words.at(0), "im its ive") && !(1..at).any(|at| is_one(words.at(at), ORDERS));
        let does = (at + 1..at + 3).any(|at| is_one(words.at(at), ORDERS) || is_one(words.at(at), "sleep log quit end update"));
        let others = starts.iter().filter(|(start, _)| *start > at);
        if front && does && !words.order_behind(at + 1) && others.into_iter().all(|(start, _)| words.is_remark(*start)) {
            return true;
        }
    }
    // "Whatever you do, don't mute me".
    let lead = request.to_lowercase().starts_with("whatever you do").then_some(3);
    let Some(first) = lead.or(starts.first().map(|(start, _)| *start)).filter(|first| *first < said.words.len()) else {
        return false;
    };
    let others = starts.iter().filter(|(start, _)| said.part[*start] != said.part[first] && *start > first);
    forbids(first) && !words.order_behind(first + 1) && others.into_iter().all(|(start, _)| words.is_remark(*start))
}

/// "No need to lock it" and "leave the wallpaper as it is" ask for nothing.
/// "I don't need to see the clock" does.
pub fn wants_nothing(request: &str) -> bool {
    const NEEDLESS: &[&[&str]] = &[
        &["no", "need", "to"],
        &["dont", "need", "to"],
        &["dont", "have", "to"],
        &["not", "necessary", "to"],
        &["dont", "bother", "to"],
        &["dont", "bother"],
        &["dont", "touch"],
        &["dont", "change"],
        &["do", "not", "touch"],
        &["do", "not", "change"],
    ];
    let said = Said::new(request);
    let words = Words {
        all: &said.words,
        part: &said.part,
    };
    let has_phrase = |at: usize, phrase: &[&str]| phrase.iter().enumerate().all(|(on, word)| words.at(at + on) == *word);
    let only_remarks = |from: usize| {
        let others = words.starts().into_iter().filter(|(start, _)| said.part[*start] != said.part[from]);
        // "Leave the wifi alone, just asking if it works".
        others.into_iter().all(|(start, _)| words.is_remark(start) || is_one(words.at(start), "dont never asking"))
    };
    // "If I don't touch it" is a condition.
    let is_if = |at: usize| (at.saturating_sub(3)..at).any(|at| is_one(words.at(at), "if when while until unless"));
    let needless = (0..said.words.len())
        .filter(|at| !is_if(*at))
        .find_map(|at| NEEDLESS.iter().find(|phrase| has_phrase(at, phrase)).map(|phrase| at + phrase.len()));
    if let Some(verb) = needless {
        return !is_one(words.at(verb), "see hear have be look know get keep use read type press stay me us")
            && !words.at(verb).is_empty()
            && !words.order_behind(verb)
            && only_remarks(verb);
    }
    let Some(first) = words.verbs("leave keep").next() else { return false };
    // "Leave the brightness, I was only asking if it can go higher".
    if words.at(first) == "leave" && words.has("asking") {
        return true;
    }
    let as_is = (first + 1..said.words.len()).any(|at| {
        words.at(at) == "alone" && words.at(first) == "leave" && !is_one(words.at(first + 1), "me us")
            || is_one(words.at(at), "it they") && is_one(words.at(at + 1), "is are was") && is_one(words.before(at), "as how like way")
            || words.at(at) == "as" && words.at(at + 1) == "is"
    });
    as_is && !words.order_behind(first) && only_remarks(first)
}

/// Where the request asks for a reminder. "Note to self, buy bread" does, too.
pub(super) fn reminds_at(said: &Said) -> Option<usize> {
    let asks = |word: &String| is_one(word, REMINDS) || request::is_slip(word, &["remind", "reminder"]);
    let notes = || said.words.windows(2).position(|two| two[0] == "note" && two[1] == "to");
    said.words.iter().position(asks).or_else(notes)
}

/// Why no new reminder comes of a request to change one.
pub fn stays_as_set(request: &str) -> Option<&'static str> {
    changes_a_reminder(&Said::new(request).words).then_some(SET)
}

/// "Add 5 minutes to the timer" and "move my reminder to 6". It is about one that is
/// there, and a new one would ring beside it.
fn changes_a_reminder(words: &[String]) -> bool {
    const CHANGES: &[&str] = &[
        "extend",
        "prolong",
        "lengthen",
        "shorten",
        "postpone",
        "delay",
        "push",
        "move",
        "change",
        "add",
        "take",
        "reschedule",
        "bring",
        "snooze",
        "pause",
    ];
    let first = words.iter().position(|word| !is_one(word, "please can could you would"));
    // "Make the laundry reminder half an hour later" and "start the timer again".
    let is_ring = |at: usize| is_one(&words[at], "the my that this") && words[at + 1..].iter().take(3).any(|word| is_one(word, "reminder timer alarm countdown"));
    let is_made = first.is_some_and(|at| is_one(&words[at], "make let start set give"));
    // "The timer needs 5 more minutes".
    let counts = words.iter().any(|word| is_count(word) && word != "a" || word.starts_with(|c: char| c.is_ascii_digit()));
    if counts && first.is_some_and(is_ring) {
        return true;
    }
    let is_moved = words.iter().any(|word| is_one(word, "later earlier longer shorter sooner again"));
    if is_made && is_moved && (1..words.len().min(4)).any(is_ring) && !words.iter().any(|word| is_one(word, "to about that")) {
        return true;
    }
    let Some(at) = first.filter(|at| CHANGES.contains(&words[*at].as_str())) else {
        return false;
    };
    let rest = &words[at + 1..];
    // "Add a reminder", and "add 5 minutes to" one.
    let is_count_first = rest
        .first()
        .is_some_and(|word| word.starts_with(|c: char| c.is_ascii_digit()) || is_count(word) && word != "a");
    let counts = ["add", "take"].contains(&words[at].as_str());
    // "The reminder", and "the laundry reminder".
    let is_set = |at: usize| is_one(&rest[at], "the my that this") && rest[at + 1..].iter().take(2).any(|word| is_one(word, "reminder timer alarm countdown"));
    (!counts || is_count_first) && (0..rest.len().min(6)).any(is_set)
}

pub fn asks_for_a_reminder(request: &str) -> bool {
    reminds_at(&Said::new(request)).is_some()
}

/// Whether the request names a time or asks for a reminder.
pub fn names_a_time(request: &str) -> bool {
    let said = Said::new(request).words;
    // "The window with the council minutes" has no time in it.
    let is_length = |word: &str| is_one(word, "second sec minute min hour hr");
    let counted = said.windows(2).any(|two| is_length(&two[1]) && is_count(&two[0]));
    let is_time = |word: &String| {
        word.starts_with(|c: char| c.is_ascii_digit())
            || word != "a" && word != "an" && is_count(word)
            || is_one(word, SPANS) && !is_length(word)
            || is_one(word, "noon midnight tonight tomorrow lunch quarter dozen")
            || is_one(word, REMINDS)
            || request::is_slip(word, &["remind", "reminder", "minutes", "minute", "hour", "timer", "alarm"])
    };
    counted || said.iter().any(is_time)
}

/// Whether these actions are about a time or a condition themselves.
pub fn is_timed(actions: &[Action]) -> bool {
    actions.iter().filter_map(Does::of).any(|does| does.timed && !does.reminds && !does.anything)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reminder_that_is_set_stays_as_it_is() {
        all_say(
            SET,
            &[
                "add 5 minutes to the timer",
                "add 10 minutes to my timer",
                "add 10 minutes to the reminder",
                "extend the timer by 5 minutes",
                "move my reminder to 6pm",
                "please postpone the alarm",
                "make the laundry reminder half an hour later",
                "start the pasta timer again",
            ],
        );
        for request in [
            "add a reminder in 5 minutes",
            "set the timer to 5 minutes",
            "set my timer for 10 minutes",
            "add a timer for 10 minutes",
            "remind me in 5 minutes to move my alarm",
            "move the window to workspace 5",
        ] {
            assert_ne!(cannot(request, false).as_deref(), Some(SET), "{request}");
        }
    }

    fn all_say(why: &str, requests: &[&str]) {
        for request in requests {
            assert_eq!(cannot(request, false).as_deref(), Some(why), "{request}");
        }
    }

    #[test]
    fn what_has_to_wait_is_seen() {
        all_say(
            WAITS,
            &[
                "shut down when the download is done",
                "When the film ends, please switch the computer off.",
                "once steam finishes updating put the pc to sleep",
                "mute everything if a meeting starts",
                "lock the screen as soon as i walk away",
                "After my backup is ready please power the machine down.",
                "restart it but not before my upload is done",
                "turn the volume down only when the ads play",
                "open firefox when i plug in my headphones",
                "let me know once the download is through",
                "mute the mic after the call",
                "brightness to 30 while on battery only",
                "use a different wallpaper when im at work",
            ],
        );
        all_say(
            REPEATS,
            &[
                "new wallpaper every hour",
                "every 20 mins tell me to look away from the screen",
                "remind me every monday to take out the bins",
                "go dark at sunset",
                "change the background hourly",
            ],
        );
        all_say(
            LATER,
            &["mute the sound at 10pm", "turn the music off in an hour", "half an hour from now turn the screen off"],
        );
    }

    #[test]
    fn an_exception_and_one_app_are_seen() {
        all_say(
            SPARES,
            &[
                "mute notifications except discord",
                "close everything but firefox",
                "minimize all windows except this one",
                "silence slack but not teams",
                "lower the music but keep the call loud",
            ],
        );
        all_say(
            ONE_SOUND,
            &[
                "mute discord only",
                "volume 65 for the game and 20 for discord",
                "turn firefox volume down",
                "turn steam's volume to 15",
                "mute anna",
                "mute this tab",
            ],
        );
        all_say(ONE_SENDER, &["turn off notifications from discord"]);
        all_say(ONE_APP, &["mouse faster only in cs"]);
    }

    #[test]
    fn what_is_elsewhere_is_seen() {
        all_say(
            SENDS,
            &[
                "text anna im running late",
                "send maya the slides",
                "share my screen in zoom",
                "cast this to the living room",
                "call my sister",
                "Please take a picture of the screen and send it to my son.",
            ],
        );
        all_say(SIGNS_IN, &["log me out of gmail", "sign me in to my bank"]);
        all_say(SENDS, &["tell sarah i will be there in ten", "Kindly let my neighbour know that the parcel has arrived."]);
        all_say(INSIDE, &["add milk to my shopping list"]);
        all_say(ACCOUNTS, &["delete my instagram account"]);
        all_say(BLOCKS, &["keep my kids off youtube"]);
        all_say(FILES, &["shrink this picture to 2 mb", "remove the password from this pdf"]);
        all_say(INSIDE, &["read this text out loud", "turn the volume to 50 and read me the news"]);
        all_say(BUYS, &["order a pizza"]);
        all_say(DOWNLOADS, &["download cs2"]);
        all_say(BLOCKS, &["block instagram for 2 hrs", "block ads"]);
        all_say(PLAYS, &["play some jazz", "put on some lofi", "like this song"]);
        all_say(RECORDS, &["record my voice"]);
        all_say(FILES, &["delete the pdfs in downloads", "save my document", "make a new folder called recipes"]);
        all_say(PRINTS, &["print this page", "scan the letter on the printer", "print my ticket, two copies"]);
        all_say(
            INSIDE,
            &["close this tab", "blur my background in zoom", "translate this pdf", "scroll down", "press enter"],
        );
        let device = |name: &str| Some(format!("Makase only works on this desktop. It cannot control the {name}."));
        assert_eq!(cannot("turn the fan down its so loud", false), device("fan"));
        assert_eq!(cannot("calm the fans down", false), device("fans"));
        assert_eq!(cannot("lights off in the living room", false), device("lights"));
        assert_eq!(cannot("switch the lights on", false), device("lights"));
        assert_eq!(cannot("turn vsync off", false).as_deref(), Some("Makase has nothing for \"vsync\"."));
        assert_eq!(cannot("turn on the torch", false).as_deref(), Some("Makase has nothing for \"torch\"."));
        assert_eq!(cannot("this screen is a torch", false), None);
        assert_eq!(cannot("quieter but not silent", false), None);
        assert_eq!(cannot("close everything but not spotify", false).as_deref(), Some(SPARES));
    }

    #[test]
    fn another_window_another_screen_and_a_password_are_seen() {
        all_say(OTHER_WINDOW, &["close the window on the left", "minimize the other window", "close the one on the right"]);
        all_say(OTHER_SCREEN, &["shut the left screen off", "turn off the second monitor"]);
        all_say(WHICH_APP, &["close the game", "quit the video"]);
        all_say(PASSWORDS, &["remove all my passwords from the browser"]);
        all_say(WAITS, &["lower the volume if it gets too loud"]);
        for request in [
            "close this window",
            "turn the laptop screen off",
            "move this window to the left",
            "change my password",
            "close the left sidebar in files",
        ] {
            assert_ne!(cannot(request, false).as_deref(), Some(OTHER_WINDOW), "{request}");
            assert_ne!(cannot(request, false).as_deref(), Some(OTHER_SCREEN), "{request}");
            assert_ne!(cannot(request, false).as_deref(), Some(PASSWORDS), "{request}");
        }
        assert!(only_forbids("whatever you do dont mute me"));
        assert!(!only_forbids("whatever you do dont mute me, just turn it down"));
        assert!(is_once_later("lock the screen in 20 minutes"));
        assert!(!is_once_later("lock the screen after 20 minutes"));
        assert!(not_on_linux("install photoshop").is_some() && not_on_linux("install gimp").is_none());
    }

    /// These can be done, or they say why and not when.
    #[test]
    fn a_reason_is_no_condition() {
        for request in [
            "turn on do not disturb when im in class pls",
            "pause the music while i take this call",
            "no popups while im presenting",
            "turn it up when you can",
            "mute it once more",
            "close this window if possible",
            "I have a call at 3pm, mute the sound",
            "the screen goes dark when i watch a film",
            "When I scroll, the page goes the wrong way.",
            "stop the screen from turning off every 5 minutes",
            "wifi keeps dropping every hour restart it",
            "mute please i have to take a call",
            "screenshot this area so i can send it to tom",
            "add firefox to the dock",
            "tell me what is playing",
            "open spotify whenever I log in",
            "launch obsidian every time the computer starts",
            "remind me to call mom at 6 when i get home",
            "remind me in 20 minutes to send the email",
            "ping me in 10 minutes",
            "in 25 minutes rwmind me to flip the steak",
            "super+m mutes discord",
            "mute everything",
            "mute the mic",
            "volume up but not too loud",
            "send this window to workspace 3",
            "open the camera",
            "turn on tablet mode",
            "text bigger",
            "play the next song",
            "play the music",
            "delete vlc from my computer",
            "scroll slower",
            "once again turn it up",
            "im in a call, no pings",
            "in 5 min say tea is ready",
            "change the theme but keep the wallpaper",
            "turn off the keyboard lights",
            "type what i say",
            "find my downloads folder",
            "call up the calculator",
            "turn up the tv show a bit",
            "close firefox its eating my fps",
            "log me out of the sesion",
            "scan this qr code",
            "record the screen with sound",
            "make the text bigger, i left my glasses in the kitchen",
            "log out of the computer",
            "save power",
        ] {
            assert_eq!(cannot(request, false), None, "{request}");
        }
        assert_eq!(cannot("use full power when plugged in", true), None);
    }

    #[test]
    fn a_key_in_a_game_is_no_key_of_the_desktop() {
        assert!(is_key_of_a_program("remap w to jump in minecraft"));
        for request in ["super+m mutes the sound", "super+b opens youtube in firefox", "make caps lock escape in every app"] {
            assert!(!is_key_of_a_program(request), "{request}");
        }
    }

    #[test]
    fn a_request_that_only_forbids_is_told_from_one_with_an_order() {
        for request in ["dont mute me", "please don't restart", "do not close this window", "Never mute the sound"] {
            assert!(only_forbids(request), "{request}");
        }
        for request in ["dont close firefox, i need it", "don't turn it off, i'm still reading"] {
            assert!(only_forbids(request), "{request}");
        }
        for request in ["dont mute me just turn it down", "don't close it, minimize it", "do not disturb", "mute it"] {
            assert!(!only_forbids(request), "{request}");
        }
    }

    #[test]
    fn one_screen_one_workspace_and_another_day_are_seen() {
        all_say(
            ONE_SCREEN,
            &[
                "make the gaps bigger on the left monitor only",
                "rounded corners just on the laptop display",
                "another wallpaper on my second screen",
                "set a different theme for each monitor",
                "hide the bar only on the tv",
                "i want a different wallpaper on the tv",
                "can the big monitor have square corners",
            ],
        );
        all_say(ONE_WORKSPACE, &["no animations on workspace 3", "turn off the gaps on this workspace only"]);
        all_say(ONE_APP, &["transparent windows but only the terminal"]);
        all_say(
            LATER,
            &[
                "switch to the light theme tomorrow",
                "on monday change my wallpaper",
                "turn the volume down at 11 in the evening",
                "lock the computer at half past six",
                "restart the computer tonight at 3",
                "turn off bluetooth in the evening",
            ],
        );
        for request in [
            "gaps off on all monitors",
            "the gaps on my big monitor look silly, remove them",
            "move this window to the left monitor",
            "turn off the gaps on my laptop screen",
            "put the wallpaper on every screen",
            "move the bar to the top",
            "bigger text on my screen",
            "i have an exam tomorrow, turn on do not disturb",
            "keep the screen awake until tomorrow",
            "change the font on my desktop",
            "turn on the night light for tonight",
        ] {
            assert_eq!(cannot(request, false), None, "{request}");
        }
    }

    #[test]
    fn a_picture_a_document_and_a_command_are_seen() {
        all_say(
            EDITS,
            &[
                "make this photo black and white",
                "take the red eyes out of this photo",
                "put more brightness in this photo",
                "remove the background from this image",
                "make the title of this slide bigger",
                "change the font of this document to arial",
                "sort this column from a to z",
            ],
        );
        all_say(
            RUNS,
            &[
                "git commit everything and push",
                "pull the latest changes from main",
                "run the tests again",
                "restart my docker containers",
                "kill the process on port 8080",
                "install the dependencies of this project",
                "open a pull request",
            ],
        );
        for request in [
            "make this picture my wallpaper",
            "set the wallpaper to that pic of my dog",
            "take a picture of the screen",
            "make photo of the screen",
            "turn the image into text",
            "make the video full screen",
            "put this document on the other monitor",
            "install docker",
            "install python",
            "run a speed test",
            "push this window to the left",
            "pull up the calendar",
            "open the terminal and run htop",
            "convert this video to mp4",
            "make the font bold",
        ] {
            assert_eq!(cannot(request, false), None, "{request}");
            assert_eq!(surely_cannot(request), None, "{request}");
        }
        assert!(surely_cannot("rounded corners just on the laptop display").is_some());
        assert!(surely_cannot("remind me to run the tests").is_none());
        assert_eq!(surely_cannot("put on some lofi"), Some(PLAYS));
    }

    /// The word is for a part of the wish and not for something to wait for.
    #[test]
    fn a_name_for_the_thing_is_no_condition() {
        for request in [
            "turn off the animation when a window opens",
            "no effect when i switch workspaces",
            "use fira code if it is installed",
            "switch to gruvbox if you have it",
            "charge the battery only until 80",
            "block the screen, i am leaving",
        ] {
            assert_eq!(cannot(request, false), None, "{request}");
        }
        all_say(WAITS, &["turn off animations when the battery is low"]);
    }

    #[test]
    fn a_request_for_nothing_is_told_from_one_with_an_order() {
        for request in [
            "no need to restart",
            "you dont have to turn off the wifi, its fine",
            "don't bother closing the window",
            "dont touch my windows",
            "do not change the wallpaper, my wife likes it",
            "leave the brightness as it is",
            "leave my wallpaper alone please",
            "keep the font like it is now",
        ] {
            assert!(wants_nothing(request), "{request}");
        }
        for request in [
            "no need to lock it, just turn the screen off",
            "i dont need to see the clock",
            "no need for the dock, hide it",
            "leave me alone for 30 minutes",
            "leave full screen",
            "keep this window on top",
            "keep the screen on",
            "change the theme but leave the wallpaper as it is",
        ] {
            assert!(!wants_nothing(request), "{request}");
        }
    }

    #[test]
    fn what_stays_as_it_is_on_this_computer_is_seen() {
        all_say(LOCKS, &["lock the dock", "lock the keyboard so the kid can play"]);
        all_say(
            ARRANGES,
            &[
                "swap the two screens",
                "put the external screen above the laptop",
                "put my second monitor on the left of the laptop",
            ],
        );
        all_say(WORKSPACES, &["delete this workspace", "remove workspace 3"]);
        all_say(KEYBOARD, &["turn off the keyboard", "disable the internal keyboard"]);
        all_say(ONE_SIDE, &["play sound on the left ear only", "no sound from the left speaker"]);
        all_say(LATER, &["shut down at 11", "lock the screen at eight"]);
        assert!(cannot("turn off bluetooth on my phone", false).is_some_and(|why| why.ends_with("the phone.")));
        for request in [
            "lock the screen",
            "lock it",
            "lock the scren please",
            "move this window to the left screen",
            "move everything to the other screen",
            "put this on the other screen",
            "put the bar on the left",
            "move the dock to the right of the screen",
            "turn off the keyboard light",
            "swap the windows",
            "go to another workspace",
            "volume at 11",
            "turn the sound on at 20",
            "play the sound on my phone speaker",
        ] {
            assert_eq!(cannot(request, false), None, "{request}");
        }
    }

    #[test]
    fn a_condition_has_more_forms_than_when() {
        all_say(
            WAITS,
            &[
                "close everything when i have fallen asleep",
                "once ive gone to bed shut it down",
                "the upload is finished then turn the computer off",
                "start recording as soon as you hear me play",
                "if im still in a call at 5 mute the sound",
            ],
        );
        for request in [
            "turn on do not disturb when i have a call",
            "if im not mistaken the wifi is off, turn it on",
            "tell me if im online",
            "turn it up as soon as you can",
            "im done then lock the screen",
        ] {
            assert_ne!(cannot(request, false).as_deref(), Some(WAITS), "{request}");
        }
        assert_eq!(surely_cannot("if the battery gets low dim the screen"), Some(WAITS));
    }

    #[test]
    fn one_of_several_people_has_no_sound_of_its_own() {
        all_say(
            ONE_SOUND,
            &[
                "mute everyone else on the call",
                "mute that one annoying guy in the call",
                "mute the family group",
                "turn the volume down for the other players",
                "turn down the loud woman in the meeting",
            ],
        );
        all_say(SPARES, &["sound off but not the alarm", "sound off but keep the alarm", "mute the sound except my timer"]);
        for request in [
            "mute the sound, everyone is asleep",
            "mute the music, i have a person on the phone",
            "quieter but not silent",
            "open zoom, sound on the headphones",
            "set an alarm but not too loud",
        ] {
            assert_eq!(cannot(request, false), None, "{request}");
        }
    }

    #[test]
    fn a_choice_of_windows_and_a_search_for_files_are_seen() {
        all_say(
            SOME_WINDOWS,
            &[
                "close every window that i havent used since yesterday",
                "close all the windows i opened today",
                "quit the apps that use the most memory",
                "minimize the windows im not using",
                "close windows older than an hour",
                "close the oldest window",
            ],
        );
        all_say(WHICH_APP, &["close the window thats frozen", "close the window with the recipe"]);
        all_say(SPARES, &["close everything that isnt firefox"]);
        // What stays as it is has nothing to do with the order.
        for request in [
            "mute the sound but not the mic",
            "mute my mic but keep the sound on",
            "turn off the wifi but not bluetooth",
            "close spotify but not firefox",
        ] {
            assert_ne!(cannot(request, false).as_deref(), Some(SPARES), "{request}");
        }
        assert!(!outweighs(WAITS, "open.search", true) && outweighs(WAITS, "sound.mute", true));
        all_say(
            NO_SEARCH,
            &[
                "find files with contract in the name",
                "search for files bigger than 1 gb",
                "search my computer for the tax return",
                "find all photos of the dog",
            ],
        );
        all_say(CLEANS, &["free up some space", "get rid of the junk on this computer"]);
        all_say(REOPENS, &["put back the window i just closed"]);
        let none = [
            "close everything im done for today",
            "close all windows i want to start over",
            "close every window i have open",
            "close all windows i dont need them anymore",
            "close everything thats open",
            "close this window its empty",
            "find a pdf reader",
            "find a pdf of the manual for my dishwasher",
            "find pictures of otters",
            "search the web for file managers",
            "find my files",
            "free up the left side",
            "make some space between the windows",
            "i closed firefox by accident bring it back",
            "open the link i copied",
        ];
        for request in none {
            assert_eq!(cannot(request, false), None, "{request}");
        }
    }

    #[test]
    fn what_is_soon_is_no_time_for_the_order() {
        for request in [
            "zoom call in 5 min, open zoom",
            "class starts at 9, open the browser",
            "lunch in 10 minutes, lock the screen",
        ] {
            assert_eq!(cannot(request, false), None, "{request}");
        }
        assert_eq!(without_what_is_soon("zoom call in 5 min, open zoom"), Some("open zoom"));
        assert_eq!(without_what_is_soon("volume down, open zoom"), None);
        all_say(LATER, &["in 10 minutes mute the sound", "tonight at 9 shut down"]);
        all_say(
            WAITS,
            &[
                "lock the screen the moment i walk away",
                "if nobody uses it turn the screen off",
                "remind me to take my tablets when i get home",
            ],
        );
        for request in [
            "when does my meeting start",
            "remind me when its 5",
            "im on the phone dont play anything",
            "at the moment the wifi is slow restart it",
            "12 nm in foot pounds",
        ] {
            assert_eq!(cannot(request, false), None, "{request}");
        }
    }

    #[test]
    fn what_forbids_may_have_a_word_in_front() {
        for request in ["no dont mute it", "im not done yet dont close firefox", "its late dont lock the screen"] {
            assert!(only_forbids(request), "{request}");
        }
        for request in ["no dont turn it off turn it down", "im in a call dont let me sleep through it mute everything"] {
            assert!(!only_forbids(request), "{request}");
        }
    }

    #[test]
    fn work_elsewhere_has_its_verb_in_front_or_behind() {
        all_say(
            SENDS,
            &[
                "take a screenshot and to my sister send it",
                "put this video on my instagram",
                "forward this mail to my landlord",
            ],
        );
        all_say(NOTES, &["write down: locker code changed", "note down that the milk is off", "note: ring the plumber back"]);
        all_say(
            INSIDE,
            &[
                "save my project first",
                "highlight this line",
                "put a footnote after the second paragraph",
                "like the first video",
                "go back one page",
                "open the third link",
                "hang up",
                "copy this paragraph into the mail",
            ],
        );
        all_say(FILES, &["remove last years invoices from the desktop"]);
        all_say(DRIVES, &["wipe the usb stick", "eject the usb drive"]);
        all_say(BUYS, &["buy the audio interface in my basket"]);
        all_say(RESTARTS, &["restart firefox", "relaunch steam"]);
        assert!(cannot("volume down and the phone also on silent", false).is_some_and(|why| why.ends_with("the phone.")));
        for request in [
            "this window to workspace 2 send",
            "email on the left and calendar on the right",
            "close this box",
            "change the picture at the back to something else",
            "screenshot a part of the screen, i want the eq curve",
            "restart the audio",
            "remove the gaps from the desktop",
        ] {
            assert_eq!(cannot(request, false), None, "{request}");
        }
    }

    #[test]
    fn what_belongs_to_another_program_has_a_reason_that_fits() {
        all_say(
            INSIDE,
            &[
                "mark all my mail as read",
                "open my email and delete all the advertising",
                "push my 3pm to 4pm",
                "delete the last paragraph",
                "rename the second sheet to april",
                "add up the last column",
                "sum column c in the spreadsheet",
                "put page numbers in the report",
                "add this song to my gym playlist",
                "set my slack status to away",
                "delete my search history",
                "take him out of my address book",
                "check the spelling in this letter",
                "close all the tabs except the first one",
                "make the vocals louder in the mix",
                "read my new mail and tell me if the bank has written",
            ],
        );
        all_say(CALENDAR, &["move the meeting with tom to friday"]);
        all_say(SENDS, &["reply to anna that im late", "turn the volume up and ask in the chat if they can hear me"]);
        all_say(ACCOUNTS, &["change my steam password", "change my password on the school website"]);
        all_say(FILES, &["delete all the old bills from last year"]);
        all_say(PLAYS, &["play something calm by nils frahm", "play the third song again"]);
        all_say(PLAYS, &["play the last album by radiohead"]);
        all_say(INSIDE, &["change the language of this page"]);
        all_say(WAITS, &["when i put my headphones in turn the volume down"]);
        all_say(ONE_SOUND, &["give discord its own volume"]);
        assert!(cannot("switch the coffee machine on", false).is_some_and(|why| why.ends_with("the coffee machine.")));
        all_say(AUTOSTART, &["stop teams from starting when i turn the computer on"]);
        all_say(BLOCKS, &["dont let the kids use youtube"]);
        all_say(SOUNDS, &["change the startup sound", "change the sound when a message comes in"]);
        all_say(ICONS, &["put a shortcut to my bank on the desktop", "put a clock on my desktop"]);
        all_say(LID, &["shut the lid without it going to sleep"]);
        all_say(OTHER_WINDOW, &["close the one behind this", "close the window on workspace 4"]);
        all_say(ONE_SENDER, &["never show me notifications from teams again"]);
        all_say(ONE_SOUND, &["only mute discord, not the rest"]);
        all_say(ONE_SCREEN, &["turn the brightness of the second monitor down", "dim the left monitor a bit"]);
        all_say(ONE_APP, &["make the letters in this window only bigger"]);
        all_say(WAITS, &["when the battery hits 20 percent warn me"]);
        for request in [
            "on a call in two minutes, mute the speakers",
            "do not disturb until the meeting is over at 3",
            "if i start at 7 tonight and do 9 hours when do i finish",
            "i want to sign in with my finger",
            "leave the wifi alone, just asking if it works",
            "please leave the messages on",
            "the left speaker crackles",
            "lock it, back in a sec",
            "move the meeting window to workspace 3",
            "put my mail on the left",
            "clear my email notifications",
            "remove the mail app from the dock",
            "add a shortcut for the browser",
            "change the sound output to my headphones",
            "clear the clipboard history",
            "dont let the screen sleep",
            "copy the text out of this picture",
            "change my password",
            "make the sound louder",
            "play something",
            "move this to workspace 4",
        ] {
            assert_eq!(cannot(request, false), None, "{request}");
        }
        assert!(wants_nothing("leave the brightness, i was only asking if it can go higher"));
        assert!(is_once_later("if i am not back in ten minutes, lock the screen"));
        assert!(wants_nothing("leave the music alone, dont pause it") && wants_nothing("leave the wifi alone, just asking if it works"));
        assert_eq!(cannot("tell me if the mic is muted", false), None);
        assert!(!names_a_time("bring the window with the council minutes to the front"));
        assert!(names_a_time("tell me in an hour") && names_a_time("back in a minute"));
    }
}

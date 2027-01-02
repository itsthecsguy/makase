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

const WAITS: &str = "Makase acts right away. It cannot wait for something to happen first.";
const REPEATS: &str = "Makase does a thing once, right away. It cannot repeat it or keep to a schedule.";
const SET: &str = "Makase did not read how to change the reminder. Type for example: add 5 minutes to the timer, move the reminder to 6pm, or cancel the timer";
const LATER: &str = "Makase can remind you later, but it cannot do this at a later time.";
const SPARES: &str = "Makase cannot make an exception. It can only do that for everything.";
const ONE_SOUND: &str = "Makase changes the sound of the whole computer. It cannot do that for one app or one person.";
const ONE_SENDER: &str = "Makase can turn all notifications off, but not those of one app or one person.";
const ONE_APP: &str = "Makase changes this for the whole desktop. It cannot do that for one app alone.";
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
const PLAYS: &str = "Makase can pause the music and go on with it, but it cannot pick what plays.";
pub const INSIDE: &str = "Makase cannot work inside another app or on a page. It changes the desktop around it.";
const CALENDAR: &str = "Makase cannot read or change a calendar.";
const RECORDS: &str = "Makase records the screen. It cannot record sound alone.";
const FILES: &str = "Makase opens files and folders, but it cannot change, move or print them.";

/// Words in front of an order.
const POLITE: &str =
    "please pls plz can could would will you kindly just now then and also so but ok okay hey hi hello yo makase i id want to need lets let us be good thanks maybe yes";

/// Times that come again, and the ones a request can name for later.
const SPANS: &str = "second sec minute min hour hr day night morning evening afternoon noon week weekday weekend month monday tuesday wednesday thursday friday saturday sunday";

/// What is at home or on a desk and is no part of a desktop.
const DEVICES: &str =
    "tv telly television fan heating heater heat radiator thermostat lamp oven kettle microwave fridge dishwasher doorbell door blinds curtains ac aircon phone tablet ipad \
     iphone watch printer scanner controller gamepad joystick console xbox playstation ps5 camera webcam router modem car alexa vacuum hoover projector beamer";

/// Rooms have lights of their own.
const ROOMS: &str = "kitchen bedroom bathroom garage garden hallway basement attic office living porch balcony";

/// Things in other programs, games and the machine that nothing here changes.
const ABSENT: &str =
    "vsync dlss fsr ray raytracing fps framerate fov hyperthreading overclock overclocking undervolt undervolting bios uefi rgb led polling bass treble equalizer equaliser eq subtitle \
     caption hotspot tethering telemetry registry antivirus firewall widget adblock ping latency playlist spelling crosshair autocorrect spellcheck";

/// Names for what can be mute, and the words around them.
const HEARD: &str = "sound audio volume speaker loudspeaker music song track tune mic microphone me myself it this that them everything all computer laptop pc machine system desktop notification notif \
     ping alert popup headphone headset earbud output input noise beep video movie film podcast thing stuff whole lot now again here entire so my mine media player one * everyone dnd quiet";

/// Words that ask for a reminder.
const REMINDS: &str = "remind reminder timer alarm wake nudge countdown poke beep shout yell buzz";

/// How a part starts that says how something is or why.
const TOLD: &str = "the my this that it its there theres he she they we im ive i id youre people nobody somebody someone because since cause cuz as otherwise before";

pub(super) fn is_one(word: &str, list: &str) -> bool {
    list.split_whitespace().any(|one| one == word || word.strip_suffix('s') == Some(one))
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
    is_one(word, "noon midnight") || is_hour && (bare.len() < word.len() || bare.contains(':') || is_one(next, "am pm oclock tonight tomorrow"))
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
        const TELLS: &str = "the my this that it its these those there a an he she they we im ive when if once whenever because since whats why how what is are does do did have";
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
        const ORDERS: &str = "turn switch make set mute unmute lower raise pause play stop start open close show hide lock put dim shut restart move change go launch bring take tell remind notify ping power suspend";
        (at + 2..self.all.len()).any(|at| is_one(self.at(at), ORDERS) && !is_one(self.before(at), "i to you we they it and or"))
    }

    /// Whether the request stops something or wants it to stay away. "Stop the
    /// screen from locking every 5 minutes" is no schedule.
    fn stops(&self) -> bool {
        self.starts().iter().any(|(start, _)| is_one(self.at(*start), "stop dont never prevent avoid keep"))
    }

    /// A condition or an event to wait for.
    fn waits(&self) -> bool {
        let found = (0..self.all.len()).find(|at| self.waits_at(*at) && !self.starts_up(*at));
        found.is_some_and(|at| self.is_ordered(at))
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

    fn waits_at(&self, at: usize) -> bool {
        // What somebody does at a moment, and not for a while: "when I open Steam".
        const EVENTS: &str = "plug unplug open dock undock walk leave close connect disconnect start get come finish press hold switch launch stop click arrive step hit tap go \
             quit exit join pick";
        const STATES: &str = "battery plugged charging away home work back gone done monitor docked";
        const SUBJECTS: &str = "the my this that it its a an he she they we someone somebody anyone anybody everyone nobody people no there all any your our i";
        let (word, next, after) = (self.at(at), self.at(at + 1), self.at(at + 2));
        let before = self.before(at);
        let is_mine = || match next {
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
        match word {
            "when" | "once" if is_mine() => true,
            "when" if next == "on" => after == "battery",
            "when" => !is_mild && !is_why() && !(is_one(before, "since know until till") && !self.has("let")),
            "once" => !is_mild && !is_one(next, "again more") && (is_one(next, SUBJECTS) || self.all.len() > at + 2 && !is_one(before, "at just only all for")),
            "whenever" => !is_one(next, "you possible convenient") && !next.is_empty(),
            "if" => {
                let asks = is_one(before, "see check know tell wonder as even ask what");
                is_mine()
                    || next == "it" && is_one(after, "gets goes becomes starts stops turns")
                    || !asks && (next == "i" || !is_mild && !is_why()) && !(next == "that" && is_one(after, "is works helps makes")) && !(next == "theres" && after == "a")
            }
            "while" => next == "on" && after == "battery",
            "unless" => true,
            "only" | "not" if is_one(next, "when while if during once after until till before b4") => true,
            "every" | "each" if next == "time" => true,
            "soon" => before == "as" && next == "as" && !is_one(after, "possible you"),
            "end" => before == "the" && next == "of" && self.at(at.saturating_sub(2)) == "at",
            "after" => {
                let is_one_song = is_one(before, "one song track look right") || is_one(next, "this it") && is_one(after, "one and");
                !is_one_song && !after.is_empty() && is_one(next, "the this my a it each every i we he she they someone somebody") && !is_clock(next, after)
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
            word => AGAIN.split(' ').any(|one| one == word),
        };
        let found = (0..self.all.len()).find(|at| again(*at));
        !self.stops() && found.is_some_and(|at| self.is_ordered(at))
    }

    /// A time of day or a length of time to wait, where nobody asks for a reminder.
    fn is_for_later(&self) -> bool {
        let later = |at: usize| match self.at(at) {
            "from" if self.at(at + 1) == "now" => (at.saturating_sub(3)..at).any(|at| is_one(self.at(at), "minute min hour hr second sec")),
            "at" | "after" | "by" | "from" => is_clock(self.at(at + 1), self.at(at + 2)),
            "in" => {
                // "Show the time in 12 hour format" is about the clock itself.
                let far = (at + 2..at + 5).find(|&at| is_one(self.at(at), "minute min hour hr second sec day") && !is_one(self.at(at + 1), "format clock style time notation"));
                is_count(self.at(at + 1)) && far.is_some_and(|far| (at + 2..far).all(|at| is_count(self.at(at)) || is_one(self.at(at), "of and hour minute")))
            }
            _ => false,
        };
        // The part with the time has the order, too: "I have a call at 3pm, mute it".
        let is_order = |at: usize| {
            self.starts().iter().any(|(start, end)| {
                let told = is_one(self.at(*start), "the my this that it its there he she they we im ive") || self.all[..*start].last().is_some_and(|word| word == "i");
                (*start..*end).contains(&at) && !told
            })
        };
        (0..self.all.len()).any(|at| later(at) && is_order(at))
    }

    fn spares(&self) -> bool {
        (0..self.all.len()).any(|at| {
            let (before, next) = (self.before(at), self.at(at + 1));
            match self.at(at) {
                "except" | "excluding" | "besides" => !next.is_empty(),
                "apart" | "aside" => next == "from",
                "other" => next == "than",
                "but" => {
                    let not = next == "not" && !is_one(self.at(at + 2), "off all too completely fully that so b4 before until till entirely quite");
                    let all = (at.saturating_sub(4)..at).any(|at| is_one(self.at(at), "everything everyone everybody all anything every any"));
                    let names = !is_one(next, "i im its it dont please keep make turn not then also only if leave") && self.all.len() <= at + 4;
                    let lets = next == "let" && (at + 2..self.all.len()).any(|at| is_one(self.at(at), "through in ring call"));
                    let keeps = next == "keep" && (at + 3..at + 6).any(|at| is_one(self.at(at), "loud on up unmuted playing going open"));
                    not || keeps || all && names || before == "anything" || lets
                }
                _ => false,
            }
        })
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
            .map(|(start, _)| start)
            .filter(move |at| self.before(*at) != "i" && list.split_whitespace().any(|one| one == self.at(*at)))
    }

    /// One app or one person, for what goes for the whole computer.
    fn is_for_one(&self) -> Option<&'static str> {
        let whole = |word: &str| is_one(word, HEARD) || request::is_slip(word, &["sound", "audio", "volume", "speakers", "music", "microphone", "notifications", "everything"]);
        let mutes = self.verbs("mute unmute silence").any(|at| {
            let object = self.object(at);
            let named = object.clone().any(|at| whole(self.at(at)));
            !object.is_empty() && !named || object.into_iter().any(|at| self.is_app(at) || is_one(self.at(at), "tab"))
        });
        let near = |at: usize, list: &str| (at.saturating_sub(1)..at + 2).any(|at| is_one(self.at(at), list));
        let (apps, notes): (Vec<usize>, _) = ((0..self.all.len()).filter(|at| self.is_app(*at)).collect(), "notification notif popup alert");
        let of_app = |list: &str| {
            apps.iter().any(|at| {
                let back = at.saturating_sub(3);
                near(*at, list) || (back..*at).any(|from| is_one(self.at(from), list) && (from + 1..*at).any(|at| is_one(self.at(at), "of for from in on")))
            })
        };
        if of_app(notes) && self.has("mute silence stop hide disable block off turn no") {
            return Some(ONE_SENDER);
        }
        let turns = || {
            self.verbs("turn make lower raise crank set").any(|verb| {
                let goes = self.has("down up quieter louder softer quiet loud") || is_one(self.at(verb), "lower raise");
                goes && self.object(verb).next().is_some_and(|at| self.is_app(at))
            })
        };
        let apart = || {
            let volume = self.has("volume vol sound audio louder quieter");
            volume && apps.iter().any(|at| is_one(self.before(*at), "the for of in") && self.has("volume vol"))
        };
        // "Edge is too loud, turn just that down."
        let only_that = (1..self.all.len()).any(|at| is_one(self.at(at), "that this") && is_one(self.before(at), "only just"));
        let only = !apps.is_empty() && only_that && self.has("loud quiet volume");
        if mutes || only || of_app("volume vol sound audio") || turns() || apart() {
            return Some(ONE_SOUND);
        }
        // "Mouse faster only in cs" and "change the font just in vs code".
        let alone = (0..self.all.len()).any(|at| {
            is_one(self.at(at), "only just") && is_one(self.at(at + 1), "in for inside") && !self.at(at + 2).is_empty() && !is_one(self.at(at + 2), "a now this case me")
        });
        alone.then_some(ONE_APP)
    }

    fn device(&self) -> Option<String> {
        let verbs = self.verbs("turn switch power lock unlock open close shut start stop make set dim mute charge lower raise crank max enable disable run speed slow quiet reboot restart find mirror");
        let mut found = verbs.filter_map(|verb| {
            self.object(verb)
                .find(|at| is_one(self.at(*at), DEVICES) && !is_one(self.at(at + 1), "mode app setting layout show series"))
                .map(|at| (verb, at))
        });
        // A camera app and a phone app can be opened.
        if let Some((_, at)) = found.find(|(verb, at)| !(self.at(*verb) == "open" && is_one(self.at(*at), "camera phone webcam printer scanner"))) {
            return Some(self.at(at).into());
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
        if in_room && self.has("temperature") {
            return Some("heating".into());
        }
        (in_room && self.has("light lamp") || all_lights()).then(|| "lights".into())
    }

    /// Work in another program, an account or a file.
    fn is_elsewhere(&self) -> Option<&'static str> {
        const PLACES: &str = "window workspace monitor screen display sound audio output music desktop notification bar dock left right over other next back";
        let first = |list: &str| self.verbs(list).next();
        let names = |verb: usize, list: &str| self.object(verb).any(|at| is_one(self.at(at), list));
        let bare = |verb: usize| self.object(verb).is_empty();
        let any = |list: &str, verb: usize| (verb..self.all.len()).any(|at| self.part[at] == self.part[verb] && is_one(self.at(at), list));
        let end = self.all.len();
        if let Some(verb) = first("log sign") {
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
        if tells || lets || first("email message").is_some_and(|verb| any("to", verb)) {
            return Some(SENDS);
        }
        // "Call up the calculator" opens it.
        let calls_up = |verb: &usize| !(self.at(*verb) == "call" && self.at(verb + 1) == "up");
        if let Some(verb) = first("text email message ring call phone reply tweet invite facetime dm answer").filter(calls_up) {
            // "Text bigger" and "text size 12" are about the letters.
            let is_text = self.at(verb) == "text" && is_one(self.at(verb + 1), "size bigger smaller larger too a much scale scaling color colour is way");
            if !bare(verb) && !is_text && self.at(verb + 1) != "to" {
                return Some(SENDS);
            }
        }
        if let Some(verb) = first("send post mail share stream cast broadcast upload") {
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
        // "Type what I say" is for the dictation.
        let dictates = self.has("say speak talk dictate dictation");
        if first("write type press").is_some_and(|verb| !bare(verb)) && !dictates || first("translate summarize summarise proofread draw").is_some() {
            return Some(INSIDE);
        }
        if first("delete cancel close change switch create remove add pay").is_some_and(|verb| names(verb, "account subscription bill")) {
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
        if first("buy order book purchase").is_some_and(|verb| !bare(verb) && !names(verb, PLACES)) {
            return Some(BUYS);
        }
        if first("download torrent").is_some_and(|verb| self.object(verb).all(|at| !self.is_app(at)) && !bare(verb) && !self.has("folder theme background wallpaper")) {
            return Some(DOWNLOADS);
        }
        let is_kept_off = first("keep").is_some_and(|verb| (verb + 2..end).any(|at| self.at(at) == "off" && self.is_app(at + 1)));
        if is_kept_off {
            return Some(BLOCKS);
        }
        if first("block unblock").is_some_and(|verb| !bare(verb) && !names(verb, "notification notif popup alert sound touchpad everything all")) {
            return Some(BLOCKS);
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
        if resizes || from_a_file {
            return Some(FILES);
        }
        // "Add milk to my shopping list". The dock and the keys are no such list.
        if let Some(verb) = first("add") {
            let to = (verb + 1..end).find(|at| self.at(*at) == "to");
            if to.is_some_and(|to| to + 1 < end && (self.all[to..].contains(&"calendar".to_string()) || names_nothing(&self.all[to + 1..].join(" ")))) {
                return Some(INSIDE);
            }
        }
        if first("delete rename zip unzip attach print edit backup format eject duplicate encrypt recover scan crop erase correct").is_some_and(paper)
            || first("back").is_some_and(|verb| self.at(verb + 1) == "up" && verb + 2 < end)
            || first("make create new").is_some_and(|verb| names(verb, "folder file document"))
            || first("save move copy back remove convert find sort merge")
                .is_some_and(|verb| names(verb, "file document pdf photo photograph duplicate essay homework letter download usb drive") && paper(verb))
        {
            return Some(FILES);
        }
        const IN_APPS: &str = "mark unsubscribe join leave accept decline skip bookmark reopen scroll read fill close find highlight archive star";
        let scrolls = |verb: usize| self.at(verb) != "scroll" || is_one(self.at(verb + 1), "down up to back");
        let parts = |verb: usize| {
            self.object(verb).any(|at| {
                is_one(
                    self.at(at),
                    "tab page article email newsletter message channel lobby comment form request ad meeting call chat paragraph document map button box",
                )
            })
        };
        if first("scroll click fill submit unsubscribe bookmark refresh")
            .is_some_and(|verb| scrolls(verb) && !self.has("touchpad mouse trackpad key wheel speed direction natural") && !(self.at(verb) == "refresh" && self.has("rate")))
            || first(IN_APPS).is_some_and(parts)
            || (0..end).any(|at| {
                is_one(self.at(at), "tab") && is_one(self.before(at), "this the that all last next first second browser other old every") && !self.has("key press super ctrl alt")
            })
        {
            return Some(INSIDE);
        }
        if first("record").is_some_and(|verb| any("voice sound audio microphone mic song music myself", verb) && !any("screen with", verb)) {
            return Some(RECORDS);
        }
        // "Blur my background in Zoom". A page can be opened in Firefox.
        let in_app = (1..end).any(|at| is_one(self.at(at), "in inside") && self.is_app(at + 1) && !self.has("mic microphone"));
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
        let is_absent = |at: &usize| is_one(self.at(*at), ABSENT) && self.at(*at) != "pings" && self.at(at + 1) != "me" && !is_why(*at);
        (0..self.all.len()).find(is_absent).map(|at| self.at(at))
    }
}

/// What the request asks for that Makase cannot do, in one sentence. `timed` is
/// for a plan that is about a time or a condition itself, such as the minutes
/// until the screen locks.
pub fn cannot(request: &str, timed: bool) -> Option<String> {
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
    if words.all.is_empty() || keys() {
        return None;
    }
    if changes_a_reminder(&said.words) {
        return Some(SET.into());
    }
    if !timed && words.waits() {
        return Some(WAITS.into());
    }
    if !timed && words.repeats() {
        return Some(REPEATS.into());
    }
    if reminds.is_some() {
        return None;
    }
    if words.spares() {
        return Some(SPARES.into());
    }
    if let Some(why) = words.is_for_one() {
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
    if let Some(why) = words.is_elsewhere() {
        return Some(why.into());
    }
    if let Some(word) = words.absent() {
        return Some(format!("Makase has nothing for \"{word}\"."));
    }
    (!timed && words.is_for_later() && !words.has("tell ping know say poke beep")).then(|| LATER.into())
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
/// down" has an order of its own.
pub fn only_forbids(request: &str) -> bool {
    let said = Said::new(request);
    let words = Words {
        all: &said.words,
        part: &said.part,
    };
    let starts = words.starts();
    let forbids = |at: usize| is_one(words.at(at), "dont never") || words.at(at) == "do" && words.at(at + 1) == "not" && words.at(at + 2) != "disturb";
    // "Whatever you do, don't mute me".
    let lead = request.to_lowercase().starts_with("whatever you do").then_some(3);
    let first = |start: usize| lead.map_or(start, |end| (end..said.words.len()).next().unwrap_or(start));
    matches!(starts[..], [(start, _)] | [(start, _), (_, _)] if (starts.len() == 1 || lead.is_some()) && forbids(first(start)) && !words.order_behind(first(start) + 1))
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
    let is_time = |word: &String| {
        word.starts_with(|c: char| c.is_ascii_digit())
            || word != "a" && word != "an" && is_count(word)
            || is_one(word, SPANS)
            || is_one(word, "noon midnight tonight tomorrow lunch quarter dozen")
            || is_one(word, REMINDS)
            || request::is_slip(word, &["remind", "reminder", "minutes", "minute", "hour", "timer", "alarm"])
    };
    Said::new(request).words.iter().any(is_time)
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
        all_say(BUYS, &["order a pizza"]);
        all_say(DOWNLOADS, &["download cs2"]);
        all_say(BLOCKS, &["block instagram for 2 hrs", "block ads"]);
        all_say(PLAYS, &["play some jazz", "like this song"]);
        all_say(RECORDS, &["record my voice"]);
        all_say(
            FILES,
            &["delete the pdfs in downloads", "print this page", "save my document", "make a new folder called recipes"],
        );
        all_say(
            INSIDE,
            &["close this tab", "blur my background in zoom", "translate this pdf", "scroll down", "press enter"],
        );
        let device = |name: &str| Some(format!("Makase only works on this desktop. It cannot control the {name}."));
        assert_eq!(cannot("turn the fan down its so loud", false), device("fan"));
        assert_eq!(cannot("lights off in the living room", false), device("lights"));
        assert_eq!(cannot("switch the lights on", false), device("lights"));
        assert_eq!(cannot("turn vsync off", false).as_deref(), Some("Makase has nothing for \"vsync\"."));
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
            "remind me to call mom when i get home",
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
        for request in ["dont mute me just turn it down", "don't close it, minimize it", "do not disturb", "mute it"] {
            assert!(!only_forbids(request), "{request}");
        }
    }
}

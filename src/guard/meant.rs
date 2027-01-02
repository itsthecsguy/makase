//! Requests whose words fit a card or a plan that they do not ask for. "Scrap
//! the dentist reminder" became a new reminder, "we were so close" closed the
//! window, and "mute it, no leave it" muted.
//!
//! Each of these is about a kind of sentence and not about one. What is found
//! here gets a sentence or is put into the words that were meant.

use super::{has, one_of, pair, words, Words, POLITE, TURN};
use crate::action::Action;
use crate::cover;

pub const ONE_REMINDER: &str =
    "Makase did not find out which reminder you mean. Say its name or its time, for example: cancel the pasta timer. To see them, type: show the reminders";
pub const OTHER_PEOPLE: &str = "Makase changes the sound of this computer. It cannot mute other people in a call.";
pub const OLD_RECORDING: &str = "Makase can start a recording of the screen. It cannot pick one that is there already. For the folder, type: open my videos";
pub const NO_CAMERA: &str = "Makase can take a picture of the screen, and none with the camera. For the camera, type: open the camera";
pub const NOT_YOU: &str = "Makase can only remind you, with a note on this screen. For that, start with: remind me";
pub const FILES_STAY: &str = "Makase cannot delete files. It can open the folder, for example: open my downloads";
pub const TOLD: &str = "That does not sound like something to do, so nothing was planned.";
pub const BOTH_WAYS: &str = "Makase cannot do both of these at once. Say one of them.";

const VERBS: &str =
    "mute unmute open close turn lock unlock play pause set make put move switch start show hide go stop shut restart dim skip search remind bring take send launch use";

/// What stands behind a request that is taken back: nothing, thanks, or why.
fn says_no_more(rest: &[String]) -> bool {
    const WHO: &str = "i i'm im i'll i've ive it it's its he he's hes she she's shes we we're they they're not there there's someone somebody my";
    let thanks = |word: &String| one_of(word, "please pls thanks thank you sorry ok okay yet now");
    let rest = &rest[rest.iter().take_while(|word| thanks(word)).count()..];
    rest.first().is_none_or(|first| one_of(first, WHO)) && !has(&rest.to_vec(), VERBS)
}

/// How many words take the order in front of them back, and whether they only do
/// so behind a "no": "leave it" in "mute it, no leave it".
fn back_by(rest: &[String]) -> Option<(usize, bool)> {
    let said: Vec<&str> = rest.iter().take(4).map(String::as_str).collect();
    Some(match said[..] {
        ["don't" | "dont", "do" | "bother", "it" | "that" | "this", ..] => (3, true),
        ["do", "not", "do", "it" | "that" | "this"] => (4, true),
        ["don't" | "dont", ..] => (1, true),
        ["do", "not", ..] => (2, true),
        ["leave" | "keep", "it" | "that" | "this", "as" | "how" | "like" | "the", ..] => (rest.len(), true),
        ["leave" | "keep", "it" | "that" | "this", "on" | "alone" | "be", ..] => (3, true),
        ["leave" | "keep", "it" | "that" | "this", ..] => (2, true),
        ["not", "yet" | "now", ..] => (2, false),
        ["better" | "maybe" | "rather", "not", "do", "it" | "that"] => (4, false),
        ["better" | "maybe" | "rather", "not", ..] => (2, false),
        ["nothing", ..] => (1, true),
        ["never", "mind", ..] => (2, false),
        ["forget", "about", "it" | "that", ..] => (3, false),
        ["forget" | "ignore" | "cancel" | "scratch", "it" | "that" | "this", ..] => (2, false),
        ["nevermind" | "nvm", ..] => (1, false),
        ["just", "kidding" | "joking", ..] => (2, false),
        ["kidding" | "joking" | "jk", ..] => (1, false),
        ["i", "was" | "am", "joking" | "kidding", ..] => (3, false),
        ["i'm" | "im", "joking" | "kidding" | "just", ..] if says_it_is_a_joke(&said) => (rest.len(), false),
        ["it's" | "its", "fine" | "ok" | "okay" | "good", "actually", ..] => (3, false),
        ["it's" | "its", "fine" | "ok" | "okay" | "good", "as" | "how" | "like", ..] => (rest.len(), false),
        _ => return None,
    })
}

/// "No wait, I need to save first". "No wait, I want the files" is another order.
fn is_not_ready(leads: &[String], rest: &[String]) -> bool {
    let has_lead = |lead: &str| leads.iter().any(|word| word == lead);
    let waits = matches!(rest, [who, still, ..] if one_of(who, "i i'm im") && one_of(still, "need have haven't havent forgot still not"));
    has_lead("no") && has_lead("wait") && waits
}

fn says_it_is_a_joke(said: &[&str]) -> bool {
    said.iter().any(|word| ["joking", "kidding"].contains(word))
}

/// "Shut down no wait dont, im still talking" and "restart, no forget it". `apart`
/// says whether a comma or a full stop is in front of the word at a place, and
/// `needs_it` whether there has to be one.
pub fn is_called_off(plain: &[String], apart: &dyn Fn(usize) -> bool, needs_it: bool) -> bool {
    const LEADS: &str = "no nah nope naw wait actually oh stop";
    const AROUND: &str = "hmm hm oops ah um uh ok okay sorry please pls but so hang hold on";
    let is_around = |word: &String| word.is_empty() || one_of(word, LEADS) || one_of(word, AROUND);
    // There has to be an order in front, and "no wait, never mind" has none.
    let Some(first) = plain.iter().position(|word| !is_around(word) && !one_of(word, POLITE)) else {
        return false;
    };
    (first + 1..plain.len()).any(|at| {
        let led = plain[at..].iter().take_while(|word| is_around(word)).count();
        let has_lead = plain[at..at + led].iter().any(|word| one_of(word, LEADS));
        let rest = &plain[at + led..];
        let Some((used, needs_lead)) = back_by(rest).or_else(|| is_not_ready(&plain[at..at + led], rest).then_some((0, true))) else {
            return false;
        };
        let is_apart = apart(at) || apart(at + led);
        // "I said never mind" and "a song called never mind".
        let is_name = one_of(&plain[at - 1], "or yes say says said called named saying i we they you");
        !is_name && (has_lead || is_apart && !needs_lead) && (is_apart || !needs_it) && says_no_more(&rest[used.min(rest.len())..])
    })
}

/// "Scrap the dentist reminder", "add 10 minutes to the timer" and "take that
/// reminder away". The cards do these. What they cannot read, the model takes for a
/// new one.
pub fn is_about_one_reminder(request: &str) -> bool {
    const ONE: &str = "reminder timer alarm countdown";
    const MANY: &str = "reminders timers alarms";
    const ENDS: &str = "delete remove cancel clear scrap drop forget kill stop ditch erase wipe end bin lose scratch axe deactivate disable";
    const CHANGES: &str = "move push extend postpone delay shift reschedule snooze rename edit shorten prolong bump lengthen change adjust add pause resume restart reset make bring increase decrease";
    const NEW: &str = "a an another new one";
    // Words around one of them that make it something else.
    const OTHER: &str = "sound sounds bar dock panel widget window app list popup volume notification notifications screen workspace theme font clock louder quieter remind all every each both music video song phone watch";
    // A condition or the next order, and no name for a reminder.
    const BREAKS: &str = "when while until till after before then if once and or so because";
    let all = words(request);
    let Some(at) = all.iter().position(|word| one_of(word, ONE) || one_of(word, MANY)) else {
        return false;
    };
    let is_many = one_of(&all[at], MANY);
    let start = all[..at].iter().rposition(|word| one_of(word, BREAKS)).map_or(0, |before| before + 1);
    let front = &all[start..at];
    if has(&all, OTHER) || front.iter().rev().take(3).any(|word| one_of(word, NEW)) {
        return false;
    }
    let verb = |list: &str| front.iter().position(|word| one_of(word, list));
    let forbids = |verb: usize| front[..verb].iter().rev().take(2).any(|word| one_of(word, "don't dont never not"));
    let behind: Words = all[at + 1..].iter().take(3).cloned().collect();
    let front_words = front.to_vec();
    let off = |part: &Words| {
        pair(part, TURN, "off", 3)
            .or_else(|| pair(part, "take get call", "away off rid out down", 4))
            .map(|(verb, _)| verb)
    };
    // "The dentist reminder take away" and "take that reminder off".
    let split = front
        .iter()
        .position(|word| word == "take")
        .filter(|_| behind.first().is_some_and(|word| one_of(word, "away off out down")));
    // "I don't need the laundry reminder anymore".
    let needless = front
        .windows(2)
        .position(|two| one_of(&two[0], "don't dont longer") && one_of(&two[1], "need want"))
        .map(|at| at + 1);
    let ends = verb(ENDS).or_else(|| off(&front_words)).or(split).filter(|verb| !forbids(*verb)).or(needless);
    if let Some(verb) = ends {
        // "Delete my old reminders" means all of them, and the model knows that.
        let is_named = front[verb + 1..]
            .iter()
            .any(|word| !one_of(word, "the my of those these any old other off away rid out away down please"));
        return !is_many || is_named;
    }
    let trails = behind.first().is_some_and(|word| one_of(word, ENDS)) || off(&behind) == Some(0);
    // "Put the pasta timer up by 3 minutes" and "the timer needs 5 more minutes".
    let puts = front.iter().any(|word| word == "put") && behind.first().is_some_and(|word| one_of(word, "up back forward down"));
    let needs = behind.first().is_some_and(|word| one_of(word, "needs need")) && behind.iter().any(|word| one_of(word, "more longer another"));
    let changes = puts || needs || verb(CHANGES).is_some_and(|verb| !forbids(verb));
    let more = front.iter().any(|word| word == "more") && front.iter().any(|word| one_of(word, "minute minutes min mins hour hours seconds"));
    trails && !is_many || changes || more
}

/// "Cancel the timer" says one, and Makase can only clear all of them.
pub fn clears_more(request: &str) -> bool {
    let all = words(request);
    let one = all.iter().position(|word| one_of(word, "reminder timer alarm countdown"));
    one.is_some_and(|at| !has(&all, "all every each reminders timers alarms") && !all[..at].iter().any(|word| word == "no"))
}

/// "5 more min on the pizza" is about a timer that runs.
fn wants_more_time(request: &str) -> bool {
    let all = words(request);
    let more = pair(&all, "more extra another", "min mins minute minutes hour hours sec secs seconds", 1).is_some();
    more && !has(&all, "remind reminder in after set start new")
}

/// A reminder in so many minutes, where the request has no time at all.
pub fn makes_up_the_time(request: &str, actions: &[Action]) -> bool {
    const TIMES: &str = "one two three four five six seven eight nine ten eleven twelve fifteen twenty thirty forty fifty sixty ninety half quarter hour hours minute minutes min mins second seconds sec secs moment bit while \
        noon midnight dozen couple few soon later day days week weeks month year today monday tuesday wednesday thursday friday saturday sunday tonight tomorrow morning evening afternoon lunch dinner";
    let has_time = || {
        words(request)
            .iter()
            .any(|word| one_of(word, TIMES) || word.chars().any(|c| c.is_ascii_digit()) || word.contains('-'))
    };
    actions.iter().any(sets_a_reminder) && !has_time()
}

fn sets_a_reminder(action: &Action) -> bool {
    matches!(action, Action::Cmd { argv } if argv.len() > 1 && argv[0] == "reminder" && argv[1].starts_with(|c: char| c.is_ascii_digit()))
}

/// A new reminder for a request that wants one changed or gone.
pub fn makes_another_reminder(request: &str, actions: &[Action]) -> bool {
    actions.iter().any(sets_a_reminder) && (is_about_one_reminder(request) || wants_more_time(request))
}

/// "Mute everyone else on the call". Makase has the sound of this computer.
pub fn mutes_other_people(request: &str) -> bool {
    const PEOPLE: &str = "everyone everybody people participants attendees them guy guys person colleague colleagues boss friend brother sister teacher student students";
    let all = words(request);
    let Some(verb) = all.iter().position(|word| one_of(word, "mute unmute silence")) else {
        return false;
    };
    let rest = &all[verb + 1..];
    let who = |list: &str| rest.iter().take(4).any(|word| one_of(word, list));
    let in_a_call = rest
        .windows(3)
        .any(|three| one_of(&three[0], "on in") && one_of(&three[1], "the this my") && one_of(&three[2], "call meeting chat lobby"));
    who("everyone everybody") && who("else") || who("others him her participants attendees") || who(PEOPLE) && in_a_call
}

/// "Delete the old checkpoints from downloads" came out as the list of packages
/// to remove.
pub fn deletes_files(request: &str) -> bool {
    const PLACES: &str = "downloads documents pictures videos music desktop home folder folders directory disk";
    const FILES: &str = "file files photo photos picture pictures document documents pdf pdfs screenshot screenshots download downloads folder recording recordings video videos";
    let all = words(request);
    let Some(verb) = all.iter().position(|word| one_of(word, "delete remove erase trash bin wipe clean clear")) else {
        return false;
    };
    let rest = &all[verb + 1..];
    let from = rest
        .iter()
        .position(|word| one_of(word, "from in out"))
        .is_some_and(|at| rest[at..].iter().take(4).any(|word| one_of(word, PLACES)));
    from || rest.iter().take(4).any(|word| one_of(word, FILES))
}

/// "We were so close" and "that was close" are about no window.
pub fn says_near(all: &[String]) -> bool {
    const IS: &str = "is are was were am i'm we're it's that's its thats im he's she's they're you're feels getting so very too pretty this close";
    let [before @ .., last] = all else { return false };
    last == "close" && before.iter().any(|word| one_of(word, IS) && !one_of(word, "this close")) && !has(&before.to_vec(), "want window can to please let whatever")
}

/// "The movie is called play" and "the button says mute the sound". What
/// somebody said may well be an order: "mum says turn it down".
pub fn only_names(request: &str) -> bool {
    const THINGS: &str = "button sign book note page manual label text message popup dialog guide song movie film game band album track book show series menu key";
    let all = words(request);
    let Some(first) = all.first() else { return false };
    if !one_of(first, "the my a this that our his her") || request.trim_end_matches(['.', '!', ' ']).contains([',', ';', '.', '!']) {
        return false;
    }
    let about = all.iter().take(4).any(|word| one_of(word, THINGS));
    let called = || all.windows(2).take(6).any(|two| one_of(&two[0], "is are was") && one_of(&two[1], "called named titled"));
    let says = || all.iter().take(5).any(|word| one_of(word, "says said reads"));
    let favorite = || all.iter().take(3).any(|word| one_of(word, "favorite favourite")) && has(&all, "is are");
    called() || about && (says() || favorite())
}

/// "Do not ever close this window" and "I hope you don't just lock it". The word
/// between hid the "not" from the phrases.
pub fn forbids_it_all(request: &str) -> bool {
    const BETWEEN: &str = "ever really just even actually please go and you dare simply again";
    const DOES: &str = "mute unmute close lock shut restart reboot turn open pause hide dim switch stop kill log suspend skip minimize delete clear quit enable disable go";
    let all = words(request);
    let start = all.iter().take_while(|word| one_of(word, "please pls hey ok okay i hope that you so well")).count();
    let rest = match &all[start..] {
        [dont, rest @ ..] if one_of(dont, "don't dont never") => rest,
        [does, not, rest @ ..] if does == "do" && not == "not" => rest,
        _ => return false,
    };
    let between = rest.iter().take_while(|word| one_of(word, BETWEEN)).count();
    let hopes = all[..start].iter().any(|word| word == "hope");
    (between > 0 || hopes) && rest.get(between).is_some_and(|verb| one_of(verb, DOES)) && cover::only_forbids(&format!("don't {}", rest[between..].join(" ")))
}

/// "Youtube away now" wants it gone, and the cards opened it.
pub fn wants_it_gone(all: &[String]) -> bool {
    const OPENS: &str = "open launch start run go show bring put get search look find google play watch visit take switch i i'm im while when where where's wheres";
    let gone = all.iter().position(|word| one_of(word, "away gone closed shut off"));
    gone.is_some_and(|at| (1..=3).contains(&at)) && !has(&all.to_vec(), OPENS)
}

/// "The download is finished then shut down" in the order that `cover` reads:
/// "when the download is finished, shut down".
pub fn first_waits(request: &str) -> Option<String> {
    let all = words(request);
    let done = all
        .windows(2)
        .position(|two| one_of(&two[0], "is are has") && one_of(&two[1], "finished done ready over complete completed through loaded"))?;
    let then = all[done + 2..].iter().take(2).position(|word| word == "then")?;
    let starts = !one_of(&all[0], "when once if after as what who i");
    (starts && done > 0 && done < 6).then(|| format!("when {}, {}", all[..done + 2].join(" "), all[done + 3 + then..].join(" ")))
}

/// "The bar on the left and right". One thing can be on one side. Windows can
/// stand "top and bottom".
pub fn names_both_sides(all: &[String], actions: &[Action]) -> Option<&'static str> {
    let way = |action: &Action| match action {
        Action::Cmd { argv } => ["bar position", "dock position", "brightness display", "audio output"]
            .iter()
            .position(|start| argv.join(" ").starts_with(start)),
        Action::Do { card, .. } => ["window.left", "window.right", "window.top", "window.bottom", "window.up", "window.down"]
            .contains(&card.as_str())
            .then_some(9),
        _ => None,
    };
    // The cards read no plan in "put the bar on the left and right".
    let is_unread = actions.is_empty() && all.iter().any(|word| one_of(word, "put move place")) && all.iter().any(|word| one_of(word, "bar dock window"));
    let first = actions.first().and_then(way);
    if !is_unread && (first.is_none() || actions.iter().any(|action| way(action) != first)) {
        return None;
    }
    const SIDES: &[(&str, &str)] = &[
        ("left", "right"),
        ("right", "left"),
        ("top", "bottom"),
        ("bottom", "top"),
        ("brighter", "darker"),
        ("darker", "brighter"),
        ("louder", "quieter"),
        ("quieter", "louder"),
    ];
    let both = all
        .windows(3)
        .any(|three| one_of(&three[1], "and or") && SIDES.iter().any(|(one, other)| three[0] == *one && three[2] == *other));
    both.then_some(BOTH_WAYS)
}

/// "Put a like on this video". It was read as the video to go on.
pub fn presses_a_button(all: &[String]) -> bool {
    all.windows(2).any(|two| two[0] == "a" && one_of(&two[1], "like comment thumbs")) || all.first().is_some_and(|first| one_of(first, "subscribe unsubscribe"))
}

/// "The intro" in "skip the intro". Makase jumps ahead by seconds and does not
/// know where an intro ends.
pub fn skipped_part(request: &str) -> Option<String> {
    const PARTS: &str = "intro ad ads advert adverts commercial commercials credits opening recap sponsor advertisement advertisements";
    words(request).into_iter().find(|word| one_of(word, PARTS)).map(|part| format!("the end of the {part}"))
}

/// The request in the words it stands for, where the cards would drop a part of
/// it or turn it around.
pub fn in_full(request: &str) -> Option<String> {
    cover::plainly(request)
        .or_else(|| both_complaints(request))
        .or_else(|| without_the_reason(request))
        .or_else(|| plain_no(request))
        .or_else(|| verb_first(request))
        .or_else(|| without_aim(request))
        .or_else(|| super::aside::without_reason(request))
        .or_else(|| said_anew(request))
        .or_else(|| same_way_too(request))
        .or_else(|| without_what_stays(request))
        .or_else(|| less_orange(request))
        .or_else(|| with_the(request))
}

/// "The screen is all orange, put it back to normal" and "turn the orange thing
/// off". What makes a screen orange is the night light. Every word has to be for
/// that, as "the orange theme" and "orange borders" are something else.
pub fn less_orange(request: &str) -> Option<String> {
    const WARM: &str = "orange yellow yellowish orangey amber orange-ish yellow-ish orangeish";
    const CURES: &str = "normal off rid away fix white less back stop remove undo lose";
    const AROUND: &str = "the my this that it it's its is are was all so very too really quite bit a little looks look looking turned gone went got has have get make put set turn switch take bring change can could \
        would you i please pls screen display monitor picture everything whole thing color colour colors colours glow tint shade filter light again to as how before now just of out and like why be want don't dont not \
        suddenly some somehow here me for much way weird strange on";
    let said = words(request);
    let is_known = |word: &String| [WARM, CURES, AROUND].iter().any(|list| one_of(word, list));
    // "Turn the orange light on" wants it, and "not orange" does not.
    let wants = said.iter().any(|word| one_of(word, "on like want")) && !has(&said, "not don't dont");
    (has(&said, WARM) && has(&said, CURES) && !wants && said.iter().all(is_known)).then(|| "turn the night light off".into())
}

/// "My screen is black and white, make it normal" says what is wrong, and that is
/// no full screen. "Ok enough, back to normal" may be.
pub fn is_no_full_screen(request: &str) -> bool {
    const LOOKS: &str = "screen display monitor picture everything all colors colours it text letters";
    const FULL: &str = "full fullscreen full-screen big huge large whole entire fills filling covers covering bar f11 video game movie film maximized maximised stuck alone else";
    let parts: Vec<Words> = request.to_lowercase().split([',', '.', ';', '!']).map(words).filter(|part| !part.is_empty()).collect();
    let [wrong, .., _] = &parts[..] else { return false };
    let tells = has(wrong, "is are looks look went turned gone got has isn't");
    tells && has(wrong, LOOKS) && !has(&words(request), FULL)
}

/// "Right window is too narrow" with its "the". Without it the complaint was read
/// for the window in use.
fn with_the(request: &str) -> Option<String> {
    let said = words(request);
    let is_named = said.len() > 2 && one_of(&said[0], "left right top bottom") && one_of(&said[1], "window one");
    is_named.then(|| format!("the {}", request.trim_start()))
}

/// "It's too bright and too quiet" has two things to put right. One of them
/// alone reads as the reason for the other.
fn both_complaints(request: &str) -> Option<String> {
    const CURES: &[(&str, &str)] = &[
        ("bright", "make the screen darker"),
        ("dark dim", "make the screen brighter"),
        ("loud noisy", "turn the sound down"),
        ("quiet silent", "turn the sound up"),
        ("small tiny", "make the text bigger"),
        ("big large huge", "make the text smaller"),
    ];
    const AROUND: &str = "it it's its is are the this that that's thats everything all still way far much a bit little just i think find also screen display monitor sound music volume video audio text letters font writing \
        again now here in for me please pls";
    let text = request.to_lowercase().replace(" and ", ",").replace(" but ", ",").replace(" & ", ",");
    let mut orders: Vec<&str> = Vec::new();
    for part in text.split([',', ';', '.', '!']).map(words).filter(|part| !part.is_empty()) {
        let too = part.iter().position(|word| word == "too")?;
        let how = part.get(too + 1)?;
        let (_, cure) = CURES.iter().find(|(words, _)| one_of(how, words))?;
        if part.iter().enumerate().any(|(at, word)| at != too && at != too + 1 && !one_of(word, AROUND)) {
            return None;
        }
        // "The text is too dark" is about a theme.
        let about_text = has(&part, "text letters font writing");
        if about_text != cure.contains("text") && (about_text || has(&part, "screen display monitor")) {
            return None;
        }
        orders.push(cure);
    }
    orders.dedup();
    (orders.len() > 1).then(|| orders.join(" and "))
}

/// "Too quiet in here, get the music going again" without its reason. The reason
/// alone is a wish too, and the cards turned the sound up instead of the music on.
fn without_the_reason(request: &str) -> Option<String> {
    const HOW: &str = "bright dark dim loud noisy quiet silent";
    const LEADS: &str = "it it's its is this way far just really still all a bit dead";
    const AROUND: &str = "in here there outside now today again around for me";
    let typed: Vec<&str> = request.split_whitespace().collect();
    let plain: Vec<String> = typed.iter().map(|word| words(word).join(" ")).collect();
    let lead = plain.iter().take_while(|word| one_of(word, LEADS)).count();
    let much = plain.get(lead).is_some_and(|word| one_of(word, "too so very")) || lead > 0 && plain[lead - 1] == "dead";
    let how = lead + usize::from(plain.get(lead).is_some_and(|word| one_of(word, "too so very")));
    if !much || !plain.get(how).is_some_and(|word| one_of(word, HOW)) {
        return None;
    }
    let from = how + 1 + plain[how + 1..].iter().take_while(|word| one_of(word, AROUND)).count();
    let rest = &plain[from..];
    // "Too loud, turn it down" needs its front to say what "it" is.
    let whole = rest.len() > 1 && crate::reader::starts_an_order(&rest[0]) && !has(&rest.to_vec(), "it this them");
    whole.then(|| typed[from..].join(" "))
}

/// "Play the recording I just made" started a new one.
pub fn records_anew(request: &str, actions: &[Action]) -> bool {
    let starts = |action: &Action| matches!(action, Action::Cmd { argv } if argv.last().is_some_and(|last| last.ends_with("capture.screenrecord")));
    let all = words(request);
    let old = pair(&all, "play watch open show see view replay send share delete find", "recording recordings video clip", 3).is_some()
        // "Open the recording app" names the program.
        && pair(&all, "recording video", "app program tool thing", 1).is_none();
    actions.iter().any(starts) && old && !has(&all, "record start begin make film capture")
}

/// "Take a photo of me" took one of the screen.
pub fn wants_the_camera(request: &str, actions: &[Action]) -> bool {
    let takes = |action: &Action| matches!(action, Action::Cmd { argv } if argv.starts_with(&["capture".into(), "screenshot".into()]));
    const WHO: &str = "me us myself ourselves him her them";
    const WHOSE: &str = "face room dog cat baby family kids son daughter desk hand hands plant food";
    let all = words(request);
    let of = |at: usize| all.get(at).is_some_and(|word| one_of(word, WHO)) || all.get(at + 1).is_some_and(|word| one_of(&all[at], "my the our") && one_of(word, WHOSE));
    let who = (1..all.len()).any(|at| all[at] == "of" && one_of(&all[at - 1], "photo photos picture pictures pic pics shot") && of(at + 1));
    actions.iter().any(takes) && (who || has(&all, "selfie selfies"))
}

/// "Remind tom about the meeting" wrote the user a note about Tom.
pub fn reminds_somebody_else(request: &str, actions: &[Action]) -> bool {
    const NO_NAMES: &str =
        "me us myself ourselves my about to at in that of on when if for after before by every each tomorrow tonight today later again once the a an i it this again please im i'm";
    let all = words(request);
    let after = all.iter().take_while(|word| one_of(word, POLITE)).count();
    let named = match &all[after.min(all.len())..] {
        [remind, my, _, next, ..] if remind == "remind" && my == "my" => one_of(next, "to about that of"),
        // "Remind pills at 6" is about pills, and "remind lisa at 6 about dinner" for Lisa.
        [remind, who, next, rest @ ..] => {
            let is_name = !one_of(who, NO_NAMES) && !who.starts_with(|c: char| c.is_ascii_digit());
            let later = one_of(next, "at in tomorrow tonight") && has(&rest.to_vec(), "to about that");
            remind == "remind" && is_name && (later || one_of(next, "to about that of"))
        }
        _ => false,
    };
    named && actions.iter().any(sets_a_reminder)
}

/// "Put on a film" went on with the song that was loaded.
pub fn plays_a_film(all: &[String]) -> bool {
    let all = all.to_vec();
    // "Play the movie" may be about one that is paused.
    let any = pair(&all, "a an some another", "film films movie movies show episode series cartoon", 1).is_some();
    any && has(&all, "play put start watch")
}

/// "Do not ever let it sleep" as "do not let it sleep". With the word between, the
/// cards read only what is behind it and let it sleep.
fn plain_no(request: &str) -> Option<String> {
    let typed: Vec<&str> = request.split_whitespace().collect();
    let plain: Vec<String> = typed.iter().map(|word| words(word).join(" ")).collect();
    let no = plain.iter().take_while(|word| one_of(word, "please pls hey ok okay")).count();
    let behind = match &plain[no..] {
        [does, not, ..] if does == "do" && not == "not" => no + 2,
        [not, ..] if one_of(not, "don't dont never") => no + 1,
        _ => return None,
    };
    // "Don't just mute it, pause it too" wants both.
    if plain[behind..].iter().any(|word| word == "just") && plain.last().is_some_and(|last| one_of(last, "too also well")) {
        return None;
    }
    let between = plain[behind..].iter().take_while(|word| one_of(word, "ever really just even actually")).count();
    (between > 0 && behind + between < typed.len()).then(|| [&typed[..behind], &typed[behind + between..]].concat().join(" "))
}

/// "Volume 20 and then youtube open" with the last verb in front. The word was
/// taken for what to look for there.
fn verb_first(request: &str) -> Option<String> {
    let small = request.trim_end_matches(['.', '!', ' ']).to_lowercase();
    let small = small.strip_suffix(" please").unwrap_or(&small).strip_suffix(" open")?;
    let at = [" and then ", " then ", " and ", ", "]
        .iter()
        .filter_map(|mark| small.rfind(mark).map(|at| at + mark.len()))
        .max()?;
    let what = words(&small[at..]);
    let is_name = (1..=2).contains(&what.len()) && !has(&what, "is are it them this that what which keep leave stay still the my");
    is_name.then(|| format!("{}open {}", &small[..at], what.join(" ")))
}

/// "Take me to Wikipedia, I want to look up something about roses". The aim came
/// out as a search for "something about roses".
fn without_aim(request: &str) -> Option<String> {
    let (order, aim) = request.split_once([',', '.', ';'])?;
    let (order, aim) = (words(order), words(aim).join(" "));
    let goes = order.len() > 1 && one_of(&order[0], "open take go launch show bring");
    let wants = ["i want to ", "i need to ", "i have to ", "i'd like to ", "i would like to "]
        .iter()
        .find_map(|lead| aim.strip_prefix(lead))?;
    let vague = ["look up ", "look something up", "search ", "read ", "find "].iter().any(|verb| wants.starts_with(verb)) && wants.contains("something");
    (goes && vague).then(|| order.join(" "))
}

/// "Mute it no pause it" without its first try. "No gaps no borders" has none.
fn said_anew(request: &str) -> Option<String> {
    const DOES: &str = "mute unmute open close lock pause play hide show minimize maximize dim float turn move switch";
    let typed: Vec<&str> = request.split_whitespace().collect();
    let plain: Vec<String> = typed.iter().map(|word| words(word).join(" ")).collect();
    let no = plain.iter().rposition(|word| word == "no")?;
    let next = (no + 1..plain.len()).find(|at| !one_of(&plain[*at], "wait sorry actually just"))?;
    let is_order = |word: &String| one_of(word, DOES);
    (no > 1 && is_order(&plain[0]) && is_order(&plain[next]) && next + 1 < plain.len()).then(|| typed[next..].join(" "))
}

/// "Wifi off and the night light too" turns both off. The last part has no word
/// for which way, and the cards took it for "on".
fn same_way_too(request: &str) -> Option<String> {
    const THINGS: &[&str] = &[
        "night light",
        "nightlight",
        "wifi",
        "wi-fi",
        "bluetooth",
        "do not disturb",
        "dnd",
        "mic",
        "microphone",
        "sound",
        "animations",
        "gaps",
        "window gaps",
        "keyboard light",
        "keyboard lights",
        "screensaver",
    ];
    let small = request.trim_end_matches(['.', '!', ' ']).to_lowercase();
    let small = [" please", " pls"].iter().find_map(|end| small.strip_suffix(end)).unwrap_or(&small);
    let cut = small
        .rfind(" and ")
        .map(|at| (at, at + 5))
        .into_iter()
        .chain(small.rfind(", ").map(|at| (at, at + 2)))
        .max()?;
    let (front, last) = (&small[..cut.0], words(&small[cut.1..]).join(" "));
    let last = ["also ", "the same for ", "same for ", "the same with ", "same with "]
        .iter()
        .find_map(|lead| last.strip_prefix(lead))
        .or_else(|| [" too", " also", " as well"].iter().find_map(|end| last.strip_suffix(end)))?;
    let last = last.trim_start_matches("the ").trim_start_matches("my ");
    let way = words(front).into_iter().rev().find(|word| one_of(word, "on off"))?;
    // "On" may also say where: "the bar on the left".
    let is_way =
        front.ends_with(&format!(" {way}")) || pair(&words(front), TURN, &way, 4).is_some() || front.split([',', ' ']).filter(|word| *word == way).count() == 1 && way == "off";
    (is_way && THINGS.contains(&last)).then(|| {
        // No phrase has "the do not disturb".
        let the = if ["do not disturb", "dnd"].contains(&last) { "" } else { "the " };
        format!("{front} and turn {way} {the}{last}")
    })
}

/// "Sound off but leave the screen". The cards left, that is closed, a program of
/// that name.
fn without_what_stays(request: &str) -> Option<String> {
    const STAYS: &str = "screen display monitor bar dock light lights window windows theme wallpaper";
    let small = request.trim_end_matches(['.', '!', ' ']).to_lowercase();
    let (at, lead) = [" but leave ", ", leave ", " and leave ", " just leave "]
        .iter()
        .find_map(|lead| small.rfind(lead).map(|at| (at, *lead)))?;
    let rest = words(&small[at + lead.len()..]);
    let named = rest.iter().skip_while(|word| one_of(word, "the my")).collect::<Vec<_>>();
    let ends = |word: &str| one_of(word, "alone be");
    let stays = matches!(named[..], [thing] if one_of(thing, STAYS)) || matches!(named[..], [thing, last] if one_of(thing, STAYS) && ends(last));
    // Small letters may take more or fewer bytes.
    // "All off but leave the screen" has the screen in it.
    let is_all = has(&words(&small[..at]), "everything all airplane plane flight both");
    (stays && at > 0 && !is_all).then(|| request.get(..at).unwrap_or(&small[..at]).trim_end_matches(',').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_are(is: bool, holds: &dyn Fn(&str) -> bool, requests: &[&str]) {
        for request in requests {
            assert_eq!(holds(request), is, "{request}");
        }
    }

    #[test]
    fn one_reminder_is_told_from_a_new_one_and_from_all() {
        all_are(
            true,
            &is_about_one_reminder,
            &[
                "scrap the dentist reminder",
                "delete the bio reminder",
                "the dentist reminder take away",
                "never mind the plumber, he has already been, take that reminder away",
                "dentist is done, take that reminder off",
                "forget the review reminder",
                "scrap the 6.30 reminder",
                "add 10 minutes to the timer",
                "actually make the timer 30 minutes",
                "push my reminders back half an hour",
                "move my 3pm reminder to 4",
                "give me 5 more minutes on the timer",
                "get rid of the reminder about the milk",
                "turn off the 6am alarm",
                "pause the timer",
                "delete the dentist reminders",
                "call off the lunch reminder",
                "put the pasta timer up by 3 minutes",
                "the timer needs 5 more minutes",
                "i dont need the laundry reminder anymore",
            ],
        );
        all_are(
            false,
            &is_about_one_reminder,
            &[
                "set a timer for 10 minutes",
                "add a reminder to buy milk in 20 minutes",
                "make a 5 minute timer",
                "make me a reminder in 10 minutes to stop the oven",
                "remind me in 10 minutes to cancel the alarm",
                "delete all my reminders",
                "clear my reminders",
                "show the reminders",
                "don't forget the reminder",
                "start the timer for 10 minutes",
                "stop the music when the timer ends",
                "move the timer to the bar",
                "make the alarm louder",
                "timer for 20 minutes to stop the oven",
                "set a new timer",
                "put the timer on for 5 minutes",
                "delete the alarm on my phone",
            ],
        );
    }

    #[test]
    fn one_timer_is_not_all_of_them() {
        all_are(true, &clears_more, &["cancel the timer", "stop that alarm", "turn off the timer please"]);
        all_are(
            false,
            &clears_more,
            &["cancel all timers", "clear every reminder", "no more reminders", "stop reminding me"],
        );
        all_are(
            true,
            &wants_more_time,
            &["5 more min on the pizza", "another 10 minutes on the oven", "give it 5 more minutes"],
        );
        all_are(
            false,
            &wants_more_time,
            &["remind me in 5 more minutes", "10 minutes for the pizza", "one more song", "set another 10 minute timer"],
        );
        let ten = [Action::Cmd {
            argv: ["reminder", "10", "delete"].map(String::from).to_vec(),
        }];
        assert!(makes_up_the_time("remind me to call mom", &ten) && makes_up_the_time("from the calendar the meeting delete", &ten));
        for timed in ["remind me in ten minutes", "remind me in a bit", "timer 10m", "remind me in 10 to call"] {
            assert!(!makes_up_the_time(timed, &ten), "{timed}");
        }
    }

    #[test]
    fn people_files_and_things_that_are_told_are_no_orders() {
        all_are(
            true,
            &mutes_other_people,
            &["mute everyone else on the call", "mute the others", "can you mute him", "mute everybody in the meeting"],
        );
        all_are(
            false,
            &mutes_other_people,
            &[
                "mute me",
                "mute everything",
                "mute the sound",
                "mute it everyone is still asleep",
                "mute the mic on the call",
            ],
        );
        all_are(
            true,
            &deletes_files,
            &[
                "delete the old checkpoints from downloads",
                "remove that photo",
                "clean out my downloads",
                "delete the last screenshot",
            ],
        );
        all_are(false, &deletes_files, &["remove firefox", "uninstall steam", "delete the app gimp"]);
        all_are(
            true,
            &|request| says_near(&words(request)),
            &["we were so close", "that was close", "i am close", "it's close", "she is close"],
        );
        all_are(
            false,
            &|request| says_near(&words(request)),
            &["close", "i want this window to close", "this one close", "please close"],
        );
        all_are(
            true,
            &only_names,
            &[
                "the movie is called play",
                "my book is called shut down",
                "the button says mute the sound",
                "my favorite song is pause",
            ],
        );
        all_are(
            false,
            &only_names,
            &["the sound is too loud", "my wife says turn it down", "the song is called pause, skip it", "mute the sound"],
        );
    }

    #[test]
    fn a_no_with_a_word_behind_it_still_forbids() {
        all_are(
            true,
            &forbids_it_all,
            &[
                "do not ever shut down my computer",
                "please do not just close this window",
                "i hope you do not mute the sound",
                "don't you dare restart",
                "never ever lock the screen",
                "do not really close this window",
            ],
        );
        all_are(
            false,
            &forbids_it_all,
            &[
                "don't just mute it, pause it",
                "do not disturb",
                "don't ever let the screen sleep",
                "never turn on the night light",
                "do not ever show me notifications",
                "don't lock the screen",
            ],
        );
    }

    #[test]
    fn what_is_gone_waits_or_goes_both_ways_is_no_order_as_it_stands() {
        all_are(
            true,
            &|request| wants_it_gone(&words(request)),
            &["ok youtube away now, homework", "spotify off", "netflix gone please"],
        );
        all_are(
            false,
            &|request| wants_it_gone(&words(request)),
            &["open youtube", "i'm going away open netflix", "youtube", "take me away to youtube"],
        );
        assert_eq!(
            first_waits("download is finished then computer shut down").as_deref(),
            Some("when download is finished, computer shut down")
        );
        assert_eq!(first_waits("when the download is finished then shut down"), None);
        assert_eq!(first_waits("i am done, lock it"), None);
        let run = |line: &str| Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        };
        assert!(names_both_sides(&words("put the bar on the left and right"), &[run("bar position left")]).is_some());
        assert!(names_both_sides(&words("brighter and darker"), &[run("brightness display +10%"), run("brightness display 10%-")]).is_some());
        assert!(names_both_sides(&words("stack them top and bottom"), &[run("hyprland window split")]).is_none());
        assert!(presses_a_button(&words("on this video a like put")) && !presses_a_button(&words("i would like a dark theme")));
        assert_eq!(skipped_part("skip the intro").as_deref(), Some("the end of the intro"));
        assert_eq!(skipped_part("skip 10 seconds"), None);
    }

    #[test]
    fn a_reason_in_front_is_no_order() {
        for (request, order) in [
            ("too quiet in here, get the music going again", "get the music going again"),
            ("so quiet here put some music on", "put some music on"),
            ("it's way too bright, close the browser", "close the browser"),
            ("dead silent in here, play some music", "play some music"),
        ] {
            assert_eq!(in_full(request).as_deref(), Some(order), "{request}");
        }
        for request in [
            "too loud, turn it down",
            "too dark",
            "it is so loud and bright",
            "too dark for me",
            "make it less loud, pause it",
        ] {
            assert_eq!(without_the_reason(request), None, "{request}");
        }
    }

    #[test]
    fn a_thing_that_is_there_is_not_made_anew() {
        let cmd = |line: &str| {
            [Action::Cmd {
                argv: line.split(' ').map(String::from).collect(),
            }]
        };
        let records = cmd("menu summon trigger.capture.screenrecord");
        all_are(
            true,
            &|request| records_anew(request, &records),
            &["play the recording i just made", "show me that recording"],
        );
        all_are(
            false,
            &|request| records_anew(request, &records),
            &[
                "record my screen",
                "start a recording",
                "make a video of my screen",
                "film what i do so she can watch the video",
            ],
        );
        let takes = cmd("capture screenshot");
        all_are(
            true,
            &|request| wants_the_camera(request, &takes),
            &["take a photo of me", "take a picture of my face", "take a selfie"],
        );
        all_are(
            false,
            &|request| wants_the_camera(request, &takes),
            &["take a picture of my screen", "take a photo of the window", "get a picture of this for me"],
        );
        let reminds = cmd("reminder 230 tom about the meeting");
        all_are(
            true,
            &|request| reminds_somebody_else(request, &reminds),
            &[
                "remind tom about the meeting at 3",
                "remind lisa at 6 about dinner",
                "please remind my brother to call at 5",
            ],
        );
        all_are(
            false,
            &|request| reminds_somebody_else(request, &reminds),
            &[
                "remind me about tom at 3",
                "remind me to call my brother at 5",
                "remind in 5 minutes about tea",
                "remind 20 minutes to eat",
                "remind my at 5 to eat",
                "remind pills at 6",
            ],
        );
        let plays = |request: &str| plays_a_film(&words(request));
        all_are(true, &plays, &["put on a film", "play a movie", "start another episode"]);
        all_are(false, &plays, &["play the movie", "put some music on", "play a song", "resume the film"]);
    }

    #[test]
    fn a_request_is_put_into_the_words_it_stands_for() {
        for (request, full) in [
            ("it's too bright and too quiet", "make the screen darker and turn the sound up"),
            ("It's too quiet and too bright!", "turn the sound up and make the screen darker"),
            ("the screen is too dark, the music is too loud", "make the screen brighter and turn the sound down"),
            (
                "turn wifi off while i track and night light too",
                "turn wifi off while i track and turn off the night light",
            ),
            ("bluetooth off and also the night light", "bluetooth off and turn off the night light"),
            ("turn on the night light, same for do not disturb", "turn on the night light and turn on do not disturb"),
            ("sound off but leave the screen", "sound off"),
            ("it's too loud and too bright in here", "turn the sound down and make the screen darker"),
            ("mute it no pause it", "pause it"),
            ("do not ever let it sleep", "do not let it sleep"),
            ("dont just mute it, pause it", "dont mute it, pause it"),
            ("wifi off and bluetooth too please", "wifi off and turn off the bluetooth"),
            ("volume 20 and then youtube open", "volume 20 and then open youtube"),
            ("take me to wikipedia, I want to look up something about roses", "take me to wikipedia"),
            ("close this, no wait, minimize it", "minimize it"),
            ("Mute the sound, leave the lights alone", "Mute the sound"),
        ] {
            assert_eq!(in_full(request).as_deref(), Some(full), "{request}");
        }
        for request in [
            "it's too bright",
            "airplane mode but leave the wifi",
            "turn everything off but leave the screen",
            "mute it but leave the music",
            "no gaps no borders",
            "open youtube, i want to watch a film",
            "pause the music and keep spotify open",
            "remind me to say no open the door",
            "it's too bright and i have a headache",
            "the gaps are too big and the text is too small",
            "the text is too dark and too small",
            "put the bar on the left and the dock too",
            "open spotify and discord too",
            "pause the music but leave the screen on",
            "leave the screen",
            "mute the sound and leave discord",
        ] {
            assert_eq!(in_full(request), None, "{request}");
        }
    }
}

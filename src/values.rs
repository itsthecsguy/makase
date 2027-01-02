//! Reads a request about a value by its words, in any order, and writes it down
//! as an order that the phrases of `src/data/phrases/values.tsv` have.
//!
//! A phrase fits from end to end. People say more than that: what is wrong first
//! and then "put it back", "from 60 to 75", "the headphones, not the speakers",
//! "to save battery". What comes out of here is one plain order, such as "rotate
//! the screen upright". The cards read that, so the ranges and the questions are
//! the ones they have for everybody.
//!
//! As in `wish.rs`, every word of an order has to be known here. One that is not,
//! and there is no answer. A remark beside it may have words of its own, but no
//! order and no other thing that Makase sets.

use crate::cards::Here;
use crate::hints::{close_edge, open_edge};
use crate::system::words as argv;
use crate::{cover, hypr, look, phrase, request, screen, wish};

const SCREENS: &str = "screen screens display displays monitor monitors";
const PICTURE: &str = "picture image everything desktop";
/// What starts an order here.
const VERBS: &str = "set change switch put turn make use run go get give fix correct keep take bring want need try let drive do reset restore return have";
/// What starts an order, for remarks. They must not have one of these.
const ORDERS: &str = "set change switch put turn make use run fix bring mute unmute pause play stop start open close lock hide show raise lower dim remind \
    rotate flip move send restart shut kill enable disable delete remove cancel undo add install connect disconnect record save resume skip type write tell text email call";
/// With one of these it is not about now, or not about all of it.
const NOT_NOW: &str = "when whenever if until till unless except before after while every always never once later tomorrow tonight only remind reminder timer alarm redo";
const QUESTIONS: &str = "why what whats which how is are am do does did should where who when";
/// What says that something is not right, and leaves open what.
const WRONG: &str = "wrong off weird weirdly odd funny strange messed broken bad crazy up";
/// What somebody is about to do, behind "to" or "I want to".
const DOES: &str = "save read see watch fit work present film record test code write draw edit focus spare keep concentrate stream check compare look";
const PEOPLE: &str =
    "baby kid kids child children son daughter wife husband mom mum dad grandma grandpa everyone everybody somebody someone people neighbor neighbors neighbour neighbours \
    roommate guests family";
const SIZED: &str = "big bigger large larger huge giant great small smaller tiny little wide";

/// The words of one clause, as `phrase::plain` has them.
type Clause = Vec<String>;

fn has(list: &str, word: &str) -> bool {
    crate::request::in_list(list, word)
}

fn any(list: &str, words: &[String]) -> bool {
    words.iter().any(|word| has(list, word))
}

/// True if each word says nothing or is in one of these lists.
fn only(words: &[String], lists: &[&str]) -> bool {
    words.iter().all(|word| wish::is_idle(word) || lists.iter().any(|list| has(list, word)))
}

/// Where these words stand together.
fn find(words: &[String], run: &[&str]) -> Option<usize> {
    words.windows(run.len()).position(|some| some.iter().zip(run).all(|(word, one)| word == one))
}

/// The same words with one of `runs` taken out. The first that is there counts.
fn take(words: &mut Clause, runs: &[&str]) -> bool {
    runs.iter().any(|run| {
        let run: Vec<&str> = run.split(' ').collect();
        let at = find(words, &run);
        if let Some(at) = at {
            words.drain(at..at + run.len());
        }
        at.is_some()
    })
}

/// A request as one plain order. `None` if it is not about a value, or if it has
/// more in it than that.
pub fn plainly(request: &str, here: &Here) -> Option<Order> {
    let sure = |text| Order { text, guess: false };
    ordered(request, here).map(sure).or_else(|| {
        let clauses = clauses(request)?;
        elsewhere(&clauses).map(|text| Order { text, guess: true })
    })
}

/// What a request comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    pub text: String,
    /// Nobody said what to do, only what is wrong.
    pub guess: bool,
}

fn ordered(request: &str, here: &Here) -> Option<String> {
    let clauses = clauses(request)?;
    let all = clauses.concat();
    if all.len() > 24 || any(NOT_NOW, &all) {
        return None;
    }
    turn(&clauses)
        .or_else(|| mirror(&clauses))
        .or_else(|| size(&clauses))
        .or_else(|| rate(&clauses))
        .or_else(|| cursor(&clauses))
        .or_else(|| input(&clauses))
        .or_else(|| output(&clauses))
        .or_else(|| usual_light(&clauses, here))
        .or_else(|| glare(&clauses))
        .or_else(|| eleven(&clauses))
        .or_else(|| light(&clauses, here))
        .or_else(|| text(&clauses, here))
        .or_else(|| usual_size(&clauses, here))
        .or_else(|| hushed(&clauses))
        .or_else(|| alone(&clauses))
        .or_else(|| one_wrong(&clauses))
}

/// What is too much or too little, as an order: "it's too bright", "the letters are
/// so small", "not so loud". `told` is for "too bright and loud", where the clause
/// before had the "too".
fn complaint(clause: &[String], told: bool) -> Option<&'static str> {
    const LIGHT: &str = "brightness light";
    const SOUND: &str = "volume sound music audio song video film movie";
    const LETTERS: &str = "text letters font fonts writing words";
    const ARROW: &str = "cursor pointer arrow";
    const EVERYTHING: &str = "everything things icons";
    const BIG: &str = "big large huge giant enormous";
    const SMALL: &str = "small tiny little microscopic minuscule";
    const FEELS: &[(&str, &str, &str)] = &[
        ("bright blinding glaring", "light", "dim the screen"),
        ("dark dim", "light", "make the screen brighter"),
        ("loud noisy", "sound", "turn the volume down"),
        ("quiet soft silent", "sound", "turn the volume up"),
        ("high", "light", "dim the screen"),
        ("low", "light", "make the screen brighter"),
        ("high", "sound", "turn the volume down"),
        ("low", "sound", "turn the volume up"),
        (SMALL, "text", "make the text bigger"),
        (BIG, "text", "make the text smaller"),
        (SMALL, "cursor", "make the cursor bigger"),
        (BIG, "cursor", "make the cursor smaller"),
        (SMALL, "all", "make everything bigger"),
        (BIG, "all", "make everything smaller"),
    ];
    // The mouse pointer is no mouse, and "too small to read" is too small.
    let mut clause = clause.to_vec();
    take(
        &mut clause,
        &[
            "for this time of night",
            "for this time of day",
            "for this hour",
            "at this hour",
            "at this time of night",
            "at night",
            "for the night",
        ],
    );
    let clause: Clause = clause.iter().filter(|word| !has("mouse read see hear again still for me", word)).cloned().collect();
    let strong = any("too so very really way", &clause);
    if !(strong || told) || any("dont no never", &clause) {
        return None;
    }
    let things = [
        (LETTERS, "text"),
        (ARROW, "cursor"),
        (EVERYTHING, "all"),
        (SOUND, "sound"),
        (LIGHT, "light"),
        (SCREENS, "light"),
    ];
    let named = things.iter().find(|(words, _)| any(words, &clause)).map(|(_, thing)| *thing);
    // "The text on the screen" has both, and the first one is meant.
    let rest = |words: &str| only(&clause, &[words, SCREENS, LETTERS, ARROW, EVERYTHING, SOUND, LIGHT, "not enough"]);
    let feel = FEELS.iter().find(|(words, thing, _)| {
        let fits = match named {
            Some(named) => named == *thing,
            None => !has("high low", words) && has("light sound", thing),
        };
        fits && any(words, &clause) && rest(words)
    })?;
    // "Not so loud" says the same as "too loud".
    (!any("not enough", &clause) || find(&clause, &["not", "so"]).is_some() || find(&clause, &["not", "too"]).is_some()).then_some(feel.2)
}

/// One thing that is wrong, with why or since when.
fn one_wrong(clauses: &[Clause]) -> Option<String> {
    let found: Vec<&str> = clauses.iter().filter_map(|clause| complaint(clause, false)).collect();
    let all = clauses.iter().all(|clause| complaint(clause, false).is_some() || is_remark(clause));
    matches!(found[..], [_] if all).then(|| found[0].into())
}

/// Two or more things that are wrong, or one beside an order for something else:
/// "it's too bright and too quiet", "output to the speakers, and not so loud".
/// Each gets an order of its own, so that none is dropped without a word.
///
/// With it comes whether one of them is a guess.
pub fn wishes(request: &str, here: &Here) -> Option<(Vec<String>, bool)> {
    let clauses = clauses(request)?;
    if any(NOT_NOW, &clauses.concat()) {
        return None;
    }
    // Each with whether an "and" stands before it.
    let pieces: Vec<(bool, Clause)> = clauses
        .iter()
        .flat_map(|clause| clause.split(|word| has("and plus also", word)).enumerate().map(|(at, piece)| (at > 0, piece.to_vec())))
        .filter(|(_, piece)| !only(piece, &[]))
        .collect();
    let mut orders: Vec<String> = Vec::new();
    let (mut complains, mut guess) = (false, false);
    let mut done = 0;
    for (at, (joined, piece)) in pieces.iter().enumerate() {
        if at < done {
            continue;
        }
        // "The sound comes out of the tv, i want the headphones" is one order in two.
        if let Some(order) = pieces.get(at + 1).and_then(|(_, next)| output(&[piece.clone(), next.clone()])) {
            if complaint(piece, false).is_none() && pieces.get(at + 1).is_some_and(|(_, next)| complaint(next, true).is_none()) {
                orders.push(order);
                done = at + 2;
                continue;
            }
        }
        // "It's too bright and mute the sound" has an order that is none of a value.
        // Behind a comma what is wrong may be why: "it's too loud, close Spotify".
        let beside = (*joined || pieces.get(at + 1).is_some_and(|(joined, _)| *joined)) && has(ORDERS, &piece[0]) && !any("it that them this", piece);
        if let Some(order) = complaint(piece, complains) {
            orders.push(order.into());
            complains = true;
        } else if matches!(piece.as_slice(), [one] if has("quiet quietly softly", one))
            || only(piece, &["quiet quietly softly low volume though tho"]) && any("quiet quietly softly", piece)
        {
            orders.push("turn the volume down".into());
            complains = true;
        } else if only(piece, &["music songs song"]) && any("music songs", piece) {
            orders.push("play music".into());
        } else if let Some(order) = plainly(&piece.join(" "), here) {
            guess |= order.guess;
            // A window has a normal size too, and here it is about everything.
            complains |= order.text == "everything back to the usual size";
            orders.push(order.text);
        } else if beside {
            orders.push(piece.join(" "));
        } else if !is_remark(piece) {
            return None;
        }
    }
    let about = |order: &String| {
        ["volume", "screen", "text", "cursor", "everything", "sound", "music", "brightness", "mic"]
            .iter()
            .position(|thing| order.contains(thing))
    };
    let all: Vec<Option<usize>> = orders.iter().map(about).collect();
    // "Louder but not too loud" is about one thing.
    let apart = all.iter().enumerate().all(|(at, one)| one.is_none() || !all[..at].contains(one));
    (complains && orders.len() > 1 && apart).then_some((orders, guess))
}

/// Two things are wrong, and one of them is not clear: "it's too small and too
/// quiet". A plan for the other one alone would drop it without a word.
pub fn half_told(request: &str) -> bool {
    const FEELS: &str = "small tiny big large huge wide narrow thick thin fast slow bright dark loud quiet low high close far";
    let Some(clauses) = clauses(request) else { return false };
    let pieces: Vec<&[String]> = clauses.iter().flat_map(|clause| clause.split(|word| word == "and")).collect();
    let wrong = |piece: &&&[String]| any("too", piece) && only(piece, &[FEELS, "too"]);
    let told = pieces.iter().filter(wrong).count();
    told > 1 && pieces.iter().filter(wrong).any(|piece| complaint(piece, true).is_none())
}

/// The light as it usually is. Omarchy has no such value, so this is one that
/// is good to read at, and the plan names it.
///
/// "Back to what it was" is the last change taken back.
fn usual_light(clauses: &[Clause], here: &Here) -> Option<String> {
    const USUAL: &str = "normal usual regular default";
    if let [order] = clauses {
        let mut left = order.clone();
        let was = take(&mut left, &["what it was", "how it was", "where it was", "as it was", "like it was"]);
        if was && any("brightness", &left) && only(&left, &["brightness back again reset restore return", VERBS, SCREENS]) {
            let argv = look::changed_back(here, &[&["brightness", "display"]])?;
            return match argv.last()?.as_str() {
                "+10%" => Some("make the screen brighter".into()),
                "10%-" => Some("dim the screen".into()),
                to => is_number(to).then(|| format!("set the brightness to {to}")),
            };
        }
    }
    let named = clauses.concat();
    let (thing, to) = match () {
        _ if any("brightness", &named) => ("brightness", "70%"),
        _ if any("volume loudness", &named) => ("volume", "50%"),
        _ => return None,
    };
    let order = |clause: &Clause| {
        (any(USUAL, clause) || clause[0] == "reset")
            && only(clause, &[USUAL, VERBS, SCREENS, "brightness volume loudness level back again reset restore return sound"])
            && !any("is", clause)
    };
    let orders: Vec<&Clause> = clauses.iter().filter(|clause| order(clause)).collect();
    (orders.len() == 1 && any("brightness volume loudness", orders[0]) && rest_says_why(clauses, &order)).then(|| format!("set the {thing} to {to}"))
}

/// The light told by what it is like or by what it does to the eyes: "this screen
/// is a torch", "my eyes are fried, screen way down", "give me the full light".
fn glare(clauses: &[Clause]) -> Option<String> {
    const LAMPS: &str = "torch flashlight lamp spotlight floodlight headlight headlights lighthouse lightbulb bulb sun lantern laser";
    const HURTS: &str = "blinds blinding burns burning hurts hurt hurting kills killing fries frying fried tired sore ache aching";
    let pieces: Vec<Clause> = clauses
        .iter()
        .flat_map(|clause| clause.split(|word| word == "and").map(<[String]>::to_vec))
        .filter(|piece| !piece.is_empty())
        .collect();
    let lamp = |piece: &Clause| {
        let is = piece.iter().position(|word| has("is its like as", word));
        any(SCREENS, piece) && is.is_some_and(|is| any(LAMPS, &piece[is..]) && any(SCREENS, &piece[..is])) && only(piece, &[SCREENS, LAMPS, "like as bright"])
    };
    let eyes = |piece: &Clause| {
        let hurts = any("eyes", piece) && any(HURTS, piece) || any(SCREENS, piece) && any("blinds blinding burns hurts", piece);
        hurts && only(piece, &[SCREENS, HURTS, "eyes eye bright"])
    };
    // "It's 2am" and "the sun comes in" say why.
    let hour =
        |piece: &Clause| only(piece, &["night late midnight evening morning"]) || piece.iter().all(|word| wish::is_idle(word) || word.ends_with("am") || word.ends_with("pm"));
    let sun = |piece: &Clause| any("sun sunlight sunny", piece) && !any(ORDERS, piece) && !any(SCREENS, piece);
    let went = |piece: &Clause| any("dark dim grey gray dimmed", piece) && only(piece, &[SCREENS, PICTURE, "dark dim grey gray dimmed went got gone turned became suddenly"]);
    let down = |piece: &Clause| {
        any("down darker dimmer softer", piece) && only(piece, &[SCREENS, VERBS, "down right all lights light darker dimmer softer"]) && any(SCREENS, piece)
            || only(piece, &["darker dimmer be must needs has"]) && any("darker dimmer", piece)
    };
    let up = |piece: &Clause| {
        any("up brighter", piece) && any(SCREENS, piece) && only(piece, &[SCREENS, VERBS, "up right all brighter"])
            || only(piece, &["brighter be must needs has"]) && any("brighter", piece)
    };
    let full = |piece: &Clause| (any("full maximum max most", piece) && any("light brightness", piece)) && only(piece, &[VERBS, SCREENS, "full maximum max most light brightness"]);
    let orders: Vec<&Clause> = pieces.iter().filter(|piece| down(piece) || up(piece) || full(piece)).collect();
    let why = |piece: &Clause| lamp(piece) || eyes(piece) || hour(piece) || sun(piece) || went(piece) || is_remark(piece);
    if !pieces.iter().all(|piece| orders.contains(&piece) || why(piece)) {
        return None;
    }
    match orders[..] {
        [] if pieces.iter().any(|piece| lamp(piece) || eyes(piece) && any(SCREENS, piece) && any("bright", piece)) => Some("dim the screen".into()),
        // Alone these are phrases already.
        [one] if pieces.len() > 1 || any("lights must", one) => Some(match () {
            _ if full(one) => "set the brightness to 100%".into(),
            _ if up(one) => "make the screen brighter".into(),
            _ => "dim the screen".into(),
        }),
        _ => None,
    }
}

/// "Quieter please, the baby sleeps": a plain order beside a reason that names
/// somebody or something of the desktop.
fn alone(clauses: &[Clause]) -> Option<String> {
    const STEPS: &str = "dim brighten louder quieter softer brighter darker dimmer bigger smaller larger wider thicker thinner up down off";
    const ABOUT: &str = "it volume sound music brightness screen display text letters font gaps borders border cursor pointer";
    let (told, orders): (Vec<&Clause>, Vec<&Clause>) = clauses.iter().partition(|clause| is_remark(clause) && !any(STEPS, clause));
    let [order] = orders[..] else { return None };
    // "It needs to come back in an hour" is a second order.
    if told.iter().any(|clause| any("back again hour hours minute minutes second seconds soon", clause)) {
        return None;
    }
    (!told.is_empty() && any(STEPS, order) && only(order, &[STEPS, ABOUT, VERBS])).then(|| order.join(" "))
}

/// "Quiet but not mute" is a step down and no silence.
fn hushed(clauses: &[Clause]) -> Option<String> {
    let [order, limit] = clauses else { return None };
    let low = any("quiet low soft softly", order) && only(order, &["quiet low soft softly volume sound music"]);
    let heard = has("not", &limit[0]) && only(limit, &["not mute muted silent silence off gone completely totally"]);
    (low && heard).then(|| "turn the volume down".into())
}

/// The request in clauses, without what they are for. `None` for a question.
fn clauses(request: &str) -> Option<Vec<Clause>> {
    const JOINS: &str = "because cause cuz bc cos coz since so but";
    if request.trim_end().ends_with('?') {
        return None;
    }
    let mut all: Vec<Clause> = vec![Vec::new()];
    let lower = request.to_lowercase();
    let leads = ["what i need is ", "what i want is ", "all i need is ", "all i want is "];
    let lead = leads.iter().find(|lead| lower.starts_with(**lead)).map_or(0, |lead| lead.len());
    for typed in request.get(lead..)?.split_whitespace() {
        let word = phrase::plain(close_edge(open_edge(typed)));
        // "So small" goes on, and "so the text is sharp" starts anew.
        let goes_on = word == "so" && all.last().is_some_and(|clause| clause.last().is_some_and(|last| has("is are was its looks not", last)));
        if has(JOINS, &word) && !goes_on {
            all.push(Vec::new());
        } else if let Some(number) = word.strip_suffix("hz").or_else(|| word.strip_suffix("fps")).filter(|number| is_number(number)) {
            all.last_mut()?.extend([number.to_string(), "hz".into()]);
        } else if !word.is_empty() {
            all.last_mut()?.extend(word.split(' ').map(String::from));
        }
        // "Screen down please my eyes are tired".
        let asked = has("please pls plz", &word) && all.last().is_some_and(|clause| clause.iter().filter(|word| !wish::is_idle(word)).count() > 1);
        if asked || typed.ends_with([',', '.', '!', ';', ':']) {
            all.push(Vec::new());
        }
    }
    // "I think the resolution is off".
    for clause in &mut all {
        if clause.len() > 3 && clause[0] == "i" && has("think guess believe", &clause[1]) {
            clause.drain(..2);
        }
        // "It only runs at 60" and "I can never find it" are about now.
        for at in (1..clause.len()).rev() {
            if clause[at - 1] == "only" && clause[at] == "runs" || clause[at - 1] == "can" && clause[at] == "never" {
                clause.remove(at - usize::from(clause[at] == "runs"));
            }
        }
    }
    all.retain(|clause| !clause.is_empty());
    if all.first().is_none_or(|first| has(QUESTIONS, &first[0])) {
        return None;
    }
    Some(all.into_iter().map(|clause| in_digits(without_purpose(clause))).collect())
}

fn is_number(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_digit()) && word.trim_end_matches('%').parse::<f64>().is_ok()
}

/// "Seventy five" as "75".
fn in_digits(words: Clause) -> Clause {
    let mut out: Clause = Vec::new();
    for word in words {
        let word = crate::slot::number_word(&word).map_or(word, String::from);
        let word = if word == "zero" { "0".into() } else { word };
        let ten = out.last().and_then(|last| last.parse::<u32>().ok()).filter(|ten| (20..100).contains(ten) && ten % 10 == 0);
        match (ten, word.parse::<u32>()) {
            (Some(ten), Ok(one)) if (1..10).contains(&one) => *out.last_mut().expect("there is a last one") = (ten + one).to_string(),
            _ => out.push(word),
        }
    }
    out
}

/// "To save battery" and "for the movie" say what it is good for. They stand
/// behind the order, so what is in front has three words at least.
fn without_purpose(mut words: Clause) -> Clause {
    take(
        &mut words,
        &[
            "after the update",
            "since the update",
            "after an update",
            "after the restart",
            "after a restart",
            "since the restart",
        ],
    );
    const FOR: &str = "recording gaming games game reading coding work working presenting presentation presentations movies movie film films battery eyes streaming \
        writing drawing editing meeting talk class demo video calls testing studying stream window chat code page pages document documents text";
    let is_purpose = |at: &usize| match &words[*at..] {
        [to, does, ..] if to == "to" => has(DOES, does) && !has("want need have like going trying", &words[*at - 1]),
        // "Two sizes up for the text" is what it is about.
        [to, rest @ ..] if to == "for" && any("text", rest) && any("size sizes step steps point points", &words) => false,
        [to, rest @ ..] if to == "for" && !rest.is_empty() => rest.iter().take(3).any(|word| has(FOR, word)) && rest.len() < 5,
        // "1080p instead of 1440p". A device behind it is for `output`.
        [instead, of, size] => instead == "instead" && of == "of" && screen::is_size(std::slice::from_ref(size)),
        _ => false,
    };
    if let Some(at) = (2..words.len()).find(is_purpose) {
        words.truncate(at);
    }
    words
}

/// True for a clause that only says why: no order in it, and no other thing that
/// Makase sets. "I want to read code" is one too.
fn is_remark(clause: &[String]) -> bool {
    // "I'm on battery".
    if matches!(clause, [.., on, battery] if on == "on" && battery == "battery") && only(&clause[..clause.len() - 1], &[]) {
        return true;
    }
    // "So the battery lasts".
    if any("battery drains", clause) && only(clause, &["fast battery lasts last longer saves save low empty almost dying drains"]) {
        return true;
    }
    // "To 40, no, 50" takes the first one back.
    if clause.iter().any(|word| is_number(word)) || any("no wait actually sorry mean meant rather", clause) {
        return false;
    }
    // "I am reading a long page" and "the baby sleeps".
    let busy = matches!(clause, [i, doing, ..] if has("im were", i) && doing.len() > 4 && doing.ends_with("ing") && !has("going trying", doing));
    let busy = busy || matches!(clause, [i, am, doing, ..] if has("i we", i) && has("am are", am) && doing.len() > 4 && doing.ends_with("ing") && !has("going trying", doing));
    let somebody = clause.iter().find(|word| !has("the a my our", word)).is_some_and(|word| has(PEOPLE, word));
    if (busy || somebody) && !any(ORDERS, clause) && !any("want wants need needs please should", clause) {
        return true;
    }
    let plan = matches!(clause, [who, want, to, ..] if has("i we", who) && has("want need have like am", want) && to == "to");
    if plan && clause.get(3).is_some_and(|does| has(DOES, does)) && !any(ORDERS, &clause[4..]) {
        return true;
    }
    let asks = any(ORDERS, clause) || any("want need please pls wish should", clause);
    (plan && !any("have", &clause[1..2])) && clause.len() > 3 && !any(ORDERS, &clause[3..]) && cover::names_nothing(&clause[3..].join(" "))
        || !asks && cover::names_nothing(&clause.join(" "))
}

/// A remark about what happened before. It may name a thing, as the cat that
/// walked over the keyboard does, and it must not say how that is.
fn is_story(clause: &[String]) -> bool {
    let happened = |word: &String| has("sat hit fell ran went did got just stood put", word) || word.len() > 4 && word.ends_with("ed");
    clause.iter().any(happened) && !any(ORDERS, clause) && !any("is are too now", clause)
}

/// Every clause but these is a remark.
fn rest_says_why(clauses: &[Clause], about: &dyn Fn(&Clause) -> bool) -> bool {
    clauses.iter().all(|clause| about(clause) || is_remark(clause))
}

/// Which way the picture stands.
fn turn(clauses: &[Clause]) -> Option<String> {
    const TURNED: &str = "spun sideways upsidedown rotated tilted flipped turned crooked wrongway onside";
    const ROTATES: &str = "rotate flip unrotate unflip rotating rotation spin tilt tip";
    const DEGREES: &str = "90 180 270 0 degrees degree";
    const BACK: &str = "upright landscape normal straight horizontal horizontally usual original default regular level";
    const TELLS: &str = "stands degrees 90 180 after over is was are its got gets get went goes came looks look just somehow suddenly accidentally mistake now again still all me help ugh itself around round by whole";
    const KEYS: &[(&[&str], &str)] = &[
        (&["upside down", "on its head", "upsidedown"], "upsidedown"),
        (
            &["right way up", "right way round", "right way around", "right side up", "correct way up", "right way"],
            "upright",
        ),
        (&["wrong way up", "wrong way round", "wrong way around", "wrong way", "wrong side up"], "wrongway"),
        (&["on its side", "on the side", "on their side"], "onside"),
        (&["how it was", "as it was", "like it was", "the way it was", "like before", "how it should be"], "normal"),
        (&["counter clockwise", "anti clockwise", "anticlockwise"], "counterclockwise"),
    ];
    // "And the screen turned" behind a story is a clause of its own.
    let clauses: Vec<Clause> = clauses.iter().flat_map(|clause| clause.split(|word| word == "and").map(<[String]>::to_vec)).collect();
    let mut clauses: Vec<Clause> = clauses.into_iter().filter(|clause| !clause.is_empty()).collect();
    for clause in &mut clauses {
        for (runs, one) in KEYS {
            let before = clause.clone();
            if take(clause, runs) {
                let at = before.iter().zip(clause.iter()).take_while(|(one, other)| one == other).count();
                clause.insert(at, one.to_string());
            }
        }
    }
    let on_screen = |clause: &Clause| any(SCREENS, clause) || any(PICTURE, clause);
    let orders = |clause: &Clause| {
        clause
            .iter()
            .find(|word| has(VERBS, word) || has(ROTATES, word) || has(TURNED, word))
            .is_some_and(|word| !has(TURNED, word) && !has("want need have get got", word))
    };
    // "Toddler just turned the screen sideways": who did it is anybody.
    let complains = |clause: &Clause| {
        let Some(at) = clause.iter().position(|word| has(TURNED, word) || has(SCREENS, word) || has(PICTURE, word)) else {
            return false;
        };
        let tells =
            any("is was its stands got went looks somehow suddenly accidentally just are", clause) || any("turned rotated flipped tilted wrongway upsidedown stuck", clause);
        let is_turned = any(TURNED, clause) || any("stuck", clause) && any("portrait vertical", clause);
        // Only somebody who did it is a word of its own. The picture of a webcam is not ours.
        let who = at == 0
            || only(&clause[..at], &["help now suddenly somehow and"])
            || any("turned rotated flipped tilted spun", clause) && !any("is are", clause)
            || any("laptop computer", &clause[..at]);
        // "Turn the picture round, it's upside down".
        let named = on_screen(clause) || has("its it", &clause[0]) && any("turn rotate flip spin", &clauses.concat()) && clauses.iter().any(on_screen);
        named && is_turned && tells && !orders(clause) && at < 4 && who && only(&clause[at..], &[SCREENS, PICTURE, TURNED, TELLS, "left right stuck portrait vertical mode"])
    };
    let is_side = |clause: &Clause| any("landscape portrait", clause) && only(clause, &["landscape portrait mode back orientation again", VERBS]);
    let is_order = |clause: &Clause| {
        let turns = any("turn", clause) && any("picture image", clause) && (any("too also round around", clause) || clause.len() == 3)
            || any(ROTATES, clause)
            || any(TURNED, clause)
            || any("upright landscape portrait vertical left right match normal", clause) && !clause.is_empty();
        let known = only(
            clause,
            &[
                SCREENS,
                PICTURE,
                VERBS,
                ROTATES,
                TURNED,
                DEGREES,
                BACK,
                "back left right clockwise counterclockwise portrait vertical vertically mode orientation around round over again 2 undo match position stand too also",
            ],
        );
        // "Put it back" and "turn it" are about the screen only behind a remark on it.
        let about = turns && (on_screen(clause) || any(ROTATES, clause))
            || any("it its that this", clause)
            || any("position", clause) && any("normal", clause)
            || clause.len() < 3
            || is_side(clause);
        known && about && (orders(clause) || any("undo", clause) || any(BACK, clause) || any("back left right portrait vertical sideways onside", clause))
    };
    // "The monitor stands upright now" is why the picture has to follow.
    let stands = |clause: &Clause| any("stands standing mounted hung stood laid put", clause) && any("i ive we is stands", clause) && !any(ROTATES, clause) && any(SCREENS, clause);
    let complaint = clauses.iter().any(|clause| complains(clause) || stands(clause));
    let (mut told, ends): (Vec<&Clause>, Vec<&Clause>) = clauses.iter().filter(|clause| !complains(clause) && is_order(clause)).partition(|clause| orders(clause));
    // "Flip the picture so it's the right way up" has its end in the second clause.
    let end = if told.is_empty() { None } else { ends.first().copied() };
    if told.is_empty() {
        told = ends;
    }
    let orders = told;
    let turns = |clause: &&Clause| {
        any(ROTATES, clause) || on_screen(clause) && (any(TURNED, clause) || any("upright landscape portrait vertical position", clause))
        // "Back to landscape" can be nothing else.
        || is_side(clause)
    };
    if !(complaint || orders.iter().any(turns)) || orders.len() > 1 {
        return None;
    }
    if !clauses
        .iter()
        .all(|clause| complains(clause) || is_order(clause) || is_remark(clause) || is_story(clause) || stands(clause))
    {
        return None;
    }
    let to = |way: &str| Some(format!("rotate the screen {way}"));
    let Some(order) = orders.first() else {
        // Who stood the screen itself on its side wants the picture to go with it.
        let by_me = clauses.iter().filter(|clause| complains(clause)).any(|clause| has("i ive we weve", &clause[0]));
        return if by_me && !any("accidentally mistake somehow", &clauses.concat()) {
            Some("rotate the screen".into())
        } else {
            to("upright")
        };
    };
    let all = &[order.as_slice(), end.map_or(&[], |end| end.as_slice())].concat()[..];
    match all {
        _ if any("undo", all) => to("upright"),
        _ if any("unrotate unflip", all) => to("upright"),
        _ if any("counterclockwise", all) => to("counterclockwise"),
        _ if any("clockwise", all) => to("clockwise"),
        _ if any("left right", all) && any("180 upsidedown", all) => None,
        _ if any("left", all) => to("left"),
        _ if any("right", all) => to("right"),
        _ if any("upsidedown 180", all) => to("upside down"),
        _ if any("sideways portrait vertical vertically onside", all) => to("sideways"),
        _ if any("270", all) => to("270 degrees"),
        _ if any("90", all) => to("90 degrees"),
        _ if any(BACK, all) || any("back 0 wrongway", all) => to("upright"),
        // "It is upside down, fix it" and "turn it around".
        _ if complaint && any("round around over", all) => to("upright"),
        _ if complaint && any("fix correct reset restore return", all) => to("upright"),
        _ if any("around over", all) && !complaint => to("upside down"),
        _ if (any(ROTATES, all) || any("match turn", all)) && complaint => Some("rotate the screen".into()),
        _ => None,
    }
}

/// One picture on both screens, or one for each.
fn mirror(clauses: &[Clause]) -> Option<String> {
    const SAME: &str = "mirror mirrored mirroring duplicate duplicated duplicating clone cloned copy";
    const MORE: &str = "extend extended extending separate independent";
    const AROUND: &str =
        "second other external big extra projector tv television laptop laptops space room workspace 2 both each own different between onto stop no not dont instead off one something show";
    let about = |clause: &Clause| {
        (any(SAME, clause)
            || any(MORE, clause)
            || any(SCREENS, clause) && any("each both 2", clause) && any("different own", clause)
            || (any(SCREENS, clause) || any("desktop", clause)) && any("second extra", clause) && any("space room as", clause))
            && only(clause, &[SCREENS, "desktop desktops everything", SAME, MORE, AROUND, VERBS, "and"])
    };
    let orders: Vec<&Clause> = clauses.iter().filter(|clause| about(clause)).collect();
    let all: Clause = orders.iter().flat_map(|clause| clause.iter().cloned()).collect();
    // "I want my notes here and the slides there" says why.
    let places = |clause: &Clause| any("here", clause) && any("there", clause) && !any(ORDERS, clause);
    // "Mirroring is on, I don't want that".
    let unwanted = |clause: &Clause| any("dont", clause) && any("that it this", clause) && only(clause, &["dont"]);
    let short = |clause: &Clause| clause.len() < 4 && any("extend extended second extra", &all) && only(clause, &[SAME, MORE, "not dont no"]);
    if orders.is_empty()
        || !clauses
            .iter()
            .all(|clause| about(clause) || places(clause) || short(clause) || unwanted(clause) || is_remark(clause))
    {
        return None;
    }
    // To copy is mostly about a text or a file.
    if any("copy", &all) && !any("not no dont", &all) {
        return None;
    }
    let named = any(SCREENS, &all) || any("projector tv television desktop", &all) || any("mirror mirroring mirrored", &all);
    if !named || any("laptop", &all) && any("off", &all) {
        return None;
    }
    // "Not a copy" and "stop mirroring" take it away, and so does "don't extend".
    let at = |list: &str| all.iter().position(|word| has(list, word));
    // "I don't want the screen mirrored", "not a copy", "mirroring off".
    let refused = |list: &str| {
        clauses.iter().any(|clause| {
            if unwanted(clause) {
                return true;
            }
            let at = clause.iter().position(|word| has(list, word));
            at.is_some_and(|at| any("not dont no stop instead", &clause[..at]) || any("off", clause))
        })
    };
    match (at(SAME), at(MORE)) {
        (Some(_), None) if !refused(SAME) => (!any("space room own different", &all)).then(|| "mirror the screen".into()),
        (Some(_), Some(_)) if refused(MORE) && !refused(SAME) => Some("mirror the screen".into()),
        (Some(_), Some(_)) if !refused(SAME) => None,
        (None, _) if any("not dont no stop off", &all) => None,
        _ => Some("extend the screen".into()),
    }
}

/// The size of the picture. "1080p at 60" has the rate with it.
fn size(clauses: &[Clause]) -> Option<String> {
    const RES: &str = "resolution resolutions";
    const OWN: &str = "native normal default usual original right correct proper recommended regular sharp";
    const MOST: &str = "highest largest biggest max maximum best full";
    const OTHER: &str =
        "lower higher raise increase reduce decrease drop knock bump low high different another bigger larger smaller adjust less more up down too game games slow faster";
    const SEEN: &str = "blurry fuzzy stretched squashed squeezed unsharp pixelated";
    let value = |clause: &Clause| {
        let runs = (0..clause.len()).flat_map(|from| (from + 1..=clause.len().min(from + 7)).map(move |to| (from, to)));
        let is = |(from, to): &(usize, usize)| screen::is_size(&clause[*from..*to]) && !has("the a to at in and", &clause[*from]);
        runs.filter(is).max_by_key(|(from, to)| (to - from, *from))
    };
    // "The screen is at 1080p" tells how it is now.
    let is_now = |clause: &Clause| {
        clauses.len() > 1 && value(clause).is_some() && any("is its runs", clause) && only(clause, &[RES, SCREENS, "only still at stuck runs 1080p 1440p 4k 2k 720p"])
    };
    let named = clauses.iter().any(|clause| any(RES, clause) || is_now(clause));
    let mut found: Option<String> = None;
    let mut target: Option<&str> = None;
    for clause in clauses {
        // "I don't want 4k, use 1080p".
        if clauses.len() > 1
            && any("dont not", clause)
            && (value(clause).is_some() || any(RES, clause))
            && only(clause, &[RES, SCREENS, VERBS, "dont not like 4k 1080p 1440p 720p 2k"])
        {
            continue;
        }
        if is_now(clause) {
            continue;
        }
        let mut left = clause.clone();
        let mut here = None;
        // "One step down".
        if any("step steps notch notches", &left) {
            left.retain(|word| !has("1 2 3 step steps notch notches", word));
        }
        if let Some((from, to)) = value(&left) {
            here = Some(left[from..to].join(" "));
            left.drain(from..to);
            // "From 1440p to 1080p".
            if from > 0 && left.get(from - 1).is_some_and(|word| word == "from") {
                let (from, to) = value(&left)?;
                here = Some(left[from..to].join(" "));
                left.drain(from..to);
            } else if let Some((from, to)) = value(&left).filter(|(from, _)| *from > 0 && left[from - 1] == "from") {
                left.drain(from..to);
            }
        }
        // "Give me the native one".
        let is_one = here.is_none() && named && (any(OWN, clause) || any(MOST, clause)) && left.last().is_some_and(|last| last == "1");
        if is_one {
            left.pop();
        }
        let about = is_one
            || here.is_some()
            || named && only(clause, &[OWN, MOST]) && (any(OWN, clause) || any(MOST, clause))
            || any(RES, clause)
            || named && (any("it", clause) || any(SEEN, clause));
        if !about {
            if is_remark(clause) {
                continue;
            }
            return None;
        }
        if !only(
            &left,
            &[
                RES,
                SCREENS,
                VERBS,
                OWN,
                MOST,
                OTHER,
                SEEN,
                WRONG,
                "back can handle has size pixels hertz hz refresh rate everything picture again got enough text letters",
            ],
        ) {
            return None;
        }
        // A screen that runs at 60 is no size, and one value is all there is.
        if here.is_some() && found.is_some() || left.iter().any(|word| is_number(word)) {
            return None;
        }
        let asked = match () {
            _ if any(MOST, clause) => Some("max"),
            _ if any(OWN, clause) || any("back fix correct reset restore", clause) => Some("native"),
            _ if any(OTHER, clause) || any("change", clause) => Some(""),
            _ if any(WRONG, clause) || any(SEEN, clause) => Some("native"),
            _ => None,
        };
        // "It is too low, set it to the maximum" ends in what is wanted.
        target = asked.filter(|asked| !asked.is_empty()).or(target).or(asked);
        found = found.or(here);
    }
    let all = clauses.concat();
    if let Some(size) = found {
        let on_screen = named || any(SCREENS, &all) || any("everything", &all) || any("go switch it use give want", &all) || size.contains(" hz");
        return on_screen.then(|| format!("set the resolution to {size}"));
    }
    match target.filter(|_| named)? {
        "" => Some("change the resolution".into()),
        own => Some(format!("set the resolution to {own}")),
    }
}

/// How often the screen draws the picture.
fn rate(clauses: &[Clause]) -> Option<String> {
    const MOST: &str = "highest fastest max maximum best full top smoothest";
    const OTHER: &str = "raise increase higher lower reduce decrease drop bump change faster slower different another up down adjust low high fast slow too";
    const SEEN: &str = "choppy laggy stutters stuttering jerky flickers flickering flicker smooth smoother smoothest";
    let all = clauses.concat();
    let has_rate =
        any("refresh hz hertz fps", &all) || any("rate", &all) && any(SCREENS, &all) || any("stuck runs", &all) && any(SCREENS, &all) && all.iter().any(|word| is_number(word));
    if !has_rate {
        return None;
    }
    let about = |clause: &Clause| {
        any("refresh rate hz hertz fps", clause)
            || any("it", clause) && any(VERBS, clause)
            || (any(SCREENS, clause) || any("stuck runs is", clause) || any(VERBS, clause)) && clause.iter().any(|word| is_number(word))
    };
    let known = |clause: &Clause| {
        clause.iter().all(|word| is_number(word))
            || only(
                &clause.iter().filter(|word| !is_number(word)).cloned().collect::<Vec<_>>(),
                &[
                    SCREENS,
                    VERBS,
                    MOST,
                    OTHER,
                    SEEN,
                    WRONG,
                    "refresh rate hz hertz fps possible can handle supports mode back again stuck enough battery as goes does runs bought paid got",
                ],
            )
    };
    let seen = |clause: &Clause| only(clause, &[SCREENS, PICTURE, SEEN, "scrolling mouse motion games game slow"]);
    if !clauses.iter().all(|clause| about(clause) && known(clause) || seen(clause) || is_remark(clause)) {
        return None;
    }
    // "My screen only runs at 60, set it to 144", "144 hz is too much, use 60".
    let counts = |clause: &Clause| clause.iter().any(|word| is_number(word));
    let is_now = |clause: &Clause| counts(clause) && (any("runs stuck", clause) || any("is its", clause) && any("too at only", clause)) && !any(VERBS, clause);
    let next = clauses.iter().any(|clause| counts(clause) && !is_now(clause));
    let orders: Clause = clauses
        .iter()
        .filter(|clause| about(clause) && !(next && is_now(clause)))
        .flat_map(|clause| clause.iter().cloned())
        .collect();
    let mut numbers: Vec<(usize, &String)> = orders.iter().enumerate().filter(|(_, word)| is_number(word)).collect();
    // "From 60 to 75", and "it is stuck at 60".
    numbers.retain(|(at, _)| *at == 0 || orders[at - 1] != "from" && !any("stuck", &orders[at.saturating_sub(2)..*at]));
    // "I bought a 240 hz monitor, make it run at 240".
    numbers.dedup_by(|(_, one), (_, other)| one == other);
    match numbers[..] {
        [(_, one)] => Some(format!("set the refresh rate to {one}")),
        [] if any(MOST, &orders) || find(&orders, &["as", "high", "as"]).is_some() || find(&orders, &["as", "fast", "as"]).is_some() => Some("set the refresh rate to max".into()),
        [] if any(OTHER, &orders) || any(VERBS, &orders) => Some("change the refresh rate".into()),
        _ => None,
    }
}

/// The words without the screen that something is on: "on this big screen".
fn without_place(mut words: Clause) -> Clause {
    for at in 0..words.len() {
        if !has("on across over in", &words[at]) {
            continue;
        }
        let long = words[at + 1..]
            .iter()
            .take_while(|word| has("my the this that a such 4k", word) || has(SIZED, word))
            .count();
        if words.get(at + 1 + long).is_some_and(|word| has(SCREENS, word) || has("tv laptop computer projector", word)) {
            words.drain(at..at + long + 2);
            break;
        }
    }
    words
}

/// How big the mouse pointer is.
fn cursor(clauses: &[Clause]) -> Option<String> {
    const ARROW: &str = "cursor pointer arrow";
    const BIG: &str = "bigger larger big large huge giant enormous massive increase enlarge grow raise visible twice double easier";
    const SMALL: &str = "microscopic minuscule smaller small tiny tinier shrink reduce decrease lower little";
    const LOST: &str = "find see lose losing lost spot invisible missing disappeared gone vanished";
    const USUAL: &str = "normal default usual original regular standard";
    const MAY: &str = "mouse size keep keeps cant cannot barely hardly never pixels pixel px back reset restore again always up down where again got";
    let mut clauses: Vec<Clause> = clauses.iter().cloned().map(|clause| without_from(&without_place(clause))).collect();
    for clause in &mut clauses {
        // "The mouse one" is no number.
        if matches!(clause.as_slice(), [.., thing, one] if has("mouse little big small", thing) && one == "1") {
            clause.pop();
        }
        if take(clause, &["how it was", "as it was", "like it was", "the way it was", "like before"]) {
            clause.push("normal".into());
        }
    }
    let all = clauses.concat();
    let named =
        any(ARROW, &all) || any("mouse", &all) && (any("bigger larger huge big tiny small smaller", &all) || any("find lose losing lost", &all)) && !any("size pixels", &all);
    if !named || any("not", &all) {
        return None;
    }
    let about = |clause: &Clause| any(ARROW, clause) || any("mouse it", clause) || any(USUAL, clause) && only(clause, &[USUAL, "back size again reset"]);
    let known = |clause: &Clause| {
        clause
            .iter()
            .all(|word| is_number(word) || only(std::slice::from_ref(word), &[ARROW, BIG, SMALL, LOST, USUAL, MAY, VERBS, "bit much"]))
    };
    if !clauses.iter().any(&about)
        || !clauses
            .iter()
            .all(|clause| about(clause) && known(clause) || is_remark(clause) || matches!(clause.as_slice(), [it, does, ..] if it == "it" && has("covers hides blocks", does)))
    {
        return None;
    }
    let all: Clause = clauses.iter().filter(|clause| about(clause)).flat_map(|clause| clause.iter().cloned()).collect();
    let numbers: Vec<&String> = all.iter().filter(|word| is_number(word)).collect();
    if let [one] = numbers[..] {
        let is_step = any("by", &all) || any("bigger larger smaller", &all);
        return (!is_step).then(|| format!("set the cursor size to {one}"));
    }
    if !numbers.is_empty() {
        return None;
    }
    if any(USUAL, &all) || any("reset restore", &all) {
        return Some(format!("set the cursor size to {}", screen::CURSOR_USUAL));
    }
    // "It is too big" asks for the other way, and an order behind it says so itself.
    let tells = |at: usize| {
        all[..at].iter().rev().take(4).any(|word| has("is too so its looks way got", word))
            && !has("bigger larger smaller shrink reduce decrease lower increase enlarge grow raise", &all[at])
    };
    let way = |list: &str| (0..all.len()).rfind(|at| has(list, &all[*at])).map(|at| (at, tells(at)));
    // "Cursor size up".
    if any("size", &all) && way(BIG).is_none() && way(SMALL).is_none() && any("up down", &all) {
        return Some(format!("make the cursor {}", if any("up", &all) { "bigger" } else { "smaller" }));
    }
    match (way(BIG), way(SMALL)) {
        (Some((_, false)), None | Some((_, true))) | (None, Some((_, true))) => Some("make the cursor bigger".into()),
        (None | Some((_, true)), Some((_, false))) | (Some((_, true)), None) => Some("make the cursor smaller".into()),
        (None, None) if any(LOST, &all) => Some("make the cursor bigger".into()),
        _ => None,
    }
}

/// A clause in two where "and" has an order behind it.
fn at_orders(clause: &[String], orders: &str) -> Vec<Clause> {
    let at = clause.windows(2).position(|two| two[0] == "and" && has(orders, &two[1]));
    match at.filter(|at| *at > 0) {
        Some(at) => vec![clause[..at].to_vec(), clause[at + 1..].to_vec()],
        None => vec![clause.to_vec()],
    }
}

/// The words people have for a device, as the sound server would say them. Where
/// somebody sits is the computer: "play it here".
fn as_devices(clause: &Clause) -> Clause {
    let mut out: Clause = Vec::new();
    for (at, word) in clause.iter().enumerate() {
        let last = out.last().map_or("", String::as_str);
        match word.as_str() {
            slip if slip.len() > 5 && request::is_slip(slip, &["through"]) => out.push("through".into()),
            slip if slip.len() > 6 && request::is_slip(slip, &["headphones"]) => out.push("headphones".into()),
            "telly" | "tele" => out.push("tv".into()),
            "computer" | "pc" | "machine" => out.push("laptop".into()),
            // "From the speakers here", and "play it here".
            "here" if at + 1 == clause.len() && has("speakers speaker", last) => {
                out.pop();
                out.extend(["laptop".into(), "speakers".into()]);
            }
            "here" if at + 1 == clause.len() && at > 1 => out.push("laptop".into()),
            _ => out.push(word.clone()),
        }
    }
    // "The speakers of the laptop".
    if let Some(at) = (1..out.len()).find(|at| out[*at] == "of" && screen::is_speaker(&out[at - 1])) {
        let of = out[at + 1..].iter().position(|word| !has("the my this", word)).map(|more| at + 1 + more);
        if let Some(of) = of.filter(|of| screen::is_output(&out[*of])) {
            let device = out.remove(of);
            out.drain(at..of);
            out.insert(at - 1, device);
        }
    }
    out
}

/// The sound comes from where it should not, and nobody says where it should:
/// "it is talking through the tv", "get the sound off the tv".
fn elsewhere(clauses: &[Clause]) -> Option<String> {
    const NOISE: &str = "sound audio music noise it everything";
    const COMES: &str = "coming comes come talking talks playing plays singing out through from of on over";
    let orders: Vec<Clause> = clauses
        .iter()
        .map(as_devices)
        .filter(|clause| clause.iter().any(|word| screen::is_output(word)) || any("wrong", clause) || !is_remark(clause))
        .collect();
    let [only_one] = &orders[..] else { return None };
    let tells = any("coming comes talking talks playing plays singing", only_one);
    let wrong = any("wrong", only_one) && any("speaker speakers device output thing place one 1", only_one);
    if tells && wrong && any("sound audio music noise it", only_one) && only(only_one, &[NOISE, COMES, "wrong speaker speakers device output thing place 1"]) {
        return Some("switch the sound output".into());
    }
    if wrong && only(only_one, &["wrong speaker speakers output"]) {
        return Some("switch the sound output".into());
    }
    let device = only_one.iter().position(|word| screen::is_output(word))?;
    let before = |list: &str| any(list, &only_one[..device]);
    let last = only_one[..device].iter().rev().find(|word| !has("the my", word)).map_or("", String::as_str);
    let takes_off = before("get take keep pull") && has("off from", last) || before("dont") && before("want need like") && has("on from through", last);
    let others: Clause = only_one.iter().filter(|word| !screen::is_output(word)).cloned().collect();
    let about = before(NOISE) && only(&others, &[NOISE, COMES, "off take keep pull dont back still again"]);
    // The laptop is where it goes, so that cannot be where it should not be.
    let away = any("tv television hdmi monitor projector bluetooth", only_one) && !any("laptop builtin built", only_one);
    (about && away && (takes_off || tells && before("through from on over") && !any("not no", only_one))).then(|| "play the sound on the built-in speakers".into())
}

/// Which microphone is used. The words for the devices stand as they do for the
/// outputs, beside one for a microphone.
fn input(clauses: &[Clause]) -> Option<String> {
    const MICS: &str = "mic mics microphone microphones";
    // "Record with the usb mic" starts a recording.
    let all = clauses.concat();
    if any("record", &all) && !any("me voice", &all) {
        return None;
    }
    if !any(MICS, &all) || any("on off up down", &clauses.concat()) {
        return None;
    }
    let bare = |clause: &Clause| {
        clause
            .iter()
            .filter(|word| !has(MICS, word) && !has("1 input me us them they people voice record", word))
            .map(|word| if has("normal usual default", word) { "builtin".to_string() } else { word.clone() })
            .collect::<Clause>()
    };
    let clauses: Vec<Clause> = clauses.iter().map(bare).filter(|clause| !clause.is_empty()).collect();
    let is_known = |word: &str| screen::is_output(word) || has("webcam camera other", word);
    device(&clauses, &is_known, true).map(|words| format!("use the {words} mic"))
}

/// Where the sound comes out.
fn output(clauses: &[Clause]) -> Option<String> {
    let clauses: Vec<Clause> = clauses.iter().map(as_devices).collect();
    device(&clauses, &screen::is_output, false).map(|words| format!("play the sound on the {words}"))
}

/// The one device that is wanted. `is_mic` is for a microphone, and then a word
/// for it is there already.
fn device(clauses: &[Clause], is_device: &dyn Fn(&str) -> bool, is_mic: bool) -> Option<String> {
    const NOISE: &str = "noise sound audio music song songs sounds output call";
    const MOVES: &str =
        "swap keep took take set change switch put use play route send move transfer direct redirect output want need have hear listen make get fix let give prefer";
    const COMES: &str = "talking talks singing uses comes come coming came plays playing goes going is are its still hear hearing has making";
    const MAY: &str = "film movie video using them everything nothing sound audio device wrong back over through onto via out not instead of rather than from and but or switch itself connected plugged paired again should must off no but all dont stop in";
    /// One device, and how the clause has it.
    struct Named {
        words: String,
        wanted: bool,
        now: bool,
        /// Only "from" stands before it, which can be either.
        from: bool,
    }
    let mut all: Vec<Named> = Vec::new();
    let (mut heard, mut bare) = (is_mic, false);
    let clauses: Vec<Clause> = clauses.iter().flat_map(|clause| at_orders(clause, MOVES)).collect();
    for clause in &clauses {
        let verb = clause.iter().position(|word| has(MOVES, word) || has(COMES, word));
        // "The speakers play it" tells how it is.
        let plays = verb.is_some_and(|at| clause[at] == "play" && clause[..at].iter().any(|word| is_device(word)));
        let is_order = any("should must", clause) || !plays && verb.is_some_and(|at| has(MOVES, &clause[at]) && clause[at] != "hear");
        let tells = !is_order && (plays || any(COMES, clause));
        // "Don't play it on the tv", "I took off my headphones".
        let never = any("dont took", clause) || has("stop not", &clause[0]);
        // "The tv should be silent".
        let must = !is_mic && any("should must", clause);
        let (mut left, mut at) = (Clause::new(), 0);
        let mut named: Vec<Named> = Vec::new();
        while at < clause.len() {
            let mut long = clause[at..].iter().take_while(|word| is_device(word)).count();
            // "Keep the screen on" is about the picture, and "on the screen" can be about its speakers.
            let placed = || {
                clause[..at]
                    .iter()
                    .rev()
                    .find(|word| !has("the my a this", word))
                    .is_some_and(|word| has("on to through from over via onto of not", word))
            };
            if long == 1 && has("screen display", &clause[at]) && !placed() {
                long = 0;
            }
            if long == 0 {
                if !(must && has("silent quiet", &clause[at])) {
                    left.push(clause[at].clone());
                }
                at += 1;
                continue;
            }
            let words = clause[at..at + long].join(" ");
            let before: Clause = clause[..at].iter().rev().filter(|word| !has("the my a this", word)).take(2).cloned().collect();
            let last = before.first().map_or("", String::as_str);
            // "Out of the wrong speaker" names none.
            if last == "wrong" {
                return None;
            }
            // "Not on the tv".
            let apart = clause[..at]
                .iter()
                .rev()
                .find(|word| !has("the my a this on to through over via onto", word))
                .is_some_and(|word| word == "not");
            // "The speakers off and the headphones on".
            let off = clause.get(at + long).is_some_and(|word| word == "off") || must && any("silent quiet", &clause[at + long..]);
            let refused = apart || off || last == "not" || last == "of" && before.get(1).is_some_and(|word| word == "instead") || last == "than" || last == "without";
            // "Play it from the tv", and "take it off the tv".
            // "I want it from the computer" is where it should come from.
            let wants = any("want need like prefer", &clause[..at]) && !never;
            let taken = last == "from" && any("take took get pull", &clause[..at]);
            let from = last == "off" || never || last == "from" && !wants;
            // "My headphones are connected" says where it should be.
            let ready = (any("plugged connected paired", clause) || clause.ends_with(&["in".into()]) || clause.ends_with(&["on".into()]) && any("are is", clause))
                && !any("still took", clause);
            // "I hear nothing in my headphones" is where it should be.
            let silent = tells && (any("nothing", &clause[..at]) || any("no nothing", clause) && any(NOISE, clause)) || ready;
            named.push(Named {
                words,
                wanted: if tells || ready { refused || silent } else { !refused && !from },
                now: if tells || ready { !(refused || silent) } else { refused || from },
                from: from && last == "from" && !tells && !never && !taken,
            });
            at += long;
        }
        // "Headphones, not the speakers" names no sound and can be nothing else.
        // "Switch the speakers to the tv" ends in where it should go.
        if let [first, second] = &mut named[..] {
            if is_order && first.wanted && second.wanted && !any("and both", clause) && any("switch change move", clause) {
                (first.wanted, first.now) = (false, true);
            }
        }
        heard |= must
            || any("hear talking singing", clause)
            || clauses.len() > 1 && any("play", clause) && any("it", clause)
            || any(NOISE, clause)
            || any("route dac amp soundbar receiver stereo", clause)
            || clause.iter().any(|word| screen::is_speaker(word));
        if named.is_empty() {
            let about = only(clause, &[NOISE, COMES, MAY, MOVES]);
            if !about && !is_remark(clause) {
                return None;
            }
        } else if !only(&left, &[NOISE, COMES, MAY, MOVES]) {
            return None;
        } else {
            // "Laptop speakers please" wants them, and there is no other word.
            bare = clauses.len() == 1 && left.iter().all(|word| has("the my please pls plz now", word));
        }
        all.append(&mut named);
    }
    if !heard {
        return None;
    }
    // "Audio from the laptop speakers again" has no other place in it.
    if let [one] = &mut all[..] {
        one.wanted |= one.from;
        one.now &= !one.from;
    }
    let wanted: Vec<&Named> = all.iter().filter(|one| one.wanted).collect();
    let words = clauses.concat();
    match wanted[..] {
        [one] => {
            let moves = is_mic && !any("nothing no connected plugged", &words)
                || all.iter().any(|other| other.words != one.words)
                || any("keep again should output back switch move change swap everything route send transfer put use set play fix wrong instead", &words) && !any("nothing no connected plugged", &words)
                // "My headset is plugged in but I hear nothing".
                || any("connected plugged", &words) && any("nothing", &words);
            let moves = moves || !is_mic && bare && one.words.split(' ').any(screen::is_speaker);
            let fits = moves && !all.iter().any(|other| other.now && other.words == one.words);
            fits.then(|| one.words.replace("builtin", "built-in"))
        }
        _ => None,
    }
}

/// A part of the whole in words: "a quarter".
fn part(words: &[String]) -> Option<(usize, &'static str)> {
    const PARTS: &[(&[&str], &str)] = &[
        (&["3", "quarters"], "75"),
        (&["2", "thirds"], "66"),
        (&["quarter"], "25"),
        (&["third"], "33"),
        (&["halfway"], "50"),
    ];
    PARTS.iter().find_map(|(run, per)| find(words, run).map(|at| (at, *per)))
}

/// "From 80 to 50" without where it is now.
fn without_from(words: &[String]) -> Clause {
    let at = words.windows(3).position(|some| some[0] == "from" && is_number(&some[1]) && some[2] == "to");
    at.map_or_else(|| words.to_vec(), |at| [&words[..at], &words[at + 2..]].concat())
}

/// "Turn everything up to 11" is from a film, and it means all the way.
fn eleven(clauses: &[Clause]) -> Option<String> {
    let [order] = clauses else { return None };
    let fits = find(order, &["up", "to", "11"]).is_some() && only(order, &["turn crank everything it up to 11 volume sound music audio"]);
    (fits && any("everything volume sound music audio it", order)).then(|| "set the volume to 100%".into())
}

/// The light of the screen by so much, and "a quarter" of it or of the volume.
fn light(clauses: &[Clause], here: &Here) -> Option<String> {
    const LIGHT: &str = "brightness brighter darker dimmer dim brighten darken";
    const LOUD: &str = "volume sound";
    const MAY: &str = "up down by percent more less higher lower raise increase decrease reduce drop bump boost of level quarter quarters third thirds halfway";
    // "Too bright, go down to 40" and "quieter please, 15" have the number apart.
    let feels = |clause: &Clause, list: &str, thing: &str| {
        (any(list, clause) || any("high low", clause) && any(thing, clause))
            && only(clause, &[list, thing, "high low not too out outside so again still"])
            && !any("dont no", clause)
    };
    if let [feel, next] = clauses {
        let to: Vec<&String> = next.iter().filter(|word| is_number(word)).collect();
        let rest: Clause = next.iter().filter(|word| !is_number(word)).cloned().collect();
        let thing = match () {
            _ if feels(feel, "bright brighter dark darker dim dimmer", "brightness screen display monitor") => Some("brightness"),
            _ if feels(feel, "loud louder quiet quieter soft softer", "volume sound music song") => Some("volume"),
            _ => None,
        };
        if let (Some(thing), [to], true) = (
            thing,
            &to[..],
            only(&rest, &[VERBS, "down up percent"]) && !any("by", next) && !(any("up down", next) && !any("to", next)),
        ) {
            return Some(format!("set the {thing} to {}%", to.trim_end_matches('%')));
        }
    }
    let is_about = |clause: &Clause| any(LIGHT, clause) || any(LOUD, clause);
    let orders: Vec<&Clause> = clauses.iter().filter(|clause| is_about(clause)).collect();
    // "Turn it down to a quarter" is about what "turn it down to 25%" is.
    if let ([only_one], true) = (clauses, orders.is_empty()) {
        let (at, per) = part(only_one)?;
        let fits = only(only_one, &["turn it up down to quarter quarters third thirds halfway 2 3"]) && any("it", only_one) && any("to", only_one);
        let way = only_one[..at].iter().find(|word| has("up down", word))?;
        return fits.then(|| format!("turn it {way} to {per}%"));
    }
    let [order] = orders[..] else { return None };
    // "The volume is at 80, make it 40" has the new one behind it.
    if let ([now, next], Some(thing)) = (clauses, order.iter().find(|word| has("volume sound brightness", word))) {
        let to: Vec<&String> = next.iter().filter(|word| is_number(word)).collect();
        let words: Clause = now.iter().chain(next).filter(|word| !is_number(word)).cloned().collect();
        if let ([to], true) = (
            &to[..],
            any("is", now) && any("it want", next) && only(&words, &[LIGHT, LOUD, VERBS, SCREENS, "percent"]) && !any("by", next),
        ) {
            return now.iter().any(|word| is_number(word)).then(|| format!("set the {thing} to {to}"));
        }
    }
    let order = &without_from(order);
    let numbers: Vec<(usize, i64)> = order
        .iter()
        .enumerate()
        .filter_map(|(at, word)| Some((at, word.trim_end_matches('%').parse().ok()?)))
        .collect();
    let rest: Clause = order.iter().filter(|word| !is_number(word)).cloned().collect();
    if !only(&rest, &[LIGHT, LOUD, MAY, SCREENS, VERBS]) || !rest_says_why(clauses, &is_about) {
        return None;
    }
    let is_light = any(LIGHT, order);
    if is_light && any(LOUD, order) {
        return None;
    }
    if let Some((_, per)) = part(order) {
        let thing = if is_light { "brightness" } else { "volume" };
        // "Turn it down a quarter" is a step.
        return (any("to at of", order) || numbers.is_empty() && order.len() < 4).then(|| format!("set the {thing} to {per}%"));
    }
    let [(at, by)] = numbers[..] else { return None };
    let before = at.checked_sub(1).map_or("", |at| order[at].as_str());
    let up = any("up brighter brighten raise increase boost bump higher more", order);
    let down = any("down darker dimmer dim darken lower decrease reduce drop less", order);
    // "Turn up the volume 20" is no volume of 20, which may be less than it is.
    let is_more = || order[..at].iter().any(|word| has("up down raise increase boost bump lower decrease reduce drop", word)) && has("brightness volume sound", before);
    let is_step = before == "by" || has("up down", before) || is_more() || order[at + 1..].iter().any(|word| has("brighter darker dimmer more less up down higher lower", word));
    // "Volume thirty five percent".
    if !is_step
        && !any("is", order)
        && !(before == "at" && any("up down", order))
        && only(&rest, &["to at up down percent level brightness", LOUD, VERBS])
        && (0..=100).contains(&by)
    {
        return Some(format!("set the {} to {by}%", if is_light { "brightness" } else { "volume" }));
    }
    if !is_light || !is_step || up == down || has("to at", before) || !(1..=100).contains(&by) {
        return None;
    }
    let out = here.sys.ask("omarchy", &argv(&["brightness", "display"])).ok().filter(|out| out.ok)?;
    let now: i64 = out.stdout.trim().trim_end_matches('%').parse().ok()?;
    Some(format!("set the brightness to {}%", (if up { now + by } else { now - by }).clamp(1, 100)))
}

/// The size of all the letters, by so many sizes or to how it was.
fn text(clauses: &[Clause], here: &Here) -> Option<String> {
    const TEXT: &str = "text font fonts letters writing textsize fontsize";
    const UP: &str = "bigger larger up increase raise enlarge grow bump boost";
    const DOWN: &str = "smaller down decrease reduce lower shrink";
    let orders: Vec<&Clause> = clauses.iter().filter(|clause| any(TEXT, clause)).collect();
    let [order] = orders[..] else { return None };
    const USUAL: &str = "usual normal default original regular standard";
    let is_back = |clause: &[String]| (any(USUAL, clause) || any("reset", clause)) && only(clause, &[TEXT, USUAL, VERBS, "back size reset again"]);
    // "My text got huge, back to normal". "Text me at the usual time" is for a person.
    let got = |clause: &[String]| only(clause, &[TEXT, SIZED, "got became"]);
    let back = is_back(order) && rest_says_why(clauses, &|clause| any(TEXT, clause)) || matches!(clauses, [first, next] if got(first) && first == order && is_back(next));
    if back && !any("me us time", &clauses.concat()) {
        return Some("text size back to normal".into());
    }
    let numbers: Vec<i64> = order.iter().filter_map(|word| word.parse().ok()).collect();
    let rest: Clause = order.iter().filter(|word| !is_number(word)).cloned().collect();
    let [by @ 1..=6] = numbers[..] else { return None };
    let counted = any("size sizes step steps point points notch notches pt px by", order) || any("up down", order);
    let way = match (any(UP, order), any(DOWN, order)) {
        (true, false) => by,
        (false, true) => -by,
        _ => return None,
    };
    let known = only(
        &rest,
        &[TEXT, UP, DOWN, VERBS, SCREENS, "size sizes step steps point points notch notches pt px by everywhere"],
    );
    if !counted || !known || any("to at", order) || !rest_says_why(clauses, &|clause| any(TEXT, clause)) {
        return None;
    }
    Some(format!("set the text size to {}", look::text_now(here)? + way))
}

/// "Back to normal size" after everything got big. A window that fills the screen
/// has a size to go back to as well, and then that is meant.
fn usual_size(clauses: &[Clause], here: &Here) -> Option<String> {
    const USUAL: &str = "normal usual regular default original standard old previous";
    const SIZE: &str = "size sizes scale scaling zoom";
    const MAY: &str = "gone got went back everything screen screens display monitor things all again reset restore return too big huge small tiny";
    let all = clauses.concat();
    // "Everything got tiny, back to normal".
    if let [got, back] = clauses {
        let is_all = any("everything things screen screens", got) && any(SIZED, got) && only(got, &["everything things screen screens got gone went became", SIZED]);
        if is_all && any("back", back) && any(USUAL, back) && only(back, &[USUAL, "back", VERBS]) {
            return Some("everything back to the usual size".into());
        }
    }
    let clauses: Vec<Clause> = clauses.iter().filter(|clause| !is_story(clause)).cloned().collect();
    let about = |clause: &Clause| only(clause, &[USUAL, SIZE, MAY, VERBS, "how was before"]);
    let asks = any(SIZE, &all) && (any(USUAL, &all) || find(&all, &["how", "it", "was"]).is_some()) || any("reset", &all) && any("scale scaling zoom", &all);
    if !asks || !rest_says_why(&clauses, &about) || !clauses.iter().any(|clause| about(clause) && any(SIZE, clause)) {
        return None;
    }
    let is_full = || hypr::active(here.sys).ok().flatten().is_some_and(|window| window.full > 0);
    if any("scale scaling zoom", &all) {
        return Some("the scale back to normal".into());
    }
    let is_screen = any("everything screen display monitor things", &all);
    (is_screen || !is_full()).then(|| "everything back to the usual size".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;

    fn read(request: &str) -> String {
        plainly(request, &Kit::new().here()).map_or_else(|| "none".into(), |order| if order.guess { format!("{}?", order.text) } else { order.text })
    }

    fn all(list: &[(&str, &str)]) {
        let wrong: Vec<String> = list
            .iter()
            .filter(|(request, order)| read(request) != *order)
            .map(|(request, order)| format!("{request}: {} and not {order}", read(request)))
            .collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn what_is_wrong_with_the_screen_says_which_way_it_goes() {
        all(&[
            ("the screen is upside down", "rotate the screen upright"),
            ("everything is upside down help", "rotate the screen upright"),
            ("toddler just turned the screen sideways, put it back", "rotate the screen upright"),
            ("my cat stepped on the keyboard and the screen turned", "rotate the screen upright"),
            ("my display is rotated, put it back to normal", "rotate the screen upright"),
            ("the screen is sideways, fix it", "rotate the screen upright"),
            ("screen is the wrong way up", "rotate the screen upright"),
            ("turn the screen the right way round", "rotate the screen upright"),
            ("unrotate the screen", "rotate the screen upright"),
            ("rotate back", "rotate the screen upright"),
            ("i laid the monitor on its side, turn the picture left", "rotate the screen left"),
            ("help the screen is on its head", "rotate the screen upright"),
            ("my screen is stuck in portrait", "rotate the screen upright"),
            ("the whole screen is flipped, please undo that", "rotate the screen upright"),
            ("screen to the normal position", "rotate the screen upright"),
            ("put the window back to normal", "none"),
            ("put the screen back to normal", "none"),
            ("the laptop screen is sideways after the update", "rotate the screen upright"),
            ("i mounted the monitor vertically, turn the picture to match", "rotate the screen"),
            ("can you flip the screen over", "rotate the screen upside down"),
            ("the picture is turned 90 degrees, set it back", "rotate the screen upright"),
            ("the webcam picture is upside down", "none"),
            ("my son flipped the screen upside down", "rotate the screen upright"),
            ("the display turned itself around, turn it back", "rotate the screen upright"),
            ("the monitor stands upright now, turn the picture to the right", "rotate the screen right"),
            ("flip the picture so its the right way up", "rotate the screen upright"),
            ("spin the display around", "rotate the screen upside down"),
            ("undo the rotation", "rotate the screen upright"),
            ("make the screen vertical for the chat window", "rotate the screen sideways"),
            ("the screen turned off", "none"),
            ("turn the brightness of the screen back", "none"),
            ("turn the monitor sideways, i want to read code", "rotate the screen sideways"),
            ("i turned the monitor on its side, rotate the picture to match", "rotate the screen"),
            ("i stood the screen up, rotate the picture left", "rotate the screen left"),
            ("rotate this photo to the left", "none"),
            ("the photo is upside down", "none"),
            ("the picture of my cat is upside down", "none"),
            ("turn the screen off", "none"),
            ("put it back to normal", "none"),
            ("why is the screen upside down", "none"),
            ("rotate the screen when i turn the laptop", "none"),
            ("dont rotate the screen", "none"),
            ("turn the screen back on", "none"),
            ("turn the volume back to normal", "set the volume to 50%"),
            ("back to landscape", "rotate the screen upright"),
            ("give me landscape again", "rotate the screen upright"),
            ("the picture stands on its head again", "rotate the screen upright"),
            ("i turned my monitor, turn the image too", "rotate the screen"),
            ("i hung the monitor vertically, rotate the screen to portrait", "rotate the screen sideways"),
            ("tip the picture to the left", "rotate the screen left"),
            ("make the display stand on its side", "rotate the screen sideways"),
            ("screen sideways please, i am reading a long page", "rotate the screen sideways"),
            ("turn the page to landscape", "none"),
            ("print it in landscape", "none"),
        ]);
    }

    #[test]
    fn a_size_or_a_rate_stands_anywhere() {
        all(&[
            ("use 1440p on this monitor", "set the resolution to 1440p"),
            ("resolution is wrong, put it at 1920 by 1080", "set the resolution to 1920 by 1080"),
            ("lower the resolution, the game is slow", "change the resolution"),
            ("everything looks stretched, fix the resolution", "set the resolution to native"),
            ("set it to 2560x1440 at 144hz", "set the resolution to 2560x1440 at 144 hz"),
            ("resolution from 1440p to 1080p", "set the resolution to 1080p"),
            ("knock the resolution down to full hd", "set the resolution to full hd"),
            ("change the resolution of this video to 720p", "none"),
            ("export the clip at 1080p", "none"),
            ("go to youtube in 4k", "none"),
            ("i dont like this resolution, give me the native one", "set the resolution to native"),
            ("my resolution got messed up, fix it", "set the resolution to native"),
            ("1440p at 60 would be enough", "none"),
            ("i dont want 4k, use 1080p", "set the resolution to 1080p"),
            ("i dont want 4k", "none"),
            ("drop the screen to 60 hz, im on battery", "set the refresh rate to 60"),
            ("make the refresh rate as high as it goes", "set the refresh rate to max"),
            ("cap the game at 60 fps", "none"),
            ("resolution too low, set it to the maximum", "set the resolution to max"),
            ("give me 1920x1080 instead of 2560x1440", "set the resolution to 1920x1080"),
            ("i want everything in 4k", "set the resolution to 4k"),
            ("i need a lower resolution for the stream", "change the resolution"),
            ("make it 1440p again", "set the resolution to 1440p"),
            ("i want the smoothest picture, highest refresh rate", "set the refresh rate to max"),
            ("60hz is enough on battery", "set the refresh rate to 60"),
            ("put this screen at 144 please, its stuck at 60", "set the refresh rate to 144"),
            ("change refresh rate from 60 to 75", "set the refresh rate to 75"),
            ("put the display on 60hz to save battery", "set the refresh rate to 60"),
            ("screen feels choppy, raise the refresh rate", "change the refresh rate"),
            ("the refresh rate is too low, make it as high as possible", "set the refresh rate to max"),
            ("set the frame rate of the recording to 30", "none"),
            ("refresh the page", "none"),
            ("what i need is 1080p on this screen", "set the resolution to 1080p"),
            ("screen resolution one step down", "change the resolution"),
            ("text is blurry, i think the resolution is off", "set the resolution to native"),
            ("the screen is at 1080p, i want native", "set the resolution to native"),
            ("my monitor does 144 hz, use it", "set the refresh rate to 144"),
            ("my screen only runs at 60, set it to 144", "set the refresh rate to 144"),
            ("144 hz is too much, use 60", "set the refresh rate to 60"),
            ("i bought a 240hz monitor, make it run at 240", "set the refresh rate to 240"),
            ("lower refresh rate so the battery lasts", "change the refresh rate"),
            ("this display runs at 60, i want 144", "set the refresh rate to 144"),
            ("60 is too slow, use 144 hz", "set the refresh rate to 144"),
            ("the laptop drains fast, go to 60 hz", "set the refresh rate to 60"),
            ("only 20 minutes on this screen", "none"),
        ]);
    }

    #[test]
    fn the_cursor_and_the_sound_go_by_what_is_wanted() {
        all(&[
            ("make my mouse pointer huge", "make the cursor bigger"),
            ("cursor back to normal size", "set the cursor size to 24"),
            ("default cursor size", "set the cursor size to 24"),
            ("i keep losing the cursor on this big screen, make it larger", "make the cursor bigger"),
            ("the cursor is way too big", "make the cursor smaller"),
            ("the cursor is too big, make it smaller", "make the cursor smaller"),
            ("move the cursor to the left", "none"),
            ("make the mouse faster", "none"),
            ("turn the laptop speakers off and the headphones on", "play the sound on the headphones"),
            ("the sound should be on the headset and not on the tv", "play the sound on the headset"),
            ("play it on the laptop speakers, not on the tv", "play the sound on the laptop speakers"),
            ("turn the speakers off", "none"),
            ("change the cursor size from 24 to 48", "set the cursor size to 48"),
            ("keep the sound on the speakers", "play the sound on the speakers"),
            ("dont play the sound on the tv, use the headphones", "play the sound on the headphones"),
            ("stop playing on the tv speakers and use the laptop", "play the sound on the laptop"),
            ("headphones are in but the laptop is still making noise", "play the sound on the headphones"),
            ("i took off my headphones, use the laptop speakers", "play the sound on the laptop speakers"),
            ("dont use the headphones", "none"),
            ("dont play sound on the tv", "none"),
            ("turn up the speakers", "none"),
            ("the arrow is huge, shrink it", "make the cursor smaller"),
            ("the mouse pointer got tiny", "make the cursor bigger"),
            ("cursor size up", "make the cursor bigger"),
            ("my cursor disappeared", "make the cursor bigger"),
            ("cursor smaller, it covers the text", "make the cursor smaller"),
            ("switch the speakers to the tv", "play the sound on the tv"),
            ("i hear it on the laptop but want it on the tv", "play the sound on the tv"),
            ("change output from hdmi to speakers", "play the sound on the speakers"),
            ("make the cursor twice as big", "make the cursor bigger"),
            ("make the mouse arrow easier to see", "make the cursor bigger"),
            ("change the cursor color to red", "none"),
            ("i plugged in my headphones but the sound still comes from the speakers", "play the sound on the headphones"),
            ("my headphones are connected but the speakers still play", "play the sound on the headphones"),
            ("sound should come from the monitor", "play the sound on the monitor"),
            ("take the sound off the tv and put it on my headphones", "play the sound on the headphones"),
            ("the tv has no sound, its coming from the laptop", "play the sound on the tv"),
            ("audio from the laptop speakers again", "play the sound on the laptop speakers"),
            ("use the headphones instead of the speakers", "play the sound on the headphones"),
            ("move the call to my headphones", "play the sound on the headphones"),
            ("make the sound come out of both speakers and headphones", "none"),
            ("the headphones are connected", "none"),
            ("no sound from the speakers", "none"),
            ("disconnect the headphones", "none"),
            ("sound is coming from the laptop not the headphones, fix it", "play the sound on the headphones"),
            ("the music plays from the monitor, i want it on my headphones", "play the sound on the headphones"),
            ("sound comes out of the hdmi instead of the speakers", "play the sound on the speakers"),
            ("move the sound back to the speakers", "play the sound on the speakers"),
            ("i hear nothing in my headphones, the laptop speakers play it", "play the sound on the headphones"),
            ("music on the speakers, not the headphones", "play the sound on the speakers"),
            ("headphones please, not the speakers", "play the sound on the headphones"),
            ("switch from speakers to headphones", "play the sound on the headphones"),
            ("route everything to the usb dac", "play the sound on the usb dac"),
            ("connect my headphones", "none"),
            ("turn off the speakers", "none"),
            ("headphones to 30", "none"),
            ("put the movie on the tv", "none"),
            ("why does the sound come from the laptop", "none"),
            ("the cursor is enormous, back to normal", "set the cursor size to 24"),
            ("i can never find my mouse", "make the cursor bigger"),
            ("i lost my mouse battery", "none"),
            ("give me the headphones instead", "play the sound on the headphones"),
            ("stop using the headphones, use the speakers", "play the sound on the speakers"),
            ("find my mouse driver", "none"),
            ("the sound goes to the wrong device, i want the headphones", "play the sound on the headphones"),
            ("my headset is plugged in but i hear nothing", "play the sound on the headset"),
            ("i want the headphones louder", "none"),
        ]);
    }

    #[test]
    fn two_screens_show_the_same_or_each_their_own() {
        all(&[
            ("dont mirror, i want my notes here and slides there. extend it", "extend the screen"),
            ("dont mirror the screens, extend them", "extend the screen"),
            ("stop mirroring and use the second screen as extra space", "extend the screen"),
            ("extend my desktop to the tv", "extend the screen"),
            ("i want the tv as a second desktop, not a copy", "extend the screen"),
            ("mirror my screen on the projector", "mirror the screen"),
            ("extend the timer by 5 minutes", "none"),
            ("mirroring is on, i dont want that", "extend the screen"),
            ("the window is big, i dont want that", "none"),
            ("i dont want the screen mirrored", "extend the screen"),
            ("dont extend, just mirror", "mirror the screen"),
            ("dont extend the screen", "none"),
            ("i want separate desktops on my two screens", "extend the screen"),
            ("mirror this image", "none"),
            ("mirror this image horizontally", "none"),
            ("turn off the second screen", "none"),
            ("show something different on each screen", "extend the screen"),
            ("mirror my phone on this screen", "none"),
            ("copy this to the desktop", "none"),
            ("mirror the screen and hide my speaker notes", "none"),
        ]);
    }

    #[test]
    fn a_part_is_a_number_too() {
        all(&[
            ("brightness to a quarter", "set the brightness to 25%"),
            ("volume at three quarters", "set the volume to 75%"),
            ("back to normal size", "everything back to the usual size"),
            ("everything back to its usual size", "everything back to the usual size"),
            ("back to normal", "none"),
            ("volume is at 30, i want 60", "set the volume to 60"),
            ("the volume is at 80, make it 40", "set the volume to 40"),
            ("the brightness is at 100, make it 50", "set the brightness to 50"),
            ("the volume is at 80", "none"),
            ("a third of the brightness", "set the brightness to 33%"),
            ("turn brightness down from 80 to 50", "set the brightness to 50%"),
            ("volume to 40, no, 50", "none"),
            ("turn the sound down at 10", "none"),
            ("volume thirty five percent", "set the volume to 35%"),
            ("everything is huge since i plugged in the tv, back to the old size", "everything back to the usual size"),
            ("put the scale back to how it was", "the scale back to normal"),
            ("zoom back to normal", "the scale back to normal"),
            ("zoom in on the page", "none"),
            ("volume up 5 and brightness 20", "none"),
            ("make the photo its normal size", "none"),
            ("its too bright, go down to 40", "set the brightness to 40%"),
            ("not so bright, 30 percent", "set the brightness to 30%"),
            ("quieter please, 15", "set the volume to 15%"),
            ("louder, 80 percent", "set the volume to 80%"),
            ("louder, by 10", "none"),
            ("too loud, turn it down 10", "none"),
            ("set brightness to zero", "set the brightness to 0%"),
            ("text back to its usual size", "text size back to normal"),
            ("quieter please, the baby sleeps", "quieter please"),
            ("turn it down, the baby sleeps", "turn it down"),
            ("turn it down, it needs to come back in an hour", "none"),
            ("mute the sound, it needs to come back in an hour", "none"),
            ("the baby sleeps", "none"),
            ("dim it, my wife is sleeping", "dim it"),
            ("turn it down to a quarter", "turn it down to 25%"),
            ("turn it down a quarter", "none"),
            ("cut it to a third", "none"),
            ("the music is too loud, set it to 20", "set the volume to 20%"),
            ("volume too high, go to 30", "set the volume to 30%"),
            ("quieter, im recording", "quieter"),
            ("my text got huge, back to normal", "text size back to normal"),
            ("everything got tiny, back to normal", "everything back to the usual size"),
            ("text me back at the usual time", "none"),
            ("text us the default address", "none"),
            ("turn it down, no, up", "none"),
        ]);
    }

    #[test]
    fn the_sound_leaves_the_place_it_should_not_come_from() {
        all(&[
            ("its talking through the telly, i want it from the computer", "play the sound on the laptop"),
            ("sound is coming out the telly, put it back to the computer", "play the sound on the laptop"),
            (
                "i hear the film but it comes from the television, i want it from the speakers here",
                "play the sound on the laptop speakers",
            ),
            ("my headphones are on but the sound still comes out of the computer", "play the sound on the headphones"),
            ("use the speakers of the laptop", "play the sound on the laptop speakers"),
            ("play the sound throgh the speakers not the headphones", "play the sound on the speakers"),
            ("the tv should be silent, play it here", "play the sound on the laptop"),
            ("set the output to the interface, not the laptop speakers", "play the sound on the interface"),
            // Nobody says where to.
            ("it is talking through the tv", "play the sound on the built-in speakers?"),
            ("get the sound off the tv", "play the sound on the built-in speakers?"),
            ("the sound comes out of the wrong speaker", "switch the sound output?"),
            ("take the sound back from the tv", "play the sound on the built-in speakers?"),
            ("i dont want it on the tv", "play the sound on the built-in speakers?"),
            ("laptop speakers please", "play the sound on the laptop speakers"),
            ("the wrong speakers", "switch the sound output?"),
            ("i am talking to my boss through the tv", "none"),
            ("the sound is fine on the tv", "none"),
            ("the tv is quiet", "none"),
            ("take the headphones off the list", "none"),
            ("keep the screen on and the sound off", "none"),
        ]);
    }

    #[test]
    fn a_microphone_is_taken_by_what_it_is() {
        all(&[
            ("not the webcam mic, the usb one", "use the usb mic"),
            ("they hear me through the laptop, use the headset mic", "use the headset mic"),
            ("switch the mic to the headset, not the webcam", "use the headset mic"),
            ("my voice should go through the headset mic", "use the headset mic"),
            ("record me with the other mic", "use the other mic"),
            ("go back to the normal mic", "use the built-in mic"),
            ("mute the usb mic", "none"),
            ("the usb mic is too quiet", "none"),
            ("turn on the headset mic", "none"),
            ("dont use the webcam mic", "none"),
            ("is my mic the usb one", "none"),
            ("use the microphone", "none"),
            ("record with the usb mic", "none"),
        ]);
    }

    #[test]
    fn the_light_is_told_by_what_it_does() {
        all(&[
            ("this screen is a torch", "dim the screen"),
            ("its 2am and this screen is a torch", "dim the screen"),
            ("the screen is like a flashlight", "dim the screen"),
            ("screen way down pls my eyes are fried", "dim the screen"),
            ("my eyes are tired, darker please", "dim the screen"),
            ("brighter it must be, the sun comes in", "make the screen brighter"),
            ("everything went grey and dim, can you give me the full light", "set the brightness to 100%"),
            ("turn the lights down on the screen", "dim the screen"),
            ("back to normal brightness", "set the brightness to 70%"),
            ("volume back to normal", "set the volume to 50%"),
            ("the volume of the music is normal", "none"),
            ("turn everything up to 11", "set the volume to 100%"),
            ("turn the timer up to 11", "none"),
            ("move to workspace 11", "none"),
            ("quiet but not mute", "turn the volume down"),
            ("turn off the lights", "none"),
            ("the lamp is on", "none"),
            ("way too bright for this time of night", "dim the screen"),
            ("the screen is so bright it hurts", "dim the screen"),
            ("reset the brightness", "set the brightness to 70%"),
            ("pointer is microscopic", "make the cursor bigger"),
            ("turn the picture round, its upside down", "rotate the screen upright"),
            ("the monitor is on its side so turn the picture", "rotate the screen"),
            ("play torch", "none"),
            ("the sun is a lamp", "none"),
            ("turn the screen back the right way", "rotate the screen upright"),
            ("the screen turned round by itself, fix it", "rotate the screen upright"),
            ("i want the big arrow, the mouse one, bigger", "make the cursor bigger"),
            ("cursor back to how it was", "set the cursor size to 24"),
            ("the screens gone tiny, make it normal size again", "everything back to the usual size"),
        ]);
    }

    #[test]
    fn two_things_that_are_wrong_get_two_orders() {
        let read =
            |request: &str| wishes(request, &Kit::new().here()).map_or_else(|| "none".into(), |(orders, guess)| format!("{}{}", orders.join(" + "), if guess { "?" } else { "" }));
        for (request, orders) in [
            ("its too bright and too quiet", "dim the screen + turn the volume up"),
            ("too bright and loud", "dim the screen + turn the volume down"),
            ("the text is too small and too dark", "make the text bigger + make the screen brighter"),
            ("too dark, too quiet", "make the screen brighter + turn the volume up"),
            ("everything is too big and too bright", "make everything smaller + dim the screen"),
            ("its too bright and too quiet and my foot hurts", "dim the screen + turn the volume up"),
            ("output to the speakers, and not so loud", "play the sound on the speakers + turn the volume down"),
            (
                "the sound is too low and it comes out of the wrong speaker",
                "turn the volume up + switch the sound output?",
            ),
            ("the screen is too bright and mute the sound", "dim the screen + mute the sound"),
            ("music but quiet", "play music + turn the volume down"),
            (
                "the cursor is too small and the sound comes out of the tv, i want the headphones",
                "make the cursor bigger + play the sound on the headphones",
            ),
            ("too loud and the wrong speakers", "turn the volume down + switch the sound output?"),
            ("back to normal size and normal brightness", "everything back to the usual size + set the brightness to 70%"),
            // One thing, or a reason.
            ("louder but not too loud", "none"),
            ("its too loud, close spotify", "none"),
            ("its too loud and pause it", "none"),
            ("its too bright", "none"),
            ("its too dark and i cant find my keys", "none"),
            ("is it too bright and too loud", "none"),
        ] {
            assert_eq!(read(request), orders, "{request}");
        }
        assert!(half_told("its too small and too quiet"));
        assert!(!half_told("its too bright and too quiet"));
        assert!(!half_told("its too small"));
    }
}

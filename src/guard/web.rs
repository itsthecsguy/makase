//! Whether a search of the web is what somebody asked for.
//!
//! "Find out who keeps mailing me" and "find the file worksheet_past_tense" have
//! the words of a search, and the web knows neither. A search is a clear order
//! only where the request names the web or says to search or look something up.
//! Anything else gets a warning, and what is the user's own gets a sentence.

use super::{has, is_about_this_computer, is_own, one_of, words, FIND_OUT, OWN_THINGS};
use crate::cards::{Evidence, Read, Reading};
use crate::state;

const MINE: &str = "i i'm i've i'd im ive me my mine myself we we've we're our us";
const HOUSE: &str = "Makase can search the web. It cannot find your files or things around the house.";

/// Somebody who names the web wants the web, whatever they look for.
fn names_the_web(all: &[String]) -> bool {
    const WEB: &str = "web internet online google googling net duckduckgo bing wikipedia reddit imdb stackoverflow amazon ebay etsy github archwiki";
    // "Who is online" says how somebody is.
    let is_state = |at: usize| all[at] == "online" && at > 0 && one_of(&all[at - 1], "is are was were be am still");
    (0..all.len()).any(|at| one_of(&all[at], WEB) && !is_state(at))
}

/// "Worksheet_past_tense" and "budget-2026.xlsx" are names of files.
fn names_a_file(text: &str) -> bool {
    const ENDS: &str =
        "pdf doc docx odt txt md xls xlsx ods csv ppt pptx odp jpg jpeg png gif heic svg webp mp3 wav flac ogg m4a mp4 mkv mov avi zip tar gz rar 7z iso json psd kdbx ics epub";
    text.split_whitespace().any(|word| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '_').to_lowercase();
        let ends = word.rsplit_once('.').is_some_and(|(name, end)| !name.is_empty() && one_of(end, ENDS));
        let joined = word.contains('_') && word.chars().filter(|c| c.is_alphabetic()).count() > 3;
        ends || joined
    })
}

/// One thing somebody has, by what it is: "the file", "the tab with the train
/// times". "A file manager" and "the best pdf reader" are for the web.
fn is_one_of_theirs(text: &[String]) -> bool {
    const KEPT: &str = "file files folder folders document documents tab tabs window windows password passwords attachment attachments spreadsheet draft drafts note notes email emails mail mails message messages \
        letter letters invoice invoices receipt receipts contract download downloads screenshot screenshots recording recordings backup backups homework essay";
    const GOES_ON: &str = "with from about for to of on in i we that which called named where";
    let [the, rest @ ..] = text else { return false };
    // "The photo where Ida has the red hat". "A photo of the moon" may be anybody's.
    let pictures = rest.iter().position(|word| one_of(word, "photo photos picture pictures pic pics video videos"));
    if pictures.is_some_and(|at| at < 2 && rest.get(at + 1).is_some_and(|next| one_of(next, "where from with"))) {
        return true;
    }
    let kept = rest.iter().take(3).position(|word| one_of(word, KEPT));
    one_of(the, "the that this those these") && kept.is_some_and(|at| rest.get(at + 1).is_none_or(|next| one_of(next, GOES_ON) || next.contains(['_', '.'])))
}

/// "The video we made" and "that song I had on": what comes before the "we" is
/// one of theirs. "The best pizza I can make" is not.
fn is_from_their_past(text: &[String]) -> bool {
    const NOW: &str = "can could should would need want am must will might";
    let [the, rest @ ..] = text else { return false };
    let who = rest.iter().position(|word| one_of(word, "i we i've we've ive"));
    one_of(the, "the that those a an")
        && who.is_some_and(|at| at > 0 && at < 5 && rest.get(at + 1).is_some_and(|verb| !one_of(verb, NOW)) && !has(&rest[..at].to_vec(), "best how what why when where who if"))
}

/// "The phone number of my mother" and "what is on my shopping list".
fn is_of_theirs(text: &[String]) -> bool {
    let of = |two: &[String]| one_of(&two[0], "of on in from to") && one_of(&two[1], "my our");
    const PUBLIC: &str = "country city town area street region phone laptop computer car bike";
    text.windows(3).any(|three| of(three) && !one_of(&three[2], PUBLIC)) && text.first().is_some_and(|first| one_of(first, "the what what's whats"))
}

/// "Who keeps mailing me", "when my passport runs out" and "how much I spent". Only
/// they know. "How I can renew my passport" is for the web.
fn is_a_question_about_them(text: &[String]) -> bool {
    const ASKS: &str = "who who's what what's whats when where which why if whether how";
    const ADVICE: &str = "should can could to best need cook make fix do does would must near cost costs";
    let asks = text.first().is_some_and(|word| one_of(word, ASKS));
    asks && text.iter().any(|word| one_of(word, MINE)) && !text.iter().skip(1).any(|word| one_of(word, ADVICE))
}

/// "A banana bread recipe" is something of the world and nobody's own.
fn is_any_one(text: &[String]) -> bool {
    text.first().is_some_and(|first| one_of(first, "a an some good any"))
}

/// A search of the web, for a request that may be about this computer or its user.
pub fn searched(request: &str, all: &[String], reading: Reading) -> Read {
    let Some(text) = reading.values.first().map(|value| value.id.clone()) else {
        return Read::One(reading);
    };
    if names_the_web(all) {
        return Read::One(reading);
    }
    let said = words(&text);
    if state::is_about_here(&text) {
        // The desktop answers it.
        return match state::asked(request) {
            state::Asked::State => Read::No,
            _ => Read::Out(FIND_OUT.into()),
        };
    }
    let before = &all[..all.len().saturating_sub(said.len())];
    let says = |word: &str| before.iter().any(|other| other == word);
    // "Search for who moved my cheese" is how somebody types a search.
    if is_about_this_computer(&said) || !says("search") && is_a_question_about_them(&said) {
        return Read::Out(FIND_OUT.into());
    }
    if is_own(&said) || names_a_file(&text) || is_one_of_theirs(&said) || is_from_their_past(&said) || is_of_theirs(&said) {
        return Read::Out(OWN_THINGS.into());
    }
    // "Find my tax return" is for something they have, and so is "find my keys".
    if said.len() > 1 && said[0] == "my" && (says("find") || says("looking")) {
        return Read::Out(HOUSE.into());
    }
    // "Look up my grandma's birthday" may be about something of their own. "My
    // Chemical Romance" is what somebody searches for.
    let looks = says("look") && says("up");
    let is_mine = says("search") && said[0] != "my" || looks;
    let is_mine = is_mine && said.iter().any(|word| one_of(word, MINE));
    let is_plain = looks || says("search") || is_any_one(&said);
    if is_plain && !is_mine {
        return Read::One(reading);
    }
    Read::One(Reading {
        evidence: Evidence::Guess,
        ..reading
    })
}

/// Words for a letter that is on no key.
const LETTERS: &str = "symbol symbols character characters sign signs accent accents umlaut umlauts letter letters";

/// "Where do I find the degree sign" and "I need an é". Every word has to be for
/// that, so "how do I sign a letter" is none.
pub fn asks_for_a_letter(all: &[String]) -> bool {
    const KINDS: &str =
        "special foreign strange spanish french german accented degree degrees euro pound yen cent dollar copyright trademark paragraph section plus minus dash bullet arrow";
    const AROUND: &str = "where how do does can could i you we need want a an the my to with on in of this that find get type write make put enter insert for it here is are keyboard keys key some other and or e a o u n c s \
        please pls one computer laptop text what which makase there";
    let is_one = |word: &String| word.chars().count() == 1 && !word.is_ascii();
    let is_known = |word: &String| is_one(word) || [LETTERS, KINDS, AROUND].iter().any(|list| one_of(word, list));
    let asks = all.iter().any(|word| one_of(word, "where how find get type need want write make insert"));
    let named = all.iter().any(is_one) || has(&all.to_vec(), LETTERS) && has(&all.to_vec(), KINDS);
    asks && named && all.iter().all(is_known)
}

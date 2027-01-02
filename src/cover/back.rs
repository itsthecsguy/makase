//! An order that is taken back in the same line, in more words than a "no".
//!
//! "Shut down, actually no, leave it on" and "close everything, hang on, not
//! yet" want nothing done. The plan for the first half was shown all the same.
//! A change of mind has an order of its own behind it, and that one counts.

use super::*;

/// What takes an order back. Each stands behind the order.
const BACK: &[&str] = &[
    "never mind",
    "nevermind",
    "nvm",
    "forget it",
    "forget that",
    "forget about it",
    "scratch that",
    "strike that",
    "cancel that",
    "changed my mind",
    "not yet",
    "not now",
    "better not",
    "rather not",
    "no dont",
    "actually dont",
    "wait dont",
    "no do not",
    "actually do not",
    "no wait",
    "wait no",
    "no nothing",
    "so nothing",
    "no stop",
    "no leave it",
    "actually leave it",
    "wait leave it",
    "no leave that",
    "no keep it",
    "actually no",
    "on second thought",
    "on second thoughts",
    "i was joking",
    "im joking",
    "i am joking",
    "just joking",
    "just kidding",
    "im kidding",
    "its fine actually",
    "it is fine actually",
    "actually its fine",
    "its fine as it is",
    "its ok as it is",
    "its good as it is",
];

/// What may stand around it and asks for nothing.
const AROUND: &str = "oh hmm hm wait actually oops ah um uh er ok okay sorry please pls thanks thank you no nah nope not yet now do dont it that this is its was fine good alright all right leave keep as the way on off be \
     alone there hang hold second sec minute moment never mind forget about cancel stop scratch strike i im am just only joking kidding jk changed my better rather or maybe later nothing well so lol today after all did didnt";

/// How a reason starts: "no wait, I still have to save it".
const REASONS: &str = "i im ive ill because cause cos since my were we still";

/// True when the request ends by taking back what it asked for.
pub fn takes_back(request: &str) -> bool {
    const TEXTS: &str = "search google find look play remind write type say call name note translate";
    if request.trim_end().ends_with('?') || request.contains(['"', '\u{201c}']) {
        return false;
    }
    let said = Said::new(&request.replace("...", ", ").replace('\u{2026}', ", ").replace(" - ", ", "));
    let is_one = |word: &str, list: &str| list.split_whitespace().any(|one| one == word);
    let polite = said.words.iter().take_while(|word| is_one(word, "please pls can could would you hey ok okay")).count();
    let has_text = said.words.get(polite).is_some_and(|first| is_one(first, TEXTS));
    let all = &said.words;
    (polite + 1..all.len()).any(|at| {
        let Some(phrase) = BACK.iter().find(|phrase| {
            let count = phrase.split(' ').count();
            all.len() >= at + count && phrase.split(' ').eq(all[at..at + count].iter().map(String::as_str))
        }) else {
            return false;
        };
        // "Oh never mind" takes back nothing that this line asks for, and "is it done
        // or not yet" asks.
        if all[at - 1] == "or" && phrase.starts_with("not ") || all[polite..at].iter().all(|word| is_one(word, AROUND)) {
            return false;
        }
        // The text of a reminder or a search may end like this.
        let is_apart = (polite + 1..=at)
            .rev()
            .take_while(|at| is_one(&all[*at], AROUND))
            .any(|at| said.part[at] != said.part[at - 1]);
        if has_text && !is_apart {
            return false;
        }
        let rest = at + phrase.split(' ').count();
        // Up to a reason, every word has to be one of these.
        let odd = (rest..all.len()).find(|at| !is_one(&all[*at], AROUND) || is_one(&all[*at], "i im") && *at > rest);
        odd.is_none_or(|odd| {
            let start = (rest..=odd).rev().find(|at| *at == rest || said.part[*at] != said.part[*at - 1]).unwrap_or(rest);
            // "No don't, the dog is asleep". "No wait, the files" names another thing.
            let tells =
                said.part[start] != said.part[start - 1] && is_one(&all[start], "the its it this that") && all[start..].iter().any(|word| is_one(word, "is its are was has"));
            (is_one(&all[start], REASONS) || tells) && !gives_an_order(&all[start..])
        })
    })
}

/// "I changed my mind, make it 50" and "no wait, I want the other one".
fn gives_an_order(words: &[String]) -> bool {
    const ORDERS: &str =
        "turn switch make set mute unmute lower raise pause play stop start open close show hide lock put restart move change go use give meant mean want instead said";
    let has = |word: &str, list: &str| list.split(' ').any(|one| one == word);
    words
        .iter()
        .enumerate()
        .any(|(at, word)| has(word, ORDERS) && (has(word, "meant mean want instead said") || at == 0 || !has(&words[at - 1], "to i we still dont")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_is_taken_back_in_many_words() {
        for yes in [
            "shut down the computer, no not yet, i still have to save my letter",
            "restart the computer... wait no, nothing",
            "volume to 80, no no forget it",
            "close everything, hang on not yet",
            "shut down. actually no leave it on",
            "mute it actually no leave it",
            "the monitor turn off, no wait, i still read",
            "set a timer for 10 min, actually forget it",
            "lock the screen, or rather not",
            "turn off bluetooth, i was joking",
            "turn the wifi off - never mind, i need it",
            "open obsidian, i changed my mind",
            "dim the screen, oh it's fine actually",
            "close this window no don't",
            "unmute me, no dont, the dog is barking",
            "full screen please, oh never mind, its fine like this",
        ] {
            assert!(takes_back(yes), "{yes}");
        }
        for no in [
            "open the terminal no wait the files",
            "volume to 40, no wait, make it 50",
            "turn it up, i changed my mind, turn it down",
            "turn off the wifi, no wait i meant bluetooth",
            "remind me to say never mind",
            "never mind the bar, hide the dock",
            "dont lock yet",
            "leave it on",
            "turn off the lock, i do not want it now",
            "open firefox, no not that one, chromium",
            "close this window, its fine",
            "play never mind",
            "no leave it on and turn it up",
            "mute the sound but not the music",
        ] {
            assert!(!takes_back(no), "{no}");
        }
    }
}

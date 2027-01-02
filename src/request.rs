//! What a request says, read without the model.
//!
//! The model was trained on requests in lower case with few typing slips. It
//! copies numbers, and it does no arithmetic it can be trusted with. So a
//! request in capitals or with a typing slip in it is put right before the
//! model reads it, and the time until a reminder is worked out here from the
//! request's own words.
//!
//! What the user typed is never lost to this. Text a reply copies out of the
//! request, such as a reminder's message, is copied from what was typed.

use crate::action::{Action, BindTarget};
use crate::bind::{self, settle_terminal, settle_webapp};
use crate::grammar::Lists;
use crate::guard;
use crate::hints::{capital, close_edge, open_edge, site, url, Hints};
use crate::plan::{changes, is_half, MOST};
use crate::policy::{self, Arg};
use crate::settings::{self, Kind};
use crate::switch;
use crate::wire::{is_talk, MAX_ACTIONS};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::OnceLock;

const LONGEST: f64 = crate::policy::LONGEST_REMINDER as f64;
/// One of `talk::QUESTIONS`.
pub const WHEN: &str = "In how many minutes?";
/// Two of `talk::REASONS`.
const NO_BIND: &str = "Makase cannot bind that.";
const TOO_MANY: &str = "Makase makes up to three changes at a time.";
pub const ONE_BY_ONE: &str = "Makase could not read all of that at once. Ask for one or two of those first.";

/// One request, as it was typed and as the model gets to read it. Both have
/// the same number of words.
pub struct Request {
    typed: Vec<String>,
    pub text: String,
    pub hints: Hints,
}

impl Request {
    /// `typed` has been through `prompt::request` already. No word of an
    /// installed theme or font is taken for a slip, and no program for which
    /// `here` says that this machine has it.
    pub fn read(typed: &str, lists: &Lists, here: &dyn Fn(&str) -> bool) -> Request {
        let typed = typed.splitn(greeting(typed) + 1, ' ').last().unwrap_or(typed);
        let text = repair(&spelled_out(&one_case(typed)), lists, here);
        Request {
            typed: typed.split(' ').map(String::from).collect(),
            hints: Hints::from_request(&text),
            text,
        }
    }

    /// The model's actions with what it copied put back as it was typed, and
    /// the time of a reminder worked out from the request. An error is a
    /// refusal for the user to read. `dirs` is where installed programs have
    /// their desktop entries.
    pub fn settle(&self, actions: Vec<Action>, dirs: &[PathBuf]) -> Result<Vec<Action>, String> {
        let settled = |action| settle_terminal(settle_webapp(self.hints.tidy(action), self.hints.says_terminal(), dirs), dirs);
        let mut actions: Vec<Action> = self.settle_address(actions)?.into_iter().map(settled).collect();
        if let Some(reason) = self.beyond(&actions) {
            return Ok(vec![Action::Handoff { reason: reason.into() }]);
        }
        if let Some(instead) = guard::check(&self.text, &actions) {
            return Ok(vec![instead]);
        }
        if let [action] = actions.as_mut_slice() {
            self.settle_site(action);
        }
        self.settle_reminders(&mut actions)?;
        self.fill_message(&mut actions);
        for (at, action) in actions.iter().enumerate() {
            let others: Vec<&Action> = actions[..at].iter().chain(&actions[at + 1..]).collect();
            self.check_choice(action, &others)?;
        }
        for action in &mut actions {
            self.complete(action);
            if let Action::Cmd { argv } = action {
                self.restore(argv);
            }
        }
        Ok(actions)
    }

    /// The things a request lists, each as a request of its own, when the
    /// reply may have had no room for all of them. A reply holds three
    /// settings, and one gap for both sides takes two of those. So with
    /// "gaps 12, border 3 and rounding 8" the border was dropped without a
    /// word, and with "border 3, rounding 8 and gaps 12" the outer gap was.
    pub fn left_out(&self, actions: &[Action]) -> Option<Vec<String>> {
        if actions.len() != 3 || !actions.iter().any(is_half) {
            return None;
        }
        Some(self.clauses()).filter(|parts| parts.len() == 3)
    }

    /// The things a request lists, each as a request of its own. Empty when
    /// it asks for one thing.
    pub fn clauses(&self) -> Vec<String> {
        let spans = spans(&self.text);
        // "Swap ctrl and alt" names two keys and one change.
        let swaps = self.text.split(' ').any(|word| ["swap", "trade", "exchange", "swapped"].contains(&word));
        if swaps && spans.len() == 2 {
            return Vec::new();
        }
        let words: Vec<&str> = self.text.split(' ').collect();
        let digit = |text: &str| text.contains(|c: char| c.is_ascii_digit());
        // "Gaps 6 rounding 6 border 2" has nothing between its parts.
        const NAMES: &[&str] = &[
            "gaps",
            "border",
            "borders",
            "rounding",
            "radius",
            "volume",
            "brightness",
            "inner",
            "outer",
            "opacity",
            "bar",
            "dock",
        ];
        let mut pieces = Vec::new();
        for (start, end) in spans {
            let mut from = start;
            for at in start + 1..end.saturating_sub(1) {
                if digit(words[at]) && NAMES.contains(&words[at + 1]) && words[from..at].iter().any(|word| NAMES.contains(word)) {
                    pieces.push((from, at + 1));
                    from = at + 1;
                }
            }
            pieces.push((from, end));
        }
        if pieces.len() < 2 {
            return Vec::new();
        }
        let said = |(start, end): (usize, usize)| {
            let words = &self.typed[start..end];
            close_edge(&words.join(" ")).to_string()
        };
        let mut parts: Vec<String> = pieces.into_iter().map(said).collect();
        // "inner and outer gaps 12" is one thing in two pieces.
        const GAP: &[&str] = &["inner", "outer", "gap", "both", "inside", "outside", "between", "edge"];
        // Edge is a browser as well.
        let browser = |part: &str| {
            part.contains("edge")
                && ["browser", "default", "open", "launch", "bind", "install", "microsoft"]
                    .iter()
                    .any(|word| part.contains(word))
        };
        let gap = |part: &&String| GAP.iter().any(|word| part.to_lowercase().contains(word)) && !browser(&part.to_lowercase());
        let gaps: Vec<&String> = parts.iter().filter(gap).collect();
        if gaps.len() > 1 && !gaps.iter().all(|part| digit(part)) {
            return Vec::new();
        }
        // "gaps, border and rounding to 8" gives the value once, at the end.
        let (last, others) = parts.split_last_mut().expect("there are two at least");
        let value = last.rsplit_once(" to ").map(|(_, value)| value.to_string()).filter(|value| digit(value));
        // "Screen off and lock to 10 minutes" gives a time for both.
        let waits = ["lock", "screensaver", "screen saver", "minute", "min", "second", "sec", "hour"]
            .iter()
            .any(|word| last.to_lowercase().contains(word));
        let is_whole = |part: &str| is_whole(part) && !(waits && ["lock", "screen", "display", "monitor"].iter().any(|word| part.to_lowercase().contains(word)));
        // "Raise the volume and set brightness to 30" gives it for the last one.
        let steps = |part: &str| starts(part, &["raise", "lower", "increase", "decrease", "reduce"]);
        // "Reduce the brightness, put it to 20%" gives it for the first.
        let own_verb = starts(last, &["set", "turn", "put", "change", "make"]);
        let own = own_verb && !switch::has(&switch::plain(last), &["it", "them"]) && others.iter().all(|part| is_whole(part) || steps(part));
        // "Lock and set volume to 30" locks now.
        let locks = |part: &str| own_verb && !waits && close_edge(part).eq_ignore_ascii_case("lock");
        let whole = |part: &str| is_whole(part) || locks(part) || own && steps(part);
        if let Some(value) = value.filter(|_| others.iter().all(|part| !digit(part) && !part.contains(" to "))) {
            for part in others.iter_mut().filter(|part| !whole(part)) {
                *part = format!("{part} {value}");
            }
        }
        // "Turn off blur, shadows and animations" says what to do once, at
        // the start.
        if let Some(verb) = self.shared_verb(&parts) {
            for part in &mut parts[1..] {
                *part = format!("{verb} {part}");
            }
        }
        parts
    }

    /// The verb of the first part, when the others are names and no more.
    fn shared_verb(&self, parts: &[String]) -> Option<String> {
        const VERBS: &[&str] = &[
            "turn off",
            "turn on",
            "switch off",
            "switch on",
            "disable",
            "enable",
            "hide",
            "show",
            "no",
            "mute",
            "unmute",
        ];
        let first = parts.first()?.to_lowercase();
        let verb = VERBS.iter().find(|verb| first.strip_prefix(**verb).is_some_and(|rest| rest.starts_with(' ')))?;
        const NAMES: &[&str] = &[
            "blur",
            "shadow",
            "shadows",
            "transparency",
            "animations",
            "gaps",
            "borders",
            "border",
            "dimming",
            "bluetooth",
            "touchpad",
            "touchscreen",
            "bar",
            "dock",
            "screensaver",
            "notifications",
            "sound",
            "mic",
            "microphone",
            "speakers",
            "rounding",
            "seconds",
            "tearing",
            "vrr",
            "nightlight",
        ];
        const SMALL: &[&str] = &["the", "my", "window", "windows", "all", "night", "light", "top", "do", "not", "disturb"];
        let bare = |part: &String| {
            let part = part.to_lowercase();
            let words: Vec<&str> = part.split(' ').collect();
            words.iter().all(|word| NAMES.contains(word) || SMALL.contains(word)) && words.iter().any(|word| NAMES.contains(word) || *word == "light" || *word == "disturb")
        };
        parts[1..].iter().all(bare).then(|| verb.to_string())
    }

    /// True when the first part has the verb for all of them. The model tends
    /// to read it for the first one only.
    pub fn shares_a_verb(&self) -> bool {
        let parts: Vec<String> = parts(&self.text);
        parts.len() > 1 && self.shared_verb(&parts).is_some_and(|verb| verb != "mute" && verb != "unmute")
    }

    /// True when the reply to the whole list is not expected to be the plan. It
    /// holds three settings, "gaps 12" is two of them, and a shared verb is
    /// read for the first part only. "Gaps off" is one command and leaves room.
    /// `parts` are the `clauses`. With "remind" or a length of time in the
    /// request the whole is read first, because it may be a reminder, and then
    /// the reply to the whole is the plan.
    pub fn outgrows_a_reply(&self, parts: &[String]) -> bool {
        let pair = |part: &String| part.contains(|c: char| c.is_ascii_digit()) && ["gap", "opacity"].iter().any(|name| part.to_lowercase().contains(name));
        parts.len() > 1
            && (parts.len() > MAX_ACTIONS || self.shares_a_verb() || parts.len() == MAX_ACTIONS && parts.iter().any(pair))
            && !self.text.to_lowercase().contains("remind")
            && times(&self.text).0.is_empty()
    }

    /// A number of the request that is in none of the actions, as when "inner
    /// gaps 4 outer gaps 12" came out as one gap.
    pub fn lost_a_number(&self, actions: &[Action]) -> bool {
        // Keys, texts and times have numbers of their own, and are read
        // elsewhere.
        let plain = |action: &Action| match action {
            Action::Cmd { .. } => !is_reminder(action),
            Action::Set { key, to } => !to.ends_with(['s', 'm', 'h']) && !key.starts_with("clock."),
            _ => false,
        };
        if !actions.iter().all(plain) {
            return false;
        }
        let there: Vec<f64> = actions.iter().flat_map(numbers_of).collect();
        let bare = |word: &str| -> Option<f64> { close_edge(word).trim_end_matches("px").trim_end_matches('%').parse().ok().filter(|n: &f64| n.is_finite()) };
        let said: Vec<f64> = self.text.split(' ').filter_map(bare).collect();
        said.len() > 1 && said.iter().any(|n| !there.iter().any(|m| (m - n).abs() < 0.001 || (m * 100.0 - n).abs() < 0.1))
    }

    /// One reply out of the replies to the parts of `left_out`. `None` for a
    /// part means the model's reply to it could not be used.
    pub fn together(&self, whole: Vec<Action>, parts: Vec<(String, Option<Vec<Action>>)>) -> Vec<Action> {
        let mut all: Vec<Action> = Vec::new();
        for (part, actions) in parts {
            match actions.filter(|actions| !actions.is_empty() && !actions.iter().any(is_talk)) {
                Some(actions) => {
                    for action in actions {
                        if !all.contains(&action) {
                            all.push(action);
                        }
                    }
                }
                None => {
                    return vec![not_understood(&part)];
                }
            }
        }
        if changes(&all) > MOST {
            return vec![Action::Handoff {
                reason: format!("Makase makes up to {MOST} changes at a time."),
            }];
        }
        // A part can read as something else on its own.
        if !whole.iter().all(|action| all.contains(action)) {
            return vec![Action::Handoff { reason: ONE_BY_ONE.into() }];
        }
        all
    }

    /// The model stops at 100 when it copies "volume 1000", as no value it was
    /// trained on is longer. The whole number goes back in, and the planner
    /// refuses it with the range.
    fn complete(&self, action: &mut Action) {
        let said = numbers(&self.text);
        let whole = |value: &str| -> Option<String> {
            let start = value.find(|c: char| c.is_ascii_digit())?;
            let digits: String = value[start..].chars().take_while(char::is_ascii_digit).collect();
            if said.iter().any(|n| n.to_string() == digits) {
                return None;
            }
            let long = said.iter().find(|n| n.fract() == 0.0 && **n >= 1000.0 && n.to_string().starts_with(&digits))?;
            Some(value.replacen(&digits, &long.to_string(), 1))
        };
        match action {
            Action::Cmd { argv } => {
                let Some(rule) = policy::find(argv) else { return };
                for (value, spec) in argv[rule.prefix.len()..].iter_mut().zip(rule.args) {
                    // A reminder's time has been worked out already.
                    if matches!(spec, Arg::IntOr { .. } | Arg::PercentOr(_)) {
                        *value = whole(value).unwrap_or_else(|| value.clone());
                    }
                }
            }
            Action::Set { key, to } if settings::find(key).is_some_and(|setting| matches!(setting.kind, Kind::Int { .. } | Kind::Percent)) => {
                *to = whole(to).unwrap_or_else(|| to.clone());
            }
            _ => {}
        }
    }

    /// Why the request is more than Makase does, where the model did not see it
    /// and wrote a plan for something else.
    fn beyond(&self, actions: &[Action]) -> Option<&'static str> {
        // No binding runs a script. With only app names on offer, "bind
        // super+k to ~/bin/backup.sh" came back as VS Code.
        let webapp = |action: &Action| {
            matches!(
                action,
                Action::Bind {
                    target: BindTarget::Webapp(_),
                    ..
                }
            )
        };
        let binds = actions.iter().any(|action| matches!(action, Action::Bind { .. }));
        let a_picture = ["wallpaper", "background", "picture"].iter().any(|word| self.text.contains(word));
        if binds && !a_picture && self.text.split(' ').any(|word| is_path(word) || is_script(word) && !actions.iter().any(webapp)) {
            return Some(NO_BIND);
        }
        // A reply holds three changes, and with four asked for one of them was
        // dropped without a word. Only a plain list is counted. In a longer
        // sentence a comma does not always start another change.
        let parts = parts(&self.text);
        let a_list = parts.len() > 3 && parts.iter().all(|part| part.split(' ').count() <= 5);
        let reminds = actions.iter().any(is_reminder);
        (actions.len() == 3 && a_list && !reminds).then_some(TOO_MANY)
    }

    /// The addresses the request asks a key to open, each with the place of that
    /// key in `actions`. The key and the address have to be in the same part,
    /// and every word in front of the address has to be known. "Super+n opens
    /// files, I open https://example.org by hand" does not ask for it.
    fn opened(&self, actions: &[Action]) -> Vec<(usize, String)> {
        const OPENS: &[&str] = &["open", "opens", "run", "runs", "start", "starts", "launch", "launches"];
        const BETWEEN: &[&str] = &["my", "the", "this", "a", "page", "site", "website", "address", "url", "link"];
        const ASKS: &[&str] = &[
            "bind",
            "map",
            "assign",
            "set",
            "change",
            "make",
            "let",
            "have",
            "use",
            "add",
            "key",
            "shortcut",
            "keybinding",
            "to",
            "i",
            "i'd",
            "want",
            "like",
            "can",
            "could",
            "you",
            "should",
            "will",
            "please",
            "just",
            "always",
            "now",
            "when",
            "press",
            "pressing",
            "with",
        ];
        const MODS: &[&str] = &["super", "shift", "ctrl", "alt"];
        const TURNS: &[&str] = &["but", "instead", "not", "no", "never", "don't", "dont", "without"];
        let words: Vec<&str> = self.text.split(' ').collect();
        let in_part = |(start, end): (usize, usize)| {
            let part: Vec<String> = words[start..end]
                .iter()
                .map(|word| close_edge(open_edge(word)).to_string())
                .filter(|word| !word.is_empty())
                .collect();
            // "super+k", or "super k" in words of their own.
            let first = part.iter().position(|word| word.contains('+') || MODS.contains(&word.as_str()))?;
            let mods = part[first..].iter().take_while(|word| MODS.contains(&word.as_str())).count();
            let end = first + if mods > 0 { mods + 1 } else { 1 };
            let chord = bind::normalize_keys(&part.get(first..end)?.join("+")).ok()?;
            let rest = [&part[..first], &part[end..]].concat();
            let bound = |action: &Action| matches!(action, Action::Bind { keys, .. } if *keys == chord);
            let key = actions.iter().position(bound)?;
            let at = rest.iter().position(|word| is_plain_http(word) || address(word).is_some())?;
            let (before, after) = (&rest[..at], &rest[at + 1..]);
            let known = before.iter().all(|word| [OPENS, BETWEEN, ASKS].iter().any(|list| list.contains(&word.as_str())));
            let lead = before.iter().rev().find(|word| !BETWEEN.contains(&word.as_str()))?;
            let asked = known && (OPENS.contains(&lead.as_str()) || lead == "to" || lead == "bind");
            let more = after.iter().any(|word| OPENS.contains(&word.as_str()) || TURNS.contains(&word.as_str()));
            (asked && !more).then(|| (key, rest[at].clone()))
        };
        spans(&self.text).into_iter().filter_map(in_part).collect()
    }

    /// The model cannot write `http://` or `https://192.168.1.1`, and picked
    /// something else for the key. The key gets the address as it was typed.
    fn settle_address(&self, mut actions: Vec<Action>) -> Result<Vec<Action>, String> {
        for (at, word) in self.opened(&actions) {
            let Action::Bind { label, target, .. } = &mut actions[at] else { continue };
            if is_plain_http(&word) {
                return Err("a key can only open a web address that starts with https://".into());
            }
            let Some(link) = address(&word).map(BindTarget::Webapp) else { continue };
            // The label of `https://192.168.1.1` comes back as "1".
            if *target != link || label.parse::<u8>().is_ok() {
                *label = host_name(&word);
                *target = link;
            }
        }
        Ok(actions)
    }

    /// The model knows some websites by name. For an app it has never heard of
    /// it can pick one of those, so "bind super+d to newsflash" opened Notion.
    /// When the request does not name the site and ends in a name nobody
    /// knows, the binding starts the program of that name.
    fn settle_site(&self, action: &mut Action) {
        let Action::Bind { label, target, .. } = action else { return };
        let BindTarget::Webapp(link) = &*target else { return };
        let Some((slug, name, _)) = bind::WEBAPP_ALIASES.iter().find(|(_, _, known)| known == link) else {
            return;
        };
        let letters = |text: &str| text.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
        let said = letters(&self.text);
        let host = site(link).unwrap_or_default();
        let named = name.split(' ').map(letters).filter(|word| word.len() > 2).chain([slug.to_string(), letters(name), host]);
        if named.into_iter().any(|name| !name.is_empty() && said.contains(&name)) || self.text.contains("web") {
            return;
        }
        let last = close_edge(open_edge(self.text.rsplit(' ').next().unwrap_or("")));
        let a_name = last.len() >= 4 && last.starts_with(|c: char| c.is_ascii_lowercase()) && last.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        if a_name && !known_words().contains_key(last) && distance(last, slug) > 2 && self.hints.ids.iter().any(|id| id == last) {
            *label = capital(last);
            *target = BindTarget::Launch(last.to_string());
        }
    }

    /// Some values are one of a few numbers, such as the scaling steps of a
    /// monitor. Asked for one that is not there, the model can only pick
    /// another, so "scaling 7" came back as 1.75. If the request has numbers
    /// and the reply has none of them, the user gets the list instead. Numbers
    /// that belong to the `others` in the reply say nothing about this one.
    fn check_choice(&self, action: &Action, others: &[&Action]) -> Result<(), String> {
        let picked: Option<(&str, Vec<&str>)> = match action {
            Action::Cmd { argv } => policy::find(argv).and_then(|rule| {
                let mut values = argv[rule.prefix.len()..].iter().zip(rule.args);
                values.find_map(|(value, spec)| match spec {
                    Arg::OneOf(choices) => Some((value.as_str(), choices.to_vec())),
                    _ => None,
                })
            }),
            Action::Set { key, to } => settings::find(key).and_then(|setting| match &setting.kind {
                Kind::Choice(choices) => Some((to.as_str(), choices.iter().map(|(word, _)| *word).collect())),
                _ => None,
            }),
            _ => None,
        };
        let Some((value, choices)) = picked else { return Ok(()) };
        let Ok(number) = value.parse::<f64>() else { return Ok(()) };
        let mut said = numbers(&self.text);
        for used in others.iter().flat_map(|other| numbers_of(other)) {
            match said.iter().position(|n| *n == used) {
                Some(at) => said.remove(at),
                // It came from a number written another way, such as 120
                // minutes from "2 hours", so what is left may not be this one's.
                None => return Ok(()),
            };
        }
        // 150% is 1.5.
        if said.is_empty() || said.iter().any(|n| *n == number || *n / 100.0 == number) {
            return Ok(());
        }
        Err(format!("that takes one of these: {}", choices.join(", ")))
    }

    /// Free text and the names of pictures, as typed.
    fn restore(&self, argv: &mut [String]) {
        let Some(rule) = policy::find(argv) else { return };
        for (value, spec) in argv[rule.prefix.len()..].iter_mut().zip(rule.args) {
            if !matches!(spec, Arg::Free { .. } | Arg::Media) {
                continue;
            }
            if let Some((start, end)) = self.place_of(value) {
                let last = end - start - 1;
                let copied: Vec<&str> = self.typed[start..end]
                    .iter()
                    .enumerate()
                    .map(|(i, word)| {
                        let word = if i == 0 { open_edge(word) } else { word };
                        if i == last {
                            close_edge(word)
                        } else {
                            word
                        }
                    })
                    .collect();
                *value = copied.join(" ");
            }
        }
    }

    /// The model copies the message of a reminder, and it drops a word of a long one
    /// at times: "bring my gym" for "bring my gym shoes". The words next to it that
    /// say no time belong to it.
    fn fill_message(&self, actions: &mut [Action]) {
        // A small word more or less says the same.
        const SMALL: &[&str] = &[
            "the", "a", "an", "my", "our", "your", "i", "we", "have", "has", "need", "needs", "got", "should", "must", "gotta", "want", "to", "that", "it", "it's", "its", "is",
            "are", "there", "there's", "about", "of", "for", "and", "please", "pls", "thanks", "thx", "ok", "okay", "me", "i'm", "im", "will", "be", "so", "just",
        ];
        const ASKS: &[&str] = &[
            "remind",
            "reminder",
            "reminders",
            "timer",
            "alarm",
            "me",
            "tell",
            "ping",
            "warn",
            "nudge",
            "alert",
            "set",
            "ring",
            "note",
            "wake",
            "please",
            "pls",
            "thanks",
            "thx",
            "then",
            "minutes",
            "minute",
            "min",
            "mins",
            "hours",
            "hour",
            "hrs",
            "hr",
            "h",
            "m",
            "am",
            "pm",
            "seconds",
            "noon",
            "midnight",
            "o'clock",
            "clock",
            "time",
            "now",
            "called",
            "saying",
            "says",
            "about",
        ];
        let mut all: Vec<&mut Vec<String>> = actions
            .iter_mut()
            .filter_map(|action| match action {
                Action::Cmd { argv } if argv[0] == "reminder" && argv.get(1).is_some_and(|n| n.parse::<u32>().is_ok()) => Some(argv),
                _ => None,
            })
            .collect();
        let [argv] = all.as_mut_slice() else { return };
        let words: Vec<&str> = self.text.split(' ').collect();
        let (said, _) = times(&self.text);
        // "My shift ends in 2 hours, tell me" has it in front of the time.
        let led = |time: &Length| {
            let (_, last) = spans(&self.text).into_iter().find(|(from, to)| *from <= time.start && time.start < *to)?;
            let behind = || words[last..].iter().map(|word| close_edge(open_edge(word)));
            let tells = behind().any(|word| ["remind", "tell", "ping", "warn", "nudge", "alert", "shout", "poke", "heads"].contains(&word));
            let asks = |word: &str| ASKS.contains(&word) || ["give", "a", "shout", "poke", "heads", "up"].contains(&word);
            let at = if time.start > 1 { time.start - 1 } else { time.end };
            (time.after_in && tells && (at < time.start) == (time.end == last) && behind().all(asks)).then_some((at, at))
        };
        let place = match argv.get(2) {
            Some(text) => self.place_of(text),
            None => said.first().filter(|_| said.len() == 1).and_then(led),
        };
        let Some((start, end)) = place else { return };
        let Some((first, last)) = spans(&self.text).into_iter().find(|(from, to)| *from <= start && start < *to) else {
            return;
        };
        let bare = |at: usize| close_edge(open_edge(words[at]));
        let asks = |at: usize| ASKS.contains(&bare(at)) || said.iter().any(|time| (time.start..time.end).contains(&at)) || is_when(&words[at..]);
        // "To" begins the message behind "remind me" and behind a time.
        let begins = |at: usize| ["to", "that"].contains(&bare(at)) && (at == first || asks(at - 1) || is_when(&words[at - 1..]));
        let from = (first..start)
            .rev()
            .take_while(|&at| !asks(at) && !begins(at) && !words[at].ends_with([':', '.']))
            .last()
            .unwrap_or(start);
        let to = (end..last)
            .take_while(|&at| !asks(at) && !words[at - 1].ends_with(['.', ':', '!', '?']))
            .last()
            .map_or(end, |at| at + 1);
        let adds = |mut range: std::ops::Range<usize>| range.any(|at| !SMALL.contains(&bare(at).to_lowercase().as_str()));
        let (from, to) = (if adds(from..start) { from } else { start }, if adds(end..to) { to } else { end });
        if (from, to) != (start, end) {
            argv.truncate(2);
            argv.push(words[from..to].join(" "));
        }
    }

    /// Which words of the request `text` is a run of.
    fn place_of(&self, text: &str) -> Option<(usize, usize)> {
        let read: Vec<&str> = self.text.split(' ').collect();
        let wanted: Vec<&str> = text.split(' ').collect();
        let bare = |word: &'_ str| close_edge(open_edge(word)).to_string();
        let same = |a: &str, b: &str| a == b || bare(a) == bare(b);
        (0..(read.len() + 1).saturating_sub(wanted.len()))
            .find(|&start| wanted.iter().zip(&read[start..]).all(|(a, b)| same(a, b)))
            .map(|start| (start, start + wanted.len()))
    }

    fn settle_reminders(&self, actions: &mut Vec<Action>) -> Result<(), String> {
        let mut timed: Vec<&mut Vec<String>> = actions
            .iter_mut()
            .filter_map(|action| match action {
                Action::Cmd { argv } if argv.first().is_some_and(|word| word == "reminder") && argv.get(1).is_some_and(|n| n.parse::<u32>().is_ok()) => Some(argv),
                _ => None,
            })
            .collect();
        if timed.is_empty() {
            return Ok(());
        }
        let (said, loose) = times(&self.text);
        // "in 20 minutes to check the 2 hour roast" has one time that says
        // when. The other is in the message.
        let messages: Vec<(usize, usize)> = timed.iter().filter_map(|argv| argv.get(2)).filter_map(|text| self.place_of(text)).collect();
        let outside: Vec<&Length> = said
            .iter()
            .filter(|time| !messages.iter().any(|(start, end)| time.start >= *start && time.end <= *end))
            .collect();
        let when: Vec<&Length> = match (outside.len(), said.as_slice()) {
            (n, _) if n == timed.len() => outside,
            // The model took the time for a part of the message.
            (0, [only]) if timed.len() == 1 && only.after_in => vec![only],
            (0, _) => return Ok(()),
            _ => {
                // "in 5 minutes to stretch and in 30 to eat". The model
                // copied each number, or it made one up and has to ask.
                let copied = |argv: &Vec<String>| {
                    let written: Option<f64> = argv[1].parse().ok();
                    outside.iter().map(|time| time.minutes).chain(loose.iter().copied()).any(|said| Some(said) == written)
                };
                if !timed.iter().all(|argv| copied(argv)) {
                    *actions = vec![Action::Ask { question: WHEN.into() }];
                }
                return Ok(());
            }
        };
        for (argv, time) in timed.iter_mut().zip(when) {
            if time.minutes.fract() != 0.0 || !(1.0..=LONGEST).contains(&time.minutes) {
                return Err("Makase can only set a reminder for the next 48 hours, in whole minutes".into());
            }
            argv[1] = format!("{}", time.minutes);
        }
        Ok(())
    }
}

/// Whether these words name a time or a day, such as "at 5", "in the morning" and
/// "tomorrow", and no part of what somebody wants to be reminded of.
fn is_when(words: &[&str]) -> bool {
    const DAY: &[&str] = &["tomorrow", "tonight", "today", "tmrw", "tmr", "later", "again", "every", "daily"];
    const LEADS: &[&str] = &["at", "in", "by", "on", "for", "after", "before", "around", "about", "until", "till", "this", "from"];
    const TIMES: &[&str] = &[
        "noon",
        "midnight",
        "half",
        "quarter",
        "morning",
        "afternoon",
        "evening",
        "night",
        "a",
        "an",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "fifteen",
        "twenty",
        "thirty",
        "forty",
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    let digit = |word: &str| word.starts_with(|c: char| c.is_ascii_digit());
    let word = |at: usize| words.get(at).map_or("", |word| close_edge(open_edge(word)));
    let next = if word(1) == "the" { word(2) } else { word(1) };
    digit(word(0)) || DAY.contains(&word(0)) || LEADS.contains(&word(0)) && (digit(next) || TIMES.contains(&next) || DAY.contains(&next))
}

/// What the model says when it has no idea.
pub const WHAT: &str = "What would you like to change?";

pub fn is_reminder(action: &Action) -> bool {
    matches!(action, Action::Cmd { argv } if argv.first().is_some_and(|word| word == "reminder"))
}

pub fn is_too_many(actions: &[Action]) -> bool {
    matches!(actions, [Action::Handoff { reason }] if reason == TOO_MANY)
}

pub fn not_understood(part: &str) -> Action {
    Action::Handoff {
        reason: format!("Makase did not understand \"{part}\", so nothing was planned."),
    }
}

/// Whether a part of a request starts with one of these words.
fn starts(part: &str, list: &[&str]) -> bool {
    switch::plain(part).iter().find(|word| *word != "please").is_some_and(|word| list.contains(&word.as_str()))
}

/// Whether a part of a list needs no value from the end of it: `mute the
/// volume`, `make the border red`, `floating layout`. Any other part gets the
/// value, also one with a name for a setting that is not known here.
fn is_whole(part: &str) -> bool {
    const DOES: &[&str] = &["hide", "remove", "mute", "unmute", "restart", "toggle", "disable", "no", "don't", "dont"];
    const STATES: &[&str] = &["on", "off", "layout", "theme", "browser", "opaque", "transparent", "disturb"];
    let part = part.trim_start_matches("no i ");
    let words = switch::plain(part);
    let last = words.last().map_or("", String::as_str);
    // "Lock and screensaver to 10 minutes" gives a time for both.
    let locks = starts(part, &["lock"]) && ["screen", "laptop", "computer", "pc", "machine", "desktop", "session", "it", "now"].contains(&last);
    let picks = starts(part, &["use"]) && ["bar", "dock"].contains(&last);
    // "Border on the right" says which border, and still needs a width.
    let sides = ["top", "bottom", "left", "right"].contains(&last) && switch::has(&words, &["bar", "dock"]);
    starts(part, DOES) && last != "delay" || locks || picks || sides || STATES.contains(&last) || settings::resolve_color(last).is_some()
}

/// The address a key can open for a typed one. One that starts with
/// `https://` stays as it is, also with a port, as a number or as one word.
/// `Hints` leaves those out, because it is also where a theme comes from.
fn address(word: &str) -> Option<String> {
    let word = close_edge(open_edge(word));
    if !word.contains("://") {
        return None;
    }
    url(word).or_else(|| {
        let rest = word.get(..8).filter(|start| start.eq_ignore_ascii_case("https://")).map(|_| &word[8..])?;
        let (host, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        let (name, port) = host.split_once(':').unwrap_or((host, "443"));
        let label_ok = |label: &str| !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        let ok = name.split('.').all(label_ok) && port.parse::<u16>().is_ok();
        ok.then(|| format!("https://{}{tail}", host.to_ascii_lowercase()))
    })
}

/// What to call an address: `Example`, `Nas`, or `192.168.1.1`, which has no
/// name in it.
fn host_name(link: &str) -> String {
    let host = link.split_once("://").map_or(link, |(_, rest)| rest).split(['/', '?', '#', ':']).next().unwrap_or("");
    let name = site(&format!("https://{host}")).filter(|name| name.parse::<u8>().is_err());
    capital(&name.unwrap_or_else(|| host.to_string()))
}

/// True for an address that `https://` would not reach as it stands, most
/// often a machine at home: `http://nas:8080`, `localhost:3000`.
fn is_plain_http(word: &str) -> bool {
    let word = close_edge(open_edge(word)).to_ascii_lowercase();
    if word.starts_with("http://") {
        return url(&word).is_none();
    }
    let host = word.split(['/', '?', '#']).next().unwrap_or("");
    let named = host
        .split_once(':')
        .is_some_and(|(name, port)| (name.contains('.') || name == "localhost") && port.len() > 1);
    named && address(&format!("https://{host}")).is_some()
}

/// `~/bin/backup`, `./start.sh`, `/opt/tools/run`.
fn is_path(word: &str) -> bool {
    let bare = close_edge(open_edge(word));
    let rest = ["~/", "./", "/"].iter().find_map(|start| bare.strip_prefix(start));
    rest.is_some_and(|rest| rest.len() > 1 && rest.starts_with(|c: char| c.is_alphanumeric() || c == '.'))
}

fn is_script(word: &str) -> bool {
    const ENDINGS: &[&str] = &["sh", "bash", "zsh", "fish", "py", "rb", "pl", "lua"];
    let bare = close_edge(open_edge(word));
    !bare.contains("://") && bare.rsplit_once('.').is_some_and(|(name, ending)| !name.is_empty() && ENDINGS.contains(&ending))
}

/// The things a request lists: `mute, lock and dim` is three.
pub fn parts(text: &str) -> Vec<String> {
    let words: Vec<&str> = text.split(' ').collect();
    let part = |(start, end): (usize, usize)| {
        words[start..end]
            .iter()
            .filter(|word| !word.is_empty())
            .map(|word| close_edge(word))
            .collect::<Vec<_>>()
            .join(" ")
    };
    spans(text).into_iter().map(part).collect()
}

/// Which words each of those is: where it starts and where it ends.
fn spans(text: &str) -> Vec<(usize, usize)> {
    const BETWEEN: &[&str] = &["and", "then", "plus", "also", "&"];
    const NOTHING: &[&str] = &["please", "pls", "plz", "hey", "hi", "ok", "okay", "thanks", "thank you", "now"];
    let words: Vec<&str> = text.split(' ').collect();
    let mut spans = Vec::new();
    let mut start = 0;
    for (at, word) in words.iter().enumerate() {
        if BETWEEN.contains(word) {
            spans.push((start, at));
            start = at + 1;
        } else if word.ends_with([',', ';']) {
            spans.push((start, at + 1));
            start = at + 1;
        }
    }
    spans.push((start, words.len()));
    spans.retain(|(start, end)| {
        let part = words[*start..*end]
            .iter()
            .map(|word| close_edge(word))
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        !part.is_empty() && !NOTHING.contains(&part.as_str())
    });
    spans
}

/// How many letters have to be added, dropped or changed.
pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let next = (corner + usize::from(x != *y)).min(row[j] + 1).min(row[j + 1] + 1);
            corner = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()]
}

/// The numbers in what an action sets.
fn numbers_of(action: &Action) -> Vec<f64> {
    let number = |word: &str| word.trim_start_matches(['+', '-']).trim_end_matches(['%', '-']).parse::<f64>().ok();
    match action {
        // A message can hold numbers too, and they are words of the request.
        Action::Cmd { argv } => argv.iter().flat_map(|arg| arg.split(' ')).filter_map(number).collect(),
        Action::Set { to, .. } => to.split(' ').filter_map(number).collect(),
        _ => Vec::new(),
    }
}

/// A request in capitals, or With Every Word Capitalized, in lower case.
/// Anything else is left as typed, and so is a path, where case counts.
fn one_case(text: &str) -> String {
    // An address keeps its case too, unless all of it is in capitals.
    let is_path = |word: &str| word.contains('~') || open_edge(word).starts_with('/') || word.contains('/') && word.chars().any(char::is_lowercase);
    let spoken: Vec<&str> = text.split(' ').filter(|word| !is_path(word) && word.chars().any(char::is_alphabetic)).collect();
    let capitals = spoken.iter().all(|word| !word.chars().any(char::is_lowercase));
    let titled = |word: &&str| {
        let mut letters = word.chars().filter(|c| c.is_alphabetic());
        // A word that starts with a digit, such as `10pm`, says nothing either way.
        word.starts_with(|c: char| c.is_ascii_digit()) || letters.next().is_some_and(char::is_uppercase)
    };
    if spoken.is_empty() || !(capitals || spoken.len() >= 2 && spoken.iter().all(titled)) {
        return text.to_string();
    }
    let lower: Vec<String> = text.split(' ').map(|word| if is_path(word) { word.to_string() } else { word.to_lowercase() }).collect();
    lower.join(" ")
}

/// The short forms of a chat as the words they stand for. The model was taught
/// those, and it makes a theme or a key of `pls`.
fn spelled_out(text: &str) -> String {
    const SHORT: &[(&str, &str)] = &[("pls", "please"), ("plz", "please"), ("thx", "thanks"), ("tnx", "thanks")];
    let words: Vec<&str> = text.split(' ').collect();
    let long = words.iter().enumerate().map(|(at, word)| {
        let bare = close_edge(open_edge(word));
        let asks = at > 0 && ["can", "could", "will", "would", "thank"].contains(&words[at - 1]);
        match SHORT.iter().find(|(short, _)| *short == bare) {
            Some((short, long)) => word.replacen(short, long, 1),
            None if bare == "u" && asks => word.replacen('u', "you", 1),
            None => word.to_string(),
        }
    });
    long.collect::<Vec<_>>().join(" ")
}

/// Words the training requests use, and whether each is common enough to be
/// put in place of another. `train/words.py` writes the list.
fn known_words() -> &'static HashMap<&'static str, bool> {
    static WORDS: OnceLock<HashMap<&'static str, bool>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let line = |line: &'static str| line.strip_prefix('*').map_or((line, false), |word| (word, true));
        include_str!("words.txt").lines().map(line).collect()
    })
}

/// Whether the training requests use this word.
#[cfg(any(feature = "llama", test))]
pub fn is_known(word: &str) -> bool {
    known_words().contains_key(word)
}

/// Whether the training requests or phrases have this word, or one it may be a
/// slip of. A word of one or two letters, a number and a name with a dash say too
/// little to ask about them.
pub fn is_heard(word: &str) -> bool {
    static COMMON: OnceLock<HashSet<&'static str>> = OnceLock::new();
    let common = COMMON.get_or_init(|| include_str!("common.txt").lines().collect());
    let knows = |word: &str| known_words().contains_key(word) || common.contains(word);
    let plain = word.len() >= 3 && word.bytes().all(|b| b.is_ascii_lowercase());
    let is_slip = || known_words().keys().any(|right| is_near(word, right));
    !plain || knows(word) || word.strip_suffix('s').is_some_and(knows) || is_slip()
}

/// Reads the lists of words. A session does it while its first request is typed.
pub fn get_ready() {
    is_real("");
    is_misspelt("");
    known_words();
}

/// Words and program names that are one letter away from a common word.
/// `train/slips.py` goes through every such slip and writes down the real ones.
fn is_real(word: &str) -> bool {
    static WORDS: OnceLock<HashSet<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| include_str!("real.txt").lines().collect()).contains(word)
}

/// The words of a request with one typing slip in each put right, when that
/// makes exactly one common word: `brigthness` and `brightnes` are both
/// `brightness`. A word the model knows is left alone, and so is anything that
/// may be a path, an address or a key chord, any word or program name in
/// `real.txt`, and a program that is on this machine, which `here` tells.
fn repair(text: &str, lists: &Lists, here: &dyn Fn(&str) -> bool) -> String {
    const MODS: &[&str] = &["super", "win", "windows", "meta", "mod", "shift", "alt", "ctrl", "control"];
    const OPENS: &[&str] = &[
        "open",
        "opens",
        "launch",
        "launches",
        "start",
        "starts",
        "run",
        "runs",
        "pin",
        "unpin",
        "install",
        "uninstall",
        "app",
        "application",
        "autostart",
        "add",
        "remove",
    ];
    let words: Vec<&str> = text.split(' ').collect();
    let bare: Vec<&str> = words.iter().map(|word| close_edge(open_edge(word))).collect();
    let keys = bare.iter().any(|word| word.split(['+', '-']).next().is_some_and(|first| MODS.contains(&first)));
    let fixed = words.iter().enumerate().map(|(i, word)| {
        // Where a request names a program, an unknown word is most likely a
        // name. Only a missing letter is put right there.
        let after = i > 0 && (OPENS.contains(&bare[i - 1]) || keys && ["to", "for"].contains(&bare[i - 1]));
        let last = keys && (i + 1 == words.len() || word.ends_with([',', ';']));
        let before = bare.get(i + 1).is_some_and(|next| ["app", "autostart", "startup"].contains(next));
        match repaired(bare[i], after || last || before, lists) {
            Some(right) if !here(bare[i]) => word.replacen(bare[i], right, 1),
            _ => word.to_string(),
        }
    });
    fixed.collect::<Vec<_>>().join(" ")
}

/// The one common word `word` is a slip of, if there is one.
fn repaired(word: &str, may_be_a_name: bool, lists: &Lists) -> Option<&'static str> {
    let plain = word.len() >= 4 && word.bytes().all(|b| b.is_ascii_lowercase());
    if !plain || known_words().contains_key(word) || is_installed(word, lists) {
        return None;
    }
    let only = |found: Vec<&'static str>| if let [one] = found[..] { Some(one) } else { None };
    if word.len() >= 5 {
        let mut swaps: Vec<&'static str> = Vec::new();
        for at in 0..word.len() - 1 {
            let mut letters = word.as_bytes().to_vec();
            letters.swap(at, at + 1);
            let swapped = String::from_utf8(letters).unwrap_or_default();
            if let Some((right, true)) = known_words().get_key_value(swapped.as_str()) {
                if swapped != word && !swaps.contains(right) {
                    swaps.push(right);
                }
            }
        }
        if !swaps.is_empty() {
            return only(swaps);
        }
    }
    if is_real(word) {
        return None;
    }
    // A missing letter, then one too many, then a wrong one. People seldom get
    // the first letter wrong or put one in front, and names are made that way.
    let near = |len: usize, any_start: bool| -> Vec<&'static str> {
        let words = known_words().iter().filter(|(right, common)| **common && right.len() == len);
        words
            .map(|(right, _)| *right)
            .filter(|right| (any_start || right.as_bytes()[0] == word.as_bytes()[0]) && distance(word, right) == 1)
            .collect()
    };
    let mut found = near(word.len() + 1, true);
    if found.is_empty() && word.len() >= 5 && !may_be_a_name {
        found = near(word.len() - 1, false);
        if found.is_empty() {
            found = near(word.len(), false);
        }
    }
    only(found)
}

/// Whether `word` is a typing slip of one in `list`, for words the training
/// requests do not use. Two neighbours are swapped, or a letter is missing, one
/// too many or wrong. Long words may have two of those.
pub fn is_slip(word: &str, list: &[&str]) -> bool {
    word.len() >= 4 && is_no_word(word) && list.iter().any(|right| is_near(word, right))
}

/// Wrong spellings that `words.txt` or `real.txt` has, so that the model gets
/// them as they are. Nobody means a word of its own by one of them.
const MISSPELT: &str = "actvate aditional backgroud backround backrounds bakcground bakground bakgrounds batery bettery betwen biger brighness brigthness calculater calender canel chage \
    chagne chane changs chaging chenge chnage chnge clipbord clour compter consol defualt delet delets desktip desktob diable disbale disble editer enalbe enble fastr foder froward \
    fullscren gogle hte increse keybaord keyboarrd keybord lanch lauch launchs launnch layour layput leaunch lok machin memry mut nxt ope opn panle pervious playes proces profle quiter remider remindr \
    remiders remindrs remov remve remvoe runing sapce scren scree searchs shorcuts shortcurs shotcuts shortuts shw slighty smalles spead speakrs spoify swich swith swtch swtich sytem teh \
    temrinal theem theeme themme togle untill volum volumn volums whats widht widnow";

/// Whether this is in no list of words, or only as a wrong spelling.
pub fn is_no_word(word: &str) -> bool {
    let plain = word.bytes().all(|b| b.is_ascii_lowercase());
    plain && (is_misspelt(word) || word.len() >= 4 && !known_words().contains_key(word) && !is_real(word))
}

/// True if `word` is one of the words in `list`, which a space stands between. The
/// rules ask this thousands of times for a long request, so it looks at each letter of
/// the list once and cuts nothing out.
pub fn in_list(list: &str, word: &str) -> bool {
    let (all, word) = (list.as_bytes(), word.as_bytes());
    let Some(first) = word.first() else { return false };
    if word.contains(&b' ') {
        return false;
    }
    let is_end = |at: usize| all.get(at).is_none_or(u8::is_ascii_whitespace);
    let last = (all.len() + 1).saturating_sub(word.len());
    (0..last).any(|at| all[at] == *first && (at == 0 || is_end(at - 1)) && is_end(at + word.len()) && all[at..].starts_with(word))
}

/// Whether one slip makes `word` of `right`. In a short word only two swapped
/// letters are one, as a letter more or less makes another word of it. The ones
/// that make no word are in the list above.
pub fn is_near(word: &str, right: &str) -> bool {
    // This runs for thousands of pairs while a request is read. Two letters have
    // up to eight bytes.
    if word == right || word.len().abs_diff(right.len()) > 8 {
        return false;
    }
    let (typed, meant) = (word.as_bytes(), right.as_bytes());
    let swapped = || {
        let at = typed.iter().zip(meant).position(|(one, other)| one != other)?;
        let is_turned = typed.get(at + 1) == meant.get(at) && typed.get(at) == meant.get(at + 1);
        Some(is_turned && typed[at + 2..] == meant[at + 2..])
    };
    if typed.len() == meant.len() && swapped() == Some(true) {
        return true;
    }
    if typed.first() != meant.first() || right.len() < 4 {
        return false;
    }
    // Each letter more or less is one step of `distance`.
    if word.len().abs_diff(right.len()) > 2 && word.is_ascii() && right.is_ascii() {
        return false;
    }
    match distance(word, right) {
        1 => right.len() >= 5 || is_misspelt(word),
        2 => right.len() >= 10,
        _ => false,
    }
}

fn is_misspelt(word: &str) -> bool {
    static ALL: OnceLock<HashSet<&str>> = OnceLock::new();
    ALL.get_or_init(|| MISSPELT.split_whitespace().collect()).contains(word)
}

/// How many words at the start of a request only call Makase: `hey makase,`.
pub fn greeting(typed: &str) -> usize {
    const HELLO: &[&str] = &["hey", "hi", "hello", "ok", "okay", "yo"];
    let words: Vec<&str> = typed.split(' ').collect();
    let is = |at: usize, wanted: &[&str]| words.get(at).is_some_and(|word| wanted.contains(&close_edge(word).to_lowercase().as_str()));
    let comma = |at: usize| words.get(at).is_some_and(|word| word.ends_with([',', '!']));
    let count = match () {
        _ if is(0, HELLO) && is(1, &["makase"]) => 2,
        // HEY is a mail service, so without a comma it may be the subject.
        _ if (is(0, HELLO) || is(0, &["makase"])) && comma(0) => 1,
        _ => 0,
    };
    if count < words.len() {
        count
    } else {
        0
    }
}

fn is_installed(word: &str, lists: &Lists) -> bool {
    lists
        .themes
        .iter()
        .chain(&lists.fonts)
        .any(|name| name.split([' ', '-', '_']).any(|part| part.eq_ignore_ascii_case(word)))
}

/// A length of time a request states, and the words that state it.
#[derive(Debug, Clone, PartialEq)]
struct Length {
    minutes: f64,
    start: usize,
    end: usize,
    /// `in` or `after` stands in front of it.
    after_in: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Word(String),
    /// The end of a clause, or something with a meaning not known here.
    Stop,
}

/// Splits words into numbers and letters: `2h30m`, `15-minute`, `1.5h`.
/// Each token carries the place of the word it came from.
fn tokens(text: &str) -> Vec<(Token, usize)> {
    let mut out = Vec::new();
    for (place, word) in text.split(' ').enumerate() {
        let bare = close_edge(open_edge(word));
        // A clock time, an address or a file name.
        let odd = bare.contains([':', '/', '~', '@', '+']) || bare.starts_with('-');
        if odd {
            out.push((Token::Stop, place));
            continue;
        }
        let mut rest = bare;
        while let Some(first) = rest.chars().next() {
            let end = if first.is_ascii_digit() {
                number_end(rest)
            } else if first.is_alphabetic() {
                rest.find(|c: char| c.is_ascii_digit() || matches!(c, '-' | '.' | ',')).unwrap_or(rest.len())
            } else {
                first.len_utf8()
            };
            let (piece, after) = rest.split_at(end);
            rest = after;
            if first.is_ascii_digit() {
                out.push((number_in(piece).map_or(Token::Stop, Token::Number), place));
            } else if first.is_alphabetic() {
                out.push((Token::Word(piece.to_lowercase()), place));
            } else if first != '-' && first != ',' {
                out.push((Token::Stop, place));
            }
        }
        // "in 2 hours, 30 minutes" is one time. Any other mark ends a clause.
        if word.ends_with(['.', ';', '!', '?', ':', ')']) {
            out.push((Token::Stop, place));
        }
    }
    out
}

/// Where the number at the start of `text` ends. A comma is part of it when a
/// digit follows, as in `1,5` and `1,000`.
fn number_end(text: &str) -> usize {
    let bytes = text.as_bytes();
    let inside = |at: usize| match bytes[at] {
        b',' => bytes.get(at + 1).is_some_and(u8::is_ascii_digit),
        byte => byte.is_ascii_digit() || byte == b'.',
    };
    (0..bytes.len()).find(|&at| !inside(at)).unwrap_or(bytes.len())
}

/// `1.5`, `1,5` and `1,000`. Much of the world writes a comma where English
/// has a point. Three digits after it are thousands.
fn number_in(piece: &str) -> Option<f64> {
    match piece.split_once(',') {
        None => piece.parse().ok(),
        Some((whole, rest)) if whole.contains('.') || rest.contains([',', '.']) => None,
        Some((whole, rest)) if rest.len() == 3 && whole != "0" => format!("{whole}{rest}").parse().ok(),
        Some((whole, rest)) => format!("{whole}.{rest}").parse().ok(),
    }
}

fn small_number(word: &str) -> Option<f64> {
    const SMALL: &[&str] = &[
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    SMALL.iter().position(|small| *small == word).map(|at| at as f64 + 1.0)
}

fn tens(word: &str) -> Option<f64> {
    const TENS: &[&str] = &["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    TENS.iter().position(|ten| *ten == word).map(|at| (at as f64 + 2.0) * 10.0)
}

/// Minutes in one of these.
fn unit(word: &str) -> Option<f64> {
    Some(match word {
        "s" | "sec" | "secs" | "second" | "seconds" => 1.0 / 60.0,
        "m" | "min" | "mins" | "minute" | "minutes" => 1.0,
        "h" | "hr" | "hrs" | "hour" | "hours" => 60.0,
        "d" | "day" | "days" => 1440.0,
        "week" | "weeks" => 10080.0,
        _ => return None,
    })
}

/// Reads one length of time from a list of tokens.
struct Reader<'a> {
    tokens: &'a [(Token, usize)],
    at: usize,
}

impl Reader<'_> {
    fn word(&self, ahead: usize) -> &str {
        match self.tokens.get(self.at + ahead) {
            Some((Token::Word(word), _)) => word,
            _ => "",
        }
    }

    /// Steps past `phrase` if it comes next.
    fn eat(&mut self, phrase: &str) -> bool {
        let there = phrase.split(' ').enumerate().all(|(ahead, word)| self.word(ahead) == word);
        if there {
            self.at += phrase.split(' ').count();
        }
        there
    }

    /// `90`, `1.5`, `forty five`, `a couple of`, or `an`.
    fn number(&mut self) -> Option<f64> {
        if let Some((Token::Number(n), _)) = self.tokens.get(self.at) {
            self.at += 1;
            return Some(*n);
        }
        if self.eat("a couple of") || self.eat("a couple") || self.eat("couple of") {
            return Some(2.0);
        }
        if let Some(ten) = tens(self.word(0)) {
            self.at += 1;
            let one = small_number(self.word(0)).filter(|n| *n < 10.0);
            self.at += usize::from(one.is_some());
            return Some(ten + one.unwrap_or(0.0));
        }
        let small = small_number(self.word(0)).or(matches!(self.word(0), "a" | "an").then_some(1.0))?;
        self.at += 1;
        Some(small)
    }

    fn half(&mut self) -> f64 {
        if self.eat("and a half") || self.eat("and half") {
            0.5
        } else if self.eat("and a quarter") {
            0.25
        } else {
            0.0
        }
    }

    /// A number and its unit, and the size of the unit.
    fn part(&mut self) -> Option<(f64, f64)> {
        for (phrase, share) in [
            ("half an hour", 0.5),
            ("half hour", 0.5),
            ("a half hour", 0.5),
            ("half a minute", 0.5 / 60.0),
            ("half a day", 12.0),
            ("a quarter of an hour", 0.25),
            ("quarter of an hour", 0.25),
            ("a quarter hour", 0.25),
            ("three quarters of an hour", 0.75),
        ] {
            if self.eat(phrase) {
                return Some((share * 60.0, 60.0));
            }
        }
        let start = self.at;
        let mut n = self.number()?;
        if self.eat("quarters of an hour") {
            return Some((n * 15.0, 60.0));
        }
        n += self.half();
        let Some(size) = unit(self.word(0)) else {
            self.at = start;
            return None;
        };
        self.at += 1;
        n += self.half();
        Some((n * size, size))
    }

    /// "1 hour 30" and "an hour and fifteen" leave the minutes to the reader.
    fn bare_minutes(&mut self) -> Option<f64> {
        let start = self.at;
        let article = matches!(self.word(0), "a" | "an");
        // The "20" of "1h20 timer", and not the one of "1h20m".
        let glued = start > 0 && matches!((self.tokens.get(start - 1), self.tokens.get(start)), (Some((_, before)), Some((Token::Number(_), at))) if before == at);
        let n = self
            .number()
            .filter(|n| !article && n.fract() == 0.0 && *n < 60.0 && !(glued && unit(self.word(0)).is_some()));
        if n.is_none() || !glued && !self.at_an_end() {
            self.at = start;
            return None;
        }
        n
    }

    /// Whether what comes next cannot be something the number before counts.
    fn at_an_end(&self) -> bool {
        match self.tokens.get(self.at) {
            Some((Token::Word(word), _)) => matches!(word.as_str(), "to" | "for" | "about" | "that"),
            Some((Token::Number(_), _)) => false,
            Some((Token::Stop, _)) | None => true,
        }
    }

    /// Parts that get smaller are one length: `1 hour and 20 minutes`.
    fn length(&mut self) -> Option<f64> {
        let (mut total, mut size) = self.part()?;
        loop {
            let before = self.at;
            let _ = self.eat("and");
            if size == 60.0 {
                if let Some(minutes) = self.bare_minutes() {
                    return Some(total + minutes);
                }
            }
            match self.part() {
                Some((more, smaller)) if smaller < size => {
                    total += more;
                    size = smaller;
                }
                _ => {
                    self.at = before;
                    return Some(total);
                }
            }
        }
    }
}

/// The minutes of a text that is one length of time and nothing else, such as
/// "an hour and a half".
pub fn length_of(text: &str) -> Option<f64> {
    let apart = hours_apart(text).or_else(|| share_of_an_hour(text));
    let tokens = tokens(apart.as_deref().unwrap_or(text));
    let mut reader = Reader { tokens: &tokens, at: 0 };
    let minutes = reader.length()?;
    // Thirds of a minute do not add up in binary.
    (reader.at == tokens.len()).then_some((minutes * 1000.0).round() / 1000.0)
}

/// "1:30 hours" and "1:30h" as "1 hours 30 minutes".
fn hours_apart(text: &str) -> Option<String> {
    let (first, rest) = text.split_once(' ').unwrap_or((text, ""));
    let (time, unit) = first.find(|c: char| c.is_ascii_alphabetic()).map_or((first, rest), |at| first.split_at(at));
    let (hours, minutes) = time.split_once(':')?;
    let is_number = |text: &str| !text.is_empty() && text.len() < 3 && text.bytes().all(|byte| byte.is_ascii_digit());
    let fits = is_number(hours) && minutes.len() == 2 && is_number(minutes) && ["h", "hr", "hrs", "hour", "hours"].contains(&unit);
    fits.then(|| format!("{hours} hours {minutes} minutes"))
}

/// "3/4 of an hour" and "1/2 hour" in minutes.
fn share_of_an_hour(text: &str) -> Option<String> {
    let (share, rest) = text.split_once(' ')?;
    let minutes = match share {
        "1/4" | "\u{bc}" => 15,
        "1/2" | "\u{bd}" => 30,
        "3/4" | "\u{be}" => 45,
        _ => return None,
    };
    ["of an hour", "an hour", "hour"].contains(&rest).then(|| format!("{minutes} minutes"))
}

/// Every length of time in the request that says one thing only, and the
/// numbers that are no part of one. A time before something else is left
/// out, and so is one that repeats.
fn times(text: &str) -> (Vec<Length>, Vec<f64>) {
    let tokens = tokens(text);
    let mut reader = Reader { tokens: &tokens, at: 0 };
    let (mut said, mut loose) = (Vec::new(), Vec::new());
    while reader.at < tokens.len() {
        let from = reader.at;
        let Some(minutes) = reader.length() else {
            reader.at = from;
            // "a" is one of something, and not a number the model copies.
            let article = matches!(&tokens[from].0, Token::Word(word) if word == "a" || word == "an");
            let after_in = from > 0 && matches!(&tokens[from - 1].0, Token::Word(word) if word == "in" || word == "after");
            match reader.number() {
                Some(_) if article => {}
                // "in 5 to call Sam" is in 5 minutes.
                Some(n) if after_in && n.fract() == 0.0 && reader.at_an_end() => said.push(Length {
                    minutes: n,
                    start: tokens[from].1,
                    end: tokens[reader.at - 1].1 + 1,
                    after_in,
                }),
                Some(n) => loose.push(n),
                None => reader.at = from + 1,
            }
            continue;
        };
        let word_at = |at: Option<usize>| match at.and_then(|at| tokens.get(at)) {
            Some((Token::Word(word), _)) => word.as_str(),
            // "1 hour 30 45" says nothing.
            Some((Token::Number(_), _)) => "?",
            _ => "",
        };
        let (previous, next) = (word_at(from.checked_sub(1)), word_at(Some(reader.at)));
        let after_in = matches!(previous, "in" | "after" | "within");
        let unclear = matches!(previous, "every" | "each" | "last") || matches!(next, "before" | "ago" | "past" | "til" | "till" | "until" | "earlier" | "?");
        // "take a second look", "once a day"
        let article = matches!(tokens[from], (Token::Word(ref word), _) if word == "a") && reader.at - from == 2 && !after_in;
        if unclear || article {
            continue;
        }
        said.push(Length {
            // Thirds of a minute do not add up in binary.
            minutes: (minutes * 1000.0).round() / 1000.0,
            start: tokens[from].1,
            end: tokens[reader.at - 1].1 + 1,
            after_in,
        });
    }
    (said, loose)
}

/// The numbers in the request. One that is part of a name, as in `4k` and
/// `h264`, is not among them.
fn numbers(text: &str) -> Vec<f64> {
    let tokens = tokens(text);
    let mut reader = Reader { tokens: &tokens, at: 0 };
    let mut out = Vec::new();
    while reader.at < tokens.len() {
        let from = reader.at;
        let Some(n) = reader.number() else {
            reader.at = from + 1;
            continue;
        };
        let n = n + reader.half();
        let place = tokens[from].1;
        let after = match tokens.get(reader.at) {
            Some((Token::Word(word), at)) if *at == place => word.as_str(),
            _ => "",
        };
        let glued_before = from > 0 && tokens[from - 1].1 == place && matches!(tokens[from - 1].0, Token::Word(_));
        let article = matches!(&tokens[from].0, Token::Word(word) if word == "a" || word == "an");
        if !article && !glued_before && matches!(after, "" | "x" | "g" | "ghz" | "finger" | "fingers") {
            out.push(n);
        }
    }
    out
}

/// Minutes as people say them: `90` is `1 hour 30 minutes`.
pub fn spoken_minutes(minutes: u32) -> String {
    let plural = |n: u32, word: &str| if n == 1 { format!("1 {word}") } else { format!("{n} {word}s") };
    match (minutes / 60, minutes % 60) {
        (0, m) => plural(m, "minute"),
        (h, 0) => plural(h, "hour"),
        (h, m) => format!("{} {}", plural(h, "hour"), plural(m, "minute")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prompt;

    fn lists() -> Lists {
        Lists {
            themes: vec!["Tokyo Night".into(), "Catppuccin Latte".into(), "Oblivoin".into()],
            fonts: vec!["JetBrainsMono Nerd Font".into()],
        }
    }

    fn read(typed: &str) -> Request {
        Request::read(&prompt::request(typed), &lists(), &|_| false)
    }

    fn cmd(argv: &[&str]) -> Action {
        Action::Cmd {
            argv: argv.iter().map(|word| word.to_string()).collect(),
        }
    }

    /// The reminders left of the model's, as `minutes message`, or `ask` or `refused`.
    fn reminders(typed: &str, model: &[&[&str]]) -> Vec<String> {
        let actions = model
            .iter()
            .map(|args| {
                let mut argv = vec!["reminder"];
                argv.extend(*args);
                cmd(&argv)
            })
            .collect();
        match read(typed).settle(actions, &[]) {
            Err(why) => {
                assert!(why.contains("48 hours"), "{why}");
                vec!["refused".into()]
            }
            Ok(actions) => actions
                .into_iter()
                .map(|action| match action {
                    Action::Cmd { argv } => argv[1..].join(" "),
                    Action::Ask { question } => {
                        assert!(crate::talk::QUESTIONS.contains(&question.as_str()));
                        "ask".into()
                    }
                    other => panic!("{other:?}"),
                })
                .collect(),
        }
    }

    fn minutes(typed: &str) -> Vec<f64> {
        times(&read(typed).text).0.iter().map(|time| time.minutes).collect()
    }

    #[test]
    fn a_word_is_in_a_list_only_as_a_whole() {
        let list = "mute unmute the up";
        for word in list.split(' ') {
            assert!(in_list(list, word), "{word}");
        }
        for word in ["", "mut", "ute", "unmute the", "u", "p", "upper", "the up upper list"] {
            assert!(!in_list(list, word), "{word}");
        }
        assert!(!in_list("", "up"));
    }

    #[test]
    fn capitals_are_read_in_lower_case() {
        for (typed, text) in [
            ("BAR BOTTOM", "bar bottom"),
            ("TURN OFF WI-FI!", "turn off wi-fi!"),
            ("Move The Bar To The Left", "move the bar to the left"),
            ("Bar Bottom", "bar bottom"),
            ("Remind Me In 10 Minutes", "remind me in 10 minutes"),
            ("SET BRIGHTNESS TO 40%", "set brightness to 40%"),
            ("BIND SUPER+F TO HTTPS://EXAMPLE.COM/NEWS", "bind super+f to https://example.com/news"),
        ] {
            assert_eq!(read(typed).text, text);
        }
        // A capital in the usual place is how the training requests look too.
        for same in [
            "Move the bar to the left",
            "bind SUPER+F to Firefox",
            "use Tokyo Night",
            "Nord",
            "remind me to call Sam",
            "40%",
            "",
        ] {
            assert_eq!(read(same).text, same);
        }
    }

    #[test]
    fn a_path_or_an_address_keeps_its_case() {
        assert_eq!(read("SET BACKGROUND TO ~/Pictures/Wall.PNG").text, "set background to ~/Pictures/Wall.PNG");
        assert_eq!(read("SET BACKGROUND TO /Home/ME/A.png").text, "set background to /Home/ME/A.png");
        assert_eq!(read("Please Open Https://example.com/AbC").text, "please open Https://example.com/AbC");
    }

    #[test]
    fn two_swapped_letters_are_put_back() {
        for (typed, text) in [
            ("set brihgtness to 40%", "set brightness to 40%"),
            ("trun off the touchapd", "trun off the touchpad"),
            ("move the bar to the rihgt.", "move the bar to the right."),
            ("\"brihgtness\" up", "\"brightness\" up"),
            ("BRIHGTNESS UP", "brightness up"),
        ] {
            assert_eq!(read(typed).text, text);
        }
    }

    #[test]
    fn a_word_that_may_be_a_name_is_left_alone() {
        for same in [
            // Known words, and names the training requests never had.
            "set brightness to 40%",
            "open sntop",
            "bind super+g to zathura",
            // Paths, addresses, chords and anything with a digit in it.
            "use ~/brihgtness",
            "open brihgtness.com",
            "bind super+brihgtness to lock",
            "use brihgtness2",
            // The name of a theme on this machine.
            "use oblivoin",
            // A capital inside the request marks a name.
            "open Brihgtness",
        ] {
            assert_eq!(read(same).text, same);
        }
    }

    #[test]
    fn one_wrong_letter_is_put_right() {
        for (typed, text) in [
            // One missing, one too many, one wrong.
            ("set brightnes to 40%", "set brightness to 40%"),
            ("blue lght filter off", "blue light filter off"),
            ("super alt g oens gmail", "super alt g opens gmail"),
            ("enaable the night light", "enable the night light"),
            ("change the baclground", "change the background"),
            // The first letter is seldom the slip.
            ("put xwatch on my dock", "put xwatch on my dock"),
            // A real word and a short form.
            ("the muse", "the muse"),
            ("remind me in 5 mins", "remind me in 5 mins"),
            // The place of a name: only a missing letter is put right.
            ("bind super+k to brrave", "bind super+k to brrave"),
            ("pin brrave", "pin brrave"),
        ] {
            assert_eq!(read(typed).text, text);
        }
        for word in include_str!("real.txt").lines() {
            assert!(!known_words().contains_key(word), "{word} is on both lists");
        }
    }

    #[test]
    fn a_program_on_this_machine_is_no_slip() {
        let on = |name: &'static str| Request::read("set brightnes to 40%", &lists(), &move |word| word == name).text;
        assert_eq!(on("brightnes"), "set brightnes to 40%");
        assert_eq!(on("other"), "set brightness to 40%");
    }

    #[test]
    fn a_greeting_is_no_part_of_the_request() {
        for (typed, text) in [
            ("hey makase, volume 30, brightness 50%, night light on", "volume 30, brightness 50%, night light on"),
            ("Hey Makase turn it up", "turn it up"),
            ("HEY MAKASE, MUTE", "mute"),
            ("makase, mute", "mute"),
            ("ok, mute", "mute"),
            // The mail service, and requests that are nothing else.
            ("hey on super+h", "hey on super+h"),
            ("hey makase", "hey makase"),
            ("hello", "hello"),
        ] {
            assert_eq!(read(typed).text, text);
        }
        let three = [cmd(&["restart", "wifi"]), cmd(&["system", "lock"]), cmd(&["toggle", "nightlight"])];
        assert!(read("hey makase, restart wifi, lock, night light").settle(three.to_vec(), &[]).is_ok());
    }

    #[test]
    fn no_known_word_is_ever_changed_and_every_repair_is_a_known_one() {
        let words = known_words();
        assert!(words.len() > 2000, "{}", words.len());
        for word in words.keys() {
            assert!(word.len() >= 5 && word.bytes().all(|b| b.is_ascii_lowercase()), "{word}");
            assert_eq!(repaired(word, false, &Lists::default()), None);
        }
        // A swap at any place in a common word gives that word back, another
        // word that is known, or stays as it is.
        for (word, _) in words.iter().filter(|(_, common)| **common) {
            for at in 0..word.len() - 1 {
                let mut slip = word.as_bytes().to_vec();
                slip.swap(at, at + 1);
                let slip = String::from_utf8(slip).unwrap();
                let read = repaired(&slip, false, &Lists::default());
                assert!(read.is_none_or(|read| read == *word), "{slip} became {read:?}, not {word}");
            }
        }
    }

    #[test]
    fn what_the_reply_copies_comes_out_as_it_was_typed() {
        let request = read("REMIND ME IN 20 MINUTES TO CALL SAM O'NEIL!");
        let got = request.settle(vec![cmd(&["reminder", "20", "call sam o'neil"])], &[]).unwrap();
        assert_eq!(got, [cmd(&["reminder", "20", "CALL SAM O'NEIL"])]);
        // The repair is for the model to read, and never for the user's words.
        let request = read("remind me in 5 minutes to chekc \"brihgtness\"");
        assert_eq!(request.text, "remind me in 5 minutes to check \"brightness\"");
        let got = request.settle(vec![cmd(&["reminder", "5", "check \"brightness"])], &[]).unwrap();
        assert_eq!(got, [cmd(&["reminder", "5", "chekc \"brihgtness"])]);
        // A picture is found by the name it has on disk.
        let request = read("Use Sunset Beach As Wallpaper");
        let got = request.settle(vec![cmd(&["theme", "bg", "set", "sunset beach"])], &[]).unwrap();
        assert_eq!(got, [cmd(&["theme", "bg", "set", "Sunset Beach"])]);
        // Nothing else of a command is touched.
        let request = read("TOKYO NIGHT AND BAR BOTTOM");
        let actions = vec![cmd(&["theme", "set", "Tokyo Night"]), cmd(&["bar", "position", "bottom"])];
        assert_eq!(request.settle(actions.clone(), &[]).unwrap(), actions);
    }

    #[test]
    fn both_readings_have_the_same_words() {
        for typed in ["REMIND ME", "a  b\tc", "Use Brihgtness, Please", "", " x "] {
            let request = read(typed);
            assert_eq!(request.typed.len(), request.text.split(' ').count(), "{typed}");
        }
    }

    #[test]
    fn lengths_of_time_are_read() {
        for (typed, wanted) in [
            ("in 20 minutes", 20.0),
            ("in 1 hr 20 min", 80.0),
            ("in an hour and 15 minutes", 75.0),
            ("in two and a half hours", 150.0),
            ("in 1.5h", 90.0),
            ("in 1.5 hours", 90.0),
            ("in 2h30m", 150.0),
            ("in 2h 30m.", 150.0),
            ("in 3 quarters of an hour", 45.0),
            ("in three quarters of an hour", 45.0),
            ("in half an hour", 30.0),
            ("in a half hour", 30.0),
            ("in a quarter of an hour", 15.0),
            ("in an hour and a half", 90.0),
            ("in an hour and a quarter", 75.0),
            ("in one and a half hours", 90.0),
            ("in a minute", 1.0),
            ("in a couple of minutes", 2.0),
            ("in a couple hours", 120.0),
            ("in 120 seconds", 2.0),
            ("in four hours", 240.0),
            ("in 1 hour 5 minutes", 65.0),
            ("in 1 hour, 5 minutes", 65.0),
            ("in 1 hour 30", 90.0),
            ("in 1 hour 30 to stretch", 90.0),
            ("in 0.5 hours", 30.0),
            ("in ninety minutes", 90.0),
            ("in forty-five minutes", 45.0),
            ("in forty five minutes", 45.0),
            ("a 15-minute timer", 15.0),
            ("in 24 hours", 1440.0),
            ("in a day", 1440.0),
            ("in half a day", 720.0),
            ("IN 20 MINS", 20.0),
            ("in 90 seconds", 1.5),
            ("in 0 minutes", 0.0),
            // A comma where English has a point.
            ("in 1,5 hours", 90.0),
            ("in 0,5 hours", 30.0),
            ("in 1,25h", 75.0),
            ("in 2,5 minutes", 2.5),
            ("in 1,000 minutes", 1000.0),
            ("in 2 hours,30 minutes", 150.0),
            ("in 20,", 20.0),
            // The minutes without their unit.
            ("in an hour and 15", 75.0),
            ("in an hour and thirty", 90.0),
            ("in 1 hour thirty", 90.0),
            ("in 1 hour forty-five", 105.0),
            ("in 1 hour forty five to stretch", 105.0),
            ("in an hour and 15 to stretch", 75.0),
            ("in 1 hour 30 that the train leaves", 90.0),
            ("in 5", 5.0),
            ("in thirty to eat", 30.0),
            // Numbers that count something else.
            ("in an hour and three friends come", 60.0),
            ("in an hour and a", 60.0),
        ] {
            assert_eq!(minutes(typed), [wanted], "{typed}");
        }
        assert_eq!(minutes("in 5 minutes and then in 2 hours"), [5.0, 120.0]);
    }

    #[test]
    fn what_is_no_length_of_time_is_left_alone() {
        for typed in [
            "at 5pm",
            "at 14:30",
            "in 1:30",
            "in 5 colors",
            "in 1.5",
            "in 1.000,5 hours",
            "in 1,000,000 hours",
            "in a",
            "in a few minutes",
            "every 20 minutes",
            "10 minutes before the call",
            "take a second look",
            "three times a day",
            "set gaps to 10",
            "use ~/20 minutes",
            "in 1 hour 30 45",
            "5 m/s",
            "",
        ] {
            let got = minutes(typed);
            assert!(got.is_empty(), "{typed}: {got:?}");
        }
    }

    #[test]
    fn the_time_of_a_reminder_comes_from_the_request() {
        for (typed, model, wanted) in [
            // The model's sums are not used.
            ("remind me in 6 hours to eat", ["60", "eat"], "360 eat"),
            ("remind me in an hour and a half to stretch", ["60", "stretch"], "90 stretch"),
            ("REMIND ME IN 2H30M TO EAT", ["23", "eat"], "150 EAT"),
            ("remind me to call sam in 45 minutes", ["4", "call sam"], "45 call sam"),
            // A time in the message does not say when.
            (
                "remind me in 20 minutes to check the 2 hour roast",
                ["20", "check the 2 hour roast"],
                "20 check the 2 hour roast",
            ),
            (
                "remind me to start the 2 hour roast in 20 minutes",
                ["120", "start the 2 hour roast"],
                "20 start the 2 hour roast",
            ),
            // The model put the time into the message.
            ("remind me to stretch in 3 hours", ["3", "stretch in 3 hours"], "180 stretch in 3 hours"),
            // Nothing here can be read without it.
            ("remind me in 5 to check the oven", ["5", "check the oven"], "5 check the oven"),
            // The first time has no unit and the second is in the message.
            (
                "remind me in 5 that the train leaves in 20 minutes",
                ["5", "the train leaves in 20 minutes"],
                "5 the train leaves in 20 minutes",
            ),
            ("remind me in 5 that the train leaves in 20 minutes", ["5", "the train leaves"], "5 the train leaves"),
            (
                "remind me in 30 to join the call in 1 hour",
                ["30", "join the call in 1 hour"],
                "30 join the call in 1 hour",
            ),
            ("remind me in 1,5 hours to call mom", ["15", "call mom"], "90 call mom"),
            ("remind me in a few minutes to stretch", ["5", "stretch"], "5 stretch"),
        ] {
            assert_eq!(reminders(typed, &[&model]), [wanted], "{typed}");
        }
        assert_eq!(reminders("set a 25 minute timer", &[&["25"]]), ["25"]);
    }

    #[test]
    fn a_time_a_reminder_cannot_have_is_refused() {
        for typed in [
            "remind me in 50 hours to call",
            "remind me in 3000 minutes to call",
            "remind me in 0 minutes to call",
            "remind me in 10 seconds to call",
            "remind me in 90 seconds to call",
            "remind me in 2 days to call",
            "remind me in a week to call",
        ] {
            assert_eq!(reminders(typed, &[&["30", "call"]]), ["refused"], "{typed}");
        }
        assert_eq!(reminders("remind me in 24 hours to call", &[&["24", "call"]]), ["1440 call"]);
        assert_eq!(reminders("remind me in 1803 minutes to call", &[&["1803", "call"]]), ["1803 call"]);
        assert_eq!(reminders("remind me in 60 seconds to call", &[&["60", "call"]]), ["1 call"]);
    }

    #[test]
    fn a_word_the_model_dropped_comes_back() {
        for (typed, model, wanted) in [
            ("remind me in 20 minutes to bring my gym shoes", "bring my gym", "bring my gym shoes"),
            ("remind me in 20 minutes school run", "run", "school run"),
            (
                "remind me in 20 minutes to water the plants in the hallway",
                "water the plants",
                "water the plants in the hallway",
            ),
            (
                "the glue needs to come off the clamps in 40 minutes, remind me",
                "off the clamps",
                "the glue needs to come off the clamps",
            ),
            ("my break is over in 15 minutes, tell me", "over", "my break is over"),
            ("remind me to call the dentist in 20 minutes please", "dentist", "call the dentist"),
            // These are whole.
            ("remind me to call mom in 20 minutes", "call mom", "call mom"),
            ("remind me in 20 minutes that i have to call mom", "call mom", "call mom"),
            ("remind me about the meeting in 20 minutes", "meeting", "meeting"),
            ("in 20 minutes I must take the cake out, remind me", "take the cake out", "take the cake out"),
            ("remind me to call mom at noon in 20 minutes", "call mom", "call mom"),
            ("remind me in 20 minutes to eat and dim the screen", "eat", "eat"),
            ("in 20 minutes tell me to eat", "eat", "eat"),
        ] {
            let got = reminders(typed, &[&["20", model]]);
            assert_eq!(got[0].split_once(' ').map(|(_, text)| text), Some(wanted), "{typed}");
        }
    }

    #[test]
    fn a_message_in_front_of_the_time_is_found() {
        for (typed, wanted) in [
            ("my shift ends in 20 minutes, tell me", "20 my shift ends"),
            ("the cake is done in 20 minutes, remind me please", "20 the cake is done"),
            ("in 20 minutes the nurse comes, remind me", "20 the nurse comes"),
            ("the washing machine is done in 20 minutes, give me a nudge", "20 the washing machine is done"),
            ("set a timer for 20 minutes", "20"),
            ("give me a poke in 20 minutes please", "20"),
            ("remind me in 20 minutes", "20"),
            ("can you please remind me in 20 minutes", "20"),
            ("set a reminder in 20 minutes please", "20"),
        ] {
            assert_eq!(reminders(typed, &[&["20"]]), [wanted], "{typed}");
        }
    }

    #[test]
    fn two_reminders_get_their_own_times() {
        let two = "remind me in 1 hour to eat and in 2 hours to sleep";
        assert_eq!(reminders(two, &[&["1", "eat"], &["2", "sleep"]]), ["60 eat", "120 sleep"]);
        // The second time has no unit, and is in minutes like the first.
        let short = "remind me in 5 minutes to stretch and in 30 to eat";
        assert_eq!(reminders(short, &[&["5", "stretch"], &["30", "eat"]]), ["5 stretch", "30 eat"]);
        assert_eq!(reminders(short, &[&["5", "stretch"], &["35", "eat"]]), ["5 stretch", "30 eat"]);
        // Here the 30 may not be a time, so the model has to have copied it.
        let shorter = "remind me in 5 minutes to stretch, 30 eat";
        assert_eq!(reminders(shorter, &[&["5", "stretch"], &["30", "eat"]]), ["5 stretch", "30 eat"]);
        assert_eq!(reminders(shorter, &[&["5", "stretch"], &["35", "eat"]]), ["ask"]);
        // One time for two things.
        let shared = "in 20 minutes remind me to eat and remind me to sleep";
        assert_eq!(reminders(shared, &[&["20", "eat"], &["20", "sleep"]]), ["20 eat", "20 sleep"]);
        // Two times for one thing. Which one was meant is not known here.
        let unsure = "remind me in 20 minutes or in 1 hour to eat";
        assert_eq!(reminders(unsure, &[&["60", "eat"]]), ["60 eat"]);
        assert_eq!(reminders(unsure, &[&["80", "eat"]]), ["ask"]);
    }

    #[test]
    fn other_actions_and_the_other_reminder_commands_pass() {
        let request = read("show my reminders for the next 2 hours");
        for action in [
            cmd(&["reminder", "show"]),
            cmd(&["reminder", "clear"]),
            cmd(&["bar", "position", "top"]),
            Action::Ask { question: WHEN.into() },
            Action::Bind {
                keys: "SUPER + R".into(),
                label: "Reminders".into(),
                target: BindTarget::Run(vec!["reminder".into(), "show".into()]),
            },
        ] {
            assert_eq!(request.settle(vec![action.clone()], &[]).unwrap(), [action]);
        }
    }

    #[test]
    fn a_number_that_is_not_on_offer_is_refused_with_what_is() {
        let scale = |to: &str| cmd(&["hyprland", "monitor", "scaling", to]);
        let band = |to: &str| cmd(&["network", "band", to]);
        let swipe = |to: &str| Action::Set {
            key: "gesture.workspace_swipe".into(),
            to: to.into(),
        };
        for (typed, action) in [
            ("scaling 7", scale("1.75")),
            ("scaling 0.5", scale("1.5")),
            ("scale 1.33", scale("1.6")),
            ("scale the display to 110%", scale("1.25")),
            ("wifi band 3ghz", band("2.4")),
            ("workspace swipe with 5 fingers", swipe("3")),
            ("five finger swipe between workspaces", swipe("4")),
        ] {
            let why = read(typed).settle(vec![action], &[]).unwrap_err();
            assert!(why.starts_with("that takes one of these: "), "{typed}: {why}");
        }
        for (typed, action) in [
            ("scaling 1.5", scale("1.5")),
            ("scale the display to 150%", scale("1.5")),
            ("scale 2x", scale("2")),
            ("scaling one and a half", scale("1.5")),
            ("double the scaling", scale("2")),
            ("double the scaling of my 4k monitor", scale("2")),
            ("scale it up by 10%", scale("up")),
            ("wifi only on 5ghz", band("5")),
            ("wifi on 2.4 ghz", band("2.4")),
            ("three finger swipe between workspaces", swipe("3")),
            ("4-finger swipe between workspaces", swipe("4")),
            ("no swipe with 3 fingers", swipe("off")),
        ] {
            assert_eq!(read(typed).settle(vec![action.clone()], &[]).unwrap(), [action], "{typed}");
        }
    }

    fn bound(label: &str, target: BindTarget) -> Action {
        Action::Bind {
            keys: "SUPER + K".into(),
            label: label.into(),
            target,
        }
    }

    fn launch(name: &str) -> Action {
        bound(&capital(name), BindTarget::Launch(name.into()))
    }

    #[test]
    fn a_key_is_never_bound_to_something_else_than_the_script_asked_for() {
        let refused = [Action::Handoff { reason: NO_BIND.into() }];
        for typed in [
            "bind super+k to run ~/bin/backup.sh",
            "BIND SUPER+K TO RUN ~/BIN/BACKUP.SH",
            "super+k runs /usr/local/bin/sync-notes",
            "make super+k execute ./start.sh",
            "bind super+k to \"~/.local/bin/vpn up\"",
            "bind super+k to cleanup.sh",
            "bind super+k to notes.py.",
        ] {
            assert_eq!(read(typed).settle(vec![launch("code")], &[]).unwrap(), refused, "{typed}");
        }
        // Two changes, and one of them is that.
        let two = vec![launch("runs"), cmd(&["theme", "bg", "set", "/usr/local/bin/sync-notes"])];
        assert_eq!(read("super+k runs /usr/local/bin/sync-notes").settle(two, &[]).unwrap(), refused);
        for (typed, action) in [
            ("bind super+k to code", launch("code")),
            ("bind super+/ to code", launch("code")),
            ("bind super / to code", launch("code")),
            ("bind super+k to bun.sh", bound("Bun", BindTarget::Webapp("https://bun.sh".into()))),
            ("bind super+k to node.js", launch("node.js")),
            (
                "bind super+k to https://example.com/run.sh",
                bound("Example", BindTarget::Webapp("https://example.com/run.sh".into())),
            ),
            ("set the wallpaper to ~/Pictures/sea and bind super+k to code", launch("code")),
        ] {
            assert_eq!(read(typed).settle(vec![action.clone()], &[]).unwrap(), [action], "{typed}");
        }
    }

    /// The model has no way to write `http://`, and bound Helix instead.
    #[test]
    fn a_typed_address_is_what_the_key_opens() {
        let helix = |typed: &str| bound(typed, BindTarget::Tui("hx".into()));
        for (typed, label, link) in [
            ("super+k opens http://example.org", "Example", "https://example.org"),
            ("open http://Example.org/Some/Path with super k", "Example", "https://example.org/Some/Path"),
            ("bind super+k to http://ubuntuforums.org.", "Ubuntuforums", "https://ubuntuforums.org"),
            ("super+k opens https://nas.local:8443/files", "Nas", "https://nas.local:8443/files"),
            ("super+k opens https://192.168.1.1", "192.168.1.1", "https://192.168.1.1"),
            ("super+k opens https://nas/files", "Nas", "https://nas/files"),
            ("when i press super+k open the page http://example.org", "Example", "https://example.org"),
            ("open http://example.org when i press super+k", "Example", "https://example.org"),
            ("i want super k to open http://example.org", "Example", "https://example.org"),
            ("bind super+k to my page http://example.org", "Example", "https://example.org"),
        ] {
            let wanted = bound(label, BindTarget::Webapp(link.into()));
            for written in [helix("Opens it"), helix("My page"), wanted.clone()] {
                assert_eq!(read(typed).settle(vec![written], &[]).unwrap(), std::slice::from_ref(&wanted), "{typed}");
            }
        }
        let router = |label: &str| bound(label, BindTarget::Webapp("https://192.168.1.1".into()));
        let settled = read("super+k opens https://192.168.1.1").settle(vec![router("1")], &[]);
        assert_eq!(settled.unwrap(), [router("192.168.1.1")]);
        for typed in [
            "super+k opens http://nas.local:8080",
            "bind super+k to http://192.168.1.1",
            "super+k opens http://localhost:3000/app",
            "super+k opens http://nas",
            "super+k opens nas.local:8080",
            "super+k opens localhost:3000",
            "super+m to spotify and super+k to http://nas.local:8080",
        ] {
            assert!(read(typed).settle(vec![helix(typed)], &[]).unwrap_err().contains("https://"), "{typed}");
        }
        let opens = bound("Opens", BindTarget::Launch("opens".into()));
        assert!(read("super+k opens localhost:3000").settle(vec![opens], &[]).is_err());
        // A program the request names keeps its key, whatever address is there.
        for (typed, name) in [
            ("super+k opens firefox with http://example.org", "firefox"),
            ("bind super+k to vlc http://example.org/stream", "vlc"),
            ("super+k opens obs, i got it from http://obsproject.com", "obs"),
            ("super+k opens mpv http://192.168.1.5:8000", "mpv"),
            ("super+k opens firefox at http://nas.local", "firefox"),
        ] {
            assert_eq!(read(typed).settle(vec![launch(name)], &[]).unwrap(), [launch(name)], "{typed}");
        }
        let chrome = bound("Google Chrome", BindTarget::Launch("google-chrome".into()));
        assert_eq!(read("super+k opens chrome at http://nas.local").settle(vec![chrome.clone()], &[]).unwrap(), [chrome]);
        // The address is not what the key opens.
        let files = bound("Nautilus", BindTarget::Launch("nautilus".into()));
        for typed in [
            "super+k opens the file manager, i found it on http://example.org",
            "super+k opens the file manager and tell me about http://example.org",
            "super+k opens the file manager, my server is nas.local:8080",
            "super+k opens the file manager with http://nas.local",
            "super+k opens files, never open https://example.org",
            "super+k opens files, i open https://example.org by hand",
            "super+k opens files i open https://example.org by hand",
            "super+k opens files i go to https://example.org by hand",
            "super+k opens files now, not open https://example.org",
            "super+k opens files now not open https://example.org",
            "super+k should open the file manager and not open http://example.org",
            "super+k opens the terminal, my cron job starts https://example.org",
            "super+k opens the file manager, it used to open http://example.org",
            "super+k opens the terminal, i run http://localhost:3000 in it",
            "super+k opens the terminal to run localhost:3000",
            "super+k should no longer open http://example.org",
            "super+k used to open https://example.org",
            "never let super+k open http://example.org",
            "super+k opens http://example.org but i want the file manager",
            "open https://example.org by hand super+k opens files",
            "super+k to files, super e opens http://example.org",
        ] {
            assert_eq!(read(typed).settle(vec![files.clone()], &[]).unwrap(), std::slice::from_ref(&files), "{typed}");
        }
        // With two keys, the one in front of the address gets it.
        let files = Action::Bind {
            keys: "SUPER + E".into(),
            label: "Files".into(),
            target: BindTarget::Omarchy("nautilus".into()),
        };
        let example = bound("Example", BindTarget::Webapp("https://example.org".into()));
        for typed in ["super+e to files and super+k to http://example.org", "super+k opens http://example.org, super+e to files"] {
            let settled = read(typed).settle(vec![files.clone(), helix("Helix")], &[]).unwrap();
            assert_eq!(settled, [files.clone(), example.clone()], "{typed}");
        }
        // The model is offered no more addresses than before, because it
        // makes "open https://192.168.1.1" the install of a theme.
        for typed in ["open https://192.168.1.1", "open https://localhost:3000", "https://nas/theme"] {
            assert!(read(typed).hints.urls.is_empty(), "{typed}");
        }
        for (typed, action) in [
            ("super+h opens helix", helix("Helix")),
            ("super+h opens helix with http://nas/notes", helix("Helix")),
            ("super+k opens obs at 10:30", launch("obs")),
            ("bind super+k to github.com", bound("GitHub", BindTarget::Webapp("https://github.com".into()))),
            ("install the theme from https://github.com/foo/bar and bind super+t to ghostty", launch("ghostty")),
            ("volume 40", cmd(&["audio", "output", "volume", "raise"])),
        ] {
            let actions = vec![action.clone(), cmd(&["system", "lock"])];
            assert_eq!(read(typed).settle(actions.clone(), &[]).unwrap(), actions, "{typed}");
        }
    }

    #[test]
    fn a_list_of_four_changes_is_refused_and_not_cut_to_three() {
        let three = || vec![cmd(&["toggle", "bar"]), cmd(&["toggle", "nightlight"]), cmd(&["restart", "wifi"])];
        for typed in [
            "mute, lock, hide the bar and turn on the night light",
            "mute; lock; hide the bar; restart wifi",
            "mute and lock and hide the bar and restart wifi and dim",
            "please mute, lock, hide the bar, then restart wifi, thanks",
        ] {
            assert_eq!(read(typed).settle(three(), &[]).unwrap(), [Action::Handoff { reason: TOO_MANY.into() }], "{typed}");
        }
        for typed in [
            "hide the bar, turn on the night light and restart wifi",
            "hey, hide the bar, turn on the night light, and restart wifi, please",
            // Long parts can belong together.
            "hide the bar, the screen is much too bright for me at night, so night light and restart wifi",
        ] {
            assert_eq!(read(typed).settle(three(), &[]).unwrap(), three(), "{typed}");
        }
        // Four parts and one change is the model's reading, and it stands.
        let one = vec![cmd(&["reminder", "10", "buy milk, eggs, bread and butter"])];
        let typed = "remind me in 10 minutes to buy milk, eggs, bread and butter";
        assert_eq!(read(typed).settle(one.clone(), &[]).unwrap(), one);
    }

    #[test]
    fn a_change_the_reply_had_no_room_for_is_asked_for_on_its_own() {
        let set = |key: &str, to: &str| Action::Set { key: key.into(), to: to.into() };
        let gaps = |to: &str| vec![set("general.gaps_in", to), set("general.gaps_out", to)];
        let with = |to: &str, last: Action| [gaps(to), vec![last]].concat();
        let (border, rounding) = (set("general.border_size", "3"), set("decoration.rounding", "8"));

        let request = read("Gaps 12, border 3 and rounding 8");
        let whole = with("12", rounding.clone());
        let parts = request.left_out(&whole).unwrap();
        assert_eq!(parts, ["Gaps 12", "border 3", "rounding 8"]);
        let replies = [gaps("12"), vec![border.clone()], vec![rounding.clone()]];
        let answered = |replies: &[Vec<Action>]| parts.iter().cloned().zip(replies.iter().cloned().map(Some)).collect::<Vec<_>>();
        assert_eq!(
            request.together(whole.clone(), answered(&replies)),
            [gaps("12"), vec![border.clone(), rounding.clone()]].concat()
        );

        // The part nobody understood is named.
        let mut some = answered(&replies);
        some[1].1 = Some(vec![Action::Ask { question: WHEN.into() }]);
        let said = |actions: Vec<Action>| match actions.as_slice() {
            [Action::Handoff { reason }] => reason.clone(),
            other => panic!("{other:?}"),
        };
        assert!(said(request.together(whole.clone(), some.clone())).contains("\"border 3\""));
        some[1].1 = None;
        assert!(said(request.together(whole.clone(), some)).contains("\"border 3\""));
        // More came out than went in.
        let more = [gaps("12"), vec![border.clone(), set("animations.enabled", "off")], vec![rounding.clone()]];
        assert_eq!(request.together(whole.clone(), answered(&more)), more.concat());
        let many = [gaps("12"), (0..MOST).map(|n| set("audio.volume", &format!("{n}%"))).collect(), vec![rounding.clone()]];
        assert!(said(request.together(whole.clone(), answered(&many))).contains("up to 8"));

        let parts = read("gaps, border and rounding to 8").left_out(&with("8", rounding.clone())).unwrap();
        assert_eq!(parts, ["gaps 8", "border 8", "rounding to 8"]);

        // Nor is a plan made when a part alone says something else.
        let other = [vec![cmd(&["hyprland", "window", "gaps", "toggle"])], vec![border.clone()], vec![rounding.clone()]];
        assert_eq!(said(request.together(whole.clone(), answered(&other))), ONE_BY_ONE);

        // One thing said in pieces.
        for typed in ["rounding 8, inner and outer gaps 12", "inner and outer gaps 12 and rounding 8", "gaps 12, inner and outer"] {
            assert!(read(typed).left_out(&whole).is_none(), "{typed}");
        }

        // There was room for all of it.
        assert!(read("gaps 12 and rounding 8").left_out(&whole).is_none());
        assert!(read("volume 40, border 3 and rounding 8")
            .left_out(&[set("audio.volume", "40%"), border, rounding])
            .is_none());
    }

    #[test]
    fn a_list_comes_apart_into_requests_of_their_own() {
        for (typed, parts) in [
            ("gaps 6 rounding 6 border 2", &["gaps 6", "rounding 6", "border 2"][..]),
            (
                "inner gaps 4 outer gaps 12 and dim inactive windows",
                &["inner gaps 4", "outer gaps 12", "dim inactive windows"],
            ),
            ("turn off blur, shadows and animations", &["turn off blur", "turn off shadows", "turn off animations"]),
            ("turn off the bar and lock the screen", &["turn off the bar", "lock the screen"]),
            ("no gaps and no border", &["no gaps", "no border"]),
            ("gaps, border and rounding to 8", &["gaps 8", "border 8", "rounding to 8"]),
            ("set the gaps, borders and corner radius to 8", &["set the gaps 8", "borders 8", "corner radius to 8"]),
            ("volume and brightness to 40%", &["volume 40%", "brightness to 40%"]),
            ("please set gaps, border and rounding to 8", &["please set gaps 8", "border 8", "rounding to 8"]),
            ("turn the gaps, border and rounding down to 2", &["turn the gaps 2", "border 2", "rounding down to 2"]),
            ("set margins, borders and rounding to 8", &["set margins 8", "borders 8", "rounding to 8"]),
            // The last part says "set" as well, and not as an order of its own.
            ("i want gaps, borders and rounding set to 8", &["i want gaps 8", "borders 8", "rounding set to 8"]),
            ("volume and brightness set to 40%", &["volume 40%", "brightness set to 40%"]),
            ("gaps, borders and turn rounding to 8", &["gaps 8", "borders 8", "turn rounding to 8"]),
            // A bar, a lock or a theme has things with a number too.
            ("set the bar opacity and window opacity to 80%", &["set the bar opacity 80%", "window opacity to 80%"]),
            ("set theme gaps and rounding to 8", &["set theme gaps 8", "rounding to 8"]),
            ("lock and screensaver to 10 minutes", &["lock 10 minutes", "screensaver to 10 minutes"]),
            ("hide delay and show delay to 200", &["hide delay 200", "show delay to 200"]),
            ("display brightness and volume to 40%", &["display brightness 40%", "volume to 40%"]),
            ("margins on all windows and rounding to 8", &["margins on all windows 8", "rounding to 8"]),
            ("set the border on the right and rounding to 5", &["set the border on the right 5", "rounding to 5"]),
            ("gaps at the bottom and border to 5", &["gaps at the bottom 5", "border to 5"]),
            ("bar at the bottom and gaps to 5", &["bar at the bottom", "gaps to 5"]),
            // The model makes "never mute" on its own something else.
            ("never mute and volume to 30", &["never mute 30", "volume to 30"]),
            // "It" is what the first part names.
            ("reduce the brightness, put it to 20%", &["reduce the brightness 20%", "put it to 20%"]),
            ("floating layout, blur on and gaps to 12", &["floating layout", "blur on", "gaps to 12"]),
            ("bring volume and brightness to 50%", &["bring volume 50%", "brightness to 50%"]),
            ("no i want volume and brightness to 40%", &["no i want volume 40%", "brightness to 40%"]),
            ("restart wifi, gaps, border and rounding to 8", &["restart wifi", "gaps 8", "border 8", "rounding to 8"]),
            ("mute the volume and set brightness to 40%", &["mute the volume", "set brightness to 40%"]),
            ("raise the volume and set brightness to 40%", &["raise the volume", "set brightness to 40%"]),
            ("no gaps and border to 2", &["no gaps", "border to 2"]),
            ("make the border red and gaps to 10", &["make the border red", "gaps to 10"]),
            // A part that says what to do needs no value of another.
            ("restart audio, lock the screen and volume to 30", &["restart audio", "lock the screen", "volume to 30"]),
            (
                "turn the screen off, lock my laptop and set volume to 30",
                &["turn the screen off", "lock my laptop", "set volume to 30"],
            ),
            ("turn the screen off, lock and set volume to 30", &["turn the screen off", "lock", "set volume to 30"]),
            ("make the bar opaque, blur off and volume to 25%", &["make the bar opaque", "blur off", "volume to 25%"]),
            // Here the time is for the screen and the lock as well.
            ("screen off and lock to 10 minutes", &["screen off 10 minutes", "lock to 10 minutes"]),
            ("lock screen and screensaver to 10 minutes", &["lock screen 10 minutes", "screensaver to 10 minutes"]),
            ("lower the gaps, border and set rounding to 4", &["lower the gaps 4", "border 4", "set rounding to 4"]),
            (
                "use the glassy bar, floating layout, mute and set gaps to 12",
                &["use the glassy bar", "floating layout", "mute", "set gaps to 12"],
            ),
            // Edge is a browser too.
            ("make edge the default browser and gaps to 10", &["make edge the default browser", "gaps to 10"]),
            ("make the edge browser the default and gaps 10", &["make the edge browser the default", "gaps 10"]),
            ("gaps between windows and at the edge 12", &[]),
            ("inner and edge gaps 12", &[]),
            ("gaps inside and edges 12", &[]),
            ("inside and outside gaps 12", &[]),
            ("inner and outer gaps 12", &[]),
            ("swap ctrl and alt", &[]),
            ("bar at the bottom", &[]),
            ("set the volume to 40", &[]),
        ] {
            assert_eq!(read(typed).clauses(), parts, "{typed}");
        }
    }

    #[test]
    fn a_list_that_one_reply_cannot_hold_is_noticed() {
        for (typed, outgrows) in [
            ("gaps 12, border 3 and rounding 8", true),
            ("opacity 80, border 3 and rounding 8", true),
            ("border 3, rounding 8, volume 40 and mute the mic", true),
            ("turn off blur and shadows", true),
            // These fit.
            ("gaps 12", false),
            ("gaps 12 and border 3", false),
            ("border 3, rounding 8 and volume 40", false),
            ("toggle bar, gaps off and rounding 8", false),
            // The message may be a list.
            ("Remind me to buy milk, eggs, bread and salt", false),
            // These may be reminders as well.
            ("nudge me in 5 min to stretch, gaps 4 and border 2", false),
            ("Gaps 4, opacity 80 and lunch in 45 M", false),
            ("window opacity 90, set a half hour timer and touchpad", false),
            ("turn off the dock, the touchpad and in 5 minutes stretch", false),
        ] {
            let request = read(typed);
            assert_eq!(request.outgrows_a_reply(&request.clauses()), outgrows, "{typed}");
        }
    }

    #[test]
    fn a_number_nobody_used_is_noticed() {
        let set = |key: &str, to: &str| Action::Set { key: key.into(), to: to.into() };
        assert!(read("inner gaps 4 outer gaps 12").lost_a_number(&[set("general.gaps_in", "4")]));
        assert!(!read("inner gaps 4 outer gaps 12").lost_a_number(&[set("general.gaps_in", "4"), set("general.gaps_out", "12")]));
        assert!(!read("opacity 80 and volume 40").lost_a_number(&[set("decoration.active_opacity", "0.8"), set("audio.volume", "40%")]));
        // These are words, and Rust reads them as numbers.
        for word in ["infinity", "inf", "nan", "NaN"] {
            let both = [cmd(&["theme", "bg", "set", word]), set("audio.volume", "40%")];
            assert!(!read(&format!("wallpaper {word} and volume 40")).lost_a_number(&both), "{word}");
            assert!(read(&format!("wallpaper {word}, gaps 4 and volume 40")).lost_a_number(&both), "{word}");
        }
        assert!(!read("super+1 opens firefox").lost_a_number(&[Action::Unbind { keys: "SUPER + 1".into() }]));
    }

    #[test]
    fn a_site_the_request_does_not_name_is_not_opened() {
        let notion = || bound("Notion", BindTarget::Webapp("https://notion.so".into()));
        assert_eq!(read("bind super+k to newsflash").settle(vec![notion()], &[]).unwrap(), [launch("newsflash")]);
        for typed in [
            "bind super+k to notion",
            "bind super+k to noton",
            "bind super+k to my notion notes",
            // A word the training requests use may stand for a site.
            "bind super+k to notes",
            "bind super+k to the foobaz web app",
            "bind super+k to 12",
        ] {
            assert_eq!(read(typed).settle(vec![notion()], &[]).unwrap(), [notion()], "{typed}");
        }
    }

    #[test]
    fn a_terminal_program_gets_a_terminal() {
        for (name, command) in [("zellij", "zellij"), ("superfile", "spf"), ("television", "tv")] {
            let got = read(&format!("bind super+k to {name}")).settle(vec![launch(name)], &[]).unwrap();
            assert_eq!(got, [bound(&capital(name), BindTarget::Tui(command.into()))]);
        }
        assert_eq!(read("bind super+k to foliate").settle(vec![launch("foliate")], &[]).unwrap(), [launch("foliate")]);
    }

    #[test]
    fn a_distance_is_the_least_number_of_changes() {
        for (a, b, n) in [("", "", 0), ("abc", "", 3), ("basemcamp", "basecamp", 1), ("notion", "noiton", 2), ("kitten", "sitting", 3)] {
            assert_eq!((distance(a, b), distance(b, a)), (n, n), "{a} {b}");
        }
    }

    #[test]
    fn a_number_the_model_cut_short_is_whole_again() {
        let volume = |to: &str| Action::Set {
            key: "audio.volume".into(),
            to: to.into(),
        };
        let brightness = |to: &str| cmd(&["brightness", "display", to]);
        for (typed, model, wanted) in [
            ("set volume to 1000", volume("100%"), volume("1000%")),
            ("turn the volume up by 1000%", volume("up 100%"), volume("up 1000%")),
            ("volume 2500", volume("25%"), volume("2500%")),
            ("brightness 1,000", brightness("100%"), brightness("1000%")),
            // Copied right, or not from that number.
            ("volume 100", volume("100%"), volume("100%")),
            ("volume 100 and gaps 1000", volume("100%"), volume("100%")),
            ("volume 40 in the year 4000", volume("40%"), volume("40%")),
            ("volume full, 2000 songs", volume("100%"), volume("100%")),
        ] {
            assert_eq!(read(typed).settle(vec![model], &[]).unwrap(), [wanted], "{typed}");
        }
    }

    #[test]
    fn a_number_for_another_part_of_the_request_is_no_reason_to_refuse() {
        let scale = |to: &str| cmd(&["hyprland", "monitor", "scaling", to]);
        let set = |key: &str, to: &str| Action::Set { key: key.into(), to: to.into() };
        for (typed, actions) in [
            ("double the scaling and set the volume to 40", vec![scale("2"), set("audio.volume", "40%")]),
            (
                "turn on workspace swipe and set gaps to 10",
                vec![set("gesture.workspace_swipe", "3"), set("general.gaps_in", "10")],
            ),
            // 120 is not in the request, so nothing is known about the 2.
            ("double the scaling and remind me in 2 hours to eat", vec![scale("2"), cmd(&["reminder", "120", "eat"])]),
            ("scale to 1,5", vec![scale("1.5")]),
        ] {
            assert_eq!(read(typed).settle(actions.clone(), &[]).unwrap(), actions, "{typed}");
        }
        // The 7 is nobody else's.
        let both = vec![scale("1.75"), set("audio.volume", "40%")];
        assert!(read("scaling 7 and volume 40").settle(both, &[]).is_err());
    }

    #[test]
    fn minutes_are_shown_as_people_say_them() {
        for (minutes, spoken) in [
            (1, "1 minute"),
            (45, "45 minutes"),
            (60, "1 hour"),
            (61, "1 hour 1 minute"),
            (90, "1 hour 30 minutes"),
            (360, "6 hours"),
            (1440, "24 hours"),
        ] {
            assert_eq!(spoken_minutes(minutes), spoken);
        }
    }

    /// Every reminder in the test files has the time this reads out of its
    /// request, and no answer there is changed or refused.
    #[test]
    fn agrees_with_the_test_files() {
        #[derive(serde::Deserialize)]
        struct Row {
            request: String,
            answer: String,
            #[serde(default)]
            themes: Vec<String>,
            #[serde(default)]
            fonts: Vec<String>,
        }
        let (mut rows, mut timed) = (0, 0);
        for file in std::fs::read_dir("train").unwrap().map(|entry| entry.unwrap().path()) {
            if file.extension().is_none_or(|ending| ending != "jsonl") {
                continue;
            }
            for line in std::fs::read_to_string(&file).unwrap().lines().filter(|line| !line.trim().is_empty()) {
                let row: Row = serde_json::from_str(line).unwrap();
                let lists = Lists {
                    themes: row.themes,
                    fonts: row.fonts,
                };
                let request = Request::read(&prompt::request(&row.request), &lists, &|_| false);
                let actions = crate::wire::parse(&row.answer).unwrap();
                // `Hints::tidy` has tests of its own.
                if actions.iter().any(|action| matches!(action, Action::Bind { .. })) {
                    continue;
                }
                rows += 1;
                timed += usize::from(row.answer.starts_with("[\"reminder\",\"") && !times(&request.text).0.is_empty());
                let settled = request.settle(actions.clone(), &[]).unwrap_or_else(|why| panic!("{}: {why}", row.request));
                assert_eq!(crate::wire::render(&settled), row.answer, "{}", row.request);
            }
        }
        assert!(rows > 1000 && timed > 40, "{rows} rows, {timed} with a time");
    }
}

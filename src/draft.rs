//! Guesses at the reply, made from the request's own words.
//!
//! The model writes a reply one token at a time and runs once for each. A
//! guess lets one run check several: the model reads the guessed text along
//! with its own last token, and the shim keeps the part that is what the
//! model would have written and drops the rest. So a guess never decides
//! anything. A good one saves time, and a bad one costs a little.
//!
//! The guesses are the commands, settings and menu entries whose own words
//! are closest to the request's, and the bindings its keys and names make.

use crate::bind::{self, WEBAPP_ALIASES};
use crate::grammar::Lists;
use crate::hints::{Hints, TUIS};
use crate::policy::{Arg, List, LAUNCHERS, MENUS, PANELS, RULES};
use crate::request;
use crate::routes::ROUTES;
use crate::settings::{Kind, COLORS, LAYOUTS, SETTINGS};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// How many guesses the shim gets. It takes the first that starts with what
/// the model has written so far, so the later ones matter too.
const GUESSES: usize = 48;

/// Words that mean one of the values a switch has.
const ON: &[&str] = &["on", "enable", "enabled", "show", "use", "start", "activate", "always", "want"];
const OFF: &[&str] = &["off", "disable", "disabled", "stop", "hide", "no", "never", "without", "dont", "don't", "remove", "kill"];
const UP: &[&str] = &[
    "up", "more", "increase", "raise", "higher", "faster", "bigger", "larger", "longer", "wider", "thicker", "stronger", "louder", "brighter",
];
const DOWN: &[&str] = &[
    "down", "less", "decrease", "reduce", "lower", "slower", "smaller", "shorter", "thinner", "weaker", "quieter", "dimmer",
];

/// Words people use for what a table calls something else.
const SAME: &[(&str, &str)] = &[
    ("wallpaper", "background"),
    ("mouse", "pointer"),
    ("cursor", "pointer"),
    ("panel", "bar"),
    ("trackpad", "touchpad"),
    ("bright", "brightness"),
    ("sound", "volume"),
    ("dimmed", "dim"),
    ("uninstall", "remove"),
    ("delete", "remove"),
    ("restart", "reboot"),
    ("keybinds", "keybindings"),
    ("shortcuts", "keybindings"),
];

/// Stems of what a command does, where the plain thing is to set a value.
const ACTS: &[&str] = &["remove", "install", "reset", "restart", "intro", "clear", "unpin", "close"];

/// What a guess starts with, and the words that speak for it.
struct Item {
    head: String,
    words: Vec<String>,
    values: Values,
}

enum Values {
    Fixed,
    Args(&'static [Arg], usize),
    Of(&'static Kind),
}

struct Table {
    items: Vec<Item>,
    /// How much a word says about which item is meant. A rare one says more.
    weights: HashMap<String, f64>,
}

/// A word without its ending, so that `scrolling` meets `scroll`.
fn stem(word: &str) -> &str {
    for ending in ["ing", "ed", "s"] {
        if let Some(short) = word.strip_suffix(ending).filter(|short| short.len() >= 3) {
            return short;
        }
    }
    word
}

fn split(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| stem(&word.to_lowercase()).to_string())
}

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut items = Vec::new();
        let mut add = |head: String, texts: [&str; 2], values: Values| {
            let mut words: Vec<String> = texts.iter().flat_map(|text| split(text)).collect();
            words.sort();
            words.dedup();
            items.push(Item { head, words, values });
        };
        for rule in RULES.iter().filter(|rule| !matches!(rule.args, [Arg::Route])) {
            let prefix = rule.prefix.join(" ");
            add(format!("C {prefix}"), [&prefix, rule.summary], Values::Args(rule.args, rule.min_args));
        }
        for setting in SETTINGS {
            add(format!("S {}", setting.key), [setting.key, setting.name], Values::Of(&setting.kind));
        }
        for (route, label, _) in ROUTES {
            add(format!("M {route}"), [route, label], Values::Fixed);
        }
        let mut seen: HashMap<String, f64> = HashMap::new();
        for word in items.iter().flat_map(|item| &item.words) {
            *seen.entry(word.clone()).or_default() += 1.0;
        }
        let all = items.len() as f64;
        let weights = seen.into_iter().map(|(word, count)| (word, (all / count).ln())).collect();
        Table { items, weights }
    })
}

/// The request as the guesses see it.
struct Said {
    /// Its words in lower case, in order.
    words: Vec<String>,
    /// Their stems, and those of the words that mean the same.
    stems: HashSet<String>,
    /// The first number in it, and whether a percent sign or word follows.
    number: Option<(String, bool)>,
}

impl Said {
    fn new(hints: &Hints) -> Said {
        let words = hints.words.clone();
        let mut stems: HashSet<String> = words.iter().flat_map(|word| split(word)).collect();
        for (said, meant) in SAME {
            if stems.contains(stem(said)) {
                stems.insert(stem(meant).to_string());
            }
        }
        let number = words.iter().enumerate().find_map(|(i, word)| {
            let word = word.trim_start_matches('-');
            let digits: String = word.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            let digits = digits.trim_end_matches('.');
            let percent = word.ends_with('%') || words.get(i + 1).is_some_and(|next| next.starts_with("percent") || next == "%");
            digits.starts_with(|c: char| c.is_ascii_digit()).then(|| (digits.to_string(), percent))
        });
        Said { words, stems, number }
    }

    fn any(&self, words: &[&str]) -> bool {
        self.words.iter().any(|word| words.contains(&word.as_str()))
    }

    /// How well a name fits: all of its words said is best.
    fn fit(&self, name: &str) -> f64 {
        let (mut said, mut all) = (0.0, 0.0);
        for word in split(name) {
            all += 1.0;
            said += f64::from(u8::from(self.stems.contains(&word)));
        }
        if all == 0.0 {
            0.0
        } else {
            4.0 * said / all + 0.5 * said
        }
    }

    /// How well one value of a list fits.
    fn choice(&self, value: &str) -> f64 {
        let meant = match value {
            "on" | "enable" => self.any(ON) && !self.any(OFF),
            "off" | "disable" => self.any(OFF),
            "up" | "raise" | "+10%" => self.any(UP),
            "down" | "lower" | "10%-" => self.any(DOWN),
            _ => false,
        };
        if meant {
            4.0
        } else {
            self.fit(value)
        }
    }

    /// The best of a list of values, with how well it fits.
    fn best<'a>(&self, values: impl Iterator<Item = &'a str>) -> Option<(String, f64)> {
        let mut best: Option<(&str, f64)> = None;
        for value in values {
            let fit = self.choice(value);
            if best.is_none_or(|(_, most)| fit > most) {
                best = Some((value, fit));
            }
        }
        best.map(|(value, fit)| (value.to_string(), fit))
    }

    /// A number as the request gives it, with a sign for more or less.
    fn amount(&self, percent_only: bool) -> (String, f64) {
        let way = if self.any(UP) {
            "up"
        } else if self.any(DOWN) {
            "down"
        } else {
            ""
        };
        let Some((number, percent)) = &self.number else {
            return if way.is_empty() { (String::new(), -1.0) } else { (way.to_string(), 2.0) };
        };
        let sign = if *percent || percent_only { "%" } else { "" };
        // `down to 40%` names the value itself, and `-20%` a change.
        let minus = self.words.iter().any(|word| word.starts_with('-') && word[1..].starts_with(number.as_str()));
        let way = if way.is_empty() && minus { "down" } else { way };
        if way.is_empty() || self.any(&["to", "at"]) {
            (format!("{number}{sign}"), 2.0)
        } else {
            (format!("{way} {number}{sign}"), 2.0)
        }
    }

    fn setting(&self, kind: &Kind) -> (String, f64) {
        let best = |found: Option<(String, f64)>| found.unwrap_or_default();
        match kind {
            Kind::Int { .. } | Kind::Float { .. } => self.amount(false),
            Kind::Percent => self.amount(true),
            Kind::Bool => {
                let found = best(self.best(["on", "off", "toggle"].into_iter()));
                // Asked for by name alone, a switch goes on.
                if found.1 > 0.0 {
                    found
                } else {
                    ("on".into(), 0.0)
                }
            }
            Kind::Choice(choices) => best(self.best(choices.iter().map(|(word, _)| *word))),
            Kind::Color => {
                if let Some(hex) = self.words.iter().find(|word| word.starts_with('#')) {
                    return (hex.clone(), 3.0);
                }
                best(self.best(COLORS.iter().map(|(name, _)| *name)))
            }
            Kind::Layouts => {
                let (name, fit) = best(self.best(LAYOUTS.iter().map(|(name, _, _)| *name)));
                let sign = match () {
                    _ if self.any(&["add", "too", "extra", "second", "also", "additional"]) => "+",
                    _ if self.any(&["remove", "drop", "delete"]) => "-",
                    _ => "",
                };
                (format!("{sign}{name}"), fit)
            }
            Kind::Seconds { .. } => {
                let unit = self.words.iter().find_map(|word| {
                    let letters = word.trim_start_matches(|c: char| c.is_ascii_digit());
                    ["s", "m", "h"]
                        .into_iter()
                        .find(|unit| letters.starts_with(unit) && (letters.len() == 1 || ["sec", "min", "hou", "hr"].iter().any(|full| letters.starts_with(full))))
                });
                match (&self.number, unit) {
                    (Some((number, _)), Some(unit)) => (format!("{number}{unit}"), 3.0),
                    (Some((number, _)), None) => (format!("{number}m"), 1.0),
                    _ => (String::new(), -1.0),
                }
            }
        }
    }

    fn arg(&self, spec: &Arg, lists: &Lists, names: &[String], hints: &Hints) -> Option<(String, f64)> {
        match spec {
            Arg::OneOf(choices) => self.best(choices.iter().copied()),
            Arg::Int { .. } => self.number.as_ref().map(|(number, _)| (number.clone(), 2.0)),
            Arg::IntOr { word, .. } => Some(self.number.as_ref().map_or((word.to_string(), 0.0), |(number, _)| (number.clone(), 2.0))),
            Arg::PercentOr(words) => match &self.number {
                Some((number, _)) => Some((format!("{number}%"), 2.0)),
                None => self.best(words.iter().copied()),
            },
            // What to be reminded of comes last, or after `to`.
            Arg::Free { .. } => {
                let at = hints.words.iter().rposition(|word| ["to", "about", "that"].contains(&word.as_str()))?;
                let rest = hints.typed.get(at + 1..).filter(|rest| !rest.is_empty())?.join(" ");
                Some((rest.trim_end_matches(['.', '!', '?']).to_string(), 1.0))
            }
            Arg::Listed(list) => {
                let from = match list {
                    List::Themes => &lists.themes,
                    List::Fonts => &lists.fonts,
                };
                self.best(from.iter().map(String::as_str))
            }
            Arg::Id => names.first().map(|name| (name.clone(), 1.0)),
            Arg::Media => {
                let file = hints
                    .typed
                    .iter()
                    .map(|word| word.trim_end_matches(['.', ',', '!', '?']))
                    .find(|word| word.contains(['/', '.']));
                match file {
                    Some(file) => Some((file.to_string(), 6.0)),
                    None => hints.typed.last().map(|name| (name.clone(), 0.0)),
                }
            }
            // A file name can look like an address: `forest.jpg`.
            Arg::Url => hints
                .urls
                .first()
                .map(|url| (url.clone(), if hints.words.iter().any(|word| word.contains("://")) { 7.0 } else { 0.0 })),
            Arg::Route => None,
        }
    }
}

const MODS: &[(&str, &str)] = &[
    ("super", "SUPER"),
    ("win", "SUPER"),
    ("windows", "SUPER"),
    ("mod", "SUPER"),
    ("meta", "SUPER"),
    ("cmd", "SUPER"),
    ("shift", "SHIFT"),
    ("ctrl", "CTRL"),
    ("control", "CTRL"),
    ("alt", "ALT"),
];

fn modifier(word: &str) -> Option<&'static str> {
    MODS.iter().find(|(said, _)| *said == word).map(|(_, name)| *name)
}

/// The keys the request names, as the compact form writes them, and its
/// other words.
fn chord(words: &[String]) -> Option<(String, Vec<String>)> {
    let mut pieces: Vec<&str> = Vec::new();
    for word in words {
        // `super-shift-p` is keys, and `rose-pine` is not.
        let keys = word.split('-').next().is_some_and(|first| modifier(first).is_some());
        pieces.extend(word.split(|c| c == '+' || keys && c == '-').filter(|piece| !piece.is_empty()));
    }
    let start = pieces.iter().position(|piece| modifier(piece).is_some())?;
    let mut mods: Vec<&str> = Vec::new();
    let mut end = start;
    // `windows key and shift and m` is three keys.
    while let Some(piece) = pieces.get(end) {
        match modifier(piece) {
            Some(name) if !mods.contains(&name) => mods.push(name),
            None if ["key", "and", "plus"].contains(piece) => {}
            _ => break,
        }
        end += 1;
    }
    let (key, used) = key(&pieces[end..])?;
    // In `make windows see-through` no word after `windows` is a key.
    let keys = bind::normalize_keys(&format!("{}+{key}", mods.join("+"))).ok()?;
    bind::normalize_sent(&keys).ok()?;
    let rest = pieces[..start].iter().chain(&pieces[end + used..]).map(|piece| piece.to_string()).collect();
    Some((keys.replace(" + ", "+"), rest))
}

/// The key these words start with, and how many of them name it.
fn key(words: &[&str]) -> Option<(String, usize)> {
    let first = words.first()?;
    if let Some(next) = words.get(1).filter(|_| ["page", "caps", "print", "back"].contains(first)) {
        let joined = format!("{first}{next}").to_uppercase();
        if bind::NAMED_KEYS.contains(&joined.as_str()) || joined == "PRINTSCREEN" {
            return Some((joined, 2));
        }
    }
    let arrow = words.get(1) == Some(&"arrow");
    let name = if *first == "equals" { "equal" } else { first };
    Some((name.to_string(), if arrow { 2 } else { 1 }))
}

/// The key the rest of a request says to press instead: `to ctrl+tab`,
/// `acts as page up`.
fn sent(rest: &[String]) -> Option<String> {
    if let Some((keys, _)) = chord(rest) {
        return Some(keys);
    }
    let words: Vec<&str> = rest.iter().map(String::as_str).collect();
    (0..words.len()).find_map(|at| {
        let (name, _) = key(&words[at..])?;
        let keys = bind::normalize_sent(&name).ok()?;
        (keys.len() > 1).then_some(keys)
    })
}

/// Words that ask for something and name nothing.
const PLAIN: &str = "\
    a an the to for of in on at my me i it is be and or with as app application program please pls can could you want would \
    like set make open opens launch launches start starts run runs bind binding keybind keybinding key shortcut hotkey \
    assign map add use press pressing when hit should so that this terminal tui web webapp website site window do does pin \
    unpin dock from login startup boot autostart automatically remove take off put go bring up create i'd let have get via \
    using thanks need bound into hey also then combo new music command control action hitting mapped remap quick access plz \
    one where which if goes by default icon list favourites favorites";

/// The words of the request that may name a program, the likeliest first.
fn names(words: &[String], hints: &Hints) -> Vec<String> {
    let table = table();
    let mut found: Vec<&String> = words
        .iter()
        .filter(|word| hints.ids.contains(word) && !PLAIN.split(' ').any(|plain| plain == word.as_str()))
        .collect();
    // A word no command or setting uses is a name before one that does.
    found.sort_by_key(|word| (request::is_known(word), table.weights.contains_key(stem(word))));
    // What stands right after `open` is most likely the name.
    if let Some(at) = words
        .iter()
        .position(|word| ["open", "opens", "launch", "launches", "start", "starts", "run", "runs"].contains(&word.as_str()))
    {
        if let Some(next) = words[at + 1..].iter().find(|word| !["the", "a", "an", "my", "up"].contains(&word.as_str())) {
            found.sort_by_key(|word| *word != next);
        }
    }
    found.into_iter().cloned().collect()
}

/// The changes a request lists, each in its own words.
fn clauses(request: &str) -> Vec<String> {
    const BETWEEN: &[&str] = &["and", "then", "plus", "also", "&"];
    let mut all = vec![String::new()];
    let mut before = "";
    for word in request.split_whitespace() {
        // The `and` of `super and k` joins two keys.
        let keys = modifier(&before.to_lowercase()).is_some() || before == "key";
        if BETWEEN.contains(&word) && !keys {
            all.push(String::new());
        } else {
            let clause = all.last_mut().expect("never empty");
            if !clause.is_empty() {
                clause.push(' ');
            }
            clause.push_str(word.trim_end_matches([',', ';', '.']));
            if word.len() > 1 && word.ends_with([',', ';', '.']) {
                all.push(String::new());
            }
        }
        before = word;
    }
    all.retain(|clause| !clause.is_empty());
    all
}

/// Replies in the compact form that would fit `request`, one to a line and
/// the likeliest first. `request` is what the model reads. A request for
/// several changes gets a group of guesses for each, with an empty line
/// between two groups.
pub fn likely(request: &str, lists: &Lists) -> String {
    let clauses = clauses(request);
    let most = GUESSES / clauses.len().clamp(1, 3);
    let groups: Vec<String> = clauses.iter().take(4).map(|clause| one(clause, lists, most)).collect();
    groups.join("\n\n")
}

fn one(request: &str, lists: &Lists, most: usize) -> String {
    let hints = Hints::from_request(request);
    let said = Said::new(&hints);
    let table = table();
    let keys = chord(&said.words);
    let names = names(keys.as_ref().map_or(&said.words, |(_, rest)| rest), &hints);

    let mut guesses: Vec<(f64, String)> = Vec::new();
    for item in &table.items {
        let mut score = 0.0;
        for word in &item.words {
            let weight = table.weights.get(word).copied().unwrap_or(0.0);
            score += match said.stems.contains(word) {
                true => weight,
                // What a request does not say it wants done is not it.
                false if ACTS.contains(&word.as_str()) => -3.0,
                false => -0.2 * weight,
            };
        }
        let mut line = item.head.clone();
        match &item.values {
            Values::Fixed => {}
            Values::Of(kind) => {
                let (value, fit) = said.setting(kind);
                score += fit;
                line.push(' ');
                line.push_str(&value);
            }
            Values::Args(specs, least) => {
                for (i, spec) in specs.iter().enumerate() {
                    let found = said.arg(spec, lists, &names, &hints);
                    if i >= *least && found.as_ref().is_none_or(|(value, fit)| *fit <= 0.0 || value == "toggle") {
                        break;
                    }
                    let Some((value, fit)) = found else {
                        score -= 10.0;
                        break;
                    };
                    score += fit;
                    line.push(' ');
                    line.push_str(&value);
                }
            }
        }
        guesses.push((score, line));
    }
    if said.any(&["login", "startup", "autostart", "boot", "automatically", "start"]) {
        guesses.extend(names.iter().take(2).map(|name| (6.0, format!("A {name}"))));
    }
    if let Some((keys, rest)) = &keys {
        bindings(keys, rest, &names, &said, &hints, &mut guesses);
    }
    guesses.sort_by(|a, b| b.0.total_cmp(&a.0));
    guesses.truncate(most);
    let lines: Vec<String> = guesses.into_iter().map(|(_, line)| line.trim_end().replace('\n', " ")).collect();
    lines.join("\n")
}

/// What the keys of the request could be bound to.
fn bindings(keys: &str, rest: &[String], names: &[String], said: &Said, hints: &Hints, guesses: &mut Vec<(f64, String)>) {
    // A request with keys in it is about a binding, whatever else it says.
    const FIRST: f64 = 20.0;
    let commands: Vec<(f64, String)> = guesses.iter().filter(|(_, line)| line.starts_with("C ") || line.starts_with("M ")).cloned().collect();
    guesses.extend(commands.into_iter().map(|(score, line)| (score + 14.0, format!("Br {keys}|{line}"))));
    if said.any(&[
        "unbind", "remove", "delete", "clear", "free", "disable", "unassign", "unset", "none", "nothing", "kill", "drop",
    ]) {
        guesses.push((FIRST + 8.0, format!("U {keys}")));
    }
    for (kind, list) in [('o', LAUNCHERS), ('m', MENUS)] {
        guesses.extend(
            list.iter()
                .map(|name| (name, said.fit(name)))
                .filter(|(_, fit)| *fit > 0.0)
                .map(|(name, fit)| (FIRST + fit, format!("B{kind} {keys}|{name}"))),
        );
    }
    for panel in PANELS {
        let name = panel.strip_prefix("omarchy.").unwrap_or(panel);
        guesses.push((FIRST + said.fit(name) - 1.0, format!("Bp {keys}|{name}")));
    }
    guesses.extend(bind::action_names().iter().map(|name| (FIRST + said.fit(name) - 1.0, format!("Bd {keys}|{name}"))));
    guesses.extend(hints.urls.iter().take(1).map(|url| (FIRST + 9.0, format!("Bw {keys}|{url}"))));
    if let Some(to) = sent(rest) {
        let said = said.any(&["to", "as", "send", "sends", "press", "remap", "like", "act", "acts"]);
        guesses.push((FIRST + if said { 7.0 } else { 3.0 }, format!("Bk {keys}|{to}")));
    }
    let joined = rest.join("");
    for (slug, label, _) in WEBAPP_ALIASES {
        let named = rest.iter().any(|word| word == slug) || slug.len() > 5 && joined.contains(slug);
        let fit = if named { 6.0 } else { said.fit(label) };
        if fit > 0.0 {
            guesses.push((FIRST + fit, format!("Bw {keys}|{slug}")));
        }
    }
    for (i, name) in names.iter().take(3).enumerate() {
        let known = if !table().weights.contains_key(stem(name)) { 4.0 } else { 0.0 };
        let terminal = said_terminal(name, hints);
        let score = FIRST + known + 1.0 - i as f64;
        guesses.push((score + if terminal { 1.0 } else { 0.0 }, format!("Bt {keys}|{name}")));
        guesses.push((score + if terminal { 0.0 } else { 1.0 }, format!("Bl {keys}|{name}")));
    }
}

fn said_terminal(name: &str, hints: &Hints) -> bool {
    TUIS.contains(&name) || hints.says_terminal()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire;

    fn lists() -> Lists {
        Lists {
            themes: vec!["Nord".into(), "Tokyo Night".into(), "Rose Pine".into()],
            fonts: vec!["Hack Nerd Font".into(), "JetBrainsMono Nerd Font".into()],
        }
    }

    fn first(request: &str) -> String {
        likely(request, &lists()).lines().next().unwrap_or_default().to_string()
    }

    #[test]
    fn plain_requests_are_guessed_whole() {
        for (request, reply) in [
            ("move the bar to the bottom", "C bar position bottom"),
            ("tokyo night theme", "C theme set Tokyo Night"),
            ("super+k opens zathura", "Bl SUPER+K|zathura"),
            ("bind super shift b to btop", "Bt SUPER+SHIFT+B|btop"),
            ("super y opens youtube", "Bw SUPER+Y|youtube"),
        ] {
            assert_eq!(first(request), reply, "{request}");
        }
    }

    #[test]
    fn a_guess_never_breaks_a_line_and_the_list_is_short() {
        for request in [
            "",
            "?",
            "super",
            "super+",
            "+ + +",
            "remind me in 5 min to\ncall",
            "ünïcödé 100% #",
            "super+é opens x",
            "1. 2. 3.",
        ] {
            let all = likely(request, &lists());
            assert!(all.lines().filter(|line| !line.is_empty()).count() <= GUESSES + 4, "{request}");
            assert!(all.is_empty() || all.split("\n\n").all(|group| !group.is_empty() && !group.starts_with('\n')), "{request}");
        }
        assert!(likely("theme nord", &Lists::default()).lines().count() > 0);
    }

    #[test]
    fn each_change_of_a_request_has_its_own_guesses() {
        let all = likely("bar to the top, then super+k opens zathura", &lists());
        let firsts: Vec<&str> = all.split("\n\n").filter_map(|group| group.lines().next()).collect();
        assert_eq!(firsts, ["C bar position top", "Bl SUPER+K|zathura"]);
        assert_eq!(clauses("bind super and k to zathura").len(), 1);
    }

    #[test]
    fn the_first_guess_reads_as_a_reply() {
        for request in [
            "bar on the left",
            "gaps to 10",
            "volume 40%",
            "turn on tap to click",
            "pin firefox to the dock",
            "remind me in 5 minutes to call mom",
        ] {
            let line = first(request);
            assert!(wire::parse_v2(&line).is_ok(), "{request}: {line}");
        }
    }
}

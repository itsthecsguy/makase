//! The grammar the model decodes under. It is built from the policy and
//! settings tables and this machine's own lists, so the model can only write
//! a reply that `wire::parse` reads and the planner would accept in shape: up
//! to three changes, each a known command with a known value, a typed
//! keybinding or a known setting, or else one question or one handoff.
//!
//! The planner still checks everything afterwards. The grammar is there for
//! accuracy, and the planner is there for safety.

use crate::bind::{action_names, NAMED_KEYS, WEBAPP_ALIASES};
use crate::hints::{close_edge, open_edge, Hints};
use crate::policy::{self, Arg, List, Rule, LAUNCHERS, MENUS, PANELS, RULES};
use crate::routes::ROUTES;
use crate::settings::{Kind, Setting, Store, COLORS, LAYOUTS, SETTINGS};
use crate::talk::{QUESTIONS, REASONS};

/// Names read from the machine when a request comes in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lists {
    pub themes: Vec<String>,
    pub fonts: Vec<String>,
}

impl Lists {
    fn get(&self, list: List) -> &[String] {
        match list {
            List::Themes => &self.themes,
            List::Fonts => &self.fonts,
        }
    }
}

/// A GBNF string literal that matches `text` exactly.
fn lit(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A literal matching `word` as a JSON string, quotes included.
fn json_word(word: &str) -> String {
    lit(&serde_json::to_string(word).unwrap_or_default())
}

fn one_of<S: AsRef<str>>(words: &[S]) -> String {
    let parts: Vec<String> = words.iter().map(|w| json_word(w.as_ref())).collect();
    format!("( {} )", parts.join(" | "))
}

/// A double quote, as the grammar spells it.
const QUOTE: &str = r#""\"""#;

/// Unquoted alternatives, for text that sits inside a longer JSON string.
fn named<S: AsRef<str>>(words: &[S]) -> String {
    format!("( {} )", words.iter().map(|w| lit(w.as_ref())).collect::<Vec<_>>().join(" | "))
}

/// The grammar for one argument, or `None` if this request has no value for it.
fn arg(spec: &Arg, lists: &Lists, hints: &Hints) -> Option<String> {
    let offered = |names: &[String]| (!names.is_empty()).then(|| one_of(names));
    Some(match spec {
        Arg::OneOf(choices) => one_of(choices),
        Arg::Int { .. } => "int".into(),
        Arg::IntOr { min, max, word } => {
            let mut words: Vec<String> = (*min..=*max).map(|n| n.to_string()).collect();
            words.push(word.to_string());
            one_of(&words)
        }
        Arg::PercentOr(words) => {
            let fixed: Vec<String> = words.iter().map(|w| json_word(w)).collect();
            format!("( \"\\\"\" ( [1-9] [0-9]? | \"100\" ) \"%\\\"\" | {} )", fixed.join(" | "))
        }
        // Copied from the request as well: any run of its words.
        Arg::Free { .. } => return copied(hints).map(|_| format!("{QUOTE} msg {QUOTE}")),
        Arg::Listed(list) => return offered(lists.get(*list)),
        // These three are copied from the request, never spelled from memory.
        Arg::Id if hints.ids.is_empty() => return None,
        Arg::Id => format!("{QUOTE} id {QUOTE}"),
        Arg::Media => return offered(&hints.media),
        Arg::Url => return offered(&hints.urls),
        Arg::Route => "route".into(),
    })
}

/// A word as it sits inside a JSON string.
fn inside(word: &str) -> String {
    let quoted = serde_json::to_string(word).unwrap_or_default();
    quoted[1..quoted.len().saturating_sub(1)].to_string()
}

/// Rules for `msg`, a run of the request's words as typed, or `None` if the
/// request has no word to copy. `ms<i>` starts a run at word i and `mt<i>`
/// carries one on. Punctuation in front of the first word and after the last
/// may be left out.
fn copied(hints: &Hints) -> Option<String> {
    copied_as(hints, &inside)
}

/// The same for the compact form, where free text is not inside a JSON string.
fn copied_plain(hints: &Hints) -> Option<String> {
    copied_as(hints, &|word| word.to_string())
}

fn copied_as(hints: &Hints, inside: &dyn Fn(&str) -> String) -> Option<String> {
    let words = &hints.typed;
    let mut rules = Vec::new();
    let mut starts = Vec::new();
    // Whether a run can carry on at the next word. Built from the end.
    let mut carries = false;
    for (i, word) in words.iter().enumerate().rev() {
        let next = format!("mt{}", i + 1);
        let mut start = Vec::new();
        let mut carry = Vec::new();
        if carries && !open_edge(word).is_empty() {
            start.push(format!("{} {next}", lit(&inside(open_edge(word)))));
        }
        if !close_edge(open_edge(word)).is_empty() {
            start.push(lit(&inside(close_edge(open_edge(word)))));
        }
        if carries {
            carry.push(format!("{} {next}", lit(&format!(" {}", inside(word)))));
        }
        if !close_edge(word).is_empty() {
            carry.push(lit(&format!(" {}", inside(close_edge(word)))));
        }
        if !start.is_empty() {
            rules.push(format!("ms{i} ::= {}\n", start.join(" | ")));
            starts.push(format!("ms{i}"));
        }
        carries = !carry.is_empty();
        if carries {
            rules.push(format!("mt{i} ::= {}\n", carry.join(" | ")));
        }
    }
    if starts.is_empty() {
        return None;
    }
    starts.reverse();
    rules.reverse();
    Some(format!("msg ::= {}\n{}", starts.join(" | "), rules.concat()))
}

/// The words of one command, as they sit inside the `argv` array.
fn command(rule: &Rule, lists: &Lists, hints: &Hints) -> Option<String> {
    let prefix: Vec<String> = rule.prefix.iter().map(|w| serde_json::to_string(w).unwrap_or_default()).collect();
    let mut out = lit(&prefix.join(","));
    let mut optional = 0;
    for (i, spec) in rule.args.iter().enumerate() {
        let value = match arg(spec, lists, hints) {
            Some(value) => value,
            // An optional value this request cannot fill is left off, and so is every one after it.
            None if i >= rule.min_args => break,
            None => return None,
        };
        if i < rule.min_args {
            out.push_str(&format!(" \",\" {value}"));
        } else {
            // Optional values nest, so a later one needs every earlier one.
            out.push_str(&format!(" ( \",\" {value}"));
            optional += 1;
        }
    }
    for _ in 0..optional {
        out.push_str(" )?");
    }
    Some(out)
}

/// What a setting's value may look like. The planner checks the range.
fn value(setting: &Setting) -> String {
    let shape = match &setting.kind {
        Kind::Int { .. } | Kind::Float { .. } => "vnum".to_string(),
        Kind::Bool => "vbool".into(),
        Kind::Choice(choices) => named(&choices.iter().map(|(word, _)| *word).collect::<Vec<_>>()),
        Kind::Color => "vcolor".into(),
        Kind::Layouts => "vlayout".into(),
        Kind::Seconds { .. } => "vtime".into(),
        Kind::Percent => "vpct".into(),
    };
    if matches!(setting.store, Store::Hypr { .. }) {
        format!("( {shape} | \"reset\" )")
    } else {
        shape
    }
}

/// True when the value depends on the words of the request.
fn from_request(spec: &Arg) -> bool {
    matches!(spec, Arg::Free { .. } | Arg::Id | Arg::Media | Arg::Url)
}

/// One command this Omarchy has: its text if it is the same for every
/// request, and the rule to build it from if it is not.
enum Offer {
    Fixed(String),
    PerRequest(&'static Rule),
}

/// The part of the grammar that depends only on this machine. A session
/// builds it once and adds the few rules that come from each request.
pub struct StaticGrammar {
    /// Which reply form this is for: 1 the JSON form, 2 the compact one.
    version: u32,
    lists: Lists,
    commands: Vec<Offer>,
    route: String,
    launchers: Option<String>,
    /// From `labeled` to `label`.
    middle: String,
    /// From `set` to `handoff`.
    settings: String,
}

impl StaticGrammar {
    /// The grammar for a model that writes reply form `version`.
    pub fn of(version: u32, lists: &Lists, has: &dyn Fn(&[&str]) -> bool) -> Self {
        if version == 2 {
            compact::new(lists, has)
        } else {
            Self::new(lists, has)
        }
    }

    /// `has` says whether this Omarchy has a command, given its leading
    /// words, so commands the machine lacks never appear.
    pub fn new(lists: &Lists, has: &dyn Fn(&[&str]) -> bool) -> Self {
        let none = Hints::default();
        let commands = RULES
            .iter()
            .filter(|rule| has(policy::route(rule)))
            .filter_map(|rule| {
                if rule.args.iter().any(from_request) {
                    Some(Offer::PerRequest(rule))
                } else {
                    command(rule, lists, &none).map(Offer::Fixed)
                }
            })
            .collect();
        let routes: Vec<&str> = ROUTES.iter().map(|(route, _, _)| *route).collect();
        let end = lit("\"}");
        let is = lit("\":\"");

        let mut middle = String::new();
        middle.push_str(&format!("labeled ::= {} label {} target {end}\n", lit("\"label\":\""), lit("\",\"")));
        middle.push_str(&format!("unbind ::= {} keys {end}\n", lit("{\"unbind\":\"")));
        middle.push_str("keys ::= ( mod \" + \" ){0,4} key\n");
        middle.push_str("sent ::= ( mod \" + \" ){0,4} sentkey\n");
        middle.push_str("mod ::= \"SUPER\" | \"SHIFT\" | \"CTRL\" | \"ALT\"\n");
        middle.push_str("key ::= [A-Za-z0-9_]{1,24}\n");
        middle.push_str(&format!("sentkey ::= {} | \"F\" [1-9] | \"F1\" [0-2] | [A-Z0-9]\n", named(NAMED_KEYS)));
        middle.push_str("label ::= ch{1,40}\n");

        let launchers: Vec<&str> = LAUNCHERS.iter().copied().filter(|name| has(&["launch", name])).collect();
        let launchers = (!launchers.is_empty()).then(|| format!("\"omarchy\" {is} {}", named(&launchers)));

        // Settings that take the same kind of value share one branch.
        let mut branches: Vec<(String, Vec<&str>)> = Vec::new();
        for setting in SETTINGS {
            let there = match setting.store {
                Store::Clock(_) => has(&["bar", "set"]),
                Store::Volume => has(&["audio", "output", "volume"]),
                _ => true,
            };
            if !there {
                continue;
            }
            let shape = value(setting);
            match branches.iter_mut().find(|(s, _)| *s == shape) {
                Some((_, keys)) => keys.push(setting.key),
                None => branches.push((shape, vec![setting.key])),
            }
        }
        let to = lit("\",\"to\":\"");
        let branches: Vec<String> = branches.iter().map(|(shape, keys)| format!("{} {to} {shape}", named(keys))).collect();
        let mut g = String::new();
        g.push_str(&format!("set ::= {} ( {} ) {end}\n", lit("{\"set\":\""), branches.join(" | ")));
        g.push_str("vnum ::= \"-\"? num \"%\"? | ( \"up\" | \"down\" ) ( \" \" num \"%\"? )?\n");
        g.push_str("num ::= [0-9]{1,4} ( \".\" [0-9]{1,2} )?\n");
        g.push_str("vbool ::= \"on\" | \"off\" | \"toggle\"\n");
        let colors: Vec<&str> = COLORS.iter().map(|(name, _)| *name).collect();
        g.push_str(&format!("vcolor ::= {} | \"#\" [0-9a-fA-F]{{6}}\n", named(&colors)));
        let layouts: Vec<&str> = LAYOUTS.iter().map(|(name, _, _)| *name).collect();
        g.push_str(&format!("vlayout ::= [+-]? {}\n", named(&layouts)));
        g.push_str("vtime ::= [1-9] [0-9]{0,3} [smh]\n");
        g.push_str("vpct ::= ( \"up \" | \"down \" )? ( [1-9] [0-9]? | \"100\" | \"0\" ) \"%\"\n");
        g.push_str(&format!("ask ::= {} {} {end}\n", lit("{\"ask\":\""), named(QUESTIONS)));
        g.push_str(&format!("handoff ::= {} {} {end}\n", lit("{\"handoff\":\""), named(REASONS)));

        StaticGrammar {
            version: 1,
            lists: lists.clone(),
            commands,
            route: format!("route ::= {}\n", one_of(&routes)),
            launchers,
            middle,
            settings: g,
        }
    }

    /// The whole grammar for one request. `hints` holds the names and
    /// addresses the request may use.
    pub fn for_request(&self, hints: &Hints) -> String {
        if self.version == 2 {
            return compact::for_request(self, hints);
        }
        let commands: Vec<String> = self
            .commands
            .iter()
            .filter_map(|offer| match offer {
                Offer::Fixed(text) => Some(text.clone()),
                Offer::PerRequest(rule) => command(rule, &self.lists, hints),
            })
            .collect();
        let mut steps = vec!["bind", "unbind", "set"];
        if !commands.is_empty() {
            steps.insert(0, "cmd");
        }
        if !hints.ids.is_empty() {
            steps.push("start");
        }
        let mut g = String::with_capacity(self.middle.len() + self.settings.len() + 16 * 1024);
        g.push_str("root ::= step ( \"\\n\" step ){0,2} | ask | handoff\n");
        g.push_str(&format!("step ::= {}\n", steps.join(" | ")));
        if !commands.is_empty() {
            g.push_str(&format!("cmd ::= \"[\" ( {} ) \"]\"\n", commands.join(" | ")));
            g.push_str(&self.route);
        }

        // A binding either names an app and carries a label, or names a key, a
        // window action or a command, which need none.
        let end = lit("\"}");
        let mut targets = vec![
            "labeled".to_string(),
            format!("{} sent {end}", lit("\"key\":\"")),
            format!("{} {} {end}", lit("\"do\":\""), named(&action_names())),
        ];
        if !commands.is_empty() {
            targets.push(format!("{} cmd \"}}\"", lit("\"run\":")));
        }
        g.push_str(&format!("bind ::= {} keys {} ( {} )\n", lit("{\"bind\":\""), lit("\","), targets.join(" | ")));
        g.push_str(&self.middle);
        let is = lit("\":\"");
        let mut kinds: Vec<String> = self.launchers.iter().cloned().collect();
        // An app name is copied from the request, never spelled from memory.
        if !hints.ids.is_empty() {
            kinds.push(format!("\"launch\" {is} id"));
            kinds.push(format!("\"tui\" {is} id"));
            g.push_str(&format!("id ::= {}\n", named(&hints.ids)));
            g.push_str(&format!("start ::= {} id {end}\n", lit("{\"start\":\"")));
        }
        kinds.push(format!("\"menu\" {is} {}", named(MENUS)));
        kinds.push(format!("\"panel\" {is} {}", named(PANELS)));
        // So is a web address, when the request spells one out.
        if hints.urls.is_empty() {
            kinds.push(format!("\"webapp\" {is} \"https://\" url"));
            g.push_str("url ::= [A-Za-z0-9._~:/?#@!$&()*+,;=%-]{1,190}\n");
        } else {
            kinds.push(format!("\"webapp\" {is} {}", named(&hints.urls)));
        }
        g.push_str(&format!("target ::= {}\n", kinds.join(" | ")));
        g.push_str(&self.settings);
        if let Some(rules) = copied(hints) {
            g.push_str(&rules);
        }
        g.push_str("int ::= \"\\\"\" [1-9] [0-9]{0,3} \"\\\"\"\n");
        // Any character that needs no JSON escape.
        g.push_str("ch ::= [^\"\\\\\\x00-\\x1F]\n");
        g
    }
}

/// The grammar of the compact reply form, wire version 2. `wire::parse_v2`
/// reads what it allows. It offers what the JSON grammar offers with the
/// quotes, brackets and field names gone, and a question or a reason by its
/// place in the tables `makase policy` prints.
mod compact {
    use super::*;

    /// Alternatives for the numbers of a table's entries.
    fn numbers(len: usize) -> String {
        named(&(0..len).map(|n| n.to_string()).collect::<Vec<_>>())
    }

    fn arg(spec: &Arg, lists: &Lists, hints: &Hints) -> Option<String> {
        let offered = |names: &[String]| (!names.is_empty()).then(|| named(names));
        Some(match spec {
            Arg::OneOf(choices) => named(choices),
            Arg::Int { .. } => "int".into(),
            Arg::IntOr { min, max, word } => {
                let mut words: Vec<String> = (*min..=*max).map(|n| n.to_string()).collect();
                words.push(word.to_string());
                named(&words)
            }
            Arg::PercentOr(words) => format!("( ( [1-9] [0-9]? | \"100\" ) \"%\" | {} )", words.iter().map(|w| lit(w)).collect::<Vec<_>>().join(" | ")),
            Arg::Free { .. } => return copied_plain(hints).map(|_| "msg".to_string()),
            Arg::Listed(list) => return offered(lists.get(*list)),
            Arg::Id if hints.ids.is_empty() => return None,
            Arg::Id => "id".into(),
            Arg::Media => return offered(&hints.media),
            Arg::Url => return offered(&hints.urls),
            // A menu entry is written after an `M`, never as a value.
            Arg::Route => return None,
        })
    }

    /// One command: `C`, its leading words and its values, or `M` and a menu entry.
    fn command(rule: &Rule, lists: &Lists, hints: &Hints) -> Option<String> {
        if matches!(rule.args, [Arg::Route]) {
            return Some("\"M \" route".to_string());
        }
        let mut out = lit(&format!("C {}", rule.prefix.join(" ")));
        let mut optional = 0;
        for (i, spec) in rule.args.iter().enumerate() {
            let value = match arg(spec, lists, hints) {
                Some(value) => value,
                None if i >= rule.min_args => break,
                None => return None,
            };
            if i < rule.min_args {
                out.push_str(&format!(" \" \" {value}"));
            } else {
                out.push_str(&format!(" ( \" \" {value}"));
                optional += 1;
            }
        }
        for _ in 0..optional {
            out.push_str(" )?");
        }
        Some(out)
    }

    pub fn new(lists: &Lists, has: &dyn Fn(&[&str]) -> bool) -> StaticGrammar {
        let none = Hints::default();
        let commands = RULES
            .iter()
            .filter(|rule| has(policy::route(rule)))
            .filter_map(|rule| {
                if rule.args.iter().any(from_request) {
                    Some(Offer::PerRequest(rule))
                } else {
                    command(rule, lists, &none).map(Offer::Fixed)
                }
            })
            .collect();
        let routes: Vec<&str> = ROUTES.iter().map(|(route, _, _)| *route).collect();

        let mut middle = String::new();
        middle.push_str("keys ::= ( mod \"+\" ){0,4} key\n");
        middle.push_str("sent ::= ( mod \"+\" ){0,4} sentkey\n");
        middle.push_str("mod ::= \"SUPER\" | \"SHIFT\" | \"CTRL\" | \"ALT\"\n");
        middle.push_str("key ::= [A-Za-z0-9_]{1,24}\n");
        middle.push_str(&format!("sentkey ::= {} | \"F\" [1-9] | \"F1\" [0-2] | [A-Z0-9]\n", named(NAMED_KEYS)));
        middle.push_str("label ::= ch{1,40}\n");
        middle.push_str("named ::= ( \"|\" label )?\n");
        middle.push_str("unbind ::= \"U \" keys\n");

        let launchers: Vec<&str> = LAUNCHERS.iter().copied().filter(|name| has(&["launch", name])).collect();
        let launchers = (!launchers.is_empty()).then(|| format!("\"o \" keys \"|\" {} named", named(&launchers)));

        // Settings that take the same kind of value share one branch.
        let mut branches: Vec<(String, Vec<&str>)> = Vec::new();
        for setting in SETTINGS {
            let there = match setting.store {
                Store::Clock(_) => has(&["bar", "set"]),
                Store::Volume => has(&["audio", "output", "volume"]),
                _ => true,
            };
            if !there {
                continue;
            }
            let shape = value(setting);
            match branches.iter_mut().find(|(s, _)| *s == shape) {
                Some((_, keys)) => keys.push(setting.key),
                None => branches.push((shape, vec![setting.key])),
            }
        }
        let branches: Vec<String> = branches.iter().map(|(shape, keys)| format!("{} \" \" {shape}", named(keys))).collect();
        let mut g = String::new();
        g.push_str(&format!("set ::= \"S \" ( {} )\n", branches.join(" | ")));
        g.push_str("vnum ::= \"-\"? num \"%\"? | ( \"up\" | \"down\" ) ( \" \" num \"%\"? )?\n");
        g.push_str("num ::= [0-9]{1,4} ( \".\" [0-9]{1,2} )?\n");
        g.push_str("vbool ::= \"on\" | \"off\" | \"toggle\"\n");
        let colors: Vec<&str> = COLORS.iter().map(|(name, _)| *name).collect();
        g.push_str(&format!("vcolor ::= {} | \"#\" [0-9a-fA-F]{{6}}\n", named(&colors)));
        let layouts: Vec<&str> = LAYOUTS.iter().map(|(name, _, _)| *name).collect();
        g.push_str(&format!("vlayout ::= [+-]? {}\n", named(&layouts)));
        g.push_str("vtime ::= [1-9] [0-9]{0,3} [smh]\n");
        g.push_str("vpct ::= ( \"up \" | \"down \" )? ( [1-9] [0-9]? | \"100\" | \"0\" ) \"%\"\n");
        g.push_str(&format!("ask ::= \"Q\" {}\n", numbers(QUESTIONS.len())));
        g.push_str(&format!("handoff ::= \"H\" {}\n", numbers(REASONS.len())));

        StaticGrammar {
            version: 2,
            lists: lists.clone(),
            commands,
            route: format!("route ::= {}\n", named(&routes)),
            launchers,
            middle,
            settings: g,
        }
    }

    pub fn for_request(kept: &StaticGrammar, hints: &Hints) -> String {
        let commands: Vec<String> = kept
            .commands
            .iter()
            .filter_map(|offer| match offer {
                Offer::Fixed(text) => Some(text.clone()),
                Offer::PerRequest(rule) => command(rule, &kept.lists, hints),
            })
            .collect();
        let mut steps = vec!["bind", "unbind", "set"];
        if !commands.is_empty() {
            steps.insert(0, "cmd");
        }
        if !hints.ids.is_empty() {
            steps.push("start");
        }
        let mut g = String::with_capacity(kept.middle.len() + kept.settings.len() + 16 * 1024);
        g.push_str("root ::= step ( \"\\n\" step ){0,2} | ask | handoff\n");
        g.push_str(&format!("step ::= {}\n", steps.join(" | ")));
        if !commands.is_empty() {
            g.push_str(&format!("cmd ::= {}\n", commands.join(" | ")));
            g.push_str(&kept.route);
        }

        // After the B comes the kind of target, then the keys, then the target.
        let mut kinds = vec!["\"k \" keys \"|\" sent".to_string(), format!("\"d \" keys \"|\" {}", named(&action_names()))];
        if !commands.is_empty() {
            kinds.push("\"r \" keys \"|\" cmd".to_string());
        }
        kinds.extend(kept.launchers.iter().cloned());
        // An app name is copied from the request, never spelled from memory.
        if !hints.ids.is_empty() {
            kinds.push("\"l \" keys \"|\" id named".to_string());
            kinds.push("\"t \" keys \"|\" id named".to_string());
            g.push_str(&format!("id ::= {}\n", named(&hints.ids)));
            g.push_str("start ::= \"A \" id\n");
        }
        kinds.push(format!("\"m \" keys \"|\" {} named", named(MENUS)));
        let panels: Vec<&str> = PANELS.iter().map(|panel| panel.strip_prefix("omarchy.").unwrap_or(panel)).collect();
        kinds.push(format!("\"p \" keys \"|\" {} named", named(&panels)));
        // A web app is one Makase knows by name, or an address. The address
        // is copied from the request when the request spells one out.
        let sites: Vec<&str> = WEBAPP_ALIASES.iter().map(|(slug, _, _)| *slug).collect();
        if hints.urls.is_empty() {
            kinds.push(format!("\"w \" keys \"|\" ( {} | \"https://\" url ) named", named(&sites)));
            g.push_str("url ::= [A-Za-z0-9._~:/?#@!$&()*+,;=%-]{1,190}\n");
        } else {
            // A request that types an address out means that address. A web
            // app is still offered by name when the request names it as
            // well, or when the address is its own.
            let meant: Vec<&str> = WEBAPP_ALIASES
                .iter()
                .filter(|(slug, _, link)| hints.ids.iter().any(|id| id == slug) || hints.urls.iter().any(|url| url == link))
                .map(|(slug, _, _)| *slug)
                .collect();
            let mut choices = vec![named(&hints.urls)];
            if !meant.is_empty() {
                choices.insert(0, named(&meant));
            }
            kinds.push(format!("\"w \" keys \"|\" ( {} ) named", choices.join(" | ")));
        }
        g.push_str(&format!("bind ::= \"B\" ( {} )\n", kinds.join(" | ")));
        g.push_str(&kept.middle);
        g.push_str(&kept.settings);
        if let Some(rules) = copied_plain(hints) {
            g.push_str(&rules);
        }
        g.push_str("int ::= [1-9] [0-9]{0,3}\n");
        g.push_str("ch ::= [^\"\\\\\\x00-\\x1F]\n");
        g
    }
}

/// Builds the grammar for one request on one machine. See `StaticGrammar`.
#[cfg(test)]
pub fn build(lists: &Lists, has: &dyn Fn(&[&str]) -> bool, hints: &Hints) -> String {
    StaticGrammar::new(lists, has).for_request(hints)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists() -> Lists {
        Lists {
            themes: vec!["tokyo-night".into(), "nord".into()],
            fonts: vec!["JetBrainsMono Nerd Font".into()],
        }
    }

    #[test]
    fn offers_only_listed_themes() {
        let g = build(&lists(), &|_| true, &Hints::default());
        assert!(g.contains(r#""\"theme\",\"set\"" "," ( "\"tokyo-night\"" | "\"nord\"" )"#));
        assert!(g.contains(r#""\"JetBrainsMono Nerd Font\"""#));
    }

    #[test]
    fn drops_a_command_with_no_values() {
        let g = build(&Lists::default(), &|_| true, &Hints::default());
        assert!(!g.contains(r#"\"theme\",\"set\""#));
        assert!(!g.contains(r#"\"font\",\"set\""#));
        assert!(g.contains(r#"\"bar\",\"position\""#));
    }

    #[test]
    fn drops_commands_the_machine_lacks() {
        let g = build(&lists(), &|prefix| prefix[0] != "dock", &Hints::default());
        assert!(!g.contains(r#"\"dock\""#));
        let g = build(&lists(), &|_| false, &Hints::default());
        assert!(g.contains("\nstep ::= bind | unbind | set\n"));
        assert!(!g.contains("cmd") && !g.contains("clock.") && !g.contains("audio.volume"));
    }

    #[test]
    fn optional_values_are_optional() {
        let g = build(&lists(), &|_| true, &Hints::default());
        assert!(g.contains(r#""\"toggle\",\"animations\"" ( "," ( "\"toggle\"" | "\"on\"" | "\"off\"" ) )?"#));
        assert!(
            g.contains("\"\\\"reminder\\\"\" \",\" int |") || g.contains("\"\\\"reminder\\\"\" \",\" int )"),
            "a reminder with no words to copy has no message"
        );
        assert!(!g.contains("msg"));
    }

    #[test]
    fn free_text_is_a_run_of_the_request() {
        let g = build(&lists(), &|_| true, &Hints::from_request("remind me in 5 min to \"call mom\"."));
        assert!(g.contains(r#""\"reminder\"" "," int ( "," "\"" msg "\"" )?"#));
        assert!(g.contains("msg ::= ms0 | ms1 | ms2 | ms3 | ms4 | ms5 | ms6 | ms7\n"));
        // The quote in front of `call` and the quote and full stop after `mom` may be dropped at the ends of a run.
        assert!(
            g.contains("ms6 ::= \"call\" mt7 | \"call\"\n"),
            "{}",
            g.lines().find(|l| l.starts_with("ms6")).unwrap_or("")
        );
        assert!(
            g.contains("mt6 ::= \" \\\\\\\"call\" mt7 | \" \\\\\\\"call\"\n"),
            "{}",
            g.lines().find(|l| l.starts_with("mt6")).unwrap_or("")
        );
        assert!(g.contains("mt7 ::= \" mom\"\n"), "{}", g.lines().find(|l| l.starts_with("mt7")).unwrap_or(""));
        assert!(g.contains(&format!("ask ::= {} ( \"What would you like to change?\" |", lit("{\"ask\":\""))));
    }

    #[test]
    fn number_ranges_are_spelled_out() {
        let g = build(&lists(), &|_| true, &Hints::default());
        assert!(g.contains(r#""\"9\"" | "\"10\"""#));
        assert!(g.contains(r#""\"20\"" | "\"reset\"" )"#));
    }

    #[test]
    fn app_names_and_typed_urls_come_from_the_request() {
        let hints = Hints::from_request("super p opens pavucontrol");
        let g = build(&lists(), &|_| true, &hints);
        assert!(g.contains(r#""launch" "\":\"" id"#));
        assert!(g.contains(r#"id ::= ( "super" | "superp" | "super-p" | "p" | "popens" | "p-opens" | "opens" | "openspavucontrol" | "opens-pavucontrol" | "pavucontrol" | "code""#));
        assert!(g.contains(r#""webapp" "\":\"" "https://" url"#));

        let hints = Hints::from_request("super u opens Ubuntuforums.org");
        let g = build(&lists(), &|_| true, &hints);
        assert!(g.contains(r#""webapp" "\":\"" ( "https://ubuntuforums.org" )"#));
        assert!(!g.contains("url ::="));
    }

    #[test]
    fn a_reply_is_up_to_three_changes_or_one_piece_of_talk() {
        let g = build(&lists(), &|_| true, &Hints::from_request("x"));
        assert!(g.starts_with("root ::= step ( \"\\n\" step ){0,2} | ask | handoff\nstep ::= cmd | bind | unbind | set | start\n"));
    }

    #[test]
    fn a_binding_can_press_a_key_move_a_window_or_run_a_command() {
        let g = build(&lists(), &|_| true, &Hints::default());
        assert!(g.contains(r#""\"key\":\"" sent "\"}""#));
        assert!(g.contains(r#""\"do\":\"" ( "close-window" | "#));
        assert!(g.contains(r#""window-to-workspace-10" ) "\"}""#));
        assert!(g.contains(r#""\"run\":" cmd "}""#));
        assert!(g.contains(r#"sentkey ::= ( "RETURN" | "SPACE""#));
        assert!(g.contains("keys ::= ( mod \" + \" ){0,4} key\n"));
    }

    #[test]
    fn settings_are_grouped_by_the_value_they_take() {
        let g = build(&lists(), &|_| true, &Hints::default());
        assert!(g.contains(r#""input.sensitivity" | "input.scroll_factor""#));
        assert!(g.contains(r#""decoration.shadow.range" | "scrolling.column_width" | "cursor.inactive_timeout" | "cursor.zoom_factor" ) "\",\"to\":\"" ( vnum | "reset" )"#));
        assert!(g.contains(r#"( "idle.lock" | "idle.screensaver" ) "\",\"to\":\"" vtime"#));
        assert!(g.contains(r#"( "keyboard.caps_lock" ) "\",\"to\":\"" ( "default" | "escape" | "ctrl""#));
        assert!(g.contains(r#"( "audio.volume" ) "\",\"to\":\"" vpct"#));
        assert!(g.contains("vcolor ::= ( \"red\" | "));
    }

    #[test]
    fn names_copied_from_the_request_reach_commands_too() {
        let g = build(&lists(), &|_| true, &Hints::default());
        assert!(!g.contains(r#"\"theme\",\"bg\",\"set\""#) && !g.contains(r#"\"dock\",\"pin\""#) && !g.contains(r#"\"theme\",\"install\""#));
        assert!(!g.contains("start ::="));

        let hints = Hints::from_request("make sunset.jpg my wallpaper and pin firefox");
        let g = build(&lists(), &|_| true, &hints);
        assert!(g.contains(r#""\"theme\",\"bg\",\"set\"" "," ( "\"make\"" | "\"make sunset.jpg\"" | "#));
        assert!(g.contains(r#""\"dock\",\"pin\"" "," "\"" id "\"""#));
        assert!(g.contains(r#"start ::= "{\"start\":\"" id "\"}""#));
        assert!(g.contains(r#""\"menu\",\"summon\"" "," route"#));
        assert!(g.contains(r#"route ::= ( "\"system.suspend\"" | "#));

        let hints = Hints::from_request("install the theme at https://github.com/a/omarchy-b-theme.git");
        let g = build(&lists(), &|_| true, &hints);
        assert!(g.contains(r#""\"theme\",\"install\"" "," ( "\"https://github.com/a/omarchy-b-theme.git\"" )"#));
    }

    #[test]
    fn the_part_built_once_serves_every_request() {
        let kept = StaticGrammar::new(&lists(), &|prefix| prefix[0] != "dock");
        let requests = [
            "",
            "x",
            "tokyo night",
            "super p opens pavucontrol",
            "super u opens Ubuntuforums.org",
            "remind me in 5 min to \"call mom\".",
            "make sunset.jpg my wallpaper and pin firefox",
            "install the theme at https://github.com/a/omarchy-b-theme.git",
            "x",
        ];
        // One request must leave nothing behind for the next.
        for request in requests {
            let hints = Hints::from_request(request);
            assert_eq!(kept.for_request(&hints), build(&lists(), &|prefix| prefix[0] != "dock", &hints), "{request}");
        }
        // With no command and no list, the same holds.
        let bare = StaticGrammar::new(&Lists::default(), &|_| false);
        let hints = Hints::from_request("pin firefox");
        assert_eq!(bare.for_request(&hints), build(&Lists::default(), &|_| false, &hints));
        assert!(bare.for_request(&hints).contains("\nstep ::= bind | unbind | set | start\n"));
    }

    fn compact(request: &str) -> String {
        StaticGrammar::of(2, &lists(), &|_| true).for_request(&Hints::from_request(request))
    }

    #[test]
    fn the_compact_grammar_names_rules_by_their_words() {
        let g = StaticGrammar::of(2, &lists(), &|_| true).for_request(&Hints::default());
        assert!(
            g.starts_with("root ::= step ( \"\\n\" step ){0,2} | ask | handoff\nstep ::= cmd | bind | unbind | set\n"),
            "{g}"
        );
        // `theme bg set` takes a picture by name, and this request names none.
        assert!(
            g.contains(r#"cmd ::= "C theme set" " " ( "tokyo-night" | "nord" ) | "C theme bg next" | "C theme bg intro" " " ( "enable" | "#),
            "{g}"
        );
        assert!(g.contains(r#""C bar position" " " ( "top" | "bottom" | "left" | "right" )"#));
        // A menu entry is `M` and its name, and never a `C menu summon`.
        assert!(g.contains(r#" | "M " route | "#) && !g.contains("\"C menu"));
        let route = g.lines().find(|line| line.starts_with("route ::=")).unwrap();
        assert!(
            route.starts_with(&format!("route ::= ( \"{}\" | \"{}\" | ", ROUTES[0].0, ROUTES[1].0)) && route.ends_with(&format!(" | \"{}\" )", ROUTES[ROUTES.len() - 1].0)),
            "{route}"
        );
        assert_eq!(route.matches(" | ").count(), ROUTES.len() - 1);
        // Questions and reasons are sentences, and those go by number.
        assert!(g.contains("\nask ::= \"Q\" ( \"0\" | ") && g.contains(&format!(" | \"{}\" )\nhandoff ::= \"H\" ( \"0\"", QUESTIONS.len() - 1)));
        assert!(
            g.ends_with(&format!(" | \"{}\" )\nint ::= [1-9] [0-9]{{0,3}}\nch ::= [^\"\\\\\\x00-\\x1F]\n", REASONS.len() - 1)),
            "{g}"
        );
        // Nothing of the JSON form is left: no quoted quote, no brace, no bracket literal.
        assert!(!g.contains("\\\"") && !g.contains("\"{") && !g.contains("\"[\""), "{g}");
    }

    #[test]
    fn the_compact_grammar_offers_what_the_json_one_offers() {
        let g = compact("super p opens pavucontrol");
        assert!(g.contains("step ::= cmd | bind | unbind | set | start\n"));
        assert!(g.contains("\nid ::= ( \"super\" | \"superp\" | ") && g.contains(" | \"pavucontrol\" | \"code\" | "), "{g}");
        assert!(g.contains("\nstart ::= \"A \" id\n"));
        assert!(g.contains(r#"bind ::= "B" ( "k " keys "|" sent | "d " keys "|" ( "close-window" | "#), "{g}");
        assert!(g.contains(r#" | "r " keys "|" cmd | "o " keys "|" ( "browser" | "terminal" | "#));
        assert!(g.contains(r#""l " keys "|" id named | "t " keys "|" id named | "m " keys "|" ( "root" | "apps" | "#));
        assert!(g.contains(r#""p " keys "|" ( "clipboard" | "emojis" | "#));
        assert!(g.contains(r#""w " keys "|" ( ( "youtube" | "github" | "gmail" | "#) && g.contains(r#" | "kagi" ) | "https://" url ) named )"#));
        assert!(g.contains("keys ::= ( mod \"+\" ){0,4} key\n") && g.contains("named ::= ( \"|\" label )?\nunbind ::= \"U \" keys\n"));
        // A typed address is copied, and the free form is gone.
        let g = compact("super u opens Ubuntuforums.org");
        assert!(g.contains(r#""w " keys "|" ( ( "https://ubuntuforums.org" ) ) named"#) && !g.contains("url ::="), "{g}");
        // No web app is offered by name then, or `app.plausible.io` could
        // come out as Apple Music, as it did for one trained model.
        let g = compact("super ctrl left opens app.plausible.io as a web app");
        assert!(g.contains(r#""w " keys "|" ( ( "https://app.plausible.io" ) ) named"#) && !g.contains("applemusic"), "{g}");
        // One the request names is, and so is the one the address belongs to.
        let g = compact("super k opens kagi and super p opens app.plausible.io");
        assert!(g.contains(r#""w " keys "|" ( ( "kagi" ) | ( "https://app.plausible.io" ) ) named"#), "{g}");
        let g = compact("super y opens youtube.com");
        assert!(g.contains(r#""w " keys "|" ( ( "youtube" ) | ( "https://youtube.com" ) ) named"#), "{g}");
        // With no name in the request there is no app to start or to bind.
        let g = StaticGrammar::of(2, &lists(), &|_| true).for_request(&Hints::default());
        assert!(
            g.contains("\nstep ::= cmd | bind | unbind | set\n") && !g.contains("\nid ::=") && !g.contains("\nstart ::="),
            "{g}"
        );
        assert!(!g.contains("\"l \"") && !g.contains("\"t \"") && !g.contains("msg"), "{g}");
    }

    #[test]
    fn the_compact_grammar_groups_settings_and_copies_free_text() {
        let g = compact("remind me in 5 min to \"call mom\".");
        // Minutes, then any run of the request's words, unquoted.
        assert!(g.contains(r#""C reminder" " " int ( " " msg )?"#), "{g}");
        // The quote in front of `call` is punctuation and may be left out. The
        // one after `mom` closes it, and with the full stop gone it is `mom"`.
        assert!(g.contains("\nms6 ::= \"call\" mt7 | \"call\"\n"), "{g}");
        assert!(g.contains("\nmt7 ::= \" mom\\\".\" | \" mom\"\n") || g.contains("mt7 ::= \" mom"), "{g}");
        assert!(
            g.contains(&format!("set ::= \"S \" ( ( \"{}\" | ", SETTINGS[0].key)) && g.contains(" ) \" \" ( vnum | \"reset\" ) | "),
            "{g}"
        );
        // A machine without `omarchy bar set` gets no clock setting.
        let clock = SETTINGS.iter().find(|s| matches!(s.store, Store::Clock(_))).unwrap().key;
        let listed = |g: &str| g.lines().find(|l| l.starts_with("set ::=")).unwrap().contains(&format!("\"{clock}\""));
        assert!(listed(&StaticGrammar::of(2, &lists(), &|_| true).for_request(&Hints::default())));
        let without = StaticGrammar::of(2, &lists(), &|prefix| prefix[0] != "bar" && prefix[0] != "audio").for_request(&Hints::default());
        assert!(!listed(&without), "{without}");
        assert!(!without.contains("\"C bar ") && !without.contains("\"C audio "), "{without}");
        assert!(without.contains("\"C dock position\""), "{without}");
        // With no command at all, a binding cannot run one and nothing is a `cmd`.
        let g = StaticGrammar::of(2, &Lists::default(), &|_| false).for_request(&Hints::default());
        assert!(g.contains("\nstep ::= bind | unbind | set\n") && !g.contains("cmd") && !g.contains("\nroute ::="), "{g}");
        assert!(!g.contains("\"o \""));
    }

    #[test]
    fn the_compact_part_built_once_serves_every_request() {
        let kept = StaticGrammar::of(2, &lists(), &|prefix| prefix[0] != "dock");
        for request in ["", "x", "super p opens pavucontrol", "remind me in 5 min to call mom", "make sunset.jpg my wallpaper", "x"] {
            let hints = Hints::from_request(request);
            assert_eq!(
                kept.for_request(&hints),
                StaticGrammar::of(2, &lists(), &|prefix| prefix[0] != "dock").for_request(&hints),
                "{request}"
            );
        }
        // The two forms never share a grammar.
        assert_ne!(
            kept.for_request(&Hints::default()),
            StaticGrammar::of(1, &lists(), &|prefix| prefix[0] != "dock").for_request(&Hints::default())
        );
    }

    #[test]
    fn names_with_quotes_stay_inside_their_string() {
        let odd = Lists {
            themes: vec!["a\"b\\c".into()],
            fonts: vec![],
        };
        let g = build(&odd, &|_| true, &Hints::default());
        // JSON-escaped first, then escaped again as a grammar literal.
        assert!(g.contains(r#""\"a\\\"b\\\\c\"""#));
    }
}

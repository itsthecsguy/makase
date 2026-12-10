//! The grammar the model decodes under. It is built from the policy and
//! settings tables and this machine's own lists, so the model can only write
//! a reply that `wire::parse` reads and the planner would accept in shape: up
//! to three changes, each a known command with a known value, a typed
//! keybinding or a known setting, or else one question or one handoff.
//!
//! The planner still checks everything afterwards. The grammar is there for
//! accuracy, and the planner is there for safety.

use crate::bind::{action_names, NAMED_KEYS};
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

/// Builds the grammar. `has` says whether this Omarchy has a command, given
/// its leading words, so commands the machine lacks never appear. `hints`
/// holds the names and addresses this request may use.
pub fn build(lists: &Lists, has: &dyn Fn(&[&str]) -> bool, hints: &Hints) -> String {
    let commands: Vec<String> = RULES.iter().filter(|r| has(policy::route(r))).filter_map(|r| command(r, lists, hints)).collect();
    let mut steps = vec!["bind", "unbind", "set"];
    if !commands.is_empty() {
        steps.insert(0, "cmd");
    }
    if !hints.ids.is_empty() {
        steps.push("start");
    }
    let mut g = String::new();
    g.push_str("root ::= step ( \"\\n\" step ){0,2} | ask | handoff\n");
    g.push_str(&format!("step ::= {}\n", steps.join(" | ")));
    if !commands.is_empty() {
        g.push_str(&format!("cmd ::= \"[\" ( {} ) \"]\"\n", commands.join(" | ")));
        let routes: Vec<&str> = ROUTES.iter().map(|(route, _, _)| *route).collect();
        g.push_str(&format!("route ::= {}\n", one_of(&routes)));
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
    g.push_str(&format!("labeled ::= {} label {} target {end}\n", lit("\"label\":\""), lit("\",\"")));
    g.push_str(&format!("unbind ::= {} keys {end}\n", lit("{\"unbind\":\"")));
    g.push_str("keys ::= ( mod \" + \" ){0,4} key\n");
    g.push_str("sent ::= ( mod \" + \" ){0,4} sentkey\n");
    g.push_str("mod ::= \"SUPER\" | \"SHIFT\" | \"CTRL\" | \"ALT\"\n");
    g.push_str("key ::= [A-Za-z0-9_]{1,24}\n");
    g.push_str(&format!("sentkey ::= {} | \"F\" [1-9] | \"F1\" [0-2] | [A-Z0-9]\n", named(NAMED_KEYS)));
    g.push_str("label ::= ch{1,40}\n");
    let is = lit("\":\"");
    let launchers: Vec<&str> = LAUNCHERS.iter().copied().filter(|name| has(&["launch", name])).collect();
    let mut kinds: Vec<String> = Vec::new();
    if !launchers.is_empty() {
        kinds.push(format!("\"omarchy\" {is} {}", named(&launchers)));
    }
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
    if let Some(rules) = copied(hints) {
        g.push_str(&rules);
    }
    g.push_str("int ::= \"\\\"\" [1-9] [0-9]{0,3} \"\\\"\"\n");
    // Any character that needs no JSON escape.
    g.push_str("ch ::= [^\"\\\\\\x00-\\x1F]\n");
    g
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

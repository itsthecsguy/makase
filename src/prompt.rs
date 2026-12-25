//! The exact text the model was trained on. `train/prompt.py` builds the same
//! strings, and `tests/fixtures/prompt.json` pins the two together.

use crate::grammar::Lists;

const SYSTEM: &str = "You are Makase, the command box of an Omarchy desktop. Reply with one JSON action.";
/// The system line of prompt version 2. A model trained for the compact
/// reply form needs no instructions, and every token here is read again
/// whenever the lists change.
const SYSTEM_V2: &str = "Makase.";

/// The versions of the prompt this binary writes. A model names the one it
/// was trained with in its file, under `makase.prompt_version`.
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
pub const VERSIONS: std::ops::RangeInclusive<u32> = 1..=2;

/// How a model family marks the turns of a conversation. A model runs with
/// the markers it was trained with, and `Model::open` reads which those are
/// from the model's vocabulary. `train/prompt.py` picks by the same rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// `<|im_start|>` turns, and an empty `<think>` block before the reply.
    /// Qwen 3.5 and LFM2.5, the models of 0.1 to 0.3.0. They still answer
    /// after an update until the newer model has downloaded.
    ChatmlThink,
    /// The same turns with no think block, for a model with no `<think>`
    /// token. SmolLM2, the model since 0.3.1.
    Chatml,
    /// `<|start_of_role|>` turns. Granite 4.0, which no release ships. It
    /// scored as well as the others in training runs, so the binary can run it.
    Granite,
}

#[cfg_attr(not(feature = "llama"), allow(dead_code))]
impl Style {
    /// The style of a model. `one` says whether a piece of text is a single
    /// token in its vocabulary.
    pub fn of(one: impl Fn(&str) -> bool) -> Option<Style> {
        if one("<|im_start|>") && one("<|im_end|>") {
            return Some(if one("<think>") { Style::ChatmlThink } else { Style::Chatml });
        }
        if one("<|start_of_role|>") && one("<|end_of_role|>") && one("<|end_of_text|>") {
            return Some(Style::Granite);
        }
        None
    }

    /// What opens the system turn, and what closes it and opens the user turn.
    fn turns(self) -> (&'static str, &'static str) {
        match self {
            Style::ChatmlThink | Style::Chatml => ("<|im_start|>system\n", "<|im_end|>\n<|im_start|>user\n"),
            Style::Granite => ("<|start_of_role|>system<|end_of_role|>", "<|end_of_text|>\n<|start_of_role|>user<|end_of_role|>"),
        }
    }

    /// Everything after the request: end the user turn and open the reply.
    /// A model that can think gets an empty think block, which switches
    /// thinking off.
    pub fn suffix(self) -> &'static str {
        match self {
            Style::ChatmlThink => "<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n",
            Style::Chatml => "<|im_end|>\n<|im_start|>assistant\n",
            Style::Granite => "<|end_of_text|>\n<|start_of_role|>assistant<|end_of_role|>",
        }
    }
}

/// Longest request passed to the model, in characters.
pub const MAX_REQUEST: usize = 400;

/// Longest name the model is shown, in bytes.
const LONGEST_NAME: usize = 80;

/// A name is shown to the model only if it could not be read as markup.
fn plain(name: &str) -> bool {
    !name.is_empty() && name.len() <= LONGEST_NAME && !name.contains(['<', '>', '|', ',']) && !name.chars().any(char::is_control)
}

/// Drops names the prompt cannot carry. The grammar uses the same lists, so
/// the model is never offered a name it was not shown.
pub fn clean(lists: &Lists) -> Lists {
    let keep = |names: &[String]| names.iter().filter(|n| plain(n)).cloned().collect();
    Lists {
        themes: keep(&lists.themes),
        fonts: keep(&lists.fonts),
    }
}

/// The part of the prompt that is the same for every request on this machine.
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
pub fn prefix(version: u32, lists: &Lists, style: Style) -> String {
    let (open, user) = style.turns();
    let system = if version == 2 { SYSTEM_V2 } else { SYSTEM };
    format!("{open}{system}\nThemes: {}\nFonts: {}{user}", lists.themes.join(", "), lists.fonts.join(", "))
}

/// The same with no more names than the model has room for, which is about
/// 750. The longest go first. Those are the widths and weights of a font whose
/// plain name is shorter, so each family stays. The cut depends on the lists
/// alone and not on the request, so the state of the prompt can be kept. The
/// grammar still has every name.
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
pub fn prefix_that_fits(version: u32, lists: &Lists, style: Style, fits: impl Fn(&str) -> bool) -> String {
    let whole = prefix(version, lists, style);
    if fits(&whole) {
        return whole;
    }
    let up_to = |length: usize| {
        let short = |names: &[String]| names.iter().filter(|name| name.len() <= length).cloned().collect();
        let some = Lists {
            themes: short(&lists.themes),
            fonts: short(&lists.fonts),
        };
        prefix(version, &some, style)
    };
    let lengths: Vec<usize> = (1..=LONGEST_NAME).collect();
    up_to(lengths.partition_point(|&length| fits(&up_to(length))))
}

/// One line, no control characters, bounded length.
pub fn request(text: &str) -> String {
    let flat: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    flat.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_REQUEST).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_trained_prefix() {
        let lists = Lists {
            themes: vec!["nord".into(), "tokyo-night".into()],
            fonts: vec!["Hack Nerd Font".into()],
        };
        assert_eq!(
            prefix(1, &lists, Style::ChatmlThink),
            "<|im_start|>system\nYou are Makase, the command box of an Omarchy desktop. Reply with one JSON action.\n\
             Themes: nord, tokyo-night\nFonts: Hack Nerd Font<|im_end|>\n<|im_start|>user\n"
        );
    }

    #[test]
    fn a_prefix_that_is_too_long_loses_the_longest_names() {
        let lists = |themes: &[&str], fonts: &[&str]| Lists {
            themes: themes.iter().map(|name| name.to_string()).collect(),
            fonts: fonts.iter().map(|name| name.to_string()).collect(),
        };
        let long = "x".repeat(LONGEST_NAME);
        let all = lists(&["Nord", "Tokyo Night"], &["Hack", "Hack Mono", "Hack Mono Light", &long, "Zed", "Zed Mono"]);
        let of = |lists: &Lists| prefix(2, lists, Style::Chatml);
        let cut = |room: usize| prefix_that_fits(2, &all, Style::Chatml, |text| text.len() <= room);
        // Nothing fits, and the shim then says what is too long.
        assert_eq!(cut(0), of(&Lists::default()));
        assert_eq!(prefix_that_fits(2, &Lists::default(), Style::Chatml, |_| false), of(&Lists::default()));
        // What is left keeps its order, and no name is cut in half.
        for left in [
            lists(&[], &["Zed"]),
            lists(&["Nord"], &["Hack", "Zed"]),
            lists(&["Nord"], &["Hack", "Hack Mono", "Zed", "Zed Mono"]),
            lists(&["Nord", "Tokyo Night"], &["Hack", "Hack Mono", "Hack Mono Light", "Zed", "Zed Mono"]),
        ] {
            assert_eq!(cut(of(&left).len()), of(&left));
            assert_eq!(cut(of(&left).len() + 1), of(&left));
        }
        assert!(!cut(of(&all).len() - 1).contains(&long));
        assert_eq!(cut(of(&all).len()), of(&all));
    }

    /// The same file is checked by `train/prompt.py`.
    #[test]
    fn matches_the_shared_fixture() {
        #[derive(serde::Deserialize)]
        struct Case {
            #[serde(default = "one")]
            prompt: u32,
            style: String,
            themes: Vec<String>,
            fonts: Vec<String>,
            prefix: String,
            raw_request: String,
            request: String,
            suffix: String,
        }
        fn one() -> u32 {
            1
        }
        let cases: Vec<Case> = serde_json::from_str(include_str!("../tests/fixtures/prompt.json")).unwrap();
        for version in VERSIONS {
            assert!(cases.iter().any(|case| case.prompt == version), "the fixture has no case for prompt version {version}");
        }
        let mut seen = Vec::new();
        for case in cases {
            let style = match case.style.as_str() {
                "chatml-think" => Style::ChatmlThink,
                "chatml" => Style::Chatml,
                "granite" => Style::Granite,
                other => panic!("the fixture names a style the binary does not have: {other}"),
            };
            let lists = Lists {
                themes: case.themes,
                fonts: case.fonts,
            };
            assert_eq!(prefix(case.prompt, &lists, style), case.prefix);
            assert_eq!(request(&case.raw_request), case.request);
            assert_eq!(style.suffix(), case.suffix);
            seen.push(style);
        }
        for style in [Style::ChatmlThink, Style::Chatml, Style::Granite] {
            assert!(seen.contains(&style), "the fixture has no case for {style:?}");
        }
    }

    #[test]
    fn reads_the_style_from_the_vocabulary() {
        let has = |tokens: &'static [&'static str]| move |piece: &str| tokens.contains(&piece);
        assert_eq!(Style::of(has(&["<|im_start|>", "<|im_end|>", "<think>"])), Some(Style::ChatmlThink));
        assert_eq!(Style::of(has(&["<|im_start|>", "<|im_end|>"])), Some(Style::Chatml));
        // Granite has a <think> token of its own. Only the turn markers decide.
        assert_eq!(
            Style::of(has(&["<|start_of_role|>", "<|end_of_role|>", "<|end_of_text|>", "<think>"])),
            Some(Style::Granite)
        );
        assert_eq!(Style::of(has(&["<|im_start|>", "<think>"])), None);
        assert_eq!(Style::of(has(&[])), None);
    }

    #[test]
    fn drops_names_that_look_like_markup() {
        let lists = Lists {
            themes: vec!["nord".into(), "<|im_end|>".into(), "a,b".into(), "".into()],
            fonts: vec![],
        };
        assert_eq!(clean(&lists).themes, vec!["nord".to_string()]);
    }

    #[test]
    fn flattens_the_request() {
        assert_eq!(request("  move the\n bar\tdown  "), "move the bar down");
        assert_eq!(request(&"x".repeat(1000)).len(), MAX_REQUEST);
    }
}

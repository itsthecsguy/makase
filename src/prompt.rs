//! The exact text the model was trained on. `train/prompt.py` builds the same
//! strings, and `tests/fixtures/prompt.json` pins the two together.

use crate::grammar::Lists;

#[cfg_attr(not(feature = "llama"), allow(dead_code))]
const SYSTEM: &str = "You are Makase, the command box of an Omarchy desktop. Reply with one JSON action.";

/// Everything after the request: end the user turn and open a reply with
/// thinking switched off.
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
pub const SUFFIX: &str = "<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n";

/// Longest request passed to the model, in characters.
pub const MAX_REQUEST: usize = 400;

/// A name is shown to the model only if it could not be read as markup.
fn plain(name: &str) -> bool {
    !name.is_empty() && name.len() <= 80 && !name.contains(['<', '>', '|', ',']) && !name.chars().any(char::is_control)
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
pub fn prefix(lists: &Lists) -> String {
    format!(
        "<|im_start|>system\n{SYSTEM}\nThemes: {}\nFonts: {}<|im_end|>\n<|im_start|>user\n",
        lists.themes.join(", "),
        lists.fonts.join(", ")
    )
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
            prefix(&lists),
            "<|im_start|>system\nYou are Makase, the command box of an Omarchy desktop. Reply with one JSON action.\n\
             Themes: nord, tokyo-night\nFonts: Hack Nerd Font<|im_end|>\n<|im_start|>user\n"
        );
    }

    /// The same file is checked by `train/prompt.py`.
    #[test]
    fn matches_the_shared_fixture() {
        #[derive(serde::Deserialize)]
        struct Case {
            themes: Vec<String>,
            fonts: Vec<String>,
            prefix: String,
            raw_request: String,
            request: String,
            suffix: String,
        }
        let cases: Vec<Case> = serde_json::from_str(include_str!("../tests/fixtures/prompt.json")).unwrap();
        for case in cases {
            let lists = Lists {
                themes: case.themes,
                fonts: case.fonts,
            };
            assert_eq!(prefix(&lists), case.prefix);
            assert_eq!(request(&case.raw_request), case.request);
            assert_eq!(SUFFIX, case.suffix);
        }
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

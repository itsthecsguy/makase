//! What the model may say back when it makes no change: a question about a
//! missing detail, or the reason a request is outside what Makase does.
//!
//! Both are fixed lists, and the grammar offers nothing else. Left free, a
//! small model blends two questions into one, such as a brightness "from 9
//! to 20". `train/spec.py` is held to these lists through `makase policy`.

pub const QUESTIONS: &[&str] = &[
    "What would you like to change?",
    "Which theme?",
    "Which font?",
    "Which side: top, bottom, left or right?",
    "Opaque, glassy or none?",
    "Sharp, rounded or theme?",
    "Opaque, transparent or glassy?",
    "Dwindle, scrolling or floating?",
    "What size, from 9 to 20?",
    "What brightness, from 1% to 100%?",
    "Up, down or mute?",
    "Which browser?",
    "Which terminal?",
    "Which editor?",
    "Which keys?",
    "What should it open?",
    "What should it do?",
    "In how many minutes?",
    "Restart what: Wi-Fi, Bluetooth, audio, the shell or the computer?",
    "Which color?",
    "Which keyboard layout?",
    "Escape, Ctrl, Super or Backspace?",
    "After how long?",
    "Which image?",
    "12-hour, 24-hour, with seconds or with the date?",
    "Faster or slower?",
    "Which app?",
];

pub const REASONS: &[&str] = &[
    "Makase does not open apps or files.",
    "Makase does not run commands or touch files.",
    "Makase only changes desktop settings.",
    "Makase cannot bind that.",
    "Makase has no command for that.",
    "Makase makes up to three changes at a time.",
    "That theme is not installed.",
    "That font is not installed.",
];

/// The reason as the user gets to read it. The model was taught two of them
/// before Makase could open things and move windows.
pub fn told(reason: &str) -> &str {
    match reason {
        "Makase does not open apps or files." => "Makase opens apps, sites and folders by their names, and it found none in that.",
        "Makase only changes desktop settings." => "Makase changes the desktop, opens things and moves windows. It has nothing for that.",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_reason_denies_what_makase_can_do() {
        for reason in REASONS {
            let told = told(reason);
            assert!(!told.contains("not open apps") && !told.contains("only changes"), "{told}");
        }
        assert_eq!(told("That font is not installed."), "That font is not installed.");
    }

    #[test]
    fn every_line_is_plain_json_text() {
        for text in QUESTIONS.iter().chain(REASONS) {
            assert_eq!(serde_json::to_string(text).unwrap(), format!("\"{text}\""), "{text}");
        }
    }
}

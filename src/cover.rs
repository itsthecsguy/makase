//! Whether a plan does all that a request says, and nothing the other way.

use crate::action::Action;
use crate::cards::Card;

/// The things a request can be about, each with the words for it. The cards
/// use these names.
pub const THINGS: &[(&str, &[&str])] = &[
    ("window", &[]),
    ("workspace", &[]),
    ("monitor", &[]),
    ("screen", &[]),
    ("bar", &[]),
    ("dock", &[]),
    ("gaps", &[]),
    ("corners", &[]),
    ("animation", &[]),
    ("theme", &[]),
    ("wallpaper", &[]),
    ("font", &[]),
    ("text", &[]),
    ("cursor", &[]),
    ("nightlight", &[]),
    ("brightness", &[]),
    ("keylight", &[]),
    ("sound", &[]),
    ("microphone", &[]),
    ("output", &[]),
    ("music", &[]),
    ("wifi", &[]),
    ("bluetooth", &[]),
    ("vpn", &[]),
    ("touchpad", &[]),
    ("touchscreen", &[]),
    ("power", &[]),
    ("battery", &[]),
    ("lock", &[]),
    ("sleep", &[]),
    ("computer", &[]),
    ("screenshot", &[]),
    ("recording", &[]),
    ("notification", &[]),
    ("quiet", &[]),
    ("reminder", &[]),
    ("clipboard", &[]),
    ("emoji", &[]),
    ("app", &[]),
    ("site", &[]),
    ("folder", &[]),
    ("file", &[]),
    ("search", &[]),
    ("settings", &[]),
    ("keys", &[]),
    ("dictation", &[]),
    ("trash", &[]),
    ("weather", &[]),
    ("disk", &[]),
    ("memory", &[]),
    ("graphics", &[]),
    ("address", &[]),
    ("password", &[]),
    ("time", &[]),
    ("song", &[]),
    ("calendar", &[]),
    ("color", &[]),
    ("screensaver", &[]),
];

/// What a request says and a plan does not do.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Left {
    /// Names from `THINGS`.
    pub things: Vec<String>,
    /// Words for the other way, such as "off" when the plan turns something on.
    pub ways: Vec<String>,
    pub numbers: Vec<String>,
    /// It says what not to do.
    pub not: bool,
    /// It names a time or a condition.
    pub when: bool,
}

impl Left {
    pub fn is_empty(&self) -> bool {
        *self == Left::default()
    }
}

/// What the request says and these actions do not do.
pub fn left_over(_request: &str, _actions: &[Action]) -> Left {
    Left::default()
}

/// True if the request speaks of another thing or the other way than the card.
pub fn against(_request: &str, _card: &Card) -> bool {
    false
}

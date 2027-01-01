//! Looks that depend on what this desktop has: a dark theme, a light one, a
//! step of text size.

use crate::action::Action;
use crate::cards::Here;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Dark,
    Light,
    AnyTheme,
    TextBigger,
    TextSmaller,
}

/// The actions here, or why not.
pub fn resolve(_pick: Pick, _here: &Here) -> Result<Vec<Action>, String> {
    Err("not built yet".into())
}

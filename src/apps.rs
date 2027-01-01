//! The apps, sites and folders of this desktop, and how to open them.

use crate::cards;
use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::WindowId;
use crate::journal::Back;
use crate::system::{Paths, System};
use serde_json::Value;

const NOT_YET: &str = "not built yet";

/// An app with a desktop file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// `firefox.desktop`.
    pub id: String,
    pub name: String,
    pub exec: String,
    /// The class of its windows, when the file says so.
    pub class: Option<String>,
    /// The address, for a web app.
    pub web: Option<String>,
    /// The file is in the user's own folder.
    pub own: bool,
}

/// The apps of this desktop, as they were when they were read.
#[derive(Debug, Clone, Default)]
pub struct Shelf {
    apps: Vec<App>,
}

impl Shelf {
    pub fn empty() -> Shelf {
        Shelf::default()
    }

    /// A shelf for a test.
    #[cfg(test)]
    pub fn of(apps: Vec<App>) -> Shelf {
        Shelf { apps }
    }

    pub fn read(_paths: &Paths) -> Shelf {
        Shelf::empty()
    }

    /// True if a folder of desktop files changed since.
    pub fn is_old(&self, _paths: &Paths) -> bool {
        false
    }

    pub fn all(&self) -> &[App] {
        &self.apps
    }

    /// The apps a name can mean. Empty for none.
    pub fn named(&self, words: &[&str]) -> Vec<&App> {
        let name = words.join(" ").to_lowercase();
        self.apps.iter().filter(|app| app.name.to_lowercase() == name).collect()
    }
}

/// The site a name stands for, such as `youtube`.
pub fn site_named(_words: &[&str], _shelf: &Shelf) -> Option<cards::Value> {
    None
}

/// An address that was typed out.
pub fn address(_word: &str) -> Option<cards::Value> {
    None
}

/// A folder of the user's, such as `downloads`.
pub fn folder_named(_words: &[&str]) -> Option<cards::Value> {
    None
}

/// `makase focus-new <class> <addresses there before, with commas>`. Gives the
/// keyboard to a window that is about to open, once the box is gone.
pub fn focus_new(_args: &[String], _sys: &dyn System) -> Result<(), String> {
    Err(NOT_YET.into())
}

pub fn plan(_deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Planned, String> {
    Err(NOT_YET.into())
}

pub fn way_back(_deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Back, String> {
    Err(NOT_YET.into())
}

pub fn run(_deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Done, String> {
    Err(NOT_YET.into())
}

pub fn back(_what: &str, _on: Option<&WindowId>, _was: &Value, _sys: &dyn System, _paths: &Paths) -> Result<(), String> {
    Err(NOT_YET.into())
}

pub fn tell(_deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Told, String> {
    Err(NOT_YET.into())
}

//! Changes one window, and goes from workspace to workspace.

use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::WindowId;
use crate::journal::Back;
use crate::system::{Paths, System};
use serde_json::Value;

const NOT_YET: &str = "not built yet";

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

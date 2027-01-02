//! Changes one window, and goes from workspace to workspace.
//!
//! The window is the one in use, also while the box is open. A plan holds its
//! address, process and class, and everything after that looks for all three.
//! Hyprland runs the lines of Lua that are written here. Nothing goes into
//! them but a checked address, numbers and the checked name of a screen or a
//! hidden workspace. What an app calls itself or its window is only shown.
//!
//! Hyprland says `ok` to calls that do nothing, so each change is read back.

use crate::apps;
use crate::cards::Card;
use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::{self, Monitor, Window, WindowId, GONE, MINIMIZED};
use crate::journal::Back;
use crate::system::{Paths, System};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

mod group;

const NO_WINDOW: &str = "There is no window to change.";
const NO_EMPTY: &str = "Every workspace has a window on it.";
const LAST: &str = "This is the last workspace.";
const FIRST: &str = "This is the first workspace.";
const NO_PLACE: &str = "the journal does not say where the window was";
const UNCHANGED: &str = "Hyprland said yes, and the window did not change.";
/// Workspaces on each screen. The second screen starts at 11.
const PER_SCREEN: i64 = 10;
/// How much bigger or smaller a window gets, as with Omarchy's keys.
const STEP: i64 = 100;
/// As see-through as Omarchy's glassy windows.
const GLASS: f64 = 0.75;
/// Two places or sizes this close are the same one, in pixels.
const CLOSE_BY: i64 = 2;

/// The cards about a window of an app that is named, and what each of them does
/// to it. "Move Spotify to workspace 5" is "move this window" with another window.
const OF_APPS: &[(&str, &str)] = &[
    ("app.to_ws", "window.to_ws"),
    ("app.to_next", "window.to_next"),
    ("app.to_prev", "window.to_prev"),
    ("app.to_empty", "window.to_empty"),
    ("app.to_screen", "window.to_screen"),
    ("app.to_side", "window.to_side"),
    ("app.here", "window.here"),
    ("app.min", "window.min"),
    ("app.full", "window.full"),
    ("app.max", "window.max"),
    ("app.float", "window.float"),
    ("app.pin", "window.pin"),
    ("app.unpin", "window.unpin"),
    ("app.center", "window.center"),
    ("app.bigger", "window.bigger"),
    ("app.smaller", "window.smaller"),
    ("app.wider", "window.wider"),
    ("app.narrower", "window.narrower"),
    ("app.left", "window.left"),
    ("app.right", "window.right"),
];

/// The cards about the window on one side of the workspace, and the card that does
/// the same to the one in use.
const OF_SIDES: &[(&str, &str)] = &[
    ("side.close", "window.close"),
    ("side.full", "window.full"),
    ("side.min", "window.min"),
    ("side.bigger", "window.bigger"),
    ("side.smaller", "window.smaller"),
    ("side.wider", "window.wider"),
    ("side.narrower", "window.narrower"),
    ("side.to_ws", "window.to_ws"),
    ("side.to_screen", "window.to_screen"),
];

/// The cards with a number of pixels in them, and the card that goes the same way by
/// a step.
const BY_PIXELS: &[(&str, &str)] = &[
    ("window.bigger_by", "window.bigger"),
    ("window.smaller_by", "window.smaller"),
    ("window.wider_by", "window.wider"),
    ("window.narrower_by", "window.narrower"),
    ("window.taller_by", "window.taller"),
    ("window.shorter_by", "window.shorter"),
];

/// What a deed does, whichever window it is about.
fn act(deed: &Deed) -> &'static str {
    OF_APPS
        .iter()
        .chain(OF_SIDES)
        .chain(BY_PIXELS)
        .find(|(card, _)| *card == deed.card.id)
        .map_or(deed.card.id, |(_, act)| act)
}

/// The side of the window a deed is about.
fn side_of<'a>(deed: &Deed<'a>) -> Option<&'a str> {
    let is_of_side = OF_SIDES.iter().any(|(card, _)| *card == deed.card.id);
    is_of_side.then(|| deed.with.first().map(String::as_str)).flatten()
}

/// The file of the app whose window a deed is about. `None` for the one in use.
fn app_of<'a>(deed: &Deed<'a>) -> Option<&'a str> {
    is_of_app(deed.card).then(|| deed.with.first().map(String::as_str)).flatten()
}

fn is_of_app(card: &Card) -> bool {
    OF_APPS.iter().any(|(of_app, _)| *of_app == card.id)
}

pub fn plan(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Planned, String> {
    let planned = Planned {
        says: deed.with.to_vec(),
        ..Default::default()
    };
    if goes_somewhere(deed) {
        return Ok(match route(deed, &spot(sys)?, sys, paths)? {
            Route::Stay(why) => Planned { already: Some(why), ..planned },
            Route::Go { lua, .. } => Planned { detail: lua, ..planned },
        });
    }
    if deed.card.id == SCRATCH {
        return Ok(Planned {
            detail: TOGGLE_SCRATCH.into(),
            ..planned
        });
    }
    if leads_to_a_window(deed) {
        let says = deed.with.iter().map(|text| words_of_title(text)).collect();
        let planned = Planned { says, ..planned };
        return Ok(match other_window(deed, sys)? {
            Ok(window) => Planned {
                detail: focus("window", &hypr::at(&window.id)?),
                about: Some(window.shown()),
                on: Some(window.id),
                ..planned
            },
            Err(why) => Planned { already: Some(why), ..planned },
        });
    }
    if deed.card.id == CLEAR {
        let windows = all_here(sys)?;
        if windows.is_empty() {
            return Ok(Planned {
                already: Some("No window is open on this workspace.".into()),
                ..planned
            });
        }
        let lines: Result<Vec<String>, String> = windows.iter().map(|window| lua("close", "", &window.id)).collect();
        return Ok(Planned {
            detail: lines?.join("\n"),
            about: Some(names_of(&windows)),
            ..planned
        });
    }
    if deed.card.id == RESTORE_ALL {
        let windows = minimized(sys)?;
        if windows.is_empty() {
            return Ok(Planned {
                already: Some("No window is minimized.".into()),
                ..planned
            });
        }
        let lines: Result<Vec<String>, String> = windows.iter().map(|window| Ok(out_of_the_dock(window, sys)?.lua)).collect();
        return Ok(Planned {
            detail: lines?.join("\n"),
            about: Some(names_of(&windows)),
            ..planned
        });
    }
    let name = match app_of(deed) {
        Some(app) => match apps::name_here(app, paths) {
            Ok(name) => Some(name),
            Err((name, why)) => {
                let says = says(deed, Some(&name));
                return Ok(Planned {
                    says,
                    already: Some(why),
                    ..planned
                });
            }
        },
        None => None,
    };
    let planned = Planned {
        says: says(deed, name.as_deref()),
        ..planned
    };
    let window = match find(deed, sys, paths)? {
        Ok(window) => window,
        Err(why) => return Ok(Planned { already: Some(why), ..planned }),
    };
    let already = nothing_to_do(deed, &window, sys, paths)?.map(|why| about_it(why, deed, name.as_deref()));
    let detail = if already.is_some() { String::new() } else { detail(deed, &window, sys, paths)? };
    let named = group::named(deed, &window).or_else(|| named(deed, &window));
    Ok(Planned {
        detail,
        named: named.filter(|_| already.is_none()),
        about: Some(window.shown()),
        on: Some(window.id),
        already,
        ..planned
    })
}

/// The card that floats or tiles a window, whichever it is not, says which.
fn named(deed: &Deed, window: &Window) -> Option<(String, String)> {
    let (title, done) = match deed.card.id {
        "window.float_flip" if window.floating => ("Tile this window", "The window is tiled."),
        "window.float_flip" => ("Let this window float", "The window floats."),
        _ => return None,
    };
    Some((title.into(), done.into()))
}

/// "This window is on workspace 5 already" is about the app that was named, or about
/// the window beside this one.
fn about_it(why: String, deed: &Deed, name: Option<&str>) -> String {
    match name {
        Some(name) => why.replacen("This window", name, 1),
        None if side_of(deed).is_some() => why.replacen("This window", "That window", 1),
        None => why,
    }
}

/// What the values of a deed are called. The first one of a card about an app is
/// its file.
fn says(deed: &Deed, name: Option<&str>) -> Vec<String> {
    let mut says = deed.with.to_vec();
    if let (Some(first), Some(name)) = (says.first_mut(), name) {
        *first = name.into();
    }
    says
}

pub fn way_back(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Back, String> {
    if goes_somewhere(deed) {
        let here = spot(sys)?;
        // One with a name of its own instead of a number cannot be gone back to.
        return Ok(if here.workspace > 0 { back_as("at", None, json!(here)) } else { Back::None });
    }
    if deed.card.id == SCRATCH {
        return Ok(back_as("scratch", None, json!({ "shown": shows_scratch(sys)? })));
    }
    if leads_to_a_window(deed) {
        return apps::way_back_from(&other_window(deed, sys)??, sys);
    }
    if deed.card.id == CLEAR {
        return Ok(Back::None);
    }
    if deed.card.id == RESTORE_ALL {
        let ids: Vec<WindowId> = minimized(sys)?.into_iter().map(|window| window.id).collect();
        return Ok(back_as("hide", None, json!({ "windows": ids })));
    }
    let window = find(deed, sys, paths)??;
    if group::changes(deed.card.id) {
        return group::way_back(deed, &window, sys);
    }
    if deed.card.id == SAVE_WIDTH {
        let file = width_file(&window, paths)?;
        let before = std::fs::read_to_string(file).ok().and_then(|text| width_in(&text));
        return Ok(back_as("width", Some(window.id.clone()), json!({ "workspace": window.workspace, "saved": before })));
    }
    if turns_the_split(deed) {
        return Ok(back_as("split", Some(window.id.clone()), json!({ "full": window.full })));
    }
    let was = was(act(deed), &window, sys)?;
    Ok(was.map_or(Back::None, |was| back_of(deed, &window, &was)))
}

pub fn run(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    if goes_somewhere(deed) {
        return go(deed, sys, paths);
    }
    if deed.card.id == SCRATCH {
        return show_scratch(!shows_scratch(sys)?, sys).map(|()| Done::default());
    }
    if leads_to_a_window(deed) {
        apps::go(&other_window(deed, sys)??, sys)?;
        return Ok(Done { opened: true, ..Done::default() });
    }
    if deed.card.id == CLEAR {
        return clear(sys);
    }
    if deed.card.id == RESTORE_ALL {
        let windows = minimized(sys)?;
        if windows.is_empty() {
            return Err("No window is minimized.".into());
        }
        windows.iter().try_for_each(|window| make(&out_of_the_dock(window, sys)?, &window.id, sys))?;
        return Ok(Done::default());
    }
    let window = find(deed, sys, paths)??;
    if let Some(why) = nothing_to_do(deed, &window, sys, paths)? {
        let name = app_of(deed).and_then(|app| apps::name_here(app, paths).ok());
        return Ok(Done {
            note: Some(about_it(why, deed, name.as_deref())),
            ..Default::default()
        });
    }
    if group::changes(deed.card.id) {
        return group::run(deed, &window, sys).map(|()| Done::default());
    }
    if deed.card.id == SAVE_WIDTH {
        return save_width(&window, sys, paths).map(|()| Done::default());
    }
    let mut way = was(act(deed), &window, sys)?;
    let changed = clear_the_way(deed, &window, sys).and_then(|()| {
        let window = again(&window.id, sys)?;
        if let Some(way) = &mut way {
            // Only now does a window that was full screen tell its own place.
            if let Some(seen) = was(act(deed), &window, sys)? {
                (way.at, way.size) = (seen.at, seen.size);
            }
        }
        change(deed, &window, sys, paths)
    });
    let swapped = swaps(act(deed));
    match changed {
        Ok(other) => Ok(Done {
            // `way_back` could not know this yet.
            back: way.filter(|_| swapped || window.full > 0).map(|way| back_of(deed, &window, &Was { other, ..way })),
            note: short_of(deed, &window, sys, paths)?,
            ..Default::default()
        }),
        Err(why) => {
            // Half a change, such as a window that floats and could not be
            // pinned, is in no journal. It goes back here.
            if let Some(way) = way {
                let _ = put_back(&window.id, &way, swapped, sys);
            } else if window.full > 0 && turns_the_split(deed) {
                let _ = fill(&window.id, window.full).and_then(|turn| make(&turn, &window.id, sys));
            }
            Err(why)
        }
    }
}

fn back_of(deed: &Deed, window: &Window, was: &Was) -> Back {
    back_as(if swaps(act(deed)) { "swap" } else { "was" }, Some(window.id.clone()), json!(was))
}

fn back_as(what: &str, on: Option<WindowId>, was: Value) -> Back {
    Back::Deed {
        owner: crate::cards::Owner::Window.name().into(),
        what: what.into(),
        on,
        was,
    }
}

/// What `back` can take back.
pub fn knows(what: &str) -> bool {
    matches!(what, "at" | "was" | "swap" | "split" | "scratch" | "width" | "hide" | "tabs_in" | "tabs_out")
}

pub fn back(what: &str, on: Option<&WindowId>, was: &Value, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    const UNREADABLE: &str = "the journal does not say how it was";
    match (what, on) {
        ("tabs_in" | "tabs_out", Some(id)) => group::back(what, id, was, sys),
        ("width", Some(id)) => {
            let window = Window {
                workspace: was["workspace"].as_i64().ok_or(UNREADABLE)?,
                ..again(id, sys)?
            };
            let file = width_file(&window, paths)?;
            match was["saved"].as_i64() {
                Some(width) => std::fs::write(file, format!("{width}\n")),
                None => std::fs::remove_file(file),
            }
            .map_err(|why| format!("could not put the saved width back: {why}"))
        }
        ("hide", _) => {
            let ids: Vec<WindowId> = serde_json::from_value(was["windows"].clone()).map_err(|_| UNREADABLE)?;
            for id in &ids {
                // One that closed since stays closed.
                if hypr::again(id, sys)?.is_some_and(|window| !window.is_minimized()) {
                    let to = format!("workspace=\"{MINIMIZED}\",follow=false,");
                    make(&turn("move", &to, id, |now| now.workspace_name == MINIMIZED)?, id, sys)?;
                }
            }
            Ok(())
        }
        ("at", _) => go_back(&serde_json::from_value(was.clone()).map_err(|_| UNREADABLE)?, sys),
        ("was" | "swap", Some(id)) => {
            let was: Was = serde_json::from_value(was.clone()).map_err(|_| UNREADABLE)?;
            if was == Was::default() {
                return Err(UNREADABLE.into());
            }
            put_back(id, &was, what == "swap", sys)
        }
        ("scratch", _) => show_scratch(was["shown"].as_bool().ok_or(UNREADABLE)?, sys),
        ("split", Some(id)) => {
            turn_split(id, sys)?;
            match was["full"].as_u64() {
                Some(full @ (1 | 2)) => make(&fill(id, full as u8)?, id, sys),
                _ => Ok(()),
            }
        }
        _ => Err("this Makase does not know how to take that back".into()),
    }
}

pub fn tell(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Told, String> {
    /// How many windows an answer names.
    const MOST: usize = 12;
    let here = spot(sys)?;
    let of_this = |workspace: i64| Some(workspace - block(&here, paths)).filter(|n| (1..=PER_SCREEN).contains(n));
    let lines = |windows: &[Window], place: &dyn Fn(&Window) -> String| {
        let mut lines: Vec<String> = windows.iter().take(MOST).map(|window| format!("{}{}", window.shown(), place(window))).collect();
        if windows.len() > MOST {
            lines.push(format!("and {} more", windows.len() - MOST));
        }
        lines.join("\n")
    };
    let text = match deed.card.id {
        "ws.which" => match of_this(here.workspace) {
            Some(n) => format!("You are on workspace {n}."),
            None => "This workspace is none of the ten on this screen.".into(),
        },
        "ws.what" => {
            let n = number(deed)?;
            let mut windows = hypr::windows(sys)?;
            windows.retain(|window| of_this(window.workspace) == Some(n));
            match windows.len() {
                0 => format!("Workspace {n} is empty."),
                _ => format!("On workspace {n}:\n{}", lines(&windows, &|_| String::new())),
            }
        }
        "window.list" => {
            let windows = hypr::windows(sys)?;
            let place = |window: &Window| match of_this(window.workspace) {
                _ if window.is_minimized() => ", minimized".to_string(),
                Some(n) => format!(", workspace {n}"),
                None => format!(", workspace {}", window.workspace_name),
            };
            match windows.len() {
                0 => "No window is open.".into(),
                _ => format!("Open now:\n{}", lines(&windows, &place)),
            }
        }
        "window.this" => hypr::active(sys)?.map_or("You are in no window.".into(), |window| format!("You are in this window:\n{}", window.shown())),
        "window.group" => {
            let keys = crate::desk::keys(sys, paths).and_then(|listing| crate::state::known_keys("group windows", &listing));
            let keys = keys.map_or(String::new(), |keys| format!(" There is a key for it too. {keys}"));
            format!("To make tabs of the windows here, type: group the windows here.{keys}")
        }
        "window.minimized" => {
            let windows = minimized(sys)?;
            match windows.len() {
                0 => "No window is minimized.".into(),
                _ => format!("Minimized now:\n{}", lines(&windows, &|_| String::new())),
            }
        }
        "window.size" | "window.is_full" | "window.is_float" | "window.is_tab" => match hypr::active(sys)? {
            None => "You are in no window.".into(),
            Some(window) if deed.card.id == "window.is_tab" => group::told(&window, sys)?,
            Some(window) => how_it_is(deed.card.id, &window),
        },
        "window.corner" => "Makase cannot put a window in a corner. It can let a window float, put it in the center, keep it on top, or move it to the left or right.".into(),
        card => return Err(format!("`{card}` is no question about windows")),
    };
    // Titles can hold anything, and nobody needs to keep them.
    Ok(Told {
        text,
        secret: !["ws.which", "window.group", "window.corner", "window.size", "window.is_full", "window.is_float"].contains(&deed.card.id),
    })
}

/// How large the window in use is, and how it stands on the screen.
fn how_it_is(card: &str, window: &Window) -> String {
    let [width, height] = window.size;
    match card {
        "window.size" => format!("This window is {width} pixels wide and {height} pixels high."),
        "window.is_full" => match (window.full, window.told_full) {
            (2, _) => "Yes, this window is full screen.",
            (1, _) => "This window is maximized. It fills the screen beside the bar.",
            (_, 2) => "No, this window is in its tile. The app was told that it is full screen.",
            _ => "No, this window is not full screen.",
        }
        .into(),
        _ => match (window.floating, window.pinned) {
            (true, true) => "Yes, this window floats, and it stays on top on every workspace.",
            (true, false) => "Yes, this window floats.",
            _ => "No, this window is tiled.",
        }
        .into(),
    }
}

/// The window of a deed, or why there is none.
fn find(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Result<Window, String>, String> {
    if let (None, Some(app)) = (deed.on, app_of(deed)) {
        return apps::window_of(app, sys, paths);
    }
    if let (None, Some(side)) = (deed.on, side_of(deed)) {
        return at_side(side, sys);
    }
    let restores = act(deed) == "window.restore";
    let found = match deed.on {
        Some(id) => return Ok(hypr::again(id, sys)?.ok_or(GONE.into())),
        // It is on every workspace, and another one may be in use.
        None if act(deed) == "window.unpop" => {
            let here = hypr::active(sys)?;
            let is_out = |window: &Window| window.pinned || window.is_popped();
            match here {
                Some(here) if !is_out(&here) => Some(hypr::windows(sys)?.into_iter().find(is_out).unwrap_or(here)),
                here => here,
            }
        }
        // The one used last of those.
        None if restores => hypr::windows(sys)?.into_iter().find(|window| window.workspace_name == MINIMIZED),
        None => hypr::active(sys)?,
    };
    Ok(found.ok_or(if restores { "No window is minimized." } else { NO_WINDOW }.into()))
}

/// Brings back every minimized window, each to the workspace it came from.
const RESTORE_ALL: &str = "all.restore";

fn minimized(sys: &dyn System) -> Result<Vec<Window>, String> {
    Ok(hypr::windows(sys)?.into_iter().filter(Window::is_minimized).collect())
}

fn out_of_the_dock(window: &Window, sys: &dyn System) -> Result<Turn, String> {
    let to = window.came_from().map_or_else(|| hypr::workspace(sys), Ok)?;
    turn("move", &format!("workspace=\"{to}\",follow=false,"), &window.id, move |now| now.workspace == to)
}

/// Closes every window of the workspace in use.
const CLEAR: &str = "here.close";

fn all_here(sys: &dyn System) -> Result<Vec<Window>, String> {
    let here = spot(sys)?.workspace;
    let mut windows = hypr::windows(sys)?;
    windows.retain(|window| window.workspace == here);
    Ok(windows)
}

/// How many windows these are and of which programs: "3 windows: firefox, foot".
fn names_of(windows: &[Window]) -> String {
    let mut programs: Vec<String> = windows.iter().map(program).collect();
    programs.sort();
    programs.dedup();
    let count = if windows.len() == 1 { "1 window".into() } else { format!("{} windows", windows.len()) };
    format!("{count}: {}", programs.join(", "))
}

/// A window that asks whether to save something stays, and the others go.
fn clear(sys: &dyn System) -> Result<Done, String> {
    let windows = all_here(sys)?;
    for window in &windows {
        hypr::tell(&lua("close", "", &window.id)?, sys)?;
    }
    let mut left = 0;
    for window in &windows {
        left += usize::from(!is_gone(&window.id, sys)?);
    }
    match left {
        0 => Ok(Done::default()),
        _ if left == windows.len() => Err("The windows are still open. They may be asking you something.".into()),
        1 => Ok(Done {
            note: Some("One window is still open. It may be asking you something.".into()),
            ..Done::default()
        }),
        _ => Ok(Done {
            note: Some(format!("{left} windows are still open. They may be asking you something.")),
            ..Done::default()
        }),
    }
}

/// The one window that is farthest to a side of the workspace in use. Where two
/// are as far, nobody can tell which one is meant.
fn at_side(side: &str, sys: &dyn System) -> Result<Result<Window, String>, String> {
    let mut here = all_here(sys)?;
    here.retain(|window| !window.hidden);
    if here.len() < 2 {
        return Ok(Err(if here.is_empty() { NO_WINDOW } else { "There is only one window here." }.into()));
    }
    let tiled: Vec<&Window> = here.iter().filter(|window| !window.floating).collect();
    let all = if tiled.len() > 1 { tiled } else { here.iter().collect() };
    let edge = |window: &Window| match side {
        "left" => window.at[0],
        "top" => window.at[1],
        "right" => -(window.at[0] + window.size[0]),
        _ => -(window.at[1] + window.size[1]),
    };
    let far = all.iter().map(|window| edge(window)).min().unwrap_or_default();
    let found: Vec<&&Window> = all.iter().filter(|window| edge(window) - far <= CLOSE_BY).collect();
    let place = match side {
        "left" | "right" => format!("on the {side}"),
        _ => format!("at the {side}"),
    };
    Ok(match found[..] {
        [window] => Ok((*window).clone()),
        _ => Err(format!("There is not one window alone {place} here.")),
    })
}

/// True if the window is at this edge of its screen, and no screen goes on there.
fn is_at_edge(card: &str, window: &Window, sys: &dyn System) -> Result<bool, String> {
    let (axis, before) = (axis_of_side(card), ["window.left", "window.up"].contains(&card));
    let screens = hypr::monitors(sys)?;
    let Some(here) = screens.iter().find(|screen| screen.id == window.monitor) else {
        return Ok(false);
    };
    let goes_on = |screen: &Monitor| if before { screen.at[axis] < here.at[axis] } else { screen.at[axis] > here.at[axis] };
    let is_past = |other: &Window| {
        if before {
            other.at[axis] + other.size[axis] <= window.at[axis]
        } else {
            other.at[axis] >= window.at[axis] + window.size[axis]
        }
    };
    Ok(!screens.iter().any(goes_on) && !beside(window, sys)?.iter().any(is_past))
}

/// The number in `with`. It may come from a saved plan, so it is checked again.
fn number(deed: &Deed) -> Result<i64, String> {
    let number = deed.with.last().and_then(|n| n.parse().ok()).filter(|n| (1..=PER_SCREEN).contains(n));
    number.ok_or(format!("Workspaces go from 1 to {PER_SCREEN}."))
}

/// The workspace before the first one of the screen in use, so its third one is
/// this and 3. Omarchy notes which screen has which ten. A workspace from an
/// unplugged screen may be shown here too, and it is not one of them.
fn block(here: &Spot, paths: &Paths) -> i64 {
    let noted = std::fs::read_to_string(paths.omarchy_state.join("monitors/workspaces")).unwrap_or_default();
    let of_this = |line: &str| {
        let mut parts = line.split('\t');
        let block = parts.next()?.parse::<i64>().ok().filter(|block| (0..1000).contains(block))?;
        (parts.next()? == here.screen).then_some(block)
    };
    let block = noted.lines().find_map(of_this);
    // Without the note the workspace it shows is taken for one of its own.
    block.unwrap_or((here.workspace.max(1) - 1) / PER_SCREEN) * PER_SCREEN
}

/// The workspace a window should go to: its number on the screen in use, and the
/// one it is for Hyprland. The inner error says why there is none.
fn meant(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Result<Target, String>, String> {
    let here = spot(sys)?;
    let block = block(&here, paths);
    let number = match act(deed) {
        "window.to_empty" => {
            let used: Vec<i64> = hypr::windows(sys)?.iter().map(|window| window.workspace).collect();
            match (1..=PER_SCREEN).find(|n| !used.contains(&(block + n)) && block + n != here.workspace) {
                Some(n) => n,
                None => return Ok(Err(NO_EMPTY.into())),
            }
        }
        act @ ("window.to_next" | "window.to_prev") => {
            let next = act == "window.to_next";
            match here.workspace - block + if next { 1 } else { -1 } {
                n if (1..=PER_SCREEN).contains(&n) => n,
                _ => return Ok(Err(if next { LAST } else { FIRST }.into())),
            }
        }
        _ => number(deed)?,
    };
    Ok(Ok(Target {
        workspace: block + number,
        number,
    }))
}

/// True for a name that can stand in a line of Lua as it is.
fn is_plain(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
}

/// What Hyprland tells that `hypr` has no reader for.
fn ask(request: &str, sys: &dyn System) -> Result<Value, String> {
    let said = sys.hypr(request).map_err(|why| format!("Hyprland did not answer: {why}"))?;
    serde_json::from_str(&said).map_err(|_| format!("Hyprland did not answer `{request}` as expected"))
}

// One window.

/// Says why there is nothing to run, if there is not.
fn nothing_to_do(deed: &Deed, window: &Window, sys: &dyn System, paths: &Paths) -> Result<Option<String>, String> {
    let flat = window.full == 0;
    let hidden = window.workspace <= 0;
    if group::changes(deed.card.id) {
        return group::nothing_to_do(deed, window, sys);
    }
    if WIDTHS.contains(&deed.card.id) {
        return no_new_size(deed, window, sys, paths);
    }
    let why = match act(deed) {
        "window.full" if window.full == 2 => "This window is full screen already.",
        "window.unfull" if flat => "This window is not full screen.",
        "window.max" if window.full == 1 => "This window fills the screen already.",
        "window.kill" if window.id.pid == 0 => "Hyprland does not say which program this window belongs to.",
        "window.min" if window.workspace_name == MINIMIZED => "This window is minimized already.",
        "window.min" if hidden => "This window is on a hidden workspace. It cannot be minimized from there.",
        "window.min" => match stays_open(window, sys, paths) {
            Some(why) => why,
            None => return Ok(None),
        },
        "window.restore" if window.workspace_name != MINIMIZED => "This window is not minimized.",
        "window.float" if flat && window.floating => "This window floats already.",
        "window.tile" if flat && !window.floating => "This window is tiled already.",
        "window.pin" if flat && window.pinned => "This window stays on top already.",
        "window.unpin" if !window.pinned => "This window is not kept on top.",
        "window.pop" if flat && window.pinned => "This window is popped out already.",
        "window.unpop" if !window.pinned && !window.is_popped() => "No window is popped out.",
        "window.tiled_full" if flat && window.told_full == 2 => "The app in this window fills its tile as if it were full screen already.",
        "window.tiled_unfull" if window.told_full != 2 || !flat => "This app was not told to fill its tile.",
        "window.center" if flat && window.floating && is_centered(window, sys)? => "This window is in the center already.",
        "window.bigger" | "window.smaller" if !window.floating && beside(window, sys)?.is_empty() => "This is the only tiled window here, so it has all the room.",
        act @ ("window.wider" | "window.narrower" | "window.taller" | "window.shorter") if flat && !window.floating && !has_beside(window, axis_of(act), sys)? => match act {
            "window.wider" => "No window is beside this one, so it is as wide as it gets.",
            "window.narrower" => "No window is beside this one, so it cannot get narrower.",
            "window.taller" => "No window is above or below this one, so it is as tall as it gets.",
            _ => "No window is above or below this one, so it cannot get shorter.",
        },
        "window.even" | "window.split" | "window.beside" | "window.stacked" if window.floating => "This window floats. Only tiled windows share the room.",
        "window.even" | "window.split" | "window.beside" | "window.stacked" | "window.swap" if !window.floating && beside(window, sys)?.is_empty() => {
            "This is the only tiled window here."
        }
        "window.even" | "window.beside" | "window.stacked" if beside(window, sys)?.len() > 1 => "There are more than two windows here. Makase can only do that for two.",
        "window.even" if flat && lacks(window, sys)?[1].abs() <= 2 * CLOSE_BY => "The two windows have the same size already.",
        "window.beside" if flat && has_beside(window, 0, sys)? => {
            // It says which one is where, as the request may have named them.
            let mut both = beside(window, sys)?;
            both.push(window.clone());
            both.sort_by_key(|one| one.at[0]);
            let [left, right] = [both.first(), both.last()].map(|one| one.map(program).unwrap_or_default());
            return Ok(Some(format!("The windows are side by side already, {left} on the left and {right} on the right.")));
        }
        "window.stacked" if flat && has_beside(window, 1, sys)? => "The windows are one above the other already.",
        "window.swap" if !window.floating && beside(window, sys)?.len() > 1 => "There are more than two windows here. Say on which side the other one is.",
        "window.left" | "window.right" | "window.up" | "window.down" | "window.swap" if window.floating => "This window floats. Only tiled windows can be swapped.",
        "window.left" | "window.right" | "window.up" | "window.down" if beside(window, sys)?.is_empty() => "There is no other window here to swap with.",
        act @ ("window.left" | "window.right" | "window.up" | "window.down") if flat && has_beside(window, axis_of_side(act), sys)? && is_at_edge(act, window, sys)? => match act {
            "window.left" => "This window is on the left already.",
            "window.right" => "This window is on the right already.",
            "window.up" => "This window is at the top already.",
            _ => "This window is at the bottom already.",
        },
        "window.to_empty" if window.workspace > 0 && hypr::windows(sys)?.iter().filter(|other| other.workspace == window.workspace).count() == 1 => {
            "This window has its workspace to itself already."
        }
        "window.to_ws" | "window.to_empty" | "window.to_next" | "window.to_prev" => match meant(deed, sys, paths)? {
            Ok(to) if to.workspace == window.workspace => return Ok(Some(format!("This window is on workspace {} already.", to.number))),
            Ok(_) => return Ok(None),
            Err(why) => return Ok(Some(why)),
        },
        "window.here" if window.workspace == spot(sys)?.workspace => "This window is on this workspace already.",
        "window.to_scratch" if window.workspace_name == SCRATCHPAD => "This window is on the scratchpad already.",
        "window.to_screen" | "window.to_side" if hypr::monitors(sys)?.len() < 2 => "There is only one screen.",
        "window.to_side" => match screen_at(last(deed), window, sys)? {
            None => "There is no screen on that side.",
            Some(screen) if screen.id == window.monitor => "This window is on that screen already.",
            Some(_) => return Ok(None),
        },
        "window.glass" if opacity(&window.id, sys)?.iter().all(|now| *now < GLASS + 0.005) => "This window is see-through already.",
        "window.solid" if opacity(&window.id, sys)?.iter().all(|now| *now > 0.995) => "Hyprland draws this window solid already. What is see-through in it comes from the app.",
        _ => return Ok(None),
    };
    Ok(Some(why.into()))
}

/// Whether a change has come about.
type Check = Box<dyn Fn(&Window) -> bool>;

/// One line of Lua, and how to see that it worked.
struct Turn {
    lua: String,
    done: Check,
}

/// A line of Lua about one window. `args` ends with a comma or is empty.
fn lua(verb: &str, args: &str, id: &WindowId) -> Result<String, String> {
    Ok(format!("hl.dsp.window.{verb}({{{args}window=\"{}\"}})", hypr::at(id)?))
}

fn turn(verb: &str, args: &str, id: &WindowId, done: impl Fn(&Window) -> bool + 'static) -> Result<Turn, String> {
    Ok(Turn {
        lua: lua(verb, args, id)?,
        done: Box::new(done),
    })
}

/// Hyprland only leaves the kind of full screen it is told.
fn leave_full(window: &Window) -> Result<Turn, String> {
    let mode = if window.full == 1 { "maximized" } else { "fullscreen" };
    turn("fullscreen", &format!("mode=\"{mode}\",action=\"unset\","), &window.id, |now| now.full == 0)
}

fn fill(id: &WindowId, full: u8) -> Result<Turn, String> {
    let mode = if full == 1 { "maximized" } else { "fullscreen" };
    turn("fullscreen", &format!("mode=\"{mode}\",action=\"set\","), id, move |now| now.full == full)
}

/// Tells the app that it is full screen, or not, and leaves the window in its tile.
fn tell_full(id: &WindowId, on: bool) -> Result<Turn, String> {
    let told = if on { 2 } else { 0 };
    turn("fullscreen_state", &format!("internal=0,client={told},"), id, move |now| {
        now.full == 0 && now.told_full == told
    })
}

/// Omarchy marks a window it popped out with a tag.
fn mark_popped(id: &WindowId, on: bool) -> Result<Turn, String> {
    turn("tag", &format!("tag=\"{}pop\",", if on { '+' } else { '-' }), id, move |now| now.is_popped() == on)
}

fn float(id: &WindowId, on: bool) -> Result<Turn, String> {
    turn("float", &format!("action=\"{}\",", able(on)), id, move |now| now.floating == on)
}

fn pin(id: &WindowId, on: bool) -> Result<Turn, String> {
    turn("pin", &format!("action=\"{}\",", able(on)), id, move |now| now.pinned == on)
}

fn able(on: bool) -> &'static str {
    if on {
        "enable"
    } else {
        "disable"
    }
}

/// The side a card swaps with, as Hyprland names it.
fn direction(card: &str) -> Option<&'static str> {
    Some(match card {
        "window.left" => "l",
        "window.right" => "r",
        "window.up" => "u",
        "window.down" => "d",
        _ => return None,
    })
}

/// True if the window changes places with another tile.
fn swaps(card: &str) -> bool {
    direction(card).is_some() || card == "window.swap"
}

/// Which other window a card of `swaps` means, as `swap` takes it.
fn swap_partner(card: &str, window: &Window, sys: &dyn System) -> Result<Option<String>, String> {
    Ok(match direction(card) {
        Some(side) => Some(toward(side)),
        None if card == "window.swap" => match &beside(window, sys)?[..] {
            [other] => Some(target(&other.id)?),
            _ => return Err("There is no one window here to swap with.".into()),
        },
        None => None,
    })
}

fn target(other: &WindowId) -> Result<String, String> {
    Ok(format!("target=\"{}\",", hypr::at(other)?))
}

/// What has to go out of the way first. A full screen window cannot be pinned,
/// swapped or resized. A pinned one is on every workspace, and Hyprland says
/// `ok` and does not make it full screen.
fn first(card: &str, window: &Window) -> Result<Vec<Turn>, String> {
    let mut turns = Vec::new();
    let stays_full = matches!(
        card,
        "window.close" | "window.kill" | "window.full" | "window.max" | "window.unfull" | "window.restore" | "window.glass" | "window.solid"
    );
    if window.full > 0 && !stays_full {
        turns.push(leave_full(window)?);
    }
    if window.pinned
        && matches!(
            card,
            "window.full"
                | "window.max"
                | "window.min"
                | "window.to_ws"
                | "window.to_empty"
                | "window.to_next"
                | "window.to_prev"
                | "window.to_scratch"
                | "window.here"
                | "window.to_screen"
                | "window.to_side"
        )
    {
        turns.push(pin(&window.id, false)?);
    }
    Ok(turns)
}

/// The lines for a card after those of `first`. `min` is a command of Omarchy,
/// and is not here.
fn turns(deed: &Deed, window: &Window, sys: &dyn System, paths: &Paths) -> Result<Vec<Turn>, String> {
    let id = &window.id;
    let card = act(deed);
    if let Some(with) = swap_partner(card, window, sys)? {
        // `swap` looks at all windows to see what came of it.
        return Ok(vec![turn("swap", &with, id, |_| true)?]);
    }
    Ok(match card {
        // These two wait for the window to go.
        "window.close" => vec![turn("close", "", id, |_| false)?],
        "window.kill" => vec![turn("kill", "", id, |_| false)?],
        "window.full" => vec![fill(id, 2)?],
        "window.max" => vec![fill(id, 1)?],
        "window.unfull" => vec![leave_full(window)?],
        "window.float" => on_if(!window.floating, float(id, true)?),
        "window.tile" => on_if(window.floating, float(id, false)?),
        "window.pin" => {
            let mut turns = on_if(!window.floating, float(id, true)?);
            turns.extend(on_if(!window.pinned, pin(id, true)?));
            turns
        }
        "window.unpin" => vec![pin(id, false)?],
        // As Omarchy's own command does it, and never larger than the screen.
        "window.pop" => {
            let [_, room] = room_of(window, sys)?;
            let [width, height] = [0, 1].map(|axis| POPPED[axis].min((room[axis] * 0.9) as i64));
            let mut turns = on_if(!window.floating, float(id, true)?);
            turns.push(turn("resize", &format!("x={width},y={height},"), id, |_| true)?);
            turns.push(turn("center", "", id, |_| true)?);
            turns.extend(on_if(!window.pinned, pin(id, true)?));
            turns.push(turn("alter_zorder", "mode=\"top\",", id, |_| true)?);
            turns.push(mark_popped(id, true)?);
            turns
        }
        "window.unpop" => {
            let mut turns = on_if(window.pinned, pin(id, false)?);
            turns.extend(on_if(window.floating, float(id, false)?));
            turns.extend(on_if(window.is_popped(), mark_popped(id, false)?));
            turns
        }
        "window.float_flip" => vec![float(id, !window.floating)?],
        "window.tiled_full" => vec![tell_full(id, true)?],
        "window.tiled_unfull" => vec![tell_full(id, false)?],
        // A tiled window has its place from the layout, so it floats first. Where
        // the center is depends on the screen, so `change` looks itself.
        "window.center" => {
            let mut turns = on_if(!window.floating, float(id, true)?);
            turns.push(turn("center", "", id, |_| true)?);
            turns
        }
        "window.bigger" | "window.smaller" | "window.wider" | "window.narrower" | "window.taller" | "window.shorter" => vec![step(deed, window, sys)?],
        "window.even" => {
            let [axis, by] = lacks(window, sys)?;
            let by = if axis == 0 { [by / 2, 0] } else { [0, by / 2] };
            vec![turn("resize", &relative(by), id, |_| true)?]
        }
        "window.split" | "window.beside" | "window.stacked" => {
            // The line has no address in it. It is checked like any other.
            hypr::at(id)?;
            vec![Turn {
                lua: TURN_SPLIT.into(),
                done: Box::new(|_| true),
            }]
        }
        "window.here" => {
            let to = spot(sys)?.workspace;
            if to < 1 {
                return Err("Makase cannot bring a window to this workspace.".into());
            }
            vec![turn("move", &format!("workspace=\"{to}\",follow=true,"), id, move |now| now.workspace == to)?]
        }
        "window.to_scratch" => {
            let to = format!("workspace=\"{SCRATCHPAD}\",follow=false,");
            vec![turn("move", &to, id, |now| now.workspace_name == SCRATCHPAD)?]
        }
        "window.restore" => {
            let to = match window.came_from() {
                Some(workspace) => workspace,
                None => hypr::workspace(sys)?,
            };
            vec![turn("move", &format!("workspace=\"{to}\",follow=true,"), id, move |now| now.workspace == to)?]
        }
        "window.to_ws" | "window.to_empty" | "window.to_next" | "window.to_prev" => {
            let Target { workspace: to, number: n } = meant(deed, sys, paths)??;
            let workspace = format!("workspace=tostring(o.workspaces.workspace_id(hl.get_active_monitor(),{n})),follow=false,");
            vec![turn("move", &workspace, id, move |now| now.workspace == to)?]
        }
        "window.to_screen" => {
            let to = next_screen(window, sys)?;
            vec![turn("move", &format!("monitor=\"{}\",follow=false,", to.name), id, move |now| now.monitor == to.id)?]
        }
        "window.to_side" => {
            let to = screen_at(last(deed), window, sys)?.ok_or("There is no screen on that side.")?;
            if !is_plain(&to.name) {
                return Err("that is not the name of a screen".into());
            }
            vec![turn("move", &format!("monitor=\"{}\",follow=false,", to.name), id, move |now| now.monitor == to.id)?]
        }
        "window.glass" => see_through(id, [GLASS; 2])?,
        "window.solid" => see_through(id, [1.0; 2])?,
        _ => return Err(format!("`{card}` is not about a window")),
    })
}

fn on_if(needed: bool, turn: Turn) -> Vec<Turn> {
    if needed {
        vec![turn]
    } else {
        Vec::new()
    }
}

/// The lines as the user may read them before they run.
fn detail(deed: &Deed, window: &Window, sys: &dyn System, paths: &Paths) -> Result<String, String> {
    let card = act(deed);
    if group::changes(card) {
        return group::detail(deed, window, sys);
    }
    if card == SAVE_WIDTH {
        // Omarchy's command takes the window in use. The address is checked like any other.
        hypr::at(&window.id)?;
        return Ok(format!("{WIDTH} save"));
    }
    if WIDTHS.contains(&card) {
        let mut lines: Vec<String> = first(card, window)?.into_iter().map(|turn| turn.lua).collect();
        let to = new_size(deed, window, sys, paths)?;
        lines.extend(sizing(window, to)?);
        if floats_for(deed, window) {
            lines.push("It floats from then on, as the layout has a size for every tile.".into());
        }
        return Ok(lines.join("\n"));
    }
    let mut lines: Vec<String> = first(card, window)?.into_iter().map(|turn| turn.lua).collect();
    if card == "window.min" {
        // The address goes to a command here.
        hypr::at(&window.id)?;
        lines.push(format!("{MINIMIZE} {}", window.id.address));
    } else {
        lines.extend(turns(deed, window, sys, paths)?.into_iter().map(|turn| turn.lua));
    }
    if card == "window.close" && closes_with_super_w(sys) {
        lines.push("SUPER + W does the same.".into());
    }
    if card == "window.center" && !window.floating {
        lines.push("It floats from then on, as the layout has a place for every tile.".into());
    }
    if card == "window.kill" {
        let count = hypr::windows(sys)?.iter().filter(|other| other.id.pid == window.id.pid).count();
        lines.push(match count {
            0 | 1 => format!("This ends {}.", program(window)),
            _ => format!("This ends {} and all {count} of its windows.", program(window)),
        });
    }
    Ok(lines.join("\n"))
}

/// The hidden workspace that Omarchy's keys call the scratchpad.
const SCRATCHPAD: &str = "special:scratchpad";
const MINIMIZE: &str = "omarchy-hyprland-window-minimize";
const LAYOUT: &str = "omarchy-hyprland-workspace-layout-current";

/// The program as it calls itself, as safe to show as a title is.
fn program(window: &Window) -> String {
    let untitled = Window {
        title: String::new(),
        ..window.clone()
    };
    untitled.shown().trim_end_matches(": ").to_string()
}

/// Whether SUPER + W closes a window here, by the label Omarchy gives that key.
fn closes_with_super_w(sys: &dyn System) -> bool {
    const SUPER: i64 = 64;
    let keys = ask("j/binds", sys).unwrap_or_default();
    let mut on_it = keys.as_array().into_iter().flatten().filter(|key| {
        let letter = key["key"].as_str().unwrap_or_default();
        key["modmask"] == SUPER && letter.eq_ignore_ascii_case("w") && key["submap"] == ""
    });
    on_it.next().is_some_and(|key| key["description"] == "Close window") && on_it.next().is_none()
}

fn clear_the_way(deed: &Deed, window: &Window, sys: &dyn System) -> Result<(), String> {
    first(act(deed), window)?.iter().try_for_each(|turn| make(turn, &window.id, sys))
}

/// Makes the change. Tells the window that this one changed places with.
fn change(deed: &Deed, window: &Window, sys: &dyn System, paths: &Paths) -> Result<Option<Other>, String> {
    let id = &window.id;
    if let Some(with) = swap_partner(act(deed), window, sys)? {
        return swap(&with, id, sys).map_err(|why| {
            if why.contains("No window to swap with") {
                "There is no window on that side to swap with.".into()
            } else {
                why
            }
        });
    }
    match act(deed) {
        "window.close" | "window.kill" => {
            hypr::tell(&turns(deed, window, sys, paths)?[0].lua, sys)?;
            is_gone(id, sys)?.then_some(()).ok_or(if act(deed) == "window.kill" {
                "The program did not end.".into()
            } else {
                "The window is still open. It may be asking you something.".into()
            })
        }
        "window.min" => minimize(id, sys),
        "window.bigger" | "window.smaller" | "window.wider" | "window.narrower" | "window.taller" | "window.shorter" => resize(deed, id, sys),
        "window.width" | "window.height" | "window.share" | "window.sized" | "window.width_back" => {
            let to = new_size(deed, window, sys, paths)?;
            if floats_for(deed, window) {
                make(&float(id, true)?, id, sys)?;
            }
            set_size(id, to, sys)
        }
        "window.even" => {
            let [axis, by] = lacks(window, sys)?;
            let is_even = by.abs() <= 2 * CLOSE_BY || stretch(id, axis as usize, by / 2, sys)?;
            is_even.then_some(()).ok_or(UNCHANGED.into())
        }
        "window.split" | "window.beside" | "window.stacked" => turn_split(id, sys),
        "window.center" => {
            turns(deed, window, sys, paths)?.iter().try_for_each(|turn| make(turn, id, sys))?;
            let centered = hypr::wait(|| is_centered(&again(id, sys)?, sys), |centered| *centered)?;
            centered.then_some(()).ok_or(UNCHANGED.into())
        }
        "window.glass" | "window.solid" => {
            let to = if act(deed) == "window.glass" { GLASS } else { 1.0 };
            set_opacity(id, [to; 2], sys)
        }
        "window.to_ws" | "window.to_empty" | "window.to_next" | "window.to_prev" => {
            let turn = turns(deed, window, sys, paths)?.remove(0);
            // A Hyprland without Omarchy's workspaces counts them through.
            let n = meant(deed, sys, paths)??.number;
            match hypr::tell(&turn.lua, sys) {
                Ok(()) => settle(&turn.done, id, sys),
                Err(_) => {
                    let plain = format!("workspace=\"{n}\",follow=false,");
                    make(&self::turn("move", &plain, id, move |now| now.workspace == n)?, id, sys)
                }
            }
        }
        // With the keyboard in another window, Omarchy lets that one take over the
        // full screen as soon as the box is gone.
        "window.restore" | "window.here" | "window.full" | "window.max" => {
            turns(deed, window, sys, paths)?.iter().try_for_each(|turn| make(turn, id, sys))?;
            bring_to_front(id, sys)
        }
        _ => turns(deed, window, sys, paths)?.iter().try_for_each(|turn| make(turn, id, sys)),
    }?;
    Ok(None)
}

fn toward(side: &str) -> String {
    format!("direction=\"{side}\",")
}

/// The tiled windows, by workspace and from left to right. A layout that scrolls
/// moves them all, and keeps this order.
fn tiles(sys: &dyn System) -> Result<Vec<Window>, String> {
    let mut tiles = hypr::windows(sys)?;
    tiles.retain(|window| !window.floating && !window.hidden);
    tiles.sort_by_key(|window| (window.workspace, window.at));
    Ok(tiles)
}

fn place_in(tiles: &[Window], id: &WindowId) -> Option<usize> {
    tiles.iter().position(|tile| tile.id == *id)
}

/// Lets two tiled windows change places. Tells the other one.
fn swap(with: &str, id: &WindowId, sys: &dyn System) -> Result<Option<Other>, String> {
    let before = tiles(sys)?;
    hypr::tell(&lua("swap", with, id)?, sys)?;
    let changed = |now: &Vec<Window>| !now.iter().map(|tile| &tile.id).eq(before.iter().map(|tile| &tile.id));
    if !hypr::wait(|| tiles(sys), changed)? {
        return Err(UNCHANGED.into());
    }
    let after = tiles(sys)?;
    let Some(place) = place_in(&before, id) else { return Ok(None) };
    let other = after.get(place).filter(|other| other.id != *id);
    let other = other.and_then(|other| Some((place_in(&before, &other.id)?, &other.id)));
    Ok(other.map(|(its, other)| Other {
        id: other.clone(),
        came_after: its > place,
        workspace: Space::of(&before[its]).filter(|space| !space.has(&before[place])),
    }))
}

/// The window as it is now.
fn again(id: &WindowId, sys: &dyn System) -> Result<Window, String> {
    hypr::again(id, sys)?.ok_or(GONE.into())
}

/// Runs a line and waits until it shows.
fn make(turn: &Turn, id: &WindowId, sys: &dyn System) -> Result<(), String> {
    hypr::tell(&turn.lua, sys)?;
    settle(&turn.done, id, sys)
}

fn settle(done: &Check, id: &WindowId, sys: &dyn System) -> Result<(), String> {
    let changed = hypr::wait(|| again(id, sys), done)?;
    changed.then_some(()).ok_or(UNCHANGED.into())
}

/// Waits up to 2 s for the window to go.
fn is_gone(id: &WindowId, sys: &dyn System) -> Result<bool, String> {
    for _ in 0..4 {
        if hypr::wait(|| hypr::again(id, sys), Option::is_none)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Why Omarchy would leave this window where it is. Its command then ends well
/// and says nothing. Each release has a condition of its own, so this goes by
/// the command that is here. One that cannot be read may work.
fn stays_open(window: &Window, sys: &dyn System, paths: &Paths) -> Option<&'static str> {
    let command = paths.bins().find_map(|bin| std::fs::read_to_string(bin.join(MINIMIZE)).ok())?;
    let says = |program: &str, args: &[&str]| {
        let out = sys.ask(program, &crate::system::words(args)).ok().filter(|out| out.ok)?;
        Some(out.stdout.trim().to_string()).filter(|said| !said.is_empty())
    };
    // Omarchy 4.5.
    if command.contains(LAYOUT) && says(LAYOUT, &[&window.workspace.to_string()]).is_some_and(|layout| layout != "floating") {
        return Some("This Omarchy only minimizes windows on a workspace where they float. To get there, type: switch the workspace layout");
    }
    // Omarchy 4.6.
    if command.contains("omarchy-dock visibility") && says("omarchy", &["dock", "visibility"]).is_some_and(|dock| dock == "off") {
        return Some("The dock is off, and a minimized window waits there. To turn it on, type: show the dock");
    }
    None
}

fn minimize(id: &WindowId, sys: &dyn System) -> Result<(), String> {
    hypr::at(id)?;
    let out = sys
        .run(MINIMIZE, std::slice::from_ref(&id.address))
        .map_err(|why| format!("could not start {MINIMIZE}: {why}"))?;
    // It can do nothing and say so to nobody. See `stays_open`.
    if out.ok && hypr::wait(|| again(id, sys), |now| now.workspace_name == MINIMIZED)? {
        Ok(())
    } else {
        Err("Omarchy did not minimize this window, and it does not say why.".into())
    }
}

/// The screen after the one the window is on.
fn next_screen(window: &Window, sys: &dyn System) -> Result<Monitor, String> {
    let mut screens = hypr::monitors(sys)?;
    let here = screens.iter().position(|screen| screen.id == window.monitor).unwrap_or(0);
    if screens.len() < 2 {
        return Err("There is only one screen.".into());
    }
    let next = screens.swap_remove((here + 1) % screens.len());
    if is_plain(&next.name) {
        Ok(next)
    } else {
        Err("that is not the name of a screen".into())
    }
}

/// The last value of a deed, such as the side.
fn last<'a>(deed: &Deed<'a>) -> &'a str {
    deed.with.last().map_or("", String::as_str)
}

/// The screen that is farthest to a side. `None` if the screens are in a line the
/// other way. It is the other one if Hyprland does not say where they are.
fn screen_at(side: &str, window: &Window, sys: &dyn System) -> Result<Option<Monitor>, String> {
    let axis = usize::from(["top", "bottom"].contains(&side));
    let mut screens = hypr::monitors(sys)?;
    if screens.iter().all(|screen| screen.at == screens[0].at) {
        return next_screen(window, sys).map(Some);
    }
    screens.sort_by_key(|screen| screen.at[axis]);
    let is_flat = screens.first().map(|screen| screen.at[axis]) == screens.last().map(|screen| screen.at[axis]);
    let found = if ["left", "top"].contains(&side) { screens.into_iter().next() } else { screens.pop() };
    Ok(found.filter(|_| !is_flat))
}

/// The other tiled windows on the same workspace.
fn beside(window: &Window, sys: &dyn System) -> Result<Vec<Window>, String> {
    let is_beside = |other: &Window| other.workspace == window.workspace && !other.floating && !other.hidden && other.id != window.id;
    Ok(hypr::windows(sys)?.into_iter().filter(is_beside).collect())
}

/// Whether another tile is beside it, 0 for on the left or right and 1 for above
/// or below.
fn has_beside(window: &Window, axis: usize, sys: &dyn System) -> Result<bool, String> {
    let others = beside(window, sys)?;
    Ok(others.iter().any(|other| is_apart(window, other, axis)))
}

fn is_apart(one: &Window, other: &Window, axis: usize) -> bool {
    other.at[axis] >= one.at[axis] + one.size[axis] || one.at[axis] >= other.at[axis] + other.size[axis]
}

/// The way the two tiles here share the room, and how much more of it the other
/// one has.
fn lacks(window: &Window, sys: &dyn System) -> Result<[i64; 2], String> {
    let others = beside(window, sys)?;
    let other = others.first().ok_or("There is no other window here.")?;
    let axis = usize::from(!is_apart(window, other, 0));
    Ok([axis as i64, other.size[axis] - window.size[axis]])
}

/// Turns the line between two tiles, so that what was side by side is one above
/// the other. Hyprland does it for the window in use and has no other way to
/// name one.
const TURN_SPLIT: &str = "hl.dsp.layout(\"togglesplit\")";

fn turns_the_split(deed: &Deed) -> bool {
    ["window.split", "window.beside", "window.stacked"].contains(&act(deed))
}

fn turn_split(id: &WindowId, sys: &dyn System) -> Result<(), String> {
    hypr::at(&again(id, sys)?.id)?;
    let places = |sys: &dyn System| tiles(sys).map(|tiles| tiles.iter().map(|tile| (tile.at, tile.size)).collect::<Vec<_>>());
    if !is_active(id, sys)? {
        return Err("Another window is in use now, and only its split can be turned.".into());
    }
    let before = places(sys)?;
    hypr::tell(TURN_SPLIT, sys)?;
    let turned = hypr::wait(|| places(sys), |now| *now != before)?;
    turned.then_some(()).ok_or("The layout of this workspace has no split to turn.".into())
}

fn near(one: [i64; 2], other: [i64; 2]) -> bool {
    (0..2).all(|axis| (one[axis] - other[axis]).abs() <= CLOSE_BY)
}

/// Where the room begins that the bar leaves of the screen of a window, and how
/// large it is.
fn room_of(window: &Window, sys: &dyn System) -> Result<[[f64; 2]; 2], String> {
    let screen = hypr::monitors(sys)?.into_iter().find(|screen| screen.id == window.monitor);
    let screen = screen.ok_or("Hyprland did not say where the screen of that window is")?;
    let mut room = screen.size.map(|side| side as f64 / screen.scale);
    if screen.turn % 2 == 1 {
        room.reverse();
    }
    let begins = [0, 1].map(|axis| (screen.at[axis] + screen.reserved[axis]) as f64);
    Ok([begins, [0, 1].map(|axis| room[axis] - (screen.reserved[axis] + screen.reserved[axis + 2]) as f64)])
}

/// Whether the window is in the middle of what the bar leaves of its screen.
fn is_centered(window: &Window, sys: &dyn System) -> Result<bool, String> {
    let [begins, room] = room_of(window, sys)?;
    Ok((0..2).all(|axis| {
        let middle = begins[axis] + room[axis] / 2.0;
        (window.at[axis] as f64 + window.size[axis] as f64 / 2.0 - middle).abs() <= CLOSE_BY as f64
    }))
}

// Size.

/// The line that makes a window a step bigger or smaller, as it is tried first.
fn step(deed: &Deed, window: &Window, sys: &dyn System) -> Result<Turn, String> {
    let by = by(deed);
    let size = window.size;
    let by = match window.floating {
        _ if is_one_way(deed) => {
            let mut both = [0, 0];
            both[axis_of(act(deed))] = by;
            both
        }
        true => [by; 2],
        false if ways_to_grow(window, sys)?[0] == 1 => [0, by],
        false => [by, 0],
    };
    turn("resize", &relative(by), &window.id, move |now| {
        // It may hit its limit one way and still grow the other.
        let changed = [0, 1].map(|axis| (now.size[axis] - size[axis]) * by[axis].signum());
        changed.iter().any(|by| *by > 0) && changed.iter().all(|by| *by >= 0)
    })
}

fn by(deed: &Deed) -> i64 {
    let is_told = BY_PIXELS.iter().any(|(card, _)| *card == deed.card.id);
    // It may come from a saved plan, so the range is checked again.
    let pixels = || last(deed).parse().ok().filter(|by| (1..=MOST_PIXELS).contains(by));
    let step = if is_told { pixels().unwrap_or(STEP) } else { STEP };
    if ["window.bigger", "window.wider", "window.taller"].contains(&act(deed)) {
        step
    } else {
        -step
    }
}

/// The cards that give a window a size of its own.
const WIDTHS: &[&str] = &["window.width", "window.height", "window.share", "window.sized", "window.width_back"];
/// No window is larger than this, in pixels.
pub const MOST_PIXELS: i64 = 10_000;
/// The size Omarchy gives a window it pops out.
const POPPED: [i64; 2] = [1300, 900];
const SAVE_WIDTH: &str = "window.width_save";
const WIDTH: &str = "omarchy-hyprland-window-width";

/// The width and the height a window should get. `None` for one that stays.
fn new_size(deed: &Deed, window: &Window, sys: &dyn System, paths: &Paths) -> Result<[Option<i64>; 2], String> {
    let number = |text: &str, most: i64| text.parse().ok().filter(|n| (1..=most).contains(n)).ok_or("That is no size for a window.");
    let with = last(deed);
    Ok(match deed.card.id {
        "window.width" => [Some(number(with, MOST_PIXELS)?), None],
        "window.height" => [None, Some(number(with, MOST_PIXELS)?)],
        "window.share" => {
            let [_, room] = room_of(window, sys)?;
            [Some((room[0] * number(with, 100)? as f64 / 100.0) as i64), None]
        }
        "window.sized" => {
            let (width, height) = with.split_once('x').ok_or("That is no size for a window.")?;
            [Some(number(width, MOST_PIXELS)?), Some(number(height, MOST_PIXELS)?)]
        }
        _ => {
            let text = std::fs::read_to_string(width_file(window, paths)?).unwrap_or_default();
            [Some(width_in(&text).ok_or(NO_WIDTH)?), None]
        }
    })
}

const NO_WIDTH: &str = "No width was saved for this app on this workspace. To save one, type: save this window width";

/// True if a tile has to float for it. The layout gives a tile only one of the two.
fn floats_for(deed: &Deed, window: &Window) -> bool {
    deed.card.id == "window.sized" && !window.floating
}

fn no_new_size(deed: &Deed, window: &Window, sys: &dyn System, paths: &Paths) -> Result<Option<String>, String> {
    let to = match new_size(deed, window, sys, paths) {
        Err(why) if why == NO_WIDTH => return Ok(Some(why)),
        to => to?,
    };
    // A full screen window does not tell its own size.
    if window.full > 0 {
        return Ok(None);
    }
    let is_so = |axis: usize| to[axis].is_none_or(|to| (to - window.size[axis]).abs() <= CLOSE_BY);
    if !floats_for(deed, window) && is_so(0) && is_so(1) {
        let [width, height] = window.size;
        return Ok(Some(match deed.card.id {
            "window.width_back" => "This window has its saved width already.".into(),
            "window.height" => format!("This window is {height} pixels high already."),
            "window.sized" => format!("This window is {width} by {height} pixels already."),
            _ => format!("This window is {width} pixels wide already."),
        }));
    }
    if window.floating || floats_for(deed, window) {
        return Ok(None);
    }
    let axis = usize::from(to[0].is_none());
    Ok((!has_beside(window, axis, sys)?).then(|| {
        let place = if axis == 0 { "beside" } else { "above or below" };
        format!("No window is {place} this one, so it has all the room there is. To give it a size of its own, type: let this window float")
    }))
}

/// The line that gives a window its new size, as it is tried first.
fn sizing(window: &Window, to: [Option<i64>; 2]) -> Result<Vec<String>, String> {
    let [width, height] = [0, 1].map(|axis| to[axis].unwrap_or(window.size[axis]));
    if window.floating {
        return Ok(vec![lua("resize", &format!("x={width},y={height},"), &window.id)?]);
    }
    if to.iter().all(Option::is_some) {
        return Ok(vec![float(&window.id, true)?.lua, lua("resize", &format!("x={width},y={height},"), &window.id)?]);
    }
    Ok(vec![lua("resize", &relative([width - window.size[0], height - window.size[1]]), &window.id)?])
}

fn set_size(id: &WindowId, to: [Option<i64>; 2], sys: &dyn System) -> Result<(), String> {
    let window = again(id, sys)?;
    let wanted = [0, 1].map(|axis| to[axis].unwrap_or(window.size[axis]));
    if near(window.size, wanted) {
        return Ok(());
    }
    let changed = if window.floating {
        hypr::tell(&lua("resize", &format!("x={},y={},", wanted[0], wanted[1]), id)?, sys)?;
        hypr::wait(|| again(id, sys), |now| now.size != window.size)?
    } else {
        let axis = usize::from(to[0].is_none());
        stretch(id, axis, wanted[axis] - window.size[axis], sys)?
    };
    changed.then_some(()).ok_or("This window does not get another size here.".into())
}

/// What is said when a window got a part of the way to its size. An app may not get
/// smaller than it wants, and a tile needs room beside it.
fn short_of(deed: &Deed, window: &Window, sys: &dyn System, paths: &Paths) -> Result<Option<String>, String> {
    let to = if WIDTHS.contains(&deed.card.id) {
        new_size(deed, window, sys, paths)?
    } else if BY_PIXELS.iter().any(|(card, _)| *card == deed.card.id) && is_one_way(deed) && window.full == 0 {
        let axis = axis_of(act(deed));
        let to = window.size[axis] + by(deed);
        if axis == 0 {
            [Some(to), None]
        } else {
            [None, Some(to)]
        }
    } else {
        return Ok(None);
    };
    let is_there = |now: &Window| (0..2).all(|axis| to[axis].is_none_or(|to| (to - now.size[axis]).abs() <= 2 * CLOSE_BY));
    if hypr::wait(|| again(&window.id, sys), is_there)? {
        return Ok(None);
    }
    let [width, height] = again(&window.id, sys)?.size;
    Ok(Some(match to {
        [_, None] => format!("It is {width} pixels wide now. It does not get closer than that here."),
        [None, _] => format!("It is {height} pixels high now. It does not get closer than that here."),
        _ => format!("It is {width} by {height} pixels now. It does not get closer than that here."),
    }))
}

/// Where Omarchy keeps the width of this app on this workspace.
fn width_file(window: &Window, paths: &Paths) -> Result<std::path::PathBuf, String> {
    let name = [&window.id.class, &window.title]
        .into_iter()
        .find(|name| !name.is_empty())
        .ok_or("That window has no name to save a width for.")?;
    let name = format!("workspace-{}-{name}.width", window.workspace).replace(['/', '\n'], "_");
    Ok(paths.omarchy_state.join("windows").join(name))
}

fn width_in(text: &str) -> Option<i64> {
    text.trim().parse().ok().filter(|width| (1..=MOST_PIXELS).contains(width))
}

/// Has Omarchy save the width of the window in use, and sees that it did.
fn save_width(window: &Window, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    hypr::at(&window.id)?;
    if !is_active(&window.id, sys)? {
        return Err("Another window is in use now, and only its width can be saved.".into());
    }
    let out = sys.run(WIDTH, &["save".to_string()]).map_err(|why| format!("could not start {WIDTH}: {why}"))?;
    let saved = std::fs::read_to_string(width_file(window, paths)?).ok().and_then(|text| width_in(&text));
    let is_saved = out.ok && saved == Some(window.size[0]);
    is_saved.then_some(()).ok_or("Omarchy did not save the width of this window.".into())
}

/// True for a card that changes only the width or only the height.
fn is_one_way(deed: &Deed) -> bool {
    !["window.bigger", "window.smaller"].contains(&act(deed))
}

/// 0 for the width and 1 for the height.
fn axis_of(card: &str) -> usize {
    usize::from(["window.taller", "window.shorter"].contains(&card))
}

/// The same for a card that moves a window to a side.
fn axis_of_side(card: &str) -> usize {
    usize::from(["window.up", "window.down"].contains(&card))
}

fn relative(by: [i64; 2]) -> String {
    format!("x={},y={},relative=true,", by[0], by[1])
}

/// The ways a tiled window can get bigger, 0 for wider and 1 for higher. The
/// first one has a window beside it to take the room from.
fn ways_to_grow(window: &Window, sys: &dyn System) -> Result<[usize; 2], String> {
    let is_next_to = |other: &Window| is_apart(window, other, 0);
    let others = beside(window, sys)?;
    // A full screen window covers the others. Most windows stand side by side.
    let is_wide = others.iter().any(is_next_to) || window.full > 0 && !others.is_empty();
    Ok(if is_wide { [0, 1] } else { [1, 0] })
}

fn resize(deed: &Deed, id: &WindowId, sys: &dyn System) -> Result<(), String> {
    let window = again(id, sys)?;
    let changed = if window.floating {
        let turn = step(deed, &window, sys)?;
        hypr::tell(&turn.lua, sys)?;
        hypr::wait(|| again(id, sys), turn.done)?
    } else if is_one_way(deed) {
        stretch(id, axis_of(act(deed)), by(deed), sys)?
    } else {
        let [one, other] = ways_to_grow(&window, sys)?;
        stretch(id, one, by(deed), sys)? || stretch(id, other, by(deed), sys)?
    };
    let way = act(deed).trim_start_matches("window.");
    changed.then_some(()).ok_or(format!("This window does not get any {way} here."))
}

/// Changes the size of a tiled window one way. Hyprland moves the line between
/// two windows, so the one behind the line shrinks where the other one grows.
/// When it went wrong, it is turned around. False if nothing moves.
fn stretch(id: &WindowId, axis: usize, by: i64, sys: &dyn System) -> Result<bool, String> {
    let before = again(id, sys)?.size[axis];
    let push = |by: i64| {
        let mut both = [0, 0];
        both[axis] = by;
        hypr::tell(&lua("resize", &relative(both), id)?, sys)
    };
    push(by)?;
    if !hypr::wait(|| again(id, sys), |now| now.size[axis] != before)? {
        return Ok(false);
    }
    let got = again(id, sys)?.size[axis] - before;
    if got.signum() == by.signum() {
        return Ok(true);
    }
    push(got - by)?;
    hypr::wait(|| again(id, sys), |now| (now.size[axis] - before).signum() == by.signum())
}

// Opacity.

const OPACITY: [&str; 2] = ["opacity", "opacity_inactive"];

/// How solid the window is while it is in use, and while it is not.
fn opacity(id: &WindowId, sys: &dyn System) -> Result<[f64; 2], String> {
    let mut both = [1.0; 2];
    for (prop, value) in OPACITY.iter().zip(&mut both) {
        let said = sys
            .hypr(&format!("getprop {} {prop}", hypr::at(id)?))
            .map_err(|why| format!("Hyprland did not answer: {why}"))?;
        *value = said.trim().parse().map_err(|_| "Hyprland did not say how see-through that window is")?;
    }
    Ok(both)
}

fn see_through(id: &WindowId, to: [f64; 2]) -> Result<Vec<Turn>, String> {
    if !to.iter().all(|value| (0.0..=1.0).contains(value)) {
        return Err("that is no opacity".into());
    }
    let lines = OPACITY.iter().zip(to);
    lines
        .map(|(prop, value)| turn("set_prop", &format!("prop=\"{prop}\",value=\"{value}\","), id, |_| true))
        .collect()
}

fn set_opacity(id: &WindowId, to: [f64; 2], sys: &dyn System) -> Result<(), String> {
    for turn in see_through(id, to)? {
        hypr::tell(&turn.lua, sys)?;
    }
    let set = hypr::wait(|| opacity(id, sys), |now| now.iter().zip(to).all(|(now, to)| (now - to).abs() < 0.005))?;
    set.then_some(()).ok_or(UNCHANGED.into())
}

// The way back of a window.

/// A workspace as Hyprland finds it again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum Space {
    Number(i64),
    /// A hidden one, such as `special:scratchpad`.
    Hidden(String),
}

impl Space {
    /// `None` for one that no line of Lua can name safely.
    fn of(window: &Window) -> Option<Space> {
        let space = if window.workspace > 0 {
            Space::Number(window.workspace)
        } else {
            Space::Hidden(window.workspace_name.clone())
        };
        space.selector().is_ok().then_some(space)
    }

    /// It may come from the journal, so it is checked here.
    fn selector(&self) -> Result<String, String> {
        match self {
            Space::Number(number) if *number > 0 => Ok(number.to_string()),
            Space::Hidden(name) if name.strip_prefix("special:").is_some_and(is_plain) => Ok(name.clone()),
            _ => Err("that is not a workspace to go back to".into()),
        }
    }

    fn has(&self, window: &Window) -> bool {
        match self {
            Space::Number(number) => window.workspace == *number,
            Space::Hidden(name) => window.workspace_name == *name,
        }
    }
}

/// How a window was. Only what the deed changes is in it, so that undo leaves
/// alone what the user did to the window since.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Was {
    #[serde(skip_serializing_if = "Option::is_none")]
    floating: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pinned: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    full: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<[i64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<[i64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    workspace: Option<Space>,
    #[serde(skip_serializing_if = "Option::is_none")]
    opacity: Option<[f64; 2]>,
    /// It had the tag of a window that Omarchy popped out.
    #[serde(skip_serializing_if = "Option::is_none")]
    popped: Option<bool>,
    /// What the app was told about full screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    told_full: Option<u8>,
    /// The window it changed places with.
    #[serde(skip_serializing_if = "Option::is_none")]
    other: Option<Other>,
    /// The workspace the user was on, for a deed that goes to another one.
    #[serde(skip_serializing_if = "Option::is_none")]
    view: Option<Spot>,
    /// It had the keyboard, and the deed takes it out of view. Another window
    /// gets the keyboard then.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    front: bool,
    /// The window that had the keyboard, when the deed gives it to this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    keyboard: Option<WindowId>,
}

/// The other window of a swap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Other {
    id: WindowId,
    /// Whether it came after this one, in the order of `tiles`.
    came_after: bool,
    /// Where it was, if that is another workspace. The window on that side may
    /// be on the next screen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    workspace: Option<Space>,
}

/// `None` if there is no way back.
fn was(card: &str, window: &Window, sys: &dyn System) -> Result<Option<Was>, String> {
    let full = Was {
        full: Some(window.full),
        ..Default::default()
    };
    // A full screen window gives the place of the screen and not its own.
    let is_seen = window.full == 0;
    let placed = Was {
        at: is_seen.then_some(window.at),
        size: is_seen.then_some(window.size),
        ..full.clone()
    };
    let was = match card {
        "window.full" | "window.unfull" | "window.max" => Was {
            // Only if the pin has to come off for it.
            pinned: window.pinned.then_some(true),
            keyboard: hypr::active(sys)?
                .filter(|now| card != "window.unfull" && now.id != window.id && now.workspace == window.workspace)
                .map(|now| now.id),
            ..full
        },
        // A size and a place mean nothing without it.
        "window.float" | "window.center" | "window.bigger" | "window.smaller" | "window.wider" | "window.narrower" | "window.taller" | "window.shorter" | "window.even"
        | "window.width" | "window.height" | "window.share" | "window.sized" | "window.width_back" => Was {
            floating: Some(window.floating),
            ..placed
        },
        "window.pop" | "window.unpop" => Was {
            floating: Some(window.floating),
            pinned: Some(window.pinned),
            workspace: Space::of(window),
            popped: Some(window.is_popped()),
            ..placed
        },
        "window.tiled_full" | "window.tiled_unfull" => Was {
            told_full: Some(window.told_full),
            ..full
        },
        "window.tile" | "window.float_flip" => Was {
            floating: Some(window.floating),
            pinned: Some(window.pinned),
            ..placed
        },
        "window.pin" => Was {
            floating: Some(window.floating),
            pinned: Some(window.pinned),
            workspace: Space::of(window),
            // One that floats already stays where it is.
            ..if window.floating { full } else { placed }
        },
        "window.unpin" => Was {
            pinned: Some(window.pinned),
            ..full
        },
        "window.left" | "window.right" | "window.up" | "window.down" | "window.swap" | "window.min" | "window.to_ws" | "window.to_empty" | "window.to_next" | "window.to_prev"
        | "window.to_scratch" | "window.here" | "window.to_screen" | "window.to_side" => {
            let Some(workspace) = Space::of(window) else { return Ok(None) };
            let moved = !swaps(card);
            Was {
                // Omarchy may float or tile a window that gets to another workspace.
                floating: moved.then_some(window.floating),
                pinned: moved.then_some(window.pinned),
                workspace: Some(workspace),
                front: moved && is_active(&window.id, sys)?,
                ..placed
            }
        }
        "window.restore" => Was {
            workspace: Space::of(window),
            view: Some(spot(sys)?).filter(|view| view.workspace > 0),
            ..full
        },
        "window.glass" | "window.solid" => Was {
            opacity: Some(opacity(&window.id, sys)?),
            ..Default::default()
        },
        _ => return Ok(None),
    };
    Ok(Some(was))
}

/// Puts a window back: full screen off, float, size, place, pin, workspace,
/// full screen on, keyboard.
fn put_back(id: &WindowId, was: &Was, swapped: bool, sys: &dyn System) -> Result<(), String> {
    if swapped {
        swap_back(id, was, sys)?;
    } else {
        move_back(id, was, sys)?;
    }
    if let Some(full) = was.full.filter(|full| *full > 0) {
        if again(id, sys)?.full != full {
            make(&fill(id, full)?, id, sys)?;
        }
    }
    if let Some(on) = was.told_full.map(|told| told == 2).filter(|_| was.full == Some(0)) {
        if (again(id, sys)?.told_full == 2) != on {
            make(&tell_full(id, on)?, id, sys)?;
        }
    }
    if let Some(on) = was.popped {
        if again(id, sys)?.is_popped() != on {
            make(&mark_popped(id, on)?, id, sys)?;
        }
    }
    if let Some(to) = was.opacity {
        set_opacity(id, to, sys)?;
    }
    if was.front {
        bring_to_front(id, sys)?;
    }
    if let Some(keyboard) = &was.keyboard {
        // It may be gone by now, and the user may have moved on.
        if is_active(id, sys)? && hypr::again(keyboard, sys)?.is_some() {
            bring_to_front(keyboard, sys)?;
        }
    }
    was.view.as_ref().map_or(Ok(()), |view| go_back(view, sys))
}

fn is_active(id: &WindowId, sys: &dyn System) -> Result<bool, String> {
    Ok(hypr::active(sys)?.is_some_and(|window| window.id == *id))
}

/// Gives the keyboard to a window on the workspace the user is on, once the box
/// is gone. It takes nobody to another one.
fn bring_to_front(id: &WindowId, sys: &dyn System) -> Result<(), String> {
    let window = again(id, sys)?;
    if window.workspace == spot(sys)?.workspace && !is_active(id, sys)? {
        apps::give_keyboard_to(&window, sys)?;
    }
    Ok(())
}

fn move_back(id: &WindowId, was: &Was, sys: &dyn System) -> Result<(), String> {
    let window = again(id, sys)?;
    let make = |turn: Result<Turn, String>| make(&turn?, id, sys);
    let moves = was.floating.is_some() || was.pinned.is_some() || was.at.is_some() || was.workspace.is_some();
    if window.full > 0 && (moves || was.full.is_some_and(|full| full != window.full)) {
        make(leave_full(&window))?;
    }
    let space = was.workspace.as_ref().filter(|space| !space.has(&window));
    let float_back = |now: &Window| match was.floating.filter(|floating| *floating != now.floating) {
        Some(floating) => make(float(id, floating)),
        None => Ok(()),
    };
    // On the way to another workspace Omarchy may do it, and keeps note of it.
    // Only a window that gets pinned has to float before.
    if space.is_none() || was.pinned == Some(true) {
        float_back(&window)?;
    }
    place(id, was, sys)?;
    if let Some(pinned) = was.pinned {
        // Tiling it took the pin off already.
        if again(id, sys)?.pinned != pinned {
            make(pin(id, pinned))?;
        }
    }
    if let Some(space) = space {
        // The pin may have brought it there.
        if !space.has(&again(id, sys)?) {
            let to = space.clone();
            make(turn("move", &format!("workspace=\"{}\",follow=false,", space.selector()?), id, move |now| to.has(now)))?;
        }
        if let Some(floating) = was.floating {
            hypr::wait(|| again(id, sys), |now| now.floating == floating)?;
            float_back(&again(id, sys)?)?;
        }
        // Another screen has other places.
        place(id, was, sys)?;
    }
    tile_back(id, was, sys)
}

/// Gives a floating window its old size and place.
fn place(id: &WindowId, was: &Was, sys: &dyn System) -> Result<(), String> {
    if was.floating == Some(false) || !again(id, sys)?.floating {
        return Ok(());
    }
    if let Some(size) = was.size {
        if !near(again(id, sys)?.size, size) {
            make(&turn("resize", &format!("x={},y={},", size[0], size[1]), id, move |now| near(now.size, size))?, id, sys)?;
        }
    }
    if let Some(at) = was.at {
        if !near(again(id, sys)?.at, at) {
            make(&turn("move", &format!("x={},y={},", at[0], at[1]), id, move |now| near(now.at, at))?, id, sys)?;
        }
    }
    Ok(())
}

/// The tiled window at this place.
fn tiled_at(at: [i64; 2], id: &WindowId, is_there: impl Fn(&Window) -> bool, sys: &dyn System) -> Result<Option<Window>, String> {
    let is_it = |other: &Window| other.id != *id && !other.floating && other.full == 0 && near(other.at, at) && is_there(other);
    Ok(hypr::windows(sys)?.into_iter().find(is_it))
}

fn swap_with(other: &WindowId, id: &WindowId, sys: &dyn System) -> Result<(), String> {
    swap(&target(other)?, id, sys).map(|_| ())
}

/// A tiled window gets its old place by changing with the one that has it now,
/// and then its old size. Other windows may have come or gone since, and then
/// there is no such place, and the tile it has is fine.
fn tile_back(id: &WindowId, was: &Was, sys: &dyn System) -> Result<(), String> {
    let window = again(id, sys)?;
    if window.floating {
        return Ok(());
    }
    if let Some(at) = was.at.filter(|at| !near(*at, window.at)) {
        if let Some(other) = tiled_at(at, id, |other| other.workspace == window.workspace, sys)? {
            swap_with(&other.id, id, sys)?;
        }
    }
    let Some(size) = was.size else { return Ok(()) };
    for (axis, size) in size.into_iter().enumerate() {
        let before = again(id, sys)?.size[axis];
        let by = size - before;
        if by.abs() > CLOSE_BY && !beside(&window, sys)?.is_empty() {
            stretch(id, axis, by, sys)?;
            let got = again(id, sys)?.size[axis] - before;
            // It has no room for that here, and has squashed the others.
            if got != 0 && (got - by).abs() > CLOSE_BY {
                stretch(id, axis, -got, sys)?;
            }
        }
    }
    Ok(())
}

/// Changes back with the window that took the place, on whichever screen. If
/// the user moved one of the two since, it touches nothing.
fn swap_back(id: &WindowId, was: &Was, sys: &dyn System) -> Result<(), String> {
    const MOVED: &str = "The windows here have moved since.";
    let (Some(home), window) = (&was.workspace, again(id, sys)?) else {
        return Err(NO_PLACE.into());
    };
    if window.floating {
        return Err(MOVED.into());
    }
    let is_home = |now: &Window| home.has(now) && now.full == 0 && was.at.is_some_and(|at| near(at, now.at));
    if let Some(other) = &was.other {
        let its = other.workspace.as_ref().unwrap_or(home);
        let is_there = |tile: &Window| home.has(tile) && its.has(&window) || its.has(tile) && home.has(&window);
        if !tiles(sys)?.iter().any(|tile| tile.id == other.id && tile.full == 0 && is_there(tile)) {
            // There is nothing to change with. It may have got its place anyway.
            return if is_home(&window) { Ok(()) } else { Err(MOVED.into()) };
        }
    }
    if window.full > 0 {
        make(&leave_full(&window)?, id, sys)?;
    }
    if let Some(other) = &was.other {
        let tiles = tiles(sys)?;
        // The user may have changed them back already.
        let is_back = (place_in(&tiles, &other.id) > place_in(&tiles, id)) == other.came_after;
        return if is_back { Ok(()) } else { swap_with(&other.id, id, sys) };
    }
    // Before the swap has run its place is all that is known of it.
    let at = was.at.ok_or(NO_PLACE)?;
    let window = again(id, sys)?;
    if is_home(&window) {
        return Ok(());
    }
    let taken_by = tiled_at(at, id, |other| home.has(other) && home.has(&window), sys)?;
    swap_with(&taken_by.ok_or(MOVED)?.id, id, sys)
}

// From window to window.

/// True for a card that goes to another window and changes none.
fn leads_to_a_window(deed: &Deed) -> bool {
    const WAYS: &[&str] = &[
        "window.last",
        "window.next",
        "window.prev",
        "window.tab_next",
        "window.tab_prev",
        "window.tab_go",
        "window.at_left",
        "window.at_right",
        "window.at_top",
        "window.at_bottom",
        "window.titled",
        "window.terminal",
    ];
    WAYS.contains(&deed.card.id)
}

/// What people call a window that does not have the word in its title, and a part
/// of the class of each app that is one.
const KINDS: &[(&[&str], &[&str])] = &[
    (TERMINAL, &["foot", "kitty", "ghostty", "alacritty", "wezterm", "org.omarchy.terminal"]),
    (
        &["browser", "website", "site", "web", "page", "internet"],
        &["firefox", "chromium", "chrome", "brave", "zen", "librewolf", "edge", "vivaldi", "helium", "ladybird"],
    ),
    (
        &["music", "song", "songs", "playlist", "album"],
        &["spotify", "rhythmbox", "strawberry", "elisa", "amberol", "cider", "tidal", "feishin", "mpd"],
    ),
    (
        &["chat", "chats", "messages", "messenger"],
        &["signal", "discord", "vesktop", "telegram", "slack", "whatsapp", "element", "teams", "fractal"],
    ),
    (
        &["mail", "email", "emails", "mails"],
        &["thunderbird", "geary", "evolution", "mailspring", "proton-mail", "hey.com", "mail.google"],
    ),
    (&["video", "movie", "film"], &["mpv", "vlc", "totem", "celluloid", "haruna", "showtime"]),
    (&["call", "meeting"], &["zoom", "teams", "webex", "skype", "meet.google"]),
    (&["code", "editor"], &["code", "zed", "cursor", "sublime", "jetbrains", "nvim"]),
    (&["files", "folder", "folders"], &["nautilus", "dolphin", "thunar", "nemo"]),
];
const TERMINAL: &[&str] = &["terminal", "terminals", "console"];

/// The words for a title in "the council minutes to the front", without what
/// people say around them.
fn words_of_title(text: &str) -> String {
    const ENDS: &[&str] = &[
        "show me that",
        "show it",
        "show me",
        "show it to me",
        "where is it",
        "where did it go",
        "bring it back",
        "bring it up",
        "take me there",
        "go there",
        "in it",
        "on it",
        "in there",
        "in the title",
        "to the front",
        "to the top",
        "to the foreground",
        "to me",
        "up front",
        "forward",
        "up",
        "here",
        "back",
        "again",
        "now",
        "please",
        "open",
        "i had open",
        "i have open",
        "i had",
        "was",
        "was open",
        "were",
        "is open",
        "is",
        "is on",
        "is in",
        "on",
        "in",
        "gone",
        "go",
    ];
    let lower = |text: &str| text.to_lowercase();
    let mut text = text.trim_matches(|c: char| !c.is_alphanumeric());
    while let Some(end) = ENDS.iter().find(|end| lower(text).ends_with(&format!(" {end}"))) {
        let Some(rest) = text.len().checked_sub(end.len()).and_then(|at| text.get(..at)) else {
            break;
        };
        text = rest.trim_end_matches(|c: char| !c.is_alphanumeric());
    }
    while let Some((first, rest)) = text.split_once(' ') {
        if !["the", "my", "a", "an", "that", "some", "our"].contains(&lower(first).as_str()) {
            break;
        }
        text = rest;
    }
    text.into()
}

/// The window with these words in its title, or the one of the app they name.
/// The one in use is no answer while another one fits too.
fn titled(text: &str, sys: &dyn System) -> Result<Result<Window, String>, String> {
    const SMALL: &[&str] = &["the", "my", "a", "an", "of", "in", "on", "about", "for", "to", "and", "with", "i", "is", "it", "think"];
    let split = |text: &str| -> Vec<String> {
        let words = text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty());
        words.map(str::to_lowercase).collect()
    };
    let text = words_of_title(text);
    let mut wanted = split(&text);
    wanted.retain(|word| !SMALL.contains(&word.as_str()));
    // "Minutes" is there in "minute 4.odt", and "car" is not in "carpet".
    let is_same =
        |one: &str, other: &str| one == other || one.len().min(other.len()) > 3 && (one.starts_with(other) || other.starts_with(one)) && one.len().abs_diff(other.len()) < 3;
    let has = |window: &Window, word: &str| split(&format!("{} {}", window.title, window.id.class)).iter().any(|there| is_same(there, word));
    let kinds: Vec<&str> = KINDS
        .iter()
        .filter(|(names, _)| !wanted.is_empty() && wanted.iter().all(|word| names.contains(&word.as_str())))
        .flat_map(|(_, classes)| *classes)
        .copied()
        .collect();
    let class = |window: &Window| window.id.class.to_lowercase();
    let all = hypr::windows(sys)?;
    let by = |fits: &dyn Fn(&Window) -> bool| all.iter().filter(|window| fits(window)).cloned().collect::<Vec<Window>>();
    let mut found = by(&|window| !wanted.is_empty() && wanted.iter().all(|word| has(window, word)));
    if found.is_empty() {
        found = by(&|window| kinds.iter().any(|kind| class(window).contains(kind)));
    }
    // "The dictionary, Firefox I think".
    if found.is_empty() {
        found = by(&|window| wanted.iter().any(|word| class(window).split(['.', '-']).any(|part| part == word)));
    }
    let here = hypr::active(sys)?;
    let is_here = |window: &Window| here.as_ref().is_some_and(|here| here.id == window.id);
    let other = found.iter().find(|window| !is_here(window)).cloned();
    Ok(other.ok_or_else(|| match found.first() {
        Some(window) => format!("That is the window you are in, {}.", window.shown()),
        None => format!("No open window has \"{text}\" in its title. To see what is open, type: show my windows"),
    }))
}

/// The terminal that was used last.
fn terminal(sys: &dyn System) -> Result<Result<Window, String>, String> {
    let classes = KINDS[0].1;
    let found = hypr::windows(sys)?
        .into_iter()
        .find(|window| classes.iter().any(|class| window.id.class.to_lowercase().contains(class)));
    Ok(found.ok_or("No terminal is open. To open one, type: open a terminal".into()))
}

/// The window such a card means, or why there is none.
fn other_window(deed: &Deed, sys: &dyn System) -> Result<Result<Window, String>, String> {
    if let Some(id) = deed.on {
        return Ok(hypr::again(id, sys)?.ok_or(GONE.into()));
    }
    match deed.card.id {
        "window.titled" => return titled(last(deed), sys),
        "window.terminal" => return terminal(sys),
        _ => {}
    }
    let here = hypr::active(sys)?;
    let mut all = hypr::windows(sys)?;
    if let Some(here) = here.as_ref().filter(|_| group::leads_to_a_tab(deed.card.id)) {
        return group::tab(deed, here, sys);
    }
    // A hidden workspace would lie over this one.
    all.retain(|window| window.workspace > 0 && here.as_ref().is_none_or(|here| here.id != window.id));
    let last = all.first().cloned().ok_or("There is no other window.".to_string());
    let Some(here) = here else {
        return Ok(if deed.card.id == "window.last" { last } else { Err(NO_WINDOW.into()) });
    };
    let beside = all.iter().filter(|window| window.workspace == here.workspace && !window.hidden);
    let side = match deed.card.id {
        "window.last" => return Ok(last),
        way @ ("window.next" | "window.prev") => {
            let mut beside: Vec<&Window> = beside.collect();
            beside.sort_by_key(|window| (window.at, window.id.address.clone()));
            if way == "window.prev" {
                beside.reverse();
            }
            let is_past = |window: &Window| (window.at, &window.id.address) > (here.at, &here.id.address);
            let after = beside.iter().find(|window| is_past(window) == (way == "window.next"));
            // Alone on its workspace, the next one is the one from before.
            return Ok(after.or(beside.first()).map_or(last, |window| Ok((*window).clone())));
        }
        "window.at_left" => (0, false, "on the left"),
        "window.at_right" => (0, true, "on the right"),
        "window.at_top" => (1, false, "above"),
        _ => (1, true, "below"),
    };
    let (axis, is_after, name) = side;
    let gap = |window: &Window| match is_after {
        true => window.at[axis] - (here.at[axis] + here.size[axis]),
        false => here.at[axis] - (window.at[axis] + window.size[axis]),
    };
    // How far it is off to the side of this one.
    let off = |window: &Window| (window.at[1 - axis] - here.at[1 - axis]).abs();
    let found = beside.filter(|window| gap(window) >= 0).min_by_key(|window| (gap(window), off(window)));
    Ok(found.cloned().ok_or(format!("There is no window {name}.")))
}

// Workspaces and screens.

/// Where the user is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Spot {
    workspace: i64,
    /// The name of the screen.
    #[serde(default)]
    screen: String,
}

fn spot(sys: &dyn System) -> Result<Spot, String> {
    let screens = hypr::monitors(sys)?;
    let here = screens.into_iter().find(|screen| screen.focused).ok_or("Hyprland did not say which screen is in use")?;
    Ok(Spot {
        workspace: here.workspace,
        screen: here.name,
    })
}

/// The card for the scratchpad, which lies over the workspace in use.
const SCRATCH: &str = "ws.scratch";
const TOGGLE_SCRATCH: &str = "hl.dsp.workspace.toggle_special(\"scratchpad\")";

/// Whether the screen in use shows the scratchpad.
fn shows_scratch(sys: &dyn System) -> Result<bool, String> {
    let screens = ask("j/monitors", sys)?;
    let screens = screens.as_array().ok_or("Hyprland gave no list of screens")?;
    Ok(screens.iter().any(|screen| screen["focused"] == true && screen["specialWorkspace"]["name"] == SCRATCHPAD))
}

fn show_scratch(show: bool, sys: &dyn System) -> Result<(), String> {
    if shows_scratch(sys)? == show {
        return Ok(());
    }
    hypr::tell(TOGGLE_SCRATCH, sys)?;
    let changed = hypr::wait(|| shows_scratch(sys), |now| *now == show)?;
    changed.then_some(()).ok_or("Hyprland said yes, and the scratchpad stayed as it was.".into())
}

/// True for a card that goes to another workspace or screen.
fn goes_somewhere(deed: &Deed) -> bool {
    deed.card.id == "screen.next" || deed.card.id.starts_with("ws.") && deed.card.id != SCRATCH
}

enum Route {
    /// There is nowhere to go, and this says why.
    Stay(String),
    Go {
        lua: String,
        /// Where it leads, if that is known before.
        to: Option<Target>,
    },
}

struct Target {
    workspace: i64,
    /// Its number on this screen. A Hyprland without Omarchy's workspaces
    /// counts them through, and there this is the workspace.
    number: i64,
}

fn focus(what: &str, to: &str) -> String {
    format!("hl.dsp.focus({{{what}=\"{to}\"}})")
}

fn route(deed: &Deed, here: &Spot, sys: &dyn System, paths: &Paths) -> Result<Route, String> {
    let stay = |why: &str| Ok(Route::Stay(why.into()));
    let to = |lua: String| Ok(Route::Go { lua, to: None });
    let block = block(here, paths);
    let to_number = |number: i64| Route::Go {
        lua: format!("o.workspaces.focus({number})"),
        to: Some(Target {
            workspace: block + number,
            number,
        }),
    };
    // 0 for one that is not of this screen or has no number.
    let now = Some(here.workspace - block).filter(|n| (1..=PER_SCREEN).contains(n)).unwrap_or(0);
    match act(deed) {
        "ws.go" => match number(deed)? {
            n if n == now => Ok(Route::Stay(format!("You are on workspace {n} already."))),
            n => Ok(to_number(n)),
        },
        "ws.next" | "ws.prev" => {
            let next = act(deed) == "ws.next";
            if has_others(here, sys)? {
                // Round the workspaces in use, as with Omarchy's keys.
                return to(focus("workspace", if next { "m+1" } else { "m-1" }));
            }
            // Going round one workspace would stay on it.
            match now + if next { 1 } else { -1 } {
                n if (1..=PER_SCREEN).contains(&n) => Ok(to_number(n)),
                _ if next => stay(LAST),
                _ => stay(FIRST),
            }
        }
        "ws.last" => to(focus("workspace", "previous_per_monitor")),
        "ws.empty" => {
            // Hyprland looks for one from 1 on, and those are of the first screen.
            let used: Vec<i64> = hypr::windows(sys)?.iter().map(|window| window.workspace).collect();
            if !used.contains(&here.workspace) {
                return stay("This workspace is empty.");
            }
            match (1..=PER_SCREEN).find(|n| !used.contains(&(block + n))) {
                Some(n) => Ok(to_number(n)),
                None => stay(NO_EMPTY),
            }
        }
        "screen.next" if hypr::monitors(sys)?.len() < 2 => stay("There is only one screen."),
        "screen.next" => to(focus("monitor", "+1")),
        card => Err(format!("`{card}` goes nowhere")),
    }
}

/// Whether this screen has another workspace in use.
fn has_others(here: &Spot, sys: &dyn System) -> Result<bool, String> {
    let all = ask("j/workspaces", sys)?;
    let all = all.as_array().ok_or("Hyprland gave no list of workspaces")?;
    let is_other = |space: &Value| space["monitor"] == here.screen.as_str() && space["id"].as_i64().is_some_and(|id| id > 0 && id != here.workspace);
    Ok(all.iter().any(is_other))
}

fn go(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    let here = spot(sys)?;
    let (lua, to) = match route(deed, &here, sys, paths)? {
        Route::Go { lua, to } => (lua, to),
        Route::Stay(why) => {
            return Ok(Done {
                note: Some(why),
                ..Default::default()
            })
        }
    };
    let to = match (hypr::tell(&lua, sys), to) {
        (Ok(()), to) => to.map(|to| to.workspace),
        (Err(why), None) => return Err(why),
        (Err(_), Some(to)) => {
            hypr::tell(&focus("workspace", &to.number.to_string()), sys)?;
            Some(to.number)
        }
    };
    let is_there = |now: &Spot| to.map_or(*now != here, |to| now.workspace == to);
    if hypr::wait(|| spot(sys), is_there)? {
        stay_on(&spot(sys)?, &here, sys)?;
        Ok(Done::default())
    } else if act(deed) == "ws.last" {
        Err("There is no workspace to go back to.".into())
    } else {
        Err("Hyprland said yes, and the workspace did not change.".into())
    }
}

/// Goes back to the screen, and there to the workspace.
fn go_back(to: &Spot, sys: &dyn System) -> Result<(), String> {
    if to.workspace < 1 {
        return Err("that is not a workspace to go back to".into());
    }
    let here = spot(sys)?;
    // A screen may be unplugged by now. Hyprland moved its workspace then.
    if here.screen != to.screen && is_plain(&to.screen) && hypr::monitors(sys)?.iter().any(|screen| screen.name == to.screen) {
        hypr::tell(&focus("monitor", &to.screen), sys)?;
        hypr::wait(|| spot(sys), |now| now.screen == to.screen)?;
    }
    // Asked for the workspace it shows, Hyprland may go to the one before.
    if spot(sys)?.workspace != to.workspace {
        hypr::tell(&focus("workspace", &to.workspace.to_string()), sys)?;
    }
    if !hypr::wait(|| spot(sys), |now| now.workspace == to.workspace)? {
        return Err("Hyprland did not go back to that workspace.".into());
    }
    stay_on(&spot(sys)?, &here, sys)
}

/// As the box closes, Hyprland gives the keyboard to the window that had it, and
/// with that goes back to the screen of that window. So a process that waits for
/// the box goes to the other screen once more.
fn stay_on(now: &Spot, before: &Spot, sys: &dyn System) -> Result<(), String> {
    if now.screen == before.screen || !is_plain(&now.screen) || !is_box_open(sys) {
        return Ok(());
    }
    let args = ["focus-screen".to_string(), now.screen.clone()];
    sys.detach(&apps::this_program(), &args)
        .map_err(|why| format!("could not start `makase focus-screen`: {why}"))
}

/// Whether a window of the box lies over everything else.
fn is_box_open(sys: &dyn System) -> bool {
    const ABOVE_ALL: &str = "3";
    let screens = ask("j/layers", sys).unwrap_or_default();
    let mut above = screens
        .as_object()
        .into_iter()
        .flatten()
        .flat_map(|(_, screen)| screen["levels"][ABOVE_ALL].as_array())
        .flatten();
    above.any(|layer| layer["mapped"] != false && layer["namespace"].as_str().is_some_and(|name| name.starts_with("makase")))
}

/// How often `focus-screen` looks, how long it waits for the box, and how long
/// after that Hyprland may take to go back.
const LOOK: Duration = Duration::from_millis(20);
const WAITS: Duration = Duration::from_secs(10);
const GOES_BACK: Duration = Duration::from_millis(300);

/// `makase focus-screen <name>`. Waits for the box to be gone and makes sure that
/// this is still the screen in use. After that the user can go where they like.
pub fn focus_screen(args: &[String], sys: &dyn System) -> Result<(), String> {
    let begin = Instant::now();
    keep_screen(args, &|| begin.elapsed(), &|| std::thread::sleep(LOOK), sys)
}

/// `time` is how long it has been at it, and `rest` waits for the next look.
fn keep_screen(args: &[String], time: &dyn Fn() -> Duration, rest: &dyn Fn(), sys: &dyn System) -> Result<(), String> {
    let [name] = args else {
        return Err("`focus-screen` takes the name of a screen".into());
    };
    if !is_plain(name) {
        return Err("that is not the name of a screen".into());
    }
    while is_box_open(sys) {
        if time() >= WAITS {
            return Ok(());
        }
        rest();
    }
    let gone = time();
    while time() < gone + GOES_BACK {
        let screens = hypr::monitors(sys)?;
        let Some(screen) = screens.iter().find(|screen| screen.name == *name) else {
            return Ok(());
        };
        if !screen.focused {
            return hypr::tell(&focus("monitor", name), sys);
        }
        // The screen may be right and the keyboard still with the window before.
        if hypr::active(sys)?.is_some_and(|window| window.monitor != screen.id) {
            let here = hypr::windows(sys)?.into_iter().find(|window| window.workspace == screen.workspace);
            return here.map_or(Ok(()), |window| hypr::tell(&focus("window", &hypr::at(&window.id)?), sys));
        }
        rest();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{self, How, Owner};
    use crate::system::fake::temp_paths;
    use crate::system::{words, Output};
    use std::cell::{Cell, RefCell};
    use std::io;

    /// A window on the stand-in desktop.
    #[derive(Debug, Clone, PartialEq)]
    struct Win {
        address: String,
        pid: u32,
        class: String,
        title: String,
        workspace: String,
        screen: usize,
        floating: bool,
        pinned: bool,
        full: u8,
        /// What the app was told about full screen.
        told_full: u8,
        /// The windows that are tabs with it, itself among them.
        group: Vec<String>,
        at: [f64; 2],
        size: [f64; 2],
        tags: Vec<String>,
        opacity: [String; 2],
        /// Omarchy made it float, as its workspace does.
        floated: bool,
    }

    /// Stands in for Hyprland 0.57 with two screens of 1280 by 800, as far as
    /// the lines of this module go. It does what its source says it does: a
    /// pinned window has to float, leaving full screen names the kind, an
    /// address nobody has is `ok`. Any other line fails the test.
    struct Desk {
        wins: RefCell<Vec<Win>>,
        /// The workspace each screen shows.
        shows: RefCell<Vec<i64>>,
        screen: Cell<usize>,
        before: Cell<i64>,
        /// The share of the first of two tiled windows.
        split: Cell<f64>,
        /// The tiles are one above the other.
        stacked: Cell<bool>,
        /// The scratchpad lies over the first screen.
        scratch: Cell<bool>,
        /// Omarchy's numbers for workspaces are there.
        omarchy: Cell<bool>,
        dock: Cell<bool>,
        /// The workspace where Omarchy lets every window float.
        floats: Cell<&'static str>,
        /// The layout that scrolls. `0xa` stays where it is and the others move.
        scrolls: Cell<bool>,
        /// Says `ok` and does nothing.
        deaf: Cell<bool>,
        /// Refuses lines that hold this.
        refuses: Cell<&'static str>,
        /// `0xa` went out of view, and the keyboard went to another window.
        left: Cell<bool>,
        /// The box is open. Hyprland gives no window the keyboard then.
        boxed: Cell<bool>,
        /// The keyboard is with `0xa` on the other screen.
        astray: Cell<bool>,
        /// The tab that is shown of a group.
        front: RefCell<String>,
        /// What goes on after the change.
        started: RefCell<Vec<String>>,
        keys: RefCell<String>,
        sent: RefCell<Vec<String>>,
        paths: Paths,
    }

    const SCREENS: [&str; 2] = ["eDP-1", "DP-2"];
    const SUPER_W: &str = r#"{"modmask":64,"submap":"","key":"W","description":"Close window"}"#;

    impl Desk {
        /// Two tiled windows on workspace 1, the first in use.
        fn new() -> Desk {
            let desk = Desk {
                wins: RefCell::default(),
                shows: RefCell::new(vec![1, 11]),
                screen: Cell::new(0),
                before: Cell::new(0),
                split: Cell::new(0.5),
                stacked: Cell::new(false),
                scratch: Cell::new(false),
                omarchy: Cell::new(true),
                dock: Cell::new(true),
                floats: Cell::new("none"),
                scrolls: Cell::new(false),
                deaf: Cell::new(false),
                refuses: Cell::new("nothing is refused"),
                left: Cell::new(false),
                boxed: Cell::new(false),
                astray: Cell::new(false),
                front: RefCell::default(),
                started: RefCell::default(),
                keys: RefCell::new(SUPER_W.into()),
                sent: RefCell::default(),
                paths: temp_paths(),
            };
            let file = desk.paths.app_dirs[0].join("firefox.desktop");
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "[Desktop Entry]\nType=Application\nName=Firefox\nExec=firefox %u\n").unwrap();
            desk.open("0xa", "firefox", "1").open("0xb", "foot", "1");
            desk
        }

        fn open(&self, address: &str, class: &str, workspace: &str) -> &Desk {
            let pid = 100 + self.wins.borrow().len() as u32;
            self.wins.borrow_mut().push(Win {
                address: address.into(),
                pid,
                class: class.into(),
                title: format!("About {class}"),
                workspace: workspace.into(),
                screen: 0,
                floating: false,
                pinned: false,
                full: 0,
                told_full: 0,
                group: Vec::new(),
                at: [300.0, 200.0],
                size: [600.0, 400.0],
                tags: Vec::new(),
                opacity: ["1".into(), "1".into()],
                floated: false,
            });
            self.tile();
            self
        }

        fn win(&self, address: &str) -> Win {
            self.wins.borrow().iter().find(|win| win.address == address).unwrap().clone()
        }

        fn id(&self) -> WindowId {
            hypr::windows(self).unwrap().into_iter().find(|window| window.id.address == "0xa").unwrap().id
        }

        fn edit(&self, address: &str, edit: impl FnOnce(&mut Win)) -> &Desk {
            edit(self.wins.borrow_mut().iter_mut().find(|win| win.address == address).unwrap());
            self.tile();
            self
        }

        /// Side by side or one above the other, in the order of the list, under a
        /// bar of 26.
        fn tile(&self) {
            let mut wins = self.wins.borrow_mut();
            let mut spaces: Vec<String> = wins.iter().map(|win| win.workspace.clone()).collect();
            spaces.dedup();
            for space in spaces {
                let is_first = |win: &Win| win.group.first().is_none_or(|first| *first == win.address);
                let mut tiled: Vec<&mut Win> = wins.iter_mut().filter(|win| !win.floating && win.workspace == space && is_first(win)).collect();
                let count = tiled.len();
                let (stacked, mut x) = (self.stacked.get(), 0.0);
                for (n, win) in tiled.iter_mut().enumerate() {
                    let share = match (count, n) {
                        (2, 0) => self.split.get(),
                        (2, _) => 1.0 - self.split.get(),
                        _ => 1.0 / count as f64,
                    };
                    let left = 1280.0 * win.screen as f64;
                    (win.at, win.size) = match stacked {
                        true => ([left, 26.0 + f64::round(774.0 * x)], [1280.0, f64::round(774.0 * share)]),
                        false => ([left + 1280.0 * x, 26.0], [1280.0 * share, 774.0]),
                    };
                    x += share;
                }
                let scrolled = tiled.iter().find(|win| self.scrolls.get() && win.address == "0xa").map(|win| win.at[0] - 17.0);
                tiled.iter_mut().for_each(|win| win.at[0] -= scrolled.unwrap_or(0.0));
            }
            // The tabs of a group are in one place.
            let places: Vec<(String, [f64; 2], [f64; 2])> = wins.iter().map(|win| (win.address.clone(), win.at, win.size)).collect();
            for win in wins.iter_mut().filter(|win| win.group.len() > 1) {
                if let Some((_, at, size)) = places.iter().find(|(address, ..)| *address == win.group[0]) {
                    (win.at, win.size) = (*at, *size);
                }
            }
        }

        /// The second screen has the second ten, while there is one.
        fn screen_of(&self, workspace: i64) -> usize {
            usize::from(workspace > 10).min(self.shows.borrow().len() - 1)
        }

        fn show(&self, workspace: i64) {
            let screen = self.screen_of(workspace);
            self.screen.set(screen);
            self.left.set(false);
            let mut shows = self.shows.borrow_mut();
            if shows[screen] != workspace {
                self.before.set(shows[screen]);
                shows[screen] = workspace;
            }
        }

        fn is_seen(&self, win: &Win) -> bool {
            self.shows.borrow().iter().any(|shown| shown.to_string() == win.workspace)
        }

        fn view(&self) -> i64 {
            self.shows.borrow()[self.screen.get()]
        }

        /// `0xa` is the window in use where it is in view and did not leave, and
        /// else the first.
        fn clients(&self, only_active: bool) -> String {
            let view = self.view().to_string();
            let wins = self.wins.borrow();
            let in_view = || wins.iter().filter(|win| win.workspace == view);
            let is_it = |win: &&Win| (win.address == "0xa") != self.left.get();
            let active = in_view().find(is_it).or(in_view().next()).map(|win| win.address.as_str());
            let mut all = wins.iter().map(|win| {
                let id = win.workspace.parse::<i64>().unwrap_or(-98);
                let left = 1280.0 * win.screen as f64;
                let (at, size) = match win.full {
                    0 => (win.at, win.size),
                    1 => ([left, 26.0], [1280.0, 774.0]),
                    _ => ([left, 0.0], [1280.0, 800.0]),
                };
                json!({ "address": win.address, "pid": win.pid, "class": win.class, "title": win.title, "monitor": win.screen,
                    "workspace": { "id": id, "name": win.workspace }, "floating": win.floating, "pinned": win.pinned, "fullscreen": win.full,
                    "fullscreenClient": win.full.max(win.told_full), "grouped": win.group,
                    "at": at.map(|n| n as i64), "size": size.map(|n| n as i64), "tags": win.tags, "focusHistoryID": i64::from(Some(win.address.as_str()) != active) })
            });
            if only_active {
                let active = all.find(|win| win["focusHistoryID"] == 0);
                active.unwrap_or(json!({})).to_string()
            } else {
                json!(all.collect::<Vec<_>>()).to_string()
            }
        }

        fn answer(&self, request: &str) -> String {
            let screens = || {
                let shows = self.shows.borrow();
                let screen = |n: usize| {
                    json!({ "id": n, "name": SCREENS[n], "focused": n == self.screen.get(), "activeWorkspace": { "id": shows[n] },
                        "specialWorkspace": { "name": if self.scratch.get() && n == 0 { SCRATCHPAD } else { "" } },
                        "width": 1920, "height": 1200, "scale": 1.5, "transform": 0, "x": 1280 * n, "y": 0, "reserved": [0, 26, 0, 0] })
                };
                json!((0..shows.len()).map(screen).collect::<Vec<_>>()).to_string()
            };
            match request {
                "j/activewindow" if self.astray.get() => {
                    let first = self.screen.replace(0);
                    let window = self.clients(true);
                    self.screen.set(first);
                    window
                }
                "j/activewindow" => self.clients(true),
                "j/clients" => self.clients(false),
                "j/monitors" => screens(),
                "j/layers" => {
                    let layers = if self.boxed.get() { json!([{ "namespace": "makase-kept" }]) } else { json!([]) };
                    json!({ "eDP-1": { "levels": { "0": [{ "namespace": "makase-kept" }], "3": layers } } }).to_string()
                }
                "j/activeworkspace" => json!({ "id": self.view() }).to_string(),
                "j/binds" => format!("[{}]", self.keys.borrow()),
                "j/workspaces" => {
                    let mut ids: Vec<i64> = self.wins.borrow().iter().filter_map(|win| win.workspace.parse().ok()).collect();
                    ids.extend(self.shows.borrow().iter());
                    let space = |id: i64| json!({ "id": id, "monitor": SCREENS[self.screen_of(id)] });
                    json!(ids.into_iter().map(space).collect::<Vec<_>>()).to_string()
                }
                _ => {
                    let prop = request.strip_prefix("getprop address:").and_then(|rest| rest.split_once(' '));
                    let (address, prop) = prop.unwrap_or_else(|| panic!("`{request}` is no request of this module"));
                    let both = self.win(address).opacity;
                    both[usize::from(prop == "opacity_inactive")].clone()
                }
            }
        }

        /// The fields of the table in a line of Lua.
        fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
            let (_, rest) = line.split_once(&format!("{name}="))?;
            Some(rest.split([',', '}']).next()?.trim_matches('"'))
        }

        fn obey(&self, line: &str) -> String {
            let ok = || "ok".to_string();
            if line.contains(self.refuses.get()) {
                return "warning: =[C]:-1: Hyprland does not want to".into();
            }
            if line.contains("o.workspaces") && !self.omarchy.get() {
                return "error: attempt to index a nil value (global 'o')".into();
            }
            if self.deaf.get() {
                return ok();
            }
            let base = self.screen.get() as i64 * 10;
            if let Some(n) = line.strip_prefix("o.workspaces.focus(").and_then(|rest| rest.strip_suffix(')')) {
                self.show(base + n.parse::<i64>().unwrap());
                return ok();
            }
            if line == TOGGLE_SCRATCH {
                self.scratch.set(!self.scratch.get());
                return ok();
            }
            if line == TURN_SPLIT {
                self.stacked.set(!self.stacked.get());
                self.tile();
                return ok();
            }
            if let Some(rest) = line.strip_prefix("hl.dsp.focus({") {
                return self.focus(rest);
            }
            if let Some(rest) = line.strip_prefix("hl.dsp.group.") {
                return self.regroup(rest);
            }
            let (verb, rest) = line
                .strip_prefix("hl.dsp.window.")
                .and_then(|rest| rest.split_once("({"))
                .unwrap_or_else(|| panic!("{line}"));
            let address = rest.rsplit_once("window=\"address:").unwrap_or_else(|| panic!("{line} names no window")).1;
            let address = address.strip_suffix("\"})").unwrap_or_else(|| panic!("{line} does not end with the window"));
            let Some(n) = self.wins.borrow().iter().position(|win| win.address == address) else {
                return ok();
            };
            if let Some(side) = Desk::field(rest, "into_group") {
                return self.join(address, side);
            }
            if Desk::field(rest, "out_of_group").is_some() {
                return self.leave(address);
            }
            let on = Desk::field(rest, "action") == Some("enable");
            let number = |name: &str| Desk::field(rest, name).and_then(|n| n.parse::<f64>().ok());
            let answer = {
                let mut wins = self.wins.borrow_mut();
                let pid = wins[n].pid;
                let win = &mut wins[n];
                match verb {
                    "close" => {
                        wins.remove(n);
                        ok()
                    }
                    "kill" => {
                        wins.retain(|win| win.pid != pid);
                        ok()
                    }
                    "fullscreen" => {
                        let mode = if Desk::field(rest, "mode") == Some("maximized") { 1 } else { 2 };
                        match Desk::field(rest, "action") {
                            // `binds:allow_pin_fullscreen` is off.
                            Some("set") if win.pinned => {}
                            Some("set") => win.full = mode,
                            Some("unset") if win.full == mode => win.full = 0,
                            _ => {}
                        }
                        ok()
                    }
                    "fullscreen_state" => {
                        assert_eq!(Desk::field(rest, "internal"), Some("0"), "{line}");
                        win.told_full = Desk::field(rest, "client").unwrap().parse().unwrap();
                        ok()
                    }
                    "tag" => {
                        let tag = Desk::field(rest, "tag").unwrap();
                        win.tags.retain(|one| *one != tag[1..]);
                        if let Some(tag) = tag.strip_prefix('+') {
                            win.tags.push(tag.into());
                        }
                        ok()
                    }
                    "alter_zorder" => ok(),
                    "float" => {
                        if win.floating != on {
                            (win.floating, win.pinned) = (on, false);
                            if on {
                                (win.at, win.size) = ([300.0, 200.0], [600.0, 400.0]);
                            } else {
                                // A tile of its own is the last one.
                                let win = wins.remove(n);
                                wins.push(win);
                            }
                        }
                        ok()
                    }
                    "pin" if !win.floating || win.full > 0 => "warning: =[C]:-1: Window does not qualify to be pinned".into(),
                    "pin" => {
                        win.pinned = on;
                        win.workspace = self.view().to_string();
                        ok()
                    }
                    "center" if !win.floating || win.full > 0 => "info: =[C]:-1: No floating window found".into(),
                    "center" => {
                        win.at = [1280.0 * win.screen as f64 + (1280.0 - win.size[0]) / 2.0, 26.0 + (774.0 - win.size[1]) / 2.0];
                        ok()
                    }
                    "resize" if win.full > 0 => "warning: =[C]:-1: Window is fullscreen".into(),
                    "resize" => {
                        let (x, y) = (number("x").unwrap(), number("y").unwrap());
                        let by = if rest.contains("relative=true") { [x, y] } else { [x - win.size[0], y - win.size[1]] };
                        if win.floating {
                            for axis in 0..2 {
                                win.size[axis] += by[axis];
                                win.at[axis] -= by[axis] / 2.0;
                            }
                        } else {
                            // The line between two windows moves, whichever asks.
                            let by = if self.stacked.get() { by[1] / 774.0 } else { by[0] / 1280.0 };
                            self.split.set((self.split.get() + by).clamp(0.05, 0.95));
                        }
                        ok()
                    }
                    "move" if Desk::field(rest, "x").is_some() => {
                        win.at = [number("x").unwrap(), number("y").unwrap()];
                        ok()
                    }
                    "move" => {
                        let to = match (Desk::field(rest, "workspace"), Desk::field(rest, "monitor")) {
                            (Some(number), _) if number.starts_with("tostring") => {
                                let (_, n) = rest.split_once("hl.get_active_monitor(),").unwrap();
                                (base + n.split(')').next().unwrap().parse::<i64>().unwrap()).to_string()
                            }
                            (Some(to), _) => to.to_string(),
                            (_, Some(screen)) => self.shows.borrow()[usize::from(screen == "DP-2")].to_string(),
                            _ => panic!("{line}"),
                        };
                        if !(win.pinned && to.starts_with("special:")) {
                            let screen = to.parse().map_or(win.screen, |id| self.screen_of(id));
                            win.at[0] += 1280.0 * (screen as f64 - win.screen as f64);
                            (win.workspace, win.screen) = (to.clone(), screen);
                            if rest.contains("follow=true") {
                                self.show(to.parse().unwrap());
                                self.left.set(self.boxed.get());
                            }
                            if to == self.floats.get() && !win.floating {
                                (win.floating, win.floated, win.at, win.size) = (true, true, [230.0, 128.0], [820.0, 544.0]);
                            } else if to != self.floats.get() && win.floated && !to.starts_with("special:") {
                                (win.floating, win.floated) = (false, false);
                            }
                            let win = wins.remove(n);
                            if win.address == "0xa" && to != self.view().to_string() {
                                self.left.set(true);
                            }
                            wins.push(win);
                        }
                        ok()
                    }
                    "swap" if win.full > 0 => "warning: =[C]:-1: Can't swap fullscreen window".into(),
                    "swap" => {
                        // The next screen goes on where this one ends.
                        let mut tiles: Vec<usize> = (0..wins.len()).filter(|n| !wins[*n].floating && self.is_seen(&wins[*n])).collect();
                        tiles.sort_by_key(|n| wins[*n].screen);
                        let here = tiles.iter().position(|tile| *tile == n);
                        let other = match (Desk::field(rest, "direction"), Desk::field(rest, "target")) {
                            (_, Some(target)) => wins.iter().position(|win| format!("address:{}", win.address) == target),
                            (Some("l" | "u"), _) => here.and_then(|here| here.checked_sub(1)).map(|before| tiles[before]),
                            (Some("r" | "d"), _) => here.and_then(|here| tiles.get(here + 1).copied()),
                            _ => None,
                        };
                        match other {
                            Some(other) => {
                                let space = |win: &Win| (win.workspace.clone(), win.screen);
                                let (this, that) = (space(&wins[n]), space(&wins[other]));
                                (wins[n].workspace, wins[n].screen) = that;
                                (wins[other].workspace, wins[other].screen) = this;
                                wins.swap(n, other);
                                ok()
                            }
                            None => "info: =[C]:-1: No window to swap with in that direction".into(),
                        }
                    }
                    "set_prop" => {
                        let inactive = Desk::field(rest, "prop") == Some("opacity_inactive");
                        win.opacity[usize::from(inactive)] = Desk::field(rest, "value").unwrap().into();
                        ok()
                    }
                    _ => panic!("{line}"),
                }
            };
            self.tile();
            answer
        }

        /// Each of them knows all of them.
        fn group(&self, addresses: &[&str]) -> &Desk {
            for win in self.wins.borrow_mut().iter_mut().filter(|win| addresses.contains(&win.address.as_str())) {
                win.group = words(addresses);
            }
            self.tile();
            self
        }

        fn regroup(&self, rest: &str) -> String {
            let (verb, rest) = rest.split_once("({").unwrap();
            let address = Desk::field(rest, "window")
                .unwrap()
                .trim_end_matches(')')
                .trim_end_matches('"')
                .strip_prefix("address:")
                .unwrap()
                .to_string();
            let tabs = self.win(&address).group;
            match verb {
                "toggle" if tabs.is_empty() => {
                    self.group(&[&address]);
                }
                "toggle" => {
                    self.wins
                        .borrow_mut()
                        .iter_mut()
                        .filter(|win| tabs.contains(&win.address))
                        .for_each(|win| win.group.clear());
                    self.tile();
                }
                "active" => {
                    let index: usize = Desk::field(rest, "index").unwrap().parse().unwrap();
                    *self.front.borrow_mut() = tabs[index - 1].clone();
                }
                _ => panic!("{verb}"),
            }
            "ok".into()
        }

        /// The group has to be right beside the window, on the side that is named.
        fn join(&self, address: &str, side: &str) -> String {
            let win = self.win(address);
            let axis = usize::from(["u", "d"].contains(&side));
            let touches = |other: &&Win| {
                let (before, after) = if ["l", "u"].contains(&side) { (*other, &win) } else { (&win, *other) };
                other.workspace == win.workspace && !other.floating && (before.at[axis] + before.size[axis] - after.at[axis]).abs() < 2.0
            };
            let tabs = self
                .wins
                .borrow()
                .iter()
                .find(|other| touches(other) && !other.group.is_empty())
                .map(|other| other.group.clone());
            if let Some(mut tabs) = tabs {
                let front = tabs.iter().position(|tab| *tab == *self.front.borrow());
                tabs.insert(front.map_or(tabs.len(), |front| front + 1), address.into());
                *self.front.borrow_mut() = address.into();
                self.group(&tabs.iter().map(String::as_str).collect::<Vec<_>>());
                // The one that came in has the keyboard.
                self.left.set(address != "0xa");
            }
            "ok".into()
        }

        /// It is a tile of its own then, and the group stays one.
        fn leave(&self, address: &str) -> String {
            let mut tabs = self.win(address).group;
            tabs.retain(|tab| tab != address);
            self.edit(address, |win| win.group.clear());
            self.group(&tabs.iter().map(String::as_str).collect::<Vec<_>>());
            "ok".into()
        }

        fn focus(&self, rest: &str) -> String {
            if Desk::field(rest, "window").is_some() {
                return "ok".into();
            }
            let screens = self.shows.borrow().len();
            match (Desk::field(rest, "workspace"), Desk::field(rest, "monitor")) {
                (Some("previous_per_monitor"), _) => {
                    if self.before.get() > 0 {
                        self.show(self.before.get());
                    }
                }
                (Some(step @ ("m+1" | "m-1")), _) => {
                    let mut ids: Vec<i64> = self.wins.borrow().iter().filter_map(|win| win.workspace.parse().ok()).collect();
                    ids.push(self.view());
                    ids.retain(|id| self.screen_of(*id) == self.screen.get());
                    ids.sort_unstable();
                    ids.dedup();
                    let here = ids.iter().position(|id| *id == self.view()).unwrap();
                    let step = if step == "m+1" { 1 } else { ids.len() - 1 };
                    self.show(ids[(here + step) % ids.len()]);
                }
                (Some(id), _) => self.show(id.parse().unwrap()),
                (_, Some("+1")) => self.screen.set((self.screen.get() + 1) % screens),
                (_, Some(name)) => self.screen.set(usize::from(name == "DP-2")),
                _ => panic!("{rest}"),
            }
            "ok".into()
        }

        fn sent(&self) -> String {
            self.sent.borrow().join("\n")
        }
    }

    impl System for Desk {
        fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
            if program == LAYOUT || program == "omarchy" {
                let says = |stdout: &str| {
                    Ok(Output {
                        ok: true,
                        stdout: stdout.into(),
                        ..Default::default()
                    })
                };
                return match program {
                    LAYOUT => says(if args[0] == self.floats.get() { "floating\n" } else { "dwindle\n" }),
                    _ => says(if self.dock.get() { "first-app\n" } else { "off\n" }),
                };
            }
            self.sent.borrow_mut().push(format!("{program} {}", args[0]));
            if (program, args[0].as_str()) == (WIDTH, "save") {
                let window = hypr::active(self).unwrap().unwrap();
                let file = width_file(&window, &self.paths).unwrap();
                if !self.deaf.get() {
                    std::fs::create_dir_all(file.parent().unwrap())?;
                    std::fs::write(file, format!("{}\n", window.size[0]))?;
                }
                return Ok(Output { ok: true, ..Default::default() });
            }
            assert_eq!((program, args.len()), (MINIMIZE, 1));
            if self.dock.get() && !self.win(&args[0]).pinned {
                self.edit(&args[0], |win| {
                    win.tags = vec![format!("omarchy-minimized-from-{}", win.workspace)];
                    win.workspace = MINIMIZED.into();
                });
                self.left.set(args[0] == "0xa" || self.left.get());
            }
            Ok(Output { ok: true, ..Default::default() })
        }

        fn detach(&self, program: &str, args: &[String]) -> io::Result<()> {
            self.started.borrow_mut().push(format!("{program} {}", args.join(" ")));
            self.left.set(self.left.get() && args[0] != "focus-new");
            Ok(())
        }

        fn hypr(&self, request: &str) -> io::Result<String> {
            Ok(match request.strip_prefix("dispatch ") {
                Some(line) => {
                    self.sent.borrow_mut().push(line.into());
                    self.obey(line)
                }
                None => self.answer(request),
            })
        }
    }

    fn planned(card: &str, with: &[&str], desk: &Desk) -> Planned {
        plan(&Deed::of(card, &words(with), None).unwrap(), desk, &desk.paths).unwrap()
    }

    /// Why there is nothing to run.
    fn already(card: &str, with: &[&str], desk: &Desk) -> String {
        let planned = planned(card, with, desk);
        assert_eq!(planned.detail, "", "{card}");
        planned.already.unwrap_or_else(|| panic!("{card} would run"))
    }

    /// Plans, takes note of the way back and runs, as `apply` does.
    fn apply(card: &str, with: &[&str], desk: &Desk) -> Result<Back, String> {
        let (with, paths) = (words(with), &desk.paths);
        let planned = plan(&Deed::of(card, &with, None).unwrap(), desk, paths).unwrap();
        assert_eq!(planned.already, None, "{card}");
        assert!(desk.sent.borrow().is_empty(), "a plan changes nothing");
        let deed = Deed::of(card, &with, planned.on.as_ref()).unwrap();
        let way = way_back(&deed, desk, paths).unwrap();
        Ok(run(&deed, desk, paths)?.back.unwrap_or(way))
    }

    fn undo(way: &Back, desk: &Desk) -> Result<(), String> {
        // Through the journal and back.
        let way: Back = serde_json::from_str(&json!(way).to_string()).unwrap();
        let Back::Deed { owner, what, on, was } = way else { panic!("{way:?}") };
        if owner == "apps" {
            return apps::back(&what, on.as_ref(), &was, desk, &desk.paths);
        }
        assert_eq!(owner, "window");
        back(&what, on.as_ref(), &was, desk, &desk.paths)
    }

    /// Runs a card on window `0xa`, looks at it, and undoes it. Everything has
    /// to be as it was.
    fn there_and_back(card: &str, with: &[&str], desk: &Desk, look: impl Fn(&Win)) -> String {
        let all = |desk: &Desk| {
            let mut wins: Vec<Win> = desk.wins.borrow().iter().map(|win| Win { tags: Vec::new(), ..win.clone() }).collect();
            wins.sort_by(|one, other| one.address.cmp(&other.address));
            (wins, desk.shows.borrow().clone(), desk.screen.get())
        };
        let before = all(desk);
        let way = apply(card, with, desk).unwrap_or_else(|why| panic!("{card}: {why}"));
        let sent = desk.sent();
        look(&desk.win("0xa"));
        assert_ne!(all(desk), before, "{card} changed nothing");
        undo(&way, desk).unwrap_or_else(|why| panic!("{card}, back: {why}"));
        assert_eq!(all(desk), before, "{card}");
        desk.sent.borrow_mut().clear();
        sent
    }

    fn floating(desk: &Desk) -> &Desk {
        desk.edit("0xa", |win| (win.floating, win.at, win.size) = (true, [40.0, 60.0], [500.0, 300.0]))
    }

    #[test]
    fn full_screen_goes_on_off_and_back() {
        let desk = Desk::new();
        let sent = there_and_back("window.full", &[], &desk, |win| assert_eq!(win.full, 2));
        assert_eq!(sent, r#"hl.dsp.window.fullscreen({mode="fullscreen",action="set",window="address:0xa"})"#);
        there_and_back("window.max", &[], &desk, |win| assert_eq!(win.full, 1));
        for full in [1, 2] {
            desk.edit("0xa", |win| win.full = full);
            there_and_back("window.unfull", &[], &desk, |win| assert_eq!(win.full, 0));
        }
        assert_eq!(already("window.full", &[], &desk), "This window is full screen already.");
        there_and_back("window.max", &[], &desk, |win| assert_eq!(win.full, 1));
        desk.edit("0xa", |win| win.full = 1);
        assert_eq!(already("window.max", &[], &desk), "This window fills the screen already.");
        desk.edit("0xa", |win| win.full = 0);
        assert_eq!(already("window.unfull", &[], &desk), "This window is not full screen.");
    }

    #[test]
    fn a_tile_floats_and_gets_its_old_tile_back() {
        let desk = Desk::new();
        // An uneven split comes back too.
        desk.split.set(0.7);
        desk.tile();
        there_and_back("window.float", &[], &desk, |win| assert!(win.floating));
        there_and_back("window.pin", &[], &desk, |win| assert!(win.floating && win.pinned));
        assert_eq!(already("window.tile", &[], &desk), "This window is tiled already.");

        // The window that had the other tile is gone, so there is no old place.
        let way = apply("window.float", &[], &desk).unwrap();
        desk.wins.borrow_mut().retain(|win| win.address == "0xa");
        undo(&way, &desk).unwrap();
        assert!(!desk.win("0xa").floating);

        // It had all the room, and now there are two. Undo squashes nobody.
        desk.sent.borrow_mut().clear();
        desk.split.set(0.5);
        let way = apply("window.float", &[], &desk).unwrap();
        desk.open("0xc", "gimp", "1");
        undo(&way, &desk).unwrap();
        assert_eq!([desk.win("0xa").size[0].round(), desk.win("0xc").size[0].round()], [640.0, 640.0]);
    }

    #[test]
    fn a_workspace_where_windows_float_is_no_trap() {
        let desk = Desk::new();
        // From a tile to a place where it floats.
        desk.floats.set("4");
        there_and_back("window.to_ws", &["4"], &desk, |win| assert!(win.floating && win.floated));
        // And from there to a tile.
        desk.floats.set("1");
        desk.edit("0xa", |win| win.floated = true);
        floating(&desk);
        there_and_back("window.to_ws", &["4"], &desk, |win| assert!(!win.floating));
        // Hyprland only pins a window that floats.
        desk.edit("0xa", |win| win.pinned = true);
        let way = apply("window.to_ws", &["4"], &desk).unwrap();
        assert!(!desk.win("0xa").floating);
        undo(&way, &desk).unwrap();
        let back = desk.win("0xa");
        assert!(back.floating && back.pinned);
        assert_eq!((back.workspace.as_str(), back.at, back.size), ("1", [40.0, 60.0], [500.0, 300.0]));
    }

    #[test]
    fn a_floating_window_goes_back_to_its_place() {
        let desk = Desk::new();
        floating(&desk);
        there_and_back("window.tile", &[], &desk, |win| assert!(!win.floating));
        there_and_back("window.center", &[], &desk, |win| assert_eq!(win.at, [390.0, 263.0]));
        let sent = there_and_back("window.bigger", &[], &desk, |win| assert_eq!(win.size, [600.0, 400.0]));
        assert_eq!(sent, r#"hl.dsp.window.resize({x=100,y=100,relative=true,window="address:0xa"})"#);
        there_and_back("window.smaller", &[], &desk, |win| assert_eq!(win.size, [400.0, 200.0]));
        there_and_back("window.pin", &[], &desk, |win| assert!(win.pinned));
        assert_eq!(already("window.float", &[], &desk), "This window floats already.");
        assert_eq!(already("window.unpin", &[], &desk), "This window is not kept on top.");

        // The user put it elsewhere since. That is not the pin's to undo.
        let way = apply("window.pin", &[], &desk).unwrap();
        desk.edit("0xa", |win| win.at = [7.0, 70.0]);
        assert_eq!(already("window.pin", &[], &desk), "This window stays on top already.");
        undo(&way, &desk).unwrap();
        assert_eq!((desk.win("0xa").pinned, desk.win("0xa").at), (false, [7.0, 70.0]));

        desk.sent.borrow_mut().clear();
        apply("window.center", &[], &desk).unwrap();
        assert_eq!(already("window.center", &[], &desk), "This window is in the center already.");
    }

    #[test]
    fn a_tile_floats_to_get_to_the_center() {
        let desk = Desk::new();
        let sent = there_and_back("window.center", &[], &desk, |win| {
            assert!(win.floating);
            assert!((win.at[0] + win.size[0] / 2.0 - 640.0).abs() <= CLOSE_BY as f64, "{:?}", win.at);
        });
        assert!(sent.starts_with(r#"hl.dsp.window.float({action="enable","#) && sent.contains("window.center("), "{sent}");
        assert!(planned("window.center", &[], &desk).detail.ends_with("for every tile."));
    }

    #[test]
    fn undo_pins_again_after_a_tile() {
        let desk = Desk::new();
        floating(&desk).edit("0xa", |win| win.pinned = true);
        there_and_back("window.tile", &[], &desk, |win| assert!(!win.floating && !win.pinned));
        there_and_back("window.unpin", &[], &desk, |win| assert!(win.floating && !win.pinned));
        there_and_back("window.to_ws", &["4"], &desk, |win| assert!(!win.pinned && win.workspace == "4"));
        there_and_back("window.min", &[], &desk, |win| assert_eq!(win.workspace, MINIMIZED));
        // Hyprland says `ok` to full screen for a pinned window, and that is all.
        for (card, full) in [("window.full", 2), ("window.max", 1)] {
            let sent = there_and_back(card, &[], &desk, |win| assert!(!win.pinned && win.full == full));
            assert!(sent.starts_with(r#"hl.dsp.window.pin({action="disable","#), "{sent}");
        }
        let detail = planned("window.full", &[], &desk).detail;
        assert!(detail.starts_with(r#"hl.dsp.window.pin({action="disable","#), "{detail}");
    }

    #[test]
    fn a_size_goes_back_with_how_the_window_stood() {
        for card in ["window.bigger", "window.smaller", "window.center"] {
            let desk = Desk::new();
            floating(&desk);
            let before = desk.win("0xa");
            let way = apply(card, &[], &desk).unwrap();
            // The user tiled it since. A tile does not get the size of a floating window.
            desk.edit("0xa", |win| win.floating = false);
            undo(&way, &desk).unwrap();
            assert_eq!(desk.win("0xa"), before, "{card}");
        }
        let desk = Desk::new();
        let before = desk.win("0xa");
        let way = apply("window.bigger", &[], &desk).unwrap();
        desk.edit("0xa", |win| (win.floating, win.at, win.size) = (true, [40.0, 60.0], [500.0, 300.0]));
        undo(&way, &desk).unwrap();
        assert_eq!((desk.win("0xa").floating, desk.win("0xa").size), (false, before.size));
    }

    #[test]
    fn full_screen_goes_out_of_the_way_and_comes_back() {
        for full in [1, 2] {
            let desk = Desk::new();
            desk.edit("0xa", |win| win.full = full);
            for card in ["window.pin", "window.right", "window.bigger", "window.float"] {
                let sent = there_and_back(card, &[], &desk, |win| assert_eq!(win.full, 0, "{card}"));
                assert!(sent.starts_with("hl.dsp.window.fullscreen({mode="), "{card}: {sent}");
            }
            // Before it leaves full screen it only tells the place of the screen.
            let on = desk.id();
            let Ok(Back::Deed { was, .. }) = way_back(&Deed::of("window.float", &[], Some(&on)).unwrap(), &desk, &temp_paths()) else {
                panic!()
            };
            assert_eq!(was, json!({ "floating": false, "full": full }));
            floating(&desk).edit("0xa", |win| win.full = full);
            for card in ["window.tile", "window.center"] {
                there_and_back(card, &[], &desk, |win| assert_eq!(win.full, 0, "{card}"));
            }
        }
    }

    #[test]
    fn a_tile_grows_whichever_side_it_is_on() {
        let desk = Desk::new();
        there_and_back("window.bigger", &[], &desk, |win| assert_eq!(win.size[0], 740.0));
        there_and_back("window.smaller", &[], &desk, |win| assert_eq!(win.size[0], 540.0));
        // Now the other one is the first. Hyprland shrinks the second for +100.
        desk.wins.borrow_mut().reverse();
        desk.tile();
        assert_eq!(desk.win("0xa").at[0], 640.0);
        there_and_back("window.bigger", &[], &desk, |win| assert_eq!(win.size[0], 740.0));
        there_and_back("window.smaller", &[], &desk, |win| assert_eq!(win.size[0], 540.0));
        desk.wins.borrow_mut().retain(|win| win.address == "0xa");
        assert!(already("window.bigger", &[], &desk).starts_with("This is the only tiled window"));
    }

    #[test]
    fn a_tile_gets_wider_only_where_one_is_beside_it() {
        let size = |card: &str, desk: &Desk| {
            there_and_back(card, &[], desk, |win| {
                let (before, now) = (if card.ends_with("er") && desk.stacked.get() { 387.0 } else { 640.0 }, win.size);
                let axis = usize::from(desk.stacked.get());
                let grows = ["window.wider", "window.taller"].contains(&card);
                assert_eq!(now[axis] > before, grows, "{card}: {now:?}");
            })
        };
        let desk = Desk::new();
        size("window.wider", &desk);
        size("window.narrower", &desk);
        assert_eq!(already("window.taller", &[], &desk), "No window is above or below this one, so it is as tall as it gets.");
        desk.stacked.set(true);
        desk.edit("0xa", |_| {});
        size("window.taller", &desk);
        size("window.shorter", &desk);
        assert_eq!(already("window.wider", &[], &desk), "No window is beside this one, so it is as wide as it gets.");
        // One that floats has no neighbours to ask.
        let sent = there_and_back("window.wider", &[], floating(&desk), |win| assert_eq!(win.size, [600.0, 300.0]));
        assert!(sent.starts_with("hl.dsp.window.resize({x=100,y=0,relative=true,"), "{sent}");
    }

    #[test]
    fn two_tiles_share_the_room_and_change_places() {
        let desk = Desk::new();
        assert_eq!(already("window.even", &[], &desk), "The two windows have the same size already.");
        assert_eq!(
            already("window.beside", &[], &desk),
            "The windows are side by side already, firefox on the left and foot on the right."
        );
        desk.split.set(0.3);
        desk.edit("0xa", |_| {});
        there_and_back("window.even", &[], &desk, |win| assert_eq!(win.size[0], 640.0));
        for card in ["window.split", "window.stacked"] {
            let sent = there_and_back(card, &[], &desk, |win| assert_eq!(win.size[0], 1280.0));
            assert_eq!(sent, TURN_SPLIT);
        }
        there_and_back("window.swap", &[], &desk, |win| assert!(win.at[0] > 0.0));
        desk.open("0xc", "gimp", "1");
        for card in ["window.even", "window.stacked", "window.swap"] {
            assert!(already(card, &[], &desk).starts_with("There are more than two windows here."), "{card}");
        }
        for address in ["0xb", "0xc"] {
            desk.edit(address, |win| win.workspace = "2".into());
        }
        assert_eq!(already("window.split", &[], &desk), "This is the only tiled window here.");
    }

    #[test]
    fn a_split_is_only_turned_for_the_window_in_use() {
        let desk = Desk::new();
        let way = apply("window.split", &[], &desk).unwrap();
        desk.left.set(true);
        assert_eq!(undo(&way, &desk).unwrap_err(), "Another window is in use now, and only its split can be turned.");
        assert!(desk.stacked.get());
    }

    #[test]
    fn a_window_goes_to_a_workspace_without_a_number() {
        let desk = Desk::new();
        desk.open("0xc", "gimp", "2");
        for (card, to) in [("window.to_next", "2"), ("window.to_empty", "3"), ("window.to_scratch", SCRATCHPAD)] {
            there_and_back(card, &[], &desk, |win| assert_eq!(win.workspace, to, "{card}"));
        }
        assert_eq!(already("window.to_prev", &[], &desk), FIRST);
        desk.edit("0xb", |win| win.workspace = "2".into());
        assert_eq!(already("window.to_empty", &[], &desk), "This window has its workspace to itself already.");
    }

    #[test]
    fn the_window_of_an_app_that_is_named_is_changed() {
        const FIREFOX: &str = "firefox.desktop";
        let desk = Desk::new();
        // Another window is the one in use.
        desk.left.set(true);
        let plan = planned("app.to_ws", &[FIREFOX, "4"], &desk);
        assert_eq!((plan.says, plan.about.as_deref()), (words(&["Firefox", "4"]), Some("firefox: About firefox")));
        apply("app.to_ws", &[FIREFOX, "4"], &desk).unwrap();
        assert_eq!(desk.win("0xa").workspace, "4");
        assert_eq!(already("app.to_ws", &[FIREFOX, "4"], &desk), "Firefox is on workspace 4 already.");
        desk.sent.borrow_mut().clear();
        let way = apply("app.here", &[FIREFOX], &desk).unwrap();
        assert_eq!((desk.win("0xa").workspace.as_str(), desk.view()), ("1", 1));
        assert_eq!(already("app.here", &[FIREFOX], &desk), "Firefox is on this workspace already.");
        undo(&way, &desk).unwrap();
        assert_eq!(desk.win("0xa").workspace, "4");

        desk.wins.borrow_mut().retain(|win| win.class != "firefox");
        assert_eq!(already("app.min", &[FIREFOX], &desk), "Firefox is not open.");
        assert_eq!(already("app.min", &["spotify.desktop"], &desk), "Spotify is not installed.");
    }

    #[test]
    fn another_window_is_found_by_its_place_and_by_its_time() {
        let desk = Desk::new();
        let on = |card: &str| planned(card, &[], &desk).on.unwrap().address;
        assert_eq!((on("window.last"), on("window.next"), on("window.at_right")), ("0xb".into(), "0xb".into(), "0xb".into()));
        assert_eq!(already("window.at_left", &[], &desk), "There is no window on the left.");
        assert_eq!(already("window.at_bottom", &[], &desk), "There is no window below.");
        // The next one is of this workspace, and the last one can be anywhere.
        desk.wins.borrow_mut().swap(0, 1);
        desk.open("0xc", "gimp", "2");
        desk.edit("0xa", |_| {});
        assert_eq!((on("window.next"), on("window.at_left")), ("0xb".into(), "0xb".into()));
        desk.edit("0xb", |win| win.workspace = MINIMIZED.into());
        assert_eq!((on("window.last"), on("window.next")), ("0xc".into(), "0xc".into()));
        desk.edit("0xc", |win| win.workspace = MINIMIZED.into());
        assert_eq!(already("window.last", &[], &desk), "There is no other window.");
    }

    #[test]
    fn a_window_is_found_by_its_title_or_by_what_it_is() {
        let desk = Desk::new();
        desk.open("0xc", "obsidian", "2").edit("0xc", |win| win.title = "Council minutes, May".into());
        desk.open("0xd", "spotify", "3").edit("0xd", |win| win.title = "Blue in Green".into());
        desk.edit("0xa", |_| {});
        let on = |text: &str| planned("window.titled", &[text], &desk).on.map(|on| on.address);
        for (text, address) in [
            ("the council minutes to the front", "0xc"),
            ("the minute in it", "0xc"),
            ("the music on it", "0xd"),
            ("Blue in Green", "0xd"),
            ("the dictionary... spotify I think", "0xd"),
        ] {
            assert_eq!(on(text).as_deref(), Some(address), "{text}");
        }
        assert_eq!(planned("window.titled", &["the council minutes to the front"], &desk).says, ["council minutes"]);
        for text in ["the invoice in it", "council invoice", "it", "min"] {
            assert!(already("window.titled", &[text], &desk).starts_with("No open window has "), "{text}");
        }
        assert!(already("window.titled", &["firefox"], &desk).starts_with("That is the window you are in, "));
        desk.edit("0xb", |win| win.class = "gimp".into());
        assert_eq!(already("window.terminal", &[], &desk), "No terminal is open. To open one, type: open a terminal");
        desk.open("0xe", "com.mitchellh.ghostty", "2");
        assert_eq!(planned("window.terminal", &[], &desk).on.unwrap().address, "0xe");
    }

    #[test]
    fn the_scratchpad_comes_and_goes() {
        let desk = Desk::new();
        for shown in [true, false] {
            let way = apply(SCRATCH, &[], &desk).unwrap();
            assert_eq!(desk.scratch.get(), shown);
            undo(&way, &desk).unwrap();
            assert_eq!(desk.scratch.get(), !shown);
            undo(&way, &desk).unwrap();
            assert_eq!(desk.sent(), [TOGGLE_SCRATCH; 2].join("\n"), "it is back already");
            desk.sent.borrow_mut().clear();
            desk.scratch.set(shown);
        }
    }

    #[test]
    fn a_question_about_windows_gets_an_answer() {
        let desk = Desk::new();
        desk.open("0xc", "gimp", "3").edit("0xc", |win| win.workspace = MINIMIZED.into());
        let told = |card: &str, with: &[&str]| {
            tell(
                &Deed {
                    card: cards::find(card).unwrap(),
                    with: &words(with),
                    on: None,
                },
                &desk,
                &desk.paths,
            )
            .unwrap()
            .text
        };
        assert_eq!(told("ws.which", &[]), "You are on workspace 1.");
        assert_eq!(told("ws.what", &["1"]), "On workspace 1:\nfirefox: About firefox\nfoot: About foot");
        assert_eq!(told("ws.what", &["3"]), "Workspace 3 is empty.");
        assert_eq!(told("window.size", &[]), "This window is 640 pixels wide and 774 pixels high.");
        assert_eq!(told("window.is_full", &[]), "No, this window is not full screen.");
        assert_eq!(told("window.is_float", &[]), "No, this window is tiled.");
        assert_eq!(told("window.is_tab", &[]), "No, this window is in no group.");
        assert_eq!(told("window.minimized", &[]), "Minimized now:\ngimp: About gimp");
        assert_eq!(
            told("window.list", &[]),
            "Open now:\nfirefox: About firefox, workspace 1\nfoot: About foot, workspace 1\ngimp: About gimp, minimized"
        );
    }

    #[test]
    fn windows_become_tabs_and_their_own_again() {
        let desk = Desk::new();
        desk.open("0xc", "gimp", "1");
        let sent = there_and_back("window.tabs", &[], &desk, |win| assert_eq!(win.group.len(), 3));
        assert!(
            sent.starts_with("hl.dsp.group.toggle({window=\"address:0xa\"})\nhl.dsp.window.move({into_group=\"l\""),
            "{sent}"
        );
        desk.group(&["0xa", "0xb", "0xc"]);
        assert_eq!(already("window.tabs", &[], &desk), "The windows here are tabs already.");
        assert_eq!(already("window.join", &[], &desk), "This window is in a group already.");
        there_and_back("window.ungroup", &[], &desk, |win| assert_eq!(win.group, [""; 0]));
        there_and_back("window.leave_group", &[], &desk, |win| assert_eq!(win.group, [""; 0]));
        there_and_back("window.group_flip", &[], &desk, |win| assert_eq!(win.group, [""; 0]));

        let desk = Desk::new();
        for card in ["window.ungroup", "window.leave_group"] {
            assert_eq!(already(card, &[], &desk), "This window is in no group.");
        }
        there_and_back("window.group_on", &[], &desk, |win| assert_eq!(win.group, ["0xa"]));
        there_and_back("window.group_flip", &[], &desk, |win| assert_eq!(win.group, ["0xa"]));
        // With one other window it is clear which one is meant. That one becomes the group.
        there_and_back("window.join", &[], &desk, |win| assert_eq!(win.group, ["0xb", "0xa"]));
        there_and_back("window.join_side", &["right"], &desk, |win| assert_eq!(win.group, ["0xb", "0xa"]));
        assert_eq!(already("window.join_side", &["left"], &desk), "There is no window on the left.");
        assert_eq!(already("window.join_side", &["top"], &desk), "There is no window above.");
        desk.open("0xc", "gimp", "1");
        assert!(already("window.join", &[], &desk).starts_with("There is no group here."));
        desk.edit("0xa", |win| win.full = 2);
        assert!(already("window.tabs", &[], &desk).starts_with("This window is full screen."));
        desk.edit("0xa", |win| (win.full, win.floating) = (0, true));
        assert!(already("window.tabs", &[], &desk).starts_with("This window floats."));
    }

    #[test]
    fn a_tab_is_found_by_its_place_in_the_group() {
        let desk = Desk::new();
        assert!(already("window.tab_next", &[], &desk).starts_with("This window is in no group."));
        desk.open("0xc", "gimp", "1").group(&["0xa", "0xb", "0xc"]);
        let about = |card: &str, with: &[&str]| planned(card, with, &desk).about.unwrap();
        assert_eq!(about("window.tab_next", &[]), "foot: About foot");
        assert_eq!(about("window.tab_prev", &[]), "gimp: About gimp");
        assert_eq!(about("window.tab_go", &["3"]), "gimp: About gimp");
        assert_eq!(already("window.tab_go", &["1"], &desk), "This is tab 1 already.");
        assert_eq!(already("window.tab_go", &["4"], &desk), "This group has 3 tabs.");
        // The ones in the back are beside nothing.
        assert!(already("window.swap", &[], &desk).contains("only"), "{}", already("window.swap", &[], &desk));
    }

    #[test]
    fn a_window_gets_a_size_in_pixels() {
        let desk = Desk::new();
        there_and_back("window.width", &["800"], &desk, |win| assert_eq!(win.size[0].round(), 800.0));
        there_and_back("window.share", &["30"], &desk, |win| assert_eq!(win.size[0].round(), 384.0));
        there_and_back("window.wider_by", &["100"], &desk, |win| assert_eq!(win.size[0].round(), 740.0));
        there_and_back("window.narrower_by", &["200"], &desk, |win| assert_eq!(win.size[0].round(), 440.0));
        assert_eq!(already("window.width", &["640"], &desk), "This window is 640 pixels wide already.");
        assert!(already("window.height", &["500"], &desk).starts_with("No window is above or below this one"));
        // A tile has one of the two from the layout, so it floats for both.
        let sent = there_and_back("window.sized", &["800x600"], &desk, |win| assert_eq!((win.floating, win.size), (true, [800.0, 600.0])));
        assert!(sent.contains("float("), "{sent}");
        floating(&desk);
        there_and_back("window.height", &["500"], &desk, |win| assert_eq!(win.size, [500.0, 500.0]));
        there_and_back("window.sized", &["900x400"], &desk, |win| assert_eq!(win.size, [900.0, 400.0]));
        // A saved plan may hold anything.
        let (on, paths) = (desk.id(), &desk.paths);
        for with in ["0", "-5", "99999", "1;2"] {
            let with = words(&[with]);
            let deed = Deed::of("window.width", &with, Some(&on)).unwrap();
            assert!(plan(&deed, &desk, paths).is_err() && run(&deed, &desk, paths).is_err(), "{with:?}");
        }
    }

    #[test]
    fn a_width_is_saved_and_used_again() {
        let desk = Desk::new();
        assert_eq!(already("window.width_back", &[], &desk), NO_WIDTH);
        let way = apply("window.width_save", &[], &desk).unwrap();
        assert_eq!(desk.sent(), "omarchy-hyprland-window-width save");
        let file = width_file(&hypr::active(&desk).unwrap().unwrap(), &desk.paths).unwrap();
        assert!(file.ends_with("windows/workspace-1-firefox.width"), "{file:?}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "640\n");
        assert_eq!(already("window.width_back", &[], &desk), "This window has its saved width already.");
        desk.sent.borrow_mut().clear();
        desk.split.set(0.3);
        desk.edit("0xa", |_| {});
        there_and_back("window.width_back", &[], &desk, |win| assert_eq!(win.size[0].round(), 640.0));
        undo(&way, &desk).unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn a_window_pops_out_and_goes_back_to_its_tile() {
        let desk = Desk::new();
        there_and_back("window.pop", &[], &desk, |win| {
            assert_eq!((win.floating, win.pinned, win.tags.as_slice()), (true, true, ["pop".to_string()].as_slice()));
            // Omarchy takes 1300 by 900, which is more than this screen has.
            assert_eq!(win.size, [1152.0, 696.0]);
        });
        assert_eq!(already("window.unpop", &[], &desk), "No window is popped out.");
        floating(&desk).edit("0xa", |win| (win.pinned, win.tags) = (true, vec!["pop".into()]));
        assert_eq!(already("window.pop", &[], &desk), "This window is popped out already.");
        there_and_back("window.unpop", &[], &desk, |win| assert_eq!((win.floating, win.tags.len()), (false, 0)));
    }

    #[test]
    fn an_app_is_told_that_it_is_full_screen() {
        let desk = Desk::new();
        let sent = there_and_back("window.tiled_full", &[], &desk, |win| assert_eq!((win.full, win.told_full), (0, 2)));
        assert_eq!(sent, r#"hl.dsp.window.fullscreen_state({internal=0,client=2,window="address:0xa"})"#);
        desk.edit("0xa", |win| win.told_full = 2);
        there_and_back("window.tiled_unfull", &[], &desk, |win| assert_eq!(win.told_full, 0));
        assert!(already("window.tiled_full", &[], &desk).contains("already"));
    }

    #[test]
    fn every_minimized_window_comes_back_at_once() {
        let desk = Desk::new();
        desk.open("0xc", "gimp", "1");
        for (address, from) in [("0xb", "1"), ("0xc", "3")] {
            desk.edit(address, |win| {
                (win.workspace, win.tags) = (MINIMIZED.into(), vec![format!("omarchy-minimized-from-{from}")])
            });
        }
        assert_eq!(planned("all.restore", &[], &desk).about.as_deref(), Some("2 windows: foot, gimp"));
        let way = apply("all.restore", &[], &desk).unwrap();
        assert_eq!((desk.win("0xb").workspace.as_str(), desk.win("0xc").workspace.as_str()), ("1", "3"));
        undo(&way, &desk).unwrap();
        assert!(["0xb", "0xc"].iter().all(|address| desk.win(address).workspace == MINIMIZED));
    }

    #[test]
    fn a_window_swaps_with_the_one_beside_it() {
        let desk = Desk::new();
        there_and_back("window.right", &[], &desk, |win| assert_eq!(win.at[0], 640.0));
        assert_eq!(already("window.left", &[], &desk), "This window is on the left already.");
        // The other one left since. The window is where it is.
        desk.sent.borrow_mut().clear();
        desk.open("0xc", "gimp", "1");
        let way = apply("window.right", &[], &desk).unwrap();
        desk.wins.borrow_mut().retain(|win| win.address == "0xa");
        desk.tile();
        undo(&way, &desk).unwrap();
        assert_eq!(already("window.right", &[], &desk), "There is no other window here to swap with.");
        floating(&desk);
        assert_eq!(already("window.up", &[], &desk), "This window floats. Only tiled windows can be swapped.");
    }

    #[test]
    fn two_windows_that_swap_in_one_step_get_no_news_about_the_second() {
        use crate::action::Action;
        const FIREFOX: &str = "firefox.desktop";
        let to = |card: &str, app: &str| Action::Do {
            card: card.into(),
            with: words(&[app]),
            on: None,
        };
        let commands = crate::catalog::Catalog::from_json(include_str!("../tests/fixtures/commands-4.5.0.json")).unwrap();
        let note = |actions: &[Action], desk: &Desk| {
            let crate::plan::Outcome::Plan(plan) = crate::plan::build("ab12", actions, &commands, desk, &desk.paths).unwrap() else {
                panic!("no plan")
            };
            crate::apply::apply(&plan, desk, &desk.paths).unwrap().note
        };
        let desk = Desk::new();
        let foot = desk.paths.app_dirs[0].join("foot.desktop");
        std::fs::write(foot, "[Desktop Entry]\nType=Application\nName=Foot\nExec=foot\n").unwrap();
        assert_eq!(note(&[to("app.right", FIREFOX), to("app.left", "foot.desktop")], &desk), None);
        assert_eq!(desk.win("0xa").at[0], 640.0);
        // Somebody moved it since the plan. The app has a name, so the note says it.
        let with = words(&["foot.desktop"]);
        let done = run(&Deed::of("app.left", &with, None).unwrap(), &desk, &desk.paths).unwrap();
        assert_eq!(done.note.as_deref(), Some("Foot is on the left already."));
    }

    #[test]
    fn a_swap_stays_when_one_of_the_two_moved_since() {
        const MOVED: &str = "The windows here have moved since.";
        for card in ["window.left", "window.right"] {
            for who in ["0xa", "0xb"] {
                let changes: [fn(&mut Win); 2] = [|win| win.workspace = "4".into(), |win| win.floating = true];
                for change in changes {
                    let desk = Desk::new();
                    if card == "window.left" {
                        desk.wins.borrow_mut().reverse();
                        desk.tile();
                    }
                    let way = apply(card, &[], &desk).unwrap();
                    desk.edit(who, change);
                    desk.sent.borrow_mut().clear();
                    let before = desk.wins.borrow().clone();
                    let done = undo(&way, &desk);
                    // Alone on its workspace, a window on the left has its place again.
                    let is_home = who == "0xb" && card == "window.right";
                    assert_eq!(done, if is_home { Ok(()) } else { Err(MOVED.into()) }, "{card} {who}");
                    assert_eq!((desk.sent(), desk.wins.borrow().clone()), (String::new(), before), "{card} {who}");
                }
            }
        }
    }

    /// The change ran, and Makase stopped before it took note of the other window.
    #[test]
    fn a_swap_goes_back_by_its_place_alone() {
        let desk = Desk::new();
        let before = desk.wins.borrow().clone();
        let on = desk.id();
        let way = way_back(&Deed::of("window.right", &[], Some(&on)).unwrap(), &desk, &desk.paths).unwrap();
        apply("window.right", &[], &desk).unwrap();
        undo(&way, &desk).unwrap();
        assert_eq!(*desk.wins.borrow(), before);
        desk.sent.borrow_mut().clear();
        apply("window.right", &[], &desk).unwrap();
        desk.edit("0xa", |win| win.workspace = "4".into()).open("0xc", "gimp", "4");
        desk.sent.borrow_mut().clear();
        desk.wins.borrow_mut().rotate_right(1);
        desk.tile();
        assert_eq!(undo(&way, &desk).unwrap_err(), "The windows here have moved since.");
        assert_eq!(desk.sent(), "");
    }

    #[test]
    fn a_swap_with_the_next_screen_goes_back() {
        let desk = Desk::new();
        desk.open("0xc", "gimp", "11").edit("0xc", |win| win.screen = 1);
        // On the right of its own screen, and the next one begins there.
        desk.wins.borrow_mut().swap(0, 1);
        desk.tile();
        let sent = there_and_back("window.right", &[], &desk, |win| assert_eq!((win.workspace.as_str(), win.screen), ("11", 1)));
        assert_eq!(sent, r#"hl.dsp.window.swap({direction="r",window="address:0xa"})"#);
        // The other one went on from there.
        let way = apply("window.right", &[], &desk).unwrap();
        desk.edit("0xc", |win| win.workspace = "4".into());
        assert_eq!(undo(&way, &desk).unwrap_err(), "The windows here have moved since.");
        assert_eq!(desk.win("0xa").workspace, "11");
    }

    #[test]
    fn a_swap_goes_back_where_the_view_scrolls() {
        let desk = Desk::new();
        desk.scrolls.set(true);
        desk.open("0xc", "gimp", "1");
        for card in ["window.right", "window.left"] {
            there_and_back(card, &[], &desk, |win| assert_eq!(win.at[0], 17.0));
            // Once more with one on the left.
            desk.wins.borrow_mut().rotate_right(1);
            desk.tile();
        }
        // The user changed them back by hand, and undo does not do it again.
        let order = |desk: &Desk| desk.wins.borrow().iter().map(|win| win.address.clone()).collect::<Vec<_>>();
        desk.wins.borrow_mut().sort_by(|one, other| one.address.cmp(&other.address));
        desk.tile();
        let before = order(&desk);
        let way = apply("window.right", &[], &desk).unwrap();
        desk.wins.borrow_mut().swap(0, 1);
        desk.tile();
        undo(&way, &desk).unwrap();
        assert_eq!(order(&desk), before);
    }

    #[test]
    fn a_window_goes_to_a_workspace_and_back() {
        let desk = Desk::new();
        let sent = there_and_back("window.to_ws", &["3"], &desk, |win| assert_eq!(win.workspace, "3"));
        assert!(sent.contains("o.workspaces.workspace_id(hl.get_active_monitor(),3)"), "{sent}");
        assert_eq!(already("window.to_ws", &["1"], &desk), "This window is on workspace 1 already.");
        // The third one of the second screen is 13.
        desk.edit("0xa", |win| (win.workspace, win.screen) = ("11".into(), 1)).show(11);
        there_and_back("window.to_ws", &["3"], &desk, |win| assert_eq!(win.workspace, "13"));
        assert!(already("window.to_ws", &["1"], &desk).contains("workspace 1 already"));
        // Without Omarchy the number is the id.
        desk.edit("0xa", |win| (win.workspace, win.screen) = ("1".into(), 0)).show(1);
        desk.omarchy.set(false);
        let sent = there_and_back("window.to_ws", &["3"], &desk, |win| assert_eq!(win.workspace, "3"));
        assert!(sent.ends_with(r#"hl.dsp.window.move({workspace="3",follow=false,window="address:0xa"})"#), "{sent}");
        // A saved plan may hold any number.
        for bad in ["0", "11", "3\"})", ""] {
            let with = words(&[bad]);
            for card in ["window.to_ws", "ws.go"] {
                let deed = Deed::of(card, &with, None).unwrap();
                assert_eq!(plan(&deed, &desk, &temp_paths()).unwrap_err(), "Workspaces go from 1 to 10.");
                assert!(run(&deed, &desk, &temp_paths()).is_err());
            }
        }
    }

    #[test]
    fn a_window_goes_to_the_other_screen_and_back() {
        let desk = Desk::new();
        let sent = there_and_back("window.to_screen", &[], &desk, |win| assert_eq!((win.screen, win.workspace.as_str()), (1, "11")));
        assert_eq!(sent, r#"hl.dsp.window.move({monitor="DP-2",follow=false,window="address:0xa"})"#);
        floating(&desk);
        there_and_back("window.to_screen", &[], &desk, |win| assert_eq!(win.at[0], 1320.0));
        desk.shows.borrow_mut().pop();
        assert_eq!(already("window.to_screen", &[], &desk), "There is only one screen.");
        assert_eq!(already("screen.next", &[], &desk), "There is only one screen.");
    }

    #[test]
    fn an_app_that_fills_the_screen_gets_the_keyboard() {
        for (card, full) in [("app.full", 2), ("app.max", 1)] {
            let desk = Desk::new();
            // Another window on this workspace is in use. It would take over.
            desk.left.set(true);
            let way = apply(card, &["firefox.desktop"], &desk).unwrap();
            assert_eq!((desk.win("0xa").full, desk.started.borrow().len()), (full, 1), "{card}");
            assert_eq!(desk.started.borrow()[0], "makase focus-new firefox 0xb");
            desk.left.set(false);
            undo(&way, &desk).unwrap();
            assert_eq!(desk.win("0xa").full, 0);
            // And the other one goes on with the keyboard.
            assert!(desk.started.borrow()[1].ends_with(" 0xa"), "{:?}", desk.started.borrow());
        }
        let desk = Desk::new();
        apply("window.full", &[], &desk).unwrap();
        assert!(desk.started.borrow().is_empty());
    }

    #[test]
    fn a_window_that_left_gets_the_keyboard_back() {
        const TO_IT: &[&str] = &["makase focus-new firefox 0xb"];
        for (card, with) in [("window.to_ws", &["3"][..]), ("window.to_screen", &[]), ("window.min", &[])] {
            let desk = Desk::new();
            let way = apply(card, with, &desk).unwrap();
            assert_eq!(hypr::active(&desk).unwrap().unwrap().id.address, "0xb", "{card}");
            undo(&way, &desk).unwrap();
            assert_eq!(*desk.started.borrow(), TO_IT, "{card}");

            // The user is elsewhere by now, and stays there.
            let desk = Desk::new();
            let way = apply(card, with, &desk).unwrap();
            desk.show(5);
            undo(&way, &desk).unwrap();
            assert_eq!((desk.view(), desk.started.borrow().len()), (5, 0), "{card}");
        }
        // A plan for a window that was not in use, such as a saved one.
        let desk = Desk::new();
        desk.left.set(true);
        let on = desk.id();
        let deed = Deed::of("window.min", &[], Some(&on)).unwrap();
        let way = way_back(&deed, &desk, &desk.paths).unwrap();
        run(&deed, &desk, &desk.paths).unwrap();
        undo(&way, &desk).unwrap();
        assert!(desk.started.borrow().is_empty());

        // One that comes back from the dock is the one to go on with.
        let desk = Desk::new();
        desk.edit("0xa", |win| (win.workspace, win.tags) = (MINIMIZED.into(), vec!["omarchy-minimized-from-1".into()]));
        desk.boxed.set(true);
        desk.left.set(true);
        apply("window.restore", &[], &desk).unwrap();
        assert_eq!(*desk.started.borrow(), TO_IT);
    }

    #[test]
    fn the_screen_stays_the_one_it_went_to() {
        let desk = Desk::new();
        let way = apply("screen.next", &[], &desk).unwrap();
        assert!(desk.started.borrow().is_empty(), "without the box nothing goes back");
        undo(&way, &desk).unwrap();
        desk.boxed.set(true);
        desk.sent.borrow_mut().clear();
        apply("ws.go", &["4"], &desk).unwrap();
        assert!(desk.started.borrow().is_empty(), "this is the same screen");
        desk.sent.borrow_mut().clear();
        let way = apply("screen.next", &[], &desk).unwrap();
        undo(&way, &desk).unwrap();
        assert_eq!(*desk.started.borrow(), ["makase focus-screen DP-2", "makase focus-screen eDP-1"]);

        // The box closes after 100 ms, and Hyprland goes back 40 ms later.
        let closes = |after: u64, goes_back: bool| {
            let now = Cell::new(0);
            desk.boxed.set(true);
            desk.screen.set(1);
            desk.sent.borrow_mut().clear();
            let rest = || {
                now.set(now.get() + 20);
                desk.boxed.set(now.get() < after);
                if goes_back && now.get() == after + 40 {
                    desk.screen.set(0);
                }
            };
            keep_screen(&words(&["DP-2"]), &|| Duration::from_millis(now.get()), &rest, &desk).unwrap();
            (desk.screen.get(), now.get(), desk.sent())
        };
        assert_eq!(closes(100, true), (1, 140, r#"hl.dsp.focus({monitor="DP-2"})"#.into()));
        assert_eq!(closes(100, false), (1, 400, String::new()));
        // The screen is right, and the keyboard is not there.
        desk.show(1);
        desk.astray.set(true);
        assert_eq!(closes(100, false), (1, 100, String::new()), "there is no window to go to");
        desk.open("0xc", "gimp", "11").edit("0xc", |win| win.screen = 1);
        assert_eq!(closes(100, false), (1, 100, r#"hl.dsp.focus({window="address:0xc"})"#.into()));
        desk.astray.set(false);
        // Nobody closes the box.
        assert_eq!(closes(60_000, true), (1, 10_000, String::new()));
        for bad in [&["DP-2\"})"][..], &[""], &[], &["DP-2", "eDP-1"]] {
            assert!(focus_screen(&words(bad), &desk).is_err());
        }
    }

    #[test]
    fn a_window_is_minimized_and_comes_back() {
        let desk = Desk::new();
        let sent = there_and_back("window.min", &[], &desk, |win| assert_eq!(win.workspace, MINIMIZED));
        assert_eq!(sent, "omarchy-hyprland-window-minimize 0xa");
        assert_eq!(already("window.restore", &[], &desk), "No window is minimized.");

        desk.edit("0xa", |win| (win.workspace, win.tags) = (MINIMIZED.into(), vec!["omarchy-minimized-from-5".into()]));
        assert_eq!(planned("window.restore", &[], &desk).about.as_deref(), Some("firefox: About firefox"));
        // It shows the workspace, and undo goes back from there.
        let sent = there_and_back("window.restore", &[], &desk, |win| assert_eq!(win.workspace, "5"));
        assert_eq!(sent, r#"hl.dsp.window.move({workspace="5",follow=true,window="address:0xa"})"#);
        // A tag that makes no sense counts as none.
        desk.edit("0xa", |win| win.tags = vec!["omarchy-minimized-from-5\"})".into()]);
        there_and_back("window.restore", &[], &desk, |win| assert_eq!(win.workspace, "1"));

        let desk = Desk::new();
        desk.dock.set(false);
        assert_eq!(
            apply("window.min", &[], &desk).unwrap_err(),
            "Omarchy did not minimize this window, and it does not say why."
        );
        desk.edit("0xa", |win| win.workspace = "special:scratchpad".into());
        let on = desk.id();
        let deed = Deed::of("window.min", &[], Some(&on)).unwrap();
        assert!(plan(&deed, &desk, &temp_paths()).unwrap().already.unwrap().contains("hidden workspace"));
    }

    /// Omarchy's command does nothing then, ends well and says nothing.
    #[test]
    fn a_window_that_omarchy_would_not_minimize_is_told_before() {
        let mut desk = Desk::new();
        desk.paths.menus = vec![desk.paths.state_dir.join("share/default/omarchy/omarchy-menu.jsonc")];
        let bin = desk.paths.bins().next().unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        let script = |text: &str| std::fs::write(bin.join(MINIMIZE), text).unwrap();

        // As in Omarchy 4.5.
        script("[[ $(omarchy-hyprland-workspace-layout-current \"$ws\") == floating ]] || exit 0");
        let why = already("window.min", &[], &desk);
        assert!(why.contains("where they float") && why.ends_with("type: switch the workspace layout"), "{why}");
        desk.floats.set("1");
        assert_eq!(planned("window.min", &[], &desk).already, None);

        // As in Omarchy 4.6, where the layout does not matter.
        desk.floats.set("none");
        script("[[ $(omarchy-dock visibility) == off ]] && exit 0");
        assert_eq!(planned("window.min", &[], &desk).already, None);
        desk.dock.set(false);
        let why = already("window.min", &[], &desk);
        assert!(why.contains("The dock is off") && why.ends_with("type: show the dock"), "{why}");
        // One that does not say what it goes by may work.
        script("hyprctl dispatch");
        assert_eq!(planned("window.min", &[], &desk).already, None);
    }

    #[test]
    fn a_window_becomes_see_through_and_back() {
        let desk = Desk::new();
        desk.edit("0xa", |win| win.opacity = ["0.985".into(), "0.96".into()]);
        there_and_back("window.glass", &[], &desk, |win| assert_eq!(win.opacity, ["0.75", "0.75"]));
        there_and_back("window.solid", &[], &desk, |win| assert_eq!(win.opacity, ["1", "1"]));
        desk.edit("0xa", |win| win.opacity = ["0.5".into(), "0.5".into()]);
        assert_eq!(already("window.glass", &[], &desk), "This window is see-through already.");
        desk.edit("0xa", |win| win.opacity = ["1".into(), "1".into()]);
        assert!(already("window.solid", &[], &desk).starts_with("Hyprland draws this window solid already."));
    }

    #[test]
    fn a_window_closes_or_says_that_it_did_not() {
        let desk = Desk::new();
        let detail = planned("window.close", &[], &desk).detail;
        assert_eq!(detail, "hl.dsp.window.close({window=\"address:0xa\"})\nSUPER + W does the same.");
        for keys in ["", r#"{"modmask":64,"submap":"","key":"W","description":"Web"}"#, "{}", "no json"] {
            desk.keys.replace(keys.into());
            assert!(!planned("window.close", &[], &desk).detail.contains("SUPER"), "{keys}");
        }
        assert_eq!(apply("window.close", &[], &desk), Ok(Back::None));
        assert_eq!(desk.wins.borrow().len(), 1);

        let desk = Desk::new();
        desk.deaf.set(true);
        assert_eq!(apply("window.close", &[], &desk).unwrap_err(), "The window is still open. It may be asking you something.");
    }

    #[test]
    fn a_kill_says_what_goes_with_it() {
        let desk = Desk::new();
        assert!(planned("window.kill", &[], &desk).detail.ends_with("\nThis ends firefox."));
        desk.open("0xc", "firefox", "2").edit("0xc", |win| win.pid = 100);
        let planned = planned("window.kill", &[], &desk);
        assert!(planned.detail.ends_with("\nThis ends firefox and all 2 of its windows."), "{}", planned.detail);
        assert_eq!(apply("window.kill", &[], &desk), Ok(Back::None));
        assert_eq!(desk.wins.borrow().len(), 1);

        // Hyprland would send the signal to its own programs.
        desk.edit("0xb", |win| win.pid = 0);
        assert!(already("window.kill", &[], &desk).contains("does not say which program"));
        desk.edit("0xb", |win| win.pid = 7);
        desk.deaf.set(true);
        desk.sent.borrow_mut().clear();
        assert_eq!(apply("window.kill", &[], &desk).unwrap_err(), "The program did not end.");
    }

    #[test]
    fn the_way_to_a_workspace_goes_back() {
        let desk = Desk::new();
        assert_eq!(there_and_back("ws.go", &["4"], &desk, |_| assert_eq!(desk.view(), 4)), "o.workspaces.focus(4)");
        assert_eq!(already("ws.go", &["1"], &desk), "You are on workspace 1 already.");
        there_and_back("screen.next", &[], &desk, |_| assert_eq!(desk.view(), 11));
        desk.show(11);
        there_and_back("ws.go", &["4"], &desk, |_| assert_eq!(desk.view(), 14));
        assert_eq!(already("ws.go", &["1"], &desk), "You are on workspace 1 already.");
        desk.show(1);

        // Nothing else is in use, so the next one is the next number.
        assert_eq!(there_and_back("ws.next", &[], &desk, |_| assert_eq!(desk.view(), 2)), "o.workspaces.focus(2)");
        assert_eq!(already("ws.prev", &[], &desk), "This is the first workspace.");
        desk.open("0xc", "gimp", "6");
        assert_eq!(there_and_back("ws.next", &[], &desk, |_| assert_eq!(desk.view(), 6)), r#"hl.dsp.focus({workspace="m+1"})"#);
        there_and_back("ws.prev", &[], &desk, |_| assert_eq!(desk.view(), 6));
        desk.before.set(3);
        there_and_back("ws.last", &[], &desk, |_| assert_eq!(desk.view(), 3));
        desk.before.set(0);
        assert_eq!(apply("ws.last", &[], &desk).unwrap_err(), "There is no workspace to go back to.");
        desk.sent.borrow_mut().clear();

        desk.omarchy.set(false);
        let sent = there_and_back("ws.go", &["4"], &desk, |_| assert_eq!(desk.view(), 4));
        assert_eq!(sent, "o.workspaces.focus(4)\nhl.dsp.focus({workspace=\"4\"})");
    }

    #[test]
    fn a_guest_from_an_unplugged_screen_is_another_workspace() {
        let desk = Desk::new();
        let note = desk.paths.omarchy_state.join("monitors");
        std::fs::create_dir_all(&note).unwrap();
        std::fs::write(note.join("workspaces"), "0\teDP-1\tBOE 0x0A1B\n1\t\tDell U2720Q 7XK\n").unwrap();
        desk.shows.replace(vec![13]);
        desk.edit("0xa", |win| win.workspace = "13".into());
        there_and_back("ws.go", &["3"], &desk, |_| assert_eq!(desk.view(), 3));
        there_and_back("window.to_ws", &["3"], &desk, |win| assert_eq!(win.workspace, "3"));
        // `0xb` is on the first one.
        there_and_back("ws.empty", &[], &desk, |_| assert_eq!(desk.view(), 2));

        // A screen alone can have the second ten, such as one on a closed laptop.
        std::fs::write(note.join("workspaces"), "0\t\tBOE 0x0A1B\n1\teDP-1\tDell U2720Q 7XK\n").unwrap();
        assert_eq!(already("ws.go", &["3"], &desk), "You are on workspace 3 already.");
        assert_eq!(already("window.to_ws", &["3"], &desk), "This window is on workspace 3 already.");
    }

    #[test]
    fn an_empty_workspace_is_one_of_this_screen() {
        let desk = Desk::new();
        desk.open("0xc", "gimp", "2");
        there_and_back("ws.empty", &[], &desk, |_| assert_eq!(desk.view(), 3));
        desk.show(3);
        assert_eq!(already("ws.empty", &[], &desk), "This workspace is empty.");
        desk.open("0xd", "gimp", "11").show(11);
        there_and_back("ws.empty", &[], &desk, |_| assert_eq!(desk.view(), 12));
        for n in 12..=20 {
            desk.open(&format!("0xe{n}"), "gimp", &n.to_string());
        }
        assert_eq!(already("ws.empty", &[], &desk), "Every workspace has a window on it.");
        desk.wins.borrow_mut().retain(|win| win.workspace == "20");
        desk.show(20);
        assert_eq!(already("ws.next", &[], &desk), "This is the last workspace.");
    }

    /// The cards that go to another window.
    const WAYS: &[&str] = &[
        "window.last",
        "window.next",
        "window.at_left",
        "window.at_right",
        "window.at_top",
        "window.at_bottom",
        "window.titled",
        "window.terminal",
        "window.prev",
        "window.tab_next",
        "window.tab_prev",
        "window.tab_go",
    ];

    /// Every card about the window in use.
    fn each_of_this() -> impl Iterator<Item = (&'static str, Vec<&'static str>, Desk)> {
        each_card().into_iter().filter(|(card, ..)| card.starts_with("window.") && !WAYS.contains(card))
    }

    /// Every card with a deed, on a desktop where it can run.
    fn each_card() -> Vec<(&'static str, Vec<&'static str>, Desk)> {
        let deeds = cards::all().filter(|card| card.how == How::Do(Owner::Window));
        let made = deeds.map(|card| {
            let desk = Desk::new();
            match card.id {
                "window.unfull" => desk.edit("0xa", |win| win.full = 2),
                "window.tile" | "window.center" => floating(&desk),
                "window.unpin" | "window.unpop" => floating(&desk).edit("0xa", |win| win.pinned = true),
                "window.tiled_unfull" => desk.edit("0xa", |win| win.told_full = 2),
                "window.ungroup" | "window.leave_group" | "window.tab_next" | "window.tab_prev" | "window.tab_go" => desk.group(&["0xa", "0xb"]),
                "window.join" => desk.group(&["0xb"]),
                "window.width_back" => {
                    let file = width_file(&hypr::active(&desk).unwrap().unwrap(), &desk.paths).unwrap();
                    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                    std::fs::write(file, "500\n").unwrap();
                    &desk
                }
                "all.restore" => desk.edit("0xb", |win| win.workspace = MINIMIZED.into()),
                "window.restore" => desk.edit("0xa", |win| win.workspace = MINIMIZED.into()),
                "window.solid" => desk.edit("0xa", |win| win.opacity = ["0.5".into(), "0.5".into()]),
                // There has to be one on that side.
                "window.left" | "window.up" => {
                    desk.wins.borrow_mut().reverse();
                    desk.edit("0xa", |_| {})
                }
                "ws.last" => {
                    desk.before.set(3);
                    &desk
                }
                "ws.prev" => desk.open("0xc", "gimp", "4"),
                "window.titled" | "window.terminal" => desk.open("0xc", "foot", "4"),
                "window.to_prev" | "app.to_prev" => {
                    desk.wins.borrow_mut().iter_mut().for_each(|win| win.workspace = "2".into());
                    desk.show(2);
                    desk.edit("0xa", |_| {})
                }
                "window.even" => {
                    desk.split.set(0.3);
                    desk.edit("0xa", |_| {})
                }
                "window.taller" | "window.shorter" | "window.taller_by" | "window.shorter_by" | "window.height" | "window.beside" | "window.at_bottom" => {
                    desk.stacked.set(true);
                    desk.edit("0xa", |_| {})
                }
                "window.at_top" => {
                    desk.stacked.set(true);
                    desk.wins.borrow_mut().reverse();
                    desk.edit("0xa", |_| {})
                }
                "window.at_left" => {
                    desk.wins.borrow_mut().reverse();
                    desk.edit("0xa", |_| {})
                }
                "app.here" => desk.edit("0xa", |win| win.workspace = "3".into()),
                "app.center" => floating(&desk),
                "app.unpin" => floating(&desk).edit("0xa", |win| win.pinned = true),
                "app.left" => {
                    desk.wins.borrow_mut().reverse();
                    desk.edit("0xa", |_| {})
                }
                _ => &desk,
            };
            let with = card.slots.iter().map(|(_, slot)| match slot {
                cards::Slot::App => "firefox.desktop",
                cards::Slot::Side if [".to_side", ".join_side"].iter().any(|end| card.id.ends_with(end)) => "right",
                cards::Slot::Pixels { min: 1 } => "100",
                cards::Slot::Pixels { .. } => "500",
                cards::Slot::Percent { .. } => "30",
                cards::Slot::Area => "800x600",
                cards::Slot::Number { max: 20, .. } => "2",
                cards::Slot::Side => "left",
                cards::Slot::Text => "foot",
                _ => "4",
            });
            (card.id, with.collect(), desk)
        });
        made.collect()
    }

    #[test]
    fn an_ok_that_changed_nothing_is_a_failure() {
        // Each one is waited for, so they fail side by side.
        std::thread::scope(|scope| {
            // Nobody waits for a window to get the keyboard. `focus-new` does it.
            for (card, with, desk) in each_card().into_iter().filter(|(card, ..)| !WAYS.contains(card)) {
                scope.spawn(move || {
                    desk.deaf.set(true);
                    desk.dock.set(false);
                    assert!(apply(card, &with, &desk).is_err(), "{card}");
                });
            }
        });
    }

    #[test]
    fn the_window_on_one_side_is_changed() {
        let desk = Desk::new();
        assert_eq!(planned("side.close", &["left"], &desk).about.as_deref(), Some("firefox: About firefox"));
        assert_eq!(planned("side.close", &["right"], &desk).about.as_deref(), Some("foot: About foot"));
        // Both reach from the top to the bottom.
        assert_eq!(already("side.close", &["top"], &desk), "There is not one window alone at the top here.");
        let way = apply("side.wider", &["right"], &desk).unwrap();
        assert!(desk.win("0xb").size[0] > 640.0 && desk.win("0xa").size[0] < 640.0);
        undo(&way, &desk).unwrap();
        assert_eq!(desk.win("0xb").size[0], 640.0);
        desk.sent.borrow_mut().clear();
        apply("side.to_ws", &["right", "4"], &desk).unwrap();
        assert_eq!((desk.win("0xb").workspace.as_str(), desk.win("0xa").workspace.as_str()), ("4", "1"));
        assert_eq!(already("side.close", &["left"], &desk), "There is only one window here.");
        // Of three in a row the one in the middle is on no side.
        desk.open("0xc", "gimp", "1").open("0xd", "mpv", "1");
        assert_eq!(planned("side.min", &["right"], &desk).about.as_deref(), Some("mpv: About mpv"));
    }

    #[test]
    fn a_screen_on_one_side_is_the_one_on_that_side() {
        let desk = Desk::new();
        assert_eq!(already("window.to_side", &["left"], &desk), "This window is on that screen already.");
        assert_eq!(already("window.to_side", &["top"], &desk), "There is no screen on that side.");
        apply("window.to_side", &["right"], &desk).unwrap();
        assert_eq!(desk.win("0xa").screen, 1);
        desk.sent.borrow_mut().clear();
        assert_eq!(already("app.to_side", &["firefox.desktop", "right"], &desk), "Firefox is on that screen already.");
        apply("app.to_side", &["firefox.desktop", "left"], &desk).unwrap();
        assert_eq!(desk.win("0xa").screen, 0);
    }

    #[test]
    fn only_the_windows_of_this_workspace_close() {
        let desk = Desk::new();
        desk.open("0xc", "gimp", "4");
        assert_eq!(planned("here.close", &[], &desk).about.as_deref(), Some("2 windows: firefox, foot"));
        assert_eq!(apply("here.close", &[], &desk), Ok(Back::None));
        let left: Vec<String> = desk.wins.borrow().iter().map(|win| win.address.clone()).collect();
        assert_eq!(left, ["0xc"]);
        assert_eq!(already("here.close", &[], &desk), "No window is open on this workspace.");
    }

    #[test]
    fn half_a_change_goes_back() {
        for (card, refuses) in [("window.pin", "window.pin("), ("window.right", "window.swap("), ("window.to_ws", "window.move(")] {
            let desk = Desk::new();
            desk.edit("0xa", |win| win.full = 1);
            let before = desk.win("0xa");
            desk.refuses.set(refuses);
            let with: &[&str] = if card == "window.to_ws" { &["4"] } else { &[] };
            assert!(apply(card, with, &desk).unwrap_err().contains("does not want to"), "{card}");
            assert_eq!(desk.win("0xa"), before, "{card}");
        }
    }

    #[test]
    fn no_window_is_said() {
        for (card, with, desk) in each_of_this() {
            desk.wins.borrow_mut().clear();
            let wanted = if card == "window.restore" { "No window is minimized." } else { NO_WINDOW };
            assert_eq!(already(card, &with, &desk), wanted, "{card}");
            let with = words(&with);
            let deed = Deed::of(card, &with, None).unwrap();
            assert_eq!(run(&deed, &desk, &temp_paths()).unwrap_err(), wanted, "{card}");
            assert_eq!(way_back(&deed, &desk, &temp_paths()).unwrap_err(), wanted, "{card}");
            assert_eq!(desk.sent(), "", "{card}");
        }
    }

    #[test]
    fn a_new_window_at_an_old_address_is_left_alone() {
        for (card, with, desk) in each_of_this() {
            let on = desk.id();
            let (with, paths) = (words(&with), desk.paths.clone());
            let deed = Deed::of(card, &with, Some(&on)).unwrap();
            let way = way_back(&deed, &desk, &paths).unwrap();
            for other in [(900, "firefox"), (on.pid, "gimp")] {
                desk.edit("0xa", |win| (win.pid, win.class) = (other.0, other.1.into()));
                assert_eq!(plan(&deed, &desk, &paths).unwrap().already.as_deref(), Some(GONE), "{card}");
                assert_eq!(run(&deed, &desk, &paths).unwrap_err(), GONE, "{card}");
                if way != Back::None {
                    assert_eq!(undo(&way, &desk).unwrap_err(), GONE, "{card}");
                }
            }
            assert_eq!(desk.sent(), "", "{card}");
        }
    }

    #[test]
    fn a_title_is_only_shown() {
        const ODD: &str = "\"}) hl.exec_cmd(\"true\")\n\u{202e}workspace 9";
        for (card, with, desk) in each_card() {
            let plain = planned(card, &with, &desk);
            desk.edit("0xa", |win| win.title = ODD.into());
            let odd = planned(card, &with, &desk);
            assert_eq!((&odd.detail, &odd.on, &odd.already), (&plain.detail, &plain.on, &plain.already), "{card}");
            if card.starts_with("window.") && !WAYS.contains(&card) {
                assert_eq!(odd.about.as_deref(), Some("firefox: \"}) hl.exec_cmd(\"true\")workspace 9"), "{card}");
            }
            let way = apply(card, &with, &desk).unwrap_or_else(|why| panic!("{card}: {why}"));
            assert!(!desk.sent().contains("exec_cmd") && !json!(way).to_string().contains("exec_cmd"), "{card}");
        }
        // Nor does what an app calls itself reach Hyprland.
        let desk = Desk::new();
        desk.edit("0xa", |win| win.class = ODD.into());
        assert!(planned("window.kill", &[], &desk).detail.ends_with("\nThis ends \"}) hl.exec_cmd(\"true\")workspace 9."));
        apply("window.kill", &[], &desk).unwrap();
        assert_eq!(desk.sent(), r#"hl.dsp.window.kill({window="address:0xa"})"#);
    }

    #[test]
    fn an_odd_address_is_refused() {
        for (card, with, desk) in each_of_this() {
            let odd = "0xa\"})--";
            let on = WindowId { address: odd.into(), ..desk.id() };
            desk.edit("0xa", |win| win.address = odd.into());
            let (with, paths) = (words(&with), desk.paths.clone());
            let deed = Deed::of(card, &with, Some(&on)).unwrap();
            assert!(plan(&deed, &desk, &paths).is_err(), "{card}");
            assert!(run(&deed, &desk, &paths).is_err(), "{card}");
            let was = json!({ "floating": true, "full": 2, "at": [1, 2], "workspace": 3 });
            assert!(back("was", Some(&on), &was, &desk, &paths).is_err(), "{card}");
            assert_eq!(desk.sent(), "", "{card}");
        }
    }

    #[test]
    fn a_journal_line_cannot_bring_lua() {
        let desk = Desk::new();
        let on = hypr::active(&desk).unwrap().unwrap().id;
        let back = |what: &str, was: Value| back(what, Some(&on), &was, &desk, &temp_paths());
        for workspace in [json!("special:a\"})"), json!("name:x"), json!("special:"), json!(0), json!(-3)] {
            assert!(back("was", json!({ "workspace": workspace })).is_err(), "{workspace}");
            assert!(back("at", json!({ "workspace": workspace })).is_err(), "{workspace}");
        }
        assert!(back("was", json!({ "opacity": [7.0, 1.0] })).is_err());
        assert!(back("was", json!({ "at": "left" })).is_err());
        assert!(back("fly", json!({})).is_err() && back("at", json!({})).is_err());
        // Nothing to go by is no success.
        for what in ["was", "swap"] {
            for was in [json!({}), json!({ "shade": 2 })] {
                assert_eq!(back(what, was).unwrap_err(), "the journal does not say how it was");
            }
        }
        assert_eq!(desk.sent(), "");
        // A screen with an odd name, or one that is gone, is passed over.
        back("at", json!({ "workspace": 3, "screen": "x\"})" })).unwrap();
        assert_eq!(desk.sent(), r#"hl.dsp.focus({workspace="3"})"#);
    }

    #[test]
    fn a_workspace_with_a_name_has_no_way_back() {
        let desk = Desk::new();
        desk.shows.borrow_mut()[0] = -1337;
        let with = words(&["4"]);
        assert_eq!(way_back(&Deed::of("ws.go", &with, None).unwrap(), &desk, &temp_paths()), Ok(Back::None));
        desk.edit("0xa", |win| win.workspace = "my films".into());
        let on = desk.id();
        assert_eq!(way_back(&Deed::of("window.to_ws", &with, Some(&on)).unwrap(), &desk, &temp_paths()), Ok(Back::None));
    }

    /// The phrases are this module's too.
    #[test]
    fn a_request_about_another_window_is_not_read() {
        use crate::cards::{tests::Kit, Evidence, Read};
        let kit = Kit::new();
        let read = |request: &str| match crate::reader::read(request, &kit.here()) {
            // A list of several has no card of its own.
            Read::One(reading) => Some((reading.card?.id, reading.evidence)),
            _ => None,
        };
        for (request, card) in [
            ("make this window full screen", "window.full"),
            ("exit fullscreen", "window.unfull"),
            ("maximize this window", "window.max"),
            ("float this window", "window.float"),
            ("pin this window on top", "window.pin"),
            ("kill the frozen app", "window.kill"),
            ("move this window to workspace three", "window.to_ws"),
            ("put this window on the other monitor", "window.to_screen"),
            ("go to the next workspace", "ws.next"),
            ("switch to workspace 2", "ws.go"),
            ("go to the previous workspace", "ws.prev"),
            // Back is where the person was, and no number.
            ("jump back to the previous workspace", "ws.last"),
            ("pass this window to workspace number two", "window.to_ws"),
            // All of them, and not this one.
            ("make windows transparent", "glass.on"),
            ("close all windows", "all.close"),
            ("close all windows on this workspace", "here.close"),
            ("make the left window wider", "side.wider"),
        ] {
            assert_eq!(read(request), Some((card, Evidence::Whole)), "{request}");
        }
        // The last four may be about the screen the user is on.
        for request in [
            "close this",
            "full screen",
            "workspace 7",
            "maximize",
            "always on top",
            "go to the second screen",
            "move this window to the external monitor",
            "focus on the second monitor",
            "put this on the external display",
        ] {
            assert_eq!(read(request).map(|read| read.1), Some(Evidence::Likely), "{request}");
        }
        for request in [
            "close the other windows",
            "close this tab",
            "don't close this window",
            "exit full screen desktop mode",
            "bind super+f to full screen",
            "move this window to workspace 3 and close it",
        ] {
            assert_eq!(read(request), None, "{request}");
        }
        // Bigger may be higher, and then it is not what was asked.
        for (request, card) in [
            ("make this window wider", "window.wider"),
            ("widen this window", "window.wider"),
            ("make this window a bit narrower", "window.narrower"),
            ("make this window taller", "window.taller"),
        ] {
            assert_eq!(read(request), Some((card, Evidence::Whole)), "{request}");
        }
    }

    #[test]
    fn every_form_and_size_and_group_has_its_words() {
        use crate::cards::{tests::Kit, Read};
        let kit = Kit::new();
        let read = |request: &str| match crate::reader::read(request, &kit.here()) {
            Read::One(reading) => reading.card.map_or("", |card| card.id),
            _ => "no",
        };
        for (request, card) in [
            ("make this window 800 pixels wide", "window.width"),
            ("set the height of this window to 500 px", "window.height"),
            ("resize this to 1280 by 720", "window.sized"),
            ("let this take up a third of the screen", "window.share"),
            ("make this window 70 percent of the screen", "window.share"),
            ("make this window 100 pixels wider", "window.wider_by"),
            ("shrink this window by 200 pixels", "window.smaller_by"),
            ("this one a bit wider", "window.wider"),
            ("remember how wide this window is", "window.width_save"),
            ("go back to my saved window width", "window.width_back"),
            ("pop this window out", "window.pop"),
            ("put the popped out window back", "window.unpop"),
            ("switch between floating and tiled", "window.float_flip"),
            ("tiled full screen", "window.tiled_full"),
            ("leave tiled full screen", "window.tiled_unfull"),
            ("make this window take up the whole screen", "window.full"),
            ("group these windows", "window.tabs"),
            ("start a window group", "window.group_on"),
            ("toggle window grouping", "window.group_flip"),
            ("break up this group", "window.ungroup"),
            ("put this window in the group", "window.join"),
            ("add this window to the group on the right", "window.join_side"),
            ("take this window out of the group", "window.leave_group"),
            ("pull this tab out of the group", "window.leave_group"),
            ("next tab in this group", "window.tab_next"),
            ("previous tab in this group", "window.tab_prev"),
            ("show tab 4 in this group", "window.tab_go"),
            ("go one window back", "window.prev"),
            ("go to the window above", "window.at_top"),
            ("select the pane on my left", "window.at_left"),
            ("swap this with the one below", "window.down"),
            ("restore everything i minimized", "all.restore"),
            ("make single windows square", "square.on"),
            ("how wide is this window", "window.size"),
            ("is this window full screen", "window.is_full"),
            ("is this window floating", "window.is_float"),
            ("how many tabs are in this group", "window.is_tab"),
            ("what windows are minimized", "window.minimized"),
        ] {
            assert_eq!(read(request), card, "{request}");
        }
    }
}

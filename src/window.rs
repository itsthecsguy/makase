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
use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::{self, Monitor, Window, WindowId, GONE, MINIMIZED};
use crate::journal::Back;
use crate::system::{Paths, System};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const NO_WINDOW: &str = "There is no window to change.";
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
    let window = match find(deed, sys)? {
        Ok(window) => window,
        Err(why) => return Ok(Planned { already: Some(why), ..planned }),
    };
    let already = nothing_to_do(deed, &window, sys, paths)?;
    let detail = if already.is_some() { String::new() } else { detail(deed, &window, sys, paths)? };
    Ok(Planned {
        detail,
        about: Some(window.shown()),
        on: Some(window.id),
        already,
        ..planned
    })
}

pub fn way_back(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Back, String> {
    if goes_somewhere(deed) {
        let here = spot(sys)?;
        // One with a name of its own instead of a number cannot be gone back to.
        return Ok(if here.workspace > 0 { back_as("at", None, json!(here)) } else { Back::None });
    }
    let window = find(deed, sys)??;
    let was = was(deed.card.id, &window, sys)?;
    Ok(was.map_or(Back::None, |was| back_of(deed, &window, &was)))
}

pub fn run(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    if goes_somewhere(deed) {
        return go(deed, sys, paths);
    }
    let window = find(deed, sys)??;
    if let Some(why) = nothing_to_do(deed, &window, sys, paths)? {
        return Ok(Done {
            note: Some(why),
            ..Default::default()
        });
    }
    let mut way = was(deed.card.id, &window, sys)?;
    let changed = clear_the_way(deed, &window, sys).and_then(|()| {
        let window = again(&window.id, sys)?;
        if let Some(way) = &mut way {
            // Only now does a window that was full screen tell its own place.
            if let Some(seen) = was(deed.card.id, &window, sys)? {
                (way.at, way.size) = (seen.at, seen.size);
            }
        }
        change(deed, &window, sys, paths)
    });
    let swapped = direction(deed.card.id).is_some();
    match changed {
        Ok(other) => Ok(Done {
            // `way_back` could not know this yet.
            back: way.filter(|_| swapped || window.full > 0).map(|way| back_of(deed, &window, &Was { other, ..way })),
            ..Default::default()
        }),
        Err(why) => {
            // Half a change, such as a window that floats and could not be
            // pinned, is in no journal. It goes back here.
            if let Some(way) = way {
                let _ = put_back(&window.id, &way, swapped, sys);
            }
            Err(why)
        }
    }
}

fn back_of(deed: &Deed, window: &Window, was: &Was) -> Back {
    back_as(if direction(deed.card.id).is_some() { "swap" } else { "was" }, Some(window.id.clone()), json!(was))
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
    matches!(what, "at" | "was" | "swap")
}

pub fn back(what: &str, on: Option<&WindowId>, was: &Value, sys: &dyn System, _paths: &Paths) -> Result<(), String> {
    const UNREADABLE: &str = "the journal does not say how it was";
    match (what, on) {
        ("at", _) => go_back(&serde_json::from_value(was.clone()).map_err(|_| UNREADABLE)?, sys),
        ("was" | "swap", Some(id)) => {
            let was: Was = serde_json::from_value(was.clone()).map_err(|_| UNREADABLE)?;
            if was == Was::default() {
                return Err(UNREADABLE.into());
            }
            put_back(id, &was, what == "swap", sys)
        }
        _ => Err("this Makase does not know how to take that back".into()),
    }
}

pub fn tell(_deed: &Deed, _sys: &dyn System, _paths: &Paths) -> Result<Told, String> {
    Err("no card asks about windows".into())
}

/// The window of a deed, or why there is none.
fn find(deed: &Deed, sys: &dyn System) -> Result<Result<Window, String>, String> {
    let restores = deed.card.id == "window.restore";
    let found = match deed.on {
        Some(id) => return Ok(hypr::again(id, sys)?.ok_or(GONE.into())),
        // The one used last of those.
        None if restores => hypr::windows(sys)?.into_iter().find(|window| window.workspace_name == MINIMIZED),
        None => hypr::active(sys)?,
    };
    Ok(found.ok_or(if restores { "No window is minimized." } else { NO_WINDOW }.into()))
}

/// The number in `with`. It may come from a saved plan, so it is checked again.
fn number(deed: &Deed) -> Result<i64, String> {
    let number = deed.with.first().and_then(|n| n.parse().ok()).filter(|n| (1..=PER_SCREEN).contains(n));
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

/// The workspace that the number of a deed means on the screen in use.
fn meant(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<i64, String> {
    Ok(block(&spot(sys)?, paths) + number(deed)?)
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
    let why = match deed.card.id {
        "window.full" if window.full == 2 => "This window is full screen already.",
        "window.unfull" if flat => "This window is not full screen.",
        "window.max" if window.full == 1 => "This window fills the screen already.",
        "window.kill" if window.id.pid == 0 => "Hyprland does not say which program this window belongs to.",
        "window.min" if window.workspace_name == MINIMIZED => "This window is minimized already.",
        "window.min" if hidden => "This window is on a hidden workspace. It cannot be minimized from there.",
        "window.restore" if window.workspace_name != MINIMIZED => "This window is not minimized.",
        "window.float" if flat && window.floating => "This window floats already.",
        "window.tile" if flat && !window.floating => "This window is tiled already.",
        "window.pin" if flat && window.pinned => "This window stays on top already.",
        "window.unpin" if !window.pinned => "This window is not kept on top.",
        "window.center" if flat && window.floating && is_centered(window, sys)? => "This window is in the center already.",
        "window.bigger" | "window.smaller" if !window.floating && beside(window, sys)?.is_empty() => "This is the only tiled window here, so it has all the room.",
        "window.left" | "window.right" | "window.up" | "window.down" if window.floating => "This window floats. Only tiled windows can be swapped.",
        "window.left" | "window.right" | "window.up" | "window.down" if beside(window, sys)?.is_empty() => "There is no other window here to swap with.",
        "window.to_ws" if window.workspace == meant(deed, sys, paths)? => return Ok(Some(format!("This window is on workspace {} already.", number(deed)?))),
        "window.to_screen" if hypr::monitors(sys)?.len() < 2 => "There is only one screen.",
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
    if window.pinned && matches!(card, "window.full" | "window.max" | "window.min" | "window.to_ws" | "window.to_screen") {
        turns.push(pin(&window.id, false)?);
    }
    Ok(turns)
}

/// The lines for a card after those of `first`. `min` is a command of Omarchy,
/// and is not here.
fn turns(deed: &Deed, window: &Window, sys: &dyn System, paths: &Paths) -> Result<Vec<Turn>, String> {
    let id = &window.id;
    let card = deed.card.id;
    if let Some(side) = direction(card) {
        // `swap` looks at all windows to see what came of it.
        return Ok(vec![turn("swap", &toward(side), id, |_| true)?]);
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
        // A tiled window has its place from the layout, so it floats first. Where
        // the center is depends on the screen, so `change` looks itself.
        "window.center" => {
            let mut turns = on_if(!window.floating, float(id, true)?);
            turns.push(turn("center", "", id, |_| true)?);
            turns
        }
        "window.bigger" | "window.smaller" => vec![step(deed, window, sys)?],
        "window.restore" => {
            let to = match window.came_from() {
                Some(workspace) => workspace,
                None => hypr::workspace(sys)?,
            };
            vec![turn("move", &format!("workspace=\"{to}\",follow=true,"), id, move |now| now.workspace == to)?]
        }
        "window.to_ws" => {
            let (n, to) = (number(deed)?, meant(deed, sys, paths)?);
            let workspace = format!("workspace=tostring(o.workspaces.workspace_id(hl.get_active_monitor(),{n})),follow=false,");
            vec![turn("move", &workspace, id, move |now| now.workspace == to)?]
        }
        "window.to_screen" => {
            let to = next_screen(window, sys)?;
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
    let card = deed.card.id;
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

const MINIMIZE: &str = "omarchy-hyprland-window-minimize";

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
    first(deed.card.id, window)?.iter().try_for_each(|turn| make(turn, &window.id, sys))
}

/// Makes the change. Tells the window that this one changed places with.
fn change(deed: &Deed, window: &Window, sys: &dyn System, paths: &Paths) -> Result<Option<Other>, String> {
    let id = &window.id;
    if let Some(side) = direction(deed.card.id) {
        return swap(&toward(side), id, sys).map_err(|why| {
            if why.contains("No window to swap with") {
                "There is no window on that side to swap with.".into()
            } else {
                why
            }
        });
    }
    match deed.card.id {
        "window.close" | "window.kill" => {
            hypr::tell(&turns(deed, window, sys, paths)?[0].lua, sys)?;
            is_gone(id, sys)?.then_some(()).ok_or(if deed.card.id == "window.kill" {
                "The program did not end.".into()
            } else {
                "The window is still open. It may be asking you something.".into()
            })
        }
        "window.min" => minimize(id, sys),
        "window.bigger" | "window.smaller" => resize(deed, id, sys),
        "window.center" => {
            turns(deed, window, sys, paths)?.iter().try_for_each(|turn| make(turn, id, sys))?;
            let centered = hypr::wait(|| is_centered(&again(id, sys)?, sys), |centered| *centered)?;
            centered.then_some(()).ok_or(UNCHANGED.into())
        }
        "window.glass" | "window.solid" => {
            let to = if deed.card.id == "window.glass" { GLASS } else { 1.0 };
            set_opacity(id, [to; 2], sys)
        }
        "window.to_ws" => {
            let turn = turns(deed, window, sys, paths)?.remove(0);
            // A Hyprland without Omarchy's workspaces counts them through.
            let n = number(deed)?;
            match hypr::tell(&turn.lua, sys) {
                Ok(()) => settle(&turn.done, id, sys),
                Err(_) => {
                    let plain = format!("workspace=\"{n}\",follow=false,");
                    make(&self::turn("move", &plain, id, move |now| now.workspace == n)?, id, sys)
                }
            }
        }
        "window.restore" => {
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
    tiles.retain(|window| !window.floating);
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

fn minimize(id: &WindowId, sys: &dyn System) -> Result<(), String> {
    hypr::at(id)?;
    let out = sys
        .run(MINIMIZE, std::slice::from_ref(&id.address))
        .map_err(|why| format!("could not start {MINIMIZE}: {why}"))?;
    // It does nothing and says so to nobody when there is no dock.
    if out.ok && hypr::wait(|| again(id, sys), |now| now.workspace_name == MINIMIZED)? {
        Ok(())
    } else {
        Err("Minimizing needs the dock.".into())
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

/// The other tiled windows on the same workspace.
fn beside(window: &Window, sys: &dyn System) -> Result<Vec<Window>, String> {
    let is_beside = |other: &Window| other.workspace == window.workspace && !other.floating && other.id != window.id;
    Ok(hypr::windows(sys)?.into_iter().filter(is_beside).collect())
}

fn near(one: [i64; 2], other: [i64; 2]) -> bool {
    (0..2).all(|axis| (one[axis] - other[axis]).abs() <= CLOSE_BY)
}

/// Whether the window is in the middle of what the bar leaves of its screen.
fn is_centered(window: &Window, sys: &dyn System) -> Result<bool, String> {
    let screen = hypr::monitors(sys)?.into_iter().find(|screen| screen.id == window.monitor);
    let screen = screen.ok_or("Hyprland did not say where the screen of that window is")?;
    let mut room = screen.size.map(|side| side as f64 / screen.scale);
    if screen.turn % 2 == 1 {
        room.reverse();
    }
    Ok((0..2).all(|axis| {
        let taken = screen.reserved[axis] - screen.reserved[axis + 2];
        let middle = screen.at[axis] as f64 + (room[axis] + taken as f64) / 2.0;
        (window.at[axis] as f64 + window.size[axis] as f64 / 2.0 - middle).abs() <= CLOSE_BY as f64
    }))
}

// Size.

/// The line that makes a window a step bigger or smaller, as it is tried first.
fn step(deed: &Deed, window: &Window, sys: &dyn System) -> Result<Turn, String> {
    let by = by(deed);
    let size = window.size;
    let by = match window.floating {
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
    if deed.card.id == "window.bigger" {
        STEP
    } else {
        -STEP
    }
}

fn relative(by: [i64; 2]) -> String {
    format!("x={},y={},relative=true,", by[0], by[1])
}

/// The ways a tiled window can get bigger, 0 for wider and 1 for higher. The
/// first one has a window beside it to take the room from.
fn ways_to_grow(window: &Window, sys: &dyn System) -> Result<[usize; 2], String> {
    let is_next_to = |other: &Window| other.at[0] >= window.at[0] + window.size[0] || window.at[0] >= other.at[0] + other.size[0];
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
    } else {
        let [one, other] = ways_to_grow(&window, sys)?;
        stretch(id, one, by(deed), sys)? || stretch(id, other, by(deed), sys)?
    };
    let way = if by(deed) > 0 { "bigger" } else { "smaller" };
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
            ..full
        },
        // A size and a place mean nothing without it.
        "window.float" | "window.center" | "window.bigger" | "window.smaller" => Was {
            floating: Some(window.floating),
            ..placed
        },
        "window.tile" => Was {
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
        "window.left" | "window.right" | "window.up" | "window.down" | "window.min" | "window.to_ws" | "window.to_screen" => {
            let Some(workspace) = Space::of(window) else { return Ok(None) };
            let moved = direction(card).is_none();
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
    if let Some(to) = was.opacity {
        set_opacity(id, to, sys)?;
    }
    if was.front {
        bring_to_front(id, sys)?;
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
    swap(&format!("target=\"{}\",", hypr::at(other)?), id, sys).map(|_| ())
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

fn goes_somewhere(deed: &Deed) -> bool {
    deed.card.id.starts_with("ws.") || deed.card.id == "screen.next"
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
    match deed.card.id {
        "ws.go" => match number(deed)? {
            n if n == now => Ok(Route::Stay(format!("You are on workspace {n} already."))),
            n => Ok(to_number(n)),
        },
        "ws.next" | "ws.prev" => {
            let next = deed.card.id == "ws.next";
            if has_others(here, sys)? {
                // Round the workspaces in use, as with Omarchy's keys.
                return to(focus("workspace", if next { "m+1" } else { "m-1" }));
            }
            // Going round one workspace would stay on it.
            match now + if next { 1 } else { -1 } {
                n if (1..=PER_SCREEN).contains(&n) => Ok(to_number(n)),
                _ if next => stay("This is the last workspace."),
                _ => stay("This is the first workspace."),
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
                None => stay("Every workspace has a window on it."),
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
    } else if deed.card.id == "ws.last" {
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
                omarchy: Cell::new(true),
                dock: Cell::new(true),
                floats: Cell::new("none"),
                scrolls: Cell::new(false),
                deaf: Cell::new(false),
                refuses: Cell::new("nothing is refused"),
                left: Cell::new(false),
                boxed: Cell::new(false),
                astray: Cell::new(false),
                started: RefCell::default(),
                keys: RefCell::new(SUPER_W.into()),
                sent: RefCell::default(),
                paths: temp_paths(),
            };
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

        /// Side by side, in the order of the list, under a bar of 26.
        fn tile(&self) {
            let mut wins = self.wins.borrow_mut();
            let mut spaces: Vec<String> = wins.iter().map(|win| win.workspace.clone()).collect();
            spaces.dedup();
            for space in spaces {
                let mut tiled: Vec<&mut Win> = wins.iter_mut().filter(|win| !win.floating && win.workspace == space).collect();
                let count = tiled.len();
                let mut x = 0.0;
                for (n, win) in tiled.iter_mut().enumerate() {
                    let share = match (count, n) {
                        (2, 0) => self.split.get(),
                        (2, _) => 1.0 - self.split.get(),
                        _ => 1.0 / count as f64,
                    };
                    (win.at, win.size) = ([1280.0 * win.screen as f64 + x, 26.0], [1280.0 * share, 774.0]);
                    x += 1280.0 * share;
                }
                let scrolled = tiled.iter().find(|win| self.scrolls.get() && win.address == "0xa").map(|win| win.at[0] - 17.0);
                tiled.iter_mut().for_each(|win| win.at[0] -= scrolled.unwrap_or(0.0));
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
            if let Some(rest) = line.strip_prefix("hl.dsp.focus({") {
                return self.focus(rest);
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
                            self.split.set((self.split.get() + by[0] / 1280.0).clamp(0.05, 0.95));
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
            assert_eq!((program, args.len()), (MINIMIZE, 1));
            self.sent.borrow_mut().push(format!("{program} {}", args[0]));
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
    fn a_window_swaps_with_the_one_beside_it() {
        let desk = Desk::new();
        there_and_back("window.right", &[], &desk, |win| assert_eq!(win.at[0], 640.0));
        let why = apply("window.left", &[], &desk).unwrap_err();
        assert_eq!(why, "There is no window on that side to swap with.");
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
        assert_eq!(apply("window.min", &[], &desk).unwrap_err(), "Minimizing needs the dock.");
        desk.edit("0xa", |win| win.workspace = "special:scratchpad".into());
        let on = desk.id();
        let deed = Deed::of("window.min", &[], Some(&on)).unwrap();
        assert!(plan(&deed, &desk, &temp_paths()).unwrap().already.unwrap().contains("hidden workspace"));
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

    /// Every card with a deed, on a desktop where it can run.
    fn each_card() -> Vec<(&'static str, Vec<&'static str>, Desk)> {
        let deeds = cards::all().filter(|card| card.how == How::Do(Owner::Window));
        let made = deeds.map(|card| {
            let desk = Desk::new();
            match card.id {
                "window.unfull" => desk.edit("0xa", |win| win.full = 2),
                "window.tile" | "window.center" => floating(&desk),
                "window.unpin" => floating(&desk).edit("0xa", |win| win.pinned = true),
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
                _ => &desk,
            };
            (card.id, if card.slots.is_empty() { vec![] } else { vec!["4"] }, desk)
        });
        made.collect()
    }

    #[test]
    fn an_ok_that_changed_nothing_is_a_failure() {
        // Each one is waited for, so they fail side by side.
        std::thread::scope(|scope| {
            for (card, with, desk) in each_card() {
                scope.spawn(move || {
                    desk.deaf.set(true);
                    desk.dock.set(false);
                    assert!(apply(card, &with, &desk).is_err(), "{card}");
                });
            }
        });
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
        for (card, with, desk) in each_card().into_iter().filter(|(card, ..)| card.starts_with("window.")) {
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
        for (card, with, desk) in each_card().into_iter().filter(|(card, ..)| card.starts_with("window.")) {
            let on = desk.id();
            let (with, paths) = (words(&with), temp_paths());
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
            if card.starts_with("window.") {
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
        for (card, with, desk) in each_card().into_iter().filter(|(card, ..)| card.starts_with("window.")) {
            let odd = "0xa\"})--";
            let on = WindowId { address: odd.into(), ..desk.id() };
            desk.edit("0xa", |win| win.address = odd.into());
            let (with, paths) = (words(&with), temp_paths());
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
            // All of them, and not this one.
            ("make windows transparent", "glass.on"),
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
            "close all windows",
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
        for request in ["make this window wider", "widen this window", "make this window narrower", "wider window"] {
            assert!(read(request).is_none_or(|(_, evidence)| evidence == Evidence::Guess), "{request}");
        }
    }
}

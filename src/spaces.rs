//! Workspaces as a whole, and one screen beside others.
//!
//! A workspace goes to another screen with everything on it, and it gets a layout
//! of its own. A screen that is not in use gets its own brightness and scale. The
//! cards are in `src/cards/spaces.rs`. Omarchy does the work, and each change is
//! read back.

use crate::cards::Value;
use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::{self, Monitor, WindowId};
use crate::journal::Back;
use crate::policy;
use crate::screen;
use crate::slot::Took;
use crate::system::{words, Paths, System};
use crate::window::{self, named_screen, spot};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

const LIGHT: &str = "omarchy-brightness-display";
const SCALE: &str = "omarchy-hyprland-monitor-scaling";
const LAYOUT: &str = "omarchy-hyprland-workspace-layout-current";
const USUAL_LAYOUT: &str = "omarchy-hyprland-workspace-layout-default";
const SET_LAYOUT: &str = "omarchy-hyprland-workspace-layout-toggle";
const ARRANGE: &str = "omarchy-hyprland-monitor-layout";
const ONLY_ONE: &str = "There is only one screen.";
const UNREADABLE: &str = "the journal does not say how it was";

/// What the deeds are called in the journal.
const PLACE: &str = "place";
const MODE: &str = "mode";
const BRIGHT: &str = "bright";
const SIZE: &str = "size";
const ORDER: &str = "order";

/// The layouts as Omarchy calls them, and what people read.
const LAYOUTS: &[(&str, &str)] = &[("dwindle", "tiled"), ("scrolling", "in a strip that scrolls"), ("floating", "floating")];

/// The card that does to one screen that is named what this one does to the one in
/// use.
pub fn for_one(card: &str) -> Option<&'static str> {
    const ONES: &[(&str, &str)] = &[
        ("light.up", "bright.up"),
        ("light.down", "bright.down"),
        ("light.set", "bright.set"),
        ("scale.up", "scaled.up"),
        ("scale.down", "scaled.down"),
        ("scale.set", "scaled.set"),
    ];
    ONES.iter().find(|(of_this, _)| *of_this == card).map(|(_, one)| *one)
}

/// "150%", "1.5", "1.5x" and "150 percent" are `1.5`. The ones Makase sets are
/// those that `policy` has.
pub fn scale(words: &[&str]) -> Took {
    let text = words.join(" ").to_lowercase();
    let (number, is_share) = match text.strip_suffix('%').or(text.strip_suffix("percent")) {
        Some(number) => (number.trim(), true),
        None => (text.trim_end_matches('x').trim_start_matches('x').trim_end_matches(" times").trim(), false),
    };
    if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.') {
        return match &text[..] {
            "double" | "twice" => Took::Yes(Value { id: "2".into(), says: "2".into() }),
            _ => Took::No,
        };
    }
    let Ok(said) = number.parse::<f64>() else { return Took::No };
    let to = if is_share || said >= 50.0 { said / 100.0 } else { said };
    let id = to.to_string();
    let line = [&words_of(SCALING)[..], std::slice::from_ref(&id)].concat();
    if policy::find(&line).is_some_and(|rule| policy::check(rule, &line).is_ok()) {
        return Took::Yes(Value { says: id.clone(), id });
    }
    Took::Says("Makase sets the scale to 1, 1.25, 1.5, 1.6, 1.75, 2, 2.5, 3 or 4.".into())
}

const SCALING: &str = "hyprland monitor scaling";

fn words_of(line: &str) -> Vec<String> {
    words(&line.split(' ').collect::<Vec<_>>())
}

fn first<'a>(deed: &Deed<'a>) -> &'a str {
    deed.with.first().map_or("", String::as_str)
}

fn last<'a>(deed: &Deed<'a>) -> &'a str {
    deed.with.last().map_or("", String::as_str)
}

/// What a program prints, without the line end. `None` if it fails or says nothing.
fn said(program: &str, args: &[&str], sys: &dyn System) -> Option<String> {
    let out = sys.ask(program, &words(args)).ok().filter(|out| out.ok)?;
    Some(out.stdout.trim().to_string()).filter(|said| !said.is_empty())
}

// A workspace on another screen.

/// Where a workspace was, for the way back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Place {
    /// The screen and the workspace from before.
    from: window::Spot,
    /// What the workspace is called on the other screen. Omarchy gives it a number
    /// of that screen.
    #[serde(default)]
    now: i64,
    /// The workspace that was in use, if another one was moved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    view: Option<i64>,
}

/// The screen the workspace goes to, or why there is none.
fn goal(deed: &Deed, here: &window::Spot, sys: &dyn System) -> Result<Result<Monitor, String>, String> {
    let mut all = hypr::monitors(sys)?;
    if deed.card.id == "space.to_named" {
        let to = named_screen(last(deed), sys)?;
        let is_there = to.name == here.screen;
        return Ok(if is_there { Err(format!("This workspace is on {} already.", to.name)) } else { Ok(to) });
    }
    if all.len() < 2 {
        return Ok(Err(ONLY_ONE.into()));
    }
    let at = all.iter().position(|screen| screen.name == here.screen).unwrap_or(0);
    let side = match deed.card.id {
        "space.to_side" => last(deed),
        _ => "",
    };
    let axis = usize::from(["top", "bottom"].contains(&side));
    let before = ["left", "top"].contains(&side);
    let now = all[at].at[axis];
    let is_flat = all.iter().all(|screen| screen.at[axis] == all[0].at[axis]);
    // Hyprland has not said where they are, or the side does not matter.
    let found = if side.is_empty() || axis == 0 && is_flat && all.iter().all(|screen| screen.at == all[0].at) {
        Some((at + 1) % all.len())
    } else {
        let beyond = |place: i64| if before { now - place } else { place - now };
        (0..all.len()).filter(|one| beyond(all[*one].at[axis]) > 0).min_by_key(|one| beyond(all[*one].at[axis]))
    };
    let Some(found) = found else {
        return Ok(Err("There is no screen on that side.".into()));
    };
    let to = all.swap_remove(found);
    if window::is_plain(&to.name) {
        Ok(Ok(to))
    } else {
        Err("that is not the name of a screen".into())
    }
}

fn to_screen(name: &str) -> Result<String, String> {
    window::is_plain(name)
        .then(|| format!("o.workspaces.move_to_monitor(\"{name}\")"))
        .ok_or("that is not the name of a screen".into())
}

/// "Move workspace 3": the number of it on this screen.
fn numbered(deed: &Deed) -> Option<&'static str> {
    const NUMBERS: [&str; 10] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"];
    (deed.card.id == "space.other_to_screen").then(|| NUMBERS.into_iter().find(|n| *n == first(deed))).flatten()
}

/// Moves the workspace in use, and tells where the user is then.
fn move_it(to: &str, sys: &dyn System) -> Result<window::Spot, String> {
    hypr::tell(&to_screen(to)?, sys)?;
    if !hypr::wait(|| spot(sys), |now| now.screen == to)? {
        return Err("Hyprland said yes, and the workspace stayed on its screen.".into());
    }
    spot(sys)
}

fn place_back(place: &Place) -> Back {
    deed_back(PLACE, json!(place))
}

fn moved(deed: &Deed, sys: &dyn System) -> Result<Done, String> {
    let here = spot(sys)?;
    let to = match goal(deed, &here, sys)? {
        Ok(to) => to,
        Err(why) => {
            return Ok(Done {
                note: Some(why),
                ..Done::default()
            })
        }
    };
    let mut from = here.clone();
    if let Some(n) = numbered(deed) {
        hypr::tell(&format!("o.workspaces.focus({n})"), sys)?;
        // The one in use may be that one already, so nothing has to change.
        hypr::wait(|| spot(sys), |now| *now != here)?;
        from = spot(sys)?;
    }
    let now = move_it(&to.name, sys)?;
    Ok(Done {
        back: Some(place_back(&Place {
            view: (from.workspace != here.workspace).then_some(here.workspace),
            from,
            now: now.workspace,
        })),
        ..Done::default()
    })
}

fn bring_back(place: &Place, sys: &dyn System) -> Result<(), String> {
    if place.now < 1 {
        return Err(UNREADABLE.into());
    }
    if !hypr::monitors(sys)?.iter().any(|screen| screen.name == place.from.screen) {
        return Err(format!(
            "{} is not connected any more.",
            if window::is_plain(&place.from.screen) { &place.from.screen } else { "The screen" }
        ));
    }
    let go = |to: i64| -> Result<(), String> {
        if spot(sys)?.workspace == to {
            return Ok(());
        }
        hypr::tell(&format!("hl.dsp.focus({{workspace=\"{to}\"}})"), sys)?;
        let is_there = hypr::wait(|| spot(sys), |now| now.workspace == to)?;
        is_there.then_some(()).ok_or("Hyprland did not go to that workspace.".into())
    };
    go(place.now)?;
    // Somebody moved it back by hand.
    if spot(sys)?.screen != place.from.screen {
        move_it(&place.from.screen, sys)?;
    }
    match place.view {
        Some(view) if view > 0 => go(view),
        _ => Ok(()),
    }
}

// Where the two screens are beside each other.

/// A screen and where its left top corner is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Corner {
    screen: String,
    at: [i64; 2],
}

fn corner(screen: &Monitor, at: [i64; 2]) -> Corner {
    Corner { screen: screen.name.clone(), at }
}

/// How much room a screen takes, in the points of Hyprland.
fn room(screen: &Monitor) -> [i64; 2] {
    let size = screen.size.map(|length| (length as f64 / screen.scale.max(0.1)).round() as i64);
    if screen.turn % 2 == 1 {
        [size[1], size[0]]
    } else {
        size
    }
}

/// Where both screens go, or why nothing moves.
fn order(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Result<[Corner; 2], String>, String> {
    let has = |program: &str| paths.bins().any(|bin| bin.join(program).exists());
    if has(LIGHT) && !has(ARRANGE) {
        return Ok(Err("This Omarchy cannot move a screen beside another one. That came with Omarchy 4.6.".into()));
    }
    let all = hypr::monitors(sys)?;
    let [one, two] = &all[..] else {
        let why = if all.len() < 2 {
            ONLY_ONE
        } else {
            "More than two screens are here. Type: open the display panel, and drag them there"
        };
        return Ok(Err(why.into()));
    };
    if !all.iter().all(|screen| window::is_plain(&screen.name)) {
        return Err("that is not the name of a screen".into());
    }
    let is_one = |screen: &Monitor| deed.card.id == "place.side" && screen.name == first(deed);
    let (moves, stays, side) = match deed.card.id {
        "place.side" if is_one(one) => (one, two, last(deed)),
        "place.side" if is_one(two) => (two, one, last(deed)),
        "place.side" => return Err(format!("{} is not connected.", if window::is_plain(first(deed)) { first(deed) } else { "That screen" })),
        _ if one.at[0] + room(one)[0] <= two.at[0] => (one, two, "right"),
        _ if two.at[0] + room(two)[0] <= one.at[0] => (one, two, "left"),
        _ if one.at[1] < two.at[1] => (one, two, "bottom"),
        _ => (one, two, "top"),
    };
    let (size, other) = (room(moves), room(stays));
    let (moved, stayed) = match side {
        "left" => ([0, 0], [size[0], 0]),
        "right" => ([other[0], 0], [0, 0]),
        "top" => ([0, 0], [0, size[1]]),
        "bottom" => ([0, other[1]], [0, 0]),
        _ => return Err("that is no side of a screen".into()),
    };
    let apart = [moves.at[0] - stays.at[0], moves.at[1] - stays.at[1]];
    let is_there = match side {
        "left" => apart[0] <= -size[0],
        "right" => apart[0] >= other[0],
        "top" => apart[1] <= -size[1],
        _ => apart[1] >= other[1],
    };
    if is_there {
        return Ok(Err(format!("{} is there already.", moves.name)));
    }
    Ok(Ok([corner(moves, moved), corner(stays, stayed)]))
}

fn arguments(corners: &[Corner; 2]) -> Vec<String> {
    corners.iter().map(|one| format!("{}={}x{}", one.screen, one.at[0], one.at[1])).collect()
}

fn arrange(corners: &[Corner; 2], sys: &dyn System) -> Result<(), String> {
    for one in corners {
        named_screen(&one.screen, sys)?;
    }
    let out = sys.run(ARRANGE, &arguments(corners)).map_err(|why| format!("could not run `{ARRANGE}`: {why}"))?;
    // Hyprland may move both by the same way, so only how they are beside each
    // other counts.
    let apart = |at: [[i64; 2]; 2]| [at[0][0] - at[1][0], at[0][1] - at[1][1]];
    let now = || Ok(apart([named_screen(&corners[0].screen, sys)?.at, named_screen(&corners[1].screen, sys)?.at]));
    let is_so = out.ok && hypr::wait(now, |now| *now == apart([corners[0].at, corners[1].at]))?;
    is_so.then_some(()).ok_or("Omarchy did not move the screens.".into())
}

// The layout of the workspace in use.

/// The layout a card is for. `None` for the one before.
fn wanted(card: &str) -> Option<&'static str> {
    match card {
        "layout.tile" => Some("dwindle"),
        "layout.scroll" => Some("scrolling"),
        "layout.float" => Some("floating"),
        _ => None,
    }
}

fn is_layout(name: &str) -> Option<&'static str> {
    LAYOUTS.iter().map(|(name, _)| *name).find(|one| *one == name)
}

fn layout(program: &str, sys: &dyn System) -> Result<&'static str, String> {
    let now = said(program, &[], sys).unwrap_or_default();
    is_layout(&now).ok_or("Omarchy did not say which layout this workspace has.".into())
}

fn called(layout: &str) -> &'static str {
    LAYOUTS.iter().find(|(name, _)| *name == layout).map_or("", |(_, says)| says)
}

/// Omarchy 4.5 only goes from one layout to the next, so there it takes one step
/// or two.
fn lay_out(to: &str, sys: &dyn System) -> Result<(), String> {
    let is_so = || layout(LAYOUT, sys).is_ok_and(|now| now == to);
    let run = |args: &[&str]| sys.run(SET_LAYOUT, &words(args)).map_err(|why| format!("could not run `{SET_LAYOUT}`: {why}"));
    if run(&[to])?.ok && is_so() {
        return Ok(());
    }
    for _ in 1..LAYOUTS.len() {
        if is_so() {
            return Ok(());
        }
        run(&[])?;
    }
    is_so().then_some(()).ok_or("Omarchy did not change the layout of this workspace.".into())
}

// One screen by its name.

/// The argument for Omarchy's command: a step or a level.
fn level(deed: &Deed) -> Result<String, String> {
    Ok(match deed.card.id {
        "bright.up" => "+10%".into(),
        "bright.down" => "10%-".into(),
        "bright.set" => match last(deed).parse::<u32>() {
            Ok(n) if (1..=100).contains(&n) => format!("{n}%"),
            _ => return Err("The brightness goes from 1% to 100%.".into()),
        },
        "scaled.up" => "up".into(),
        "scaled.down" => "down".into(),
        _ => match scale(&[last(deed)]) {
            Took::Yes(value) => value.id,
            _ => return Err("that is no scale for a screen".into()),
        },
    })
}

fn is_light(deed: &Deed) -> bool {
    deed.card.id.starts_with("bright.")
}

fn brightness(screen: &str, sys: &dyn System) -> Option<u32> {
    let now = said(LIGHT, &["--monitor", screen], sys)?;
    now.trim_end_matches('%').parse().ok().filter(|now| *now <= 100)
}

/// The screen of a laptop says at once how bright it is. Another one can take a
/// second, which is too long for a plan.
fn is_own(screen: &str) -> bool {
    ["eDP-", "LVDS-", "DSI-"].iter().any(|plug| screen.starts_with(plug))
}

/// Omarchy 4.5 has one scale command for the screen in use. `None` when its script
/// cannot be read.
fn scales_by_name(paths: &Paths) -> Option<bool> {
    let script = paths.bins().find_map(|bin| std::fs::read_to_string(bin.join(SCALE)).ok())?;
    Some(script.contains("--monitor"))
}

fn plan_for_one(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Planned, String> {
    let screen = named_screen(first(deed), sys)?;
    let (name, level) = (&screen.name, level(deed)?);
    let program = if is_light(deed) { LIGHT } else { SCALE };
    let already = match deed.card.id {
        _ if !is_light(deed) && scales_by_name(paths) == Some(false) => Some(format!(
            "This Omarchy changes the scale of the screen in use and of no other. Go to {name} first, and then ask for it there."
        )),
        "scaled.set" if level.parse() == Ok(screen.scale) => Some(format!("{name} has that scale already.")),
        "scaled.up" if screen.scale >= 4.0 => Some(format!("Everything on {name} is as big as it gets already.")),
        "scaled.down" if screen.scale <= 1.0 => Some(format!("Everything on {name} is as small as it gets already.")),
        _ if is_light(deed) && is_own(name) => match (deed.card.id, brightness(name, sys)) {
            ("bright.up", Some(100)) => Some(format!("{name} is as bright as it gets already.")),
            ("bright.down", Some(0 | 1)) => Some(format!("{name} is as dark as it gets already.")),
            ("bright.set", Some(now)) if level == format!("{now}%") => Some(format!("{name} is at {now}% brightness already.")),
            _ => None,
        },
        _ => None,
    };
    Ok(Planned {
        says: deed.with.to_vec(),
        detail: format!("{program} --monitor {name} {level}"),
        about: (!is_light(deed)).then(|| format!("{name} has the scale {} now.", screen.scale)),
        already,
        ..Planned::default()
    })
}

fn change_one(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    let name = named_screen(first(deed), sys)?.name;
    if is_light(deed) {
        return dim(&name, &level(deed)?, sys).map(|()| Done::default());
    }
    if let Some(why) = screen::may_go_back(sys) {
        return Err(why);
    }
    if scales_by_name(paths) == Some(false) {
        return Err("This Omarchy changes the scale of the screen in use and of no other.".into());
    }
    zoom(&name, &level(deed)?, sys).map(|()| Done::default())
}

fn dim(name: &str, level: &str, sys: &dyn System) -> Result<(), String> {
    let out = sys
        .run(LIGHT, &words(&["--monitor", name, level]))
        .map_err(|why| format!("could not run `{LIGHT}`: {why}"))?;
    let cannot = || format!("{name} did not take another brightness. Not every screen lets a computer change it.");
    out.ok.then_some(()).ok_or_else(cannot)
}

fn zoom(name: &str, scale: &str, sys: &dyn System) -> Result<(), String> {
    let now = || Ok(named_screen(name, sys)?.scale);
    let before = now()?;
    let out = sys
        .run(SCALE, &words(&["--monitor", name, scale]))
        .map_err(|why| format!("could not run `{SCALE}`: {why}"))?;
    // A scale that leaves half a pixel becomes the next one that does not.
    let is_changed = out.ok && hypr::wait(now, |now| (now - before).abs() > 0.001)?;
    is_changed.then_some(()).ok_or(format!("Omarchy did not change the scale of {name}."))
}

// What `deed.rs` calls.

pub fn plan(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Planned, String> {
    let planned = Planned {
        says: deed.with.to_vec(),
        ..Planned::default()
    };
    let id = deed.card.id;
    if id.starts_with("space.") {
        let here = spot(sys)?;
        if here.workspace < 1 && numbered(deed).is_none() {
            return Err("This workspace has no number, and Omarchy only moves those that have one.".into());
        }
        return Ok(match goal(deed, &here, sys)? {
            Err(why) => Planned { already: Some(why), ..planned },
            Ok(to) => Planned {
                detail: match numbered(deed) {
                    Some(n) => format!("o.workspaces.focus({n})\n{}", to_screen(&to.name)?),
                    None => to_screen(&to.name)?,
                },
                about: Some(format!("It goes to {} with all its windows.", to.name)),
                ..planned
            },
        });
    }
    if id.starts_with("layout.") {
        let now = layout(LAYOUT, sys);
        return Ok(match wanted(id) {
            Some(to) => Planned {
                already: (now == Ok(to)).then(|| format!("The windows on this workspace are {} already.", called(to))),
                detail: format!("{SET_LAYOUT} {to}"),
                ..planned
            },
            None => Planned {
                detail: format!("{SET_LAYOUT} back"),
                about: now.ok().map(|now| format!("Now the windows are {}.", called(now))),
                ..planned
            },
        });
    }
    if id.starts_with("place.") {
        return Ok(match order(deed, sys, paths)? {
            Err(why) => Planned { already: Some(why), ..planned },
            Ok(corners) => Planned {
                detail: format!("{ARRANGE} {}", arguments(&corners).join(" ")),
                ..planned
            },
        });
    }
    plan_for_one(deed, sys, paths)
}

pub fn way_back(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Back, String> {
    let id = deed.card.id;
    Ok(match id {
        // Where it ends up is known after it only.
        _ if id.starts_with("space.") => place_back(&Place {
            from: spot(sys)?,
            now: 0,
            view: None,
        }),
        _ if id.starts_with("place.") => deed_back(ORDER, json!(hypr::monitors(sys)?.iter().map(|screen| corner(screen, screen.at)).collect::<Vec<_>>())),
        _ if id.starts_with("layout.") => deed_back(MODE, json!({ "layout": layout(LAYOUT, sys)? })),
        _ if is_light(deed) => brightness(first(deed), sys).map_or(Back::None, |now| deed_back(BRIGHT, json!({ "screen": first(deed), "level": now.max(1) }))),
        _ => deed_back(SIZE, json!({ "screen": first(deed), "scale": named_screen(first(deed), sys)?.scale })),
    })
}

pub fn run(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Done, String> {
    match deed.card.id {
        id if id.starts_with("space.") => moved(deed, sys),
        id if id.starts_with("place.") => match order(deed, sys, paths)? {
            Ok(corners) => arrange(&corners, sys).map(|()| Done::default()),
            Err(why) => Ok(Done {
                note: Some(why),
                ..Done::default()
            }),
        },
        "layout.back" => {
            let before = layout(LAYOUT, sys)?;
            let out = sys.run(SET_LAYOUT, &words(&["back"])).map_err(|why| format!("could not run `{SET_LAYOUT}`: {why}"))?;
            let is_other = out.ok && layout(LAYOUT, sys)? != before;
            is_other.then(Done::default).ok_or("Omarchy did not change the layout of this workspace.".into())
        }
        id if id.starts_with("layout.") => lay_out(wanted(id).unwrap_or_default(), sys).map(|()| Done::default()),
        _ => change_one(deed, sys, paths),
    }
}

fn deed_back(what: &str, was: Json) -> Back {
    Back::Deed {
        owner: crate::cards::Owner::Space.name().into(),
        what: what.into(),
        on: None,
        was,
    }
}

/// What `back` can take back.
pub fn knows(what: &str) -> bool {
    [PLACE, MODE, BRIGHT, SIZE, ORDER].contains(&what)
}

pub fn back(what: &str, _on: Option<&WindowId>, was: &Json, sys: &dyn System, _paths: &Paths) -> Result<(), String> {
    // A name from the journal is held against the screens that are there.
    let screen = || named_screen(was["screen"].as_str().ok_or(UNREADABLE)?, sys);
    match what {
        PLACE => bring_back(&serde_json::from_value(was.clone()).map_err(|_| UNREADABLE)?, sys),
        ORDER => {
            let corners: [Corner; 2] = serde_json::from_value(was.clone()).map_err(|_| UNREADABLE)?;
            arrange(&corners, sys)
        }
        MODE => lay_out(was["layout"].as_str().and_then(is_layout).ok_or(UNREADABLE)?, sys),
        BRIGHT => {
            let level = was["level"].as_u64().filter(|level| (1..=100).contains(level)).ok_or(UNREADABLE)?;
            dim(&screen()?.name, &format!("{level}%"), sys)
        }
        SIZE => {
            let scale = was["scale"].as_f64().filter(|scale| (1.0..=4.0).contains(scale)).ok_or(UNREADABLE)?;
            let now = screen()?;
            if (now.scale - scale).abs() < 0.001 {
                return Ok(());
            }
            zoom(&now.name, &scale.to_string(), sys)
        }
        _ => Err("this Makase does not know how to take that back".into()),
    }
}

pub fn tell(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Told, String> {
    let text = match deed.card.id {
        "layout.which" => format!(
            "The windows on this workspace are {}. Omarchy calls that layout {}.",
            called(layout(LAYOUT, sys)?),
            layout(LAYOUT, sys)?
        ),
        "layout.usual" => format!(
            "New workspaces use the {} layout, so their windows are {}.",
            layout(USUAL_LAYOUT, sys)?,
            called(layout(USUAL_LAYOUT, sys)?)
        ),
        id => {
            let screen = named_screen(first(deed), sys)?;
            let name = &screen.name;
            match id {
                "screen.light" => brightness(name, sys).map_or(format!("{name} does not say how bright it is. Not every screen does."), |now| {
                    format!("{name} is at {now}% brightness.")
                }),
                "screen.scale" => format!("{name} has the scale {}.", screen.scale),
                "screen.turned" => match screen.turn {
                    0 => format!("{name} is not turned. The picture is upright, in landscape."),
                    1 => format!("{name} is turned by 90 degrees, so the picture is in portrait."),
                    2 => format!("{name} is turned by 180 degrees, so the picture is upside down."),
                    3 => format!("{name} is turned by 270 degrees, so the picture is in portrait."),
                    _ => format!("The picture on {name} is mirrored."),
                },
                "screen.picture" => {
                    let all: Vec<Json> = serde_json::from_str(&sys.hypr("j/monitors").unwrap_or_default()).unwrap_or_default();
                    let rate = all.iter().find(|one| one["name"] == name.as_str()).and_then(|one| one["refreshRate"].as_f64());
                    let rate = rate.map_or(String::new(), |rate| format!(" at {} Hz", rate.round()));
                    format!("{name} is {} by {}{rate}.", screen.size[0], screen.size[1])
                }
                "screen.shows" => {
                    let n = screen.workspace
                        - window::block(
                            &window::Spot {
                                workspace: screen.workspace,
                                screen: name.clone(),
                            },
                            paths,
                        );
                    let windows: Vec<_> = hypr::windows(sys)?.into_iter().filter(|window| window.workspace == screen.workspace).collect();
                    let open = match windows.len() {
                        0 => "It is empty.".into(),
                        1 => "One window is on it.".into(),
                        n => format!("{n} windows are on it."),
                    };
                    format!("{name} shows workspace {n}. {open}")
                }
                _ => return Err(format!("`{id}` is no question about a screen")),
            }
        }
    };
    Ok(Told { text, secret: false })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::Output;
    use std::cell::{Cell, RefCell};
    use std::io;

    /// Two screens, with workspaces 1 to 10 on the first and 11 to 20 on the other.
    struct Desk {
        /// The screen in use.
        on: Cell<usize>,
        shows: RefCell<[i64; 2]>,
        layout: RefCell<String>,
        at: RefCell<[[i64; 2]; 2]>,
        light: Cell<u32>,
        scale: Cell<f64>,
        /// Omarchy 4.5 knows no name of a layout.
        is_old: bool,
        log: RefCell<Vec<String>>,
    }

    const NAMES: [&str; 2] = ["eDP-1", "DP-2"];

    impl Desk {
        fn new() -> Desk {
            Desk {
                on: Cell::new(0),
                shows: RefCell::new([2, 11]),
                layout: RefCell::new("dwindle".into()),
                at: RefCell::new([[0, 0], [1920, 0]]),
                light: Cell::new(50),
                scale: Cell::new(1.5),
                is_old: false,
                log: RefCell::default(),
            }
        }

        fn says(&self, stdout: &str) -> io::Result<Output> {
            Ok(Output {
                ok: true,
                stdout: format!("{stdout}\n"),
                ..Output::default()
            })
        }
    }

    impl System for Desk {
        fn hypr(&self, request: &str) -> io::Result<String> {
            let shows = *self.shows.borrow();
            if let Some(line) = request.strip_prefix("dispatch ") {
                self.log.borrow_mut().push(line.into());
                let quoted = line.split('"').nth(1);
                if let Some(n) = line.strip_prefix("o.workspaces.focus(") {
                    let n: i64 = n.trim_end_matches(')').parse().unwrap();
                    self.shows.borrow_mut()[self.on.get()] = self.on.get() as i64 * 10 + n;
                } else if line.starts_with("o.workspaces.move_to_monitor(") {
                    let to = NAMES.iter().position(|name| Some(*name) == quoted).unwrap();
                    let from = self.on.replace(to);
                    let mut shows = self.shows.borrow_mut();
                    shows[to] = shows[from] + if to == 1 { 10 } else { -10 };
                    shows[from] = from as i64 * 10 + 1;
                } else {
                    let to: i64 = quoted.unwrap().parse().unwrap();
                    self.on.set(usize::from(to > 10));
                    self.shows.borrow_mut()[usize::from(to > 10)] = to;
                }
                return Ok("ok".into());
            }
            let screen = |n: usize| {
                json!({ "id": n, "name": NAMES[n], "focused": n == self.on.get(), "activeWorkspace": { "id": shows[n] },
                    "width": 1920, "height": 1200, "scale": if n == 1 { self.scale.get() } else { 1.0 }, "transform": n, "refreshRate": 59.95, "x": self.at.borrow()[n][0], "y": self.at.borrow()[n][1] })
            };
            Ok(match request {
                "j/monitors" => json!([screen(0), screen(1)]).to_string(),
                _ => "[]".into(),
            })
        }

        fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let now = self.layout.borrow().clone();
            match (program, &args[..]) {
                ("systemctl", _) => return Ok(Output::default()),
                (LAYOUT | USUAL_LAYOUT, []) => return self.says(&now),
                (LIGHT, ["--monitor", "DP-2" | "eDP-1"]) => return self.says(&self.light.get().to_string()),
                _ => self.log.borrow_mut().push(format!("{program} {}", args.join(" "))),
            }
            match args[..] {
                [one, two] => {
                    for arg in [one, two] {
                        let (name, at) = arg.split_once('=').unwrap();
                        let (x, y) = at.split_once('x').unwrap();
                        self.at.borrow_mut()[NAMES.iter().position(|one| *one == name).unwrap()] = [x.parse().unwrap(), y.parse().unwrap()];
                    }
                }
                [] => {
                    let at = LAYOUTS.iter().position(|(name, _)| *name == now).unwrap();
                    *self.layout.borrow_mut() = LAYOUTS[(at + 1) % LAYOUTS.len()].0.into();
                }
                ["back"] => *self.layout.borrow_mut() = if now == "dwindle" { "floating" } else { "dwindle" }.into(),
                [_] if self.is_old => {
                    return Ok(Output::default());
                }
                [to] => *self.layout.borrow_mut() = to.into(),
                ["--monitor", _, level] if program == LIGHT => self.light.set(match level {
                    "+10%" => self.light.get() + 10,
                    "10%-" => self.light.get() - 10,
                    _ => level.trim_end_matches('%').parse().unwrap(),
                }),
                ["--monitor", _, scale] => self.scale.set(match scale {
                    "up" => 2.0,
                    "down" => 1.25,
                    _ => scale.parse().unwrap(),
                }),
                _ => panic!("{program} {args:?}"),
            }
            self.says("")
        }
    }

    fn paths() -> Paths {
        crate::system::fake::temp_paths()
    }

    fn planned(card: &str, with: &[&str], desk: &Desk) -> Planned {
        plan(&Deed::of(card, &words(with), None).unwrap(), desk, &paths()).unwrap()
    }

    fn already(card: &str, with: &[&str], desk: &Desk) -> String {
        planned(card, with, desk).already.unwrap_or_else(|| panic!("{card} would run"))
    }

    /// Plans and runs, as `apply` does, and gives the way back.
    fn apply(card: &str, with: &[&str], desk: &Desk) -> Back {
        let with = words(with);
        let deed = Deed::of(card, &with, None).unwrap();
        desk.log.borrow_mut().clear();
        assert_eq!(plan(&deed, desk, &paths()).unwrap().already, None, "{card}");
        assert!(desk.log.borrow().is_empty(), "a plan changes nothing");
        let way = way_back(&deed, desk, &paths()).unwrap();
        run(&deed, desk, &paths()).unwrap().back.unwrap_or(way)
    }

    fn undo(way: &Back, desk: &Desk) -> Result<(), String> {
        let way: Back = serde_json::from_str(&json!(way).to_string()).unwrap();
        let Back::Deed { what, was, .. } = way else { panic!("no way back") };
        assert!(knows(&what), "{what}");
        back(&what, None, &was, desk, &paths())
    }

    fn told(card: &str, with: &[&str], desk: &Desk) -> String {
        let (with, card) = (words(with), crate::cards::find(card).unwrap());
        tell(&Deed { card, with: &with, on: None }, desk, &paths()).unwrap().text
    }

    #[test]
    fn a_workspace_goes_to_a_screen_and_back() {
        for (card, with) in [("space.to_screen", vec![]), ("space.to_side", vec!["right"]), ("space.to_named", vec!["DP-2"])] {
            let desk = Desk::new();
            let way = apply(card, &with, &desk);
            assert_eq!((desk.on.get(), desk.shows.borrow()[1]), (1, 12), "{card}");
            undo(&way, &desk).unwrap();
            assert_eq!((desk.on.get(), desk.shows.borrow()[0]), (0, 2), "{card}");
        }
        let desk = Desk::new();
        assert_eq!(already("space.to_side", &["left"], &desk), "There is no screen on that side.");
        assert_eq!(already("space.to_side", &["top"], &desk), "There is no screen on that side.");
        assert_eq!(already("space.to_named", &["eDP-1"], &desk), "This workspace is on eDP-1 already.");
    }

    #[test]
    fn another_workspace_goes_and_the_one_before_is_back() {
        let desk = Desk::new();
        let way = apply("space.other_to_screen", &["3"], &desk);
        assert_eq!((desk.on.get(), desk.shows.borrow()[1]), (1, 13));
        undo(&way, &desk).unwrap();
        assert_eq!((desk.on.get(), desk.shows.borrow()[0]), (0, 2));
    }

    #[test]
    fn a_screen_goes_to_a_side_of_the_other_and_back() {
        // The second one is turned, so 1200 by 1920, and everything on it is 1.5 as big.
        for (card, with, apart) in [
            ("place.side", vec!["DP-2", "left"], [-800, 0]),
            ("place.side", vec!["DP-2", "top"], [0, -1280]),
            ("place.side", vec!["eDP-1", "top"], [0, 1200]),
            ("place.swap", vec![], [-800, 0]),
        ] {
            let desk = Desk::new();
            let way = apply(card, &with, &desk);
            let [one, two] = *desk.at.borrow();
            assert_eq!([two[0] - one[0], two[1] - one[1]], apart, "{card} {with:?}");
            undo(&way, &desk).unwrap();
            assert_eq!(*desk.at.borrow(), [[0, 0], [1920, 0]]);
        }
        assert_eq!(already("place.side", &["DP-2", "right"], &Desk::new()), "DP-2 is there already.");
    }

    #[test]
    fn a_layout_is_set_on_both_versions() {
        for is_old in [false, true] {
            let desk = Desk { is_old, ..Desk::new() };
            assert_eq!(already("layout.tile", &[], &desk), "The windows on this workspace are tiled already.");
            let way = apply("layout.float", &[], &desk);
            assert_eq!(*desk.layout.borrow(), "floating");
            undo(&way, &desk).unwrap();
            assert_eq!(*desk.layout.borrow(), "dwindle");
            assert!(told("layout.which", &[], &desk).contains("are tiled"));
        }
    }

    #[test]
    fn a_screen_with_a_name_gets_its_own_brightness() {
        let desk = Desk::new();
        let way = apply("bright.set", &["DP-2", "70"], &desk);
        assert_eq!(desk.light.get(), 70);
        undo(&way, &desk).unwrap();
        assert_eq!(desk.light.get(), 50);
        assert_eq!(already("bright.set", &["eDP-1", "50"], &desk), "eDP-1 is at 50% brightness already.");
        assert_eq!(told("screen.light", &["DP-2"], &desk), "DP-2 is at 50% brightness.");
        let with = words(&["DP-9"]);
        assert_eq!(plan(&Deed::of("bright.up", &with, None).unwrap(), &desk, &paths()).unwrap_err(), "DP-9 is not connected.");
    }

    #[test]
    fn a_screen_with_a_name_gets_its_own_scale() {
        let desk = Desk::new();
        let way = apply("scaled.set", &["DP-2", "1.25"], &desk);
        assert_eq!(desk.scale.get(), 1.25);
        undo(&way, &desk).unwrap();
        assert_eq!(desk.scale.get(), 1.5);
        assert_eq!(already("scaled.set", &["DP-2", "150%"], &desk), "DP-2 has that scale already.");
        assert_eq!(already("scaled.down", &["eDP-1"], &desk), "Everything on eDP-1 is as small as it gets already.");
    }

    #[test]
    fn a_journal_from_elsewhere_is_held_against_what_is_there() {
        let desk = Desk::new();
        for (what, was) in [
            (PLACE, json!({ "from": { "workspace": 2, "screen": "DP-9" }, "now": 12 })),
            (MODE, json!({ "layout": "back" })),
            (BRIGHT, json!({ "screen": "DP-2", "level": 300 })),
            (SIZE, json!({ "screen": "--help", "scale": 1.5 })),
            (SIZE, json!({ "screen": "DP-2", "scale": 9 })),
            (ORDER, json!([{ "screen": "DP-9", "at": [0, 0] }, { "screen": "DP-2", "at": [0, 0] }])),
        ] {
            assert!(back(what, None, &was, &desk, &paths()).is_err(), "{what} {was}");
        }
        assert!(desk.log.borrow().is_empty());
    }

    #[test]
    fn a_scale_is_read_in_every_way_people_write_it() {
        let read = |text: &str| match scale(&text.split(' ').collect::<Vec<_>>()) {
            Took::Yes(value) => value.id,
            Took::Says(_) => "says".into(),
            _ => "no".into(),
        };
        for (text, id) in [
            ("150%", "1.5"),
            ("1.5", "1.5"),
            ("1.5x", "1.5"),
            ("200 percent", "2"),
            ("double", "2"),
            ("125", "1.25"),
            ("1.33", "says"),
            ("big", "no"),
            ("900%", "says"),
        ] {
            assert_eq!(read(text), id, "{text}");
        }
    }

    #[test]
    fn questions_about_one_screen_name_it() {
        let desk = Desk::new();
        assert_eq!(told("screen.turned", &["DP-2"], &desk), "DP-2 is turned by 90 degrees, so the picture is in portrait.");
        assert_eq!(told("screen.picture", &["DP-2"], &desk), "DP-2 is 1920 by 1200 at 60 Hz.");
        assert_eq!(told("screen.scale", &["DP-2"], &desk), "DP-2 has the scale 1.5.");
        assert_eq!(told("screen.shows", &["eDP-1"], &desk), "eDP-1 shows workspace 2. It is empty.");
    }
}

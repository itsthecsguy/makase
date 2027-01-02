//! Windows that are tabs in one place. Hyprland calls that a group.
//!
//! Hyprland moves a window into a group by the side the group is on, and not by
//! its name. So each window here is moved toward the group from where it stands,
//! and the next one only after that one is in.

use super::*;

const NO_GROUP: &str = "This window is in no group. To make one, type: group the windows here";

/// True for a card that changes which windows are tabs.
pub fn changes(card: &str) -> bool {
    const CARDS: &[&str] = &[
        "window.tabs",
        "window.group_on",
        "window.group_flip",
        "window.ungroup",
        "window.join",
        "window.join_side",
        "window.leave_group",
    ];
    CARDS.contains(&card)
}

/// How the windows were. What a change does not touch is empty.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Before {
    /// The window that became a group for it.
    made: Option<WindowId>,
    /// The ones that were moved in.
    joined: Vec<WindowId>,
    /// Where each of them was, with its size.
    places: Vec<(WindowId, [i64; 2], [i64; 2])>,
    /// The tabs of a group that lost one or all, from left to right.
    tabs: Vec<WindowId>,
}

/// What a card does to this window.
enum Plan {
    /// Nothing, and this says why.
    Stay(String),
    Make,
    Break,
    Leave,
    /// Moves the windows to the first one. That is made a group if it is none.
    Join(Box<Window>, Vec<Window>),
}

fn plan_of(deed: &Deed, window: &Window, sys: &dyn System) -> Result<Plan, String> {
    let stay = |why: &str| Ok(Plan::Stay(why.into()));
    let is_in = !window.group.is_empty();
    if window.full > 0 {
        return stay("This window is full screen. Leave that first, and then it can be a tab.");
    }
    match deed.card.id {
        "window.group_flip" => return Ok(if is_in { Plan::Break } else { Plan::Make }),
        "window.group_on" if is_in => return stay("This window is a group already. A window that opens beside it becomes a tab."),
        "window.group_on" => return Ok(Plan::Make),
        "window.ungroup" | "window.leave_group" if !is_in => return stay("This window is in no group."),
        "window.ungroup" => return Ok(Plan::Break),
        "window.leave_group" if window.group.len() == 1 => return Ok(Plan::Break),
        "window.leave_group" => return Ok(Plan::Leave),
        _ => {}
    }
    if window.floating {
        return stay("This window floats. Only tiled windows can become tabs of each other.");
    }
    let others: Vec<Window> = beside(window, sys)?.into_iter().filter(|other| !window.group.contains(&other.id.address)).collect();
    let groups: Vec<&Window> = others.iter().filter(|other| !other.group.is_empty()).collect();
    if deed.card.id == "window.tabs" {
        if others.is_empty() {
            return stay(match window.group.len() {
                0 | 1 => "This is the only tiled window here. To let new windows join it as tabs, type: start a window group",
                _ => "The windows here are tabs already.",
            });
        }
        // The group that is there takes the others in.
        let (to, from): (&Window, Vec<Window>) = match groups[..] {
            [] => (window, others),
            [group] if !is_in => {
                let rest = others.iter().filter(|other| other.id != group.id).cloned();
                (group, rest.chain([window.clone()]).collect())
            }
            _ => return stay("There is more than one group here. Makase cannot make one of them."),
        };
        return Ok(Plan::Join(Box::new(to.clone()), from));
    }
    if window.group.len() > 1 {
        return stay("This window is in a group already.");
    }
    let to = match deed.card.id {
        "window.join_side" => {
            let side = last(deed);
            let (axis, is_after) = (usize::from(["top", "bottom"].contains(&side)), ["right", "bottom"].contains(&side));
            let near = others.iter().filter_map(|other| Some((gap(window, other, axis, is_after)?, other)));
            let name = if axis == 0 {
                format!("on the {side}")
            } else {
                if is_after { "below" } else { "above" }.to_string()
            };
            match near.min_by_key(|(gap, other)| (*gap, other.group.is_empty())) {
                Some((_, other)) => other.clone(),
                None => return Ok(Plan::Stay(format!("There is no window {name}."))),
            }
        }
        _ => match (&groups[..], &others[..]) {
            ([group], _) => (*group).clone(),
            // "Put this in a group with the other one".
            ([], [other]) => other.clone(),
            ([], []) => return stay("This is the only tiled window here."),
            ([], _) => return stay("There is no group here. To make one, type: group the windows here"),
            _ => return stay("There is more than one group here. Say on which side it is."),
        },
    };
    Ok(Plan::Join(Box::new(to), vec![window.clone()]))
}

/// How far another tile is off to this side, or `None` if it is not there.
fn gap(from: &Window, other: &Window, axis: usize, is_after: bool) -> Option<(i64, i64)> {
    let gap = match is_after {
        true => other.at[axis] - (from.at[axis] + from.size[axis]),
        false => from.at[axis] - (other.at[axis] + other.size[axis]),
    };
    (gap >= 0).then(|| (gap, (other.at[1 - axis] - from.at[1 - axis]).abs()))
}

/// The side of `window` the group is on, as Hyprland names it. One that is right
/// beside it comes before one that is only farther up or down.
fn toward(window: &Window, group: &Window) -> Option<&'static str> {
    let faces = |axis: usize| !is_apart(window, group, 1 - axis);
    let sides = [(0, false, "l"), (0, true, "r"), (1, false, "u"), (1, true, "d")];
    let there = sides.into_iter().filter(|(axis, is_after, _)| gap(window, group, *axis, *is_after).is_some());
    there.max_by_key(|(axis, ..)| faces(*axis)).map(|(.., side)| side)
}

fn toggle(id: &WindowId) -> Result<String, String> {
    Ok(format!("hl.dsp.group.toggle({{window=\"{}\"}})", hypr::at(id)?))
}

fn into(side: &str, id: &WindowId) -> Result<String, String> {
    lua("move", &format!("into_group=\"{side}\","), id)
}

fn out(id: &WindowId) -> Result<String, String> {
    lua("move", "out_of_group=true,", id)
}

pub fn nothing_to_do(deed: &Deed, window: &Window, sys: &dyn System) -> Result<Option<String>, String> {
    Ok(match plan_of(deed, window, sys)? {
        Plan::Stay(why) => Some(why),
        _ => None,
    })
}

/// The lines as the user may read them. The side of a later window is another
/// one by the time it is its turn.
pub fn detail(deed: &Deed, window: &Window, sys: &dyn System) -> Result<String, String> {
    let id = &window.id;
    let lines = match plan_of(deed, window, sys)? {
        Plan::Stay(why) => return Err(why),
        Plan::Make | Plan::Break => vec![toggle(id)?],
        Plan::Leave => vec![out(id)?],
        Plan::Join(to, from) => {
            let mut lines = if to.group.is_empty() { vec![toggle(&to.id)?] } else { Vec::new() };
            for one in &from {
                lines.push(into(toward(one, &to).unwrap_or("l"), &one.id)?);
            }
            lines
        }
    };
    Ok(lines.join("\n"))
}

/// What the plan and what came of it are called, for the card that goes either way.
pub fn named(deed: &Deed, window: &Window) -> Option<(String, String)> {
    let (title, done) = match deed.card.id {
        "window.group_flip" if window.group.is_empty() => ("Make this window a group", "The window is a group. A window that opens beside it becomes a tab."),
        "window.group_flip" => ("Break up this group of windows", "The windows are out of the group."),
        _ => return None,
    };
    Some((title.into(), done.into()))
}

pub fn way_back(deed: &Deed, window: &Window, sys: &dyn System) -> Result<Back, String> {
    let id = &window.id;
    let place = |window: &Window| (window.id.clone(), window.at, window.size);
    let (what, before) = match plan_of(deed, window, sys)? {
        Plan::Stay(why) => return Err(why),
        Plan::Make => {
            let made = Some(id.clone());
            ("tabs_out", Before { made, ..Before::default() })
        }
        Plan::Break | Plan::Leave => {
            let tabs = tabs_of(window, sys)?.into_iter().map(|tab| tab.id).collect();
            ("tabs_in", Before { tabs, ..Before::default() })
        }
        Plan::Join(to, from) => {
            let before = Before {
                made: to.group.is_empty().then(|| to.id.clone()),
                joined: from.iter().map(|one| one.id.clone()).collect(),
                places: [&*to].into_iter().chain(&from).map(place).collect(),
                tabs: Vec::new(),
            };
            ("tabs_out", before)
        }
    };
    Ok(back_as(what, Some(id.clone()), json!(before)))
}

pub fn run(deed: &Deed, window: &Window, sys: &dyn System) -> Result<(), String> {
    let id = &window.id;
    match plan_of(deed, window, sys)? {
        Plan::Stay(why) => Err(why),
        Plan::Make => set(id, true, sys),
        Plan::Break => set(id, false, sys),
        Plan::Leave => leave(id, sys),
        Plan::Join(to, from) => {
            let was = way_back(deed, window, sys)?;
            let from: Vec<WindowId> = from.into_iter().map(|one| one.id).collect();
            let joined = gather(&to.id, &from, sys);
            if let (Err(_), Back::Deed { was, .. }) = (&joined, &was) {
                let _ = back("tabs_out", id, was, sys);
            }
            joined?;
            show(id, sys)
        }
    }
}

/// Every window of the group, from left to right.
fn tabs_of(window: &Window, sys: &dyn System) -> Result<Vec<Window>, String> {
    let all = hypr::windows(sys)?;
    let named = |address: &String| all.iter().find(|one| one.id.address == *address).cloned();
    Ok(window.group.iter().filter_map(named).collect())
}

/// Makes a window a group, or breaks up the one it is in.
fn set(id: &WindowId, on: bool, sys: &dyn System) -> Result<(), String> {
    if again(id, sys)?.group.is_empty() != on {
        return Ok(());
    }
    hypr::tell(&toggle(id)?, sys)?;
    let changed = hypr::wait(|| again(id, sys), |now| now.group.is_empty() != on)?;
    changed.then_some(()).ok_or(UNCHANGED.into())
}

fn leave(id: &WindowId, sys: &dyn System) -> Result<(), String> {
    hypr::tell(&out(id)?, sys)?;
    let changed = hypr::wait(|| again(id, sys), |now| now.group.len() < 2)?;
    changed.then_some(()).ok_or(UNCHANGED.into())
}

/// Moves windows into the group of `to`. One that does not touch it yet may do so
/// once another one is out of the way.
fn gather(to: &WindowId, from: &[WindowId], sys: &dyn System) -> Result<(), String> {
    set(to, true, sys)?;
    let mut left: Vec<&WindowId> = from.iter().collect();
    while !left.is_empty() {
        let before = left.len();
        let mut apart = Vec::new();
        for id in left {
            let (window, group) = (again(id, sys)?, again(to, sys)?);
            if window.group.contains(&to.address) {
                continue;
            }
            let Some(side) = toward(&window, &group) else {
                apart.push(id);
                continue;
            };
            hypr::tell(&into(side, id)?, sys)?;
            if !hypr::wait(|| again(id, sys), |now| now.group.contains(&to.address))? {
                apart.push(id);
            }
        }
        if apart.len() == before {
            return Err("Hyprland did not put the windows into one group.".into());
        }
        left = apart;
    }
    Ok(())
}

/// Puts the tabs back in the order they had. One that comes in goes behind the tab
/// that is shown, so each goes out and in again behind the one before it.
fn in_order(tabs: &[WindowId], sys: &dyn System) -> Result<(), String> {
    for two in tabs.windows(2) {
        let group = again(&two[0], sys)?.group;
        let place = |id: &WindowId| group.iter().position(|one| *one == id.address);
        if place(&two[1]) == place(&two[0]).map(|at| at + 1) {
            continue;
        }
        leave(&two[1], sys)?;
        front(&again(&two[0], sys)?, sys)?;
        gather(&two[0], std::slice::from_ref(&two[1]), sys)?;
    }
    Ok(())
}

/// Shows this tab of its group.
fn front(window: &Window, sys: &dyn System) -> Result<(), String> {
    let id = &window.id;
    if let Some(at) = window.group.iter().position(|one| *one == id.address).filter(|_| window.group.len() > 1) {
        hypr::tell(&format!("hl.dsp.group.active({{index={},window=\"{}\"}})", at + 1, hypr::at(id)?), sys)?;
    }
    Ok(())
}

/// Puts a tab in front and gives it the keyboard.
fn show(id: &WindowId, sys: &dyn System) -> Result<(), String> {
    front(&again(id, sys)?, sys)?;
    bring_to_front(id, sys)
}

/// Gives windows that were tabs the places they had. Hyprland puts them where the
/// layout would put new ones, so they change with each other, or go over to the
/// side where they were.
fn settle(places: &[(WindowId, [i64; 2], [i64; 2])], sys: &dyn System) -> Result<(), String> {
    /// The tabs of a group have a bar above them.
    const BAR: i64 = 32;
    let is_at = |window: &Window, at: [i64; 2]| (window.at[0] - at[0]).abs() <= CLOSE_BY && (window.at[1] - at[1]).abs() <= BAR;
    for _ in 0..places.len() {
        for (id, at, size) in places {
            let Some(window) = hypr::again(id, sys)?.filter(|window| !window.floating && !is_at(window, *at)) else {
                continue;
            };
            let others = beside(&window, sys)?;
            if let Some(other) = others.iter().find(|other| is_at(other, *at)) {
                swap_with(&other.id, id, sys)?;
                continue;
            }
            let middle = [0, 1].map(|axis| at[axis] + size[axis] / 2);
            let is_over = |other: &&Window| (0..2).all(|axis| (other.at[axis]..other.at[axis] + other.size[axis]).contains(&middle[axis]));
            if let Some(side) = others.iter().find(is_over).and_then(|other| toward(&window, other)) {
                // No place that is quite the old one is no reason to stop.
                let _ = hypr::tell(&lua("move", &format!("direction=\"{side}\","), id)?, sys);
            }
        }
    }
    for (id, _, size) in places {
        if hypr::again(id, sys)?.is_some() {
            let was = Was {
                size: Some(*size),
                ..Was::default()
            };
            tile_back(id, &was, sys)?;
        }
    }
    Ok(())
}

pub fn back(what: &str, id: &WindowId, was: &Value, sys: &dyn System) -> Result<(), String> {
    const UNREADABLE: &str = "the journal does not say how it was";
    let before: Before = serde_json::from_value(was.clone()).map_err(|_| UNREADABLE)?;
    if before == Before::default() {
        return Err(UNREADABLE.into());
    }
    again(id, sys)?;
    // One that closed since is no reason to leave the others as they are.
    let is_there = |one: &WindowId| Ok::<_, String>(hypr::again(one, sys)?.is_some());
    if what == "tabs_in" {
        let mut tabs = Vec::new();
        for tab in &before.tabs {
            if is_there(tab)? {
                tabs.push(tab.clone());
            }
        }
        let has_group = |one: &&WindowId| again(one, sys).is_ok_and(|window| !window.group.is_empty());
        let to = tabs.iter().find(has_group).or(tabs.first()).ok_or(GONE)?.clone();
        let order = tabs.clone();
        tabs.retain(|tab| *tab != to);
        gather(&to, &tabs, sys)?;
        in_order(&order, sys)?;
        return show(id, sys);
    }
    for one in before.joined.iter().rev() {
        if is_there(one)? && again(one, sys)?.group.len() > 1 {
            leave(one, sys)?;
        }
    }
    if let Some(made) = &before.made {
        if is_there(made)? {
            set(made, false, sys)?;
        }
    }
    settle(&before.places, sys)?;
    bring_to_front(id, sys)
}

/// True for a card that goes to another tab.
pub fn leads_to_a_tab(card: &str) -> bool {
    ["window.tab_next", "window.tab_prev", "window.tab_go"].contains(&card)
}

/// The tab such a card means, or why there is none.
pub fn tab(deed: &Deed, here: &Window, sys: &dyn System) -> Result<Result<Window, String>, String> {
    let count = here.group.len();
    let Some(at) = here.group.iter().position(|one| *one == here.id.address) else {
        return Ok(Err(NO_GROUP.into()));
    };
    if count == 1 {
        return Ok(Err("This window is the only tab of its group.".into()));
    }
    let to = match deed.card.id {
        "window.tab_next" => (at + 1) % count,
        "window.tab_prev" => (at + count - 1) % count,
        _ => match last(deed).parse::<usize>() {
            Ok(n) if n == at + 1 => return Ok(Err(format!("This is tab {n} already."))),
            Ok(n) if (1..=count).contains(&n) => n - 1,
            _ => return Ok(Err(format!("This group has {count} tabs."))),
        },
    };
    let found = hypr::windows(sys)?.into_iter().find(|window| window.id.address == here.group[to]);
    Ok(found.ok_or(GONE.into()))
}

/// The answer to "is this window in a group".
pub fn told(here: &Window, sys: &dyn System) -> Result<String, String> {
    let Some(at) = here.group.iter().position(|one| *one == here.id.address) else {
        return Ok("No, this window is in no group.".into());
    };
    let names: Vec<String> = tabs_of(here, sys)?.iter().map(Window::shown).collect();
    Ok(match names.len() {
        0 | 1 => "This window is a group with one tab. A window that opens beside it becomes the next one.".into(),
        count => format!("Yes. This is tab {} of {count} in its group:\n{}", at + 1, names.join("\n")),
    })
}

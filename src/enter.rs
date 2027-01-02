//! Which Enter a plan takes, and what the box does around it.

use crate::action::Action;
use crate::cards::{self, Card, Effect, Enter, Evidence, Leaves};
use crate::plan::{Plan, Step};
use crate::policy::{self, Tier};
use crate::settings;
use crate::switch;

/// What an action costs when it was not meant.
pub fn effect(action: &Action) -> Effect {
    match action {
        Action::Do { card, .. } => cards::find(card).map_or(Effect::Loses, |card| card.effect),
        Action::Cmd { argv } => command(argv).map_or(Effect::Loses, |(effect, _)| effect),
        Action::Set { key, .. } => settings::find(key).map_or(Effect::Loses, |_| Effect::Back),
        // Undo takes the line out again. Their tier asks for two presses.
        Action::Bind { .. } | Action::Unbind { .. } | Action::Start { .. } => Effect::Back,
        // Only the desktop says what one costs, and that is in the tier of its step.
        Action::Own { .. } => Effect::Free,
        Action::Ask { .. } | Action::Handoff { .. } => Effect::Loses,
    }
}

/// What a command costs, and the Enter it gets at best. The cards say the same of
/// the commands they run. `None` for one that is not in here, and that is taken
/// for the worst.
fn command(argv: &[String]) -> Option<(Effect, Enter)> {
    use Effect::{Asks, Back, Cuts, Free, Loses};
    use Enter::{Now, Read};
    if switch::of(argv).is_some() {
        return Some((Back, Now));
    }
    let rule = policy::find(argv)?;
    let value = argv.get(rule.prefix.len()).map_or("", String::as_str);
    Some(match (rule.prefix, value) {
        (["theme", "set"] | ["theme", "bg", "set" | "intro"] | ["font", ..] | ["display", "text", "size"], _) => (Back, Now),
        (["bar", "position" | "background"] | ["dock", ..], _) => (Back, Now),
        (["hyprland", "corners"] | ["hyprland", "window", "transparency" | "gaps" | "single", ..] | ["hyprland", "workspace", ..], _) => (Back, Now),
        (["toggle", "bar" | "animations" | "fullscreen" | "nightlight" | "idle" | "notification" | "screensaver" | "suspend", ..], _) => (Back, Now),
        (["audio", "output", "volume"] | ["audio", "input", "mute"], _) => (Back, Now),
        (["hyprland", "monitor", "scaling"], _) => (Back, Now),
        // Not every screen says how bright it is.
        (["brightness", "display"], _) => (Back, Read),
        // Nothing is lost, and undo has no way back from these.
        (["theme", "bg", "next"] | ["audio", "output", "switch"] | ["brightness", "keyboard"] | ["powerprofiles", "set"], _) => (Free, Read),
        (["reminder"] | ["restart", "shell"] | ["shell", "notifications", "dismissAll" | "dismissOne"], _) => (Free, Read),
        (["reminder", "show"] | ["shell", "notifications", "showHistory"] | ["shell", "shell", "toggle"], _) => (Free, Now),
        (["capture", "screenshot"] | ["launch", "about" | "screensaver"] | ["system", "lock"], _) => (Free, Now),
        (["menu", "summon"], entry) => (menu_entry(entry, policy::tier(rule, argv)), Now),
        // On again is no harm. Without a word it may go either way.
        (["bluetooth", "power"] | ["hyprland", "monitor", "internal"] | ["hyprland", "monitor", "internal", "mirror"], "on") => (Back, Now),
        (["bluetooth", "power"] | ["hyprland", "monitor", "internal", ..] | ["toggle", "touchpad" | "touchscreen"], _) => (Cuts, Now),
        (["network", "band"] | ["dns"] | ["restart", "wifi" | "bluetooth" | "audio"], _) => (Cuts, Now),
        (["theme", "remove"] | ["bar", "reset"] | ["hyprland", "window", "close", "all"] | ["reminder", "clear"] | ["system"], _) => (Loses, Now),
        (["theme", "install"] | ["default", ..], _) => (Asks, Now),
        _ => return None,
    })
}

/// Opening a menu costs nothing. Some entries go further than that.
fn menu_entry(entry: &str, tier: Tier) -> Effect {
    match entry {
        "system.suspend" | "system.hibernate" => Effect::Free,
        _ if tier == Tier::Apply => Effect::Free,
        "setup.plugin.remove" => Effect::Loses,
        _ if entry.starts_with("remove.") || entry.starts_with("update.config.") => Effect::Loses,
        _ => Effect::Asks,
    }
}

pub fn leaves(action: &Action) -> Leaves {
    match action {
        Action::Do { card, .. } => cards::find(card).map_or(Leaves::Stays, |card| card.leaves),
        Action::Cmd { argv } if policy::needs_the_screen(argv) => Leaves::First,
        // A key or a menu entry may be for the window behind the box.
        Action::Own { .. } => Leaves::First,
        _ => Leaves::Stays,
    }
}

/// The Enter an action gets at best, by its card or by the table above.
fn at_most(action: &Action) -> Enter {
    match action {
        Action::Do { card, .. } => cards::find(card).map_or(Enter::Twice, |card| card.at_most),
        Action::Cmd { argv } => command(argv).map_or(Enter::Twice, |(_, best)| best),
        _ => Enter::Now,
    }
}

/// `changed` is true for a plan that takes the place of one the user has read.
pub fn of(plan: &Plan, evidence: Evidence, card: Option<&Card>, changed: bool) -> Enter {
    let sure = match evidence {
        Evidence::Whole => Enter::Now,
        Evidence::Likely => Enter::Read,
        Evidence::Guess => Enter::Twice,
    };
    let all = || plan.steps.iter().map(|step| &step.action);
    // The box is gone once it ran, so this is the last look at it.
    let goes_first = all().map(leaves).chain(card.map(|card| card.leaves)).any(|leaves| leaves == Leaves::First);
    let has_to_be_read = plan.steps.len() != 1 || changed || plan.replaces.is_some() || goes_first;
    let best = if has_to_be_read { Enter::Read } else { Enter::Now };
    let most = all().map(at_most).chain(card.map(|card| card.at_most));
    most.fold(allowed(plan, card).min(sure).min(best), Enter::min)
}

/// For a row the user picked. That says what was meant, so only what it costs and
/// what the desktop says of it hold it back.
pub fn picked(plan: &Plan, card: Option<&Card>) -> Enter {
    match plan.steps.len() {
        1 => allowed(plan, card),
        _ => Enter::Twice,
    }
}

/// The Enter a plan gets at best by what it costs, however sure the request is.
fn allowed(plan: &Plan, card: Option<&Card>) -> Enter {
    let step = |step: &Step| match (&step.action, step.tier) {
        (_, Tier::Confirm) => Enter::Twice,
        (action, _) if effect(action).is_risky() => Enter::Twice,
        (Action::Own { .. }, _) => Enter::Read,
        _ => Enter::Now,
    };
    let risky = plan.tier == Tier::Confirm || card.is_some_and(|card| card.effect.is_risky());
    let start = if risky { Enter::Twice } else { Enter::Now };
    plan.steps.iter().flat_map(|one| [Some(step(one)), one.at_most]).flatten().fold(start, Enter::min)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{How, Slot};
    use crate::policy::{Arg, Revert, Rule};
    use crate::routes::ROUTES;
    use crate::switch::Switch;
    use crate::system::words;
    use serde_json::{json, Value};

    fn cmd(line: &str) -> Action {
        Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        }
    }

    fn do_(card: &str) -> Action {
        Action::Do {
            card: card.into(),
            with: Vec::new(),
            on: None,
        }
    }

    fn own() -> Action {
        serde_json::from_value(json!({ "type": "own", "place": "key", "id": "SUPER + K", "hash": "00" })).unwrap()
    }

    fn step(action: &Action, tier: &str) -> Value {
        json!({ "action": action, "tier": tier, "summary": "", "detail": "" })
    }

    fn plan_of(steps: &[Value]) -> Plan {
        let tier = if steps.iter().any(|step| step["tier"] == "confirm") { "confirm" } else { "apply" };
        serde_json::from_value(json!({ "id": "ab", "steps": steps, "tier": tier, "summary": "", "detail": "", "replaces": null })).unwrap()
    }

    /// The plan for one action, with the tier `plan::build` gives it.
    fn plan(action: &Action) -> Plan {
        let tier = match action {
            Action::Cmd { argv } if switch::of(argv).is_none() => policy::tier(policy::find(argv).unwrap(), argv),
            Action::Set { key, .. } => settings::find(key).unwrap().tier,
            _ if effect(action).is_risky() => Tier::Confirm,
            _ => Tier::Apply,
        };
        plan_of(&[step(action, if tier == Tier::Confirm { "confirm" } else { "apply" })])
    }

    fn with(effect: Effect, at_most: Enter, leaves: Leaves) -> Card {
        Card {
            effect,
            at_most,
            leaves,
            ..*cards::find("test.flip").unwrap()
        }
    }

    /// A rule with each of the words it takes, or with none.
    fn lines_of(rule: &Rule) -> Vec<Vec<String>> {
        let with = |value: &str| [words(rule.prefix), words(&[value])].concat();
        match rule.args.first() {
            None => vec![words(rule.prefix)],
            Some(Arg::OneOf(values)) => values.iter().map(|value| with(value)).collect(),
            Some(Arg::Route) => ROUTES.iter().map(|(route, _, _)| with(route)).collect(),
            Some(_) => vec![with("30%")],
        }
    }

    #[test]
    fn every_cell_of_the_table() {
        use Effect::*;
        use Enter::*;
        use Evidence::*;
        let flip = plan(&do_("test.flip"));
        for (effect, enters) in [
            (Back, [Now, Read, Twice]),
            (Free, [Now, Read, Twice]),
            (Cuts, [Twice; 3]),
            (Loses, [Twice; 3]),
            (Asks, [Twice; 3]),
        ] {
            let card = with(effect, Now, Leaves::Stays);
            assert_eq!([Whole, Likely, Guess].map(|sure| of(&flip, sure, Some(&card), false)), enters, "{effect:?}");
            assert_eq!(picked(&flip, Some(&card)), enters[0], "{effect:?}");
        }
        // A key or menu entry. What nobody knows comes with tier `confirm`.
        let (known, unknown) = (plan(&own()), plan_of(&[step(&own(), "confirm")]));
        assert_eq!([Whole, Likely, Guess].map(|sure| of(&known, sure, None, false)), [Read, Read, Twice]);
        assert_eq!([Whole, Likely, Guess].map(|sure| of(&unknown, sure, None, false)), [Twice; 3]);
        assert_eq!((picked(&known, None), picked(&unknown, None)), (Read, Twice));
    }

    #[test]
    fn what_makes_a_plan_one_to_read() {
        use Enter::*;
        let whole = |plan: &Plan, card: Option<&Card>, changed| of(plan, Evidence::Whole, card, changed);
        let bar = plan(&cmd("bar position top"));
        assert_eq!(whole(&bar, None, false), Now);
        assert_eq!(whole(&bar, None, true), Read);
        let two = plan_of(&[step(&cmd("bar position top"), "apply"), step(&cmd("theme set nord"), "apply")]);
        assert_eq!((whole(&two, None, false), picked(&two, None)), (Read, Twice));
        let replaces = Plan {
            replaces: Some("Files".into()),
            ..bar.clone()
        };
        assert_eq!(whole(&replaces, None, false), Read);
        // The card says so. A row that was picked passes over that.
        for (at_most, leaves, enter) in [
            (Now, Leaves::Stays, Now),
            (Now, Leaves::Goes, Now),
            (Now, Leaves::First, Read),
            (Read, Leaves::Stays, Read),
            (Twice, Leaves::Stays, Twice),
        ] {
            let card = with(Effect::Free, at_most, leaves);
            assert_eq!(whole(&bar, Some(&card), false), enter, "{at_most:?} {leaves:?}");
            assert_eq!(picked(&bar, Some(&card)), Now, "{at_most:?} {leaves:?}");
        }
        // And a command without a card.
        for (line, enter, row) in [
            ("system lock", Read, Now),
            ("brightness display 30%", Read, Now),
            ("theme bg next", Read, Now),
            ("toggle nightlight on", Now, Now),
            ("menu summon system.suspend", Twice, Twice),
            ("bluetooth power on", Twice, Twice),
            ("restart wifi", Twice, Twice),
        ] {
            let plan = plan(&cmd(line));
            assert_eq!((whole(&plan, None, false), picked(&plan, None)), (enter, row), "{line}");
        }
    }

    #[test]
    fn a_step_can_ask_for_more_than_its_tier() {
        let action = cmd("bar position top");
        let held = |at_most: &[Option<Enter>]| {
            let steps = at_most.iter().map(|at_most| {
                let mut step = step(&action, "apply");
                step["at_most"] = json!(at_most);
                step
            });
            plan_of(&steps.collect::<Vec<_>>())
        };
        let enter = |at_most: &[Option<Enter>]| of(&held(at_most), Evidence::Whole, None, false);
        assert_eq!(enter(&[None, Some(Enter::Now)]), Enter::Read);
        assert_eq!(enter(&[None, Some(Enter::Twice)]), Enter::Twice);
        for most in [Enter::Now, Enter::Read, Enter::Twice] {
            assert_eq!((enter(&[Some(most)]), picked(&held(&[Some(most)]), None)), (most, most));
        }
    }

    #[test]
    fn every_command_has_an_effect() {
        for rule in policy::RULES.iter().chain(policy::LATER) {
            for argv in lines_of(rule) {
                let line = argv.join(" ");
                let (effect, _) = command(&argv).unwrap_or_else(|| panic!("`{line}` needs a place in `enter::command`"));
                // What counts as reversed has to have a way back.
                assert!(effect != Effect::Back || !matches!(rule.revert, Revert::None), "{line}");
            }
            // Without its word it goes either way, so it is no milder than with one.
            if rule.min_args == 0 {
                let bare = words(rule.prefix);
                assert!(command(&bare).is_some(), "{}", bare.join(" "));
            }
        }
        for switch in Switch::ALL {
            for on in [true, false] {
                assert_eq!(effect(&Action::Cmd { argv: switch.spelled(on) }), Effect::Back);
            }
        }
        assert_eq!(effect(&cmd("rm -rf")), Effect::Loses);
    }

    #[test]
    fn every_setting_has_an_effect() {
        for setting in settings::SETTINGS.iter().chain(settings::THEME_COLORS) {
            let set = Action::Set {
                key: setting.key.into(),
                to: "1".into(),
            };
            assert_eq!(effect(&set), Effect::Back, "{}", setting.key);
            let enter = if setting.tier == Tier::Confirm { Enter::Twice } else { Enter::Now };
            assert_eq!(of(&plan(&set), Evidence::Whole, None, false), enter, "{}", setting.key);
        }
        let unknown = Action::Set {
            key: "general.nothing".into(),
            to: "1".into(),
        };
        assert_eq!(effect(&unknown), Effect::Loses);
    }

    /// The effects the cards of these commands have.
    #[test]
    fn a_command_costs_what_its_card_says() {
        use Effect::*;
        for (effects, lines) in [
            (
                Back,
                "audio output muted on; audio output volume raise; audio input muted off; theme set nord; font set Hack",
            ),
            (Back, "toggle bar hidden; bar position left; dock position left; dock autohide on; hyprland window gaps off"),
            (
                Back,
                "hyprland corners sharp; toggle animations off; hyprland window transparency opaque; toggle nightlight on",
            ),
            (Back, "brightness display +10%; brightness display 40%; toggle idle stay-awake; display text size 14"),
            (Back, "bluetooth power on; hyprland workspace layout toggle; theme bg set a.png; dock pin firefox"),
            (Free, "audio output switch; theme bg next; brightness keyboard off; launch screensaver; system lock"),
            (Free, "menu summon system.suspend; powerprofiles set autodetect balanced; capture screenshot region"),
            (
                Free,
                "menu summon trigger.capture.screenrecord; menu summon learn.keybindings; shell shell toggle omarchy.audio",
            ),
            (Free, "reminder show; reminder 5"),
            (
                Cuts,
                "bluetooth power off; toggle touchpad on; toggle touchpad off; toggle touchpad; restart wifi; restart audio",
            ),
            (Cuts, "restart bluetooth; dns Google; network band 5; hyprland monitor internal off"),
            (
                Loses,
                "system reboot; system shutdown; system logout; reminder clear; hyprland window close all; theme remove nord",
            ),
            (Loses, "menu summon remove.package; menu summon update.config.hyprland; bar reset"),
            (Asks, "menu summon install.editor.zed; menu summon update.omarchy; default browser firefox"),
        ] {
            for line in lines.split("; ") {
                assert_eq!(effect(&cmd(line)), effects, "{line}");
            }
        }
    }

    #[test]
    fn a_card_and_what_it_does_say_the_same() {
        for card in cards::all() {
            let sample = match card.slots.first().map(|(_, slot)| slot) {
                Some(Slot::Side) => "left",
                Some(Slot::Pixels { .. }) => "300",
                Some(Slot::Number { min, .. } | Slot::Percent { min, .. }) => &min.to_string(),
                _ => "nord",
            };
            let action = match card.how {
                How::Do(_) => do_(card.id),
                How::Cmd(line) => cmd(&line.replace("{}", sample)),
                How::Switch(switch, on) => Action::Cmd { argv: switch.spelled(on) },
                How::Set(keys, to) => Action::Set {
                    key: keys.split(' ').next().unwrap_or(keys).into(),
                    to: to.replace("{}", sample),
                },
                // A question runs nothing, and a look is a theme or a size of text.
                How::Tell(_) | How::Look(_) => continue,
            };
            assert_eq!((effect(&action), leaves(&action)), (card.effect, card.leaves), "{}", card.id);
        }
    }
}

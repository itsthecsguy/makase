//! Cards with commands Makase has. Their phrases are in `src/data/phrases/today.tsv`.

use super::*;
use look::Pick;

/// A card as most of them are: undo reverses it, the first Enter is enough and
/// the box stays.
pub(super) const fn card(id: &'static str, title: &'static str, done: &'static str, how: How, way: Way, things: Things) -> Card {
    Card {
        id,
        title,
        done,
        how,
        effect: Effect::Back,
        at_most: Enter::Now,
        leaves: Leaves::Stays,
        way,
        things,
        slots: &[],
    }
}

type Things = &'static [&'static str];
type Slots = &'static [(&'static str, Slot)];

/// The plan stands for a moment before Enter counts.
pub(super) const fn reads(id: &'static str, title: &'static str, done: &'static str, how: How, way: Way, things: Things) -> Card {
    Card {
        at_most: Enter::Read,
        ..card(id, title, done, how, way, things)
    }
}

/// Undo has nothing to go by, and nothing is lost.
pub(super) const fn free(id: &'static str, title: &'static str, done: &'static str, how: How, way: Way, things: Things) -> Card {
    Card {
        effect: Effect::Free,
        ..reads(id, title, done, how, way, things)
    }
}

/// The box closes first, because it would be in the way or in the picture.
pub(super) const fn opens(id: &'static str, title: &'static str, done: &'static str, how: How, way: Way, things: Things) -> Card {
    Card {
        effect: Effect::Free,
        leaves: Leaves::First,
        ..card(id, title, done, how, way, things)
    }
}

pub(super) const fn cuts(id: &'static str, title: &'static str, done: &'static str, how: How, way: Way, things: Things) -> Card {
    Card {
        effect: Effect::Cuts,
        ..card(id, title, done, how, way, things)
    }
}

const fn loses(id: &'static str, title: &'static str, done: &'static str, how: How, way: Way, things: Things) -> Card {
    Card {
        effect: Effect::Loses,
        ..card(id, title, done, how, way, things)
    }
}

pub(super) const fn with(slots: Slots, card: Card) -> Card {
    Card { slots, ..card }
}

const SIDE: Slots = &[("side", Slot::Side)];

/// One line for each card, to read it as the table it is.
#[rustfmt::skip]
pub const CARDS: &[Card] = &[
    // On means muted for these two.
    card("sound.mute", "Mute the sound", "Muted the sound.", How::Switch(Switch::Speakers, true), Way::Off, &["sound"]),
    card("sound.unmute", "Unmute the sound", "The sound is on.", How::Switch(Switch::Speakers, false), Way::On, &["sound"]),
    card("sound.up", "Turn the volume up", "Turned the volume up.", How::Cmd("audio output volume raise"), Way::Up, &["sound"]),
    card("sound.down", "Turn the volume down", "Turned the volume down.", How::Cmd("audio output volume lower"), Way::Down, &["sound"]),
    with(&[("n", Slot::Percent { min: 0, max: 100 })], card("sound.set", "Set the volume to {n}%", "The volume is {n}%.", How::Set("audio.volume", "{}%"), Way::Set, &["sound"])),
    free("sound.next", "Use the next sound output", "Switched to the next sound output.", How::Cmd("audio output switch"), Way::Next, &["sound", "output"]),
    card("mic.mute", "Mute the microphone", "Muted the microphone.", How::Switch(Switch::Microphone, true), Way::Off, &["microphone"]),
    card("mic.unmute", "Unmute the microphone", "The microphone is on.", How::Switch(Switch::Microphone, false), Way::On, &["microphone"]),
    card("theme.dark", "Use a dark theme", "A dark theme is on.", How::Look(Pick::Dark), Way::Set, &["theme"]),
    card("theme.light", "Use a light theme", "A light theme is on.", How::Look(Pick::Light), Way::Set, &["theme"]),
    card("theme.any", "Use a random theme", "Picked a theme at random.", How::Look(Pick::AnyTheme), Way::Set, &["theme"]),
    with(&[("theme", Slot::Theme)], card("theme.set", "Use the theme {theme}", "The theme is {theme}.", How::Cmd("theme set {}"), Way::Set, &["theme"])),
    free("wall.next", "Show the next background", "Switched to the next background.", How::Cmd("theme bg next"), Way::Next, &["wallpaper"]),
    card("text.bigger", "Make the text bigger", "The text is bigger.", How::Look(Pick::TextBigger), Way::Up, &["text"]),
    card("text.smaller", "Make the text smaller", "The text is smaller.", How::Look(Pick::TextSmaller), Way::Down, &["text"]),
    with(&[("font", Slot::Font)], card("font.set", "Use the font {font}", "The font is {font}.", How::Cmd("font set {}"), Way::Set, &["font"])),
    card("bar.hide", "Hide the bar", "Hid the bar.", How::Switch(Switch::Bar, false), Way::Off, &["bar"]),
    card("bar.show", "Show the bar", "The bar is back.", How::Switch(Switch::Bar, true), Way::On, &["bar"]),
    with(SIDE, card("bar.place", "Move the bar to the {side}", "The bar is at the {side}.", How::Cmd("bar position {}"), Way::Set, &["bar"])),
    card("bar.clear", "Make the bar see-through", "The bar is see-through.", How::Cmd("bar background none"), Way::Set, &["bar"]),
    card("bar.solid", "Give the bar a solid background", "The bar is solid.", How::Cmd("bar background opaque"), Way::Set, &["bar"]),
    with(SIDE, card("dock.place", "Move the dock to the {side}", "The dock is at the {side}.", How::Cmd("dock position {}"), Way::Set, &["dock"])),
    card("dock.hide", "Hide the dock until you need it", "The dock hides until you need it.", How::Look(Pick::DockHidden), Way::Off, &["dock"]),
    card("dock.show", "Keep the dock in view", "The dock stays in view.", How::Look(Pick::DockShown), Way::On, &["dock"]),
    card("gaps.off", "Turn window gaps off", "Window gaps are off.", How::Switch(Switch::Gaps, false), Way::Off, &["gaps"]),
    card("gaps.on", "Turn window gaps on", "Window gaps are on.", How::Switch(Switch::Gaps, true), Way::On, &["gaps"]),
    card("corners.round", "Round window corners", "Window corners are round.", How::Cmd("hyprland corners rounded"), Way::On, &["corners"]),
    card("corners.sharp", "Sharp window corners", "Window corners are sharp.", How::Cmd("hyprland corners sharp"), Way::Off, &["corners"]),
    card("motion.off", "Turn animations off", "Animations are off.", How::Cmd("toggle animations off"), Way::Off, &["animation"]),
    card("motion.on", "Turn animations on", "Animations are on.", How::Cmd("toggle animations on"), Way::On, &["animation"]),
    card("glass.on", "Make windows see-through", "Windows are see-through.", How::Cmd("hyprland window transparency transparent"), Way::On, &["window"]),
    card("glass.off", "Make windows solid", "Windows are solid.", How::Cmd("hyprland window transparency opaque"), Way::Off, &["window"]),
    card("night.on", "Turn the night light on", "The night light is on.", How::Switch(Switch::NightLight, true), Way::On, &["nightlight"]),
    card("night.off", "Turn the night light off", "The night light is off.", How::Switch(Switch::NightLight, false), Way::Off, &["nightlight"]),
    // Undo cannot put the brightness back on a screen that does not tell its own.
    reads("light.up", "Make the screen brighter", "The screen is brighter.", How::Cmd("brightness display +10%"), Way::Up, &["brightness", "screen"]),
    reads("light.down", "Make the screen darker", "The screen is darker.", How::Cmd("brightness display 10%-"), Way::Down, &["brightness", "screen"]),
    with(&[("n", Slot::Percent { min: 1, max: 100 })], reads("light.set", "Set the brightness to {n}%", "The brightness is {n}%.", How::Cmd("brightness display {}%"), Way::Set, &["brightness", "screen"])),
    free("keylight.up", "Turn the keyboard light up", "Turned the keyboard light up.", How::Cmd("brightness keyboard up"), Way::Up, &["keylight"]),
    free("keylight.down", "Turn the keyboard light down", "Turned the keyboard light down.", How::Cmd("brightness keyboard down"), Way::Down, &["keylight"]),
    free("keylight.off", "Turn the keyboard light off", "The keyboard light is off.", How::Cmd("brightness keyboard off"), Way::Off, &["keylight"]),
    card("awake.on", "Keep the screen awake", "The screen stays awake.", How::Cmd("toggle idle stay-awake"), Way::On, &["sleep", "screen"]),
    card("awake.off", "Let the screen sleep", "The screen may sleep again.", How::Cmd("toggle idle allow-idle"), Way::Off, &["sleep", "screen"]),
    opens("saver.start", "Start the screensaver", "Started the screensaver.", How::Cmd("launch screensaver"), Way::Open, &["screensaver"]),
    opens("lock", "Lock the screen", "Locked the screen.", How::Cmd("system lock"), Way::Close, &["lock", "screen"]),
    Card { at_most: Enter::Twice, ..opens("sleep", "Put the computer to sleep", "Put the computer to sleep.", How::Cmd("menu summon system.suspend"), Way::Off, &["sleep", "computer"]) },
    loses("restart", "Restart the computer", "Restarting the computer.", How::Cmd("system reboot"), Way::Off, &["computer", "power"]),
    loses("shutdown", "Shut down the computer", "Shutting down the computer.", How::Cmd("system shutdown"), Way::Off, &["computer", "power"]),
    loses("logout", "Log out", "Logging out.", How::Cmd("system logout"), Way::Off, &["computer"]),
    Card { at_most: Enter::Twice, ..card("bt.on", "Turn Bluetooth on", "Bluetooth is on.", How::Cmd("bluetooth power on"), Way::On, &["bluetooth"]) },
    cuts("bt.off", "Turn Bluetooth off", "Bluetooth is off.", How::Cmd("bluetooth power off"), Way::Off, &["bluetooth"]),
    cuts("touchpad.on", "Turn the touchpad on", "The touchpad is on.", How::Cmd("toggle touchpad on"), Way::On, &["touchpad"]),
    cuts("touchpad.off", "Turn the touchpad off", "The touchpad is off.", How::Cmd("toggle touchpad off"), Way::Off, &["touchpad"]),
    free("power.save", "Save power", "The computer saves power.", How::Cmd("powerprofiles set autodetect power-saver"), Way::Set, &["power"]),
    free("power.balanced", "Use balanced power", "Power is balanced.", How::Cmd("powerprofiles set autodetect balanced"), Way::Set, &["power"]),
    free("power.fast", "Use full power", "The computer uses full power.", How::Cmd("powerprofiles set autodetect performance"), Way::Set, &["power"]),
    opens("shot.any", "Take a screenshot", "Took a screenshot.", How::Cmd("capture screenshot"), Way::Open, &["screenshot"]),
    opens("shot.area", "Take a screenshot of an area", "Took a screenshot.", How::Cmd("capture screenshot region"), Way::Open, &["screenshot"]),
    opens("shot.screen", "Take a screenshot of the screen", "Took a screenshot.", How::Cmd("capture screenshot fullscreen"), Way::Open, &["screenshot", "screen"]),
    opens("shot.window", "Take a screenshot of a window", "Took a screenshot.", How::Cmd("capture screenshot windows"), Way::Open, &["screenshot", "window"]),
    opens("record.start", "Record the screen", "Opened the choices for a recording.", How::Cmd("menu summon trigger.capture.screenrecord"), Way::Open, &["recording", "screen"]),
    opens("record.stop", "Stop recording", "Stopped the recording.", How::Cmd("menu summon trigger.capture.screenrecord.stop"), Way::Close, &["recording", "screen"]),
    opens("pick.color", "Pick a color from the screen", "Started the color picker.", How::Cmd("menu summon trigger.capture.color"), Way::Open, &["color", "screen"]),
    opens("read.text", "Copy text from the screen", "Started the text reader.", How::Cmd("menu summon trigger.capture.text"), Way::Open, &["text", "screen"]),
    opens("panel.wifi", "Open the Wi-Fi panel", "Opened the Wi-Fi panel.", How::Cmd("shell shell toggle omarchy.network"), Way::Open, &["wifi"]),
    opens("panel.bluetooth", "Open the Bluetooth panel", "Opened the Bluetooth panel.", How::Cmd("shell shell toggle omarchy.bluetooth"), Way::Open, &["bluetooth"]),
    opens("panel.sound", "Open the sound panel", "Opened the sound panel.", How::Cmd("shell shell toggle omarchy.audio"), Way::Open, &["sound"]),
    opens("panel.power", "Open the power panel", "Opened the power panel.", How::Cmd("shell shell toggle omarchy.power"), Way::Open, &["power", "battery"]),
    opens("panel.screen", "Open the screen panel", "Opened the screen panel.", How::Cmd("shell shell toggle omarchy.monitor"), Way::Open, &["screen"]),
    opens("panel.calendar", "Open the calendar panel", "Opened the calendar panel.", How::Cmd("shell shell toggle omarchy.clock"), Way::Open, &["calendar"]),
    opens("panel.clipboard", "Open the clipboard history", "Opened the clipboard history.", How::Cmd("shell shell toggle omarchy.clipboard"), Way::Open, &["clipboard"]),
    opens("panel.emoji", "Open the emoji picker", "Opened the emoji picker.", How::Cmd("shell shell toggle omarchy.emojis"), Way::Open, &["emoji"]),
    opens("keys.show", "Show the keys", "Opened the list of keys.", How::Cmd("menu summon learn.keybindings"), Way::Open, &["keys"]),
    Card { effect: Effect::Free, ..card("reminders.show", "Show the reminders", "Showed the reminders.", How::Cmd("reminder show"), Way::Show, &["reminder"]) },
    loses("reminders.clear", "Clear every reminder", "Cleared every reminder.", How::Cmd("reminder clear"), Way::Close, &["reminder"]),
    // `notices.rs` has every request that says "do not disturb". These are the
    // others that mean it.
    card("quiet.on", "Turn do not disturb on", "Do not disturb is on.", How::Switch(Switch::DoNotDisturb, true), Way::On, &["quiet", "notification"]),
    card("quiet.off", "Turn do not disturb off", "Do not disturb is off.", How::Switch(Switch::DoNotDisturb, false), Way::Off, &["quiet", "notification"]),
    card("pointer.faster", "Make the mouse faster", "The mouse is faster.", How::Set("input.sensitivity", "up"), Way::Up, &["cursor"]),
    card("pointer.slower", "Make the mouse slower", "The mouse is slower.", How::Set("input.sensitivity", "down"), Way::Down, &["cursor"]),
    // Which way that is depends on how it is now, so the plan is read first.
    reads("scroll.touchpad", "Turn the scrolling of the touchpad around", "The touchpad scrolls the other way.", How::Set("input.touchpad.natural_scroll", "toggle"), Way::Set, &["touchpad"]),
    reads("scroll.mouse", "Turn the scrolling of the mouse around", "The mouse scrolls the other way.", How::Set("input.natural_scroll", "toggle"), Way::Set, &["cursor"]),
    Card { at_most: Enter::Twice, ..card("scale.up", "Make everything bigger", "Everything is bigger.", How::Cmd("hyprland monitor scaling up"), Way::Up, &["screen", "text"]) },
    Card { at_most: Enter::Twice, ..card("scale.down", "Make everything smaller", "Everything is smaller.", How::Cmd("hyprland monitor scaling down"), Way::Down, &["screen", "text"]) },
    opens("theme.pick", "Open the list of themes", "Opened the list of themes.", How::Cmd("menu summon appearance.theme"), Way::Open, &["theme"]),
    opens("wall.pick", "Open the list of backgrounds", "Opened the list of backgrounds.", How::Cmd("menu summon appearance.background"), Way::Open, &["wallpaper"]),
    opens("font.pick", "Open the list of fonts", "Opened the list of fonts.", How::Cmd("menu summon appearance.font"), Way::Open, &["font"]),
    opens("share.file", "Share a file", "Opened the way to share a file.", How::Cmd("menu summon trigger.share.file"), Way::Open, &["file"]),
    cuts("wifi.restart", "Restart Wi-Fi", "Restarted Wi-Fi.", How::Cmd("restart wifi"), Way::Set, &["wifi"]),
    cuts("sound.restart", "Restart the sound", "Restarted the sound.", How::Cmd("restart audio"), Way::Set, &["sound"]),
    cuts("bluetooth.restart", "Restart Bluetooth", "Restarted Bluetooth.", How::Cmd("restart bluetooth"), Way::Set, &["bluetooth"]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use crate::menu::tests::{with_menu, MENU_4_5, MENU_4_6};
    use crate::plan::{self, Outcome};
    use crate::policy::{self, Revert, Tier};
    use crate::{cards, system::fake::FakeSystem};

    /// A desktop where everything a card needs to read has an answer. The
    /// switches are all `on`.
    fn desktop(on: bool) -> FakeSystem {
        let sys = FakeSystem::default();
        let word = |yes: bool| if yes { "on\n" } else { "off\n" };
        sys.reply("omarchy theme list", "Nord\nTokyo Night\n");
        sys.reply("omarchy theme current", "Catppuccin Latte\n");
        sys.reply("omarchy font list", "Hack Nerd Font\nJetBrainsMono Nerd Font\n");
        sys.reply("omarchy display text size", "text size: 12 px\n");
        sys.reply("omarchy audio output sink", "speakers\n");
        sys.reply("env LC_ALL=C pactl get-sink-mute speakers", if on { "Mute: yes\n" } else { "Mute: no\n" });
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SOURCE@", if on { "Volume: 0.40 [MUTED]\n" } else { "Volume: 0.40\n" });
        sys.reply("omarchy-shell notifications isDnd", word(on));
        sys.reply("hyprctl getoption input:sensitivity -j", r#"{"option": "input:sensitivity", "float": 0.2, "set": true}"#);
        for device in ["input", "input:touchpad"] {
            sys.reply(
                &format!("hyprctl getoption {device}:natural_scroll -j"),
                r#"{"option": "natural_scroll", "bool": false, "set": true}"#,
            );
        }
        sys.reply("omarchy toggle nightlight --status", &format!(r#"{{"enabled":{on}}}"#));
        for flag in ["toggle enabled bar-off", "hyprland toggle enabled window-no-gaps"] {
            match on {
                true => sys.fail(&format!("omarchy {flag}"), ""),
                false => sys.reply(&format!("omarchy {flag}"), word(true)),
            };
        }
        for flag in ["hyprland toggle enabled no-animations", "bluetooth power is-on"] {
            match on {
                true => sys.reply(&format!("omarchy {flag}"), ""),
                false => sys.fail(&format!("omarchy {flag}"), ""),
            };
        }
        sys
    }

    fn is_switch(card: &Card) -> bool {
        matches!(card.how, How::Switch(..))
    }

    /// A value that the card's slot would give.
    fn sample(slot: Slot) -> Value {
        let id = match slot {
            Slot::Theme => "Nord".to_string(),
            Slot::Font => "Hack Nerd Font".into(),
            Slot::Side => "left".into(),
            Slot::Number { max, .. } | Slot::Percent { max, .. } => max.to_string(),
            other => panic!("{other:?} is in no card of this table"),
        };
        Value { says: id.clone(), id }
    }

    /// The cards, each with what it does on this desktop.
    fn read_on(catalog: &str, menu: &str, on: bool) -> Vec<(&'static Card, Action, Result<Outcome, String>)> {
        let kit = cards::tests::Kit {
            sys: desktop(on),
            catalog: Catalog::from_json(catalog).unwrap(),
            paths: with_menu(menu),
            ..cards::tests::Kit::new()
        };
        let themes = kit.paths.omarchy_dir.join("themes");
        for (name, mode) in [("catppuccin-latte", "light"), ("nord", "dark"), ("tokyo-night", "dark")] {
            std::fs::create_dir_all(themes.join(name)).unwrap();
            std::fs::write(themes.join(name).join("colors.toml"), format!("mode = \"{mode}\"\n")).unwrap();
        }
        let read = |card: &'static Card| {
            let values = card.slots.iter().map(|(_, slot)| sample(*slot)).collect();
            let reading = act(card, values, Evidence::Whole, &kit.here()).unwrap();
            let [action] = reading.actions.as_slice() else {
                panic!("{}: {:?}", card.id, reading.actions)
            };
            let plan = plan::build("abc", &reading.actions, &kit.catalog, &kit.sys, &kit.paths);
            (card, action.clone(), plan)
        };
        CARDS.iter().map(read).collect()
    }

    #[test]
    fn every_command_of_a_card_is_allowed() {
        for (catalog, menu) in [
            (include_str!("../../tests/fixtures/commands-4.5.0.json"), MENU_4_5),
            (include_str!("../../tests/fixtures/commands-4.6.0.json"), MENU_4_6),
        ] {
            let mut planned = Vec::new();
            for on in [true, false] {
                for (card, action, plan) in read_on(catalog, menu, on) {
                    // The plan spells a switch the way this desktop has it.
                    if let (false, Action::Cmd { argv }) = (is_switch(card), &action) {
                        let rule = policy::find(argv).unwrap_or_else(|| panic!("{}: no rule for {argv:?}", card.id));
                        policy::check(rule, argv).unwrap_or_else(|why| panic!("{}: {why}", card.id));
                    }
                    match plan {
                        Ok(Outcome::Plan(_)) => planned.push(card.id),
                        // What is that way already has nothing to plan.
                        Ok(Outcome::Question(said)) if said.ends_with(" already.") => {}
                        other => panic!("{}: {other:?}", card.id),
                    }
                }
            }
            // And the other way it has.
            for card in CARDS {
                assert!(planned.contains(&card.id), "{} is never planned", card.id);
            }
        }
    }

    #[test]
    fn a_card_costs_what_its_command_costs() {
        for (card, action, _) in read_on(include_str!("../../tests/fixtures/commands-4.6.0.json"), MENU_4_6, true) {
            let (false, Action::Cmd { argv }) = (is_switch(card), &action) else { continue };
            let rule = policy::find(argv).unwrap();
            if card.effect == Effect::Back {
                assert!(!matches!(rule.revert, Revert::None), "undo has no way back from {}", card.id);
            }
            if policy::tier(rule, argv) == Tier::Confirm {
                assert!(card.effect.is_risky() || card.at_most == Enter::Twice, "{} takes two Enters", card.id);
            }
            let first = card.leaves == Leaves::First;
            assert_eq!(first, policy::needs_the_screen(argv), "{}: the box is in the way, or it is not", card.id);
        }
    }

    #[test]
    fn what_cannot_be_reversed_takes_two_enters() {
        let all = ["restart", "shutdown", "logout", "reminders.clear"];
        let loses: Vec<&str> = CARDS.iter().filter(|card| card.effect == Effect::Loses).map(|card| card.id).collect();
        assert_eq!(loses, all);
        let cuts: Vec<&str> = CARDS.iter().filter(|card| card.effect == Effect::Cuts).map(|card| card.id).collect();
        assert_eq!(cuts, ["bt.off", "touchpad.on", "touchpad.off", "wifi.restart", "sound.restart", "bluetooth.restart"]);
    }
}

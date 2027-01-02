//! Cards with commands Makase has. Their phrases are in `src/data/phrases/today.tsv`.

use super::*;
use look::{Hue, Pick};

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

/// Which theme that is, Makase picks. So the plan is read first.
const fn hued(id: &'static str, title: &'static str, done: &'static str, hue: Hue) -> Card {
    reads(id, title, done, How::Look(Pick::Colored(hue)), Way::Set, &["theme"])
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

/// Both the gaps between windows and the one at the edge of the screen.
const GAPS: &str = "general.gaps_in general.gaps_out";

/// One line for each card, to read it as the table it is.
#[rustfmt::skip]
pub const CARDS: &[Card] = &[
    // On means muted for these two.
    card("sound.mute", "Mute the sound", "Muted the sound.", How::Switch(Switch::Speakers, true), Way::Off, &["sound"]),
    card("sound.unmute", "Unmute the sound", "The sound is on.", How::Switch(Switch::Speakers, false), Way::On, &["sound"]),
    card("sound.up", "Turn the volume up", "Turned the volume up.", How::Cmd("audio output volume raise"), Way::Up, &["sound"]),
    card("sound.down", "Turn the volume down", "Turned the volume down.", How::Cmd("audio output volume lower"), Way::Down, &["sound"]),
    with(&[("n", Slot::Percent { min: 0, max: 100 })], card("sound.set", "Set the volume to {n}%", "The volume is {n}%.", How::Set("audio.volume", "{}%"), Way::Set, &["sound"])),
    with(&[("n", Slot::Percent { min: 1, max: 100 })], card("sound.more", "Turn the volume up by {n}%", "The volume is up by {n}%.", How::Set("audio.volume", "up {}%"), Way::Up, &["sound"])),
    with(&[("n", Slot::Percent { min: 1, max: 100 })], card("sound.less", "Turn the volume down by {n}%", "The volume is down by {n}%.", How::Set("audio.volume", "down {}%"), Way::Down, &["sound"])),
    free("sound.next", "Use the next sound output", "Switched to the next sound output.", How::Cmd("audio output switch"), Way::Next, &["sound", "output"]),
    card("mic.mute", "Mute the microphone", "Muted the microphone.", How::Switch(Switch::Microphone, true), Way::Off, &["microphone"]),
    card("mic.unmute", "Unmute the microphone", "The microphone is on.", How::Switch(Switch::Microphone, false), Way::On, &["microphone"]),
    card("theme.dark", "Use a dark theme", "A dark theme is on.", How::Look(Pick::Dark), Way::Set, &["theme"]),
    card("theme.light", "Use a light theme", "A light theme is on.", How::Look(Pick::Light), Way::Set, &["theme"]),
    card("theme.any", "Use a random theme", "Picked a theme at random.", How::Look(Pick::AnyTheme), Way::Set, &["theme"]),
    hued("theme.red", "Use a red theme", "A red theme is on.", Hue::Red),
    hued("theme.orange", "Use an orange theme", "An orange theme is on.", Hue::Orange),
    hued("theme.yellow", "Use a yellow theme", "A yellow theme is on.", Hue::Yellow),
    hued("theme.green", "Use a green theme", "A green theme is on.", Hue::Green),
    hued("theme.blue", "Use a blue theme", "A blue theme is on.", Hue::Blue),
    hued("theme.purple", "Use a purple theme", "A purple theme is on.", Hue::Purple),
    hued("theme.pink", "Use a pink theme", "A pink theme is on.", Hue::Pink),
    hued("theme.brown", "Use a brown theme", "A brown theme is on.", Hue::Brown),
    hued("theme.black", "Use a black theme", "A black theme is on.", Hue::Black),
    hued("theme.gray", "Use a gray theme", "A gray theme is on.", Hue::Gray),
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
    card("dock.off", "Turn the dock off", "The dock is off.", How::Look(Pick::DockOff), Way::Off, &["dock"]),
    card("dock.show", "Keep the dock in view", "The dock stays in view.", How::Look(Pick::DockShown), Way::On, &["dock"]),
    card("gaps.off", "Turn window gaps off", "Window gaps are off.", How::Switch(Switch::Gaps, false), Way::Off, &["gaps"]),
    card("gaps.on", "Turn window gaps on", "Window gaps are on.", How::Switch(Switch::Gaps, true), Way::On, &["gaps"]),
    card("gaps.wider", "Make the window gaps wider", "The gaps are wider.", How::Look(Pick::GapsWider), Way::Up, &["gaps"]),
    card("gaps.narrower", "Make the window gaps narrower", "The gaps are narrower.", How::Look(Pick::GapsNarrower), Way::Down, &["gaps"]),
    with(&[("n", Slot::Number { min: 0, max: 50 })], card("gaps.set", "Set the window gaps to {n}", "The window gaps are {n} wide.", How::Set(GAPS, "{}"), Way::Set, &["gaps"])),
    with(&[("n", Slot::Number { min: 1, max: 50 })], card("gaps.more", "Make the window gaps {n} wider", "The gaps are {n} wider.", How::Set(GAPS, "up {}"), Way::Up, &["gaps"])),
    with(&[("n", Slot::Number { min: 1, max: 50 })], card("gaps.less", "Make the window gaps {n} narrower", "The gaps are {n} narrower.", How::Set(GAPS, "down {}"), Way::Down, &["gaps"])),
    card("gaps.half", "Halve the window gaps", "The gaps are half as wide.", How::Look(Pick::GapsHalf), Way::Down, &["gaps"]),
    card("gaps.double", "Double the window gaps", "The gaps are twice as wide.", How::Look(Pick::GapsDouble), Way::Up, &["gaps"]),
    card("gaps.apart", "Put more space between the windows", "The windows are further apart.", How::Set("general.gaps_in", "up"), Way::Up, &["gaps"]),
    card("gaps.closer", "Put less space between the windows", "The windows are closer together.", How::Set("general.gaps_in", "down"), Way::Down, &["gaps"]),
    card("borders.off", "Hide the window borders", "The window borders are gone.", How::Set("general.border_size", "0"), Way::Off, &["window"]),
    card("borders.on", "Show the window borders again", "The window borders are back.", How::Set("general.border_size", "reset"), Way::On, &["window"]),
    card("borders.thick", "Make the window borders thicker", "The window borders are thicker.", How::Set("general.border_size", "up"), Way::Up, &["window"]),
    card("borders.thin", "Make the window borders thinner", "The window borders are thinner.", How::Set("general.border_size", "down"), Way::Down, &["window"]),
    card("corners.round", "Round window corners", "Window corners are round.", How::Cmd("hyprland corners rounded"), Way::On, &["corners"]),
    card("corners.sharp", "Sharp window corners", "Window corners are sharp.", How::Cmd("hyprland corners sharp"), Way::Off, &["corners"]),
    card("motion.off", "Turn animations off", "Animations are off.", How::Cmd("toggle animations off"), Way::Off, &["animation"]),
    card("motion.on", "Turn animations on", "Animations are on.", How::Cmd("toggle animations on"), Way::On, &["animation"]),
    card("glass.on", "Make windows see-through", "Windows are see-through.", How::Cmd("hyprland window transparency transparent"), Way::On, &["window"]),
    card("glass.off", "Make windows solid", "Windows are solid.", How::Cmd("hyprland window transparency opaque"), Way::Off, &["window"]),
    card("night.on", "Turn the night light on", "The night light is on.", How::Switch(Switch::NightLight, true), Way::On, &["nightlight"]),
    card("night.off", "Turn the night light off", "The night light is off.", How::Switch(Switch::NightLight, false), Way::Off, &["nightlight"]),
    // For "night light at 4000". Omarchy has one warmth for it.
    with(&[("n", Slot::Number { min: 1000, max: 10000 })], Card { at_most: Enter::Twice, ..card("night.usual", "Turn the night light on at its usual warmth, not at {n}", "The night light is on at its usual warmth.", How::Switch(Switch::NightLight, true), Way::On, &["nightlight"]) }),
    // Undo cannot put the brightness back on a screen that does not tell its own.
    reads("light.up", "Make the screen brighter", "The screen is brighter.", How::Cmd("brightness display +10%"), Way::Up, &["brightness", "screen"]),
    reads("light.down", "Make the screen darker", "The screen is darker.", How::Cmd("brightness display 10%-"), Way::Down, &["brightness", "screen"]),
    with(&[("n", Slot::Percent { min: 1, max: 100 })], reads("light.set", "Set the brightness to {n}%", "The brightness is {n}%.", How::Cmd("brightness display {}%"), Way::Set, &["brightness", "screen"])),
    free("keylight.up", "Turn the keyboard light up", "Turned the keyboard light up.", How::Cmd("brightness keyboard up"), Way::Up, &["keylight"]),
    free("keylight.down", "Turn the keyboard light down", "Turned the keyboard light down.", How::Cmd("brightness keyboard down"), Way::Down, &["keylight"]),
    free("keylight.off", "Turn the keyboard light off", "The keyboard light is off.", How::Cmd("brightness keyboard off"), Way::Off, &["keylight"]),
    card("awake.on", "Keep the screen awake", "The screen stays awake.", How::Cmd("toggle idle stay-awake"), Way::On, &["sleep", "screen"]),
    card("awake.off", "Let the screen sleep", "The screen may sleep again.", How::Cmd("toggle idle allow-idle"), Way::Off, &["sleep", "screen"]),
    Card { at_most: Enter::Twice, ..card("awake.stays", "Keep the screen awake. It stays awake until you turn that off", "The screen stays awake until you turn that off.", How::Cmd("toggle idle stay-awake"), Way::On, &["sleep", "screen"]) },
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
    // For "no notifications until i'm done". Only `quiet.for` ends by itself. The plan says so and waits for a second Enter.
    Card { at_most: Enter::Twice, ..card("quiet.stays", "Turn do not disturb on. It stays on until you turn it off", "Do not disturb is on until you turn it off.", How::Switch(Switch::DoNotDisturb, true), Way::On, &["quiet", "notification"]) },
    free("alerts.clear", "Clear the notifications", "Cleared the notifications.", How::Cmd("shell notifications dismissAll"), Way::Close, &["notification"]),
    opens("alerts.show", "Show the last notifications", "Showed the last notifications.", How::Cmd("shell notifications showHistory"), Way::Show, &["notification"]),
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
    Card { effect: Effect::Asks, at_most: Enter::Twice, ..opens("update.system", "Open the update", "Opened the update.", How::Cmd("menu summon update.omarchy"), Way::Open, &["computer"]) },
    opens("time.zone", "Open the list of time zones", "Opened the list of time zones.", How::Cmd("menu summon update.timezone"), Way::Open, &["time"]),
    opens("about.show", "Open the page about this computer", "Opened the page about this computer.", How::Cmd("launch about"), Way::Open, &["computer"]),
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

    /// One of every color a card has.
    const THEMES: &[&str] = &["Everforest", "Gruvbox", "Matte Black", "Nord", "Ristretto", "Rose Pine", "Tokyo Night"];

    /// A desktop where everything a card needs to read has an answer. The
    /// switches are all `on`.
    fn desktop(on: bool) -> FakeSystem {
        let sys = FakeSystem::default();
        let word = |yes: bool| if yes { "on\n" } else { "off\n" };
        sys.reply("omarchy theme list", &format!("{}\n", THEMES.join("\n")));
        sys.reply("omarchy theme current", "Catppuccin Latte\n");
        sys.reply("omarchy font list", "Hack Nerd Font\nJetBrainsMono Nerd Font\n");
        sys.reply("omarchy display text size", "text size: 12 px\n");
        sys.reply("omarchy audio output sink", "speakers\n");
        sys.reply("env LC_ALL=C pactl get-sink-mute speakers", if on { "Mute: yes\n" } else { "Mute: no\n" });
        sys.reply("wpctl get-volume @DEFAULT_AUDIO_SOURCE@", if on { "Volume: 0.40 [MUTED]\n" } else { "Volume: 0.40\n" });
        sys.reply("omarchy-shell notifications isDnd", word(on));
        sys.reply("hyprctl getoption input:sensitivity -j", r#"{"option": "input:sensitivity", "float": 0.2, "set": true}"#);
        for (option, px) in [("gaps_in", 5), ("gaps_out", 10), ("border_size", 2)] {
            sys.reply(
                &format!("hyprctl getoption general:{option} -j"),
                &format!(r#"{{"option": "general:{option}", "int": {px}, "set": true}}"#),
            );
        }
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
        let mut kit = cards::tests::Kit {
            sys: desktop(on),
            catalog: Catalog::from_json(catalog).unwrap(),
            paths: with_menu(menu),
            ..cards::tests::Kit::new()
        };
        kit.lists.themes = THEMES.iter().chain(&["Catppuccin Latte"]).map(|name| name.to_string()).collect();
        let themes = kit.paths.omarchy_dir.join("themes");
        for name in &kit.lists.themes {
            let folder = themes.join(name.to_lowercase().replace(' ', "-"));
            std::fs::create_dir_all(&folder).unwrap();
            let mode = if name == "Catppuccin Latte" { "light" } else { "dark" };
            std::fs::write(folder.join("colors.toml"), format!("mode = \"{mode}\"\n")).unwrap();
        }
        let read = |card: &'static Card| {
            let values = card.slots.iter().map(|(_, slot)| sample(*slot)).collect();
            let reading = act(card, values, Evidence::Whole, &kit.here()).unwrap();
            // The gaps are two settings of one kind.
            let action = &reading.actions[0];
            assert!(reading.actions.len() == 1 || card.id.starts_with("gaps."), "{}: {:?}", card.id, reading.actions);
            let plan = plan::build("abc", &reading.actions, &kit.catalog, &kit.sys, &kit.paths);
            (card, action.clone(), plan)
        };
        // Omarchy 4.5 has nothing for this one, and the card says so.
        let has = |card: &&Card| card.id != "dock.off" || kit.catalog.supports(&["dock", "visibility"]);
        CARDS.iter().filter(has).map(read).collect()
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
                        // And what is as it came has nothing to reset.
                        Err(_) if card.id == "borders.on" => planned.push(card.id),
                        other => panic!("{}: {other:?}", card.id),
                    }
                }
            }
            // And the other way it has.
            for card in CARDS {
                let is_new = card.id == "dock.off" && menu == MENU_4_5;
                assert!(planned.contains(&card.id) != is_new, "{} is never planned", card.id);
            }
        }
    }

    /// Each request and the card it reaches, with its values: `night.usual=4000`.
    fn all_are(wanted: &[(&str, &str)]) {
        let mut kit = cards::tests::Kit::new();
        kit.lists.themes = vec!["Catppuccin Latte".into(), "Nord".into()];
        kit.sys.reply("omarchy display text size", "text size: 12 px\n");
        let card = |request: &str| match crate::reader::read(request, &kit.here()) {
            cards::Read::One(reading) => {
                let values = reading.values.iter().map(|value| value.id.as_str()).collect::<Vec<_>>().join(",");
                let id = reading.card.map_or("list", |card| card.id);
                [id, &values].join("=").trim_end_matches('=').to_string()
            }
            _ => "none".into(),
        };
        let read = |(request, want): &(&str, &str)| (card(request) != *want).then(|| format!("{request}: {}, not {want}", card(request)));
        let wrong: Vec<String> = wanted.iter().filter_map(read).collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_switch_says_that_it_keeps_no_time() {
        all_are(&[
            ("notifications off for an hour", "quiet.for=3600"),
            ("no popups for the next 20 minutes", "quiet.for=1200"),
            ("dnd on for 2 hours", "quiet.for=7200"),
            ("dnd on, pairing for the next hour", "quiet.for=3600"),
            ("do not disturb until i get back", "quiet.stays"),
            ("no notifications until i'm done", "quiet.stays"),
            ("mute the notifications until i am done here", "quiet.stays"),
            ("keep the screen on until the film ends", "awake.stays"),
            ("notifications off", "quiet.on"),
            ("keep the screen awake for 3 hours", "awake.stays"),
            ("keep the screen awake", "awake.on"),
            ("night light at 4000", "night.usual=4000"),
            ("warmer screen, 3500k", "night.usual=3500"),
            ("set the color temperature to 3500 kelvin", "night.usual=3500"),
        ]);
    }

    #[test]
    fn what_popped_up_goes_away_or_comes_back() {
        all_are(&[
            ("close the popups in the corner", "alerts.clear"),
            ("the messages in the corner, remove them", "alerts.clear"),
            ("show me the message that just went away", "alerts.show"),
            ("i missed the last notification, show it again", "alerts.show"),
            ("show the message from bob", "none"),
            ("round the corners", "corners.round"),
        ]);
    }

    #[test]
    fn the_words_in_a_terminal_are_text_too() {
        all_are(&[
            ("text bigger in the terminal", "text.bigger_all"),
            ("font size in the terminal is tiny, bump it", "text.bigger_all"),
            ("the clock is too small to read", "text.bigger_all"),
            ("the letters in the menus are huge", "text.smaller_all"),
            ("solid background behind the terminal", "glass.off"),
            ("make the terminal a little transparent", "glass.on"),
            ("theme with the most contrast", "theme.pick"),
            ("something lighter, maybe catppuccin latte", "theme.set=Catppuccin Latte"),
            ("kill the gaps, i want every pixel", "gaps.off"),
            ("everything is so small on this new monitor", "scale.up"),
            ("turn off the little animation when windows open", "motion.off"),
        ]);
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

    /// What the phrases of all tables make of a request: the titles of the plan.
    fn planned(request: &str) -> String {
        let mut kit = cards::tests::Kit {
            sys: desktop(false),
            ..cards::tests::Kit::new()
        };
        kit.lists.themes = THEMES.iter().map(|name| name.to_string()).collect();
        match crate::reader::read(request, &kit.here()) {
            Read::One(reading) => reading.title.replace('\n', ", "),
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn a_wish_without_a_number_takes_one_step() {
        for (request, title) in [
            ("The writing is too small for me to read.", "Make the text bigger"),
            ("I have lost my glasses, give me big letters", "Make the text bigger"),
            ("i only want to see the dock when i need it", "Hide the dock until you need it"),
            ("zoom the text in a little", "Make the text bigger"),
            ("the text takes up too much room, make it smaller", "Make the text smaller"),
            ("The display is a little dim. Could you brighten it?", "Make the screen brighter"),
            ("tone down the brightness", "Make the screen darker"),
            ("dim the screen all the way", "Set the brightness to 1%"),
            ("eyes r tired less blue", "Turn the night light on"),
            ("yellow tint for night pls", "Turn the night light on"),
            ("make the windows borderless", "Hide the window borders"),
            ("my windows are too close together", "Put more space between the windows"),
            ("too much space between my windows", "Put less space between the windows"),
            ("give my windows some breathing room", "Make the window gaps wider"),
            ("dock only when i need it", "Hide the dock until you need it"),
            ("nothing should pop up", "Turn do not disturb on"),
            ("turn the bar and the dock off", "Hide the bar, Turn the dock off"),
            ("smaller gaps", "Make the window gaps narrower"),
            ("more space between my windows", "Put more space between the windows"),
            ("thicker borders", "Make the window borders thicker"),
            ("stop showing me popups", "Turn do not disturb on"),
            ("The meeting is over. You may show me notifications again.", "Turn do not disturb off"),
            ("let me select what to screenshot", "Take a screenshot of an area"),
        ] {
            assert_eq!(planned(request), title, "{request}");
        }
    }

    #[test]
    fn a_theme_is_asked_for_by_its_color() {
        for (request, title) in [
            ("a green theme", "Use a green theme"),
            ("smth pink for the theme", "Use a pink theme"),
            ("I would like a theme with warm red colours.", "Use a red theme"),
            ("give me something purple", "Use a purple theme"),
        ] {
            assert_eq!(planned(request), title, "{request}");
        }
        // These are about something else.
        for request in ["paint my walls green", "green border", "make this text red", "a green theme park", "red wallpaper"] {
            assert_eq!(planned(request), "No", "{request}");
        }
    }

    #[test]
    fn what_was_missed_is_no_end_of_do_not_disturb() {
        for request in ["show my notifications", "zen mode"] {
            assert_eq!(planned(request), "No", "{request}");
        }
        for request in ["show me the notifications I missed", "did i miss any messages", "what was that message just now"] {
            assert_eq!(planned(request), "Show the last notifications", "{request}");
        }
        assert_eq!(planned("show me my notifications again"), "Turn do not disturb off");
        // This one is for now, and the other one for later.
        assert_eq!(planned("Please let the computer go to sleep now."), "Put the computer to sleep");
        assert_eq!(planned("let the computer sleep"), "Let the screen sleep");
    }

    #[test]
    fn gaps_borders_and_corners_go_in_one_list() {
        const ALL: &str = "Turn window gaps off, Hide the window borders, Sharp window corners";
        for request in [
            "turn off gaps, borders and rounded corners",
            "turn off the gaps, the borders and the round corners",
            "Please remove the gaps, the borders and the rounded corners of the windows.",
            "get rid of gaps borders and rounded corners",
            "gaps, borders, corners off",
            "gaps borders rounding off",
            "gaps borders rounding all off",
            "no gaps, borders or rounding",
            "no gaps no borders no round corners",
            "no gaps, no borders and no rounding",
            "Gaps, borders and round corners should all go.",
        ] {
            assert_eq!(planned(request), ALL, "{request}");
        }
        // Here the second part is wanted.
        assert_eq!(planned("turn off gaps and use rounded corners"), "Turn window gaps off, Round window corners");
        assert_eq!(planned("no gaps and turn on rounded corners"), "Turn window gaps off, Round window corners");
        assert_eq!(planned("turn off wifi and night light"), "Turn Wi-Fi off, Turn the night light off");
        assert_eq!(planned("no gaps, rounded corners"), "Turn window gaps off, Round window corners");
        assert_eq!(planned("hide the bar, rounded corners"), "Hide the bar, Round window corners");
        assert_eq!(planned("hide the bar and round the corners"), "Hide the bar, Round window corners");
    }
}

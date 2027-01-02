//! Fits what the model wrote to this desktop and to the words of the request.
//!
//! The model knows one command each for the dock, for the night light, for
//! muting and for a few more. What the one for the dock means has changed
//! between releases of Omarchy, and the others flip a thing whichever way it
//! is. So the request's own words say which way it goes. See `switch`. The
//! model's replies and the test files keep the plain commands.

use crate::action::Action;
use crate::catalog::Catalog;
use crate::request::parts;
use crate::switch::{has, plain, without_when, Switch, NOT};
use crate::system::words;

/// Whether a request wants the dock in view, as in "keep the dock on screen".
/// The "on" says where, and nothing is turned on. Every word has to be known,
/// because "only on startup" and "until a window opens" ask for something else.
fn on_screen(part: &[String]) -> bool {
    const SCREENS: &[&str] = &["screen", "screens", "monitor", "monitors", "display", "displays"];
    const WHOSE: &[&str] = &["the", "my", "this", "every", "all", "both", "each", "of"];
    const OTHERS: &[&str] = &[
        "please", "can", "could", "you", "i", "want", "to", "keep", "show", "always", "dock", "on", "at", "times", "time", "even", "when", "while", "if", "a", "an", "any",
        "window", "windows", "app", "apps", "is", "are", "open",
    ];
    let known = |word: &String| [SCREENS, WHOSE, OTHERS].iter().any(|list| list.contains(&word.as_str()));
    let places = |at: usize| {
        part[at + 1..]
            .iter()
            .find(|word| !WHOSE.contains(&word.as_str()))
            .is_some_and(|word| SCREENS.contains(&word.as_str()))
    };
    has(part, &["keep", "show", "always"]) && part.iter().all(known) && (0..part.len()).any(|at| part[at] == "on" && places(at))
}

/// How the request wants the dock, in the words of Omarchy 4.6. `hides` is
/// what the model made of it.
fn dock(text: &str, hides: bool) -> &'static str {
    let said = parts(text);
    let said: Vec<Vec<String>> = said.iter().map(|part| plain(part)).collect();
    // "Put the dock on the left and turn it off" names it once.
    let is_about = |at: usize| has(&said[at], &["dock"]) || at > 0 && has(&said[at], &["it"]) && has(&said[at - 1], &["dock"]);
    let about: Vec<Vec<String>> = (0..said.len()).filter(|at| is_about(*at)).map(|at| said[at].clone()).collect();
    // "Dock on the left, and hide the dock" says where it goes first.
    let side = |part: &Vec<String>| has(part, &["left", "right", "top", "bottom"]);
    let part = about.iter().find(|part| !side(part)).or(about.first()).cloned().unwrap_or_else(|| plain(text));
    let order = without_when(&part);
    // "Show the dock when no window is open" does not ask for it all the time.
    let waits = has(order, &["show", "keep"]) && !has(order, &["hidden"]) && has(&part, &["window", "windows", "app", "apps"]);
    let part = if waits { part } else { order.to_vec() };
    let hiding = part
        .iter()
        .any(|word| word.starts_with("hid") || word.starts_with("autohid") || word.starts_with("auto-hid"));
    if hiding {
        return if has(&part, NOT) || has(&part, &["off"]) { "always" } else { "hidden" };
    }
    if has(&part, NOT) || has(&part, &["off", "remove", "kill", "close", "rid"]) {
        "off"
    } else if on_screen(&part) {
        "always"
    } else if has(&part, &["enable", "on"]) {
        // How Omarchy ships it.
        "first-app"
    } else if hides {
        "hidden"
    } else {
        "always"
    }
}

const WHILE_TYPING: &str = "input.touchpad.disable_while_typing";

/// Whether the touchpad should rest while the user types. The setting turns it
/// off, so "touchpad off while typing" turns the setting on, and "don't turn
/// it off" does not. `None` when no word says so.
fn touchpad_stops(text: &str) -> Option<bool> {
    const OFF: &[&str] = &[
        "off",
        "disable",
        "disabled",
        "disables",
        "disabling",
        "ignore",
        "ignored",
        "block",
        "blocked",
        "stop",
        "deactivate",
        "lock",
        "locked",
        "pause",
    ];
    const NEVER: &[&str] = &["don't", "dont", "not", "never", "no"];
    let said = plain(text);
    // "Stop disabling it" has two.
    let counts = said.iter().filter(|word| OFF.contains(&word.as_str()) || NEVER.contains(&word.as_str())).count();
    (counts > 0).then_some(counts % 2 == 1)
}

/// Omarchy 4.5 has no word for it.
pub const NO_DOCK_OFF: &str = "This Omarchy cannot turn the dock off. It can keep it out of sight until you point at the edge. For that, type: hide the dock";

/// `actions` for this desktop. An error is a sentence for the user.
pub fn fit(text: &str, actions: Vec<Action>, catalog: &Catalog) -> Result<Vec<Action>, String> {
    let fitted = |action: Action| -> Result<Action, String> {
        if let Action::Set { key, .. } = &action {
            let way = || touchpad_stops(text).map(|stops| if stops { "on" } else { "off" });
            return Ok(match way().filter(|_| key == WHILE_TYPING) {
                Some(to) => Action::Set { key: key.clone(), to: to.into() },
                None => action,
            });
        }
        let Action::Cmd { argv } = &action else { return Ok(action) };
        let switch = Switch::ALL.iter().find(|switch| switch.toggle() == *argv);
        if let Some(argv) = switch.and_then(|switch| switch.wanted(text).map(|on| switch.spelled(on))) {
            return Ok(Action::Cmd { argv });
        }
        let [first, second, value] = argv.as_slice() else { return Ok(action) };
        if first != "dock" || second != "autohide" {
            return Ok(action);
        }
        let way = dock(text, value == "on");
        // The newer Omarchy has all four. The one before it hides or shows.
        if catalog.renamed(argv).is_some() {
            return Ok(Action::Cmd {
                argv: words(&["dock", "visibility", way]),
            });
        }
        match way {
            "off" => Err(NO_DOCK_OFF.into()),
            "hidden" => Ok(Action::Cmd {
                argv: words(&["dock", "autohide", "on"]),
            }),
            _ => Ok(Action::Cmd {
                argv: words(&["dock", "autohide", "off"]),
            }),
        }
    };
    actions.into_iter().map(fitted).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(line: &str) -> Action {
        Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        }
    }

    fn omarchy(version: &str) -> Catalog {
        Catalog::from_json(match version {
            "4.5" => include_str!("../tests/fixtures/commands-4.5.0.json"),
            _ => include_str!("../tests/fixtures/commands-4.6.0.json"),
        })
        .unwrap()
    }

    #[test]
    fn the_touchpad_rests_while_typing_if_the_words_say_so() {
        for (text, to) in [
            ("touchpad off while typing", "on"),
            ("turn the touchpad off while typing", "on"),
            ("touchpad off when i type", "on"),
            ("ignore the touchpad while i type", "on"),
            ("don't turn the touchpad off while typing", "off"),
            ("stop disabling the touchpad while typing", "off"),
        ] {
            for model in ["on", "off"] {
                let set = |to: &str| Action::Set {
                    key: WHILE_TYPING.into(),
                    to: to.into(),
                };
                assert_eq!(fit(text, vec![set(model)], &omarchy("4.6")).unwrap(), [set(to)], "{text}");
            }
        }
        assert_eq!(touchpad_stops("let me use the touchpad while typing"), None);
    }

    #[test]
    fn the_dock_does_what_the_request_says_on_both_releases() {
        for (typed, model, new, old) in [
            ("always show the dock", "off", "always", "off"),
            ("keep the dock visible all the time", "off", "always", "off"),
            ("stop hiding the dock", "off", "always", "off"),
            ("never hide the dock", "off", "always", "off"),
            ("turn off dock autohide", "off", "always", "off"),
            ("show the dock", "off", "always", "off"),
            ("hide the dock", "on", "hidden", "on"),
            ("auto hide the dock", "on", "hidden", "on"),
            ("the dock should hide itself", "on", "hidden", "on"),
            ("turn on dock autohide", "on", "hidden", "on"),
            ("turn on the dock", "off", "first-app", "off"),
            ("turn off the dock", "off", "off", ""),
            ("disable the dock", "off", "off", ""),
            ("get rid of the dock", "on", "off", ""),
            ("put the dock on the left and turn it off", "off", "off", ""),
            ("move the dock to the left and hide it", "on", "hidden", "on"),
            ("show the dock and turn it off later", "off", "always", "off"),
            // The "not" is about when, and the hiding stays.
            ("hide the dock when not in use", "on", "hidden", "on"),
            ("auto hide the dock if no window is open", "on", "hidden", "on"),
            ("hide the dock unless i don't have a window open", "on", "hidden", "on"),
            ("don't hide the dock when a window is open", "off", "always", "off"),
            ("turn off the dock while i'm in a game", "off", "off", ""),
            ("set the dock to auto hide when it's not in use", "on", "hidden", "on"),
            ("make the dock hide when i'm not using it", "on", "hidden", "on"),
            ("when i'm not using it hide the dock", "on", "hidden", "on"),
            ("from now on when a window is open hide the dock", "on", "hidden", "on"),
            ("i don't like it when the dock hides", "off", "always", "off"),
            // And here it is about the hiding, a few words away from it.
            ("if possible don't ever hide the dock", "off", "always", "off"),
            ("if possible do not automatically hide the dock", "off", "always", "off"),
            ("when i'm working i don't want to hide the dock", "off", "always", "off"),
            ("when i'm not working i don't want you to hide the dock", "off", "always", "off"),
            ("when the dock is not in use hide it", "on", "hidden", "on"),
            ("i don't need the dock so hide it", "off", "hidden", "on"),
            // What tells that it hides, or asks to end that, stays whole.
            ("make it so you don't automatically hide the dock", "on", "always", "off"),
            ("i'm on a big screen so i don't need to hide the dock", "on", "always", "off"),
            ("it would be nice if you do not always hide the dock", "on", "always", "off"),
            ("the dock hides when i open a window please stop that", "on", "always", "off"),
            ("you hide the dock when i'm working please don't", "on", "always", "off"),
            ("hiding the dock when i'm working is not what i want", "on", "always", "off"),
            ("when i'm working turn off auto hide for the dock", "on", "always", "off"),
            ("if you don't mind turn off auto hide for the dock", "on", "always", "off"),
            ("when i'm working turn off hiding the dock", "on", "always", "off"),
            ("keep the dock from hiding when i'm not working", "on", "always", "off"),
            ("the dock shouldn't hide when i'm not working", "on", "always", "off"),
            ("if it is don't let it hide the dock", "on", "always", "off"),
            ("when the lights are off the dock shouldn't hide", "on", "always", "off"),
            ("when i'm working it's not ok to hide the dock", "on", "always", "off"),
            // "On" says where, and nothing is turned on.
            ("keep the dock on screen", "off", "always", "off"),
            ("keep the dock on screen and don't hide it", "on", "always", "off"),
            ("keep the dock on my screen even when i open a window", "off", "always", "off"),
            ("keep the dock on screen when i'm not in a game", "off", "always", "off"),
            ("always show the dock on every monitor", "off", "always", "off"),
            ("show the dock on this monitor", "off", "always", "off"),
            ("hide the dock on this monitor", "on", "hidden", "on"),
            // These say when, and that is how Omarchy ships it.
            ("show the dock only on startup", "off", "first-app", "off"),
            ("show the dock only on login", "off", "first-app", "off"),
            ("keep the dock on only until the first window opens", "off", "first-app", "off"),
            ("show the dock on screen only until the first window opens", "off", "first-app", "off"),
            ("keep the dock on screen on startup", "off", "first-app", "off"),
            ("show the dock on the login screen", "off", "first-app", "off"),
            ("keep the dock on while i work", "off", "first-app", "off"),
            ("only show the dock when no window is open", "off", "off", ""),
            ("dock on", "off", "first-app", "off"),
            ("dock on please", "off", "first-app", "off"),
            ("turn the dock back on", "off", "first-app", "off"),
            ("turn the dock on on this monitor", "off", "first-app", "off"),
            ("i want the dock on again", "off", "first-app", "off"),
            // The other part is about something else.
            ("dock on the left, bar at the top, hide the dock", "on", "hidden", "on"),
            ("turn off bluetooth and show the dock", "off", "always", "off"),
        ] {
            let action = cmd(&format!("dock autohide {model}"));
            assert_eq!(
                fit(typed, vec![action.clone()], &omarchy("4.6")).unwrap(),
                [cmd(&format!("dock visibility {new}"))],
                "{typed}"
            );
            match fit(typed, vec![action], &omarchy("4.5")) {
                Ok(got) => assert_eq!(got, [cmd(&format!("dock autohide {old}"))], "{typed}"),
                Err(why) => assert!(old.is_empty() && why.contains("hide the dock"), "{typed}: {why}"),
            }
        }
    }

    #[test]
    fn mute_means_mute_and_unmute_means_unmute() {
        let (mic, speakers) = (cmd("audio input mute"), cmd("audio output volume mute-toggle"));
        for (typed, action, wanted) in [
            ("mute the microphone", &mic, "audio input muted on"),
            ("mute my mic", &mic, "audio input muted on"),
            ("my mic should be muted", &mic, "audio input muted on"),
            ("silence my microphone", &mic, "audio input muted on"),
            ("turn off the mic", &mic, "audio input muted on"),
            ("unmute my mic", &mic, "audio input muted off"),
            ("turn my mic on", &mic, "audio input muted off"),
            ("toggle my mic", &mic, "audio input mute"),
            ("my mic is muted", &mic, "audio input mute"),
            ("stop muting my mic", &mic, "audio input mute"),
            ("mute", &speakers, "audio output muted on"),
            ("Unmute!", &speakers, "audio output muted off"),
            ("silence the speakers", &speakers, "audio output muted on"),
            ("turn the sound off", &speakers, "audio output muted on"),
            ("turn the sound back on", &speakers, "audio output muted off"),
            ("toggle mute", &speakers, "audio output volume mute-toggle"),
            ("mute and turn on the night light", &speakers, "audio output muted on"),
            ("mute the mic and unmute the speakers", &mic, "audio input muted on"),
            ("mute the mic and unmute the speakers", &speakers, "audio output muted off"),
            ("mute and then unmute", &speakers, "audio output volume mute-toggle"),
            ("mute the mic when i'm not talking", &mic, "audio input muted on"),
            ("from now on when i'm not talking mute the mic", &mic, "audio input muted on"),
            ("only when i talk unmute the mic", &mic, "audio input muted off"),
            ("i don't like it when the sound is muted", &speakers, "audio output volume mute-toggle"),
        ] {
            assert_eq!(fit(typed, vec![action.clone()], &omarchy("4.6")).unwrap(), [cmd(wanted)], "{typed}");
        }
        // A key keeps the plain command, which works both ways.
        let key = Action::Bind {
            keys: "SUPER + M".into(),
            label: "Mute".into(),
            target: crate::action::BindTarget::Run(words(&["audio", "input", "mute"])),
        };
        assert_eq!(fit("bind super+m to mute the mic", vec![key.clone()], &omarchy("4.6")).unwrap(), [key]);
    }
}

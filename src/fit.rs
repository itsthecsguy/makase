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
use crate::switch::{has, names, plain, turned, what_to_do, Switch, NOT};
use crate::system::words;

/// How words of a request want the dock, in the words of Omarchy 4.6. `None`
/// when they do not say.
fn dock_way(part: &[String]) -> Option<&'static str> {
    let hiding = part
        .iter()
        .any(|word| word.starts_with("hid") || word.starts_with("autohid") || word.starts_with("auto-hid"));
    if hiding {
        let stays = has(part, NOT) || turned(part, "off") || has(part, &["off"]);
        return Some(if stays { "always" } else { "hidden" });
    }
    // "Dock on", and not "the dock on this monitor".
    let ends_on = part
        .iter()
        .rfind(|word| !["please", "now", "again"].contains(&word.as_str()))
        .is_some_and(|word| word == "on");
    if has(part, NOT) || turned(part, "off") || has(part, &["off", "remove", "kill", "close", "rid"]) {
        Some("off")
    } else if turned(part, "on") || has(part, &["enable"]) || ends_on {
        // How Omarchy ships it.
        Some("first-app")
    } else {
        None
    }
}

/// What the request says to do with the dock. See `what_to_do`.
fn dock(text: &str) -> (Vec<String>, bool) {
    let said = parts(text);
    let about: Vec<Vec<String>> = said.iter().map(|part| plain(part)).filter(|part| has(part, &["dock"])).collect();
    // "Dock on the left, and hide the dock" says where it goes first.
    let side = |part: &Vec<String>| has(part, &["left", "right", "top", "bottom"]);
    let part = about.iter().find(|part| !side(part)).or(about.first()).cloned().unwrap_or_else(|| plain(text));
    let says = |words: &[String]| names(words, &["dock"]) && (dock_way(words).is_some() || has(words, &["show", "keep"]));
    what_to_do(part, &says)
}

/// Whether the plan may have it the wrong way around, for a "not" in the
/// request that could be about when to do it as well as about doing it.
pub fn is_unclear(text: &str, action: &Action) -> bool {
    let Action::Cmd { argv } = action else { return false };
    argv.starts_with(&words(&["dock", "autohide"])) && !dock(text).1 || Switch::ALL.iter().any(|switch| switch.toggle() == *argv && switch.is_unclear(text))
}

/// `actions` for this desktop. An error is a sentence for the user.
pub fn fit(text: &str, actions: Vec<Action>, catalog: &Catalog) -> Result<Vec<Action>, String> {
    let fitted = |action: Action| -> Result<Action, String> {
        let Action::Cmd { argv } = &action else { return Ok(action) };
        let switch = Switch::ALL.iter().find(|switch| switch.toggle() == *argv);
        if let Some(argv) = switch.and_then(|switch| switch.wanted(text).map(|on| switch.spelled(on))) {
            return Ok(Action::Cmd { argv });
        }
        let [first, second, value] = argv.as_slice() else { return Ok(action) };
        if first != "dock" || second != "autohide" {
            return Ok(action);
        }
        let hides = value == "on";
        let way = dock_way(&dock(text).0).unwrap_or(if hides { "hidden" } else { "always" });
        // The newer Omarchy has all four. The one before it hides or shows.
        if catalog.renamed(argv).is_some() {
            return Ok(Action::Cmd {
                argv: words(&["dock", "visibility", way]),
            });
        }
        match way {
            "off" => Err("This Omarchy cannot turn the dock off. It can keep it out of sight until you point at the edge. For that, type: hide the dock".into()),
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
            // The "not" is about when, and the hiding stays.
            ("hide the dock when not in use", "on", "hidden", "on"),
            ("auto hide the dock if no window is open", "on", "hidden", "on"),
            ("hide the dock unless i don't have a window open", "on", "hidden", "on"),
            ("don't hide the dock when a window is open", "off", "always", "off"),
            ("turn off the dock while i'm in a game", "off", "off", ""),
            ("when i'm not using it hide the dock", "on", "hidden", "on"),
            ("from now on when a window is open hide the dock", "on", "hidden", "on"),
            ("i don't like it when the dock hides", "off", "always", "off"),
            // And here it is about the hiding, a few words away from it.
            ("if possible don't ever hide the dock", "off", "always", "off"),
            ("when i'm working i don't want to hide the dock", "off", "always", "off"),
            ("when i'm not working i don't want you to hide the dock", "off", "always", "off"),
            ("when the dock is not in use hide it", "on", "hidden", "on"),
            // "On" says where, and nothing is turned on.
            ("keep the dock on screen", "off", "always", "off"),
            ("always show the dock on every monitor", "off", "always", "off"),
            ("show the dock on this monitor", "off", "always", "off"),
            ("hide the dock on this monitor", "on", "hidden", "on"),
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
    fn a_not_that_cannot_be_placed_is_a_doubt_and_never_the_other_way() {
        let (dock, bar) = (cmd("dock autohide on"), cmd("toggle bar"));
        for (typed, action, wanted, unclear) in [
            ("it is late so don't make it hide the dock", &dock, "always", true),
            ("if it is don't let it hide the dock", &dock, "always", true),
            ("when i'm working don't automatically hide the dock", &dock, "always", true),
            ("when i'm working i don't want the dock to hide", &dock, "always", true),
            ("when my laptop is not plugged in hide the dock", &dock, "always", true),
            ("i'm not working so hide the bar", &bar, "shown", true),
            ("when i'm working it's not ok to hide the bar", &bar, "shown", true),
            ("if possible don't ever hide the dock", &dock, "always", false),
            ("if i'm not in a game never hide the bar", &bar, "shown", false),
            ("when not in use hide the bar", &bar, "hidden", false),
            ("if you don't mind hide the dock", &dock, "hidden", false),
            ("don't hide the bar when i'm not in a game", &bar, "shown", false),
            ("i don't like it when the bar hides", &bar, "shown", false),
            ("if possible stop hiding the dock", &dock, "always", false),
            ("when i show a video it's not ok to hide the bar", &bar, "bar", true),
        ] {
            let line = ["dock visibility", "toggle bar", "toggle"].map(|start| cmd(&format!("{start} {wanted}")));
            let got = fit(typed, vec![action.clone()], &omarchy("4.6")).unwrap();
            assert!(line.contains(&got[0]), "{typed}: {got:?}");
            assert_eq!(is_unclear(typed, action), unclear, "{typed}");
        }
        // The "not" is part of the name.
        let dnd = cmd("toggle notification silencing");
        assert!(!is_unclear("when i'm working do not disturb me", &dnd));
        assert!(!is_unclear("when i'm not home lock and hide the bar", &bar));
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

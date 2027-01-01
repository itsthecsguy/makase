//! The music player.
//!
//! Omarchy's shell knows which player counts and says what is on. It answers
//! `ok` also when a player did nothing, so every change is looked at after it.
//! With two players it is not always the same one that answers, so the way back
//! names the player, and asks it on the bus.

use crate::cards::Owner;
use crate::deed::{Deed, Done, Planned, Told};
use crate::hypr::WindowId;
use crate::journal::Back;
use crate::system::{is_hidden, wait, words, Paths, System};
use serde_json::{json, Value};
use std::time::Duration;

const NOTHING: &str = "Nothing is playing.";
const SECOND: i64 = 1_000_000;
/// The longest jump, in seconds.
const MOST: i64 = 600;
/// Further back than any film is long, for a player that does not say where it is.
const DAY: i64 = 24 * 60 * 60;

/// How long a player gets to do what it was told.
const SOON: Duration = Duration::from_millis(200);
/// The next song may have to come from the net first.
const LATER: Duration = Duration::from_millis(500);

/// What the shell says is on.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Now {
    playing: bool,
    /// What the player calls itself, such as `Spotify`.
    player: String,
    title: String,
    artist: String,
    has_next: bool,
    has_previous: bool,
}

impl Now {
    /// `Spotify: Song by Artist`.
    fn shown(&self) -> String {
        match self.song() {
            Some(song) if self.player.is_empty() => song,
            Some(song) => format!("{}: {song}", self.player),
            None => self.named().into(),
        }
    }

    fn song(&self) -> Option<String> {
        match (self.title.is_empty(), self.artist.is_empty()) {
            (true, _) => None,
            (false, true) => Some(self.title.clone()),
            (false, false) => Some(format!("{} by {}", self.title, self.artist)),
        }
    }

    fn named(&self) -> &str {
        if self.player.is_empty() {
            "The player"
        } else {
            &self.player
        }
    }
}

/// What a card of this module does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Task {
    /// Whether it should play.
    Play(bool),
    /// The song after this one, or the one before.
    Skip { next: bool },
    /// This far on, or back if below 0.
    Seek { seconds: i64 },
    /// Back to where this one starts.
    Restart,
}

fn task(deed: &Deed) -> Result<Task, String> {
    let seconds = || {
        let seconds = deed.with.first().and_then(|n| n.parse().ok()).filter(|n| (1..=MOST).contains(n));
        seconds.ok_or(format!("That takes a number of seconds from 1 to {MOST}."))
    };
    Ok(match deed.card.id {
        "media.pause" => Task::Play(false),
        "media.play" => Task::Play(true),
        "media.next" => Task::Skip { next: true },
        "media.prev" => Task::Skip { next: false },
        "media.ahead" => Task::Seek { seconds: seconds()? },
        "media.back" => Task::Seek { seconds: -seconds()? },
        "media.start" => Task::Restart,
        id => return Err(format!("`{id}` is nothing for the music player")),
    })
}

pub fn plan(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Planned, String> {
    let task = task(deed)?;
    let mut planned = Planned {
        says: deed.with.to_vec(),
        detail: match task {
            Task::Play(_) | Task::Skip { .. } => format!("omarchy-shell media {}", verb(task)),
            Task::Seek { .. } | Task::Restart => String::new(),
        },
        ..Planned::default()
    };
    let Some(now) = status(sys)? else {
        return Ok(Planned {
            already: Some(NOTHING.into()),
            ..planned
        });
    };
    planned.about = Some(now.shown());
    planned.already = match task {
        Task::Play(play) if play == now.playing => Some(format!("The music is {} already.", if play { "playing" } else { "paused" })),
        Task::Skip { next: true } if !now.has_next => Some(format!("{} has no next song.", now.named())),
        Task::Skip { next: false } if !now.has_previous => Some(format!("{} has no song before this one.", now.named())),
        Task::Play(_) | Task::Skip { .. } => None,
        Task::Seek { .. } | Task::Restart => match player(&now, sys)?.filter(|name| of_player(name, "CanSeek", sys) != Some(json!(false))) {
            Some(name) => {
                planned.detail = format!("busctl {}", seek_words(&name, by(task, &name, sys)).join(" "));
                None
            }
            None => Some(format!("{} cannot jump within a song.", now.named())),
        },
    };
    Ok(planned)
}

pub fn way_back(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Back, String> {
    Ok(match task(deed)? {
        Task::Play(play) => turned_back(play, &those(!play, sys)?),
        Task::Skip { next } => Back::Nothing {
            says: format!("Undo does not go back to a song. Ask for the {} song.", if next { "previous" } else { "next" }),
        },
        Task::Seek { .. } | Task::Restart => {
            let name = status(sys)?.map(|now| player(&now, sys)).transpose()?.flatten();
            let at = name.and_then(|name| Some(json!({ "position": position(&name, sys)?, "song": song(&name, sys), "player": name })));
            at.map_or(Back::None, |at| deed_back("position", at))
        }
    })
}

pub fn run(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Done, String> {
    let task = task(deed)?;
    let before = status(sys)?.ok_or(NOTHING)?;
    match task {
        Task::Play(play) => set_playing(play, &before, sys),
        Task::Skip { .. } => {
            tell_shell(task, sys)?;
            let moved = wait(LATER, || {
                Ok(status(sys)?.is_none_or(|now| (&now.title, &now.artist, &now.player) != (&before.title, &before.artist, &before.player)))
            })?;
            Ok(Done {
                note: (!moved).then(|| "The same song is still on.".into()),
                ..Done::default()
            })
        }
        Task::Seek { .. } | Task::Restart => {
            let name = player(&before, sys)?.ok_or(NOTHING)?;
            seek(&name, by(task, &name, sys), sys)?;
            Ok(Done::default())
        }
    }
}

/// What `back` can take back.
pub fn knows(what: &str) -> bool {
    matches!(what, "play" | "pause" | "position")
}

pub fn back(what: &str, _on: Option<&WindowId>, was: &Value, sys: &dyn System, _paths: &Paths) -> Result<(), String> {
    match what {
        "play" | "pause" => {
            let (play, method) = if what == "play" { (true, "Play") } else { (false, "Pause") };
            let names: Vec<&str> = was["players"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|name| is_player(name))
                .collect();
            for name in &names {
                if is_playing(name, sys).ok_or("The player is closed.")? != play {
                    on_bus(&words(&["--user", "call", name, PATH, PLAYER, method]), sys)?;
                }
            }
            let all = || Ok(names.iter().all(|name| is_playing(name, sys) == Some(play)));
            if names.is_empty() || !wait(SOON, all)? {
                return Err(format!("The player did not {what}."));
            }
            Ok(())
        }
        "position" => {
            let name = was["player"].as_str().filter(|name| is_player(name)).ok_or("There is no player to go back to.")?;
            let to = was["position"].as_i64().ok_or("The place in the song is not known.")?;
            let now = position(name, sys).ok_or("The player is closed.")?;
            if song(name, sys) != was["song"] {
                return Err("Another song is on now, so the old place is gone.".into());
            }
            on_bus(&seek_words(name, to - now), sys)?;
            let there = || Ok(position(name, sys).is_some_and(|at| (at - to).abs() <= 2 * SECOND));
            if wait(SOON, there)? {
                Ok(())
            } else {
                Err("The player did not go back.".into())
            }
        }
        _ => Err("that is not something the music player can take back".into()),
    }
}

pub fn tell(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Told, String> {
    if deed.card.id != "media.what" {
        return Err(format!("`{}` is no question about the music", deed.card.id));
    }
    let text = match status(sys)? {
        None => NOTHING.into(),
        Some(now) => match (now.song(), now.playing) {
            (Some(song), true) => format!("This is {song}."),
            (Some(song), false) => format!("This is {song}. It is paused."),
            (None, playing) => format!("{} is {} and does not say what it is.", now.named(), if playing { "playing" } else { "paused" }),
        },
    };
    Ok(Told { text, secret: false })
}

/// Pauses or plays. Of several players the shell takes one, so the way back is
/// known for sure only now.
fn set_playing(play: bool, before: &Now, sys: &dyn System) -> Result<Done, String> {
    if before.playing == play {
        return Ok(Done {
            back: Some(Back::None),
            ..Done::default()
        });
    }
    let could = those(!play, sys)?;
    tell_shell(Task::Play(play), sys)?;
    let changed = wait(SOON, || Ok(status(sys)?.is_none_or(|now| now.playing == play || now.player != before.player)))?;
    let turned: Vec<String> = could.into_iter().filter(|name| is_playing(name, sys) == Some(play)).collect();
    if !changed && turned.is_empty() {
        return Err(format!("{} did not {}.", before.named(), if play { "play" } else { "pause" }));
    }
    Ok(Done {
        note: status(sys)?.filter(|now| !play && now.playing).map(|now| format!("{} is still playing.", now.named())),
        back: (!turned.is_empty()).then(|| turned_back(play, &turned)),
        ..Done::default()
    })
}

/// The way back from playing, or from a pause, for these players.
fn turned_back(play: bool, players: &[String]) -> Back {
    if players.is_empty() {
        return Back::None;
    }
    deed_back(if play { "pause" } else { "play" }, json!({ "players": players }))
}

fn deed_back(what: &str, was: Value) -> Back {
    Back::Deed {
        owner: Owner::Media.name().into(),
        what: what.into(),
        on: None,
        was,
    }
}

fn verb(task: Task) -> &'static str {
    match task {
        Task::Play(true) => "play",
        Task::Play(false) => "pause",
        Task::Skip { next: true } => "next",
        Task::Skip { next: false } => "previous",
        Task::Seek { .. } | Task::Restart => "seek",
    }
}

/// How far to jump, in millionths of a second. A film may have run for longer
/// than the longest jump, so the way to its start is as far as it is.
fn by(task: Task, name: &str, sys: &dyn System) -> i64 {
    match task {
        Task::Seek { seconds } => seconds * SECOND,
        Task::Restart => -position(name, sys).filter(|at| *at > 0).unwrap_or(DAY * SECOND),
        Task::Play(_) | Task::Skip { .. } => 0,
    }
}

fn tell_shell(task: Task, sys: &dyn System) -> Result<(), String> {
    let out = sys
        .run("omarchy-shell", &words(&["media", verb(task)]))
        .map_err(|why| format!("Omarchy's shell did not answer: {why}"))?;
    match out.stdout.trim() {
        _ if !out.ok => Err("Omarchy's shell did not answer.".into()),
        "unhandled" => Err("The player did not take it.".into()),
        _ => Ok(()),
    }
}

/// What is on. `None` without a player.
fn status(sys: &dyn System) -> Result<Option<Now>, String> {
    let out = sys.ask("omarchy-shell", &words(&["media", "status"])).ok().filter(|out| out.ok);
    let said: Value = out
        .and_then(|out| serde_json::from_str(&out.stdout).ok())
        .ok_or("Omarchy's shell did not say what is playing.")?;
    let text = |key: &str| clean(said[key].as_str().unwrap_or_default());
    Ok((said["hasPlayer"] == true).then(|| Now {
        playing: said["playing"] == true,
        player: text("identity"),
        title: text("title"),
        artist: text("artist"),
        has_next: said["canGoNext"] != false,
        has_previous: said["canGoPrevious"] != false,
    }))
}

/// The longest name or title that is shown, in letters.
const LONGEST: usize = 80;

/// A web page or a file may have written this. It is cut, and letters that
/// nobody sees or that turn the text around are left out.
pub fn clean(text: &str) -> String {
    text.trim().chars().filter(|c| !is_hidden(*c)).take(LONGEST).collect()
}

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

/// A name may come from the journal, so it is checked before it goes into a command.
fn is_player(name: &str) -> bool {
    // This one only passes calls on to another player.
    let rest = name.strip_prefix(PREFIX).unwrap_or_default();
    !rest.is_empty() && !rest.starts_with("playerctld") && rest.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

/// The players on the bus.
fn players(sys: &dyn System) -> Result<Vec<String>, String> {
    let out = on_bus(&words(&["--user", "--list"]), sys)?;
    let name = |line: &str| {
        let mut columns = line.split_whitespace();
        let (name, process) = (columns.next()?, columns.next()?);
        // Without a process it is not running and would be started by a call.
        (is_player(name) && process != "-").then(|| name.to_string())
    };
    Ok(out.lines().filter_map(name).collect())
}

/// The player that the shell means.
fn player(now: &Now, sys: &dyn System) -> Result<Option<String>, String> {
    let all = players(sys)?;
    if all.len() < 2 {
        return Ok(all.into_iter().next());
    }
    let same = |name: &String| of(name, "org.mpris.MediaPlayer2", "Identity", sys).is_some_and(|said| said.as_str().map(clean).as_deref() == Some(now.player.as_str()));
    let plays = |name: &&String| is_playing(name, sys) == Some(now.playing);
    let same: Vec<String> = all.iter().filter(|name| same(name)).cloned().collect();
    let found = same.iter().find(plays).or(same.first()).or_else(|| all.iter().find(plays)).or(all.first());
    Ok(found.cloned())
}

/// The players that play, or those that do not.
fn those(playing: bool, sys: &dyn System) -> Result<Vec<String>, String> {
    Ok(players(sys)?.into_iter().filter(|name| is_playing(name, sys) == Some(playing)).collect())
}

fn is_playing(name: &str, sys: &dyn System) -> Option<bool> {
    Some(of_player(name, "PlaybackStatus", sys)?.as_str()? == "Playing")
}

/// In millionths of a second.
fn position(name: &str, sys: &dyn System) -> Option<i64> {
    of_player(name, "Position", sys)?.as_i64()
}

/// Something that is the same as long as the song is.
fn song(name: &str, sys: &dyn System) -> Value {
    let about = of_player(name, "Metadata", sys).unwrap_or_default();
    json!([about["mpris:trackid"]["data"], about["xesam:title"]["data"]])
}

fn of_player(name: &str, property: &str, sys: &dyn System) -> Option<Value> {
    of(name, PLAYER, property, sys)
}

/// A property, without its type. `None` when the player is gone or has none.
fn of(name: &str, interface: &str, property: &str, sys: &dyn System) -> Option<Value> {
    let said = on_bus(&words(&["--user", "--json=short", "get-property", name, PATH, interface, property]), sys).ok()?;
    Some(serde_json::from_str::<Value>(&said).ok()?["data"].take())
}

fn on_bus(args: &[String], sys: &dyn System) -> Result<String, String> {
    match sys.ask("busctl", args) {
        Ok(out) if out.ok => Ok(out.stdout),
        _ => Err("The player did not answer.".into()),
    }
}

/// Without the two dashes busctl takes a number below 0 for an option.
fn seek_words(name: &str, by: i64) -> Vec<String> {
    words(&["--user", "call", "--", name, PATH, PLAYER, "Seek", "x", &by.to_string()])
}

/// Jumps, and looks whether the player did.
fn seek(name: &str, by: i64, sys: &dyn System) -> Result<(), String> {
    let (before, on) = (position(name, sys), song(name, sys));
    on_bus(&seek_words(name, by), sys)?;
    // Not every player says where it is.
    let Some(before) = before else { return Ok(()) };
    let moved = || {
        let now = position(name, sys).unwrap_or(before);
        Ok(match by > 0 {
            // At the end of a song there may be less left than asked for. While
            // this waits, the song goes on by a fifth of a second.
            true => now - before >= SECOND.min(by / 2) || song(name, sys) != on,
            false => now < before || before < SECOND,
        })
    };
    if wait(SOON, moved)? {
        Ok(())
    } else {
        Err("The player did not jump.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::temp_paths;
    use crate::system::Output;
    use std::cell::RefCell;

    #[derive(Debug, Clone)]
    struct Player {
        name: &'static str,
        playing: bool,
        song: i64,
        at: i64,
        /// It says `ok` and does nothing.
        stuck: bool,
        can_seek: bool,
    }

    const fn player(name: &'static str, playing: bool) -> Player {
        Player {
            name,
            playing,
            song: 3,
            at: 60 * SECOND,
            stuck: false,
            can_seek: true,
        }
    }

    /// Players on a bus, and a shell that talks to them as Omarchy's does: to
    /// the first that plays, or else to the first.
    struct Desk {
        players: RefCell<Vec<Player>>,
        calls: RefCell<Vec<String>>,
    }

    impl Desk {
        fn with(players: &[Player]) -> Desk {
            Desk {
                players: RefCell::new(players.to_vec()),
                calls: RefCell::default(),
            }
        }

        fn change(&self, at: usize, method: &str, by: i64) {
            let player = &mut self.players.borrow_mut()[at];
            match method {
                _ if player.stuck => {}
                "Play" | "play" => player.playing = true,
                "Pause" | "pause" => player.playing = false,
                "next" => (player.song, player.at) = (player.song + 1, 0),
                "previous" => (player.song, player.at) = (player.song - 1, 0),
                "Seek" => player.at = (player.at + by).max(0),
                other => panic!("{other}"),
            }
        }

        fn shell(&self, asked: &str) -> String {
            let players = self.players.borrow().clone();
            let Some(at) = players.iter().position(|player| player.playing).or((!players.is_empty()).then_some(0)) else {
                return if asked == "status" {
                    r#"{"hasPlayer":false,"playing":false}"#.into()
                } else {
                    "unhandled\n".into()
                };
            };
            if asked != "status" {
                self.change(at, asked, 0);
                return "ok\n".into();
            }
            let (player, song) = (&players[at], players[at].song);
            json!({
                "hasPlayer": true, "playing": player.playing, "identity": player.name.to_uppercase(), "title": format!("Song {song}"),
                "artist": "Artist", "canGoNext": song < 9, "canGoPrevious": song > 1,
            })
            .to_string()
        }

        fn bus(&self, args: &[&str]) -> Option<String> {
            let players = self.players.borrow().clone();
            let at = |name: &str| players.iter().position(|player| name == format!("{PREFIX}{}", player.name));
            Some(match args {
                ["--user", "--list"] => {
                    let line = |player: &Player| format!("{PREFIX}{} 812 python3 omarchy :1.52 user@1000.service - -\n", player.name);
                    let rest = "org.freedesktop.Notifications 700 quickshell omarchy :1.9 user@1000.service - -\norg.mpris.MediaPlayer2.asleep - - - (activatable) - - -\norg.mpris.MediaPlayer2.playerctld 9 playerctld omarchy :1.8 user@1000.service - -\n";
                    format!(
                        "NAME PID PROCESS USER CONNECTION UNIT SESSION DESCRIPTION\n{rest}{}",
                        players.iter().map(line).collect::<String>()
                    )
                }
                ["--user", "--json=short", "get-property", name, PATH, _, property] => {
                    let player = &players[at(name)?];
                    let data = match *property {
                        "PlaybackStatus" => json!(if player.playing { "Playing" } else { "Paused" }),
                        "Identity" => json!(player.name.to_uppercase()),
                        "Position" => json!(player.at),
                        "CanSeek" => json!(player.can_seek),
                        "Metadata" => json!({ "mpris:trackid": { "type": "o", "data": format!("/song/{}", player.song) } }),
                        other => panic!("{other}"),
                    };
                    json!({ "type": "?", "data": data }).to_string()
                }
                ["--user", "call", "--", name, PATH, PLAYER, method, rest @ ..] | ["--user", "call", name, PATH, PLAYER, method, rest @ ..] => {
                    if args[2] != "--" && args.iter().any(|word| word.starts_with("-") && !word.starts_with("--")) {
                        return None; // busctl: unrecognized option '-1'
                    }
                    self.change(at(name)?, method, rest.get(1).map_or(0, |by| by.parse().unwrap()));
                    String::new()
                }
                other => panic!("{other:?}"),
            })
        }

        fn ran(&self, line: &str) -> bool {
            self.calls.borrow().iter().any(|call| call == line)
        }

        fn playing(&self) -> Vec<bool> {
            self.players.borrow().iter().map(|player| player.playing).collect()
        }

        fn plan(&self, card: &str, with: &[String]) -> Planned {
            plan(&Deed::of(card, with, None).unwrap(), self, &temp_paths()).unwrap()
        }

        fn already(&self, card: &str, with: &[String]) -> String {
            self.plan(card, with).already.expect("there is something to do")
        }

        /// Runs it as `apply` does, and gives the way back.
        fn apply(&self, card: &str, with: &[String]) -> Result<(Done, Back), String> {
            let deed = Deed::of(card, with, None).unwrap();
            assert_eq!(self.plan(card, with).already, None);
            let way = way_back(&deed, self, &temp_paths())?;
            let done = run(&deed, self, &temp_paths())?;
            let way = done.back.clone().unwrap_or(way);
            Ok((done, way))
        }

        fn undo(&self, way: Back) -> Result<(), String> {
            let Back::Deed { owner, what, on, was } = way else { panic!("{way:?}") };
            assert_eq!(owner, "media");
            back(&what, on.as_ref(), &was, self, &temp_paths())
        }
    }

    impl System for Desk {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<Output> {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            self.calls.borrow_mut().push(format!("{program} {}", args.join(" ")));
            let said = match (program, args.as_slice()) {
                ("omarchy-shell", ["media", asked]) => Some(self.shell(asked)),
                ("busctl", args) => self.bus(args),
                other => panic!("{other:?}"),
            };
            Ok(Output {
                ok: said.is_some(),
                stdout: said.unwrap_or_default(),
                ..Output::default()
            })
        }
    }

    #[test]
    fn music_is_paused_and_plays_on() {
        let desk = Desk::with(&[player("spotify", true)]);
        let planned = desk.plan("media.pause", &[]);
        assert_eq!(
            (planned.detail.as_str(), planned.about.as_deref()),
            ("omarchy-shell media pause", Some("SPOTIFY: Song 3 by Artist"))
        );
        let (done, way) = desk.apply("media.pause", &[]).unwrap();
        assert_eq!((desk.playing(), done.note), (vec![false], None));
        assert_eq!(desk.already("media.pause", &[]), "The music is paused already.");
        desk.undo(way).unwrap();
        assert_eq!(desk.playing(), [true]);

        assert_eq!(desk.already("media.play", &[]), "The music is playing already.");
        desk.change(0, "Pause", 0);
        let (_, way) = desk.apply("media.play", &[]).unwrap();
        assert_eq!(desk.playing(), [true]);
        desk.undo(way).unwrap();
        assert_eq!(desk.playing(), [false]);
    }

    #[test]
    fn without_a_player_nothing_is_playing() {
        let desk = Desk::with(&[]);
        let ten = words(&["10"]);
        for (card, with) in [
            ("media.pause", &[][..]),
            ("media.play", &[]),
            ("media.next", &[]),
            ("media.prev", &[]),
            ("media.ahead", &ten),
            ("media.back", &ten),
            ("media.start", &[]),
        ] {
            assert_eq!(desk.already(card, with), NOTHING);
            assert_eq!(run(&Deed::of(card, with, None).unwrap(), &desk, &temp_paths()).unwrap_err(), NOTHING);
        }
        assert!(!desk.ran("omarchy-shell media pause"));
        let card = crate::cards::find("media.what").unwrap();
        let what = Deed { card, with: &[], on: None };
        assert_eq!(tell(&what, &desk, &temp_paths()).unwrap().text, NOTHING);
    }

    #[test]
    fn a_player_that_says_ok_and_does_nothing_is_an_error() {
        let stuck = |playing| {
            Desk::with(&[Player {
                stuck: true,
                ..player("spotify", playing)
            }])
        };
        let ten = words(&["10"]);
        assert_eq!(stuck(true).apply("media.pause", &[]).unwrap_err(), "SPOTIFY did not pause.");
        assert_eq!(stuck(false).apply("media.play", &[]).unwrap_err(), "SPOTIFY did not play.");
        assert_eq!(stuck(true).apply("media.ahead", &ten).unwrap_err(), "The player did not jump.");
        assert_eq!(stuck(true).apply("media.back", &ten).unwrap_err(), "The player did not jump.");
        // The next song may still be on its way.
        for card in ["media.next", "media.prev"] {
            assert_eq!(stuck(true).apply(card, &[]).unwrap().0.note.as_deref(), Some("The same song is still on."));
        }
        let way = deed_back("pause", json!({ "players": ["org.mpris.MediaPlayer2.spotify"] }));
        assert_eq!(stuck(true).undo(way).unwrap_err(), "The player did not pause.");
    }

    #[test]
    fn of_two_players_only_the_one_that_changed_goes_back() {
        let desk = Desk::with(&[player("spotify", true), player("firefox.instance_1_22", true), player("mpv", false)]);
        let (done, way) = desk.apply("media.pause", &[]).unwrap();
        assert_eq!(desk.playing(), [false, true, false]);
        assert_eq!(done.note.as_deref(), Some("FIREFOX.INSTANCE_1_22 is still playing."));
        // The user stops the other one by hand, and undo leaves it alone.
        desk.change(1, "Pause", 0);
        desk.undo(way).unwrap();
        assert_eq!(desk.playing(), [true, false, false]);
        assert!(!desk.ran("busctl --user call org.mpris.MediaPlayer2.mpv /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player Play"));
    }

    #[test]
    fn songs_are_skipped_and_nothing_takes_that_back() {
        let desk = Desk::with(&[player("spotify", true)]);
        let (done, way) = desk.apply("media.next", &[]).unwrap();
        assert_eq!((desk.players.borrow()[0].song, done.note), (4, None));
        assert!(matches!(way, Back::Nothing { .. }));
        desk.apply("media.prev", &[]).unwrap();
        assert_eq!(desk.players.borrow()[0].song, 3);
        desk.players.borrow_mut()[0].song = 9;
        assert_eq!(desk.already("media.next", &[]), "SPOTIFY has no next song.");
        desk.players.borrow_mut()[0].song = 1;
        assert_eq!(desk.already("media.prev", &[]), "SPOTIFY has no song before this one.");
    }

    #[test]
    fn a_jump_goes_back_to_the_old_place() {
        let desk = Desk::with(&[player("mpv", false), player("spotify", true)]);
        let (at, to) = (|| desk.players.borrow()[1].at / SECOND, words(&["45"]));
        let planned = desk.plan("media.back", &to);
        let line = "busctl --user call -- org.mpris.MediaPlayer2.spotify /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player Seek x -45000000";
        assert_eq!((planned.detail.as_str(), planned.says), (line, to.clone()));
        let (_, way) = desk.apply("media.back", &to).unwrap();
        assert_eq!(at(), 15);
        desk.undo(way).unwrap();
        assert_eq!(at(), 60);
        let (_, way) = desk.apply("media.ahead", &to).unwrap();
        assert_eq!(at(), 105);
        desk.players.borrow_mut()[1].song = 4;
        assert_eq!(desk.undo(way).unwrap_err(), "Another song is on now, so the old place is gone.");
        assert_eq!(at(), 105);
        // At the start there is nowhere to go back to, and that is no error.
        desk.players.borrow_mut()[1].at = 0;
        desk.apply("media.back", &to).unwrap();

        desk.players.borrow_mut()[1].can_seek = false;
        assert_eq!(desk.already("media.ahead", &to), "SPOTIFY cannot jump within a song.");
        for wrong in ["0", "601", "-5", "5; reboot", ""] {
            let with = words(&[wrong]);
            let deed = Deed::of("media.ahead", &with, None).unwrap();
            assert!(plan(&deed, &desk, &temp_paths()).is_err() && run(&deed, &desk, &temp_paths()).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_film_of_two_hours_starts_again_and_goes_back() {
        let desk = Desk::with(&[player("mpv", true)]);
        let late = 7000 * SECOND;
        desk.players.borrow_mut()[0].at = late;
        let planned = desk.plan("media.start", &[]);
        assert!(planned.detail.ends_with("Seek x -7000000000"), "{}", planned.detail);
        let (_, way) = desk.apply("media.start", &[]).unwrap();
        assert_eq!(desk.players.borrow()[0].at, 0);
        desk.undo(way).unwrap();
        assert_eq!(desk.players.borrow()[0].at, late);
        // It is at the start already, and that is no error.
        desk.players.borrow_mut()[0].at = 0;
        desk.apply("media.start", &[]).unwrap();
        desk.players.borrow_mut()[0].can_seek = false;
        assert_eq!(desk.already("media.start", &[]), "MPV cannot jump within a song.");
    }

    #[test]
    fn what_the_journal_holds_is_checked() {
        let desk = Desk::with(&[player("spotify", true)]);
        for (what, was) in [
            ("play", json!({ "players": ["org.freedesktop.systemd1"] })),
            ("play", json!({ "players": ["org.mpris.MediaPlayer2.x y"] })),
            ("play", json!({})),
            ("play", json!({ "players": ["org.mpris.MediaPlayer2.gone"] })),
            ("position", json!({ "player": "org.freedesktop.systemd1", "position": 1 })),
            ("position", json!({ "player": "org.mpris.MediaPlayer2.gone", "position": 1 })),
            ("fly", json!({})),
        ] {
            assert!(back(what, None, &was, &desk, &temp_paths()).is_err(), "{what} {was}");
        }
        assert!(desk.calls.borrow().iter().all(|call| !call.contains(" call ")));
    }

    #[test]
    fn what_is_playing_is_told() {
        let desk = Desk::with(&[player("spotify", true)]);
        let card = crate::cards::find("media.what").unwrap();
        let what = || tell(&Deed { card, with: &[], on: None }, &desk, &temp_paths()).unwrap();
        assert_eq!(
            what(),
            Told {
                text: "This is Song 3 by Artist.".into(),
                secret: false
            }
        );
        desk.change(0, "Pause", 0);
        assert_eq!(what().text, "This is Song 3 by Artist. It is paused.");
        assert_eq!(clean(" a\u{202e}b\n\u{200b}c "), "abc");
        assert_eq!(clean(&"x".repeat(200)).len(), LONGEST);
    }
}

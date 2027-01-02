//! How a change ended, for a box that was not there to hear it.
//!
//! Omarchy starts its shell again for a new font, and the box goes with it. On
//! Omarchy 4.5 a change of the bar or the dock loads the box anew. The change
//! itself runs on. So it leaves a file here, and the next box reads that once.

use crate::system::{open_private, private_dir, Paths};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How old news may be, in milliseconds. A shell that starts again takes a few
/// seconds.
const UNHEARD: u64 = 20_000;
/// A box that heard it may have been taken away right after.
const HEARD: u64 = 3_000;
/// How long a change that runs is waited for.
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Serialize, Deserialize)]
struct News {
    /// The process at work. It is gone from here once there is an `event`.
    pid: u32,
    /// The desktop it is for. What was said before the user logged out is old.
    desk: String,
    at: u64,
    heard: bool,
    event: Option<Value>,
}

static TELLS: AtomicBool = AtomicBool::new(false);

fn file(paths: &Paths) -> PathBuf {
    paths.state_dir.join("told.json")
}

fn desk() -> String {
    std::env::var("HYPRLAND_INSTANCE_SIGNATURE").unwrap_or_default()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn write(news: &News, paths: &Paths) -> std::io::Result<()> {
    private_dir(&paths.state_dir)?;
    let part = file(paths).with_extension("part");
    writeln!(open_private(&part, false)?, "{}", serde_json::to_string(news)?)?;
    std::fs::rename(part, file(paths))
}

fn read(paths: &Paths) -> Option<News> {
    serde_json::from_str(&std::fs::read_to_string(file(paths)).ok()?).ok()
}

/// A change starts. Without the file the box only stays away, as it did before.
pub fn begin(paths: &Paths) {
    TELLS.store(starts(paths), Ordering::Relaxed);
}

fn starts(paths: &Paths) -> bool {
    let news = News {
        pid: std::process::id(),
        desk: desk(),
        at: now(),
        heard: false,
        event: None,
    };
    write(&news, paths).is_ok()
}

/// It ended, and `heard` says whether anyone still listened.
pub fn end(event: &Value, heard: bool) {
    if TELLS.swap(false, Ordering::Relaxed) {
        if let Ok(paths) = Paths::from_env() {
            ends(event, heard, &paths);
        }
    }
}

fn ends(event: &Value, heard: bool, paths: &Paths) {
    // The user closed the box meanwhile, or the next change has begun.
    let Some(news) = read(paths).filter(|news| news.pid == std::process::id()) else {
        return;
    };
    let _ = write(
        &News {
            at: now(),
            heard,
            event: Some(event.clone()),
            ..news
        },
        paths,
    );
}

/// `makase told`. What the shell asks as it starts. With `--heard`, what a box
/// asks that was loaded and not opened. With `--drop` nobody wants to know.
pub fn run(args: &[String], paths: &Paths) -> Result<Option<Value>, String> {
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => Ok(wait(false, paths)),
        ["--heard"] => Ok(wait(true, paths)),
        ["--drop"] => {
            let _ = std::fs::remove_file(file(paths));
            Ok(None)
        }
        _ => Err("`told` takes --heard, --drop or nothing".into()),
    }
}

fn wait(also_heard: bool, paths: &Paths) -> Option<Value> {
    let until = std::time::Instant::now() + PATIENCE;
    loop {
        let news = read(paths).filter(|news| news.desk == desk())?;
        if let Some(event) = news.event {
            let age = now().saturating_sub(news.at);
            let is_for = if news.heard { also_heard && age < HEARD } else { age < UNHEARD };
            // Two may ask at once, and one of them gets it.
            return Some(event).filter(|_| is_for && std::fs::remove_file(file(paths)).is_ok());
        }
        if std::time::Instant::now() > until || !Path::new("/proc").join(news.pid.to_string()).exists() {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::temp_paths;
    use serde_json::json;

    fn asks(args: &[&str], paths: &Paths) -> Option<Value> {
        run(&crate::system::words(args), paths).unwrap()
    }

    fn edit(paths: &Paths, edit: impl Fn(&mut News)) {
        let mut news = read(paths).unwrap();
        edit(&mut news);
        write(&news, paths).unwrap();
    }

    #[test]
    fn what_nobody_heard_is_told_once() {
        let (paths, done) = (temp_paths(), json!({ "event": "applied", "done": "The font is Hack." }));
        assert_eq!(asks(&[], &paths), None, "nothing was changed");
        assert!(starts(&paths));
        ends(&done, false, &paths);
        assert_eq!((asks(&[], &paths), asks(&[], &paths), asks(&["--heard"], &paths)), (Some(done.clone()), None, None));

        // What the box showed is no news for a shell that starts. A box that was
        // loaded anew behind it shows it again.
        starts(&paths);
        ends(&done, true, &paths);
        assert_eq!((asks(&[], &paths), asks(&["--heard"], &paths)), (None, Some(done.clone())));

        // Later nobody means it any more, nor does the next login.
        for (heard, age) in [(true, HEARD), (false, UNHEARD)] {
            starts(&paths);
            ends(&done, heard, &paths);
            edit(&paths, |news| news.at -= age);
            assert_eq!(asks(&["--heard"], &paths), None, "{heard}");
        }
        starts(&paths);
        ends(&done, false, &paths);
        edit(&paths, |news| news.desk = "another".into());
        assert_eq!(asks(&[], &paths), None);
        assert!(run(&crate::system::words(&["--what"]), &paths).is_err());
    }

    #[test]
    fn a_box_that_was_closed_stays_closed() {
        let paths = temp_paths();
        starts(&paths);
        asks(&["--drop"], &paths);
        ends(&json!({ "event": "applied" }), false, &paths);
        assert_eq!((asks(&[], &paths), file(&paths).exists()), (None, false));
        // And one change does not speak for another.
        starts(&paths);
        edit(&paths, |news| news.pid = u32::MAX);
        ends(&json!({ "event": "applied" }), false, &paths);
        assert!(read(&paths).unwrap().event.is_none());
        assert_eq!(asks(&[], &paths), None, "the one at work is gone");
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_change_that_runs_is_waited_for() {
        let paths = temp_paths();
        starts(&paths);
        std::thread::scope(|all| {
            let asked = all.spawn(|| asks(&[], &paths));
            std::thread::sleep(Duration::from_millis(120));
            ends(&json!({ "event": "undone" }), false, &paths);
            assert_eq!(asked.join().unwrap(), Some(json!({ "event": "undone" })));
        });
    }
}

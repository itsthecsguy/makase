//! What every request needs from Omarchy before the model can answer: the
//! command list, the installed themes and the monospace fonts.
//!
//! Asking takes three runs of `omarchy`, and on a laptop those were about
//! half of the wait for a plan. The answers change only when files change:
//! the scripts beside `omarchy`, the theme folders and the font folders. So
//! the answers are kept in `lists.json` in the state directory, next to a
//! mark made from the names, sizes and times of those files. A request reads
//! the kept answers while the mark still fits and asks Omarchy again when it
//! does not.
//!
//! `makase apply` reads the kept command list the same way. The mark covers
//! every script that list is read from, so a command that has gone or
//! changed since the plan was shown makes apply ask Omarchy again. The
//! planner's own checks run on every apply whichever list it gets.

use crate::catalog::Catalog;
use crate::grammar::Lists;
use crate::system::{open_private, private_dir, words, Paths, System};
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// The files the three lists are made from.
#[derive(Debug, Clone, Default)]
pub struct Sources {
    /// The folder `omarchy` runs from. Its command list is read out of the
    /// `omarchy-*` scripts there. `None` when it is not on `PATH`, and then
    /// nothing is kept.
    pub bin: Option<PathBuf>,
    pub themes: Vec<PathBuf>,
    pub fonts: Vec<PathBuf>,
}

impl Sources {
    pub fn from_env(paths: &Paths) -> Self {
        let bin = std::env::var_os("PATH").and_then(|path| std::env::split_paths(&path).find(|dir| dir.join("omarchy").is_file()));
        // `omarchy theme list` reads the user's themes and the ones under
        // OMARCHY_PATH. The other places are where that has pointed so far.
        let mut themes = vec![paths.omarchy_dir.join("themes")];
        themes.extend(std::env::var_os("OMARCHY_PATH").map(|root| PathBuf::from(root).join("themes")));
        themes.extend(bin.as_deref().and_then(Path::parent).map(|root| root.join("themes")));
        themes.push(PathBuf::from("/usr/share/omarchy/themes"));
        themes.push(paths.home.join(".local/share/omarchy/themes"));
        let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| paths.home.join(".local/share"));
        let fonts = vec![
            data.join("fonts"),
            paths.home.join(".fonts"),
            PathBuf::from("/usr/local/share/fonts"),
            PathBuf::from("/usr/share/fonts"),
        ];
        Sources { bin, themes, fonts }
    }

    /// Changes whenever a file the lists come from is added, removed or
    /// rewritten. `None` when there is no telling, and then Omarchy is asked.
    pub fn mark(&self) -> Option<String> {
        let bin = self.bin.as_deref()?;
        let mut seen = Vec::new();
        // Every script the command list is read from, and `omarchy` itself.
        for entry in std::fs::read_dir(bin).ok()?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with("omarchy") {
                continue;
            }
            // Through a link to the script it points at.
            let (size, modified) = std::fs::metadata(entry.path()).map(|meta| (meta.len(), nanos(&meta))).unwrap_or((0, 0));
            seen.push(format!("bin {name} {size} {modified}"));
        }
        // A theme is a folder, so the names are all there is to see.
        for dir in &self.themes {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                seen.push(format!("theme {} {}", dir.display(), entry.file_name().to_string_lossy()));
            }
        }
        // A font that arrives or leaves changes the time of its folder.
        for dir in &self.fonts {
            folders(dir, 0, &mut seen);
        }
        // The same folder can be named twice, by OMARCHY_PATH and by its usual place.
        seen.sort();
        seen.dedup();
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (env!("CARGO_PKG_VERSION"), bin, &seen).hash(&mut hasher);
        Some(format!("{:016x}-{}", hasher.finish(), seen.len()))
    }
}

fn nanos(meta: &std::fs::Metadata) -> u128 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|since| since.as_nanos())
        .unwrap_or(0)
}

/// Notes `dir` and every folder under it with its modification time.
fn folders(dir: &Path, depth: usize, seen: &mut Vec<String>) {
    let Ok(meta) = std::fs::metadata(dir) else { return };
    if !meta.is_dir() || depth > 6 || seen.len() > 20_000 {
        return;
    }
    seen.push(format!("fonts {} {}", dir.display(), nanos(&meta)));
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            folders(&entry.path(), depth + 1, seen);
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Kept {
    mark: String,
    /// What `omarchy commands --all --json` printed.
    commands: String,
    themes: Vec<String>,
    fonts: Vec<String>,
}

pub struct Read {
    pub catalog: Catalog,
    pub lists: Lists,
    /// True when no `omarchy` was run for this.
    pub kept: bool,
}

fn kept_path(paths: &Paths) -> PathBuf {
    paths.state_dir.join("lists.json")
}

/// One name per line, as `omarchy theme list` and `omarchy font list` print them.
fn names(sys: &dyn System, list: &[&str]) -> Vec<String> {
    match sys.run("omarchy", &words(list)) {
        Ok(out) if out.ok => out.stdout.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect(),
        _ => Vec::new(),
    }
}

fn finish(kept: Kept, was_kept: bool) -> Result<Read, String> {
    Ok(Read {
        catalog: Catalog::from_json(&kept.commands)?,
        lists: crate::prompt::clean(&Lists {
            themes: kept.themes,
            fonts: kept.fonts,
        }),
        kept: was_kept,
    })
}

/// The names kept from the last time Omarchy was asked, whether or not the
/// files they came from have changed since.
pub fn last(paths: &Paths) -> Option<Lists> {
    let kept = std::fs::read_to_string(kept_path(paths)).ok().and_then(|text| serde_json::from_str::<Kept>(&text).ok())?;
    Some(crate::prompt::clean(&Lists {
        themes: kept.themes,
        fonts: kept.fonts,
    }))
}

/// The lists for a request: the kept ones if the files they came from are as
/// they were, and Omarchy's own answer otherwise.
pub fn read(sys: &dyn System, paths: &Paths, sources: &Sources) -> Result<Read, String> {
    read_at(sys, paths, sources.mark())
}

/// The same, for a caller that has taken the mark already.
pub fn read_at(sys: &dyn System, paths: &Paths, mark: Option<String>) -> Result<Read, String> {
    let kept = std::fs::read_to_string(kept_path(paths)).ok().and_then(|text| serde_json::from_str::<Kept>(&text).ok());
    if let (Some(mark), Some(kept)) = (&mark, kept) {
        if kept.mark == *mark {
            // A kept file that no longer reads as a command list is asked for again.
            if let Ok(read) = finish(kept, true) {
                return Ok(read);
            }
        }
    }
    ask(sys, paths, mark)
}

/// Asks Omarchy whatever is kept, and keeps the answer. The background
/// service does this at login.
pub fn refresh(sys: &dyn System, paths: &Paths, sources: &Sources) -> Result<Read, String> {
    ask(sys, paths, sources.mark())
}

/// `mark` was taken before asking. If a file changes while Omarchy answers,
/// the mark kept here is already out of date and the next request asks again.
fn ask(sys: &dyn System, paths: &Paths, mark: Option<String>) -> Result<Read, String> {
    let kept = Kept {
        mark: mark.clone().unwrap_or_default(),
        commands: Catalog::ask(sys)?,
        themes: names(sys, &["theme", "list"]),
        fonts: names(sys, &["font", "list"]),
    };
    // An empty list is more likely a command that failed than a desktop with
    // no themes or fonts, and a failure must not be what later requests read.
    if mark.is_some() && !kept.themes.is_empty() && !kept.fonts.is_empty() && Catalog::from_json(&kept.commands).is_ok() {
        keep(paths, &kept);
    }
    finish(kept, false)
}

/// Written beside the target and renamed, so a request never reads half a file.
fn keep(paths: &Paths, kept: &Kept) {
    use std::io::Write;
    let target = kept_path(paths);
    let part = paths.state_dir.join(format!("lists.json.{}.part", std::process::id()));
    let written = private_dir(&paths.state_dir)
        .and_then(|()| open_private(&part, false))
        .and_then(|mut file| file.write_all(serde_json::to_string(kept).unwrap_or_default().as_bytes()))
        .and_then(|()| std::fs::rename(&part, &target));
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::tests::FIXTURE;
    use crate::system::fake::{temp_paths, FakeSystem};

    const COMMANDS: &str = "omarchy commands --all --json";

    fn desktop() -> (FakeSystem, Paths, Sources) {
        let paths = temp_paths();
        let root = paths.home.join("omarchy");
        let sources = Sources {
            bin: Some(root.join("bin")),
            themes: vec![root.join("themes"), paths.omarchy_dir.join("themes")],
            fonts: vec![root.join("fonts")],
        };
        for dir in [root.join("bin"), root.join("themes/nord"), root.join("fonts/hack")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(root.join("bin/omarchy"), "#!/bin/bash\n").unwrap();
        std::fs::write(root.join("bin/omarchy-theme-set"), "#!/bin/bash\n").unwrap();
        let sys = FakeSystem::default();
        sys.reply(COMMANDS, FIXTURE);
        sys.reply("omarchy theme list", "Nord\nTokyo Night\n");
        sys.reply("omarchy font list", "Hack Nerd Font\n");
        (sys, paths, sources)
    }

    fn asked(sys: &FakeSystem) -> usize {
        sys.calls.borrow().iter().filter(|call| *call == COMMANDS).count()
    }

    #[test]
    fn omarchy_is_asked_once_and_the_answer_is_kept() {
        let (sys, paths, sources) = desktop();
        let first = read(&sys, &paths, &sources).unwrap();
        assert!(!first.kept);
        assert_eq!(first.lists.themes, ["Nord", "Tokyo Night"]);
        assert_eq!(sys.calls.borrow().len(), 3);

        let second = read(&sys, &paths, &sources).unwrap();
        assert!(second.kept);
        assert_eq!(second.lists, first.lists);
        assert_eq!(second.catalog.len(), first.catalog.len());
        assert!(second.catalog.supports(&["theme", "set"]));
        assert_eq!(sys.calls.borrow().len(), 3, "the second read must not run omarchy");
    }

    #[test]
    fn the_kept_file_is_closed_to_other_users() {
        use std::os::unix::fs::PermissionsExt;
        let (sys, paths, sources) = desktop();
        read(&sys, &paths, &sources).unwrap();
        let mode = std::fs::metadata(kept_path(&paths)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let leftovers: Vec<_> = std::fs::read_dir(&paths.state_dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".part"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn a_change_on_disk_asks_omarchy_again() {
        let (sys, paths, sources) = desktop();
        let root = paths.home.join("omarchy");
        read(&sys, &paths, &sources).unwrap();
        assert_eq!(asked(&sys), 1);

        // A new command, as an Omarchy update brings.
        std::fs::write(root.join("bin/omarchy-new-thing"), "#!/bin/bash\n").unwrap();
        assert!(!read(&sys, &paths, &sources).unwrap().kept);
        assert!(read(&sys, &paths, &sources).unwrap().kept);
        assert_eq!(asked(&sys), 2);

        // A script that was rewritten in place.
        std::fs::write(root.join("bin/omarchy-theme-set"), "#!/bin/bash\n# omarchy:requires-sudo=true\n").unwrap();
        assert!(!read(&sys, &paths, &sources).unwrap().kept);
        assert_eq!(asked(&sys), 3);

        // A theme the user installed, in a folder that was not there before.
        std::fs::create_dir_all(paths.omarchy_dir.join("themes/rose-pine")).unwrap();
        sys.reply("omarchy theme list", "Nord\nRose Pine\nTokyo Night\n");
        let after = read(&sys, &paths, &sources).unwrap();
        assert!(!after.kept);
        assert!(after.lists.themes.contains(&"Rose Pine".to_string()));
        assert_eq!(asked(&sys), 4);

        // A font, two folders down.
        std::fs::create_dir_all(root.join("fonts/hack/extra")).unwrap();
        assert!(!read(&sys, &paths, &sources).unwrap().kept);
        assert!(read(&sys, &paths, &sources).unwrap().kept);
        assert_eq!(asked(&sys), 5);
    }

    #[test]
    fn a_failed_answer_is_used_once_and_not_kept() {
        let (sys, paths, sources) = desktop();
        sys.fail("omarchy font list", "fc-list: not found");
        let read_once = read(&sys, &paths, &sources).unwrap();
        assert!(read_once.lists.fonts.is_empty());
        assert!(!kept_path(&paths).exists());
        assert!(!read(&sys, &paths, &sources).unwrap().kept);

        // No command list is an error, as it was before lists were kept.
        sys.fail(COMMANDS, "boom");
        assert!(read(&sys, &paths, &sources).is_err());
    }

    #[test]
    fn a_kept_file_that_cannot_be_read_is_replaced() {
        let (sys, paths, sources) = desktop();
        read(&sys, &paths, &sources).unwrap();
        for junk in ["", "{not json", r#"{"mark":"x"}"#] {
            std::fs::write(kept_path(&paths), junk).unwrap();
            assert!(!read(&sys, &paths, &sources).unwrap().kept, "{junk:?}");
            assert!(read(&sys, &paths, &sources).unwrap().kept);
        }
        // The right mark over a command list that does not parse.
        let text = std::fs::read_to_string(kept_path(&paths)).unwrap();
        let mut kept: Kept = serde_json::from_str(&text).unwrap();
        kept.commands = "nonsense".into();
        std::fs::write(kept_path(&paths), serde_json::to_string(&kept).unwrap()).unwrap();
        assert!(!read(&sys, &paths, &sources).unwrap().kept);
    }

    #[test]
    fn nothing_is_kept_when_omarchy_cannot_be_found() {
        let (sys, paths, mut sources) = desktop();
        sources.bin = None;
        assert!(!read(&sys, &paths, &sources).unwrap().kept);
        assert!(!read(&sys, &paths, &sources).unwrap().kept);
        assert!(!kept_path(&paths).exists());
    }

    #[test]
    fn a_refresh_asks_even_when_nothing_changed() {
        let (sys, paths, sources) = desktop();
        read(&sys, &paths, &sources).unwrap();
        assert!(!refresh(&sys, &paths, &sources).unwrap().kept);
        assert_eq!(asked(&sys), 2);
        assert!(read(&sys, &paths, &sources).unwrap().kept);
    }
}

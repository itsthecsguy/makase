//! An append-only log of what Makase changed and how to change it back.
//!
//! It holds what was changed, never what the user typed, and only the user
//! can read it.

use crate::system::{open_private, private_dir, Paths};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Undo {
    /// Nothing recorded. The change stands until the user reverses it by hand.
    None,
    /// Run `omarchy <argv...>`.
    Run { argv: Vec<String> },
    /// Put back the line in `path` that ended with `marker`, or take the
    /// line out if there was none before.
    Line { path: PathBuf, marker: String, line: Option<String> },
    /// Put back one value in a JSON file, or remove the key if it was new.
    Json {
        path: PathBuf,
        keys: Vec<String>,
        value: Option<serde_json::Value>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub at: u64,
    pub summary: String,
    /// One per thing changed, in the order the changes were made. Undoing
    /// walks it backwards.
    pub undo: Vec<Undo>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "record", rename_all = "snake_case")]
enum Record {
    Applied(Entry),
    Undone { id: String },
}

fn append(paths: &Paths, record: &Record) -> Result<(), String> {
    private_dir(&paths.state_dir).map_err(|e| e.to_string())?;
    let mut file = open_private(&paths.journal(), true).map_err(|e| format!("could not open the journal: {e}"))?;
    let line = serde_json::to_string(record).map_err(|e| e.to_string())?;
    writeln!(file, "{line}").map_err(|e| format!("could not write the journal: {e}"))
}

pub fn record_applied(paths: &Paths, entry: Entry) -> Result<(), String> {
    append(paths, &Record::Applied(entry))
}

pub fn record_undone(paths: &Paths, id: &str) -> Result<(), String> {
    append(paths, &Record::Undone { id: id.into() })
}

/// The most recent change that has not been undone yet.
pub fn last_change(paths: &Paths) -> Option<Entry> {
    let text = std::fs::read_to_string(paths.journal()).ok()?;
    let mut applied: Vec<Entry> = Vec::new();
    for line in text.lines() {
        // A torn last line from a crash is skipped, not fatal.
        match serde_json::from_str::<Record>(line) {
            Ok(Record::Applied(e)) => applied.push(e),
            Ok(Record::Undone { id }) => applied.retain(|e| e.id != id),
            Err(_) => {}
        }
    }
    applied.pop()
}

/// Brings a journal from an older release up to today's rules: the requests
/// those releases stored are taken out, and the files are closed to everyone
/// but the user. Setup runs this, so it happens once after an update.
pub fn tighten(paths: &Paths) {
    if !paths.state_dir.is_dir() {
        return;
    }
    let _ = private_dir(&paths.state_dir);
    let pending = paths.state_dir.join("pending");
    if pending.is_dir() {
        let _ = private_dir(&pending);
    }
    let journal = paths.journal();
    let Ok(text) = std::fs::read_to_string(&journal) else {
        return;
    };
    let mut changed = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        match serde_json::from_str::<serde_json::Value>(line) {
            Ok(mut value) => {
                changed |= value.as_object_mut().and_then(|record| record.remove("request")).is_some();
                lines.push(value.to_string());
            }
            // A torn line stays as it is. Reading skips it.
            Err(_) => lines.push(line.to_string()),
        }
    }
    let rewrite = || -> std::io::Result<()> {
        if !changed {
            // Opening it is enough to close its permissions.
            return open_private(&journal, true).map(|_| ());
        }
        let fresh = paths.state_dir.join("journal.jsonl.new");
        let mut file = open_private(&fresh, false)?;
        for line in &lines {
            writeln!(file, "{line}")?;
        }
        std::fs::rename(&fresh, &journal)
    };
    let _ = rewrite();
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::temp_paths;

    fn entry(id: &str) -> Entry {
        Entry {
            id: id.into(),
            at: 1,
            summary: format!("change {id}"),
            undo: vec![Undo::Run {
                argv: vec!["toggle".into(), "nightlight".into()],
            }],
        }
    }

    #[test]
    fn undo_walks_back_one_change_at_a_time() {
        let paths = temp_paths();
        assert!(last_change(&paths).is_none());
        record_applied(&paths, entry("a")).unwrap();
        record_applied(&paths, entry("b")).unwrap();
        assert_eq!(last_change(&paths).unwrap().id, "b");
        record_undone(&paths, "b").unwrap();
        assert_eq!(last_change(&paths).unwrap().id, "a");
        record_undone(&paths, "a").unwrap();
        assert!(last_change(&paths).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn an_older_journal_loses_its_requests_and_is_closed_to_others() {
        use std::os::unix::fs::PermissionsExt;
        let paths = temp_paths();
        // As 0.2 wrote it: the request in every record, readable by anyone.
        let old = r#"{"record":"applied","id":"a","at":1,"request":"remind me to call the clinic","summary":"change a","undo":[{"kind":"none"}]}"#;
        std::fs::write(paths.journal(), format!("{old}\n{{\"record\":\"appl")).unwrap();
        std::fs::set_permissions(paths.journal(), std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::set_permissions(&paths.state_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        tighten(&paths);
        let text = std::fs::read_to_string(paths.journal()).unwrap();
        assert!(!text.contains("clinic") && !text.contains("request"), "{text}");
        assert_eq!(last_change(&paths).unwrap().summary, "change a");
        let mode = |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&paths.journal()), mode(&paths.state_dir)), (0o600, 0o700));

        // A new record is written the same way.
        record_applied(&paths, entry("b")).unwrap();
        assert!(!std::fs::read_to_string(paths.journal()).unwrap().contains("request"));
        assert_eq!(mode(&paths.journal()), 0o600);
    }

    #[test]
    fn a_torn_line_does_not_lose_the_journal() {
        let paths = temp_paths();
        record_applied(&paths, entry("a")).unwrap();
        std::fs::OpenOptions::new()
            .append(true)
            .open(paths.journal())
            .unwrap()
            .write_all(b"{\"record\":\"appl")
            .unwrap();
        assert_eq!(last_change(&paths).unwrap().id, "a");
    }
}

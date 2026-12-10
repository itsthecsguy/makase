//! An append-only log of what Makase changed and how to change it back.

use crate::system::Paths;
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
    Line {
        path: PathBuf,
        marker: String,
        line: Option<String>,
    },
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
    pub request: String,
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
    std::fs::create_dir_all(&paths.state_dir).map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(paths.journal())
        .map_err(|e| format!("could not open the journal: {e}"))?;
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

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::temp_paths;

    fn entry(id: &str) -> Entry {
        Entry {
            id: id.into(),
            at: 1,
            request: "r".into(),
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

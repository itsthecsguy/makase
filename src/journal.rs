//! An append-only log of what Makase changed and how to change it back.
//!
//! It holds what was changed, and never the request itself. A reminder keeps its
//! text in there, and a search or an address does not. Only the user can read it.

use crate::action::Action;
use crate::cards::Owner;
use crate::deed;
use crate::hypr::WindowId;
use crate::settings::LineEdit;
use crate::system::{open_private, private_dir, App, Paths};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Undo {
    /// Nothing recorded. The change stands until the user reverses it by hand.
    None,
    /// Run `omarchy <argv...>`.
    Run { argv: Vec<String> },
    /// Put back a line in one of the user's files, or take it out if there was
    /// none before.
    Line(LineEdit),
    /// Put back one value in a JSON file, or remove the key if it was new.
    Json {
        path: PathBuf,
        keys: Vec<String>,
        value: Option<serde_json::Value>,
        /// The value was there and was `null`. In `value` that reads as none.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        null: bool,
    },
}

/// The way back from a deed. `Undo` holds `None` at the same place, so that an
/// older Makase says it has no undo for the change, and leaves it alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Back {
    /// The entry of `undo` at the same place holds it.
    Same,
    None,
    /// There is nothing to take back, and this says so.
    Nothing {
        says: String,
    },
    /// `what` and `was` belong to the owner, see `deed::back`.
    Deed {
        /// `Owner::name`.
        owner: String,
        what: String,
        #[serde(default)]
        on: Option<WindowId>,
        was: serde_json::Value,
    },
    /// From a newer Makase. It counts as no way back.
    #[serde(other)]
    Unknown,
}

/// One thing that was changed, as `undo` and `back` of an entry have it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    pub undo: Undo,
    pub back: Back,
}

impl From<Undo> for Way {
    fn from(undo: Undo) -> Self {
        Way { undo, back: Back::Same }
    }
}

/// What a deed leaves in the journal.
impl From<Back> for Way {
    fn from(back: Back) -> Self {
        Way { undo: Undo::None, back }
    }
}

impl Way {
    /// Whether undo can reverse it. What a newer Makase wrote, it cannot.
    pub fn goes_back(&self) -> bool {
        match &self.back {
            Back::Same => self.undo != Undo::None,
            Back::Deed { owner, what, .. } => Owner::named(owner).is_some_and(|owner| deed::knows(owner, what)),
            Back::None | Back::Nothing { .. } | Back::Unknown => false,
        }
    }

    /// Why there is nothing to take back.
    pub fn says(&self) -> Option<&str> {
        match &self.back {
            Back::Nothing { says } => Some(says),
            _ => None,
        }
    }
}

/// A command that opened a window, and the app it became.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Window {
    pub argv: Vec<String>,
    pub app: App,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub at: u64,
    pub summary: String,
    /// One per thing changed, in the order the changes were made. Undoing
    /// walks it backwards.
    pub undo: Vec<Undo>,
    /// Empty, or as long as `undo`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub back: Vec<Back>,
    /// Setup bound the key that opens the box. The user did not ask for this
    /// in the box, and undoing it would lock them out, so undo steps over it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub setup: bool,
    /// The change went on in a window, where the user can still call it off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<Window>,
    /// What was changed, for a box that is opened again and goes on from it. Only what
    /// has no words of the user in it, see `follow::kept`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub did: Vec<Action>,
    /// How often undoing it has failed in a row: since it last got further, and
    /// since the last change made after it.
    #[serde(skip)]
    pub failed: usize,
    /// What would bring back the value it got, in a change that undo takes back by
    /// its value. `None` when nobody noted it.
    #[serde(skip)]
    pub became: Option<Undo>,
    /// What each setting was after the change, for an exact volume and the gaps.
    /// Empty when nobody noted it.
    #[serde(skip)]
    pub held: Vec<(String, String)>,
}

impl Entry {
    /// A change made now. `back` stays empty when `undo` says it all, so that a
    /// change without a deed is written as it always was.
    pub fn new(id: String, summary: &str, ways: Vec<Way>) -> Entry {
        let (undo, back): (Vec<Undo>, Vec<Back>) = ways.into_iter().map(|way| (way.undo, way.back)).unzip();
        Entry {
            id,
            at: now(),
            summary: summary.into(),
            undo,
            back: if back.iter().all(|back| *back == Back::Same) { Vec::new() } else { back },
            setup: false,
            window: None,
            did: Vec::new(),
            failed: 0,
            became: None,
            held: Vec::new(),
        }
    }

    /// Both lists in one, in the order the changes were made. Where `back` has
    /// something of its own, `undo` does not count, whatever a newer Makase put there.
    pub fn ways(&self) -> Vec<Way> {
        let backs = self.back.iter().cloned().chain(std::iter::repeat(Back::Same));
        let way = |(undo, back): (&Undo, Back)| match back {
            Back::Same => undo.clone().into(),
            back => back.into(),
        };
        self.undo.iter().zip(backs).map(way).collect()
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "record", rename_all = "snake_case")]
enum Record {
    Applied(Entry),
    Undone {
        id: String,
    },
    /// An undo that failed. The first `left` entries of the change's list are
    /// still to be undone. A release before 0.4.3 skips this record.
    PartUndone {
        id: String,
        left: usize,
    },
    /// See `Entry::became`. It comes a moment after the change, when the box has
    /// its answer. A release before 0.8.0 skips this record.
    Became {
        id: String,
        undo: Undo,
    },
    /// See `Entry::held`. It comes when `Became` does.
    Held {
        id: String,
        now: Vec<(String, String)>,
    },
}

fn append(paths: &Paths, records: &[Record]) -> Result<(), String> {
    private_dir(&paths.state_dir).map_err(|e| e.to_string())?;
    let mut file = open_private(&paths.journal(), true).map_err(|e| format!("could not open the journal: {e}"))?;
    let lines = records.iter().map(serde_json::to_string).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    // After a line that was cut off this one starts on a line of its own, or
    // it would be lost along with it.
    let start = if ends_mid_line(&paths.journal()) { "\n" } else { "" };
    file.write_all(format!("{start}{}\n", lines.join("\n")).as_bytes())
        .map_err(|e| format!("could not write the journal: {e}"))
}

fn ends_mid_line(path: &Path) -> bool {
    let last = || -> std::io::Result<u8> {
        let mut file = std::fs::File::open(path)?;
        file.seek(SeekFrom::End(-1))?;
        let mut byte = [0];
        file.read_exact(&mut byte)?;
        Ok(byte[0])
    };
    // An empty file has no last byte.
    last().is_ok_and(|byte| byte != b'\n')
}

/// Notes a change, and in the same write those before it that it leaves nothing
/// to undo of.
pub fn record_applied(paths: &Paths, entry: Entry, over: &[Entry]) -> Result<(), String> {
    append(paths, &[vec![Record::Applied(entry)], given_up(over)].concat())
}

fn given_up(entries: &[Entry]) -> Vec<Record> {
    entries.iter().map(|entry| Record::Undone { id: entry.id.clone() }).collect()
}

pub fn record_became(paths: &Paths, id: &str, undo: Undo) -> Result<(), String> {
    append(paths, &[Record::Became { id: id.into(), undo }])
}

pub fn record_held(paths: &Paths, id: &str, now: Vec<(String, String)>) -> Result<(), String> {
    append(paths, &[Record::Held { id: id.into(), now }])
}

pub fn record_undone(paths: &Paths, id: &str) -> Result<(), String> {
    record_tried(paths, id, 0, &[])
}

/// Notes how far an undo got, and in the same write the changes it went past,
/// which are given up. The first `left` entries of its list are still to undo.
pub fn record_tried(paths: &Paths, id: &str, left: usize, passed: &[Entry]) -> Result<(), String> {
    let mut records = given_up(passed);
    let id = id.into();
    records.push(if left == 0 { Record::Undone { id } } else { Record::PartUndone { id, left } });
    append(paths, &records)
}

/// The changes that have not been undone yet, oldest first, with what is left
/// of one when an undo stopped halfway.
pub fn changes(paths: &Paths) -> Vec<Entry> {
    let text = std::fs::read(paths.journal()).unwrap_or_default();
    let mut applied: Vec<Entry> = Vec::new();
    let mut failed: HashMap<String, usize> = HashMap::new();
    for line in lines(&text) {
        // A torn or damaged line from a crash is skipped, not fatal.
        match serde_json::from_slice::<Record>(line) {
            Ok(Record::Applied(e)) => {
                // What failed before the user went on to something else says
                // little about now.
                failed.clear();
                applied.push(e);
            }
            Ok(Record::Undone { id }) => applied.retain(|e| e.id != id),
            Ok(Record::Held { id, now }) => applied.iter_mut().filter(|e| e.id == id).for_each(|e| e.held = now.clone()),
            Ok(Record::Became { id, undo }) => applied.iter_mut().filter(|e| e.id == id).for_each(|e| e.became = Some(undo.clone())),
            Ok(Record::PartUndone { id, left }) => {
                for entry in applied.iter_mut().filter(|e| e.id == id) {
                    let times = failed.entry(id.clone()).or_default();
                    *times = if left < entry.undo.len() { 1 } else { *times + 1 };
                    entry.undo.truncate(left);
                    entry.back.truncate(left);
                }
            }
            Err(_) => {}
        }
    }
    applied.retain(|e| !e.setup);
    applied.iter_mut().for_each(|e| e.failed = failed.get(&e.id).copied().unwrap_or(0));
    applied
}

/// The change made last, and none when it was undone, whatever was made before it. A
/// box asks this at each key, so it reads the end of the file and no more.
pub fn newest(paths: &Paths) -> Option<Entry> {
    const END: u64 = 64 * 1024;
    let mut file = std::fs::File::open(paths.journal()).ok()?;
    let from = file.metadata().ok()?.len().saturating_sub(END);
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut text = Vec::new();
    file.take(END).read_to_end(&mut text).ok()?;
    let mut gone: Vec<String> = Vec::new();
    for line in lines(&text).collect::<Vec<_>>().into_iter().rev() {
        match serde_json::from_slice::<Record>(line) {
            Ok(Record::Applied(entry)) => return Some(entry).filter(|entry| !entry.setup && !gone.contains(&entry.id)),
            Ok(Record::Undone { id } | Record::PartUndone { id, .. }) => gone.push(id),
            Ok(Record::Became { .. } | Record::Held { .. }) | Err(_) => {}
        }
    }
    None
}

#[cfg(test)]
pub fn last_change(paths: &Paths) -> Option<Entry> {
    changes(paths).pop()
}

/// The lines of a journal as bytes. After a crash a line can hold some that
/// are not text, and those must not take the other lines with them.
fn lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    text.split(|byte| *byte == b'\n').filter(|line| !line.is_empty())
}

/// Marks the change that bound the key at setup, in a journal from before
/// 0.4.4. It is the first one with the summary of that binding. When its line
/// took the key from something else the user asked for it with `--replace`,
/// so it is left for undo to give back. True when a record was marked.
fn mark_setup_key(records: &mut [serde_json::Value], paths: &Paths) -> bool {
    let Ok(keys) = std::fs::read_to_string(paths.state_dir.join("setup-key")) else {
        return false;
    };
    let summary = format!("Bind {} to Makase", keys.trim());
    if records.iter().any(|record| record["setup"] == true) {
        return false;
    }
    let Some(record) = records.iter_mut().find(|record| record["record"] == "applied" && record["summary"] == summary) else {
        return false;
    };
    let marker = record["undo"][0]["marker"].as_str().unwrap_or("?");
    let took_over = std::fs::read_to_string(paths.bindings()).is_ok_and(|text| text.lines().any(|line| line.trim_end().ends_with(marker) && line.contains("hl.unbind(")));
    if took_over {
        return false;
    }
    record["setup"] = true.into();
    true
}

/// Brings a journal from an older release up to today's rules: the requests
/// those releases stored are taken out, and the files are closed to everyone
/// but the user. The key setup bound is marked as such. Setup runs this, so it happens once after an update.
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
    let Ok(text) = std::fs::read(&journal) else {
        return;
    };
    // A torn or damaged line is dropped if the file is written again. Nothing
    // can read it, and it may hold part of a request.
    let mut records: Vec<serde_json::Value> = lines(&text).filter_map(|line| serde_json::from_slice(line).ok()).collect();
    let mut changed = false;
    for record in &mut records {
        changed |= record.as_object_mut().and_then(|record| record.remove("request")).is_some();
    }
    changed |= mark_setup_key(&mut records, paths);
    let rewrite = || -> std::io::Result<()> {
        if !changed {
            // Opening it is enough to close its permissions.
            return open_private(&journal, true).map(|_| ());
        }
        let fresh = paths.state_dir.join("journal.jsonl.new");
        let mut file = open_private(&fresh, false)?;
        for record in &records {
            writeln!(file, "{record}")?;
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
            back: Vec::new(),
            setup: false,
            window: None,
            did: Vec::new(),
            failed: 0,
            became: None,
            held: Vec::new(),
        }
    }

    #[test]
    fn a_damaged_line_costs_that_line_alone() {
        let paths = temp_paths();
        record_applied(&paths, entry("a"), &[]).unwrap();
        // What a crash of the machine can leave: bytes that are not text.
        let mut file = std::fs::OpenOptions::new().append(true).open(paths.journal()).unwrap();
        file.write_all(b"\0\0\xff\xfe\n").unwrap();
        assert_eq!(last_change(&paths).unwrap().id, "a");
        record_applied(&paths, entry("b"), &[]).unwrap();
        assert_eq!(last_change(&paths).unwrap().id, "b");
        tighten(&paths);
        assert_eq!(last_change(&paths).unwrap().id, "b");
        record_undone(&paths, "b").unwrap();
        assert_eq!(last_change(&paths).unwrap().id, "a");
    }

    #[test]
    fn the_newest_change_is_none_once_it_is_undone() {
        let paths = temp_paths();
        assert!(newest(&paths).is_none());
        for id in ["a", "b"] {
            record_applied(&paths, entry(id), &[]).unwrap();
            assert_eq!(newest(&paths).unwrap().id, id);
        }
        // The one before it was not made last.
        record_undone(&paths, "b").unwrap();
        assert!(newest(&paths).is_none());
        // Only the end of a long journal is read.
        let long = Entry {
            summary: "x".repeat(40_000),
            ..entry("long")
        };
        for _ in 0..3 {
            record_applied(&paths, long.clone(), &[]).unwrap();
        }
        let did = vec![Action::Set {
            key: "general.gaps_in".into(),
            to: "5".into(),
        }];
        record_applied(&paths, Entry { did: did.clone(), ..entry("c") }, &[long]).unwrap();
        assert_eq!(newest(&paths).unwrap().did, did);
        record_applied(&paths, Entry { setup: true, ..entry("key") }, &[]).unwrap();
        assert!(newest(&paths).is_none());
    }

    #[test]
    fn the_way_back_from_a_deed_keeps_its_form() {
        let line = r#"{"record":"applied","id":"9f2c","at":1767200000,"summary":"Make this window full screen","undo":[{"kind":"none"}],"back":[{"kind":"deed","owner":"window","what":"was","on":{"address":"0x55d0","pid":4120,"class":"firefox"},"was":{"floating":false,"full":0}}]}"#;
        let record: Record = serde_json::from_str(line).unwrap();
        assert_eq!(serde_json::to_string(&record).unwrap(), line);
        assert!(matches!(record, Record::Applied(Entry { back, .. }) if matches!(&back[..], [Back::Deed { owner, .. }] if owner == "window")));
        let back = |json: &str| serde_json::from_str::<Back>(json).unwrap();
        assert_eq!(back(r#"{"kind":"same"}"#), Back::Same);
        assert_eq!(back(r#"{"kind":"from_0_9","more":[1]}"#), Back::Unknown);
        // A change without a deed is written as before.
        assert!(!serde_json::to_string(&entry("a")).unwrap().contains("back"));
    }

    /// The types of a journal as 0.6.1 has them.
    mod in_0_6 {
        use super::*;

        #[derive(Debug, PartialEq, Deserialize)]
        #[serde(tag = "kind", rename_all = "snake_case")]
        pub enum Undo {
            None,
            Run {
                argv: Vec<String>,
            },
            Line(LineEdit),
            Json {
                path: PathBuf,
                keys: Vec<String>,
                value: Option<serde_json::Value>,
                #[serde(default)]
                null: bool,
            },
        }

        #[derive(Debug, Deserialize)]
        pub struct Entry {
            pub id: String,
            pub at: u64,
            pub summary: String,
            pub undo: Vec<Undo>,
            #[serde(default)]
            pub setup: bool,
            #[serde(default)]
            pub window: Option<Window>,
        }

        #[derive(Debug, Deserialize)]
        #[serde(tag = "record", rename_all = "snake_case")]
        pub enum Record {
            Applied(Entry),
            Undone {
                #[allow(dead_code)]
                id: String,
            },
            PartUndone {
                id: String,
                left: usize,
            },
        }
    }

    fn a_deed() -> Back {
        Back::Deed {
            owner: "test".into(),
            what: "flip".into(),
            on: None,
            was: serde_json::json!({ "state": "flat" }),
        }
    }

    #[test]
    fn a_journal_of_0_7_reads_in_0_6() {
        let paths = temp_paths();
        let night = Undo::Run {
            argv: vec!["toggle".into(), "nightlight".into()],
        };
        let says = Back::Nothing { says: "Opened.".into() };
        record_applied(&paths, Entry::new("a".into(), "Night light", vec![night.clone().into()]), &[]).unwrap();
        record_applied(&paths, Entry::new("b".into(), "Three things", vec![night.into(), a_deed().into(), says.into()]), &[]).unwrap();
        record_tried(&paths, "b", 2, &[]).unwrap();
        record_undone(&paths, "a").unwrap();
        let text = std::fs::read_to_string(paths.journal()).unwrap();
        let read: Vec<in_0_6::Record> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        let [in_0_6::Record::Applied(one), in_0_6::Record::Applied(three), in_0_6::Record::PartUndone { id, left: 2 }, in_0_6::Record::Undone { .. }] = &read[..] else {
            panic!("{text}")
        };
        // Each thing is at its place, and a deed has no undo that 0.6 knows of.
        let run = in_0_6::Undo::Run {
            argv: vec!["toggle".into(), "nightlight".into()],
        };
        assert_eq!(
            (&one.undo[..], &three.undo[..]),
            (
                &[run][..],
                &[
                    in_0_6::Undo::Run {
                        argv: vec!["toggle".into(), "nightlight".into()]
                    },
                    in_0_6::Undo::None,
                    in_0_6::Undo::None
                ][..]
            )
        );
        assert_eq!(
            (id, &three.id, three.setup, three.window.is_none(), three.at > 0),
            (&"b".to_string(), &"b".to_string(), false, true, true)
        );
        assert_eq!(three.summary, "Three things");
        // What an undo took out is out of both lists.
        assert_eq!(last_change(&paths).unwrap().back, [Back::Same, a_deed()]);
    }

    #[test]
    fn an_unknown_way_back_is_none() {
        let paths = temp_paths();
        let line = r#"{"record":"applied","id":"n","at":1,"summary":"From 0.9","undo":[{"kind":"none"},{"kind":"none"},{"kind":"none"},{"kind":"none"},{"kind":"none"}],"back":[{"kind":"deed","owner":"robot","what":"arm","was":1},{"kind":"from_0_9","more":[1]},{"kind":"none"},{"kind":"deed","owner":"test","what":"flip","was":1},{"kind":"deed","owner":"test","what":"fly","was":1}]}"#;
        std::fs::write(paths.journal(), format!("{line}\n")).unwrap();
        let ways = last_change(&paths).unwrap().ways();
        assert_eq!(ways.iter().map(Way::goes_back).collect::<Vec<_>>(), [false, false, false, true, false]);
        assert!(ways.iter().all(|way| way.says().is_none()));
        // Without the second list, the first one counts.
        let night = Undo::Run { argv: vec!["x".into()] };
        assert!(Way::from(night).goes_back() && !Way::from(Undo::None).goes_back());
        assert_eq!(entry("a").ways(), [Way::from(entry("a").undo[0].clone())]);
    }

    #[test]
    fn undo_steps_over_the_key_setup_bound() {
        let paths = temp_paths();
        record_applied(&paths, Entry { setup: true, ..entry("key") }, &[]).unwrap();
        assert!(last_change(&paths).is_none());
        record_applied(&paths, entry("a"), &[]).unwrap();
        record_applied(&paths, Entry { setup: true, ..entry("moved") }, &[]).unwrap();
        assert_eq!(last_change(&paths).unwrap().id, "a");
    }

    #[test]
    fn a_key_bound_by_an_older_setup_is_found_and_marked() {
        let key = |id: &str, marker: &str| Entry {
            summary: "Bind SUPER + CTRL + M to Makase".into(),
            undo: vec![Undo::Line(LineEdit {
                path: "bindings.lua".into(),
                marker: marker.into(),
                ..Default::default()
            })],
            ..entry(id)
        };
        let paths = temp_paths();
        std::fs::write(paths.state_dir.join("setup-key"), "SUPER + CTRL + M\n").unwrap();
        std::fs::write(paths.bindings(), "o.bind(\"SUPER + CTRL + M\", \"Makase\", {}) -- makase:1.0\n").unwrap();
        record_applied(&paths, key("1", "-- makase:1.0"), &[]).unwrap();
        assert_eq!(last_change(&paths).unwrap().id, "1", "this is the bug in 0.4.3");
        tighten(&paths);
        assert!(last_change(&paths).is_none());
        // The same key bound again by the user is theirs to undo.
        record_applied(&paths, key("2", "-- makase:2.0"), &[]).unwrap();
        tighten(&paths);
        assert_eq!(last_change(&paths).unwrap().id, "2");

        // A key taken from something else can be given back.
        let paths = temp_paths();
        std::fs::write(paths.state_dir.join("setup-key"), "SUPER + CTRL + M\n").unwrap();
        std::fs::write(
            paths.bindings(),
            "hl.unbind(\"SUPER + CTRL + M\") o.bind(\"SUPER + CTRL + M\", \"Makase\", {}) -- makase:1.0\n",
        )
        .unwrap();
        record_applied(&paths, key("1", "-- makase:1.0"), &[]).unwrap();
        tighten(&paths);
        assert_eq!(last_change(&paths).unwrap().id, "1");
    }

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
        record_applied(&paths, entry("b"), &[]).unwrap();
        assert!(!std::fs::read_to_string(paths.journal()).unwrap().contains("request"));
        assert_eq!(mode(&paths.journal()), 0o600);
    }

    #[test]
    fn a_torn_line_does_not_lose_the_journal() {
        let paths = temp_paths();
        record_applied(&paths, entry("a"), &[]).unwrap();
        std::fs::OpenOptions::new()
            .append(true)
            .open(paths.journal())
            .unwrap()
            .write_all(b"{\"record\":\"appl")
            .unwrap();
        assert_eq!(last_change(&paths).unwrap().id, "a");
        // The change after it is not lost with it, and neither is the next.
        record_applied(&paths, entry("b"), &[]).unwrap();
        assert_eq!(last_change(&paths).unwrap().id, "b");
        record_undone(&paths, "b").unwrap();
        assert_eq!(last_change(&paths).unwrap().id, "a");
        let text = std::fs::read_to_string(paths.journal()).unwrap();
        assert_eq!(text.lines().count(), 4, "no empty lines: {text}");
    }
}

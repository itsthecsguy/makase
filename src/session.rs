//! `makase session`: the process the text box keeps while it is open.
//!
//! A one-shot `makase ask` loads the model, reads the saved prompt state and
//! leaves, and on a laptop that was most of the wait for a plan. A session
//! does both once, as the box opens, and then answers each request with only
//! the request's own words left to read. What needs no model is answered while
//! that goes on.
//!
//! It reads one JSON object per line on standard input, never from its
//! arguments, so a request is not in the process list:
//!
//! ```text
//! {"op":"ask","seq":1,"text":"move the bar to the bottom"}
//! {"op":"drop"}
//! {"op":"go"}
//! {"op":"quit"}
//! ```
//!
//! An `ask` may add `"after"`, the id of the plan the box applied last, so
//! that "a bit more" can go on from it. See `follow`. With `"typing":true` it
//! is a version of a request that is still being typed. `typing` says how long
//! such a version waits for the next one. `go` ends that wait, because Enter
//! was pressed.
//!
//! It answers each `ask` with one of the events `makase ask` prints, and adds
//! the request's `seq` so the box can drop an answer it no longer waits for.
//! A request is not worked out when a newer one waits behind it, and stops
//! where it is when one comes in. It gets `{"event":"skipped"}`. The box sends
//! `drop` when the words on their way are no longer wanted and there are none
//! to ask about instead. That stops the request too. Neither `drop` nor `go`
//! gets an event of its own.
//!
//! A session only plans. `makase apply` and `makase undo` stay processes of
//! their own, because they must outlive the box.

use crate::action::Action;
use crate::answer::Near;
use crate::catalog::Catalog;
use crate::follow::{self, Follow};
use crate::grammar::{Lists, StaticGrammar};
use crate::lists::{self, Sources};
use crate::model::{self, Model};
use crate::setup::{self, ModelState};
use crate::system::{Paths, System};
use crate::typing::{self, Key, Pace};
use serde_json::{json, Value};
use std::io::Write;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// A line longer than this is not a request. `makase ask` reads no more
/// than this of its one line either.
pub const MAX_LINE: usize = 16 * 1024;
/// With nothing to read for this long, the session ends on its own. The box
/// ends it sooner. This is for a box that went away without saying so.
const IDLE: Duration = Duration::from_secs(120);

pub enum Got {
    Bytes(usize),
    /// Nothing came within the wait.
    Idle,
    /// The other end closed.
    End,
}

/// Where the lines come from. Standard input, or a script of them in tests.
pub trait Input {
    fn read(&mut self, buf: &mut [u8], wait: Duration) -> Got;
}

/// Standard input, read straight from the descriptor. Rust's own `Stdin`
/// keeps a buffer, and waiting on the descriptor would then sleep through a
/// line that is already in it.
pub struct Stdin;

impl Input for Stdin {
    fn read(&mut self, buf: &mut [u8], wait: Duration) -> Got {
        #[repr(C)]
        struct PollFd {
            fd: i32,
            events: i16,
            revents: i16,
        }
        // `nfds_t` is an unsigned long on Linux and an unsigned int on macOS.
        #[cfg(target_os = "macos")]
        type Count = std::os::raw::c_uint;
        #[cfg(not(target_os = "macos"))]
        type Count = std::os::raw::c_ulong;
        extern "C" {
            fn poll(fds: *mut PollFd, count: Count, timeout_ms: i32) -> i32;
            fn read(fd: i32, buf: *mut std::ffi::c_void, count: usize) -> isize;
        }
        const POLLIN: i16 = 1;
        let deadline = Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let mut fd = PollFd {
                fd: 0,
                events: POLLIN,
                revents: 0,
            };
            let ms = left.as_millis().min(i32::MAX as u128) as i32;
            // SAFETY: `fd` is one valid entry and outlives the call.
            let ready = unsafe { poll(&mut fd, 1, ms) };
            if ready < 0 {
                if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Got::End;
            }
            if ready == 0 {
                return Got::Idle;
            }
            // Readable, hung up or broken. A read tells which.
            // SAFETY: `buf` is valid for `buf.len()` bytes.
            let n = unsafe { read(0, buf.as_mut_ptr().cast(), buf.len()) };
            if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return if n > 0 { Got::Bytes(n as usize) } else { Got::End };
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Line {
    Text(String),
    /// A line over `MAX_LINE`. It was read to its end and thrown away.
    TooLong,
    Idle,
    End,
}

struct Lines<'a> {
    input: &'a mut dyn Input,
    held: Vec<u8>,
    /// Inside a line that is already too long.
    skipping: bool,
    ended: bool,
    /// When something came in last.
    heard: Instant,
}

/// What came in behind the request that is worked out.
pub enum Behind {
    Nothing,
    /// Enter was pressed on that request.
    Enter,
    /// The words of a newer one and when they came, or no words for a `drop`.
    Words(String, Instant),
}

impl Behind {
    fn is_newer(&self) -> bool {
        matches!(self, Behind::Words(..))
    }
}

/// Looks for what came in, and waits up to so long for it.
pub type Look<'a> = dyn FnMut(Duration) -> Behind + 'a;

impl<'a> Lines<'a> {
    fn new(input: &'a mut dyn Input) -> Self {
        Lines {
            input,
            held: Vec::new(),
            skipping: false,
            ended: false,
            heard: Instant::now(),
        }
    }

    /// Reads what there is, and waits up to `wait` for it. False when nothing came.
    fn read(&mut self, wait: Duration) -> bool {
        let mut buf = [0u8; 4096];
        match self.input.read(&mut buf, wait) {
            Got::Bytes(n) => {
                self.held.extend_from_slice(&buf[..n]);
                self.heard = Instant::now();
            }
            Got::Idle => return false,
            Got::End => self.ended = true,
        }
        true
    }

    /// The next line, without its newline. `idle` is how long to wait for it.
    fn next(&mut self, idle: Duration) -> Line {
        let deadline = Instant::now() + idle;
        loop {
            if let Some(at) = self.held.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.held.drain(..=at).collect();
                // The newline can arrive in the same read that takes the line past the cap.
                if std::mem::take(&mut self.skipping) || at > MAX_LINE {
                    return Line::TooLong;
                }
                return Line::Text(String::from_utf8_lossy(&line[..at]).into_owned());
            }
            if self.skipping || self.held.len() > MAX_LINE {
                self.held.clear();
                self.skipping = true;
            }
            if self.ended {
                // A last line with no newline after it still counts.
                if std::mem::take(&mut self.skipping) {
                    return Line::TooLong;
                }
                if self.held.is_empty() {
                    return Line::End;
                }
                return Line::Text(String::from_utf8_lossy(&std::mem::take(&mut self.held)).into_owned());
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || !self.read(left) {
                return Line::Idle;
            }
        }
    }
}

impl Lines<'_> {
    /// What has come in behind the line just read. Waits up to `wait` for a
    /// line. When there are several requests the last one counts.
    fn behind(&mut self, wait: Duration) -> Behind {
        let end = Instant::now() + wait;
        while !self.ended && self.held.len() <= MAX_LINE {
            let line = self.held.contains(&b'\n');
            let left = if line { Duration::ZERO } else { end.saturating_duration_since(Instant::now()) };
            if !self.read(left) {
                break;
            }
        }
        let mut lines: Vec<&[u8]> = self.held.split(|&b| b == b'\n').collect();
        if !self.ended {
            // Half a line is not one yet.
            lines.pop();
        }
        let mut found = Behind::Nothing;
        for line in lines {
            if let Some((_, words)) = asks(line) {
                found = Behind::Words(words, self.heard);
            } else if says(line, Some("drop")) {
                found = Behind::Words(String::new(), self.heard);
            } else if says(line, Some("go")) && !found.is_newer() {
                found = Behind::Enter;
            }
        }
        found
    }
}

/// The number and the words of a request, if the line is one.
fn asks(line: &[u8]) -> Option<(u64, String)> {
    let message: Value = serde_json::from_slice(line).ok()?;
    let words = crate::prompt::request(message["text"].as_str()?);
    (message["op"] == "ask").then(|| Some((message["seq"].as_u64()?, words)))?
}

/// Whether the line is one of those that are a word and nothing else.
fn says(line: &[u8], op: Option<&str>) -> bool {
    serde_json::from_slice::<Value>(line).is_ok_and(|message| message["op"].as_str() == op)
}

fn skipped(seq: Option<u64>) -> Value {
    with_seq(json!({ "event": "skipped" }), seq)
}

fn error(seq: Option<u64>, message: &str) -> Value {
    with_seq(json!({ "event": "error", "message": message }), seq)
}

fn with_seq(mut event: Value, seq: Option<u64>) -> Value {
    if let (Some(seq), Some(fields)) = (seq, event.as_object_mut()) {
        fields.insert("seq".into(), json!(seq));
    }
    event
}

/// The event for a model that is gone. A session cannot go on without one, so
/// it says so the way it does when it starts with none, and ends. The box
/// then sends the request to `makase ask`, which downloads the model.
fn model_missing() -> Value {
    json!({ "event": "setup", "need": "model", "bytes": setup::MODEL_BYTES })
}

fn needs_model(event: &Value) -> bool {
    event["event"] == "setup"
}

/// The mark to hold a set of lists under. An empty list is more likely a
/// command that failed than a desktop with no themes or fonts. `lists` keeps
/// no file of such an answer, and a session holds it for one request only:
/// with no mark, the next request asks Omarchy again.
fn mark_for(lists: &Lists, mark: Option<String>) -> Option<String> {
    if lists.themes.is_empty() || lists.fonts.is_empty() {
        None
    } else {
        mark
    }
}

/// Answers a request. The second word is the plan that was applied last, if
/// the box still shows what came of it. The third is there when the request is
/// still being typed. The last tells whether a newer one has come in. Then
/// the answer may be the error `model::STOPPED`.
type Answer<'a> = dyn FnMut(&str, Option<&str>, Option<Key>, &mut Look) -> Result<Value, String> + 'a;

/// What one line asks for: an event to print, or the end of the session.
/// `key` is called with a request that is still being typed.
fn respond(line: &str, key: impl FnOnce(&str) -> Key, answer: &mut Answer, look: &mut Look) -> Option<Value> {
    let Ok(Value::Object(message)) = serde_json::from_str::<Value>(line) else {
        return Some(error(None, "that line is not a request"));
    };
    let seq = message.get("seq").and_then(Value::as_u64);
    match message.get("op").and_then(Value::as_str) {
        Some("quit") => None,
        Some("ask") => {
            if seq.is_none() {
                return Some(error(None, "a request needs a number in `seq`"));
            }
            let Some(text) = message.get("text").and_then(Value::as_str) else {
                return Some(error(seq, "a request needs its words in `text`"));
            };
            let request = crate::prompt::request(text);
            if request.is_empty() {
                return Some(error(seq, "type what you want changed"));
            }
            // Undo changes the desktop, and a session only plans. The box
            // runs `makase undo` for these words and never sends them here.
            if crate::is_undo_request(&request) {
                return Some(error(seq, "undo is a command of its own. Run: makase undo"));
            }
            let last = message.get("after").and_then(Value::as_str);
            let typing = (message.get("typing") == Some(&Value::Bool(true))).then(|| key(&request));
            Some(match answer(&request, last, typing, look) {
                // Not an answer to the request, so it carries no number.
                Ok(event) if needs_model(&event) => event,
                Ok(event) => with_seq(event, seq),
                Err(message) if message == model::STOPPED => skipped(seq),
                Err(message) => error(seq, &message),
            })
        }
        _ => Some(error(seq, "a line needs `op` to be `ask`, `drop`, `go` or `quit`")),
    }
}

/// Reads requests and writes one event for each, until `quit`, the end of
/// the input, or `idle` with nothing to read.
pub fn serve(input: &mut dyn Input, out: &mut dyn Write, idle: Duration, answer: &mut Answer) {
    let mut lines = Lines::new(input);
    let mut pace = Pace::new();
    loop {
        let event = match lines.next(idle) {
            Line::Idle | Line::End => return,
            Line::TooLong => error(None, "that request is too long"),
            // There is no request that these are about.
            Line::Text(line) if line.trim().is_empty() || [Some("drop"), Some("go")].iter().any(|op| says(line.as_bytes(), *op)) => continue,
            // Typing goes on while a request is worked out. On a slow machine
            // every version of the text would be answered in turn, and the
            // one on screen last.
            Line::Text(line) => match asks(line.as_bytes()) {
                Some((seq, _)) if lines.behind(Duration::ZERO).is_newer() => skipped(Some(seq)),
                _ => {
                    let at = lines.heard;
                    match respond(&line, |text| pace.key(at, text.chars().count()), answer, &mut |wait| lines.behind(wait)) {
                        Some(event) => event,
                        None => return,
                    }
                }
            },
        };
        // The box may be gone. Then there is no one left to answer.
        if writeln!(out, "{event}").and_then(|()| out.flush()).is_err() {
            return;
        }
        if needs_model(&event) {
            return;
        }
    }
}

/// Every preview is a plan, and typing makes a few before one is applied.
const KEPT_PLANS: usize = 16;

/// The actions of the plan `last`. It moves to the end, because every letter
/// of "a bit more" can make a plan, and enough of them would push it out.
fn applied<'a>(planned: &'a mut Vec<(String, Vec<Action>)>, last: &str) -> Option<&'a [Action]> {
    let at = planned.iter().position(|(id, _)| id == last)?;
    let plan = planned.remove(at);
    planned.push(plan);
    planned.last().map(|(_, actions)| actions.as_slice())
}

/// False when the words alone say what is meant. `last` is the plan that was
/// applied last, one of `planned`.
fn is_for_model(request: &str, last: Option<&str>, planned: &[(String, Vec<Action>)], lists: &Lists, catalog: &Catalog) -> bool {
    let before = last.and_then(|last| planned.iter().find(|(id, _)| id == last));
    let goes_on = before.is_some_and(|(_, actions)| follow::follow(request, actions).is_some());
    !goes_on && !crate::is_shortcut(request, lists, catalog)
}

/// What takes a while to get ready, and what a theme by name, a slash command
/// and most questions can do without.
struct Loaded {
    model: Model,
    near: Near,
}

/// Loads the model and reads the fixed part of the prompt while the session
/// answers what needs neither. That part comes from its saved state if there
/// is one. After a theme or a font has arrived it is read anew, which takes
/// seconds with a long list.
///
/// If it fails, the thread ends the process, as the session is of no use
/// then. The box goes on with `makase ask`.
fn load(paths: Paths, lists: Lists) -> Result<Receiver<Loaded>, String> {
    let (hand_over, loading) = channel();
    let work = move || {
        let read = Model::open(Some(&paths)).and_then(|model| model.prime(&lists).map(|_| model));
        let model = read.unwrap_or_else(|why| crate::fail(&why));
        let _ = hand_over.send(Loaded { model, near: Near::soon() });
    };
    // As much stack as the main thread has, where llama.cpp runs otherwise. A
    // thread gets a quarter of that if nothing is said.
    let thread = std::thread::Builder::new().stack_size(8 << 20);
    thread.spawn(work).map_err(|why| format!("could not start loading the model: {why}"))?;
    Ok(loading)
}

/// Waits for the model, but not once the typing has moved past the request.
fn wait_for(loading: &Receiver<Loaded>, newer: &mut dyn FnMut() -> bool) -> Result<Loaded, String> {
    loop {
        match loading.recv_timeout(Duration::from_millis(5)) {
            Ok(loaded) => return Ok(loaded),
            Err(RecvTimeoutError::Timeout) if newer() => return Err(model::STOPPED.into()),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err("the model could not be loaded".into()),
        }
    }
}

/// Everything a request needs that outlasts it.
struct Desk<'a> {
    sys: &'a dyn System,
    paths: Paths,
    sources: Sources,
    mark: Option<String>,
    catalog: Catalog,
    lists: Lists,
    /// Made for the first request that needs it, once the model is there. Its
    /// form depends on the model.
    grammar: Option<StaticGrammar>,
    /// Where the model comes from, once.
    loading: Receiver<Loaded>,
    loaded: Option<Loaded>,
    /// What the last few plans would change, by their ids.
    planned: Vec<(String, Vec<Action>)>,
    stamp: Option<(std::path::PathBuf, u64, std::time::SystemTime)>,
}

impl<'a> Desk<'a> {
    fn open(sys: &'a dyn System, paths: Paths) -> Result<Self, String> {
        let sources = Sources::from_env(&paths);
        let mark = sources.mark();
        let read = lists::read_at(sys, &paths, mark.clone())?;
        let stamp = model::stamp();
        Ok(Desk {
            sys,
            sources,
            mark: mark_for(&read.lists, mark),
            grammar: None,
            loading: load(paths.clone(), read.lists.clone())?,
            loaded: None,
            catalog: read.catalog,
            lists: read.lists,
            planned: Vec::new(),
            stamp,
            paths,
        })
    }

    fn answer(&mut self, request: &str, last: Option<&str>, typing: Option<Key>, look: &mut Look) -> Result<Value, String> {
        if typing.is_some_and(|key| self.is_typed_on(request, last, &key, look)) {
            return Err(model::STOPPED.into());
        }
        let event = self.event(request, last, &mut || look(Duration::ZERO).is_newer())?;
        // Kept for a follow-up. The plan itself is gone once it is applied.
        if let Some(plan) = event["id"].as_str().and_then(|id| crate::plan::load(&self.paths, id).ok()) {
            self.planned.push((plan.id.clone(), plan.actions()));
            let extra = self.planned.len().saturating_sub(KEPT_PLANS);
            self.planned.drain(..extra);
        }
        Ok(event)
    }

    /// Waits for the next key as long as this version of a request is worth.
    /// True when there was one. In the middle of a word the model reads ahead
    /// meanwhile, and goes on with that while the keys fit what it reads.
    fn is_typed_on(&mut self, request: &str, last: Option<&str>, key: &Key, look: &mut Look) -> bool {
        let wait = key.wait(request, &self.lists);
        let for_model = |words: &str| is_for_model(words, last, &self.planned, &self.lists, &self.catalog);
        if wait.is_zero() || !key.is_fast() && !for_model(request) {
            return false;
        }
        // Reading a request that takes no model would only be in its way.
        let guess = typing::finished(request, &self.lists).filter(|guess| !key.is_fast() && for_model(guess));
        if self.loaded.is_none() {
            self.loaded = self.loading.try_recv().ok();
        }
        // With no model yet there is nothing to read ahead with.
        if let (Some(guess), Some(Loaded { model, .. })) = (guess, &self.loaded) {
            let grammar = self.grammar.get_or_insert_with(|| StaticGrammar::of(model.wire_version(), &self.lists));
            let mut stop = || match look(Duration::ZERO) {
                Behind::Nothing => key.at.elapsed() >= wait,
                Behind::Words(words, at) if !words.is_empty() && guess.starts_with(&words) => words != guess && at.elapsed() >= wait,
                Behind::Enter | Behind::Words(..) => true,
            };
            model.unless(&mut stop, || {
                crate::answer::read_ahead(&guess, model, &self.lists, grammar, &self.paths);
            });
        }
        look(wait.saturating_sub(key.at.elapsed())).is_newer()
    }

    fn event(&mut self, request: &str, last: Option<&str>, newer: &mut dyn FnMut() -> bool) -> Result<Value, String> {
        let started = Instant::now();
        // A theme, a font or an Omarchy update that arrived since the last
        // request. An unreadable mark means asking Omarchy, as `ask` does.
        let mark = self.sources.mark();
        let kept = mark.is_some() && mark == self.mark;
        if !kept {
            let read = lists::read_at(self.sys, &self.paths, mark.clone())?;
            self.grammar = None;
            self.catalog = read.catalog;
            self.mark = mark_for(&read.lists, mark);
            self.lists = read.lists;
        }
        let listed = Instant::now();
        let before = last.and_then(|last| applied(&mut self.planned, last));
        match before.and_then(|actions| follow::follow(request, actions)) {
            Some(Follow::Actions(actions)) => return crate::outcome(&actions, &self.catalog, self.sys),
            Some(Follow::Say(text)) => return Ok(crate::answer::answer(text)),
            None => {}
        }
        if let Some(event) = crate::shortcut(request, &self.lists, &self.catalog, self.sys)? {
            crate::report_timing(&crate::model::Timing::default(), kept, [started, listed, listed, Instant::now()]);
            return Ok(event);
        }
        if self.loaded.is_none() {
            self.loaded = self.loading.try_recv().ok();
        }
        let Loaded { model, near } = match &mut self.loaded {
            Some(loaded) => loaded,
            None => {
                if let Some(event) = crate::told_by_desktop(request, &self.lists, self.sys, &self.paths) {
                    return Ok(event);
                }
                self.loaded.insert(wait_for(&self.loading, newer)?)
            }
        };
        // The model `makase setup` or an update put in place of this one. It
        // may write another reply form, so the grammar is made again for it.
        let stamp = model::stamp();
        if stamp != self.stamp {
            // Removed, by `makase setup --remove` or by hand, or replaced by
            // a file Makase never shipped, which counts as missing and is
            // not loaded. `makase ask` starts the download, and a session
            // does not.
            if matches!(setup::model_state(), ModelState::Missing) {
                return Ok(model_missing());
            }
            *model = Model::open(Some(&self.paths))?;
            self.grammar = None;
            self.stamp = stamp;
        }
        let loaded = Instant::now();
        let mut desk = crate::answer::Desk {
            model,
            lists: &self.lists,
            grammar: self.grammar.get_or_insert_with(|| StaticGrammar::of(model.wire_version(), &self.lists)),
            catalog: &self.catalog,
            sys: self.sys,
            near,
        };
        let (event, timing) = model.unless(newer, || desk.answer(request))?;
        crate::report_timing(&timing, kept, [started, listed, loaded, Instant::now()]);
        Ok(event)
    }
}

/// `makase session [--idle-secs N]`.
pub fn run(args: &[String], sys: &dyn System) -> Result<(), String> {
    let idle = match args {
        [] => IDLE,
        [flag, secs] if flag == "--idle-secs" => Duration::from_secs(
            secs.parse::<u64>()
                .ok()
                .filter(|n| (1..=86_400).contains(n))
                .ok_or("--idle-secs takes a number of seconds")?,
        ),
        _ => return Err("usage: makase session [--idle-secs N]".into()),
    };
    let paths = Paths::from_env()?;
    match setup::model_state() {
        ModelState::Missing => {
            // The box answers this as it answers the same event from `ask`:
            // it downloads the model, and until then it asks without a session.
            println!("{}", model_missing());
            return Ok(());
        }
        ModelState::Earlier => setup::fetch_in_background(),
        ModelState::Current => {}
    }
    setup::check_for_updates_in_background(&paths);
    let mut desk = Desk::open(sys, paths)?;
    // Not locked for good. The thread that loads the model says so if it fails.
    let mut stdout = std::io::stdout();
    serve(&mut Stdin, &mut stdout, idle, &mut |request, last, typing, look| {
        desk.answer(request, last, typing, look)
    });
    // Told to leave early, it still reads to the end. The next box needs that
    // part, and leaving now would free memory the other thread works on.
    if desk.loaded.is_none() {
        let _ = desk.loading.recv();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hands out its chunks one read at a time, then goes quiet or ends.
    struct Script {
        chunks: Vec<Vec<u8>>,
        then_idle: bool,
        /// How many looks without a wait find nothing before the next chunk.
        looks: usize,
    }

    impl Script {
        fn of(chunks: &[&str]) -> Self {
            Script {
                chunks: chunks.iter().rev().map(|c| c.as_bytes().to_vec()).collect(),
                then_idle: false,
                looks: usize::MAX,
            }
        }
    }

    impl Input for Script {
        fn read(&mut self, buf: &mut [u8], wait: Duration) -> Got {
            // Each chunk comes a while after the one before it.
            if wait.is_zero() && self.looks > 0 {
                self.looks -= 1;
                return Got::Idle;
            }
            match self.chunks.pop() {
                Some(chunk) if chunk.len() > buf.len() => {
                    buf.copy_from_slice(&chunk[..buf.len()]);
                    self.chunks.push(chunk[buf.len()..].to_vec());
                    Got::Bytes(buf.len())
                }
                Some(chunk) => {
                    buf[..chunk.len()].copy_from_slice(&chunk);
                    Got::Bytes(chunk.len())
                }
                None if self.then_idle => Got::Idle,
                None => Got::End,
            }
        }
    }

    /// Runs a session over `script` with a stand-in for the model. Returns
    /// the events printed and the requests the stand-in was asked.
    fn session(mut script: Script) -> (Vec<Value>, Vec<String>) {
        let mut out = Vec::new();
        let mut asked = Vec::new();
        serve(&mut script, &mut out, Duration::from_secs(5), &mut |request, _, _, _| {
            asked.push(request.to_string());
            if request.contains("fail") {
                return Err("the model failed on the request".into());
            }
            Ok(json!({ "event": "question", "text": format!("heard {request}") }))
        });
        let events = String::from_utf8(out).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        (events, asked)
    }

    fn ask(seq: u64, text: &str) -> String {
        format!("{}\n", json!({ "op": "ask", "seq": seq, "text": text }))
    }

    #[test]
    fn each_request_gets_one_event_with_its_seq() {
        let (events, asked) = session(Script::of(&[&ask(1, "move the bar"), &ask(2, "tokyo night"), "{\"op\":\"quit\"}\n", &ask(3, "never read")]));
        assert_eq!(asked, ["move the bar", "tokyo night"]);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0], json!({ "event": "question", "text": "heard move the bar", "seq": 1 }));
        assert_eq!(events[1]["seq"], 2);
    }

    #[test]
    fn a_request_split_by_the_pipe_is_read_whole() {
        let line = ask(9, "a request in three pieces");
        let (events, asked) = session(Script::of(&[&line[..5], &line[5..20], &line[20..]]));
        assert_eq!(asked, ["a request in three pieces"]);
        assert_eq!(events[0]["seq"], 9);
    }

    #[test]
    fn only_the_newest_of_the_waiting_requests_is_worked_out() {
        let burst: String = (1..=5).map(|n| ask(n, &format!("version {n}"))).collect();
        let (events, asked) = session(Script::of(&[&burst, &ask(6, "later")]));
        assert_eq!(asked, ["version 5", "later"]);
        assert_eq!(events.len(), 6, "each still gets its one event");
        assert_eq!(events[0], json!({ "event": "skipped", "seq": 1 }));

        // Only a request takes the place of a request.
        let (_, asked) = session(Script::of(&[&format!("{}{}", ask(1, "one"), "{\"op\":\"quit\"}\n")]));
        assert_eq!(asked, ["one"]);
        let (_, asked) = session(Script::of(&[&format!("{}{}", ask(1, "one"), "{\"op\":\"ask\",\"seq\":2}\n")]));
        assert_eq!(asked, ["one"]);
        // Half a line is not one yet.
        let two = ask(2, "two");
        let (_, asked) = session(Script::of(&[&format!("{}{}", ask(1, "one"), &two[..9]), &two[9..]]));
        assert_eq!(asked, ["one", "two"]);
    }

    /// A session whose requests each take ten looks at what has come in since.
    /// The second line comes after three.
    fn overtaken(first: &str, second: &str) -> Vec<Value> {
        let mut script = Script::of(&[first, second]);
        script.looks = 3;
        let mut out = Vec::new();
        serve(&mut script, &mut out, Duration::from_secs(5), &mut |request, _, _, look| {
            if (0..10).any(|_| look(Duration::ZERO).is_newer()) {
                return Err(model::STOPPED.into());
            }
            Ok(json!({ "event": "question", "text": request }))
        });
        String::from_utf8(out).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect()
    }

    #[test]
    fn only_a_newer_request_stops_the_one_that_runs() {
        let two = ask(2, "two");
        for second in ["{\"op\":\"quit\"}\n", "{\"op\":\"ask\",\"seq\":2}\n", "not json\n", "\n", &two[..9]] {
            let events = overtaken(&ask(1, "one"), second);
            assert_eq!(events[0], json!({ "event": "question", "text": "one", "seq": 1 }), "{second:?}");
        }
        // Nor does the end of the input: `makase session < file`.
        assert_eq!(overtaken(&ask(1, "one"), "")[0]["event"], "question");

        let events = overtaken(&ask(1, "one"), &two);
        assert_eq!(events[0], json!({ "event": "skipped", "seq": 1 }));
        assert_eq!(events[1], json!({ "event": "question", "text": "two", "seq": 2 }));
        assert_eq!(events.len(), 2);
    }

    #[test]
    fn a_key_stops_the_request_that_runs_before_there_is_a_newer_one() {
        let drop = "{\"op\":\"drop\"}\n";
        assert_eq!(overtaken(&ask(1, "one"), drop), [json!({ "event": "skipped", "seq": 1 })]);
        // One that comes after the answer says nothing and stops nothing.
        let (events, asked) = session(Script::of(&[&ask(1, "one"), drop, &ask(2, "two"), drop, drop]));
        assert_eq!(events.len(), 2);
        assert_eq!(asked, ["one", "two"]);
    }

    #[test]
    fn a_version_that_waits_for_the_next_key_hears_of_enter_and_of_newer_words() {
        let typed = |seq: u64, text: &str| format!("{}\n", json!({ "op": "ask", "seq": seq, "text": text, "typing": true }));
        let heard = |script: &[&str]| {
            let mut heard = Vec::new();
            let answer = &mut |request: &str, _: Option<&str>, typing: Option<Key>, look: &mut Look| {
                heard.push(match look(Duration::from_secs(5)) {
                    _ if typing.is_none() => format!("{request}: not typing"),
                    Behind::Nothing => format!("{request}: nothing"),
                    Behind::Enter => format!("{request}: enter"),
                    Behind::Words(words, _) => format!("{request}: {words}"),
                });
                Ok(json!({ "event": "question", "text": request }))
            };
            let mut out = Vec::new();
            serve(&mut Script::of(script), &mut out, Duration::from_secs(5), answer);
            assert!(!String::from_utf8(out).unwrap().contains("error"), "{script:?}");
            heard
        };
        let (go, drop) = ("{\"op\":\"go\",\"seq\":0}\n", "{\"op\":\"drop\"}\n");
        assert_eq!(heard(&[&typed(1, "move the b"), go]), ["move the b: enter"]);
        assert_eq!(heard(&[&typed(1, "move the b"), drop]), ["move the b: "]);
        assert_eq!(heard(&[&typed(1, "move the b")]), ["move the b: nothing"]);
        assert_eq!(heard(&[&ask(1, "move the bar")]), ["move the bar: not typing"]);
        // The newest words count, and Enter was for the ones before it.
        let more = [typed(2, "move the ba"), typed(3, "move the  bar "), go.into()].concat();
        assert_eq!(heard(&[&typed(1, "move the b"), &more])[0], "move the b: move the bar");
    }

    #[test]
    fn the_applied_plan_is_kept_through_a_long_follow_up() {
        let plan = |id: &str| (id.to_string(), vec![Action::Unbind { keys: format!("SUPER + {id}") }]);
        let mut planned = vec![plan("a"), plan("b")];
        assert_eq!(applied(&mut planned, "x"), None);
        for n in 0..3 * KEPT_PLANS {
            assert_eq!(applied(&mut planned, "a"), Some(plan("a").1.as_slice()), "{n}");
            planned.push(plan(&n.to_string()));
            let extra = planned.len().saturating_sub(KEPT_PLANS);
            planned.drain(..extra);
        }
        assert_eq!(applied(&mut planned, "b"), None, "one nobody goes on from is dropped");
    }

    #[test]
    fn words_that_say_it_all_need_no_model() {
        let catalog = Catalog::from_json(include_str!("../tests/fixtures/commands-4.5.0.json")).unwrap();
        let lists = Lists {
            themes: vec!["Tokyo Night".into()],
            fonts: Vec::new(),
        };
        let argv = ["audio", "output", "volume", "raise"].map(String::from).to_vec();
        let planned = [("louder".to_string(), vec![Action::Cmd { argv }])];
        let needs = |request: &str, last: Option<&str>| is_for_model(request, last, &planned, &lists, &catalog);
        for text in ["a bit more", "a bit less", "no, more"] {
            assert!(!needs(text, Some("louder")), "{text}");
            assert!(needs(text, None) && needs(text, Some("gone")), "nothing to go on from: {text}");
        }
        for text in ["tokyo night", "/theme tokyo", "/settings"] {
            assert!(!needs(text, None), "{text}");
        }
        assert!(needs("move the bar", Some("louder")));
    }

    #[test]
    fn a_last_line_without_a_newline_is_answered() {
        let line = ask(4, "no newline");
        let (events, asked) = session(Script::of(&[line.trim_end()]));
        assert_eq!(asked, ["no newline"]);
        assert_eq!(events[0]["seq"], 4);
    }

    #[test]
    fn the_session_ends_on_quit_on_end_of_input_and_when_idle() {
        let (events, asked) = session(Script::of(&["{\"op\":\"quit\"}\n"]));
        assert!(events.is_empty() && asked.is_empty());
        let (events, _) = session(Script::of(&[]));
        assert!(events.is_empty());
        let mut quiet = Script::of(&[&ask(1, "one")]);
        quiet.then_idle = true;
        let (events, _) = session(quiet);
        assert_eq!(events.len(), 1, "it answers what came and then leaves");
    }

    #[test]
    fn the_wait_for_a_line_runs_out_even_when_bytes_keep_coming() {
        struct Drip;
        impl Input for Drip {
            fn read(&mut self, buf: &mut [u8], _wait: Duration) -> Got {
                std::thread::sleep(Duration::from_millis(5));
                buf[0] = b'x';
                Got::Bytes(1)
            }
        }
        let mut drip = Drip;
        let mut lines = Lines::new(&mut drip);
        assert_eq!(lines.next(Duration::from_millis(40)), Line::Idle);
    }

    #[test]
    fn lines_that_are_not_requests_get_an_error_and_the_session_goes_on() {
        let script = Script::of(&[
            "not json\n",
            "[1,2]\n",
            "\n",
            "   \n",
            "{\"op\":\"dance\",\"seq\":3}\n",
            "{\"seq\":4,\"text\":\"no op\"}\n",
            "{\"op\":\"ask\",\"text\":\"no seq\"}\n",
            "{\"op\":\"ask\",\"seq\":-1,\"text\":\"bad seq\"}\n",
            "{\"op\":\"ask\",\"seq\":\"6\",\"text\":\"seq as text\"}\n",
            "{\"op\":\"ask\",\"seq\":7}\n",
            "{\"op\":\"ask\",\"seq\":8,\"text\":5}\n",
            "{\"op\":\"ask\",\"seq\":9,\"text\":\"   \"}\n",
            &ask(10, "still here"),
        ]);
        let (events, asked) = session(script);
        assert_eq!(asked, ["still here"], "nothing else may reach the model");
        assert_eq!(events.len(), 11, "blank lines get no answer: {events:?}");
        for event in &events[..10] {
            assert_eq!(event["event"], "error", "{event}");
            assert!(event["message"].as_str().is_some_and(|m| !m.is_empty()));
        }
        // A line with a usable seq gets it back. The rest have none to give.
        let seqs: Vec<Option<u64>> = events.iter().map(|e| e["seq"].as_u64()).collect();
        assert_eq!(seqs, [None, None, Some(3), Some(4), None, None, None, Some(7), Some(8), Some(9), Some(10)]);
        assert_eq!(events[9]["message"], "type what you want changed");
        assert_eq!(events[10]["event"], "question");
    }

    #[test]
    fn a_line_past_the_cap_is_dropped_whole() {
        let long = format!("{{\"op\":\"ask\",\"seq\":1,\"text\":\"{}\"}}\n", "a".repeat(MAX_LINE + 10));
        let (events, asked) = session(Script::of(&[&long, &ask(2, "after the long one")]));
        assert_eq!(asked, ["after the long one"]);
        assert_eq!(events[0], json!({ "event": "error", "message": "that request is too long" }));
        assert_eq!(events[1]["seq"], 2);

        // The same when it never ends in a newline.
        let (events, asked) = session(Script::of(&[long.trim_end()]));
        assert!(asked.is_empty());
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["message"], "that request is too long");

        // A line of exactly the cap is read.
        let pad = MAX_LINE - ask(3, "").len() + 1;
        let fits = ask(3, &"b".repeat(pad));
        assert_eq!(fits.len() - 1, MAX_LINE);
        let (events, asked) = session(Script::of(&[&fits]));
        assert_eq!(asked.len(), 1);
        assert_eq!(events[0]["seq"], 3);
    }

    #[test]
    fn a_request_is_cleaned_like_one_from_ask() {
        let long = "word ".repeat(200);
        let (_, asked) = session(Script::of(&[&ask(1, "  Move   the\tbar  "), &ask(2, &long)]));
        assert_eq!(asked[0], crate::prompt::request("  Move   the\tbar  "));
        assert_eq!(asked[1], crate::prompt::request(&long));
        assert!(asked[1].chars().count() <= crate::prompt::MAX_REQUEST);
    }

    #[test]
    fn undo_never_runs_in_a_session() {
        let script = Script::of(&[
            &ask(1, "undo"),
            &ask(2, "Undo that!"),
            &ask(3, "revert the last change."),
            &ask(4, "/undo"),
            &ask(5, "undo border"),
        ]);
        let (events, asked) = session(script);
        assert_eq!(asked, ["undo border"], "only a request that is not undo reaches the model");
        for event in &events[..4] {
            assert_eq!(event["event"], "error");
            assert!(event["message"].as_str().unwrap().contains("makase undo"));
        }
        assert_eq!(events[4]["event"], "question");
    }

    #[test]
    fn a_model_that_went_missing_ends_the_session_with_the_setup_event() {
        let mut out = Vec::new();
        let mut asked = 0;
        let mut script = Script::of(&[&ask(1, "move the bar"), &ask(2, "tokyo night"), &ask(3, "never read")]);
        serve(&mut script, &mut out, Duration::from_secs(5), &mut |request, _, _, _| {
            asked += 1;
            if asked == 2 {
                return Ok(model_missing());
            }
            Ok(json!({ "event": "question", "text": format!("heard {request}") }))
        });
        let events: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(asked, 2);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0]["seq"], 1);
        // As at the start of a session with no model: no `seq`, which the box
        // reads as "ask without a session".
        assert_eq!(events[1], json!({ "event": "setup", "need": "model", "bytes": setup::MODEL_BYTES }));
    }

    #[test]
    fn lists_with_an_empty_one_are_asked_for_again() {
        let lists = |themes: &[&str], fonts: &[&str]| Lists {
            themes: themes.iter().map(|t| t.to_string()).collect(),
            fonts: fonts.iter().map(|f| f.to_string()).collect(),
        };
        let mark = Some("mark".to_string());
        assert_eq!(mark_for(&lists(&["Nord"], &["Hack Nerd Font"]), mark.clone()), mark);
        assert_eq!(mark_for(&lists(&[], &["Hack Nerd Font"]), mark.clone()), None);
        assert_eq!(mark_for(&lists(&["Nord"], &[]), mark.clone()), None);
        assert_eq!(mark_for(&lists(&["Nord"], &["Hack Nerd Font"]), None), None);
    }

    #[test]
    fn a_failed_request_is_an_error_event_and_not_the_end() {
        let (events, _) = session(Script::of(&[&ask(1, "fail this one"), &ask(2, "and this works")]));
        assert_eq!(events[0], json!({ "event": "error", "message": "the model failed on the request", "seq": 1 }));
        assert_eq!(events[1]["event"], "question");
    }

    #[test]
    fn the_session_stops_when_no_one_reads_its_answers() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut asked = 0;
        let mut script = Script::of(&[&ask(1, "one"), &ask(2, "two")]);
        serve(&mut script, &mut Closed, Duration::from_secs(5), &mut |_, _, _, _| {
            asked += 1;
            Ok(json!({ "event": "question", "text": "x" }))
        });
        assert_eq!(asked, 1);
    }

    /// The model of this build is empty, so it can be handed over at will.
    #[cfg(not(feature = "llama"))]
    #[test]
    fn what_needs_no_model_is_answered_while_it_loads() {
        use crate::system::fake::{temp_paths, FakeSystem};
        let sys = FakeSystem::default();
        sys.reply("omarchy commands --all --json", crate::catalog::tests::FIXTURE);
        sys.reply("omarchy theme list", "Nord\nTokyo Night\n");
        sys.reply("omarchy font list", "Hack Nerd Font\n");
        sys.reply("omarchy theme current", "Nord\n");
        let paths = temp_paths();
        let read = lists::read_at(&sys, &paths, None).unwrap();
        let (hand_over, loading) = channel();
        let mut desk = Desk {
            sys: &sys,
            // With no folder to look at there is no mark, and each request
            // asks for the lists again.
            sources: Sources {
                bin: None,
                themes: Vec::new(),
                fonts: Vec::new(),
            },
            paths,
            mark: None,
            catalog: read.catalog,
            lists: read.lists,
            grammar: None,
            loading,
            loaded: None,
            planned: Vec::new(),
            stamp: model::stamp(),
        };
        let mut still = |_: Duration| Behind::Nothing;
        assert_eq!(desk.answer("what theme is this", None, None, &mut still).unwrap()["text"], "The theme is Nord.");
        let themes = desk.answer("/themes", None, None, &mut still).unwrap();
        assert!(themes["text"].as_str().unwrap().contains("Tokyo Night"), "{themes}");
        // A theme that arrives in that time is known at once.
        sys.once("omarchy theme list", "Nord\nWhite\n");
        let themes = desk.answer("/themes", None, None, &mut still).unwrap();
        assert!(themes["text"].as_str().unwrap().contains("White"), "{themes}");

        // The rest waits for the model, but not once the typing has moved on.
        let mut looks = 0;
        let mut newer = |_: Duration| {
            looks += 1;
            if looks == 3 {
                Behind::Words(String::new(), Instant::now())
            } else {
                Behind::Nothing
            }
        };
        assert_eq!(desk.answer("move the bar to the bottom", None, None, &mut newer).unwrap_err(), model::STOPPED);
        let near = Near::later();
        hand_over.send(Loaded { model: Model, near }).unwrap();
        let why = desk.answer("move the bar to the bottom", None, None, &mut still).unwrap_err();
        assert!(why.contains("no model in it"), "{why}");
    }
}

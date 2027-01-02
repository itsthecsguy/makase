//! `makase session`: the process the text box keeps while it is open.
//!
//! A one-shot `makase ask` loads the model, reads the saved prompt state and
//! leaves, and on a laptop that was most of the wait for a plan. A session
//! does both once, as the box opens, and then answers each request with only
//! the request's own words left to read.
//!
//! It starts in two halves. The first reads the lists and the apps, which takes
//! a few milliseconds, and answers what needs no model. A thread loads the
//! model meanwhile, and a request that needs it waits until it is there.
//!
//! It reads one JSON object per line on standard input, never from its
//! arguments, so a request is not in the process list:
//!
//! ```text
//! {"op":"ask","seq":1,"text":"move the bar to the bottom"}
//! {"op":"drop"}
//! {"op":"go"}
//! {"op":"pick","seq":2,"of":1,"row":0}
//! {"op":"missed","text":"make it cozy","why":"not_taken","near":[]}
//! {"op":"quit"}
//! ```
//!
//! `waits` asks whether a change of the screen waits to be kept, for a box that was
//! opened after it was made. Only then is there an event, `waits`, with the plan's id
//! and the seconds that are left.
//!
//! An `ask` may add `"after"`, the id of the plan the box applied last, so
//! that "a bit more" can go on from it. See `follow`. With `"typing":true` it
//! is a version of a request that is still being typed. `typing` says how long
//! such a version waits for the next one. `go` ends that wait, because Enter
//! was pressed.
//!
//! With `"rows":3` an `ask` also wants up to three rows for its words. They
//! come first, in an event of their own, `matches`. A version that waits for the
//! next key has its rows already. When the model starts at once, they come right
//! before its plan, or after 120 ms, because drawing them slows it down.
//!
//! It answers each `ask` with one of the events `makase ask` prints, and adds
//! the request's `seq` so the box can drop an answer it no longer waits for.
//! A request is not worked out when a newer one waits behind it, and stops
//! where it is when one comes in. It gets `{"event":"skipped"}`. The box sends
//! `drop` when the words on their way are no longer wanted and there are none
//! to ask about instead. That stops the request too. Neither `drop` nor `go`
//! gets an event of its own.
//!
//! `pick` takes a row by its place among the last rows of the request `of`, and
//! is answered as an `ask` is. It stops the request that is worked out, because
//! the user has chosen. Rows that are gone give `skipped`. `missed` says that
//! the user gave up on a request, and gets no event. While the list of those is
//! on, each event that ends a request has `"misses":true`.
//!
//! A few answers wait for Enter, because they are private or take long. A
//! request that is still typed gets `on_enter` in place of one, with the words
//! to show meanwhile, and the box asks again without `typing`. A private answer
//! has `"secret":true`, and the box keeps it nowhere. The session goes on
//! reading while it waits for such an answer.
//!
//! After a question of Makase's, such as "Which way?", the next request may be
//! the answer. The event has `"asks":true`, and the box selects its words, so
//! that the answer takes their place. One event of a session may have a sentence in `also`, which is
//! about something that ended without Makase, and not about the request.
//!
//! A session only plans. `makase apply` and `makase undo` stay processes of
//! their own, because they must outlive the box.

use crate::action::Action;
use crate::answer::{By, Near};
use crate::apps::Shelf;
use crate::cards::{self, Basis, Card, Evidence, Here, Read, Reading, Slot, Way};
use crate::catalog::Catalog;
use crate::facts;
use crate::find::{self, Row};
use crate::follow::{self, Follow};
use crate::grammar::{Lists, StaticGrammar};
use crate::journal;
use crate::lists::{self, Sources};
use crate::misses::{self, Why};
use crate::model::{self, Model, Timing};
use crate::pick;
use crate::rows::Rows;
use crate::screen;
use crate::setup::{self, ModelState};
use crate::slot::{self, Took};
use crate::system::{Paths, RealSystem, StopsReads, System, Told};
use crate::talkback::{self, Completed, Open};
use crate::timers;
use crate::typing::{self, Key, Pace};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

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
    /// The last look at what has come in.
    looked: Instant,
}

/// What came in behind the request that is worked out.
pub enum Behind {
    Nothing,
    /// Enter was pressed on that request.
    Enter,
    /// The words of a newer one and when they came, or no words for a `drop`
    /// or a `pick`.
    Words(String, Instant),
}

impl Behind {
    fn is_newer(&self) -> bool {
        matches!(self, Behind::Words(..))
    }

    /// Whether the answer to `request` is of no use any more. A space behind it
    /// asks for the same words again, and the reply to them is kept.
    fn is_other_than(&self, request: &str) -> bool {
        matches!(self, Behind::Words(words, _) if words != request)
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
            looked: Instant::now(),
        }
    }

    /// Reads what there is, and waits up to `wait` for it. False when nothing came.
    fn read(&mut self, wait: Duration) -> bool {
        let mut buf = [0u8; 4096];
        let start = Instant::now();
        let got = self.input.read(&mut buf, wait);
        let now = Instant::now();
        let before = std::mem::replace(&mut self.looked, now);
        match got {
            Got::Bytes(n) => {
                self.held.extend_from_slice(&buf[..n]);
                // What is there already may have come right after the last
                // look. Nobody looks while a command of Omarchy's runs.
                self.heard = if now - start < Duration::from_millis(1) { before } else { now };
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
    /// line. When there are several requests the last one counts. A `missed` is
    /// about an earlier request, so the wait goes on behind it.
    fn behind(&mut self, wait: Duration) -> Behind {
        let end = Instant::now() + wait;
        while !self.ended && self.held.len() <= MAX_LINE {
            let mut lines = self.held.split_inclusive(|&b| b == b'\n').filter(|line| line.ends_with(b"\n"));
            let counts = lines.any(|line| !says(line, Some("missed")) && !says(line, Some("waits")));
            let left = if counts { Duration::ZERO } else { end.saturating_duration_since(Instant::now()) };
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
            } else if picks(line).is_some() || says(line, Some("drop")) {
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

/// The number of a pick, if the line is one.
fn picks(line: &[u8]) -> Option<u64> {
    let message: Value = serde_json::from_slice(line).ok()?;
    (message["op"] == "pick").then(|| message["seq"].as_u64())?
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
/// no file of such an answer, and a session holds it only until it looks
/// again: with no mark, it then asks Omarchy.
fn mark_for(lists: &Lists, mark: Option<String>) -> Option<String> {
    if lists.themes.is_empty() || lists.fonts.is_empty() {
        None
    } else {
        mark
    }
}

/// A request of the box.
pub struct Asked<'a> {
    pub seq: u64,
    pub text: &'a str,
    /// The plan that was applied last, if the box still shows what came of it.
    pub after: Option<&'a str>,
    /// There when the request is still being typed.
    pub typing: Option<Key>,
    /// How many rows the box wants to show for it. 0 for a box without them.
    pub rows: usize,
}

/// Sends an event that comes before the one that ends a request.
pub type Tell<'a> = dyn FnMut(Value) + 'a;

/// What a session does for the box.
pub trait Answers {
    /// The event that ends a request. `look` tells whether a newer one has come
    /// in. Then this may be the error `model::STOPPED`.
    fn ask(&mut self, asked: &Asked, look: &mut Look, tell: &mut Tell) -> Result<Value, String>;
    /// The event for a row of the request `of`. `None` when its rows are gone.
    /// `look` is as for `ask`.
    fn pick(&mut self, seq: u64, of: u64, row: usize, look: &mut Look) -> Result<Option<Value>, String>;
    /// The user gave up on a request.
    fn missed(&mut self, text: &str, why: Why, near: &[String]);
    /// Whether the box should send `missed`.
    fn wants_misses(&self) -> bool;
    /// The change that goes back by itself soon, as an event for the box.
    fn waits(&mut self) -> Option<Value> {
        None
    }
    /// A sentence to show beside the next answer. There is one at most once.
    fn also(&mut self) -> Option<String> {
        None
    }
}

/// What one line asks for: an event to print, or the end of the session.
/// `key` is called with a request that is still being typed.
fn respond(line: &str, key: impl FnOnce(&str) -> Key, desk: &mut dyn Answers, look: &mut Look, tell: &mut Tell) -> Option<Value> {
    let Ok(Value::Object(message)) = serde_json::from_str::<Value>(line) else {
        return Some(error(None, "that line is not a request"));
    };
    let seq = message.get("seq").and_then(Value::as_u64);
    let number = |name: &str| message.get(name).and_then(Value::as_u64);
    match (message.get("op").and_then(Value::as_str), seq) {
        (Some("quit"), _) => None,
        (Some("ask" | "pick"), None) => Some(error(None, "a request needs a number in `seq`")),
        (Some("ask"), Some(number_of_it)) => {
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
            let asked = Asked {
                seq: number_of_it,
                text: &request,
                after: message.get("after").and_then(Value::as_str),
                typing: (message.get("typing") == Some(&Value::Bool(true))).then(|| key(&request)),
                rows: number("rows").map_or(0, |rows| rows.min(find::ROWS as u64) as usize),
            };
            Some(match desk.ask(&asked, look, &mut |event| tell(with_seq(event, seq))) {
                // Not an answer to the request, so it carries no number.
                Ok(event) if needs_model(&event) => event,
                Ok(event) => with_seq(event, seq),
                Err(message) if message == model::STOPPED => skipped(seq),
                Err(message) => error(seq, &message),
            })
        }
        (Some("pick"), Some(number_of_it)) => {
            let (Some(of), Some(row)) = (number("of"), number("row")) else {
                return Some(error(seq, "a pick needs numbers in `of` and `row`"));
            };
            Some(match desk.pick(number_of_it, of, usize::try_from(row).unwrap_or(usize::MAX), look) {
                Ok(Some(event)) => with_seq(event, seq),
                Ok(None) => skipped(seq),
                Err(message) if message == model::STOPPED => skipped(seq),
                Err(message) => error(seq, &message),
            })
        }
        _ => Some(error(seq, "a line needs `op` to be `ask`, `drop`, `go`, `pick`, `missed` or `quit`")),
    }
}

/// Passes on that the user gave up on a request. A line that does not say so
/// whole is left alone, as no one waits for an answer to it.
fn missed(line: &str, desk: &mut dyn Answers) {
    #[derive(Deserialize)]
    struct Missed {
        text: String,
        why: Why,
        #[serde(default)]
        near: Vec<String>,
    }
    if let Ok(Missed { text, why, near }) = serde_json::from_str(line) {
        desk.missed(&crate::prompt::request(&text), why, &near);
    }
}

/// Reads requests and writes one last event for each, until `quit`, the end of
/// the input, or `idle` with nothing to read.
pub fn serve(input: &mut dyn Input, out: &mut dyn Write, idle: Duration, desk: &mut dyn Answers) {
    let mut lines = Lines::new(input);
    let mut pace = Pace::new();
    let mut say = |event: &Value| writeln!(out, "{event}").and_then(|()| out.flush()).is_ok();
    loop {
        let mut is_heard = true;
        let mut event = match lines.next(idle) {
            Line::Idle | Line::End => return,
            Line::TooLong => error(None, "that request is too long"),
            // There is no request that these are about.
            Line::Text(line) if line.trim().is_empty() || [Some("drop"), Some("go")].iter().any(|op| says(line.as_bytes(), *op)) => continue,
            Line::Text(line) if says(line.as_bytes(), Some("missed")) => {
                missed(&line, desk);
                continue;
            }
            Line::Text(line) if says(line.as_bytes(), Some("waits")) => {
                // With a number that no request has, as the box sent it.
                if let Some(event) = desk.waits() {
                    if !say(&with_seq(event, Some(0))) {
                        return;
                    }
                }
                continue;
            }
            // Typing goes on while a request is worked out. On a slow machine
            // every version of the text would be answered in turn, and the
            // one on screen last.
            Line::Text(line) => match asks(line.as_bytes()).map(|(seq, _)| seq).or_else(|| picks(line.as_bytes())) {
                Some(seq) if lines.behind(Duration::ZERO).is_newer() => skipped(Some(seq)),
                _ => {
                    let at = lines.heard;
                    let key = |text: &str| pace.key(at, text.chars().count());
                    match respond(&line, key, desk, &mut |wait| lines.behind(wait), &mut |event| is_heard &= say(&event)) {
                        Some(event) => event,
                        None => return,
                    }
                }
            },
        };
        if event.get("seq").is_some() {
            if desk.wants_misses() {
                event["misses"] = true.into();
            }
            if let Some(also) = desk.also() {
                event["also"] = also.into();
            }
        }
        // The box may be gone. Then there is no one left to answer.
        if !is_heard || !say(&event) || needs_model(&event) {
            return;
        }
    }
}

/// Every preview is a plan, and typing makes a few before one is applied.
const KEPT_PLANS: usize = 16;
/// How long the rows of a request wait for the model. A slow computer shows them
/// before it has the plan.
const ROWS_WAIT: Duration = Duration::from_millis(120);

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
fn is_for_model(request: &str, last: Option<&str>, planned: &[(String, Vec<Action>)], here: &Here) -> bool {
    let before = last.and_then(|last| planned.iter().find(|(id, _)| id == last));
    let goes_on = before.is_some_and(|(_, actions)| follow::follow(request, actions).is_some());
    !goes_on && !crate::is_shortcut(request, here)
}

/// A model that is ready for requests.
struct Ready {
    model: Model,
    grammar: StaticGrammar,
    /// The names the grammar was made for.
    lists: Lists,
    stamp: Option<(std::path::PathBuf, u64, SystemTime)>,
}

impl Ready {
    fn open(paths: &Paths, lists: &Lists) -> Result<Ready, String> {
        let stamp = model::stamp();
        let model = Model::open(Some(paths))?;
        Ok(Ready {
            grammar: StaticGrammar::of(model.wire_version(), lists),
            lists: lists.clone(),
            model,
            stamp,
        })
    }

    /// The same, with the fixed part of the prompt read, from its saved state if
    /// there is one. The model keeps it for every request of this session.
    fn prime(paths: &Paths, lists: &Lists, is_over: &AtomicBool) -> Result<Ready, String> {
        let ready = Ready::open(paths, lists)?;
        ready.model.unless(&mut || is_over.load(Ordering::Relaxed), || ready.model.prime(lists))?;
        Ok(ready)
    }

    /// Makes the grammar again when the names are others now.
    fn suit(&mut self, lists: &Lists) {
        if self.lists != *lists {
            self.grammar = StaticGrammar::of(self.model.wire_version(), lists);
            self.lists = lists.clone();
        }
    }
}

/// The thread that loads the model.
struct Loading {
    done: Receiver<Result<Ready, String>>,
    is_over: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Loading {
    /// `load` stops early once its flag is set.
    fn start(load: impl FnOnce(&AtomicBool) -> Result<Ready, String> + Send + 'static) -> Loading {
        let (give, done) = mpsc::channel();
        let is_over = Arc::new(AtomicBool::new(false));
        let over = is_over.clone();
        // As much stack as the first thread has, which did this until 0.6.1.
        let thread = std::thread::Builder::new().stack_size(8 << 20).spawn(move || {
            let _ = give.send(load(&over));
        });
        Loading {
            done,
            is_over,
            thread: thread.ok(),
        }
    }
}

impl Drop for Loading {
    /// The process may be about to end, and that takes apart what llama.cpp
    /// still works with. So the thread has to be through first.
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

enum Mind {
    Loading(Loading),
    Ready(Box<Ready>),
    /// It could not be loaded. The next request that needs it tries again, and
    /// says what is wrong.
    Gone,
}

impl Mind {
    /// Takes the model over once it is there, and waits up to `wait` for it.
    /// False while it is not.
    fn is_settled(&mut self, wait: Duration) -> bool {
        let Mind::Loading(loading) = self else { return true };
        *self = match loading.done.recv_timeout(wait) {
            Ok(Ok(ready)) => Mind::Ready(Box::new(ready)),
            Err(RecvTimeoutError::Timeout) => return false,
            Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => Mind::Gone,
        };
        true
    }
}

/// How often a request that waits for the model looks for a newer one.
const LOOK: Duration = Duration::from_millis(5);

/// A look at the files behind the lists and the apps takes a few milliseconds,
/// and typing makes a request every 100. So it is taken no more often than this.
const LOOK_AGAIN: Duration = Duration::from_secs(2);

/// What the desktop has, as it was at the last look.
struct Known<'a> {
    sys: &'a dyn System,
    /// What it said since the request came, or its first letters a moment ago.
    told: Told<'a>,
    /// The words that was for.
    told_for: String,
    paths: Paths,
    sources: Sources,
    mark: Option<String>,
    looked: Instant,
    catalog: Catalog,
    lists: Lists,
    apps: Shelf,
}

impl<'a> Known<'a> {
    fn read(sys: &'a dyn System, paths: Paths, sources: Sources) -> Result<Self, String> {
        let mark = sources.mark();
        let read = lists::read_at(sys, &paths, mark.clone())?;
        Ok(Known {
            sys,
            told: Told::new(sys),
            told_for: String::new(),
            mark: mark_for(&read.lists, mark),
            sources,
            looked: Instant::now(),
            catalog: read.catalog,
            lists: read.lists,
            apps: Shelf::read(&paths),
            paths,
        })
    }

    fn here(&self) -> Here<'_> {
        Here {
            lists: &self.lists,
            catalog: &self.catalog,
            apps: &self.apps,
            sys: &self.told,
            paths: &self.paths,
        }
    }

    /// Forgets what the desktop said, unless these are more letters of the same
    /// request and it was only a moment ago.
    fn look_again(&mut self, asked: &Asked) {
        let goes_on = asked.typing.is_some() && !self.told_for.is_empty() && (asked.text.starts_with(&self.told_for) || self.told_for.starts_with(asked.text));
        if !goes_on || !self.told.is_fresh() {
            self.told.forget();
        }
        self.told_for = asked.text.into();
    }

    /// Reads again what has changed since the last look: a theme, a font, an app
    /// or an Omarchy update. An unreadable mark means asking Omarchy, as `ask`
    /// does. True when Omarchy was not asked.
    fn refresh(&mut self) -> Result<bool, String> {
        if self.looked.elapsed() < LOOK_AGAIN {
            return Ok(true);
        }
        let mark = self.sources.mark();
        let kept = mark.is_some() && mark == self.mark;
        if !kept {
            let read = lists::read_at(self.sys, &self.paths, mark.clone())?;
            self.catalog = read.catalog;
            self.mark = mark_for(&read.lists, mark);
            self.lists = read.lists;
        }
        if self.apps.is_old() {
            self.apps = Shelf::read(&self.paths);
        }
        self.looked = Instant::now();
        Ok(kept)
    }
}

/// The event for a request that takes no model, what answered it, and the rows
/// that are in it.
type Quick = (Value, By, Vec<Row>);

/// The rows the box got last, with what each of them does.
struct Shown {
    seq: u64,
    rows: Vec<Row>,
}

/// Sends the rows that are still there, and notes them in `sent`.
fn tell_rows(rows: &mut Option<Shown>, sent: &mut Option<Shown>, tell: &mut Tell) {
    if let Some(shown) = rows.take() {
        tell(json!({ "event": "matches", "rows": shown.rows }));
        *sent = Some(shown);
    }
}

/// What Makase can ask for.
#[derive(Clone)]
enum Asks {
    /// The value that a card needs.
    Value(Open),
    /// One of these, for the words that fit all of them.
    Which(String, Vec<Reading>),
    /// When the reminder in these words is.
    When(String),
    /// What the model found missing in these words.
    More(String),
    /// Nothing, but "and in Tokyo" can go on from the answer.
    Told(Open),
}

impl Asks {
    /// What a read of `request` asks for, if it asks.
    fn of(read: &Read, request: &str) -> Option<Asks> {
        match read {
            Read::Needs(open) => Some(Asks::Value(Open {
                said: request.into(),
                ..open.clone()
            })),
            Read::Which(readings) => Some(Asks::Which(request.into(), readings.clone())),
            _ => None,
        }
    }

    /// What can go on from the answer of a card: another city.
    fn after(read: &Read, request: &str) -> Option<Asks> {
        let Read::One(Reading { card: Some(card), .. }) = read else { return None };
        let empty = card.slots.iter().position(|(_, slot)| *slot == Slot::City)?;
        Some(Asks::Told(Open {
            card,
            values: Vec::new(),
            empty,
            said: request.into(),
        }))
    }

    fn open(&self) -> Option<&Open> {
        match self {
            Asks::Value(open) => Some(open),
            _ => None,
        }
    }
}

/// A question of Makase's that the next request may answer.
struct Asking {
    asks: Asks,
    since: Instant,
    /// The plan that was applied last when it was asked. With another one since
    /// then it has its answer.
    after: Option<String>,
}

impl Asking {
    fn new(asks: Asks, last: Option<&str>) -> Self {
        Asking {
            asks,
            since: Instant::now(),
            after: last.map(String::from),
        }
    }

    /// Whether the next request may answer it. `last` is the plan applied last.
    fn is_open(&self, last: Option<&str>) -> bool {
        self.since.elapsed() < ASKS_FOR && self.after.as_deref() == last
    }
}

/// After this long nobody has the question in mind.
const ASKS_FOR: Duration = Duration::from_secs(60);

/// Works out an answer that is private or takes long, in a thread of its own.
type Slow = Arc<dyn Fn(&Read, &Paths) -> Result<Option<Value>, String> + Send + Sync>;

/// Such an answer needs nothing but the desktop itself.
fn answer_slowly(read: &Read, paths: &Paths) -> Result<Option<Value>, String> {
    let here = Here {
        lists: &Lists::default(),
        catalog: &Catalog::from_json(r#"{"commands":[]}"#)?,
        apps: &Shelf::empty(),
        sys: &RealSystem,
        paths,
    };
    crate::from_card(read, false, &here)
}

fn at_most_likely(reading: Reading) -> Reading {
    Reading {
        evidence: reading.evidence.min(Evidence::Likely),
        ..reading
    }
}

/// Whether all that a request can mean is about windows.
fn is_about_windows(read: &Read) -> bool {
    let is_window = |reading: &Reading| reading.card.is_some_and(|card| card.id.starts_with("window.") || card.id.starts_with("app."));
    match read {
        Read::One(reading) => is_window(reading),
        Read::Which(readings) => readings.iter().all(is_window),
        _ => false,
    }
}

/// What a card with one slot does with what the desktop has for it. `None` when the
/// words are no value.
fn took_for(card: &'static Card, took: Took, here: &Here) -> Option<Read> {
    let act = |value| cards::act(card, vec![value], Evidence::Likely, here);
    match took {
        Took::Yes(value) => Some(act(value).map_or_else(Read::Out, Read::One)),
        Took::Which(values) => values.into_iter().map(act).collect::<Result<Vec<_>, _>>().ok().map(Read::Which),
        Took::Says(text) => Some(Read::Out(text)),
        Took::Out => Some(Read::Out(slot::range(card.slots[0].1, card.things))),
        Took::No => None,
    }
}

/// Everything a request needs that outlasts it.
struct Desk<'a> {
    known: Known<'a>,
    mind: Mind,
    near: Near,
    /// Made with the first request for some. A session has it from the start.
    rows: Option<Rows>,
    shown: Option<Shown>,
    /// What Makase asked last, and the next request may answer.
    asking: Option<Asking>,
    /// What was asked for a timer last, when that was, and whether with Enter.
    timed: Option<(timers::Subject, Instant, bool)>,
    /// `None` gives those answers at once, with the desktop of `known`.
    slow: Option<Slow>,
    /// What ended without Makase, once the thread that looks has found it.
    lost: Option<JoinHandle<Vec<timers::Lost>>>,
    /// What the last few plans would change, by their ids.
    planned: Vec<(String, Vec<Action>)>,
    /// The plan among them that another box applied, a moment before this one opened.
    earlier: Option<String>,
    /// How many milliseconds the model took for the last reply.
    reading: f64,
}

/// How long after a change a box that is opened again can go on from it.
const GOES_ON_FOR: u64 = 5 * 60;

impl<'a> Desk<'a> {
    fn open(sys: &'a dyn System, paths: Paths) -> Result<Self, String> {
        let sources = Sources::from_env(&paths);
        let known = Known::read(sys, paths, sources)?;
        let (paths, lists) = (known.paths.clone(), known.lists.clone());
        let ours = paths.clone();
        // From a box that closed. `makase apply` has read the one it carries out.
        crate::plan::drop_all(&paths);
        Ok(Desk {
            mind: Mind::Loading(Loading::start(move |is_over| Ready::prime(&paths, &lists, is_over))),
            near: Near::soon(),
            slow: Some(Arc::new(answer_slowly)),
            lost: std::thread::Builder::new().spawn(move || timers::lost(&RealSystem, &ours)).ok(),
            rows: Some(Rows::soon()),
            ..Desk::of(known)
        })
    }

    /// Without a model, and nothing is read until it is asked for.
    fn of(known: Known<'a>) -> Self {
        Desk {
            known,
            mind: Mind::Gone,
            near: Near::later(),
            rows: None,
            shown: None,
            asking: None,
            timed: None,
            slow: None,
            lost: None,
            planned: Vec::new(),
            earlier: None,
            reading: 0.0,
        }
    }

    /// The id of the plan that was applied last. The box knows it while it stays
    /// open. After that the journal says what was changed, and so it does in a session
    /// that was started again.
    fn last_plan(&mut self, after: Option<&str>) -> Option<String> {
        if let Some(id) = after.filter(|id| self.planned.iter().any(|(other, _)| other == id)) {
            return Some(id.into());
        }
        let last = journal::newest(&self.known.paths).filter(|last| !last.did.is_empty());
        let last = last.filter(|last| match after {
            Some(id) => last.id == id,
            None => journal::now().saturating_sub(last.at) < GOES_ON_FOR,
        });
        let Some(last) = last else { return after.map(String::from) };
        if after.is_none() {
            self.earlier = Some(last.id.clone());
        }
        if !self.planned.iter().any(|(id, _)| *id == last.id) {
            self.planned.push((last.id.clone(), last.did));
        }
        Some(last.id)
    }

    /// What was asked or done about a timer just now, and whether with Enter.
    fn on_timers(&self, last: Option<&str>) -> Option<(timers::Subject, bool)> {
        let done = last.and_then(|last| self.planned.iter().find(|(id, _)| id == last));
        let asked = || self.timed.as_ref().filter(|(_, at, _)| at.elapsed() < ASKS_FOR);
        done.and_then(|(_, did)| timers::Subject::done(did))
            .map(|on| (on, true))
            .or_else(|| asked().map(|(on, _, is_done)| (on.clone(), *is_done)))
    }

    /// An answer that no card gave, and no shutdown right behind something about a timer.
    /// That was "the shutdown" in other words, because the cards read each order to shut down.
    fn no_shutdown_now(&self, event: Value, last: Option<&str>) -> Value {
        let is_one = event["detail"].as_str().is_some_and(|runs| runs.contains("omarchy system shutdown"));
        if is_one && self.on_timers(last).is_some() {
            return crate::answer::answer(timers::NO_SHUTDOWN_NOW);
        }
        event
    }

    /// What there is for a request without the model.
    fn without_model(&mut self, asked: &Asked, look: &mut Look) -> Result<Option<Quick>, String> {
        let (request, last, typing) = (asked.text, asked.after, asked.typing.is_some());
        let asking = self.asking.take().filter(|asking| asking.is_open(last));
        let here = self.known.here();
        let open = asking.as_ref().and_then(|asking| asking.asks.open());
        // The question is newer than the last change, so "left" is about that.
        let mut read = talkback::goes_on(request, open, &here);
        if let Some(Asks::Which(_, readings)) = asking.as_ref().map(|asking| &asking.asks) {
            read = talkback::chosen(request, readings).or_else(|| timers::chosen(request, readings, &here)).map(Read::One);
        }
        if read.is_none() {
            let on = self.on_timers(last);
            read = on.and_then(|(on, is_done)| {
                let one = || timers::another(request, &on, &here).filter(|_| is_done).map(Read::One);
                timers::for_the_shutdown(request, &on, is_done, &here).or_else(one)
            });
        }
        if let Some(Asks::Told(told)) = asking.as_ref().map(|asking| &asking.asks) {
            read = talkback::asks_on(request, told, &here);
        } else if asking.is_some() && talkback::drops_it(request) {
            self.asking = asking.filter(|_| typing);
            return Ok(Some((crate::answer::answer("Nothing was changed."), By::Follow, Vec::new())));
        }
        if let Some(Asks::More(said)) = asking.as_ref().map(|asking| &asking.asks) {
            if let Some(Completed::Read(done)) = talkback::completed(request, said, &here) {
                read = Some(done);
            }
        }
        let before = last.filter(|_| read.is_none()).and_then(|last| applied(&mut self.planned, last));
        // Who opened the box again may have something else in mind by now. So "it" is the
        // window there, and any plan is to be read.
        let earlier = last.is_some() && last == self.earlier.as_deref();
        let next = before.and_then(|actions| follow::follow(request, actions));
        let mut other = None;
        if let (None, false, Some(actions)) = (&next, earlier, before) {
            if let Some(text) = follow::named(request, actions) {
                match crate::read_cards(&text, &here) {
                    Read::One(reading) => read = Some(Read::One(at_most_likely(reading))),
                    Read::No if is_about_windows(&crate::read_cards(request, &here)) => {
                        let thing = follow::thing(actions).unwrap_or("that");
                        other = Some(format!("Makase cannot do that with {thing}. For the window, name it, as in \"close this window\"."));
                    }
                    Read::No => {}
                    needs => read = Some(needs),
                }
            }
        }
        let on = match next {
            Some(Follow::Actions(actions)) => {
                let basis = if earlier || follow::turns(&actions) { Basis::LIKELY } else { Basis::WHOLE };
                Some(crate::outcome(&actions, &basis, here.catalog, here.sys)?)
            }
            Some(Follow::Card(card, values)) => {
                // "It" is what turns off, and a time says all of it.
                let card = cards::find(card);
                let is_step = card.is_some_and(|card| [Way::Up, Way::Down].contains(&card.way));
                let evidence = if earlier || values.is_empty() && !is_step { Evidence::Likely } else { Evidence::Whole };
                read = card.map(|card| cards::act(card, values, evidence, &here).map_or_else(Read::Out, Read::One));
                None
            }
            Some(Follow::Words(card, words)) => {
                read = cards::find(card).and_then(|card| {
                    let words: Vec<&str> = words.iter().map(String::as_str).collect();
                    let took = slot::take(card.slots[0].1, &words, &here);
                    // "Close the headphones app" is an order of its own.
                    let is_order = words.get(1).is_some_and(|word| crate::reader::starts_an_order(word));
                    took_for(card, took, &here).filter(|read| !is_order || !matches!(read, Read::Out(_)))
                });
                None
            }
            Some(Follow::Others(name)) => {
                read = cards::find("sound.output").and_then(|card| took_for(card, screen::other_outputs(&name, here.sys), &here));
                None
            }
            Some(Follow::Next(card, up)) => {
                read = cards::find(card).and_then(|found| took_for(found, screen::next_to(card, up, here.sys), &here));
                None
            }
            Some(Follow::Say(text)) => Some(crate::answer::answer(text)),
            None => other.map(|text| crate::answer::answer(&text)),
        };
        let others = match (on, &read) {
            (Some(event), _) => Some((event, By::Follow, Vec::new())),
            (None, None) => talkback::answers(request, &here).map(|(event, rows)| (event, By::Follow, rows)),
            (None, Some(_)) => None,
        };
        let others = match others {
            None if read.is_none() => crate::by_words(request, &here)?.map(|event| (event, By::Words, Vec::new())),
            others => others,
        };
        if read.is_none() && others.is_none() {
            read = Some(match crate::read_cards(request, &here) {
                Read::No => talkback::typed_on(request, open, &here)
                    .or_else(|| match asking.as_ref().map(|asking| &asking.asks) {
                        Some(Asks::Which(said, readings)) => talkback::chosen_behind(request, said, readings).map(Read::One),
                        _ => None,
                    })
                    .unwrap_or(Read::No),
                read => read,
            });
        }
        // "Shutdow" and "turn it off" right behind something about a timer are no order.
        let is_shutdown = |read: &Read| matches!(read, Read::One(read) if read.card.is_some_and(|card| card.id == "shutdown"));
        if read.as_ref().is_some_and(is_shutdown) && !timers::orders_a_shutdown(request) && self.on_timers(last).is_some() {
            read = Some(Read::Out(timers::NO_SHUTDOWN_NOW.into()));
        }
        let others = others.map(|(event, by, rows)| (self.no_shutdown_now(event, last), by, rows));
        // Each version of an answer that is still typed looks at the question, and
        // only one that is asked with Enter uses it up. One that is out of range
        // can be put right.
        self.asking = asking.filter(|_| typing || matches!(read, Some(Read::Out(_))));
        let read = read.map(|read| timers::told_which(read, &here));
        match read.as_ref().and_then(timers::Subject::of) {
            Some(on) => self.timed = Some((on, Instant::now(), !typing)),
            None if !typing && (read.is_some() || others.is_some()) => self.timed = None,
            // `with_model` asks for it.
            None => {}
        }
        let Some(read) = read else { return Ok(others) };
        // The box does not ask again when Enter comes on a question it has by then.
        let others = timers::others(&read, &here);
        let names_none = others.is_some();
        let others = others.map(|others| Asks::Which(request.into(), others));
        if let Some(asks) = Asks::of(&read, request).or_else(|| Asks::after(&read, request)).or(others) {
            self.asking = Some(Asking::new(asks, last));
        }
        if let Some(event) = facts::on_enter(&read).filter(|_| typing) {
            return Ok(Some((event, By::Cards, Vec::new())));
        }
        if let Some(event) = self.slowly(&read, look) {
            return Ok(event?.map(|event| (event, By::Cards, Vec::new())));
        }
        let event = from_card(&read, false, &here)?.map(|(event, rows)| (crate::left_to_do(request, event, here.sys), By::Cards, rows));
        Ok(event.map(|(mut event, by, rows)| {
            // The answer takes the place of these words.
            if names_none && event["event"] == "question" {
                event["asks"] = true.into();
            }
            (event, by, rows)
        }))
    }

    /// The event for an answer that is private or takes long, and `None` for any
    /// other. A newer request ends the wait for it. Then the thread goes on alone,
    /// and nobody hears what it found.
    fn slowly(&self, read: &Read, look: &mut Look) -> Option<Result<Option<Value>, String>> {
        let slow = self.slow.clone().filter(|_| facts::on_enter(read).is_some())?;
        let (give, done) = mpsc::channel();
        let (read, paths) = (read.clone(), self.known.paths.clone());
        let thread = std::thread::Builder::new().spawn(move || {
            let _ = give.send(slow(&read, &paths));
        });
        if let Err(why) = thread {
            return Some(Err(format!("could not start to look: {why}")));
        }
        loop {
            match done.recv_timeout(LOOK) {
                Ok(event) => return Some(event),
                Err(RecvTimeoutError::Timeout) if look(Duration::ZERO).is_newer() => return Some(Err(model::STOPPED.into())),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Some(Err("the answer did not come".into())),
            }
        }
    }

    /// The rows for a request, if the box wants some and there are any.
    ///
    /// The search waits for the keys of this desktop, which Omarchy reads as the
    /// session starts. An answer that is there already does not wait for them,
    /// and has only the rows that are found without them.
    fn rows_for(&mut self, asked: &Asked, takes_model: bool) -> Option<Shown> {
        if asked.rows == 0 {
            return None;
        }
        let here = self.known.here();
        let all = self.rows.get_or_insert_with(Rows::soon);
        let rows = if takes_model {
            all.find(asked.text, asked.rows, &here)
        } else {
            all.find_now(asked.text, asked.rows, &here)
        };
        (!rows.is_empty()).then_some(Shown { seq: asked.seq, rows })
    }

    /// Keeps what a plan does for a follow-up. The plan itself is gone once it
    /// is applied.
    fn keep(&mut self, event: &Value) {
        if let Some(plan) = event["id"].as_str().and_then(|id| crate::plan::load(&self.known.paths, id).ok()) {
            self.planned.push((plan.id.clone(), plan.actions()));
            let extra = self.planned.len().saturating_sub(KEPT_PLANS);
            self.planned.drain(..extra);
        } else {
            // No plan is on screen now, so none can be applied.
            crate::plan::drop_all(&self.known.paths);
        }
    }

    /// Waits for the next key as long as this version of a request is worth.
    /// True when there was one. In the middle of a word the model reads ahead
    /// meanwhile, and goes on with that while the keys fit what it reads.
    fn is_typed_on(&mut self, request: &str, last: Option<&str>, key: &Key, look: &mut Look) -> bool {
        let fast = key.is_fast(self.reading);
        let wait = key.wait(request, &self.known.lists, self.reading);
        if wait.is_zero() {
            return false;
        }
        self.mind.is_settled(Duration::ZERO);
        let here = self.known.here();
        // Reading a request that takes no model would only be in its way.
        let guess = typing::finished(request, here.lists).filter(|guess| !fast && is_for_model(guess, last, &self.planned, &here));
        if let (Some(guess), Mind::Ready(ready)) = (guess, &mut self.mind) {
            let mut stop = || match look(Duration::ZERO) {
                Behind::Nothing => key.at.elapsed() >= wait,
                Behind::Words(words, at) if !words.is_empty() && guess.starts_with(&words) => words != guess && at.elapsed() >= wait,
                Behind::Enter | Behind::Words(..) => true,
            };
            ready.suit(here.lists);
            ready.model.unless(&mut stop, || {
                crate::answer::read_ahead(&guess, &ready.model, here.lists, &ready.grammar, here.paths);
            });
        }
        look(wait.saturating_sub(key.at.elapsed())).is_newer()
    }

    /// The event for a request that takes the model. `at` is when it started and
    /// when the lists were in hand, for the times that are printed.
    fn with_model(&mut self, asked: &Asked, has_rows: bool, at: [Instant; 2], kept: bool, newer: &mut dyn FnMut() -> bool) -> Result<(Value, Vec<Row>), String> {
        let request = asked.text;
        let here = self.known.here();
        if !self.mind.is_settled(Duration::ZERO) {
            // Most questions about the desktop are answered without it.
            if let Some(event) = crate::told_by_desktop(request, here.lists, here.sys, here.paths) {
                crate::report_timing(By::Desktop, &Timing::default(), kept, [at[0], at[1], at[1], Instant::now()]);
                return Ok((event, Vec::new()));
            }
            while !self.mind.is_settled(LOOK) {
                if newer() {
                    return Err(model::STOPPED.into());
                }
            }
        }
        // The model `makase setup` or an update put in place of this one. It
        // may write another reply form, so the grammar is made again for it.
        let stamp = model::stamp();
        if !matches!(&self.mind, Mind::Ready(ready) if ready.stamp == stamp) {
            // Removed, by `makase setup --remove` or by hand, or replaced by
            // a file Makase never shipped, which counts as missing and is
            // not loaded. `makase ask` starts the download, and a session
            // does not.
            if matches!(setup::model_state(), ModelState::Missing) {
                // While somebody types, the cards still answer without it.
                return match asked.typing {
                    Some(_) => Err("the model is not there yet".into()),
                    None => Ok((model_missing(), Vec::new())),
                };
            }
            self.mind = Mind::Ready(Box::new(Ready::open(here.paths, here.lists)?));
        }
        let Mind::Ready(ready) = &mut self.mind else {
            return Err("the model is not there".into());
        };
        ready.suit(here.lists);
        let loaded = Instant::now();
        self.near.typing = asked.typing.is_some();
        self.near.slow = None;
        self.near.cards = match pick::can(&ready.model) {
            true => self.rows.get_or_insert_with(Rows::soon).nearest(request, &here),
            false => Vec::new(),
        };
        let mut desk = crate::answer::Desk {
            model: &ready.model,
            grammar: &ready.grammar,
            here,
            near: &mut self.near,
            has_rows,
            rows: Vec::new(),
        };
        let (event, timing, by) = ready.model.unless(newer, || desk.answer(request))?;
        let rows = desk.rows;
        // A reply that was kept took no time.
        if timing.output_tokens > 0 {
            self.reading = timing.prompt_ms + timing.decode_ms;
        }
        crate::report_timing(by, &timing, kept, [at[0], at[1], loaded, Instant::now()]);
        Ok((event, rows))
    }

    /// Ends a request, with what there is for it without the model or with the
    /// model. `at` is as in `with_model`.
    fn finish(&mut self, asked: &Asked, quick: Result<Option<Quick>, String>, at: [Instant; 2], kept: bool, look: &mut Look, tell: &mut Tell) -> Result<Value, String> {
        let takes_model = matches!(quick, Ok(None));
        let waits = |key: &Key| !key.wait(asked.text, &self.known.lists, self.reading).is_zero();
        let at_once = takes_model && !asked.typing.as_ref().is_some_and(waits);
        // The model need not wait for the keys of this desktop. They can come while
        // it runs.
        let late = at_once && asked.rows > 0 && self.rows.as_mut().is_some_and(Rows::waits);
        let mut rows = if late { None } else { self.rows_for(asked, takes_model) };
        let has_rows = rows.is_some();
        // The model starts at once, and the box would draw the rows meanwhile.
        // That takes the CPU from the model, and the plan comes later for it.
        if !at_once {
            tell_rows(&mut rows, &mut self.shown, tell);
        }
        let event = match quick? {
            Some((event, by, rows)) => {
                crate::report_timing(by, &Timing::default(), kept, [at[0], at[1], at[1], Instant::now()]);
                if !rows.is_empty() {
                    self.shown = Some(Shown { seq: asked.seq, rows });
                }
                event
            }
            None => {
                if asked.typing.as_ref().is_some_and(|key| self.is_typed_on(asked.text, asked.after, key, look)) {
                    return Err(model::STOPPED.into());
                }
                let (begun, mut sent) = (Instant::now(), None);
                let mut newer = || {
                    if begun.elapsed() >= ROWS_WAIT {
                        tell_rows(&mut rows, &mut sent, tell);
                    }
                    look(Duration::ZERO).is_other_than(asked.text)
                };
                let mut answer = self.with_model(asked, has_rows, at, kept, &mut newer);
                if let (true, Ok((event, _))) = (late, &mut answer) {
                    if let Some(all) = &mut self.rows {
                        all.waited(begun.elapsed());
                    }
                    rows = self.rows_for(asked, true);
                    // What the search found is for a box without rows.
                    if let (Some(_), Some(event)) = (&rows, event.as_object_mut()) {
                        event.shift_remove("found");
                    }
                }
                // They are of no use once there are newer words.
                if !matches!(&answer, Err(why) if why == model::STOPPED) {
                    tell_rows(&mut rows, &mut sent, tell);
                }
                self.shown = sent.or(self.shown.take());
                let (event, rows) = answer?;
                let mut event = self.no_shutdown_now(event, asked.after);
                if asked.typing.is_none() {
                    self.timed = None;
                }
                let asks = self.near.asks.take().and_then(|read| Asks::of(&read, asked.text));
                let asks = asks.or_else(|| {
                    let is_when = event["event"] == "question" && event["text"] == crate::request::WHEN;
                    is_when.then(|| Asks::When(asked.text.into()))
                });
                let asks = asks.or_else(|| {
                    // An answer ends with a full stop, and "what would you like to change?"
                    // is about nothing.
                    let text = event["text"].as_str().unwrap_or_default();
                    let is_more =
                        event["event"] == "question" && event["kind"].is_null() && event["rows"].is_null() && text.ends_with('?') && !text.ends_with(crate::request::WHAT);
                    is_more.then(|| Asks::More(asked.text.into()))
                });
                if let Some(asks) = asks {
                    event["asks"] = true.into();
                    self.asking = Some(Asking::new(asks, asked.after));
                }
                if let Some(slow) = self.near.slow.take().and_then(|read| self.slowly(&read, look)) {
                    event = slow?.unwrap_or(event);
                }
                // The box shows these in place of the ones it had, so a pick is for them.
                if event.get("rows").is_some() {
                    self.shown = Some(Shown { seq: asked.seq, rows });
                }
                event
            }
        };
        self.keep(&event);
        Ok(event)
    }
}

/// The event for what the cards made of a request, with the rows in it as they
/// are, because the event does not say what they do.
fn from_card(read: &Read, picked: bool, here: &Here) -> Result<Option<(Value, Vec<Row>)>, String> {
    let event = crate::from_card(read, picked, here)?;
    Ok(event.map(|event| {
        let has_rows = event.get("rows").is_some();
        (event, if has_rows { crate::rows_for(read, here) } else { Vec::new() })
    }))
}

impl Answers for Desk<'_> {
    fn ask(&mut self, asked: &Asked, look: &mut Look, tell: &mut Tell) -> Result<Value, String> {
        let started = Instant::now();
        // These were for other words.
        self.shown = None;
        self.known.look_again(asked);
        let kept = self.known.refresh()?;
        let listed = Instant::now();
        let last = self.last_plan(asked.after);
        let asked = &Asked {
            typing: asked.typing.clone(),
            after: last.as_deref(),
            ..*asked
        };
        // "In 20 minutes" behind "remind me to call Sam" and "In how many minutes?" is
        // the rest of that request.
        let whole = match &self.asking {
            Some(asking @ Asking { asks: Asks::When(said), .. }) if asking.is_open(asked.after) => talkback::with_its_time(said, asked.text),
            Some(asking @ Asking { asks: Asks::More(said), .. }) if asking.is_open(asked.after) => match talkback::completed(asked.text, said, &self.known.here()) {
                Some(Completed::Asks(text)) => Some(text),
                _ => None,
            },
            _ => None,
        };
        let asked = &Asked {
            text: whole.as_deref().unwrap_or(asked.text),
            typing: asked.typing.clone(),
            ..*asked
        };
        let waits = self.asking.take_if(|_| whole.is_some()).filter(|_| asked.typing.is_some());
        let quick = self.without_model(asked, look);
        // Enter on it comes as one more request.
        self.asking = waits.or(self.asking.take());
        self.finish(asked, quick, [started, listed], kept, look, tell)
    }

    fn pick(&mut self, seq: u64, of: u64, row: usize, look: &mut Look) -> Result<Option<Value>, String> {
        self.known.told.forget();
        self.known.refresh()?;
        let Some(row) = self.shown.as_ref().filter(|shown| shown.seq == of).and_then(|shown| shown.rows.get(row)) else {
            return Ok(None);
        };
        let here = self.known.here();
        let (event, rows) = match row.card.as_deref().and_then(cards::find) {
            Some(card) => {
                // The desktop may have changed since the row was made.
                let read = cards::act(card, row.values.clone(), Evidence::Whole, &here).map_or_else(Read::Out, Read::One);
                if let Some(event) = self.slowly(&read, look) {
                    return event;
                }
                let Some(told) = from_card(&read, true, &here)? else { return Ok(None) };
                told
            }
            // A menu or a page, which the box opens with `makase open`.
            None if row.actions.is_empty() => return Ok(None),
            None => {
                let basis = Basis { picked: true, ..Basis::WHOLE };
                (crate::planned(&row.actions, &basis, here.catalog, here.sys)?, Vec::new())
            }
        };
        if !rows.is_empty() {
            self.shown = Some(Shown { seq, rows });
        }
        self.keep(&event);
        Ok(Some(event))
    }

    fn missed(&mut self, text: &str, why: Why, near: &[String]) {
        misses::note(text, why, near, &self.known.paths);
    }

    fn wants_misses(&self) -> bool {
        misses::is_on(&self.known.paths)
    }

    fn waits(&mut self) -> Option<Value> {
        let (id, left) = screen::waiting(self.known.sys, &self.known.paths)?;
        Some(json!({ "event": "waits", "id": id, "left": left }))
    }

    fn also(&mut self) -> Option<String> {
        let found = self.lost.take_if(|thread| thread.is_finished())?;
        // Not before it is on its way to the user. A box may close without an answer.
        let lost = found.join().ok()?.into_iter().filter(|lost| timers::forget_lost(&lost.what, &self.known.paths));
        Some(lost.map(|lost| lost.says).collect::<Vec<_>>().join("\n")).filter(|says| !says.is_empty())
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
        // Most of what people ask for needs no model. The first request that
        // does, once Enter is pressed, ends the session, and the box downloads it.
        ModelState::Missing | ModelState::Current => {}
        ModelState::Earlier => setup::fetch_in_background(),
    }
    setup::check_for_updates_in_background(&paths);
    let _stops = StopsReads::from_now();
    let mut desk = Desk::open(sys, paths)?;
    let stdout = std::io::stdout();
    serve(&mut Stdin, &mut stdout.lock(), idle, &mut desk);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;

    /// A session that answers each request with a function, and has no rows.
    struct Stand<F>(F);

    impl<F: FnMut(&Asked, &mut Look, &mut Tell) -> Result<Value, String>> Answers for Stand<F> {
        fn ask(&mut self, asked: &Asked, look: &mut Look, tell: &mut Tell) -> Result<Value, String> {
            self.0(asked, look, tell)
        }
        fn pick(&mut self, _seq: u64, _of: u64, _row: usize, _look: &mut Look) -> Result<Option<Value>, String> {
            Ok(None)
        }
        fn missed(&mut self, _text: &str, _why: Why, _near: &[String]) {}
        fn wants_misses(&self) -> bool {
            false
        }
    }

    fn answers<F: FnMut(&Asked, &mut Look, &mut Tell) -> Result<Value, String>>(ask: F) -> Stand<F> {
        Stand(ask)
    }

    /// What a session over `script` writes.
    fn told(mut script: Script, desk: &mut dyn Answers) -> Vec<Value> {
        let mut out = Vec::new();
        serve(&mut script, &mut out, Duration::from_secs(5), desk);
        String::from_utf8(out).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect()
    }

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
    fn session(script: Script) -> (Vec<Value>, Vec<String>) {
        let mut asked = Vec::new();
        let mut desk = answers(|request, _, _| {
            asked.push(request.text.to_string());
            if request.text.contains("fail") {
                return Err("the model failed on the request".into());
            }
            Ok(json!({ "event": "question", "text": format!("heard {}", request.text) }))
        });
        let events = told(script, &mut desk);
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
        let mut desk = answers(|request, look, _| {
            if (0..10).any(|_| look(Duration::ZERO).is_newer()) {
                return Err(model::STOPPED.into());
            }
            Ok(json!({ "event": "question", "text": request.text }))
        });
        told(script, &mut desk)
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
            let mut desk = answers(|asked, look, _| {
                let request = asked.text;
                heard.push(match look(Duration::from_secs(5)) {
                    _ if asked.typing.is_none() => format!("{request}: not typing"),
                    Behind::Nothing => format!("{request}: nothing"),
                    Behind::Enter => format!("{request}: enter"),
                    Behind::Words(words, _) => format!("{request}: {words}"),
                });
                Ok(json!({ "event": "question", "text": request }))
            });
            let events = told(Script::of(script), &mut desk);
            assert!(events.iter().all(|event| event["event"] != "error"), "{script:?}");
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
        // That an earlier request was given up on does not end the wait.
        let missed = "{\"op\":\"missed\",\"text\":\"make it cozy\",\"why\":\"not_taken\"}\n";
        for (later, hears) in [(go, "move the b: enter"), (more.as_str(), "move the b: move the bar")] {
            assert_eq!(heard(&[&typed(1, "move the b"), missed, missed, later])[0], hears);
        }
    }

    #[test]
    fn a_key_typed_while_nobody_looked_does_not_wait_longer_for_it() {
        let mut script = Script::of(&[&ask(1, "move the bar")]);
        script.looks = 1;
        let mut lines = Lines::new(&mut script);
        assert!(!lines.behind(Duration::ZERO).is_newer());
        let looked = Instant::now();
        std::thread::sleep(Duration::from_millis(20));
        assert!(lines.behind(Duration::ZERO).is_newer());
        assert!(lines.heard <= looked);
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
        let kit = Kit::new();
        let argv = ["audio", "output", "volume", "raise"].map(String::from).to_vec();
        let planned = [("louder".to_string(), vec![Action::Cmd { argv }])];
        let needs = |request: &str, last: Option<&str>| is_for_model(request, last, &planned, &kit.here());
        for text in ["a bit more", "a bit less", "no, more"] {
            assert!(!needs(text, Some("louder")), "{text}");
            assert!(needs(text, None) && needs(text, Some("gone")), "nothing to go on from: {text}");
        }
        for text in [
            "tokyo night",
            "/theme tokyo",
            "/settings",
            "clear all notifications",
            "dismiss this",
            "flip the test switch",
        ] {
            assert!(!needs(text, None), "{text}");
        }
        assert!(needs("move the bar", Some("louder")));
        assert!(needs("clear notifications and turn on do not disturb", None));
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
    fn a_pick_of_rows_that_are_gone_is_skipped_and_a_miss_gets_no_event() {
        let (events, asked) = session(Script::of(&[
            "{\"op\":\"pick\",\"seq\":2,\"of\":1,\"row\":0}\n",
            "{\"op\":\"missed\",\"text\":\"make it cozy\",\"why\":\"not_taken\",\"near\":[]}\n",
            "{\"op\":\"pick\",\"of\":1,\"row\":0}\n",
            &ask(3, "still here"),
        ]));
        assert_eq!(asked, ["still here"]);
        assert_eq!(events[0], json!({ "event": "skipped", "seq": 2 }));
        assert_eq!((events.len(), events[1]["event"].as_str(), events[2]["seq"].as_u64()), (3, Some("error"), Some(3)));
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
        let mut asked = 0;
        let script = Script::of(&[&ask(1, "move the bar"), &ask(2, "tokyo night"), &ask(3, "never read")]);
        let mut desk = answers(|request, _, _| {
            asked += 1;
            if asked == 2 {
                return Ok(model_missing());
            }
            Ok(json!({ "event": "question", "text": format!("heard {}", request.text) }))
        });
        let events = told(script, &mut desk);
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
        let mut desk = answers(|_, _, _| {
            asked += 1;
            Ok(json!({ "event": "question", "text": "x" }))
        });
        serve(&mut script, &mut Closed, Duration::from_secs(5), &mut desk);
        assert_eq!(asked, 1);
    }

    /// A request the cards answer, and one that only the model can read. The
    /// second is about something the manual has a page for, so it has rows.
    const CLEAR: &str = "flip the test switch";
    const FOR_MODEL: &str = "change which files my dotfiles keep";

    fn desk(kit: &Kit) -> Desk<'_> {
        kit.sys.reply("omarchy commands --all --json", include_str!("../tests/fixtures/commands-4.6.0.json"));
        kit.sys.reply("omarchy theme list", "Nord\nTokyo Night\n");
        Desk::of(Known::read(&kit.sys, kit.paths.clone(), Sources::default()).unwrap())
    }

    fn asks_for(seq: u64, text: &str, rows: usize) -> Asked<'_> {
        Asked {
            seq,
            text,
            after: None,
            typing: None,
            rows,
        }
    }

    /// The answer to a request nothing comes in behind, and what came before it.
    fn answer(desk: &mut Desk, asked: &Asked) -> (Result<Value, String>, Vec<Value>) {
        let mut before = Vec::new();
        let mut looks = 0;
        let mut look = |_| {
            looks += 1;
            assert!(looks < 200, "{} waits for the model", asked.text);
            Behind::Nothing
        };
        let event = desk.ask(asked, &mut look, &mut |event| before.push(event));
        (event, before)
    }

    /// The same for a row.
    fn pick(desk: &mut Desk, seq: u64, of: u64, row: usize) -> Result<Option<Value>, String> {
        desk.pick(seq, of, row, &mut |_| Behind::Nothing)
    }

    fn flip(kit: &Kit) -> Row {
        let card = cards::find("test.flip").unwrap();
        Row::of(&cards::act(card, Vec::new(), Evidence::Whole, &kit.here()).unwrap())
    }

    /// A model that loads until it is let go. What comes of it is no model.
    fn slow() -> (mpsc::Sender<()>, Arc<AtomicBool>, Mind) {
        let (let_go, held) = mpsc::channel();
        let is_through = Arc::new(AtomicBool::new(false));
        let through = is_through.clone();
        let loading = Loading::start(move |is_over| {
            // Broken code can wait for it for ever, and a test has to end.
            let started = Instant::now();
            while !is_over.load(Ordering::Relaxed) && started.elapsed() < Duration::from_secs(20) {
                if held.recv_timeout(Duration::from_millis(1)) != Err(RecvTimeoutError::Timeout) {
                    break;
                }
            }
            through.store(true, Ordering::Relaxed);
            Err("there is no model here".into())
        });
        (let_go, is_through, Mind::Loading(loading))
    }

    #[test]
    fn a_clear_request_needs_no_model() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let event = answer(&mut desk, &asks_for(1, CLEAR, 0)).0.unwrap();
        assert_eq!((&event["event"], &event["card"]), (&json!("proposal"), &json!("test.flip")));
        let event = answer(&mut desk, &asks_for(2, "tokyo night", 0)).0.unwrap();
        assert_eq!(event["detail"], "omarchy theme set Tokyo Night");
        let event = answer(&mut desk, &asks_for(3, "/help", 0)).0.unwrap();
        assert_eq!(event["event"], "question");
        assert!(matches!(desk.mind, Mind::Gone), "nothing looked for a model");
    }

    #[test]
    fn a_card_answers_while_the_model_loads() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let (let_go, is_through, mind) = slow();
        desk.mind = mind;
        assert_eq!(answer(&mut desk, &asks_for(1, CLEAR, 3)).0.unwrap()["card"], "test.flip");
        // So is a question that only the desktop is needed for.
        kit.sys.reply("omarchy menu keybindings --print", "SUPER + K → Show keys\n");
        let event = answer(&mut desk, &asks_for(2, "what does super k do", 0)).0.unwrap();
        assert!(event["text"].as_str().unwrap().contains("Show keys"), "{event}");

        // One that needs the model waits for it, and a newer one ends the wait.
        let mut looks = 0;
        let mut newer = |_| {
            looks += 1;
            assert!(looks < 200, "a newer request does not end the wait");
            match looks {
                1 => Behind::Nothing,
                // The same one again does not.
                2 | 3 => Behind::Words(FOR_MODEL.into(), Instant::now()),
                _ => Behind::Words("tokyo night".into(), Instant::now()),
            }
        };
        let stopped = desk.ask(&asks_for(3, FOR_MODEL, 0), &mut newer, &mut |_| ());
        assert_eq!((stopped, looks), (Err(model::STOPPED.into()), 4));
        assert!(matches!(desk.mind, Mind::Loading(_)) && !is_through.load(Ordering::Relaxed));
        let mut let_go = Some(let_go);
        let mut looks = 0;
        let mut later = |_| {
            looks += 1;
            if looks == 3 {
                let_go.take();
            }
            assert!(looks < 2000, "the model is through and nobody takes it");
            Behind::Nothing
        };
        let event = desk.ask(&asks_for(4, FOR_MODEL, 0), &mut later, &mut |_| ());
        assert!(looks >= 3 && is_through.load(Ordering::Relaxed) && !matches!(desk.mind, Mind::Loading(_)));
        assert!(event != Err(model::STOPPED.into()), "it was answered, if only with what is wrong");
    }

    #[test]
    fn a_session_that_ends_waits_for_the_thread_with_the_model() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let (_let_go, is_through, mind) = slow();
        desk.mind = mind;
        drop(desk);
        assert!(is_through.load(Ordering::Relaxed));
    }

    #[test]
    fn matches_come_before_the_plan() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        // Before the wait for the next key too.
        let order = std::cell::RefCell::new(Vec::new());
        let asked = Asked {
            typing: Some(Pace::new().key(Instant::now(), FOR_MODEL.len())),
            ..asks_for(1, FOR_MODEL, 2)
        };
        let mut look = |_| {
            order.borrow_mut().push(json!("a look"));
            Behind::Words("more".into(), Instant::now())
        };
        assert!(desk.ask(&asked, &mut look, &mut |event| order.borrow_mut().push(event)).is_err());
        let order = order.into_inner();
        assert_eq!((&order[0]["event"], &order[1], order.len()), (&json!("matches"), &json!("a look"), 2));
        let rows = order[0]["rows"].as_array().unwrap();
        assert!((1..=2).contains(&rows.len()), "{rows:?}");

        // On the way to the box each has the number of its request.
        let mut desk = answers(|asked, _, tell| {
            tell(json!({ "event": "matches", "rows": asked.rows }));
            Ok(json!({ "event": "proposal" }))
        });
        let line = |rows: u64| format!("{}\n", json!({ "op": "ask", "seq": 7, "text": "pause", "rows": rows }));
        let proposal = json!({ "event": "proposal", "seq": 7 });
        assert_eq!(
            told(Script::of(&[&line(2)]), &mut desk),
            [json!({ "event": "matches", "rows": 2, "seq": 7 }), proposal.clone()]
        );
        // More than the box can show is never asked for.
        assert_eq!(told(Script::of(&[&line(99)]), &mut desk)[0]["rows"], find::ROWS);
    }

    /// Reading it, its rows and its plan look at the same outputs.
    #[test]
    fn a_request_asks_for_the_outputs_once() {
        let kit = Kit::new();
        let list = "env LC_ALL=C pactl -f json list sinks";
        let sink = |name: &str, says: &str| json!({ "index": 1, "name": name, "description": says, "properties": {} });
        kit.sys
            .reply(list, &json!([sink("alsa_output.pci", "Speakers"), sink("alsa_output.hdmi", "LG TV")]).to_string());
        let mut desk = desk(&kit);
        let asked = || kit.sys.calls.borrow().iter().filter(|call| *call == list).count();
        for (seq, times) in [(1, 1), (2, 2)] {
            let (event, _) = answer(&mut desk, &asks_for(seq, "play music on the tv", 3));
            assert_eq!(event.unwrap()["summary"], "Play sound on LG TV");
            assert_eq!(asked(), times);
        }
        // So do its letters, but not those of another one.
        let start = Instant::now();
        let mut pace = typing::Pace::new();
        let mut typed = |seq: u64, text: &str| {
            let typing = Some(pace.key(start, text.len()));
            answer(&mut desk, &Asked { typing, ..asks_for(seq, text, 3) }).0.ok();
            asked()
        };
        typed(3, "mute");
        assert_eq!([typed(4, "play music on the tv"), typed(5, "play music on the tv and mute")], [3, 3]);
        typed(6, "mute");
        assert_eq!(typed(7, "play music on the tv"), 4);
        let before = asked();
        answer(&mut desk, &asks_for(8, "play music on the tv", 3)).0.unwrap();
        assert_eq!(asked(), before + 1, "a request that is not typed looks anew");
    }

    /// Drawing them takes the CPU from the model.
    #[test]
    fn rows_wait_for_a_model_that_starts_at_once() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let (_let_go, _, mind) = slow();
        desk.mind = mind;
        // Newer words end it before the rows are late, and then once they came.
        for late in [false, true] {
            let (started, came) = (Instant::now(), std::cell::Cell::new(None));
            let mut looks = 0;
            let mut look = |_| {
                looks += 1;
                assert!(started.elapsed() < Duration::from_secs(15), "the rows never come");
                match late {
                    true if came.get().is_none() => Behind::Nothing,
                    false if looks < 3 => Behind::Nothing,
                    _ => Behind::Words("more".into(), Instant::now()),
                }
            };
            let event = desk.ask(&asks_for(1, FOR_MODEL, 3), &mut look, &mut |event| {
                assert_eq!(event["event"], "matches");
                came.set(Some(started.elapsed()));
            });
            assert_eq!(event, Err(model::STOPPED.into()));
            assert!(came.get().is_none_or(|after| after >= ROWS_WAIT), "{:?}", came.get());
            assert!(came.get().is_some() || !late);
            assert_eq!(came.get().is_some(), desk.shown.is_some());
        }
    }

    #[test]
    fn an_ask_without_rows_gets_none() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        for (text, rows, some) in [(FOR_MODEL, 0, false), (FOR_MODEL, 3, true), (CLEAR, 0, false), ("xyzzy", 3, false)] {
            let (_, before) = answer(&mut desk, &asks_for(1, text, rows));
            assert_eq!((before.len(), desk.shown.is_some()), (usize::from(some), some), "{text} {rows}");
        }
    }

    #[test]
    fn an_answer_that_is_there_does_not_wait_for_the_keys() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let (let_go, held) = mpsc::channel::<()>();
        desk.rows = Some(Rows::held(held));
        let started = Instant::now();
        for text in ["tokyo night", CLEAR, "/help"] {
            let (event, before) = answer(&mut desk, &asks_for(1, text, 3));
            assert!(event.is_ok() && before.is_empty(), "{text}");
        }
        assert!(started.elapsed() < Duration::from_secs(10), "it waited for the keys");
        drop(let_go);
        // One for the model has time for them.
        assert_eq!(answer(&mut desk, &asks_for(2, FOR_MODEL, 3)).1.len(), 1);
    }

    #[test]
    fn a_private_answer_waits_for_enter() {
        let kit = Kit::new();
        kit.sys.reply("test state", "sesame");
        let mut desk = desk(&kit);
        let mut asked = asks_for(1, "what is the test word", 0);
        asked.typing = Some(Pace::new().key(Instant::now(), asked.text.len()));
        let (before, _) = answer(&mut desk, &asked);
        let wanted = json!({ "event": "question", "kind": "answer", "text": "Press Enter to see the test word.", "on_enter": "Reading the test word" });
        assert_eq!(before.unwrap(), wanted);
        assert!(!kit.sys.ran("test state"));
        asked.typing = None;
        let (after, _) = answer(&mut desk, &asked);
        assert_eq!(after.unwrap(), json!({ "event": "question", "kind": "answer", "text": "sesame", "secret": true }));
    }

    #[test]
    fn the_rows_of_a_question_can_be_picked() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let card = cards::find("test.flip").unwrap();
        let reading = || cards::act(card, Vec::new(), Evidence::Whole, &kit.here()).unwrap();
        let (event, rows) = from_card(&Read::Which(vec![reading(), reading()]), false, &kit.here()).unwrap().unwrap();
        assert_eq!((&event["event"], event["rows"].as_array().map(Vec::len)), (&json!("question"), Some(2)));
        let now = Instant::now();
        let quick = Ok(Some((event, By::Cards, rows)));
        desk.finish(&asks_for(7, "flip", 0), quick, [now, now], true, &mut |_| Behind::Nothing, &mut |_| ())
            .unwrap();
        let picked = pick(&mut desk, 8, 7, 1).unwrap().unwrap();
        assert_eq!((&picked["card"], &picked["picked"]), (&json!("test.flip"), &json!(true)));
    }

    /// The rows of a request are in `matches` or in its answer, and not in both.
    #[cfg(not(feature = "llama"))]
    #[test]
    fn an_answer_behind_its_rows_has_none() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        desk.mind = Mind::Ready(Box::new(Ready {
            model: Model,
            grammar: StaticGrammar::of(1, &kit.lists),
            lists: kit.lists.clone(),
            stamp: model::stamp(),
        }));
        for (rows, in_answer) in [(0, true), (3, false)] {
            let (event, before) = answer(&mut desk, &asks_for(1, "what is the best resolution for a monitor", rows));
            assert_eq!((before.is_empty(), event.unwrap().get("found").is_some()), (in_answer, in_answer), "{rows}");
        }
    }

    /// "How do I" can come to a question with rows of its own, behind other rows.
    #[cfg(not(feature = "llama"))]
    #[test]
    fn a_pick_is_for_the_rows_that_came_last() {
        let mut kit = Kit::new();
        let file = kit.paths.app_dirs[0].join("firefox.desktop");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "[Desktop Entry]\nType=Application\nName=Firefox\nExec=firefox\n").unwrap();
        kit.apps = Shelf::read(&kit.paths);
        kit.sys.reply("hypr j/clients", "[]").reply("hypr j/activewindow", "{}");
        let mut desk = desk(&kit);
        desk.mind = Mind::Ready(Box::new(Ready {
            model: Model,
            grammar: StaticGrammar::of(1, &kit.lists),
            lists: kit.lists.clone(),
            stamp: model::stamp(),
        }));
        let (event, before) = answer(&mut desk, &asks_for(3, "where is my firefox window", 3));
        let event = event.unwrap();
        assert_eq!((&event["event"], &event["rows"][0]["title"]), (&json!("question"), &json!("Open Firefox")));
        assert_eq!(before[0]["event"], "matches");
        let shown = desk.shown.as_ref().unwrap();
        assert_eq!((shown.seq, json!(shown.rows)), (3, event["rows"].clone()));
        assert_eq!(shown.rows[0].card.as_deref(), Some("open.app"));
    }

    /// The model is not asked for these words.
    #[cfg(not(feature = "llama"))]
    #[test]
    fn rows_are_not_sent_twice() {
        let kit = Kit::new();
        let found = |has_rows: bool| {
            let mut desk = crate::answer::Desk {
                model: &Model,
                grammar: &StaticGrammar::of(1, &kit.lists),
                here: kit.here(),
                near: &mut Near::later(),
                has_rows,
                rows: Vec::new(),
            };
            let (event, _, by) = desk.answer("what is the best resolution for a monitor").unwrap();
            assert_eq!((&event["event"], by), (&json!("question"), By::Desktop));
            event.get("found").is_some()
        };
        assert_eq!((found(false), found(true)), (true, false));
    }

    #[test]
    fn a_pick_runs_what_its_row_does() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let page = Row {
            open: Some("manual:monitors".into()),
            ..Row::new(find::Place::Manual, "Monitors".into())
        };
        let own = Row {
            actions: vec![Action::Cmd {
                argv: ["theme", "set", "Nord"].map(String::from).to_vec(),
            }],
            ..Row::new(find::Place::Key, "Nord".into())
        };
        let rows = vec![page, flip(&kit), own];
        desk.shown = Some(Shown { seq: 7, rows });
        let card = pick(&mut desk, 8, 7, 1).unwrap().unwrap();
        assert_eq!((&card["event"], &card["card"], &card["picked"]), (&json!("proposal"), &json!("test.flip"), &json!(true)));
        let own = pick(&mut desk, 9, 7, 2).unwrap().unwrap();
        assert_eq!((&own["detail"], &own["picked"]), (&json!("omarchy theme set Nord"), &json!(true)));
        // `makase open` is for a page. The last row is behind the end.
        assert_eq!((pick(&mut desk, 10, 7, 0), pick(&mut desk, 11, 7, 3)), (Ok(None), Ok(None)));
        // How it is now counts, and not how it was when the row was made.
        kit.sys.reply("test state", "flipped");
        assert_eq!(pick(&mut desk, 12, 7, 1).unwrap().unwrap()["text"], "The test switch is flipped already.");
    }

    #[test]
    fn a_pick_of_old_rows_is_skipped() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let shown = || Some(Shown { seq: 1, rows: vec![flip(&kit)] });
        let pick = |seq: u64, of: u64| format!("{}\n", json!({ "op": "pick", "seq": seq, "of": of, "row": 0 }));
        desk.shown = shown();
        let events = told(Script::of(&[&pick(2, 1), &pick(3, 2), &ask(4, "tokyo night"), &pick(5, 1)]), &mut desk);
        let kinds: Vec<(u64, &str)> = events.iter().map(|event| (event["seq"].as_u64().unwrap(), event["event"].as_str().unwrap())).collect();
        assert_eq!(kinds, [(2, "proposal"), (3, "skipped"), (4, "proposal"), (5, "skipped")]);

        // So is one that a newer request came in behind.
        desk.shown = shown();
        let events = told(Script::of(&[&[pick(6, 1), ask(7, "tokyo night")].concat()]), &mut desk);
        assert_eq!((&events[0], &events[1]["event"]), (&json!({ "event": "skipped", "seq": 6 }), &json!("proposal")));

        // The rows of a later request take their place.
        desk.shown = shown();
        answer(&mut desk, &asks_for(8, FOR_MODEL, 3)).1.pop().unwrap();
        assert_eq!(desk.shown.as_ref().unwrap().seq, 8);
        assert_eq!(desk.pick(9, 1, 0, &mut |_| Behind::Nothing), Ok(None));
    }

    #[test]
    fn a_pick_stops_the_request_that_runs() {
        let pick = "{\"op\":\"pick\",\"seq\":2,\"of\":1,\"row\":0}\n";
        let skipped = |seq: u64| json!({ "event": "skipped", "seq": seq });
        assert_eq!(overtaken(&ask(1, "one"), pick), [skipped(1), skipped(2)]);
        // One without a number is no pick, and stops nothing.
        assert_eq!(overtaken(&ask(1, "one"), "{\"op\":\"pick\",\"of\":1,\"row\":0}\n")[0]["event"], "question");
    }

    #[test]
    fn one_final_event_for_each_seq() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let (_let_go, _, mind) = slow();
        desk.mind = mind;
        let with_rows = |seq: u64, text: &str, typing: bool| format!("{}\n", json!({ "op": "ask", "seq": seq, "text": text, "rows": 3, "typing": typing }));
        let pick = |seq: u64, of: u64| format!("{}\n", json!({ "op": "pick", "seq": seq, "of": of, "row": 0 }));
        let (go, drop) = ("{\"op\":\"go\",\"seq\":0}\n", "{\"op\":\"drop\"}\n");
        let missed = "{\"op\":\"missed\",\"text\":\"make it cozy\",\"why\":\"not_taken\",\"near\":[]}\n";
        let burst = [with_rows(6, "one", true), with_rows(7, "two", true), pick(8, 5)].concat();
        let mut script = Script::of(&[
            &with_rows(1, FOR_MODEL, false),
            &with_rows(2, CLEAR, true),
            go,
            &with_rows(3, FOR_MODEL, true),
            drop,
            missed,
            &with_rows(4, "undo", false),
            &with_rows(5, FOR_MODEL, false),
            &burst,
            &with_rows(9, CLEAR, false),
        ]);
        // A few looks find nothing, and then the next line is there.
        script.looks = 5;
        let events = told(script, &mut desk);
        let last = |seq: u64| events.iter().filter(|event| event["seq"] == seq && event["event"] != "matches").count();
        assert_eq!((1..=9).map(last).collect::<Vec<_>>(), [1; 9], "{events:#?}");
        assert!(
            events.iter().all(|event| event["seq"].as_u64().is_some_and(|seq| (1..=9).contains(&seq))),
            "nothing else gets one"
        );
        for seq in 1..=9 {
            let of: Vec<&Value> = events.iter().filter(|event| event["seq"] == seq).collect();
            assert!(of.len() <= 2 && of.last().unwrap()["event"] != "matches", "{of:?}");
        }
        assert!(events.iter().any(|event| event["event"] == "matches"));
    }

    #[test]
    fn the_box_hears_while_the_list_of_failed_requests_is_on() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let line = format!("{}\n", json!({ "op": "ask", "seq": 1, "text": FOR_MODEL, "rows": 3 }));
        let script = || Script::of(&[&ask(2, CLEAR), &ask(3, "undo"), "{\"op\":\"pick\",\"seq\":4,\"of\":9,\"row\":0}\n"]);
        assert!(told(script(), &mut desk).iter().all(|event| event.get("misses").is_none()));
        std::fs::write(kit.paths.state_dir.join("misses.on"), "").unwrap();
        let events = told(script(), &mut desk);
        assert_eq!(events.len(), 3);
        assert!(events.iter().all(|event| event["misses"] == true), "{events:?}");
        assert_eq!(told(Script::of(&[&line]), &mut desk)[0].get("misses"), None, "`matches` ends nothing");
    }

    #[test]
    fn a_miss_is_passed_on_whole_or_not_at_all() {
        struct Heard(Vec<(String, Why, Vec<String>)>);
        impl Answers for Heard {
            fn ask(&mut self, _: &Asked, _: &mut Look, _: &mut Tell) -> Result<Value, String> {
                panic!("nothing was asked")
            }
            fn pick(&mut self, _: u64, _: u64, _: usize, _: &mut Look) -> Result<Option<Value>, String> {
                panic!("nothing was picked")
            }
            fn missed(&mut self, text: &str, why: Why, near: &[String]) {
                self.0.push((text.into(), why, near.to_vec()));
            }
            fn wants_misses(&self) -> bool {
                true
            }
        }
        let mut heard = Heard(Vec::new());
        let events = told(
            Script::of(&[
                "{\"op\":\"missed\",\"text\":\" make  it cozy\",\"why\":\"not_taken\",\"near\":[\"night.on\"]}\n",
                "{\"op\":\"missed\",\"text\":\"make it cozy\",\"why\":\"bored\",\"near\":[]}\n",
                "{\"op\":\"missed\",\"why\":\"refused\"}\n",
            ]),
            &mut heard,
        );
        assert!(events.is_empty());
        assert_eq!(heard.0, [("make it cozy".to_string(), Why::NotTaken, vec!["night.on".to_string()])]);
    }

    #[test]
    fn a_look_at_the_files_is_taken_now_and_then() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let asked = || kit.sys.calls.borrow().iter().filter(|call| *call == "omarchy theme list").count();
        for _ in 0..3 {
            assert_eq!(desk.known.refresh(), Ok(true));
        }
        assert_eq!(asked(), 1);
        kit.sys.reply("omarchy theme list", "Nord\nRose Pine\n");
        desk.known.looked = Instant::now() - LOOK_AGAIN;
        assert_eq!(desk.known.refresh(), Ok(false), "without a mark there is no telling");
        assert_eq!((asked(), desk.known.lists.themes[1].as_str()), (2, "Rose Pine"));
        // So are the apps, once there is another one.
        let apps = &kit.paths.app_dirs[0];
        std::fs::create_dir_all(apps).unwrap();
        std::fs::write(apps.join("org.example.Painter.desktop"), "[Desktop Entry]\nType=Application\nName=Painter\nExec=painter\n").unwrap();
        desk.known.looked = Instant::now() - LOOK_AGAIN;
        desk.known.refresh().unwrap();
        assert_eq!(desk.known.apps.all(), Shelf::read(&kit.paths).all());
        // It looks again at once when the look did not work.
        desk.known.looked = Instant::now() - LOOK_AGAIN;
        kit.sys.fail("omarchy commands --all --json", "");
        assert!(desk.known.refresh().is_err() && desk.known.refresh().is_err());
    }

    /// "Which way?", "left".
    #[test]
    fn the_answer_to_a_question_fills_its_slot() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let typed = |text: &'static str| Asked {
            typing: Some(Pace::new().key(Instant::now(), text.len())),
            ..asks_for(1, text, 0)
        };
        let mut say = |asked: &Asked| {
            desk.mind = Mind::Gone;
            desk.without_model(asked, &mut |_| Behind::Nothing).unwrap().map(|(event, ..)| event)
        };
        let turns = |event: Option<Value>| event.is_some_and(|event| event["card"] == "test.turn" && event["once"] == false);
        // The box has the question before Enter, and does not ask for it again.
        for question in [typed("turn the test switch"), asks_for(1, "turn the test switch", 0)] {
            let event = say(&question).unwrap();
            assert_eq!((&event["text"], &event["asks"]), (&json!("Which side?"), &json!(true)));
            // No version on the way to the answer uses the question up.
            for text in ["to the", "left", "to the left"] {
                assert_eq!(turns(say(&typed(text))), text != "to the", "{text}");
            }
            assert!(turns(say(&asks_for(2, "left", 0))));
            assert!(!turns(say(&asks_for(3, "left", 0))), "it was for one request");
        }
        // Anything else is a request of its own, and ends the question.
        say(&asks_for(4, "turn the test switch", 0));
        assert_eq!(say(&asks_for(5, CLEAR, 0)).unwrap()["card"], "test.flip");
        assert!(!turns(say(&asks_for(6, "left", 0))));
        // So does a plan that was applied meanwhile, and a minute.
        say(&asks_for(7, "turn the test switch", 0));
        let after = Asked {
            after: Some("1f"),
            ..asks_for(8, "left", 0)
        };
        assert!(!turns(say(&after)));
        say(&asks_for(9, "turn the test switch", 0));
        desk.asking.as_mut().unwrap().since = Instant::now().checked_sub(ASKS_FOR).unwrap();
        let late = desk.without_model(&asks_for(10, "left", 0), &mut |_| Behind::Nothing).unwrap();
        assert!(!turns(late.map(|(event, ..)| event)));
    }

    #[test]
    fn a_question_can_be_dropped_and_an_answer_can_go_on() {
        let kit = Kit::new();
        for (zone, time) in [("Europe/London", "03:01"), ("Asia/Tokyo", "12:01")] {
            kit.sys
                .reply(&format!("env TZ={zone} date +%H:%M on %A, %-d %B %z"), &format!("{time} on Friday, 1 January +0000\n"));
        }
        let mut desk = desk(&kit);
        let typed = |text: &'static str| Asked {
            typing: Some(Pace::new().key(Instant::now(), text.len())),
            ..asks_for(1, text, 0)
        };
        let say = |desk: &mut Desk, asked: &Asked| {
            desk.mind = Mind::Gone;
            desk.without_model(asked, &mut |_| Behind::Nothing).unwrap().map(|(event, ..)| event).unwrap_or_default()
        };
        // "No" can be on the way to "north".
        say(&mut desk, &asks_for(1, "turn the test switch", 0));
        assert_eq!(say(&mut desk, &typed("no"))["text"], "Nothing was changed.");
        assert!(desk.asking.is_some());
        assert_eq!(say(&mut desk, &asks_for(2, "never mind", 0))["text"], "Nothing was changed.");
        assert!(desk.asking.is_none());
        // It asks once more when the answer does not say which.
        say(&mut desk, &asks_for(3, "turn the test switch", 0));
        assert_eq!(say(&mut desk, &asks_for(4, "the other way", 0))["text"], "Which side?");
        assert_eq!(say(&mut desk, &asks_for(5, "left", 0))["card"], "test.turn");
        // What the model asked about.
        desk.asking = Some(Asking::new(Asks::More("set the volume".into()), None));
        assert_eq!(say(&mut desk, &asks_for(6, "40", 0))["summary"], "Volume: 40%");
        // The time in another place goes on to the next place, and a name alone does not.
        assert!(say(&mut desk, &asks_for(7, "what time is it in london", 0))["text"].as_str().unwrap().contains("03:01"));
        assert!(say(&mut desk, &asks_for(8, "and in tokyo", 0))["text"].as_str().unwrap().contains("12:01"));
        assert!(!say(&mut desk, &asks_for(9, "tokyo night", 0)).to_string().contains("Asia/Tokyo"));
    }

    /// "The shutdown" was planned as a shutdown right now.
    #[test]
    fn a_name_behind_something_about_timers_is_the_timer() {
        let kit = Kit::new();
        let now = journal::now();
        let tea = |id: u64, text: &str| json!({ "unit": format!("omarchy-reminder-20m-{id}"), "message": text, "minutes": 20, "at": now + 1200 + id });
        let list = |like: &str| format!("systemctl --user list-timers --all --output=json makase-{like}.timer");
        let shutdown = json!([{ "unit": "makase-shutdown.timer", "next": (now + 7200) * 1_000_000 }]).to_string();
        kit.sys
            .reply("omarchy reminder show --json", &json!({ "reminders": [tea(1, "tea"), tea(2, "green tea")] }).to_string());
        kit.sys.reply(&list("*"), &shutdown).reply(&list("shutdown"), &shutdown);
        let say = |desk: &mut Desk, text: &'static str, after: Option<&'static str>| {
            desk.mind = Mind::Gone;
            let asked = Asked { after, ..asks_for(1, text, 0) };
            desk.without_model(&asked, &mut |_| Behind::Nothing).unwrap().map(|(event, ..)| event).unwrap_or_default()
        };
        // A question, a change of one that is not set, and one that was made.
        for (first, answer, title, which) in [
            ("cancel the timer", "the shutdown", "Cancel the shutdown", "makase-shutdown"),
            ("cancel the timer", "shut down", "Cancel the shutdown", "makase-shutdown"),
            ("cancel the coffee timer", "the one that shuts down", "Cancel the shutdown", "makase-shutdown"),
            ("cancel the coffee timer", "green tea", "Cancel \"green tea\"", "omarchy-reminder-20m-2"),
            ("cancel the coffee timer", "just tea", "Cancel \"tea\"", "omarchy-reminder-20m-1"),
            ("add 5 minutes to the timer", "shutdown", "Add 5 minutes to the shutdown", "makase-shutdown"),
        ] {
            let mut desk = desk(&kit);
            let asked = say(&mut desk, first, None);
            assert_eq!((&asked["event"], &asked["asks"]), (&json!("question"), &json!(true)), "{first}");
            let event = say(&mut desk, answer, None);
            assert!(
                event["event"] == "proposal" && event["summary"].as_str().unwrap_or_default().starts_with(title),
                "{first}, {answer}: {event}"
            );
            assert!(event["detail"].as_str().unwrap().contains(which), "{first}, {answer}: {event}");
        }
        let mut desk = desk(&kit);
        let did = Action::Do {
            card: "timer.stop".into(),
            with: vec!["omarchy-reminder-20m-3".into()],
            on: None,
        };
        desk.planned.push(("1f".into(), vec![did]));
        assert!(say(&mut desk, "shutdown", Some("1f"))["summary"].as_str().unwrap().starts_with("Cancel the shutdown"));
        // It was the shutdown that went, so there is none any more.
        let kit = Kit::new();
        kit.sys.reply("omarchy reminder show --json", r#"{"reminders":[]}"#);
        kit.sys.reply(&list("*"), "[]").reply(&list("shutdown"), "[]");
        let mut desk = self::desk(&kit);
        let did = Action::Do {
            card: "timer.stop".into(),
            with: vec!["makase-shutdown".into()],
            on: None,
        };
        desk.planned.push(("1f".into(), vec![did]));
        assert!(say(&mut desk, "shutdown", Some("1f"))["text"].as_str().unwrap().starts_with("No shutdown is set. "));
        // The model may take such an answer for an order.
        let now = json!({ "event": "proposal", "detail": "omarchy system shutdown" });
        assert_eq!(desk.no_shutdown_now(now.clone(), Some("1f"))["text"], timers::NO_SHUTDOWN_NOW);
        for text in ["shutdow", "shutdwon", "turn it off"] {
            let event = say(&mut desk, text, Some("1f"));
            assert!(!event["detail"].as_str().unwrap_or_default().contains("system shutdown"), "{text}: {event}");
        }
        assert_eq!(say(&mut desk, "shut down the computer", Some("1f"))["detail"], "omarchy system shutdown");
        say(&mut desk, "cancel the timer", None);
        assert_eq!(desk.no_shutdown_now(now.clone(), None)["text"], timers::NO_SHUTDOWN_NOW);
        // After something else it is an order again.
        say(&mut desk, "volume 40", None);
        assert_eq!(desk.no_shutdown_now(now.clone(), None), now);
        assert_ne!(say(&mut desk, "shutdown", None)["event"], "question");
    }

    /// "Left" could be the bar, which was moved before the question.
    #[test]
    fn the_question_is_newer_than_the_last_change() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let bar = Action::Cmd {
            argv: ["bar", "position", "top"].map(String::from).to_vec(),
        };
        desk.planned.push(("1f".into(), vec![bar]));
        let mut say = |text: &'static str| {
            let asked = Asked {
                after: Some("1f"),
                ..asks_for(1, text, 0)
            };
            desk.without_model(&asked, &mut |_| Behind::Nothing).unwrap().map(|(event, ..)| event).unwrap_or_default()
        };
        say("turn the test switch");
        assert_eq!(say("left")["card"], "test.turn");
        assert_eq!(say("left")["detail"], "omarchy bar position left");
        // Typed on behind the question, which is still in the box.
        say("turn the test switch");
        assert_eq!(say("turn the test switch twice")["card"], Value::Null);
        say("turn the test switch");
        assert_eq!(say("turn the test switch: left")["card"], "test.turn");
    }

    /// A session that was told of a change, or reads of one in the journal.
    fn after(kit: &Kit, did: Action, text: &str, is_open: bool) -> Value {
        let mut desk = desk(kit);
        std::fs::create_dir_all(&kit.paths.state_dir).unwrap();
        if is_open {
            desk.planned.push(("1f".into(), vec![did]));
        } else {
            let entry = journal::Entry {
                did: vec![did],
                ..journal::Entry::new("1f".into(), "x", Vec::new())
            };
            journal::record_applied(&kit.paths, entry, &[]).unwrap();
        }
        let last = desk.last_plan(is_open.then_some("1f"));
        let asked = Asked {
            after: last.as_deref(),
            ..asks_for(1, "", 0)
        };
        let asked = Asked { text, ..asked };
        let event = desk.without_model(&asked, &mut |_| Behind::Nothing);
        event.ok().flatten().map(|(event, ..)| event).unwrap_or_default()
    }

    #[test]
    fn a_box_that_is_opened_again_goes_on_from_the_last_change() {
        let kit = Kit::new();
        let volume = || Action::Cmd {
            argv: ["audio", "output", "volume", "raise"].map(String::from).to_vec(),
        };
        let (open, again) = (after(&kit, volume(), "a bit more", true), after(&kit, volume(), "a bit more", false));
        assert_eq!((&open["summary"], &open["once"]), (&again["summary"], &json!(true)));
        // It is to be read there.
        assert_ne!(again["once"], true);
        journal::record_undone(&kit.paths, "1f").unwrap();
        let mut desk = desk(&kit);
        assert_eq!(desk.last_plan(None), None);
        // A session that was started again knows the plan the box names.
        let old = journal::Entry {
            did: vec![volume()],
            at: journal::now() - 2 * GOES_ON_FOR,
            ..journal::Entry::new("2f".into(), "x", Vec::new())
        };
        journal::record_applied(&kit.paths, old, &[]).unwrap();
        assert_eq!((desk.last_plan(None), desk.last_plan(Some("2f")).as_deref()), (None, Some("2f")));
        assert_eq!(desk.earlier, None);
    }

    #[test]
    fn it_is_never_the_window_after_a_change_of_the_bar() {
        let kit = Kit::new();
        let bar = || Action::Cmd {
            argv: ["bar", "position", "bottom"].map(String::from).to_vec(),
        };
        for text in ["make it bigger", "put it on the tv", "center it"] {
            let said = after(&kit, bar(), text, true);
            assert!(
                said["text"].as_str().is_some_and(|text| text.starts_with("Makase cannot do that with the bar.")),
                "{text}: {said}"
            );
        }
        assert_eq!(after(&kit, bar(), "make it see through", true)["card"], "bar.clear");
        assert_eq!(after(&kit, bar(), "the other way", true)["detail"], "omarchy bar position top");
        assert!(
            after(&kit, bar(), "make it bigger", false)["text"].is_null(),
            "it is the window in a box that was opened again"
        );
    }

    #[test]
    fn a_change_of_the_screen_is_told_under_a_number_that_nothing_has() {
        struct Waits;
        impl Answers for Waits {
            fn ask(&mut self, asked: &Asked, _look: &mut Look, _tell: &mut Tell) -> Result<Value, String> {
                Ok(json!({ "event": "question", "text": asked.text }))
            }
            fn pick(&mut self, _seq: u64, _of: u64, _row: usize, _look: &mut Look) -> Result<Option<Value>, String> {
                Ok(None)
            }
            fn missed(&mut self, _text: &str, _why: Why, _near: &[String]) {}
            fn wants_misses(&self) -> bool {
                false
            }
            fn waits(&mut self) -> Option<Value> {
                Some(json!({ "event": "waits", "id": "a", "left": 9 }))
            }
        }
        let line = "{\"op\":\"waits\",\"seq\":0}\n";
        let events = told(Script::of(&[line, &ask(1, "one")]), &mut Waits);
        assert_eq!(events[0], json!({ "event": "waits", "id": "a", "left": 9, "seq": 0 }));
        assert_eq!((events.len(), &events[1]["text"]), (2, &json!("one")));
        // Most of the time nothing waits, and nothing is said.
        let (events, asked) = session(Script::of(&[line, &ask(1, "one")]));
        assert_eq!((events.len(), asked), (1, vec!["one".to_string()]));
    }

    /// The weather can take 8 seconds.
    #[test]
    fn a_newer_request_ends_the_wait_for_a_slow_answer() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let (let_go, held) = mpsc::channel::<()>();
        let held = std::sync::Mutex::new(held);
        desk.slow = Some(Arc::new(move |_, _| {
            let _ = held.lock().unwrap().recv_timeout(Duration::from_secs(20));
            Ok(Some(json!({ "event": "question", "text": "sesame", "secret": true })))
        }));
        let secret = asks_for(1, "what is the test word", 0);
        let started = Instant::now();
        let mut looks = 0;
        let mut newer = |_| {
            looks += 1;
            if looks < 3 {
                Behind::Nothing
            } else {
                Behind::Words("more".into(), Instant::now())
            }
        };
        assert_eq!(desk.ask(&secret, &mut newer, &mut |_| ()), Err(model::STOPPED.into()));
        desk.shown = Some(Shown {
            seq: 1,
            rows: vec![Row::of(&cards::act(cards::find("test.secret").unwrap(), Vec::new(), Evidence::Whole, &kit.here()).unwrap())],
        });
        assert_eq!(desk.pick(2, 1, 0, &mut newer), Err(model::STOPPED.into()));
        assert!(started.elapsed() < Duration::from_secs(10));
        // Nobody asks on this thread, and the answer comes when it is there.
        assert!(!kit.sys.ran("test state"));
        drop(let_go);
        let event = desk.ask(&secret, &mut |_| Behind::Nothing, &mut |_| ()).unwrap();
        assert_eq!((&event["text"], &event["secret"]), (&json!("sesame"), &json!(true)));
        // Before Enter there is no answer, however quick it is.
        let typed = Asked {
            typing: Some(Pace::new().key(Instant::now(), secret.text.len())),
            ..secret
        };
        assert_eq!(desk.ask(&typed, &mut |_| Behind::Nothing, &mut |_| ()).unwrap()["on_enter"], "Reading the test word");
    }

    /// The same in a question that the model's side answers.
    #[cfg(not(feature = "llama"))]
    #[test]
    fn a_slow_answer_to_how_do_i_is_given_by_the_session() {
        let kit = Kit::new();
        kit.sys.reply("omarchy menu keybindings --print", "SUPER + F → Full screen\n");
        let mut desk = desk(&kit);
        desk.near.leaves_slow = true;
        desk.slow = Some(Arc::new(|_, _| Ok(Some(json!({ "event": "question", "text": "sesame", "secret": true })))));
        desk.mind = Mind::Ready(Box::new(Ready {
            model: Model,
            grammar: StaticGrammar::of(1, &kit.lists),
            lists: kit.lists.clone(),
            stamp: model::stamp(),
        }));
        let (event, _) = answer(&mut desk, &asks_for(1, "how do i see the test word", 0));
        assert_eq!(event.unwrap()["text"], "sesame");
        assert!(!kit.sys.ran("test state"));
        kit.sys.reply("lspci", "00:02.0 VGA compatible controller: Maker Chip 9 (rev 01)\n");
        let (event, _) = answer(&mut desk, &asks_for(2, "how do i know which gpu i have", 0));
        assert!(event.unwrap()["text"].as_str().unwrap().contains("graphics chip"));
    }

    #[test]
    fn what_ended_without_makase_is_said_once() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        std::fs::create_dir_all(&kit.paths.state_dir).unwrap();
        std::fs::write(kit.paths.state_dir.join("quiet.json"), r#"{"set":7}"#).unwrap();
        let found = |set: u64| {
            let says = || "Do not disturb is still on.".into();
            let what = timers::Gone::Quiet(set);
            let thread = std::thread::spawn(move || vec![timers::Lost { says: says(), what }]);
            while !thread.is_finished() {
                std::thread::yield_now();
            }
            Some(thread)
        };
        // A new timer was set since then.
        desk.lost = found(6);
        assert_eq!(desk.also(), None);
        desk.lost = found(7);
        let events = told(Script::of(&["not json\n", &ask(1, CLEAR), &ask(2, CLEAR)]), &mut desk);
        let also: Vec<Option<&str>> = events.iter().map(|event| event.get("also").and_then(Value::as_str)).collect();
        assert_eq!(also, [None, Some("Do not disturb is still on."), None]);
        // Each ends with words to type, so the next one starts on a line of its own.
        let notes = json!([{ "unit": "a", "at": 9, "since": 1 }, { "unit": "b", "at": 9, "since": 1 }]);
        std::fs::write(kit.paths.state_dir.join("timers.json"), notes.to_string()).unwrap();
        let notes: Vec<timers::Kept> = serde_json::from_value(notes).unwrap();
        let both = |says: &str, note: &timers::Kept| timers::Lost {
            says: says.into(),
            what: timers::Gone::Timer(note.clone()),
        };
        let both = vec![both("Type: one", &notes[0]), both("Type: two", &notes[1])];
        let thread = std::thread::spawn(move || both);
        while !thread.is_finished() {
            std::thread::yield_now();
        }
        desk.lost = Some(thread);
        assert_eq!(desk.also().as_deref(), Some("Type: one\nType: two"));
        // A session does not wait for it.
        let (let_go, held) = mpsc::channel::<()>();
        desk.lost = Some(std::thread::spawn(move || held.recv().map_or(Vec::new(), |()| Vec::new())));
        assert_eq!(desk.also(), None);
        drop(let_go);
    }

    /// The rows under a complaint can be taken like any others.
    #[test]
    fn a_complaint_has_rows_and_no_plan() {
        let kit = Kit::new();
        let mut desk = desk(&kit);
        let (event, _) = answer(&mut desk, &asks_for(3, "there is no sound", 0));
        let event = event.unwrap();
        assert_eq!(
            (&event["event"], &event["rows"][0]["card"], event.get("id")),
            (&json!("question"), &json!("panel.sound"), None)
        );
        assert_eq!(pick(&mut desk, 4, 3, 0).unwrap().unwrap()["card"], "panel.sound");
    }
}

//! Where a plain-English request becomes an `Action`.
//!
//! The model runs inside this process through llama.cpp, on the CPU. The
//! model file sits in the page cache and the evaluated system prompt sits in
//! a small state file, so a new process only has to read the request's own
//! few words. The background service fills both at login. While the text box
//! is open, `makase session` keeps the model and that state in memory, and a
//! request there skips the loading as well.
//!
//! Built without the `llama` feature, `Model::open` returns an error and the
//! rest of the binary works as before.

use crate::grammar::Lists;
use crate::system::Paths;
#[cfg(feature = "llama")]
use crate::turn::{Found, Turn};
use std::path::PathBuf;

/// The smallest context made. It holds the usual prefix of about 160 tokens,
/// the longest request in English and a full reply. The memory for past
/// tokens is sized by this number, and at 4,096 it was most of what a
/// request used. The shim makes a larger context for a prompt that needs one.
#[cfg(feature = "llama")]
const CONTEXT_TOKENS: i32 = 512;
/// The most tokens a reply may take: three actions in the JSON form, and in
/// the compact form of wire version 2, where the same three are far shorter.
#[cfg(feature = "llama")]
const REPLY_TOKENS: i32 = 160;
#[cfg(feature = "llama")]
const REPLY_TOKENS_V2: i32 = 96;
/// The same for a pick: a number and a value of `grammar::LONGEST_VALUE` letters,
/// each of which may be a token of its own.
#[cfg(feature = "llama")]
const PICK_TOKENS: i32 = 64;

#[derive(Debug, Clone, Copy, Default)]
#[repr(C)]
pub struct Timing {
    pub prompt_tokens: i32,
    pub cached_tokens: i32,
    pub output_tokens: i32,
    /// 1 when the model ended its reply, 0 when the token limit cut it off.
    pub ended: i32,
    pub prompt_ms: f64,
    pub decode_ms: f64,
    /// How many threads the last step ran on.
    pub threads: i32,
    /// How often the model ran for the reply.
    pub steps: i32,
    /// How much of the request was still there from the one before it.
    pub kept_tokens: i32,
    /// How likely the model held the token it was least sure of, from 0 to 1.
    /// 0 with `steps` at 0 only says that no model was asked.
    pub sureness: f64,
    /// The same for the first token alone, which is the number of a pick.
    pub first: f64,
}

impl Timing {
    /// Counts another run of the model for the same request.
    pub fn add(&mut self, more: &Timing) {
        self.sureness = self.sureness.min(more.sureness);
        self.prompt_tokens += more.prompt_tokens;
        self.cached_tokens += more.cached_tokens;
        self.output_tokens += more.output_tokens;
        self.prompt_ms += more.prompt_ms;
        self.decode_ms += more.decode_ms;
        self.threads = more.threads;
        self.steps += more.steps;
        self.kept_tokens += more.kept_tokens;
    }
}

/// Where `makase setup` puts the model: the user's data directory.
pub fn user_model_path() -> Option<PathBuf> {
    if let Some(data) = crate::system::env("XDG_DATA_HOME").map(PathBuf::from) {
        return Some(data.join("makase/makase.gguf"));
    }
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share/makase/makase.gguf"))
}

/// `MAKASE_MODEL`, then the user's data directory, then the system one.
pub fn model_path() -> Result<PathBuf, String> {
    if let Some(path) = crate::system::env("MAKASE_MODEL").map(PathBuf::from) {
        return if path.is_file() {
            Ok(path)
        } else {
            Err(format!("MAKASE_MODEL points at {}, which is not a file", path.display()))
        };
    }
    let places: Vec<PathBuf> = user_model_path().into_iter().chain([PathBuf::from("/usr/share/makase/makase.gguf")]).collect();
    places
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| "no model found. Run `makase setup` to download it".to_string())
}

/// How the memory for past tokens is stored: one byte a number, or two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Memory {
    Q8,
    F16,
}

impl Memory {
    /// `MAKASE_KV=f16` or `q8` picks one, for measuring them side by side.
    pub fn from_env() -> Self {
        match std::env::var("MAKASE_KV").as_deref() {
            Ok("f16") => Memory::F16,
            Ok("q8") => Memory::Q8,
            _ => DEFAULT_MEMORY,
        }
    }
}

/// How many replies are kept. Each key typed adds one or two.
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
const KEPT_REPLIES: usize = 64;

/// A reply the model gave, with the request and the grammar it was given.
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
struct Kept {
    request: String,
    grammar: String,
    reply: String,
    timing: Timing,
}

/// The last few replies, the one used last at the end. A session reads a word
/// ahead while it is typed, and the parts of a list come back with every key
/// after them. Both find the reply here.
#[derive(Default)]
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
struct Replies(Vec<Kept>);

#[cfg_attr(not(feature = "llama"), allow(dead_code))]
impl Replies {
    fn find(&mut self, request: &str, grammar: &str) -> Option<(String, Timing)> {
        let at = self.0.iter().position(|kept| kept.request == request && kept.grammar == grammar)?;
        self.0[at..].rotate_left(1);
        self.0.last().map(|kept| (kept.reply.clone(), kept.timing))
    }

    /// The model does not run for a kept reply, so it costs nothing. The steps
    /// stay, because none would say that no model was asked.
    fn keep(&mut self, request: &str, grammar: &str, reply: &str, timing: &Timing) {
        self.0.push(Kept {
            request: request.into(),
            grammar: grammar.into(),
            reply: reply.into(),
            timing: Timing {
                ended: timing.ended,
                threads: timing.threads,
                steps: timing.steps,
                sureness: timing.sureness,
                first: timing.first,
                ..Timing::default()
            },
        });
        let extra = self.0.len().saturating_sub(KEPT_REPLIES);
        self.0.drain(..extra);
    }
}

/// The error of a request that was stopped. See `Model::unless`.
pub const STOPPED: &str = "a newer request has come in";

/// Two bytes a number, as in every release so far. One byte halves a few
/// megabytes of memory, and it changed two replies in 2,000 test requests
/// with the 0.3 model. A new model has to pass every test with it first.
pub const DEFAULT_MEMORY: Memory = Memory::F16;

/// Whether the state of the prompt can be kept. llama.cpp reads it back as
/// it is, so it has to come from a folder that is the user's alone.
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
fn state_folder(paths: &Paths) -> bool {
    crate::system::private_dir(&paths.state_dir).is_ok() && crate::cache::check_dir(&paths.state_dir).is_ok()
}

/// How long after the last write a half-written state counts as abandoned.
/// Writing one takes well under a second.
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
const LEFT_OVER: std::time::Duration = std::time::Duration::from_secs(600);

/// One state file per model file and kind of memory. A changed model gets a
/// new name, and the old state is removed so it can never be loaded into the
/// wrong weights. Releases before 0.4.0 wrote `prefix-` files for a context
/// of another shape, and those go too.
fn state_path(paths: &Paths, model: &std::path::Path, memory: Memory) -> PathBuf {
    let meta = std::fs::metadata(model).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let modified = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    // FNV-1a over the path, size and mtime.
    let mut hash: u64 = 0xcbf29ce484222325;
    let kind = [u8::from(memory == Memory::Q8)];
    for byte in model.to_string_lossy().bytes().chain(size.to_le_bytes()).chain(modified.to_le_bytes()).chain(kind) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    let name = format!("prefix2-{hash:016x}.state");
    if let Ok(dir) = std::fs::read_dir(&paths.state_dir) {
        for entry in dir.flatten() {
            let other = entry.file_name().to_string_lossy().into_owned();
            let ours = other.starts_with("prefix-") || other.starts_with("prefix2-");
            // A file some process is still writing ends in `.tmp` and is left
            // alone. One that nobody has added to for a while is what a
            // process left when it was killed, and it can be 90 MB.
            let left = || {
                let age = entry.metadata().and_then(|meta| meta.modified()).ok().and_then(|written| written.elapsed().ok());
                age.is_some_and(|age| age > LEFT_OVER)
            };
            if ours && other != name && (other.ends_with(".state") || (other.ends_with(".tmp") && left())) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let state = paths.state_dir.join(name);
    crate::cache::clear_strange(&state);
    state
}

/// True when some process saved the state of the prompt for this model less
/// than `within` ago. The model file is in memory then, and the background
/// service has nothing to add by running it again.
pub fn primed_lately(paths: &Paths, within: std::time::Duration) -> bool {
    let Ok(model) = model_path() else { return false };
    let state = state_path(paths, &model, Memory::from_env());
    std::fs::metadata(state)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|written| written.elapsed().ok())
        .is_some_and(|age| age < within)
}

/// The size and time of the model file. A session compares it between
/// requests to notice that a new model has taken the old one's place.
pub fn stamp() -> Option<(PathBuf, u64, std::time::SystemTime)> {
    let path = model_path().ok()?;
    let meta = std::fs::metadata(&path).ok()?;
    Some((path, meta.len(), meta.modified().ok()?))
}

/// Reads the model, and the saved prompt state beside it, so both are in
/// memory by the time a request needs them. The text box starts this as it
/// opens. After a long time unused, or right after login, the model would
/// otherwise come off the disk while the user waits for a plan.
pub fn page_in(paths: &Paths) {
    use std::io::Read;
    let Ok(model) = model_path() else { return };
    let mut files = vec![model];
    if let Ok(dir) = std::fs::read_dir(&paths.state_dir) {
        files.extend(dir.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|ext| ext == "state")));
    }
    let mut buffer = vec![0u8; 1 << 20];
    for file in files {
        let Ok(mut file) = std::fs::File::open(file) else { continue };
        while file.read(&mut buffer).is_ok_and(|n| n > 0) {}
    }
}

#[cfg(feature = "llama")]
mod ffi {
    use super::Timing;
    use std::os::raw::{c_char, c_void};

    #[repr(C)]
    pub struct Raw {
        _private: [u8; 0],
    }

    extern "C" {
        pub fn mk_load(path: *const c_char, n_ctx: i32, kv_q8: i32, err: *mut c_char, err_cap: usize) -> *mut Raw;
        pub fn mk_free(model: *mut Raw);
        pub fn mk_set_threads(model: *mut Raw, n_threads: i32, may_drop: i32);
        pub fn mk_stop_when(model: *mut Raw, newer: Option<extern "C" fn(*mut c_void) -> bool>, data: *mut c_void);
        pub fn mk_is_stale(model: *mut Raw) -> i32;
        pub fn mk_one_token(model: *mut Raw, text: *const c_char) -> i32;
        pub fn mk_meta_u32(model: *mut Raw, key: *const c_char, fallback: i32) -> i32;
        pub fn mk_is_saved(model: *mut Raw, prefix: *const c_char, state_path: *const c_char) -> i32;
        pub fn mk_fits(model: *mut Raw, prefix: *const c_char) -> i32;
        #[cfg(test)]
        pub fn mk_prompt(model: *const Raw, prefix: *const c_char, request: *const c_char, suffix: *const c_char, out: *mut i32, cap: i32) -> i32;
        #[cfg(test)]
        pub fn mk_step_limit(model: *mut Raw, count: i32, pos: i32) -> i64;
        pub fn mk_accepts(model: *mut Raw, grammar: *const c_char, text: *const c_char) -> i32;
        #[allow(clippy::too_many_arguments)]
        pub fn mk_generate(
            model: *mut Raw,
            prefix: *const c_char,
            request: *const c_char,
            suffix: *const c_char,
            grammar: *const c_char,
            drafts: *const c_char,
            state_path: *const c_char,
            max_tokens: i32,
            settles: i32,
            out: *mut c_char,
            out_cap: usize,
            timing: *mut Timing,
            err: *mut c_char,
            err_cap: usize,
        ) -> i32;
        #[cfg(kernels)]
        pub fn mk_kernel() -> *const c_char;
        #[cfg(kernels)]
        pub fn mk_check_kernel() -> bool;
    }
}

#[cfg(feature = "llama")]
pub struct Model {
    raw: *mut ffi::Raw,
    state: Option<PathBuf>,
    style: crate::prompt::Style,
    /// The reply form and the prompt this model was trained with. Both are
    /// 1 for every model through 0.3.2, whose files do not say.
    wire: u32,
    prompt: u32,
    /// It was trained to pick one of a few titles. No file through 0.7.0 was.
    picks: bool,
    shown: std::cell::RefCell<Option<Shown>>,
    /// The prefix this process has read.
    read: std::cell::RefCell<String>,
}

// SAFETY: a session loads the model on a thread of its own and then takes it
// over. Nothing the shim or llama.cpp keeps behind `raw` belongs to the thread
// that made it. It is not `Sync`, so two threads never use it at once.
#[cfg(feature = "llama")]
unsafe impl Send for Model {}

/// The last lists and the prefix made from them. Leaving names out of a long
/// list takes a dozen passes over it, and in a session it stays the same from
/// one key press to the next. The replies are to these lists, so new lists
/// start with none.
#[cfg(feature = "llama")]
struct Shown {
    lists: Lists,
    prefix: String,
    replies: Replies,
}

#[cfg(feature = "llama")]
impl Model {
    /// Loads the model. With `paths`, the evaluated prefix is kept on disk.
    pub fn open(paths: Option<&Paths>) -> Result<Self, String> {
        // Once, before the first model runs.
        #[cfg(kernels)]
        {
            static CHECKED: std::sync::Once = std::sync::Once::new();
            CHECKED.call_once(|| _ = unsafe { ffi::mk_check_kernel() });
        }
        let path = model_path()?;
        let memory = Memory::from_env();
        let state = paths.filter(|p| state_folder(p)).map(|p| state_path(p, &path, memory));
        let c_path = cstring(&path.to_string_lossy())?;
        let mut err = [0u8; 256];
        let q8 = i32::from(memory == Memory::Q8);
        let raw = unsafe { ffi::mk_load(c_path.as_ptr(), CONTEXT_TOKENS, q8, err.as_mut_ptr().cast(), err.len()) };
        if raw.is_null() {
            return Err(format!("{}: {}", message(&err), path.display()));
        }
        let one = |piece: &str| cstring(piece).is_ok_and(|text| unsafe { ffi::mk_one_token(raw, text.as_ptr()) } == 1);
        let Some(style) = crate::prompt::Style::of(one) else {
            unsafe { ffi::mk_free(raw) };
            return Err(format!("this is not a model Makase can talk to: {}", path.display()));
        };
        let meta = |key: &str, or: i32| cstring(key).map_or(or, |key| unsafe { ffi::mk_meta_u32(raw, key.as_ptr(), or) }) as u32;
        let (wire, prompt) = (meta("makase.wire_version", 1), meta("makase.prompt_version", 1));
        if !crate::wire::VERSIONS.contains(&wire) || !crate::prompt::VERSIONS.contains(&prompt) {
            unsafe { ffi::mk_free(raw) };
            return Err(format!("this model was made for a newer Makase. Update Makase to use it: {}", path.display()));
        }
        let shown = std::cell::RefCell::new(None);
        Ok(Model {
            raw,
            state,
            style,
            wire,
            prompt,
            picks: meta("makase.pick", 0) == 1,
            shown,
            read: Default::default(),
        })
    }

    /// Which of the kernels in `shim/kernels.cpp` has done the work so far, or
    /// `ggml` when llama.cpp did it with its own.
    pub fn kernel(&self) -> &'static str {
        #[cfg(kernels)]
        return unsafe { std::ffi::CStr::from_ptr(ffi::mk_kernel()) }.to_str().unwrap_or_default();
        #[cfg(not(kernels))]
        "ggml"
    }

    /// The reply form this model writes. See `wire::parse_as`.
    pub fn wire_version(&self) -> u32 {
        self.wire
    }

    /// Whether `grammar` lets this model write exactly `text`. Nothing is
    /// run. The text is split into the model's tokens and checked.
    pub fn accepts(&self, grammar: &str, text: &str) -> Result<bool, String> {
        let (grammar, text) = (cstring(grammar)?, cstring(text)?);
        match unsafe { ffi::mk_accepts(self.raw, grammar.as_ptr(), text.as_ptr()) } {
            1 => Ok(true),
            0 => Ok(false),
            _ => Err("the grammar did not parse".into()),
        }
    }

    /// Whether its file says that it knows the form of `choose`.
    pub fn picks(&self) -> bool {
        self.picks
    }

    /// The model's raw reply to one request, and how long it took.
    pub fn reply(&self, lists: &Lists, grammar: &str, request: &str) -> Result<(String, Timing), String> {
        let most = if self.wire == 2 { REPLY_TOKENS_V2 } else { REPLY_TOKENS };
        let drafts = || if self.wire == 2 { crate::draft::likely(request, lists) } else { String::new() };
        self.kept_or_new(lists, grammar, request, &drafts, most, true)
    }

    /// The model's raw reply to a request behind a few titles, see
    /// `prompt::pick`. `drafts` are replies to expect, one a line.
    pub fn choose(&self, lists: &Lists, grammar: &str, text: &str, drafts: &str) -> Result<(String, Timing), String> {
        self.kept_or_new(lists, grammar, text, &|| drafts.to_string(), PICK_TOKENS, false)
    }

    fn kept_or_new(&self, lists: &Lists, grammar: &str, request: &str, drafts: &dyn Fn() -> String, most: i32, settles: bool) -> Result<(String, Timing), String> {
        // `MAKASE_GUESS=off` reads the request whole and writes one token at a
        // time, which `tools/guess-check.py` compares every reply with.
        if std::env::var("MAKASE_GUESS").as_deref() == Ok("off") {
            let _turn = self.turn(lists);
            return self.write(lists, grammar, request, None, most, settles);
        }
        // Other lists make another prompt, and this forgets the replies to the last one.
        self.prefix(lists);
        let kept = self.shown.borrow_mut().as_mut().and_then(|shown| shown.replies.find(request, grammar));
        if let Some(kept) = kept {
            // The words can be out of date here, as they can after the model ran.
            return if self.is_stale() { Err(STOPPED.into()) } else { Ok(kept) };
        }
        let _turn = self.turn(lists);
        let (reply, timing) = self.write(lists, grammar, request, Some(&drafts()), most, settles)?;
        if let Some(shown) = self.shown.borrow_mut().as_mut() {
            shown.replies.keep(request, grammar, &reply, &timing);
        }
        Ok((reply, timing))
    }

    fn is_stale(&self) -> bool {
        unsafe { ffi::mk_is_stale(self.raw) == 1 }
    }

    /// Does `work`, in which every reply ends with `STOPPED` once `newer` says
    /// yes. The fixed part of the prompt is read to its end for a request, and
    /// not when it is all there is to read.
    pub fn unless<T>(&self, mut newer: &mut dyn FnMut() -> bool, work: impl FnOnce() -> T) -> T {
        extern "C" fn ask(newer: *mut std::ffi::c_void) -> bool {
            // SAFETY: the shim has this pointer only while `work` runs, and
            // asks from the thread that does it.
            unsafe { (*newer.cast::<&mut dyn FnMut() -> bool>())() }
        }
        unsafe { ffi::mk_stop_when(self.raw, Some(ask), (&raw mut newer).cast()) };
        let done = work();
        unsafe { ffi::mk_stop_when(self.raw, None, std::ptr::null_mut()) };
        done
    }

    /// Reads the fixed part of the prompt and saves its state, so the first
    /// real request does not pay for it. Running the model once also pulls
    /// the whole model file into memory.
    pub fn prime(&self, lists: &Lists) -> Result<Timing, String> {
        let _turn = self.turn(lists);
        self.generate(lists, "", "", None, 0).map(|(_, timing)| timing)
    }

    /// The same for the background service. It leaves the work to whoever is at
    /// it, and to a request that comes in before it is done. Returns `false`
    /// once that one is through or gone, and it may have left some of the work.
    pub fn read_ahead(paths: &Paths, lists: &Lists) -> Result<bool, String> {
        let turn = match Turn::ahead(&paths.state_dir) {
            Found::Free(Some(turn)) => turn,
            Found::Free(None) => return Model::open(Some(paths))?.generate(lists, "", "", None, 0).map(|_| true),
            Found::Waited => return Ok(false),
        };
        let model = Model::open(Some(paths))?;
        let read = model.unless(&mut || turn.is_wanted(), || model.generate(lists, "", "", None, 0));
        // Its threads have to be gone before the request looks at how much is
        // running, or it would take fewer for the whole of what is left.
        drop(model);
        match read {
            Err(message) if message == STOPPED => turn.give_way().map(|()| false).map_err(|e| e.to_string()),
            read => read.map(|_| true),
        }
    }

    /// Waits until no other process reads the names, unless they are read
    /// already. What that process saved is then there for this one.
    fn turn(&self, lists: &Lists) -> Option<Turn> {
        let state = self.state.as_deref()?;
        let prefix = self.prefix(lists);
        if *self.read.borrow() == prefix {
            return None;
        }
        let (text, path) = (cstring(&prefix).ok()?, cstring(&state.to_string_lossy()).ok()?);
        self.read.replace(prefix);
        if unsafe { ffi::mk_is_saved(self.raw, text.as_ptr(), path.as_ptr()) } == 1 {
            return None;
        }
        Turn::wait(state.parent()?)
    }

    /// The fixed part of the prompt, with no more names than there is room for.
    fn prefix(&self, lists: &Lists) -> String {
        let mut shown = self.shown.borrow_mut();
        if let Some(shown) = shown.as_ref().filter(|shown| shown.lists == *lists) {
            return shown.prefix.clone();
        }
        let fits = |prefix: &str| cstring(prefix).is_ok_and(|text| unsafe { ffi::mk_fits(self.raw, text.as_ptr()) } == 1);
        let prefix = crate::prompt::prefix_that_fits(self.prompt, lists, fits);
        *shown = Some(Shown {
            lists: lists.clone(),
            prefix: prefix.clone(),
            replies: Replies::default(),
        });
        prefix
    }

    fn generate(&self, lists: &Lists, grammar: &str, request: &str, drafts: Option<&str>, reply_tokens: i32) -> Result<(String, Timing), String> {
        self.write(lists, grammar, request, drafts, reply_tokens, true)
    }

    /// The same. `settles` is false for a reply that is not written a second time
    /// when two choices were as good as each other. Which one it has may then
    /// depend on what was guessed, so it is for a reply that is only a guess.
    fn write(&self, lists: &Lists, grammar: &str, request: &str, drafts: Option<&str>, reply_tokens: i32, settles: bool) -> Result<(String, Timing), String> {
        let prefix = cstring(&self.prefix(lists))?;
        let request = cstring(request)?;
        let suffix = cstring(self.style.suffix())?;
        let grammar = cstring(grammar)?;
        let drafts = drafts.map(cstring).transpose()?;
        let state = cstring(&self.state.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())?;
        let mut out = vec![0u8; 4096];
        let mut err = [0u8; 256];
        let mut timing = Timing::default();
        // Looked at for each request. A session outlasts a compile.
        let (threads, may_drop) = crate::threads::now();
        unsafe { ffi::mk_set_threads(self.raw, threads, i32::from(may_drop)) };
        let n = unsafe {
            ffi::mk_generate(
                self.raw,
                prefix.as_ptr(),
                request.as_ptr(),
                suffix.as_ptr(),
                grammar.as_ptr(),
                drafts.as_ref().map_or(std::ptr::null(), |text| text.as_ptr()),
                state.as_ptr(),
                reply_tokens,
                i32::from(settles),
                out.as_mut_ptr().cast(),
                out.len(),
                &mut timing,
                err.as_mut_ptr().cast(),
                err.len(),
            )
        };
        // A whole reply is of no use either once there is a newer request. What
        // comes next would make a plan of it, and that can start a program.
        if n == -2 || self.is_stale() {
            return Err(STOPPED.into());
        }
        if n < 0 {
            return Err(message(&err));
        }
        out.truncate(n as usize);
        Ok((String::from_utf8_lossy(&out).into_owned(), timing))
    }
}

#[cfg(feature = "llama")]
impl Drop for Model {
    fn drop(&mut self) {
        unsafe { ffi::mk_free(self.raw) }
    }
}

#[cfg(feature = "llama")]
fn cstring(text: &str) -> Result<std::ffi::CString, String> {
    std::ffi::CString::new(text).map_err(|_| "text contains a zero byte".to_string())
}

#[cfg(feature = "llama")]
fn message(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

#[cfg(not(feature = "llama"))]
pub struct Model;

#[cfg(not(feature = "llama"))]
impl Model {
    pub fn open(_paths: Option<&Paths>) -> Result<Self, String> {
        Err("this build of makase has no model in it. Rebuild with --features llama".into())
    }

    pub fn reply(&self, _lists: &Lists, _grammar: &str, _request: &str) -> Result<(String, Timing), String> {
        Err("this build of makase has no model in it".into())
    }

    pub fn picks(&self) -> bool {
        false
    }

    pub fn choose(&self, _lists: &Lists, _grammar: &str, _text: &str, _drafts: &str) -> Result<(String, Timing), String> {
        Err("this build of makase has no model in it".into())
    }

    pub fn unless<T>(&self, _newer: &mut dyn FnMut() -> bool, work: impl FnOnce() -> T) -> T {
        work()
    }

    pub fn prime(&self, _lists: &Lists) -> Result<Timing, String> {
        Err("this build of makase has no model in it".into())
    }

    pub fn kernel(&self) -> &'static str {
        "ggml"
    }

    pub fn read_ahead(_paths: &Paths, _lists: &Lists) -> Result<bool, String> {
        Ok(true)
    }

    pub fn wire_version(&self) -> u32 {
        1
    }

    pub fn accepts(&self, _grammar: &str, _text: &str) -> Result<bool, String> {
        Err("this build of makase has no model in it".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::temp_paths;

    #[test]
    fn a_model_can_be_loaded_on_another_thread() {
        fn can_be_sent<T: Send>() {}
        can_be_sent::<Model>();
    }

    #[test]
    fn an_empty_model_variable_counts_as_not_set() {
        std::env::set_var("MAKASE_MODEL", "");
        if let Err(why) = model_path() {
            assert!(!why.contains("MAKASE_MODEL"), "{why}");
        }
    }

    #[test]
    fn the_replies_used_last_are_kept() {
        let read = Timing {
            prompt_tokens: 200,
            prompt_ms: 40.0,
            steps: 3,
            sureness: 0.7,
            first: 0.8,
            ..Timing::default()
        };
        let mut replies = Replies::default();
        assert!(replies.find("gaps 0", "").is_none());
        for n in 0..KEPT_REPLIES {
            replies.keep(&format!("gaps {n}"), "", &format!("S general.gaps_in {n}"), &read);
        }
        let (reply, timing) = replies.find("gaps 0", "").unwrap();
        assert_eq!(reply, "S general.gaps_in 0");
        // As unsure as it was, and nothing was read for it.
        assert_eq!((timing.steps, timing.sureness, timing.first), (3, 0.7, 0.8));
        assert_eq!((timing.prompt_tokens, timing.prompt_ms), (0, 0.0));
        replies.keep("border 3", "", "S general.border_size 3", &read);
        assert!(replies.find("gaps 0", "").is_some() && replies.find("border 3", "").is_some());
        assert!(replies.find("gaps 1", "").is_none() && replies.find("border 3", "another grammar").is_none());
    }

    #[test]
    fn a_new_model_file_gets_a_new_state_file() {
        let paths = temp_paths();
        std::fs::create_dir_all(&paths.state_dir).unwrap();
        let model = paths.state_dir.join("m.gguf");
        std::fs::write(&model, b"one").unwrap();
        let first = state_path(&paths, &model, Memory::Q8);
        std::fs::write(&first, b"state").unwrap();
        assert_eq!(state_path(&paths, &model, Memory::Q8), first);
        assert!(first.exists());

        std::fs::write(&model, b"a longer file").unwrap();
        let second = state_path(&paths, &model, Memory::Q8);
        assert_ne!(first, second);
        assert!(!first.exists(), "the stale state should be gone");
    }

    #[test]
    fn the_state_file_is_named_for_the_small_context() {
        let paths = temp_paths();
        std::fs::create_dir_all(&paths.state_dir).unwrap();
        let model = paths.state_dir.join("m.gguf");
        std::fs::write(&model, b"one").unwrap();
        // What 0.3.2 and earlier left behind, and a write still under way.
        let old = paths.state_dir.join("prefix-0123456789abcdef.state");
        let writing = paths.state_dir.join("prefix2-0123456789abcdef.state.77.tmp");
        let other = paths.state_dir.join("lists.json");
        for file in [&old, &writing, &other] {
            std::fs::write(file, b"x").unwrap();
        }
        let state = state_path(&paths, &model, Memory::Q8);
        let name = state.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("prefix2-") && name.ends_with(".state"), "{name}");
        assert!(!old.exists(), "a state for the 4,096-token context must not be loaded");
        assert!(writing.exists() && other.exists());

        // Whoever wrote it was killed.
        let long_ago = std::time::SystemTime::now() - 2 * LEFT_OVER;
        for file in [&writing, &other] {
            std::fs::File::options().write(true).open(file).unwrap().set_modified(long_ago).unwrap();
        }
        assert_eq!(state_path(&paths, &model, Memory::Q8), state);
        assert!(!writing.exists() && other.exists());
    }

    #[test]
    fn each_kind_of_memory_has_its_own_state_file() {
        let paths = temp_paths();
        std::fs::create_dir_all(&paths.state_dir).unwrap();
        let model = paths.state_dir.join("m.gguf");
        std::fs::write(&model, b"one").unwrap();
        assert_ne!(state_path(&paths, &model, Memory::Q8), state_path(&paths, &model, Memory::F16));
    }

    /// `MAKASE_MODEL=<file> cargo test --release --features llama -- --ignored stopped`
    #[cfg(feature = "llama")]
    #[test]
    #[ignore = "needs the model"]
    fn a_stopped_run_leaves_what_a_finished_one_leaves() {
        let paths = temp_paths();
        let lists = Lists {
            themes: vec!["Nord".into(), "Tokyo Night".into()],
            fonts: vec!["Hack Nerd Font".into()],
        };
        let (stopped, finished) = (Model::open(Some(&paths)).unwrap(), Model::open(None).unwrap());
        let grammar = crate::grammar::StaticGrammar::of(stopped.wire_version(), &lists);
        let ask = |model: &Model, text: &str| {
            // A kept reply would run nothing.
            model.shown.borrow_mut().take();
            model.reply(&lists, &grammar.for_request(&crate::hints::Hints::from_request(text)), text)
        };

        // The fixed part is read and saved, whatever waits.
        assert_eq!(stopped.unless(&mut || true, || ask(&stopped, "bar")).unwrap_err(), STOPPED);
        let state = std::fs::read(stopped.state.as_ref().unwrap()).unwrap();
        let mut cut = 0;
        for text in ["gaps 12 and move the bar to the bottom", "super shift y opens youtube", "remind me in 10 min to call mom"] {
            for end in 3..=text.len() {
                for most in [0, 1, 3, 6, 12] {
                    let mut looks = 0;
                    let mut newer = || {
                        looks += 1;
                        looks > most
                    };
                    cut += i32::from(stopped.unless(&mut newer, || ask(&stopped, &text[..end])).is_err());
                }
                let (reply, timing) = ask(&stopped, &text[..end]).unwrap();
                let (wanted, other) = ask(&finished, &text[..end]).unwrap();
                assert_eq!((reply, timing.ended), (wanted, other.ended), "{}", &text[..end]);
                assert!((timing.sureness - other.sureness).abs() < 0.05, "{}", &text[..end]);
                assert!(timing.cached_tokens > 0, "the fixed part was read again");
            }
        }
        assert!(cut > 100, "{cut}");
        assert!(state == std::fs::read(stopped.state.as_ref().unwrap()).unwrap());
    }

    #[test]
    fn a_saved_state_is_only_kept_where_nobody_else_can_write() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let paths = temp_paths();
        assert!(state_folder(&paths));
        let state = paths.state_dir.join("prefix2-0123456789abcdef.state");
        let lists = paths.state_dir.join("lists.json");
        let write = || [&state, &lists].map(|file| std::fs::write(file, b"x").unwrap());
        write();
        assert!(state_folder(&paths) && state.exists());
        // Others could have put this one there.
        std::fs::set_permissions(&paths.state_dir, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(state_folder(&paths) && !state.exists() && lists.exists());
        // A link in the place of a state is taken away, never read through.
        let model = paths.state_dir.join("m.gguf");
        std::fs::write(&model, b"one").unwrap();
        let place = state_path(&paths, &model, Memory::F16);
        symlink(&lists, &place).unwrap();
        assert_eq!(state_path(&paths, &model, Memory::F16), place);
        assert!(std::fs::symlink_metadata(&place).is_err() && lists.exists());
        // No state is kept behind a link.
        let elsewhere = paths.home.join("elsewhere");
        std::fs::rename(&paths.state_dir, &elsewhere).unwrap();
        symlink(&elsewhere, &paths.state_dir).unwrap();
        assert!(!state_folder(&paths));
    }

    /// Runs the real model:
    /// `MAKASE_MODEL=... MAKASE_THREADS=1 cargo test --features llama -- --ignored model::`.
    #[cfg(feature = "llama")]
    mod with_the_model {
        use super::*;
        use std::time::Duration;

        fn fonts(count: usize) -> Lists {
            Lists {
                themes: vec!["Nord".into(), "Tokyo Night".into()],
                fonts: (0..count).map(|i| format!("Family {i:04} Nerd Font Mono")).collect(),
            }
        }

        /// The tokens kept and the tokens in all, and the state file after.
        /// Each run is a process of its own as far as the model can tell.
        fn read(paths: &Paths, lists: &Lists) -> (i32, i32, Vec<u8>) {
            let model = Model::open(Some(paths)).unwrap();
            let timing = model.prime(lists).unwrap();
            (timing.cached_tokens, timing.prompt_tokens, std::fs::read(model.state.as_ref().unwrap()).unwrap())
        }

        /// The states are large, so none is left behind.
        fn read_whole(lists: &Lists) -> (i32, i32, Vec<u8>) {
            let paths = temp_paths();
            let all = read(&paths, lists);
            std::fs::remove_dir_all(&paths.state_dir).unwrap();
            all
        }

        /// Any model file Makase has had will do, as they share their tokens.
        #[test]
        #[ignore = "needs the model"]
        fn a_pick_is_asked_for_in_the_tokens_of_the_training() {
            #[derive(serde::Deserialize)]
            struct Row {
                themes: Vec<String>,
                fonts: Vec<String>,
                request: String,
                titles: Vec<String>,
                grammar: String,
                reply: String,
                prompt_ids: Vec<i32>,
            }
            let model = Model::open(None).unwrap();
            let rows: Vec<Row> = serde_json::from_str(include_str!("../tests/fixtures/pick.json")).unwrap();
            for row in rows {
                let lists = Lists {
                    themes: row.themes,
                    fonts: row.fonts,
                };
                let titles: Vec<&str> = row.titles.iter().map(String::as_str).collect();
                let text = crate::prompt::pick(&row.request, &titles);
                let prefix = cstring(&model.prefix(&lists)).unwrap();
                let (request, suffix) = (cstring(&text).unwrap(), cstring(model.style.suffix()).unwrap());
                let mut ids = vec![0; 512];
                let count = unsafe { ffi::mk_prompt(model.raw, prefix.as_ptr(), request.as_ptr(), suffix.as_ptr(), ids.as_mut_ptr(), 512) };
                ids.truncate(count as usize);
                assert_eq!(ids, row.prompt_ids, "{}", row.request);

                assert!(model.accepts(&row.grammar, &row.reply).unwrap(), "{}", row.reply);
                for no in ["6", "0", "nothing", "1 and 2", ""] {
                    assert!(!model.accepts(&row.grammar, no).unwrap() || (no == "1 and 2" && titles[0].contains('{')), "{no}");
                }
                // What was guessed changes the time and nothing else, unless the
                // model is not sure. Then there is no pick.
                let ask = |drafts: &str| {
                    model.shown.borrow_mut().take();
                    model.choose(&lists, &row.grammar, &text, drafts).unwrap()
                };
                let ((plain, slow), (drafted, fast)) = (ask(""), ask("1\n2\n3\n"));
                assert!(plain == drafted || slow.first < 0.5 && fast.first < 0.5, "{plain} {drafted}");
                for timing in [slow, fast] {
                    assert!(
                        timing.ended == 1 && timing.first > 0.0 && timing.first <= 1.0 && timing.sureness <= timing.first,
                        "{timing:?}"
                    );
                }
            }
        }

        fn file(paths: &Paths) -> PathBuf {
            state_path(paths, &model_path().unwrap(), Memory::from_env())
        }

        #[test]
        #[ignore = "needs the model"]
        fn a_new_font_costs_only_what_comes_after_it() {
            let paths = temp_paths();
            let before = fonts(60);
            let (cached, tokens, saved) = read(&paths, &before);
            assert_eq!(cached, 0);
            assert!(tokens > 3 * 256, "{tokens}");

            // Nothing is kept of a file that is cut short, is no state at all,
            // or changed within the first batch.
            let changed = |at: usize| {
                let mut lists = before.clone();
                lists.fonts.insert(at, "Another Mono".into());
                lists
            };
            let whole = read_whole(&changed(55));
            // The last one says that it holds four billion tokens.
            let boast = [&saved[..8], &[0xff; 4], &saved[12..]].concat();
            for bad in [&saved[..saved.len() / 2], &saved[..100], b"not a state", b"", &boast] {
                std::fs::write(file(&paths), bad).unwrap();
                assert_eq!(read(&paths, &changed(55)), whole);
            }
            std::fs::write(file(&paths), &saved).unwrap();
            assert_eq!(read(&paths, &changed(0)), read_whole(&changed(0)));

            // The state comes out as a full read writes it, to the last byte.
            // The last two lists are far shorter, and the old state is larger
            // than the context they need.
            let mut gone = before.clone();
            gone.fonts.remove(40);
            let mut other_theme = before.clone();
            other_theme.themes.push("White".into());
            for (lists, kept) in [
                (changed(55), 768),
                (changed(30), 256),
                (gone, 512),
                (other_theme, 0),
                (fonts(90), 768),
                (fonts(40), 512),
                (fonts(22), 256),
            ] {
                std::fs::write(file(&paths), &saved).unwrap();
                let (cached, tokens, state) = read(&paths, &lists);
                let (_, full, fresh) = read_whole(&lists);
                assert_eq!((cached, tokens), (kept, full));
                assert!(state == fresh, "the state differs with {kept} tokens kept");
                assert_eq!(read(&paths, &lists).0, full, "and the next request finds all of it");
            }
            std::fs::remove_dir_all(&paths.state_dir).unwrap();
        }

        #[test]
        #[ignore = "needs the model"]
        fn a_reply_is_kept_for_the_same_request_under_the_same_lists() {
            let model = Model::open(None).unwrap();
            let ask = |text: &str, lists: &Lists| {
                let grammar = crate::grammar::StaticGrammar::of(model.wire_version(), lists);
                model.reply(lists, &grammar.for_request(&crate::hints::Hints::from_request(text)), text)
            };
            let (reply, first) = ask("mute", &fonts(1)).unwrap();
            let (again, second) = ask("mute", &fonts(1)).unwrap();
            assert_eq!((&again, second.sureness, second.steps), (&reply, first.sureness, first.steps));
            assert!(first.output_tokens > 0 && second.output_tokens == 0);
            // Words that are out of date get no reply, kept or not.
            assert_eq!(model.unless(&mut || true, || ask("mute", &fonts(1))).unwrap_err(), STOPPED);
            // Other lists are another prompt.
            assert!(ask("mute", &fonts(2)).unwrap().1.output_tokens > 0);
            assert!(ask("mute", &fonts(1)).unwrap().1.output_tokens > 0);
            for n in 0..2 * KEPT_REPLIES {
                ask(&format!("gaps {n}"), &fonts(1)).unwrap();
            }
            assert_eq!(model.shown.borrow().as_ref().unwrap().replies.0.len(), KEPT_REPLIES);
        }

        #[test]
        #[ignore = "needs the model"]
        fn a_long_read_that_is_stopped_goes_on_where_it_was() {
            let paths = temp_paths();
            let lists = fonts(200);
            let state = {
                std::fs::create_dir_all(&paths.state_dir).unwrap();
                file(&paths)
            };
            // What is there when the process is killed after its first save.
            let part = std::thread::scope(|scope| {
                let reader = scope.spawn(|| read(&paths, &lists));
                let part = loop {
                    match std::fs::read(&state) {
                        Ok(part) => {
                            assert!(!primed_lately(&paths, Duration::from_secs(3600)), "the service still has to read the rest");
                            break part;
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(1)),
                    }
                };
                reader.join().unwrap();
                part
            });
            assert!(primed_lately(&paths, Duration::from_secs(3600)));
            let whole = std::fs::read(&state).unwrap();
            assert!(part.len() < whole.len());
            std::fs::write(&state, &part).unwrap();
            let (cached, tokens, after) = read(&paths, &lists);
            assert_eq!(cached, 1024);
            assert!(tokens > 2048, "{tokens}");
            assert!(after == whole, "the state differs");
            assert_eq!(read(&paths, &lists).0, tokens);
            std::fs::remove_dir_all(&paths.state_dir).unwrap();
        }

        #[test]
        #[ignore = "needs the model"]
        fn a_request_takes_over_from_the_service() {
            let paths = temp_paths();
            let lists = fonts(200);
            let started = std::time::Instant::now();
            let whole = read_whole(&lists);
            let half = started.elapsed() / 2;
            let dir = paths.state_dir.clone();
            std::fs::create_dir_all(&dir).unwrap();
            let (kept, tokens, after) = std::thread::scope(|scope| {
                let service = scope.spawn(|| Model::read_ahead(&paths, &lists).unwrap());
                std::thread::sleep(half);
                let request = read(&paths, &lists);
                assert!(!service.join().unwrap(), "the service was not stopped");
                request
            });
            println!("the service had read {kept} of {tokens} tokens");
            assert!(kept > 0 && kept < tokens && kept % 256 == 0, "{kept} of {tokens}");
            assert!(after == whole.2, "the state differs");
            assert!(matches!(Turn::ahead(&dir), Found::Free(Some(_))), "nobody holds the lock");

            // With nobody waiting the service reads all of it.
            std::fs::remove_file(file(&paths)).unwrap();
            assert!(Model::read_ahead(&paths, &lists).unwrap());
            assert_eq!(read(&paths, &lists), (tokens, tokens, whole.2));
            std::fs::remove_dir_all(&paths.state_dir).unwrap();
        }

        #[test]
        #[ignore = "needs the model"]
        fn the_service_reads_what_a_closed_box_left() {
            let paths = temp_paths();
            let lists = fonts(200);
            let started = std::time::Instant::now();
            let whole = read_whole(&lists);
            let half = started.elapsed() / 2;
            std::fs::create_dir_all(&paths.state_dir).unwrap();
            let turn = Turn::wait(&paths.state_dir).unwrap();
            std::thread::scope(|scope| {
                let service = scope.spawn(|| Model::read_ahead(&paths, &lists).unwrap());
                let request = Model::open(Some(&paths)).unwrap();
                let started = std::time::Instant::now();
                let read = request.unless(&mut || started.elapsed() > half, || request.generate(&lists, "", "", None, 0));
                assert_eq!(read.unwrap_err(), STOPPED);
                assert!(!service.is_finished(), "the service did not wait");
                drop(turn);
                assert!(!service.join().unwrap(), "the service did not say that there may be more");
            });
            assert!(!primed_lately(&paths, Duration::from_secs(3600)), "a part is left to read");
            assert!(Model::read_ahead(&paths, &lists).unwrap());
            assert!(read(&paths, &lists) == (whole.1, whole.1, whole.2), "the state differs");
            std::fs::remove_dir_all(&paths.state_dir).unwrap();
        }

        #[test]
        #[ignore = "needs the model"]
        fn the_service_reads_on_a_disk_without_locks() {
            let paths = temp_paths();
            let lists = fonts(60);
            // Stands in for one. No lock file can be made here.
            std::fs::create_dir_all(paths.state_dir.join("reading.lock")).unwrap();
            assert!(Model::read_ahead(&paths, &lists).unwrap());
            assert!(primed_lately(&paths, Duration::from_secs(3600)));
            assert!(read(&paths, &lists).2 == read_whole(&lists).2, "the state differs");
            std::fs::remove_dir_all(&paths.state_dir).unwrap();
        }

        /// The CPU time of this thread. The model runs on it alone when it
        /// has one thread, and a busy machine changes it little.
        fn cpu_time() -> Duration {
            #[repr(C)]
            struct Time {
                seconds: std::os::raw::c_long,
                nanos: std::os::raw::c_long,
            }
            extern "C" {
                fn clock_gettime(clock: i32, time: *mut Time) -> i32;
            }
            // CLOCK_THREAD_CPUTIME_ID.
            let clock = if cfg!(target_os = "macos") { 16 } else { 3 };
            let mut time = Time { seconds: 0, nanos: 0 };
            // SAFETY: it writes one timespec, which is two longs on 64 bits.
            assert_eq!(unsafe { clock_gettime(clock, &mut time) }, 0);
            Duration::new(time.seconds as u64, time.nanos as u32)
        }

        /// Two threads take half of what one does at best. A machine half as
        /// fast as this one must still be inside the limit.
        #[test]
        #[ignore = "needs the model"]
        fn a_step_after_a_long_list_is_given_the_time_it_takes() {
            assert_eq!(crate::threads::now(), (1, false), "this one needs MAKASE_THREADS=1");
            let model = Model::open(None).unwrap();
            for lists in [fonts(2), fonts(120), fonts(400)] {
                let place = model.prime(&lists).unwrap().prompt_tokens;
                for words in [1, 5] {
                    let text = "move the bar down ".repeat(words);
                    let mut took = [Duration::MAX; 3];
                    let mut count = 0;
                    for took in &mut took {
                        // Read whole, with no guess and no reply.
                        let before = cpu_time();
                        let (_, timing) = model.generate(&lists, "", &text, None, 0).unwrap();
                        *took = cpu_time() - before;
                        count = timing.prompt_tokens - place;
                    }
                    let took = took.into_iter().min().unwrap();
                    let limit = Duration::from_micros(unsafe { ffi::mk_step_limit(model.raw, count, place) } as u64);
                    println!("{count} tokens at {place}: {took:?} on one thread, limit {limit:?}");
                    assert!(took < limit, "{count} tokens at {place} took {took:?}, and the limit is {limit:?}");
                }
            }
        }

        #[test]
        #[ignore = "needs the model"]
        fn a_list_of_any_length_gets_a_reply() {
            let model = Model::open(None).unwrap();
            // Only a request that is too long by itself is refused for it, and
            // `prompt::request` makes none of those.
            for lists in [fonts(2), fonts(3000)] {
                let why = model.reply(&lists, "", &"x y ".repeat(5000)).unwrap_err();
                assert_eq!(why, "the request is too long");
                // Four bytes a letter, which is the most tokens a letter takes.
                let odd = "\u{1f9ff}\u{10348}".repeat(crate::prompt::MAX_REQUEST / 2);
                assert!(model.reply(&lists, "", &odd).is_ok());
            }
            // One that is shown whole, as it was with a context of 4,096
            // tokens, and two that have to be cut.
            let mut many = fonts(3000);
            for (i, name) in many.fonts.iter_mut().enumerate() {
                name.truncate(name.len() - i % 15);
            }
            for (lists, tokens) in [(fonts(250), 3000..3990), (fonts(500), 4080..4120), (many, 4080..4120)] {
                let (reply, timing) = model.reply(&lists, "", "move the bar to the bottom").unwrap();
                assert_eq!(reply, "C bar position bottom");
                assert!(tokens.contains(&timing.prompt_tokens), "{} fonts: {timing:?}", lists.fonts.len());
            }
        }
    }
}

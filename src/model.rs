//! Where a plain-English request becomes an `Action`.
//!
//! The model runs inside this process through llama.cpp, on the CPU. Nothing
//! stays resident between requests: the model file sits in the page cache and
//! the evaluated system prompt sits in a small state file, so a new request
//! only has to read its own few words. The background service fills both at
//! login, and the text box reads the model back in as it opens.
//!
//! Built without the `llama` feature, `Model::open` returns an error and the
//! rest of the binary works as before.

use crate::grammar::Lists;
use crate::system::Paths;
use std::path::PathBuf;

/// Enough for the longest prefix, a full-length request and a reply.
#[cfg(feature = "llama")]
const CONTEXT_TOKENS: i32 = 4096;
#[cfg(feature = "llama")]
const REPLY_TOKENS: i32 = 160;

#[derive(Debug, Clone, Copy, Default)]
#[repr(C)]
pub struct Timing {
    pub prompt_tokens: i32,
    pub cached_tokens: i32,
    pub output_tokens: i32,
    pub prompt_ms: f64,
    pub decode_ms: f64,
}

/// Where `makase setup` puts the model: the user's data directory.
pub fn user_model_path() -> Option<PathBuf> {
    if let Some(data) = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from) {
        return Some(data.join("makase/makase.gguf"));
    }
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share/makase/makase.gguf"))
}

/// `MAKASE_MODEL`, then the user's data directory, then the system one.
pub fn model_path() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("MAKASE_MODEL").map(PathBuf::from) {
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

/// One state file per model file. A changed model gets a new name, and the
/// old state is removed so it can never be loaded into the wrong weights.
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
fn state_path(paths: &Paths, model: &std::path::Path) -> PathBuf {
    let meta = std::fs::metadata(model).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let modified = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    // FNV-1a over the path, size and mtime.
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in model.to_string_lossy().bytes().chain(size.to_le_bytes()).chain(modified.to_le_bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
    let name = format!("prefix-{hash:016x}.state");
    if let Ok(dir) = std::fs::read_dir(&paths.state_dir) {
        for entry in dir.flatten() {
            let other = entry.file_name().to_string_lossy().into_owned();
            if other.starts_with("prefix-") && other != name {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    paths.state_dir.join(name)
}

/// Reads the model, and the saved prompt state beside it, so both are in
/// memory by the time a request needs them. The text box starts this as it
/// opens. After a long time unused, or right after login, the 153 MB would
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

/// Physical cores, capped. Hyperthreads slow llama.cpp down.
#[cfg_attr(not(feature = "llama"), allow(dead_code))]
fn threads() -> i32 {
    if let Some(n) = std::env::var("MAKASE_THREADS").ok().and_then(|v| v.parse::<i32>().ok()) {
        return n.clamp(1, 64);
    }
    let mut cores = std::collections::BTreeSet::new();
    if let Ok(dir) = std::fs::read_dir("/sys/devices/system/cpu") {
        for entry in dir.flatten() {
            if let Ok(siblings) = std::fs::read_to_string(entry.path().join("topology/thread_siblings_list")) {
                cores.insert(siblings.trim().to_string());
            }
        }
    }
    let n = if cores.is_empty() {
        std::thread::available_parallelism().map(|n| n.get() / 2).unwrap_or(2)
    } else {
        cores.len()
    };
    n.clamp(1, 8) as i32
}

#[cfg(feature = "llama")]
mod ffi {
    use super::Timing;
    use std::os::raw::c_char;

    #[repr(C)]
    pub struct Raw {
        _private: [u8; 0],
    }

    extern "C" {
        pub fn mk_load(path: *const c_char, n_ctx: i32, n_threads: i32, err: *mut c_char, err_cap: usize) -> *mut Raw;
        pub fn mk_free(model: *mut Raw);
        pub fn mk_one_token(model: *mut Raw, text: *const c_char) -> i32;
        #[allow(clippy::too_many_arguments)]
        pub fn mk_generate(
            model: *mut Raw,
            prefix: *const c_char,
            request: *const c_char,
            suffix: *const c_char,
            grammar: *const c_char,
            state_path: *const c_char,
            max_tokens: i32,
            out: *mut c_char,
            out_cap: usize,
            timing: *mut Timing,
            err: *mut c_char,
            err_cap: usize,
        ) -> i32;
    }
}

#[cfg(feature = "llama")]
pub struct Model {
    raw: *mut ffi::Raw,
    state: Option<PathBuf>,
    style: crate::prompt::Style,
}

#[cfg(feature = "llama")]
impl Model {
    /// Loads the model. With `paths`, the evaluated prefix is kept on disk.
    pub fn open(paths: Option<&Paths>) -> Result<Self, String> {
        let path = model_path()?;
        let state = paths.map(|p| {
            let _ = std::fs::create_dir_all(&p.state_dir);
            state_path(p, &path)
        });
        let c_path = cstring(&path.to_string_lossy())?;
        let mut err = [0u8; 256];
        let raw = unsafe { ffi::mk_load(c_path.as_ptr(), CONTEXT_TOKENS, threads(), err.as_mut_ptr().cast(), err.len()) };
        if raw.is_null() {
            return Err(format!("{}: {}", message(&err), path.display()));
        }
        let one = |piece: &str| cstring(piece).is_ok_and(|text| unsafe { ffi::mk_one_token(raw, text.as_ptr()) } == 1);
        let Some(style) = crate::prompt::Style::of(one) else {
            unsafe { ffi::mk_free(raw) };
            return Err(format!("this is not a model Makase can talk to: {}", path.display()));
        };
        Ok(Model { raw, state, style })
    }

    /// The model's raw reply to one request, and how long it took.
    pub fn reply(&self, lists: &Lists, grammar: &str, request: &str) -> Result<(String, Timing), String> {
        self.generate(lists, grammar, request, REPLY_TOKENS)
    }

    /// Reads the fixed part of the prompt and saves its state, so the first
    /// real request does not pay for it. Running the model once also pulls
    /// the whole model file into memory.
    pub fn prime(&self, lists: &Lists) -> Result<(), String> {
        self.generate(lists, "", "hello", 0).map(|_| ())
    }

    fn generate(&self, lists: &Lists, grammar: &str, request: &str, reply_tokens: i32) -> Result<(String, Timing), String> {
        let prefix = cstring(&crate::prompt::prefix(lists, self.style))?;
        let request = cstring(request)?;
        let suffix = cstring(self.style.suffix())?;
        let grammar = cstring(grammar)?;
        let state = cstring(&self.state.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())?;
        let mut out = vec![0u8; 4096];
        let mut err = [0u8; 256];
        let mut timing = Timing::default();
        let n = unsafe {
            ffi::mk_generate(
                self.raw,
                prefix.as_ptr(),
                request.as_ptr(),
                suffix.as_ptr(),
                grammar.as_ptr(),
                state.as_ptr(),
                reply_tokens,
                out.as_mut_ptr().cast(),
                out.len(),
                &mut timing,
                err.as_mut_ptr().cast(),
                err.len(),
            )
        };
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

    pub fn prime(&self, _lists: &Lists) -> Result<(), String> {
        Err("this build of makase has no model in it".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::temp_paths;

    #[test]
    fn a_new_model_file_gets_a_new_state_file() {
        let paths = temp_paths();
        std::fs::create_dir_all(&paths.state_dir).unwrap();
        let model = paths.state_dir.join("m.gguf");
        std::fs::write(&model, b"one").unwrap();
        let first = state_path(&paths, &model);
        std::fs::write(&first, b"state").unwrap();
        assert_eq!(state_path(&paths, &model), first);
        assert!(first.exists());

        std::fs::write(&model, b"a longer file").unwrap();
        let second = state_path(&paths, &model);
        assert_ne!(first, second);
        assert!(!first.exists(), "the stale state should be gone");
    }

    #[test]
    fn thread_count_is_sane() {
        assert!((1..=64).contains(&threads()));
    }
}

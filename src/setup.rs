//! First-run setup: the model download and the key that opens the text box.
//!
//! The binary has no HTTP client and no hash code of its own. It runs `curl`
//! and `sha256sum`, which every Omarchy desktop has, and watches the file grow
//! to report progress.

use crate::action::BindTarget;
use crate::bind::{Place, SELF_PANEL};
use crate::cache::Mark;
use crate::journal::Undo;
use crate::settings::LineEdit;
use crate::system::{private_dir, Paths, System};
use crate::{apply, bind, cache, journal, lua, model, plan, system};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::{IsTerminal, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The model this build was tested with. The address names one revision of
/// the Hugging Face repository, so the file behind it can never change.
///
/// The models through 0.3.2 are in `thecsguy/makase-GGUF`. This one writes
/// the compact reply form, which no binary before 0.4 reads, so it has a
/// repository of its own.
pub const MODEL_URL: &str = "https://huggingface.co/thecsguy/makase-v2-GGUF/resolve/09ee17e06693714a14b009e720c9e36e29cd42aa/makase-135M-v2-Q4_0.gguf";
pub const MODEL_SHA256: &str = "8a016e38e3e92106d9108edef2bfac79cc452ea06e95d5b72276d360b71cd58e";
pub const MODEL_BYTES: u64 = 63_827_648;
pub const DEFAULT_KEY: &str = "SUPER + CTRL + M";
/// How long one run of the download may take. A slower one is stopped and
/// continues from where it was on the next run.
const DOWNLOAD_DEADLINE: Duration = Duration::from_secs(60 * 60);
/// A connection that brought something and then nothing for this long is given
/// up for a new one.
const SILENCE: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 15 });
/// The limit before the first byte, as a slow name server alone can take longer
/// than the one above. After one silent connection it is the limit for all, as
/// the server may be one that pauses.
const LONG_SILENCE: Duration = Duration::from_secs(if cfg!(test) { 6 } else { 60 });
/// The download stops after this many tries in a row that brought less than
/// `PROGRESS` together. A silent one counts as two, as it took much longer.
const TRIES: u32 = 4;
const PROGRESS: u64 = if cfg!(test) { 10_000 } else { 1_000_000 };
/// A line that did bring something gets this long to come back, however many
/// tries that takes. Wi-Fi can be away for half a minute.
const COMES_BACK: Duration = Duration::from_millis(if cfg!(test) { 4000 } else { 60_000 });
/// The wait before the next try. It doubles with each that brought nothing, up
/// to eight times this. That comes to 7 seconds in all where nothing ever came.
const PAUSE: Duration = Duration::from_millis(if cfg!(test) { 10 } else { 1000 });
/// How curl ends when another try would end the same way: the disk is full,
/// there is no such file, the certificate is not trusted, or the file is
/// larger than the model.
const HOPELESS: &[i32] = &[23, 37, 60, 63];
/// What a user types to get a newer Makase.
pub const UPDATE_COMMAND: &str = "omarchy plugin update io.github.itsthecsguy.makase";
/// A look for a newer release happens this often at most, and a failed one
/// is tried again after the shorter wait.
const CHECK_EVERY: u64 = 24 * 60 * 60;
const RETRY_AFTER: u64 = 60 * 60;

/// The launcher entry and icon, embedded so setup does not depend on files
/// beside the binary.
const APP_ENTRY: &str = include_str!("../plugin/makase.desktop");
const APP_ICON: &str = include_str!("../plugin/makase.svg");
/// What makes the launcher entry and icon ours to change or remove.
const ENTRY_MARKER: &str = "X-Makase-Managed=true";
const ICON_MARKER: &str = "<desc>Makase application icon, managed by makase setup</desc>";

/// Models that earlier releases downloaded. After an update, one of these
/// answers requests until the model this build expects has arrived, so the
/// box never waits on a download it does not strictly need. A release that
/// changes the model above moves the old hash and size down here.
const EARLIER_MODELS: &[(&str, u64)] = &[
    // 0.1 and 0.2: Qwen3.5-0.8B with its vocabulary cut to 32,000.
    ("969c7a77507c0c079a395dcaa907acb5779f1a0824eb48bc2e142d280584ec34", 343_133_696),
    // 0.3.0: LFM2.5-230M-Base.
    ("ba81007a3fe8826b6f18bfae7106d910184f781561f8557f6c34909d437ba470", 153_405_632),
    // 0.3.1 and 0.3.2: SmolLM2-135M with all 49,152 tokens, writing JSON.
    ("45c8c21463e70137ce0cf79ad31585a68d5dea2c51dd0e4066b8795076492e85", 105_453_568),
];

/// What the user's data directory holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelState {
    /// The model this build expects, or one the user chose with `MAKASE_MODEL`
    /// or installed system-wide. Those two are left alone.
    Current,
    /// A model an earlier release shipped. It works, and a newer one is due.
    Earlier,
    /// No model, or a file that is none of the models Makase has shipped.
    Missing,
}

pub fn model_state() -> ModelState {
    if system::env("MAKASE_MODEL").is_some() {
        return ModelState::Current;
    }
    let Some(own) = model::user_model_path() else {
        return ModelState::Current;
    };
    if own.is_file() {
        state_of(&own, (MODEL_SHA256, MODEL_BYTES), EARLIER_MODELS)
    } else if model::model_path().is_ok() {
        ModelState::Current
    } else {
        ModelState::Missing
    }
}

fn state_of(model: &Path, current: (&str, u64), earlier: &[(&str, u64)]) -> ModelState {
    if is_model(model, current.0, current.1, true) {
        ModelState::Current
    } else if earlier.iter().any(|(sha, bytes)| is_model(model, sha, *bytes, true)) {
        ModelState::Earlier
    } else {
        ModelState::Missing
    }
}

/// The note beside a model that says which one it is: its SHA-256, and what
/// the file looked like when that was worked out.
fn stamp_path(model: &Path) -> PathBuf {
    PathBuf::from(format!("{}.sha256", model.display()))
}

/// Where a download of the model with this hash is kept until it is whole.
/// The hash is in the name so a cut-off download of one model is never
/// continued with the bytes of another.
fn part_path(target: &Path, sha: &str) -> PathBuf {
    PathBuf::from(format!("{}.{}.part", target.display(), &sha[..sha.len().min(12)]))
}

fn write_stamp(model: &Path, sha: &str, mark: &Mark) {
    let _ = cache::write(&stamp_path(model), &format!("{sha} {mark}\n"));
}

/// The hash the stamp records, if it is one Makase wrote where nobody else
/// could, and the file still looks the way it did then.
fn stamped(model: &Path, mark: &Mark) -> Option<String> {
    let (mut file, only_ours) = cache::open(&stamp_path(model)).ok()?;
    let mut text = String::new();
    file.read_to_string(&mut text).ok()?;
    let (sha, noted) = text.trim_end().split_once(' ')?;
    (only_ours && Mark::read(noted).as_ref() == Some(mark)).then(|| sha.to_string())
}

/// True when the file at `model` is the model with this size and hash. No
/// file is loaded as a model before it passes this. A file that is a link or
/// belongs to someone else never does, and neither does one in a folder that
/// is or does.
///
/// Two models of the same design are the same size to the byte, so the size
/// alone cannot tell an update from the model before it. Hashing the file on
/// every request would be too slow, so the hash is worked out once and kept
/// in a stamp, which stops counting as soon as the file changes in any way.
/// The file is hashed again if other users could write to it, to the stamp
/// or to the folder. With `trust_stamp` off it is hashed whatever the stamp
/// says.
fn is_model(model: &Path, sha: &str, bytes: u64, trust_stamp: bool) -> bool {
    let Some(Ok(closed_dir)) = model.parent().map(cache::check_dir) else { return false };
    let Ok((file, closed_file)) = cache::open(model) else { return false };
    let Ok(mut mark) = Mark::of(&file) else { return false };
    if mark.size != bytes {
        return false;
    }
    if trust_stamp && closed_dir && closed_file {
        if let Some(known) = stamped(model, &mark) {
            return known == sha;
        }
    }
    // Nothing may have been written while the hash was being worked out. A
    // second Makase that starts at the same moment closes the file to others,
    // which looks the same from here, so it is read again and not given up on.
    for _ in 0..HASH_TRIES {
        let Ok(hash) = hash_of(&file) else { return false };
        let Ok(after) = Mark::of(&file) else { return false };
        if after == mark {
            write_stamp(model, &hash, &mark);
            return hash == sha;
        }
        mark = after;
    }
    false
}

/// How often a model that changes while it is read is read again.
const HASH_TRIES: usize = 4;

fn megabytes(bytes: u64) -> u64 {
    bytes / 1_000_000
}

/// The SHA-256 of an open file. The program that works it out gets the open
/// file and no name, so it reads the file that was checked and no other.
fn hash_of(file: &std::fs::File) -> Result<String, String> {
    for (program, args) in [("sha256sum", vec![]), ("shasum", vec!["-a", "256"])] {
        let input = file.try_clone().and_then(|mut input| input.rewind().map(|()| input));
        let input = input.map_err(|e| format!("could not read the model: {e}"))?;
        if let Ok(out) = Command::new(program).args(&args).stdin(input).stderr(Stdio::null()).output() {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(hash) = text.split_whitespace().next().filter(|hash| out.status.success() && hash.len() == 64) {
                return Ok(hash.to_lowercase());
            }
        }
    }
    Err("sha256sum is missing, so the download cannot be checked".into())
}

/// Stops `curl` when this process dies, so closing the text box cannot leave
/// a download running that a second one would then collide with.
#[cfg(target_os = "linux")]
fn die_with_parent(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    extern "C" {
        fn prctl(option: i32, arg2: u64, arg3: u64, arg4: u64, arg5: u64) -> i32;
    }
    const PR_SET_PDEATHSIG: i32 = 1;
    const SIGTERM: u64 = 15;
    // SAFETY: prctl is async-signal-safe and touches nothing but this child.
    unsafe {
        command.pre_exec(|| {
            prctl(PR_SET_PDEATHSIG, SIGTERM, 0, 0, 0);
            Ok(())
        });
    }
}

#[cfg(not(target_os = "linux"))]
fn die_with_parent(_command: &mut Command) {}

/// The file whose lock says that a download is under way. The lock goes away
/// when the file closes, so a crashed download never leaves it held.
fn lock_path(target: &Path) -> PathBuf {
    PathBuf::from(format!("{}.lock", target.display()))
}

/// How one run of `curl` ended.
enum Pulled {
    All,
    /// A new connection may do better, after `wait` at the soonest.
    Cut {
        why: String,
        silent: bool,
        wait: Duration,
    },
    /// The server sends the whole file or nothing, so what is on disk is in
    /// the way.
    NoRest(String),
}

/// One run of `curl` for what is missing of the model. Fails when another
/// one would end the same way.
///
/// `curl` is not told to retry. It would not do so for a line that dropped,
/// and when made to, older ones first cut off what the last try brought.
fn pull(url: &str, part: &Path, bytes: u64, patience: Duration, ends: Instant, progress: &mut dyn FnMut(u64, u64)) -> Result<Pulled, String> {
    let start = cache::size(part);
    let mut command = Command::new("curl");
    // Unbuffered, so the file shows what has come and a cut loses none of it.
    command.args(["--fail", "--silent", "--show-error", "--location", "--no-buffer", "--continue-at", "-"]);
    command.args(["--write-out", "%{http_code} %header{retry-after}"]);
    // The server gets to send what is left of the model and no more, over HTTPS only.
    command.arg("--max-filesize").arg((bytes - start).to_string());
    if url.starts_with("https://") {
        command.args(["--proto", "=https", "--proto-redir", "=https"]);
    }
    command
        .arg("--output")
        .arg(part)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    die_with_parent(&mut command);
    let mut child = command.spawn().map_err(|e| format!("could not start curl: {e}"))?;
    let (mut size, mut grew) = (start, Instant::now());
    let status = loop {
        let now = cache::size(part);
        if now != size {
            (size, grew) = (now, Instant::now());
        }
        progress(size.min(bytes), bytes);
        // Three limits curl cannot be trusted to keep on its own: no more
        // bytes than the model has, no longer than the deadline, and no
        // waiting on a connection that has gone silent.
        let too_big = size > bytes;
        let late = Instant::now() > ends;
        let limit = if size > start { patience } else { LONG_SILENCE };
        if too_big || late || grew.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            if too_big {
                let _ = std::fs::remove_file(part);
                return Err("the download is larger than the model, so it was thrown away".into());
            }
            if late {
                return Err("the model download took too long and was stopped. Run `makase setup` to continue it".into());
            }
            return Ok(Pulled::Cut {
                why: format!("nothing came for {} seconds", limit.as_secs()),
                silent: true,
                wait: Duration::ZERO,
            });
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(Duration::from_millis(250)),
            Err(e) => return Err(format!("lost track of curl: {e}")),
        }
    };
    let (mut said, mut why) = (String::new(), String::new());
    if let (Some(mut stdout), Some(mut stderr)) = (child.stdout.take(), child.stderr.take()) {
        let _ = stdout.read_to_string(&mut said);
        let _ = stderr.read_to_string(&mut why);
    }
    let (http, after) = said.split_once(' ').unwrap_or_default();
    let http: u32 = http.parse().unwrap_or(0);
    let mut why = why.trim().trim_start_matches("curl: ").to_string();
    // The number depends on the version of curl, and an old one calls the 416
    // a success and says nothing.
    if why.is_empty() {
        why = format!("the server answered {http}");
    }
    if start > 0 && (http == 416 || matches!(status.code(), Some(33 | 63))) {
        return Ok(Pulled::NoRest(why));
    }
    if status.success() {
        return Ok(Pulled::All);
    }
    // A server that is busy says so with one of these two. The other codes
    // from 400 to 499 mean the request itself is refused.
    let refused = (400..500).contains(&http) && ![408, 429].contains(&http);
    // Some refuse the rest of a file and would send all of it.
    if start > 0 && http == 403 {
        return Ok(Pulled::NoRest(why));
    }
    if refused || status.code().is_some_and(|code| HOPELESS.contains(&code)) {
        return Err(stopped(&why));
    }
    Ok(Pulled::Cut {
        why,
        silent: false,
        wait: retry_after(after),
    })
}

/// The wait a server asks for in `Retry-After`. That may be a date, which is
/// taken for a minute.
fn retry_after(said: &str) -> Duration {
    let said = said.trim();
    Duration::from_secs(said.parse().unwrap_or(if said.ends_with("GMT") { 60 } else { 0 }))
}

fn stopped(why: &str) -> String {
    format!("the model download stopped: {why}. Run `makase setup` to continue it")
}

/// Downloads `url` to `target` and checks its size and SHA-256. A download
/// that was cut off or goes silent continues from where it stopped, on a new
/// connection. `progress` gets the bytes on disk and the total, a few times a
/// second.
pub fn fetch(url: &str, sha: &str, bytes: u64, target: &Path, progress: &mut dyn FnMut(u64, u64)) -> Result<(), String> {
    let dir = target.parent().ok_or("the model path has no directory")?;
    cache::make_dir(dir).map_err(|e| format!("the model has nowhere to go: {e}"))?;
    let part = part_path(target, sha);
    let on_disk = cache::size;
    // One download at a time. A second `makase setup` reports the first
    // one's progress and returns when it is done.
    let lock_file = cache::open_lock(&lock_path(target)).map_err(|e| format!("could not take the download lock: {e}"))?;
    let mut waited = false;
    while lock_file.try_lock().is_err() {
        waited = true;
        progress(on_disk(&part).min(bytes), bytes);
        std::thread::sleep(Duration::from_millis(250));
    }
    if waited && is_model(target, sha, bytes, true) {
        progress(bytes, bytes);
        return Ok(());
    }
    // What is left of a download of some other model is of no use now.
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let other = entry.file_name().to_string_lossy().into_owned();
        if other.starts_with(&name) && other.ends_with(".part") && entry.path() != part {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    // `curl` writes through a link. Nothing but a file of ours may be there.
    cache::clear_strange(&part);
    if on_disk(&part) > bytes {
        let _ = std::fs::remove_file(&part);
    }
    let ends = Instant::now() + DOWNLOAD_DEADLINE;
    let mut counted = on_disk(&part);
    let (mut empty, mut patience, mut over) = (0u32, SILENCE, false);
    let mut moved: Option<Instant> = None;
    while on_disk(&part) < bytes {
        let (why, silent, wait) = match pull(url, &part, bytes, patience, ends, progress)? {
            Pulled::All => break,
            Pulled::Cut { why, silent, wait } => (why, silent, wait),
            // Once, or a line that keeps dropping would load it for an hour.
            Pulled::NoRest(_) if !over && std::fs::remove_file(&part).is_ok() => {
                (over, counted) = (true, 0);
                continue;
            }
            Pulled::NoRest(why) => return Err(stopped(&why)),
        };
        if silent {
            patience = LONG_SILENCE;
        }
        if on_disk(&part) >= counted + PROGRESS {
            (counted, empty, moved) = (on_disk(&part), 0, Some(Instant::now()));
        } else {
            empty += if silent { 2 } else { 1 };
        }
        let wait = wait.max(PAUSE * 2u32.pow(empty.saturating_sub(1).min(3)));
        let may_come_back = moved.is_some_and(|at| at.elapsed() < COMES_BACK);
        if empty >= TRIES && !may_come_back || wait > ends.saturating_duration_since(Instant::now()) {
            return Err(stopped(&why));
        }
        std::thread::sleep(wait);
    }
    progress(on_disk(&part).min(bytes), bytes);
    // Opening it closes it to other users too.
    let (file, _) = cache::open(&part).map_err(|e| format!("could not read the download: {e}"))?;
    if on_disk(&part) != bytes || hash_of(&file)? != sha {
        let _ = std::fs::remove_file(&part);
        return Err("the downloaded model does not match its checksum. Run `makase setup` again".into());
    }
    std::fs::rename(&part, target).map_err(|e| format!("could not move the model into place: {e}"))?;
    // Being renamed changes how a file looks, so this comes after.
    if let Ok(mark) = Mark::of(&file) {
        write_stamp(target, sha, &mark);
    }
    Ok(())
}

/// Starts the model download in a process of its own, unless one is running.
/// `makase ask` calls this when it answers with an earlier release's model,
/// so the new one arrives even if the background service could not fetch it.
pub fn fetch_in_background() {
    let Some(target) = model::user_model_path() else { return };
    // A held lock means a download is under way.
    match cache::open_lock(&lock_path(&target)) {
        Ok(lock) if lock.try_lock().is_ok() => {}
        _ => return,
    }
    detached(&["setup", "--model-only", "--json"]);
}

/// Runs this binary again with `args`, in a session of its own so it keeps
/// going when the text box that started it is closed.
fn detached(args: &[&str]) {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut command = Command::new(exe);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    use std::os::unix::process::CommandExt;
    extern "C" {
        fn setsid() -> i32;
    }
    // SAFETY: setsid is async-signal-safe and takes no arguments.
    unsafe {
        command.pre_exec(|| {
            setsid();
            Ok(())
        });
    }
    let _ = command.spawn();
}

/// What Makase remembers about releases, in `updates.json` in its state directory.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Updates {
    /// `makase updates off`: never look.
    off: bool,
    /// When the release list was last read, and when that was last tried.
    checked: u64,
    tried: u64,
    /// The highest release the list had.
    newest: Option<String>,
    /// The release the user has had a notification about.
    told: Option<String>,
}

fn read_updates(paths: &Paths) -> Updates {
    std::fs::read_to_string(paths.state_dir.join("updates.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Changes what is remembered. It is read again for every change and one
/// process at a time does so, because `makase updates off` may be typed while a
/// look is under way.
fn change_updates(paths: &Paths, change: impl FnOnce(&mut Updates)) -> Updates {
    let _ = private_dir(&paths.state_dir);
    let lock = cache::open_lock(&paths.state_dir.join("updates.lock"));
    let _ = lock.as_ref().map(std::fs::File::lock);
    let mut state = read_updates(paths);
    change(&mut state);
    // Whole or not at all. A file read half written would turn the look on.
    let _ = cache::write(&paths.state_dir.join("updates.json"), &format!("{}\n", serde_json::to_string(&state).unwrap_or_default()));
    state
}

/// `0.3.1` or `v0.3.1` as numbers that compare the way releases do.
fn version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.trim().trim_start_matches('v').split('.').map(|part| part.parse::<u64>().ok());
    let numbers = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(numbers)
}

/// The highest `vX.Y.Z` tag in what `git ls-remote --tags` printed.
fn newest_release(listing: &str) -> Option<String> {
    listing
        .lines()
        .filter_map(|line| line.split_once("refs/tags/v").map(|(_, tag)| tag.trim()))
        .filter(|tag| version(tag).is_some())
        .max_by_key(|tag| version(tag))
        .map(String::from)
}

fn newer_than_this(state: &Updates) -> Option<String> {
    let newest = state.newest.as_deref()?;
    (version(newest)? > version(env!("CARGO_PKG_VERSION"))?).then(|| newest.to_string())
}

fn check_is_due(state: &Updates, now: u64) -> bool {
    !state.off && now.saturating_sub(state.checked) >= CHECK_EVERY && now.saturating_sub(state.tried) >= RETRY_AFTER
}

/// The plugin folder that the binary at `exe` runs from. The binary sits at
/// `bin/<processor>/makase` in it. Through 0.3.1 it sat at `bin/makase`.
fn folder_of(exe: &Path) -> Option<&Path> {
    exe.ancestors().skip(2).take(2).find(|dir| dir.join("manifest.json").is_file())
}

/// The folder `omarchy plugin add` cloned, when this binary runs from it.
fn plugin_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    folder_of(&exe).filter(|dir| dir.join(".git").exists()).map(Path::to_path_buf)
}

/// The release tags of the repository the plugin was cloned from. This is
/// the one thing Makase does on the network besides the model download: it
/// asks for a list of tags and sends nothing about the user or the desktop.
fn released_tags(dir: &Path) -> Option<String> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["ls-remote", "--tags", "--refs", "origin", "v*"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if started.elapsed() < Duration::from_secs(20) => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let mut listing = String::new();
    child.stdout.take()?.read_to_string(&mut listing).ok()?;
    Some(listing)
}

/// Reads the release list now and remembers what it said. Returns the newer
/// release, if there is one.
fn check_for_updates(paths: &Paths) -> Result<Option<String>, String> {
    let dir = plugin_dir().ok_or("this copy of Makase was not installed with `omarchy plugin add`, so it has no release list to read")?;
    let tried = journal::now();
    let listing = released_tags(&dir);
    let state = note_look(paths, tried, listing.as_deref());
    listing.ok_or("could not read the release list. Is the network up?")?;
    Ok(newer_than_this(&state))
}

/// Remembers a look at the release list, and what it said if it was read.
fn note_look(paths: &Paths, tried: u64, listing: Option<&str>) -> Updates {
    change_updates(paths, |state| {
        state.tried = tried;
        if let Some(listing) = listing {
            state.checked = tried;
            state.newest = newest_release(listing);
        }
    })
}

/// The daily look for a newer release. A release is announced once.
fn notify_of_update(sys: &dyn System, paths: &Paths) {
    if !check_is_due(&read_updates(paths), journal::now()) {
        return;
    }
    let Ok(Some(newer)) = check_for_updates(paths) else { return };
    let state = read_updates(paths);
    if state.off || state.told.as_deref() == Some(newer.as_str()) {
        return;
    }
    notify(sys, &format!("Makase {newer} is out"), &format!("Update it in a terminal: {UPDATE_COMMAND}"));
    change_updates(paths, |state| state.told = Some(newer));
}

/// The background service looks once at login. A desktop that stays up for
/// weeks never logs in again, so a request starts the look when one is due.
pub fn check_for_updates_in_background(paths: &Paths) {
    if check_is_due(&read_updates(paths), journal::now()) && plugin_dir().is_some() {
        detached(&["updates", "notify"]);
    }
}

/// A newer release that an earlier look found.
pub fn known_update(paths: &Paths) -> Option<String> {
    newer_than_this(&read_updates(paths))
}

/// `makase updates`, with `check`, `on` or `off`.
pub fn updates(arg: Option<&str>, sys: &dyn System) -> Result<(), String> {
    let paths = Paths::from_env()?;
    let state = read_updates(&paths);
    let this = env!("CARGO_PKG_VERSION");
    match arg {
        Some("off") => {
            change_updates(&paths, |state| state.off = true);
            println!("Makase will not look for new releases. Turn that back on with: makase updates on");
        }
        Some("on") => {
            change_updates(&paths, |state| state.off = false);
            println!("Makase looks for a new release once a day and tells you when there is one.");
        }
        // Not in the usage text: what a request starts in the background.
        Some("notify") => notify_of_update(sys, &paths),
        Some("check") => match check_for_updates(&paths)? {
            Some(newer) => println!("Makase {newer} is out. This is {this}. Update with: {UPDATE_COMMAND}"),
            None => println!("Makase {this} is the newest release."),
        },
        None => {
            match newer_than_this(&state) {
                Some(newer) => println!("Makase {newer} is out. This is {this}. Update with: {UPDATE_COMMAND}"),
                None if state.checked == 0 => println!("This is Makase {this}. It has not looked for a newer release yet. Look now with: makase updates check"),
                None => println!("Makase {this} was the newest release at the last look."),
            }
            println!("The daily look for a new release is {}.", if state.off { "off" } else { "on" });
        }
        Some(other) => return Err(format!("`{other}` is not something `makase updates` knows. Use check, on or off")),
    }
    Ok(())
}

struct Options {
    model: bool,
    key: Option<String>,
    json: bool,
    /// Set by the plugin's background service, which runs setup every time
    /// the desktop starts. The key is bound once and never again, so a key
    /// the user removed stays removed.
    auto: bool,
    /// `--no-key`: the user wants no key, so the service must not bind one later.
    no_key: bool,
    /// `--replace`: take the key even when it already does something else.
    replace: bool,
    /// `--key` was given, so the user is choosing a key now.
    key_given: bool,
    remove: bool,
    /// `--link`: point `~/.local/bin/makase` here even when it is a link to
    /// some other program.
    link: bool,
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        model: true,
        key: Some(DEFAULT_KEY.to_string()),
        json: !std::io::stdout().is_terminal(),
        auto: false,
        no_key: false,
        replace: false,
        key_given: false,
        remove: false,
        link: false,
    };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--model-only" => opts.key = None,
            "--no-key" => {
                opts.key = None;
                opts.no_key = true;
            }
            "--key" => {
                opts.key = Some(rest.next().ok_or("--key needs a value, such as \"SUPER + Y\"")?.clone());
                opts.key_given = true;
            }
            "--key-only" => opts.model = false,
            "--json" => opts.json = true,
            "--plain" => opts.json = false,
            "--auto" => opts.auto = true,
            "--replace" => opts.replace = true,
            "--remove" => opts.remove = true,
            "--link" => opts.link = true,
            other => return Err(format!("unknown setup option `{other}`")),
        }
    }
    Ok(opts)
}

fn say(opts: &Options, event: serde_json::Value, text: &str) {
    if opts.json {
        println!("{event}");
    } else {
        println!("{text}");
    }
}

fn model_step(opts: &Options) -> Result<(), String> {
    if let Some(path) = system::env("MAKASE_MODEL") {
        let path = PathBuf::from(path).display().to_string();
        say(opts, json!({ "event": "ready", "model": path }), &format!("Model: using MAKASE_MODEL, {path}"));
        return Ok(());
    }
    let target = model::user_model_path().ok_or("HOME is not set")?;
    // The background service runs at every login, so it trusts the stamp the
    // last check left and skips hashing the file. A setup the user runs
    // checks the whole file.
    let current = is_model(&target, MODEL_SHA256, MODEL_BYTES, opts.auto);
    if !current {
        // A model from an earlier release answers requests while this one
        // downloads. Working out here that it is one writes its stamp, so
        // the first request does not have to hash a few hundred megabytes.
        if opts.auto {
            let _ = model_state();
        }
        if !opts.json {
            println!("Model: downloading {} MB to {}", megabytes(MODEL_BYTES), target.display());
        }
        let mut last = u64::MAX;
        fetch(MODEL_URL, MODEL_SHA256, MODEL_BYTES, &target, &mut |done, total| {
            if opts.json {
                // One line per megabyte at most, so the text box is not flooded.
                if megabytes(done) != last {
                    last = megabytes(done);
                    println!("{}", json!({ "event": "download", "done": done, "total": total }));
                }
            } else {
                let filled = (done * 30 / total.max(1)) as usize;
                print!(
                    "\r  [{}{}] {:>3}%  {} of {} MB",
                    "#".repeat(filled),
                    ".".repeat(30 - filled),
                    done * 100 / total.max(1),
                    megabytes(done),
                    megabytes(total)
                );
                let _ = std::io::stdout().flush();
            }
        })
        .inspect_err(|_| {
            if !opts.json {
                println!();
            }
        })?;
        if !opts.json {
            println!();
        }
    }
    let path = target.display().to_string();
    say(opts, json!({ "event": "ready", "model": path }), &format!("Model: ready at {path}"));
    Ok(())
}

/// Where the user's bindings are about keys. `text` is what the file holds.
fn places_in<'a>(text: &'a str, paths: &Paths) -> Result<Vec<Place<'a>>, String> {
    bind::places(text).ok_or_else(|| format!("{}: {}", paths.bindings().display(), lua::BROKEN))
}

/// Binds the key, unless something else has it. Returns the name of the binding
/// in its way. When the user named the key with `--key`, the box moves to it and
/// the key before it lets go.
fn bind_key(opts: &Options, keys: &str, sys: &dyn System, paths: &Paths) -> Result<Option<String>, String> {
    let keys = bind::keys_to_bind(keys)?;
    let text = std::fs::read_to_string(paths.bindings()).unwrap_or_default();
    let places = places_in(&text, paths)?;
    let list = plan::keys_now(sys)?;
    let here: Vec<&Place> = places.iter().filter(|place| place.is_about(&keys)).collect();
    let is_ours = |label: &str| bind::is_box(&places, &keys, label);
    let labels = bind::conflicts(&list, &keys);
    let taken = labels.iter().find(|label| !is_ours(label));
    if let Some(taken) = taken.filter(|_| !opts.replace) {
        say(
            opts,
            json!({ "event": "key", "keys": keys, "bound": false, "taken": taken }),
            &format!(
                "Key: {keys} is taken by \"{taken}\", so no key was bound.\n     Pick another one: makase setup --key \"SUPER + Y\"\n     Or take it over:  makase setup --key \"{keys}\" --replace"
            ),
        );
        return Ok(Some(taken.clone()));
    }
    // One press runs all that is bound to a key. Two for the box would open it
    // and close it again.
    let has_it = labels.len() == 1 && taken.is_none();
    let for_good = taken.is_none() && !has_it;
    // Undo puts a line back at the end of the file. One with more about its key
    // after it would not do there what it does now, so it stays. The list knows
    // of more than the file shows.
    let is_alone = |n: usize, key: &str| bind::conflicts(&list, key).len() < 2 && !places[n + 1..].iter().any(|later| later.is_about(key));
    let can_go = |n: usize, place: &Place| for_good || !place.is_about(&keys) && place.key.as_ref().is_some_and(|key| is_alone(n, key));
    let going = places.iter().enumerate().filter(|(n, place)| opts.key_given && can_go(*n, place));
    let gone: Vec<&Place> = going.map(|(_, place)| place).filter(|place| place.setups.is_some()).collect();
    let line = (!has_it).then(|| {
        // What had the key must not come back beside the box, whatever undo or
        // the user does to the line that let go of it.
        let frees = !labels.is_empty() || !here.is_empty();
        bind::render(&keys, "Makase", &BindTarget::Panel(SELF_PANEL.into()), frees)
    });
    let mut note = None;
    if line.is_some() || !gone.is_empty() {
        // The user leaves the other keys for good. No undo may bring one back, or
        // claim to take out one that is gone.
        let is_box = |line: &Option<String>| line.as_deref().and_then(bind::own_line).is_some_and(|own| own.box_key().is_some());
        let is_it = |place: &Place, edit: &LineEdit| place.setups == Some(&edit.marker) && edit.wrote.as_ref().is_none_or(|wrote| wrote == place.text.trim());
        let is_there = |edit: &LineEdit| places.iter().any(|place| is_it(place, edit));
        let is_gone = |edit: &LineEdit| gone.iter().any(|place| is_it(place, edit));
        let is_over = |undo: &Undo| matches!(undo, Undo::Line(edit) if is_box(&edit.line) || is_gone(edit) || is_box(&edit.wrote) && !is_there(edit));
        let mut over = journal::changes(paths);
        over.retain(|entry| opts.key_given && entry.undo.iter().any(is_over));
        note = apply::give_key(&keys, line.as_deref(), &gone, taken.is_none().then_some(&over[..]), sys, paths)?;
    }
    let mut event = json!({ "event": "key", "keys": keys, "bound": true });
    let mut said = match taken {
        Some(taken) => {
            event["replaced"] = json!(taken);
            format!("Key: {keys} opens Makase. It used to be \"{taken}\". `makase undo` gives it back.")
        }
        None if has_it => format!("Key: {keys} already opens Makase"),
        None => format!("Key: {keys} opens Makase"),
    };
    if let Some(note) = note {
        said = format!("{said}\n     {note}");
        event["note"] = json!(note);
    }
    say(opts, event, &said);
    if opts.key_given {
        tell_kept(opts, sys, paths, &keys);
    }
    Ok(None)
}

/// Names the keys other than `keys` that still open the box, by a line that
/// stayed.
fn tell_kept(opts: &Options, sys: &dyn System, paths: &Paths, keys: &str) {
    let text = std::fs::read_to_string(paths.bindings()).unwrap_or_default();
    if !text.contains(SELF_PANEL) {
        return;
    }
    let list = plan::keys_now(sys).unwrap_or_default();
    let places = places_in(&text, paths).unwrap_or_default();
    let works = |key: &String| !bind::same_chord(key, keys) && bind::conflicts(&list, key).iter().any(|label| bind::is_box(&places, key, label));
    let kept: Vec<String> = places
        .iter()
        .filter(|place| place.opens_box && place.key.as_ref().is_none_or(works))
        .map(|place| format!("{} at line {}", place.key.as_deref().unwrap_or("a key"), place.line))
        .collect();
    if !kept.is_empty() {
        let said = format!("{} still opens Makase with {}, so that was left alone", paths.bindings().display(), kept.join(", "));
        say(opts, json!({ "event": "key", "kept": kept }), &said);
    }
}

/// Says once that the box has no key, and why. Setup tries again at every
/// login, and one that cannot work should not nag at each.
fn tell_unbound(sys: &dyn System, paths: &Paths, why: &str, more: &str) {
    let note = paths.state_dir.join("setup-key-failed");
    if std::fs::read_to_string(&note).is_ok_and(|told| told == why) {
        return;
    }
    notify(
        sys,
        "Makase needs a key",
        &format!("No key opens it yet.{more} Try again in a terminal: makase setup --key-only\n{why}"),
    );
    let _ = private_dir(&paths.state_dir);
    let _ = std::fs::write(note, why);
}

/// `SUPER + CTRL + M` as people say it: `Super + Ctrl + M`.
fn spoken(keys: &str) -> String {
    keys.split(" + ")
        .map(|word| match word.len() {
            0 | 1 => word.to_string(),
            _ => format!("{}{}", &word[..1], word[1..].to_lowercase()),
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

fn notify(sys: &dyn System, title: &str, body: &str) {
    let args = ["--app-name", "Makase", title, body].map(String::from);
    let _ = sys.run("notify-send", &args);
}

/// Where the `makase` command goes when the binary lives in the plugin folder.
fn cli_link(paths: &Paths) -> PathBuf {
    paths.home.join(".local/bin/makase")
}

/// What `~/.local/bin/makase` points at. In the plugin folder that is
/// `bin/makase`, a script that starts the binary built for this processor
/// from `bin/<processor>/makase`. A binary anywhere else is the command itself.
fn command_of(exe: &Path) -> PathBuf {
    match exe.parent().and_then(Path::parent) {
        Some(bin) if bin.file_name().is_some_and(|name| name == "bin") && bin.join("makase").is_file() => bin.join("makase"),
        _ => exe.to_path_buf(),
    }
}

/// True when the link at `~/.local/bin/makase` is one this plugin made: it
/// points at this command, or into the plugin folder this command runs from.
fn link_is_ours(link: &Path, exe: &Path, paths: &Paths) -> bool {
    let Ok(to) = std::fs::read_link(link) else { return false };
    let plugins = paths.omarchy_dir.join("plugins");
    let folder = exe.strip_prefix(&plugins).ok().and_then(|rest| rest.components().next()).map(|name| plugins.join(name));
    to == exe || folder.is_some_and(|folder| to.starts_with(folder))
}

/// Puts `makase` on PATH when it runs from the plugin folder, where
/// `omarchy plugin add` leaves it. A file already at that path is left
/// alone, and so is a link to any other program unless `--link` asks for it.
fn link_step(opts: &Options, paths: &Paths, exe: &Path) {
    if !exe.starts_with(paths.omarchy_dir.join("plugins")) {
        return;
    }
    let link = cli_link(paths);
    match std::fs::symlink_metadata(&link) {
        Err(_) => {}
        Ok(meta) if !meta.file_type().is_symlink() => return,
        Ok(_) if std::fs::read_link(&link).is_ok_and(|to| to == exe) => return,
        Ok(_) if opts.link || link_is_ours(&link, exe, paths) => {
            let _ = std::fs::remove_file(&link);
        }
        Ok(_) => {
            let path = link.display().to_string();
            say(
                opts,
                json!({ "event": "cli", "path": path, "kept": true }),
                &format!("Command: {path} is a link to another program, so it was left alone.\n     To point it at this Makase: makase setup --link"),
            );
            return;
        }
    }
    if let Some(dir) = link.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::os::unix::fs::symlink(exe, &link).is_ok() {
        let path = link.display().to_string();
        say(opts, json!({ "event": "cli", "path": path }), &format!("Command: makase is at {path}"));
    }
}

/// Takes out every key setup bound. Returns whether there was one.
fn remove_keys(sys: &dyn System, paths: &Paths) -> Result<bool, String> {
    let text = std::fs::read_to_string(paths.bindings()).unwrap_or_default();
    if !text.contains(SELF_PANEL) {
        return Ok(false);
    }
    let mut places = places_in(&text, paths)?;
    places.retain(|place| place.setups.is_some());
    apply::put_lines(&apply::gone_lines(&places.iter().collect::<Vec<_>>(), paths), sys)?;
    Ok(!places.is_empty())
}

/// What became of a managed launcher file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Put {
    /// A new file was put in place.
    Written,
    /// The file was already ours and had the wanted bytes.
    Unchanged,
    /// Someone else's file, or a link or folder, so it was left alone.
    Kept,
}

/// `O_NOFOLLOW` for the platforms this runs on. `symlink_metadata` is checked
/// too, so the own-file decision never reads through a link.
#[cfg(target_os = "linux")]
const O_NOFOLLOW: i32 = 0o400000;
#[cfg(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "dragonfly"
))]
const O_NOFOLLOW: i32 = 0x0100;
#[cfg(not(any(
    target_os = "linux",
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "dragonfly"
)))]
const O_NOFOLLOW: i32 = 0;

/// Reads a small regular file without following a link. `None` for anything
/// that is not a regular file, is unreadable, or is not UTF-8.
fn read_regular(path: &Path) -> Option<String> {
    use std::os::unix::fs::OpenOptionsExt;
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_file() {
        return None;
    }
    let file = std::fs::OpenOptions::new().read(true).custom_flags(O_NOFOLLOW).open(path).ok()?;
    if !file.metadata().ok()?.file_type().is_file() {
        return None;
    }
    let mut text = String::new();
    file.take(64 * 1024).read_to_string(&mut text).ok()?;
    Some(text)
}

/// A desktop-entry marker has to be a line of its own. The icon marker is the
/// exact `<desc>` element.
fn carries_marker(text: &str, marker: &str) -> bool {
    if marker == ENTRY_MARKER {
        text.lines().any(|line| line.trim_end_matches('\r') == marker)
    } else {
        text.contains(marker)
    }
}

/// True when the file is ours: a regular non-link file carrying our marker.
fn is_ours(path: &Path, marker: &str) -> bool {
    read_regular(path).is_some_and(|text| carries_marker(&text, marker))
}

/// How old a sibling temporary file has to be before cleanup may take it. A
/// live run's file is newer than this.
const STALE_FOR: Duration = Duration::from_secs(60 * 60);

/// Takes out the sibling temporary files of a run that died long enough ago.
/// A newer file, or anything else at such a name, is left alone.
fn remove_stale_beside(path: &Path) {
    let Some(name) = path.file_name() else { return };
    let Some(dir) = path.parent() else { return };
    let prefix = format!(".{}.makase-", name.to_string_lossy());
    let cutoff = std::time::SystemTime::now().checked_sub(STALE_FOR).unwrap_or(std::time::SystemTime::UNIX_EPOCH);
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if !file_name.starts_with(prefix.as_str()) || !file_name.ends_with(".new") {
            continue;
        }
        let file = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&file) else { continue };
        if !meta.file_type().is_file() {
            continue;
        }
        if meta.modified().is_ok_and(|when| when < cutoff) {
            let _ = std::fs::remove_file(&file);
        }
    }
}

/// Puts a managed file in place without ever writing through a link. A file
/// with our marker is ours to refresh; an unmarked file or a link is left
/// alone. Nothing is written when the file is already right, so its time and
/// launcher rescans stay put.
fn put_managed(path: &Path, bytes: &[u8], marker: &str, mode: u32) -> std::io::Result<Put> {
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
        Ok(meta) if !meta.file_type().is_file() => return Ok(Put::Kept),
        Ok(_) => {
            let Some(text) = read_regular(path) else { return Ok(Put::Kept) };
            if !carries_marker(&text, marker) {
                return Ok(Put::Kept);
            }
            if text.as_bytes() == bytes {
                return Ok(Put::Unchanged);
            }
        }
    }
    write_beside(path, bytes, mode)?;
    Ok(Put::Written)
}

/// Writes to a new file beside `path`, closes it and renames it into place. A
/// failure leaves the old file whole and removes the new one. A name left by a
/// crashed run is skipped rather than blocking the write.
fn write_beside(path: &Path, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let name = path.file_name().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a file"))?;
    remove_stale_beside(path);
    for _ in 0..16 {
        let fresh = path.with_file_name(format!(
            ".{}.makase-{}-{}.new",
            name.to_string_lossy(),
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = match std::fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(&fresh) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let result = (|| {
            file.write_all(bytes)?;
            file.sync_all()?;
            file.set_permissions(std::fs::Permissions::from_mode(mode))?;
            drop(file);
            std::fs::rename(&fresh, path)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&fresh);
        }
        return result;
    }
    Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "could not make a temporary file for the launcher"))
}

/// Adds or refreshes Makase's launcher entry and icon. Only a binary running
/// from the plugin folder does this, so a developer build leaves the machine's
/// launcher alone.
fn app_step(opts: &Options, paths: &Paths, exe: &Path) {
    if !exe.starts_with(paths.omarchy_dir.join("plugins")) {
        return;
    }
    // The icon goes first, so the entry never points at a missing icon.
    for (what, path, bytes, marker, mode) in [
        ("icon", paths.app_icon(), APP_ICON.as_bytes(), ICON_MARKER, 0o644),
        ("entry", paths.app_entry(), APP_ENTRY.as_bytes(), ENTRY_MARKER, 0o755),
    ] {
        let Some(dir) = path.parent() else { continue };
        if let Err(e) = std::fs::create_dir_all(dir) {
            say(
                opts,
                json!({ "event": "launcher", "what": what, "path": path.display().to_string(), "error": e.to_string() }),
                &format!("Launcher: could not make {}: {e}", dir.display()),
            );
            continue;
        }
        remove_stale_beside(&path);
        match put_managed(&path, bytes, marker, mode) {
            Ok(Put::Written) => {
                say(
                    opts,
                    json!({ "event": "launcher", "what": what, "path": path.display().to_string() }),
                    &format!("Launcher: Makase is in your apps ({})", path.display()),
                );
            }
            Ok(Put::Unchanged) => {}
            Ok(Put::Kept) => {
                let shown = path.display().to_string();
                say(
                    opts,
                    json!({ "event": "launcher", "what": what, "path": shown, "kept": true }),
                    &format!("Launcher: {shown} is not Makase's to change, so it was left alone."),
                );
            }
            Err(e) => {
                let shown = path.display().to_string();
                say(
                    opts,
                    json!({ "event": "launcher", "what": what, "path": shown, "error": e.to_string() }),
                    &format!("Launcher: could not write {shown}: {e}"),
                );
            }
        }
    }
}

/// The note that says the background service has bound its key once.
fn key_marker(paths: &Paths) -> PathBuf {
    paths.state_dir.join("setup-key")
}

/// Takes out what setup put in: every key that opens the box, the model, the
/// `makase` command link, the launcher entry and icon, and the state directory.
/// The plugin folder belongs to Omarchy, which removes it with
/// `omarchy plugin remove`. A key that cannot be taken out does not keep the
/// rest.
fn remove(opts: &Options, sys: &dyn System, paths: &Paths, model: Option<PathBuf>, exe: &Path) -> Result<(), String> {
    match remove_keys(sys, paths) {
        Ok(false) => {}
        Ok(true) => say(opts, json!({ "event": "removed", "what": "key" }), "Removed the key that opens Makase"),
        Err(why) => {
            let said = format!("The key that opens Makase was left in. {why}. Take out the line with \"{SELF_PANEL}\" in it by hand");
            say(opts, json!({ "event": "key", "kept": [], "why": why }), &said);
        }
    }
    tell_kept(opts, sys, paths, "");
    if let Some(model) = model {
        // The model, its stamp, its lock and anything a cut-off download left.
        let mut gone = false;
        let name = model.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(dir) = model.parent() {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let other = entry.file_name().to_string_lossy().into_owned();
                if other == name || other.strip_prefix(&name).is_some_and(|rest| rest.starts_with('.')) {
                    gone |= std::fs::remove_file(entry.path()).is_ok();
                }
            }
            let _ = std::fs::remove_dir(dir);
        }
        if gone {
            say(opts, json!({ "event": "removed", "what": "model" }), "Removed the model");
        }
    }
    // Only the link this plugin made. One that points at another program stays.
    let link = cli_link(paths);
    if link_is_ours(&link, exe, paths) && std::fs::remove_file(&link).is_ok() {
        say(opts, json!({ "event": "removed", "what": "cli" }), &format!("Removed {}", link.display()));
    }
    // The launcher entry and icon go only when they are still ours. A file
    // without the marker, or a link, belongs to the user and stays.
    let entry = paths.app_entry();
    if is_ours(&entry, ENTRY_MARKER) && std::fs::remove_file(&entry).is_ok() {
        say(opts, json!({ "event": "removed", "what": "launcher-entry" }), &format!("Removed {}", entry.display()));
    }
    let icon = paths.app_icon();
    if is_ours(&icon, ICON_MARKER) && std::fs::remove_file(&icon).is_ok() {
        say(opts, json!({ "event": "removed", "what": "launcher-icon" }), &format!("Removed {}", icon.display()));
    }
    if std::fs::remove_dir_all(&paths.state_dir).is_ok() {
        say(opts, json!({ "event": "removed", "what": "state" }), "Removed the undo history");
    }
    if !opts.json {
        println!("Now run: omarchy plugin remove {SELF_PANEL}");
    }
    Ok(())
}

/// `get_ready` is what the background service does for the first request of
/// this login, once setup is through.
pub fn run(args: &[String], sys: &dyn System, get_ready: impl FnOnce()) -> Result<(), String> {
    let opts = options(args)?;
    let paths = Paths::from_env()?;
    let exe = command_of(&std::env::current_exe().unwrap_or_default());
    if opts.remove {
        return remove(&opts, sys, &paths, model::user_model_path(), &exe);
    }
    link_step(&opts, &paths, &exe);
    app_step(&opts, &paths, &exe);
    let done = set_up(&opts, sys, &paths);
    if opts.auto {
        if done.is_ok() {
            get_ready();
        }
        // Last, and after a failed download too. A connection that hangs
        // holds this up for 20 seconds.
        notify_of_update(sys, &paths);
    }
    done
}

fn set_up(opts: &Options, sys: &dyn System, paths: &Paths) -> Result<(), String> {
    // Releases before 0.3 kept the request in the undo history and left the
    // state directory open to other users. This puts both right.
    journal::tighten(paths);
    let marker = key_marker(paths);
    let first_run = opts.auto && !marker.exists();
    // The key is chosen once. Later runs leave it alone unless `--key` names one,
    // so a key the user picked or removed is never changed behind their back.
    let choosing = opts.key_given || !marker.exists();
    if opts.key.is_some() && !choosing && !opts.auto {
        say(
            opts,
            json!({ "event": "key", "unchanged": true }),
            "Key: left as it is. Change it with: makase setup --key \"SUPER + Y\"",
        );
    }
    if let Some(keys) = opts.key.clone().filter(|_| choosing) {
        let downloading = if first_run && opts.model && model_state() != ModelState::Current {
            " The model is downloading now."
        } else {
            ""
        };
        match bind_key(opts, &keys, sys, paths) {
            Ok(taken) => {
                let _ = std::fs::create_dir_all(&paths.state_dir);
                let _ = std::fs::write(&marker, format!("{keys}\n"));
                match taken {
                    _ if !first_run => {}
                    None => notify(sys, "Makase is installed", &format!("Press {} and type what you want changed.{downloading}", spoken(&keys))),
                    Some(taken) => notify(
                        sys,
                        "Makase needs a key",
                        &format!(
                            "{} already opens {taken}. Pick another one in a terminal: makase setup --key \"SUPER + Y\"{downloading}",
                            spoken(&keys)
                        ),
                    ),
                }
            }
            // Neither the model nor what makes the first request quick needs
            // the key, so this is no failure of the whole run. With no marker
            // written, the next login tries the key again.
            Err(why) if opts.auto => {
                tell_unbound(sys, paths, &why, downloading);
                say(opts, json!({ "event": "key", "bound": false, "why": why }), &format!("Key: none was bound. {why}"));
            }
            Err(why) => return Err(why),
        }
    }
    if opts.no_key {
        let _ = std::fs::create_dir_all(&paths.state_dir);
        let _ = std::fs::write(&marker, "none\n");
    }
    if opts.model {
        model_step(opts)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::catalog::Catalog;
    use crate::plan::Outcome;

    fn sha256(file: &Path) -> Result<String, String> {
        hash_of(&std::fs::File::open(file).unwrap())
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("makase-setup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_download_is_checked_resumed_and_moved_into_place() {
        let dir = scratch("fetch");
        let source = dir.join("source.bin");
        let body: Vec<u8> = (0..200_000u32).map(|n| (n % 251) as u8).collect();
        std::fs::write(&source, &body).unwrap();
        let sha = sha256(&source).unwrap();
        let url = format!("file://{}", source.display());
        let target = dir.join("data/makase.gguf");

        let mut seen = Vec::new();
        fetch(&url, &sha, body.len() as u64, &target, &mut |done, total| seen.push((done, total))).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), body);
        assert_eq!(seen.last(), Some(&(body.len() as u64, body.len() as u64)));
        let part = part_path(&target, &sha);
        assert!(!part.exists());
        assert!(std::fs::read_to_string(stamp_path(&target)).unwrap().starts_with(&format!("{sha} {} ", body.len())));

        // Half a file left behind by a cut-off download is continued, not restarted.
        std::fs::remove_file(&target).unwrap();
        std::fs::write(&part, &body[..90_000]).unwrap();
        fetch(&url, &sha, body.len() as u64, &target, &mut |_, _| {}).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), body);

        // A wrong checksum leaves nothing behind.
        std::fs::remove_file(&target).unwrap();
        let wrong = "0".repeat(64);
        assert!(fetch(&url, &wrong, body.len() as u64, &target, &mut |_, _| {}).is_err());
        assert!(!target.exists() && !part_path(&target, &wrong).exists());

        // A missing source is an error that says how to continue.
        let gone = format!("file://{}", dir.join("nothing-here").display());
        let error = fetch(&gone, &sha, body.len() as u64, &target, &mut |_, _| {}).unwrap_err();
        assert!(error.contains("makase setup"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What the server below does with one connection. The number of bytes is
    /// how much of what was asked for it sends.
    #[derive(Clone, Copy)]
    enum Sends {
        ThenCloses(usize),
        ThenNothing(usize),
        /// Waits this many seconds, and sends the rest.
        ThenTheRest(usize, u64),
        /// This much of the whole file, whatever was asked for.
        FromTheStart(usize),
        /// A status line, and headers if any.
        Status(&'static str),
    }

    /// Serves `body` on this machine. Each connection gets the next line of
    /// `script`, and the last line goes on for good. Returns the address, and
    /// the byte each connection asked to start from.
    fn server(body: &[u8], script: &[Sends]) -> (String, std::sync::Arc<std::sync::Mutex<Vec<usize>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/model", listener.local_addr().unwrap());
        let starts = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (body, script, seen) = (body.to_vec(), script.to_vec(), starts.clone());
        std::thread::spawn(move || {
            let mut silent = Vec::new();
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut asked = Vec::new();
                while !asked.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    stream.read_exact(&mut byte).unwrap();
                    asked.push(byte[0]);
                }
                let asked = String::from_utf8(asked).unwrap();
                let from = asked
                    .lines()
                    .find_map(|line| line.strip_prefix("Range: bytes=")?.strip_suffix('-')?.parse().ok())
                    .unwrap_or(0);
                let nth = seen.lock().unwrap().len();
                seen.lock().unwrap().push(from);
                let (count, whole) = match script[nth.min(script.len() - 1)] {
                    Sends::Status(status) => {
                        let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: 0\r\n\r\n");
                        continue;
                    }
                    Sends::FromTheStart(count) => (count, true),
                    Sends::ThenCloses(count) | Sends::ThenNothing(count) | Sends::ThenTheRest(count, _) => (count, false),
                };
                let rest = &body[if whole { 0 } else { from }..];
                let status = if whole {
                    "200 OK".into()
                } else {
                    format!("206 Partial Content\r\nContent-Range: bytes {from}-{}/{}", body.len() - 1, body.len())
                };
                let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n", rest.len());
                let _ = stream.write_all(&rest[..count.min(rest.len())]);
                match script[nth.min(script.len() - 1)] {
                    Sends::ThenNothing(_) => silent.push(stream),
                    Sends::ThenTheRest(_, secs) => {
                        std::thread::sleep(Duration::from_secs(secs));
                        let _ = stream.write_all(&rest[count..]);
                    }
                    _ => {}
                }
            }
        });
        (url, starts)
    }

    /// Downloads what `script` sends of a file. Returns how that went, the
    /// byte each connection asked to start from and what is left on disk of a
    /// download that failed.
    fn download(name: &str, script: &[Sends]) -> (Result<(), String>, Vec<usize>, u64) {
        let dir = scratch(name);
        let body: Vec<u8> = (0..100_000u32).map(|n| (n % 251) as u8).collect();
        let source = dir.join("source.bin");
        std::fs::write(&source, &body).unwrap();
        let (sha, target) = (sha256(&source).unwrap(), dir.join("makase.gguf"));
        let (url, starts) = server(&body, script);
        let result = fetch(&url, &sha, 100_000, &target, &mut |_, _| {});
        assert_eq!(std::fs::read(&target).ok(), result.is_ok().then_some(body));
        let left = cache::size(&part_path(&target, &sha));
        let _ = std::fs::remove_dir_all(&dir);
        let starts = starts.lock().unwrap().clone();
        (result, starts, left)
    }

    #[test]
    fn a_download_that_gets_nowhere_ends_and_keeps_what_it_has() {
        for (script, why, tries) in [
            (vec![Sends::ThenCloses(30_000), Sends::ThenCloses(0)], "bytes", 4),
            (vec![Sends::ThenCloses(30_000), Sends::Status("503 Busy")], "503", 4),
            // Each of these takes a minute, so there are fewer.
            (vec![Sends::ThenCloses(30_000), Sends::ThenNothing(0)], "nothing came for", 2),
        ] {
            let (result, starts, left) = download("nowhere", &script);
            let error = result.unwrap_err();
            assert!(error.contains(why) && error.contains("makase setup"), "{error}");
            // It did bring something, so it gets time to come back as well.
            assert!(starts.len() > tries && starts.len() < 40, "{error}: {}", starts.len());
            assert!(starts[0] == 0 && starts[1..].iter().all(|from| *from == 30_000), "{starts:?}");
            assert_eq!(left, 30_000);
        }
        // Where nothing ever came, the end is soon.
        let (result, starts, _) = download("never", &[Sends::Status("503 Busy")]);
        assert!(result.unwrap_err().contains("503"));
        assert_eq!(starts, [0; 4]);
    }

    #[test]
    fn a_line_that_is_away_for_a_while_is_waited_for() {
        let away = vec![Sends::Status("503 Busy"); 5];
        let script = [vec![Sends::ThenCloses(30_000)], away, vec![Sends::ThenCloses(100_000)]].concat();
        let (result, starts, _) = download("away", &script);
        result.unwrap();
        assert_eq!(starts, [vec![0], vec![30_000; 6]].concat());
    }

    #[test]
    fn a_byte_at_a_time_is_no_progress() {
        let mut script = vec![Sends::ThenCloses(1); 6];
        script.push(Sends::Status("404 Not Found"));
        let (result, starts, left) = download("drip", &script);
        assert!(result.is_err());
        assert_eq!((starts, left), (vec![0, 1, 2, 3], 4));
        // Little by little is, once it adds up.
        let (result, starts, _) = download("little", &[Sends::ThenCloses(4_000)]);
        result.unwrap();
        assert_eq!(starts.len(), 25);
    }

    #[test]
    fn a_slow_server_is_waited_for() {
        // Longer than a connection may be silent once it has brought something.
        let (result, starts, _) = download("late", &[Sends::ThenTheRest(0, 4)]);
        result.unwrap();
        assert_eq!(starts, [0]);
        // One that pauses each time is cut once, and then given its time.
        let (result, starts, _) = download("pauses", &[Sends::ThenTheRest(20_000, 4)]);
        result.unwrap();
        assert_eq!(starts, [0, 20_000]);
    }

    #[test]
    fn a_busy_server_says_how_long_to_wait() {
        let started = Instant::now();
        let (result, starts, _) = download("busy", &[Sends::Status("429 Slow Down\r\nRetry-After: 2"), Sends::ThenCloses(100_000)]);
        result.unwrap();
        assert!(started.elapsed() >= Duration::from_secs(2));
        assert_eq!(starts, [0, 0]);
        // Past the deadline there is no use in waiting at all.
        let (result, starts, _) = download("very-busy", &[Sends::Status("503 Busy\r\nRetry-After: 18446744073709551615")]);
        assert!(result.unwrap_err().contains("503"));
        assert_eq!(starts, [0]);
        for (said, secs) in [("", 0), ("7\n", 7), ("-7", 0), ("Fri, 25 Dec 2026 12:00:00 GMT", 60), ("%header{retry-after}", 0)] {
            assert_eq!(retry_after(said), Duration::from_secs(secs), "{said}");
        }
    }

    #[test]
    fn a_server_that_only_sends_whole_files_is_asked_for_one() {
        let refusals = [Sends::Status("416 No Such Range"), Sends::Status("403 Forbidden")];
        for (n, answer) in [Sends::FromTheStart(100_000)].into_iter().chain(refusals).enumerate() {
            let script = [Sends::ThenCloses(30_000), answer, Sends::FromTheStart(100_000)];
            let (result, starts, _) = download(&format!("whole-{n}"), &script);
            result.unwrap();
            assert_eq!(starts, [0, 30_000, 0]);
        }
        // Not again and again, when the line drops every time.
        let (result, starts, _) = download("whole-drops", &[Sends::FromTheStart(30_000)]);
        assert!(result.unwrap_err().contains("makase setup"));
        assert_eq!(starts, [0, 30_000, 0, 30_000]);
        let script = [
            Sends::ThenCloses(30_000),
            Sends::Status("416 No Such Range"),
            Sends::ThenCloses(30_000),
            Sends::Status("416 No Such Range"),
        ];
        let (result, starts, _) = download("whole-never", &script);
        assert!(!result.unwrap_err().contains("stopped: ."));
        assert_eq!(starts, [0, 30_000, 0, 30_000]);
    }

    #[test]
    fn the_deadline_counts_for_all_connections_together() {
        let dir = scratch("deadline");
        let (url, _) = server(&[9u8; 1000], &[Sends::ThenNothing(10)]);
        let pulled = pull(&url, &dir.join("part"), 1000, SILENCE, Instant::now(), &mut |_, _| {});
        let error = pulled.err().unwrap();
        assert!(error.contains("took too long") && error.contains("makase setup"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn another_try_is_not_made_when_it_would_end_the_same() {
        let (result, starts, _) = download("refused", &[Sends::Status("403 Forbidden")]);
        assert!(result.unwrap_err().contains("403"));
        assert_eq!(starts, [0]);
        for status in ["404 Not Found", "401 Unauthorized"] {
            let (result, starts, left) = download("hopeless", &[Sends::ThenCloses(30_000), Sends::Status(status)]);
            assert!(result.unwrap_err().contains(&status[..3]), "{status}");
            assert_eq!((starts, left), (vec![0, 30_000], 30_000), "{status}");
        }
    }

    #[test]
    fn a_dropped_or_silent_download_goes_on_from_where_it_was() {
        let dir = scratch("recovers");
        let body: Vec<u8> = (0..100_000u32).map(|n| (n % 251) as u8).collect();
        let source = dir.join("source.bin");
        std::fs::write(&source, &body).unwrap();
        let sha = sha256(&source).unwrap();
        let target = dir.join("makase.gguf");
        // One that brings something starts the count of empty ones again.
        let mut script = vec![Sends::ThenCloses(0), Sends::Status("503 Busy"), Sends::ThenCloses(0), Sends::ThenCloses(20_000)];
        script.extend([Sends::ThenCloses(0), Sends::ThenNothing(20_000), Sends::ThenCloses(0), Sends::ThenCloses(100_000)]);
        let (url, starts) = server(&body, &script);
        fetch(&url, &sha, 100_000, &target, &mut |_, _| {}).unwrap();
        assert_eq!(*starts.lock().unwrap(), [0, 0, 0, 0, 20_000, 20_000, 40_000, 40_000]);
        assert_eq!(std::fs::read(&target).unwrap(), body);
        assert!(!part_path(&target, &sha).exists());

        // The checksum is of the whole, whatever it was put together from.
        std::fs::remove_file(&target).unwrap();
        let (url, _) = server(&vec![1u8; 100_000], &[Sends::ThenCloses(60_000), Sends::ThenCloses(100_000)]);
        assert!(fetch(&url, &sha, 100_000, &target, &mut |_, _| {}).unwrap_err().contains("checksum"));
        assert!(!target.exists() && !part_path(&target, &sha).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_model_of_the_same_size_is_told_apart_and_replaced() {
        let dir = scratch("update");
        let size = 120_000usize;
        let old: Vec<u8> = (0..size as u32).map(|n| (n % 251) as u8).collect();
        let new: Vec<u8> = (0..size as u32).map(|n| (n % 241) as u8).collect();
        let (old_file, new_file) = (dir.join("old.bin"), dir.join("new.bin"));
        std::fs::write(&old_file, &old).unwrap();
        std::fs::write(&new_file, &new).unwrap();
        let (old_sha, new_sha) = (sha256(&old_file).unwrap(), sha256(&new_file).unwrap());
        let bytes = size as u64;
        let target = dir.join("data/makase.gguf");

        // The release before this one put its model in place.
        fetch(&format!("file://{}", old_file.display()), &old_sha, bytes, &target, &mut |_, _| {}).unwrap();
        assert!(is_model(&target, &old_sha, bytes, true));

        // An update expects another model of the very same size. The stamp says no.
        assert!(!is_model(&target, &new_sha, bytes, true));
        // The old download was cut off once: its leftovers must not be continued.
        std::fs::write(part_path(&target, &old_sha), &old[..50_000]).unwrap();
        fetch(&format!("file://{}", new_file.display()), &new_sha, bytes, &target, &mut |_, _| {}).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), new);
        assert!(is_model(&target, &new_sha, bytes, true) && !is_model(&target, &old_sha, bytes, true));
        assert!(!part_path(&target, &old_sha).exists());

        // A model from before stamps existed is hashed once, then stamped.
        std::fs::remove_file(stamp_path(&target)).unwrap();
        assert!(is_model(&target, &new_sha, bytes, true));
        assert!(std::fs::read_to_string(stamp_path(&target)).unwrap().starts_with(&new_sha));

        // A stamp speaks for the file it was written for. Other bytes in its
        // place, even of the same size, are read before anything trusts them.
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&target, &old).unwrap();
        assert!(!is_model(&target, &new_sha, bytes, true));
        assert!(is_model(&target, &old_sha, bytes, true));
        // And a check the user asks for reads the file whatever the stamp says.
        std::fs::write(stamp_path(&target), std::fs::read_to_string(stamp_path(&target)).unwrap().replace(&old_sha, &new_sha)).unwrap();
        assert!(is_model(&target, &new_sha, bytes, true));
        assert!(!is_model(&target, &new_sha, bytes, false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_model_from_the_release_before_still_answers() {
        let dir = scratch("earlier");
        let model = dir.join("makase.gguf");
        let files: Vec<(Vec<u8>, String)> = [b"old model".to_vec(), b"new model!".to_vec(), b"something else".to_vec()]
            .into_iter()
            .map(|body| {
                std::fs::write(&model, &body).unwrap();
                (body, sha256(&model).unwrap())
            })
            .collect();
        let (old, new, other) = (&files[0], &files[1], &files[2]);
        let state = |body: &[u8]| {
            std::fs::write(&model, body).unwrap();
            let _ = std::fs::remove_file(stamp_path(&model));
            state_of(&model, (&new.1, new.0.len() as u64), &[(&old.1, old.0.len() as u64)])
        };
        assert_eq!(state(&new.0), ModelState::Current);
        // After an update the old model is used, not thrown away.
        assert_eq!(state(&old.0), ModelState::Earlier);
        // A file Makase never shipped is not loaded at all.
        assert_eq!(state(&other.0), ModelState::Missing);
        assert_eq!(state(b"old modem"), ModelState::Missing);
        std::fs::remove_file(&model).unwrap();
        assert_eq!(state_of(&model, (&new.1, 10), &[(&old.1, 9)]), ModelState::Missing);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A folder with one model in it that passes, and its hash and size.
    fn cached(name: &str) -> (PathBuf, PathBuf, String, u64) {
        let dir = scratch(name);
        let source = dir.join("source.bin");
        let body = vec![5u8; 40_000];
        std::fs::write(&source, &body).unwrap();
        let sha = sha256(&source).unwrap();
        let target = dir.join("cache/makase.gguf");
        fetch(&format!("file://{}", source.display()), &sha, 40_000, &target, &mut |_, _| {}).unwrap();
        assert!(is_model(&target, &sha, 40_000, true));
        (dir, target, sha, 40_000)
    }

    fn mode(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    fn chmod(path: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[test]
    fn a_download_leaves_everything_closed_to_others() {
        let (dir, target, ..) = cached("modes");
        assert_eq!(mode(target.parent().unwrap()), 0o700);
        for file in [target.clone(), stamp_path(&target), lock_path(&target)] {
            assert_eq!(mode(&file), 0o600, "{}", file.display());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A stamp that says the file is a model it is not. If it is trusted,
    /// the wrong model passes.
    fn forge(target: &Path, sha: &str) {
        let (file, _) = cache::open(target).unwrap();
        write_stamp(target, sha, &Mark::of(&file).unwrap());
    }

    #[test]
    fn a_stamp_is_trusted_only_where_nobody_else_could_write() {
        let (dir, target, _, bytes) = cached("trust");
        let other = "1".repeat(64);
        // The stamp is what is_model goes by, so this one passes. The tests
        // below change one thing each, and the file is read again.
        forge(&target, &other);
        assert!(is_model(&target, &other, bytes, true));

        let folder = target.parent().unwrap();
        for open in [0o775, 0o777] {
            forge(&target, &other);
            chmod(folder, open);
            assert!(!is_model(&target, &other, bytes, true), "the folder was {open:o}");
            assert_eq!(mode(folder), 0o700);
        }
        forge(&target, &other);
        chmod(&stamp_path(&target), 0o666);
        assert!(!is_model(&target, &other, bytes, true), "anyone could write the stamp");
        assert_eq!(mode(&stamp_path(&target)), 0o600);

        chmod(&target, 0o666);
        forge(&target, &other);
        chmod(&target, 0o666);
        assert!(!is_model(&target, &other, bytes, true), "anyone could write the model");
        assert_eq!(mode(&target), 0o600);

        // A stamp that is a link to one somebody else can change.
        forge(&target, &other);
        let moved = dir.join("stamp");
        std::fs::rename(stamp_path(&target), &moved).unwrap();
        std::os::unix::fs::symlink(&moved, stamp_path(&target)).unwrap();
        assert!(!is_model(&target, &other, bytes, true), "the stamp is a link");
        assert!(!std::fs::symlink_metadata(stamp_path(&target)).unwrap().file_type().is_symlink());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stamp_from_an_earlier_release_is_checked_once_and_replaced() {
        let (dir, target, sha, bytes) = cached("oldstamp");
        let meta = std::fs::metadata(&target).unwrap();
        let modified = meta.modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        // As 0.4.2 wrote it, and naming the wrong model.
        let other = "1".repeat(64);
        std::fs::write(stamp_path(&target), format!("{other} {bytes} {modified}\n")).unwrap();
        chmod(&stamp_path(&target), 0o644);
        assert!(!is_model(&target, &other, bytes, true));
        assert!(std::fs::read_to_string(stamp_path(&target)).unwrap().starts_with(&sha));
        assert_eq!(mode(&stamp_path(&target)), 0o600);
        assert!(is_model(&target, &sha, bytes, true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_model_swapped_with_its_time_set_back_is_read_again() {
        let (dir, target, sha, bytes) = cached("setback");
        let time = std::fs::metadata(&target).unwrap().modified().unwrap();
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&target, vec![6u8; bytes as usize]).unwrap();
        std::fs::File::options().write(true).open(&target).unwrap().set_modified(time).unwrap();
        assert!(!is_model(&target, &sha, bytes, true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_model_closed_to_others_while_it_is_read_is_still_the_model() {
        // Two that start together after an update both find a file others can
        // read. The one that closes it changes it under the other.
        let (dir, target, sha, bytes) = cached("together");
        let _ = std::fs::remove_file(stamp_path(&target));
        let stop = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                for _ in 0..3 {
                    std::thread::sleep(Duration::from_millis(3));
                    chmod(&target, 0o600);
                }
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
            });
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                assert!(is_model(&target, &sha, bytes, false));
            }
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_link_is_never_a_model_and_a_download_replaces_it() {
        let (dir, target, sha, bytes) = cached("link");
        let real = dir.join("real.gguf");
        std::fs::rename(&target, &real).unwrap();
        std::os::unix::fs::symlink(&real, &target).unwrap();
        assert!(!is_model(&target, &sha, bytes, true) && !is_model(&target, &sha, bytes, false));
        assert_eq!(state_of(&target, (&sha, bytes), &[]), ModelState::Missing);
        // Links are also where the download and its lock go.
        let bait = dir.join("bait");
        std::fs::write(&bait, "mine").unwrap();
        std::os::unix::fs::symlink(&bait, part_path(&target, &sha)).unwrap();
        let url = format!("file://{}", dir.join("source.bin").display());
        fetch(&url, &sha, bytes, &target, &mut |_, _| {}).unwrap();
        assert!(is_model(&target, &sha, bytes, true));
        assert!(!std::fs::symlink_metadata(&target).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&bait).unwrap(), "mine");
        assert_eq!(std::fs::metadata(&real).unwrap().len(), bytes);

        std::fs::remove_file(lock_path(&target)).unwrap();
        std::os::unix::fs::symlink(&bait, lock_path(&target)).unwrap();
        std::fs::remove_file(&target).unwrap();
        assert!(fetch(&url, &sha, bytes, &target, &mut |_, _| {}).unwrap_err().contains("lock"));
        assert_eq!(std::fs::read_to_string(&bait).unwrap(), "mine");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_behind_a_link_holds_no_model() {
        let (dir, target, sha, bytes) = cached("linkdir");
        let folder = target.parent().unwrap();
        let elsewhere = dir.join("elsewhere");
        std::fs::rename(folder, &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, folder).unwrap();
        assert!(!is_model(&target, &sha, bytes, true));
        let url = format!("file://{}", dir.join("source.bin").display());
        let why = fetch(&url, &sha, bytes, &target, &mut |_, _| {}).unwrap_err();
        assert!(why.contains("is a link"), "{why}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_download_that_sends_too_much_is_stopped() {
        let dir = scratch("toobig");
        let source = dir.join("source.bin");
        std::fs::write(&source, vec![3u8; 80_000]).unwrap();
        let target = dir.join("makase.gguf");
        // The file behind the address is larger than the model is said to be.
        let error = fetch(&format!("file://{}", source.display()), &"0".repeat(64), 50_000, &target, &mut |_, _| {}).unwrap_err();
        assert!(error.contains("stopped") && !target.exists(), "{error}");
        assert!(std::fs::metadata(part_path(&target, &"0".repeat(64))).map(|m| m.len()).unwrap_or(0) <= 50_000, "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn releases_are_compared_as_numbers() {
        let listing = "aaa\trefs/tags/v0.2.0\nbbb\trefs/tags/v0.2.1\nccc\trefs/tags/v0.10.0\nddd\trefs/tags/v0.9.9\neee\trefs/tags/vnext\nfff\trefs/tags/v1.0.0-rc1\n";
        assert_eq!(newest_release(listing).as_deref(), Some("0.10.0"));
        assert_eq!(newest_release(""), None);
        assert!(version("0.10.0") > version("0.9.9") && version("v1.2.3") == Some((1, 2, 3)));
        assert_eq!((version("1.2"), version("1.2.3.4"), version("1.2.x")), (None, None, None));

        let this = env!("CARGO_PKG_VERSION");
        let known = |newest: &str| Updates {
            newest: Some(newest.into()),
            ..Updates::default()
        };
        assert_eq!(newer_than_this(&known("999.0.0")).as_deref(), Some("999.0.0"));
        assert_eq!(newer_than_this(&known(this)), None);
        assert_eq!(newer_than_this(&known("0.0.1")), None);
        assert_eq!(newer_than_this(&Updates::default()), None);
    }

    #[test]
    fn the_look_for_a_release_is_daily_and_can_be_turned_off() {
        use crate::system::fake::temp_paths;
        let day = CHECK_EVERY;
        let never = Updates::default();
        assert!(check_is_due(&never, 10 * day));
        let checked = Updates {
            checked: 10 * day,
            tried: 10 * day,
            ..Updates::default()
        };
        assert!(!check_is_due(&checked, 10 * day + day - 1));
        assert!(check_is_due(&checked, 11 * day));
        // One that failed is tried again in an hour, not at once.
        let failed = Updates {
            checked: 0,
            tried: 10 * day,
            ..Updates::default()
        };
        assert!(!check_is_due(&failed, 10 * day + 60));
        assert!(check_is_due(&failed, 10 * day + RETRY_AFTER));
        let off = Updates { off: true, ..Updates::default() };
        assert!(!check_is_due(&off, 10 * day));

        // What was learned is kept between runs, in a file only the user can read.
        let paths = temp_paths();
        change_updates(&paths, |state| {
            state.newest = Some("999.0.0".into());
            state.told = Some("999.0.0".into());
        });
        assert_eq!(known_update(&paths).as_deref(), Some("999.0.0"));
        assert_eq!(read_updates(&paths).told.as_deref(), Some("999.0.0"));
        assert_eq!(mode(&paths.state_dir.join("updates.json")), 0o600);
    }

    #[test]
    fn the_command_link_is_only_touched_when_it_is_ours() {
        use crate::system::fake::temp_paths;
        use std::os::unix::fs::symlink;
        let paths = temp_paths();
        let plugin = paths.omarchy_dir.join("plugins").join(SELF_PANEL);
        let exe = plugin.join("bin/makase");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "binary").unwrap();
        let link = cli_link(&paths);
        let target = || std::fs::read_link(&link).ok();

        // Nothing there: the link is made.
        link_step(&quiet(), &paths, &exe);
        assert_eq!(target(), Some(exe.clone()));

        // A link to some other program is left alone, here and on removal.
        let other = paths.home.join("tools/makase");
        std::fs::remove_file(&link).unwrap();
        symlink(&other, &link).unwrap();
        link_step(&quiet(), &paths, &exe);
        assert_eq!(target(), Some(other.clone()));
        let sys = crate::system::fake::FakeSystem::default();
        remove(&quiet(), &sys, &paths, None, &exe).unwrap();
        assert_eq!(target(), Some(other.clone()));

        // Unless the user asks for it.
        link_step(&Options { link: true, ..quiet() }, &paths, &exe);
        assert_eq!(target(), Some(exe.clone()));

        // A link into the plugin folder from an older layout is ours to move.
        std::fs::remove_file(&link).unwrap();
        symlink(plugin.join("makase-old"), &link).unwrap();
        link_step(&quiet(), &paths, &exe);
        assert_eq!(target(), Some(exe.clone()));

        // A real file is never replaced or removed.
        std::fs::remove_file(&link).unwrap();
        std::fs::write(&link, "someone's script").unwrap();
        link_step(&Options { link: true, ..quiet() }, &paths, &exe);
        remove(&quiet(), &sys, &paths, None, &exe).unwrap();
        assert_eq!(std::fs::read_to_string(&link).unwrap(), "someone's script");

        // Our own link goes when Makase is removed. A binary outside the
        // plugin folder removes a link only if it points at that binary.
        std::fs::remove_file(&link).unwrap();
        symlink(&exe, &link).unwrap();
        remove(&quiet(), &sys, &paths, None, &paths.home.join("elsewhere/makase")).unwrap();
        assert_eq!(target(), Some(exe.clone()));
        remove(&quiet(), &sys, &paths, None, &exe).unwrap();
        assert_eq!(target(), None);
    }

    #[cfg(unix)]
    #[test]
    fn the_launcher_entry_and_icon_are_only_touched_when_they_are_ours() {
        use crate::system::fake::{temp_paths, FakeSystem};
        use std::os::unix::fs::{symlink, MetadataExt};
        let paths = temp_paths();
        let plugin = paths.omarchy_dir.join("plugins").join(SELF_PANEL);
        let exe = plugin.join("bin/makase");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "binary").unwrap();
        let entry = paths.app_entry();
        let icon = paths.app_icon();
        let sys = FakeSystem::default();

        // A build outside the plugin folder writes nothing.
        app_step(&quiet(), &paths, &paths.home.join("elsewhere/makase"));
        assert!(!entry.exists() && !icon.exists() && !paths.data_dir.exists());

        // Install creates both with the expected content and modes.
        app_step(&quiet(), &paths, &exe);
        let text = std::fs::read_to_string(&entry).unwrap();
        for line in [
            "Type=Application",
            "Terminal=false",
            "Exec=omarchy-shell shell toggle io.github.itsthecsguy.makase",
            "Icon=makase",
            "X-Makase-Managed=true",
        ] {
            assert!(text.lines().any(|l| l == line), "{line} missing from {text}");
        }
        assert_eq!(std::fs::read(&icon).unwrap(), APP_ICON.as_bytes());
        assert!(std::fs::read_to_string(&icon).unwrap().contains(ICON_MARKER));
        assert_eq!((mode(&entry), mode(&icon)), (0o755, 0o644));
        let names = |dir: &Path| {
            let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
            names.sort();
            names
        };
        assert_eq!(names(entry.parent().unwrap()), ["makase.desktop"]);
        assert_eq!(names(icon.parent().unwrap()), ["makase.svg"]);

        // A second run writes nothing: same inode and modification time.
        let mark = |path: &Path| {
            let meta = std::fs::metadata(path).unwrap();
            (meta.ino(), meta.modified().unwrap())
        };
        let before = (mark(&entry), mark(&icon));
        app_step(&quiet(), &paths, &exe);
        assert_eq!((mark(&entry), mark(&icon)), before);

        // Files from an older Makase carrying the markers are refreshed.
        std::fs::write(&entry, "[Desktop Entry]\nName=Old\nX-Makase-Managed=true\n").unwrap();
        std::fs::write(&icon, format!("<svg>{ICON_MARKER}</svg>")).unwrap();
        chmod(&entry, 0o644);
        chmod(&icon, 0o600);
        app_step(&quiet(), &paths, &exe);
        assert_eq!(std::fs::read_to_string(&entry).unwrap(), APP_ENTRY);
        assert_eq!(std::fs::read(&icon).unwrap(), APP_ICON.as_bytes());
        assert_eq!((mode(&entry), mode(&icon)), (0o755, 0o644));

        // An unmarked desktop entry is the user's. A marker in another key
        // does not make it ours.
        let foreign = "[Desktop Entry]\nName=Mine\nComment=X-Makase-Managed=true\n";
        std::fs::write(&entry, foreign).unwrap();
        app_step(&quiet(), &paths, &exe);
        assert_eq!(std::fs::read_to_string(&entry).unwrap(), foreign);
        remove(&quiet(), &sys, &paths, None, &exe).unwrap();
        assert_eq!(std::fs::read_to_string(&entry).unwrap(), foreign);
        assert!(!icon.exists());

        // A foreign regular icon is left alone too, and our own entry still
        // goes on removal.
        std::fs::remove_file(&entry).unwrap();
        std::fs::write(&icon, "<svg>mine</svg>").unwrap();
        app_step(&quiet(), &paths, &exe);
        assert_eq!(std::fs::read_to_string(&icon).unwrap(), "<svg>mine</svg>");
        assert_eq!(std::fs::read_to_string(&entry).unwrap(), APP_ENTRY);
        remove(&quiet(), &sys, &paths, None, &exe).unwrap();
        assert!(!entry.exists());
        assert_eq!(std::fs::read_to_string(&icon).unwrap(), "<svg>mine</svg>");

        // Symlinks at either path are preserved, and nothing behind them
        // changes.
        let (entry_target, icon_target) = (paths.home.join("my-entry.desktop"), paths.home.join("my-icon.svg"));
        std::fs::write(&entry_target, "mine").unwrap();
        std::fs::write(&icon_target, "mine").unwrap();
        std::fs::remove_file(&entry).ok();
        std::fs::remove_file(&icon).unwrap();
        symlink(&entry_target, &entry).unwrap();
        symlink(&icon_target, &icon).unwrap();
        app_step(&quiet(), &paths, &exe);
        assert!(std::fs::symlink_metadata(&entry).unwrap().file_type().is_symlink());
        assert!(std::fs::symlink_metadata(&icon).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&entry_target).unwrap(), "mine");
        assert_eq!(std::fs::read_to_string(&icon_target).unwrap(), "mine");
        remove(&quiet(), &sys, &paths, None, &exe).unwrap();
        assert!(std::fs::symlink_metadata(&entry).unwrap().file_type().is_symlink());
        assert!(std::fs::symlink_metadata(&icon).unwrap().file_type().is_symlink());
        std::fs::remove_file(&entry).unwrap();
        std::fs::remove_file(&icon).unwrap();

        // Removal deletes our own files even from a binary outside the plugin
        // folder, and leaves the shared folders.
        app_step(&quiet(), &paths, &exe);
        remove(&quiet(), &sys, &paths, None, &paths.home.join("elsewhere/makase")).unwrap();
        assert!(!entry.exists() && !icon.exists());
        assert!(entry.parent().unwrap().is_dir() && icon.parent().unwrap().is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn stale_launcher_temp_files_are_cleaned_up() {
        use crate::system::fake::temp_paths;
        let paths = temp_paths();
        let entry = paths.app_entry();
        let stale = entry.with_file_name(".makase.desktop.makase-123-9.new");
        let fresh = entry.with_file_name(".makase.desktop.makase-123-10.new");
        let other = entry.with_file_name(".someone-else.new");
        std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
        std::fs::write(&stale, "left by a crashed run").unwrap();
        std::fs::write(&fresh, "still being written").unwrap();
        std::fs::write(&other, "not Makase's temp file").unwrap();
        let old = std::time::SystemTime::now() - Duration::from_secs(60 * 60 + 1);
        std::fs::File::options().write(true).open(&stale).unwrap().set_modified(old).unwrap();

        write_beside(&entry, APP_ENTRY.as_bytes(), 0o755).unwrap();

        assert_eq!(std::fs::read_to_string(&entry).unwrap(), APP_ENTRY);
        assert!(!stale.exists());
        assert!(fresh.exists() && other.exists());
        let _ = std::fs::remove_file(&fresh);
        let _ = std::fs::remove_file(&other);
        let _ = std::fs::remove_file(&entry);
    }

    #[test]
    fn the_command_and_the_plugin_folder_are_found_from_the_binary() {
        let plugin = scratch("layout").join("plugins").join(SELF_PANEL);
        let launcher = plugin.join("bin/makase");
        let binary = plugin.join("bin/aarch64/makase");
        std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
        std::fs::write(&binary, "binary").unwrap();

        // No script beside the processor folders: the binary is the command.
        assert_eq!(command_of(&binary), binary);
        assert_eq!(folder_of(&binary), None);

        std::fs::write(&launcher, "#!/bin/sh").unwrap();
        std::fs::write(plugin.join("manifest.json"), "{}").unwrap();
        assert_eq!(command_of(&binary), launcher);
        assert_eq!(folder_of(&binary), Some(plugin.as_path()));

        // A release through 0.3.1 had the binary where the script is now.
        assert_eq!(command_of(&launcher), launcher);
        assert_eq!(folder_of(&launcher), Some(plugin.as_path()));

        // A build in a checkout is not in a plugin folder.
        let built = plugin.join("target/release/makase");
        assert_eq!(command_of(&built), built);
        assert_eq!(folder_of(&plugin.join("checkout/target/release/makase")), None);
    }

    #[test]
    fn a_second_download_waits_for_the_first() {
        let dir = scratch("lock");
        let source = dir.join("source.bin");
        let body = vec![7u8; 50_000];
        std::fs::write(&source, &body).unwrap();
        let sha = sha256(&source).unwrap();
        let url = format!("file://{}", source.display());
        let target = dir.join("makase.gguf");

        // Stand in for a download already running: hold the lock, then put
        // the finished file in place and let go.
        let held = std::fs::File::create(dir.join("makase.gguf.lock")).unwrap();
        assert!(held.try_lock().is_ok());
        let (finished, from) = (target.clone(), source.clone());
        let first = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(600));
            std::fs::copy(from, finished).unwrap();
            drop(held);
        });
        let mut calls = 0;
        // A wrong address proves the waiting side never downloads anything itself.
        let nowhere = format!("file://{}", dir.join("nothing-here").display());
        fetch(&nowhere, &sha, body.len() as u64, &target, &mut |_, _| calls += 1).unwrap();
        first.join().unwrap();
        assert!(calls >= 2, "{calls}");
        assert_eq!(std::fs::read(&target).unwrap(), body);

        // With the lock free again, a download runs as usual.
        std::fs::remove_file(&target).unwrap();
        fetch(&url, &sha, body.len() as u64, &target, &mut |_, _| {}).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), body);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn quiet() -> Options {
        Options {
            model: false,
            key: None,
            json: true,
            auto: false,
            no_key: false,
            replace: false,
            key_given: false,
            remove: false,
            link: false,
        }
    }

    #[test]
    fn the_key_is_bound_once_refused_when_taken_and_removed_again() {
        use crate::system::fake::{temp_paths, FakeSystem};
        let sys = FakeSystem::default();
        sys.reply("omarchy commands --all --json", include_str!("../tests/fixtures/commands-4.5.0.json"));
        lists(&sys, "SUPER + B  → Browser\tbrowser\t0\n");
        let paths = temp_paths();
        std::fs::write(paths.bindings(), "o.bind(\"SUPER + B\", \"Browser\", { launch = \"browser\" })\n").unwrap();

        assert_eq!(bind_key(&quiet(), "super+ctrl+m", &sys, &paths).unwrap(), None);
        let text = std::fs::read_to_string(paths.bindings()).unwrap();
        let line = format!("o.bind(\"SUPER + CTRL + M\", \"Makase\", {{ panel = \"{SELF_PANEL}\" }}) -- makase:");
        assert_eq!(text.matches(&line).count(), 1, "{text}");

        // `makase undo` right after an install does not take the key away.
        assert_eq!(apply::undo(&sys, &paths).unwrap_err(), "there is nothing to undo");
        assert_eq!(std::fs::read_to_string(paths.bindings()).unwrap(), text);

        // A second run changes nothing.
        lists(&sys, "SUPER + B  → Browser\tbrowser\t0\nSUPER CTRL + M  → Makase\n");
        assert_eq!(bind_key(&quiet(), "SUPER + CTRL + M", &sys, &paths).unwrap(), None);
        assert_eq!(std::fs::read_to_string(paths.bindings()).unwrap(), text);

        // A key that opens something else is left alone.
        assert_eq!(bind_key(&quiet(), "SUPER + B", &sys, &paths).unwrap().as_deref(), Some("Browser"));
        assert_eq!(std::fs::read_to_string(paths.bindings()).unwrap(), text);

        // Unless the user asks for it by name. The old binding is unbound first.
        let take = Options { replace: true, ..quiet() };
        assert_eq!(bind_key(&take, "SUPER + B", &sys, &paths).unwrap(), None);
        let taken = std::fs::read_to_string(paths.bindings()).unwrap();
        let line = format!("hl.unbind(\"SUPER + B\") o.bind(\"SUPER + B\", \"Makase\", {{ panel = \"{SELF_PANEL}\" }}) -- makase:");
        assert!(taken.contains(&line), "{taken}");
        // The line setup prints says that undo gives this one back.
        apply::undo(&sys, &paths).unwrap();
        assert_eq!(std::fs::read_to_string(paths.bindings()).unwrap(), text);
        std::fs::write(paths.bindings(), &text).unwrap();

        // Asking for another key by name moves the box to it.
        assert_eq!(bind_key(&moving(false), "SUPER + Y", &sys, &paths).unwrap(), None);
        let moved = std::fs::read_to_string(paths.bindings()).unwrap();
        assert!(moved.contains("o.bind(\"SUPER + Y\", \"Makase\"") && !moved.contains("SUPER + CTRL + M"), "{moved}");

        let model = paths.home.join("share/makase/makase.gguf");
        std::fs::create_dir_all(model.parent().unwrap()).unwrap();
        for file in [
            model.clone(),
            stamp_path(&model),
            part_path(&model, "abc"),
            PathBuf::from(format!("{}.lock", model.display())),
        ] {
            std::fs::write(file, "model").unwrap();
        }
        remove(&quiet(), &sys, &paths, Some(model.clone()), Path::new("/nowhere/makase")).unwrap();
        assert_eq!(
            std::fs::read_to_string(paths.bindings()).unwrap(),
            "o.bind(\"SUPER + B\", \"Browser\", { launch = \"browser\" })\n"
        );
        assert!(sys.ran(crate::system::fake::RELOAD));
        assert!(!model.exists() && !model.parent().unwrap().exists() && !paths.state_dir.exists());
    }

    /// A desktop with its own bindings and nothing on SUPER + CTRL + M.
    fn desktop() -> (crate::system::fake::FakeSystem, Paths) {
        let sys = crate::system::fake::FakeSystem::default();
        sys.reply("omarchy commands --all --json", include_str!("../tests/fixtures/commands-4.5.0.json"));
        lists(&sys, "SUPER + B  → Browser\nSUPER + G  → Games\n");
        let paths = crate::system::fake::temp_paths();
        std::fs::write(paths.bindings(), "-- mine\n").unwrap();
        (sys, paths)
    }

    fn bindings(paths: &Paths) -> String {
        std::fs::read_to_string(paths.bindings()).unwrap()
    }

    /// What the file has on a key, read line by line the way Hyprland gets it.
    fn does(text: &str, keys: &str) -> Vec<String> {
        let mut does = Vec::new();
        for line in text.lines().filter(|line| !line.starts_with("--")) {
            if (line.contains("unbind(") || line.contains("rebind(")) && line.contains(keys) {
                does.clear();
            }
            let bind = format!("bind(\"{keys}\", \"");
            let bound = line.split(&bind).skip(1);
            does.extend(bound.map(|rest| rest.split('"').next().unwrap().to_string()));
        }
        does
    }

    fn opens(paths: &Paths, keys: &str) -> bool {
        does(&bindings(paths), keys) == ["Makase"]
    }

    fn lists(sys: &crate::system::fake::FakeSystem, list: &str) {
        sys.reply("omarchy menu keybindings --print", list);
    }

    fn moving(replace: bool) -> Options {
        Options {
            replace,
            key_given: true,
            ..quiet()
        }
    }

    /// Runs `makase setup --key`, with `--replace` or without.
    fn choose(keys: &str, replace: bool, sys: &dyn System, paths: &Paths) {
        assert_eq!(bind_key(&moving(replace), keys, sys, paths).unwrap(), None, "{keys}");
    }

    /// Unbinds a key the way a request in the box does.
    fn unbind(keys: &str, sys: &dyn System, paths: &Paths) {
        let catalog = Catalog::load(sys).unwrap();
        let Outcome::Plan(plan) = plan::build(&plan::new_id(), &[Action::Unbind { keys: keys.into() }], &catalog, sys, paths).unwrap() else {
            panic!()
        };
        apply::apply(&plan, sys, paths).unwrap();
    }

    /// Lists what the keys do by what is in the file now, as Omarchy does.
    struct Live<'a>(&'a crate::system::fake::FakeSystem, &'a Paths);

    impl System for Live<'_> {
        fn run(&self, program: &str, args: &[String]) -> std::io::Result<system::Output> {
            if program == "omarchy" && args[0] == "menu" {
                let does = in_force(self.1).into_iter().filter(|(_, does)| !does.is_empty());
                let list: String = does.map(|(keys, does)| format!("{keys}  → {does}\n")).collect();
                lists(self.0, &list);
            }
            self.0.run(program, args)
        }
    }

    /// The keys that open the box, for every line that binds one.
    fn box_keys(paths: &Paths) -> Vec<String> {
        let text = bindings(paths);
        let keys = places_in(&text, paths).unwrap().into_iter().filter(|place| place.opens_box).filter_map(|place| place.key);
        keys.filter(|key| !does(&text, key).is_empty()).collect()
    }

    #[test]
    fn what_had_a_key_before_it_was_unbound_does_not_come_back_beside_the_box() {
        let (sys, paths) = desktop();
        bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
        unbind("SUPER + B", &sys, &paths);
        lists(&sys, "SUPER + G  → Games\n");
        choose("SUPER + B", false, &sys, &paths);
        assert_eq!(apply::undo(&sys, &paths).unwrap(), "Unbind SUPER + B");
        let line = format!("hl.unbind(\"SUPER + B\") o.bind(\"SUPER + B\", \"Makase\", {{ panel = \"{SELF_PANEL}\" }}) -- makase:");
        assert!(bindings(&paths).starts_with(&format!("-- mine\n{line}")), "{}", bindings(&paths));
        assert_eq!(bindings(&paths).lines().count(), 2);
    }

    const OWN: &str = "o.bind(\"SUPER + B\", \"Browser\", { omarchy = \"browser\" })\no.bind(\"SUPER + G\", \"Games\", { launch = \"games\" })\n";
    const KEYS: [(&str, &str); 4] = [(DEFAULT_KEY, ""), ("SUPER + B", "Browser"), ("SUPER + G", "Games"), ("SUPER + Y", "")];

    /// What each key does, read line by line the way Hyprland gets it. What
    /// Omarchy binds comes first, unless the file has it.
    fn in_force(paths: &Paths) -> Vec<(&'static str, String)> {
        let text = bindings(paths);
        let text = if text.contains("\"Browser\"") { text } else { format!("{OWN}{text}") };
        KEYS.iter().map(|(keys, _)| (*keys, does(&text, keys).join(" and "))).collect()
    }

    #[test]
    fn every_short_run_of_key_changes_and_undos_does_what_it_says() {
        // All runs of four steps pass as well, and take a few minutes.
        let [m, b, g, y] = KEYS.map(|(keys, _)| keys);
        let mut runs: Vec<Vec<&str>> = vec![vec![]];
        for _ in 0..3 {
            runs = runs
                .iter()
                .flat_map(|run| [m, b, g, y, "unbind", "undo"].map(|step| [run.as_slice(), &[step]].concat()))
                .collect();
        }
        runs.extend([
            vec![b, g, "undo", "undo", "undo"],
            vec![b, g, b, "undo", "undo", "undo"],
            vec![b, "unbind", g, "undo", "undo", "undo"],
            vec![b, g, m, "undo"],
            vec![b, g, y, "undo"],
            vec!["unbind", b, "undo", "undo"],
            vec!["unbind", b, y, "undo", "undo"],
        ]);
        let own = OWN.replacen("o.bind(", "o.rebind(", 1);
        for (run, own) in runs.iter().flat_map(|run| [(run, "-- mine\n"), (run, &own)]) {
            let (fake, paths) = desktop();
            let sys = Live(&fake, &paths);
            std::fs::write(paths.bindings(), own).unwrap();
            bind_key(&quiet(), m, &sys, &paths).unwrap();
            // The key of the box, and for each change that undo can reach the
            // one it gave the box and the one before.
            let mut has = Some(m);
            let mut changes: Vec<(Option<&str>, Option<&str>)> = Vec::new();
            for step in run {
                let before = in_force(&paths);
                match (*step, has) {
                    ("undo", _) => {
                        let undone = changes.pop();
                        assert_eq!(apply::undo(&sys, &paths).is_ok(), undone.is_some(), "{run:?}");
                        has = undone.filter(|(gave, _)| *gave == has).map_or(has, |(_, had)| had);
                    }
                    ("unbind", None) => {}
                    ("unbind", Some(keys)) => {
                        unbind(keys, &sys, &paths);
                        changes.push((None, has));
                        has = None;
                    }
                    (keys, _) => {
                        choose(keys, true, &sys, &paths);
                        // A move to a free key leaves no way back to the others.
                        if before.contains(&(keys, String::new())) {
                            changes.retain(|(gave, _)| gave.is_none());
                        } else if has != Some(keys) {
                            changes.push((Some(keys), has));
                        }
                        has = Some(keys);
                    }
                }
                let wants = KEYS.map(|(keys, does)| match has {
                    Some(has) if has == keys => (keys, "Makase".to_string()),
                    _ if changes.contains(&(None, Some(keys))) => (keys, String::new()),
                    _ => (keys, does.to_string()),
                });
                assert_eq!(in_force(&paths), wants, "{run:?}\n{}", bindings(&paths));
            }
            let _ = std::fs::remove_dir_all(paths.home.parent().unwrap());
        }
    }

    #[test]
    fn undo_leaves_a_line_the_user_wrote_on_the_old_key_alone() {
        let ask = |keys: &str| format!("o.bind(\"{keys}\", \"Ask\", {{ panel = \"{SELF_PANEL}\" }})");
        for (by_hand, is_undone) in [
            // These say nothing about the old key.
            (ask("SUPER + A"), true),
            ("hl.unbind(\"SUPER + code:11\")".to_string(), true),
            // These do, or may.
            (ask(DEFAULT_KEY), false),
            ("o.bind(\"CTRL + SUPER + M\", \"Music\", {})".into(), false),
            ("o.rebind(\"SUPER + CTRL + M\", \"Music\", \"music\")".into(), false),
            ("o.bind_toggle(\"SUPER + CTRL + M\", \"Music\", \"music\")".into(), false),
            ("local mod = \"SUPER\" o.bind(mod .. \" + CTRL + M\", \"Music\", {})".into(), false),
            ("if laptop then hl.unbind(\"SUPER + CTRL + M\") end".into(), false),
            ("for n = 1, 9 do hl.unbind(\"SUPER + \" .. n) end".into(), false),
        ] {
            let (sys, paths, text) = took_over();
            let before = format!("{text}{by_hand}\n");
            std::fs::write(paths.bindings(), &before).unwrap();
            if is_undone {
                apply::undo(&sys, &paths).unwrap();
                assert!(bindings(&paths).starts_with(&format!("-- mine\n{by_hand}\n")) && opens(&paths, DEFAULT_KEY), "{by_hand}");
            } else {
                let why = apply::undo(&sys, &paths).unwrap_err();
                assert!(why.contains("bindings.lua: what SUPER + CTRL + M does has changed at line 3"), "{why}");
                assert_eq!(bindings(&paths), before);
            }
        }
        // Only the list of bindings has it, from another file.
        let (sys, paths, text) = took_over();
        lists(&sys, "SUPER + B  → Makase\nSUPER CTRL + M  → Music\n");
        assert!(apply::undo(&sys, &paths).unwrap_err().contains("what SUPER + CTRL + M does has changed"));
        assert_eq!(bindings(&paths), text);
    }

    #[test]
    fn undo_is_not_misled_by_a_copy_of_the_line_in_a_comment() {
        let (sys, paths, text) = took_over();
        let line = text.lines().last().unwrap();
        std::fs::write(paths.bindings(), format!("-- mine\n-- {line}\n{line}\n")).unwrap();
        apply::undo(&sys, &paths).unwrap();
        assert!(
            bindings(&paths).starts_with(&format!("-- mine\n-- {line}\no.bind(\"{DEFAULT_KEY}\"")),
            "{}",
            bindings(&paths)
        );
        assert_eq!(bindings(&paths).lines().count(), 3);
    }

    #[test]
    fn a_key_that_does_something_else_as_well_is_not_the_boxes() {
        for (by_hand, list) in [
            ("o.rebind(\"SUPER + CTRL + M\", \"Music\", \"music\")", "SUPER CTRL + M  → Music\n"),
            ("o.bind(\"SUPER + CTRL + M\", \"Music\", \"music\")", "SUPER CTRL + M  → Makase\nSUPER CTRL + M  → Music\n"),
            (
                "local mod = \"SUPER\" o.bind(mod .. \" + CTRL + M\", \"Music\", \"music\")",
                "SUPER CTRL + M  → Makase\nSUPER CTRL + M  → Music\n",
            ),
        ] {
            let (sys, paths) = desktop();
            bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
            let before = format!("{}{by_hand}\n", bindings(&paths));
            std::fs::write(paths.bindings(), &before).unwrap();
            lists(&sys, list);
            assert_eq!(bind_key(&moving(false), DEFAULT_KEY, &sys, &paths).unwrap().as_deref(), Some("Music"));
            assert_eq!(bindings(&paths), before);
            choose(DEFAULT_KEY, true, &sys, &paths);
            assert!(opens(&paths, DEFAULT_KEY) && bindings(&paths).starts_with(&before), "{}", bindings(&paths));
            apply::undo(&sys, &paths).unwrap();
            assert_eq!(bindings(&paths), before);
        }
        // Let go of in words Makase cannot read, so the list has nothing on it.
        let (sys, paths) = desktop();
        bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
        std::fs::write(paths.bindings(), format!("{}local off = hl.unbind off(\"SUPER + CTRL + M\")\n", bindings(&paths))).unwrap();
        choose(DEFAULT_KEY, false, &sys, &paths);
        assert!(bindings(&paths).lines().last().unwrap().contains(SELF_PANEL), "{}", bindings(&paths));
        // The other one can be Omarchy's, which the file does not show.
        let (sys, paths) = desktop();
        let ask = |keys: &str| format!("o.bind(\"{keys}\", \"Ask\", {{ panel = \"{SELF_PANEL}\" }})\n");
        std::fs::write(paths.bindings(), ask("SUPER + B")).unwrap();
        lists(&sys, "SUPER + B  → Browser\nSUPER + B  → Ask\n");
        assert_eq!(bind_key(&moving(false), "SUPER + B", &sys, &paths).unwrap().as_deref(), Some("Browser"));
        choose("SUPER + B", true, &sys, &paths);
        assert!(opens(&paths, "SUPER + B"));
        // A line of the user's that opens the box, under a name of its own.
        let (sys, paths) = desktop();
        let ask = format!("local function key(k) o.bind(k, \"x\", \"x\") end\no.bind(\"SUPER + A\", \"Ask\", {{ panel = \"{SELF_PANEL}\" }})\n");
        std::fs::write(paths.bindings(), &ask).unwrap();
        lists(&sys, "SUPER + A  → Ask\n");
        choose("SUPER + A", false, &sys, &paths);
        assert_eq!(bindings(&paths), ask);
        // One that the user wrote stays, and is named.
        let (sys, paths) = desktop();
        let ask = format!("o.rebind(\"SUPER + A\", \"Ask\", {{ panel = \"{SELF_PANEL}\" }})\n");
        std::fs::write(paths.bindings(), &ask).unwrap();
        bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
        remove(&quiet(), &sys, &paths, None, Path::new("/nowhere/makase")).unwrap();
        assert_eq!((bindings(&paths), box_keys(&paths)), (ask, vec!["SUPER + A".to_string()]));
    }

    #[test]
    fn a_key_is_the_same_however_it_is_spelled() {
        for (keys, again) in [
            ("super+pgup", "SUPER + Page_Up"),
            ("super+pgdn", "super+pagedown"),
            ("super+capslock", "SUPER + Caps_Lock"),
            ("shift+super+y", "super+shift+y"),
        ] {
            let (sys, paths) = desktop();
            bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
            choose(keys, false, &sys, &paths);
            let after = bindings(&paths);
            assert_eq!(box_keys(&paths).len(), 1, "{after}");
            assert!(bind::same_chord(&box_keys(&paths)[0], &bind::normal_form(keys).unwrap()), "{after}");
            lists(&sys, &format!("{}  → Makase\n", box_keys(&paths)[0]));
            choose(again, false, &sys, &paths);
            assert_eq!(bindings(&paths), after);
        }
    }

    #[test]
    fn a_key_change_lands_whole_or_not_at_all() {
        let (sys, paths) = desktop();
        bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
        let first = bindings(&paths);
        // With no journal to write to, there would be no way back.
        std::fs::remove_file(paths.journal()).unwrap();
        std::fs::create_dir_all(paths.journal()).unwrap();
        for keys in ["SUPER + B", "SUPER + Y"] {
            assert!(bind_key(&moving(true), keys, &sys, &paths).unwrap_err().ends_with("The change was undone"));
            assert_eq!(bindings(&paths).lines().last(), first.lines().last());
            assert_eq!(bindings(&paths).lines().count(), 2);
        }
        // Hyprland does not like it. The old key works as before.
        std::fs::remove_dir(paths.journal()).unwrap();
        sys.once(crate::system::fake::RELOAD, "ok\n\n\nbindings.lua:2: no\n");
        assert!(bind_key(&moving(true), "SUPER + B", &sys, &paths).unwrap_err().contains("taken back out"));
        assert_eq!(bindings(&paths), first);
    }

    #[test]
    fn a_first_setup_goes_on_when_the_key_cannot_be_bound() {
        let (sys, paths) = desktop();
        let auto = Options {
            auto: true,
            key: Some(DEFAULT_KEY.into()),
            ..quiet()
        };
        let told = || sys.calls.borrow().iter().filter(|call| call.starts_with("notify-send")).cloned().collect::<Vec<_>>();
        std::fs::write(paths.bindings(), "x = {\n").unwrap();
        // The rest of setup went through, so what comes after it does too.
        for _ in 0..2 {
            set_up(&auto, &sys, &paths).unwrap();
            assert!(!key_marker(&paths).exists());
        }
        assert_eq!(bindings(&paths), "x = {\n");
        // Said once, not at every login.
        assert_eq!(told().len(), 1);
        assert!(told()[0].contains("Makase needs a key") && told()[0].contains("Lua error"), "{:?}", told());
        // The file is put right, and the next login binds the key.
        std::fs::write(paths.bindings(), "-- mine\n").unwrap();
        set_up(&auto, &sys, &paths).unwrap();
        assert!(opens(&paths, DEFAULT_KEY) && told()[1].contains("Makase is installed"));
        let after = bindings(&paths);
        set_up(&auto, &sys, &paths).unwrap();
        assert_eq!((bindings(&paths), told().len()), (after, 2));

        // A user who types the command gets the error at once.
        std::fs::remove_file(key_marker(&paths)).unwrap();
        std::fs::write(paths.bindings(), "x = {\n").unwrap();
        assert!(set_up(&Options { auto: false, ..auto }, &sys, &paths).is_err() && told().len() == 2);
    }

    #[test]
    fn turning_the_look_off_during_a_look_keeps_it_off() {
        let (sys, paths) = desktop();
        change_updates(&paths, |state| state.told = Some("0.4.0".into()));
        // `updates off` is typed while another process writes its notes.
        let (started, wait) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let paths = &paths;
            scope.spawn(move || {
                change_updates(paths, |state| {
                    started.send(()).unwrap();
                    std::thread::sleep(Duration::from_millis(100));
                    state.tried = 5;
                })
            });
            wait.recv().unwrap();
            assert_eq!(change_updates(paths, |state| state.off = true).tried, 5);
        });
        let state = note_look(&paths, 500, Some("a\trefs/tags/v9.9.9\n"));
        assert!(state.off && read_updates(&paths).off);
        assert_eq!(
            (state.checked, state.tried, state.newest.as_deref(), state.told.as_deref()),
            (500, 500, Some("9.9.9"), Some("0.4.0"))
        );
        notify_of_update(&sys, &paths);
        assert!(sys.calls.borrow().is_empty());
        assert!(!change_updates(&paths, |state| state.off = false).off);
        assert_eq!(std::fs::read_dir(&paths.state_dir).unwrap().count(), 2, "the notes and their lock");
    }

    #[test]
    fn a_line_someone_put_in_a_comment_or_added_to_is_not_taken_out() {
        let (sys, paths) = desktop();
        bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
        let first = bindings(&paths);
        let text = format!("{}]]\n", first.replace("o.bind(", "--[[o.bind("));
        std::fs::write(paths.bindings(), &text).unwrap();
        bind_key(&moving(false), DEFAULT_KEY, &sys, &paths).unwrap();
        assert!(bindings(&paths).starts_with(&text) && opens(&paths, DEFAULT_KEY), "{}", bindings(&paths));
        remove(&quiet(), &sys, &paths, None, Path::new("/nowhere/makase")).unwrap();
        assert_eq!(bindings(&paths), text);

        // The other key on this line would go with it.
        let text = first.replace("o.bind(", "o.bind(\"SUPER + X\", \"X\", { launch = \"x\" }) o.bind(");
        std::fs::write(paths.bindings(), &text).unwrap();
        bind_key(&moving(false), "SUPER + Y", &sys, &paths).unwrap();
        assert!(bindings(&paths).starts_with(&text) && opens(&paths, "SUPER + Y"), "{}", bindings(&paths));
    }

    #[test]
    fn the_box_moves_whatever_else_the_file_binds() {
        let ask = format!("o.bind(\"SUPER + Y\", \"Ask\", {{ panel = \"{SELF_PANEL}\" }})");
        let (off, maybe) = (format!("{ask} hl.unbind(\"SUPER + Y\")"), format!("if laptop then {ask} end"));
        for line in [
            &off,
            &maybe,
            "hl.unbind(\"SUPER + code:11\")",
            "o.bind(\"SUPER + code:11\", \"x\", {})",
            "local mod = \"SUPER\" o.bind(mod .. \" + E\", \"x\", {})",
            "local function key(k) o.bind(k, \"x\", {}) end key(\"SUPER + E\")",
            "for i = 1, 12 do o.bind(\"SUPER + F\" .. i, \"x\", {}) end",
            "local t = { bind = 1 }",
            "hl.unbind 'SUPER + E'",
            "o.bind([[SUPER + E]], \"x\", {})",
            "o.bind(\"SUPER + \\69\", \"x\", {})",
        ] {
            let (sys, paths) = desktop();
            std::fs::write(paths.bindings(), format!("{line}\n")).unwrap();
            bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
            std::fs::write(paths.bindings(), format!("{}{line}\n", bindings(&paths))).unwrap();
            choose("SUPER + Y", false, &sys, &paths);
            let after = bindings(&paths);
            assert!(opens(&paths, "SUPER + Y") && !opens(&paths, DEFAULT_KEY), "{after}");
            assert_eq!(after.matches("-- makase:").count(), 1, "{after}");
            lists(&sys, "SUPER + Y  → Makase\n");
            choose("SUPER + Y", false, &sys, &paths);
            assert_eq!(bindings(&paths), after);
        }

        // Where Lua may never get to the new key, the old one stays.
        let (sys, paths) = desktop();
        bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
        let text = format!("{}if laptop then return end\n", bindings(&paths));
        std::fs::write(paths.bindings(), &text).unwrap();
        for (keys, replace) in [("SUPER + Y", false), ("SUPER + B", true)] {
            let why = bind_key(&moving(replace), keys, &sys, &paths).unwrap_err();
            assert!(why.contains("bindings.lua: Lua may leave the file at line 3"), "{why}");
            assert_eq!(bindings(&paths), text);
        }

        std::fs::write(paths.bindings(), "x = {\n").unwrap();
        assert!(bind_key(&moving(false), "SUPER + Y", &sys, &paths).unwrap_err().contains("Lua error"));
    }

    #[test]
    fn undo_takes_a_key_over_again_only_from_what_had_it_before() {
        for own in [OWN.to_string(), OWN.replace("o.bind(", "o.rebind(")] {
            let (sys, paths) = desktop();
            std::fs::write(paths.bindings(), own).unwrap();
            bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
            choose("SUPER + B", true, &sys, &paths);
            choose("SUPER + G", true, &sys, &paths);
            let before = bindings(&paths);
            std::fs::write(paths.bindings(), before.replace("Browser", "Music")).unwrap();
            assert!(apply::undo(&sys, &paths).unwrap_err().contains("what SUPER + B does has changed"));
            assert_eq!(box_keys(&paths), ["SUPER + G"]);
            std::fs::write(paths.bindings(), before).unwrap();
            apply::undo(&sys, &paths).unwrap();
            assert_eq!(box_keys(&paths), ["SUPER + B"]);
        }
    }

    /// The box on `SUPER + B`, which it took from the browser.
    fn took_over() -> (crate::system::fake::FakeSystem, Paths, String) {
        let (sys, paths) = desktop();
        bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
        choose("SUPER + B", true, &sys, &paths);
        let text = bindings(&paths);
        (sys, paths, text)
    }

    #[test]
    fn a_line_with_a_binding_of_the_users_on_it_is_never_taken_out() {
        const MINE: &str = "o.bind(\"SUPER + B\", \"Mine\", { launch = \"myapp\" })";
        for swapped in [false, true] {
            for step in ["undo", "move", "remove"] {
                let (sys, paths, text) = took_over();
                let (line, mark) = text.lines().last().unwrap().split_once(" -- makase:").unwrap();
                let line = if swapped { String::new() } else { format!("{line} ") };
                let text = format!("-- mine\n{line}{MINE} -- makase:{mark}\n");
                std::fs::write(paths.bindings(), &text).unwrap();
                match step {
                    "undo" => {
                        let why = apply::undo(&sys, &paths).unwrap_err();
                        assert!(why.contains("bindings.lua") && why.contains("line 2"), "{why}");
                        assert_eq!(bindings(&paths), text);
                    }
                    "move" => choose("SUPER + Y", false, &sys, &paths),
                    _ => remove(&quiet(), &sys, &paths, None, Path::new("/nowhere/makase")).unwrap(),
                }
                assert!(bindings(&paths).starts_with(&text), "{step}: {}", bindings(&paths));
            }
        }
    }

    #[test]
    fn undo_keeps_the_key_that_works_when_the_old_one_would_not() {
        let (sys, paths, text) = took_over();
        let late = format!("{text}if true then return end\n");
        std::fs::write(paths.bindings(), &late).unwrap();
        let why = apply::undo(&sys, &paths).unwrap_err();
        assert!(why.contains("bindings.lua: Lua may leave the file at line 3"), "{why}");
        assert_eq!(bindings(&paths), late);
        // Lua gets to the old key if it got to this one, and a `goto` stays in the file.
        for before in ["if laptop then return end\n", "for i = 1, 3 do goto on ::on:: end\n"] {
            let (sys, paths, text) = took_over();
            std::fs::write(paths.bindings(), format!("{before}{text}")).unwrap();
            apply::undo(&sys, &paths).unwrap();
            assert!(bindings(&paths).starts_with(before) && opens(&paths, DEFAULT_KEY));
        }
    }

    #[test]
    fn a_users_binding_on_the_line_of_the_box_is_in_the_way_like_any_other() {
        const MINE: &str = "o.bind(\"SUPER + B\", \"Mine\", { launch = \"x\" })";
        let ask = format!("o.bind(\"SUPER + B\", \"Makase\", {{ panel = \"{SELF_PANEL}\" }})");
        for text in [format!("{MINE} {ask}\n"), format!("{MINE} {ask} -- makase:7.0\n")] {
            for opts in [quiet(), moving(false)] {
                let (sys, paths) = desktop();
                std::fs::write(paths.bindings(), &text).unwrap();
                lists(&sys, "SUPER + B  → Mine\nSUPER + B  → Makase\n");
                assert_eq!(bind_key(&opts, "SUPER + B", &sys, &paths).unwrap().as_deref(), Some("Mine"));
                assert_eq!(bindings(&paths), text);
            }
        }
    }

    #[test]
    fn a_name_the_box_had_on_a_key_is_not_the_box_once_a_program_has_it() {
        let program = |name: &str| BindTarget::Launch(name.into());
        for (label, before) in [
            ("Assistant", format!("o.bind(\"SUPER + Y\", \"Assistant\", {{ panel = \"{SELF_PANEL}\" }})\n")),
            ("Makase", String::new()),
        ] {
            let (sys, paths) = desktop();
            std::fs::write(paths.bindings(), &before).unwrap();
            let live = Live(&sys, &paths);
            bind_key(&quiet(), DEFAULT_KEY, &live, &paths).unwrap();
            let line = bind::render("SUPER + Y", label, &program("assistant"), true);
            let text = format!("{}{line} -- makase:7.0\n", bindings(&paths));
            std::fs::write(paths.bindings(), &text).unwrap();
            // It is in the way, and the key that works stays.
            assert_eq!(bind_key(&moving(false), "SUPER + Y", &live, &paths).unwrap().as_deref(), Some(label));
            assert_eq!(bindings(&paths), text);
            // When the user takes it over, the box is what the key opens.
            choose("SUPER + Y", true, &live, &paths);
            assert!(opens(&paths, "SUPER + Y") && !opens(&paths, DEFAULT_KEY), "{}", bindings(&paths));
            assert!(bindings(&paths).lines().last().unwrap().contains(SELF_PANEL));
        }
        // Before a program has it, the name is the box, and the box moves there.
        let (sys, paths) = desktop();
        std::fs::write(paths.bindings(), format!("o.bind(\"SUPER + Y\", \"Assistant\", {{ panel = \"{SELF_PANEL}\" }})\n")).unwrap();
        choose("SUPER + Y", false, &Live(&sys, &paths), &paths);
        assert_eq!(bindings(&paths).lines().count(), 1);
    }

    #[test]
    fn a_changed_copy_of_a_line_is_not_taken_for_it() {
        for is_above in [false, true] {
            let (sys, paths) = desktop();
            choose("SUPER + Y", false, &sys, &paths);
            let line = bindings(&paths).lines().last().unwrap().to_string();
            let copy = line.replace("SUPER + Y", "SUPER + J");
            let text = if is_above { format!("{copy}\n{line}\n") } else { format!("{line}\n{copy}\n") };
            lists(&sys, "SUPER + Y  → Makase\nSUPER + J  → Makase\n");
            for (keys, stays) in [("SUPER + J", &copy), ("SUPER + Y", &line)] {
                std::fs::write(paths.bindings(), &text).unwrap();
                choose(keys, false, &sys, &paths);
                assert_eq!(bindings(&paths), format!("{stays}\n"));
            }
            // With a call of the user's on the copy, the line can still go.
            let theirs = copy.replace("o.bind(", "mine() o.bind(");
            std::fs::write(paths.bindings(), format!("{line}\n{theirs}\n")).unwrap();
            remove(&quiet(), &sys, &paths, None, Path::new("/nowhere/makase")).unwrap();
            assert_eq!(bindings(&paths), format!("{theirs}\n"));
        }
        // Undo puts the old line back beside a copy that stayed, because more is
        // bound to its key after it.
        let (sys, paths, text) = took_over();
        let copy = text.lines().last().unwrap().replace("SUPER + B", "SUPER + J") + "\no.rebind(\"SUPER + J\", \"App\", \"x\")";
        std::fs::write(paths.bindings(), text.replace("-- mine\n", &format!("{copy}\n"))).unwrap();
        choose("SUPER + G", true, &sys, &paths);
        apply::undo(&sys, &paths).unwrap();
        assert!(bindings(&paths).starts_with(&format!("{copy}\n")), "{}", bindings(&paths));
        assert_eq!(box_keys(&paths), ["SUPER + J", "SUPER + B"]);
    }

    #[test]
    fn undo_asks_the_list_what_the_old_key_does_by_now() {
        // `app` is a function of the user's that binds a key.
        const APP: &str = "app(\"SUPER + B\", \"Mine\", \"x\")\n";
        for before in ["SUPER + B  → Browser\n", ""] {
            let (sys, paths, _) = took_over();
            sys.once("omarchy menu keybindings --print", "SUPER + B  → Makase\nSUPER + G  → Games\n");
            lists(&sys, &format!("{before}SUPER + G  → Makase\n"));
            choose("SUPER + G", true, &sys, &paths);
            let after = bindings(&paths);
            std::fs::write(paths.bindings(), format!("{after}{APP}")).unwrap();
            lists(&sys, "SUPER + B  → Mine\nSUPER + G  → Makase\n");
            assert!(apply::undo(&sys, &paths).unwrap_err().contains("what SUPER + B does has changed"));
            assert_eq!(bindings(&paths), format!("{after}{APP}"));
            std::fs::write(paths.bindings(), after).unwrap();
            lists(&sys, &format!("{before}SUPER + G  → Makase\n"));
            apply::undo(&sys, &paths).unwrap();
            assert_eq!(box_keys(&paths), ["SUPER + B"]);
        }
    }

    #[test]
    fn a_key_that_does_more_than_the_file_shows_keeps_its_line() {
        // A function of the user's gave the key a second binding. Undo could not
        // bring both back.
        let (sys, paths, _) = took_over();
        std::fs::write(paths.bindings(), bindings(&paths) + "mine()\n").unwrap();
        let text = bindings(&paths);
        lists(&sys, "SUPER + B  → Makase\nSUPER + B  → Mine\nSUPER + G  → Games\n");
        choose("SUPER + G", true, &sys, &paths);
        assert!(bindings(&paths).starts_with(&text));
        apply::undo(&sys, &paths).unwrap();
        assert_eq!(bindings(&paths), text);
    }

    #[test]
    fn a_key_that_cannot_be_taken_out_does_not_keep_the_rest() {
        let (sys, paths) = desktop();
        bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
        journal::record_undone(&paths, "x").unwrap();
        let text = format!("{}x = {{\n", bindings(&paths));
        std::fs::write(paths.bindings(), &text).unwrap();
        remove(&quiet(), &sys, &paths, None, Path::new("/nowhere/makase")).unwrap();
        assert_eq!(bindings(&paths), text);
        assert!(!paths.state_dir.exists());
    }

    #[test]
    fn a_line_with_a_note_on_it_stays() {
        let (sys, paths, text) = took_over();
        let text = format!("{} for work\n", text.trim_end());
        std::fs::write(paths.bindings(), &text).unwrap();
        assert!(apply::undo(&sys, &paths).unwrap_err().contains("line 2 is not as Makase wrote it"));
        choose("SUPER + Y", false, &sys, &paths);
        assert!(bindings(&paths).starts_with(&text) && opens(&paths, "SUPER + Y"));
    }

    #[test]
    fn undo_does_not_silence_a_binding_that_is_new_on_the_old_key() {
        const MINE: &str = "o.bind(\"SUPER + B\", \"Mine\", { launch = \"myapp\" })";
        let (sys, paths) = desktop();
        std::fs::write(paths.bindings(), OWN).unwrap();
        bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
        choose("SUPER + B", true, &sys, &paths);
        choose("SUPER + G", true, &sys, &paths);
        let text = bindings(&paths);
        // Above what had the key before, after it, and in words that may be about any key.
        for (now, at) in [
            (format!("{MINE}\n{text}"), 1),
            (format!("{text}{MINE}\n"), 4),
            (format!("{text}if work then {MINE} end\n"), 4),
            (format!("{text}for _, k in ipairs(keys) do o.bind(k, \"x\", {{}}) end\n"), 4),
        ] {
            std::fs::write(paths.bindings(), &now).unwrap();
            let why = apply::undo(&sys, &paths).unwrap_err();
            assert!(why.contains("bindings.lua") && why.contains(&format!("line {at}")), "{why}");
            assert_eq!(bindings(&paths), now);
        }
    }

    #[test]
    fn undo_does_not_claim_a_takeover_that_the_box_has_left_for_good() {
        let (sys, paths) = desktop();
        std::fs::write(paths.bindings(), OWN).unwrap();
        bind_key(&quiet(), DEFAULT_KEY, &sys, &paths).unwrap();
        // It may be about any key, so the first key stays when the box moves.
        let text = bindings(&paths) + "for _, k in ipairs(keys) do o.bind(k, \"x\", {}) end\n";
        std::fs::write(paths.bindings(), text).unwrap();
        choose("SUPER + B", true, &sys, &paths);
        choose("SUPER + G", true, &sys, &paths);
        choose("SUPER + Y", false, &sys, &paths);
        let text = bindings(&paths);
        assert_eq!(apply::undo(&sys, &paths).unwrap_err(), "there is nothing to undo");
        assert_eq!(bindings(&paths), text);
    }

    #[test]
    fn options_are_read() {
        let words = |list: &[&str]| list.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        let opts = options(&words(&["--key", "SUPER + Y", "--json"])).unwrap();
        assert_eq!(opts.key.as_deref(), Some("SUPER + Y"));
        assert!(opts.json && opts.model);
        let model_only = options(&words(&["--model-only"])).unwrap();
        assert!(model_only.key.is_none() && !model_only.no_key);
        assert!(options(&words(&["--no-key"])).unwrap().no_key);
        assert!(!options(&words(&["--key-only"])).unwrap().model);
        let auto = options(&words(&["--auto", "--json"])).unwrap();
        assert!(auto.auto && auto.model && auto.key.as_deref() == Some(DEFAULT_KEY));
        assert!(options(&words(&["--remove"])).unwrap().remove);
        assert!(options(&words(&["--link"])).unwrap().link);
        assert_eq!(spoken("SUPER + CTRL + M"), "Super + Ctrl + M");
        assert!(options(&words(&["--key"])).is_err());
        assert!(options(&words(&["--nope"])).is_err());
    }
}

//! First-run setup: the model download and the key that opens the text box.
//!
//! The binary has no HTTP client and no hash code of its own. It runs `curl`
//! and `sha256sum`, which every Omarchy desktop has, and watches the file grow
//! to report progress.

use crate::action::{Action, BindTarget};
use crate::bind::SELF_PANEL;
use crate::catalog::Catalog;
use crate::plan::{self, Outcome};
use crate::system::{Paths, System};
use crate::{apply, model};
use serde_json::json;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// The model this build was tested with. The address names one revision of
/// the Hugging Face repository, so the file behind it can never change.
pub const MODEL_URL: &str = "https://huggingface.co/thecsguy/makase-GGUF/resolve/f940f0a5a8f34ce06bdbd260fe81eae3f243b2fe/makase-0.8B-32k-Q4_K_M.gguf";
pub const MODEL_SHA256: &str = "969c7a77507c0c079a395dcaa907acb5779f1a0824eb48bc2e142d280584ec34";
pub const MODEL_BYTES: u64 = 343_133_696;
pub const DEFAULT_KEY: &str = "SUPER + CTRL + M";

/// True when the model in the user's data directory is missing or is not the
/// one this build expects. A model named by `MAKASE_MODEL` or installed
/// system-wide is left alone.
pub fn model_needed() -> bool {
    if std::env::var_os("MAKASE_MODEL").is_some() {
        return false;
    }
    let Some(own) = model::user_model_path() else {
        return false;
    };
    match std::fs::metadata(&own) {
        Ok(meta) => meta.len() != MODEL_BYTES,
        Err(_) => model::model_path().is_err(),
    }
}

fn megabytes(bytes: u64) -> u64 {
    bytes / 1_000_000
}

fn sha256(file: &Path) -> Result<String, String> {
    for (program, args) in [("sha256sum", vec![]), ("shasum", vec!["-a", "256"])] {
        if let Ok(out) = Command::new(program).args(&args).arg(file).output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                if let Some(hash) = text.split_whitespace().next() {
                    return Ok(hash.to_lowercase());
                }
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

/// Takes the download lock without waiting. The lock goes away when the file
/// closes, so a crashed download never leaves it held.
#[cfg(unix)]
fn try_lock(file: &std::fs::File) -> bool {
    use std::os::fd::AsRawFd;
    extern "C" {
        fn flock(fd: i32, operation: i32) -> i32;
    }
    const LOCK_EX: i32 = 2;
    const LOCK_NB: i32 = 4;
    // SAFETY: flock only reads the descriptor, which `file` keeps open.
    unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) == 0 }
}

#[cfg(not(unix))]
fn try_lock(_file: &std::fs::File) -> bool {
    true
}

/// Downloads `url` to `target` and checks its size and SHA-256. A download
/// that was cut off continues from where it stopped. `progress` gets the
/// bytes on disk and the total, a few times a second.
pub fn fetch(url: &str, sha: &str, bytes: u64, target: &Path, progress: &mut dyn FnMut(u64, u64)) -> Result<(), String> {
    let dir = target.parent().ok_or("the model path has no directory")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let part = PathBuf::from(format!("{}.part", target.display()));
    let on_disk = |file: &Path| std::fs::metadata(file).map(|m| m.len()).unwrap_or(0);
    // One download at a time. A second `makase setup` reports the first
    // one's progress and returns when it is done.
    let lock_file = std::fs::File::create(format!("{}.lock", target.display())).map_err(|e| format!("could not create the download lock: {e}"))?;
    let mut waited = false;
    while !try_lock(&lock_file) {
        waited = true;
        progress(on_disk(&part).min(bytes), bytes);
        std::thread::sleep(Duration::from_millis(250));
    }
    if waited && on_disk(target) == bytes {
        progress(bytes, bytes);
        return Ok(());
    }
    if on_disk(&part) > bytes {
        let _ = std::fs::remove_file(&part);
    }
    if on_disk(&part) < bytes {
        let mut command = Command::new("curl");
        command
            .args(["--fail", "--silent", "--show-error", "--location", "--retry", "3", "--continue-at", "-", "--output"])
            .arg(&part)
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        die_with_parent(&mut command);
        let mut child = command.spawn().map_err(|e| format!("could not start curl: {e}"))?;
        let status = loop {
            progress(on_disk(&part).min(bytes), bytes);
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => std::thread::sleep(Duration::from_millis(250)),
                Err(e) => return Err(format!("lost track of curl: {e}")),
            }
        };
        if !status.success() {
            let mut why = String::new();
            if let Some(mut stderr) = child.stderr.take() {
                let _ = std::io::Read::read_to_string(&mut stderr, &mut why);
            }
            let why = why.trim().trim_start_matches("curl: ").to_string();
            return Err(format!("the model download stopped: {why}. Run `makase setup` to continue it"));
        }
    }
    progress(on_disk(&part).min(bytes), bytes);
    if on_disk(&part) != bytes || sha256(&part)? != sha {
        let _ = std::fs::remove_file(&part);
        return Err("the downloaded model does not match its checksum. Run `makase setup` again".into());
    }
    std::fs::rename(&part, target).map_err(|e| format!("could not move the model into place: {e}"))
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
    if let Some(path) = std::env::var_os("MAKASE_MODEL") {
        let path = PathBuf::from(path).display().to_string();
        say(opts, json!({ "event": "ready", "model": path }), &format!("Model: using MAKASE_MODEL, {path}"));
        return Ok(());
    }
    let target = model::user_model_path().ok_or("HOME is not set")?;
    // The background service runs at every login, so it trusts the size and
    // skips hashing 343 MB. A setup the user runs checks the whole file.
    let current = std::fs::metadata(&target).map(|m| m.len() == MODEL_BYTES).unwrap_or(false) && (opts.auto || sha256(&target)? == MODEL_SHA256);
    if !current {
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

/// The exact line a key bound by an earlier setup leaves in `bindings.lua`.
fn already_bound(paths: &Paths, keys: &str) -> bool {
    let line = format!("o.bind(\"{keys}\", \"Makase\", {{ panel = \"{SELF_PANEL}\" }})");
    std::fs::read_to_string(paths.hypr_dir.join("bindings.lua"))
        .map(|text| text.contains(&line))
        .unwrap_or(false)
}

/// What became of the key: bound, or the name of the binding in its way.
fn key_step(opts: &Options, keys: &str, sys: &dyn System, paths: &Paths) -> Result<Option<String>, String> {
    let keys = crate::bind::normalize_keys(keys)?;
    if already_bound(paths, &keys) {
        say(opts, json!({ "event": "key", "keys": keys, "bound": true }), &format!("Key: {keys} already opens Makase"));
        return Ok(None);
    }
    let action = Action::Bind {
        keys: keys.clone(),
        label: "Makase".into(),
        target: BindTarget::Panel(SELF_PANEL.into()),
    };
    let catalog = Catalog::load(sys)?;
    let Outcome::Plan(plan) = plan::build(&plan::new_id(), "", &[action], &catalog, sys, paths)? else {
        return Err("could not plan the keybinding".into());
    };
    let taken = plan.replaces.clone().filter(|label| label != "Makase");
    match taken {
        Some(taken) if !opts.replace => {
            say(
                opts,
                json!({ "event": "key", "keys": keys, "bound": false, "taken": taken }),
                &format!(
                    "Key: {keys} is taken by \"{taken}\", so no key was bound.\n     Pick another one: makase setup --key \"SUPER + Y\"\n     Or take it over:  makase setup --key \"{keys}\" --replace"
                ),
            );
            return Ok(Some(taken));
        }
        Some(taken) => {
            apply::apply(&plan, sys, paths)?;
            say(
                opts,
                json!({ "event": "key", "keys": keys, "bound": true, "replaced": taken }),
                &format!("Key: {keys} opens Makase. It used to be \"{taken}\". `makase undo` gives it back."),
            );
            return Ok(None);
        }
        // Bound to Makase already, by hand or by an older setup.
        None if plan.replaces.is_some() => {}
        None => {
            apply::apply(&plan, sys, paths)?;
        }
    }
    say(opts, json!({ "event": "key", "keys": keys, "bound": true }), &format!("Key: {keys} opens Makase"));
    Ok(None)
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

/// Puts `makase` on PATH when it runs from the plugin folder, where
/// `omarchy plugin add` leaves it. A real file already at that path is left alone.
fn link_step(opts: &Options, paths: &Paths) {
    let Ok(exe) = std::env::current_exe() else { return };
    if !exe.starts_with(paths.omarchy_dir.join("plugins")) {
        return;
    }
    let link = cli_link(paths);
    if std::fs::read_link(&link).map(|to| to == exe).unwrap_or(false) {
        return;
    }
    match std::fs::symlink_metadata(&link) {
        Ok(meta) if !meta.file_type().is_symlink() => return,
        Ok(_) => {
            let _ = std::fs::remove_file(&link);
        }
        Err(_) => {}
    }
    if let Some(dir) = link.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    #[cfg(unix)]
    if std::os::unix::fs::symlink(&exe, &link).is_ok() {
        let path = link.display().to_string();
        say(opts, json!({ "event": "cli", "path": path }), &format!("Command: makase is at {path}"));
    }
}

/// The note that says the background service has bound its key once.
fn key_marker(paths: &Paths) -> PathBuf {
    paths.state_dir.join("setup-key")
}

/// Deletes the binding lines setup wrote for the text box, except the one for
/// `keep`. A line that replaced another binding carries its own `hl.unbind`,
/// so deleting it gives the key back to whatever had it. True when a line went.
fn drop_keys(sys: &dyn System, paths: &Paths, keep: Option<&str>) -> Result<bool, String> {
    let bindings = paths.bindings();
    let Ok(text) = std::fs::read_to_string(&bindings) else {
        return Ok(false);
    };
    let ours = format!("{{ panel = \"{SELF_PANEL}\" }})");
    let kept_key = keep.map(|keys| format!("o.bind(\"{keys}\","));
    let stays = |line: &str| !(line.contains(&ours) && line.contains("-- makase:")) || kept_key.as_deref().is_some_and(|key| line.contains(key));
    let kept: Vec<&str> = text.lines().filter(|line| stays(line)).collect();
    if kept.len() == text.lines().count() {
        return Ok(false);
    }
    let mut out = kept.join("\n");
    if text.ends_with('\n') && !out.is_empty() {
        out.push('\n');
    }
    std::fs::write(&bindings, out).map_err(|e| format!("could not write {}: {e}", bindings.display()))?;
    let _ = sys.run("hyprctl", &["reload".to_string()]);
    Ok(true)
}

/// Takes out what setup put in: every key that opens the box, the model, the
/// `makase` command link and the state directory. The plugin folder belongs
/// to Omarchy, which removes it with `omarchy plugin remove`.
fn remove(opts: &Options, sys: &dyn System, paths: &Paths, model: Option<PathBuf>) -> Result<(), String> {
    if drop_keys(sys, paths, None)? {
        say(opts, json!({ "event": "removed", "what": "key" }), "Removed the key that opens Makase");
    }
    if let Some(model) = model {
        let mut gone = false;
        for file in [
            model.clone(),
            PathBuf::from(format!("{}.part", model.display())),
            PathBuf::from(format!("{}.lock", model.display())),
        ] {
            gone |= std::fs::remove_file(file).is_ok();
        }
        if let Some(dir) = model.parent() {
            let _ = std::fs::remove_dir(dir);
        }
        if gone {
            say(opts, json!({ "event": "removed", "what": "model" }), "Removed the model");
        }
    }
    let link = cli_link(paths);
    if std::fs::symlink_metadata(&link).map(|meta| meta.file_type().is_symlink()).unwrap_or(false) && std::fs::remove_file(&link).is_ok() {
        say(opts, json!({ "event": "removed", "what": "cli" }), &format!("Removed {}", link.display()));
    }
    if std::fs::remove_dir_all(&paths.state_dir).is_ok() {
        say(opts, json!({ "event": "removed", "what": "state" }), "Removed the undo history");
    }
    if !opts.json {
        println!("Now run: omarchy plugin remove {SELF_PANEL}");
    }
    Ok(())
}

pub fn run(args: &[String], sys: &dyn System) -> Result<(), String> {
    let opts = options(args)?;
    let paths = Paths::from_env()?;
    if opts.remove {
        return remove(&opts, sys, &paths, model::user_model_path());
    }
    link_step(&opts, &paths);
    let marker = key_marker(&paths);
    let first_run = opts.auto && !marker.exists();
    // The key is chosen once. Later runs leave it alone unless `--key` names one,
    // so a key the user picked or removed is never changed behind their back.
    let choosing = opts.key_given || !marker.exists();
    if opts.key.is_some() && !choosing && !opts.auto {
        say(
            &opts,
            json!({ "event": "key", "unchanged": true }),
            "Key: left as it is. Change it with: makase setup --key \"SUPER + Y\"",
        );
    }
    if let Some(keys) = opts.key.clone().filter(|_| choosing) {
        let taken = key_step(&opts, &keys, sys, &paths)?;
        if taken.is_none() && opts.key_given {
            // Moving to a new key: the old one stops opening the box.
            let keys = crate::bind::normalize_keys(&keys)?;
            drop_keys(sys, &paths, Some(&keys))?;
        }
        let _ = std::fs::create_dir_all(&paths.state_dir);
        let _ = std::fs::write(&marker, format!("{keys}\n"));
        if first_run {
            let downloading = if opts.model && model_needed() { " The model is downloading now." } else { "" };
            match taken {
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
    }
    if opts.no_key {
        let _ = std::fs::create_dir_all(&paths.state_dir);
        let _ = std::fs::write(&marker, "none\n");
    }
    if opts.model {
        model_step(&opts)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(!dir.join("data/makase.gguf.part").exists());

        // Half a file left behind by a cut-off download is continued, not restarted.
        std::fs::remove_file(&target).unwrap();
        std::fs::write(dir.join("data/makase.gguf.part"), &body[..90_000]).unwrap();
        fetch(&url, &sha, body.len() as u64, &target, &mut |_, _| {}).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), body);

        // A wrong checksum leaves nothing behind.
        std::fs::remove_file(&target).unwrap();
        let wrong = "0".repeat(64);
        assert!(fetch(&url, &wrong, body.len() as u64, &target, &mut |_, _| {}).is_err());
        assert!(!target.exists() && !dir.join("data/makase.gguf.part").exists());

        // A missing source is an error that says how to continue.
        let gone = format!("file://{}", dir.join("nothing-here").display());
        let error = fetch(&gone, &sha, body.len() as u64, &target, &mut |_, _| {}).unwrap_err();
        assert!(error.contains("makase setup"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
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
        assert!(try_lock(&held));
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
        }
    }

    #[test]
    fn the_key_is_bound_once_refused_when_taken_and_removed_again() {
        use crate::system::fake::{temp_paths, FakeSystem};
        let sys = FakeSystem::default();
        sys.reply("omarchy commands --all --json", include_str!("../tests/fixtures/commands-4.5.0.json"));
        sys.reply("omarchy menu keybindings --print", "SUPER + B  → Browser\tbrowser\t0\n");
        let paths = temp_paths();
        std::fs::write(paths.bindings(), "o.bind(\"SUPER + B\", \"Browser\", { launch = \"browser\" })\n").unwrap();

        assert_eq!(key_step(&quiet(), "super+ctrl+m", &sys, &paths).unwrap(), None);
        let text = std::fs::read_to_string(paths.bindings()).unwrap();
        let line = format!("o.bind(\"SUPER + CTRL + M\", \"Makase\", {{ panel = \"{SELF_PANEL}\" }}) -- makase:");
        assert_eq!(text.matches(&line).count(), 1, "{text}");

        // A second run changes nothing.
        assert_eq!(key_step(&quiet(), "SUPER + CTRL + M", &sys, &paths).unwrap(), None);
        assert_eq!(std::fs::read_to_string(paths.bindings()).unwrap(), text);

        // A key that opens something else is left alone.
        assert_eq!(key_step(&quiet(), "SUPER + B", &sys, &paths).unwrap().as_deref(), Some("Browser"));
        assert_eq!(std::fs::read_to_string(paths.bindings()).unwrap(), text);

        // Unless the user asks for it by name. The old binding is unbound first.
        let take = Options { replace: true, ..quiet() };
        assert_eq!(key_step(&take, "SUPER + B", &sys, &paths).unwrap(), None);
        let taken = std::fs::read_to_string(paths.bindings()).unwrap();
        let line = format!("hl.unbind(\"SUPER + B\") o.bind(\"SUPER + B\", \"Makase\", {{ panel = \"{SELF_PANEL}\" }}) -- makase:");
        assert!(taken.contains(&line), "{taken}");
        std::fs::write(paths.bindings(), &text).unwrap();

        // Asking for another key by name moves the box to it.
        assert_eq!(key_step(&quiet(), "SUPER + Y", &sys, &paths).unwrap(), None);
        assert!(drop_keys(&sys, &paths, Some("SUPER + Y")).unwrap());
        let moved = std::fs::read_to_string(paths.bindings()).unwrap();
        assert!(moved.contains("o.bind(\"SUPER + Y\", \"Makase\"") && !moved.contains("SUPER + CTRL + M"), "{moved}");

        let model = paths.home.join("share/makase/makase.gguf");
        std::fs::create_dir_all(model.parent().unwrap()).unwrap();
        std::fs::write(&model, "model").unwrap();
        remove(&quiet(), &sys, &paths, Some(model.clone())).unwrap();
        assert_eq!(
            std::fs::read_to_string(paths.bindings()).unwrap(),
            "o.bind(\"SUPER + B\", \"Browser\", { launch = \"browser\" })\n"
        );
        assert!(sys.ran("hyprctl reload"));
        assert!(!model.exists() && !paths.state_dir.exists());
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
        assert_eq!(spoken("SUPER + CTRL + M"), "Super + Ctrl + M");
        assert!(options(&words(&["--key"])).is_err());
        assert!(options(&words(&["--nope"])).is_err());
    }
}

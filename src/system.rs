//! Every process Makase starts goes through `System`, so tests can swap in a
//! fake and nothing is ever handed to a shell.

use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::fs::{FileExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, Once, PoisonError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct Output {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
    /// The command has become this app, which goes on. How that ends is not
    /// known.
    pub opened: Option<App>,
}

/// An app with a window of its own, as its process and its control group. A
/// process that gets the same number later has another group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    pub pid: u32,
    pub group: String,
}

pub trait System {
    /// Runs `program` with `args` as an argument vector. No shell is involved.
    fn run(&self, program: &str, args: &[String]) -> io::Result<Output>;

    /// The same for a command that only reads how something is now. It is
    /// given up when the service it asks does not answer.
    fn ask(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.run(program, args)
    }

    /// Whether this computer has a Bluetooth adapter, or may have one.
    fn has_bluetooth(&self) -> bool {
        true
    }

    /// Whether this computer runs on a battery of its own, or may.
    fn has_battery(&self) -> bool {
        true
    }

    /// Like `run`, for a command that may open a window. When it does, it is not
    /// waited for any longer.
    fn launch(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.run(program, args)
    }

    /// Whether an app that `launch` opened is still there.
    fn is_open(&self, _app: &App) -> bool {
        false
    }

    /// One request on Hyprland's socket, and what it says. The request starts
    /// with `j/`, `getprop `, `dispatch ` or `setcursor `, and nothing else is
    /// sent. It is given up after 2 s. See `hypr`, which reads the answers.
    fn hypr(&self, _request: &str) -> io::Result<String> {
        Err(io::ErrorKind::Unsupported.into())
    }

    /// Starts `program` and does not wait for it. `Job::end` does.
    fn begin(&self, program: &str, args: &[String]) -> io::Result<Job> {
        self.run(program, args).map(Job::Ended)
    }

    /// Where Hyprland tells what happens, from now on. `None` when it does not.
    fn news(&self) -> Option<News> {
        None
    }

    /// The color temperature the night light says it has. `None` when it does
    /// not run, or has not for long: it still sets another one by itself then.
    fn warmth(&self) -> Option<u32> {
        None
    }

    /// Starts a program with its own session and no pipes, and does not wait
    /// for it. It goes on when this process ends.
    fn detach(&self, _program: &str, _args: &[String]) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// The desktop as it was when a request first asked. The parts of a request ask
/// the same many times, and each answer may take a process of its own. Nothing is
/// changed or started while a request is read and planned.
pub struct Told<'a> {
    sys: &'a dyn System,
    /// When it was last empty.
    since: Cell<Instant>,
    asked: RefCell<HashMap<Vec<String>, Output>>,
    hypr: RefCell<HashMap<String, String>>,
}

impl<'a> Told<'a> {
    pub fn new(sys: &'a dyn System) -> Told<'a> {
        Told {
            sys,
            since: Cell::new(Instant::now()),
            asked: RefCell::default(),
            hypr: RefCell::default(),
        }
    }

    /// Whether it is from a moment ago. A list of outputs takes longer than some
    /// take for a key, so the letters of one request share it that long.
    pub fn is_fresh(&self) -> bool {
        self.since.get().elapsed() < Duration::from_secs(1)
    }

    /// The next request sees what has changed since.
    pub fn forget(&self) {
        self.since.set(Instant::now());
        self.asked.borrow_mut().clear();
        self.hypr.borrow_mut().clear();
    }
}

impl System for Told<'_> {
    fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.sys.run(program, args)
    }

    fn ask(&self, program: &str, args: &[String]) -> io::Result<Output> {
        let line = [&[program.to_string()], args].concat();
        if let Some(out) = self.asked.borrow().get(&line) {
            return Ok(out.clone());
        }
        let out = self.sys.ask(program, args)?;
        self.asked.borrow_mut().insert(line, out.clone());
        Ok(out)
    }

    fn has_bluetooth(&self) -> bool {
        self.sys.has_bluetooth()
    }

    fn has_battery(&self) -> bool {
        self.sys.has_battery()
    }

    fn launch(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.sys.launch(program, args)
    }

    fn is_open(&self, app: &App) -> bool {
        self.sys.is_open(app)
    }

    fn hypr(&self, request: &str) -> io::Result<String> {
        // The others change something.
        if !["j/", "getprop "].iter().any(|start| request.starts_with(start)) {
            return self.sys.hypr(request);
        }
        if let Some(said) = self.hypr.borrow().get(request) {
            return Ok(said.clone());
        }
        let said = self.sys.hypr(request)?;
        self.hypr.borrow_mut().insert(request.into(), said.clone());
        Ok(said)
    }

    fn begin(&self, program: &str, args: &[String]) -> io::Result<Job> {
        self.sys.begin(program, args)
    }

    fn news(&self) -> Option<News> {
        self.sys.news()
    }

    fn warmth(&self) -> Option<u32> {
        self.sys.warmth()
    }

    fn detach(&self, program: &str, args: &[String]) -> io::Result<()> {
        self.sys.detach(program, args)
    }
}

/// Gives the memory back that a thread has used and freed. glibc keeps it for
/// that thread, which is over.
pub fn give_back() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: it only takes memory that nobody has.
        unsafe { malloc_trim(0) };
    }
}

/// A command that was started.
pub enum Job {
    Ended(Output),
    Runs { child: Child, said: File, warned: File },
}

/// The commands that go on after what they were for is done. They show a notice
/// then, or tidy up.
static LEFT: Mutex<Vec<Child>> = Mutex::new(Vec::new());

/// How long something may take to be so once its command has ended.
const SETTLES: Duration = Duration::from_millis(300);

impl Job {
    /// Waits until `is_so`, or until the command has ended if that is sooner. It
    /// is told whether that one has. When it is not so after the end either, the
    /// command has failed.
    ///
    /// What is left of the command goes on, and this process does not end before
    /// it. So the next change only starts when all of this one is through.
    pub fn end(self, is_so: &mut dyn FnMut(bool) -> bool) -> io::Result<Output> {
        let (mut child, said, warned) = match self {
            Job::Ended(out) => return Ok(out),
            Job::Runs { child, said, warned } => (child, said, warned),
        };
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if is_so(false) {
                leave(child);
                return Ok(Output { ok: true, ..Default::default() });
            }
            std::thread::sleep(Duration::from_millis(1));
        };
        let text = |file: &File| whole(file).map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        let mut out = Output {
            ok: status.success(),
            stdout: text(&said)?,
            stderr: text(&warned)?,
            opened: None,
        };
        if out.ok && !wait(SETTLES, || Ok(is_so(true))).unwrap_or(false) {
            out.ok = false;
            out.stderr = "it ended and nothing changed".into();
        }
        Ok(out)
    }
}

/// Lets a command go on, and has this process wait for it at its end.
fn leave(child: Child) {
    extern "C" {
        fn atexit(call: extern "C" fn()) -> i32;
    }
    extern "C" fn at_the_end() {
        finish_left();
    }
    static ONCE: Once = Once::new();
    // SAFETY: a plain call. `at_the_end` takes nothing and does not panic.
    ONCE.call_once(|| unsafe {
        atexit(at_the_end);
    });
    LEFT.lock().unwrap_or_else(PoisonError::into_inner).push(child);
}

/// Waits for what `Job::end` left. The next step may be about the same thing.
pub fn finish_left() {
    // `leave` must not wait here, so its own lock is free while this waits.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let left = std::mem::take(&mut *LEFT.lock().unwrap_or_else(PoisonError::into_inner));
    for mut child in left {
        let _ = child.wait();
    }
}

/// What happens in Hyprland.
pub struct News {
    socket: UnixStream,
    line: Vec<u8>,
}

impl News {
    pub fn open(socket: &Path) -> Option<News> {
        let socket = UnixStream::connect(socket).ok()?;
        socket.set_nonblocking(true).ok()?;
        Some(News { socket, line: Vec::new() })
    }

    /// Whether Hyprland has read its config since the last look.
    pub fn has_reloaded(&mut self) -> bool {
        let (mut part, mut has) = ([0; 4096], false);
        while let Ok(n @ 1..) = self.socket.read(&mut part) {
            self.line.extend_from_slice(&part[..n]);
            while let Some(at) = self.line.iter().position(|&b| b == b'\n') {
                has |= self.line.starts_with(b"configreloaded>>");
                self.line.drain(..=at);
            }
        }
        has
    }
}

pub struct RealSystem;

/// The longest a read may take. An outside monitor may need seconds to tell
/// its brightness. Nobody has timed one yet, so this leaves room to spare.
const PATIENCE: Duration = Duration::from_secs(10);

impl RealSystem {
    fn start(&self, program: &str, args: &[String], limit: Option<Duration>, may_open: bool) -> io::Result<Output> {
        if program == "hyprctl" && !HYPRLAND_IS_SILENT.load(Ordering::Relaxed) {
            if let Some(stdout) = hyprland_socket().and_then(|socket| ask_hyprland(&socket, args)) {
                return Ok(Output {
                    ok: true,
                    stdout,
                    ..Default::default()
                });
            }
        }
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        let mut command = command_for(program, args);
        let (Ok(said), Ok(warned)) = (scratch_file(), scratch_file()) else {
            // With no room for a file, the output comes over a pipe, and the
            // command has no limit.
            let out = command.output()?;
            return Ok(Output {
                ok: out.status.success(),
                stdout: text(&out.stdout),
                stderr: text(&out.stderr),
                opened: None,
            });
        };
        // Some commands leave a program running, as the night light does. A
        // pipe stays open until that program ends too, so Makase would wait
        // for it. The output goes to files instead, and only the command
        // itself is waited for.
        command.stdin(Stdio::null()).stdout(said.try_clone()?).stderr(warned.try_clone()?);
        let (ok, opened) = match limit {
            Some(limit) => (status_within(&mut command, limit)?.success(), None),
            None if may_open => match status_or_app(&mut command)? {
                Ended::Exit(status) => (status.success(), None),
                Ended::Opened(app) => (true, Some(app)),
            },
            None => (command.status()?.success(), None),
        };
        Ok(Output {
            ok,
            stdout: text(&whole(&said)?),
            stderr: text(&whole(&warned)?),
            opened,
        })
    }
}

/// How long a night light has to run until it no longer sets a temperature by
/// itself. Omarchy takes 3 s for that.
const BOOTED: Duration = Duration::from_secs(5);

/// What `hyprctl hyprsunset temperature` prints, from the same socket. `None` for
/// one that is not as old as `age`.
fn warmth_at(socket: &Path, age: Duration) -> Option<u32> {
    if socket.metadata().ok()?.modified().ok()?.elapsed().ok()? < age {
        return None;
    }
    let mut light = UnixStream::connect(socket).ok()?;
    light.set_read_timeout(Some(Duration::from_millis(200))).ok()?;
    light.write_all(b"temperature").ok()?;
    let mut said = [0; 64];
    let n = light.read(&mut said).ok()?;
    let said = std::str::from_utf8(&said[..n]).ok()?;
    said.split(|c: char| !c.is_ascii_digit()).find(|part| !part.is_empty())?.parse().ok()
}

/// Starts the script behind a command of Omarchy when it is sure which one that is.
fn command_for(program: &str, args: &[String]) -> Command {
    let beside = env("HOME").filter(|_| program == "omarchy").and_then(|home| beside_the_bar(args, Path::new(&home)));
    let script = if program == "omarchy" { script_here(args) } else { None };
    let (program, args) = script.as_ref().map_or((OsStr::new(program), args), |(script, n)| (script.as_os_str(), &args[*n..]));
    let mut command = Command::new(program);
    command.args(args);
    if let Some(folder) = beside {
        command.env("TMPDIR", folder);
    }
    command
}

/// Where the commands of the bar and the dock should write their new
/// `shell.json` before they move it into place. Omarchy 4.5 writes it in `/tmp`.
/// That is another disk, so the move is a copy, and a shell that reads the file
/// in the middle of it finds it empty. It then takes its defaults, closes the box
/// with every plugin, and at times saves them over what the user had. In the same
/// folder the move is done in one step. Omarchy 4.6 does it that way itself.
fn beside_the_bar(args: &[String], home: &Path) -> Option<PathBuf> {
    args.first().filter(|first| ["bar", "dock"].contains(&first.as_str()))?;
    Some(home.join(".config/omarchy")).filter(|folder| folder.join("shell.json").is_file())
}

/// Its socket was asked once and never answered. A change asks up to four
/// questions, and only the first waits for that.
static HYPRLAND_IS_SILENT: AtomicBool = AtomicBool::new(false);

fn hyprland_socket() -> Option<PathBuf> {
    let (run, id) = (env("XDG_RUNTIME_DIR")?, env("HYPRLAND_INSTANCE_SIGNATURE")?);
    Some(PathBuf::from(run).join("hypr").join(id).join(".socket.sock"))
}

/// What `hyprctl` would print, for the questions a change asks. It only passes
/// them on to this socket, and starting it takes far longer than the answer.
///
/// `None` when no whole answer comes, or none within a second. `hyprctl` is
/// started then. It may work where this does not, and it says what is wrong.
fn ask_hyprland(socket: &Path, args: &[String]) -> Option<String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let question = match args[..] {
        ["getoption", option, "-j"] => format!("j/getoption {option}"),
        ["configerrors"] => "/configerrors".into(),
        ["--batch", all] => format!("[[BATCH]]{all}"),
        _ => return None,
    };
    let mut hyprland = UnixStream::connect(socket).ok()?;
    hyprland.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
    hyprland.write_all(question.as_bytes()).ok()?;
    let mut said = String::new();
    if let Err(why) = hyprland.read_to_string(&mut said) {
        // What a time that is up reads as.
        if why.kind() == io::ErrorKind::WouldBlock {
            HYPRLAND_IS_SILENT.store(true, Ordering::Relaxed);
        }
        return None;
    }
    is_whole(&question, &said).then_some(said)
}

/// Whether nothing is cut off from the answer to `question`. A batch has one for
/// each of its requests, with two empty lines between them.
fn is_whole(question: &str, said: &str) -> bool {
    let asked: Vec<&str> = question.strip_prefix("[[BATCH]]").map_or(vec![question], |all| all.split(';').collect());
    let (Some(last), Some(said)) = (asked.last(), said.splitn(asked.len(), "\n\n\n").nth(asked.len() - 1)) else {
        return false;
    };
    match last.trim().starts_with("j/") {
        true => said.trim_end().ends_with('}'),
        // The errors end in a line break, and so does an empty list of them.
        false => said.ends_with('\n'),
    }
}

/// Omarchy's two questions about a flag, each with the script behind it and all
/// that the script does. They are the same in 4.5.0 and 4.6.2, and both only
/// look for a file.
const FLAGS: [(&[&str], &str, &str); 2] = [
    (&["toggle", "enabled"], "omarchy-toggle-enabled", r#"[[ -f "$HOME/.local/state/omarchy/toggles/$1" ]]"#),
    (
        &["hyprland", "toggle", "enabled"],
        "omarchy-hyprland-toggle-enabled",
        r#"[[ -f "$HOME/.local/state/omarchy/toggles/hypr/$1.lua" ]]"#,
    ),
];

/// What `omarchy <args>` says about a flag, without starting it, which takes
/// far longer than a look at the file. `bin` is where `omarchy` is.
///
/// `None` for any other command. Also when the script there is not the known
/// one, because another Omarchy may keep its flags elsewhere.
fn flag_file(args: &[String], bin: &Path, home: &Path) -> Option<bool> {
    let (name, asks) = args.split_last()?;
    let (_, script, does) = FLAGS.iter().find(|(asked, ..)| asks == *asked)?;
    let is_plain = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let text = std::fs::read_to_string(bin.join(script)).ok().filter(|_| is_plain)?;
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#'));
    if lines.next() != Some(*does) || lines.next().is_some() {
        return None;
    }
    let file = does.split('"').nth(1)?.strip_prefix("$HOME/")?.replace("$1", name);
    Some(home.join(file).is_file())
}

/// The parts of the script `omarchy` that find the script behind a command and
/// start it. All the rest of it is about lists and help.
const FINDS: [&str; 7] = [
    "command_file_usable",
    "resolve_binary_path",
    "resolve_direct_route",
    "group_has_child_commands",
    "remaining_has_help_flag",
    "dispatch_fast_or_help",
    "main",
];
/// `sum_of` those parts in Omarchy 4.5.0, and in 4.6.0 to 4.6.3.
const KNOWN: [u64; 2] = [0xae84_add5_7146_45b8, 0x747c_c825_0622_1f9d];

/// A number for how `omarchy` finds its scripts. Another text has another one.
fn sum_of(omarchy: &str) -> Option<u64> {
    let mut parts = vec![&omarchy[..omarchy.find("METADATA_SCAN_LIMIT")?]];
    for name in FINDS {
        // A release that has no such part has another number anyway.
        let Some(at) = omarchy.find(&format!("\n{name}() {{\n")) else {
            parts.push("-");
            continue;
        };
        let part = &omarchy[at + 1..];
        parts.push(&part[..part.find("\n}\n")? + 3]);
    }
    // FNV-1a. It only has to tell one text from another.
    let bytes = parts.iter().flat_map(|part| part.bytes());
    Some(bytes.fold(0xcbf2_9ce4_8422_2325, |sum, byte| (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)))
}

/// The script that `omarchy <args>` ends in, and how many of the words name it.
/// `omarchy` is a script too, and takes 8 to 20 ms to find this one. `bin` is the
/// folder it is in, and `system` the other one it looks in.
///
/// `None` when it would do anything else than start that script with the words
/// that are left, and when it is not a text that Makase knows.
fn script_of(args: &[String], bin: &Path, system: &Path) -> Option<(PathBuf, usize)> {
    let first = args.first()?;
    if first.starts_with('-') || ["logout", "reboot", "shutdown", "commands"].contains(&first.as_str()) || args.iter().any(|word| word == "-h" || word == "--help") {
        return None;
    }
    if !KNOWN.contains(&sum_of(&std::fs::read_to_string(bin.join("omarchy")).ok()?)?) {
        return None;
    }
    let runs = |file: &Path| file.metadata().is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0);
    let named = |n: usize| format!("omarchy-{}", args[..n].join("-"));
    let n = (1..=args.len()).rev().find(|n| runs(&bin.join(named(*n))) || runs(&system.join(named(*n))))?;
    let script = bin.join(named(n));
    if !runs(&script) {
        return None;
    }
    match &args[n..] {
        // It may show help in place of a command that needs more words.
        [] => {
            let text = std::fs::read_to_string(&script).ok()?;
            let says = |what: &str| text.lines().find_map(|line| line.strip_prefix("# omarchy:")?.strip_prefix(what));
            let needs_none = says("args=").is_none_or(|args| args.starts_with('[') && args.find(']') == Some(args.len() - 1));
            (needs_none && says("subcommand=").is_none()).then_some((script, n))
        }
        // The same when there are commands below this word.
        [word] if !word.starts_with('-') => {
            let below = format!("{}-{word}-", named(n));
            let has_some = |dir: &Path| {
                dir.read_dir()
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|file| file.file_name().to_string_lossy().starts_with(&below))
            };
            (!has_some(bin) && !has_some(system)).then_some((script, n))
        }
        _ => Some((script, n)),
    }
}

/// `script_of` on this computer.
fn script_here(args: &[String]) -> Option<(PathBuf, usize)> {
    // Who sets one of these tells `omarchy` to look elsewhere.
    if ["OMARCHY_SYSTEM_BIN_DIR", "OMARCHY_PACKAGED_BIN_DIR"].iter().any(|name| std::env::var_os(name).is_some()) {
        return None;
    }
    script_of(args, &folder_of("omarchy")?, Path::new("/usr/bin"))
}

/// The folder that `program` is started from.
pub fn folder_of(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let found = std::env::split_paths(&path).find(|dir| dir.join(program).is_file());
    found
}

/// The requests `System::hypr` passes on. The others can change the config or
/// end the desktop.
fn is_for_hyprland(request: &str) -> bool {
    ["j/", "getprop ", "dispatch ", "setcursor "].iter().any(|start| request.starts_with(start))
}

/// Sends `request` to the socket and reads the answer to its end.
fn say_to_hyprland(socket: &Path, request: &str, limit: Duration) -> io::Result<String> {
    if !is_for_hyprland(request) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let end = Instant::now() + limit;
    let mut hyprland = UnixStream::connect(socket)?;
    hyprland.set_write_timeout(Some(limit))?;
    hyprland.set_read_timeout(Some(limit))?;
    hyprland.write_all(request.as_bytes())?;
    let (mut said, mut part) = (Vec::new(), [0; 4096]);
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        // A Mac refuses this once the other end has closed. Nothing is left to
        // wait for then.
        let _ = hyprland.set_read_timeout(Some(left));
        match hyprland.read(&mut part) {
            // The title of a window can hold anything.
            Ok(0) => return Ok(String::from_utf8_lossy(&said).into_owned()),
            Ok(n) => said.extend_from_slice(&part[..n]),
            Err(why) if why.kind() == io::ErrorKind::Interrupted => {}
            // What a time that is up reads as.
            Err(why) if why.kind() == io::ErrorKind::WouldBlock => return Err(io::ErrorKind::TimedOut.into()),
            Err(why) => return Err(why),
        }
    }
}

impl System for RealSystem {
    fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.start(program, args, None, false)
    }

    fn ask(&self, program: &str, args: &[String]) -> io::Result<Output> {
        if program == "omarchy" && args.iter().any(|word| word == "enabled") {
            let home = env("HOME").map(PathBuf::from);
            if let Some(ok) = folder_of(program).zip(home).and_then(|(bin, home)| flag_file(args, &bin, &home)) {
                return Ok(Output { ok, ..Default::default() });
            }
        }
        self.start(program, args, Some(PATIENCE), false)
    }

    fn launch(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.start(program, args, None, true)
    }

    fn is_open(&self, app: &App) -> bool {
        group_of(&app.pid.to_string()).is_some_and(|now| now == app.group)
    }

    fn has_bluetooth(&self) -> bool {
        bluetooth_in(Path::new("/sys/class"))
    }

    fn has_battery(&self) -> bool {
        // Omarchy's own answer counts when the kernel lists none.
        battery_in(Path::new("/sys/class"))
            || self
                .ask("omarchy", &words(&["battery", "status", "--shell"]))
                .is_ok_and(|out| out.ok && out.stdout.contains("percentage\t"))
    }

    fn hypr(&self, request: &str) -> io::Result<String> {
        let socket = hyprland_socket().ok_or(io::ErrorKind::NotFound)?;
        say_to_hyprland(&socket, request, Duration::from_secs(2))
    }

    fn begin(&self, program: &str, args: &[String]) -> io::Result<Job> {
        let (Ok(said), Ok(warned)) = (scratch_file(), scratch_file()) else {
            return self.run(program, args).map(Job::Ended);
        };
        let mut command = command_for(program, args);
        command.stdin(Stdio::null()).stdout(said.try_clone()?).stderr(warned.try_clone()?);
        let child = command.spawn()?;
        Ok(Job::Runs { child, said, warned })
    }

    fn news(&self) -> Option<News> {
        News::open(&hyprland_socket()?.with_file_name(".socket2.sock"))
    }

    fn warmth(&self) -> Option<u32> {
        warmth_at(&hyprland_socket()?.with_file_name(".hyprsunset.sock"), BOOTED)
    }

    fn detach(&self, program: &str, args: &[String]) -> io::Result<()> {
        extern "C" {
            fn setsid() -> i32;
        }
        let mut command = Command::new(program);
        command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        // SAFETY: setsid is async-signal-safe and takes no arguments.
        unsafe {
            command.pre_exec(|| {
                setsid();
                Ok(())
            });
        }
        command.spawn().map(|_| ())
    }
}

/// A computer with no desktop, for scoring the model. What it is asked never
/// depends on where that runs.
pub struct NoDesktop;

impl System for NoDesktop {
    fn run(&self, _program: &str, _args: &[String]) -> io::Result<Output> {
        Err(io::ErrorKind::NotFound.into())
    }
}

extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
    /// `None` is the way without a handler.
    fn signal(signal: i32, handler: Option<extern "C" fn(i32)>) -> usize;
    fn raise(signal: i32) -> i32;
}
const SIGKILL: i32 = 9;
const SIGTERM: i32 = 15;

/// The process groups of the reads that are on their way, and 0 for a place that
/// is free. A signal handler may read this and no lock.
static READS: [AtomicI32; 16] = [const { AtomicI32::new(0) }; 16];

/// A read in `READS`, for as long as this is there.
struct Noted(Option<&'static AtomicI32>);

impl Noted {
    /// With every place taken the read goes on without one.
    fn of(group: i32) -> Noted {
        let takes = |place: &&AtomicI32| place.compare_exchange(0, group, Ordering::SeqCst, Ordering::SeqCst).is_ok();
        Noted(READS.iter().find(takes))
    }
}

impl Drop for Noted {
    fn drop(&mut self) {
        if let Some(place) = self.0 {
            place.store(0, Ordering::SeqCst);
        }
    }
}

/// Stops every read that is on its way, with all it started. Nobody hears the
/// answer once this process ends, and the thread that would stop a read that
/// hangs ends with it.
fn stop_reads() {
    for place in &READS {
        let group = place.swap(0, Ordering::SeqCst);
        if group != 0 {
            // SAFETY: a plain system call. The group is there as long as its
            // number is in `READS`.
            unsafe { kill(-group, SIGKILL) };
        }
    }
}

/// Stops the reads of this process when this is dropped, and when the process is
/// told to end. The box ends a session with SIGTERM.
pub struct StopsReads;

impl StopsReads {
    pub fn from_now() -> StopsReads {
        extern "C" fn end(number: i32) {
            stop_reads();
            // It ends the way it does without a handler.
            // SAFETY: both may be called in a handler.
            unsafe {
                signal(number, None);
                raise(number);
            }
        }
        // SAFETY: `end` only makes system calls and reads `READS`.
        unsafe { signal(SIGTERM, Some(end)) };
        StopsReads
    }
}

impl Drop for StopsReads {
    fn drop(&mut self) {
        stop_reads();
    }
}

/// Runs `command` to its end, or stops it after `limit` with everything it
/// started. It gets a process group of its own for that, because Omarchy's
/// commands are scripts and the program that hangs is a child of one.
fn status_within(command: &mut Command, limit: Duration) -> io::Result<ExitStatus> {
    let mut child = command.process_group(0).spawn()?;
    let group = child.id() as i32;
    let noted = Noted::of(group);
    let (ended, end) = mpsc::channel::<()>();
    let guard = std::thread::Builder::new().spawn(move || {
        let late = end.recv_timeout(limit) == Err(RecvTimeoutError::Timeout);
        if late {
            // SAFETY: a plain system call. The number stays the group's own
            // until the wait below is over, and `ended` goes right after it.
            unsafe { kill(-group, SIGKILL) };
        }
        late
    });
    let status = child.wait()?;
    drop(noted);
    drop(ended);
    // With no thread to be had there was no limit, as in `run`.
    match guard.is_ok_and(|guard| guard.join().unwrap_or(false)) {
        true => Err(io::ErrorKind::TimedOut.into()),
        false => Ok(status),
    }
}

/// Whether the kernel lists a Bluetooth adapter, or a switch for one. Some
/// laptops take the adapter away while its switch is off, so a switch counts
/// too. Only a clear no is a no, and what cannot be read counts as a yes.
fn bluetooth_in(class: &Path) -> bool {
    let listed = |name: &str| match std::fs::read_dir(class.join(name)) {
        Ok(entries) => entries.collect::<io::Result<Vec<_>>>(),
        // The kernel makes each folder when it loads the part it is for.
        Err(e) if e.kind() == io::ErrorKind::NotFound && class.is_dir() => Ok(Vec::new()),
        Err(e) => Err(e),
    };
    let (Ok(adapters), Ok(switches)) = (listed("bluetooth"), listed("rfkill")) else {
        return true;
    };
    let other = |kind: String| kind.trim() != "bluetooth";
    !adapters.is_empty() || switches.iter().any(|switch| !std::fs::read_to_string(switch.path().join("type")).is_ok_and(other))
}

/// A mouse or a headset has a battery too. The kernel says `Device` for those.
fn battery_in(class: &Path) -> bool {
    let supplies = match std::fs::read_dir(class.join("power_supply")) {
        Ok(supplies) => supplies.flatten(),
        Err(why) => return why.kind() != io::ErrorKind::NotFound || !class.is_dir(),
    };
    let says = |supply: &Path, what: &str| std::fs::read_to_string(supply.join(what)).unwrap_or_default().trim().to_string();
    let mut all = supplies.map(|supply| supply.path());
    all.any(|supply| ["Battery", "UPS"].contains(&says(&supply, "type").as_str()) && says(&supply, "scope") != "Device")
}

/// The control group of a process. There is none to read once it has ended.
fn group_of(pid: &str) -> Option<String> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
    Some(text.trim_end().to_string())
}

enum Ended {
    Exit(ExitStatus),
    Opened(App),
}

/// Runs `command` to its end, or until it has become an app.
///
/// Omarchy's launchers end in `exec`, so the process that was started turns into
/// the browser or the terminal and lives as long as its window. The desktop puts
/// each app in a control group of its own first. A script stays in the one it was
/// started in, so that tells the two apart.
fn status_or_app(command: &mut Command) -> io::Result<Ended> {
    const LOOK: Duration = Duration::from_millis(20);
    let (hand, taken) = mpsc::channel::<Child>();
    let (ended, end) = mpsc::channel();
    let waiter = move || {
        let status = taken.recv().map(|mut child| child.wait());
        let _ = status.map(|status| ended.send(status));
    };
    if std::thread::Builder::new().spawn(waiter).is_err() {
        return command.status().map(Ended::Exit);
    }
    let child = command.spawn()?;
    let (pid, own) = (child.id(), group_of("self"));
    let _ = hand.send(child);
    loop {
        match end.recv_timeout(LOOK) {
            Ok(status) => return status.map(Ended::Exit),
            Err(RecvTimeoutError::Disconnected) => return Err(io::ErrorKind::BrokenPipe.into()),
            Err(RecvTimeoutError::Timeout) => {
                if let Some(group) = group_of(&pid.to_string()).filter(|now| Some(now) != own.as_ref() && is_app(now)) {
                    return Ok(Ended::Opened(App { pid, group }));
                }
            }
        }
    }
}

/// Whether a line of `/proc/<pid>/cgroup` names a scope for an app.
fn is_app(group: &str) -> bool {
    group.rsplit('/').next().is_some_and(|last| last.starts_with("app-") && last.ends_with(".scope"))
}

/// A file with no name, for the user alone. It is gone once nobody has it open.
fn scratch_file() -> io::Result<File> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
    let name = format!("makase-{}-{}-{nanos:x}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    let path = std::env::temp_dir().join(name);
    // `create_new` refuses a file or link that is already there.
    let file = std::fs::OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(&path)?;
    std::fs::remove_file(&path)?;
    Ok(file)
}

/// Everything in `file`. A program that still writes to it shares its place
/// in the file, so that place is left alone.
fn whole(file: &File) -> io::Result<Vec<u8>> {
    let mut bytes = vec![0; usize::try_from(file.metadata()?.len()).unwrap_or(0)];
    let mut read = 0;
    while read < bytes.len() {
        match file.read_at(&mut bytes[read..], read as u64) {
            Ok(0) => break,
            Ok(n) => read += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    bytes.truncate(read);
    Ok(bytes)
}

/// A variable of the environment. The XDG rules say that an empty one counts
/// as not set, and Omarchy treats its own the same way.
pub fn env(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|value| !value.is_empty())
}

/// Where Makase keeps its state and where the user's own config lives.
#[derive(Debug, Clone)]
pub struct Paths {
    pub home: PathBuf,
    pub state_dir: PathBuf,
    pub hypr_dir: PathBuf,
    /// `~/.config/omarchy`, home of `shell.json` and the user's backgrounds.
    pub omarchy_dir: PathBuf,
    /// `~/.local/state/omarchy`, where Omarchy keeps the current theme.
    pub omarchy_state: PathBuf,
    /// Every folder of `.desktop` files, the user's own first.
    pub app_dirs: Vec<PathBuf>,
    /// Where Omarchy's own menu file may be. The first that is there counts.
    pub menus: Vec<PathBuf>,
    /// The menu entries the user added.
    pub user_menu: PathBuf,
    /// Where the code of Omarchy's shell may be.
    pub shells: Vec<PathBuf>,
}

/// True for a letter that nobody sees, or that turns the text around it. What a
/// window, a song or a menu calls itself is shown without them.
pub fn is_hidden(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// Looks every 10 ms until it is so. False if it never was.
pub fn wait(long: Duration, mut is_so: impl FnMut() -> Result<bool, String>) -> Result<bool, String> {
    let end = Instant::now() + long;
    loop {
        if is_so()? {
            return Ok(true);
        }
        if Instant::now() >= end {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

impl Paths {
    /// Where the commands of Omarchy are, beside each menu file it ships.
    pub fn bins(&self) -> impl Iterator<Item = PathBuf> + '_ {
        let shipped = self.menus.iter().filter(|menu| menu.parent().is_some_and(|folder| folder.ends_with("default/omarchy")));
        shipped.filter_map(|menu| Some(menu.ancestors().nth(3)?.join("bin")))
    }

    pub fn from_env() -> Result<Self, String> {
        let home = env("HOME").map(PathBuf::from).ok_or("HOME is not set")?;
        let state = env("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/state"));
        let config = env("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
        let data = env("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
        let shared = env("XDG_DATA_DIRS")
            .and_then(|dirs| dirs.into_string().ok())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let mut app_dirs = vec![data.join("applications"), data.join("flatpak/exports/share/applications")];
        app_dirs.extend(shared.split(':').filter(|dir| !dir.is_empty()).map(|dir| PathBuf::from(dir).join("applications")));
        app_dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
        let omarchy = env("OMARCHY_PATH").map(PathBuf::from).unwrap_or_else(|| "/usr/share/omarchy".into());
        let roots = [omarchy, home.join(".local/share/omarchy")];
        let menus = roots.each_ref().map(|root| root.join("default/omarchy/omarchy-menu.jsonc"));
        Ok(Paths {
            app_dirs,
            menus: menus.to_vec(),
            shells: roots.map(|root| root.join("shell")).to_vec(),
            // Omarchy looks for this one in `~/.config`, whatever XDG says.
            user_menu: home.join(".config/omarchy/extensions/omarchy-menu.jsonc"),
            state_dir: state.join("makase"),
            hypr_dir: config.join("hypr"),
            omarchy_dir: config.join("omarchy"),
            omarchy_state: state.join("omarchy"),
            home,
        })
    }

    /// Where there is nothing. It goes with `NoDesktop`.
    pub fn nowhere() -> Self {
        let none = PathBuf::from("/nonexistent");
        Paths {
            home: none.clone(),
            state_dir: none.clone(),
            hypr_dir: none.clone(),
            omarchy_dir: none.clone(),
            omarchy_state: none.clone(),
            app_dirs: Vec::new(),
            menus: Vec::new(),
            user_menu: none,
            shells: Vec::new(),
        }
    }

    pub fn shell_json(&self) -> PathBuf {
        self.omarchy_dir.join("shell.json")
    }

    /// The symlink Omarchy points at the background in use.
    pub fn background(&self) -> PathBuf {
        self.omarchy_state.join("current/background")
    }

    pub fn bindings(&self) -> PathBuf {
        self.hypr_dir.join("bindings.lua")
    }

    pub fn pending(&self, id: &str) -> PathBuf {
        self.state_dir.join("pending").join(format!("{id}.json"))
    }

    pub fn journal(&self) -> PathBuf {
        self.state_dir.join("journal.jsonl")
    }
}

/// Makes `dir` if it is missing and closes it to everyone but the user. The
/// state directory holds the undo history and the plan waiting for Enter.
pub fn private_dir(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    // While others could write here, a saved state of the model may be
    // theirs. It is made again in a moment, so it is not worth the doubt.
    if std::fs::metadata(dir)?.permissions().mode() & 0o022 != 0 {
        for entry in std::fs::read_dir(dir)?.flatten() {
            if entry.path().extension().is_some_and(|ending| ending == "state") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

/// Opens `path` for writing, readable by the user alone. A file that is
/// already there, from a release that did not do this, is closed up too.
pub fn open_private(path: &Path, append: bool) -> io::Result<std::fs::File> {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(append)
        .truncate(!append)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    Ok(file)
}

pub fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
pub mod fake {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// The call that has Hyprland read its config again. The errors it has
    /// against it come after `ok` and two empty lines.
    pub const RELOAD: &str = "hyprctl --batch reload ; configerrors";

    /// Records every call and answers from a table keyed by the full command line.
    #[derive(Default)]
    pub struct FakeSystem {
        pub calls: RefCell<Vec<String>>,
        replies: RefCell<Vec<(String, Output)>>,
        once: RefCell<Vec<(String, Output)>>,
        missing: RefCell<Vec<String>>,
        pub no_bluetooth: Cell<bool>,
        pub no_battery: Cell<bool>,
        open: RefCell<Vec<App>>,
        /// The commands that were started with `launch`.
        pub launched: RefCell<Vec<String>>,
    }

    impl FakeSystem {
        pub fn reply(&self, line: &str, stdout: &str) -> &Self {
            self.answer(&self.replies, line, true, stdout, "")
        }

        /// The answer to the next `line` only. After it `reply` counts again.
        pub fn once(&self, line: &str, stdout: &str) -> &Self {
            self.answer(&self.once, line, true, stdout, "")
        }

        pub fn fail(&self, line: &str, stderr: &str) -> &Self {
            self.answer(&self.replies, line, false, "", stderr)
        }

        fn answer(&self, list: &RefCell<Vec<(String, Output)>>, line: &str, ok: bool, stdout: &str, stderr: &str) -> &Self {
            let (stdout, stderr) = (stdout.to_string(), stderr.to_string());
            let opened = None;
            list.borrow_mut().push((line.to_string(), Output { ok, stdout, stderr, opened }));
            self
        }

        /// `line` turns into an app that stays open.
        pub fn opens(&self, line: &str) -> &Self {
            self.reply(line, "");
            let (pid, group) = (self.open.borrow().len() as u32, line.to_string());
            self.open.borrow_mut().push(App { pid, group });
            self.replies.borrow_mut().last_mut().unwrap().1.opened = self.open.borrow().last().cloned();
            self
        }

        /// The user closes every window.
        pub fn close(&self) {
            self.open.borrow_mut().clear();
        }

        /// `program` is not installed, so it cannot be started.
        pub fn missing(&self, program: &str) -> &Self {
            self.missing.borrow_mut().push(program.to_string());
            self
        }

        pub fn ran(&self, line: &str) -> bool {
            self.calls.borrow().iter().any(|c| c == line)
        }

        /// A reload that is also asked for settings. A test that says nothing
        /// about the joint answer gets it put together from those to `RELOAD`
        /// and to `hyprctl getoption <name> -j`. It counts as a `RELOAD`.
        fn reload_and(&self, more: &str) -> io::Result<Output> {
            let mut out = self.run("hyprctl", &words(&["--batch", "reload ; configerrors"]))?;
            let replies = self.replies.borrow();
            for request in more.split(" ; ") {
                let line = format!("hyprctl getoption {} -j", request.trim_start_matches("j/getoption "));
                let said = replies.iter().rev().find(|(l, _)| *l == line).map_or("", |(_, out)| out.stdout.as_str());
                out.stdout += &format!("\n\n\n{said}");
            }
            Ok(out)
        }

        fn has_answer(&self, line: &str) -> bool {
            [&self.once, &self.replies].iter().any(|list| list.borrow().iter().any(|(l, _)| l == line))
        }
    }

    impl System for FakeSystem {
        fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
            if self.missing.borrow().iter().any(|name| name == program) {
                return Err(io::ErrorKind::NotFound.into());
            }
            let mut line = program.to_string();
            for a in args {
                line.push(' ');
                line.push_str(a);
            }
            self.calls.borrow_mut().push(line.clone());
            let next = self.once.borrow().iter().position(|(l, _)| *l == line);
            if let Some(at) = next {
                return Ok(self.once.borrow_mut().remove(at).1);
            }
            if let Some(more) = line.strip_prefix(RELOAD).and_then(|more| more.strip_prefix(" ; ")).filter(|_| !self.has_answer(&line)) {
                return self.reload_and(more);
            }
            let replies = self.replies.borrow();
            // Later replies win, so a test can override an earlier default.
            Ok(replies.iter().rev().find(|(l, _)| *l == line).map(|(_, o)| o.clone()).unwrap_or(Output {
                ok: true,
                // Hyprland read its config again and likes it.
                stdout: if line == RELOAD { "ok\n\n\n".into() } else { String::new() },
                ..Default::default()
            }))
        }

        fn has_bluetooth(&self) -> bool {
            !self.no_bluetooth.get()
        }

        fn has_battery(&self) -> bool {
            !self.no_battery.get()
        }

        fn launch(&self, program: &str, args: &[String]) -> io::Result<Output> {
            let out = self.run(program, args)?;
            self.launched.borrow_mut().extend(self.calls.borrow().last().cloned());
            Ok(out)
        }

        fn is_open(&self, app: &App) -> bool {
            self.open.borrow().contains(app)
        }

        /// From the same table, under `hypr <request>`. A change that no test
        /// has an answer for is `ok`, as most are.
        fn hypr(&self, request: &str) -> io::Result<String> {
            assert!(is_for_hyprland(request), "Hyprland is never sent `{request}`");
            let is_set = self.has_answer(&format!("hypr {request}"));
            let out = self.run("hypr", &words(&[request]))?;
            match out.ok {
                true if !is_set && request.starts_with("dispatch ") => Ok("ok".into()),
                true => Ok(out.stdout),
                false => Err(io::Error::other(out.stderr)),
            }
        }

        fn detach(&self, program: &str, args: &[String]) -> io::Result<()> {
            if self.missing.borrow().iter().any(|name| name == program) {
                return Err(io::ErrorKind::NotFound.into());
            }
            let line = [&words(&["detached", program]), args].concat().join(" ");
            self.calls.borrow_mut().push(line);
            Ok(())
        }
    }

    static NEXT: AtomicU32 = AtomicU32::new(0);

    /// A fresh state dir and Hyprland dir under the system temp dir.
    pub fn temp_paths() -> Paths {
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("makase-test-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths {
            home: root.join("home"),
            state_dir: root.join("state"),
            hypr_dir: root.join("hypr"),
            omarchy_dir: root.join("omarchy"),
            omarchy_state: root.join("omarchy-state"),
            app_dirs: vec![root.join("applications")],
            menus: vec![root.join("omarchy-menu.jsonc")],
            shells: vec![root.join("shell")],
            user_menu: root.join("user-menu.jsonc"),
        };
        for dir in [&paths.home, &paths.state_dir, &paths.hypr_dir, &paths.omarchy_dir, &paths.omarchy_state] {
            std::fs::create_dir_all(dir).unwrap();
        }
        paths
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str) -> Output {
        RealSystem.run("sh", &words(&["-c", script])).unwrap()
    }

    #[test]
    fn a_command_gives_its_output_and_how_it_ended() {
        let out = sh("echo said; echo warned >&2");
        assert_eq!((out.ok, out.stdout.as_str(), out.stderr.as_str()), (true, "said\n", "warned\n"));
        assert!(!sh("exit 3").ok);
        assert_eq!(sh("i=0; while [ $i -lt 20000 ]; do echo 0123456789; i=$((i+1)); done").stdout.len(), 220_000);
        // Nothing to read, so a command that asks does not wait for an answer.
        assert_eq!(sh("cat; echo done").stdout, "done\n");
        assert_eq!(RealSystem.run("makase-has-no-such-program", &[]).unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn an_app_is_told_from_a_script_by_its_group() {
        let of = |last: &str| is_app(&format!("0::/user.slice/user-1000.slice/user@1000.service/{last}"));
        assert!(of("app.slice/app-graphical.slice/app-Hyprland-foot-1a2b.scope"));
        for other in ["session.slice/omarchy-shell.service", "app.slice/app-foot.service", "app.slice/run-u12.scope", ""] {
            assert!(!of(other), "{other}");
        }
        let out = RealSystem.launch("sh", &words(&["-c", "sleep 0.1; echo said; exit 3"])).unwrap();
        assert_eq!((out.ok, out.stdout.as_str(), out.opened), (false, "said\n", None));
        assert_eq!(RealSystem.launch("makase-has-no-such-program", &[]).unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn an_app_is_open_until_its_process_is_gone() {
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        let group = group_of(&child.id().to_string()).unwrap();
        let app = App { pid: child.id(), group };
        assert!(RealSystem.is_open(&app));
        assert!(!RealSystem.is_open(&App {
            group: "0::/app-other.scope".into(),
            ..app.clone()
        }));
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!RealSystem.is_open(&app));
    }

    #[test]
    fn a_program_the_command_leaves_running_is_not_waited_for() {
        let started = std::time::Instant::now();
        let mark = std::env::temp_dir().join(format!("makase-left-running-{}", std::process::id()));
        let _ = std::fs::remove_file(&mark);
        let out = sh(&format!("(sleep 2; echo still here; echo alive > '{}') & echo ready", mark.display()));
        assert_eq!((out.ok, out.stdout.as_str()), (true, "ready\n"));
        assert!(started.elapsed().as_millis() < 1500, "{:?}", started.elapsed());
        // It can go on writing, so it is not stopped by a closed pipe.
        let alive = || std::fs::read_to_string(&mark).is_ok_and(|text| text == "alive\n");
        while !alive() && started.elapsed().as_secs() < 10 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(alive());
        let _ = std::fs::remove_file(&mark);
    }

    /// Asks a Hyprland that does `answer` with each question it gets. Returns
    /// what it was asked, and what came of it.
    fn asked(args: &[&str], answer: fn(UnixStream)) -> (String, Option<String>) {
        with_hyprland(answer, |socket| ask_hyprland(socket, &words(args)))
    }

    fn with_hyprland<T>(answer: fn(UnixStream), ask: impl FnOnce(&Path) -> T) -> (String, T) {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let socket = std::env::temp_dir().join(format!("makase-{}-{}.sock", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_file(&socket);
        let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let hyprland = std::thread::spawn(move || {
            let (mut from, _) = listener.accept().unwrap();
            let mut question = [0; 200];
            let n = from.read(&mut question).unwrap();
            answer(from);
            String::from_utf8_lossy(&question[..n]).into_owned()
        });
        let said = ask(&socket);
        let _ = std::fs::remove_file(&socket);
        (hyprland.join().unwrap(), said)
    }

    #[test]
    fn a_request_to_hyprland_gets_the_whole_answer() {
        let say = |request: &'static str, answer, ms| with_hyprland(answer, move |socket| say_to_hyprland(socket, request, Duration::from_millis(ms)));
        let in_two = |mut to: UnixStream| {
            to.write_all(b"{\"title\": \"\xff").unwrap();
            std::thread::sleep(Duration::from_millis(50));
            to.write_all(b"\"}").unwrap();
        };
        let (question, said) = say("j/activewindow", in_two, 20_000);
        assert_eq!((question.as_str(), said.unwrap().as_str()), ("j/activewindow", "{\"title\": \"\u{fffd}\"}"));
        // One that never answers, and one that never stops.
        let silent = |_open: UnixStream| std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(say("dispatch x", silent, 100).1.unwrap_err().kind(), io::ErrorKind::TimedOut);
        let chatty = |mut to: UnixStream| while to.write_all(b"more").is_ok() {};
        assert_eq!(say("dispatch x", chatty, 100).1.unwrap_err().kind(), io::ErrorKind::TimedOut);
        for never in ["/reload", "[[BATCH]]dispatch x", "eval x", "keyword a b", ""] {
            let nowhere = Path::new("/nowhere/.socket.sock");
            assert_eq!(say_to_hyprland(nowhere, never, Duration::from_secs(1)).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        }
    }

    #[test]
    fn a_program_is_started_and_left_alone() {
        let started = std::time::Instant::now();
        let mark = std::env::temp_dir().join(format!("makase-detached-{}", std::process::id()));
        let _ = std::fs::remove_file(&mark);
        let script = format!("sleep 1; echo \"$1\" > '{}'", mark.display());
        RealSystem.detach("sh", &words(&["-c", &script, "sh", "two words"])).unwrap();
        assert!(started.elapsed().as_millis() < 900, "{:?}", started.elapsed());
        let wrote = || std::fs::read_to_string(&mark).is_ok_and(|text| text == "two words\n");
        while !wrote() && started.elapsed().as_secs() < 20 {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(wrote());
        let _ = std::fs::remove_file(&mark);
        assert_eq!(RealSystem.detach("makase-has-no-such-program", &[]).unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn the_fake_answers_for_hyprland_from_its_table() {
        let sys = fake::FakeSystem::default();
        sys.reply("hypr j/activewindow", "{}")
            .reply("hypr dispatch a", "no such window")
            .reply("hypr dispatch b", "");
        sys.fail("hypr j/monitors", "gone");
        let say = |request: &str| sys.hypr(request).map_err(|why| why.to_string());
        assert_eq!(say("j/activewindow"), Ok("{}".into()));
        assert_eq!(
            (say("dispatch a"), say("dispatch b"), say("dispatch c")),
            (Ok("no such window".into()), Ok("".into()), Ok("ok".into()))
        );
        assert_eq!(say("j/monitors"), Err("gone".into()));
        sys.detach("makase", &words(&["focus-new", "firefox"])).unwrap();
        assert!(sys.ran("hypr dispatch c") && sys.ran("detached makase focus-new firefox"));
    }

    /// Runs the two scripts as Omarchy 4.5.0 and 4.6.2 ship them beside the
    /// look at the file. `cmp` finds no difference between those releases.
    #[test]
    fn a_flag_file_says_what_omarchy_says() {
        let paths = fake::temp_paths();
        let (bin, toggles) = (paths.home.join("bin"), paths.home.join(".local/state/omarchy/toggles"));
        for dir in [&bin, &toggles.join("hypr"), &toggles.join("a-folder"), &toggles.join("hypr/a-folder.lua")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        for (_, script, does) in FLAGS {
            std::fs::write(
                bin.join(script),
                format!("#!/bin/bash\n\n# omarchy:summary=Check a flag\n# omarchy:args=<flag-name>\n\n{does}\n"),
            )
            .unwrap();
        }
        for file in ["bar-off", "hypr/window-no-gaps.lua", "hypr/plain"] {
            std::fs::write(toggles.join(file), "").unwrap();
        }
        std::os::unix::fs::symlink(toggles.join("bar-off"), toggles.join("a-link")).unwrap();
        std::os::unix::fs::symlink("/nonexistent", toggles.join("a-dead-link")).unwrap();
        let mut said = Vec::new();
        for name in ["bar-off", "window-no-gaps", "suspend-off", "a-folder", "a-link", "a-dead-link", "plain"] {
            for (asks, script, _) in FLAGS {
                let omarchy = Command::new("bash").arg(bin.join(script)).arg(name).env("HOME", &paths.home).output().unwrap();
                let args = [asks, &[name]].concat();
                assert_eq!(flag_file(&words(&args), &bin, &paths.home), Some(omarchy.status.success()), "{args:?}");
                said.push(omarchy.status.success());
            }
        }
        assert!(said.contains(&true) && said.contains(&false));

        let asks = |args: &[&str]| flag_file(&words(args), &bin, &paths.home);
        for other in [
            &["toggle", "enabled"][..],
            &["toggle", "bar", "off"],
            &["toggle", "enabled", "../toggles/bar-off"],
            &["toggle", "enabled", ""],
            &[],
        ] {
            assert_eq!(asks(other), None, "{other:?}");
        }
        // An Omarchy that looks somewhere else is asked, and so is one without
        // the script.
        let script = bin.join(FLAGS[0].1);
        for text in [
            "[[ -f \"$XDG_STATE_HOME/omarchy/toggles/$1\" ]]\n".to_string(),
            format!("{}\nexit 1\n", FLAGS[0].2),
            String::new(),
        ] {
            std::fs::write(&script, text).unwrap();
            assert_eq!(asks(&["toggle", "enabled", "bar-off"]), None);
        }
        std::fs::remove_file(&script).unwrap();
        assert_eq!(asks(&["toggle", "enabled", "bar-off"]), None);
        assert_eq!(asks(&["hyprland", "toggle", "enabled", "window-no-gaps"]), Some(true));
    }

    /// Runs the parts of Omarchy 4.6.3 that find a script beside `script_of`.
    /// They need a newer bash than a Mac has.
    #[test]
    fn a_script_of_omarchy_is_found_as_omarchy_finds_it() {
        let home = fake::temp_paths().home;
        let (bin, system) = (home.join("bin"), home.join("system"));
        let add = |dir: &Path, name: &str, text: &str, mode: u32| {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(name), text).unwrap();
            std::fs::set_permissions(dir.join(name), std::fs::Permissions::from_mode(mode)).unwrap();
        };
        let omarchy = include_str!("../tests/fixtures/omarchy-4.6.3.sh");
        add(&bin, "omarchy", omarchy, 0o755);
        for (name, args) in [
            ("omarchy-bar", ""),
            ("omarchy-toggle", "<flag-name> [toggle|on|off]"),
            ("omarchy-toggle-bar", "[toggle|on|off]"),
            ("omarchy-hyprland-corners", "[theme|sharp|rounded]"),
            ("omarchy-theme-set", "<theme-name>"),
            ("omarchy-theme-set-t3code", ""),
            ("omarchy-two", "[a] <b>"),
        ] {
            let args = if args.is_empty() { String::new() } else { format!("# omarchy:args={args}\n") };
            add(&bin, name, &format!("#!/bin/bash\n\n# omarchy:summary=A test\n{args}\necho \"$0|$*\"\n"), 0o755);
        }
        add(&bin, "omarchy-bar-position", "echo never\n", 0o644);
        add(&system, "omarchy-dock", "#!/bin/bash\necho \"$0|$*\"\n", 0o755);
        let found = |args: &[&str]| {
            let args = words(args);
            script_of(&args, &bin, &system).map(|(script, n)| format!("{}|{}\n", script.display(), args[n..].join(" ")))
        };
        let sure = [
            &["bar", "position", "bottom"][..],
            &["bar", "position"],
            &["toggle", "bar"],
            &["toggle", "bar", "off"],
            &["toggle", "screensaver-off"],
            &["hyprland", "corners"],
            &["hyprland", "corners", "rounded"],
            &["theme", "set", "Tokyo Night"],
        ];
        for args in sure {
            assert!(found(args).is_some(), "{args:?}");
        }
        // Help, another folder, no such command, and words with a way of their own.
        let other = [
            &["theme", "set"][..],
            &["toggle", "bar", "--help"],
            &["bar", "-h"],
            &["dock", "position"],
            &["nothing", "here"],
            &["commands", "--all"],
            &["reboot"],
            &["two"],
            &["--help"],
            &[],
        ];
        for args in other {
            assert_eq!(found(args), None, "{args:?}");
        }
        // A word with commands below it may be for one of those.
        assert!(found(&["theme", "set"]).is_none() && found(&["theme", "set", "t3code"]).is_some());
        add(&bin, "omarchy-bar-position-left", "#!/bin/bash\n", 0o755);
        assert_eq!(found(&["bar", "position"]), None);
        assert!(found(&["bar", "position", "left"]).is_some_and(|said| said.ends_with("omarchy-bar-position-left|\n")));
        std::fs::remove_file(bin.join("omarchy-bar-position-left")).unwrap();

        #[cfg(target_os = "linux")]
        for args in sure {
            let out = Command::new("bash")
                .arg(bin.join("omarchy"))
                .args(args)
                .env("OMARCHY_SYSTEM_BIN_DIR", &system)
                .output()
                .unwrap();
            assert_eq!(Some(String::from_utf8_lossy(&out.stdout).into_owned()), found(args), "{args:?}");
        }

        // An Omarchy that finds its scripts in another way is left to do it.
        for (from, to) in [
            ("exec \"$binary_path\" \"${remaining[@]}\"", "exec sudo \"$binary_path\" \"${remaining[@]}\""),
            ("set -o pipefail", "export OMARCHY_X=1"),
            ("  *)\n    dispatch_fast_or_help \"$@\"", "  *)\n    dispatch_fast_or_help new \"$@\""),
        ] {
            assert!(omarchy.contains(from), "{from}");
            add(&bin, "omarchy", &omarchy.replace(from, to), 0o755);
            assert_eq!(found(&["toggle", "bar"]), None, "{to}");
        }
        // What is only about help may change.
        add(&bin, "omarchy", &omarchy.replace("echo \"help\"", "echo \"more help\""), 0o755);
        assert!(found(&["toggle", "bar"]).is_some());
        std::fs::remove_file(bin.join("omarchy")).unwrap();
        assert_eq!(found(&["toggle", "bar"]), None);
    }

    /// Each way to start a command, in a process of its own, because it is about
    /// where that finds `omarchy`.
    #[test]
    fn omarchy_is_not_started_to_find_its_script() {
        const RAN: &str = "MAKASE_TEST_RAN";
        let args = words(&["toggle", "bar", "off"]);
        if let Some(ran) = std::env::var_os(RAN) {
            let begun = RealSystem.begin("omarchy", &args).unwrap().end(&mut |over| over);
            for out in [
                RealSystem.run("omarchy", &args),
                RealSystem.launch("omarchy", &args),
                RealSystem.ask("omarchy", &args),
                begun,
            ] {
                assert!(out.unwrap().stdout.ends_with("/omarchy-toggle-bar|off\n"));
            }
            assert!(!Path::new(&ran).exists());
            return;
        }
        let home = fake::temp_paths().home;
        for (name, text) in [
            ("omarchy", include_str!("../tests/fixtures/omarchy-4.6.3.sh")),
            ("omarchy-toggle-bar", "#!/bin/bash\necho \"$0|$*\"\n"),
        ] {
            std::fs::write(home.join(name), text).unwrap();
            std::fs::set_permissions(home.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut this = Command::new(std::env::current_exe().unwrap());
        this.args(["--exact", "system::tests::omarchy_is_not_started_to_find_its_script"])
            .env(RAN, home.join("ran"));
        this.env("PATH", format!("{}:/usr/bin:/bin", home.display()));
        let out = this.output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
    }

    #[test]
    fn a_change_is_made_before_its_command_has_ended() {
        let dir = fake::temp_paths().home;
        let (made, through) = (dir.join("made"), dir.join("through"));
        let begin = |script: &str| {
            RealSystem
                .begin("sh", &words(&["-c", script, "sh", &made.to_string_lossy(), &through.to_string_lossy()]))
                .unwrap()
        };
        let out = begin("touch \"$1\"; sleep 2; touch \"$2\"").end(&mut |_| made.exists()).unwrap();
        assert!(out.ok && !through.exists());
        // The next step waits for the rest.
        finish_left();
        assert!(through.exists());

        // One that fails before that has failed, and says why.
        let out = begin("echo no >&2; exit 3").end(&mut |_| false).unwrap();
        assert_eq!((out.ok, out.stderr.as_str()), (false, "no\n"));
        // It ended well and still nothing changed.
        let out = begin("exit 0").end(&mut |_| false).unwrap();
        assert_eq!((out.ok, out.stderr.is_empty()), (false, false));
        // A moment after the end is soon enough, and who knows no better goes by the end.
        let mut looks = 0;
        let mut later = |over: bool| {
            looks += i32::from(over);
            looks > 3
        };
        assert!(begin("echo said").end(&mut later).unwrap().ok);
        let out = begin("echo said").end(&mut |over| over).unwrap();
        assert_eq!((out.ok, out.stdout.as_str()), (true, "said\n"));
        assert!(RealSystem.begin("makase-has-no-such-program", &[]).is_err());
    }

    /// Who waits for `makase apply` starts the next change after it.
    #[test]
    fn a_process_ends_after_the_commands_it_left() {
        const MARK: &str = "MAKASE_TEST_LEAVES";
        let start = |mark: &Path| RealSystem.begin("sh", &words(&["-c", "sleep 1; touch \"$1\"", "sh", &mark.to_string_lossy()])).unwrap();
        // The process below.
        if let Some(mark) = std::env::var_os(MARK) {
            start(Path::new(&mark)).end(&mut |_| true).unwrap();
            std::process::exit(if Path::new(&mark).exists() { 1 } else { 0 });
        }
        let mark = fake::temp_paths().home.join("through");
        let mut this = Command::new(std::env::current_exe().unwrap());
        this.args(["--exact", "system::tests::a_process_ends_after_the_commands_it_left"]).env(MARK, &mark);
        assert!(this.output().unwrap().status.success(), "the command was waited for before the end");
        assert!(mark.exists());
    }

    #[test]
    fn a_reload_of_hyprland_is_news() {
        let socket = fake::temp_paths().home.join("s");
        let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let mut news = News::open(&socket).unwrap();
        let (mut hyprland, _) = listener.accept().unwrap();
        let mut after = |said: &str| {
            hyprland.write_all(said.as_bytes()).unwrap();
            news.has_reloaded()
        };
        assert_eq!(
            [
                "",
                "openlayer>>x\nwindowtitle>>configreloaded>>\nconfigre",
                "loaded>>\nclose",
                "layer>>x\n",
                "configreloaded>>\nworkspace>>2\n"
            ]
            .map(&mut after),
            [false, false, true, false, true]
        );
        drop(hyprland);
        assert!(!news.has_reloaded());
        assert!(News::open(Path::new("/nowhere/.socket2.sock")).is_none());
    }

    #[test]
    fn a_night_light_that_just_started_does_not_count() {
        let light = |mut to: UnixStream| to.write_all(b"4000\n").unwrap();
        let (question, warmths) = with_hyprland(light, |socket| [BOOTED, Duration::ZERO].map(|age| warmth_at(socket, age)));
        assert_eq!((question.as_str(), warmths), ("temperature", [None, Some(4000)]));
        assert_eq!(warmth_at(Path::new("/nowhere/.hyprsunset.sock"), Duration::ZERO), None);
    }

    #[test]
    fn hyprland_is_asked_on_its_socket() {
        let (question, said) = asked(&["getoption", "general:gaps_in", "-j"], |mut to| to.write_all(b"{\"int\": 5}\n").unwrap());
        assert_eq!((question.as_str(), said.as_deref()), ("j/getoption general:gaps_in", Some("{\"int\": 5}\n")));
        let reload = ["--batch", "reload ; configerrors"];
        let (question, said) = asked(&reload, |mut to| to.write_all(b"ok\n\n\na.lua:4: no\n").unwrap());
        assert_eq!((question.as_str(), said.as_deref()), ("[[BATCH]]reload ; configerrors", Some("ok\n\n\na.lua:4: no\n")));
        assert_eq!(asked(&["configerrors"], |mut to| to.write_all(b"\n").unwrap()).1.as_deref(), Some("\n"));
    }

    #[test]
    fn a_reload_can_be_asked_for_settings_too() {
        let all = ["--batch", "reload ; configerrors ; j/getoption a ; j/getoption b"];
        let (question, said) = asked(&all, |mut to| to.write_all(b"ok\n\n\n\n\n\n\n{\"int\": 1}\n\n\n\n{\"int\": 2}\n").unwrap());
        assert_eq!(question, format!("[[BATCH]]{}", all[1]));
        assert_eq!(said.as_deref(), Some("ok\n\n\n\n\n\n\n{\"int\": 1}\n\n\n\n{\"int\": 2}\n"));
        let cut: [fn(UnixStream); 3] = [
            |mut to| to.write_all(b"ok\n\n\na.lua:4: no\n").unwrap(),
            |mut to| to.write_all(b"ok\n\n\n\n\n\n\n{\"int\": 1}\n").unwrap(),
            |mut to| to.write_all(b"ok\n\n\n\n\n\n\n{\"int\": 1}\n\n\n\n{\"int\":").unwrap(),
        ];
        for answer in cut {
            assert_eq!(asked(&all, answer).1, None);
        }

        let sys = fake::FakeSystem::default();
        sys.once(fake::RELOAD, "ok\n\n\na.lua:4: no\n").reply("hyprctl getoption a -j", "{\"int\": 1}");
        let said = sys.run("hyprctl", &words(&["--batch", "reload ; configerrors ; j/getoption a"])).unwrap();
        assert_eq!(said.stdout, "ok\n\n\na.lua:4: no\n\n\n\n{\"int\": 1}");
        assert!(sys.ran(fake::RELOAD) && !sys.ran("hyprctl getoption a -j"));
    }

    #[test]
    fn hyprctl_is_left_to_ask_when_the_socket_gives_no_whole_answer() {
        let reload = ["--batch", "reload ; configerrors"];
        for args in [&["getoption", "general:gaps_in", "-j"][..], &["configerrors"], &reload] {
            assert_eq!(asked(args, drop).1, None);
        }
        // Cut off after the first answer, it must not pass for a config without
        // errors.
        let cut: [fn(UnixStream); 3] = [
            |mut to| to.write_all(b"ok").unwrap(),
            |mut to| to.write_all(b"ok\n\n\n").unwrap(),
            |mut to| to.write_all(b"ok\n\n\na.lua:4: n").unwrap(),
        ];
        for answer in cut {
            assert_eq!(asked(&reload, answer).1, None);
        }
        assert_eq!(asked(&reload, |mut to| to.write_all(b"ok\n\n\n\n").unwrap()).1.as_deref(), Some("ok\n\n\n\n"));
        assert_eq!(asked(&["getoption", "x", "-j"], |mut to| to.write_all(b"{\"int\":").unwrap()).1, None);
        // One that never answers is not waited for long.
        let started = std::time::Instant::now();
        assert_eq!(asked(&["configerrors"], |_open| std::thread::sleep(Duration::from_millis(3000))).1, None);
        assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
        // Nor is it asked a second time.
        assert!(HYPRLAND_IS_SILENT.load(Ordering::Relaxed));
        // No such socket, and a question that is not one of these.
        assert_eq!(ask_hyprland(Path::new("/nowhere/.socket.sock"), &words(&["configerrors"])), None);
        assert_eq!(ask_hyprland(Path::new("/nowhere/.socket.sock"), &words(&["version"])), None);
    }

    #[test]
    fn a_read_that_hangs_is_given_up_with_all_it_started() {
        let mark = std::env::temp_dir().join(format!("makase-hangs-{}", std::process::id()));
        let _ = std::fs::remove_file(&mark);
        let started = std::time::Instant::now();
        let script = format!("(sleep 2; echo alive > '{}') & sleep 60", mark.display());
        let out = RealSystem.start("sh", &words(&["-c", &script]), Some(Duration::from_millis(200)), false);
        assert_eq!(out.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
        std::thread::sleep(Duration::from_millis(2500));
        assert!(!mark.exists());
        // One that ends in time is as it was.
        let out = RealSystem.ask("sh", &words(&["-c", "echo said; echo warned >&2; exit 3"])).unwrap();
        assert_eq!((out.ok, out.stdout.as_str(), out.stderr.as_str()), (false, "said\n", "warned\n"));
        assert_eq!(RealSystem.ask("makase-has-no-such-program", &[]).unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    /// A session ends while `df` hangs on a network drive that is gone.
    #[test]
    fn a_read_that_hangs_ends_with_the_process_that_asked() {
        const MARK: &str = "MAKASE_TEST_READS";
        // The process below.
        if let Some(mark) = std::env::var_os(MARK) {
            let stops = StopsReads::from_now();
            let script = "echo $$ > \"$1.new\"; mv \"$1.new\" \"$1\"; sleep 60; exit 3";
            let args = words(&["-c", script, "sh", &mark.to_string_lossy()]);
            std::thread::spawn(move || RealSystem.ask("sh", &args));
            assert!(wait(Duration::from_secs(8), || Ok(Path::new(&mark).exists())).unwrap());
            if std::env::var_os("MAKASE_TEST_WAITS").is_some() {
                std::thread::sleep(Duration::from_secs(8));
            }
            drop(stops);
            std::process::exit(0);
        }
        for waits in [false, true] {
            let mark = fake::temp_paths().home.join("group");
            let mut this = Command::new(std::env::current_exe().unwrap());
            this.args(["--exact", "system::tests::a_read_that_hangs_ends_with_the_process_that_asked"]).env(MARK, &mark);
            if waits {
                this.env("MAKASE_TEST_WAITS", "1");
            }
            let mut this = this.stdout(Stdio::null()).spawn().unwrap();
            assert!(wait(Duration::from_secs(8), || Ok(mark.exists())).unwrap());
            let group: i32 = std::fs::read_to_string(&mark).unwrap().trim().parse().unwrap();
            if waits {
                // SAFETY: a plain system call, about a process that is waited for below.
                unsafe { kill(this.id() as i32, SIGTERM) };
            }
            let status = this.wait().unwrap();
            use std::os::unix::process::ExitStatusExt;
            assert_eq!(status.signal(), waits.then_some(SIGTERM), "{status:?}");
            // SAFETY: signal 0 only asks whether the group is there.
            assert!(wait(Duration::from_secs(2), || Ok(unsafe { kill(-group, 0) } != 0)).unwrap(), "the read goes on");
        }
    }

    #[test]
    fn only_a_computer_that_lists_no_bluetooth_has_none() {
        let class = fake::temp_paths().home.join("class");
        let (adapters, switches) = (class.join("bluetooth"), class.join("rfkill"));
        // Without the folder around them nothing is known.
        assert!(bluetooth_in(&class));
        std::fs::create_dir_all(&class).unwrap();
        assert!(!bluetooth_in(&class));
        std::fs::create_dir_all(&adapters).unwrap();
        std::fs::create_dir_all(switches.join("rfkill0")).unwrap();
        // A switch that does not say what it is for.
        assert!(bluetooth_in(&class));
        std::fs::write(switches.join("rfkill0/type"), "wlan\n").unwrap();
        assert!(!bluetooth_in(&class));
        // The switch of a laptop whose adapter is gone while it is off.
        std::fs::create_dir_all(switches.join("rfkill1")).unwrap();
        std::fs::write(switches.join("rfkill1/type"), "bluetooth\n").unwrap();
        assert!(bluetooth_in(&class));
        std::fs::remove_dir_all(switches.join("rfkill1")).unwrap();
        assert!(!bluetooth_in(&class));
        std::fs::create_dir_all(adapters.join("hci0")).unwrap();
        assert!(bluetooth_in(&class));
        // A file where the folder should be cannot be listed.
        std::fs::remove_dir_all(&adapters).unwrap();
        std::fs::write(&adapters, "").unwrap();
        assert!(bluetooth_in(&class));
        std::fs::remove_file(&adapters).unwrap();
        std::fs::remove_dir_all(&switches).unwrap();
        std::fs::write(&switches, "").unwrap();
        assert!(bluetooth_in(&class));
    }

    #[test]
    fn the_bar_is_written_next_to_where_it_goes() {
        let home = std::env::temp_dir().join(format!("makase-beside-{}", std::process::id()));
        let folder = home.join(".config/omarchy");
        let of = |line: &[&str]| beside_the_bar(&words(line), &home);
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(of(&["bar", "position", "left"]), None, "there is nothing to replace");
        std::fs::write(folder.join("shell.json"), "{}").unwrap();
        assert_eq!(of(&["bar", "position", "left"]), Some(folder.clone()));
        assert_eq!(of(&["dock", "autohide", "on"]), Some(folder));
        assert_eq!((of(&["theme", "set", "nord"]), of(&[])), (None, None));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_mouse_is_no_battery_of_the_computer() {
        let class = std::env::temp_dir().join(format!("makase-battery-{}", std::process::id()));
        let supply = |name: &str, kind: &str, scope: &str| {
            let at = class.join("power_supply").join(name);
            std::fs::create_dir_all(&at).unwrap();
            std::fs::write(at.join("type"), format!("{kind}\n")).unwrap();
            if !scope.is_empty() {
                std::fs::write(at.join("scope"), format!("{scope}\n")).unwrap();
            }
        };
        assert!(battery_in(&class), "nothing there says what it has");
        std::fs::create_dir_all(&class).unwrap();
        assert!(!battery_in(&class));
        supply("AC", "Mains", "");
        supply("hidpp_battery_0", "Battery", "Device");
        assert!(!battery_in(&class));
        supply("BAT0", "Battery", "");
        assert!(battery_in(&class));
        std::fs::remove_dir_all(&class).unwrap();
    }

    #[test]
    fn what_was_told_is_kept_until_it_is_forgotten() {
        let sys = fake::FakeSystem::default();
        sys.reply("pactl get-default-sink", "one\n");
        let told = Told::new(&sys);
        let ask = || told.ask("pactl", &words(&["get-default-sink"])).unwrap().stdout;
        assert_eq!((ask(), ask()), ("one\n".into(), "one\n".into()));
        assert_eq!(sys.calls.borrow().len(), 1);
        // What may change something runs each time.
        for _ in 0..2 {
            told.run("pactl", &words(&["get-default-sink"])).unwrap();
        }
        assert_eq!(sys.calls.borrow().len(), 3);
        assert!(told.is_fresh());
        told.since.set(Instant::now() - Duration::from_secs(2));
        assert!(!told.is_fresh());
        told.forget();
        assert!(told.is_fresh());
        sys.reply("pactl get-default-sink", "two\n");
        assert_eq!(ask(), "two\n");
        // What a computer does not have is told too, and is not taken for granted.
        assert!(told.has_battery() && told.has_bluetooth());
        sys.no_battery.set(true);
        sys.no_bluetooth.set(true);
        assert!(!told.has_battery() && !told.has_bluetooth());
    }

    #[test]
    fn an_empty_variable_counts_as_not_set() {
        // Names of its own, because the tests share one environment.
        std::env::set_var("MAKASE_TEST_EMPTY", "");
        std::env::set_var("MAKASE_TEST_FULL", "/x");
        assert_eq!(env("MAKASE_TEST_EMPTY"), None);
        assert_eq!(env("MAKASE_TEST_FULL"), Some("/x".into()));
        assert_eq!(env("MAKASE_TEST_NOT_THERE"), None);
    }
}

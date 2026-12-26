//! Every process Makase starts goes through `System`, so tests can swap in a
//! fake and nothing is ever handed to a shell.

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::unix::fs::{FileExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct Output {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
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
}

pub struct RealSystem;

/// The longest a read may take. An outside monitor may need seconds to tell
/// its brightness. Nobody has timed one yet, so this leaves room to spare.
const PATIENCE: Duration = Duration::from_secs(10);

impl RealSystem {
    fn start(&self, program: &str, args: &[String], limit: Option<Duration>) -> io::Result<Output> {
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        let mut command = Command::new(program);
        command.args(args);
        let (Ok(said), Ok(warned)) = (scratch_file(), scratch_file()) else {
            // With no room for a file, the output comes over a pipe, and the
            // command has no limit.
            let out = command.output()?;
            return Ok(Output {
                ok: out.status.success(),
                stdout: text(&out.stdout),
                stderr: text(&out.stderr),
            });
        };
        // Some commands leave a program running, as the night light does. A
        // pipe stays open until that program ends too, so Makase would wait
        // for it. The output goes to files instead, and only the command
        // itself is waited for.
        command.stdin(Stdio::null()).stdout(said.try_clone()?).stderr(warned.try_clone()?);
        let status = match limit {
            Some(limit) => status_within(&mut command, limit)?,
            None => command.status()?,
        };
        Ok(Output {
            ok: status.success(),
            stdout: text(&whole(&said)?),
            stderr: text(&whole(&warned)?),
        })
    }
}

impl System for RealSystem {
    fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.start(program, args, None)
    }

    fn ask(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.start(program, args, Some(PATIENCE))
    }

    fn has_bluetooth(&self) -> bool {
        bluetooth_in(Path::new("/sys/class"))
    }
}

/// Runs `command` to its end, or stops it after `limit` with everything it
/// started. It gets a process group of its own for that, because Omarchy's
/// commands are scripts and the program that hangs is a child of one.
fn status_within(command: &mut Command, limit: Duration) -> io::Result<ExitStatus> {
    extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
    }
    const SIGKILL: i32 = 9;
    let mut child = command.process_group(0).spawn()?;
    let group = -(child.id() as i32);
    let (ended, end) = mpsc::channel::<()>();
    let guard = std::thread::Builder::new().spawn(move || {
        let late = end.recv_timeout(limit) == Err(RecvTimeoutError::Timeout);
        if late {
            // SAFETY: a plain system call. The number stays the group's own
            // until the wait below is over, and `ended` goes right after it.
            unsafe { kill(group, SIGKILL) };
        }
        late
    });
    let status = child.wait()?;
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

/// A file with no name, for the user alone. It is gone once nobody has it open.
fn scratch_file() -> io::Result<File> {
    use std::sync::atomic::{AtomicU32, Ordering};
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
}

impl Paths {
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
        let menus = [omarchy, home.join(".local/share/omarchy")].map(|root| root.join("default/omarchy/omarchy-menu.jsonc"));
        Ok(Paths {
            app_dirs,
            menus: menus.to_vec(),
            // Omarchy looks for this one in `~/.config`, whatever XDG says.
            user_menu: home.join(".config/omarchy/extensions/omarchy-menu.jsonc"),
            state_dir: state.join("makase"),
            hypr_dir: config.join("hypr"),
            omarchy_dir: config.join("omarchy"),
            omarchy_state: state.join("omarchy"),
            home,
        })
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
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Records every call and answers from a table keyed by the full command line.
    #[derive(Default)]
    pub struct FakeSystem {
        pub calls: RefCell<Vec<String>>,
        replies: RefCell<Vec<(String, Output)>>,
        once: RefCell<Vec<(String, Output)>>,
        missing: RefCell<Vec<String>>,
        pub no_bluetooth: Cell<bool>,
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
            list.borrow_mut().push((line.to_string(), Output { ok, stdout, stderr }));
            self
        }

        /// `program` is not installed, so it cannot be started.
        pub fn missing(&self, program: &str) -> &Self {
            self.missing.borrow_mut().push(program.to_string());
            self
        }

        pub fn ran(&self, line: &str) -> bool {
            self.calls.borrow().iter().any(|c| c == line)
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
            let replies = self.replies.borrow();
            // Later replies win, so a test can override an earlier default.
            Ok(replies
                .iter()
                .rev()
                .find(|(l, _)| *l == line)
                .map(|(_, o)| o.clone())
                .unwrap_or(Output { ok: true, ..Default::default() }))
        }

        fn has_bluetooth(&self) -> bool {
            !self.no_bluetooth.get()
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

    #[test]
    fn a_read_that_hangs_is_given_up_with_all_it_started() {
        let mark = std::env::temp_dir().join(format!("makase-hangs-{}", std::process::id()));
        let _ = std::fs::remove_file(&mark);
        let started = std::time::Instant::now();
        let script = format!("(sleep 2; echo alive > '{}') & sleep 60", mark.display());
        let out = RealSystem.start("sh", &words(&["-c", &script]), Some(Duration::from_millis(200)));
        assert_eq!(out.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
        std::thread::sleep(Duration::from_millis(2500));
        assert!(!mark.exists());
        // One that ends in time is as it was.
        let out = RealSystem.ask("sh", &words(&["-c", "echo said; echo warned >&2; exit 3"])).unwrap();
        assert_eq!((out.ok, out.stdout.as_str(), out.stderr.as_str()), (false, "said\n", "warned\n"));
        assert_eq!(RealSystem.ask("makase-has-no-such-program", &[]).unwrap_err().kind(), io::ErrorKind::NotFound);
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
    fn an_empty_variable_counts_as_not_set() {
        // Names of its own, because the tests share one environment.
        std::env::set_var("MAKASE_TEST_EMPTY", "");
        std::env::set_var("MAKASE_TEST_FULL", "/x");
        assert_eq!(env("MAKASE_TEST_EMPTY"), None);
        assert_eq!(env("MAKASE_TEST_FULL"), Some("/x".into()));
        assert_eq!(env("MAKASE_TEST_NOT_THERE"), None);
    }
}

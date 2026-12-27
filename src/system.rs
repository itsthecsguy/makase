//! Every process Makase starts goes through `System`, so tests can swap in a
//! fake and nothing is ever handed to a shell.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::unix::fs::{FileExt, OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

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

    /// The same for a command that may open a window. When it does, it is not
    /// waited for any longer.
    fn launch(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.run(program, args)
    }

    /// Whether an app that `launch` opened is still there.
    fn is_open(&self, _app: &App) -> bool {
        false
    }
}

pub struct RealSystem;

impl RealSystem {
    fn start(&self, program: &str, args: &[String], may_open: bool) -> io::Result<Output> {
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        let mut command = Command::new(program);
        command.args(args);
        let (Ok(said), Ok(warned)) = (scratch_file(), scratch_file()) else {
            // With no room for a file, the output comes over a pipe.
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
        let (ok, opened) = match may_open {
            true => match status_or_app(&mut command)? {
                Ended::Exit(status) => (status.success(), None),
                Ended::Opened(app) => (true, Some(app)),
            },
            false => (command.status()?.success(), None),
        };
        Ok(Output {
            ok,
            stdout: text(&whole(&said)?),
            stderr: text(&whole(&warned)?),
            opened,
        })
    }
}

impl System for RealSystem {
    fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.start(program, args, false)
    }

    fn launch(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.start(program, args, true)
    }

    fn is_open(&self, app: &App) -> bool {
        group_of(&app.pid.to_string()).is_some_and(|now| now == app.group)
    }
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
pub fn private_dir(dir: &std::path::Path) -> io::Result<()> {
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
pub fn open_private(path: &std::path::Path, append: bool) -> io::Result<std::fs::File> {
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
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Records every call and answers from a table keyed by the full command line.
    #[derive(Default)]
    pub struct FakeSystem {
        pub calls: RefCell<Vec<String>>,
        replies: RefCell<Vec<(String, Output)>>,
        once: RefCell<Vec<(String, Output)>>,
        missing: RefCell<Vec<String>>,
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

        fn launch(&self, program: &str, args: &[String]) -> io::Result<Output> {
            let out = self.run(program, args)?;
            self.launched.borrow_mut().extend(self.calls.borrow().last().cloned());
            Ok(out)
        }

        fn is_open(&self, app: &App) -> bool {
            self.open.borrow().contains(app)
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

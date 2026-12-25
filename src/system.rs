//! Every process Makase starts goes through `System`, so tests can swap in a
//! fake and nothing is ever handed to a shell.

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct Output {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

pub trait System {
    /// Runs `program` with `args` as an argument vector. No shell is involved.
    fn run(&self, program: &str, args: &[String]) -> io::Result<Output>;

    /// `run` for a command that changes nothing, where no answer will do as
    /// well. One that hangs is stopped and comes back as an error.
    fn read(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.run(program, args)
    }
}

/// The machine for code that only looks at it. Every command is a `read`.
pub struct Asking<'a>(pub &'a dyn System);

impl System for Asking<'_> {
    fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
        self.0.read(program, args)
    }
}

/// `wpctl` and `pactl` can wait for a sound server that never answers. Omarchy
/// gives them this long too.
const READ_LIMIT: Duration = Duration::from_secs(2);

pub struct RealSystem;

impl System for RealSystem {
    fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
        RealSystem::start(program, args, None)
    }

    fn read(&self, program: &str, args: &[String]) -> io::Result<Output> {
        RealSystem::start(program, args, Some(READ_LIMIT))
    }
}

impl RealSystem {
    fn start(program: &str, args: &[String], limit: Option<Duration>) -> io::Result<Output> {
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        let mut command = Command::new(program);
        command.args(args);
        let (Ok(said), Ok(warned)) = (scratch_file(), scratch_file()) else {
            // With no room for a file, the output comes over a pipe, and there
            // is no limit.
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
            Some(limit) => status_within(limit, &mut command)?,
            None => command.status()?,
        };
        Ok(Output {
            ok: status.success(),
            stdout: text(&whole(&said)?),
            stderr: text(&whole(&warned)?),
        })
    }
}

/// How the command ended. One that is not done by `limit` is killed.
fn status_within(limit: Duration, command: &mut Command) -> io::Result<ExitStatus> {
    extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
    }
    const SIGKILL: i32 = 9;
    let started = Instant::now();
    // In a group of its own, so a script goes together with what it waits for.
    let mut child = command.process_group(0).spawn()?;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        let gone_by = started.elapsed();
        if gone_by >= limit {
            // SAFETY: kill touches no memory. The child has not been waited
            // for yet, so the number is still its own.
            unsafe { kill(-(child.id() as i32), SIGKILL) };
            child.wait()?;
            return Err(io::Error::new(io::ErrorKind::TimedOut, "it took too long to answer"));
        }
        // Looks often, so a command that answers is hardly held up.
        let nap = (gone_by / 10).clamp(Duration::from_micros(50), Duration::from_millis(1));
        std::thread::sleep(nap.min(limit - gone_by));
    }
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
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // While others could write here, a saved state of the model may be
        // theirs. It is made again in a moment, so it is not worth the doubt.
        if std::fs::metadata(dir)?.permissions().mode() & 0o022 != 0 {
            for entry in std::fs::read_dir(dir)?.flatten() {
                if entry.path().extension().is_some_and(|ending| ending == "state") {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Opens `path` for writing, readable by the user alone. A file that is
/// already there, from a release that did not do this, is closed up too.
pub fn open_private(path: &std::path::Path, append: bool) -> io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.create(true).write(true);
    if append {
        options.append(true);
    } else {
        options.truncate(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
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
        slow: RefCell<Vec<String>>,
    }

    impl FakeSystem {
        pub fn reply(&self, line: &str, stdout: &str) -> &Self {
            self.replies.borrow_mut().push((
                line.to_string(),
                Output {
                    ok: true,
                    stdout: stdout.to_string(),
                    stderr: String::new(),
                },
            ));
            self
        }

        /// The answer to the next `line` only. After it `reply` counts again.
        pub fn once(&self, line: &str, stdout: &str) -> &Self {
            let stdout = stdout.to_string();
            self.once.borrow_mut().push((
                line.to_string(),
                Output {
                    ok: true,
                    stdout,
                    ..Default::default()
                },
            ));
            self
        }

        pub fn fail(&self, line: &str, stderr: &str) -> &Self {
            self.replies.borrow_mut().push((
                line.to_string(),
                Output {
                    ok: false,
                    stdout: String::new(),
                    stderr: stderr.to_string(),
                },
            ));
            self
        }

        /// `program` is not installed, so it cannot be started.
        pub fn missing(&self, program: &str) -> &Self {
            self.missing.borrow_mut().push(program.to_string());
            self
        }

        /// Commands that start with `line` answer, but not before a `read` of
        /// them is given up.
        pub fn slow(&self, line: &str) -> &Self {
            self.slow.borrow_mut().push(line.to_string());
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

        fn read(&self, program: &str, args: &[String]) -> io::Result<Output> {
            let line = format!("{program} {}", args.join(" "));
            if self.slow.borrow().iter().any(|start| line.starts_with(start)) {
                return Err(io::ErrorKind::TimedOut.into());
            }
            self.run(program, args)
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
    fn a_read_that_hangs_is_stopped_with_all_it_started() {
        let started = Instant::now();
        let pids = std::env::temp_dir().join(format!("makase-hangs-{}", std::process::id()));
        let script = format!("sleep 60 & echo $$ $! > '{}'; wait", pids.display());
        let why = RealSystem.read("sh", &words(&["-c", &script])).unwrap_err();
        assert_eq!(why.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() >= READ_LIMIT && started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
        // `kill -0` finds a process that was killed and not waited for.
        for pid in std::fs::read_to_string(&pids).unwrap().split_whitespace() {
            while sh(&format!("kill -0 {pid}")).ok {
                assert!(started.elapsed().as_secs() < 30, "{pid} is still there");
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let _ = std::fs::remove_file(&pids);
    }

    #[test]
    fn a_command_that_may_change_something_has_no_limit() {
        assert_eq!(sh("sleep 2.5; echo done").stdout, "done\n");
    }

    #[test]
    fn a_read_that_answers_is_as_good_as_a_run() {
        for script in ["echo said; echo warned >&2", "exit 3", "cat; echo done", "sleep 3 & echo ready"] {
            let (ran, read) = (sh(script), RealSystem.read("sh", &words(&["-c", script])).unwrap());
            assert_eq!((ran.ok, ran.stdout, ran.stderr), (read.ok, read.stdout, read.stderr), "{script}");
        }
        assert_eq!(RealSystem.read("makase-has-no-such-program", &[]).unwrap_err().kind(), io::ErrorKind::NotFound);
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

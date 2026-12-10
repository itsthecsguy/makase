//! Every process Makase starts goes through `System`, so tests can swap in a
//! fake and nothing is ever handed to a shell.

use std::io;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, Default)]
pub struct Output {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

pub trait System {
    /// Runs `program` with `args` as an argument vector. No shell is involved.
    fn run(&self, program: &str, args: &[String]) -> io::Result<Output>;
}

pub struct RealSystem;

impl System for RealSystem {
    fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
        let out = Command::new(program).args(args).output()?;
        Ok(Output {
            ok: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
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
}

impl Paths {
    pub fn from_env() -> Result<Self, String> {
        let home = std::env::var_os("HOME").map(PathBuf::from).ok_or("HOME is not set")?;
        let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/state"));
        let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
        let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
        let shared = std::env::var("XDG_DATA_DIRS")
            .ok()
            .filter(|dirs| !dirs.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let mut app_dirs = vec![data.join("applications"), data.join("flatpak/exports/share/applications")];
        app_dirs.extend(shared.split(':').filter(|dir| !dir.is_empty()).map(|dir| PathBuf::from(dir).join("applications")));
        app_dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
        Ok(Paths {
            app_dirs,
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

        pub fn ran(&self, line: &str) -> bool {
            self.calls.borrow().iter().any(|c| c == line)
        }
    }

    impl System for FakeSystem {
        fn run(&self, program: &str, args: &[String]) -> io::Result<Output> {
            let mut line = program.to_string();
            for a in args {
                line.push(' ');
                line.push_str(a);
            }
            self.calls.borrow_mut().push(line.clone());
            let replies = self.replies.borrow();
            // Later replies win, so a test can override an earlier default.
            Ok(replies
                .iter()
                .rev()
                .find(|(l, _)| *l == line)
                .map(|(_, o)| o.clone())
                .unwrap_or(Output { ok: true, ..Default::default() }))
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
        };
        for dir in [&paths.home, &paths.state_dir, &paths.hypr_dir, &paths.omarchy_dir, &paths.omarchy_state] {
            std::fs::create_dir_all(dir).unwrap();
        }
        paths
    }
}

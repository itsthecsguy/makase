//! `makase setup --auto`, which runs at every login, from a plugin folder and
//! with stand-ins for `omarchy`, `git` and `curl`. It has a file of its own,
//! because Linux does not start a program that another test may hold open.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};

const OMARCHY: &str = r#"#!/bin/sh
case "$*" in
  "commands --all --json") cat "$COMMANDS" ;;
  "theme list") echo lists >> "$LOG"; echo Nord ;;
  "font list") echo 'Hack Nerd Font' ;;
  *) exit 1 ;;
esac
"#;

fn stand_in(home: &Path, name: &str, script: &str) {
    let file = home.join("bin").join(name);
    std::fs::write(&file, script).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Runs setup from a plugin folder. Says whether it went through, and in which
/// order it did the things that take long.
fn setup(home: &Path, args: &[&str], model: Option<&Path>) -> (bool, Vec<String>) {
    let plugin = home.join(".config/omarchy/plugins/makase");
    let binary = plugin.join("bin/processor/makase");
    std::fs::create_dir_all(plugin.join(".git")).unwrap();
    std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
    std::fs::write(plugin.join("manifest.json"), "{}").unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_makase"), &binary).unwrap();
    let log = home.join("log");
    std::fs::write(&log, "").unwrap();
    let mut command = Command::new(&binary);
    command.arg("setup").args(args).env_clear().env("HOME", home).env("LOG", &log);
    command.env("PATH", format!("{}:{}", home.join("bin").display(), std::env::var("PATH").unwrap()));
    command.env("COMMANDS", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/commands-4.5.0.json"));
    if let Some(model) = model {
        command.env("MAKASE_MODEL", model);
    }
    let done = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap();
    let mut did: Vec<String> = std::fs::read_to_string(&log).unwrap().lines().map(String::from).collect();
    did.dedup();
    (done.success(), did)
}

#[test]
fn the_look_for_a_release_comes_last() {
    let home = std::env::temp_dir().join(format!("makase-login-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    for dir in ["bin", ".local/share/makase"] {
        std::fs::create_dir_all(home.join(dir)).unwrap();
    }
    // No model Makase knows, so it counts as missing. With no file at all, a
    // model installed for the whole system would be used.
    std::fs::write(home.join(".local/share/makase/makase.gguf"), "not a model").unwrap();
    stand_in(&home, "omarchy", OMARCHY);
    stand_in(&home, "git", "#!/bin/sh\necho look >> \"$LOG\"\nexit 1\n");
    // curl does not trust the certificate, which ends a download at once.
    stand_in(&home, "curl", "#!/bin/sh\necho download >> \"$LOG\"\nexit 60\n");
    let again = || std::fs::remove_file(home.join(".local/state/makase/updates.json"));

    // A download that fails does not stop the look, and is still a failure.
    assert_eq!(setup(&home, &["--auto", "--no-key"], None), (false, vec!["download".into(), "look".into()]));
    // With the model there, the first request is made ready before the look.
    again().unwrap();
    let model = home.join("model.gguf");
    std::fs::write(&model, "not a model").unwrap();
    assert_eq!(setup(&home, &["--auto", "--no-key"], Some(&model)), (true, vec!["lists".into(), "look".into()]));
    // Neither happens when Makase is taken out.
    again().unwrap();
    assert_eq!(setup(&home, &["--auto", "--remove"], Some(&model)), (true, vec![]));
    let _ = std::fs::remove_dir_all(&home);
}

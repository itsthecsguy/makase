//! `makase ask` on a desktop that has no model yet, with a stand-in for
//! `omarchy` and a home of its own.

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

/// Linux does not start a program that is open for writing. A test that starts
/// one may hold on to the file another test is writing.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const OMARCHY: &str = r#"#!/bin/sh
case "$*" in
  "commands --all --json") cat "$COMMANDS" ;;
  "theme list") printf 'Nord\nTokyo Night\n' ;;
  "font list") echo 'Hack Nerd Font' ;;
  "theme current") echo Nord ;;
  "menu keybindings --print") printf 'SUPER + B  → Browser\nSUPER CTRL + L  → Lock the screen\n' ;;
  *) exit 1 ;;
esac
"#;

fn home(name: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("makase-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    for dir in ["bin", ".config/hypr", ".config/omarchy", ".local/share/makase"] {
        std::fs::create_dir_all(home.join(dir)).unwrap();
    }
    stand_in(&home, "omarchy", OMARCHY);
    // No model Makase knows, so it counts as missing. With no file at all, a
    // model installed for the whole system would be used.
    std::fs::write(home.join(".local/share/makase/makase.gguf"), "not a model").unwrap();
    home
}

fn stand_in(home: &Path, name: &str, script: &str) {
    let file = home.join("bin").join(name);
    std::fs::write(&file, script).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn ask(home: &Path, request: &str) -> serde_json::Value {
    let path = format!("{}:{}", home.join("bin").display(), std::env::var("PATH").unwrap());
    let mut child = Command::new(env!("CARGO_BIN_EXE_makase"))
        .arg("ask")
        .env_clear()
        .env("HOME", home)
        .env("PATH", path)
        .env("COMMANDS", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/commands-4.5.0.json"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "{request}").unwrap();
    serde_json::from_slice(&child.wait_with_output().unwrap().stdout).unwrap()
}

#[test]
fn only_a_request_that_needs_the_model_waits_for_it() {
    let _alone = ONE_AT_A_TIME.lock();
    let home = home("first-run");
    for request in [
        "move the bar to the bottom",
        "nord and move the bar to the bottom",
        "how do i mute the sound",
        // Omarchy does not say, so there is nothing to answer with.
        "what font is this",
        "why is the theme nord",
        "is the theme that i have in use right now called nord or something",
    ] {
        assert_eq!(ask(&home, request)["event"], "setup", "{request}");
    }
    for (request, detail) in [
        ("tokyo night", "omarchy theme set Tokyo Night"),
        ("set the font to hack nerd font", "omarchy font set Hack Nerd Font"),
    ] {
        let event = ask(&home, request);
        assert_eq!((event["event"].as_str(), event["detail"].as_str()), (Some("proposal"), Some(detail)), "{request}");
        // It can be applied, too.
        let id = event["id"].as_str().unwrap();
        assert!(home.join(format!(".local/state/makase/pending/{id}.json")).is_file(), "{request}");
    }
    for (request, text) in [
        ("what theme is this", "The theme is Nord."),
        ("what does super+b do", "SUPER + B: Browser."),
        ("how do i lock the screen", "Lock the screen: SUPER CTRL + L"),
    ] {
        assert_eq!(ask(&home, request), serde_json::json!({ "event": "question", "kind": "answer", "text": text }), "{request}");
    }
    let _ = std::fs::remove_dir_all(&home);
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
    let _alone = ONE_AT_A_TIME.lock();
    let home = home("login");
    stand_in(&home, "omarchy", &OMARCHY.replace("\"theme list\")", "\"theme list\") echo lists >> \"$LOG\";"));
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

//! `makase ask` on a desktop that has no model yet, with a stand-in for
//! `omarchy` and a home of its own.

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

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
    std::fs::write(home.join("bin/omarchy"), OMARCHY).unwrap();
    std::fs::set_permissions(home.join("bin/omarchy"), std::fs::Permissions::from_mode(0o755)).unwrap();
    // No model Makase knows, so it counts as missing. With no file at all, a
    // model installed for the whole system would be used.
    std::fs::write(home.join(".local/share/makase/makase.gguf"), "not a model").unwrap();
    home
}

fn makase(home: &Path, command: &str) -> Command {
    let path = format!("{}:{}", home.join("bin").display(), std::env::var("PATH").unwrap());
    let mut makase = Command::new(env!("CARGO_BIN_EXE_makase"));
    makase
        .arg(command)
        .env_clear()
        .env("HOME", home)
        .env("PATH", path)
        .env("COMMANDS", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/commands-4.5.0.json"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    makase
}

fn ask(home: &Path, request: &str) -> serde_json::Value {
    let mut child = makase(home, "ask").spawn().unwrap();
    writeln!(child.stdin.take().unwrap(), "{request}").unwrap();
    serde_json::from_slice(&child.wait_with_output().unwrap().stdout).unwrap()
}

#[test]
fn only_a_request_that_needs_the_model_waits_for_it() {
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

#[test]
fn a_session_whose_model_does_not_load_says_so_unasked() {
    let home = home("no-model");
    // Named like this, the file is not held against the models Makase knows.
    let model = home.join(".local/share/makase/makase.gguf");
    let mut child = makase(&home, "session").env("MAKASE_MODEL", model).spawn().unwrap();
    // The box keeps this end open for as long as it is.
    let stdin = child.stdin.take();
    let out = child.wait_with_output().unwrap();
    drop(stdin);
    assert_eq!(out.status.code(), Some(1));
    let event: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    // With no `seq` the box takes it as the end of the session.
    assert!(event["event"] == "error" && event["message"].is_string() && event["seq"].is_null(), "{event}");
    let _ = std::fs::remove_dir_all(&home);
}

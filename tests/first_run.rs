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

fn home() -> PathBuf {
    let home = std::env::temp_dir().join(format!("makase-first-run-{}", std::process::id()));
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
    let home = home();
    for request in [
        "make the window borders 4 pixels wide",
        "nord and make the window borders 4 pixels wide",
        "how do i get window borders of 4 pixels",
        // Omarchy does not say, so there is nothing to answer with.
        "what font is this",
        "why is the theme nord",
        "is the theme that i have in use right now called nord or something",
    ] {
        assert_eq!(ask(&home, request)["event"], "setup", "{request}");
    }
    for (request, detail) in [
        // A card needs no model.
        ("the bar belongs at the bottom", "omarchy bar position bottom"),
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

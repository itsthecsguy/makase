//! Private answers of a real `makase session`, on a desktop with stand-ins for
//! the programs it asks and a home of its own. They have to be in the answer
//! and nowhere else.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const PASSWORD: &str = "correct-horse-battery";
const MESSAGE: &str = "meet-me-at-the-old-mill";

const OMARCHY: &str = r#"#!/bin/sh
case "$*" in
  "commands --all --json") cat "$COMMANDS" ;;
  "theme list") printf 'Nord\nTokyo Night\n' ;;
  "font list") echo 'Hack Nerd Font' ;;
  "bar position") cat "$HOME/bar" ;;
  "bar position "*) echo "$3" > "$HOME/bar" ;;
  *) exit 1 ;;
esac
"#;
const NMCLI: &str = "#!/bin/sh\necho '*:70:wlan0:Home'\n";
const OMARCHY_NETWORK_PASSWORD: &str = "#!/bin/sh\n[ \"$1\" = wlan0 ] && echo \"$PASSWORD\"\n";

fn home() -> PathBuf {
    let home = std::env::temp_dir().join(format!("makase-questions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    for dir in ["bin", ".config/hypr", ".config/omarchy", ".local/share/makase", ".local/state/omarchy/notifications"] {
        std::fs::create_dir_all(home.join(dir)).unwrap();
    }
    for (name, text) in [("omarchy", OMARCHY), ("nmcli", NMCLI), ("omarchy-network-password", OMARCHY_NETWORK_PASSWORD)] {
        let file = home.join("bin").join(name);
        std::fs::write(&file, text).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::fs::write(home.join("bar"), "top\n").unwrap();
    let kept = json!([{ "app": "Mail", "summary": "Ann", "body": MESSAGE, "ts": 5 }]);
    std::fs::write(home.join(".local/state/omarchy/notifications/live.json"), kept.to_string()).unwrap();
    // No model Makase knows, so it counts as missing.
    std::fs::write(home.join(".local/share/makase/makase.gguf"), "not a model").unwrap();
    home
}

fn makase(home: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_makase"));
    command
        .args(args)
        .env_clear()
        .env("HOME", home)
        .env("PATH", format!("{}:{}", home.join("bin").display(), std::env::var("PATH").unwrap()))
        .env("COMMANDS", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/commands-4.6.0.json"))
        .env("PASSWORD", PASSWORD)
        .stderr(Stdio::null());
    command
}

/// The last event of a command that ends.
fn run(home: &Path, args: &[&str]) -> String {
    String::from_utf8(makase(home, args).stdin(Stdio::null()).output().unwrap().stdout).unwrap()
}

/// Sends a line and reads up to the event that ends the request.
fn ask(session: &mut Child, out: &mut dyn BufRead, line: Value) -> Value {
    writeln!(session.stdin.as_mut().unwrap(), "{line}").unwrap();
    loop {
        let mut text = String::new();
        assert!(out.read_line(&mut text).unwrap() > 0, "the session ended at {line}");
        let event: Value = serde_json::from_str(&text).unwrap();
        if event["seq"] == line["seq"] && event["event"] != "matches" {
            return event;
        }
    }
}

/// Every file under `folder` that holds one of the two, and how many there are.
fn holding(folder: &Path, seen: &mut usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(holding(&path, seen));
            continue;
        }
        *seen += 1;
        let bytes = std::fs::read(&path).unwrap_or_default();
        let has = |text: &str| bytes.windows(text.len()).any(|run| run == text.as_bytes());
        if has(PASSWORD) || has(MESSAGE) {
            out.push(path);
        }
    }
    out
}

#[test]
fn no_secret_reaches_the_journal_a_plan_or_the_list_of_failed_requests() {
    let home = home();
    let state = home.join(".local/state/makase");
    run(&home, &["misses", "on"]);
    let mut session = makase(&home, &["session"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut out = BufReader::new(session.stdout.take().unwrap());
    let mut seq = 0;
    let mut next = |text: &str, typing: bool| {
        seq += 1;
        json!({ "op": "ask", "seq": seq, "text": text, "typing": typing, "rows": 3 })
    };

    // A plan is saved and a change is in the journal before and after them.
    let plan = ask(&mut session, &mut out, next("move the bar to the bottom", false));
    assert!(run(&home, &["apply", plan["id"].as_str().unwrap()]).contains("\"applied\""));
    for (request, secret) in [
        ("what's the wifi password", PASSWORD),
        ("show me the wifi password", PASSWORD),
        ("tell me the last notification", MESSAGE),
        ("what does that popup say", MESSAGE),
    ] {
        let before = ask(&mut session, &mut out, next(request, true));
        assert!(before["on_enter"].is_string() && !before.to_string().contains(secret), "{before}");
        let after = ask(&mut session, &mut out, next(request, false));
        assert!(after["text"].as_str().unwrap().contains(secret), "{after}");
        assert_eq!((&after["secret"], &after["event"]), (&json!(true), &json!("question")), "{after}");
        for why in ["refused", "unsure", "not_taken"] {
            let missed = json!({ "op": "missed", "text": request, "why": why, "near": ["ask.wifi_password", "ask.notification"] });
            writeln!(session.stdin.as_mut().unwrap(), "{missed}").unwrap();
        }
    }
    assert!(run(&home, &["undo"]).contains("\"undone\""));
    let plan = ask(&mut session, &mut out, next("move the bar to the left", false));
    writeln!(session.stdin.as_mut().unwrap(), "{}", json!({ "op": "quit" })).unwrap();
    session.wait().unwrap();

    // All three are there to look into.
    let read = |name: &str| std::fs::read_to_string(state.join(name)).unwrap();
    assert!(read("journal.jsonl").contains("bar") && read("misses.jsonl").contains("notification"));
    assert!(read(&format!("pending/{}.json", plan["id"].as_str().unwrap())).contains("bar position left"));
    let mut seen = 0;
    // The one file is Omarchy's own.
    assert_eq!(holding(&home, &mut seen), [home.join(".local/state/omarchy/notifications/live.json")]);
    assert!(seen > 6, "{seen} files");
    let _ = std::fs::remove_dir_all(&home);
}

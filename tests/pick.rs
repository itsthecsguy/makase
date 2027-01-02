//! `makase pick` from outside. What a reply of the model comes to is tested in
//! `src/pick.rs`, where a stand-in can give the reply.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const REQUESTS: &str = "{\"request\": \"blue light is killing my eyes\"}\n{\"request\": \"order a pizza\", \"near\": [\"lock\", \"mute\"]}\n";

fn home(name: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("makase-pick-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    home
}

fn makase(home: &Path, model: &Path, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_makase"));
    command.args(args).env_clear().env("HOME", home).env("PATH", std::env::var("PATH").unwrap());
    command.env("MAKASE_MODEL", model).stdin(Stdio::null()).output().unwrap()
}

#[test]
fn a_pick_needs_a_model() {
    let home = home("none");
    let (model, file) = (home.join("model.gguf"), home.join("requests.jsonl"));
    std::fs::write(&model, "not a model").unwrap();
    std::fs::write(&file, REQUESTS).unwrap();
    for (file, why) in [(file.to_str().unwrap(), "model"), ("/nowhere.jsonl", "could not read /nowhere.jsonl")] {
        let out = makase(&home, &model, &["pick", file]);
        // One event that says why, and no pick before it.
        let event: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(!out.status.success() && event["event"] == "error", "{event}");
        assert!(event["message"].as_str().unwrap().contains(why), "{event}");
    }
    let _ = std::fs::remove_dir_all(&home);
}

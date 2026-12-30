//! From end to end: the real program with real files and Git, in its own home folder.
#![cfg(unix)]
#![allow(clippy::unwrap_used, reason = "helpers of tests")]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

struct Home(tempfile::TempDir);

impl Home {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn path(&self) -> PathBuf {
        self.0.path().canonicalize().unwrap()
    }

    /// A repository that VS Code remembers, in which Claude Code wants to use a tool.
    fn project(&self) -> PathBuf {
        let folder = self.path().join("atlas");
        fs::create_dir_all(&folder).unwrap();
        let made = Command::new("git")
            .args(["init", "-q"])
            .arg(&folder)
            .status();
        assert!(made.unwrap().success());
        let config = if cfg!(target_os = "macos") {
            "Library/Application Support"
        } else {
            ".config"
        };
        let storage = self.path().join(config).join("Code/User/globalStorage");
        fs::create_dir_all(&storage).unwrap();
        let uri = format!("file://{}", folder.display());
        let history = json!({ "entries": [{ "folderUri": uri }] });
        fs::write(storage.join("storage.json"), history.to_string()).unwrap();
        self.talk(&folder);
        folder
    }

    fn talk(&self, project: &Path) {
        let slug = project
            .to_str()
            .unwrap()
            .replace(|c: char| !c.is_ascii_alphanumeric(), "-");
        let folder = self.path().join(".claude/projects").join(slug);
        fs::create_dir_all(&folder).unwrap();
        let line = |role: &str, content: Value| {
            let message = json!({ "role": role, "content": content });
            let record = json!({ "type": role, "cwd": project, "message": message });
            format!("{record}\n")
        };
        let talk = line("user", json!("secret plan"))
            + &line(
                "assistant",
                json!([{ "type": "tool_use", "name": "Bash", "input": {} }]),
            );
        fs::write(folder.join("one.jsonl"), talk).unwrap();
    }

    fn run(&self, arguments: &[&str], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_codepick"))
            .args(arguments)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", self.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A program that does not read its input may have ended already.
        child.stdin.take().unwrap().write_all(input.as_bytes()).ok();
        child.wait_with_output().unwrap()
    }

    fn status(&self) -> (Value, String) {
        let output = self.run(&["status", "--json"], "");
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        (serde_json::from_str(&text).unwrap(), text)
    }
}

#[test]
fn what_a_hook_tells_is_in_the_status() {
    let home = Home::new();
    let atlas = home.project();
    let (status, _) = home.status();
    assert_eq!(status["version"], 1);
    assert_eq!(status["problems"], json!([]));
    assert_eq!(status["waiting"], 0);
    let project = &status["projects"][0];
    assert_eq!(project["path"], json!(atlas));
    assert_eq!(project["waits"], Value::Null);
    assert_eq!(project["git"]["level"], "clean");

    let said = |event: &str| {
        let input = json!({ "command": "rm secret" });
        json!({ "session_id": "one", "hook_event_name": event, "tool_input": input }).to_string()
    };
    let output = home.run(&["hook", "claude"], &said("PermissionRequest"));
    assert!(output.status.success() && output.stdout.is_empty() && output.stderr.is_empty());
    let (status, text) = home.status();
    assert_eq!(status["waiting"], 1);
    let waits = &status["projects"][0]["waits"];
    assert_eq!(
        (&waits["agent"], &waits["for"]),
        (&json!("claude"), &json!("permission"))
    );
    // Neither from the session nor from the hook.
    assert!(!text.contains("secret"));
    let output = home.run(&["status"], "");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success() && output.stderr.is_empty());
    assert!(text.starts_with("1 project · 1 waits for you\n\n● atlas  just now  Claude Code asks"));
    // It is no terminal.
    assert!(!text.contains('\x1b') && !text.contains("secret"));

    home.run(&["hook", "claude"], &said("SessionEnd"));
    assert_eq!(home.status().0["waiting"], 0);
}

#[test]
fn a_hook_never_stands_in_the_way_of_an_agent() {
    let home = Home::new();
    let asks = json!({ "session_id": "one", "hook_event_name": "PermissionRequest" }).to_string();
    // The place of the database cannot be written to.
    let share = home.path().join(if cfg!(target_os = "macos") {
        "Library"
    } else {
        ".local"
    });
    fs::write(share, "a file").unwrap();
    for (agent, input) in [
        ("claude", &*asks),
        ("claude", "no JSON"),
        ("claude", ""),
        ("x", "{}"),
    ] {
        let output = home.run(&["hook", agent], input);
        assert!(output.status.success(), "{input}");
        assert!(output.stdout.is_empty(), "{input}");
    }
    let output = home.run(&["hook", "claude"], &asks);
    assert!(!output.stderr.is_empty());
}

#[test]
fn a_mistake_in_the_setup_forbids_nothing() {
    for arguments in [&["hok", "claude"][..], &["hook"], &["status", "--jsn"], &[]] {
        let output = Home::new().run(arguments, "{}");
        assert_eq!(output.status.code(), Some(1), "{arguments:?}");
        assert!(output.stdout.is_empty());
    }
}

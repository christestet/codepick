//! From end to end: the real program with real files, Git and log, in its own home folder.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "helpers of tests")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Home(tempfile::TempDir);

impl Home {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn path(&self) -> PathBuf {
        self.0.path().canonicalize().unwrap()
    }

    fn repository(&self, name: &str) -> PathBuf {
        let folder = self.path().join(name);
        fs::create_dir_all(&folder).unwrap();
        let made = Command::new("git")
            .args(["init", "-q"])
            .arg(&folder)
            .status();
        assert!(made.unwrap().success());
        folder
    }

    fn editor_storage(&self) -> PathBuf {
        let config = if cfg!(target_os = "macos") {
            "Library/Application Support"
        } else {
            ".config"
        };
        let folder = self.path().join(config).join("Code/User/globalStorage");
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn remember(&self, projects: &[&Path]) {
        let entries: Vec<_> = projects
            .iter()
            .map(|path| serde_json::json!({ "folderUri": format!("file://{}", path.display()) }))
            .collect();
        let history = serde_json::json!({ "entries": entries });
        fs::write(
            self.editor_storage().join("storage.json"),
            history.to_string(),
        )
        .unwrap();
    }

    /// A session of Claude Code that ends with a question.
    fn talk(&self, project: &Path, kind: &str) {
        let slug: String = project
            .to_str()
            .unwrap()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let folder = self.path().join(".claude/projects").join(slug);
        fs::create_dir_all(&folder).unwrap();
        let line = |role: &str, text: &str| {
            let content = serde_json::json!([{ "type": kind, "text": text }]);
            let message = serde_json::json!({ "role": role, "content": content });
            format!(
                "{}\n",
                serde_json::json!({ "type": role, "cwd": project, "message": message })
            )
        };
        let talk = line("user", "secret plan") + &line("assistant", "Go on?");
        fs::write(folder.join("one.jsonl"), talk.repeat(10)).unwrap();
    }

    /// A Claude Code that runs this.
    fn install_agent(&self, script: &str) {
        let folder = self.path().join("bin");
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join("claude");
        fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn doctor(&self) -> Output {
        self.run("--doctor")
    }

    fn run(&self, option: &str) -> Output {
        let path = std::env::var_os("PATH").unwrap();
        let mut folders = vec![self.path().join("bin")];
        folders.extend(std::env::split_paths(&path));
        Command::new(env!("CARGO_BIN_EXE_codepick-desktop"))
            .arg(option)
            .env_clear()
            .env("PATH", std::env::join_paths(folders).unwrap())
            .env("HOME", self.path())
            .output()
            .unwrap()
    }

    fn log(&self) -> Vec<serde_json::Value> {
        let folder = if cfg!(target_os = "macos") {
            "Library/Logs/Codepick"
        } else {
            ".local/state/codepick"
        };
        fs::read_dir(self.path().join(folder))
            .unwrap()
            .map(|file| fs::read_to_string(file.unwrap().path()).unwrap())
            .flat_map(|text| text.lines().map(str::to_owned).collect::<Vec<_>>())
            .map(|line| serde_json::from_str(&line).unwrap())
            .collect()
    }
}

#[test]
fn a_healthy_computer() {
    let home = Home::new();
    let atlas = home.repository("atlas");
    home.remember(&[&atlas, &home.repository("notes")]);
    home.talk(&atlas, "text");
    let output = home.doctor();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success(), "{text}");
    assert!(text.contains("projects  2 in"), "{text}");
    assert!(text.contains("atlas: Clean"), "{text}");
    assert!(text.contains("atlas: Claude Code, waits"), "{text}");
    assert!(text.ends_with("healthy\n"), "{text}");
    // Neither report nor log tell what was talked about.
    let log = format!("{:?}", home.log());
    assert!(!(text + &log).contains("secret plan"));
}

#[test]
fn a_summary_from_request_to_answer() {
    let home = Home::new();
    home.install_agent(
        "grep -q 'humidity sensor' || exit 1\necho 'Sure: {\"next\": \"Check it\"}'",
    );
    let output = home.run("--try-summary");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success(), "{text}");
    assert!(text.contains("next step: Check it"), "{text}");

    home.install_agent("cat >/dev/null; echo 'unknown option --tools' >&2; exit 2");
    let output = home.run("--try-summary");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("[summary_failed]"), "{text}");
    assert!(text.contains("unknown option --tools"), "{text}");
    // Names the command, not what was sent.
    let log = format!("{:?}", home.log());
    assert!(
        log.contains("summary_failed") && !log.contains("humidity"),
        "{log}"
    );
}

#[test]
fn every_problem_is_named_in_the_report_and_in_the_log() {
    let home = Home::new();
    let atlas = home.repository("atlas");
    home.remember(&[&atlas]);
    fs::write(atlas.join(".git/config"), "[broken").unwrap();
    fs::write(home.editor_storage().join("state.vscdb"), "no database").unwrap();

    home.talk(&atlas, "new-kind");
    let notes = home.path().join(if cfg!(target_os = "macos") {
        "Library/Application Support/codepick"
    } else {
        ".local/share/codepick"
    });
    fs::create_dir_all(&notes).unwrap();
    fs::write(notes.join("projects.sqlite3"), "no database, only text").unwrap();

    let output = home.doctor();
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(!output.status.success(), "{text}");
    for code in [
        "history_unreadable",
        "git_failed",
        "sessions_unreadable",
        "notes_unreadable",
    ] {
        assert!(text.contains(&format!("[{code}]")), "{text}");
        let logged = home.log().into_iter().find(|line| line["code"] == code);
        let logged = logged.expect("a log line");
        assert_eq!(logged["spans"][0]["action"], "doctor");
        assert_eq!(logged["level"], "WARN");
    }
}

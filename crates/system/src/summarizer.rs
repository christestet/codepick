use std::path::Path;
use std::process::Command;
use std::time::Duration;

use codepick_core::{Agent, Error, Summarizer};

use crate::Choices;
use crate::agents::{agents, summarize_arguments};
use crate::process::{Failure, converse, quiet};
use crate::programs::locate_agent;

const LIMIT: Duration = Duration::from_secs(180);

/// Asks the first installed agent that can answer without touching anything, or the one
/// the user chose.
pub struct AgentSummarizer {
    choices: Choices,
}

impl AgentSummarizer {
    pub fn new(choices: Choices) -> Self {
        Self { choices }
    }
}

/// Those that are installed and can do it.
pub(crate) fn able() -> impl Iterator<Item = &'static Agent> {
    agents().filter(|agent| summarize_arguments(agent).is_some() && locate_agent(agent).is_some())
}

impl Summarizer for AgentSummarizer {
    fn agent(&self) -> Option<&'static Agent> {
        self.choices.get().preferred(able())
    }

    #[tracing::instrument(level = "debug", skip_all, fields(agent = agent.id, bytes = request.len()))]
    fn ask(&self, agent: &'static Agent, request: &str) -> Result<String, Error> {
        let program = locate_agent(agent).ok_or(Error::AgentMissing { name: agent.name })?;
        ask(&program, agent, request, LIMIT)
    }
}

fn ask(
    program: &Path,
    agent: &'static Agent,
    request: &str,
    limit: Duration,
) -> Result<String, Error> {
    let arguments = summarize_arguments(agent).ok_or(Error::SummarizerMissing)?;
    let failed = |reason: String| Error::SummaryFailed {
        agent: agent.name,
        reason,
    };
    // An empty folder: the agent must not pick up instructions or files of a project.
    let room = tempfile::tempdir().map_err(|error| failed(error.to_string()))?;
    let mut command = Command::new(program);
    command.args(arguments).current_dir(room.path());
    converse(quiet(&mut command), Some(request.to_owned()), limit).map_err(|failure| {
        failed(match failure {
            // Agents print greetings and hints first, the cause comes last.
            Failure::Failed { status, message } => {
                let cause = message.lines().last().unwrap_or(&status);
                cause.chars().take(200).collect()
            }
            other => other.to_string(),
        })
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "helpers of tests")]
mod tests {
    use super::*;
    use std::fs;

    fn with_program(
        (unix, windows): (&str, &str),
        limit: Duration,
        check: impl Fn(&'static Agent, Result<String, Error>),
    ) {
        let folder = tempfile::tempdir().unwrap();
        let program = folder
            .path()
            .join(if cfg!(windows) { "agent.cmd" } else { "agent" });
        let script = if cfg!(windows) {
            format!("@echo off\r\n{windows}\r\n")
        } else {
            format!("#!/bin/sh\n{unix}\n")
        };
        fs::write(&program, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let able: Vec<_> = agents()
            .filter(|agent| summarize_arguments(agent).is_some())
            .collect();
        assert!(!able.is_empty());
        for agent in able {
            // More than a pipe holds.
            let request = "x".repeat(200_000);
            check(agent, ask(&program, agent, &request, limit));
        }
    }

    #[test]
    fn every_agent_gets_the_request_in_an_empty_folder() {
        let minute = Duration::from_secs(60);
        with_program(
            (
                "echo \"$(wc -c) $(ls -A | wc -l)\"",
                "powershell -NoProfile -Command \"\"\"$([Console]::In.ReadToEnd().Length) $(@(dir -Force).Count)\"\"\"",
            ),
            minute,
            |agent, answer| {
                let answer = answer.unwrap();
                let words: Vec<_> = answer.split_whitespace().collect();
                assert_eq!(words, ["200000", "0"], "{}", agent.id);
            },
        );
    }

    #[test]
    fn a_failure_names_the_cause() {
        let minute = Duration::from_secs(60);
        let script = (
            "echo Welcome >&2; echo 'not logged in' >&2; exit 1",
            "echo Welcome>&2\r\necho not logged in>&2\r\nexit /b 1",
        );
        with_program(script, minute, |agent, answer| {
            let error = answer.unwrap_err();
            assert_eq!(error.code(), "summary_failed");
            assert!(error.to_string().contains(agent.name));
            assert!(error.to_string().ends_with(": not logged in"), "{error}");
        });
        let script = ("exec sleep 20", "ping -n 20 127.0.0.1");
        with_program(script, Duration::from_millis(100), |_, answer| {
            assert!(answer.unwrap_err().to_string().contains("stopped after"));
        });
    }
}

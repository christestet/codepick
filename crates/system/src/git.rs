use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use codepick_core::git::{COMMIT_LIMIT, Commit, LOG_FORMAT, parse_log, parse_status};
use codepick_core::{Error, Inspector, Project, ProjectState};

use crate::process::{Failure, capture, quiet};

const LIMIT: Duration = Duration::from_secs(2);

/// Reads the state of a project from its Git repository.
#[derive(Default)]
pub struct GitInspector;

impl Inspector for GitInspector {
    #[tracing::instrument(level = "debug", skip_all, fields(path = %project.path.display()))]
    fn inspect(
        &self,
        project: &Project,
        understood: Option<&str>,
    ) -> Result<Option<ProjectState>, Error> {
        inspect(project.folder(), understood)
    }

    #[tracing::instrument(level = "debug", skip_all, fields(path = %project.path.display()))]
    fn commits_since(&self, project: &Project, at: i64) -> Result<Vec<Commit>, Error> {
        let since = format!("--since=@{at}");
        let arguments = ["-n", "1000", "--no-merges", LOG_FORMAT, &since, "--", "."];
        match git(project.folder(), "log", &arguments) {
            Err(Error::GitFailed { reason, .. })
                if reason.contains(NO_REPOSITORY) || reason.contains(NO_COMMITS) =>
            {
                Ok(Vec::new())
            }
            log => Ok(parse_log(&log?)),
        }
    }
}

fn inspect(folder: &Path, understood: Option<&str>) -> Result<Option<ProjectState>, Error> {
    let status = match git(folder, "status", STATUS) {
        Err(Error::GitFailed { reason, .. }) if reason.contains(NO_REPOSITORY) => return Ok(None),
        other => parse_status(&other?),
    };
    // Before the first commit there is no log to read, which Git calls an error.
    if status.unborn {
        return Ok(Some(ProjectState::assess(status, None, Vec::new())));
    }
    let last = git(folder, "log", &["-1", LOG_FORMAT])?;
    let last = parse_log(&last).into_iter().next();
    let since = understood
        .filter(|commit| is_sha(commit))
        .map(|commit| recent(folder, &format!("{commit}..HEAD")));
    if let Some(Ok(commits)) = since {
        let mut state = ProjectState::assess(status, last, commits);
        state.since_understood = true;
        return Ok(Some(state));
    }
    if let Some(Err(error)) = since {
        // Usually the commit was rewritten.
        tracing::debug!(%error, "the understood commit is gone");
    }
    let commits = recent(folder, "--since=14.days")?;
    Ok(Some(ProjectState::assess(status, last, commits)))
}

fn recent(folder: &Path, range: &str) -> Result<Vec<Commit>, Error> {
    let count = COMMIT_LIMIT.to_string();
    let arguments = [
        "-n",
        &count,
        "--no-merges",
        "--no-ext-diff",
        "--no-textconv",
        "--numstat",
        LOG_FORMAT,
        range,
        "--",
        ".",
    ];
    Ok(parse_log(&git(folder, "log", &arguments)?))
}

/// It comes from a file and becomes an argument.
fn is_sha(text: &str) -> bool {
    (7..=64).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

const NO_REPOSITORY: &str = "not a git repository";
const NO_COMMITS: &str = "does not have any commits yet";

const STATUS: &[&str] = &[
    "--porcelain=v1",
    "-z",
    "--branch",
    "--ignore-submodules=all",
    "--untracked-files=normal",
    "--",
    ".",
];

/// Read-only: no prompts, locks, fsmonitor, downloads or inherited `GIT_*` values.
fn git(folder: &Path, subcommand: &'static str, arguments: &[&str]) -> Result<String, Error> {
    let mut command = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    command
        .current_dir(folder)
        // Messages are compared and logged, so they must not depend on the language.
        .env("LC_ALL", "C")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .args(["--no-pager", "-c", "core.fsmonitor=false"])
        .args(["-c", "core.untrackedCache=false"])
        .args(["-c", "log.showSignature=false"])
        .arg(subcommand)
        .args(arguments);
    let start = Instant::now();
    let output = capture(quiet(&mut command), LIMIT);
    let ms = start.elapsed().as_millis() as u64;
    tracing::debug!(subcommand, ms, ok = output.is_ok(), "git");
    output.map_err(|failure| match failure {
        Failure::NotStarted(reason) => Error::GitUnavailable { reason },
        other => Error::GitFailed {
            command: subcommand,
            reason: other.to_string(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use codepick_core::Level;
    use std::fs;

    fn run(folder: &Path, arguments: &[&str]) {
        let status = Command::new("git")
            .current_dir(folder)
            .args(["-c", "user.name=Test", "-c", "user.email=t@example.invalid"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(arguments)
            .status()
            .unwrap();
        assert!(status.success());
    }

    fn state(folder: &Path) -> ProjectState {
        inspect(folder, None).unwrap().expect("a repository")
    }

    #[test]
    fn a_damaged_repository_is_an_error_not_an_empty_one() {
        let folder = tempfile::tempdir().unwrap();
        run(folder.path(), &["init", "-q"]);
        fs::write(folder.path().join(".git/config"), "[broken").unwrap();
        let error = inspect(folder.path(), None).unwrap_err();
        assert_eq!(error.code(), "git_failed");
        assert!(error.to_string().contains("config"), "{error}");
    }

    #[test]
    fn follows_a_repository_from_empty_to_reviewed_by_nobody() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        assert_eq!(inspect(folder, None), Ok(None));

        run(folder, &["init", "-q"]);
        let empty = state(folder);
        assert_eq!((empty.level, empty.last_commit), (Level::Clean, None));

        fs::write(folder.join("a"), "one\n").unwrap();
        let dirty = state(folder);
        assert_eq!((dirty.level, dirty.dirty), (Level::Dirty, 1));
        assert_eq!(dirty.branch, "main");

        run(folder, &["add", "a"]);
        run(folder, &["commit", "-q", "-m", "feat: one"]);
        assert_eq!(state(folder).level, Level::Clean);

        let trailer = "Co-Authored-By: Claude <noreply@anthropic.com>";
        fs::write(folder.join("a"), "two\n").unwrap();
        run(folder, &["commit", "-qa", "-m", "fix: two", "-m", trailer]);
        let review = state(folder);
        assert_eq!((review.level, review.unseen), (Level::Review, 1));
        let last = review.last_commit.unwrap();
        let after = |commit: &str| inspect(folder, Some(commit)).unwrap().unwrap();
        let understood = after(&last.sha);
        assert_eq!((understood.level, understood.unseen), (Level::Clean, 0));
        assert!(understood.since_understood);
        // Gone, or no commit at all.
        for commit in ["0123456789abcdef", "--output=x"] {
            assert_eq!(after(commit).unseen, 1);
            assert!(!after(commit).since_understood);
        }
        assert_eq!(last.subject, "fix: two");

        let project = Project {
            path: folder.into(),
            name: "x".into(),
            editor: "code".into(),
            own_opener: None,
            opener: codepick_core::Opener::default(),
            kind: codepick_core::Kind::Folder,
            section: codepick_core::Section::Recent,
        };
        let since = |at| GitInspector.commits_since(&project, at).unwrap().len();
        assert_eq!((since(last.at - 60), since(last.at + 60)), (2, 0));
    }
}

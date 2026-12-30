//! What Git's output means. Running Git is the job of `codepick-system`.

use crate::session::{clip, one_line};

/// Commits read at most; more are reported as "more than".
pub const COMMIT_LIMIT: usize = 100;
const FILE_LIMIT: usize = 40;

/// Fields end with US, records start with RS, `--numstat` lines follow each record.
pub const LOG_FORMAT: &str = "--format=%x1e%H%x1f%ct%x1f%an <%ae> \
    %(trailers:key=Co-Authored-By,valueonly,separator=%x2C)%x1f%s%x1f%b%x1f";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Commit {
    pub sha: String,
    /// Seconds since 1970.
    pub at: i64,
    pub subject: String,
    /// The text below the subject, on one line, without attribution.
    pub why: String,
    pub by_agent: bool,
    pub added: u64,
    pub removed: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub branch: String,
    /// No commit yet.
    pub unborn: bool,
    pub ahead: u32,
    pub dirty: u32,
    /// The first of them, with the two letters of their state.
    pub files: Vec<String>,
}

/// Reads `git log --numstat` in [`LOG_FORMAT`].
pub fn parse_log(raw: &str) -> Vec<Commit> {
    raw.split('\x1e')
        .filter_map(|record| {
            let mut fields = record.split('\x1f');
            let (sha, at, credit, subject, body, numstat) = (
                fields.next()?,
                fields.next()?,
                fields.next()?,
                fields.next()?,
                fields.next()?,
                fields.next()?,
            );
            let mut commit = Commit {
                sha: sha.trim().to_owned(),
                at: at.trim().parse().unwrap_or(0),
                subject: subject.trim().to_owned(),
                why: clip(&one_line(&without_trailers(body)), 500),
                by_agent: by_agent(credit),
                ..Commit::default()
            };
            for line in numstat.lines() {
                let mut columns = line.split('\t');
                if let (Some(added), Some(removed), Some(_)) =
                    (columns.next(), columns.next(), columns.next())
                {
                    // Binary files have "-" instead of numbers.
                    commit.added += added.parse().unwrap_or(0);
                    commit.removed += removed.parse().unwrap_or(0);
                }
            }
            Some(commit)
        })
        .collect()
}

fn without_trailers(body: &str) -> String {
    const TRAILERS: [&str; 3] = ["co-authored-by:", "signed-off-by:", "claude-session:"];
    body.lines()
        .filter(|line| {
            let line = line.trim().to_ascii_lowercase();
            !TRAILERS.iter().any(|trailer| line.starts_with(trailer))
                && !line.contains("generated with")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Reads `git status --porcelain=v1 -z --branch`.
pub fn parse_status(raw: &str) -> Status {
    let mut status = Status::default();
    let mut records = raw.split('\0');
    while let Some(record) = records.next() {
        if let Some(line) = record.strip_prefix("## ") {
            let (name, tracking) = line.split_once(" [").unwrap_or((line, ""));
            let name = name.split("...").next().unwrap_or(name);
            let unborn = name.strip_prefix("No commits yet on ");
            status.unborn = unborn.is_some();
            status.branch = unborn.unwrap_or(name).to_owned();
            status.ahead = tracking
                .trim_end_matches(']')
                .split(", ")
                .find_map(|part| part.strip_prefix("ahead ")?.parse().ok())
                .unwrap_or(0);
        } else if record.len() >= 4 {
            status.dirty += 1;
            if status.files.len() < FILE_LIMIT {
                status.files.push(record.to_owned());
            }
            // A rename is followed by its old name.
            if record.as_bytes()[..2]
                .iter()
                .any(|code| matches!(code, b'R' | b'C'))
            {
                records.next();
            }
        }
    }
    status
}

/// Attribution by trailer or author. A person called Claude is not enough.
fn by_agent(credit: &str) -> bool {
    const MARKS: &[&str] = &[
        "noreply@anthropic.com",
        "Claude Code",
        "codex",
        "Codex",
        "opencode",
        "OpenCode",
        "cursoragent",
        "Copilot",
        "copilot",
        "gemini-cli",
        "(aider)",
        "devin-ai",
    ];
    MARKS.iter().any(|mark| credit.contains(mark))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_counts_renames_once_and_reads_the_branch() {
        let status = parse_status(
            "## feature/x...origin/feature/x [ahead 12, behind 1]\0 M a.txt\0R  new\0old\0?? dir/\0",
        );
        assert_eq!(
            status,
            Status {
                branch: "feature/x".into(),
                ahead: 12,
                dirty: 3,
                unborn: false,
                files: [" M a.txt", "R  new", "?? dir/"].map(String::from).into(),
            }
        );
        let fresh = parse_status("## No commits yet on main\0");
        assert_eq!((fresh.branch.as_str(), fresh.dirty), ("main", 0));
        assert!(fresh.unborn);
    }

    #[test]
    fn log_separates_agent_and_human_commits() {
        let log = parse_log(
            "\x1eabc\x1f100\x1fAda <a@b.c> Claude <noreply@anthropic.com>\x1ffeat: x\x1fIt is\nfaster.\n\nCo-Authored-By: Claude <x>\n\x1f\n\n3\t1\tsrc/a\n-\t-\tbild.png\n\
             \x1edef\x1f90\x1fClaude Monet <cm@example.org> \x1ffix: y\x1f\x1f\n\n1\t0\tb\n",
        );
        assert_eq!(log.len(), 2);
        assert_eq!(
            log[0],
            Commit {
                sha: "abc".into(),
                at: 100,
                subject: "feat: x".into(),
                why: "It is faster.".into(),
                by_agent: true,
                added: 3,
                removed: 1
            }
        );
        assert!(!log[1].by_agent);
    }
}

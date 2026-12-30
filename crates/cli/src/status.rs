//! Where the projects stand, as JSON for other programs. The form is a promise: within one
//! [`VERSION`] fields are only added. Described in `docs/cli.md`.
//!
//! No notes of the user, nothing that was said in a session and no commit texts: whoever
//! runs this may be an agent.

use codepick_core::{Error, Facts, Level, Services};
use serde::Serialize;

const VERSION: u32 = 1;

#[derive(Serialize)]
struct Status {
    version: u32,
    /// When this was found out, in seconds since 1970 like all times.
    at: i64,
    /// Projects in which an agent waits.
    waiting: usize,
    /// Projects with agent commits nobody has confirmed.
    review: usize,
    /// In the order of the list in the window.
    projects: Vec<Project>,
    /// What could not be read. The rest is right all the same.
    problems: Vec<Problem>,
}

#[derive(Serialize)]
struct Project {
    name: String,
    path: String,
    pinned: bool,
    /// When something was committed or said, 0 if never.
    active: i64,
    /// `null` if no agent waits.
    waits: Option<Waits>,
    /// `null` without a repository, or if it could not be read.
    git: Option<Git>,
}

#[derive(Serialize)]
struct Waits {
    /// Its command, such as `claude`.
    agent: &'static str,
    /// `permission` or `answer`.
    #[serde(rename = "for")]
    what: &'static str,
    since: i64,
}

#[derive(Serialize)]
struct Git {
    /// What needs attention most: `review`, `dirty`, `unpushed` or `clean`.
    level: &'static str,
    branch: String,
    dirty: u32,
    ahead: u32,
    /// Agent commits that were not confirmed; `more` means that there are even more.
    unseen: u32,
    more: bool,
}

#[derive(Serialize)]
struct Problem {
    /// Stable, unlike the text.
    code: &'static str,
    text: String,
}

pub fn report(services: &Services, now: i64) -> serde_json::Result<String> {
    let (facts, problems) = services.facts();
    serde_json::to_string(&status(facts, &problems, now))
}

fn status(facts: Vec<Facts>, problems: &[Error], now: i64) -> Status {
    let projects: Vec<_> = facts.into_iter().map(|facts| project(facts, now)).collect();
    let review = |project: &&Project| project.git.as_ref().is_some_and(|git| git.unseen > 0);
    Status {
        version: VERSION,
        at: now,
        waiting: projects.iter().filter(|p| p.waits.is_some()).count(),
        review: projects.iter().filter(review).count(),
        projects,
        problems: problems
            .iter()
            .map(|error| Problem {
                code: error.code(),
                text: error.to_string(),
            })
            .collect(),
    }
}

fn project(facts: Facts, now: i64) -> Project {
    let session = facts.session.as_ref().filter(|session| session.waits(now));
    Project {
        active: facts.active(),
        waits: session.map(|session| Waits {
            agent: session.agent.id,
            what: if session.permission {
                "permission"
            } else {
                "answer"
            },
            since: session.at,
        }),
        git: facts.state.map(|state| Git {
            level: match state.level {
                Level::Review => "review",
                Level::Dirty => "dirty",
                Level::Unpushed => "unpushed",
                Level::Clean => "clean",
            },
            branch: state.branch,
            dirty: state.dirty,
            ahead: state.ahead,
            unseen: state.unseen,
            more: state.capped,
        }),
        pinned: facts.project.pinned(),
        name: facts.project.name,
        path: facts.project.path.to_string_lossy().into_owned(),
    }
}

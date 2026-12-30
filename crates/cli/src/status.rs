//! Where the projects stand. As JSON for other programs its form is a promise: within one
//! [`VERSION`] fields are only added. Described in `docs/cli.md`.
//!
//! No notes of the user, nothing that was said in a session and no commit texts: whoever
//! runs this may be an agent.

use codepick_core::{Error, Facts, Level, Services};
use serde::Serialize;

const VERSION: u32 = 1;

#[derive(Serialize)]
pub struct Status {
    pub version: u32,
    /// When this was found out, in seconds since 1970 like all times.
    pub at: i64,
    /// Projects in which an agent waits.
    pub waiting: usize,
    /// Projects with agent commits nobody has confirmed.
    pub review: usize,
    /// In the order of the list in the window.
    pub projects: Vec<Project>,
    /// What could not be read. The rest is right all the same.
    pub problems: Vec<Problem>,
}

#[derive(Serialize)]
pub struct Project {
    pub name: String,
    pub path: String,
    pub pinned: bool,
    /// When something was committed or said, 0 if never.
    pub active: i64,
    /// `null` if no agent waits.
    pub waits: Option<Waits>,
    /// `null` without a repository, or if it could not be read.
    pub git: Option<Git>,
}

#[derive(Serialize)]
pub struct Waits {
    /// Its command, such as `claude`.
    pub agent: &'static str,
    #[serde(skip)]
    pub name: &'static str,
    /// `permission` or `answer`.
    #[serde(rename = "for")]
    pub what: &'static str,
    pub since: i64,
}

#[derive(Serialize)]
pub struct Git {
    /// What needs attention most: `review`, `dirty`, `unpushed` or `clean`.
    pub level: &'static str,
    pub branch: String,
    pub dirty: u32,
    pub ahead: u32,
    /// Agent commits that were not confirmed; `more` means that there are even more.
    pub unseen: u32,
    pub more: bool,
}

#[derive(Serialize)]
pub struct Problem {
    /// Stable, unlike the text.
    pub code: &'static str,
    pub text: String,
}

pub fn look(services: &Services, now: i64) -> Status {
    let (facts, problems) = services.facts();
    status(facts, &problems, now)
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
            name: session.agent.name,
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

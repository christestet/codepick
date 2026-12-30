//! What the core needs from the computer.
//!
//! The contract for every implementation: calls may block, so a front end makes them off
//! its UI thread; and nothing is swallowed. "There is nothing" and "it could not be read"
//! are different answers.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::git::Commit;
use crate::{Error, Project, ProjectState, Session};

/// Where the project list comes from.
pub trait Catalog: Send + Sync {
    fn load(&self) -> Listing;
    fn set_pinned(&self, project: &Project, pinned: bool) -> Result<(), Error>;
}

/// One broken source must not hide the others, so projects and problems come together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// Pinned projects first, then recent ones, newest first. No path appears twice.
    pub projects: Vec<Project>,
    pub problems: Vec<Error>,
}

/// Finds out where a project stands. Never changes anything in it.
pub trait Inspector: Send + Sync {
    /// `None` if there is no repository.
    fn inspect(&self, project: &Project) -> Result<Option<ProjectState>, Error>;
    /// Newest first, none if there is no repository.
    fn commits_since(&self, project: &Project, at: i64) -> Result<Vec<Commit>, Error>;
}

/// Reads what coding agents stored about their sessions. Never writes there.
pub trait Transcripts: Send + Sync {
    /// The newest session of each of these folders. All at once, as some agents keep the
    /// sessions of all projects in one place.
    fn latest(&self, folders: &[PathBuf]) -> Latest;
    /// The newest sessions of one folder, read completely.
    fn history(&self, folder: &Path, limit: usize) -> History;
}

/// One agent that cannot be read must not hide the others.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Latest {
    pub sessions: HashMap<PathBuf, Session>,
    pub problems: Vec<Error>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    /// Newest first.
    pub sessions: Vec<Session>,
    pub problems: Vec<Error>,
}

/// Starts other programs.
pub trait Launcher: Send + Sync {
    fn open(&self, project: &Project, how: OpenIn) -> Result<(), Error>;
    /// Goes on with a session in a terminal.
    fn resume(&self, project: &Project, session: &Session) -> Result<(), Error>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenIn {
    SameWindow,
    NewWindow,
}

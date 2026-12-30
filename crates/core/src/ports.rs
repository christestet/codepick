//! What the core needs from the computer.
//!
//! The contract for every implementation: calls may block, so a front end makes them off
//! its UI thread; and nothing is swallowed. "There is nothing" and "it could not be read"
//! are different answers.

use crate::{Error, Project, ProjectState};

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
}

/// Starts other programs.
pub trait Launcher: Send + Sync {
    fn open(&self, project: &Project, how: OpenIn) -> Result<(), Error>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenIn {
    SameWindow,
    NewWindow,
}

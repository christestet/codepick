//! What the core needs from the computer.
//!
//! The contract for every implementation: calls may block, so a front end makes them off
//! its UI thread; and nothing is swallowed. "There is nothing" and "it could not be read"
//! are different answers.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::git::Commit;
use crate::notices::Claim;
use crate::resume::Continuation;
use crate::{
    Agent, Change, Decision, Editor, Error, Memo, Project, ProjectState, Session, Settings, Summary,
};

/// Where the project list comes from.
pub trait Catalog: Send + Sync {
    /// From what is known already.
    fn load(&self) -> Listing;
    /// Looks for projects on the disk, for the next [`Self::load`]. Takes up to some seconds.
    fn search(&self) -> Searched;
    fn set_pinned(&self, project: &Project, pinned: bool) -> Result<(), Error>;
    /// Puts a folder into the list by hand, also one the user had hidden.
    fn add(&self, folder: &Path, now: i64) -> Result<(), Error>;
    /// By its id, see [`crate::Opener::id`]; `None` goes by the settings again.
    fn set_opener(&self, project: &Project, id: Option<&str>) -> Result<(), Error>;
}

/// One broken source must not hide the others, so projects and problems come together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// Pinned projects first, then recent ones, then found ones, newest first. No path appears twice.
    pub projects: Vec<Project>,
    pub problems: Vec<Error>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Searched {
    /// Whether projects came or went.
    pub changed: bool,
    pub problems: Vec<Error>,
}

/// Finds out where a project stands. Never changes anything in it.
pub trait Inspector: Send + Sync {
    /// `None` if there is no repository. Only commits after `understood` need a look; without
    /// it, or if that commit is gone, those of the last two weeks.
    fn inspect(
        &self,
        project: &Project,
        understood: Option<&str>,
    ) -> Result<Option<ProjectState>, Error>;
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

/// What Codepick itself remembers about projects.
pub trait Notebook: Send + Sync {
    fn read(&self, projects: &[PathBuf]) -> Notes;
    /// The user knows everything up to this commit.
    fn set_understood(&self, project: &Path, commit: &str) -> Result<(), Error>;
    fn save_summary(&self, summary: &Summary) -> Result<(), Error>;
    /// To be changed. Unlike in [`Self::read`], an empty one means that there is none.
    fn memo(&self, project: &Path) -> Result<Memo, Error>;
    fn set_memo(&self, project: &Path, memo: &Memo) -> Result<(), Error>;
    /// Whether nobody tried to summarize this project unasked for so many seconds. If so, that
    /// counts as a try. Only one of several programs gets it.
    fn claim_summary(&self, project: &Path, pause: i64, now: i64) -> Result<bool, Error>;
    /// Whether the claim is new. Only one of several programs gets it.
    fn claim(&self, claim: Claim, now: i64) -> Result<bool, Error>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    pub notes: HashMap<PathBuf, Note>,
    pub problems: Vec<Error>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Note {
    pub understood: Option<String>,
    pub summary: Option<Summary>,
    pub memo: Memo,
}

/// Keeps what the user decided when agents deleted their transcripts. It is made of
/// conversations, so an implementation stores it unreadable for others or not at all.
pub trait DecisionLog: Send + Sync {
    /// Those already there stay as they are.
    fn keep(&self, project: &Path, decisions: &[Decision]) -> Result<(), Error>;
    /// Newest first.
    fn read(&self, project: &Path) -> Result<Vec<Decision>, Error>;
}

/// What the user chose.
pub trait Preferences: Send + Sync {
    /// From memory, so it may be called anywhere.
    fn settings(&self) -> Settings;
    /// The languages of the system, the most wanted one first, such as `de-AT`.
    fn languages(&self) -> Vec<String>;
    /// What there is to choose from.
    fn options(&self) -> Options;
    /// Counts at once, but only if it could be saved.
    fn change(&self, change: &Change) -> Result<(), Error>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// All that Codepick knows.
    pub agents: Vec<&'static Agent>,
    /// Those that are installed.
    pub installed: Vec<&'static Agent>,
    /// Those that are installed and can summarize.
    pub summarizers: Vec<&'static Agent>,
    /// Those that are installed.
    pub editors: Vec<&'static Editor>,
    /// Those that are installed.
    pub terminals: Vec<Terminal>,
    /// Whether Codepick may listen for keys itself, or the desktop has to.
    pub shortcut: bool,
    /// The keys the desktop calls Codepick with, if it has to and that can be found out. In
    /// the form of [`Settings::shortcut`].
    pub shortcut_of_desktop: Option<String>,
    pub starts_at_login: bool,
    /// Whether the system shows notices of this program.
    pub notices: bool,
    /// Folders to search for projects: those in use, and likely ones. All of them exist.
    pub folders: Vec<PathBuf>,
    /// Projects the user does not want to see.
    pub hidden: Vec<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Terminal {
    pub id: &'static str,
    pub name: &'static str,
}

/// Has an agent summarize. This is the only way anything leaves the computer.
pub trait Summarizer: Send + Sync {
    /// Who would do it.
    fn agent(&self) -> Option<&'static Agent>;
    /// The agent's answer. Takes up to a few minutes.
    fn ask(&self, agent: &'static Agent, request: &str) -> Result<String, Error>;
}

/// Where the user left off, as the editor and Git remember it. Reads; never
/// writes into the editor.
pub trait EditorHistory: Send + Sync {
    /// The file to continue in. An empty [`Continuation::source`] means: the
    /// newest change known to Git.
    fn context(&self, project: &Project, editor: &str) -> Continuation;
}

/// Starts other programs.
pub trait Launcher: Send + Sync {
    /// With its [`Project::opener`].
    fn open(&self, project: &Project, how: OpenIn) -> Result<(), Error>;
    /// The [`crate::Opener::id`] of a program the user typed, if there is one.
    fn find(&self, typed: &str) -> Result<String, Error>;
    /// Begins a session in a terminal.
    fn start(&self, project: &Project, agent: &'static Agent) -> Result<(), Error>;
    /// Goes on with a session in a terminal.
    fn resume(&self, project: &Project, session: &Session) -> Result<(), Error>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenIn {
    SameWindow,
    NewWindow,
}

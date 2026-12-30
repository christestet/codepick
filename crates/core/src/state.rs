use crate::git::{COMMIT_LIMIT, Commit, Status};

/// How much the repository of a project needs attention, least first. An agent that waits
/// for an answer comes before all of these, see [`crate::Session::waits`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    #[default]
    Clean,
    Unpushed,
    Dirty,
    /// Agent commits nobody has looked at.
    Review,
}

/// Where a project stands, derived from facts nobody has to maintain.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectState {
    pub level: Level,
    pub branch: String,
    /// The newest commit, empty if there is none.
    pub head: String,
    pub dirty: u32,
    /// The first uncommitted files, as Git's status names them.
    pub files: Vec<String>,
    pub ahead: u32,
    /// Agent commits of the last two weeks; `capped` means there are more.
    pub unseen: u32,
    pub capped: bool,
    /// The commits that may need a look, newest first, and whether they are the ones since
    /// the user last understood everything.
    pub recent: Vec<Commit>,
    pub since_understood: bool,
    pub last_commit: Option<Commit>,
}

impl ProjectState {
    /// `recent` are the commits that may still need a look, `last` is the newest of all.
    pub fn assess(status: Status, last: Option<Commit>, recent: Vec<Commit>) -> Self {
        let unseen = recent.iter().filter(|commit| commit.by_agent).count() as u32;
        let level = if unseen > 0 {
            Level::Review
        } else if status.dirty > 0 {
            Level::Dirty
        } else if status.ahead > 0 {
            Level::Unpushed
        } else {
            Level::Clean
        };
        Self {
            level,
            branch: status.branch,
            head: last
                .as_ref()
                .map_or_else(String::new, |commit| commit.sha.clone()),
            dirty: status.dirty,
            files: status.files,
            ahead: status.ahead,
            unseen,
            capped: recent.len() >= COMMIT_LIMIT,
            recent,
            since_understood: false,
            last_commit: last,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_most_urgent_fact_decides() {
        let level = |dirty, ahead, by_agent| {
            let status = Status {
                dirty,
                ahead,
                ..Status::default()
            };
            let commit = Commit {
                by_agent,
                ..Commit::default()
            };
            ProjectState::assess(status, None, vec![commit]).level
        };
        assert_eq!(level(0, 0, false), Level::Clean);
        assert_eq!(level(0, 1, false), Level::Unpushed);
        assert_eq!(level(1, 1, false), Level::Dirty);
        assert_eq!(level(1, 1, true), Level::Review);
    }
}

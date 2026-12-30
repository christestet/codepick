//! Where the user left off in a project, as the editor and Git remember it.
//!
//! The facts come from `codepick-system`: the workspace storage of the editor
//! family, or, when nothing is stored there, the newest change known to Git.
//! What the front end shows of it is its own decision.

use std::path::PathBuf;

/// The file to continue in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Continuation {
    /// Resolved, within the project. `None` when nothing is known.
    pub file: Option<PathBuf>,
    /// The line the editor's cursor stood on, one-based; 0 when unknown.
    pub line: u32,
    /// Who says so: the editor's name, or empty when Git's newest change is meant.
    pub source: String,
    /// When the source was last written, seconds since 1970.
    pub seen: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_continuation_knows_nothing() {
        let fresh = Continuation::default();
        assert_eq!(fresh.file, None);
        assert_eq!(fresh.line, 0);
        assert_eq!(fresh.source, "");
        assert_eq!(fresh.seen, 0);
    }
}

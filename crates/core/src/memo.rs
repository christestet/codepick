//! What the user wrote down about a project: only what Git and sessions do not show.

use crate::session::one_line;

/// As in the GTK app, which would cut off the rest.
const LONGEST: usize = 350;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memo {
    /// One line, may be empty.
    pub text: String,
    pub progress: Progress,
    /// When either was changed last.
    pub at: i64,
}

/// How far the project is, in the user's own judgement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Progress {
    #[default]
    Unsaid,
    Going,
    Paused,
    Blocked,
    Done,
}

impl Memo {
    pub fn new(text: &str, progress: Progress, at: i64) -> Self {
        Self {
            text: one_line(text),
            progress,
            at,
        }
    }

    /// Characters there are too many, if any.
    pub fn excess(&self) -> Option<usize> {
        let excess = self.text.chars().count().saturating_sub(LONGEST);
        (excess > 0).then_some(excess)
    }
}

impl Progress {
    /// Stored as the position in here.
    pub const ALL: [Self; 5] = [
        Self::Unsaid,
        Self::Going,
        Self::Paused,
        Self::Blocked,
        Self::Done,
    ];

    pub fn number(self) -> i64 {
        self as i64
    }

    /// An unknown one, perhaps of a newer version, says nothing.
    pub fn from_number(number: i64) -> Self {
        let known = usize::try_from(number).ok().and_then(|n| Self::ALL.get(n));
        known.copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_survives_storing() {
        for progress in Progress::ALL {
            assert_eq!(Progress::from_number(progress.number()), progress);
        }
        for unknown in [-1, 5] {
            assert_eq!(Progress::from_number(unknown), Progress::Unsaid);
        }
    }

    #[test]
    fn is_one_line_of_limited_length() {
        let memo = |text: &str| Memo::new(text, Progress::Unsaid, 0);
        assert_eq!(memo("  ask\nAnna \t first ").text, "ask Anna first");
        assert_eq!(memo(&"ü".repeat(350)).excess(), None);
        assert_eq!(memo(&"ü".repeat(352)).excess(), Some(2));
    }
}

//! The file to continue in: what the editor's storage remembers, and instead
//! of it, the newest change known to Git.

use std::fs;
use std::path::{Path, PathBuf};

use codepick_core::{Continuation, EditorHistory, Project};
use vscode_history as history;

/// The editors whose storage [`history::resume::workspace_hit`] can ask. For
/// any other, the storage has already been searched without a preference, and
/// Git's newest change may always say more than it.
const EDITORS_WITH_STORAGE: [&str; 6] = [
    "code",
    "code-oss",
    "code-insiders",
    "codium",
    "cursor",
    "windsurf",
];

/// Reads where the user left off. One type for [`EditorHistory`].
#[derive(Default)]
pub struct EditorContext;

impl EditorHistory for EditorContext {
    fn context(&self, project: &Project, editor: &str) -> Continuation {
        let folder = project.folder();
        let root = fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
        let mut answer =
            history::resume::workspace_hit(&root, editor).map_or(Continuation::default(), |hit| {
                Continuation {
                    file: Some(hit.path),
                    line: hit.line,
                    source: hit.source,
                    seen: hit.seen,
                }
            });
        if (answer.file.is_none() || !EDITORS_WITH_STORAGE.contains(&editor))
            && let Some((file, seen)) = newest_change(&root)
            && (answer.file.is_none() || seen > answer.seen)
        {
            answer = Continuation {
                file: Some(file),
                line: 0,
                source: String::new(),
                seen,
            };
        }
        answer
    }
}

/// The newest change known to Git: the most recently touched of the files the
/// status reports. `None` when Git does not answer, or reports nothing.
fn newest_change(root: &Path) -> Option<(PathBuf, i64)> {
    let top = PathBuf::from(
        crate::git::git(root, "rev-parse", &["--show-toplevel"])
            .ok()?
            .trim_end()
            .to_owned(),
    );
    let raw = crate::git::git(
        root,
        "status",
        &[
            "--porcelain=v1",
            "-z",
            "--ignore-submodules=all",
            "--untracked-files=normal",
            "--",
            ".",
        ],
    )
    .ok()?;
    let mut latest: Option<(PathBuf, i64)> = None;
    for file in history::resume::dirty_files(&top, &raw) {
        let Some(file) = history::resume::inside(root, Some(&file)) else {
            continue;
        };
        let seen = history::resume::modified(&file);
        if latest.as_ref().is_none_or(|(_, at)| seen > *at) {
            latest = Some((file, seen));
        }
    }
    latest
}

#[cfg(test)]
mod tests {
    use super::*;
    use codepick_core::{Kind, Project, Section};
    fn project(folder: &Path) -> Project {
        Project {
            name: "test".to_owned(),
            path: folder.to_path_buf(),
            editor: String::new(),
            own_opener: None,
            opener: None,
            kind: Kind::Folder,
            section: Section::Recent,
        }
    }

    #[test]
    fn without_any_memory_the_answer_is_empty() {
        let empty = std::env::temp_dir().join("codepick-resume-empty");
        std::fs::remove_dir_all(&empty).ok();
        std::fs::create_dir_all(&empty).unwrap();
        let answer = EditorContext.context(&project(&empty), "code");
        assert_eq!(answer, Continuation::default());
        std::fs::remove_dir_all(&empty).unwrap();
    }
}

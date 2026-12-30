use codepick_core::{Catalog, Error, Kind, Listing, Project, Section};
use vscode_history as history;

/// Recent projects from the history of VS Code and its relatives, and the shared pins.
#[derive(Default)]
pub struct VsCodeCatalog;

const LIMIT: usize = 100;

impl Catalog for VsCodeCatalog {
    #[tracing::instrument(level = "debug", skip_all)]
    fn load(&self) -> Listing {
        let mut problems = Vec::new();
        let found = history::list_reporting(LIMIT, &mut problems);
        let pinned = found.pinned.into_iter().map(|row| (row, Section::Pinned));
        let recent = found.recent.into_iter().map(|row| (row, Section::Recent));
        Listing {
            projects: pinned
                .chain(recent)
                .filter_map(|(row, section)| local(row, section))
                .collect(),
            problems: problems.into_iter().map(error).collect(),
        }
    }

    #[tracing::instrument(level = "debug", skip_all)]
    fn set_pinned(&self, project: &Project, pinned: bool) -> Result<(), Error> {
        // Saving over a file that cannot be read would lose every pin in it.
        if let Some(problem) = history::pins_problem() {
            return Err(error(problem));
        }
        let kind = match project.kind {
            Kind::Folder => "folder",
            Kind::Workspace => "workspace",
        };
        history::set_pin(
            &project.path.to_string_lossy(),
            &project.editor,
            kind,
            pinned,
        )
        .map_err(|error| Error::PinsNotSaved {
            reason: error.to_string(),
        })
    }
}

fn error(problem: history::Problem) -> Error {
    let history::Problem {
        editor,
        path,
        reason,
    } = problem;
    if editor.is_empty() {
        Error::PinsUnreadable { path, reason }
    } else {
        Error::HistoryUnreadable {
            editor: codepick_core::editor::find(editor).name,
            path,
            reason,
        }
    }
}

/// Remote projects have no path and are left out, as in the GTK app.
fn local(row: history::Project, section: Section) -> Option<Project> {
    (!row.path.is_empty()).then(|| Project {
        kind: if row.kind == "workspace" || row.path.ends_with(".code-workspace") {
            Kind::Workspace
        } else {
            Kind::Folder
        },
        path: row.path.into(),
        name: row.name,
        editor: row.editor,
        section,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_projects_are_left_out() {
        let row = |path: &str| history::Project {
            name: "x".into(),
            path: path.into(),
            editor: "code".into(),
            kind: "folder".into(),
            ..Default::default()
        };
        assert_eq!(local(row(""), Section::Recent), None);
        let workspace = local(row("/a/x.code-workspace"), Section::Pinned).unwrap();
        assert_eq!(workspace.kind, Kind::Workspace);
        assert_eq!(workspace.folder(), std::path::Path::new("/a"));
    }
}

use std::path::{Path, PathBuf};

use crate::editor::Opener;

/// A folder or workspace file on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// Absolute; identifies the project.
    pub path: PathBuf,
    pub name: String,
    /// Command of the editor it was last seen in, see [`crate::Editor::id`].
    pub editor: String,
    /// Id of what the user chose for this project, see [`Opener::id`].
    pub own_opener: Option<String>,
    /// What opens it, all choices considered.
    pub opener: Option<Opener>,
    pub kind: Kind,
    pub section: Section,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    /// A `.code-workspace` file.
    Workspace,
}

/// Where a project stands in the list, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    Pinned,
    Recent,
    /// Nobody opened it yet, a search came across it.
    Found,
}

impl Project {
    pub fn pinned(&self) -> bool {
        self.section == Section::Pinned
    }

    /// The folder to work in: the project itself, or the one around a workspace file.
    pub fn folder(&self) -> &Path {
        match self.kind {
            Kind::Folder => &self.path,
            Kind::Workspace => self.path.parent().unwrap_or(&self.path),
        }
    }
}

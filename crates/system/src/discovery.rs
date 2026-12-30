//! Finding projects nobody had to add: Git projects below the folders the user chose, and
//! those agents worked in. The rules are those of the GTK app.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use codepick_core::Error;

/// Levels below a chosen folder, and bounds for folders that turn out to be huge.
const DEPTH: usize = 3;
const FOLDERS: usize = 20_000;
const MOST: usize = 500;

/// Folders that hold dependencies or build results, never someone's own projects.
const SKIPPED: &[&str] = &[
    "node_modules",
    "target",
    "vendor",
    "build",
    "dist",
    "venv",
    "__pycache__",
];
/// Directly in the home folder of a Mac. Looking into them asks the user for permission.
const OF_THE_MAC: &[&str] = &["Library", "Applications", "Movies", "Music", "Pictures"];

/// Where people keep their projects, below the home folder.
const USUAL: &[&str] = &[
    "Work",
    "Projekte",
    "Projects",
    "projects",
    "dev",
    "Developer",
    "src",
    "code",
    "Code",
    "repos",
    "git",
    "workspace",
    "Documents/GitHub",
];

/// What one search found. The time is that of the last commit or checkout, or of the last
/// agent session if that is newer.
#[derive(Default)]
pub struct Discovery {
    places: HashMap<PathBuf, i64>,
}

impl Discovery {
    /// Every Git project below a folder.
    pub fn below(&mut self, root: &Path, home: Option<&Path>) -> Result<(), Error> {
        // As it is really called, so that no project is found twice.
        let root = match dunce::canonicalize(root) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                // Perhaps on a disk that is not connected. The settings show it.
                tracing::info!(folder = %root.display(), "not there");
                return Ok(());
            }
            real => real.map_err(|error| unreadable(root, error))?,
        };
        let entries = folders(&root).map_err(|error| unreadable(&root, error))?;
        let mut left = FOLDERS;
        self.enter(&root, entries, 0, home, &mut left);
        if left == 0 {
            tracing::warn!(folder = %root.display(), "too large, searched only in part");
        }
        Ok(())
    }

    /// Links are not followed, and a project's own folders are not searched.
    fn enter(
        &mut self,
        folder: &Path,
        inside: Inside,
        depth: usize,
        home: Option<&Path>,
        left: &mut usize,
    ) {
        if inside.is_project {
            self.add(folder, touched(folder));
        }
        // Only the chosen folder itself may be a project and contain others.
        if depth >= DEPTH || (inside.is_project && depth > 0) {
            return;
        }
        for name in inside.folders {
            if is_skipped(&name, home == Some(folder)) {
                continue;
            }
            if *left == 0 {
                return;
            }
            *left -= 1;
            let below = folder.join(name);
            match folders(&below) {
                Ok(inside) => self.enter(&below, inside, depth + 1, home, left),
                Err(error) => tracing::debug!(folder = %below.display(), %error, "skipped"),
            }
        }
    }

    /// The project around the folder of an agent session, if it is one to keep.
    pub fn around(&mut self, folder: &Path, at: i64, home: Option<&Path>, temporary: &[PathBuf]) {
        // An agent's worktree has a `.git` file, not a folder, so it leads on to the project
        // it belongs to.
        let project = folder
            .ancestors()
            .take_while(|folder| Some(*folder) != home && folder.parent().is_some())
            .find(|folder| folder.join(".git").is_dir());
        if let Some(project) = project.and_then(|project| dunce::canonicalize(project).ok())
            && is_lasting(&project, temporary)
        {
            self.add(&project, at);
        }
    }

    fn add(&mut self, project: &Path, at: i64) {
        let known = self.places.entry(project.to_owned()).or_insert(at);
        *known = at.max(*known);
    }

    /// Newest first.
    pub fn finish(self) -> Vec<(PathBuf, i64)> {
        let mut places: Vec<_> = self.places.into_iter().collect();
        places.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        places.truncate(MOST);
        places
    }
}

/// Folders worth suggesting, as they are really called.
pub fn suggestions(home: &Path) -> impl Iterator<Item = PathBuf> {
    USUAL
        .iter()
        .map(|name| home.join(name))
        .filter(|path| path.is_dir())
        .filter_map(|path| dunce::canonicalize(path).ok())
}

/// Places whose contents are gone soon.
pub fn temporary() -> Vec<PathBuf> {
    let mut places = vec![std::env::temp_dir()];
    if cfg!(unix) {
        places.extend(["/tmp", "/var/tmp"].map(PathBuf::from));
    }
    let real = places
        .iter()
        .filter_map(|path| dunce::canonicalize(path).ok());
    let real: Vec<_> = real.collect();
    places.extend(real);
    places
}

struct Inside {
    is_project: bool,
    folders: Vec<std::ffi::OsString>,
}

fn folders(folder: &Path) -> io::Result<Inside> {
    let mut inside = Inside {
        is_project: false,
        folders: Vec::new(),
    };
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_name() == ".git" {
            inside.is_project = true;
        } else if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            inside.folders.push(entry.file_name());
        }
    }
    Ok(inside)
}

fn is_skipped(name: &OsStr, in_home: bool) -> bool {
    let name = name.to_string_lossy();
    name.starts_with('.')
        || SKIPPED.contains(&&*name)
        || (cfg!(target_os = "macos") && in_home && OF_THE_MAC.contains(&&*name))
        // Where programs keep their files, among them whole repositories.
        || (cfg!(windows) && in_home && name == "AppData")
}

/// Neither temporary nor hidden, like the working copies tools make for themselves.
fn is_lasting(project: &Path, temporary: &[PathBuf]) -> bool {
    let is_hidden = |part: Component| part.as_os_str().to_string_lossy().starts_with('.');
    !temporary.iter().any(|place| project.starts_with(place))
        && !project.components().any(is_hidden)
}

/// The reflog moves with commits and checkouts, but not when someone only looks.
fn touched(project: &Path) -> i64 {
    let git = project.join(".git");
    let modified = |path: &Path| fs::metadata(path)?.modified();
    modified(&git.join("logs/HEAD"))
        .or_else(|_| modified(&git))
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_secs() as i64)
}

fn unreadable(folder: &Path, error: io::Error) -> Error {
    Error::FolderUnreadable {
        path: folder.to_owned(),
        reason: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Not hidden, as temporary folders otherwise are here.
    fn home() -> (tempfile::TempDir, PathBuf) {
        let home = tempfile::Builder::new().prefix("home").tempdir().unwrap();
        let path = dunce::canonicalize(home.path()).unwrap();
        (home, path)
    }

    fn make(home: &Path, folders: &[&str]) {
        for folder in folders {
            fs::create_dir_all(home.join(folder)).unwrap();
        }
    }

    fn names(discovery: Discovery, home: &Path) -> Vec<String> {
        let places = discovery.finish().into_iter();
        let mut names: Vec<_> = places
            .map(|(path, _)| path.strip_prefix(home).unwrap().display().to_string())
            .map(|name| name.replace('\\', "/"))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn finds_projects_but_not_what_is_inside_of_them() {
        let (_keep, home) = home();
        make(
            &home,
            &[
                "work/.git",
                "work/atlas/.git",
                "work/atlas/part/.git",
                "work/a/b/c/.git",
                "work/a/b/c/d/.git",
                "work/a/b/too/deep/.git",
                "work/node_modules/x/.git",
                "work/.cache/x/.git",
                "work/plain",
            ],
        );
        let mut discovery = Discovery::default();
        discovery.below(&home.join("work"), None).unwrap();
        // The same again, and a part of it.
        discovery.below(&home.join("work/a"), None).unwrap();
        assert_eq!(
            names(discovery, &home),
            ["work", "work/a/b/c", "work/a/b/too/deep", "work/atlas"]
        );
    }

    #[test]
    fn a_folder_that_is_gone_is_no_problem_but_a_locked_one_is() {
        let (_keep, home) = home();
        let mut discovery = Discovery::default();
        discovery.below(&home.join("gone"), None).unwrap();
        fs::write(home.join("file"), "").unwrap();
        let error = discovery.below(&home.join("file"), None).unwrap_err();
        assert_eq!(error.code(), "folder_unreadable");
    }

    #[test]
    fn sessions_lead_to_the_project_around_them() {
        let (_keep, home) = home();
        make(
            &home,
            &[
                ".git",
                "atlas/.git",
                "atlas/src/deep",
                "atlas/trees/one",
                ".hidden/x/.git",
                "tmp/x/.git",
                "plain",
            ],
        );
        fs::write(home.join("atlas/trees/one/.git"), "gitdir: elsewhere").unwrap();
        let temporary = [home.join("tmp")];
        let mut discovery = Discovery::default();
        for (folder, at) in [
            ("atlas/src/deep", 5),
            ("atlas/trees/one", 9),
            ("atlas/gone", 7),
            (".hidden/x", 1),
            ("tmp/x", 1),
            // The home folder is no project, even if it is a repository.
            ("plain", 1),
        ] {
            discovery.around(&home.join(folder), at, Some(&home), &temporary);
        }
        assert_eq!(discovery.finish(), [(home.join("atlas"), 9)]);
    }

    #[test]
    fn suggests_each_folder_once_whatever_its_case() {
        let (_keep, home) = home();
        make(&home, &["projects", "Work"]);
        let mut found: Vec<_> = suggestions(&home).collect();
        found.dedup();
        assert_eq!(found, [home.join("Work"), home.join("projects")]);
    }
}

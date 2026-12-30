//! What Codepick remembers. Same places and forms as the GTK app, so that both can be used
//! side by side: a table in `projects.sqlite3` and one JSON file for each summary.

use std::collections::HashMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use codepick_core::briefing::key;
use codepick_core::{Claim, Error, Note, Notebook, Notes, Summary};
use rusqlite::{Connection, OpenFlags, params};

/// As the GTK app creates it. The columns not used here are its own.
const TABLE: &str = "CREATE TABLE IF NOT EXISTS facts(path TEXT PRIMARY KEY, \
    seen TEXT NOT NULL DEFAULT '', tried INTEGER NOT NULL DEFAULT 0, \
    level TEXT NOT NULL DEFAULT '', label TEXT NOT NULL DEFAULT '', \
    headline TEXT NOT NULL DEFAULT '')";

/// The same.
const NOTICES: &str = "CREATE TABLE IF NOT EXISTS notices(path TEXT NOT NULL, \
    kind TEXT NOT NULL, mark TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(path, kind))";

pub struct NoteFiles {
    /// `None` without a home folder.
    folder: Option<PathBuf>,
}

impl NoteFiles {
    pub fn new() -> Self {
        Self { folder: folder() }
    }

    fn database(&self) -> Option<PathBuf> {
        Some(self.folder.as_ref()?.join("projects.sqlite3"))
    }

    fn summary_file(&self, project: &Path) -> Option<PathBuf> {
        let name = format!("{}.json", key(&project.to_string_lossy()));
        Some(self.folder.as_ref()?.join("briefs").join(name))
    }

    fn summary(&self, project: &Path) -> Result<Option<Summary>, Error> {
        let Some(path) = self.summary_file(project) else {
            return Ok(None);
        };
        let unreadable = |reason: String| Error::NotesUnreadable {
            path: path.clone(),
            reason,
        };
        let text = match fs::read(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            text => text.map_err(|error| unreadable(error.to_string()))?,
        };
        let summary: Summary =
            serde_json::from_slice(&text).map_err(|error| unreadable(error.to_string()))?;
        // Two paths could have the same key.
        Ok(Some(summary).filter(|summary| summary.path == project))
    }
}

/// The database of both apps.
pub(crate) fn database() -> Option<PathBuf> {
    Some(folder()?.join("projects.sqlite3"))
}

/// The usual place of each platform.
pub(crate) fn folder() -> Option<PathBuf> {
    let variable = |name| {
        env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let base = if cfg!(target_os = "macos") {
        env::home_dir()?.join("Library/Application Support")
    } else if cfg!(windows) {
        variable("LOCALAPPDATA")?
    } else {
        variable("XDG_DATA_HOME").or_else(|| Some(env::home_dir()?.join(".local/share")))?
    };
    Some(base.join("codepick"))
}

impl Default for NoteFiles {
    fn default() -> Self {
        Self::new()
    }
}

impl Notebook for NoteFiles {
    #[tracing::instrument(level = "debug", skip_all, fields(projects = projects.len()))]
    fn read(&self, projects: &[PathBuf]) -> Notes {
        let mut problems = Vec::new();
        let mut understood = HashMap::new();
        if let Some(path) = self.database().filter(|path| path.exists()) {
            understood = read_understood(&path).unwrap_or_else(|error| {
                let reason = error.to_string();
                problems.push(Error::NotesUnreadable { path, reason });
                HashMap::new()
            });
        }
        let notes = projects.iter().map(|project| {
            let summary = self.summary(project).unwrap_or_else(|error| {
                problems.push(error);
                None
            });
            let understood = understood.remove(&*project.to_string_lossy());
            let note = Note {
                understood,
                summary,
            };
            (project.clone(), note)
        });
        let notes = notes.collect();
        Notes { notes, problems }
    }

    #[tracing::instrument(level = "debug", skip_all, fields(project = %project.display()))]
    fn set_understood(&self, project: &Path, commit: &str) -> Result<(), Error> {
        let path = self.database().ok_or_else(no_home)?;
        open_to_write(&path, TABLE)?
            .execute(
                "INSERT INTO facts(path, seen) VALUES(?1, ?2) \
                 ON CONFLICT(path) DO UPDATE SET seen = excluded.seen",
                params![project.to_string_lossy(), commit],
            )
            .map_err(not_saved)?;
        Ok(())
    }

    #[tracing::instrument(level = "debug", skip_all, fields(project = %summary.path.display()))]
    fn save_summary(&self, summary: &Summary) -> Result<(), Error> {
        let path = self.summary_file(&summary.path).ok_or_else(no_home)?;
        let folder = path.parent().unwrap_or(&path);
        let text = serde_json::to_vec(summary).map_err(not_saved)?;
        create_folder(folder).map_err(not_saved)?;
        // Replaced at once, and private like every file of this kind.
        let mut file = tempfile::NamedTempFile::new_in(folder).map_err(not_saved)?;
        file.write_all(&text).map_err(not_saved)?;
        file.persist(&path).map_err(not_saved)?;
        Ok(())
    }

    #[tracing::instrument(level = "debug", skip_all, fields(project = %project.display()))]
    fn claim_summary(&self, project: &Path, pause: i64, now: i64) -> Result<bool, Error> {
        let path = self.database().ok_or_else(no_home)?;
        // One statement, so that of two programs only one gets it.
        let changed = open_to_write(&path, TABLE)?
            .execute(
                "INSERT INTO facts(path, tried) VALUES(?1, ?2) \
                 ON CONFLICT(path) DO UPDATE SET tried = excluded.tried \
                 WHERE excluded.tried - tried >= ?3",
                params![project.to_string_lossy(), now, pause],
            )
            .map_err(not_saved)?;
        Ok(changed == 1)
    }

    #[tracing::instrument(level = "debug", skip_all, fields(project = %claim.project.display(), kind = claim.kind))]
    fn claim(&self, claim: Claim, now: i64) -> Result<bool, Error> {
        let path = self.database().ok_or_else(no_home)?;
        // One statement, so that of two programs only one gets it.
        let changed = open_to_write(&path, NOTICES)?
            .execute(
                "INSERT INTO notices(path, kind, mark, at) VALUES(?1, ?2, ?3, ?4) \
                 ON CONFLICT(path, kind) DO UPDATE SET mark = excluded.mark, at = excluded.at \
                 WHERE mark != excluded.mark AND excluded.at - at >= ?5",
                params![
                    claim.project.to_string_lossy(),
                    claim.kind,
                    claim.mark,
                    now,
                    claim.gap
                ],
            )
            .map_err(not_saved)?;
        Ok(changed == 1)
    }
}

pub(crate) fn no_home() -> Error {
    not_saved("no home folder")
}

pub(crate) fn not_saved(reason: impl ToString) -> Error {
    Error::NotesNotSaved {
        reason: reason.to_string(),
    }
}

pub(crate) fn open(path: &Path, access: OpenFlags) -> rusqlite::Result<Connection> {
    let flags = access | OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    // SQLite refuses links anywhere in the path, but only the file itself matters.
    let path = path.parent().and_then(|folder| {
        let folder = folder.canonicalize().ok()?;
        Some(folder.join(path.file_name()?))
    });
    let database = Connection::open_with_flags(path.unwrap_or_default(), flags)?;
    database.busy_timeout(Duration::from_millis(500))?;
    Ok(database)
}

/// Creates what is missing. `table` is the statement for the table that is needed.
pub(crate) fn open_to_write(path: &Path, table: &str) -> Result<Connection, Error> {
    create_private(path).map_err(not_saved)?;
    let database = open(path, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(not_saved)?;
    database.execute(table, []).map_err(not_saved)?;
    Ok(database)
}

fn read_understood(path: &Path) -> rusqlite::Result<HashMap<String, String>> {
    let database = open(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    if !database.table_exists(None, "facts")? {
        return Ok(HashMap::new());
    }
    database
        .prepare("SELECT path, seen FROM facts WHERE seen != ''")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

fn create_folder(folder: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

/// An empty file only the user can read, unless it exists; SQLite accepts it as a new
/// database.
pub(crate) fn create_private(path: &Path) -> std::io::Result<()> {
    create_folder(path.parent().unwrap_or(path))?;
    let mut options = OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes() -> (tempfile::TempDir, NoteFiles) {
        let home = tempfile::tempdir().unwrap();
        let folder = Some(home.path().join("codepick"));
        (home, NoteFiles { folder })
    }

    fn read(notes: &NoteFiles) -> (Note, Vec<Error>) {
        let mut read = notes.read(&["/p".into()]);
        (read.notes.remove(Path::new("/p")).unwrap(), read.problems)
    }

    #[test]
    fn a_summary_is_tried_once_in_a_while() {
        let (_home, notes) = notes();
        let project = Path::new("/p");
        notes.set_understood(project, "abc1234").unwrap();
        let claim = |now| notes.claim_summary(project, 1800, now).unwrap();
        assert!(claim(10_000));
        assert!(!claim(11_799));
        assert!(claim(11_800));
        // What else is known about it stays.
        assert_eq!(read(&notes).0.understood.as_deref(), Some("abc1234"));
    }

    #[test]
    fn a_claim_is_granted_once_and_not_too_soon() {
        let (_home, notes) = notes();
        let claim = |project: &str, mark, gap, now| {
            let project = Path::new(project);
            let kind = "review";
            let claim = Claim {
                project,
                kind,
                mark,
                gap,
            };
            notes.claim(claim, now).unwrap()
        };
        assert!(claim("/p", "a", 10, 100));
        assert!(!claim("/p", "a", 10, 200));
        assert!(claim("/p", "b", 10, 110));
        assert!(!claim("/p", "c", 10, 119));
        assert!(claim("/p", "c", 10, 120));
        assert!(claim("/other", "c", 10, 120));
    }

    #[test]
    fn remembers_what_was_understood_and_summarized() {
        let (_home, notes) = notes();
        assert_eq!(read(&notes), (Note::default(), vec![]));
        let summary = Summary {
            path: "/p".into(),
            by: "claude".into(),
            ..Summary::default()
        };
        notes.save_summary(&summary).unwrap();
        for commit in ["abc1234", "def5678"] {
            notes.set_understood(Path::new("/p"), commit).unwrap();
        }
        let expected = Note {
            understood: Some("def5678".into()),
            summary: Some(summary),
        };
        assert_eq!(read(&notes), (expected, vec![]));
    }

    #[test]
    fn keeps_what_the_gtk_app_stored_in_the_same_row() {
        let (_home, notes) = notes();
        notes.set_understood(Path::new("/p"), "abc1234").unwrap();
        let database = Connection::open(notes.database().unwrap()).unwrap();
        let sql = "UPDATE facts SET tried = 7, headline = 'x'";
        database.execute(sql, []).unwrap();
        notes.set_understood(Path::new("/p"), "def5678").unwrap();
        let row: (i64, String, String) = database
            .query_row("SELECT tried, headline, seen FROM facts", [], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap();
        assert_eq!(row, (7, "x".into(), "def5678".into()));
    }

    #[test]
    fn damaged_notes_are_reported_and_not_overwritten() {
        let (_home, notes) = notes();
        let (database, summary) = (
            notes.database().unwrap(),
            notes.summary_file(Path::new("/p")).unwrap(),
        );
        fs::create_dir_all(summary.parent().unwrap()).unwrap();
        fs::write(&database, "no database, but some text").unwrap();
        fs::write(&summary, "{").unwrap();
        let codes: Vec<_> = read(&notes).1.iter().map(Error::code).collect();
        assert_eq!(codes, ["notes_unreadable", "notes_unreadable"]);
        let error = notes
            .set_understood(Path::new("/p"), "abc1234")
            .unwrap_err();
        assert_eq!(error.code(), "notes_not_saved");
        assert!(
            fs::read_to_string(&database)
                .unwrap()
                .starts_with("no database")
        );
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_can_read_them() {
        use std::os::unix::fs::PermissionsExt;
        let (_home, notes) = notes();
        notes.set_understood(Path::new("/p"), "abc1234").unwrap();
        notes
            .save_summary(&Summary {
                path: "/p".into(),
                ..Summary::default()
            })
            .unwrap();
        let summary = notes.summary_file(Path::new("/p")).unwrap();
        for file in [notes.database().unwrap(), summary] {
            let mode = file.metadata().unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "{}", file.display());
        }
    }
}

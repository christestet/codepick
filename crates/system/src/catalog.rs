//! The project list: what the editors remember, then what a search found, without what the
//! user has hidden. Found and hidden projects are in the tables of the GTK app. A project
//! the user added, noted something about, or chose an editor for, stays even if no editor
//! remembers it, until it is hidden.

use std::collections::HashSet;
use std::env;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use codepick_core::{Catalog, Error, Kind, Listing, Opener, Project, Searched, Section};
use rusqlite::{Connection, OpenFlags, params};

use crate::discovery::{self, Discovery};
use crate::{AgentTranscripts, Choices, editors, history, notes};

const FOUND: &str = "CREATE TABLE IF NOT EXISTS found(path TEXT PRIMARY KEY, at INTEGER NOT NULL)";
const HIDDEN: &str = "CREATE TABLE IF NOT EXISTS hidden(path TEXT PRIMARY KEY)";

pub struct ProjectCatalog {
    /// `None` without a home folder.
    database: Option<PathBuf>,
    home: Option<PathBuf>,
    temporary: Vec<PathBuf>,
    transcripts: Arc<AgentTranscripts>,
    choices: Choices,
    /// One search at a time, so that the last one to start is also the last to be stored.
    searching: Mutex<()>,
}

impl ProjectCatalog {
    pub fn new(transcripts: Arc<AgentTranscripts>, choices: Choices) -> Self {
        Self {
            database: notes::database(),
            home: env::home_dir(),
            temporary: discovery::temporary(),
            transcripts,
            choices,
            searching: Mutex::new(()),
        }
    }

    /// Adds what the user told Codepick about, and below it what the search found.
    fn complete(&self, listing: &mut Listing, editor: &str) -> Result<(), Error> {
        let Some(path) = self.database.as_ref().filter(|path| path.exists()) else {
            return Ok(());
        };
        let Stored {
            mut told,
            found,
            hidden,
        } = read(path).map_err(|error| Error::NotesUnreadable {
            path: path.clone(),
            reason: error.to_string(),
        })?;
        // The same folder may be known under a link.
        let mut known: HashSet<_> = listing
            .projects
            .iter()
            .filter_map(|project| project.path.canonicalize().ok())
            .collect();
        let mine = told.iter().filter(|(path, _)| path.is_absolute());
        let mine = mine.map(|(path, _)| (path.clone(), Section::Recent));
        let found = found.into_iter().map(|(path, _)| (path, Section::Found));
        for (path, section) in mine.chain(found) {
            // Also `false` for what is gone.
            if !path.canonicalize().is_ok_and(|real| known.insert(real)) {
                continue;
            }
            listing.projects.push(Project {
                name: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into(),
                kind: if path.extension().is_some_and(|end| end == "code-workspace") {
                    Kind::Workspace
                } else {
                    Kind::Folder
                },
                path,
                editor: editor.to_owned(),
                own_opener: None,
                opener: Opener::default(),
                section,
            });
        }
        listing
            .projects
            .retain(|project| project.pinned() || !hidden.contains(&project.path));
        for project in &mut listing.projects {
            let known = told.iter_mut().find(|(path, _)| *path == project.path);
            project.own_opener = known.and_then(|(_, opener)| opener.take());
        }
        Ok(())
    }

    /// `true` if projects came or went.
    fn store(&self, places: &[(PathBuf, i64)]) -> Result<bool, Error> {
        let path = self.database.as_ref().ok_or_else(notes::no_home)?;
        if places.is_empty() && !path.exists() {
            return Ok(false);
        }
        let mut database = notes::open_to_write(path, FOUND)?;
        replace(&mut database, places).map_err(notes::not_saved)
    }
}

impl Catalog for ProjectCatalog {
    #[tracing::instrument(level = "debug", skip_all)]
    fn load(&self) -> Listing {
        let (mut listing, editor) = history::load();
        if let Err(error) = self.complete(&mut listing, &editor) {
            listing.problems.push(error);
        }
        let settings = self.choices.get();
        let installed: Vec<_> = editors::installed_by_user().collect();
        let agents: Vec<_> = crate::agents().collect();
        for project in &mut listing.projects {
            let own = project.own_opener.as_deref();
            project.opener = Opener::choose(own, &project.editor, &settings, &installed, &agents);
        }
        listing
    }

    #[tracing::instrument(level = "debug", skip_all)]
    fn search(&self) -> Searched {
        let _one = self
            .searching
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let settings = self.choices.get();
        let home = self.home.as_deref();
        let mut problems = Vec::new();
        let mut discovery = Discovery::default();
        for root in &settings.roots {
            problems.extend(discovery.below(root, home).err());
        }
        if settings.from_sessions {
            let (folders, failed) = self.transcripts.folders();
            problems.extend(failed);
            for (folder, at) in folders {
                discovery.around(&folder, at, home, &self.temporary);
            }
        }
        let places = discovery.finish();
        tracing::debug!(projects = places.len(), "found");
        let changed = self.store(&places).unwrap_or_else(|error| {
            problems.push(error);
            false
        });
        Searched { changed, problems }
    }

    #[tracing::instrument(level = "debug", skip_all)]
    fn set_pinned(&self, project: &Project, pinned: bool) -> Result<(), Error> {
        history::set_pinned(project, pinned)
    }

    #[tracing::instrument(level = "debug", skip_all, fields(folder = %folder.display()))]
    fn add(&self, folder: &Path, now: i64) -> Result<(), Error> {
        let path = self.database.as_ref().ok_or_else(notes::no_home)?;
        // Stored differently, it would lead nowhere.
        let Some(name) = folder.to_str() else {
            return Err(notes::not_saved("the name of this folder cannot be stored"));
        };
        let mut database = notes::open_to_write(path, notes::PROJECTS)?;
        database.execute(HIDDEN, []).map_err(notes::not_saved)?;
        add(&mut database, name, now).map_err(notes::not_saved)
    }

    #[tracing::instrument(level = "debug", skip_all, fields(project = %project.path.display()))]
    fn set_opener(&self, project: &Project, id: Option<&str>) -> Result<(), Error> {
        let path = self.database.as_ref().ok_or_else(notes::no_home)?;
        notes::open_to_write(path, notes::PROJECTS)?
            .execute(
                "INSERT INTO projects(path, ide) VALUES(?1, ?2) \
                 ON CONFLICT(path) DO UPDATE SET ide = excluded.ide",
                params![project.path.to_string_lossy(), id.unwrap_or_default()],
            )
            .map(drop)
            .map_err(notes::not_saved)
    }
}

fn add(database: &mut Connection, folder: &str, now: i64) -> rusqlite::Result<()> {
    let change = database.transaction()?;
    // The age of a note stays.
    change.execute(
        "INSERT INTO projects(path, updated) VALUES(?1, ?2) \
         ON CONFLICT(path) DO UPDATE SET updated = excluded.updated WHERE updated = 0",
        params![folder, now],
    )?;
    change.execute("DELETE FROM hidden WHERE path = ?1", [folder])?;
    change.commit()
}

fn replace(database: &mut Connection, places: &[(PathBuf, i64)]) -> rusqlite::Result<bool> {
    let before = found(database)?;
    if before == places {
        return Ok(false);
    }
    let change = database.transaction()?;
    change.execute("DELETE FROM found", [])?;
    for (path, at) in places {
        change.execute(
            "INSERT OR REPLACE INTO found(path, at) VALUES(?1, ?2)",
            params![path.to_string_lossy(), at],
        )?;
    }
    change.commit()?;
    let paths = |places: &[(PathBuf, i64)]| -> HashSet<PathBuf> {
        places.iter().map(|(path, _)| path.clone()).collect()
    };
    Ok(paths(&before) != paths(places))
}

type Found = Vec<(PathBuf, i64)>;

struct Stored {
    /// Projects the user told Codepick about, and their own opener. The last one comes first.
    told: Vec<(PathBuf, Option<String>)>,
    found: Found,
    hidden: HashSet<PathBuf>,
}

fn read(path: &Path) -> rusqlite::Result<Stored> {
    let database = notes::open(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    Ok(Stored {
        told: told(&database)?,
        found: found(&database)?,
        hidden: hidden(&database)?,
    })
}

/// The GTK app has a row for every project it opened, but only sets `updated` if the user
/// added or edited it.
fn told(database: &Connection) -> rusqlite::Result<Vec<(PathBuf, Option<String>)>> {
    if !database.table_exists(None, "projects")? {
        return Ok(Vec::new());
    }
    database
        .prepare(
            "SELECT path, ide FROM projects WHERE note != '' OR state != 0 OR ide != '' \
             OR updated != 0 ORDER BY updated DESC, path",
        )?
        .query_map([], |row| {
            let opener: String = row.get(1)?;
            let opener = (!opener.is_empty()).then_some(opener);
            Ok((row.get::<_, String>(0)?.into(), opener))
        })?
        .collect()
}

/// Newest first, as [`Discovery::finish`] orders them.
fn found(database: &Connection) -> rusqlite::Result<Found> {
    if !database.table_exists(None, "found")? {
        return Ok(Vec::new());
    }
    database
        .prepare("SELECT path, at FROM found ORDER BY at DESC, path")?
        .query_map([], |row| Ok((row.get::<_, String>(0)?.into(), row.get(1)?)))?
        .collect()
}

fn hidden<T: FromIterator<PathBuf>>(database: &Connection) -> rusqlite::Result<T> {
    if !database.table_exists(None, "hidden")? {
        return Ok(T::from_iter([]));
    }
    database
        .prepare("SELECT path FROM hidden ORDER BY path")?
        .query_map([], |row| Ok(row.get::<_, String>(0)?.into()))?
        .collect()
}

/// For the settings. Whatever is wrong with the file, [`ProjectCatalog::load`] tells.
pub(crate) fn hidden_projects(database: &Path) -> Vec<PathBuf> {
    if !database.exists() {
        return Vec::new();
    }
    notes::open(database, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .and_then(|database| hidden(&database))
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "hidden projects not read");
            Vec::new()
        })
}

pub(crate) fn set_hidden(database: &Path, project: &Path, is_hidden: bool) -> Result<(), Error> {
    let sql = if is_hidden {
        "INSERT OR IGNORE INTO hidden(path) VALUES(?1)"
    } else {
        "DELETE FROM hidden WHERE path = ?1"
    };
    notes::open_to_write(database, HIDDEN)?
        .execute(sql, [project.to_string_lossy()])
        .map(drop)
        .map_err(notes::not_saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use codepick_core::memo::Progress;
    use codepick_core::{Memo, Notebook, Settings};
    use std::fs;

    struct Home {
        _keep: tempfile::TempDir,
        path: PathBuf,
        catalog: ProjectCatalog,
    }

    impl Home {
        fn new() -> Self {
            let home = tempfile::Builder::new().prefix("home").tempdir().unwrap();
            let path = home.path().canonicalize().unwrap();
            let choices = Choices::default();
            choices.set(Settings {
                roots: vec![path.join("work")],
                ..Settings::default()
            });
            let transcripts = AgentTranscripts::below(&path, choices.clone());
            let catalog = ProjectCatalog {
                database: Some(path.join("projects.sqlite3")),
                home: Some(path.clone()),
                temporary: Vec::new(),
                transcripts: Arc::new(transcripts),
                choices,
                searching: Mutex::new(()),
            };
            Self {
                _keep: home,
                path,
                catalog,
            }
        }

        fn project(&self, name: &str) -> PathBuf {
            let path = self.path.join(name);
            fs::create_dir_all(path.join(".git")).unwrap();
            path
        }

        /// What is listed below `known`.
        fn listed(&self, known: &[(&Path, Section)]) -> Vec<(PathBuf, Section)> {
            let projects = known
                .iter()
                .map(|(path, section)| Project {
                    path: path.to_path_buf(),
                    name: String::new(),
                    editor: String::new(),
                    own_opener: None,
                    opener: Opener::default(),
                    kind: Kind::Folder,
                    section: *section,
                })
                .collect();
            let mut listing = Listing {
                projects,
                ..Listing::default()
            };
            self.catalog.complete(&mut listing, "zed").unwrap();
            let projects = listing.projects.into_iter();
            projects.map(|p| (p.path, p.section)).collect()
        }
    }

    #[test]
    fn a_search_is_kept_and_tells_whether_anything_changed() {
        let home = Home::new();
        let atlas = home.project("work/atlas");
        let changed = || {
            let searched = home.catalog.search();
            assert_eq!(searched.problems, []);
            searched.changed
        };
        assert!(changed());
        assert!(!changed());
        assert_eq!(home.listed(&[]), [(atlas.clone(), Section::Found)]);
        // Gone at once, even before the next search.
        fs::remove_dir_all(&atlas).unwrap();
        assert_eq!(home.listed(&[]), []);
        assert!(changed());
    }

    #[cfg(unix)]
    #[test]
    fn known_projects_are_not_found_again_even_under_a_link() {
        let home = Home::new();
        let atlas = home.project("work/atlas");
        let link = home.path.join("link");
        std::os::unix::fs::symlink(&atlas, &link).unwrap();
        home.catalog.search();
        assert_eq!(
            home.listed(&[(&link, Section::Recent)]),
            [(link.clone(), Section::Recent)]
        );
    }

    #[test]
    fn hidden_projects_stay_away_unless_pinned() {
        let home = Home::new();
        let atlas = home.project("work/atlas");
        home.catalog.search();
        let database = home.catalog.database.as_ref().unwrap();
        set_hidden(database, &atlas, true).unwrap();
        set_hidden(database, &atlas, true).unwrap();
        assert_eq!(home.listed(&[]), []);
        assert_eq!(home.listed(&[(&atlas, Section::Recent)]), []);
        assert_eq!(home.listed(&[(&atlas, Section::Pinned)]).len(), 1);
        assert_eq!(hidden_projects(database), std::slice::from_ref(&atlas));
        set_hidden(database, &atlas, false).unwrap();
        assert_eq!(home.listed(&[]), [(atlas, Section::Found)]);
    }

    #[test]
    fn a_noted_project_stays_even_if_no_editor_remembers_it() {
        let home = Home::new();
        let [atlas, signal] = ["work/atlas", "elsewhere/signal"].map(|name| home.project(name));
        home.catalog.search();
        let database = home.catalog.database.as_ref().unwrap();
        let store = notes::NoteFiles::at(&home.path);
        let note = |path: &Path, text, at| {
            let memo = Memo::new(text, Progress::Unsaid, at);
            store.set_memo(path, &memo).unwrap();
        };
        note(&signal, "ask Anna", 1);
        note(&home.path.join("gone"), "ask Anna", 1);
        let found = (atlas.clone(), Section::Found);
        assert_eq!(
            home.listed(&[]),
            [(signal.clone(), Section::Recent), found.clone()]
        );
        // Not twice.
        assert_eq!(
            home.listed(&[(&signal, Section::Pinned)]),
            [(signal.clone(), Section::Pinned), found.clone()]
        );
        // The newest note comes first.
        note(&atlas, "ask Ben", 2);
        assert_eq!(home.listed(&[])[0], (atlas.clone(), Section::Recent));
        // Without the note it is still one the user cared about, until it is hidden.
        note(&atlas, "", 3);
        assert_eq!(home.listed(&[])[0], (atlas.clone(), Section::Recent));
        for path in [&signal, &atlas] {
            set_hidden(database, path, true).unwrap();
        }
        assert_eq!(home.listed(&[]), []);
    }

    #[test]
    fn saying_nothing_about_a_found_project_leaves_it_as_it_is() {
        let home = Home::new();
        let atlas = home.project("work/atlas");
        home.catalog.search();
        let store = notes::NoteFiles::at(&home.path);
        let empty = Memo::new("", Progress::Unsaid, 5);
        store.set_memo(&atlas, &empty).unwrap();
        assert_eq!(home.listed(&[]), [(atlas, Section::Found)]);
    }

    #[test]
    fn a_folder_can_be_added_even_after_it_was_hidden() {
        let home = Home::new();
        let folder = home.path.join("no repository");
        fs::create_dir(&folder).unwrap();
        home.catalog.add(&folder, 5).unwrap();
        let expected = [(folder.clone(), Section::Recent)];
        assert_eq!(home.listed(&[]), expected);
        let database = home.catalog.database.as_ref().unwrap();
        set_hidden(database, &folder, true).unwrap();
        assert_eq!(home.listed(&[]), []);
        // A note keeps its age.
        let store = notes::NoteFiles::at(&home.path);
        let memo = Memo::new("ask Anna", Progress::Unsaid, 7);
        store.set_memo(&folder, &memo).unwrap();
        home.catalog.add(&folder, 9).unwrap();
        assert_eq!(home.listed(&[]), expected);
        assert_eq!(store.memo(&folder).unwrap(), memo);
    }

    #[test]
    fn what_the_gtk_app_merely_opened_was_not_added() {
        let home = Home::new();
        let atlas = home.project("atlas");
        let database = home.catalog.database.as_ref().unwrap();
        notes::open_to_write(database, notes::PROJECTS)
            .unwrap()
            .execute(
                "INSERT INTO projects(path, opened) VALUES(?1, 7)",
                [atlas.to_string_lossy()],
            )
            .unwrap();
        assert_eq!(home.listed(&[]), []);
        home.catalog.add(&atlas, 5).unwrap();
        assert_eq!(home.listed(&[]).len(), 1);
    }

    #[test]
    fn an_own_opener_is_kept_next_to_the_note() {
        let home = Home::new();
        let atlas = home.project("atlas");
        let store = notes::NoteFiles::at(&home.path);
        let memo = Memo::new("ask Anna", Progress::Going, 1);
        store.set_memo(&atlas, &memo).unwrap();
        let load = || {
            let mut listing = Listing::default();
            home.catalog.complete(&mut listing, "code").unwrap();
            listing.projects.pop()
        };
        let project = load().unwrap();
        assert_eq!(project.own_opener, None);
        home.catalog.set_opener(&project, Some("zed")).unwrap();
        assert_eq!(load().unwrap().own_opener.as_deref(), Some("zed"));
        assert_eq!(store.memo(&atlas).unwrap(), memo);
        // Enough to stay in the list without a note.
        let empty = Memo::new("", Progress::Unsaid, 2);
        store.set_memo(&atlas, &empty).unwrap();
        assert_eq!(load().unwrap().own_opener.as_deref(), Some("zed"));
        home.catalog.set_opener(&project, None).unwrap();
        assert_eq!(load().unwrap().own_opener, None);
    }

    #[test]
    fn a_broken_file_is_told_and_hides_nothing_known() {
        let home = Home::new();
        home.project("work/atlas");
        fs::write(home.path.join("projects.sqlite3"), "no database, but text").unwrap();
        let searched = home.catalog.search();
        assert_eq!(searched.problems[0].code(), "notes_not_saved");
        let mut listing = Listing::default();
        let error = home.catalog.complete(&mut listing, "").unwrap_err();
        assert_eq!(error.code(), "notes_unreadable");
    }
}

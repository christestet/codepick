//! What the user chose, in the table of the GTK app, so that both apps agree.

use std::collections::{HashMap, HashSet};
use std::env;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};

use codepick_core::settings::{AGENT, AGENTS_OFF, LANGUAGE, SHORTCUT, TERMINAL};
use codepick_core::{Change, Error, Options, Preferences, Settings};
use rusqlite::{OpenFlags, params};

use crate::desktop_keys::shortcut_of_desktop;
use crate::programs::locate_agent;
use crate::{autostart, catalog, discovery, editors, notes, programs, summarizer, terminals};

const TABLE: &str =
    "CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL)";

/// Variables win over what is stored, for trying something out.
const VARIABLES: [(&str, &str); 5] = [
    (LANGUAGE, "CODEPICK_LANGUAGE"),
    (SHORTCUT, "CODEPICK_SHORTCUT"),
    (AGENT, "CODEPICK_SUMMARIZER"),
    (TERMINAL, "CODEPICK_TERMINAL"),
    (AGENTS_OFF, "CODEPICK_WITHOUT"),
];

/// The current settings, shared by all who go by them.
#[derive(Clone, Default)]
pub struct Choices(Arc<RwLock<Settings>>);

impl Choices {
    pub fn get(&self) -> Settings {
        // Settings are replaced as a whole, so they are never half done.
        let settings = self.0.read().unwrap_or_else(PoisonError::into_inner);
        settings.clone()
    }

    pub(crate) fn set(&self, settings: Settings) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = settings;
    }
}

pub struct SettingsFile {
    /// `None` without a home folder.
    database: Option<PathBuf>,
    choices: Choices,
}

impl SettingsFile {
    /// Reads the settings into `choices`.
    pub fn new(choices: Choices) -> Self {
        Self::at(notes::database(), choices, |name| env::var(name).ok())
    }

    fn at(
        database: Option<PathBuf>,
        choices: Choices,
        variable: impl Fn(&str) -> Option<String>,
    ) -> Self {
        let file = Self { database, choices };
        let stored = file.stored().unwrap_or_else(|error| {
            // The window says so too, as the notes are in the same file.
            tracing::warn!(%error, "settings not read");
            HashMap::new()
        });
        file.choices.set(Settings::read(|name| {
            let own = VARIABLES.iter().find(|(setting, _)| *setting == name);
            own.and_then(|(_, name)| variable(name))
                .or_else(|| stored.get(name).cloned())
        }));
        file
    }

    fn stored(&self) -> rusqlite::Result<HashMap<String, String>> {
        let Some(path) = self.database.as_ref().filter(|path| path.exists()) else {
            return Ok(HashMap::new());
        };
        let database = notes::open(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        if !database.table_exists(None, "settings")? {
            return Ok(HashMap::new());
        }
        database
            .prepare("SELECT key, value FROM settings")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    }

    /// Those in use first. No folder comes twice, whatever its case or link.
    fn folders(&self, home: Option<&Path>) -> Vec<PathBuf> {
        let mut seen = HashSet::new();
        let used = self.choices.get().roots.into_iter();
        used.chain(home.into_iter().flat_map(discovery::suggestions))
            .filter(|path| path.is_dir())
            .filter(|path| dunce::canonicalize(path).is_ok_and(|real| seen.insert(real)))
            .collect()
    }

    fn store(&self, name: &str, value: &str) -> Result<(), Error> {
        let path = self.database.as_ref().ok_or_else(notes::no_home)?;
        notes::open_to_write(path, TABLE)?
            .execute(
                "INSERT INTO settings(key, value) VALUES(?1, ?2) \
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![name, value],
            )
            .map(drop)
            .map_err(notes::not_saved)
    }
}

impl Preferences for SettingsFile {
    fn settings(&self) -> Settings {
        self.choices.get()
    }

    fn languages(&self) -> Vec<String> {
        sys_locale::get_locales().collect()
    }

    fn options(&self) -> Options {
        let shortcut = programs::shortcut_is_possible();
        Options {
            agents: crate::agents().collect(),
            installed: crate::agents()
                .filter(|agent| locate_agent(agent).is_some())
                .collect(),
            summarizers: summarizer::able().collect(),
            editors: editors::installed().collect(),
            terminals: terminals::installed().collect(),
            shortcut,
            shortcut_of_desktop: (!shortcut).then(shortcut_of_desktop).flatten(),
            starts_at_login: autostart::is_on(),
            notices: programs::shows_notices(),
            folders: self.folders(env::home_dir().as_deref()),
            hidden: self
                .database
                .as_deref()
                .map(catalog::hidden_projects)
                .unwrap_or_default(),
        }
    }

    #[tracing::instrument(level = "debug", skip_all)]
    fn change(&self, change: &Change) -> Result<(), Error> {
        let mut settings = self.choices.get();
        if let Change::StartAtLogin(on) = change {
            return autostart::set(*on);
        }
        if let Change::Hide { project, hidden } = change {
            let database = self.database.as_ref().ok_or_else(notes::no_home)?;
            return catalog::set_hidden(database, project, *hidden);
        }
        if let Change::SearchIn { folder, on: true } = change
            && folder.to_str().is_none_or(|name| name.contains('\n'))
        {
            return Err(notes::not_saved("the name of this folder cannot be stored"));
        }
        if let Some((name, value)) = settings.apply(change) {
            self.store(name, &value)?;
            tracing::info!(name, "changed");
        }
        self.choices.set(settings);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_kept_and_reach_everyone_at_once() {
        let home = tempfile::tempdir().unwrap();
        let database = home.path().join("codepick/projects.sqlite3");
        let choices = Choices::default();
        let open =
            |choices: &Choices| SettingsFile::at(Some(database.clone()), choices.clone(), |_| None);
        let file = open(&choices);
        assert_eq!(file.settings(), Settings::default());
        file.change(&Change::Terminal(Some("kitty".into())))
            .unwrap();
        file.change(&Change::Shortcut(None)).unwrap();
        assert_eq!(choices.get().terminal.as_deref(), Some("kitty"));
        assert_eq!(open(&Choices::default()).settings(), choices.get());
    }

    #[test]
    fn variables_win_until_something_is_chosen() {
        let home = tempfile::tempdir().unwrap();
        let database = Some(home.path().join("projects.sqlite3"));
        let file = SettingsFile::at(database, Choices::default(), |name| {
            (name == "CODEPICK_SHORTCUT").then(|| "none".to_owned())
        });
        assert_eq!(file.settings().shortcut, None);
        let keys = Change::Shortcut(Some("Ctrl+Alt+P".into()));
        file.change(&keys).unwrap();
        assert_eq!(file.settings().shortcut.as_deref(), Some("Ctrl+Alt+P"));
    }

    #[test]
    fn folders_in_use_come_first_and_only_once() {
        let home = tempfile::tempdir().unwrap();
        let home = dunce::canonicalize(home.path()).unwrap();
        for name in ["own", "projects", "Work"] {
            std::fs::create_dir(home.join(name)).unwrap();
        }
        let database = Some(home.join("projects.sqlite3"));
        let file = SettingsFile::at(database, Choices::default(), |_| None);
        for name in ["own", "projects", "gone"] {
            let folder = home.join(name);
            file.change(&Change::SearchIn { folder, on: true }).unwrap();
        }
        let expected = ["own", "projects", "Work"].map(|name| home.join(name));
        assert_eq!(file.folders(Some(&home)), expected);
        let folder = "/two\nlines".into();
        let refused = file.change(&Change::SearchIn { folder, on: true });
        assert_eq!(refused.unwrap_err().code(), "notes_not_saved");
    }

    #[test]
    fn what_could_not_be_saved_does_not_count() {
        let home = tempfile::tempdir().unwrap();
        let database = home.path().join("projects.sqlite3");
        std::fs::write(&database, "no database, but some text").unwrap();
        let file = SettingsFile::at(Some(database), Choices::default(), |_| None);
        let change = Change::Agent(Some("codex".into()));
        assert_eq!(file.change(&change).unwrap_err().code(), "notes_not_saved");
        assert_eq!(file.settings(), Settings::default());
    }
}

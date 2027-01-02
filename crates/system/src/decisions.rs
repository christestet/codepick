//! What the user decided, in a database of its own: `decisions.db` next to the notes,
//! encrypted as a whole with SQLCipher. Its key is made here once and lies in the keychain of
//! the system, never in a file. Without a keychain nothing is kept.
//!
//! Not in `projects.sqlite3`, which also programs without a window open: a hook of an agent
//! must not wait for a keychain.

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use codepick_core::{Decision, DecisionLog, Error};
use rusqlite::{Connection, OpenFlags, params};

use crate::notes;

const TABLE: &str = "CREATE TABLE IF NOT EXISTS decisions(project TEXT NOT NULL, \
    agent TEXT NOT NULL, session TEXT NOT NULL, topic TEXT NOT NULL, at INTEGER NOT NULL, \
    question TEXT NOT NULL, answer TEXT NOT NULL, \
    UNIQUE(project, agent, session, question, answer))";
/// More than anyone reads at once.
const LIMIT: usize = 1000;

type Key = [u8; 32];

/// Where the key is.
trait Keychain: Send + Sync {
    fn read(&self) -> Result<Option<Key>, String>;
    fn store(&self, key: &Key) -> Result<(), String>;
}

pub struct EncryptedDecisions {
    /// `None` without a home folder.
    path: Option<PathBuf>,
    keychain: Box<dyn Keychain>,
    /// Asked for once, as the system may ask the user each time.
    key: Mutex<Option<Key>>,
}

impl EncryptedDecisions {
    pub fn new() -> Self {
        let path = notes::folder().map(|folder| folder.join("decisions.db"));
        Self::at(path, Box::new(SystemKeychain))
    }

    fn at(path: Option<PathBuf>, keychain: Box<dyn Keychain>) -> Self {
        Self {
            path,
            keychain,
            key: Mutex::new(None),
        }
    }

    /// `is_new` tells whether there is nothing yet that another key could have locked.
    fn key(&self, is_new: bool) -> Result<Key, Error> {
        let failed = |reason: String| Error::KeyUnavailable { reason };
        let mut known = self.key.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(key) = *known {
            return Ok(key);
        }
        let key = match self.keychain.read().map_err(failed)? {
            Some(key) => key,
            None if is_new => {
                let mut key = Key::default();
                getrandom::fill(&mut key).map_err(|error| failed(error.to_string()))?;
                self.keychain.store(&key).map_err(failed)?;
                tracing::info!("made a key for the decisions");
                key
            }
            None => return Err(failed("it is gone, but the decisions are there".into())),
        };
        *known = Some(key);
        Ok(key)
    }

    fn open(&self, path: &Path) -> Result<Connection, Error> {
        // An empty file is one whose first use failed.
        let is_new = path.metadata().map_or(true, |data| data.len() == 0);
        let key = self.key(is_new)?;
        notes::create_private(path).map_err(unavailable)?;
        let database = notes::open(path, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(unavailable)?;
        unlock(&database, &key).map_err(unavailable)?;
        database.execute(TABLE, []).map_err(unavailable)?;
        Ok(database)
    }
}

impl Default for EncryptedDecisions {
    fn default() -> Self {
        Self::new()
    }
}

/// A plain SQLite would ignore the key and write readable text, so it has to say that it is
/// SQLCipher.
fn unlock(database: &Connection, key: &Key) -> rusqlite::Result<()> {
    let hex = key.iter().fold(String::new(), |mut hex, byte| {
        // Writing to a string cannot fail.
        write!(hex, "{byte:02x}").ok();
        hex
    });
    database.pragma_update(None, "key", format!("x'{hex}'"))?;
    let version: String = database.query_row("PRAGMA cipher_version", [], |row| row.get(0))?;
    tracing::debug!(version, "encrypted");
    Ok(())
}

fn unavailable(reason: impl ToString) -> Error {
    Error::DecisionsUnavailable {
        reason: reason.to_string(),
    }
}

impl DecisionLog for EncryptedDecisions {
    #[tracing::instrument(level = "debug", skip_all, fields(project = %project.display()))]
    fn keep(&self, project: &Path, decisions: &[Decision]) -> Result<(), Error> {
        if decisions.is_empty() {
            return Ok(());
        }
        let path = self
            .path
            .as_ref()
            .ok_or_else(|| unavailable("no home folder"))?;
        let mut database = self.open(path)?;
        let project = project.to_string_lossy();
        let mut store = || -> rusqlite::Result<usize> {
            let all = database.transaction()?;
            let mut new = 0;
            {
                // The first time counts, as not every agent says when something was answered.
                let mut insert = all.prepare(
                    "INSERT OR IGNORE INTO decisions \
                     (project, agent, session, topic, at, question, answer) \
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                )?;
                for decision in decisions {
                    new += insert.execute(params![
                        project,
                        decision.agent,
                        decision.session,
                        decision.topic,
                        decision.at,
                        decision.question,
                        decision.answer
                    ])?;
                }
            }
            all.commit()?;
            Ok(new)
        };
        let new = store().map_err(unavailable)?;
        tracing::debug!(new, "decisions kept");
        Ok(())
    }

    #[tracing::instrument(level = "debug", skip_all, fields(project = %project.display()))]
    fn read(&self, project: &Path) -> Result<Vec<Decision>, Error> {
        // Looking does not make a key.
        let Some(path) = self.path.as_ref().filter(|path| path.exists()) else {
            return Ok(Vec::new());
        };
        let database = self.open(path)?;
        let read = || -> rusqlite::Result<Vec<Decision>> {
            database
                .prepare(
                    "SELECT agent, session, topic, at, question, answer FROM decisions \
                     WHERE project = ?1 ORDER BY at DESC, rowid DESC LIMIT ?2",
                )?
                .query_map(params![project.to_string_lossy(), LIMIT as i64], |row| {
                    Ok(Decision {
                        agent: row.get(0)?,
                        session: row.get(1)?,
                        topic: row.get(2)?,
                        at: row.get(3)?,
                        question: row.get(4)?,
                        answer: row.get(5)?,
                    })
                })?
                .collect()
        };
        read().map_err(unavailable)
    }
}

/// Keychain on macOS, Credential Manager on Windows, Secret Service on Linux.
struct SystemKeychain;

impl SystemKeychain {
    fn entry() -> keyring_core::Result<keyring_core::Entry> {
        #[cfg(target_os = "macos")]
        let store = apple_native_keyring_store::keychain::Store::new()?;
        #[cfg(windows)]
        let store = windows_native_keyring_store::Store::new()?;
        #[cfg(not(any(target_os = "macos", windows)))]
        let store = zbus_secret_service_keyring_store::Store::new()?;
        let store: std::sync::Arc<keyring_core::CredentialStore> = store;
        keyring_core::Entry::new_in_store(&store, "io.codepick.Desktop", "decisions")
    }
}

impl Keychain for SystemKeychain {
    fn read(&self) -> Result<Option<Key>, String> {
        match Self::entry().and_then(|entry| entry.get_secret()) {
            Ok(key) => {
                let key = Key::try_from(key).map_err(|_| "it has another length".to_owned())?;
                Ok(Some(key))
            }
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn store(&self, key: &Key) -> Result<(), String> {
        let stored = Self::entry().and_then(|entry| entry.set_secret(key));
        stored.map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::Arc;

    /// Never the one of the user.
    #[derive(Clone, Default)]
    struct Drawer {
        key: Arc<Mutex<Option<Key>>>,
        is_broken: bool,
    }

    impl Keychain for Drawer {
        fn read(&self) -> Result<Option<Key>, String> {
            if self.is_broken {
                return Err("no keychain".into());
            }
            Ok(*self.key.lock().unwrap())
        }

        fn store(&self, key: &Key) -> Result<(), String> {
            *self.key.lock().unwrap() = Some(*key);
            Ok(())
        }
    }

    fn log(home: &Path, drawer: &Drawer) -> EncryptedDecisions {
        let path = home.join("codepick").join("decisions.db");
        EncryptedDecisions::at(Some(path), Box::new(drawer.clone()))
    }

    fn decision(question: &str, at: i64) -> Decision {
        Decision {
            agent: "claude".into(),
            session: "s".into(),
            topic: "Storage".into(),
            at,
            question: question.into(),
            answer: "SQLite, it can be searched".into(),
        }
    }

    const P: &str = "/p";

    #[test]
    fn keeps_each_decision_once_and_by_project() {
        let (home, drawer) = (tempfile::tempdir().unwrap(), Drawer::default());
        let log = log(home.path(), &drawer);
        assert_eq!(log.read(Path::new(P)).unwrap(), []);
        assert_eq!(*drawer.key.lock().unwrap(), None);
        let (old, new) = (decision("JSON?", 1), decision("Which one?", 2));
        log.keep(Path::new(P), std::slice::from_ref(&old)).unwrap();
        // Found again, at what seems another time.
        let again = Decision {
            at: 9,
            ..old.clone()
        };
        log.keep(Path::new(P), &[again, new.clone()]).unwrap();
        log.keep(Path::new("/other"), std::slice::from_ref(&old))
            .unwrap();
        assert_eq!(log.read(Path::new(P)).unwrap(), [new, old]);
    }

    #[test]
    fn nothing_on_the_disk_can_be_read() {
        let (home, drawer) = (tempfile::tempdir().unwrap(), Drawer::default());
        let first = log(home.path(), &drawer);
        first
            .keep(Path::new(P), &[decision("Which one?", 1)])
            .unwrap();
        for entry in fs::read_dir(home.path().join("codepick")).unwrap() {
            let bytes = fs::read(entry.unwrap().path()).unwrap();
            for text in ["SQLite format", "Which one", "searched", "decisions"] {
                let found = bytes
                    .windows(text.len())
                    .any(|part| part == text.as_bytes());
                assert!(!found, "{text}");
            }
        }
        // The next start of the program has only the keychain.
        assert_eq!(
            log(home.path(), &drawer).read(Path::new(P)).unwrap().len(),
            1
        );
    }

    #[test]
    fn without_a_keychain_nothing_is_written() {
        let home = tempfile::tempdir().unwrap();
        let drawer = Drawer {
            is_broken: true,
            ..Drawer::default()
        };
        let log = log(home.path(), &drawer);
        let error = log
            .keep(Path::new(P), &[decision("Which one?", 1)])
            .unwrap_err();
        assert_eq!(error.code(), "key_unavailable");
        assert!(!home.path().join("codepick").exists());
    }

    #[test]
    fn a_lost_or_wrong_key_destroys_nothing() {
        let (home, drawer) = (tempfile::tempdir().unwrap(), Drawer::default());
        let kept = [decision("Which one?", 1)];
        log(home.path(), &drawer).keep(Path::new(P), &kept).unwrap();
        let file = home.path().join("codepick").join("decisions.db");
        let before = fs::read(&file).unwrap();

        let empty = Drawer::default();
        let error = log(home.path(), &empty).keep(Path::new(P), &kept);
        assert_eq!(error.unwrap_err().code(), "key_unavailable");
        assert_eq!(*empty.key.lock().unwrap(), None);

        let wrong = Drawer::default();
        wrong.store(&[7; 32]).unwrap();
        let error = log(home.path(), &wrong).read(Path::new(P)).unwrap_err();
        assert_eq!(error.code(), "decisions_unavailable");

        assert_eq!(fs::read(&file).unwrap(), before);
        assert_eq!(log(home.path(), &drawer).read(Path::new(P)).unwrap(), kept);
    }

    #[cfg(unix)]
    #[test]
    fn only_the_user_can_open_the_file() {
        use std::os::unix::fs::PermissionsExt;
        let (home, drawer) = (tempfile::tempdir().unwrap(), Drawer::default());
        let log = log(home.path(), &drawer);
        log.keep(Path::new(P), &[decision("Which one?", 1)])
            .unwrap();
        let file = home.path().join("codepick").join("decisions.db");
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o077, 0);
    }
}

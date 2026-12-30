//! What agents say themselves through their hooks: that they ask for permission.
//!
//! No transcript shows that, it only stops. So this is where the program `codepick hook`
//! leaves it, and [`crate::AgentTranscripts`] adds it to the sessions. A signal needs no end:
//! it no longer counts once the transcript goes on, see [`Session::asked_permission`]. That
//! matters, as agents run no hook when the user says no.
//!
//! Only the session and the time are kept, never what the agent wants to do.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use codepick_core::{Error, Session};
use rusqlite::{OpenFlags, params};
use serde_json::Value;

use crate::agents::{Signal, signal};
use crate::notes;

const TABLE: &str = "CREATE TABLE IF NOT EXISTS signals(agent TEXT NOT NULL, \
    session TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(agent, session))";
/// Nobody waits that long, so older ones are only in the way.
const KEPT: i64 = 14 * 86_400;

pub struct Signals {
    /// `None` without a home folder.
    database: Option<PathBuf>,
}

impl Signals {
    pub fn new() -> Self {
        Self {
            database: notes::database(),
        }
    }

    pub(crate) fn at(database: Option<PathBuf>) -> Self {
        Self { database }
    }

    /// Takes what a hook of this agent was given. `true` if the agent now asks the user;
    /// most of what hooks tell is of no interest here.
    pub fn take(&self, agent: &str, said: &Value, now: i64) -> Result<bool, Error> {
        let Some(signal) = signal(agent, said) else {
            return Ok(false);
        };
        let path = self.database.as_ref().ok_or_else(notes::no_home)?;
        let database = notes::open_to_write(path, TABLE)?;
        let asks = matches!(signal, Signal::Asks(_));
        match signal {
            Signal::Asks(session) => database
                .execute(
                    "INSERT INTO signals(agent, session, at) VALUES(?1, ?2, ?3) \
                     ON CONFLICT(agent, session) DO UPDATE SET at = excluded.at",
                    params![agent, session, now],
                )
                .and_then(|_| database.execute("DELETE FROM signals WHERE at < ?1", [now - KEPT])),
            Signal::Settled(session) => database.execute(
                "DELETE FROM signals WHERE agent = ?1 AND session = ?2",
                params![agent, session],
            ),
        }
        .map_err(notes::not_saved)?;
        Ok(asks)
    }

    /// Adds to these sessions what their agents said.
    pub(crate) fn mark<'a>(&self, sessions: impl Iterator<Item = &'a mut Session>) {
        let Some(path) = self.database.as_ref().filter(|path| path.exists()) else {
            return;
        };
        let signals = read(path).unwrap_or_else(|error| {
            // The notes are in the same file, and whoever reads them tells the user.
            tracing::warn!(%error, "signals not read");
            HashMap::new()
        });
        if signals.is_empty() {
            return;
        }
        for session in sessions {
            let key = (session.agent.id.to_owned(), session.id.clone());
            if let Some(at) = signals.get(&key) {
                session.asked_permission(*at);
            }
        }
    }
}

impl Default for Signals {
    fn default() -> Self {
        Self::new()
    }
}

fn read(path: &Path) -> rusqlite::Result<HashMap<(String, String), i64>> {
    let database = notes::open(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    if !database.table_exists(None, "signals")? {
        return Ok(HashMap::new());
    }
    database
        .prepare("SELECT agent, session, at FROM signals")?
        .query_map([], |row| Ok(((row.get(0)?, row.get(1)?), row.get(2)?)))?
        .collect()
}

//! The coding agents and their sessions.
//!
//! **Adding an agent** is one file in this folder with an [`Adapter`], and its line in
//! [`ADAPTERS`]. Nothing else in Codepick names an agent. The adapter brings a sample
//! conversation in the agent's own format, and the tests put every adapter through the same
//! contract with it.
//!
//! **Formats change**, as none of them is a promised interface. A reader is therefore
//! tolerant, it takes what it knows and skips the rest, but it keeps a [`Tally`]: if a part
//! of the conversation (say, the answers) is there and none of it was understood, that is
//! reported as [`Error::SessionsUnreadable`] with the version of the agent that wrote it.
//! When a format changed, read the new one next to the old one, as old files stay around.

mod claude;
mod codex;
mod freehand;
mod opencode;
mod records;

use std::cmp::Reverse;
use std::env;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::Value;

use crate::{Choices, Signals, notes};
use codepick_core::{Agent, Error, History, Latest, Session, Transcripts};

use records::{Tally, text};

static ADAPTERS: &[&Adapter] = &[
    &claude::ADAPTER,
    &codex::ADAPTER,
    &opencode::ADAPTER,
    &freehand::ADAPTER,
];

/// Everything Codepick knows about one agent.
struct Adapter {
    agent: Agent,
    /// The variable that moves its data, and where they are below the home folder else.
    variable: &'static str,
    below_home: &'static str,
    /// Arguments to answer one request from standard input: without tools, project files,
    /// settings of the user or a trace in its sessions. `None` if it cannot do all of that.
    summarize: Option<&'static [&'static str]>,
    /// What it tells its hooks, if that is of interest. `None` if it never asks for
    /// permission.
    signal: Option<fn(&Value) -> Option<Signal>>,
    /// Its sessions inside of that. If this does not exist, the agent was never used.
    store: &'static str,
    /// Opens the store for one run.
    open: fn(Store) -> Result<Box<dyn Reader>, Failure>,
    /// Writes [`tests::CONVERSATION`] into a store the way the agent does.
    #[cfg(test)]
    sample: fn(&Path, &tests::Conversation),
}

/// What an agent said through a hook, and in which session.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Signal {
    /// It needs permission to go on.
    Asks(String),
    /// Whatever it asked, it does not wait any more.
    Settled(String),
}

struct Store {
    path: PathBuf,
    home: Option<PathBuf>,
}

trait Reader {
    /// The newest sessions held in `folder` or below, newest first. One that cannot be read
    /// adds a problem and does not hide the others.
    fn read(&mut self, wanted: Wanted, problems: &mut Vec<Failure>) -> Vec<Session>;
    /// Where the agent has worked, and when it last did.
    fn folders(&mut self, problems: &mut Vec<Failure>) -> Vec<(PathBuf, i64)>;
}

#[derive(Clone, Copy)]
struct Wanted<'a> {
    folder: &'a Path,
    limit: usize,
    depth: Depth,
}

/// How much of a transcript is read: its end is enough for the latest exchange.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Depth {
    End,
    Whole,
}

/// What went wrong, and where.
#[derive(Debug)]
struct Failure {
    path: PathBuf,
    reason: String,
}

impl Failure {
    fn new(path: &Path, reason: impl ToString) -> Self {
        Self {
            path: path.to_owned(),
            reason: reason.to_string(),
        }
    }
}

/// The agents Codepick knows, installed or not.
pub fn agents() -> impl Iterator<Item = &'static Agent> {
    ADAPTERS.iter().map(|adapter| &adapter.agent)
}

/// How to have this agent answer one request.
pub(crate) fn summarize_arguments(agent: &Agent) -> Option<&'static [&'static str]> {
    let adapter = ADAPTERS.iter().find(|adapter| adapter.agent == *agent)?;
    adapter.summarize
}

/// What this agent told a hook, `None` also for an agent nobody knows.
pub(crate) fn signal(agent: &str, said: &Value) -> Option<Signal> {
    let adapter = ADAPTERS.iter().find(|adapter| adapter.agent.id == agent)?;
    (adapter.signal?)(said)
}

/// The form of Claude Code, which others took over.
fn common_signal(said: &Value) -> Option<Signal> {
    let session = Some(text(said, "/session_id")).filter(|id| !id.is_empty())?;
    match text(said, "/hook_event_name") {
        // The transcript of the session says nothing about when an agent below it goes on.
        "PermissionRequest" if text(said, "/agent_id").is_empty() => {
            Some(Signal::Asks(session.to_owned()))
        }
        "UserPromptSubmit" | "Stop" | "SessionEnd" => Some(Signal::Settled(session.to_owned())),
        _ => None,
    }
}

/// Reads the sessions of all known agents.
pub struct AgentTranscripts {
    home: Option<PathBuf>,
    stores: Vec<(&'static Adapter, PathBuf)>,
    choices: Choices,
    signals: Signals,
}

impl AgentTranscripts {
    /// The places the agents themselves use.
    pub fn new(choices: Choices) -> Self {
        Self::at(env::home_dir(), notes::database(), choices, |adapter| {
            env::var_os(adapter.variable).map(PathBuf::from)
        })
    }

    /// `own` tells where an agent was moved to.
    fn at(
        home: Option<PathBuf>,
        database: Option<PathBuf>,
        choices: Choices,
        own: impl Fn(&Adapter) -> Option<PathBuf>,
    ) -> Self {
        let stores = ADAPTERS.iter().filter_map(|adapter| {
            let base = own(adapter)
                .filter(|path| path.is_absolute())
                .or_else(|| Some(home.as_ref()?.join(adapter.below_home)))?;
            Some((*adapter, base.join(adapter.store)))
        });
        Self {
            stores: stores.collect(),
            home,
            choices,
            signals: Signals::at(database),
        }
    }

    /// Without anything the user has set up otherwise.
    #[cfg(test)]
    pub(crate) fn below(home: &Path, choices: Choices) -> Self {
        Self::at(
            Some(home.to_owned()),
            Some(home.join("projects.sqlite3")),
            choices,
            |_| None,
        )
    }

    /// Where agents have worked, and when. A folder may come more than once.
    #[tracing::instrument(level = "debug", skip_all)]
    pub(crate) fn folders(&self) -> (Vec<(PathBuf, i64)>, Vec<Error>) {
        let mut folders = Vec::new();
        let problems = self.each(|reader, problems| folders.extend(reader.folders(problems)));
        folders.retain(|(folder, _): &(PathBuf, i64)| folder.is_absolute());
        (folders, problems)
    }

    /// Runs `work` for every agent that was ever used here, unless the user left it out.
    fn each(&self, mut work: impl FnMut(&mut dyn Reader, &mut Vec<Failure>)) -> Vec<Error> {
        let settings = self.choices.get();
        let used = self
            .stores
            .iter()
            .filter(|(adapter, path)| settings.uses(&adapter.agent) && path.exists());
        used.filter_map(|(adapter, path)| {
            let start = Instant::now();
            let mut failures = Vec::new();
            let store = Store {
                path: path.clone(),
                home: self.home.clone(),
            };
            match (adapter.open)(store) {
                Ok(mut reader) => work(&mut *reader, &mut failures),
                Err(failure) => failures.push(failure),
            }
            let ms = start.elapsed().as_millis() as u64;
            let agent = adapter.agent.id;
            tracing::debug!(agent, ms, failures = failures.len(), "sessions read");
            report(&adapter.agent, failures)
        })
        .collect()
    }
}

/// One problem for each agent, as many failures usually have one cause. All are in the log.
fn report(agent: &'static Agent, failures: Vec<Failure>) -> Option<Error> {
    for Failure { path, reason } in &failures {
        tracing::warn!(agent = agent.id, path = %path.display(), reason, "session not read");
    }
    let more = failures.len().saturating_sub(1);
    let Failure { path, mut reason } = failures.into_iter().next()?;
    if more > 0 {
        reason += &format!(" (and {more} more)");
    }
    Some(Error::SessionsUnreadable {
        agent: agent.name,
        path,
        reason,
    })
}

impl Transcripts for AgentTranscripts {
    #[tracing::instrument(level = "debug", skip_all, fields(folders = folders.len()))]
    fn latest(&self, folders: &[PathBuf]) -> Latest {
        let mut latest = Latest::default();
        let sessions = &mut latest.sessions;
        latest.problems = self.each(|reader, problems| {
            for folder in folders {
                let wanted = Wanted {
                    folder,
                    limit: 1,
                    depth: Depth::End,
                };
                for session in reader.read(wanted, problems) {
                    let known = sessions.get(folder);
                    if known.is_none_or(|known: &Session| known.at < session.at) {
                        sessions.insert(folder.clone(), session);
                    }
                }
            }
        });
        self.signals.mark(latest.sessions.values_mut());
        latest
    }

    #[tracing::instrument(level = "debug", skip_all, fields(folder = %folder.display()))]
    fn history(&self, folder: &Path, limit: usize) -> History {
        let mut sessions = Vec::new();
        let wanted = Wanted {
            folder,
            limit,
            depth: Depth::Whole,
        };
        let problems = self.each(|reader, problems| sessions.extend(reader.read(wanted, problems)));
        sessions.sort_by_key(|session: &Session| Reverse(session.at));
        sessions.truncate(limit);
        self.signals.mark(sessions.iter_mut());
        History { sessions, problems }
    }
}

#[cfg(test)]
mod tests;

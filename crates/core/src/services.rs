//! All ports together, and what several of them know about a project between them.

use std::cmp::Reverse;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use tracing::Span;

use crate::{
    Briefing, Catalog, Decision, DecisionLog, EditorHistory, Error, Facts, Inspector, Launcher,
    Notebook, Preferences, Project, ProjectState, Session, Summarizer, Transcripts, briefing,
};

/// Projects looked at in parallel; each one starts a few Git processes.
const INSPECTIONS: usize = 4;

/// Sessions read for the decisions of one project.
const SESSIONS: usize = 20;

/// What the user was asked in one project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decisions {
    /// Sessions that wait for an answer and say to what, newest first.
    pub open: Vec<Session>,
    /// Newest first.
    pub made: Vec<Decision>,
}

/// The way to everything outside the program. Tests put in fakes.
#[derive(Clone)]
pub struct Services {
    pub catalog: Arc<dyn Catalog>,
    pub inspector: Arc<dyn Inspector>,
    pub launcher: Arc<dyn Launcher>,
    pub transcripts: Arc<dyn Transcripts>,
    pub notebook: Arc<dyn Notebook>,
    pub summarizer: Arc<dyn Summarizer>,
    pub preferences: Arc<dyn Preferences>,
    /// Where the user left off, from the editor's storage or Git.
    pub history: Arc<dyn EditorHistory>,
    pub decisions: Arc<dyn DecisionLog>,
}

impl Services {
    /// What is known about every listed project right now, and what could not be read. Does
    /// not look for new projects: that is [`Catalog::search`], which takes longer.
    pub fn facts(&self) -> (Vec<Facts>, Vec<Error>) {
        let listing = self.catalog.load();
        let mut problems = listing.problems;
        let paths: Vec<_> = listing.projects.iter().map(|p| p.path.clone()).collect();
        let folders: Vec<PathBuf> = listing.projects.iter().map(|p| p.folder().into()).collect();
        let mut notes = self.notebook.read(&paths);
        let latest = self.transcripts.latest(&folders);
        problems.extend(notes.problems);
        problems.extend(latest.problems);
        let projects = listing.projects.into_iter().map(|project| {
            let note = notes.notes.remove(&project.path).unwrap_or_default();
            (project, note)
        });
        let projects: Vec<_> = projects.collect();
        let jobs = projects
            .iter()
            .map(|(p, note)| (p, note.understood.as_deref()));
        let states = self.inspect_all(&jobs.collect::<Vec<_>>());
        let facts = projects
            .into_iter()
            .zip(states)
            .map(|((project, note), state)| {
                let state = state.unwrap_or_else(|error| {
                    problems.push(error);
                    None
                });
                Facts {
                    session: latest.sessions.get(project.folder()).cloned(),
                    project,
                    state,
                    summary: note.summary,
                    memo: note.memo,
                }
            });
        (facts.collect(), problems)
    }

    /// Keeps what was decided in these sessions, unless the user does not want that.
    pub fn keep_decisions(&self, facts: &[Facts]) -> Result<(), Error> {
        if !self.preferences.settings().keep_decisions {
            return Ok(());
        }
        for fact in facts {
            if let Some(session) = fact.session.as_ref().filter(|s| !s.decisions.is_empty()) {
                self.decisions
                    .keep(&fact.project.path, &session.decisions)?;
            }
        }
        Ok(())
    }

    /// What was decided in this project and what is open, and what could not be read. Without
    /// a place to keep them, those in the sessions that are still there.
    pub fn decisions(&self, project: &Project, now: i64) -> (Decisions, Vec<Error>) {
        let history = self.transcripts.history(project.folder(), SESSIONS);
        let mut problems = history.problems;
        let sessions = history.sessions;
        let mut made: Vec<_> = sessions.iter().flat_map(|s| s.decisions.clone()).collect();
        let settings = self.preferences.settings();
        if settings.keep_decisions {
            let kept = self.decisions.keep(&project.path, &made);
            match kept.and_then(|()| self.decisions.read(&project.path)) {
                Ok(kept) => made = kept,
                Err(error) => problems.push(error),
            }
        }
        // An agent the user left out stays out, also with what it asked before.
        made.retain(|decision| !settings.agents_off.contains(&decision.agent));
        made.sort_by_key(|decision| Reverse(decision.at));
        let open = sessions.into_iter();
        let open = open.filter(|session| session.asking.is_some() && session.waits(now));
        let open = open.collect();
        (Decisions { open, made }, problems)
    }

    /// In the same order.
    fn inspect_all(
        &self,
        jobs: &[(&Project, Option<&str>)],
    ) -> Vec<Result<Option<ProjectState>, Error>> {
        let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
        let span = Span::current();
        let work = || {
            while let Some((index, (project, understood))) = {
                let index = next.fetch_add(1, Ordering::Relaxed);
                jobs.get(index).map(|job| (index, job))
            } {
                let state = span.in_scope(|| self.inspector.inspect(project, *understood));
                let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
                done.push((index, state));
            }
        };
        thread::scope(|scope| {
            for _ in 0..INSPECTIONS.min(jobs.len()) {
                scope.spawn(work);
            }
        });
        let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
        done.sort_by_key(|(index, _)| *index);
        done.into_iter().map(|(_, state)| state).collect()
    }

    /// Everything known about one project, and what could not be read.
    pub fn briefing(&self, project: &Project) -> (Briefing, Vec<Error>) {
        let mut notes = self.notebook.read(std::slice::from_ref(&project.path));
        let note = notes.notes.remove(&project.path).unwrap_or_default();
        let history = self
            .transcripts
            .history(project.folder(), briefing::SESSIONS);
        let mut problems = notes.problems;
        problems.extend(history.problems);
        let inspected = self.inspector.inspect(project, note.understood.as_deref());
        let state = inspected.unwrap_or_else(|error| {
            problems.push(error);
            None
        });
        let briefing = Briefing {
            path: project.path.clone(),
            name: project.name.clone(),
            state,
            sessions: history.sessions,
            summary: note.summary,
            // What the editor's storage or Git remembers; a failure says nothing.
            continuation: self.history.context(project, &project.editor),
        };
        (briefing, problems)
    }
}

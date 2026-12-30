//! All ports together, and what several of them know about a project between them.

use std::path::PathBuf;
use std::sync::Arc;

use crate::{
    Briefing, Catalog, EditorHistory, Error, Facts, Inspector, Launcher, Notebook, Preferences,
    Project, Summarizer, Transcripts, briefing,
};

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
            let inspected = self.inspector.inspect(&project, note.understood.as_deref());
            let state = inspected.unwrap_or_else(|error| {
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
        (projects.collect(), problems)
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

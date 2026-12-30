use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use codepick_core::{Agent, Editor, Error, Launcher, OpenIn, Project, Session};

use crate::Choices;
use crate::programs::{is_program, locate_command, start};
use crate::terminals;

/// Starts editors, and agents in a terminal.
pub struct ProgramLauncher {
    choices: Choices,
}

impl ProgramLauncher {
    pub fn new(choices: Choices) -> Self {
        Self { choices }
    }
}

impl Launcher for ProgramLauncher {
    #[tracing::instrument(level = "debug", skip_all, fields(editor = project.editor().id))]
    fn open(&self, project: &Project, how: OpenIn) -> Result<(), Error> {
        let editor = project.editor();
        let program = locate(editor).ok_or(Error::EditorMissing { name: editor.name })?;
        start(
            Command::new(program)
                .args(arguments(editor, how))
                .arg(&project.path)
                .current_dir(project.folder()),
            editor.name,
        )
    }

    #[tracing::instrument(level = "debug", skip_all, fields(agent = agent.id))]
    fn start(&self, project: &Project, agent: &'static Agent) -> Result<(), Error> {
        let wanted = self.choices.get().terminal;
        terminals::run(project.folder(), agent, &[], wanted.as_deref())
    }

    #[tracing::instrument(level = "debug", skip_all, fields(agent = session.agent.id))]
    fn resume(&self, project: &Project, session: &Session) -> Result<(), Error> {
        let wanted = self.choices.get().terminal;
        terminals::resume(project.folder(), session, wanted.as_deref())
    }
}

fn arguments(editor: &Editor, how: OpenIn) -> &'static [&'static str] {
    match how {
        OpenIn::SameWindow => editor.reuse_window,
        OpenIn::NewWindow => editor.new_window,
    }
}

pub fn locate(editor: &Editor) -> Option<PathBuf> {
    locate_command(editor.id).or_else(|| in_bundle(editor, env::home_dir().as_deref()))
}

fn in_bundle(editor: &Editor, home: Option<&Path>) -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    [
        Some(PathBuf::from("/Applications")),
        home.map(|home| home.join("Applications")),
    ]
    .into_iter()
    .flatten()
    .map(|folder| folder.join(editor.bundle).join(editor.bundle_command))
    .find(|file| is_program(file))
}

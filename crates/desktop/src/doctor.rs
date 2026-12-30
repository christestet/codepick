//! `codepick-desktop --doctor`: runs the real services once, without a window, and says
//! what each one found. For bug reports, and for tests from end to end.

use std::fmt::Write;
use std::time::Instant;

use codepick_core::editor::EDITORS;
use codepick_core::{Latest, Project};

use crate::logging;
use crate::store::{Services, unix_now};
use crate::trace::{Failure, Operation};

pub struct Report {
    pub text: String,
    pub healthy: bool,
}

pub fn examine(services: &Services) -> Report {
    let operation = Operation::start("doctor");
    let mut report = Report {
        text: format!(
            "Codepick {} on {} {}\n",
            env!("CODEPICK_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
        healthy: true,
    };
    let log =
        logging::folder().map_or_else(|| "none".to_owned(), |path| path.display().to_string());
    report.line(format_args!("log       {log}"));
    for editor in EDITORS {
        if let Some(path) = codepick_system::locate(editor) {
            report.line(format_args!(
                "editor    {}: {}",
                editor.name,
                path.display()
            ));
        }
    }
    for agent in codepick_system::agents() {
        let place = codepick_system::locate_agent(agent);
        let place = place.map_or_else(|| "not installed".into(), |path| path.display().to_string());
        report.line(format_args!("agent     {}: {place}", agent.name));
    }
    let terminal = codepick_system::terminal();
    let terminal = terminal.map_or_else(
        || "none".into(),
        |(name, path)| format!("{name}: {}", path.display()),
    );
    report.line(format_args!("terminal  {terminal}"));

    let start = Instant::now();
    let listing = operation.run(|| services.catalog.load());
    report.line(format_args!(
        "projects  {} in {} ms",
        listing.projects.len(),
        start.elapsed().as_millis()
    ));
    for problem in listing.problems {
        report.problem(operation.failed(problem));
    }
    for project in &listing.projects {
        report.project(project, services, &operation);
    }
    report.sessions(&listing.projects, services, &operation);
    let healthy = report.healthy;
    report.line(format_args!(
        "{}",
        if healthy { "healthy" } else { "problems found" }
    ));
    // Every problem was logged above.
    operation.finish(Ok(())).ok();
    report
}

impl Report {
    fn line(&mut self, text: std::fmt::Arguments) {
        // Writing to a string cannot fail.
        writeln!(self.text, "{text}").ok();
    }

    fn problem(&mut self, failure: Failure) {
        self.healthy = false;
        self.line(format_args!(
            "problem   [{}] {} (#{})",
            failure.error.code(),
            failure.error,
            failure.operation
        ));
    }

    /// Whose session is the newest where, without what it is about.
    fn sessions(&mut self, projects: &[Project], services: &Services, operation: &Operation) {
        let mut folders: Vec<_> = projects.iter().map(|p| p.folder().to_owned()).collect();
        folders.dedup();
        let start = Instant::now();
        let Latest { sessions, problems } = operation.run(|| services.transcripts.latest(&folders));
        self.line(format_args!(
            "sessions  in {} projects, read in {} ms",
            sessions.len(),
            start.elapsed().as_millis()
        ));
        let now = unix_now();
        for folder in &folders {
            if let Some(session) = sessions.get(folder) {
                let (path, agent) = (folder.display(), session.agent.name);
                let waits = if session.waits(now) { ", waits" } else { "" };
                self.line(format_args!("session   {path}: {agent}{waits}"));
            }
        }
        for problem in problems {
            self.problem(operation.failed(problem));
        }
    }

    fn project(&mut self, project: &Project, services: &Services, operation: &Operation) {
        let start = Instant::now();
        let result = operation.run(|| services.inspector.inspect(project));
        let ms = start.elapsed().as_millis();
        let path = project.path.display();
        match result {
            Ok(Some(state)) => {
                self.line(format_args!(
                    "state     {path}: {:?} in {ms} ms",
                    state.level
                ));
            }
            Ok(None) => self.line(format_args!("state     {path}: no repository")),
            Err(error) => {
                self.line(format_args!("state     {path}: unreadable"));
                self.problem(operation.failed_on(&project.path, error));
            }
        }
    }
}

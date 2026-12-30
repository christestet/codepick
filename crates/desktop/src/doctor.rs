//! `codepick-desktop --doctor`: runs the real services once, without a window, and says
//! what each one found. For bug reports, and for tests from end to end.

use std::fmt::Write;
use std::time::Instant;

use codepick_core::Project;
use codepick_core::editor::EDITORS;

use crate::logging;
use crate::store::Services;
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

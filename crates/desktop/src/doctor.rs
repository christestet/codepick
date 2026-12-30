//! `codepick-desktop --doctor`: runs the real services once, without a window, and says
//! what each one found. For bug reports, and for tests from end to end.

use std::fmt::Write;
use std::time::Instant;

use codepick_core::editor::EDITORS;
use codepick_core::git::Commit;
use codepick_core::{
    Briefing, Continuation, Error, Latest, Project, ProjectState, Section, Services,
};

use crate::logging;
use crate::store::unix_now;
use crate::trace::{Failure, Operation};
use crate::wording;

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
        if let Some(path) = codepick_system::place_of_editor(editor) {
            report.line(format_args!(
                "editor    {}: {}",
                editor.name,
                path.display()
            ));
        }
    }
    let opener = services.preferences.settings().opener;
    let opener = opener
        .as_deref()
        .unwrap_or("the editor a project was last seen in, else the first one, else it asks");
    report.line(format_args!("enter     {opener}"));
    for agent in codepick_system::agents() {
        let place = codepick_system::locate_agent(agent);
        let place = place.map_or_else(|| "not installed".into(), |path| path.display().to_string());
        report.line(format_args!("agent     {}: {place}", agent.name));
    }
    let settings = services.preferences.settings();
    let options = services.preferences.options();
    let terminal = codepick_system::terminal(settings.terminal.as_deref());
    let terminal = terminal.map_or_else(
        || "none".into(),
        |(name, path)| format!("{name}: {}", path.display()),
    );
    report.line(format_args!("terminal  {terminal}"));

    let keys = match settings.shortcut {
        None => "off".to_owned(),
        Some(keys) if options.shortcut => keys,
        Some(_) => "left to the desktop: bind a key to this program there".to_owned(),
    };
    report.line(format_args!("shortcut  {keys}"));
    let running = codepick_system::is_running();
    let running = if running { "yes" } else { "no" };
    report.line(format_args!("running   {running}"));
    let login = if options.starts_at_login { "yes" } else { "no" };
    report.line(format_args!("at login  {login}"));
    let icon = if settings.icon { "on" } else { "off" };
    report.line(format_args!("icon      {icon}"));
    let notices = match (settings.notify, options.notices) {
        (false, _) => "off",
        (true, true) => "on",
        (true, false) => "not shown by macOS, as this is no app: make app",
    };
    report.line(format_args!("notices   {notices}"));
    if !settings.agents_off.is_empty() {
        report.line(format_args!("left out  {}", settings.agents_off.join(", ")));
    }

    let summarizer = services.summarizer.agent();
    let summarizer = summarizer.map_or("none", |agent| agent.name);
    let renewed = if settings.renew_summaries {
        ", also by itself"
    } else {
        ", only when asked"
    };
    report.line(format_args!("summaries {summarizer}{renewed}"));

    let start = Instant::now();
    let searched = operation.run(|| services.catalog.search());
    report.line(format_args!(
        "search    in {} folders{}, {} ms",
        settings.roots.len(),
        if settings.from_sessions {
            " and where agents worked"
        } else {
            ""
        },
        start.elapsed().as_millis()
    ));
    for problem in searched.problems {
        report.problem(operation.failed(problem));
    }

    let start = Instant::now();
    let listing = operation.run(|| services.catalog.load());
    report.line(format_args!(
        "projects  {} in {} ms",
        listing.projects.len(),
        start.elapsed().as_millis()
    ));
    let found = listing.projects.iter();
    let found = found.filter(|p| p.section == Section::Found).count();
    report.line(format_args!("found     {found} of them"));
    for problem in listing.problems {
        report.problem(operation.failed(problem));
    }
    let paths: Vec<_> = listing.projects.iter().map(|p| p.path.clone()).collect();
    let notes = operation.run(|| services.notebook.read(&paths));
    for problem in notes.problems {
        report.problem(operation.failed(problem));
    }
    for project in &listing.projects {
        let note = notes.notes.get(&project.path);
        let understood = note.and_then(|note| note.understood.as_deref());
        report.project(project, understood, services, &operation);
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

/// `codepick-desktop --try-summary`: has an agent summarize an invented project. Tells
/// whether its command still works, for example after an update of the agent.
pub fn try_summary(services: &Services) -> Report {
    let operation = Operation::start("try summary");
    let commit = Commit {
        subject: "feat: read the humidity sensor".to_owned(),
        why: "Rain was only noticed after an hour.".to_owned(),
        by_agent: true,
        added: 40,
        ..Commit::default()
    };
    let briefing = Briefing {
        path: "/invented/weather-station".into(),
        name: "weather-station".to_owned(),
        state: Some(ProjectState {
            branch: "main".to_owned(),
            recent: vec![commit],
            ..ProjectState::default()
        }),
        sessions: Vec::new(),
        summary: None,
        continuation: Continuation::default(),
    };
    let mut report = Report {
        text: String::new(),
        healthy: true,
    };
    let start = Instant::now();
    let summary = operation.run(|| {
        let agent = services
            .summarizer
            .agent()
            .ok_or(Error::SummarizerMissing)?;
        report.line(format_args!("agent     {}", agent.name));
        let request = briefing.request(wording::texts().for_agents);
        let answer = services.summarizer.ask(agent, &request)?;
        briefing.summarized(&answer, agent, unix_now())
    });
    match operation.finish(summary) {
        Ok(summary) => report.line(format_args!(
            "summary   in {} ms, next step: {}",
            start.elapsed().as_millis(),
            summary.text.next
        )),
        Err(failure) => report.problem(failure),
    }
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

    fn project(
        &mut self,
        project: &Project,
        understood: Option<&str>,
        services: &Services,
        operation: &Operation,
    ) {
        let start = Instant::now();
        let result = operation.run(|| services.inspector.inspect(project, understood));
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

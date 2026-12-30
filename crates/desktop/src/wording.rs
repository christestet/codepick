//! Every sentence the window shows. The core returns facts, here they become text; a
//! translation will hook in here and nowhere else.

use std::path::Path;

use codepick_core::{About, Agent, Error, Kind, Notice, ProjectState, Section, Session, Summary};

use crate::trace::Failure;

pub const SEARCH_PLACEHOLDER: &str = "Search project, task or state …";
pub const SEARCH_LABEL: &str = "Search projects or paths";
pub const PROJECTS: &str = "Projects";
pub const OPEN: &str = "Open";
pub const OPEN_IN_NEW_WINDOW: &str = "Open in new window";
pub const PIN: &str = "Pin";
pub const UNPIN: &str = "Unpin";
pub const REVEAL: &str = if cfg!(target_os = "macos") {
    "Show in Finder"
} else {
    "Show in file manager"
};
pub const COPY_PATH: &str = "Copy path";
pub const ACTIONS: &str = "Actions";
pub const CLOSE: &str = "Close";
pub const BACK: &str = "Back";
pub const SETTINGS: &str = "Settings";
pub const GENERAL: &str = "General";
pub const SHORTCUT: &str = "Shortcut everywhere";
pub const SHORTCUT_HINT: &str = "Calls Codepick from any program";
pub const SHORTCUT_OF_DESKTOP: &str =
    "Wayland leaves this to the desktop: bind a key to codepick-desktop there";
pub const CHANGE_KEYS: &str = "Other shortcut";
pub const PRESS_KEYS: &str = "Press the new keys, or Esc …";
pub const START_AT_LOGIN: &str = "Start at login";
pub const START_AT_LOGIN_HINT: &str = "In the background, without a window";
pub const ICON: &str = if cfg!(target_os = "macos") {
    "Icon in the menu bar"
} else {
    "Icon in the panel"
};
pub const ICON_HINT: &str = "Opens Codepick, or ends it";
pub const NOTICES: &str = "Notifications";
pub const NOTIFY: &str = "Tell me what is new";
pub const NOTIFY_HINT: &str = "Also while no window is open";
pub const NOTIFY_NEEDS_APP: &str = "macOS wants Codepick.app for this";
pub const NOTIFY_WAITING: &str = "An agent is waiting";
pub const NOTIFY_WAITING_HINT: &str = "For more than ten minutes";
pub const NOTIFY_REVIEW: &str = "Agents changed much";
pub const NOTIFY_REVIEW_HINT: &str = "At most once a day for a project";
pub const NOTIFY_SUMMARY: &str = "A summary is ready";
pub const NOTIFY_SUMMARY_HINT: &str = "Unless you have seen it already";
pub const RENEW_SUMMARIES: &str = "Summarize by itself";
pub const HELLO: &str = "Codepick keeps an eye on your agents";
pub const HELLO_HINT: &str =
    "It tells you here when one is waiting for you. The settings turn this off.";
pub const SHOW_SESSION: &str = "Show session";
pub const OPEN_BRIEFING: &str = "Open briefing";
pub const TRAY_OPEN: &str = "Search projects …";
pub const TRAY_SETTINGS: &str = "Settings …";
pub const FIND_PROJECTS: &str = "Find projects";
pub const FROM_SESSIONS: &str = "Where agents worked";
pub const FROM_SESSIONS_HINT: &str = "Git projects, from their sessions";
pub const OTHER_FOLDER: &str = "Another folder";
pub const OTHER_FOLDER_HINT: &str = "Searched three levels deep";
pub const CHOOSE_FOLDER: &str = "Choose …";
pub const SEARCH_HERE: &str = "Search here";
pub const FOLDER_MISSING: &str = "Not there at the moment";
pub const HIDE: &str = "Hide from the list";
pub const HIDDEN: &str = "Hidden. The settings bring it back.";
pub const UNPIN_FIRST: &str = "Unpin it first";
pub const HIDDEN_PROJECTS: &str = "Hidden projects";
pub const SHOW_AGAIN: &str = "Show again";
pub const NO_FOLDER_DIALOG: &str = "The desktop cannot show a dialog for folders";
pub const AGENTS: &str = "Coding agents";
pub const PREFERRED_AGENT: &str = "Preferred agent";
pub const NEW_SESSION: &str = "New session";
pub const CHOOSE_AGENT: &str = "New session with …";
pub const NO_AGENT: &str = "No coding agent found, see the settings";
pub const TERMINAL: &str = "Terminal";
pub const TERMINAL_HINT: &str = "In which agents run";
pub const AGENTS_USED: &str = "Show sessions of";
pub const AUTOMATIC: &str = "Automatic";
pub const ON: &str = "On";
pub const OFF: &str = "Off";
pub const QUIT: &str = "Quit Codepick";
pub const SESSIONS: &str = "Agent sessions";
pub const BRIEFING: &str = "Briefing";
pub const SUMMARIZE: &str = "Summarize";
pub const UNDERSTOOD: &str = "Understood";
pub const MARKED_UNDERSTOOD: &str = "Marked as understood";
pub const READING_STATE: &str = "Reading the state of the project …";
pub const NOTHING_NEW: &str = "No new commits and no agent session in this project";
pub const NO_SUMMARIZER: &str = "Install Claude Code or Codex for AI summaries.";
pub const NEXT_STEP: &str = "Next step";
pub const GOAL: &str = "What this is about";
pub const STANDING: &str = "Where it stands";
pub const CHANGED: &str = "What changed";
pub const WHY: &str = "Why";
pub const OPEN_POINTS: &str = "Open points";
pub const CHECK: &str = "Can you answer these?";
pub const BY_AGENT: &str = "Agent";
pub const BY_PERSON: &str = "Person";
/// What agents write their summaries in: the language of this window.
pub const LANGUAGE: &str = "English";

pub fn commits(count: usize, capped: bool, since_understood: bool) -> String {
    let start = if since_understood {
        "Since you last confirmed"
    } else {
        "Last 14 days"
    };
    let more = if capped { "at least " } else { "" };
    let count = counted(count as u64, "commit", "commits");
    format!("{start} ({more}{count})")
}

/// What the preferred agent is for. `summarizer` is who does what it cannot.
pub fn preferred_agent_hint(summarizer: Option<&Agent>) -> String {
    match summarizer {
        None => "New sessions and summaries".to_owned(),
        Some(agent) => format!("New sessions; summaries by {}", agent.name),
    }
}

/// What is sent to whom, and when, before the user turns it on.
pub fn renew_summaries_hint(agent: Option<&Agent>) -> String {
    agent.map_or_else(
        || NO_SUMMARIZER.to_owned(),
        |agent| {
            format!(
                "When Codepick opens, commit texts, file names and session excerpts of up to two \
                 active projects go to {}. Uses its quota.",
                agent.name
            )
        },
    )
}

pub fn new_session_with(agent: &Agent) -> String {
    format!("New session with {}", agent.name)
}

pub fn more(count: usize) -> String {
    format!("and {count} more")
}

pub fn you_said(text: &str) -> String {
    format!("You: {text}")
}

pub fn agent_said(text: &str) -> String {
    format!("Agent: {text}")
}

pub fn summary_offer(agent: &Agent) -> String {
    format!(
        "“{SUMMARIZE}” sends commit texts, file names and session excerpts to {}.",
        agent.name
    )
}

pub fn summarizing(agent: &Agent) -> String {
    format!(
        "{} is summarizing, usually less than a minute …",
        agent.name
    )
}

pub fn summary_origin(summary: &Summary, outdated: bool, now: i64) -> String {
    let by = codepick_system::agents().find(|agent| agent.id == summary.by);
    let by = by.map_or(&*summary.by, |agent| agent.name);
    let hint = if outdated {
        "Outdated: something changed since then."
    } else {
        "It may contain mistakes."
    };
    format!("AI summary by {by}, {}. {hint}", ago(now - summary.at))
}

pub fn next_step(text: &str) -> String {
    format!("Next: {text}")
}
pub const CONTINUE_SESSION: &str = "Continue session";
pub const READING_SESSIONS: &str = "Reading the sessions …";
pub const NO_SESSIONS: &str = "No agent sessions in this project yet";
pub const RESULT: &str = "Result";
pub const COMMITS_MEANWHILE: &str = "Commits during this session";
pub const FILES_EDITED: &str = "Files edited";
pub const NO_FILES_EDITED: &str =
    "None recorded. Edits through shell commands do not show up here.";

pub fn requests(count: u32) -> String {
    let requests = counted(count.into(), "request", "requests");
    format!("What you asked for ({requests})")
}

/// Who held a session, and when.
pub fn session_origin(session: &Session, now: i64) -> String {
    format!("{} · {}", session.agent.name, ago(now - session.at))
}

/// Title and text of a notice.
pub fn notice(notice: &Notice) -> (String, String) {
    let project = &notice.project.name;
    match &notice.about {
        About::Waiting(session) => (waiting(session), format!("{project}: {}", session.title)),
        About::Review {
            commits,
            capped,
            outdated,
        } => {
            let more = if *capped { "At least " } else { "" };
            let count = counted(*commits as u64, "agent commit", "agent commits");
            let briefing = if *outdated {
                " The briefing is outdated."
            } else {
                ""
            };
            (
                format!("Much has changed in {project}"),
                format!("{more}{count} you have not confirmed yet.{briefing}"),
            )
        }
        About::Summary { next } => (format!("New briefing for {project}"), next_step(next)),
    }
}

fn waiting(session: &Session) -> String {
    format!("{} is waiting for an answer", session.agent.name)
}

/// What a search finds a session by.
pub fn session(session: &Session) -> String {
    let title = &session.title;
    if session.question {
        format!("{title} {}", waiting(session))
    } else {
        format!("{title} {}", session.agent.name)
    }
}

/// One line for the list if an agent needs an answer.
pub fn waits(session: &Session, now: i64) -> String {
    format!("{} · {}", waiting(session), ago(now - session.at))
}
pub const PATH_COPIED: &str = "Path copied";
pub const LOADING: &str = "Looking for projects …";

/// Title and hint of an empty list.
pub fn empty(any_projects: bool) -> (&'static str, &'static str) {
    if any_projects {
        ("No matches", "Try a shorter name or part of the path.")
    } else {
        (
            "No projects yet",
            "Open one in VS Code, or choose folders to search in the settings.",
        )
    }
}

pub fn section(section: Section) -> &'static str {
    match section {
        Section::Pinned => "Pinned",
        Section::Recent => "Recently opened",
        Section::Found => "Found",
    }
}

pub const RESULTS: &str = "Results";

pub fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Folder => "Folder",
        Kind::Workspace => "Workspace",
    }
}

pub fn project_count(count: usize) -> String {
    counted(count as u64, "project", "projects")
}

pub const STATE_UNREADABLE: &str = "State could not be read";

/// The number leads to the log, see [`crate::trace`].
pub fn failure(failure: &Failure) -> String {
    format!("{} · #{}", error(&failure.error), failure.operation)
}

fn error(error: &Error) -> String {
    match error {
        Error::EditorMissing { name } => format!("{name} is missing"),
        Error::LaunchFailed { name, reason } => format!("{name} could not be started: {reason}"),
        Error::HistoryUnreadable { editor, .. } => {
            format!("The history of {editor} could not be read")
        }
        Error::PinsUnreadable { .. } => "The file with your pins could not be read".to_owned(),
        Error::SessionsUnreadable { agent, .. } => {
            format!("Some sessions of {agent} could not be read")
        }
        Error::AgentMissing { name } => format!("{name} is missing"),
        Error::TerminalMissing => "No known terminal was found".to_owned(),
        Error::SessionIdInvalid { agent } => {
            format!("This session of {agent} cannot be continued")
        }
        Error::AutostartFailed { .. } => "Starting at login could not be changed".to_owned(),
        Error::TrayUnavailable { .. } => "This desktop shows no such icons".to_owned(),
        Error::FolderUnreadable { path, .. } => {
            format!("{} could not be searched", path.display())
        }
        Error::InstanceUnclear { .. } => "Codepick cannot stay in the background".to_owned(),
        Error::ShortcutInvalid { keys, .. } => format!("“{keys}” cannot be a shortcut"),
        Error::ShortcutUnavailable { keys, .. } => {
            format!("{keys} is not available, another program may use it")
        }
        Error::NotesUnreadable { .. } => "Codepick's notes could not be read".to_owned(),
        Error::NotesNotSaved { .. } => "This could not be saved".to_owned(),
        Error::SummarizerMissing => NO_SUMMARIZER.to_owned(),
        Error::SummaryFailed { agent, reason } => format!("{agent} reported: {reason}"),
        Error::SummaryInvalid { agent } => format!("{agent} did not answer with a summary"),
        Error::PinsNotSaved { reason } => format!("Pins could not be saved: {reason}"),
        Error::GitUnavailable { .. } => "Git could not be started".to_owned(),
        Error::GitFailed { reason, .. } => format!("Git reported: {reason}"),
    }
}

/// One line for the list: what is open, and since when.
pub fn state(state: &ProjectState, now: i64) -> String {
    let mut parts = facts(state);
    if let Some(commit) = &state.last_commit {
        parts.push(ago(now - commit.at));
    }
    parts.join(" · ")
}

/// One line for the details: the branch, and what is open.
pub fn details(state: &ProjectState) -> String {
    let mut parts = facts(state);
    if !state.branch.is_empty() {
        parts.insert(0, state.branch.clone());
    }
    parts.join(" · ")
}

pub fn last_commit(subject: &str) -> String {
    format!("Last commit: {subject}")
}

fn facts(state: &ProjectState) -> Vec<String> {
    let mut parts = Vec::new();
    if state.unseen > 0 {
        let commits = counted(state.unseen.into(), "new agent commit", "new agent commits");
        parts.push(if state.capped {
            format!("more than {commits}")
        } else {
            commits
        });
    }
    if state.dirty > 0 {
        parts.push(counted(
            state.dirty.into(),
            "uncommitted change",
            "uncommitted changes",
        ));
    }
    if state.ahead > 0 {
        parts.push(counted(
            state.ahead.into(),
            "commit not pushed",
            "commits not pushed",
        ));
    }
    if parts.is_empty() && state.last_commit.is_some() {
        parts.push("everything committed".to_owned());
    }
    parts
}

/// How many of the projects in the list are in a folder.
pub fn projects_here(count: usize) -> String {
    counted(count as u64, "project", "projects")
}

fn counted(count: u64, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn ago(seconds: i64) -> String {
    let (count, one, many) = match seconds.max(0) {
        0..90 => return "just now".to_owned(),
        s @ 90..5400 => ((s + 30) / 60, "minute ago", "minutes ago"),
        s @ 5400..129_600 => ((s + 1800) / 3600, "hour ago", "hours ago"),
        s => ((s + 43_200) / 86_400, "day ago", "days ago"),
    };
    counted(count as u64, one, many)
}

/// `~/Work/atlas` instead of the full path.
pub fn short_path(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if !rest.as_os_str().is_empty() => {
            Path::new("~").join(rest).display().to_string()
        }
        _ => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use codepick_core::git::Commit;

    #[test]
    fn describes_what_is_open_and_when() {
        let mut project = ProjectState {
            branch: "main".into(),
            last_commit: Some(Commit {
                at: 1000,
                ..Commit::default()
            }),
            ..ProjectState::default()
        };
        assert_eq!(state(&project, 1000), "everything committed · just now");
        project.unseen = 1;
        project.dirty = 2;
        assert_eq!(
            state(&project, 1000 + 7200),
            "1 new agent commit · 2 uncommitted changes · 2 hours ago"
        );
        assert!(details(&project).starts_with("main · 1 new"));
        assert_eq!(state(&ProjectState::default(), 0), "");
    }

    #[test]
    fn shortens_only_below_the_home_folder() {
        let home = Some(Path::new("/home/me"));
        assert_eq!(short_path(Path::new("/home/me/a/b"), home), "~/a/b");
        assert_eq!(short_path(Path::new("/home/meta/a"), home), "/home/meta/a");
        assert_eq!(short_path(Path::new("/home/me"), home), "/home/me");
    }
}

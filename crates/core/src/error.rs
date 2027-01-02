use std::path::PathBuf;

/// Everything that can go wrong, as a fact. The text here is for logs; the sentence for
/// the user is written by the front end.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("{name} not found in PATH or the usual folders")]
    EditorMissing { name: String },
    #[error("nothing is there or chosen to open projects with")]
    OpenerMissing,
    #[error("there is no program {command}")]
    ProgramUnknown { command: String },
    #[error("cannot start {name}: {reason}")]
    LaunchFailed { name: String, reason: String },
    #[error("cannot read the history of {editor} at {}: {reason}", path.display())]
    HistoryUnreadable {
        editor: &'static str,
        path: PathBuf,
        reason: String,
    },
    #[error("cannot read the pins at {}: {reason}", path.display())]
    PinsUnreadable { path: PathBuf, reason: String },
    #[error("cannot save the pins: {reason}")]
    PinsNotSaved { reason: String },
    /// `reason` also tells when an agent changed its format.
    #[error("cannot read the sessions of {agent} at {}: {reason}", path.display())]
    SessionsUnreadable {
        agent: &'static str,
        path: PathBuf,
        reason: String,
    },
    #[error("{name} not found in PATH or the usual folders")]
    AgentMissing { name: &'static str },
    #[error("no known terminal found")]
    TerminalMissing,
    #[error("a session of {agent} has an id that is not safe to pass on")]
    SessionIdInvalid { agent: &'static str },
    #[error("cannot read Codepick's notes at {}: {reason}", path.display())]
    NotesUnreadable { path: PathBuf, reason: String },
    #[error("cannot save Codepick's notes: {reason}")]
    NotesNotSaved { reason: String },
    /// Nothing is kept then: there is no way around the encryption.
    #[error("cannot get the key for the decisions: {reason}")]
    KeyUnavailable { reason: String },
    #[error("cannot open the decisions: {reason}")]
    DecisionsUnavailable { reason: String },
    #[error("no agent found that can summarize")]
    SummarizerMissing,
    #[error("{agent} did not summarize: {reason}")]
    SummaryFailed { agent: &'static str, reason: String },
    #[error("the answer of {agent} is no summary")]
    SummaryInvalid { agent: &'static str },
    #[error("cannot tell whether Codepick runs already: {reason}")]
    InstanceUnclear { reason: String },
    #[error("{keys} is no shortcut: {reason}")]
    ShortcutInvalid { keys: String, reason: String },
    #[error("cannot listen for {keys}: {reason}")]
    ShortcutUnavailable { keys: String, reason: String },
    #[error("cannot change whether Codepick starts at login: {reason}")]
    AutostartFailed { reason: String },
    #[error("cannot show the icon: {reason}")]
    TrayUnavailable { reason: String },
    #[error("cannot search {}: {reason}", path.display())]
    FolderUnreadable { path: PathBuf, reason: String },
    #[error("cannot run git: {reason}")]
    GitUnavailable { reason: String },
    /// `command` is the Git subcommand.
    #[error("git {command} failed: {reason}")]
    GitFailed {
        command: &'static str,
        reason: String,
    },
}

impl Error {
    /// Stable, for searching logs and in bug reports. Never reuse or rename one.
    pub fn code(&self) -> &'static str {
        match self {
            Self::EditorMissing { .. } => "editor_missing",
            Self::OpenerMissing => "opener_missing",
            Self::ProgramUnknown { .. } => "program_unknown",
            Self::LaunchFailed { .. } => "launch_failed",
            Self::HistoryUnreadable { .. } => "history_unreadable",
            Self::PinsUnreadable { .. } => "pins_unreadable",
            Self::PinsNotSaved { .. } => "pins_not_saved",
            Self::SessionsUnreadable { .. } => "sessions_unreadable",
            Self::AgentMissing { .. } => "agent_missing",
            Self::TerminalMissing => "terminal_missing",
            Self::SessionIdInvalid { .. } => "session_id_invalid",
            Self::NotesUnreadable { .. } => "notes_unreadable",
            Self::NotesNotSaved { .. } => "notes_not_saved",
            Self::KeyUnavailable { .. } => "key_unavailable",
            Self::DecisionsUnavailable { .. } => "decisions_unavailable",
            Self::SummarizerMissing => "summarizer_missing",
            Self::SummaryFailed { .. } => "summary_failed",
            Self::SummaryInvalid { .. } => "summary_invalid",
            Self::InstanceUnclear { .. } => "instance_unclear",
            Self::ShortcutInvalid { .. } => "shortcut_invalid",
            Self::ShortcutUnavailable { .. } => "shortcut_unavailable",
            Self::AutostartFailed { .. } => "autostart_failed",
            Self::TrayUnavailable { .. } => "tray_unavailable",
            Self::FolderUnreadable { .. } => "folder_unreadable",
            Self::GitUnavailable { .. } => "git_unavailable",
            Self::GitFailed { .. } => "git_failed",
        }
    }
}

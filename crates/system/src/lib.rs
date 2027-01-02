//! Codepick's access to the computer. One type for each trait in [`codepick_core::ports`];
//! what differs between platforms stays inside this crate.
//!
//! The feature `desktop` adds what only a program with a window needs. Without it, none of
//! that is linked, so that programs without one stay small and start fast.

mod agents;
#[cfg(not(windows))]
mod autostart;
#[cfg(windows)]
#[path = "autostart_windows.rs"]
mod autostart;
mod catalog;
#[cfg(feature = "desktop")]
mod decisions;
mod desktop_keys;
mod discovery;
mod editors;
mod git;
mod history;
mod instance;
mod notes;
mod preferences;
mod process;
mod programs;
mod resume;
#[cfg(feature = "desktop")]
mod shortcut;
mod signals;
mod summarizer;
mod terminals;
#[cfg(feature = "desktop")]
mod tray;

use std::sync::Arc;

use codepick_core::Services;

pub use agents::{AgentTranscripts, agents};
pub use autostart::IN_BACKGROUND;
pub use catalog::ProjectCatalog;
#[cfg(feature = "desktop")]
pub use decisions::EncryptedDecisions;
pub use editors::{ProgramLauncher, place_of as place_of_editor};
pub use git::GitInspector;
pub use instance::{Call, Claim, Instance, claim, is_running, tell_running};
pub use notes::NoteFiles;
pub use preferences::{Choices, SettingsFile};
pub use programs::{locate_agent, shortcut_is_possible, shows_notices};
pub use resume::EditorContext;
#[cfg(feature = "desktop")]
pub use shortcut::{Shortcut, place_of_pressed_key, shown_keys};
pub use signals::Signals;
pub use summarizer::AgentSummarizer;
pub use terminals::terminal;
#[cfg(feature = "desktop")]
pub use tray::{Picked, Tray, TrayKeys, TrayLook, TrayText, TrayTexts};

/// The real ones, all going by the same settings.
pub fn services() -> Services {
    let choices = Choices::default();
    let preferences = Arc::new(SettingsFile::new(choices.clone()));
    let transcripts = Arc::new(AgentTranscripts::new(choices.clone()));
    Services {
        catalog: Arc::new(ProjectCatalog::new(transcripts.clone(), choices.clone())),
        inspector: Arc::new(GitInspector),
        launcher: Arc::new(ProgramLauncher::new(choices.clone())),
        transcripts,
        notebook: Arc::new(NoteFiles::new()),
        summarizer: Arc::new(AgentSummarizer::new(choices)),
        preferences,
        history: Arc::new(EditorContext),
        #[cfg(feature = "desktop")]
        decisions: Arc::new(EncryptedDecisions::new()),
        #[cfg(not(feature = "desktop"))]
        decisions: Arc::new(NoDecisions),
    }
}

/// For programs without a window, which neither keep nor show any.
#[cfg(not(feature = "desktop"))]
struct NoDecisions;

#[cfg(not(feature = "desktop"))]
impl codepick_core::DecisionLog for NoDecisions {
    fn keep(
        &self,
        _: &std::path::Path,
        _: &[codepick_core::Decision],
    ) -> Result<(), codepick_core::Error> {
        Ok(())
    }

    fn read(
        &self,
        _: &std::path::Path,
    ) -> Result<Vec<codepick_core::Decision>, codepick_core::Error> {
        Ok(Vec::new())
    }
}

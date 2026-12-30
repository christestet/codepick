//! Codepick's access to the computer. One type for each trait in [`codepick_core::ports`];
//! what differs between platforms stays inside this crate.

mod agents;
mod autostart;
mod catalog;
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
mod shortcut;
mod summarizer;
mod terminals;
mod tray;

pub use agents::{AgentTranscripts, agents};
pub use autostart::IN_BACKGROUND;
pub use catalog::ProjectCatalog;
pub use editors::{ProgramLauncher, place_of as place_of_editor};
pub use git::GitInspector;
pub use instance::{Call, Claim, Instance, claim, is_running};
pub use notes::NoteFiles;
pub use preferences::{Choices, SettingsFile};
pub use programs::{locate_agent, shows_notices};
pub use resume::EditorContext;
pub use shortcut::{
    Shortcut, is_possible as shortcut_is_possible, place_of_pressed_key, shown_keys,
};
pub use summarizer::AgentSummarizer;
pub use terminals::terminal;
pub use tray::{Picked, Tray, TrayKeys, TrayLook, TrayText, TrayTexts};

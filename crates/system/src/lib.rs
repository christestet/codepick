//! Codepick's access to the computer. One type for each trait in [`codepick_core::ports`];
//! what differs between platforms stays inside this crate.

mod agents;
mod editors;
mod git;
mod history;
mod instance;
mod notes;
mod process;
mod programs;
mod shortcut;
mod summarizer;
mod terminals;

pub use agents::{AgentTranscripts, agents};
pub use editors::{ProgramLauncher, locate};
pub use git::GitInspector;
pub use history::VsCodeCatalog;
pub use instance::{Call, Claim, Instance, claim, is_running};
pub use notes::NoteFiles;
pub use programs::locate_agent;
pub use shortcut::{Shortcut, listen_for, shortcut_is_possible, shortcut_keys};
pub use summarizer::AgentSummarizer;
pub use terminals::terminal;

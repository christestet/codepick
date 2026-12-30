//! Codepick's access to the computer. One type for each trait in [`codepick_core::ports`];
//! what differs between platforms stays inside this crate.

mod agents;
mod editors;
mod git;
mod history;
mod process;
mod programs;
mod terminals;

pub use agents::{AgentTranscripts, agents};
pub use editors::{ProgramLauncher, locate};
pub use git::GitInspector;
pub use history::VsCodeCatalog;
pub use programs::locate_agent;
pub use terminals::terminal;

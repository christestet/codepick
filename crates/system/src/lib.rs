//! Codepick's access to the computer. One type for each trait in [`codepick_core::ports`];
//! what differs between platforms stays inside this crate.

mod editors;
mod git;
mod history;
mod process;

pub use editors::{EditorLauncher, locate};
pub use git::GitInspector;
pub use history::VsCodeCatalog;

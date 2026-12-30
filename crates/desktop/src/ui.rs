//! Codepick's own small set of building blocks. They know the theme but no projects.

mod command;
mod folder_dialog;
mod icon;
mod key_caps;

pub use command::Command;
pub use folder_dialog::{NoFolderDialog, ask_for_folder};
pub use icon::{badge, icon};
pub use key_caps::KeyCaps;

use gpui::{Pixels, px};

/// Text sizes, the same steps as in `style.css`.
pub const TEXT_SEARCH: Pixels = px(18.);
pub const TEXT_TITLE: Pixels = px(14.5);
pub const TEXT_BODY: Pixels = px(13.);
pub const TEXT_DETAIL: Pixels = px(12.5);
pub const TEXT_KEY: Pixels = px(11.5);

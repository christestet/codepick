use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

pub const LOGO: &str = "codepick.svg";
/// Panels have icons in colour. macOS takes only the shape and colours it as it needs.
pub const TRAY: &[u8] = if cfg!(target_os = "macos") {
    include_bytes!("../assets/icons/menubar.svg")
} else {
    include_bytes!("../../../codepick.svg")
};

/// Everything the window draws is part of the program; no file has to be installed.
pub struct Assets;

const FILES: &[(&str, &[u8])] = &[
    (LOGO, include_bytes!("../../../codepick.svg")),
    (
        Icon::Folder.path(),
        include_bytes!("../assets/icons/folder.svg"),
    ),
    (
        Icon::Search.path(),
        include_bytes!("../assets/icons/search.svg"),
    ),
    (
        Icon::Star.path(),
        include_bytes!("../assets/icons/star.svg"),
    ),
    (
        Icon::Workspace.path(),
        include_bytes!("../assets/icons/workspace.svg"),
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Folder,
    Search,
    Star,
    Workspace,
}

impl Icon {
    pub const fn path(self) -> &'static str {
        match self {
            Self::Folder => "icons/folder.svg",
            Self::Search => "icons/search.svg",
            Self::Star => "icons/star.svg",
            Self::Workspace => "icons/workspace.svg",
        }
    }
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(FILES
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(FILES
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect())
    }
}

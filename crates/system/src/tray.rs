//! The icon in the menu bar or panel. Linux gets it over D-Bus (StatusNotifierItem), so
//! GTK is not needed; desktops without such icons simply show none.

use std::sync::Arc;

use codepick_core::Error;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const OPEN: &str = "open";
const SETTINGS: &str = "settings";
const QUIT: &str = "quit";

/// What the user picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    /// The token lets the window take the focus on Wayland.
    Open {
        token: Option<String>,
    },
    Settings,
    Quit,
}

/// The entries of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrayTexts {
    pub open: &'static str,
    pub settings: &'static str,
    pub quit: &'static str,
}

pub struct TrayLook {
    /// Four bytes for each pixel: red, green, blue, opacity. On macOS only the last counts.
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// There until dropped. All of it belongs on the main thread, and there can be only one.
pub struct Tray {
    look: TrayLook,
    /// With what its menu says.
    icon: Option<(TrayIcon, TrayTexts)>,
}

impl Tray {
    /// `picked` may run on any thread.
    pub fn new(look: TrayLook, picked: impl Fn(Picked) + Clone + Send + Sync + 'static) -> Self {
        let clicked = picked.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            match event.id().0.as_str() {
                OPEN => picked(Picked::Open { token: None }),
                SETTINGS => picked(Picked::Settings),
                QUIT => picked(Picked::Quit),
                other => tracing::warn!(other, "unknown menu item"),
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |event| {
            if let Some(token) = opens(event) {
                clicked(Picked::Open { token });
            }
        }));
        Self { look, icon: None }
    }

    /// Shows the icon with these texts, or takes it away.
    pub fn show(&mut self, texts: Option<TrayTexts>) -> Result<(), Error> {
        let unavailable = |reason| Error::TrayUnavailable { reason };
        match (texts, &mut self.icon) {
            (None, _) => self.icon = None,
            (Some(texts), None) => {
                self.icon = Some((self.build(&texts).map_err(unavailable)?, texts));
            }
            (Some(texts), Some((icon, shown))) if texts != *shown => {
                icon.set_menu(Some(Box::new(menu(&texts).map_err(unavailable)?)));
                *shown = texts;
            }
            _ => {}
        }
        Ok(())
    }

    fn build(&self, texts: &TrayTexts) -> Result<TrayIcon, String> {
        let look = &self.look;
        let menu = menu(texts)?;
        let icon = Icon::from_rgba(look.pixels.clone(), look.width, look.height)
            .map_err(|error| error.to_string())?;
        let builder = TrayIconBuilder::new()
            .with_id("codepick")
            .with_tooltip("Codepick");
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(icon);
        // On macOS a title would stand next to the icon.
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(icon).with_title("Codepick");
        builder
            .with_menu(Box::new(menu))
            .build()
            .map_err(|error| error.to_string())
    }
}

fn menu(texts: &TrayTexts) -> Result<Menu, String> {
    Menu::with_items(&[
        &MenuItem::with_id(OPEN, texts.open, true, None),
        &MenuItem::with_id(SETTINGS, texts.settings, true, None),
        &PredefinedMenuItem::separator(),
        &MenuItem::with_id(QUIT, texts.quit, true, None),
    ])
    .map_err(|error| error.to_string())
}

/// Whether a click opens the window, and with which token. On macOS it opens the menu.
fn opens(event: TrayIconEvent) -> Option<Option<String>> {
    match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            activation_token,
            ..
        } if !cfg!(target_os = "macos") => Some(activation_token),
        _ => None,
    }
}

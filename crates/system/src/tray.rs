//! The icon in the menu bar or panel. Linux gets it over D-Bus (StatusNotifierItem), so
//! GTK is not needed; desktops without such icons simply show none.

use std::sync::Arc;

use codepick_core::Error;
use tray_icon::menu::accelerator::{AcceleratorParseError, KeyAccelerator};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::shortcut::shown_keys;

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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayTexts {
    pub open: TrayText,
    pub settings: TrayText,
    pub quit: TrayText,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayText {
    pub text: &'static str,
    /// What does the same without the menu.
    pub keys: Option<TrayKeys>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayKeys {
    /// In the form of the settings, such as `Ctrl+Alt+O`.
    pub name: String,
    /// As the user reads it.
    pub shown: String,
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
                let icon = self.build(&texts).map_err(unavailable)?;
                self.icon = Some((icon, texts));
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
        // That click opens the window.
        #[cfg(windows)]
        let builder = builder.with_menu_on_left_click(false);
        builder
            .with_menu(Box::new(menu))
            .build()
            .map_err(|error| error.to_string())
    }
}

fn menu(texts: &TrayTexts) -> Result<Menu, String> {
    Menu::with_items(&[
        &item(OPEN, &texts.open),
        &item(SETTINGS, &texts.settings),
        &PredefinedMenuItem::separator(),
        &item(QUIT, &texts.quit),
    ])
    .map_err(|error| error.to_string())
}

fn item(id: &str, entry: &TrayText) -> MenuItem {
    if !cfg!(target_os = "macos") {
        return MenuItem::with_id(id, label(entry), true, None);
    }
    let item = MenuItem::with_id(id, entry.text, true, None);
    let Some(keys) = &entry.keys else {
        return item;
    };
    let set = accelerator(&keys.name).and_then(|keys| {
        item.set_key_accelerator(Some(keys))
            .map_err(|error| error.to_string())
    });
    // The entry works all the same.
    if let Err(error) = set {
        tracing::warn!(keys = keys.name, error, "keys not shown in the menu");
    }
    item
}

/// macOS puts them at the right edge itself.
fn accelerator(keys: &str) -> Result<KeyAccelerator, String> {
    let keys = shown_keys(keys);
    // macOS takes a capital letter for one with Shift.
    let keys = match keys.rsplit_once('+') {
        Some((held, key)) if key.chars().count() == 1 => format!("{held}+{}", key.to_lowercase()),
        _ => keys.to_owned(),
    };
    keys.parse()
        .map_err(|error: AcceleratorParseError| error.to_string())
}

/// The menus of Linux panels could show keys, but the library does not pass them on.
fn label(entry: &TrayText) -> String {
    match &entry.keys {
        // A single one would underline the next letter.
        Some(keys) => format!("{} ({})", entry.text, keys.shown).replace('&', "&&"),
        None => entry.text.to_owned(),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_of_the_settings_fit_into_a_menu() {
        for keys in [
            "Ctrl+Alt+O",
            "Ctrl+Alt+Z@KeyY",
            "Super+,",
            "Alt+SPACE",
            "Ctrl+Ö@Semicolon",
            "Ctrl+Shift+F5",
        ] {
            assert!(accelerator(keys).is_ok(), "{keys}");
        }
        let same = "Ctrl+ö".parse().unwrap();
        assert_eq!(accelerator("Ctrl+Ö@Semicolon"), Ok(same));
    }

    #[test]
    fn elsewhere_they_stand_in_the_text() {
        let mut entry = TrayText {
            text: "Suchen",
            keys: None,
        };
        assert_eq!(label(&entry), "Suchen");
        entry.keys = Some(TrayKeys {
            name: "Ctrl+Alt+O".to_owned(),
            shown: "Strg+Alt+O".to_owned(),
        });
        assert_eq!(label(&entry), "Suchen (Strg+Alt+O)");
    }
}

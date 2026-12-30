//! The keys that call Codepick from anywhere.

use std::env;

use codepick_core::Error;
use global_hotkey::hotkey::{HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

/// As in the GTK app. `CODEPICK_SHORTCUT` chooses others, `none` turns it off.
const DEFAULT: &str = "Ctrl+Alt+O";

/// Works until dropped.
pub struct Shortcut {
    _manager: GlobalHotKeyManager,
}

/// The keys the user wants.
pub fn shortcut_keys() -> Option<String> {
    let keys = env::var("CODEPICK_SHORTCUT").unwrap_or_else(|_| DEFAULT.to_owned());
    (!keys.eq_ignore_ascii_case("none")).then_some(keys)
}

/// Wayland leaves such keys to the desktop: there the user binds them to this program. Its
/// X11 emulation would accept them, but only deliver them while an X11 window has the focus.
pub fn shortcut_is_possible() -> bool {
    !cfg!(any(target_os = "linux", target_os = "freebsd"))
        || (env::var_os("WAYLAND_DISPLAY").is_none_or(|name| name.is_empty())
            && env::var_os("DISPLAY").is_some())
}

/// Must be called on the main thread, once. `pressed` may run on any.
pub fn listen_for(
    keys: &str,
    pressed: impl Fn() + Send + Sync + 'static,
) -> Result<Shortcut, Error> {
    let hotkey = parse(keys)?;
    let unavailable = |error: global_hotkey::Error| Error::ShortcutUnavailable {
        keys: keys.to_owned(),
        reason: error.to_string(),
    };
    let manager = GlobalHotKeyManager::new().map_err(unavailable)?;
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state() == HotKeyState::Pressed {
            pressed();
        }
    }));
    manager.register(hotkey).map_err(unavailable)?;
    Ok(Shortcut { _manager: manager })
}

fn parse(keys: &str) -> Result<HotKey, Error> {
    let invalid = |reason: String| Error::ShortcutInvalid {
        keys: keys.to_owned(),
        reason,
    };
    let hotkey: HotKey = keys
        .parse()
        .map_err(|error: global_hotkey::hotkey::HotKeyParseError| invalid(error.to_string()))?;
    // It would no longer be possible to type that letter anywhere.
    if (hotkey.mods - Modifiers::SHIFT).is_empty() {
        return Err(invalid("needs Ctrl, Alt or Cmd".to_owned()));
    }
    Ok(hotkey)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_keys_nobody_types() {
        for keys in [DEFAULT, "cmd+shift+KeyP", "Super+Space"] {
            assert!(parse(keys).is_ok(), "{keys}");
        }
        for keys in ["", "O", "Shift+O", "Ctrl+", "Ctrl+Alt+Nope"] {
            assert_eq!(
                parse(keys).unwrap_err().code(),
                "shortcut_invalid",
                "{keys}"
            );
        }
    }
}

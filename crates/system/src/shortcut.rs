//! The keys that call Codepick from anywhere.

use std::env;

use codepick_core::Error;
use global_hotkey::hotkey::{HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

/// Wayland leaves such keys to the desktop: there the user binds them to this program. Its
/// X11 emulation would accept them, but only deliver them while an X11 window has the focus.
pub fn is_possible() -> bool {
    !cfg!(any(target_os = "linux", target_os = "freebsd"))
        || (env::var_os("WAYLAND_DISPLAY").is_none_or(|name| name.is_empty())
            && env::var_os("DISPLAY").is_some())
}

/// Listens until dropped. All of it belongs on the main thread, and there can be only one.
pub struct Shortcut {
    manager: Option<GlobalHotKeyManager>,
    current: Option<HotKey>,
}

impl Shortcut {
    /// `pressed` may run on any thread.
    pub fn new(pressed: impl Fn() + Send + Sync + 'static) -> Self {
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state() == HotKeyState::Pressed {
                pressed();
            }
        }));
        Self {
            manager: None,
            current: None,
        }
    }

    /// Listens for these keys instead of the ones before. If that fails, those stay.
    pub fn set(&mut self, keys: Option<&str>) -> Result<(), Error> {
        let new = keys.map(parse).transpose()?;
        if new == self.current {
            return Ok(());
        }
        let unavailable = |error: global_hotkey::Error| Error::ShortcutUnavailable {
            keys: keys.map(shown_keys).unwrap_or_default().to_owned(),
            reason: error.to_string(),
        };
        let manager = match self.manager.take() {
            Some(manager) => manager,
            None => GlobalHotKeyManager::new().map_err(unavailable)?,
        };
        let manager = self.manager.insert(manager);
        if let Some(new) = new {
            manager.register(new).map_err(unavailable)?;
        }
        if let Some(old) = std::mem::replace(&mut self.current, new)
            && let Err(error) = manager.unregister(old)
        {
            tracing::warn!(%error, "the shortcut before may still work");
        }
        Ok(())
    }
}

/// Without the place of the last key.
pub fn shown_keys(keys: &str) -> &str {
    keys.split_once('@').map_or(keys, |(shown, _)| shown)
}

fn parse(keys: &str) -> Result<HotKey, Error> {
    let invalid = |reason: String| Error::ShortcutInvalid {
        keys: shown_keys(keys).to_owned(),
        reason,
    };
    let exact = match keys.split_once('@') {
        Some((shown, place)) => {
            let held = shown.rsplit_once('+').map_or("", |(held, _)| held);
            format!("{}+{place}", held.trim_end_matches('+'))
        }
        None => keys.to_owned(),
    };
    let hotkey: HotKey = exact
        .parse()
        .map_err(|error: global_hotkey::hotkey::HotKeyParseError| invalid(error.to_string()))?;
    // It would no longer be possible to type that letter anywhere.
    if (hotkey.mods - Modifiers::SHIFT).is_empty() {
        return Err(invalid("needs Ctrl, Alt or Cmd".to_owned()));
    }
    Ok(hotkey)
}

/// The place of the key whose event is being handled, as the name of the key that a US
/// keyboard has there: macOS knows shortcuts only by place. Elsewhere letters are enough.
pub fn place_of_pressed_key() -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    {
        let main = objc2::MainThreadMarker::new()?;
        let event = objc2_app_kit::NSApplication::sharedApplication(main).currentEvent()?;
        is_key(&event)
            .then(|| usize::from(event.keyCode()))
            .and_then(place)
    }
    #[cfg(not(target_os = "macos"))]
    None
}

/// Other events have no key, and asking them for it raises an exception.
#[cfg(target_os = "macos")]
fn is_key(event: &objc2_app_kit::NSEvent) -> bool {
    use objc2_app_kit::NSEventType;
    [NSEventType::KeyDown, NSEventType::KeyUp].contains(&event.r#type())
}

/// By the key codes of macOS, only keys that write something.
#[cfg(target_os = "macos")]
fn place(code: usize) -> Option<&'static str> {
    const PLACES: [&str; 51] = [
        "KeyA",
        "KeyS",
        "KeyD",
        "KeyF",
        "KeyH",
        "KeyG",
        "KeyZ",
        "KeyX",
        "KeyC",
        "KeyV",
        "IntlBackslash",
        "KeyB",
        "KeyQ",
        "KeyW",
        "KeyE",
        "KeyR",
        "KeyY",
        "KeyT",
        "Digit1",
        "Digit2",
        "Digit3",
        "Digit4",
        "Digit6",
        "Digit5",
        "Equal",
        "Digit9",
        "Digit7",
        "Minus",
        "Digit8",
        "Digit0",
        "BracketRight",
        "KeyO",
        "KeyU",
        "BracketLeft",
        "KeyI",
        "KeyP",
        "",
        "KeyL",
        "KeyJ",
        "Quote",
        "KeyK",
        "Semicolon",
        "Backslash",
        "Comma",
        "Slash",
        "KeyN",
        "KeyM",
        "Period",
        "",
        "",
        "Backquote",
    ];
    PLACES.get(code).copied().filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use codepick_core::settings::DEFAULT_SHORTCUT;
    use global_hotkey::hotkey::Code;

    #[test]
    fn only_keys_nobody_types() {
        for keys in [DEFAULT_SHORTCUT, "cmd+shift+KeyP", "Super+Space"] {
            assert!(parse(keys).is_ok(), "{keys}");
        }
        for keys in ["", "O", "Shift+O", "Ctrl+", "Ctrl+Alt+Nope", "Shift+Z@KeyY"] {
            assert_eq!(
                parse(keys).unwrap_err().code(),
                "shortcut_invalid",
                "{keys}"
            );
        }
    }

    /// On a German keyboard, Z is where Y is on a US one.
    #[test]
    fn the_place_of_a_key_wins_over_its_letter() {
        let hotkey = parse("Ctrl+Alt+Z@KeyY").unwrap();
        assert_eq!(hotkey, parse("Ctrl+Alt+Y").unwrap());
        assert_eq!(hotkey.key, Code::KeyY);
        assert_eq!(
            parse("Ctrl++@BracketRight").unwrap().key,
            Code::BracketRight
        );
        assert_eq!(shown_keys("Ctrl+Alt+Z@KeyY"), "Ctrl+Alt+Z");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn places_are_named_as_the_library_names_them() {
        assert_eq!(
            [place(0), place(6), place(31)],
            ["KeyA", "KeyZ", "KeyO"].map(Some)
        );
        assert_eq!(
            (place(36), place(50), place(51)),
            (None, Some("Backquote"), None)
        );
        for name in (0..51).filter_map(place) {
            assert!(parse(&format!("Ctrl+Alt+X@{name}")).is_ok(), "{name}");
        }
    }
}

//! The keys that call Codepick where the desktop listens for them, not Codepick itself. Only
//! GNOME is asked: others keep them in files of the user that anything may be written in.

use std::env;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::process::capture;

const PROGRAM: &str = "codepick-desktop";
const SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys";
const LIMIT: Duration = Duration::from_secs(2);

/// In the form of the settings, such as `Ctrl+Alt+O`. `None` if the user bound none.
pub fn shortcut_of_desktop() -> Option<String> {
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    if !cfg!(target_os = "linux") || !desktop.split(':').any(|name| name == "GNOME") {
        return None;
    }
    let paths = ask(&["get", SCHEMA, "custom-keybindings"])?;
    strings(&paths).into_iter().find_map(|path| {
        let place = format!("{SCHEMA}.custom-keybinding:{path}");
        let read = |key| strings(&ask(&["get", &place, key])?).into_iter().next();
        calls_the_window(&read("command")?)
            .then(|| read("binding"))
            .flatten()
            .and_then(|keys| in_our_form(&keys))
    })
}

fn ask(arguments: &[&str]) -> Option<String> {
    capture(Command::new("gsettings").args(arguments), LIMIT)
        .inspect_err(|error| tracing::warn!(%error, "the keys of the desktop are not known"))
        .ok()
}

/// All strings in a value as GLib writes it, such as `['a', "it's"]`.
fn strings(value: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = value.chars();
    while let Some(quote) = rest.find(|c| matches!(c, '\'' | '"')) {
        let mut text = String::new();
        while let Some(c) = rest.next().filter(|c| *c != quote) {
            text.extend(if c == '\\' { rest.next() } else { Some(c) });
        }
        found.push(text);
    }
    found
}

/// With arguments it does something else.
fn calls_the_window(command: &str) -> bool {
    let command = command.trim().trim_matches(['\'', '"']);
    Path::new(command)
        .file_name()
        .is_some_and(|name| name == PROGRAM)
}

/// From the form of GTK, such as `<Control><Alt>o`.
fn in_our_form(keys: &str) -> Option<String> {
    let (held, key) = keys.rsplit_once('>').unwrap_or(("", keys));
    let held = held.to_lowercase();
    let held: Vec<_> = held.split(['<', '>']).collect();
    let mut name = String::new();
    for (ours, theirs) in [
        ("Ctrl+", &["control", "ctrl", "primary"][..]),
        ("Alt+", &["alt", "mod1"]),
        ("Shift+", &["shift"]),
        ("Super+", &["super", "mod4", "meta"]),
    ] {
        if held.iter().any(|held| theirs.contains(held)) {
            name += ours;
        }
    }
    let key = match key {
        "" => return None,
        "comma" => ",",
        "period" => ".",
        "minus" => "-",
        "slash" => "/",
        "Return" => "ENTER",
        "adiaeresis" => "Ä",
        "odiaeresis" => "Ö",
        "udiaeresis" => "Ü",
        key => &key.to_uppercase(),
    };
    Some(name + key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_values_of_glib() {
        assert_eq!(strings("@as []\n"), [""; 0]);
        assert_eq!(strings("['/a/', '/b/']\n"), ["/a/", "/b/"]);
        assert_eq!(strings(r#""it's""#), ["it's"]);
        assert_eq!(strings(r"'a\'b'"), ["a'b"]);
    }

    #[test]
    fn only_what_opens_the_window_counts() {
        assert!(calls_the_window("codepick-desktop"));
        assert!(calls_the_window("'/home/me/.local/bin/codepick-desktop'"));
        for other in ["codepick", "codepick-desktop --doctor", "code", ""] {
            assert!(!calls_the_window(other), "{other}");
        }
    }

    #[test]
    fn keys_of_gtk_get_the_form_of_the_settings() {
        for (theirs, ours) in [
            ("<Control><Alt>o", "Ctrl+Alt+O"),
            ("<Shift><Super>space", "Shift+Super+SPACE"),
            ("<Primary>comma", "Ctrl+,"),
            ("F9", "F9"),
        ] {
            assert_eq!(in_our_form(theirs).as_deref(), Some(ours));
        }
        assert_eq!(in_our_form(""), None);
    }
}

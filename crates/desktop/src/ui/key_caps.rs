use gpui::{
    Action, App, IntoElement, Keystroke, Modifiers, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

use crate::actions::shortcut;
use crate::theme::ActiveTheme;
use crate::ui::TEXT_KEY;
use crate::wording::texts;

/// The keys of an action, drawn as keys. Empty if it has none.
#[derive(IntoElement)]
pub struct KeyCaps(Vec<SharedString>);

impl KeyCaps {
    pub fn of(action: &dyn Action, cx: &App) -> Self {
        Self(shortcut(action, cx).map_or_else(Vec::new, |keys| labels(&keys)))
    }

    /// Written as `Ctrl+Alt+O`.
    pub fn named(keys: &str) -> Self {
        let (held, key) = keys.rsplit_once('+').unwrap_or(("", keys));
        let held: Vec<_> = held.split('+').map(str::to_ascii_lowercase).collect();
        let is_held = |names: &[&str]| held.iter().any(|held| names.contains(&&**held));
        let modifiers = Modifiers {
            control: is_held(&["ctrl", "control"]),
            alt: is_held(&["alt", "option"]),
            shift: is_held(&["shift"]),
            platform: is_held(&["super", "cmd", "command", "meta"]),
            ..Modifiers::default()
        };
        let keys = Keystroke {
            modifiers,
            key: key.to_lowercase(),
            key_char: None,
        };
        Self(labels(&keys))
    }

    /// The same as one text, for menus of the system.
    pub fn text_of(keys: &str) -> String {
        Self::named(keys).0.join("+")
    }

    /// One text, such as for a screen reader.
    pub fn text(action: &dyn Action, cx: &App) -> Option<String> {
        shortcut(action, cx).map(|keys| labels(&keys).join("+"))
    }
}

impl RenderOnce for KeyCaps {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_none()
            .gap(px(4.))
            .children(self.0.into_iter().map(|label| {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_w(px(21.))
                    .h(px(20.))
                    .px(px(5.))
                    .rounded(px(5.))
                    .border_1()
                    .border_b_2()
                    .border_color(theme.key_line)
                    .bg(theme.key)
                    .text_size(TEXT_KEY)
                    .text_color(theme.dim)
                    .child(label)
            }))
    }
}

fn labels(keys: &Keystroke) -> Vec<SharedString> {
    let mac = cfg!(target_os = "macos");
    let held = &keys.modifiers;
    let mut labels: Vec<SharedString> = [
        (held.control, if mac { "⌃" } else { texts().ctrl_key }),
        (held.alt, if mac { "⌥" } else { "Alt" }),
        (held.shift, "⇧"),
        (held.platform, if mac { "⌘" } else { "Super" }),
    ]
    .into_iter()
    .filter_map(|(pressed, label)| pressed.then_some(label.into()))
    .collect();
    labels.push(match keys.key.as_str() {
        "enter" => "↵".into(),
        "escape" => "Esc".into(),
        "space" => texts().space_key.into(),
        key => key.to_uppercase().into(),
    });
    labels
}

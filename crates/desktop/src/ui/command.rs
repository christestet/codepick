use gpui::{Action, App, IntoElement, RenderOnce, Role, SharedString, Window, div, prelude::*, px};

use crate::theme::ActiveTheme;
use crate::ui::{KeyCaps, TEXT_BODY};

/// A flat button that runs an action and shows its keys. It never takes the focus, so
/// typing always goes on in the search field.
#[derive(IntoElement)]
pub struct Command {
    label: SharedString,
    action: Box<dyn Action>,
    keys_only: bool,
}

impl Command {
    pub fn new(label: impl Into<SharedString>, action: impl Action) -> Self {
        Self {
            label: label.into(),
            action: Box::new(action),
            keys_only: false,
        }
    }

    /// Leaves the label to screen readers.
    pub fn keys_only(mut self) -> Self {
        self.keys_only = true;
        self
    }
}

impl RenderOnce for Command {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let hover = cx.theme().hover;
        let keys = KeyCaps::of(&*self.action, cx);
        let spoken = KeyCaps::text(&*self.action, cx);
        div()
            .id(self.label.clone())
            .role(Role::Button)
            .aria_label(self.label.clone())
            .when_some(spoken, |button, keys| button.aria_keyshortcuts(keys))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(7.))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(6.))
            .cursor_pointer()
            .hover(|style| style.bg(hover))
            .text_size(TEXT_BODY)
            .when(!self.keys_only, |button| button.child(self.label))
            .child(keys)
            .on_click(move |_, window, cx| window.dispatch_action(self.action.boxed_clone(), cx))
    }
}

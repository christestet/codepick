//! Naming a program of one's own that opens a project, or all of them.

use gpui::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render,
    SharedString, Window, div, prelude::*, px,
};
use gpui_base::input::InputState;

use super::page;
use crate::actions::{COMMAND, Dismiss, Save};
use crate::theme::ActiveTheme;
use crate::ui::{TEXT_BODY, TEXT_DETAIL};
use crate::wording;

/// What was typed. Whether there is such a program has to be looked up.
pub struct Named(pub String);

pub struct CommandView {
    /// The project, or what is said for all of them.
    title: SharedString,
    text: Entity<InputState>,
}

impl EventEmitter<Named> for CommandView {}
impl EventEmitter<DismissEvent> for CommandView {}

impl Focusable for CommandView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.text.focus_handle(cx)
    }
}

impl CommandView {
    pub fn new(
        title: impl Into<SharedString>,
        command: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let texts = wording::texts();
        let (example, label) = (texts.command_placeholder, texts.program);
        Self {
            title: title.into(),
            text: page::input(command, example, label, window, cx),
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let text = self.text.read(cx).value().trim().to_owned();
        if !text.is_empty() {
            cx.emit(Named(text));
        }
    }
}

impl Render for CommandView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let texts = wording::texts();
        let hint = div()
            .text_size(TEXT_DETAIL)
            .text_color(cx.theme().dim)
            .child(texts.command_hint);
        let lines = vec![page::field(&self.text, cx), hint.into_any_element()];
        div()
            .key_context(COMMAND)
            .on_action(cx.listener(|this, _: &Save, _, cx| this.save(cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(page::header(self.title.clone(), texts.own_command, cx))
            .child(
                div()
                    .px(px(20.))
                    .py(px(16.))
                    .text_size(TEXT_BODY)
                    .child(page::part(texts.program, lines, cx)),
            )
    }
}

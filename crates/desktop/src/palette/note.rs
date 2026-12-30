//! What the user noted about a project, to be changed: one line of text and a status.

use codepick_core::memo::{Memo, Progress};
use gpui::{
    AnyElement, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, Render, Role, SharedString, Window, div, prelude::*, px,
};
use gpui_base::input::{Input, InputAccessibility, InputState};

use super::page::{self, part};
use crate::actions::{Dismiss, NOTE, SaveNote, SelectNext, SelectPrevious};
use crate::store::unix_now;
use crate::theme::ActiveTheme;
use crate::ui::TEXT_BODY;
use crate::wording;

/// Keep this from now on.
pub struct Save(pub Memo);

pub struct NoteView {
    project: SharedString,
    /// Has the focus all the time; the arrows it has no use for choose the status.
    text: Entity<InputState>,
    progress: Progress,
}

impl EventEmitter<Save> for NoteView {}
impl EventEmitter<DismissEvent> for NoteView {}

impl Focusable for NoteView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.text.focus_handle(cx)
    }
}

impl NoteView {
    pub fn new(project: String, memo: &Memo, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_placeholder(wording::texts().note_placeholder, window, cx);
            input.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some(wording::texts().your_note.into())),
            );
            // Goes on where the text ends.
            input.insert(memo.text.clone(), window, cx);
            input
        });
        Self {
            project: project.into(),
            text,
            progress: memo.progress,
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let text = self.text.read(cx).value();
        cx.emit(Save(Memo::new(&text, self.progress, unix_now())));
    }

    fn choose(&mut self, progress: Progress, cx: &mut Context<Self>) {
        self.progress = progress;
        cx.notify();
    }

    fn move_by(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = Progress::ALL.len() as isize;
        let next = (self.progress as isize + step).rem_euclid(count) as usize;
        self.choose(Progress::ALL[next], cx);
    }

    fn render_progress(&self, progress: Progress, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let chosen = progress == self.progress;
        let hover = theme.hover;
        div()
            .id(("progress", progress as usize))
            .debug_selector(move || format!("progress-{}", progress as usize))
            .role(Role::RadioButton)
            .aria_label(wording::progress(progress))
            .aria_selected(chosen)
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(34.))
            .px(px(11.))
            .rounded(px(8.))
            .cursor_pointer()
            .when(chosen, |row| row.bg(theme.selected))
            .when(!chosen, |row| row.hover(|style| style.bg(hover)))
            .on_click(cx.listener(move |this, _, _, cx| this.choose(progress, cx)))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(14.))
                    .rounded_full()
                    .border_1()
                    .border_color(if chosen { theme.accent } else { theme.dim })
                    .when(chosen, |ring| {
                        ring.child(div().size(px(6.)).rounded_full().bg(theme.accent))
                    }),
            )
            .child(wording::progress(progress))
            .into_any_element()
    }
}

impl Render for NoteView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let field = div()
            .px(px(11.))
            .py(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(theme.selected_line)
            .bg(theme.details)
            .child(Input::new(&self.text));
        let choices = Progress::ALL.map(|progress| self.render_progress(progress, cx));
        let choices = div()
            .id("progress")
            .role(Role::RadioGroup)
            .aria_label(wording::texts().your_status)
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(choices);
        div()
            .key_context(NOTE)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_by(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_by(-1, cx)))
            .on_action(cx.listener(|this, _: &SaveNote, _, cx| this.save(cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(page::header(
                self.project.clone(),
                wording::texts().note,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(18.))
                    .px(px(20.))
                    .py(px(16.))
                    .text_size(TEXT_BODY)
                    .child(part(
                        wording::texts().your_note,
                        vec![field.into_any_element()],
                        cx,
                    ))
                    .child(part(
                        wording::texts().your_status,
                        vec![choices.into_any_element()],
                        cx,
                    )),
            )
    }
}

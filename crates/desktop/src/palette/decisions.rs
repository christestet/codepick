//! What agents asked in one project: what is still open, and what the user decided.

use codepick_core::{Decision, Decisions, Session};
use gpui::{
    AnyElement, App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight,
    IntoElement, Render, ScrollHandle, SharedString, Window, div, prelude::*, px,
};

use super::page::{self, line, part};
use crate::actions::{DECISIONS, Dismiss, ScrollDown, ScrollUp, SelectNext, SelectPrevious};
use crate::store::unix_now;
use crate::theme::ActiveTheme;
use crate::ui::TEXT_DETAIL;
use crate::wording;

pub struct DecisionsView {
    project: SharedString,
    /// `None` while they are being read.
    decisions: Option<Decisions>,
    page: ScrollHandle,
    focus: FocusHandle,
}

impl EventEmitter<DismissEvent> for DecisionsView {}

impl Focusable for DecisionsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl DecisionsView {
    pub fn new(project: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            project: project.into(),
            decisions: None,
            page: ScrollHandle::new(),
            focus: cx.focus_handle(),
        }
    }

    pub fn show(&mut self, decisions: Decisions, cx: &mut Context<Self>) {
        self.decisions = Some(decisions);
        cx.notify();
    }

    #[cfg(test)]
    pub fn decisions(&self) -> Option<&Decisions> {
        self.decisions.as_ref()
    }

    fn scroll(&mut self, share: f32, cx: &mut Context<Self>) {
        page::scroll(&self.page, share);
        cx.notify();
    }

    fn render_body(&self, cx: &Context<Self>) -> AnyElement {
        let Some(Decisions { open, made }) = &self.decisions else {
            return page::message(wording::texts().reading_decisions, cx);
        };
        if open.is_empty() && made.is_empty() {
            return page::message(wording::texts().no_decisions, cx);
        }
        let now = unix_now();
        let mut parts = Vec::new();
        if !open.is_empty() {
            let lines = open.iter().map(|session| open_question(session, now, cx));
            parts.push(part(wording::texts().undecided, lines.collect(), cx));
        }
        if !made.is_empty() {
            let lines = made.iter().map(|decision| made_decision(decision, now, cx));
            parts.push(part(wording::texts().decided, lines.collect(), cx));
        }
        page::text(&self.page, parts).into_any_element()
    }
}

fn open_question(session: &Session, now: i64, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap(px(3.))
        .px(px(11.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(theme.warn_wash)
        .child(line(session.asking.clone().unwrap_or_default()))
        .child(
            div()
                .text_size(TEXT_DETAIL)
                .text_color(theme.warn)
                .child(wording::waits(session, now)),
        )
        .into_any_element()
}

/// The answer stands out: the question only says to what.
pub fn made_decision(decision: &Decision, now: i64, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap(px(3.))
        .pb(px(11.))
        .child(div().text_color(theme.dim).child(decision.question.clone()))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(wording::you_said(&decision.answer)),
        )
        .child(
            div()
                .text_size(TEXT_DETAIL)
                .text_color(theme.dim)
                .child(wording::decision_origin(decision, now)),
        )
        .into_any_element()
}

impl Render for DecisionsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context(DECISIONS)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.scroll(0.1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.scroll(-0.1, cx)))
            .on_action(cx.listener(|this, _: &ScrollDown, _, cx| this.scroll(0.8, cx)))
            .on_action(cx.listener(|this, _: &ScrollUp, _, cx| this.scroll(-0.8, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(page::header(
                self.project.clone(),
                wording::texts().decisions,
                cx,
            ))
            .child(div().flex().flex_1().min_h_0().child(self.render_body(cx)))
    }
}

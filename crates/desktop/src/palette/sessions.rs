//! Past sessions of coding agents in one project: all of them on the left, on the right what
//! was asked for and what came out of the chosen one.

use codepick_core::Session;
use gpui::{
    AnyElement, App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight,
    IntoElement, Render, Role, ScrollHandle, SharedString, Window, div, point, prelude::*, px,
};

use super::page::{self, item, line, part};
use crate::actions::{
    ContinueSession, Dismiss, SESSIONS, ScrollDown, ScrollUp, SelectNext, SelectPrevious,
};
use crate::store::unix_now;
use crate::theme::ActiveTheme;
use crate::ui::{TEXT_BODY, TEXT_DETAIL, TEXT_TITLE};
use crate::wording;

/// The user wants to go on with this one.
pub struct Resume(pub Session);

pub struct SessionsView {
    project: SharedString,
    /// `None` while they are being read.
    sessions: Option<Vec<Session>>,
    selected: usize,
    list: ScrollHandle,
    page: ScrollHandle,
    focus: FocusHandle,
}

impl EventEmitter<Resume> for SessionsView {}
impl EventEmitter<DismissEvent> for SessionsView {}

impl Focusable for SessionsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl SessionsView {
    pub fn new(project: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            project: project.into(),
            sessions: None,
            selected: 0,
            list: ScrollHandle::new(),
            page: ScrollHandle::new(),
            focus: cx.focus_handle(),
        }
    }

    pub fn show(&mut self, sessions: Vec<Session>, cx: &mut Context<Self>) {
        self.sessions = Some(sessions);
        cx.notify();
    }

    pub fn selected(&self) -> Option<&Session> {
        self.sessions.as_ref()?.get(self.selected)
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.selected != index {
            self.selected = index;
            self.page.set_offset(point(px(0.), px(0.)));
        }
        self.list.scroll_to_item(index);
        cx.notify();
    }

    fn move_by(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.sessions.as_ref().map_or(0, Vec::len) as isize;
        if count > 0 {
            self.select(
                (self.selected as isize + step).rem_euclid(count) as usize,
                cx,
            );
        }
    }

    fn scroll(&mut self, share: f32, cx: &mut Context<Self>) {
        page::scroll(&self.page, share);
        cx.notify();
    }

    fn resume(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.selected().cloned() {
            cx.emit(Resume(session));
        }
    }

    fn render_row(
        &self,
        index: usize,
        session: &Session,
        now: i64,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let selected = index == self.selected;
        let hover = theme.hover;
        let waits = session.waits(now);
        div()
            .id(("session", index))
            .role(Role::ListBoxOption)
            .aria_label(SharedString::from(session.title.clone()))
            .aria_selected(selected)
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(2.))
            .px(px(11.))
            .py(px(8.))
            .rounded(px(9.))
            .cursor_pointer()
            .when(selected, |row| row.bg(theme.selected))
            .when(!selected, |row| row.hover(|style| style.bg(hover)))
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                this.select(index, cx);
                if event.click_count() == 2 {
                    this.resume(cx);
                }
            }))
            .child(
                div()
                    .truncate()
                    .text_size(TEXT_BODY)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(session.title.clone()),
            )
            .child(
                div()
                    .truncate()
                    .text_size(TEXT_DETAIL)
                    .text_color(if waits { theme.warn } else { theme.dim })
                    .child(wording::session_origin(session, now)),
            )
            .into_any_element()
    }

    fn render_page(&self, session: &Session, cx: &Context<Self>) -> impl IntoElement + use<> {
        let mut asks: Vec<_> = session
            .asks
            .iter()
            .enumerate()
            .map(|(index, ask)| item(format!("{}.", index + 1), ask.clone(), cx))
            .collect();
        if session.turns as usize > session.asks.len() {
            asks.push(line("…"));
        }
        let lines = |texts: &[String]| texts.iter().cloned().map(line).collect();
        let files = if session.files.is_empty() {
            let note = div().text_color(cx.theme().dim);
            vec![
                note.child(wording::texts().no_files_edited)
                    .into_any_element(),
            ]
        } else {
            lines(&session.files)
        };
        let mut parts = vec![
            div()
                .text_size(TEXT_TITLE)
                .font_weight(FontWeight::SEMIBOLD)
                .child(session.title.clone())
                .into_any_element(),
            part(wording::requests(session.turns), asks, cx),
        ];
        if !session.reply.is_empty() {
            parts.push(part(
                wording::texts().result,
                vec![line(session.reply.clone())],
                cx,
            ));
        }
        if !session.commits.is_empty() {
            parts.push(part(
                wording::texts().commits_meanwhile,
                lines(&session.commits),
                cx,
            ));
        }
        parts.push(part(wording::texts().files_edited, files, cx));
        page::text(&self.page, parts)
    }

    fn render_body(&self, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let sessions = self.sessions.as_deref().unwrap_or_default();
        let Some(selected) = self.selected() else {
            let text = match self.sessions {
                None => wording::texts().reading_sessions,
                Some(_) => wording::texts().no_sessions,
            };
            return page::message(text, cx);
        };
        let now = unix_now();
        let rows = sessions.iter().enumerate();
        div()
            .flex()
            .size_full()
            .child(
                div()
                    .id("sessions")
                    .role(Role::ListBox)
                    .aria_label(wording::texts().sessions)
                    .track_scroll(&self.list)
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(2.))
                    .w(px(250.))
                    .h_full()
                    .p(px(9.))
                    .border_r_1()
                    .border_color(theme.line)
                    .children(
                        rows.map(|(index, session)| self.render_row(index, session, now, cx)),
                    ),
            )
            .child(self.render_page(selected, cx))
            .into_any_element()
    }
}

impl Render for SessionsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context(SESSIONS)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_by(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_by(-1, cx)))
            .on_action(cx.listener(|this, _: &ScrollDown, _, cx| this.scroll(0.8, cx)))
            .on_action(cx.listener(|this, _: &ScrollUp, _, cx| this.scroll(-0.8, cx)))
            .on_action(cx.listener(|this, _: &ContinueSession, _, cx| this.resume(cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(page::header(
                self.project.clone(),
                wording::texts().sessions,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(self.render_body(cx)))
    }
}

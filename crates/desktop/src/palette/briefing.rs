//! Where a project stands and how it got there: an agent's summary if there is one, below
//! it the facts it was made of.

use std::path::{Path, PathBuf};

use codepick_core::{Agent, Briefing, Project, Session};
use gpui::{
    AnyElement, App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight,
    IntoElement, Render, Role, ScrollHandle, SharedString, Window, div, prelude::*, px,
};

use super::decisions::made_decision;
use super::page::{self, item, line, part};
use crate::actions::{
    BRIEFING, Dismiss, ScrollDown, ScrollUp, SelectNext, SelectPrevious, Summarize, Understood,
};
use crate::store::unix_now;
use crate::theme::ActiveTheme;
use crate::ui::TEXT_DETAIL;
use crate::wording;

/// Commits shown; the rest is only counted.
const COMMITS: usize = 12;
/// Decisions shown.
const DECIDED: usize = 3;

pub enum BriefingEvent {
    /// Send these facts to this agent.
    Summarize(Box<Briefing>, &'static Agent),
    /// The user knows everything up to this commit.
    Understood(String),
}

pub struct BriefingView {
    path: PathBuf,
    project: SharedString,
    /// `None` while it is being put together.
    briefing: Option<Briefing>,
    /// Who would summarize.
    agent: Option<&'static Agent>,
    summarizing: bool,
    page: ScrollHandle,
    focus: FocusHandle,
}

impl EventEmitter<BriefingEvent> for BriefingView {}
impl EventEmitter<DismissEvent> for BriefingView {}

impl Focusable for BriefingView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl BriefingView {
    /// `summarizing`: whether an agent is already at it, from an earlier visit.
    pub fn new(project: &Project, summarizing: bool, cx: &mut Context<Self>) -> Self {
        Self {
            path: project.path.clone(),
            project: project.name.clone().into(),
            briefing: None,
            agent: None,
            summarizing,
            page: ScrollHandle::new(),
            focus: cx.focus_handle(),
        }
    }

    pub fn show(
        &mut self,
        briefing: Briefing,
        agent: Option<&'static Agent>,
        cx: &mut Context<Self>,
    ) {
        // A summary that was under way may have come first, and it is newer.
        self.briefing.get_or_insert(briefing);
        self.agent = agent;
        cx.notify();
    }

    pub fn is_about(&self, project: &Path) -> bool {
        self.path == project
    }

    /// With the new summary, or as it was if there is none.
    pub fn summarized(&mut self, briefing: Option<Briefing>, cx: &mut Context<Self>) {
        self.summarizing = false;
        if let Some(new) = briefing {
            match &mut self.briefing {
                // The facts shown may be newer than those that were summarized.
                Some(shown) => shown.summary = new.summary,
                None => self.briefing = Some(new),
            }
            page::scroll(&self.page, f32::MIN);
        }
        cx.notify();
    }

    #[cfg(test)]
    pub fn briefing(&self) -> Option<&Briefing> {
        self.briefing.as_ref()
    }

    #[cfg(test)]
    pub fn is_summarizing(&self) -> bool {
        self.summarizing
    }

    fn summarize(&mut self, cx: &mut Context<Self>) {
        // One at a time: it costs the user's quota.
        if self.summarizing {
            return;
        }
        if let (Some(briefing), Some(agent)) = (&self.briefing, self.agent) {
            self.summarizing = true;
            cx.emit(BriefingEvent::Summarize(Box::new(briefing.clone()), agent));
            cx.notify();
        }
    }

    fn understood(&mut self, cx: &mut Context<Self>) {
        // The commit shown here, not what an agent may have added meanwhile.
        if let Some(head) = self.briefing.as_ref().and_then(Briefing::head) {
            cx.emit(BriefingEvent::Understood(head.to_owned()));
        }
    }

    fn scroll(&mut self, share: f32, cx: &mut Context<Self>) {
        page::scroll(&self.page, share);
        cx.notify();
    }

    /// Who wrote the summary, or what would be sent to whom.
    fn note(&self, briefing: &Briefing) -> String {
        match (&briefing.summary, self.agent) {
            (_, Some(agent)) if self.summarizing => wording::summarizing(agent),
            (Some(summary), _) => {
                wording::summary_origin(summary, briefing.is_outdated(), unix_now())
            }
            (None, Some(agent)) => wording::summary_offer(agent),
            (None, None) => wording::texts().no_summarizer.to_owned(),
        }
    }
}

fn summary_parts(briefing: &Briefing, cx: &App) -> Vec<AnyElement> {
    let Some(summary) = &briefing.summary else {
        return Vec::new();
    };
    let text = &summary.text;
    let one = |title, text: &String| (title, vec![text.clone()], false);
    let many = |title, texts: &Vec<String>| (title, texts.clone(), true);
    [
        one(wording::texts().next_step, &text.next),
        one(wording::texts().goal, &text.goal),
        one(wording::texts().standing, &text.state),
        many(wording::texts().changed, &text.changed),
        one(wording::texts().why, &text.why),
        many(wording::texts().open_points, &text.open),
        many(wording::texts().check, &text.check),
    ]
    .into_iter()
    .filter(|(_, texts, _)| texts.iter().any(|text| !text.is_empty()))
    .map(|(title, texts, listed)| {
        let lines = texts.into_iter().map(|text| {
            if listed {
                item("•", text, cx)
            } else {
                line(text)
            }
        });
        part(title, lines.collect(), cx)
    })
    .collect()
}

/// Where the editor's storage or Git says the user left off, if it says anything.
fn continuation_part(briefing: &Briefing, cx: &App) -> Option<AnyElement> {
    let continuation = &briefing.continuation;
    let file = continuation.file.as_ref()?;
    let name = file
        .strip_prefix(&briefing.path)
        .unwrap_or(file)
        .to_string_lossy();
    let text = (wording::texts().left_off_in)(&name, continuation.line, &continuation.source);
    Some(part(wording::texts().left_off, vec![line(text)], cx))
}

fn commit_parts(briefing: &Briefing, cx: &App) -> Option<AnyElement> {
    let theme = cx.theme();
    let state = briefing.state.as_ref()?;
    let commits = &state.recent;
    if commits.is_empty() {
        return None;
    }
    let mut lines: Vec<_> = commits
        .iter()
        .take(COMMITS)
        .map(|commit| {
            let (who, color, wash) = if commit.by_agent {
                (wording::texts().by_agent, theme.warn, theme.warn_wash)
            } else {
                (wording::texts().by_person, theme.dim, theme.hover)
            };
            div()
                .flex()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .justify_center()
                        .w(px(54.))
                        .h(px(20.))
                        .rounded(px(5.))
                        .bg(wash)
                        .text_size(TEXT_DETAIL)
                        .text_color(color)
                        .child(who),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(commit.subject.clone())
                        .when(!commit.why.is_empty(), |text| {
                            text.child(div().text_color(theme.dim).child(commit.why.clone()))
                        }),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(TEXT_DETAIL)
                        .text_color(theme.dim)
                        .child(format!("+{} −{}", commit.added, commit.removed)),
                )
                .into_any_element()
        })
        .collect();
    if commits.len() > COMMITS {
        lines.push(line(wording::more(commits.len() - COMMITS)));
    }
    let title = wording::commits(commits.len(), state.capped, state.since_understood);
    Some(part(title, lines, cx))
}

/// The newest ones of the sessions shown here; all are on their own page.
fn decision_part(briefing: &Briefing, now: i64, cx: &App) -> Option<AnyElement> {
    let sessions = briefing.sessions.iter();
    let mut made: Vec<_> = sessions.flat_map(|session| &session.decisions).collect();
    made.sort_by_key(|decision| std::cmp::Reverse(decision.at));
    made.truncate(DECIDED);
    let lines: Vec<_> = made.iter().map(|d| made_decision(d, now, cx)).collect();
    (!lines.is_empty()).then(|| part(wording::texts().last_decided, lines, cx))
}

fn session_part(session: &Session, now: i64, cx: &App) -> AnyElement {
    let origin = wording::session_origin(session, now);
    let mut lines = vec![
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .child(session.title.clone())
            .into_any_element(),
    ];
    if let Some(ask) = session.asks.last() {
        lines.push(line(wording::you_said(ask)));
    }
    if !session.reply.is_empty() {
        lines.push(line(wording::agent_said(&session.reply)));
    }
    part(origin, lines, cx)
}

impl Render for BriefingView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let body = match &self.briefing {
            None => page::message(wording::texts().reading_state, cx),
            Some(briefing) => {
                let mut parts = summary_parts(briefing, cx);
                parts.extend(continuation_part(briefing, cx));
                let now = unix_now();
                parts.extend(decision_part(briefing, now, cx));
                parts.extend(commit_parts(briefing, cx));
                let sessions = briefing.sessions.iter();
                parts.extend(sessions.map(|session| session_part(session, now, cx)));
                if parts.is_empty() {
                    page::message(wording::texts().nothing_new, cx)
                } else {
                    page::text(&self.page, parts).into_any_element()
                }
            }
        };
        let note = self.briefing.as_ref().map(|briefing| {
            div()
                .id("summary-note")
                .role(Role::Status)
                .flex_none()
                .px(px(20.))
                .py(px(10.))
                .border_t_1()
                .border_color(theme.line)
                .bg(theme.details)
                .text_size(TEXT_DETAIL)
                .text_color(theme.dim)
                .child(self.note(briefing))
        });
        div()
            .key_context(BRIEFING)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.scroll(0.1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.scroll(-0.1, cx)))
            .on_action(cx.listener(|this, _: &ScrollDown, _, cx| this.scroll(0.8, cx)))
            .on_action(cx.listener(|this, _: &ScrollUp, _, cx| this.scroll(-0.8, cx)))
            .on_action(cx.listener(|this, _: &Summarize, _, cx| this.summarize(cx)))
            .on_action(cx.listener(|this, _: &Understood, _, cx| this.understood(cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(page::header(
                self.project.clone(),
                wording::texts().briefing,
                cx,
            ))
            .child(div().flex().flex_1().min_h_0().child(body))
            .children(note)
    }
}

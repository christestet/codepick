use std::path::Path;

use codepick_core::{Kind, Level, Project};
use gpui::{App, FontWeight, IntoElement, Role, SharedString, Stateful, div, prelude::*, px};

use crate::actions::{NUMBERED, OpenResult};
use crate::assets::Icon;
use crate::store::{Inspection, Item};
use crate::theme::ActiveTheme;
use crate::ui::{KeyCaps, TEXT_DETAIL, TEXT_TITLE, badge};
use crate::wording;

pub fn heading(text: &'static str, cx: &App) -> impl IntoElement + use<> {
    div()
        .h(px(35.))
        .px(px(14.))
        .pt(px(12.))
        .text_size(TEXT_DETAIL)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().dim)
        .child(text)
}

/// One project. The caller adds what a click does.
pub fn project_row(
    item: &Item,
    hit: usize,
    selected: bool,
    now: i64,
    home: Option<&Path>,
    cx: &App,
) -> Stateful<gpui::Div> {
    let theme = cx.theme();
    let project: &Project = &item.project;
    let session = item.session.as_ref();
    let (state, state_color) = match (session.filter(|s| s.waits(now)), &item.inspection) {
        (Some(session), _) => (Some(wording::waits(session, now)), theme.warn),
        (None, Inspection::Known(state)) => {
            let color = match state.level {
                Level::Review => theme.warn,
                Level::Dirty | Level::Unpushed => theme.accent,
                Level::Clean => theme.dim,
            };
            (Some(wording::state(state, now)), color)
        }
        (None, Inspection::Failed(_)) => (
            Some(wording::texts().state_unreadable.to_owned()),
            theme.warn,
        ),
        (None, Inspection::Pending | Inspection::NoRepository) => {
            (session.map(|s| wording::session_origin(s, now)), theme.dim)
        }
    };
    let state = state.filter(|text| !text.is_empty());
    let memo = wording::memo(item.memo());
    let spoken = [memo.as_deref(), state.as_deref()];
    let spoken: Vec<_> = spoken.into_iter().flatten().collect();
    let mark = if project.pinned() {
        badge(Icon::Star, theme.warn, theme.warn_wash)
    } else {
        let icon = match project.kind {
            Kind::Folder => Icon::Folder,
            Kind::Workspace => Icon::Workspace,
        };
        badge(icon, theme.accent, theme.accent_wash)
    };
    let (hover, clear) = (theme.hover, gpui::transparent_black());
    let name: SharedString = project.name.clone().into();
    let opener = project.opener.as_ref();
    let opener = opener.map(|opener| SharedString::from(opener.name().to_owned()));

    div()
        .id(("project", hit))
        .debug_selector(|| format!("project-{hit}"))
        .role(Role::ListBoxOption)
        .aria_label(name.clone())
        .aria_description(spoken.join(" · "))
        .aria_selected(selected)
        // The list measures its entries, it does not stretch them.
        .w_full()
        .flex()
        .items_center()
        .gap(px(13.))
        .h(px(56.))
        .px(px(13.))
        .rounded(px(11.))
        .border_1()
        .border_color(if selected { theme.selected_line } else { clear })
        .bg(if selected { theme.selected } else { clear })
        .when(!selected, |row| row.hover(|style| style.bg(hover)))
        .cursor_pointer()
        .child(mark)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(9.))
                        .child(
                            div()
                                .flex_none()
                                .max_w(px(300.))
                                .truncate()
                                .text_size(TEXT_TITLE)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(name),
                        )
                        .child(
                            // The path gives way before the name does.
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(TEXT_DETAIL)
                                .text_color(theme.dim)
                                .child(wording::short_path(&project.path, home)),
                        ),
                )
                .when(!spoken.is_empty(), |text| {
                    text.child(
                        // A long note gives way before the state does.
                        div()
                            .flex()
                            .text_size(TEXT_DETAIL)
                            .when(memo.is_some() && state.is_some(), |line| line.gap(px(9.)))
                            .children(memo.map(|text| div().min_w(px(60.)).truncate().child(text)))
                            .children(state.map(|text| {
                                div()
                                    .flex_shrink_0()
                                    .max_w_full()
                                    .truncate()
                                    .text_color(state_color)
                                    .child(text)
                            })),
                    )
                }),
        )
        .child(
            div()
                .flex_none()
                .text_size(TEXT_DETAIL)
                .text_color(theme.dim)
                .children(opener),
        )
        .when(hit < NUMBERED, |row| {
            row.child(KeyCaps::of(&OpenResult(hit), cx))
        })
}

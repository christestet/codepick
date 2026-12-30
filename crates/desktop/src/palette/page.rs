//! What all pages have in common. A page takes the place of the list, has the focus while it
//! is open, and tells the palette with events what the user wants.

use gpui::{
    AnyElement, App, Entity, FontWeight, IntoElement, MouseButton, Pixels, Role, ScrollHandle,
    SharedString, Window, div, point, prelude::*, px,
};
use gpui_base::input::{Input, InputAccessibility, InputState};

use crate::theme::ActiveTheme;
use crate::ui::{TEXT_BODY, TEXT_DETAIL, TEXT_TITLE};

/// What it is about, and what kind of page. Moves the window, as there is no title bar.
pub fn header(project: SharedString, kind: &'static str, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    div()
        .id("page-header")
        .flex()
        .flex_none()
        .items_baseline()
        .gap(px(9.))
        .h(px(64.))
        .pt(px(22.))
        .px(px(20.))
        .border_b_1()
        .border_color(theme.line)
        .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
        .child(
            div()
                .text_size(TEXT_TITLE)
                .font_weight(FontWeight::SEMIBOLD)
                .child(project),
        )
        .child(
            div()
                .text_size(TEXT_DETAIL)
                .text_color(theme.dim)
                .child(kind),
        )
}

/// The part to read, which scrolls.
pub fn text(scroll: &ScrollHandle, parts: Vec<AnyElement>) -> impl IntoElement + use<> {
    div()
        .id("page-text")
        .debug_selector(|| "page-text".into())
        .track_scroll(scroll)
        .overflow_y_scroll()
        .flex_1()
        .min_w_0()
        .h_full()
        .px(px(20.))
        .py(px(16.))
        .text_size(TEXT_BODY)
        .child(div().flex().flex_col().gap(px(16.)).children(parts))
}

/// Instead of the text, in the middle.
pub fn message(text: &'static str, cx: &App) -> AnyElement {
    div()
        .flex()
        .size_full()
        .items_center()
        .justify_center()
        .text_size(TEXT_TITLE)
        .text_color(cx.theme().dim)
        .child(text)
        .into_any_element()
}

pub fn part(title: impl Into<SharedString>, lines: Vec<AnyElement>, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(
            div()
                .text_size(TEXT_DETAIL)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().dim)
                .child(title.into()),
        )
        .children(lines)
        .into_any_element()
}

/// One line to be typed, see [`field`].
pub fn input(
    text: &str,
    example: &'static str,
    label: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    cx.new(|cx| {
        let mut input = InputState::new(window, cx);
        input.set_placeholder(example, window, cx);
        input.set_accessibility(
            InputAccessibility::new(Some(Role::TextInput)).with_label(Some(label.into())),
        );
        // Goes on where the text ends.
        input.insert(text.to_owned(), window, cx);
        input
    })
}

pub fn field(input: &Entity<InputState>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .px(px(11.))
        .py(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme.selected_line)
        .bg(theme.details)
        .child(Input::new(input))
        .into_any_element()
}

pub fn line(text: impl Into<SharedString>) -> AnyElement {
    div().child(text.into()).into_any_element()
}

/// A line whose text stays clear of the number or bullet before it.
pub fn item(mark: impl Into<SharedString>, text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .flex()
        .gap(px(8.))
        .child(
            div()
                .flex_none()
                .min_w(px(12.))
                .text_color(cx.theme().dim)
                .child(mark.into()),
        )
        .child(div().flex_1().min_w_0().child(text.into()))
        .into_any_element()
}

/// Moves by a share of the visible height, down if positive.
pub fn scroll(handle: &ScrollHandle, share: f32) {
    let step: Pixels = handle.bounds().size.height * share;
    let lowest = -handle.max_offset().y;
    let y = (handle.offset().y - step).clamp(lowest, px(0.));
    handle.set_offset(point(px(0.), y));
}

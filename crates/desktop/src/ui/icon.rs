use gpui::{Div, Hsla, Pixels, Svg, div, prelude::*, px, svg};

use crate::assets::Icon;

pub fn icon(icon: Icon, size: Pixels, color: Hsla) -> Svg {
    svg()
        .path(icon.path())
        .size(size)
        .flex_none()
        .text_color(color)
}

/// An icon on a soft square, at the start of a row.
pub fn badge(symbol: Icon, color: Hsla, wash: Hsla) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(36.))
        .rounded(px(9.))
        .bg(wash)
        .child(icon(symbol, px(18.), color))
}

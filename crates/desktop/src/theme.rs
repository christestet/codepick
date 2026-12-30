//! Colours by role. Views never name a colour themselves.

use gpui::{App, Global, Hsla, Rgba, WindowAppearance, rgb};
use gpui_base::ThemeAppearance;

#[derive(Clone, Debug)]
pub struct Theme {
    pub base: Hsla,
    pub ink: Hsla,
    pub dim: Hsla,
    pub accent: Hsla,
    /// Something needs a look.
    pub warn: Hsla,
    pub line: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub selected_line: Hsla,
    pub key: Hsla,
    pub key_line: Hsla,
    pub accent_wash: Hsla,
    pub warn_wash: Hsla,
    pub details: Hsla,
    pub footer: Hsla,
    pub menu: Hsla,
}

impl Global for Theme {}

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

impl Theme {
    /// Takes over the desktop's light or dark choice, also for the text field.
    pub fn install(appearance: WindowAppearance, cx: &mut App) {
        let dark = matches!(
            appearance,
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let theme = if dark { Self::dark() } else { Self::light() };

        let base = gpui_base::Theme::global_mut(cx);
        base.appearance = if dark {
            ThemeAppearance::Dark
        } else {
            ThemeAppearance::Light
        };
        let colors = &mut base.tokens.colors;
        colors.background = theme.base;
        colors.foreground = theme.ink;
        colors.muted_foreground = theme.dim;
        colors.primary = theme.accent;
        colors.ring = theme.accent;
        colors.selection = theme.accent.opacity(0.3);

        cx.set_global(theme);
        cx.refresh_windows();
    }

    fn light() -> Self {
        Self::from(rgb(0xffffff), rgb(0x2e3436), rgb(0xffffff))
    }

    fn dark() -> Self {
        Self::from(rgb(0x1e1e20), rgb(0xffffff), rgb(0x29292d))
    }

    /// Both variants follow from background and text, with the recipe of `style.css`.
    fn from(base: Rgba, ink: Rgba, menu: Rgba) -> Self {
        let wash = |color: u32, alpha: f32| Hsla::from(rgb(color)).opacity(alpha);
        let text = Hsla::from(ink);
        Self {
            base: base.into(),
            ink: text,
            dim: text.opacity(0.76),
            accent: mix(rgb(0x7575ff), ink, 0.38),
            warn: mix(rgb(0xf5a629), ink, 0.58),
            line: text.opacity(0.12),
            hover: text.opacity(0.06),
            selected: wash(0x7878f8, 0.17),
            selected_line: wash(0x8283ff, 0.26),
            key: text.opacity(0.045),
            key_line: text.opacity(0.13),
            accent_wash: wash(0x7e7cff, 0.15),
            warn_wash: wash(0xeba535, 0.17),
            details: wash(0x7777ef, 0.055),
            footer: text.opacity(0.025),
            menu: menu.into(),
        }
    }
}

fn mix(from: Rgba, to: Rgba, share: f32) -> Hsla {
    let blend = |a: f32, b: f32| a + (b - a) * share;
    Rgba {
        r: blend(from.r, to.r),
        g: blend(from.g, to.g),
        b: blend(from.b, to.b),
        a: 1.,
    }
    .into()
}

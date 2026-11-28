//! Bridge between the family palette and GPUI Kit's global theme.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::theme::Theme;
use gpui_kit::{App, Window, px};

use crate::overrides::Overrides;
use crate::palette::ThemeConfig;
use crate::preferences::ThemePreference;
use crate::system;
use crate::tokens;

/// Installs the embedded family theme on a window.
pub fn install(window: &mut Window, cx: &mut App, overrides: &Overrides) -> Result<(), String> {
    let config = ThemeConfig::embedded()?;
    apply(
        ThemePreference::System,
        &config,
        overrides,
        Some(window),
        cx,
    )
}

/// Applies a theme document, the product preference and application overrides.
///
/// Typography, radii and focus treatment are shared by every family member.
/// The dark palette comes from the document; the light scheme keeps the
/// framework surfaces until a family light document is authored.
pub fn apply(
    preference: ThemePreference,
    config: &ThemeConfig,
    overrides: &Overrides,
    window: Option<&Window>,
    cx: &mut App,
) -> Result<(), String> {
    let appearance = window
        .map(Window::appearance)
        .unwrap_or_else(|| cx.window_appearance());
    let mode = preference.mode(appearance);
    if cx.theme().mode != mode {
        Theme::change(mode, None, cx);
    }

    let look = system::look();
    let palette = config.resolve(overrides)?;

    Theme::update(cx, |theme| {
        theme.font_size = px(look.rem_size);
        if let Some(family) = &look.font_family {
            theme.font_family = family.as_str().into();
        }
        theme.radius = px(tokens::RADIUS_CONTROL);
        theme.radius_lg = px(tokens::RADIUS_SURFACE);
        theme.focus_ring = tokens::FOCUS_RING;
        theme.shadow = tokens::SHADOW;

        if theme.is_dark() {
            let colors = palette.to_theme_color();
            theme.colors = colors;
            // Inputs and text areas paint their own surface from the highlight
            // theme, which the framework keeps near black; put it on the same
            // control fill the rest of the window uses.
            let highlight = std::sync::Arc::make_mut(&mut theme.highlight_theme);
            highlight.style.editor_background = Some(colors.secondary);
            highlight.style.editor_foreground = Some(colors.foreground);
        }
    });

    Ok(())
}

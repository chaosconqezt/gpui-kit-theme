//! Application-facing semantic roles built from the family palette.
//!
//! Row rendering lives in [`crate::list`]: active panes paint an opaque accent
//! cursor, inactive panes use [`crate::list::INACTIVE_CURSOR_OPACITY`] over
//! `palette.content`, and marks colour the item name without a side strip.

use gpui_kit::{Background, Hsla, Rgba, linear_color_stop, linear_gradient};

use crate::color::{contrast_ratio, mix_towards, text_on, text_on_preferred, with_lightness};
use crate::palette::Palette;

/// Hover: content mixed 4 % towards text — a subtle hint rather than a second selection.
const HOVER_TINT: f32 = 0.04;

/// Minimum contrast of the mark name against the content backing.
const MIN_TEXT_CONTRAST: f32 = 4.5;

/// Flags describing one list or menu row: cursor, mark, hover and pane activation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowLook {
    pub cursor: bool,
    pub marked: bool,
    pub hover: bool,
    pub active: bool,
}

/// The two activation states of the custom family title bar.
///
/// Active windows paint [`Palette::title_bar`], inactive windows step back to
/// [`Palette::chrome`] and mute the caption text — matching Windows Explorer.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TitleBarLook {
    /// Fill of the whole caption.
    pub background: Hsla,
    /// The window title and the app name.
    pub foreground: Hsla,
    /// The separator and the secondary caption text.
    pub muted: Hsla,
}

/// Resolves the title bar colors for one activation state.
pub fn title_bar_look(palette: &Palette, active: bool) -> TitleBarLook {
    if active {
        TitleBarLook {
            background: palette.title_bar,
            foreground: text_on_preferred(palette.title_bar, palette.text),
            muted: text_on_preferred(palette.title_bar, palette.text_muted),
        }
    } else {
        TitleBarLook {
            background: palette.chrome,
            foreground: palette.text_muted,
            muted: palette.text_muted,
        }
    }
}

/// Caption fill: a faint vertical gradient over the look's own colour — a touch
/// darker at the top edge, the role's colour at the bottom edge.
pub fn title_bar_background(look: &TitleBarLook) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(with_lightness(look.background, TITLE_BAR_BEND), 0.),
        linear_color_stop(look.background, 1.),
    )
}

const TITLE_BAR_BEND: f32 = -0.03;

/// The outer 1 px edge of a window (`DWMWA_BORDER_COLOR` on Windows).
pub fn window_border(palette: &Palette) -> Hsla {
    let step = if palette.window.l < 0.5 {
        0.015
    } else {
        -0.015
    };
    with_lightness(palette.border, step)
}

/// Opaque accent fill of the active cursor row.
pub fn cursor_background(palette: &Palette, _active: bool) -> Hsla {
    palette.accent.alpha(1.0)
}

/// Readable foreground on an opaque cursor fill.
pub fn cursor_foreground(palette: &Palette) -> Hsla {
    text_on_preferred(cursor_background(palette, true), palette.row_selected_text)
}

/// Neutral hover backing: content mixed towards text by [`HOVER_TINT`].
pub fn hover_background(palette: &Palette) -> Hsla {
    mix_towards(palette.content, palette.text, HOVER_TINT)
}

/// Translucent accent backing for an active picker, palette, completion or form row
/// where the row's own foreground remains legible over the surface.
pub fn soft_accent_background(palette: &Palette) -> Hsla {
    cursor_background(palette, true).opacity(crate::list::INACTIVE_CURSOR_OPACITY)
}

/// Alpha weight of the accent over the window surface for opaque text selection.
const TEXT_SELECTION_ALPHA: f32 = 0.45;

/// Opaque composite of `palette.accent` over `palette.window` for text selection spans.
pub fn text_selection_background(palette: &Palette) -> Hsla {
    let fg = Rgba::from(palette.accent.opacity(TEXT_SELECTION_ALPHA));
    let bg = Rgba::from(palette.window);
    Hsla::from(Rgba {
        r: fg.r * fg.a + bg.r * (1.0 - fg.a),
        g: fg.g * fg.a + bg.g * (1.0 - fg.a),
        b: fg.b * fg.a + bg.b * (1.0 - fg.a),
        a: 1.0,
    })
}

/// Marked item name colour outside the cursor (danger hue adjusted for contrast on `content`).
pub fn mark_color(palette: &Palette) -> Hsla {
    readable_on(palette.danger, palette.content, MIN_TEXT_CONTRAST)
}

/// Underline of the active pane header.
pub fn pane_header_underline(palette: &Palette) -> Hsla {
    palette.accent
}

/// Folder icon color.
pub fn folder_icon(palette: &Palette) -> Hsla {
    palette.folder
}

/// File icon color.
pub fn file_icon(palette: &Palette) -> Hsla {
    palette.text_muted
}

fn readable_on(color: Hsla, fill: Hsla, min_contrast: f32) -> Hsla {
    if contrast_ratio(color, fill) >= min_contrast {
        return color;
    }

    let direction = if fill.l < 0.5 { 1.0 } else { -1.0 };
    for step in 1..=20 {
        let candidate = with_lightness(color, direction * 0.03 * step as f32);
        if contrast_ratio(candidate, fill) >= min_contrast {
            return candidate;
        }
    }
    text_on(fill)
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::theme::ThemeMode;
    use gpui_kit::{Hsla, rgb};

    use super::*;
    use crate::color::{contrast_ratio, delta_e2000};
    use crate::palette::{Palette, palette_with};

    fn palettes() -> Vec<(&'static str, Palette)> {
        let accent = Hsla::from(rgb(0xEA_00_5E));
        [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")]
            .into_iter()
            .map(|(mode, name)| {
                let palette = palette_with(accent, mode).expect("family palette with accent");
                (name, palette)
            })
            .collect()
    }

    #[test]
    fn mark_name_is_readable_and_not_the_body_text() {
        for (mode, palette) in palettes() {
            let mark = mark_color(&palette);
            let contrast = contrast_ratio(mark, palette.content);
            assert!(
                contrast >= 4.5,
                "{mode}: контраст имени отметки {contrast:.2} < 4.5"
            );
            let distance = delta_e2000(mark, palette.text);
            assert!(
                distance >= 20.0,
                "{mode}: отметка не отличается от обычного текста, ΔE {distance:.1}"
            );
        }
    }

    #[test]
    fn active_title_bar_is_its_own_step_and_inactive_returns_to_chrome() {
        for (mode, palette) in palettes() {
            let active = title_bar_look(&palette, true);
            let inactive = title_bar_look(&palette, false);

            assert_eq!(active.background, palette.title_bar, "{mode}: активный фон");
            assert_ne!(
                active.background, palette.chrome,
                "{mode}: заголовок слился с шапкой"
            );
            assert_eq!(
                inactive.background, palette.chrome,
                "{mode}: неактивное окно не вернулось к шапке"
            );
            assert_eq!(inactive.foreground, palette.text_muted);

            for (label, look) in [("активный", active), ("неактивный", inactive)]
            {
                let title = contrast_ratio(look.foreground, look.background);
                let muted = contrast_ratio(look.muted, look.background);
                assert!(
                    title >= 4.5,
                    "{mode}/{label}: текст заголовка {title:.2} < 4.5"
                );
                assert!(
                    muted >= 4.5,
                    "{mode}/{label}: приглушённый текст заголовка {muted:.2} < 4.5"
                );
            }
        }
    }

    #[test]
    fn hover_is_a_hint_not_a_state() {
        for (mode, palette) in palettes() {
            let hover = hover_background(&palette);
            let step = delta_e2000(hover, palette.content);
            assert!(step >= 1.5, "{mode}: ховер невидим, ΔE {step:.2}");
            assert!(step <= 8.0, "{mode}: ховер слишком громкий, ΔE {step:.2}");
        }
    }
}

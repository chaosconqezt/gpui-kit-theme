//! Family list-row colours and row container.
//!
//! Cursor and mark remain application state. The active cursor owns the opaque
//! accent fill; an inactive cursor uses that same colour once at
//! [`INACTIVE_CURSOR_OPACITY`] over `palette.content`. A mark colours the item
//! name (including under either cursor via `palette.mark_on_cursor`), with no
//! mark strip or reserved slot.

use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::{Div, Hsla};

use crate::Palette;
use crate::checks::{MARK_TEXT_MIN_DELTA_E, TEXT_MIN_CONTRAST};
use crate::color::{contrast_ratio, delta_e2000, text_on};
use crate::roles::{self, RowLook};
use crate::tokens::ROW_HEIGHT;

/// Single alpha multiplier for an inactive pane's cursor fill.
///
/// Paint this fill once over `palette.content`; do not fade the row again.
pub const INACTIVE_CURSOR_OPACITY: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Fill {
    Content,
    Hover,
    Cursor { opacity: f32 },
}

fn fill_kind(cursor: bool, hover: bool, active: bool) -> Fill {
    if cursor {
        let opacity = if active { 1.0 } else { INACTIVE_CURSOR_OPACITY };
        Fill::Cursor { opacity }
    } else if hover {
        Fill::Hover
    } else {
        Fill::Content
    }
}

/// A basic, full-width table row with the family row pitch and inset.
pub fn table_row(palette: &Palette, background: Hsla) -> Div {
    h_flex()
        .w_full()
        .h(ROW_HEIGHT)
        .px_2()
        .items_center()
        .bg(background)
        .text_color(palette.text)
}

/// Row fill to paint over the caller's `palette.content` surface.
///
/// Cursor beats hover; marks never fill a row. The inactive cursor is already
/// translucent and must not be faded again.
pub fn row_background(look: RowLook, palette: &Palette) -> Hsla {
    match fill_kind(look.cursor, look.hover, look.active) {
        Fill::Content => palette.content,
        Fill::Hover => roles::hover_background(palette),
        Fill::Cursor { opacity } => roles::cursor_background(palette, true).opacity(opacity),
    }
}

/// Ordinary text on the row; application-specific muted columns remain caller-owned.
pub fn row_foreground(look: RowLook, palette: &Palette) -> Hsla {
    if look.cursor && !look.active {
        background_on_content(look, palette)
            .map(|fill| {
                let preferred = palette.text;
                let readable = (0.0..=1.0).contains(&preferred.a)
                    && contrast_ratio(fill.blend(preferred), fill) >= TEXT_MIN_CONTRAST;
                if readable || high_contrast(palette) {
                    preferred
                } else {
                    text_on(fill)
                }
            })
            .unwrap_or(palette.text)
    } else if look.cursor {
        roles::cursor_foreground(palette)
    } else {
        palette.text
    }
}

/// File-name text for a row, including a mark under either cursor.
pub fn row_name_foreground(look: RowLook, palette: &Palette) -> Hsla {
    if look.cursor && look.marked {
        marked_cursor_name(look, palette)
    } else if look.cursor {
        row_foreground(look, palette)
    } else if look.marked {
        roles::mark_color(palette)
    } else {
        palette.text
    }
}

fn high_contrast(palette: &Palette) -> bool {
    palette.mark_on_cursor.is_none()
}

fn marked_cursor_name(look: RowLook, palette: &Palette) -> Hsla {
    let plain = row_foreground(look, palette);
    let Some(fill) = background_on_content(look, palette) else {
        return palette.mark_on_cursor.unwrap_or(plain);
    };
    let readable = |color: Hsla| {
        (0.0..=1.0).contains(&color.a)
            && contrast_ratio(fill.blend(color), fill) >= TEXT_MIN_CONTRAST
    };

    let Some(preferred) = palette.mark_on_cursor else {
        return palette.text;
    };
    if !preferred.h.is_finite()
        || !preferred.s.is_finite()
        || !(0.0..=1.0).contains(&preferred.l)
        || !(0.0..=1.0).contains(&preferred.a)
        || !(0.0..=1.0).contains(&plain.a)
    {
        return plain;
    }

    let visible_plain = fill.blend(plain);
    if readable(preferred)
        && delta_e2000(fill.blend(preferred), visible_plain) >= MARK_TEXT_MIN_DELTA_E
    {
        return preferred;
    }
    let mut nearest_distinct: Option<(Hsla, f32)> = None;
    let mut best_readable: Option<(Hsla, f32)> = None;
    for lightness in std::iter::once(preferred.l).chain((0..=100).map(|step| step as f32 / 100.0)) {
        let candidate = Hsla {
            l: lightness,
            ..preferred
        };
        if !readable(candidate) {
            continue;
        }
        let distance = delta_e2000(fill.blend(candidate), visible_plain);
        if !distance.is_finite() {
            continue;
        }
        if best_readable.is_none_or(|(_, best)| distance > best) {
            best_readable = Some((candidate, distance));
        }
        let adjustment = (lightness - preferred.l).abs();
        if distance >= MARK_TEXT_MIN_DELTA_E
            && nearest_distinct.is_none_or(|(_, nearest)| adjustment < nearest)
        {
            nearest_distinct = Some((candidate, adjustment));
        }
    }
    nearest_distinct
        .map(|(color, _)| color)
        .or_else(|| best_readable.map(|(color, _)| color))
        .unwrap_or(plain)
}

/// The row fill as an opaque colour, if its backing is known.
pub(crate) fn background_on_content(look: RowLook, palette: &Palette) -> Option<Hsla> {
    let fill = row_background(look, palette);
    if !(0.0..=1.0).contains(&fill.a) {
        return None;
    }
    if fill.a == 1.0 {
        Some(fill)
    } else if palette.content.a == 1.0 {
        Some(palette.content.blend(fill))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::theme::ThemeMode;
    use gpui_kit::{Hsla, Rgba, rgb};

    use super::*;
    use crate::palette::palette_with;

    fn look(cursor: bool, marked: bool, hover: bool, active: bool) -> RowLook {
        RowLook {
            cursor,
            marked,
            hover,
            active,
        }
    }

    #[test]
    fn cursor_priority_and_single_inactive_opacity() {
        assert_eq!(fill_kind(true, false, true), Fill::Cursor { opacity: 1.0 });
        assert_eq!(
            fill_kind(true, true, false),
            Fill::Cursor {
                opacity: INACTIVE_CURSOR_OPACITY
            }
        );
        assert_eq!(fill_kind(false, false, true), Fill::Content);
        assert_eq!(fill_kind(false, false, false), Fill::Content);
        assert_eq!(fill_kind(false, true, true), Fill::Hover);
        assert_eq!(fill_kind(false, true, false), Fill::Hover);
    }

    #[test]
    fn mark_never_adds_fill_and_inactive_cursor_uses_single_opacity() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let palette = palette_with(Hsla::from(rgb(0x00_78_D4)), mode).unwrap();
            let active = look(true, false, false, true);
            let inactive = look(true, false, false, false);
            let marked = look(false, true, false, true);

            assert_eq!(row_background(active, &palette), palette.accent.alpha(1.0));
            assert_eq!(
                row_background(inactive, &palette).a,
                INACTIVE_CURSOR_OPACITY
            );
            assert_eq!(row_background(marked, &palette), palette.content);
        }
    }

    #[test]
    fn inactive_fill_is_composited_over_content_before_measurement() {
        let palette = palette_with(Hsla::from(rgb(0x00_78_D4)), ThemeMode::Dark).unwrap();
        let look = look(true, false, false, false);
        let source = Rgba::from(row_background(look, &palette));
        let base = Rgba::from(palette.content);
        let visible = Rgba::from(background_on_content(look, &palette).unwrap());
        for (actual, foreground, background) in [
            (visible.r, source.r, base.r),
            (visible.g, source.g, base.g),
            (visible.b, source.b, base.b),
        ] {
            let expected =
                foreground * INACTIVE_CURSOR_OPACITY + background * (1.0 - INACTIVE_CURSOR_OPACITY);
            assert!((actual - expected).abs() < 0.0001);
        }
        assert!((visible.a - 1.0).abs() < 0.0001);
    }

    #[test]
    fn inactive_cursor_text_reads_on_the_composited_fill() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            for accent in [0xEA_00_5E, 0x00_78_D4, 0xF2_B7_05, 0x00_A8_6B] {
                let palette = palette_with(Hsla::from(rgb(accent)), mode).unwrap();
                let plain = look(true, false, false, false);
                let fill = background_on_content(plain, &palette).unwrap();
                let name = fill.blend(row_name_foreground(plain, &palette));
                let contrast = crate::color::contrast_ratio(name, fill);
                assert!(contrast >= 4.5, "{mode:?} {accent:06X}: {contrast}");
            }
        }
    }

    #[test]
    fn inactive_text_accounts_for_a_translucent_preferred_color() {
        let mut palette = palette_with(Hsla::from(rgb(0x00_78_D4)), ThemeMode::Dark).unwrap();
        palette.text.a = 0.1;
        let state = look(true, false, false, false);
        let fill = background_on_content(state, &palette).unwrap();
        let displayed = fill.blend(row_foreground(state, &palette));
        assert!(crate::color::contrast_ratio(displayed, fill) >= TEXT_MIN_CONTRAST);
    }

    #[test]
    fn translucent_backing_does_not_produce_a_fake_opaque_measurement() {
        let mut palette = palette_with(Hsla::from(rgb(0x00_78_D4)), ThemeMode::Dark).unwrap();
        palette.content.a = 0.5;
        assert!(background_on_content(look(true, false, false, false), &palette).is_none());
    }
}

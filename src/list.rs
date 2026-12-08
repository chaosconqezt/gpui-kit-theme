//! Opt-in family list-row colours, separate from the legacy row-role methods.
//!
//! Cursor and mark remain application state. The active cursor owns the accent
//! fill; an inactive cursor uses that same colour once at reduced alpha over
//! the content surface. A mark colours the name, including under the cursor,
//! with no mark strip or reserved slot. The cursor-mark tone is theme-owned and
//! adapted to the visible fill; `checks::run_list_rows` reports cases where
//! contrast or colour separation cannot be achieved.
//!
//! The `RowLook` value is reused as a set of flags, not as its old renderer:
//! call these functions explicitly and do not additionally fade their result.
//! `roles::RowLook` methods and `roles::mark_bar` keep their old behavior.

use gpui_kit::component::h_flex;
use gpui_kit::prelude::*;
use gpui_kit::{Div, Hsla};

use crate::Palette;
use crate::checks::{MARK_TEXT_MIN_DELTA_E, TEXT_MIN_CONTRAST};
use crate::color::{contrast_ratio, delta_e2000, text_on};
use crate::roles::{self, RowLook};
use crate::row_logic::{self, Fill};
use crate::tokens::ROW_HEIGHT;

pub use crate::row_logic::INACTIVE_CURSOR_OPACITY;

/// A basic, full-width table row with the family row pitch and inset.
///
/// The caller supplies the background, columns, interactions and focus. This
/// helper adds no selection, hover or mark state and reserves no marker slot;
/// a caller retaining an older table layout can add its own slot as a child.
/// It is independent of the cursor and mark colour helpers below.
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
/// Cursor beats hover; marks do not add a fill. The inactive cursor is already
/// translucent and must not be faded again. The containing list must actually
/// use the content surface for this to match the family's measured contrast.
pub fn row_background(look: RowLook, palette: &Palette) -> Hsla {
    match row_logic::fill(look.cursor, look.hover, look.active) {
        Fill::Content => palette.content,
        Fill::Hover => roles::hover_background(palette),
        Fill::Cursor { opacity } => roles::cursor_background(palette, true).opacity(opacity),
    }
}

/// Ordinary text on the row; application-specific muted columns remain caller-owned.
///
/// On an inactive cursor, select readable text against the accent after it is
/// composed on the content surface. This avoids carrying the opaque cursor's
/// text onto a dark/light translucent background. If content is itself
/// translucent, the true backing is unknown; use ordinary text as a fallback
/// and let the separate diagnostic report the unknown contrast.
pub fn row_foreground(look: RowLook, palette: &Palette) -> Hsla {
    if look.cursor && !look.active {
        background_on_content(look, palette)
            .map(|fill| {
                let preferred = palette.text;
                if (0.0..=1.0).contains(&preferred.a)
                    && contrast_ratio(fill.blend(preferred), fill) >= TEXT_MIN_CONTRAST
                {
                    preferred
                } else {
                    text_on(fill)
                }
            })
            .unwrap_or(palette.text)
    } else {
        roles::row_foreground(look, palette)
    }
}

/// File-name text for a row, including a mark under either cursor.
///
/// A marked cursor uses the theme's `mark_on_cursor` as a preferred tone.
/// Against a known opaque fill, its lightness is adjusted while keeping hue,
/// saturation and alpha: first seek a readable tone distinguishable from the
/// ordinary cursor name, then the most distinct readable tone. If no such tone
/// is readable, retain the ordinary name rather than hiding the text. A
/// translucent unknown backing is not guessed; the preferred tone is used and
/// diagnostics report the unknown contrast. High contrast uses system colours
/// rather than inventing a hue. This is a colour-only cue, not a mark strip.
pub fn row_name_foreground(look: RowLook, palette: &Palette) -> Hsla {
    if look.cursor && look.marked {
        marked_cursor_name(look, palette)
    } else if look.cursor {
        row_foreground(look, palette)
    } else {
        roles::row_name_foreground(look, palette)
    }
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

    // None is used for high contrast: only system-provided text colours may
    // be used. If WindowText does not read on Highlight, keep HighlightText.
    let Some(preferred) = palette.mark_on_cursor else {
        return if readable(palette.text) {
            palette.text
        } else {
            plain
        };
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
    for lightness in std::iter::once(preferred.l)
        .chain((0..=100).map(|step| step as f32 / 100.0))
    {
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
///
/// An opaque row needs no backing. A translucent row over translucent content
/// has an unknown underlying surface and cannot be measured as opaque.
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
    fn opt_in_fill_never_changes_the_legacy_roles() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let palette = palette_with(Hsla::from(rgb(0x00_78_D4)), mode).unwrap();
            let active = look(true, false, false, true);
            let inactive = look(true, false, false, false);
            let marked = look(false, true, false, true);

            assert_eq!(
                row_background(active, &palette),
                roles::row_background(active, &palette)
            );
            assert_eq!(
                row_background(inactive, &palette).a,
                INACTIVE_CURSOR_OPACITY
            );
            assert_eq!(roles::row_background(inactive, &palette).a, 1.0);
            assert_eq!(
                roles::row_background(active, &palette),
                roles::row_background(inactive, &palette)
            );
            assert!(roles::mark_bar(marked, &palette).is_some());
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

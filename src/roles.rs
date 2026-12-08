//! Application-facing semantic roles built from the family palette.
//!
//! Two channels, like Total / Double Commander:
//!
//! * the **cursor** owns the fill — one accent row, in both panes;
//! * the **mark** owns the text colour and a strip — the row keeps the normal
//!   background, so a list of marks reads as a list, not as a wall of tints.
//!
//! The two channels never compete: a cursor does not erase a mark (the strip
//! stays), and a mark does not erase a cursor (the fill stays accent).
//!
//! The mark colour is a document colour (`palette.mark`). It is *not* derived
//! from the accent and is never rotated away from it: the accent lives in the
//! fill, the mark lives in the text, so no hue collision is possible.

use gpui_kit::{Background, Hsla, linear_color_stop, linear_gradient};

use crate::color::{contrast_ratio, mix_towards, text_on, text_on_preferred, with_lightness};
use crate::palette::Palette;

/// Hover: content mixed 4 % towards text. Barely visible on purpose —
/// Commander-style lists have no hover state at all; this is only a hint.
const HOVER_TINT: f32 = 0.04;

/// Minimum contrast of the mark name against the row it is drawn on.
const MIN_TEXT_CONTRAST: f32 = 4.5;

/// Minimum contrast of the mark strip against the actual row fill.
///
/// A marked row under the cursor is painted with the accent, so the strip
/// cannot simply reuse the name colour: it is lifted or lowered until the
/// strip still reads on that fill.
const MIN_BAR_CONTRAST: f32 = 3.0;

/// What a row looks like: cursor, mark and hover are independent flags.
///
/// `active` is kept for the caller (panel header, status) but no longer
/// changes the row fill: both panes show the cursor with the same accent, the
/// way Commander does it. Focus is shown by the header underline.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowLook {
    pub cursor: bool,
    pub marked: bool,
    pub hover: bool,
    pub active: bool,
}

impl RowLook {
    /// Background for this look.
    pub fn background(self, palette: &Palette) -> Hsla {
        row_background(self, palette)
    }

    /// Body text for this look (size, date).
    pub fn foreground(self, palette: &Palette) -> Hsla {
        row_foreground(self, palette)
    }

    /// File-name text for this look.
    pub fn name_foreground(self, palette: &Palette) -> Hsla {
        row_name_foreground(self, palette)
    }

    /// The mark strip, when the row is marked.
    pub fn mark_bar(self, palette: &Palette) -> Option<Hsla> {
        mark_bar(self, palette)
    }
}

/// The two activation states of the custom family title bar.
///
/// Active windows paint [`Palette::title_bar`], inactive windows step back to
/// [`Palette::chrome`] and mute the caption text — the same Explorer cue the
/// native caption already follows. Both states are resolved here so a custom
/// title bar and the Win32 caption cannot drift apart.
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
/// darker at the top edge, the role's colour at the bottom edge, the way the
/// framework's own caption token is drawn. The theme hands this straight to
/// `TitleBar::bg`, because a theme built from whole colours projects a flat
/// token and the caption would read as a plain slab.
pub fn title_bar_background(look: &TitleBarLook) -> Background {
    linear_gradient(
        180.,
        linear_color_stop(with_lightness(look.background, TITLE_BAR_BEND), 0.),
        linear_color_stop(look.background, 1.),
    )
}

/// How far the caption's top edge steps off its colour: some three percent of
/// lightness, which is a handful of hex steps on any bar, so the bend is a hint
/// and never a gradient the eye can name.
const TITLE_BAR_BEND: f32 = -0.03;

/// The outer edge of a window: the shared `border` role, a touch stronger —
/// lighter in dark mode, darker in light mode.
///
/// It is its own role and not the hover or the caption: the Win32 window frame
/// (`DWMWA_BORDER_COLOR`) is pinned to it, so the edge cannot merge into the
/// caption the way the caption colour did. The client area paints no frame —
/// Windows draws this one along the real window shape, corners included.
pub fn window_border(palette: &Palette) -> Hsla {
    let step = if palette.window.l < 0.5 { 0.015 } else { -0.015 };
    with_lightness(palette.border, step)
}

/// Background of the row under the cursor: the system accent, as it is.
///
/// `active` is ignored on purpose: an inactive pane keeps the same cursor so
/// the position is always visible. Which pane is focused is carried by the
/// header underline and the status line.
pub fn cursor_background(palette: &Palette, _active: bool) -> Hsla {
    palette.accent.alpha(1.0)
}

/// Text of the row under the cursor.
pub fn cursor_foreground(palette: &Palette) -> Hsla {
    text_on_preferred(cursor_background(palette, true), palette.row_selected_text)
}

/// Background of a selected row (framework compatibility).
pub fn selection_background(palette: &Palette) -> Hsla {
    palette.row_selected
}

/// Text of a selected row.
pub fn selection_foreground(palette: &Palette) -> Hsla {
    palette.row_selected_text
}

/// Neutral hover backing: content mixed towards text by [`HOVER_TINT`].
pub fn hover_background(palette: &Palette) -> Hsla {
    mix_towards(palette.content, palette.text, HOVER_TINT)
}

/// The mark colour: name text and strip.
///
/// Danger red, lightened or darkened until it reads on the content fill
/// (hue preserved). The document `mark` colour stays for ANSI cyan and
/// other non-selection uses.
pub fn mark_color(palette: &Palette) -> Hsla {
    // Marked names read in the danger red, not the document `mark` cyan:
    // the user asked for red selection (the cursor row keeps the accent
    // fill, so the two signals stay distinct, as in TC/FAR).
    readable_on(palette.danger, palette.content, MIN_TEXT_CONTRAST)
}

/// Alias of [`mark_color`] under the pre-0.5 name.
pub fn mark_tone(palette: &Palette) -> Hsla {
    mark_color(palette)
}

/// A marked row has no fill of its own: the mark is carried by the name and
/// the strip. Returning `content` keeps every caller that asks for a fill
/// working without a special case.
pub fn marked_background(palette: &Palette) -> Hsla {
    palette.content
}

/// Body text of a marked row: unchanged, the name carries the colour.
pub fn marked_foreground(palette: &Palette) -> Hsla {
    palette.text
}

/// File-name text of a marked row.
pub fn marked_name(palette: &Palette) -> Hsla {
    mark_color(palette)
}

/// The mark strip, when the row is marked.
///
/// Painted independently of the fill, so a marked row under the cursor keeps
/// both signals: accent fill plus the strip. The strip is re-read against the
/// actual fill, otherwise an accent fill would swallow it.
pub fn mark_bar(look: RowLook, palette: &Palette) -> Option<Hsla> {
    look.marked.then(|| {
        readable_on(
            mark_color(palette),
            row_background(look, palette),
            MIN_BAR_CONTRAST,
        )
    })
}

/// Accent bar next to the cursor row. Kept for callers that still draw it;
/// against an accent fill it is invisible, so it is optional visually.
pub fn cursor_bar(palette: &Palette) -> Hsla {
    palette.accent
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

/// An entry missing from the neighboring pane.
pub fn compare_missing(palette: &Palette) -> Hsla {
    palette.danger
}

/// An entry newer than its counterpart.
pub fn compare_newer(palette: &Palette) -> Hsla {
    palette.warning
}

/// Background of a list row.
///
/// Priority is cursor → hover → content. Marks never fill a row.
pub fn row_background(look: RowLook, palette: &Palette) -> Hsla {
    if look.cursor {
        cursor_background(palette, look.active)
    } else if look.hover {
        hover_background(palette)
    } else {
        palette.content
    }
}

/// Body text of a list row.
pub fn row_foreground(look: RowLook, palette: &Palette) -> Hsla {
    if look.cursor {
        cursor_foreground(palette)
    } else {
        palette.text
    }
}

/// File-name text of a list row.
///
/// A mark owns the name colour even when the cursor is elsewhere; under the
/// cursor the name uses the cursor text (the accent fill is the stronger
/// signal) and the strip keeps the mark visible.
pub fn row_name_foreground(look: RowLook, palette: &Palette) -> Hsla {
    if look.cursor {
        cursor_foreground(palette)
    } else if look.marked {
        marked_name(palette)
    } else {
        palette.text
    }
}

/// Lifts or lowers `color` until it reads on `fill`, keeping its hue.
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
mod tests;

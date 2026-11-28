//! Application-facing semantic roles built from the family palette.
//!
//! Views should ask for a role (`cursor_background`, `folder_icon`) instead of
//! reusing a raw framework color whose meaning differs between products.

use gpui_kit::Hsla;

use crate::palette::Palette;

/// Background of a selected row.
pub fn selection_background(palette: &Palette) -> Hsla {
    palette.row_selected
}

/// Background of the row under the cursor; an inactive pane is muted.
pub fn cursor_background(palette: &Palette, active: bool) -> Hsla {
    if active {
        palette.row_selected
    } else {
        palette.control
    }
}

/// Text of the row under the cursor.
pub fn cursor_foreground(palette: &Palette) -> Hsla {
    palette.text
}

/// Background of a marked row that is not under the cursor.
pub fn marked_background(palette: &Palette) -> Hsla {
    palette.accent.opacity(0.22)
}

/// Text of a marked row.
pub fn marked_foreground(palette: &Palette) -> Hsla {
    palette.text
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
    palette.warning
}

/// An entry newer than its counterpart.
pub fn compare_newer(palette: &Palette) -> Hsla {
    palette.success
}

//! Family color invariants used by the palette dump.
//!
//! The checks read only [`Palette`] and [`crate::roles`]: no GPUI, no window,
//! no application state. Every check carries the measured values in `detail`,
//! so a red report is readable without a screenshot.
//!
//! The row model has two channels, so the checks do too: the cursor is the only
//! filled row and the mark is a text colour plus a strip.

use gpui_kit::Hsla;
use serde::Serialize;
use serde_json::{Value, json};

use crate::color::{contrast_ratio, delta_e2000, hsl_chroma, hue_distance, to_hex};
use crate::palette::Palette;
use crate::roles::{self, RowLook};
use crate::tokens::MARK_BAR;

/// WCAG AA floor for text on any row fill.
pub const TEXT_MIN_CONTRAST: f32 = 4.5;
/// WCAG AA floor for the non-text mark strip.
pub const BAR_MIN_CONTRAST: f32 = 3.0;
/// Icons are large graphics; they only need the non-text floor.
pub const ICON_MIN_CONTRAST: f32 = 3.0;
/// The cursor fill must be this close to the accent in hue.
pub const CURSOR_MAX_HUE_DISTANCE: f32 = 25.0;
/// A grey accent is not a cursor.
pub const CURSOR_MIN_CHROMA: f32 = 0.10;
/// The mark name must be this far from the body text in CIEDE2000.
pub const MARK_TEXT_MIN_DELTA_E: f32 = 20.0;

/// One named invariant.
#[derive(Clone, Debug, Serialize)]
#[non_exhaustive]
pub struct Check {
    /// Stable identifier shared with the scene checker.
    pub id: &'static str,
    /// Whether every measured value is inside its threshold.
    pub ok: bool,
    /// Measured values and thresholds, for a readable failure.
    pub detail: Value,
}

/// The result of [`run`].
#[derive(Clone, Debug, Serialize)]
#[non_exhaustive]
pub struct Report {
    pub ok: bool,
    pub checks: Vec<Check>,
}

impl Report {
    /// The ids that failed, in report order.
    pub fn failed(&self) -> Vec<&'static str> {
        self.checks
            .iter()
            .filter(|check| !check.ok)
            .map(|check| check.id)
            .collect()
    }
}

/// The five row looks, in report order.
pub const ROW_STATES: [&str; 5] = [
    "normal",
    "hover",
    "marked",
    "cursor_inactive",
    "cursor_active",
];

/// Fills of the five row looks.
///
/// Shared by the checks and the dump, so the report never recomputes a color
/// with its own rules. Repeats are intentional: a marked row has no fill, and
/// both panes show the cursor with the same accent.
pub fn state_fills(palette: &Palette) -> [(&'static str, Hsla); 5] {
    [
        (
            ROW_STATES[0],
            roles::row_background(RowLook::default(), palette),
        ),
        (
            ROW_STATES[1],
            roles::row_background(
                RowLook {
                    hover: true,
                    ..RowLook::default()
                },
                palette,
            ),
        ),
        (
            ROW_STATES[2],
            roles::row_background(
                RowLook {
                    marked: true,
                    ..RowLook::default()
                },
                palette,
            ),
        ),
        (
            ROW_STATES[3],
            roles::row_background(
                RowLook {
                    cursor: true,
                    active: false,
                    ..RowLook::default()
                },
                palette,
            ),
        ),
        (
            ROW_STATES[4],
            roles::row_background(
                RowLook {
                    cursor: true,
                    active: true,
                    ..RowLook::default()
                },
                palette,
            ),
        ),
    ]
}

/// Runs every family color invariant against one resolved palette.
pub fn run(palette: &Palette) -> Report {
    let checks = vec![
        mark_bar_present(palette),
        mark_text_contrast(palette),
        mark_differs_from_text(palette),
        cursor_active_is_accent(palette),
        cursor_text_contrast(palette),
        cursor_composes_with_mark(palette),
        text_contrast(palette),
        icon_role_colours(palette),
    ];
    Report {
        ok: checks.iter().all(|check| check.ok),
        checks,
    }
}

fn mark_bar_present(palette: &Palette) -> Check {
    let look = RowLook {
        marked: true,
        ..RowLook::default()
    };
    let bar = roles::mark_bar(look, palette);
    let width = f32::from(MARK_BAR);
    check(
        "mark.bar_present",
        bar.is_some() && (width - 3.0).abs() < 0.01,
        json!({
            "bar": bar.map(to_hex),
            "width_px": width,
            "expected_width_px": 3.0,
        }),
    )
}

fn mark_text_contrast(palette: &Palette) -> Check {
    let value = contrast_ratio(roles::mark_color(palette), palette.content);
    check(
        "mark.text_contrast",
        value >= TEXT_MIN_CONTRAST,
        json!({ "contrast": value, "min": TEXT_MIN_CONTRAST }),
    )
}

fn mark_differs_from_text(palette: &Palette) -> Check {
    let value = delta_e2000(roles::mark_color(palette), palette.text);
    check(
        "mark.differs_from_text",
        value >= MARK_TEXT_MIN_DELTA_E,
        json!({ "delta_e": value, "min": MARK_TEXT_MIN_DELTA_E }),
    )
}

fn cursor_active_is_accent(palette: &Palette) -> Check {
    let fill = roles::cursor_background(palette, true);
    let gap = hue_distance(fill, palette.accent);
    check(
        "cursor.active_is_accent",
        gap <= CURSOR_MAX_HUE_DISTANCE && hsl_chroma(fill) >= CURSOR_MIN_CHROMA,
        json!({
            "fill": to_hex(fill),
            "accent": to_hex(palette.accent),
            "hue_distance": gap,
            "max_hue_distance": CURSOR_MAX_HUE_DISTANCE,
            "chroma": hsl_chroma(fill),
            "min_chroma": CURSOR_MIN_CHROMA,
        }),
    )
}

fn cursor_text_contrast(palette: &Palette) -> Check {
    let value = contrast_ratio(roles::cursor_foreground(palette), palette.accent);
    check(
        "cursor.text_contrast",
        value >= TEXT_MIN_CONTRAST,
        json!({ "contrast": value, "min": TEXT_MIN_CONTRAST }),
    )
}

fn text_contrast(palette: &Palette) -> Check {
    let looks = [
        ("normal", RowLook::default()),
        (
            "hover",
            RowLook {
                hover: true,
                ..RowLook::default()
            },
        ),
        (
            "marked",
            RowLook {
                marked: true,
                ..RowLook::default()
            },
        ),
        (
            "cursor_inactive",
            RowLook {
                cursor: true,
                active: false,
                ..RowLook::default()
            },
        ),
        (
            "cursor_active",
            RowLook {
                cursor: true,
                active: true,
                ..RowLook::default()
            },
        ),
    ];

    let mut min = f32::MAX;
    let mut rows = Vec::new();
    for (name, look) in looks {
        let fill = roles::row_background(look, palette);
        let text = roles::row_foreground(look, palette);
        let file_name = roles::row_name_foreground(look, palette);
        let text_contrast = contrast_ratio(text, fill);
        let name_contrast = contrast_ratio(file_name, fill);
        min = min.min(text_contrast).min(name_contrast);
        rows.push(json!({
            "state": name,
            "fill": to_hex(fill),
            "text": to_hex(text),
            "text_contrast": text_contrast,
            "name": to_hex(file_name),
            "name_contrast": name_contrast,
        }));
    }

    let marked = RowLook {
        marked: true,
        ..RowLook::default()
    };
    let marked_fill = roles::row_background(marked, palette);
    let bar_contrast = roles::mark_bar(marked, palette)
        .map(|bar| contrast_ratio(bar, marked_fill))
        .unwrap_or(0.0);

    check(
        "text.contrast",
        min >= TEXT_MIN_CONTRAST && bar_contrast >= BAR_MIN_CONTRAST,
        json!({
            "min_contrast": min,
            "min_required": TEXT_MIN_CONTRAST,
            "bar_contrast": bar_contrast,
            "bar_min_required": BAR_MIN_CONTRAST,
            "rows": rows,
        }),
    )
}

fn cursor_composes_with_mark(palette: &Palette) -> Check {
    let look = RowLook {
        cursor: true,
        marked: true,
        hover: false,
        active: true,
    };
    let fill = roles::row_background(look, palette);
    let active = roles::cursor_background(palette, true);
    let bar = roles::mark_bar(look, palette);
    let bar_contrast = bar.map(|bar| contrast_ratio(bar, fill)).unwrap_or(0.0);

    check(
        "cursor.composes_with_mark",
        fill == active && bar.is_some() && bar_contrast >= BAR_MIN_CONTRAST,
        json!({
            "fill": to_hex(fill),
            "cursor_active": to_hex(active),
            "bar": bar.map(to_hex),
            "bar_contrast": bar_contrast,
            "bar_min_required": BAR_MIN_CONTRAST,
        }),
    )
}

fn icon_role_colours(palette: &Palette) -> Check {
    let folder = roles::folder_icon(palette);
    let file = roles::file_icon(palette);
    let folder_contrast = contrast_ratio(folder, palette.content);
    let file_contrast = contrast_ratio(file, palette.content);

    check(
        "icon.role_colours",
        folder != file
            && folder_contrast >= ICON_MIN_CONTRAST
            && file_contrast >= ICON_MIN_CONTRAST,
        json!({
            "folder": to_hex(folder),
            "folder_contrast": folder_contrast,
            "file": to_hex(file),
            "file_contrast": file_contrast,
            "min_contrast": ICON_MIN_CONTRAST,
            // The parent row has no separate icon role yet.
            "parent": Value::Null,
        }),
    )
}

fn check(id: &'static str, ok: bool, detail: Value) -> Check {
    Check { id, ok, detail }
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::theme::ThemeMode;
    use gpui_kit::{Hsla, rgb};

    use super::*;
    use crate::palette::palette_with;

    const ACCENTS: [u32; 4] = [0xEA_00_5E, 0x00_78_D4, 0xF2_B7_05, 0x00_A8_6B];

    #[test]
    fn every_family_palette_passes() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            for accent in ACCENTS {
                let palette = palette_with(Hsla::from(rgb(accent)), mode)
                    .expect("family palette with accent");
                let report = run(&palette);
                assert!(report.ok, "{mode:?} {accent:06X}: {:?}", report.failed());
            }
        }
    }
}

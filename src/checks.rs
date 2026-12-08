//! Family color invariants used by the palette dump.
//!
//! The checks read only [`Palette`] and [`crate::roles`]: no GPUI, no window,
//! no application state. Every check carries the measured values in `detail`,
//! so a red report is readable without a screenshot.
//!
//! [`run`] preserves the older row-role checks, including the mark strip.
//! [`run_list_rows`] is a separate report for the opt-in TN-style list rows;
//! it measures translucent colours on the content backing and reports whether
//! the colour-only mark is readable and distinct under each cursor.

use gpui_kit::Hsla;
use serde::Serialize;
use serde_json::{Value, json};

use crate::color::{contrast_ratio, delta_e2000, hsl_chroma, hue_distance, to_hex};
use crate::list;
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

/// Checks the opt-in TN-style list colours without changing [`run`].
///
/// The colour-only mark under each cursor is measured for both readability and
/// separation from the ordinary name. An opaque row can be measured directly;
/// a translucent row needs an opaque content backing. If that backing is also
/// translucent, affected checks report unknown rather than claiming contrast.
/// The report checks colour roles, not pixels, accessibility or the user's
/// perception; a numerically passing result still needs manual review.
pub fn run_list_rows(palette: &Palette) -> Report {
    let checks = vec![
        list_cursor_opacity(palette),
        list_mark_has_no_fill(palette),
        list_mark_name_is_distinct(palette),
        list_text_contrast(palette),
        list_icon_contrast(palette),
        list_mark_under_cursor(palette),
    ];
    Report {
        ok: checks.iter().all(|check| check.ok),
        checks,
    }
}

fn list_look(cursor: bool, marked: bool, hover: bool, active: bool) -> RowLook {
    RowLook {
        cursor,
        marked,
        hover,
        active,
    }
}

fn list_cursor_opacity(palette: &Palette) -> Check {
    let active = list::row_background(list_look(true, false, false, true), palette);
    let inactive = list::row_background(list_look(true, false, false, false), palette);
    let original = roles::cursor_background(palette, true);
    let same_color = active.h == inactive.h && active.s == inactive.s && active.l == inactive.l;
    check(
        "list.cursor_opacity",
        active == original
            && same_color
            && (inactive.a - list::INACTIVE_CURSOR_OPACITY).abs() < 0.00001,
        json!({
            "active": to_hex(active),
            "inactive_overlay": to_hex(inactive),
            "inactive_opacity": inactive.a,
            "expected_opacity": list::INACTIVE_CURSOR_OPACITY,
            "same_color": same_color,
        }),
    )
}

fn list_mark_has_no_fill(palette: &Palette) -> Check {
    let mut unchanged = true;
    for active in [false, true] {
        for hover in [false, true] {
            for cursor in [false, true] {
                let plain = list::row_background(list_look(cursor, false, hover, active), palette);
                let marked = list::row_background(list_look(cursor, true, hover, active), palette);
                unchanged &= plain == marked;
            }
        }
    }
    check(
        "list.mark_no_fill",
        unchanged,
        json!({
            "mark_changes_background": !unchanged,
            "mark_strip_drawn_by_api": false,
            "note": "This colour API draws no strip or slot; callers own their layout.",
        }),
    )
}

fn list_mark_name_is_distinct(palette: &Palette) -> Check {
    let plain = list_look(false, false, false, true);
    let marked = list_look(false, true, false, true);
    let measurement = list::background_on_content(plain, palette).and_then(|fill| {
        let ordinary = visible_text(fill, list::row_name_foreground(plain, palette))?;
        let marked = visible_text(fill, list::row_name_foreground(marked, palette))?;
        Some((ordinary, marked, delta_e2000(ordinary, marked)))
    });
    check(
        "list.mark_name_distinct",
        measurement.is_some_and(|(_, _, delta)| delta >= MARK_TEXT_MIN_DELTA_E),
        json!({
            "ordinary": measurement.map(|(color, _, _)| to_hex(color)),
            "marked": measurement.map(|(_, color, _)| to_hex(color)),
            "delta_e": measurement.map(|(_, _, delta)| delta),
            "min_delta_e": MARK_TEXT_MIN_DELTA_E,
            "backing_opaque": palette.content.a == 1.0,
        }),
    )
}

fn list_text_contrast(palette: &Palette) -> Check {
    let states = [
        ("normal", list_look(false, false, false, true)),
        ("hover", list_look(false, false, true, true)),
        ("marked", list_look(false, true, false, true)),
        ("marked_hover", list_look(false, true, true, true)),
        ("cursor_inactive", list_look(true, false, false, false)),
        ("cursor_active", list_look(true, false, false, true)),
        (
            "cursor_inactive_marked",
            list_look(true, true, false, false),
        ),
        ("cursor_active_marked", list_look(true, true, false, true)),
    ];
    let mut rows = Vec::new();
    let mut minimum: Option<f32> = None;
    let mut all_known = true;
    for (name, look) in states {
        let raw_fill = list::row_background(look, palette);
        let measurement = list::background_on_content(look, palette).and_then(|fill| {
            let body = visible_text(fill, list::row_foreground(look, palette))?;
            let name = visible_text(fill, list::row_name_foreground(look, palette))?;
            let metadata_source = if look.cursor {
                list::row_foreground(look, palette)
            } else {
                palette.text_muted
            };
            let metadata = visible_text(fill, metadata_source)?;
            Some((fill, body, name, metadata))
        });
        if let Some((fill, body, file_name, metadata)) = measurement {
            let body_contrast = contrast_ratio(body, fill);
            let name_contrast = contrast_ratio(file_name, fill);
            let metadata_contrast = contrast_ratio(metadata, fill);
            let row_minimum = body_contrast.min(name_contrast).min(metadata_contrast);
            minimum = Some(minimum.map_or(row_minimum, |min| min.min(row_minimum)));
            rows.push(json!({
                "state": name,
                "raw_fill": to_hex(raw_fill),
                "fill_on_content": to_hex(fill),
                "body_contrast": body_contrast,
                "name_contrast": name_contrast,
                "metadata_contrast": metadata_contrast,
            }));
        } else {
            all_known = false;
            rows.push(json!({
                "state": name,
                "raw_fill": to_hex(raw_fill),
                "fill_on_content": null,
                "reason": "content backing or text alpha is not measurable",
            }));
        }
    }
    check(
        "list.text_contrast",
        all_known && minimum.is_some_and(|min| min >= TEXT_MIN_CONTRAST),
        json!({
            "min_contrast": minimum,
            "min_required": TEXT_MIN_CONTRAST,
            "backing_opaque": palette.content.a == 1.0,
            "rows": rows,
        }),
    )
}

fn list_icon_contrast(palette: &Palette) -> Check {
    let states = [
        ("normal", list_look(false, false, false, true)),
        ("hover", list_look(false, false, true, true)),
        ("marked_hover", list_look(false, true, true, true)),
        ("cursor_inactive", list_look(true, false, false, false)),
        ("cursor_active", list_look(true, false, false, true)),
    ];
    let mut rows = Vec::new();
    let mut minimum: Option<f32> = None;
    let mut all_known = true;
    for (state, look) in states {
        for (kind, normal_icon) in [
            ("file", roles::file_icon(palette)),
            ("folder", roles::folder_icon(palette)),
        ] {
            let measurement = list::background_on_content(look, palette).and_then(|fill| {
                let icon = if look.cursor {
                    list::row_foreground(look, palette)
                } else {
                    normal_icon
                };
                Some(contrast_ratio(visible_text(fill, icon)?, fill))
            });
            if let Some(contrast) = measurement {
                minimum = Some(minimum.map_or(contrast, |min| min.min(contrast)));
            } else {
                all_known = false;
            }
            rows.push(json!({ "state": state, "icon": kind, "contrast": measurement }));
        }
    }
    check(
        "list.icon_contrast",
        all_known && minimum.is_some_and(|min| min >= ICON_MIN_CONTRAST),
        json!({
            "min_contrast": minimum,
            "min_required": ICON_MIN_CONTRAST,
            "backing_opaque": palette.content.a == 1.0,
            "rows": rows,
        }),
    )
}

fn list_mark_under_cursor(palette: &Palette) -> Check {
    let mut states = Vec::new();
    let mut acceptable = true;
    for active in [false, true] {
        let plain = list_look(true, false, false, active);
        let marked = list_look(true, true, false, active);
        let measurement = list::background_on_content(plain, palette).and_then(|fill| {
            let ordinary = visible_text(fill, list::row_name_foreground(plain, palette))?;
            let marked = visible_text(fill, list::row_name_foreground(marked, palette))?;
            Some((
                ordinary,
                marked,
                delta_e2000(ordinary, marked),
                contrast_ratio(marked, fill),
            ))
        });
        acceptable &= measurement.is_some_and(|(_, _, delta, contrast)| {
            delta >= MARK_TEXT_MIN_DELTA_E && contrast >= TEXT_MIN_CONTRAST
        });
        states.push(json!({
            "state": if active { "cursor_active" } else { "cursor_inactive" },
            "plain_name": measurement.map(|(color, _, _, _)| to_hex(color)),
            "marked_name": measurement.map(|(_, color, _, _)| to_hex(color)),
            "delta_e": measurement.map(|(_, _, delta, _)| delta),
            "name_contrast": measurement.map(|(_, _, _, contrast)| contrast),
            "reason": if measurement.is_none() {
                Some("row backing or text alpha is not measurable")
            } else {
                None
            },
        }));
    }
    check(
        "list.mark_under_cursor",
        acceptable,
        json!({
            "states": states,
            "preferred_mark": palette.mark_on_cursor.map(to_hex),
            "system_colours_only": palette.mark_on_cursor.is_none(),
            "min_delta_e": MARK_TEXT_MIN_DELTA_E,
            "min_contrast": TEXT_MIN_CONTRAST,
            "non_color_cue_provided_by_api": false,
            "note": "Colour-only cue; actual appearance and accessibility still need manual review.",
        }),
    )
}

/// Compose potentially translucent text on an already opaque row fill.
fn visible_text(fill: Hsla, text: Hsla) -> Option<Hsla> {
    if fill.a != 1.0 || !(0.0..=1.0).contains(&text.a) {
        return None;
    }
    Some(fill.blend(text))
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

    #[test]
    fn list_report_keeps_base_and_legacy_invariants() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            for accent in ACCENTS {
                let palette = palette_with(Hsla::from(rgb(accent)), mode).unwrap();
                let legacy_before = run(&palette);
                let report = run_list_rows(&palette);
                let find = |id| report.checks.iter().find(|check| check.id == id).unwrap();
                assert!(find("list.cursor_opacity").ok);
                assert!(find("list.mark_no_fill").ok);
                assert_eq!(legacy_before.failed(), run(&palette).failed());
            }
        }
    }

    #[test]
    fn list_contrast_uses_the_composited_inactive_fill() {
        let palette = palette_with(Hsla::from(rgb(0x00_78_D4)), ThemeMode::Dark).unwrap();
        let report = run_list_rows(&palette);
        let contrast = report
            .checks
            .iter()
            .find(|check| check.id == "list.text_contrast")
            .unwrap();
        let rows = contrast.detail["rows"].as_array().unwrap();
        let inactive = rows
            .iter()
            .find(|row| row["state"] == "cursor_inactive")
            .unwrap();
        let look = list_look(true, false, false, false);
        let visible_fill = list::background_on_content(look, &palette).unwrap();
        let visible_name =
            visible_text(visible_fill, list::row_name_foreground(look, &palette)).unwrap();
        let expected = contrast_ratio(visible_name, visible_fill);
        let measured = inactive["name_contrast"].as_f64().unwrap() as f32;
        assert!((measured - expected).abs() < 0.0001);
        assert_eq!(
            inactive["fill_on_content"].as_str(),
            Some(to_hex(visible_fill).as_str())
        );
    }

    #[test]
    fn list_contrast_reports_an_unknown_translucent_backing() {
        let mut palette = palette_with(Hsla::from(rgb(0x00_78_D4)), ThemeMode::Dark).unwrap();
        palette.content.a = 0.5;
        let report = run_list_rows(&palette);
        for id in [
            "list.mark_name_distinct",
            "list.text_contrast",
            "list.icon_contrast",
            "list.mark_under_cursor",
        ] {
            assert!(
                !report
                    .checks
                    .iter()
                    .find(|check| check.id == id)
                    .unwrap()
                    .ok,
                "{id}"
            );
        }
        let contrast = report
            .checks
            .iter()
            .find(|check| check.id == "list.text_contrast")
            .unwrap();
        assert_eq!(contrast.detail["backing_opaque"].as_bool(), Some(false));
        let icons = report
            .checks
            .iter()
            .find(|check| check.id == "list.icon_contrast")
            .unwrap();
        assert!(!icons.ok);
    }
}

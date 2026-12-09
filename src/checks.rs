//! Family color invariants used by `theme_check` and `palette_dump`.
//!
//! Reads only [`Palette`], [`crate::list`] and [`crate::roles`]: no GPUI
//! window or application state. Every check carries measured values in `detail`.

use gpui_kit::Hsla;
use serde::Serialize;
use serde_json::{Value, json};

use crate::color::{contrast_ratio, delta_e2000, hsl_chroma, hue_distance, to_hex};
use crate::list;
use crate::palette::Palette;
use crate::roles::{self, RowLook};

/// WCAG AA floor for text on any row fill.
pub const TEXT_MIN_CONTRAST: f32 = 4.5;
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
    pub id: &'static str,
    pub ok: bool,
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

/// Raw fills of the five row looks via [`crate::list::row_background`].
pub fn state_fills(palette: &Palette) -> [(&'static str, Hsla); 5] {
    [
        (
            ROW_STATES[0],
            list::row_background(list_look(false, false, false, true), palette),
        ),
        (
            ROW_STATES[1],
            list::row_background(list_look(false, false, true, true), palette),
        ),
        (
            ROW_STATES[2],
            list::row_background(list_look(false, true, false, true), palette),
        ),
        (
            ROW_STATES[3],
            list::row_background(list_look(true, false, false, false), palette),
        ),
        (
            ROW_STATES[4],
            list::row_background(list_look(true, false, false, true), palette),
        ),
    ]
}

/// Runs every family color and list-row invariant against one resolved palette.
pub fn run(palette: &Palette) -> Report {
    let checks = vec![
        cursor_active_is_accent(palette),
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
        }),
    )
}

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
    fn list_contrast_uses_the_composited_inactive_fill() {
        let palette = palette_with(Hsla::from(rgb(0x00_78_D4)), ThemeMode::Dark).unwrap();
        let report = run(&palette);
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
        let report = run(&palette);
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
    }
}

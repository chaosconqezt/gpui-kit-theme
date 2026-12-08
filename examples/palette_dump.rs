//! Writes the deterministic family palette matrix and the color report.
//!
//! ```text
//! cargo run -p gpui-kit-theme --example palette_dump -- --out out
//! ```
//!
//! The dump leaves GPUI and the window system alone: it resolves the embedded
//! documents with a fixed accent, the same path the applications use for their
//! family half. `out/report.json` exits with status 1 when an invariant fails.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use gpui_kit::Hsla;
use gpui_kit::Rgba;
use gpui_kit::component::theme::ThemeMode;
use gpui_kit::rgb;
use gpui_kit_theme::checks;
use gpui_kit_theme::color::to_hex;
use gpui_kit_theme::palette::{Palette, palette_with};
use gpui_kit_theme::roles::{self, RowLook};
use gpui_kit_theme::tokens::{
    CURSOR_BAR, FOCUS_RING, MARK_BAR, MARK_SLOT, PANE_UNDERLINE, RADIUS_CONTROL, RADIUS_SURFACE,
    ROW_HEIGHT_REMS, SHADOW, TEXT_REMS,
};
use serde_json::{Value, json};

const ACCENTS: [u32; 4] = [0xEA_00_5E, 0x00_78_D4, 0xF2_B7_05, 0x00_A8_6B];

fn main() {
    let (out, full) = parse_args();
    match run(&out, full) {
        Ok(true) => {}
        Ok(false) => {
            eprintln!(
                "palette_dump: report is red, see {}",
                out.join("report.json").display()
            );
            std::process::exit(1);
        }
        Err(error) => {
            eprintln!("palette_dump: {error}");
            std::process::exit(2);
        }
    }
}

fn parse_args() -> (PathBuf, bool) {
    let mut out = None;
    let mut full = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => out = args.next().map(PathBuf::from),
            "--full" => full = true,
            _ => {}
        }
    }
    (out.unwrap_or_else(|| PathBuf::from("out")), full)
}

fn run(out: &PathBuf, full: bool) -> Result<bool, String> {
    fs::create_dir_all(out).map_err(|error| error.to_string())?;

    let mut runs: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut values: BTreeMap<&'static str, Vec<Value>> = BTreeMap::new();
    let mut failures: BTreeMap<&'static str, Vec<Value>> = BTreeMap::new();
    let mut matrix = Vec::new();

    for mode in [ThemeMode::Dark, ThemeMode::Light] {
        for accent in ACCENTS {
            let accent = Hsla::from(rgb(accent));
            let palette = palette_with(accent, mode)?;
            let name = format!(
                "theme-{}-{}.json",
                mode_name(mode),
                to_hex(accent).trim_start_matches('#').to_ascii_lowercase()
            );
            write_json(&out.join(name), &theme_dump(mode, accent, &palette))?;
            matrix.push(matrix_entry(mode, accent, &palette));

            for check in checks::run(&palette).checks {
                *runs.entry(check.id).or_default() += 1;
                let run = json!({
                    "mode": mode_name(mode),
                    "accent": to_hex(accent),
                    "ok": check.ok,
                    "detail": check.detail,
                });
                values.entry(check.id).or_default().push(run.clone());
                if !check.ok {
                    failures.entry(check.id).or_default().push(run);
                }
            }
        }
    }

    let checks: Vec<Value> = runs
        .into_iter()
        .map(|(id, count)| {
            let failed = failures.remove(id).unwrap_or_default();
            let ok = failed.is_empty();
            let detail = if full {
                json!({"runs": count, "values": values.remove(id).unwrap_or_default()})
            } else if ok {
                json!({"runs": count})
            } else {
                json!({"runs": count, "failures": failed})
            };
            json!({"id": id, "ok": ok, "detail": detail})
        })
        .collect();
    let ok = checks.iter().all(|check| check["ok"] == true);
    write_json(
        &out.join("report.json"),
        &json!({"ok": ok, "matrix": matrix, "checks": checks}),
    )?;
    Ok(ok)
}

fn matrix_entry(mode: ThemeMode, accent: Hsla, palette: &Palette) -> Value {
    let mut fills = serde_json::Map::new();
    let mut fills_rgb = serde_json::Map::new();
    for (name, color) in checks::state_fills(palette) {
        fills.insert(name.to_string(), json!(to_hex(color)));
        let rgba = Rgba::from(color);
        fills_rgb.insert(name.to_string(), json!([rgba.r, rgba.g, rgba.b, rgba.a]));
    }
    json!({
        "mode": mode_name(mode),
        "accent": to_hex(accent),
        "fills": fills,
        "fills_rgb": fills_rgb,
    })
}

fn theme_dump(mode: ThemeMode, accent: Hsla, palette: &Palette) -> Value {
    let marked = RowLook {
        marked: true,
        ..RowLook::default()
    };
    json!({
        "mode": mode_name(mode),
        "accent": {"hex": to_hex(accent), "source": "fixed"},
        "palette": {
            "window": to_hex(palette.window),
            "content": to_hex(palette.content),
            "chrome": to_hex(palette.chrome),
            "title_bar": to_hex(palette.title_bar),
            "panel": to_hex(palette.panel),
            "row_alt": to_hex(palette.row_alt),
            "row_hover": to_hex(palette.row_hover),
            "row_selected": to_hex(palette.row_selected),
            "row_selected_text": to_hex(palette.row_selected_text),
            "framework_selection": palette.framework_selection.map(to_hex),
            "border": to_hex(palette.border),
            "text": to_hex(palette.text),
            "text_muted": to_hex(palette.text_muted),
            "text_on_accent": to_hex(palette.text_on_accent),
            "accent": to_hex(palette.accent),
            "accent_hover": palette.accent_hover.map(to_hex),
            "accent_pressed": palette.accent_pressed.map(to_hex),
            "link": to_hex(palette.link),
            "link_hover": to_hex(palette.link_hover),
            "control": to_hex(palette.control),
            "control_hover": to_hex(palette.control_hover),
            "info": to_hex(palette.info),
            "success": to_hex(palette.success),
            "warning": to_hex(palette.warning),
            "destructive": to_hex(palette.destructive),
            "danger": to_hex(palette.danger),
            "folder": to_hex(palette.folder),
            "mark": to_hex(palette.mark),
            "mark_on_cursor": palette.mark_on_cursor.map(to_hex),
        },
        "row": {
            "normal": row_dump(RowLook::default(), palette),
            "hover": row_dump(RowLook { hover: true, ..RowLook::default() }, palette),
            "marked": row_dump(marked, palette),
            "cursor_inactive": row_dump(RowLook { cursor: true, active: false, ..RowLook::default() }, palette),
            "cursor_active": row_dump(RowLook { cursor: true, active: true, ..RowLook::default() }, palette),
        },
        "icons": {
            "folder": to_hex(roles::folder_icon(palette)),
            "file": to_hex(roles::file_icon(palette)),
            // The parent row has no separate icon role yet.
            "parent": Value::Null,
        },
        "tokens": {
            "text_rems": TEXT_REMS,
            "row_height_rems": ROW_HEIGHT_REMS,
            "mark_bar_px": f32::from(MARK_BAR),
            "mark_slot_px": f32::from(MARK_SLOT),
            "cursor_bar_px": f32::from(CURSOR_BAR),
            "pane_underline_px": f32::from(PANE_UNDERLINE),
            "radius_control": RADIUS_CONTROL,
            "radius_surface": RADIUS_SURFACE,
            "focus_ring": FOCUS_RING,
            "shadow": SHADOW,
        },
    })
}

fn row_dump(look: RowLook, palette: &Palette) -> Value {
    json!({
        "fill": to_hex(roles::row_background(look, palette)),
        "text": to_hex(roles::row_foreground(look, palette)),
        "name": to_hex(roles::row_name_foreground(look, palette)),
        "bar": roles::mark_bar(look, palette).map(to_hex),
    })
}

fn mode_name(mode: ThemeMode) -> &'static str {
    if mode.is_dark() { "dark" } else { "light" }
}

fn write_json(path: &PathBuf, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

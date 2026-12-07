//! The gray family theme: one shade value drives every surface and text role.
//!
//! Only the accent is not gray: it comes from the system, and the family accent
//! is the fallback. Surfaces are steps of lightness from the window; text is
//! picked for contrast against it, never by hand.

use gpui_kit::Hsla;

use crate::color::{mix_towards, muted_text, text_on, to_hex};
use crate::palette::ThemeConfig;

/// The one knob of the gray theme. Positive is lighter in both modes, negative
/// is darker. Every surface, border and text role is derived from it.
pub const GRAY_SHADE: f32 = 0.0;

/// Window lightness of the dark gray theme at shade 0.
const DARK_WINDOW: f32 = 0.125;
/// Window lightness of the light gray theme at shade 0.
const LIGHT_WINDOW: f32 = 0.96;
/// Window lightness change per shade unit.
const SHADE_STEP: f32 = 0.04;
/// Muted text must still read on the window (WCAG AA for body text is 4.5). The
/// target carries a margin: the hex value is rounded after the search.
const MIN_MUTED_CONTRAST: f32 = 4.6;

/// Builds the gray document for one mode from the family document.
///
/// Roles the gray theme does not own (accent, semantic colors, `mark`) come from
/// `base`; everything else is computed from `shade`.
pub fn gray_config(base: &ThemeConfig, dark: bool, shade: f32) -> ThemeConfig {
    let direction = if dark { 1.0 } else { -1.0 };
    let window_l = if dark {
        (DARK_WINDOW + SHADE_STEP * shade).clamp(0.04, 0.30)
    } else {
        (LIGHT_WINDOW + SHADE_STEP * shade).clamp(0.80, 0.99)
    };
    // Each surface steps away from the window in the mode's direction: up in
    // dark mode, down in light mode.
    let step = |delta: f32| to_hex(gray(window_l + direction * delta));
    let window = gray(window_l);
    let text = text_on(window);
    let muted = muted_text(text, window, MIN_MUTED_CONTRAST);
    // Folder icons stay neutral gray and readable, but distinct from `text_muted`
    // (`file_icon`) so `icon.role_colours` holds in the gray theme too.
    let folder = mix_towards(text, muted, 0.45);
    ThemeConfig {
        window: to_hex(window),
        chrome: step(0.02),
        panel: step(0.05),
        row_alt: step(0.015),
        row_hover: step(0.07),
        row_selected: step(0.12),
        border: step(0.20),
        control: step(0.09),
        control_hover: step(0.15),
        text: to_hex(text),
        text_muted: to_hex(muted),
        folder: to_hex(folder),
        ..base.clone()
    }
}

/// A neutral gray: no hue, no saturation, lightness `l`.
fn gray(l: f32) -> Hsla {
    Hsla {
        h: 0.0,
        s: 0.0,
        l,
        a: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::contrast_ratio;
    use crate::palette::ThemeDocuments;

    fn mode(dark: bool) -> gpui_kit::component::theme::ThemeMode {
        if dark {
            gpui_kit::component::theme::ThemeMode::Dark
        } else {
            gpui_kit::component::theme::ThemeMode::Light
        }
    }

    fn family() -> ThemeDocuments {
        ThemeDocuments::embedded().expect("embedded documents")
    }

    #[test]
    fn every_shade_keeps_text_readable_in_both_modes() {
        let documents = family();
        for shade in [-2.0, -1.0, 0.0, 1.0, 2.0] {
            for dark in [true, false] {
                let config = gray_config(&documents.dark, dark, shade);
                let palette = config
                    .resolve(mode(dark), &crate::Overrides::default())
                    .expect("gray resolves");
                let text = contrast_ratio(palette.text, palette.window);
                let muted = contrast_ratio(palette.text_muted, palette.window);
                assert!(text >= 7.0, "shade {shade} dark {dark}: text {text:.2}");
                assert!(
                    muted >= MIN_MUTED_CONTRAST,
                    "shade {shade} dark {dark}: muted {muted:.2}"
                );
            }
        }
    }

    #[test]
    fn surfaces_form_one_ladder_away_from_the_window() {
        let documents = family();
        for dark in [true, false] {
            let config = gray_config(&documents.dark, dark, GRAY_SHADE);
            let palette = config
                .resolve(mode(dark), &crate::Overrides::default())
                .expect("resolves");
            let l = |c: Hsla| c.l;
            let order = [
                palette.window,
                palette.chrome,
                palette.panel,
                palette.row_hover,
                palette.row_selected,
                palette.border,
            ];
            for pair in order.windows(2) {
                if dark {
                    assert!(
                        l(pair[0]) < l(pair[1]),
                        "dark ladder: {:?} < {:?}",
                        pair[0],
                        pair[1]
                    );
                } else {
                    assert!(
                        l(pair[0]) > l(pair[1]),
                        "light ladder: {:?} > {:?}",
                        pair[0],
                        pair[1]
                    );
                }
            }
            assert!(contrast_ratio(palette.border, palette.window) >= 1.3);
        }
    }

    #[test]
    fn shade_moves_the_whole_ladder_at_once() {
        let documents = family();
        let lighter = gray_config(&documents.dark, true, 1.0);
        let base = gray_config(&documents.dark, true, 0.0);
        assert_ne!(lighter.window, base.window);
        assert_ne!(lighter.border, base.border);
        assert_eq!(lighter.accent, base.accent, "accent is not gray");
    }

    #[test]
    fn folder_and_file_icons_stay_distinct_at_every_shade() {
        let documents = family();
        for shade in [-2.0, -1.0, 0.0, 1.0, 2.0] {
            for dark in [true, false] {
                let config = gray_config(&documents.dark, dark, shade);
                let palette = config
                    .resolve(mode(dark), &crate::Overrides::default())
                    .expect("gray resolves");
                let folder = crate::roles::folder_icon(&palette);
                let file = crate::roles::file_icon(&palette);
                assert_ne!(
                    crate::color::to_hex(folder),
                    crate::color::to_hex(file),
                    "shade {shade} dark {dark}: folder and file icons merge"
                );
                let report = crate::checks::run(&palette);
                let icons = report
                    .checks
                    .iter()
                    .find(|check| check.id == "icon.role_colours")
                    .expect("icon check exists");
                assert!(icons.ok, "shade {shade} dark {dark}: {:?}", icons.detail);
            }
        }
    }

    #[test]
    fn gray_theme_passes_family_checks_in_both_modes() {
        let documents = family();
        for (config, dark) in [(&documents.gray_dark, true), (&documents.gray_light, false)] {
            let palette = config
                .resolve(mode(dark), &crate::Overrides::default())
                .expect("gray resolves");
            let report = crate::checks::run(&palette);
            assert!(report.ok, "dark={dark}: {:?}", report.failed());
        }
    }
}

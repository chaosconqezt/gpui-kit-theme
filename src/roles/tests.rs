//! Role tests: two channels, no fill for marks.
//!
//! The mark owns the name colour and the strip; only the cursor fills a row.
//! The role must not depend on the accent, so both family documents are
//! checked against one fixed accent.

use gpui_kit::component::theme::ThemeMode;
use gpui_kit::{Hsla, rgb};

use super::*;
use crate::color::{contrast_ratio, delta_e2000};
use crate::palette::{Palette, palette_with};

/// Both family documents, one accent: roles must not depend on the accent.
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
fn marked_row_has_no_fill() {
    for (mode, palette) in palettes() {
        let marked = RowLook {
            marked: true,
            ..RowLook::default()
        };
        assert_eq!(
            row_background(marked, &palette),
            palette.content,
            "{mode}: отметка заливает строку — так в Commander не бывает"
        );
        assert_eq!(row_name_foreground(marked, &palette), marked_name(&palette));
        assert_eq!(mark_bar(marked, &palette), Some(mark_color(&palette)));
    }
}

#[test]
fn cursor_is_the_only_filled_row_and_is_the_same_in_both_panes() {
    for (mode, palette) in palettes() {
        for active in [true, false] {
            let look = RowLook {
                cursor: true,
                active,
                ..RowLook::default()
            };
            assert_eq!(
                row_background(look, &palette),
                palette.accent.alpha(1.0),
                "{mode}/active={active}: курсор должен быть акцентным в обеих панелях"
            );
            assert_eq!(
                row_name_foreground(look, &palette),
                cursor_foreground(&palette)
            );
        }
    }
}

#[test]
fn marked_row_under_the_cursor_keeps_the_strip() {
    for (mode, palette) in palettes() {
        let look = RowLook {
            cursor: true,
            marked: true,
            active: true,
            hover: false,
        };
        assert_eq!(row_background(look, &palette), palette.accent.alpha(1.0));
        let bar = mark_bar(look, &palette).expect("mark strip");
        let contrast = contrast_ratio(bar, row_background(look, &palette));
        assert!(
            contrast >= 3.0,
            "{mode}: под курсором полоса отметки не видна, контраст {contrast:.2}"
        );
    }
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

        for (label, look) in [("активный", active), ("неактивный", inactive)] {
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

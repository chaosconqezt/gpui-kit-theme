use std::rc::Rc;

use gpui_kit::component::theme::{
    Colorize as _, Theme as FrameworkTheme, ThemeConfig as FrameworkThemeConfig, ThemeMode,
};
use gpui_kit::{Hsla, rgb};
use gpui_kit_theme::{Overrides, ThemeConfig, ThemeDocuments, roles};

fn dark_palette() -> gpui_kit_theme::Palette {
    ThemeConfig::embedded()
        .expect("embedded dark theme")
        .resolve(ThemeMode::Dark, &Overrides::default())
        .expect("default overrides")
}

fn light_palette() -> gpui_kit_theme::Palette {
    ThemeConfig::embedded_light()
        .expect("embedded light theme")
        .resolve(ThemeMode::Light, &Overrides::default())
        .expect("default overrides")
}

#[test]
fn embedded_themes_are_valid() {
    let dark = dark_palette();
    assert!(dark.window.l < dark.text.l);
    assert!(dark.panel.l > dark.window.l);
    // The active title bar is its own Explorer role, not the chrome fill.
    assert_eq!(dark.title_bar, Hsla::from(rgb(0x0A_0A_0A)));

    let light = light_palette();
    assert!(light.window.l > light.text.l);
    assert!(light.panel.l < light.window.l);
    assert!(light.text_muted.l > light.text.l);
    assert_eq!(light.title_bar, Hsla::from(rgb(0xFF_FF_FF)));
}

#[test]
fn light_document_is_a_real_family_light_scheme() {
    let light = light_palette();
    // The accent must stay dark enough for white label text and for links on
    // the window surface.
    assert!(light.accent.l < 0.35, "light accent: {}", light.accent.l);
    assert_eq!(light.text_on_accent, Hsla::from(rgb(0xFF_FF_FF)));
    assert!(light.text_muted.l > light.text.l);
    assert!(light.border.l < light.window.l);
}

#[test]
fn light_theme_maps_onto_the_light_framework_base() {
    let light = light_palette();
    let colors = light.to_theme_color(ThemeMode::Light);

    assert_eq!(colors.background, light.window);
    assert_eq!(colors.foreground, light.text);
    assert_eq!(colors.primary, light.accent);
    // A light overlay is an ink scrim, not a translucent white window.
    assert!(colors.overlay.l < 0.5);
}

#[test]
fn accent_override_changes_the_family_accent() {
    let config = ThemeConfig::embedded().expect("embedded theme");
    let base = config
        .resolve(ThemeMode::Dark, &Overrides::default())
        .expect("default overrides");
    let red = Hsla::from(rgb(0xDC2626));
    let palette = config
        .resolve(ThemeMode::Dark, &Overrides::default().with_accent(red))
        .expect("accent override");

    assert!((palette.accent.l - base.accent.l).abs() > f32::EPSILON);
    assert!((palette.accent.l - red.l).abs() < f32::EPSILON);
}

#[test]
fn background_override_derives_a_darker_surface_ladder() {
    let config = ThemeConfig::embedded().expect("embedded theme");
    let dark = Hsla::from(rgb(0x0B0A09));
    let palette = config
        .resolve(ThemeMode::Dark, &Overrides::default().with_background(dark))
        .expect("background override");

    assert!((palette.window.l - dark.l).abs() < f32::EPSILON);
    assert!(palette.panel.l > palette.window.l);
    assert!(palette.border.l > palette.panel.l);
}

#[test]
fn light_background_override_derives_a_light_surface_ladder() {
    let config = ThemeConfig::embedded_light().expect("embedded theme");
    let light = Hsla::from(rgb(0xF2EFEA));
    let palette = config
        .resolve(
            ThemeMode::Light,
            &Overrides::default().with_background(light),
        )
        .expect("background override");

    assert!((palette.window.l - light.l).abs() < f32::EPSILON);
    assert!(palette.content.l > palette.window.l);
    assert!(palette.chrome.l <= palette.window.l);
    assert!(palette.panel.l < palette.chrome.l);
    assert!(palette.control.l < palette.panel.l);
    assert!(palette.border.l < palette.control.l);
}

#[test]
fn background_override_must_match_the_mode() {
    let dark = ThemeConfig::embedded().expect("embedded theme");
    let light_surface = Hsla::from(rgb(0xF7F5F2));
    let error = dark
        .resolve(
            ThemeMode::Dark,
            &Overrides::default().with_background(light_surface),
        )
        .expect_err("a light background must not use the dark ladder");
    assert!(error.contains("dark"), "{error}");

    let light = ThemeConfig::embedded_light().expect("embedded theme");
    let dark_surface = Hsla::from(rgb(0x0B0A09));
    let error = light
        .resolve(
            ThemeMode::Light,
            &Overrides::default().with_background(dark_surface),
        )
        .expect_err("a dark background must not use the light ladder");
    assert!(error.contains("light"), "{error}");
}

#[test]
fn accent_selection_is_solid_and_distinct_from_the_row() {
    let config = ThemeConfig::embedded().expect("embedded theme");
    let red = Hsla::from(rgb(0xDC2626));
    let palette = config
        .resolve(ThemeMode::Dark, &Overrides::default().with_accent(red))
        .expect("accent override");

    assert!((palette.row_selected.a - 1.0).abs() < f32::EPSILON);
    assert_ne!(roles::selection_background(&palette), palette.content);
}

#[test]
fn text_on_accent_uses_the_better_contrast() {
    let config = ThemeConfig::embedded().expect("embedded theme");
    // A saturated blue has mid HSL lightness, but needs white text.
    let blue = Hsla::from(rgb(0x0000FF));
    let palette = config
        .resolve(ThemeMode::Dark, &Overrides::default().with_accent(blue))
        .expect("accent override");

    assert_eq!(palette.text_on_accent, Hsla::from(rgb(0xFF_FF_FF)));
}

#[test]
fn charts_use_family_semantic_roles() {
    let palette = dark_palette();
    let colors = palette.to_theme_color(ThemeMode::Dark);

    assert_eq!(colors.chart_bullish, palette.success);
    assert_eq!(colors.chart_bearish, palette.danger);
}

#[test]
fn panel_and_control_overrides_replace_their_surfaces() {
    let config = ThemeConfig::embedded().expect("embedded theme");
    let panel = Hsla::from(rgb(0x112233));
    let control = Hsla::from(rgb(0x223344));
    let palette = config
        .resolve(
            ThemeMode::Dark,
            &Overrides::default().with_panel(panel).with_control(control),
        )
        .expect("surface overrides");

    assert_eq!(palette.panel, panel);
    assert_eq!(palette.control, control);
}

#[test]
fn alpha_in_hex_is_preserved() {
    let text = include_str!("../themes/family-dark.json").replace("#DDB27C", "#DDB27C80");
    let config = ThemeConfig::parse(&text).expect("valid JSON");
    let palette = config
        .resolve(ThemeMode::Dark, &Overrides::default())
        .expect("alpha colour");

    assert!((palette.accent.a - 128.0 / 255.0).abs() < 0.001);
}

#[test]
fn invalid_colour_is_reported() {
    let broken = include_str!("../themes/family-dark.json").replace("#DDB27C", "gold");
    let config = ThemeConfig::parse(&broken).expect("valid JSON");
    let error = config
        .resolve(ThemeMode::Dark, &Overrides::default())
        .expect_err("invalid colour");
    assert!(error.contains("gold"));
}

#[test]
fn documents_pair_the_family_modes() {
    let documents = ThemeDocuments::embedded().expect("embedded documents");
    assert!(documents.dark.window.starts_with('#'));
    assert!(documents.light.window.starts_with('#'));
    assert_ne!(documents.dark.window, documents.light.window);
}

#[test]
fn palette_reads_back_the_theme_roles() {
    let palette = dark_palette();
    let colors = palette.to_theme_color(ThemeMode::Dark);
    let read = gpui_kit_theme::Palette::from_theme_color(&colors);

    assert_eq!(read.window.to_hex(), palette.window.to_hex());
    assert_eq!(read.content.to_hex(), palette.content.to_hex());
    assert_eq!(read.chrome.to_hex(), palette.chrome.to_hex());
    assert_eq!(read.title_bar.to_hex(), palette.title_bar.to_hex());
    assert_eq!(read.text.to_hex(), palette.text.to_hex());
    assert_eq!(read.accent.to_hex(), palette.accent.to_hex());
    assert_eq!(read.row_selected.to_hex(), palette.row_selected.to_hex());
    assert_eq!(
        read.row_selected_text.to_hex(),
        palette.row_selected_text.to_hex()
    );
    assert_eq!(read.control.to_hex(), palette.control.to_hex());
    assert_eq!(read.input.to_hex(), palette.input.to_hex());
    assert_eq!(read.folder.to_hex(), palette.folder.to_hex());
}

#[test]
fn registered_framework_theme_keeps_family_colors_and_name() {
    let palette = dark_palette();
    let mut config = FrameworkThemeConfig::default();
    config.name = "Family Dark".into();
    config.mode = ThemeMode::Dark;
    config.colors = palette
        .to_theme_config_colors(ThemeMode::Dark)
        .expect("framework color names");

    let config = Rc::new(config);
    let mut theme = FrameworkTheme::default();
    theme.apply_config(&config);

    assert_eq!(theme.theme_name(), "Family Dark");
    assert_eq!(theme.mode, ThemeMode::Dark);
    assert_eq!(theme.background.to_hex(), palette.window.to_hex());
    assert_eq!(theme.foreground.to_hex(), palette.text.to_hex());
    assert_eq!(theme.primary.to_hex(), palette.accent.to_hex());
    assert_eq!(theme.border.to_hex(), palette.border.to_hex());
    assert_eq!(theme.input.to_hex(), palette.input.to_hex());
    assert_eq!(theme.title_bar.to_hex(), "#0A0A0A");
    // The framework's default background must not survive the registration.
    assert_ne!(
        theme.background.to_hex(),
        gpui_kit::component::theme::ThemeColor::light()
            .background
            .to_hex()
    );
}

#[test]
fn light_framework_theme_registers_its_own_half() {
    let palette = light_palette();
    let mut config = FrameworkThemeConfig::default();
    config.name = "Family Light".into();
    config.mode = ThemeMode::Light;
    config.colors = palette
        .to_theme_config_colors(ThemeMode::Light)
        .expect("framework color names");

    let mut theme = FrameworkTheme::default();
    theme.apply_config(&Rc::new(config));

    assert_eq!(theme.theme_name(), "Family Light");
    assert_eq!(theme.background.to_hex(), palette.window.to_hex());
    assert_eq!(theme.foreground.to_hex(), palette.text.to_hex());
}

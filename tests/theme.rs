use gpui_kit::{Hsla, rgb};
use gpui_kit_theme::{Overrides, ThemeConfig};

#[test]
fn embedded_theme_is_valid() {
    let config = ThemeConfig::embedded().expect("embedded theme");
    let palette = config
        .resolve(&Overrides::default())
        .expect("default overrides");
    assert!(palette.window.l < palette.text.l);
    assert!(palette.panel.l > palette.window.l);
}

#[test]
fn accent_override_changes_the_family_accent() {
    let config = ThemeConfig::embedded().expect("embedded theme");
    let base = config
        .resolve(&Overrides::default())
        .expect("default overrides");
    let red = Hsla::from(rgb(0xDC2626));
    let palette = config
        .resolve(&Overrides {
            accent: Some(red),
            ..Default::default()
        })
        .expect("accent override");

    assert!((palette.accent.l - base.accent.l).abs() > f32::EPSILON);
    assert!((palette.accent.l - red.l).abs() < f32::EPSILON);
}

#[test]
fn background_override_derives_a_darker_surface_ladder() {
    let config = ThemeConfig::embedded().expect("embedded theme");
    let dark = Hsla::from(rgb(0x0B0A09));
    let palette = config
        .resolve(&Overrides {
            background: Some(dark),
            ..Default::default()
        })
        .expect("background override");

    assert!((palette.window.l - dark.l).abs() < f32::EPSILON);
    assert!(palette.panel.l > palette.window.l);
    assert!(palette.border.l > palette.panel.l);
}

#[test]
fn invalid_colour_is_reported() {
    let broken = include_str!("../themes/family-dark.json").replace("#DDB27C", "gold");
    let config = ThemeConfig::parse(&broken).expect("valid JSON");
    let error = config
        .resolve(&Overrides::default())
        .expect_err("invalid colour");
    assert!(error.contains("gold"));
}

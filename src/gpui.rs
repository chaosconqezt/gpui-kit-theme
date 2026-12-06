//! Bridge between the family palette and GPUI Kit's global theme.

use std::rc::Rc;

use gpui_kit::component::highlighter::HighlightThemeStyle;
use gpui_kit::component::theme::{
    ActiveTheme as _, Theme, ThemeConfig as FrameworkThemeConfig, ThemeMode, ThemeRegistry,
};
use gpui_kit::{App, Global, Subscription, Window};

use crate::overrides::{AccentSource, ColorSource, Overrides};
use crate::palette::{Palette, ThemeConfig, ThemeDocuments};
use crate::preferences::ThemePreference;
use crate::system::{self, SystemLook};
use crate::tokens;

/// The exact resolved [`Palette`] installed by [`apply`].
///
/// `ThemeColor` does not carry every family role (the separate selected-row
/// text, `destructive`, `folder`), so applications read this global instead of
/// rebuilding a palette from the framework colors.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct ActivePalette(pub Palette);

impl Global for ActivePalette {}

/// Returns the resolved palette installed by [`apply`].
///
/// Falls back to [`Palette::from_theme_color`] when the family theme has not
/// been installed yet, so a view can always ask for the family roles.
pub fn active_palette(cx: &App) -> Palette {
    if cx.has_global::<ActivePalette>() {
        cx.global::<ActivePalette>().0
    } else {
        Palette::from_theme_color(cx.theme())
    }
}

/// Installs the embedded family theme on a window.
///
/// Call this after `gpui_kit::init(cx)`, which installs the theme globals.
pub fn install(window: &mut Window, cx: &mut App, overrides: &Overrides) -> Result<(), String> {
    let documents = ThemeDocuments::embedded()?;
    apply(
        ThemePreference::System,
        &documents,
        overrides,
        Some(&*window),
        cx,
    )
}

/// Applies the family documents, the product preference and application
/// overrides.
///
/// Typography, radii and focus treatment are shared by every family member.
/// Each mode gets its document: dark and light are both registered with the
/// framework, so a later `Theme::change` keeps the family colors instead of
/// falling back to the framework default.
///
/// Call this after `gpui_kit::init(cx)`, which installs the theme globals.
pub fn apply(
    preference: ThemePreference,
    documents: &ThemeDocuments,
    overrides: &Overrides,
    window: Option<&Window>,
    cx: &mut App,
) -> Result<(), String> {
    if !cx.has_global::<Theme>() || !cx.has_global::<ThemeRegistry>() {
        return Err("gpui_kit::init(cx) must run before installing the family theme".to_string());
    }

    let appearance = window
        .map(Window::appearance)
        .unwrap_or_else(|| cx.window_appearance());
    let look = system::look();
    // Without a window, GPUI may not know the appearance yet. The system
    // background is the reliable source: a dark surface means the system is in
    // dark mode, whatever the default `WindowAppearance` says.
    let system_mode = look
        .background
        .map(|background| {
            if background.l < 0.5 {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            }
        })
        .unwrap_or_else(|| appearance.into());
    let mode = match preference {
        ThemePreference::System => system_mode,
        ThemePreference::Light => ThemeMode::Light,
        ThemePreference::Dark => ThemeMode::Dark,
    };
    // Resolve both documents before switching the mode: a malformed document
    // must not leave the window on the framework's default theme.
    let dark_palette = palette_for(
        ThemeMode::Dark,
        system_mode,
        &documents.dark,
        overrides,
        &look,
    )?;
    let light_palette = palette_for(
        ThemeMode::Light,
        system_mode,
        &documents.light,
        overrides,
        &look,
    )?;
    let dark = framework_config("Family Dark", ThemeMode::Dark, &dark_palette, &look)?;
    let light = framework_config("Family Light", ThemeMode::Light, &light_palette, &look)?;
    let (active, resolved, colors) = if mode.is_dark() {
        (
            dark.clone(),
            dark_palette,
            dark_palette.to_theme_color(mode),
        )
    } else {
        (
            light.clone(),
            light_palette,
            light_palette.to_theme_color(mode),
        )
    };

    cx.set_global(ActivePalette(resolved));
    Theme::update(cx, move |theme| {
        theme.dark_theme = dark;
        theme.light_theme = light;
        theme.apply_config(&active);
        // A registered theme file clamps active-row and selection opacity to
        // the framework's translucent limits. The family paints selection as
        // a solid surface, so put the resolved colors back after the config.
        theme.colors = colors;
        theme.focus_ring = tokens::FOCUS_RING;
    });

    // Windows paints a native caption from the personalization colors and can
    // report it as gray, black or an accent tint on different machines. The
    // family owns the title bar, so pin the real caption to the resolved role.
    // High contrast keeps the system caption: it is a system contract.
    if !look.high_contrast
        && let Some(window) = window
    {
        system::style_title_bar(window, &resolved);
    }

    Ok(())
}

/// Pins the native title bar of a window that [`apply`] did not open.
///
/// Family applications open viewer, editor and dialog windows after the main
/// one; Windows paints each native caption from the personalization colors, so
/// call this from those windows' build closures to give them the same title bar
/// as the main window.
pub fn style_title_bar(window: &Window, cx: &App) {
    if system::look().high_contrast {
        return;
    }
    system::style_title_bar(window, &active_palette(cx));
}

/// Applies the family theme again whenever the system appearance changes.
///
/// Only [`ThemePreference::System`] follows the operating system; an explicit
/// light or dark choice ignores the event. Keep the returned subscription
/// alive: dropping it stops the updates.
///
/// The watcher is deliberately opt-in. An application that owns its own type
/// scale (7ruzt's `FontScale`) must apply it after every family update, and two
/// automatic watchers would race each other.
pub fn watch(
    preference: ThemePreference,
    documents: ThemeDocuments,
    overrides: Overrides,
    window: &Window,
    _cx: &mut App,
) -> Subscription {
    window.observe_window_appearance(move |window, cx| {
        if preference == ThemePreference::System {
            // Both documents are embedded and validated by the caller, so a
            // failure here is only a locked-in theme, not a reason to crash.
            let _ = apply(preference, &documents, &overrides, Some(window), cx);
        }
    })
}

/// Resolves one mode, honouring high contrast, system colors and the accent
/// request.
fn palette_for(
    mode: ThemeMode,
    system_mode: ThemeMode,
    document: &ThemeConfig,
    overrides: &Overrides,
    look: &SystemLook,
) -> Result<Palette, String> {
    if look.high_contrast
        && let Some(colors) = &look.high_contrast_colors
    {
        return Ok(Palette::from_high_contrast(colors));
    }

    let use_system = overrides.color_source == ColorSource::System
        && mode == system_mode
        && look.background.is_some()
        && look.foreground.is_some();
    let mut palette = if use_system {
        Palette::from_system(look, mode, document, overrides)?
    } else {
        document.resolve(mode, overrides)?
    };

    if !use_system
        && overrides.accent.is_none()
        && overrides.accent_source == AccentSource::System
        && let Some(accent) = look.accent
    {
        // Pick the ramp half that matches the requested mode: light mode
        // darkens on hover/press, dark mode brightens.
        let (hover, pressed) = if mode.is_dark() {
            (look.accent_hover, look.accent_pressed)
        } else {
            (look.accent_pressed, look.accent_dark2)
        };
        palette.set_accent(accent, hover, pressed);
    }

    Ok(palette)
}

/// Builds the framework theme file that `Theme::change` reloads.
fn framework_config(
    name: &str,
    mode: ThemeMode,
    palette: &Palette,
    look: &SystemLook,
) -> Result<Rc<FrameworkThemeConfig>, String> {
    let colors = palette.to_theme_color(mode);
    let mut config = FrameworkThemeConfig::default();
    config.name = name.into();
    config.mode = mode;
    config.colors = palette.to_theme_config_colors(mode)?;
    config.font_size = Some(look.rem_size);
    config.font_family = look.font_family.clone().map(Into::into);
    config.radius = Some(tokens::RADIUS_CONTROL as usize);
    config.radius_lg = Some(tokens::RADIUS_SURFACE as usize);
    config.shadow = Some(tokens::SHADOW);

    // Editors and text areas paint their own surface from the highlight theme;
    // keep it on the content canvas rather than the button fill. Single-line
    // inputs take their well from `ThemeColor::input`, which the palette already
    // resolves as a recessed dark tone.
    let mut highlight = HighlightThemeStyle::default();
    highlight.editor_background = Some(colors.table);
    highlight.editor_foreground = Some(colors.foreground);
    config.highlight = Some(highlight);

    Ok(Rc::new(config))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::parse_hex;

    fn system_look() -> SystemLook {
        SystemLook {
            font_family: None,
            rem_size: 13.7,
            text_scale: 1.0,
            accent: Some(parse_hex("#0078D4").expect("accent")),
            accent_hover: None,
            accent_pressed: None,
            accent_light2: None,
            accent_dark2: None,
            background: Some(parse_hex("#F3F3F3").expect("background")),
            foreground: Some(parse_hex("#1A1A1A").expect("foreground")),
            colors: None,
            high_contrast: false,
            high_contrast_colors: None,
        }
    }

    #[test]
    fn system_colors_replace_family_surfaces_in_the_matching_mode() {
        let document = ThemeConfig::embedded_light().expect("light document");
        let family = document
            .resolve(ThemeMode::Light, &Overrides::default())
            .expect("family palette");
        let look = system_look();

        let palette = palette_for(
            ThemeMode::Light,
            ThemeMode::Light,
            &document,
            &Overrides::default(),
            &look,
        )
        .expect("system palette");

        assert_eq!(palette.window, look.background.unwrap());
        assert_eq!(palette.text, look.foreground.unwrap());
        assert_ne!(palette.window, family.window);
        assert!(palette.content.l > palette.window.l);
        assert!(palette.chrome.l <= palette.window.l);
        assert!(palette.panel.l < palette.chrome.l);
        assert!(palette.control.l < palette.panel.l);
        assert!(palette.border.l < palette.control.l);
        assert_ne!(palette.title_bar, palette.chrome);
    }

    #[test]
    fn family_color_source_keeps_the_document() {
        let document = ThemeConfig::embedded_light().expect("light document");
        let look = system_look();
        let palette = palette_for(
            ThemeMode::Light,
            ThemeMode::Light,
            &document,
            &Overrides::default()
                .with_family_colors()
                .with_family_accent(),
            &look,
        )
        .expect("family palette");

        assert_ne!(palette.window, look.background.unwrap());
        assert_eq!(palette.accent, parse_hex(&document.accent).expect("accent"));
    }
}

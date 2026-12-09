//! Bridge between the family palette and GPUI Kit's global theme.

use std::rc::Rc;

use gpui_kit::component::highlighter::HighlightThemeStyle;
use gpui_kit::component::theme::{
    ActiveTheme as _, Theme, ThemeConfig as FrameworkThemeConfig, ThemeMode, ThemeRegistry,
};
use gpui_kit::{App, Global, Hsla, Subscription, Window, rgb};

use crate::overrides::{AccentSource, ColorSource, Overrides};
use crate::palette::{Palette, Radii, ThemeConfig, ThemeDocuments};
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

    // Family UI is motionless, independently of the operating-system default.
    // The framework consults this preference for dropdowns, tooltips, input
    // transitions and scrollbar fades; apply it again with every theme change.
    gpui_kit::base::set_reduce_motion_preference(
        gpui_kit::base::ReduceMotionPreference::Reduce,
        cx,
    );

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
    let preference = preference.normalize();
    let mode = match preference {
        ThemePreference::Light => ThemeMode::Light,
        ThemePreference::Dark => ThemeMode::Dark,
        _ => system_mode,
    };
    // Document-driven themes (such as Gray) take no system surfaces, only the
    // system accent, so their ladder looks the same whatever Windows reports.
    let doc_overrides = Overrides {
        color_source: ColorSource::Family,
        ..*overrides
    };
    let overrides = if preference.uses_document_surfaces() {
        &doc_overrides
    } else {
        overrides
    };
    let (dark_document, light_document) = documents.pair(preference);
    // Resolve both documents before switching the mode: a malformed document
    // must not leave the window on the framework's default theme.
    let dark_palette = palette_for(
        ThemeMode::Dark,
        system_mode,
        dark_document,
        overrides,
        &look,
    )?;
    let light_palette = palette_for(
        ThemeMode::Light,
        system_mode,
        light_document,
        overrides,
        &look,
    )?;
    let dark = framework_config(
        "Family Dark",
        ThemeMode::Dark,
        &dark_palette,
        &look,
        &documents.radii,
    )?;
    let light = framework_config(
        "Family Light",
        ThemeMode::Light,
        &light_palette,
        &look,
        &documents.radii,
    )?;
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
        // A theme built from solid colours projects a flat `title_bar` token,
        // and the framework's `ThemeToken` takes a colour, not a gradient, so
        // the caption's bend is painted by `title_bar::title_bar` itself.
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
/// Any theme where [`ThemePreference::follows_system`] is `true` follows the
/// operating system; an explicit light or dark choice ignores the event. Keep
/// the returned subscription alive: dropping it stops the updates.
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
        if preference.follows_system() {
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

    let from_os = overrides.color_source == ColorSource::System
        && look.background.is_some()
        && look.foreground.is_some();
    // The OS reports surfaces only for its own mode. A forced other mode gets the
    // standard Windows colors of that mode, so it is built the same way.
    let matches_os = mode == system_mode;
    let mut palette = if from_os {
        let source = if matches_os {
            look.clone()
        } else {
            standard_look(look, mode)
        };
        Palette::from_system(&source, mode, document, overrides)?
    } else {
        document.resolve(mode, overrides)?
    };

    // The live OS palette already carries its own accent; everything else takes
    // the system accent here when the request asks for it.
    let live_os = from_os && matches_os;
    if !live_os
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

/// The system look of a mode the OS is not currently in: the standard Windows
/// window and text colors of that mode, the accent and everything else as reported.
fn standard_look(look: &SystemLook, mode: ThemeMode) -> SystemLook {
    let (background, foreground) = if mode.is_dark() {
        (rgb(0x20_20_20), rgb(0xFF_FF_FF))
    } else {
        (rgb(0xFF_FF_FF), rgb(0x00_00_00))
    };
    SystemLook {
        background: Some(Hsla::from(background)),
        foreground: Some(Hsla::from(foreground)),
        colors: None,
        ..look.clone()
    }
}

/// Builds the framework theme file that `Theme::change` reloads.
fn framework_config(
    name: &str,
    mode: ThemeMode,
    palette: &Palette,
    look: &SystemLook,
    radii: &Radii,
) -> Result<Rc<FrameworkThemeConfig>, String> {
    let colors = palette.to_theme_color(mode);
    let mut config = FrameworkThemeConfig::default();
    config.name = name.into();
    config.mode = mode;
    config.colors = palette.to_theme_config_colors(mode)?;
    config.font_size = Some(look.rem_size);
    config.font_family = look.font_family.clone().map(Into::into);
    config.radius = Some(radii.control as usize);
    config.radius_lg = Some(radii.surface as usize);
    config.window_radius = Some(radii.window as usize);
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
    fn framework_config_mirrors_the_window_radius_token() {
        let document = ThemeConfig::embedded_light().expect("light document");
        let look = system_look();
        let palette = palette_for(
            ThemeMode::Light,
            ThemeMode::Light,
            &document,
            &Overrides::default(),
            &look,
        )
        .expect("family palette");
        let config = framework_config("test", ThemeMode::Light, &palette, &look, &Radii::default())
            .expect("framework config");
        assert_eq!(
            config.window_radius,
            Some(crate::tokens::RADIUS_WINDOW as usize),
            "the OS clips window corners by this radius; the theme must mirror it"
        );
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

#[cfg(test)]
mod forced_mode_tests {
    use super::*;

    /// A look as the OS reports it while in dark mode: surfaces and text only.
    fn dark_os_look() -> SystemLook {
        let mut look = system::look();
        look.background = Some(Hsla::from(rgb(0x20_20_20)));
        look.foreground = Some(Hsla::from(rgb(0xFF_FF_FF)));
        look.colors = None;
        look
    }

    #[test]
    fn forced_light_on_dark_os_uses_the_standard_light_window_not_the_family_document() {
        let documents = ThemeDocuments::embedded().expect("embedded");
        let palette = palette_for(
            ThemeMode::Light,
            ThemeMode::Dark,
            &documents.light,
            &Overrides::default(),
            &dark_os_look(),
        )
        .expect("palette");
        assert_eq!(palette.window, Hsla::from(rgb(0xFF_FF_FF)));
        assert!(palette.text.l < 0.5, "text is the standard dark ink");
    }

    #[test]
    fn forced_dark_on_light_os_uses_the_standard_dark_window() {
        let documents = ThemeDocuments::embedded().expect("embedded");
        let mut look = dark_os_look();
        look.background = Some(Hsla::from(rgb(0xFF_FF_FF)));
        look.foreground = Some(Hsla::from(rgb(0x00_00_00)));
        let palette = palette_for(
            ThemeMode::Dark,
            ThemeMode::Light,
            &documents.dark,
            &Overrides::default(),
            &look,
        )
        .expect("palette");
        assert_eq!(palette.window, Hsla::from(rgb(0x20_20_20)));
    }
}

//! The platform look the family follows: one type base and the system colors.
//!
//! The application does not invent a type scale. Windows reports the UI font it
//! draws its own body text with (`SPI_GETNONCLIENTMETRICS`), and every rem-based
//! token is derived from that single number, so text, spacing, controls and
//! icons zoom together. The same source supplies the accessibility text scale,
//! the personalization accent and the high-contrast palette.

use gpui_kit::{Hsla, Window};

use crate::palette::Palette;
use crate::tokens::TEXT_REMS;

/// Windows body text when the system reports nothing usable: 9 pt Segoe UI at
/// 96 DPI.
const FALLBACK_BODY_SIZE: f32 = 12.0;

/// The window `rem` base, as a multiple of the Windows body size.
const REM_PER_BODY_TEXT: f32 = 1.0 / TEXT_REMS;

/// Desktop applications read smaller than Explorer's file list at the same
/// reported size, so the family body text is one logical pixel larger than the
/// Windows UI size. Everything expressed in `rem` follows this boost.
const BODY_TEXT_BOOST: f32 = 1.0;

/// Sane bounds for a rem base; a wildly scaled system setting must not break
/// the layout beyond repair. 40 px still covers 225% "Make text bigger".
const MIN_REM: f32 = 11.0;
const MAX_REM: f32 = 40.0;

/// Window surface used when Windows reports its dark-mode background as plain
/// black. Explorer paints on a dark gray (`#202020`), not on `#000000`; pure
/// black leaves the panel ladder and borders invisible.
#[cfg(any(windows, test))]
const DARK_WINDOW_LIGHTNESS: f32 = 0.125;

/// Bounds for a usable window surface on the dark side.
#[cfg(any(windows, test))]
const DARK_WINDOW_FLOOR: f32 = 0.08;

/// The Windows accessibility text scale stays inside this range.
const MIN_TEXT_SCALE: f32 = 1.0;
const MAX_TEXT_SCALE: f32 = 2.25;

/// The system roles high contrast paints with.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct HighContrastColors {
    /// `COLOR_WINDOW`
    pub window: Hsla,
    /// `COLOR_WINDOWTEXT`
    pub text: Hsla,
    /// `COLOR_HIGHLIGHT`
    pub highlight: Hsla,
    /// `COLOR_HIGHLIGHTTEXT`
    pub highlight_text: Hsla,
    /// `COLOR_BTNFACE`
    pub control: Hsla,
    /// `COLOR_WINDOWFRAME`
    pub border: Hsla,
    /// `COLOR_GRAYTEXT`
    pub muted: Hsla,
}

/// The full Windows UI palette mapped onto the theme roles.
///
/// Background, foreground and the accent ramp come from `GetColorValue`.
/// The classic `UIElementColor` roles are not used for the regular theme: they
/// are fixed to the light Win32 look and would override the personalization
/// colours. High contrast keeps its own `GetSysColor` roles.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct SystemColors {
    /// The window/file canvas: Explorer's `#191919` in dark mode, the system
    /// background in light mode.
    pub window: Hsla,
    /// Backing of the file list/table; equal to `window` and kept as a named
    /// role so applications can distinguish the canvas from chrome.
    pub content: Hsla,
    /// Header surfaces: table/list heads, sidebar, tab bar and the status bar.
    pub chrome: Hsla,
    /// Active window title bar, matching Explorer rather than the header fill.
    pub title_bar: Hsla,
    pub panel: Hsla,
    pub row_alt: Hsla,
    pub row_hover: Hsla,
    /// The system selection color (`Highlight`).
    pub row_selected: Hsla,
    /// Text on the system selection color (`HighlightText`).
    pub row_selected_text: Hsla,
    /// Selection background for framework lists, where the row text is the
    /// normal foreground: solid in dark mode, a tint in light mode.
    pub framework_selection: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_on_accent: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_pressed: Hsla,
    pub control: Hsla,
    pub control_hover: Hsla,
    pub link: Hsla,
    pub link_hover: Hsla,
}

/// What the interface needs to know about the platform it runs on.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct SystemLook {
    /// Family of the Windows UI font, when the system named an installed one.
    pub font_family: Option<String>,
    /// Window `rem` base in logical pixels.
    pub rem_size: f32,
    /// "Make text bigger" scale; `1.0` is 100%.
    pub text_scale: f32,
    /// Personalization accent, when the system reports one.
    pub accent: Option<Hsla>,
    /// Hover accent (`AccentLight1`).
    pub accent_hover: Option<Hsla>,
    /// Pressed accent (`AccentDark1`).
    pub accent_pressed: Option<Hsla>,
    /// Lightest accent (`AccentLight2`), used as a readable link on dark.
    pub accent_light2: Option<Hsla>,
    /// Darkest accent (`AccentDark2`), used as a pressed light accent.
    pub accent_dark2: Option<Hsla>,
    /// System background (`UIColorType::Background`).
    pub background: Option<Hsla>,
    /// System foreground (`UIColorType::Foreground`).
    pub foreground: Option<Hsla>,
    /// The full system palette, when Windows reported a background and text.
    pub colors: Option<SystemColors>,
    /// Whether Windows high contrast is on.
    pub high_contrast: bool,
    /// The roles the high-contrast palette is built from.
    pub high_contrast_colors: Option<HighContrastColors>,
}

/// Reads the platform look once per call.
pub fn look() -> SystemLook {
    platform::look()
}

/// Pins the caption of a native window title bar to [`Palette::title_bar`].
///
/// A window opened with the default system titlebar (`TitlebarOptions` and
/// `appears_transparent: false`) is painted by Windows, not by the palette, and
/// the caption follows the personalization settings: it can arrive as
/// `#202020`, as an accent tint, or as black depending on the machine and the
/// "Show accent color on title bars" switch. The family owns the title bar, so
/// the real caption is forced to the resolved role — near-black in dark mode,
/// white in light mode — instead of trusting what Windows reports.
///
/// Best effort: platforms without a native caption, windows drawn with a
/// custom titlebar, and Windows versions without the DWM attributes keep the
/// system caption.
pub fn style_title_bar(window: &Window, palette: &Palette) {
    platform::style_title_bar(window, palette);
}

/// Derives the rem base from the reported body size, accessibility scale and
/// the family body boost.
fn rem_size(body_size: f32, text_scale: f32) -> f32 {
    let text_scale = text_scale.clamp(MIN_TEXT_SCALE, MAX_TEXT_SCALE);
    ((body_size * text_scale + BODY_TEXT_BOOST) * REM_PER_BODY_TEXT).clamp(MIN_REM, MAX_REM)
}

/// Replaces an unusable near-black dark background with Explorer's window
/// surface.
///
/// Windows reports `UIColorType::Background` as pure black in dark mode, and
/// `UIElementColor(PageBackground)` can repeat it. A real window needs a floor:
/// otherwise the chrome, panel and border steps all collapse into black and the
/// application looks like an OLED test screen instead of Explorer. Light mode
/// is left alone — `#FFFFFF`/`#F3F3F3` are valid window surfaces.
#[cfg(any(windows, test))]
fn normalize_window(color: Hsla) -> Hsla {
    if color.l < DARK_WINDOW_FLOOR {
        Hsla {
            h: 0.0,
            s: 0.0,
            l: DARK_WINDOW_LIGHTNESS,
            a: color.a,
        }
    } else {
        color
    }
}

/// Everything the current look contributes to a theme.
#[cfg(windows)]
mod platform {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    use gpui_kit::{Hsla, rgb};
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DwmSetWindowAttribute,
    };
    use windows::Win32::Graphics::Gdi::{
        COLOR_BTNFACE, COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW,
        COLOR_WINDOWFRAME, COLOR_WINDOWTEXT, GetSysColor, LOGFONTW,
    };
    use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows::Win32::UI::HiDpi::GetDpiForSystem;
    use windows::Win32::UI::Shell::{
        DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        NONCLIENTMETRICSW, SPI_GETHIGHCONTRAST, SPI_GETNONCLIENTMETRICS,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW, WM_ACTIVATE, WM_NCACTIVATE,
        WM_NCDESTROY,
    };

    use crate::color::{
        contrast_ratio, dark_canvas, explorer_surfaces, mix_towards, muted_text, text_on,
        text_on_preferred, title_bar_color, with_lightness,
    };
    use crate::palette::PRESSED_ACCENT_STEP;
    use crate::roles::{title_bar_look, window_border};

    use super::{
        FALLBACK_BODY_SIZE, HighContrastColors, MIN_TEXT_SCALE, Palette, SystemColors, SystemLook,
        Window, normalize_window, rem_size,
    };

    /// What Windows reports, before it is turned into theme values.
    struct TextMetrics {
        /// Height of the UI font in logical pixels.
        body_size: f32,
        family: Option<String>,
    }

    pub(super) fn look() -> SystemLook {
        let metrics = text_metrics();
        let body_size = metrics
            .as_ref()
            .map(|metrics| metrics.body_size)
            .unwrap_or(FALLBACK_BODY_SIZE);
        let settings = UISettings::new().ok();
        let text_scale = settings
            .as_ref()
            .and_then(|settings| settings.TextScaleFactor().ok())
            .map(|value| value as f32)
            .unwrap_or(MIN_TEXT_SCALE)
            .clamp(MIN_TEXT_SCALE, super::MAX_TEXT_SCALE);
        let high_contrast = high_contrast_enabled();

        let accent = settings
            .as_ref()
            .and_then(|settings| color_of(settings, UIColorType::Accent));
        let accent_hover = settings
            .as_ref()
            .and_then(|settings| color_of(settings, UIColorType::AccentLight1));
        let accent_pressed = settings
            .as_ref()
            .and_then(|settings| color_of(settings, UIColorType::AccentDark1));
        let accent_light2 = settings
            .as_ref()
            .and_then(|settings| color_of(settings, UIColorType::AccentLight2));
        let accent_dark2 = settings
            .as_ref()
            .and_then(|settings| color_of(settings, UIColorType::AccentDark2));
        let background = settings
            .as_ref()
            .and_then(|settings| color_of(settings, UIColorType::Background))
            .map(normalize_window);
        let foreground = settings
            .as_ref()
            .and_then(|settings| color_of(settings, UIColorType::Foreground));
        let colors = match (settings.as_ref(), background, foreground) {
            (Some(settings), Some(background), Some(foreground)) => {
                Some(system_palette(settings, background, foreground, accent))
            }
            _ => None,
        };

        SystemLook {
            font_family: metrics.and_then(|metrics| metrics.family),
            rem_size: rem_size(body_size, text_scale),
            text_scale,
            accent,
            accent_hover,
            accent_pressed,
            accent_light2,
            accent_dark2,
            background,
            foreground,
            colors,
            high_contrast,
            high_contrast_colors: high_contrast.then(system_colors).flatten(),
        }
    }

    /// Reads one `UISettings` personalization color.
    fn color_of(settings: &UISettings, kind: UIColorType) -> Option<Hsla> {
        let color = settings.GetColorValue(kind).ok()?;
        Some(from_winrt(color))
    }

    fn from_winrt(color: windows::UI::Color) -> Hsla {
        let value = (u32::from(color.R) << 16) | (u32::from(color.G) << 8) | u32::from(color.B);
        Hsla::from(rgb(value))
    }

    /// Picks the first accent tone that reaches AA contrast on the window, or
    /// moves the base accent towards the readable side of the scale.
    ///
    /// Modern Windows exposes a whole accent ramp; legacy `Hotlight` is not used
    /// because it is the fixed Win32 blue rather than the personalization
    /// colour.
    fn readable_accent(
        candidates: [Option<Hsla>; 3],
        base: Hsla,
        surface: Hsla,
        dark: bool,
    ) -> Hsla {
        const MIN_CONTRAST: f32 = 4.5;
        for candidate in candidates.into_iter().flatten() {
            if contrast_ratio(candidate, surface) >= MIN_CONTRAST {
                return candidate;
            }
        }
        let delta = if dark { 0.02 } else { -0.02 };
        let mut tone = base;
        for _ in 0..50 {
            let next = with_lightness(tone, delta);
            if (next.l - tone.l).abs() < f32::EPSILON {
                break;
            }
            tone = next;
            if contrast_ratio(tone, surface) >= MIN_CONTRAST {
                break;
            }
        }
        tone
    }

    /// Maps the current personalization settings onto the theme roles.
    ///
    /// Only the modern `UIColorType` values are read. The classic
    /// `UIElementType` palette (`Highlight`, `Hotlight`, `ActiveCaption`,
    /// `ButtonFace`, `GrayText`) is fixed to the light Win32 look and would
    /// override the user's accent and theme, so surfaces, muted text and
    /// selection are derived from `Background`/`Foreground`/`Accent*` instead.
    fn system_palette(
        settings: &UISettings,
        background: Hsla,
        foreground: Hsla,
        accent: Option<Hsla>,
    ) -> SystemColors {
        const TEXT_CONTRAST: f32 = 4.5;
        // Explorer's secondary text is a little stronger than the AA floor;
        // keep that look while still deriving it from text/window.
        const MUTED_CONTRAST: f32 = 5.5;

        let dark = background.l < 0.5;
        let direction = if dark { 1.0 } else { -1.0 };
        // The window is the normalized shell surface (`#202020` in dark mode);
        // the file canvas is its own darker role (`#191919`).
        let window = normalize_window(background);
        let canvas = if dark { dark_canvas() } else { window };
        let surfaces = explorer_surfaces(canvas, dark);
        let text = if contrast_ratio(foreground, window) >= TEXT_CONTRAST {
            foreground
        } else {
            text_on(window)
        };
        let text_muted = muted_text(text, window, MUTED_CONTRAST);

        let accent = accent.unwrap_or_else(|| with_lightness(window, 0.35 * direction));
        let light1 = color_of(settings, UIColorType::AccentLight1);
        let light2 = color_of(settings, UIColorType::AccentLight2);
        let dark1 = color_of(settings, UIColorType::AccentDark1);
        let dark2 = color_of(settings, UIColorType::AccentDark2);

        // Hover brightens in dark mode and darkens in light mode; the system
        // ramp already follows that direction, the fallback mirrors it.
        let accent_hover = if dark {
            light1.unwrap_or_else(|| with_lightness(accent, 0.08))
        } else {
            dark1.unwrap_or_else(|| with_lightness(accent, -0.08))
        };
        // Pressed is the darker accent step in both modes, the same rule as the
        // family fallback in `Palette::to_theme_color`; the ramp is the system's.
        let accent_pressed = if dark {
            dark1.unwrap_or_else(|| with_lightness(accent, PRESSED_ACCENT_STEP))
        } else {
            dark2
                .or(dark1)
                .unwrap_or_else(|| with_lightness(accent, PRESSED_ACCENT_STEP))
        };

        // Links and highlighted list text use the readable end of the accent
        // ramp: light tones on a dark window, dark tones on a light window.
        let link = if dark {
            readable_accent([light1, light2, Some(accent)], accent, window, true)
        } else {
            readable_accent([dark1, dark2, Some(accent)], accent, window, false)
        };
        let link_hover = with_lightness(link, 0.06 * direction);

        let (row_selected, row_selected_text, framework_selection) = if dark {
            // Explorer keeps item selection neutral in dark mode; the accent
            // is for focus, links and buttons.
            (surfaces.row_selected, text, surfaces.row_selected)
        } else {
            (
                accent,
                text_on_preferred(accent, text),
                mix_towards(window, accent, 0.3),
            )
        };

        SystemColors {
            window,
            content: surfaces.content,
            chrome: surfaces.chrome,
            title_bar: title_bar_color(dark),
            panel: surfaces.panel,
            row_alt: surfaces.row_alt,
            row_hover: surfaces.row_hover,
            row_selected,
            row_selected_text,
            // Framework lists paint the normal foreground over the active row,
            // so light mode uses an accent tint rather than a solid fill.
            framework_selection,
            border: surfaces.border,
            text,
            text_muted,
            text_on_accent: text_on_preferred(accent, text),
            accent,
            accent_hover,
            accent_pressed,
            control: surfaces.control,
            control_hover: surfaces.control_hover,
            link,
            link_hover,
        }
    }

    /// Reads the roles high contrast paints with.
    fn system_colors() -> Option<HighContrastColors> {
        Some(HighContrastColors {
            window: system_color(COLOR_WINDOW),
            text: system_color(COLOR_WINDOWTEXT),
            highlight: system_color(COLOR_HIGHLIGHT),
            highlight_text: system_color(COLOR_HIGHLIGHTTEXT),
            control: system_color(COLOR_BTNFACE),
            border: system_color(COLOR_WINDOWFRAME),
            muted: system_color(COLOR_GRAYTEXT),
        })
    }

    /// `GetSysColor` returns `COLORREF` as `0x00BBGGRR`, not `0xAARRGGBB`.
    fn system_color(index: windows::Win32::Graphics::Gdi::SYS_COLOR_INDEX) -> Hsla {
        // SAFETY: `GetSysColor` reads a system-wide color value and takes no
        // caller-owned pointers.
        let value = unsafe { GetSysColor(index) };
        colorref_to_hsla(value)
    }

    fn colorref_to_hsla(value: u32) -> Hsla {
        let red = value & 0xFF;
        let green = (value >> 8) & 0xFF;
        let blue = (value >> 16) & 0xFF;
        Hsla::from(rgb((red << 16) | (green << 8) | blue))
    }

    /// Writes the family title bar onto the window's native caption.
    ///
    /// `DWMWA_CAPTION_COLOR`/`DWMWA_TEXT_COLOR` exist on Windows 11; on
    /// Windows 10 only the immersive dark-mode flag applies and the caption
    /// keeps the dark side of the system palette. Failures are ignored: the
    /// theme must still install on a machine where DWM refuses the attributes.
    ///
    /// DWM paints a custom caption identically for the active and the inactive
    /// window — it has no inactive variant of the attribute. The Explorer cue
    /// is therefore restored by watching `WM_NCACTIVATE`/`WM_ACTIVATE`: the
    /// active caption is the family title bar, the inactive one steps back to
    /// the chrome surface with muted text.
    pub(super) fn style_title_bar(window: &Window, palette: &Palette) {
        let Some(hwnd) = hwnd_of(window) else {
            return;
        };
        let style = TitleBarStyle::from_palette(palette);
        if let Ok(mut bars) = title_bars().lock() {
            bars.insert(hwnd_key(hwnd), style);
        }
        apply_caption(hwnd, style, window.is_window_active());
        if !subclassed(hwnd) {
            // SAFETY: comctl32 only stores the callback for this live HWND; the
            // callback reads the global map and forwards to the previous proc.
            unsafe {
                let _ = SetWindowSubclass(hwnd, Some(title_bar_proc), TITLE_BAR_SUBCLASS_ID, 0);
            }
        }
    }

    /// The colors the caption takes in each activation state.
    #[derive(Clone, Copy)]
    struct TitleBarStyle {
        dark: bool,
        active_caption: u32,
        active_text: u32,
        inactive_caption: u32,
        inactive_text: u32,
        /// The window's outer edge, the same in both activation states.
        border: u32,
    }

    impl TitleBarStyle {
        fn from_palette(palette: &Palette) -> Self {
            // One source for the native caption and the custom client caption:
            // the active bar is its own role, the inactive one falls back to
            // the chrome surface with muted text.
            let active = title_bar_look(palette, true);
            let inactive = title_bar_look(palette, false);
            Self {
                dark: active.background.l < 0.5,
                active_caption: caption_colorref(active.background),
                active_text: caption_colorref(active.foreground),
                inactive_caption: caption_colorref(inactive.background),
                inactive_text: caption_colorref(inactive.foreground),
                border: caption_colorref(window_border(palette)),
            }
        }
    }

    /// The window subclass id: `"TB"`, unique within this module.
    const TITLE_BAR_SUBCLASS_ID: usize = 0x5442;

    static TITLE_BARS: OnceLock<Mutex<HashMap<isize, TitleBarStyle>>> = OnceLock::new();

    fn title_bars() -> &'static Mutex<HashMap<isize, TitleBarStyle>> {
        TITLE_BARS.get_or_init(|| Mutex::new(HashMap::new()))
    }

    fn hwnd_key(hwnd: HWND) -> isize {
        hwnd.0 as isize
    }

    /// The native HWND behind a GPUI window.
    fn hwnd_of(window: &Window) -> Option<HWND> {
        // `Window::window_handle()` is GPUI's own handle; the native HWND comes
        // from the `HasWindowHandle` implementation, so name it explicitly.
        let handle = raw_window_handle::HasWindowHandle::window_handle(window).ok()?;
        let raw_window_handle::RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return None;
        };
        Some(HWND(handle.hwnd.get() as *mut std::ffi::c_void))
    }

    fn subclassed(hwnd: HWND) -> bool {
        // SAFETY: the call only observes the subclass chain of this HWND.
        unsafe {
            GetWindowSubclass(hwnd, Some(title_bar_proc), TITLE_BAR_SUBCLASS_ID, None).as_bool()
        }
    }

    /// Paints the caption for one activation state.
    fn apply_caption(hwnd: HWND, style: TitleBarStyle, active: bool) {
        let (caption, text) = if active {
            (style.active_caption, style.active_text)
        } else {
            (style.inactive_caption, style.inactive_text)
        };
        let immersive: i32 = i32::from(style.dark);

        // SAFETY: `hwnd` is the window this style was installed on, and every
        // value points at a live local for the duration of the call.
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                std::ptr::from_ref(&immersive).cast(),
                std::mem::size_of_val(&immersive) as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                std::ptr::from_ref(&caption).cast(),
                std::mem::size_of_val(&caption) as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_TEXT_COLOR,
                std::ptr::from_ref(&text).cast(),
                std::mem::size_of_val(&text) as u32,
            );
            // The frame is the window's outer edge and its own role: painted in
            // the caption colour it simply merges with the caption and the window
            // loses its outline. Windows draws it itself, one pixel wide and
            // along the real window shape, which is why the theme paints no
            // frame in the client area.
            let border = style.border;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                std::ptr::from_ref(&border).cast(),
                std::mem::size_of_val(&border) as u32,
            );
        }
    }

    /// Keeps the caption in step with window activation.
    ///
    /// SAFETY: the signature and forwarding contract match `SUBCLASSPROC`.
    unsafe extern "system" fn title_bar_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        match message {
            WM_NCACTIVATE | WM_ACTIVATE => {
                let style = title_bars()
                    .lock()
                    .ok()
                    .and_then(|bars| bars.get(&hwnd_key(hwnd)).copied());
                if let Some(style) = style {
                    let active = if message == WM_NCACTIVATE {
                        wparam.0 != 0
                    } else {
                        (wparam.0 & 0xFFFF) != 0
                    };
                    apply_caption(hwnd, style, active);
                }
            }
            WM_NCDESTROY => {
                if let Ok(mut bars) = title_bars().lock() {
                    bars.remove(&hwnd_key(hwnd));
                }
                // SAFETY: the subclass was installed for this HWND in
                // `style_title_bar`; removing it on destruction is the
                // documented comctl32 pattern.
                unsafe {
                    let _ = RemoveWindowSubclass(hwnd, Some(title_bar_proc), TITLE_BAR_SUBCLASS_ID);
                }
            }
            _ => {}
        }
        // SAFETY: a subclass procedure must forward unhandled messages to the
        // previous procedure in the chain.
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }

    /// `COLORREF` for a theme color: `0x00BBGGRR`, not `0xAARRGGBB`.
    fn caption_colorref(color: Hsla) -> u32 {
        let rgba = gpui_kit::Rgba::from(color);
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
        channel(rgba.r) | (channel(rgba.g) << 8) | (channel(rgba.b) << 16)
    }

    /// Reads the Windows "Make text bigger" flag.
    fn high_contrast_enabled() -> bool {
        let mut high_contrast = HIGHCONTRASTW {
            cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        // SAFETY: the pointer and `cbSize` describe the `HIGHCONTRASTW` this
        // function owns for the duration of the call.
        let read = unsafe {
            SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                high_contrast.cbSize,
                Some(&mut high_contrast as *mut _ as *mut std::ffi::c_void),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        read.is_ok() && high_contrast.dwFlags.contains(HCF_HIGHCONTRASTON)
    }

    /// Reads the Windows message font: its height and its family.
    ///
    /// `lfHeight` is the character height, negative for a requested height;
    /// `SystemParametersInfo` reports it scaled for the system DPI, so it is
    /// divided back to the logical pixels GPUI lays text out in.
    fn text_metrics() -> Option<TextMetrics> {
        let mut metrics = NONCLIENTMETRICSW {
            cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32,
            ..Default::default()
        };
        // SAFETY: the pointer and `cbSize` describe the `NONCLIENTMETRICSW`
        // this function owns for the duration of the call.
        unsafe {
            SystemParametersInfoW(
                SPI_GETNONCLIENTMETRICS,
                metrics.cbSize,
                Some(&mut metrics as *mut _ as *mut std::ffi::c_void),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .ok()?;
        }
        let height = metrics.lfMessageFont.lfHeight.unsigned_abs() as f32;
        if height <= 0.0 {
            return None;
        }
        // SAFETY: `GetDpiForSystem` has no preconditions.
        let scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
        let scale = if scale <= 0.0 { 1.0 } else { scale };
        Some(TextMetrics {
            body_size: height / scale,
            family: face_name(&metrics.lfMessageFont),
        })
    }

    /// Family from a `LOGFONTW`, which stores it as a fixed-size wide buffer.
    fn face_name(font: &LOGFONTW) -> Option<String> {
        let length = font
            .lfFaceName
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(font.lfFaceName.len());
        if length == 0 {
            return None;
        }
        let name = String::from_utf16_lossy(&font.lfFaceName[..length]);
        (!name.trim().is_empty()).then_some(name)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn colorref_is_bgr_not_argb() {
            // COLORREF 0x00BBGGRR: red low byte, blue high byte.
            let color = colorref_to_hsla(0x00_33_22_11);
            let rgba = gpui_kit::Rgba::from(color);
            assert!((rgba.r - 0x11 as f32 / 255.0).abs() < 0.001);
            assert!((rgba.g - 0x22 as f32 / 255.0).abs() < 0.001);
            assert!((rgba.b - 0x33 as f32 / 255.0).abs() < 0.001);
        }

        #[test]
        fn caption_colorref_matches_dwm_byte_order() {
            // The caption is a `COLORREF` too: DWM reads 0x00BBGGRR.
            assert_eq!(caption_colorref(Hsla::from(rgb(0x11_22_33))), 0x0033_2211);
            assert_eq!(caption_colorref(Hsla::from(rgb(0x0A_0A_0A))), 0x000A_0A0A);
            assert_eq!(caption_colorref(Hsla::from(rgb(0xFF_FF_FF))), 0x00FF_FFFF);
        }

        #[test]
        fn inactive_caption_steps_back_to_chrome() {
            use crate::palette::palette_with;
            use gpui_kit::component::theme::ThemeMode;

            let accent = Hsla::from(rgb(0x00_78_D4));
            let dark = palette_with(accent, ThemeMode::Dark).expect("dark palette");
            let style = TitleBarStyle::from_palette(&dark);
            assert!(style.dark);
            assert_eq!(style.active_caption, caption_colorref(dark.title_bar));
            assert_eq!(style.inactive_caption, caption_colorref(dark.chrome));
            assert_eq!(style.border, caption_colorref(window_border(&dark)));
            assert_ne!(style.border, style.active_caption);
            assert_ne!(style.active_caption, style.inactive_caption);
            assert_ne!(style.active_text, style.inactive_text);

            let light = palette_with(accent, ThemeMode::Light).expect("light palette");
            let style = TitleBarStyle::from_palette(&light);
            assert!(!style.dark);
            assert_ne!(style.active_caption, style.inactive_caption);
        }

        /// Reads the real WinRT settings. Ignored by default because it needs
        /// an initialized COM apartment and a desktop session.
        #[test]
        #[ignore = "needs COM and an interactive Windows session"]
        fn reads_the_live_system_colors() {
            use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
            // SAFETY: called once on the test thread; a redundant apartment
            // initialization is reported and ignored.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            let look = super::super::look();
            eprintln!("{look:?}");
            assert!(look.background.is_some());
            assert!(look.foreground.is_some());
            // Dark mode reports black, but the app must get a window surface.
            assert!(
                look.background
                    .is_some_and(|color| color.l >= super::super::DARK_WINDOW_FLOOR)
            );
        }
    }
}

/// Platforms without Windows settings keep the built-in look.
#[cfg(not(windows))]
mod platform {
    use super::{FALLBACK_BODY_SIZE, MIN_TEXT_SCALE, Palette, SystemLook, Window};

    pub(super) fn look() -> SystemLook {
        SystemLook {
            font_family: None,
            rem_size: super::rem_size(FALLBACK_BODY_SIZE, MIN_TEXT_SCALE),
            text_scale: MIN_TEXT_SCALE,
            accent: None,
            accent_hover: None,
            accent_pressed: None,
            accent_light2: None,
            accent_dark2: None,
            background: None,
            foreground: None,
            colors: None,
            high_contrast: false,
            high_contrast_colors: None,
        }
    }

    /// There is no native caption to paint on these platforms.
    pub(super) fn style_title_bar(_window: &Window, _palette: &Palette) {}
}

#[cfg(test)]
mod tests {
    use super::{
        DARK_WINDOW_FLOOR, DARK_WINDOW_LIGHTNESS, MAX_REM, MIN_REM, normalize_window, rem_size,
    };
    use gpui_kit::{Hsla, rgb};

    #[test]
    fn pure_black_becomes_explorer_dark_window() {
        let black = Hsla::from(rgb(0x000000));
        let window = normalize_window(black);
        assert!((window.l - DARK_WINDOW_LIGHTNESS).abs() < 0.001);
        assert!(window.l > DARK_WINDOW_FLOOR);
        assert_eq!(window.s, 0.0);
    }

    #[test]
    fn usable_window_surfaces_are_untouched() {
        for value in [0x202020, 0xFFFFFF, 0xF3F3F3] {
            let color = Hsla::from(rgb(value));
            let window = normalize_window(color);
            assert!((window.l - color.l).abs() < 0.001, "{value:#08x}");
        }
    }

    #[test]
    fn text_scale_and_the_family_boost_grow_the_rem_base() {
        // 12 px Windows body + 1 px family boost = 13 px text at 100 %.
        assert!((rem_size(12.0, 1.0) - 14.857).abs() < 0.01);
        assert!(rem_size(12.0, 2.25) > rem_size(12.0, 1.0));
    }

    #[test]
    fn rem_base_is_clamped() {
        assert_eq!(rem_size(1.0, 1.0), MIN_REM);
        assert_eq!(rem_size(1000.0, 2.25), MAX_REM);
    }

    #[test]
    fn text_scale_is_clamped_to_the_system_range() {
        assert_eq!(rem_size(12.0, 0.0), rem_size(12.0, 1.0));
        assert_eq!(rem_size(12.0, 100.0), rem_size(12.0, 2.25));
    }
}

//! The product color system: one JSON document per mode mapped onto the GPUI
//! Kit theme.
//!
//! Every color the applications paint is reachable from this module. The
//! documents are the family defaults; an application changes only what makes
//! it recognizable through [`Overrides`].

use std::path::Path;
use std::sync::OnceLock;

use gpui_kit::component::theme::{Colorize as _, ThemeColor, ThemeConfigColors, ThemeMode};
use gpui_kit::{Hsla, rgb};
use serde::{Deserialize, Serialize};

use crate::color::{
    dark_canvas, explorer_surfaces, field_border, mix_towards, muted_text, parse_hex,
    readable_tone, text_on, text_on_preferred, title_bar_color, to_hex, with_lightness,
};
use crate::overrides::{AccentSource, Overrides};
use crate::system::{HighContrastColors, SystemLook};

/// A dark window override must stay dark: the family text and border roles
/// assume a dark surface.
const MAX_BACKGROUND_LIGHTNESS: f32 = 0.35;

/// Lowest contrast a link or highlighted list text may have on the window.
const MIN_LINK_CONTRAST: f32 = 4.5;

/// Lightness step from the accent to its pressed tone, in both modes.
pub(crate) const PRESSED_ACCENT_STEP: f32 = -0.12;

/// The family mark tone of one mode, parsed once from the embedded documents
/// (`(light, dark)`). The mark is not a framework role, so it is read here.
fn embedded_mark(dark: bool) -> Hsla {
    static MARKS: OnceLock<(Hsla, Hsla)> = OnceLock::new();
    let fallback = Hsla::from(rgb(0x00_B8_CC));
    let (light, dark_mark) = MARKS.get_or_init(|| {
        let tone = |document: Result<ThemeConfig, String>| {
            document
                .ok()
                .and_then(|document| parse_hex(&document.mark).ok())
                .unwrap_or(fallback)
        };
        (
            tone(ThemeConfig::embedded_light()),
            tone(ThemeConfig::embedded()),
        )
    });
    if dark { *dark_mark } else { *light }
}

/// Preferred marked-cursor tone for a framework-only fallback palette.
/// The framework has no field for it, so an applied family palette remains the
/// only way to preserve a caller's custom document or overlay.
fn embedded_mark_on_cursor(dark: bool) -> Option<Hsla> {
    static MARKS: OnceLock<(Option<Hsla>, Option<Hsla>)> = OnceLock::new();
    let (light, dark_mark) = MARKS.get_or_init(|| {
        let tone = |document: Result<ThemeConfig, String>| {
            document.ok().and_then(|document| {
                let value = document
                    .mark_on_cursor
                    .as_deref()
                    .unwrap_or(&document.danger);
                parse_hex(value).ok()
            })
        };
        (
            tone(ThemeConfig::embedded_light()),
            tone(ThemeConfig::embedded()),
        )
    });
    if dark { *dark_mark } else { *light }
}

/// A light window override must stay light, for the mirrored reason.
const MIN_BACKGROUND_LIGHTNESS: f32 = 0.65;

/// Human-readable theme document. One role per meaningful surface.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ThemeConfig {
    pub window: String,
    pub chrome: String,
    pub panel: String,
    pub row_alt: String,
    pub row_hover: String,
    pub row_selected: String,
    pub border: String,
    pub text: String,
    pub text_muted: String,
    pub text_on_accent: String,
    pub accent: String,
    pub control: String,
    pub control_hover: String,
    #[serde(alias = "copy")]
    pub info: String,
    #[serde(alias = "update")]
    pub success: String,
    #[serde(alias = "mtime")]
    pub warning: String,
    #[serde(alias = "trash")]
    pub destructive: String,
    #[serde(alias = "error")]
    pub danger: String,
    pub folder: String,
    /// The second row tone: marks never borrow the accent.
    #[serde(default = "default_mark")]
    pub mark: String,
    /// Preferred tone for a marked name on the cursor. Older documents fall
    /// back to their `danger` role; the displayed tone can vary by row backing.
    #[serde(default)]
    pub mark_on_cursor: Option<String>,
}

fn default_mark() -> String {
    "#00B8CC".to_string()
}

impl ThemeConfig {
    /// Parses one document without touching the disk.
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| error.to_string())
    }

    /// Parses the dark family document compiled into the binary.
    pub fn embedded() -> Result<Self, String> {
        Self::parse(crate::EMBEDDED_DARK)
    }

    /// Parses the light family document compiled into the binary.
    pub fn embedded_light() -> Result<Self, String> {
        Self::parse(crate::EMBEDDED_LIGHT)
    }

    /// Reads a theme document from `path`.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        Self::parse(&text)
    }

    /// Writes the embedded dark family document to `path` when the file is
    /// missing.
    pub fn seed(path: &Path) -> std::io::Result<()> {
        seed_document(path, crate::EMBEDDED_DARK)
    }

    /// Resolves the document into concrete colors with application overrides.
    ///
    /// `mode` selects the surface ladder an override joins: a dark window
    /// brightens towards panels and borders, a light window darkens.
    pub fn resolve(&self, mode: ThemeMode, overrides: &Overrides) -> Result<Palette, String> {
        let text = parse_hex(&self.text)?;
        let accent = parse_hex(&self.accent)?;
        let chrome = parse_hex(&self.chrome)?;
        let window = parse_hex(&self.window)?;
        let mark = parse_hex(&self.mark)?;
        let danger = parse_hex(&self.danger)?;
        let mark_on_cursor = self
            .mark_on_cursor
            .as_deref()
            .map(parse_hex)
            .transpose()?
            .unwrap_or(danger);
        let direction = if mode.is_dark() { 1.0 } else { -1.0 };
        let mut palette = Palette {
            window,
            // The family documents already treat the window as the file
            // backing; a product that wants a separate canvas sets it through
            // the system palette or a background override.
            content: window,
            chrome,
            // The active caption steps up from the family chrome so it stays
            // its own band without merging with the header in either mode.
            title_bar: with_lightness(chrome, 0.03),
            panel: parse_hex(&self.panel)?,
            row_alt: parse_hex(&self.row_alt)?,
            row_hover: parse_hex(&self.row_hover)?,
            row_selected: parse_hex(&self.row_selected)?,
            row_selected_text: text,
            framework_selection: None,
            border: parse_hex(&self.border)?,
            input: parse_hex(&self.border)?,
            text,
            text_muted: parse_hex(&self.text_muted)?,
            text_on_accent: parse_hex(&self.text_on_accent)?,
            accent,
            accent_hover: None,
            accent_pressed: None,
            link: accent,
            link_hover: with_lightness(accent, 0.1 * direction),
            control: parse_hex(&self.control)?,
            control_hover: parse_hex(&self.control_hover)?,
            info: parse_hex(&self.info)?,
            success: parse_hex(&self.success)?,
            warning: parse_hex(&self.warning)?,
            destructive: parse_hex(&self.destructive)?,
            danger,
            folder: parse_hex(&self.folder)?,
            mark,
            mark_on_cursor: Some(mark_on_cursor),
        };

        apply_overrides(&mut palette, mode, overrides)?;
        Ok(palette)
    }
}

/// Builds a family palette whose selection is the given accent.
///
/// Deterministic counterpart of [`crate::apply`] for checks and tooling: it
/// resolves the embedded documents instead of reading the system accent. The
/// row selection is pinned to the accent so the same matrix runs in both modes
/// independently of the platform's neutral dark selection.
pub fn palette_with(accent: Hsla, mode: ThemeMode) -> Result<Palette, String> {
    let document = if mode == ThemeMode::Dark {
        ThemeConfig::embedded()?
    } else {
        ThemeConfig::embedded_light()?
    };
    let mut palette = document.resolve(mode, &Overrides::default().with_accent(accent))?;
    palette.row_selected = accent;
    palette.row_selected_text = palette.text_on_accent;
    Ok(palette)
}

/// Applies the application's explicit surface and accent changes.
fn apply_overrides(
    palette: &mut Palette,
    mode: ThemeMode,
    overrides: &Overrides,
) -> Result<(), String> {
    if let Some(background) = overrides.background {
        match mode {
            ThemeMode::Dark if background.l > MAX_BACKGROUND_LIGHTNESS => {
                return Err(format!(
                    "dark background override must stay dark (lightness <= \
                     {MAX_BACKGROUND_LIGHTNESS}), got {}",
                    background.l
                ));
            }
            ThemeMode::Light if background.l < MIN_BACKGROUND_LIGHTNESS => {
                return Err(format!(
                    "light background override must stay light (lightness >= \
                     {MIN_BACKGROUND_LIGHTNESS}), got {}",
                    background.l
                ));
            }
            _ => {}
        }
        let dark = mode.is_dark();
        let surfaces = explorer_surfaces(background, dark);
        palette.window = background;
        palette.content = surfaces.content;
        palette.chrome = surfaces.chrome;
        // The title bar is its own Explorer role, never the header fill.
        palette.title_bar = title_bar_color(dark);
        palette.panel = surfaces.panel;
        palette.row_alt = surfaces.row_alt;
        palette.row_hover = surfaces.row_hover;
        palette.control = surfaces.control;
        palette.control_hover = surfaces.control_hover;
        palette.border = surfaces.border;
        if dark {
            palette.row_selected = surfaces.row_selected;
            palette.row_selected_text = palette.text;
            if palette.framework_selection.is_some() {
                palette.framework_selection = Some(surfaces.row_selected);
            }
        } else {
            palette.row_selected = palette.accent;
            palette.row_selected_text = text_on_preferred(palette.accent, palette.text);
            if palette.framework_selection.is_some() {
                palette.framework_selection = Some(mix_towards(background, palette.accent, 0.3));
            }
        }
    }
    if let Some(panel) = overrides.panel {
        palette.panel = panel;
    }
    if let Some(control) = overrides.control {
        palette.control = control;
    }
    if let Some(accent) = overrides.accent {
        palette.set_accent(accent, None, None);
    }

    palette.input = field_border(palette.content, palette.border, mode.is_dark());
    Ok(())
}

/// Writes `document` to `path` when the file is missing.
fn seed_document(path: &Path, document: &str) -> std::io::Result<()> {
    if path.exists() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, document.as_bytes())
}

/// Corner radii the framework uses for controls, surfaces and windows.
///
/// The defaults are the family tokens; a custom overlay may replace them.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Radii {
    pub control: f32,
    pub surface: f32,
    pub window: f32,
}

impl Default for Radii {
    fn default() -> Self {
        Self {
            control: crate::tokens::RADIUS_CONTROL,
            surface: crate::tokens::RADIUS_SURFACE,
            window: crate::tokens::RADIUS_WINDOW,
        }
    }
}

/// The family documents: a dark and a light pair for each theme (family and
/// gray), plus the radii every theme shares.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ThemeDocuments {
    pub dark: ThemeConfig,
    pub light: ThemeConfig,
    /// The gray theme's pair, derived from the family documents by [`crate::gray`].
    pub gray_dark: ThemeConfig,
    pub gray_light: ThemeConfig,
    pub radii: Radii,
    pub(crate) extra: std::collections::BTreeMap<&'static str, (ThemeConfig, ThemeConfig)>,
}

fn extra_documents()
-> Result<std::collections::BTreeMap<&'static str, (ThemeConfig, ThemeConfig)>, String> {
    crate::preferences::EXTRA_DOCUMENTS
        .iter()
        .map(|(preference, dark, light)| {
            Ok((
                preference.id(),
                (ThemeConfig::parse(dark)?, ThemeConfig::parse(light)?),
            ))
        })
        .collect()
}

impl ThemeDocuments {
    /// Parses every family document compiled into the binary and applies an
    /// optional `custom-theme.json` overlay sitting inside `config_dir` (or
    /// next to `config_file` when a file path is passed).
    ///
    /// A missing overlay file is silently ignored (`Ok`), so every family
    /// application can load user overrides with one shared call.
    pub fn load_with_optional_overlay(path: &Path) -> Result<Self, String> {
        let documents = Self::embedded()?;
        let overlay_path = if path.extension().is_some() {
            path.with_file_name("custom-theme.json")
        } else {
            path.join("custom-theme.json")
        };
        match crate::ThemeOverlay::load(&overlay_path)? {
            Some(overlay) => documents.with_overlay(&overlay),
            None => Ok(documents),
        }
    }

    /// Parses every family document compiled into the binary.
    pub fn embedded() -> Result<Self, String> {
        let dark = ThemeConfig::embedded()?;
        let light = ThemeConfig::embedded_light()?;
        Ok(Self {
            dark: dark.clone(),
            light: light.clone(),
            gray_dark: crate::gray::gray_config(&dark, true, crate::gray::GRAY_SHADE),
            gray_light: crate::gray::gray_config(&light, false, crate::gray::GRAY_SHADE),
            radii: Radii::default(),
            extra: extra_documents()?,
        })
    }

    /// Parses one dark and one light family document; the gray pair follows them.
    pub fn parse(dark: &str, light: &str) -> Result<Self, String> {
        Self::from_pair(ThemeConfig::parse(dark)?, ThemeConfig::parse(light)?)
    }

    /// Pairs a product dark document with the embedded light one.
    pub fn from_dark(dark: ThemeConfig) -> Result<Self, String> {
        Self::from_pair(dark, ThemeConfig::embedded_light()?)
    }

    fn from_pair(dark: ThemeConfig, light: ThemeConfig) -> Result<Self, String> {
        Ok(Self {
            gray_dark: crate::gray::gray_config(&dark, true, crate::gray::GRAY_SHADE),
            gray_light: crate::gray::gray_config(&light, false, crate::gray::GRAY_SHADE),
            dark,
            light,
            radii: Radii::default(),
            extra: extra_documents()?,
        })
    }

    /// The dark and light documents the preference paints with.
    pub(crate) fn pair(&self, preference: crate::ThemePreference) -> (&ThemeConfig, &ThemeConfig) {
        match preference.normalize() {
            crate::ThemePreference::Gray => (&self.gray_dark, &self.gray_light),
            other => self
                .extra
                .get(other.id())
                .map(|(dark, light)| (dark, light))
                .unwrap_or((&self.dark, &self.light)),
        }
    }
}

/// Resolved family colors.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Palette {
    pub window: Hsla,
    /// Backing of the file list/table, separate from the window and chrome.
    pub content: Hsla,
    /// Header surfaces: table/list heads, sidebar, tab bar and the status bar.
    pub chrome: Hsla,
    /// Active window title bar. Explorer paints it black in dark mode and
    /// white in light mode, separately from the header surfaces.
    pub title_bar: Hsla,
    pub panel: Hsla,
    pub row_alt: Hsla,
    pub row_hover: Hsla,
    pub row_selected: Hsla,
    /// Text drawn on the selected row when it uses the system highlight.
    pub row_selected_text: Hsla,
    /// Selection background for framework lists, which paint the normal
    /// foreground over it: solid in dark mode, a tint in light mode.
    pub framework_selection: Option<Hsla>,
    pub border: Hsla,
    /// Text-field border and well. Dark mode is darker than the card so the
    /// field reads as an inset; light mode shares the ordinary border.
    pub input: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_on_accent: Hsla,
    /// The family brand accent. This is not the framework's `ThemeColor::accent`
    /// role, which is the 5% hover tint; `accent` maps to `primary`.
    pub accent: Hsla,
    /// Hover and pressed accents supplied by the system, when the application
    /// opted into [`crate::overrides::AccentSource::System`].
    pub accent_hover: Option<Hsla>,
    pub accent_pressed: Option<Hsla>,
    /// Link color: a readable tone from the accent ramp.
    pub link: Hsla,
    pub link_hover: Hsla,
    pub control: Hsla,
    pub control_hover: Hsla,
    pub info: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub destructive: Hsla,
    pub danger: Hsla,
    pub folder: Hsla,
    /// Legacy document mark tone, retained for compatibility and other uses.
    /// Current marked-name roles use `danger` away from the cursor, and the
    /// separate `mark_on_cursor` preference under the cursor.
    pub mark: Hsla,
    /// Preferred mark-name tone over a cursor, before adapting it to the
    /// actual row fill. `None` preserves system colours in high contrast.
    pub mark_on_cursor: Option<Hsla>,
}

impl Palette {
    /// Rebuilds the family roles from the framework colors that are currently
    /// applied.
    ///
    /// A few family roles have no dedicated framework field: `destructive`
    /// folds into `danger` and `folder` is read back from `chart_5`, where
    /// [`Self::to_theme_color`] writes it. Prefer [`crate::active_palette`]
    /// when the application can read the GPUI global installed by `apply`;
    /// it returns the exact resolved [`Palette`], including the separate
    /// selected-row text.
    pub fn from_theme_color(colors: &ThemeColor) -> Self {
        // `ThemeColor` has no mark role. Recover the family document's second
        // tone for the current mode instead of silently borrowing the accent.
        let dark = colors.background.l < 0.5;
        let mark = embedded_mark(dark);

        Self {
            window: colors.background,
            content: colors.table,
            chrome: colors.table_head,
            title_bar: colors.title_bar,
            panel: colors.popover,
            row_alt: colors.table_even,
            row_hover: colors.table_hover,
            row_selected: colors.table_active,
            // The framework has no dedicated selected-row text role; keep the
            // preferred foreground only when it is readable on the selection.
            row_selected_text: text_on_preferred(colors.table_active, colors.foreground),
            framework_selection: None,
            border: colors.border,
            input: colors.input,
            text: colors.foreground,
            text_muted: colors.muted_foreground,
            text_on_accent: colors.primary_foreground,
            accent: colors.primary,
            accent_hover: Some(colors.primary_hover),
            accent_pressed: Some(colors.primary_active),
            link: colors.link,
            link_hover: colors.link_hover,
            control: colors.secondary,
            control_hover: colors.secondary_hover,
            info: colors.info,
            success: colors.success,
            warning: colors.warning,
            destructive: colors.danger,
            danger: colors.danger,
            folder: colors.chart_5,
            mark,
            mark_on_cursor: Some(embedded_mark_on_cursor(dark).unwrap_or(colors.danger)),
        }
    }

    /// Replaces the accent and the roles derived from it.
    ///
    /// The selection and links follow the accent in every mode. Dark mode keeps
    /// Explorer's neutral item selection, while light mode uses the accent for
    /// the selected row and an accent tint for framework lists.
    pub fn set_accent(&mut self, accent: Hsla, hover: Option<Hsla>, pressed: Option<Hsla>) {
        let dark = self.window.l < 0.5;
        let direction = if dark { 1.0 } else { -1.0 };
        self.set_accent_only(accent, hover, pressed);
        // Links and highlighted list text must read on the window whatever the
        // accent is; a dark accent on a dark window (or a light one on a light
        // window) is stepped towards the readable side of its own hue.
        self.link = readable_tone(accent, self.window, MIN_LINK_CONTRAST);
        self.link_hover = hover.unwrap_or_else(|| with_lightness(self.link, 0.1 * direction));
        if self.framework_selection.is_some() {
            if dark {
                self.framework_selection = Some(self.row_selected);
            } else {
                self.row_selected = accent;
                self.row_selected_text = text_on_preferred(accent, self.text);
                self.framework_selection = Some(mix_towards(self.window, accent, 0.3));
            }
        } else {
            // Selection is painted over window, zebra rows and table heads, so
            // it must be opaque. It stays a neutral Explorer step: the accent
            // belongs to the cursor row and the panel underline.
            self.row_selected = accent.alpha(1.0).mix_oklab(self.window, 0.32);
            self.row_selected_text = self.text;
        }
    }

    /// Changes only the accent itself, leaving selection and links in place.
    fn set_accent_only(&mut self, accent: Hsla, hover: Option<Hsla>, pressed: Option<Hsla>) {
        self.accent = accent;
        self.accent_hover = hover;
        self.accent_pressed = pressed;
        self.text_on_accent = text_on(accent);
    }

    /// Builds the roles from the platform window colors.
    ///
    /// The system reports one background and one foreground for the current
    /// appearance, so this is used only when the requested mode matches that
    /// appearance. Semantic colors and any missing system values come from the
    /// family document for the mode.
    pub fn from_system(
        look: &SystemLook,
        mode: ThemeMode,
        document: &ThemeConfig,
        overrides: &Overrides,
    ) -> Result<Self, String> {
        let mut palette = document.resolve(mode, &Overrides::default())?;
        let document_accent = palette.accent;
        let document_text_on_accent = palette.text_on_accent;
        if let Some(colors) = &look.colors {
            palette.window = colors.window;
            palette.content = colors.content;
            palette.chrome = colors.chrome;
            palette.title_bar = colors.title_bar;
            palette.panel = colors.panel;
            palette.row_alt = colors.row_alt;
            palette.row_hover = colors.row_hover;
            palette.row_selected = colors.row_selected;
            palette.row_selected_text = colors.row_selected_text;
            palette.framework_selection = Some(colors.framework_selection);
            palette.border = colors.border;
            palette.text = colors.text;
            palette.text_muted = colors.text_muted;
            palette.text_on_accent = colors.text_on_accent;
            palette.accent = colors.accent;
            palette.accent_hover = Some(colors.accent_hover);
            palette.accent_pressed = Some(colors.accent_pressed);
            palette.control = colors.control;
            palette.control_hover = colors.control_hover;
            palette.link = colors.link;
            palette.link_hover = colors.link_hover;
        } else if let (Some(background), Some(foreground)) = (look.background, look.foreground) {
            let dark = mode.is_dark();
            let direction = if dark { 1.0 } else { -1.0 };
            // `look.background` is already normalized to the shell surface
            // (`#202020` in dark mode); the file canvas is a separate role.
            let window = background;
            let canvas = if dark { dark_canvas() } else { window };
            let surfaces = explorer_surfaces(canvas, dark);
            palette.window = window;
            palette.content = surfaces.content;
            palette.chrome = surfaces.chrome;
            palette.title_bar = title_bar_color(dark);
            palette.panel = surfaces.panel;
            palette.row_alt = surfaces.row_alt;
            palette.row_hover = surfaces.row_hover;
            palette.border = surfaces.border;
            palette.text = foreground;
            palette.text_muted = muted_text(foreground, window, 5.5);
            palette.control = surfaces.control;
            palette.control_hover = surfaces.control_hover;
            palette.row_selected = if dark {
                surfaces.row_selected
            } else {
                palette.accent
            };
            palette.row_selected_text = if dark {
                palette.text
            } else {
                text_on_preferred(palette.accent, palette.text)
            };
            palette.framework_selection = if dark {
                Some(surfaces.row_selected)
            } else {
                Some(mix_towards(window, palette.accent, 0.3))
            };
            palette.link = palette.accent;
            palette.link_hover = with_lightness(palette.accent, 0.06 * direction);
        }

        if overrides.accent.is_none() && overrides.accent_source == AccentSource::Family {
            palette.set_accent(document_accent, None, None);
            palette.text_on_accent = document_text_on_accent;
        }

        apply_overrides(&mut palette, mode, overrides)?;
        Ok(palette)
    }

    /// Builds the roles Windows reports in high-contrast mode.
    ///
    /// High contrast is a system contract, not a brand surface: the family
    /// accent and its blends are replaced by the system highlight and text.
    pub fn from_high_contrast(colors: &HighContrastColors) -> Self {
        Self {
            window: colors.window,
            content: colors.window,
            chrome: colors.control,
            title_bar: colors.control,
            panel: colors.control,
            row_alt: colors.window,
            row_hover: colors.control,
            row_selected: colors.highlight,
            row_selected_text: colors.highlight_text,
            framework_selection: Some(colors.highlight),
            border: colors.border,
            input: colors.border,
            text: colors.text,
            text_muted: colors.muted,
            text_on_accent: colors.highlight_text,
            accent: colors.highlight,
            accent_hover: None,
            accent_pressed: None,
            link: colors.highlight,
            link_hover: colors.highlight,
            control: colors.control,
            control_hover: colors.control,
            info: colors.text,
            success: colors.text,
            warning: colors.text,
            destructive: colors.text,
            danger: colors.text,
            folder: colors.text,
            // High contrast is a system contract: do not invent a second hue.
            mark: colors.text,
            mark_on_cursor: None,
        }
    }

    /// Maps the family colors onto the framework's color roles.
    ///
    /// The framework builds its scheme from a light or dark base, so the mode
    /// chooses which base the family roles start from.
    pub fn to_theme_color(&self, mode: ThemeMode) -> ThemeColor {
        let dark = mode.is_dark();
        let direction = if dark { 1.0 } else { -1.0 };
        let hover = self
            .accent_hover
            .unwrap_or_else(|| with_lightness(self.accent, 0.08 * direction));
        // One pressed rule in both modes: the accent steps darker, the same
        // direction as the system's `AccentDark` ramp.
        let pressed = self
            .accent_pressed
            .unwrap_or_else(|| with_lightness(self.accent, PRESSED_ACCENT_STEP));
        let framework_selection = self.framework_selection.unwrap_or(self.row_selected);

        let mut palette = if dark {
            *ThemeColor::dark()
        } else {
            *ThemeColor::light()
        };
        palette.background = self.window;
        palette.foreground = self.text;
        palette.border = self.border;
        palette.input = self.input;
        // A translucent window-coloured scrim darkens a dark UI and would
        // wash out a light one; light overlays use an ink scrim instead.
        palette.overlay = if dark {
            // A black scrim darkens the dark backing under a modal; a
            // window-coloured one would lighten it.
            Hsla::from(rgb(0x00_00_00)).opacity(0.5)
        } else {
            self.text.opacity(0.32)
        };
        // Hairline window edge, only a touch stronger than the shared border:
        // one role for the framework and for the Win32 DWM frame.
        palette.window_border = crate::roles::window_border(self);

        palette.muted = self.control;
        palette.muted_foreground = self.text_muted;

        palette.popover = self.panel;
        palette.popover_foreground = self.text;
        // Grouped panels and accordions sit one small step darker than plain
        // `panel` in dark mode; light mode keeps the `panel` step.
        let grouped_panel = if dark {
            with_lightness(self.panel, -0.02)
        } else {
            self.panel
        };
        palette.group_box = grouped_panel;
        palette.group_box_foreground = self.text;
        palette.accordion = grouped_panel;

        palette.secondary = self.control;
        palette.secondary_foreground = self.text;
        palette.secondary_hover = self.control_hover;
        // Pressed controls move further from rest, never back towards it.
        palette.secondary_active = with_lightness(self.control_hover, 0.04 * direction);

        palette.accent = self.text.opacity(0.05);
        palette.accent_foreground = self.text;
        palette.caret = self.text;
        palette.selection = framework_selection;
        palette.ring = self.accent;
        palette.drag_border = self.accent;
        palette.drop_target = self.accent.opacity(0.18);

        palette.primary = self.accent;
        palette.primary_foreground = self.text_on_accent;
        palette.primary_hover = hover;
        palette.primary_active = pressed;

        let hover_delta = 0.08 * direction;
        let active_delta = 0.12 * direction;
        palette.danger = self.danger;
        palette.danger_foreground = text_on(self.danger);
        palette.danger_hover = with_lightness(self.danger, hover_delta);
        palette.danger_active = with_lightness(self.danger, active_delta);
        palette.success = self.success;
        palette.success_foreground = text_on(self.success);
        palette.success_hover = with_lightness(self.success, hover_delta);
        palette.success_active = with_lightness(self.success, active_delta);
        palette.warning = self.warning;
        palette.warning_foreground = text_on(self.warning);
        palette.warning_hover = with_lightness(self.warning, hover_delta);
        palette.warning_active = with_lightness(self.warning, active_delta);
        palette.info = self.info;
        palette.info_foreground = text_on(self.info);
        palette.info_hover = with_lightness(self.info, hover_delta);
        palette.info_active = with_lightness(self.info, active_delta);

        palette.button = self.control;
        palette.button_foreground = self.text;
        palette.button_hover = self.control_hover;
        palette.button_active = with_lightness(self.control_hover, 0.04 * direction);
        palette.button_primary = self.accent;
        palette.button_primary_foreground = self.text_on_accent;
        palette.button_primary_hover = hover;
        palette.button_primary_active = pressed;
        palette.button_secondary = self.control;
        palette.button_secondary_foreground = self.text;
        palette.button_secondary_hover = self.control_hover;
        palette.button_secondary_active = with_lightness(self.control_hover, 0.04 * direction);
        palette.button_danger = self.danger;
        palette.button_danger_foreground = text_on(self.danger);
        palette.button_danger_hover = with_lightness(self.danger, hover_delta);
        palette.button_danger_active = with_lightness(self.danger, active_delta);
        palette.button_success = self.success;
        palette.button_success_foreground = text_on(self.success);
        palette.button_success_hover = with_lightness(self.success, hover_delta);
        palette.button_success_active = with_lightness(self.success, active_delta);
        palette.button_warning = self.warning;
        palette.button_warning_foreground = text_on(self.warning);
        palette.button_warning_hover = with_lightness(self.warning, hover_delta);
        palette.button_warning_active = with_lightness(self.warning, active_delta);
        palette.button_info = self.info;
        palette.button_info_foreground = text_on(self.info);
        palette.button_info_hover = with_lightness(self.info, hover_delta);
        palette.button_info_active = with_lightness(self.info, active_delta);

        palette.link = self.link;
        palette.link_hover = self.link_hover;
        palette.link_active = pressed;

        palette.title_bar = self.title_bar;
        // Explorer's caption is one flat fill; a brighter border would read as
        // a gray strip under the black title bar.
        palette.title_bar_border = self.title_bar;
        palette.status_bar = self.chrome;
        palette.status_bar_border = self.border;
        palette.tab_bar = self.chrome;
        palette.tab_bar_segmented = self.control;
        palette.tab = self.window.opacity(0.0);
        palette.tab_foreground = self.text_muted;
        palette.tab_active = self.content;
        palette.tab_active_foreground = self.text;

        palette.table = self.content;
        palette.table_head = self.chrome;
        palette.table_head_foreground = self.text_muted;
        palette.table_even = self.row_alt;
        palette.table_hover = self.row_hover;
        palette.table_active = framework_selection;
        palette.table_active_border = self.accent;
        // Zebra bands alone separate rows; a hairline per row only adds noise.
        palette.table_row_border = self.window.opacity(0.0);
        palette.table_foot = self.content;
        palette.table_foot_foreground = self.text_muted;

        palette.list = self.content;
        palette.list_even = self.row_alt;
        palette.list_head = self.chrome;
        palette.list_hover = self.row_hover;
        palette.list_active = framework_selection;
        palette.list_active_border = self.accent;
        palette.list_highlight_foreground = self.link;

        palette.sidebar = self.chrome;
        palette.sidebar_foreground = self.text;
        palette.sidebar_border = self.border;
        palette.sidebar_accent = self.control;
        palette.sidebar_accent_foreground = self.text;
        palette.sidebar_primary = self.accent;
        palette.sidebar_primary_foreground = self.text_on_accent;

        palette.description_list_label = self.panel;
        palette.description_list_label_foreground = self.text_muted;
        palette.skeleton = self.control;
        palette.switch = self.text.opacity(0.16);
        palette.switch_thumb = self.text;
        palette.slider_bar = self.text.opacity(0.16);
        palette.slider_thumb = self.accent;
        palette.progress_bar = self.text.opacity(0.12);

        palette.scrollbar = self.window.opacity(0.0);
        palette.scrollbar_thumb = self.text.opacity(0.22);
        palette.scrollbar_thumb_hover = self.text.opacity(0.34);

        palette.chart_1 = self.accent;
        palette.chart_2 = self.success;
        palette.chart_3 = self.warning;
        palette.chart_4 = self.danger;
        palette.chart_5 = self.folder;
        palette.chart_bullish = self.success;
        palette.chart_bearish = self.danger;
        palette.chart_grid = self.text.opacity(0.06);

        palette
    }

    /// Converts the framework colors back into the hex strings a theme file
    /// carries, so the resolved palette can be registered as a theme.
    pub fn to_theme_config_colors(&self, mode: ThemeMode) -> Result<ThemeConfigColors, String> {
        let colors = self.to_theme_color(mode);
        let mut value = serde_json::Map::new();
        macro_rules! color_map {
            ($($field:ident => $name:literal),+ $(,)?) => {
                $(
                    value.insert(
                        $name.to_string(),
                        serde_json::Value::String(to_hex(colors.$field)),
                    );
                )+
            };
        }

        color_map! {
            accent => "accent.background",
            accent_foreground => "accent.foreground",
            accordion => "accordion.background",
            background => "background",
            border => "border",
            button => "button.background",
            button_active => "button.active.background",
            button_foreground => "button.foreground",
            button_hover => "button.hover.background",
            button_danger => "button.danger.background",
            button_danger_active => "button.danger.active.background",
            button_danger_foreground => "button.danger.foreground",
            button_danger_hover => "button.danger.hover.background",
            button_info => "button.info.background",
            button_info_active => "button.info.active.background",
            button_info_foreground => "button.info.foreground",
            button_info_hover => "button.info.hover.background",
            button_primary => "button.primary.background",
            button_primary_active => "button.primary.active.background",
            button_primary_foreground => "button.primary.foreground",
            button_primary_hover => "button.primary.hover.background",
            button_secondary => "button.secondary.background",
            button_secondary_active => "button.secondary.active.background",
            button_secondary_foreground => "button.secondary.foreground",
            button_secondary_hover => "button.secondary.hover.background",
            button_success => "button.success.background",
            button_success_active => "button.success.active.background",
            button_success_foreground => "button.success.foreground",
            button_success_hover => "button.success.hover.background",
            button_warning => "button.warning.background",
            button_warning_active => "button.warning.active.background",
            button_warning_foreground => "button.warning.foreground",
            button_warning_hover => "button.warning.hover.background",
            group_box => "group_box.background",
            group_box_foreground => "group_box.foreground",
            caret => "caret",
            chart_1 => "chart.1",
            chart_2 => "chart.2",
            chart_3 => "chart.3",
            chart_4 => "chart.4",
            chart_5 => "chart.5",
            chart_bullish => "chart.bullish",
            chart_bearish => "chart.bearish",
            chart_grid => "chart.grid",
            danger => "danger.background",
            danger_active => "danger.active.background",
            danger_foreground => "danger.foreground",
            danger_hover => "danger.hover.background",
            description_list_label => "description_list.label.background",
            description_list_label_foreground => "description_list.label.foreground",
            drag_border => "drag.border",
            drop_target => "drop_target.background",
            foreground => "foreground",
            info => "info.background",
            info_active => "info.active.background",
            info_foreground => "info.foreground",
            info_hover => "info.hover.background",
            input => "input.border",
            link => "link",
            link_active => "link.active",
            link_hover => "link.hover",
            list => "list.background",
            list_active => "list.active.background",
            list_active_border => "list.active.border",
            list_even => "list.even.background",
            list_head => "list.head.background",
            list_hover => "list.hover.background",
            list_highlight_foreground => "list.highlight.foreground",
            muted => "muted.background",
            muted_foreground => "muted.foreground",
            popover => "popover.background",
            popover_foreground => "popover.foreground",
            primary => "primary.background",
            primary_active => "primary.active.background",
            primary_foreground => "primary.foreground",
            primary_hover => "primary.hover.background",
            progress_bar => "progress.bar.background",
            ring => "ring",
            scrollbar => "scrollbar.background",
            scrollbar_thumb => "scrollbar.thumb.background",
            scrollbar_thumb_hover => "scrollbar.thumb.hover.background",
            secondary => "secondary.background",
            secondary_active => "secondary.active.background",
            secondary_foreground => "secondary.foreground",
            secondary_hover => "secondary.hover.background",
            selection => "selection.background",
            sidebar => "sidebar.background",
            sidebar_accent => "sidebar.accent.background",
            sidebar_accent_foreground => "sidebar.accent.foreground",
            sidebar_border => "sidebar.border",
            sidebar_foreground => "sidebar.foreground",
            sidebar_primary => "sidebar.primary.background",
            sidebar_primary_foreground => "sidebar.primary.foreground",
            skeleton => "skeleton.background",
            slider_bar => "slider.background",
            slider_thumb => "slider.thumb.background",
            success => "success.background",
            success_foreground => "success.foreground",
            success_hover => "success.hover.background",
            success_active => "success.active.background",
            switch => "switch.background",
            switch_thumb => "switch.thumb.background",
            tab => "tab.background",
            tab_active => "tab.active.background",
            tab_active_foreground => "tab.active.foreground",
            tab_bar => "tab_bar.background",
            tab_bar_segmented => "tab_bar.segmented.background",
            tab_foreground => "tab.foreground",
            table => "table.background",
            table_active => "table.active.background",
            table_active_border => "table.active.border",
            table_even => "table.even.background",
            table_head => "table.head.background",
            table_head_foreground => "table.head.foreground",
            table_foot => "table.foot.background",
            table_foot_foreground => "table.foot.foreground",
            table_hover => "table.hover.background",
            table_row_border => "table.row.border",
            title_bar => "title_bar.background",
            title_bar_border => "title_bar.border",
            status_bar => "status_bar.background",
            status_bar_border => "status_bar.border",
            warning => "warning.background",
            warning_active => "warning.active.background",
            warning_hover => "warning.hover.background",
            warning_foreground => "warning.foreground",
            overlay => "overlay",
            window_border => "window.border",
            red => "base.red",
            red_light => "base.red.light",
            green => "base.green",
            green_light => "base.green.light",
            blue => "base.blue",
            blue_light => "base.blue.light",
            yellow => "base.yellow",
            yellow_light => "base.yellow.light",
            magenta => "base.magenta",
            magenta_light => "base.magenta.light",
            cyan => "base.cyan",
            cyan_light => "base.cyan.light",
        };

        serde_json::from_value(serde_json::Value::Object(value)).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::contrast_ratio;
    use crate::system::SystemColors;

    #[test]
    fn high_contrast_uses_the_system_roles() {
        let colors = HighContrastColors {
            window: parse_hex("#000000").unwrap(),
            text: parse_hex("#FFFFFF").unwrap(),
            highlight: parse_hex("#00FF00").unwrap(),
            highlight_text: parse_hex("#000000").unwrap(),
            control: parse_hex("#101010").unwrap(),
            border: parse_hex("#FFFFFF").unwrap(),
            muted: parse_hex("#C0C0C0").unwrap(),
        };

        let palette = Palette::from_high_contrast(&colors);
        assert_eq!(palette.window, colors.window);
        assert_eq!(palette.text, colors.text);
        assert_eq!(palette.accent, colors.highlight);
        assert_eq!(palette.text_on_accent, colors.highlight_text);
        assert_eq!(palette.input, colors.border);

        let theme = palette.to_theme_color(ThemeMode::Dark);
        assert_eq!(theme.background, colors.window);
        assert_eq!(theme.foreground, colors.text);
        assert_eq!(theme.input, colors.border);
        assert_eq!(theme.primary, colors.highlight);
        assert_eq!(theme.primary_foreground, colors.highlight_text);
    }

    #[test]
    fn system_palette_takes_every_system_role() {
        let colors = SystemColors {
            window: parse_hex("#F3F3F3").unwrap(),
            content: parse_hex("#FFFFFF").unwrap(),
            chrome: parse_hex("#F3F3F3").unwrap(),
            title_bar: parse_hex("#FFFFFF").unwrap(),
            panel: parse_hex("#F9F9F9").unwrap(),
            row_alt: parse_hex("#F7F7F7").unwrap(),
            row_hover: parse_hex("#EDEDED").unwrap(),
            row_selected: parse_hex("#8A5A1E").unwrap(),
            row_selected_text: parse_hex("#FFFFFF").unwrap(),
            framework_selection: parse_hex("#DCC9B4").unwrap(),
            border: parse_hex("#D6D6D6").unwrap(),
            text: parse_hex("#1A1A1A").unwrap(),
            text_muted: parse_hex("#5C5C5C").unwrap(),
            text_on_accent: parse_hex("#FFFFFF").unwrap(),
            accent: parse_hex("#8A5A1E").unwrap(),
            accent_hover: parse_hex("#754B16").unwrap(),
            accent_pressed: parse_hex("#5F3D12").unwrap(),
            control: parse_hex("#F0F0F0").unwrap(),
            control_hover: parse_hex("#E8E8E8").unwrap(),
            link: parse_hex("#8A5A1E").unwrap(),
            link_hover: parse_hex("#754B16").unwrap(),
        };
        let look = SystemLook {
            font_family: None,
            rem_size: 13.7,
            text_scale: 1.0,
            accent: Some(colors.accent),
            accent_hover: Some(colors.accent_hover),
            accent_pressed: Some(colors.accent_pressed),
            accent_light2: None,
            accent_dark2: None,
            background: Some(colors.window),
            foreground: Some(colors.text),
            colors: Some(colors),
            high_contrast: false,
            high_contrast_colors: None,
        };
        let document = ThemeConfig::embedded_light().expect("light document");
        let palette =
            Palette::from_system(&look, ThemeMode::Light, &document, &Overrides::default())
                .expect("system palette");

        assert_eq!(palette.window, colors.window);
        assert_eq!(palette.content, colors.content);
        assert_eq!(palette.chrome, colors.chrome);
        assert_eq!(palette.title_bar, colors.title_bar);
        assert_eq!(palette.panel, colors.panel);
        assert_eq!(palette.control, colors.control);
        assert_eq!(palette.text, colors.text);
        assert_eq!(palette.text_muted, colors.text_muted);
        assert_eq!(palette.row_selected, colors.row_selected);
        assert_eq!(palette.row_selected_text, colors.row_selected_text);
        assert_eq!(
            palette.framework_selection,
            Some(colors.framework_selection)
        );
        assert_eq!(palette.accent, colors.accent);
        assert_eq!(palette.text_on_accent, colors.text_on_accent);
        assert_eq!(palette.link, colors.link);

        let theme = palette.to_theme_color(ThemeMode::Light);
        assert_eq!(theme.table, colors.content);
        assert_eq!(theme.list, colors.content);
        assert_eq!(theme.status_bar, colors.chrome);
        assert_eq!(theme.tab_bar, colors.chrome);
        assert_eq!(theme.tab_active, colors.content);
        assert_eq!(theme.list_active, colors.framework_selection);
        assert_eq!(theme.selection, colors.framework_selection);
        assert_eq!(theme.link, colors.link);
        assert_eq!(theme.list_highlight_foreground, colors.link);
    }

    #[test]
    fn dark_system_fallback_separates_window_and_canvas() {
        let look = SystemLook {
            font_family: None,
            rem_size: 13.7,
            text_scale: 1.0,
            accent: None,
            accent_hover: None,
            accent_pressed: None,
            accent_light2: None,
            accent_dark2: None,
            background: Some(parse_hex("#202020").expect("background")),
            foreground: Some(parse_hex("#FFFFFF").expect("foreground")),
            colors: None,
            high_contrast: false,
            high_contrast_colors: None,
        };
        let document = ThemeConfig::embedded().expect("dark document");
        let palette =
            Palette::from_system(&look, ThemeMode::Dark, &document, &Overrides::default())
                .expect("dark system palette");

        assert_eq!(to_hex(palette.window), "#202020");
        assert_eq!(to_hex(palette.content), "#191919");
        assert_eq!(to_hex(palette.panel), "#2B2B2B");
        assert_eq!(to_hex(palette.input), "#101010");
        assert_eq!(
            to_hex(palette.to_theme_color(ThemeMode::Dark).input),
            "#101010"
        );
        assert_eq!(to_hex(palette.row_selected), "#323232");
        assert!(palette.panel.l > palette.window.l);
        assert!(palette.border.l > palette.panel.l);
        assert!(palette.input.l < palette.panel.l);
    }

    #[test]
    fn accent_override_retints_links_and_selection() {
        let red = parse_hex("#DC2626").unwrap();
        let config = ThemeConfig::embedded_light().expect("light document");
        let mut palette = config
            .resolve(ThemeMode::Light, &Overrides::default().with_accent(red))
            .expect("accent override");
        assert!(contrast_ratio(palette.link, palette.window) >= 4.5);
        assert!((palette.link.h - red.h).abs() < 1e-3);
        assert_ne!(palette.row_selected, palette.window);

        // The system palette marks a framework selection, so a light accent
        // change makes the selected row itself the accent.
        palette.framework_selection = Some(palette.row_selected);
        palette.set_accent(red, None, None);
        assert_eq!(palette.row_selected, red);
        // Links must read on the window: the red is stepped darker only as far
        // as AA requires, keeping its hue.
        assert!(contrast_ratio(palette.link, palette.window) >= 4.5);
        assert!((palette.link.h - red.h).abs() < 1e-3);

        let dark = ThemeConfig::embedded().expect("dark document");
        let dark = dark
            .resolve(ThemeMode::Dark, &Overrides::default().with_accent(red))
            .expect("accent override");
        assert!(contrast_ratio(dark.link, dark.window) >= 4.5);
        assert!((dark.link.h - red.h).abs() < 1e-3);
    }

    #[test]
    fn changing_the_accent_keeps_the_document_mark() {
        use crate::roles::{self, RowLook};

        let mut palette =
            palette_with(Hsla::from(rgb(0xEA_00_5E)), ThemeMode::Light).expect("family palette");
        let mark = palette.mark;
        let name = roles::mark_color(&palette);

        palette.set_accent(Hsla::from(rgb(0x00_78_D4)), None, None);

        assert_eq!(palette.mark, mark);
        assert_eq!(roles::mark_color(&palette), name);
        assert_eq!(
            crate::list::row_background(
                RowLook {
                    marked: true,
                    ..RowLook::default()
                },
                &palette
            ),
            palette.content,
            "отметка не должна заливать строку"
        );
    }

    #[test]
    fn pressed_controls_do_not_return_to_rest() {
        let palette = ThemeConfig::embedded()
            .expect("dark document")
            .resolve(ThemeMode::Dark, &Overrides::default())
            .expect("dark palette");
        let theme = palette.to_theme_color(ThemeMode::Dark);
        assert_ne!(theme.button_active, palette.control);
        assert_ne!(theme.secondary_active, palette.control);
        assert!(theme.button_active.l > palette.control_hover.l);
    }

    #[test]
    fn dark_accent_on_dark_window_keeps_links_readable() {
        let navy = parse_hex("#1E3A8A").unwrap();
        let mut palette = ThemeConfig::embedded()
            .expect("dark document")
            .resolve(ThemeMode::Dark, &Overrides::default())
            .expect("dark palette");
        palette.set_accent(navy, None, None);
        assert!(contrast_ratio(palette.link, palette.window) >= 4.5);
        assert!((palette.link.h - navy.h).abs() < 1e-3);
        assert_eq!(palette.accent, navy, "the accent itself is not changed");
    }

    #[test]
    fn dark_overlay_darkens_the_backing() {
        let palette = ThemeConfig::embedded()
            .expect("dark document")
            .resolve(ThemeMode::Dark, &Overrides::default())
            .expect("dark palette");
        let overlay = palette.to_theme_color(ThemeMode::Dark).overlay;
        assert!(overlay.a > 0.0);
        assert!(overlay.l < 0.01, "scrim is black, not window-coloured");
    }

    #[test]
    fn pressed_accent_darkens_in_both_modes() {
        let accent = parse_hex("#2563EB").unwrap();
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let document = if mode.is_dark() {
                ThemeConfig::embedded()
            } else {
                ThemeConfig::embedded_light()
            };
            let mut palette = document
                .expect("family document")
                .resolve(mode, &Overrides::default())
                .expect("palette");
            palette.accent_pressed = None;
            palette.accent = accent;
            let pressed = palette.to_theme_color(mode).primary_active;
            assert!(pressed.l < accent.l, "{mode:?}: pressed must be darker");
        }
    }
}

#[cfg(test)]
mod discovered_theme_tests {
    use super::ThemeDocuments;
    use crate::{ThemeOverlay, ThemePreference};

    #[test]
    fn every_discovered_pair_is_in_menu_and_accepts_the_overlay() {
        let documents = ThemeDocuments::embedded().expect("valid bundled theme documents");
        let overlay =
            ThemeOverlay::parse(r##"{"dark":{"accent":"#123456"},"light":{"accent":"#654321"}}"##)
                .unwrap();
        let overlaid = documents.clone().with_overlay(&overlay).unwrap();
        for (preference, _, _) in crate::preferences::EXTRA_DOCUMENTS {
            assert!(
                ThemePreference::options()
                    .iter()
                    .any(|(choice, _)| choice == preference)
            );
            assert!(documents.extra.contains_key(preference.id()));
            let (dark, light) = overlaid.pair(*preference);
            assert_eq!(dark.accent, "#123456");
            assert_eq!(light.accent, "#654321");
            assert!(preference.uses_document_surfaces());
            assert!(preference.follows_system());
        }
    }
}

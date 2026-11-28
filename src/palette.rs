//! The product color system: one JSON document mapped onto the GPUI Kit theme.
//!
//! Every color the applications paint is reachable from this module. The
//! document is the family default; an application changes only what makes it
//! recognizable through [`Overrides`].

use std::path::Path;

use gpui_kit::Hsla;
use gpui_kit::component::theme::ThemeColor;
use serde::{Deserialize, Serialize};

use crate::color::{parse_hex, text_on, with_lightness};
use crate::overrides::Overrides;

/// Human-readable theme document. One role per meaningful surface.
#[derive(Clone, Debug, Serialize, Deserialize)]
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
}

impl ThemeConfig {
    /// Parses one document without touching the disk.
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| error.to_string())
    }

    /// Parses the family document compiled into the binary.
    pub fn embedded() -> Result<Self, String> {
        Self::parse(crate::EMBEDDED_DARK)
    }

    /// Reads a theme document from `path`.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        Self::parse(&text)
    }

    /// Writes the embedded family document to `path` when the file is missing.
    pub fn seed(path: &Path) -> std::io::Result<()> {
        if path.exists() {
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, crate::EMBEDDED_DARK.as_bytes())
    }

    /// Resolves the document into concrete colors with application overrides.
    pub fn resolve(&self, overrides: &Overrides) -> Result<Palette, String> {
        let mut palette = Palette {
            window: parse_hex(&self.window)?,
            chrome: parse_hex(&self.chrome)?,
            panel: parse_hex(&self.panel)?,
            row_alt: parse_hex(&self.row_alt)?,
            row_hover: parse_hex(&self.row_hover)?,
            row_selected: parse_hex(&self.row_selected)?,
            border: parse_hex(&self.border)?,
            text: parse_hex(&self.text)?,
            text_muted: parse_hex(&self.text_muted)?,
            text_on_accent: parse_hex(&self.text_on_accent)?,
            accent: parse_hex(&self.accent)?,
            control: parse_hex(&self.control)?,
            control_hover: parse_hex(&self.control_hover)?,
            info: parse_hex(&self.info)?,
            success: parse_hex(&self.success)?,
            warning: parse_hex(&self.warning)?,
            destructive: parse_hex(&self.destructive)?,
            danger: parse_hex(&self.danger)?,
            folder: parse_hex(&self.folder)?,
        };

        if let Some(background) = overrides.background {
            palette.window = background;
            palette.chrome = with_lightness(background, 0.03);
            palette.panel = with_lightness(background, 0.05);
            palette.row_alt = with_lightness(background, 0.02);
            palette.row_hover = with_lightness(background, 0.07);
            palette.row_selected = with_lightness(background, 0.11);
            palette.border = with_lightness(background, 0.12);
            palette.control = with_lightness(background, 0.07);
            palette.control_hover = with_lightness(background, 0.12);
        }
        if let Some(panel) = overrides.panel {
            palette.panel = panel;
        }
        if let Some(control) = overrides.control {
            palette.control = control;
        }
        if let Some(accent) = overrides.accent {
            palette.accent = accent;
            palette.text_on_accent = text_on(accent);
            palette.row_selected = accent.opacity(0.22);
        }

        Ok(palette)
    }
}

/// Resolved family colors.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub window: Hsla,
    pub chrome: Hsla,
    pub panel: Hsla,
    pub row_alt: Hsla,
    pub row_hover: Hsla,
    pub row_selected: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_on_accent: Hsla,
    pub accent: Hsla,
    pub control: Hsla,
    pub control_hover: Hsla,
    pub info: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub destructive: Hsla,
    pub danger: Hsla,
    pub folder: Hsla,
}

impl Palette {
    /// Maps the family colors onto the framework's color roles.
    pub fn to_theme_color(&self) -> ThemeColor {
        let hover = with_lightness(self.accent, 0.1);
        let pressed = with_lightness(self.accent, -0.08);

        let mut palette = *ThemeColor::dark();
        palette.background = self.window;
        palette.foreground = self.text;
        palette.border = self.border;
        palette.input = self.border;
        palette.overlay = self.window.opacity(0.72);
        palette.window_border = with_lightness(self.border, 0.04);

        palette.muted = self.control;
        palette.muted_foreground = self.text_muted;

        palette.popover = self.panel;
        palette.popover_foreground = self.text;
        palette.group_box = self.panel;
        palette.group_box_foreground = self.text;
        palette.accordion = self.panel;

        palette.secondary = self.control;
        palette.secondary_foreground = self.text;
        palette.secondary_hover = self.control_hover;
        palette.secondary_active = with_lightness(self.control_hover, -0.04);

        palette.accent = self.text.opacity(0.05);
        palette.accent_foreground = self.text;
        palette.caret = self.text;
        palette.selection = self.accent.opacity(0.35);
        palette.ring = self.accent;
        palette.drag_border = self.accent;
        palette.drop_target = self.accent.opacity(0.18);

        palette.primary = self.accent;
        palette.primary_foreground = self.text_on_accent;
        palette.primary_hover = hover;
        palette.primary_active = pressed;

        palette.danger = self.danger;
        palette.danger_foreground = text_on(self.danger);
        palette.danger_hover = with_lightness(self.danger, 0.08);
        palette.danger_active = with_lightness(self.danger, -0.06);
        palette.success = self.success;
        palette.success_foreground = text_on(self.success);
        palette.success_hover = with_lightness(self.success, 0.08);
        palette.success_active = with_lightness(self.success, -0.06);
        palette.warning = self.warning;
        palette.warning_foreground = text_on(self.warning);
        palette.warning_hover = with_lightness(self.warning, 0.06);
        palette.warning_active = with_lightness(self.warning, -0.06);
        palette.info = self.info;
        palette.info_foreground = text_on(self.info);
        palette.info_hover = with_lightness(self.info, 0.08);
        palette.info_active = with_lightness(self.info, -0.06);

        palette.button = self.control;
        palette.button_foreground = self.text;
        palette.button_hover = self.control_hover;
        palette.button_active = with_lightness(self.control_hover, -0.04);
        palette.button_primary = self.accent;
        palette.button_primary_foreground = self.text_on_accent;
        palette.button_primary_hover = hover;
        palette.button_primary_active = pressed;
        palette.button_secondary = self.control;
        palette.button_secondary_foreground = self.text;
        palette.button_secondary_hover = self.control_hover;
        palette.button_secondary_active = with_lightness(self.control_hover, -0.04);
        palette.button_danger = self.danger;
        palette.button_danger_foreground = text_on(self.danger);
        palette.button_danger_hover = with_lightness(self.danger, 0.08);
        palette.button_danger_active = with_lightness(self.danger, -0.06);
        palette.button_success = self.success;
        palette.button_success_foreground = text_on(self.success);
        palette.button_success_hover = with_lightness(self.success, 0.08);
        palette.button_success_active = with_lightness(self.success, -0.06);
        palette.button_warning = self.warning;
        palette.button_warning_foreground = text_on(self.warning);
        palette.button_warning_hover = with_lightness(self.warning, 0.06);
        palette.button_warning_active = with_lightness(self.warning, -0.06);
        palette.button_info = self.info;
        palette.button_info_foreground = text_on(self.info);
        palette.button_info_hover = with_lightness(self.info, 0.08);
        palette.button_info_active = with_lightness(self.info, -0.06);

        palette.link = self.accent;
        palette.link_hover = hover;
        palette.link_active = pressed;

        palette.title_bar = self.chrome;
        palette.title_bar_border = self.border;
        palette.status_bar = self.chrome;
        palette.status_bar_border = self.border;
        palette.tab_bar = self.window;
        palette.tab_bar_segmented = self.control;
        palette.tab = self.window.opacity(0.0);
        palette.tab_foreground = self.text_muted;
        palette.tab_active = self.control_hover;
        palette.tab_active_foreground = self.text;

        palette.table = self.window;
        palette.table_head = self.chrome;
        palette.table_head_foreground = self.text_muted;
        palette.table_even = self.row_alt;
        palette.table_hover = self.row_hover;
        palette.table_active = self.row_selected;
        palette.table_active_border = self.accent;
        // Zebra bands alone separate rows; a hairline per row only adds noise.
        palette.table_row_border = self.window.opacity(0.0);
        palette.table_foot = self.window;
        palette.table_foot_foreground = self.text_muted;

        palette.list = self.window;
        palette.list_even = self.row_alt;
        palette.list_head = self.chrome;
        palette.list_hover = self.row_hover;
        palette.list_active = self.row_selected;
        palette.list_active_border = self.accent;
        palette.list_highlight_foreground = self.accent;

        palette.sidebar = self.window;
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
        palette.chart_grid = self.text.opacity(0.06);

        palette
    }
}

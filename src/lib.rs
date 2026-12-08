//! Shared design tokens and GPUI Kit theme for the vibe-code desktop apps.
//!
//! The crate owns the family palette, the compact desktop scale and the mapping
//! onto GPUI Kit's `ThemeColor`. Application layout metrics stay in the
//! applications; an application changes only its accent or window surface
//! through [`Overrides`].

pub mod checks;
pub mod color;
pub mod controls;
pub mod custom;
pub mod dialog;
pub mod gpui;
pub mod gray;
pub mod list;
pub mod overrides;
pub mod palette;
pub mod preferences;
mod progress_value;
pub mod roles;
mod row_logic;
pub mod system;
pub mod title_bar;
pub mod tokens;
pub mod window;
mod window_geometry;

use std::path::Path;

pub use custom::ThemeOverlay;
pub use gpui::{ActivePalette, active_palette, apply, install, style_title_bar, watch};
pub use overrides::{AccentSource, ColorSource, Overrides};
pub use palette::{Palette, Radii, ThemeConfig, ThemeDocuments};
pub use preferences::ThemePreference;
pub use system::HighContrastColors;
pub use tokens::*;

/// The guaranteed dark family fallback compiled into the binary.
pub const EMBEDDED_DARK: &str = include_str!("../themes/family-dark.json");

/// The guaranteed light family fallback compiled into the binary.
pub const EMBEDDED_LIGHT: &str = include_str!("../themes/family-light.json");

/// Parses the embedded dark family theme.
pub fn embedded() -> Result<ThemeConfig, String> {
    ThemeConfig::embedded()
}

/// Parses both embedded family themes.
pub fn embedded_documents() -> Result<ThemeDocuments, String> {
    ThemeDocuments::embedded()
}

/// Reads a theme document from `path`.
pub fn load(path: &Path) -> Result<ThemeConfig, String> {
    ThemeConfig::load(path)
}

/// Writes the embedded family document to `path` when the file is missing.
pub fn seed(path: &Path) -> std::io::Result<()> {
    ThemeConfig::seed(path)
}

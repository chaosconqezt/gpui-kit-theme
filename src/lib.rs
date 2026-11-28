//! Shared design tokens and GPUI Kit theme for the vibe-code desktop apps.
//!
//! The crate owns the family palette, the compact desktop scale and the mapping
//! onto GPUI Kit's `ThemeColor`. Application layout metrics stay in the
//! applications; an application changes only its accent or window surface
//! through [`Overrides`].

mod color;
pub mod gpui;
pub mod overrides;
pub mod palette;
pub mod preferences;
pub mod roles;
pub mod system;
pub mod tokens;

use std::path::Path;

pub use gpui::{apply, install};
pub use overrides::Overrides;
pub use palette::{Palette, ThemeConfig};
pub use preferences::ThemePreference;
pub use tokens::*;

/// The guaranteed family fallback compiled into the binary.
pub const EMBEDDED_DARK: &str = include_str!("../themes/family-dark.json");

/// Parses the embedded family theme.
pub fn embedded() -> Result<ThemeConfig, String> {
    ThemeConfig::embedded()
}

/// Reads a theme document from `path`.
pub fn load(path: &Path) -> Result<ThemeConfig, String> {
    ThemeConfig::load(path)
}

/// Writes the embedded family document to `path` when the file is missing.
pub fn seed(path: &Path) -> std::io::Result<()> {
    ThemeConfig::seed(path)
}

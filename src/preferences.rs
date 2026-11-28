//! Which color scheme the window should use.
//!
//! `System` follows the operating system appearance; the theme layer itself
//! only knows the concrete light and dark modes.

use gpui_kit::WindowAppearance;
use gpui_kit::component::theme::ThemeMode;
use serde::{Deserialize, Serialize};

/// Persisted theme preference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    Light,
    Dark,
    #[default]
    System,
}

impl ThemePreference {
    /// Resolves the concrete theme mode for the given system appearance.
    pub fn mode(self, appearance: WindowAppearance) -> ThemeMode {
        match self {
            Self::Light => ThemeMode::Light,
            Self::Dark => ThemeMode::Dark,
            Self::System => appearance.into(),
        }
    }
}

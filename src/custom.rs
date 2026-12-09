//! Custom theme overlay: a user JSON file that overrides family colors and radii.
//!
//! The file sits next to `theme.conf` and is optional. Its `dark` and `light`
//! sections override the roles of the active theme for that mode (family or
//! gray); `radius` replaces the corner radii. Unknown keys are errors, so a
//! typo in a role name does not pass silently.
//!
//! ```json
//! { "radius": { "control": 6 }, "dark": { "accent": "#7FA8D9" }, "light": {} }
//! ```

use std::path::Path;

use serde::Deserialize;

use crate::palette::{Radii, ThemeConfig, ThemeDocuments};

/// The user's overrides, parsed from JSON and applied on top of the documents.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct ThemeOverlay {
    #[serde(default)]
    pub radius: RadiusOverlay,
    /// Role overrides for dark mode: `{"role": "#HEX"}`.
    #[serde(default)]
    pub dark: serde_json::Map<String, serde_json::Value>,
    /// Role overrides for light mode: `{"role": "#HEX"}`.
    #[serde(default)]
    pub light: serde_json::Map<String, serde_json::Value>,
}

/// Radii the overlay may replace; a missing key keeps the family value.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct RadiusOverlay {
    pub control: Option<f32>,
    pub surface: Option<f32>,
    pub window: Option<f32>,
}

impl ThemeOverlay {
    /// Parses one overlay document without touching the disk.
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| error.to_string())
    }

    /// Reads the overlay at `path`. A missing file is `Ok(None)`: no overlay.
    pub fn load(path: &Path) -> Result<Option<Self>, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text).map(Some),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }
}

impl ThemeDocuments {
    /// Applies the overlay to every dark and light document, family and gray alike.
    pub fn with_overlay(mut self, overlay: &ThemeOverlay) -> Result<Self, String> {
        self.dark = merge(&self.dark, &overlay.dark)?;
        self.gray_dark = merge(&self.gray_dark, &overlay.dark)?;
        self.light = merge(&self.light, &overlay.light)?;
        self.gray_light = merge(&self.gray_light, &overlay.light)?;
        for (dark, light) in self.extra.values_mut() {
            *dark = merge(dark, &overlay.dark)?;
            *light = merge(light, &overlay.light)?;
        }
        self.radii = radii(self.radii, &overlay.radius)?;
        Ok(self)
    }
}

/// Replaces the roles named in `colors`; an unknown role is an error.
fn merge(
    config: &ThemeConfig,
    colors: &serde_json::Map<String, serde_json::Value>,
) -> Result<ThemeConfig, String> {
    if colors.is_empty() {
        return Ok(config.clone());
    }
    let mut value = serde_json::to_value(config).map_err(|error| error.to_string())?;
    let roles = value
        .as_object_mut()
        .ok_or_else(|| "theme document is not an object".to_string())?;
    for (role, color) in colors {
        let Some(slot) = roles.get_mut(role) else {
            return Err(format!("unknown theme role: {role}"));
        };
        if !color.is_string() {
            return Err(format!("theme role {role} needs a #HEX string"));
        }
        *slot = color.clone();
    }
    serde_json::from_value(value).map_err(|error| error.to_string())
}

/// Replaces the radii named in the overlay; each must be finite and not negative.
fn radii(base: Radii, overlay: &RadiusOverlay) -> Result<Radii, String> {
    let pick = |name: &str, value: Option<f32>, fallback: f32| match value {
        Some(value) if value.is_finite() && value >= 0.0 => Ok(value),
        Some(value) => Err(format!("radius {name} must be >= 0, got {value}")),
        None => Ok(fallback),
    };
    Ok(Radii {
        control: pick("control", overlay.control, base.control)?,
        surface: pick("surface", overlay.surface, base.surface)?,
        window: pick("window", overlay.window, base.window)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_replaces_named_roles_only() {
        let documents = ThemeDocuments::embedded().expect("embedded");
        let overlay = ThemeOverlay::parse(r##"{"dark": {"accent": "#123456"}}"##).expect("json");
        let patched = documents.clone().with_overlay(&overlay).expect("merge");
        assert_eq!(patched.dark.accent, "#123456");
        assert_eq!(patched.gray_dark.accent, "#123456");
        assert_eq!(patched.light.accent, documents.light.accent);
        assert_eq!(patched.dark.window, documents.dark.window);
    }

    #[test]
    fn unknown_role_and_radius_key_are_errors() {
        assert!(ThemeOverlay::parse(r##"{"dark": {"acent": "#123456"}}"##).is_ok());
        let typo = ThemeOverlay::parse(r##"{"dark": {"acent": "#123456"}}"##).expect("json");
        let error = ThemeDocuments::embedded()
            .expect("embedded")
            .with_overlay(&typo)
            .expect_err("unknown role");
        assert!(error.contains("acent"));
        assert!(ThemeOverlay::parse(r#"{"radius": {"contro": 3}}"#).is_err());
        assert!(ThemeOverlay::parse(r#"{"colour": {}}"#).is_err());
    }

    #[test]
    fn radius_overlay_keeps_missing_keys_and_rejects_negative() {
        let documents = ThemeDocuments::embedded().expect("embedded");
        let overlay = ThemeOverlay::parse(r#"{"radius": {"control": 9}}"#).expect("json");
        let patched = documents.clone().with_overlay(&overlay).expect("radii");
        assert_eq!(patched.radii.control, 9.0);
        assert_eq!(patched.radii.surface, documents.radii.surface);
        let negative = ThemeOverlay::parse(r#"{"radius": {"window": -1}}"#).expect("json");
        assert!(documents.with_overlay(&negative).is_err());
    }

    #[test]
    fn missing_file_means_no_overlay() {
        let path = std::env::temp_dir().join("tn-no-such-overlay-file.json");
        assert!(matches!(ThemeOverlay::load(&path), Ok(None)));
    }
}

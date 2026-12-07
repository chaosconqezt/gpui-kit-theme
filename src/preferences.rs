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
    /// The gray theme: system accent, neutral gray surfaces, one shade knob.
    Gray,
}

impl ThemePreference {
    /// Every preference the family offers, in menu order.
    ///
    /// Applications build their theme menu from this list instead of naming
    /// the choices themselves: a preference added here appears in every
    /// family menu without an application change.
    pub const ALL: [Self; 4] = [Self::Light, Self::Dark, Self::System, Self::Gray];

    /// Resolves the concrete theme mode for the given system appearance.
    pub fn mode(self, appearance: WindowAppearance) -> ThemeMode {
        match self {
            Self::Light => ThemeMode::Light,
            Self::Dark => ThemeMode::Dark,
            Self::System | Self::Gray => appearance.into(),
        }
    }

    /// Whether the window follows the operating system's light/dark switch.
    pub const fn follows_system(self) -> bool {
        matches!(self, Self::System | Self::Gray)
    }

    /// Stable identifier persisted by applications (`light`/`dark`/`system`).
    ///
    /// This is the serde name: the stored value and the identifier are the
    /// same string, so a settings file stays readable across both.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
            Self::Gray => "gray",
        }
    }

    /// The preference with this [`id`](Self::id), if the family offers it.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|preference| preference.id() == id)
    }

    /// Menu title of the preference, in the family applications' language.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Light => "Светлая",
            Self::Dark => "Тёмная",
            Self::System => "Система",
            Self::Gray => "Серая",
        }
    }

    /// The choices a theme menu offers: preference and its menu title.
    pub const OPTIONS: &'static [(Self, &'static str)] = &[
        (Self::Light, Self::Light.title()),
        (Self::Dark, Self::Dark.title()),
        (Self::System, Self::System.title()),
        (Self::Gray, Self::Gray.title()),
    ];

    pub fn options() -> &'static [(Self, &'static str)] {
        Self::OPTIONS
    }
}

#[cfg(test)]
mod tests {
    use super::ThemePreference;

    #[test]
    fn options_round_trip_through_ids() {
        assert_eq!(ThemePreference::default(), ThemePreference::System);
        assert_eq!(ThemePreference::options().len(), ThemePreference::ALL.len());
        for (preference, title) in ThemePreference::options() {
            assert_eq!(*title, preference.title());
            assert!(!title.is_empty());
            assert_eq!(
                ThemePreference::from_id(preference.id()),
                Some(*preference),
                "id {} обязан вести обратно",
                preference.id()
            );
        }
        assert_eq!(ThemePreference::from_id(""), None);
        assert_eq!(ThemePreference::from_id("sepia"), None);
        assert_eq!(
            ThemePreference::from_id("gray"),
            Some(ThemePreference::Gray)
        );
    }
}

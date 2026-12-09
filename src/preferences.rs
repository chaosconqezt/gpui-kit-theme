//! Which color scheme the window should use.
//!
//! `System` follows the operating system appearance; the theme layer itself
//! only knows the concrete light and dark modes.

use gpui_kit::WindowAppearance;
use gpui_kit::component::theme::ThemeMode;
use serde::{Deserialize, Serialize};

// The built-in choices and discovered theme variants are generated together so
// serde IDs, menu choices and compiled documents cannot get out of sync.
include!(concat!(env!("OUT_DIR"), "/extra_themes.rs"));

impl ThemePreference {
    /// Every preference the family offers, in menu order.
    ///
    /// Applications build their theme menu from this list instead of naming
    /// the choices themselves: a preference added here appears in every
    /// family menu without an application change.
    pub const ALL: &'static [Self] = PREFERENCE_ALL;

    /// Maps [`Self::Unknown`] to [`Self::System`] while keeping every known choice.
    pub const fn normalize(self) -> Self {
        match self {
            Self::Unknown => Self::System,
            known => known,
        }
    }

    /// Resolves the concrete theme mode for the given system appearance.
    pub fn mode(self, appearance: WindowAppearance) -> ThemeMode {
        match self.normalize() {
            Self::Light => ThemeMode::Light,
            Self::Dark => ThemeMode::Dark,
            _ => appearance.into(),
        }
    }

    /// Whether the window follows the operating system's light/dark switch.
    pub const fn follows_system(self) -> bool {
        match self.normalize() {
            Self::Light | Self::Dark => false,
            _ => true,
        }
    }

    /// Whether the preference uses its own document surfaces instead of OS window colors.
    pub const fn uses_document_surfaces(self) -> bool {
        match self.normalize() {
            Self::Light | Self::Dark | Self::System | Self::Unknown => false,
            _ => true,
        }
    }

    /// Stable identifier persisted by applications (`light`/`dark`/`system`).
    ///
    /// This is the serde name: the stored value and the identifier are the
    /// same string, so a settings file stays readable across both.
    pub fn id(self) -> &'static str {
        match self.normalize() {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System | Self::Unknown => "system",
            Self::Gray => "gray",
            extra => extra.extra_id().unwrap_or("system"),
        }
    }

    /// The preference with this [`id`](Self::id), if the family offers it.
    pub fn from_id(id: &str) -> Option<Self> {
        let id = id.trim();
        Self::ALL
            .iter()
            .copied()
            .find(|preference| preference.id() == id)
    }

    /// Resolves an arbitrary stored string to a supported preference, falling
    /// back to [`Self::System`] instead of failing when a theme is renamed or removed.
    pub fn from_id_or_default(id: &str) -> Self {
        Self::from_id(id).unwrap_or_default()
    }

    /// Menu title of the preference, in the family applications' language.
    pub fn title(self) -> &'static str {
        match self.normalize() {
            Self::Light => "Светлая",
            Self::Dark => "Тёмная",
            Self::System | Self::Unknown => "Система",
            Self::Gray => "Серая",
            extra => extra.extra_title().unwrap_or("Система"),
        }
    }

    /// Lowercase noun phrase for status bars and tooltips ("светлая", "как в системе", …).
    pub fn label(self) -> &'static str {
        match self.normalize() {
            Self::Light => "светлая",
            Self::Dark => "тёмная",
            Self::System | Self::Unknown => "как в системе",
            Self::Gray => "серая",
            extra => extra.extra_title().unwrap_or("как в системе"),
        }
    }

    /// Icon representing this preference in compact toolbar buttons.
    pub const fn icon_name(self) -> gpui_kit::component::IconName {
        use gpui_kit::component::IconName;
        match self.normalize() {
            Self::Light => IconName::Sun,
            Self::Dark => IconName::Moon,
            _ => IconName::Palette,
        }
    }

    /// Index of this preference inside [`Self::ALL`].
    pub fn index(self) -> usize {
        let normalized = self.normalize();
        Self::ALL
            .iter()
            .position(|item| *item == normalized)
            .unwrap_or(0)
    }

    /// Preference at `index` in [`Self::ALL`], falling back to [`Self::System`].
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }

    /// Legacy built-in choices. For all discovered themes use [`Self::options`].
    #[deprecated(note = "use ThemePreference::options() for the full discovered theme list")]
    pub const OPTIONS: &'static [(Self, &'static str)] = &[
        (Self::Light, "Светлая"),
        (Self::Dark, "Тёмная"),
        (Self::System, "Система"),
        (Self::Gray, "Серая"),
    ];

    /// Builds menu entries from the canonical list of preferences.
    pub fn options() -> &'static [(Self, &'static str)] {
        static OPTIONS: std::sync::OnceLock<Vec<(ThemePreference, &'static str)>> =
            std::sync::OnceLock::new();
        OPTIONS.get_or_init(|| {
            Self::ALL
                .iter()
                .copied()
                .map(|item| (item, item.title()))
                .collect()
        })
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
            let encoded = serde_json::to_string(preference).expect("serialize preference");
            let decoded: ThemePreference =
                serde_json::from_str(&encoded).expect("deserialize preference");
            assert_eq!(decoded, *preference);
            assert_eq!(
                ThemePreference::from_id(preference.id()),
                Some(*preference),
                "id {} обязан вести обратно",
                preference.id()
            );
        }
        assert_eq!(ThemePreference::from_id(""), None);
        assert_eq!(ThemePreference::from_id("invalid/theme"), None);
        assert_eq!(
            ThemePreference::from_id_or_default("invalid/theme"),
            ThemePreference::System
        );
        let parsed: ThemePreference =
            serde_json::from_str("\"invalid/theme\"").expect("unknown theme falls back");
        assert_eq!(parsed.normalize(), ThemePreference::System);
        assert_eq!(
            ThemePreference::from_id("gray"),
            Some(ThemePreference::Gray)
        );
    }
}

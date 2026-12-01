//! Per-application adjustments on top of the family theme.
//!
//! An application keeps the family surfaces, type scale and density and only
//! names what makes it recognizable: for example, a product accent and a
//! darker window surface.

use gpui_kit::Hsla;

/// Where the brand accent comes from.
///
/// The default follows the Windows personalization highlight so the window
/// looks native. [`AccentSource::Family`] keeps the amber family accent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum AccentSource {
    /// The family accent from the theme document.
    Family,
    /// The system highlight color, when the platform reports one.
    #[default]
    System,
}

/// Where the theme takes its surfaces from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ColorSource {
    /// Use the platform window background and text when the requested mode
    /// matches the system appearance; the family document fills the rest.
    #[default]
    System,
    /// Use the family documents for both modes.
    Family,
}

/// Optional application-specific colors.
#[derive(Clone, Copy, Debug, Default)]
#[non_exhaustive]
pub struct Overrides {
    /// Replaces the family accent and the roles derived from it.
    pub accent: Option<Hsla>,
    /// Chooses whether the accent stays the family one or follows the system.
    pub accent_source: AccentSource,
    /// Chooses whether surfaces follow the system or the family document.
    pub color_source: ColorSource,
    /// Replaces the window surface and derives the surface ladder from it.
    ///
    /// The ladder follows the document's mode: a dark window must stay dark
    /// (lightness at most `0.35`), a light window must stay light (lightness at
    /// least `0.65`). [`crate::ThemeConfig::resolve`] reports a mismatch
    /// instead of producing unreadable text.
    pub background: Option<Hsla>,
    /// Replaces the panel surface without touching the rest of the ladder.
    pub panel: Option<Hsla>,
    /// Replaces the control surface without touching the rest of the ladder.
    pub control: Option<Hsla>,
}

impl Overrides {
    /// Sets the application accent.
    pub fn with_accent(mut self, accent: Hsla) -> Self {
        self.accent = Some(accent);
        self
    }

    /// Follows the system highlight instead of the family accent.
    pub fn with_system_accent(mut self) -> Self {
        self.accent_source = AccentSource::System;
        self
    }

    /// Keeps the family accent. The surfaces still follow the system unless
    /// [`Self::with_family_colors`] is also used.
    pub fn with_family_accent(mut self) -> Self {
        self.accent_source = AccentSource::Family;
        self
    }

    /// Follows the system window colors when the mode matches the system.
    pub fn with_system_colors(mut self) -> Self {
        self.color_source = ColorSource::System;
        self
    }

    /// Keeps the family documents' surfaces in both modes.
    pub fn with_family_colors(mut self) -> Self {
        self.color_source = ColorSource::Family;
        self
    }

    /// Sets the application window surface. The surface must match the mode.
    pub fn with_background(mut self, background: Hsla) -> Self {
        self.background = Some(background);
        self
    }

    /// Sets the panel surface.
    pub fn with_panel(mut self, panel: Hsla) -> Self {
        self.panel = Some(panel);
        self
    }

    /// Sets the control surface.
    pub fn with_control(mut self, control: Hsla) -> Self {
        self.control = Some(control);
        self
    }
}

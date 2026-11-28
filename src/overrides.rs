//! Per-application adjustments on top of the family theme.
//!
//! An application keeps the family surfaces, type scale and density and only
//! names what makes it recognizable. `rustdgc`, for example, keeps the family
//! layout but uses a red accent and a darker window.

use gpui_kit::Hsla;

/// Optional application-specific colors.
#[derive(Clone, Copy, Debug, Default)]
pub struct Overrides {
    /// Replaces the family accent and the roles derived from it.
    pub accent: Option<Hsla>,
    /// Replaces the window surface and derives the surface ladder from it.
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

    /// Sets the application window surface.
    pub fn with_background(mut self, background: Hsla) -> Self {
        self.background = Some(background);
        self
    }
}

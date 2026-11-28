//! The compact desktop scale shared by the family.
//!
//! One text step, one row rhythm, one control size. Applications should take
//! these values instead of restating physical sizes in their views.

use gpui_kit::component::Size;
use gpui_kit::{Rems, Styled, rems};

/// The single text size of the interface: the framework's `text_sm` step.
pub const TEXT_REMS: f32 = 0.875;

/// [`TEXT_REMS`] as a GPUI text token.
pub const TEXT: Rems = rems(TEXT_REMS);

/// One row pitch for lists and tables (the 24 px Explorer rhythm).
pub const ROW_HEIGHT: Rems = rems(1.75);

/// Radius of ordinary controls.
pub const RADIUS_CONTROL: f32 = 4.0;

/// Radius of larger surfaces such as dialogs and popovers.
pub const RADIUS_SURFACE: f32 = 6.0;

/// Desktop restraint: keyboard focus is a tinted border, not an outer glow.
pub const FOCUS_RING: bool = false;

/// Desktop restraint: no decorative shadows on ordinary surfaces.
pub const SHADOW: bool = false;

/// The compact component size used across the family.
pub const CONTROL_SIZE: Size = Size::Small;

/// Applies [`TEXT`] to anything that can carry a text style.
///
/// GPUI Kit components pick their own text steps internally; wrapping them in
/// this token at the call site keeps every visible glyph on the family's single
/// text size.
pub trait TextToken: Styled + Sized {
    /// Renders this element's text at the interface's single text size.
    fn text_body(self) -> Self {
        self.text_size(TEXT)
    }
}

impl<T: Styled> TextToken for T {}

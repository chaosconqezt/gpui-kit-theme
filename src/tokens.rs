//! The compact desktop scale shared by the family.
//!
//! One text step, one row rhythm, one control size. Applications should take
//! these values instead of restating physical sizes in their views.

use gpui_kit::component::Size;
use gpui_kit::{Pixels, Rems, Styled, px, rems};

/// The single text size of the interface: the framework's `text_sm` step.
pub const TEXT_REMS: f32 = 0.875;

/// [`TEXT_REMS`] as a GPUI text token.
pub const TEXT: Rems = rems(TEXT_REMS);

/// One row pitch for lists and tables (the 24 px Explorer rhythm).
pub const ROW_HEIGHT_REMS: f32 = 1.75;

/// [`ROW_HEIGHT_REMS`] as a GPUI length token.
pub const ROW_HEIGHT: Rems = rems(ROW_HEIGHT_REMS);

/// Compact file-panel row pitch used by the family's file managers.
/// `rem_base` is the window rem in logical pixels; the same result must drive
/// both drawing and hit-testing/virtualization.
pub fn panel_row_px(rem_base: f32) -> f32 {
    (ROW_HEIGHT_REMS * rem_base * 0.78).round().max(18.0)
}

/// Denser row pitch for dropdown and context menus.
pub const DROPDOWN_ROW_REMS: f32 = 1.5;

/// [`DROPDOWN_ROW_REMS`] as a GPUI length token.
pub const DROPDOWN_ROW: Rems = rems(DROPDOWN_ROW_REMS);

/// Minimum width of a dropdown or context menu, in logical pixels.
pub const MENU_MIN_WIDTH: f32 = 200.0;

/// Height of a 36 px band: page tabs and action bars. Same rem base as
/// [`ROW_HEIGHT`] (24 px = 1.75 rem), so it grows with the system text scale.
pub const BAND_HEIGHT_REMS: f32 = 2.625;

/// [`BAND_HEIGHT_REMS`] as a GPUI length token.
pub const BAND_HEIGHT: Rems = rems(BAND_HEIGHT_REMS);

/// Height of a pane's title band: 30 px at the [`ROW_HEIGHT`] rem base.
pub const PANE_HEADER_HEIGHT_REMS: f32 = 2.1875;

/// [`PANE_HEADER_HEIGHT_REMS`] as a GPUI length token.
pub const PANE_HEADER_HEIGHT: Rems = rems(PANE_HEADER_HEIGHT_REMS);

/// Underline of the active pane header.
pub const PANE_UNDERLINE: Pixels = px(1.0);

/// Radius of ordinary controls.
pub const RADIUS_CONTROL: f32 = 4.0;

/// Radius of larger surfaces such as dialogs and popovers.
pub const RADIUS_SURFACE: f32 = 6.0;

/// Corner radius of client-decorated windows. Windows 11 DWM rounds a
/// frameless window by this much and clips whatever the app paints square;
/// the theme mirrors it (`window.radius`) so the root frame and the title
/// bar round the same corners the OS clips, and the 1px window border
/// survives the arc.
pub const RADIUS_WINDOW: f32 = 8.0;

/// Height of the family's determinate progress track.
pub const PROGRESS_BAR_HEIGHT: Pixels = px(10.);

/// Width of custom panel and text-window scrollbars, in logical pixels.
pub const SCROLLBAR_WIDTH: f32 = 10.0;

/// Width of the stand's general text actions, following the font scale.
/// Dialog actions use [`DIALOG_BUTTON_WIDTH`] instead.
pub const ACTION_BUTTON_WIDTH: Rems = rems(10.5);

/// Width of a standard dialog action button, in logical pixels.
pub const DIALOG_BUTTON_WIDTH: Pixels = px(112.);

/// Width of an ordinary modal card before it is constrained by its parent.
pub const DIALOG_WIDTH: Pixels = px(480.);

/// Width of a wider modal card, for example a comparison or a key list.
pub const DIALOG_WIDE_WIDTH: Pixels = px(720.);

/// Maximum natural height of a dialog's scrolling body.
pub const DIALOG_BODY_MAX_HEIGHT: Pixels = px(420.);

/// Horizontal inset of the dialog caption, body and action strip.
pub const DIALOG_PAD_X: Pixels = px(6.);

/// Vertical inset of the dialog body and action strip.
pub const DIALOG_PAD_Y: Pixels = px(4.);

/// Vertical rhythm between rows inside a dense desktop dialog body.
pub const DIALOG_GAP: Pixels = px(3.);

/// Space between the window edge and a modal card.
pub const DIALOG_OVERLAY_PAD: Pixels = px(4.);

/// Desktop restraint: keyboard focus is a tinted border, not an outer glow.
pub const FOCUS_RING: bool = false;

/// Desktop restraint: no decorative shadows on ordinary surfaces.
pub const SHADOW: bool = false;

/// The compact component size used across the family.
pub const CONTROL_SIZE: Size = Size::Small;

/// Height of the family's custom window title bar: 2 px below the framework
/// default of 34 px — the family bar is a strip, not a banner.
///
/// `title_bar::title_bar` applies it to the component; the framework's own
/// constant is what it lays its window controls out in, so an application that
/// changes this number checks the caption buttons with it.
pub const TITLE_BAR_HEIGHT: Pixels = px(32.);

/// The common icon-only toolbar control: 2.333 rem, so it follows the body
/// text and the system scale.
///
/// At the family body size of 13 px (Windows 12 px + the 1 px boost) and the
/// 100% scale this is ≈34.7 px; keeping it in rem means the control grows with
/// the text instead of clipping it.
pub const TOOLBAR_CONTROL: Rems = rems(2.333_333_3);

/// The glyph inside [`TOOLBAR_CONTROL`]: 16 px at the same 100% scale.
///
/// The component derives this from the toolbar step; the token exists so a
/// toolbar can pin the glyph without restating physical sizes.
pub const TOOLBAR_ICON: Rems = rems(1.166_666_7);

/// Applies [`TEXT`] to anything that can carry a text style.
///
/// This sets the text size inherited by descendants. A component that pins its
/// own step internally can still override it, so use this where the component
/// leaves the size to the caller.
pub trait TextToken: Styled + Sized {
    /// Renders this element's text at the interface's single text size.
    fn text_body(self) -> Self {
        self.text_size(TEXT)
    }
}

impl<T: Styled> TextToken for T {}

#[cfg(test)]
mod tests {
    use super::{ROW_HEIGHT_REMS, panel_row_px};

    #[test]
    fn file_panel_pitch_is_shared_and_scales_with_rem() {
        assert_eq!(
            panel_row_px(14.0),
            (ROW_HEIGHT_REMS * 14.0 * 0.78).round().max(18.0)
        );
        assert_eq!(panel_row_px(8.0), 18.0);
        assert!(panel_row_px(30.0) > panel_row_px(14.0));
    }
}

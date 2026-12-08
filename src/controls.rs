//! Reusable family controls. Actions, input state and focus remain with their caller.

use gpui_kit::component::button::Button;
use gpui_kit::component::{Icon, Sizable as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Div, ElementId, SharedString, div, px, relative};

use crate::Palette;
use crate::progress_value::bounded_fraction;
use crate::tokens::{
    ACTION_BUTTON_WIDTH, CONTROL_SIZE, DIALOG_BUTTON_WIDTH, PROGRESS_BAR_HEIGHT, RADIUS_CONTROL,
    RADIUS_SURFACE, ROW_HEIGHT, TOOLBAR_CONTROL,
};

/// A family-sized text button without a prescribed width or flex policy.
///
/// This only sets [`CONTROL_SIZE`] and the label. The caller owns width,
/// variants, state, focus and actions; in particular it can retain the native
/// button's layout in a narrow toolbar or form. This does not call the Kit
/// button's separate `compact()` padding option.
pub fn text_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id).with_size(CONTROL_SIZE).label(label)
}

/// A compact text action retaining the checker's scale-dependent width.
///
/// This is for ordinary page actions, not dialog footers. The caller supplies
/// variants, focus and actions; no handler or enabled state is installed.
pub fn action_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    text_button(id, label).w(ACTION_BUTTON_WIDTH)
}

/// A compact, fixed-width text button for dialog actions.
///
/// The caller chooses the variant, enabled state, focus handle and action.
/// Returning the framework button keeps its normal keyboard and accessibility
/// behavior and allows the caller to configure it further.
pub fn dialog_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    text_button(id, label)
        .w(DIALOG_BUTTON_WIDTH)
        .min_w(DIALOG_BUTTON_WIDTH)
        .max_w(DIALOG_BUTTON_WIDTH)
        .flex_none()
        .overflow_hidden()
        .justify_center()
}

/// An icon-only button with the shared toolbar control geometry.
///
/// The caller supplies an accessible name, variant, focus handling and action;
/// an icon by itself is not a sufficient accessible name.
pub fn icon_button(id: impl Into<ElementId>, icon: impl Into<Icon>) -> Button {
    Button::new(id)
        .with_size(CONTROL_SIZE)
        .w(TOOLBAR_CONTROL)
        .min_w(TOOLBAR_CONTROL)
        .max_w(TOOLBAR_CONTROL)
        .h(TOOLBAR_CONTROL)
        .flex_none()
        .overflow_hidden()
        .justify_center()
        .icon(icon.into())
}

/// A non-modal section card with family surface, outline and padding.
///
/// The caller chooses its width, flex behavior, gap, content and actions. This
/// is not a modal dialog and installs no focus or event handling.
pub fn section_card(palette: &Palette) -> Div {
    v_flex()
        .p_3()
        .bg(palette.panel)
        .border_1()
        .border_color(palette.border)
        .rounded(px(RADIUS_SURFACE))
}

/// The visual frame around an application-owned single-line input.
///
/// `focused` and `invalid` are supplied by the owner. Focus takes precedence
/// for the border so it remains visible; an error must also be described in
/// words. This frame does not disable, focus or validate its child. For a Kit
/// `Input`, disable its own appearance, border and focus border before adding
/// it here; the owner retains its `InputState`, subscriptions and actions.
pub fn field_frame(
    palette: &Palette,
    focused: bool,
    invalid: bool,
    content: impl IntoElement,
) -> Div {
    let border = if focused {
        palette.accent
    } else if invalid {
        palette.danger
    } else {
        palette.input
    };
    div()
        .flex()
        .items_center()
        .w_full()
        .min_w_0()
        .min_h(ROW_HEIGHT)
        .px_2()
        .py_0p5()
        .rounded(px(RADIUS_CONTROL))
        .bg(palette.content)
        .border_1()
        .border_color(border)
        .overflow_hidden()
        .whitespace_nowrap()
        .text_color(palette.text)
        .child(content)
}

/// A clipped track for a caller-provided fill with nonstandard geometry.
///
/// The caller owns the fill's size, the track's height and surface, and any
/// accessibility semantics. For ordinary determinate progress, prefer
/// [`progress_bar`], which also bounds the value and applies family colours.
pub fn progress_track(fill: impl IntoElement) -> Div {
    div()
        .w_full()
        .rounded(px(RADIUS_CONTROL))
        .overflow_hidden()
        .child(fill)
}

/// Draws a determinate progress track using a fraction from zero to one.
///
/// Values outside the range are clamped; NaN is treated as zero. The caller
/// owns the operation, its text and actions, and should provide a stable ID,
/// accessible label and numeric progress semantics when the track is meaningful.
pub fn progress_bar(palette: &Palette, fraction: f32) -> Div {
    let fraction = bounded_fraction(fraction);
    progress_track(div().h_full().w(relative(fraction)).bg(palette.accent))
        .h(PROGRESS_BAR_HEIGHT)
        .border_1()
        .border_color(palette.border)
        .bg(palette.content)
}

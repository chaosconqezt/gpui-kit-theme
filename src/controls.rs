//! Reusable family controls. Actions, input state and focus remain with their caller.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{FocusableExt as _, Icon, Selectable as _, Sizable as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Div, ElementId, Entity, SharedString, div, px, relative};

use crate::Palette;
use crate::tokens::{
    ACTION_BUTTON_WIDTH, CONTROL_SIZE, DIALOG_BUTTON_WIDTH, PROGRESS_BAR_HEIGHT, RADIUS_CONTROL,
    RADIUS_SURFACE, TEXT, TOOLBAR_CONTROL,
};

/// A family-sized text button without a prescribed width or flex policy.
///
/// Defaults to the family secondary appearance (1 px `border` outline via
/// `.outline()`, per `family-ui` §3 & §6). Callers promote or quiet it with
/// `.primary()`, `.danger()`, `.ghost()`, etc., which replace the variant.
pub fn text_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id)
        .with_size(CONTROL_SIZE)
        .label(label)
        .outline()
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

/// A compact text control for a title or toolbar band, sized by its label.
///
/// The caller supplies variants, focus and actions. It is the text counterpart
/// of [`icon_button`]: the toolbar height comes from [`TOOLBAR_CONTROL`], and
/// the label never stretches the control's flex share.
pub fn toolbar_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    text_button(id, label).h(TOOLBAR_CONTROL).flex_none()
}

/// An equal-share flex button for a horizontal function-key strip (such as `F1..F10`).
///
/// Uses the quiet `ghost` appearance, centers and clips its label, and expands
/// evenly across the bar without pushing siblings.
pub fn bar_flex_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    text_button(id, label)
        .ghost()
        .flex_1()
        .min_w(px(0.))
        .px_1()
        .overflow_hidden()
        .justify_center()
}

/// An icon-only button with the shared toolbar control geometry.
///
/// The caller supplies an accessible name, variant, focus handling and action;
/// an icon by itself is not a sufficient accessible name.
pub fn icon_button(id: impl Into<ElementId>, icon: impl Into<Icon>) -> Button {
    compact_icon_button(id, icon)
        .w(TOOLBAR_CONTROL)
        .min_w(TOOLBAR_CONTROL)
        .max_w(TOOLBAR_CONTROL)
        .h(TOOLBAR_CONTROL)
        .flex_none()
        .overflow_hidden()
        .justify_center()
}

/// An unfixed-width icon button on [`CONTROL_SIZE`] for inline rows, status
/// strips and collapsible rails where [`TOOLBAR_CONTROL`] would be too tall.
pub fn compact_icon_button(id: impl Into<ElementId>, icon: impl Into<Icon>) -> Button {
    Button::new(id).with_size(CONTROL_SIZE).icon(icon.into())
}

/// A custom-child button on [`CONTROL_SIZE`] (for composite glyphs such as `Aa`).
pub fn custom_button(id: impl Into<ElementId>, content: impl IntoElement) -> Button {
    Button::new(id).with_size(CONTROL_SIZE).child(content)
}

/// Applies the shared toolbar toggle look to any family button (`icon_button`,
/// `toolbar_button`, `custom_button`, `text_button`).
///
/// Inactive toggles sit quietly on `.ghost()`. Active toggles draw a 1 px
/// `border` outline via `.outline()` alongside `.selected(true)` and
/// `.toggled(true)`, matching the family rule that active or secondary controls
/// stand out through a hairline border without introducing a custom fill.
pub fn toggle_look(button: Button, active: bool) -> Button {
    let button = if active {
        button.outline()
    } else {
        button.ghost()
    };
    button.selected(active).toggled(active)
}

/// A single-line `Input` stripped of its built-in chrome for placement inside [`field_frame`].
///
/// Retains the framework's editing, selection and caret mechanics at [`CONTROL_SIZE`]
/// while delegating surface, outline and focus border to [`field_frame`].
pub fn frameless_input(state: &Entity<InputState>) -> Input {
    Input::new(state)
        .with_size(CONTROL_SIZE)
        .appearance(false)
        .bordered(false)
        .focus_bordered(false)
        .focus_ring(false)
        .w_full()
        .h_full()
        .px_0()
        .py_0()
}

/// A 1.5 px rectangular accent caret sized to [`TEXT`] for custom read/filter prompts.
pub fn caret(palette: &Palette) -> Div {
    div().w(px(1.5)).h(TEXT).flex_none().bg(palette.accent)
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
/// words. This frame does not disable, focus or validate its child. Pair with
/// [`frameless_input`] so the inner `Input` does not draw a second outline;
/// the owner retains its `InputState`, subscriptions and actions.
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
        .h_6()
        .px_2()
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

fn bounded_fraction(fraction: f32) -> f32 {
    if fraction.is_nan() {
        0.0
    } else {
        fraction.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::bounded_fraction;

    #[test]
    fn progress_fraction_clamps_extremes_and_nan() {
        assert_eq!(bounded_fraction(-0.4), 0.0);
        assert_eq!(bounded_fraction(0.0), 0.0);
        assert_eq!(bounded_fraction(0.42), 0.42);
        assert_eq!(bounded_fraction(1.0), 1.0);
        assert_eq!(bounded_fraction(9.0), 1.0);
        assert_eq!(bounded_fraction(f32::INFINITY), 1.0);
        assert_eq!(bounded_fraction(f32::NEG_INFINITY), 0.0);
        assert_eq!(bounded_fraction(f32::NAN), 0.0);
    }
}

//! Visual building blocks for a family modal dialog.
//!
//! These functions do not own a dialog's state, focus, keyboard handling or
//! actions. The application supplies the content and the close button, and keeps
//! the scroll handle for the lifetime of the displayed body.

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Div, ElementId, Hsla, Pixels, ScrollHandle, SharedString, Stateful, div, px,
};

use crate::Palette;
use crate::roles::{title_bar_background, title_bar_look};
use crate::tokens::{
    DIALOG_BODY_MAX_HEIGHT, DIALOG_OVERLAY_PAD, DIALOG_PAD_X, DIALOG_PAD_Y, RADIUS_SURFACE,
    TITLE_BAR_HEIGHT, TextToken as _,
};

/// The fixed caption of a modal card. The optional close control, including its
/// action and accessible name, is supplied by the dialog's owner.
pub fn header(
    palette: &Palette,
    active: bool,
    title: impl Into<SharedString>,
    close: Option<AnyElement>,
) -> Div {
    let title: SharedString = title.into();
    let look = title_bar_look(palette, active);
    let fill = if active {
        title_bar_background(&look)
    } else {
        look.background.into()
    };
    h_flex()
        .w_full()
        .h(TITLE_BAR_HEIGHT)
        .flex_shrink_0()
        .px(DIALOG_PAD_X)
        .gap_2()
        .items_center()
        .bg(fill)
        .text_color(look.foreground)
        .border_b_1()
        .border_color(palette.border)
        .child(div().flex_1().min_w_0().truncate().child(title))
        .children(close)
}

/// A centered card's surface. Width is a preferred size and may shrink to its
/// parent; height is bounded by the parent so the body can become scrollable.
/// Add a [`body`] and optionally a [`footer`] as children after the header.
pub fn card(palette: &Palette, width: Pixels, header: impl IntoElement) -> Div {
    v_flex()
        .w(width)
        .max_w_full()
        .min_w_0()
        .max_h_full()
        .min_h_0()
        .flex_shrink_1()
        .overflow_hidden()
        .occlude()
        .bg(palette.panel)
        .border_1()
        .border_color(palette.border)
        .rounded(px(RADIUS_SURFACE))
        .child(header)
}

/// A full-window card surface for a dedicated tool window (where the OS / window
/// title bar already frames the window, so no outer border or rounded corners are added).
pub fn window_card(palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .text_body()
        .size_full()
        .overflow_hidden()
        .bg(palette.panel)
        .occlude()
}

/// Centers a dialog or tool card inside its window layer.
///
/// When `modal` is `true`, the layer paints `overlay`, occludes pointer clicks and
/// stops wheel propagation so underlying panes stay inert. When `fill` is `false`,
/// [`DIALOG_OVERLAY_PAD`] keeps the card off the window edges.
pub fn shell_layer(
    id: impl Into<ElementId>,
    overlay: Hsla,
    modal: bool,
    fill: bool,
    card: impl IntoElement,
) -> Stateful<Div> {
    let mut shell_div = div()
        .id(id)
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center();
    if !fill {
        shell_div = shell_div.p(DIALOG_OVERLAY_PAD);
    }
    if modal {
        shell_div = shell_div.bg(overlay).occlude().on_scroll(|_, _, cx| {
            cx.stop_propagation();
        });
    }
    shell_div.child(card)
}

/// A height-constrained body with a vertical scrollbar and family insets.
///
/// `id` must be unique among visible bodies in a window. The caller retains
/// `scroll` across frames and may reset it when opening a different dialog.
/// Header and footer are siblings of this region, so they do not scroll with it.
pub fn body(
    id: impl Into<ElementId>,
    scroll: &ScrollHandle,
    content: impl IntoElement,
) -> Stateful<Div> {
    let viewport = v_flex()
        .id("family-dialog-body-viewport")
        .w_full()
        .min_h_0()
        .max_h(DIALOG_BODY_MAX_HEIGHT)
        .flex_shrink_1()
        .track_scroll(scroll)
        .overflow_y_scroll()
        .child(
            v_flex()
                .flex_shrink_0()
                .px(DIALOG_PAD_X)
                .py(DIALOG_PAD_Y)
                .child(content),
        );
    v_flex()
        .id(id)
        .relative()
        .w_full()
        .min_h_0()
        .max_h(DIALOG_BODY_MAX_HEIGHT)
        .flex_shrink_1()
        .child(viewport)
        .vertical_scrollbar(scroll)
}

/// The non-scrolling action strip. Button order and actions belong to the caller.
pub fn footer(palette: &Palette) -> Div {
    h_flex()
        .w_full()
        .flex_shrink_0()
        .justify_end()
        .flex_wrap()
        .gap_2()
        .px(DIALOG_PAD_X)
        .py(DIALOG_PAD_Y)
        .bg(palette.chrome)
        .border_t_1()
        .border_color(palette.border)
}

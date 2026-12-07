//! The family title bar: one implementation for every vibe-code application.
//!
//! The bar itself is GPUI Kit's [`gpui_kit::component::TitleBar`], which owns the
//! platform mechanics: Windows drives the caption through `WindowControlArea`,
//! while X11/Wayland (including WSL) arms `start_window_move` from the pointer
//! motion the same way the component's own test window does. The theme owns the
//! look — [`title_bar_look`] colours and the application icon — so a custom bar
//! in an application cannot drift from the family and cannot lose dragging.

use gpui_kit::component::{Icon, IconName, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{FontWeight, Window, div};

use crate::roles::title_bar_look;
use crate::{Palette, TextToken as _};

/// Builds the family title bar. `menu` is the optional left-hand menu row (the
/// main window); `title` is the name from the model. The returned component
/// already draws the window controls and handles dragging on every platform.
pub fn title_bar(
    palette: &Palette,
    window: &Window,
    icon: IconName,
    title: impl Into<String>,
    menu: Option<gpui_kit::AnyElement>,
) -> TitleBar {
    let look = title_bar_look(palette, window.is_window_active());

    let app_icon = div()
        .flex_none()
        .px_1()
        .flex()
        .items_center()
        .child(Icon::new(icon).text_color(look.foreground));

    let title = div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .child(
            div()
                .min_w_0()
                .max_w_full()
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.foreground)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(title.into()),
        );

    let bar = TitleBar::new()
        .bg(look.background)
        .text_color(look.foreground)
        .text_body()
        .child(app_icon);
    match menu {
        Some(menu) => bar.child(menu).child(title),
        None => bar.child(title),
    }
}

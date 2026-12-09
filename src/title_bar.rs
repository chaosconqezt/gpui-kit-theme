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
use gpui_kit::{Background, FontWeight, Window, div};

use crate::roles::{title_bar_background, title_bar_look};
use crate::{Palette, TITLE_BAR_HEIGHT, TextToken as _};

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
    title_bar_with_action(palette, window, icon, title, menu, None)
}

/// Builds the title bar with an optional trailing action placed inside the
/// expanding caption area, immediately before the window controls. Keeping the
/// action inside that area makes it participate in its width calculation.
pub fn title_bar_with_action(
    palette: &Palette,
    window: &Window,
    icon: IconName,
    title: impl Into<String>,
    menu: Option<gpui_kit::AnyElement>,
    action: Option<gpui_kit::AnyElement>,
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
        .overflow_hidden()
        .child(
            div()
                .flex_1()
                .text_center()
                .min_w_0()
                .max_w_full()
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.foreground)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(title.into()),
        )
        .when_some(action, |this, action| {
            this.child(div().flex_none().flex().items_center().px_1().child(action))
        });

    // The active caption is the role with a faint vertical bend (darker at the
    // top edge, the colour at the bottom), the inactive one is the flat `chrome`
    // step: a whole-colour theme projects a flat token, so the fill is ours.
    let fill: Background = if window.is_window_active() {
        title_bar_background(&look)
    } else {
        look.background.into()
    };

    let bar = TitleBar::new()
        .h(TITLE_BAR_HEIGHT)
        .bg(fill)
        // No edge of its own: the window's frame is the operating system's
        // (`DWMWA_BORDER_COLOR`), one pixel along the real window shape. A
        // hairline here would sit on top of it and stop square where it curves.
        //
        // The band below the caption is another matter: the bar closes itself
        // with the shared `border` step, so every window separates its caption
        // from its body in one place, and no application draws that line again.
        .border_b_1()
        .border_color(palette.border)
        .text_color(look.foreground)
        .text_body()
        .child(app_icon);
    match menu {
        Some(menu) => bar.child(menu).child(title),
        None => bar.child(title),
    }
}

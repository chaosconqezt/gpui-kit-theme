//! Shared menu bar, dropdown popup and backdrop layer for family desktop windows.
//!
//! Applications keep their own menu state, shortcuts and command tables, and
//! project each visible row into [`DropdownItem`]. Both main windows and
//! auxiliary windows (`F3`/`F4`, stand previews) render their caption menu strip
//! and floating popups through these primitives so spacing, borders, marks and
//! backdrop occlusion never drift apart.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, Hsla, IntoElement, MouseButton, MouseDownEvent, ScrollEvent,
    SharedString, Window, div, px,
};

use crate::Palette;
use crate::roles::RowLook;
use crate::tokens::{
    DROPDOWN_ROW, DROPDOWN_ROW_REMS, MENU_MIN_WIDTH, RADIUS_SURFACE, ROW_HEIGHT, TITLE_BAR_HEIGHT,
    TextToken as _,
};

/// One visual entry inside a [`dropdown`] popup.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DropdownItem {
    /// Visible label. Leave empty (with `shortcut: None` and `missing: false`) for a separator.
    pub title: SharedString,
    /// Optional right-aligned shortcut label from the application's keymap.
    pub shortcut: Option<SharedString>,
    /// Unimplemented / unavailable entry (`✗`), rendered muted and non-interactive.
    pub missing: bool,
    /// Active checkmark (`✓`), e.g. for the current theme or toggle state.
    pub marked: bool,
    /// Keyboard / hover cursor highlight on this entry.
    pub selected: bool,
    /// Application item index for hover and click callbacks (`None` for separators and stubs).
    pub item: Option<usize>,
}

impl DropdownItem {
    /// Creates an interactive or passive menu entry.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// Creates a horizontal 1 px separator line.
    pub fn separator() -> Self {
        Self::default()
    }

    /// Sets the right-aligned shortcut label.
    pub fn shortcut(mut self, shortcut: Option<impl Into<SharedString>>) -> Self {
        self.shortcut = shortcut.map(Into::into);
        self
    }

    /// Marks the entry as unimplemented (`✗`).
    pub fn missing(mut self, missing: bool) -> Self {
        self.missing = missing;
        self
    }

    /// Marks the entry as checked (`✓`).
    pub fn marked(mut self, marked: bool) -> Self {
        self.marked = marked;
        self
    }

    /// Highlights the entry under the menu cursor.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Attaches the caller's interactive item index.
    pub fn item(mut self, item: Option<usize>) -> Self {
        self.item = item;
        self
    }

    /// Whether this item renders as a horizontal rule rather than a text row.
    pub fn is_separator(&self) -> bool {
        self.title.is_empty() && self.shortcut.is_none() && !self.missing
    }
}

/// Height of one dropdown row in pixels at the given `rem_base`.
pub fn dropdown_row_px(rem_base: f32) -> f32 {
    DROPDOWN_ROW_REMS * rem_base
}

/// Height of a single [`DropdownItem`]: 5 px for a separator, `row_height` otherwise.
pub fn item_height(item: &DropdownItem, row_height: f32) -> f32 {
    if item.is_separator() { 5.0 } else { row_height }
}

/// Total outer height of a [`dropdown`] popup for `items` at `row_height`.
pub fn dropdown_height(items: &[DropdownItem], row_height: f32) -> f32 {
    let mut height = 6.0; // vertical padding + bottom border
    for item in items {
        height += item_height(item, row_height);
    }
    height
}

/// Horizontal menu section strip.
///
/// When `in_title_bar` is `true`, sections flow consecutively from the left at
/// [`TITLE_BAR_HEIGHT`] (leaving the right side of the caption to window controls).
/// Otherwise the strip paints its own [`ROW_HEIGHT`] band on `palette.chrome` and
/// pushes sections listed in `right_sections` to the far right after a flex spacer.
///
/// Prepaint records the window `x` origin of each section in `section_x` so the
/// caller can anchor the open dropdown directly beneath its label.
#[allow(clippy::too_many_arguments)]
pub fn menu_bar<V: 'static>(
    sections: &[(&'static str, &'static str)],
    right_sections: &[&str],
    open: Option<usize>,
    in_title_bar: bool,
    text: Hsla,
    palette: &Palette,
    section_x: Rc<RefCell<Vec<(usize, f32)>>>,
    cx: &mut Context<V>,
    on_click: impl Fn(&mut V, usize, f32, &mut Context<V>) + 'static,
    on_hover: impl Fn(&mut V, usize, &mut Context<V>) + 'static,
) -> Div {
    let accent = palette.accent;
    let chrome = palette.chrome;
    let border = palette.border;
    let on_click = Rc::new(on_click);
    let on_hover = Rc::new(on_hover);
    let tab = |index: usize, title: &'static str, cx: &mut Context<V>| -> AnyElement {
        let active = open == Some(index);
        let click = Rc::clone(&on_click);
        let hover = Rc::clone(&on_hover);
        div()
            .id(format!("menu-section-{index}"))
            .flex()
            .items_center()
            .when(in_title_bar, |this| this.px(px(3.)))
            .when(!in_title_bar, |this| this.px_1p5())
            .py_0p5()
            .text_color(if active { accent } else { text })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this: &mut V, event: &MouseDownEvent, window, cx| {
                    // Prevent the surrounding `TitleBar` from starting a window drag.
                    window.prevent_default();
                    click(this, index, f32::from(event.position.x).max(0.0), cx);
                }),
            )
            .on_hover(cx.listener(move |this: &mut V, hovered: &bool, _w, cx| {
                if *hovered {
                    hover(this, index, cx);
                }
            }))
            .child(title)
            .into_any_element()
    };

    let mut children: Vec<AnyElement> = Vec::new();
    let mut order: Vec<Option<usize>> = Vec::new();
    if in_title_bar {
        for (index, (_id, title)) in sections.iter().enumerate() {
            children.push(tab(index, title, cx));
            order.push(Some(index));
        }
    } else {
        for (index, (id, title)) in sections.iter().enumerate() {
            if !right_sections.contains(id) {
                children.push(tab(index, title, cx));
                order.push(Some(index));
            }
        }
        children.push(div().flex_1().into_any_element());
        order.push(None);
        for (index, (id, title)) in sections.iter().enumerate() {
            if right_sections.contains(id) {
                children.push(tab(index, title, cx));
                order.push(Some(index));
            }
        }
    }

    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1p5()
        .px_1()
        .text_body()
        .when(!in_title_bar, |this| {
            this.h(ROW_HEIGHT)
                .bg(chrome)
                .border_b_1()
                .border_color(border)
        })
        .when(in_title_bar, |this| this.h(TITLE_BAR_HEIGHT).gap(px(3.)))
        .on_children_prepainted(move |bounds, _window, _cx| {
            let mut xs = section_x.borrow_mut();
            xs.clear();
            for (slot, bounds) in order.iter().zip(bounds.iter()) {
                if let Some(index) = slot {
                    xs.push((*index, f32::from(bounds.origin.x)));
                }
            }
        })
        .children(children)
}

/// Caption strip for applications that retain framework `PopupMenu` entities.
///
/// The owner supplies the individual trigger/anchored popup pairs so native
/// focus, keyboard navigation and arbitrarily nested submenus are preserved.
/// This complements [`menu_bar`], whose callbacks drive family dropdowns.
pub fn popup_menu_bar(items: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .h(TITLE_BAR_HEIGHT)
        .flex_none()
        .gap_1p5()
        .px_1()
        .text_body()
        .children(items)
}

/// A caption trigger for a framework-owned popup menu.
pub fn popup_menu_trigger(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<SharedString>,
) -> gpui_kit::component::button::Button {
    use gpui_kit::component::button::ButtonVariants as _;
    crate::controls::toolbar_button(id, label).ghost()
}

type CloseCallback<V> = Rc<dyn Fn(&mut V, &mut Context<V>)>;

/// Occluding backdrop above and below the menu strip that dismisses an open menu
/// on outside left/right click and absorbs scroll wheel events while leaving the
/// menu bar band (`bar_top .. bar_top + bar_height`) interactive.
pub fn dropdown_layer<V: 'static>(
    bar_top: f32,
    bar_height: f32,
    content: impl IntoElement,
    cx: &mut Context<V>,
    on_close: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> Div {
    let on_close: CloseCallback<V> = Rc::new(on_close);
    let backdrop = |id: &'static str, cx: &mut Context<V>| {
        let on_close_left = Rc::clone(&on_close);
        let on_close_right = Rc::clone(&on_close);
        div()
            .id(id)
            .absolute()
            .left(px(0.))
            .right(px(0.))
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this: &mut V, _: &MouseDownEvent, _window, cx| {
                    on_close_left(this, cx);
                    cx.stop_propagation();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this: &mut V, _: &MouseDownEvent, _window, cx| {
                    on_close_right(this, cx);
                    cx.stop_propagation();
                }),
            )
            .on_scroll(cx.listener(|_this: &mut V, _: &ScrollEvent, _window, cx| {
                cx.stop_propagation();
            }))
    };
    div()
        .absolute()
        .inset_0()
        .when(bar_top > 0.0, |this| {
            this.child(backdrop("menu-backdrop-top", cx).top(px(0.)).h(px(bar_top)))
        })
        .child(
            backdrop("menu-backdrop", cx)
                .top(px(bar_top + bar_height))
                .bottom(px(0.)),
        )
        .child(content)
}

/// Floating dropdown menu surface anchored at `(anchor, top)`.
///
/// Uses [`MENU_MIN_WIDTH`] unless an explicit `width` is supplied, and renders
/// rows on [`DROPDOWN_ROW`] with `palette.panel` surface and `palette.border` frame.
#[allow(clippy::too_many_arguments)]
pub fn dropdown<V: 'static>(
    items: Vec<DropdownItem>,
    anchor: f32,
    top: f32,
    palette: &Palette,
    width: Option<f32>,
    cx: &mut Context<V>,
    on_hover: impl Fn(&mut V, usize, &mut Context<V>) + 'static,
    on_run: impl Fn(&mut V, usize, &mut Window, &mut Context<V>) + 'static,
) -> Div {
    let palette = *palette;
    let on_hover = Rc::new(on_hover);
    let on_run = Rc::new(on_run);
    let has_missing = items.iter().any(|item| item.missing);
    let has_marked = items.iter().any(|item| item.marked);
    let mut menu_div = div()
        .absolute()
        .top(px(top))
        .left(px(anchor))
        .text_body()
        .p_0p5()
        .flex()
        .flex_col()
        .rounded_b(px(RADIUS_SURFACE))
        .bg(palette.panel)
        .occlude()
        .border_l_1()
        .border_r_1()
        .border_b_1()
        .border_color(palette.border)
        .children(
            items
                .into_iter()
                .enumerate()
                .map(move |(row_index, entry)| {
                    if entry.is_separator() {
                        return div()
                            .my_0p5()
                            .mx_1()
                            .h(px(1.))
                            .bg(palette.border)
                            .into_any_element();
                    }
                    let look = RowLook {
                        cursor: entry.selected,
                        active: true,
                        ..Default::default()
                    };
                    let row_fg = crate::list::row_foreground(look, &palette);
                    let text_color = if entry.missing {
                        palette.text_muted
                    } else {
                        row_fg
                    };
                    let key_color = row_fg;
                    let mut row = div()
                        .id(format!("menu-row-{row_index}"))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .px_1()
                        .h(DROPDOWN_ROW)
                        .w_full()
                        .text_color(text_color)
                        .children((has_missing || has_marked).then(|| {
                            div()
                                .w(px(14.))
                                .flex_shrink_0()
                                .text_color(if entry.marked && !entry.missing {
                                    palette.accent
                                } else {
                                    palette.mark.opacity(0.9)
                                })
                                .child(if entry.missing {
                                    "✗"
                                } else if entry.marked {
                                    "✓"
                                } else {
                                    ""
                                })
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(entry.title),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .text_color(key_color)
                                .child(entry.shortcut.unwrap_or_default()),
                        );
                    if entry.selected {
                        row = row.bg(crate::list::row_background(look, &palette));
                    }
                    let Some(item) = entry.item else {
                        return row.into_any_element();
                    };
                    let hover = Rc::clone(&on_hover);
                    let run = Rc::clone(&on_run);
                    row.on_hover(
                        cx.listener(move |this: &mut V, hovered: &bool, _window, cx| {
                            if *hovered {
                                hover(this, item, cx);
                            }
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this: &mut V, _: &MouseDownEvent, window, cx| {
                            run(this, item, window, cx);
                        }),
                    )
                    .into_any_element()
                }),
        );
    match width {
        Some(w) => menu_div = menu_div.w(px(w)),
        None => menu_div = menu_div.min_w(px(MENU_MIN_WIDTH)),
    }
    menu_div
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropdown_geometry_separates_rules_from_items() {
        let row_px = dropdown_row_px(16.0);
        assert_eq!(row_px, 24.0);
        let items = vec![
            DropdownItem::new("Открыть").item(Some(0)),
            DropdownItem::separator(),
            DropdownItem::new("Закрыть")
                .shortcut(Some("Esc"))
                .item(Some(1)),
        ];
        assert!(!items[0].is_separator());
        assert!(items[1].is_separator());
        assert_eq!(dropdown_height(&items, row_px), 6.0 + 24.0 + 5.0 + 24.0);
    }
}

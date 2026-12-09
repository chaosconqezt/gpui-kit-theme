//! F3/F4 mock windows. Their document and operations use the same in-memory model.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{Disableable as _, IconName, Sizable as _, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, Context, DismissEvent, Entity, FocusHandle, Focusable as _, Keystroke,
    MouseButton, ScrollHandle, Subscription, Window, WindowBounds, WindowOptions, anchored,
    deferred, div, px, size,
};
use gpui_kit_theme::{
    Palette, TextToken as _, active_palette, controls, dialog, roles,
    tokens::{DIALOG_WIDTH, RADIUS_CONTROL, ROW_HEIGHT, TOOLBAR_CONTROL},
    window as family_window,
};

use super::Checker;
use super::mock::NodeId;

gpui_kit::actions!(
    tn_mock_text,
    [TextSave, TextReload, TextClose, TextSelectAll, TextReading]
);

/// Capture the parent before deferring: open_window may immediately render and
/// must not be called while the Checker entity is being updated.
#[derive(Clone, Copy)]
struct ParentGeometry {
    bounds: Bounds<gpui_kit::Pixels>,
    display: Option<gpui_kit::DisplayId>,
}

pub(super) fn schedule_open(
    id: NodeId,
    editable: bool,
    initial: String,
    revision: u64,
    window: &Window,
    cx: &mut Context<Checker>,
) {
    let parent = ParentGeometry {
        bounds: window.bounds(),
        display: window.display(cx).map(|display| display.id()),
    };
    let checker = cx.entity();
    cx.defer(move |cx| {
        let parent_checker = checker.clone();
        let options = options(parent, editable, cx);
        let opened = gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| {
                TextWindow::new(parent_checker, id, editable, initial, revision, window, cx)
            })
        });
        if let Err(error) = opened {
            checker.update(cx, |this, cx| {
                this.sim.model.status = format!("Окно макета не открылось: {error}");
                cx.notify();
            });
        }
    });
}

fn options(parent: ParentGeometry, editable: bool, cx: &mut App) -> WindowOptions {
    let minimum = size(px(560.), px(360.));
    let maximum = size(px(960.), px(680.));
    let placement =
        family_window::child_placement(parent.bounds, parent.display, minimum, maximum, px(32.));
    let (bounds, min_size, display_id) = if let Some(placement) = placement {
        (placement.bounds, placement.min_size, placement.display_id)
    } else {
        // Parent geometry may be unavailable during platform startup. Keep the
        // existing display-centered fallback and its original size limits.
        (
            Bounds::centered(parent.display, maximum, cx),
            minimum,
            parent.display,
        )
    };
    let mut titlebar = TitleBar::title_bar_options();
    titlebar.title = Some(if editable {
        "Total Navigator — правка (макет)".into()
    } else {
        "Total Navigator — просмотр (макет)".into()
    });
    WindowOptions {
        titlebar: Some(titlebar),
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(min_size),
        display_id,
        ..TitleBar::window_options()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    Close,
    Reload,
}

struct TextWindow {
    checker: Entity<Checker>,
    id: NodeId,
    editable: bool,
    text: Entity<TextareaState>,
    saved: Rc<RefCell<String>>,
    revision: u64,
    focus: FocusHandle,
    initial_focus_done: bool,
    button_focus: [FocusHandle; 3],
    dialog_scroll: ScrollHandle,
    pending: Option<Pending>,
    close_blocked: Rc<Cell<bool>>,
    close_allowed: Rc<Cell<bool>>,
    error: Option<String>,
    reading: bool,
    title: String,
    open_menu: Option<usize>,
    menu_popup: Option<Entity<PopupMenu>>,
    menu_dismiss: Option<Subscription>,
    _text_changes: Subscription,
    _checker_changes: Subscription,
    _activation: Subscription,
    _keys: Subscription,
}

impl TextWindow {
    fn new(
        checker: Entity<Checker>,
        id: NodeId,
        editable: bool,
        initial: String,
        revision: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = cx.new(|cx| {
            let mut state = TextareaState::new(window, cx);
            state.set_rows(16, cx);
            state
        });
        text.update(cx, |text, cx| text.set_value(initial.clone(), window, cx));
        let saved = Rc::new(RefCell::new(initial));
        let close_blocked = Rc::new(Cell::new(false));
        let close_allowed = Rc::new(Cell::new(false));
        let text_changes = cx.subscribe(&text, |_: &mut Self, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let checker_changes = cx.observe(&checker, |_, _, cx| cx.notify());
        let activation = cx.observe_window_activation(window, |_, _, cx| cx.notify());
        let focus = cx.focus_handle();
        text.read(cx).focus_handle(cx).focus(window, cx);

        let weak = cx.weak_entity();
        let focus_for_keys = focus.clone();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if !focus_for_keys.contains_focused(window, cx) {
                return;
            }
            let handled = weak
                .update(cx, |this: &mut Self, cx| {
                    this.key(&event.keystroke, window, cx)
                })
                .unwrap_or(false);
            if handled {
                cx.stop_propagation();
            }
        });

        // Native close has the same guard as Esc and the themed caption button.
        // Ask on the next effect, outside the platform's close callback.
        let closing_text = text.clone();
        let closing_saved = saved.clone();
        let closing_blocked = close_blocked.clone();
        let closing_allowed = close_allowed.clone();
        let closing_window = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            // An explicit Save/Discard answer must be able to close even if
            // the platform invokes its guard from remove_window as well.
            if closing_allowed.get() {
                return true;
            }
            if closing_blocked.get() {
                return false;
            }
            let dirty = editable
                && closing_text.read(cx).value().as_str() != closing_saved.borrow().as_str();
            if dirty {
                // Block repeated native close events even before the deferred
                // question has entered the render tree.
                closing_blocked.set(true);
                let closing_window = closing_window.clone();
                window.defer(cx, move |window, cx| {
                    let _ = closing_window.update(cx, |this: &mut Self, cx| {
                        if this.pending.is_none() {
                            this.ask(Pending::Close, window, cx);
                        }
                    });
                });
                false
            } else {
                true
            }
        });

        Self {
            checker,
            id,
            editable,
            text,
            saved,
            revision,
            focus,
            initial_focus_done: false,
            button_focus: std::array::from_fn(|_| cx.focus_handle()),
            dialog_scroll: ScrollHandle::new(),
            pending: None,
            close_blocked,
            close_allowed,
            error: None,
            reading: false,
            title: String::new(),
            open_menu: None,
            menu_popup: None,
            menu_dismiss: None,
            _text_changes: text_changes,
            _checker_changes: checker_changes,
            _activation: activation,
            _keys: keys,
        }
    }

    fn dirty(&self, cx: &App) -> bool {
        self.editable && self.text.read(cx).value().as_str() != self.saved.borrow().as_str()
    }

    fn key(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let modifiers = key.modifiers;
        if modifiers.platform {
            return false;
        }
        let key = super::keys::normalize_key(&key.key);
        let plain = !modifiers.control && !modifiers.alt && !modifiers.shift;
        if self.pending.is_some() {
            if key == "escape" && plain {
                self.cancel_pending(window, cx);
                return true;
            }
            if key == "tab" && !modifiers.control && !modifiers.alt {
                self.focus_next(modifiers.shift, window, cx);
                return true;
            }
            let button_has_focus = self
                .button_focus
                .iter()
                .any(|focus| focus.is_focused(window));
            if plain && key == "enter" && !button_has_focus {
                // A native close can open the question before its focus is set.
                self.cancel_pending(window, cx);
                return true;
            }
            // The field underneath a confirmation must not receive edits.
            return !(button_has_focus && plain && (key == "enter" || key == "space"));
        }
        if self.open_menu.is_some() {
            return false;
        }
        if key == "escape" && plain {
            self.request_close(window, cx);
        } else if key == "f11" && plain {
            self.reading = !self.reading;
            cx.notify();
        } else if self.editable
            && ((key == "f2" && plain)
                || (key == "s" && modifiers.control && !modifiers.alt && !modifiers.shift))
        {
            self.save(cx);
        } else if key == "f5" && plain {
            self.request_reload(window, cx);
        } else {
            return false;
        }
        true
    }

    fn focus_next(&self, backwards: bool, window: &mut Window, cx: &mut Context<Self>) {
        let order: &[usize] = match self.pending {
            Some(Pending::Close) => &[0, 1, 2],
            Some(Pending::Reload) => &[0, 2],
            None => return,
        };
        let current = order
            .iter()
            .position(|index| self.button_focus[*index].is_focused(window));
        let next = match (current, backwards) {
            (Some(0), true) | (None, true) => order.len() - 1,
            (Some(index), true) => index - 1,
            (Some(index), false) => (index + 1) % order.len(),
            (None, false) => 0,
        };
        self.button_focus[order[next]].focus(window, cx);
    }

    fn ask(&mut self, action: Pending, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menu(cx);
        self.dialog_scroll = ScrollHandle::new();
        self.pending = Some(action);
        self.close_blocked.set(true);
        self.error = None;
        self.button_focus[2].focus(window, cx);
        cx.notify();
    }

    fn cancel_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pending = None;
        self.close_blocked.set(false);
        self.error = None;
        self.text.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn close_now(&mut self, window: &mut Window) {
        self.close_allowed.set(true);
        window.remove_window();
    }

    fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        if self.dirty(cx) {
            self.ask(Pending::Close, window, cx);
        } else {
            self.close_now(window);
        }
    }

    fn request_reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        if self.dirty(cx) {
            self.ask(Pending::Reload, window, cx);
        } else {
            self.reload(window, cx);
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.editable || !self.dirty(cx) {
            return true;
        }
        let value = self.text.read(cx).value().to_string();
        let id = self.id;
        let revision = self.revision;
        let result = self.checker.update(cx, |checker, cx| {
            let result = checker
                .sim
                .model
                .save_if_revision(id, revision, value.clone());
            cx.notify();
            result
        });
        match result {
            Ok(revision) => {
                self.revision = revision;
                *self.saved.borrow_mut() = value;
                self.error = None;
                cx.notify();
                true
            }
            Err(error) => {
                self.error = Some(error);
                cx.notify();
                false
            }
        }
    }

    fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self
            .checker
            .read(cx)
            .sim
            .model
            .node(self.id)
            .and_then(|node| node.text().map(|text| (text.to_string(), node.modified)));
        let Some((value, revision)) = value else {
            self.error = Some("Файл больше не существует".into());
            cx.notify();
            return;
        };
        self.text.update(cx, |text, cx| {
            text.set_value(value.clone(), window, cx);
            text.focus_handle(cx).focus(window, cx);
        });
        *self.saved.borrow_mut() = value;
        self.revision = revision;
        self.pending = None;
        self.close_blocked.set(false);
        self.error = None;
        cx.notify();
    }

    fn select_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let len = self.text.read(cx).value().len();
        self.text.update(cx, |text, cx| {
            text.set_selected_range(0..len, cx);
            text.focus_handle(cx).focus(window, cx);
        });
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.open_menu = None;
        self.menu_popup = None;
        self.menu_dismiss = None;
        cx.notify();
    }

    fn open_menu_at(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let editable = self.editable;
        let reading = self.reading;
        // Return to the text field after dismissal; its action path also
        // contains the window root that handles the menu commands.
        let action_focus = self.text.read(cx).focus_handle(cx);
        let popup = PopupMenu::build(window, cx, move |menu, _, _| {
            let menu = menu.action_context(action_focus);
            match index {
                0 if editable => menu
                    .menu("Сохранить  F2", Box::new(TextSave))
                    .menu("Перечитать  F5", Box::new(TextReload))
                    .separator()
                    .menu("Закрыть окно  Esc", Box::new(TextClose)),
                0 => menu
                    .menu("Перечитать  F5", Box::new(TextReload))
                    .separator()
                    .menu("Закрыть окно  Esc", Box::new(TextClose)),
                1 => menu.menu("Выделить всё  Ctrl+A", Box::new(TextSelectAll)),
                _ => menu.menu_with_check("Режим чтения  F11", reading, Box::new(TextReading)),
            }
        });
        popup.read(cx).focus_handle(cx).focus(window, cx);
        let popup_id = popup.entity_id();
        let dismissal = cx.subscribe(&popup, move |this, _, _: &DismissEvent, cx| {
            if this
                .menu_popup
                .as_ref()
                .is_some_and(|popup| popup.entity_id() == popup_id)
            {
                this.open_menu = None;
                this.menu_popup = None;
                this.menu_dismiss = None;
                cx.notify();
            }
        });
        self.open_menu = Some(index);
        self.menu_popup = Some(popup);
        self.menu_dismiss = Some(dismissal);
        cx.notify();
    }

    fn menu_row(&self, palette: &Palette, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let look = roles::title_bar_look(palette, window.is_window_active());
        let hover = look.foreground.opacity(0.08);
        let active = look.foreground.opacity(0.14);
        let mut row = h_flex().flex_none().items_center().gap_0p5();
        for (index, label) in ["Файл", "Правка", "Вид"].into_iter().enumerate() {
            let is_open = self.open_menu == Some(index);
            let mut item = div()
                .id(("mock-text-menu", index))
                .relative()
                .h(ROW_HEIGHT)
                .px_2()
                .flex()
                .items_center()
                .rounded(px(RADIUS_CONTROL))
                .text_color(look.foreground)
                .hover(move |style| style.bg(if is_open { active } else { hover }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        if this.open_menu == Some(index) {
                            this.close_menu(cx);
                        } else {
                            this.open_menu_at(index, window, cx);
                        }
                    }),
                )
                .child(label);
            if is_open {
                item = item.bg(active);
                if let Some(popup) = self.menu_popup.as_ref() {
                    item = item.child(
                        div().absolute().left_0().top_full().child(
                            anchored().snap_to_window_with_margin(px(8.)).child(
                                deferred(div().occlude().pt(px(2.)).child(popup.clone()))
                                    .with_priority(1),
                            ),
                        ),
                    );
                }
            }
            row = row.child(item);
        }
        row.into_any_element()
    }

    fn confirmation_button(&self, id: &'static str, label: &'static str, slot: usize) -> Button {
        controls::dialog_button(id, label)
            .track_focus(&self.button_focus[slot])
            .outline()
    }

    fn confirmation(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let pending = self.pending?;
        let (title, prompt) = {
            let checker = self.checker.read(cx);
            let name = checker.sim.model.path(self.id);
            match pending {
                Pending::Close => ("Сохранить изменения?", format!("Файл изменён: {name}")),
                Pending::Reload => (
                    "Перечитать из памяти?",
                    format!("Несохранённые изменения пропадут: {name}"),
                ),
            }
        };
        let mut footer = dialog::footer(palette);
        let primary = self
            .confirmation_button(
                "text-confirm-primary",
                if pending == Pending::Close {
                    "Сохранить"
                } else {
                    "Перечитать"
                },
                0,
            )
            .primary()
            .on_click(cx.listener(move |this, _, window, cx| match pending {
                Pending::Close => {
                    if this.save(cx) {
                        this.pending = None;
                        this.close_blocked.set(false);
                        this.close_now(window);
                    }
                }
                Pending::Reload => this.reload(window, cx),
            }));
        footer = footer.child(primary);
        if pending == Pending::Close {
            footer = footer.child(
                self.confirmation_button("text-confirm-discard", "Не сохранять", 1)
                    .danger()
                    .on_click(cx.listener(|this, _, window, _| {
                        this.pending = None;
                        this.close_blocked.set(false);
                        this.close_now(window);
                    })),
            );
        }
        footer = footer.child(
            self.confirmation_button("text-confirm-cancel", "Отмена", 2)
                .on_click(cx.listener(|this, _, window, cx| this.cancel_pending(window, cx))),
        );
        let mut body = v_flex().gap_1().child(prompt);
        if let Some(error) = &self.error {
            body = body.child(div().text_color(palette.danger).child(error.clone()));
        }
        let close = controls::icon_button("text-confirm-close", IconName::Close)
            .ghost()
            .accessibility_label("Закрыть")
            .tooltip("Закрыть (Esc)")
            .on_click(cx.listener(|this, _, window, cx| {
                this.cancel_pending(window, cx);
            }))
            .into_any_element();
        let header = dialog::header(palette, window.is_window_active(), title, Some(close));
        let card = dialog::card(palette, DIALOG_WIDTH, header)
            .child(dialog::body("text-confirm-body", &self.dialog_scroll, body))
            .child(footer);
        Some(
            dialog::shell_layer("text-confirm-layer", cx.theme().overlay, true, false, card)
                .into_any_element(),
        )
    }
}

impl Render for TextWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.initial_focus_done && self.pending.is_none() && self.open_menu.is_none() {
            let focus = self.text.read(cx).focus_handle(cx);
            focus.focus(window, cx);
            self.initial_focus_done = focus.is_focused(window);
        }
        let palette = active_palette(cx);
        let (name, size, virtual_size, missing, changed_elsewhere) = {
            let checker = self.checker.read(cx);
            let node = checker.sim.model.node(self.id);
            (
                node.map_or_else(
                    || "(файл отсутствует)".to_string(),
                    |node| node.name.clone(),
                ),
                checker.sim.model.size(self.id),
                node.is_some_and(|node| node.virtual_size.is_some()),
                node.is_none(),
                node.is_some_and(|node| node.modified != self.revision),
            )
        };
        let value = self.text.read(cx).value().to_string();
        // A final newline leaves an additional empty editor line.
        let lines = value.bytes().filter(|byte| *byte == b'\n').count() + 1;
        let dirty = self.dirty(cx);
        let displayed_size = if virtual_size && !changed_elsewhere && !dirty {
            size
        } else {
            value.len() as u64
        };
        let title = format!(
            "{name}{} — Total Navigator — {} (макет)",
            if dirty { " *" } else { "" },
            if self.editable {
                "правка"
            } else {
                "просмотр"
            }
        );
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        let menu = (!self.reading).then(|| self.menu_row(&palette, window, cx));
        let close = cx.weak_entity();
        let titlebar = gpui_kit_theme::title_bar::title_bar(
            &palette,
            window,
            IconName::File,
            format!("{name}{}", if dirty { " *" } else { "" }),
            menu,
        )
        .on_close_window(move |_, window, cx| {
            let _ = close.update(cx, |this: &mut Self, cx| this.request_close(window, cx));
        });
        let mut header = h_flex()
            .w_full()
            .min_h(TOOLBAR_CONTROL)
            .px_2()
            .gap_1()
            .items_center()
            .flex_wrap()
            .bg(palette.chrome)
            .border_b_1()
            .border_color(palette.border)
            .child(
                controls::toggle_look(
                    controls::toolbar_button(
                        "text-reading",
                        if self.reading {
                            "Выйти (F11)"
                        } else {
                            "Читать (F11)"
                        },
                    ),
                    self.reading,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.reading = !this.reading;
                    this.text.read(cx).focus_handle(cx).focus(window, cx);
                    cx.notify();
                })),
            );
        if !self.reading {
            if self.editable {
                header = header.child(
                    controls::toolbar_button("text-save", "Сохранить (F2)")
                        .ghost()
                        .disabled(!dirty)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.save(cx);
                            this.text.read(cx).focus_handle(cx).focus(window, cx);
                        })),
                );
            }
            header = header.child(
                controls::toolbar_button("text-reload", "Перечитать (F5)")
                    .ghost()
                    .on_click(cx.listener(|this, _, window, cx| this.request_reload(window, cx))),
            );
        }
        let mut body = v_flex().flex_1().min_h_0().bg(palette.content);
        if missing {
            body = body.child(div().px_2().py_1().text_color(palette.warning).child(
                "Файл больше не существует в макете. Буфер можно просмотреть, но не сохранить.",
            ));
        } else {
            if changed_elsewhere {
                body = body.child(div().px_2().py_1().text_color(palette.warning).child(
                    "Файл изменён в другом окне или операции. Перечитайте перед сохранением.",
                ));
            }
            if virtual_size {
                body = body.child(div().px_2().py_1().text_color(palette.text_muted).child(
                    "Текст — образец большого виртуального файла, а не содержимое размером 2 ГиБ.",
                ));
            }
        }
        if self.pending.is_none() {
            if let Some(error) = &self.error {
                body = body.child(
                    div()
                        .px_2()
                        .py_1()
                        .text_color(palette.danger)
                        .child(error.clone()),
                );
            }
        }
        let text_focus = self.text.read(cx).focus_handle(cx);
        body = body.child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    // Keep the root's tracked focus from stealing the caret on click.
                    window.prevent_default();
                    text_focus.focus(window, cx);
                })
                .child(
                    Textarea::new(&self.text)
                        .small()
                        .w_full()
                        .h_full()
                        .readonly(!self.editable),
                ),
        );
        let footer = h_flex()
            .w_full()
            .min_h(ROW_HEIGHT)
            .px_2()
            .gap_3()
            .items_center()
            .bg(palette.chrome)
            .border_t_1()
            .border_color(palette.border)
            .text_color(palette.text_muted)
            .child(div().flex_1().min_w_0().truncate().child(format!(
                "{lines} строк · {} · UTF-8 · LF · {}{}",
                super::tn_view::format_bytes(displayed_size),
                if self.editable {
                    "правка"
                } else {
                    "только чтение"
                },
                if dirty { " · изменён" } else { "" },
            )))
            .child("100 %");
        let modal = self.confirmation(&palette, window, cx);
        let radii = gpui_kit::component::window_corner_radii(window, cx);
        v_flex()
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .overflow_hidden()
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .bg(palette.content)
            .text_color(palette.text)
            .text_body()
            .on_action(cx.listener(|this, _: &TextSave, window, cx| {
                this.close_menu(cx);
                this.save(cx);
                this.text.read(cx).focus_handle(cx).focus(window, cx);
            }))
            .on_action(cx.listener(|this, _: &TextReload, window, cx| {
                this.close_menu(cx);
                this.request_reload(window, cx);
            }))
            .on_action(cx.listener(|this, _: &TextClose, window, cx| {
                this.close_menu(cx);
                this.request_close(window, cx);
            }))
            .on_action(cx.listener(|this, _: &TextSelectAll, window, cx| {
                this.close_menu(cx);
                this.select_all(window, cx);
            }))
            .on_action(cx.listener(|this, _: &TextReading, window, cx| {
                this.close_menu(cx);
                this.reading = !this.reading;
                this.text.read(cx).focus_handle(cx).focus(window, cx);
                cx.notify();
            }))
            .child(titlebar)
            .child(header)
            .child(body)
            .child(footer)
            .children(modal)
    }
}

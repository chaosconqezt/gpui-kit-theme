//! Interactive first page of the theme checker. All file data lives in `mock`.

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::theme::ActiveTheme as _;
use gpui_kit::component::{
    Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Entity, FocusHandle, Focusable as _, FontWeight, Keystroke, MouseButton,
    Pixels, Rems, ScrollEvent, ScrollHandle, Subscription, Window, canvas, div, px, rems,
};
use gpui_kit_theme::{
    Palette, controls, dialog, list, roles,
    tokens::{
        DIALOG_BUTTON_WIDTH, DIALOG_WIDE_WIDTH, DIALOG_WIDTH, PANE_UNDERLINE, RADIUS_CONTROL,
        ROW_HEIGHT,
    },
};

use super::mock::{
    ATTR_ARCHIVE, ATTR_HIDDEN, ATTR_READONLY, ATTR_SYSTEM, Comparison, ComparisonKind, MockTn,
    NodeId, Opened, Operation, RenameStatus, Resolution, Side, Sort, Tick, TransferPolicy,
    parse_size,
};
use super::{Checker, Page, look, separator};

const SIZE_WIDTH: Rems = rems(6.5);
const REVISION_WIDTH: Rems = rems(4.5);

const HELP_ROWS: &[&str] = &[
    "Tab / Shift+Tab — другая панель · стрелки — курсор · Enter — открыть",
    "Backspace — родитель · Alt+←/→ — история · Ctrl+\\ — корень",
    "Ctrl+1 / Ctrl+2 — виртуальные диски C: / D:",
    "Ctrl+T / Ctrl+W — новая / закрыть вкладку · Ctrl+Tab — следующая",
    "Insert / Space — отметка · Ctrl+A — отметить видимое · Ctrl+Shift+A — снять все",
    "F2 — имя · F3 — просмотр · F4 — правка · Shift+F4 — новый файл",
    "F9 — разбить файл (биндинг макета; в TN разбить — только из меню)",
    "Ctrl+M — массовое переименование · Ctrl+Shift+M — выделить группу · Alt+M — снять группу",
    "Alt+F1 / Alt+F2 — выбор диска слева / справа",
    "(в TN работа с маской: Num + и Num −; здесь клавиша M)",
    "F5 — копировать · F6 — переместить · F7 — каталог · F8 — удалить",
    "Ctrl+S — фильтр · Alt+F7 — поиск · Alt+Enter — свойства",
    "Shift+F2 — сравнить текущие каталоги",
    "Ctrl+Shift+J — очередь · Ctrl+Shift+P — пауза · Ctrl+Shift+X — остановить",
    "Большой-файл.mock — долгий виртуальный пример для F5, F6 и F8.",
    "Ход: пауза, продолжение, остановка; Esc — в фон, «Ход» — обратно.",
    "Очередь ждёт закрытия диалога; её прогресс условный, не в байтах.",
    "F3 и F4 открывают отдельные окна. Все данные живут только в памяти.",
];

#[derive(Clone, Copy)]
pub(super) enum NameAction {
    Directory,
    File,
    Rename,
}

#[derive(Clone)]
pub(super) enum Dialog {
    Transfer(Operation),
    TransferCompare,
    Delete,
    Conflict,
    Name(NameAction),
    Filter,
    Search,
    Compare,
    Help,
    Properties(NodeId),
    MassRename,
    Mask(MaskAction),
    Split,
    Pick {
        side: Side,
        title: String,
        items: Vec<String>,
    },
    Report {
        title: String,
        body: String,
        context: Option<String>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MaskAction {
    Mark,
    Unmark,
}

/// Attribute column state of the «Свойства» dialog; `Mixed` means «разные значения».
#[derive(Clone, Copy, PartialEq, Eq)]
enum AttrEdit {
    Off,
    On,
    Mixed,
}

/// Pending checkbox edits of the «Свойства» dialog (TN keeps the same model:
/// touched rows with `Mixed` left untouched are skipped on apply).
struct PropsPending {
    state: [AttrEdit; 4],
    touched: [bool; 4],
}

const ATTR_CHECKBOX_IDS: [&str; 4] = [
    "tn-prop-attr-0",
    "tn-prop-attr-1",
    "tn-prop-attr-2",
    "tn-prop-attr-3",
];
const ATTR_BITS: [u8; 4] = [ATTR_READONLY, ATTR_HIDDEN, ATTR_SYSTEM, ATTR_ARCHIVE];
const ATTR_LABELS: [&str; 4] = ["только чтение", "скрытый", "системный", "архивный"];
const ATTR_LETTERS: [char; 4] = ['r', 'h', 's', 'a'];

pub(super) struct SimState {
    pub(super) model: MockTn,
    pub(super) focus: FocusHandle,
    focus_initialized: bool,
    pub(super) dialog: Option<Dialog>,
    button_focus: [FocusHandle; 6],
    result_focus: FocusHandle,
    input: Entity<InputState>,
    content_input: Entity<InputState>,
    rename_inputs: [Entity<InputState>; 5],
    props_targets: Vec<NodeId>,
    props_pending: Option<PropsPending>,
    split_delete_source: bool,
    verify_index: usize,
    compare_by_content: bool,
    search_recursive: bool,
    scroll: [ScrollHandle; 2],
    pub(super) result_scroll: ScrollHandle,
    nested_wheel_before: Rc<Cell<Pixels>>,
    pub(super) dialog_scroll: ScrollHandle,
    results: Vec<NodeId>,
    transfer_results: Vec<Comparison>,
    result_cursor: usize,
    searched: bool,
    error: Option<String>,
    queue_open: bool,
    progress_visible: bool,
    transfer_policy: TransferPolicy,
    running: bool,
    epoch: u64,
    _keys: Subscription,
    _input_changes: Subscription,
    _content_changes: Subscription,
    _rename_changes: Vec<Subscription>,
}

impl SimState {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Checker>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let content_input = cx.new(|cx| InputState::new(window, cx));
        let rename_inputs: [Entity<InputState>; 5] =
            std::array::from_fn(|_| cx.new(|cx| InputState::new(window, cx)));
        let input_changes =
            cx.subscribe(&input, |this: &mut Checker, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    if matches!(this.sim.dialog.as_ref(), Some(Dialog::Search)) {
                        this.sim.results.clear();
                        this.sim.result_cursor = 0;
                        this.sim.searched = false;
                    }
                    this.sim.error = None;
                }
                if matches!(
                    event,
                    InputEvent::Change | InputEvent::Focus | InputEvent::Blur
                ) {
                    cx.notify();
                }
            });
        let content_changes = cx.subscribe(
            &content_input,
            |this: &mut Checker, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    if matches!(this.sim.dialog.as_ref(), Some(Dialog::Search)) {
                        this.sim.results.clear();
                        this.sim.result_cursor = 0;
                        this.sim.searched = false;
                    }
                    this.sim.error = None;
                }
                if matches!(
                    event,
                    InputEvent::Change | InputEvent::Focus | InputEvent::Blur
                ) {
                    cx.notify();
                }
            },
        );

        let rename_changes: Vec<Subscription> = rename_inputs
            .iter()
            .map(|input| {
                cx.subscribe(input, |this: &mut Checker, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.sim.error = None;
                    }
                    if matches!(
                        event,
                        InputEvent::Change | InputEvent::Focus | InputEvent::Blur
                    ) {
                        cx.notify();
                    }
                })
            })
            .collect();
        let focus = cx.focus_handle();
        focus.focus(window, cx);

        // Root consumes Tab before on_key_down; the interceptor is limited to this page and focus tree.
        let weak = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            let handled = weak
                .update(cx, |this: &mut Checker, cx| {
                    if this.page != Page::Lists
                        || this.open_menu.is_some()
                        || !this.sim.focus.contains_focused(window, cx)
                    {
                        return false;
                    }
                    this.sim_key(&event.keystroke, window, cx)
                })
                .unwrap_or(false);
            if handled {
                cx.stop_propagation();
            }
        });
        Self {
            model: MockTn::default(),
            focus,
            focus_initialized: false,
            dialog: None,
            button_focus: std::array::from_fn(|_| cx.focus_handle()),
            result_focus: cx.focus_handle(),
            input,
            content_input,
            rename_inputs,
            props_targets: Vec::new(),
            props_pending: None,
            split_delete_source: false,
            verify_index: 0,
            compare_by_content: false,
            search_recursive: true,
            scroll: [ScrollHandle::new(), ScrollHandle::new()],
            result_scroll: ScrollHandle::new(),
            nested_wheel_before: Rc::new(Cell::new(px(0.))),
            dialog_scroll: ScrollHandle::new(),
            results: Vec::new(),
            transfer_results: Vec::new(),
            result_cursor: 0,
            searched: false,
            error: None,
            queue_open: false,
            progress_visible: false,
            transfer_policy: TransferPolicy::Ask,
            running: false,
            epoch: 0,
            _keys: keys,
            _input_changes: input_changes,
            _content_changes: content_changes,
            _rename_changes: rename_changes,
        }
    }

    pub(super) fn dialog_is_open(&self) -> bool {
        self.dialog.is_some() || (self.progress_visible && !self.model.queue.is_empty())
    }
}

impl Checker {
    /// Retry the initial panel focus during rendering, when the root is being
    /// registered in the window's focus tree.
    pub(super) fn sim_initialize_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.sim.focus_initialized && self.page == Page::Lists && !self.sim.dialog_is_open() {
            self.sim.focus.focus(window, cx);
            self.sim.focus_initialized = self.sim.focus.is_focused(window);
        }
    }

    /// Restore focus to the active layer; destructive dialogs start on the safe action.
    pub(super) fn sim_focus_initial(&self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = match &self.sim.dialog {
            Some(Dialog::Transfer(_) | Dialog::Name(_) | Dialog::Filter | Dialog::Search) => {
                self.sim.input.read(cx).focus_handle(cx)
            }
            Some(Dialog::MassRename) => self.sim.rename_inputs[0].read(cx).focus_handle(cx),
            Some(Dialog::Mask(_) | Dialog::Split) => self.sim.input.read(cx).focus_handle(cx),
            Some(Dialog::Pick { .. }) => self.sim.result_focus.clone(),
            Some(Dialog::Report { .. }) => self.sim.button_focus[0].clone(),
            Some(Dialog::Delete | Dialog::Conflict | Dialog::TransferCompare) => {
                self.sim.button_focus[1].clone()
            }
            Some(Dialog::Properties(_)) => self.sim.button_focus[1].clone(),
            Some(Dialog::Compare | Dialog::Help) => self.sim.button_focus[0].clone(),
            None if self.sim.progress_visible && !self.sim.model.queue.is_empty() => {
                self.sim.button_focus[1].clone()
            }
            None => self.sim.focus.clone(),
        };
        handle.focus(window, cx);
    }

    /// Cycle only through controls that belong to the current modal layer.
    fn sim_focus_next(&self, backwards: bool, window: &mut Window, cx: &mut Context<Self>) {
        let button = |index: usize| self.sim.button_focus[index].clone();
        let Some(dialog) = self.sim.dialog.as_ref() else {
            if self.sim.progress_visible && !self.sim.model.queue.is_empty() {
                let order = [button(0), button(1), button(2)];
                let current = order.iter().position(|handle| handle.is_focused(window));
                let next = match (current, backwards) {
                    (Some(0), true) | (None, true) => order.len() - 1,
                    (Some(index), true) => index - 1,
                    (Some(index), false) => (index + 1) % order.len(),
                    (None, false) => 0,
                };
                order[next].focus(window, cx);
            }
            return;
        };
        let has_input = !self.sim.input.read(cx).value().trim().is_empty();
        let mut order = Vec::new();
        match dialog {
            Dialog::Transfer(_) | Dialog::Name(_) | Dialog::Filter => {
                order.push(self.sim.input.read(cx).focus_handle(cx));
                if matches!(dialog, Dialog::Transfer(_)) {
                    order.push(button(3));
                    order.push(button(4));
                    if matches!(dialog, Dialog::Transfer(Operation::Copy)) {
                        order.push(button(5));
                    }
                }
                if has_input || matches!(dialog, Dialog::Filter) {
                    order.push(button(0));
                    if matches!(dialog, Dialog::Transfer(Operation::Copy)) {
                        order.push(button(2));
                    }
                }
                order.push(button(1));
            }
            Dialog::MassRename => {
                order.extend(
                    self.sim
                        .rename_inputs
                        .iter()
                        .map(|input| input.read(cx).focus_handle(cx)),
                );
                order.push(button(0));
                order.push(button(1));
            }
            Dialog::Mask(_) => {
                order.push(self.sim.input.read(cx).focus_handle(cx));
                order.push(button(0));
                order.push(button(1));
            }
            Dialog::Split => {
                order.push(self.sim.input.read(cx).focus_handle(cx));
                order.push(button(3));
                order.push(button(0));
                order.push(button(1));
            }
            Dialog::Pick { .. } => {
                order.push(self.sim.result_focus.clone());
                order.push(button(0));
                order.push(button(1));
            }
            Dialog::Report { .. } => order.push(button(0)),
            Dialog::TransferCompare => {
                order.extend([button(0), button(1)]);
            }
            Dialog::Search => {
                order.push(self.sim.input.read(cx).focus_handle(cx));
                order.push(self.sim.content_input.read(cx).focus_handle(cx));
                order.push(button(4));
                order.push(button(0));
                if !self.sim.results.is_empty() {
                    order.push(self.sim.result_focus.clone());
                }
                order.push(button(1));
            }
            Dialog::Delete => order.extend([button(0), button(1)]),
            Dialog::Conflict => order.extend([
                button(0),
                button(1),
                button(2),
                button(3),
                button(4),
                button(5),
            ]),
            Dialog::Compare | Dialog::Help => order.push(button(0)),
            Dialog::Properties(_) => order.push(button(1)),
        }
        let current = order.iter().position(|handle| handle.is_focused(window));
        let next = match (current, backwards) {
            (Some(0), true) | (None, true) => order.len() - 1,
            (Some(index), true) => index - 1,
            (Some(index), false) => (index + 1) % order.len(),
            (None, false) => 0,
        };
        order[next].focus(window, cx);
    }

    fn sim_key(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let modifiers = key.modifiers;
        let key = super::keys::normalize_key(&key.key);
        if modifiers.platform {
            return false;
        }
        let plain = !modifiers.control && !modifiers.alt && !modifiers.shift;

        if self.sim.dialog.is_none()
            && self.sim.progress_visible
            && !self.sim.model.queue.is_empty()
        {
            if key == "escape" && plain {
                self.sim.progress_visible = false;
                self.sim.focus.focus(window, cx);
                cx.notify();
                return true;
            }
            if key == "tab" && !modifiers.alt && !modifiers.control {
                self.sim_focus_next(modifiers.shift, window, cx);
                return true;
            }
            // Leave Enter/Space to the focused button, but never dispatch panel commands.
            return false;
        }

        if let Some(dialog) = self.sim.dialog.clone() {
            if key == "escape" && plain {
                self.sim_request_close(window, cx);
                return true;
            }
            if key == "tab" && !modifiers.alt {
                self.sim_focus_next(modifiers.shift, window, cx);
                return true;
            }
            if plain {
                let scroll_count = match &dialog {
                    Dialog::Compare => self.sim.model.compare().len(),
                    Dialog::TransferCompare => self.sim.transfer_results.len(),
                    Dialog::Help => HELP_ROWS.len(),
                    Dialog::Pick { items, .. } => items.len(),
                    _ => 0,
                };
                if self.sim_move_result_cursor(&key, scroll_count, cx) {
                    return true;
                }
            }
            if matches!(dialog, Dialog::Search) && self.sim.result_focus.is_focused(window) && plain
            {
                if key == "enter" {
                    if let Some(id) = self.sim.results.get(self.sim.result_cursor).copied() {
                        self.sim_reveal_result(id, window, cx);
                    }
                    return true;
                }
                let count = self.sim.results.len();
                return self.sim_move_result_cursor(&key, count, cx);
            }
            if matches!(dialog, Dialog::Pick { .. })
                && self.sim.result_focus.is_focused(window)
                && plain
            {
                if key == "enter" {
                    self.sim_accept_pick(window, cx);
                    return true;
                }
                // Arrows, Home, End and paging are consumed by the shared
                // scroll_count branch above; nothing else belongs here.
                return false;
            }
            // Enter submits the input only. Focused buttons receive their own activation.
            let enter_in_rename = matches!(dialog, Dialog::MassRename)
                && self
                    .sim
                    .rename_inputs
                    .iter()
                    .any(|input| input.read(cx).focus_handle(cx).is_focused(window));
            let enter_in_input = self.sim.input.read(cx).focus_handle(cx).is_focused(window)
                || (matches!(dialog, Dialog::Search)
                    && self
                        .sim
                        .content_input
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(window));
            if key == "enter" && plain && (enter_in_input || enter_in_rename) {
                if !matches!(dialog, Dialog::Filter | Dialog::Search | Dialog::MassRename)
                    && self.sim.input.read(cx).value().trim().is_empty()
                    && enter_in_input
                {
                    return true;
                }
                match dialog {
                    Dialog::Transfer(kind) => self.sim_start(kind, window, cx),
                    Dialog::Name(action) => self.sim_accept_name(action, window, cx),
                    Dialog::Filter => self.sim_accept_filter(window, cx),
                    Dialog::Search => self.sim_search(window, cx),
                    Dialog::Mask(action) => self.sim_accept_mask(action, window, cx),
                    Dialog::Split => self.sim_accept_split(window, cx),
                    Dialog::MassRename => self.sim_accept_mass_rename(window, cx),
                    _ => return false,
                }
                return true;
            }
            return false;
        }

        // Text fields and controls retain their own arrows, selection and editing shortcuts.
        if window.has_focused_input(cx) || !self.sim.focus.is_focused(window) {
            return false;
        }
        if modifiers.control && !modifiers.alt {
            match (key.as_str(), modifiers.shift) {
                ("a", false) => self.sim.model.mark_all(true),
                ("a", true) => self.sim.model.mark_all(false),
                ("s", false) => self.sim_open_filter(window, cx),
                ("m", false) => self.sim_open_mass_rename(window, cx),
                ("m", true) => self.sim_open_mask(MaskAction::Mark, window, cx),
                ("t", false) => self.sim.model.new_tab(),
                ("w", false) => self.sim.model.close_tab(),
                ("1", false) => self.sim_open_drive("C:\\", window, cx),
                ("2", false) => self.sim_open_drive("D:\\", window, cx),
                ("j", true) => self.sim.queue_open = !self.sim.queue_open,
                ("p", true) => self.sim_pause(window, cx),
                ("x", true) => {
                    if let Some(id) = self.sim.model.queue.front().map(|job| job.id) {
                        self.sim_cancel_job(id, window, cx);
                    }
                }
                ("tab", backwards) => {
                    let side = self.sim.model.active;
                    let pane = &self.sim.model.panes[side.index()];
                    let next = if backwards {
                        (pane.selected + pane.tabs.len() - 1) % pane.tabs.len()
                    } else {
                        (pane.selected + 1) % pane.tabs.len()
                    };
                    self.sim.model.select_tab(side, next);
                }
                ("f3", false) => self.sim.model.sort(self.sim.model.active, Sort::Name),
                ("f5", false) => self.sim.model.sort(self.sim.model.active, Sort::Date),
                ("f6", false) => self.sim.model.sort(self.sim.model.active, Sort::Size),
                ("\\", false) => self.sim.model.root(),
                _ => return false,
            }
        } else if modifiers.alt && !modifiers.control && !modifiers.shift {
            match key.as_str() {
                "f7" => self.sim_open_search(window, cx),
                "m" => self.sim_open_mask(MaskAction::Unmark, window, cx),
                "f1" => self.sim_open_drive_pick(Side::Left, window, cx),
                "f2" => self.sim_open_drive_pick(Side::Right, window, cx),
                "enter" => self.sim_open_properties(window, cx),
                "left" | "arrowleft" => self.sim.model.history(false),
                "right" | "arrowright" => self.sim.model.history(true),
                _ => return false,
            }
        } else if modifiers.shift && !modifiers.control && !modifiers.alt {
            match key.as_str() {
                "tab" => self.sim.model.switch_pane(),
                "f2" => self.sim_show(Dialog::Compare, window, cx),
                "f4" => self.sim_open_name(NameAction::File, window, cx),
                _ => return false,
            }
        } else if plain {
            match key.as_str() {
                "tab" => self.sim.model.switch_pane(),
                "up" | "arrowup" => self.sim.model.move_cursor(-1),
                "down" | "arrowdown" => self.sim.model.move_cursor(1),
                "pageup" => self.sim.model.move_cursor(-12),
                "pagedown" => self.sim.model.move_cursor(12),
                "home" | "left" | "arrowleft" => self.sim.model.move_cursor(isize::MIN / 2),
                "end" | "right" | "arrowright" => self.sim.model.move_cursor(isize::MAX / 2),
                "insert" => self.sim.model.toggle_mark(true),
                "space" => self.sim.model.toggle_mark(false),
                "backspace" => {
                    self.sim.model.up();
                }
                "enter" => self.sim_open_selected(window, cx),
                "f1" => self.sim_show(Dialog::Help, window, cx),
                "f2" => self.sim_open_name(NameAction::Rename, window, cx),
                "f3" => self.sim_open_current_text(false, window, cx),
                "f4" => self.sim_open_current_text(true, window, cx),
                "f5" => self.sim_open_transfer(Operation::Copy, window, cx),
                "f6" => self.sim_open_transfer(Operation::Move, window, cx),
                "f7" => self.sim_open_name(NameAction::Directory, window, cx),
                "f8" => self.sim_open_delete(window, cx),
                "f9" => self.sim_open_split(window, cx),
                "escape" => {
                    if self.sim.model.panes[self.sim.model.active.index()]
                        .tab()
                        .filter
                        .is_empty()
                    {
                        return false;
                    }
                    self.sim.model.set_filter(String::new());
                }
                _ => return false,
            }
        } else {
            return false;
        }
        self.sim_scroll_cursor();
        cx.notify();
        true
    }

    fn sim_move_result_cursor(&mut self, key: &str, count: usize, cx: &mut Context<Self>) -> bool {
        if count == 0 {
            return false;
        }
        let last = count - 1;
        self.sim.result_cursor = match key {
            "up" | "arrowup" => self.sim.result_cursor.saturating_sub(1),
            "down" | "arrowdown" => self.sim.result_cursor.saturating_add(1).min(last),
            "pageup" => self.sim.result_cursor.saturating_sub(10),
            "pagedown" => self.sim.result_cursor.saturating_add(10).min(last),
            "home" => 0,
            "end" => last,
            _ => return false,
        };
        self.sim
            .result_scroll
            .scroll_to_item(self.sim.result_cursor);
        cx.notify();
        true
    }

    fn sim_scroll_cursor(&self) {
        let side = self.sim.model.active;
        if let Some(index) = self.sim.model.rows(side).iter().position(|row| row.cursor) {
            self.sim.scroll[side.index()].scroll_to_item(index);
        }
    }

    fn sim_open_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Opened::File(id) = self.sim.model.open_selected() {
            self.sim_open_text(id, false, window, cx);
        }
        self.sim_scroll_cursor();
        cx.notify();
    }

    fn sim_show(&mut self, dialog: Dialog, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menu(cx);
        self.sim.running = false;
        self.sim.epoch += 1;
        self.sim.error = None;
        if matches!(
            &dialog,
            Dialog::Compare | Dialog::Help | Dialog::Pick { .. }
        ) {
            self.sim.result_cursor = 0;
            self.sim.result_scroll.scroll_to_item(0);
        }
        self.sim.dialog_scroll = ScrollHandle::new();
        self.sim.dialog = Some(dialog);
        self.sim_focus_initial(window, cx);
        cx.notify();
    }

    fn sim_set_input(&mut self, value: String, window: &mut Window, cx: &mut Context<Self>) {
        self.sim.input.update(cx, |input, cx| {
            input.set_value(value.clone(), window, cx);
            input.set_selected_range(0..value.len(), cx);
            input.focus_handle(cx).focus(window, cx);
        });
    }

    fn sim_open_transfer(&mut self, kind: Operation, window: &mut Window, cx: &mut Context<Self>) {
        if self.sim.model.targets().is_empty() {
            self.sim.model.status = "Выберите файл или каталог".into();
            self.sim.focus.focus(window, cx);
            cx.notify();
            return;
        }
        let path = self.sim.model.directory_path(self.sim.model.active.other());
        self.sim.transfer_policy = TransferPolicy::Ask;
        self.sim_show(Dialog::Transfer(kind), window, cx);
        self.sim_set_input(path, window, cx);
    }

    fn sim_open_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sim.model.targets().is_empty() {
            self.sim.model.status = "Выберите файл или каталог".into();
            self.sim.focus.focus(window, cx);
            cx.notify();
            return;
        }
        self.sim_show(Dialog::Delete, window, cx);
    }

    fn sim_open_name(&mut self, action: NameAction, window: &mut Window, cx: &mut Context<Self>) {
        let value = if matches!(action, NameAction::Rename) {
            let Some(node) = self
                .sim
                .model
                .selected()
                .and_then(|id| self.sim.model.node(id))
            else {
                self.sim.model.status = "Выберите файл или каталог".into();
                self.sim.focus.focus(window, cx);
                cx.notify();
                return;
            };
            node.name.clone()
        } else {
            String::new()
        };
        self.sim_show(Dialog::Name(action), window, cx);
        self.sim_set_input(value, window, cx);
    }

    fn sim_accept_name(&mut self, action: NameAction, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.sim.input.read(cx).value().to_string();
        let result = match action {
            NameAction::Directory => self.sim.model.create(&value, true).map(Some),
            NameAction::File => self.sim.model.create(&value, false).map(Some),
            NameAction::Rename => self.sim.model.rename_selected(&value).map(|_| None),
        };
        match result {
            Ok(Some(id)) if matches!(action, NameAction::File) => {
                self.sim_close(window, cx);
                self.sim_open_text(id, true, window, cx);
            }
            Ok(_) => self.sim_close(window, cx),
            Err(error) => {
                self.sim.error = Some(error);
                cx.notify();
            }
        }
        self.sim_scroll_cursor();
    }

    fn sim_open_drive(&mut self, path: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let side = self.sim.model.active;
        if let Err(message) = self.sim.model.open_path(side, path) {
            self.sim.model.status = message;
        }
        self.sim.focus.focus(window, cx);
        self.sim_scroll_cursor();
        cx.notify();
    }

    fn sim_open_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let side = self.sim.model.active;
        let value = self.sim.model.panes[side.index()].tab().filter.clone();
        self.sim_show(Dialog::Filter, window, cx);
        self.sim_set_input(value, window, cx);
    }

    fn sim_accept_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.sim.input.read(cx).value().to_string();
        self.sim.model.set_filter(value);
        self.sim_close(window, cx);
        self.sim_scroll_cursor();
    }

    fn sim_open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sim.results.clear();
        self.sim.result_cursor = 0;
        self.sim.searched = false;
        self.sim.search_recursive = true;
        self.sim_show(Dialog::Search, window, cx);
        self.sim.content_input.update(cx, |input, cx| {
            input.set_value(String::new(), window, cx);
        });
        self.sim_set_input("*".to_string(), window, cx);
    }

    fn sim_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mask = self.sim.input.read(cx).value().to_string();
        let content = self.sim.content_input.read(cx).value().to_string();
        self.sim.results =
            self.sim
                .model
                .search_with_options(&mask, &content, self.sim.search_recursive);
        self.sim.result_cursor = 0;
        self.sim.searched = true;
        self.sim.error = None;
        self.sim.result_scroll.scroll_to_item(0);
        if self.sim.results.is_empty() {
            let mask = self.sim.input.read(cx).value().to_string();
            let content = self.sim.content_input.read(cx).value().to_string();
            let root = self.sim.model.directory_path(self.sim.model.active);
            let report = Dialog::Report {
                title: "Поиск файлов".into(),
                body: format!(
                    "По маске «{mask}»{}ничего не найдено.\n\nПроверьте маску и текст в содержимом; с подкаталогами поиск: {}.",
                    if content.trim().is_empty() {
                        String::new()
                    } else {
                        format!(" и тексту «{content}» ")
                    },
                    if self.sim.search_recursive {
                        "включён"
                    } else {
                        "выключен"
                    },
                ),
                context: Some(format!("Где искать: {root}")),
            };
            self.sim_show(report, window, cx);
        } else {
            self.sim.result_focus.focus(window, cx);
        }
        cx.notify();
    }

    fn sim_reveal_result(&mut self, id: NodeId, window: &mut Window, cx: &mut Context<Self>) {
        if self.sim.model.reveal(id) {
            self.sim_close(window, cx);
            self.sim_scroll_cursor();
        } else {
            self.sim.error = Some("Объект больше не существует".into());
            cx.notify();
        }
    }

    fn sim_open_properties(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.sim.model.selected() {
            // Атрибуты изменяются у отмеченных, или у курсора, когда не отмечено ничего.
            self.sim.props_targets = self.sim.model.targets();
            if self.sim.props_targets.is_empty() {
                self.sim.props_targets.push(id);
            }
            self.sim.props_pending = None;
            self.sim_show(Dialog::Properties(id), window, cx);
        } else {
            self.sim.model.status = "Выберите файл или каталог".into();
            self.sim.focus.focus(window, cx);
            cx.notify();
        }
    }

    fn properties_state(&self, targets: &[NodeId]) -> [AttrEdit; 4] {
        let bits: Vec<u8> = targets
            .iter()
            .map(|&id| self.sim.model.attribute_of(id))
            .collect();
        let mut state = [AttrEdit::Off; 4];
        for index in 0..4 {
            let bit = ATTR_BITS[index];
            let all = !bits.is_empty() && bits.iter().all(|mask| mask & bit != 0);
            let none = bits.iter().all(|mask| mask & bit == 0);
            state[index] = if all {
                AttrEdit::On
            } else if none {
                AttrEdit::Off
            } else {
                AttrEdit::Mixed
            };
        }
        state
    }

    fn sim_toggle_attr(&mut self, index: usize, checked: bool, cx: &mut Context<Self>) {
        let targets = self.sim.props_targets.clone();
        let (state, touched) = self.sim.props_pending.take().map_or_else(
            || (self.properties_state(&targets), [false; 4]),
            |pending| (pending.state, pending.touched),
        );
        let mut state = state;
        let mut touched = touched;
        state[index] = if checked { AttrEdit::On } else { AttrEdit::Off };
        touched[index] = true;
        self.sim.props_pending = Some(PropsPending { state, touched });
        cx.notify();
    }

    fn sim_apply_properties(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.sim.props_pending.take() else {
            return;
        };
        let targets = self.sim.props_targets.clone();
        let mut applied = 0usize;
        for index in 0..4 {
            if !pending.touched[index] {
                continue;
            }
            let bit = ATTR_BITS[index];
            let on = pending.state[index] == AttrEdit::On;
            if self.sim.model.set_attribute(&targets, bit, on) > 0 {
                applied += 1;
            }
        }
        self.sim.model.status = format!(
            "Атрибуты применены к {} объект(ам): изменено {} из 4",
            targets.len(),
            applied
        );
        self.sim.props_pending = None;
        self.sim_focus_initial(window, cx);
        cx.notify();
    }

    fn sim_open_current_text(
        &mut self,
        editable: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The F3/F4 toolbar button must not retain focus when its separate
        // window closes (or when the selected row is not a file).
        self.sim.focus.focus(window, cx);
        if let Some(id) = self.sim.model.selected() {
            self.sim_open_text(id, editable, window, cx);
        } else {
            self.sim.model.status = "Выберите файл".into();
            cx.notify();
        }
    }

    fn sim_open_text(
        &mut self,
        id: NodeId,
        editable: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((value, revision)) = self
            .sim
            .model
            .node(id)
            .and_then(|node| node.text().map(|text| (text.to_string(), node.modified)))
        else {
            self.sim.model.status = "Для просмотра и правки выберите файл".into();
            cx.notify();
            return;
        };
        super::text_window::schedule_open(id, editable, value, revision, window, cx);
    }

    fn sim_request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.sim.dialog.clone() {
            Some(Dialog::Conflict) => self.sim_resolve(Resolution::Cancel, window, cx),
            Some(Dialog::TransferCompare) => {
                self.sim.dialog_scroll = ScrollHandle::new();
                self.sim.dialog = Some(Dialog::Transfer(Operation::Copy));
                self.sim.error = None;
                self.sim_focus_initial(window, cx);
                cx.notify();
            }
            Some(_) => self.sim_close(window, cx),
            None => {}
        }
    }

    fn sim_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sim.dialog_scroll = ScrollHandle::new();
        self.sim.dialog = None;
        self.sim.error = None;
        self.sim_focus_initial(window, cx);
        self.ensure_sim_task(window, cx);
        cx.notify();
    }

    fn sim_compare_transfer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let destination = self.sim.input.read(cx).value().to_string();
        match self.sim.model.compare_targets(&destination) {
            Ok(rows) => {
                self.sim.transfer_results = rows;
                self.sim.result_cursor = 0;
                self.sim.result_scroll.scroll_to_item(0);
                self.sim.dialog_scroll = ScrollHandle::new();
                self.sim.dialog = Some(Dialog::TransferCompare);
                self.sim.error = None;
                self.sim_focus_initial(window, cx);
            }
            Err(error) => self.sim.error = Some(error),
        }
        cx.notify();
    }

    fn sim_start(&mut self, kind: Operation, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.sim.input.read(cx).value().to_string();
        let destination = (kind != Operation::Delete).then_some(path.as_str());
        let result = if kind == Operation::Delete {
            self.sim.model.enqueue(kind, destination)
        } else {
            self.sim
                .model
                .enqueue_with_policy(kind, destination, self.sim.transfer_policy)
        };
        match result {
            Ok(()) => {
                self.sim.progress_visible = true;
                self.sim_close(window, cx);
            }
            Err(error) => {
                self.sim.error = Some(error);
                cx.notify();
            }
        }
    }

    fn ensure_sim_task(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.sim.running
            || self.sim.dialog.is_some()
            || self.sim.model.conflict.is_some()
            || self.sim.model.queue.front().is_none_or(|job| job.paused)
        {
            return;
        }
        self.sim.running = true;
        self.sim.epoch += 1;
        let epoch = self.sim.epoch;
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(160))
                    .await;
                let keep = this
                    .update_in(cx, |this, window, cx| {
                        if this.sim.epoch != epoch || !this.sim.running {
                            return false;
                        }
                        // A deferred title-bar menu must not overlap a new conflict layer.
                        if this.open_menu.is_some() {
                            return true;
                        }
                        this.sim_tick(window, cx);
                        cx.notify();
                        this.sim.running && this.sim.epoch == epoch
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn sim_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sim.dialog.is_some() {
            self.sim.running = false;
            return;
        }
        match self.sim.model.tick() {
            Tick::Conflict => {
                self.sim.dialog_scroll = ScrollHandle::new();
                self.sim.dialog = Some(Dialog::Conflict);
                self.sim.running = false;
                if self.page == Page::Lists {
                    self.sim_focus_initial(window, cx);
                }
            }
            Tick::Idle => self.sim.running = false,
            Tick::Progress | Tick::Finished => {
                if self.sim.model.queue.is_empty() {
                    let was_visible = self.sim.progress_visible;
                    self.sim.progress_visible = false;
                    if was_visible && self.page == Page::Lists {
                        self.sim.focus.focus(window, cx);
                    }
                }
                if self.sim.model.queue.front().is_none_or(|job| job.paused) {
                    self.sim.running = false;
                }
            }
        }
    }

    fn sim_resolve(&mut self, resolution: Resolution, window: &mut Window, cx: &mut Context<Self>) {
        self.sim.model.resolve(resolution);
        if self.sim.model.queue.is_empty() {
            self.sim.progress_visible = false;
        }
        self.sim_close(window, cx);
    }

    fn sim_pause(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.sim.model.toggle_pause();
        if self.sim.model.queue.front().is_some_and(|job| job.paused) {
            self.sim.running = false;
            self.sim.epoch += 1;
        } else {
            self.ensure_sim_task(window, cx);
        }
        cx.notify();
    }

    fn sim_cancel_job(&mut self, id: u64, window: &Window, cx: &mut Context<Self>) {
        self.sim.model.cancel_job(id);
        if self.sim.model.queue.is_empty() {
            self.sim.running = false;
            self.sim.progress_visible = false;
            self.sim.epoch += 1;
        } else {
            self.ensure_sim_task(window, cx);
        }
        cx.notify();
    }

    pub(super) fn lists_page(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let row_height = f32::from(ROW_HEIGHT.to_pixels(window.rem_size()));
        div().relative().size_full().child(
            v_flex()
                .size_full()
                .min_h_0()
                .bg(palette.content)
                .child(
                    h_flex()
                        .flex_1()
                        .min_h_0()
                        .child(self.sim_pane(Side::Left, row_height, palette, cx))
                        .child(separator(palette))
                        .child(self.sim_pane(Side::Right, row_height, palette, cx)),
                )
                .child(self.sim_summaries(palette))
                .child(self.sim_status(palette))
                .child(self.sim_keys_bar(palette, cx))
                .child(self.sim_queue(palette, cx)),
        )
    }

    fn sim_pane(
        &self,
        side: Side,
        row_height: f32,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows = self.sim.model.rows(side);
        let tab = self.sim.model.panes[side.index()].tab();
        let filter = tab.filter.clone();
        let mut list = v_flex()
            .id(("tn-rows", side.index()))
            .size_full()
            .min_h_0()
            .track_scroll(&self.sim.scroll[side.index()])
            .overflow_y_scroll();
        for row in &rows {
            list = list.child(self.sim_row(side, row, row_height, palette, cx));
        }
        let scroll = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(list)
            .vertical_scrollbar(&self.sim.scroll[side.index()]);

        v_flex()
            .id(("tn-pane", side.index()))
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .bg(palette.content)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.sim.model.active = side;
                    this.sim.focus.focus(window, cx);
                    cx.notify();
                }),
            )
            .child(self.sim_tabs(side, palette, cx))
            .child(self.sim_path_bar(side, palette, cx))
            .child(self.sim_columns(side, row_height, palette, cx))
            .children((!filter.is_empty()).then(|| {
                let shown = rows.iter().filter(|row| row.id.is_some()).count();
                let total = self.sim.model.object_count(side);
                h_flex()
                    .w_full()
                    .h(px(row_height))
                    .px_1()
                    .items_center()
                    .bg(palette.chrome)
                    .text_color(palette.text_muted)
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .child(format!("Фильтр: {filter} · показано {shown} из {total}")),
                    )
                    .child(
                        controls::icon_button(
                            format!("tn-filter-clear-{}", side.index()),
                            IconName::Close,
                        )
                        .ghost()
                        .accessibility_label("Снять фильтр панели")
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.sim.model.active = side;
                                this.sim.model.set_filter(String::new());
                                this.sim.focus.focus(window, cx);
                                this.sim_scroll_cursor();
                                cx.notify();
                            },
                        )),
                    )
            }))
            .child(scroll)
            .into_any_element()
    }

    fn sim_tabs(&self, side: Side, palette: &Palette, cx: &mut Context<Self>) -> gpui_kit::Div {
        let pane = &self.sim.model.panes[side.index()];
        let mut bar = h_flex()
            .w_full()
            .h(ROW_HEIGHT)
            .items_center()
            .overflow_hidden()
            .bg(palette.chrome)
            .border_b_1()
            .border_color(palette.border);
        for index in 0..pane.tabs.len() {
            let selected = index == pane.selected;
            let label = self.sim.model.tab_label(side, index);
            let button = controls::text_button(
                (
                    if side == Side::Left {
                        "tn-tab-left"
                    } else {
                        "tn-tab-right"
                    },
                    index,
                ),
                label,
            )
            .flex_none()
            .ghost()
            .text_color(if selected {
                palette.text
            } else {
                palette.text_muted
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.sim.model.select_tab(side, index);
                this.sim.focus.focus(window, cx);
                this.sim_scroll_cursor();
                cx.notify();
            }));
            bar = bar.child(
                div()
                    .flex_none()
                    .h_full()
                    .flex()
                    .items_center()
                    .border_r_1()
                    .border_t_1()
                    .border_color(if selected {
                        palette.accent
                    } else {
                        palette.border
                    })
                    .bg(if selected {
                        palette.panel
                    } else {
                        palette.chrome
                    })
                    .child(button),
            );
        }
        bar.child(
            controls::text_button(format!("tn-new-tab-{}", side.index()), "+")
                .flex_none()
                .ghost()
                .accessibility_label("Новая вкладка панели")
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.sim.model.active = side;
                    this.sim.model.new_tab();
                    this.sim.focus.focus(window, cx);
                    cx.notify();
                })),
        )
    }

    fn sim_path_bar(&self, side: Side, palette: &Palette, cx: &mut Context<Self>) -> gpui_kit::Div {
        let active = self.sim.model.active == side;
        let mut crumbs = h_flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_end()
            .overflow_hidden()
            .whitespace_nowrap();
        for (index, (id, name)) in self.sim.model.breadcrumbs(side).into_iter().enumerate() {
            if index > 0 {
                crumbs = crumbs.child(div().flex_none().text_color(palette.text_muted).child("\\"));
            }
            crumbs = crumbs.child(
                div()
                    .id((
                        if side == Side::Left {
                            "tn-path-left"
                        } else {
                            "tn-path-right"
                        },
                        id as usize,
                    ))
                    .flex_none()
                    .px_0p5()
                    .hover(|style| style.bg(palette.row_hover))
                    .child(name)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.sim.model.go_to(side, id);
                            this.sim.focus.focus(window, cx);
                            this.sim_scroll_cursor();
                            cx.notify();
                            cx.stop_propagation();
                        }),
                    ),
            );
        }
        h_flex()
            .w_full()
            .h(ROW_HEIGHT)
            .px_1()
            .items_center()
            .bg(palette.chrome)
            .text_color(if active {
                palette.text
            } else {
                palette.text_muted
            })
            .border_b(PANE_UNDERLINE)
            .border_color(if active {
                palette.accent
            } else {
                palette.chrome
            })
            .child(crumbs)
    }

    fn sim_columns(
        &self,
        side: Side,
        row_height: f32,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let tab = self.sim.model.panes[side.index()].tab();
        let mut bar = h_flex()
            .w_full()
            .h(px(row_height))
            .items_center()
            .bg(palette.chrome)
            .text_color(palette.text_muted);
        for (index, (sort, title)) in [
            (Sort::Name, "Имя"),
            (Sort::Size, "Размер, Б"),
            (Sort::Date, "Ред."),
        ]
        .into_iter()
        .enumerate()
        {
            let arrow = if tab.sort == sort {
                if tab.descending { " ↓" } else { " ↑" }
            } else {
                ""
            };
            let mut cell = div()
                .id((
                    if side == Side::Left {
                        "tn-column-left"
                    } else {
                        "tn-column-right"
                    },
                    index,
                ))
                .h_full()
                .flex()
                .items_center()
                .px_1()
                .child(format!("{title}{arrow}"))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.sim.model.active = side;
                        this.sim.model.sort(side, sort);
                        this.sim.focus.focus(window, cx);
                        this.sim_scroll_cursor();
                        cx.notify();
                        cx.stop_propagation();
                    }),
                );
            if index == 0 {
                cell = cell.flex_1().min_w_0();
            } else {
                cell = cell
                    .flex_none()
                    .w(if index == 1 {
                        SIZE_WIDTH
                    } else {
                        REVISION_WIDTH
                    })
                    .border_l_1()
                    .border_color(palette.border);
            }
            bar = bar.child(cell);
        }
        bar
    }

    fn sim_row(
        &self,
        side: Side,
        row: &super::mock::Row,
        row_height: f32,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = look(row.cursor, row.marked, false, side == self.sim.model.active);
        let name_color = if row.id.is_none() && !row.cursor {
            palette.text_muted
        } else {
            list::row_name_foreground(state, palette)
        };
        let text_color = if row.cursor {
            list::row_foreground(state, palette)
        } else {
            palette.text_muted
        };
        let icon = if row.id.is_none() {
            IconName::ArrowUp
        } else if row.folder {
            IconName::Folder
        } else {
            IconName::File
        };
        let icon_color = if row.cursor {
            text_color
        } else if row.folder {
            roles::folder_icon(palette)
        } else {
            roles::file_icon(palette)
        };
        // Marks change only the name; there is no strip or marker slot.
        let id = row.id;
        let mut line = h_flex()
            .id((
                if side == Side::Left {
                    "tn-row-left"
                } else {
                    "tn-row-right"
                },
                id.unwrap_or(0) as usize,
            ))
            .w_full()
            .h(px(row_height))
            .flex_none()
            .items_center()
            .px_1();
        if row.cursor {
            line = line.bg(list::row_background(state, palette));
        } else {
            let hover_state = look(false, row.marked, true, side == self.sim.model.active);
            let hover = list::row_background(hover_state, palette);
            line = line.hover(move |style| style.bg(hover));
        }
        let size = if id.is_none() {
            String::new()
        } else if row.folder {
            "<каталог>".into()
        } else {
            row.size.to_string()
        };
        let revision = if id.is_none() {
            String::new()
        } else {
            format!("№{}", row.modified)
        };
        line.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &gpui_kit::MouseDownEvent, window, cx| {
                this.sim.model.select(side, id);
                this.sim.focus.focus(window, cx);
                if event.modifiers.control && id.is_some() {
                    this.sim.model.toggle_mark(false);
                } else if event.click_count >= 2 {
                    this.sim_open_selected(window, cx);
                }
                cx.notify();
                cx.stop_propagation();
            }),
        )
        .child(Icon::new(icon).small().text_color(icon_color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .px_1()
                .text_color(name_color)
                .child(row.name.clone()),
        )
        .child(
            div()
                .w(SIZE_WIDTH)
                .flex_none()
                .text_right()
                .pr_2()
                .text_color(text_color)
                .child(size),
        )
        .child(
            div()
                .w(REVISION_WIDTH)
                .flex_none()
                .text_right()
                .pr_1()
                .text_color(text_color)
                .child(revision),
        )
        .into_any_element()
    }

    fn sim_summaries(&self, palette: &Palette) -> gpui_kit::Div {
        let mut bar = h_flex()
            .w_full()
            .h(ROW_HEIGHT)
            .items_center()
            .text_color(palette.text_muted);
        for side in [Side::Left, Side::Right] {
            let (marks, bytes) = self.sim.model.marked_summary(side);
            let count = self.sim.model.object_count(side);
            bar = bar.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_center()
                    .truncate()
                    .child(format!(
                        "Объектов: {count} · отмечено: {marks} · {}",
                        format_bytes(bytes)
                    )),
            );
        }
        bar
    }

    fn sim_status(&self, palette: &Palette) -> gpui_kit::Div {
        h_flex()
            .w_full()
            .h(ROW_HEIGHT)
            .px_2()
            .items_center()
            .gap_2()
            .overflow_hidden()
            .whitespace_nowrap()
            .bg(palette.chrome)
            .text_color(palette.text_muted)
            .child(div().text_color(palette.accent).child("Память"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.sim.model.status.clone()),
            )
    }

    fn sim_keys_bar(&self, palette: &Palette, cx: &mut Context<Self>) -> gpui_kit::Div {
        let labels = [
            "F3 Просмотр",
            "F4 Правка",
            "F5 Копировать",
            "F6 Переместить",
            "F7 Каталог",
            "F8 Удалить",
            "F9 Разбить",
        ];
        let count = labels.len();
        let mut bar = h_flex()
            .w_full()
            .items_center()
            .py_0p5()
            .bg(palette.chrome)
            .border_t_1()
            .border_color(palette.border);
        for (index, label) in labels.into_iter().enumerate() {
            let mut button = controls::bar_flex_button(format!("tn-f{}", index + 3), label)
                .when(index + 1 < count, |this| {
                    this.border_r_1().border_color(palette.border)
                })
                .text_color(palette.text);
            button =
                match index {
                    0 => button.on_click(cx.listener(|this, _, window, cx| {
                        this.sim_open_current_text(false, window, cx)
                    })),
                    1 => button.on_click(cx.listener(|this, _, window, cx| {
                        this.sim_open_current_text(true, window, cx)
                    })),
                    2 => button.on_click(cx.listener(|this, _, window, cx| {
                        this.sim_open_transfer(Operation::Copy, window, cx)
                    })),
                    3 => button.on_click(cx.listener(|this, _, window, cx| {
                        this.sim_open_transfer(Operation::Move, window, cx)
                    })),
                    4 => button.on_click(cx.listener(|this, _, window, cx| {
                        this.sim_open_name(NameAction::Directory, window, cx)
                    })),
                    5 => button.on_click(
                        cx.listener(|this, _, window, cx| this.sim_open_delete(window, cx)),
                    ),
                    _ => button.on_click(
                        cx.listener(|this, _, window, cx| this.sim_open_split(window, cx)),
                    ),
                };
            bar = bar.child(button);
        }
        bar
    }

    fn sim_queue(&self, palette: &Palette, cx: &mut Context<Self>) -> gpui_kit::Div {
        let job = self.sim.model.queue.front();
        let title = job.map_or_else(
            || "Очередь пуста".to_string(),
            |job| {
                let name = job
                    .current()
                    .and_then(|id| self.sim.model.node(id))
                    .map_or("(нет источника)", |node| node.name.as_str());
                format!(
                    "{} · {} · {}/{} · объект {}% · всего {}%{}",
                    job.kind.title(),
                    name,
                    job.done,
                    job.items.len(),
                    job.item_percent(),
                    job.percent(),
                    if job.paused { " · пауза" } else { "" }
                )
            },
        );
        let mut outer = v_flex()
            .w_full()
            .bg(palette.panel)
            .border_t_1()
            .border_color(palette.border)
            .child(
                h_flex()
                    .w_full()
                    .h(ROW_HEIGHT)
                    .px_1()
                    .gap_1()
                    .items_center()
                    .child(
                        controls::text_button(
                            "tn-queue-toggle",
                            format!("Очередь ({})", self.sim.model.queue.len()),
                        )
                        .ghost()
                        .aria_expanded(self.sim.queue_open)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.sim.queue_open = !this.sim.queue_open;
                            this.sim.focus.focus(window, cx);
                            cx.notify();
                        })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(palette.text_muted)
                            .child(title),
                    )
                    .children(job.map(|job| {
                        let percent = job.percent();
                        // Keep the existing compact queue geometry and chrome
                        // while sharing the fill and clamping with the modal.
                        controls::progress_bar(palette, f32::from(percent) / 100.)
                            .w_24()
                            .h(px(6.))
                            .rounded(px(0.))
                            .bg(palette.chrome)
                            .id("tn-queue-progress")
                            .role(gpui_kit::Role::ProgressIndicator)
                            .aria_label("Ход задания в очереди")
                            .aria_min_numeric_value(0.)
                            .aria_max_numeric_value(100.)
                            .aria_numeric_value(f64::from(percent))
                    }))
                    .child(
                        controls::text_button("tn-progress-show", "Ход")
                            .outline()
                            .disabled(job.is_none())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sim.dialog_scroll = ScrollHandle::new();
                                this.sim.progress_visible = true;
                                this.sim_focus_initial(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        controls::text_button(
                            "tn-copy-pause",
                            if job.is_some_and(|job| job.paused) {
                                "Продолжить"
                            } else {
                                "Пауза"
                            },
                        )
                        .disabled(job.is_none())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.sim_pause(window, cx);
                            this.sim.focus.focus(window, cx);
                        })),
                    )
                    .child(
                        controls::text_button("tn-copy-stop", "Остановить")
                            .danger()
                            .outline()
                            .disabled(job.is_none())
                            .on_click(cx.listener(|this, _, window, cx| {
                                if let Some(id) = this.sim.model.queue.front().map(|job| job.id) {
                                    this.sim_cancel_job(id, window, cx);
                                }
                                this.sim.focus.focus(window, cx);
                            })),
                    ),
            );
        if self.sim.queue_open {
            let mut list = v_flex()
                .id("tn-queue-list")
                .h(px(110.))
                .overflow_y_scroll()
                .border_t_1()
                .border_color(palette.border);
            if self.sim.model.queue.is_empty() {
                list = list.child(
                    div()
                        .px_2()
                        .py_1()
                        .text_color(palette.text_muted)
                        .child("Нет заданий."),
                );
            }
            for (index, job) in self.sim.model.queue.iter().enumerate() {
                let id = job.id;
                let destination = job
                    .destination
                    .map(|id| self.sim.model.path(id))
                    .unwrap_or_else(|| "удаление".into());
                list = list.child(
                    h_flex()
                        .w_full()
                        .h(ROW_HEIGHT)
                        .px_2()
                        .gap_2()
                        .items_center()
                        .child(div().flex_1().min_w_0().truncate().child(format!(
                            "{} · {} → {} · {}/{} · {}",
                            if index == 0 {
                                "в работе"
                            } else {
                                "ждёт"
                            },
                            job.kind.title(),
                            destination,
                            job.done,
                            job.items.len(),
                            if job.paused { "пауза" } else { "" },
                        )))
                        .child(
                            controls::text_button(format!("tn-cancel-job-{id}"), "Отменить")
                                .ghost()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.sim_cancel_job(id, window, cx);
                                    this.sim.focus.focus(window, cx);
                                })),
                        ),
                );
            }
            outer = outer.child(list);
        }
        outer
    }

    /// TN-style modal progress. The simulation runs independently; it is not a byte counter.
    fn sim_progress_dialog(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::Div> {
        let job = self.sim.model.queue.front()?;
        let id = job.id;
        let title = match job.kind {
            Operation::Copy => "Копирование",
            Operation::Move => "Перемещение",
            Operation::Delete => "Удаление навсегда",
        };
        let source = self.sim.model.path(job.source_dir);
        let detail = job.destination.map_or_else(
            || format!("Из: {source}"),
            |destination| format!("{source} → {}", self.sim.model.path(destination)),
        );
        let current = job.current().map_or_else(
            || "подсчёт…".to_string(),
            |current| self.sim.model.path(current),
        );
        let item_pct = job.item_percent();
        let total_pct = job.percent();
        let done = job.done;
        let count = job.items.len();
        let paused = job.paused;
        Some(
            self.sim_card(title, DIALOG_WIDTH, palette, false, cx)
                .child(
                    self.sim_body(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .truncate()
                                    .text_color(palette.text_muted)
                                    .child(detail),
                            )
                            .child(div().truncate().child(current))
                            .child(
                                h_flex()
                                    .w_full()
                                    .justify_between()
                                    .text_color(palette.text_muted)
                                    .child("Текущий объект")
                                    .child(format!("{item_pct}%")),
                            )
                            .child(
                                controls::progress_bar(palette, f32::from(item_pct) / 100.)
                                    .id("tn-progress-item")
                                    .role(gpui_kit::Role::ProgressIndicator)
                                    .aria_label("Текущий объект")
                                    .aria_min_numeric_value(0.)
                                    .aria_max_numeric_value(100.)
                                    .aria_numeric_value(f64::from(item_pct)),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .justify_between()
                                    .text_color(palette.text_muted)
                                    .child(format!("Всего: {done}/{count}"))
                                    .child(format!("{total_pct}%")),
                            )
                            .child(
                                controls::progress_bar(palette, f32::from(total_pct) / 100.)
                                    .id("tn-progress-total")
                                    .role(gpui_kit::Role::ProgressIndicator)
                                    .aria_label("Всего")
                                    .aria_min_numeric_value(0.)
                                    .aria_max_numeric_value(100.)
                                    .aria_numeric_value(f64::from(total_pct)),
                            )
                            .child(div().text_color(palette.text_muted).child(if paused {
                                "Пауза · ход условный; объект применяется целиком после завершения."
                            } else {
                                "Ход условный; объект применяется целиком после завершения."
                            })),
                    ),
                )
                .child(
                    dialog::footer(palette)
                        .child(
                            self.sim_button(
                                "tn-progress-pause",
                                if paused {
                                    "Продолжить"
                                } else {
                                    "Пауза"
                                },
                                0,
                            )
                            .on_click(
                                cx.listener(|this, _, window, cx| this.sim_pause(window, cx)),
                            ),
                        )
                        .child(
                            self.sim_button("tn-progress-background", "В фоне", 1)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.sim.progress_visible = false;
                                    this.sim.focus.focus(window, cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            self.sim_button("tn-progress-stop", "Остановить", 2)
                                .danger()
                                .outline()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.sim_cancel_job(id, window, cx);
                                    this.sim_focus_initial(window, cx);
                                })),
                        ),
                ),
        )
    }

    pub(super) fn sim_layer(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let card = match self.sim.dialog.clone() {
            Some(Dialog::Transfer(kind)) => self.sim_transfer_dialog(kind, palette, window, cx),
            Some(Dialog::TransferCompare) => self.sim_transfer_compare_dialog(palette, cx),
            Some(Dialog::Delete) => self.sim_delete_dialog(palette, cx),
            Some(Dialog::Conflict) => self.sim_conflict_dialog(palette, cx),
            Some(Dialog::Name(action)) => self.sim_name_dialog(action, palette, window, cx),
            Some(Dialog::Filter) => self.sim_filter_dialog(palette, window, cx),
            Some(Dialog::Search) => self.sim_search_dialog(palette, window, cx),
            Some(Dialog::Compare) => self.sim_compare_dialog(palette, cx),
            Some(Dialog::Help) => self.sim_help_dialog(palette, cx),
            Some(Dialog::Properties(id)) => self.sim_properties_dialog(id, palette, cx),
            Some(Dialog::MassRename) => self.sim_mass_rename_dialog(palette, window, cx),
            Some(Dialog::Mask(action)) => self.sim_mask_dialog(action, palette, window, cx),
            Some(Dialog::Split) => self.sim_split_dialog(palette, window, cx),
            Some(Dialog::Pick { .. }) => self.sim_pick_dialog(palette, cx),
            Some(Dialog::Report { .. }) => self.sim_report_dialog(palette, cx),
            None if self.sim.progress_visible => self.sim_progress_dialog(palette, cx)?,
            None => return None,
        };
        Some(
            dialog::shell_layer("sim-modal-layer", cx.theme().overlay, true, false, card)
                .into_any_element(),
        )
    }

    fn sim_card(
        &self,
        title: impl Into<gpui_kit::SharedString>,
        width: Pixels,
        palette: &Palette,
        close: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let close = close.then(|| {
            controls::icon_button("tn-dialog-close", IconName::Close)
                .ghost()
                .accessibility_label("Закрыть")
                .tooltip("Закрыть (Esc)")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.sim_request_close(window, cx);
                }))
                .into_any_element()
        });
        let header = dialog::header(palette, self.active, title, close);
        dialog::card(palette, width, header)
    }

    fn sim_body(&self, content: impl IntoElement) -> gpui_kit::Stateful<gpui_kit::Div> {
        dialog::body("tn-dialog-body", &self.sim.dialog_scroll, content)
    }

    // GPUI's list scrolls in the bubble phase before the surrounding handler,
    // so remember its offset during capture. A gesture that moves the list is
    // contained even when it overshoots an end; the next gesture can reach the
    // dialog body. Keyboard navigation keeps the same list scroll handle.
    fn sim_nested_scroll(&self, content: impl IntoElement) -> gpui_kit::Div {
        let scroll = self.sim.result_scroll.clone();
        let capture_scroll = scroll.clone();
        let before = self.sim.nested_wheel_before.clone();
        let capture_before = before.clone();
        let capture = canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                window.on_mouse_event(move |_: &ScrollEvent, phase, _, _| {
                    if phase.capture() {
                        capture_before.set(capture_scroll.offset().y);
                    }
                });
            },
        )
        .absolute()
        .inset_0()
        .size_full();
        div()
            .relative()
            .w_full()
            .on_scroll(move |_, _, cx| {
                if super::scroll::nested_list_moved(
                    f32::from(before.get()),
                    f32::from(scroll.offset().y),
                    f32::from(scroll.max_offset().y),
                ) {
                    cx.stop_propagation();
                }
            })
            .child(capture)
            .child(content)
    }

    /// Input with a visible label column, like TN's dialog rows.
    fn sim_labeled_input(
        input: &Entity<InputState>,
        id: &'static str,
        label: &'static str,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        h_flex()
            .w_full()
            .items_center()
            .gap_2()
            .child(
                div()
                    .w_24()
                    .flex_none()
                    .text_color(palette.text_muted)
                    .child(label),
            )
            .child(div().flex_1().min_w_0().child(Self::sim_input(
                input, id, label, palette, window, false, cx,
            )))
    }

    fn sim_input(
        input: &Entity<InputState>,
        id: &'static str,
        label: &'static str,
        palette: &Palette,
        window: &Window,
        invalid: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let focus = input.read(cx).focus_handle(cx);
        let focused = focus.is_focused(window);
        let input = super::frameless_input(input, id, label);
        controls::field_frame(palette, focused, invalid, input).on_mouse_down(
            MouseButton::Left,
            move |_, window, cx| {
                window.prevent_default();
                focus.focus(window, cx);
            },
        )
    }

    fn sim_error(&self, palette: &Palette) -> Option<AnyElement> {
        self.sim.error.as_ref().map(|error| {
            div()
                .id("tn-dialog-error")
                .role(gpui_kit::Role::Alert)
                .aria_label(error.clone())
                .text_color(palette.danger)
                .child(error.clone())
                .into_any_element()
        })
    }

    fn sim_button(&self, id: &'static str, label: &'static str, slot: usize) -> Button {
        controls::dialog_button(id, label)
            .track_focus(&self.sim.button_focus[slot])
            .outline()
    }

    fn target_prompt(&self, verb: &str, question: bool) -> Vec<String> {
        let targets = self.sim.model.targets();
        let suffix = if question { "?" } else { " в каталог:" };
        if let [only] = targets.as_slice() {
            return vec![format!("{verb} «{}»{suffix}", self.sim.model.path(*only))];
        }
        let mut lines = vec![format!(
            "{verb} выбранные объекты ({} шт.){}",
            targets.len(),
            if question { "?" } else { ":" }
        )];
        lines.extend(targets.iter().take(5).map(|id| self.sim.model.path(*id)));
        if targets.len() > 5 {
            lines.push("…".into());
        }
        if !question {
            lines.push("В каталог:".into());
        }
        lines
    }

    fn sim_hidden_targets_warning(&self, palette: &Palette) -> Option<AnyElement> {
        let visible = self.sim.model.rows(self.sim.model.active);
        let hidden = self
            .sim
            .model
            .targets()
            .iter()
            .filter(|id| !visible.iter().any(|row| row.id == Some(**id)))
            .count();
        (hidden > 0).then(|| {
            div()
                .text_color(palette.warning)
                .child(format!(
                    "Скрыто фильтром: {hidden} отмеченных объектов; они тоже будут обработаны."
                ))
                .into_any_element()
        })
    }

    fn sim_transfer_dialog(
        &self,
        kind: Operation,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let title = if kind == Operation::Move {
            "Переместить"
        } else {
            "Копировать"
        };
        let id = if kind == Operation::Move {
            "sim-move"
        } else {
            "sim-copy"
        };
        let prompt = self.target_prompt(title, false);
        let policy = self.sim.transfer_policy.title();
        let verify = match self.sim.verify_index {
            1 => "Размер",
            2 => "Размер и CRC-32",
            3 => "Размер и SHA-256",
            _ => "Не проверять",
        };
        let compare_mode = if self.sim.compare_by_content {
            "По содержимому"
        } else {
            "Размер и дата"
        };
        self.sim_card(title, DIALOG_WIDTH, palette, true, cx)
            .child(
                self.sim_body(
                    v_flex()
                        .gap_1()
                        .children(prompt.into_iter().map(|line| div().child(line)))
                        .children(self.sim_hidden_targets_warning(palette))
                        .child(Self::sim_input(
                            &self.sim.input,
                            "tn-destination-input",
                            "Каталог назначения",
                            palette,
                            window,
                            self.sim.error.is_some(),
                            cx,
                        ))
                        .children(self.sim_error(palette))
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .gap_2()
                                .px_2()
                                .border_1()
                                .border_color(palette.border)
                                .rounded(px(RADIUS_CONTROL))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(palette.text_muted)
                                        .child("При совпадении имён:"),
                                )
                                .child(
                                    controls::text_button(
                                        "tn-transfer-policy",
                                        format!("{policy} ▾"),
                                    )
                                    .track_focus(&self.sim.button_focus[3])
                                    .ghost()
                                    .accessibility_label(format!("При совпадении имён: {policy}"))
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.sim.transfer_policy =
                                                this.sim.transfer_policy.next();
                                            cx.notify();
                                        },
                                    )),
                                ),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .gap_2()
                                .px_2()
                                .border_1()
                                .border_color(palette.border)
                                .rounded(px(RADIUS_CONTROL))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(palette.text_muted)
                                        .child("Проверка копии:"),
                                )
                                .child(
                                    controls::text_button(
                                        "tn-transfer-verify",
                                        format!("{verify} ▾"),
                                    )
                                    .track_focus(&self.sim.button_focus[4])
                                    .ghost()
                                    .accessibility_label(format!("Проверка копии: {verify}"))
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.sim.verify_index = (this.sim.verify_index + 1) % 4;
                                            cx.notify();
                                        },
                                    )),
                                ),
                        )
                        .children((kind == Operation::Copy).then(|| {
                            h_flex()
                                .w_full()
                                .items_center()
                                .gap_2()
                                .px_2()
                                .border_1()
                                .border_color(palette.border)
                                .rounded(px(RADIUS_CONTROL))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(palette.text_muted)
                                        .child("Сравнение:"),
                                )
                                .child(
                                    controls::text_button(
                                        "tn-transfer-compare-mode",
                                        format!("{compare_mode} ▾"),
                                    )
                                    .track_focus(&self.sim.button_focus[5])
                                    .ghost()
                                    .accessibility_label(format!("Сравнение: {compare_mode}"))
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.sim.compare_by_content =
                                                !this.sim.compare_by_content;
                                            cx.notify();
                                        },
                                    )),
                                )
                        }))
                        .child(
                            div()
                                .text_color(palette.text_muted)
                                .child("Проверка и режим сравнения в макете не выполняются."),
                        ),
                ),
            )
            .child(
                dialog::footer(palette)
                    .child(
                        self.sim_button(id, title, 0)
                            .primary()
                            .disabled(self.sim.input.read(cx).value().trim().is_empty())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.sim_start(kind, window, cx);
                            })),
                    )
                    .children((kind == Operation::Copy).then(|| {
                        self.sim_button("sim-transfer-compare", "Сравнить", 2)
                            .disabled(self.sim.input.read(cx).value().trim().is_empty())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sim_compare_transfer(window, cx);
                            }))
                    }))
                    .child(
                        self.sim_button("sim-transfer-cancel", "Отмена", 1)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sim_request_close(window, cx);
                            })),
                    ),
            )
    }

    fn sim_transfer_compare_dialog(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let mut rows = v_flex()
            .id("tn-transfer-compare-results")
            .h(px(200.))
            .track_scroll(&self.sim.result_scroll)
            .overflow_y_scroll()
            .bg(palette.content)
            .border_1()
            .border_color(palette.border);
        for (index, comparison) in self.sim.transfer_results.iter().enumerate() {
            let selected = index == self.sim.result_cursor;
            let state = look(selected, false, false, true);
            let status = match comparison.kind {
                ComparisonKind::LeftOnly => "нет в назначении",
                ComparisonKind::RightOnly => "только в назначении",
                _ => comparison.kind.title(),
            };
            rows = rows.child(
                h_flex()
                    .w_full()
                    .h(ROW_HEIGHT)
                    .flex_shrink_0()
                    .px_2()
                    .gap_2()
                    .items_center()
                    .when(selected, |row| {
                        row.bg(list::row_background(state, palette))
                            .text_color(list::row_foreground(state, palette))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(comparison.name.clone()),
                    )
                    .child(div().flex_none().child(status)),
            );
        }
        self.sim_card(
            "Сравнение перед копированием",
            DIALOG_WIDTH,
            palette,
            true,
            cx,
        )
        .child(
            self.sim_body(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_color(palette.text_muted)
                            .child(format!("Назначение: {}", self.sim.input.read(cx).value())),
                    )
                    .child(self.sim_nested_scroll(rows))
                    .child(
                        div().text_color(palette.text_muted).child(
                            "Имена, размер и текст выбранных объектов; каталоги без рекурсии.",
                        ),
                    )
                    .child(
                        div().text_color(palette.text_muted).child(
                            "«Копировать» добавит в очередь все объекты, выбранные в панели.",
                        ),
                    )
                    .children(self.sim_error(palette)),
            ),
        )
        .child(
            dialog::footer(palette)
                .child(
                    self.sim_button("sim-transfer-compare-copy", "Копировать", 0)
                        .primary()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.sim_start(Operation::Copy, window, cx)
                        })),
                )
                .child(
                    self.sim_button("sim-transfer-compare-back", "Назад", 1)
                        .on_click(
                            cx.listener(|this, _, window, cx| this.sim_request_close(window, cx)),
                        ),
                ),
        )
    }

    fn sim_delete_dialog(&self, palette: &Palette, cx: &mut Context<Self>) -> gpui_kit::Div {
        let prompt = self.target_prompt("Удалить безвозвратно", true);
        self.sim_card("Удалить окончательно", DIALOG_WIDTH, palette, true, cx)
            .child(
                self.sim_body(
                    v_flex()
                        .gap_1()
                        .children(prompt.into_iter().map(|line| div().child(line)))
                        .children(self.sim_hidden_targets_warning(palette))
                        .child(div().text_color(palette.text_muted).child(
                            "Каталоги удаляются вместе с содержимым, только из памяти макета.",
                        ))
                        .children(self.sim_error(palette)),
                ),
            )
            .child(
                dialog::footer(palette)
                    .child(
                        self.sim_button("sim-delete", "Да", 0)
                            .danger()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sim_start(Operation::Delete, window, cx);
                            })),
                    )
                    .child(self.sim_button("sim-delete-cancel", "Нет", 1).on_click(
                        cx.listener(|this, _, window, cx| this.sim_request_close(window, cx)),
                    )),
            )
    }

    fn sim_conflict_dialog(&self, palette: &Palette, cx: &mut Context<Self>) -> gpui_kit::Div {
        let conflict = self.sim.model.conflict.as_ref();
        let source = conflict.map_or_else(String::new, |item| item.source_path.clone());
        let target = conflict.map_or_else(String::new, |item| item.target_path.clone());
        let both_dirs = conflict.is_some_and(|item| item.source_directory && item.target_directory);
        let warning = if conflict.is_some_and(|item| item.target_directory) {
            "Замена удалит каталог назначения вместе со всем его содержимым."
        } else if conflict.is_some_and(|item| item.source_directory) {
            "Файл назначения будет заменён каталогом источника."
        } else {
            "При замене прежний объект назначения будет удалён из макета."
        };
        let mut footer = dialog::footer(palette)
            .child(
                self.sim_button("sim-overwrite", "Заменить", 0)
                    .danger()
                    .outline()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.sim_resolve(Resolution::Replace, window, cx)
                    })),
            )
            .child(self.sim_button("sim-skip", "Пропустить", 1).on_click(
                cx.listener(|this, _, window, cx| this.sim_resolve(Resolution::Skip, window, cx)),
            ))
            .child(
                self.sim_button("sim-keep-both", "Оставить оба", 2)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.sim_resolve(Resolution::KeepBoth, window, cx)
                    })),
            );
        if both_dirs {
            footer = footer.child(
                controls::dialog_button("sim-merge-unavailable", "Объединить")
                    .outline()
                    .disabled(true),
            );
        }
        footer = footer
            .child(
                self.sim_button("sim-overwrite-all", "Заменить все", 3)
                    .danger()
                    .outline()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.sim_resolve(Resolution::ReplaceAll, window, cx)
                    })),
            )
            .child(
                self.sim_button("sim-skip-all", "Пропустить все", 4)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.sim_resolve(Resolution::SkipAll, window, cx)
                    })),
            )
            .child(
                self.sim_button("sim-conflict-cancel", "Отмена", 5)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.sim_resolve(Resolution::Cancel, window, cx)
                    })),
            );
        self.sim_card("Имя уже занято", DIALOG_WIDTH, palette, true, cx)
            .child(
                self.sim_body(
                    v_flex()
                        .gap_1()
                        .child(format!("Заменить «{target}»?"))
                        .child(
                            div()
                                .text_color(palette.text_muted)
                                .child(format!("Источник: {source}")),
                        )
                        .child(div().text_color(palette.warning).child(warning))
                        .children(both_dirs.then(|| {
                            div()
                                .text_color(palette.text_muted)
                                .child("Объединение каталогов в макете недоступно.")
                        })),
                ),
            )
            .child(footer)
    }

    fn sim_name_dialog(
        &self,
        action: NameAction,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let title = match action {
            NameAction::Directory => "Новый каталог",
            NameAction::File => "Новый файл",
            NameAction::Rename => "Переименование",
        };
        self.sim_card(title, DIALOG_WIDTH, palette, true, cx)
            .child(
                self.sim_body(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .truncate()
                                .text_color(palette.text_muted)
                                .child(self.sim.model.directory_path(self.sim.model.active)),
                        )
                        .child("Имя:")
                        .child(Self::sim_input(
                            &self.sim.input,
                            "tn-name-input",
                            "Имя",
                            palette,
                            window,
                            self.sim.error.is_some(),
                            cx,
                        ))
                        .children(self.sim_error(palette)),
                ),
            )
            .child(
                dialog::footer(palette)
                    .child(
                        self.sim_button("tn-name-accept", "Готово", 0)
                            .primary()
                            .disabled(self.sim.input.read(cx).value().trim().is_empty())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.sim_accept_name(action, window, cx);
                            })),
                    )
                    .child(
                        self.sim_button("tn-name-cancel", "Отмена", 1)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sim_request_close(window, cx);
                            })),
                    ),
            )
    }

    fn sim_filter_dialog(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        self.sim_card("Фильтр панели", DIALOG_WIDTH, palette, true, cx)
            .child(
                self.sim_body(
                    v_flex()
                        .gap_1()
                        .child("Имя или маска; несколько масок через точку с запятой:")
                        .child(Self::sim_input(
                            &self.sim.input,
                            "tn-filter-input",
                            "Фильтр по имени или маске",
                            palette,
                            window,
                            false,
                            cx,
                        ))
                        .child(
                            div()
                                .text_color(palette.text_muted)
                                .child("Например: *.rs;*.md. Пустое поле снимает фильтр."),
                        ),
                ),
            )
            .child(
                dialog::footer(palette)
                    .child(
                        self.sim_button("tn-filter-accept", "Применить", 0)
                            .primary()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sim_accept_filter(window, cx);
                            })),
                    )
                    .child(
                        self.sim_button("tn-filter-cancel", "Отмена", 1)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sim_request_close(window, cx);
                            })),
                    ),
            )
    }

    fn sim_search_dialog(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let mut results = v_flex()
            .id("tn-search-results")
            .h(px(220.))
            .track_focus(&self.sim.result_focus)
            .track_scroll(&self.sim.result_scroll)
            .overflow_y_scroll()
            .bg(palette.content)
            .border_1()
            .border_color(palette.border);
        if self.sim.results.is_empty() {
            results = results.child(div().p_2().text_color(palette.text_muted).child(
                if self.sim.searched {
                    "Совпадений нет."
                } else {
                    "Введите часть имени и нажмите «Найти»."
                },
            ));
        }
        for (index, id) in self.sim.results.iter().copied().enumerate() {
            let path = self.sim.model.path(id);
            let selected = index == self.sim.result_cursor;
            let state = look(selected, false, false, true);
            let mut row = div()
                .id(("tn-search-result", index))
                .w_full()
                .h(ROW_HEIGHT)
                .flex_shrink_0()
                .px_2()
                .flex()
                .items_center()
                .truncate()
                .text_color(list::row_foreground(state, palette))
                .child(path)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.sim_reveal_result(id, window, cx);
                    }),
                );
            if selected {
                row = row.bg(list::row_background(state, palette));
            } else {
                let hover = list::row_background(look(false, false, true, true), palette);
                row = row.hover(move |style| style.bg(hover));
            }
            results = results.child(row);
        }
        let mut body = v_flex()
            .gap_1()
            .child(div().text_color(palette.text_muted).child(format!(
                "Где искать: {}",
                self.sim.model.directory_path(self.sim.model.active)
            )))
            .child("Маска (*.rs;*.toml):")
            .child(Self::sim_input(
                &self.sim.input,
                "tn-search-mask-input",
                "Маска поиска",
                palette,
                window,
                false,
                cx,
            ))
            .child("Текст в содержимом (пусто — только по маске):")
            .child(Self::sim_input(
                &self.sim.content_input,
                "tn-search-content-input",
                "Текст в содержимом",
                palette,
                window,
                false,
                cx,
            ))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child("С подкаталогами:"))
                    .child(
                        // Unlike a footer action this preferred width may shrink
                        // with its form; do not impose the footer's min/max/flex.
                        controls::text_button(
                            "tn-search-recursive",
                            if self.sim.search_recursive {
                                "Да"
                            } else {
                                "Нет"
                            },
                        )
                        .track_focus(&self.sim.button_focus[4])
                        .outline()
                        .w(DIALOG_BUTTON_WIDTH)
                        .accessibility_label("Искать в подкаталогах")
                        .toggled(self.sim.search_recursive)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.sim.search_recursive = !this.sim.search_recursive;
                            this.sim.results.clear();
                            this.sim.searched = false;
                            cx.notify();
                        })),
                    ),
            )
            .child(
                div()
                    .text_color(palette.text_muted)
                    .child("Регулярные выражения в макете недоступны."),
            )
            .children(self.sim_error(palette));
        if self.sim.searched {
            body = body.child(self.sim_nested_scroll(results)).child(
                div().text_color(palette.text_muted).child(format!(
                    "Найдено: {} · Enter или щелчок — перейти",
                    self.sim.results.len()
                )),
            );
        }
        self.sim_card("Поиск файлов", DIALOG_WIDTH, palette, true, cx)
            .child(self.sim_body(body))
            .child(
                dialog::footer(palette)
                    .child(
                        self.sim_button("tn-search-run", "Найти", 0)
                            .primary()
                            .on_click(
                                cx.listener(|this, _, window, cx| this.sim_search(window, cx)),
                            ),
                    )
                    .child(self.sim_button("tn-search-close", "Отмена", 1).on_click(
                        cx.listener(|this, _, window, cx| this.sim_request_close(window, cx)),
                    )),
            )
    }

    fn sim_compare_dialog(&self, palette: &Palette, cx: &mut Context<Self>) -> gpui_kit::Div {
        let comparisons = self.sim.model.compare();
        let mut rows = v_flex()
            .id("tn-compare-results")
            .h(px(250.))
            .track_scroll(&self.sim.result_scroll)
            .overflow_y_scroll()
            .bg(palette.content)
            .border_1()
            .border_color(palette.border);
        if comparisons.is_empty() {
            rows = rows.child(
                div()
                    .p_2()
                    .text_color(palette.text_muted)
                    .child("Оба каталога пусты."),
            );
        }
        for (index, comparison) in comparisons.iter().enumerate() {
            let selected = index == self.sim.result_cursor;
            let state = look(selected, false, false, true);
            let color = match comparison.kind {
                ComparisonKind::Equal => palette.success,
                ComparisonKind::Different | ComparisonKind::TypeMismatch => palette.warning,
                ComparisonKind::LeftOnly | ComparisonKind::RightOnly => palette.accent,
                ComparisonKind::Directories => palette.text_muted,
            };
            rows = rows.child(
                h_flex()
                    .w_full()
                    .h(ROW_HEIGHT)
                    .flex_shrink_0()
                    .px_2()
                    .items_center()
                    .when(selected, |row| {
                        row.bg(list::row_background(state, palette))
                            .text_color(list::row_foreground(state, palette))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(comparison.name.clone()),
                    )
                    .child(
                        div()
                            .w_32()
                            .flex_none()
                            .text_color(if selected {
                                list::row_foreground(state, palette)
                            } else {
                                color
                            })
                            .child(comparison.kind.title()),
                    ),
            );
        }
        self.sim_card("Сравнение панелей", DIALOG_WIDE_WIDTH, palette, true, cx)
            .child(self.sim_body(v_flex().gap_1()
                .child(div().truncate().text_color(palette.text_muted).child(format!("Слева: {}", self.sim.model.directory_path(Side::Left))))
                .child(div().truncate().text_color(palette.text_muted).child(format!("Справа: {}", self.sim.model.directory_path(Side::Right))))
                .child(self.sim_nested_scroll(rows))
                .child(div().text_color(palette.text_muted).child("Текущий уровень: имена и содержимое файлов. Каталоги рекурсивно не сравниваются."))))
            .child(dialog::footer(palette)
                .child(self.sim_button("tn-compare-close", "Закрыть", 0).on_click(cx.listener(|this, _, window, cx| {
                    this.sim_request_close(window, cx);
                }))))
    }

    fn sim_help_dialog(&self, palette: &Palette, cx: &mut Context<Self>) -> gpui_kit::Div {
        let mut lines = v_flex()
            .id("tn-help-list")
            .h(px(280.))
            .track_scroll(&self.sim.result_scroll)
            .overflow_y_scroll()
            .p_2()
            .gap_1()
            .bg(palette.content);
        for line in HELP_ROWS {
            lines = lines.child(div().flex_shrink_0().child(*line));
        }
        self.sim_card("Клавиши макета", DIALOG_WIDE_WIDTH, palette, true, cx)
            .child(self.sim_body(self.sim_nested_scroll(lines)))
            .child(
                dialog::footer(palette).child(
                    self.sim_button("tn-help-close", "Закрыть", 0)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.sim_request_close(window, cx);
                        })),
                ),
            )
    }

    fn sim_properties_dialog(
        &self,
        id: NodeId,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let node = self.sim.model.node(id);
        let name = node.map_or_else(|| "(объект отсутствует)".into(), |node| node.name.clone());
        let kind = node.map_or("—", |node| {
            if node.is_dir() {
                "Каталог"
            } else {
                "Текстовый файл"
            }
        });
        let revision = node.map_or_else(
            || "—".into(),
            |node| format!("№{} (условный номер в макете)", node.modified),
        );
        let tab = self.sim.model.panes[self.sim.model.active.index()].tab();
        let marked = if tab.marks.contains(&id) {
            "Да"
        } else {
            "Нет"
        };
        let targets = self.sim.props_targets.clone();
        let (state, touched) = self.sim.props_pending.as_ref().map_or_else(
            || (self.properties_state(&targets), [false; 4]),
            |pending| (pending.state, pending.touched),
        );
        let divider = || {
            div()
                .mt_2()
                .pt_2()
                .border_t_1()
                .border_color(palette.border)
        };
        let mut body = v_flex().gap_1().child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child("Данные в памяти"),
        );
        for (label, value) in [
            ("Тип", kind.to_string()),
            ("Размер", format_bytes(self.sim.model.size(id))),
            ("Изменение", revision),
        ] {
            body = body.child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(
                        div()
                            .w_24()
                            .flex_none()
                            .text_color(palette.text_muted)
                            .child(label),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(value)),
            );
        }
        body = body.child(divider().child(div().text_color(palette.text_muted).child("Атрибуты")));
        for index in 0..4 {
            let value = state[index];
            // The family Checkbox has no indeterminate mode, so a mixed row
            // renders unchecked with TN's «разное» note next to the label.
            let mixed = value == AttrEdit::Mixed;
            let label = if mixed {
                format!("{} ({}) — разное", ATTR_LABELS[index], ATTR_LETTERS[index])
            } else {
                format!("{} ({})", ATTR_LABELS[index], ATTR_LETTERS[index])
            };
            let checkbox = gpui_kit::component::checkbox::Checkbox::new(ATTR_CHECKBOX_IDS[index])
                .label(label)
                .checked(value == AttrEdit::On)
                .on_change(cx.listener(move |this, checked, _, cx| {
                    this.sim_toggle_attr(index, *checked, cx);
                }));
            body = body.child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .items_center()
                    .child(checkbox)
                    .child(div().flex_1().min_w_0())
                    .children(
                        touched[index]
                            .then(|| div().flex_none().text_color(palette.accent).child("изм.")),
                    ),
            );
        }
        if targets.len() > 1 {
            body = body.child(div().text_color(palette.text_muted).child(format!(
                "Атрибуты применяются к {} отмеченным объектам",
                targets.len()
            )));
        }
        body = body.child(divider().child(div().text_color(palette.text_muted).child("Панель")));
        for (label, value) in [
            ("Путь", self.sim.model.path(id)),
            ("Отмечен", marked.to_string()),
        ] {
            body = body.child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(
                        div()
                            .w_24()
                            .flex_none()
                            .text_color(palette.text_muted)
                            .child(label),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(value)),
            );
        }
        let apply_disabled = !touched.iter().any(|flag| *flag);
        self.sim_card(format!("Свойства: {name}"), DIALOG_WIDTH, palette, true, cx)
            .child(self.sim_body(body))
            .child(
                dialog::footer(palette)
                    .child(
                        self.sim_button("tn-properties-apply", "Применить", 0)
                            .primary()
                            .disabled(apply_disabled)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sim_apply_properties(window, cx);
                            })),
                    )
                    .child(
                        self.sim_button("tn-properties-close", "Отмена", 1)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sim_request_close(window, cx);
                            })),
                    ),
            )
    }

    fn sim_mass_rename_dialog(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let targets = self.sim.model.targets();
        let count = targets.len();
        let fields = self.rename_fields(cx);
        let preview = self.sim.model.mass_rename_preview(&fields);
        let mut body = v_flex().gap_1().child(
            div()
                .text_color(palette.text_muted)
                .child(format!("Выбрано: {count}")),
        );
        for (index, (id, label)) in [
            ("tn-rename-prefix", "Префикс"),
            ("tn-rename-suffix", "Суффикс"),
            ("tn-rename-find", "Найти"),
            ("tn-rename-replace", "Заменить"),
            ("tn-rename-counter", "Счётчик"),
        ]
        .into_iter()
        .enumerate()
        {
            body = body.child(Self::sim_labeled_input(
                &self.sim.rename_inputs[index],
                id,
                label,
                palette,
                window,
                cx,
            ));
        }
        let mut list = v_flex()
            .id("tn-rename-preview")
            .max_h(px(180.))
            .overflow_y_scroll()
            .p_2()
            .gap_0p5()
            .rounded(px(RADIUS_CONTROL))
            .bg(palette.content)
            .border_1()
            .border_color(palette.border);
        if preview.items.is_empty() {
            list = list.child(
                div()
                    .text_color(palette.text_muted)
                    .child("Отметьте файлы или встаньте на файл."),
            );
        }
        for item in preview.items.iter().take(8) {
            let color = match item.status {
                RenameStatus::Unchanged => palette.text_muted,
                RenameStatus::Change => palette.text,
                _ => palette.danger,
            };
            list = list.child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .child(
                        div()
                            .flex_none()
                            .text_color(color)
                            .child(item.status.mark().to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(color)
                            .child(format!("{} → {}", item.source, item.to)),
                    ),
            );
        }
        if preview.items.len() > 8 {
            list = list.child(
                div()
                    .text_color(palette.text_muted)
                    .child(format!("… ещё {}", preview.items.len() - 8)),
            );
        }
        list = list.child(div().text_color(palette.text_muted).child(format!(
            "изменится: {} · занято или недопустимо: {}",
            preview.changes, preview.blocked
        )));
        if preview.counter_invalid {
            list = list.child(
                div()
                    .text_color(palette.danger)
                    .child("Счётчик: только до 9 цифр (пусто — выключен)."),
            );
        } else if preview.is_blocked() {
            list = list.child(
                div()
                    .text_color(palette.danger)
                    .child("Есть занятые имена: так переименовать нельзя."),
            );
        }
        body = body.child(list).children(self.sim_error(palette));
        let blocked = preview.is_blocked() || preview.items.is_empty();
        self.sim_card(
            "Массовое переименование",
            DIALOG_WIDE_WIDTH,
            palette,
            true,
            cx,
        )
        .child(self.sim_body(body))
        .child(
            dialog::footer(palette)
                .child(
                    self.sim_button("tn-rename-apply", "Ок", 0)
                        .primary()
                        .disabled(blocked)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.sim_accept_mass_rename(window, cx);
                        })),
                )
                .child(
                    self.sim_button("tn-rename-cancel", "Отмена", 1)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.sim_request_close(window, cx);
                        })),
                ),
        )
    }

    fn rename_fields(&self, cx: &mut Context<Self>) -> [String; 5] {
        std::array::from_fn(|index| self.sim.rename_inputs[index].read(cx).value().to_string())
    }

    fn sim_open_mass_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sim.model.targets().is_empty() {
            self.sim.model.status = "Выберите файл или каталог".into();
            self.sim.focus.focus(window, cx);
            cx.notify();
            return;
        }
        for input in &self.sim.rename_inputs {
            input.update(cx, |input, cx| {
                input.set_value(String::new(), window, cx);
            });
        }
        self.sim_show(Dialog::MassRename, window, cx);
    }

    fn sim_accept_mass_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let fields = self.rename_fields(cx);
        match self.sim.model.apply_mass_rename(&fields) {
            Ok(0) => {
                self.sim.error = Some("Правило не изменяет ни одного имени".into());
                cx.notify();
            }
            Ok(_) => {
                self.sim_close(window, cx);
            }
            Err(message) => {
                self.sim.error = Some(message);
                cx.notify();
            }
        }
    }

    fn sim_open_mask(&mut self, action: MaskAction, window: &mut Window, cx: &mut Context<Self>) {
        self.sim_show(Dialog::Mask(action), window, cx);
        self.sim.input.update(cx, |input, cx| {
            input.set_value(String::new(), window, cx);
        });
        self.sim.input.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn sim_mask_dialog(
        &self,
        action: MaskAction,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let (id, title, prompt) = match action {
            MaskAction::Mark => (
                "tn-mask-mark",
                "Выделить группу",
                "Маска (например, *.rs;*.md):",
            ),
            MaskAction::Unmark => (
                "tn-mask-unmark",
                "Снять выделение группы",
                "Маска (например, *.tmp):",
            ),
        };
        let mark = matches!(action, MaskAction::Mark);
        let can_apply = !self.sim.input.read(cx).value().trim().is_empty();
        let body = v_flex()
            .gap_1()
            .child(div().text_color(palette.text_muted).child(prompt))
            .child(Self::sim_input(
                &self.sim.input,
                id,
                "Маска",
                palette,
                window,
                false,
                cx,
            ))
            .children(self.sim_error(palette));
        self.sim_card(title, DIALOG_WIDTH, palette, true, cx)
            .child(self.sim_body(body))
            .child(
                dialog::footer(palette)
                    .child(
                        self.sim_button("tn-mask-apply", "Ок", 0)
                            .primary()
                            .disabled(!can_apply)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.sim_accept_mask(
                                    if mark {
                                        MaskAction::Mark
                                    } else {
                                        MaskAction::Unmark
                                    },
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        self.sim_button("tn-mask-cancel", "Отмена", 1)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sim_request_close(window, cx);
                            })),
                    ),
            )
    }

    fn sim_accept_mask(&mut self, action: MaskAction, window: &mut Window, cx: &mut Context<Self>) {
        let mask = self.sim.input.read(cx).value().to_string();
        let mask = mask.trim().to_string();
        if mask.is_empty() {
            return;
        }
        let mark = matches!(action, MaskAction::Mark);
        let side = self.sim.model.active;
        let changed = self.sim.model.mark_by_mask(side, &mask, mark);
        self.sim.model.status = if mark {
            format!("Отмечено по маске: {changed}")
        } else {
            format!("Снято отметок по маске: {changed}")
        };
        self.sim_close(window, cx);
    }

    fn sim_open_split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.sim.model.selected() else {
            self.sim.model.status = "Выберите файл".into();
            self.sim.focus.focus(window, cx);
            cx.notify();
            return;
        };
        let is_dir = self.sim.model.node(id).is_some_and(|node| node.is_dir());
        if is_dir {
            self.sim.model.status = "Разбить можно только файл".into();
            self.sim.focus.focus(window, cx);
            cx.notify();
            return;
        }
        self.sim.split_delete_source = false;
        self.sim_show(Dialog::Split, window, cx);
        self.sim.input.update(cx, |input, cx| {
            input.set_value("1M".to_string(), window, cx);
            input.set_selected_range(0..2, cx);
        });
        self.sim.input.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn sim_split_dialog(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let name = self
            .sim
            .model
            .selected()
            .and_then(|id| self.sim.model.node(id))
            .map(|node| node.name.clone())
            .unwrap_or_else(|| "(файл отсутствует)".into());
        let can_apply = !self.sim.input.read(cx).value().trim().is_empty();
        let delete_label = if self.sim.split_delete_source {
            "Удалить"
        } else {
            "Оставить"
        };
        let body = v_flex()
            .gap_1()
            .child(
                div()
                    .text_color(palette.text_muted)
                    .child("Размер части (например, 1M):"),
            )
            .child(Self::sim_input(
                &self.sim.input,
                "tn-split-size",
                "Размер части",
                palette,
                window,
                false,
                cx,
            ))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .border_1()
                    .border_color(palette.border)
                    .rounded(px(RADIUS_CONTROL))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(palette.text_muted)
                            .child("Исходник после разрезания:"),
                    )
                    .child(
                        controls::text_button("tn-split-source", format!("{delete_label} ▾"))
                            .track_focus(&self.sim.button_focus[3])
                            .ghost()
                            .accessibility_label(format!(
                                "Исходник после разрезания: {delete_label}"
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sim.split_delete_source = !this.sim.split_delete_source;
                                cx.notify();
                            })),
                    ),
            )
            .children(self.sim_error(palette));
        self.sim_card(
            format!("Разбить файл: {name}"),
            DIALOG_WIDTH,
            palette,
            true,
            cx,
        )
        .child(self.sim_body(body))
        .child(
            dialog::footer(palette)
                .child(
                    self.sim_button("tn-split-apply", "Ок", 0)
                        .primary()
                        .disabled(!can_apply)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.sim_accept_split(window, cx);
                        })),
                )
                .child(
                    self.sim_button("tn-split-cancel", "Отмена", 1)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.sim_request_close(window, cx);
                        })),
                ),
        )
    }

    fn sim_accept_split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.sim.model.selected() else {
            return;
        };
        let text = self.sim.input.read(cx).value().to_string();
        let Some(part) = parse_size(&text) else {
            self.sim.error = Some("Размер части: пример «700K», «2M», «1024»".into());
            cx.notify();
            return;
        };
        let source_name = self
            .sim
            .model
            .node(id)
            .map(|node| node.name.clone())
            .unwrap_or_default();
        let delete_source = self.sim.split_delete_source;
        match self.sim.model.split_file(id, part, delete_source) {
            Ok(names) => {
                let dir = self.sim.model.directory_path(self.sim.model.active);
                let total = names.len();
                let sample: Vec<_> = names.iter().take(4).cloned().collect();
                let mut body = format!("«{source_name}» разбит на {total} частей ({dir}).");
                body.push_str("\n\n");
                for name in sample {
                    body.push_str(&format!("{name}\n"));
                }
                if total > 4 {
                    body.push_str(&format!("… и ещё {}", total - 4));
                }
                if delete_source {
                    body.push_str("\n\nИсходный файл удалён после успешного разрезания.");
                }
                self.sim_show(
                    Dialog::Report {
                        title: "Разбить файл".into(),
                        body,
                        context: None,
                    },
                    window,
                    cx,
                );
            }
            Err(message) => {
                self.sim.error = Some(message);
                cx.notify();
            }
        }
    }

    fn sim_open_drive_pick(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        let drives = ["C:\\", "D:\\"];
        // Windows-style mock paths: "C:\Backup\..." — текущий диск это корень.
        let cwd = self.sim.model.directory_path(side);
        let current = cwd
            .split_once('\\')
            .map(|(root, _)| format!("{root}\\"))
            .unwrap_or_else(|| cwd.clone());
        let items: Vec<String> = drives
            .iter()
            .map(|drive| {
                if drive.eq_ignore_ascii_case(&current) {
                    format!("* {drive}")
                } else {
                    (*drive).to_string()
                }
            })
            .collect();
        let cursor = drives
            .iter()
            .position(|drive| drive.eq_ignore_ascii_case(&current))
            .unwrap_or(0);
        self.sim_show(
            Dialog::Pick {
                side,
                title: "Выбор диска".into(),
                items,
            },
            window,
            cx,
        );
        self.sim.result_cursor = cursor;
        self.sim.result_scroll.scroll_to_item(cursor);
        cx.notify();
    }

    fn sim_pick_dialog(&self, palette: &Palette, cx: &mut Context<Self>) -> gpui_kit::Div {
        let (title, items) = match &self.sim.dialog {
            Some(Dialog::Pick { title, items, .. }) => (title.clone(), items.clone()),
            _ => (String::new(), Vec::new()),
        };
        let mut rows = v_flex()
            .id("tn-pick-items")
            .h(px(96.))
            .track_focus(&self.sim.result_focus)
            .track_scroll(&self.sim.result_scroll)
            .overflow_y_scroll()
            .bg(palette.content)
            .border_1()
            .border_color(palette.border);
        for (index, item) in items.iter().enumerate() {
            let selected = index == self.sim.result_cursor;
            let state = look(selected, false, false, true);
            let accent = selected;
            rows = rows.child(
                h_flex()
                    .id(("tn-pick-item", index))
                    .w_full()
                    .h(ROW_HEIGHT)
                    .flex_shrink_0()
                    .px_2()
                    .gap_2()
                    .items_center()
                    .text_color(if accent { palette.accent } else { palette.text })
                    .when(selected, |row| {
                        row.bg(list::row_background(state, palette))
                            .text_color(list::row_foreground(state, palette))
                    })
                    .hover(move |style| style.bg(palette.row_hover))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.sim_accept_pick_at(index, window, cx);
                        }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_color(palette.text_muted)
                            .child(format!("{}.", index + 1)),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(item.clone())),
            );
        }
        let body = v_flex()
            .gap_1()
            .child(rows)
            .children(self.sim_error(palette));
        self.sim_card(title, DIALOG_WIDTH, palette, true, cx)
            .child(self.sim_body(body))
            .child(
                dialog::footer(palette)
                    .child(
                        self.sim_button("tn-pick-apply", "Открыть", 0)
                            .primary()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sim_accept_pick(window, cx);
                            })),
                    )
                    .child(
                        self.sim_button("tn-pick-cancel", "Отмена", 1)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sim_request_close(window, cx);
                            })),
                    ),
            )
    }

    fn sim_accept_pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.sim.result_cursor;
        self.sim_accept_pick_at(index, window, cx);
    }

    fn sim_accept_pick_at(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Pick { side, items, .. }) = self.sim.dialog.clone() else {
            return;
        };
        let Some(item) = items.get(index).cloned() else {
            return;
        };
        let path = item.trim_start_matches("* ").to_string();
        self.sim_close(window, cx);
        if let Err(message) = self.sim.model.open_path(side, &path) {
            self.sim.model.status = message;
        } else {
            self.sim.model.status = format!("Открыт {path}");
        }
        self.sim.focus.focus(window, cx);
        self.sim_scroll_cursor();
        cx.notify();
    }

    fn sim_report_dialog(&self, palette: &Palette, cx: &mut Context<Self>) -> gpui_kit::Div {
        let (title, body, context) = match &self.sim.dialog {
            Some(Dialog::Report {
                title,
                body,
                context,
            }) => (title.clone(), body.clone(), context.clone()),
            _ => (String::new(), String::new(), None),
        };
        // Each line is its own block: a raw `\n` inside a string child is
        // collapsed by the renderer, so split the report body explicitly.
        let mut content = v_flex().gap_1();
        for line in body.lines() {
            content = content.child(div().child(line.to_string()));
        }
        if let Some(context) = context {
            content = content.child(div().text_color(palette.text_muted).child(context));
        }
        self.sim_card(title, DIALOG_WIDTH, palette, true, cx)
            .child(self.sim_body(content))
            .child(
                dialog::footer(palette).child(
                    self.sim_button("tn-report-ok", "Ок", 0)
                        .primary()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.sim_request_close(window, cx);
                        })),
                ),
            )
    }
}

pub(super) fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} Б")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} КиБ", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} МиБ", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} ГиБ", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

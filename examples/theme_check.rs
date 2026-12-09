//! Visual checker for the family theme.
//!
//! ```text
//! cargo run --example theme_check
//! ```
//!
//! The window takes exactly the path the applications take: [`apply`] with
//! [`Overrides::default()`]. Surfaces, text and accent follow the system, and
//! the family documents supply the other half. There are no per-application
//! palettes — every family member paints this same theme.

#[path = "theme_check/keys.rs"]
mod keys;
#[path = "theme_check/mock.rs"]
mod mock;
#[path = "theme_check/scroll.rs"]
mod scroll;
#[path = "theme_check/text_window.rs"]
mod text_window;
#[path = "theme_check/tn_view.rs"]
mod tn_view;

use gpui_kit::component::{
    Disableable as _, Icon, IconName, Sizable as _, TitleBar, WindowExt as _,
    alert::Alert,
    button::ButtonVariants as _,
    checkbox::Checkbox,
    dialog::DialogFooter,
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{PopupMenu, PopupMenuItem},
    radio::RadioGroup,
    switch::Switch,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, DismissEvent, Entity, FocusHandle, Focusable as _,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window, anchored, deferred,
    div, px, size,
};
use gpui_kit_theme::{
    Overrides, Palette, TextToken as _, ThemeDocuments, ThemePreference, active_palette, apply,
    checks,
    color::to_hex,
    controls, embedded_documents, list, menu as theme_menu,
    roles::{self, RowLook},
    tokens::{
        ACTION_BUTTON_WIDTH, BAND_HEIGHT, BAND_HEIGHT_REMS, FOCUS_RING, PANE_HEADER_HEIGHT,
        PANE_HEADER_HEIGHT_REMS, PANE_UNDERLINE, RADIUS_CONTROL, RADIUS_SURFACE, ROW_HEIGHT,
        ROW_HEIGHT_REMS, SHADOW, TEXT_REMS,
    },
};

fn main() {
    // Opt-in only: allow manual checks of compact dialogs without changing the
    // normal checker window's minimum size.
    let small_window = std::env::args_os().any(|arg| arg == "--small-window");
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let mut titlebar = TitleBar::title_bar_options();
            titlebar.title = Some("Семейная тема — проверка".into());
            let (initial_size, min_size) = if small_window {
                (size(px(700.), px(480.)), size(px(320.), px(220.)))
            } else {
                (size(px(1280.), px(820.)), size(px(1024.), px(640.)))
            };
            let options = gpui_kit::WindowOptions {
                titlebar: Some(titlebar),
                window_bounds: Some(gpui_kit::WindowBounds::centered(None, initial_size, cx)),
                window_min_size: Some(min_size),
                app_id: Some("gpui-kit-theme-checker".to_string()),
                // The custom bar owns dragging and double-click, so the
                // framework must not add a second native title bar.
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| Checker::new(window, cx))
            })
            .expect("failed to open the theme checker window");
        });
}

gpui_kit::actions!(
    theme_check,
    [
        CloseWindow,
        ShowLists,
        ShowCompare,
        ShowArchive,
        ShowComponents,
        ShowSamples,
        SampleFile,
        SampleEdit,
        SampleView,
        SampleRun,
        SampleTheme0,
        SampleTheme1,
        SampleTheme2,
        SampleParam0,
        SampleParam1,
        ShowPalette,
        AboutTheme
    ]
);

/// Keep the framework's editing behavior while the family frame owns the look.
fn frameless_input(
    state: &Entity<InputState>,
    id: &'static str,
    label: impl Into<gpui_kit::SharedString>,
) -> Input {
    gpui_kit_theme::controls::frameless_input(state)
        .id(id)
        .aria_label(label)
}

/// The action behind one page entry in the `Вид` menu.
fn page_action(page: Page) -> Box<dyn gpui_kit::Action> {
    match page {
        Page::Lists => Box::new(ShowLists),
        Page::Compare => Box::new(ShowCompare),
        Page::Archive => Box::new(ShowArchive),
        Page::Components => Box::new(ShowComponents),
        Page::Samples => Box::new(ShowSamples),
        Page::Palette => Box::new(ShowPalette),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Lists,
    Compare,
    Archive,
    Components,
    Samples,
    Palette,
}

impl Page {
    const ALL: [Page; 6] = [
        Page::Lists,
        Page::Compare,
        Page::Archive,
        Page::Components,
        Page::Samples,
        Page::Palette,
    ];

    fn label(self) -> &'static str {
        match self {
            Page::Lists => "Списки",
            Page::Compare => "Сравнение",
            Page::Archive => "Архив",
            Page::Components => "Компоненты",
            Page::Samples => "Семплы",
            Page::Palette => "Палитра",
        }
    }

    fn index(self) -> usize {
        match self {
            Page::Lists => 0,
            Page::Compare => 1,
            Page::Archive => 2,
            Page::Components => 3,
            Page::Samples => 4,
            Page::Palette => 5,
        }
    }

    fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Page::Lists)
    }
}

/// Menu entries of one sample card on the Samples page.
fn sample_items(index: usize) -> Vec<&'static str> {
    match index {
        0 => vec!["Новый", "Открыть…", "Сохранить", "Сохранить как…"],
        1 => vec![
            "Отменить",
            "Повторить",
            "Вырезать",
            "Копировать",
            "Вставить",
        ],
        2 => vec!["Панели", "Статус-строка", "Сетка"],
        3 => vec!["Обновить", "Сравнить", "Архив…"],
        4 => vec!["Светлая", "Тёмная", "Системная"],
        _ => vec!["Показывать скрытые", "Группировать по типу"],
    }
}

/// Action behind one plain entry of a sample menu.
fn sample_pick_action(index: usize) -> Box<dyn gpui_kit::Action> {
    match index {
        0 => Box::new(SampleFile),
        1 => Box::new(SampleEdit),
        2 => Box::new(SampleView),
        _ => Box::new(SampleRun),
    }
}

/// Action behind one checked entry of a sample menu.
fn sample_check_action(index: usize, item: usize) -> Box<dyn gpui_kit::Action> {
    match (index, item) {
        (4, 0) => Box::new(SampleTheme0),
        (4, 1) => Box::new(SampleTheme1),
        (4, _) => Box::new(SampleTheme2),
        (5, 0) => Box::new(SampleParam0),
        _ => Box::new(SampleParam1),
    }
}

struct Checker {
    page: Page,
    preference: ThemePreference,
    error: Option<String>,
    /// Parsed once in `new`; every theme switch re-resolves from these.
    documents: Result<ThemeDocuments, String>,
    filter: Entity<InputState>,
    archive_path: Entity<InputState>,
    family_invalid: Entity<InputState>,
    family_button_focus: FocusHandle,
    _family_field_changes: [Subscription; 2],
    include_same: bool,
    only_differences: bool,
    delivery: Option<usize>,
    sample_open: Option<usize>,
    sample_popup: Option<Entity<PopupMenu>>,
    _sample_dismiss: Option<Subscription>,
    sample_checked: Vec<Vec<usize>>,
    sample_picks: Vec<usize>,
    active: bool,
    open_menu: Option<usize>,
    menu_popup: Option<Entity<PopupMenu>>,
    _menu_dismiss: Option<Subscription>,
    sim: tn_view::SimState,
    _appearance: Subscription,
    _activation: Subscription,
}

impl Checker {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Фильтр по имени"));
        let archive_path =
            cx.new(|cx| InputState::new(window, cx).default_value("D:\\Backup\\2026-12-02"));
        let family_invalid =
            cx.new(|cx| InputState::new(window, cx).placeholder("Введите название"));
        let family_field_changes = [&filter, &family_invalid].map(|field| {
            cx.subscribe(field, |_: &mut Self, _, event: &InputEvent, cx| {
                if matches!(
                    event,
                    InputEvent::Change | InputEvent::Focus | InputEvent::Blur
                ) {
                    cx.notify();
                }
            })
        });
        let sim = tn_view::SimState::new(window, cx);

        let weak = cx.entity().downgrade();
        let appearance = window.observe_window_appearance(move |window, cx| {
            let _ = weak.update(cx, |this, cx| {
                if this.preference.follows_system() {
                    this.apply_theme(window, cx);
                    cx.notify();
                }
            });
        });

        // The custom caption has its own inactive state: Explorer steps the
        // active black bar back to the chrome fill and mutes the title.
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            let active = window.is_window_active();
            if this.active != active {
                this.active = active;
                cx.notify();
            }
        });

        let mut this = Self {
            page: Page::Lists,
            preference: ThemePreference::System,
            error: None,
            documents: embedded_documents(),
            filter,
            archive_path,
            family_invalid,
            family_button_focus: cx.focus_handle(),
            _family_field_changes: family_field_changes,
            include_same: true,
            only_differences: false,
            delivery: Some(0),
            sample_open: None,
            sample_popup: None,
            _sample_dismiss: None,
            sample_checked: vec![Vec::new(); 6],
            sample_picks: vec![0; 6],
            active: window.is_window_active(),
            open_menu: None,
            menu_popup: None,
            _menu_dismiss: None,
            sim,
            _appearance: appearance,
            _activation: activation,
        };
        this.apply_theme(window, cx);
        this
    }

    fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.open_menu.is_some() {
            self.open_menu = None;
            self.menu_popup = None;
            self._menu_dismiss = None;
            cx.notify();
        }
    }

    fn open_menu_at(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.page;
        let preference = self.preference.normalize();
        let entity = cx.entity();
        let popup = PopupMenu::build(window, cx, move |menu, window, _| match idx {
            0 => menu
                .menu("Проверить палитру", Box::new(ShowPalette))
                .separator()
                .menu("Закрыть окно", Box::new(CloseWindow)),
            1 => {
                let mut menu = menu;
                for entry in Page::ALL {
                    menu = menu.menu_with_check(entry.label(), entry == page, page_action(entry));
                }
                menu
            }
            2 => {
                let mut menu = menu;
                for &(choice, title) in ThemePreference::options() {
                    let target = entity.clone();
                    menu = menu.item(
                        PopupMenuItem::new(title)
                            .checked(preference == choice)
                            .on_click(window.listener_for(&target, move |this, _, window, cx| {
                                this.set_preference(choice, window, cx);
                            })),
                    );
                }
                menu
            }
            _ => menu.menu("О семейной теме", Box::new(AboutTheme)),
        });
        let focus = popup.read(cx).focus_handle(cx);
        focus.focus(window, cx);
        let popup_id = popup.entity_id();
        let sub = cx.subscribe(&popup, move |this, _, _: &DismissEvent, cx| {
            if this
                .menu_popup
                .as_ref()
                .is_some_and(|current| current.entity_id() == popup_id)
            {
                this.open_menu = None;
                this.menu_popup = None;
                this._menu_dismiss = None;
                cx.notify();
            }
        });
        self.open_menu = Some(idx);
        self.menu_popup = Some(popup);
        self._menu_dismiss = Some(sub);
        cx.notify();
    }

    fn set_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.page == Page::Lists && page != Page::Lists && self.sim.dialog_is_open() {
            self.sim.model.status = "Сначала закройте окно макета".into();
            cx.notify();
            return;
        }
        self.page = page;
        if page == Page::Lists {
            self.sim_focus_initial(window, cx);
        }
        cx.notify();
    }

    fn apply_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.error = match &self.documents {
            Ok(documents) => apply(
                self.preference,
                documents,
                &Overrides::default(),
                Some(&*window),
                cx,
            )
            .err(),
            Err(error) => Some(error.clone()),
        };
    }

    fn set_preference(
        &mut self,
        preference: ThemePreference,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Re-apply even for the same tab: the checker's `System` tab is also a
        // manual "read the OS again" action after an appearance change.
        self.preference = preference;
        self.apply_theme(window, cx);
        cx.notify();
    }

    fn preference_index(&self) -> usize {
        self.preference.index()
    }

    fn preference_label(&self) -> &'static str {
        self.preference.label()
    }

    fn rendered_mode(&self, palette: &Palette) -> &'static str {
        if palette.window.l < 0.5 {
            "тёмная"
        } else {
            "светлая"
        }
    }

    fn menu_row(&self, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let look = roles::title_bar_look(palette, self.active);
        let hover_bg = look.foreground.opacity(0.08);
        let open_bg = look.foreground.opacity(0.14);
        let labels = ["Файл", "Вид", "Тема", "Справка"];

        let mut row = h_flex().flex_none().items_center().gap_0p5();
        for (idx, label) in labels.into_iter().enumerate() {
            let is_open = self.open_menu == Some(idx);
            let mut item = div()
                .id(("titlebar-menu", idx))
                .relative()
                .h(ROW_HEIGHT)
                .px_2()
                .flex()
                .items_center()
                .rounded(px(RADIUS_CONTROL))
                .text_color(look.foreground)
                .hover(|s| s.bg(if is_open { open_bg } else { hover_bg }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        // Меню живёт внутри `TitleBar`: нажатие не должно
                        // начинать перетаскивание окна.
                        window.prevent_default();
                        cx.stop_propagation();
                        if this.open_menu == Some(idx) {
                            this.close_menu(cx);
                        } else {
                            this.open_menu_at(idx, window, cx);
                        }
                    }),
                )
                .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                    if *hovered && this.open_menu.is_some() && this.open_menu != Some(idx) {
                        this.open_menu_at(idx, window, cx);
                    }
                }))
                .child(label);

            if is_open {
                item = item.bg(open_bg);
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
        row
    }

    fn title_bar(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Одна полоса на всю семью: `gpui-kit-theme` собирает её на
        // `gpui_kit::component::TitleBar`, поэтому перетаскивание, кнопки окна
        // и цвета не расходятся с приложениями.
        gpui_kit_theme::title_bar::title_bar(
            palette,
            window,
            IconName::Palette,
            "Семейная тема — проверка",
            Some(self.menu_row(palette, cx).into_any_element()),
        )
    }

    fn page_tabs(&self, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .w_full()
            .h(BAND_HEIGHT)
            .px_2()
            .items_center()
            .gap_2()
            .bg(palette.chrome)
            .border_b_1()
            .border_color(palette.border)
            .child(
                TabBar::new("theme-checker-pages")
                    .underline()
                    .small()
                    .selected_index(self.page.index())
                    .on_click(cx.listener(|this, index, window, cx| {
                        this.set_page(Page::from_index(*index), window, cx);
                    }))
                    .children(Page::ALL.iter().map(|page| Tab::new().label(page.label()))),
            )
            .child(div().flex_1())
            .child(div().w(px(1.)).h(px(18.)).bg(palette.border))
            .child(
                TabBar::new("theme-preference")
                    .segmented()
                    .small()
                    .selected_index(self.preference_index())
                    .on_click(cx.listener(|this, index, window, cx| {
                        this.set_preference(ThemePreference::from_index(*index), window, cx);
                    }))
                    .children(
                        ThemePreference::options()
                            .iter()
                            .map(|(_, title)| Tab::new().label(*title)),
                    ),
            )
    }

    fn footer(&self, palette: &Palette) -> impl IntoElement {
        let report = checks::run(palette);
        let passed = report.checks.iter().filter(|check| check.ok).count();
        let total = report.checks.len();
        let ok = report.ok;

        h_flex()
            .w_full()
            .h(ROW_HEIGHT)
            .px_3()
            .gap_4()
            .items_center()
            .bg(palette.chrome)
            .border_t_1()
            .border_color(palette.border)
            .text_color(palette.text_muted)
            .child(format!("Режим: {}", self.preference_label()))
            .child(format!("Нарисовано: {}", self.rendered_mode(palette)))
            .child(format!("Акцент: {}", to_hex(palette.accent)))
            .child(format!("Текст: {TEXT_REMS:.3} rem"))
            .child(div().flex_1())
            .child(
                div()
                    .text_color(if ok { palette.success } else { palette.danger })
                    .child(format!("Прежние роли: {passed}/{total}")),
            )
            .child(format!("Строка: {ROW_HEIGHT_REMS:.2} rem"))
    }

    fn page_body(
        &self,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.page {
            Page::Lists => self.lists_page(palette, window, cx).into_any_element(),
            Page::Compare => self.compare_page(palette, window, cx).into_any_element(),
            Page::Archive => self.archive_page(palette).into_any_element(),
            Page::Components => self.components_page(palette, window, cx).into_any_element(),
            Page::Samples => self.samples_page(window, cx),
            Page::Palette => self.palette_page(palette).into_any_element(),
        }
    }
}

impl Render for Checker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sim_initialize_focus(window, cx);
        let palette = active_palette(cx);
        // The OS rounds the window corners and draws the window's 1px edge
        // along them (DWM border); the client area only clips its own bands to
        // the same radii, so no square corner sticks out from under the frame.
        let radii = gpui_kit::component::window_corner_radii(window, cx);
        let root = v_flex().relative().size_full();
        // Only the Lists page owns the panel focus scope. Tracking it on the
        // other pages would make that ancestor compete with their input fields.
        let root = if self.page == Page::Lists {
            root.track_focus(&self.sim.focus)
        } else {
            root
        };
        let root = root
            .bg(palette.window)
            .text_color(palette.text)
            .text_body()
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .overflow_hidden();
        let mut root =
            root.on_action(cx.listener(|_, _: &CloseWindow, window, _| window.remove_window()))
                .on_action(cx.listener(|this, _: &ShowLists, window, cx| {
                    this.set_page(Page::Lists, window, cx)
                }))
                .on_action(cx.listener(|this, _: &ShowCompare, window, cx| {
                    this.set_page(Page::Compare, window, cx);
                }))
                .on_action(cx.listener(|this, _: &ShowArchive, window, cx| {
                    this.set_page(Page::Archive, window, cx);
                }))
                .on_action(cx.listener(|this, _: &ShowComponents, window, cx| {
                    this.set_page(Page::Components, window, cx);
                }))
                .on_action(cx.listener(|this, _: &ShowSamples, window, cx| {
                    this.set_page(Page::Samples, window, cx);
                }))
                .on_action(cx.listener(|this, _: &ShowPalette, window, cx| {
                    this.set_page(Page::Palette, window, cx);
                }))
                .on_action(cx.listener(|this, _: &SampleFile, _, cx| {
                    this.note_sample_pick(0, cx);
                }))
                .on_action(cx.listener(|this, _: &SampleEdit, _, cx| {
                    this.note_sample_pick(1, cx);
                }))
                .on_action(cx.listener(|this, _: &SampleView, _, cx| {
                    this.note_sample_pick(2, cx);
                }))
                .on_action(cx.listener(|this, _: &SampleRun, _, cx| {
                    this.note_sample_pick(3, cx);
                }))
                .on_action(cx.listener(|this, _: &SampleTheme0, _, cx| {
                    this.toggle_sample_check(4, 0, cx);
                }))
                .on_action(cx.listener(|this, _: &SampleTheme1, _, cx| {
                    this.toggle_sample_check(4, 1, cx);
                }))
                .on_action(cx.listener(|this, _: &SampleTheme2, _, cx| {
                    this.toggle_sample_check(4, 2, cx);
                }))
                .on_action(cx.listener(|this, _: &SampleParam0, _, cx| {
                    this.toggle_sample_check(5, 0, cx);
                }))
                .on_action(cx.listener(|this, _: &SampleParam1, _, cx| {
                    this.toggle_sample_check(5, 1, cx);
                }))
                .on_action(cx.listener(|this, _: &AboutTheme, window, cx| {
                    this.set_page(Page::Palette, window, cx);
                }))
                .child(self.title_bar(&palette, window, cx))
                .child(self.page_tabs(&palette, cx));

        if let Some(error) = self.error.clone() {
            root = root.child(Alert::error("theme-apply-error", error).banner());
        }

        let root = root
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(self.page_body(&palette, window, cx)),
            )
            .child(self.footer(&palette));
        if self.page == Page::Lists {
            root.children(self.sim_layer(&palette, window, cx))
        } else {
            root
        }
    }
}

// ---------------------------------------------------------------------------
// Shared sample data and small elements
// ---------------------------------------------------------------------------

const fn look(cursor: bool, marked: bool, hover: bool, active: bool) -> RowLook {
    RowLook {
        cursor,
        marked,
        hover,
        active,
    }
}

#[derive(Clone, Copy)]
struct SampleRow {
    id: &'static str,
    name: &'static str,
    size: &'static str,
    date: &'static str,
    folder: bool,
    look: RowLook,
}

const STATE_ROWS: &[SampleRow] = &[
    SampleRow {
        id: "family-row-normal",
        name: "normal — обычная строка",
        size: "12,4 КБ",
        date: "02.12.2026 11:00",
        folder: false,
        look: look(false, false, false, true),
    },
    SampleRow {
        id: "family-row-hover",
        name: "hover — курсор мыши",
        size: "8,1 КБ",
        date: "02.12.2026 11:01",
        folder: false,
        look: look(false, false, true, true),
    },
    SampleRow {
        id: "family-row-marked",
        name: "marked — отметка без курсора",
        size: "22,7 КБ",
        date: "02.12.2026 11:02",
        folder: false,
        look: look(false, true, false, true),
    },
    SampleRow {
        id: "family-row-marked-hover",
        name: "marked + hover — отметка и наведение",
        size: "22,7 КБ",
        date: "02.12.2026 11:02",
        folder: false,
        look: look(false, true, true, true),
    },
    SampleRow {
        id: "family-row-inactive",
        name: "cursor_inactive — неактивная панель",
        size: "3,9 КБ",
        date: "02.12.2026 11:03",
        folder: false,
        look: look(true, false, false, false),
    },
    SampleRow {
        id: "family-row-inactive-marked",
        name: "cursor_inactive + marked — отметка под курсором",
        size: "3,9 КБ",
        date: "02.12.2026 11:03",
        folder: false,
        look: look(true, true, false, false),
    },
    SampleRow {
        id: "family-row-active",
        name: "cursor_active — активная панель",
        size: "5,6 КБ",
        date: "02.12.2026 11:04",
        folder: false,
        look: look(true, false, false, true),
    },
    SampleRow {
        id: "family-row-active-marked",
        name: "cursor_active + marked — отметка под курсором",
        size: "5,6 КБ",
        date: "02.12.2026 11:04",
        folder: false,
        look: look(true, true, false, true),
    },
];

fn separator(palette: &Palette) -> impl IntoElement {
    div()
        .w(px(6.))
        .h_full()
        .flex_shrink_0()
        .flex()
        .justify_center()
        .child(div().w(px(1.)).h_full().bg(palette.border))
}

fn section_title(title: &'static str, palette: &Palette) -> impl IntoElement {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.text)
        .child(title)
}

fn hint(text: impl Into<String>, palette: &Palette) -> impl IntoElement {
    div().text_color(palette.text_muted).child(text.into())
}

impl Checker {
    fn sample_row(&self, row: &SampleRow, palette: &Palette) -> impl IntoElement {
        let fill = list::row_background(row.look, palette);
        let text = list::row_foreground(row.look, palette);
        let name = list::row_name_foreground(row.look, palette);
        let icon_name = if row.folder {
            IconName::Folder
        } else {
            IconName::File
        };
        let icon_color = if row.look.cursor {
            text
        } else if row.folder {
            roles::folder_icon(palette)
        } else {
            roles::file_icon(palette)
        };
        let metadata = if row.look.cursor {
            text
        } else {
            palette.text_muted
        };

        h_flex()
            .id(row.id)
            .w_full()
            .h(ROW_HEIGHT)
            .items_center()
            .px_1()
            .bg(fill)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .child(Icon::new(icon_name).small().text_color(icon_color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(name)
                            .child(row.name),
                    ),
            )
            .child(
                div()
                    .w_20()
                    .flex_shrink_0()
                    .text_right()
                    .text_color(metadata)
                    .child(row.size),
            )
            .child(
                div()
                    .w_32()
                    .flex_shrink_0()
                    .text_right()
                    .text_color(metadata)
                    .child(row.date),
            )
    }

    fn compare_page(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let selection = palette.framework_selection.unwrap_or(palette.row_selected);
        let filter_focus = self.filter.read(cx).focus_handle(cx).clone();
        let filter_focused = filter_focus.is_focused(window);

        v_flex()
            .size_full()
            .min_h_0()
            .p_2()
            .gap_2()
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .bg(palette.content)
                    .border_1()
                    .border_color(palette.border)
                    .rounded(px(RADIUS_SURFACE))
                    .overflow_hidden()
                    .child(
                        h_flex()
                            .w_full()
                            .h(BAND_HEIGHT)
                            .px_2()
                            .items_center()
                            .gap_2()
                            .bg(palette.chrome)
                            .border_b_1()
                            .border_color(palette.border)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Сравнение: D:\\Projects → E:\\Backup"),
                            )
                            .child(controls::action_button("compare-check", "Проверить"))
                            .child(
                                controls::action_button("compare-sync", "Синхронизировать")
                                    .primary(),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .h(BAND_HEIGHT)
                            .px_2()
                            .items_center()
                            .gap_3()
                            .bg(palette.chrome)
                            .border_b_1()
                            .border_color(palette.border)
                            .child(
                                controls::field_frame(
                                    palette,
                                    filter_focused,
                                    false,
                                    frameless_input(
                                        &self.filter,
                                        "compare-filter",
                                        "Фильтр по имени",
                                    ),
                                )
                                .w_64()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    move |_, window, cx| {
                                        window.prevent_default();
                                        filter_focus.focus(window, cx);
                                    },
                                ),
                            )
                            .child(
                                Checkbox::new("include-same")
                                    .small()
                                    .label("Показывать совпадающие")
                                    .checked(self.include_same)
                                    .on_change(cx.listener(|this, checked, _, cx| {
                                        this.include_same = *checked;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Switch::new("only-differences")
                                    .label("Только отличия")
                                    .small()
                                    .checked(self.only_differences)
                                    .on_change(cx.listener(|this, checked, _, cx| {
                                        this.only_differences = *checked;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(compare_head(palette))
                    .child(compare_row(
                        0,
                        "photo_2026-12-02_09-14-22.jpg",
                        "новый",
                        IconName::CircleCheck,
                        palette.success,
                        "—",
                        "4,8 МБ",
                        "+4,8 МБ",
                        false,
                        selection,
                        palette,
                    ))
                    .child(compare_row(
                        1,
                        "settings.json",
                        "изменён",
                        IconName::TriangleAlert,
                        palette.warning,
                        "2,1 КБ",
                        "2,3 КБ",
                        "+204 Б",
                        false,
                        selection,
                        palette,
                    ))
                    .child(compare_row(
                        2,
                        "archive.7z",
                        "совпадает",
                        IconName::Check,
                        palette.text_muted,
                        "186 МБ",
                        "186 МБ",
                        "0",
                        true,
                        selection,
                        palette,
                    ))
                    .child(compare_row(
                        3,
                        "old-backup",
                        "пропал",
                        IconName::CircleX,
                        palette.danger,
                        "1,2 ГБ",
                        "—",
                        "−1,2 ГБ",
                        false,
                        selection,
                        palette,
                    ))
                    .child(compare_row(
                        4,
                        "theme-dark.json",
                        "перемещён",
                        IconName::Info,
                        palette.info,
                        "—",
                        "493 Б",
                        "493 Б",
                        false,
                        selection,
                        palette,
                    ))
                    .child(compare_row(
                        5,
                        "theme-light.json",
                        "совпадает",
                        IconName::Check,
                        palette.text_muted,
                        "493 Б",
                        "493 Б",
                        "0",
                        false,
                        selection,
                        palette,
                    ))
                    .child(compare_row(
                        6,
                        "backup-2026-11-28.7z",
                        "совпадает",
                        IconName::Check,
                        palette.text_muted,
                        "2,4 ГБ",
                        "2,4 ГБ",
                        "0",
                        false,
                        selection,
                        palette,
                    ))
                    .child(compare_row(
                        7,
                        "icons",
                        "новый",
                        IconName::CircleCheck,
                        palette.success,
                        "—",
                        "1,2 МБ",
                        "+1,2 МБ",
                        false,
                        selection,
                        palette,
                    ))
                    .child(compare_row(
                        8,
                        "cache/index.bin",
                        "изменён",
                        IconName::TriangleAlert,
                        palette.warning,
                        "48 МБ",
                        "52 МБ",
                        "+4,0 МБ",
                        false,
                        selection,
                        palette,
                    ))
                    .child(compare_row(
                        9,
                        "notes.md",
                        "пропал",
                        IconName::CircleX,
                        palette.danger,
                        "18 КБ",
                        "—",
                        "−18 КБ",
                        false,
                        selection,
                        palette,
                    ))
                    .child(compare_row(
                        10,
                        "photos/2026-12-01",
                        "совпадает",
                        IconName::Check,
                        palette.text_muted,
                        "1,1 ГБ",
                        "1,1 ГБ",
                        "0",
                        false,
                        selection,
                        palette,
                    ))
                    .child(
                        h_flex()
                            .w_full()
                            .h(ROW_HEIGHT)
                            .px_2()
                            .items_center()
                            .justify_between()
                            .bg(palette.chrome)
                            .border_t_1()
                            .border_color(palette.border)
                            .text_color(palette.text_muted)
                            .child("11 записей · 4 отличия · 2 новых")
                            .child("Проверено 02.12.2026 11:04"),
                    ),
            )
            .child(self.diff_panel(palette))
    }

    fn diff_panel(&self, palette: &Palette) -> impl IntoElement {
        v_flex()
            .h_56()
            .flex_shrink_0()
            .bg(palette.content)
            .border_1()
            .border_color(palette.border)
            .rounded(px(RADIUS_SURFACE))
            .overflow_hidden()
            .child(
                h_flex()
                    .w_full()
                    .h(PANE_HEADER_HEIGHT)
                    .px_2()
                    .items_center()
                    .gap_2()
                    .bg(palette.chrome)
                    .border_b_1()
                    .border_color(palette.border)
                    .child(
                        Icon::new(IconName::File)
                            .small()
                            .text_color(palette.text_muted),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("settings.json"),
                    )
                    .child(hint("+1 −1", palette)),
            )
            .child(diff_line(
                palette,
                "12",
                "12",
                " ",
                "  \"theme\": \"system\",",
                DiffKind::Context,
            ))
            .child(diff_line(
                palette,
                "13",
                "13",
                "−",
                "  \"scale\": 1.0,",
                DiffKind::Removed,
            ))
            .child(diff_line(
                palette,
                " ",
                "14",
                "+",
                "  \"scale\": 1.25,",
                DiffKind::Added,
            ))
            .child(diff_line(
                palette,
                "14",
                "15",
                " ",
                "  \"font\": \"Segoe UI\",",
                DiffKind::Context,
            ))
            .child(diff_line(
                palette,
                "15",
                "16",
                "−",
                "  \"radius\": 6",
                DiffKind::Removed,
            ))
            .child(diff_line(
                palette,
                " ",
                "17",
                "+",
                "  \"radius\": 4",
                DiffKind::Added,
            ))
    }

    fn archive_page(&self, palette: &Palette) -> impl IntoElement {
        h_flex()
            .size_full()
            .min_h_0()
            .child(self.archive_tree(palette))
            .child(separator(palette))
            .child(self.archive_list(palette))
            .child(separator(palette))
            .child(self.properties_panel(palette))
    }

    fn archive_tree(&self, palette: &Palette) -> impl IntoElement {
        v_flex()
            .w_56()
            .h_full()
            .flex_shrink_0()
            .bg(palette.chrome)
            .child(
                h_flex()
                    .w_full()
                    .h(PANE_HEADER_HEIGHT)
                    .px_2()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(palette.border)
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Содержимое архива"),
                    )
                    .child(hint("7z", palette)),
            )
            .child(tree_row("backup-2026-12-02.7z", 0, false, true, palette))
            .child(tree_row("photos", 1, true, false, palette))
            .child(tree_row("2026-12-02", 2, false, false, palette))
            .child(tree_row("2026-11-28", 2, false, false, palette))
            .child(tree_row("documents", 1, true, false, palette))
            .child(tree_row("contracts", 2, false, false, palette))
            .child(tree_row("invoices", 2, false, false, palette))
            .child(tree_row("settings.json", 1, false, false, palette))
            .child(tree_row("manifest.txt", 1, false, false, palette))
            .child(div().flex_1())
            .child(
                h_flex()
                    .w_full()
                    .h(ROW_HEIGHT)
                    .px_2()
                    .items_center()
                    .border_t_1()
                    .border_color(palette.border)
                    .text_color(palette.text_muted)
                    .child("44 объекта · 186 МБ"),
            )
    }

    fn archive_list(&self, palette: &Palette) -> impl IntoElement {
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(palette.content)
            .child(
                h_flex()
                    .w_full()
                    .h(BAND_HEIGHT)
                    .px_2()
                    .items_center()
                    .gap_2()
                    .bg(palette.chrome)
                    .border_b_1()
                    .border_color(palette.border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("backup-2026-12-02.7z"),
                    )
                    .child(controls::action_button("archive-test", "Тест"))
                    .child(controls::action_button("archive-add", "Добавить"))
                    .child(controls::action_button("archive-extract", "Извлечь").primary()),
            )
            .child(
                h_flex()
                    .w_full()
                    .h(ROW_HEIGHT)
                    .px_2()
                    .items_center()
                    .bg(palette.chrome)
                    .border_b_1()
                    .border_color(palette.border)
                    .text_color(palette.text_muted)
                    .child(div().flex_1().child("Имя"))
                    .child(div().w_20().text_right().child("Размер"))
                    .child(div().w_20().text_right().child("Упакован"))
                    .child(div().w_24().text_right().child("Метод")),
            )
            .child(
                v_flex().flex_1().min_h_0().children(
                    [
                        (
                            "photos/2026-12-02/IMG_0142.jpg",
                            "4,8 МБ",
                            "4,6 МБ",
                            "LZMA2",
                        ),
                        (
                            "photos/2026-12-02/IMG_0143.jpg",
                            "5,1 МБ",
                            "4,9 МБ",
                            "LZMA2",
                        ),
                        (
                            "photos/2026-11-28/IMG_0139.jpg",
                            "4,2 МБ",
                            "4,0 МБ",
                            "LZMA2",
                        ),
                        (
                            "photos/2026-11-28/IMG_0140.jpg",
                            "4,4 МБ",
                            "4,2 МБ",
                            "LZMA2",
                        ),
                        ("documents/contracts/2026.pdf", "1,8 МБ", "1,6 МБ", "LZMA2"),
                        ("documents/contracts/2025.pdf", "1,5 МБ", "1,3 МБ", "LZMA2"),
                        ("documents/invoices/dec.xlsx", "214 КБ", "96 КБ", "LZMA2"),
                        ("documents/invoices/nov.xlsx", "198 КБ", "88 КБ", "LZMA2"),
                        ("documents/notes.md", "6,4 КБ", "2,1 КБ", "LZMA2"),
                        ("documents/readme.txt", "2,8 КБ", "1,4 КБ", "LZMA2"),
                        ("settings.json", "2,3 КБ", "1,1 КБ", "LZMA2"),
                        ("manifest.txt", "1,2 КБ", "604 Б", "Copy"),
                    ]
                    .iter()
                    .enumerate()
                    .map(|(index, (name, size, packed, method))| {
                        archive_row(palette, index, name, size, packed, method, index == 1)
                    }),
                ),
            )
            .child(
                h_flex()
                    .w_full()
                    .h(ROW_HEIGHT)
                    .px_2()
                    .items_center()
                    .justify_between()
                    .bg(palette.chrome)
                    .border_t_1()
                    .border_color(palette.border)
                    .text_color(palette.text_muted)
                    .child("12 из 44 · 3,2 % архива")
                    .child("CRC 9F2A11C4"),
            )
    }

    fn properties_panel(&self, palette: &Palette) -> impl IntoElement {
        v_flex()
            .w_72()
            .h_full()
            .flex_shrink_0()
            .bg(palette.panel)
            .child(
                h_flex()
                    .w_full()
                    .h(PANE_HEADER_HEIGHT)
                    .px_2()
                    .items_center()
                    .border_b_1()
                    .border_color(palette.border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("IMG_0143.jpg"),
                    )
                    .child(
                        Icon::new(IconName::Info)
                            .small()
                            .text_color(palette.text_muted),
                    ),
            )
            .child(
                v_flex()
                    .p_2()
                    .gap_0()
                    .child(property_group("Система", palette))
                    .child(property_row("Тип", "JPEG, 4032 × 3024", palette))
                    .child(property_row("Размер", "5,1 МБ", palette))
                    .child(property_row("Изменён", "02.12.2026 09:14", palette))
                    .child(property_row("Создан", "01.12.2026 22:40", palette))
                    .child(property_row("Атрибуты", "A", palette))
                    .child(property_group("Менеджер", palette))
                    .child(property_row("В архиве", "photos/2026-12-02/", palette))
                    .child(property_row("Упакован", "4,9 МБ", palette))
                    .child(property_row("Метод", "LZMA2, 16 МБ", palette))
                    .child(property_row("CRC32", "9F2A11C4", palette)),
            )
            .child(div().flex_1())
            .child(
                v_flex()
                    .p_2()
                    .gap_1()
                    .border_t_1()
                    .border_color(palette.border)
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_color(palette.text).child("Упаковка"))
                            .child(hint("62 %", palette)),
                    )
                    .child(
                        // This static sample deliberately retains its fixed-width
                        // fill; it is not a live 62% progress calculation.
                        controls::progress_track(
                            div()
                                .w_40()
                                .h_full()
                                .bg(palette.accent)
                                .rounded(px(RADIUS_CONTROL)),
                        )
                        .h_1p5()
                        .bg(palette.control),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .h(ROW_HEIGHT)
                    .px_2()
                    .items_center()
                    .border_t_1()
                    .border_color(palette.border)
                    .text_color(palette.text_muted)
                    .child("Свойства только для чтения"),
            )
    }

    fn samples_page(&self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = active_palette(cx);
        let intro = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child("Семплы с настоящими меню — те же паттерны, что в тайтлбаре чекера.")
            .child(
                div().text_color(palette.text_muted).child(
                    "Клик по кнопке открывает меню, наведение на соседнюю кнопку переключает открытое меню; выбор отмечается галочкой, Esc или клик мимо закрывает. Открытое меню живёт в deferred-слое поверх страницы, как в настоящем приложении.",
                ),
            );

        let menus = div()
            .flex()
            .flex_wrap()
            .gap(px(16.))
            .items_start()
            .child(self.sample_card(0, "Файл", cx))
            .child(self.sample_card(1, "Правка", cx))
            .child(self.sample_card(2, "Вид", cx))
            .child(self.sample_card(3, "Действия", cx));

        let checks = div()
            .flex()
            .flex_wrap()
            .gap(px(16.))
            .items_start()
            .child(self.sample_card(4, "Темы", cx))
            .child(self.sample_card(5, "Параметры", cx));

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(intro)
            .child(menus)
            .child(checks)
            .into_any_element()
    }

    fn sample_card(&self, index: usize, title: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let palette = active_palette(cx);
        let open = self.sample_open == Some(index);
        let note = if index >= 4 {
            let labels = sample_items(index);
            let picked: Vec<&str> = self.sample_checked[index]
                .iter()
                .filter_map(|item| labels.get(*item).copied())
                .collect();
            if picked.is_empty() {
                "ничего не отмечено".to_string()
            } else {
                format!("отмечено: {}", picked.join(", "))
            }
        } else if self.sample_picks[index] > 0 {
            format!("выбрано действий: {}", self.sample_picks[index])
        } else {
            "пока ничего не выбрано".to_string()
        };

        let mut button = div()
            .id(("sample-menu", index))
            .relative()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_sample_menu(index, window, cx);
            }))
            .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                if *hovered && this.sample_open.is_some() && this.sample_open != Some(index) {
                    this.open_sample_menu(index, window, cx);
                }
            }))
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(6.))
            .border_1()
            .border_color(palette.border)
            .text_color(palette.text)
            .bg(if open {
                palette.control_hover
            } else {
                palette.control
            })
            .child(title)
            .child(
                div()
                    .text_color(palette.text_muted)
                    .child(if open { "▴" } else { "▾" }),
            );

        if open {
            if let Some(popup) = self.sample_popup.as_ref() {
                button = button.child(div().absolute().left_0().top_full().child(
                    anchored().snap_to_window_with_margin(px(8.)).child(
                        deferred(div().occlude().pt(px(2.)).child(popup.clone())).with_priority(1),
                    ),
                ));
            }
        }

        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(button)
            .child(hint(note, &palette))
            .into_any_element()
    }

    fn close_sample_menu(&mut self, cx: &mut Context<Self>) {
        if self.sample_open.is_some() {
            self.sample_open = None;
            self.sample_popup = None;
            self._sample_dismiss = None;
            cx.notify();
        }
    }

    fn open_sample_menu(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.sample_open == Some(index) {
            self.close_sample_menu(cx);
            return;
        }
        let checked = self.sample_checked[index].clone();
        let popup = PopupMenu::build(window, cx, move |menu, _, _| {
            let mut menu = menu;
            for (item, label) in sample_items(index).into_iter().enumerate() {
                if index >= 4 {
                    menu = menu.menu_with_check(
                        label,
                        checked.contains(&item),
                        sample_check_action(index, item),
                    );
                } else {
                    menu = menu.menu(label, sample_pick_action(index));
                }
                // Separators mirror the titlebar menus: after «Открыть…» in
                // Файл, after «Повторить» in Правка, before «Архив…» in
                // Действия.
                if matches!((index, item), (0, 1) | (1, 1) | (3, 1)) {
                    menu = menu.separator();
                }
            }
            menu
        });
        let focus = popup.read(cx).focus_handle(cx);
        focus.focus(window, cx);
        let popup_id = popup.entity_id();
        let sub = cx.subscribe(&popup, move |this, _, _: &DismissEvent, cx| {
            if this
                .sample_popup
                .as_ref()
                .is_some_and(|current| current.entity_id() == popup_id)
            {
                this.sample_open = None;
                this.sample_popup = None;
                this._sample_dismiss = None;
                cx.notify();
            }
        });
        self.sample_open = Some(index);
        self.sample_popup = Some(popup);
        self._sample_dismiss = Some(sub);
        cx.notify();
    }

    fn note_sample_pick(&mut self, index: usize, cx: &mut Context<Self>) {
        self.sample_picks[index] += 1;
        cx.notify();
    }

    fn toggle_sample_check(&mut self, index: usize, item: usize, cx: &mut Context<Self>) {
        let picked = &mut self.sample_checked[index];
        if let Some(position) = picked.iter().position(|entry| *entry == item) {
            picked.remove(position);
        } else {
            picked.push(item);
        }
        cx.notify();
    }

    fn components_page(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let list_report = checks::run(palette);
        v_flex()
            .size_full()
            .min_h_0()
            .id("components-scroll")
            .overflow_y_scroll()
            .child(
                v_flex()
                    .w_full()
                    .p_3()
                    .gap_3()
                    .child(self.component_buttons(palette))
                    .child(self.component_menu_preview(palette, cx))
                    .child(
                        h_flex()
                            .items_start()
                            .gap_3()
                            .child(self.component_fields(palette, window, cx))
                            .child(self.component_choices(palette)),
                    )
                    .child(self.component_feedback(palette))
                    .child(self.rows_section(palette))
                    .child(self.checks_section(palette, &list_report, "Проверки палитры и строк")),
            )
    }

    fn component_buttons(&self, palette: &Palette) -> impl IntoElement {
        let focus = self.family_button_focus.clone();
        let disabled_focus = self.family_button_focus.clone();
        let card = controls::section_card(palette).gap_3();

        card.child(section_title("Кнопки", palette))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        controls::action_button("c-primary", "Primary")
                            .primary()
                            .on_click(|_, window, cx| open_sample_dialog(window, cx)),
                    )
                    .child(controls::action_button("c-default", "Обычная (outline)"))
                    .child(controls::action_button("c-danger", "Danger").danger())
                    .child(controls::action_button("c-warning", "Warning").warning())
                    .child(controls::action_button("c-success", "Success").success())
                    .child(controls::action_button("c-info", "Info").info()),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        controls::action_button("c-primary-outline", "Primary outline")
                            .primary()
                            .outline(),
                    )
                    .child(
                        controls::action_button("c-danger-outline", "Danger outline")
                            .danger()
                            .outline(),
                    )
                    .child(controls::action_button("c-ghost", "Ghost").ghost())
                    .child(controls::action_button("c-text", "Text").text())
                    .child(controls::toggle_look(
                        controls::action_button("c-toggle-on", "Тумблер вкл"),
                        true,
                    )),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(controls::action_button("c-disabled", "Disabled").disabled(true))
                    .child(controls::action_button("c-loading", "Loading").loading(true))
                    .child(controls::action_button("c-icon", "С иконкой").icon(IconName::Search))
                    .child(
                        controls::icon_button("c-icon-only", IconName::Settings2)
                            .ghost()
                            .accessibility_label("Настройки")
                            .tooltip("Настройки"),
                    )
                    .child(
                        controls::action_button("c-dialog", "Диалог…")
                            .outline()
                            .on_click(|_, window, cx| open_sample_dialog(window, cx)),
                    ),
            )
            .child(section_title("Семейные кнопки", palette))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        controls::dialog_button("family-primary", "Основная")
                            .primary()
                            .on_click(|_, window, cx| open_sample_dialog(window, cx)),
                    )
                    .child(controls::dialog_button("family-outline", "Обычная").outline())
                    .child(controls::dialog_button("family-danger", "Опасная").danger())
                    .child(
                        controls::dialog_button("family-disabled", "Неактивна")
                            .outline()
                            .disabled(true)
                            .on_click(move |_, window, cx| disabled_focus.focus(window, cx)),
                    )
                    .child(
                        controls::dialog_button("family-focus", "Фокус")
                            .outline()
                            .track_focus(&self.family_button_focus)
                            .on_click(move |_, window, cx| focus.focus(window, cx)),
                    )
                    .child(
                        controls::text_button("family-text", "По содержимому")
                            .outline()
                            .on_click(|_, window, cx| open_sample_dialog(window, cx)),
                    )
                    .child(
                        controls::icon_button("family-icon", IconName::Settings2)
                            .ghost()
                            .accessibility_label("Открыть пример диалога")
                            .tooltip("Открыть пример диалога")
                            .on_click(|_, window, cx| open_sample_dialog(window, cx)),
                    )
                    .child(
                        controls::toggle_look(
                            controls::icon_button("family-icon-toggle", IconName::CircleCheck),
                            true,
                        )
                        .accessibility_label("Активный тумблер")
                        .tooltip("Активный тумблер"),
                    )
                    .child(
                        controls::icon_button("family-icon-disabled", IconName::Settings2)
                            .ghost()
                            .accessibility_label("Настройки недоступны")
                            .disabled(true)
                            .on_click(|_, window, cx| open_sample_dialog(window, cx)),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .border_1()
                    .border_color(palette.border)
                    .rounded(px(RADIUS_CONTROL))
                    .overflow_hidden()
                    .children(
                        [
                            "F3 Просмотр",
                            "F4 Правка",
                            "F5 Копировать",
                            "F6 Переместить",
                            "F7 Каталог",
                            "F8 Удалить",
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(index, label)| {
                            controls::bar_flex_button(("family-fbar", index), label)
                                .when(index < 5, |this| {
                                    this.border_r_1().border_color(palette.border)
                                })
                                .text_color(palette.text)
                        }),
                    ),
            )
            .child(hint(
                "Нажмите «Фокус» или перейдите к кнопке клавишей Tab.",
                palette,
            ))
    }

    fn component_menu_preview(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sections = [
            ("files", "Файлы"),
            ("mark", "Выделение"),
            ("view", "Вид"),
            ("help", "Справка"),
        ];
        let section_x = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let bar = theme_menu::menu_bar(
            &sections,
            &["help"],
            Some(0),
            false,
            palette.text,
            palette,
            section_x,
            cx,
            |_, _, _, _| {},
            |_, _, _| {},
        );
        let items = vec![
            theme_menu::DropdownItem::new("Свойства…")
                .shortcut(Some("Alt+Enter"))
                .selected(true)
                .item(Some(0)),
            theme_menu::DropdownItem::new("Текущая тема")
                .marked(true)
                .item(Some(1)),
            theme_menu::DropdownItem::separator(),
            theme_menu::DropdownItem::new("Комментарий к файлу…").missing(true),
            theme_menu::DropdownItem::new("Переименовать")
                .shortcut(Some("Shift+F6"))
                .item(Some(2)),
        ];
        let popup_h = theme_menu::dropdown_height(&items, theme_menu::dropdown_row_px(15.0)) + 16.0;
        let popup = theme_menu::dropdown(
            items,
            8.0,
            4.0,
            palette,
            None,
            cx,
            |_, _, _| {},
            |_, _, _, _| {},
        );
        controls::section_card(palette)
            .gap_2()
            .child(section_title(
                "Семейное меню (полоса и раскрывашка)",
                palette,
            ))
            .child(
                div()
                    .border_1()
                    .border_color(palette.border)
                    .rounded(px(RADIUS_CONTROL))
                    .overflow_hidden()
                    .child(bar)
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(popup_h))
                            .bg(palette.content)
                            .child(popup),
                    ),
            )
    }

    fn component_fields(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let normal_focused = self.filter.read(cx).focus_handle(cx).is_focused(window);
        let invalid_focused = self
            .family_invalid
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        let invalid = self.family_invalid.read(cx).value().trim().is_empty();
        let invalid_label = if invalid {
            "Название, ошибка: введите название"
        } else {
            "Название"
        };
        controls::section_card(palette)
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(section_title("Поля ввода", palette))
            .child("Обычное поле:")
            .child(controls::field_frame(
                palette,
                normal_focused,
                false,
                frameless_input(&self.filter, "family-field-normal", "Фильтр по имени"),
            ))
            .child("Неактивное поле:")
            .child(controls::field_frame(
                palette,
                false,
                false,
                frameless_input(&self.archive_path, "family-field-disabled", "Путь архива")
                    .disabled(true),
            ))
            .child("Обязательное поле:")
            .child(controls::field_frame(
                palette,
                invalid_focused,
                invalid,
                frameless_input(&self.family_invalid, "family-field-invalid", invalid_label),
            ))
            .children(invalid.then(|| {
                div()
                    .id("family-field-error")
                    .role(gpui_kit::Role::Alert)
                    .aria_label("Ошибка: введите название")
                    .text_color(palette.danger)
                    .child("Ошибка: введите название")
            }))
            .child(
                Checkbox::new("field-remember")
                    .small()
                    .label("Запомнить выбор")
                    .checked(self.include_same)
                    .on_change(cx.listener(|this, checked, _, cx| {
                        this.include_same = *checked;
                        cx.notify();
                    })),
            )
            .child(
                Switch::new("field-only-differences")
                    .label("Скрыть совпадающие")
                    .small()
                    .checked(self.only_differences)
                    .on_change(cx.listener(|this, checked, _, cx| {
                        this.only_differences = *checked;
                        cx.notify();
                    })),
            )
            .child(
                RadioGroup::new("field-delivery")
                    .children(["Сразу", "По расписанию", "Вручную"])
                    .selected_index(self.delivery)
                    .on_change(cx.listener(|this, value, _, cx| {
                        this.delivery = Some(*value);
                        cx.notify();
                    })),
            )
    }

    fn component_choices(&self, palette: &Palette) -> impl IntoElement {
        controls::section_card(palette)
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(section_title("Состояния", palette))
            .child(
                h_flex()
                    .h(ROW_HEIGHT)
                    .gap_2()
                    .items_center()
                    .child(Icon::new(IconName::CircleCheck).small().text_color(palette.success))
                    .child(div().text_color(palette.success).child("Успех"))
                    .child(hint("файл записан", palette)),
            )
            .child(
                h_flex()
                    .h(ROW_HEIGHT)
                    .gap_2()
                    .items_center()
                    .child(Icon::new(IconName::TriangleAlert).small().text_color(palette.warning))
                    .child(div().text_color(palette.warning).child("Предупреждение"))
                    .child(hint("файл изменён на диске", palette)),
            )
            .child(
                h_flex()
                    .h(ROW_HEIGHT)
                    .gap_2()
                    .items_center()
                    .child(Icon::new(IconName::CircleX).small().text_color(palette.danger))
                    .child(div().text_color(palette.danger).child("Ошибка"))
                    .child(hint("нет доступа к папке", palette)),
            )
            .child(
                h_flex()
                    .h(ROW_HEIGHT)
                    .gap_2()
                    .items_center()
                    .child(Icon::new(IconName::Info).small().text_color(palette.info))
                    .child(div().text_color(palette.info).child("Сведения"))
                    .child(hint("копирование завершено", palette)),
            )
            .child(div().h_2())
            .child(section_title("Плотность", palette))
            .child(
                h_flex()
                    .h(ROW_HEIGHT)
                    .gap_3()
                    .items_center()
                    .child(
                        div()
                            .px_2()
                            .bg(palette.control)
                            .border_1()
                            .border_color(palette.border)
                            .rounded(px(RADIUS_CONTROL))
                            .child("control"),
                    )
                    .child(hint(
                        format!("ROW_HEIGHT {ROW_HEIGHT_REMS:.2} rem · RADIUS {RADIUS_CONTROL}/{RADIUS_SURFACE}"),
                        palette,
                    )),
            )
    }

    fn component_feedback(&self, palette: &Palette) -> impl IntoElement {
        controls::section_card(palette)
            .gap_2()
            .child(section_title("Слои и обратная связь", palette))
            .child(hint(
                "Модальный слой открывается кнопкой «Диалог…» в разделе «Кнопки»: \
                 панель, периметр в border и затемнение overlay.",
                palette,
            ))
            .child(section_title("Семейная полоса хода", palette))
            .children(
                [
                    ("family-progress-empty", "Начало", 0_u8),
                    ("family-progress-partial", "В работе", 55_u8),
                    ("family-progress-complete", "Готово", 100_u8),
                ]
                .into_iter()
                .map(|(id, label, percent)| {
                    v_flex()
                        .gap_1()
                        .child(
                            h_flex()
                                .justify_between()
                                .text_color(palette.text_muted)
                                .child(label)
                                .child(format!("{percent}%")),
                        )
                        .child(
                            controls::progress_bar(palette, f32::from(percent) / 100.)
                                .id(id)
                                .role(gpui_kit::Role::ProgressIndicator)
                                .aria_label(label)
                                .aria_min_numeric_value(0.)
                                .aria_max_numeric_value(100.)
                                .aria_numeric_value(f64::from(percent)),
                        )
                }),
            )
            .child(Alert::info(
                "c-info-alert",
                "Семейная тема установлена: поверхности и акцент взяты у системы.",
            ))
            .child(Alert::warning(
                "c-warning-alert",
                "Файл изменён на диске. Перечитайте панель перед копированием.",
            ))
            .child(Alert::error(
                "c-error-alert",
                "Нет доступа к E:\\Backup. Проверьте права и повторите.",
            ))
    }

    fn rows_section(&self, palette: &Palette) -> impl IntoElement {
        controls::section_card(palette).gap_1()
            .child(section_title("Строки: пять состояний и сочетания", palette))
            .child(hint(
                "Активный курсор — акцент, неактивный — акцент с прозрачностью 0,35. Отметка вне курсора окрашивает имя, без полоски.",
                palette,
            ))
            .child(hint(
                "Цвет отметки под курсором задаёт тема; ниже показаны контраст и отличие от обычного имени. Цветовой признак требуется проверить глазами.",
                palette,
            ))
            .child(
                v_flex()
                    .mt_2()
                    .bg(palette.content)
                    .border_1()
                    .border_color(palette.border)
                    .children(STATE_ROWS.iter().map(|row| self.sample_row(row, palette))),
            )
    }

    fn palette_page(&self, palette: &Palette) -> impl IntoElement {
        let report = checks::run(palette);
        let surfaces = [
            ("window", Some(palette.window)),
            ("content", Some(palette.content)),
            ("chrome", Some(palette.chrome)),
            ("title_bar", Some(palette.title_bar)),
            ("panel", Some(palette.panel)),
            ("control", Some(palette.control)),
            ("control_hover", Some(palette.control_hover)),
            ("border", Some(palette.border)),
        ];
        let roles = [
            ("text", Some(palette.text)),
            ("text_muted", Some(palette.text_muted)),
            ("text_on_accent", Some(palette.text_on_accent)),
            ("accent", Some(palette.accent)),
            (
                "accent_hover",
                Some(palette.accent_hover.unwrap_or(palette.accent)),
            ),
            ("link", Some(palette.link)),
            ("row_alt", Some(palette.row_alt)),
            ("row_hover", Some(palette.row_hover)),
            ("row_selected", Some(palette.row_selected)),
            (
                "framework_selection",
                Some(palette.framework_selection.unwrap_or(palette.row_selected)),
            ),
            ("info", Some(palette.info)),
            ("success", Some(palette.success)),
            ("warning", Some(palette.warning)),
            ("destructive", Some(palette.destructive)),
            ("danger", Some(palette.danger)),
            ("folder", Some(palette.folder)),
            ("mark", Some(palette.mark)),
            ("mark_on_cursor (основа)", palette.mark_on_cursor),
        ];

        v_flex()
            .size_full()
            .min_h_0()
            .id("palette-scroll")
            .overflow_y_scroll()
            .child(
                v_flex()
                    .w_full()
                    .p_3()
                    .gap_3()
                    .child(div().text_color(palette.text_muted).child(
                        "По умолчанию — поверхности, текст и акцент из системы. Overrides не используются.",
                    ))
                    .child(self.palette_section("Поверхности", &surfaces, palette))
                    .child(self.palette_section("Роли", &roles, palette))
                    .child(self.rows_section(palette))
                    .child(self.checks_section(palette, &report, "Проверки палитры и строк"))
                    .child(self.tokens_section(palette)),
            )
    }

    fn palette_section(
        &self,
        title: &'static str,
        entries: &[(&'static str, Option<Hsla>)],
        palette: &Palette,
    ) -> impl IntoElement {
        let mut rows = v_flex().gap_2();
        for chunk in entries.chunks(3) {
            rows = rows.child(
                h_flex().gap_2().children(
                    chunk
                        .iter()
                        .map(|(name, color)| swatch(palette, name, *color)),
                ),
            );
        }

        controls::section_card(palette)
            .gap_2()
            .child(section_title(title, palette))
            .child(rows)
    }

    fn checks_section(
        &self,
        palette: &Palette,
        report: &checks::Report,
        title: &'static str,
    ) -> gpui_kit::Div {
        let mut list = v_flex().gap_0();
        for check in &report.checks {
            let color = if check.ok {
                palette.success
            } else {
                palette.danger
            };
            let icon = if check.ok {
                IconName::CircleCheck
            } else {
                IconName::CircleX
            };
            let detail = serde_json::to_string_pretty(&check.detail).unwrap_or_default();
            list = list.child(
                h_flex()
                    .gap_2()
                    .items_start()
                    .py_1()
                    .child(Icon::new(icon).xsmall().text_color(color))
                    .child(div().w_56().flex_shrink_0().child(check.id))
                    .child(
                        div()
                            .w_16()
                            .flex_shrink_0()
                            .text_color(color)
                            .child(if check.ok { "ок" } else { "провал" }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(palette.text_muted)
                            .child(detail),
                    ),
            );
        }

        controls::section_card(palette)
            .gap_2()
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(section_title(title, palette))
                    .child(
                        div()
                            .text_color(if report.ok {
                                palette.success
                            } else {
                                palette.danger
                            })
                            .child(if report.ok {
                                "все зелёные"
                            } else {
                                "есть провалы"
                            }),
                    ),
            )
            .child(list)
    }

    fn tokens_section(&self, palette: &Palette) -> impl IntoElement {
        let tokens = [
            ("TEXT", format!("{TEXT_REMS:.3} rem")),
            ("ROW_HEIGHT", format!("{ROW_HEIGHT_REMS:.2} rem")),
            ("BAND_HEIGHT", format!("{BAND_HEIGHT_REMS:.3} rem")),
            ("ACTION_BUTTON_WIDTH", format!("{ACTION_BUTTON_WIDTH:?}")),
            (
                "INACTIVE_CURSOR_OPACITY",
                format!("{:.2}", list::INACTIVE_CURSOR_OPACITY),
            ),
            (
                "PANE_HEADER_HEIGHT",
                format!("{PANE_HEADER_HEIGHT_REMS:.4} rem"),
            ),
            (
                "PANE_UNDERLINE",
                format!("{:.0} px", f32::from(PANE_UNDERLINE)),
            ),
            ("RADIUS_CONTROL", format!("{RADIUS_CONTROL:.0}")),
            ("RADIUS_SURFACE", format!("{RADIUS_SURFACE:.0}")),
            ("FOCUS_RING", FOCUS_RING.to_string()),
            ("SHADOW", SHADOW.to_string()),
        ];

        let mut rows = v_flex().gap_0();
        for (name, value) in tokens {
            rows = rows.child(
                h_flex()
                    .h(ROW_HEIGHT)
                    .items_center()
                    .gap_2()
                    .child(div().w_40().flex_shrink_0().child(name))
                    .child(div().flex_1().text_color(palette.text_muted).child(value)),
            );
        }

        controls::section_card(palette)
            .gap_2()
            .child(section_title("Токены", palette))
            .child(rows)
    }
}

fn open_sample_dialog(window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, |dialog, _, _| {
        dialog
            .centered()
            .title("Перезаписать файл?")
            .child("settings.json уже существует в E:\\Backup. Новый файл заменит его.")
            .footer(
                DialogFooter::new()
                    .child(
                        controls::dialog_button("dialog-overwrite", "Перезаписать")
                            .danger()
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    )
                    .child(controls::dialog_button("dialog-cancel", "Отмена").on_click(
                        |_, window, cx| {
                            window.close_dialog(cx);
                        },
                    )),
            )
    });
}

// ---------------------------------------------------------------------------
// Compare, archive and palette rows
// ---------------------------------------------------------------------------

fn compare_head(palette: &Palette) -> impl IntoElement {
    h_flex()
        .w_full()
        .h(ROW_HEIGHT)
        .px_2()
        .items_center()
        .bg(palette.chrome)
        .border_b_1()
        .border_color(palette.border)
        .text_color(palette.text_muted)
        .child(div().flex_1().child("Файл"))
        .child(div().w_32().flex_shrink_0().child("Статус"))
        .child(
            div()
                .w_24()
                .flex_shrink_0()
                .text_right()
                .child("D:\\Projects"),
        )
        .child(
            div()
                .w_24()
                .flex_shrink_0()
                .text_right()
                .child("E:\\Backup"),
        )
        .child(div().w_20().flex_shrink_0().text_right().child("Δ"))
}

#[allow(clippy::too_many_arguments)]
fn compare_row(
    index: usize,
    file: &'static str,
    status: &'static str,
    icon: IconName,
    status_color: Hsla,
    left: &'static str,
    right: &'static str,
    delta: &'static str,
    selected: bool,
    selection: Hsla,
    palette: &Palette,
) -> impl IntoElement {
    let background = if selected {
        selection
    } else if index % 2 == 1 {
        palette.row_alt
    } else {
        palette.content
    };

    list::table_row(palette, background)
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                .child(
                    Icon::new(IconName::File)
                        .small()
                        .text_color(palette.text_muted),
                )
                .child(div().flex_1().min_w_0().truncate().child(file)),
        )
        .child(
            h_flex()
                .w_32()
                .flex_shrink_0()
                .items_center()
                .gap_1()
                .child(Icon::new(icon).xsmall().text_color(status_color))
                .child(div().text_color(status_color).child(status)),
        )
        .child(div().w_24().flex_shrink_0().text_right().child(left))
        .child(div().w_24().flex_shrink_0().text_right().child(right))
        .child(div().w_20().flex_shrink_0().text_right().child(delta))
}

#[derive(Clone, Copy)]
enum DiffKind {
    Context,
    Added,
    Removed,
}

fn diff_line(
    palette: &Palette,
    old: &'static str,
    new: &'static str,
    marker: &'static str,
    text: &'static str,
    kind: DiffKind,
) -> impl IntoElement {
    let (background, bar) = match kind {
        DiffKind::Context => (palette.content, palette.content),
        DiffKind::Added => (palette.success.opacity(0.14), palette.success),
        DiffKind::Removed => (palette.danger.opacity(0.14), palette.danger),
    };

    h_flex()
        .w_full()
        .h(px(20.))
        .items_center()
        .bg(background)
        .child(div().w(px(2.)).h_full().bg(bar))
        .child(
            div()
                .w_8()
                .flex_shrink_0()
                .pr_1()
                .text_right()
                .text_color(palette.text_muted)
                .child(old),
        )
        .child(
            div()
                .w_8()
                .flex_shrink_0()
                .pr_2()
                .text_right()
                .text_color(palette.text_muted)
                .child(new),
        )
        .child(
            div()
                .w_4()
                .flex_shrink_0()
                .text_color(match kind {
                    DiffKind::Context => palette.text_muted,
                    DiffKind::Added => palette.success,
                    DiffKind::Removed => palette.danger,
                })
                .child(marker),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family("Consolas")
                .text_color(palette.text)
                .child(text),
        )
}

fn tree_row(
    label: &'static str,
    depth: usize,
    open: bool,
    selected: bool,
    palette: &Palette,
) -> impl IntoElement {
    let (background, foreground) = if selected {
        (palette.row_selected, palette.row_selected_text)
    } else {
        (palette.chrome, palette.text)
    };
    let indent = match depth {
        0 => 0,
        1 => 1,
        _ => 2,
    };
    let icon = if depth == 0 {
        IconName::FolderClosed
    } else if open {
        IconName::FolderOpen
    } else {
        IconName::Folder
    };

    let mut row = h_flex()
        .w_full()
        .h(ROW_HEIGHT)
        .pr_2()
        .items_center()
        .gap_1()
        .bg(background)
        .text_color(foreground);
    row = match indent {
        0 => row.pl_1(),
        1 => row.pl_4(),
        _ => row.pl_8(),
    };

    row.child(if depth == 2 {
        Icon::new(IconName::ChevronRight)
            .xsmall()
            .text_color(foreground)
    } else {
        Icon::new(IconName::ChevronDown)
            .xsmall()
            .text_color(if selected {
                foreground
            } else {
                palette.text_muted
            })
    })
    .child(
        Icon::new(icon)
            .small()
            .text_color(if selected { foreground } else { palette.folder }),
    )
    .child(div().flex_1().min_w_0().truncate().child(label))
}

fn archive_row(
    palette: &Palette,
    index: usize,
    name: &'static str,
    size: &'static str,
    packed: &'static str,
    method: &'static str,
    selected: bool,
) -> impl IntoElement {
    let background = if selected {
        palette.framework_selection.unwrap_or(palette.row_selected)
    } else if index % 2 == 1 {
        palette.row_alt
    } else {
        palette.content
    };

    list::table_row(palette, background)
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                .child(
                    Icon::new(IconName::File)
                        .small()
                        .text_color(palette.text_muted),
                )
                .child(div().flex_1().min_w_0().truncate().child(name)),
        )
        .child(div().w_20().flex_shrink_0().text_right().child(size))
        .child(div().w_20().flex_shrink_0().text_right().child(packed))
        .child(
            div()
                .w_24()
                .flex_shrink_0()
                .text_right()
                .text_color(palette.text_muted)
                .child(method),
        )
}

fn property_group(title: &'static str, palette: &Palette) -> impl IntoElement {
    div()
        .pt_2()
        .pb_1()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.text_muted)
        .child(title)
}

fn property_row(label: &'static str, value: &'static str, palette: &Palette) -> impl IntoElement {
    h_flex()
        .w_full()
        .h(ROW_HEIGHT)
        .items_center()
        .gap_2()
        .child(
            div()
                .w_24()
                .flex_shrink_0()
                .text_color(palette.text_muted)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_right()
                .text_color(palette.text)
                .child(value),
        )
}

fn swatch(palette: &Palette, name: &'static str, color: Option<Hsla>) -> gpui_kit::Div {
    let Some(color) = color else {
        // No role resolved (high contrast): show the empty slot instead of a
        // borrowed colour so the swatch cannot masquerade as the role value.
        return h_flex()
            .w_48()
            .flex_shrink_0()
            .p_1()
            .gap_2()
            .items_center()
            .bg(palette.content)
            .border_1()
            .border_color(palette.border)
            .rounded(px(RADIUS_CONTROL))
            .child(
                div()
                    .w_8()
                    .h_8()
                    .flex_shrink_0()
                    .border_1()
                    .border_color(palette.border)
                    .rounded(px(RADIUS_CONTROL)),
            )
            .child(
                v_flex()
                    .min_w_0()
                    .child(div().truncate().text_color(palette.text).child(name))
                    .child(
                        div()
                            .text_color(palette.text_muted)
                            .child("не задана — только системные цвета"),
                    ),
            );
    };
    h_flex()
        .w_48()
        .flex_shrink_0()
        .p_1()
        .gap_2()
        .items_center()
        .bg(palette.content)
        .border_1()
        .border_color(palette.border)
        .rounded(px(RADIUS_CONTROL))
        .child(
            div()
                .w_8()
                .h_8()
                .flex_shrink_0()
                .bg(color)
                .border_1()
                .border_color(palette.border)
                .rounded(px(RADIUS_CONTROL)),
        )
        .child(
            v_flex()
                .min_w_0()
                .child(div().truncate().text_color(palette.text).child(name))
                .child(div().text_color(palette.text_muted).child(to_hex(color))),
        )
}

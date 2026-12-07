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

use gpui_kit::test::TestSupportExt as _;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, TitleBar, WindowExt as _,
    alert::Alert,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    dialog::DialogFooter,
    h_flex,
    input::{Input, InputState},
    menu::PopupMenu,
    radio::RadioGroup,
    switch::Switch,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, DismissEvent,
    Entity, Focusable as _, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, Rems,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    anchored, deferred, div, px, rems, size,
};
use gpui_kit_theme::{
    Overrides, Palette, TextToken as _, ThemeDocuments, ThemePreference, active_palette, apply,
    checks,
    color::to_hex,
    embedded_documents,
    roles::{self, RowLook},
    tokens::{
        BAND_HEIGHT, BAND_HEIGHT_REMS, FOCUS_RING, MARK_BAR, MARK_SLOT, PANE_HEADER_HEIGHT,
        PANE_HEADER_HEIGHT_REMS, PANE_UNDERLINE, RADIUS_CONTROL, RADIUS_SURFACE, ROW_HEIGHT,
        ROW_HEIGHT_REMS, SHADOW, TEXT_REMS,
    },
};

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            let mut titlebar = TitleBar::title_bar_options();
            titlebar.title = Some("Семейная тема — проверка".into());
            let options = gpui_kit::WindowOptions {
                titlebar: Some(titlebar),
                window_bounds: Some(gpui_kit::WindowBounds::centered(
                    None,
                    size(px(1280.), px(820.)),
                    cx,
                )),
                window_min_size: Some(size(px(1024.), px(640.))),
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
        ThemeSystem,
        ThemeLight,
        ThemeDark,
        ThemeGray,
        AboutTheme
    ]
);

/// Uniform width for standard text buttons across the application.
const BUTTON_WIDTH: Rems = rems(10.5);

/// Standard compact text button with uniform family width.
fn app_button(id: &'static str, label: &'static str) -> Button {
    Button::new(id).small().w(BUTTON_WIDTH).label(label)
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
        1 => vec!["Отменить", "Повторить", "Вырезать", "Копировать", "Вставить"],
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
    _appearance: Subscription,
    _activation: Subscription,
}

impl Checker {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Фильтр по имени"));
        let archive_path =
            cx.new(|cx| InputState::new(window, cx).default_value("D:\\Backup\\2026-12-02"));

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
        let preference = self.preference;
        let popup = PopupMenu::build(window, cx, move |menu, _, _| match idx {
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
            2 => menu
                .menu_with_check(
                    "Как в системе",
                    preference.follows_system(),
                    Box::new(ThemeSystem),
                )
                .menu_with_check(
                    "Светлая",
                    preference == ThemePreference::Light,
                    Box::new(ThemeLight),
                )
                .menu_with_check(
                    "Тёмная",
                    preference == ThemePreference::Dark,
                    Box::new(ThemeDark),
                )
                .menu_with_check(
                    "Серая",
                    preference == ThemePreference::Gray,
                    Box::new(ThemeGray),
                ),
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

    fn set_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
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
        match self.preference {
            ThemePreference::System => 0,
            ThemePreference::Light => 1,
            ThemePreference::Dark => 2,
            ThemePreference::Gray => 3,
        }
    }

    fn preference_label(&self) -> &'static str {
        match self.preference {
            ThemePreference::System => "как в системе",
            ThemePreference::Light => "светлая",
            ThemePreference::Dark => "тёмная",
            ThemePreference::Gray => "серая",
        }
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
                // Registers the row for the headless UI tests; no layout effect.
                .test_support()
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
                            anchored()
                                .snap_to_window_with_margin(px(8.))
                                .child(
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
                    .on_click(cx.listener(|this, index, _, cx| {
                        this.set_page(Page::from_index(*index), cx);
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
                        let preference = match *index {
                            1 => ThemePreference::Light,
                            2 => ThemePreference::Dark,
                            3 => ThemePreference::Gray,
                            _ => ThemePreference::System,
                        };
                        this.set_preference(preference, window, cx);
                    }))
                    .child(Tab::new().label("Система"))
                    .child(Tab::new().label("Светлая"))
                    .child(Tab::new().label("Тёмная"))
                    .child(Tab::new().label("Серая")),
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
                    .child(format!("Проверки: {passed}/{total}")),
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
            Page::Lists => self.lists_page(palette).into_any_element(),
            Page::Compare => self.compare_page(palette, cx).into_any_element(),
            Page::Archive => self.archive_page(palette).into_any_element(),
            Page::Components => self.components_page(palette, cx).into_any_element(),
            Page::Samples => self.samples_page(window, cx),
            Page::Palette => self.palette_page(palette).into_any_element(),
        }
    }
}

impl Render for Checker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = active_palette(cx);
        // The OS rounds the window corners; the frame rounds with it (zero
        // when maximized or tiled), or the 1px border is clipped at the arc.
        let radii = gpui_kit::component::window_corner_radii(window, cx);
        let root = v_flex()
            .size_full()
            .bg(palette.window)
            .text_color(palette.text)
            .text_body()
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            // Clips the caption and the bands to the rounded frame, so the
            // 1px border is not painted over by a square title bar.
            .overflow_hidden()
            .border_1()
            .border_color(cx.theme().window_border);
        let mut root = root
            .on_action(cx.listener(|_, _: &CloseWindow, window, _| window.remove_window()))
            .on_action(cx.listener(|this, _: &ShowLists, _, cx| this.set_page(Page::Lists, cx)))
            .on_action(cx.listener(|this, _: &ShowCompare, _, cx| {
                this.set_page(Page::Compare, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowArchive, _, cx| {
                this.set_page(Page::Archive, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowComponents, _, cx| {
                this.set_page(Page::Components, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowSamples, _, cx| {
                this.set_page(Page::Samples, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowPalette, _, cx| {
                this.set_page(Page::Palette, cx);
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
            .on_action(cx.listener(|this, _: &ThemeSystem, window, cx| {
                this.set_preference(ThemePreference::System, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ThemeLight, window, cx| {
                this.set_preference(ThemePreference::Light, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ThemeDark, window, cx| {
                this.set_preference(ThemePreference::Dark, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ThemeGray, window, cx| {
                this.set_preference(ThemePreference::Gray, window, cx);
            }))
            .on_action(cx.listener(|this, _: &AboutTheme, _, cx| {
                this.set_page(Page::Palette, cx);
            }))
            .child(self.title_bar(&palette, window, cx))
            .child(self.page_tabs(&palette, cx));

        if let Some(error) = self.error.clone() {
            root = root.child(Alert::error("theme-apply-error", error).banner());
        }

        root.child(
            div()
                .flex_1()
                .min_h_0()
                .child(self.page_body(&palette, window, cx)),
        )
        .child(self.footer(&palette))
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
    name: &'static str,
    size: &'static str,
    date: &'static str,
    folder: bool,
    look: RowLook,
}

const LEFT_ROWS: &[SampleRow] = &[
    SampleRow {
        name: "..",
        size: "",
        date: "",
        folder: true,
        look: look(false, false, false, true),
    },
    SampleRow {
        name: "crates",
        size: "",
        date: "02.12.2026 09:14",
        folder: true,
        look: look(false, false, false, true),
    },
    SampleRow {
        name: "themes",
        size: "",
        date: "01.12.2026 18:40",
        folder: true,
        look: look(false, false, false, true),
    },
    SampleRow {
        name: "Cargo.toml",
        size: "1,4 КБ",
        date: "02.12.2026 08:02",
        folder: false,
        look: look(false, false, false, true),
    },
    SampleRow {
        name: "README.md",
        size: "14,8 КБ",
        date: "28.11.2026 21:11",
        folder: false,
        look: look(false, true, false, true),
    },
    SampleRow {
        name: "examples",
        size: "",
        date: "02.12.2026 10:30",
        folder: true,
        look: look(false, false, true, true),
    },
    SampleRow {
        name: "src",
        size: "",
        date: "02.12.2026 10:31",
        folder: true,
        look: look(false, false, false, true),
    },
    SampleRow {
        name: "theme-dark.json",
        size: "493 Б",
        date: "01.12.2026 17:55",
        folder: false,
        look: look(true, true, false, true),
    },
    SampleRow {
        name: "theme-light.json",
        size: "493 Б",
        date: "01.12.2026 17:55",
        folder: false,
        look: look(false, true, false, true),
    },
    SampleRow {
        name: "target",
        size: "",
        date: "02.12.2026 10:32",
        folder: true,
        look: look(false, false, false, true),
    },
];

const RIGHT_ROWS: &[SampleRow] = &[
    SampleRow {
        name: "..",
        size: "",
        date: "",
        folder: true,
        look: look(false, false, false, false),
    },
    SampleRow {
        name: "crates",
        size: "",
        date: "02.12.2026 09:14",
        folder: true,
        look: look(false, false, false, false),
    },
    SampleRow {
        name: "themes",
        size: "",
        date: "01.12.2026 18:40",
        folder: true,
        look: look(false, true, false, false),
    },
    SampleRow {
        name: "Cargo.toml",
        size: "1,4 КБ",
        date: "02.12.2026 08:02",
        folder: false,
        look: look(false, false, false, false),
    },
    SampleRow {
        name: "README.md",
        size: "14,6 КБ",
        date: "27.11.2026 19:04",
        folder: false,
        look: look(false, false, false, false),
    },
    SampleRow {
        name: "examples",
        size: "",
        date: "02.12.2026 10:30",
        folder: true,
        look: look(false, false, false, false),
    },
    SampleRow {
        name: "src",
        size: "",
        date: "02.12.2026 10:29",
        folder: true,
        look: look(false, false, false, false),
    },
    SampleRow {
        name: "theme-dark.json",
        size: "493 Б",
        date: "01.12.2026 17:55",
        folder: false,
        look: look(true, false, false, false),
    },
    SampleRow {
        name: "theme-light.json",
        size: "493 Б",
        date: "01.12.2026 17:55",
        folder: false,
        look: look(false, true, false, false),
    },
    SampleRow {
        name: "target",
        size: "",
        date: "02.12.2026 10:32",
        folder: true,
        look: look(false, false, false, false),
    },
];

const STATE_ROWS: &[SampleRow] = &[
    SampleRow {
        name: "normal — обычная строка",
        size: "12,4 КБ",
        date: "02.12.2026 11:00",
        folder: false,
        look: look(false, false, false, true),
    },
    SampleRow {
        name: "hover — курсор мыши",
        size: "8,1 КБ",
        date: "02.12.2026 11:01",
        folder: false,
        look: look(false, false, true, true),
    },
    SampleRow {
        name: "marked — отметка",
        size: "22,7 КБ",
        date: "02.12.2026 11:02",
        folder: false,
        look: look(false, true, false, true),
    },
    SampleRow {
        name: "cursor_inactive — курсор в неактивной панели",
        size: "3,9 КБ",
        date: "02.12.2026 11:03",
        folder: false,
        look: look(true, false, false, false),
    },
    SampleRow {
        name: "cursor_active — курсор и отметка",
        size: "5,6 КБ",
        date: "02.12.2026 11:04",
        folder: false,
        look: look(true, true, false, true),
    },
];

/// Breadcrumb of a pane path: one item per segment, a chevron between them.
fn breadcrumb(path: &'static str) -> Vec<AnyElement> {
    let mut items = Vec::new();
    for (index, segment) in path.split('\\').filter(|s| !s.is_empty()).enumerate() {
        if index > 0 {
            items.push(
                Icon::new(IconName::ChevronRight)
                    .xsmall()
                    .into_any_element(),
            );
        }
        items.push(segment.into_any_element());
    }
    items
}

fn separator(palette: &Palette) -> impl IntoElement {
    div().w(px(1.)).h_full().flex_shrink_0().bg(palette.border)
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
        let fill = roles::row_background(row.look, palette);
        let text = roles::row_foreground(row.look, palette);
        let name = roles::row_name_foreground(row.look, palette);
        let mark = roles::mark_bar(row.look, palette);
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

        let mut marker = div()
            .w(MARK_SLOT)
            .h_full()
            .flex()
            .items_center()
            .flex_shrink_0();
        if let Some(color) = mark {
            marker = marker.child(div().w(MARK_BAR).h_4().bg(color).rounded(px(1.)));
        }

        h_flex()
            .w_full()
            .h(ROW_HEIGHT)
            .items_center()
            .pr_2()
            .bg(fill)
            .child(marker)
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

    fn lists_page(&self, palette: &Palette) -> impl IntoElement {
        h_flex()
            .size_full()
            .min_h_0()
            .child(self.pane(
                palette,
                true,
                LEFT_ROWS,
                "D:\\Projects\\gpui-kit-theme",
                "10 объектов",
                "Отмечено: 3",
            ))
            .child(separator(palette))
            .child(self.pane(
                palette,
                false,
                RIGHT_ROWS,
                "E:\\Backup\\gpui-kit-theme",
                "10 объектов",
                "Отмечено: 2",
            ))
    }

    fn pane(
        &self,
        palette: &Palette,
        active: bool,
        rows: &'static [SampleRow],
        path: &'static str,
        count: &'static str,
        marked: &'static str,
    ) -> impl IntoElement {
        let underline = if active {
            palette.accent
        } else {
            palette.chrome
        };

        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(palette.content)
            .child(
                v_flex()
                    .w_full()
                    .bg(palette.chrome)
                    .child(
                        h_flex()
                            .w_full()
                            .h(PANE_HEADER_HEIGHT)
                            .px_2()
                            .items_center()
                            .gap_2()
                            .child(
                                Icon::new(IconName::FolderOpen)
                                    .small()
                                    .text_color(palette.text_muted),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.text)
                                    .child(path),
                            )
                            .child(
                                div()
                                    .text_color(if active {
                                        palette.text
                                    } else {
                                        palette.text_muted
                                    })
                                    .child(if active {
                                        "активная"
                                    } else {
                                        "неактивная"
                                    }),
                            ),
                    )
                    .child(div().w_full().h(PANE_UNDERLINE).bg(underline)),
            )
            .child(
                h_flex()
                    .w_full()
                    .h(ROW_HEIGHT)
                    .px_2()
                    .gap_1()
                    .items_center()
                    .bg(palette.content)
                    .border_b_1()
                    .border_color(palette.border)
                    .text_color(palette.text_muted)
                    .children(breadcrumb(path)),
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
                    .child(div().w(MARK_SLOT).flex_shrink_0())
                    .child(div().flex_1().child("Имя"))
                    .child(div().w_20().text_right().child("Размер"))
                    .child(div().w_32().text_right().child("Изменён")),
            )
            .child(
                // Each pane owns its scroll region: a short window clips the
                // rows inside the pane instead of the pane itself.
                v_flex()
                    .id(if active {
                        "lists-rows-active"
                    } else {
                        "lists-rows-inactive"
                    })
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(rows.iter().map(|row| self.sample_row(row, palette))),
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
                    .child(count)
                    .child(marked),
            )
    }

    fn compare_page(&self, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let selection = palette.framework_selection.unwrap_or(palette.row_selected);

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
                            .child(app_button("compare-check", "Проверить"))
                            .child(app_button("compare-sync", "Синхронизировать").primary()),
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
                            .child(Input::new(&self.filter).small().w_64())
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
                    .child(app_button("archive-test", "Тест"))
                    .child(app_button("archive-add", "Добавить"))
                    .child(app_button("archive-extract", "Извлечь").primary()),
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
                    .child(div().w(MARK_SLOT).flex_shrink_0())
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
                        div()
                            .w_full()
                            .h_1p5()
                            .bg(palette.control)
                            .rounded(px(RADIUS_CONTROL))
                            .overflow_hidden()
                            .child(
                                div()
                                    .w_40()
                                    .h_full()
                                    .bg(palette.accent)
                                    .rounded(px(RADIUS_CONTROL)),
                            ),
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

    fn sample_card(
        &self,
        index: usize,
        title: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
            .bg(if open { palette.control_hover } else { palette.control })
            .child(title)
            .child(div().text_color(palette.text_muted).child(if open { "▴" } else { "▾" }));

        if open {
            if let Some(popup) = self.sample_popup.as_ref() {
                button = button.child(
                    div().absolute().left_0().top_full().child(
                        anchored()
                            .snap_to_window_with_margin(px(8.))
                            .child(
                                deferred(div().occlude().pt(px(2.)).child(popup.clone()))
                                    .with_priority(1),
                            ),
                    ),
                );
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

    fn components_page(&self, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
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
                    .child(
                        h_flex()
                            .items_start()
                            .gap_3()
                            .child(self.component_fields(palette, cx))
                            .child(self.component_choices(palette)),
                    )
                    .child(self.component_feedback(palette))
                    .child(self.rows_section(palette)),
            )
    }

    fn component_buttons(&self, palette: &Palette) -> impl IntoElement {
        let card = v_flex()
            .p_3()
            .gap_3()
            .bg(palette.panel)
            .border_1()
            .border_color(palette.border)
            .rounded(px(RADIUS_SURFACE));

        card.child(section_title("Кнопки", palette))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        app_button("c-primary", "Primary")
                            .primary()
                            .on_click(|_, window, cx| open_sample_dialog(window, cx)),
                    )
                    .child(app_button("c-default", "Default"))
                    .child(app_button("c-danger", "Danger").danger())
                    .child(app_button("c-warning", "Warning").warning())
                    .child(app_button("c-success", "Success").success())
                    .child(app_button("c-info", "Info").info()),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(app_button("c-primary-outline", "Primary outline").primary().outline())
                    .child(app_button("c-danger-outline", "Danger outline").danger().outline())
                    .child(app_button("c-ghost", "Ghost").ghost())
                    .child(app_button("c-text", "Text").text()),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(app_button("c-disabled", "Disabled").disabled(true))
                    .child(app_button("c-loading", "Loading").loading(true))
                    .child(app_button("c-icon", "С иконкой").icon(IconName::Search))
                    .child(
                        Button::new("c-icon-only")
                            .small()
                            .ghost()
                            .icon(IconName::Settings2)
                            .tooltip("Настройки"),
                    )
                    .child(
                        app_button("c-dialog", "Диалог…")
                            .outline()
                            .on_click(|_, window, cx| open_sample_dialog(window, cx)),
                    ),
            )
    }

    fn component_fields(&self, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .flex_1()
            .min_w_0()
            .p_3()
            .gap_2()
            .bg(palette.panel)
            .border_1()
            .border_color(palette.border)
            .rounded(px(RADIUS_SURFACE))
            .child(section_title("Поля ввода", palette))
            .child(Input::new(&self.filter).small())
            .child(Input::new(&self.archive_path).small().disabled(true))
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
        v_flex()
            .flex_1()
            .min_w_0()
            .p_3()
            .gap_2()
            .bg(palette.panel)
            .border_1()
            .border_color(palette.border)
            .rounded(px(RADIUS_SURFACE))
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
        v_flex()
            .p_3()
            .gap_2()
            .bg(palette.panel)
            .border_1()
            .border_color(palette.border)
            .rounded(px(RADIUS_SURFACE))
            .child(section_title("Слои и обратная связь", palette))
            .child(hint(
                "Модальный слой открывается кнопкой «Диалог…» в разделе «Кнопки»: \
                 панель, периметр в border и затемнение overlay.",
                palette,
            ))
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
        v_flex()
            .p_3()
            .gap_1()
            .bg(palette.panel)
            .border_1()
            .border_color(palette.border)
            .rounded(px(RADIUS_SURFACE))
            .child(section_title("Строки: пять состояний", palette))
            .child(hint(
                "Курсор заливает строку акцентом, отметка живёт в имени и полосе; в фокусе — подчёркивание заголовка панели.",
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
            ("window", palette.window),
            ("content", palette.content),
            ("chrome", palette.chrome),
            ("title_bar", palette.title_bar),
            ("panel", palette.panel),
            ("control", palette.control),
            ("control_hover", palette.control_hover),
            ("border", palette.border),
        ];
        let roles = [
            ("text", palette.text),
            ("text_muted", palette.text_muted),
            ("text_on_accent", palette.text_on_accent),
            ("accent", palette.accent),
            (
                "accent_hover",
                palette.accent_hover.unwrap_or(palette.accent),
            ),
            ("link", palette.link),
            ("row_alt", palette.row_alt),
            ("row_hover", palette.row_hover),
            ("row_selected", palette.row_selected),
            (
                "framework_selection",
                palette.framework_selection.unwrap_or(palette.row_selected),
            ),
            ("info", palette.info),
            ("success", palette.success),
            ("warning", palette.warning),
            ("destructive", palette.destructive),
            ("danger", palette.danger),
            ("folder", palette.folder),
            ("mark", palette.mark),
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
                    .child(self.checks_section(palette, &report))
                    .child(self.tokens_section(palette)),
            )
    }

    fn palette_section(
        &self,
        title: &'static str,
        entries: &[(&'static str, Hsla)],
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

        v_flex()
            .p_3()
            .gap_2()
            .bg(palette.panel)
            .border_1()
            .border_color(palette.border)
            .rounded(px(RADIUS_SURFACE))
            .child(section_title(title, palette))
            .child(rows)
    }

    fn checks_section(&self, palette: &Palette, report: &checks::Report) -> impl IntoElement {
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
            let detail = serde_json::to_string(&check.detail).unwrap_or_default();
            list = list.child(
                h_flex()
                    .h(ROW_HEIGHT)
                    .gap_2()
                    .items_center()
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
                            .truncate()
                            .text_color(palette.text_muted)
                            .child(detail),
                    ),
            );
        }

        v_flex()
            .p_3()
            .gap_2()
            .bg(palette.panel)
            .border_1()
            .border_color(palette.border)
            .rounded(px(RADIUS_SURFACE))
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(section_title("Проверки", palette))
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
            (
                "PANE_HEADER_HEIGHT",
                format!("{PANE_HEADER_HEIGHT_REMS:.4} rem"),
            ),
            ("MARK_BAR", format!("{:.0} px", f32::from(MARK_BAR))),
            ("MARK_SLOT", format!("{:.0} px", f32::from(MARK_SLOT))),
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

        v_flex()
            .p_3()
            .gap_2()
            .bg(palette.panel)
            .border_1()
            .border_color(palette.border)
            .rounded(px(RADIUS_SURFACE))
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
                        app_button("dialog-overwrite", "Перезаписать")
                            .danger()
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        app_button("dialog-cancel", "Отмена")
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    ),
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
        .child(div().w(MARK_SLOT).flex_shrink_0())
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

    h_flex()
        .w_full()
        .h(ROW_HEIGHT)
        .px_2()
        .items_center()
        .bg(background)
        .text_color(palette.text)
        .child(div().w(MARK_SLOT).flex_shrink_0())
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

    h_flex()
        .w_full()
        .h(ROW_HEIGHT)
        .px_2()
        .items_center()
        .bg(background)
        .text_color(palette.text)
        .child(div().w(MARK_SLOT).flex_shrink_0())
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

fn swatch(palette: &Palette, name: &'static str, color: Hsla) -> impl IntoElement {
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

#[cfg(test)]
mod ui_tests {
    use super::*;
    use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
    use gpui_kit::{Bounds, MouseButton, Pixels, Point, TestAppContext, WindowBounds, point};

    fn open(cx: &mut TestAppContext) -> (gpui_kit::AnyWindowHandle, Entity<Checker>) {
        cx.update(gpui_kit::init);
        let options = gpui_kit::WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(1280.), px(820.)),
            ))),
            ..Default::default()
        };
        cx.update(|cx| {
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| Checker::new(window, cx))
            })
        })
        .expect("open the checker window")
    }

    fn click(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App, at: Point<Pixels>) {
        window.pointer_down(at, MouseButton::Left, cx);
        window.pointer_up(at, MouseButton::Left, cx);
        window.render_frame(cx);
    }

    /// Clicks the title-bar menu row `index` (0 Файл, 1 Вид, 2 Тема, 3 Справка).
    fn click_menu(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App, index: usize) {
        let at = window.find(("titlebar-menu", index)).bounds().center();
        click(window, cx, at);
    }

    /// Clicks the lowest element with `label`: the popup sits below the tab
    /// strip, so the popup entry is the last one in y order.
    fn click_label_lowest(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App, label: &str) {
        let found = window.find_all_by_label(label);
        let at = found
            .last()
            .unwrap_or_else(|| panic!("no element labelled {label}"))
            .bounds()
            .center();
        click(window, cx, at);
    }

    /// Number of elements carrying `label`: a page name is both a tab and a
    /// menu entry, so the count shows whether the popup is open.
    fn label_count(window: &gpui_kit::Window, label: &str) -> usize {
        window.find_all_by_label(label).len()
    }

    fn popup_shows(window: &gpui_kit::Window, label: &str) -> bool {
        label_count(window, label) > 0
    }

    #[gpui_kit::test]
    fn theme_menu_offers_gray_and_applies_it(cx: &mut TestAppContext) {
        let (handle, checker) = open(cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            click_menu(window, cx, 2);
            assert!(popup_shows(window, "Как в системе"), "Тема opens its popup");
            click_label_lowest(window, cx, "Серая");
        })
        .unwrap();
        cx.run_until_parked();
        let preference = cx.update(|cx| checker.read(cx).preference);
        assert!(matches!(preference, ThemePreference::Gray), "Серая applied");
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(!popup_shows(window, "Как в системе"), "menu closes after choice");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn primary_button_opens_the_dialog_and_escape_closes_it(cx: &mut TestAppContext) {
        let (handle, _checker) = open(cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            click_label_lowest(window, cx, "Компоненты");
            window.render_frame(cx);
            window.click("c-primary", cx);
            window.render_frame(cx);
            assert!(window.try_find("dialog-cancel").is_some(), "Primary opens the dialog");
            window.press("escape", cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("dialog-cancel").is_none(), "Esc closes the dialog");
            window.click("c-primary", cx);
            window.render_frame(cx);
            assert!(window.try_find("dialog-cancel").is_some(), "dialog reopens");
            window.click("dialog-cancel", cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("dialog-cancel").is_none(), "Отмена closes the dialog");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn menu_switches_on_hover_toggles_on_click_and_closes_on_escape(cx: &mut TestAppContext) {
        let (handle, _checker) = open(cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            click_menu(window, cx, 2);
            assert!(popup_shows(window, "Как в системе"));

            // Hover moves the open menu to the neighbour.
            let view = window.find(("titlebar-menu", 1usize)).bounds().center();
            window.pointer_move(view, None, cx);
            window.render_frame(cx);
            assert!(!popup_shows(window, "Как в системе"), "hover switches menus");
            assert_eq!(label_count(window, "Анимации"), 2, "Вид lists the pages: tab + entry");

            // A second click on the open row closes it.
            click_menu(window, cx, 1);
            assert_eq!(label_count(window, "Анимации"), 1, "second click closes Вид");

            click_menu(window, cx, 2);
            assert!(popup_shows(window, "Как в системе"));
            window.press("escape", cx);
        })
        .unwrap();
        // The dismissal is deferred to the next effect cycle, not the key handler.
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(!popup_shows(window, "Как в системе"), "Esc closes the menu");
        })
        .unwrap();
    }
}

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

use std::time::Duration;

use gpui_kit::test::TestSupportExt as _;

use gpui_kit::base::{Easing, Presence, Spring, Transition, spring};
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
    Animation, AnimationExt as _, AnyElement, App, AppContext as _, Context, DismissEvent,
    Div, ElementId, Entity, Focusable as _, FontWeight, Hsla,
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
        ShowMotion,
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
        Page::Motion => Box::new(ShowMotion),
        Page::Palette => Box::new(ShowPalette),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Lists,
    Compare,
    Archive,
    Components,
    Motion,
    Palette,
}

impl Page {
    const ALL: [Page; 6] = [
        Page::Lists,
        Page::Compare,
        Page::Archive,
        Page::Components,
        Page::Motion,
        Page::Palette,
    ];

    fn label(self) -> &'static str {
        match self {
            Page::Lists => "Списки",
            Page::Compare => "Сравнение",
            Page::Archive => "Архив",
            Page::Components => "Компоненты",
            Page::Motion => "Анимации",
            Page::Palette => "Палитра",
        }
    }

    fn index(self) -> usize {
        match self {
            Page::Lists => 0,
            Page::Compare => 1,
            Page::Archive => 2,
            Page::Components => 3,
            Page::Motion => 4,
            Page::Palette => 5,
        }
    }

    fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Page::Lists)
    }
}

/// What a click on a motion card does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Interaction {
    /// Restart a one-shot animation.
    Replay,
    /// Open or close a layered element.
    Toggle,
    /// Start or stop an ambient loop.
    Loop,
}

/// One numbered animation in the checker's catalog.
#[derive(Clone, Copy)]
struct MotionSpec {
    group: &'static str,
    title: &'static str,
    note: &'static str,
    interaction: Interaction,
    demo: Demo,
}

/// Every animation the checker knows how to draw.
#[derive(Clone, Copy)]
enum Demo {
    FadeIn,
    FadeOut,
    SlideTop,
    SlideBottom,
    SlideLeft,
    SlideRight,
    PopIn,
    BounceDrop,
    UnfoldHeight,
    UnfoldWidth,
    RevealBorder,
    SpringEnter,
    Dropdown,
    ContextMenu,
    Popover,
    Tooltip,
    Dialog,
    Sheet,
    Toast,
    ToastStack,
    CommandPalette,
    MenuCascade,
    AccordionMotion,
    WindowOpen,
    ListStagger,
    RowSweep,
    TableSort,
    TreeExpand,
    CheckDraw,
    MarqueeSelect,
    DragRow,
    InlineRename,
    VirtualScroll,
    Breadcrumb,
    StatusTicker,
    Sidebar,
    ButtonPress,
    ButtonLift,
    SwitchSpring,
    RadioPulse,
    SliderThumb,
    InputFocus,
    CheckboxDraw,
    TabIndicator,
    ProgressFill,
    Spinner,
    Stepper,
    Pagination,
    Typewriter,
    TextMarquee,
    Counter,
    NumberFlip,
    ChartLine,
    BarGrow,
    PieSweep,
    Sparkline,
    DiffReveal,
    Shimmer,
    LoadingDots,
    CursorBlink,
    Jelly,
    RubberBand,
    GravityDrop,
    Pendulum,
    Orbit,
    Heartbeat,
    Breathing,
    Shake,
    Spin,
    CoinFlip,
    FlipCard,
    ElasticButton,
    Confetti,
    Fireworks,
    PartyParrot,
    Rocket,
    Ufo,
    BouncingBall,
    NewtonsCradle,
    Domino,
    SlotMachine,
    DiceRoll,
    CatMouse,
    BananaDrop,
    Rainbow,
    Glitch,
    Crt,
    MatrixRain,
    Worm,
    Jellyfish,
    Popcorn,
    BalloonInflate,
    BalloonPop,
    YoYo,
    MagneticButton,
    DrunkButton,
    Disco,
    WobbleText,
    Trampoline,
    BlackHole,
}

macro_rules! motion {
    ($group:expr, $title:literal, $note:literal, $interaction:ident, $demo:ident) => {
        MotionSpec {
            group: $group,
            title: $title,
            note: $note,
            interaction: Interaction::$interaction,
            demo: Demo::$demo,
        }
    };
}

const G_ENTER: &str = "Появление и исчезание";
const G_OVERLAY: &str = "Меню и оверлеи";
const G_DATA: &str = "Списки и таблицы";
const G_CONTROL: &str = "Контролы";
const G_TEXT: &str = "Текст и данные";
const G_WEIRD: &str = "Чудные";
const G_FUNNY: &str = "Смешные";
const G_ABSURD: &str = "Абсурд";

const MOTION_SPECS: &[MotionSpec] = &[
    motion!(G_ENTER, "Fade in", "плавное появление", Replay, FadeIn),
    motion!(G_ENTER, "Fade out", "исчезает и остаётся", Replay, FadeOut),
    motion!(G_ENTER, "Slide top", "сверху вниз", Replay, SlideTop),
    motion!(G_ENTER, "Slide bottom", "снизу вверх", Replay, SlideBottom),
    motion!(G_ENTER, "Slide left", "слева направо", Replay, SlideLeft),
    motion!(G_ENTER, "Slide right", "справа налево", Replay, SlideRight),
    motion!(G_ENTER, "Pop in", "раздувается из точки", Replay, PopIn),
    motion!(
        G_ENTER,
        "Bounce drop",
        "падает и подпрыгивает",
        Replay,
        BounceDrop
    ),
    motion!(
        G_ENTER,
        "Unfold height",
        "раскрывается по высоте",
        Replay,
        UnfoldHeight
    ),
    motion!(
        G_ENTER,
        "Unfold width",
        "раскрывается по ширине",
        Replay,
        UnfoldWidth
    ),
    motion!(
        G_ENTER,
        "Reveal border",
        "рамка обводит элемент",
        Replay,
        RevealBorder
    ),
    motion!(
        G_ENTER,
        "Spring enter",
        "пружина, клик — туда-обратно",
        Replay,
        SpringEnter
    ),
    motion!(
        G_OVERLAY,
        "Dropdown",
        "клик — открыть/закрыть",
        Toggle,
        Dropdown
    ),
    motion!(
        G_OVERLAY,
        "Context menu",
        "меню на месте клика",
        Toggle,
        ContextMenu
    ),
    motion!(
        G_OVERLAY,
        "Popover",
        "всплывает над кнопкой",
        Toggle,
        Popover
    ),
    motion!(
        G_OVERLAY,
        "Tooltip",
        "подсказка с задержкой",
        Toggle,
        Tooltip
    ),
    motion!(G_OVERLAY, "Dialog", "модальное окно", Toggle, Dialog),
    motion!(G_OVERLAY, "Sheet", "выезжает справа", Toggle, Sheet),
    motion!(G_OVERLAY, "Toast", "уведомление справа", Toggle, Toast),
    motion!(
        G_OVERLAY,
        "Toast stack",
        "три уведомления",
        Toggle,
        ToastStack
    ),
    motion!(
        G_OVERLAY,
        "Command palette",
        "поиск и список",
        Toggle,
        CommandPalette
    ),
    motion!(
        G_OVERLAY,
        "Menu cascade",
        "второй уровень",
        Toggle,
        MenuCascade
    ),
    motion!(
        G_OVERLAY,
        "Accordion",
        "раскрытие секции",
        Toggle,
        AccordionMotion
    ),
    motion!(G_OVERLAY, "Window open", "мини-окно", Toggle, WindowOpen),
    motion!(
        G_DATA,
        "List stagger",
        "строки вбегают",
        Replay,
        ListStagger
    ),
    motion!(G_DATA, "Row sweep", "подсветка бежит", Replay, RowSweep),
    motion!(G_DATA, "Table sort", "строки меняются", Replay, TableSort),
    motion!(
        G_DATA,
        "Tree expand",
        "ветка раскрывается",
        Toggle,
        TreeExpand
    ),
    motion!(G_DATA, "Check draw", "галочка рисуется", Replay, CheckDraw),
    motion!(
        G_DATA,
        "Marquee select",
        "рамка выделения",
        Replay,
        MarqueeSelect
    ),
    motion!(G_DATA, "Drag row", "строка едет", Replay, DragRow),
    motion!(
        G_DATA,
        "Inline rename",
        "поле вместо имени",
        Toggle,
        InlineRename
    ),
    motion!(
        G_DATA,
        "Virtual scroll",
        "быстрый скролл",
        Replay,
        VirtualScroll
    ),
    motion!(
        G_DATA,
        "Breadcrumb",
        "крошки сдвигаются",
        Replay,
        Breadcrumb
    ),
    motion!(
        G_DATA,
        "Status ticker",
        "бегущая строка",
        Replay,
        StatusTicker
    ),
    motion!(G_DATA, "Sidebar", "панель выезжает", Toggle, Sidebar),
    motion!(G_CONTROL, "Button press", "нажатие", Replay, ButtonPress),
    motion!(
        G_CONTROL,
        "Button lift",
        "подъём при наведении",
        Replay,
        ButtonLift
    ),
    motion!(
        G_CONTROL,
        "Switch spring",
        "тумблер на пружине",
        Replay,
        SwitchSpring
    ),
    motion!(
        G_CONTROL,
        "Radio pulse",
        "волна от выбора",
        Replay,
        RadioPulse
    ),
    motion!(
        G_CONTROL,
        "Slider thumb",
        "ползунок едет",
        Replay,
        SliderThumb
    ),
    motion!(
        G_CONTROL,
        "Input focus",
        "фокусная рамка",
        Toggle,
        InputFocus
    ),
    motion!(
        G_CONTROL,
        "Checkbox draw",
        "квадрат и галочка",
        Replay,
        CheckboxDraw
    ),
    motion!(
        G_CONTROL,
        "Tab indicator",
        "подчёркивание едет",
        Replay,
        TabIndicator
    ),
    motion!(
        G_CONTROL,
        "Progress fill",
        "полоса заполняется",
        Replay,
        ProgressFill
    ),
    motion!(G_CONTROL, "Spinner", "крутится", Loop, Spinner),
    motion!(G_CONTROL, "Stepper", "шаги", Replay, Stepper),
    motion!(G_CONTROL, "Pagination", "страницы", Replay, Pagination),
    motion!(G_TEXT, "Typewriter", "печатает текст", Replay, Typewriter),
    motion!(G_TEXT, "Text marquee", "бегущий текст", Replay, TextMarquee),
    motion!(G_TEXT, "Counter", "число растёт", Replay, Counter),
    motion!(
        G_TEXT,
        "Number flip",
        "цифры перекидываются",
        Replay,
        NumberFlip
    ),
    motion!(G_TEXT, "Chart line", "линия рисуется", Replay, ChartLine),
    motion!(G_TEXT, "Bar grow", "столбики растут", Replay, BarGrow),
    motion!(G_TEXT, "Pie sweep", "сектор", Replay, PieSweep),
    motion!(G_TEXT, "Sparkline", "пульс", Replay, Sparkline),
    motion!(G_TEXT, "Diff reveal", "строки диффа", Replay, DiffReveal),
    motion!(G_TEXT, "Shimmer", "скелетон", Loop, Shimmer),
    motion!(G_TEXT, "Loading dots", "точки", Replay, LoadingDots),
    motion!(G_TEXT, "Cursor blink", "курсор", Loop, CursorBlink),
    motion!(G_WEIRD, "Jelly", "желе", Replay, Jelly),
    motion!(G_WEIRD, "Rubber band", "резинка", Replay, RubberBand),
    motion!(G_WEIRD, "Gravity drop", "гравитация", Replay, GravityDrop),
    motion!(G_WEIRD, "Pendulum", "маятник", Loop, Pendulum),
    motion!(G_WEIRD, "Orbit", "орбита", Loop, Orbit),
    motion!(G_WEIRD, "Heartbeat", "сердце", Loop, Heartbeat),
    motion!(G_WEIRD, "Breathing", "дыхание", Loop, Breathing),
    motion!(G_WEIRD, "Shake", "тряска", Replay, Shake),
    motion!(G_WEIRD, "Spin", "вращение", Replay, Spin),
    motion!(G_WEIRD, "Coin flip", "монетка", Replay, CoinFlip),
    motion!(G_WEIRD, "Flip card", "переворот карточки", Replay, FlipCard),
    motion!(
        G_WEIRD,
        "Elastic button",
        "упругая кнопка",
        Replay,
        ElasticButton
    ),
    motion!(G_FUNNY, "Confetti", "конфетти", Replay, Confetti),
    motion!(G_FUNNY, "Fireworks", "фейерверк", Replay, Fireworks),
    motion!(G_FUNNY, "Party parrot", "попугай", Replay, PartyParrot),
    motion!(G_FUNNY, "Rocket", "ракета", Replay, Rocket),
    motion!(G_FUNNY, "UFO", "НЛО", Loop, Ufo),
    motion!(G_FUNNY, "Bouncing ball", "мяч", Replay, BouncingBall),
    motion!(
        G_FUNNY,
        "Newton's cradle",
        "маятники",
        Replay,
        NewtonsCradle
    ),
    motion!(G_FUNNY, "Domino", "домино", Replay, Domino),
    motion!(
        G_FUNNY,
        "Slot machine",
        "однорукий бандит",
        Replay,
        SlotMachine
    ),
    motion!(G_FUNNY, "Dice roll", "кубик", Replay, DiceRoll),
    motion!(G_FUNNY, "Cat and mouse", "кошка и мышь", Loop, CatMouse),
    motion!(G_FUNNY, "Banana drop", "банан", Replay, BananaDrop),
    motion!(G_ABSURD, "Rainbow", "радуга", Replay, Rainbow),
    motion!(G_ABSURD, "Glitch", "глитч", Replay, Glitch),
    motion!(G_ABSURD, "CRT power on", "ЭЛТ включается", Replay, Crt),
    motion!(G_ABSURD, "Matrix rain", "матрица", Loop, MatrixRain),
    motion!(G_ABSURD, "Worm", "червяк", Replay, Worm),
    motion!(G_ABSURD, "Jellyfish", "медуза", Replay, Jellyfish),
    motion!(G_ABSURD, "Popcorn", "попкорн", Replay, Popcorn),
    motion!(
        G_ABSURD,
        "Balloon inflate",
        "шарик надувается",
        Replay,
        BalloonInflate
    ),
    motion!(
        G_ABSURD,
        "Balloon pop",
        "шарик лопается",
        Replay,
        BalloonPop
    ),
    motion!(G_ABSURD, "Yo-yo", "йо-йо", Replay, YoYo),
    motion!(
        G_ABSURD,
        "Magnetic button",
        "магнит",
        Replay,
        MagneticButton
    ),
    motion!(
        G_ABSURD,
        "Drunk button",
        "пьяная кнопка",
        Replay,
        DrunkButton
    ),
    motion!(G_ABSURD, "Disco", "дискотека", Loop, Disco),
    motion!(
        G_ABSURD,
        "Wobble text",
        "дрожащий текст",
        Replay,
        WobbleText
    ),
    motion!(G_ABSURD, "Trampoline", "батут", Replay, Trampoline),
    motion!(G_ABSURD, "Black hole", "чёрная дыра", Loop, BlackHole),
];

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
    motion_generation: Vec<u64>,
    motion_on: Vec<bool>,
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
            motion_generation: vec![0; MOTION_SPECS.len()],
            motion_on: MOTION_SPECS
                .iter()
                .map(|spec| spec.interaction == Interaction::Loop)
                .collect(),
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
            Page::Motion => self.motion_page(palette, window, cx).into_any_element(),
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
            .on_action(cx.listener(|this, _: &ShowMotion, _, cx| {
                this.set_page(Page::Motion, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowPalette, _, cx| {
                this.set_page(Page::Palette, cx);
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

// ---------------------------------------------------------------------------
// Motion catalog helpers
// ---------------------------------------------------------------------------

fn motion_stage(palette: &Palette) -> Div {
    div()
        .relative()
        .w_full()
        .h(px(86.))
        .overflow_hidden()
        .rounded(px(RADIUS_CONTROL))
        .bg(palette.content)
        .border_1()
        .border_color(palette.border.opacity(0.65))
        .flex()
        .items_center()
        .justify_center()
}

fn motion_stage_with(palette: &Palette, content: impl IntoElement) -> AnyElement {
    motion_stage(palette).child(content).into_any_element()
}

fn play<E, F>(element: E, id: impl Into<ElementId>, animation: Animation, animator: F) -> AnyElement
where
    E: IntoElement + 'static,
    F: Fn(E, f32) -> E + 'static,
{
    element
        .with_animation(id, animation, animator)
        .into_any_element()
}

fn presence_progress(
    index: usize,
    on: bool,
    window: &mut Window,
    cx: &mut Context<Checker>,
) -> Option<f32> {
    let sample = Presence::new(("motion-presence", index.to_string()), on)
        .transition(Transition::new(Duration::from_millis(200)).easing(Easing::EaseOut))
        .sample(window, cx);
    sample.should_render().then_some(sample.progress)
}

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn ease_out_bounce(t: f32) -> f32 {
    const N1: f32 = 7.5625;
    const D1: f32 = 2.75;
    if t < 1.0 / D1 {
        N1 * t * t
    } else if t < 2.0 / D1 {
        let t = t - 1.5 / D1;
        N1 * t * t + 0.75
    } else if t < 2.5 / D1 {
        let t = t - 2.25 / D1;
        N1 * t * t + 0.9375
    } else {
        let t = t - 2.625 / D1;
        N1 * t * t + 0.984375
    }
}

fn ease_out_elastic(t: f32) -> f32 {
    if t <= 0.0 {
        0.0
    } else if t >= 1.0 {
        1.0
    } else {
        (2.0_f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * 2.094_395).sin() + 1.0).clamp(0.0, 1.35)
    }
}

fn wave(t: f32) -> f32 {
    (t * std::f32::consts::TAU).sin() * 0.5 + 0.5
}

fn mini_button(palette: &Palette, label: &'static str) -> Div {
    h_flex()
        .h(px(22.))
        .px_2()
        .items_center()
        .gap_1()
        .bg(palette.control)
        .border_1()
        .border_color(palette.border)
        .rounded(px(RADIUS_CONTROL))
        .text_color(palette.text)
        .child(div().child(label))
}

fn mini_menu(palette: &Palette, title: &'static str) -> Div {
    v_flex()
        .w(px(126.))
        .p_1()
        .gap_1()
        .bg(palette.panel)
        .border_1()
        .border_color(palette.border)
        .rounded(px(RADIUS_CONTROL))
        .shadow_md()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(mini_menu_row(palette, "Открыть"))
        .child(mini_menu_row(palette, "Сохранить"))
}

fn mini_menu_row(palette: &Palette, label: &'static str) -> Div {
    h_flex()
        .h(px(13.))
        .px_1()
        .gap_1()
        .items_center()
        .rounded(px(2.))
        .text_color(palette.text)
        .child(
            div()
                .w(px(6.))
                .h(px(6.))
                .rounded(px(1.))
                .bg(palette.text_muted),
        )
        .child(div().text_sm().child(label))
}

fn mini_panel(palette: &Palette, title: &'static str) -> Div {
    v_flex()
        .w(px(150.))
        .p_2()
        .gap_1()
        .bg(palette.panel)
        .border_1()
        .border_color(palette.border)
        .rounded(px(RADIUS_CONTROL))
        .shadow_md()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .text_sm()
                .text_color(palette.text_muted)
                .child("Настройки элемента"),
        )
        .child(
            div()
                .text_sm()
                .text_color(palette.text_muted)
                .child("Применить · Отмена"),
        )
}

fn mini_row(palette: &Palette, label: &'static str, active: bool) -> Div {
    h_flex()
        .w(px(150.))
        .h(px(16.))
        .px_1()
        .gap_1()
        .items_center()
        .rounded(px(2.))
        .bg(if active {
            palette.row_selected
        } else {
            palette.window.opacity(0.0)
        })
        .text_color(if active {
            palette.row_selected_text
        } else {
            palette.text
        })
        .child(div().w(px(7.)).h(px(7.)).rounded(px(1.)).bg(if active {
            palette.accent
        } else {
            palette.text_muted
        }))
        .child(div().text_sm().child(label))
}

fn mini_dot(size: f32, color: Hsla) -> Div {
    div()
        .w(px(size))
        .h(px(size))
        .rounded_full()
        .bg(color)
        .flex_shrink_0()
}

const MOTION_ROWS: [&str; 6] = [
    "Cargo.toml",
    "README.md",
    "src",
    "themes",
    "examples",
    "target",
];

fn render_demo(
    demo: Demo,
    palette: &Palette,
    index: usize,
    generation: u64,
    on: bool,
    window: &mut Window,
    cx: &mut Context<Checker>,
) -> AnyElement {
    let palette = *palette;
    let replay_id = ("motion", ((index as u64) << 32) | generation);
    let loop_id = ("motion-loop", index);

    match demo {
        Demo::FadeIn => {
            let b = div().size(px(44.)).rounded(px(8.)).bg(palette.accent);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(700)),
                    move |el, t| el.opacity(t),
                ),
            )
        }
        Demo::FadeOut => {
            let b = div().size(px(44.)).rounded(px(8.)).bg(palette.info);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(800)),
                    move |el, t| el.opacity(1.0 - t),
                ),
            )
        }
        Demo::SlideTop => {
            let b = div()
                .absolute()
                .left(px(115.))
                .top(px(-50.))
                .size(px(44.))
                .rounded(px(8.))
                .bg(palette.info);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(650)).with_easing(ease_out_cubic),
                    move |el, t| el.top(px(-50.0 + 71.0 * t)),
                ),
            )
        }
        Demo::SlideBottom => {
            let b = div()
                .absolute()
                .left(px(115.))
                .top(px(86.))
                .size(px(44.))
                .rounded(px(8.))
                .bg(palette.success);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(650)).with_easing(ease_out_cubic),
                    move |el, t| el.top(px(86.0 - 65.0 * t)),
                ),
            )
        }
        Demo::SlideLeft => {
            let b = div()
                .absolute()
                .left(px(-50.))
                .top(px(21.))
                .size(px(44.))
                .rounded(px(8.))
                .bg(palette.warning);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(650)).with_easing(ease_out_cubic),
                    move |el, t| el.left(px(-50.0 + 165.0 * t)),
                ),
            )
        }
        Demo::SlideRight => {
            let b = div()
                .absolute()
                .left(px(274.))
                .top(px(21.))
                .size(px(44.))
                .rounded(px(8.))
                .bg(palette.danger);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(650)).with_easing(ease_out_cubic),
                    move |el, t| el.left(px(274.0 - 159.0 * t)),
                ),
            )
        }
        Demo::PopIn => {
            let b = div().size(px(44.)).rounded(px(8.)).bg(palette.accent);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(620)),
                    move |el, t| {
                        let s = ease_out_elastic(t).clamp(0.01, 1.15);
                        el.w(px(44.0 * s))
                            .h(px(44.0 * s))
                            .rounded(px(8.0 * s))
                            .opacity(t.min(1.0))
                    },
                ),
            )
        }
        Demo::BounceDrop => {
            let b = div()
                .absolute()
                .left(px(115.))
                .top(px(-49.))
                .size(px(44.))
                .rounded_full()
                .bg(palette.warning);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |el, t| el.top(px(-49.0 + 70.0 * ease_out_bounce(t))),
                ),
            )
        }
        Demo::UnfoldHeight => {
            let b = v_flex()
                .w(px(150.))
                .h(px(0.))
                .overflow_hidden()
                .p_1()
                .gap_1()
                .bg(palette.panel)
                .border_1()
                .border_color(palette.border)
                .rounded(px(RADIUS_CONTROL))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Секция"),
                )
                .child(mini_row(&palette, "Первый пункт", false))
                .child(mini_row(&palette, "Второй пункт", false))
                .child(mini_row(&palette, "Третий пункт", false));
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(700)).with_easing(ease_out_cubic),
                    move |el, t| el.h(px(64.0 * t)),
                ),
            )
        }
        Demo::UnfoldWidth => {
            let b = h_flex()
                .w(px(0.))
                .h(px(44.))
                .overflow_hidden()
                .p_1()
                .gap_1()
                .items_center()
                .bg(palette.panel)
                .border_1()
                .border_color(palette.border)
                .rounded(px(RADIUS_CONTROL))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Ширина"),
                )
                .child(mini_button(&palette, "Да"));
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(700)).with_easing(ease_out_cubic),
                    move |el, t| el.w(px(170.0 * t)),
                ),
            )
        }
        Demo::RevealBorder => {
            let b = div()
                .size(px(80.))
                .rounded(px(8.))
                .bg(palette.panel)
                .border_4()
                .border_color(palette.accent.opacity(0.0));
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(800)),
                    move |el, t| {
                        el.border_color(palette.accent.opacity(t))
                            .bg(palette.panel.opacity(0.35 + 0.65 * t))
                    },
                ),
            )
        }
        Demo::SpringEnter => {
            let target = if generation % 2 == 0 { 0.0 } else { 120.0 };
            let x = spring(
                format!("motion-spring-{index}"),
                target,
                Spring::new(Duration::from_millis(520)).with_damping(0.62),
                window,
                cx,
            );
            let stage = motion_stage(&palette)
                .child(
                    div()
                        .absolute()
                        .left(px(30.))
                        .right(px(30.))
                        .top(px(42.))
                        .h(px(2.))
                        .bg(palette.border),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(30.0 + x))
                        .top(px(26.))
                        .size(px(34.))
                        .rounded_full()
                        .bg(palette.accent),
                );
            stage.into_any_element()
        }
        Demo::Dropdown => {
            let mut stage = motion_stage(&palette).child(mini_button(&palette, "Файл ▾"));
            if let Some(p) = presence_progress(index, on, window, cx) {
                stage = stage.child(
                    div().absolute().left(px(86.)).top(px(20.)).child(
                        mini_menu(&palette, "Файл")
                            .opacity(p)
                            .relative()
                            .top(px((1.0 - p) * 8.0)),
                    ),
                );
            }
            stage.into_any_element()
        }
        Demo::ContextMenu => {
            let mut stage = motion_stage(&palette).child(mini_row(&palette, "README.md", true));
            if let Some(p) = presence_progress(index, on, window, cx) {
                stage = stage.child(
                    div().absolute().left(px(92.)).top(px(18.)).child(
                        mini_menu(&palette, "Действия")
                            .opacity(p)
                            .relative()
                            .top(px((1.0 - p) * 6.0)),
                    ),
                );
            }
            stage.into_any_element()
        }
        Demo::Popover => {
            let mut stage = motion_stage(&palette).child(mini_button(&palette, "Свойства"));
            if let Some(p) = presence_progress(index, on, window, cx) {
                stage = stage.child(
                    div().absolute().left(px(80.)).top(px(14.)).child(
                        mini_panel(&palette, "Popover")
                            .opacity(p)
                            .relative()
                            .top(px((1.0 - p) * 10.0)),
                    ),
                );
            }
            stage.into_any_element()
        }
        Demo::Tooltip => {
            let mut stage = motion_stage(&palette).child(mini_button(&palette, "?"));
            if let Some(p) = presence_progress(index, on, window, cx) {
                stage = stage.child(
                    div()
                        .absolute()
                        .left(px(92.))
                        .top(px(28.))
                        .px_2()
                        .py_1()
                        .bg(palette.text)
                        .text_color(palette.window)
                        .rounded(px(3.))
                        .text_sm()
                        .opacity(p)
                        .child("Подсказка"),
                );
            }
            stage.into_any_element()
        }
        Demo::Dialog => {
            if let Some(p) = presence_progress(index, on, window, cx) {
                motion_stage(&palette)
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(palette.window.opacity(0.55 * p)),
                    )
                    .child(
                        mini_panel(&palette, "Перезаписать?")
                            .opacity(p)
                            .relative()
                            .top(px((1.0 - p) * 10.0)),
                    )
                    .into_any_element()
            } else {
                motion_stage(&palette).into_any_element()
            }
        }
        Demo::Sheet => {
            if let Some(p) = presence_progress(index, on, window, cx) {
                motion_stage(&palette)
                    .child(
                        mini_panel(&palette, "Панель")
                            .absolute()
                            .right(px(-150.0 + 150.0 * p))
                            .top(px(10.)),
                    )
                    .into_any_element()
            } else {
                motion_stage(&palette).into_any_element()
            }
        }
        Demo::Toast => {
            if let Some(p) = presence_progress(index, on, window, cx) {
                motion_stage(&palette)
                    .child(
                        v_flex()
                            .absolute()
                            .right(px(-150.0 + 150.0 * p))
                            .top(px(18.))
                            .w(px(142.))
                            .p_2()
                            .gap_1()
                            .bg(palette.panel)
                            .border_1()
                            .border_color(palette.success)
                            .rounded(px(RADIUS_CONTROL))
                            .shadow_md()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Файл сохранён"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(palette.text_muted)
                                    .child("README.md · 14,8 КБ"),
                            ),
                    )
                    .into_any_element()
            } else {
                motion_stage(&palette).into_any_element()
            }
        }
        Demo::ToastStack => {
            if let Some(p) = presence_progress(index, on, window, cx) {
                let mut stage = motion_stage(&palette);
                for (i, label) in ["Сохранено", "Скопировано", "Удалено"].iter().enumerate()
                {
                    stage = stage.child(
                        div()
                            .absolute()
                            .right(px(-150.0 + 150.0 * p + i as f32 * 6.0))
                            .top(px(6.0 + i as f32 * 25.0))
                            .w(px(140.))
                            .px_2()
                            .py_1()
                            .bg(palette.panel)
                            .border_1()
                            .border_color(palette.border)
                            .rounded(px(RADIUS_CONTROL))
                            .text_sm()
                            .opacity(p)
                            .child(*label),
                    );
                }
                stage.into_any_element()
            } else {
                motion_stage(&palette).into_any_element()
            }
        }
        Demo::CommandPalette => {
            if let Some(p) = presence_progress(index, on, window, cx) {
                motion_stage(&palette)
                    .child(
                        v_flex()
                            .w(px(210.))
                            .p_1()
                            .gap_1()
                            .bg(palette.panel)
                            .border_1()
                            .border_color(palette.border)
                            .rounded(px(RADIUS_CONTROL))
                            .shadow_md()
                            .opacity(p)
                            .relative()
                            .top(px((1.0 - p) * 10.0))
                            .child(
                                h_flex()
                                    .h(px(20.))
                                    .px_1()
                                    .items_center()
                                    .gap_1()
                                    .bg(palette.content)
                                    .border_1()
                                    .border_color(palette.border)
                                    .rounded(px(3.))
                                    .child(
                                        Icon::new(IconName::Search)
                                            .xsmall()
                                            .text_color(palette.text_muted),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(palette.text_muted)
                                            .child("Найти команду…"),
                                    ),
                            )
                            .child(mini_menu_row(&palette, "Открыть файл"))
                            .child(mini_menu_row(&palette, "Переименовать"))
                            .child(mini_menu_row(&palette, "Скопировать путь")),
                    )
                    .into_any_element()
            } else {
                motion_stage(&palette).into_any_element()
            }
        }
        Demo::MenuCascade => {
            if let Some(p) = presence_progress(index, on, window, cx) {
                let second = ((p - 0.4) / 0.6).clamp(0.0, 1.0);
                motion_stage(&palette)
                    .child(
                        mini_menu(&palette, "Файл")
                            .absolute()
                            .left(px(30.))
                            .top(px(14.))
                            .opacity(p)
                            .relative()
                            .top(px((1.0 - p) * 6.0)),
                    )
                    .child(
                        mini_menu(&palette, "Ещё")
                            .absolute()
                            .left(px(140.))
                            .top(px(22.))
                            .opacity(second),
                    )
                    .into_any_element()
            } else {
                motion_stage(&palette).into_any_element()
            }
        }
        Demo::AccordionMotion => {
            if let Some(p) = presence_progress(index, on, window, cx) {
                motion_stage(&palette)
                    .child(
                        v_flex()
                            .w(px(190.))
                            .bg(palette.panel)
                            .border_1()
                            .border_color(palette.border)
                            .rounded(px(RADIUS_CONTROL))
                            .overflow_hidden()
                            .child(
                                h_flex()
                                    .h(px(22.))
                                    .px_2()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        Icon::new(IconName::ChevronDown)
                                            .xsmall()
                                            .text_color(palette.text_muted),
                                    )
                                    .child(div().text_sm().child("Дополнительно")),
                            )
                            .child(
                                v_flex()
                                    .h(px(54.0 * p))
                                    .px_2()
                                    .gap_1()
                                    .overflow_hidden()
                                    .bg(palette.content)
                                    .child(mini_row(&palette, "Параметр 1", false))
                                    .child(mini_row(&palette, "Параметр 2", false))
                                    .child(mini_row(&palette, "Параметр 3", false)),
                            ),
                    )
                    .into_any_element()
            } else {
                motion_stage(&palette).into_any_element()
            }
        }
        Demo::WindowOpen => {
            if let Some(p) = presence_progress(index, on, window, cx) {
                motion_stage(&palette)
                    .child(
                        v_flex()
                            .w(px(120.0 + 70.0 * p))
                            .h(px(38.0 + 40.0 * p))
                            .bg(palette.panel)
                            .border_1()
                            .border_color(palette.border)
                            .rounded(px(RADIUS_CONTROL))
                            .overflow_hidden()
                            .opacity(p)
                            .child(
                                h_flex()
                                    .h(px(18.))
                                    .px_2()
                                    .items_center()
                                    .bg(palette.chrome)
                                    .border_b_1()
                                    .border_color(palette.border)
                                    .child(div().text_sm().child("Окно")),
                            )
                            .child(
                                v_flex()
                                    .p_1()
                                    .gap_1()
                                    .child(div().h(px(8.)).w_full().bg(palette.control))
                                    .child(div().h(px(8.)).w_2_3().bg(palette.control)),
                            ),
                    )
                    .into_any_element()
            } else {
                motion_stage(&palette).into_any_element()
            }
        }
        Demo::ListStagger => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |_, t| {
                        v_flex().gap_1().children((0..5).map(|i| {
                            let p = ((t - i as f32 * 0.12) / 0.45).clamp(0.0, 1.0);
                            mini_row(&palette, MOTION_ROWS[i], false)
                                .opacity(p)
                                .relative()
                                .left(px((1.0 - p) * -24.0))
                        }))
                    },
                ),
            )
        }
        Demo::RowSweep => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |_, t| {
                        let y = 4.0 + 17.0 * ((t * 3.0) % 1.0);
                        let mut stack = v_flex().relative().w(px(160.)).h(px(76.)).child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .top(px(y))
                                .h(px(16.))
                                .bg(palette.row_hover),
                        );
                        for row in MOTION_ROWS.iter().take(4) {
                            stack = stack.child(mini_row(&palette, row, false));
                        }
                        stack
                    },
                ),
            )
        }
        Demo::TableSort => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(750)).with_easing(ease_out_cubic),
                    move |_, t| {
                        let mut stack = v_flex().relative().w(px(170.)).h(px(76.));
                        for (i, row) in MOTION_ROWS.iter().take(4).enumerate() {
                            let from = i as f32 * 17.0;
                            let to = match i {
                                0 => 34.0,
                                1 => 0.0,
                                2 => 51.0,
                                _ => 17.0,
                            };
                            stack = stack.child(
                                mini_row(&palette, row, i == 1)
                                    .absolute()
                                    .left_0()
                                    .top(px(from + (to - from) * t)),
                            );
                        }
                        stack
                    },
                ),
            )
        }
        Demo::TreeExpand => {
            if let Some(p) = presence_progress(index, on, window, cx) {
                motion_stage_with(
                    &palette,
                    v_flex()
                        .w(px(160.))
                        .gap_1()
                        .child(
                            h_flex()
                                .h(px(16.))
                                .items_center()
                                .gap_1()
                                .child(
                                    Icon::new(IconName::ChevronDown)
                                        .xsmall()
                                        .text_color(palette.text_muted),
                                )
                                .child(div().text_sm().child("themes")),
                        )
                        .child(
                            v_flex()
                                .h(px(34.0 * p))
                                .overflow_hidden()
                                .gap_1()
                                .child(mini_row(&palette, "family-dark.json", false).ml_4())
                                .child(mini_row(&palette, "family-light.json", false).ml_4()),
                        ),
                )
            } else {
                motion_stage_with(&palette, mini_row(&palette, "themes", false))
            }
        }
        Demo::CheckDraw => {
            let b = div()
                .size(px(34.))
                .rounded(px(4.))
                .border_2()
                .border_color(palette.accent)
                .bg(palette.content)
                .flex()
                .items_center()
                .justify_center();
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(600)),
                    move |el, t| {
                        el.child(
                            div()
                                .text_xl()
                                .text_color(palette.accent)
                                .opacity(t)
                                .child("✓"),
                        )
                    },
                ),
            )
        }
        Demo::MarqueeSelect => {
            let b = div()
                .w(px(10.))
                .h(px(10.))
                .border_1()
                .border_dashed()
                .border_color(palette.accent)
                .bg(palette.accent.opacity(0.08));
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(700)).with_easing(ease_out_cubic),
                    move |el, t| el.w(px(10.0 + 120.0 * t)).h(px(10.0 + 46.0 * t)),
                ),
            )
        }
        Demo::DragRow => {
            let b = mini_row(&palette, "README.md", true).shadow_sm();
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(800)).with_easing(ease_out_cubic),
                    move |el, t| {
                        el.relative()
                            .left(px(-40.0 + 80.0 * t))
                            .opacity(0.55 + 0.45 * t)
                    },
                ),
            )
        }
        Demo::InlineRename => {
            if let Some(p) = presence_progress(index, on, window, cx) {
                motion_stage_with(
                    &palette,
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(mini_row(&palette, "README.md", false))
                        .child(
                            div()
                                .w(px(120.0 * p))
                                .h(px(20.))
                                .px_1()
                                .bg(palette.content)
                                .border_1()
                                .border_color(palette.accent)
                                .rounded(px(3.))
                                .text_sm()
                                .child("README.md"),
                        ),
                )
            } else {
                motion_stage_with(&palette, mini_row(&palette, "README.md", false))
            }
        }
        Demo::VirtualScroll => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1000)),
                    move |_, t| {
                        v_flex()
                            .relative()
                            .w(px(160.))
                            .h(px(76.))
                            .overflow_hidden()
                            .children((0..7).map(|i| {
                                let y = (i as f32 * 17.0 - 90.0 * t).rem_euclid(119.0) - 17.0;
                                mini_row(&palette, MOTION_ROWS[i % MOTION_ROWS.len()], false)
                                    .absolute()
                                    .left_0()
                                    .top(px(y))
                            }))
                    },
                ),
            )
        }
        Demo::Breadcrumb => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(700)).with_easing(ease_out_cubic),
                    move |_, t| {
                        h_flex()
                            .gap_1()
                            .items_center()
                            .text_sm()
                            .opacity(t)
                            .relative()
                            .left(px((1.0 - t) * 26.0))
                            .child("D:")
                            .child(div().text_color(palette.text_muted).child("›"))
                            .child("Projects")
                            .child(div().text_color(palette.text_muted).child("›"))
                            .child("gpui-kit-theme")
                    },
                ),
            )
        }
        Demo::StatusTicker => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1200)),
                    move |_, t| {
                        h_flex().w(px(230.)).overflow_hidden().child(
                            div()
                                .relative()
                                .left(px(-t * 150.0))
                                .text_sm()
                                .text_color(palette.text_muted)
                                .child("10 объектов · 3 отмечено · 12,4 ГБ свободно · готово"),
                        )
                    },
                ),
            )
        }
        Demo::Sidebar => {
            let mut stage = motion_stage(&palette).child(mini_button(&palette, "☰"));
            if let Some(p) = presence_progress(index, on, window, cx) {
                stage = stage.child(
                    v_flex()
                        .absolute()
                        .left(px(-110.0 + 110.0 * p))
                        .top(px(6.))
                        .w(px(106.))
                        .h(px(74.))
                        .p_1()
                        .gap_1()
                        .bg(palette.chrome)
                        .border_r_1()
                        .border_color(palette.border)
                        .child(mini_row(&palette, "Списки", true))
                        .child(mini_row(&palette, "Архив", false))
                        .child(mini_row(&palette, "Настройки", false)),
                );
            }
            stage.into_any_element()
        }
        Demo::ButtonPress => {
            let b = mini_button(&palette, "Нажать");
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(360)),
                    move |el, t| {
                        let press = (t * std::f32::consts::PI).sin();
                        el.w(px(82.0 - 8.0 * press))
                            .h(px(22.0 - 4.0 * press))
                            .opacity(0.72 + 0.28 * (1.0 - press))
                    },
                ),
            )
        }
        Demo::ButtonLift => {
            let b = mini_button(&palette, "Навести").shadow_sm();
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(500)).with_easing(ease_out_cubic),
                    move |el, t| el.relative().top(px(-8.0 * t)).shadow_md(),
                ),
            )
        }
        Demo::SwitchSpring => {
            let b = div()
                .relative()
                .w(px(44.))
                .h(px(22.))
                .rounded_full()
                .bg(palette.control)
                .border_1()
                .border_color(palette.border);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |el, t| {
                        let x = (2.0 + 18.0 * ease_out_elastic(t)).clamp(2.0, 26.0);
                        el.bg(if t > 0.5 {
                            palette.accent.opacity(0.35)
                        } else {
                            palette.control
                        })
                        .child(
                            div()
                                .absolute()
                                .left(px(x))
                                .top(px(2.))
                                .size(px(16.))
                                .rounded_full()
                                .bg(palette.accent),
                        )
                    },
                ),
            )
        }
        Demo::RadioPulse => {
            let b = div()
                .relative()
                .size(px(48.))
                .flex()
                .items_center()
                .justify_center();
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(800)),
                    move |el, t| {
                        el.child(
                            div()
                                .absolute()
                                .size(px(12.0 + 30.0 * t))
                                .rounded_full()
                                .border_2()
                                .border_color(palette.accent.opacity(1.0 - t)),
                        )
                        .child(div().size(px(12.)).rounded_full().bg(palette.accent))
                    },
                ),
            )
        }
        Demo::SliderThumb => {
            let b = div().relative().w(px(150.)).h(px(22.));
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(800)).with_easing(ease_out_cubic),
                    move |el, t| {
                        let x = 7.0 + 136.0 * t;
                        el.child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(9.))
                                .w(px(150.))
                                .h(px(4.))
                                .rounded_full()
                                .bg(palette.control),
                        )
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(9.))
                                .w(px(x))
                                .h(px(4.))
                                .rounded_full()
                                .bg(palette.accent),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px(x - 7.0))
                                .top(px(2.))
                                .size(px(14.))
                                .rounded_full()
                                .bg(palette.accent)
                                .shadow_sm(),
                        )
                    },
                ),
            )
        }
        Demo::InputFocus => {
            let input = |p: f32| {
                div()
                    .w(px(164.))
                    .h(px(26.))
                    .px_2()
                    .flex()
                    .items_center()
                    .bg(palette.content)
                    .border_2()
                    .border_color(palette.accent.opacity(p))
                    .rounded(px(RADIUS_CONTROL))
                    .text_sm()
                    .text_color(palette.text_muted)
                    .child("Фильтр по имени")
            };
            if let Some(p) = presence_progress(index, on, window, cx) {
                motion_stage_with(&palette, input(p))
            } else {
                motion_stage_with(&palette, input(0.0))
            }
        }
        Demo::CheckboxDraw => {
            let b = div()
                .relative()
                .size(px(28.))
                .rounded(px(4.))
                .border_2()
                .border_color(palette.accent)
                .bg(palette.content);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(650)),
                    move |el, t| {
                        el.bg(palette.accent.opacity(t)).child(
                            div()
                                .text_lg()
                                .text_color(palette.text_on_accent)
                                .opacity(t)
                                .child("✓"),
                        )
                    },
                ),
            )
        }
        Demo::TabIndicator => {
            let b = div().relative().w(px(180.)).h(px(28.));
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(750)).with_easing(ease_out_cubic),
                    move |el, t| {
                        el.child(
                            h_flex()
                                .w_full()
                                .gap_1()
                                .children(["Файл", "Правка", "Вид"].map(|label| {
                                    div().w(px(52.)).text_sm().text_center().child(label)
                                })),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px(10.0 + 60.0 * t))
                                .bottom_0()
                                .w(px(46.))
                                .h(px(2.))
                                .bg(palette.accent),
                        )
                    },
                ),
            )
        }
        Demo::ProgressFill => {
            let b = div().relative().w(px(180.)).h(px(34.));
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(900)).with_easing(ease_out_cubic),
                    move |el, t| {
                        el.child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(10.))
                                .w(px(180.))
                                .h(px(8.))
                                .rounded_full()
                                .bg(palette.control),
                        )
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(10.))
                                .w(px(180.0 * t))
                                .h(px(8.))
                                .rounded_full()
                                .bg(palette.accent),
                        )
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(22.))
                                .text_sm()
                                .text_color(palette.text_muted)
                                .child(format!("{}%", (t * 100.0) as u32)),
                        )
                    },
                ),
            )
        }
        Demo::Spinner => {
            let dot = move |i: usize, t: f32| {
                let phase = (t + i as f32 / 8.0).fract();
                let angle = (t + i as f32 / 8.0) * std::f32::consts::TAU;
                div()
                    .absolute()
                    .left(px(19.0 + angle.cos() * 14.0))
                    .top(px(19.0 + angle.sin() * 14.0))
                    .size(px(6.))
                    .rounded_full()
                    .bg(palette.accent.opacity(0.15 + 0.85 * (1.0 - phase)))
            };
            if on {
                let b = div().relative().size(px(44.));
                motion_stage_with(
                    &palette,
                    play(
                        b,
                        loop_id,
                        Animation::new(Duration::from_millis(900))
                            .repeat()
                            .with_max_fps(30.0),
                        move |el, t| el.children((0..8).map(|i| dot(i, t))),
                    ),
                )
            } else {
                motion_stage_with(
                    &palette,
                    div().size(px(8.)).rounded_full().bg(palette.accent),
                )
            }
        }
        Demo::Stepper => {
            let b = div().relative().w(px(210.)).h(px(42.));
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(1000)).with_easing(ease_out_cubic),
                    move |el, t| {
                        el.child(
                            div()
                                .absolute()
                                .left(px(10.))
                                .top(px(20.))
                                .w(px(190.))
                                .h(px(2.))
                                .bg(palette.control),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px(10.))
                                .top(px(20.))
                                .w(px(190.0 * t))
                                .h(px(2.))
                                .bg(palette.accent),
                        )
                        .children((0..4).map(|i| {
                            let done = i as f32 / 3.0 <= t;
                            div()
                                .absolute()
                                .left(px(3.0 + i as f32 * 62.0))
                                .top(px(13.))
                                .size(px(16.))
                                .rounded_full()
                                .bg(if done {
                                    palette.accent
                                } else {
                                    palette.control
                                })
                                .border_1()
                                .border_color(palette.border)
                        }))
                    },
                ),
            )
        }
        Demo::Pagination => {
            let b = div().relative().w(px(190.)).h(px(28.));
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(700)).with_easing(ease_out_cubic),
                    move |el, t| {
                        el.children((0..4).map(|i| {
                            div()
                                .absolute()
                                .left(px(8.0 + i as f32 * 36.0))
                                .top(px(4.))
                                .w(px(28.))
                                .h(px(20.))
                                .rounded(px(3.))
                                .text_sm()
                                .text_center()
                                .bg(if i == 0 {
                                    palette.control
                                } else {
                                    palette.window.opacity(0.0)
                                })
                                .child(format!("{}", i + 1))
                        }))
                        .child(
                            div()
                                .absolute()
                                .left(px(8.0 + 108.0 * t))
                                .top(px(4.))
                                .w(px(28.))
                                .h(px(20.))
                                .rounded(px(3.))
                                .border_1()
                                .border_color(palette.accent),
                        )
                    },
                ),
            )
        }
        Demo::Typewriter => {
            const TEXT: &str = "Семейная тема";
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1200)),
                    move |_, t| {
                        let n = (t * TEXT.chars().count() as f32) as usize;
                        div()
                            .text_lg()
                            .text_color(palette.text)
                            .child(TEXT.chars().take(n).collect::<String>())
                    },
                ),
            )
        }
        Demo::TextMarquee => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1400)),
                    move |_, t| {
                        h_flex().w(px(230.)).overflow_hidden().child(
                            div()
                                .relative()
                                .left(px(-t * 180.0))
                                .text_sm()
                                .text_color(palette.text)
                                .child("Семейная тема — один кит на все приложения · "),
                        )
                    },
                ),
            )
        }
        Demo::Counter => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1000)).with_easing(ease_out_cubic),
                    move |_, t| {
                        div()
                            .text_2xl()
                            .text_color(palette.accent)
                            .child(format!("{}", (t * 1023.0) as u32))
                    },
                ),
            )
        }
        Demo::NumberFlip => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |_, t| {
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(palette.text)
                            .child(format!("{:04}", (t * 9999.0) as u32))
                    },
                ),
            )
        }
        Demo::ChartLine => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(900)).with_easing(ease_out_cubic),
                    move |_, t| {
                        let values = [0.2, 0.7, 0.4, 0.9, 0.6, 1.0, 0.5];
                        h_flex().items_end().gap_1().h(px(70.)).children(
                            values.iter().enumerate().map(|(i, value)| {
                                let p =
                                    ((t * values.len() as f32 - i as f32) / 1.5).clamp(0.0, 1.0);
                                div()
                                    .w(px(12.))
                                    .h(px(10.0 + *value * 50.0 * p))
                                    .rounded_t(px(2.))
                                    .bg(palette.accent.opacity(0.45 + 0.55 * p))
                            }),
                        )
                    },
                ),
            )
        }
        Demo::BarGrow => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(850)).with_easing(ease_out_cubic),
                    move |_, t| {
                        let values = [0.5, 0.85, 0.35, 0.95, 0.6];
                        h_flex()
                            .items_end()
                            .gap_2()
                            .h(px(70.))
                            .children(values.iter().map(|value| {
                                div()
                                    .w(px(18.))
                                    .h(px(8.0 + *value * 56.0 * t))
                                    .bg(palette.accent)
                                    .rounded_t(px(2.))
                            }))
                    },
                ),
            )
        }
        Demo::PieSweep => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |_, t| {
                        let glyph = if t < 0.25 {
                            "○"
                        } else if t < 0.5 {
                            "◔"
                        } else if t < 0.75 {
                            "◑"
                        } else {
                            "●"
                        };
                        div().text_3xl().text_color(palette.accent).child(glyph)
                    },
                ),
            )
        }
        Demo::Sparkline => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |_, t| {
                        h_flex()
                            .items_end()
                            .gap_1()
                            .h(px(64.))
                            .children((0..18).map(|i| {
                                let value = wave(t + i as f32 / 5.0);
                                div()
                                    .w(px(4.))
                                    .h(px(6.0 + value * 46.0))
                                    .bg(palette.info.opacity(0.35 + 0.65 * value))
                            }))
                    },
                ),
            )
        }
        Demo::DiffReveal => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |_, t| {
                        let lines = [
                            "12  \"theme\": \"system\"",
                            "-13 \"scale\": 1.0",
                            "+14 \"scale\": 1.25",
                        ];
                        v_flex()
                            .gap_1()
                            .children(lines.iter().enumerate().map(|(i, line)| {
                                let p = ((t * 3.0 - i as f32) / 1.2).clamp(0.0, 1.0);
                                let color = if line.starts_with('+') {
                                    palette.success
                                } else if line.starts_with('-') {
                                    palette.danger
                                } else {
                                    palette.text_muted
                                };
                                div()
                                    .text_sm()
                                    .text_color(color)
                                    .opacity(p)
                                    .relative()
                                    .left(px((1.0 - p) * -18.0))
                                    .child(*line)
                            }))
                    },
                ),
            )
        }
        Demo::Shimmer => {
            let skeleton = v_flex()
                .relative()
                .w(px(180.))
                .h(px(50.))
                .justify_center()
                .gap_1()
                .overflow_hidden()
                .child(
                    div()
                        .h(px(10.))
                        .w_full()
                        .rounded(px(2.))
                        .bg(palette.control),
                )
                .child(div().h(px(10.)).w_2_3().rounded(px(2.)).bg(palette.control))
                .child(div().h(px(10.)).w_1_2().rounded(px(2.)).bg(palette.control));
            if on {
                motion_stage_with(
                    &palette,
                    play(
                        skeleton,
                        loop_id,
                        Animation::new(Duration::from_millis(1100))
                            .repeat()
                            .with_max_fps(30.0),
                        move |el, t| {
                            el.child(
                                div()
                                    .absolute()
                                    .left(px(-60.0 + 240.0 * t))
                                    .top_0()
                                    .w(px(54.))
                                    .h_full()
                                    .bg(palette.text.opacity(0.08)),
                            )
                        },
                    ),
                )
            } else {
                motion_stage_with(&palette, skeleton)
            }
        }
        Demo::LoadingDots => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |_, t| {
                        h_flex().gap_2().items_center().children((0..3).map(|i| {
                            let phase = ((t * 3.0 - i as f32).rem_euclid(3.0)).clamp(0.0, 1.0);
                            let lift = (1.0 - (2.0 * phase - 1.0).abs()).clamp(0.0, 1.0);
                            div()
                                .size(px(7.0 + 4.0 * lift))
                                .rounded_full()
                                .bg(palette.text_muted.opacity(0.35 + 0.65 * lift))
                        }))
                    },
                ),
            )
        }
        Demo::CursorBlink => {
            let text = h_flex().gap_1().items_center().text_sm().child("README");
            if on {
                motion_stage_with(
                    &palette,
                    play(
                        text,
                        loop_id,
                        Animation::new(Duration::from_millis(1000))
                            .repeat()
                            .with_max_fps(30.0),
                        move |el, t| {
                            el.child(
                                div()
                                    .w(px(2.))
                                    .h(px(16.))
                                    .bg(palette.text)
                                    .opacity(if t < 0.5 { 1.0 } else { 0.0 }),
                            )
                        },
                    ),
                )
            } else {
                motion_stage_with(
                    &palette,
                    h_flex()
                        .gap_1()
                        .items_center()
                        .text_sm()
                        .child("README")
                        .child(div().w(px(2.)).h(px(16.)).bg(palette.text)),
                )
            }
        }
        Demo::Jelly => {
            let b = div()
                .w(px(70.))
                .h(px(40.))
                .rounded(px(12.))
                .bg(palette.accent);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |el, t| {
                        let wobble = (t * std::f32::consts::TAU * 2.0).sin();
                        el.w(px(70.0 + 18.0 * wobble)).h(px(40.0 - 10.0 * wobble))
                    },
                ),
            )
        }
        Demo::RubberBand => {
            let b = div()
                .w(px(60.))
                .h(px(36.))
                .rounded(px(8.))
                .bg(palette.warning);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(700)),
                    move |el, t| {
                        let stretch = (t * std::f32::consts::PI).sin();
                        el.w(px(60.0 + 120.0 * stretch))
                            .h(px(36.0 - 12.0 * stretch))
                    },
                ),
            )
        }
        Demo::GravityDrop => {
            let b = div()
                .absolute()
                .left(px(120.))
                .top(px(-30.))
                .size(px(30.))
                .rounded_full()
                .bg(palette.info);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(1000)),
                    move |el, t| {
                        let squash = 1.0 - (2.0 * t - 1.0).abs();
                        el.top(px(-30.0 + 88.0 * ease_out_bounce(t)))
                            .h(px(30.0 - 8.0 * squash))
                    },
                ),
            )
        }
        Demo::Pendulum => {
            if on {
                let b = div().relative().w(px(180.)).h(px(76.));
                motion_stage_with(
                    &palette,
                    play(
                        b,
                        loop_id,
                        Animation::new(Duration::from_millis(1800))
                            .repeat()
                            .with_max_fps(30.0),
                        move |el, t| {
                            let swing = (t * std::f32::consts::TAU).sin();
                            let x = 90.0 + swing * 58.0;
                            let y = 18.0 + (1.0 - swing.abs()) * 42.0;
                            el.child(
                                div()
                                    .absolute()
                                    .left(px(89.))
                                    .top(px(10.))
                                    .w(px(1.))
                                    .h(px(58.))
                                    .bg(palette.border),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(x - 7.0))
                                    .top(px(y))
                                    .size(px(14.))
                                    .rounded_full()
                                    .bg(palette.accent),
                            )
                        },
                    ),
                )
            } else {
                motion_stage_with(&palette, mini_dot(14.0, palette.accent))
            }
        }
        Demo::Orbit => {
            if on {
                let b = div().relative().size(px(80.));
                motion_stage_with(
                    &palette,
                    play(
                        b,
                        loop_id,
                        Animation::new(Duration::from_millis(1600))
                            .repeat()
                            .with_max_fps(30.0),
                        move |el, t| {
                            let a = t * std::f32::consts::TAU;
                            let b = a + std::f32::consts::PI;
                            el.child(
                                div()
                                    .absolute()
                                    .left(px(35.))
                                    .top(px(35.))
                                    .size(px(10.))
                                    .rounded_full()
                                    .bg(palette.accent),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(40.0 + a.cos() * 30.0 - 5.0))
                                    .top(px(40.0 + a.sin() * 30.0 - 5.0))
                                    .size(px(10.))
                                    .rounded_full()
                                    .bg(palette.info),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(40.0 + b.cos() * 18.0 - 4.0))
                                    .top(px(40.0 + b.sin() * 18.0 - 4.0))
                                    .size(px(8.))
                                    .rounded_full()
                                    .bg(palette.warning),
                            )
                        },
                    ),
                )
            } else {
                motion_stage_with(&palette, mini_dot(10.0, palette.accent))
            }
        }
        Demo::Heartbeat => {
            if on {
                motion_stage_with(
                    &palette,
                    play(
                        div(),
                        loop_id,
                        Animation::new(Duration::from_millis(900))
                            .repeat()
                            .with_max_fps(30.0),
                        move |_, t| {
                            let beat = (1.0 - (t * 3.0).fract()).powi(4);
                            div()
                                .size(px(26.0 + 12.0 * beat))
                                .rounded_full()
                                .bg(palette.danger)
                                .opacity(0.55 + 0.45 * beat)
                        },
                    ),
                )
            } else {
                motion_stage_with(&palette, mini_dot(26.0, palette.danger))
            }
        }
        Demo::Breathing => {
            if on {
                motion_stage_with(
                    &palette,
                    play(
                        div(),
                        loop_id,
                        Animation::new(Duration::from_millis(2200))
                            .repeat()
                            .with_max_fps(30.0),
                        move |_, t| {
                            let v = wave(t);
                            div()
                                .size(px(24.0 + 18.0 * v))
                                .rounded_full()
                                .bg(palette.info)
                                .opacity(0.35 + 0.55 * v)
                        },
                    ),
                )
            } else {
                motion_stage_with(&palette, mini_dot(24.0, palette.info))
            }
        }
        Demo::Shake => {
            let b = mini_button(&palette, "Тряска");
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(700)),
                    move |el, t| {
                        let offset = (t * 50.0).sin() * 8.0 * (1.0 - t);
                        el.relative().left(px(offset))
                    },
                ),
            )
        }
        Demo::Spin => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |_, t| {
                        let a = t * std::f32::consts::TAU;
                        let mut wheel = div().relative().size(px(56.));
                        for i in 0..8 {
                            let angle = a + i as f32 / 8.0 * std::f32::consts::TAU;
                            wheel = wheel.child(
                                div()
                                    .absolute()
                                    .left(px(28.0 + angle.cos() * 20.0 - 3.0))
                                    .top(px(28.0 + angle.sin() * 20.0 - 3.0))
                                    .size(px(6.))
                                    .rounded_full()
                                    .bg(palette.accent.opacity(0.25 + 0.75 * (i as f32 / 8.0))),
                            );
                        }
                        wheel
                    },
                ),
            )
        }
        Demo::CoinFlip => {
            let b = div()
                .w(px(24.))
                .h(px(24.))
                .rounded_full()
                .bg(palette.warning)
                .flex()
                .items_center()
                .justify_center()
                .text_color(palette.window)
                .text_sm()
                .child("₽");
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |el, t| {
                        let width = 24.0 * (1.0 - 0.9 * (2.0 * t - 1.0).abs());
                        el.w(px(width.max(2.0)))
                    },
                ),
            )
        }
        Demo::FlipCard => {
            let b = div()
                .w(px(80.))
                .h(px(52.))
                .rounded(px(6.))
                .bg(palette.panel)
                .border_1()
                .border_color(palette.border)
                .flex()
                .items_center()
                .justify_center()
                .text_lg()
                .child("A");
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |el, t| {
                        let squeeze = (2.0 * t - 1.0).abs();
                        el.w(px((80.0 - 48.0 * squeeze).max(4.0)))
                            .bg(if t < 0.5 {
                                palette.panel
                            } else {
                                palette.control
                            })
                            .child(if t < 0.5 { "A" } else { "B" })
                    },
                ),
            )
        }
        Demo::ElasticButton => {
            let b = mini_button(&palette, "Упруго");
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(800)),
                    move |el, t| {
                        let s = (t * std::f32::consts::PI).sin();
                        el.w(px(82.0 + 28.0 * s)).h(px(22.0 - 6.0 * s))
                    },
                ),
            )
        }
        Demo::Confetti => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1300)),
                    move |_, t| {
                        let colors = [
                            palette.accent,
                            palette.info,
                            palette.success,
                            palette.warning,
                            palette.danger,
                        ];
                        let mut stage = div().relative().w(px(200.)).h(px(80.));
                        for i in 0..20 {
                            let angle = i as f32 * 2.399_963;
                            let radius = 20.0 + (i % 6) as f32 * 9.0;
                            let x = 100.0 + angle.cos() * radius * t;
                            let y = 40.0 - 30.0 + (i % 7) as f32 * 6.0 + 65.0 * t * t;
                            stage = stage.child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px(y))
                                    .w(px(5.))
                                    .h(px(10.))
                                    .rounded(px(1.))
                                    .bg(colors[i % colors.len()])
                                    .opacity((1.0 - t).max(0.0)),
                            );
                        }
                        stage
                    },
                ),
            )
        }
        Demo::Fireworks => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1200)),
                    move |_, t| {
                        let colors = [
                            palette.accent,
                            palette.info,
                            palette.success,
                            palette.warning,
                            palette.danger,
                        ];
                        let mut stage = div().relative().w(px(200.)).h(px(80.)).child(
                            div()
                                .absolute()
                                .left(px(100.0 - 25.0 * t))
                                .top(px(40.0 - 25.0 * t))
                                .size(px(50.0 * t + 8.0))
                                .rounded_full()
                                .bg(colors[0].opacity(0.25 * (1.0 - t))),
                        );
                        for i in 0..18 {
                            let angle = i as f32 / 18.0 * std::f32::consts::TAU;
                            let distance = 58.0 * ease_out_cubic(t);
                            let x = 100.0 + angle.cos() * distance;
                            let y = 40.0 + angle.sin() * distance;
                            stage = stage.child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px(y))
                                    .size(px(4.))
                                    .rounded_full()
                                    .bg(colors[i % colors.len()])
                                    .opacity((1.0 - t).max(0.0)),
                            );
                        }
                        stage
                    },
                ),
            )
        }
        Demo::PartyParrot => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1200)),
                    move |_, t| {
                        let x = 90.0 + (t * std::f32::consts::TAU * 2.0).sin() * 30.0;
                        let y = 22.0 + (t * std::f32::consts::TAU * 4.0).cos() * 10.0;
                        div()
                            .relative()
                            .w(px(180.))
                            .h(px(70.))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px(y))
                                    .text_3xl()
                                    .child("🦜"),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(x + 28.0))
                                    .top(px(y - 8.0))
                                    .text_lg()
                                    .opacity(0.3 + 0.7 * t)
                                    .child("🎉"),
                            )
                    },
                ),
            )
        }
        Demo::Rocket => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1300)),
                    move |_, t| {
                        let y = 74.0 - 100.0 * t;
                        let x = 92.0 + (t * 12.0).sin() * 8.0;
                        div()
                            .relative()
                            .w(px(190.))
                            .h(px(80.))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px(y))
                                    .text_3xl()
                                    .child("🚀"),
                            )
                            .children((0..4).map(|i| {
                                div()
                                    .absolute()
                                    .left(px(x + 10.0 + (i as f32 * 1.7).sin() * 4.0))
                                    .top(px(y + 26.0 + i as f32 * 7.0))
                                    .size(px(4.0 - i as f32 * 0.6))
                                    .rounded_full()
                                    .bg(palette.text_muted.opacity((1.0 - t) * 0.6))
                            }))
                    },
                ),
            )
        }
        Demo::Ufo => {
            if on {
                let b = div().relative().w(px(180.)).h(px(72.));
                motion_stage_with(
                    &palette,
                    play(
                        b,
                        loop_id,
                        Animation::new(Duration::from_millis(2200))
                            .repeat()
                            .with_max_fps(30.0),
                        move |el, t| {
                            let x = 50.0 + (t * std::f32::consts::TAU).sin() * 34.0;
                            let y = 16.0 + (t * std::f32::consts::TAU * 2.0).cos() * 6.0;
                            el.child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px(y))
                                    .text_3xl()
                                    .child("🛸"),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(x + 4.0))
                                    .top(px(y + 26.0))
                                    .w(px(44.))
                                    .h(px(24.))
                                    .bg(palette.success.opacity(0.12))
                                    .rounded_b(px(22.)),
                            )
                        },
                    ),
                )
            } else {
                motion_stage_with(&palette, div().text_3xl().child("🛸"))
            }
        }
        Demo::BouncingBall => {
            let b = div()
                .absolute()
                .left(px(122.))
                .top(px(-30.))
                .size(px(26.))
                .rounded_full()
                .bg(palette.info);
            motion_stage_with(
                &palette,
                play(
                    b,
                    replay_id,
                    Animation::new(Duration::from_millis(1100)),
                    move |el, t| {
                        let squash = 1.0 - (2.0 * t - 1.0).abs();
                        el.top(px(-30.0 + 95.0 * ease_out_bounce(t)))
                            .h(px(26.0 - 7.0 * squash))
                    },
                ),
            )
        }
        Demo::NewtonsCradle => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1100)),
                    move |_, t| {
                        let swing = (t * std::f32::consts::PI * 2.0).sin() * 18.0;
                        let mut stage = div().relative().w(px(200.)).h(px(62.));
                        for i in 0..5 {
                            let offset = if i == 0 {
                                -swing
                            } else if i == 4 {
                                swing
                            } else {
                                0.0
                            };
                            stage = stage.child(
                                div()
                                    .absolute()
                                    .left(px(40.0 + i as f32 * 24.0 + offset))
                                    .top(px(18.))
                                    .size(px(18.))
                                    .rounded_full()
                                    .bg(palette.control)
                                    .border_1()
                                    .border_color(palette.border),
                            );
                        }
                        stage
                    },
                ),
            )
        }
        Demo::Domino => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1300)),
                    move |_, t| {
                        let mut stage = div().relative().w(px(190.)).h(px(70.));
                        for i in 0..5 {
                            let fall = ((t * 5.0 - i as f32) / 1.2).clamp(0.0, 1.0);
                            let h = 34.0 - 24.0 * fall;
                            stage = stage.child(
                                div()
                                    .absolute()
                                    .left(px(20.0 + i as f32 * 30.0))
                                    .top(px(52.0 - h))
                                    .w(px(12.))
                                    .h(px(h))
                                    .rounded_t(px(2.))
                                    .bg(if fall > 0.1 {
                                        palette.accent
                                    } else {
                                        palette.control
                                    }),
                            );
                        }
                        stage
                    },
                ),
            )
        }
        Demo::SlotMachine => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1200)),
                    move |_, t| {
                        let symbols = ["🍒", "🔔", "⭐", "🍋", "💎"];
                        h_flex().gap_2().children((0..3).map(|i| {
                            let index = ((t * 18.0 + i as f32 * 1.7) as usize) % symbols.len();
                            div()
                                .w(px(34.))
                                .h(px(40.))
                                .bg(palette.panel)
                                .border_1()
                                .border_color(palette.border)
                                .rounded(px(4.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_2xl()
                                .child(symbols[index])
                        }))
                    },
                ),
            )
        }
        Demo::DiceRoll => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |_, t| {
                        let faces = ["⚀", "⚁", "⚂", "⚃", "⚄", "⚅"];
                        let index = ((t * 12.0) as usize).min(faces.len() - 1);
                        div()
                            .text_3xl()
                            .text_color(palette.text)
                            .child(faces[index])
                    },
                ),
            )
        }
        Demo::CatMouse => {
            if on {
                let b = div().relative().w(px(220.)).h(px(58.));
                motion_stage_with(
                    &palette,
                    play(
                        b,
                        loop_id,
                        Animation::new(Duration::from_millis(1800))
                            .repeat()
                            .with_max_fps(30.0),
                        move |el, t| {
                            let x = -20.0 + 250.0 * t;
                            el.child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px(18.))
                                    .text_3xl()
                                    .child("🐁"),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(x - 42.0))
                                    .top(px(18.))
                                    .text_3xl()
                                    .child("🐈"),
                            )
                        },
                    ),
                )
            } else {
                motion_stage_with(
                    &palette,
                    h_flex().gap_2().text_3xl().child("🐈").child("🐁"),
                )
            }
        }
        Demo::BananaDrop => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1100)),
                    move |_, t| {
                        let y = -20.0 + 74.0 * ease_out_bounce(t);
                        div()
                            .relative()
                            .w(px(180.))
                            .h(px(80.))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(76.))
                                    .top(px(y))
                                    .text_3xl()
                                    .child("🍌"),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(68.))
                                    .top(px(66.))
                                    .text_lg()
                                    .opacity((t - 0.75).max(0.0) * 4.0)
                                    .child("💥"),
                            )
                    },
                ),
            )
        }
        Demo::Rainbow => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1000)),
                    move |_, t| {
                        let colors = [
                            palette.accent,
                            palette.warning,
                            palette.success,
                            palette.info,
                            palette.danger,
                            palette.link,
                            palette.mark,
                        ];
                        h_flex().items_end().gap_1().h(px(70.)).children(
                            colors.iter().enumerate().map(|(i, color)| {
                                let value = wave(t + i as f32 / colors.len() as f32);
                                div()
                                    .w(px(10.))
                                    .h(px(14.0 + 46.0 * value))
                                    .rounded_t(px(2.))
                                    .bg(*color)
                            }),
                        )
                    },
                ),
            )
        }
        Demo::Glitch => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(800)),
                    move |_, t| {
                        let dx = (t * 70.0).sin() * 5.0;
                        let dy = (t * 53.0).cos() * 2.0;
                        div()
                            .relative()
                            .w(px(180.))
                            .h(px(40.))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(dx))
                                    .top(px(8.0 + dy))
                                    .text_lg()
                                    .text_color(palette.danger)
                                    .opacity(0.45)
                                    .child("СИСТЕМА"),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(-dx))
                                    .top(px(8.0 - dy))
                                    .text_lg()
                                    .text_color(palette.info)
                                    .opacity(0.45)
                                    .child("СИСТЕМА"),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top(px(8.))
                                    .text_lg()
                                    .text_color(palette.text)
                                    .child("СИСТЕМА"),
                            )
                    },
                ),
            )
        }
        Demo::Crt => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(900)).with_easing(ease_out_cubic),
                    move |_, t| {
                        let height = 2.0 + 70.0 * t;
                        div()
                            .w(px(190.))
                            .h(px(height))
                            .overflow_hidden()
                            .bg(palette.title_bar)
                            .border_1()
                            .border_color(palette.border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(palette.success)
                                    .opacity(t)
                                    .child("СИСТЕМА ГОТОВА"),
                            )
                    },
                ),
            )
        }
        Demo::MatrixRain => {
            if on {
                let b = div();
                motion_stage_with(
                    &palette,
                    play(
                        b,
                        loop_id,
                        Animation::new(Duration::from_millis(1600))
                            .repeat()
                            .with_max_fps(30.0),
                        move |_, t| {
                            let mut stage =
                                div().relative().w(px(200.)).h(px(80.)).overflow_hidden();
                            for column in 0..6 {
                                let x = 12.0 + column as f32 * 31.0;
                                let offset = (t + column as f32 * 0.17).fract();
                                stage = stage.children((0..4).map(|row| {
                                    let y = (row as f32 * 20.0 + offset * 88.0).rem_euclid(104.0)
                                        - 20.0;
                                    div()
                                        .absolute()
                                        .left(px(x))
                                        .top(px(y))
                                        .text_sm()
                                        .text_color(palette.success.opacity(0.35))
                                        .child(if (row + column) % 2 == 0 { "0" } else { "1" })
                                }));
                            }
                            stage
                        },
                    ),
                )
            } else {
                motion_stage_with(
                    &palette,
                    div().text_sm().text_color(palette.success).child("0101"),
                )
            }
        }
        Demo::Worm => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1000)),
                    move |_, t| {
                        let mut stage = div().relative().w(px(190.)).h(px(60.));
                        let head = ((t * 9.0) as usize) % 9;
                        for i in 0..9 {
                            let x = 10.0 + i as f32 * 18.0;
                            let y =
                                30.0 + (t * std::f32::consts::TAU + i as f32 * 0.7).sin() * 12.0;
                            stage = stage.child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px(y - 5.0))
                                    .size(px(10.))
                                    .rounded_full()
                                    .bg(if i == head {
                                        palette.success
                                    } else {
                                        palette.control
                                    }),
                            );
                        }
                        stage
                    },
                ),
            )
        }
        Demo::Jellyfish => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1400)),
                    move |_, t| {
                        let bob = (t * std::f32::consts::TAU).sin() * 6.0;
                        div()
                            .relative()
                            .w(px(120.))
                            .h(px(80.))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(40.))
                                    .top(px(10.0 + bob))
                                    .w(px(40.))
                                    .h(px(24.))
                                    .rounded_t_full()
                                    .bg(palette.info.opacity(0.8)),
                            )
                            .children((0..4).map(|i| {
                                div()
                                    .absolute()
                                    .left(px(46.0 + i as f32 * 8.0))
                                    .top(px(32.0 + bob))
                                    .w(px(2.))
                                    .h(
                                        px(26.0
                                            + (t * std::f32::consts::TAU + i as f32).sin() * 5.0),
                                    )
                                    .bg(palette.info.opacity(0.5))
                            }))
                    },
                ),
            )
        }
        Demo::Popcorn => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1100)),
                    move |_, t| {
                        let mut stage = div().relative().w(px(180.)).h(px(80.)).overflow_hidden();
                        for i in 0..10 {
                            let delay = i as f32 * 0.06;
                            let p = ((t - delay) / 0.5).clamp(0.0, 1.0);
                            let x = 20.0 + (i % 5) as f32 * 30.0 + (i as f32 * 1.3).sin() * 8.0;
                            let y = 70.0 - 50.0 * p;
                            stage = stage.child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px(y))
                                    .size(px(5.))
                                    .rounded_full()
                                    .bg(palette.warning)
                                    .opacity(1.0 - p * 0.3),
                            );
                        }
                        stage
                    },
                ),
            )
        }
        Demo::BalloonInflate => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1000)).with_easing(ease_out_cubic),
                    move |_, t| {
                        let size = 10.0 + 46.0 * t;
                        div()
                            .relative()
                            .w(px(100.))
                            .h(px(80.))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(50.0 - size / 2.0))
                                    .top(px(60.0 - size))
                                    .w(px(size))
                                    .h(px(size * 1.2))
                                    .rounded_full()
                                    .bg(palette.danger),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(49.5))
                                    .top(px(60.))
                                    .w(px(1.))
                                    .h(px(14.))
                                    .bg(palette.text_muted),
                            )
                    },
                ),
            )
        }
        Demo::BalloonPop => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1000)),
                    move |_, t| {
                        let burst = ((t - 0.72) / 0.28).clamp(0.0, 1.0);
                        let visible = if t < 0.72 { 1.0 } else { 0.0 };
                        let mut stage = div().relative().w(px(120.)).h(px(80.)).child(
                            div()
                                .absolute()
                                .left(px(36.))
                                .top(px(12.))
                                .size(px(48.))
                                .rounded_full()
                                .bg(palette.danger)
                                .opacity(visible),
                        );
                        for i in 0..12 {
                            let angle = i as f32 / 12.0 * std::f32::consts::TAU;
                            let distance = 46.0 * burst;
                            stage = stage.child(
                                div()
                                    .absolute()
                                    .left(px(60.0 + angle.cos() * distance))
                                    .top(px(36.0 + angle.sin() * distance))
                                    .size(px(5.))
                                    .rounded_full()
                                    .bg(palette.warning)
                                    .opacity((1.0 - burst).max(0.0)),
                            );
                        }
                        stage
                    },
                ),
            )
        }
        Demo::YoYo => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1000)),
                    move |_, t| {
                        let y = 10.0 + 48.0 * (1.0 - (2.0 * t - 1.0).abs());
                        div()
                            .relative()
                            .w(px(80.))
                            .h(px(80.))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(39.))
                                    .top(px(4.))
                                    .w(px(1.))
                                    .h(px(y))
                                    .bg(palette.text_muted),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(31.))
                                    .top(px(y))
                                    .size(px(18.))
                                    .rounded_full()
                                    .bg(palette.accent),
                            )
                    },
                ),
            )
        }
        Demo::MagneticButton => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1100)).with_easing(ease_out_cubic),
                    move |_, t| {
                        let pull = (t * std::f32::consts::PI).sin();
                        let x = 36.0 + 46.0 * pull;
                        let y = 28.0 + 10.0 * pull;
                        div()
                            .relative()
                            .w(px(190.))
                            .h(px(72.))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(142.))
                                    .top(px(24.))
                                    .text_3xl()
                                    .child("🧲"),
                            )
                            .child(
                                mini_button(&palette, "Притянись")
                                    .absolute()
                                    .left(px(x))
                                    .top(px(y)),
                            )
                    },
                ),
            )
        }
        Demo::DrunkButton => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1200)),
                    move |_, t| {
                        let x = 52.0 + (t * std::f32::consts::TAU * 2.0).sin() * 28.0;
                        let y = 26.0 + (t * std::f32::consts::TAU * 3.0).cos() * 12.0;
                        div().relative().w(px(190.)).h(px(72.)).child(
                            mini_button(&palette, "Не нажимать")
                                .absolute()
                                .left(px(x))
                                .top(px(y)),
                        )
                    },
                ),
            )
        }
        Demo::Disco => {
            if on {
                motion_stage_with(
                    &palette,
                    play(
                        div().size_full(),
                        loop_id,
                        Animation::new(Duration::from_millis(900))
                            .repeat()
                            .with_max_fps(30.0),
                        move |el, t| {
                            let colors = [
                                palette.accent,
                                palette.info,
                                palette.success,
                                palette.warning,
                                palette.danger,
                            ];
                            let color = colors[((t * 5.0) as usize) % colors.len()];
                            el.bg(color.opacity(0.35))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_3xl()
                                .child("🕺")
                        },
                    ),
                )
            } else {
                motion_stage_with(&palette, div().text_3xl().child("🕺"))
            }
        }
        Demo::WobbleText => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(900)),
                    move |_, t| {
                        h_flex().children("ТЕМА".chars().enumerate().map(|(i, ch)| {
                            let offset =
                                (t * std::f32::consts::TAU * 3.0 + i as f32 * 0.8).sin() * 4.0;
                            div()
                                .relative()
                                .top(px(offset))
                                .text_lg()
                                .child(ch.to_string())
                        }))
                    },
                ),
            )
        }
        Demo::Trampoline => {
            let base = div();
            motion_stage_with(
                &palette,
                play(
                    base,
                    replay_id,
                    Animation::new(Duration::from_millis(1100)),
                    move |_, t| {
                        let y = 10.0 + 44.0 * ease_out_bounce(t);
                        let squash = ((t - 0.45).abs() * 4.0).clamp(0.0, 1.0);
                        div()
                            .relative()
                            .w(px(180.))
                            .h(px(80.))
                            .child(
                                div()
                                    .absolute()
                                    .left(px(82.))
                                    .top(px(y))
                                    .size(px(16.))
                                    .rounded_full()
                                    .bg(palette.info),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(40.))
                                    .top(px(62.0 + 4.0 * squash))
                                    .w(px(100.))
                                    .h(px(3.))
                                    .bg(palette.accent),
                            )
                    },
                ),
            )
        }
        Demo::BlackHole => {
            if on {
                let b = div().relative().size(px(80.));
                motion_stage_with(
                    &palette,
                    play(
                        b,
                        loop_id,
                        Animation::new(Duration::from_millis(1800))
                            .repeat()
                            .with_max_fps(30.0),
                        move |el, t| {
                            let mut stage = el.child(
                                div()
                                    .absolute()
                                    .left(px(34.))
                                    .top(px(34.))
                                    .size(px(12.))
                                    .rounded_full()
                                    .bg(palette.title_bar)
                                    .border_1()
                                    .border_color(palette.accent),
                            );
                            for i in 0..12 {
                                let angle = t * std::f32::consts::TAU + i as f32 * 0.523_599;
                                let radius = (1.0 - t) * 38.0 + 4.0;
                                let x = 40.0 + angle.cos() * radius - 2.0;
                                let y = 40.0 + angle.sin() * radius - 2.0;
                                stage = stage.child(
                                    div()
                                        .absolute()
                                        .left(px(x))
                                        .top(px(y))
                                        .size(px(4.))
                                        .rounded_full()
                                        .bg(palette.accent.opacity(1.0 - t)),
                                );
                            }
                            stage
                        },
                    ),
                )
            } else {
                motion_stage_with(&palette, mini_dot(12.0, palette.accent))
            }
        }
    }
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

    fn motion_page(
        &self,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut body = v_flex()
            .w_full()
            .p_3()
            .gap_3()
            .child(self.motion_intro(palette));

        let mut start = 0;
        while start < MOTION_SPECS.len() {
            let group = MOTION_SPECS[start].group;
            let mut end = start;
            while end < MOTION_SPECS.len() && MOTION_SPECS[end].group == group {
                end += 1;
            }
            body = body.child(self.motion_section(group, start..end, palette, window, cx));
            start = end;
        }

        v_flex()
            .size_full()
            .min_h_0()
            .id("motion-scroll")
            .overflow_y_scroll()
            .child(body)
    }

    fn motion_intro(&self, palette: &Palette) -> impl IntoElement {
        v_flex()
            .gap_1()
            .child(section_title("Каталог анимаций", palette))
            .child(hint(
                "001–100. Клик: ↻ — повторить, ▸ — открыть/закрыть, ⏯ — пуск/стоп. \
                 Номера — для отчёта.",
                palette,
            ))
            .child(hint(
                "Цвета и поверхности берутся из активной палитры, поэтому каталог \
                 можно смотреть и в светлой, и в тёмной теме.",
                palette,
            ))
    }

    fn motion_section(
        &self,
        title: &'static str,
        range: std::ops::Range<usize>,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut cards = Vec::with_capacity(range.len());
        for index in range {
            cards.push(self.motion_card(index, palette, window, cx));
        }

        v_flex()
            .p_3()
            .gap_2()
            .bg(palette.panel)
            .border_1()
            .border_color(palette.border)
            .rounded(px(RADIUS_SURFACE))
            .child(section_title(title, palette))
            .child(h_flex().w_full().flex_wrap().gap_2().children(cards))
    }

    fn motion_card(
        &self,
        index: usize,
        palette: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let spec = &MOTION_SPECS[index];
        let generation = self.motion_generation[index];
        let on = self.motion_on[index];
        let demo = render_demo(spec.demo, palette, index, generation, on, window, cx);
        let interaction = spec.interaction;
        let (glyph, color) = match interaction {
            Interaction::Replay => ("↻", palette.info),
            Interaction::Toggle => ("▸", palette.accent),
            Interaction::Loop => ("⏯", palette.success),
        };
        let number = format!("{:03}", index + 1);

        v_flex()
            .id(("motion-card", index))
            .w(px(292.))
            .h(px(172.))
            .p_2()
            .gap_1()
            .bg(palette.panel)
            .border_1()
            .border_color(palette.border)
            .rounded(px(RADIUS_SURFACE))
            .cursor_pointer()
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .h(px(16.))
                            .min_w(px(30.))
                            .px_1()
                            .rounded(px(3.))
                            .bg(color.opacity(0.16))
                            .text_color(color)
                            .text_sm()
                            .child(number),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(spec.title),
                    )
                    .child(div().text_color(color).child(glyph)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(palette.text_muted)
                    .truncate()
                    .child(spec.note),
            )
            .child(demo)
            .on_click(cx.listener(move |this, _, _, cx| {
                match interaction {
                    Interaction::Replay => this.motion_generation[index] += 1,
                    Interaction::Toggle | Interaction::Loop => {
                        this.motion_on[index] = !this.motion_on[index]
                    }
                }
                cx.notify();
            }))
            .into_any_element()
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

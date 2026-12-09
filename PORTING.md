# Портирование приложений на `gpui-kit-theme` (чек-лист семьи)

Этот документ — рабочий список для перевода следующих десктопных программ семьи
(`7ruzt` и будущих приложений) на общий крейт `gpui-kit-theme` с учётом опыта
миграции **Total Navigator**, **Copirust** и стенда **`theme_check`**.

Визуальные правила описаны в `skills/ui/SKILL.md` (`family-ui`). Здесь собрана
**практическая механика кода**: какие зависимости и модули подключать, чем
заменять локальные контролы, как подключить автообнаружение тем (чтобы добавление
5+ новых тем или изменение существующих никогда не ломало приложение) и что
проверить перед сдачей.

---

## 1. Cargo, зависимости и запреты

1. **Зависимости в `Cargo.toml`:**
   - `gpui-kit = { version = "0.12.0", default-features = false, features = ["component", "gpui-pre"] }` (не подключать отдельный крейт `gpui`).
   - `gpui-kit-theme = { path = "../gpui-kit-theme" }` (или git-ревизия, закреплённая в манифесте).
2. **Чего в приложении быть не должно:**
   - локальных JSON-документов палитры, вторых таблиц цветов, hex/rgb/hsla-литералов во вьюхах (`rgb(...)`, `hsla(...)`, `#...`);
   - локальных шрифтов и вторых размеров текста (`text_xs`, `text_sm`, `text_lg` и т.п.) — используется единый `TextToken::text_body()` (`TEXT`), а моноширинный кегль остаётся дефолтным у фреймворка;
   - GUI-тестов (`#[gpui_kit::test]`, `TestAppContext`, `VisualTestContext`) — попавшиеся удаляются, остаются только чистые `#[test]` на логику и геометрию.

---

Карта существующих потребителей и открытых вопросов: [UI_MAP.md](UI_MAP.md).

## 2. Автоматическая и неубиваемая работа с темами

Чтобы при изменении существующих тем, переименовании/удалении старых или
добавлении **5+ новых тем** в `gpui-kit-theme` приложение подхватывало их
автоматически и без единой правки в своём коде, соблюдайте 6 правил:

Новые встроенные темы добавляются **без изменений приложений**: создайте
`themes/extra/<id>/` и положите туда UTF-8 `title.txt`, `dark.json` и `light.json`
по схеме `themes/family-*.json`. Идентификатор — строчные латинские буквы,
цифры и `_`; он сохраняется в настройках. `build.rs` собирает каталог при
сборке общего крейта. После добавления или удаления темы приложения нужно
пересобрать; уже запущенные или старые бинарники каталог не перечитывают.
Новые темы следуют светлому/тёмному режиму ОС, но используют свои поверхности.
Неверный или неполный комплект не является готовой темой: проверяйте сборку и
`cargo test` общего крейта перед выпуском. Подробности — `themes/extra/README.md`.

1. **Хранение и загрузка выбора темы без падений:**
   - Если настройки сериализуются через `serde` (`JSON`/`TOML`): храните напрямую `gpui_kit_theme::ThemePreference`. Тип помечен `#[non_exhaustive]` и содержит `#[serde(other)] Unknown`, поэтому неизвестная или удалённая тема из чужого/старого конфига не уронит чтение настроек. Сразу после чтения вызывайте `prefs.theme = prefs.theme.normalize();`.
   - Если конфиг текстовый/ключ-значение (как `theme.conf` в TN): храните `preference.id()` и читайте через `ThemePreference::from_id_or_default(&raw_id)` (неизвестный ID мягко откатится к `ThemePreference::System`).
2. **Единая загрузка документов темы + пользовательский `custom-theme.json`:**
   - Не вызывайте голый `embedded_documents()` при переключении темы в рантайме, если на старте читали оверлей — иначе кастомная тема слетит до перезапуска.
   - Везде (и на старте, и при `apply_theme` / `reload_theme`) загружайте документы одинаково:
     ```rust
     let documents = gpui_kit_theme::ThemeDocuments::load_with_optional_overlay(&config_or_data_dir)
         .unwrap_or_else(|err| {
             tracing::warn!(%err, "custom-theme.json отклонён, откат на встроенную тему");
             gpui_kit_theme::embedded_documents().expect("embedded family themes")
         });
     ```
     `load_with_optional_overlay` принимает либо путь к папке конфига/данных, либо путь к соседнему файлу в этой папке и сам подхватывает опциональный `custom-theme.json`.
3. **Запрет `match preference` в коде приложений:**
   - Никогда не пишите `match theme_pref { ThemePreference::Light => ..., ... }` во вьюхах или контроллерах — `ThemePreference` помечен `#[non_exhaustive]`, и любая ручная развилка устареет при добавлении тем.
   - Используйте готовые методы `ThemePreference`:
     - `pref.title()` — заголовок пункта меню (`"Светлая"`, `"Тёмная"`, `"Система"`, `"Серая"`, …);
     - `pref.label()` — строчное описание для тултипа или статус-бара (`"светлая"`, `"как в системе"`, …);
     - `pref.icon_name()` — иконка кнопки темы в тулбаре (`Sun` / `Moon` / `Palette`);
     - `pref.id()` / `ThemePreference::from_id_or_default(s)` — строковый идентификатор;
     - `pref.index()` / `ThemePreference::from_index(i)` — индекс для `TabBar` / сегментированных переключателей.
4. **Динамическая генерация меню тем (без экшенов `SetThemeLight`/`SetThemeDark`):**
   - Не заводите отдельные GPUI-экшены на каждую тему. Стройте подменю или `PopupMenu` циклом по `ThemePreference::options()`:
     ```rust
     let current = self.theme.normalize();
     for &(choice, title) in ThemePreference::options() {
         let target = entity.clone();
         menu = menu.item(
             PopupMenuItem::new(title)
                 .checked(current == choice)
                 .on_click(window.listener_for(&target, move |this, _, window, cx| {
                     this.set_theme_preference(choice, window, cx);
                 })),
         );
     }
     ```
   - Если у приложения собственная модель меню (как `tn-shell`), передавайте туда срез `ThemePreference::options()` при старте.
5. **Подписка на смену темы ОС — только через `follows_system()`:**
   - Не проверяйте `self.theme == ThemePreference::System`! Новые темы (как уже существующая `Gray` и будущие темы поверх системного дня/ночи) тоже могут следовать за светлым/тёмным режимом ОС.
   - Вариант А (стандартный): храните `_theme_watch: Option<Subscription>` от `gpui_kit_theme::watch(preference, documents, overrides, window, cx)` и пересоздавайте его при смене темы пользователем.
   - Вариант Б (если у приложения свой масштаб шрифта, например `FontScale` в `7ruzt`, который должен применяться сразу после `gpui_kit_theme::apply`): подписывайтесь через `window.observe_window_appearance(...)`, проверяйте **`if view.theme.follows_system()`**, вызывайте свой `apply_theme(window, cx)` (внутри которого сначала идёт `gpui_kit_theme::apply(...)`, а затем установка вашего `FontScale`).
6. **Чтение текущей палитры во вьюхах и доменных цветах:**
   - Читайте палитру через `gpui_kit_theme::active_palette(cx)` (а не через `Palette::from_theme_color(cx.theme())`): `active_palette(cx)` возвращает точную разрешённую `Palette` со всеми семейными ролями (`destructive`, `folder`, `mark_on_cursor`, `title_bar` и др.).
   - Если у приложения есть доменная структура поверх палитры (как `FlowTheme` в Copirust), пересчитывайте её из `active_palette(cx)` внутри `apply_theme` после каждого вызова `gpui_kit_theme::apply`.

---

## 3. Каркас окна, заголовок и дочерние окна

1. **Опции окна и кастомный заголовок (`TitleBar`):**
   - Нативные декорации выключаются через `..TitleBar::window_options()`, а `titlebar: Some(TitleBar::title_bar_options())`.
   - Первой полосой внутри корня окна рисуется `gpui_kit_theme::title_bar::title_bar(&palette, window, app_icon, title, menu)` высотой `TITLE_BAR_HEIGHT`.
   - Заголовок уже рисует нижнюю 1 px границу `palette.border` и градиент активной шапки; **не рисуйте** вторую линию под шапкой и не обводите клиентскую область рамкой (внешний 1 px контур окна `DWMWA_BORDER_COLOR` выставляет `gpui_kit_theme::apply` / `style_title_bar`).
2. **Полосы окна сверху вниз (`family-ui` §5):**
   - `caption` (`title_bar`) → `header`/тулбар (`BAND_HEIGHT`, действия) → `banner` (только при нештатном состоянии/ошибке) → `body` (`palette.content` / панели со своими скроллами) → `footer`/статус-бар (`palette.chrome`, только факты).
3. **Геометрия дочерних и вспомогательных окон (`F3`/`F4`, инструменты):**
   - Центрируйте дочернее окно строго над родительским через `gpui_kit_theme::window::child_placement(parent_bounds, display_id, min_size, max_size, inset)`.

---

## 4. Единый реестр контролов (`gpui_kit_theme::controls`)

В прикладных крейтах **не должно быть прямых вызовов `Button::new(...)`**. Все
кнопки и поля собираются через конструкторы `gpui_kit_theme::controls`:

| Задача в интерфейсе | Конструктор в `gpui_kit_theme::controls` | Вариант / правило оформления |
|---|---|---|
| Обычная текстовая кнопка (вторичная по умолчанию) | `text_button(id, label)` | Уже несёт `CONTROL_SIZE` и `.outline()` (1 px рамка `border`). Для главного действия добавьте `.primary()`, для разрушающего — `.danger()`, для тихого — `.ghost()`. |
| Кнопка действия на странице / вкладке фиксированной rem-ширины | `action_button(id, label)` | Ширина `ACTION_BUTTON_WIDTH` (`10.5rem`), по умолчанию `.outline()`. |
| Кнопка в подвале модального диалога | `dialog_button(id, label)` | Жёсткая ширина `DIALOG_BUTTON_WIDTH` (`112px`). Порядок в `dialog::footer`: **сначала `.primary()`, рядом Отмена (`.outline()`)**. |
| Текстовая кнопка в полосе тулбара | `toolbar_button(id, label)` | Высота `TOOLBAR_CONTROL` (`2.333rem`), `flex_none`. |
| Кнопка-иконка в тулбаре | `icon_button(id, icon)` | Квадрат `TOOLBAR_CONTROL × TOOLBAR_CONTROL`; обязательно задать `.accessibility_label(...)` и тултип. Обычная кнопка в тулбаре — `.ghost()`. |
| Мелкая кнопка-иконка внутри строки, статус-бара или боковой рельсы | `compact_icon_button(id, icon)` | Размер `CONTROL_SIZE` без раздувания до `TOOLBAR_CONTROL`. |
| Кнопка с составной подписью/глифом (например, `Aa`) | `custom_button(id, content)` | Размер `CONTROL_SIZE` (при необходимости в тулбаре добавляется `.w(TOOLBAR_CONTROL).h(TOOLBAR_CONTROL)`). |
| Равноширинная кнопка полосы `F1..F10` | `bar_flex_button(id, label)` | Тихий `.ghost()`, `flex_1`, обрезка текста по ширине слота. |
| **Любой переключатель (toggle)** в тулбаре или заголовке | `toggle_look(button, active)` | Единый вид по всей семье: неактивный — `.ghost()`, активный — `.outline()` (1 px `border`) + `.selected(true)` + `.toggled(true)`. Никаких кастомных полупрозрачных заливок `primary.opacity(...)`! |
| Однострочное поле ввода с кастомной рамкой | `field_frame(&palette, focused, invalid, frameless_input(&state))` | Подложка `palette.content`, 1 px рамка (`input` → `accent` в фокусе → `danger` при ошибке), высота не меньше `ROW_HEIGHT`. Голые прозрачные поля без рамки запрещены. |
| Текстовый курсор во встроенных фильтрах / командной строке | `caret(&palette)` | Прямоугольник `1.5px × TEXT` цвета `palette.accent`. |
| Немодальная карточка секции (настройки, сводка) | `section_card(&palette)` | Поверхность `palette.panel`, 1 px `palette.border`, скругление `RADIUS_SURFACE`. |
| Полоса прогресса | `progress_bar(&palette, fraction)` / `progress_track(fill)` | Высота `PROGRESS_BAR_HEIGHT`, детерминированная доля `0.0..=1.0` (никаких спиннеров и скелетонов). |

> **Примечание про нестандартные доменные кнопки:** если экрану критически нужна
> особая крупная кнопка (как двухстрочные кнопки `3.6rem` в полосе путей
> Copirust), собирайте её всё равно поверх `controls::custom_button`, не плодите
> дубликаты для обычных действий и помечайте место комментарием для последующей
> ревизии контролов семьи.

---

## 5. Диалоги, меню и списки

1. **Модальные диалоги и оверлеи (`gpui_kit_theme::dialog`):**
   - Собирайте карточку из `dialog::header(&palette, active, title, close)` + `dialog::card(&palette, DIALOG_WIDTH /* или DIALOG_WIDE_WIDTH */, header)` + `dialog::body(id, &scroll_handle, content)` + `dialog::footer(&palette)`.
   - Для модального затемнения и перехвата колеса/кликов используйте `dialog::shell_layer(id, palette.overlay, modal, fill, card)`.
   - Для отдельного инструментального окна во весь клиентский размер используйте `dialog::window_card(&palette)`.
   - Клавиатура в каждом слое: `Esc` закрывает ровно один верхний слой и возвращает фокус; `Enter` в форме вызывает главное действие; пока применять нечего — `.primary()` кнопка `.disabled(true)`.
2. **Меню в шапке и выпадающие списки (`gpui_kit_theme::menu` или `PopupMenu`):**
   - Для классической полосы меню в шапке (`Файл | Вид | Тема | …`) используйте `gpui_kit_theme::menu::{menu_bar, dropdown, menu_layer, DropdownItem}` — и в главном окне, и во вспомогательных окнах (`F3`/`F4`).
   - Для локальных кнопок с выпадающим меню используйте `DropdownMenu` / `PopupMenu` фреймворка (тема уже настраивает им `popover`, 1 px `border` и радиус `RADIUS_SURFACE`).
3. **Строки списков и панелей (`gpui_kit_theme::list`):**
   - Новые списки и файловые панели используют **новый API `gpui_kit_theme::list`** (`list::table_row`, `list::row_background`, `list::row_foreground`, `list::row_name_foreground`), а не легаси-методы `roles::RowLook`:
     - активная панель рисует сплошной курсор `accent`, неактивная — один раз приглушённый `INACTIVE_CURSOR_OPACITY` поверх `palette.content` (второй раз прозрачность не накладывать!);
     - пометка (`marked`) красит имя файла (в том числе под курсором через `mark_on_cursor`), без левой полоски `MARK_BAR`;
     - заголовок активной панели подчёркивается линией `PANE_UNDERLINE`.
   - Выделение текста в редакторе/просмотрщике — `roles::text_selection_background(&palette)`, мягкая плашка акцента (бейджи/подсветка) — `roles::soft_accent_background(&palette)`.

---

## 6. Финальная самопроверка перед сдачей порта

Перед коммитом прогоните быстрый аудит по исходникам портируемого приложения:

- [ ] **Поиск `Button::new(`** в крейте приложения даёт **0 совпадений** (всё идёт через `gpui_kit_theme::controls`).
- [ ] **Поиск `ThemePreference::`** в крейте приложения не находит ни одного `match` по вариантам и ни одного `== ThemePreference::System` (только `options()`, `from_id_or_default()`, `normalize()`, `follows_system()`, `title()`, `label()`, `icon_name()`, `index()`, `from_index()`).
- [ ] **Поиск литералов цвета и кегля** (`rgb(`, `rgba(`, `hsla(`, `#`, `.text_xs()`, `.text_sm()`, `.text_lg()`, `.small()` вне тонких обёрток над компонентами фреймворка без `with_size`) не находит локальной отсебятины.
- [ ] **Поиск `#[gpui_kit::test]` / `VisualTestContext` / `TestAppContext`** даёт **0 совпадений**.
- [ ] `custom-theme.json` рядом с конфигом/в `data_dir` подхватывается и на старте, и при переключении темы в меню, а битый `custom-theme.json` логирует предупреждение и мягко откатывается к `embedded_documents()`.
- [ ] Визуальная проверка глазами в 4 режимах (`Светлая`, `Тёмная`, `Система` со сменой темы ОС на лету, `Серая`) + два окна друг над другом (видна 1 px рамка `window_border`) + открытый диалог и меню поверх панели того же тона (видна 1 px обводка и `overlay`).

# Карта использования семейного UI

Срез кода от 8 декабря 2026. Эта карта отвечает на вопросы **что рисует семья**, **где этим пользуются приложения** и **что пока остаётся местным**. Это инвентаризация кода, а не результат запуска, скриншотного сравнения, проверки сборки или подтверждение визуального соответствия. Данные о недавних правках особенно требуют проверки на Windows.

Пути в таблицах относительно `/mnt/vibecode/`: `kit` = `gpui-kit-theme/`, `TN` = `Total-Navigator/`, остальные — соответствующие каталоги проектов. Указанные файлы — входные точки и примеры, а не исчерпывающий список всех вызовов. Использование через локальный адаптер обозначено явно. «Не найдено» означает, что прямого применения в просмотренных UI-модулях не обнаружено; это не доказательство, что компонент нигде не используется косвенно.

## 1. Источник правил и зависимостей

| Область | Семейный источник | Назначение |
|---|---|---|
| Визуальные правила | `kit/skills/ui/SKILL.md` | Правила поверхностей, шрифта, состояний, диалогов, меню, панелей и motion. |
| Подключение | `kit/PORTING.md` | Шаги интеграции, темы, наблюдение ОС, контролы и проверки. |
| Тема, выбор, документы | `kit/src/{gpui,preferences,palette,custom,overrides,system}.rs` | Применение, системные цвета, выбор темы, пользовательский overlay, глобальная палитра. |
| Темы по каталогу | `kit/build.rs`, `kit/themes/extra/README.md` | Сборка встроенного списка из каталогов; нужна пересборка каждого приложения, это **не** runtime-обнаружение. |
| Токены | `kit/src/tokens.rs` | Размеры текста, рядов, полос, кнопок, радиусы, тени и focus. |
| Каркас/контролы | `kit/src/{title_bar,controls,dialog,menu,list,roles,window,window_geometry}.rs` | Общие примитивы; действия, данные, фокус и модель остаются у приложений. |
| Диагностика темы | `kit/examples/theme_check.rs`, `kit/examples/theme_check/` | Ручной стенд; не заменяет проверку конкретного приложения. |

**Как обновлять:** при изменении общего API или добавлении/переносе вызова обновлять соответствующую строку и конкретные файлы ниже; отмечать разницу между исходным кодом и подтверждённым результатом на экране. Спорные расхождения не превращать автоматически в новый стандарт. Правила семейного вида меняются в `skills/ui/SKILL.md`, не в этой карте.

## 2. Общая матрица

| Область | 7ruzt | Total Navigator | Copirust | rustdgc |
|---|---|---|---|---|
| Загрузка и применение темы | `crates/app/src/theme.rs`: `load_with_optional_overlay`, `apply`; палитра через `Colors`/`active_palette` | `crates/tn-app/src/main.rs`, `crates/tn-ui/src/gui/mod.rs`: общий загрузчик и выбор по ID | `crates/app/src/preferences.rs`: `ThemeDocuments`, `apply`; `palette.rs`: доменные роли из `active_palette` | `crates/dgc-app/src/theme/gpui.rs`: `family_documents`, `apply_family`, кэш `palette`; `ui/chrome.rs`: адаптер `Chrome` |
| Выбор тем | `ui.rs`: `ThemePreference::options()`, меню «Вид» и кнопка заголовка | `tn-app/src/main.rs`: список `options()` передаётся в `tn-shell`; меню в заголовке | `app/view.rs`: кнопка заголовка, `options()`, сохранение через `preferences.rs` | `app.rs`: кнопка заголовка и сохранение; `ui/settings.rs`: радиогруппа `options()` и акцент |
| Заголовок и управление окном | `ui.rs`: `title_bar_with_action` | `tn-ui/src/titlebar.rs`: адаптер семейного `title_bar`; также окна `windows/` | `app/view.rs`: `title_bar_with_action` | `app.rs`: `title_bar_with_action`; `ui/apply_log.rs`: обычный семейный `title_bar`; доп. окна — `style_title_bar` |
| Меню и всплывающие поверхности | `ui.rs`: `popup_menu_bar`/`popup_menu_trigger`, собственная модель и `PopupMenu`; `Popover` для адресов и истории в `ui_dialog_create.rs` | `tn-ui/src/dropdown.rs`: семейные `menu_bar`, `dropdown`, `dropdown_layer`, расчёт геометрии; модель пунктов в `tn-shell` | `app/view.rs`: `PopupMenu`/`dropdown_menu_with_anchor` на кнопках; собственные элементы меню | `app.rs`: меню темы; `ui/cover.rs`: `dropdown_menu_with_anchor`; логика и состав пунктов локальные |
| Тулбар/статус | `ui.rs`: полоса `BAND_HEIGHT`, семейные `custom_button` с цветными буквами, статус `ROW_HEIGHT` | `tn-ui/src/gui/mod.rs`: `BAND_HEIGHT`, семейные `icon_button`, `text_button`, `bar_flex_button`; состав из модели | `app/view.rs`, `app/controls.rs`: кнопки через семейные контролы, локальная композиция и отдельные размеры команд | `ui/shell.rs`, `ui/widgets.rs::bars`: общая высота `BAND_HEIGHT`, семейные кнопки, локальная ширина кнопок и брендовые состояния источников |
| Панели, списки, таблицы | `ui_list.rs`: `RowLook`, семейные `list::row_*`; `theme.rs`: `panel_row_px` | `tn-ui/src/gui/mod.rs`: `RowLook`, `list::row_*`, `panel_row_px`; `view.rs`/`roles.rs`: модель строки | `table_style.rs`: `DataTable`, `ROW_HEIGHT`, локальные ячейки и отступы; `app/view.rs`: визуализация потока | `ui/widgets.rs::list_row`, `ui/sidebar.rs`, `ui/matcher.rs`: семейные роли строк; локальная модель таблицы и перетаскивание |
| Диалоги | `ui.rs`: `shell_layer`, `header`, `card`, `body`; `ui_dialogs.rs`, `ui_dialog_create.rs`: содержимое и `footer` | `tn-ui/src/dialog.rs`: адаптер семейных header/card/body/footer/shell; модель в `tn-core`/`tn-shell` | `app/view.rs`: семейные `theme_dialog`-карточки; `app/controls.rs`: семейные кнопки диалогов | `ui/dialogs.rs`, `ui/settings.rs`, `ui/dumper.rs`, `ui/duplicates.rs`: семейные `dialog` и `controls`; содержимое локальное |
| Поля и обычные контролы | `ui.rs`/`ui_dialog_create.rs`: `field_frame`, `frameless_input`, семейные кнопки; `Checkbox`/`Select` напрямую из GPUI Kit | `tn-ui/src/dialog.rs`: `field_frame`, `frameless_input`, `dialog_button`, `caret`; Checkbox из GPUI Kit | `app/editor.rs`, `app/tabs.rs`, `app/view.rs`: поля/контролы GPUI Kit, кнопки через `app/controls.rs`; `table_style.rs` — таблицы | `ui/widgets.rs::bars`, `ui/settings.rs`, `ui/dialogs.rs`: семейные кнопки и `field_frame`, GPUI Kit Input/Checkbox/Radio |
| Типографика и геометрия | `theme.rs`: собственный пользовательский масштаб поверх `TEXT_REMS`, общая высота строк; `.text_body()` во вьюхах | семейные `TextToken`, `ROW_HEIGHT`, `BAND_HEIGHT`, `panel_row_px`; координаты в `gui/mod.rs` | `typography.rs`, `table_style.rs`, `app/view.rs`: семейные токены, некоторые локальные геометрические размеры | `theme/mod.rs`, `ui/chrome.rs`: адаптируют размеры/цвета; `ui/widgets.rs` и экраны пользуются `Chrome` |
| Автоматические проверки UI | `crates/app/tests/ui_rules.rs` | `crates/tn-ui/tests/{ui_rules,menu_rules,dialog_width,parity}.rs` | `crates/app/tests/ui_typography.rs` | `crates/dgc-app/tests/theme_lint.rs` |

В последней строке перечислены **файлы с проверками**, а не успешные прогоны; синтаксические линтеры не определяют фактическую геометрию, читаемость, работу фокуса или совпадение скриншотов.

## 3. Карта семейных примитивов → потребители

| Общий API | Где используется / через что смотреть | Примечание |
|---|---|---|
| `ThemePreference::options`, `id`, `normalize`, `follows_system` | 7ruzt `ui.rs`, `window.rs`; TN `tn-app/src/main.rs`, `tn-ui/src/gui/mod.rs`; Copirust `preferences.rs`, `app/view.rs`; rustdgc `theme/gpui.rs`, `app.rs`, `ui/settings.rs` | Меню строится по `options()`. Старое `OPTIONS` в `preferences.rs` — только legacy-снимок встроенных вариантов, **не** полный каталог. Не вводить ручные ветки по темам в приложениях. |
| `ThemeDocuments::load_with_optional_overlay` | 7ruzt `theme.rs`; TN `tn-app/src/main.rs`, `tn-ui/src/gui/mod.rs`; Copirust `preferences.rs`; rustdgc `theme/gpui.rs` | Оверлей ищется отдельно в каталоге настроек каждого приложения. В TN бумага окон просмотра/правки для явно светлого/тёмного режима дополнительно берёт `embedded_documents()` в `tn-ui/src/windows/mod.rs`; это отдельный путь, не считать его автоматически покрытым пользовательским overlay. |
| `title_bar`, `title_bar_with_action` | 7ruzt `ui.rs`; TN `tn-ui/src/titlebar.rs`; Copirust `app/view.rs`; rustdgc `app.rs`, `ui/apply_log.rs` | Кнопки выбора темы в трёх основных окнах добавлены в код, но положение, видимость и открытие меню после последних правок ещё не подтверждены визуально. В TN выбор темы остаётся в меню. |
| `menu::{menu_bar,dropdown,dropdown_layer,dropdown_height,dropdown_row_px}` | TN `tn-ui/src/dropdown.rs`, `gui/mod.rs` | Адаптер переводит `MenuLine` в `DropdownItem`; геометрия нужна и для расчёта положения. Уплотнение заголовка сделано в общем `kit/src/menu.rs` и действует на других потребителей этого режима, не только на TN. |
| `menu::{popup_menu_bar,popup_menu_trigger}` | 7ruzt `ui.rs` | Полоса и триггеры семейные; содержимое строится через GPUI Kit PopupMenu и модель приложения. Не утверждать, что popup-реализация TN и 7ruzt одна и та же. |
| `controls::{text_button,dialog_button,icon_button,compact_icon_button,custom_button,toggle_look}` | 7ruzt `ui.rs`; TN `tn-ui/src/{gui/mod,dialog}.rs`; Copirust `app/controls.rs`; rustdgc `ui/widgets.rs`, `ui/settings.rs`, `ui/dialogs.rs` | Локальные адаптеры могут менять размер и состояние; сам факт вызова общего конструктора не гарантирует одинаковую геометрию. |
| `controls::{field_frame,frameless_input,caret,section_card}` | 7ruzt `ui.rs`, `ui_dialog_create.rs`; TN `tn-ui/src/dialog.rs`; rustdgc `ui/widgets.rs` и экраны; в Copirust проверить отдельные места `app/editor.rs`, `app/tabs.rs` | Список по полям не считать исчерпывающим: местами используется Input/Select из GPUI Kit напрямую. `section_card` в 7ruzt используется для опций и шифрования архива. |
| `controls::{progress_bar,progress_track}` | 7ruzt `ui_dialogs.rs`: `progress_bar`; TN `tn-ui/src/dialog.rs::progress_bar_track`: `progress_bar` | В просмотренных UI-деревьях Copirust и rustdgc прямых вызовов `progress_bar`/`progress_track` не найдено; это не означает отсутствие прогресса: его реализация требует отдельного разбора. |
| `dialog::{header,card,body,footer,shell_layer,window_card}` | 7ruzt `ui.rs`, `ui_dialogs.rs`, `ui_dialog_create.rs`; TN `tn-ui/src/dialog.rs`; Copirust `app/view.rs`; rustdgc `ui/dialogs.rs`, `ui/settings.rs`, `ui/dumper.rs`, `ui/duplicates.rs` | Отдельные диалоги и вложенные секции могут отличаться; проверять прокрутку тела, footer, порядок и доступность кнопок. |
| `list::{row_background,row_foreground,row_name_foreground}`, `roles::RowLook` | 7ruzt `ui_list.rs`; TN `tn-ui/src/gui/mod.rs`; rustdgc `ui/widgets.rs`, `ui/sidebar.rs`, `ui/matcher.rs` | У файловых менеджеров курсор и отметка — разные состояния; в rustdgc `list_row` использует `marked: false`. В Copirust найден другой путь таблиц и потока, не отмечать все его ряды как `RowLook`. |
| `panel_row_px`, `ROW_HEIGHT`, `BAND_HEIGHT`, `TextToken` | 7ruzt `theme.rs`/`ui_list.rs`; TN `tn-ui/src/gui/mod.rs`; Copirust `typography.rs`/`table_style.rs`; rustdgc `theme/mod.rs`/`ui/widgets.rs` | `panel_row_px` применяется в двух файловых менеджерах. Измерение, виртуализация и hit testing должны использовать одну высоту. `ROW_HEIGHT` — не то же, что файловая плотность. |
| `roles::{folder_icon,file_icon,pane_header_underline,...}` | 7ruzt `ui.rs`, `ui_list.rs`; TN `tn-ui/src/gui/mod.rs` и `roles.rs` | Системные иконки отдельных файлов в 7ruzt могут обходить fallback-иконку — это необходимо учитывать при визуальном сравнении. |
| `window::child_placement`, `window_geometry` | TN `tn-ui/src/windows/`; другие потребители искать отдельно | Размещение дочерних окон и хранение геометрии — разные функции; не приписывать общий placement приложению только по наличию собственного окна. |
| `gpui::apply` / reduce motion | `kit/src/gpui.rs`; приложения, применяющие семейную тему | Настройка reduce motion централизована в `apply`. Код настройки есть, но отсутствие анимаций во всех контролах и побочные эффекты не проверены запуском. |

## 4. Карта по приложениям

### 7ruzt

- Главная композиция, адресная строка, меню, toolbar, status, общий слой диалога: `7ruzt/crates/app/src/ui.rs`.
- Списки файлов, колонки, виртуализация, выделение и drag/drop: `ui_list.rs`; состояние навигации и курсора: `nav.rs`, `window.rs`. Отметки не смешивать с курсором или активной панелью.
- Диалоги операций: `ui_dialogs.rs`; создание архива, секции опций/шифрования, история и popover: `ui_dialog_create.rs`.
- Тема, масштаб и синхронизируемая высота строк: `theme.rs`; инициализация и CLI: `main.rs`. Выбор в `ui.rs` меняет состояние окна; отдельной записи выбранной темы в настройки в просмотренных путях не найдено. `--theme=<id>` задаёт начальную тему; `window.rs` выводит ID в диагностический state dump, что не является сохранением настройки.
- Контроль: `crates/app/tests/ui_rules.rs`, unit-тесты в `ui.rs` и `theme.rs`. Последние правки заголовка, панели, цветов и выбора темы ещё не подтверждены сборкой и скриншотом.

### Total Navigator

- Главный каркас, панели, файловые строки, toolbar и статус: `Total-Navigator/crates/tn-ui/src/gui/mod.rs`; представление и роли: `view.rs`, `roles.rs`.
- Меню: `tn-ui/src/dropdown.rs` → `gpui_kit_theme::menu`; данные, состояния и действия: `tn-shell/src/menus.rs`; каталог тем задаётся в `tn-app/src/main.rs`.
- Модальные окна, поля, прогресс: `tn-ui/src/dialog.rs`; общий заголовок: `tn-ui/src/titlebar.rs`.
- Просмотр, редактор и вспомогательные окна: `tn-ui/src/windows/`; у текстовых окон есть отдельный путь выбора бумаги, см. матрицу.
- Контроль: `tn-ui/tests/ui_rules.rs`, `menu_rules.rs`, `dialog_width.rs`, `parity.rs`; для поведения модели также тесты `tn-shell`/`tn-core`. Визуальный образец не является автоматической проверкой остальных приложений.

### Copirust

- Композиция главного окна, кнопка темы, поток, оверлеи: `Copirust/crates/app/src/app/view.rs`.
- Единый вход кнопок: `app/controls.rs` → `gpui_kit_theme::controls`; проектные ширина/высота основных команд заданы там же.
- Таблицы и ячейки: `table_style.rs`; настройки, вкладки и редактор: `app/tabs.rs`, `app/editor.rs`; отдельный просмотр источника: `app/source_preview.rs`.
- Роли диаграммы потока, в том числе цветовые значения от семейной палитры: `palette.rs`; форма и прозрачность рёбер — локальная визуализация.
- Выбор и сохранение темы: `preferences.rs`, `app/view.rs`; контроль шрифта и запрета прямых кнопок: `crates/app/tests/ui_typography.rs`.

### rustdgc

- Корень и кнопка темы: `rustdgc/crates/dgc-app/src/app.rs`; основная полоса: `ui/shell.rs`; общие адаптеры кнопок, полей, полос и строк: `ui/widgets.rs`.
- Палитра и применение темы: `theme/gpui.rs`; метрики проекта: `theme/mod.rs`; адаптер цветовых/геометрических ролей на кадр: `ui/chrome.rs`.
- Окна и диалоги: `ui/dialogs.rs`, `ui/settings.rs`, `ui/apply_log.rs`, `ui/dumper.rs`, `ui/duplicates.rs`; отдельные режимы и поповеры — `ui/cover.rs` и `ui/matcher.rs`.
- Источники в тулбаре имеют локальные брендовые состояния (`ui/widgets.rs::bars::source_button`, `theme/gpui.rs::source_tint`). Ширина кнопок берётся из `Chrome.button_w`; оценить переполнение на узком окне и при изменении масштаба.
- Плашки процента и компактные плашки обложек используют радиус `pill_h / 2` (`ui/widgets.rs::sim_pill`, `ui/cover.rs::compact_pill`) по явному запросу пользователя. Обычный `badge` — иной элемент и использует `c.radius`.
- Контроль: `crates/dgc-app/tests/theme_lint.rs`. Его запрет `.rounded_full()` не обнаруживает радиус `pill_h / 2`, поэтому он **не** доказывает отсутствие овальных плашек.

## 5. Открытые вопросы и границы проверки

1. **Заголовок:** видимость и интерактивность выбора темы у трёх приложений ещё предстоит проверить в работающих окнах. Расположение в коде само по себе не подтверждает отсутствие перекрытия системными кнопками или конфликта с перетаскиванием.
2. **Сохранение выбора в 7ruzt:** в просмотренных обработчиках нет записи темы в постоянные настройки; до проверки и реализации нельзя обещать сохранение между запусками. Это отличается от Copirust и rustdgc.
3. **Крестик:** требуемые пользователем красный hover `R=255` и более тёмный pressed не реализованы/не подтверждены. Не считать стандартный системный hover доказательством точного значения.
4. **Новые темы:** каталог с парой JSON и названием учитывается при **сборке** общего крейта; старый бинарник не перечитывает каталог. Реальная проверка пяти новых тем, сборки всех четырёх приложений, сериализации, переключения режима ОС и overlay ещё нужна. Неправильный встроенный документ может повлиять на загрузку всего набора — проверить сценарий выпуска.
5. **Исключение для плашек:** пользователь явно попросил вернуть овальную форму, тогда как `skills/ui/SKILL.md` описывает только два радиуса и исключает половину высоты. Это документированное противоречие; не объявлять его согласованным семейным правилом до отдельного решения. Плашка процента — не кнопка.
6. **Тулбар rustdgc:** кнопки стали фиксированной ширины после замечания пользователя; не проверено, помещается ли весь набор при узком окне и масштабировании. Текст не должен обрезаться, а поиск — становиться недоступным.
7. **Полная визуальная сверка:** источники и линтеры не дают доказательств одинаковости интерфейсов. Нужны ручные проверки светлой/тёмной/системной тем, заголовков, меню, всплывающих списков, полей, диалогов, рядов и их состояний, полос прокрутки, клавиатуры, разных размеров окна и масштабов.
8. **Motion:** задана системная настройка reduce motion, но полное покрытие всех компонентов не проверено. Проверять появление/закрытие меню, tooltip, поля, скролл и фоновые окна в каждом приложении.
9. **Специальные доменные цвета и формы:** у Copirust граф потока, у rustdgc бренды источников, у 7ruzt цветные буквы — не приравнивать их автоматически к обычным кнопкам и не удалять, не рассмотрев контекст и поведение.

## 6. Чек-лист следующего прохода

- [ ] Сравнить фактические экраны во всех четырёх приложениях на одинаковых темах и масштабе.
- [ ] Проверить кнопки темы в заголовке и сохранение выбора после перезапуска.
- [ ] Прогнать чистые unit/UI-линтеры каждого проекта и `gpui-kit-theme` на Windows; записать точные команды и результат, не подменять их поиском по исходникам.
- [ ] Добавить несколько тестовых тем в отдельном временном рабочем дереве, пересобрать четыре приложения и проверить появление, корректную палитру, overlay, fallback удалённой темы; тестовые темы не оставлять в пользовательском дереве без решения.
- [ ] Проверить диалоги при длинном тексте, клавиатурное перемещение и скролл.
- [ ] Уточнить разрешённую форму доменных плашек и синхронизировать семейный гайд с решением.

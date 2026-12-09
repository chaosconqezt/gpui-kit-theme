# План работ по семейной теме и отточке UI (`gpui-kit-theme` + `TN` + `Copirust`)

Список задач по приведению темы и первых двух приложений семьи к единому стандарту.

---

## Этап 0. Консолидация скиллов и UI-гайда — ✅ ВЫПОЛНЕНО
- [x] Удалить чужой дизайн-гайд `gpui-kit-design-guides` (`design-guides.md`) отовсюду.
- [x] Убрать локальные копии `.agents/skills` из `gpui-kit-theme` и `Total-Navigator`.
- [x] Сделать `gpui-kit-theme/skills/` единственным источником правды для всей семьи (`skills/ui/SKILL.md` + `PORTING.md` для UI, `skills/gpui-kit/` для технической механики без GUI-харнессов).
- [x] Обновить маршруты чтения в `AGENTS.md` и `docs/UI.md` у `gpui-kit-theme`, `Total-Navigator` и `Copirust`.

---

## Этап 1. Схлопывание и расчистка внутри `gpui-kit-theme` (+ `tn-gui-tests`) — ✅ ВЫПОЛНЕНО
- [x] **Убрать легаси-полоску пометки (`MARK_BAR` / `MARK_SLOT`):**
  - переведены демо-таблицы в `examples/theme_check.rs`, `examples/theme_check/tn_view.rs` и `examples/palette_dump.rs` со старых методов `roles::RowLook` на актуальный `list::*`;
  - удалены неиспользуемые легаси-функции и константы из `tokens.rs`, `roles.rs` и `checks.rs` (`MARK_BAR`, `MARK_SLOT`, `CURSOR_BAR`, `roles::mark_bar`, `roles::cursor_bar`, `roles::marked_*`, `roles::selection_*`, `roles::compare_*`, старые методы `RowLook`); проверки `checks::run` сведены к единой модели `list::*`.
- [x] **Схлопнуть дубли слоёв и мелких файлов в `gpui-kit-theme`:**
  - `dialog::modal_layer` объединён с `dialog::shell_layer`;
  - крошечные внутренние файлы `progress_value.rs` (в `controls.rs`), `row_logic.rs` (в `list.rs`) и `roles/tests.rs` (в `roles.rs`) влиты по месту и удалены;
  - закрыты 3 warning'а `dead_code` на non-Windows таргетах в `src/system.rs` (`#[cfg(any(windows, test))]`);
  - проверен `Palette::from_theme_color` — оставлен как симметричный обратный маппинг к `to_theme_color` (покрыт интеграционным тестом `tests/theme.rs`).
- [x] **Вычистить пустой пакет `crates/tn-gui-tests` из `Total-Navigator`** и убрать его из `Cargo.toml`.
- [x] **Актуализировать 4 проверки в `Total-Navigator/crates/tn-ui/tests/ui_rules.rs`** под `dropdown_row_px` и масштабирование шрифта в `windows/viewer.rs`.

---

## Этап 2. Выравнивание UI `Copirust` и `Total-Navigator` по `skills/ui/SKILL.md` — ✅ КОД ГОТОВ
- [x] **Порядок кнопок во всех 7 диалогах `Copirust` (`family-ui` §6):**
  - перевёрнут порядок в подвалах диалогов (`editor.rs` + все 6 `open_dialog` в `app.rs`) на единый семейный: **сначала Главное действие (`.primary()` / `.danger()`), справа рядом — Отмена (`.outline()`)**;
  - `Copirust/crates/app/src/app/controls.rs` схлопнут на штатные `gpui_kit_theme::controls::{dialog_button, toolbar_button}` (`decision_button` и кастомный `toolbar_button(..., bool)` убраны; оставлена только высокая кнопка прогона `action_button` `3.6rem` и `style_dialog_cancel` для `DialogClose` на `DIALOG_BUTTON_WIDTH`).
- [x] **Оверлеи `Copirust` (`Trash`, `History`, `Report`, `Progress` в `view.rs`):**
  - `render_overlay` и `render_progress_frame` переведены на `gpui_kit_theme::dialog::{header, card, shell_layer}` (фирменный градиент активного заголовка, `TITLE_BAR_HEIGHT`, `palette.panel`, `RADIUS_SURFACE`, перехват скролла).
- [x] **Радиусы и полупрозрачности в `Copirust` (`family-ui` §2, §3, §17):**
  - капсулы `rounded_full()` на UI-контролах в `view.rs` заменены на `RADIUS_CONTROL` / прямую линию разделителя (круги точек графа потока не тронуты);
  - ручные ховеры `secondary.opacity(0.45)` и `border.opacity(0.5)` в `tabs.rs` заменены на `roles::hover_background(&palette)` и чистый `border`;
  - тинты вкладок фильтров, плашки предупреждения, бейджа статуса и дроп-зон путей в `view.rs` переведены на плоские семейные поверхности (`palette.panel`, `roles::soft_accent_background`, `roles::hover_background`, чёткие 1 px рамки).
- [ ] **Совместный визуальный прогон `TN` + `Copirust` глазами:**
  - проверить оба приложения бок о бок во всех 4 темах (`Светлая`, `Тёмная`, `Система`, `Серая`) и докрутить любые детали по фидбеку.

---

## Этап 3. Портирование следующих программ на отточенный `gpui-kit-theme`
- [ ] Портировать следующее GPUI-приложение строго по `PORTING.md` и `skills/ui/SKILL.md`.

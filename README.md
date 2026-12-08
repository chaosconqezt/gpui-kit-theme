# gpui-kit-theme

Shared design tokens and GPUI Kit theme for the vibe-code desktop apps.

The crate owns the family palette, the compact desktop scale, and the mapping
onto `gpui_kit::component::theme::ThemeColor`. Application layout metrics
(columns, pane widths, cards, domain-specific graph colours) stay in the
applications.

Every family application (Copirust, Total Navigator, 7ruzt) takes its colours,
type base, density, radii, focus and shadow from this crate. For the mode that
matches the OS, the crate reads the window surface, text, accent and font from
the system; the family documents remain the fallback and the other half. An
application does not carry a palette of its own.

## Use

```toml
[dependencies]
gpui-kit-theme = { path = "../gpui-kit-theme" }
```

Call it after `gpui_kit::init(cx)`, which installs the theme globals:

```rust
gpui_kit::init(cx);
gpui_kit_theme::install(window, cx, &gpui_kit_theme::Overrides::default())?;
```

`install` applies the embedded dark and light documents and follows the system
appearance. When the requested mode matches the current system appearance,
`apply` takes the window background, text and accent from Windows
(`UISettings`); the family document supplies the semantic colors and the other
mode. An application that persists its own mode and documents uses `apply`:

```rust
let documents = gpui_kit_theme::embedded_documents()?;
gpui_kit_theme::apply(preference, &documents, &overrides, Some(window), cx)?;
```

A product that owns its dark document pairs it with the embedded light one:

```rust
let documents = gpui_kit_theme::ThemeDocuments::from_dark(my_dark)?;
```

Both modes are registered with the framework theme, so `theme_name()` reports
`Family Dark` / `Family Light` and a later `Theme::change` keeps the family
colors instead of the framework default. `apply` is still the recommended
entry point: a plain registered theme file clamps selection opacity to the
framework's translucent limits, while `apply` restores the family's solid
selection.

## Typography and density

The family uses one text size and one compact control size:

```rust
use gpui_kit::component::Sizable as _;
use gpui_kit_theme::{CONTROL_SIZE, TOOLBAR_CONTROL, TOOLBAR_ICON, TextToken as _};

div().text_body().child("One size for every glyph");
Button::new("compact").small(); // equal to CONTROL_SIZE
Button::new("toolbar")
    .icon(IconName::Eye)
    .w(TOOLBAR_CONTROL)
    .h(TOOLBAR_CONTROL);
```

`TOOLBAR_CONTROL` is the common icon-only toolbar control: 2.333 rem, so it
follows the body text and the system scale (≈34.7 px at the 100 % scale), and
`TOOLBAR_ICON` is the 1.167 rem glyph inside it. Both stay in rem, so they follow
the system text scale. `TITLE_BAR_HEIGHT` is the framework's caption height, so
a custom title bar and the window controls the framework paints stay on one
line. `ROW_HEIGHT`, `RADIUS_CONTROL`, `RADIUS_SURFACE`, `FOCUS_RING` and
`SHADOW` describe the shared desktop rhythm; layout metrics stay in the
application.

The window `rem` base comes from the Windows UI font and the system "Make text
bigger" scale (`UISettings::TextScaleFactor`), plus one logical pixel: the
family body text is the Windows UI size + 1 px, because the Explorer-sized UI
reads small in an application window. The system font family is used when
Windows reports an installed one; other platforms keep the built-in sizes.
The monospace size stays at the framework default: code blocks are not tied to
the body rem, so a text-scale change does not enlarge every listing twice.

## Overrides

`Overrides` keeps the family surfaces, type scale, and density while letting an
application carry its own accent or a different window surface:

```rust
let overrides = gpui_kit_theme::Overrides::default()
    .with_accent(gpui_kit::Hsla::from(gpui_kit::rgb(0xDC2626)))
    .with_background(gpui_kit::Hsla::from(gpui_kit::rgb(0x0B0A09)));
```

`background` must match the document's mode: a dark window stays at lightness
`0.35` or below, a light window at `0.65` or above. The derived ladder and the
family text roles assume that direction; a mismatch is reported as an error
instead of producing unreadable text.

By default the surfaces and the accent follow Windows when the requested mode
matches the system appearance. The family palette remains the fallback for the
other mode and for platforms without system colors:

```rust
// Windows surfaces, system accent (default).
let system = Overrides::default();

// Family light/dark surfaces and the family amber accent.
let family = Overrides::default()
    .with_family_colors()
    .with_family_accent();

// System surfaces, but keep the family amber accent.
let mixed = Overrides::default().with_family_accent();
```

An explicit `with_accent`, `with_background`, `with_panel` or `with_control`
always wins over the system colors.

## System look

`gpui_kit_theme::system::look()` reports what the platform contributes:

- UI font family and the rem base, including the accessibility text scale;
- the personalization accent ramp (`Accent`, `AccentLight1..2`,
  `AccentDark1..2`) and the system background/foreground;
- whether high contrast is on and the `GetSysColor` roles to map.

The classic `UIElementColor` roles (`Highlight`, `Hotlight`, `ActiveCaption`,
`ButtonFace`, `GrayText`) are not used for the regular theme: they stay fixed to
the light Win32 look and would override the user's accent. Surfaces, muted text,
links and selection are derived from `Background`/`Foreground` and the accent
ramp instead.

Windows reports its dark-mode `Background` as pure black, which is not a usable
window surface. `normalize_window` raises the shell window to Explorer's
`#202020`; the file canvas is a separate, darker `content` role (`#191919`).
Applications paint the file list with `content`, not `background`/`window`:
the window stays the shell surface, so a Settings-like page and a file manager
share one ladder instead of both looking like the file canvas. The chrome,
sidebar, tab bar and status bar use `#202020`; panels use `#262626`, controls
`#2A2A2A`, borders `#333333`, and the neutral dark selection `#2D2D2D` as
Explorer paints it. Text fields are recessed: their border is `#101010`, which
the framework composites into a `#1F1F1F` well on the panel instead of a light
gray block. The active title bar is a separate role: `#0A0A0A` in dark mode and
white in light mode, exactly as Explorer paints it.
Light mode keeps a white file canvas (`content`) with `#F3F3F3` chrome. Controls,
rows and borders are distinct steps rather than one shared hover colour.

A window opened with the default system titlebar is painted by Windows, not by
the palette, and the caption follows the personalization settings: it can come
out `#202020`, accent-tinted or black on different machines. `apply` therefore
pins the real caption to the resolved `title_bar` through DWM
(`DWMWA_CAPTION_COLOR`/`DWMWA_TEXT_COLOR`, plus the immersive dark-mode flag),
and `DWMWA_BORDER_COLOR` keeps the frame from reading as a gray strip under it.
High contrast keeps the system caption. Auxiliary windows opened after the main
one get the same treatment with `style_title_bar(window, cx)`.

DWM paints a custom caption the same in both activation states, so the theme
watches `WM_NCACTIVATE`/`WM_ACTIVATE` on each styled window: the active caption
is the family `title_bar` (`#0A0A0A` dark, white light), the inactive one steps
back to `chrome` (`#202020` dark, `#F3F3F3` light) with muted title text, which
keeps the Explorer active/inactive cue.

The window's outer edge is Windows' own frame: `DWMWA_BORDER_COLOR` pinned to
`roles::window_border(palette)` — one pixel, a touch stronger than `border`, and
its own role rather than the caption colour, which the frame would simply merge
into. DWM draws it along the real window shape, rounded corners included, so the
theme paints no frame in the client area: a client-side hairline sits on top of
the OS one (two pixels), and the caption's rounded clip eats it at the arcs.
A root border is no substitute either — it is painted before its children, so
the caption and the bands cover it and the window ends up with no edge at all.

A window that hides the native caption and draws its own title bar takes the
same roles from `roles::title_bar_look(palette, active)`: the active bar fills
with `title_bar`, the inactive one steps back to `chrome`, and the title text
falls back to `text_muted`. The bar closes itself with a one-pixel `border`
step under the caption — the line that separates the caption from the body is
the theme's, so no application draws its own.

The fill comes from
`roles::title_bar_background(&look)`: a faint vertical bend with a darker top
edge and the `title_bar` role at the bottom, the shape the framework's own
caption token has. The theme paints it itself because a theme built from whole
colours projects a flat token, and a flat caption reads as a slab. The inactive
window is the flat `chrome` step — a token knows nothing about activation. The checker is the first user of that path
(`cargo run --example theme_check`): `TitleBar::window_options()` owns dragging
and double-click, the band is the framework `TITLE_BAR_HEIGHT` high, the app
mark and the flat application menu sit on the left, and the subject is centered
in the space between the menu and the window controls. The native DWM path
above stays for windows that have not moved to the custom bar yet.

`apply` maps every role Windows reports: window, chrome, panels, controls,
borders, muted text, selection, links and the accent. Legacy element roles are
light by design, so a role that does not match the current system side (for
example `ButtonFace` while Windows is dark) is derived from the system
background/foreground instead.

When high contrast is on, `apply` uses the `GetSysColor` roles instead of the
brand palette. For regular light/dark, `WindowAppearance` selects the mode and
the system colors are used only when the requested mode matches that
appearance, because Windows reports a single palette at a time.

## Reading roles

Views that need the semantic family roles (selection, cursor, file icons) read
the exact palette installed by `apply`:

```rust
let palette = gpui_kit_theme::active_palette(cx);
let selected = gpui_kit_theme::roles::selection_background(&palette);
let caption = gpui_kit_theme::roles::title_bar_look(&palette, window.is_window_active());
```

`roles.rs` is the single owner of the row hierarchy and of the caption's
active/inactive pair. An application passes a
`RowLook` with independent `cursor`, `marked`, `hover` and `active` flags; it
never assembles row fills from palette fields:

```rust
use gpui_kit_theme::roles::{self, RowLook};

let hover = roles::row_background(RowLook { hover: true, ..Default::default() }, &palette);
let cursor = roles::row_background(RowLook { cursor: true, active: true, ..Default::default() }, &palette);
let marked = roles::row_background(RowLook { marked: true, ..Default::default() }, &palette);
let text = roles::row_foreground(RowLook { cursor: true, active: true, ..Default::default() }, &palette);
```

Two channels, the way Total Commander splits them:

- the cursor owns the fill — the system accent, the same in both panes;
- the mark owns the file name colour and a 3 px strip in the marker slot; the
  row keeps the normal background.

The fill priority is cursor → hover → content; a marked row has no fill at all.
`active` does not change the cursor fill: focus is carried by the pane header
underline (`PANE_UNDERLINE`), so the cursor position stays visible in both
panes. Hover is a 4 % step towards the text colour and is applied by the view
only when the row is neither a cursor nor marked.

The mark colour comes from `Palette::mark`, is lifted or lowered along its own
lightness until it reads on the row, and is never derived from the accent: the
accent lives in the fill, the mark lives in the text, so the two cannot collide.
Under the cursor the name uses the cursor text, and the strip is re-read against
the accent fill (3:1) so both signals survive. `MARK_SLOT`, `MARK_BAR`,
`CURSOR_BAR` and `PANE_UNDERLINE` fix the geometry. Applications do not define
substitute row-color tokens.

`active_palette` returns the resolved `Palette` from the GPUI global, so roles
the framework theme does not carry (`folder`, the separate selected-row text,
`destructive`) stay intact. When the family theme has not been installed yet it
falls back to `Palette::from_theme_color(cx.theme())`, which reconstructs the
framework-visible roles (`folder` from `chart_5`, a readable selected-row text)
but folds `destructive` into `danger`.

## Following the OS

`watch` attaches the family theme to `WindowAppearance` changes:

```rust
let _subscription = gpui_kit_theme::watch(
    preference,
    documents,
    overrides,
    window,
    cx,
);
```

Keep the returned `Subscription` alive. The watcher is opt-in rather than part
of `apply`: an application that owns its own type scale must apply it after each
family update, and two automatic watchers would race.

## Visual checker

```text
cargo run -p gpui-kit-theme --example theme_check
```

The checker opens a window with the same install path the applications use:
`apply` with `Overrides::default()`. It starts on `System`, so the surfaces,
text and accent come from Windows; `Light` and `Dark` force the family document
for the other half and keep the system accent. There are no per-application
palettes in it, by design: the point is to see the one family theme before an
application is allowed to touch it.

Pages show the shapes the family actually uses: two file panes with the five row
states, a comparison table with an inline diff, an archive tree with a property
sheet, a component catalog, the resolved palette with the eight color checks, and
the `Анимации` catalog. The footer always shows the requested and rendered mode,
the accent, the body/row sizes, and the number of passing checks.

The animation page holds 100 numbered cards (`001`–`100`): entrances, menus,
dialogs, lists, controls, text, data, and deliberately silly effects. A click
replays a one-shot (`↻`), opens or closes a layered demo (`▸`), or starts and
stops an ambient loop (`⏯`). Numbers are stable, so a report can say "element 69"
or "element 22 does not work". Every animation reads the active palette and
respects the light/dark switch; there are no hard-coded animation colors.

## Color checks

```text
cargo run -p gpui-kit-theme --example palette_dump -- --out out
```

The dump writes `out/theme-<mode>-<accent>.json` for `[dark, light] x`
`{#EA005E, #0078D4, #F2B705, #00A86B}` and `out/report.json`. It resolves the
embedded documents with a fixed accent — no GPUI, no window, no system accent.
The report `matrix` carries, per run, the five row fills (`fills`, `fills_rgb`):
normal, hover, marked, cursor inactive and cursor active. Repeats are
intentional — a marked row has no fill and both panes show the same cursor.
`fills` is 8-bit hex for reading, `fills_rgb` are the exact floats. The per-row
text, name and strip are in `theme-<mode>-<accent>.json`. The process exits with
status `1` when a check fails. `--full` keeps the measured values for passing
checks.

| id | rule |
|---|---|
| `mark.bar_present` | every marked row has a strip and `MARK_BAR == 3 px` |
| `mark.text_contrast` | the marked file name reads on the row (`>= 4.5`) |
| `mark.differs_from_text` | CIEDE2000 between the mark name and the body text `>= 20` |
| `cursor.active_is_accent` | `hue_distance(cursor, accent) <= 25°` and `hsl_chroma >= 0.10` |
| `cursor.text_contrast` | the cursor text reads on the accent fill (`>= 4.5`) |
| `cursor.composes_with_mark` | the cursor keeps its accent fill and the mark strip is still present and reads on it (`>= 3.0`) |
| `text.contrast` | text and file name `>= 4.5` on every row fill; mark strip `>= 3.0` |
| `icon.role_colours` | folder and file have different roles and `>= 3.0` against the content fill |

`hsl_chroma` is HSL chroma (`s * (1 - |2l - 1|)`), the scale the family
documents use. `delta_e2000` is CIEDE2000; OKLab is available as `color::oklab`
/ `color::oklab_distance` but is not the threshold metric. The oracle for the
numbers is the `color.rs` tests, not an external Python implementation: the two
use different chroma spaces.

The two channels are checked separately. The cursor is the only filled row and
must be the accent in both panes; the mark is a text colour plus a strip and
never a fill. Hover is a fixed 4 % step from `content` towards `text`, so it
stays a hint below both persistent states and does not depend on the panel
content gap. The mark colour is the document `mark`, adjusted only along its own
lightness until it reads on `content`; it is not derived from the accent, so no
hue collision is possible and there is no runtime hue walk. `Palette` stores no
derived row fills: the roles compute the name, the strip and the hover fill on
demand.

The strip is re-read against the actual fill, not against `content`: on a
marked row under the cursor the fill is the accent, and a document blue pair
(cyan on pink) sits at 1.3:1 without that adjustment.


## Versioning

`0.6.0` raises the family body text by one logical pixel over the Windows UI
size; every rem-based size (body, row height, toolbar control, icon) follows.
The resolved palette, `Overrides`, `apply` and `watch` are unchanged.

`0.3.0` adds the light document, `ThemeDocuments`, the framework registration,
the Windows system look and the watcher. The `apply` signature is a breaking
change: it takes `&ThemeDocuments` instead of one `ThemeConfig`.

`0.3.1` added `RowState` and the `row_background` / `row_foreground` hierarchy.

`0.4.0` replaces the mutually exclusive `RowState` with the flag-based
`RowLook`, adds the `mark` palette role with runtime hue deflection, paints the
cursor with the system accent, and replaces the mark glyph column with a 3 px
strip plus a 6 px gap.

`0.5.0` gives the two channels their final split: the cursor alone fills a row
(the accent, identical in both panes), the mark is only the file name colour and
the strip, and the mark tone is document-only. Breaking: the `Palette` fields
`mark_tone`, `hover_fill`, `marked_fill`, `hover_weight` and `mark_weight` are
gone, as are `HOVER_TARGET`, `MARK_TARGET`, `MARK_NAME_CONTRAST`,
`cursor_foreground`'s `active` argument, `checks::state_pairs`,
`checks::distances_from_normal` and `checks::hierarchy_ok`.

Tag the repository (`v0.1.0`, `v0.2.0`, ...) and let each application pin the
tag in `Cargo.toml`. `Cargo.lock` records the exact commit. For local theme
work, override the dependency with a `.cargo/config.toml` `paths` entry instead
of switching tags on every edit.

`ThemeConfig`, `Palette`, `Overrides`, `ThemeDocuments`, `SystemLook`,
`HighContrastColors`, `AccentSource` and `ColorSource` are `#[non_exhaustive]`:
fields can be added without another breaking change, but external struct
literals are not allowed.

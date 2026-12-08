# gpui-kit-theme

Shared design tokens and GPUI Kit theme for the vibe-code desktop apps.

The crate owns the family palette, the compact desktop scale, common dialog
primitives, and the mapping onto `gpui_kit::component::theme::ThemeColor`.
Application-specific layout metrics (columns, pane widths and domain-specific
graph colours) stay in the applications.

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

## Family dialog primitives

`controls::dialog_button(id, label)` returns a normal compact `Button` with the
shared 112 px action width. Callers choose its variant, enabled state, focus
handle and action. `dialog::{header, card, body, footer, modal_layer}` compose
the visual shell: the header and action strip are siblings of the bounded,
scrollable body.

The application keeps a `ScrollHandle` and a unique body ID, builds the contents
and actions, and passes the actual size of the containing area (normally
`window.viewport_size()`) to `modal_layer`. The layer is positioned against a
relative parent that fills that area. Reset the handle when opening a new dialog
if its scroll position should start at the top. The application also owns the
modal state, focus, Tab, Escape and dismissal; the visual helpers do not install
another keyboard handler. The fixed header and footer must themselves fit in
the available height. See `examples/theme_check/tn_view.rs` and
`examples/theme_check/text_window.rs` for their use.

`controls::text_button(id, label)` returns a normal text `Button` at
`CONTROL_SIZE` without setting a width, minimum, maximum, flex policy or
clipping. The caller chooses the layout, variant, focus, enabled state and
handler. It does not call the framework's separate `compact()` padding option.
For a stateful toggle, the caller must also provide its accessible name and
`toggled` state; those are not inferred from a neighbouring label.

`controls::action_button(id, label)` is the page-action counterpart: its
`ACTION_BUTTON_WIDTH` is 10.5 rem, preserving the checker's existing
scale-dependent width on Compare, Archive and Components. The caller still
supplies variants, focus and actions. Dialog footers instead use the 112 px
`dialog_button`. Both constructors build on `text_button` and retain their
respective width and flex policies.

`controls::icon_button(id, icon)` returns a normal icon-only `Button` sized to
`TOOLBAR_CONTROL`. The caller sets its variant, accessible name, tooltip, focus
and action. In particular, a glyph alone is not an accessible name.

`controls::section_card(palette)` is a non-modal vertical section with the
family panel surface, outline, surface radius and `p_3` padding. Width, flex,
gap, children, focus and actions stay with the caller. The checker uses it for
its component and palette sections; it does not replace the modal dialog shell.

`controls::field_frame(palette, focused, invalid, child)` draws the field's
`content` surface and `input` border. Focus uses the accent; an unfocused invalid
field uses the danger role. Focus takes precedence so it remains visible, so an
error must also be described in words. The frame is only a visual shell: the
caller retains `InputState`, focus, input, validation and the enabled state. For
a Kit `Input`, use `.appearance(false).bordered(false).focus_bordered(false)`
and `.focus_ring(false)` before putting it in the frame, so it does not draw a
second outline; import `gpui_kit::component::FocusableExt` for the last method.
Disable the `Input` itself with `.disabled(true)` when it must reject input.
Notify the owning view on `InputEvent::Focus` and `Blur` as well as changes so
the outer border is refreshed. The caller also decides whether clicking the
frame's padding should focus the input.

`controls::progress_bar(palette, fraction)` draws a `PROGRESS_BAR_HEIGHT` track
with a bounded `0..=1` fraction; negative/positive infinity go to the nearest
end and NaN goes to zero. The caller supplies the operation, text, buttons and
accessible semantics. For meaningful progress, give the returned element a
stable ID, `Role::ProgressIndicator`, an accessible label and numeric range/value
matching the bounded fraction. The checker demonstrates the modal progress,
its compact queue indicator (which retains its smaller geometry and chrome
surface), and 0%, 55% and 100% samples. For a track with different geometry,
`controls::progress_track(fill)` supplies only the full-width, clipped, rounded
track; the caller supplies the fill, height, background and semantics. The
archive's static packing illustration uses this lower-level helper so its fixed
fill width remains unchanged; its 62% label is illustrative, not a live value.

The fixed `TITLE_BAR_HEIGHT` is measured in pixels, while `TOOLBAR_CONTROL` uses
rem and can be taller, especially at a large text scale. The close button uses
the same geometry as TN; its clipping and hit area in the fixed header still
need a GUI check on the target platform.

## Child-window placement

`window::child_placement` calculates initial bounds centered within the supplied
parent bounds and carries the supplied `display_id` through. Its minimum,
maximum and desired per-edge inset are caller parameters. The maximum limits
only the initial size, not later resizing. When the parent is smaller than the
requested minimum, both the calculated bounds and the returned platform minimum
are reduced to fit; the content must still be usable at that size. Invalid
bounds or limits return `None` so the caller can choose a platform fallback.

The checker uses this calculation for F3/F4 with a 560×360 minimum, 960×680
maximum and 32 px inset, while retaining its display-centered fallback when the
parent geometry is unavailable. The OS or compositor may override positioning,
scaling or minimum sizes; verify real windows, mixed-DPI monitors and a small
parent on the target platform. This function does not open a window or obtain
monitor/work-area bounds.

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

For new family list rows, pass the independent `cursor`, `marked`, `hover` and
`active` flags to the opt-in `list` functions:

```rust
use gpui_kit_theme::{list, roles::RowLook};

let state = RowLook { cursor: true, active: false, ..Default::default() };
let fill = list::row_background(state, &palette);
let name = list::row_name_foreground(state, &palette);
```

Paint `fill` over `palette.content`. A cursor wins over hover; the active cursor
uses the opaque accent and the inactive one uses it once at
`list::INACTIVE_CURSOR_OPACITY` (0.35). Do not fade it a second time. The new
API chooses inactive-cursor text against the composited fill for readability;
this may differ from older applications. A mark changes the name colour, with
no fill, strip or marker slot, including when either cursor is on the row.
Application state, columns, interaction and the pane-header underline remain
caller-owned. `list::table_row(palette, background)` separately supplies a
full-width, padded horizontal table row at `ROW_HEIGHT`; it sets neither a
cursor/mark policy nor interactions or a marker slot. The checker's existing
Compare and Archive tables supply their own striped/selected fills and retain
their legacy empty slot explicitly so their column geometry does not change.

The theme document's optional `mark_on_cursor` is the preferred mark-name tone
for both cursors. The embedded light and dark documents set it separately; an
older document without the field falls back to its `danger` colour. A custom
`ThemeOverlay` can override it as any other colour role:

```json
{ "dark": { "mark_on_cursor": "#EF8080" }, "light": { "mark_on_cursor": "#B42318" } }
```

`list::row_name_foreground` keeps the preferred hue, saturation and alpha, and
adjusts lightness against the actual opaque cursor fill or the inactive fill
composited on `content`. It prefers a readable tone at least CIEDE2000 20 away
from the ordinary cursor name; if none is found, it uses the most distinct
readable tone, or the ordinary name if no candidate is readable. Therefore the
value in `Palette::mark_on_cursor` and the palette swatch is a preference, not
necessarily the rendered RGB. An applied `active_palette` preserves a custom
document; the framework-only fallback has no such role and uses the embedded
preference. High contrast uses system text colours instead of inventing a hue.

**Limitations:** a colour-only cue may remain indistinguishable for some theme,
accent, high-contrast or colour-vision combinations. A translucent row over a
translucent content backing is also unknowable without the surface beneath it.
`checks::run_list_rows` reports insufficient contrast/separation or unknown
backing instead of promising visibility. Its colour calculations do not verify
rendered pixels or perception; manual review is still required.

The existing `roles::RowLook` methods, `roles::row_background`,
`roles::mark_bar`, `MARK_BAR` and `MARK_SLOT` keep their previous behavior for
compatibility: the old role uses the same opaque cursor in both panes and a
mark strip. Some existing applications already apply their own inactive fade;
do not add one to that old role. The new API does not change those consumers.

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

Pages include two mock file panes, a comparison table, an archive tree, a
component catalog, sample cards and the resolved palette. The component and
palette pages show the new list states and their separate checks, including the
colour-only mark under each cursor. The footer shows the requested and rendered
mode, the accent, the body/row sizes, and the number of passing **legacy role**
checks.

The `Семплы` page exercises ordinary and checked popup menus. Selecting an item
updates the sample; hovering another menu switches an already-open popup, and
Escape or an outside click closes it.

## Color checks

`checks::run` and `palette_dump` retain the **legacy role** report below. They
are not silently replaced by the newer list appearance. The separate
`checks::run_list_rows` report is shown in the checker: it checks cursor
opacity, mark fill, distinct marked names, text and icon contrast. The
`list.mark_under_cursor` check measures both the name's contrast against the
visible fill and its CIEDE2000 distance from the ordinary name, for each pane;
it fails when either requirement cannot be met or measured. This is not a
rendered-pixel or accessibility check. The newer report is not included in
`palette_dump` or the legacy footer count; the dump does include the preferred
`mark_on_cursor` palette role.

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

These legacy checks treat the cursor as the same opaque accent in both panes
and a mark as a name colour plus a strip, never a fill. Hover is a 4 % step from
`content` towards `text`. The current legacy marked-name role derives a readable
tone from `danger`; the strip is re-read against the row's actual fill. Those
roles and checks remain available for existing consumers, but do not describe
the new no-strip, faded-inactive-cursor list API above.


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

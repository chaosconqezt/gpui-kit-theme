# gpui-kit-theme

Shared design tokens and GPUI Kit theme for the vibe-code desktop apps.

The crate owns the family palette, the compact desktop scale, and the mapping
onto `gpui_kit::component::theme::ThemeColor`. Application layout metrics
(columns, pane widths, cards, domain-specific graph colours) stay in the
applications.

## Use

```toml
[dependencies]
gpui-kit-theme = { path = "../gpui-kit-theme" }
```

Install the family theme in the window:

```rust
gpui_kit_theme::install(window, cx, &gpui_kit_theme::Overrides::default())?;
```

An application that persists its own mode and theme document uses `apply`:

```rust
gpui_kit_theme::apply(preference, &config, &overrides, Some(window), cx)?;
```

## Overrides

`Overrides` keeps the family surfaces, type scale, and density while letting an
application carry its own accent or a darker window surface:

```rust
let overrides = gpui_kit_theme::Overrides {
    accent: Some(gpui_kit::Hsla::from(gpui_kit::rgb(0xDC2626))),
    background: Some(gpui_kit::Hsla::from(gpui_kit::rgb(0x0B0A09))),
    ..Default::default()
};
```

Layout tokens are intentionally not part of this crate.

## Versioning

Tag the repository (`v0.1.0`, `v0.2.0`, ...) and let each application pin the
tag in `Cargo.toml`. `Cargo.lock` records the exact commit. For local theme
work, override the dependency with a `.cargo/config.toml` `paths` entry instead
of switching tags on every edit.

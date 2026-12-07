//! Hex parsing and small HSLA helpers shared by the palette.

use gpui_kit::component::theme::Colorize as _;
use gpui_kit::{Hsla, Rgba, rgb, rgba};

/// Parses `#RRGGBB` or `#RRGGBBAA`.
pub(crate) fn parse_hex(value: &str) -> Result<Hsla, String> {
    let text = value.trim();
    let digits = text
        .strip_prefix('#')
        .ok_or_else(|| format!("color must start with #: {value}"))?;
    let (rgb_part, alpha) = match digits.len() {
        6 => (digits, 0xFF),
        8 => (
            &digits[..6],
            u8::from_str_radix(&digits[6..], 16)
                .map_err(|_| format!("alpha channel must be two hex digits: {value}"))?,
        ),
        _ => return Err(format!("expected #RRGGBB or #RRGGBBAA: {value}")),
    };
    let number =
        u32::from_str_radix(rgb_part, 16).map_err(|_| format!("invalid hex color: {value}"))?;
    if alpha == 0xFF {
        Ok(Hsla::from(rgb(number)))
    } else {
        Ok(Hsla::from(rgba((number << 8) | u32::from(alpha))))
    }
}

/// Formats a color as `#RRGGBB` or `#RRGGBBAA`.
///
/// The framework theme files take hex strings, so a resolved palette has to be
/// round-tripped through this form before it can be registered as a theme.
pub fn to_hex(color: Hsla) -> String {
    let rgba = Rgba::from(color);
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    if rgba.a >= 1.0 {
        format!(
            "#{:02X}{:02X}{:02X}",
            channel(rgba.r),
            channel(rgba.g),
            channel(rgba.b)
        )
    } else {
        format!(
            "#{:02X}{:02X}{:02X}{:02X}",
            channel(rgba.r),
            channel(rgba.g),
            channel(rgba.b),
            channel(rgba.a)
        )
    }
}

/// Moves a color along its own lightness axis, keeping hue, saturation and alpha.
pub(crate) fn with_lightness(color: Hsla, delta: f32) -> Hsla {
    Hsla {
        l: (color.l + delta).clamp(0.0, 1.0),
        ..color
    }
}

/// Returns `tone` unchanged when it reaches `min_contrast` on `surface`;
/// otherwise steps its lightness towards the readable side (lighter on a dark
/// surface, darker on a light one) until it does. Hue is kept.
pub(crate) fn readable_tone(tone: Hsla, surface: Hsla, min_contrast: f32) -> Hsla {
    let delta = if surface.l < 0.5 { 0.01 } else { -0.01 };
    let mut current = tone;
    for _ in 0..100 {
        if contrast_ratio(current, surface) >= min_contrast {
            break;
        }
        let next = with_lightness(current, delta);
        if (next.l - current.l).abs() < f32::EPSILON {
            break;
        }
        current = next;
    }
    current
}

/// Shortest distance between two hues in degrees, ignoring direction.
pub fn hue_distance(a: Hsla, b: Hsla) -> f32 {
    let delta = ((a.h - b.h) * 360.0).abs() % 360.0;
    delta.min(360.0 - delta)
}

/// Hue in degrees, `0..360`.
///
/// GPUI stores hue as a fraction of a full turn; this is the unit the family
/// thresholds use.
pub fn hue_deg(color: Hsla) -> f32 {
    color.h * 360.0
}

/// HSL chroma: saturation scaled by how far the colour is from grey.
///
/// This is the measure the cursor check uses (`cursor.active_is_accent`), not
/// OKLab chroma: it is cheap and stable across the family documents.
pub fn hsl_chroma(color: Hsla) -> f32 {
    color.s * (1.0 - (2.0 * color.l - 1.0).abs())
}

/// OKLab coordinates of an sRGB colour.
pub fn oklab(color: Hsla) -> [f32; 3] {
    let rgba = Rgba::from(color);
    let r = linear_channel(rgba.r);
    let g = linear_channel(rgba.g);
    let b = linear_channel(rgba.b);

    let l = 0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;

    let l = l.cbrt();
    let m = m.cbrt();
    let s = s.cbrt();

    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// Euclidean distance in OKLab, scaled by `100`.
pub fn oklab_distance(a: Hsla, b: Hsla) -> f32 {
    let a = oklab(a);
    let b = oklab(b);
    let dl = a[0] - b[0];
    let da = a[1] - b[1];
    let db = a[2] - b[2];
    (dl * dl + da * da + db * db).sqrt() * 100.0
}

/// CIEDE2000 perceptual distance between two sRGB colours.
///
/// The family thresholds (`mark.differs_from_text` and the role tests) are
/// calibrated in this metric, not in OKLab.
pub fn delta_e2000(a: Hsla, b: Hsla) -> f32 {
    ciede2000(lab(a), lab(b))
}

/// CIELAB (D65) coordinates of an sRGB colour.
fn lab(color: Hsla) -> [f32; 3] {
    let rgba = Rgba::from(color);
    let r = linear_channel(rgba.r);
    let g = linear_channel(rgba.g);
    let b = linear_channel(rgba.b);

    let x = (0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b) / 0.950_47;
    let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175 * b;
    let z = (0.019_333_9 * r + 0.119_192 * g + 0.950_304_1 * b) / 1.088_83;
    let f = |value: f32| {
        if value > 0.008_856 {
            value.cbrt()
        } else {
            7.787 * value + 16.0 / 116.0
        }
    };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// CIEDE2000 for two CIELAB colours.
fn ciede2000(left: [f32; 3], right: [f32; 3]) -> f32 {
    let [l1, a1, b1] = left;
    let [l2, a2, b2] = right;

    let c1 = (a1 * a1 + b1 * b1).sqrt();
    let c2 = (a2 * a2 + b2 * b2).sqrt();
    let c_bar = (c1 + c2) / 2.0;
    let g = 0.5 * (1.0 - (c_bar.powi(7) / (c_bar.powi(7) + 25f32.powi(7))).sqrt());

    let a1p = (1.0 + g) * a1;
    let a2p = (1.0 + g) * a2;
    let c1p = (a1p * a1p + b1 * b1).sqrt();
    let c2p = (a2p * a2p + b2 * b2).sqrt();
    let h1p = if c1p == 0.0 {
        0.0
    } else {
        b1.atan2(a1p).to_degrees().rem_euclid(360.0)
    };
    let h2p = if c2p == 0.0 {
        0.0
    } else {
        b2.atan2(a2p).to_degrees().rem_euclid(360.0)
    };

    let delta_l = l2 - l1;
    let delta_c = c2p - c1p;
    let delta_hp = if c1p * c2p == 0.0 {
        0.0
    } else if (h2p - h1p).abs() <= 180.0 {
        h2p - h1p
    } else if h2p - h1p > 180.0 {
        h2p - h1p - 360.0
    } else {
        h2p - h1p + 360.0
    };
    let delta_h = 2.0 * (c1p * c2p).sqrt() * (delta_hp / 2.0).to_radians().sin();

    let l_bar = (l1 + l2) / 2.0;
    let c_bar_p = (c1p + c2p) / 2.0;
    let h_bar_p = if c1p * c2p == 0.0 {
        h1p + h2p
    } else if (h1p - h2p).abs() <= 180.0 {
        (h1p + h2p) / 2.0
    } else if h1p + h2p < 360.0 {
        (h1p + h2p + 360.0) / 2.0
    } else {
        (h1p + h2p - 360.0) / 2.0
    };

    let t = 1.0 - 0.17 * (h_bar_p - 30.0).to_radians().cos()
        + 0.24 * (2.0 * h_bar_p).to_radians().cos()
        + 0.32 * (3.0 * h_bar_p + 6.0).to_radians().cos()
        - 0.20 * (4.0 * h_bar_p - 63.0).to_radians().cos();
    let delta_theta = 30.0 * (-((h_bar_p - 275.0) / 25.0).powi(2)).exp();
    let r_c = 2.0 * (c_bar_p.powi(7) / (c_bar_p.powi(7) + 25f32.powi(7))).sqrt();
    let s_l = 1.0 + (0.015 * (l_bar - 50.0).powi(2)) / (20.0 + (l_bar - 50.0).powi(2)).sqrt();
    let s_c = 1.0 + 0.045 * c_bar_p;
    let s_h = 1.0 + 0.015 * c_bar_p * t;
    let r_t = -(2.0 * delta_theta).to_radians().sin() * r_c;

    let term_l = delta_l / s_l;
    let term_c = delta_c / s_c;
    let term_h = delta_h / s_h;
    (term_l * term_l + term_c * term_c + term_h * term_h + r_t * term_c * term_h).sqrt()
}

/// Mixes `base` towards `other`; `amount` is the share of `other`.
pub(crate) fn mix_towards(base: Hsla, other: Hsla, amount: f32) -> Hsla {
    base.mix_oklab(other, 1.0 - amount.clamp(0.0, 1.0))
}

/// The active window title bar: a step above the chrome, not near-black — the
/// caption reads as part of the surface ladder while staying its own band.
pub(crate) fn title_bar_color(dark: bool) -> Hsla {
    Hsla::from(rgb(if dark { 0x26_26_26 } else { 0xFF_FF_FF }))
}

/// Explorer's dark file canvas: the backing under the file list/table.
///
/// Windows reports the dark `Background` as black and the crate normalizes it
/// to the chrome gray (`#202020`). The file canvas is darker than that gray, so
/// it is pinned to the Explorer value instead of being derived from the window.
pub(crate) fn dark_canvas() -> Hsla {
    Hsla::from(rgb(0x19_19_19))
}

/// The most muted mix of `text` towards `window` that still keeps `min_contrast`
/// against the window.
///
/// Secondary text should be quieter than the body text, but never drop below
/// the WCAG AA contrast floor. Windows' classic `GrayText` is not used: it is
/// a light-theme relic and can be unreadable on a dark surface.
pub(crate) fn muted_text(text: Hsla, window: Hsla, min_contrast: f32) -> Hsla {
    let mut best = text;
    for step in 1..=20 {
        let candidate = mix_towards(text, window, step as f32 / 20.0);
        if contrast_ratio(candidate, window) >= min_contrast {
            best = candidate;
        } else {
            break;
        }
    }
    best
}

/// The Explorer surface ladder for a base colour.
///
/// Dark mode takes the file canvas (`#191919`) as the base and steps brighter:
/// chrome (`#202020`), panels, controls and borders. The application window
/// itself is the chrome step, not the canvas. Light mode takes the window
/// background as the base, keeps the chrome light gray (`#F3F3F3`), makes the
/// file area white, and steps panels, controls and borders darker.
pub(crate) struct Surfaces {
    /// Backing of the file list/table: the file canvas, white in light mode.
    pub content: Hsla,
    /// Header surfaces: table/list heads, sidebar, tab bar and status bar.
    pub chrome: Hsla,
    pub panel: Hsla,
    pub row_alt: Hsla,
    pub row_hover: Hsla,
    /// Neutral Explorer row selection; light mode replaces it with the accent.
    pub row_selected: Hsla,
    pub control: Hsla,
    pub control_hover: Hsla,
    pub border: Hsla,
}

pub(crate) fn explorer_surfaces(base: Hsla, dark: bool) -> Surfaces {
    if dark {
        // `base` is Explorer's file canvas (`#191919`); panels and controls
        // step up towards the chrome, and selection stays close to it. The
        // steps are widened past Explorer's own so neighbouring bands stay
        // distinguishable on large surfaces.
        Surfaces {
            content: base,
            chrome: with_lightness(base, 0.045),
            panel: with_lightness(base, 0.072),
            row_alt: with_lightness(base, 0.016),
            row_hover: with_lightness(base, 0.084),
            row_selected: with_lightness(base, 0.098),
            control: with_lightness(base, 0.08),
            control_hover: with_lightness(base, 0.10),
            border: with_lightness(base, 0.13),
        }
    } else {
        // `content` clamps at white, so `chrome` is #F3F3F3 both when Windows
        // reports a white background and when it reports #F3F3F3. The family
        // light ladder steps darker from the chrome: panel, then control, then
        // the border.
        let content = with_lightness(base, 0.047);
        Surfaces {
            content,
            chrome: with_lightness(content, -0.047),
            panel: with_lightness(content, -0.085),
            row_alt: with_lightness(content, -0.036),
            row_hover: with_lightness(content, -0.085),
            row_selected: with_lightness(content, -0.105),
            control: with_lightness(content, -0.10),
            control_hover: with_lightness(content, -0.125),
            border: with_lightness(content, -0.18),
        }
    }
}

/// The border colour GPUI Kit uses for text fields.
///
/// The framework paints an input well as a translucent tint of its `input`
/// border over the surface behind it. Dark mode therefore needs a much darker
/// border than the card: on a `#262626` panel it lands near `#1F1F1F`, so the
/// field reads as a recessed well instead of a light gray block. Light mode
/// keeps the shared border, because the framework fills the well from the
/// window colour there.
pub(crate) fn field_border(content: Hsla, border: Hsla, dark: bool) -> Hsla {
    if dark {
        with_lightness(content, -0.035)
    } else {
        border
    }
}

/// Text drawn on top of `fill`: black or white, whichever has more WCAG
/// contrast.
///
/// Lightness alone is unreliable for saturated colours. A pure blue, for
/// example, has a mid lightness but needs white text to stay legible.
pub(crate) fn text_on(fill: Hsla) -> Hsla {
    let black = Hsla::from(rgb(0x00_00_00));
    let white = Hsla::from(rgb(0xFF_FF_FF));
    if contrast_ratio(fill, black) >= contrast_ratio(fill, white) {
        black
    } else {
        white
    }
}

/// Uses `preferred` when it can be read on `fill`, otherwise falls back to the
/// best of black and white.
///
/// Windows reports a text color for the highlight, and it is the right choice
/// for the accent fill whenever it passes WCAG AA. A very light accent (yellow,
/// for example) still needs dark text.
pub(crate) fn text_on_preferred(fill: Hsla, preferred: Hsla) -> Hsla {
    const MIN_CONTRAST: f32 = 4.5;
    if contrast_ratio(fill, preferred) >= MIN_CONTRAST {
        preferred
    } else {
        text_on(fill)
    }
}

/// WCAG contrast ratio between two opaque colors.
pub fn contrast_ratio(a: Hsla, b: Hsla) -> f32 {
    let a = relative_luminance(a);
    let b = relative_luminance(b);
    let (lighter, darker) = if a >= b { (a, b) } else { (b, a) };
    (lighter + 0.05) / (darker + 0.05)
}

/// Relative luminance as WCAG defines it.
fn relative_luminance(color: Hsla) -> f32 {
    let color = Rgba::from(color);
    0.2126 * linear_channel(color.r)
        + 0.7152 * linear_channel(color.g)
        + 0.0722 * linear_channel(color.b)
}

/// One sRGB channel in linear light, as WCAG defines relative luminance.
fn linear_channel(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gray(value: u32) -> Hsla {
        Hsla::from(rgb(value))
    }

    #[test]
    fn dark_ladder_has_a_separate_file_backing() {
        let canvas = dark_canvas();
        let surfaces = explorer_surfaces(canvas, true);
        assert!((surfaces.content.l - gray(0x19_19_19).l).abs() < 0.002);
        assert!((surfaces.chrome.l - gray(0x24_24_24).l).abs() < 0.002);
        assert!((surfaces.panel.l - gray(0x2B_2B_2B).l).abs() < 0.002);
        assert!((surfaces.control.l - gray(0x2D_2D_2D).l).abs() < 0.002);
        // Steps are widened past Explorer's own so bands stay distinguishable.
        assert_eq!(to_hex(surfaces.row_alt), "#1D1D1D");
        assert_eq!(to_hex(surfaces.row_hover), "#2E2E2E");
        assert_eq!(to_hex(surfaces.row_selected), "#323232");
        assert_eq!(to_hex(surfaces.control_hover), "#333333");
        assert_eq!(to_hex(surfaces.border), "#3A3A3A");
    }

    #[test]
    fn dark_fields_get_a_recessed_border() {
        let surfaces = explorer_surfaces(dark_canvas(), true);
        let field = field_border(surfaces.content, surfaces.border, true);
        assert_eq!(to_hex(field), "#101010");
        assert!(field.l < surfaces.panel.l);
        assert!(field.l < surfaces.border.l);
    }

    #[test]
    fn light_fields_keep_the_shared_border() {
        let surfaces = explorer_surfaces(gray(0xF3_F3_F3), false);
        assert_eq!(
            field_border(surfaces.content, surfaces.border, false),
            surfaces.border
        );
    }

    #[test]
    fn light_ladder_steps_darker_from_chrome() {
        let surfaces = explorer_surfaces(gray(0xF3_F3_F3), false);
        assert!((surfaces.content.l - 1.0).abs() < 0.002);
        assert!((surfaces.chrome.l - gray(0xF3_F3_F3).l).abs() < 0.002);
        assert!(surfaces.panel.l < surfaces.chrome.l);
        assert!(surfaces.control.l < surfaces.panel.l);
        assert!(surfaces.border.l < surfaces.control.l);
    }

    #[test]
    fn muted_text_stays_readable() {
        let window = gray(0x20_20_20);
        let muted = muted_text(gray(0xFF_FF_FF), window, 5.5);
        assert!(contrast_ratio(muted, window) >= 5.5);
        assert!(muted.l > 0.45);
    }

    #[test]
    fn delta_e2000_matches_reference_vectors() {
        let dark = gray(0x19_19_19);
        let gray_43 = gray(0x43_43_43);

        // Independent CIEDE2000 implementation.
        let value = delta_e2000(dark, gray_43);
        assert!((value - 13.4038).abs() < 0.05, "CIEDE2000: {value:.4}");

        assert!((delta_e2000(gray(0xFF_FF_FF), gray(0x00_00_00)) - 100.0).abs() < 0.01);
        assert_eq!(delta_e2000(dark, dark), 0.0);

        // Chromatic pairs, checked against the same independent implementation.
        let pink = Hsla::from(rgb(0xEA_00_5E));
        let yellow = Hsla::from(rgb(0xF2_B7_05));
        assert!((delta_e2000(pink, yellow) - 56.7987).abs() < 0.05);
    }

    #[test]
    fn oklab_is_normalized_and_stable() {
        let white = oklab(gray(0xFF_FF_FF));
        assert!((white[0] - 1.0).abs() < 1e-4);
        assert!(white[1].abs() < 1e-4);
        assert!(white[2].abs() < 1e-4);

        let black = oklab(gray(0x00_00_00));
        assert!(black[0].abs() < 1e-4);
        assert!(black[1].abs() < 1e-4);
        assert!(black[2].abs() < 1e-4);

        let value = oklab_distance(gray(0x19_19_19), gray(0x43_43_43));
        assert!((value - 16.9456).abs() < 0.05, "OKLab: {value:.4}");
    }

    #[test]
    fn hsl_chroma_and_hue_use_the_document_scale() {
        let mark = Hsla::from(rgb(0x00_B8_CC));
        assert!(hsl_chroma(mark) > 0.7);
        assert!((hue_deg(mark) - 185.88).abs() < 0.1);
        assert_eq!(hsl_chroma(gray(0x80_80_80)), 0.0);
        assert!((contrast_ratio(gray(0xFF_FF_FF), gray(0x00_00_00)) - 21.0).abs() < 0.01);
    }
}

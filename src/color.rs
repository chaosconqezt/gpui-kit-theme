//! Hex parsing and small HSLA helpers shared by the palette.

use gpui_kit::{Hsla, rgb, rgba};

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

/// Moves a color along its own lightness axis, keeping hue, saturation and alpha.
pub(crate) fn with_lightness(color: Hsla, delta: f32) -> Hsla {
    Hsla {
        l: (color.l + delta).clamp(0.0, 1.0),
        ..color
    }
}

/// Text drawn on top of `fill`: dark on light fills, light on dark ones.
pub(crate) fn text_on(fill: Hsla) -> Hsla {
    const DARK_TEXT_ABOVE: f32 = 0.55;
    if fill.l > DARK_TEXT_ABOVE {
        Hsla::from(rgb(0x00_00_00))
    } else {
        Hsla::from(rgb(0xFF_FF_FF))
    }
}

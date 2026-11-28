//! The platform look the family follows: one type base.
//!
//! The application does not invent a type scale. Windows reports the UI font it
//! draws its own body text with (`SPI_GETNONCLIENTMETRICS`), and every rem-based
//! token is derived from that single number, so text, spacing, controls and
//! icons zoom together.

use crate::tokens::TEXT_REMS;

/// Windows body text when the system reports nothing usable: 9 pt Segoe UI at
/// 96 DPI.
const FALLBACK_BODY_SIZE: f32 = 12.0;

/// The window `rem` base, as a multiple of the Windows body size.
const REM_PER_BODY_TEXT: f32 = 1.0 / TEXT_REMS;

/// Sane bounds for a rem base; a wildly scaled system setting must not break
/// the layout beyond repair.
const MIN_REM: f32 = 11.0;
const MAX_REM: f32 = 26.0;

/// What the interface needs to know about the platform it runs on.
#[derive(Clone, Debug)]
pub struct SystemLook {
    /// Family of the Windows UI font, when the system named an installed one.
    pub font_family: Option<String>,
    /// Window `rem` base in logical pixels.
    pub rem_size: f32,
}

/// Reads the platform look once per call.
pub fn look() -> SystemLook {
    platform::look()
}

/// Everything the current look contributes to a theme.
#[cfg(windows)]
mod platform {
    use windows::Win32::Graphics::Gdi::LOGFONTW;
    use windows::Win32::UI::HiDpi::GetDpiForSystem;
    use windows::Win32::UI::WindowsAndMessaging::{
        NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
        SystemParametersInfoW,
    };

    use super::{FALLBACK_BODY_SIZE, MAX_REM, MIN_REM, REM_PER_BODY_TEXT, SystemLook};

    /// What Windows reports, before it is turned into theme values.
    struct TextMetrics {
        /// Height of the UI font in logical pixels.
        body_size: f32,
        family: Option<String>,
    }

    pub(super) fn look() -> SystemLook {
        let metrics = text_metrics();
        let body_size = metrics
            .as_ref()
            .map(|metrics| metrics.body_size)
            .unwrap_or(FALLBACK_BODY_SIZE);
        let rem_size = (body_size * REM_PER_BODY_TEXT).clamp(MIN_REM, MAX_REM);
        SystemLook {
            font_family: metrics.and_then(|metrics| metrics.family),
            rem_size,
        }
    }

    /// Reads the Windows message font: its height and its family.
    ///
    /// `lfHeight` is the character height, negative for a requested height;
    /// `SystemParametersInfo` reports it scaled for the system DPI, so it is
    /// divided back to the logical pixels GPUI lays text out in.
    fn text_metrics() -> Option<TextMetrics> {
        let mut metrics = NONCLIENTMETRICSW {
            cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32,
            ..Default::default()
        };
        unsafe {
            SystemParametersInfoW(
                SPI_GETNONCLIENTMETRICS,
                metrics.cbSize,
                Some(&mut metrics as *mut _ as *mut std::ffi::c_void),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .ok()?;
        }
        let height = metrics.lfMessageFont.lfHeight.unsigned_abs() as f32;
        if height <= 0.0 {
            return None;
        }
        let scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
        let scale = if scale <= 0.0 { 1.0 } else { scale };
        Some(TextMetrics {
            body_size: height / scale,
            family: face_name(&metrics.lfMessageFont),
        })
    }

    /// Family from a `LOGFONTW`, which stores it as a fixed-size wide buffer.
    fn face_name(font: &LOGFONTW) -> Option<String> {
        let length = font
            .lfFaceName
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(font.lfFaceName.len());
        if length == 0 {
            return None;
        }
        let name = String::from_utf16_lossy(&font.lfFaceName[..length]);
        (!name.trim().is_empty()).then_some(name)
    }
}

/// Platforms without Windows settings keep the built-in look.
#[cfg(not(windows))]
mod platform {
    use super::{FALLBACK_BODY_SIZE, REM_PER_BODY_TEXT, SystemLook};

    pub(super) fn look() -> SystemLook {
        SystemLook {
            font_family: None,
            rem_size: FALLBACK_BODY_SIZE * REM_PER_BODY_TEXT,
        }
    }
}

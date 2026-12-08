//! Pure progress normalization, kept independent of the GUI runtime.

/// Saturate finite and infinite values to the track; unknown (NaN) is empty.
pub(crate) fn bounded_fraction(fraction: f32) -> f32 {
    if fraction.is_nan() {
        0.0
    } else {
        fraction.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::bounded_fraction;

    #[test]
    fn finite_fractions_are_saturated() {
        for (input, expected) in [
            (-2.0, 0.0),
            (0.0, 0.0),
            (0.45, 0.45),
            (1.0, 1.0),
            (8.0, 1.0),
        ] {
            assert_eq!(bounded_fraction(input), expected);
        }
    }

    #[test]
    fn nan_and_infinities_are_safe() {
        assert_eq!(bounded_fraction(f32::NAN), 0.0);
        assert_eq!(bounded_fraction(f32::NEG_INFINITY), 0.0);
        assert_eq!(bounded_fraction(f32::INFINITY), 1.0);
    }
}

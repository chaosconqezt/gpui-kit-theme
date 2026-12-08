//! GUI-independent choice of the family list-row fill.

/// A single alpha multiplier over the content backing for an inactive cursor.
pub const INACTIVE_CURSOR_OPACITY: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Fill {
    Content,
    Hover,
    Cursor { opacity: f32 },
}

/// A cursor wins over hover. Marking is deliberately not a fill input.
pub(crate) fn fill(cursor: bool, hover: bool, active: bool) -> Fill {
    if cursor {
        Fill::Cursor {
            opacity: if active { 1.0 } else { INACTIVE_CURSOR_OPACITY },
        }
    } else if hover {
        Fill::Hover
    } else {
        Fill::Content
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_uses_full_or_single_inactive_opacity() {
        assert_eq!(fill(true, false, true), Fill::Cursor { opacity: 1.0 });
        assert_eq!(
            fill(true, false, false),
            Fill::Cursor {
                opacity: INACTIVE_CURSOR_OPACITY,
            }
        );
        assert_eq!(INACTIVE_CURSOR_OPACITY, 0.35);
    }

    #[test]
    fn cursor_has_priority_over_hover_in_both_panes() {
        for active in [false, true] {
            assert_eq!(fill(true, true, active), fill(true, false, active));
        }
    }

    #[test]
    fn pane_activation_does_not_change_non_cursor_rows() {
        for (hover, expected) in [(false, Fill::Content), (true, Fill::Hover)] {
            assert_eq!(fill(false, hover, false), expected);
            assert_eq!(fill(false, hover, true), expected);
        }
    }
}

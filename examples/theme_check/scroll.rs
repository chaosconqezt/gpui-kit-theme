//! Small, toolkit-independent rule for nested wheel routing.

/// Whether a wheel actually moved a vertical list. GPUI's offsets go from
/// zero at the top to `-max` at the bottom; a raw event may temporarily put
/// them beyond either end until layout clamps them. Compare visible positions,
/// not raw deltas, so an overshooting gesture belongs to the list but the next
/// gesture at the end can bubble out to its parent.
pub(crate) fn nested_list_moved(before: f32, after: f32, max: f32) -> bool {
    if max > 0.0 {
        before.clamp(-max, 0.0) != after.clamp(-max, 0.0)
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::nested_list_moved;

    #[test]
    fn a_gesture_that_moves_the_list_is_contained_even_if_it_overshoots() {
        assert!(nested_list_moved(0.0, -500.0, 100.0));
        assert!(nested_list_moved(-99.0, -500.0, 100.0));
        assert!(nested_list_moved(-100.0, 500.0, 100.0));
        assert!(nested_list_moved(-1.0, 500.0, 100.0));
    }

    #[test]
    fn the_parent_can_take_the_next_gesture_at_an_end() {
        assert!(!nested_list_moved(0.0, 1.0, 100.0));
        assert!(!nested_list_moved(-100.0, -101.0, 100.0));
        assert!(nested_list_moved(0.0, -1.0, 100.0));
        assert!(nested_list_moved(-100.0, -99.0, 100.0));
    }

    #[test]
    fn fitted_list_zero_movement_and_unclamped_offsets_do_not_trap_the_wheel() {
        assert!(!nested_list_moved(0.0, -1.0, 0.0));
        assert!(!nested_list_moved(-1.0, -1.0, 100.0));
        assert!(!nested_list_moved(5.0, 4.0, 100.0));
        assert!(!nested_list_moved(-105.0, -104.0, 100.0));
        assert!(nested_list_moved(5.0, -1.0, 100.0));
        assert!(nested_list_moved(-105.0, -99.0, 100.0));
    }
}

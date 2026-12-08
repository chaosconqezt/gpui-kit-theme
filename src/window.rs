//! Calculation of a child window's initial placement; opening remains caller-owned.

use gpui_kit::{Bounds, DisplayId, Pixels, Size, point, px, size};

use crate::window_geometry::{self, Extent, Limits, Rect};

/// Initial child-window geometry and display to pass to `WindowOptions`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChildWindowPlacement {
    /// Centered bounds in the same screen coordinate system as the parent.
    pub bounds: Bounds<Pixels>,
    /// Requested minimum, reduced when needed so it does not exceed `bounds`.
    pub min_size: Size<Pixels>,
    /// The parent's supplied display identity, without guessing from coordinates.
    pub display_id: Option<DisplayId>,
}

/// Calculates a centered child inside the supplied parent bounds.
///
/// `min_size` and `max_size` govern the *initial* size; `inset` is desired on
/// each side. A small parent takes priority over the requested minimum, and
/// the returned platform minimum is reduced accordingly. When the parent or
/// limits are invalid, returns `None` so the application can choose a platform
/// fallback. No window is opened and no display or work area is queried.
///
/// Pass parent and child bounds in the coordinate system expected by the
/// platform's `WindowOptions`; actual placement, DPI scaling, display changes
/// and minimum window sizes remain subject to the window manager.
pub fn child_placement(
    parent: Bounds<Pixels>,
    display_id: Option<DisplayId>,
    min_size: Size<Pixels>,
    max_size: Size<Pixels>,
    inset: Pixels,
) -> Option<ChildWindowPlacement> {
    let placement = window_geometry::child(
        Rect {
            x: f32::from(parent.origin.x),
            y: f32::from(parent.origin.y),
            width: f32::from(parent.size.width),
            height: f32::from(parent.size.height),
        },
        display_id,
        Limits {
            min: Extent {
                width: f32::from(min_size.width),
                height: f32::from(min_size.height),
            },
            max: Extent {
                width: f32::from(max_size.width),
                height: f32::from(max_size.height),
            },
            inset: f32::from(inset),
        },
    )?;
    Some(ChildWindowPlacement {
        bounds: Bounds::new(
            point(px(placement.bounds.x), px(placement.bounds.y)),
            size(px(placement.bounds.width), px(placement.bounds.height)),
        ),
        min_size: size(px(placement.min_size.width), px(placement.min_size.height)),
        display_id: placement.display,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpui_bridge_preserves_small_bounds_and_display() {
        let parent = Bounds::new(point(px(-900.), px(40.)), size(px(320.), px(220.)));
        let display = DisplayId::new(42);
        let placement = child_placement(
            parent,
            Some(display),
            size(px(560.), px(360.)),
            size(px(960.), px(680.)),
            px(32.),
        )
        .unwrap();
        assert_eq!(placement.bounds, parent);
        assert_eq!(placement.min_size, size(px(320.), px(220.)));
        assert_eq!(placement.display_id, Some(display));
    }

    #[test]
    fn gpui_bridge_refuses_an_empty_parent() {
        let parent = Bounds::new(point(px(0.), px(0.)), size(px(0.), px(220.)));
        assert!(
            child_placement(
                parent,
                None,
                size(px(560.), px(360.)),
                size(px(960.), px(680.)),
                px(32.),
            )
            .is_none()
        );
    }
}

//! Pure child-window placement in one coordinate system; no GUI runtime.

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Extent {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Limits {
    pub min: Extent,
    pub max: Extent,
    /// Desired inset on each edge, reduced when the minimum needs the space.
    pub inset: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placement<Display> {
    pub bounds: Rect,
    /// Never exceeds the initially calculated bounds, even for a small parent.
    pub min_size: Extent,
    pub display: Option<Display>,
}

/// Center a child inside its parent, preserving the supplied display identity.
///
/// `None` means the bounds or constraints are invalid; the caller can choose a
/// platform fallback. The display is carried through, not guessed from x/y.
pub(crate) fn child<Display>(
    parent: Rect,
    display: Option<Display>,
    limits: Limits,
) -> Option<Placement<Display>> {
    let values = [
        parent.x,
        parent.y,
        parent.width,
        parent.height,
        limits.min.width,
        limits.min.height,
        limits.max.width,
        limits.max.height,
        limits.inset,
    ];
    if !values.into_iter().all(f32::is_finite)
        || parent.width <= 0.0
        || parent.height <= 0.0
        || limits.min.width <= 0.0
        || limits.min.height <= 0.0
        || limits.max.width < limits.min.width
        || limits.max.height < limits.min.height
        || limits.inset < 0.0
        || !(2.0 * limits.inset).is_finite()
        || !(parent.x + parent.width).is_finite()
        || !(parent.y + parent.height).is_finite()
    {
        return None;
    }
    let width = (parent.width - 2.0 * limits.inset)
        .clamp(limits.min.width, limits.max.width)
        .min(parent.width);
    let height = (parent.height - 2.0 * limits.inset)
        .clamp(limits.min.height, limits.max.height)
        .min(parent.height);
    let x = parent.x + (parent.width - width) / 2.0;
    let y = parent.y + (parent.height - height) / 2.0;
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    Some(Placement {
        bounds: Rect {
            x,
            y,
            width,
            height,
        },
        min_size: Extent {
            width: limits.min.width.min(width),
            height: limits.min.height.min(height),
        },
        display,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits() -> Limits {
        Limits {
            min: Extent {
                width: 560.0,
                height: 360.0,
            },
            max: Extent {
                width: 960.0,
                height: 680.0,
            },
            inset: 32.0,
        }
    }

    #[test]
    fn usual_parent_keeps_existing_size_and_centers() {
        let parent = Rect {
            x: 100.0,
            y: 50.0,
            width: 1280.0,
            height: 820.0,
        };
        let result = child(parent, Some(1_u32), limits()).unwrap();
        assert_eq!(
            result.bounds,
            Rect {
                x: 260.0,
                y: 120.0,
                width: 960.0,
                height: 680.0
            }
        );
        assert_eq!(result.min_size, limits().min);
        assert_eq!(result.display, Some(1));
    }

    #[test]
    fn inset_yields_to_minimum_then_parent() {
        let medium = Rect {
            x: 10.0,
            y: 20.0,
            width: 600.0,
            height: 400.0,
        };
        let result = child(medium, None::<u32>, limits()).unwrap();
        assert_eq!(
            result.bounds,
            Rect {
                x: 30.0,
                y: 40.0,
                width: 560.0,
                height: 360.0
            }
        );
        assert_eq!(result.min_size, limits().min);

        let small = Rect {
            x: 10.0,
            y: 20.0,
            width: 320.0,
            height: 220.0,
        };
        let result = child(small, None::<u32>, limits()).unwrap();
        assert_eq!(result.bounds, small);
        assert_eq!(
            result.min_size,
            Extent {
                width: 320.0,
                height: 220.0
            }
        );
    }

    #[test]
    fn second_monitor_origin_and_identity_are_preserved() {
        let parent = Rect {
            x: -1800.0,
            y: 140.0,
            width: 1200.0,
            height: 900.0,
        };
        let result = child(parent, Some(42_u32), limits()).unwrap();
        assert_eq!(result.display, Some(42));
        assert_eq!(
            result.bounds,
            Rect {
                x: -1680.0,
                y: 250.0,
                width: 960.0,
                height: 680.0
            }
        );
        assert!(result.bounds.x >= parent.x);
        assert!(result.bounds.x + result.bounds.width <= parent.x + parent.width);
    }

    #[test]
    fn clamps_each_axis_independently() {
        let parent = Rect {
            x: 0.0,
            y: 0.0,
            width: 300.0,
            height: 1100.0,
        };
        let result = child(parent, Some(2_u32), limits()).unwrap();
        assert_eq!(
            result.bounds,
            Rect {
                x: 0.0,
                y: 210.0,
                width: 300.0,
                height: 680.0
            }
        );
        assert_eq!(
            result.min_size,
            Extent {
                width: 300.0,
                height: 360.0
            }
        );
    }

    #[test]
    fn invalid_parent_or_limits_return_none_instead_of_panicking() {
        let valid = Rect {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        };
        for invalid in [
            Rect {
                width: 0.0,
                ..valid
            },
            Rect {
                height: -1.0,
                ..valid
            },
            Rect {
                x: f32::NAN,
                ..valid
            },
            Rect {
                width: f32::INFINITY,
                ..valid
            },
            Rect {
                x: f32::MAX,
                width: f32::MAX,
                ..valid
            },
        ] {
            assert!(child(invalid, None::<u32>, limits()).is_none());
        }
        let invalid_limits = [
            Limits {
                inset: -1.0,
                ..limits()
            },
            Limits {
                inset: f32::NAN,
                ..limits()
            },
            Limits {
                inset: f32::MAX,
                ..limits()
            },
            Limits {
                max: Extent {
                    width: 100.0,
                    height: 680.0,
                },
                ..limits()
            },
            Limits {
                min: Extent {
                    width: 0.0,
                    height: 360.0,
                },
                ..limits()
            },
        ];
        for invalid in invalid_limits {
            assert!(child(valid, Some(2_u32), invalid).is_none());
        }
    }

    #[test]
    fn calculations_are_bounded_for_a_range_of_parent_sizes() {
        for width in [1.0, 120.0, 560.0, 600.0, 960.0, 1920.0] {
            for height in [1.0, 100.0, 360.0, 400.0, 680.0, 1080.0] {
                let parent = Rect {
                    x: -1350.0,
                    y: -200.0,
                    width,
                    height,
                };
                let placement = child(parent, Some(5_u32), limits()).unwrap();
                let b = placement.bounds;
                assert!(b.width > 0.0 && b.width <= parent.width);
                assert!(b.height > 0.0 && b.height <= parent.height);
                assert!(b.x >= parent.x && b.x + b.width <= parent.x + parent.width);
                assert!(b.y >= parent.y && b.y + b.height <= parent.y + parent.height);
                assert!(placement.min_size.width <= b.width);
                assert!(placement.min_size.height <= b.height);
                assert_eq!(placement.display, Some(5));
            }
        }
    }
}

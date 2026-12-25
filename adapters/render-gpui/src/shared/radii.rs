//! Rounded corners: their radii and the contours they give a box.

use super::{
    continuous_corner,
    corner_shape::{self, Curve},
    style_values::Rect,
};
use gpui::{Bounds, Corners, Edges, Pixels, Point, point, px, size};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct EllipticalRadius {
    pub(super) horizontal: f32,
    pub(super) vertical: f32,
    /// The curve of the corner; `None` is the round one. The extents of a continuous corner are
    /// longer than its radii ([`continuous_corner::plain`]).
    pub(super) curve: Option<Curve>,
    /// How far a concave curve's anchor lies outside the box's corner, across the
    /// vertical and the horizontal side: the inner edge of a border keeps the outer anchor.
    pub(super) beyond: (f32, f32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct EllipticalRadii {
    pub(super) top_left: EllipticalRadius,
    pub(super) top_right: EllipticalRadius,
    pub(super) bottom_right: EllipticalRadius,
    pub(super) bottom_left: EllipticalRadius,
}

impl EllipticalRadii {
    /// The corners from the top left one on, clockwise.
    pub(super) fn all(self) -> [EllipticalRadius; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }

    /// The horizontal radii from the top left corner on, clockwise.
    pub(super) fn across(self) -> [f32; 4] {
        self.all()
            .map(|corner| continuous_corner::plain(corner).horizontal)
    }
}

/// The radii as they fit into a box of this size.
pub(super) fn scale_radii(mut radii: EllipticalRadii, width: f32, height: f32) -> EllipticalRadii {
    if width <= 0.0 || height <= 0.0 {
        return EllipticalRadii::default();
    }
    for corner in [
        &mut radii.top_left,
        &mut radii.top_right,
        &mut radii.bottom_right,
        &mut radii.bottom_left,
    ] {
        *corner = continuous_corner::plain(*corner);
    }
    // Two radii of `calc(infinity * 1px)`, which Chrome clamps to the largest `f32`, only add
    // up in `f64`.
    let mut scale = 1.0f64;
    for (one, other, available) in [
        (radii.top_left.horizontal, radii.top_right.horizontal, width),
        (
            radii.bottom_left.horizontal,
            radii.bottom_right.horizontal,
            width,
        ),
        (radii.top_left.vertical, radii.bottom_left.vertical, height),
        (
            radii.top_right.vertical,
            radii.bottom_right.vertical,
            height,
        ),
    ] {
        let (sum, available) = (f64::from(one) + f64::from(other), f64::from(available));
        if sum > available && sum > 0.0 {
            scale = scale.min(available / sum);
        }
    }
    for corner in [
        &mut radii.top_left,
        &mut radii.top_right,
        &mut radii.bottom_right,
        &mut radii.bottom_left,
    ] {
        corner.horizontal = (f64::from(corner.horizontal) * scale) as f32;
        corner.vertical = (f64::from(corner.vertical) * scale) as f32;
    }
    continuous_corner::fit(radii, width, height)
}

fn radius_value(
    values: &BTreeMap<String, crate::RValue>,
    name: &str,
    width: f32,
    height: f32,
) -> Option<EllipticalRadius> {
    let against = |side: f32| match values.get(name)? {
        crate::RValue::Length(crate::LengthValue::Px(radius)) => Some(*radius),
        crate::RValue::Length(crate::LengthValue::Fraction(part)) => Some(part * side),
        crate::RValue::Calculation(calculation) => calculation.against(side),
        _ => None,
    };
    Some(EllipticalRadius {
        horizontal: against(width)?.max(0.0),
        vertical: against(height)?.max(0.0),
        curve: None,
        beyond: (0.0, 0.0),
    })
}

/// CSS caps corner radii by scaling every radius when adjacent sums overflow the box;
/// expanded models may carry the unclamped pill value (INT_MAX px), which GPU rasterization
/// cannot represent.
pub(crate) fn elliptical_radii(
    values: &BTreeMap<String, crate::RValue>,
    rect: Bounds<Pixels>,
) -> EllipticalRadii {
    let width = f32::from(rect.size.width);
    let height = f32::from(rect.size.height);
    // What a percentage is of.
    let (across, down) = match values.get("cornerRadiusBasis") {
        Some(crate::RValue::Keyword(basis)) if basis == "short-side" => {
            (width.min(height), width.min(height))
        }
        _ => (width, height),
    };
    let uniform = radius_value(values, "borderRadius", across, down).unwrap_or_default();
    let corner = |name: &str, vertical: &str, shape: &str| {
        let round = radius_value(values, name, across, down).unwrap_or(uniform);
        let vertical = radius_value(values, vertical, across, down).unwrap_or(round);
        EllipticalRadius {
            curve: corner_shape::curve(values, shape),
            vertical: vertical.vertical,
            ..round
        }
    };
    scale_radii(
        EllipticalRadii {
            top_left: corner(
                "borderTopLeftRadius",
                "borderTopLeftRadiusY",
                "cornerTopLeftShape",
            ),
            top_right: corner(
                "borderTopRightRadius",
                "borderTopRightRadiusY",
                "cornerTopRightShape",
            ),
            bottom_right: corner(
                "borderBottomRightRadius",
                "borderBottomRightRadiusY",
                "cornerBottomRightShape",
            ),
            bottom_left: corner(
                "borderBottomLeftRadius",
                "borderBottomLeftRadiusY",
                "cornerBottomLeftShape",
            ),
        },
        width,
        height,
    )
}

/// The radii as GPUI's rounded rectangles take them: circles of at most half the shorter
/// side. `None` for other corners, which are drawn as paths.
pub(super) fn circular_radii(rect: Rect, radii: EllipticalRadii) -> Option<Corners<Pixels>> {
    let most = f32::from(rect.size.width.min(rect.size.height)) / 2. + 1e-3;
    let corners = [
        radii.top_left,
        radii.top_right,
        radii.bottom_right,
        radii.bottom_left,
    ];
    if corners.iter().all(|radius| {
        radius.horizontal == radius.vertical
            && radius.horizontal <= most
            && corner_shape::round(*radius)
    }) {
        Some(Corners {
            top_left: px(radii.top_left.horizontal),
            top_right: px(radii.top_right.horizontal),
            bottom_right: px(radii.bottom_right.horizontal),
            bottom_left: px(radii.bottom_left.horizontal),
        })
    } else {
        None
    }
}

pub(super) fn contour_point(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

fn rounded_rectangle_contour(
    builder: &mut crate::pen::PathBuilder,
    rect: Bounds<Pixels>,
    radii: EllipticalRadii,
) {
    let points = contour_points(rect, radii);
    if let Some((first, rest)) = points.split_first() {
        builder.move_to(*first);
        for &point in rest {
            builder.line_to(point);
        }
    }
    builder.close();
}

/// The closed outline of a box with shaped corners, as points.
pub(super) fn contour_points(rect: Bounds<Pixels>, radii: EllipticalRadii) -> Vec<Point<Pixels>> {
    let mut builder = Vec::new();
    let builder = &mut builder;
    let left = f32::from(rect.origin.x);
    let top = f32::from(rect.origin.y);
    let right = left + f32::from(rect.size.width);
    let bottom = top + f32::from(rect.size.height);
    fn corner_arc(
        builder: &mut Vec<Point<Pixels>>,
        center: Point<Pixels>,
        radius: EllipticalRadius,
        start_degrees: f32,
        end_degrees: f32,
        end: Point<Pixels>,
    ) {
        if radius.horizontal <= 0.0 || radius.vertical <= 0.0 {
            builder.push(end);
            return;
        }
        let steps = 32;
        for step in 1..steps {
            let angle = (start_degrees
                + (end_degrees - start_degrees) * step as f32 / steps as f32)
                .to_radians();
            let (x, y) = corner_shape::offset(angle, radius);
            builder.push(point(center.x + px(x), center.y + px(y)));
        }
        builder.push(end);
    }

    builder.push(contour_point(left + radii.top_left.horizontal, top));
    builder.push(contour_point(right - radii.top_right.horizontal, top));
    corner_arc(
        builder,
        contour_point(
            right - radii.top_right.horizontal,
            top + radii.top_right.vertical,
        ),
        radii.top_right,
        -90.0,
        0.0,
        contour_point(right, top + radii.top_right.vertical),
    );
    builder.push(contour_point(right, bottom - radii.bottom_right.vertical));
    corner_arc(
        builder,
        contour_point(
            right - radii.bottom_right.horizontal,
            bottom - radii.bottom_right.vertical,
        ),
        radii.bottom_right,
        0.0,
        90.0,
        contour_point(right - radii.bottom_right.horizontal, bottom),
    );
    builder.push(contour_point(left + radii.bottom_left.horizontal, bottom));
    corner_arc(
        builder,
        contour_point(
            left + radii.bottom_left.horizontal,
            bottom - radii.bottom_left.vertical,
        ),
        radii.bottom_left,
        90.0,
        180.0,
        contour_point(left, bottom - radii.bottom_left.vertical),
    );
    builder.push(contour_point(left, top + radii.top_left.vertical));
    corner_arc(
        builder,
        contour_point(
            left + radii.top_left.horizontal,
            top + radii.top_left.vertical,
        ),
        radii.top_left,
        180.0,
        270.0,
        contour_point(left + radii.top_left.horizontal, top),
    );
    std::mem::take(builder)
}

pub(super) fn warp_contour(rect: Bounds<Pixels>, radii: EllipticalRadii) -> Vec<(f64, f64)> {
    crate::transform::points(&contour_points(rect, radii))
}

pub(super) fn rounded_rectangle_path(
    rect: Bounds<Pixels>,
    radii: EllipticalRadii,
) -> Option<crate::pen::Path> {
    if let Some(path) = crate::transform::polygons(&[warp_contour(rect, radii)]) {
        return path;
    }
    let mut builder = crate::pen::PathBuilder::fill();
    rounded_rectangle_contour(&mut builder, rect, radii);
    builder.build()
}

fn inset_border_radii(
    radii: EllipticalRadii,
    widths: Edges<Pixels>,
    inner_width: f32,
    inner_height: f32,
) -> EllipticalRadii {
    let left = f32::from(widths.left);
    let right = f32::from(widths.right);
    let top = f32::from(widths.top);
    let bottom = f32::from(widths.bottom);
    let inset = corner_shape::inset;
    scale_radii(
        EllipticalRadii {
            top_left: inset(radii.top_left, left, top),
            top_right: inset(radii.top_right, right, top),
            bottom_right: inset(radii.bottom_right, right, bottom),
            bottom_left: inset(radii.bottom_left, left, bottom),
        },
        inner_width,
        inner_height,
    )
}

pub(super) fn rounded_border_path(
    rect: Bounds<Pixels>,
    radii: EllipticalRadii,
    widths: Edges<Pixels>,
) -> Option<crate::pen::Path> {
    let left_width = f32::from(widths.left);
    let top_width = f32::from(widths.top);
    let right_width = f32::from(widths.right);
    let bottom_width = f32::from(widths.bottom);
    let inner_width = (f32::from(rect.size.width) - left_width - right_width).max(0.0);
    let inner_height = (f32::from(rect.size.height) - top_width - bottom_width).max(0.0);
    let inner = Bounds {
        origin: point(rect.origin.x + widths.left, rect.origin.y + widths.top),
        size: size(px(inner_width), px(inner_height)),
    };
    let inner_radii = inset_border_radii(radii, widths, inner_width, inner_height);
    if let Some(path) =
        crate::transform::polygons(&[warp_contour(rect, radii), warp_contour(inner, inner_radii)])
    {
        return path;
    }
    let mut builder = crate::pen::PathBuilder::fill();
    rounded_rectangle_contour(&mut builder, rect, radii);
    rounded_rectangle_contour(&mut builder, inner, inner_radii);
    builder.build()
}

pub(super) fn inset(
    rect: Rect,
    radii: EllipticalRadii,
    widths: Edges<Pixels>,
) -> (Rect, EllipticalRadii) {
    let inner = rect.extend(widths.map(|w| -*w));
    (
        inner,
        inset_border_radii(
            radii,
            widths,
            inner.size.width.into(),
            inner.size.height.into(),
        ),
    )
}

/// The rectangle with its edges on the nearest device pixels.
pub(super) fn snap(rect: Rect, device: f32) -> Rect {
    let edge = |at: Pixels| px((f32::from(at) * device).round() / device);
    Bounds::from_corners(
        contour_point(f32::from(edge(rect.left())), f32::from(edge(rect.top()))),
        contour_point(
            f32::from(edge(rect.right())),
            f32::from(edge(rect.bottom())),
        ),
    )
}

/// How far the corners reach from the left, top, right and bottom side of the box.
pub(crate) fn corner_reach(radii: EllipticalRadii) -> [f32; 4] {
    let across = |corner: EllipticalRadius| corner.horizontal + corner.beyond.0.max(0.0);
    let down = |corner: EllipticalRadius| corner.vertical + corner.beyond.1.max(0.0);
    [
        across(radii.top_left).max(across(radii.bottom_left)),
        down(radii.top_left).max(down(radii.top_right)),
        across(radii.top_right).max(across(radii.bottom_right)),
        down(radii.bottom_left).max(down(radii.bottom_right)),
    ]
}

pub(super) fn corner_inset(radius: EllipticalRadius, distance: f32) -> f32 {
    corner_shape::inset_at(radius, distance)
}

#[cfg(test)]
mod tests {
    use super::{
        EllipticalRadii, EllipticalRadius, circular_radii, elliptical_radii, inset_border_radii,
    };
    use crate::shared::tests::{rect, values_with_radius};
    use gpui::{Edges, px};

    #[test]
    fn percentage_radius_uses_border_box_width_and_height_by_axis() {
        let radii = elliptical_radii(
            &values_with_radius(crate::LengthValue::Fraction(0.05)),
            rect(300.0, 320.0),
        );
        assert_eq!(
            radii.top_left,
            EllipticalRadius {
                horizontal: 15.0,
                vertical: 16.0,
                curve: None,
                beyond: (0.0, 0.0),
            }
        );
        assert_eq!(circular_radii(rect(400., 300.), radii), None);
    }

    #[test]
    fn a_calculated_radius_counts_from_the_side_it_lies_on() {
        let env = crate::test_support::env();
        let read = |kind: &str| {
            let part = serde_json::json!({"kind": "dimension", "value": 10, "unit": "percent"});
            let fixed = serde_json::json!({"kind": "dimension", "value": 20, "unit": "px"});
            let value = serde_json::json!({"kind": "lengthExpression", "expression": {
                "kind": kind, "values": [part, fixed]}});
            crate::calculation::read(&value, &env, 16.0).expect("a value")
        };
        let mut values = std::collections::BTreeMap::from([
            ("borderRadius".to_owned(), read("min")),
            ("borderTopLeftRadiusY".to_owned(), read("max")),
        ]);
        let both = |radius: EllipticalRadius| (radius.horizontal, radius.vertical);
        let radii = elliptical_radii(&values, rect(300.0, 100.0));
        assert_eq!(both(radii.top_left), (20.0, 20.0));
        assert_eq!(both(radii.bottom_right), (20.0, 10.0));
        values.insert(
            "cornerRadiusBasis".to_owned(),
            crate::RValue::Keyword("short-side".to_owned()),
        );
        let radii = elliptical_radii(&values, rect(300.0, 100.0));
        assert_eq!(both(radii.bottom_right), (10.0, 10.0));
    }

    #[test]
    fn overflowing_radii_scale_all_corners_uniformly() {
        let radii = elliptical_radii(
            &values_with_radius(crate::LengthValue::Px(200.0)),
            rect(300.0, 320.0),
        );
        for corner in [
            radii.top_left,
            radii.top_right,
            radii.bottom_right,
            radii.bottom_left,
        ] {
            assert_eq!(
                corner,
                EllipticalRadius {
                    horizontal: 150.0,
                    vertical: 150.0,
                    curve: None,
                    beyond: (0.0, 0.0),
                }
            );
        }
    }

    #[test]
    fn endless_radii_make_a_circle() {
        // What Chrome computes for `calc(infinity * 1px)`.
        let radii = elliptical_radii(
            &values_with_radius(crate::LengthValue::Px(3.402_82e38)),
            rect(40.0, 40.0),
        );
        let corners = circular_radii(rect(40.0, 40.0), radii).expect("round corners");
        assert_eq!(corners.top_left, px(20.0));
        assert_eq!(corners.bottom_right, px(20.0));
    }

    #[test]
    fn border_inner_radii_are_inset_by_edge_widths() {
        let outer = EllipticalRadii {
            top_left: EllipticalRadius {
                horizontal: 15.0,
                vertical: 16.0,
                curve: None,
                beyond: (0.0, 0.0),
            },
            top_right: EllipticalRadius {
                horizontal: 15.0,
                vertical: 16.0,
                curve: None,
                beyond: (0.0, 0.0),
            },
            bottom_right: EllipticalRadius {
                horizontal: 15.0,
                vertical: 16.0,
                curve: None,
                beyond: (0.0, 0.0),
            },
            bottom_left: EllipticalRadius {
                horizontal: 15.0,
                vertical: 16.0,
                curve: None,
                beyond: (0.0, 0.0),
            },
        };
        let inner = inset_border_radii(outer, Edges::all(px(8.0)), 284.0, 304.0);
        assert_eq!(
            inner.top_left,
            EllipticalRadius {
                horizontal: 7.0,
                vertical: 8.0,
                curve: None,
                beyond: (0.0, 0.0),
            }
        );
    }
}

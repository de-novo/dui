//! The strokes, colors and corners of the four border sides.

use super::{
    corner_shape, line_style,
    radii::{EllipticalRadii, contour_point, scale_radii},
    style_values::{Rect, Values, color_value, keyword, length_px_value},
};
use gpui::{Edges, Pixels, Point, px};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stroke<'a> {
    pub(super) width: Pixels,
    pub(super) style: &'a str,
    pub(super) color: u32,
}

fn stroke_color(values: &Values, name: &str) -> u32 {
    color_value(values, name)
        .or_else(|| color_value(values, "color"))
        .unwrap_or(0x000000ff)
}

/// The used width of an outline: `medium` without a width of its own, and whole pixels from
/// one pixel on, as border widths are (CSS UI 4 §3.2, CSS Backgrounds 3 §3.3). `scale` is
/// the painted size of one CSS px.
pub(super) fn outline_width(values: &Values, scale: f32) -> f32 {
    let width = match values.get("outlineWidth") {
        Some(crate::RValue::Keyword(name)) if name == "thin" => 1.,
        Some(crate::RValue::Keyword(name)) if name == "thick" => 5.,
        Some(value) => crate::px_length_value(value).map_or(3., |width| width / scale),
        None => 3.,
    };
    let width = if width > 0. && width.is_finite() {
        width.floor().max(1.)
    } else {
        0.
    };
    width * scale
}

/// The color a border side declares, or `None` for `currentcolor`.
fn border_color(values: &Values, side: &str) -> Option<u32> {
    let property = if values.contains_key(side) {
        side
    } else {
        "borderColor"
    };
    color_value(values, property)
}

pub(super) fn border_sides(values: &Values, widths: Edges<Pixels>) -> [Stroke<'_>; 4] {
    let side = |style, color, width| {
        let style = keyword(values, style)
            .or_else(|| keyword(values, "borderStyle"))
            .unwrap_or("none");
        Stroke {
            width: if line_style::draws(style) {
                width
            } else {
                px(0.)
            },
            style,
            color: match (style, border_color(values, color)) {
                (_, Some(color)) => color,
                // Browsers draw the three-dimensional borders of a box without a border
                // color of its own in a light gray instead of `currentcolor`.
                ("inset" | "outset" | "groove" | "ridge", None) => 0xeeeeeeff,
                (_, None) => color_value(values, "color").unwrap_or(0x000000ff),
            },
        }
    };
    [
        side("borderTopStyle", "borderTopColor", widths.top),
        side("borderRightStyle", "borderRightColor", widths.right),
        side("borderBottomStyle", "borderBottomColor", widths.bottom),
        side("borderLeftStyle", "borderLeftColor", widths.left),
    ]
}

pub(super) fn outline(
    values: &Values,
    rect: Rect,
    radii: EllipticalRadii,
    scale: f32,
) -> Option<(Rect, EllipticalRadii, Stroke<'_>)> {
    let style = keyword(values, "outlineStyle")?;
    if !line_style::draws(style) {
        return None;
    }
    let width = outline_width(values, scale);
    if width <= 0. {
        return None;
    }
    // Chrome drops the part of the offset below a whole pixel.
    let offset = length_px_value(values, "outlineOffset").unwrap_or(0.);
    let expansion = width + (offset / scale).trunc() * scale;
    let outer = rect.dilate(px(expansion));
    if outer.is_empty() {
        return None;
    }
    let mut radii = radii;
    for r in [
        &mut radii.top_left,
        &mut radii.top_right,
        &mut radii.bottom_right,
        &mut radii.bottom_left,
    ] {
        *r = corner_shape::grown(*r, expansion);
    }
    Some((
        outer,
        scale_radii(radii, outer.size.width.into(), outer.size.height.into()),
        Stroke {
            style,
            width: px(width),
            color: stroke_color(values, "outlineColor"),
        },
    ))
}

// Split each rounded corner at its diagonal. Matching outer and inner contours
// give adjoining colors a common seam even when the side widths differ.
pub(super) fn side_points(rect: Rect, radii: EllipticalRadii, side: usize) -> Vec<Point<Pixels>> {
    let mut points = corner_points(rect, radii, side, 0);
    points.extend(corner_points(rect, radii, side, 1));
    points
}

/// The half of the corner before (`end` 0) or after (`end` 1) a side that belongs to it.
/// A square corner is one point.
pub(super) fn corner_points(
    rect: Rect,
    radii: EllipticalRadii,
    side: usize,
    end: usize,
) -> Vec<Point<Pixels>> {
    let corners = [
        (rect.origin, radii.top_left, 1., 1.),
        (rect.top_right(), radii.top_right, -1., 1.),
        (rect.bottom_right(), radii.bottom_right, -1., -1.),
        (rect.bottom_left(), radii.bottom_left, 1., -1.),
    ];
    let (corner, r, sx, sy) = corners[(side + end) % 4];
    if r.horizontal <= 0. || r.vertical <= 0. {
        return vec![corner];
    }
    let mut points: Vec<Point<Pixels>> = (0..=CORNER_STEPS)
        .map(|i| {
            let part = i as f32 / CORNER_STEPS as f32;
            let a = (225. + side as f32 * 90. + (end as f32 + part) * 45.).to_radians();
            let (x, y) = corner_shape::offset(a, r);
            corner + contour_point(sx * r.horizontal + x, sy * r.vertical + y)
        })
        .collect();
    // A curve anchored inside the box (an outline's) meets its side in a straight step.
    if r.beyond.0 < 0. || r.beyond.1 < 0. {
        let on_side = |mut p: Point<Pixels>| {
            if side.is_multiple_of(2) {
                p.y = corner.y;
            } else {
                p.x = corner.x;
            }
            p
        };
        if end == 0 {
            points.extend(points.last().copied().map(on_side));
        } else if let Some(&first) = points.first() {
            points.insert(0, on_side(first));
        }
    }
    points
}

/// The steps of half a corner: as fine as `contour_points`, so a line and its background
/// have the same edge.
const CORNER_STEPS: usize = 16;

#[cfg(test)]
mod tests {
    use super::{Stroke, border_sides, outline};
    use crate::{
        LengthValue::Px,
        RValue::{Color, Keyword, Length},
        shared::{
            radii::elliptical_radii,
            style_values::Values,
            tests::{rect, values_with_radius},
        },
    };
    use gpui::{Edges, px};

    #[test]
    fn every_border_visibility_combination_is_independent() {
        let widths = Edges {
            top: px(1.),
            right: px(2.),
            bottom: px(3.),
            left: px(4.),
        };
        for mask in 0..16 {
            let mut values = Values::new();
            for (i, name) in ["Top", "Right", "Bottom", "Left"].iter().enumerate() {
                let style = if mask & (1 << i) == 0 {
                    ["hidden", "none"][i % 2]
                } else {
                    ["solid", "dotted", "dashed", "solid"][i]
                };
                values.insert(format!("border{name}Style"), Keyword(style.into()));
                values.insert(format!("border{name}Color"), Color(i as u32 + 10));
            }
            for (i, side) in border_sides(&values, widths).iter().enumerate() {
                assert_eq!(
                    side.width,
                    px(if mask & (1 << i) == 0 {
                        0.
                    } else {
                        i as f32 + 1.
                    })
                );
                assert_eq!(side.color, i as u32 + 10);
                if side.width > px(0.) {
                    assert_eq!(side.style, ["solid", "dotted", "dashed", "solid"][i]);
                }
            }
        }
    }

    #[test]
    fn border_fallbacks_prioritize_side_then_shorthand_then_current_color() {
        let mut values = Values::from([
            ("borderStyle".into(), Keyword("solid".into())),
            ("borderTopStyle".into(), Keyword("none".into())),
            ("borderColor".into(), Color(0x001122ff)),
            ("borderRightColor".into(), Color(0xff1122ff)),
            ("color".into(), Color(0x112233ff)),
        ]);
        let sides = border_sides(&values, Edges::all(px(2.)));
        assert_eq!(sides.map(|s| s.width), [px(0.), px(2.), px(2.), px(2.)]);
        assert_eq!(sides[1].color, 0xff1122ff);
        assert_eq!(sides[2].color, 0x001122ff);
        values.remove("borderColor");
        assert_eq!(
            border_sides(&values, Edges::all(px(1.)))[3].color,
            0x112233ff
        );
        // Chrome, `border-left: 3px groove; color: #123456` draws the shades of `#eee`.
        values.insert("borderLeftStyle".into(), Keyword("groove".into()));
        assert_eq!(
            border_sides(&values, Edges::all(px(1.)))[3].color,
            0xeeeeeeff
        );
        values.insert("borderLeftColor".into(), Color(0x123456ff));
        assert_eq!(
            border_sides(&values, Edges::all(px(1.)))[3].color,
            0x123456ff
        );
    }

    #[test]
    fn outline_tracks_offset_and_rounding_outside_layout() {
        let base = rect(120., 40.);
        let mut values = values_with_radius(Px(6.));
        values.insert("outlineWidth".into(), Length(Px(3.)));
        values.insert("outlineColor".into(), Color(0x223344ff));
        let radii = elliptical_radii(&values, base);
        for style in ["solid", "dotted", "dashed"] {
            values.insert("outlineStyle".into(), Keyword(style.into()));
            for offset in [-5., 0., 4.] {
                values.insert("outlineOffset".into(), Length(Px(offset)));
                let (outer, r, s) = outline(&values, base, radii, 1.).expect("ring");
                assert_eq!(outer.dilate(-s.width), base.dilate(px(offset)));
                assert_eq!(r.top_left.horizontal, 9. + offset);
                assert_eq!(
                    s,
                    Stroke {
                        style,
                        width: px(3.),
                        color: 0x223344ff
                    }
                );
            }
        }
        values.insert("outlineStyle".into(), Keyword("none".into()));
        assert!(outline(&values, base, radii, 1.).is_none());
    }
}

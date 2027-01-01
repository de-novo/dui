//! `cornerFillColor`: a color in the corners that the corner radii cut off (React Native
//! `overlayColor`).

use super::{
    background::quad,
    border_sides::side_points,
    borders::fill_polygons,
    radii::{EllipticalRadii, inset},
    style_values::{Rect, Values, color_value, keyword, with_opacity},
};
use crate::hsla;
use gpui::{Corners, Edges, Pixels, Point, Window, px};

fn color(values: &Values) -> Option<u32> {
    match keyword(values, "cornerFillColor") {
        Some("currentcolor") => Some(color_value(values, "color").unwrap_or(0x0000_00ff)),
        Some(_) => None,
        None => color_value(values, "cornerFillColor"),
    }
}

/// Whether the box fills its corners.
pub(super) fn applies(values: &Values) -> bool {
    color(values).is_some()
}

/// The box around the rounded box, and the hole in it. The hole is a device pixel smaller
/// than the rounded box, whose smoothed edge then lies over the color.
fn corners(rect: Rect, radii: EllipticalRadii, device: f32) -> [Vec<Point<Pixels>>; 2] {
    let (hole, hole_radii) = inset(rect, radii, Edges::all(px(1.0 / device)));
    [
        vec![
            rect.origin,
            rect.top_right(),
            rect.bottom_right(),
            rect.bottom_left(),
        ],
        (0..4)
            .flat_map(|side| side_points(hole, hole_radii, side))
            .collect(),
    ]
}

/// Paints the corners, below the background of the box.
pub(super) fn paint(
    values: &Values,
    (rect, radii): (Rect, EllipticalRadii),
    opacity: f32,
    window: &mut Window,
) {
    let Some(color) = color(values) else {
        return;
    };
    if radii == EllipticalRadii::default() || rect.is_empty() {
        return;
    }
    let ink = with_opacity(hsla(color), opacity);
    let [outer, hole] = corners(rect, radii, window.scale_factor());
    if hole.is_empty() {
        crate::transform::paint_quad(window, quad(rect, Corners::default(), ink), None);
    } else {
        fill_polygons(&[outer, hole], ink, window);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::{
        radii::elliptical_radii,
        tests::{rect, values_with_radius},
    };

    #[test]
    fn the_hole_reaches_under_the_edge_of_the_rounded_box() {
        let rect = rect(40., 40.);
        let radii = elliptical_radii(&values_with_radius(crate::LengthValue::Px(10.0)), rect);
        let [outer, hole] = corners(rect, radii, 1.0);
        assert_eq!(outer.len(), 4);
        let leftmost = hole
            .iter()
            .map(|at| f32::from(at.x))
            .fold(f32::MAX, f32::min);
        assert!((leftmost - 1.0).abs() < 1e-3, "{leftmost}");
        // The middle of the corner's curve is 1 px further in than that of the box.
        let near = |points: &[Point<Pixels>]| {
            let reach = |at: &Point<Pixels>| f32::from(at.x + at.y);
            points.iter().map(reach).fold(f32::MAX, f32::min)
        };
        let curve = 2.0 * (10.0 - 10.0 * std::f32::consts::FRAC_1_SQRT_2);
        assert!((near(&hole) - curve - std::f32::consts::SQRT_2).abs() < 0.05);
    }
}

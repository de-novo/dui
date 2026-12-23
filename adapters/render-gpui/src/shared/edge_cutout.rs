//! `edgeCutout`: the notch dui-layout cut into one edge of a box ([`dui_layout::EdgeCutout`]).
//!
//! The box's outline is its rounded border box with the notch in place of part of one
//! straight edge. Its background and its border follow that outline the way a one-shape
//! `boxShape` does: the border is a stroke of its width just inside the outline, and the
//! background fills up to the middle of the border, and its outer shadows follow it
//! ([`super::outline_shadow`]). What does not follow it yet is reported by name.

use super::{
    clip_path::Area,
    radii::{contour_points, elliptical_radii},
    style_values::{Values, edges, frame, keyword},
};
use dui_layout::BoxNode;

type Point = (f64, f64);

/// Points per quarter turn of the notch's arcs.
const STEPS: usize = 24;

const SHADOW: &str = "edgeCutout: only outer shadows of a normal blur style follow the cutout";
const CLIP: &str =
    "edgeCutout: content is clipped to the cutout only where the box clips both axes";
const SHAPED: &str = "edgeCutout: a box with a boxShape keeps its shape, without the cutout";
const BORDER: &str = "edgeCutout: the cutout is drawn with one solid border, the same width and colour on every side";
const BORDER_IMAGE: &str = "edgeCutout: a box with a cutout does not draw a border image";

const PROPERTIES: [&str; 6] = [
    "edgeCutoutEdge",
    "edgeCutoutCenter",
    "edgeCutoutRadius",
    "edgeCutoutMargin",
    "edgeCutoutFilletRadius",
    "edgeCutoutOffset",
];

/// Whether the cutout is drawn, and why not. `None` for other properties.
pub(super) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    if !PROPERTIES.contains(&property) {
        return None;
    }
    if !matches!(
        keyword(values, "edgeCutoutEdge"),
        Some("top" | "right" | "bottom" | "left")
    ) {
        return Some(Ok(()));
    }
    let set = |name: &str| values.contains_key(name) && keyword(values, name) != Some("none");
    let clipping = ["overflowX", "overflowY"].map(|name| clips(values, name));
    let one_axis = clipping[0] != clipping[1] && !scrolls(values);
    Some(if set("boxShape") {
        Err(SHAPED)
    } else if set("boxShadow") && !outer_only(values) {
        Err(SHADOW)
    } else if one_axis {
        Err(CLIP)
    } else if set("borderImage") {
        Err(BORDER_IMAGE)
    } else if !super::box_shape::uniform_solid_border(values) {
        Err(BORDER)
    } else {
        Ok(())
    })
}

/// Whether every shadow of the box is an outer one with a normal blur, which
/// [`super::outline_shadow`] draws along the cutout.
fn outer_only(values: &Values) -> bool {
    super::box_shadow::paints(values)
        && super::box_shadow::layers(values, 1.0, 1.0)
            .iter()
            .all(|shadow| !shadow.inset)
        && super::blur_style::BlurStyle::of(values) == super::blur_style::BlurStyle::Normal
}

fn mode<'a>(values: &'a Values, axis: &str) -> Option<&'a str> {
    keyword(values, axis).or_else(|| keyword(values, "overflow"))
}

fn clips(values: &Values, axis: &str) -> bool {
    !matches!(mode(values, axis), None | Some("visible"))
}

/// A box that scrolls along one axis clips both (CSS Overflow 3 §3.1).
fn scrolls(values: &Values) -> bool {
    ["overflowX", "overflowY"]
        .iter()
        .any(|axis| matches!(mode(values, axis), Some("hidden" | "scroll" | "auto")))
}

/// The area a box with a notch clips its content to, inside its border, when it clips both
/// axes. `None` otherwise.
pub(super) fn clip(node: &BoxNode, values: &Values) -> Option<Area> {
    if !(scrolls(values) || (clips(values, "overflowX") && clips(values, "overflowY"))) {
        return None;
    }
    let outline = outline(node, values)?;
    let width = f64::from(f32::from(edges(node.border).top));
    Some(Area::Shape {
        contours: vec![super::box_shape::mitred(&outline, -width)],
        even_odd: false,
    })
}

/// The outline of a box with a notch: its rounded border box, clockwise, with the notch
/// in place of part of its edge. `None` without a notch.
pub(super) fn outline(node: &BoxNode, values: &Values) -> Option<Vec<Point>> {
    let cutout = node.edge_cutout?;
    let rect = frame(node);
    let mut contour =
        crate::transform::points(&contour_points(rect, elliptical_radii(values, rect)));
    // A square corner repeats its point, which has no direction to mitre a border along.
    let same = |a: &Point, b: &Point| (a.0 - b.0).hypot(a.1 - b.1) < 1e-6;
    contour.dedup_by(|a, b| same(a, b));
    if contour.len() > 1
        && contour
            .first()
            .zip(contour.last())
            .is_some_and(|(a, b)| same(a, b))
    {
        contour.pop();
    }
    let notch: Vec<Point> = cutout
        .points(node.width, node.height, STEPS)
        .into_iter()
        .map(|(x, y)| (node.x + x, node.y + y))
        .collect();
    splice(contour, notch)
}

/// `contour` with `notch` inserted in the straight segment that holds both its ends, in the
/// segment's direction.
fn splice(contour: Vec<Point>, mut notch: Vec<Point>) -> Option<Vec<Point>> {
    let (first, last) = (*notch.first()?, *notch.last()?);
    let count = contour.len();
    let within = |a: Point, b: Point, p: Point| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx.hypot(dy);
        if length <= 0.0 {
            return None;
        }
        let along = ((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length;
        let across = ((p.0 - a.0) * dy - (p.1 - a.1) * dx).abs() / length;
        (across < 1e-3 && along >= -1e-3 && along <= length + 1e-3).then_some(along)
    };
    for index in 0..count {
        let (a, b) = (contour[index], contour[(index + 1) % count]);
        let (Some(start), Some(end)) = (within(a, b, first), within(a, b, last)) else {
            continue;
        };
        if start > end {
            notch.reverse();
        }
        let mut out = contour[..=index].to_vec();
        out.extend(notch);
        out.extend_from_slice(&contour[index + 1..]);
        return Some(out);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notch_goes_into_the_edge_in_its_direction() {
        let square = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        // A notch in the bottom edge, given left to right, runs right to left as the
        // clockwise contour does there.
        let notch = vec![(3.0, 10.0), (5.0, 8.0), (7.0, 10.0)];
        assert_eq!(
            splice(square, notch),
            Some(vec![
                (0.0, 0.0),
                (10.0, 0.0),
                (10.0, 10.0),
                (7.0, 10.0),
                (5.0, 8.0),
                (3.0, 10.0),
                (0.0, 10.0),
            ])
        );
    }
}

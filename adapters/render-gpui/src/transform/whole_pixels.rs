//! Where a browser puts a box before it transforms it.

use super::{current, warp_maths::only_moves};
use dui_layout::{BoxNode, transform::BoxTransform};
use gpui::{Bounds, Pixels, point, px};

/// Whose transform it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    /// Only the perspective or the 3D context of the parent acts on the box.
    Around,
    /// The box has a transform of its own.
    Box,
    /// The box has a transform of its own and stands in a web page.
    WebBox,
}

/// How far a browser moves a box of a web page before it applies its transform: to the nearest
/// whole pixel, counted from the last box around it that was moved so. The origin of the
/// transform goes with it, and so does all that is inside. A transform that only moves the box
/// leaves it at its part of a pixel. Measured in Chrome 161 with scales and rotations of boxes
/// and drawings at five parts of a pixel, and with one such box inside another.
pub(super) fn onto_pixels(
    corner: (f64, f64),
    node: &BoxNode,
    transform: &BoxTransform,
    owner: Owner,
    device: f64,
) -> Option<(f64, f64)> {
    let applies = owner == Owner::WebBox
        && device > 0.0
        && !transform.shares_depth
        && !only_moves(&transform.local);
    applies.then(|| {
        let step = |at: f64| (at * device + 0.5).floor() / device - at;
        (step(node.x - corner.0), step(node.y - corner.1))
    })
}

/// Where a browser puts the corner of a drawing or picture inside a transformed box: on whole
/// pixels counted from the corner of the box, before the transform. Its size stays. Measured in
/// Chrome 161 with an inline SVG at three parts of a pixel under four transforms.
pub(crate) fn inside(rect: Bounds<Pixels>, device: f32) -> Bounds<Pixels> {
    let Some(warp) = current() else {
        return rect;
    };
    let step = |at: Pixels, corner: f64| {
        let corner = corner as f32;
        px(corner + ((f32::from(at) - corner) * device + 0.5).floor() / device)
    };
    Bounds {
        origin: point(
            step(rect.left(), warp.corner.0),
            step(rect.top(), warp.corner.1),
        ),
        size: rect.size,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Warp, Way,
        tests::{WINDOW, boxed, turn},
        way,
    };
    use super::Owner;
    use dui_layout::BoxNode;
    use dui_layout::transform::{self as t, Matrix4};
    use gpui::{Bounds, point, px};
    use serde_json::json;

    #[test]
    fn a_turned_or_scaled_box_of_a_page_goes_to_whole_pixels_first() {
        let at = |x: f64, matrix: &Matrix4, inside| {
            boxed("a", (x, x, 40.0, 20.0), matrix, json!({}), inside)
        };
        let of = |outer: Option<&Warp>, node: &BoxNode, owner, device| {
            let transform = node.transform.clone().expect("transform");
            let Way::Warped(warp) = way(outer, node, &transform, owner, (1.0, device), WINDOW)
            else {
                panic!("not warped");
            };
            *warp
        };
        let corner = |warp: &Warp, node: &BoxNode| {
            t::map_point(&warp.plane, node.x, node.y).expect("a point")
        };
        let near = |a: (f64, f64), b: (f64, f64)| {
            assert!(
                (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9,
                "{a:?} {b:?}"
            );
        };
        for matrix in [t::scaling(1.5), turn(30.0)] {
            // The box, its transform and what is inside stand as those of a box at 10.
            let (between, whole) = (at(10.4, &matrix, vec![]), at(10.0, &matrix, vec![]));
            let moved = of(None, &between, Owner::WebBox, 1.0);
            let expected = of(None, &whole, Owner::WebBox, 1.0);
            near(corner(&moved, &between), corner(&expected, &whole));
            // Two pixels to a point: 10.4 is nearest to 10.5.
            let half = at(10.5, &matrix, vec![]);
            let fine = of(None, &between, Owner::WebBox, 2.0);
            let expected = of(None, &half, Owner::Box, 2.0);
            near(corner(&fine, &between), corner(&expected, &half));
            // An inner box counts from the outer one: 15.8 is 5.4 inside of 10.4.
            let inner = at(15.8, &matrix, vec![]);
            let placed = at(15.0, &matrix, vec![]);
            let base = of(None, &whole, Owner::WebBox, 1.0);
            let found = of(Some(&moved), &inner, Owner::WebBox, 1.0);
            let expected = of(Some(&base), &placed, Owner::WebBox, 1.0);
            near(corner(&found, &inner), corner(&expected, &placed));
            // An app of another platform keeps its place.
            let native = of(None, &between, Owner::Box, 1.0);
            assert!((corner(&native, &between).0 - corner(&moved, &between).0).abs() > 0.1);
        }
        let slid = at(10.4, &t::translation(3.5, 0.0, 0.0), vec![]);
        let slide = of(None, &slid, Owner::WebBox, 1.0);
        near(corner(&slide, &slid), (13.9, 10.4));
    }

    #[test]
    fn a_drawing_in_a_turned_box_counts_its_pixels_from_the_box() {
        let node = boxed(
            "a",
            (10.4, 10.4, 40.0, 20.0),
            &turn(30.0),
            json!({}),
            vec![],
        );
        let transform = node.transform.clone().expect("transform");
        let Way::Warped(warp) = way(None, &node, &transform, Owner::WebBox, (1.0, 1.0), WINDOW)
        else {
            panic!("not warped");
        };
        let at = |x: f32| Bounds {
            origin: point(px(x), px(x)),
            size: gpui::size(px(16.4), px(16.4)),
        };
        super::super::with_warp(Some(*warp), || {
            for (from, to) in [(13.7, 13.4), (13.9, 14.4), (14.1, 14.4)] {
                let found = super::inside(at(from), 1.0);
                assert!(
                    (f32::from(found.left()) - to).abs() < 1e-4,
                    "{from}: {found:?}"
                );
                assert_eq!(found.size, at(from).size);
            }
        });
        assert_eq!(super::inside(at(13.7), 1.0), at(13.7));
    }
}

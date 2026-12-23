//! The background colour of a box under a paint warp.
//!
//! Under a 3D transform Chrome draws the box into a layer of its own and projects the
//! layer, so the outer edge of the border box is antialiased once (CSS Transforms 2 §6,
//! the 3D rendering context is flattened before it is drawn). dui maps each paint through
//! the warp, and the background and the border would each blend their own edge, so the
//! background shows through the edge of the border. A background is never seen under an
//! opaque solid border, so under a warp it stops halfway under such a border side.

use super::{
    border_sides::border_sides,
    radii::{EllipticalRadii, inset},
    style_values::{Rect, Values, edges},
};
use dui_layout::BoxNode;
use gpui::{Edges, px};

/// The area the background colour of `node` is painted in, from the area its
/// `background-clip` gives.
pub(super) fn color_area(
    node: &BoxNode,
    values: &Values,
    clip: &str,
    (rect, radii): (Rect, EllipticalRadii),
) -> (Rect, EllipticalRadii) {
    if !crate::transform::active() || !matches!(clip, "border-box" | "borderBox") {
        return (rect, radii);
    }
    let [top, right, bottom, left] = border_sides(values, edges(node.border))
        .map(|side| hidden_under(side.style, side.color, side.width.into()));
    if [top, right, bottom, left] == [0.0; 4] {
        return (rect, radii);
    }
    inset(
        rect,
        radii,
        Edges {
            top: px(top),
            right: px(right),
            bottom: px(bottom),
            left: px(left),
        },
    )
}

/// How far the background reaches under a border side without being seen: half of an
/// opaque solid side at least one pixel wide.
fn hidden_under(style: &str, color: u32, width: f32) -> f32 {
    if style == "solid" && color & 0xff == 0xff && width >= 1.0 {
        width / 2.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_opaque_solid_sides_hide_the_background() {
        // Chrome: a rotateY(50deg) card under perspective(300px) with a 2px #111 border has
        // no blue of its background outside the border.
        assert_eq!(hidden_under("solid", 0x111111ff, 2.0), 1.0);
        assert_eq!(hidden_under("solid", 0x11111180, 2.0), 0.0);
        assert_eq!(hidden_under("dashed", 0x111111ff, 2.0), 0.0);
        assert_eq!(hidden_under("solid", 0x111111ff, 0.5), 0.0);
    }
}

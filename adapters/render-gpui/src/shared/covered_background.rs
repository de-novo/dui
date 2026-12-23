//! A box whose background Chrome leaves out because a child hides it.
//!
//! Chrome 161 does not paint the background of a box when an opaque box inside covers the
//! whole of it, and it does not count that the content is clipped. The missing background
//! shows with `overflow: clip` and a clip edge inside the box (`overflowClipBox: content-box`),
//! between the edge of the box and the clip edge. Measured on 40 variants of such a box: the
//! box that hides it is the first box in the flow, or the first one inside that and so on,
//! covers the background without help from its siblings, has an opaque background of its own
//! up to its border edge, square corners, and no layer of its own (a position, an opacity, a
//! transform, a filter, a mask or a clip). Borders and text do not hide a background, and one
//! under a shadow of its own box is painted always.

use super::{
    box_shadow,
    clips::overflow_clip,
    painter::{SharedPainter, hidden},
    radii::{EllipticalRadii, elliptical_radii},
    style_values::{Rect, Values, color_value, frame, keyword},
};
use crate::paint_order::{Styles, stacking_context};
use dui_layout::BoxNode;

fn contains(outer: Rect, inner: Rect) -> bool {
    outer.left() <= inner.left()
        && outer.top() <= inner.top()
        && outer.right() >= inner.right()
        && outer.bottom() >= inner.bottom()
}

fn in_flow(values: &Values) -> bool {
    !matches!(keyword(values, "position"), Some("absolute" | "fixed"))
}

fn opaque(values: &Values, rect: Rect) -> bool {
    let color =
        color_value(values, "backgroundColor").or_else(|| color_value(values, "background"));
    color.is_some_and(|color| color & 0xff == 0xff)
        && keyword(values, "backgroundClip").unwrap_or("border-box") == "border-box"
        && elliptical_radii(values, rect) == EllipticalRadii::default()
}

impl<'a> SharedPainter<'a> {
    pub(super) fn background_is_covered(&self, node: &'a BoxNode, values: &Values) -> bool {
        let rect = frame(node);
        let shows =
            overflow_clip(node, values, rect).is_some_and(|(clip, _)| !contains(clip, rect));
        shows && !box_shadow::casts(values) && self.hides(node, rect)
    }

    /// Whether the first box in the flow of `parent`, or one inside it, covers `area`.
    fn hides(&self, parent: &'a BoxNode, area: Rect) -> bool {
        let boxes = parent.children.iter();
        let first = boxes
            .filter_map(|child| Some((child, self.style(child)?)))
            .find(|(_, values)| in_flow(values));
        let Some((child, values)) = first.filter(|_| parent.text_lines.is_empty()) else {
            return false;
        };
        let rect = frame(child);
        let layer = keyword(values, "position").is_some_and(|position| position != "static")
            || stacking_context(values, false, self.effect(child))
            || overflow_clip(child, values, rect).is_some();
        if layer || hidden(values) || !contains(rect, area) {
            return false;
        }
        opaque(values, rect) || self.hides(child, area)
    }
}

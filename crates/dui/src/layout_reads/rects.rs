//! Pixel rectangles as the DOM reports them: snapped, rounded and in page coordinates.

use dui_layout::BoxNode;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// An affine transform from an element's local border-box coordinates to page coordinates.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VisualMatrix {
    pub(crate) a: f64,
    pub(crate) b: f64,
    pub(crate) c: f64,
    pub(crate) d: f64,
    pub(crate) e: f64,
    pub(crate) f: f64,
}

/// A visual (transformed) rectangle in page coordinates, with the transform that produced it
/// when that transform is fully proven.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VisualRect {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) matrix: Option<VisualMatrix>,
}

pub(super) const EPSILON: f64 = 1e-3;

/// Chrome's `LayoutUnit::Round`: halves round toward positive infinity.
pub(super) fn round_half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// Pixel-snap a size at a location the way integer DOM metrics are reported: the snapped
/// far edge minus the snapped near edge.
pub(super) fn snap(size: f64, location: f64) -> f64 {
    round_half_up(location + size) - round_half_up(location)
}

pub(super) fn finite(node: &BoxNode) -> bool {
    [node.x, node.y, node.width, node.height]
        .iter()
        .all(|value| value.is_finite())
}

pub(super) fn resize_dimensions(node: &BoxNode, zoom: f64) -> Value {
    // Scroll-indicator edges sit inside the border box in the same layout units as the
    // border edges; everything converts back to unzoomed CSS units by the same factor.
    let client_width = (node.width
        - node.border.left
        - node.border.right
        - node.scrollbar.left
        - node.scrollbar.right)
        .max(0.0)
        / zoom;
    let client_height = (node.height
        - node.border.top
        - node.border.bottom
        - node.scrollbar.top
        - node.scrollbar.bottom)
        .max(0.0)
        / zoom;
    let content_width = (client_width - (node.padding.left + node.padding.right) / zoom).max(0.0);
    let content_height = (client_height - (node.padding.top + node.padding.bottom) / zoom).max(0.0);
    json!({
        "contentWidth": content_width,
        "contentHeight": content_height,
        "paddingLeft": node.padding.left / zoom,
        "paddingTop": node.padding.top / zoom,
        "borderWidth": node.width / zoom,
        "borderHeight": node.height / zoom,
    })
}

/// The boxes painted through a transform: transformed boxes and their descendants.
pub(super) fn transformed_boxes(root: &BoxNode) -> BTreeSet<&str> {
    fn walk<'a>(node: &'a BoxNode, inherited: bool, out: &mut BTreeSet<&'a str>) {
        let transformed = inherited || node.transform.is_some();
        if transformed {
            out.insert(node.id.as_str());
        }
        for child in &node.children {
            walk(child, transformed, out);
        }
    }
    let mut out = BTreeSet::new();
    walk(root, false, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::{round_half_up, snap};

    #[test]
    fn snapping_matches_integer_dom_metrics() {
        assert_eq!(snap(100.0, 0.0), 100.0);
        assert_eq!(snap(100.4, 0.3), 101.0);
        assert_eq!(snap(99.5, 0.0), 100.0);
        assert_eq!(round_half_up(2.5), 3.0);
        assert_eq!(round_half_up(-2.5), -2.0);
    }
}

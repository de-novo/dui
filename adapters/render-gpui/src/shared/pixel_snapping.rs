//! `pixelSnapping: round`. dui-layout marks the boxes whose edges go on whole device pixels
//! ([`dui_layout::BoxNode::pixel_snapped`]); the device scale is known only here, so after the
//! card is projected the painter moves each marked box's edges, and the origins and
//! baselines of its text lines, to the nearest device pixels.

use dui_layout::BoxNode;

/// Snap the marked boxes of a projected tree, `device` pixels to a point.
pub(super) fn apply(node: &mut BoxNode, device: f64) {
    if node.pixel_snapped && device > 0.0 {
        let edge = |at: f64| (at * device).round() / device;
        let (left, top) = (edge(node.x), edge(node.y));
        let (right, bottom) = (edge(node.x + node.width), edge(node.y + node.height));
        let (dx, dy) = (node.x - left, node.y - top);
        node.x = left;
        node.y = top;
        node.width = right - left;
        node.height = bottom - top;
        for line in &mut node.text_lines {
            // Line positions are relative to the box; keep them where they were on the page,
            // then snap them.
            line.x = edge(left + line.x + dx) - left;
            let baseline = edge(top + line.baseline + dy) - top;
            line.y += baseline - line.baseline;
            line.baseline = baseline;
        }
    }
    for child in &mut node.children {
        apply(child, device);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(snapped: bool) -> BoxNode {
        let mut value = serde_json::from_value::<BoxNode>(serde_json::json!({
            "id": "b", "kind": "element", "x": 10.3, "y": 20.7, "width": 30.4, "height": 9.9,
        }))
        .expect("box");
        value.pixel_snapped = snapped;
        value
    }

    #[test]
    fn marked_edges_go_on_whole_device_pixels() {
        let mut snapped = node(true);
        apply(&mut snapped, 2.0);
        assert_eq!(
            (snapped.x, snapped.y, snapped.width, snapped.height),
            (10.5, 20.5, 30.0, 10.0)
        );
        let mut free = node(false);
        apply(&mut free, 2.0);
        assert_eq!((free.x, free.width), (10.3, 30.4));
    }
}

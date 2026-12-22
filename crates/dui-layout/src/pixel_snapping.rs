//! `pixelSnapping`: whether a box and its content have their edges on whole device pixels
//! (WinUI `UseLayoutRounding`, Qt `anchors.alignWhenCentered`). The value is inherited.
//! dui-layout marks each box whose value is `round`; only the painter knows the device scale,
//! so it moves those edges to the nearest device pixels. `auto` keeps the painter's own
//! rounding and `none` asks for none, which the painter's default already is.

use std::collections::BTreeSet;

use crate::BoxNode;

/// Whether a computed `pixelSnapping` asks for whole device pixels.
pub(crate) fn rounds(value: Option<&str>) -> bool {
    value == Some("round")
}

/// Mark the boxes of `ids` and everything in them.
pub(crate) fn mark(node: &mut BoxNode, ids: &BTreeSet<String>) {
    if ids.is_empty() {
        return;
    }
    node.pixel_snapped = ids.contains(&node.id);
    for child in &mut node.children {
        mark(child, ids);
    }
}

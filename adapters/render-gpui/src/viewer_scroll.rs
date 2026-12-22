//! Horizontal scrolling in the viewer. Offsets are absolute, as in layout: a scroll container
//! starts at the initial offset layout gave it (`scrollOffset`) and can reach both ends of its
//! scrollable overflow, as in Chrome. Sticky boxes keep the position layout gave them.

use dui_layout::BoxNode;

/// The horizontal offset layout starts a scroll container at.
pub(crate) fn initial_x(node: &BoxNode) -> f64 {
    node.scroll_offset.map_or(0., |offset| offset.x)
}

/// Clamp a stored offset to the scroller's range and return how far the painted content
/// moves beyond the initial offset. `projected_limit` is the limit of the box as painted,
/// which already shows the initial offset.
pub(crate) fn painted_shift(stored: &mut f64, node: &BoxNode, projected_limit: f64) -> f64 {
    let initial = initial_x(node);
    *stored = stored.min(projected_limit + initial).max(0.);
    *stored - initial
}

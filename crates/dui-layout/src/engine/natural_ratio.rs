//! The natural aspect ratio of a replaced box (CSS Sizing 4 §5.1). The ratio sizes an axis
//! only when that axis is automatic; a box whose width and height are both given lengths
//! ignores it.

use taffy::prelude::*;

/// Gives the leaf `style` the ratio `width / height` of its natural size unless it already
/// has one or both of its sides are given lengths. The layout library would otherwise raise
/// a given height to the width over the ratio.
pub(super) fn apply(style: &mut Style, (width, height): (f64, f64)) {
    let given = |side: Dimension| side.into_option().is_some();
    if style.aspect_ratio.is_some()
        || width <= 0.0
        || height <= 0.0
        || (given(style.size.width) && given(style.size.height))
    {
        return;
    }
    style.aspect_ratio = Some((width / height) as f32);
}

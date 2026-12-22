//! `placementVisibility` (CSS Anchor Positioning 1 §5.1): when an anchored box is strongly
//! hidden, with everything in it.
//!
//! - `anchor-valid`: an anchor it needs is not found: the default anchor of its
//!   `placementArea`, or the anchor of an `anchor()` or `anchor-size()` in its values. A
//!   default anchor that nothing reads does not hide it (Chrome 159);
//! - `anchor-visible` (the initial value): its default anchor lies wholly outside a box that
//!   clips between the anchor and the anchored box's containing block;
//! - `no-overflow`: no placement option fits its inset-modified containing block.

use super::*;
use crate::engine::scroll;
use dui_core::source_model as sm;

/// Whether the box of `frame`, placed as `placement`, is hidden.
pub(super) fn hidden(frame: &Frame<'_>, holder: Option<usize>, placement: &Placement) -> bool {
    let words = || frame.placed.visibility.split(' ');
    let anchor = anchor_of(frame);
    words().any(|word| match word {
        // The implicit anchor is not known; the box reports that instead.
        "anchor-valid" => missing_reference(frame, anchor.is_some() || frame.placed.implicit),
        "anchor-visible" => anchor.is_some_and(|found| clipped(frame, found, holder)),
        "no-overflow" => !placement.fits,
        _ => false,
    })
}

/// Whether the box reads an anchor that is not found. `default_found` tells whether the
/// default anchor is.
fn missing_reference(frame: &Frame<'_>, default_found: bool) -> bool {
    let mut missing = frame.placed.area.is_some() && !default_found;
    for value in frame.placed.values.values() {
        if let sm::StyleValue::LengthExpression { expression } = value {
            expression.anchor_names(&mut |name| {
                missing |= match name {
                    Some(name) => frame.tree.find(frame.index, name).is_none(),
                    None => !default_found,
                };
            });
        }
    }
    missing
}

/// The default anchor of the box, when one is found.
pub(super) fn anchor_of(frame: &Frame<'_>) -> Option<usize> {
    frame
        .placed
        .default
        .as_deref()
        .and_then(|name| frame.tree.find(frame.index, name))
}

/// Whether a box that clips, between the anchor and the containing block `holder`, does not
/// meet the anchor.
fn clipped(frame: &Frame<'_>, found: usize, holder: Option<usize>) -> bool {
    let tree = frame.tree;
    let anchor = tree.items[found].node;
    let mut current = tree.items[found].parent;
    while let Some(at) = current
        && Some(at) != holder
    {
        let clips = tree.items[at]
            .record
            .and_then(|record| tree.records[record].scroll.as_deref())
            .is_some_and(scroll::ScrollStyle::clips);
        if clips {
            let node = tree.items[at].node;
            let (left, top) = (node.x + node.border.left, node.y + node.border.top);
            let right = node.x + node.width - node.border.right;
            let bottom = node.y + node.height - node.border.bottom;
            if anchor.x >= right
                || anchor.x + anchor.width <= left
                || anchor.y >= bottom
                || anchor.y + anchor.height <= top
            {
                return true;
            }
        }
        current = tree.items[at].parent;
    }
    false
}

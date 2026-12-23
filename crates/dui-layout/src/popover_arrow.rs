//! `popoverArrowEdge`: the arrow of a popover, drawn on one edge and pointing at the source
//! the popover is anchored to (UIKit `UIPopoverArrowDirection`, SwiftUI
//! `popover(arrowEdge:)`, GTK `GtkPopover`'s tail).
//!
//! The arrow is a triangle outside the box, in its background: its base lies on the edge and
//! its tip points away from the box. Its size is GTK 4's popover tail, 24px wide at the base
//! and 12px high, unless `popoverArrowWidth` and `popoverArrowHeight` give one; UIKit and
//! SwiftUI do not publish theirs. Along the edge the arrow is
//! centered on the anchor and kept on the edge; without an anchor it is centered on the
//! edge. `auto` takes the edge that faces the anchor, and draws no arrow when there is no
//! anchor or the anchor overlaps the box. dui-layout decides the arrow; the painter only
//! draws it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::BoxNode;

/// The width of the arrow's base on the edge.
pub const ARROW_BASE: f64 = 24.0;
/// How far the tip stands out from the edge.
pub const ARROW_HEIGHT: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ArrowEdge {
    Top,
    Right,
    Bottom,
    Left,
}

/// Where a popover's arrow is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PopoverArrow {
    pub edge: ArrowEdge,
    /// The middle of the base, from the left of the box on a top or bottom edge and from
    /// its top on a left or right edge.
    pub center: f64,
    pub base: f64,
    pub height: f64,
}

/// What a box asks for: its `popoverArrowEdge` and direction.
#[derive(Clone, Debug)]
pub(crate) struct Wanted {
    pub(crate) edge: String,
    pub(crate) rtl: bool,
    /// `popoverArrowWidth`, `popoverArrowHeight` and `popoverArrowOffset` in pixels.
    pub(crate) base: Option<f64>,
    pub(crate) height: Option<f64>,
    pub(crate) offset: Option<f64>,
}

type Frame = [f64; 4];

fn frame(node: &BoxNode) -> Frame {
    [node.x, node.y, node.x + node.width, node.y + node.height]
}

fn frames(node: &BoxNode, out: &mut BTreeMap<String, Frame>) {
    out.insert(node.id.clone(), frame(node));
    for child in &node.children {
        frames(child, out);
    }
}

/// The boxes that ask for an arrow, and the default anchor of each placed box, by model id.
pub(crate) struct Arrows<'a> {
    pub(crate) wanted: &'a BTreeMap<String, Wanted>,
    pub(crate) anchors: &'a BTreeMap<String, String>,
}

/// Give every box that asks for an arrow its arrow.
pub(crate) fn apply(root: &mut BoxNode, arrows: &Arrows<'_>) {
    if arrows.wanted.is_empty() {
        return;
    }
    let mut all = BTreeMap::new();
    frames(root, &mut all);
    place(root, arrows, &all);
}

fn place(node: &mut BoxNode, arrows: &Arrows<'_>, all: &BTreeMap<String, Frame>) {
    if let Some(want) = arrows.wanted.get(&node.id) {
        let anchor = arrows
            .anchors
            .get(&node.id)
            .and_then(|id| all.get(id))
            .copied();
        node.popover_arrow = arrow(want, frame(node), anchor);
    }
    for child in &mut node.children {
        place(child, arrows, all);
    }
}

/// The arrow of a box at `own` whose anchor is at `anchor` (left, top, right, bottom).
fn arrow(want: &Wanted, own: Frame, anchor: Option<Frame>) -> Option<PopoverArrow> {
    let edge = match (want.edge.as_str(), want.rtl) {
        ("top", _) => ArrowEdge::Top,
        ("bottom", _) => ArrowEdge::Bottom,
        ("left", _) | ("start", false) | ("end", true) => ArrowEdge::Left,
        ("right", _) | ("end", false) | ("start", true) => ArrowEdge::Right,
        ("auto", _) => facing(own, anchor?)?,
        _ => return None,
    };
    let (start, end, anchor_middle) = match edge {
        ArrowEdge::Top | ArrowEdge::Bottom => (own[0], own[2], anchor.map(|a| (a[0] + a[2]) / 2.0)),
        ArrowEdge::Left | ArrowEdge::Right => (own[1], own[3], anchor.map(|a| (a[1] + a[3]) / 2.0)),
    };
    let length = end - start;
    let base = want.base.unwrap_or(ARROW_BASE);
    if length < base {
        return None;
    }
    let half = base / 2.0;
    // An offset of its own says where the arrow is; the anchor says it otherwise.
    let middle = match (want.offset.filter(|offset| *offset != 0.0), anchor_middle) {
        (Some(offset), _) => length / 2.0 + offset,
        (None, Some(middle)) => middle - start,
        (None, None) => length / 2.0,
    };
    let center = middle.clamp(half, length - half);
    Some(PopoverArrow {
        edge,
        center,
        base,
        height: want.height.unwrap_or(ARROW_HEIGHT),
    })
}

/// The edge of the box that faces its anchor, if the anchor lies wholly past one.
fn facing(own: Frame, anchor: Frame) -> Option<ArrowEdge> {
    if anchor[3] <= own[1] {
        Some(ArrowEdge::Top)
    } else if anchor[1] >= own[3] {
        Some(ArrowEdge::Bottom)
    } else if anchor[2] <= own[0] {
        Some(ArrowEdge::Left)
    } else if anchor[0] >= own[2] {
        Some(ArrowEdge::Right)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn want(edge: &str, rtl: bool) -> Wanted {
        Wanted {
            edge: edge.to_owned(),
            rtl,
            base: None,
            height: None,
            offset: None,
        }
    }

    const POPOVER: Frame = [100.0, 200.0, 300.0, 300.0];

    #[test]
    fn auto_points_at_the_anchor_from_the_facing_edge() {
        let above = [180.0, 150.0, 220.0, 180.0];
        let arrow = arrow(&want("auto", false), POPOVER, Some(above)).expect("arrow");
        assert_eq!((arrow.edge, arrow.center), (ArrowEdge::Top, 100.0));
        let left = [20.0, 230.0, 60.0, 250.0];
        let arrow = super::arrow(&want("auto", false), POPOVER, Some(left)).expect("arrow");
        assert_eq!((arrow.edge, arrow.center), (ArrowEdge::Left, 40.0));
        let over = [150.0, 250.0, 160.0, 260.0];
        assert_eq!(
            super::arrow(&want("auto", false), POPOVER, Some(over)),
            None
        );
        assert_eq!(super::arrow(&want("auto", false), POPOVER, None), None);
    }

    #[test]
    fn a_popover_gives_its_arrow_a_size_and_a_place() {
        let mut own = want("top", false);
        (own.base, own.height, own.offset) = (Some(40.0), Some(8.0), Some(-30.0));
        let arrow = arrow(&own, POPOVER, None).expect("arrow");
        assert_eq!((arrow.base, arrow.height, arrow.center), (40.0, 8.0, 70.0));
    }

    #[test]
    fn the_arrow_stays_on_the_edge_and_follows_the_direction() {
        let far_left = [0.0, 0.0, 10.0, 10.0];
        let arrow = arrow(&want("top", false), POPOVER, Some(far_left)).expect("arrow");
        assert_eq!(arrow.center, ARROW_BASE / 2.0);
        let start = super::arrow(&want("start", true), POPOVER, None).expect("arrow");
        assert_eq!((start.edge, start.center), (ArrowEdge::Right, 50.0));
        assert_eq!(super::arrow(&want("none", false), POPOVER, None), None);
        let thin = [0.0, 0.0, 10.0, 100.0];
        assert_eq!(super::arrow(&want("top", false), thin, None), None);
    }
}

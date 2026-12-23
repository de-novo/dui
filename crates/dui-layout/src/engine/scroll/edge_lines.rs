//! `scrollEdgeLine`: a line on an edge of a scroll container past which its content can still
//! scroll, as Android `scrollIndicators` draws it.
//!
//! Android draws a line of 1 dp over the content along the whole edge of the view, its border
//! included, when `canScrollVertically` or `canScrollHorizontally` is true for that side: when
//! the content is scrolled at all, and when more than one pixel is left to scroll
//! (https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/view/View.java
//! `onDrawScrollIndicators`, `getScrollIndicatorBounds`, `canScrollVertically`;
//! https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/res/res/drawable/scroll_indicator_material.xml).

use super::{Area, IndicatorRect, ScrollPosition, keyword, sm};
use crate::BoxNode;
use std::collections::BTreeMap;

const THICKNESS: f64 = 1.0;

/// The edges a style asks for a line at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EdgeLines {
    /// Top, right, bottom and left.
    edges: [bool; 4],
    /// Whether the content starts at its right end.
    rtl: bool,
}

pub(super) fn style(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> EdgeLines {
    let named = keyword(values, sm::StyleProperty::ScrollEdgeLine).unwrap_or("none");
    let has = |word: &str| named.split(' ').any(|part| part == word);
    let (start, end) = (has("start"), has("end"));
    let rtl = keyword(values, sm::StyleProperty::WritingDirection) == Some("rtl");
    let (left, right) = if rtl { (end, start) } else { (start, end) };
    EdgeLines {
        edges: [has("top"), right, has("bottom"), left],
        rtl,
    }
}

/// The lines of `node` in its border box, scrolled by `offset` over the scrollable overflow
/// `extent`.
pub(super) fn of(
    node: &BoxNode,
    EdgeLines { edges, rtl }: EdgeLines,
    offset: ScrollPosition,
    extent: Area,
) -> Vec<IndicatorRect> {
    let port = Area::scrollport(node);
    let left_over = |visible: f64, total: f64, offset: f64| total - visible - offset;
    let below = left_over(
        port.bottom - port.top,
        extent.bottom - extent.top,
        offset.y.abs(),
    );
    let beside = left_over(
        port.right - port.left,
        extent.right - extent.left,
        offset.x.abs(),
    );
    let (before, after) = (offset.x.abs() > 0.0, beside > 1.0);
    let (to_left, to_right) = if rtl {
        (after, before)
    } else {
        (before, after)
    };
    let shown = [offset.y > 0.0, to_right, below > 1.0, to_left];
    let whole = IndicatorRect {
        x: 0.0,
        y: 0.0,
        width: node.width,
        height: node.height,
    };
    let lines = [
        IndicatorRect {
            height: THICKNESS,
            ..whole
        },
        IndicatorRect {
            x: node.width - THICKNESS,
            width: THICKNESS,
            ..whole
        },
        IndicatorRect {
            y: node.height - THICKNESS,
            height: THICKNESS,
            ..whole
        },
        IndicatorRect {
            width: THICKNESS,
            ..whole
        },
    ];
    lines
        .into_iter()
        .zip(edges.into_iter().zip(shown))
        .filter(|(_, (named, shown))| *named && *shown)
        .map(|(line, _)| line)
        .collect()
}

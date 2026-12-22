//! The classic scroll indicators of a scroll container in a still frame, as Chrome 161 on
//! macOS draws them with overlay scrollbars off: a track in each reserved gutter, a corner
//! where two tracks meet, and a thumb whose length and place follow the content.
//!
//! Measured in Chrome 161:
//! - the thumb's rectangle is as long as the track times the visible part of the content,
//!   at least 20px, and moves along the track by the scrolled fraction;
//! - it is drawn 3px shorter at each end, or less so that it stays at least 18px long, and
//!   across the bar it is 8px wide, 4px from the bar's left or top edge on either side of
//!   the box (6px wide, 3px from it, for `scrollbarWidth: thin`), with fully rounded ends;
//! - in right-to-left text the horizontal thumb starts at the right end;
//! - a container that cannot scroll on an axis has a track and no thumb.
//!
//! Overlay indicators are not shown in a frame at rest, so only reserved gutters get
//! indicators. `scrollbarInset*` moves a track in from the edges of its scroll area (UIKit
//! `scrollIndicatorInsets`, AppKit `scrollerInsets`).

use serde::{Deserialize, Serialize};

use super::{Area, ScrollPosition};
use crate::BoxNode;

/// A rectangle relative to the border box of its scroll container.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct IndicatorRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// One scroll indicator: its track and, when the axis scrolls, its thumb.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrollIndicator {
    pub track: IndicatorRect,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb: Option<IndicatorRect>,
    /// Whether the track's content side is its left (vertical) or top (horizontal) edge.
    pub content_before: bool,
}

/// The classic scroll indicators of a scroll container.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrollIndicators {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical: Option<ScrollIndicator>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub horizontal: Option<ScrollIndicator>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner: Option<IndicatorRect>,
}

const MIN_THUMB: f64 = 20.0;
const MIN_DRAWN_THUMB: f64 = 18.0;
const THUMB_END_INSET: f64 = 3.0;

/// What a scroll container asks of its indicators.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::engine) struct IndicatorStyle {
    /// Whether the vertical, then the horizontal overflow is `scroll` or `auto`.
    pub(in crate::engine) bars: [bool; 2],
    pub(in crate::engine) thin: bool,
    pub(in crate::engine) rtl: bool,
    /// `scrollbarInset*`, top, right, bottom and left.
    pub(in crate::engine) insets: [f64; 4],
}

/// The indicators of `node`, scrolled by `offset` over the scrollable overflow `extent`.
pub(super) fn of(
    node: &BoxNode,
    style: IndicatorStyle,
    offset: ScrollPosition,
    extent: Area,
) -> Option<ScrollIndicators> {
    let gutter = node.scrollbar;
    let port = Area::scrollport(node);
    let (border, [width, height]) = (node.border, [node.width, node.height]);
    let [top, right, bottom, left] = style.insets;
    let vertical_thickness = gutter.left.max(gutter.right);
    let horizontal_thickness = gutter.top.max(gutter.bottom);
    let vertical = (style.bars[0] && vertical_thickness > 0.0).then(|| {
        let before = gutter.left > 0.0;
        let x = if before {
            border.left + left
        } else {
            width - border.right - vertical_thickness - right
        };
        let (start, end) = (
            border.top + gutter.top + top,
            height - border.bottom - gutter.bottom - bottom,
        );
        let track = IndicatorRect {
            x,
            y: start,
            width: vertical_thickness,
            height: end - start,
        };
        let visible = port.bottom - port.top;
        let total = extent.bottom - extent.top;
        let thumb = thumb(track.height, visible, total, offset.y).map(|(at, length)| {
            let (across, wide) = cross(style.thin);
            IndicatorRect {
                x: x + across,
                y: start + at,
                width: wide,
                height: length,
            }
        });
        ScrollIndicator {
            track,
            thumb,
            content_before: !before,
        }
    });
    let horizontal = (style.bars[1] && horizontal_thickness > 0.0).then(|| {
        let before = gutter.top > 0.0;
        let y = if before {
            border.top + top
        } else {
            height - border.bottom - horizontal_thickness - bottom
        };
        let (start, end) = (
            border.left + gutter.left + left,
            width - border.right - gutter.right - right,
        );
        let track = IndicatorRect {
            x: start,
            y,
            width: end - start,
            height: horizontal_thickness,
        };
        let visible = port.right - port.left;
        let total = extent.right - extent.left;
        let thumb = thumb(track.width, visible, total, offset.x).map(|(at, length)| {
            let (across, tall) = cross(style.thin);
            let at = if style.rtl {
                track.width - at - length
            } else {
                at
            };
            IndicatorRect {
                x: start + at,
                y: y + across,
                width: length,
                height: tall,
            }
        });
        ScrollIndicator {
            track,
            thumb,
            content_before: !before,
        }
    });
    let corner = match (vertical, horizontal) {
        (Some(v), Some(h)) => Some(IndicatorRect {
            x: v.track.x,
            y: h.track.y,
            width: v.track.width,
            height: h.track.height,
        }),
        _ => None,
    };
    (vertical.is_some() || horizontal.is_some()).then_some(ScrollIndicators {
        vertical,
        horizontal,
        corner,
    })
}

/// Where the drawn thumb starts along a track of `track` pixels, and its length; none when
/// the content does not scroll.
fn thumb(track: f64, visible: f64, total: f64, offset: f64) -> Option<(f64, f64)> {
    if total <= visible + 0.5 || track <= 0.0 {
        return None;
    }
    let length = (track * visible / total).max(MIN_THUMB).min(track);
    let range = total - visible;
    let start = (track - length) * (offset / range).clamp(0.0, 1.0);
    let inset = ((length - MIN_DRAWN_THUMB) / 2.0).clamp(0.0, THUMB_END_INSET);
    Some((start + inset, length - 2.0 * inset))
}

/// How far from the bar's left or top edge the thumb starts, and its width.
fn cross(thin: bool) -> (f64, f64) {
    if thin { (3.0, 6.0) } else { (4.0, 8.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbs_follow_chrome_161() {
        // A 200px track over 200px of a 400px tall content, at the start.
        assert_eq!(thumb(200.0, 200.0, 400.0, 0.0), Some((3.0, 94.0)));
        // Scrolled 300 of 600 over 800px.
        assert_eq!(thumb(200.0, 200.0, 800.0, 300.0), Some((78.0, 44.0)));
        // A long content keeps the 20px rectangle and draws 18px of it.
        assert_eq!(thumb(200.0, 200.0, 4000.0, 0.0), Some((1.0, 18.0)));
        assert_eq!(thumb(200.0, 200.0, 200.0, 0.0), None);
        assert_eq!(cross(false), (4.0, 8.0));
        assert_eq!(cross(true), (3.0, 6.0));
    }
}

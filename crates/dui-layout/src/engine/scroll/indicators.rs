//! The classic scroll indicators of a scroll container in a still frame, as Chrome 161 on
//! macOS draws them with overlay scrollbars off: a track for each visible bar, a corner
//! where two tracks meet, and a thumb whose length and place follow the content.
//!
//! Measured in Chrome 161:
//! - the thumb's rectangle is as long as the track times the visible part of the content,
//!   at least 20px, and moves along the track by the scrolled fraction;
//! - it is drawn 3px shorter at each end, or less so that it stays at least 18px long, and
//!   across the bar it is 8px wide, 4px from the bar's left or top edge on either side of
//!   the box (6px wide for `scrollbarWidth: thin`, 3px from it in the 11px bar of macOS and
//!   2px in the 10px bar of Linux and Windows, Chrome 159), with fully rounded ends;
//! - in right-to-left text the horizontal thumb starts at the right end;
//! - a container that cannot scroll on an axis has a track and no thumb with `overflow: scroll`,
//!   and nothing with `auto`: the strip that `scrollbar-gutter: stable` keeps free there shows
//!   the background of the box, also on Linux and Windows (Chrome 159) and with
//!   `scrollbar-color`;
//! - with `stable both-edges` the bar is on the same side as without it.
//!
//! A bar of a `scrollbarThickness` of its own is an Android one: the thumb fills the bar from
//! side to side and end to end, and is at least twice as long as the bar is thick
//! (https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/com/android/internal/widget/ScrollBarUtils.java
//! `getThumbLength`, and `ScrollBarDrawable.drawThumb` beside it).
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

/// How a thumb lies across its bar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::engine) enum Across {
    #[default]
    Auto,
    Thin,
    /// The bar has a thickness of its own.
    Whole,
}

/// What a scroll container asks of its indicators.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::engine) struct IndicatorStyle {
    /// Whether the vertical, then the horizontal overflow is `scroll` or `auto`.
    pub(in crate::engine) bars: [bool; 2],
    /// Whether it is `scroll`, which shows a bar also where nothing scrolls.
    pub(in crate::engine) always: [bool; 2],
    pub(in crate::engine) across: Across,
    /// The chosen physical side when both inline gutters have space.
    pub(in crate::engine) vertical_left: bool,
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
    let vertical = vertical(node, style, offset, extent);
    let horizontal = horizontal(node, style, offset, extent);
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

fn vertical(
    node: &BoxNode,
    style: IndicatorStyle,
    offset: ScrollPosition,
    extent: Area,
) -> Option<ScrollIndicator> {
    let (gutter, border) = (node.scrollbar, node.border);
    let [top, right, bottom, left] = style.insets;
    let thickness = gutter.left.max(gutter.right);
    if !style.bars[0] || thickness <= 0.0 {
        return None;
    }
    let before = gutter.left > 0.0 && (gutter.right <= 0.0 || style.vertical_left);
    let start = border.top + gutter.top + top;
    let track = IndicatorRect {
        x: if before {
            border.left + left
        } else {
            node.width - border.right - thickness - right
        },
        y: start,
        width: thickness,
        height: node.height - border.bottom - gutter.bottom - bottom - start,
    };
    let port = Area::scrollport(node);
    let (visible, total) = (port.bottom - port.top, extent.bottom - extent.top);
    let thumb = thumb(
        (track.height, thickness),
        style.across,
        (visible, total),
        offset.y,
    )
    .map(|(at, length)| {
        let (across, wide) = cross(style.across, thickness);
        IndicatorRect {
            x: track.x + across,
            y: start + at,
            width: wide,
            height: length,
        }
    });
    if thumb.is_none() && !style.always[0] {
        return None;
    }
    Some(ScrollIndicator {
        track,
        thumb,
        content_before: !before,
    })
}

fn horizontal(
    node: &BoxNode,
    style: IndicatorStyle,
    offset: ScrollPosition,
    extent: Area,
) -> Option<ScrollIndicator> {
    let (gutter, border) = (node.scrollbar, node.border);
    let [top, right, bottom, left] = style.insets;
    let thickness = gutter.top.max(gutter.bottom);
    if !style.bars[1] || thickness <= 0.0 {
        return None;
    }
    let before = gutter.top > 0.0;
    let start = border.left + gutter.left + left;
    let track = IndicatorRect {
        x: start,
        y: if before {
            border.top + top
        } else {
            node.height - border.bottom - thickness - bottom
        },
        width: node.width - border.right - gutter.right - right - start,
        height: thickness,
    };
    let port = Area::scrollport(node);
    let (visible, total) = (port.right - port.left, extent.right - extent.left);
    let thumb = thumb(
        (track.width, thickness),
        style.across,
        (visible, total),
        offset.x,
    )
    .map(|(at, length)| {
        let (across, tall) = cross(style.across, thickness);
        let at = if style.rtl {
            track.width - at - length
        } else {
            at
        };
        IndicatorRect {
            x: start + at,
            y: track.y + across,
            width: length,
            height: tall,
        }
    });
    if thumb.is_none() && !style.always[1] {
        return None;
    }
    Some(ScrollIndicator {
        track,
        thumb,
        content_before: !before,
    })
}

/// Where the drawn thumb starts along a track of `track` pixels, and its length; none when
/// the content does not scroll.
fn thumb(
    (track, thickness): (f64, f64),
    across: Across,
    (visible, total): (f64, f64),
    offset: f64,
) -> Option<(f64, f64)> {
    if total <= visible + 0.5 || track <= 0.0 {
        return None;
    }
    let whole = across == Across::Whole;
    let least = if whole { thickness * 2.0 } else { MIN_THUMB };
    let length = (track * visible / total).max(least).min(track);
    let range = total - visible;
    let start = (track - length) * (offset / range).clamp(0.0, 1.0);
    if whole {
        return Some((start, length));
    }
    let inset = ((length - MIN_DRAWN_THUMB) / 2.0).clamp(0.0, THUMB_END_INSET);
    Some((start + inset, length - 2.0 * inset))
}

/// How far from the bar's left or top edge the thumb starts, and its width.
fn cross(across: Across, thickness: f64) -> (f64, f64) {
    match across {
        Across::Auto => (4.0, 8.0),
        Across::Thin => {
            let width = thickness.min(6.0);
            let space = thickness - width;
            ((space / 2.0).ceil().min(space), width)
        }
        Across::Whole => (0.0, thickness),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbs_follow_chrome_161() {
        let thumb =
            |visible, total, offset| thumb((200.0, 15.0), Across::Auto, (visible, total), offset);
        // A 200px track over 200px of a 400px tall content, at the start.
        assert_eq!(thumb(200.0, 400.0, 0.0), Some((3.0, 94.0)));
        // Scrolled 300 of 600 over 800px.
        assert_eq!(thumb(200.0, 800.0, 300.0), Some((78.0, 44.0)));
        // A long content keeps the 20px rectangle and draws 18px of it.
        assert_eq!(thumb(200.0, 4000.0, 0.0), Some((1.0, 18.0)));
        assert_eq!(thumb(200.0, 200.0, 0.0), None);
        assert_eq!(cross(Across::Auto, 15.0), (4.0, 8.0));
        assert_eq!(cross(Across::Thin, 11.0), (3.0, 6.0));
        assert_eq!(cross(Across::Thin, 10.0), (2.0, 6.0));
    }

    #[test]
    fn a_bar_of_its_own_thickness_is_filled_as_on_android() {
        let thumb = |total| thumb((200.0, 4.0), Across::Whole, (200.0, total), 0.0);
        assert_eq!(thumb(400.0), Some((0.0, 100.0)));
        assert_eq!(thumb(40000.0), Some((0.0, 8.0)));
        assert_eq!(cross(Across::Whole, 4.0), (0.0, 4.0));
    }
}

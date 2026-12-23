//! `pixelSnapping`. dui-layout marks each box with its value
//! ([`dui_layout::BoxNode::pixel_snapping`]); the device scale is known only here.
//!
//! - `round`: after the card is projected the painter moves the box's edges, and the origins
//!   and baselines of its text lines, to the nearest device pixels.
//! - `auto` and `half-down` leave the box where it is; [`super::style_values::frame`] and the
//!   overflow clips say to which pixel a half goes.
//! - `none`: the background and border cover the pixels at their edges in part
//!   ([`paint_split`]). In a zoomed card nearly every edge lies between two pixels, whatever
//!   the platform does, so the value counts only at the natural size.

use super::{
    group::fill_ring,
    radii::EllipticalRadii,
    style_values::{Rect, Values, keyword},
};
use crate::raster::{self, Place, Raster};
use dui_layout::{BoxNode, PixelSnapping, TextLineFragment};
use gpui::{Hsla, Rgba, Window};
use std::collections::BTreeMap;

/// Rounded areas are drawn on this part of a device pixel, far finer than a color can show.
const FINEST: f64 = 1.0 / 4096.0;

/// Whether `rect`, an area of `node`, has an edge between two device pixels that it covers in
/// part.
fn splits_pixels(node: &BoxNode, rect: Rect, device: f32) -> bool {
    /// Less of a pixel than a color of 8 bits can show.
    const LEAST: f32 = 1.0 / 512.0;
    let between = |at: gpui::Pixels| {
        let at = f32::from(at) * device;
        (at - at.round()).abs() > LEAST
    };
    node.pixel_snapping == PixelSnapping::None
        && [rect.left(), rect.top(), rect.right(), rect.bottom()]
            .into_iter()
            .any(between)
}

/// Fill the rounded `outer` area of `node` outside the rounded `inner` one, each pixel by the
/// share of it that lies there. GPUI draws its quads on whole pixels, so this is done on the
/// CPU. `false` when no edge lies between two pixels, so that a quad draws the same, and under
/// a transform, whose areas are never put on pixels.
pub(super) fn paint_split(
    node: &BoxNode,
    outer: (Rect, EllipticalRadii),
    inner: Option<(Rect, EllipticalRadii)>,
    ink: Hsla,
    window: &mut Window,
) -> bool {
    let device = window.scale_factor();
    let splits = |area: &(Rect, EllipticalRadii)| splits_pixels(node, area.0, device);
    if crate::transform::active() || !(splits(&outer) || inner.as_ref().is_some_and(splits)) {
        return false;
    }
    let (area, offset) = raster::local(outer.0, device);
    let inner = inner.map(|(rect, radii)| (rect - offset, radii));
    let color = Rgba::from(ink);
    let key = format!("split:{area:?}:{:?}:{inner:?}:{color:?}:{device}", outer.1);
    let place = Place {
        zoom: FINEST,
        ..Place::default()
    };
    raster::paint_cached(key, offset, window, || {
        let mut out = Raster::placed(area, device, place)?;
        let ink = raster::premultiply([color.r, color.g, color.b, color.a]);
        fill_ring(&mut out, (area, outer.1), inner, |pixel, share| {
            *pixel = ink.map(|value| value * share);
        });
        Some(out)
    })
    .is_some()
}

/// `edgeAntialiasing`: the top, right, bottom and left edges that are smoothed, or `None` when
/// the box leaves it to its platform.
fn smoothed(values: &Values) -> Option<[bool; 4]> {
    match keyword(values, "edgeAntialiasing")? {
        "auto" => None,
        listed => Some(
            ["top", "right", "bottom", "left"].map(|edge| listed.split(' ').any(|own| own == edge)),
        ),
    }
}

/// Puts the edges that `edgeAntialiasing` leaves rough on whole device pixels, and lets the
/// other ones cover theirs in part. Core Animation draws the pixels whose middle is between
/// two rough edges, so an edge on a middle goes up or left (measured with `CARenderer`).
pub(super) fn settle_edges(node: &mut BoxNode, styles: &BTreeMap<String, Values>, device: f64) {
    if device > 0.0
        && let Some([top, right, bottom, left]) = styles.get(&node.id).and_then(smoothed)
    {
        let edge = |at: f64, smooth: bool| {
            if smooth {
                at
            } else {
                (at * device - 0.5).ceil() / device
            }
        };
        let (from_x, from_y) = (edge(node.x, left), edge(node.y, top));
        let to_x = edge(node.x + node.width, right);
        let to_y = edge(node.y + node.height, bottom);
        for line in &mut node.text_lines {
            line.x += node.x - from_x;
            line.y += node.y - from_y;
            line.baseline += node.y - from_y;
        }
        (node.x, node.y) = (from_x, from_y);
        (node.width, node.height) = (to_x - from_x, to_y - from_y);
        node.pixel_snapping = if top || right || bottom || left {
            PixelSnapping::None
        } else {
            PixelSnapping::Auto
        };
    }
    for child in &mut node.children {
        settle_edges(child, styles, device);
    }
}

/// How far, in device pixels or points, a text may lie beside a whole one and still stand on
/// it. Sums and shares of a box carry less noise; a text a little wider than a whole number
/// is more than this beside its place.
const ON_PLACE: f64 = 1e-3;

/// Where a text of a box starts, from its place there: at the whole point before it with
/// `text-point`; with `text-pixel` at the next device pixel across and the one before down.
/// Android takes the width of a centered text for an even number of pixels, so the odd one
/// that is left over stands before the text, and an odd row under it.
fn start_of_text(snapping: PixelSnapping, device: f64, (x, y): (f64, f64)) -> Option<(f64, f64)> {
    let before = |at: f64| (at + ON_PLACE).floor();
    let after = |at: f64| (at - ON_PLACE).ceil();
    match snapping {
        PixelSnapping::TextPoint => Some((before(x), before(y))),
        PixelSnapping::TextPixel if device > 0.0 => {
            Some((after(x * device) / device, before(y * device) / device))
        }
        PixelSnapping::TextPixel
        | PixelSnapping::Auto
        | PixelSnapping::Round
        | PixelSnapping::HalfDown
        | PixelSnapping::None => None,
    }
}

/// Move the lines of a box together, so that the text they are starts where the box says.
fn settle_text(node: &mut BoxNode, device: f64) {
    let least = |at: fn(&TextLineFragment) -> f64| node.text_lines.iter().map(at).reduce(f64::min);
    let (Some(x), Some(y)) = (least(|line| line.x), least(|line| line.y)) else {
        return;
    };
    let (x, y) = (node.x + x, node.y + y);
    let Some((to_x, to_y)) = start_of_text(node.pixel_snapping, device, (x, y)) else {
        return;
    };
    for line in &mut node.text_lines {
        line.x += to_x - x;
        line.y += to_y - y;
        line.baseline += to_y - y;
    }
}

/// Snap the marked boxes of a projected tree, `device` pixels to a point. `zoomed` when the
/// card is not drawn at its natural size.
pub(super) fn apply(node: &mut BoxNode, device: f64, zoomed: bool) {
    if zoomed && node.pixel_snapping == PixelSnapping::None {
        node.pixel_snapping = PixelSnapping::Auto;
    }
    if node.pixel_snapping == PixelSnapping::Round && device > 0.0 {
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
    settle_text(node, device);
    for child in &mut node.children {
        apply(child, device, zoomed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(snapping: PixelSnapping) -> BoxNode {
        let mut value = serde_json::from_value::<BoxNode>(serde_json::json!({
            "id": "b", "kind": "element", "x": 10.3, "y": 20.7, "width": 30.4, "height": 9.9,
        }))
        .expect("box");
        value.pixel_snapping = snapping;
        value
    }

    #[test]
    fn only_the_listed_edges_cover_a_part_of_their_pixels() {
        // Core Animation covers the columns 10 to 20 of a box from 10.3 to 20.6 when no edge
        // is smoothed, and a share of 0.7 of column 10 when the left one is.
        let settled = |edges: &str| {
            let mut settled = node(PixelSnapping::Auto);
            (settled.x, settled.y) = (10.3, 10.3);
            (settled.width, settled.height) = (10.3, 10.3);
            let value = crate::RValue::Keyword(edges.into());
            let values = Values::from([("edgeAntialiasing".into(), value)]);
            settle_edges(&mut settled, &[("b".to_owned(), values)].into(), 1.0);
            settled
        };
        let rough = settled("none");
        assert_eq!((rough.x, rough.width), (10.0, 11.0));
        assert_eq!((rough.y, rough.height), (10.0, 11.0));
        assert_eq!(rough.pixel_snapping, PixelSnapping::Auto);
        let left = settled("left");
        assert_eq!((left.x, left.y, left.height), (10.3, 10.0, 11.0));
        assert!((left.x + left.width - 21.0).abs() < 1e-9);
        assert_eq!(left.pixel_snapping, PixelSnapping::None);
    }

    #[test]
    fn a_text_starts_at_a_whole_point_or_pixel() {
        let mut centered = node(PixelSnapping::TextPoint);
        let style = serde_json::json!({"font": {"family": "sans-serif", "size": 10.0, "weight": 400.0, "italic": false, "letterSpacing": 0.0}, "whiteSpace": "normal", "overflowWrap": "normal"});
        centered.text_lines = serde_json::from_value(serde_json::json!([
            {"line": 0, "text": "one", "x": 5.2, "y": 0.8, "width": 9.0, "height": 4.0, "baseline": 3.9, "style": style},
            {"line": 1, "text": "longer", "x": 1.0, "y": 4.8, "width": 17.4, "height": 4.0, "baseline": 7.9, "style": style},
        ]))
        .expect("lines");
        apply(&mut centered, 1.0, false);
        assert_eq!((centered.x, centered.y), (10.3, 20.7));
        let near = |found: f64, wanted: f64| assert!((found - wanted).abs() < 1e-9, "{found}");
        let lines = &centered.text_lines;
        // The longer line starts at 11.3 and goes to 11; the shorter one keeps its distance.
        near(centered.x + lines[1].x, 11.0);
        near(centered.x + lines[0].x, 15.2);
        near(centered.y + lines[0].y, 21.0);
        near(centered.y + lines[0].baseline, 24.1);
        near(centered.y + lines[1].y, 25.0);
        let mut pixels = node(PixelSnapping::TextPixel);
        pixels.text_lines = centered.text_lines.clone();
        (pixels.x, pixels.y) = (10.9, 21.4);
        apply(&mut pixels, 2.0, false);
        // 11.6 across goes to 12 and 21.7 down to 21.5, with two pixels for a point.
        near(pixels.x + pixels.text_lines[1].x, 12.0);
        near(pixels.y + pixels.text_lines[0].y, 21.5);
    }

    #[test]
    fn marked_edges_go_on_whole_device_pixels() {
        let mut snapped = node(PixelSnapping::Round);
        apply(&mut snapped, 2.0, false);
        assert_eq!(
            (snapped.x, snapped.y, snapped.width, snapped.height),
            (10.5, 20.5, 30.0, 10.0)
        );
        for other in [
            PixelSnapping::Auto,
            PixelSnapping::HalfDown,
            PixelSnapping::None,
        ] {
            let mut free = node(other);
            apply(&mut free, 2.0, false);
            assert_eq!((free.x, free.width), (10.3, 30.4));
        }
    }

    #[test]
    fn a_zoomed_card_splits_no_pixels() {
        for (zoomed, expected) in [(false, PixelSnapping::None), (true, PixelSnapping::Auto)] {
            let mut free = node(PixelSnapping::None);
            apply(&mut free, 2.0, zoomed);
            assert_eq!(free.pixel_snapping, expected);
        }
    }

    #[test]
    fn only_free_edges_split_a_pixel() {
        let at = |x: f32| Rect {
            origin: gpui::point(gpui::px(x), gpui::px(2.0)),
            size: gpui::size(gpui::px(4.0), gpui::px(1.0)),
        };
        assert!(splits_pixels(&node(PixelSnapping::None), at(7.5), 1.0));
        assert!(!splits_pixels(&node(PixelSnapping::None), at(7.5), 2.0));
        assert!(!splits_pixels(&node(PixelSnapping::Auto), at(7.5), 1.0));
    }
}

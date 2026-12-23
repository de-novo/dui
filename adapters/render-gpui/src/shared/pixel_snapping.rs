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

use super::{group::fill_ring, radii::EllipticalRadii, style_values::Rect};
use crate::raster::{self, Place, Raster};
use dui_layout::{BoxNode, PixelSnapping};
use gpui::{Hsla, Rgba, Window};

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

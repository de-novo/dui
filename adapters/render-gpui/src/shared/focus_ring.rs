//! The ring around the element with the focus: `outline-style: auto`.
//!
//! CSS UI 4 §4.3 leaves the ring to the user agent. Chrome draws a line of two CSS pixels in
//! the outline color over the edge of the box, whatever the outline width says, and a line of
//! one pixel around it that keeps it apart from the page. The numbers are measured from
//! pictures of Chrome enlarged eight times.

use super::{
    background::quad,
    continuous_corner,
    painter::SharedPainter,
    radii::EllipticalRadii,
    style_values::{Rect, Values, color_value, with_opacity},
};
use crate::hsla;
use dui_layout::{BoxNode, controls::InputKind};
use gpui::{Corners, Edges, Hsla, Window, point, px};

const RING: f32 = 2.0;
const HALO: f32 = 1.0;
/// The least radius of the middle of the ring.
const LEAST_RADIUS: f32 = 3.0;
/// That radius around a control with its native look.
const CONTROL_RADIUS: f32 = 2.0;
const LIGHT_HALO: u32 = 0xffffffff;
const DARK_HALO: u32 = 0x101010ff;

/// How far the middle of the ring is outside the box, and its radius, in CSS pixels.
fn middle(offset: f32, radius: f32, bordered: bool, native: Option<f32>) -> (f32, f32) {
    // The ring of a box with a line on every side starts at the outer edge of the line.
    let offset = if bordered { offset - 1.0 } else { offset };
    let radius = if radius > 0.0 { radius + offset } else { 0.0 };
    (offset, native.unwrap_or(radius.max(LEAST_RADIUS)))
}

impl SharedPainter<'_> {
    pub(super) fn paint_focus_ring(
        &self,
        node: &BoxNode,
        (values, rect, radii): (&Values, Rect, EllipticalRadii),
        opacity: f32,
        window: &mut Window,
    ) {
        let unit = self.css_pixel(&node.id);
        let border = node.border;
        let bordered = [border.top, border.right, border.bottom, border.left]
            .into_iter()
            .all(|width| width as f32 >= unit);
        let native = self
            .native(node, values)
            .and_then(super::native_controls::kind)
            .and_then(|kind| match kind {
                super::native_controls::Kind::Input(InputKind::Radio) => {
                    Some(f32::from(rect.size.width.min(rect.size.height)) / unit / 2.0 + 2.0)
                }
                super::native_controls::Kind::Input(InputKind::Range) => None,
                _ => Some(CONTROL_RADIUS),
            });
        let offset =
            super::style_values::length_px_value(values, "outlineOffset").unwrap_or(0.0) / unit;
        let corners = [
            radii.top_left,
            radii.top_right,
            radii.bottom_right,
            radii.bottom_left,
        ]
        .map(continuous_corner::plain)
        .map(|corner| {
            let radius = corner.horizontal.min(corner.vertical) / unit;
            middle(offset, radius, bordered, native)
        });
        let outside = corners[0].0;
        let halo = if self.dark(&node.id) {
            DARK_HALO
        } else {
            LIGHT_HALO
        };
        // The style sheet of the browser gives the element with the focus the color of the
        // ring. Without a color the ring has the color of the text.
        let ring = color_value(values, "outlineColor")
            .or_else(|| color_value(values, "color"))
            .unwrap_or(0x000000ff);
        let mut line = |width: f32, reach: f32, color: u32| {
            let area = rect.dilate(px((outside + reach) * unit));
            if area.is_empty() {
                return;
            }
            let ink = with_opacity(hsla(color), opacity);
            let half = f32::from(area.size.width.min(area.size.height)) / 2.0;
            if corners
                .iter()
                .any(|(_, radius)| (radius + reach) * unit > half)
            {
                // A quad keeps the radii of its corners under half its side.
                let edge = |area: Rect, reach: f32| {
                    let sides = [
                        area.origin.x,
                        area.origin.y,
                        area.size.width,
                        area.size.height,
                    ]
                    .map(|side| f64::from(f32::from(side)));
                    let radii = corners.map(|(_, radius)| {
                        let radius = f64::from((radius + reach).max(0.0) * unit);
                        (radius, radius)
                    });
                    crate::transform::rounded_polygon(sides.into(), radii)
                        .into_iter()
                        .map(|(x, y)| point(px(x as f32), px(y as f32)))
                        .collect()
                };
                let inside = edge(area.dilate(px(-width * unit)), reach - width);
                let contours = [edge(area, reach), super::native_controls::hole(inside)];
                super::borders::fill_polygons(&contours, ink, window);
                return;
            }
            let [top_left, top_right, bottom_right, bottom_left] =
                corners.map(|(_, radius)| px((radius + reach) * unit));
            let corners = Corners {
                top_left,
                top_right,
                bottom_right,
                bottom_left,
            };
            let mut line = quad(area, corners, Hsla::transparent_black());
            line.border_widths = Edges::all(px(width * unit));
            line.border_color = ink;
            crate::transform::paint_quad(window, line, None);
        };
        line(HALO, RING / 2.0 + HALO, halo);
        line(RING, RING / 2.0, ring);
    }
}

#[cfg(test)]
mod tests {
    use super::middle;

    #[test]
    fn the_ring_lies_where_chrome_draws_it() {
        // A plain box: over its edge, with a radius of three pixels.
        assert_eq!(middle(0.0, 0.0, false, None), (0.0, 3.0));
        assert_eq!(middle(6.0, 0.0, false, None), (6.0, 3.0));
        assert_eq!(middle(0.0, 1.0, false, None), (0.0, 3.0));
        assert_eq!(middle(4.0, 2.0, false, None), (4.0, 6.0));
        // A box with a border on every side: one pixel further in.
        assert_eq!(middle(0.0, 5.0, true, None), (-1.0, 4.0));
        assert_eq!(middle(4.0, 5.0, true, None), (3.0, 8.0));
        // A text field and a check box with their native look.
        assert_eq!(middle(0.0, 0.0, true, Some(2.0)), (-1.0, 2.0));
        assert_eq!(middle(2.0, 0.0, false, Some(2.0)), (2.0, 2.0));
    }
}

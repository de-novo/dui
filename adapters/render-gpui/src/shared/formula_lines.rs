//! The lines that belong to a formula, such as the bar of a fraction. dui-layout places them;
//! they have the text color of their box and are only drawn when it is visible (MathML Core
//! §3.3.2).

use super::{
    painter::{SharedPainter, hidden},
    style_values::{color_value, with_opacity},
};
use crate::hsla;
use dui_layout::{BoxArea, BoxNode};
use gpui::{Bounds, Corners, Pixels, Window, point, px, size};

const BLACK: u32 = 0x000000ff;

/// The whole device pixels of a line. Chrome rounds the middle and the thickness and strokes
/// the line there, never thinner than a pixel.
fn on_pixels(area: &BoxArea, (x, y): (f64, f64), device: f64) -> Bounds<Pixels> {
    let snapped = |at: f64| (at * device).round();
    let middle = y + area.y + area.height / 2.0;
    let thickness = (snapped(middle + area.height) - snapped(middle)).max(1.0);
    let top = snapped(middle) - (thickness / 2.0).floor();
    let (left, right) = (snapped(x + area.x), snapped(x + area.x + area.width));
    let length = |pixels: f64| px((pixels / device) as f32);
    Bounds::new(
        point(length(left), length(top)),
        size(length(right - left), length(thickness)),
    )
}

impl SharedPainter<'_> {
    pub(super) fn paint_formula_lines(&self, node: &BoxNode, opacity: f32, window: &mut Window) {
        if node.formula_lines.is_empty() {
            return;
        }
        let values = self.values(node);
        if hidden(&values) {
            return;
        }
        let color = color_value(&values, "color").unwrap_or(BLACK);
        let ink = with_opacity(hsla(color), opacity);
        for line in &node.formula_lines {
            let area = if crate::transform::active() {
                Bounds::new(
                    point(px((node.x + line.x) as f32), px((node.y + line.y) as f32)),
                    size(px(line.width as f32), px(line.height as f32)),
                )
            } else {
                let device = f64::from(window.scale_factor());
                on_pixels(line, (node.x, node.y), device)
            };
            crate::transform::fill_rect(window, area, Corners::default(), ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first and the last row of a line in Chrome 161, by its middle and its thickness.
    #[test]
    fn a_line_is_stroked_around_its_rounded_middle() {
        for (middle, height, first, last) in [
            (2.91, 1.36, 3.0, 3.0),
            (3.16, 1.36, 2.0, 3.0),
            (3.53, 1.36, 4.0, 4.0),
            (14.59, 6.8, 12.0, 17.0),
            (14.72, 6.8, 12.0, 18.0),
            (62.7, 0.2, 63.0, 63.0),
        ] {
            let line = BoxArea {
                x: 0.4,
                y: middle - height / 2.0 - 1.0,
                width: 10.2,
                height,
            };
            let area = on_pixels(&line, (0.0, 1.0), 1.0);
            let bottom = area.origin.y + area.size.height - px(1.0);
            assert_eq!((area.origin.y, bottom), (px(first), px(last)), "{middle}");
            assert_eq!((area.origin.x, area.size.width), (px(0.0), px(11.0)));
        }
    }
}

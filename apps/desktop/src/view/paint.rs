//! What the canvases behind the cards paint.
use gpui_kit::{Bounds, Hsla, PathBuilder, Pixels, Window, point, px};

/// The gap between the dots behind the cards.
pub(super) const DOT_GAP: f32 = 20.0;
const DOT_SIDE: f32 = 1.4;

/// A grid of small dots over `bounds`, with its first dot at `first`.
pub(super) fn paint_dots(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    first: (f32, f32),
    color: Hsla,
) {
    let (left, top) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let mut x = first.0;
    while x < width {
        let mut y = first.1;
        while y < height {
            let mut dot = PathBuilder::fill();
            let corner = |dx: f32, dy: f32| point(px(left + x + dx), px(top + y + dy));
            let corners = [
                corner(0.0, 0.0),
                corner(DOT_SIDE, 0.0),
                corner(DOT_SIDE, DOT_SIDE),
                corner(0.0, DOT_SIDE),
            ];
            dot.add_polygon(&corners, true);
            if let Ok(path) = dot.build() {
                window.paint_path(path, color);
            }
            y += DOT_GAP;
        }
        x += DOT_GAP;
    }
}

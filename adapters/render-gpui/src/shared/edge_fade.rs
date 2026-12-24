//! The fade `dui-layout` gives a scroll container toward the edges it can scroll past
//! (`scrollEdgeEffect`, [`dui_layout::EdgeFade`]), drawn on the CPU group of the box.
//!
//! As Android's fading edge does, each faded edge multiplies the content of the box by the
//! distance from that edge over the fade length, inside the faded area only; the edges
//! multiply together. The box's own background, border and shadow do not fade: the group
//! draws them before the faded content. The painter does not decide where or how far: layout does.

use super::style_values::Rect;
use crate::raster::Raster;
use dui_layout::EdgeFade;

/// Fade `raster`, the content of the box with border box `border_box`, painted at `scale`
/// device-independent pixels per layout pixel.
pub(super) fn apply(raster: &mut Raster, fade: &EdgeFade, border_box: Rect, scale: f32) {
    let k = f64::from(scale);
    let left = f64::from(f32::from(border_box.origin.x)) + fade.area.x * k;
    let top = f64::from(f32::from(border_box.origin.y)) + fade.area.y * k;
    let (right, bottom) = (left + fade.area.width * k, top + fade.area.height * k);
    let lengths = [fade.top * k, fade.right * k, fade.bottom * k, fade.left * k];
    let width = raster.width.max(1);
    for index in 0..raster.pixels.len() {
        let (x, y) = raster.centre(index as i32 % width, index as i32 / width);
        let (x, y) = (f64::from(x), f64::from(y));
        if x < left || x > right || y < top || y > bottom {
            continue;
        }
        let distances = [y - top, right - x, bottom - y, x - left];
        let coverage: f64 = distances
            .iter()
            .zip(lengths)
            .filter(|(_, length)| *length > 0.0)
            .map(|(distance, length)| (distance / length).clamp(0.0, 1.0))
            .product();
        if coverage < 1.0 {
            raster.pixels[index] = raster.pixels[index].map(|value| value * coverage as f32);
        }
    }
}

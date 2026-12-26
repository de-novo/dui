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
    let clips = [fade.top, fade.right, fade.bottom, fade.left];
    let lengths = fade.gradients.unwrap_or(clips).map(|v| v * k);
    let clips = clips.map(|v| v * k);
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
            .copied()
            .zip(clips)
            .zip(lengths)
            .filter(|((distance, clip), length)| distance < clip && *length > 0.)
            .map(|((distance, _), length)| (distance / length).clamp(0.0, 1.0))
            .product();
        if coverage < 1.0 {
            raster.pixels[index] = masked(raster.pixels[index], coverage);
        }
    }
}

// The isolated fade mask and the premultiplied layer each have eight
// bits per component. Round each before compositing over the background.
fn masked(pixel: [f32; 4], coverage: f64) -> [f32; 4] {
    let alpha = (coverage * 255.0).round() as f32;
    pixel.map(|v| (v * alpha).round() / 255.0)
}

#[cfg(test)]
mod tests {
    use super::masked;

    #[test]
    fn mask_and_layer_are_quantized_before_compositing() {
        let ink = [32., 64., 128., 255.].map(|c| c / 255.);
        let over_white = |distance: f64, length: f64| {
            let [r, g, b, a] = masked(ink, distance / length);
            [r, g, b].map(|c| ((c + 1. - a) * 255.).round() as u8)
        };
        assert_eq!(over_white(0.5, 24.), [251, 251, 253]);
        assert_eq!(over_white(23.5, 24.), [36, 68, 130]);
        assert_eq!(over_white(0.5, 48.), [252, 253, 254]);
        assert_eq!(masked([0.; 4], 0.5), [0.; 4]);
    }
}

//! The fade `dui-layout` gives a scroll container toward the edges it can scroll past
//! (`scrollEdgeEffect`, [`dui_layout::EdgeFade`]), drawn on the CPU group of the box.
//!
//! As Android's fading edge does, each faded edge multiplies what the box draws by the
//! distance from that edge over the fade length, inside the faded area only; the edges
//! multiply together. The painter does not decide where or how far: layout does.

use super::style_values::{Rect, Values};
use crate::{RValue, raster::Raster};
use dui_layout::EdgeFade;

/// Why a box with an edge fade is not drawn by it.
const OWN_DECORATION: &str =
    "scrollEdgeEffect: the box's own background, border or shadow would fade with its content";

/// Whether the fade can be drawn: Android draws the box's background before its fading
/// edges, but the CPU group fades everything the box draws.
pub(crate) fn support(values: &Values) -> Result<(), &'static str> {
    let shown = |property: &str| match values.get(property) {
        None => false,
        Some(RValue::Color(color)) => color & 0xff != 0,
        Some(RValue::Length(crate::LengthValue::Px(width))) => *width > 0.0,
        Some(_) => true,
    };
    let decorated = ["background", "fillLayers", "boxShadow"]
        .into_iter()
        .any(shown)
        || [
            "borderTopWidth",
            "borderRightWidth",
            "borderBottomWidth",
            "borderLeftWidth",
        ]
        .into_iter()
        .any(shown);
    if decorated {
        Err(OWN_DECORATION)
    } else {
        Ok(())
    }
}

/// Fade `raster`, the group of the box with border box `border_box`, painted at `scale`
/// device-independent pixels per layout pixel.
pub(super) fn apply(raster: &mut Raster, fade: &EdgeFade, border_box: Rect, scale: f32) {
    let k = f64::from(scale);
    let left = f64::from(f32::from(border_box.origin.x)) + fade.area.x * k;
    let top = f64::from(f32::from(border_box.origin.y)) + fade.area.y * k;
    let (right, bottom) = (left + fade.area.width * k, top + fade.area.height * k);
    let lengths = [fade.top * k, fade.right * k, fade.bottom * k, fade.left * k];
    let per_device = f64::from(raster.scale);
    let width = raster.width.max(1);
    for (index, pixel) in raster.pixels.iter_mut().enumerate() {
        let (column, row) = (index as i32 % width, index as i32 / width);
        let x = (f64::from(raster.left + column) + 0.5) / per_device;
        let y = (f64::from(raster.top + row) + 0.5) / per_device;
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
            *pixel = pixel.map(|value| value * coverage as f32);
        }
    }
}

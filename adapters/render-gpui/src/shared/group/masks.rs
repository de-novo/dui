//! Masks of an effect group: mask layers and a mask border (CSS Masking 1 §§6-7), and a
//! reflection with its own mask, which the box's mask then covers too.

use super::super::{Rect, Values};
use super::{Drawer, over_into, work};
use crate::RValue;
use crate::effects;
use crate::raster::Raster;
use gpui::{Bounds, point, px};
use serde_json::Value;

impl Drawer<'_, '_> {
    /// `filtered` over its reflection in `value`, both in one raster. The reflection's mask
    /// lies over the unflipped border box; the masked box is then mirrored, so the mask's
    /// far edge ends up next to the box.
    pub(super) fn reflected(
        &self,
        out: &Raster,
        filtered: Raster,
        value: &Value,
        border_box: Rect,
        widths: [f32; 4],
    ) -> Option<Raster> {
        let env = self.painter.env;
        let axis = mirror(value, border_box, env, self.painter.scale)?;
        let before = filtered.bounds();
        let image = mirrored(before, axis);
        let mut both = work(out, before.union(&image))?;
        if let Some(mut reflected) = work(out, image) {
            let masked = match value.get("mask") {
                Some(mask) => {
                    let mut masked = Raster {
                        pixels: filtered.pixels.clone(),
                        ..filtered
                    };
                    let coverage = self.in_model(&mut masked, border_box, |raster, rect| {
                        super::super::border_image::cpu::coverage(raster, mask, rect, widths, env)
                    })?;
                    for (pixel, coverage) in masked.pixels.iter_mut().zip(coverage) {
                        *pixel = pixel.map(|value| value * coverage);
                    }
                    Some(masked)
                }
                None => None,
            };
            reflect_into(&mut reflected, masked.as_ref().unwrap_or(&filtered), axis);
            over_into(&mut both, &reflected, 1.0);
        }
        over_into(&mut both, &filtered, 1.0);
        Some(both)
    }

    /// Applies the mask layers and the mask border of `raw` to `filtered`. An unclipped
    /// mask does not reach the reflection: it masks the box, whose raster covered `before`.
    pub(super) fn masked(
        &self,
        filtered: &mut Raster,
        raw: &Values,
        border_box: Rect,
        widths: [f32; 4],
        before: Rect,
    ) -> Option<()> {
        let env = self.painter.env;
        if !effects::layers(raw, "maskLayers").is_empty() {
            let coverage = self.in_model(filtered, border_box, |raster, rect| {
                effects::mask(raster, rect, raw, env)
            })?;
            let (left, top, width) = (filtered.left, filtered.top, filtered.width);
            let scale = filtered.scale;
            for (index, (pixel, coverage)) in filtered.pixels.iter_mut().zip(coverage).enumerate() {
                let (column, row) = (index as i32 % width, index as i32 / width);
                let (x, y) = (
                    (left + column) as f32 / scale + 0.5 / scale,
                    (top + row) as f32 / scale + 0.5 / scale,
                );
                let inside = before.contains(&point(px(x), px(y)));
                *pixel = pixel.map(|value| if inside { value * coverage } else { 0.0 });
            }
        }
        if let Some(value) = mask_border(raw) {
            let coverage = self.in_model(filtered, border_box, |raster, rect| {
                super::super::border_image::cpu::coverage(raster, value, rect, widths, env)
            })?;
            for (pixel, coverage) in filtered.pixels.iter_mut().zip(coverage) {
                *pixel = pixel.map(|value| value * coverage);
            }
        }
        Some(())
    }
}

/// The box's mask border, a nine-slice value.
pub(super) fn mask_border(values: &Values) -> Option<&Value> {
    match values.get("maskBorder") {
        Some(RValue::NineSlice(value)) => Some(value),
        _ => None,
    }
}

/// The box's reflection value.
pub(super) fn reflection(values: &Values) -> Option<&Value> {
    match values.get("reflection") {
        Some(RValue::FillLayers(value)) if value.get("direction").is_some() => Some(value),
        _ => None,
    }
}

/// The reflection of a border box `frame`: whether it flips vertically, and the sum of a
/// point's coordinate and its mirror image along that axis. The reflection is the box
/// flipped across its side and moved `offset` further out; a percentage offset is of the
/// box's size along that axis. `scale` is screen pixels per model pixel.
pub(super) fn mirror(
    value: &Value,
    frame: Rect,
    env: &crate::RenderEnv,
    scale: f32,
) -> Option<(bool, f32)> {
    let direction = value.get("direction")?.as_str()?;
    let vertical = matches!(direction, "above" | "below");
    let length = f32::from(if vertical {
        frame.size.height
    } else {
        frame.size.width
    });
    let offset = crate::fill_length_px(value.get("offset"), length / scale, env) * scale;
    let (top, bottom) = (f32::from(frame.top()), f32::from(frame.bottom()));
    let (left, right) = (f32::from(frame.left()), f32::from(frame.right()));
    Some(match direction {
        "below" => (true, 2.0 * bottom + offset),
        "above" => (true, 2.0 * top - offset),
        "right" => (false, 2.0 * right + offset),
        "left" => (false, 2.0 * left - offset),
        _ => return None,
    })
}

/// `rect` seen in the mirror.
pub(super) fn mirrored(rect: Rect, (vertical, sum): (bool, f32)) -> Rect {
    if vertical {
        Bounds {
            origin: point(rect.origin.x, px(sum) - rect.bottom()),
            size: rect.size,
        }
    } else {
        Bounds {
            origin: point(px(sum) - rect.right(), rect.origin.y),
            size: rect.size,
        }
    }
}

/// Fills `out` with `source` seen in the mirror `axis`.
pub(super) fn reflect_into(out: &mut Raster, source: &Raster, (vertical, sum): (bool, f32)) {
    for row in 0..out.height {
        for column in 0..out.width {
            let (x, y) = out.centre(column, row);
            let (x, y) = if vertical { (x, sum - y) } else { (sum - x, y) };
            let from_column = (x * source.scale).floor() as i32 - source.left;
            let from_row = (y * source.scale).floor() as i32 - source.top;
            if from_column >= 0
                && from_row >= 0
                && from_column < source.width
                && from_row < source.height
            {
                out.pixels[(row * out.width + column) as usize] =
                    source.pixels[(from_row * source.width + from_column) as usize];
            }
        }
    }
}

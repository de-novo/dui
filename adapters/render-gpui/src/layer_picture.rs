//! What a fill layer says about its own picture: how many of its pixels stand on one length
//! unit, and the color filters it goes through before it mixes with what is below.

use crate::{
    RenderEnv,
    color_filter::{self, Step},
    vector_image::Natural,
};
use gpui::{RenderImage, Window};
use serde_json::Value;
use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

/// Red, green, blue and alpha of the result from those of a pixel and a constant 1, all
/// straight and from 0 to 1.
type Matrix = [[f32; 5]; 4];

const UNREAD: &str = "the filter of a background picture has a step the painter cannot read";

/// The natural size of a layer's picture in length units.
pub(crate) fn natural(layer: &Value, env: &RenderEnv) -> Option<Natural> {
    let natural = crate::raster::intrinsic(layer.get("paint")?, env)?;
    let resolution = layer.get("resolution").and_then(Value::as_f64);
    let resolution = resolution.filter(|n| *n > 0.0).unwrap_or(1.0) as f32;
    let (width, height) = natural.size;
    Some(Natural {
        size: (width / resolution, height / resolution),
        ..natural
    })
}

/// The steps of a layer's filter. Each result stays between 0 and 1 before the next step.
fn matrices(layer: &Value) -> Option<Vec<Matrix>> {
    let Some(operations) = layer.get("filter").and_then(Value::as_array) else {
        return Some(Vec::new());
    };
    let whole = |[r, g, b, offset]: [f32; 4]| [r, g, b, 0.0, offset];
    let read = |operation: &Value| -> Option<Matrix> {
        if let Some(values) = operation.get("values").and_then(Value::as_array) {
            let values: Vec<f32> = values
                .iter()
                .map(|value| value.as_f64().map(|value| value as f32))
                .collect::<Option<_>>()?;
            let mut matrix = [[0.0; 5]; 4];
            for (row, values) in matrix.iter_mut().zip(values.as_chunks::<5>().0) {
                row.copy_from_slice(values);
            }
            return (values.len() == 20).then_some(matrix);
        }
        let list = serde_json::json!({ "operations": [operation] });
        match color_filter::steps(&list, |_| None)?.as_slice() {
            [Step::Color(color)] => {
                let [red, green, blue] = color.0.map(whole);
                Some([red, green, blue, [0.0, 0.0, 0.0, 1.0, 0.0]])
            }
            [Step::Opacity(amount)] => {
                let mut fade = [[0.0; 5]; 4];
                for (at, share) in [1.0, 1.0, 1.0, *amount].into_iter().enumerate() {
                    fade[at][at] = share;
                }
                Some(fade)
            }
            _ => None,
        }
    };
    operations.iter().map(read).collect()
}

/// Why the picture of a layer is not drawn as the layer says.
pub(crate) fn unsupported(layer: &Value) -> Option<&'static str> {
    matrices(layer).is_none().then_some(UNREAD)
}

/// Straight BGRA bytes through the filter of the layer.
pub(crate) fn filter_layer(layer: &Value, bytes: &mut [u8]) {
    let matrices = matrices(layer).unwrap_or_default();
    if matrices.is_empty() {
        return;
    }
    for pixel in bytes.as_chunks_mut::<4>().0 {
        let [blue, green, red, alpha] = pixel.map(|byte| f32::from(byte) / 255.0);
        let mut color = [red, green, blue, alpha];
        for matrix in &matrices {
            color = matrix.map(|[r, g, b, a, offset]| {
                let [red, green, blue, alpha] = color;
                (r * red + g * green + b * blue + a * alpha + offset).clamp(0.0, 1.0)
            });
        }
        let [red, green, blue, alpha] = color;
        *pixel = [blue, green, red, alpha].map(|value| (value * 255.0).round() as u8);
    }
}

type Filtered = BTreeMap<(usize, String), (Arc<RenderImage>, Arc<RenderImage>)>;

thread_local! {
    /// Filtered pictures by source and filter. Each entry keeps its source, so its address
    /// stays its own.
    static FILTERED: RefCell<Filtered> = const { RefCell::new(BTreeMap::new()) };
}
const FILTERED_PICTURES: usize = 32;

/// The picture of a layer through its filter: the same image each time, so caches further on
/// find it again.
pub(crate) fn filtered(
    layer: &Value,
    image: Arc<RenderImage>,
    window: &mut Window,
) -> Option<Arc<RenderImage>> {
    let Some(filter) = layer.get("filter") else {
        return Some(image);
    };
    let key = (Arc::as_ptr(&image) as usize, filter.to_string());
    if let Some(made) = FILTERED.with(|cache| cache.borrow().get(&key).map(|(_, m)| m.clone())) {
        return Some(made);
    }
    let size = image.size(0);
    let mut bytes = image.as_bytes(0)?.to_vec();
    filter_layer(layer, &mut bytes);
    let buffer = image::RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, bytes)?;
    let frames = smallvec::SmallVec::from_elem(image::Frame::new(buffer), 1);
    let made = Arc::new(RenderImage::new(frames));
    let dropped = FILTERED.with(|cache| {
        let mut cache = cache.borrow_mut();
        let full = cache.len() >= FILTERED_PICTURES;
        let dropped = if full {
            std::mem::take(&mut *cache)
        } else {
            BTreeMap::new()
        };
        cache.insert(key, (image, made.clone()));
        dropped
    });
    if !dropped.is_empty() {
        for (_, made) in dropped.into_values() {
            crate::raster::discard(made);
        }
        crate::raster::release_later(window);
    }
    Some(made)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_picture_goes_through_every_step_of_its_filter() {
        let through = |filter: Value, pixel: [u8; 4]| {
            let mut bytes = pixel.to_vec();
            filter_layer(&json!({ "filter": filter }), &mut bytes);
            bytes
        };
        // Blue, green, red and alpha.
        let ink = [10, 20, 200, 255];
        let invert = json!({"kind": "invert", "amount": 1});
        assert_eq!(through(json!([invert]), ink), [245, 235, 55, 255]);
        assert_eq!(through(json!([invert, invert]), ink), ink);
        // One color wherever the picture is, as strong as the picture.
        let tint = json!({"kind": "colorMatrix", "values":
            [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0.5, 0]});
        assert_eq!(through(json!([tint]), [10, 20, 200, 128]), [0, 0, 255, 64]);
        let blur = json!({"filter": [{"kind": "blur", "radius": {"value": 1, "unit": "px"}}]});
        assert_eq!(unsupported(&blur), Some(UNREAD));
    }
}

//! CSS Shapes 1 §6.1 float areas from an image: `wrapShape` with an image or a gradient,
//! cut by `wrapShapeImageThreshold`.
//!
//! The pixels whose alpha is above the threshold form the area. A `url()` image is drawn at
//! its natural size at the start of the content box; a gradient fills the content box. Both
//! are clipped to the margin box. The alpha of a picture is the fact that the producer of
//! the model gives with its archived asset (`alpha`); a gradient's is sampled at the centre
//! of each pixel.
//!
//! The rows and the margin follow measured Chrome 161 behaviour:
//! - each pixel row keeps one interval from its first to its last pixel in the area;
//! - a line takes the union of the rows from the whole pixel at its top up to, but not
//!   including, the one at its bottom;
//! - `wrapShapeMargin` is rounded up to whole pixels, and a row `dy` rows away from another
//!   widens it by `floor(sqrt(margin² - dy²))` on both sides.

use dui_core::source_model as sm;

use super::gradient_alpha::{Lengths, gradient_alpha};

/// The largest margin box, in pixels, whose area is read.
const MAX_PIXELS: usize = 4096 * 4096;

/// The area of one float as one interval per pixel row of its margin box.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RasterArea {
    rows: Vec<Option<(i64, i64)>>,
}

/// The boxes of a float in coordinates relative to its margin box.
#[derive(Clone, Copy, Debug)]
pub(super) struct ImageBoxes {
    pub(super) content: (f64, f64, f64, f64),
    pub(super) margin_box: (f64, f64),
}

/// Where the alpha of the image comes from, and its size in pixels.
struct Picture {
    width: usize,
    height: usize,
    alpha: Vec<u8>,
}

impl RasterArea {
    /// The interval the area excludes from a line from `top` to `bottom`.
    pub(super) fn excluded(&self, top: f64, bottom: f64) -> Option<(f64, f64)> {
        let rows = self.rows.len() as i64;
        let (first, last) = (top.trunc() as i64, bottom.trunc() as i64);
        if last < 0 || first >= rows {
            return None;
        }
        let (first, last) = (first.max(0), last.min(rows));
        let range = if first == last {
            first..first + 1
        } else {
            first..last
        };
        let mut out: Option<(i64, i64)> = None;
        for row in range.filter_map(|row| self.rows.get(row as usize).copied().flatten()) {
            out = Some(out.map_or(row, |(low, high)| (low.min(row.0), high.max(row.1))));
        }
        out.map(|(low, high)| (low as f64, high as f64))
    }
}

/// The area of a float from an image value, with its threshold and shape margin.
pub(super) fn raster_area(
    image: &sm::StyleValue,
    threshold: f64,
    boxes: ImageBoxes,
    shape_margin: f64,
    lengths: Lengths,
) -> Result<RasterArea, String> {
    let (mw, mh) = (
        boxes.margin_box.0.round().max(0.0) as usize,
        boxes.margin_box.1.round().max(0.0) as usize,
    );
    if mw == 0 || mh == 0 {
        return Ok(RasterArea { rows: Vec::new() });
    }
    // A disc larger than the diagonal already covers the entire margin box.
    let margin = shape_margin
        .max(0.0)
        .ceil()
        .min((mw as f64).hypot(mh as f64).ceil()) as usize;
    let rows_per_disc = margin.saturating_mul(2).saturating_add(1).min(mh);
    if mw.saturating_mul(mh) > MAX_PIXELS || rows_per_disc.saturating_mul(mh) > MAX_PIXELS {
        return Err("wrapShape: the float is too large to read an image area from".to_owned());
    }
    let picture = picture(image, boxes, lengths)?;
    // An alpha byte is in the area when it is above the threshold of 255.
    let cut = threshold.clamp(0.0, 1.0) * 255.0;
    let (ox, oy) = (boxes.content.0, boxes.content.1);
    let mut rows = vec![None; mh];
    for (y, row) in rows.iter_mut().enumerate() {
        let image_y = (y as f64 + 0.5 - oy).floor();
        if image_y < 0.0 || image_y >= picture.height as f64 {
            continue;
        }
        let line = &picture.alpha[image_y as usize * picture.width..][..picture.width];
        let inside = |x: &usize| {
            let image_x = (*x as f64 + 0.5 - ox).floor();
            image_x >= 0.0
                && image_x < picture.width as f64
                && f64::from(line[image_x as usize]) > cut
        };
        if let (Some(low), Some(high)) = ((0..mw).find(inside), (0..mw).rev().find(inside)) {
            *row = Some((low as i64, high as i64 + 1));
        }
    }
    Ok(RasterArea {
        rows: widened(rows, margin as i64, mw as i64),
    })
}

/// Why a picture has no alpha in the model, in the words of its format. The producer writes
/// the alpha of PNG, JPEG, WebP and GIF pictures that are upright and not too large.
fn missing_alpha(reference: &sm::FillImageReference) -> String {
    let sm::FillImageReference::Asset { asset, .. } = reference else {
        return "wrapShape: the picture is not archived, so its alpha is not in the model"
            .to_owned();
    };
    let format = asset
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default();
    match format.as_str() {
        "svg" => "wrapShape: an SVG picture is not drawn into pixels when the model is made, \
             so it has no alpha to read an area from"
            .to_owned(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" => format!(
            "wrapShape: the {} picture has no alpha in the model: a rotated or mirrored \
             picture, or one too large or not decodable, is not read",
            format.to_ascii_uppercase()
        ),
        _ => "wrapShape: the alpha of the picture is not in the model".to_owned(),
    }
}

/// The alpha of the image at the size it is drawn.
fn picture(image: &sm::StyleValue, boxes: ImageBoxes, lengths: Lengths) -> Result<Picture, String> {
    let sm::StyleValue::Image {
        paint,
        intrinsic_width,
        intrinsic_height,
        ..
    } = image
    else {
        return Err("wrapShape: the value is not an image".to_owned());
    };
    if let sm::FillPaint::Image { reference, part } = paint {
        if part.is_some() {
            return Err(
                "wrapShape: a part of a picture is a tile of a fill layer, not a float area"
                    .to_owned(),
            );
        }
        let sm::FillImageReference::Asset {
            alpha: Some(alpha), ..
        } = reference
        else {
            return Err(missing_alpha(reference));
        };
        let (width, height) = (alpha.width as usize, alpha.height as usize);
        // The alpha is given at the natural size; another size would need resampling.
        let natural =
            |given: &Option<f64>, size: usize| given.is_none_or(|given| given == size as f64);
        if !natural(intrinsic_width, width) || !natural(intrinsic_height, height) {
            return Err(
                "wrapShape: an image whose size differs from its alpha is not modeled".to_owned(),
            );
        }
        if width.saturating_mul(height) > MAX_PIXELS || !alpha.is_well_formed() {
            return Err("wrapShape: invalid or oversized image alpha".to_owned());
        }
        let alpha = decode_base64(&alpha.values)
            .filter(|bytes| bytes.len() == width * height)
            .ok_or("wrapShape: the alpha of the image is not well formed")?;
        return Ok(Picture {
            width,
            height,
            alpha,
        });
    }
    let (_, _, cw, ch) = boxes.content;
    let (width, height) = (cw.round().max(0.0) as usize, ch.round().max(0.0) as usize);
    if width.saturating_mul(height) > MAX_PIXELS {
        return Err("wrapShape: the gradient is too large to read an area from".to_owned());
    }
    Ok(Picture {
        width,
        height,
        alpha: gradient_alpha(paint, width, height, lengths)?,
    })
}

/// The rows widened by a shape margin rounded up to whole pixels, within the margin box.
fn widened(rows: Vec<Option<(i64, i64)>>, margin: i64, width: i64) -> Vec<Option<(i64, i64)>> {
    if margin == 0 {
        return rows;
    }
    let mut out = vec![None; rows.len()];
    for (y, row) in rows.iter().enumerate() {
        let Some((low, high)) = *row else {
            continue;
        };
        let first = y.saturating_sub(margin as usize);
        let last = (y + margin as usize).min(rows.len() - 1);
        for (offset, slot) in out[first..=last].iter_mut().enumerate() {
            let dy = (first + offset) as i64 - y as i64;
            let dx = ((margin * margin - dy * dy) as f64).sqrt().floor() as i64;
            let (low, high) = ((low - dx).max(0), (high + dx).min(width));
            *slot = Some(slot.map_or((low, high), |(l, h): (i64, i64)| (l.min(low), h.max(high))));
        }
    }
    out
}

/// Standard padded base64, as `ImageAlpha.values` holds it.
fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let value = |byte: u8| -> Option<u32> {
        Some(match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks(4) {
        let pad = chunk.iter().rev().take_while(|byte| **byte == b'=').count();
        let mut bits = 0u32;
        for byte in &chunk[..4 - pad] {
            bits = (bits << 6) | value(*byte)?;
        }
        bits <<= 6 * pad as u32;
        out.extend_from_slice(&bits.to_be_bytes()[1..4 - pad]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 30px image whose pixel `(x, y)` is opaque when `x < 30 - y`, as base64.
    fn triangle() -> sm::ImageAlpha {
        let mut bytes = Vec::new();
        for y in 0..30 {
            for x in 0..30 {
                bytes.push(if x < 30 - y { 255 } else { 0 });
            }
        }
        sm::ImageAlpha {
            width: 30,
            height: 30,
            values: encode(&bytes),
        }
    }

    fn encode(bytes: &[u8]) -> String {
        const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let mut bits = 0u32;
            for (index, byte) in chunk.iter().enumerate() {
                bits |= u32::from(*byte) << (16 - 8 * index);
            }
            for index in 0..4 {
                out.push(if index <= chunk.len() {
                    ABC[(bits >> (18 - 6 * index) & 63) as usize] as char
                } else {
                    '='
                });
            }
        }
        out
    }

    fn image(alpha: Option<sm::ImageAlpha>) -> sm::StyleValue {
        sm::StyleValue::Image {
            paint: sm::FillPaint::Image {
                reference: sm::FillImageReference::Asset {
                    asset: "asset-a.png".into(),
                    sha256: "a".into(),
                    bytes: 1,
                    alpha: alpha.map(Box::new),
                },
                part: None,
            },
            intrinsic_width: None,
            intrinsic_height: None,
            intrinsic_ratio: None,
        }
    }

    fn boxes(offset: f64) -> ImageBoxes {
        ImageBoxes {
            content: (offset, offset, 90.0 - 2.0 * offset, 90.0 - 2.0 * offset),
            margin_box: (90.0, 90.0),
        }
    }

    fn lines(area: &RasterArea, count: usize) -> Vec<Option<f64>> {
        (0..count)
            .map(|line| {
                area.excluded(line as f64 * 10.0, line as f64 * 10.0 + 10.0)
                    .map(|(_, high)| high)
            })
            .collect()
    }

    fn no_lengths(_: &sm::LengthSum, _: f64) -> Option<f64> {
        None
    }

    #[test]
    fn an_image_area_keeps_its_natural_size_at_the_content_box() {
        // Chrome 161 starts 10px lines beside a 90px float at 30 20 10, and with a 10px
        // padding at 40 30 20.
        let area =
            raster_area(&image(Some(triangle())), 0.0, boxes(0.0), 0.0, &no_lengths).expect("area");
        assert_eq!(
            lines(&area, 4),
            vec![Some(30.0), Some(20.0), Some(10.0), None]
        );
        let area = raster_area(&image(Some(triangle())), 0.0, boxes(10.0), 0.0, &no_lengths)
            .expect("area");
        assert_eq!(
            lines(&area, 5),
            vec![None, Some(40.0), Some(30.0), Some(20.0), None]
        );
    }

    #[test]
    fn a_shape_margin_rounds_up_and_widens_rows_by_a_disc() {
        // Chrome 161: 4px gives 34 25 15 5; 4.5px rounds up to 5 and gives 35 27 17 7.
        let area =
            raster_area(&image(Some(triangle())), 0.0, boxes(0.0), 4.0, &no_lengths).expect("area");
        assert_eq!(
            lines(&area, 4),
            vec![Some(34.0), Some(25.0), Some(15.0), Some(5.0)]
        );
        let area =
            raster_area(&image(Some(triangle())), 0.0, boxes(0.0), 4.5, &no_lengths).expect("area");
        assert_eq!(
            lines(&area, 4),
            vec![Some(35.0), Some(27.0), Some(17.0), Some(7.0)]
        );
    }

    #[test]
    fn the_threshold_cuts_the_alpha_and_a_missing_alpha_is_reported() {
        let mut ramp = Vec::new();
        for _ in 0..2 {
            ramp.extend((0..3).map(|x| [0u8, 128, 255][x]));
        }
        let alpha = sm::ImageAlpha {
            width: 3,
            height: 2,
            values: encode(&ramp),
        };
        let boxes = ImageBoxes {
            content: (0.0, 0.0, 3.0, 2.0),
            margin_box: (3.0, 2.0),
        };
        let area =
            raster_area(&image(Some(alpha.clone())), 0.0, boxes, 0.0, &no_lengths).expect("area");
        assert_eq!(area.excluded(0.0, 1.0), Some((1.0, 3.0)));
        // 128 is above half of 255, and not above 0.6 of it.
        let area =
            raster_area(&image(Some(alpha.clone())), 0.5, boxes, 0.0, &no_lengths).expect("area");
        assert_eq!(area.excluded(0.0, 1.0), Some((1.0, 3.0)));
        let area = raster_area(&image(Some(alpha)), 0.6, boxes, 0.0, &no_lengths).expect("area");
        assert_eq!(area.excluded(0.0, 1.0), Some((2.0, 3.0)));
        assert!(raster_area(&image(None), 0.0, boxes, 0.0, &no_lengths).is_err());
    }

    #[test]
    fn threshold_precedes_margin_and_the_disc_stays_in_the_float() {
        let alpha = sm::ImageAlpha {
            width: 5,
            height: 1,
            values: encode(&[0, 128, 0, 0, 127]),
        };
        let picture = image(Some(alpha));
        let bounds = ImageBoxes {
            content: (0.0, 0.0, 5.0, 3.0),
            margin_box: (5.0, 3.0),
        };
        let area = raster_area(&picture, 0.5, bounds, 1.0, &no_lengths).expect("area");
        assert_eq!(area.rows, [Some((0, 3)), Some((1, 2)), None]);
        let full = raster_area(&picture, 0.5, bounds, 1e20, &no_lengths).expect("area");
        assert_eq!(full.rows, [Some((0, 5)); 3]);
    }

    #[test]
    fn base64_decodes_padded_text() {
        assert_eq!(decode_base64("AP+A/w=="), Some(vec![0, 255, 128, 255]));
        assert_eq!(
            decode_base64(&encode(&[1, 2, 3, 4, 5])),
            Some(vec![1, 2, 3, 4, 5])
        );
        assert_eq!(decode_base64("A*=="), None);
    }

    #[test]
    fn a_picture_without_alpha_is_reported_in_the_words_of_its_format() {
        let asset = |name: &str| sm::FillImageReference::Asset {
            asset: name.into(),
            sha256: "a".into(),
            bytes: 1,
            alpha: None,
        };
        assert!(missing_alpha(&asset("asset-a.svg")).contains("SVG picture is not drawn"));
        assert!(missing_alpha(&asset("asset-a.webp")).contains("the WEBP picture has no alpha"));
        assert!(missing_alpha(&asset("asset-a.GIF")).contains("the GIF picture has no alpha"));
        let remote = sm::FillImageReference::External {
            url: "https://example.invalid/a.png".into(),
        };
        assert!(missing_alpha(&remote).contains("not archived"));
    }
}

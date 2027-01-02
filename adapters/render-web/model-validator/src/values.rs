//! Clip and image examples for the model probes and scenes, and fixed reference
//! values for scenes that need a visibly different control.
use crate::{Result, adapter_root};
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::read::ZlibDecoder;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{fs, io::Read};

/// The clip shape forms a cell can test, after the rounded inset of the plain cell.
pub const CLIP_SHAPE_FORMS: [&str; 7] = [
    "inset", "xywh", "rect", "circle", "ellipse", "polygon", "box",
];
/// The image forms a cell can test.
pub const IMAGE_FORMS: [&str; 4] = ["linearGradient", "radialGradient", "conicGradient", "url"];

const CELL_IMAGE: &str = "fixtures/cell-images/cell-triangle.png";

fn px(value: i64) -> Value {
    json!({ "value": value, "unit": "px" })
}

fn percent(value: i64) -> Value {
    json!({ "value": value, "unit": "percent" })
}

fn corners(radius: i64) -> Value {
    let corner = json!({ "x": px(radius), "y": px(radius) });
    json!({ "topLeft": corner, "topRight": corner, "bottomRight": corner, "bottomLeft": corner })
}

/// The value of a clip shape cell. `insetRound` is the form of the plain `clipShape` cell.
pub fn clip_shape(form: &str) -> Result<Value> {
    let shape = match form {
        "insetRound" => json!({ "inset": {
            "top": percent(12), "right": percent(16), "bottom": percent(12), "left": percent(16),
            "round": corners(6),
        } }),
        // The visually hidden pattern: every edge inset by half the reference box collapses
        // the visible region to nothing.
        "inset" => json!({ "inset": {
            "top": percent(50), "right": percent(50), "bottom": percent(50), "left": percent(50),
        } }),
        "xywh" => json!({ "xywh": {
            "x": px(8), "y": px(6), "width": px(40), "height": px(24), "round": corners(4),
        } }),
        // The legacy visually hidden rectangle: zero offsets on every edge of an absolutely
        // positioned 1px box (CSS 2 §11.1.2).
        "rect" => json!({ "rect": {
            "top": px(0), "right": px(0), "bottom": px(0), "left": px(0),
        } }),
        "circle" => json!({ "circle": {
            "radius": px(18), "center": { "x": { "alignment": 0.3 }, "y": { "alignment": 0.6 } },
        } }),
        "ellipse" => json!({ "ellipse": { "radiusX": px(24), "radiusY": px(14) } }),
        "polygon" => json!({ "polygon": {
            "fillRule": "nonzero",
            "points": [
                { "x": px(0), "y": px(50) },
                { "x": px(40), "y": px(0) },
                { "x": px(80), "y": px(50) },
            ],
        } }),
        "box" => json!({ "box": "paddingBox" }),
        _ => return Err(format!("unknown clip shape cell {form}").into()),
    };
    Ok(json!({ "kind": "clipShape", "clips": [{ "shape": shape }] }))
}

/// The size and alpha bytes of a PNG with 8-bit RGBA rows that all use filter 0, as the cell
/// picture has them.
fn png_alpha(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>)> {
    let word = |at: usize| -> Result<usize> {
        let word = bytes.get(at..at + 4).ok_or("the cell picture is cut off")?;
        Ok(u32::from_be_bytes(word.try_into()?) as usize)
    };
    let (mut width, mut height, mut data) = (0, 0, Vec::new());
    let mut offset = 8;
    while offset < bytes.len() {
        let length = word(offset)?;
        let body = bytes
            .get(offset + 8..offset + 8 + length)
            .ok_or("the cell picture is cut off")?;
        match &bytes[offset + 4..offset + 8] {
            b"IHDR" => {
                (width, height) = (word(offset + 8)?, word(offset + 12)?);
                if body.get(8..10) != Some(&[8, 6]) {
                    return Err("the cell picture is not 8-bit RGBA".into());
                }
            }
            b"IDAT" => data.extend_from_slice(body),
            _ => {}
        }
        offset += 12 + length;
    }
    let mut raw = Vec::new();
    ZlibDecoder::new(data.as_slice()).read_to_end(&mut raw)?;
    let mut alpha = Vec::with_capacity(width * height);
    for row in raw.chunks_exact(width * 4 + 1).take(height) {
        if row[0] != 0 {
            return Err("the cell picture's rows must use filter 0".into());
        }
        alpha.extend(row[1..].as_chunks::<4>().0.iter().map(|pixel| pixel[3]));
    }
    if alpha.len() != width * height {
        return Err("the cell picture is cut off".into());
    }
    Ok((width, height, alpha))
}

/// The archived asset of the cell picture, with the alpha its producer would give.
fn cell_image_reference() -> Result<Value> {
    let bytes = fs::read(adapter_root().join(CELL_IMAGE))?;
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    let (width, height, alpha) = png_alpha(&bytes)?;
    Ok(json!({
        "kind": "asset",
        "asset": format!("asset-{sha256}.png"),
        "sha256": sha256,
        "bytes": bytes.len(),
        "alpha": { "width": width, "height": height, "values": STANDARD.encode(alpha) },
    }))
}

/// The value of an image cell.
pub fn image(form: &str) -> Result<Value> {
    let stops = |at: i64| {
        json!([
            { "color": "#000000", "start": percent(at) },
            { "color": "#00000000", "start": percent(at) },
        ])
    };
    let center = json!({ "x": { "alignment": 0.5 }, "y": { "alignment": 0.5 } });
    let paint = match form {
        "linearGradient" => json!({ "kind": form, "angle": 90, "stops": stops(40) }),
        "radialGradient" => json!({
            "kind": form, "shape": "circle", "extent": "closestSide", "center": center,
            "stops": stops(100),
        }),
        "conicGradient" => json!({
            "kind": form, "fromAngle": 0, "center": center, "stops": stops(25),
        }),
        "url" => {
            return Ok(json!({
                "kind": "image",
                "paint": { "kind": "image", "reference": cell_image_reference()? },
                "intrinsicWidth": 70,
                "intrinsicHeight": 70,
                "intrinsicRatio": 1,
            }));
        }
        _ => return Err(format!("unknown image form {form}").into()),
    };
    Ok(json!({ "kind": "image", "paint": paint }))
}

/// The control for these kinds depends only on the kind. A row or property
/// can still supply its own contrast before the scene uses these defaults.
fn fixed_contrasts() -> Value {
    json!({
        "clamp": {"kind":"clamp", "min":px(4), "preferred":px(9), "max":px(15)},
        "color": {"kind":"color", "value":"#ff00aa"},
        "fontFeatures": {"kind":"fontFeatures", "settings":[
            {"tag":"kern", "value":1},
            {"tag":"liga", "value":0}
        ]},
        "fontVariationAxes": {"kind":"fontVariationAxes", "axes":[
            {"tag":"opsz", "value":30, "origin":"optical-sizing"},
            {"tag":"wght", "value":300, "origin":"font-matching"}
        ]},
        "tracks": {"kind":"tracks", "tracks":[px(18), px(22)]},
        "gridAreas": {"kind":"gridAreas", "rows":[["rail", null], [null, "foot"]]},
        "gridLine": {"kind":"gridLine", "name":"foot"}
    })
}

/// Values for the scenes still written in TypeScript.
pub fn all() -> Result<Value> {
    let mut clip_shapes = Map::new();
    for form in ["insetRound"].iter().chain(&CLIP_SHAPE_FORMS) {
        clip_shapes.insert((*form).to_owned(), clip_shape(form)?);
    }
    let mut images = Map::new();
    for form in IMAGE_FORMS {
        images.insert(form.to_owned(), image(form)?);
    }
    Ok(json!({
        "ok": true,
        "clipShapes": clip_shapes,
        "images": images,
        "contrasts": fixed_contrasts()
    }))
}

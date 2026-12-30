//! The cells of replaced content: the quadrant image, its geometry and the pixels to sample.
use crate::{
    Result,
    cells::Cell,
    css::{amount, js},
    scene::{SceneNode, decl, div, el, number_value, px},
    style,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const BOX_WIDTH: f64 = 56.0;
const BOX_HEIGHT: f64 = 40.0;
/// Where the quadrants of the image meet, on both axes. It is deliberately off-center: centered
/// boundaries make fill and cover indistinguishable when the object is centered, because both
/// scale the same proportional features onto the box center.
const SPLIT: f64 = 0.25;

/// One landscape and one portrait source: the name, the left edge and the natural size.
const IMAGES: [(&str, f64, f64, f64); 2] = [
    ("landscape", 8.0, 48.0, 24.0),
    ("portrait", 88.0, 24.0, 48.0),
];
const TOP: f64 = 8.0;

/// `text` with every byte but ASCII letters, digits and `-_.!~*'()` percent-encoded.
fn encode_uri_component(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out += &format!("%{byte:02X}");
        }
    }
    out
}

fn quadrant_image(width: f64, height: f64) -> String {
    let (x, y) = (width * SPLIT, height * SPLIT);
    let (right, below) = (js(width - x), js(height - y));
    let (width, height, x, y) = (js(width), js(height), js(x), js(y));
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}' \
         viewBox='0 0 {width} {height}' preserveAspectRatio='none'>\
         <rect width='{x}' height='{y}' fill='#ff0000'/>\
         <rect x='{x}' width='{right}' height='{y}' fill='#ffff00'/>\
         <rect y='{y}' width='{x}' height='{below}' fill='#0000ff'/>\
         <rect x='{x}' y='{y}' width='{right}' height='{below}' fill='#008000'/>\
         </svg>"
    );
    format!("data:image/svg+xml,{}", encode_uri_component(&svg))
}

/// The same value on a landscape and a portrait source. The boxes are deliberately 56x40 so
/// fill, contain, cover, none and scale-down produce visibly different concrete object
/// rectangles on both ratios.
pub fn replaced_content(fit: Option<&str>) -> SceneNode {
    let images = IMAGES.map(|(name, x, width, height)| {
        let source = quadrant_image(width, height);
        let mut image = el(
            "img",
            style! {
                position: "absolute", left: format!("{x}px"), top: format!("{TOP}px"),
                width: format!("{BOX_WIDTH}px"), height: format!("{BOX_HEIGHT}px"),
                background: "#dddddd",
            },
        )
        .and(fit.map(|fit| decl("replacedContentFit", fit)))
        .prop("src", source.as_str())
        .prop("assetSrc", source.as_str())
        .prop("alt", "")
        .prop("intrinsicWidth", number_value(width))
        .prop("intrinsicHeight", number_value(height));
        if name == "landscape" {
            image.target = true;
            image.id("target")
        } else {
            image.cell_target = true;
            image.id("target-portrait")
        }
    });
    div(style! {
        width: "160px", height: "100px", background: "#ffffff", position: "relative",
    })
    .id("root")
    .with(images)
}

/// The value of a position cell. `keyword` is `bottom right` in the source grammar; the model
/// stores the axis meaning.
pub fn position(form: &str) -> Result<Value> {
    let axis = |alignment: f64, offset: Option<i32>| {
        let mut axis = json!({ "alignment": number_value(alignment) });
        if let Some(offset) = offset {
            axis["offset"] = px(offset);
        }
        axis
    };
    let (x, y) = match form {
        "keyword" => (axis(1.0, None), axis(1.0, None)),
        "percentage" => (axis(0.25, None), axis(0.75, None)),
        "length" => (axis(0.0, Some(10)), axis(0.0, Some(20))),
        "edge-offset" => (axis(1.0, Some(-10)), axis(1.0, Some(-20))),
        _ => return Err(format!("unknown position cell {form}").into()),
    };
    Ok(json!({ "kind": "position", "x": x, "y": y }))
}

#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

struct Image {
    name: &'static str,
    natural: (f64, f64),
    content: Rect,
    object: Rect,
}

fn object_size(fit: &str, width: f64, height: f64) -> (f64, f64) {
    let (across, down) = (BOX_WIDTH / width, BOX_HEIGHT / height);
    let scale = match fit {
        "fill" => return (BOX_WIDTH, BOX_HEIGHT),
        "contain" => across.min(down),
        "cover" => across.max(down),
        "scale-down" => across.min(down).min(1.0),
        _ => 1.0,
    };
    (width * scale, height * scale)
}

/// The images of a cell with a fit and position CSS defines, as they lie in the stage.
fn geometry(property: &str, cell: &Cell) -> Result<Vec<Image>> {
    let (fit, position) = match (property, cell.kind()) {
        ("replacedContentFit", "keyword") => {
            let fit = cell.value["keyword"].as_str().unwrap_or_default();
            if !["fill", "contain", "cover", "none", "scale-down"].contains(&fit) {
                return Ok(Vec::new());
            }
            let center = json!({ "alignment": 0.5 });
            (fit, json!({ "x": center, "y": center }))
        }
        ("replacedContentPosition", "position") => {
            let form = cell.value["form"].as_str().unwrap_or_default();
            ("contain", position(form)?)
        }
        _ => return Ok(Vec::new()),
    };
    let place = |axis: &Value, free: f64| {
        let offset = axis.get("offset").map_or(0.0, amount);
        axis["alignment"].as_f64().unwrap_or(0.5) * free + offset
    };
    let images = IMAGES.map(|(name, x, natural_width, natural_height)| {
        let (width, height) = object_size(fit, natural_width, natural_height);
        Image {
            name,
            natural: (natural_width, natural_height),
            content: Rect {
                x,
                y: TOP,
                width: BOX_WIDTH,
                height: BOX_HEIGHT,
            },
            object: Rect {
                x: x + place(&position["x"], BOX_WIDTH - width),
                y: TOP + place(&position["y"], BOX_HEIGHT - height),
                width,
                height,
            },
        }
    });
    Ok(images.into())
}

fn rounded(rect: Rect) -> Value {
    let round = |value: f64| {
        let whole = value.round();
        let own = if (value - whole).abs() < 1e-9 {
            whole
        } else {
            format!("{value:.6}").parse().unwrap_or(value)
        };
        number_value(own)
    };
    json!({
        "x": round(rect.x),
        "y": round(rect.y),
        "width": round(rect.width),
        "height": round(rect.height),
    })
}

/// Where the images and their concrete objects lie, for the spec of the cell.
pub fn reference_geometry(property: &str, cell: &Cell) -> Result<Option<Value>> {
    let images: Vec<Value> = geometry(property, cell)?
        .iter()
        .map(|image| {
            json!({
                "name": image.name,
                "naturalWidth": number_value(image.natural.0),
                "naturalHeight": number_value(image.natural.1),
                "contentBox": rounded(image.content),
                "concreteObject": rounded(image.object),
            })
        })
        .collect();
    Ok((!images.is_empty()).then(|| json!({ "coordinateSpace": "targetStage", "images": images })))
}

struct Candidate {
    x: f64,
    y: f64,
    color: &'static str,
    /// The distance to the nearest edge of a colour.
    margin: f64,
}

fn expected_color(x: f64, y: f64, object: Rect) -> &'static str {
    let across = (x - object.x) / object.width;
    let down = (y - object.y) / object.height;
    if !(0.0..1.0).contains(&across) || !(0.0..1.0).contains(&down) {
        return "#dddddd";
    }
    match (across < SPLIT, down < SPLIT) {
        (true, true) => "#ff0000",
        (false, true) => "#ffff00",
        (true, false) => "#0000ff",
        (false, false) => "#008000",
    }
}

/// The pixels of the content box that lie clear of every edge.
fn candidates(image: &Image) -> Vec<Candidate> {
    let (content, object) = (image.content, image.object);
    let edges = |start: f64, size: f64, from: f64, length: f64| {
        [
            start + size * SPLIT,
            start,
            start + size,
            from,
            from + length,
        ]
    };
    let across = edges(object.x, object.width, content.x, content.width);
    let down = edges(object.y, object.height, content.y, content.height);
    let clear = |at: f64, edges: &[f64]| {
        let distances = edges.iter().map(|edge| (at - edge).abs());
        distances.fold(f64::INFINITY, f64::min)
    };
    let steps = |from: f64, length: f64| {
        std::iter::successors(Some(from), |at| Some(at + 1.0))
            .take_while(move |at| *at < from + length)
    };
    let mut out = Vec::new();
    for y in steps(content.y, content.height) {
        for x in steps(content.x, content.width) {
            let (center_x, center_y) = (x + 0.5, y + 0.5);
            let margin = clear(center_x, &across).min(clear(center_y, &down));
            if margin >= 1.75 {
                out.push(Candidate {
                    x,
                    y,
                    color: expected_color(center_x, center_y, object),
                    margin,
                });
            }
        }
    }
    out
}

/// The pixels to sample: in each of 4x4 parts of the box the one nearest the middle, and for
/// each colour the one farthest from an edge.
fn samples(image: &Image) -> Vec<(f64, f64, &'static str)> {
    let candidates = candidates(image);
    let content = image.content;
    let mut chosen: Vec<&Candidate> = Vec::new();
    let part =
        |from: f64, length: f64, index: i32| from + (f64::from(index) * length / 4.0).floor();
    for row in 0..4 {
        for column in 0..4 {
            let x0 = part(content.x, content.width, column);
            let x1 = part(content.x, content.width, column + 1);
            let y0 = part(content.y, content.height, row);
            let y1 = part(content.y, content.height, row + 1);
            let distance = |own: &Candidate| {
                (own.x + 0.5 - (x0 + x1) / 2.0).powi(2) + (own.y + 0.5 - (y0 + y1) / 2.0).powi(2)
            };
            let inside = candidates
                .iter()
                .filter(|own| (x0..x1).contains(&own.x) && (y0..y1).contains(&own.y));
            chosen.extend(inside.min_by(|a, b| distance(a).total_cmp(&distance(b))));
        }
    }
    let mut clearest: BTreeMap<&str, &Candidate> = BTreeMap::new();
    for own in &candidates {
        let best = clearest.entry(own.color).or_insert(own);
        if own.margin > best.margin {
            *best = own;
        }
    }
    chosen.extend(clearest.into_values());
    chosen.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut out: Vec<_> = chosen.iter().map(|own| (own.x, own.y, own.color)).collect();
    out.dedup();
    out
}

pub fn pixel_assertions(property: &str, cell: &Cell) -> Result<Vec<Value>> {
    let images = geometry(property, cell)?;
    Ok(images
        .iter()
        .flat_map(samples)
        .map(|(x, y, color)| {
            json!({
                "type": "pixel",
                "x": number_value(x),
                "y": number_value(y),
                "color": color,
                "tolerance": 2,
            })
        })
        .collect())
}

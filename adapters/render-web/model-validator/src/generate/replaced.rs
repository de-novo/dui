//! Send the expectations once per scene, shared by both viewports.
mod geometry;

use crate::cells::Cell;
use serde_json::{Value, json};

fn rect(r: geometry::Rect) -> Value {
    json!({"x": r.x, "y": r.y, "width": r.width, "height": r.height})
}

pub(super) fn expectations(cell: &Cell) -> Option<Value> {
    let kind = cell.kind();
    let field = if kind == "keyword" { "keyword" } else { "form" };
    let pair = geometry::images(cell.property.as_deref()?, kind, cell.value[field].as_str()?)?;
    let mut pixels = Vec::new();
    let images = pair.map(|image| {
        pixels.extend(image.samples().map(
            |(x, y, color)| json!({"type":"pixel", "x":x, "y":y, "color":color, "tolerance":2}),
        ));
        json!({
            "name":image.name,
            "naturalWidth":image.natural.0,
            "naturalHeight":image.natural.1,
            "contentBox":rect(image.content),
            "concreteObject":rect(image.object),
        })
    });
    Some(json!({
        "geometry": {"coordinateSpace":"targetStage","images":images},
        "pixels": pixels,
    }))
}

//! Boxes on their way among others, as Compose drew them: `fixtures/native-motion/lookahead.json`
//! has two states of a small screen, and for each time where the named boxes are drawn.

use super::{boxes, sampled};
use crate::archive_text::FontSession;
use dui_core::motion::{Moment, MotionNote};
use dui_core::source_model::{
    LengthUnit, Node, SourceModel, StyleProperty, StyleValue, TransformOperation,
};
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Row {
    name: String,
    animations: Value,
    before: Part,
    after: Part,
    at: Vec<(f64, BTreeMap<String, Vec<f64>>)>,
}

/// A box with its style: numbers are pixels, or shares for `shrink`.
#[derive(Deserialize)]
pub(super) struct Part {
    id: String,
    style: Map<String, Value>,
    children: Vec<Part>,
}

fn declaration(property: &str, value: &Value) -> Value {
    let value = match value.as_str() {
        None if property == "shrink" => json!({ "kind": "number", "value": value }),
        None => json!({ "kind": "length", "value": value, "unit": "px" }),
        Some("100%") => json!({ "kind": "length", "value": 100, "unit": "percent" }),
        Some(word) => json!({ "kind": "keyword", "value": word }),
    };
    let location = json!({ "file": "a", "line": 1, "column": 1, "start": 0, "end": 6 });
    let from = json!({ "syntax": "modifier", "text": property, "location": location });
    json!({ "property": property, "value": value, "from": from })
}

pub(super) fn element(part: &Part) -> Value {
    let mut style = part.style.clone();
    if style.contains_key("left") {
        style.insert("position".into(), json!("absolute"));
    }
    if style.contains_key("direction") {
        style.insert("display".into(), json!("flex"));
    }
    let style: Vec<Value> = (style.iter())
        .map(|(property, value)| declaration(property, value))
        .collect();
    let children: Vec<Value> = part.children.iter().map(element).collect();
    let location = json!({ "file": "a", "line": 1, "column": 1, "start": 0, "end": 6 });
    json!({
        "kind": "element", "id": part.id, "tag": "div", "style": style, "children": children,
        "location": location
    })
}

pub(super) fn screen(root: &Part, animations: &Value) -> SourceModel {
    let model = json!({
        "schemaVersion": 1,
        "extractor": { "name": "test", "version": "1" },
        "files": [{ "path": "a", "language": "css", "sha256": "0".repeat(64) }],
        "components": [{
            "id": "c", "name": "C", "root": element(root),
            "location": { "file": "a", "line": 1, "column": 1, "start": 0, "end": 6 }
        }],
        "animations": animations
    });
    SourceModel::from_json(&model.to_string()).expect("a valid model")
}

/// Moves the corners by the transform of the node.
fn moved(corners: &mut [f64; 4], node: &Node) {
    let Node::Element(element) = node else { return };
    let transform = (element.style.iter()).find(|entry| entry.property == StyleProperty::Transform);
    let Some(StyleValue::Transforms { operations }) = transform.map(|entry| &entry.value) else {
        return;
    };
    for operation in operations {
        let TransformOperation::Translate(by) = operation else {
            panic!("a move, not {operation:?}");
        };
        let by = [&by.translate.x, &by.translate.y].map(|by| {
            assert_eq!(by.unit, LengthUnit::Px);
            by.value
        });
        for (index, corner) in corners.iter_mut().enumerate() {
            *corner += by[index % 2];
        }
    }
}

/// Where the box with this id is drawn, with the transforms of the boxes around it.
pub(super) fn drawn(node: &Node, id: &str, laid: &boxes::Boxes) -> Option<[f64; 4]> {
    let at = &laid[node.id()];
    let mut corners = if node.id() == id {
        [at.x, at.y, at.x + at.width, at.y + at.height]
    } else {
        let mut children = node.children().into_iter();
        children.find_map(|child| drawn(child, id, laid))?
    };
    moved(&mut corners, node);
    Some(corners)
}

pub(super) fn options() -> ExpandOptions {
    ExpandOptions {
        component: "c".into(),
        values: InputValues::default(),
        viewport: Some(Viewport {
            width: 300.0,
            height: Some(300.0),
            initial_font_size: 16.0,
            color_scheme: None,
            media: MediaEnvironment::default(),
        }),
        root_font_size: None,
        settled_execution: false,
        proven_container_inline_sizes: BTreeMap::new(),
    }
}

#[test]
fn boxes_are_drawn_where_compose_draws_them_among_others() {
    // Compose places and measures in whole pixels, one after the other.
    const ROUNDED: f64 = 1.51;
    let rows: Vec<Row> = serde_json::from_str(include_str!(
        "../../../../fixtures/native-motion/lookahead.json"
    ))
    .expect("fixture");
    let folder = tempfile::tempdir().expect("folder");
    let mut fonts = FontSession::new(folder.path());
    let options = options();
    let mut wrong = Vec::new();
    for row in &rows {
        let [before, after] = [&row.before, &row.after].map(|root| screen(root, &row.animations));
        let started = after.animations.iter().map(|item| (item.id.clone(), 0.0));
        let mut moment = Moment {
            started: started.collect(),
            boxes: boxes::changes(&mut fonts, Some(&before), &after, &options),
            ..Moment::default()
        };
        for (time, expected) in &row.at {
            moment.time_ms = *time;
            let sample = sampled(&mut fonts, &after, &moment, &options);
            assert_eq!(sample.notes, Vec::<MotionNote>::new(), "{}", row.name);
            let laid = boxes::laid_out(&mut fonts, &sample.model, &options);
            for (id, expected) in expected {
                let [left, top, right, bottom] =
                    drawn(&sample.model.components[0].root, id, &laid).expect("a box");
                let actual = [left, top, right - left, bottom - top];
                let near = |(a, b): (&f64, &f64)| (a - b).abs() < ROUNDED;
                if !actual.iter().zip(expected).all(near) {
                    wrong.push(format!(
                        "{} at {time} ms: {id} {actual:?}, not {expected:?}",
                        row.name
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

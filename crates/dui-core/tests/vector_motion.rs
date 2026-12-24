//! What the converter writes for Android's own animated vectors, sampled at the times when the
//! Android host read the nodes of the vector: `fixtures/native-motion/android-vectors.json`,
//! which scripts/platforms/android-vectors.mjs writes from the host's takes.

use dui_core::motion::{Moment, MotionNoteKind, Places, sample};
use dui_core::source_model::{Element, Node, SourceModel, StyleProperty};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Recorded {
    rows: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    name: String,
    nodes: Vec<Styled>,
    animations: Value,
    columns: Vec<Column>,
    /// How far a value may be off.
    tolerance: f64,
    /// The time and the value of each column at that time.
    at: Vec<Vec<f64>>,
}

#[derive(Deserialize)]
struct Styled {
    id: String,
    style: Vec<Value>,
}

#[derive(Deserialize)]
struct Column {
    node: String,
    property: String,
    /// What of the value the column holds.
    pick: String,
}

fn element(id: &str, style: &[Value], children: &[Value]) -> Value {
    let location = json!({ "file": "a", "line": 1, "column": 1, "start": 0, "end": 6 });
    let from = json!({ "syntax": "theme", "text": "sample", "location": location });
    let style: Vec<Value> = (style.iter())
        .map(
            |entry| json!({ "property": entry["property"], "value": entry["value"], "from": from }),
        )
        .collect();
    json!({
        "kind": "element", "id": id, "tag": "div", "style": style,
        "children": children, "location": location
    })
}

/// A model with the nodes of the vector side by side and the animations of the row.
fn screen(row: &Row) -> SourceModel {
    let children: Vec<Value> = (row.nodes.iter())
        .map(|node| element(&node.id, &node.style, &[]))
        .collect();
    let root = element("vector", &[], &children);
    // A model lists its animations by id; `order` says which applies last.
    let mut animations = row.animations.as_array().expect("animations").clone();
    animations.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let model = json!({
        "schemaVersion": 1,
        "extractor": { "name": "test", "version": "1" },
        "files": [{ "path": "a", "language": "css", "sha256": "0".repeat(64) }],
        "components": [{ "id": "c", "name": "C", "location": root["location"], "root": root }],
        "animations": animations
    });
    SourceModel::from_json(&model.to_string()).expect("a valid model")
}

fn found<'a>(node: &'a Node, id: &str) -> Option<&'a Element> {
    let Node::Element(element) = node else {
        return None;
    };
    if element.id == id {
        return Some(element);
    }
    element.children.iter().find_map(|child| found(child, id))
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

/// The amount of a part of a transform, or what it is without one.
fn part(transform: Option<&Value>, pick: &str) -> f64 {
    let operations = transform.map_or(&[][..], |value| {
        value["operations"]
            .as_array()
            .map_or(&[][..], Vec::as_slice)
    });
    let find = |name: &str| operations.iter().find_map(|operation| operation.get(name));
    match pick {
        "scaleX" => find("scale").map_or(1.0, |scale| number(&scale["x"])),
        "rotation" => find("rotate").map_or(0.0, |rotate| number(&rotate["degrees"])),
        other => panic!("no part {other}"),
    }
}

/// The points of the segments of a path, each curve with its control points, and its length.
fn outline(value: &Value) -> (Vec<[f64; 2]>, f64) {
    let segments = value["clips"][0]["shape"]["path"]["segments"]
        .as_array()
        .expect("segments");
    let point = |segment: &Value, x: &str, y: &str| [number(&segment[x]), number(&segment[y])];
    let (mut points, mut length) = (Vec::new(), 0.0);
    let (mut at, mut start) = ([0.0; 2], [0.0; 2]);
    for segment in segments {
        let curve: Vec<[f64; 2]> = match segment["kind"].as_str().expect("a kind") {
            "move" => {
                at = point(segment, "x", "y");
                start = at;
                points.push(at);
                continue;
            }
            "close" => vec![start],
            "line" => vec![point(segment, "x", "y")],
            "quad" => vec![point(segment, "x1", "y1"), point(segment, "x", "y")],
            "cubic" => vec![
                point(segment, "x1", "y1"),
                point(segment, "x2", "y2"),
                point(segment, "x", "y"),
            ],
            other => panic!("no segment {other}"),
        };
        if segment["kind"] != "close" {
            points.extend(&curve);
        }
        length += curve_length(at, &curve);
        at = *curve.last().expect("an end");
    }
    (points, length)
}

/// The length of a line or Bézier curve from `from`: its speed summed by Gauss–Legendre
/// quadrature over short pieces of its time.
fn curve_length(from: [f64; 2], controls: &[[f64; 2]]) -> f64 {
    const PIECES: usize = 64;
    const NODES: [(f64, f64); 5] = [
        (0.0, 0.568_888_888_888_888_9),
        (-0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
        (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
        (-0.906_179_845_938_664_0, 0.236_926_885_056_189_1),
        (0.906_179_845_938_664_0, 0.236_926_885_056_189_1),
    ];
    let all: Vec<[f64; 2]> = std::iter::once(from)
        .chain(controls.iter().copied())
        .collect();
    let degree = all.len() - 1;
    // The derivative is a curve of one degree less through the differences of the points.
    let steps: Vec<[f64; 2]> = (all.windows(2))
        .map(|pair| [0, 1].map(|axis| degree as f64 * (pair[1][axis] - pair[0][axis])))
        .collect();
    let speed = |t: f64| {
        let mut points = steps.clone();
        while points.len() > 1 {
            points = (points.windows(2))
                .map(|pair| [0, 1].map(|axis| pair[0][axis] + (pair[1][axis] - pair[0][axis]) * t))
                .collect();
        }
        points[0][0].hypot(points[0][1])
    };
    let width = 1.0 / PIECES as f64;
    (0..PIECES)
        .map(|piece| {
            let middle = (piece as f64 + 0.5) * width;
            let sum: f64 = (NODES.iter())
                .map(|(node, weight)| weight * speed(middle + node * width / 2.0))
                .sum();
            sum * width / 2.0
        })
        .sum()
}

fn channel(color: &Value, pick: &str) -> f64 {
    let hex = color["value"].as_str().expect("a color");
    let index = ["red", "green", "blue", "alpha"]
        .iter()
        .position(|name| *name == pick)
        .expect("a channel");
    let digits = hex.get(1 + 2 * index..3 + 2 * index).unwrap_or("ff");
    f64::from(u8::from_str_radix(digits, 16).expect("hex"))
}

/// The value of one column in the sampled model.
fn read(model: &SourceModel, column: &Column) -> f64 {
    let node = found(&model.components[0].root, &column.node).expect("the node");
    let property: StyleProperty =
        serde_json::from_value(Value::String(column.property.clone())).expect("a property");
    let value = (node.style.iter())
        .rev()
        .find(|entry| entry.property == property)
        .map(|entry| serde_json::to_value(&entry.value).expect("a value"));
    match (column.property.as_str(), column.pick.as_str()) {
        ("transform", pick) => part(value.as_ref(), pick),
        ("pathData", pick) => {
            let (points, length) = outline(&value.expect("a path"));
            let side = |axis: usize, low: bool| {
                let values = points.iter().map(|point| point[axis]);
                if low {
                    values.fold(f64::INFINITY, f64::min)
                } else {
                    values.fold(f64::NEG_INFINITY, f64::max)
                }
            };
            match pick {
                "length" => length,
                "left" => side(0, true),
                "top" => side(1, true),
                "right" => side(0, false),
                _ => side(1, false),
            }
        }
        ("fillPaint", pick) => channel(&value.expect("a fill"), pick),
        _ => number(&value.expect("a value")["value"]),
    }
}

#[test]
fn animated_vectors_change_their_nodes_as_android_changes_them() {
    let recorded: Recorded = serde_json::from_str(include_str!(
        "../../../fixtures/native-motion/android-vectors.json"
    ))
    .expect("fixture");
    let mut wrong = Vec::new();
    for row in &recorded.rows {
        let model = screen(row);
        for values in &row.at {
            let time_ms = values[0];
            let moment = Moment {
                time_ms,
                ..Moment::default()
            };
            let sampled = sample(&model, &moment, |_| Places::new());
            let open =
                (sampled.notes.iter()).find(|note| !matches!(note.kind, MotionNoteKind::Waiting));
            assert!(open.is_none(), "{} at {time_ms} ms: {open:?}", row.name);
            for (column, expected) in row.columns.iter().zip(&values[1..]) {
                let actual = read(&sampled.model, column);
                if (actual - expected).abs() > row.tolerance {
                    wrong.push(format!(
                        "{} {}.{} {} at {time_ms} ms: {actual:.4}, not {expected}",
                        row.name, column.node, column.property, column.pick
                    ));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

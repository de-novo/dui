//! Shared elements on their way, as Compose and Flutter drew them:
//! `fixtures/native-motion/shared.json` has for each time where the content is drawn, the size
//! it is laid out at, and where the box below its place begins.

use dui_core::motion::{BoxChange, LaidOutBox, Moment, MotionNote, MotionNoteKind, Places, sample};
use dui_core::source_model::animation::AnimationTrigger;
use dui_core::source_model::{
    LengthUnit, Node, SourceModel, StyleDeclaration, StyleProperty as P, StyleValue as V,
    TransformOperation,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Shared {
    name: String,
    animations: Value,
    /// Left, top, width and height.
    from: [f64; 4],
    to: [f64; 4],
    at: Vec<(f64, Drawn)>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Drawn {
    content: [f64; 4],
    laid_out: [f64; 2],
    /// From the top of the final box.
    below: f64,
}

fn screen(animations: &Value) -> SourceModel {
    let location = json!({ "file": "a", "line": 1, "column": 1, "start": 0, "end": 6 });
    let root = json!({
        "kind": "element", "id": "card", "tag": "div", "style": [], "children": [],
        "location": location
    });
    let model = json!({
        "schemaVersion": 1,
        "extractor": { "name": "test", "version": "1" },
        "files": [{ "path": "a", "language": "css", "sha256": "0".repeat(64) }],
        "components": [{ "id": "c", "name": "C", "location": location, "root": root }],
        "animations": animations
    });
    SourceModel::from_json(&model.to_string()).expect("a valid model")
}

fn style_at(row: &Shared, model: &SourceModel, time_ms: f64) -> Vec<StyleDeclaration> {
    let laid_out = |[x, y, width, height]: [f64; 4]| LaidOutBox {
        x,
        y,
        width,
        height,
    };
    let change = BoxChange {
        from: laid_out(row.from),
        to: laid_out(row.to),
    };
    let started = (model.animations.iter())
        .filter(|animation| animation.trigger == Some(AnimationTrigger::Change))
        .map(|animation| (animation.id.clone(), 0.0))
        .collect();
    let moment = Moment {
        time_ms,
        started,
        boxes: BTreeMap::from([("card".to_owned(), change)]),
        ..Moment::default()
    };
    let sample = sample(model, &moment, |_| Places::new());
    let open = |note: &&MotionNote| !matches!(note.kind, MotionNoteKind::Waiting);
    assert_eq!(sample.notes.iter().find(open), None, "{}", row.name);
    let Node::Element(card) = &sample.model.components[0].root else {
        panic!("the element of the model");
    };
    card.style.clone()
}

/// What a layout and a painter make of this style, for a box whose place is `to`.
fn drawn(style: &[StyleDeclaration], to: [f64; 4]) -> Drawn {
    let value = |property| {
        (style.iter())
            .find(|entry| entry.property == property)
            .map(|entry| &entry.value)
    };
    let px = |property, otherwise| match value(property) {
        None => otherwise,
        Some(V::Length {
            value,
            unit: LengthUnit::Px,
        }) => *value,
        other => panic!("{property:?} in pixels, not {other:?}"),
    };
    let [width, height] = [px(P::Width, to[2]), px(P::Height, to[3])];
    let mut edges = [-width / 2.0, -height / 2.0, width / 2.0, height / 2.0];
    if let Some(V::Transforms { operations }) = value(P::Transform) {
        for operation in operations {
            let (scale, move_by) = match operation {
                TransformOperation::Scale(scale) => ([scale.scale.x, scale.scale.y], [0.0; 2]),
                TransformOperation::Translate(by) => {
                    ([1.0; 2], [by.translate.x.value, by.translate.y.value])
                }
                other => panic!("a scale or a move, not {other:?}"),
            };
            for (index, edge) in edges.iter_mut().enumerate() {
                *edge = *edge * scale[index % 2] + move_by[index % 2];
            }
        }
    }
    let [left, top, right, bottom] = edges;
    Drawn {
        content: [
            to[0] + width / 2.0 + left,
            to[1] + height / 2.0 + top,
            right - left,
            bottom - top,
        ],
        laid_out: [width, height],
        below: px(P::MarginTop, 0.0) + height + px(P::MarginBottom, 0.0),
    }
}

#[test]
fn shared_elements_are_drawn_where_the_platforms_draw_them() {
    // Compose places and measures in whole pixels.
    const ROUNDED: f64 = 1.01;
    let rows: Vec<Shared> =
        serde_json::from_str(include_str!("../../../fixtures/native-motion/shared.json"))
            .expect("fixture");
    let mut wrong = Vec::new();
    for row in &rows {
        let model = screen(&row.animations);
        for (time, expected) in &row.at {
            let actual = drawn(&style_at(row, &model, *time), row.to);
            let near = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < ROUNDED);
            let equal = near(&actual.content, &expected.content)
                && near(&actual.laid_out, &expected.laid_out)
                && near(&[actual.below], &[expected.below]);
            if !equal {
                wrong.push(format!(
                    "{} at {time} ms: {actual:?}, not {expected:?}",
                    row.name
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

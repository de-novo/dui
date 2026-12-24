//! Shared elements that fade while their content is drawn at the size of the changing box,
//! against what Compose cuts of content that reaches over the box (`sharedCuts` in
//! `fixtures/native-motion/samples.json`).

use super::*;
use crate::source_model::{ClipShape, TransformOperation};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The first and the last painted pixel of the row and the column through the middle.
#[derive(Debug, Deserialize, PartialEq)]
struct Painted {
    row: [f64; 2],
    column: [f64; 2],
}

const FROM: LaidOutBox = LaidOutBox {
    x: 120.0,
    y: 100.0,
    width: 40.0,
    height: 40.0,
};
const TO: LaidOutBox = LaidOutBox {
    x: 100.0,
    y: 100.0,
    width: 80.0,
    height: 40.0,
};
/// How far the content reaches over the sides of the box, and over its top and bottom.
const OVER: (f64, f64) = (40.0, 20.0);

fn shared(fit: &str, fades: bool, time_ms: f64) -> Sample {
    let scaled = json!({ "fit": fit, "x": 0.5, "y": 0.5 });
    let geometry = json!({ "changes": "both", "scaled": scaled, "clipsFading": true });
    let fade = vec![track("opacity", number(0.0), number(1.0))];
    let tracks = if fades { fade } else { Vec::new() };
    let moving = animation("move", json!({ "geometry": geometry, "tracks": tracks }));
    let model = screen(Vec::new(), vec![moving]);
    let mut moment = at(time_ms);
    let change = BoxChange { from: FROM, to: TO };
    moment.boxes = [("card".to_owned(), change)].into();
    sample(&model, &moment)
}

/// What the sampled card leaves of its content, with its transform around its middle.
fn painted(sample: &Sample) -> Painted {
    let mut edges = [[-OVER.0, TO.width + OVER.0], [-OVER.1, TO.height + OVER.1]];
    if let Some(StyleValue::ClipShape { clips }) = card_style(sample, StyleProperty::ClipShape) {
        let ClipShape::Inset(shape) = &clips[0].shape else {
            panic!("an inset");
        };
        let inset = serde_json::to_value(&shape.inset).expect("json");
        let px = |side: &str| inset[side]["value"].as_f64().expect("a length");
        edges = [
            [px("left"), TO.width - px("right")],
            [px("top"), TO.height - px("bottom")],
        ];
    }
    let mut middles = [TO.width / 2.0, TO.height / 2.0];
    edges = [0, 1].map(|axis| edges[axis].map(|edge| edge - middles[axis]));
    middles = [TO.x + middles[0], TO.y + middles[1]];
    if let Some(StyleValue::Transforms { operations }) =
        card_style(sample, StyleProperty::Transform)
    {
        for operation in operations {
            match operation {
                TransformOperation::Scale(by) => {
                    edges[0] = edges[0].map(|edge| edge * by.scale.x);
                    edges[1] = edges[1].map(|edge| edge * by.scale.y);
                }
                TransformOperation::Translate(by) => {
                    middles[0] += by.translate.x.value;
                    middles[1] += by.translate.y.value;
                }
                other => panic!("{other:?}"),
            }
        }
    }
    let [row, column] = [0, 1].map(|axis| {
        let [first, last] = edges[axis].map(|edge| (edge + middles[axis]).round());
        [first, last - 1.0]
    });
    Painted { row, column }
}

#[test]
fn the_changing_box_cuts_scaled_content_as_long_as_it_fades() {
    let samples: Value = serde_json::from_str(include_str!(
        "../../../../../../fixtures/native-motion/samples.json"
    ))
    .expect("fixture");
    for (name, fit, fades) in [
        ("scaled", "width", false),
        ("scaled fadeIn", "width", true),
        ("scaled to the bounds fadeIn", "fill", true),
    ] {
        let measured = samples["compose"]["sharedCuts"][name].clone();
        let measured: BTreeMap<String, Painted> = serde_json::from_value(measured).expect(name);
        for (moment, time_ms) in [("half", 500.0), ("after", 1100.0)] {
            let sample = shared(fit, fades, time_ms);
            assert_eq!(sample.notes, []);
            assert_eq!(painted(&sample), measured[moment], "{name} {moment}");
        }
    }
}

#[test]
fn a_box_that_has_arrived_still_cuts_what_fades() {
    let geometry = json!({
        "changes": "both", "clipsFading": true,
        "scaled": { "fit": "width", "x": 0.5, "y": 0.5 }
    });
    let mut moving = animation("move", json!({ "geometry": geometry }));
    moving["timing"]["durationMs"] = json!(100);
    let fade = json!({ "tracks": [track("opacity", number(0.0), number(1.0))] });
    let model = screen(Vec::new(), vec![animation("fade", fade), moving]);
    let mut moment = at(500.0);
    let change = BoxChange { from: FROM, to: TO };
    moment.boxes = [("card".to_owned(), change)].into();
    assert_eq!(
        painted(&sample(&model, &moment)),
        Painted {
            row: [100.0, 179.0],
            column: [100.0, 139.0]
        }
    );
}

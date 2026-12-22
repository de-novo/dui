//! What the native converter writes, at times whose values the platforms document or their
//! frameworks gave: `fixtures/native-motion/timings.json` has the curves with their `source`,
//! `frames.json` whole animations. scripts/platforms/convert-motion.test.mjs checks that the
//! converter still writes them.

use dui_core::motion::timing::progress;
use dui_core::motion::{Moment, MotionNote, MotionNoteKind, sample};
use dui_core::source_model::animation::{AnimationFill, AnimationTiming, AnimationTrigger};
use dui_core::source_model::{Node, PresencePhase, SourceModel, StyleProperty};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Row {
    name: String,
    timing: AnimationTiming,
    tolerance: f64,
    /// Milliseconds from the start, and the share of the way at that time.
    values: Vec<(f64, f64)>,
}

#[test]
fn converted_timings_have_the_values_of_the_platforms() {
    let rows: Vec<Row> =
        serde_json::from_str(include_str!("../../../fixtures/native-motion/timings.json"))
            .expect("fixture");
    let mut wrong = Vec::new();
    for row in &rows {
        let timing = AnimationTiming {
            fill: Some(AnimationFill::Both),
            ..row.timing.clone()
        };
        for (time, expected) in &row.values {
            let actual = progress(&timing, *time)
                .expect("timing")
                .map_or(f64::NAN, |progress| progress.value);
            if (actual - expected).abs() > row.tolerance || actual.is_nan() {
                wrong.push(format!(
                    "{} at {time} ms: {actual:.5}, not {expected}",
                    row.name
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[derive(Deserialize)]
struct Animated {
    name: String,
    /// Which half of a transition is under way.
    phase: Option<PresencePhase>,
    #[serde(default)]
    style: Vec<Value>,
    animations: Value,
    at: Vec<(f64, Expected)>,
}

#[derive(Deserialize)]
struct Expected {
    /// `a b c d e f` of the box around its centre, in pixels.
    matrix: Option<[f64; 6]>,
    opacity: Option<f64>,
}

/// The box the shares of a translation belong to.
const SIZE: [f64; 2] = [100.0, 40.0];

/// A model of one box with this style and these animations.
fn screen(row: &Animated) -> SourceModel {
    let location = json!({ "file": "a", "line": 1, "column": 1, "start": 0, "end": 6 });
    let from = json!({ "syntax": "modifier", "text": "sample", "location": location });
    let style: Vec<Value> = (row.style.iter())
        .map(
            |entry| json!({ "property": entry["property"], "value": entry["value"], "from": from }),
        )
        .collect();
    let model = json!({
        "schemaVersion": 1,
        "extractor": { "name": "test", "version": "1" },
        "files": [{ "path": "a", "language": "css", "sha256": "0".repeat(64) }],
        "components": [{ "id": "c", "name": "C", "location": location, "root": {
            "kind": "element", "id": "card", "tag": "div", "style": style,
            "children": [], "location": location
        } }],
        "animations": row.animations
    });
    SourceModel::from_json(&model.to_string()).expect("a valid model")
}

/// The drawn style of the box after `row` began at time zero.
fn drawn(
    row: &Animated,
    model: &SourceModel,
    time_ms: f64,
    property: StyleProperty,
) -> Option<Value> {
    let under_way = |trigger: &AnimationTrigger| {
        let phase = row.phase;
        !matches!(trigger, AnimationTrigger::Presence { phase: other } if Some(*other) != phase)
    };
    let started = (model.animations.iter())
        .filter(|animation| animation.trigger.as_ref().is_some_and(under_way))
        .map(|animation| (animation.id.clone(), 0.0))
        .collect();
    let sample = sample(
        model,
        &Moment {
            time_ms,
            started,
            ..Moment::default()
        },
    );
    let open = |note: &&MotionNote| !matches!(note.kind, MotionNoteKind::Waiting);
    assert_eq!(sample.notes.iter().find(open), None, "{}", row.name);
    let Node::Element(card) = &sample.model.components[0].root else {
        panic!("the box");
    };
    let entry = card.style.iter().find(|entry| entry.property == property)?;
    Some(serde_json::to_value(&entry.value).expect("a value"))
}

/// `second` after `first`.
fn then([a, b, c, d, e, f]: [f64; 6], [p, q, r, s, t, u]: [f64; 6]) -> [f64; 6] {
    [
        p * a + r * b,
        q * a + s * b,
        p * c + r * d,
        q * c + s * d,
        p * e + r * f + t,
        q * e + s * f + u,
    ]
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

fn operation(operation: &Value) -> [f64; 6] {
    let (kind, value) = (operation.as_object())
        .and_then(|fields| fields.iter().next())
        .expect("an operation");
    let length = |axis: usize| {
        let length = &value[["x", "y"][axis]];
        match length["unit"].as_str() {
            Some("percent") => number(&length["value"]) / 100.0 * SIZE[axis],
            Some("px") => number(&length["value"]),
            unit => panic!("a unit the test knows, not {unit:?}"),
        }
    };
    match kind.as_str() {
        "translate" => [1.0, 0.0, 0.0, 1.0, length(0), length(1)],
        "scale" => [number(&value["x"]), 0.0, 0.0, number(&value["y"]), 0.0, 0.0],
        "rotate" => {
            let (sin, cos) = number(&value["degrees"]).to_radians().sin_cos();
            [cos, sin, -sin, cos, 0.0, 0.0]
        }
        "rotate3d" => {
            let turn = ["x", "y", "z"].map(|axis| number(&value[axis]));
            assert_eq!(turn, [1.0, 0.0, 0.0], "the test turns around x only");
            let flat = number(&value["degrees"]).to_radians().cos();
            [1.0, 0.0, 0.0, flat, 0.0, 0.0]
        }
        other => panic!("an operation the test knows, not {other}"),
    }
}

fn matrix(transform: Option<Value>) -> [f64; 6] {
    let identity = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let Some(transform) = transform else {
        return identity;
    };
    let operations = transform["operations"].as_array().expect("operations");
    operations.iter().map(operation).fold(identity, then)
}

#[test]
fn converted_animations_draw_what_the_platforms_draw() {
    let rows: Vec<Animated> =
        serde_json::from_str(include_str!("../../../fixtures/native-motion/frames.json"))
            .expect("fixture");
    for row in &rows {
        let model = screen(row);
        for (time, expected) in &row.at {
            let place = format!("{} at {time} ms", row.name);
            if let Some(expected) = expected.matrix {
                let actual = matrix(drawn(row, &model, *time, StyleProperty::Transform));
                let close = (actual.iter().zip(expected)).all(|(a, b)| (a - b).abs() < 1e-3);
                assert!(close, "{place}: {actual:?}, not {expected:?}");
            }
            if let Some(expected) = expected.opacity {
                let actual = drawn(row, &model, *time, StyleProperty::Opacity).expect("an opacity");
                let actual = number(&actual["value"]);
                assert!(
                    (actual - expected).abs() < 1e-3,
                    "{place}: {actual}, not {expected}"
                );
            }
        }
    }
}

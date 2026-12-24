use super::*;
use crate::motion::{Moment, MotionNoteKind, Places, sample};
use serde_json::{Value, json};

fn screen(timing: Value) -> Result<SourceModel, String> {
    let location = json!({ "file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1 });
    let moved = |x: f64| {
        json!({ "kind": "transforms", "operations": [
            { "translate": { "x": { "value": x, "unit": "px" }, "y": { "value": 0, "unit": "px" } } }
        ] })
    };
    let display = json!({ "property": "display", "value": { "kind": "keyword", "value": "block" },
        "from": { "syntax": "userAgent", "text": "display: block", "location": location } });
    let model = json!({
        "schemaVersion": 1,
        "extractor": { "name": "test", "version": "1" },
        "files": [{ "path": "a.html", "language": "html", "sha256": "0".repeat(64) }],
        "components": [{ "id": "c", "name": "C", "location": location, "root": {
            "kind": "element", "id": "box", "tag": "div", "style": [display], "children": [],
            "location": location
        } }],
        "animations": [{ "id": "a", "target": "box", "location": location, "timing": timing,
            "tracks": [{ "property": "transform", "keyframes": [
                { "offset": 0, "value": moved(100.0) }, { "offset": 1, "value": moved(-100.0) }
            ] }] }]
    });
    SourceModel::from_json(&model.to_string()).map_err(|errors| format!("{errors:?}"))
}

#[test]
fn a_way_of_known_length_gives_the_duration() {
    let mut model = screen(json!({ "speed": 50 })).expect("a model");
    let ways = ways(&model);
    let [way] = ways.as_slice() else {
        panic!("one way");
    };
    let [from, to] = way.ends(&model);
    let transform = |model: &SourceModel| match &model.components[0].root {
        crate::source_model::Node::Element(element) => (element.style.iter())
            .find(|entry| entry.property == StyleProperty::Transform)
            .map(|entry| entry.value.clone()),
        _ => None,
    };
    assert_eq!(transform(&from), Some(way.from.clone()));
    assert_eq!(transform(&to), Some(way.to.clone()));

    settle(&mut model, way, (-200.0, 0.0));
    let timing = &model.animations[0].timing;
    assert_eq!((timing.duration_ms, timing.speed), (Some(4000.0), None));

    // A quarter of the way: 50 px from the start, whatever the end is.
    let moment = Moment {
        time_ms: 1000.0,
        ..Moment::default()
    };
    let sampled = sample(&model, &moment, |_| Places::new()).model;
    let Some(StyleValue::Transforms { operations }) = transform(&sampled) else {
        panic!("a transform");
    };
    let moves = operations.iter().map(|operation| match operation {
        TransformOperation::Translate(moved) => moved.translate.x.value,
        other => panic!("a move: {other:?}"),
    });
    assert_eq!(moves.sum::<f64>(), 50.0);
}

#[test]
fn a_speed_without_a_layout_is_named() {
    let model = screen(json!({ "speed": 50 })).expect("a model");
    let sample = sample(&model, &Moment::default(), |_| Places::new());
    assert!(matches!(
        sample.notes.as_slice(),
        [note] if matches!(note.kind, MotionNoteKind::Open(_))
    ));
}

#[test]
fn a_speed_is_positive_and_takes_the_place_of_a_duration() {
    assert!(screen(json!({ "speed": 0 })).is_err());
    assert!(screen(json!({ "speed": 50, "durationMs": 100 })).is_err());
}

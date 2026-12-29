//! The copies of a `CAReplicatorLayer` against what a `CARenderer` drew
//! (`fixtures/native-motion/copy-delay.json`, scripts/platforms/copy-delay.swift).

use crate::motion::{Moment, MotionNoteKind, Places, Sample, sample};
use crate::source_model::{GENERATED_COPY_TAG, Node, SourceModel, StyleProperty, StyleValue};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Recorded {
    times: Vec<f64>,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    name: String,
    delay_ms: f64,
    /// Pairs of copies of a pair of copies.
    inner_delay_ms: Option<f64>,
    fill: Option<String>,
    /// To and fro without an end.
    #[serde(default)]
    endless: bool,
    /// The app keeps the animation after its end, which then stays over in one copy only.
    #[serde(default)]
    kept: bool,
    /// The share of each copy that shows, by time.
    at: Vec<Vec<f64>>,
}

fn location() -> Value {
    json!({ "file": "a.swift", "line": 1, "column": 1, "start": 0, "end": 1 })
}

fn element(id: &str, style: &[(&str, f64)], children: Vec<Value>) -> Value {
    let declaration = |(property, value): &(&str, f64)| {
        json!({
            "property": property, "value": { "kind": "number", "value": value },
            "from": { "syntax": "modifier", "text": property, "location": location() }
        })
    };
    let style: Vec<Value> = style.iter().map(declaration).collect();
    json!({
        "kind": "element", "id": id, "tag": "div", "style": style,
        "children": children, "location": location()
    })
}

fn copies(id: &str, count: f64, delay_ms: f64, content: Value) -> Value {
    let style = [("repeatedCopies", count), ("repeatedCopyDelay", delay_ms)];
    element(id, &style, vec![content])
}

fn fade(row: &Row) -> Value {
    let key = |offset: u8, value: f64| json!({ "offset": offset, "value": { "kind": "number", "value": value } });
    let mut timing = json!({ "durationMs": 1000 });
    if let Some(fill) = &row.fill {
        timing["fill"] = json!(fill);
    }
    if row.endless {
        timing["iterations"] = json!("infinite");
        timing["direction"] = json!("alternate");
    }
    json!({
        "id": "fade", "target": "square", "location": location(), "timing": timing,
        "tracks": [{ "property": "opacity", "keyframes": [key(0, 0.2), key(1, 0.8)] }]
    })
}

fn screen(row: &Row) -> SourceModel {
    let square = element("square", &[], Vec::new());
    let root = match row.inner_delay_ms {
        Some(inner) => copies(
            "outer",
            2.0,
            row.delay_ms,
            copies("inner", 2.0, inner, square),
        ),
        None => copies("outer", 4.0, row.delay_ms, square),
    };
    let model = json!({
        "schemaVersion": 1,
        "extractor": { "name": "test", "version": "1" },
        "files": [{ "path": "a.swift", "language": "swift", "sha256": "0".repeat(64) }],
        "components": [{ "id": "c", "name": "C", "location": location(), "root": root }],
        "animations": [fade(row)]
    });
    SourceModel::from_json(&model.to_string()).expect("a valid model")
}

fn at(model: &SourceModel, time_ms: f64) -> Sample {
    let moment = Moment {
        time_ms,
        ..Moment::default()
    };
    sample(model, &moment, |_| Places::new())
}

/// The opacity of the squares in tree order.
fn shares(node: &Node, found: &mut Vec<f64>) {
    let Node::Element(element) = node else {
        return;
    };
    if element.id.ends_with("square") {
        let opacity = (element.style.iter())
            .find(|declaration| declaration.property == StyleProperty::Opacity)
            .map(|declaration| &declaration.value);
        found.push(match opacity {
            Some(StyleValue::Number { value }) => *value,
            _ => 1.0,
        });
    }
    for child in &element.children {
        shares(child, found);
    }
}

fn recorded() -> Recorded {
    let text = include_str!("../../../../../fixtures/native-motion/copy-delay.json");
    serde_json::from_str(text).expect("recorded copies")
}

#[test]
fn every_copy_plays_the_motions_later_by_the_delay() {
    let recorded = recorded();
    for row in recorded.rows.iter().filter(|row| !row.kept) {
        let model = screen(row);
        // In the very frame in which the last copy is the first to end, those drawn before it
        // still move.
        let ends = 1000.0 + 3.0 * row.delay_ms;
        let at_end = |time: f64| row.delay_ms < 0.0 && time == ends;
        for (time, expected) in recorded.times.iter().zip(&row.at) {
            if at_end(*time) {
                continue;
            }
            // The animation begins a second after the screen appears.
            let mut model = model.clone();
            model.animations[0].timing.delay_ms = Some(1000.0);
            let mut found = Vec::new();
            shares(
                &at(&model, time + 1000.0).model.components[0].root,
                &mut found,
            );
            // Without a delay the painter draws the copies from the one square.
            if found.len() == 1 {
                found = vec![found[0]; 4];
            }
            let near = (found.iter().zip(expected)).all(|(a, b)| (a - b).abs() < 0.0025);
            let place = format!("{} at {time} ms: {found:?}, not {expected:?}", row.name);
            assert!(near && found.len() == expected.len(), "{place}");
        }
    }
}

#[test]
fn copies_before_the_screen_appeared_show_the_content_at_rest() {
    let rows = recorded().rows;
    let row = |name: &str| rows.iter().find(|row| row.name == name).expect("a case");
    let of = |name, time| {
        let mut found = Vec::new();
        shares(
            &at(&screen(row(name)), time).model.components[0].root,
            &mut found,
        );
        found
    };
    assert_eq!(of("one after another", 0.0), [0.2, 1.0, 1.0, 1.0]);
    assert_eq!(of("first value before it begins", 0.0), [0.2; 4]);
}

#[test]
fn later_copies_are_elements_after_the_content_and_notes_name_the_source() {
    let mut model = screen(&recorded().rows[0]);
    let sampled = at(&model, 100.0);
    let Node::Element(outer) = &sampled.model.components[0].root else {
        panic!("an element");
    };
    let tags: Vec<&str> = (outer.children.iter())
        .map(|child| match child {
            Node::Element(child) => child.tag.as_str(),
            _ => "",
        })
        .collect();
    let copy = GENERATED_COPY_TAG;
    assert_eq!(tags, ["div", copy, copy, copy]);
    assert!(sampled.notes.is_empty() && sampled.model.animations.is_empty());

    model.animations[0].start_ms = Some(5000.0);
    let notes = at(&model, 100.0).notes;
    let [note] = notes.as_slice() else {
        panic!("one note: {notes:?}");
    };
    assert_eq!(
        (note.animation.as_str(), note.target.as_str(), &note.kind),
        ("fade", "square", &MotionNoteKind::Waiting)
    );
}

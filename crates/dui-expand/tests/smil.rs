//! SVG's SMIL animations as model animations: an `<animate>`, `<set>`, `<animateTransform>` or
//! `<animateMotion>` in a rectangle changes it the way SVG Animations 2 says.

use dui_core::motion::{Moment, MotionNoteKind, Places, sample};
use dui_core::source_model as sm;
use dui_expand::motion::{MotionExpansion, expand_with_motion};
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport};
use serde_json::{Map, Value, json};
use sm::{StyleProperty as P, StyleValue as V};
use std::collections::BTreeMap;

fn location() -> Value {
    json!({ "file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1 })
}

fn node(id: &str, tag: &str, props: &[(&str, &str)], children: Vec<Value>) -> Value {
    let props: Map<String, Value> = (props.iter())
        .map(|(name, value)| {
            (
                (*name).to_owned(),
                json!({ "kind": "literal", "value": value }),
            )
        })
        .collect();
    json!({ "kind": "element", "id": id, "tag": tag, "props": props, "children": children, "location": location() })
}

/// `html > svg > rect#box` with the animation element `animation` in the rectangle.
fn page(animation: Value) -> sm::SourceModel {
    let rect = node(
        "box",
        "rect",
        &[
            ("x", "0"),
            ("y", "0"),
            ("width", "20"),
            ("height", "20"),
            ("fill", "#ff0000"),
        ],
        vec![animation],
    );
    let svg = node(
        "svg",
        "svg",
        &[("width", "200"), ("height", "100")],
        vec![rect],
    );
    let html = node("html", "html", &[], vec![svg]);
    serde_json::from_value(json!({
        "schemaVersion": 1, "extractor": { "name": "dui-lang-html", "version": "0" },
        "files": [{ "path": "a.html", "language": "html", "sha256": "0".repeat(64) }],
        "components": [{ "id": "page", "name": "page", "location": location(), "root": html }]
    }))
    .expect("a model")
}

fn options() -> ExpandOptions {
    ExpandOptions {
        component: "page".into(),
        values: InputValues::default(),
        viewport: Some(Viewport {
            width: 800.0,
            height: Some(600.0),
            initial_font_size: 16.0,
            color_scheme: None,
            media: MediaEnvironment::default(),
        }),
        root_font_size: None,
        settled_execution: false,
        proven_container_inline_sizes: BTreeMap::new(),
    }
}

fn motion(tag: &str, props: &[(&str, &str)]) -> MotionExpansion {
    expand_with_motion(&page(node("a", tag, props, Vec::new())), &options()).expect("an expansion")
}

/// The value of the rectangle at one time.
fn at(expansion: &MotionExpansion, time_ms: f64, property: P) -> Option<V> {
    let moment = Moment {
        time_ms,
        ..Moment::default()
    };
    let sampled = sample(&expansion.expanded.model, &moment, |_| Places::new());
    assert_eq!(sampled.notes, []);
    let html = &sampled.model.components[0].root;
    let rect = html.children()[0].children()[0];
    let sm::Node::Element(element) = rect else {
        panic!("an element");
    };
    let style = element.style.iter().rev();
    style
        .filter(|entry| entry.property == property)
        .map(|entry| entry.value.clone())
        .next()
}

fn px(value: f64) -> Option<V> {
    Some(V::Length {
        value,
        unit: sm::LengthUnit::Px,
    })
}

/// The length of the rectangle at one time, which a sum of floating point steps leaves a
/// little off.
fn length_at(expansion: &MotionExpansion, time_ms: f64, property: P) -> f64 {
    match at(expansion, time_ms, property) {
        Some(V::Length {
            value,
            unit: sm::LengthUnit::Px,
        }) => value,
        other => panic!("a length, not {other:?}"),
    }
}

#[test]
fn an_attribute_goes_through_its_values_and_freezes_at_the_end() {
    let frozen = motion(
        "animate",
        &[
            ("attributeName", "x"),
            ("from", "0"),
            ("to", "100"),
            ("dur", "1s"),
            ("fill", "freeze"),
        ],
    );
    assert_eq!(frozen.notes, []);
    assert_eq!(at(&frozen, 250.0, P::ShapeX), px(25.0));
    assert_eq!(at(&frozen, 2000.0, P::ShapeX), px(100.0));
    let removed = motion(
        "animate",
        &[
            ("attributeName", "x"),
            ("from", "0"),
            ("to", "100"),
            ("dur", "1s"),
        ],
    );
    assert_eq!(at(&removed, 2000.0, P::ShapeX), px(0.0));
}

#[test]
fn the_begin_waits_and_repeats_run_again() {
    let later = motion(
        "animate",
        &[
            ("attributeName", "x"),
            ("values", "0;40;100"),
            ("keyTimes", "0;0.8;1"),
            ("dur", "1s"),
            ("begin", "1s"),
            ("repeatCount", "2"),
        ],
    );
    assert_eq!(later.notes, []);
    assert_eq!(at(&later, 500.0, P::ShapeX), px(0.0));
    assert_eq!(at(&later, 1400.0, P::ShapeX), px(20.0));
    assert!((length_at(&later, 2900.0, P::ShapeX) - 70.0).abs() < 1e-9);
}

#[test]
fn discrete_values_jump_and_a_set_holds() {
    let discrete = motion(
        "animate",
        &[
            ("attributeName", "x"),
            ("values", "0;50"),
            ("calcMode", "discrete"),
            ("dur", "1s"),
            ("fill", "freeze"),
        ],
    );
    assert_eq!(at(&discrete, 400.0, P::ShapeX), px(0.0));
    assert_eq!(at(&discrete, 600.0, P::ShapeX), px(50.0));
    let set = motion(
        "set",
        &[("attributeName", "x"), ("to", "30"), ("begin", "0.5s")],
    );
    assert_eq!(set.notes, []);
    assert_eq!(at(&set, 400.0, P::ShapeX), px(0.0));
    assert_eq!(at(&set, 5000.0, P::ShapeX), px(30.0));
}

#[test]
fn a_transform_turns_around_its_center() {
    let turned = motion(
        "animateTransform",
        &[
            ("attributeName", "transform"),
            ("type", "rotate"),
            ("from", "0 10 10"),
            ("to", "90 10 10"),
            ("dur", "1s"),
            ("fill", "freeze"),
        ],
    );
    assert_eq!(turned.notes, []);
    assert!(at(&turned, 500.0, P::Transform).is_some());
}

#[test]
fn what_is_not_converted_stays_in_the_notes() {
    for (props, reason) in [
        (
            vec![
                ("attributeName", "x"),
                ("to", "9"),
                ("dur", "1s"),
                ("begin", "click"),
            ],
            "playback",
        ),
        (
            vec![("attributeName", "points"), ("to", "9"), ("dur", "1s")],
            "not a CSS property",
        ),
        (
            vec![("attributeName", "x"), ("by", "9"), ("dur", "1s")],
            "\"by\"",
        ),
        (vec![("attributeName", "x"), ("to", "9")], "indefinite"),
    ] {
        let expansion = motion("animate", &props);
        let found = expansion
            .notes
            .iter()
            .any(|note| matches!(note.kind, MotionNoteKind::Open(text) if text.contains(reason)));
        assert!(found, "{reason}: {:?}", expansion.notes);
        assert!(expansion.expanded.model.animations.is_empty());
    }
}

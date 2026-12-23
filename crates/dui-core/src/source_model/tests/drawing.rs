//! Drawings, selections and highlights.

use super::super::*;
use super::{reference, rust_errors};
use serde_json::{Value, json};

#[test]
fn nine_slices_require_an_aware_reader_and_valid_edges() {
    let mut doc = reference();
    let style = &mut doc["components"][0]["root"]["style"][0];
    let edges = |amount: Value| json!({"top":amount,"right":amount,"bottom":amount,"left":amount});
    style["property"] = json!("borderImage");
    style["value"] = json!({
        "kind": "nineSlice",
        "source": {"kind": "linearGradient", "angle": 180,
            "stops": [{"color": "#ff0000"}, {"color": "#0000ff"}]},
        "slice": edges(json!({"value": 25, "unit": "percent"})),
        "fill": true,
        "width": edges(json!("auto")),
        "outset": edges(json!(0)),
        "repeat": {"x": "round", "y": "space"}
    });
    let text = doc.to_string();
    let model = SourceModel::from_json(&text).expect("typed nine slice");
    assert!(
        model
            .required_features()
            .contains(&ReaderFeature::StyleProperty(StyleProperty::BorderImage))
    );
    assert!(SourceModel::from_json_with_capabilities(&text, &ReaderCapabilities::base()).is_err());
    for (path, value) in [
        (
            "/value/source",
            json!({"kind": "solid", "color": "#ff0000"}),
        ),
        ("/value/slice/top", json!({"value": 4, "unit": "px"})),
        ("/value/slice/left", json!("auto")),
        ("/value/outset/top", json!({"value": 10, "unit": "percent"})),
        ("/value/width/right", json!(-1)),
        ("/value/repeat/x", json!("mirror")),
        ("/property", json!("outlineStyle")),
    ] {
        let mut bad = doc.clone();
        *bad["components"][0]["root"]["style"][0]
            .pointer_mut(path)
            .expect("pointer") = value;
        assert!(!rust_errors(&bad).is_empty(), "{path}");
    }
}

/// The arc branches of the path segments in the schema: those with plain number
/// coordinates, which are the `path()` segments.
fn schema_path_arc_branches(node: &Value, found: &mut Vec<Value>) {
    match node {
        Value::Object(map) => {
            let properties = &map.get("properties");
            if let Some(Value::Object(properties)) = properties
                && properties.get("kind").and_then(|kind| kind.get("const"))
                    == Some(&Value::from("arc"))
                && properties.get("x").and_then(|x| x.get("type")) == Some(&Value::from("number"))
            {
                found.push(node.clone());
            }
            map.values()
                .for_each(|value| schema_path_arc_branches(value, found));
        }
        Value::Array(items) => items
            .iter()
            .for_each(|value| schema_path_arc_branches(value, found)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

#[test]
fn a_path_arc_round_trips_with_the_field_names_of_the_schema() {
    let schema: Value = serde_json::from_str(include_str!(
        "../../../../../schemas/source-model.v1.schema.json"
    ))
    .expect("v1 schema");
    let mut branches = Vec::new();
    schema_path_arc_branches(&schema, &mut branches);
    assert!(!branches.is_empty(), "no path arc in the schema");
    let arc = PathSegment::Arc {
        rx: 10.0,
        ry: 5.0,
        rotation: 30.0,
        large_arc: true,
        sweep: false,
        x: 20.0,
        y: 10.0,
    };
    let written = serde_json::to_value(&arc).expect("arc");
    let keys: std::collections::BTreeSet<&str> = written
        .as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect();
    for branch in &branches {
        let properties: std::collections::BTreeSet<&str> = branch["properties"]
            .as_object()
            .expect("properties")
            .keys()
            .map(String::as_str)
            .collect();
        assert!(
            keys.is_subset(&properties),
            "{keys:?} not in {properties:?}"
        );
        for required in branch["required"].as_array().expect("required") {
            assert!(
                keys.contains(required.as_str().expect("name")),
                "{required}"
            );
        }
    }
    assert_eq!(written["largeArc"], Value::Bool(true));
    let read: PathSegment = serde_json::from_value(written).expect("read back");
    assert_eq!(read, arc);
    // The spelling written before the schema's was read again.
    let legacy: PathSegment = serde_json::from_value(serde_json::json!({
        "kind": "arc", "rx": 10, "ry": 5, "rotation": 30, "large_arc": true,
        "sweep": false, "x": 20, "y": 10
    }))
    .expect("legacy arc");
    assert_eq!(legacy, arc);
}

#[test]
fn a_text_selection_names_text_nodes_at_character_boundaries_in_order() {
    let with = |start: Value, end: Value| {
        let mut document = reference();
        document["textSelection"] = json!({ "start": start, "end": end });
        rust_errors(&document)
    };
    let point = |node: &str, offset: usize| json!({ "node": node, "offset": offset });
    let open = "src/Orders.tsx#Orders@0.1.0.0.0";
    let all = "src/Orders.tsx#Orders@0.1.0.1.0";
    // "Show open" to "Show all", across two nodes.
    assert!(with(point(open, 5), point(all, 4)).is_empty());
    assert!(with(point(open, 9), point(open, 9)).is_empty());
    let errors = with(point(all, 0), point(open, 0));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("start must not come after end")),
        "{errors:?}"
    );
    let errors = with(point(open, 10), point(all, 0));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("not a character boundary")),
        "{errors:?}"
    );
    let errors = with(point("missing", 0), point(all, 0));
    assert!(
        errors.iter().any(|e| e.contains("names no text node")),
        "{errors:?}"
    );
    let other = "src/Settings.tsx#Settings@0.0.0";
    let errors = with(point(open, 0), point(other, 0));
    assert!(
        errors.iter().any(|e| e.contains("same component")),
        "{errors:?}"
    );
    // A node whose text is an item of a list has no literal text to count in.
    let item = "src/Orders.tsx#Orders@0.2.1.0.0.0.0.0";
    let errors = with(point(item, 0), point(item, 0));
    assert!(
        errors.iter().any(|e| e.contains("not literal")),
        "{errors:?}"
    );
    // A multi-byte character: "é" is two bytes.
    fn text_of<'a>(value: &'a mut Value, id: &str) -> Option<&'a mut Value> {
        if value.get("kind") == Some(&json!("text")) && value.get("id") == Some(&json!(id)) {
            return value.pointer_mut("/parts/0/value");
        }
        match value {
            Value::Object(map) => map.values_mut().find_map(|child| text_of(child, id)),
            Value::Array(items) => items.iter_mut().find_map(|child| text_of(child, id)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => None,
        }
    }
    let mut document = reference();
    document["textSelection"] = json!({ "start": point(open, 0), "end": point(open, 1) });
    *text_of(&mut document, open).expect("text") = json!("é");
    let errors = rust_errors(&document);
    assert!(
        errors
            .iter()
            .any(|e| e.contains("not a character boundary")),
        "{errors:?}"
    );
}

#[test]
fn a_highlight_condition_and_a_selection_need_an_aware_reader() {
    let mut document = reference();
    document["textSelection"] = json!({
        "start": { "node": "src/Orders.tsx#Orders@0.0.0", "offset": 0 },
        "end": { "node": "src/Orders.tsx#Orders@0.0.0", "offset": 3 }
    });
    let model = SourceModel::from_json(&document.to_string()).expect("valid");
    assert!(
        model
            .required_features()
            .contains(&ReaderFeature::TextSelection)
    );
    assert!(
        model
            .validate_reader_capabilities(&ReaderCapabilities::base())
            .is_err()
    );
    assert!(
        model
            .validate_reader_capabilities(&ReaderCapabilities::current())
            .is_ok()
    );
}

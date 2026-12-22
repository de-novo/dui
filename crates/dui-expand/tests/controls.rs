//! A platform control of the source model leaves the expansion as drawn parts.

use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, MediaEnvironment, Viewport, expand_model};
use serde_json::{Value, json};

fn model(kind: &str) -> sm::SourceModel {
    let location = json!({ "file": "A.kt", "line": 1, "column": 1, "start": 0, "end": 1 });
    let text = json!({ "kind": "text", "id": "label", "location": location,
                       "parts": [{ "kind": "literal", "value": "Wi-Fi" }] });
    let control = json!({ "kind": kind, "look": "material3", "state": ["checked"],
                          "slots": { "label": ["label"] } });
    let model = json!({
        "schemaVersion": 1,
        "extractor": { "name": "test", "version": "1" },
        "files": [{ "path": "A.kt", "language": "kotlin", "sha256": "0".repeat(64) }],
        "components": [{ "id": "A.kt#A", "name": "A", "location": location, "root": {
            "kind": "element", "id": "root", "tag": "Switch", "location": location,
            "control": control, "children": [text],
        } }],
    });
    sm::SourceModel::from_json(&model.to_string()).expect("a valid model")
}

fn expand(kind: &str, scheme: Option<sm::ColorScheme>) -> (sm::SourceModel, String, u64) {
    let expanded = expand_model(
        &model(kind),
        &ExpandOptions {
            component: "A.kt#A".into(),
            values: InputValues::default(),
            viewport: Some(Viewport {
                width: 390.0,
                height: Some(844.0),
                initial_font_size: 16.0,
                media: MediaEnvironment {
                    prefers_color_scheme: scheme,
                    ..Default::default()
                },
                color_scheme: None,
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("the model expands");
    sm::validate(&expanded.model).expect("the parts are a valid model");
    let json = serde_json::to_value(&expanded.model).expect("json");
    let tree = json.pointer("/components/0/root").map(Value::to_string);
    (
        expanded.model,
        tree.expect("a tree"),
        expanded.report.placeholders,
    )
}

#[test]
fn a_control_is_drawn_in_the_scheme_of_the_viewport() {
    // m3.material.io: the checked track is primary, #6750A4 in light and #D0BCFF in dark.
    let (_, light, undrawn) = expand("switch", None);
    assert!(light.contains("#6750a4"), "{light}");
    assert!(light.contains("Wi-Fi"));
    assert_eq!(undrawn, 0);
    let (_, dark, _) = expand("switch", Some(sm::ColorScheme::Dark));
    assert!(dark.contains("#d0bcff"), "{dark}");
    assert!(!dark.contains("#6750a4"));
}

#[test]
fn a_kind_without_a_look_is_a_placeholder_with_its_content() {
    let (model, tree, undrawn) = expand("teleporter", None);
    assert!(tree.contains("no published description of a teleporter"));
    assert!(tree.contains("Wi-Fi"));
    assert_eq!(undrawn, 1);
    // Expanding the result again adds nothing.
    let mut again = model.clone();
    dui_core::controls::expand(&mut again, sm::ColorScheme::Light).expect("nothing to draw");
    assert_eq!(again, model);
}

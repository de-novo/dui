//! Shadow roots, their slots and their sheets.

use super::super::*;
use super::{reference, rust_errors};
use serde_json::{Value, json};

fn shadow_representation_document() -> Value {
    let mut document = reference();
    let root = &mut document["components"][0]["root"];
    let location = root["location"].clone();
    let light_id = root["children"][0]["id"].clone();
    root["shadowRoot"] = json!({
        "version": 1,
        "mode": "open",
        "slotAssignment": "named",
        "projection": "represented",
        "children": [
            {
                "kind": "element",
                "id": "runtime-shadow/style",
                "tag": "style",
                "children": [],
                "location": location
            },
            {
                "kind": "element",
                "id": "runtime-shadow/slot",
                "tag": "slot",
                "children": [],
                "location": location
            }
        ],
        "slots": [{
            "slot": "runtime-shadow/slot",
            "name": "",
            "assigned": [{"kind":"element","node":light_id}]
        }],
        "styleSheets": [{
            "kind": "style",
            "owner": "runtime-shadow/style",
            "status": "readable",
            "cssText": ":host { color: rgb(1, 2, 3); }"
        }]
    });
    document
}

#[test]
fn shadow_root_evidence_is_additive_versioned_and_semantically_valid() {
    let document = shadow_representation_document();
    let serialized = document.to_string();
    let model = SourceModel::from_json(&serialized).expect("represented shadow evidence");
    assert!(
        model
            .required_features()
            .contains(&ReaderFeature::ShadowRoot)
    );
    let errors = SourceModel::from_json_with_capabilities(&serialized, &ReaderCapabilities::base())
        .expect_err("strict base reader rejects shadow evidence");
    assert!(errors.iter().any(|error| {
        error.message.contains("ShadowRoot") && error.pointer.ends_with("/shadowRoot")
    }));
    let round_trip = SourceModel::from_json(&model.to_json().expect("serialize"))
        .expect("shadow evidence round trip");
    assert_eq!(round_trip, model);
}

#[test]
fn closed_shadow_root_is_unknown_never_empty() {
    let mut document = reference();
    let root = &mut document["components"][0]["root"];
    root["shadowRoot"] = json!({
        "version": 1,
        "mode": "closed",
        "slotAssignment": "named",
        "projection": "omitted",
        "omittedCause": "closed"
    });
    let serialized = document.to_string();
    let model = SourceModel::from_json(&serialized).expect("closed omission is explicit evidence");
    assert!(
        model
            .required_features()
            .contains(&ReaderFeature::ShadowRoot)
    );

    for mutation in [
        json!({"children": []}),
        json!({"projection": "represented"}),
        json!({"omittedCause": "truncated"}),
    ] {
        let mut invalid = document.clone();
        let shadow = &mut invalid["components"][0]["root"]["shadowRoot"];
        for (key, value) in mutation.as_object().expect("mutation") {
            shadow[key] = value.clone();
        }
        let errors = rust_errors(&invalid);
        assert!(
            !errors.is_empty(),
            "closed-root mutation {mutation} must be rejected"
        );
    }
}

#[test]
fn represented_shadow_root_requires_complete_slot_and_stylesheet_lists() {
    for key in ["slots", "styleSheets"] {
        let mut invalid = shadow_representation_document();
        invalid["components"][0]["root"]["shadowRoot"]
            .as_object_mut()
            .expect("shadow")
            .remove(key);
        let errors = rust_errors(&invalid);
        assert!(!errors.is_empty(), "missing {key} must be rejected");
    }
}

#[test]
fn shadow_slot_and_stylesheet_references_stay_inside_their_trees() {
    for mutation in [
        json!({"slots": [{"slot":"missing","name":"","assigned":[]}]}),
        json!({"slots": [{"slot":"runtime-shadow/slot","name":"","assigned":[{"kind":"element","node":"missing-light"}]}]}),
        json!({"slots": [{"slot":"runtime-shadow/slot","name":"","assigned":[{"kind":"text","node":"src/Orders.tsx#Orders@0.0"}]}]}),
        json!({"styleSheets": [{"kind":"style","owner":"missing","status":"readable","cssText":""}]}),
        json!({"styleSheets": [{"kind":"adopted","status":"readable","cssText":""},{"kind":"style","owner":"runtime-shadow/style","status":"readable","cssText":""}]}),
        json!({"styleSheets": [{"kind":"style","owner":"runtime-shadow/style","status":"unreadable","cssText":"x"}]}),
    ] {
        let mut invalid = shadow_representation_document();
        let shadow = &mut invalid["components"][0]["root"]["shadowRoot"];
        for (key, value) in mutation.as_object().expect("mutation") {
            shadow[key] = value.clone();
        }
        let errors = rust_errors(&invalid);
        assert!(
            !errors.is_empty(),
            "shadow mutation {mutation} must be rejected"
        );
    }
}

#[test]
fn a_shadow_tree_that_is_not_drawn_is_named_once_for_each_kind_of_element() {
    fn host(model: &mut SourceModel) -> &mut Element {
        match &mut model.components[0].root {
            Node::Element(element) => element,
            other => panic!("the root is an element: {}", other.id()),
        }
    }
    let plain = SourceModel::from_json(&reference().to_string()).expect("model");
    assert!(plain.undrawn_content().is_empty());

    let document = shadow_representation_document().to_string();
    let mut model = SourceModel::from_json(&document).expect("model");
    host(&mut model).tag = "x-card".to_owned();
    assert_eq!(
        model.undrawn_content(),
        ["<x-card>: its content is missing"]
    );

    let mut two = model.clone();
    two.components.push(model.components[0].clone());
    assert_eq!(
        two.undrawn_content(),
        ["2 <x-card>: their content is missing"]
    );

    // A page inside a frame is part of the page.
    let mut framed = plain;
    host(&mut framed).embedded_document = Some(Box::new(model.clone()));
    assert_eq!(
        framed.undrawn_content(),
        ["<x-card>: its content is missing"]
    );

    // What the page hides is not missing.
    let mut hidden = model.clone();
    let style = json!({"property": "display", "value": {"kind": "keyword", "value": "none"},
        "from": {"syntax": "stylesheet", "text": "display: none",
            "location": reference()["components"][0]["root"]["location"]}});
    host(&mut hidden).style = vec![serde_json::from_value(style).expect("style")];
    assert!(hidden.undrawn_content().is_empty());

    // An empty tree without a sheet is drawn as it is: empty.
    let tree = host(&mut model).shadow_root.as_mut().expect("tree");
    tree.children = Some(Vec::new());
    tree.slots = Some(Vec::new());
    tree.style_sheets = Some(Vec::new());
    assert!(model.undrawn_content().is_empty());
}

#[test]
fn what_a_page_used_and_dui_does_not_have_is_named_as_it_is() {
    let mut document = reference();
    let said = |code: &str| json!({"code": code, "message": "Not supported here: Api"});
    document["diagnostics"] = json!([said("another-note"), said(NOT_SUPPORTED)]);
    let model = SourceModel::from_json(&document.to_string()).expect("model");
    assert_eq!(model.undrawn_content(), ["Not supported here: Api"]);
}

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

/// The reference with `children` as the shadow tree of its root.
fn sheetless(children: Value) -> SourceModel {
    let mut document = shadow_representation_document();
    let root = &mut document["components"][0]["root"];
    root["tag"] = json!("x-time");
    root["shadowRoot"]["children"] = children;
    root["shadowRoot"]["slots"] = json!([]);
    root["shadowRoot"]["styleSheets"] = json!([]);
    SourceModel::from_json(&document.to_string()).expect("model")
}

fn shadow_node(tag: &str, props: Value) -> Value {
    let location = reference()["components"][0]["root"]["location"].clone();
    let text = json!({"kind": "text", "id": "shadow/text", "location": location,
        "parts": [{"kind": "literal", "value": "2 hours ago"}]});
    json!({"kind": "element", "id": "shadow/span", "tag": tag, "props": props,
        "children": [text], "location": location})
}

#[test]
fn a_tree_of_text_and_plain_spans_takes_the_place_of_the_light_children() {
    let literal = |value: &str| json!({"kind": "literal", "value": value});
    let span = |props: Value| shadow_node("span", props);
    let mut model = sheetless(json!([span(
        json!({"part": literal("root"), "class": literal("time"), "className": literal("time")})
    )]));
    assert!(model.undrawn_content().is_empty());
    let root = &mut model.components[0].root;
    assert!(root.has_generated_boxes());
    root.attach_generated_boxes();
    assert!(!root.has_generated_boxes());
    let ids: Vec<_> = root.children().iter().map(|child| child.id()).collect();
    assert_eq!(ids, ["shadow/span"]);

    // Anything that has a look which nobody computes in the tree keeps it from being drawn.
    let unread = json!([{"syntax": "stylesheet", "text": "::part()", "reason": "not applied",
        "location": reference()["components"][0]["root"]["location"]}]);
    let mut part = span(json!({"part": literal("root")}));
    part["unresolvedStyle"] = unread;
    let nested = {
        let mut outer = span(json!({}));
        outer["id"] = json!("shadow/outer");
        outer["children"] = json!([shadow_node("b", json!({}))]);
        outer
    };
    for undrawn in [
        shadow_node("b", json!({})),
        span(json!({"hidden": literal("")})),
        span(json!({"data-dui-execution-inline-style": literal("color: red")})),
        part,
        nested,
    ] {
        let mut model = sheetless(json!([undrawn.clone()]));
        assert_eq!(
            model.undrawn_content(),
            ["<x-time>: its content is missing"],
            "{undrawn}"
        );
        let before = model.clone();
        model.components[0].root.attach_generated_boxes();
        assert_eq!(model, before, "{undrawn}");
    }
}

#[test]
fn a_page_with_one_drawn_and_one_undrawn_tree_names_the_undrawn_one() {
    let mut model = sheetless(json!([shadow_node("span", json!({}))]));
    let card = SourceModel::from_json(&shadow_representation_document().to_string());
    let mut card = card.expect("model").components.remove(0);
    if let Node::Element(element) = &mut card.root {
        element.tag = "x-card".to_owned();
    }
    model.components.push(card);
    assert_eq!(
        model.undrawn_content(),
        ["<x-card>: its content is missing"]
    );
}

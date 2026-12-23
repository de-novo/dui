//! Classes and attributes of one component instance.

use crate::support::cases::expand;
use crate::support::model::{
    class, close_static_document, declaration, element, location, model, model_components,
};
use crate::support::rules::{rule, width_rule};
use crate::support::values::{target, width};
use dui_core::source_model as sm;
use serde_json::{Value, json};

#[test]
fn caller_class_provenance_survives_component_inlining() {
    let child_root = json!({
        "kind":"element","id":"child@0","tag":"div",
        "props":{"className":{"kind":"slot","slot":"child.className","path":[]}},
        "style":[],"children":[],"location":location(),
    });
    let child = json!({"id":"child","name":"child","location":location(),"root":child_root,
        "slots":[{"id":"child.className","name":"className","kind":"prop","optional":true,"type":{"kind":"unknown"},"source":"className","origin":"syntax","location":location()}]});
    let instance = json!({"kind":"instance","id":"root@instance","component":"child",
        "props":{"className":{"kind":"literal","value":"caller-class"}},"location":location()});
    let root = json!({"kind":"element","id":"root@0","tag":"section","props":{},"style":[],"children":[instance],"location":location()});
    let source: sm::SourceModel = serde_json::from_value(json!({
        "schemaVersion":1,"extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components":[child,{"id":"root","name":"root","location":location(),"root":root}]
    })).expect("model");
    let expanded = expand(&source, None);
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(child) = &root.children[0] else {
        panic!("child")
    };
    let evidence = child
        .class_evidence
        .as_ref()
        .expect("caller class evidence");
    let fact = evidence
        .classes
        .iter()
        .find(|fact| fact.name == "caller-class")
        .expect("caller class");
    assert_eq!(fact.presence, sm::ElementClassPresence::Present);
    assert!(
        fact.sources
            .iter()
            .any(|source| source.instance == "root@instance" && source.prop == "className"),
        "{fact:#?}"
    );
}

#[test]
fn exact_instance_class_closure_proves_unpassed_caller_classes_absent() {
    fn slot(component: &str, name: &str) -> Value {
        json!({
            "id":format!("{component}.{name}"),"name":name,"kind":"prop",
            "type":{"kind":"unknown"},"source":name,"origin":"syntax","location":location(),
        })
    }
    let mut child_root = element(
        "child@0",
        "div",
        "base",
        vec![],
        vec![declaration("width", "width")],
    );
    child_root["props"]["className"] = json!({"kind":"array","items":[
        {"kind":"literal","value":"base"},
        {"kind":"slot","slot":"child.className"},
    ]});
    let child = json!({
        "id":"child","name":"child","location":location(),
        "slots":[slot("child","className")],"root":child_root,
    });
    let instance = json!({
        "kind":"instance","id":"instance@0","component":"child","props":{},"location":location(),
    });
    let root = element("root@0", "section", "shell", vec![instance], vec![]);
    let root_component = json!({"id":"root","name":"root","location":location(),"root":root});
    let source = model_components(
        vec![child, root_component],
        vec![
            width_rule("r1", json!({"compounds":[class(&["base"])]}), 1, 10.0),
            width_rule("r2", json!({"compounds":[class(&["caller"])]}), 2, 42.0),
        ],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(child) = &root.children[0] else {
        panic!("expanded child")
    };
    assert!(
        matches!(width(child), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "an omitted className prop closes the exact-instance class list: {child:#?}"
    );
}

fn dynamic_class_template_model(instance_props: Value) -> sm::SourceModel {
    fn prop_slot(component: &str, name: &str) -> Value {
        json!({
            "id":format!("{component}.{name}"),"name":name,"kind":"prop","optional":true,
            "type":{"kind":"unknown"},"source":name,"origin":"syntax","location":location(),
        })
    }
    let child_location = json!({"file":"src/test.tsx","line":10,"column":1,"start":100,"end":200});
    let mut child_root = element(
        "child@0",
        "div",
        "",
        vec![],
        vec![json!({
            "property":"width",
            "value":{"kind":"length","value":42,"unit":"px"},
            "from":{"syntax":"stylesheet","text":"width:42px","location":child_location},
        })],
    );
    child_root["location"] = child_location;
    child_root["props"]["className"] = json!({
        "kind":"binary","operator":"+",
        "left":{"kind":"literal","value":"base"},
        "right":{"kind":"conditional",
            "condition":{"kind":"slot","slot":"child.className","path":[]},
            "consequent":{"kind":"binary","operator":"+",
                "left":{"kind":"literal","value":" "},
                "right":{"kind":"slot","slot":"child.className","path":[]}},
            "alternate":{"kind":"literal","value":""}},
    });
    let child = json!({
        "id":"child","name":"child","location":location(),
        "slots":[prop_slot("child","className")],"root":child_root,
    });
    let instance = json!({
        "kind":"instance","id":"instance@0","component":"child","props":instance_props,
        "location":{"file":"src/test.tsx","line":20,"column":1,"start":300,"end":400},
    });
    let root = element("root@0", "section", "shell", vec![instance], vec![]);
    let root_component = json!({"id":"root","name":"root","location":location(),"root":root});
    model_components(
        vec![child, root_component],
        vec![
            width_rule("r1", json!({"compounds":[class(&["base"])]}), 1, 10.0),
            width_rule("r2", json!({"compounds":[class(&["caller"])]}), 2, 42.0),
        ],
        vec![],
    )
}

fn expanded_instance_child(expanded: &dui_expand::ExpandedModel) -> sm::Element {
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(child) = &root.children[0] else {
        panic!("expanded child")
    };
    child.clone()
}

#[test]
fn absent_optional_class_prop_reproves_a_dynamic_template_to_the_concrete_winner() {
    let expanded = expand(&dynamic_class_template_model(json!({})), Some(800.0));
    let child = expanded_instance_child(&expanded);
    assert!(
        child
            .class_evidence
            .as_ref()
            .is_some_and(|evidence| evidence.closed),
        "the omitted optional class prop closes this instance's class evidence: {child:#?}"
    );
    assert!(
        matches!(width(&child), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the proven instance class list must disprove the caller-only challenger: {child:#?}"
    );
}

#[test]
fn unknown_optional_class_prop_still_degrades_a_dynamic_template_to_unresolved() {
    let expanded = expand(
        &dynamic_class_template_model(json!({
            "className":{"kind":"opaque","text":"runtimeClassName","reads":[]}
        })),
        Some(800.0),
    );
    let child = expanded_instance_child(&expanded);
    assert!(
        child
            .class_evidence
            .as_ref()
            .is_some_and(|evidence| !evidence.closed),
        "an opaque caller class must keep the instance class set open: {child:#?}"
    );
    assert!(
        matches!(width(&child), Some(sm::StyleValue::Unresolved { .. })),
        "the unproven caller class keeps an equally or higher ranked candidate uncertain: {child:#?}"
    );
}

#[test]
fn evaluated_absent_source_props_prove_attributes_absent_for_the_instance() {
    fn prop_slot(component: &str, name: &str) -> Value {
        json!({
            "id":format!("{component}.{name}"),"name":name,"kind":"prop","optional":true,
            "type":{"kind":"unknown"},"source":name,"origin":"syntax","location":location(),
        })
    }
    let child_location = json!({"file":"src/test.tsx","line":30,"column":1,"start":500,"end":600});
    let mut child_root = element(
        "child@0",
        "button",
        "base",
        vec![],
        vec![declaration("width", "width")],
    );
    child_root["location"] = child_location;
    child_root["props"]["aria-pressed"] = json!({"kind":"slot","slot":"child.pressed","path":[]});
    let child = json!({
        "id":"child","name":"child","location":location(),
        "slots":[prop_slot("child","pressed")],"root":child_root,
    });
    let instance = json!({
        "kind":"instance","id":"instance@0","component":"child","props":{},
        "location":{"file":"src/test.tsx","line":40,"column":1,"start":700,"end":800},
    });
    let root = element("root@0", "section", "shell", vec![instance], vec![]);
    let root_component = json!({"id":"root","name":"root","location":location(),"root":root});
    let base = width_rule("r1", json!({"compounds":[class(&["base"])]}), 1, 10.0);
    let pressed = rule(
        "r2",
        ".base[aria-pressed=true]",
        json!({"compounds":[{"classes":["base"],"attributes":[{"name":"aria-pressed","operator":"equals","value":"true"}]}]}),
        ([0, 2, 0], None, 2, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":42.0,"unit":"px"}})],
        json!(null),
    );
    let expanded = expand(
        &model_components(vec![child, root_component], vec![base, pressed], vec![]),
        Some(800.0),
    );
    let child = expanded_instance_child(&expanded);
    assert!(
        matches!(width(&child), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the omitted prop evaluates to no rendered aria attribute, so the pressed challenger is absent: {child:#?}"
    );
}

#[test]
fn open_dynamic_class_evidence_does_not_keep_guessed_stylesheet_values() {
    let shared_location = json!({"file":"src/test.tsx","line":2,"column":1,"start":2,"end":3});
    let mut target_node = element(
        "target@0",
        "div",
        "",
        vec![],
        vec![json!({
            "property":"color",
            "value":{"kind":"color","value":"#ff0000"},
            "from":{"syntax":"stylesheet","text":"color:#ff0000","location":shared_location},
        })],
    );
    target_node["propSources"] = json!([
        {"kind":"object","properties":{"className":{"kind":"opaque","text":"runtimeClassName","reads":[]}}},
    ]);
    target_node["location"] = shared_location.clone();
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let red = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ff0000"}})],
        json!(null),
    );
    let expanded = expand(&model(root, vec![red], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        !target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Color
                && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == "#ff0000")
        }),
        "a dynamic class that cannot be proven closed must not preserve a guessed concrete cascade value: {target:#?}"
    );
}

#[test]
fn repeated_component_instances_each_keep_closed_dom_attribute_proof() {
    let base_color = rule(
        "r1",
        ".ctrl",
        json!({"compounds":[class(&["ctrl"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#191919"}})],
        json!(null),
    );
    let pressed_color = rule(
        "r2",
        ".ctrl[aria-pressed=true]",
        json!({"compounds":[{"classes":["ctrl"],"attributes":[{"name":"aria-pressed","operator":"equals","value":"true"}]}]}),
        ([0, 2, 0], None, 2, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ffffff"}})],
        json!(null),
    );
    let icon_border = rule(
        "r3",
        "svg",
        json!({"compounds":[{"tag":"svg"}]}),
        ([0, 0, 1], None, 3, false),
        "border-top-color",
        vec![
            json!({"cssProperty":"border-top-color","value":{"kind":"keyword","value":"currentcolor"}}),
        ],
        json!(null),
    );
    let btn_loc = json!({"file":"src/test.tsx","line":10,"column":1,"start":100,"end":120});
    let svg_loc = json!({"file":"src/test.tsx","line":11,"column":1,"start":121,"end":140});
    let button_component = json!({
        "id": "src/test.tsx#Ctrl",
        "name": "Ctrl",
        "location": btn_loc,
        "slots": [{
            "id": "src/test.tsx#Ctrl.pressed",
            "name": "pressed",
            "kind": "prop",
            "type": {"kind": "boolean"},
            "optional": true,
            "origin": "syntax",
            "location": btn_loc,
        }],
        "root": {
            "kind": "element",
            "id": "src/test.tsx#Ctrl@0",
            "tag": "button",
            "props": {
                "className": {"kind": "literal", "value": "ctrl"},
                "aria-pressed": {"kind": "slot", "slot": "src/test.tsx#Ctrl.pressed"},
            },
            "style": [],
            "children": [{
                "kind": "element",
                "id": "src/test.tsx#Ctrl@0.0",
                "tag": "svg",
                "props": {},
                "style": [],
                "children": [],
                "location": svg_loc,
            }],
            "location": btn_loc,
        },
    });
    let root_component = json!({
        "id": "root",
        "name": "root",
        "location": location(),
        "root": {
            "kind": "element",
            "id": "root@0",
            "tag": "div",
            "props": {},
            "style": [],
            "children": [
                {"kind": "instance", "id": "inst@0", "component": "src/test.tsx#Ctrl", "props": {}, "children": [], "location": location()},
                {"kind": "instance", "id": "inst@1", "component": "src/test.tsx#Ctrl", "props": {}, "children": [], "location": location()},
                {"kind": "instance", "id": "inst@2", "component": "src/test.tsx#Ctrl", "props": {"pressed": {"kind": "literal", "value": true}}, "children": [], "location": location()},
            ],
            "location": location(),
        },
    });
    let mut source = model_components(
        vec![root_component, button_component],
        vec![base_color, pressed_color, icon_border],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded
        .model
        .components
        .iter()
        .find(|component| component.id == "root")
        .expect("root component")
        .root
    else {
        panic!("expected root element");
    };
    let expected = ["#191919", "#191919", "#ffffff"];
    assert_eq!(root.children.len(), expected.len());
    for (index, expected_color) in expected.iter().enumerate() {
        let sm::Node::Element(button) = &root.children[index] else {
            panic!("expected button at index {index}");
        };
        assert!(
            button.style.iter().any(|declaration| {
                declaration.property == sm::StyleProperty::Color
                    && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == expected_color)
            }),
            "button {index} should resolve color {expected_color}: {button:#?}"
        );
        let sm::Node::Element(svg) = &button.children[0] else {
            panic!("expected svg child at index {index}");
        };
        assert!(
            svg.style.iter().any(|declaration| {
                declaration.property == sm::StyleProperty::BorderTopColor
                    && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == expected_color)
            }),
            "svg {index} should resolve currentcolor border-top-color {expected_color}: {svg:#?}"
        );
    }
}

#[test]
fn repeated_component_instances_do_not_clobber_open_spread_across_siblings() {
    let base_color = rule(
        "r1",
        ".ctrl",
        json!({"compounds":[class(&["ctrl"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#191919"}})],
        json!(null),
    );
    let pressed_color = rule(
        "r2",
        ".ctrl[aria-pressed=true]",
        json!({"compounds":[{"classes":["ctrl"],"attributes":[{"name":"aria-pressed","operator":"equals","value":"true"}]}]}),
        ([0, 2, 0], None, 2, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ffffff"}})],
        json!(null),
    );
    let btn_loc = json!({"file":"src/test.tsx","line":10,"column":1,"start":100,"end":120});
    let button_component = json!({
        "id": "src/test.tsx#Ctrl",
        "name": "Ctrl",
        "location": btn_loc,
        "slots": [{
            "id": "src/test.tsx#Ctrl....rest",
            "name": "...rest",
            "kind": "prop",
            "type": {"kind": "unknown"},
            "origin": "syntax",
            "location": btn_loc,
        }],
        "root": {
            "kind": "element",
            "id": "src/test.tsx#Ctrl@0",
            "tag": "button",
            "propSources": [{"kind": "slot", "slot": "src/test.tsx#Ctrl....rest"}],
            "props": {
                "className": {"kind": "literal", "value": "ctrl"},
            },
            "style": [],
            "children": [],
            "location": btn_loc,
        },
    });
    let root_component = json!({
        "id": "root",
        "name": "root",
        "location": location(),
        "root": {
            "kind": "element",
            "id": "root@0",
            "tag": "div",
            "props": {},
            "style": [],
            "children": [
                {
                    "kind": "instance",
                    "id": "inst@0",
                    "component": "src/test.tsx#Ctrl",
                    "propSources": [{"kind": "opaque", "text": "dynamicProps"}],
                    "props": {},
                    "children": [],
                    "location": location(),
                },
                {
                    "kind": "instance",
                    "id": "inst@1",
                    "component": "src/test.tsx#Ctrl",
                    "props": {},
                    "children": [],
                    "location": location(),
                },
            ],
            "location": location(),
        },
    });
    let source = model_components(
        vec![root_component, button_component],
        vec![base_color, pressed_color],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded
        .model
        .components
        .iter()
        .find(|component| component.id == "root")
        .expect("root component")
        .root
    else {
        panic!("expected root element");
    };
    let sm::Node::Element(open_button) = &root.children[0] else {
        panic!("expected first button");
    };
    assert!(
        open_button.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Color
                && matches!(declaration.value, sm::StyleValue::Unresolved { .. })
        }),
        "an instance with an unproven spread must stay unresolved even when a sibling is closed: {open_button:#?}"
    );
    let sm::Node::Element(closed_button) = &root.children[1] else {
        panic!("expected second button");
    };
    assert!(
        closed_button.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Color
                && matches!(&declaration.value, sm::StyleValue::Color { value, .. } if value == "#191919")
        }),
        "a closed sibling instance still proves color #191919: {closed_button:#?}"
    );
}

#[test]
fn unproven_prop_with_undefined_placeholder_is_not_treated_as_absent() {
    let base_color = rule(
        "r1",
        ".ctrl",
        json!({"compounds":[class(&["ctrl"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#191919"}})],
        json!(null),
    );
    let pressed_color = rule(
        "r2",
        ".ctrl[aria-pressed=true]",
        json!({"compounds":[{"classes":["ctrl"],"attributes":[{"name":"aria-pressed","operator":"equals","value":"true"}]}]}),
        ([0, 2, 0], None, 2, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#ffffff"}})],
        json!(null),
    );
    let root_component = json!({
        "id": "root",
        "name": "root",
        "location": location(),
        "slots": [{
            "id": "root.pressed",
            "name": "pressed",
            "kind": "prop",
            "type": {"kind": "boolean"},
            "optional": true,
            "origin": "syntax",
            "location": location(),
        }],
        "root": {
            "kind": "element",
            "id": "root@0",
            "tag": "button",
            "props": {
                "className": {"kind": "literal", "value": "ctrl"},
                "aria-pressed": {"kind": "slot", "slot": "root.pressed"},
            },
            "style": [],
            "children": [],
            "location": location(),
        },
    });
    let source = model_components(
        vec![root_component],
        vec![base_color, pressed_color],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(button) = &expanded
        .model
        .components
        .iter()
        .find(|component| component.id == "root")
        .expect("root component")
        .root
    else {
        panic!("expected root button");
    };
    assert!(
        button.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Color
                && matches!(declaration.value, sm::StyleValue::Unresolved { .. })
        }),
        "an unproven root prop must keep [aria-pressed=true] uncertain: {button:#?}"
    );
}

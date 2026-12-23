use crate::tests::support::{
    class_evidence, component, element, expand, expand_class_expr, location, model, registry_class,
    root_component, slot, slot_expr,
};
use dui_core::source_model as sm;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[test]
fn clsx_combines_strings_arrays_objects_and_unproven_inputs() {
    let clsx = registry_class(
        "clsx",
        vec![
            json!({"kind":"literal","value":"base"}),
            json!({"kind":"array","items":[{"kind":"literal","value":"nested"},{"kind":"literal","value":false}]}),
            json!({"kind":"object","properties":{"on":{"kind":"literal","value":true},"off":{"kind":"literal","value":false}}}),
            json!({"kind":"object","properties":{"maybe":slot_expr("root","flag")}}),
            slot_expr("root", "className"),
        ],
        Value::Null,
    );
    let expanded = expand_class_expr(
        clsx,
        BTreeMap::from([("root.className".to_owned(), json!("caller"))]),
    );
    let evidence = class_evidence(&expanded);
    assert!(
        evidence.classes.iter().any(
            |class| class.name == "base" && class.presence == sm::ElementClassPresence::Present
        )
    );
    assert!(
        evidence
            .classes
            .iter()
            .any(|class| class.name == "nested"
                && class.presence == sm::ElementClassPresence::Present)
    );
    assert!(
        evidence
            .classes
            .iter()
            .any(|class| class.name == "on" && class.presence == sm::ElementClassPresence::Present)
    );
    assert!(
        evidence
            .classes
            .iter()
            .any(|class| class.name == "caller"
                && class.presence == sm::ElementClassPresence::Present)
    );
    assert!(evidence.classes.iter().any(
        |class| class.name == "maybe" && class.presence == sm::ElementClassPresence::Maybe
    ));
    assert!(!evidence.classes.iter().any(|class| class.name == "off"));
}

#[test]
fn cva_evaluates_proven_variants_passthrough_and_compounds() {
    let cva = registry_class(
        "cva",
        vec![
            json!({"kind":"object","properties":{"tone":slot_expr("root","tone"),"className":{"kind":"literal","value":"pass"}}}),
        ],
        json!({
            "kind":"cva",
            "base":"base",
            "variants":{"tone":{"plain":"tone-plain","loud":"tone-loud"}},
            "defaultVariants":{"tone":"plain"},
            "compoundVariants":[{"variants":{"tone":["loud"]},"classes":["compound"]}],
        }),
    );
    let expanded = expand_class_expr(
        cva,
        BTreeMap::from([("root.tone".to_owned(), json!("loud"))]),
    );
    let evidence = class_evidence(&expanded);
    for class in ["base", "pass"] {
        assert!(
            evidence
                .classes
                .iter()
                .any(|entry| entry.name == class
                    && entry.presence == sm::ElementClassPresence::Present),
            "{class} must be proven present"
        );
    }
    for class in ["tone-loud", "compound"] {
        assert!(
            evidence
                .classes
                .iter()
                .any(|entry| entry.name == class
                    && entry.presence == sm::ElementClassPresence::Present),
            "{class} must be selected by the proven variant"
        );
    }
    assert!(
        !evidence
            .classes
            .iter()
            .any(|entry| entry.name == "tone-plain")
    );
}

#[test]
fn tailwind_merge_removes_later_conflicts_without_crossing_modifier_boundaries() {
    let merge = registry_class(
        "tailwindMerge",
        vec![json!({"kind":"literal","value":"px-2 md:px-3 px-4"})],
        Value::Null,
    );
    let expanded = expand_class_expr(merge, BTreeMap::new());
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    assert_eq!(
        root.props.get("className"),
        Some(&sm::Expr::Literal {
            value: json!("md:px-3 px-4")
        }),
        "the later unmodified padding wins while the media-modified class remains"
    );
}

#[test]
fn tailwind_merge_preserves_partial_box_side_classes() {
    let merge = registry_class(
        "tailwindMerge",
        vec![json!({"kind":"literal","value":"px-3 pr-8"})],
        Value::Null,
    );
    let expanded = expand_class_expr(merge, BTreeMap::new());
    let evidence = class_evidence(&expanded);
    for name in ["px-3", "pr-8"] {
        assert!(
            evidence
                .classes
                .iter()
                .any(|class| class.name == name
                    && class.presence == sm::ElementClassPresence::Present),
            "{name} remains because horizontal padding and one side are not full conflicts: {evidence:#?}"
        );
    }

    let merge = registry_class(
        "tailwindMerge",
        vec![json!({"kind":"literal","value":"px-3 p-4"})],
        Value::Null,
    );
    let expanded = expand_class_expr(merge, BTreeMap::new());
    let evidence = class_evidence(&expanded);
    assert!(
        !evidence.classes.iter().any(|class| class.name == "px-3"),
        "the later all-side padding fully overrides horizontal padding: {evidence:#?}"
    );
    assert!(
        evidence
            .classes
            .iter()
            .any(|class| class.name == "p-4"
                && class.presence == sm::ElementClassPresence::Present),
        "{evidence:#?}"
    );
}

#[test]
fn extended_theme_keys_and_merge_output_are_deterministic() {
    let merge = registry_class(
        "tailwindMerge",
        vec![json!({"kind":"literal","value":"text-caption text-caption text-body"})],
        json!({"kind":"tailwindMerge","theme":{"text":["caption","body"]}}),
    );
    let first = expand_class_expr(merge.clone(), BTreeMap::new());
    let second = expand_class_expr(merge, BTreeMap::new());
    assert_eq!(
        serde_json::to_value(&first.model).expect("json"),
        serde_json::to_value(&second.model).expect("json")
    );
    let sm::Node::Element(root) = &root_component(&first.model).root else {
        panic!("root must be an element")
    };
    assert_eq!(
        root.props.get("className"),
        Some(&sm::Expr::Literal {
            value: json!("text-body")
        })
    );
}

#[test]
fn omitted_class_props_are_empty_in_closed_instances() {
    let mut child_element = element("child@0", "section", vec![]);
    child_element["props"] = json!({
        "className":{"kind":"array","items":[
            {"kind":"literal","value":"base"},
            slot_expr("child", "className"),
        ]}
    });
    let child = component(
        "child",
        child_element,
        vec![slot("child", "className", "prop")],
    );
    let instance = json!({
        "kind":"instance",
        "id":"root@instance",
        "component":"child",
        "props":{},
        "location":location(),
    });
    let root = component("root", element("root@0", "div", vec![instance]), vec![]);
    let source = model(vec![child, root]);
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    let [sm::Node::Element(child)] = root.children.as_slice() else {
        panic!("instance must become one element")
    };
    let evidence = child.class_evidence.as_ref().expect("class evidence");
    assert!(evidence.closed, "{evidence:#?}");
    assert!(
        evidence.classes.iter().any(
            |class| class.name == "base" && class.presence == sm::ElementClassPresence::Present
        )
    );
}

#[test]
fn uncertain_merge_conflicts_do_not_contaminate_unrelated_classes() {
    let merge = registry_class(
        "tailwindMerge",
        vec![json!({"kind":"literal","value":"inline-flex border border-border"})],
        Value::Null,
    );
    let expanded = expand_class_expr(merge, BTreeMap::new());
    let evidence = class_evidence(&expanded);
    assert!(
        evidence
            .classes
            .iter()
            .any(|class| class.name == "inline-flex"
                && class.presence == sm::ElementClassPresence::Present)
    );
}

#[test]
fn appearance_utilities_do_not_make_width_uncertain() {
    let merge = registry_class(
        "tailwindMerge",
        vec![json!({"kind":"literal","value":"w-full appearance-none"})],
        Value::Null,
    );
    let expanded = expand_class_expr(merge, BTreeMap::new());
    let evidence = class_evidence(&expanded);
    for name in ["w-full", "appearance-none"] {
        assert!(
            evidence
                .classes
                .iter()
                .any(|class| class.name == name
                    && class.presence == sm::ElementClassPresence::Present),
            "{name} must stay proven: {evidence:#?}"
        );
    }
}

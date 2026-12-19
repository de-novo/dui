use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, expand_model};
use serde_json::{Value, json};

fn location() -> Value {
    json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
}

fn registry_class(helper: &str, arguments: Vec<Value>) -> Value {
    json!({"kind":"registryClass","registryClass":{
        "rule":"test-0",
        "package":"test@1.0.0",
        "helper":helper,
        "arguments":arguments,
    }})
}

fn expand_class_expr(expr: Value) -> sm::SourceModel {
    let source: sm::SourceModel = serde_json::from_value(json!({
        "schemaVersion":1,
        "extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
        "components":[{
            "id":"root",
            "name":"root",
            "location":location(),
            "root":{
                "kind":"element",
                "id":"root@0",
                "tag":"div",
                "props":{"className":expr},
                "children":[],
                "location":location(),
            },
        }],
    }))
    .expect("test model must deserialize");
    expand_model(
        &source,
        &ExpandOptions {
            component: "root".to_owned(),
            values: InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("registry helper expansion")
    .model
}

#[test]
fn unproven_merge_conflicts_stay_maybe_without_hiding_unrelated_classes() {
    let merge = registry_class(
        "tailwindMerge",
        vec![json!({"kind":"literal","value":"px-2 ring-1 ring-2"})],
    );
    let model = expand_class_expr(merge);
    let root = model
        .components
        .iter()
        .find(|component| component.id == "root")
        .expect("root component");
    let sm::Node::Element(root) = &root.root else {
        panic!("root must be an element")
    };
    let evidence = root.class_evidence.as_ref().expect("class evidence");
    assert!(evidence.closed, "{evidence:#?}");
    assert!(
        evidence.classes.iter().any(
            |class| class.name == "px-2" && class.presence == sm::ElementClassPresence::Present
        ),
        "unrelated classes keep their proof: {evidence:#?}"
    );
    for name in ["ring-1"] {
        assert!(
            evidence.classes.iter().any(
                |class| class.name == name && class.presence == sm::ElementClassPresence::Maybe
            ),
            "{name} is uncertain rather than dropped: {evidence:#?}"
        );
    }
}

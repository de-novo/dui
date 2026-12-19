use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, expand_model};
use serde_json::{Value, json};

const APP: &str = "src/App.tsx#App";

fn loc() -> Value {
    json!({"file":"src/App.tsx","line":1,"column":1,"start":0,"end":1})
}

fn slot(name: &str, kind: &str, initial: Value) -> Value {
    json!({
        "id":format!("{APP}.{name}"),
        "name":name,
        "kind":kind,
        "type":{"kind":"unknown"},
        "initial":initial,
        "origin":"syntax",
        "location":loc()
    })
}

#[test]
fn lazy_identity_conditional_returns_the_original_archive_value() {
    let archive = json!({"kind":"slot","slot":format!("{APP}.archive")});
    let diff_active = json!({"kind":"slot","slot":format!("{APP}.diffActive")});
    let identity_filter = json!({
        "kind":"function",
        "parameters":[{"kind":"identifier","name":"archive"},{"kind":"identifier","name":"diffActive"}],
        "body":{
            "kind":"conditional",
            "condition":{"kind":"unary","operator":"!","value":{"kind":"binding","name":"diffActive"}},
            "consequent":{"kind":"binding","name":"archive"},
            "alternate":{"kind":"opaque","text":"uncomputed filtered archive","reads":[]}
        }
    });
    let memoized_view = json!({
        "kind":"index",
        "object":{
            "kind":"call",
            "callee":{
                "kind":"function",
                "parameters":[{"kind":"identifier","name":"archive"},{"kind":"identifier","name":"diff"},{"kind":"identifier","name":"diffActive"}],
                "body":{
                    "kind":"object",
                    "properties":{
                        "visibleArchive":{
                            "kind":"call",
                            "callee":identity_filter,
                            "arguments":[{"kind":"binding","name":"archive"},{"kind":"binding","name":"diffActive"}]
                        }
                    }
                }
            },
            "arguments":[archive,{"kind":"literal","value":null},diff_active]
        },
        "key":{"kind":"literal","value":"visibleArchive"}
    });
    let root = json!({
        "kind":"element",
        "id":"root@0",
        "tag":"main",
        "props":{
            "data-first-screen":{
                "kind":"index",
                "object":{"kind":"index","object":{"kind":"slot","slot":format!("{APP}.visibleArchive")},"key":{"kind":"literal","value":"screens"}},
                "key":{"kind":"literal","value":"0"}
            }
        },
        "children":[],
        "location":loc()
    });
    let component = json!({
        "id":APP,
        "name":"App",
        "location":loc(),
        "slots":[
            slot("archive","local",json!({"kind":"literal","value":{"screens":[{"id":"route:/"}],"links":[]}})),
            slot("diffActive","local",json!({"kind":"literal","value":false})),
            slot("visibleArchive","external",memoized_view)
        ],
        "root":root
    });
    let model: sm::SourceModel = serde_json::from_value(json!({
        "schemaVersion":1,
        "extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/App.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000","imports":[]}],
        "components":[component]
    }))
    .expect("model");
    let expanded = expand_model(
        &model,
        &ExpandOptions {
            component: APP.into(),
            values: InputValues::default(),
            viewport: None,
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    let text = serde_json::to_string(&expanded.model.components[0].root).expect("root json");
    assert!(text.contains("route:/"), "{text}");
    assert_eq!(expanded.report.placeholders, 0, "{text}");
}

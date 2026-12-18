use dui_core::source_model as sm;
use dui_expand::{ExpandOptions, InputValues, expand_model};
use serde_json::{Value, json};

fn location() -> Value {
    json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
}

fn declaration(property: &str, value: &str, equals: &str) -> Value {
    json!({
        "property": property,
        "value": {"kind":"length","unit":"px","value":value.parse::<f64>().unwrap()},
        "when": {"equals": equals, "expr": {"kind":"literal","value":"outline"}},
        "from": {"syntax":"stylesheet","text":"test","location":location()},
    })
}

#[test]
fn proven_equality_conditions_select_style_declarations() {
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
                "tag":"button",
                "props":{},
                "style":[
                    declaration("borderWidth","0","default"),
                    declaration("borderWidth","1","outline"),
                    declaration("borderWidth","2","secondary")
                ],
                "children":[],
                "location":location(),
            },
        }],
    }))
    .expect("test model must deserialize");
    let expanded = expand_model(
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
    .expect("expansion")
    .model;
    let root = &expanded.components[0].root;
    let sm::Node::Element(root) = root else {
        panic!("root must be an element")
    };
    let widths: Vec<_> = root
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::BorderWidth)
        .collect();
    assert_eq!(widths.len(), 1, "{widths:#?}");
    assert_eq!(
        widths[0].value,
        sm::StyleValue::Length {
            value: 1.0,
            unit: sm::LengthUnit::Px,
        }
    );
    assert_eq!(widths[0].when, None);
}

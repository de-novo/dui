use super::*;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

type Mutation = Box<dyn Fn(&mut Value)>;

const REFERENCE: &str = include_str!("../../../../fixtures/source-model/model.json");
const SOURCES: &[(&str, &str)] = &[
    (
        "src/App.tsx",
        include_str!("../../../../fixtures/source-model/src/App.tsx"),
    ),
    (
        "src/Orders.module.css",
        include_str!("../../../../fixtures/source-model/src/Orders.module.css"),
    ),
    (
        "src/Orders.tsx",
        include_str!("../../../../fixtures/source-model/src/Orders.tsx"),
    ),
    (
        "src/Settings.tsx",
        include_str!("../../../../fixtures/source-model/src/Settings.tsx"),
    ),
    (
        "src/api.ts",
        include_str!("../../../../fixtures/source-model/src/api.ts"),
    ),
    (
        "src/theme.css",
        include_str!("../../../../fixtures/source-model/src/theme.css"),
    ),
];

fn reference() -> Value {
    serde_json::from_str(REFERENCE).expect("reference model is JSON")
}

fn rust_errors(document: &Value) -> Vec<String> {
    match SourceModel::from_json(&document.to_string()) {
        Ok(_) => Vec::new(),
        Err(errors) => errors.iter().map(ToString::to_string).collect(),
    }
}

fn document_ancestry_model() -> Value {
    let zero = "0".repeat(64);
    let location = || json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1});
    let element = |id: &str, tag: &str, module: Option<&str>, children: Vec<Value>| {
        let mut node = json!({
            "kind":"element","id":id,"tag":tag,"props":{},"style":[],
            "children":children,"location":location(),
        });
        if let Some(module) = module {
            node["module"] = json!(module);
        }
        node
    };
    let main = element(
        "main",
        "main",
        None,
        vec![json!({
            "kind":"text","id":"text","parts":[{"kind":"literal","value":"Details"}],
            "location":location(),
        })],
    );
    let div = element("div", "div", None, vec![main]);
    let gamma = element("gamma", "Gamma", Some("boundary-package"), vec![div]);
    let beta = element("beta", "Beta", Some("boundary-package"), vec![gamma]);
    let alpha = element("alpha", "Alpha", Some("boundary-package"), vec![beta]);
    let body = element("body", "body", None, vec![alpha]);
    let html = element("html", "html", None, vec![body]);
    json!({
        "schemaVersion":1,"extractor":{"name":"test","version":"0"},
        "files":[{"path":"src/test.tsx","language":"typescript","sha256":zero}],
        "screens":[{
            "id":"route:/","name":"root","route":"/","component":"root",
            "origin":"syntax","location":location(),
        }],
        "components":[{
            "id":"root","name":"root","location":location(),"root":html,
        }],
        "documentAncestry":[{
            "identity":"build-element-mapping",
            "app":".",
            "route":"/",
            "initialState":"default",
            "output":"dist/index.html",
            "documentSha256":zero,
            "build":{
                "idSha256":zero,
                "mappingSha256":zero,
                "inputs":[{"path":"src/test.tsx","sha256":zero}],
            },
            "parent":{"element":"body","document":"/html[1]/body[1]"},
            "child":{"element":"div","document":"/html[1]/body[1]/div[1]"},
            "sourceInstancePath":["html","body","alpha","beta","gamma","div"],
            "documentPath":["/html[1]/body[1]","/html[1]/body[1]/div[1]"],
        }],
    })
}

#[test]
fn document_ancestry_requires_exact_static_path_inert_boundaries_and_reader_support() {
    let document = document_ancestry_model();
    let text = document.to_string();
    let model = SourceModel::from_json(&text).expect("document ancestry evidence validates");
    assert!(
        model
            .required_features()
            .contains(&ReaderFeature::DocumentAncestry)
    );
    let errors = SourceModel::from_json_with_capabilities(&text, &ReaderCapabilities::base())
        .expect_err("base reader must reject document ancestry evidence");
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("DocumentAncestry"))
    );

    for (name, mutate) in [
        (
            "wrong static path",
            Box::new(|document: &mut Value| {
                document["documentAncestry"][0]["sourceInstancePath"] =
                    json!(["html", "body", "beta", "gamma", "div"]);
            }) as Mutation,
        ),
        (
            "external endpoint",
            Box::new(|document: &mut Value| {
                document["components"][0]["root"]["children"][0]["module"] =
                    json!("boundary-package");
            }) as Mutation,
        ),
        (
            "effectful intermediate",
            Box::new(|document: &mut Value| {
                document["components"][0]["root"]["children"][0]["children"][0]["props"]["data-effect"] =
                    json!({"kind":"literal","value":"effect"});
            }) as Mutation,
        ),
        (
            "indirect document edge",
            Box::new(|document: &mut Value| {
                document["documentAncestry"][0]["child"]["document"] =
                    json!("/html[1]/body[1]/aside[1]/div[1]");
                document["documentAncestry"][0]["documentPath"][1] =
                    json!("/html[1]/body[1]/aside[1]/div[1]");
            }) as Mutation,
        ),
        (
            "template route scope",
            Box::new(|document: &mut Value| {
                document["documentAncestry"][0]["route"] = json!("/posts/:id");
            }) as Mutation,
        ),
    ] {
        let mut invalid = document.clone();
        mutate(&mut invalid);
        let errors = rust_errors(&invalid);
        assert!(
            !errors.is_empty(),
            "{name} must reject document ancestry evidence"
        );
    }
}

#[test]
fn remote_resource_request_origin_must_be_an_http_origin() {
    let entry = |origin: Option<&str>| {
        let zero = "0".repeat(64);
        let mut resource = json!({
            "url": "https://cdn.example.test/face.ttf",
            "finalUrl": "https://cdn.example.test/face.ttf",
            "kind": "font",
            "sha256": zero,
            "bytes": 10,
            "fetchedAt": "2026-12-19T00:00:00Z",
            "asset": format!("remote-{zero}"),
        });
        if let Some(origin) = origin {
            resource["requestOrigin"] = json!(origin);
        }
        resource
    };
    let with_entry = |origin: Option<&str>| {
        let mut document = reference();
        document["executedDocument"] = json!({
            "url": "https://app.example.test/",
            "servedRoot": ".",
            "remoteResources": [entry(origin)],
        });
        document
    };
    for origin in [
        None,
        Some("https://dui.local"),
        Some("https://dui.local:8443"),
        Some("http://dui.local"),
        Some("https://[::1]:443"),
    ] {
        assert!(
            rust_errors(&with_entry(origin)).is_empty(),
            "{origin:?} must validate"
        );
    }
    for origin in [
        Some(""),
        Some("https://"),
        Some("ftp://dui.local"),
        Some("https://dui.local/"),
        Some("https://dui.local/path"),
        Some("https://dui.local?x=1"),
        Some("https://dui.local#x"),
        Some("https://user@dui.local"),
        Some("https://dui.local:abc"),
        Some("https://:443"),
    ] {
        let errors = rust_errors(&with_entry(origin));
        assert!(
            errors.iter().any(|error| error.contains("requestOrigin")),
            "{origin:?} must fail at requestOrigin: {errors:?}"
        );
    }
}

#[test]
fn reference_model_is_valid_and_canonical() {
    let model = SourceModel::from_json(REFERENCE).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    assert_eq!(model.to_json().expect("serializes"), REFERENCE);
}

#[test]
fn replacing_a_root_preserves_the_selected_metadata_and_all_shared_evidence() {
    let source = SourceModel::from_json(REFERENCE).expect("reference model");
    let target = &source.components[1];
    let replacement = source.components[0].root.clone();
    let mut expected = source.clone();
    expected.components = vec![target.clone()];
    expected.components[0].root = replacement.clone();
    assert_eq!(source.with_component_root(target, replacement), expected);
    assert_eq!(source.to_json().expect("unchanged library"), REFERENCE);
}

fn additive_v1_document() -> Value {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    let target = document["components"][0]["root"]["id"]
        .as_str()
        .expect("root id")
        .to_owned();
    let declaration = |property: &str, value: Value| {
        json!({
            "property": property,
            "value": value,
            "from": {"syntax": "modifier", "text": property, "location": location.clone()}
        })
    };
    let length = |value: f64, unit: &str| json!({"kind": "length", "value": value, "unit": unit});
    let additions = [
        declaration("overflowY", json!({"kind": "keyword", "value": "scroll"})),
        declaration(
            "writingDirection",
            json!({"kind": "keyword", "value": "rtl"}),
        ),
        declaration(
            "boxSizing",
            json!({"kind": "keyword", "value": "border-box"}),
        ),
        declaration("gridAutoFlow", json!({"kind":"keyword","value":"column"})),
        declaration(
            "gridAutoRows",
            json!({"kind":"tracks","tracks":["min-content"]}),
        ),
        declaration(
            "gridAutoColumns",
            json!({"kind":"tracks","tracks":[{"value":12,"unit":"px"},"auto"]}),
        ),
        declaration(
            "gridTemplateColumns",
            json!({"kind": "tracks", "tracks": [
                {"value": 120, "unit": "px"},
                {"fr": 1},
                "auto",
                "min-content",
                "max-content",
                {"min": {"value": 10, "unit": "sp"}, "max": {"fr": 2}}
            ]}),
        ),
        declaration(
            "gridTemplateRows",
            json!({"kind": "tracks", "tracks": [
                {"min": "auto", "max": {"value": 20, "unit": "sp"}}
            ]}),
        ),
        declaration("gridColumnStart", json!({"kind": "number", "value": 1})),
        declaration("gridColumnEnd", json!({"kind": "number", "value": -1})),
        declaration("gridColumnSpan", json!({"kind": "number", "value": 2})),
        declaration("gridRowStart", json!({"kind": "keyword", "value": "auto"})),
        declaration("gridRowEnd", json!({"kind": "keyword", "value": "auto"})),
        declaration("gridRowSpan", json!({"kind": "number", "value": 1})),
        declaration(
            "transform",
            json!({"kind": "transforms", "operations": [
                {"translate": {"x": {"value": 2, "unit": "sp"}, "y": {"value": 4, "unit": "px"}}},
                {"scale": {"x": 1, "y": 1.5}},
                {"rotate": {"degrees": 15}}
            ]}),
        ),
        declaration("transformOriginX", length(50.0, "percent")),
        declaration("transformOriginY", length(8.0, "sp")),
        declaration("isolation", json!({"kind": "keyword", "value": "isolate"})),
        declaration(
            "fontOpticalSize",
            json!({"kind": "keyword", "value": "auto"}),
        ),
        declaration("lineSpacing", length(1.5, "sp")),
        declaration("maxWidth", length(2.0, "ch")),
        declaration("tableLayout", json!({"kind": "keyword", "value": "fixed"})),
        declaration(
            "borderSpacing",
            json!({"kind": "borderSpacing",
                "horizontal": {"kind": "dimension", "value": 2, "unit": "px"},
                "vertical": {"kind": "dimension", "value": 4, "unit": "px"}
            }),
        ),
        declaration(
            "justifyItems",
            json!({"kind": "keyword", "value": "center"}),
        ),
        declaration("justifySelf", json!({"kind": "keyword", "value": "auto"})),
        declaration("alignSelf", json!({"kind": "keyword", "value": "end"})),
        declaration(
            "alignContent",
            json!({"kind": "keyword", "value": "spaceBetween"}),
        ),
    ];
    document["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .extend(additions);
    document["components"][0]["root"]["role"] = json!("container");
    document["components"][0]["root"]["children"]
        .as_array_mut()
        .expect("children")
        .push(json!({
            "kind": "layer",
            "id": format!("{target}/layer"),
            "style": [declaration("isolation", json!({"kind": "keyword", "value": "isolate"}))],
            "from": {"syntax": "modifier", "text": "padding(8)", "location": location.clone()},
            "children": [{
                "kind": "element",
                "id": format!("{target}/layer/box"),
                "tag": "div",
                "role": "button",
                "location": location.clone()
            }],
            "location": location.clone()
        }));
    let state = document["components"][0]["root"]["children"]
        .as_array()
        .expect("children")
        .iter()
        .find(|node| node["kind"] == "branch")
        .expect("branch")["on"]
        .clone();
    let motion_location = location.clone();
    let motion = |id: &str, trigger: Value| {
        json!({
            "id": id,
            "target": target,
            "property": "width",
            "trigger": trigger,
            "from": length(10.0, "px"),
            "to": length(20.0, "sp"),
            "durationMs": 300,
            "delayMs": 25,
            "easing": {"kind": "cubicBezier", "points": [0.2, 0, 0, 1]},
            "iterations": 2,
            "reducedMotion": {"kind": "replacement", "value": length(20.0, "px")},
            "location": motion_location.clone()
        })
    };
    document["motion"] = json!([
        motion("motion-01-gesture", json!({"kind": "gesture"})),
        motion(
            "motion-02-presence",
            json!({"kind": "presence", "phase": "enter"})
        ),
        motion("motion-03-scroll", json!({"kind": "scroll"})),
        motion(
            "motion-04-state",
            json!({"kind": "state", "condition": {"expr": state}})
        ),
    ]);
    document
}

#[test]
fn additive_v1_properties_layer_role_sp_motion_and_capabilities_round_trip() {
    let document = additive_v1_document();
    let text = document.to_string();
    let model = SourceModel::from_json(&text).expect("additive v1 model is valid");
    assert_eq!(model.motion.len(), 4);
    let required = model.required_features();
    for feature in [
        ReaderFeature::StyleProperty(StyleProperty::OverflowY),
        ReaderFeature::StyleProperty(StyleProperty::WritingDirection),
        ReaderFeature::StyleProperty(StyleProperty::BoxSizing),
        ReaderFeature::StyleProperty(StyleProperty::GridTemplateColumns),
        ReaderFeature::StyleProperty(StyleProperty::GridAutoFlow),
        ReaderFeature::StyleProperty(StyleProperty::GridAutoColumns),
        ReaderFeature::StyleProperty(StyleProperty::GridAutoRows),
        ReaderFeature::StyleProperty(StyleProperty::Transform),
        ReaderFeature::StyleProperty(StyleProperty::LineSpacing),
        ReaderFeature::StyleProperty(StyleProperty::JustifyItems),
        ReaderFeature::StyleProperty(StyleProperty::JustifySelf),
        ReaderFeature::StyleProperty(StyleProperty::AlignSelf),
        ReaderFeature::StyleProperty(StyleProperty::AlignContent),
        ReaderFeature::StyleProperty(StyleProperty::TableLayout),
        ReaderFeature::StyleProperty(StyleProperty::BorderSpacing),
        ReaderFeature::SpLength,
        ReaderFeature::FontRelativeLength,
        ReaderFeature::TracksValue,
        ReaderFeature::TransformsValue,
        ReaderFeature::LayerNode,
        ReaderFeature::ElementRole,
        ReaderFeature::Motion,
    ] {
        assert!(required.contains(&feature), "missing {feature:?}");
    }
    let serialized = model.to_json().expect("serializes");
    assert!(serialized.contains(r#""durationMs": 300"#));
    assert!(serialized.contains(r#""unit": "sp""#));
    let reparsed = SourceModel::from_json(&serialized).expect("round trip");
    assert_eq!(reparsed, model);
}

#[test]
fn border_spacing_rejects_percentage_axes() {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    document["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .push(json!({
            "property": "borderSpacing",
            "value": {"kind": "borderSpacing",
                "horizontal": {"kind": "dimension", "value": 10, "unit": "percent"},
                "vertical": {"kind": "dimension", "value": 4, "unit": "px"}
            },
            "from": {"syntax": "modifier", "text": "border-spacing: 10% 4px", "location": location}
        }));
    let errors = rust_errors(&document);
    assert!(
        errors.iter().any(|error| error.contains("percentages")),
        "{errors:?}"
    );
}

#[test]
fn schema_lists_every_serialized_style_property_and_evidence_field() {
    use serde::de::value::{MapDeserializer, StrDeserializer};

    // Ask the derived reader for its wire names. This catches additions on
    // either side without parsing Rust source or maintaining a third list.
    #[derive(Debug)]
    struct Names(&'static [&'static str]);
    impl std::fmt::Display for Names {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{:?}", self.0)
        }
    }
    impl std::error::Error for Names {}
    impl serde::de::Error for Names {
        fn custom<T: std::fmt::Display>(message: T) -> Self {
            panic!("unexpected schema probe failure {message}")
        }
        fn unknown_variant(_: &str, expected: &'static [&'static str]) -> Self {
            Self(expected)
        }
        fn unknown_field(_: &str, expected: &'static [&'static str]) -> Self {
            Self(expected)
        }
    }
    let schema: Value = serde_json::from_str(include_str!(
        "../../../../schemas/source-model.v1.schema.json"
    ))
    .expect("v1 schema");
    let definitions = &schema["$defs"];
    let properties = StyleProperty::deserialize(StrDeserializer::<Names>::new("__probe__"))
        .expect_err("unknown property")
        .0;
    let fields = UnmodeledStyle::deserialize(MapDeserializer::<_, Names>::new(
        [("__probe__", "")].into_iter(),
    ))
    .expect_err("unknown field")
    .0;
    let unresolved_fields = UnresolvedStyle::deserialize(MapDeserializer::<_, Names>::new(
        [("__probe__", "")].into_iter(),
    ))
    .expect_err("unknown unresolved field")
    .0;
    let names = definitions["styleProperty"]["enum"]
        .as_array()
        .expect("style enum");
    let keys = definitions["unmodeledStyle"]["properties"]
        .as_object()
        .expect("evidence fields");
    let unresolved_keys = definitions["unresolvedStyle"]["properties"]
        .as_object()
        .expect("unresolved evidence fields");
    assert_eq!(
        properties.iter().copied().collect::<BTreeSet<_>>(),
        names
            .iter()
            .filter_map(Value::as_str)
            .collect::<BTreeSet<_>>()
    );
    assert_eq!(
        fields.iter().copied().collect::<BTreeSet<_>>(),
        keys.keys().map(String::as_str).collect::<BTreeSet<_>>()
    );
    assert_eq!(
        unresolved_fields.iter().copied().collect::<BTreeSet<_>>(),
        unresolved_keys
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
    );
}

#[test]
fn background_clip_and_substituted_unmodeled_values_require_aware_readers() {
    let mut doc = reference();
    let root = &mut doc["components"][0]["root"];
    root["style"][0]["property"] = json!("backgroundClip");
    root["style"][0]["value"] = json!({"kind":"keyword","value":"padding-box"});
    root["unmodeledStyle"] = json!([{
        "cssProperty":"outline-width","text":"outline-width:var(--gap)",
        "syntax":"stylesheet","affectsPaint":true,"affectsLayout":true,
        "location":root["location"]
    }]);
    let legacy = SourceModel::from_json(&doc.to_string()).expect("no spacing substitution");
    assert!(
        !legacy
            .required_features()
            .contains(&ReaderFeature::SubstitutedStyleValue)
    );
    let field = &mut doc["components"][0]["root"]["unmodeledStyle"][0]["substitutedValue"];
    *field = json!("2px");
    let serialized = doc.to_string();
    let model = SourceModel::from_json(&serialized).expect("current reader");
    let features = model.required_features();
    assert!(features.contains(&ReaderFeature::StyleProperty(StyleProperty::BackgroundClip)));
    assert!(features.contains(&ReaderFeature::SubstitutedStyleValue));
    let errors = SourceModel::from_json_with_capabilities(&serialized, &ReaderCapabilities::base())
        .expect_err("base reader");
    assert!(errors.iter().any(|e| e.message.contains("BackgroundClip")));
    assert!(
        errors
            .iter()
            .any(|e| e.pointer.ends_with("/unmodeledStyle/0/substitutedValue"))
    );
    doc["components"][0]["root"]["unmodeledStyle"][0]["substitutedValue"] = json!("x".repeat(513));
    assert!(!rust_errors(&doc).is_empty());
}

#[test]
fn unresolved_style_property_requires_an_aware_reader() {
    let mut doc = reference();
    let location = doc["components"][0]["root"]["location"].clone();
    doc["components"][0]["root"]["unresolvedStyle"] = json!([{
        "syntax":"stylesheet",
        "text":"scrollbar-width: unproven cascade winner",
        "reason":"unsupported selector or at-rule evidence: @supports",
        "location":location
    }]);
    let legacy = SourceModel::from_json(&doc.to_string()).expect("no unresolved property");
    assert!(
        !legacy
            .required_features()
            .contains(&ReaderFeature::UnresolvedStyleProperty)
    );
    doc["components"][0]["root"]["unresolvedStyle"][0]["cssProperty"] = json!("scrollbar-width");
    let serialized = doc.to_string();
    let model = SourceModel::from_json(&serialized).expect("current reader");
    assert!(
        model
            .required_features()
            .contains(&ReaderFeature::UnresolvedStyleProperty)
    );
    let errors = SourceModel::from_json_with_capabilities(&serialized, &ReaderCapabilities::base())
        .expect_err("base reader");
    assert!(errors.iter().any(|e| {
        e.pointer.ends_with("/unresolvedStyle/0/cssProperty")
            && e.message.contains("UnresolvedStyleProperty")
    }));
}

#[test]
fn added_keywords_require_a_new_reader_only_on_their_own_property() {
    let mut doc = reference();
    let feature = ReaderFeature::JustifyContentStretch;
    for (property, value, required) in [
        ("justifyContent", "start", false),
        ("alignContent", "stretch", false),
        ("justifyContent", "stretch", true),
    ] {
        let style = &mut doc["components"][0]["root"]["style"][0];
        style["property"] = json!(property);
        style["value"] = json!({"kind":"keyword", "value":value});
        let serialized = doc.to_string();
        let model = SourceModel::from_json(&serialized).expect("current reader");
        assert_eq!(model.required_features().contains(&feature), required);
        if required {
            let errors =
                SourceModel::from_json_with_capabilities(&serialized, &ReaderCapabilities::base())
                    .expect_err("strict base reader");
            assert!(
                errors
                    .iter()
                    .any(|e| e.message.contains("JustifyContentStretch")
                        && e.pointer.ends_with("/style/0/value"))
            );
        }
    }
    doc["components"][0]["root"]["style"][0]["value"]["value"] = json!("baseline");
    assert!(!rust_errors(&doc).is_empty());
    for (value, required) in [("fixed", false), ("grow", true)] {
        let style = &mut doc["components"][0]["root"]["style"][0];
        style["property"] = json!("tableLayout");
        style["value"] = json!({"kind":"keyword", "value":value});
        let features = SourceModel::from_json(&doc.to_string())
            .expect("current reader")
            .required_features();
        assert_eq!(features.contains(&ReaderFeature::TableLayoutGrow), required);
    }
    for (property, value, required) in [
        ("replacedContentFit", "cover", false),
        ("replacedContentFit", "fit-width", true),
        ("verticalAlign", "text-middle", true),
        ("wordBreak", "auto-phrase", true),
        ("gridAutoFlow", "row-lanes", true),
    ] {
        let style = &mut doc["components"][0]["root"]["style"][0];
        style["property"] = json!(property);
        style["value"] = json!({"kind":"keyword", "value":value});
        let features = SourceModel::from_json(&doc.to_string())
            .expect("current reader")
            .required_features();
        let feature = ReaderFeature::NativeStyleKeyword;
        assert_eq!(features.contains(&feature), required);
    }
    for (value, required) in [("wrap", false), ("wrap-reverse", true)] {
        let style = &mut doc["components"][0]["root"]["style"][0];
        style["property"] = json!("wrap");
        style["value"] = json!({"kind":"keyword", "value":value});
        let model = SourceModel::from_json(&doc.to_string()).expect("current reader");
        assert_eq!(
            model
                .required_features()
                .contains(&ReaderFeature::FlexWrapReverse),
            required
        );
    }
    for value in ["balance", "balance-reverse"] {
        doc["components"][0]["root"]["style"][0]["value"]["value"] = json!(value);
        let model = SourceModel::from_json(&doc.to_string()).expect("current reader");
        assert!(
            model
                .required_features()
                .contains(&ReaderFeature::FlexWrapBalance)
        );
    }
}

#[test]
fn text_shadows_require_an_aware_reader_and_typed_non_percentage_layers() {
    let mut doc = reference();
    let style = &mut doc["components"][0]["root"]["style"][0];
    let layer = json!({"x":{"value":-1,"unit":"px"}, "y":{"value":3,"unit":"em"},
        "blur":{"value":0,"unit":"px"}, "color":"#10203040"});
    style["property"] = json!("textShadow");
    style["value"] = json!({"kind":"textShadows","layers":[layer]});
    let text = doc.to_string();
    let model = SourceModel::from_json(&text).expect("typed shadows");
    assert!(
        model
            .required_features()
            .contains(&ReaderFeature::StyleProperty(StyleProperty::TextShadow))
    );
    let errors = SourceModel::from_json_with_capabilities(&text, &ReaderCapabilities::base())
        .expect_err("old reader");
    assert!(errors.iter().any(|e| e.message.contains("TextShadow")));
    for (path, value) in [
        ("/value/layers/0/blur/value", json!(-1)),
        ("/value/layers/0/x/unit", json!("percent")),
        ("/value/layers/0/color", json!("red")),
        (
            "/value/layers",
            json!(vec![layer.clone(); MAX_TEXT_SHADOWS + 1]),
        ),
        ("/property", json!("color")),
        ("/value", json!({"kind":"keyword","value":"0 4px red"})),
    ] {
        let mut bad = doc.clone();
        *bad["components"][0]["root"]["style"][0]
            .pointer_mut(path)
            .expect("pointer") = value;
        assert!(!rust_errors(&bad).is_empty(), "{path}");
    }
}

#[test]
fn word_break_requires_an_aware_reader_and_its_own_keywords() {
    let mut doc = reference();
    let style = &mut doc["components"][0]["root"]["style"][0];
    style["property"] = json!("wordBreak");
    style["value"] = json!({"kind":"keyword", "value":"break-all"});
    let json = doc.to_string();
    SourceModel::from_json(&json).expect("current reader");
    let errors = SourceModel::from_json_with_capabilities(&json, &ReaderCapabilities::base())
        .expect_err("old reader");
    assert!(errors.iter().any(|e| e.message.contains("WordBreak")));
    doc["components"][0]["root"]["style"][0]["value"]["value"] = json!("anywhere");
    assert!(!rust_errors(&doc).is_empty());
}

#[test]
fn outline_properties_are_additive_reader_features() {
    let mut doc = reference();
    let style = doc["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("root style");
    for (property, value) in [
        ("outlineColor", json!({"kind":"color","value":"#112233"})),
        ("outlineStyle", json!({"kind":"keyword","value":"solid"})),
        (
            "outlineWidth",
            json!({"kind":"length","value":3,"unit":"px"}),
        ),
        (
            "outlineOffset",
            json!({"kind":"length","value":-2,"unit":"px"}),
        ),
    ] {
        style.push(json!({
            "property": property,
            "value": value,
            "from": {
                "syntax": "inline",
                "text": format!("{property}: fixture"),
                "location": {"file":"src/App.tsx","line":1,"column":1,"start":0,"end":1}
            }
        }));
    }
    let serialized = doc.to_string();
    let model = SourceModel::from_json(&serialized).expect("current reader accepts outlines");
    for property in [
        StyleProperty::OutlineColor,
        StyleProperty::OutlineStyle,
        StyleProperty::OutlineWidth,
        StyleProperty::OutlineOffset,
    ] {
        assert!(
            model
                .required_features()
                .contains(&ReaderFeature::StyleProperty(property)),
            "{property:?} must be negotiated as additive"
        );
    }
    let errors = SourceModel::from_json_with_capabilities(&serialized, &ReaderCapabilities::base())
        .expect_err("strict base reader rejects additive outlines");
    for property in [
        "OutlineColor",
        "OutlineStyle",
        "OutlineWidth",
        "OutlineOffset",
    ] {
        assert!(
            errors.iter().any(|error| error.message.contains(property)),
            "base reader must name {property}: {errors:?}"
        );
    }
}

#[test]
fn replaced_content_properties_require_aware_readers() {
    let mut doc = reference();
    for (property, value, feature) in [
        (
            "replacedContentFit",
            json!({"kind":"keyword", "value":"cover"}),
            ReaderFeature::StyleProperty(StyleProperty::ReplacedContentFit),
        ),
        (
            "replacedContentPosition",
            json!({
                "kind":"position",
                "x":{"alignment":1.0,"offset":{"value":-10.0,"unit":"px"}},
                "y":{"alignment":0.5}
            }),
            ReaderFeature::StyleProperty(StyleProperty::ReplacedContentPosition),
        ),
    ] {
        let style = &mut doc["components"][0]["root"]["style"][0];
        style["property"] = json!(property);
        style["value"] = value;
        let serialized = doc.to_string();
        let model = SourceModel::from_json(&serialized).expect("current reader");
        assert!(model.required_features().contains(&feature));
        let errors =
            SourceModel::from_json_with_capabilities(&serialized, &ReaderCapabilities::base())
                .expect_err("strict base reader");
        assert!(
            errors
                .iter()
                .any(|error| error.message.contains("ReplacedContent")),
            "missing replaced-content feature error: {errors:?}"
        );
    }
}

#[test]
fn strict_base_reader_rejects_additive_features_cleanly() {
    let text = additive_v1_document().to_string();
    let errors = SourceModel::from_json_with_capabilities(&text, &ReaderCapabilities::base())
        .expect_err("base reader lacks additive features");
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("unsupported additive feature"))
    );
    assert!(
        errors
            .iter()
            .any(|error| error.pointer.starts_with("/motion/"))
    );

    let mut partial = ReaderCapabilities::base();
    for feature in [
        ReaderFeature::StyleProperty(StyleProperty::OverflowY),
        ReaderFeature::StyleProperty(StyleProperty::WritingDirection),
        ReaderFeature::StyleProperty(StyleProperty::BoxSizing),
        ReaderFeature::StyleProperty(StyleProperty::GridTemplateColumns),
        ReaderFeature::StyleProperty(StyleProperty::GridAutoFlow),
        ReaderFeature::StyleProperty(StyleProperty::GridAutoColumns),
        ReaderFeature::StyleProperty(StyleProperty::GridAutoRows),
        ReaderFeature::StyleProperty(StyleProperty::GridTemplateRows),
        ReaderFeature::StyleProperty(StyleProperty::GridColumnStart),
        ReaderFeature::StyleProperty(StyleProperty::GridColumnEnd),
        ReaderFeature::StyleProperty(StyleProperty::GridColumnSpan),
        ReaderFeature::StyleProperty(StyleProperty::GridRowStart),
        ReaderFeature::StyleProperty(StyleProperty::GridRowEnd),
        ReaderFeature::StyleProperty(StyleProperty::GridRowSpan),
        ReaderFeature::StyleProperty(StyleProperty::Transform),
        ReaderFeature::StyleProperty(StyleProperty::TransformOriginX),
        ReaderFeature::StyleProperty(StyleProperty::TransformOriginY),
        ReaderFeature::StyleProperty(StyleProperty::Isolation),
        ReaderFeature::StyleProperty(StyleProperty::FontOpticalSize),
        ReaderFeature::StyleProperty(StyleProperty::LineSpacing),
        ReaderFeature::StyleProperty(StyleProperty::JustifyItems),
        ReaderFeature::StyleProperty(StyleProperty::JustifySelf),
        ReaderFeature::StyleProperty(StyleProperty::AlignSelf),
        ReaderFeature::StyleProperty(StyleProperty::AlignContent),
        ReaderFeature::StyleProperty(StyleProperty::TableLayout),
        ReaderFeature::StyleProperty(StyleProperty::BorderSpacing),
        ReaderFeature::SpLength,
        ReaderFeature::FontRelativeLength,
        ReaderFeature::TracksValue,
        ReaderFeature::TransformsValue,
        ReaderFeature::LayerNode,
        ReaderFeature::ElementRole,
    ] {
        partial = partial.with_feature(feature);
    }
    let errors = SourceModel::from_json_with_capabilities(&text, &partial)
        .expect_err("motion was not declared");
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message.contains("Motion"));
}

#[test]
fn reader_rejects_invalid_additive_values_and_references() {
    let cases: Vec<(&str, &str, Mutation)> = vec![
        (
            "grid span below one",
            "not a value for",
            Box::new(|d| {
                for style in d["components"][0]["root"]["style"]
                    .as_array_mut()
                    .expect("style")
                {
                    if style["property"] == "gridColumnSpan" {
                        style["value"] = json!({"kind": "number", "value": 0});
                    }
                }
            }),
        ),
        (
            "zero grid end",
            "not a value for",
            Box::new(|d| {
                for style in d["components"][0]["root"]["style"]
                    .as_array_mut()
                    .expect("style")
                {
                    if style["property"] == "gridColumnEnd" {
                        style["value"] = json!({"kind": "number", "value": 0});
                    }
                }
            }),
        ),
        (
            "fractional grid start",
            "not a value for",
            Box::new(|d| {
                for style in d["components"][0]["root"]["style"]
                    .as_array_mut()
                    .expect("style")
                {
                    if style["property"] == "gridColumnStart" {
                        style["value"] = json!({"kind": "number", "value": 1.5});
                    }
                }
            }),
        ),
        (
            "invalid self alignment",
            "not a value for",
            Box::new(|d| {
                for style in d["components"][0]["root"]["style"]
                    .as_array_mut()
                    .expect("style")
                {
                    if style["property"] == "alignSelf" {
                        style["value"] = json!({"kind": "keyword", "value": "spaceBetween"});
                    }
                }
            }),
        ),
        (
            "empty tracks",
            "must list at least one track",
            Box::new(|d| {
                for style in d["components"][0]["root"]["style"]
                    .as_array_mut()
                    .expect("style")
                {
                    if style["property"] == "gridTemplateColumns" {
                        style["value"]["tracks"] = json!([]);
                    }
                }
            }),
        ),
        (
            "transform on a length property",
            "not a value for",
            Box::new(|d| {
                for style in d["components"][0]["root"]["style"]
                    .as_array_mut()
                    .expect("style")
                {
                    if style["property"] == "transform" {
                        style["property"] = json!("width");
                    }
                }
            }),
        ),
        (
            "layer without a child",
            "exactly one child",
            Box::new(|d| {
                let layer = d["components"][0]["root"]["children"]
                    .as_array_mut()
                    .expect("children")
                    .iter_mut()
                    .find(|node| node["kind"] == "layer")
                    .expect("layer");
                layer["children"] = json!([]);
            }),
        ),
        (
            "motion target unknown",
            "unknown node",
            Box::new(|d| d["motion"][0]["target"] = json!("src/Orders.tsx#Missing")),
        ),
        (
            "motion value does not fit property",
            "not a value for",
            Box::new(|d| d["motion"][0]["property"] = json!("transform")),
        ),
        (
            "motion iterations not positive",
            "positive",
            Box::new(|d| d["motion"][0]["iterations"] = json!(0)),
        ),
        (
            "unsorted motion",
            "must sort after",
            Box::new(|d| {
                let motion = d["motion"].as_array_mut().expect("motion");
                motion.swap(0, 1);
            }),
        ),
    ];
    for (name, expected, mutate) in cases {
        let mut document = additive_v1_document();
        mutate(&mut document);
        let errors = rust_errors(&document);
        assert!(
            errors.iter().any(|error| error.contains(expected)),
            "{name}: expected {expected:?} in {errors:?}"
        );
    }
}

#[test]
fn reader_accepts_additive_document_context_and_length_refinement() {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    document["documentStyle"] = json!({
        "root": {"style": [{
            "property": "fontSize",
            "value": {"kind": "length", "value": 62.5, "unit": "percent"},
            "from": {"syntax": "class", "text": "font-size: 62.5%;", "location": location}
        }]}
    });
    document["components"][0]["root"]["style"] = json!([{
        "property": "width",
        "value": {
            "kind": "unresolved",
            "text": "width: clamp(60px, 12vw, 150px);",
            "reason": "Viewport or clamp length is only available as a typed refinement",
            "refinement": {
                "kind": "clamp",
                "min": {"value": 60, "unit": "px"},
                "preferred": {"value": 12, "unit": "vw"},
                "max": {"value": 150, "unit": "px"}
            }
        },
        "from": {"syntax": "class", "text": "width: clamp(60px, 12vw, 150px);", "location": location}
    }]);
    let model = SourceModel::from_json(&document.to_string()).expect("additive model is valid");
    let Some(document_style) = model.document_style else {
        panic!("document style was not read");
    };
    assert_eq!(document_style.root.expect("root").style.len(), 1);
}

#[test]
fn font_dependent_decoration_thickness_is_a_refinement_not_a_concrete_keyword() {
    for keyword in ["auto", "from-font"] {
        assert!(!accepts_style_value(
            StyleProperty::TextDecorationThickness,
            &StyleValue::Keyword {
                value: keyword.into()
            }
        ));

        let mut document = reference();
        let location = document["components"][0]["root"]["location"].clone();
        document["components"][0]["root"]["style"] = json!([{
            "property": "textDecorationThickness",
            "value": {
                "kind": "unresolved",
                "text": keyword,
                "reason": "font metrics are not proven",
                "refinement": {"kind": "keyword", "value": keyword}
            },
            "from": {"syntax": "stylesheet", "text": format!("text-decoration-thickness: {keyword}"), "location": location}
        }]);
        let errors = rust_errors(&document);
        assert!(errors.is_empty(), "{keyword} refinement: {errors:?}");

        document["components"][0]["root"]["style"][0]["value"] = json!({
            "kind": "keyword",
            "value": keyword
        });
        let errors = rust_errors(&document);
        assert!(
            errors.iter().any(|error| error.contains("not a value for")),
            "concrete {keyword} must stay outside the model value vocabulary: {errors:?}"
        );
    }
}

#[test]
fn reference_model_covers_styles_tokens_branches_and_lists() {
    let model = SourceModel::from_json(REFERENCE).expect("valid");
    let mut kinds = BTreeSet::new();
    let mut styled = 0;
    let mut stack: Vec<&Node> = model.components.iter().map(|c| &c.root).collect();
    while let Some(node) = stack.pop() {
        kinds.insert(match node {
            Node::Element(element) => {
                styled += element.style.len();
                "element"
            }
            Node::Layer(_) => "layer",
            Node::Instance(_) => "instance",
            Node::Text(_) => "text",
            Node::Branch(_) => "branch",
            Node::List(_) => "list",
            Node::Fragment(_) => "fragment",
            Node::Outlet(_) => "outlet",
            Node::RenderFunction(_) => "renderFunction",
            Node::Invoke(_) => "invoke",
            Node::CreateElement(_) => "createElement",
            Node::Placeholder(_) => "placeholder",
        });
        stack.extend(node.children());
    }
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        ["branch", "element", "instance", "list", "text"]
    );
    assert!(styled > 30);
    assert_eq!(model.tokens.len(), 7);
    assert_eq!(model.item_schemas.len(), 1);
}

/// Every location in the reference names real source text: hashes match, byte ranges sit
/// on character boundaries, and line and column agree with the start offset.
#[test]
fn reference_locations_point_into_the_fixture_sources() {
    let model = SourceModel::from_json(REFERENCE).expect("valid");
    for file in &model.files {
        let source = SOURCES
            .iter()
            .find(|(path, _)| *path == file.path)
            .map(|(_, text)| *text)
            .unwrap_or_else(|| panic!("no fixture source for {}", file.path));
        assert_eq!(
            hex(&Sha256::digest(source.as_bytes())),
            file.sha256,
            "{}",
            file.path
        );
    }
    let mut locations = Vec::new();
    collect_locations(&reference(), &mut locations);
    assert!(locations.len() > 90);
    for location in locations {
        let location: Location = serde_json::from_value(location).expect("location");
        let source = SOURCES
            .iter()
            .find(|(path, _)| *path == location.file)
            .map(|(_, text)| *text)
            .expect("known file");
        let (start, end) = (location.start as usize, location.end as usize);
        let text = source
            .get(start..end)
            .expect("range on character boundaries");
        assert!(!text.trim().is_empty(), "{location:?}");
        let before = &source[..start];
        let line = before.matches('\n').count() + 1;
        let column = before
            .rsplit('\n')
            .next()
            .map_or(0, |tail| tail.chars().count())
            + 1;
        assert_eq!(
            (line, column),
            (location.line as usize, location.column as usize)
        );
    }
}

fn collect_locations(value: &Value, out: &mut Vec<Value>) {
    match value {
        Value::Object(map) => {
            if ["file", "line", "column", "start", "end"]
                .iter()
                .all(|key| map.contains_key(*key))
                && map.len() == 5
            {
                out.push(value.clone());
            }
            map.values().for_each(|child| collect_locations(child, out));
        }
        Value::Array(items) => items.iter().for_each(|child| collect_locations(child, out)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn screen_edges_start_on_the_screens_that_draw_the_trigger() {
    let model = SourceModel::from_json(REFERENCE).expect("valid");
    let edges = model.screen_edges();
    let pairs: Vec<(&str, &str)> = edges
        .iter()
        .map(|edge| (edge.from.as_str(), edge.edge.as_str()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("route:/", "src/Orders.tsx#Orders@0.3:link"),
            ("route:/settings", "src/Settings.tsx#Settings@0.3:link"),
        ]
    );
}

#[test]
fn shared_component_edges_start_on_every_screen_that_uses_it() {
    let mut document = reference();
    // Move the Settings link into Toggle, which only the Settings screen draws, then
    // also draw Toggle on the Orders screen.
    let toggle_link = json!({
        "kind": "element", "id": "src/Settings.tsx#Toggle@0.2", "tag": "Link",
        "location": document["edges"][1]["location"].clone()
    });
    document["components"][2]["root"]["children"]
        .as_array_mut()
        .expect("children")
        .push(toggle_link);
    document["edges"][1]["from"] = json!("src/Settings.tsx#Toggle@0.2");
    let location = document["edges"][0]["location"].clone();
    document["components"][0]["root"]["children"]
        .as_array_mut()
        .expect("children")
        .push(json!({
            "kind": "instance", "id": "src/Orders.tsx#Orders@0.4",
            "component": "src/Settings.tsx#Toggle",
            "location": location
        }));
    let model = SourceModel::from_json(&document.to_string()).expect("valid");
    let pairs: Vec<(String, String)> = model
        .screen_edges()
        .into_iter()
        .map(|edge| (edge.from, edge.edge))
        .collect();
    let shared = "src/Settings.tsx#Settings@0.3:link".to_owned();
    assert!(pairs.contains(&("route:/".to_owned(), shared.clone())));
    assert!(pairs.contains(&("route:/settings".to_owned(), shared)));
}

#[test]
fn layout_chain_edges_start_on_every_wrapped_screen() {
    let mut document = reference();
    let location = document["edges"][0]["location"].clone();
    document["components"]
        .as_array_mut()
        .expect("components")
        .push(json!({
            "id": "src/Settings.tsx#ZShell",
            "name": "ZShell",
            "location": location,
            "slots": [],
            "root": {
                "kind": "placeholder",
                "id": "src/Settings.tsx#ZShell@0",
                "reason": "layout placeholder",
                "subject": "unexpanded component",
                "location": location
            }
        }));
    document["screens"][0]["layoutChain"] = json!(["src/Settings.tsx#ZShell"]);
    document["screens"][1]["layoutChain"] = json!(["src/Settings.tsx#ZShell"]);
    document["edges"]
        .as_array_mut()
        .expect("edges")
        .push(json!({
            "id": "src/Settings.tsx#ZShell@0:link.1",
            "from": "src/Settings.tsx#ZShell@0",
            "kind": "link",
            "to": { "kind": "screen", "screen": "route:/settings" },
            "origin": "syntax",
            "location": location
        }));
    let model = SourceModel::from_json(&document.to_string()).expect("valid");
    let pairs: Vec<(String, String)> = model
        .screen_edges()
        .into_iter()
        .map(|edge| (edge.from, edge.edge))
        .collect();
    let shared = "src/Settings.tsx#ZShell@0:link.1".to_owned();
    assert!(pairs.contains(&("route:/".to_owned(), shared.clone())));
    assert!(pairs.contains(&("route:/settings".to_owned(), shared)));
}

/// Shapes the JSON Schema also rejects (`scripts/check-source-model.mts`).
#[test]
fn reader_rejects_bad_shapes() {
    let cases: Vec<(&str, Mutation)> = vec![
        (
            "schema version",
            Box::new(|d| d["schemaVersion"] = json!(2)),
        ),
        ("unknown field", Box::new(|d| d["generatedAt"] = json!(0))),
        (
            "missing files",
            Box::new(|d| drop(d.as_object_mut().map(|m| m.remove("files")))),
        ),
        (
            "uppercase color",
            Box::new(|d| d["tokens"][0]["value"]["value"] = json!("#1D4ED8")),
        ),
        (
            "unknown style property",
            Box::new(|d| {
                d["components"][0]["root"]["style"][0]["property"] = json!("accent-color");
            }),
        ),
        (
            "unknown node kind",
            Box::new(|d| d["components"][0]["root"]["kind"] = json!("view")),
        ),
        (
            "absolute path",
            Box::new(|d| d["files"][0]["path"] = json!("/src/App.tsx")),
        ),
        (
            "parent path",
            Box::new(|d| d["files"][0]["path"] = json!("../App.tsx")),
        ),
        (
            "bad hash",
            Box::new(|d| d["files"][0]["sha256"] = json!("abc")),
        ),
        (
            "zero line",
            Box::new(|d| d["screens"][0]["location"]["line"] = json!(0)),
        ),
        (
            "empty enum",
            Box::new(|d| d["components"][0]["slots"][1]["type"]["values"] = json!([])),
        ),
        (
            "route without slash",
            Box::new(|d| d["screens"][1]["route"] = json!("settings")),
        ),
        (
            "token without location or package",
            Box::new(|d| drop(d["tokens"][4].as_object_mut().map(|m| m.remove("package")))),
        ),
    ];
    for (name, mutate) in cases {
        let mut document = reference();
        mutate(&mut document);
        assert!(!rust_errors(&document).is_empty(), "reader accepted {name}");
    }
}

/// Rules only the reader checks; the JSON Schema accepts these shapes.
#[test]
fn reader_rejects_broken_references_and_order() {
    let cases: Vec<(&str, &str, Mutation)> = vec![
        (
            "unsorted components",
            "must sort after",
            Box::new(|d| {
                let components = d["components"].as_array_mut().expect("array");
                components.swap(0, 1);
            }),
        ),
        (
            "duplicate node id",
            "duplicate identifier",
            Box::new(|d| {
                d["components"][0]["root"]["children"][1]["id"] =
                    json!("src/Orders.tsx#Orders@0.0");
            }),
        ),
        (
            "slot of another component",
            "is not a slot of",
            Box::new(|d| {
                d["components"][0]["root"]["children"][2]["on"]["slot"] =
                    json!("src/Settings.tsx#Settings.notifications");
            }),
        ),
        (
            "item read outside its list",
            "is not a list around this value",
            Box::new(|d| {
                d["components"][0]["root"]["children"][0]["children"][0]["parts"][0] = json!({
                    "kind": "item", "list": "src/Orders.tsx#Orders@0.2.1.0.0", "path": ["title"]
                });
            }),
        ),
        (
            "unknown component",
            "unknown component",
            Box::new(|d| d["screens"][0]["component"] = json!("src/Orders.tsx#Missing")),
        ),
        (
            "unknown instance prop",
            "has no prop",
            Box::new(|d| {
                d["components"][1]["root"]["children"][1]["props"]["size"] = json!({
                    "kind": "literal", "value": "large"
                });
            }),
        ),
        (
            "keyword for the wrong property",
            "not a value for",
            Box::new(|d| {
                d["components"][0]["root"]["style"][0]["value"] =
                    json!({ "kind": "keyword", "value": "diagonal" });
            }),
        ),
        (
            "length for a color",
            "not a value for",
            Box::new(|d| {
                d["components"][0]["root"]["children"][0]["style"][3]["value"] =
                    json!({ "kind": "length", "value": 1, "unit": "px" });
            }),
        ),
        (
            "unknown token",
            "unknown token",
            Box::new(|d| {
                d["components"][0]["root"]["children"][0]["style"][3]["value"]["token"] =
                    json!("src/theme.css#--color-missing");
            }),
        ),
        (
            "token alias cycle",
            "cycle",
            Box::new(|d| {
                d["tokens"][0]["value"] =
                    json!({ "kind": "token", "token": "src/theme.css#--color-muted" });
                d["tokens"][1]["value"] =
                    json!({ "kind": "token", "token": "src/theme.css#--color-brand" });
            }),
        ),
        (
            "otherwise before another arm",
            "otherwise must be last",
            Box::new(|d| {
                let arms = d["components"][0]["root"]["children"][2]["arms"]
                    .as_array_mut()
                    .expect("arms");
                arms.swap(0, 1);
            }),
        ),
        (
            "location in an unlisted file",
            "is not a file of the model",
            Box::new(|d| d["screens"][0]["location"]["file"] = json!("src/Other.tsx")),
        ),
        (
            "import of an unlisted file",
            "is not another file of the model",
            Box::new(|d| d["files"][0]["imports"][0] = json!("src/Missing.tsx")),
        ),
        (
            "edge from an unknown node",
            "unknown node",
            Box::new(|d| d["edges"][0]["from"] = json!("src/Orders.tsx#Orders@9")),
        ),
        (
            "edge to an unknown screen",
            "unknown screen",
            Box::new(|d| d["edges"][0]["to"]["screen"] = json!("route:/missing")),
        ),
    ];
    for (name, expected, mutate) in cases {
        let mut document = reference();
        mutate(&mut document);
        let errors = rust_errors(&document);
        assert!(
            errors.iter().any(|error| error.contains(expected)),
            "{name}: expected {expected:?} in {errors:?}"
        );
    }
}

#[test]
fn whole_numbers_serialize_without_a_fraction() {
    let value = StyleValue::Number { value: 600.0 };
    assert_eq!(
        serde_json::to_string(&value).expect("json"),
        r#"{"kind":"number","value":600}"#
    );
    let value = StyleValue::Number { value: 1.5 };
    assert_eq!(
        serde_json::to_string(&value).expect("json"),
        r#"{"kind":"number","value":1.5}"#
    );
}

#[test]
fn vertical_align_accepts_lengths_and_percentages() {
    for value in [
        StyleValue::Length {
            value: -2.0,
            unit: LengthUnit::Px,
        },
        StyleValue::Length {
            value: -0.125,
            unit: LengthUnit::Rem,
        },
        StyleValue::Length {
            value: 50.0,
            unit: LengthUnit::Percent,
        },
    ] {
        assert!(
            accepts_style_value(StyleProperty::VerticalAlign, &value),
            "expected vertical-align to accept {value:?}"
        );
    }
    assert!(!accepts_style_value(
        StyleProperty::VerticalAlign,
        &StyleValue::Number { value: 2.0 }
    ));
}

#[test]
fn direction_accepts_reversed_flex_keywords() {
    for keyword in ["row", "column", "row-reverse", "column-reverse", "overlay"] {
        assert!(
            accepts_style_value(
                StyleProperty::Direction,
                &StyleValue::Keyword {
                    value: keyword.into()
                }
            ),
            "expected direction to accept {keyword}"
        );
    }
    assert!(!accepts_style_value(
        StyleProperty::Direction,
        &StyleValue::Keyword {
            value: "diagonal".into()
        }
    ));
}

#[test]
fn route_outlet_role_and_provenance_validate_and_require_role() {
    let mut doc = reference();
    let outlet_loc = doc["components"][0]["root"]["location"].clone();
    let children = doc["components"][0]["root"]["children"]
        .as_array_mut()
        .expect("children array");
    let outlet_index = children.len();
    children.push(json!({
        "kind": "element",
        "id": "src/App.tsx#App@outlet",
        "tag": "RouteSlot",
        "role": "routeOutlet",
        "roleProvenance": {
            "origin": "compiler",
            "rule": "neutral-router-outlet",
            "module": "neutral-router",
            "symbol": "RouteSlot"
        },
        "module": "neutral-router",
        "location": outlet_loc,
    }));
    let parsed = SourceModel::from_json(&doc.to_string()).expect("valid routeOutlet element");
    let required = parsed.required_features();
    assert!(required.contains(&ReaderFeature::ElementRole));
    assert!(
        SourceModel::from_json_with_capabilities(&doc.to_string(), &ReaderCapabilities::base())
            .is_err(),
        "base reader must reject additive element role"
    );
    let roundtrip = SourceModel::from_json(&parsed.to_json().expect("serialize")).expect("parse");
    assert_eq!(roundtrip, parsed);

    let mut missing_role = doc.clone();
    missing_role["components"][0]["root"]["children"][outlet_index]
        .as_object_mut()
        .expect("element object")
        .remove("role");
    let errors = rust_errors(&missing_role);
    assert!(
        errors
            .iter()
            .any(|error| error.contains("roleProvenance requires role")),
        "expected roleProvenance error, got {errors:?}"
    );
}

#[test]
fn only_maximum_sizes_accept_the_none_keyword() {
    let none = StyleValue::Keyword {
        value: "none".into(),
    };
    for property in [StyleProperty::MaxWidth, StyleProperty::MaxHeight] {
        assert!(validate::accepts(property, &none), "{property:?}");
    }
    for property in [
        StyleProperty::Width,
        StyleProperty::Height,
        StyleProperty::MinWidth,
        StyleProperty::MinHeight,
    ] {
        assert!(!validate::accepts(property, &none), "{property:?}");
    }
}

#[test]
fn multicol_properties_accept_spec_keywords_and_reject_invalid_counts() {
    let auto = StyleValue::Keyword {
        value: "auto".into(),
    };
    assert!(validate::accepts(StyleProperty::ColumnCount, &auto));
    assert!(validate::accepts(
        StyleProperty::ColumnCount,
        &StyleValue::Number { value: 3.0 }
    ));
    for invalid in [0.0, 0.5, 2.5] {
        assert!(!validate::accepts(
            StyleProperty::ColumnCount,
            &StyleValue::Number { value: invalid }
        ));
    }
    assert!(validate::accepts(StyleProperty::ColumnWidth, &auto));
    assert!(validate::accepts(
        StyleProperty::ColumnWidth,
        &StyleValue::Length {
            value: 12.0,
            unit: LengthUnit::Em,
        }
    ));
    for (property, keyword) in [
        (StyleProperty::ColumnFill, "balance"),
        (StyleProperty::ColumnFill, "auto"),
        (StyleProperty::ColumnSpan, "all"),
        (StyleProperty::BreakInside, "avoid-column"),
    ] {
        assert!(validate::accepts(
            property,
            &StyleValue::Keyword {
                value: keyword.into()
            }
        ));
    }
    assert!(!validate::accepts(
        StyleProperty::BreakInside,
        &StyleValue::Keyword {
            value: "sometimes".into()
        }
    ));
}

#[test]
fn scrollbar_properties_validate_roundtrip_and_negotiate() {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    let style = document["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style");
    for declaration in [
        json!({
            "property":"scrollbarWidth",
            "value":{"kind":"keyword","value":"thin"},
            "from":{"syntax":"stylesheet","text":"scrollbar-width:thin","location":location}
        }),
        json!({
            "property":"scrollbarGutter",
            "value":{"kind":"keyword","value":"stable both-edges"},
            "from":{"syntax":"stylesheet","text":"scrollbar-gutter:stable both-edges","location":location}
        }),
        json!({
            "property":"scrollbarColor",
            "value":{
                "kind":"scrollbarColor",
                "thumb":"#112233",
                "thumbCss":"oklab(0.4 0.1 0.2)",
                "track":"#44556677"
            },
            "from":{"syntax":"stylesheet","text":"scrollbar-color:oklab(0.4 0.1 0.2) #44556677","location":location}
        }),
    ] {
        style.push(declaration);
    }
    let text = document.to_string();
    let model = SourceModel::from_json(&text).expect("scrollbar model is valid");
    let required = model.required_features();
    for property in [
        StyleProperty::ScrollbarWidth,
        StyleProperty::ScrollbarColor,
        StyleProperty::ScrollbarGutter,
    ] {
        assert!(
            required.contains(&ReaderFeature::StyleProperty(property)),
            "missing reader feature for {property:?}"
        );
    }
    let errors = SourceModel::from_json_with_capabilities(&text, &ReaderCapabilities::base())
        .expect_err("base reader must reject additive scrollbar properties");
    for name in ["ScrollbarWidth", "ScrollbarColor", "ScrollbarGutter"] {
        assert!(
            errors.iter().any(|error| error.message.contains(name)),
            "missing base-reader error for {name}: {errors:?}"
        );
    }
    let serialized = model.to_json().expect("serializes");
    assert!(serialized.contains(r#""kind": "scrollbarColor""#));
    assert!(serialized.contains(r#""thumbCss": "oklab(0.4 0.1 0.2)""#));
    let reparsed = SourceModel::from_json(&serialized).expect("round trip");
    assert_eq!(reparsed, model);

    assert!(validate::accepts(
        StyleProperty::ScrollbarColor,
        &StyleValue::Keyword {
            value: "auto".into()
        }
    ));
    assert!(!validate::accepts(
        StyleProperty::ScrollbarColor,
        &StyleValue::Color {
            value: "#112233".into(),
            css: None
        }
    ));
    assert!(!validate::accepts(
        StyleProperty::ScrollbarWidth,
        &StyleValue::Keyword {
            value: "wide".into()
        }
    ));
    assert!(!validate::accepts(
        StyleProperty::ScrollbarGutter,
        &StyleValue::Keyword {
            value: "both-edges".into()
        }
    ));

    let mut invalid = document.clone();
    invalid["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .last_mut()
        .expect("scrollbar-color declaration")["value"]["thumb"] = json!("red");
    let errors = rust_errors(&invalid);
    assert!(
        errors.iter().any(|error| error.contains("thumb")),
        "invalid thumb color must fail semantically: {errors:?}"
    );
}

#[test]
fn font_size_evidence_and_expansion_environment_validate_and_negotiate() {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    document["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .push(json!({
            "property":"fontSize",
            "value":{"kind":"length","value":0.25,"unit":"em"},
            "fontSizeEvidence":{"specifiedPx":4.0,"computedPx":6.0,"absolutelySized":false},
            "from":{"syntax":"stylesheet","text":"font-size:.25em","location":location}
        }));
    document["environment"] = json!({
        "language":"en-US",
        "languageSource":"cli",
        "fontMinimums":{"hardPx":0,"logicalPx":6},
        "scrollbar":{"type":"classic","autoThickness":15.0,"thinThickness":11.0}
    });
    let text = document.to_string();
    let model = SourceModel::from_json(&text).expect("font evidence model is valid");
    let required = model.required_features();
    assert!(required.contains(&ReaderFeature::FontSizeEvidence));
    assert!(required.contains(&ReaderFeature::ExpansionEnvironment));
    assert!(
        SourceModel::from_json_with_capabilities(&text, &ReaderCapabilities::base()).is_err(),
        "base readers must reject the additive evidence and environment"
    );
    let roundtrip =
        SourceModel::from_json(&model.to_json().expect("serialize")).expect("roundtrip");
    assert_eq!(roundtrip, model);

    let mut wrong_property = document.clone();
    wrong_property["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .last_mut()
        .expect("font declaration")["property"] = json!("lineHeight");
    assert!(
        rust_errors(&wrong_property)
            .iter()
            .any(|error| error.contains("only valid on a fontSize declaration")),
        "wrong-property evidence must be rejected"
    );

    for thickness in [0.0, -1.0] {
        let mut invalid = document.clone();
        invalid["environment"]["scrollbar"]["autoThickness"] = json!(thickness);
        assert!(
            rust_errors(&invalid)
                .iter()
                .any(|error| error.contains("autoThickness")),
            "non-positive thickness must be rejected"
        );
    }

    for evidence in [
        json!({"specifiedPx":0.0,"computedPx":6.0,"absolutelySized":false}),
        json!({"specifiedPx":7.0,"computedPx":6.0,"absolutelySized":false}),
    ] {
        let mut invalid = document.clone();
        invalid["components"][0]["root"]["style"]
            .as_array_mut()
            .expect("style")
            .last_mut()
            .expect("font declaration")["fontSizeEvidence"] = evidence;
        assert!(
            !rust_errors(&invalid).is_empty(),
            "inconsistent evidence must be rejected"
        );
    }
}

fn redirect_edge(from: &str, to: Value) -> Value {
    json!({
        "id": format!("redirect:{from}"),
        "from": from,
        "to": to,
        "origin": "syntax",
        "evidence": "executed route record field declared by a stack rule",
        "location": {"file": "src/App.tsx", "line": 10, "column": 9, "start": 236, "end": 275},
    })
}

fn with_redirects(edges: Vec<Value>) -> Value {
    let mut document = reference();
    document["redirectEdges"] = Value::Array(edges);
    document
}

fn parsed(document: &Value) -> SourceModel {
    SourceModel::from_json(&document.to_string()).expect("redirect document is valid")
}

#[test]
fn declared_redirect_is_an_edge_that_resolves_to_its_target_screen() {
    let document = with_redirects(vec![redirect_edge(
        "/home",
        json!({"kind": "route", "route": "/settings/"}),
    )]);
    let model = parsed(&document);
    assert!(
        model
            .required_features()
            .contains(&ReaderFeature::RedirectEdge)
    );
    assert!(
        model
            .screens
            .iter()
            .all(|screen| screen.route.as_deref() != Some("/home")),
        "a redirect route is not a screen"
    );
    assert_eq!(
        resolve_redirect(&model, "/home/"),
        RedirectResolution::Screen {
            chain: vec!["/home".into(), "/settings".into()],
            screen: "route:/settings".into(),
        }
    );
    assert_eq!(
        resolve_redirect(&model, "/settings"),
        RedirectResolution::NotRedirect
    );
    assert_eq!(
        model
            .to_json()
            .map(|text| serde_json::from_str::<Value>(&text).ok())
            .ok()
            .flatten()
            .map(|v| v["redirectEdges"].clone()),
        Some(document["redirectEdges"].clone())
    );
}

#[test]
fn chain_of_two_declared_redirects_resolves_to_the_final_screen() {
    let model = parsed(&with_redirects(vec![
        redirect_edge("/a", json!({"kind": "route", "route": "/b"})),
        redirect_edge("/b", json!({"kind": "route", "route": "/settings"})),
    ]));
    assert_eq!(
        resolve_redirect(&model, "/a"),
        RedirectResolution::Screen {
            chain: vec!["/a".into(), "/b".into(), "/settings".into()],
            screen: "route:/settings".into(),
        }
    );
}

#[test]
fn redirect_cycle_unknown_or_unresolved_target_stays_unknown_with_a_reason() {
    let model = parsed(&with_redirects(vec![
        redirect_edge("/a", json!({"kind": "route", "route": "/b"})),
        redirect_edge("/b", json!({"kind": "route", "route": "/a"})),
        redirect_edge("/c", json!({"kind": "route", "route": "/missing"})),
        redirect_edge(
            "/d",
            json!({"kind": "unresolved", "reason": "target is computed at run time"}),
        ),
    ]));
    let reason = |route: &str| match resolve_redirect(&model, route) {
        RedirectResolution::Unknown { reason, .. } => reason,
        other => panic!("{route} must stay unknown, got {other:?}"),
    };
    assert_eq!(
        reason("/a"),
        "declared redirects form a cycle: /a → /b → /a"
    );
    assert_eq!(
        reason("/c"),
        "redirect target /missing is not a concrete screen route"
    );
    assert_eq!(
        reason("/d"),
        "redirect target of /d is unresolved: target is computed at run time"
    );
}

#[test]
fn redirect_edges_reject_screens_templates_and_old_readers() {
    let errors = rust_errors(&with_redirects(vec![redirect_edge(
        "/settings",
        json!({"kind": "route", "route": "/"}),
    )]));
    assert!(
        errors
            .iter()
            .any(|error| error.contains("is also a screen")),
        "{errors:?}"
    );
    let errors = rust_errors(&with_redirects(vec![redirect_edge(
        "/orders/:id",
        json!({"kind": "route", "route": "/"}),
    )]));
    assert!(
        errors.iter().any(|error| error.contains("concrete route")),
        "{errors:?}"
    );
    let document = with_redirects(vec![redirect_edge(
        "/home",
        json!({"kind": "route", "route": "/"}),
    )]);
    let Err(errors) = SourceModel::from_json_with_capabilities(
        &document.to_string(),
        &ReaderCapabilities::base(),
    ) else {
        panic!("a base reader must reject redirect edges");
    };
    assert!(
        errors
            .iter()
            .any(|error| error.to_string().contains("RedirectEdge")),
        "{errors:?}"
    );
}

#[test]
fn implicit_grid_requires_sparse_direction_and_nonempty_track_lists() {
    for (property, value) in [
        (
            "gridAutoFlow",
            json!({"kind":"keyword","value":"column dense"}),
        ),
        ("gridAutoFlow", json!({"kind":"number","value":2})),
        ("gridAutoColumns", json!({"kind":"keyword","value":"auto"})),
        ("gridAutoRows", json!({"kind":"tracks","tracks":[]})),
    ] {
        let mut document = additive_v1_document();
        let declarations = document["components"][0]["root"]["style"]
            .as_array_mut()
            .expect("style");
        let target = declarations
            .iter_mut()
            .find(|d| d["property"] == property)
            .expect("implicit grid");
        target["value"] = value;
        assert!(
            SourceModel::from_json(&document.to_string()).is_err(),
            "{property}"
        );
    }
}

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
fn grid_template_areas_and_grid_line_round_trip_and_validate_rectangles() {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    document["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .extend([
            json!({
                "property": "gridTemplateAreas",
                "value": {
                    "kind": "gridAreas",
                    "rows": [[null, "scrollbar-y"], ["scrollbar-x", null]]
                },
                "from": {"syntax": "stylesheet", "text": "grid-template-areas: \". scrollbar-y\" \"scrollbar-x .\"", "location": location}
            }),
            json!({
                "property": "gridColumnStart",
                "value": {"kind": "gridLine", "name": "scrollbar-y"},
                "from": {"syntax": "stylesheet", "text": "grid-column-start: scrollbar-y", "location": location}
            }),
            json!({
                "property": "gridColumnEnd",
                "value": {"kind": "gridLine", "name": "scrollbar-y", "index": -1},
                "from": {"syntax": "stylesheet", "text": "grid-column-end: -1 scrollbar-y", "location": location}
            }),
            json!({
                "property": "gridRowStart",
                "value": {"kind": "gridLine", "name": "scrollbar-y", "span": true, "index": 2},
                "from": {"syntax": "stylesheet", "text": "grid-row-start: span 2 scrollbar-y", "location": location}
            }),
            json!({
                "property": "gridRowEnd",
                "value": {"kind": "gridLine", "name": "scrollbar-y", "span": true},
                "from": {"syntax": "stylesheet", "text": "grid-row-end: span scrollbar-y", "location": location}
            }),
        ]);
    let json_text = document.to_string();
    let model = SourceModel::from_json(&json_text).expect("valid grid areas & lines");
    let required = model.required_features();
    assert!(required.contains(&ReaderFeature::StyleProperty(
        StyleProperty::GridTemplateAreas
    )));
    assert!(required.contains(&ReaderFeature::GridAreasValue));
    assert!(required.contains(&ReaderFeature::GridLineValue));
    assert!(
        SourceModel::from_json_with_capabilities(&json_text, &ReaderCapabilities::base()).is_err()
    );
    // An older reader supporting GridColumnStart but not GridLineValue must reject gridLine.
    let mut named_only = reference();
    named_only["components"][0]["root"]["style"]
        .as_array_mut()
        .expect("style")
        .push(json!({
            "property": "gridColumnStart",
            "value": {"kind": "gridLine", "name": "scrollbar-y"},
            "from": {"syntax": "stylesheet", "text": "grid-column-start: scrollbar-y", "location": location}
        }));
    let named_json = named_only.to_string();
    let without_grid_line = ReaderCapabilities::base()
        .with_feature(ReaderFeature::StyleProperty(StyleProperty::GridColumnStart));
    assert!(SourceModel::from_json_with_capabilities(&named_json, &without_grid_line).is_err());
    let with_grid_line = without_grid_line.with_feature(ReaderFeature::GridLineValue);
    assert!(SourceModel::from_json_with_capabilities(&named_json, &with_grid_line).is_ok());
    let reparsed = SourceModel::from_json(&model.to_json().expect("serialize")).expect("reparse");
    assert_eq!(reparsed, model);

    for bad_areas in [
        json!({"kind": "gridAreas", "rows": []}),
        json!({"kind": "gridAreas", "rows": [[]]}),
        json!({"kind": "gridAreas", "rows": [["a", "a"], ["a", null]]}),
        json!({"kind": "gridAreas", "rows": [["a", null, "a"]]}),
        json!({"kind": "gridAreas", "rows": [["a", "b"], ["a"]]}),
        json!({"kind": "gridAreas", "rows": [["a b"]]}),
        json!({"kind": "gridAreas", "rows": [["a.b"]]}),
    ] {
        let mut invalid = reference();
        let location = invalid["components"][0]["root"]["location"].clone();
        invalid["components"][0]["root"]["style"]
            .as_array_mut()
            .expect("style")
            .push(json!({
                "property": "gridTemplateAreas",
                "value": bad_areas,
                "from": {"syntax": "stylesheet", "text": "grid-template-areas: bad", "location": location}
            }));
        assert!(
            !rust_errors(&invalid).is_empty(),
            "invalid gridAreas {bad_areas} must be rejected"
        );
    }

    for bad_line in [
        json!({"kind": "gridLine", "name": "auto"}),
        json!({"kind": "gridLine", "name": "span"}),
        json!({"kind": "gridLine", "name": "default"}),
        json!({"kind": "gridLine", "name": "123"}),
        json!({"kind": "gridLine", "name": ""}),
        json!({"kind": "gridLine", "name": "main", "index": 0}),
        json!({"kind": "gridLine", "name": "main", "span": true, "index": 0}),
        json!({"kind": "gridLine", "name": "main", "span": true, "index": -1}),
    ] {
        let mut invalid = reference();
        let location = invalid["components"][0]["root"]["location"].clone();
        invalid["components"][0]["root"]["style"]
            .as_array_mut()
            .expect("style")
            .push(json!({
                "property": "gridColumnStart",
                "value": bad_line,
                "from": {"syntax": "stylesheet", "text": "grid-column-start: bad", "location": location}
            }));
        assert!(
            !rust_errors(&invalid).is_empty(),
            "invalid gridLine {bad_line} must be rejected"
        );
    }
}

#[test]
fn executed_document_determinism_validates_and_rejects_malformed_inputs() {
    let mut valid = reference();
    valid["executedDocument"] = json!({
        "url": "https://app.example.test/",
        "servedRoot": "file:///app/",
        "determinism": {
            "schemaVersion": 1,
            "fixedNow": 1735689600000_i64,
            "seed": 7743330_u32,
            "locale": "en-US",
            "timezone": "UTC",
            "clockReads": 2,
            "randomReads": 4,
            "unseeded": ["RSA-PSS generateKey"]
        }
    });
    assert!(
        rust_errors(&valid).is_empty(),
        "valid executedDocument.determinism must pass: {:?}",
        rust_errors(&valid)
    );

    for (label, bad_det) in [
        (
            "zero schemaVersion",
            json!({"schemaVersion": 0, "fixedNow": 0, "seed": 1, "locale": "en-US", "timezone": "UTC"}),
        ),
        (
            "empty locale",
            json!({"schemaVersion": 1, "fixedNow": 0, "seed": 1, "locale": "", "timezone": "UTC"}),
        ),
        (
            "unnamed operation",
            json!({"schemaVersion": 1, "fixedNow": 0, "seed": 1, "locale": "en-US", "timezone": "UTC", "unseeded": [""]}),
        ),
        (
            "empty timezone",
            json!({"schemaVersion": 1, "fixedNow": 0, "seed": 1, "locale": "en-US", "timezone": ""}),
        ),
    ] {
        let mut invalid = reference();
        invalid["executedDocument"] = json!({
            "url": "https://app.example.test/",
            "servedRoot": "file:///app/",
            "determinism": bad_det
        });
        assert!(
            !rust_errors(&invalid).is_empty(),
            "invalid executedDocument.determinism ({label}) must fail validation"
        );
    }
}

#[test]
fn object_binding_defaults_emit_only_the_schema_spelling() {
    let canonical = json!({
        "kind": "object",
        "properties": {"label": "title"},
        "unsupportedDefaults": ["label"]
    });
    for key in ["unsupportedDefaults", "unsupported_defaults"] {
        let input = json!({"kind":"object", "properties":{"label":"title"}, (key):["label"]});
        let binding: BindingPattern = serde_json::from_value(input).expect("valid object binding");
        assert_eq!(serde_json::to_value(binding).expect("serialize"), canonical);
    }
    let mut duplicate = canonical;
    duplicate["unsupported_defaults"] = json!([]);
    assert!(serde_json::from_value::<BindingPattern>(duplicate).is_err());
}

#[test]
fn object_binding_defaults_omit_missing_and_empty_sets() {
    let minimal = json!({"kind":"object", "properties":{}});
    for input in [
        minimal.clone(),
        json!({"kind":"object", "properties":{}, "unsupportedDefaults":[]}),
        json!({"kind":"object", "properties":{}, "unsupported_defaults":[]}),
    ] {
        let binding: BindingPattern = serde_json::from_value(input).expect("valid object binding");
        assert_eq!(serde_json::to_value(binding).expect("serialize"), minimal);
    }
}

#[test]
fn schema_accepts_supported_expression_operators_and_string_builtins() {
    let schema: Value = serde_json::from_str(include_str!(
        "../../../../schemas/source-model.v1.schema.json"
    ))
    .expect("v1 schema");
    let variants = schema["$defs"]["expr"]["oneOf"]
        .as_array()
        .expect("expression variants");
    for (kind, field, supported, unsupported) in [
        ("unary", "operator", &["!", "-", "typeof"][..], "void"),
        ("binary", "operator", &["-", "*", "/", "%"][..], "**"),
        ("builtin", "name", &["indexOf", "split"][..], "eval"),
    ] {
        let mut allowed = std::collections::BTreeSet::new();
        for variant in variants {
            let mut variant = variant;
            let mut seen = std::collections::BTreeSet::new();
            while let Some(reference) = variant.get("$ref") {
                let path = reference
                    .as_str()
                    .and_then(|r| r.strip_prefix('#'))
                    .expect("local expression reference");
                assert!(seen.insert(path), "cyclic expression reference: {path}");
                variant = schema.pointer(path).expect("dangling expression reference");
            }
            if variant["properties"]["kind"]["const"] != kind {
                continue;
            }
            let vocabulary = &variant["properties"][field];
            let values = match (vocabulary.get("const"), vocabulary.get("enum")) {
                (Some(value), None) => std::slice::from_ref(value),
                (None, Some(values)) => values.as_array().expect("enum array").as_slice(),
                _ => panic!("expected closed vocabulary for {kind}.{field}"),
            };
            for value in values {
                let value = value.as_str().expect("string vocabulary");
                assert!(allowed.insert(value), "duplicate {kind}.{field}: {value}");
            }
        }
        for &value in supported {
            assert!(allowed.contains(value), "{kind}: {value}");
        }
        assert!(!allowed.contains(unsupported), "{kind}: {unsupported}");
        if kind == "unary" {
            assert_eq!(allowed, supported.iter().copied().collect());
        }
    }
}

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
        "../../../../schemas/source-model.v1.schema.json"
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

#[test]
fn a_font_file_the_archive_does_not_ship_keeps_its_path() {
    let mut document = reference();
    let location = document["components"][0]["root"]["location"].clone();
    let face = |source: Value| {
        json!({"fontFaces": [{
            "id": "font:a", "family": "Inter", "sources": [source],
            "origin": "syntax", "location": location,
        }]})
    };
    document["documentStyle"] =
        face(json!({"kind": "unavailable", "path": "fonts/inter.woff2", "format": "woff2"}));
    let model = SourceModel::from_json(&document.to_string()).expect("a withheld font is valid");
    let again = SourceModel::from_json(&model.to_json().expect("serialize")).expect("roundtrip");
    assert_eq!(again, model);
    for (source, wanted) in [
        (
            json!({"kind": "unavailable", "path": "../inter.woff2"}),
            "must be a project-relative path",
        ),
        (
            json!({"kind": "external", "url": "fonts/inter.woff2"}),
            "must be an external HTTP URL",
        ),
    ] {
        document["documentStyle"] = face(source);
        let errors = rust_errors(&document);
        assert!(
            errors.iter().any(|error| error.contains(wanted)),
            "{errors:#?}"
        );
    }
}

mod documents;
mod drawing;
mod edges;
mod readers;
mod shadow_roots;
mod style_values;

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
    let highlights = Highlight::deserialize(StrDeserializer::<Names>::new("__probe__"))
        .expect_err("unknown highlight")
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
    let targets = definitions["condition"]["properties"]["highlight"]["enum"]
        .as_array()
        .expect("highlight enum");
    assert_eq!(
        highlights.iter().copied().collect::<BTreeSet<_>>(),
        targets
            .iter()
            .filter_map(Value::as_str)
            .collect::<BTreeSet<_>>()
    );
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

/// Shapes the JSON Schema also rejects (`tools/check/model-cases.json`).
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

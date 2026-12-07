//! Generic session evidence for browserless execution.
//!
//! The extraction here is deliberately behavioral and type-directed. It records every
//! statically resolvable standard storage or cookie key read by project source. It does
//! not infer meaning from file, function, prop, or key names; the runtime itself decides
//! whether seeded values alter execution.

use dui_core::source_model::{ItemSchema, SlotKind, SourceModel, TypeRef};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct DerivedSession {
    pub storage: BTreeMap<String, String>,
    pub session_storage: BTreeMap<String, String>,
    pub cookies: BTreeMap<String, String>,
    pub provenance: BTreeMap<String, String>,
}

fn deterministic_mock_value(key: &str) -> String {
    format!("mock value for {key}")
}

fn scalar_shape_value(shape: &Value) -> Option<Value> {
    match shape.get("kind").and_then(Value::as_str)? {
        "literal" => shape.get("value").cloned(),
        "union" => shape
            .get("members")?
            .as_array()?
            .iter()
            .filter(|member| {
                member.get("kind").and_then(Value::as_str) != Some("literal")
                    || !member.get("value").is_some_and(Value::is_null)
            })
            .find_map(scalar_shape_value),
        "string" => Some(json!("mock value")),
        "boolean" => Some(json!(true)),
        "number" => Some(json!(1)),
        _ => None,
    }
}

fn object_shape_value(shape: &Value, index: usize, depth: usize) -> Option<Value> {
    if depth > 7 {
        return None;
    }
    match shape.get("kind").and_then(Value::as_str)? {
        "object" => {
            let mut object = Map::new();
            for field in shape.get("fields")?.as_array()? {
                if field.get("optional").and_then(Value::as_bool) == Some(true) {
                    continue;
                }
                let name = field.get("name")?.as_str()?;
                object.insert(
                    name.to_owned(),
                    object_shape_value(field.get("shape")?, index, depth + 1)?,
                );
            }
            Some(Value::Object(object))
        }
        "array" => Some(Value::Array(
            (0..3)
                .map(|row| object_shape_value(shape.get("item")?, index + row + 1, depth + 1))
                .collect::<Option<Vec<_>>>()?,
        )),
        "union" => shape
            .get("members")?
            .as_array()?
            .iter()
            .filter(|member| {
                member.get("kind").and_then(Value::as_str) != Some("literal")
                    || !member.get("value").is_some_and(Value::is_null)
            })
            .find_map(|member| object_shape_value(member, index, depth + 1)),
        "literal" => shape.get("value").cloned(),
        "string" => Some(json!(format!("mock value {index}"))),
        "boolean" => Some(json!(index % 2 == 0)),
        "number" => Some(json!(index + 1)),
        _ => None,
    }
}

fn typed_session_value(
    read: &dui_core::source_model::SessionRead,
    key: &str,
) -> (String, &'static str) {
    if let Some(shape) = &read.consumer_shape {
        let kind = shape.get("kind").and_then(Value::as_str);
        if kind == Some("object") || kind == Some("array") {
            if let Some(value) = object_shape_value(shape, 0, 0) {
                return (
                    serde_json::to_string(&value).unwrap_or_else(|_| deterministic_mock_value(key)),
                    "checker consumer object type",
                );
            }
        }
        if let Some(value) = scalar_shape_value(shape) {
            return (
                value
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| value.to_string()),
                "checker consumer scalar type",
            );
        }
    }
    (
        deterministic_mock_value(key),
        "standard storage string type",
    )
}

/// Derive deterministic session values exclusively from source-model facts reported by the
/// language adapter. Reads with unresolved keys remain unresolved and are never seeded.
pub fn derive_storage_session(model: &SourceModel) -> Option<DerivedSession> {
    let mut derived = DerivedSession::default();
    let mut seen = BTreeMap::<(String, u32, u8), &dui_core::source_model::SessionRead>::new();
    for read in &model.session_reads {
        let key = (
            read.location.file.clone(),
            read.location.start,
            read.mechanism as u8,
        );
        seen.entry(key)
            .and_modify(|existing| {
                if existing.origin != dui_core::source_model::Origin::Compiler
                    && read.origin == dui_core::source_model::Origin::Compiler
                {
                    *existing = read;
                }
            })
            .or_insert(read);
    }
    for read in seen.into_values() {
        let Some(key) = read
            .key
            .as_deref()
            .filter(|key| !key.is_empty() && key.len() <= 160)
        else {
            continue;
        };
        let (value, type_source) = typed_session_value(read, key);
        let (field, target) = match read.mechanism {
            dui_core::source_model::SessionReadMechanism::LocalStorage => {
                ("storage", &mut derived.storage)
            }
            dui_core::source_model::SessionReadMechanism::SessionStorage => {
                ("sessionStorage", &mut derived.session_storage)
            }
            dui_core::source_model::SessionReadMechanism::CookieStore => {
                ("cookies", &mut derived.cookies)
            }
            dui_core::source_model::SessionReadMechanism::DocumentCookie => continue,
        };
        target.entry(key.to_owned()).or_insert(value);
        derived.provenance.insert(
            format!("{field}.{key}"),
            format!(
                "mock: {} for key read at {}:{} ({:?})",
                type_source, read.location.file, read.location.line, read.origin
            ),
        );
    }
    (!derived.storage.is_empty()
        || !derived.session_storage.is_empty()
        || !derived.cookies.is_empty())
    .then_some(derived)
}

fn collect_opaque_texts(value: &Value, output: &mut Vec<String>, depth: usize) {
    if depth > 40 {
        return;
    }
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("opaque")
                && let Some(text) = object.get("text").and_then(Value::as_str)
            {
                output.push(text.to_owned());
            }
            for child in object.values() {
                collect_opaque_texts(child, output, depth + 1);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_opaque_texts(child, output, depth + 1);
            }
        }
        _ => {}
    }
}

fn type_name(ty: &TypeRef) -> String {
    match ty {
        TypeRef::Boolean => "boolean".into(),
        TypeRef::String => "string".into(),
        TypeRef::Number => "number".into(),
        TypeRef::Enum { .. } => "enum".into(),
        TypeRef::Array { .. } => "array".into(),
        TypeRef::Object { schema } => schema.clone(),
        TypeRef::Node => "node".into(),
        TypeRef::Function => "function".into(),
        TypeRef::Unknown { text } => text.clone().unwrap_or_else(|| "unknown".into()),
    }
}

fn sample_type(
    ty: &TypeRef,
    schemas: &BTreeMap<String, &ItemSchema>,
    label: &str,
    index: usize,
    depth: usize,
) -> Option<Value> {
    if depth > 8 {
        return None;
    }
    match ty {
        TypeRef::Boolean => Some(Value::Bool(index % 2 == 0)),
        TypeRef::String => Some(Value::String(format!("{label} {index}"))),
        TypeRef::Number => Some(Value::Number((index + 1).into())),
        TypeRef::Enum { values } => values
            .get(index % values.len().max(1))
            .cloned()
            .or_else(|| values.first().cloned()),
        TypeRef::Array { item } => Some(Value::Array(
            (0..3)
                .map(|row| sample_type(item, schemas, label, index + row + 1, depth + 1))
                .collect::<Option<Vec<_>>>()?,
        )),
        TypeRef::Object { schema } => {
            let schema = schemas.get(schema)?;
            let mut object = Map::new();
            for field in &schema.fields {
                if field.optional {
                    continue;
                }
                object.insert(
                    field.name.to_string(),
                    sample_type(
                        &field.ty,
                        schemas,
                        &format!("{label} {}", field.name),
                        index,
                        depth + 1,
                    )?,
                );
            }
            Some(Value::Object(object))
        }
        TypeRef::Node | TypeRef::Function | TypeRef::Unknown { .. } => None,
    }
}

/// Derive response bodies for same-origin literal fetches from the type of the slot whose own
/// source names the request. This intentionally covers simple typed fetch expressions first;
/// unresolved shapes remain pending in the worker rather than receiving invented data.
pub fn derive_response_mocks(
    model: &SourceModel,
) -> (
    BTreeMap<String, Value>,
    BTreeMap<String, String>,
    Vec<String>,
) {
    let schemas = model
        .item_schemas
        .iter()
        .map(|schema| (schema.id.clone(), schema))
        .collect::<BTreeMap<_, _>>();
    let fetch_path = Regex::new(r#"fetch\s*\(\s*["'](/[^"'#]+)["']"#)
        .expect("same-origin fetch extraction pattern");
    let mut resources = BTreeMap::<String, Value>::new();
    let mut provenance = BTreeMap::<String, String>::new();
    let mut unresolved = Vec::<String>::new();
    for component in &model.components {
        for slot in &component.slots {
            if !matches!(
                slot.kind,
                SlotKind::Query | SlotKind::External | SlotKind::Store | SlotKind::Local
            ) {
                continue;
            }
            let mut texts = slot.source.clone().into_iter().collect::<Vec<_>>();
            if let Some(initial) = &slot.initial {
                collect_opaque_texts(
                    &serde_json::to_value(initial).unwrap_or_else(|_| json!({})),
                    &mut texts,
                    0,
                );
            }
            let mut paths = Vec::<String>::new();
            for text in texts {
                for capture in fetch_path.captures_iter(&text) {
                    paths.push(capture[1].to_owned());
                }
            }
            paths.sort();
            paths.dedup();
            for path in paths {
                let Some(body) = sample_type(&slot.ty, &schemas, "mock", 0, 0) else {
                    unresolved.push(format!(
                        "{path}: response type is unresolved at {}:{}",
                        slot.location.file, slot.location.line
                    ));
                    continue;
                };
                let resource = json!({"body":body,"contentType":"application/json"});
                if let Some(existing) = resources.get(&path) {
                    if existing != &resource {
                        resources.remove(&path);
                        provenance.remove(&path);
                        unresolved.push(format!("{path}: conflicting response shapes"));
                        continue;
                    }
                } else {
                    resources.insert(path.clone(), resource);
                    provenance.insert(
                        path,
                        format!(
                            "mock: type {} at {}:{}",
                            type_name(&slot.ty),
                            slot.location.file,
                            slot.location.line
                        ),
                    );
                }
            }
        }
    }
    unresolved.sort();
    unresolved.dedup();
    (resources, provenance, unresolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::source_model::SourceModel;

    fn model(session_reads: Value) -> SourceModel {
        serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name":"test","version":"0"},
            "files": [],
            "sessionReads": session_reads,
        }))
        .unwrap_or_else(|error| panic!("valid test model: {error}"))
    }

    fn read(key: Value, shape: Value, origin: &str) -> Value {
        json!({
            "id":"src/a.ts#session-read.10",
            "mechanism":"localStorage",
            "key":key,
            "consumerType":{"kind":"unknown"},
            "consumerShape":shape,
            "origin":origin,
            "location":{"file":"src/a.ts","line":1,"column":1,"start":10,"end":40},
        })
    }

    #[test]
    fn typed_compiler_shape_generates_json_session_value_with_provenance() {
        let shape = json!({"kind":"object","fields":[
            {"name":"id","shape":{"kind":"string"}},
            {"name":"roles","shape":{"kind":"array","item":{"kind":"string"}}}
        ]});
        let model = model(json!([read(json!("session"), shape, "compiler")]));
        let derived = derive_storage_session(&model).expect("session derives");
        let value: Value = serde_json::from_str(&derived.storage["session"]).expect("json value");
        assert_eq!(value["id"], "mock value 0");
        assert_eq!(value["roles"].as_array().map(Vec::len), Some(3));
        assert!(
            derived.provenance["storage.session"].starts_with("mock: checker consumer object type")
        );
    }

    #[test]
    fn dynamic_keys_stay_unseeded_and_compiler_facts_win() {
        let dynamic = json!({
            "id":"src/a.ts#session-read.20",
            "mechanism":"localStorage",
            "consumerType":{"kind":"unknown"},
            "origin":"compiler",
            "location":{"file":"src/a.ts","line":2,"column":1,"start":20,"end":50},
            "unresolved":"dynamic key"
        });
        assert!(derive_storage_session(&model(json!([dynamic]))).is_none());

        let weak = read(json!("same"), json!({"kind":"string"}), "syntax");
        let mut strong = read(
            json!("same"),
            json!({"kind":"literal","value":"typed"}),
            "compiler",
        );
        strong["id"] = json!("src/a.ts#session-read.10.compiler");
        let model = model(json!([weak, strong]));
        let derived = derive_storage_session(&model).expect("session derives");
        assert_eq!(derived.storage["same"], "typed");
    }
}

//! Whether the schema has every field that the Rust model reads.
use super::{Input, MODEL_SCHEMA, examples};
use crate::{
    Result,
    json_schema::{Schema, items, target},
};
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value, json};
use std::{collections::BTreeSet, fs};

const UNKNOWN: &str = "?";

/// Every object of `value` by its path.
fn objects(value: &Value, path: &mut Vec<String>, found: &mut Vec<Vec<String>>) {
    let parts: Vec<_> = match value {
        Value::Array(all) => {
            let all = all.iter().enumerate();
            all.map(|(index, part)| (index.to_string(), part)).collect()
        }
        Value::Object(all) => {
            found.push(path.clone());
            all.iter()
                .map(|(name, part)| (name.clone(), part))
                .collect()
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => return,
    };
    for (step, part) in parts {
        path.push(step);
        objects(part, path, found);
        path.pop();
    }
}

/// The fields that the reader knows for the object at `at`. A field that no object has makes
/// serde list them. An object that takes any name, or one of several shapes, has no such list.
fn read_by_rust(model: &Value, at: &str) -> BTreeSet<String> {
    let mut model = model.clone();
    if let Some(object) = model.pointer_mut(at).and_then(Value::as_object_mut) {
        object.insert(UNKNOWN.to_owned(), json!(null));
    }
    let error = serde_json::from_value::<SourceModel>(model).err();
    let text = error.map(|error| error.to_string()).unwrap_or_default();
    let known = text.strip_prefix("unknown field `?`, expected ");
    let names = known.unwrap_or_default().split('`').skip(1).step_by(2);
    names.map(str::to_owned).collect()
}

/// The properties that the schema names for the object at `path` in a value that it accepts.
fn properties_at(schema: &Schema, value: &Value, path: &[String]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    names_at(schema, &schema.root, value, path, &mut found);
    found
}

fn names_at(
    schema: &Schema,
    rule: &Value,
    value: &Value,
    path: &[String],
    found: &mut BTreeSet<String>,
) {
    if let Some(rule) = rule.get("$ref").and_then(|to| target(&schema.root, to)) {
        names_at(schema, rule, value, path, found);
    }
    for list in ["allOf", "anyOf", "oneOf"] {
        for choice in rule.get(list).map_or(&[][..], items) {
            if schema.accepts(choice, value) {
                names_at(schema, choice, value, path, found);
            }
        }
    }
    let named = rule.get("properties").and_then(Value::as_object);
    let Some((step, rest)) = path.split_first() else {
        found.extend(named.into_iter().flat_map(Map::keys).cloned());
        return;
    };
    let (next, part) = if let Some(all) = value.as_array() {
        let index = step.parse::<usize>().unwrap_or(usize::MAX);
        let own = rule.get("prefixItems").and_then(|all| all.get(index));
        (own.or_else(|| rule.get("items")), all.get(index))
    } else {
        let own = named.and_then(|named| named.get(step));
        let next = own.or_else(|| rule.get("additionalProperties"));
        (next, value.get(step))
    };
    if let (Some(next), Some(part)) = (next, part) {
        names_at(schema, next, part, rest, found);
    }
}

/// The fields that `schema` lacks in the objects of a valid model.
fn missing(schema: &Schema, model: &Value, seen: &mut BTreeSet<String>) -> Vec<String> {
    let mut all = Vec::new();
    objects(model, &mut Vec::new(), &mut all);
    let mut missing = Vec::new();
    for path in all {
        let at: String = path.iter().map(|step| escaped(step)).collect();
        // Equal objects at equal places have equal fields.
        let object = model.pointer(&at).and_then(Value::as_object);
        let shape: Vec<_> = object
            .into_iter()
            .flatten()
            .map(|(name, value)| {
                let kind = value
                    .as_str()
                    .filter(|_| name == "kind")
                    .unwrap_or_default();
                format!("{name}={kind}")
            })
            .collect();
        let place: Vec<_> = path
            .iter()
            .map(|step| {
                if step.parse::<usize>().is_ok() {
                    "*"
                } else {
                    step
                }
            })
            .collect();
        if !seen.insert(format!("{} {}", place.join("/"), shape.join(","))) {
            continue;
        }
        let named = properties_at(schema, model, &path);
        let unnamed = read_by_rust(model, &at).into_iter();
        let unnamed = unnamed.filter(|field| !named.contains(field));
        missing.extend(unnamed.map(|field| format!("{at}/{field}")));
    }
    missing
}

fn escaped(step: &str) -> String {
    format!("/{}", step.replace('~', "~0").replace('/', "~1"))
}

#[test]
fn the_schema_has_every_field_that_the_reader_knows() -> Result {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let read = |path: &str| fs::read(format!("{root}{path}"));
    let schema = serde_json::from_slice(&read(MODEL_SCHEMA)?)?;
    let schema = Schema::new(schema, true)?;
    let model = serde_json::from_slice(&read("fixtures/source-model/model.json")?)?;
    let cases = serde_json::from_slice(&read("tools/check/model-cases.json")?)?;
    let (_, inputs) = examples(model, cases)?;
    let whole = |input: &&Input| input.valid && input.pointer.is_empty();
    let mut seen = BTreeSet::new();
    let missing: Vec<_> = (inputs.iter().filter(whole))
        .flat_map(|input| missing(&schema, &input.value, &mut seen))
        .collect();
    assert!(
        missing.is_empty(),
        "the schema lacks:\n{}",
        missing.join("\n")
    );
    Ok(())
}

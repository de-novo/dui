//! Owns making example values for a type shape.

use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

fn representative_budget(
    shape: &Value,
    name: &str,
    depth: usize,
    budget: &mut usize,
) -> Option<Value> {
    representative_value_budget(shape, name, depth, budget, None)
}

fn indexed_representative_budget(
    shape: &Value,
    name: &str,
    depth: usize,
    budget: &mut usize,
    index: usize,
) -> Option<Value> {
    representative_value_budget(shape, name, depth, budget, Some(index))
}

fn representative_value_budget(
    shape: &Value,
    name: &str,
    depth: usize,
    budget: &mut usize,
    item_index: Option<usize>,
) -> Option<Value> {
    if depth > 7 || *budget == 0 {
        return None;
    }
    *budget -= 1;
    match shape.get("kind").and_then(Value::as_str)? {
        "literal" => shape.get("value").cloned(),
        "boolean" => Some(json!(item_index.is_none_or(|index| index % 2 == 1))),
        "number" => Some(json!(item_index.unwrap_or(1))),
        "string" => Some(json!(match item_index {
            Some(index) => format!("mock {name} {index}"),
            None => format!("mock {name}"),
        })),
        "array" => {
            representative_value_budget(shape.get("item")?, name, depth + 1, budget, item_index)
                .map(|item| json!([item]))
        }
        "object" => {
            let mut object = Map::new();
            for field in shape.get("fields")?.as_array()? {
                let Some(field_name) = field.get("name").and_then(Value::as_str) else {
                    continue;
                };
                if let Some(value) = representative_value_budget(
                    field.get("shape")?,
                    field_name,
                    depth + 1,
                    budget,
                    item_index,
                ) {
                    object.insert(field_name.to_owned(), value);
                }
            }
            Some(Value::Object(object))
        }
        "union" => {
            let members = shape.get("members")?.as_array()?;
            if members.is_empty() {
                return None;
            }
            let Some(index) = item_index else {
                return members.iter().find_map(|member| {
                    representative_value_budget(member, name, depth + 1, budget, None)
                });
            };
            if members
                .iter()
                .all(|member| member.get("kind").and_then(Value::as_str) == Some("literal"))
            {
                return members[(index - 1) % members.len()].get("value").cloned();
            }
            let non_null = members
                .iter()
                .filter(|member| {
                    member.get("kind").and_then(Value::as_str) != Some("literal")
                        || !member.get("value").is_some_and(Value::is_null)
                })
                .collect::<Vec<_>>();
            let candidates = if non_null.is_empty() {
                members.iter().collect::<Vec<_>>()
            } else {
                non_null
            };
            if !candidates.is_empty() {
                for offset in 0..candidates.len() {
                    let member = candidates[(index - 1 + offset) % candidates.len()];
                    if let Some(value) =
                        representative_value_budget(member, name, depth + 1, budget, item_index)
                    {
                        return Some(value);
                    }
                }
            }
            members.iter().find_map(|member| {
                representative_value_budget(member, name, depth + 1, budget, item_index)
            })
        }
        _ => None,
    }
}

const MOCK_GENERATION_WORK_BUDGET: usize = 512;

pub(super) fn shape_variants(shape: &Value, name: &str, depth: usize) -> Vec<(String, Value)> {
    let mut budget = MOCK_GENERATION_WORK_BUDGET;
    shape_variants_budget(shape, name, depth, &mut budget)
}

pub(super) fn variant_label(value: &Value, fallback: &str) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(value) => value.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) if text.len() <= 32 => text.replace(' ', "-"),
        Value::Array(items) if items.is_empty() => "empty".into(),
        Value::Array(items) if items.len() == 1 => "one".into(),
        Value::Array(_) => "many".into(),
        Value::Object(_) => "object".into(),
        _ => fallback.into(),
    }
}

fn shape_variants_budget(
    shape: &Value,
    name: &str,
    depth: usize,
    budget: &mut usize,
) -> Vec<(String, Value)> {
    if depth > 7 || *budget == 0 {
        return Vec::new();
    }
    *budget -= 1;
    match shape.get("kind").and_then(Value::as_str) {
        Some("literal") => shape
            .get("value")
            .cloned()
            .map(|value| vec![(variant_label(&value, "literal"), value)])
            .unwrap_or_default(),
        Some("boolean") => vec![("false".into(), json!(false)), ("true".into(), json!(true))],
        Some("number") => vec![("one".into(), json!(1))],
        Some("string") => vec![("value".into(), json!(format!("mock {name}")))],
        Some("array") => {
            let mut variants = vec![("empty".into(), json!([]))];
            if let Some(item) = representative_budget(
                shape.get("item").unwrap_or(&Value::Null),
                name,
                depth + 1,
                budget,
            ) {
                variants.push(("one".into(), json!([item])));
                let item_shape = shape.get("item").unwrap_or(&Value::Null);
                let mut many_budget = MOCK_GENERATION_WORK_BUDGET * 3;
                let many = (1..=3)
                    .map(|index| {
                        indexed_representative_budget(
                            item_shape,
                            name,
                            depth + 1,
                            &mut many_budget,
                            index,
                        )
                    })
                    .collect::<Option<Vec<_>>>();
                if let Some(items) = many {
                    variants.push(("many".into(), Value::Array(items)));
                }
            }
            variants
        }
        Some("object") => {
            let Some(fields) = shape.get("fields").and_then(Value::as_array) else {
                return Vec::new();
            };
            let mut per_field = Vec::new();
            for field in fields {
                let Some(field_name) = field.get("name").and_then(Value::as_str) else {
                    continue;
                };
                let variants = shape_variants_budget(
                    field.get("shape").unwrap_or(&Value::Null),
                    field_name,
                    depth + 1,
                    budget,
                );
                if !variants.is_empty() {
                    per_field.push((field_name.to_owned(), variants));
                }
            }
            if per_field.is_empty() {
                return Vec::new();
            }
            let mut base = Map::new();
            for (field_name, variants) in &per_field {
                if let Some((_, value)) = variants.first() {
                    base.insert(field_name.clone(), value.clone());
                }
            }
            let mut out = vec![("object".into(), Value::Object(base.clone()))];
            // One-at-a-time field alternates expose nullable, literal and Boolean decisions
            // without a cartesian explosion. This is the rule-based combination boundary.
            for (field_name, variants) in &per_field {
                for (variant, value) in variants.iter().skip(1).take(3) {
                    let mut next = base.clone();
                    next.insert(field_name.clone(), value.clone());
                    out.push((format!("{field_name}={variant}"), Value::Object(next)));
                }
            }
            out
        }
        Some("union") => {
            let mut variants = Vec::new();
            for member in shape
                .get("members")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                variants.extend(shape_variants_budget(member, name, depth + 1, budget));
            }
            let mut seen = BTreeSet::new();
            variants
                .into_iter()
                .filter(|(_, value)| seen.insert(serde_json::to_string(value).unwrap_or_default()))
                .collect()
        }
        _ => Vec::new(),
    }
}

pub(super) fn canonical_json(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// Rank a candidate for the combined review state. Null, absent-like false values and empty
/// collections are lower than representative content; ties use canonical JSON so compiler
/// union ordering cannot affect the result.
fn representative_score(value: &Value) -> (u8, usize) {
    match value {
        Value::Null => (0, 0),
        Value::Bool(false) => (1, 0),
        Value::Bool(true) => (3, 0),
        Value::Number(_) => (3, 0),
        Value::String(text) if text.is_empty() => (1, 0),
        Value::String(text) => (3, text.len()),
        Value::Array(items) if items.is_empty() => (1, 0),
        Value::Array(items) => (3, items.len()),
        Value::Object(fields) => (3, fields.len()),
    }
}

fn better_representative(candidate: Value, current: Value) -> Value {
    let candidate_score = representative_score(&candidate);
    let current_score = representative_score(&current);
    if candidate_score > current_score
        || (candidate_score == current_score
            && canonical_json(&candidate) < canonical_json(&current))
    {
        candidate
    } else {
        current
    }
}

/// One representative value for combined screen review. Unlike the per-input variants this
/// deliberately chooses non-null, non-empty and true values at every object depth. Unknown,
/// function and node shapes still produce no value; dui does not invent them.
fn representative_state_value(
    shape: &Value,
    name: &str,
    depth: usize,
    budget: &mut usize,
) -> Option<Value> {
    if depth > 7 || *budget == 0 {
        return None;
    }
    *budget -= 1;
    match shape.get("kind").and_then(Value::as_str)? {
        "literal" => shape.get("value").cloned(),
        "boolean" => Some(json!(true)),
        "number" => Some(json!(1)),
        "string" => Some(json!(format!("mock {name}"))),
        "array" => representative_state_value(shape.get("item")?, name, depth + 1, budget)
            .map(|item| json!([item])),
        "object" => {
            let mut object = Map::new();
            for field in shape.get("fields")?.as_array()? {
                let Some(field_name) = field.get("name").and_then(Value::as_str) else {
                    continue;
                };
                if let Some(value) =
                    representative_state_value(field.get("shape")?, field_name, depth + 1, budget)
                {
                    object.insert(field_name.to_owned(), value);
                }
            }
            Some(Value::Object(object))
        }
        "union" => {
            let mut best: Option<Value> = None;
            for member in shape.get("members")?.as_array()? {
                if let Some(value) = representative_state_value(member, name, depth + 1, budget) {
                    best = Some(match best {
                        None => value,
                        Some(current) => better_representative(value, current),
                    });
                }
            }
            best
        }
        _ => None,
    }
}

pub(super) fn combined_representative(shape: &Value, name: &str) -> Option<Value> {
    let mut budget = 512usize;
    representative_state_value(shape, name, 0, &mut budget)
}

/// Canonical deterministic mock for a compiler-proven structured value. The rules are the
/// closed representative rules used by combined review states: unions choose the best
/// non-null candidate with canonical-JSON ties, Booleans are `true`, numbers are `1`,
/// strings are field-name-based, arrays hold one representative item, objects fill every
/// representable field, and unknown, function or node shapes produce nothing.
pub(crate) fn canonical_representative_value(shape: &Value, name: &str) -> Option<Value> {
    combined_representative(shape, name)
}

#[cfg(test)]
mod tests {
    use super::shape_variants;
    use serde_json::{Value, json};
    use std::collections::BTreeSet;

    #[test]
    fn type_shape_variants_cover_scalars_unions_arrays_and_object_alternates() {
        let nullable = json!({"kind":"union","members":[
            {"kind":"literal","value":null},
            {"kind":"string"}
        ]});
        let variants = shape_variants(&nullable, "session", 0);
        assert_eq!(
            variants,
            vec![
                ("null".to_owned(), Value::Null),
                ("value".to_owned(), json!("mock session")),
            ]
        );

        let list = json!({"kind":"array","item":{"kind":"string"}});
        let variants = shape_variants(&list, "screens", 0);
        assert_eq!(variants[0], ("empty".to_owned(), json!([])));
        assert_eq!(variants[1].1.as_array().map(Vec::len), Some(1));
        assert_eq!(variants[2].1.as_array().map(Vec::len), Some(3));

        let object = json!({"kind":"object","fields":[
            {"name":"error","shape":{"kind":"union","members":[{"kind":"literal","value":null},{"kind":"string"}]}},
            {"name":"enabled","shape":{"kind":"boolean"}}
        ]});
        let variants = shape_variants(&object, "bag", 0);
        assert!(variants.iter().any(|(name, _)| name == "object"));
        assert!(variants.iter().any(|(name, value)| {
            name == "error=value" && value["error"] == json!("mock error")
        }));
        assert!(
            variants
                .iter()
                .any(|(name, value)| { name == "enabled=true" && value["enabled"] == json!(true) })
        );
        assert!(shape_variants(&json!({"kind":"unknown"}), "opaque", 0).is_empty());
    }

    #[test]
    fn many_array_items_are_distinguishable_typed_and_deterministic() {
        let list = json!({"kind":"array","item":{"kind":"object","fields":[
            {"name":"id","shape":{"kind":"string"}},
            {"name":"name","shape":{"kind":"string"}},
            {"name":"count","shape":{"kind":"number"}},
            {"name":"enabled","shape":{"kind":"boolean"}},
            {"name":"status","shape":{"kind":"union","members":[
                {"kind":"literal","value":"open"},
                {"kind":"literal","value":"closed"}
            ]}},
            {"name":"note","shape":{"kind":"union","members":[
                {"kind":"literal","value":null},
                {"kind":"string"}
            ]}},
            {"name":"tags","shape":{"kind":"array","item":{"kind":"string"}}}
        ]}});
        let variants = shape_variants(&list, "organizations", 0);
        let one = variants
            .iter()
            .find(|(name, _)| name == "one")
            .expect("one variant")
            .1
            .as_array()
            .expect("one array");
        assert_eq!(one[0]["name"], json!("mock name"));
        assert_eq!(one[0]["count"], json!(1));
        assert_eq!(one[0]["note"], Value::Null);
        assert_eq!(one[0]["tags"], json!(["mock tags"]));

        let many = variants
            .iter()
            .find(|(name, _)| name == "many")
            .expect("many variant")
            .1
            .as_array()
            .expect("many array");
        assert_eq!(many.len(), 3);
        assert_eq!(
            many.iter()
                .map(|item| item["name"].clone())
                .collect::<Vec<_>>(),
            vec![
                json!("mock name 1"),
                json!("mock name 2"),
                json!("mock name 3")
            ]
        );
        let ids = many
            .iter()
            .map(|item| item["id"].as_str().expect("id").to_owned())
            .collect::<BTreeSet<_>>();
        assert_eq!(ids.len(), 3, "identifier-like strings must be unique");
        assert_eq!(
            many.iter()
                .map(|item| item["count"].clone())
                .collect::<Vec<_>>(),
            vec![json!(1), json!(2), json!(3)]
        );
        assert!(
            many.iter().all(|item| item["enabled"].is_boolean()),
            "booleans must remain valid boolean values"
        );
        assert_eq!(
            many.iter()
                .map(|item| item["status"].clone())
                .collect::<Vec<_>>(),
            vec![json!("open"), json!("closed"), json!("open")],
            "literal unions may cycle through their finite domain"
        );
        assert_eq!(
            many.iter()
                .map(|item| item["note"].clone())
                .collect::<Vec<_>>(),
            vec![
                json!("mock note 1"),
                json!("mock note 2"),
                json!("mock note 3")
            ],
            "mixed nullable unions prefer indexable non-null values"
        );
        assert_eq!(many[0]["tags"], json!(["mock tags 1"]));
        assert_eq!(many[1]["tags"], json!(["mock tags 2"]));
        assert_eq!(many[2]["tags"], json!(["mock tags 3"]));
        assert_ne!(many[0], many[1]);
        assert_ne!(many[1], many[2]);
        assert_eq!(shape_variants(&list, "organizations", 0), variants);
    }

    #[test]
    fn wide_array_items_keep_a_many_variant_within_the_work_bound() {
        let fields = (0..200)
            .map(|index| json!({"name":format!("field{index}"),"shape":{"kind":"string"}}))
            .collect::<Vec<_>>();
        let list = json!({"kind":"array","item":{"kind":"object","fields":fields}});
        let variants = shape_variants(&list, "rows", 0);
        let one = variants
            .iter()
            .find(|(name, _)| name == "one")
            .expect("one variant");
        assert_eq!(one.1[0]["field0"], json!("mock field0"));
        let many = variants
            .iter()
            .find(|(name, _)| name == "many")
            .expect("wide object arrays still have a many variant");
        assert_eq!(many.1[0]["field199"], json!("mock field199 1"));
        assert_eq!(many.1[2]["field199"], json!("mock field199 3"));
    }

    #[test]
    fn nested_array_many_variants_are_distinguishable() {
        let object = json!({"kind":"object","fields":[
            {"name":"tags","shape":{"kind":"array","item":{"kind":"string"}}}
        ]});
        let variants = shape_variants(&object, "bag", 0);
        let nested = variants
            .iter()
            .find(|(name, _)| name == "tags=many")
            .expect("nested many variant");
        assert_eq!(
            nested.1["tags"],
            json!(["mock tags 1", "mock tags 2", "mock tags 3"])
        );
    }
}

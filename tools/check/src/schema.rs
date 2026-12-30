use crate::{Result, json_schema::Schema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, process::Command};

#[cfg(test)]
mod fields;

const MODEL_SCHEMA: &str = "schemas/source-model.v1.schema.json";

#[derive(Deserialize)]
struct Case {
    suite: String,
    name: String,
    valid: bool,
    #[serde(default)]
    edits: Vec<Edit>,
    condition: Option<Value>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Edit {
    Set { set: String, value: Value },
    Append { append: String, value: Vec<Value> },
    Remove { remove: String },
    Reverse { reverse: String },
}

impl Edit {
    fn apply(self, model: &mut Value) -> Result {
        match self {
            Edit::Set { set, value } => {
                let (parent, key) = set.rsplit_once('/').ok_or("missing path")?;
                let item = model
                    .pointer_mut(parent)
                    .ok_or_else(|| format!("missing parent {parent}"))?;
                if let Some(items) = item.as_array_mut() {
                    *items.get_mut(key.parse::<usize>()?).ok_or("missing item")? = value;
                } else {
                    item.as_object_mut()
                        .ok_or("expected object")?
                        .insert(key.to_string(), value);
                }
            }
            Edit::Append { append, value } => model
                .pointer_mut(&append)
                .and_then(Value::as_array_mut)
                .ok_or("missing array")?
                .extend(value),
            Edit::Remove { remove } => {
                let (parent, key) = remove.rsplit_once('/').ok_or("missing path")?;
                model
                    .pointer_mut(parent)
                    .and_then(Value::as_object_mut)
                    .and_then(|obj| obj.remove(key))
                    .ok_or_else(|| format!("missing {remove}"))?;
            }
            Edit::Reverse { reverse } => model
                .pointer_mut(&reverse)
                .and_then(Value::as_array_mut)
                .ok_or("missing array")?
                .reverse(),
        }
        Ok(())
    }
}

/// A value for the schema at a JSON pointer, and whether it must be accepted.
struct Input {
    name: String,
    valid: bool,
    pointer: &'static str,
    value: Value,
}

fn verify(path: &str, inputs: Vec<Input>) -> Result {
    // This schema leaves out the types that its conditions imply.
    let strict = path != "rules/render/schema.json";
    let schema = serde_json::from_slice(&fs::read(path)?)?;
    let schema = Schema::new(schema, strict).map_err(|error| format!("{path}: {error}"))?;
    for input in inputs {
        let problems = schema.problems(input.pointer, &input.value)?;
        if problems.is_empty() != input.valid {
            let reason = if input.valid {
                problems.join(", ")
            } else {
                "unexpectedly accepted".to_owned()
            };
            return Err(format!("{path}: {}: {reason}", input.name).into());
        }
    }
    Ok(())
}

pub fn validate(path: &str, model: &Value) -> Result {
    let input = Input {
        name: path.to_owned(),
        valid: true,
        pointer: "",
        value: model.clone(),
    };
    verify(path, vec![input])
}

// Fixture edits are relative to the current reference model. Load each example
// from a fresh copy so a rejection cannot be caused by an earlier mutation.
fn examples(model: Value, cases: Vec<Case>) -> Result<(Value, Vec<Input>)> {
    let mut report = json!({"ok":true,"schemaRejects":0,"additiveRejects":0,"readerOnly":0});
    let mut inputs = vec![Input {
        name: "reference model".to_owned(),
        valid: true,
        pointer: "",
        value: model.clone(),
    }];
    for case in cases {
        let key = match case.suite.as_str() {
            "rejected" => Some("schemaRejects"),
            "additiveRejected" => Some("additiveRejects"),
            "readerOnly" => Some("readerOnly"),
            _ => None,
        };
        if let Some(key) = key {
            report[key] = json!(report[key].as_u64().ok_or("missing count")? + 1)
        }
        let (pointer, value) = if let Some(condition) = case.condition {
            ("/$defs/builtCssContainerCondition", condition)
        } else {
            let mut value = model.clone();
            for change in case.edits {
                change.apply(&mut value)?
            }
            ("", value)
        };
        inputs.push(Input {
            name: case.name,
            valid: case.valid,
            pointer,
            value,
        });
    }
    Ok((report, inputs))
}

pub fn check() -> Result {
    let model = serde_json::from_slice(&fs::read("fixtures/source-model/model.json")?)?;
    let cases = serde_json::from_slice(&fs::read("tools/check/model-cases.json")?)?;
    let (report, inputs) = examples(model, cases)?;
    verify(MODEL_SCHEMA, inputs)?;
    if !Command::new("cargo")
        .args([
            "test",
            "--locked",
            "--quiet",
            "-p",
            "dui-core",
            "source_model",
        ])
        .status()?
        .success()
    {
        return Err("source model reader tests failed".into());
    }
    println!("{report}");
    Ok(())
}

#[test]
fn case_edits_are_independent() -> Result {
    let cases = serde_json::from_value(json!([
        {"suite":"rejected","name":"missing","valid":false,"edits":[{"remove":"/field"}]},
        {"suite":"readerOnly","name":"order","valid":true,"edits":[{"reverse":"/field"},{"append":"/field","value":[3]},{"set":"/field/1","value":4}]}
    ]))?;
    let (report, inputs) = examples(json!({"field":[1,2]}), cases)?;
    assert_eq!(inputs[1].value, json!({}));
    assert_eq!(inputs[2].value, json!({"field":[2,4,3]}));
    assert_eq!(report["schemaRejects"], 1);
    assert_eq!(report["readerOnly"], 1);
    Ok(())
}

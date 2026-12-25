use crate::Result;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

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

type Input = (String, bool, Value);

fn verify(path: &str, inputs: Vec<Input>) -> Result {
    let mut cmd = Command::new("node");
    cmd.args(["scripts/validate-schema.mts", path]);
    if path == "rules/render/schema.json" {
        cmd.arg("--relaxed");
    }
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let mut stdin = child.stdin.take().ok_or("missing Ajv stdin")?;
    // Read replies concurrently. Validation errors may fill the pipe before all cases are sent.
    let writer = std::thread::spawn(move || -> std::io::Result<_> {
        let mut expected = vec![];
        for (name, valid, payload) in inputs {
            serde_json::to_writer(&mut stdin, &payload)?;
            writeln!(stdin)?;
            expected.push((name, valid));
        }
        Ok(expected)
    });
    let result = child.wait_with_output()?;
    let written = writer.join().map_err(|_| "failed to send schema cases")?;
    if !result.status.success() {
        return Err(format!("Ajv failed for {path}").into());
    }
    let expected = written?;
    let output = String::from_utf8(result.stdout)?;
    if output.lines().count() != expected.len() {
        return Err("wrong number of schema verdicts".into());
    }
    for ((name, valid), line) in expected.into_iter().zip(output.lines()) {
        let reason: Option<String> = serde_json::from_str(line)?;
        if reason.is_none() != valid {
            return Err(format!(
                "{path}: {name}: {}",
                reason.as_deref().unwrap_or("unexpectedly accepted")
            )
            .into());
        }
    }
    Ok(())
}

pub fn validate(path: &str, model: &Value) -> Result {
    verify(path, vec![(path.into(), true, json!({"value":model}))])
}

// Fixture edits are relative to the current reference model. Load each example
// from a fresh copy so a rejection cannot be caused by an earlier mutation.
fn examples(model: Value, cases: Vec<Case>) -> Result<(Value, Vec<Input>)> {
    let mut report = json!({"ok":true,"schemaRejects":0,"additiveRejects":0,"readerOnly":0});
    let mut inputs = vec![("reference model".to_owned(), true, json!({"value":model}))];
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
        let payload = if let Some(condition) = case.condition {
            json!({"schema":"https://github.com/de-novo/dui/blob/main/schemas/source-model.v1.schema.json#/$defs/builtCssContainerCondition","value":condition})
        } else {
            let mut value = model.clone();
            for change in case.edits {
                change.apply(&mut value)?
            }
            json!({"value":value})
        };
        inputs.push((case.name, case.valid, payload));
    }
    Ok((report, inputs))
}

pub fn check() -> Result {
    let model = serde_json::from_slice(&fs::read("fixtures/source-model/model.json")?)?;
    let cases = serde_json::from_slice(&fs::read("tools/check/model-cases.json")?)?;
    let (report, inputs) = examples(model, cases)?;
    verify("schemas/source-model.v1.schema.json", inputs)?;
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
    assert_eq!(inputs[1].2["value"], json!({}));
    assert_eq!(inputs[2].2["value"], json!({"field":[2,4,3]}));
    assert_eq!(report["schemaRejects"], 1);
    assert_eq!(report["readerOnly"], 1);
    Ok(())
}

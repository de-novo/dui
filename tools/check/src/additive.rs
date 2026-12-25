//! Version 1 evolves by addition. Match tagged alternatives by kind so inserting
//! a branch before an existing one does not change its identity.
use crate::Result;
use serde_json::Value;
use std::{env, fs, process::Command};

const SCHEMA: &str = "schemas/source-model.v1.schema.json";

fn branch(value: &Value, index: usize) -> String {
    value["properties"]["kind"]
        .get("const")
        .map_or_else(|| format!("#{index}"), |tag| format!("kind={tag}"))
}

fn changes(base: &Value, head: &Value, path: &str, errors: &mut Vec<String>) {
    if !base.is_object() {
        return;
    }
    if !head.is_object() {
        errors.push(format!("{path}: removed"));
        return;
    }
    for key in ["properties", "$defs"] {
        if let Some(entries) = base[key].as_object() {
            for (name, old) in entries {
                let p = format!("{path}.{key}.{name}");
                if let Some(new) = head[key].get(name) {
                    changes(old, new, &p, errors);
                } else {
                    errors.push(format!("{p}: removed or renamed"))
                }
            }
        }
    }
    for old in base["enum"].as_array().into_iter().flatten() {
        if !head["enum"].as_array().is_some_and(|a| a.contains(old)) {
            errors.push(format!("{path}.enum: {old} removed or renamed"));
        }
    }
    if let Some(old) = base.get("const")
        && head.get("const") != Some(old)
    {
        errors.push(format!("{path}.const: changed from {old}"));
    }
    for name in head["required"].as_array().into_iter().flatten() {
        if !base["required"]
            .as_array()
            .is_some_and(|a| a.contains(name))
            && name
                .as_str()
                .is_some_and(|n| base["properties"].get(n).is_some())
        {
            errors.push(format!(
                "{path}.required: existing field {name} became required"
            ));
        }
    }
    for key in ["items", "additionalProperties", "not", "if", "then", "else"] {
        if base[key].is_object() {
            changes(&base[key], &head[key], &format!("{path}.{key}"), errors)
        }
    }
    for key in ["oneOf", "anyOf", "allOf", "prefixItems"] {
        let Some(from) = base[key].as_array() else {
            continue;
        };
        let to = head[key]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, b)| (branch(b, i), b))
            .collect::<std::collections::BTreeMap<_, _>>();
        for (i, old) in from.iter().enumerate() {
            let id = branch(old, i);
            let p = format!("{path}.{key}[{id}]");
            if let Some(new) = to.get(&id) {
                changes(old, new, &p, errors)
            } else {
                errors.push(format!("{p}: removed or renamed"))
            }
        }
    }
}

pub fn check() -> Result {
    let base = env::var("SOURCE_MODEL_BASE").unwrap_or_else(|_| "origin/main".into());
    let git = Command::new("git")
        .args(["show", &format!("{base}:{SCHEMA}")])
        .output()?;
    if !git.status.success() {
        println!(
            "{}",
            serde_json::json!({"ok":true,"skipped":format!("no {SCHEMA} at {base}")})
        );
        return Ok(());
    }
    let mut errors = Vec::new();
    changes(
        &serde_json::from_slice(&git.stdout)?,
        &serde_json::from_slice(&fs::read(SCHEMA)?)?,
        "$",
        &mut errors,
    );
    if !errors.is_empty() {
        return Err(format!(
            "source model v1 must change only by addition; use schemaVersion 2 for:\n{}",
            errors.join("\n")
        )
        .into());
    }
    println!("{}", serde_json::json!({"ok":true,"base":base}));
    Ok(())
}

#[test]
fn new_tag_is_additive_but_removals_and_required_fields_break_readers() {
    use serde_json::json;
    let old = json!({"properties":{"kind":{"enum":["a","b"]},"size":{"type":"number"}},"required":["kind"],"oneOf":[{"properties":{"kind":{"const":"box"}}}]});
    let mut new = old.clone();
    new["properties"]["kind"]["enum"] = json!(["a", "b", "c"]);
    new["properties"]["extra"] = json!({});
    new["oneOf"] = json!([{"properties":{"kind":{"const":"text"}}},old["oneOf"][0]]);
    let mut errors = vec![];
    changes(&old, &new, "$", &mut errors);
    assert!(errors.is_empty());
    new["oneOf"] = json!([]);
    new["properties"] = json!({"kind":{"enum":["b"]}});
    new["required"] = json!(["kind", "size"]);
    changes(&old, &new, "$", &mut errors);
    assert_eq!(errors.len(), 4);
}

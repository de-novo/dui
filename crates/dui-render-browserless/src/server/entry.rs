//! Select the built server interface and declared resource answers before
//! starting Node. Keep live exports, regular expressions and streams in Node.
use serde_json::{Value, json};
use std::{borrow::Cow, collections::BTreeMap};

fn enabled(value: &Value) -> bool {
    match value {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Null => false,
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn contract(input: &Value) -> Option<Value> {
    let name = input["export"].as_str()?;
    let export: Vec<_> = if matches!(name, "" | "default") {
        Vec::new()
    } else {
        name.split('.').collect()
    };
    let construct = match input["construct"].as_str() {
        Some(kind @ ("direct" | "factory" | "class")) => Some(kind),
        _ => None,
    };
    let invoke = &input["invoke"];
    let manifest = &input["manifest"];
    Some(json!({
        "export": export,
        "construct": construct,
        "initialize": enabled(&input["initialize"]),
        "assetReader": enabled(&input["assetReader"]),
        "assetRoots": input["assetRoots"].as_array().map_or_else(|| json!([""]), |_| input["assetRoots"].clone()),
        "manifest": (manifest.is_object() || manifest.is_array()).then_some(manifest),
        "node": invoke == "node",
        "invoke": if invoke.is_null() { json!("respond") } else { invoke.clone() },
    }))
}

// Retain unanswered keys. An explicit null for an absolute URL shadows a
// pathname answer. Borrow bodies so large declared responses are never cloned.
type Answer<'a> = (&'static str, &'a Value, &'a Value);
fn answer(value: &Value) -> Answer<'_> {
    let outcome = if value.get("body").is_some() {
        "answered"
    } else if value == "failed" {
        "failed"
    } else {
        "pending"
    };
    (outcome, &value["body"], &value["contentType"])
}

fn resources(state: &Value) -> BTreeMap<Cow<'_, str>, Answer<'_>> {
    let environment = &state["environment"]["resources"];
    let selected = if environment.is_null() {
        &state["resources"]
    } else {
        environment
    };
    match selected {
        Value::Object(items) => items
            .iter()
            .map(|(key, value)| (Cow::Borrowed(key.as_str()), answer(value)))
            .collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, value)| (Cow::Owned(index.to_string()), answer(value)))
            .collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => BTreeMap::new(),
    }
}

pub(super) fn encode(state: &Value, request: Value) -> serde_json::Result<Vec<u8>> {
    let settings = json!({
        "contract": contract(&state["serverContract"]),
        "workingDirectory": enabled(&state["serverWorkingDirectory"]).then_some(&state["serverWorkingDirectory"]),
        "readRoots": state["serverReadRoots"].as_array(),
        "env": state["serverEnv"],
        "blocked": ["net", "tls", "http", "https", "http2", "dns", "dns/promises", "child_process", "worker_threads", "dgram"],
    });
    serde_json::to_vec(&(settings, request, resources(state)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_missing_resource_table_falls_back_to_the_state() {
        let mut state = json!({"resources":[{"body":"value"},"failed",null]});
        let answers = resources(&state);
        assert_eq!(answers["0"].0, "answered");
        assert_eq!(answers["1"].0, "failed");
        assert_eq!(answers["2"].0, "pending");
        state["environment"] = json!({"resources":{}});
        assert!(resources(&state).is_empty());
    }

    #[test]
    fn an_unknown_constructor_is_not_a_direct_call() {
        let settings =
            contract(&json!({"export":"default","construct":"unknown"})).expect("settings");
        assert!(settings["construct"].is_null());
        assert_eq!(settings["export"], json!([]));
        assert_eq!(settings["invoke"], "respond");
    }
}

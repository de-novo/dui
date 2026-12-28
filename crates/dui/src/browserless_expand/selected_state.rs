//! Owns which declared state is executed and the worker input layered from it.

use serde_json::{Map, Value};

pub(super) fn merge_objects(base: &mut Map<String, Value>, overlay: &Map<String, Value>) {
    for (key, value) in overlay {
        match (
            base.get_mut(key).and_then(Value::as_object_mut),
            value.as_object(),
        ) {
            (Some(existing), Some(nested)) => merge_objects(existing, nested),
            _ => {
                base.insert(key.clone(), value.clone());
            }
        }
    }
}

pub(super) fn selected_state_name(
    inputs: Option<&Value>,
    explicit: Option<&str>,
) -> Option<String> {
    let states = inputs
        .and_then(|value| value.get("states"))
        .and_then(Value::as_object)?;
    if states.is_empty() {
        return None;
    }
    if let Some(state) = explicit {
        return Some(if state == "default" {
            inputs
                .and_then(|value| value.get("defaultState"))
                .and_then(Value::as_str)
                .unwrap_or("default")
                .to_owned()
        } else {
            state.to_owned()
        });
    }
    inputs
        .and_then(|value| value.get("defaultState"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| states.keys().next().cloned())
}

pub(super) fn layered_state(
    inputs: Option<&Value>,
    explicit: Option<&str>,
) -> Option<(String, Map<String, Value>)> {
    let selected = selected_state_name(inputs, explicit)?;
    let states = inputs?.get("states")?.as_object()?;
    let declared_default = inputs
        .and_then(|value| value.get("defaultState"))
        .and_then(Value::as_str);
    let mut merged = Map::new();
    if declared_default == Some(selected.as_str())
        && let Some(default_layer) = states.get("default").and_then(Value::as_object)
    {
        merge_objects(&mut merged, default_layer);
    }
    if let Some(entry) = states.get(&selected).and_then(Value::as_object) {
        merge_objects(&mut merged, entry);
    }
    inherit_resource_origins(&mut merged);
    Some((selected, merged))
}

/// A state may name the source beside its resources. Resolve that fallback on
/// the selected copy before either worker binding or empty-list derivation.
/// A particular response can give a more specific source of its own.
fn inherit_resource_origins(state: &mut Map<String, Value>) {
    let Some(origins) = state
        .get("provenance")
        .and_then(|p| p.pointer("/execution/resources"))
        .and_then(Value::as_object)
        .cloned()
    else {
        return;
    };
    let Some(resources) = state
        .get_mut("execution")
        .and_then(|e| e.get_mut("resources"))
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    for (url, origin) in origins {
        let Some(entry) = resources.get_mut(&url) else {
            continue;
        };
        let Some(label) = origin.as_str().filter(|label| !label.trim().is_empty()) else {
            continue;
        };
        let choices = match entry {
            Value::Array(choices) => choices.as_mut_slice(),
            answer => std::slice::from_mut(answer),
        };
        for answer in choices.iter_mut().filter_map(Value::as_object_mut) {
            if answer
                .get("provenance")
                .and_then(Value::as_str)
                .is_none_or(|s| s == "mock" || s.trim().is_empty())
            {
                answer.insert("provenance".into(), Value::String(label.to_owned()));
            }
        }
    }
}

/// Everything the named state supplies, or none when the inputs have no such state.
pub(crate) fn layered_values(inputs: &Value, state: &str) -> Option<Map<String, Value>> {
    let (name, values) = layered_state(Some(inputs), Some(state))?;
    inputs["states"].get(&name)?;
    Some(values)
}

pub(super) fn execution_overlay(
    inputs: Option<&Value>,
    explicit: Option<&str>,
) -> (Option<String>, Map<String, Value>, Map<String, Value>) {
    let Some((selected, state)) = layered_state(inputs, explicit) else {
        return (None, Map::new(), Map::new());
    };
    let environment = state
        .get("environment")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let execution = state
        .get("execution")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    (Some(selected), environment, execution)
}

pub(super) fn worker_state(
    inputs: Option<&Value>,
    explicit_state: Option<&str>,
) -> (Option<String>, Value) {
    let (_selected, environment, execution) = execution_overlay(inputs, explicit_state);
    let mut env = Map::new();
    if let Some(language) = execution
        .get("language")
        .or_else(|| environment.get("language"))
    {
        env.insert("language".into(), language.clone());
    }
    if let Some(online) = execution
        .get("navigatorOnLine")
        .or_else(|| environment.get("navigatorOnLine"))
    {
        env.insert("navigatorOnLine".into(), online.clone());
    }
    let mut storage = Map::new();
    if let Some(values) = environment.get("storage").and_then(Value::as_object) {
        merge_objects(&mut storage, values);
    }
    if let Some(values) = execution.get("storage").and_then(Value::as_object) {
        merge_objects(&mut storage, values);
    }
    env.insert("storage".into(), Value::Object(storage));
    for field in ["sessionStorage", "cookies"] {
        let mut merged = Map::new();
        if let Some(values) = environment.get(field).and_then(Value::as_object) {
            merge_objects(&mut merged, values);
        }
        if let Some(values) = execution.get(field).and_then(Value::as_object) {
            merge_objects(&mut merged, values);
        }
        env.insert(field.into(), Value::Object(merged));
    }
    let mut resources = Map::new();
    if let Some(values) = environment.get("resources").and_then(Value::as_object) {
        merge_objects(&mut resources, values);
    }
    if let Some(values) = execution.get("resources").and_then(Value::as_object) {
        merge_objects(&mut resources, values);
    }
    env.insert("resources".into(), Value::Object(resources));
    if let Some(requests) = execution.get("requests") {
        env.insert("requests".into(), requests.clone());
    }
    let mut state = Map::new();
    state.insert("environment".into(), Value::Object(env));
    if let Some(slots) =
        layered_state(inputs, explicit_state).and_then(|(_, entry)| entry.get("slots").cloned())
    {
        state.insert("slots".into(), slots);
    }
    if let Some(boot) = execution.get("bootData").and_then(Value::as_object) {
        merge_objects(&mut state, boot);
    }
    state.remove(super::action_replay::BINDING);
    (
        selected_state_name(inputs, explicit_state),
        Value::Object(state),
    )
}

pub(super) fn state_input_provenance(
    mock_route_input: bool,
    inputs: Option<&Value>,
    explicit_state: Option<&str>,
    execution_overlay: &Map<String, Value>,
    worker_state: &Value,
) -> &'static str {
    let has_mock_resources = worker_state
        .pointer("/environment/resources")
        .and_then(Value::as_object)
        .is_some_and(|resources| !resources.is_empty());
    let has_mock_storage = worker_state
        .pointer("/environment/storage")
        .and_then(Value::as_object)
        .is_some_and(|storage| !storage.is_empty());
    let has_request_mode = worker_state.pointer("/environment/requests").is_some();
    let has_slots = worker_state
        .get("slots")
        .and_then(Value::as_object)
        .is_some_and(|slots| !slots.is_empty());
    let has_boot_data = execution_overlay
        .get("bootData")
        .and_then(Value::as_object)
        .is_some_and(|boot| !boot.is_empty());
    let has_state_mock_provenance = layered_state(inputs, explicit_state)
        .and_then(|(_, state)| state.get("provenance").cloned())
        .and_then(|prov| prov.as_object().cloned())
        .is_some_and(|prov| {
            prov.values().any(|entry| {
                matches!(entry.as_str(), Some("mock"))
                    || entry.as_object().is_some_and(|obj| {
                        matches!(
                            obj.get("kind")
                                .or_else(|| obj.get("label"))
                                .and_then(Value::as_str),
                            Some("mock")
                        )
                    })
            })
        });
    if mock_route_input
        || has_mock_resources
        || has_request_mode
        || has_mock_storage
        || has_slots
        || has_boot_data
        || has_state_mock_provenance
    {
        "mock"
    } else if inputs.is_some() {
        "state"
    } else {
        "default"
    }
}

#[cfg(test)]
mod tests {
    use super::{execution_overlay, worker_state};
    use serde_json::json;

    #[test]
    fn resource_origin_is_a_fallback_for_each_choice_in_the_selected_copy() {
        let inputs = json!({"states":{"default":{
            "execution":{"resources":{
                "/items":[
                    {"request":{"method":"GET"},"body":[1],"provenance":"specific"},
                    {"request":{"method":"POST"},"body":[2]}
                ],
                "/other":"failed"
            }},
            "provenance":{"execution":{"resources":{"/items":"catalog","/other":"unavailable","/missing":"absent"}}}
        }}});
        let (_, state) = worker_state(Some(&inputs), None);
        let resources = &state["environment"]["resources"];
        assert_eq!(resources["/items"][0]["provenance"], "specific");
        assert_eq!(resources["/items"][1]["provenance"], "catalog");
        assert_eq!(resources["/other"], "failed");
        assert!(resources.get("/missing").is_none());
        assert!(
            inputs["states"]["default"]["execution"]["resources"]["/items"][1]
                .get("provenance")
                .is_none()
        );
    }

    #[test]
    fn state_layers_default_under_the_declared_state_and_reads_execution_overlay() {
        let inputs = json!({
            "defaultState":"anonymous",
            "states":{
                "default":{"environment":{"storage":{"theme":"dark"},"resources":{"https://dui.local/a":"failed"}},"execution":{"storage":{"lang":"ko"}}},
                "anonymous":{"environment":{"resources":{"https://dui.local/b":{"body":{"ok":true}}}},"execution":{"url":"/login","bootData":{"hydration":{"x":1}}}}
            }
        });
        let (_selected, _environment, execution) = execution_overlay(Some(&inputs), None);
        assert_eq!(execution.get("url"), Some(&json!("/login")));
        let (_name, state) = worker_state(Some(&inputs), None);
        assert_eq!(state["environment"]["storage"]["theme"], json!("dark"));
        assert_eq!(state["environment"]["storage"]["lang"], json!("ko"));
        assert_eq!(state["hydration"], json!({"x":1}));
    }
}

//! Owns which states apply to a route and what a state supplies.

use super::{reachability::reachable_input_keys, request_states::is_request_state};
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value};

/// Resolve the same state for CLI expansion and background viewer execution.
/// Only the implicit empty/default selection can run without an inputs archive.
pub(crate) fn selected_values(
    inputs: Option<&Value>,
    state: Option<&str>,
) -> Result<dui_expand::InputValues, String> {
    match (inputs, state) {
        (Some(inputs), _) => dui_expand::input_values(inputs, state).map_err(|e| e.to_string()),
        (None, None | Some("default")) => Ok(dui_expand::InputValues::default()),
        (None, Some(_)) => Err("the selected state requires sourceInputs".to_owned()),
    }
}

/// Execution material a state supplies to the browserless worker. Slot and expression
/// values are expansion inputs; they are not runtime facts until execution also carries
/// storage, cookies, or deterministic resource answers.
pub(crate) fn executable_state_material(state: &Value) -> Option<&Map<String, Value>> {
    let execution = state.get("execution")?.as_object()?;
    ["storage", "sessionStorage", "cookies", "resources"]
        .iter()
        .any(|field| {
            execution
                .get(*field)
                .and_then(Value::as_object)
                .is_some_and(|values| !values.is_empty())
        })
        .then_some(execution)
}

/// The deterministic state set for one routed component: the expansion default first,
/// then every `mock:` state that can affect this route. Execution-bearing session states
/// can affect runtime navigation anywhere. Slot and expression mocks apply only when they
/// touch the route component's recursive instance closure, the same closure used to build
/// per-screen combined mock states.
pub(crate) fn deterministic_state_names_for_route(
    inputs: Option<&Value>,
    model: &SourceModel,
    component: &str,
) -> Vec<String> {
    let Some(states) = inputs
        .and_then(|inputs| inputs.get("states"))
        .and_then(Value::as_object)
    else {
        return vec!["default".to_owned()];
    };
    let default = inputs
        .and_then(|inputs| inputs.get("defaultState"))
        .and_then(Value::as_str)
        .unwrap_or("default")
        .to_owned();
    let (slots, expressions) = reachable_input_keys(model, component);
    let mut mocks = states
        .keys()
        .filter(|name| name.starts_with("mock:") && name.as_str() != default.as_str())
        .filter(|name| !is_request_state(name))
        .cloned()
        .collect::<Vec<_>>();
    mocks.sort_by(|left, right| {
        let left_measured = states
            .get(left)
            .is_some_and(|entry| is_measured_control_state(left, entry));
        let right_measured = states
            .get(right)
            .is_some_and(|entry| is_measured_control_state(right, entry));
        right_measured.cmp(&left_measured).then(left.cmp(right))
    });
    let mut out = vec![default];
    for name in mocks {
        let Some(state) = states.get(&name) else {
            continue;
        };
        let touches_slots = state
            .get("slots")
            .and_then(Value::as_object)
            .is_some_and(|values| values.keys().any(|key| slots.contains(key)));
        let touches_expressions = state
            .get("expressions")
            .and_then(Value::as_object)
            .is_some_and(|values| values.keys().any(|key| expressions.contains(key)));
        if executable_state_material(state).is_some() || touches_slots || touches_expressions {
            out.push(name);
        }
    }
    out
}

fn is_measured_control_state(name: &str, entry: &Value) -> bool {
    if !name.starts_with("mock:") || name.starts_with("mock:combined-") {
        return false;
    }
    let Some(slot_provenance) = entry
        .get("provenance")
        .and_then(Value::as_object)
        .and_then(|provenance| provenance.get("slots"))
        .and_then(Value::as_object)
    else {
        return false;
    };
    !slot_provenance.is_empty()
        && slot_provenance.values().all(|value| {
            value
                .as_str()
                .is_some_and(|text| text.starts_with("measured: "))
        })
}

#[cfg(test)]
pub(crate) fn ordered_state_names(inputs: &Value) -> Vec<String> {
    let Some(states) = inputs.get("states").and_then(Value::as_object) else {
        return Vec::new();
    };
    let default_state = inputs
        .get("defaultState")
        .and_then(Value::as_str)
        .unwrap_or("default");
    let mut declared = Vec::new();
    let mut measured = Vec::new();
    let mut mocks = Vec::new();
    for (name, entry) in states {
        if !name.starts_with("mock:") {
            declared.push(name.clone());
        } else if is_measured_control_state(name, entry) {
            measured.push(name.clone());
        } else {
            mocks.push(name.clone());
        }
    }
    declared.sort_by(|left, right| {
        let rank = |name: &str| {
            if name == default_state {
                0u8
            } else if name == "default" {
                1u8
            } else {
                2u8
            }
        };
        rank(left).cmp(&rank(right)).then(left.cmp(right))
    });
    measured.sort();
    mocks.sort();
    declared.extend(measured);
    declared.extend(mocks);
    declared
}

#[cfg(test)]
mod tests {
    use super::deterministic_state_names_for_route;
    use dui_core::source_model::SourceModel;
    use serde_json::json;

    fn state_model() -> SourceModel {
        let location = json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
        serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name":"fixture","version":"1"},
            "files": [],
            "screens": [],
            "components": [
                {
                    "id":"src/app.tsx#Redirector",
                    "name":"Redirector",
                    "location":location,
                    "slots":[{
                        "id":"src/app.tsx#Redirector.mode",
                        "name":"mode",
                        "kind":"local",
                        "type":{"kind":"string"},
                        "origin":"syntax",
                        "location":location,
                    }],
                    "root":{
                        "kind":"element",
                        "id":"src/app.tsx#Redirector@0",
                        "tag":"main",
                        "children":[{
                            "kind":"instance",
                            "id":"src/app.tsx#Redirector@0.0",
                            "component":"src/app.tsx#Child",
                            "props":{},
                            "location":location,
                        }],
                        "location":location,
                    }
                },
                {
                    "id":"src/app.tsx#Child",
                    "name":"Child",
                    "location":location,
                    "slots":[{
                        "id":"src/app.tsx#Child.count",
                        "name":"count",
                        "kind":"local",
                        "type":{"kind":"number"},
                        "origin":"syntax",
                        "location":location,
                    }],
                    "root":{
                        "kind":"text",
                        "id":"src/app.tsx#Child@0",
                        "parts":[{"kind":"opaque","text":"child opaque"}],
                        "location":location,
                    }
                },
                {
                    "id":"src/other.tsx#Elsewhere",
                    "name":"Elsewhere",
                    "location":location,
                    "slots":[{
                        "id":"src/other.tsx#Elsewhere.mode",
                        "name":"mode",
                        "kind":"local",
                        "type":{"kind":"string"},
                        "origin":"syntax",
                        "location":location,
                    }],
                    "root":{
                        "kind":"placeholder",
                        "id":"src/other.tsx#Elsewhere@0",
                        "reason":"fixture",
                        "location":location,
                    }
                }
            ],
            "diagnostics": []
        }))
        .expect("state model")
    }

    #[test]
    fn deterministic_route_states_include_only_applicable_mocks_after_default() {
        let model = state_model();
        let inputs = json!({
            "defaultState":"default",
            "states":{
                "default":{},
                "mock:session":{"execution":{"storage":{"session":"mock"}}},
                "mock:parent-slot":{"slots":{"src/app.tsx#Redirector.mode":"x"}},
                "mock:child-slot":{"slots":{"src/app.tsx#Child.count":1}},
                "mock:child-expression":{"expressions":{"child opaque":"x"}},
                "mock:elsewhere":{"slots":{"src/other.tsx#Elsewhere.mode":"x"}},
                "declared":{"slots":{"src/app.tsx#Redirector.mode":"x"}}
            }
        });
        assert_eq!(
            deterministic_state_names_for_route(Some(&inputs), &model, "src/app.tsx#Redirector"),
            [
                "default",
                "mock:child-expression",
                "mock:child-slot",
                "mock:parent-slot",
                "mock:session",
            ]
        );
        assert_eq!(
            deterministic_state_names_for_route(None, &model, "src/app.tsx#Redirector"),
            ["default"]
        );
    }
}

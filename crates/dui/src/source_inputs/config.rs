//! Owns checking the `sourceInputs` a project declares.

use super::problem::invalid;
use serde_json::{Map, Value, json};

pub(super) fn object<'a>(
    value: &'a Value,
    context: &str,
) -> Result<&'a Map<String, Value>, (u8, Value)> {
    value
        .as_object()
        .ok_or_else(|| invalid(format!("{context} must be an object")))
}

fn reject_unknown(
    object: &Map<String, Value>,
    allowed: &[&str],
    context: &str,
) -> Result<(), (u8, Value)> {
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(invalid(format!("unknown field {context}.{key}")));
        }
    }
    Ok(())
}

fn normalized_environment(value: &Value, context: &str) -> Result<Value, (u8, Value)> {
    let environment = object(value, context)?;
    reject_unknown(
        environment,
        &[
            "language",
            "resources",
            "fontMinimums",
            "scrollbar",
            "safeArea",
        ],
        context,
    )?;
    if let Some(raw) = environment.get("safeArea") {
        dui_expand::safe_area_input(raw)
            .map_err(|problem| invalid(format!("{context}.safeArea {problem}")))?;
    }
    if let Some(language) = environment.get("language") {
        match language {
            Value::Null => {}
            Value::String(tag) if dui_expand::valid_bcp47_language_tag(tag) => {}
            _ => {
                return Err(invalid(format!(
                    "{context}.language must be a BCP 47 tag or null"
                )));
            }
        }
    }
    if let Some(raw_minimums) = environment.get("fontMinimums") {
        let minimums = object(raw_minimums, &format!("{context}.fontMinimums"))?;
        reject_unknown(
            minimums,
            &["hardPx", "logicalPx"],
            &format!("{context}.fontMinimums"),
        )?;
        for key in ["hardPx", "logicalPx"] {
            if !minimums
                .get(key)
                .and_then(Value::as_u64)
                .is_some_and(|value| u32::try_from(value).is_ok())
            {
                return Err(invalid(format!(
                    "{context}.fontMinimums.{key} must be a non-negative integer"
                )));
            }
        }
    }
    if let Some(raw_scrollbar) = environment.get("scrollbar") {
        let scrollbar = object(raw_scrollbar, &format!("{context}.scrollbar"))?;
        reject_unknown(
            scrollbar,
            &["type", "autoThickness", "thinThickness"],
            &format!("{context}.scrollbar"),
        )?;
        if !matches!(
            scrollbar.get("type").and_then(Value::as_str),
            Some("classic" | "overlay")
        ) {
            return Err(invalid(format!(
                "{context}.scrollbar.type must be classic or overlay"
            )));
        }
        for key in ["autoThickness", "thinThickness"] {
            if let Some(value) = scrollbar.get(key)
                && !value.as_f64().is_some_and(|number| number > 0.0)
            {
                return Err(invalid(format!(
                    "{context}.scrollbar.{key} must be a positive finite number"
                )));
            }
        }
    }
    if let Some(resources) = environment.get("resources") {
        let resources = object(resources, &format!("{context}.resources"))?;
        for (resource, availability) in resources {
            if resource.is_empty() {
                return Err(invalid(format!(
                    "{context}.resources has an empty resource key"
                )));
            }
            if !matches!(availability.as_str(), Some("loaded" | "failed" | "unknown")) {
                return Err(invalid(format!(
                    "{context}.resources.{resource} must be loaded, failed, or unknown"
                )));
            }
        }
    }
    Ok(value.clone())
}

pub(super) fn normalized(value: &Value) -> Result<Value, (u8, Value)> {
    let root = object(value, "sourceInputs")?;
    reject_unknown(root, &["defaultState", "states", "assets"], "sourceInputs")?;
    let states_value = root
        .get("states")
        .ok_or_else(|| invalid("states is required"))?;
    let states_object = object(states_value, "sourceInputs.states")?;
    if states_object.is_empty() {
        return Err(invalid("states must name at least one state"));
    }
    let default_state = match root.get("defaultState") {
        None => None,
        Some(value) => {
            let state = value
                .as_str()
                .filter(|state| !state.is_empty())
                .ok_or_else(|| invalid("defaultState must be a non-empty string"))?;
            if !states_object.contains_key(state) {
                return Err(invalid(format!("defaultState {state} has no state entry")));
            }
            Some(state.to_owned())
        }
    };
    let mut states = Map::new();
    for (state, raw) in states_object {
        if state.is_empty() {
            return Err(invalid("state names must be non-empty"));
        }
        let entry = object(raw, &format!("sourceInputs.states.{state}"))?;
        reject_unknown(
            entry,
            &[
                "slots",
                "expressions",
                "provenance",
                "environment",
                "execution",
            ],
            &format!("sourceInputs.states.{state}"),
        )?;
        if !entry.contains_key("slots")
            && !entry.contains_key("expressions")
            && !entry.contains_key("provenance")
            && !entry.contains_key("environment")
        {
            return Err(invalid(format!(
                "state {state} must define slots, expressions, environment, or execution"
            )));
        }
        let mut clean = Map::new();
        for field in ["slots", "expressions"] {
            if let Some(raw_values) = entry.get(field) {
                let values = object(raw_values, &format!("sourceInputs.states.{state}.{field}"))?;
                for key in values.keys() {
                    if key.is_empty() {
                        return Err(invalid(format!("state {state} has an empty {field} key")));
                    }
                }
                clean.insert(field.into(), raw_values.clone());
            }
        }
        if let Some(raw_environment) = entry.get("environment") {
            clean.insert(
                "environment".into(),
                normalized_environment(
                    raw_environment,
                    &format!("sourceInputs.states.{state}.environment"),
                )?,
            );
        }
        if let Some(raw_execution) = entry.get("execution") {
            let execution = object(
                raw_execution,
                &format!("sourceInputs.states.{state}.execution"),
            )?;
            reject_unknown(
                execution,
                &["storage", "sessionStorage", "cookies", "resources"],
                &format!("sourceInputs.states.{state}.execution"),
            )?;
            for field in ["storage", "sessionStorage", "cookies"] {
                if let Some(values) = execution.get(field) {
                    let values = object(
                        values,
                        &format!("sourceInputs.states.{state}.execution.{field}"),
                    )?;
                    for (key, value) in values {
                        if key.is_empty() || !value.is_string() {
                            return Err(invalid(format!(
                                "state {state} execution {field}.{key} must be a string"
                            )));
                        }
                    }
                }
            }
            if let Some(resources) = execution.get("resources") {
                let resources = object(
                    resources,
                    &format!("sourceInputs.states.{state}.execution.resources"),
                )?;
                for (resource, response) in resources {
                    if resource.is_empty() {
                        return Err(invalid(format!(
                            "state {state} execution resources has an empty key"
                        )));
                    }
                    if response
                        .as_str()
                        .is_some_and(|kind| matches!(kind, "failed" | "unknown"))
                    {
                        continue;
                    }
                    let response = object(
                        response,
                        &format!("sourceInputs.states.{state}.execution.resources.{resource}"),
                    )?;
                    if response.get("body").is_none() {
                        return Err(invalid(format!(
                            "state {state} execution resource {resource} must declare a body"
                        )));
                    }
                }
            }
            clean.insert("execution".into(), raw_execution.clone());
        }
        if let Some(raw_provenance) = entry.get("provenance") {
            let provenance = object(
                raw_provenance,
                &format!("sourceInputs.states.{state}.provenance"),
            )?;
            reject_unknown(
                provenance,
                &["slots", "expressions", "execution"],
                &format!("sourceInputs.states.{state}.provenance"),
            )?;
            if let Some(execution) = provenance.get("execution") {
                let execution = object(
                    execution,
                    &format!("sourceInputs.states.{state}.provenance.execution"),
                )?;
                for (field, raw_values) in execution {
                    if !matches!(
                        field.as_str(),
                        "storage" | "sessionStorage" | "cookies" | "resources"
                    ) {
                        return Err(invalid(format!(
                            "state {state} provenance.execution has unknown field {field}"
                        )));
                    }
                    let values = object(
                        raw_values,
                        &format!("sourceInputs.states.{state}.provenance.execution.{field}"),
                    )?;
                    for (key, value) in values {
                        if key.is_empty() || value.as_str().is_none_or(str::is_empty) {
                            return Err(invalid(format!(
                                "state {state} execution provenance {field}.{key} must be a non-empty string"
                            )));
                        }
                    }
                }
            }
            for field in ["slots", "expressions"] {
                if let Some(raw_values) = provenance.get(field) {
                    let values = object(
                        raw_values,
                        &format!("sourceInputs.states.{state}.provenance.{field}"),
                    )?;
                    for (key, value) in values {
                        if key.is_empty() {
                            return Err(invalid(format!(
                                "state {state} has an empty provenance {field} key"
                            )));
                        }
                        if value.as_str().is_none_or(str::is_empty) {
                            return Err(invalid(format!(
                                "state {state} provenance {field}.{key} must be a non-empty string"
                            )));
                        }
                    }
                }
            }
            clean.insert("provenance".into(), raw_provenance.clone());
        }
        states.insert(state.clone(), Value::Object(clean));
    }
    let mut clean = Map::new();
    if let Some(state) = default_state {
        clean.insert("defaultState".into(), json!(state));
    }
    clean.insert("states".into(), Value::Object(states));
    if let Some(assets) = root.get("assets") {
        let assets = object(assets, "sourceInputs.assets")?;
        for key in assets.keys() {
            if key.len() != 64
                || !key
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, 'a'..='f'))
            {
                return Err(invalid(format!(
                    "asset key {key} is not a lowercase sha256 digest"
                )));
            }
        }
        clean.insert("assets".into(), Value::Object(assets.clone()));
    }
    Ok(Value::Object(clean))
}

#[cfg(test)]
mod tests {
    use super::normalized;
    use serde_json::{Value, json};

    #[test]
    fn normalization_rejects_typos_and_bad_default_states() {
        assert!(normalized(&json!({"states":{"populated":{"slots":{"a":1}}}})).is_ok());
        assert!(normalized(&json!({"states":{"populated":{"slot":{"a":1}}}})).is_err());
        assert!(
            normalized(&json!({"defaultState":"missing","states":{"populated":{"slots":{"a":1}}}}))
                .is_err()
        );
    }

    #[test]
    fn normalization_validates_safe_area_environment_facts() {
        let state = |safe_area: Value| {
            normalized(&json!({"states":{"populated":{"environment":{"safeArea":safe_area}}}}))
        };
        assert!(state(json!({"top":47,"right":0,"bottom":34,"left":0})).is_ok());
        assert!(state(json!({"top":-1,"right":0,"bottom":0,"left":0})).is_err());
        assert!(state(json!({"top":1})).is_err());
    }

    #[test]
    fn normalization_validates_scrollbar_environment_facts() {
        let valid = |scrollbar: Value| {
            normalized(&json!({"states":{"populated":{"environment":{"scrollbar":scrollbar}}}}))
        };
        assert!(valid(json!({"type":"overlay"})).is_ok());
        assert!(valid(json!({"type":"classic","autoThickness":15,"thinThickness":11})).is_ok());
        assert!(valid(json!({"type":"hidden"})).is_err());
        assert!(valid(json!({"autoThickness":15})).is_err());
        assert!(valid(json!({"type":"classic","autoThickness":0})).is_err());
        assert!(valid(json!({"type":"classic","thinThickness":"11"})).is_err());
        assert!(valid(json!({"type":"classic","platformThickness":15})).is_err());
    }
}

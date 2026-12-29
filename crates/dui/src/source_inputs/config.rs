//! Owns checking the `sourceInputs` a project declares.

use super::{assets::valid_sha256, problem::invalid, written_answers::check_resource};
use serde_json::{Map, Value, json};

pub(super) type Checked<T> = Result<T, (u8, Value)>;

const EXECUTION_STORES: [&str; 3] = ["storage", "sessionStorage", "cookies"];

/// An object of the declaration and the path that names it in an error.
pub(super) struct Section<'a> {
    pub(super) path: String,
    pub(super) fields: &'a Map<String, Value>,
}

impl<'a> Section<'a> {
    pub(super) fn new(value: &'a Value, path: String) -> Checked<Self> {
        match value.as_object() {
            Some(fields) => Ok(Self { path, fields }),
            None => Err(invalid(format!("{path} must be an object"))),
        }
    }

    pub(super) fn child(&self, key: &str) -> Checked<Option<Self>> {
        self.fields
            .get(key)
            .map(|value| Self::new(value, format!("{}.{key}", self.path)))
            .transpose()
    }

    pub(super) fn allow_only(&self, allowed: &[&str]) -> Checked<()> {
        for key in self.fields.keys() {
            if !allowed.contains(&key.as_str()) {
                return Err(invalid(format!("unknown field {}.{key}", self.path)));
            }
        }
        Ok(())
    }

    pub(super) fn text(&self, key: &str) -> Option<&'a str> {
        self.fields.get(key).and_then(Value::as_str)
    }
}

pub(super) fn normalized(value: &Value) -> Checked<Value> {
    let root = Section::new(value, "sourceInputs".into())?;
    root.allow_only(&["defaultState", "states", "assets"])?;
    let states = root
        .child("states")?
        .ok_or_else(|| invalid("states is required"))?;
    if states.fields.is_empty() {
        return Err(invalid("states must name at least one state"));
    }
    let default_state = declared_default(&root, &states)?;
    let mut clean_states = Map::new();
    for (state, raw) in states.fields {
        if state.is_empty() {
            return Err(invalid("state names must be non-empty"));
        }
        let entry = Section::new(raw, format!("{}.{state}", states.path))?;
        clean_states.insert(state.clone(), normalized_state(state, &entry)?);
    }
    let mut clean = Map::new();
    if let Some(state) = default_state {
        clean.insert("defaultState".into(), json!(state));
    }
    clean.insert("states".into(), Value::Object(clean_states));
    if let Some(assets) = root.child("assets")? {
        if let Some(key) = assets.fields.keys().find(|key| !valid_sha256(key)) {
            return Err(invalid(format!(
                "asset key {key} is not a lowercase sha256 digest"
            )));
        }
        clean.insert("assets".into(), Value::Object(assets.fields.clone()));
    }
    Ok(Value::Object(clean))
}

/// Checks the answers in the states of an inputs file by the rules of `dui.json`. A state that dui
/// generated itself is not checked again.
pub(crate) fn check_given_answers(inputs: &Value) -> Checked<()> {
    let root = Section::new(inputs, "inputs".into())?;
    let Some(states) = root.child("states")? else {
        return Ok(());
    };
    for (name, raw) in states.fields {
        let state = Section::new(raw, format!("{}.{name}", states.path))?;
        if let Some(execution) = state.child("execution")? {
            check_replay_inputs(&execution)?;
        }
        if state.fields.get("generated") == Some(&Value::Bool(true)) {
            continue;
        }
        if let Some(execution) = state.child("execution")? {
            check_answers(name, &execution)?;
        }
    }
    Ok(())
}

fn declared_default<'a>(root: &Section<'a>, states: &Section<'_>) -> Checked<Option<&'a str>> {
    let Some(value) = root.fields.get("defaultState") else {
        return Ok(None);
    };
    let state = value
        .as_str()
        .filter(|state| !state.is_empty())
        .ok_or_else(|| invalid("defaultState must be a non-empty string"))?;
    if !states.fields.contains_key(state) {
        return Err(invalid(format!("defaultState {state} has no state entry")));
    }
    Ok(Some(state))
}

fn normalized_state(state: &str, entry: &Section<'_>) -> Checked<Value> {
    entry.allow_only(&[
        "slots",
        "expressions",
        "provenance",
        "environment",
        "execution",
        "textSelection",
    ])?;
    if ![
        "slots",
        "expressions",
        "provenance",
        "environment",
        "textSelection",
        "execution",
    ]
    .iter()
    .any(|field| entry.fields.contains_key(*field))
    {
        return Err(invalid(format!(
            "state {state} must define slots, expressions, environment, textSelection, or execution"
        )));
    }
    for field in ["slots", "expressions"] {
        if let Some(values) = entry.child(field)?
            && values.fields.contains_key("")
        {
            return Err(invalid(format!("state {state} has an empty {field} key")));
        }
    }
    if let Some(environment) = entry.child("environment")? {
        check_environment(&environment)?;
    }
    if let Some(execution) = entry.child("execution")? {
        check_execution(state, &execution)?;
    }
    if let Some(provenance) = entry.child("provenance")? {
        check_provenance(state, &provenance)?;
    }
    let ordered = [
        "slots",
        "expressions",
        "environment",
        "execution",
        "textSelection",
        "provenance",
    ];
    Ok(ordered
        .iter()
        .filter_map(|field| Some(((*field).to_owned(), entry.fields.get(*field)?.clone())))
        .collect::<Map<_, _>>()
        .into())
}

fn check_environment(environment: &Section<'_>) -> Checked<()> {
    environment.allow_only(&[
        "language",
        "resources",
        "fontMinimums",
        "scrollbar",
        "safeArea",
    ])?;
    let path = &environment.path;
    if let Some(raw) = environment.fields.get("safeArea") {
        dui_expand::safe_area_input(raw)
            .map_err(|problem| invalid(format!("{path}.safeArea {problem}")))?;
    }
    match environment.fields.get("language") {
        None | Some(Value::Null) => {}
        Some(Value::String(tag)) if dui_expand::valid_bcp47_language_tag(tag) => {}
        Some(_) => {
            return Err(invalid(format!(
                "{path}.language must be a BCP 47 tag or null"
            )));
        }
    }
    if let Some(minimums) = environment.child("fontMinimums")? {
        check_font_minimums(&minimums)?;
    }
    if let Some(scrollbar) = environment.child("scrollbar")? {
        check_scrollbar(&scrollbar)?;
    }
    if let Some(resources) = environment.child("resources")? {
        for (resource, availability) in resources.fields {
            if resource.is_empty() {
                return Err(invalid(format!(
                    "{} has an empty resource key",
                    resources.path
                )));
            }
            if !matches!(availability.as_str(), Some("loaded" | "failed" | "unknown")) {
                return Err(invalid(format!(
                    "{}.{resource} must be loaded, failed, or unknown",
                    resources.path
                )));
            }
        }
    }
    Ok(())
}

fn check_font_minimums(minimums: &Section<'_>) -> Checked<()> {
    let keys = ["hardPx", "logicalPx"];
    minimums.allow_only(&keys)?;
    for key in keys {
        let pixels = minimums.fields.get(key).and_then(Value::as_u64);
        if !pixels.is_some_and(|pixels| u32::try_from(pixels).is_ok()) {
            return Err(invalid(format!(
                "{}.{key} must be a non-negative integer",
                minimums.path
            )));
        }
    }
    Ok(())
}

fn check_scrollbar(scrollbar: &Section<'_>) -> Checked<()> {
    scrollbar.allow_only(&["type", "autoThickness", "thinThickness"])?;
    if !matches!(scrollbar.text("type"), Some("classic" | "overlay")) {
        return Err(invalid(format!(
            "{}.type must be classic or overlay",
            scrollbar.path
        )));
    }
    for key in ["autoThickness", "thinThickness"] {
        if let Some(value) = scrollbar.fields.get(key)
            && !value.as_f64().is_some_and(|number| number > 0.0)
        {
            return Err(invalid(format!(
                "{}.{key} must be a positive finite number",
                scrollbar.path
            )));
        }
    }
    Ok(())
}

fn check_replay_inputs(execution: &Section<'_>) -> Checked<()> {
    super::variants::parse(execution.fields.get("variants")).map_err(invalid)?;
    if let Some(raw) = execution.fields.get("schedule") {
        super::schedule::prepare(raw).map_err(invalid)?;
    }
    if let Some(raw) = execution.fields.get("replay") {
        dui_core::action_replay::ReplayPlan::parse(raw)
            .map_err(|reason| invalid(format!("{}.replay: {reason}", execution.path)))?;
    }
    Ok(())
}

fn check_execution(state: &str, execution: &Section<'_>) -> Checked<()> {
    check_replay_inputs(execution)?;
    execution.allow_only(&[
        "storage",
        "sessionStorage",
        "cookies",
        "resources",
        "requests",
        "replay",
        "variants",
        "schedule",
    ])?;
    if execution.fields.contains_key("requests")
        && !matches!(execution.text("requests"), Some("waiting" | "failed"))
    {
        return Err(invalid(format!(
            "state {state} execution requests must be waiting or failed"
        )));
    }
    for field in EXECUTION_STORES {
        for (key, value) in execution.child(field)?.iter().flat_map(|s| s.fields) {
            if key.is_empty() || !value.is_string() {
                return Err(invalid(format!(
                    "state {state} execution {field}.{key} must be a string"
                )));
            }
        }
    }
    check_answers(state, execution)
}

/// Checks the answers that a state writes down for the requests of its screen.
fn check_answers(state: &str, execution: &Section<'_>) -> Checked<()> {
    let Some(resources) = execution.child("resources")? else {
        return Ok(());
    };
    for (resource, response) in resources.fields {
        if resource.is_empty() {
            return Err(invalid(format!(
                "state {state} execution resources has an empty key"
            )));
        }
        check_resource(&format!("{}.{resource}", resources.path), response)?;
    }
    Ok(())
}

fn check_provenance(state: &str, provenance: &Section<'_>) -> Checked<()> {
    provenance.allow_only(&["slots", "expressions", "execution"])?;
    if let Some(execution) = provenance.child("execution")? {
        for field in execution.fields.keys() {
            if field != "resources" && !EXECUTION_STORES.contains(&field.as_str()) {
                return Err(invalid(format!(
                    "state {state} provenance.execution has unknown field {field}"
                )));
            }
            for (key, value) in execution.child(field)?.iter().flat_map(|s| s.fields) {
                if key.is_empty() || value.as_str().is_none_or(str::is_empty) {
                    return Err(invalid(format!(
                        "state {state} execution provenance {field}.{key} must be a non-empty string"
                    )));
                }
            }
        }
    }
    for field in ["slots", "expressions"] {
        for (key, value) in provenance.child(field)?.iter().flat_map(|s| s.fields) {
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
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{check_given_answers, normalized};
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
    fn a_state_can_supply_an_execution_alone() {
        let state = |execution: Value| json!({"states":{"in":{"execution":execution}}});
        assert!(normalized(&state(json!({"storage":{"token":"t"}}))).is_ok());
        assert!(normalized(&state(json!({"storage":{"token":1}}))).is_err());
    }

    #[test]
    fn the_answers_of_an_inputs_file_are_checked_like_those_of_the_project() {
        let inputs = |answer: Value, generated: bool| {
            json!({"states":{"in":{
            "generated":generated,"execution":{"resources":{"/items":answer}}}}})
        };
        let wrong = json!({"body":[],"stauts":500});
        assert!(check_given_answers(&inputs(json!({"body":[],"status":500}), false)).is_ok());
        assert!(check_given_answers(&inputs(wrong.clone(), false)).is_err());
        assert!(check_given_answers(&inputs(wrong, true)).is_ok());
        assert!(check_given_answers(&json!({"values":{}})).is_ok());
    }

    #[test]
    fn normalization_keeps_a_selected_text_state() {
        let selection = json!({"start":{"node":"t","offset":0},"end":{"node":"t","offset":2}});
        let clean = normalized(&json!({"states":{"picked":{"textSelection":selection}}}))
            .expect("a selection alone is a state");
        assert_eq!(clean["states"]["picked"]["textSelection"], selection);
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

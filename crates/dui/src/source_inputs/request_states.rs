//! Owns the generated states of a screen that asks a backend for something.
//!
//! They belong to another state, whose storage and environment they keep: `signed-in@loading` is
//! the screen of `signed-in` while its requests wait, `@error` the one when they fail, and `@empty`
//! the one when the written answers list nothing. A screen offers them only after a run of it made
//! such a request, so an archive does not list them. They are added to the inputs by name.

use super::empty_answers::emptied;
use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Variant {
    Loading,
    Error,
    Empty,
}

impl Variant {
    const ALL: [Self; 3] = [Self::Loading, Self::Error, Self::Empty];

    fn suffix(self) -> &'static str {
        match self {
            Self::Loading => "@loading",
            Self::Error => "@error",
            Self::Empty => "@empty",
        }
    }

    /// Changes what a state supplies for the execution. False when the variant shows nothing else.
    fn apply(self, execution: &mut Map<String, Value>) -> bool {
        match self {
            Self::Loading => execution.insert("requests".into(), json!("waiting")),
            Self::Error => execution.insert("requests".into(), json!("failed")),
            Self::Empty => return empty_resources(execution),
        };
        true
    }
}

fn empty_resources(execution: &mut Map<String, Value>) -> bool {
    let resources = execution
        .get_mut("resources")
        .and_then(Value::as_object_mut);
    let mut changed = false;
    for entry in resources.into_iter().flat_map(Map::values_mut) {
        if let Some(empty) = emptied(entry) {
            *entry = empty;
            changed = true;
        }
    }
    changed
}

/// The state that `name` belongs to and how it differs, for the name of a generated state.
fn parsed(name: &str) -> Option<(&str, Variant)> {
    Variant::ALL
        .into_iter()
        .find_map(|variant| Some((name.strip_suffix(variant.suffix())?, variant)))
        .filter(|(base, _)| !base.is_empty())
}

/// Whether `name` is a generated state of the requests. It says nothing about who is signed in.
pub(crate) fn is_request_state(name: &str) -> bool {
    parsed(name).is_some()
}

/// The generated states beside `state`, which can be one of them itself. `lists` says that a
/// written answer the screen read has a list with items.
pub(crate) fn request_state_names(state: &str, lists: bool) -> Vec<String> {
    let (base, own) = parsed(state).map_or((state, None), |(base, own)| (base, Some(own)));
    Variant::ALL
        .into_iter()
        .filter(|variant| *variant != Variant::Empty || lists || own == Some(Variant::Empty))
        .map(|variant| format!("{base}{}", variant.suffix()))
        .collect()
}

/// The inputs with the generated state that `state` names. A state of the project keeps its name.
pub(crate) fn with_request_state(inputs: Option<Value>, state: Option<&str>) -> Option<Value> {
    let Some((name, (base, variant))) = state.and_then(|name| Some((name, parsed(name)?))) else {
        return inputs;
    };
    let mut inputs =
        inputs.unwrap_or_else(|| json!({"defaultState":"default","states":{"default":{}}}));
    if let Some(entry) = generated_state(&inputs, base, variant)
        && let Some(states) = inputs.get_mut("states").and_then(Value::as_object_mut)
        && !states.contains_key(name)
    {
        states.insert(name.to_owned(), entry);
    }
    Some(inputs)
}

fn generated_state(inputs: &Value, base: &str, variant: Variant) -> Option<Value> {
    let mut entry = crate::browserless_expand::layered_values(inputs, base)?;
    let mut execution = match entry.remove("execution") {
        Some(Value::Object(execution)) => execution,
        _ => Map::new(),
    };
    if !variant.apply(&mut execution) {
        return None;
    }
    entry.insert("execution".into(), Value::Object(execution));
    entry.insert("generated".into(), json!(true));
    Some(Value::Object(entry))
}

#[cfg(test)]
mod tests {
    use super::{request_state_names, with_request_state};
    use serde_json::json;

    #[test]
    fn a_generated_state_keeps_the_storage_of_the_state_it_belongs_to() {
        let inputs = json!({"defaultState":"guest","states":{
            "default":{"execution":{"storage":{"theme":"dark"}}},
            "guest":{"slots":{"a":1}},
            "signed-in":{"execution":{"storage":{"token":"t"},"resources":{"/me":{"body":[1]}}}}
        }});
        let states = |name| {
            with_request_state(Some(inputs.clone()), Some(name)).expect("inputs")["states"].clone()
        };
        assert_eq!(
            states("signed-in@loading")["signed-in@loading"]["execution"],
            json!({"storage":{"token":"t"},"resources":{"/me":{"body":[1]}},"requests":"waiting"})
        );
        assert_eq!(
            states("signed-in@empty")["signed-in@empty"]["execution"],
            json!({"storage":{"token":"t"},"resources":{"/me":{"body":[]}}})
        );
        // The name `default` stands for the default state of the project.
        assert_eq!(
            states("default@error")["default@error"],
            json!({"slots":{"a":1},"generated":true,
                "execution":{"storage":{"theme":"dark"},"requests":"failed"}})
        );
    }

    #[test]
    fn other_names_add_nothing() {
        let inputs = json!({"states":{"default":{},"a@loading":{"slots":{"b":2}}}});
        for name in [
            None,
            Some("default"),
            Some("missing@loading"),
            Some("a@loading"),
            Some("a@b"),
        ] {
            assert_eq!(
                with_request_state(Some(inputs.clone()), name),
                Some(inputs.clone()),
                "{name:?}"
            );
        }
        assert_eq!(with_request_state(None, None), None);
        let added = with_request_state(None, Some("default@error")).expect("inputs");
        assert_eq!(
            added["states"]["default@error"]["execution"]["requests"],
            "failed"
        );
    }

    #[test]
    fn a_generated_state_names_its_neighbours() {
        let expected = ["signed-in@loading", "signed-in@error", "signed-in@empty"];
        assert_eq!(request_state_names("signed-in", true), expected);
        assert_eq!(request_state_names("signed-in@error", true), expected);
        assert_eq!(request_state_names("signed-in@empty", false), expected);
        assert_eq!(request_state_names("signed-in", false), expected[..2]);
    }
}

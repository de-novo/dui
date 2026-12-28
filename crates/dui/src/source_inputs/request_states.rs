//! Owns the generated states of a screen that asks a backend for something.
//!
//! They belong to another state, whose storage and environment they keep: `signed-in@loading` is
//! the screen of `signed-in` while its requests wait, `@error` the one when they fail, and `@empty`
//! the one when the written answers list nothing. A screen offers them only after a run of it made
//! such a request, so an archive does not list them. They are added to the inputs by name.

use dui_core::page_requests::with_empty_lists;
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
        if let Some(empty) = with_empty_lists(entry) {
            *entry = empty;
            changed = true;
        }
    }
    changed
}

/// Ends the name of the state that shows a screen behind a login with sample values. What it stores
/// is found by the execution; its entry only asks for it.
const SAMPLE_SESSION: &str = "@session";
/// Asks the execution for a sample session, in what a state supplies for it.
pub(crate) const ASKS_FOR_SAMPLE: &str = "sampleSession";

/// The parts of the name of a generated state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GeneratedName<'a> {
    /// The state of the project that it belongs to.
    base: &'a str,
    has_session: bool,
    variant: Option<Variant>,
}

impl<'a> GeneratedName<'a> {
    fn of(name: &'a str) -> Option<Self> {
        let (rest, variant) = without_variant(name);
        let base = rest.strip_suffix(SAMPLE_SESSION);
        let generated = Self {
            base: base.unwrap_or(rest),
            has_session: base.is_some(),
            variant,
        };
        let is_generated = generated.has_session || variant.is_some();
        (is_generated && !generated.base.is_empty()).then_some(generated)
    }
}

fn without_variant(name: &str) -> (&str, Option<Variant>) {
    Variant::ALL
        .into_iter()
        .find_map(|variant| Some((name.strip_suffix(variant.suffix())?, Some(variant))))
        .unwrap_or((name, None))
}

/// Whether `name` is a generated state of the requests. It says nothing about who is signed in.
pub(crate) fn is_request_state(name: &str) -> bool {
    GeneratedName::of(name).is_some_and(|name| name.variant.is_some())
}

/// Whether `name` is the generated state of a screen whose requests wait.
pub(crate) fn is_loading_state(name: &str) -> bool {
    GeneratedName::of(name).is_some_and(|name| name.variant == Some(Variant::Loading))
}

/// The generated states beside `state`, which can be one of them itself. `lists` says that a
/// written answer the screen read has a list with items.
pub(crate) fn request_state_names(state: &str, lists: bool) -> Vec<String> {
    let (base, own) = without_variant(state);
    Variant::ALL
        .into_iter()
        .filter(|variant| *variant != Variant::Empty || lists || own == Some(Variant::Empty))
        .map(|variant| format!("{base}{}", variant.suffix()))
        .collect()
}

/// The state that shows the screen of `state` with a sample session.
pub(crate) fn sample_session_name(state: &str) -> String {
    let base = GeneratedName::of(state).map_or(state, |name| name.base);
    format!("{base}{SAMPLE_SESSION}")
}

/// The inputs with the generated state that `state` names. A state of the project keeps its name.
pub(crate) fn with_generated_state(inputs: Option<Value>, state: Option<&str>) -> Option<Value> {
    let Some((name, generated)) = state.and_then(|name| Some((name, GeneratedName::of(name)?)))
    else {
        return inputs;
    };
    let mut inputs =
        inputs.unwrap_or_else(|| json!({"defaultState":"default","states":{"default":{}}}));
    if let Some(entry) = generated_state(&inputs, generated)
        && let Some(states) = inputs.get_mut("states").and_then(Value::as_object_mut)
        && !states.contains_key(name)
    {
        states.insert(name.to_owned(), entry);
    }
    Some(inputs)
}

fn generated_state(inputs: &Value, name: GeneratedName<'_>) -> Option<Value> {
    let mut entry = crate::browserless_expand::layered_values(inputs, name.base)?;
    let mut execution = match entry.remove("execution") {
        Some(Value::Object(execution)) => execution,
        _ => Map::new(),
    };
    if name.has_session {
        execution.insert(ASKS_FOR_SAMPLE.into(), json!(true));
    }
    if let Some(variant) = name.variant
        && !variant.apply(&mut execution)
    {
        return None;
    }
    entry.insert("execution".into(), Value::Object(execution));
    entry.insert("generated".into(), json!(true));
    Some(Value::Object(entry))
}

#[cfg(test)]
mod tests {
    use super::{request_state_names, sample_session_name, with_generated_state};
    use serde_json::json;

    #[test]
    fn a_generated_state_keeps_the_storage_of_the_state_it_belongs_to() {
        let inputs = json!({"defaultState":"guest","states":{
            "default":{"execution":{"storage":{"theme":"dark"}}},
            "guest":{"slots":{"a":1}},
            "signed-in":{"execution":{"storage":{"token":"t"},"resources":{"/me":{"body":[1]}}}}
        }});
        let states = |name| {
            with_generated_state(Some(inputs.clone()), Some(name)).expect("inputs")["states"]
                .clone()
        };
        assert_eq!(
            states("signed-in@loading")["signed-in@loading"]["execution"],
            json!({"storage":{"token":"t"},"resources":{"/me":{"body":[1]}},"requests":"waiting"})
        );
        assert_eq!(
            states("signed-in@empty")["signed-in@empty"]["execution"],
            json!({"storage":{"token":"t"},"resources":{"/me":{
                "body":[],"provenance":"mock: empty lists generated by dui from the selected state"
            }}})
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
                with_generated_state(Some(inputs.clone()), name),
                Some(inputs.clone()),
                "{name:?}"
            );
        }
        assert_eq!(with_generated_state(None, None), None);
        let added = with_generated_state(None, Some("default@error")).expect("inputs");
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
    #[test]
    fn a_sample_session_is_asked_for_beside_the_requests_of_its_state() {
        let inputs = json!({"defaultState":"default","states":{"default":{}}});
        let execution = |name: &str| {
            with_generated_state(Some(inputs.clone()), Some(name)).expect("inputs")["states"][name]
                ["execution"]
                .clone()
        };
        assert_eq!(execution("default@session"), json!({"sampleSession":true}));
        assert_eq!(
            execution("default@session@error"),
            json!({"sampleSession":true,"requests":"failed"})
        );
        assert_eq!(sample_session_name("guest"), "guest@session");
        assert_eq!(sample_session_name("guest@session@error"), "guest@session");
        assert_eq!(
            request_state_names("guest@session", false),
            ["guest@session@loading", "guest@session@error"]
        );
    }
}

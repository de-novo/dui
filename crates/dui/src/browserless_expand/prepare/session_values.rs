//! Owns the stored values that dui gives a run so that a screen behind a login opens, and what the
//! evidence of that run says about them.

use super::super::session_material::observed_present_keys;
use crate::session_state::SampleKey;
use serde_json::{Map, Value, json};

/// The stores that a session is kept in, as a state names them.
const STORES: [&str; 3] = ["storage", "sessionStorage", "cookies"];

/// One value in a store of the browser.
pub(super) struct SessionValue {
    store: &'static str,
    key: String,
    value: String,
    source: &'static str,
    provenance: String,
}

impl SessionValue {
    pub(super) fn sample(key: &SampleKey, text: &str) -> Self {
        Self {
            store: key.store,
            key: key.key.clone(),
            value: text.to_owned(),
            source: "sample",
            provenance: format!(
                "mock: sample session, made by dui, for the key read at {}",
                key.read_at
            ),
        }
    }

    fn name(&self) -> String {
        format!("{}.{}", self.store, self.key)
    }
}

/// What the application `stored` when its own form on `page` was submitted.
pub(super) fn values_of(stored: &Map<String, Value>, page: &str) -> Vec<SessionValue> {
    let entries = STORES.iter().flat_map(|store| {
        let values = stored.get(*store).and_then(Value::as_object);
        values
            .into_iter()
            .flatten()
            .map(move |entry| (*store, entry))
    });
    entries
        .filter_map(|(store, (key, value))| {
            Some(SessionValue {
                store,
                key: key.clone(),
                value: value.as_str()?.to_owned(),
                source: "own-form",
                provenance: format!("mock: signed in by the app's own form at {page}"),
            })
        })
        .collect()
}

/// The values as the environment of an execution.
pub(super) fn material_of(values: &[SessionValue]) -> Map<String, Value> {
    let mut stores = Map::new();
    for value in values {
        insert(&mut stores, value, json!(value.value));
    }
    stores
}

fn insert(stores: &mut Map<String, Value>, at: &SessionValue, value: Value) {
    let store = stores.entry(at.store).or_insert_with(|| json!({}));
    if let Some(store) = store.as_object_mut() {
        store.insert(at.key.clone(), value);
    }
}

/// The values that the run with `output` asked for. A page reads its cookies as one text.
pub(super) fn read_values<'a>(
    values: &'a [SessionValue],
    output: &Value,
) -> impl Iterator<Item = &'a SessionValue> {
    let present = observed_present_keys(output);
    values.iter().filter(move |value| {
        present.iter().any(|(store, key)| {
            *store == value.store && key.as_ref().is_none_or(|key| *key == value.key)
        })
    })
}

/// The state that has the session, and where the application goes without it.
pub(super) struct Origin<'a> {
    pub(super) state: &'a str,
    pub(super) settled_url: &'a Value,
    pub(super) settled: Option<String>,
    /// Whether that is another route than the requested one.
    pub(super) redirected: bool,
}

/// What the run with `output` says about its values, beside the session that the source itself
/// states.
pub(super) fn session_evidence(
    origin: &Origin<'_>,
    values: &[SessionValue],
    output: &Value,
    stated: Option<&Value>,
) -> Value {
    let mut evidence = json!({
        "state": origin.state,
        "source": values.first().map(|value| value.source),
        "gate": "behavioral: the screen opens once the application finds something under the keys",
        "redirectRecovery": origin.redirected,
        "keys": {"storage": [], "sessionStorage": [], "cookies": [], "resources": []},
        "keySources": {},
        "provenance": {},
        "mockValues": [],
        "unresolvedRequests": [],
        "runtimeObservedKeys": [],
        "runtimeSeedingRounds": 0,
        "defaultSettledUrl": origin.settled_url,
        "defaultSettledRoute": origin.settled,
    });
    for (name, value) in stated.and_then(Value::as_object).into_iter().flatten() {
        if matches!(
            name.as_str(),
            "keys" | "keySources" | "provenance" | "mockValues"
        ) {
            evidence[name] = value.clone();
        }
    }
    // The keys are what a later run of the screen has to read again.
    for value in read_values(values, output) {
        if let Some(names) = evidence["keys"][value.store].as_array_mut() {
            names.push(json!(value.key));
        }
    }
    for value in values {
        evidence["keySources"][value.name()] = json!(value.source);
        if let Some(all) = evidence["provenance"].as_object_mut() {
            insert(all, value, json!(value.provenance));
        }
        if let Some(all) = evidence["mockValues"].as_array_mut() {
            all.push(json!({
                "expression": format!("execution.{}", value.name()),
                "value": value.value,
                "provenance": value.provenance,
            }));
        }
    }
    evidence
}

#[cfg(test)]
mod tests {
    use super::{Origin, material_of, session_evidence, values_of};
    use serde_json::json;

    #[test]
    fn everything_that_the_form_stored_is_named_and_only_what_is_read_counts_as_a_key() {
        let stored = json!({"storage":{"account":"ada","last":"now"},"cookies":{"seen":"yes"}});
        let values = values_of(stored.as_object().expect("stores"), "/login");
        assert_eq!(json!(material_of(&values)), stored);
        let output = json!({"storageReads":[
            {"area":"localStorage","key":"account","present":true},
            {"area":"localStorage","key":"last","present":false},
        ]});
        let settled_url = json!("https://dui.local/login");
        let origin = Origin {
            state: "default@session",
            settled_url: &settled_url,
            settled: Some("/login".into()),
            redirected: true,
        };
        let evidence = session_evidence(&origin, &values, &output, None);
        assert_eq!(evidence["source"], "own-form");
        assert_eq!(evidence["keys"]["storage"], json!(["account"]));
        assert_eq!(evidence["keys"]["cookies"], json!([]));
        assert_eq!(evidence["mockValues"].as_array().map(Vec::len), Some(3));
        assert_eq!(
            evidence["mockValues"][0]["provenance"],
            "mock: signed in by the app's own form at /login"
        );
    }
}

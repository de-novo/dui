//! Reads `source-inputs.json`: the named states of a run and the ones its budget left out.

use serde_json::Value;
use std::collections::BTreeMap;

/// One reviewer-supplied or mock state entry from `source-inputs.json`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SourceInputState {
    pub slots: BTreeMap<String, Value>,
    pub expressions: BTreeMap<String, Value>,
    pub slot_provenance: BTreeMap<String, String>,
    pub expression_provenance: BTreeMap<String, String>,
}

/// One omitted generated state variant recorded in `source-inputs.json` diagnostics.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OmittedVariant {
    pub state: String,
    pub slot: String,
    pub component: String,
    pub category: String,
    pub reason: String,
}

/// Truncation diagnostics from `source-inputs.json` when the generated state budget was exceeded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceInputTruncation {
    pub message: String,
    pub kept_count: usize,
    pub omitted_count: usize,
    pub omitted_unlisted_count: usize,
    pub omitted: Vec<OmittedVariant>,
}

/// Decoded `source-inputs.json` archive file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SourceInputs {
    pub default_state: Option<String>,
    pub states: BTreeMap<String, SourceInputState>,
    pub truncation: Option<SourceInputTruncation>,
}

impl SourceInputs {
    pub fn parse(text: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        Self::from_value(&value)
    }

    pub fn from_value(raw: &Value) -> Result<Self, String> {
        let raw_states = raw
            .get("states")
            .and_then(Value::as_object)
            .ok_or("Invalid source-inputs: missing states object")?;
        let mut states = BTreeMap::new();
        for (name, entry) in raw_states {
            let Some(obj) = entry.as_object() else {
                return Err(format!("Invalid source-inputs state '{name}'"));
            };
            let mut state = SourceInputState::default();
            if let Some(slots) = obj.get("slots").and_then(Value::as_object) {
                for (k, v) in slots {
                    state.slots.insert(k.clone(), v.clone());
                }
            }
            if let Some(exprs) = obj.get("expressions").and_then(Value::as_object) {
                for (k, v) in exprs {
                    state.expressions.insert(k.clone(), v.clone());
                }
            }
            if let Some(prov) = obj.get("provenance").and_then(Value::as_object) {
                if let Some(slots) = prov.get("slots").and_then(Value::as_object) {
                    for (k, v) in slots {
                        if let Some(s) = v.as_str() {
                            state.slot_provenance.insert(k.clone(), s.to_owned());
                        }
                    }
                }
                if let Some(exprs) = prov.get("expressions").and_then(Value::as_object) {
                    for (k, v) in exprs {
                        if let Some(s) = v.as_str() {
                            state.expression_provenance.insert(k.clone(), s.to_owned());
                        }
                    }
                }
            }
            states.insert(name.clone(), state);
        }
        let default_state = raw
            .get("defaultState")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let Some(default) = &default_state
            && !states.contains_key(default)
        {
            return Err(format!("Invalid defaultState '{default}'"));
        }
        let truncation = raw
            .get("diagnostics")
            .and_then(Value::as_object)
            .filter(|diag| diag.get("truncated").and_then(Value::as_bool) == Some(true))
            .and_then(|diag| {
                let omitted = diag
                    .get("omitted")
                    .and_then(Value::as_array)
                    .map(|entries| {
                        entries
                            .iter()
                            .filter_map(|entry| {
                                let obj = entry.as_object()?;
                                Some(OmittedVariant {
                                    state: obj.get("state")?.as_str()?.to_owned(),
                                    slot: obj
                                        .get("slot")
                                        .and_then(Value::as_str)
                                        .unwrap_or_default()
                                        .to_owned(),
                                    component: obj
                                        .get("component")
                                        .and_then(Value::as_str)
                                        .unwrap_or_default()
                                        .to_owned(),
                                    category: obj
                                        .get("category")
                                        .and_then(Value::as_str)
                                        .unwrap_or_default()
                                        .to_owned(),
                                    reason: obj
                                        .get("reason")
                                        .and_then(Value::as_str)
                                        .unwrap_or_default()
                                        .to_owned(),
                                })
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let counts = diag.get("counts").and_then(Value::as_object);
                let omitted_count = counts
                    .and_then(|c| c.get("generatedOmitted"))
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(omitted.len());
                let kept_count = counts
                    .and_then(|c| c.get("generatedKept"))
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(0);
                let omitted_unlisted_count = diag
                    .get("omittedUnlistedCount")
                    .and_then(Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(0);
                if omitted_count == 0 && omitted.is_empty() {
                    return None;
                }
                let message = diag
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("Generated state budget truncated")
                    .to_owned();
                Some(SourceInputTruncation {
                    message,
                    kept_count,
                    omitted_count,
                    omitted_unlisted_count,
                    omitted,
                })
            });
        Ok(Self {
            default_state,
            states,
            truncation,
        })
    }

    pub(super) fn resolve_slots(&self, state_name: &str) -> BTreeMap<String, Value> {
        let Some(selected) = self.states.get(state_name) else {
            return BTreeMap::new();
        };
        let is_mock = state_name.starts_with("mock:");
        let mut out = BTreeMap::new();
        if (self.default_state.as_deref() == Some(state_name) || is_mock)
            && let Some(base) = self.states.get("default")
        {
            for (k, v) in &base.slots {
                out.insert(k.clone(), v.clone());
            }
        }
        if is_mock
            && let Some(default_name) = self.default_state.as_deref()
            && default_name != "default"
            && let Some(declared_default) = self.states.get(default_name)
        {
            for (k, v) in &declared_default.slots {
                out.insert(k.clone(), v.clone());
            }
        }
        for (k, v) in &selected.slots {
            out.insert(k.clone(), v.clone());
        }
        out
    }
}

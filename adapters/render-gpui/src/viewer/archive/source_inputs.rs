//! Reads `source-inputs.json`: the named states of a run and the ones its budget left out.

use serde_json::Value;
use std::collections::BTreeMap;

/// One reviewer-supplied or mock state entry from `source-inputs.json`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SourceInputState {
    /// The service reads the values from the original archive.
    pub(super) has_execution: bool,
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
            if !entry.is_object() {
                return Err(format!("Invalid source-inputs state '{name}'"));
            }
            states.insert(name.clone(), SourceInputState::from_value(entry));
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
        Ok(Self {
            default_state,
            states,
            truncation: raw
                .get("diagnostics")
                .and_then(SourceInputTruncation::from_diagnostics),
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

impl SourceInputState {
    fn from_value(entry: &Value) -> Self {
        let values = |key: &str| -> BTreeMap<String, Value> {
            entry[key]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        };
        let provenance = |key: &str| -> BTreeMap<String, String> {
            entry["provenance"][key]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect()
        };
        Self {
            has_execution: entry["execution"].is_object(),
            slots: values("slots"),
            expressions: values("expressions"),
            slot_provenance: provenance("slots"),
            expression_provenance: provenance("expressions"),
        }
    }
}

impl SourceInputTruncation {
    fn from_diagnostics(diagnostics: &Value) -> Option<Self> {
        if diagnostics["truncated"] != true {
            return None;
        }
        let count = |value: &Value| value.as_u64().and_then(|n| usize::try_from(n).ok());
        let omitted: Vec<OmittedVariant> = diagnostics["omitted"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(OmittedVariant::from_value)
            .collect();
        let counts = &diagnostics["counts"];
        let omitted_count = count(&counts["generatedOmitted"]).unwrap_or(omitted.len());
        if omitted_count == 0 && omitted.is_empty() {
            return None;
        }
        Some(Self {
            message: diagnostics["message"]
                .as_str()
                .unwrap_or("Generated state budget truncated")
                .to_owned(),
            kept_count: count(&counts["generatedKept"]).unwrap_or(0),
            omitted_count,
            omitted_unlisted_count: count(&diagnostics["omittedUnlistedCount"]).unwrap_or(0),
            omitted,
        })
    }
}

impl OmittedVariant {
    fn from_value(entry: &Value) -> Option<Self> {
        let text = |key: &str| entry[key].as_str().unwrap_or_default().to_owned();
        Some(Self {
            state: entry["state"].as_str()?.to_owned(),
            slot: text("slot"),
            component: text("component"),
            category: text("category"),
            reason: text("reason"),
        })
    }
}

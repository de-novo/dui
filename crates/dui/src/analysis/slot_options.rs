//! Reads real choices for string slots from the select boxes a screen rendered.

use dui_core::discovery::key;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Match active `string` slots whose baseline value matches a rendered `<select>`'s current
/// value and record real `<option value="...">` values so candidate planning tests real options
/// instead of synthetic `"sample"` placeholders.
pub(super) fn collect_select_slot_options(
    obs: &Value,
    facts: &[Value],
    out: &mut BTreeMap<String, Vec<Value>>,
) {
    let Some(selects) = obs["selectOptions"].as_array() else {
        return;
    };
    let Some(obs_slots) = obs["slots"].as_object() else {
        return;
    };
    for fact in facts {
        if fact["kind"] != "slot" {
            continue;
        }
        let shape_kind = fact["shape"]["kind"].as_str();
        let is_string_slot = shape_kind == Some("string")
            || (shape_kind == Some("union")
                && fact["shape"]["members"]
                    .as_array()
                    .is_some_and(|m| m.iter().any(|x| x["kind"] == "string")));
        if !is_string_slot {
            continue;
        }
        let sk = key(fact);
        if out.contains_key(&sk) {
            continue;
        }
        let Some(base_str) = obs_slots.get(&sk).and_then(Value::as_str) else {
            continue;
        };
        for sel in selects {
            if sel["current"].as_str() != Some(base_str) {
                continue;
            }
            if let Some(opts) = sel["values"].as_array()
                && let Some(first_other) = opts
                    .iter()
                    .filter_map(Value::as_str)
                    .find(|v| !v.is_empty() && *v != base_str)
            {
                out.insert(sk.clone(), vec![json!(base_str), json!(first_other)]);
                break;
            }
        }
    }
}

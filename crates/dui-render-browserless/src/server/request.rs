//! Plan one invocation from the declared state. Keep values in JSON until
//! the host applies ECMAScript coercion and the URL and Request constructors.
use serde_json::{Value, json};

fn present(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

fn has_entries(value: &Value) -> bool {
    match value {
        Value::Object(items) => !items.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::String(s) => !s.is_empty(),
        Value::Bool(_) | Value::Null | Value::Number(_) => false,
    }
}

// A null entry removes the existing values for a key. Preserve that key
// even if no replacements remain. Object enumeration in the host preserves
// ECMAScript's numeric ordering of index keys.
fn replacements(params: &Value) -> Value {
    let mut changes = serde_json::Map::new();
    let mut put = |name: String, item: &Value| {
        let values = match item {
            Value::Array(items) => items
                .iter()
                .filter(|value| !value.is_null())
                .cloned()
                .collect(),
            Value::Null => Vec::new(),
            _ => vec![item.clone()],
        };
        changes.insert(name, Value::Array(values));
    };
    match params {
        Value::Object(items) => {
            for (name, value) in items {
                put(name.clone(), value);
            }
        }
        Value::Array(items) => {
            for (index, value) in items.iter().enumerate() {
                put(index.to_string(), value);
            }
        }
        Value::String(text) => {
            // Indexed strings expose one UTF-16 unit per property. URLSearchParams
            // converts each lone surrogate to the replacement character.
            for (index, unit) in text.encode_utf16().enumerate() {
                let value = char::from_u32(u32::from(unit)).unwrap_or(char::REPLACEMENT_CHARACTER);
                put(index.to_string(), &json!(value));
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
    Value::Object(changes)
}

fn plan(state: &Value) -> Value {
    let request = present(&state["request"]).unwrap_or(&state["serverRequest"]);
    let mut applied = Vec::new();
    for key in ["headers", "cookies", "searchParams"] {
        if has_entries(&request[key]) {
            let provenance = present(&request["provenance"][key])
                .or_else(|| present(&state["requestProvenance"][key]))
                .cloned()
                .unwrap_or_else(|| json!("declared"));
            applied.push(json!({"type":key,"provenance":provenance}));
        }
    }
    let mut defaults = Vec::new();
    for (name, value) in [
        ("host", "dui.local"),
        ("user-agent", "dui-browserless/1"),
        ("accept", "text/html,application/xhtml+xml"),
        ("x-forwarded-proto", "https"),
    ] {
        let supplied = request["headers"].as_object().is_some_and(|headers| {
            headers
                .iter()
                .any(|(key, item)| key.eq_ignore_ascii_case(name) && !item.is_null())
        });
        if !supplied {
            defaults.push((name, value));
        }
    }
    json!({
        "method": present(&request["method"]).cloned().unwrap_or_else(|| json!("GET")),
        "headers": request["headers"],
        "defaults": defaults,
        "cookies": request["cookies"],
        "searchParams": replacements(&request["searchParams"]),
        "applied": applied,
        "route": present(&state["serverRoute"]).unwrap_or(&state["server"]["route"]),
        "matcher": present(&state["serverRouteMatcher"]).unwrap_or(&state["server"]["routeMatcher"]),
    })
}

// Pass the request only once. Borrow the resource bodies instead of copying
// them into a second state object.
pub(super) fn encode(state: &Value) -> serde_json::Result<Vec<u8>> {
    let remaining: std::collections::BTreeMap<_, _> = state
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| {
            !matches!(
                key.as_str(),
                "request"
                    | "serverRequest"
                    | "requestProvenance"
                    | "serverRoute"
                    | "serverRouteMatcher"
            )
        })
        .collect();
    serde_json::to_vec(&(remaining, plan(state)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_worker_fixture_matches_the_compiled_request() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../adapters/browserless-execute/test-support/server-state.json"
        ))
        .expect("direct worker state");
        let mut state = fixture[0].clone();
        state["serverRoute"] = fixture[1]["route"].clone();
        state["serverRouteMatcher"] = fixture[1]["matcher"].clone();
        let actual: Value =
            serde_json::from_slice(&encode(&state).expect("request")).expect("state");
        assert_eq!(actual, fixture);
    }

    #[test]
    fn deletion_and_repeated_values_keep_their_keys_and_order() {
        assert_eq!(
            replacements(&json!({"a":null,"b":[1,null,"",2],"c":[]})),
            json!({"a":[],"b":[1,"",2],"c":[]})
        );
        assert_eq!(replacements(&json!(["a", null])), json!({"0":["a"],"1":[]}));
        assert_eq!(
            replacements(&json!("a😀")),
            json!({"0":["a"],"1":["�"],"2":["�"]})
        );
    }
}

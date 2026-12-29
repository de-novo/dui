//! Plan one invocation from the declared state. The host applies the plan with
//! its URL, regular expression and request objects.
use super::ecma::{encode_component, entries, join, text};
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
// even if no replacements remain.
fn replacements(params: &Value) -> Vec<(String, Vec<String>)> {
    entries(params)
        .into_iter()
        .map(|(name, item)| {
            let items = match item {
                Value::Array(items) => items,
                item => vec![item],
            };
            let values = items.iter().filter(|value| !value.is_null()).map(text);
            (name, values.collect())
        })
        .collect()
}

/// The headers of the request, with the defaults for those it does not name.
fn headers(request: &Value) -> Vec<(String, String)> {
    let mut headers: Vec<(String, String)> = Vec::new();
    let mut set = |name: String, value: String| {
        match headers.iter_mut().find(|(known, _)| *known == name) {
            Some((_, old)) => *old = value,
            // No property of this name can hold text.
            None if name == "__proto__" => {}
            None => headers.push((name, value)),
        }
    };
    for (name, value) in entries(&request["headers"]) {
        match &value {
            Value::Null => {}
            Value::Array(items) => set(name.to_lowercase(), join(items, ", ")),
            _ => set(name.to_lowercase(), text(&value)),
        }
    }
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
            set(name.into(), value.into());
        }
    }
    let mut cookies: Vec<_> = entries(&request["cookies"])
        .iter()
        .map(|(name, value)| {
            format!(
                "{}={}",
                encode_component(name),
                encode_component(&text(value))
            )
        })
        .collect();
    if !cookies.is_empty() {
        let declared = headers.iter().find(|(name, _)| name == "cookie");
        if let Some((_, declared)) = declared.filter(|(_, declared)| !declared.is_empty()) {
            cookies.insert(0, declared.clone());
        }
        let cookies = cookies.join("; ");
        match headers.iter_mut().find(|(name, _)| name == "cookie") {
            Some((_, declared)) => *declared = cookies,
            None => headers.push(("cookie".into(), cookies)),
        }
    }
    headers
}

/// The expression of the built route. Only the host can compile and apply it.
fn matcher(declared: &Value) -> Value {
    if !declared["regex"].is_string() {
        return Value::Null;
    }
    json!({
        "pattern": text(present(&declared["namedRegex"]).unwrap_or(&declared["regex"])),
        "flags": present(&declared["flags"]).map(text).unwrap_or_default(),
        "page": declared["page"],
    })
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
    json!({
        "method": present(&request["method"]).map_or_else(|| "GET".into(), text).to_uppercase(),
        "headers": headers(request),
        "searchParams": replacements(&request["searchParams"]),
        "applied": applied,
        "route": present(&state["serverRoute"]).unwrap_or(&state["server"]["route"]),
        "matcher": matcher(present(&state["serverRouteMatcher"]).unwrap_or(&state["server"]["routeMatcher"])),
    })
}

pub(super) fn encode(state: &Value) -> serde_json::Result<Vec<u8>> {
    super::entry::encode(state, plan(state))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_without_a_request_still_gives_a_complete_plan() {
        let state = json!({
            "serverContract": {"export": "handler", "construct": "direct", "invoke": "node"},
            "serverRoute": "/",
            "serverRouteMatcher": {"page": "/", "regex": "^/$", "namedRegex": "^/(?<a>)$", "routeKeys": {}},
        });
        let sent: Value = serde_json::from_slice(&encode(&state).expect("request")).expect("state");
        assert_eq!(
            sent[0]["contract"],
            json!({
                "export": ["handler"],
                "construct": "direct",
                "invoke": "node",
                "node": true,
                "initialize": false,
                "assetReader": false,
                "assetRoots": [""],
                "manifest": null,
            })
        );
        for name in ["env", "workingDirectory", "readRoots"] {
            assert!(sent[0][name].is_null(), "{name}");
        }
        assert_eq!(sent[2], json!({}));
        assert_eq!(
            sent[1],
            json!({
                "method": "GET",
                "headers": [
                    ["host", "dui.local"],
                    ["user-agent", "dui-browserless/1"],
                    ["accept", "text/html,application/xhtml+xml"],
                    ["x-forwarded-proto", "https"],
                ],
                "searchParams": [],
                "applied": [],
                "route": "/",
                "matcher": {"page": "/", "pattern": "^/(?<a>)$", "flags": ""},
            })
        );
    }

    #[test]
    fn an_expression_that_was_not_recorded_as_text_is_missing() {
        for declared in [
            json!(null),
            json!("^/$"),
            json!({"regex": 5}),
            json!({"namedRegex": "^/$"}),
        ] {
            assert_eq!(matcher(&declared), Value::Null, "{declared}");
        }
        assert_eq!(
            matcher(&json!({"regex": "^/a", "namedRegex": null, "flags": "i"})),
            json!({"pattern": "^/a", "flags": "i", "page": null})
        );
    }

    #[test]
    fn declared_cookies_follow_the_header_that_is_already_there() {
        let cookie = |request: Value| {
            let all = headers(&request);
            let found = all.into_iter().find(|(name, _)| name == "cookie");
            found.map(|(_, value)| value)
        };
        assert_eq!(
            cookie(json!({"headers": {"Cookie": "a=1"}, "cookies": {"b": 2}})).as_deref(),
            Some("a=1; b=2")
        );
        assert_eq!(
            cookie(json!({"headers": {"cookie": ""}, "cookies": {"b/": null}})).as_deref(),
            Some("b%2F=null")
        );
        assert_eq!(cookie(json!({"cookies": {}})), None);
        let repeated =
            headers(&json!({"headers": {"X-A": 1, "x-a": ["b", null], "__proto__": "c"}}));
        assert_eq!(repeated[0], ("x-a".into(), "b, ".into()));
        assert_eq!(repeated.len(), 5);
    }

    #[test]
    fn deletion_and_repeated_values_keep_their_keys_and_order() {
        let changes = |params: Value| json!(replacements(&params));
        assert_eq!(
            changes(json!({"a": null, "b": [1, null, "", 2], "c": []})),
            json!([["a", []], ["b", ["1", "", "2"]], ["c", []]])
        );
        assert_eq!(
            changes(json!(["a", null])),
            json!([["0", ["a"]], ["1", []]])
        );
        assert_eq!(
            changes(json!("a😀")),
            json!([["0", ["a"]], ["1", ["�"]], ["2", ["�"]]])
        );
    }
}

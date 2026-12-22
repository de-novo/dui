//! Owns the settings of one scenario: defaults, overrides, linked routes, mocks and state identity.

use crate::failure;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// A queued case owns only its own options. The planner retains the scenario
/// table and resolves locale bindings once for all paths. Copying those two
/// tables into every case makes both planning and diagnostics quadratic.
pub(super) fn case_defaults(spec: &Value) -> Value {
    let mut defaults = spec.clone();
    if let Some(fields) = defaults.as_object_mut() {
        fields.remove("scenarios");
        fields.remove("routeLocales");
    }
    defaults
}

/// Merge a scenario override into the base profile. Route-scoped facts that the
/// override does not explicitly restate must not leak across routes.
pub(super) fn merge_scenario_case(spec: &Value, overrides: &Value) -> Result<Value, (u8, Value)> {
    let mut case = spec.clone();
    for (k, v) in overrides
        .as_object()
        .ok_or_else(|| failure(2, "invalid scenario"))?
    {
        case[k] = v.clone();
    }
    if overrides["readySelector"].is_string() && overrides.get("hasScreenAssertion").is_none() {
        case["hasScreenAssertion"] = json!(true);
    }
    if overrides.get("requiresAuthentication").is_none()
        && let Some(obj) = case.as_object_mut()
    {
        obj.remove("requiresAuthentication");
    }
    Ok(case)
}

pub(super) fn has_authentication_material(spec: &Value) -> bool {
    spec["storageState"]
        .as_str()
        .is_some_and(|path| !path.is_empty())
        || spec["cookies"]
            .as_object()
            .is_some_and(|cookies| !cookies.is_empty())
}

pub(crate) fn linked_spec(spec: &Value, path: &str) -> Value {
    let mut next = spec.clone();
    next["path"] = json!(path);
    if let Some(fields) = next.as_object_mut() {
        fields.remove("screenAssertion");
    }
    if let Some(defaults) = spec.get("linkDefaults") {
        let options = spec["routeOptions"].get(path);
        for key in ["cookies", "readySelector"] {
            next[key] = options
                .and_then(|o| o.get(key))
                .unwrap_or(&defaults[key])
                .clone();
        }
        if let Some(default_mocks) = defaults.get("mockResponses") {
            match options.and_then(|o| o.get("mockResponses")) {
                Some(override_mocks) => next["mockResponses"] = override_mocks.clone(),
                None if !default_mocks.is_null() => next["mockResponses"] = default_mocks.clone(),
                None => {
                    if let Some(obj) = next.as_object_mut() {
                        obj.remove("mockResponses");
                    }
                }
            }
        } else if let Some(override_mocks) = options.and_then(|o| o.get("mockResponses")) {
            next["mockResponses"] = override_mocks.clone();
        }
        if let Some(opt_obj) = options.and_then(Value::as_object) {
            for key in [
                "requiredRequests",
                "responseChecks",
                "expectedApiErrors",
                "apiMode",
                "screenAssertion",
            ] {
                if let Some(val) = opt_obj.get(key) {
                    next[key] = val.clone();
                }
            }
        }
        next["hasScreenAssertion"] = json!(
            defaults["hasScreenAssertion"] == true
                || options
                    .and_then(|o| o["readySelector"].as_str())
                    .is_some_and(|s| !s.is_empty())
        );
    }
    next
}
pub(crate) fn apply_generated(spec: &mut Value, mocks: &Value) {
    spec.as_object_mut()
        .map(|o| o.remove("generatedGetResponses"));
    spec.as_object_mut()
        .map(|o| o.remove("generatedCsvResponses"));
    if let Some(entries) = mocks["csv"].as_object() {
        for (path, body) in entries {
            if spec["mockResponses"].get(path).is_none() {
                spec["generatedCsvResponses"][path] = body.clone();
            }
        }
    }
    if let Some(entries) = mocks["generated"].as_object() {
        for (path, payload) in entries {
            if spec["mockResponses"].get(path).is_none() {
                spec["generatedGetResponses"][path] = payload.clone();
            }
        }
    }
}
pub(crate) fn state_id(scenario: &str, spec: &Value, row: &BTreeMap<String, Value>) -> String {
    let mut parts = vec![
        json!(scenario),
        spec["path"].clone(),
        spec["cookies"].clone(),
        spec["mockResponses"].clone(),
        json!(row),
    ];
    if let Some(generated) = spec.get("generatedGetResponses") {
        parts.push(generated.clone());
    }
    if let Some(csv) = spec.get("generatedCsvResponses") {
        parts.push(json!({"csv":csv}));
    }
    if let Some(locale) = spec.get("locale").filter(|v| v.is_string()) {
        parts.push(locale.clone());
    }
    format!("{:x}", Sha256::digest(Value::Array(parts).to_string()))
}

#[cfg(test)]
mod tests {
    use super::{case_defaults, linked_spec, merge_scenario_case};
    use serde_json::json;

    #[test]
    fn queued_cases_keep_route_settings_without_copying_global_tables() {
        let profile = json!({
            "path": "/home", "requiresAuthentication":true, "capture":false,
            "routeLocales":{"/home":"en", "/shop":"ko"},
            "scenarios":[{"path":"/shop","readySelector":"main"}],
            "routeOptions":{"/shop":{"cookies":{"language":"ko"}}}
        });
        let defaults = case_defaults(&profile);
        let selected = merge_scenario_case(&defaults, &profile["scenarios"][0]).expect("case");
        for row in [&defaults, &selected] {
            assert!(row.get("scenarios").is_none());
            assert!(row.get("routeLocales").is_none());
            assert_eq!(row["routeOptions"], profile["routeOptions"]);
            assert_eq!(row["capture"], false);
        }
        assert_eq!(selected["path"], "/shop");
        assert_eq!(selected["readySelector"], "main");
        assert!(selected.get("requiresAuthentication").is_none());
        assert_eq!(profile["routeLocales"]["/shop"], "ko");
    }

    #[test]
    fn requires_authentication_does_not_leak_into_other_route_scenarios() {
        let base = json!({
            "path": "/apps/",
            "requiresAuthentication": true,
            "readySelector": "h1"
        });
        let override_no_auth = json!({"path": "/auth/sign-in"});
        let case = merge_scenario_case(&base, &override_no_auth).unwrap();
        assert_eq!(case["path"], "/auth/sign-in");
        assert!(
            case.get("requiresAuthentication").is_none(),
            "auth requirement must not leak across routes"
        );

        let override_auth = json!({"path": "/secure", "requiresAuthentication": true});
        let case2 = merge_scenario_case(&base, &override_auth).unwrap();
        assert_eq!(case2["requiresAuthentication"], true);
    }

    #[test]
    fn linked_spec_preserves_route_option_mock_overrides_without_cross_route_leak() {
        let base = json!({
            "path": "/",
            "mockResponses": {"/api/home": {"ok": true}},
            "linkDefaults": {
                "cookies": {},
                "readySelector": "main",
                "hasScreenAssertion": true,
                "mockResponses": {"/api/shared": {"v": 1}}
            },
            "routeOptions": {
                "/books": {
                    "mockResponses": {"/api/books": {"items": []}},
                    "requiredRequests": ["/api/books"]
                }
            }
        });
        let books = linked_spec(&base, "/books");
        assert_eq!(books["mockResponses"], json!({"/api/books": {"items": []}}));
        assert_eq!(books["requiredRequests"], json!(["/api/books"]));

        let about = linked_spec(&base, "/about");
        assert_eq!(about["mockResponses"], json!({"/api/shared": {"v": 1}}));
    }
}

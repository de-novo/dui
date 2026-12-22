//! Attaches derived screen assertions to the routes they were derived for.

use super::locales::route_without_query_or_fragment;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn apply_derived_screen_assertion(
    case: &mut Value,
    assertions: &BTreeMap<String, dui_core::screen_assertion::ScreenAssertion>,
) {
    if case["hasScreenAssertion"] == true {
        if let Some(fields) = case.as_object_mut() {
            fields.remove("screenAssertion");
        }
        return;
    }
    let path = case["path"].as_str().unwrap_or_default();
    if let Some(assertion) = dui_core::screen_assertion::assertion_for_route(assertions, path) {
        if let Ok(encoded) = serde_json::to_value(assertion) {
            case["screenAssertion"] = encoded;
        }
    } else if let Some(fields) = case.as_object_mut() {
        fields.remove("screenAssertion");
    }
}

fn same_assertion_route(assertion_route: &str, path: &str) -> bool {
    let normalize = |value: &str| {
        let value = route_without_query_or_fragment(value);
        if value.len() > 1 {
            value.trim_end_matches('/').to_owned()
        } else {
            value.to_owned()
        }
    };
    normalize(assertion_route) == normalize(path)
}

/// Scenario cases are assembled by inheriting the base profile. A derived assertion is
/// route-specific evidence, so an inherited assertion for another route must not survive
/// that merge and produce a false failure.
pub(super) fn prune_route_mismatched_screen_assertion(spec: &mut Value) {
    let matches = spec["screenAssertion"]["route"]
        .as_str()
        .zip(spec["path"].as_str())
        .is_none_or(|(route, path)| same_assertion_route(route, path));
    if !matches && let Some(fields) = spec.as_object_mut() {
        fields.remove("screenAssertion");
    }
}

pub(super) fn apply_derived_screen_assertions(spec: &mut Value) {
    let encoded = spec["derivedScreenAssertions"].clone();
    let Ok(assertions) = serde_json::from_value::<
        BTreeMap<String, dui_core::screen_assertion::ScreenAssertion>,
    >(encoded) else {
        return;
    };
    apply_derived_screen_assertion(spec, &assertions);
    if let Some(scenarios) = spec["scenarios"].as_array_mut() {
        for scenario in scenarios {
            apply_derived_screen_assertion(scenario, &assertions);
        }
    }
    if let Some(options) = spec["routeOptions"].as_object_mut() {
        for (route, case) in options.iter_mut() {
            if case.is_object() {
                case["path"] = json!(route);
                apply_derived_screen_assertion(case, &assertions);
                if let Some(fields) = case.as_object_mut() {
                    fields.remove("path");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::prune_route_mismatched_screen_assertion;
    use serde_json::json;

    #[test]
    fn inherited_derived_screen_assertion_does_not_cross_routes() {
        let mut case = json!({
            "path": "/sign-in",
            "screenAssertion": {"route":"/","screen":"route:/","component":"Home","fact":{"kind":"text","text":"Dashboard","source":{"file":"home.tsx","line":1,"column":1,"component":"Home","node":"t"}}}
        });
        prune_route_mismatched_screen_assertion(&mut case);
        assert!(case.get("screenAssertion").is_none());

        let mut query_case = json!({
            "path": "/settings?tab=account",
            "screenAssertion": {"route":"/settings/","screen":"route:/settings","component":"Settings","fact":{"kind":"text","text":"Settings","source":{"file":"settings.tsx","line":1,"column":1,"component":"Settings","node":"t"}}}
        });
        prune_route_mismatched_screen_assertion(&mut query_case);
        assert!(query_case.get("screenAssertion").is_some());
    }
}

//! States what a captured cell must show to count as verified.

use serde_json::Value;
use std::collections::BTreeMap;

/// Screen-identity evidence is a web-capture requirement: native surfaces navigate directly
/// to their screens, so no separate source-model assertion applies to them.
fn is_web_surface(spec: &Value) -> bool {
    crate::surface::default_registry()
        .find(dui_core::surface::resolve_surface_id(spec))
        .is_some_and(|adapter| adapter.descriptor().kind == dui_core::surface::SurfaceKind::Web)
}

/// What a cell must show: its route, width, requested state and the manifest's conditions.
pub(super) fn verification_intent<'a>(
    spec: &'a Value,
    width: u32,
    row: &'a BTreeMap<String, Value>,
    checks: &'a Value,
    analysis: &Value,
    facts: &[Value],
) -> dui_core::verification::Intent<'a> {
    let list = |v: &'a Value| v.as_array().map(Vec::as_slice).unwrap_or_default();
    let expects_probe = if spec.get("screenDiscovery").is_some() {
        list(checks)
            .iter()
            .any(|check| check["hit"].as_str().is_some())
    } else {
        facts.iter().any(|f| f["kind"] == "branch")
    };
    let screen_assertion =
        if spec["hasScreenAssertion"] == true && spec["readySelector"].is_string() {
            dui_core::verification::ScreenAssertionRequirement::ConfiguredSelector
        } else if spec["screenAssertion"].is_object() {
            dui_core::verification::ScreenAssertionRequirement::Derived
        } else if spec.get("screenDiscovery").is_some() && is_web_surface(spec) {
            dui_core::verification::ScreenAssertionRequirement::Missing
        } else {
            dui_core::verification::ScreenAssertionRequirement::NotRequired
        };
    dui_core::verification::Intent {
        path: spec["path"].as_str().unwrap_or_default(),
        width,
        inputs: row,
        assertions: list(checks),
        required_requests: list(&spec["requiredRequests"]),
        expected_api_errors: list(&spec["expectedApiErrors"]),
        analyzed: analysis["diagnostics"]
            .as_array()
            .is_some_and(Vec::is_empty),
        expects_probe,
        screen_assertion,
    }
}

#[cfg(test)]
mod tests {
    use super::verification_intent;
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn screen_assertion_requirement_applies_to_web_surfaces_only() {
        let row = BTreeMap::new();
        let checks = json!([]);
        let analysis = json!({"diagnostics": []});
        let web =
            json!({"path": "/", "screenDiscovery": {"sources": {}}, "hasScreenAssertion": false});
        let android =
            json!({"path": "/", "surface": "android-mobile", "screenDiscovery": {"sources": {}}});
        assert_eq!(
            verification_intent(&web, 375, &row, &checks, &analysis, &[]).screen_assertion,
            dui_core::verification::ScreenAssertionRequirement::Missing
        );
        assert_eq!(
            verification_intent(&android, 375, &row, &checks, &analysis, &[]).screen_assertion,
            dui_core::verification::ScreenAssertionRequirement::NotRequired
        );
    }
}

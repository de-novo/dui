//! Explains API requests that no mock, proxy or live backend answers.

use super::scenario_case::case_defaults;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn is_live_or_proxied(spec: &Value, path: &str) -> bool {
    let mode = spec["apiMode"].as_str().unwrap_or("mock");
    if mode == "live" {
        return true;
    }
    if mode != "hybrid" {
        return false;
    }
    if spec["apiBaseUrl"].as_str().is_none_or(str::is_empty) {
        return false;
    }
    let mut prefixes: Vec<&str> = Vec::new();
    if let Some(prefix) = spec["apiProxyPrefix"].as_str().filter(|s| !s.is_empty()) {
        prefixes.push(prefix);
    }
    if let Some(arr) = spec["apiProxyPrefixes"].as_array() {
        prefixes.extend(
            arr.iter()
                .filter_map(Value::as_str)
                .filter(|s| !s.is_empty()),
        );
    }
    prefixes.iter().any(|prefix| path.starts_with(prefix))
}

fn path_covered_by_mock(spec: &Value, analysis: &Value, path: &str) -> bool {
    let base = path.split('?').next().unwrap_or(path);
    let has_entry = |map: Option<&serde_json::Map<String, Value>>| {
        map.is_some_and(|entries| entries.contains_key(path) || entries.contains_key(base))
    };
    has_entry(spec["mockResponses"].as_object())
        || has_entry(analysis["autoMocks"]["generated"].as_object())
        || has_entry(analysis["autoMocks"]["csv"].as_object())
}

fn mock_diagnostic(code: &str, message: String, paths: &[String], fields: &[&str]) -> Value {
    let mut entry = json!({
        "code": code,
        "message": message,
    });
    if !paths.is_empty() {
        entry["paths"] = json!(paths);
    }
    if !fields.is_empty() {
        entry["fields"] = json!(fields);
    }
    entry
}

pub(super) fn collect_mock_diagnostics(
    spec: &Value,
    analysis: &Value,
    cells: &[Value],
) -> Vec<Value> {
    let defaults = case_defaults(spec);
    let mut cases_by_name = BTreeMap::from([("default".to_owned(), defaults.clone())]);
    for (i, overrides) in spec["scenarios"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        if let Some(map) = overrides.as_object() {
            let mut case = defaults.clone();
            for (k, v) in map {
                case[k] = v.clone();
            }
            cases_by_name.insert(format!("case-{}", i + 1), case);
        }
    }

    let mut uncovered_required = BTreeSet::new();
    for case in cases_by_name.values() {
        for path in case["requiredRequests"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if !is_live_or_proxied(case, path) && !path_covered_by_mock(case, analysis, path) {
                uncovered_required.insert(path.to_owned());
            }
        }
    }

    let mut unresolved_unmocked = BTreeSet::new();
    for path in analysis["autoMocks"]["unresolved"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if cases_by_name.values().any(|case| {
            !is_live_or_proxied(case, path) && !path_covered_by_mock(case, analysis, path)
        }) {
            unresolved_unmocked.insert(path.to_owned());
        }
    }

    let mut unmocked_api_errors = BTreeSet::new();
    for cell in cells.iter().filter(|c| c["status"] != "verified") {
        let scenario = cell["scenario"].as_str().unwrap_or("default");
        let case = cases_by_name.get(scenario).unwrap_or(spec);
        let expected_errors = case["expectedApiErrors"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let obs = &cell["observation"];
        let fulfilled: BTreeSet<&str> = obs["fulfilledMocks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        for (path, _) in dui_core::verification::unexpected_api_errors(obs, expected_errors) {
            let base = path.split('?').next().unwrap_or(&path);
            if !fulfilled.contains(path.as_str())
                && !fulfilled.contains(base)
                && !is_live_or_proxied(case, &path)
                && !path_covered_by_mock(case, analysis, &path)
            {
                unmocked_api_errors.insert(path);
            }
        }
    }

    let compiler_unavailable = analysis["compiler"].as_str() == Some("none");
    let compiler_ran = analysis["compiler"].as_str().is_some_and(|c| c != "none");
    let source_files_empty = analysis["sourceFiles"].as_array().is_none_or(Vec::is_empty);
    let surface_id = dui_core::surface::resolve_surface_id(spec);
    let mut compiler_fields = Vec::new();
    for field in ["tsconfig", "sources", "sourceDirs", "additionalScopes"] {
        if spec.get(field).is_some_and(|v| !v.is_null()) {
            compiler_fields.push(field);
        }
    }

    let mut diagnostics = Vec::new();
    let mut named_paths = BTreeSet::new();

    if spec["mockPreload"].as_str().is_some_and(|s| !s.is_empty())
        && spec["host"].as_str() != Some("nitro")
    {
        let host = spec["host"].as_str().unwrap_or("vite");
        diagnostics.push(mock_diagnostic(
            "unreusable-mock-preload",
            format!(
                "Configured mockPreload is only executed by host \"nitro\" and cannot be reused on host \"{host}\"."
            ),
            &[],
            &["mockPreload"],
        ));
    }

    if compiler_unavailable {
        if !uncovered_required.is_empty() {
            let paths: Vec<String> = uncovered_required.iter().cloned().collect();
            named_paths.extend(paths.iter().cloned());
            let config_note = if compiler_fields.is_empty() {
                String::new()
            } else {
                format!(
                    " Compiler configuration ({}) from dui.json cannot be reused on this surface.",
                    compiler_fields.join(", ")
                )
            };
            diagnostics.push(mock_diagnostic(
                "compiler-mocks-unavailable",
                format!(
                    "Typed API auto-mocks are unavailable on surface \"{surface_id}\" (compiler: none); required request(s) {} have no configured mockResponses or csvMocks.{config_note} Supply explicit mockResponses or csvMocks in dui.json, or capture the Vite TypeScript project directly with `dui map PROJECT --capture`.",
                    paths.join(", ")
                ),
                &paths,
                &compiler_fields,
            ));
        } else if !compiler_fields.is_empty() {
            diagnostics.push(mock_diagnostic(
                "unreusable-compiler-config",
                format!(
                    "Compiler configuration ({}) from dui.json cannot be reused on surface \"{surface_id}\" (compiler: none); typed API auto-mocks will not be generated. Supply explicit mockResponses or csvMocks in dui.json if screens require API data.",
                    compiler_fields.join(", ")
                ),
                &[],
                &compiler_fields,
            ));
        }
    } else if compiler_ran && source_files_empty {
        let explicit_empty_sources = spec["sources"].as_array().is_some_and(Vec::is_empty);
        let non_empty_source_dirs = spec["sourceDirs"]
            .as_array()
            .is_some_and(|dirs| !dirs.is_empty());
        if !uncovered_required.is_empty()
            || explicit_empty_sources
            || non_empty_source_dirs
            || !unmocked_api_errors.is_empty()
        {
            let fields: Vec<&str> = if explicit_empty_sources {
                vec!["sources"]
            } else if non_empty_source_dirs {
                vec!["sourceDirs"]
            } else {
                vec!["tsconfig"]
            };
            let paths: Vec<String> = uncovered_required
                .union(&unmocked_api_errors)
                .cloned()
                .collect();
            named_paths.extend(paths.iter().cloned());
            let target_note = if paths.is_empty() {
                String::new()
            } else {
                format!(" for {}", paths.join(", "))
            };
            diagnostics.push(mock_diagnostic(
                "empty-source-files",
                format!(
                    "TypeScript analysis resolved 0 source files (from {}), so no typed API mocks were generated{target_note}. Remove empty sources/sourceDirs or adjust tsconfig, or supply explicit mockResponses in dui.json.",
                    fields.join(", ")
                ),
                &paths,
                &fields,
            ));
        }
    } else {
        if !unresolved_unmocked.is_empty() {
            let paths: Vec<String> = unresolved_unmocked.iter().cloned().collect();
            named_paths.extend(paths.iter().cloned());
            diagnostics.push(mock_diagnostic(
                "unresolved-auto-mock",
                format!(
                    "Compiler detected API response contract(s) for {} but could not generate deterministic mock response(s) (autoMocks.unresolved); provide explicit mockResponses in dui.json.",
                    paths.join(", ")
                ),
                &paths,
                &[],
            ));
        }
        let missing_required: Vec<String> = uncovered_required
            .difference(&unresolved_unmocked)
            .cloned()
            .collect();
        if !missing_required.is_empty() {
            named_paths.extend(missing_required.iter().cloned());
            diagnostics.push(mock_diagnostic(
                "missing-mock-input",
                format!(
                    "Required request(s) {} have no configured mockResponses or csvMocks and no generated typed API mock in autoMocks.generated; annotate the static fetch response type or provide mockResponses in dui.json.",
                    missing_required.join(", ")
                ),
                &missing_required,
                &[],
            ));
        }
    }

    let remaining_errors: Vec<String> = unmocked_api_errors
        .difference(&named_paths)
        .cloned()
        .collect();
    if !remaining_errors.is_empty() {
        diagnostics.push(mock_diagnostic(
            "unmocked-api-error",
            format!(
                "Unverified capture observed failed API request(s) {} with no mock input configured; supply mockResponses in dui.json or configure apiMode: \"live\"/\"hybrid\".",
                remaining_errors.join(", ")
            ),
            &remaining_errors,
            &[],
        ));
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::collect_mock_diagnostics;
    use serde_json::json;

    #[test]
    fn mock_diagnostics_absent_when_generated_csv_or_explicit_mocks_cover_required_requests() {
        let spec = json!({
            "path": "/",
            "requiredRequests": ["/api/shelf", "/api/usage.csv", "/api/custom"],
            "mockResponses": { "/api/custom": {"ok": true} },
            "screenDiscovery": {"mode": "links", "sources": {"/": {"kind": "entry"}}},
        });
        let analysis = json!({
            "compiler": "7.0.2",
            "sourceFiles": ["main.tsx"],
            "facts": [],
            "diagnostics": [],
            "autoMocks": {
                "generated": {"/api/shelf": {"books": []}},
                "csv": {"/api/usage.csv": "a,b\n1,2\n"},
                "unresolved": [],
            }
        });
        assert!(collect_mock_diagnostics(&spec, &analysis, &[]).is_empty());
    }

    #[test]
    fn mock_diagnostics_report_absent_inputs_and_unreusable_configuration() {
        // 1. Non-compiler surface (--build-dir / --url / static) with requiredRequests + tsconfig.
        let universal_spec = json!({
            "host": "static",
            "surface": "universal-web",
            "path": "/",
            "tsconfig": "tsconfig.json",
            "sources": ["main.tsx"],
            "requiredRequests": ["/api/shelf"],
            "mockPreload": "./preload.mjs",
            "screenDiscovery": {"mode": "links", "sources": {"/": {"kind": "entry"}}},
        });
        let noop_analysis = json!({
            "compiler": "none",
            "sourceFiles": ["dist/index.html"],
            "facts": [],
            "diagnostics": [],
            "autoMocks": {},
        });
        let diags = collect_mock_diagnostics(&universal_spec, &noop_analysis, &[]);
        let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
        assert_eq!(
            codes,
            vec!["unreusable-mock-preload", "compiler-mocks-unavailable"]
        );
        assert_eq!(diags[0]["fields"], json!(["mockPreload"]));
        assert_eq!(diags[1]["paths"], json!(["/api/shelf"]));
        assert_eq!(diags[1]["fields"], json!(["tsconfig", "sources"]));

        // 2. Non-compiler surface with compiler config only (explicit mockResponses covers requests).
        let covered_universal = json!({
            "host": "static",
            "surface": "universal-web",
            "path": "/",
            "tsconfig": "tsconfig.json",
            "requiredRequests": ["/api/shelf"],
            "mockResponses": {"/api/shelf": {"books": []}},
        });
        let diags = collect_mock_diagnostics(&covered_universal, &noop_analysis, &[]);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0]["code"], "unreusable-compiler-config");
        assert_eq!(diags[0]["fields"], json!(["tsconfig"]));

        // 3. Vite TypeScript surface with explicit empty sources: [] -> 0 sourceFiles.
        let empty_sources_spec = json!({
            "path": "/",
            "sources": [],
            "requiredRequests": ["/api/shelf"],
            "screenDiscovery": {"mode": "links", "sources": {"/": {"kind": "entry"}}},
        });
        let empty_analysis = json!({
            "compiler": "7.0.2",
            "sourceFiles": [],
            "facts": [],
            "diagnostics": [],
            "autoMocks": {"generated": {}, "unresolved": []},
        });
        let diags = collect_mock_diagnostics(&empty_sources_spec, &empty_analysis, &[]);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0]["code"], "empty-source-files");
        assert_eq!(diags[0]["fields"], json!(["sources"]));
        assert_eq!(diags[0]["paths"], json!(["/api/shelf"]));

        // 4. Unresolved auto-mock + missing required request + unmocked API error.
        let ts_spec = json!({
            "path": "/",
            "requiredRequests": ["/api/shelf", "/api/untyped"],
        });
        let ts_analysis = json!({
            "compiler": "7.0.2",
            "sourceFiles": ["main.tsx"],
            "facts": [],
            "diagnostics": [],
            "autoMocks": {"generated": {}, "unresolved": ["/api/shelf"]},
        });
        let failed_cell = json!({
            "scenario": "default",
            "status": "unverified",
            "observation": {
                "fulfilledMocks": [],
                "apiErrors": {"/api/me": 401}
            }
        });
        let diags = collect_mock_diagnostics(&ts_spec, &ts_analysis, &[failed_cell]);
        let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
        assert_eq!(
            codes,
            vec![
                "unresolved-auto-mock",
                "missing-mock-input",
                "unmocked-api-error"
            ]
        );
        assert_eq!(diags[0]["paths"], json!(["/api/shelf"]));
        assert_eq!(diags[1]["paths"], json!(["/api/untyped"]));
        assert_eq!(diags[2]["paths"], json!(["/api/me"]));

        // 5. Live/hybrid proxied endpoints and expectedApiErrors do not emit false diagnostics.
        let hybrid_spec = json!({
            "path": "/",
            "apiMode": "hybrid",
            "apiBaseUrl": "http://127.0.0.1:9000",
            "apiProxyPrefix": "/api/",
            "requiredRequests": ["/api/live"],
            "expectedApiErrors": ["/api/auth"],
        });
        let expected_err_cell = json!({
            "scenario": "default",
            "status": "unverified",
            "observation": {
                "fulfilledMocks": [],
                "apiErrors": {"/api/auth": 401}
            }
        });
        let clean_analysis = json!({
            "compiler": "7.0.2",
            "sourceFiles": ["main.tsx"],
            "facts": [],
            "diagnostics": [],
            "autoMocks": {"generated": {}, "unresolved": []},
        });
        assert!(
            collect_mock_diagnostics(&hybrid_spec, &clean_analysis, &[expected_err_cell])
                .is_empty()
        );
    }
}

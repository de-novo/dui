//! Explains API requests that no mock, proxy or live backend answers.

use super::scenario_case::case_defaults;
use dui_core::verification::unexpected_api_errors;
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

pub(super) fn collect_mock_diagnostics(
    spec: &Value,
    analysis: &Value,
    cells: &[Value],
) -> Vec<Value> {
    let gaps = MockGaps::find(spec, analysis, cells);
    let mut found = Diagnostics::default();
    found.check_mock_preload(spec);
    let compiler = analysis["compiler"].as_str();
    if compiler == Some("none") {
        found.explain_missing_compiler(spec, &gaps);
    } else if compiler.is_some() && analysis["sourceFiles"].as_array().is_none_or(Vec::is_empty) {
        found.explain_empty_sources(spec, &gaps);
    } else {
        found.explain_missing_mocks(&gaps);
    }
    found.explain_failed_requests(&gaps);
    found.entries
}

/// API paths that some scenario needs and nothing answers.
struct MockGaps {
    /// Listed in a scenario's `requiredRequests`.
    required: BTreeSet<String>,
    /// The compiler saw the response type but could not make a deterministic value.
    unresolved: BTreeSet<String>,
    /// Failed during a capture that was not verified.
    failed: BTreeSet<String>,
}

impl MockGaps {
    fn find(spec: &Value, analysis: &Value, cells: &[Value]) -> Self {
        let cases = cases_by_name(spec);
        let unanswered = |case: &Value, path: &str| {
            !is_live_or_proxied(case, path) && !path_covered_by_mock(case, analysis, path)
        };
        let required = cases
            .values()
            .flat_map(|case| strings(&case["requiredRequests"]).map(move |path| (case, path)))
            .filter(|(case, path)| unanswered(case, path))
            .map(|(_, path)| path.to_owned())
            .collect();
        let unresolved = strings(&analysis["autoMocks"]["unresolved"])
            .filter(|path| cases.values().any(|case| unanswered(case, path)))
            .map(str::to_owned)
            .collect();
        let mut failed = BTreeSet::new();
        for cell in cells.iter().filter(|c| c["status"] != "verified") {
            let scenario = cell["scenario"].as_str().unwrap_or("default");
            let case = cases.get(scenario).unwrap_or(spec);
            let expected_errors = case["expectedApiErrors"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            let observation = &cell["observation"];
            let fulfilled: BTreeSet<&str> = strings(&observation["fulfilledMocks"]).collect();
            for (path, _) in unexpected_api_errors(observation, expected_errors) {
                let base = path.split('?').next().unwrap_or(&path);
                if !fulfilled.contains(path.as_str())
                    && !fulfilled.contains(base)
                    && unanswered(case, &path)
                {
                    failed.insert(path);
                }
            }
        }
        Self {
            required,
            unresolved,
            failed,
        }
    }
}

/// The settings each configured scenario runs with, by the name its cells carry.
fn cases_by_name(spec: &Value) -> BTreeMap<String, Value> {
    let defaults = case_defaults(spec);
    let mut cases = BTreeMap::from([("default".to_owned(), defaults.clone())]);
    for (i, overrides) in spec["scenarios"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        if let Some(overrides) = overrides.as_object() {
            let mut case = defaults.clone();
            for (key, value) in overrides {
                case[key] = value.clone();
            }
            cases.insert(format!("case-{}", i + 1), case);
        }
    }
    cases
}

fn strings(list: &Value) -> impl Iterator<Item = &str> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

#[derive(Default)]
struct Diagnostics {
    entries: Vec<Value>,
    /// Paths an entry already explains.
    named_paths: BTreeSet<String>,
}

impl Diagnostics {
    fn add(&mut self, code: &str, message: String, paths: &[String], fields: &[&str]) {
        self.named_paths.extend(paths.iter().cloned());
        let mut entry = json!({"code": code, "message": message});
        if !paths.is_empty() {
            entry["paths"] = json!(paths);
        }
        if !fields.is_empty() {
            entry["fields"] = json!(fields);
        }
        self.entries.push(entry);
    }

    fn check_mock_preload(&mut self, spec: &Value) {
        if spec["mockPreload"].as_str().is_none_or(str::is_empty)
            || spec["host"].as_str() == Some("nitro")
        {
            return;
        }
        let host = spec["host"].as_str().unwrap_or("vite");
        self.add(
            "unreusable-mock-preload",
            format!(
                "Configured mockPreload is only executed by host \"nitro\" and cannot be reused on host \"{host}\"."
            ),
            &[],
            &["mockPreload"],
        );
    }

    /// The surface has no compiler, so its configuration cannot produce typed mocks.
    fn explain_missing_compiler(&mut self, spec: &Value, gaps: &MockGaps) {
        let surface_id = dui_core::surface::resolve_surface_id(spec);
        let fields: Vec<&str> = ["tsconfig", "sources", "sourceDirs", "additionalScopes"]
            .into_iter()
            .filter(|field| spec.get(field).is_some_and(|v| !v.is_null()))
            .collect();
        let configured = fields.join(", ");
        if !gaps.required.is_empty() {
            let paths: Vec<String> = gaps.required.iter().cloned().collect();
            let config_note = if fields.is_empty() {
                String::new()
            } else {
                format!(
                    " Compiler configuration ({configured}) from dui.json cannot be reused on this surface."
                )
            };
            self.add(
                "compiler-mocks-unavailable",
                format!(
                    "Typed API auto-mocks are unavailable on surface \"{surface_id}\" (compiler: none); required request(s) {} have no configured mockResponses or csvMocks.{config_note} Supply explicit mockResponses or csvMocks in dui.json, or capture the Vite TypeScript project directly with `dui map PROJECT --capture`.",
                    paths.join(", ")
                ),
                &paths,
                &fields,
            );
        } else if !fields.is_empty() {
            self.add(
                "unreusable-compiler-config",
                format!(
                    "Compiler configuration ({configured}) from dui.json cannot be reused on surface \"{surface_id}\" (compiler: none); typed API auto-mocks will not be generated. Supply explicit mockResponses or csvMocks in dui.json if screens require API data."
                ),
                &[],
                &fields,
            );
        }
    }

    /// The compiler ran on no files, so it saw no response types.
    fn explain_empty_sources(&mut self, spec: &Value, gaps: &MockGaps) {
        let empty_sources = spec["sources"].as_array().is_some_and(Vec::is_empty);
        let source_dirs = spec["sourceDirs"]
            .as_array()
            .is_some_and(|dirs| !dirs.is_empty());
        let paths: Vec<String> = gaps.required.union(&gaps.failed).cloned().collect();
        if paths.is_empty() && !empty_sources && !source_dirs {
            return;
        }
        let field = if empty_sources {
            "sources"
        } else if source_dirs {
            "sourceDirs"
        } else {
            "tsconfig"
        };
        let target_note = if paths.is_empty() {
            String::new()
        } else {
            format!(" for {}", paths.join(", "))
        };
        self.add(
            "empty-source-files",
            format!(
                "TypeScript analysis resolved 0 source files (from {field}), so no typed API mocks were generated{target_note}. Remove empty sources/sourceDirs or adjust tsconfig, or supply explicit mockResponses in dui.json."
            ),
            &paths,
            &[field],
        );
    }

    fn explain_missing_mocks(&mut self, gaps: &MockGaps) {
        if !gaps.unresolved.is_empty() {
            let paths: Vec<String> = gaps.unresolved.iter().cloned().collect();
            self.add(
                "unresolved-auto-mock",
                format!(
                    "Compiler detected API response contract(s) for {} but could not generate deterministic mock response(s) (autoMocks.unresolved); provide explicit mockResponses in dui.json.",
                    paths.join(", ")
                ),
                &paths,
                &[],
            );
        }
        let missing: Vec<String> = gaps
            .required
            .difference(&gaps.unresolved)
            .cloned()
            .collect();
        if !missing.is_empty() {
            self.add(
                "missing-mock-input",
                format!(
                    "Required request(s) {} have no configured mockResponses or csvMocks and no generated typed API mock in autoMocks.generated; annotate the static fetch response type or provide mockResponses in dui.json.",
                    missing.join(", ")
                ),
                &missing,
                &[],
            );
        }
    }

    /// Names the failed requests that no other entry explains.
    fn explain_failed_requests(&mut self, gaps: &MockGaps) {
        let remaining: Vec<String> = gaps.failed.difference(&self.named_paths).cloned().collect();
        if !remaining.is_empty() {
            self.add(
                "unmocked-api-error",
                format!(
                    "Unverified capture observed failed API request(s) {} with no mock input configured; supply mockResponses in dui.json or configure apiMode: \"live\"/\"hybrid\".",
                    remaining.join(", ")
                ),
                &remaining,
                &[],
            );
        }
    }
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

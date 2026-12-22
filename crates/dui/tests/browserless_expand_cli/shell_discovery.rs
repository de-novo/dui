//! Finding the built HTML of a screen.

use crate::expanded::expanded_text_by_id;
use crate::route_fixture::{
    run_expand_component, run_expand_screen, write_route_inventory_shell_fixture,
};
use serde_json::Value;
use std::fs;

#[test]
fn shell_discovery_locates_nested_declared_output_path_and_builder_schema_subdir() {
    let directory = tempfile::tempdir().expect("tempdir");
    let angular_json = r#"{
  "version": 1,
  "projects": {
    "nested-client": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "builder": "@example/builder:app",
          "options": {
            "outputPath": "dist/nested-client",
            "index": "src/index.html"
          }
        }
      }
    }
  }
}"#;
    let module_js = r#"
window.addEventListener('hashchange', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const outlet = document.createElement('router-outlet');
const view = document.createElement('section');
view.id = 'tables-view';
const route = window.location.hash.replace(/^#/, '') || window.location.pathname;
view.textContent = `rendered:${route}`;
host.appendChild(outlet);
host.appendChild(view);
"#;
    let project = write_route_inventory_shell_fixture(
        directory.path(),
        angular_json,
        Some("dist/nested-client/web-out/index.html"),
        module_js,
        &[(
            "/components/tables",
            "src/app/tables.component.ts",
            "TablesComponent",
        )],
        "./",
    );
    // Provide the declared builder's own schema (no hardcoded "browser" directory name).
    let builder_dir = project.join("node_modules/@example/builder");
    fs::create_dir_all(&builder_dir).expect("builder dir");
    fs::write(
        builder_dir.join("package.json"),
        r#"{"name":"@example/builder","builders":"builders.json"}"#,
    )
    .expect("builder package.json");
    fs::write(
        builder_dir.join("builders.json"),
        r#"{"builders":{"app":{"schema":"./schema.json"}}}"#,
    )
    .expect("builders.json");
    fs::write(
        builder_dir.join("schema.json"),
        r#"{"properties":{"outputPath":{"oneOf":[{"type":"object","properties":{"base":{"type":"string"},"browser":{"type":"string","default":"web-out"}}},{"type":"string"}]}}}"#,
    )
    .expect("schema.json");

    let out = directory.path().join("nested-out.json");
    let report_path = directory.path().join("nested-report.json");
    let (response, stderr) = run_expand_component(
        &directory.path().join("model/source-model.json"),
        "src/app/tables.component.ts#TablesComponent",
        &out,
        &[
            "--execute",
            "--execute-root",
            project.join("dist").to_str().expect("dist path"),
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(
            &expanded,
            "src/app/tables.component.ts#TablesComponent",
            "tables-view"
        )
        .as_deref(),
        Some("rendered:/components/tables"),
        "{expanded}"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(
        report["shellDiscovery"]["selected"]["html"],
        "dist/nested-client/web-out/index.html"
    );
    assert_eq!(
        report["routeProvenance"]["expectedRoute"],
        "/components/tables"
    );
    assert_eq!(
        report["routeProvenance"]["settledRoute"],
        "/components/tables"
    );
    assert_eq!(report["routeProvenance"]["routingMode"], "hash");
    assert_eq!(report["routing"]["hashchangeListeners"], 1);
}

#[test]
fn shared_screen_component_executes_once_per_route_and_component_only_fails_closed() {
    let directory = tempfile::tempdir().expect("tempdir");
    let angular_json = r#"{
  "version": 1,
  "projects": {
    "app": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "options": {
            "outputPath": { "base": "dist/app", "browser": "client" },
            "index": "src/index.html"
          }
        }
      }
    }
  }
}"#;
    let shared_js = r#"
window.addEventListener('popstate', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const outlet = document.createElement('router-outlet');
const view = document.createElement('section');
view.id = 'shared-route-view';
view.textContent = `route:${window.location.pathname}`;
host.appendChild(outlet);
host.appendChild(view);
"#;
    write_route_inventory_shell_fixture(
        directory.path(),
        angular_json,
        Some("dist/app/client/index.html"),
        shared_js,
        &[
            ("/alpha", "src/app/shared.component.ts", "SharedComponent"),
            ("/beta", "src/app/shared.component.ts", "SharedComponent"),
        ],
        "/",
    );
    let model_path = directory.path().join("model/source-model.json");
    let component = "src/app/shared.component.ts#SharedComponent";

    for route in ["/alpha", "/beta"] {
        let out = directory
            .path()
            .join(format!("shared-{}.json", route.trim_start_matches('/')));
        let report_path = directory.path().join(format!(
            "shared-{}.execution.json",
            route.trim_start_matches('/')
        ));
        let (response, stderr) = run_expand_component(
            &model_path,
            component,
            &out,
            &[
                "--execute",
                "--execute-route",
                route,
                "--execution-report",
                report_path.to_str().expect("report path"),
            ],
        );
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        assert_eq!(response["execution"]["status"], "executed", "{response}");
        let expanded = fs::read_to_string(&out).expect("expanded json");
        let expected_text = format!("route:{route}");
        assert_eq!(
            expanded_text_by_id(&expanded, component, "shared-route-view").as_deref(),
            Some(expected_text.as_str()),
            "{expanded}"
        );
        let report: Value =
            serde_json::from_slice(&fs::read(&report_path).expect("execution report"))
                .expect("report json");
        assert_eq!(report["routeProvenance"]["expectedRoute"], route);
        assert_eq!(report["routeProvenance"]["settledRoute"], route);
    }

    let screen_out = directory.path().join("shared-screen-beta.json");
    let (screen_response, screen_stderr) =
        run_expand_screen(&model_path, "route:/beta", &screen_out, &["--execute"]);
    assert_eq!(
        screen_response["status"], "ok",
        "{screen_stderr} {screen_response}"
    );
    assert_eq!(
        screen_response["execution"]["status"], "executed",
        "{screen_response}"
    );
    let screen_expanded = fs::read_to_string(&screen_out).expect("screen expanded json");
    assert_eq!(
        expanded_text_by_id(&screen_expanded, component, "shared-route-view").as_deref(),
        Some("route:/beta"),
        "{screen_expanded}"
    );

    let closed_out = directory.path().join("shared-component-only.json");
    let (closed_response, closed_stderr) =
        run_expand_component(&model_path, component, &closed_out, &["--execute"]);
    assert_eq!(
        closed_response["status"], "ok",
        "{closed_stderr} {closed_response}"
    );
    assert_eq!(
        closed_response["execution"]["status"], "execution-failed",
        "{closed_response}"
    );
    let reason = closed_response["execution"]["reason"]
        .as_str()
        .unwrap_or_default();
    assert!(
        reason.contains("execution-input-missing")
            && reason.contains("screen of 2 routes")
            && reason.contains("/alpha")
            && reason.contains("/beta"),
        "component-only execution must fail closed with both routes: {reason}"
    );
}

#[test]
fn observed_routing_mode_distinguishes_hash_path_and_unresolved_builds() {
    let angular_json = r#"{
  "version": 1,
  "projects": {
    "app": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "options": {
            "outputPath": { "base": "dist/app", "browser": "client" },
            "index": "src/index.html"
          }
        }
      }
    }
  }
}"#;

    // 1. Path-routed build: registers popstate, resolves relative scripts via <base href="/">.
    let path_dir = tempfile::tempdir().expect("path tempdir");
    let path_js = r#"
window.addEventListener('popstate', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const view = document.createElement('main');
view.id = 'route-view';
view.textContent = `path:${window.location.pathname}`;
host.appendChild(view);
"#;
    write_route_inventory_shell_fixture(
        path_dir.path(),
        angular_json,
        Some("dist/app/client/index.html"),
        path_js,
        &[(
            "/section/page",
            "src/app/page.component.ts",
            "PageComponent",
        )],
        "/",
    );
    let path_out = path_dir.path().join("path-out.json");
    let path_report = path_dir.path().join("path-report.json");
    let (path_res, path_err) = run_expand_component(
        &path_dir.path().join("model/source-model.json"),
        "src/app/page.component.ts#PageComponent",
        &path_out,
        &[
            "--execute",
            "--execution-report",
            path_report.to_str().expect("path report"),
        ],
    );
    assert_eq!(path_res["status"], "ok", "{path_err} {path_res}");
    assert_eq!(path_res["execution"]["status"], "executed", "{path_res}");
    let path_expanded = fs::read_to_string(&path_out).expect("path expanded");
    assert_eq!(
        expanded_text_by_id(
            &path_expanded,
            "src/app/page.component.ts#PageComponent",
            "route-view"
        )
        .as_deref(),
        Some("path:/section/page")
    );
    let path_rep: Value =
        serde_json::from_slice(&fs::read(&path_report).expect("path report")).expect("report");
    assert_eq!(path_rep["routeProvenance"]["routingMode"], "path");
    assert_eq!(path_rep["routing"]["observedMode"], "path");
    assert_eq!(path_rep["routing"]["popstateListeners"], 1);
    assert_eq!(path_rep["routing"]["hashchangeListeners"], 0);

    // 2. Hash-routed build: registers hashchange, relative <base href="./">.
    let hash_dir = tempfile::tempdir().expect("hash tempdir");
    let hash_js = r#"
window.addEventListener('hashchange', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const view = document.createElement('main');
view.id = 'route-view';
view.textContent = `hash:${window.location.hash}`;
host.appendChild(view);
"#;
    write_route_inventory_shell_fixture(
        hash_dir.path(),
        angular_json,
        Some("dist/app/client/index.html"),
        hash_js,
        &[(
            "/section/page",
            "src/app/page.component.ts",
            "PageComponent",
        )],
        "./",
    );
    let hash_out = hash_dir.path().join("hash-out.json");
    let hash_report = hash_dir.path().join("hash-report.json");
    let (hash_res, hash_err) = run_expand_component(
        &hash_dir.path().join("model/source-model.json"),
        "src/app/page.component.ts#PageComponent",
        &hash_out,
        &[
            "--execute",
            "--execution-report",
            hash_report.to_str().expect("hash report"),
        ],
    );
    assert_eq!(hash_res["status"], "ok", "{hash_err} {hash_res}");
    assert_eq!(hash_res["execution"]["status"], "executed", "{hash_res}");
    let hash_expanded = fs::read_to_string(&hash_out).expect("hash expanded");
    assert_eq!(
        expanded_text_by_id(
            &hash_expanded,
            "src/app/page.component.ts#PageComponent",
            "route-view"
        )
        .as_deref(),
        Some("hash:#/section/page")
    );
    let hash_rep: Value =
        serde_json::from_slice(&fs::read(&hash_report).expect("hash report")).expect("report");
    assert_eq!(hash_rep["routeProvenance"]["routingMode"], "hash");
    assert_eq!(hash_rep["routing"]["observedMode"], "hash");
    assert_eq!(hash_rep["routing"]["hashchangeListeners"], 1);

    // 3. Unresolved routing mode: registers neither hashchange nor popstate on a relative-base
    // multi-segment route -> never guesses `#/`, reports routing mode as unresolved.
    let unresolved_dir = tempfile::tempdir().expect("unresolved tempdir");
    let unresolved_js = r#"
const host = document.querySelector('app-root');
host.replaceChildren();
const view = document.createElement('main');
view.textContent = 'no router evidence';
host.appendChild(view);
"#;
    write_route_inventory_shell_fixture(
        unresolved_dir.path(),
        angular_json,
        Some("dist/app/client/index.html"),
        unresolved_js,
        &[(
            "/section/page",
            "src/app/page.component.ts",
            "PageComponent",
        )],
        "./",
    );
    let unresolved_out = unresolved_dir.path().join("unresolved-out.json");
    let (unresolved_res, unresolved_err) = run_expand_component(
        &unresolved_dir.path().join("model/source-model.json"),
        "src/app/page.component.ts#PageComponent",
        &unresolved_out,
        &["--execute"],
    );
    assert_eq!(
        unresolved_res["status"], "ok",
        "{unresolved_err} {unresolved_res}"
    );
    assert_eq!(
        unresolved_res["execution"]["status"], "execution-failed",
        "must not guess hash routing without DOM evidence: {unresolved_res}"
    );
    assert!(
        unresolved_res["execution"]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("execution-routing-unresolved")),
        "expected explicit unresolved routing mode reason, got: {}",
        unresolved_res["execution"]["reason"]
    );
}

#[test]
fn shell_discovery_reports_explicit_reason_when_declared_shell_is_missing() {
    let directory = tempfile::tempdir().expect("tempdir");
    let angular_json = r#"{
  "version": 1,
  "projects": {
    "missing-app": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "options": {
            "outputPath": {
              "base": "dist/missing-app",
              "browser": "client-out"
            },
            "index": "src/index.html"
          }
        }
      }
    }
  }
}"#;
    let project = write_route_inventory_shell_fixture(
        directory.path(),
        angular_json,
        None,
        "",
        &[(
            "/overview",
            "src/app/overview.component.ts",
            "OverviewComponent",
        )],
        "/",
    );
    // Place an unrelated stray HTML file inside dist/ to prove dui does NOT walk and guess.
    fs::create_dir_all(project.join("dist/stray-other")).expect("stray dir");
    fs::write(
        project.join("dist/stray-other/index.html"),
        "<!doctype html><html><body><div id='stray'>wrong</div></body></html>",
    )
    .expect("stray html");

    let out = directory.path().join("missing-out.json");
    let (response, stderr) = run_expand_component(
        &directory.path().join("model/source-model.json"),
        "src/app/overview.component.ts#OverviewComponent",
        &out,
        &[
            "--execute",
            "--execute-root",
            project.join("dist").to_str().expect("dist path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("execution-input-missing")
            && reason.contains("dist/missing-app/client-out/index.html"),
        "expected explicit missing declared shell reason, got: {reason}"
    );
}

#[test]
fn shell_discovery_selects_deterministically_from_multiple_declared_shells_and_reports_choice() {
    let directory = tempfile::tempdir().expect("tempdir");
    let angular_json = r#"{
  "version": 1,
  "defaultProject": "beta-app",
  "projects": {
    "alpha-app": {
      "projectType": "application",
      "root": "projects/alpha",
      "architect": {
        "build": {
          "options": {
            "outputPath": {
              "base": "dist/alpha-app",
              "browser": "out"
            },
            "index": "src/index.html"
          }
        }
      }
    },
    "beta-app": {
      "projectType": "application",
      "root": "projects/beta",
      "architect": {
        "build": {
          "options": {
            "outputPath": {
              "base": "dist/beta-app",
              "browser": "out"
            },
            "index": "src/index.html"
          }
        }
      }
    }
  }
}"#;
    let beta_js = r#"
window.addEventListener('popstate', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const view = document.createElement('section');
view.id = 'selected-shell';
view.textContent = 'from-beta-default';
host.appendChild(view);
"#;
    let project = write_route_inventory_shell_fixture(
        directory.path(),
        angular_json,
        Some("dist/beta-app/out/index.html"),
        beta_js,
        &[("/home", "src/app/home.component.ts", "HomeComponent")],
        "/",
    );
    // Also populate alpha-app's declared shell so both shells exist.
    fs::create_dir_all(project.join("dist/alpha-app/out")).expect("alpha dir");
    fs::write(
        project.join("dist/alpha-app/out/main.js"),
        r#"window.addEventListener('popstate', () => {}); const host = document.querySelector('app-root'); host.replaceChildren(); const v = document.createElement('section'); v.id = 'selected-shell'; v.textContent = 'from-alpha'; host.appendChild(v);"#,
    )
    .expect("alpha js");
    fs::write(
        project.join("dist/alpha-app/out/index.html"),
        r#"<!doctype html><html><head><base href="/"></head><body><app-root>Loading...</app-root><script type="module" src="main.js"></script></body></html>"#,
    )
    .expect("alpha html");

    let out = directory.path().join("multi-out.json");
    let report_path = directory.path().join("multi-report.json");
    let (response, stderr) = run_expand_component(
        &directory.path().join("model/source-model.json"),
        "src/app/home.component.ts#HomeComponent",
        &out,
        &[
            "--execute",
            "--execute-root",
            project.join("dist").to_str().expect("dist path"),
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(
            &expanded,
            "src/app/home.component.ts#HomeComponent",
            "selected-shell"
        )
        .as_deref(),
        Some("from-beta-default"),
        "{expanded}"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["shellDiscovery"]["declaredCount"], 2);
    assert_eq!(report["shellDiscovery"]["reason"], "default-project");
    assert_eq!(report["shellDiscovery"]["selected"]["project"], "beta-app");
    assert_eq!(
        report["shellDiscovery"]["selected"]["html"],
        "dist/beta-app/out/index.html"
    );
    let expanded_val: Value = serde_json::from_str(&expanded).expect("expanded value");
    assert!(
        expanded_val["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|diag| diag["code"] == "browserless-shell-selection"),
        "expected browserless-shell-selection diagnostic: {expanded_val}"
    );
}

//! Redirects a page makes, as edges between screens.

use crate::expanded::expanded_text_by_id;
use crate::route_fixture::{
    compiler_session_read, compiler_session_write, patch_session_model, patch_session_writes,
    run_expand_component, run_expand_screen, write_route_inventory_shell_fixture,
    writer_shape_value,
};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// #915: a route the router configuration declares as a redirect is an edge, not a screen.
/// A request for the redirect source that settles at the declared target proves the target
/// screen; an undeclared navigation (a gate) and a declared redirect that settles elsewhere
/// stay rejected; a cyclic chain stays unknown with a reason.
#[test]
fn declared_redirect_executes_as_its_target_and_undeclared_redirect_stays_rejected() {
    let angular_json = r#"{
  "version": 1,
  "projects": {
    "app": {
      "projectType": "application",
      "root": "",
      "architect": {"build": {"options": {"outputPath": {"base": "dist/app", "browser": "client"}, "index": "src/index.html"}}}
    }
  }
}"#;
    // The app's own navigation: declared redirects and an undeclared gate look the same at
    // run time. Only the model's declared edges decide which one proves a screen.
    let module_js = r#"
const navigations = {'/': '/dashboard', '/start': '/dashboard', '/gate': '/login', '/old': '/login'};
const next = navigations[window.location.pathname];
if (next) history.replaceState(null, '', next);
const host = document.querySelector('app-root');
host.replaceChildren();
const outlet = document.createElement('router-outlet');
const view = document.createElement('section');
view.id = 'routed-view';
view.textContent = `rendered:${window.location.pathname}`;
host.appendChild(outlet);
host.appendChild(view);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    write_route_inventory_shell_fixture(
        directory.path(),
        angular_json,
        Some("dist/app/client/index.html"),
        module_js,
        &[
            (
                "/dashboard",
                "src/app/dashboard.component.ts",
                "DashboardComponent",
            ),
            ("/gate", "src/app/gate.component.ts", "GateComponent"),
        ],
        "./",
    );
    let model_path = directory.path().join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("model")).expect("model json");
    let location = serde_json::json!({"file": "src/app/dashboard.component.ts", "line": 1, "column": 1, "start": 0, "end": 0});
    let edge = |from: &str, to: &str| {
        serde_json::json!({
            "id": format!("redirect:{from}"),
            "from": from,
            "to": {"kind": "route", "route": to},
            "origin": "syntax",
            "evidence": "fixture route record redirect field",
            "location": location,
        })
    };
    model["redirectEdges"] = serde_json::json!([
        edge("/", "/dashboard"),
        edge("/loop-a", "/loop-b"),
        edge("/loop-b", "/loop-a"),
        edge("/old", "/dashboard"),
        edge("/start", "/"),
    ]);
    fs::write(
        &model_path,
        serde_json::to_vec_pretty(&model).expect("model"),
    )
    .expect("write");
    let dashboard = "src/app/dashboard.component.ts#DashboardComponent";

    // A declared redirect, requested by its edge id, executes as its target screen.
    let out = directory.path().join("redirect-root.json");
    let (response, stderr) = run_expand_screen(&model_path, "redirect:/", &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert_eq!(
        expanded_text_by_id(&expanded, dashboard, "routed-view").as_deref(),
        Some("rendered:/dashboard"),
        "{expanded}"
    );
    assert!(
        expanded.contains("declared redirect / → /dashboard proven"),
        "redirect provenance is recorded: {expanded}"
    );

    // A chain of two declared redirects resolves to the final screen.
    let out = directory.path().join("redirect-chain.json");
    let (response, stderr) = run_expand_component(
        &model_path,
        dashboard,
        &out,
        &["--execute", "--execute-route", "/start"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    assert!(
        fs::read_to_string(&out)
            .expect("expanded")
            .contains("declared redirect /start → / → /dashboard proven"),
    );

    // An undeclared navigation (a gate to another route) still fails closed.
    let out = directory.path().join("gate.json");
    let (response, stderr) = run_expand_component(
        &model_path,
        "src/app/gate.component.ts#GateComponent",
        &out,
        &["--execute", "--execute-route", "/gate"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(
                |reason| reason.contains("execution-route-mismatch") && reason.contains("/login")
            ),
        "{response}"
    );

    // A declared redirect whose request settles somewhere other than its target is rejected.
    let out = directory.path().join("old.json");
    let (response, stderr) = run_expand_screen(&model_path, "redirect:/old", &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );

    // A cycle stays unknown with a reason; nothing is executed.
    let out = directory.path().join("loop.json");
    let (response, stderr) =
        run_expand_screen(&model_path, "redirect:/loop-a", &out, &["--execute"]);
    assert_ne!(response["status"], "ok", "{stderr} {response}");
    assert!(
        format!("{stderr} {response}").contains("declared redirects form a cycle"),
        "{stderr} {response}"
    );
}

/// #1015 fixture: a neutral two-route shell whose client module navigates at run time.
/// `routes` are `(route, export name)` pairs in one synthetic source file; `states` is the
/// `states` object of a sibling `source-inputs.json` archive. No framework or router names:
/// the navigation is only the executed settled URL.
fn write_observed_redirect_fixture(
    root: &Path,
    module_js: &str,
    routes: &[(&str, &str)],
    states: Value,
) -> PathBuf {
    let project = root.join("project");
    let dist = project.join("dist");
    fs::create_dir_all(&dist).expect("dist");
    fs::write(dist.join("main.js"), module_js).expect("main.js");
    fs::write(
        dist.join("index.html"),
        r#"<!doctype html><html><head><meta charset="utf-8"><script type="module" src="./main.js"></script></head><body><div id="app">loading</div></body></html>"#,
    )
    .expect("index.html");
    fs::create_dir_all(project.join("src")).expect("src");
    fs::write(
        project.join("src/routes.ts"),
        "export const fixture = true;\n",
    )
    .expect("source");
    let loc =
        serde_json::json!({"file": "src/routes.ts", "line": 1, "column": 1, "start": 0, "end": 1});
    let mut screens = Vec::new();
    let mut components = Vec::new();
    for (route, export_name) in routes {
        let comp_id = format!("src/routes.ts#{export_name}");
        screens.push(serde_json::json!({
            "id": format!("route:{route}"),
            "name": export_name,
            "route": route,
            "component": comp_id,
            "origin": "syntax",
            "location": loc,
        }));
        components.push(serde_json::json!({
            "id": comp_id,
            "name": export_name,
            "location": loc,
            "slots": [],
            "root": {
                "kind": "placeholder",
                "id": format!("{comp_id}@0"),
                "reason": "route evidence",
                "location": loc
            }
        }));
    }
    components.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let model_dir = root.join("model");
    fs::create_dir_all(&model_dir).expect("model dir");
    let model = serde_json::json!({
        "schemaVersion": 1,
        "extractor": {"name": "fixture", "version": "1"},
        "files": [{"path": "src/routes.ts", "language": "typescript", "sha256": "0".repeat(64)}],
        "screens": screens,
        "components": components,
        "diagnostics": []
    });
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec_pretty(&model).expect("model json"),
    )
    .expect("source-model.json");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("snapshot.json");
    let inputs = serde_json::json!({
        "defaultState": "default",
        "states": states,
    });
    fs::write(
        model_dir.join("source-inputs.json"),
        serde_json::to_vec_pretty(&inputs).expect("inputs json"),
    )
    .expect("source-inputs.json");
    model_dir.join("source-model.json")
}

fn run_observed_redirect_expand(
    model_path: &Path,
    screen: &str,
    root: &Path,
    out_name: &str,
) -> (Value, Value, Value, String) {
    let project = model_path
        .parent()
        .and_then(|model| model.parent())
        .expect("fixture root")
        .join("project");
    let out = root.join(format!("{out_name}.json"));
    let report = root.join(format!("{out_name}.report.json"));
    let (response, stderr) = run_expand_screen(
        model_path,
        screen,
        &out,
        &[
            "--execute",
            "--execute-root",
            project.join("dist").to_str().expect("dist path"),
            "--execute-html",
            project.join("dist/index.html").to_str().expect("html path"),
            "--execution-report",
            report.to_str().expect("report path"),
        ],
    );
    let expanded: Value = serde_json::from_slice(&fs::read(&out).expect("expanded output"))
        .expect("expanded output json");
    let report: Value = serde_json::from_slice(&fs::read(&report).expect("execution report"))
        .expect("execution report json");
    (response, expanded, report, stderr)
}

#[test]
fn archive_default_navigation_keeps_requested_route_and_proves_its_destination() {
    let directory = tempfile::tempdir().expect("tempdir");
    let path = write_observed_redirect_fixture(
        directory.path(),
        r#"
const requested = location.pathname;
if (requested === '/private') history.replaceState(null, '', '/login?redirect=/private');
if (requested === '/unknown') history.replaceState(null, '', '/missing');
const main = document.createElement('main');
main.textContent = 'request ' + requested + ' landed on ' + location.pathname;
document.body.replaceChildren(main);
"#,
        &[
            ("/login", "Login"),
            ("/private", "Private"),
            ("/unknown", "Unknown"),
        ],
        serde_json::json!({"default":{"environment":{}}}),
    );
    let out = directory.path().join("archive.json");
    let result = Command::new(env!("CARGO_BIN_EXE_dui"))
        .args(["expand", "--all-screens"])
        .arg(path)
        .args(["--width", "390", "--height", "844", "--out"])
        .arg(&out)
        .arg("--execute")
        .output()
        .expect("archive");
    assert!(result.status.success(), "{result:?}");
    let summary: Value = serde_json::from_slice(&result.stdout).expect("summary");
    assert_eq!(summary["execution"]["executed"], 2, "{summary}");
    assert_eq!(summary["execution"]["staticFallback"], 1);
    let archive: Value =
        serde_json::from_slice(&fs::read(out).expect("archive bytes")).expect("model");
    assert_eq!(archive["screens"].as_array().expect("screens").len(), 3);
    let private = archive["components"]
        .as_array()
        .expect("components")
        .iter()
        .find(|c| c["id"] == "src/routes.ts#Private")
        .expect("requested component");
    assert!(
        private["root"]
            .to_string()
            .contains("request /private landed on /login")
    );
    assert!(
        archive["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|d| d["code"] == "browserless-route-navigation"
                && d["message"] == "route:/private: default state settled at /login")
    );
    assert!(
        archive
            .get("redirectEdges")
            .is_none_or(|v| v.as_array().is_some_and(Vec::is_empty))
    );
}

fn observed_states_fixture() -> Value {
    serde_json::json!({
        "default": {"environment": {}},
        "mock:session": {"environment": {}, "execution": {"storage": {"session": "present"}}},
    })
}

fn observed_redirect_states(report: &Value) -> &Value {
    &report["observedRedirect"]["states"]
}

/// #1015: unconditional run-time navigation. The default state and the applicable mock
/// state both settle at the same concrete target, so the source becomes a redirect edge
/// with `evidence: "observed-all-states"` and stops being a screen.
#[test]
fn observed_redirect_unconditional_navigation_becomes_edge() {
    let module_js = r#"
if (window.location.pathname === '/') history.replaceState(null, '', '/home');
document.body.replaceChildren();
const main = document.createElement('main');
main.id = 'view';
main.textContent = 'rendered:' + window.location.pathname;
document.body.appendChild(main);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    let model_path = write_observed_redirect_fixture(
        directory.path(),
        module_js,
        &[("/", "Start"), ("/home", "Home")],
        observed_states_fixture(),
    );
    let (response, expanded, report, stderr) =
        run_observed_redirect_expand(&model_path, "route:/", directory.path(), "unconditional");
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let observed = &report["observedRedirect"];
    assert_eq!(observed["status"], "proven", "{observed}");
    assert_eq!(observed["evidence"], "observed-all-states", "{observed}");
    assert_eq!(observed["targetRoute"], "/home", "{observed}");
    let states = observed_redirect_states(&report)
        .as_array()
        .expect("per-state runs");
    assert_eq!(states.len(), 2, "{states:?}");
    assert_eq!(states[0]["state"], "default", "{states:?}");
    assert_eq!(states[1]["state"], "mock:session", "{states:?}");
    for state in states {
        assert_eq!(state["outcome"], "navigated", "{state}");
        assert_eq!(state["settledRoute"], "/home", "{state}");
    }

    let screens = expanded["screens"].as_array().expect("screens");
    assert!(
        !screens.iter().any(|screen| screen["id"] == "route:/"),
        "the source stops being a screen: {screens:?}"
    );
    assert!(
        screens.iter().any(|screen| screen["id"] == "route:/home"),
        "the target screen remains: {screens:?}"
    );
    let edges = expanded["redirectEdges"]
        .as_array()
        .expect("redirect edges");
    assert_eq!(edges.len(), 1, "{edges:?}");
    assert_eq!(edges[0]["id"], "redirect:/", "{edges:?}");
    assert_eq!(edges[0]["from"], "/", "{edges:?}");
    assert_eq!(
        edges[0]["to"],
        serde_json::json!({"kind": "route", "route": "/home"}),
        "{edges:?}"
    );
    assert_eq!(edges[0]["evidence"], "observed-all-states", "{edges:?}");
    assert_eq!(
        edges[0]["location"]["file"], "src/routes.ts",
        "the edge location is the source route component: {edges:?}"
    );

    let expanded_text =
        fs::read_to_string(directory.path().join("unconditional.json")).expect("expanded text");
    assert!(
        expanded_text.contains("observed redirect / → /home proven"),
        "the redirect proof is reported: {expanded_text}"
    );
    assert_eq!(
        report.pointer("/metrics/routeRedirect/kind"),
        Some(&serde_json::json!("observed-redirect")),
        "the execution report distinguishes the observed proof"
    );
}

/// #1015: a state-dependent navigation (a gate). The default state leaves the route but
/// the mock state stays, so no edge is recorded, the route stays a screen, and each
/// state's settled route is reported for that state.
#[test]
fn observed_redirect_state_dependent_gate_stays_screen() {
    let module_js = r#"
if (window.location.pathname === '/gate' && !localStorage.getItem('session')) {
  history.replaceState(null, '', '/login');
}
document.body.replaceChildren();
const main = document.createElement('main');
main.id = 'view';
main.textContent = 'rendered:' + window.location.pathname;
document.body.appendChild(main);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    let model_path = write_observed_redirect_fixture(
        directory.path(),
        module_js,
        &[("/gate", "Gate"), ("/login", "Login")],
        observed_states_fixture(),
    );
    let (response, expanded, report, stderr) =
        run_observed_redirect_expand(&model_path, "route:/gate", directory.path(), "gate");
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    // The gate is proven as a screen under the seeded session state: execution succeeds,
    // and the all-states report explains why no edge exists.
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let observed = &report["observedRedirect"];
    assert_eq!(observed["status"], "rejected", "{observed}");
    assert_eq!(observed["reason"], "states-disagree", "{observed}");
    assert!(
        observed.get("evidence").is_none(),
        "a rejected proof records no evidence: {observed}"
    );
    let states = observed_redirect_states(&report)
        .as_array()
        .expect("per-state runs");
    assert_eq!(states.len(), 3, "{states:?}");
    assert_eq!(states[0]["state"], "default", "{states:?}");
    assert_eq!(states[0]["outcome"], "navigated", "{states:?}");
    assert_eq!(states[0]["settledRoute"], "/login", "{states:?}");
    assert_eq!(
        states[1]["state"], "mock:authenticated-session",
        "{states:?}"
    );
    assert_eq!(states[1]["outcome"], "stayed", "{states:?}");
    assert_eq!(states[1]["settledRoute"], "/gate", "{states:?}");
    assert_eq!(states[2]["state"], "mock:session", "{states:?}");
    assert_eq!(states[2]["outcome"], "stayed", "{states:?}");
    assert_eq!(states[2]["settledRoute"], "/gate", "{states:?}");

    let screens = expanded["screens"].as_array().expect("screens");
    assert!(
        screens.iter().any(|screen| screen["id"] == "route:/gate"),
        "the gate stays a screen: {screens:?}"
    );
    assert!(
        expanded["redirectEdges"].is_null()
            || expanded["redirectEdges"]
                .as_array()
                .is_some_and(|edges| edges.is_empty()),
        "no redirect edge is recorded: {}",
        expanded["redirectEdges"]
    );
}

/// #1015: a route whose deterministic state set has a single runnable state cannot prove
/// an edge. The route stays unproven with that reason.
#[test]
fn observed_redirect_single_state_cannot_prove_edge() {
    let module_js = r#"
if (window.location.pathname === '/') history.replaceState(null, '', '/home');
document.body.replaceChildren();
const main = document.createElement('main');
main.id = 'view';
main.textContent = 'rendered:' + window.location.pathname;
document.body.appendChild(main);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    let model_path = write_observed_redirect_fixture(
        directory.path(),
        module_js,
        &[("/", "Start"), ("/home", "Home")],
        serde_json::json!({"default": {"environment": {}}}),
    );
    let (response, expanded, report, stderr) =
        run_observed_redirect_expand(&model_path, "route:/", directory.path(), "single");
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );

    let observed = &report["observedRedirect"];
    assert_eq!(observed["status"], "rejected", "{observed}");
    assert_eq!(observed["reason"], "single-runnable-state", "{observed}");
    let states = observed_redirect_states(&report)
        .as_array()
        .expect("per-state runs");
    assert_eq!(states.len(), 1, "{states:?}");
    assert_eq!(states[0]["outcome"], "navigated", "{states:?}");

    let screens = expanded["screens"].as_array().expect("screens");
    assert!(
        screens.iter().any(|screen| screen["id"] == "route:/"),
        "the source stays a screen: {screens:?}"
    );
    assert!(
        expanded["redirectEdges"].is_null()
            || expanded["redirectEdges"]
                .as_array()
                .is_some_and(|edges| edges.is_empty()),
        "no redirect edge is recorded: {}",
        expanded["redirectEdges"]
    );
}

/// #1015: a state whose run fails before settling blocks the edge even when every
/// settling state agrees on the target.
#[test]
fn observed_redirect_state_failure_blocks_edge() {
    let module_js = r#"
if (localStorage.getItem('session')) throw new Error('state run failure');
if (window.location.pathname === '/') history.replaceState(null, '', '/home');
document.body.replaceChildren();
const main = document.createElement('main');
main.id = 'view';
main.textContent = 'rendered:' + window.location.pathname;
document.body.appendChild(main);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    let model_path = write_observed_redirect_fixture(
        directory.path(),
        module_js,
        &[("/", "Start"), ("/home", "Home")],
        observed_states_fixture(),
    );
    // The generated session seed carries a compiler writer proof so the failure
    // rejection is about the crashing state, not about unproven seed inputs.
    patch_session_model(
        directory.path(),
        serde_json::json!([compiler_session_read(
            serde_json::json!("session"),
            serde_json::json!({"kind":"string"})
        )]),
        serde_json::json!([]),
    );
    patch_session_writes(
        directory.path(),
        serde_json::json!([compiler_session_write("session", writer_shape_value())]),
    );
    let (response, expanded, report, stderr) =
        run_observed_redirect_expand(&model_path, "route:/", directory.path(), "failing");
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );

    let observed = &report["observedRedirect"];
    assert_eq!(observed["status"], "rejected", "{observed}");
    assert_eq!(
        observed["reason"], "state-failed-before-settling",
        "{observed}"
    );
    let states = observed_redirect_states(&report)
        .as_array()
        .expect("per-state runs");
    assert_eq!(states.len(), 3, "{states:?}");
    assert_eq!(states[0]["outcome"], "navigated", "{states:?}");
    assert_eq!(
        states[1]["outcome"], "failed-before-settle",
        "the failing seeded state is reported for that state: {states:?}"
    );
    assert_eq!(
        states[2]["outcome"], "failed-before-settle",
        "the failing declared state is reported for that state: {states:?}"
    );

    let screens = expanded["screens"].as_array().expect("screens");
    assert!(
        screens.iter().any(|screen| screen["id"] == "route:/"),
        "the source stays a screen: {screens:?}"
    );
    assert!(
        expanded["redirectEdges"].is_null()
            || expanded["redirectEdges"]
                .as_array()
                .is_some_and(|edges| edges.is_empty()),
        "no redirect edge is recorded: {}",
        expanded["redirectEdges"]
    );
}

/// #1015: an auth gate that accepts only a specific JSON object shape, paired with a
/// recovery seed whose shape is unproven (`runtime-observed`). Every state settling at
/// `/login` proves only that the opaque seed failed the gate — never that the redirect
/// is unconditional — so no redirect edge is recorded and the report fails closed with
/// the unproven-input reason while keeping every per-state outcome.
#[test]
fn observed_redirect_unproven_recovery_seed_blocks_edge() {
    let module_js = r#"
let session = null;
try { session = JSON.parse(localStorage.getItem('session') ?? 'null'); } catch (error) { session = null; }
const authed = !!(session && typeof session === 'object' && session.user && typeof session.user.id === 'string');
if (window.location.pathname === '/admin' && !authed) {
  history.replaceState(null, '', '/login');
}
document.body.replaceChildren();
const main = document.createElement('main');
main.id = 'view';
main.textContent = 'rendered:' + window.location.pathname;
document.body.appendChild(main);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    let model_path = write_observed_redirect_fixture(
        directory.path(),
        module_js,
        &[("/admin", "Admin"), ("/login", "Login")],
        serde_json::json!({"default": {"environment": {}}}),
    );
    let (response, expanded, report, stderr) =
        run_observed_redirect_expand(&model_path, "route:/admin", directory.path(), "unproven");
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("execution-route-mismatch")
            && reason.contains("authenticated-session-unresolved"),
        "the execution behavior stays as on main: {response}"
    );

    let observed = &report["observedRedirect"];
    assert_eq!(observed["status"], "rejected", "{observed}");
    assert_eq!(
        observed["reason"],
        "state-input-unproven: mock:authenticated-session: storage.session has no proven value shape",
        "{observed}"
    );
    assert!(
        observed.get("evidence").is_none(),
        "a rejected proof records no evidence: {observed}"
    );
    let states = observed_redirect_states(&report)
        .as_array()
        .expect("per-state runs");
    assert_eq!(states.len(), 2, "{states:?}");
    assert_eq!(states[0]["state"], "default", "{states:?}");
    assert_eq!(states[0]["outcome"], "navigated", "{states:?}");
    assert_eq!(states[0]["settledRoute"], "/login", "{states:?}");
    assert_eq!(
        states[1]["state"], "mock:authenticated-session",
        "{states:?}"
    );
    // Both states settle at the same target, yet the agreement proves nothing because
    // the seeded session value is an opaque string no shape proof backs.
    assert_eq!(states[1]["outcome"], "navigated", "{states:?}");
    assert_eq!(states[1]["settledRoute"], "/login", "{states:?}");
    assert_eq!(
        states[1]["unprovenInputs"],
        serde_json::json!(["storage.session"]),
        "{states:?}"
    );

    let screens = expanded["screens"].as_array().expect("screens");
    assert!(
        screens.iter().any(|screen| screen["id"] == "route:/admin"),
        "the source stays a screen: {screens:?}"
    );
    assert!(
        expanded["redirectEdges"].is_null()
            || expanded["redirectEdges"]
                .as_array()
                .is_some_and(|edges| edges.is_empty()),
        "no redirect edge is recorded: {}",
        expanded["redirectEdges"]
    );
}

/// #1015: the same fail-closed rule when the unproven seed arrives through a generated
/// archive state rather than the in-memory recovery candidate: a generated state counts
/// only when every seeded key carries a compiler shape proof.
#[test]
fn observed_redirect_unproven_generated_state_blocks_edge() {
    let module_js = r#"
let session = null;
try { session = JSON.parse(localStorage.getItem('session') ?? 'null'); } catch (error) { session = null; }
const authed = !!(session && typeof session === 'object' && session.user && typeof session.user.id === 'string');
if (window.location.pathname === '/admin' && !authed) {
  history.replaceState(null, '', '/login');
}
document.body.replaceChildren();
const main = document.createElement('main');
main.id = 'view';
main.textContent = 'rendered:' + window.location.pathname;
document.body.appendChild(main);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    let model_path = write_observed_redirect_fixture(
        directory.path(),
        module_js,
        &[("/admin", "Admin"), ("/login", "Login")],
        serde_json::json!({
            "default": {"environment": {}},
            "mock:authenticated-session": {
                "generated": true,
                "execution": {"storage": {"session": "mock value for session"}},
                "provenance": {"execution": {"storage": {"session": "mock: standard storage string type for key read at src/routes.ts:1"}}}
            }
        }),
    );
    let (response, expanded, report, stderr) = run_observed_redirect_expand(
        &model_path,
        "route:/admin",
        directory.path(),
        "unproven-generated",
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );

    let observed = &report["observedRedirect"];
    assert_eq!(observed["status"], "rejected", "{observed}");
    assert_eq!(
        observed["reason"],
        "state-input-unproven: mock:authenticated-session: storage.session has no proven value shape",
        "{observed}"
    );
    let states = observed_redirect_states(&report)
        .as_array()
        .expect("per-state runs");
    assert_eq!(states.len(), 2, "{states:?}");
    for state in states {
        assert_eq!(state["outcome"], "navigated", "{state}");
        assert_eq!(state["settledRoute"], "/login", "{state}");
    }
    assert_eq!(
        states[1]["unprovenInputs"],
        serde_json::json!(["storage.session"]),
        "{states:?}"
    );
    assert!(
        expanded["redirectEdges"].is_null()
            || expanded["redirectEdges"]
                .as_array()
                .is_some_and(|edges| edges.is_empty()),
        "no redirect edge is recorded: {}",
        expanded["redirectEdges"]
    );
}

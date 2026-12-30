//! Proof that the executed page is the requested route.

use crate::expanded::{expanded_text_by_id, report_json};
use crate::fixture::{run_expand, write_fixture};
use crate::remote_fixture::{
    REMOTE_RUNTIME_PRIMARY, run_expand_offline_with_home, runtime_remote_fallback_script,
    seed_remote_cache,
};
use crate::route_fixture::{
    compiler_session_write, patch_session_model, patch_session_writes, run_expand_component,
    run_session_expand, write_route_inventory_shell_fixture,
};
use serde_json::Value;
use std::{fs, path::Path};

const ANGULAR_WORKSPACE: &str = r#"{
  "version": 1,
  "projects": {
    "app": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "options": {
            "outputPath": {
              "base": "dist/app",
              "browser": "client"
            },
            "index": "src/index.html"
          }
        }
      }
    }
  }
}"#;

/// Runs the page of `/secret` with `script`, which must not be accepted because of `found`.
fn assert_secret_route_is_rejected(script: &str, found: &str) {
    let dir = tempfile::tempdir().expect("tempdir");
    write_route_inventory_shell_fixture(
        dir.path(),
        ANGULAR_WORKSPACE,
        Some("dist/app/client/index.html"),
        script,
        &[("/secret", "src/app/secret.component.ts", "SecretComponent")],
        "./",
    );
    let (response, stderr) = run_expand_component(
        &dir.path().join("model/source-model.json"),
        "src/app/secret.component.ts#SecretComponent",
        &dir.path().join("out.json"),
        &["--execute"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "a page with {found} must never be accepted: {response}"
    );
    let reason = response["execution"]["reason"].as_str();
    assert!(
        reason.is_some_and(|r| r.contains("execution-route-mismatch") && r.contains(found)),
        "unexpected reason: {reason:?}"
    );
}

#[test]
fn wrong_route_redirect_or_wrong_component_is_never_accepted() {
    // The app redirects /secret to #/login (settled route != requested route).
    assert_secret_route_is_rejected(
        r#"
window.addEventListener('hashchange', () => {});
window.location.hash = '#/login';
const host = document.querySelector('app-root');
host.replaceChildren();
const outlet = document.createElement('router-outlet');
const view = document.createElement('section');
view.textContent = 'Redirected to login';
host.appendChild(outlet);
host.appendChild(view);
"#,
        "/login",
    );
    // The location stays on /secret, but the app mounts a conflicting component marker.
    assert_secret_route_is_rejected(
        r#"
window.addEventListener('hashchange', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const outlet = document.createElement('router-outlet');
const view = document.createElement('section');
view.setAttribute('data-dui-component', 'src/app/other.component.ts#OtherComponent');
view.textContent = 'Wrong screen';
host.appendChild(outlet);
host.appendChild(view);
"#,
        "OtherComponent",
    );
}

#[test]
fn parameterized_route_takes_the_mock_input_or_the_selected_one() {
    // Parameterized routeTemplate uses the deterministic mock route input with mock
    // provenance when no concrete input is selected; explicit mocked state inputs can still
    // choose a concrete URL.
    let template_dir = tempfile::tempdir().expect("template tempdir");
    let template_js = r#"
window.addEventListener('hashchange', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const outlet = document.createElement('router-outlet');
const view = document.createElement('section');
view.id = 'detail-view';
host.appendChild(outlet);
host.appendChild(view);
fetch('/api/item/42').then((r) => r.json()).then((data) => {
  view.textContent = `item:${data.title}`;
});
"#;
    write_route_inventory_shell_fixture(
        template_dir.path(),
        ANGULAR_WORKSPACE,
        Some("dist/app/client/index.html"),
        template_js,
        &[(
            "/items/:id",
            "src/app/detail.component.ts",
            "DetailComponent",
        )],
        "./",
    );
    let deterministic_out = template_dir.path().join("deterministic-template.json");
    let deterministic_report = template_dir.path().join("deterministic-report.json");
    let (deterministic_res, deterministic_err) = run_expand_component(
        &template_dir.path().join("model/source-model.json"),
        "src/app/detail.component.ts#DetailComponent",
        &deterministic_out,
        &[
            "--execute",
            "--execution-report",
            deterministic_report.to_str().expect("report path"),
        ],
    );
    assert_eq!(
        deterministic_res["status"], "ok",
        "{deterministic_err} {deterministic_res}"
    );
    assert_eq!(
        deterministic_res["execution"]["status"], "executed",
        "{deterministic_res}"
    );
    let deterministic_report: Value =
        serde_json::from_slice(&fs::read(&deterministic_report).expect("report"))
            .expect("report json");
    assert_eq!(
        deterministic_report["routeProvenance"]["expectedRoute"],
        "/items/mock"
    );
    assert_eq!(
        deterministic_report["routeProvenance"]["settledRoute"],
        "/items/mock"
    );
    assert_eq!(
        deterministic_report["routeProvenance"]["inputProvenance"],
        "mock"
    );

    let inputs_path = template_dir.path().join("inputs.json");
    fs::write(
        &inputs_path,
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "selected",
            "states": {
                "selected": {
                    "slots": {},
                    "expressions": {},
                    "execution": {
                        "url": "/items/42",
                        "resources": {
                            "/api/item/42": {
                                "contentType": "application/json",
                                "body": {"title": "Mocked Item"}
                            }
                        }
                    }
                }
            }
        }))
        .expect("inputs json"),
    )
    .expect("inputs.json");
    let mocked_out = template_dir.path().join("mocked-template.json");
    let mocked_report = template_dir.path().join("mocked-report.json");
    let (mocked_res, mocked_err) = run_expand_component(
        &template_dir.path().join("model/source-model.json"),
        "src/app/detail.component.ts#DetailComponent",
        &mocked_out,
        &[
            "--inputs",
            inputs_path.to_str().expect("inputs path"),
            "--execute",
            "--execution-report",
            mocked_report.to_str().expect("report path"),
        ],
    );
    assert_eq!(mocked_res["status"], "ok", "{mocked_err} {mocked_res}");
    assert_eq!(
        mocked_res["execution"]["status"], "executed",
        "{mocked_res}"
    );
    let mocked_expanded = fs::read_to_string(&mocked_out).expect("mocked expanded");
    assert_eq!(
        expanded_text_by_id(
            &mocked_expanded,
            "src/app/detail.component.ts#DetailComponent",
            "detail-view"
        )
        .as_deref(),
        Some("item:Mocked Item")
    );
    let report: Value =
        serde_json::from_slice(&fs::read(&mocked_report).expect("report")).expect("report json");
    assert_eq!(report["routeProvenance"]["inputProvenance"], "mock");
    assert_eq!(report["network"]["answered"][0]["provenance"], "mock");
}

#[test]
fn parameterized_route_takes_the_address_of_a_link() {
    let dir = tempfile::tempdir().expect("tempdir");
    write_route_inventory_shell_fixture(
        dir.path(),
        ANGULAR_WORKSPACE,
        Some("dist/app/client/index.html"),
        r#"
const host = document.querySelector('app-root');
const view = document.createElement('section');
view.id = 'detail-view';
view.textContent = `item:${location.pathname}`;
host.replaceChildren(document.createElement('router-outlet'), view);
"#,
        &[
            ("/items", "src/app/list.component.ts", "ListComponent"),
            (
                "/items/:id",
                "src/app/detail.component.ts",
                "DetailComponent",
            ),
        ],
        "/",
    );
    let detail = "src/app/detail.component.ts#DetailComponent";
    let model_path = dir.path().join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("model")).expect("model json");
    let location = model["screens"][0]["location"].clone();
    // Two links in the wrong order. The first edge id decides.
    model["edges"] = ["2", "1"]
        .map(|item| {
            serde_json::json!({
                "id": format!("list:{item}"),
                "from": "src/app/list.component.ts#ListComponent@0",
                "kind": "link",
                "to": {"kind": "screen", "screen": "route:/items/:id"},
                "address": format!("/items/item-{item}?note=private"),
                "origin": "syntax",
                "location": location,
            })
        })
        .into();
    fs::write(&model_path, model.to_string()).expect("model with links");
    let out = dir.path().join("expanded.json");
    let report_path = dir.path().join("report.json");
    let (result, stderr) = run_expand_component(
        &model_path,
        detail,
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(
        result["execution"]["status"], "executed",
        "{stderr} {result}"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let route = &report["routeProvenance"];
    assert_eq!(route["expectedRoute"], "/items/item-1");
    assert_eq!(route["linkEdge"], "list:1");
    assert_ne!(route["inputProvenance"], "mock");
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert_eq!(
        expanded_text_by_id(&expanded, detail, "detail-view").as_deref(),
        Some("item:/items/item-1")
    );
    assert!(
        expanded.contains("address from link list:1"),
        "the diagnostic names the edge"
    );
    assert!(!report.to_string().contains("note=private"), "{report}");
}

#[test]
fn hash_routed_entry_mount_redirecting_to_login_is_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("project");
    fs::create_dir_all(project.join("dist/assets")).expect("assets dir");
    fs::create_dir_all(project.join("src")).expect("src dir");
    fs::write(
        project.join("src/page.tsx"),
        "export function ProtectedPage() { return <div>Protected</div>; }\n",
    )
    .expect("page.tsx");
    fs::write(
        project.join("dist/index.html"),
        r#"<!doctype html><html><head><title>App</title></head><body><div id="root"><div class="loader">Loading...</div></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("index.html");
    fs::write(
        project.join("dist/assets/index.js"),
        r#"
window.addEventListener('hashchange', () => {});
window.history.replaceState(null, '', '#/login');
const root = document.getElementById('root');
root.replaceChildren();
const login = document.createElement('div');
login.textContent = 'Username Password Sign in';
root.appendChild(login);
"#,
    )
    .expect("index.js");

    let model_dir = dir.path().join("model");
    fs::create_dir_all(&model_dir).expect("model dir");
    let loc =
        serde_json::json!({"file": "src/page.tsx", "line": 1, "column": 1, "start": 0, "end": 60});
    let model = serde_json::json!({
        "schemaVersion": 1,
        "extractor": {"name": "dui-lang-typescript", "version": "1"},
        "files": [{
            "path": "src/page.tsx",
            "language": "typescript",
            "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
            "imports": []
        }],
        "screens": [{
            "id": "route:/x",
            "name": "Protected",
            "route": "/x",
            "component": "src/page.tsx#ProtectedPage",
            "origin": "syntax",
            "location": loc
        }],
        "components": [{
            "id": "src/page.tsx#ProtectedPage",
            "name": "ProtectedPage",
            "location": loc,
            "slots": [],
            "root": {
                "kind": "element",
                "id": "src/page.tsx#ProtectedPage@0",
                "tag": "div",
                "props": {},
                "propSources": [],
                "classEvidence": null,
                "children": [],
                "location": loc
            }
        }],
        "diagnostics": []
    });
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec_pretty(&model).expect("model json"),
    )
    .expect("source-model.json");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot"),
    )
    .expect("snapshot.json");

    let out = dir.path().join("redirected-element.json");
    let (response, stderr) = run_expand_component(
        &model_dir.join("source-model.json"),
        "src/page.tsx#ProtectedPage",
        &out,
        &["--execute"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "hash redirect #/x -> #/login must never be accepted: {response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("execution-proof-missing")),
        "unexpected reason: {}",
        response["execution"]["reason"]
    );
}

/// An application with one screen at `route`, whose document names its script as `entry`.
fn write_segments_app(root: &Path, route: &str, entry: &str, script: &str) {
    let project = root.join("project");
    fs::create_dir_all(project.join("dist/assets")).expect("assets dir");
    fs::create_dir_all(project.join("src")).expect("src dir");
    fs::write(
        project.join("src/segments.tsx"),
        "export function SegmentsPage() { return <div>Segments</div>; }\n",
    )
    .expect("segments.tsx");
    fs::write(
        project.join("dist/index.html"),
        format!(
            r#"<!doctype html><html><head><title>App</title></head><body><div id="root"></div><script type="module" src="{entry}"></script></body></html>"#
        ),
    )
    .expect("index.html");
    fs::write(project.join("dist/assets/index.js"), script).expect("index.js");

    let model_dir = root.join("model");
    fs::create_dir_all(&model_dir).expect("model dir");
    let loc = serde_json::json!({"file": "src/segments.tsx", "line": 1, "column": 1, "start": 0, "end": 60});
    let model = serde_json::json!({
        "schemaVersion": 1,
        "extractor": {"name": "dui-lang-typescript", "version": "1"},
        "files": [{
            "path": "src/segments.tsx",
            "language": "typescript",
            "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
            "imports": []
        }],
        "screens": [{
            "id": format!("route:{route}"),
            "name": "Segments",
            "route": route,
            "component": "src/segments.tsx#SegmentsPage",
            "origin": "syntax",
            "location": loc
        }],
        "components": [{
            "id": "src/segments.tsx#SegmentsPage",
            "name": "SegmentsPage",
            "location": loc,
            "slots": [],
            "root": {
                "kind": "element",
                "id": "src/segments.tsx#SegmentsPage@0",
                "tag": "div",
                "props": {},
                "propSources": [],
                "classEvidence": null,
                "children": [],
                "location": loc
            }
        }],
        "diagnostics": []
    });
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec_pretty(&model).expect("model json"),
    )
    .expect("source-model.json");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot"),
    )
    .expect("snapshot.json");
}

const SEGMENTS: &str = "src/segments.tsx#SegmentsPage";

#[test]
fn hash_routed_app_rejects_path_form_request_and_requires_hash_url() {
    let dir = tempfile::tempdir().expect("tempdir");
    write_segments_app(
        dir.path(),
        "/segments",
        "/assets/index.js",
        r#"window.addEventListener('hashchange', () => {});
const root = document.getElementById('root');
const view = document.createElement('div');
view.id = 'active-view';
view.textContent = window.location.hash === '#/segments' ? 'Segments View' : 'Default Dashboard';
root.appendChild(view);
"#,
    );
    let model_dir = dir.path().join("model");

    let path_out = dir.path().join("path-form.json");
    let (path_res, path_err) = run_expand_component(
        &model_dir.join("source-model.json"),
        "src/segments.tsx#SegmentsPage",
        &path_out,
        &[
            "--execute",
            "--execute-base-url",
            "https://dui.local/segments",
        ],
    );
    assert_eq!(path_res["status"], "ok", "{path_err} {path_res}");
    assert_eq!(
        path_res["execution"]["status"], "execution-failed",
        "path-form URL on a hash-routed app must not be accepted: {path_res}"
    );
    assert!(
        path_res["execution"]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("execution-proof-missing")),
        "unexpected reason: {}",
        path_res["execution"]["reason"]
    );

    let hash_out = dir.path().join("hash-form.json");
    let (hash_res, hash_err) = run_expand_component(
        &model_dir.join("source-model.json"),
        "src/segments.tsx#SegmentsPage",
        &hash_out,
        &["--execute"],
    );
    assert_eq!(hash_res["status"], "ok", "{hash_err} {hash_res}");
    assert_eq!(
        hash_res["execution"]["status"], "executed",
        "auto hash-URL retry should execute the requested route: {hash_res}"
    );
    let expanded = fs::read_to_string(&hash_out).expect("expanded");
    assert_eq!(
        expanded_text_by_id(&expanded, "src/segments.tsx#SegmentsPage", "active-view").as_deref(),
        Some("Segments View")
    );
}

/// A router that listens to `popstate` only and keeps its route in the hash, as one does that has
/// nowhere to go: its first document says nothing about the hash.
#[test]
fn a_document_that_opens_only_at_the_root_shows_a_deeper_route_behind_the_hash() {
    let script = r#"
window.addEventListener('popstate', () => {});
const view = document.createElement('div');
view.id = 'active-view';
view.textContent = window.location.hash === '#/segments/create' ? 'New segment' : 'Default Dashboard';
document.getElementById('root').appendChild(view);
"#;
    let dir = tempfile::tempdir().expect("tempdir");
    write_segments_app(dir.path(), "/segments/create", "./assets/index.js", script);
    // With a second script only the document says which one starts the application.
    fs::write(
        dir.path().join("project/dist/assets/later.js"),
        "export {};",
    )
    .expect("script");
    let out = dir.path().join("create.json");
    let model = dir.path().join("model/source-model.json");
    let (response, stderr) = run_expand_component(&model, SEGMENTS, &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert_eq!(
        expanded_text_by_id(&expanded, SEGMENTS, "active-view").as_deref(),
        Some("New segment")
    );
}

fn hash_gated_script() -> &'static str {
    r#"
const root = document.getElementById('root');
function route() {
  return window.location.hash.startsWith('#/') ? window.location.hash.slice(1) : '/';
}
function render() {
  const current = route();
  const session = localStorage.getItem('runtime-session-key');
  if (!session && current !== '/login') {
    history.pushState({}, '', '#/login');
  }
  const effective = route();
  if (effective === '/login') {
    const form = document.createElement('form');
    const heading = document.createElement('h1');
    heading.textContent = 'Sign in';
    form.appendChild(heading);
    root.replaceChildren(form);
    return;
  }
  if (effective === '/demo' && session) {
    const main = document.createElement('main');
    main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
    main.textContent = 'Segments screen';
    root.replaceChildren(main);
    return;
  }
  const main = document.createElement('main');
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = 'Dashboard screen';
  root.replaceChildren(main);
}
render();
"#
}

#[test]
fn proven_hash_routing_canonicalizes_path_route_before_session_retry() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), hash_gated_script());
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([]),
    );
    patch_session_writes(
        directory.path(),
        serde_json::json!([compiler_session_write(
            "runtime-session-key",
            serde_json::json!({"kind":"boolean"})
        )]),
    );
    let out = directory.path().join("hash.json");
    let report_path = directory.path().join("hash-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert!(
        report["settledUrl"]
            .as_str()
            .is_some_and(|url| url.ends_with("/#/demo")),
        "{report}"
    );
    assert_eq!(
        report["authenticatedSession"]["state"], "mock:authenticated-session",
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("Segments screen"), "{expanded}");
    assert!(!expanded.contains("Dashboard screen"), "{expanded}");
    assert!(!expanded.contains("Sign in"), "{expanded}");
}

#[test]
fn module_error_without_boot_routing_evidence_reports_routing_unresolved() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
if (window.location.pathname !== '/') {
  throw new TypeError('route-dependent module failure');
}
const main = document.createElement('main');
main.textContent = 'booted without router evidence';
document.body.appendChild(main);
"#,
    );
    let out = directory.path().join("unresolved-routing.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("execution-routing-unresolved")),
        "{response}"
    );
}

fn configure_routed_non_intrinsic_screen(root: &Path) {
    fs::write(
        root.join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><div class="splash">Loading</div></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("shell with pre-mount placeholder");

    let model_path = root.join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("model")).expect("model json");
    let components = model["components"]
        .as_array_mut()
        .expect("components array");
    let target = components
        .iter_mut()
        .find(|entry| entry["id"] == "src/routes/login.tsx#LoginCard")
        .expect("target component");
    target["root"]["tag"] = serde_json::json!("Panel");
    target["root"]["module"] = serde_json::json!("ui-runtime");
    model["screens"] = serde_json::json!([{
        "id": "route:/demo",
        "name": "Demo",
        "route": "/demo",
        "component": "src/routes/login.tsx#LoginCard",
        "origin": "syntax",
        "location": {"file": "src/routes/login.tsx", "line": 1, "column": 1, "start": 0, "end": 10}
    }]);
    fs::write(
        &model_path,
        serde_json::to_vec_pretty(&model).expect("updated model json"),
    )
    .expect("write updated model");
}

#[test]
fn entry_mount_proof_accepts_replaced_placeholder_and_rejects_redirect_or_unreplaced_placeholder() {
    // 1. Placeholder replaced at the requested URL -> accepted.
    {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            r#"
const root = document.getElementById('root');
root.replaceChildren();
const view = document.createElement('section');
view.id = 'mounted-screen';
view.textContent = 'Requested route screen';
root.appendChild(view);
"#,
        );
        configure_routed_non_intrinsic_screen(directory.path());
        let out = directory.path().join("replaced-ok.json");
        let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        assert_eq!(response["execution"]["status"], "executed", "{response}");
        let expanded = fs::read_to_string(&out).expect("expanded output");
        assert_eq!(
            expanded_text_by_id(
                &expanded,
                "src/routes/login.tsx#LoginCard",
                "mounted-screen"
            )
            .as_deref(),
            Some("Requested route screen")
        );
    }

    // 2. Redirect to another route (path redirect or hash redirect) -> rejected.
    let redirect_cases = [
        (
            "path-redirect",
            r#"
window.history.replaceState({}, '', '/signin');
const root = document.getElementById('root');
root.replaceChildren();
const view = document.createElement('section');
view.textContent = 'Redirected screen';
root.appendChild(view);
"#,
        ),
        (
            "hash-redirect",
            r#"
window.location.hash = '#/signin';
const root = document.getElementById('root');
root.replaceChildren();
const view = document.createElement('section');
view.textContent = 'Hash redirected screen';
root.appendChild(view);
"#,
        ),
    ];
    for (label, script) in redirect_cases {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(directory.path(), script);
        configure_routed_non_intrinsic_screen(directory.path());
        let out = directory.path().join(format!("{label}.json"));
        let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
        assert_eq!(response["status"], "ok", "{label}: {stderr} {response}");
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{label}: {response}"
        );
        assert!(
            response["execution"]["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("execution-proof-missing")),
            "{label}: unexpected reason: {response}"
        );
    }

    // 3. Placeholder left in place (no replacement) -> rejected.
    {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            r#"
const root = document.getElementById('root');
const sibling = document.createElement('section');
sibling.textContent = 'Appended beside unreplaced placeholder';
root.appendChild(sibling);
"#,
        );
        configure_routed_non_intrinsic_screen(directory.path());
        let out = directory.path().join("unreplaced.json");
        let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{response}"
        );
    }
}

#[test]
fn new_resource_inputs_recheck_automatic_hash_routing_from_the_original_request() {
    for (always_hash, explicit_url) in [(false, false), (true, false), (true, true)] {
        let directory = tempfile::tempdir().expect("tempdir");
        let root = directory.path();
        let script = runtime_remote_fallback_script()
            + &format!(
                r#"
window.addEventListener('popstate', () => {{}});
setTimeout(() => {{
  if ({always_hash} || !primarySettled) window.addEventListener('hashchange', () => {{}});
  main.dataset.address = location.pathname + location.hash;
}}, 1);
"#
            );
        write_fixture(root, &script);
        let cache = root.join("remote-cache");
        seed_remote_cache(
            &cache,
            REMOTE_RUNTIME_PRIMARY,
            "application/json",
            br#"{"primary":true}"#,
        );
        let home = root.join("home");
        fs::create_dir_all(&home).expect("home");
        let report = root.join("report.json");
        let mut args = vec!["--execution-report", report.to_str().expect("path")];
        if explicit_url {
            args.extend(["--execute-base-url", "https://dui.local/demo"]);
        }
        let (reply, stderr) =
            run_expand_offline_with_home(root, &root.join("out.json"), &cache, &home, &args);
        assert_eq!(reply["execution"]["status"], "executed", "{reply} {stderr}");
        let raw = report_json(&report);
        let rounds = raw["metrics"]["runtimeResourceRounds"]
            .as_array()
            .expect("rounds");
        assert_eq!(rounds.len(), 2, "{rounds:?}");
        assert_eq!(rounds[0]["automaticHashRoute"], !explicit_url, "{rounds:?}");
        assert_eq!(rounds[0]["observedRoutingMode"], "hash");
        assert_eq!(
            rounds[1]["automaticHashRoute"],
            always_hash && !explicit_url,
            "{rounds:?}"
        );
        assert_eq!(
            rounds[1]["observedRoutingMode"],
            if always_hash { "hash" } else { "path" }
        );
        let expected = if always_hash && !explicit_url {
            "https://dui.local/#/demo"
        } else {
            "https://dui.local/demo"
        };
        assert_eq!(raw["input"]["baseUrl"], expected);
        assert_eq!(raw["location"]["href"], expected);
    }
}

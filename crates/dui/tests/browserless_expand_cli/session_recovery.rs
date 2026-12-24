//! Routes that send a visitor away until a session exists.

use crate::route_fixture::{
    compiler_session_read, compiler_session_write, patch_session_model, patch_session_writes,
    run_expand_component, session_shape, write_route_inventory_shell_fixture, writer_shape_value,
};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[test]
fn redirected_session_requires_one_observed_declared_mock_and_proves_replay() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let script = r#"
const demo = localStorage.getItem('ui-mode') === 'sample';
if (!demo) history.replaceState({}, '', '/start');
const host = document.querySelector('app-root');
const view = document.createElement('section');
view.textContent = demo ? 'Review detail' : 'Welcome';
host.replaceChildren(document.createElement('router-outlet'), view);
view.getBoundingClientRect();
"#;
    write_route_inventory_shell_fixture(
        root,
        r#"{"version":1,"projects":{"app":{"projectType":"application","root":"","architect":{"build":{"options":{"outputPath":{"base":"dist/app","browser":"client"},"index":"src/index.html"}}}}}}"#,
        Some("dist/app/client/index.html"),
        script,
        &[("/detail", "src/app/detail.component.ts", "DetailComponent")],
        "./",
    );
    let inputs = root.join("inputs.json");
    let report = root.join("report.json");
    let out = root.join("out.json");
    let fixture = serde_json::json!({
        "execution":{"storage":{"ui-mode":"sample"}},
        "provenance":{"execution":{"storage":{"ui-mode":"mock: offline demo"}}}
    });
    let run = |states: Value, state: &str| {
        let mut inputs_json = serde_json::json!({"defaultState":"default","states":states});
        inputs_json["states"]["default"] = serde_json::json!({});
        fs::write(&inputs, inputs_json.to_string()).expect("inputs");
        let (summary, err) = run_expand_component(
            &root.join("model/source-model.json"),
            "src/app/detail.component.ts#DetailComponent",
            &out,
            &[
                "--execute",
                "--state",
                state,
                "--inputs",
                inputs.to_str().expect("inputs"),
                "--execution-report",
                report.to_str().expect("report"),
            ],
        );
        assert_eq!(summary["status"], "ok", "{summary} {err}");
        summary["execution"].clone()
    };
    let accepted = serde_json::json!({"mock:demo":fixture});
    let execution = run(accepted.clone(), "default");
    assert_eq!(execution["status"], "executed", "{execution}");
    let details: Value = serde_json::from_slice(&fs::read(&report).expect("report")).expect("json");
    assert_eq!(details["authenticatedSession"]["source"], "declared");
    assert_eq!(details["authenticatedSession"]["redirectRecovery"], true);
    assert_eq!(
        details["metrics"]["authenticatedSession"],
        details["authenticatedSession"]
    );
    assert_eq!(
        details["authenticatedSession"]["mockValues"]
            .as_array()
            .expect("mock")
            .len(),
        1
    );
    assert!(
        fs::read_to_string(&out)
            .expect("expanded")
            .contains("Review detail")
    );
    let mut other = accepted.clone();
    other["other"] = serde_json::json!({});
    assert_eq!(run(other, "other")["status"], "execution-failed");
    let generated = serde_json::json!({"mock:authenticated-session":{
        "generated":true,
        "execution":fixture["execution"],
        "provenance":fixture["provenance"]
    }});
    assert_eq!(run(generated, "default")["status"], "executed");
    let generated_details: Value =
        serde_json::from_slice(&fs::read(&report).expect("report")).expect("json");
    assert_eq!(
        generated_details["authenticatedSession"]["source"],
        "derived"
    );
    for states in [
        serde_json::json!({}),
        serde_json::json!({"mock:a":fixture,"mock:b":fixture}),
        serde_json::json!({"ordinary":fixture}),
        serde_json::json!({"mock:demo":{"execution":{"sessionStorage":{"ui-mode":"sample"}},"provenance":{"execution":{"sessionStorage":{"ui-mode":"mock: other area"}}}}}),
        serde_json::json!({"mock:demo":{"execution":{"storage":{"ui-mode":"sample"},"cookies":{"other":"x"}},"provenance":fixture["provenance"]}}),
        serde_json::json!({"mock:demo":{"execution":fixture["execution"]}}),
        serde_json::json!({"mock:demo":{"execution":{"storage":{"ui-mode":"sample","other":"unused"}},"provenance":{"execution":{"storage":{"ui-mode":"mock: demo","other":"mock: test"}}}}}),
    ] {
        let failure = run(states, "default");
        assert_eq!(failure["status"], "execution-failed", "{failure}");
        assert!(
            failure["reason"]
                .as_str()
                .is_some_and(|s| s.starts_with("execution-route-mismatch")),
            "{failure}"
        );
    }
    fs::write(
        root.join("project/dist/app/client/main.js"),
        script.replace(
            "const host =",
            "if (demo) history.replaceState({}, '', '/detail?other'); const host =",
        ),
    )
    .expect("changed query");
    assert_eq!(
        run(accepted.clone(), "default")["status"],
        "execution-failed"
    );
    fs::write(
        root.join("project/dist/app/client/main.js"),
        script.replace("if (!demo)", "if (true)"),
    )
    .expect("still redirected");
    assert_eq!(run(accepted, "default")["status"], "execution-failed");
}

fn write_redirect_route_fixture(root: &Path, script: &str) -> PathBuf {
    write_route_inventory_shell_fixture(
        root,
        r#"{"version":1,"projects":{"app":{"projectType":"application","root":"","architect":{"build":{"options":{"outputPath":{"base":"dist/app","browser":"client"},"index":"src/index.html"}}}}}}"#,
        Some("dist/app/client/index.html"),
        script,
        &[(
            "/protected",
            "src/app/protected.component.ts",
            "ProtectedComponent",
        )],
        "./",
    )
}

fn run_redirect_route_expand(root: &Path, out: &Path, report: &Path) -> (Value, String) {
    run_expand_component(
        &root.join("model/source-model.json"),
        "src/app/protected.component.ts#ProtectedComponent",
        out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report path"),
        ],
    )
}

#[test]
fn redirected_hash_route_recovers_with_runtime_observed_storage_seed() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('hashchange', () => {});
function currentRoute() {
  return window.location.hash.startsWith('#/') ? window.location.hash.slice(1) : '/';
}
const session = localStorage.getItem('runtime-session-key');
const density = localStorage.getItem('display-density');
const locale = localStorage.getItem('interface-locale');
if (!session && currentRoute() !== '/login') {
  history.replaceState({}, '', '#/login');
}
const route = currentRoute();
const host = document.querySelector('app-root');
const view = document.createElement('main');
if (route === '/login') {
  view.textContent = 'Sign in';
} else if (route === '/protected' && session) {
  view.id = 'protected-view';
  view.textContent = `Protected ${density ?? 'density-default'} ${locale ?? 'locale-default'}`;
} else {
  view.textContent = 'Other route';
}
host.replaceChildren(view);
"#;
    write_redirect_route_fixture(directory.path(), script);
    patch_session_writes(
        directory.path(),
        serde_json::json!([compiler_session_write(
            "runtime-session-key",
            serde_json::json!({"kind":"boolean"})
        )]),
    );
    let out = directory.path().join("observed-redirect.json");
    let report_path = directory.path().join("observed-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert!(
        report["settledUrl"]
            .as_str()
            .is_some_and(|url| url.ends_with("/#/protected")),
        "{report}"
    );
    let session = &report["authenticatedSession"];
    assert_eq!(session["redirectRecovery"], true, "{session}");
    assert_eq!(session["source"], "runtime-observed", "{session}");
    assert_eq!(session["runtimeSeedingRounds"], 0, "{session}");
    assert_eq!(
        session["keys"]["storage"],
        serde_json::json!(["runtime-session-key"]),
        "{session}"
    );
    assert_eq!(
        session["keySources"]["storage.runtime-session-key"], "runtime-observed",
        "{session}"
    );
    assert!(
        session["provenance"]["storage"]["runtime-session-key"]
            .as_str()
            .is_some_and(
                |text| text.starts_with("mock:") && text.contains("runtime-observed key read")
            ),
        "{session}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(
        expanded.contains("Protected density-default locale-default"),
        "a key that nothing states stays absent: {expanded}"
    );
    assert!(!expanded.contains("Sign in"), "{expanded}");
}

#[test]
fn redirected_route_recovers_with_derived_storage_seed() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('popstate', () => {});
let session = null;
try { session = JSON.parse(localStorage.getItem('session') ?? 'null'); } catch { session = null; }
if (!session?.user?.id) {
  history.replaceState({}, '', '/login');
}
const host = document.querySelector('app-root');
const view = document.createElement('main');
if (window.location.pathname === '/login') {
  view.textContent = 'Sign in';
} else if (window.location.pathname === '/protected' && session?.user?.id) {
  view.id = 'protected-view';
  view.textContent = `Protected ${session.user.id}`;
} else {
  view.textContent = 'Other route';
}
host.replaceChildren(view);
"#;
    write_redirect_route_fixture(directory.path(), script);
    patch_session_model(
        directory.path(),
        serde_json::json!([compiler_session_read(
            serde_json::json!("session"),
            session_shape()
        )]),
        serde_json::json!([]),
    );
    let out = directory.path().join("derived-redirect.json");
    let report_path = directory.path().join("derived-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let session = &report["authenticatedSession"];
    assert_eq!(session["redirectRecovery"], true, "{session}");
    assert_eq!(session["source"], "derived", "{session}");
    assert_eq!(session["runtimeSeedingRounds"], 0, "{session}");
    assert_eq!(
        session["runtimeObservedKeys"],
        serde_json::json!([]),
        "{session}"
    );
    assert_eq!(
        session["keySources"]["storage.session"], "derived",
        "{session}"
    );
    assert!(
        session["provenance"]["storage"]["session"]
            .as_str()
            .is_some_and(|text| text.starts_with("mock: checker consumer object type")),
        "{session}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("Protected mock value 0"), "{expanded}");
    assert!(!expanded.contains("Sign in"), "{expanded}");
}

fn guarded_session_script(extra_check: &str) -> String {
    format!(
        r#"
window.addEventListener('popstate', () => {{}});
let session = null;
try {{ session = JSON.parse(localStorage.getItem('session') ?? 'null'); }} catch {{ session = null; }}
function isUser(value) {{
  return typeof value === 'object' && value !== null
    && typeof value.id === 'string'
    && typeof value.name === 'string';
}}
const passes = isUser(session) && ({extra_check});
if (!passes) {{
  history.replaceState({{}}, '', '/login');
}}
const host = document.querySelector('app-root');
const view = document.createElement('main');
if (window.location.pathname === '/login') {{
  view.textContent = 'Sign in';
}} else if (window.location.pathname === '/protected' && passes) {{
  view.id = 'protected-view';
  view.textContent = `Protected ${{session.id}}`;
}} else {{
  view.textContent = 'Other route';
}}
host.replaceChildren(view);
"#
    )
}

fn type_guarded_read(key: Value, shape: Value) -> Value {
    let mut read = compiler_session_read(key, shape);
    read["consumerShapeProof"] = serde_json::json!({
        "kind":"typeGuard",
        "location":{"file":"src/reader.ts","line":8,"column":9,"start":80,"end":96},
    });
    read
}

#[test]
fn redirected_route_recovers_with_writer_shape_seed() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_redirect_route_fixture(directory.path(), &guarded_session_script("true"));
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
    let out = directory.path().join("writer-redirect.json");
    let report_path = directory.path().join("writer-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let session = &report["authenticatedSession"];
    assert_eq!(session["redirectRecovery"], true, "{session}");
    let provenance = session["provenance"]["storage"]["session"]
        .as_str()
        .unwrap_or_default();
    assert!(provenance.starts_with("mock: "), "{session}");
    assert!(provenance.contains("writer"), "{session}");
    assert!(provenance.contains("src/writer.ts:4"), "{session}");
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("Protected mock id"), "{expanded}");
    assert!(!expanded.contains("Sign in"), "{expanded}");
}

#[test]
fn redirected_route_recovers_with_type_guard_reader_seed() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_redirect_route_fixture(directory.path(), &guarded_session_script("true"));
    patch_session_model(
        directory.path(),
        serde_json::json!([type_guarded_read(
            serde_json::json!("session"),
            writer_shape_value()
        )]),
        serde_json::json!([]),
    );
    let out = directory.path().join("guard-redirect.json");
    let report_path = directory.path().join("guard-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let session = &report["authenticatedSession"];
    assert_eq!(session["redirectRecovery"], true, "{session}");
    let provenance = session["provenance"]["storage"]["session"]
        .as_str()
        .unwrap_or_default();
    assert!(provenance.starts_with("mock: "), "{session}");
    assert!(provenance.contains("type guard"), "{session}");
    assert!(provenance.contains("src/reader.ts:8"), "{session}");
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("Protected mock id"), "{expanded}");
    assert!(!expanded.contains("Sign in"), "{expanded}");
}

#[test]
fn redirected_route_recovers_with_nullable_annotated_binding_reader_seed() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_redirect_route_fixture(directory.path(), &guarded_session_script("true"));
    let nullable_shape = serde_json::json!({
        "kind":"union",
        "members":[
            {"kind":"literal","value":null},
            writer_shape_value()
        ]
    });
    let mut annotated = compiler_session_read(serde_json::json!("session"), nullable_shape);
    annotated["consumerShapeProof"] = serde_json::json!({
        "kind":"annotatedBinding",
        "location":{"file":"src/reader.ts","line":5,"column":9,"start":50,"end":80},
    });
    patch_session_model(
        directory.path(),
        serde_json::json!([annotated]),
        serde_json::json!([]),
    );
    let out = directory.path().join("annotated-redirect.json");
    let report_path = directory.path().join("annotated-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let session = &report["authenticatedSession"];
    assert_eq!(session["redirectRecovery"], true, "{session}");
    let provenance = session["provenance"]["storage"]["session"]
        .as_str()
        .unwrap_or_default();
    assert!(provenance.starts_with("mock: "), "{session}");
    assert!(provenance.contains("annotated binding"), "{session}");
    assert!(provenance.contains("src/reader.ts:5"), "{session}");
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("Protected mock id"), "{expanded}");
    assert!(!expanded.contains("Sign in"), "{expanded}");
}

#[test]
fn a_session_of_which_only_a_text_type_is_known_is_asked_for() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_redirect_route_fixture(directory.path(), &guarded_session_script("true"));
    patch_session_model(
        directory.path(),
        serde_json::json!([compiler_session_read(
            serde_json::json!("session"),
            serde_json::json!({"kind":"string"})
        )]),
        serde_json::json!([]),
    );
    let out = directory.path().join("opaque-redirect.json");
    let report_path = directory.path().join("opaque-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("execution-route-mismatch"), "{response}");
    // No value is made up for the key. The failure names it instead.
    assert!(
        reason.contains(
            "needs a session: the app read storage.session and nothing states what it holds"
        ),
        "{response}"
    );
    assert_eq!(
        response["execution"]["evidence"]["needsSession"],
        serde_json::json!(["storage.session"]),
        "{response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(!expanded.contains("Protected mock"), "{expanded}");
}

#[test]
fn structured_seed_that_fails_runtime_check_stays_failed() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_redirect_route_fixture(
        directory.path(),
        &guarded_session_script("session.id.startsWith('user-')"),
    );
    patch_session_model(
        directory.path(),
        serde_json::json!([type_guarded_read(
            serde_json::json!("session"),
            writer_shape_value()
        )]),
        serde_json::json!([]),
    );
    patch_session_writes(
        directory.path(),
        serde_json::json!([compiler_session_write("session", writer_shape_value())]),
    );
    let out = directory.path().join("failing-redirect.json");
    let report_path = directory.path().join("failing-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("execution-route-mismatch"), "{response}");
    // The canonical structured seed was applied and the application's own runtime
    // check still rejected it: the route stays failed with its reason, never guessed.
    assert!(
        reason.contains("authenticated-session-unresolved: mock:authenticated-session:"),
        "{response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(!expanded.contains("Protected mock"), "{expanded}");
}

#[test]
fn redirected_route_requiring_non_storage_input_stays_unresolved() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('popstate', () => {});
const session = localStorage.getItem('runtime-session-key');
if (!session || window.runtimeProvidedInput !== 'ready') {
  history.replaceState({}, '', '/login');
}
const host = document.querySelector('app-root');
const view = document.createElement('main');
if (window.location.pathname === '/login') {
  view.textContent = 'Sign in';
} else {
  view.id = 'protected-view';
  view.textContent = 'Protected screen';
}
host.replaceChildren(view);
"#;
    write_redirect_route_fixture(directory.path(), script);
    patch_session_writes(
        directory.path(),
        serde_json::json!([compiler_session_write(
            "runtime-session-key",
            serde_json::json!({"kind":"boolean"})
        )]),
    );
    let out = directory.path().join("non-storage-redirect.json");
    let report_path = directory.path().join("non-storage-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("execution-route-mismatch")
            && reason.contains("authenticated-session-unresolved"),
        "{response}"
    );
}

#[test]
fn redirected_seed_that_reaches_another_route_is_rejected() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('popstate', () => {});
const session = localStorage.getItem('runtime-session-key');
if (!session) {
  history.replaceState({}, '', '/login');
} else {
  history.replaceState({}, '', '/other');
}
const host = document.querySelector('app-root');
const view = document.createElement('main');
view.id = 'protected-view';
view.textContent = `Reached ${window.location.pathname}`;
host.replaceChildren(view);
"#;
    write_redirect_route_fixture(directory.path(), script);
    patch_session_writes(
        directory.path(),
        serde_json::json!([compiler_session_write(
            "runtime-session-key",
            serde_json::json!({"kind":"boolean"})
        )]),
    );
    let out = directory.path().join("other-route-redirect.json");
    let report_path = directory.path().join("other-route-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("execution-route-mismatch")
            && reason.contains("authenticated-session-unresolved")
            && reason.contains("/other"),
        "{response}"
    );
}

#[test]
fn redirected_route_seeds_additional_absent_key_in_bounded_round() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('popstate', () => {});
const session = localStorage.getItem('runtime-session-key');
const host = document.querySelector('app-root');
if (!session) {
  history.replaceState({}, '', '/login');
  const login = document.createElement('main');
  login.textContent = 'Sign in';
  host.replaceChildren(login);
} else {
  const secondary = localStorage.getItem('runtime-secondary-key');
  const view = document.createElement('main');
  if (secondary) {
    view.id = 'protected-view';
    view.textContent = 'Protected screen';
    host.replaceChildren(view);
  } else {
    host.replaceChildren();
    const noise = document.createElement('aside');
    noise.textContent = 'Loading session';
    document.body.appendChild(noise);
  }
}
"#;
    write_redirect_route_fixture(directory.path(), script);
    patch_session_writes(
        directory.path(),
        serde_json::json!([
            compiler_session_write("runtime-session-key", serde_json::json!({"kind":"boolean"})),
            compiler_session_write(
                "runtime-secondary-key",
                serde_json::json!({"kind":"boolean"})
            )
        ]),
    );
    let out = directory.path().join("rounded-redirect.json");
    let report_path = directory.path().join("rounded-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let session = &report["authenticatedSession"];
    assert_eq!(session["redirectRecovery"], true, "{session}");
    assert_eq!(session["source"], "runtime-observed", "{session}");
    assert_eq!(session["runtimeSeedingRounds"], 1, "{session}");
    assert_eq!(
        session["keys"]["storage"],
        serde_json::json!(["runtime-secondary-key", "runtime-session-key"]),
        "{session}"
    );
    assert_eq!(
        session["runtimeObservedKeys"],
        serde_json::json!([
            "storage.runtime-secondary-key",
            "storage.runtime-session-key"
        ]),
        "{session}"
    );
    assert!(
        fs::read_to_string(&out)
            .expect("expanded")
            .contains("Protected screen")
    );
}

#[test]
fn redirected_existing_storage_value_is_never_replaced() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('popstate', () => {});
const session = localStorage.getItem('runtime-session-key');
if (!session) {
  history.replaceState({}, '', '/login');
}
const host = document.querySelector('app-root');
const view = document.createElement('main');
if (window.location.pathname === '/login') {
  view.textContent = 'Sign in';
} else {
  view.id = 'protected-view';
  view.textContent = 'Protected screen';
}
host.replaceChildren(view);
"#;
    write_redirect_route_fixture(directory.path(), script);
    let inputs_path = directory.path().join("inputs.json");
    let inputs_json = serde_json::json!({
        "defaultState":"default",
        "states":{
            "default":{
                "execution":{"storage":{"runtime-session-key":""}}
            }
        }
    });
    fs::write(&inputs_path, inputs_json.to_string()).expect("inputs");
    let out = directory.path().join("existing-value-redirect.json");
    let report_path = directory.path().join("existing-value-redirect-report.json");
    let (response, stderr) = run_expand_component(
        &directory.path().join("model/source-model.json"),
        "src/app/protected.component.ts#ProtectedComponent",
        &out,
        &[
            "--execute",
            "--inputs",
            inputs_path.to_str().expect("inputs path"),
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.starts_with("execution-route-mismatch")),
        "{response}"
    );
}

#[test]
fn redirected_ambiguous_fixtures_block_seed_recovery() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('popstate', () => {});
const session = localStorage.getItem('runtime-session-key');
if (!session) {
  history.replaceState({}, '', '/login');
}
const host = document.querySelector('app-root');
const view = document.createElement('main');
if (window.location.pathname === '/login') {
  view.textContent = 'Sign in';
} else {
  view.id = 'protected-view';
  view.textContent = 'Protected screen';
}
host.replaceChildren(view);
"#;
    write_redirect_route_fixture(directory.path(), script);
    let inputs_path = directory.path().join("inputs.json");
    let fixture = |value: &str, label: &str| {
        serde_json::json!({
            "execution":{"storage":{"runtime-session-key":value}},
            "provenance":{"execution":{"storage":{"runtime-session-key":label}}}
        })
    };
    let mut inputs_json = serde_json::json!({
        "defaultState":"default",
        "states":{
            "mock:first":fixture("first", "mock: first"),
            "mock:second":fixture("second", "mock: second")
        }
    });
    inputs_json["states"]["default"] = serde_json::json!({});
    fs::write(&inputs_path, inputs_json.to_string()).expect("inputs");
    let out = directory.path().join("ambiguous-redirect.json");
    let report_path = directory.path().join("ambiguous-redirect-report.json");
    let (response, stderr) = run_expand_component(
        &directory.path().join("model/source-model.json"),
        "src/app/protected.component.ts#ProtectedComponent",
        &out,
        &[
            "--execute",
            "--inputs",
            inputs_path.to_str().expect("inputs path"),
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.starts_with("execution-route-mismatch")),
        "{response}"
    );
}

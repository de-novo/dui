//! Mock answers derived from the type that the project reads a response with.

use crate::fixture::write_fixture;
use crate::route_fixture::{
    compiler_fetch_read, patch_session_model, run_session_expand, session_shape,
};
use serde_json::Value;
use std::fs;

#[test]
fn compiler_fetch_shape_answers_background_request_in_successful_run() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.getElementById('root');
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const status = document.createElement('p');
status.id = 'background-status';
status.textContent = 'session pending';
main.appendChild(status);
root.replaceChildren(main);
fetch('https://backend.example.test/api/session', {
  method: 'POST',
  body: '{}',
}).then((response) => response.json()).then((session) => {
  if (session?.user?.id) status.textContent = `session ${session.user.id}`;
}, () => {});
"#,
    );
    let mut fetch = compiler_fetch_read(
        serde_json::json!("https://backend.example.test/api/session"),
        session_shape(),
    );
    fetch["method"] = serde_json::json!("POST");
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([fetch]),
    );
    let out = directory.path().join("background.json");
    let report_path = directory.path().join("background-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let answered = report["network"]["answered"].as_array().expect("answered");
    assert!(
        answered.iter().any(|entry| {
            entry["url"].as_str() == Some("https://backend.example.test/api/session")
                && entry["provenance"]
                    .as_str()
                    .is_some_and(|text| text.starts_with("mock: compiler fetch JSON body type"))
        }),
        "{report}"
    );
    let pending = report["network"]["pending"].as_array().expect("pending");
    assert!(
        !pending.iter().any(|entry| entry["url"]
            .as_str()
            .is_some_and(|url| url.contains("/api/session"))),
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("session mock value"), "{expanded}");
}

fn cross_origin_post_script() -> &'static str {
    r#"
const root = document.getElementById('root');
const loading = document.createElement('p');
loading.textContent = 'Loading typed session';
root.replaceChildren(loading);
fetch('https://backend.example.test/api/session', {
  method: 'POST',
  body: '{}',
}).then((response) => response.json()).then((session) => {
  if (!session?.user?.id) return;
  const main = document.createElement('main');
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = session.user.id;
  root.replaceChildren(main);
}, () => {});
"#
}

#[test]
fn compiler_fetch_shape_answers_non_get_cross_origin_request() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), cross_origin_post_script());
    let mut fetch = compiler_fetch_read(
        serde_json::json!("https://backend.example.test/api/session"),
        session_shape(),
    );
    fetch["method"] = serde_json::json!("POST");
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([fetch]),
    );
    let out = directory.path().join("typed-post.json");
    let report_path = directory.path().join("typed-post-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let answered = report["network"]["answered"].as_array().expect("answered");
    let typed_answer = answered
        .iter()
        .find(|entry| entry["url"].as_str() == Some("https://backend.example.test/api/session"))
        .unwrap_or_else(|| panic!("typed mock answer missing: {report}"));
    assert!(
        typed_answer["provenance"]
            .as_str()
            .is_some_and(|text| text.starts_with("mock: compiler fetch JSON body type")),
        "{typed_answer}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("mock value"), "{expanded}");
}

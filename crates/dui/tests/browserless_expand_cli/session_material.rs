//! Where the mock data of a session comes from.

use crate::fixture::write_fixture;
use crate::route_fixture::{
    compiler_fetch_read, compiler_session_read, compiler_session_write, patch_session_model,
    patch_session_writes, run_session_expand, session_shape,
};
use serde_json::Value;
use std::fs;

fn row_shape() -> Value {
    serde_json::json!({"kind":"array","item":{"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]}})
}

fn gated_script(ignore_session: bool) -> String {
    format!(
        r#"
window.__rows = [];
fetch('/api/typed').then((response) => response.json()).then((rows) => {{
  window.__rows = rows;
  const target = document.getElementById('typed-result');
  if (target) target.textContent = rows[0]?.id ?? 'missing';
}}, () => {{}});
fetch('/api/untyped').then((response) => response.json()).then(() => {{}}, () => {{}});
const root = document.getElementById('root');
let session = null;
try {{ session = JSON.parse(localStorage.getItem('session') ?? 'null'); }} catch {{ session = null; }}
if ({ignore_session} || !session?.user?.id) {{
  const form = document.createElement('form');
  const heading = document.createElement('h1');
  heading.textContent = 'Sign in';
  form.appendChild(heading);
  root.replaceChildren(form);
}} else {{
  const main = document.createElement('main');
  main.id = 'typed-result';
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = session.user.id;
  root.replaceChildren(main);
}}
"#
    )
}

#[test]
fn gated_route_executes_with_derived_typed_session_and_observed_typed_fetch() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &gated_script(false));
    patch_session_model(
        directory.path(),
        serde_json::json!([compiler_session_read(
            serde_json::json!("session"),
            session_shape()
        )]),
        serde_json::to_value(vec![
            compiler_fetch_read(serde_json::json!("/api/typed"), row_shape()),
            {
                let mut untyped =
                    compiler_fetch_read(serde_json::json!("/api/untyped"), Value::Null);
                untyped
                    .as_object_mut()
                    .expect("object")
                    .remove("responseShape");
                untyped
            },
        ])
        .expect("fetch reads"),
    );
    let out = directory.path().join("gated.json");
    let report_path = directory.path().join("gated-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let session = &report["authenticatedSession"];
    assert_eq!(session["state"], "mock:authenticated-session", "{report}");
    assert!(
        session["keys"]["storage"]
            .as_array()
            .is_some_and(|keys| keys.iter().any(|key| key == "session")),
        "{session}"
    );
    assert!(
        session["keys"]["resources"]
            .as_array()
            .is_some_and(|keys| keys.iter().any(|key| key == "/api/typed")),
        "{session}"
    );
    assert!(
        session["mockValues"]
            .as_array()
            .is_some_and(|values| values.iter().any(|value| value["provenance"]
                .as_str()
                .is_some_and(|text| text.starts_with("mock: compiler fetch JSON body type")))),
        "{session}"
    );
    let pending = report["network"]["pending"].as_array().expect("pending");
    assert!(
        pending.iter().any(|entry| entry["url"]
            .as_str()
            .is_some_and(|url| url.contains("/api/untyped"))),
        "{report}"
    );
    assert!(
        !pending.iter().any(|entry| entry["url"]
            .as_str()
            .is_some_and(|url| url.contains("/api/typed"))),
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(
        expanded.contains("mock value 1") || expanded.contains("mock value 0"),
        "{expanded}"
    );
}

#[test]
fn declared_session_material_is_preferred_over_derived_material() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &gated_script(false));
    patch_session_model(
        directory.path(),
        serde_json::json!([compiler_session_read(
            serde_json::json!("session"),
            session_shape()
        )]),
        serde_json::json!([]),
    );
    let inputs_path = directory.path().join("inputs.json");
    let mut inputs: Value =
        serde_json::from_slice(&fs::read(&inputs_path).expect("inputs")).expect("inputs json");
    inputs["states"]["reviewer"] = serde_json::json!({
        "slots": {},
        "expressions": {},
        "execution": {"storage":{"session":"{\"user\":{\"id\":\"declared-user\"},\"roles\":[\"declared\"]}"}},
        "provenance": {"execution":{"storage":{"session":"declared: reviewer input"}}}
    });
    fs::write(
        &inputs_path,
        serde_json::to_vec(&inputs).expect("inputs json"),
    )
    .expect("write inputs");
    let out = directory.path().join("declared.json");
    let report_path = directory.path().join("declared-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(
        report["authenticatedSession"]["state"], "reviewer",
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("declared-user"), "{expanded}");
    assert!(!expanded.contains("mock value 0"), "{expanded}");
}

#[test]
fn manifest_session_material_precedes_generated_session_state() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &gated_script(false));
    patch_session_model(
        directory.path(),
        serde_json::json!([compiler_session_read(
            serde_json::json!("session"),
            session_shape()
        )]),
        serde_json::json!([]),
    );
    let inputs_path = directory.path().join("inputs.json");
    let mut inputs: Value =
        serde_json::from_slice(&fs::read(&inputs_path).expect("inputs")).expect("inputs json");
    inputs["states"]["mock:authenticated-session"] = serde_json::json!({
        "slots": {},
        "expressions": {},
        "generated": true,
        "execution": {"storage":{"session":"{\"user\":{\"id\":\"generated-user\"},\"roles\":[\"generated\"]}"}},
        "provenance": {"execution":{"storage":{"session":"mock: generated input state"}}}
    });
    fs::write(
        &inputs_path,
        serde_json::to_vec(&inputs).expect("inputs json"),
    )
    .expect("write inputs");
    fs::write(
        directory.path().join("project/dui.json"),
        serde_json::to_vec(&serde_json::json!({
            "localStorage": {"session": "{\"user\":{\"id\":\"manifest-user\"},\"roles\":[\"manifest\"]}"}
        }))
        .expect("manifest json"),
    )
    .expect("write manifest");
    let out = directory.path().join("manifest.json");
    let report_path = directory.path().join("manifest-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(
        report["authenticatedSession"]["state"], "declared:dui.json",
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("manifest-user"), "{expanded}");
    assert!(!expanded.contains("generated-user"), "{expanded}");
}

#[test]
fn unchanging_gate_is_rejected_and_dynamic_key_is_never_seeded() {
    for (name, reads, script) in [
        (
            "unchanging",
            serde_json::json!([compiler_session_read(
                serde_json::json!("session"),
                session_shape()
            )]),
            gated_script(true),
        ),
        (
            "dynamic",
            serde_json::json!([compiler_session_read(Value::Null, session_shape())]),
            gated_script(false),
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(directory.path(), &script);
        patch_session_model(directory.path(), reads, serde_json::json!([]));
        let out = directory.path().join(format!("{name}.json"));
        let report_path = directory.path().join(format!("{name}-report.json"));
        let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
        assert_eq!(response["status"], "ok", "{name}: {stderr} {response}");
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{name}: {response}"
        );
        let reason = response["execution"]["reason"].as_str().unwrap_or_default();
        assert!(
            reason.contains("authenticated-session-unresolved")
                || reason.contains("no declared or derivable"),
            "{name}: {response}"
        );
        assert!(
            !out.exists()
                || !fs::read_to_string(&out)
                    .expect("out")
                    .contains("Sign in required"),
            "{name}: wrong screen accepted"
        );
    }
}

fn presence_gate_script() -> &'static str {
    r#"
const root = document.getElementById('root');
const session = localStorage.getItem('runtime-session-key');
if (!session) {
  const form = document.createElement('form');
  const heading = document.createElement('h1');
  heading.textContent = 'Sign in';
  form.appendChild(heading);
  root.replaceChildren(form);
} else {
  const main = document.createElement('main');
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = 'Signed-in screen';
  root.replaceChildren(main);
}
"#
}

#[test]
fn a_key_that_only_the_run_names_gets_the_value_that_the_source_writes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), presence_gate_script());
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
    let out = directory.path().join("observed.json");
    let report_path = directory.path().join("observed-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert!(
        report["storageReads"].as_array().is_some_and(|reads| reads
            .iter()
            .any(|read| read["key"] == "runtime-session-key")),
        "{report}"
    );
    let session = &report["authenticatedSession"];
    assert!(
        session["mockValues"]
            .as_array()
            .is_some_and(|values| values.iter().any(|value| value["provenance"]
                .as_str()
                .is_some_and(|text| text.contains("runtime-observed key read")))),
        "{session}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("Signed-in screen"), "{expanded}");
    assert!(!expanded.contains("Sign in"), "{expanded}");
}

#[test]
fn a_key_that_nothing_states_is_not_given_as_the_cause_on_the_same_address() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), presence_gate_script());
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([]),
    );
    let out = directory.path().join("needed.json");
    let report_path = directory.path().join("needed-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let execution = &response["execution"];
    assert_eq!(execution["status"], "execution-failed", "{response}");
    // The run was not sent anywhere and nothing asks for a password, so the key can be a
    // preference as well.
    let reason = execution["reason"].as_str().unwrap_or_default();
    assert!(reason.starts_with("execution-proof-missing"), "{response}");
    assert!(
        reason.contains(
            "found nothing under storage.runtime-session-key, which may not be why it failed"
        ),
        "{response}"
    );
    assert!(
        execution["evidence"]["needsSession"].is_null(),
        "{response}"
    );
}

#[test]
fn a_sign_in_form_at_the_same_address_shows_that_a_session_is_needed() {
    let directory = tempfile::tempdir().expect("tempdir");
    let empty_form = "form.innerHTML = '<input name=\"user\"><input type=\"password\">';\n  form.prepend(heading);";
    let script = presence_gate_script().replace("form.appendChild(heading);", empty_form);
    write_fixture(directory.path(), &script);
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([]),
    );
    let out = directory.path().join("needed.json");
    let report_path = directory.path().join("needed-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let execution = &response["execution"];
    assert_eq!(execution["status"], "execution-failed", "{response}");
    let reason = execution["reason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("needs a session: the app read storage.runtime-session-key"),
        "{response}"
    );
    assert_eq!(
        execution["evidence"]["needsSession"],
        serde_json::json!(["storage.runtime-session-key"]),
        "{response}"
    );
}

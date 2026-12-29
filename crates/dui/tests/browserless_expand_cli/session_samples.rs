//! Screens behind a login that dui shows with a sample session.

use crate::redirect_edges::write_observed_redirect_fixture;
use crate::route_fixture::{
    compiler_session_read, patch_session_model, run_expand_screen, run_expand_screen_at,
};
use serde_json::{Value, json};
use std::{fs, path::Path};

const SAMPLE_STATE: &str = "default@session";

/// An application with an `/admin` screen that opens when `is_open` holds for the stored
/// `account`, and that asks the backend for its orders.
fn application(is_open: &str) -> String {
    format!(
        r#"
const account = localStorage.getItem('account');
localStorage.getItem('library.cache');
let open = false;
try {{ open = {is_open}; }} catch {{ open = false; }}
if (location.pathname === '/admin' && !open) history.replaceState(null, '', '/login');
const main = document.createElement('main');
main.textContent = 'At ' + location.pathname + ' as ' + account;
document.body.replaceChildren(main);
if (open) fetch('/api/orders').catch(() => main.append(', no orders'));
"#
    )
}

/// The files of one application, of which the source reads the key `account`.
fn write_application(root: &Path, is_open: &str, states: Value) {
    write_observed_redirect_fixture(
        root,
        &application(is_open),
        &[("/admin", "Admin"), ("/login", "Login")],
        states,
    );
    let read = compiler_session_read(json!("account"), json!({"kind":"string"}));
    patch_session_model(root, json!([read]), json!([]));
}

/// The execution of `/admin` and the expanded model, in `state` or in none that is named.
fn show_admin(root: &Path, state: Option<&str>) -> (Value, Value) {
    let out = root.join("shown.json");
    let named = state.map(|state| ["--state", state]);
    let mut extra = vec!["--execute"];
    extra.extend(named.iter().flatten());
    let model = root.join("model/source-model.json");
    let (response, stderr) = run_expand_screen(&model, "route:/admin", &out, &extra);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let expanded = serde_json::from_slice(&fs::read(&out).expect("expanded")).expect("model");
    (response["execution"].clone(), expanded)
}

fn assert_shows(execution: &Value, expanded: &Value, text: &str) {
    assert_eq!(execution["status"], "executed", "{execution}");
    assert!(expanded.to_string().contains(text), "{expanded}");
}

#[test]
fn replay_names_the_session_actually_used_for_each_run() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_application(
        root,
        "account !== null",
        json!({"default":{"execution":{"replay":{
            "id":"check-account","steps":[{"kind":"focus","targetId":"account"}]
        }}}}),
    );
    for (state, expected) in [
        (None, SAMPLE_STATE),
        (Some(SAMPLE_STATE), SAMPLE_STATE),
        (Some("default@session@error"), "default@session@error"),
        (Some("default"), "default"),
    ] {
        let (execution, expanded) = show_admin(root, state);
        let trace = &execution["evidence"]["replay"];
        assert_eq!(
            trace["initialState"], expected,
            "requested {state:?}, observed {trace}"
        );
        assert_eq!(expanded["executedDocument"]["replay"], *trace);
        assert_eq!(trace["steps"][0]["outcome"], "missing");
    }
}

#[test]
fn a_screen_behind_a_login_is_shown_with_a_named_sample() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_application(root, "account !== null", json!({"default":{}}));
    let (execution, expanded) = show_admin(root, None);
    assert_shows(&execution, &expanded, "At /admin as sample-1");
    let evidence = &execution["evidence"];
    assert_eq!(evidence["sessionStates"], json!([SAMPLE_STATE]));
    assert_eq!(
        evidence["requestStates"],
        json!(["default@session@loading", "default@session@error"])
    );
    // The key of the library is not one that the application asks for.
    assert_eq!(
        expanded["mockValues"],
        json!([{
            "expression": "execution.storage.account",
            "value": "sample-1",
            "provenance":
                "mock: sample session, made by dui, for the key read at src/gate.ts:2",
        }])
    );
    let (execution, expanded) = show_admin(root, Some(SAMPLE_STATE));
    assert_shows(&execution, &expanded, "At /admin as sample-1");
    let (execution, expanded) = show_admin(root, Some("default@session@error"));
    assert_shows(&execution, &expanded, "no orders");
}

#[test]
fn generated_session_and_empty_orders_keep_their_separate_origins() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_application(
        root,
        "account !== null",
        json!({"default":{
            "execution":{"resources":{"/api/orders":{"body":["Pear"]}}},
            "provenance":{"execution":{"resources":{"/api/orders":"mock: catalog schema"}}}
        }}),
    );
    let model = root.join("model/source-model.json");
    for viewport in [(390, 844), (1440, 920)] {
        for (state, expected) in [
            ("default", None),
            (
                SAMPLE_STATE,
                Some((json!(["Pear"]), "mock: catalog schema")),
            ),
            (
                "default@session@empty",
                Some((
                    json!([]),
                    "mock: empty lists generated by dui from catalog schema",
                )),
            ),
            ("default", None),
        ] {
            let out = root.join("admin.json");
            let (response, stderr) = run_expand_screen_at(
                &model,
                "route:/admin",
                &out,
                viewport,
                &["--execute", "--state", state],
            );
            assert_eq!(response["status"], "ok", "{stderr} {response}");
            let expanded: Value =
                serde_json::from_slice(&fs::read(&out).expect("model")).expect("json");
            let mocks = &expanded["mockValues"];
            let Some((orders, source)) = expected else {
                assert_shows(&response["execution"], &expanded, "At /login as null");
                assert!(mocks.is_null(), "{mocks}");
                continue;
            };
            assert_shows(&response["execution"], &expanded, "At /admin as sample-1");
            let entries = mocks.as_array().expect("sample and orders");
            assert_eq!(entries.len(), 2, "{mocks}");
            let by_name = |name: &str| {
                entries
                    .iter()
                    .find(|row| row["expression"] == name)
                    .expect("mock")
            };
            let session = by_name("execution.storage.account");
            assert_eq!(session["value"], "sample-1");
            assert_eq!(
                session["provenance"],
                "mock: sample session, made by dui, for the key read at src/gate.ts:2"
            );
            let resource = by_name("execution.resources./api/orders");
            assert_eq!(resource["value"]["body"], orders);
            assert_eq!(resource["provenance"], source, "{state}");
        }
    }
}

#[test]
fn a_state_that_is_named_shows_where_the_application_goes_without_a_session() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_application(root, "account !== null", json!({"default":{}}));
    let (execution, expanded) = show_admin(root, Some("default"));
    assert_shows(&execution, &expanded, "At /login as null");
    assert_eq!(
        execution["evidence"]["sessionStates"],
        json!([SAMPLE_STATE])
    );
    assert!(expanded["mockValues"].is_null(), "{expanded}");
}

#[test]
fn a_key_of_which_the_content_matters_gets_no_sample() {
    for is_open in [
        "JSON.parse(account).id > 0",
        "account === 'root'",
        // It opens with every text and then shows another page for each.
        "account !== null && (document.title = account.at(-1) === '1' ? 'One' : 'Other', \
         document.body.className = document.title, true)",
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_application(root, is_open, json!({"default":{}}));
        let (execution, expanded) = show_admin(root, None);
        assert_eq!(execution["status"], "execution-failed", "{execution}");
        assert!(
            execution["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("needs a session")),
            "{execution}"
        );
        assert!(execution["evidence"]["sessionStates"].is_null());
        assert!(!expanded.to_string().contains("sample-1"), "{expanded}");
    }
}

#[test]
fn a_session_of_the_project_comes_before_a_sample() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let signed_in = json!({"execution":{"storage":{"account":"ada"}}});
    write_application(
        root,
        "account !== null",
        json!({"default":{}, "signed-in":signed_in}),
    );
    let (execution, expanded) = show_admin(root, Some("signed-in"));
    assert_shows(&execution, &expanded, "At /admin as ada");
    assert!(execution["evidence"]["sessionStates"].is_null());
    let (execution, expanded) = show_admin(root, None);
    assert!(execution["evidence"]["sessionStates"].is_null());
    assert!(!expanded.to_string().contains("sample-1"), "{expanded}");
}

/// An application that keeps its routes behind the hash. Signed in it changes no address, so at the
/// plain address of a route it draws its start page.
const BEHIND_THE_HASH: &str = r##"
addEventListener('popstate', () => {});
const account = localStorage.getItem('account');
if (account === null) history.replaceState(null, '', '#/login');
const main = document.createElement('main');
main.textContent = 'At ' + (location.hash.slice(1) || 'the start page');
document.body.replaceChildren(main);
"##;

#[test]
fn a_route_behind_the_hash_is_not_replaced_by_the_start_page() {
    let signed_in = json!({"execution":{"storage":{"account":"ada"}}});
    for (states, state, text) in [
        (json!({"default":{}}), None, "At /admin"),
        (json!({"default":{}}), Some("default"), "At /login"),
        (
            json!({"default":{}, "signed-in":signed_in}),
            Some("signed-in"),
            "At /admin",
        ),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        let routes = [("/admin", "Admin"), ("/login", "Login")];
        write_observed_redirect_fixture(root, BEHIND_THE_HASH, &routes, states);
        let read = compiler_session_read(json!("account"), json!({"kind":"string"}));
        patch_session_model(root, json!([read]), json!([]));
        let (execution, expanded) = show_admin(root, state);
        assert_shows(&execution, &expanded, text);
    }
}

/// The fragment does not choose the screen here, so the page at the plain address stays.
#[test]
fn a_page_that_looks_the_same_behind_the_hash_keeps_its_address() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let script = r#"
addEventListener('popstate', () => {});
const main = document.createElement('main');
main.textContent = 'The one page';
main.dataset.part = String(location.hash === '#details');
document.body.replaceChildren(main);
"#;
    let routes = [("/admin", "Admin"), ("/login", "Login")];
    write_observed_redirect_fixture(root, script, &routes, json!({"default":{}}));
    let (execution, expanded) = show_admin(root, None);
    assert_shows(&execution, &expanded, "The one page");
    let settled = &execution["evidence"]["routeProvenance"]["settledRoute"];
    assert_eq!(settled, "/admin", "{execution}");
    assert!(!execution.to_string().contains("#/admin"), "{execution}");
}

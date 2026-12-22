//! Mock answers derived from a schema or a type.

use crate::fixture::write_fixture;
use crate::route_fixture::{
    compiler_fetch_read, patch_session_model, run_session_expand, session_shape,
};
use serde_json::Value;
use std::{fs, path::Path, process::Command};

const GRAPHQL_SCHEMA_SDL: &str = r#"type Query {
  session(id: ID!): Session!
}

type Session {
  id: ID!
  user: User!
}

type User {
  id: ID!
  displayName: String
  role: Role!
}

enum Role {
  ADMIN
  MEMBER
}
"#;

const GRAPHQL_QUERY: &str = "query GetSession($id: ID!) { session(id: $id) { id user { id displayName role __typename } } }";

fn write_graphql_schema_artifacts(project: &Path, sdl: &str) {
    let source = project.join("src");
    fs::create_dir_all(&source).expect("graphql source directory");
    let schema = source.join("schema.gql");
    let introspection = source.join("introspection.json");
    fs::write(&schema, sdl).expect("schema SDL");
    let output = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .arg("--input-type=module")
        .arg("-e")
        .arg(
            r#"import {buildSchema,introspectionFromSchema} from 'graphql';
import {readFileSync,writeFileSync} from 'node:fs';
const schema=buildSchema(readFileSync(process.env.GRAPHQL_SCHEMA_IN,'utf8'));
writeFileSync(process.env.GRAPHQL_INTROSPECTION_OUT,JSON.stringify({data:introspectionFromSchema(schema)},null,2));
"#,
        )
        .env("GRAPHQL_SCHEMA_IN", &schema)
        .env("GRAPHQL_INTROSPECTION_OUT", &introspection)
        .output()
        .expect("generate GraphQL introspection");
    assert!(
        output.status.success(),
        "introspection generation failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn graphql_xhr_script(query: &str) -> String {
    let query_js = serde_json::to_string(query).expect("query json");
    format!(
        r#"
const root = document.getElementById('root');
const loading = document.createElement('p');
loading.textContent = 'Loading session';
root.replaceChildren(loading);
const query = {query_js};
const xhr = new XMLHttpRequest();
xhr.open('POST', 'https://backend.example.test/graphql');
xhr.withCredentials = true;
xhr.responseType = 'json';
xhr.setRequestHeader('content-type', 'application/json');
xhr.onload = () => {{
  const session = xhr.response?.data?.session;
  if (!session?.user?.id) return;
  const main = document.createElement('main');
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = session.user.id;
  root.replaceChildren(main);
}};
xhr.send(JSON.stringify({{ query, operationName: 'GetSession', variables: {{ id: '1' }} }}));
"#
    )
}

#[test]
fn graphql_xhr_post_cross_origin_gets_schema_proven_mock() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &graphql_xhr_script(GRAPHQL_QUERY));
    write_graphql_schema_artifacts(&directory.path().join("project"), GRAPHQL_SCHEMA_SDL);
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([]),
    );
    let out = directory.path().join("graphql.json");
    let report_path = directory.path().join("graphql-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let answered = report["network"]["answered"].as_array().expect("answered");
    let graphql_answer = answered
        .iter()
        .find(|entry| {
            entry["url"].as_str() == Some("https://backend.example.test/graphql")
                && entry["type"].as_str() == Some("XMLHttpRequest")
        })
        .unwrap_or_else(|| panic!("GraphQL mock answer missing: {report}"));
    assert!(
        graphql_answer["provenance"].as_str().is_some_and(|text| {
            text.starts_with("mock: GraphQL operation response shape validated against introspection schema at src/introspection.json")
        }),
        "{graphql_answer}"
    );
    let pending = report["network"]["pending"].as_array().expect("pending");
    assert!(
        !pending.iter().any(|entry| entry["url"]
            .as_str()
            .is_some_and(|url| url.contains("/graphql"))),
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("mock value"), "{expanded}");
}

fn graphql_fetch_script(query: &str) -> String {
    let query_js = serde_json::to_string(query).expect("query json");
    format!(
        r#"
const root = document.getElementById('root');
const loading = document.createElement('p');
loading.textContent = 'Loading session';
root.replaceChildren(loading);
const query = {query_js};
fetch('https://backend.example.test/graphql', {{
  method: 'POST',
  credentials: 'include',
  headers: {{ 'content-type': 'application/json' }},
  body: JSON.stringify({{ query, operationName: 'GetSession', variables: {{ id: '1' }} }}),
}}).then((response) => response.json()).then((result) => {{
  const session = result?.data?.session;
  if (!session?.user?.id) return;
  const main = document.createElement('main');
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = session.user.id;
  root.replaceChildren(main);
}}, () => {{}});
"#
    )
}

#[test]
fn graphql_fetch_post_cross_origin_gets_schema_proven_mock() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &graphql_fetch_script(GRAPHQL_QUERY));
    write_graphql_schema_artifacts(&directory.path().join("project"), GRAPHQL_SCHEMA_SDL);
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([]),
    );
    let out = directory.path().join("graphql-fetch.json");
    let report_path = directory.path().join("graphql-fetch-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let answered = report["network"]["answered"].as_array().expect("answered");
    assert!(
        answered.iter().any(|entry| {
            entry["url"].as_str() == Some("https://backend.example.test/graphql")
                && entry["type"].as_str() == Some("fetch")
                && entry["provenance"]
                    .as_str()
                    .is_some_and(|text| text.starts_with("mock: GraphQL operation response shape"))
        }),
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("mock value"), "{expanded}");
}

#[test]
fn graphql_proof_answers_despite_untyped_compiler_fact_for_same_request() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &graphql_fetch_script(GRAPHQL_QUERY));
    write_graphql_schema_artifacts(&directory.path().join("project"), GRAPHQL_SCHEMA_SDL);
    let mut untyped = compiler_fetch_read(
        serde_json::json!("https://backend.example.test/graphql"),
        serde_json::json!(null),
    );
    untyped
        .as_object_mut()
        .expect("object")
        .remove("responseShape");
    untyped["method"] = serde_json::json!("POST");
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([untyped]),
    );
    let out = directory.path().join("graphql-dual.json");
    let report_path = directory.path().join("graphql-dual-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let answered = report["network"]["answered"].as_array().expect("answered");
    assert!(
        answered.iter().any(|entry| {
            entry["url"].as_str() == Some("https://backend.example.test/graphql")
                && entry["provenance"]
                    .as_str()
                    .is_some_and(|text| text.starts_with("mock: GraphQL operation response shape"))
        }),
        "{report}"
    );
}

fn graphql_get_xhr_script(query: &str) -> String {
    let query_js = serde_json::to_string(query).expect("query json");
    format!(
        r#"
const root = document.getElementById('root');
const loading = document.createElement('p');
loading.textContent = 'Loading session';
root.replaceChildren(loading);
const query = {query_js};
const params = 'query=' + encodeURIComponent(query)
  + '&operationName=GetSession&variables='
  + encodeURIComponent(JSON.stringify({{ id: '1' }}));
const xhr = new XMLHttpRequest();
xhr.open('GET', 'https://backend.example.test/graphql?' + params);
xhr.responseType = 'json';
xhr.onload = () => {{
  const session = xhr.response?.data?.session;
  if (!session?.user?.id) return;
  const main = document.createElement('main');
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = session.user.id;
  root.replaceChildren(main);
}};
xhr.send();
"#
    )
}

#[test]
fn graphql_xhr_get_cross_origin_gets_schema_proven_mock() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &graphql_get_xhr_script(GRAPHQL_QUERY));
    write_graphql_schema_artifacts(&directory.path().join("project"), GRAPHQL_SCHEMA_SDL);
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([]),
    );
    let out = directory.path().join("graphql-get.json");
    let report_path = directory.path().join("graphql-get-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let answered = report["network"]["answered"].as_array().expect("answered");
    assert!(
        answered.iter().any(|entry| {
            entry["url"]
                .as_str()
                .is_some_and(|url| url.starts_with("https://backend.example.test/graphql?"))
                && entry["provenance"]
                    .as_str()
                    .is_some_and(|text| text.starts_with("mock: GraphQL operation response shape"))
        }),
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("mock value"), "{expanded}");
}

#[test]
fn graphql_shape_negatives_stay_pending_with_specific_unproven_reason() {
    let cases = [
        (
            "custom-scalar",
            Some(
                GRAPHQL_SCHEMA_SDL.replace(
                    "displayName: String",
                    "displayName: String\n  metadata: JSON",
                ) + "\nscalar JSON\n",
            ),
            GRAPHQL_QUERY.replace("displayName", "displayName metadata"),
            "custom scalar JSON has unknown serialization",
            None,
        ),
        (
            "two-schemas",
            Some(GRAPHQL_SCHEMA_SDL.to_owned()),
            GRAPHQL_QUERY.to_owned(),
            "2 GraphQL schema candidates validate the operation document",
            Some(GRAPHQL_SCHEMA_SDL.replace(
                "session(id: ID!): Session!",
                "session(id: ID!): Session!\n  extra: String",
            )),
        ),
        (
            "no-schema",
            None,
            GRAPHQL_QUERY.to_owned(),
            "no GraphQL schema candidate was found in the project",
            None,
        ),
        (
            "invalid-document",
            Some(GRAPHQL_SCHEMA_SDL.to_owned()),
            "query GetSession { missingField }".to_owned(),
            "operation document fails GraphQL validation",
            None,
        ),
        (
            "abstract-type",
            Some(
                "type Query { node(id: ID!): Node! }\ninterface Node { id: ID! }\ntype User implements Node { id: ID! }\ntype Org implements Node { id: ID! }\n".to_owned(),
            ),
            "query GetSession { node(id: \"1\") { id } }".to_owned(),
            "abstract type Node has no single proven concrete type",
            None,
        ),
        (
            "custom-directive",
            Some(GRAPHQL_SCHEMA_SDL.to_owned() + "\ndirective @cached on FIELD\n"),
            GRAPHQL_QUERY.replace(
                "session(id: $id)",
                "session(id: $id) @cached",
            ),
            "directive @cached is outside the closed literal proof set",
            None,
        ),
        (
            "variable-driven-directive",
            Some(GRAPHQL_SCHEMA_SDL.to_owned()),
            GRAPHQL_QUERY
                .replace(
                    "query GetSession($id: ID!)",
                    "query GetSession($id: ID!, $flag: Boolean!)",
                )
                .replace("displayName", "displayName @include(if: $flag)"),
            "directive @include does not use a literal Boolean if argument",
            None,
        ),
    ];
    for (name, schema, query, detail, second_schema) in cases {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(directory.path(), &graphql_xhr_script(&query));
        if let Some(schema) = schema {
            write_graphql_schema_artifacts(&directory.path().join("project"), &schema);
        }
        if let Some(second) = second_schema {
            fs::write(
                directory.path().join("project/src/schema-extra.gql"),
                second,
            )
            .expect("second schema");
        }
        patch_session_model(
            directory.path(),
            serde_json::json!([]),
            serde_json::json!([]),
        );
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
            reason.contains("response-shape-unproven"),
            "{name}: {reason}"
        );
        assert!(reason.contains(detail), "{name}: {reason}");
        let report: Value =
            serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
        let pending = report["network"]["pending"].as_array().expect("pending");
        let entry = pending
            .iter()
            .find(|entry| {
                entry["url"]
                    .as_str()
                    .is_some_and(|url| url.contains("/graphql"))
            })
            .unwrap_or_else(|| panic!("{name}: pending GraphQL entry missing: {report}"));
        assert_eq!(
            entry["reason"].as_str(),
            Some("response-shape-unproven"),
            "{name}: {entry}"
        );
        let entry_detail = entry["detail"].as_str().unwrap_or_default();
        assert!(entry_detail.contains(detail), "{name}: {entry_detail}");
    }
}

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

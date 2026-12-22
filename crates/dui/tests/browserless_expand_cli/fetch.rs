//! Requests of a page and the answers they get.

use crate::expanded::{expanded_text_by_id, report_json};
use crate::fixture::{run_execute_with_report, run_expand, write_fixture};
use serde_json::Value;
use std::fs;

#[test]
fn fetch_inline_data_keeps_response_bytes_and_redacts_network_records() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const main = document.body.appendChild(document.createElement('main'));
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const result = main.appendChild(document.createElement('p'));
result.id = 'inline-result';
const controller = new AbortController();
controller.abort();
const binary = 'data:application/octet-stream;base64,AP8B';
const rejected = p => p.then(() => 'accepted', err => err.name);
Promise.all([
  fetch(new Request(binary + '#private-fragment')),
  fetch('data:text/plain;charset=utf-8,hello%20%E4%B8%96%E7%95%8C'),
  fetch('data:,override-secret').then(r => r.text()),
  rejected(fetch('data:,failure-secret')),
  rejected(fetch('data:;base64,invalid%')),
  rejected(fetch('data:,aborted-secret', { signal: controller.signal })),
]).then(async ([r, text, override, failure, malformed, aborted]) => {
  const clone = r.clone();
  const checks = [r.ok, r.status === 200, r.type === 'basic', r.url === binary,
    clone.url === binary, clone.type === 'basic',
    r.headers.get('content-type') === 'application/octet-stream',
    new Uint8Array(await clone.arrayBuffer()).join(',') === '0,255,1',
    override === 'declared', failure === 'TypeError', await text.text() === 'hello 世界', malformed === 'TypeError', aborted === 'AbortError'];
  result.textContent = checks.every(Boolean) ? 'passed' : checks.join(',');
});
fetch('data:,post-secret', {method:'POST', body:'payload'});
fetch('data:,large-secret' + 'a'.repeat(1048576));
fetch('data:,pending-secret');
fetch('/unanswered');
"#,
    );
    let inputs_path = root.join("inputs.json");
    let mut inputs = report_json(&inputs_path);
    inputs["states"]["default"]["execution"]["resources"] = serde_json::json!({
        "data:,override-secret": {"body":"declared","contentType":"text/plain"}
    });
    inputs["states"]["default"]["environment"]["resources"] = serde_json::json!({
        "data:,failure-secret": "failed",
        "data:,pending-secret": "unknown"
    });
    fs::write(inputs_path, inputs.to_string()).expect("inputs");
    let path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_execute_with_report(root, &out, &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let expanded = fs::read_to_string(out).expect("expanded");
    assert_eq!(
        expanded_text_by_id(&expanded, "src/routes/login.tsx#LoginCard", "inline-result")
            .expect("result"),
        "passed"
    );
    let network = &report_json(&path)["network"];
    for (kind, count) in [("answered", 2), ("failed", 3), ("pending", 3)] {
        let rows = network[kind].as_array().expect("network records");
        assert_eq!(
            rows.iter()
                .filter(|r| r["source"] == "inline" && r["url"] == "data:")
                .count(),
            count
        );
    }
    assert!(
        network["pending"]
            .as_array()
            .expect("pending")
            .iter()
            .any(|r| r["url"]
                .as_str()
                .is_some_and(|u| u.ends_with("/unanswered")))
    );
    let serialized = network.to_string();
    for private in [
        "AP8B",
        "hello",
        "invalid%",
        "secret",
        "payload",
        "private-fragment",
    ] {
        assert!(!serialized.contains(private));
    }
}

#[test]
fn offline_request_identity_keeps_private_headers_and_writes_out_of_static_replay() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.textContent = 'offline requests';
document.body.appendChild(main);
const url = '/local-data.json';
fetch(url, {method: 'POST', body: 'synthetic-request-body'});
fetch('https://example.invalid/local-data.json', {credentials: 'include'});
fetch('/directory?variant=1');
const directoryRead = new XMLHttpRequest();
directoryRead.open('GET', '/directory');
directoryRead.send();
fetch(url, {method: 'DELETE'});
const privateUrl = 'https://user:synthetic-password@cdn.example/file';
fetch(privateUrl).catch(() => {});
const privateRead = new XMLHttpRequest();
privateRead.open('GET', privateUrl);
privateRead.send();
fetch(url, {headers: [['Range', 'bytes=0-1']]});
fetch('/missing', {headers: {Authorization: 'synthetic-auth-token'}});
fetch('/tuple', {headers: [['X-Private-Name', 'synthetic-tuple-value']]});
fetch(new Request('/request', {headers: {'X-Custom': 'synthetic-request-value'}}));
fetch('/broken', {headers: { [Symbol.iterator]() { throw Error('synthetic-iterator-error'); } }});
const write = new XMLHttpRequest();
write.open('PUT', url);
write.send('synthetic-xhr-body');
const auth = new XMLHttpRequest();
auth.open('GET', '/auth');
auth.setRequestHeader('X-Private-Name', 'synthetic-xhr-value');
auth.send();
const read = new XMLHttpRequest();
read.open('GET', url);
read.setRequestHeader('Authorization', 'synthetic-stale-token');
read.open('GET', url);
read.withCredentials = true;
read.send();
fetch(url);
"#,
    );
    fs::create_dir(root.join("project/dist/directory")).expect("directory");
    fs::write(root.join("project/dist/local-data.json"), "{}").expect("local json");
    let report = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    let network = &evidence["network"];
    let answered = network["answered"].as_array().expect("answered");
    let pending = network["pending"].as_array().expect("pending");
    assert_eq!(answered.len(), 2);
    for api in ["fetch", "XMLHttpRequest"] {
        assert!(
            answered
                .iter()
                .any(|r| r["type"] == api && r["source"] == "local-file")
        );
        assert!(
            pending
                .iter()
                .any(|r| r["type"] == api && r["hasBody"] == true)
        );
    }
    assert_eq!(pending.len(), 12);
    let failed = network["failed"].as_array().expect("failed");
    assert_eq!(failed.len(), 2);
    assert!(failed.iter().all(|r| r["url"] == "https://cdn.example"));
    assert_eq!(
        pending
            .iter()
            .filter(|r| r["hasAuthorHeaders"] == true)
            .count(),
        6
    );
    let serialized = evidence.to_string().to_lowercase();
    for marker in ["synthetic-", "x-private-name", "bytes=0-1"] {
        assert!(
            !serialized.contains(marker),
            "private request data in report"
        );
    }
}

#[test]
fn fetch_api_classes_and_controlled_fetch_return_standard_instances() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const madeHeaders = new Headers({ 'x-check': 'ok' });
const madeResponse = new Response('created', { status: 201, headers: madeHeaders });
const controller = new AbortController();
const madeRequest = new Request('/api/declared', {
  method: 'GET',
  headers: madeHeaders,
  signal: controller.signal,
});
const clonedRequest = madeRequest.clone();
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const summary = document.createElement('p');
summary.id = 'fetch-summary';
main.appendChild(summary);
document.body.appendChild(main);

Promise.all([fetch(madeRequest), fetch('/local-data.json')]).then(async ([declaredRes, localRes]) => {
  const declaredClone = declaredRes.clone();
  const localClone = localRes.clone();
  const declaredJson = await declaredRes.json();
  const localJson = await localRes.json();
  const checks = [
    madeResponse instanceof Response,
    madeResponse.headers instanceof Headers,
    madeResponse.headers.get('x-check') === 'ok',
    madeRequest instanceof Request,
    madeRequest.headers instanceof Headers,
    clonedRequest instanceof Request,
    declaredRes instanceof Response,
    declaredRes.headers instanceof Headers,
    declaredClone instanceof Response,
    declaredClone.url === declaredRes.url,
    declaredRes.url.endsWith('/api/declared'),
    localRes instanceof Response,
    localRes.headers instanceof Headers,
    localClone instanceof Response,
    localClone.url === localRes.url,
  ];
  summary.textContent = `all=${checks.every(Boolean)} declared=${declaredJson.source} local=${localJson.source}`;
});
"#,
    );
    fs::write(
        directory.path().join("project/dist/local-data.json"),
        r#"{"source":"local-file"}"#,
    )
    .expect("local json");
    fs::write(
        directory.path().join("inputs.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {
                "slots": {},
                "expressions": {},
                "environment": {
                    "language": "en-US",
                    "resources": {}
                },
                "execution": {
                    "url": "/demo",
                    "resources": {
                        "/api/declared": {
                            "contentType": "application/json",
                            "body": {"source": "declared-resource"}
                        }
                    }
                }
            }}
        }))
        .expect("inputs json"),
    )
    .expect("inputs");

    let out = directory.path().join("fetch-classes.json");
    let report_path = directory.path().join("fetch-classes-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    let summary = expanded_text_by_id(&expanded, "src/routes/login.tsx#LoginCard", "fetch-summary")
        .expect("fetch summary element");
    assert_eq!(
        summary, "all=true declared=declared-resource local=local-file",
        "unexpected fetch API check summary: {summary}"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["settled"], true);
    assert_eq!(
        report["network"]["answered"].as_array().map(Vec::len),
        Some(2),
        "{report}"
    );
    assert_eq!(
        report["network"]["pending"].as_array().map(Vec::len),
        Some(0),
        "{report}"
    );
}

#[test]
fn fetch_api_construction_performs_no_network_access_and_undeclared_fetch_stays_pending() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback listener");
    listener
        .set_nonblocking(true)
        .expect("nonblocking loopback listener");
    let addr = listener.local_addr().expect("listener address");
    let constructed_url = format!("http://{addr}/constructed-only");
    let undeclared_url = format!("http://{addr}/undeclared");

    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &format!(
            r#"
const headers = new Headers({{ 'x-probe': '1' }});
const constructedResponse = new Response('offline', {{ status: 200, headers }});
const constructedRequest = new Request('{constructed_url}', {{ method: 'POST', headers }});
const pendingRequest = new Request('{undeclared_url}', {{ method: 'POST', headers }});
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const status = document.createElement('p');
status.id = 'pending-status';
status.textContent = `constructed=${{constructedResponse instanceof Response && constructedRequest instanceof Request}} state=pending`;
main.appendChild(status);
document.body.appendChild(main);
fetch(pendingRequest).then(
  () => {{ status.textContent = 'state=resolved'; }},
  () => {{ status.textContent = 'state=rejected'; }},
);
"#
        ),
    );

    let out = directory.path().join("fetch-pending.json");
    let report_path = directory.path().join("fetch-pending-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    let status = expanded_text_by_id(
        &expanded,
        "src/routes/login.tsx#LoginCard",
        "pending-status",
    )
    .expect("pending status element");
    assert_eq!(status, "constructed=true state=pending");

    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["settled"], true);
    assert_eq!(
        report["network"]["answered"].as_array().map(Vec::len),
        Some(0),
        "{report}"
    );
    assert_eq!(
        report["network"]["failed"].as_array().map(Vec::len),
        Some(0),
        "{report}"
    );
    let pending = report["network"]["pending"]
        .as_array()
        .expect("pending array");
    assert_eq!(pending.len(), 1, "{report}");
    assert_eq!(pending[0]["url"], undeclared_url);
    assert_eq!(pending[0]["init"]["method"], "POST");
    match listener.accept() {
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
        Ok((_, peer)) => panic!("sandbox performed unexpected network connection from {peer}"),
        Err(error) => panic!("unexpected listener error: {error}"),
    }
}

//! HTTP bodies and recorded answers as the bundled worker presents them.
//! The page supplies actual cross-realm values. Only the page and the request
//! ledger are read, so the same cases hold for any implementation of the rules.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

const BASE: &str = "https://generated.example/";

fn execute(script: &str, environment: Value) -> Value {
    let root = tempfile::tempdir().expect("document");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        format!("<!doctype html><body><script type=\"module\">{script}</script></body>"),
    )
    .expect("built document");
    let output = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            base_url: BASE.into(),
            state: json!({"environment":environment}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("execute built requests")
        .output;
    assert_eq!(output["completedWithoutFatalError"], true, "{output}");
    assert_eq!(output["errors"], json!([]));
    output
}

/// Runs an async function body and returns its result with the report.
fn evaluate(script: &str, environment: Value) -> (Value, Value) {
    let output = execute(
        &format!(
            "const failure = (promise) => promise.then(() => null, (error) => error?.name ?? error);
            const value = await (async () => {{{script}}})();
            document.body.dataset.result = JSON.stringify(value);"
        ),
        environment,
    );
    let text = output["tree"]["children"][1]["attributes"]["data-result"]
        .as_str()
        .unwrap_or_else(|| panic!("no result: {output}"));
    (serde_json::from_str(text).expect("result"), output)
}

fn row<'a>(output: &'a Value, ledger: &str, url: &str) -> &'a Value {
    let rows = output["network"][ledger].as_array().expect("ledger");
    let mut found = rows
        .iter()
        .filter(|row| row["url"] == url || row["url"] == format!("{BASE}{url}"));
    let row = found
        .next()
        .unwrap_or_else(|| panic!("missing {url} in {ledger}: {rows:?}"));
    assert!(found.next().is_none(), "repeated {url}");
    row
}

#[test]
fn request_bodies_keep_their_evidence() {
    let output = execute(
        r#"
        const post = (path, body) => fetch(path, {method: "POST", body});
        const query = '{"query":"{ items }"}';
        const bytes = (text) => new TextEncoder().encode(text);
        const data = bytes('!\uFEFF' + query + '?');
        post("view", new DataView(data.buffer, 1, data.byteLength - 2));
        post("array", bytes(query));
        post("two-marks", bytes("\uFEFF\uFEFF" + query));
        post("wide", new Uint16Array([0x7b7d]));
        post("empty-array", new Uint8Array());
        post("string", "\uFEFF" + query);
        post("plain", query);
        post("empty", "");
        post("surrogate", '{"query":"{ items }","note":"\uD800"}');
        post("buffer", bytes(query).buffer);
        const moved = new ArrayBuffer(2);
        structuredClone(moved, {transfer: [moved]});
        post("moved", moved);
        post("digest", await crypto.subtle.digest("SHA-256", new Uint8Array(4)));
        post("invalid", new Uint8Array([0xf0, 0x9f]));
        post("replaced", new Uint8Array([...bytes('{"query":"'), 0xff, 0xf0, 0x9f, ...bytes('"}')]));
        post("limit", "é".repeat(524288));
        post("excess", "é".repeat(524288) + "!");
        post("long", "a".repeat(1048577));
        post("bytes-limit", new Uint8Array(1048576));
        post("bytes-excess", new Uint8Array(1048577));
        post("null", null);
        post("blob", new Blob([query]));
        post("params", new URLSearchParams({query}));
        const form = new FormData();
        form.append("query", query);
        post("form", form);
        const request = (path, body) => new Request(path, {method: "POST", body});
        fetch(request("inherited", query));
        fetch(request("inherited-bytes", bytes("\uFEFF" + query)));
        fetch(request("inherited-blob", new Blob([query])));
        fetch(request("inherited-excess", "a".repeat(1048577)));
        fetch(request("overridden", query), {body: "[]"});
        fetch(request("cleared", query), {body: null});
        const read = request("read", query);
        await read.text();
        fetch(read).catch(() => {});
        "#,
        json!({}),
    );
    let graphql = |query: &str| json!({"graphql":{"query":query,"operationName":null}});
    let found = graphql("{ items }");
    let other = |status: &str| json!({"graphqlBody":status});
    for (path, body, expected) in [
        ("view", true, found.clone()),
        ("array", true, found.clone()),
        ("two-marks", true, other("invalid-json")),
        ("wide", true, other("invalid-json")),
        ("empty-array", true, other("invalid-json")),
        ("string", true, other("invalid-json")),
        ("plain", true, found.clone()),
        ("empty", true, other("invalid-json")),
        ("surrogate", true, found.clone()),
        // An ArrayBuffer of the page belongs to another realm than the worker's.
        ("buffer", true, other("unsupported-body")),
        ("moved", true, other("unsupported-body")),
        ("digest", true, other("invalid-json")),
        ("invalid", true, other("invalid-json")),
        ("replaced", true, graphql("\u{fffd}\u{fffd}")),
        ("limit", true, other("invalid-json")),
        ("excess", true, other("body-over-limit")),
        ("long", true, other("body-over-limit")),
        ("bytes-limit", true, other("invalid-json")),
        ("bytes-excess", true, other("body-over-limit")),
        ("null", false, json!({})),
        ("blob", true, other("unsupported-body")),
        ("params", true, other("unsupported-body")),
        ("form", true, other("unsupported-body")),
        ("inherited", true, found.clone()),
        ("inherited-bytes", true, found.clone()),
        ("inherited-blob", true, found.clone()),
        ("inherited-excess", true, other("body-over-limit")),
        ("overridden", true, other("not-an-object")),
        ("cleared", false, json!({})),
        ("read", true, other("unsupported-body")),
    ] {
        let entry = row(&output, "pending", path);
        assert_eq!(entry["hasBody"], body, "{path}");
        for key in ["graphql", "graphqlBody"] {
            assert_eq!(entry.get(key), expected.get(key), "{path}");
        }
    }
}

#[test]
fn author_headers_come_from_the_replacement_or_the_request() {
    let output = execute(
        r#"
        const unreadable = {[Symbol.iterator]() { throw Error("unreadable field"); }};
        const request = (path) => new Request(path, {headers: {"X-Input": "original"}});
        fetch("none");
        fetch("empty", {headers: {}});
        fetch("record", {headers: {"X-Input": "1"}});
        fetch("tuples", {headers: [["X-Input", "1"]]});
        fetch("list", {headers: new Headers({"X-Input": "1"})});
        fetch("broken", {headers: unreadable});
        fetch(request("inherited"));
        fetch(request("undefined"), {headers: undefined});
        fetch(request("replace"), {headers: []});
        "#,
        json!({}),
    );
    for (path, expected) in [
        ("none", false),
        ("empty", false),
        ("record", true),
        ("tuples", true),
        ("list", true),
        ("broken", true),
        ("inherited", true),
        ("undefined", true),
        ("replace", false),
    ] {
        assert_eq!(
            row(&output, "pending", path)["hasAuthorHeaders"],
            expected,
            "{path}"
        );
    }
}

#[test]
fn responses_stream_once_and_clones_read_again() {
    let (seen, _) = evaluate(
        r#"
        const response = await fetch("mark");
        const copy = response.clone();
        const reader = response.body.getReader();
        const chunks = [];
        for (;;) {
          const {done, value} = await reader.read();
          if (done) break;
          chunks.push(...value);
        }
        reader.releaseLock();
        const again = [response.bodyUsed, await failure(response.text())];
        let cloned;
        try { response.clone(); } catch (error) { cloned = error.name; }
        const bytes = [...new Uint8Array(await copy.clone().arrayBuffer())];
        const text = await copy.text();
        const late = await failure(copy.json());
        const canceled = await fetch("mark");
        await canceled.body.cancel("enough");
        const [left, right] = (await fetch("mark")).body.tee();
        const teed = await Promise.all([left, right].map((body) => new Response(body).text()));
        const parsed = await (await fetch("json")).json();
        const invalid = await failure((await fetch("mark")).json());
        const blob = await (await fetch("mark")).blob();
        return {chunks, again, cloned, bytes, text, late, url: copy.url,
          canceled: await canceled.text().catch((error) => error.name), teed, parsed, invalid,
          blob: [blob instanceof Blob, blob.size, blob.type]};
        "#,
        json!({"resources":{
            "/mark":{"body":"\u{feff}é","contentType":"text/plain"},
            "/json":{"body":{"items":[1]}}
        }}),
    );
    assert_eq!(
        seen,
        json!({
            "chunks":[0xef, 0xbb, 0xbf, 0xc3, 0xa9], "again":[true, "TypeError"],
            "cloned":"TypeError", "bytes":[0xef, 0xbb, 0xbf, 0xc3, 0xa9], "text":"é",
            "late":"TypeError", "url":format!("{BASE}mark"), "canceled":"TypeError",
            "teed":["é", "é"], "parsed":{"items":[1]}, "invalid":"SyntaxError",
            "blob":[true, 5, "text/plain"]
        })
    );
}

#[test]
fn declared_types_follow_headers_and_entities() {
    let (seen, _) = evaluate(
        r#"
        const type = async (path, method) => {
          const response = await fetch(path, {method});
          const request = new XMLHttpRequest();
          request.open(method, path, false);
          request.send();
          return [response.headers.get("content-type"), await response.text(),
            request.getResponseHeader("content-type"), request.responseText];
        };
        const paths = ["default", "given", "blank", "header", "gone", "gone-type", "status"];
        const seen = {};
        for (const path of paths) seen[path] = await type(path, "GET");
        seen.head = await type("default", "HEAD");
        return seen;
        "#,
        json!({"resources":{
            "/default":{"body":[1]},
            "/given":{"body":"a","contentType":"text/plain"},
            "/blank":{"body":"a","contentType":""},
            "/header":{"body":"a","headers":{"Content-Type":"text/css"},"contentType":"text/plain"},
            "/gone":{"status":204,"body":"a"},
            "/gone-type":{"status":204,"contentType":"text/plain"},
            "/status":{"status":404,"contentType":""}
        }}),
    );
    let same = |kind: Value, text: &str| json!([kind, text, kind, text]);
    assert_eq!(
        seen,
        json!({
            "default":same(json!("application/json"), "[1]"),
            "given":same(json!("text/plain"), "a"),
            "blank":same(json!(""), "a"),
            "header":same(json!("text/css"), "a"),
            "gone":same(Value::Null, ""),
            "gone-type":same(json!("text/plain"), ""),
            "status":same(Value::Null, ""),
            "head":same(json!("application/json"), "")
        })
    );
}

#[test]
fn recordings_expose_their_bytes_type_and_final_address() {
    let recording = |fields: Value| {
        let mut entry = json!({"status":"fetched","accessControlAllowOrigin":"*"});
        let all = entry.as_object_mut().expect("recording");
        all.extend(fields.as_object().expect("fields").clone());
        entry
    };
    let (seen, output) = evaluate(
        r#"
        const seen = {};
        for (const name of ["text", "bytes", "moved", "blank", "same", "utf16", "latin"]) {
          const url = "https://api.example/" + name;
          const response = await fetch(url);
          const request = new XMLHttpRequest();
          request.open("GET", url, false);
          request.send();
          seen[name] = [response.type, response.redirected, response.url, response.status,
            response.headers.get("content-type"), await response.clone().text(),
            (await response.arrayBuffer()).byteLength,
            request.responseURL, request.getResponseHeader("content-type"), request.responseText];
        }
        const opaque = await fetch("https://api.example/text", {mode: "no-cors"});
        seen.opaque = [opaque.type, opaque.redirected, opaque.url, opaque.status,
          opaque.headers.get("content-type"), opaque.body, await opaque.text()];
        return seen;
        "#,
        json!({"remoteResources":{
            "https://api.example/text":recording(json!({"body":"é"})),
            "https://api.example/bytes":recording(json!({"body":"ignored","bodyBase64":"77u/w6n/","contentType":"text/plain"})),
            "https://api.example/moved":recording(json!({"body":"a","finalUrl":"https://api.example/end","contentType":"text/plain"})),
            "https://api.example/blank":recording(json!({"body":"","contentType":""})),
            "https://api.example/same":recording(json!({"body":"a","finalUrl":"https://api.example/same"})),
            "https://api.example/utf16":recording(json!({"bodyBase64":"/v8A6Q==","contentType":"text/plain;charset=utf-8"})),
            "https://api.example/latin":recording(json!({"bodyBase64":"6Q==","contentType":"text/plain;charset=windows-1252"})),
        }}),
    );
    let url = |name: &str| format!("https://api.example/{name}");
    let plain = "text/plain";
    let utf8 = "text/plain;charset=utf-8";
    let latin = "text/plain;charset=windows-1252";
    // XHR honors a byte order mark and the charset. fetch text is always UTF-8.
    assert_eq!(
        seen,
        json!({
            "text":["cors", false, url("text"), 200, null, "é", 2, url("text"), null, "é"],
            "bytes":["cors", false, url("bytes"), 200, plain, "é\u{fffd}", 6, url("bytes"), plain, "é\u{fffd}"],
            "moved":["cors", true, url("end"), 200, plain, "a", 1, url("end"), plain, "a"],
            "blank":["cors", false, url("blank"), 200, "", "", 0, url("blank"), null, ""],
            "same":["cors", false, url("same"), 200, null, "a", 1, url("same"), null, "a"],
            "utf16":["cors", false, url("utf16"), 200, utf8, "\u{fffd}\u{fffd}\0\u{fffd}", 4, url("utf16"), utf8, "é"],
            "latin":["cors", false, url("latin"), 200, latin, "\u{fffd}", 1, url("latin"), latin, "é"],
            "opaque":["opaque", false, "", 0, null, null, ""]
        })
    );
    assert_eq!(output["network"]["pending"], json!([]));
    assert_eq!(output["network"]["failed"], json!([]));
}

#[test]
fn unanswered_recordings_reach_their_own_ledger() {
    let script = r#"
        const send = (path, method = "GET", headers = {}) => {
          fetch("https://api.example/" + path, {method, headers}).catch(() => {});
          const request = new XMLHttpRequest();
          request.open(method, "https://api.example/" + path);
          for (const [name, value] of Object.entries(headers)) request.setRequestHeader(name, value);
          request.onerror = () => document.body.append(path + " failed;");
          request.send();
        };
        send("missing");
        send("refused");
        send("unavailable");
        send("posted", "POST");
        send("keyed", "GET", {"X-Key": "1"});
    "#;
    for mode in [Value::Null, json!("failed")] {
        let mut environment = json!({"remoteResources":{
            "https://api.example/refused":{"status":"fetched","body":"a","accessControlAllowOrigin":"https://other.example"},
            "https://api.example/unavailable":{"status":"failed","reason":"the copy is too large"},
            "https://api.example/posted":{"status":"fetched","body":"a","accessControlAllowOrigin":"*"},
            "https://api.example/keyed":{"status":"fetched","body":"a","accessControlAllowOrigin":"*"}
        }});
        let fails = !mode.is_null();
        if fails {
            environment["requests"] = mode;
        }
        let output = execute(script, environment);
        let html = output["html"].as_str().expect("page");
        for (path, answer) in [
            ("missing", None),
            ("refused", Some("remote-resource")),
            ("unavailable", fails.then_some("state")),
            ("posted", fails.then_some("state")),
            ("keyed", fails.then_some("state")),
        ] {
            let ledger = if answer.is_some() {
                "failed"
            } else {
                "pending"
            };
            let url = format!("https://api.example/{path}");
            let rows: Vec<_> = ["answered", "failed", "pending"]
                .iter()
                .flat_map(|name| {
                    let rows = output["network"][name].as_array().expect("ledger");
                    rows.iter().map(move |row| (*name, row))
                })
                .filter(|(_, row)| row["url"] == url)
                .collect();
            assert_eq!(rows.len(), 2, "{path}: {rows:?}");
            for (name, row) in &rows {
                assert_eq!(*name, ledger, "{path}: {row}");
                if let Some(source) = answer {
                    assert_eq!(row["source"], source, "{path}");
                }
            }
            // fetch and XMLHttpRequest give the same reason, except for their own names.
            let reason = |row: &Value| {
                let text = row["reason"].as_str().expect("reason");
                text.replace("XMLHttpRequest", "fetch")
            };
            assert_eq!(reason(rows[0].1), reason(rows[1].1), "{path}");
            assert_eq!(
                html.contains(&format!("{path} failed;")),
                answer.is_some(),
                "{path}"
            );
        }
    }
}

#[test]
fn aborts_precede_and_interrupt_body_reads() {
    let (seen, output) = evaluate(
        r#"
        const early = AbortSignal.abort("early");
        const first = await fetch("early", {method: "POST", body: "a", signal: early})
          .catch((error) => error);
        // The signal fires while the inherited body is still being read.
        const during = new AbortController();
        const request = new Request("during", {method: "POST", body: new Blob(["{}"])});
        const reading = fetch(request, {signal: during.signal}).catch((error) => error);
        during.abort("during");
        const second = await reading;
        const later = new AbortController();
        const waiting = fetch("later", {method: "POST", body: new Uint8Array([123, 125]),
          signal: later.signal}).catch((error) => error.name);
        await new Promise((resolve) => setTimeout(resolve));
        later.abort();
        const answered = new AbortController();
        const response = await fetch("answer", {signal: answered.signal});
        answered.abort();
        const xhr = new XMLHttpRequest();
        const events = [];
        for (const type of ["abort", "error", "load", "loadend"]) {
          xhr.addEventListener(type, () => events.push(type));
        }
        xhr.open("POST", "xhr");
        xhr.send(new Uint8Array([123, 125]));
        xhr.abort();
        return [first, second, await waiting, await response.text(), events, xhr.readyState];
        "#,
        json!({"resources":{"/answer":{"body":"kept"}}}),
    );
    assert_eq!(
        seen,
        json!([
            "early",
            "during",
            "AbortError",
            "kept",
            ["abort", "loadend"],
            0
        ])
    );
    assert_eq!(output["network"]["pending"], json!([]));
    assert_eq!(output["network"]["failed"], json!([]));
}

#[test]
fn direct_form_data_bodies_remain_non_text_in_both_ledgers() {
    let output = execute(
        r#"
const data = new FormData();
data.append("name", "profile");
fetch("/form-fetch", {method: "POST", body: data});
const xhr = new XMLHttpRequest();
xhr.open("POST", "/form-xhr");
xhr.send(data);
"#,
        json!({}),
    );
    for (path, kind) in [("form-fetch", "fetch"), ("form-xhr", "XMLHttpRequest")] {
        let entry = row(&output, "pending", path);
        assert_eq!(entry["type"], kind, "{entry}");
        assert_eq!(entry["hasBody"], true, "{entry}");
        assert_eq!(entry["graphqlBody"], "unsupported-body", "{entry}");
    }
}

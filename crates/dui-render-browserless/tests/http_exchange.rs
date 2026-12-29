//! Run the independent HTTP rules before integrating the shared worker Wasm.
#[path = "../../../adapters/browserless-execute/network/exchange/mod.rs"]
mod exchange;

use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use exchange::body::{self, Headers, Input};
use serde_json::{Value, json};
use std::fs;

/// The page supplies actual cross-realm values. The ledger is the observable
/// result, including failures which never produce a Response.
#[test]
fn request_evidence_agrees_with_the_document_before_and_after_binding() {
    let root = tempfile::tempdir().expect("document");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><body><script type="module">
        const post = (path, body) => fetch(path, {method:"POST", body});
        const data = new TextEncoder().encode('!\uFEFF{"query":"{ items }"}?');
        post("/view", new DataView(data.buffer, 1, data.byteLength - 2));
        post("/string", '\uFEFF{"query":"{ items }"}');
        post("/invalid", new Uint8Array([0xf0, 0x9f]));
        post("/limit", "é".repeat(524288));
        post("/excess", "é".repeat(524288) + "!");
        fetch("/broken", {headers:{[Symbol.iterator](){throw Error("unreadable field");}}});
        fetch(new Request("/replace", {headers:{"X-Input":"original"}}), {headers:[]});
    </script></body>"#,
    )
    .expect("built document");
    let output = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            base_url: "https://generated.example/".into(),
            state: json!({"environment":{}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("execute built requests")
        .output;
    assert_eq!(output["completedWithoutFatalError"], true, "{output}");
    assert_eq!(output["errors"], json!([]));
    let pending = output["network"]["pending"]
        .as_array()
        .expect("pending requests");
    assert_eq!(pending.len(), 7, "{pending:?}");
    let entry = |path: &str| {
        let url = format!("https://generated.example/{path}");
        pending
            .iter()
            .find(|row| row["url"] == url)
            .unwrap_or_else(|| panic!("missing {path}"))
    };
    let payload = "\u{feff}{\"query\":\"{ items }\"}";
    let original: Vec<_> = payload.encode_utf16().collect();
    let limit = 1_048_576;
    let boundary = vec![0xe9; limit / 2];
    let mut excess = boundary.clone();
    excess.push(33);
    for (path, input) in [
        ("view", Input::Bytes(payload.as_bytes())),
        ("string", Input::String(&original)),
        ("invalid", Input::Bytes(&[0xf0, 0x9f])),
        ("limit", Input::String(&boundary)),
        ("excess", Input::String(&excess)),
    ] {
        let row = entry(path);
        assert_eq!(row["hasBody"], true, "{path}");
        match body::evidence(input, limit) {
            body::Evidence::Text(text) => {
                let decoded = String::from_utf16(&text).expect("decoded text");
                if let Ok(query) = serde_json::from_str::<Value>(&decoded) {
                    assert_eq!(row["graphql"]["query"], query["query"], "{path}");
                    assert!(row.get("graphqlBody").is_none());
                } else {
                    assert_eq!(row["graphqlBody"], "invalid-json", "{path}");
                }
            }
            body::Evidence::OverLimit => {
                assert_eq!(row["graphqlBody"], "body-over-limit", "{path}")
            }
            body::Evidence::Absent | body::Evidence::Unsupported => {
                panic!("unexpected input for {path}")
            }
        }
    }
    for (name, source) in [("broken", Headers::Unreadable), ("replace", Headers::Empty)] {
        assert_eq!(
            entry(name)["hasAuthorHeaders"],
            body::author_headers(source, || Headers::Present)
        );
    }
}

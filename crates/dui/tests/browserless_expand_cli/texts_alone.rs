//! Pages whose application puts nothing but a text into the elements that its document has.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use serde_json::Value;
use std::fs;

/// What comes of a document whose body is `body` when `script` runs: the execution and the model.
fn open(body: &str, script: &str) -> (Value, String) {
    let html = format!(
        r#"<!doctype html><html><head><title>Notes</title></head><body>{body}<script type="module" src="/assets/index.js"></script></body></html>"#
    );
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, &html, &html, script, &[]);
    let out = root.join("expanded.json");
    let (response, _) = run_document_app_expand(root, "index.html#document", &out, &[]);
    let model = fs::read_to_string(&out).expect("model");
    (response["execution"].clone(), model)
}

#[test]
fn a_text_in_an_element_of_the_document_is_a_page() {
    for (body, script) in [
        (
            "<main></main>",
            "document.querySelector('main').textContent = 'three notes'",
        ),
        (
            "<main> </main>",
            "document.querySelector('main').firstChild.data = 'three notes'",
        ),
        (
            "<main>Loading</main>",
            "document.querySelector('main').textContent = 'three notes'",
        ),
    ] {
        let (execution, model) = open(body, script);
        assert_eq!(execution["status"], "executed", "{body} {execution}");
        assert!(model.contains("three notes"), "{body}");
        assert!(!model.contains("Loading"), "{body}");
        let evidence = &execution["evidence"];
        assert!(evidence["drawsNothing"].is_null(), "{evidence}");
    }
}

#[test]
fn a_text_that_nobody_can_see_is_none() {
    let note = |text: &str| format!("document.querySelector('main').textContent = '{text}'");
    for (body, script) in [
        ("<main></main>", note("  ")),
        (r#"<main style="display:none"></main>"#, note("three notes")),
        (
            "<main></main><noscript>Turn scripts on</noscript>",
            String::new(),
        ),
    ] {
        let (execution, _) = open(body, &script);
        let reason = execution["reason"].as_str().unwrap_or_default();
        assert!(
            reason.starts_with("execution-mount-unproven"),
            "{body} {execution}"
        );
        assert!(reason.contains("it draws nothing"), "{body} {execution}");
    }
}

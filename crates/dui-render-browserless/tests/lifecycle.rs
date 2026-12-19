use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

fn fixture_root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/html-lifecycle")
        .join(name)
}

fn run_fixture(name: &str) -> Value {
    let root = fixture_root(name);
    BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.clone(),
            html: root.join("index.html"),
            width: 800,
            height: 600,
            document_scripts: true,
            state: json!({
                "environment": {},
                "_duiDeferredScripts": match name {
                    "mixed-defer-module-order" | "ready-states" => 2,
                    _ => 0,
                },
            }),
            ..BrowserlessExecutionJob::default()
        })
        .expect("worker")
        .output
}

fn pre_contents(html: &str) -> &str {
    let start_tag = "<pre id=\"out\">";
    let start = html.find(start_tag).expect("output pre start") + start_tag.len();
    let end = html[start..].find("</pre>").expect("output pre end") + start;
    &html[start..end]
}

fn expected_lifecycle_events() -> Value {
    json!([
        {"type":"readystatechange","target":"document","readyState":"interactive"},
        {"type":"DOMContentLoaded","target":"document","readyState":"interactive"},
        {"type":"readystatechange","target":"document","readyState":"complete"},
        {"type":"load","target":"window","readyState":"complete"},
        {"type":"pageshow","target":"window","readyState":"complete","persisted":false},
    ])
}

fn assert_fixture(name: &str) {
    let root = fixture_root(name);
    let reference: Value = serde_json::from_str(
        &fs::read_to_string(root.join("reference.json")).expect("reference data"),
    )
    .expect("reference json");
    let output = run_fixture(name);
    assert_eq!(
        output["completedWithoutFatalError"],
        Value::Bool(true),
        "{output}"
    );
    let html = output["html"].as_str().expect("html");
    let observed: Value = serde_json::from_str(pre_contents(html)).expect("observed events");
    assert_eq!(observed, reference["events"]);
    let suffix = reference["targetAttributesSuffix"]
        .as_str()
        .expect("target attribute evidence");
    if !suffix.is_empty() {
        assert!(html.contains(suffix), "{html}");
    }
    assert_eq!(
        output["lifecycle"]["phases"],
        json!(["loading", "interactive", "complete"])
    );
    assert_eq!(output["lifecycle"]["events"], expected_lifecycle_events());
}

macro_rules! lifecycle_fixture {
    ($test_name:ident, $fixture:literal) => {
        #[test]
        fn $test_name() {
            assert_fixture($fixture);
        }
    };
}

lifecycle_fixture!(inline_module_load_listener_runs, "inline-module-load");
lifecycle_fixture!(
    external_module_domcontentloaded_listener_runs,
    "external-module-domcontentloaded"
);
lifecycle_fixture!(
    mixed_defer_and_module_scripts_keep_document_order,
    "mixed-defer-module-order"
);
lifecycle_fixture!(async_module_runs_before_load, "async-module");
lifecycle_fixture!(ready_states_are_visible_to_each_script_kind, "ready-states");

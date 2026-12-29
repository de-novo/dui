//! Runs small built documents through the worker and reads the output it reports.

use crate::BrowserlessRenderer;
use dui_ports::{BrowserlessExecutionJob, Renderer as _};
use serde_json::Value;
use std::{fs, time::Duration};

mod bodies;
mod dom;
mod errors;
mod fixed_inputs;
mod fonts;
mod limits;
mod missing_accessors;
mod names;
mod popover;
mod rendered_text;
mod resources;
mod scheduling;
mod script_effects;
mod server;
mod settle;
mod snapshot;
mod timers;
mod viewport;
mod windows;

fn tree_node_with_id<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
    if node
        .get("attributes")
        .and_then(|attributes| attributes.get("id"))
        .and_then(Value::as_str)
        == Some(id)
    {
        return Some(node);
    }
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            if let Some(found) = tree_node_with_id(child, id) {
                return Some(found);
            }
        }
    }
    None
}

fn run_timer_fixture(script: &str) -> serde_json::Value {
    run_resource_fixture(script, serde_json::json!({"resources": {}}), &[])
}

fn run_resource_fixture(
    script: &str,
    environment: serde_json::Value,
    files: &[(&str, &[u8])],
) -> serde_json::Value {
    run_selected_fixture(
        script,
        serde_json::json!({"environment": environment}),
        files,
    )
}

fn run_selected_fixture(
    script: &str,
    state: serde_json::Value,
    files: &[(&str, &[u8])],
) -> serde_json::Value {
    run_observed_fixture(script, state, files, None)
}

fn run_observed_fixture(
    script: &str,
    state: serde_json::Value,
    files: &[(&str, &[u8])],
    probe: Option<&str>,
) -> serde_json::Value {
    let directory = tempfile::tempdir().expect("fixture");
    let build = directory.path().join("build");
    fs::create_dir_all(&build).expect("build");
    for (name, bytes) in files {
        let file = build.join(name);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent).expect("resource directory");
        }
        fs::write(file, bytes).expect("resource");
    }
    let html = build.join("index.html");
    fs::write(
            &html,
            format!(
                r#"<!doctype html><html><head><script type="module">{script}</script></head><body></body></html>"#
            ),
        )
        .expect("html");
    let job = BrowserlessExecutionJob {
        served: false,
        served_address: None,
        artifact_root: build.clone(),
        html,
        module: None,
        project_root: None,
        base_url: "https://dui.local/".into(),
        width: 800,
        height: 600,
        state,
        bootstrap_js: None,
        measurement_feedback: None,
        probe_global: probe.map(str::to_owned),
        document_scripts: true,
        shell_classic_scripts: false,
        timeout: Duration::from_secs(10),
        wall_backstop: None,
        memory_cap_bytes: 512 * 1024 * 1024,
        output_size_cap_bytes: 64 * 1024 * 1024,
        opened_with: None,
        cancellation: None,
    };
    let mut renderer = BrowserlessRenderer::new();
    renderer
        .execute_browserless(&job)
        .expect("execution")
        .output
}

fn order_recorder(script: &str) -> String {
    format!(
        "function mark(name){{document.body.setAttribute('data-order',(document.body.getAttribute('data-order')||'')+name+';');}}\n{script}"
    )
}

fn order_attribute(output: &serde_json::Value) -> String {
    let html = output["html"].as_str().expect("html");
    let marker = "data-order=\"";
    let start = html
        .find(marker)
        .map(|index| index + marker.len())
        .expect("data-order attribute");
    let rest = &html[start..];
    let end = rest.find('"').expect("data-order closing quote");
    rest[..end].to_string()
}

fn evaluate(script: &str) -> serde_json::Value {
    let report = run_timer_fixture(&format!(
        r#"
      const result = document.createElement('main');
      result.id = 'fixed-input';
      document.body.appendChild(result);
      (async () => {{ {script} }})().then(value => result.setAttribute('data-value', JSON.stringify(value)));
    "#
    ));
    let node = tree_node_with_id(&report["tree"], "fixed-input").expect("result");
    let value = node["attributes"]["data-value"]
        .as_str()
        .unwrap_or_else(|| panic!("{report}"));
    serde_json::from_str(value).expect("serialized value")
}

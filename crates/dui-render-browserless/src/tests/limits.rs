//! Heap, RSS and locale limits of a worker process.

use super::tree_node_with_id;
use crate::{
    BrowserlessRenderer,
    client::posix_locale,
    process::{old_space_mebibytes, rss_safety_cap_bytes},
};
use dui_ports::{BrowserlessExecutionJob, Renderer as _};
use std::{fs, time::Duration};

#[test]
fn old_space_leaves_headroom_inside_the_heap_cap() {
    assert_eq!(old_space_mebibytes(512 * 1024 * 1024), 384);
    assert_eq!(old_space_mebibytes(384 * 1024 * 1024), 288);
    assert_eq!(old_space_mebibytes(64 * 1024 * 1024), 64);
}

#[test]
fn rss_safety_cap_stays_above_the_deterministic_heap_cap() {
    assert_eq!(rss_safety_cap_bytes(384 * 1024 * 1024), 768 * 1024 * 1024);
    assert_eq!(rss_safety_cap_bytes(64 * 1024 * 1024), 512 * 1024 * 1024);
}

#[test]
fn posix_locale_preserves_the_selected_bcp47_tag() {
    assert_eq!(posix_locale("ko-KR"), "ko_KR.UTF-8");
    assert_eq!(posix_locale("zh-Hant-TW"), "zh_Hant_TW.UTF-8");
}

#[test]
fn memory_checkpoints_are_reported_without_exposing_gc_to_the_guest() {
    let directory = tempfile::tempdir().expect("fixture");
    let build = directory.path().join("build");
    fs::create_dir_all(&build).expect("build");
    let html = build.join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><html><head><script type="module">
const probe = document.createElement('div');
probe.id = 'gc-probe';
probe.setAttribute('data-gc', typeof gc);
document.body.appendChild(probe);
</script></head><body></body></html>"#,
    )
    .expect("html");
    let job = document_job(build, html);
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer.execute_browserless(&job).expect("execution");
    assert_eq!(output.output["settled"], true, "{}", output.output);
    let probe = tree_node_with_id(&output.output["tree"], "gc-probe").expect("probe");
    assert_eq!(probe["attributes"]["data-gc"], "undefined", "{probe}");
    check_memory_evidence(&output.output);
    let memory = output.output["memory"]
        .as_object()
        .expect("memory evidence");
    assert_eq!(memory["capBytes"], 512 * 1024 * 1024, "{memory:?}");
    assert_eq!(
        memory["measured"], "v8-heap-used-plus-external-after-forced-gc",
        "{memory:?}"
    );
    let checkpoints = memory["checkpoints"].as_array().expect("checkpoints");
    assert!(
        checkpoints
            .iter()
            .any(|entry| entry["checkpoint"] == "output"),
        "{checkpoints:?}"
    );
    assert!(
        checkpoints
            .iter()
            .all(|entry| entry["measuredBytes"].as_u64().unwrap_or(u64::MAX) <= 512 * 1024 * 1024),
        "{checkpoints:?}"
    );
}

/// Reconstruct the first maximum independently from the raw V8 samples.
pub(super) fn check_memory_evidence(output: &serde_json::Value) {
    let memory = &output["memory"];
    let checkpoints = memory["checkpoints"].as_array().expect("memory samples");
    let mut peak = checkpoints.first().expect("at least one sample");
    for sample in checkpoints {
        let heap = sample["heapBytes"].as_u64().expect("heap");
        let external = sample["externalBytes"].as_u64().expect("external");
        assert_eq!(sample["measuredBytes"], heap + external);
        assert_eq!(sample["capBytes"], memory["capBytes"]);
        if heap + external > peak["measuredBytes"].as_u64().expect("maximum") {
            peak = sample;
        }
    }
    assert_eq!(&memory["peak"], peak);
}

#[test]
fn document_failure_preserves_the_sample_that_exceeded_the_cap() {
    let directory = tempfile::tempdir().expect("fixture");
    let html = directory.path().join("index.html");
    fs::write(&html, "<!doctype html><main>test</main>").expect("html");
    let mut job = document_job(directory.path().to_owned(), html);
    job.memory_cap_bytes = 1024 * 1024;
    let output = BrowserlessRenderer::new()
        .execute_browserless(&job)
        .expect("structured failure")
        .output;
    check_memory_evidence(&output);
    let failure = &output["failure"];
    assert_eq!(failure["code"], "memory-cap-exceeded");
    let error = &failure["error"];
    assert_eq!(error["name"], "MemoryCapExceeded");
    for field in ["capBytes", "measuredBytes", "checkpoint"] {
        assert_eq!(error[field], output["memory"]["peak"][field]);
    }
    assert!(error["measuredBytes"].as_u64().expect("bytes") > job.memory_cap_bytes);
}

fn document_job(build: std::path::PathBuf, html: std::path::PathBuf) -> BrowserlessExecutionJob {
    BrowserlessExecutionJob {
        served: false,
        served_address: None,
        artifact_root: build,
        html,
        module: None,
        project_root: None,
        base_url: "https://dui.local/".into(),
        width: 800,
        height: 600,
        state: serde_json::json!({"environment":{"resources":{}}}),
        bootstrap_js: None,
        measurement_feedback: None,
        probe_global: None,
        document_scripts: false,
        shell_classic_scripts: false,
        timeout: Duration::from_secs(10),
        wall_backstop: None,
        memory_cap_bytes: 512 * 1024 * 1024,
        output_size_cap_bytes: 64 * 1024 * 1024,
        opened_with: None,
        cancellation: None,
    }
}

/// Why a page with `script` ends, which never ends by itself.
fn end_of(script: &str, timeout: Duration, wall_backstop: Duration) -> String {
    let directory = tempfile::tempdir().expect("fixture");
    let artifact_root = directory.path().to_owned();
    let html = artifact_root.join("index.html");
    fs::write(&html, format!("<!doctype html><script>{script}</script>")).expect("html");
    let job = BrowserlessExecutionJob {
        artifact_root,
        html,
        document_scripts: true,
        state: serde_json::json!({"environment": {}}),
        timeout,
        wall_backstop: Some(wall_backstop),
        ..BrowserlessExecutionJob::default()
    };
    let error = BrowserlessRenderer::new()
        .execute_browserless(&job)
        .expect_err("the page never ends by itself");
    error.to_string()
}

/// The backstop is so far away that also a busy machine gives the page its budget before it.
#[test]
fn an_endless_script_ends_at_its_processor_budget() {
    let reason = end_of(
        "for (;;);",
        Duration::from_millis(500),
        Duration::from_secs(120),
    );
    assert!(reason.contains("timeout-exceeded: cpu time"), "{reason}");
    assert!(reason.contains("the 500 ms work budget"), "{reason}");
}

/// The budget is so large that also a slow machine starts the page with less of it.
#[test]
fn a_script_that_waits_without_end_ends_at_the_wall_clock_backstop() {
    let reason = end_of(
        "Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 600000);",
        Duration::from_secs(60),
        Duration::from_secs(3),
    );
    let expected = "timeout-exceeded: wall-clock backstop 3000 ms";
    assert!(reason.contains(expected), "{reason}");
}

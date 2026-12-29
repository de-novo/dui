//! Time and memory limits of one execution.

use crate::fixture::{base64_png, run_expand, successful_script, write_fixture};
use serde_json::Value;
use std::{fs, path::Path};

#[test]
fn timeout_marks_execution_failed_and_static_fallback_is_labelled() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "while (true) {}");
    let out = directory.path().join("fallback.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execute-timeout-ms", "150"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    let reason = response["execution"]["reason"].as_str().expect("a reason");
    // The page never ends by itself. On a busy machine it can get so little of the processor that
    // the wall-clock backstop comes first. That the processor limit ends it when it can get there
    // is what `an_endless_script_ends_at_its_processor_budget` of the renderer proves.
    let limit = if reason.starts_with("timeout-exceeded: cpu time") {
        "cpu-time"
    } else {
        assert!(
            reason.starts_with("timeout-exceeded: wall-clock backstop 900 ms"),
            "{reason}"
        );
        "wall-clock"
    };
    // A spent work budget is labelled as a resource limit, never read as a model change.
    assert_eq!(response["execution"]["resourceLimit"], limit);
    assert_eq!(response["execution"]["fallback"], "static-labelled");
    let bytes = fs::read(out).expect("fallback output");
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("execution-failed"));
    assert!(text.contains("static expansion used as the labelled fallback"));
    assert!(!text.contains("data-dui-provenance"));
}

/// `script`, then a block of the worker thread that uses no CPU, the way a loaded machine or
/// a cold disk stalls it. The block comes last so the script's own source positions do not
/// move.
fn stalled(milliseconds: u32, script: &str) -> String {
    format!(
        "{script}\nAtomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, {milliseconds});\n"
    )
}

#[test]
fn a_stalled_worker_inside_its_cpu_budget_still_executes() {
    // Before #948 the limit was wall-clock time: this worker spends 2.5 s of wall clock per
    // run, past a 2 s budget, while using far less CPU. It must complete, with the same
    // model an unstalled run gives.
    let budget = ["--execute", "--execute-timeout-ms", "2000"];
    let stalled_dir = tempfile::tempdir().expect("tempdir");
    write_fixture(stalled_dir.path(), &stalled(2500, successful_script()));
    let stalled_out = stalled_dir.path().join("stalled.json");
    let (response, stderr) = run_expand(stalled_dir.path(), &stalled_out, &budget);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{}",
        response["execution"]
    );
    assert!(response["execution"].get("resourceLimit").is_none());
    let evidence = &response["execution"]["evidence"];
    let cpu = evidence["cpuMs"]
        .as_u64()
        .expect("worker cpu time evidence");
    assert!(cpu < 2000, "cpu {cpu} ms is inside the budget");
    assert!(
        evidence["wallMs"]
            .as_f64()
            .is_some_and(|wall| wall >= 2500.0),
        "the worker really stalled: {evidence}"
    );

    let plain_dir = tempfile::tempdir().expect("tempdir");
    write_fixture(plain_dir.path(), successful_script());
    let plain_out = plain_dir.path().join("plain.json");
    let (plain, stderr) = run_expand(plain_dir.path(), &plain_out, &budget);
    assert_eq!(plain["execution"]["status"], "executed", "{stderr} {plain}");
    let tree = |path: &Path| {
        let mut model: Value =
            serde_json::from_slice(&fs::read(path).expect("model")).expect("json");
        model["components"].take()
    };
    assert_eq!(tree(&stalled_out), tree(&plain_out));
}

#[test]
fn a_worker_that_never_progresses_hits_the_labelled_wall_clock_backstop() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &stalled(600_000, successful_script()));
    let out = directory.path().join("blocked.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execute-timeout-ms", "1500"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert_eq!(response["execution"]["resourceLimit"], "wall-clock");
    assert!(
        response["execution"]["reason"].as_str().is_some_and(
            |reason| reason.starts_with("timeout-exceeded: wall-clock backstop 9000 ms")
        ),
        "{}",
        response["execution"]["reason"]
    );
}

#[test]
fn memory_cap_marks_execution_failed_and_static_fallback_is_labelled() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        "globalThis.keep=[]; for (let i=0;i<24;i+=1) { const bytes=new Uint8Array(8*1024*1024); bytes.fill(1); keep.push(bytes); }",
    );
    let out = directory.path().join("memory-fallback.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execute-memory-mb", "192"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("memory-cap-exceeded")),
        "the worker memory checkpoint must report the measured heap and the cap: {}",
        response["execution"]["reason"]
    );
    assert_eq!(response["execution"]["resourceLimit"], "memory");
    let bytes = fs::read(out).expect("fallback output");
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("execution-failed"));
}

#[test]
fn memory_cap_reclaims_temporary_external_buffers_before_the_verdict() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
        (() => {
            const scratch = new Uint8Array(128 * 1024 * 1024);
            scratch[0] = 17;
            const main = document.createElement('main');
            main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
            main.textContent = String(scratch[0]);
            document.getElementById('root').appendChild(main);
        })();
        "#,
    );
    let out = directory.path().join("released.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execute-memory-mb", "128"],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
}

#[test]
fn memory_cap_decision_is_deterministic_for_the_same_input() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        "globalThis.keep=[]; for (let i=0;i<24;i+=1) { const bytes=new Uint8Array(8*1024*1024); bytes.fill(1); keep.push(bytes); }",
    );
    let mut decisions = Vec::new();
    for _ in 0..2 {
        let out = directory.path().join("memory-determinism.json");
        let (response, stderr) = run_expand(
            directory.path(),
            &out,
            &["--execute", "--execute-memory-mb", "192"],
        );
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        let reason = response["execution"]["reason"]
            .as_str()
            .expect("memory reason");
        assert!(
            reason.contains("heap+external ")
                && reason.contains(" bytes exceeds 201326592 bytes")
                && reason.contains("checkpoint module-evaluated"),
            "memory failure must name the measured heap+external bytes, cap, and fixed checkpoint: {reason}"
        );
        decisions.push((
            response["execution"]["status"].clone(),
            response["execution"]["resourceLimit"].clone(),
            reason.starts_with("memory-cap-exceeded:"),
        ));
    }
    assert_eq!(
        decisions[0], decisions[1],
        "same input changed the memory-cap decision"
    );
}

#[test]
fn executed_images_above_the_individual_asset_bound_are_not_materialized() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        "const main=document.createElement('main'); main.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard'); const img=document.createElement('img'); img.setAttribute('src','/big.png'); img.setAttribute('alt','too large'); main.appendChild(img); document.body.appendChild(main);",
    );
    let mut big_png = base64_png();
    big_png.resize(8 * 1024 * 1024 + 1, 0);
    fs::write(directory.path().join("project/big.png"), big_png).expect("large image");
    let out = directory.path().join("bounded-executed.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let text = expanded.to_string();
    assert!(text.contains("too large"), "{text}");
    assert!(
        !text.contains("\"assetSrc\""),
        "an image over 8 MiB must stay unmaterialized: {text}"
    );
}

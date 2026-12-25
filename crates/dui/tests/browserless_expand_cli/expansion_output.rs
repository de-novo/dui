//! What `dui expand` writes and which of its options select the run.

use crate::expanded::read_expanded;
use crate::fixture::{run_expand, successful_script, write_fixture};
use serde_json::Value;
use std::{fs, process::Command};

#[test]
fn compact_expansion_keeps_the_model_summary_and_explicit_cascade_report() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(root, "");
    let out = root.join("model.json");
    let cascade = root.join("cascade.json");
    let flags = ["--cascade-report", cascade.to_str().expect("path")];
    let (mut full, stderr) = run_expand(root, &out, &flags);
    assert_eq!(full["status"], "ok", "{stderr}");
    assert!(
        full.as_object_mut()
            .expect("summary")
            .remove("report")
            .is_some_and(|r| r.is_object())
    );
    let original_model = fs::read(&out).expect("model");
    let original_cascade = fs::read(&cascade).expect("cascade");
    fs::remove_file(&out).expect("remove model");
    fs::remove_file(&cascade).expect("remove cascade");
    let (compact, stderr) =
        run_expand(root, &out, &[flags[0], flags[1], "--omit-expansion-report"]);
    assert_eq!(compact, full, "{stderr}");
    assert_eq!(fs::read(out).expect("compact model"), original_model);
    assert_eq!(
        fs::read(cascade).expect("explicit cascade"),
        original_cascade
    );
}

#[test]
fn compact_expansion_requires_output_and_preserves_labelled_failure() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(root, "throw new Error('fixture failure');");
    let invalid = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg("expand")
        .arg(root.join("model/source-model.json"))
        .args([
            "--component",
            "src/routes/login.tsx#LoginCard",
            "--omit-expansion-report",
        ])
        .output()
        .expect("expand");
    assert_eq!(invalid.status.code(), Some(2));
    let error: Value = serde_json::from_slice(&invalid.stdout).expect("structured error");
    assert_eq!(error["reason"], "--omit-expansion-report requires --out");
    let details = root.join("execution.json");
    let out = root.join("expanded.json");
    let (compact, stderr) = run_expand(
        root,
        &out,
        &[
            "--execute",
            "--omit-expansion-report",
            "--execution-report",
            details.to_str().expect("path"),
        ],
    );
    assert_eq!(compact["status"], "ok", "{stderr}");
    assert!(compact.get("report").is_none());
    assert_eq!(compact["execution"]["status"], "execution-failed");
    assert_eq!(compact["execution"]["fallback"], "static-labelled");
    assert!(compact["execution"]["reason"].is_string());
    assert!(out.is_file());
    assert!(details.is_file());
}

#[test]
fn verification_only_expansion_skips_only_the_rejected_output() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(root, "throw new Error('rejected');");
    let out = root.join("out.json");
    let details = root.join("details.json");
    let flags = [
        "--execute",
        "--omit-expansion-report",
        "--omit-static-fallback",
        "--execution-report",
        details.to_str().expect("path"),
    ];
    for invalid in [
        vec![flags[2]],
        vec![flags[0], flags[2]],
        vec![flags[1], flags[2]],
        vec![flags[0], flags[1], flags[2], "--cascade-report", "bad.json"],
    ] {
        let (response, _) = run_expand(root, &out, &invalid);
        assert!(
            response["reason"]
                .as_str()
                .is_some_and(|r| r.contains("--omit-static-fallback"))
        );
    }
    fs::write(&out, "previous model").expect("prior output");
    let (rejected, stderr) = run_expand(root, &out, &flags);
    assert_eq!(
        rejected["status"], "execution-failed",
        "{stderr} {rejected}"
    );
    assert_eq!(rejected["execution"]["status"], "execution-failed");
    assert_eq!(rejected["execution"]["fallback"], "omitted");
    assert!(rejected["execution"]["reason"].is_string());
    assert!(rejected["output"].is_null());
    assert_eq!(fs::read(&out).expect("previous"), b"previous model");
    assert!(details.is_file());
    write_fixture(root, successful_script());
    let (accepted, stderr) = run_expand(root, &out, &flags);
    assert_eq!(
        accepted["execution"]["status"], "executed",
        "{stderr} {accepted}"
    );
    assert_eq!(accepted["status"], "ok");
    assert!(read_expanded(&out)["components"].is_array());
}

#[test]
fn execute_is_explicit_deterministic_materializes_images_and_leaves_unknown_pending() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), successful_script());
    let static_out = directory.path().join("static.json");
    let (static_response, _) = run_expand(directory.path(), &static_out, &[]);
    assert_eq!(static_response["execution"]["status"], "off");
    let static_bytes = fs::read(&static_out).expect("static output");
    assert!(!String::from_utf8_lossy(&static_bytes).contains("data-dui-provenance"));

    let first = directory.path().join("executed-1.json");
    let report = directory.path().join("execution-report.json");
    let report_arg = format!("--execution-report={}", report.display());
    // This CLI uses separated flag values, not `--flag=value` forms.
    let (first_response, first_stderr) = run_expand(
        directory.path(),
        &first,
        &[
            "--execute",
            "--execution-report",
            report_arg
                .strip_prefix("--execution-report=")
                .expect("report prefix"),
        ],
    );
    assert_eq!(first_response["status"], "ok", "{first_stderr}");
    assert_eq!(first_response["execution"]["status"], "executed");
    let first_bytes = fs::read(&first).expect("first output");
    for index in 2..=4 {
        let repeated = directory.path().join(format!("executed-{index}.json"));
        let (response, stderr) = run_expand(directory.path(), &repeated, &["--execute"]);
        assert_eq!(response["status"], "ok", "{stderr}");
        assert_eq!(
            first_bytes,
            fs::read(&repeated).expect("repeated output"),
            "the same explicit execution input must produce byte-identical expanded output"
        );
    }
    let bytes = fs::read(&first).expect("executed output");
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        text.contains("asset-"),
        "executed image is materialized: {text}"
    );
    assert!(text.contains("data-dui-provenance"));
    let report: Value =
        serde_json::from_slice(&fs::read(report).expect("execution report")).expect("report json");
    // Only the request to an unknown server waits; the build has no such picture, so it failed.
    let pending = report["network"]["pending"].as_array().expect("pending");
    assert_eq!(pending.len(), 1, "{pending:?}");
    assert!(pending[0].to_string().contains("/api/unanswered"));
    assert_eq!(report["settled"], true);
    assert_eq!(report["completedWithoutFatalError"], true);
}

#[test]
fn all_screens_runs_local_client_by_default_and_honors_static_opt_out() {
    let temp = tempfile::tempdir().expect("fixture directory");
    let root = temp.path();
    write_fixture(root, successful_script());
    let model_path = root.join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("read")).expect("model");
    let component = &model["components"][0];
    model["screens"] = serde_json::json!([{"id":"arbitrary","name":"Example","route":"/","component":component["id"],"origin":"syntax","location":component["location"]}]);
    fs::write(&model_path, model.to_string()).expect("screen");
    for flags in [vec![], vec!["--execute"], vec!["--no-execute"]] {
        let out = root.join("archive.json");
        let result = Command::new(env!("CARGO_BIN_EXE_dui"))
            .args(["expand", "--all-screens"])
            .arg(&model_path)
            .args(["--width", "390", "--height", "844", "--out"])
            .arg(&out)
            .args(&flags)
            .output()
            .expect("expand");
        assert!(result.status.success(), "{result:?}");
        let summary: Value = serde_json::from_slice(&result.stdout).expect("summary");
        let archive = fs::read_to_string(&out).expect("output");
        if flags.contains(&"--no-execute") {
            assert!(summary.get("execution").is_none());
            assert!(!archive.contains("Executed smoke"));
        } else {
            assert_eq!(
                summary["execution"]["executed"],
                1,
                "{summary} {:?}",
                serde_json::from_str::<Value>(&archive).expect("json")["diagnostics"]
            );
            assert!(archive.contains("Executed smoke"));
        }
    }
}

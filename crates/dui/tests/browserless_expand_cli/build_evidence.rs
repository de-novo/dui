//! Which files an execution depends on.

use crate::expanded::read_expanded;
use crate::fixture::write_fixture;
use crate::remote_fixture::run_expand_offline_with_home;
use serde_json::Value;
use std::{fs, path::Path};

fn dependency_fixture(root: &Path) {
    write_fixture(
        root,
        r#"
        const {label}=await import('./late.js');
        const extra=await (await fetch('/data.txt')).text();
        const main=document.createElement('main');
        main.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
        main.textContent=label+' '+extra;
        document.body.appendChild(main);
    "#,
    );
    fs::write(
        root.join("project/dist/assets/late.js"),
        "export const label='Alpha';",
    )
    .expect("chunk");
    fs::write(root.join("project/dist/data.txt"), "First").expect("response");
    fs::create_dir_all(root.join("home")).expect("home");
}

fn dependency_run(root: &Path) -> Value {
    let report = root.join("report.json");
    let (response, stderr) = run_expand_offline_with_home(
        root,
        &root.join("out.json"),
        &root.join("cache"),
        &root.join("home"),
        &["--execution-report", report.to_str().expect("path")],
    );
    assert_eq!(response["status"], "ok", "{response} {stderr}");
    if report.is_file() {
        assert!(read_expanded(&report).get("artifactReads").is_none());
    }
    response["execution"].clone()
}

#[test]
fn build_evidence_invalidates_late_modules_and_local_responses_without_mtime_changes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    dependency_fixture(root);
    let chunk = root.join("project/dist/assets/late.js");
    let data = root.join("project/dist/data.txt");
    for (file, text, expected) in [
        (&chunk, "export const label='Alpha';", "Alpha First"),
        (&chunk, "export const label='Bravo';", "Bravo First"),
        (&data, "Other", "Bravo Other"),
    ] {
        let mtime = file
            .metadata()
            .expect("metadata")
            .modified()
            .expect("modified");
        fs::write(file, text).expect("replacement");
        fs::File::options()
            .write(true)
            .open(file)
            .expect("open")
            .set_modified(mtime)
            .expect("time");
        let execution = dependency_run(root);
        assert_eq!(execution["status"], "executed", "{execution}");
        assert_eq!(
            execution["evidence"]["buildEvidence"],
            serde_json::json!({"producerBound":false,"runtimeFiles":4})
        );
        assert!(
            read_expanded(&root.join("out.json"))
                .to_string()
                .contains(expected),
            "{expected}"
        );
        let report = read_expanded(&root.join("report.json"));
        assert_eq!(dependency_run(root)["status"], "executed");
        assert_eq!(
            report,
            read_expanded(&root.join("report.json")),
            "identical cache replay"
        );
    }
}

#[test]
fn build_evidence_requires_the_modeled_sources_consumed_outputs_and_selected_inputs() {
    use sha2::{Digest, Sha256};
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    dependency_fixture(root);
    let digest = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes));
    let project = root.join("project");
    let source = project.join("src/routes/login.tsx");
    fs::create_dir_all(source.parent().expect("src")).expect("source folder");
    fs::write(&source, "Alpha").expect("source");
    let model_path = root.join("model/source-model.json");
    let mut model = read_expanded(&model_path);
    model["files"][0]["sha256"] = Value::String(digest(b"Alpha"));
    fs::write(&model_path, model.to_string()).expect("model");
    let snapshot = root.join("model/snapshot.json");
    let meta = read_expanded(&snapshot);
    let inputs_path = root.join("inputs.json");
    let inputs = read_expanded(&inputs_path);
    let mut outputs = Vec::new();
    for path in [
        "index.html",
        "assets/index.js",
        "assets/late.js",
        "data.txt",
    ] {
        outputs.push(serde_json::json!({"path":path,"sha256":digest(&fs::read(project.join("dist").join(path)).expect("asset"))}));
    }
    let proof = serde_json::json!({"version":1, "sources":[{"path":"src/routes/login.tsx","sha256":digest(b"Alpha")}],
        "artifacts":outputs,"inputsSha256":digest(&serde_json::to_vec(&inputs).expect("inputs"))});
    let run = |bound: &Value| {
        let mut snapshot_value = meta.clone();
        snapshot_value["buildProof"] = bound.clone();
        fs::write(&snapshot, snapshot_value.to_string()).expect("snapshot");
        dependency_run(root)
    };
    let check = |result: Value| {
        assert_eq!(result["status"], "execution-failed", "{result}");
        assert_eq!(result["fallback"], "static-labelled");
        assert!(!result.to_string().contains("login.tsx"));
    };
    let first = run(&proof);
    assert_eq!(first["status"], "executed", "{first}");
    assert_eq!(first["evidence"]["buildEvidence"]["producerBound"], true);
    assert_eq!(run(&proof)["status"], "executed");
    for missing in [2, 3] {
        let mut partial = proof.clone();
        partial["artifacts"]
            .as_array_mut()
            .expect("entries")
            .remove(missing);
        check(run(&partial));
    }
    for invalid in [
        "../src/routes/login.tsx",
        "/etc/invalid",
        "assets/../index.html",
        "assets//index.js",
    ] {
        let mut bad = proof.clone();
        bad["artifacts"][0]["path"] = invalid.into();
        check(run(&bad));
    }
    fs::write(&source, "Bravo").expect("changed source");
    check(run(&proof));
    fs::write(&source, "Alpha").expect("restored");
    let mut other = inputs.clone();
    other["states"]["default"]["execution"]["resources"] =
        serde_json::json!({"/other":{"body":"changed"}});
    fs::write(&inputs_path, other.to_string()).expect("inputs");
    check(run(&proof));
    fs::write(&inputs_path, inputs.to_string()).expect("restore");
    fs::write(
        project.join("dist/assets/late.js"),
        "export const label='Bravo';",
    )
    .expect("rebuild");
    check(run(&proof));
}

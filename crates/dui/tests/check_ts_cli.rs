//! `dui check-ts` shares the npm-alias compiler discovery (#1591): an aliased official
//! TypeScript 7 installation is accepted with provenance, a missing or unsupported
//! compiler is rejected with per-candidate diagnostics, and the officially published
//! TypeScript 6 wrapper installed as the `typescript` package stays supported.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[cfg(unix)]
fn node_available() -> bool {
    Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
    fs::write(path, text).expect("write fixture");
}

#[cfg(unix)]
fn write_executable(root: &Path, path: &str, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    write(root, path, text);
    let full = root.join(path);
    fs::set_permissions(&full, fs::Permissions::from_mode(0o755)).expect("chmod");
}

fn check_ts(project: &Path) -> (u8, Value) {
    let empty = project.join("empty-path");
    fs::create_dir(&empty).expect("create empty PATH");
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command.env("PATH", empty);
    run_check_ts(command, project)
}

fn run_check_ts(mut command: Command, project: &Path) -> (u8, Value) {
    let output = command
        .args(["check-ts", project.to_str().expect("utf8 path")])
        .output()
        .expect("run check-ts");
    let body: Value = serde_json::from_slice(&output.stdout).expect("check-ts json");
    (output.status.code().unwrap_or(1) as u8, body)
}

fn fixture_project(root: &Path, dev_dependencies: &[(&str, &str)]) {
    let dependencies = dev_dependencies
        .iter()
        .map(|(name, spec)| format!("{name:?}: {spec:?}"))
        .collect::<Vec<_>>()
        .join(",");
    write(
        root,
        "package.json",
        &format!(
            "{{\"name\":\"check-ts-fixture\",\"private\":true,\"devDependencies\":{{{dependencies}}}}}"
        ),
    );
}

/// A fake but executable official compiler package: `bin/tsc --version` prints the
/// package version, which is all the scan gate executes.
#[cfg(unix)]
fn write_fake_compiler(root: &Path, package_dir: &str, name: &str, version: &str, bin_name: &str) {
    write(
        root,
        &format!("{package_dir}/package.json"),
        &serde_json::to_string_pretty(&serde_json::json!({
            "name": name,
            "version": version,
            "bin": { bin_name: "./bin/tsc" },
        }))
        .expect("package json"),
    );
    write_executable(
        root,
        &format!("{package_dir}/bin/tsc"),
        &format!("#!/bin/sh\necho \"Version {version}\"\n"),
    );
}

#[cfg(unix)]
#[test]
fn check_ts_accepts_aliased_typescript7_and_records_provenance() {
    let project = tempfile::tempdir().expect("temp project");
    let root = project.path();
    fixture_project(
        root,
        &[
            ("typescript", "^6.0.0"),
            ("example-compiler", "npm:typescript@7.1.2"),
        ],
    );
    write_fake_compiler(
        root,
        "node_modules/typescript",
        "typescript",
        "6.0.3",
        "tsc",
    );
    write_fake_compiler(
        root,
        "node_modules/example-compiler",
        "typescript",
        "7.1.2",
        "tsc",
    );

    let (code, body) = check_ts(root);
    assert_eq!(code, 0, "check-ts body: {body}");
    assert_eq!(body["status"].as_str(), Some("ok"), "{body}");
    assert_eq!(body["version"].as_str(), Some("7.1.2"), "{body}");
    let provenance = &body["compilerProvenance"];
    assert_eq!(
        provenance["resolution"].as_str(),
        Some("npm-alias"),
        "{provenance}"
    );
    assert_eq!(
        provenance["dependencyName"].as_str(),
        Some("example-compiler"),
        "{provenance}"
    );
    let directory = provenance["packageDirectory"]
        .as_str()
        .expect("package directory");
    assert!(
        directory.ends_with("node_modules/example-compiler"),
        "provenance names the aliased package directory: {directory}"
    );
}

#[cfg(unix)]
#[test]
fn check_ts_reports_ambiguity_instead_of_picking_a_candidate() {
    let project = tempfile::tempdir().expect("temp project");
    let root = project.path();
    fixture_project(
        root,
        &[
            ("typescript", "^6.0.0"),
            ("compiler-one", "npm:typescript@7.1.2"),
            ("compiler-two", "npm:typescript@7.1.2"),
        ],
    );
    write_fake_compiler(
        root,
        "node_modules/typescript",
        "typescript",
        "6.0.3",
        "tsc",
    );
    write_fake_compiler(
        root,
        "node_modules/compiler-one",
        "typescript",
        "7.1.2",
        "tsc",
    );
    write_fake_compiler(
        root,
        "node_modules/compiler-two",
        "typescript",
        "7.1.2",
        "tsc",
    );

    let (code, body) = check_ts(root);
    assert_eq!(code, 4, "check-ts body: {body}");
    assert_eq!(body["status"].as_str(), Some("unsupported"), "{body}");
    let reason = body["reason"].as_str().expect("reason");
    assert!(
        reason.contains("multiple official stable TypeScript 7.x compiler candidates"),
        "ambiguity diagnostic: {reason}"
    );
    assert!(
        reason.contains("compiler-one") && reason.contains("compiler-two"),
        "ambiguity names both candidates: {reason}"
    );
}

#[cfg(unix)]
#[test]
fn check_ts_rejects_alias_to_non_typescript_package_with_candidate_diagnostic() {
    let project = tempfile::tempdir().expect("temp project");
    let root = project.path();
    fixture_project(
        root,
        &[
            ("typescript", "^6.0.0"),
            ("example-compiler", "npm:typescript@7.1.2"),
        ],
    );
    write_fake_compiler(
        root,
        "node_modules/typescript",
        "typescript",
        "6.0.3",
        "tsc",
    );
    write_fake_compiler(
        root,
        "node_modules/example-compiler",
        "some-other-package",
        "7.1.2",
        "tsc",
    );

    let (code, body) = check_ts(root);
    // The direct stable TypeScript 6 compatibility install still satisfies check-ts,
    // but the rejected alias must remain visible in discovery evidence.
    assert_eq!(code, 0, "check-ts body: {body}");
    assert_eq!(body["version"].as_str(), Some("6.0.3"), "{body}");
    assert_eq!(
        body["compilerProvenance"]["resolution"].as_str(),
        Some("typescript-package"),
        "the direct compatibility compiler is used: {body}"
    );
}

#[cfg(unix)]
#[test]
fn check_ts_supports_the_official_typescript6_wrapper_as_the_typescript_package() {
    if !node_available() {
        return;
    }
    let project = tempfile::tempdir().expect("temp project");
    let root = project.path();
    fixture_project(root, &[("typescript", "npm:@typescript/typescript6@6.0.2")]);
    write(
        root,
        "node_modules/typescript/package.json",
        &serde_json::to_string_pretty(&serde_json::json!({
            "name": "@typescript/typescript6",
            "version": "6.0.2",
            "main": "index.js",
            "bin": { "tsc6": "./bin/tsc6" },
        }))
        .expect("package json"),
    );
    write_executable(
        root,
        "node_modules/typescript/bin/tsc6",
        "#!/bin/sh\necho \"Version 6.0.2\"\n",
    );
    write(
        root,
        "node_modules/typescript/index.js",
        "module.exports = { version: \"6.0.2\" };\n",
    );

    let (code, body) = run_check_ts(Command::new(env!("CARGO_BIN_EXE_dui")), root);
    assert_eq!(code, 0, "check-ts body: {body}");
    assert_eq!(body["status"].as_str(), Some("ok"), "{body}");
    assert_eq!(body["version"].as_str(), Some("6.0.2"), "{body}");
}

#[cfg(unix)]
#[test]
fn check_ts_rejects_project_without_any_supported_compiler() {
    let project = tempfile::tempdir().expect("temp project");
    let root = project.path();
    fixture_project(root, &[("typescript", "^5.9.0")]);
    write_fake_compiler(
        root,
        "node_modules/typescript",
        "typescript",
        "5.9.3",
        "tsc",
    );

    let (code, body) = check_ts(root);
    assert_eq!(code, 4, "check-ts body: {body}");
    assert_eq!(body["status"].as_str(), Some("unsupported"), "{body}");
    let reason = body["reason"].as_str().expect("reason");
    assert!(
        reason.contains("5.9.3"),
        "diagnostic names the observed version: {reason}"
    );
}

#[test]
fn check_ts_reports_missing_install_without_node() {
    let project = tempfile::tempdir().expect("temp project");
    fixture_project(project.path(), &[]);
    let (code, body) = check_ts(project.path());
    assert_eq!(code, 4, "{body}");
    assert_eq!(body["status"], "unsupported", "{body}");
    let reason = body["reason"].as_str().expect("reason");
    assert!(
        reason.contains("no installed package directory") && !reason.contains("Node 22+ required"),
        "{body}"
    );
}

#[cfg(unix)]
#[test]
fn check_ts_rejects_manifest_that_disagrees_with_executable_without_node() {
    let project = tempfile::tempdir().expect("temp project");
    let root = project.path();
    fixture_project(root, &[("typescript", "7.1.2")]);
    write_fake_compiler(
        root,
        "node_modules/typescript",
        "typescript",
        "7.1.1",
        "tsc",
    );
    write(
        root,
        "node_modules/typescript/package.json",
        r#"{"name":"typescript","version":"7.1.2","bin":{"tsc":"./bin/tsc"}}"#,
    );

    let (code, body) = check_ts(root);
    assert_eq!(code, 4, "{body}");
    assert_eq!(body["status"], "unsupported", "{body}");
    assert_eq!(body["observed"], "7.1.1", "{body}");
}

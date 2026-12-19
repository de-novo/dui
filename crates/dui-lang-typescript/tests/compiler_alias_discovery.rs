//! npm-alias TypeScript 7 compiler discovery (#1591). Projects that must keep
//! TypeScript 6 as the `typescript` package install the official TypeScript 7
//! compiler under an npm alias. Discovery must find the compiler from installed
//! package metadata, never from the alias name, reject invalid candidates with
//! precise diagnostics, fail closed on ambiguity, and prefer a direct stable
//! TypeScript 7 installation.
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace")
}

fn write_file(root: &Path, rel: &str, contents: &str) {
    let full = root.join(rel);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(full, contents).expect("write fixture file");
}

fn write_project_manifest(root: &Path, dev_dependencies: &[(&str, &str)]) {
    let dependencies = dev_dependencies
        .iter()
        .map(|(name, spec)| format!("{name:?}: {spec:?}"))
        .collect::<Vec<_>>()
        .join(",");
    write_file(
        root,
        "package.json",
        &format!(
            "{{\"name\":\"alias-discovery-fixture\",\"private\":true,\"devDependencies\":{{{dependencies}}}}}"
        ),
    );
}

/// Write a fake but API-complete official TypeScript 7 compiler package into an
/// arbitrary package directory inside the fixture's `node_modules` tree.
fn write_fake_typescript7(root: &Path, package_dir: &str, version: &str) {
    let package = serde_json::json!({
        "name": "typescript",
        "version": version,
        "exports": {
            "./package.json": "./package.json",
            "./sync": "./sync.mjs",
            "./ast": "./ast.mjs",
        },
    });
    write_file(
        root,
        &format!("{package_dir}/package.json"),
        &serde_json::to_string_pretty(&package).expect("package json"),
    );
    let sync = r#"export const SymbolFlags = { Optional: 1 };
export const TypeFlags = { String: 1, Number: 2 };
export const SignatureKind = { Call: 0, Construct: 1 };

const stringType = { flags: TypeFlags.String };

export class Checker {
  constructor(type = stringType) {
    this.type = type;
  }
  getTypeAtPosition(_file, positions) {
    return positions.map(() => this.type);
  }
  getTypeOfSymbol() {}
  typeToString() { return "string"; }
  getPropertiesOfType() { return []; }
  getIndexInfosOfType() { return []; }
  getSignaturesOfType() { return []; }
  isArrayType() { return false; }
  getTypeArguments() { return []; }
  getSymbolAtLocation() {}
  getAliasedSymbol(symbol) { return symbol; }
  isUnknownSymbol() { return false; }
  getExportsOfModule() { return []; }
  getImmediateAliasedSymbol(symbol) { return symbol; }
}

export class Program {
  getSourceFile() {}
  getSourceFileNames() { return []; }
  getSyntacticDiagnostics() { return []; }
}

class Snapshot {
  getConfiguredProject() {
    return { checker: new Checker() };
  }
  dispose() {}
}

export class API {
  constructor() {
    this.client = {};
  }
  createSnapshot() {
    const snapshot = new Snapshot();
    snapshot.update = (params) => {
      if (
        params.fileChanges ||
        !Array.isArray(params.fileNotifications?.changed) ||
        params.ensurePrograms !== true
      ) {
        throw new Error("stable snapshot update requires fileNotifications and ensurePrograms");
      }
      return new Snapshot();
    };
    return snapshot;
  }
  close() {}
}
"#;
    write_file(root, &format!("{package_dir}/sync.mjs"), sync);
    write_file(
        root,
        &format!("{package_dir}/ast.mjs"),
        "export const SyntaxKind = { SourceFile: 1 };\nexport const NodeFlags = {};\n",
    );
}

fn write_typescript6_placeholder(root: &Path, package_dir: &str, version: &str) {
    write_file(
        root,
        &format!("{package_dir}/package.json"),
        &serde_json::to_string_pretty(&serde_json::json!({
            "name": "typescript",
            "version": version,
        }))
        .expect("package json"),
    );
}

fn write_project(root: &Path) {
    write_file(root, "tsconfig.json", r#"{"include":["src/**/*.ts"]}"#);
    write_file(
        root,
        "src/index.ts",
        "export const value: string = \"value\";\n",
    );
}

fn boot_and_close(root: &Path, with_query: bool) -> Vec<Value> {
    let service = workspace().join("adapters/typescript/semantic-service.mjs");
    let mut child = Command::new("node")
        .arg(service)
        .arg(root)
        .arg(root.join("tsconfig.json"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn compiler service");
    let request = if with_query {
        br#"{"id":1,"op":"query","queries":[{"id":"q","file":"src/index.ts","start":13,"end":18}],"fileChanges":[],"invalidateAll":false}
{"id":2,"op":"close"}
"#
        .as_slice()
    } else {
        br#"{"id":1,"op":"close"}
"#
        .as_slice()
    };
    child
        .stdin
        .as_mut()
        .expect("service stdin")
        .write_all(request)
        .expect("write service requests");
    let output = child.wait_with_output().expect("service output");
    assert!(
        output.status.success(),
        "compiler service failed: {}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    String::from_utf8(output.stdout)
        .expect("service stdout utf8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("service json line"))
        .collect()
}

fn fixture() -> tempfile::TempDir {
    tempfile::tempdir().expect("temp project")
}

#[test]
fn aliased_typescript7_compiler_boots_and_provenance_names_the_aliased_directory() {
    let project = fixture();
    write_project(project.path());
    write_project_manifest(
        project.path(),
        &[
            ("typescript", "^6.0.0"),
            ("example-compiler", "npm:typescript@7.1.2"),
        ],
    );
    write_typescript6_placeholder(project.path(), "node_modules/typescript", "6.0.3");
    write_fake_typescript7(project.path(), "node_modules/example-compiler", "7.1.2");

    let lines = boot_and_close(project.path(), true);
    assert_eq!(lines[0]["status"], "ready", "boot: {lines:?}");
    let provenance = lines[0]["compilerProvenance"].clone();
    assert_eq!(
        provenance["resolution"].as_str(),
        Some("npm-alias"),
        "provenance: {provenance}"
    );
    assert_eq!(
        provenance["dependencyName"].as_str(),
        Some("example-compiler"),
        "provenance: {provenance}"
    );
    assert_eq!(
        provenance["dependencySpec"].as_str(),
        Some("npm:typescript@7.1.2"),
        "provenance: {provenance}"
    );
    let directory = provenance["packageDirectory"]
        .as_str()
        .expect("provenance package directory");
    assert!(
        directory.ends_with("node_modules/example-compiler"),
        "provenance names the aliased package directory: {directory}"
    );
    assert_eq!(
        provenance["packageVersion"].as_str(),
        Some("7.1.2"),
        "provenance: {provenance}"
    );
    assert_eq!(lines[0]["compiler"].as_str(), Some("7.1.2"), "{lines:?}");
    assert_eq!(lines[1]["status"], "ok", "query through alias: {lines:?}");
    assert_eq!(
        lines[1]["inputTypes"][0]["type"].as_str(),
        Some("string"),
        "compiler facts are produced through the aliased compiler: {lines:?}"
    );
}

#[test]
fn scoped_alias_compiler_is_discovered_from_installed_metadata() {
    let project = fixture();
    write_project(project.path());
    write_project_manifest(
        project.path(),
        &[
            ("typescript", "^6.0.0"),
            ("@example/compiler", "npm:typescript@7.1.2"),
        ],
    );
    write_typescript6_placeholder(project.path(), "node_modules/typescript", "6.0.3");
    write_fake_typescript7(project.path(), "node_modules/@example/compiler", "7.1.2");

    let lines = boot_and_close(project.path(), false);
    assert_eq!(lines[0]["status"], "ready", "boot: {lines:?}");
    let directory = lines[0]["compilerProvenance"]["packageDirectory"]
        .as_str()
        .expect("provenance package directory");
    assert!(
        directory.ends_with("node_modules/@example/compiler"),
        "scoped alias directory: {directory}"
    );
}

#[test]
fn alias_to_non_typescript_package_is_rejected_with_precise_diagnostic() {
    let project = fixture();
    write_project(project.path());
    write_project_manifest(
        project.path(),
        &[
            ("typescript", "^6.0.0"),
            ("example-compiler", "npm:typescript@7.1.2"),
        ],
    );
    write_typescript6_placeholder(project.path(), "node_modules/typescript", "6.0.3");
    write_file(
        project.path(),
        "node_modules/example-compiler/package.json",
        r#"{"name":"some-other-package","version":"7.1.2"}"#,
    );

    let lines = boot_and_close(project.path(), false);
    assert_eq!(lines[0]["status"], "unavailable", "boot: {lines:?}");
    let reason = lines[0]["reason"].as_str().expect("unavailable reason");
    assert!(
        reason.contains("example-compiler"),
        "reason names the candidate: {reason}"
    );
    assert!(
        reason.contains("some-other-package") && reason.contains("not \"typescript\""),
        "reason explains the rejection: {reason}"
    );
}

#[test]
fn alias_to_typescript6_is_rejected_with_precise_diagnostic() {
    let project = fixture();
    write_project(project.path());
    write_project_manifest(
        project.path(),
        &[
            ("typescript", "^6.0.0"),
            ("example-compiler", "npm:typescript@7.1.2"),
        ],
    );
    write_typescript6_placeholder(project.path(), "node_modules/typescript", "6.0.3");
    write_typescript6_placeholder(project.path(), "node_modules/example-compiler", "6.0.3");

    let lines = boot_and_close(project.path(), false);
    assert_eq!(lines[0]["status"], "unavailable", "boot: {lines:?}");
    let reason = lines[0]["reason"].as_str().expect("unavailable reason");
    assert!(
        reason.contains("example-compiler"),
        "reason names the candidate: {reason}"
    );
    assert!(
        reason.contains("6.0.3") && reason.contains("not a stable TypeScript 7.x"),
        "reason explains the rejection: {reason}"
    );
}

#[test]
fn alias_to_prerelease_is_rejected_with_precise_diagnostic() {
    let project = fixture();
    write_project(project.path());
    write_project_manifest(
        project.path(),
        &[("example-compiler", "npm:typescript@7.1.2")],
    );
    write_typescript6_placeholder(project.path(), "node_modules/typescript", "6.0.3");
    write_fake_typescript7(
        project.path(),
        "node_modules/example-compiler",
        "7.1.2-beta.1",
    );

    let lines = boot_and_close(project.path(), false);
    assert_eq!(lines[0]["status"], "unavailable", "boot: {lines:?}");
    let reason = lines[0]["reason"].as_str().expect("unavailable reason");
    assert!(
        reason.contains("example-compiler") && reason.contains("prerelease"),
        "reason explains the prerelease rejection: {reason}"
    );
}

#[test]
fn multiple_valid_alias_candidates_fail_closed_with_ambiguity_diagnostic() {
    let project = fixture();
    write_project(project.path());
    write_project_manifest(
        project.path(),
        &[
            ("typescript", "^6.0.0"),
            ("compiler-one", "npm:typescript@7.1.2"),
            ("compiler-two", "npm:typescript@7.1.2"),
        ],
    );
    write_typescript6_placeholder(project.path(), "node_modules/typescript", "6.0.3");
    write_fake_typescript7(project.path(), "node_modules/compiler-one", "7.1.2");
    write_fake_typescript7(project.path(), "node_modules/compiler-two", "7.1.2");

    let lines = boot_and_close(project.path(), false);
    assert_eq!(lines[0]["status"], "unavailable", "boot: {lines:?}");
    let reason = lines[0]["reason"].as_str().expect("unavailable reason");
    assert!(
        reason.contains("multiple official stable TypeScript 7.x compiler candidates"),
        "ambiguity diagnostic: {reason}"
    );
    assert!(
        reason.contains("compiler-one") && reason.contains("compiler-two"),
        "ambiguity names both candidates: {reason}"
    );
    let discovery = lines[0]["compilerDiscovery"].clone();
    assert_eq!(
        discovery["status"].as_str(),
        Some("ambiguous"),
        "discovery evidence: {discovery}"
    );
    assert!(
        discovery["candidates"]
            .as_array()
            .expect("candidates")
            .iter()
            .filter(|candidate| candidate["kind"].as_str() == Some("alias"))
            .all(|candidate| candidate["status"].as_str() == Some("ambiguous")),
        "no candidate is silently picked: {discovery}"
    );
}

#[test]
fn direct_stable_typescript7_is_preferred_over_alias_without_ambiguity() {
    let project = fixture();
    write_project(project.path());
    write_project_manifest(
        project.path(),
        &[
            ("typescript", "^7.1.2"),
            ("example-compiler", "npm:typescript@7.1.2"),
        ],
    );
    write_fake_typescript7(project.path(), "node_modules/typescript", "7.1.2");
    write_fake_typescript7(project.path(), "node_modules/example-compiler", "7.1.2");

    let lines = boot_and_close(project.path(), false);
    assert_eq!(lines[0]["status"], "ready", "boot: {lines:?}");
    let provenance = lines[0]["compilerProvenance"].clone();
    assert_eq!(
        provenance["resolution"].as_str(),
        Some("typescript-package"),
        "direct installation wins: {provenance}"
    );
    let directory = provenance["packageDirectory"]
        .as_str()
        .expect("provenance package directory");
    assert!(
        directory.ends_with("node_modules/typescript"),
        "direct package directory: {directory}"
    );
}

#[test]
fn undeclared_typescript7_install_is_not_a_candidate() {
    let project = fixture();
    write_project(project.path());
    write_project_manifest(project.path(), &[("typescript", "^6.0.0")]);
    write_typescript6_placeholder(project.path(), "node_modules/typescript", "6.0.3");
    // Present on disk but never declared as an npm:typescript@ alias, so it must not count.
    write_fake_typescript7(project.path(), "node_modules/example-compiler", "7.1.2");

    let lines = boot_and_close(project.path(), false);
    assert_eq!(lines[0]["status"], "unavailable", "boot: {lines:?}");
    let reason = lines[0]["reason"].as_str().expect("unavailable reason");
    assert!(
        reason.contains("official stable TypeScript 7.x"),
        "reason: {reason}"
    );
}

/// Run the shared discovery driver exactly the way the Rust `check-ts` shell does,
/// so the regression coverage exercises the same JSON contract every consumer shares.
fn run_discovery_driver(root: &Path, allow_typescript6: bool) -> Value {
    let workspace = workspace();
    let driver_dir = tempfile::tempdir().expect("driver dir");
    for file in [
        "typescript-compiler-discovery.mjs",
        "discover-typescript-compiler.mjs",
    ] {
        fs::copy(
            workspace.join("adapters").join(file),
            driver_dir.path().join(file),
        )
        .expect("copy driver");
    }
    let mut command = Command::new("node");
    command
        .arg(driver_dir.path().join("discover-typescript-compiler.mjs"))
        .arg(root);
    if allow_typescript6 {
        command.arg("--allow-typescript6");
    }
    let output = command.output().expect("run discovery driver");
    assert!(
        output.status.success(),
        "discovery driver failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("discovery json")
}

fn write_typescript6_wrapper(root: &Path, package_dir: &str, version: &str) {
    write_file(
        root,
        &format!("{package_dir}/package.json"),
        &serde_json::to_string_pretty(&serde_json::json!({
            "name": "@typescript/typescript6",
            "version": version,
        }))
        .expect("package json"),
    );
}

#[test]
fn typescript6_wrapper_in_typescript_position_is_a_compatibility_install() {
    // Regression for the web-frameworks capture failure: the fixture installs the
    // officially published TypeScript 6 wrapper as the `typescript` package, and
    // compatibility consumers (scan facts, Vite syntax fallback, native discovery,
    // check-ts) must keep using it instead of failing compiler discovery.
    let project = fixture();
    write_project(project.path());
    write_project_manifest(
        project.path(),
        &[("typescript", "npm:@typescript/typescript6@6.0.2")],
    );
    write_typescript6_wrapper(project.path(), "node_modules/typescript", "6.0.2");

    let discovery = run_discovery_driver(project.path(), true);
    assert_eq!(
        discovery["status"].as_str(),
        Some("selected"),
        "wrapper compatibility install must be selected: {discovery}"
    );
    let compiler = discovery["compiler"].clone();
    assert_eq!(compiler["kind"].as_str(), Some("direct"), "{compiler}");
    assert_eq!(compiler["version"].as_str(), Some("6.0.2"), "{compiler}");
    assert_eq!(
        compiler["typeScript6CompatibilityWrapper"].as_bool(),
        Some(true),
        "{compiler}"
    );
    assert_eq!(
        compiler["stableTypeScript7"].as_bool(),
        Some(false),
        "the wrapper is never a TypeScript 7 candidate: {compiler}"
    );
    assert_eq!(
        discovery["compilerProvenance"]["resolution"].as_str(),
        Some("typescript-package"),
        "{discovery}"
    );
}

#[test]
fn typescript6_wrapper_is_not_a_typescript7_candidate() {
    let project = fixture();
    write_project(project.path());
    write_project_manifest(
        project.path(),
        &[("typescript", "npm:@typescript/typescript6@6.0.2")],
    );
    write_typescript6_wrapper(project.path(), "node_modules/typescript", "6.0.2");

    let discovery = run_discovery_driver(project.path(), false);
    assert_eq!(
        discovery["status"].as_str(),
        Some("unavailable"),
        "TypeScript 7 consumers must not use the wrapper: {discovery}"
    );
    let reason = discovery["reason"].as_str().expect("reason");
    assert!(
        reason.contains("node_modules/typescript"),
        "reason names the candidate position: {reason}"
    );
    assert!(
        reason.contains("not a stable TypeScript 7.x"),
        "reason explains the rejection: {reason}"
    );
}

#[test]
fn valid_typescript7_alias_wins_over_typescript6_wrapper() {
    let project = fixture();
    write_project(project.path());
    write_project_manifest(
        project.path(),
        &[
            ("typescript", "npm:@typescript/typescript6@6.0.2"),
            ("example-compiler", "npm:typescript@7.1.2"),
        ],
    );
    write_typescript6_wrapper(project.path(), "node_modules/typescript", "6.0.2");
    write_fake_typescript7(project.path(), "node_modules/example-compiler", "7.1.2");

    let discovery = run_discovery_driver(project.path(), true);
    assert_eq!(
        discovery["status"].as_str(),
        Some("selected"),
        "{discovery}"
    );
    assert_eq!(
        discovery["compiler"]["kind"].as_str(),
        Some("alias"),
        "the official stable TypeScript 7 compiler wins over the compatibility wrapper: {discovery}"
    );
    assert_eq!(
        discovery["compiler"]["version"].as_str(),
        Some("7.1.2"),
        "{discovery}"
    );
}

#[test]
fn wrapper_identity_rules_stay_strict_outside_the_typescript_position() {
    // The compatibility exception is tied to the direct package position and the
    // installed manifest. The wrapper name at a 7.x version is not a TypeScript 7
    // compiler, and the wrapper installed under an npm alias directory is rejected.
    let project = fixture();
    write_project(project.path());
    write_project_manifest(
        project.path(),
        &[
            ("typescript", "npm:@typescript/typescript6@6.0.2"),
            ("example-compiler", "npm:typescript@7.1.2"),
        ],
    );
    write_typescript6_wrapper(project.path(), "node_modules/typescript", "7.0.2");
    write_typescript6_wrapper(project.path(), "node_modules/example-compiler", "7.0.2");

    let discovery = run_discovery_driver(project.path(), true);
    assert_eq!(
        discovery["status"].as_str(),
        Some("unavailable"),
        "no position may turn the wrapper into a TypeScript 7 candidate: {discovery}"
    );
    assert!(
        discovery["candidates"]
            .as_array()
            .expect("candidates")
            .iter()
            .all(|candidate| candidate["stableTypeScript7"].as_bool() == Some(false)),
        "no wrapper candidate is a stable TypeScript 7 candidate: {discovery}"
    );
}

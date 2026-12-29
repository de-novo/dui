//! The compiler service resolves the API subpaths declared by the installed
//! official TypeScript 7 package. TypeScript 7.0 exports `unstable/sync` and
//! `unstable/ast`; TypeScript 7.1 exports the stable `sync` and `ast` subpaths.
//! Detection must inspect prototype descriptors: the 7.1 API lazily caches
//! methods through prototype getters, and reading those getters during feature
//! detection binds them to the prototype instead of the instance.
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

fn write_fake_project(root: &Path, version: &str, stable_exports: bool, unstable_exports: bool) {
    write_file(root, "tsconfig.json", r#"{"include":["src/**/*.ts"]}"#);
    write_file(
        root,
        "src/index.ts",
        "export const value: string = \"value\";\n",
    );

    let mut exports = serde_json::Map::new();
    exports.insert(
        "./package.json".to_string(),
        Value::String("./package.json".to_string()),
    );
    if stable_exports {
        exports.insert(
            "./sync".to_string(),
            Value::String("./sync.mjs".to_string()),
        );
        exports.insert("./ast".to_string(), Value::String("./ast.mjs".to_string()));
    }
    if unstable_exports {
        exports.insert(
            "./unstable/sync".to_string(),
            Value::String("./sync.mjs".to_string()),
        );
        exports.insert(
            "./unstable/ast".to_string(),
            Value::String("./ast.mjs".to_string()),
        );
    }
    let package = serde_json::json!({
        "name": "typescript",
        "version": version,
        "exports": Value::Object(exports),
    });
    write_file(
        root,
        "node_modules/typescript/package.json",
        &serde_json::to_string_pretty(&package).expect("package json"),
    );

    let snapshot_method = if stable_exports {
        r#"get createSnapshot() {
    const owner = this;
    function createSnapshot() {
      if (!owner.client) throw new Error("prototype getter poisoned");
      const snapshot = new Snapshot(owner);
      snapshot.update = (params) => {
        if (
          params.fileChanges ||
          !Array.isArray(params.fileNotifications?.changed) ||
          params.ensurePrograms !== true
        ) {
          throw new Error("stable snapshot update requires fileNotifications and ensurePrograms");
        }
        return new Snapshot(owner, numberType);
      };
      return snapshot;
    }
    Object.defineProperty(owner, "createSnapshot", { configurable: true, value: createSnapshot });
    return createSnapshot;
  }"#
    } else {
        r#"updateSnapshot(params) {
    if (params.openProjects) return new Snapshot(this);
    if (params.fileNotifications || !Array.isArray(params.fileChanges?.changed)) {
      throw new Error("unstable snapshot update requires fileChanges");
    }
    return new Snapshot(this, numberType);
  }"#
    };
    let sync = r#"export const SymbolFlags = { Optional: 1 };
export const TypeFlags = { String: 1, Number: 2 };
export const SignatureKind = { Call: 0, Construct: 1 };

const stringType = { flags: TypeFlags.String };
const numberType = { flags: TypeFlags.Number };

export class Checker {
  constructor(type = stringType) {
    this.type = type;
  }
  getTypeAtPosition(_file, positions) {
    return positions.map(() => this.type);
  }
  getTypeOfSymbol() {}
  typeToString(type) {
    return type?.flags === TypeFlags.Number ? "number" : "string";
  }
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
  constructor(owner, type = stringType) {
    this.owner = owner;
    this.type = type;
  }
  getConfiguredProject() {
    return { checker: new Checker(this.type) };
  }
  getProject() {
    return { checker: new Checker(this.type) };
  }
  dispose() {}
}

export class API {
  constructor() {
    this.client = {};
  }
  __SNAPSHOT_METHOD__
  close() {}
}
"#;
    write_file(
        root,
        "node_modules/typescript/sync.mjs",
        &sync.replace("__SNAPSHOT_METHOD__", snapshot_method),
    );
    write_file(
        root,
        "node_modules/typescript/ast.mjs",
        r#"export const SyntaxKind = { SourceFile: 1 };
export const NodeFlags = {};
"#,
    );
}

fn boot_and_query(root: &Path) -> Vec<Value> {
    let service = workspace().join("adapters/typescript/semantic-service.mts");
    let mut child = Command::new("node")
        .arg(service)
        .arg(root)
        .arg(root.join("tsconfig.json"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn compiler service");
    child
        .stdin
        .as_mut()
        .expect("service stdin")
        .write_all(
            br#"{"id":1,"op":"close"}
"#,
        )
        .expect("write service requests");
    let output = child.wait_with_output().expect("service output");
    assert!(
        output.status.success(),
        "compiler service failed: {}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let mut lines: Vec<Value> = String::from_utf8(output.stdout)
        .expect("service stdout utf8")
        .lines()
        .take(1)
        .map(|line| serde_json::from_str(line).expect("startup"))
        .collect();
    if lines[0]["status"] == "ready" {
        let mut service = dui_lang_typescript::semantic_oracle::TypeScriptSemanticOracle
            .type_service_detailed(
                root,
                Path::new("tsconfig.json"),
                u64::MAX,
                std::time::Duration::from_secs(10),
            )
            .expect("start")
            .service
            .expect("compiler session");
        let queries = [serde_json::json!({"id":"value","file":"src/index.ts","start":13,"end":18})];
        lines.push(
            service
                .query_types(&queries, &[], false)
                .expect("initial type"),
        );
        lines.push(
            service
                .query_types(&queries, &[PathBuf::from("src/index.ts")], false)
                .expect("updated type"),
        );
    }
    lines
}

fn run_fixture(stable_exports: bool, unstable_exports: bool, version: &str) -> Vec<Value> {
    let fixtures = workspace().join("target/compiler-api-subpaths-test");
    fs::create_dir_all(&fixtures).expect("fixture root");
    let project = tempfile::tempdir_in(fixtures).expect("temp project");
    write_fake_project(project.path(), version, stable_exports, unstable_exports);
    boot_and_query(project.path())
}

fn assert_snapshot_update_shape(lines: &[Value]) {
    for (index, expected) in [(1, "string"), (2, "number")] {
        assert_eq!(lines[index]["status"], "ok", "query {index}: {lines:?}");
        assert_eq!(
            lines[index]["inputTypes"][0]["type"].as_str(),
            Some(expected),
            "query {index} type: {lines:?}"
        );
    }
}

#[test]
fn stable_typescript_api_subpaths_load_and_snapshot_getters_stay_instance_bound() {
    let lines = run_fixture(true, false, "7.1.2");
    assert_eq!(lines[0]["status"], "ready", "boot: {lines:?}");
    let capabilities = lines[0]["capabilities"].as_array().expect("capabilities");
    assert!(
        capabilities
            .iter()
            .any(|name| name.as_str() == Some("typescript/sync")),
        "stable sync capability: {capabilities:?}"
    );
    assert!(
        capabilities
            .iter()
            .any(|name| name.as_str() == Some("API.createSnapshot")),
        "stable snapshot capability: {capabilities:?}"
    );
    assert_snapshot_update_shape(&lines);
}

#[test]
fn unstable_typescript_api_subpaths_still_load() {
    let lines = run_fixture(false, true, "7.0.2");
    assert_eq!(lines[0]["status"], "ready", "boot: {lines:?}");
    let capabilities = lines[0]["capabilities"].as_array().expect("capabilities");
    assert!(
        capabilities
            .iter()
            .any(|name| name.as_str() == Some("typescript/unstable/sync")),
        "unstable sync capability: {capabilities:?}"
    );
    assert!(
        capabilities
            .iter()
            .any(|name| name.as_str() == Some("API.updateSnapshot")),
        "unstable snapshot capability: {capabilities:?}"
    );
    assert_snapshot_update_shape(&lines);
}

#[test]
fn missing_api_subpaths_report_both_candidate_names() {
    let lines = run_fixture(false, false, "7.1.2");
    assert_eq!(lines[0]["status"], "unavailable", "boot: {lines:?}");
    let reason = lines[0]["reason"].as_str().expect("unavailable reason");
    assert!(
        reason.contains("typescript/sync or typescript/unstable/sync"),
        "sync candidates in reason: {reason}"
    );
    assert!(
        reason.contains("typescript/ast or typescript/unstable/ast"),
        "ast candidates in reason: {reason}"
    );
    assert!(
        reason.contains("API.createSnapshot or API.updateSnapshot"),
        "snapshot candidates in reason: {reason}"
    );
}

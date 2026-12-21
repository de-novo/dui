//! A project with no reviewer-written source inputs still gets compiler-typed `mock:` states
//! from `dui map`, and `dui expand --state` can select them. Compiler session-read facts must
//! not cost the compiler overlay: losing it silently drops every compiler-typed state.
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn workspace_with_typescript() -> Option<PathBuf> {
    if !Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
    {
        return None;
    }
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .ok()?;
    workspace
        .join("node_modules/typescript/package.json")
        .is_file()
        .then_some(workspace)
}

fn assert_workspace_typescript_71(workspace: &Path) {
    let package: Value = serde_json::from_slice(
        &fs::read(workspace.join("node_modules/typescript/package.json"))
            .expect("workspace TypeScript package"),
    )
    .expect("workspace TypeScript package json");
    assert_eq!(
        package["version"].as_str(),
        Some("7.1.2"),
        "this end-to-end test covers the real TypeScript 7.1.2 stable API install"
    );
    let exports = package["exports"].as_object().expect("TypeScript exports");
    for subpath in ["./sync", "./ast"] {
        assert!(
            exports.contains_key(subpath),
            "TypeScript 7.1.2 exports {subpath}: {exports:?}"
        );
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
    fs::write(path, text).expect("write fixture");
}

#[test]
fn generated_compiler_typed_mock_state_is_selectable_without_a_source_inputs_file() {
    let Some(workspace) = workspace_with_typescript() else {
        return;
    };
    assert_workspace_typescript_71(&workspace);
    let fixtures = workspace.join("target/generated-mock-state-test");
    fs::create_dir_all(&fixtures).expect("fixture root");
    let project = tempfile::tempdir_in(&fixtures).expect("temp project");
    let home = tempfile::tempdir().expect("temp home");
    let root = project.path();
    write(
        root,
        "package.json",
        r#"{"name":"generated-mock-state","private":true,"type":"module"}"#,
    );
    write(
        root,
        "tsconfig.json",
        r#"{"compilerOptions":{"target":"ES2022","lib":["ES2022","DOM"],"module":"ESNext","moduleResolution":"Bundler","jsx":"preserve","strict":true},"include":["src/**/*.tsx"]}"#,
    );
    write(
        root,
        "src/main.tsx",
        r#"export function Badge({ label }: { label: string }) {
  const saved = window.localStorage.getItem("badge-seen");
  return <span>{saved ? label : "new"}</span>;
}
export function App() {
  return <main><Badge label="Hello" /></main>;
}
"#,
    );
    assert!(!root.join("source-inputs.json").exists());

    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .current_dir(root)
        .args(["map", ".", "--entry", "src/main.tsx"])
        .env("HOME", home.path())
        .env("DUI_CHROMIUM", home.path().join("no-browser"))
        .output()
        .expect("run dui map");
    assert!(
        output.status.success(),
        "dui map failed: {}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("map report");
    let archive = PathBuf::from(report["output"].as_str().expect("archive directory"));
    let model: Value =
        serde_json::from_slice(&fs::read(archive.join("source-model.json")).expect("source model"))
            .expect("model json");
    let diagnostics = model["diagnostics"].as_array().cloned().unwrap_or_default();
    assert!(
        diagnostics.iter().all(|diagnostic| !matches!(
            diagnostic["code"].as_str(),
            Some("compiler-oracle-unavailable" | "compiler-overlay-unavailable")
        )),
        "the compiler overlay stays available: {diagnostics:?}"
    );
    let reads = model["sessionReads"].as_array().expect("session reads");
    assert!(
        reads.iter().any(|read| read["origin"] == "compiler"
            && read["key"] == "badge-seen"
            && read["location"]["file"] == "src/main.tsx"),
        "compiler storage read with a project-relative location: {reads:?}"
    );

    let inputs_path = archive.join("source-inputs.json");
    let inputs: Value =
        serde_json::from_slice(&fs::read(&inputs_path).expect("generated source inputs"))
            .expect("inputs json");
    let state = "mock:Badge.saved-value";
    let provenance = inputs["states"][state]["provenance"]["slots"]
        .as_object()
        .and_then(|slots| slots.values().next())
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("generated {state}: {}", inputs["states"]));
    assert!(
        provenance.starts_with("mock: type string | null at src/main.tsx:"),
        "compiler-typed provenance: {provenance}"
    );

    let out = archive.join("expanded-mock.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .args([
            "expand",
            archive.join("source-model.json").to_str().expect("utf8"),
            "--inputs",
            inputs_path.to_str().expect("utf8"),
            "--component",
            "src/main.tsx#Badge",
            "--state",
            state,
            "--width",
            "390",
            "--height",
            "844",
            "--language",
            "en",
            "--out",
            out.to_str().expect("utf8"),
        ])
        .env("HOME", home.path())
        .env("DUI_CHROMIUM", home.path().join("no-browser"))
        .output()
        .expect("run dui expand");
    assert!(
        output.status.success(),
        "dui expand --state {state} failed: {}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let expanded: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let mock_values = expanded["mockValues"].as_array().expect("mock values");
    assert!(
        mock_values
            .iter()
            .any(|value| value["slot"] == "src/main.tsx#Badge.saved"
                && value["provenance"] == provenance),
        "the selected generated state reaches the expansion: {mock_values:?}"
    );
}

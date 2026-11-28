//! Compile-time archive selection. The manifest bytes are an input. The query string is not.

use dui_core::source_model::{Expr, Language, Slot, SlotKind, SourceFile, SourceModel};
use dui_lang_typescript::extract;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

const PUBLIC_RUNS: &str = include_str!("fixtures/public-demo-runs.json");
const PUBLIC_SHA: &str = "6d75a466274a05ead2320955bccf80a4df6f3567a11c649f51518b87f90916e3";

fn write(path: &Path, text: impl AsRef<[u8]>) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("dir");
    }
    fs::write(path, text.as_ref()).expect("write");
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("dir");
    for entry in fs::read_dir(from).expect("read dir") {
        let entry = entry.expect("entry");
        let dest = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_dir(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), dest).expect("copy");
        }
    }
}

fn component<'a>(model: &'a SourceModel, name: &str) -> &'a dui_core::source_model::Component {
    model
        .components
        .iter()
        .find(|component| component.name == name)
        .unwrap_or_else(|| panic!("missing component {name}"))
}

fn slot<'a>(model: &'a SourceModel, component_name: &str, name: &str) -> &'a Slot {
    component(model, component_name)
        .slots
        .iter()
        .find(|slot| slot.name == name)
        .unwrap_or_else(|| panic!("missing slot {component_name}.{name}"))
}

fn source_json<'a>(model: &'a SourceModel, path: &str) -> &'a SourceFile {
    model
        .files
        .iter()
        .find(|file| file.path == path)
        .unwrap_or_else(|| panic!("missing source file {path}"))
}

fn literal_field<'a>(expr: &'a Expr, field: &str) -> Option<&'a str> {
    match expr {
        Expr::Literal { value } => value.get(field).and_then(Value::as_str),
        Expr::Conditional { consequent, .. } => literal_field(consequent, field),
        _ => None,
    }
}

fn catalog() -> &'static str {
    r##"[
  {"key":"amber","name":"Amber Shelf","color":"#aa3300","width":240},
  {"key":"cedar","name":"Cedar Shelf","color":"#226644","width":480},
  {"key":"slate","name":"Slate Shelf","color":"#334455","width":960}
]"##
}

fn picker_source_named(local: &str, param: &str, default_arm: &str) -> String {
    format!(
        r#"
type Row = {{ key: string; name: string; color: string; width: number }};
async function json(url: string) {{
  const response = await fetch(url);
  return response.json();
}}
function staticArchiveBase(): string | null {{
  if (typeof document === "undefined") return null;
  const meta = document.querySelector('meta[name="dui-static-archive"]');
  const value = meta?.content?.trim();
  return value ? value.replace(/\/+$/, "") : null;
}}
function runsIndexUrl(): string {{
  const base = staticArchiveBase();
  return base ? `${{base}}/runs.json` : "/archive/runs.json";
}}
function Picker({{ selected, items }}: {{ selected?: Row; items: Row[] }}) {{
  return <header>{{selected.name}}<span>{{selected.color}}</span><b>{{String(selected.width)}}</b></header>;
}}
const root = document.getElementById("root");
let rows: Row[] = [], selected: Row | undefined;
try {{
  rows = await json(runsIndexUrl());
  const {local} = new URLSearchParams(location.search).get("{param}");
  selected = {default_arm};
  root.render(<Picker selected={{selected}} items={{rows}} />);
}} catch (error) {{
  root.render(<Picker selected={{selected}} items={{rows}} />);
}}
"#
    )
}

fn picker_source(default_arm: &str) -> String {
    picker_source_named("item", "item", default_arm)
}

#[test]
fn selected_key_is_static_and_the_query_stays_null() {
    let project = tempfile::tempdir().expect("fixture");
    write(&project.path().join("archive/runs.json"), catalog());
    write(
        &project.path().join("index.html"),
        "<!doctype html><meta charset=\"utf-8\"><div id=\"root\"></div>",
    );
    write(
        &project.path().join("Picker.tsx"),
        &picker_source(
            r#"item === null ? rows.find((row) => row.key === "cedar") : rows.find((row) => row.key === item)"#,
        ),
    );
    let model = extract(project.path(), Path::new("Picker.tsx")).expect("extract");
    assert_eq!(
        model,
        extract(project.path(), Path::new("Picker.tsx")).expect("repeat")
    );
    let manifest = source_json(&model, "archive/runs.json");
    let bytes = fs::read(project.path().join("archive/runs.json")).expect("bytes");
    assert_eq!(manifest.language, Language::Json);
    assert_eq!(manifest.sha256, format!("{:x}", Sha256::digest(&bytes)));
    assert!(!model.to_json().expect("json").contains("staticAssets"));
    let selected = slot(&model, "Picker", "selected");
    assert_eq!(
        literal_field(selected.initial.as_ref().expect("initial"), "name"),
        Some("Cedar Shelf")
    );
    assert_eq!(
        literal_field(selected.initial.as_ref().unwrap(), "color"),
        Some("#226644")
    );
    assert!(matches!(
        selected.initial.as_ref().unwrap(),
        Expr::Conditional { consequent, .. } if matches!(consequent.as_ref(), Expr::Literal { .. })
    ));
    let items = slot(&model, "Picker", "items");
    match items.initial.as_ref().expect("items") {
        Expr::Literal {
            value: Value::Array(rows),
        } => {
            assert_eq!(rows[0]["name"], "Amber Shelf");
            assert_eq!(rows[2]["width"], 960);
        }
        other => panic!("items initial is not the manifest array: {other:?}"),
    }
    let query = slot(&model, "Picker", "search.item");
    assert_eq!(query.kind, SlotKind::Query);
    assert_eq!(query.initial, Some(Expr::Literal { value: Value::Null }));
    assert_eq!(query.source.as_deref(), Some("item"));
    assert!(
        model
            .screens
            .iter()
            .any(|screen| screen.component.ends_with("#Picker"))
    );
    assert!(
        model
            .diagnostics
            .iter()
            .any(|d| d.code == "static-manifest")
    );
    let adapter = include_str!("../src/static_selection.rs");
    assert!(!adapter.contains("shadcn-admin"));
    assert!(!adapter.contains("Cedar Shelf"));
}

#[test]
fn missing_key_does_not_fall_back_and_absent_file_stays_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    write(&project.path().join("archive/runs.json"), catalog());
    write(&project.path().join("index.html"), "<!doctype html>");
    write(
        &project.path().join("Picker.tsx"),
        &picker_source(
            r#"item === null ? rows.find((row) => row.key === "birch") : rows.find((row) => row.key === item)"#,
        ),
    );
    let missing = extract(project.path(), Path::new("Picker.tsx")).expect("extract");
    let selected = slot(&missing, "Picker", "selected");
    assert!(matches!(
        selected.initial.as_ref().expect("initial"),
        Expr::Conditional { consequent, .. } if matches!(consequent.as_ref(), Expr::Index { .. })
    ));
    assert_ne!(
        literal_field(selected.initial.as_ref().unwrap(), "name"),
        Some("Amber Shelf")
    );
    assert!(
        missing
            .diagnostics
            .iter()
            .any(|d| d.code == "static-manifest-missing")
    );

    fs::remove_file(project.path().join("archive/runs.json")).expect("remove");
    let unresolved = extract(project.path(), Path::new("Picker.tsx")).expect("extract");
    assert!(
        unresolved
            .files
            .iter()
            .all(|file| file.path != "archive/runs.json")
    );
    assert!(slot(&unresolved, "Picker", "selected").initial.is_none());
    assert!(
        unresolved
            .components
            .iter()
            .filter(|c| c.name == "Picker")
            .all(|c| { c.slots.iter().all(|slot| slot.kind != SlotKind::Query) })
    );
    assert!(
        unresolved
            .diagnostics
            .iter()
            .any(|d| d.code == "static-manifest-unresolved")
    );
}

#[test]
fn cold_then_warm_edits_follow_the_manifest_and_the_source_key() {
    let project = tempfile::tempdir().expect("fixture");
    write(&project.path().join("archive/runs.json"), catalog());
    write(&project.path().join("index.html"), "<!doctype html>");
    let source = picker_source(
        r#"item === null ? rows.find((row) => row.key === "cedar") : rows.find((row) => row.key === item)"#,
    );
    write(&project.path().join("Picker.tsx"), &source);
    let cold = extract(project.path(), Path::new("Picker.tsx")).expect("cold");
    assert_eq!(
        literal_field(
            slot(&cold, "Picker", "selected").initial.as_ref().unwrap(),
            "color"
        ),
        Some("#226644")
    );

    write(
        &project.path().join("archive/runs.json"),
        catalog().replace("#226644", "#010101"),
    );
    let warm_manifest = extract(project.path(), Path::new("Picker.tsx")).expect("warm manifest");
    assert_eq!(
        literal_field(
            slot(&warm_manifest, "Picker", "selected")
                .initial
                .as_ref()
                .unwrap(),
            "color"
        ),
        Some("#010101")
    );
    assert_ne!(
        source_json(&cold, "archive/runs.json").sha256,
        source_json(&warm_manifest, "archive/runs.json").sha256
    );
    assert_eq!(
        warm_manifest
            .files
            .iter()
            .filter(|file| file.path == "archive/runs.json")
            .count(),
        1
    );

    write(
        &project.path().join("Picker.tsx"),
        &source.replace("\"cedar\"", "\"slate\""),
    );
    let warm_source = extract(project.path(), Path::new("Picker.tsx")).expect("warm source");
    assert_eq!(
        literal_field(
            slot(&warm_source, "Picker", "selected")
                .initial
                .as_ref()
                .unwrap(),
            "name"
        ),
        Some("Slate Shelf")
    );
    assert_eq!(
        literal_field(
            slot(&warm_source, "Picker", "selected")
                .initial
                .as_ref()
                .unwrap(),
            "width"
        ),
        None
    );
    match slot(&warm_source, "Picker", "selected")
        .initial
        .as_ref()
        .unwrap()
    {
        Expr::Conditional { consequent, .. } => match consequent.as_ref() {
            Expr::Literal { value } => assert_eq!(value["width"], 960),
            other => panic!("expected literal row, got {other:?}"),
        },
        other => panic!("expected conditional, got {other:?}"),
    }
}

#[test]
fn index_zero_reads_archive_runs_not_a_project_root_file() {
    let project = tempfile::tempdir().expect("fixture");
    write(
        &project.path().join("runs.json"),
        r##"[{"key":"root-only","name":"Root Only","color":"#000000","width":1}]"##,
    );
    write(&project.path().join("archive/runs.json"), catalog());
    write(
        &project.path().join("index.html"),
        "<!doctype html><title>dui</title>",
    );
    write(
        &project.path().join("Picker.tsx"),
        &picker_source(r#"item === null ? rows[0] : rows.find((row) => row.key === item)"#),
    );
    let model = extract(project.path(), Path::new("Picker.tsx")).expect("extract");
    assert_eq!(
        source_json(&model, "archive/runs.json").language,
        Language::Json
    );
    assert!(model.files.iter().all(|file| file.path != "runs.json"));
    assert_eq!(
        literal_field(
            slot(&model, "Picker", "selected").initial.as_ref().unwrap(),
            "name"
        ),
        Some("Amber Shelf")
    );

    write(
        &project.path().join("index.html"),
        "<!doctype html><meta name=\"dui-static-archive\" content=\"./archive\" />",
    );
    let demo = extract(project.path(), Path::new("Picker.tsx")).expect("meta");
    assert_eq!(
        source_json(&demo, "archive/runs.json").sha256,
        source_json(&model, "archive/runs.json").sha256
    );

    write(
        &project.path().join("Picker.tsx"),
        &picker_source_named(
            "key",
            "item",
            r#"key === null ? rows[0] : rows.find((row) => row.key === key)"#,
        ),
    );
    let renamed = extract(project.path(), Path::new("Picker.tsx")).expect("renamed local");
    assert_eq!(
        slot(&renamed, "Picker", "search.item").kind,
        SlotKind::Query
    );
    assert_eq!(
        literal_field(
            slot(&renamed, "Picker", "selected")
                .initial
                .as_ref()
                .unwrap(),
            "key"
        ),
        Some("amber")
    );
}

#[test]
fn json_import_is_a_static_manifest() {
    let project = tempfile::tempdir().expect("fixture");
    write(&project.path().join("palette.json"), catalog());
    write(&project.path().join("index.html"), "<!doctype html>");
    write(
        &project.path().join("Picker.tsx"),
        r#"
import rows from "./palette.json";
function Picker({ selected, items }: { selected?: { name: string }; items: { name: string }[] }) {
  return <header>{selected.name}</header>;
}
const item = new URLSearchParams(location.search).get("item");
const selected = item === null ? rows.find((row) => row.key === "slate") : rows.find((row) => row.key === item);
document.getElementById("root").render(<Picker selected={selected} items={rows} />);
"#,
    );
    let model = extract(project.path(), Path::new("Picker.tsx")).expect("extract");
    assert_eq!(source_json(&model, "palette.json").language, Language::Json);
    assert!(
        source_json(&model, "Picker.tsx")
            .imports
            .iter()
            .any(|path| path == "palette.json")
    );
    assert_eq!(
        literal_field(
            slot(&model, "Picker", "selected").initial.as_ref().unwrap(),
            "name"
        ),
        Some("Slate Shelf")
    );
    assert_eq!(slot(&model, "Picker", "search.item").kind, SlotKind::Query);
}

#[test]
fn viewer_bootstrap_models_the_public_manifest_without_decoding_a_graph() {
    let bytes = PUBLIC_RUNS.as_bytes();
    assert_eq!(format!("{:x}", Sha256::digest(bytes)), PUBLIC_SHA);
    assert_eq!(
        serde_json::from_str::<Value>(PUBLIC_RUNS)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        10
    );

    let project = tempfile::tempdir().expect("fixture");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    copy_dir(&repo.join("apps/canvas/src"), &project.path().join("src"));
    fs::copy(
        repo.join("apps/canvas/index.html"),
        project.path().join("index.html"),
    )
    .expect("html");
    write(&project.path().join("archive/runs.json"), PUBLIC_RUNS);
    let model = extract(project.path(), Path::new("src/preview.tsx")).expect("viewer extract");
    let manifest = source_json(&model, "archive/runs.json");
    assert_eq!(manifest.sha256, PUBLIC_SHA);
    assert_eq!(manifest.language, Language::Json);
    assert!(
        model
            .files
            .iter()
            .all(|file| file.path != "archive/shadcn-admin/graph.json")
    );
    assert!(!model.to_json().expect("json").contains("staticAssets"));
    let run = slot(&model, "Viewer", "run");
    assert_eq!(
        literal_field(run.initial.as_ref().expect("run initial"), "key"),
        Some("shadcn-admin")
    );
    assert_eq!(
        literal_field(run.initial.as_ref().unwrap(), "project"),
        Some("satnaing/shadcn-admin")
    );
    match slot(&model, "Viewer", "initialRuns").initial.as_ref() {
        Some(Expr::Literal {
            value: Value::Array(rows),
        }) => assert_eq!(rows.len(), 10),
        other => panic!("initialRuns was not the packaged manifest: {other:?}"),
    }
    let query = slot(&model, "Viewer", "search.run");
    assert_eq!(query.kind, SlotKind::Query);
    assert_eq!(query.initial, Some(Expr::Literal { value: Value::Null }));
    let viewer = model
        .screens
        .iter()
        .find(|screen| screen.name == "Viewer")
        .expect("Viewer screen");
    assert_eq!(viewer.id, "route:/");
    assert_eq!(viewer.route.as_deref(), Some("/"));
    assert_eq!(viewer.component, "src/preview.tsx#Viewer");
    assert!(model.diagnostics.iter().any(|d| {
        d.code == "static-manifest"
            && d.message.contains(PUBLIC_SHA)
            && d.message.contains("index 0")
    }));
}

#[test]
fn discarded_fetch_does_not_embed_a_different_record() {
    let project = tempfile::tempdir().expect("fixture");
    write(&project.path().join("archive/runs.json"), catalog());
    write(
        &project.path().join("records.json"),
        r##"[{"key":"live","name":"Live Shelf","color":"#ffffff","width":1}]"##,
    );
    write(&project.path().join("index.html"), "<!doctype html>");
    write(
        &project.path().join("Picker.tsx"),
        r#"
type Row = { key: string; name: string; color: string; width: number };
async function json(url: string) {
  const dropped = await fetch(url);
  void dropped;
  // fetch(url).json()
  const response = await fetch("/records.json");
  return response.json();
}
function Picker({ selected }: { selected?: Row }) {
  return <header>{selected.name}</header>;
}
const item = new URLSearchParams(location.search).get("item");
const rows = await json("/archive/runs.json");
const selected = item === null ? rows[0] : rows.find((row) => row.key === item);
document.getElementById("root").render(<Picker selected={selected} />);
"#,
    );
    let model = extract(project.path(), Path::new("Picker.tsx")).expect("extract");
    assert!(slot(&model, "Picker", "selected").initial.is_none());
    assert!(
        model
            .files
            .iter()
            .all(|file| file.language != Language::Json)
    );
    assert!(
        model
            .diagnostics
            .iter()
            .any(|d| d.code == "static-manifest-unresolved")
    );
    assert!(
        !model
            .diagnostics
            .iter()
            .any(|d| d.code == "static-manifest")
    );
}

#[test]
fn unrelated_roots_do_not_share_one_prop_initial() {
    let project = tempfile::tempdir().expect("fixture");
    write(&project.path().join("palette.json"), catalog());
    write(&project.path().join("index.html"), "<!doctype html>");
    write(
        &project.path().join("Picker.tsx"),
        r#"
import rows from "./palette.json";
import unused from "./unused.json";
function Picker({ selected }: { selected?: { name: string } }) {
  return <header>{selected.name}</header>;
}
const item = new URLSearchParams(location.search).get("item");
const selected = item === null ? rows.find((row) => row.key === "cedar") : rows.find((row) => row.key === item);
const other = rows.find((row) => row.key === "slate");
document.getElementById("a").render(<Picker selected={selected} />);
document.getElementById("b").render(<Picker selected={other} />);
"#,
    );
    write(
        &project.path().join("unused.json"),
        r##"[{"key":"unused","name":"Unused Shelf","color":"#000000","width":1}]"##,
    );
    let model = extract(project.path(), Path::new("Picker.tsx")).expect("extract");
    assert!(slot(&model, "Picker", "selected").initial.is_none());
    assert!(
        model
            .files
            .iter()
            .all(|file| file.language != Language::Json)
    );
    assert!(
        model
            .diagnostics
            .iter()
            .any(|d| d.code == "static-manifest-ambiguous")
    );
    assert!(
        !model
            .diagnostics
            .iter()
            .any(|d| d.code == "static-manifest")
    );
}

#[test]
fn comments_and_non_meta_tags_do_not_supply_archive_base() {
    let project = tempfile::tempdir().expect("fixture");
    write(&project.path().join("archive/runs.json"), catalog());
    write(
        &project.path().join("secret/runs.json"),
        r##"[{"key":"hidden","name":"Hidden Shelf","color":"#111111","width":3}]"##,
    );
    write(
        &project.path().join("index.html"),
        r#"<!doctype html>
<!-- <meta name="dui-static-archive" content="./secret"> -->
<div name="dui-static-archive" content="./secret"></div>
<meta name="description" content="./secret">
"#,
    );
    write(
        &project.path().join("Picker.tsx"),
        &picker_source(r#"item === null ? rows[0] : rows.find((row) => row.key === item)"#),
    );
    let model = extract(project.path(), Path::new("Picker.tsx")).expect("extract");
    assert_eq!(
        source_json(&model, "archive/runs.json").language,
        Language::Json
    );
    assert!(
        model
            .files
            .iter()
            .all(|file| file.path != "secret/runs.json")
    );
    assert_eq!(
        literal_field(
            slot(&model, "Picker", "selected").initial.as_ref().unwrap(),
            "name"
        ),
        Some("Amber Shelf")
    );

    write(
        &project.path().join("Picker.tsx"),
        r#"
type Row = { key: string; name: string; color: string; width: number };
async function json(url: string) {
  const response = await fetch(url);
  return response.json();
}
function staticArchiveBase(): string | null {
  if (typeof document === "undefined") return "./secret";
  const meta = document.querySelector('meta[name="dui-static-archive"]');
  return meta && meta.content ? meta.content : null;
}
function runsIndexUrl(): string {
  const base = staticArchiveBase();
  return base ? `${base}/runs.json` : "/archive/runs.json";
}
function Picker({ selected }: { selected?: Row }) {
  return <header>{selected.name}</header>;
}
const item = new URLSearchParams(location.search).get("item");
let rows: Row[] = [], selected: Row | undefined;
rows = await json(runsIndexUrl());
selected = item === null ? rows[0] : rows.find((row) => row.key === item);
document.getElementById("root").render(<Picker selected={selected} />);
"#,
    );
    write(
        &project.path().join("index.html"),
        r#"<!doctype html><meta name="dui-static-archive" content="./archive">"#,
    );
    let competing = extract(project.path(), Path::new("Picker.tsx")).expect("competing");
    assert!(slot(&competing, "Picker", "selected").initial.is_none());
    assert!(
        competing
            .files
            .iter()
            .all(|file| file.path != "secret/runs.json" && file.path != "archive/runs.json")
    );
}

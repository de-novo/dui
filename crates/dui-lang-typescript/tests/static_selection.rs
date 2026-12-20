//! Compile-time archive selection. The manifest bytes are an input. The query string is not.

use dui_core::source_model::{Expr, Language, Node, Slot, SlotKind, SourceFile, SourceModel};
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
        picker_source(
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
        picker_source(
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
        source.replace("\"cedar\"", "\"slate\""),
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
        picker_source(r#"item === null ? rows[0] : rows.find((row) => row.key === item)"#),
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
        picker_source_named(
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

fn contains_node(root: &Node, predicate: &impl Fn(&Node) -> bool) -> bool {
    predicate(root)
        || root
            .children()
            .into_iter()
            .any(|child| contains_node(child, predicate))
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
    write(
        &project.path().join("index.html"),
        r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width,initial-scale=1" />
    <title>dui · Screen map</title>
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="/src/preview.tsx"></script>
  </body>
</html>
"#,
    );
    write(
        &project.path().join("src/data/archiveUrls.ts"),
        r#"
function staticArchiveBase(): string | null {
  if (typeof document === "undefined") return null;
  const meta = document.querySelector<HTMLMetaElement>('meta[name="dui-static-archive"]');
  const value = meta?.content?.trim();
  return value ? value.replace(/\/+$/, "") : null;
}

export function isStaticArchiveMode(): boolean {
  return staticArchiveBase() !== null;
}

export function runsIndexUrl(): string {
  const base = staticArchiveBase();
  return base ? `${base}/runs.json` : "/archive/runs.json";
}

export function archiveFileUrl(name: string, runKey: string): string {
  const base = staticArchiveBase();
  if (base) {
    return `${base}/${encodeURIComponent(runKey)}/${encodeURIComponent(name)}`;
  }
  return `/archive/${encodeURIComponent(name)}?run=${encodeURIComponent(runKey)}`;
}
"#,
    );
    write(
        &project.path().join("src/i18n/LocaleContext.tsx"),
        r#"
import { createContext, useContext, type ReactNode } from "react";

type Messages = {
  workspace: string;
  selectWorkspace: string;
  noSavedMaps: string;
};

const MESSAGES: Messages = {
  workspace: "Workspace",
  selectWorkspace: "Select workspace",
  noSavedMaps: "No saved maps",
};

const LocaleContext = createContext({ t: MESSAGES });

export function LocaleProvider({ children }: { children: ReactNode }) {
  return (
    <LocaleContext.Provider value={{ t: MESSAGES }}>
      {children}
    </LocaleContext.Provider>
  );
}

export function useI18n() {
  return useContext(LocaleContext);
}
"#,
    );
    write(
        &project
            .path()
            .join("src/features/workspace/WorkspaceRail.tsx"),
        r#"
import { useI18n } from "../../i18n/LocaleContext";

export type Run = {
  key: string;
  project: string;
  branch?: string;
  version?: string;
  comparison?: unknown;
  comparisonOnly?: boolean;
};

export function WorkspaceRail({ run, open }: { run?: Run; open: () => void }) {
  const { t } = useI18n();
  return (
    <nav className="rail" aria-label={t.workspace}>
      <button type="button" className="workspace-switch" onClick={open}>
        <span className="rail-text">
          <strong>{run?.project ?? t.selectWorkspace}</strong>
        </span>
      </button>
    </nav>
  );
}
"#,
    );
    write(
        &project.path().join("src/features/model/ModelView.tsx"),
        r#"
export function ModelView() {
  return <main className="model-view">Model</main>;
}
"#,
    );
    write(
        &project.path().join("src/preview.tsx"),
        r#"
import { useState } from "react";
import { createRoot } from "react-dom/client";
import { archiveFileUrl, isStaticArchiveMode, runsIndexUrl } from "./data/archiveUrls";
import { WorkspaceRail, type Run } from "./features/workspace/WorkspaceRail";
import { LocaleProvider, useI18n } from "./i18n/LocaleContext";

type Archive = { screens: { id: string; path: string }[] };

function archiveUrl(name: string, run: Run) {
  return archiveFileUrl(name, run.key);
}

function decodeOverview(raw: unknown): Archive {
  return raw as Archive;
}

async function json(url: string) {
  const response = await fetch(url);
  if (!response.ok) throw Error("archive-load-failed");
  return response.json();
}

function Viewer({
  initialRuns,
  run,
  archive,
  error,
}: {
  initialRuns: Run[];
  run?: Run;
  archive?: Archive;
  error?: string;
}) {
  const { t } = useI18n();
  const [pickerOpen, setPickerOpen] = useState(false);
  return (
    <main className="viewer" data-runs={initialRuns.length} data-picker={pickerOpen ? "open" : "closed"}>
      <WorkspaceRail run={run} open={() => setPickerOpen(true)} />
      {archive && run ? (
        <section>{run.project}</section>
      ) : (
        <output>{error ?? t.noSavedMaps}</output>
      )}
    </main>
  );
}

const root = createRoot(document.getElementById("root")!);
if (new URLSearchParams(location.search).get("view") === "model") {
  const { ModelView } = await import("./features/model/ModelView");
  root.render(
    <LocaleProvider>
      <ModelView />
    </LocaleProvider>,
  );
} else {
  let runs: Run[] = [],
    run: Run | undefined;
  try {
    runs = await json(runsIndexUrl());
    const key = new URLSearchParams(location.search).get("run");
    run = key === null ? runs[0] : runs.find((r) => r.key === key);
    if (key !== null && !run) throw Error("workspace-unavailable");
    const compare =
      isStaticArchiveMode() &&
      run?.comparison &&
      (run.comparisonOnly || new URLSearchParams(location.search).get("view") === "compare");
    const archive =
      run && !compare ? decodeOverview(await json(archiveUrl("graph.json", run))) : undefined;
    root.render(
      <LocaleProvider>
        <Viewer initialRuns={runs} run={run} archive={archive} />
      </LocaleProvider>,
    );
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    root.render(
      <LocaleProvider>
        <Viewer initialRuns={runs} run={run} error={message} />
      </LocaleProvider>,
    );
  }
}
"#,
    );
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
    let rail = component(&model, "WorkspaceRail");
    let passed_run = Expr::Slot {
        slot: run.id.clone(),
        path: vec![],
    };
    assert!(
        contains_node(&component(&model, "Viewer").root, &|node| {
            let Node::Instance(instance) = node else {
                return false;
            };
            instance.component == rail.id && instance.props.get("run") == Some(&passed_run)
        }),
        "the root must pass its selected run into the switch"
    );
    // The fallback may be modelled as a slot path or as an index on the slot; both read
    // `t.selectWorkspace`.
    let label_with = |fallback: Expr| Expr::Binary {
        operator: "??".into(),
        left: Box::new(Expr::OptionalIndex {
            object: Box::new(Expr::Slot {
                slot: slot(&model, "WorkspaceRail", "run").id.clone(),
                path: vec![],
            }),
            key: Box::new(Expr::Literal {
                value: Value::from("project"),
            }),
        }),
        right: Box::new(fallback),
    };
    let t_slot = slot(&model, "WorkspaceRail", "t").id.clone();
    let project_labels = [
        label_with(Expr::Slot {
            slot: t_slot.clone(),
            path: vec!["selectWorkspace".into()],
        }),
        label_with(Expr::Index {
            object: Box::new(Expr::Slot {
                slot: t_slot,
                path: vec![],
            }),
            key: Box::new(Expr::Literal {
                value: Value::from("selectWorkspace"),
            }),
        }),
    ];
    assert!(
        contains_node(&rail.root, &|node| {
            let Node::Element(element) = node else {
                return false;
            };
            element.tag == "strong" && element.children.iter().any(|child| {
            matches!(child, Node::Text(text) if project_labels.iter().any(|label| text.parts.contains(label)))
        })
        }),
        "the switch label must read the selected project and its declared fallback"
    );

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
        picker_source(r#"item === null ? rows[0] : rows.find((row) => row.key === item)"#),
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

#[test]
fn manifest_fetch_preserves_request_identity() {
    let project = tempfile::tempdir().expect("fixture");
    let root = project.path();
    for relative in [
        "archive/runs.json",
        "outside.test/archive/runs.json",
        "archive/r%75ns.json",
    ] {
        write(&root.join(relative), catalog());
    }
    #[cfg(unix)]
    write(&root.join("custom:runs.json"), catalog());
    write(&root.join("index.html"), "<!doctype html>");
    let picker = picker_source("item === null ? rows[0] : rows.find((row) => row.key === item)");
    for (request, proven) in [
        ("./archive/runs.json", true),
        ("/archive/runs.json#menu?tab=2", true),
        ("/archive/runs.json?run=cedar", false),
        ("/archive/runs.json?run=unknown#menu", false),
        ("//outside.test/archive/runs.json", false),
        ("custom:runs.json", false),
        ("archive/r%75ns.json", false),
    ] {
        write(
            &root.join("Picker.tsx"),
            picker.replace("json(runsIndexUrl())", &format!("json({request:?})")),
        );
        let model = extract(root, Path::new("Picker.tsx")).expect("extract");
        let selected = slot(&model, "Picker", "selected");
        if proven {
            assert_eq!(
                source_json(&model, "archive/runs.json").sha256,
                format!("{:x}", Sha256::digest(catalog().as_bytes())),
            );
            assert_eq!(
                literal_field(selected.initial.as_ref().expect("selected row"), "key"),
                Some("amber"),
                "{request}"
            );
        } else {
            assert!(selected.initial.is_none(), "{request}");
            assert!(
                model
                    .files
                    .iter()
                    .all(|file| file.language != Language::Json),
                "{request}"
            );
            assert!(
                model
                    .diagnostics
                    .iter()
                    .any(|d| d.code == "static-manifest-unresolved"),
                "{request}"
            );
        }
    }
}

#[test]
fn relative_json_import_does_not_load_a_query_stripped_file() {
    let project = tempfile::tempdir().expect("fixture");
    let root = project.path();
    write(&root.join("archive/runs.json"), catalog());
    let picker = r#"
import rows from "../archive/runs.json?run=other.json";
function Picker({selected}) { return <header>{selected.name}</header>; }
const item = new URLSearchParams(location.search).get("item");
const selected = item === null ? rows[0] : rows.find(row => row.key === item);
document.getElementById("root").render(<Picker selected={selected}/>);
"#;
    for (spec, proven) in [
        ("../archive/runs.json?run=other.json", false),
        ("../archive/runs.json#copy.json", false),
        ("../archive/runs.json", true),
    ] {
        write(
            &root.join("src/Picker.tsx"),
            picker.replace("../archive/runs.json?run=other.json", spec),
        );
        let model = extract(root, Path::new("src/Picker.tsx")).expect("extract");
        let initial = &slot(&model, "Picker", "selected").initial;
        if proven {
            assert_eq!(
                literal_field(initial.as_ref().expect("selected"), "key"),
                Some("amber")
            );
            source_json(&model, "archive/runs.json");
        } else {
            assert!(initial.is_none(), "{spec}");
            assert!(
                model
                    .files
                    .iter()
                    .all(|file| file.path != "archive/runs.json"),
                "{spec}"
            );
        }
    }
}

#[test]
fn only_decoded_response_bytes_can_initialize_the_collection() {
    let project = tempfile::tempdir().expect("fixture");
    let root = project.path();
    write(&root.join("archive/runs.json"), catalog());
    write(&root.join("index.html"), "<!doctype html>");
    let picker = picker_source("item === null ? rows[0] : rows.find((row) => row.key === item)");
    let wrapper = "const response = await fetch(url);\n  return response.json();";
    assert!(picker.contains(wrapper));
    for (binding, body, module, proven) in [
        ("await json(runsIndexUrl())", wrapper, "", true),
        (
            "await (await fetch(runsIndexUrl())).json()",
            wrapper,
            "",
            true,
        ),
        (
            "await json(runsIndexUrl())",
            "return (await fetch(url)).json();",
            "",
            true,
        ),
        (
            "await json(runsIndexUrl())",
            "const response = await fetch(url); if (!response.ok) throw Error('load failed'); return response.json();",
            "",
            true,
        ),
        (
            "await json(runsIndexUrl())",
            "const response = await fetch(url); response.json = replacement; return response.json();",
            "",
            false,
        ),
        (
            "await json(runsIndexUrl())",
            "const response = await fetch(url); if (hidden) throw Error('not allowed'); return response.json();",
            "",
            false,
        ),
        ("await fetch(runsIndexUrl())", wrapper, "", false),
        ("json(runsIndexUrl())", wrapper, "", false),
        (r#""./archive/runs.json""#, wrapper, "", false),
        (
            "await json(runsIndexUrl())",
            "const response = fetch(url); return response.json();",
            "",
            false,
        ),
        (
            "await json(runsIndexUrl())",
            "return fetch(url).json();",
            "",
            false,
        ),
        (
            "await json(runsIndexUrl())",
            wrapper,
            "const {fetch} = otherClient;",
            false,
        ),
        (
            "await json(runsIndexUrl())",
            wrapper,
            "import {fetch} from 'other-client';",
            false,
        ),
        (
            "await json(runsIndexUrl())",
            "const fetch = otherClient; const response = await fetch(url); return response.json();",
            "",
            false,
        ),
        (
            "await json(runsIndexUrl())",
            wrapper,
            "function unrelated(fetch) { return fetch; }",
            true,
        ),
    ] {
        let source = picker.replace(wrapper, body).replace(
            "rows = await json(runsIndexUrl());",
            &format!("rows = {binding};"),
        );
        write(&root.join("Picker.tsx"), format!("{module}\n{source}"));
        let model = extract(root, Path::new("Picker.tsx")).expect("extract");
        let initial = &slot(&model, "Picker", "selected").initial;
        if proven {
            assert_eq!(
                literal_field(initial.as_ref().expect("selected row"), "key"),
                Some("amber")
            );
            source_json(&model, "archive/runs.json");
        } else {
            assert!(initial.is_none(), "{binding} {body} {module}");
            assert!(
                model
                    .files
                    .iter()
                    .all(|file| file.path != "archive/runs.json"),
                "{binding}"
            );
            assert!(
                model
                    .diagnostics
                    .iter()
                    .any(|d| d.code == "static-manifest-unresolved"),
                "{binding}"
            );
        }
    }
}

#[test]
fn large_json_is_referenced_by_digest_and_expands_through_inputs() {
    let project = tempfile::tempdir().expect("fixture");
    let mut rows = Vec::new();
    for index in 0..90 {
        rows.push(serde_json::json!({
            "key": format!("row-{index}"),
            "name": format!("Row {index}"),
            "color": "#226644",
            "width": 240,
            "padding": "x".repeat(900),
        }));
    }
    write(
        &project.path().join("public/data/rows.json"),
        serde_json::to_string(&rows).expect("rows"),
    );
    write(&project.path().join("index.html"), "<!doctype html>");
    write(
        &project.path().join("Picker.tsx"),
        picker_source(r#"item === null ? rows[0] : rows.find((row) => row.key === item)"#)
            .replace("\"/archive/runs.json\"", "\"/data/rows.json\"")
            .replace("`${base}/runs.json`", "`${base}/data/rows.json`"),
    );
    let model = extract(project.path(), Path::new("Picker.tsx")).expect("extract");
    assert_eq!(
        model,
        extract(project.path(), Path::new("Picker.tsx")).expect("repeat")
    );
    let bytes = fs::read(project.path().join("public/data/rows.json")).expect("bytes");
    let sha = format!("{:x}", Sha256::digest(&bytes));
    let items = slot(&model, "Picker", "items");
    assert!(matches!(
        items.initial.as_ref(),
        Some(Expr::StaticAsset { path, sha256 }) if path == "public/data/rows.json" && sha256 == &sha
    ));
    let selected = slot(&model, "Picker", "selected");
    let json = serde_json::to_value(selected.initial.as_ref().expect("selected")).expect("json");
    assert!(
        json.to_string().contains("staticAsset"),
        "large selected data must reference the asset: {json}"
    );
    assert!(
        !model
            .to_json()
            .expect("model json")
            .contains("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"),
        "large payload must not be inlined"
    );
}

#[test]
fn direct_json_fetch_initializes_a_component_prop() {
    let project = tempfile::tempdir().expect("fixture");
    write(
        &project.path().join("public/settings.json"),
        r#"{"title":"Settings","count":2}"#,
    );
    write(&project.path().join("index.html"), "<!doctype html>");
    write(
        &project.path().join("Viewer.tsx"),
        r#"
async function json(url: string) {
  const response = await fetch(url);
  return response.json();
}
function Viewer({ settings }: { settings?: { title: string; count: number } }) {
  return <h1>{settings.title}</h1>;
}
const settings = await json("/settings.json");
document.getElementById("root").render(<Viewer settings={settings} />);
"#,
    );
    let model = extract(project.path(), Path::new("Viewer.tsx")).expect("extract");
    let settings = slot(&model, "Viewer", "settings");
    assert_eq!(
        settings.initial,
        Some(Expr::Literal {
            value: serde_json::json!({"title":"Settings","count":2})
        })
    );
}

#[test]
fn settled_static_json_effect_uses_a_bounded_pure_transform() {
    let project = tempfile::tempdir().expect("fixture");
    write(
        &project.path().join("archive/report.json"),
        r#"{"total":2,"items":[{"name":"first"}]}"#,
    );
    write(
        &project.path().join("index.html"),
        r#"<!doctype html><meta name="dui-static-archive" content="./archive">"#,
    );
    write(
        &project.path().join("Card.tsx"),
        r#"
import { useEffect, useState } from "react";
function archiveBase(): string | null {
  if (typeof document === "undefined") return null;
  const meta = document.querySelector('meta[name="dui-static-archive"]');
  const value = meta?.content?.trim();
  return value ? value.replace(/\/+$/, "") : null;
}
function reportUrl(): string {
  const base = archiveBase();
  return base ? `${base}/report.json` : "/report.json";
}
function decodeReport(raw: any) {
  return { total: raw.total, first: raw.items[0].name };
}
export function Card() {
  const [report, setReport] = useState<any>(null);
  useEffect(() => {
    const controller = new AbortController();
    fetch(reportUrl(), { cache: "no-store", signal: controller.signal })
      .then((res) => (res.ok ? res.json() : null))
      .then((raw) => {
        if (!controller.signal.aborted) setReport(decodeReport(raw));
      })
      .catch(() => {
        if (!controller.signal.aborted) setReport(null);
      });
    return () => controller.abort();
  }, []);
  return <p>{report?.first}</p>;
}
"#,
    );
    let model = extract(project.path(), Path::new("Card.tsx")).expect("extract");
    let report = slot(&model, "Card", "report");
    let first_visit = report
        .first_visit
        .as_ref()
        .expect("settled report first visit");
    let json = serde_json::to_value(first_visit).expect("json");
    assert!(
        json.to_string().contains("decodeReport") || json.to_string().contains("total"),
        "first visit must carry the bounded transform expression: {json}"
    );
    assert!(
        !json.to_string().contains("\"kind\":\"opaque\""),
        "settled transform must not stay opaque: {json}"
    );
}

#[test]
fn row_keyed_static_json_effect_uses_the_singleton_first_visit_row() {
    let project = tempfile::tempdir().expect("fixture");
    write(
        &project.path().join("public/data/one.json"),
        r#"{"total":7}"#,
    );
    write(&project.path().join("index.html"), "<!doctype html>");
    write(
        &project.path().join("App.tsx"),
        r#"
import { useEffect, useState } from "react";
function dataUrl(key: string): string {
  return `/data/${encodeURIComponent(key)}.json`;
}
function decode(raw: any) {
  return { total: raw.total };
}
function Child({ row }: { row: { key: string } }) {
  const [report, setReport] = useState<any>(null);
  useEffect(() => {
    const controller = new AbortController();
    fetch(dataUrl(row.key), { cache: "no-store", signal: controller.signal })
      .then((res) => (res.ok ? res.json() : null))
      .then((raw) => {
        if (!controller.signal.aborted) setReport(decode(raw));
      });
    return () => controller.abort();
  }, [row.key]);
  return <span>{report?.total}</span>;
}
export function App() {
  return <Child row={{ key: "one" }} />;
}
"#,
    );
    let model = extract(project.path(), Path::new("App.tsx")).expect("extract");
    let report = slot(&model, "Child", "report");
    let json =
        serde_json::to_value(report.first_visit.as_ref().expect("first visit")).expect("json");
    assert!(
        json.to_string().contains("staticAsset") || json.to_string().contains("total"),
        "row-keyed JSON must be linked: {json}"
    );
}

#[test]
fn static_document_meta_can_prove_a_memoized_render_url_factory() {
    let project = tempfile::tempdir().expect("fixture");
    write(
        &project.path().join("index.html"),
        r#"<!doctype html><meta name="dui-static-archive" content="./archive">"#,
    );
    write(
        &project.path().join("Card.tsx"),
        r#"
function archiveBase(): string | null {
  if (typeof document === "undefined") return null;
  const meta = document.querySelector('meta[name="dui-static-archive"]');
  const value = meta?.content?.trim();
  return value ? value.replace(/\/+$/, "") : null;
}
function fileUrl(name: string, key: string): string {
  const base = archiveBase();
  return base
    ? `${base}/${encodeURIComponent(key)}/${encodeURIComponent(name)}`
    : `/archive/${encodeURIComponent(name)}?run=${encodeURIComponent(key)}`;
}
const urls = new WeakMap<object, (name: string) => string>();
function urlFor(row: { key: string }) {
  let url = urls.get(row);
  if (!url) {
    url = (name: string) => fileUrl(name, row.key);
    urls.set(row, url);
  }
  return url;
}
export function Card({ row }: { row: { key: string } }) {
  const imageUrl = urlFor(row);
  return <img src={imageUrl("capture.png")} />;
}
"#,
    );
    let model = extract(project.path(), Path::new("Card.tsx")).expect("extract");
    let image_url = slot(&model, "Card", "imageUrl");
    let json =
        serde_json::to_value(image_url.initial.as_ref().expect("image url factory")).expect("json");
    assert!(
        !json.to_string().contains("\"kind\":\"opaque\""),
        "memoized static URL factory must not stay opaque: {json}"
    );
}

fn resource_fixture(extra: &str) -> String {
    format!(
        r#"
import {{ useEffect, useRef, useState }} from "react";
const SCRIPT_URL = "https://assets.example.test/check.js";
function loadScript() {{
  let promise: Promise<void> | null = null;
  return promise ?? (promise = new Promise((resolve, reject) => {{
    const element = document.createElement("script");
    element.src = SCRIPT_URL;
    element.addEventListener("load", () => resolve());
    element.addEventListener("error", () => reject(new Error("load")));
    document.head.appendChild(element);
  }}));
}}
function useBag(input: {{ enabled: boolean }}) {{
  const {{ enabled }} = input;
  const [message, setMessageState] = useState<string | null>(null);
  const [ready, setReadyState] = useState(false);
  const setError = (value: string | null) => {{
    setMessageState(value);
  }};
  return {{ message, ready, enabled, setError, setReady: setReadyState }};
}}
function Loader(props: {{ onError: () => void; onReady: () => void }}) {{
  const callbacks = useRef({{ onError: props.onError }});
  useEffect(() => {{
    loadScript().then(() => props.onReady()).catch(() => {{
      callbacks.current.onError();
    }});
  }}, [props.onError]);
  return null;
}}
export function Page() {{
  const bag = useBag({{ enabled: true }});
  return <section>{{bag.enabled ? <Loader onReady={{() => bag.setReady(true)}} onError={{() => {{ bag.setError("security check failed"); }}}} /> : null}}<p>{{bag.message}}</p></section>;
}}
{extra}
"#
    )
}

#[test]
fn settled_resource_error_effect_reaches_parent_record_state() {
    let project = tempfile::tempdir().expect("fixture");
    write(&project.path().join("Page.tsx"), resource_fixture(""));
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    let bag = slot(&model, "Page", "bag");
    let initial = serde_json::to_value(&bag.initial).expect("initial json");
    assert!(
        initial.to_string().contains("enabled"),
        "hook input dataflow must retain the returned input field: {initial}"
    );
    let first_visit = bag
        .first_visit
        .as_ref()
        .expect("resource failure must produce a settled first visit");
    let json = serde_json::to_value(first_visit).expect("json");
    let text = json.to_string();
    assert!(
        text.contains("resourceAvailability"),
        "settled value must be keyed by the resource environment fact: {text}"
    );
    assert!(
        text.contains("security check failed"),
        "settled value must contain the parent setter argument: {text}"
    );
    assert!(
        text.contains("https://assets.example.test/check.js"),
        "settled value must use the exact script URL: {text}"
    );
}

#[test]
fn resource_effect_dynamic_url_stays_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("").replace(
        "element.src = SCRIPT_URL;",
        "element.src = `${SCRIPT_URL}?v=${Math.random()}`;",
    );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_none(),
        "a dynamic resource URL must stay unknown"
    );
}

#[test]
fn resource_effect_multiple_instances_stay_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("").replace(
        "<Loader onReady={() => bag.setReady(true)} onError={() => { bag.setError(\"security check failed\"); }} />",
        "<><Loader onReady={() => bag.setReady(true)} onError={() => { bag.setError(\"security check failed\"); }} /><Loader onReady={() => bag.setReady(true)} onError={() => { bag.setError(\"security check failed\"); }} /></>",
    );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_none(),
        "competing instances must not pick an arbitrary callback"
    );
}

#[test]
fn settled_resource_error_effect_accepts_a_direct_prop_callback() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("").replace("callbacks.current.onError();", "props.onError();");
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_some(),
        "a direct zero-argument callback prop continuation must settle"
    );
}

#[test]
fn resource_effect_parent_write_bound_stays_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let repeated = (0..9)
        .map(|_| "bag.setError(\"security check failed\");")
        .collect::<Vec<_>>()
        .join("\n        ");
    let source = resource_fixture("").replace(
        "bag.setError(\"security check failed\")",
        repeated.trim_end_matches(';'),
    );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_none(),
        "more than eight parent writes are outside the documented bound"
    );
}

#[test]
fn settled_resource_load_effect_uses_the_then_continuation_when_proven() {
    let project = tempfile::tempdir().expect("fixture");
    write(&project.path().join("Page.tsx"), resource_fixture(""));
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    let first_visit = slot(&model, "Page", "bag")
        .first_visit
        .as_ref()
        .expect("settled first visit");
    let json = serde_json::to_value(first_visit).expect("json");
    let ready = json
        .pointer("/consequent/alternate/fields/ready/value")
        .and_then(Value::as_bool);
    assert_eq!(
        ready,
        Some(true),
        "a proven load listener must select the then continuation: {json}"
    );
}

#[test]
fn resource_effect_chain_link_bound_stays_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let extra_links = ".then(() => undefined)".repeat(8);
    let source = resource_fixture("").replace(
        "loadScript().then(() => props.onReady())",
        &format!("loadScript(){extra_links}.then(() => props.onReady())"),
    );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_none(),
        "more than eight promise-chain links are outside the documented bound"
    );
}

#[test]
fn settled_resource_effect_accepts_empty_mount_dependencies() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("").replace("[props.onError]", "[]");
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_some(),
        "an empty dependency array is a mount-only effect"
    );
}

#[test]
fn resource_effect_without_dependencies_stays_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("").replace("\n  }, [props.onError]);", "\n  });");
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_none(),
        "an effect without a dependency array is not mount-only"
    );
}

#[test]
fn settled_resource_effect_accepts_a_destructured_prop_callback() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("")
        .replace(
            "function Loader(props: { onError: () => void; onReady: () => void }) {",
            "function Loader({ onError, onReady }: { onError: () => void; onReady: () => void }) {",
        )
        .replace("props.onError", "onError")
        .replace("props.onReady", "onReady")
        .replace("callbacks.current.onError();", "onError();");
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_some(),
        "a destructured zero-argument callback prop continuation must settle"
    );
}

#[test]
fn settled_resource_effect_accepts_a_direct_parent_state_setter() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("")
        .replace(
            "export function Page() {\n  const bag = useBag({ enabled: true });",
            "export function Page() {\n  const [direct, setDirect] = useState(false);\n  const bag = useBag({ enabled: true });",
        )
        .replace(
            "bag.setError(\"security check failed\");",
            "setDirect(true); bag.setError(\"security check failed\");",
        );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    let direct = slot(&model, "Page", "direct");
    let json = serde_json::to_value(
        direct
            .first_visit
            .as_ref()
            .expect("direct setter must produce a first visit"),
    )
    .expect("json");
    assert!(
        json.to_string().contains("resourceAvailability"),
        "direct parent state must be keyed by the resource fact: {json}"
    );
}

#[test]
fn resource_effect_without_error_rejection_stays_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let source = resource_fixture("").replace(
        "element.addEventListener(\"error\", () => reject(new Error(\"load\")));",
        "element.addEventListener(\"error\", () => undefined);",
    );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    assert!(
        slot(&model, "Page", "bag").first_visit.is_none(),
        "without unconditional error rejection the resource outcome is unknown"
    );
}

#[test]
fn resource_effect_component_bound_leaves_effects_after_eight_unresolved() {
    let project = tempfile::tempdir().expect("fixture");
    let mut props = String::new();
    let mut effects = String::new();
    let mut passed = String::new();
    for index in 0..9 {
        props.push_str(&format!("onError{index}: () => void; "));
        effects.push_str(&format!(
            "useEffect(() => {{ loadScript().catch(() => props.onError{index}()); }}, []);\n  "
        ));
        passed.push_str(&format!(
            "onError{index}={{() => bag.setError(\"error{index}\")}} "
        ));
    }
    let source = resource_fixture("")
        .replace(
            "function Loader(props: { onError: () => void; onReady: () => void }) {",
            &format!("function Loader(props: {{ {props}onError: () => void; onReady: () => void }}) {{\n  {effects}"),
        )
        .replace(
            "<Loader onReady={() => bag.setReady(true)}",
            &format!("<Loader {passed}onReady={{() => bag.setReady(true)}}"),
        );
    write(&project.path().join("Page.tsx"), source);
    let model = extract(project.path(), Path::new("Page.tsx")).expect("extract");
    let first_visit = slot(&model, "Page", "bag")
        .first_visit
        .as_ref()
        .expect("the first eight effects remain in the documented bound");
    let json = serde_json::to_value(first_visit).expect("json").to_string();
    assert!(
        json.contains("error0"),
        "first bounded effect settles: {json}"
    );
    assert!(
        !json.contains("error8"),
        "the ninth resource effect is outside the documented bound: {json}"
    );
}

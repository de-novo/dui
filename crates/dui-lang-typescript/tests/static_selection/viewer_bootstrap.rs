//! The bootstrap of a viewer with a public manifest.

use super::{PUBLIC_RUNS, PUBLIC_SHA, component, literal_field, slot, source_json, write};
use dui_core::source_model::{Expr, Language, Node, SlotKind};
use dui_lang_typescript::extract;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;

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

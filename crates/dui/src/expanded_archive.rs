//! Additive expanded screen-model generation for saved `dui map` archives.
//!
//! `source-model.json` remains the canonical unexpanded source model for interactive
//! state selection, hot reload and `dui expand`. Alongside it, saved archives emit
//! `expanded-model.json`: a schema-v1 `SourceModel` whose screen components are
//! statically expanded via `dui-expand` so model-only renderers (`dui-layout` and
//! GPUI desktop/WebAssembly viewers) can lay out and paint multi-component screens
//! directly from an archived run without re-running the CLI or launching a browser.

mod combined_screens;
mod execution;
mod node_locations;

use crate::analysis;
use combined_screens::CombinedScreens;
use dui_core::source_model as sm;
pub(crate) use execution::ArchiveExecution;
use execution::public_tree;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) const ARCHIVE_FILE: &str = "expanded-model.json";

/// Statically expand every screen component in `model` into a single schema-v1
/// `SourceModel` suitable for direct consumption by `dui-layout` and GPUI viewers.
pub(crate) fn build(
    model: &sm::SourceModel,
    source_inputs: Option<&Value>,
) -> Result<Option<sm::SourceModel>, String> {
    build_for_viewport(model, source_inputs, None, Host::default(), None)
}

/// What the computer or its user says about the browser the screens are shown in.
#[derive(Clone, Copy, Default)]
pub(crate) struct Host {
    pub scrollbar: Option<sm::ScrollbarEnvironment>,
    pub operating_system: Option<sm::OperatingSystem>,
}

pub(crate) fn build_for_viewport(
    model: &sm::SourceModel,
    source_inputs: Option<&Value>,
    mut viewport: Option<(dui_expand::Viewport, crate::archive_text::FontSession<'_>)>,
    host: Host,
    mut execution: Option<&mut ArchiveExecution>,
) -> Result<Option<sm::SourceModel>, String> {
    let mut values = crate::source_inputs::selected_values(source_inputs, None).unwrap_or_default();
    let environment = &mut values.environment;
    environment.scrollbar = host.scrollbar.or(environment.scrollbar);
    environment.operating_system = host.operating_system.or(environment.operating_system);
    let mut combined = CombinedScreens::new(model);
    for component in shown_components(model) {
        let options = dui_expand::ExpandOptions {
            component,
            values: values.clone(),
            viewport: viewport.as_ref().map(|(size, _)| *size),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: BTreeMap::new(),
        };
        let executed = execution
            .as_deref_mut()
            .and_then(|run| run.screen(model, source_inputs, &options));
        combined.add(match executed {
            Some(expanded) => expanded,
            None => expand_statically(model, &options, viewport.as_mut().map(|(_, fonts)| fonts))?,
        });
    }
    let Some(mut combined) = combined.into_model() else {
        return Ok(None);
    };
    if let Some(run) = execution {
        combined.executed_document = None;
        combined.diagnostics.append(&mut run.diagnostics);
        // Also sanitize static fallbacks. Preserve the node and its identity.
        for component in &mut combined.components {
            public_tree(&mut component.root)?;
        }
    }
    sm::validate(&combined).map_err(|errors| {
        errors
            .iter()
            .take(5)
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    Ok(Some(combined))
}

/// The components that the screens show, or every component when there are no screens.
fn shown_components(model: &sm::SourceModel) -> BTreeSet<String> {
    if model.screens.is_empty() {
        return model
            .components
            .iter()
            .map(|component| component.id.clone())
            .collect();
    }
    model
        .screens
        .iter()
        .filter(|screen| model.component(&screen.component).is_some())
        .map(|screen| screen.component.clone())
        .collect()
}

fn expand_statically(
    model: &sm::SourceModel,
    options: &dui_expand::ExpandOptions,
    fonts: Option<&mut crate::archive_text::FontSession<'_>>,
) -> Result<sm::SourceModel, String> {
    match fonts {
        Some(fonts) => {
            crate::browserless_expand::expand_container_query_fixed_point(fonts, model, options)
                .map(|result| result.expanded)
        }
        None => dui_expand::expand_model(model, options),
    }
    .map(|expanded| expanded.model)
    .map_err(|error| format!("expand {}: {error}", options.component))
}

/// Write `expanded-model.json` beside `source-model.json` and attach additive references
/// to `graph` and `report` before those archive files are stored.
pub(crate) fn attach_to_archive(
    out: &Path,
    model: &sm::SourceModel,
    source_inputs: Option<&Value>,
    graph: &mut Value,
    report: &mut Value,
) -> Result<bool, (u8, Value)> {
    match build(model, source_inputs) {
        Ok(Some(expanded)) => {
            analysis::store_serialized(&out.join(ARCHIVE_FILE), &expanded)?;
            graph["expandedModel"] = json!(ARCHIVE_FILE);
            report["expandedModel"] = json!(ARCHIVE_FILE);

            let screen_ids: BTreeSet<&str> = expanded
                .screens
                .iter()
                .map(|screen| screen.id.as_str())
                .collect();
            let screen_components: BTreeSet<&str> = expanded
                .screens
                .iter()
                .map(|screen| screen.component.as_str())
                .collect();
            let screen_routes: BTreeSet<&str> = expanded
                .screens
                .iter()
                .filter_map(|screen| screen.route.as_deref())
                .collect();
            if let Some(nodes) = graph["nodes"].as_array_mut() {
                for node in nodes {
                    if node["kind"] != "screen" {
                        continue;
                    }
                    let matched = node["id"]
                        .as_str()
                        .is_some_and(|id| screen_ids.contains(id))
                        || node["component"]
                            .as_str()
                            .is_some_and(|component| screen_components.contains(component))
                        || node["label"]
                            .as_str()
                            .is_some_and(|route| screen_routes.contains(route));
                    if matched {
                        node["expandedModel"] = json!(ARCHIVE_FILE);
                        node["sourceModel"] = json!(ARCHIVE_FILE);
                    }
                }
            }
            Ok(true)
        }
        Ok(None) => Ok(false),
        Err(error) => {
            report["expandedModelError"] = json!(error);
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn write_file(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(path, content).expect("write test fixture file");
    }

    fn count_boxes(node: &dui_layout::BoxNode) -> usize {
        1 + node.children.iter().map(count_boxes).sum::<usize>()
    }

    fn assert_all_boxes_finite(node: &dui_layout::BoxNode) {
        assert!(node.x.is_finite() && node.y.is_finite());
        assert!(node.width.is_finite() && node.height.is_finite());
        assert!(node.width >= 0.0 && node.height >= 0.0);
        for child in &node.children {
            assert_all_boxes_finite(child);
        }
    }

    fn has_placeholder(node: &sm::Node) -> bool {
        match node {
            sm::Node::Placeholder(_) => true,
            sm::Node::Element(el) => el.children.iter().any(has_placeholder),
            sm::Node::Fragment(fr) => fr.children.iter().any(has_placeholder),
            sm::Node::Layer(layer) => layer.children.iter().any(has_placeholder),
            sm::Node::Instance(inst) => inst.children.iter().any(has_placeholder),
            sm::Node::Branch(branch) => branch
                .arms
                .iter()
                .any(|arm| arm.children.iter().any(has_placeholder)),
            sm::Node::List(list) => list.children.iter().any(has_placeholder),
            sm::Node::RenderFunction(rf) => rf.children.iter().any(has_placeholder),
            sm::Node::CreateElement(ce) => ce.children.iter().any(has_placeholder),
            sm::Node::Text(_) | sm::Node::Outlet(_) | sm::Node::Invoke(_) => false,
        }
    }

    fn layout_input(component: &str) -> dui_layout::LayoutInput {
        dui_layout::LayoutInput {
            component: component.to_owned(),
            width: 1440.0,
            height: 920.0,
            root_font_size: None,
            font_scale: None,
            zoom: None,
            color_scheme: None,
        }
    }

    fn layout_every_screen(model: &sm::SourceModel) {
        assert!(
            !model.screens.is_empty(),
            "expected at least one screen in expanded model"
        );
        let mut measurer = dui_layout::DeterministicTextMeasurer::default();
        for screen in &model.screens {
            let input = layout_input(&screen.component);
            let tree =
                dui_layout::layout_model(model, &input, &mut measurer).unwrap_or_else(|error| {
                    panic!(
                        "dui-layout failed for screen {} ({}): {error}",
                        screen.id, screen.component
                    )
                });
            assert_all_boxes_finite(&tree.root);
            assert!(
                count_boxes(&tree.root) >= 1,
                "expected non-empty box tree for screen {} ({})",
                screen.id,
                screen.component
            );
        }
    }

    #[test]
    fn react_multi_component_archive_emits_schema_valid_expanded_model_that_lays_out_every_screen()
    {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_file(
            &root.join("package.json"),
            r#"{"name":"react-multi","private":true,"dependencies":{"react":"^19.0.0","react-dom":"^19.0.0","react-router-dom":"^7.0.0"}}"#,
        );
        write_file(
            &root.join("src/components/AppShell.tsx"),
            r#"
export function AppShell({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <>
      <header>
        <nav>
          <a href="/">Overview</a>
          <a href="/settings">Settings</a>
        </nav>
        <h1>{title}</h1>
      </header>
      <main>{children}</main>
      <footer>Workspace footer</footer>
    </>
  );
}
"#,
        );
        write_file(
            &root.join("src/components/MetricCard.tsx"),
            r#"
export function MetricCard({ label, value }: { label: string; value: string }) {
  return (
    <section>
      <h2>{label}</h2>
      <p>{value}</p>
    </section>
  );
}
"#,
        );
        write_file(
            &root.join("src/pages/Overview.tsx"),
            r#"
import { AppShell } from "../components/AppShell";
import { MetricCard } from "../components/MetricCard";

export function Overview({ showBanner }: { showBanner?: boolean }) {
  return (
    <AppShell title="Overview">
      <MetricCard label="Active runs" value="42" />
      {showBanner ? <aside>Banner active</aside> : null}
    </AppShell>
  );
}
"#,
        );
        write_file(
            &root.join("src/pages/Settings.tsx"),
            r#"
import { AppShell } from "../components/AppShell";

export function Settings() {
  return (
    <AppShell title="Settings">
      <section>
        <p>Notification preferences</p>
      </section>
    </AppShell>
  );
}
"#,
        );
        write_file(
            &root.join("src/App.tsx"),
            r#"
import { BrowserRouter, Route, Routes } from "react-router-dom";
import { Overview } from "./pages/Overview";
import { Settings } from "./pages/Settings";

export function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<Overview />} />
        <Route path="/settings" element={<Settings />} />
      </Routes>
    </BrowserRouter>
  );
}
"#,
        );
        write_file(
            &root.join("src/main.tsx"),
            r#"
import { createRoot } from "react-dom/client";
import { App } from "./App";

createRoot(document.getElementById("root")!).render(<App />);
"#,
        );

        let reply =
            crate::tsx_map::publish(root, &root.join("src/main.tsx")).expect("tsx_map::publish");
        let output = PathBuf::from(reply["output"].as_str().expect("archive output dir"));

        let source_text =
            fs::read_to_string(output.join("source-model.json")).expect("read source-model.json");
        let source_model = sm::SourceModel::from_json(&source_text).expect("valid source model");

        // On the unexpanded source model, the Overview screen root is `<AppShell>` (a component
        // instance), which previously failed direct layout with `component expands to no layout nodes`.
        let overview_screen = source_model
            .screens
            .iter()
            .find(|screen| screen.route.as_deref() == Some("/"))
            .expect("overview screen");
        let unexpanded_err = dui_layout::layout_model(
            &source_model,
            &layout_input(&overview_screen.component),
            &mut dui_layout::DeterministicTextMeasurer::default(),
        )
        .expect_err("unexpanded component-instance root cannot lay out directly");
        assert!(
            unexpanded_err
                .to_string()
                .contains("component expands to no layout nodes"),
            "unexpected error: {unexpanded_err}"
        );

        // The archive additively writes `expanded-model.json` and preserves `source-model.json`.
        let expanded_text =
            fs::read_to_string(output.join(ARCHIVE_FILE)).expect("read expanded-model.json");
        let expanded_model =
            sm::SourceModel::from_json(&expanded_text).expect("schema-valid expanded model");
        assert_eq!(expanded_model.screens.len(), source_model.screens.len());

        let graph: Value =
            serde_json::from_str(&fs::read_to_string(output.join("graph.json")).expect("graph"))
                .expect("parse graph.json");
        let report: Value =
            serde_json::from_str(&fs::read_to_string(output.join("report.json")).expect("report"))
                .expect("parse report.json");
        assert_eq!(graph["sourceModel"], "source-model.json");
        assert_eq!(graph["expandedModel"], ARCHIVE_FILE);
        assert_eq!(report["sourceModel"], "source-model.json");
        assert_eq!(report["expandedModel"], ARCHIVE_FILE);
        for node in graph["nodes"].as_array().expect("graph nodes") {
            if node["kind"] == "screen" {
                assert_eq!(node["expandedModel"], ARCHIVE_FILE);
                assert_eq!(node["sourceModel"], ARCHIVE_FILE);
            }
        }

        // Unresolved dynamic prop (`showBanner`) stays honest as a placeholder rather than inventing UI.
        let expanded_overview = expanded_model
            .component(&overview_screen.component)
            .expect("expanded overview component");
        assert!(
            has_placeholder(&expanded_overview.root),
            "unresolved dynamic branch must remain an explicit placeholder"
        );

        // Every screen in `expanded-model.json` now lays out cleanly with finite boxes.
        layout_every_screen(&expanded_model);
    }

    #[test]
    fn repo_react_router_object_fixture_expands_and_lays_out_every_screen() {
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/react-router-object");
        if !fixture.is_dir() {
            return;
        }
        let reply = crate::tsx_map::publish(&fixture, &fixture.join("src/main.tsx"))
            .expect("publish react-router-object");
        let output = PathBuf::from(reply["output"].as_str().expect("archive output dir"));
        let expanded_text =
            fs::read_to_string(output.join(ARCHIVE_FILE)).expect("read expanded-model.json");
        let expanded_model =
            sm::SourceModel::from_json(&expanded_text).expect("valid expanded react-router-object");
        layout_every_screen(&expanded_model);
    }

    #[test]
    fn vue_multi_component_archive_emits_schema_valid_expanded_model_that_lays_out_every_screen() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_file(
            &root.join("package.json"),
            r#"{"name":"vue-multi","private":true,"type":"module","dependencies":{"vue":"^3.5.0","vue-router":"^5.0.0"}}"#,
        );
        write_file(
            &root.join("index.html"),
            r#"<!doctype html><html><body><div id="app"></div><script type="module" src="/main.js"></script></body></html>"#,
        );
        write_file(
            &root.join("main.js"),
            r##"import { createApp } from "vue";
import { createRouter, createWebHistory, RouterView } from "vue-router";
import HomePage from "./src/pages/index.vue";
import ReportsPage from "./src/pages/reports.vue";

const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: "/", component: HomePage },
    { path: "/reports", component: ReportsPage },
  ],
});
createApp(RouterView).use(router).mount("#app");
"##,
        );
        write_file(
            &root.join("src/route-map.d.ts"),
            r#"import type { RouteRecordInfo } from "vue-router";

declare module "vue-router/auto-routes" {
  export interface RouteNamedMap {
    "/": RouteRecordInfo<"/", "/", Record<never, never>, Record<never, never>, never>;
    "/reports": RouteRecordInfo<"/reports", "/reports", Record<never, never>, Record<never, never>, never>;
  }

  export interface _RouteFileInfoMap {
    "src/pages/index.vue": {
      routes: "/";
      views: never;
      pathParamNames: never;
    };
    "src/pages/reports.vue": {
      routes: "/reports";
      views: never;
      pathParamNames: never;
    };
  }
}
"#,
        );
        write_file(
            &root.join("src/components/PageShell.vue"),
            r#"<template>
  <header>
    <nav>
      <a href="/">Home</a>
      <a href="/reports">Reports</a>
    </nav>
  </header>
  <main><slot /></main>
  <footer>Vue footer</footer>
</template>
"#,
        );
        write_file(
            &root.join("src/pages/index.vue"),
            r#"<script setup lang="ts">
import PageShell from "../components/PageShell.vue";
</script>
<template>
  <PageShell>
    <h1>Dashboard</h1>
    <p>Summary metrics</p>
  </PageShell>
</template>
"#,
        );
        write_file(
            &root.join("src/pages/reports.vue"),
            r#"<script setup lang="ts">
import PageShell from "../components/PageShell.vue";
</script>
<template>
  <PageShell>
    <h1>Reports</h1>
    <p>Quarterly review</p>
  </PageShell>
</template>
"#,
        );

        let model = crate::vue::extract_source_model(root).expect("extract vue source model");
        let out = dir.path().join("archive");
        fs::create_dir_all(&out).expect("archive dir");
        let mut graph = json!({
            "nodes": model
                .screens
                .iter()
                .map(|screen| json!({
                    "id": screen.id,
                    "kind": "screen",
                    "label": screen.route.as_deref().unwrap_or(&screen.name),
                    "component": screen.component,
                }))
                .collect::<Vec<_>>(),
            "edges": [],
            "cells": [],
            "overview": [],
            "sourceModel": "source-model.json",
        });
        let mut report = json!({
            "sourceModel": "source-model.json",
            "cells": [],
        });
        analysis::store_serialized(&out.join("source-model.json"), &model)
            .expect("store vue source-model");
        let attached = attach_to_archive(&out, &model, None, &mut graph, &mut report)
            .expect("attach expanded vue archive");
        assert!(attached, "vue expanded archive failed: {report}");

        let expanded_text =
            fs::read_to_string(out.join(ARCHIVE_FILE)).expect("read vue expanded-model.json");
        let expanded_model =
            sm::SourceModel::from_json(&expanded_text).expect("schema-valid vue expanded model");
        assert_eq!(expanded_model.screens.len(), model.screens.len());
        assert_eq!(graph["sourceModel"], "source-model.json");
        assert_eq!(graph["expandedModel"], ARCHIVE_FILE);
        assert_eq!(report["expandedModel"], ARCHIVE_FILE);
        layout_every_screen(&expanded_model);
    }

    #[test]
    fn astro_multi_root_archive_lays_out_skip_link_header_main_and_footer() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_file(
            &root.join("package.json"),
            r#"{"name":"astro-multi-root","private":true,"dependencies":{"astro":"^5.0.0"}}"#,
        );
        write_file(
            &root.join("src/pages/index.astro"),
            "<h1>Home</h1><a href=\"/posts\">Posts</a>\n",
        );
        write_file(
            &root.join("src/pages/posts.astro"),
            "<h1>Posts</h1><p>Archive</p>\n",
        );
        let page_html = |title: &str, body: &str| {
            format!(
                concat!(
                    "<!doctype html><html><head><title>{title}</title></head><body>",
                    "<a class=\"skip\" href=\"#main-content\">Skip to content</a>",
                    "<header><nav><a href=\"/\">Home</a><a href=\"/posts\">Posts</a></nav></header>",
                    "<main id=\"main-content\">{body}</main>",
                    "<footer>AstroPaper footer</footer>",
                    "</body></html>"
                ),
                title = title,
                body = body
            )
        };
        write_file(
            &root.join("dist/index.html"),
            &page_html("Home", "<h1>Mingalaba</h1><p>Welcome post</p>"),
        );
        write_file(
            &root.join("dist/posts/index.html"),
            &page_html("Posts", "<h1>All Posts</h1><article>Entry one</article>"),
        );

        let reply = crate::astro_map::capture(root, false).expect("astro_map::capture");
        let output = PathBuf::from(reply["output"].as_str().expect("astro archive dir"));

        let graph: Value =
            serde_json::from_str(&fs::read_to_string(output.join("graph.json")).expect("graph"))
                .expect("parse astro graph.json");
        let report: Value =
            serde_json::from_str(&fs::read_to_string(output.join("report.json")).expect("report"))
                .expect("parse astro report.json");
        assert_eq!(graph["sourceModel"], "source-model.json");
        assert_eq!(graph["expandedModel"], ARCHIVE_FILE);
        assert_eq!(report["sourceModel"], "source-model.json");
        assert_eq!(report["expandedModel"], ARCHIVE_FILE);

        let source_model = sm::SourceModel::from_json(
            &fs::read_to_string(output.join("source-model.json")).expect("read astro source model"),
        )
        .expect("valid astro source model");
        let expanded_model = sm::SourceModel::from_json(
            &fs::read_to_string(output.join(ARCHIVE_FILE)).expect("read astro expanded model"),
        )
        .expect("valid astro expanded model");

        // Both source-model.json (multi-root fragment) and expanded-model.json lay out all 4 top-level regions!
        let mut measurer = dui_layout::DeterministicTextMeasurer::default();
        for model in [&source_model, &expanded_model] {
            layout_every_screen(model);
            let home = model
                .screens
                .iter()
                .find(|screen| screen.route.as_deref() == Some("/"))
                .expect("astro home screen");
            let tree =
                dui_layout::layout_model(model, &layout_input(&home.component), &mut measurer)
                    .expect("layout home");
            fn collect_tags(node: &dui_layout::BoxNode, out: &mut Vec<String>) {
                if let Some(tag) = &node.tag {
                    out.push(tag.clone());
                }
                for child in &node.children {
                    collect_tags(child, out);
                }
            }
            let mut tags = Vec::new();
            collect_tags(&tree.root, &mut tags);
            assert!(tags.iter().any(|t| t == "a"), "missing skip link: {tags:?}");
            assert!(
                tags.iter().any(|t| t == "header"),
                "missing header: {tags:?}"
            );
            assert!(tags.iter().any(|t| t == "main"), "missing main: {tags:?}");
            assert!(
                tags.iter().any(|t| t == "footer"),
                "missing footer: {tags:?}"
            );
        }
    }
}

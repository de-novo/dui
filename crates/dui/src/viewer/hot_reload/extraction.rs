//! Extracts the current source model and its map the way the archive was made.

use super::{
    executed_routes::routes_come_later,
    state::{Inner, state_discovery, state_edges, state_nodes},
    type_overlay::semantic_changed_paths,
};
use crate::tsx_map;
use dui_core::source_model::SourceModel;
use dui_lang_typescript::{
    LoadStats, ParseCache, WatchedEntries, extract_entries_watched_with_oracle_and_defaults,
    extract_incremental_watched_with_oracle_and_defaults,
};
use dui_ports::TypeOracleSession;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn html_entry(entries: &[PathBuf]) -> Option<&Path> {
    match entries {
        [entry]
            if matches!(
                entry.extension().and_then(|e| e.to_str()),
                Some("html" | "htm")
            ) =>
        {
            Some(entry)
        }
        _ => None,
    }
}

pub(super) fn html_directory<'a>(
    model: &SourceModel,
    discovery: &'a Value,
) -> Result<Option<crate::html_map::HtmlDirectory<'a>>, String> {
    if model.extractor.name != "dui-lang-html" || discovery["kind"] != "html-source" {
        return Ok(None);
    }
    let scope = match discovery.get("htmlDirectoryScope") {
        None => dui_lang_html::DirectoryScope::Recursive,
        Some(value) if value == "direct" => dui_lang_html::DirectoryScope::Direct,
        Some(_) => return Err("unknown HTML directory scope".into()),
    };
    match discovery.get("htmlDirectory") {
        Some(Value::String(path)) => Ok(Some(crate::html_map::HtmlDirectory { path, scope })),
        None if scope == dui_lang_html::DirectoryScope::Recursive => Ok(None),
        _ => Err("missing HTML directory for reload".into()),
    }
}

/// The map of `model` alone.
pub(super) fn projected_model(
    model: &SourceModel,
    entries: &[PathBuf],
    discovery: &Value,
) -> tsx_map::SourceProjection {
    if let Ok(Some(directory)) = html_directory(model, discovery) {
        return crate::html_map::project_directory(model, directory);
    }
    if has_html_map(model, entries) {
        return crate::html_map::project_model(model);
    }
    if discovery["kind"] == crate::route_inventory::DISCOVERY {
        return crate::route_inventory::project_model(model, discovery);
    }
    tsx_map::project_model(model)
}

fn has_html_map(model: &SourceModel, entries: &[PathBuf]) -> bool {
    html_entry(entries).is_some() && !crate::astro_map::is_astro_model(model)
}

/// The map of `model`, with what the archive knows beside it.
pub(super) fn projected_state(
    inner: &Inner,
    previous: &SourceModel,
    model: &SourceModel,
    entries: &[PathBuf],
    discovery: &Value,
) -> tsx_map::SourceProjection {
    let mut projection = projected_model(model, entries, discovery);
    if has_html_map(model, entries) || matches!(html_directory(model, discovery), Ok(Some(_))) {
        return projection;
    }
    let mut nodes = state_nodes(inner);
    let mut edges = state_edges(inner);
    let from_pages = discovery["kind"] == "astro-source" && crate::astro_map::is_astro_model(model);
    if from_pages {
        // The archive can also contain screens outside the model. Retire only pages
        // the previous model owned, including templates replaced by a completed build.
        let mut removed: std::collections::BTreeSet<_> =
            previous.screens.iter().map(|s| s.id.as_str()).collect();
        for screen in &model.screens {
            removed.remove(screen.id.as_str());
        }
        let kept = |id: &Value| id.as_str().is_none_or(|id| !removed.contains(id));
        nodes.retain(|node| kept(&node["id"]));
        edges.retain(|edge| kept(&edge["source"]) && kept(&edge["target"]));
    }
    (projection.nodes, projection.edges) =
        crate::nextjs::merge_projected_graph(&nodes, &edges, model);
    if from_pages {
        crate::astro_map::describe_pages(model, &mut projection.discovery);
        if let Some(member) = discovery.get("sourceWorkspaceMember") {
            projection.discovery["sourceWorkspaceMember"] = member.clone();
        }
    } else if crate::astro_map::is_astro_model(model) {
        projection.discovery = state_discovery(inner);
    }
    projection
}

/// Extracts one project again and again, reusing what the last extraction read.
pub(super) struct SourceExtractor {
    pub(super) project: PathBuf,
    pub(super) source_root: PathBuf,
    pub(super) entries: Vec<PathBuf>,
    /// How the archive found its screens. A Next project can also archive an explicit component
    /// entry; its original mapping mode keeps that screen and its invalidation signal.
    pub(super) discovery: Value,
    pub(super) cache: ParseCache,
    pub(super) watched: WatchedEntries,
    pub(super) astro_state: Option<Value>,
}

/// The files an extraction looks at again.
#[derive(Clone, Copy)]
pub(super) struct ChangedSources<'a> {
    pub(super) paths: &'a [String],
    /// Files appeared or went, or a resolution config changed, so imports may resolve differently.
    pub(super) structure_changed: bool,
}

impl SourceExtractor {
    pub(super) fn extract<'o>(
        &mut self,
        previous: &SourceModel,
        changed: ChangedSources,
        oracle: Option<&mut (dyn TypeOracleSession + 'o)>,
    ) -> Result<(SourceModel, LoadStats), String> {
        if let Some(baseline) = self.astro_state.as_ref() {
            // The first pass has not diffed the tree, so an empty list must hash sources.
            // A later pass names every path whose mtime or length changed.
            let listed = (!changed.paths.is_empty()).then_some(changed.paths);
            let hot = crate::astro_map::extract_hot(&self.project, baseline, previous, listed)?;
            self.astro_state = Some(hot.source_state);
            return Ok((
                hot.model,
                LoadStats {
                    parsed: hot.parsed,
                    reused: hot.reused,
                },
            ));
        }
        if let Some(model) = self.extract_whole(previous)? {
            let parsed = model.files.iter().map(|file| file.path.clone()).collect();
            return Ok((
                model,
                LoadStats {
                    parsed,
                    reused: Vec::new(),
                },
            ));
        }
        self.extract_changed(changed, oracle)
    }

    /// HTML, Vue and the frameworks with a route inventory, which have no incremental extraction.
    fn extract_whole(&self, previous: &SourceModel) -> Result<Option<SourceModel>, String> {
        if let Some(directory) = html_directory(previous, &self.discovery)? {
            return dui_lang_html::extract_directory_with_scope(
                &self.project,
                Path::new(directory.path),
                directory.scope,
            )
            .map(|extracted| Some(extracted.model));
        }
        if let Some(entry) = html_entry(&self.entries) {
            return dui_lang_html::extract(&self.project, entry).map(Some);
        }
        let failed = |(_, error): (u8, Value)| {
            let reason = error["reason"].as_str();
            let reason = reason.or_else(|| error["message"].as_str());
            reason.unwrap_or("source extraction failed").to_owned()
        };
        if crate::vue::is_vue_project(&self.project) {
            return crate::vue::extract_source_model(&self.project)
                .map(Some)
                .map_err(failed);
        }
        if self.discovery["kind"] != crate::route_inventory::DISCOVERY {
            return Ok(None);
        }
        let inventory =
            crate::route_inventory::extract_for_project(&self.project).map_err(failed)?;
        Ok(inventory.map(|inventory| inventory.model))
    }

    fn extract_changed<'o>(
        &mut self,
        changed: ChangedSources,
        oracle: Option<&mut (dyn TypeOracleSession + 'o)>,
    ) -> Result<(SourceModel, LoadStats), String> {
        let changed_paths = semantic_changed_paths(&self.source_root, changed.paths);
        let (mut extracted, stats, default_exports) = if let [entry] = self.entries.as_slice() {
            extract_incremental_watched_with_oracle_and_defaults(
                &self.source_root,
                entry,
                &mut self.cache,
                changed.structure_changed,
                oracle,
                &changed_paths,
                changed.structure_changed,
            )?
        } else {
            extract_entries_watched_with_oracle_and_defaults(
                &self.source_root,
                &self.entries,
                &mut self.cache,
                changed.structure_changed,
                &mut self.watched,
                changed.paths,
                oracle,
                &changed_paths,
                changed.structure_changed,
            )?
        };
        if self.discovery["sourceModel"]["kind"] != "next-app-router" {
            if !routes_come_later(&self.discovery, &self.entries) {
                crate::map_links::resolve(&self.project, &mut extracted, &[]);
            }
            return Ok((extracted, stats));
        }
        let routes = crate::nextjs::model_routes(&self.project)?;
        if routes.is_empty() {
            return Ok((extracted, stats));
        }
        crate::nextjs::attach_route_model(&self.project, extracted, &routes, &default_exports)
            .map(|model| (model, stats))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{test_support::model, watcher::watch_source_root},
        *,
    };
    use serde_json::json;

    fn extractor(project: &Path, entry: &str, discovery: &Value) -> SourceExtractor {
        SourceExtractor {
            project: project.to_owned(),
            source_root: project.to_owned(),
            entries: vec![PathBuf::from(entry)],
            discovery: discovery.clone(),
            cache: ParseCache::default(),
            watched: WatchedEntries::default(),
            astro_state: None,
        }
    }

    fn restructured(paths: &[String]) -> ChangedSources<'_> {
        ChangedSources {
            paths,
            structure_changed: true,
        }
    }

    #[test]
    fn html_directory_reload_reselects_new_files_without_widening_the_scope() {
        let dir = tempfile::tempdir().expect("fixture");
        let project = dir.path();
        std::fs::create_dir(project.join("pages")).expect("folder");
        let write = |file: &str| {
            std::fs::write(
                project.join(file),
                "<html><head><title>X</title></head><body><main>X</main></body></html>",
            )
            .expect("html")
        };
        write("pages/first.html");
        write("outside.html");
        let baseline = dui_lang_html::extract_directory(project, Path::new("pages"))
            .expect("directory")
            .model;
        let discovery = crate::html_map::project_directory(
            &baseline,
            crate::html_map::HtmlDirectory {
                path: "pages",
                scope: dui_lang_html::DirectoryScope::Recursive,
            },
        )
        .discovery;
        write("pages/next.html");
        let (updated, _) = extractor(project, "pages/first.html", &discovery)
            .extract(&baseline, restructured(&["pages/next.html".into()]), None)
            .expect("reload");
        assert_eq!(updated.screens.len(), 2);
        assert!(
            updated
                .screens
                .iter()
                .all(|s| s.location.file.starts_with("pages/"))
        );
    }

    #[test]
    fn direct_html_reload_keeps_its_scope_after_replacement_and_rejects_unknown_scope() {
        use dui_lang_html::DirectoryScope;
        let dir = tempfile::tempdir().expect("fixture");
        let project = dir.path();
        std::fs::create_dir_all(project.join("pages/children")).expect("folder");
        let write = |file: &str| {
            std::fs::write(
                project.join(file),
                "<html><head><title>Page</title></head><body>Text</body></html>",
            )
            .expect("html")
        };
        write("pages/first.html");
        let baseline = dui_lang_html::extract_directory_with_scope(
            project,
            Path::new("pages"),
            DirectoryScope::Direct,
        )
        .expect("directory")
        .model;
        let selection = crate::html_map::HtmlDirectory {
            path: "pages",
            scope: DirectoryScope::Direct,
        };
        let mut discovery = crate::html_map::project_directory(&baseline, selection).discovery;
        assert_eq!(discovery["htmlDirectoryScope"], "direct");
        let reload = |discovery: &Value| {
            extractor(project, "pages/first.html", discovery).extract(
                &baseline,
                restructured(&["pages/next.html".into()]),
                None,
            )
        };
        write("pages/children/child.html");
        write("pages/next.html");
        std::fs::remove_file(project.join("pages/first.html")).expect("delete");
        let (updated, _) = reload(&discovery).expect("reload");
        assert_eq!(updated.screens.len(), 1);
        assert_eq!(updated.screens[0].location.file, "pages/next.html");
        let selected = html_directory(&updated, &discovery)
            .expect("valid")
            .expect("directory");
        let refreshed = crate::html_map::project_directory(&updated, selected);
        assert_eq!(refreshed.discovery["htmlDirectoryScope"], "direct");
        discovery["htmlDirectoryScope"] = json!("unknown");
        assert!(reload(&discovery).is_err());
        discovery["htmlDirectoryScope"] = json!("direct");
        discovery["htmlDirectory"] = Value::Null;
        assert!(reload(&discovery).is_err());
    }

    #[test]
    fn an_explicit_entry_in_a_next_project_keeps_its_screen_after_a_save() {
        let dir = tempfile::tempdir().expect("fixture");
        let project = dir.path();
        std::fs::create_dir(project.join("app")).expect("app");
        std::fs::write(
            project.join("app/page.tsx"),
            "export default function Page(){ return <main/> }",
        )
        .expect("page");
        let mut extractor = extractor(project, "Panel.tsx", &Value::Null);
        for label in ["before", "after"] {
            std::fs::write(
                project.join("Panel.tsx"),
                format!("export default function Panel(){{return <p>{label}</p>}}"),
            )
            .expect("entry");
            let baseline = model(vec![], vec![]);
            let (model, _) = extractor
                .extract(&baseline, restructured(&["Panel.tsx".into()]), None)
                .expect("extract");
            assert_eq!(model.screens.len(), 1);
            assert_eq!(model.screens[0].id, "Panel.tsx#Panel");
        }
    }

    /// Where the link to `address` leads after each version of the sources: a screen, or nothing.
    fn leads(
        extractor: &mut SourceExtractor,
        address: &str,
        saves: &[(&str, Option<&str>)],
    ) -> Vec<Option<String>> {
        use dui_core::source_model::EdgeTarget;
        let baseline = model(vec![], vec![]);
        saves
            .iter()
            .map(|(file, text)| {
                let path = extractor.project.join(file);
                match text {
                    Some(text) => {
                        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
                        std::fs::write(path, text).expect("save");
                    }
                    None => std::fs::remove_file(path).expect("delete"),
                }
                let (model, _) = extractor
                    .extract(&baseline, restructured(&[(*file).into()]), None)
                    .expect("extract");
                dui_core::source_model::validate(&model).expect("a valid model");
                let [edge] = model.edges.as_slice() else {
                    panic!("one link: {:?}", model.edges)
                };
                match &edge.to {
                    EdgeTarget::Screen { screen } => Some(screen.clone()),
                    EdgeTarget::Route { route } => {
                        assert_eq!(route, address);
                        None
                    }
                    EdgeTarget::Opaque { expr } => panic!("{expr:?}"),
                }
            })
            .collect()
    }

    #[test]
    fn a_save_that_adds_or_removes_a_route_leads_its_links_again() {
        let dir = tempfile::tempdir().expect("fixture");
        let project = dir.path();
        std::fs::write(
            project.join("package.json"),
            r#"{"dependencies":{"react-router-dom":"8"}}"#,
        )
        .expect("package");
        let app = |routes: &str| {
            format!(
                r#"import {{ BrowserRouter, Routes, Route, Link }} from "react-router-dom";
import {{ createRoot }} from "react-dom/client";
function Home() {{ return <Link to="/orders/new?x=1">New</Link>; }}
function Order() {{ return <h1>Order</h1>; }}
function NewOrder() {{ return <h1>New</h1>; }}
function App() {{ return <BrowserRouter><Routes><Route path="/" element={{<Home />}} />{routes}</Routes></BrowserRouter>; }}
createRoot(document.getElementById("root")!).render(<App />);
"#
            )
        };
        let order = r#"<Route path="/orders/:id" element={<Order />} />"#;
        let new = r#"<Route path="/orders/new" element={<NewOrder />} />"#;
        let (none, one, both) = (app(""), app(order), app(&format!("{order}{new}")));
        let saves = [&none, &one, &both, &one, &none].map(|text| ("main.tsx", Some(text.as_str())));
        let mut extractor = extractor(project, "main.tsx", &Value::Null);
        assert_eq!(
            leads(&mut extractor, "/orders/new?x=1", &saves),
            [
                None,
                Some("route:/orders/:id"),
                Some("route:/orders/new"),
                Some("route:/orders/:id"),
                None
            ]
            .map(|screen| screen.map(str::to_owned))
        );
    }

    #[test]
    fn a_page_file_that_comes_or_goes_leads_its_links_again() {
        let dir = tempfile::tempdir().expect("fixture");
        let project = dir.path();
        let home = r#"import Link from "next/link";
export default function Home() { return <Link href="/orders/new/">New</Link>; }"#;
        let page = "export default function Page() { return <main />; }";
        std::fs::create_dir_all(project.join("app/orders/[id]")).expect("folder");
        std::fs::write(project.join("app/orders/[id]/page.tsx"), page).expect("page");
        let discovery = json!({"sourceModel": {"kind": "next-app-router"}});
        let mut extractor = extractor(project, "app/page.tsx", &discovery);
        extractor.entries.push("app/orders/[id]/page.tsx".into());
        let saves = [
            ("app/page.tsx", Some(home)),
            // This session does not draw the new page, but Next.js already serves it.
            ("app/orders/new/page.tsx", Some(page)),
            ("app/orders/new/page.tsx", None),
        ];
        assert_eq!(
            leads(&mut extractor, "/orders/new/", &saves),
            [Some("route:/orders/:id"), None, Some("route:/orders/:id")]
                .map(|screen| screen.map(str::to_owned))
        );
    }

    #[test]
    fn workspace_member_entries_extract_from_the_declared_source_root() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        let project = root.join("apps/web");
        std::fs::create_dir_all(project.join("src")).expect("src");
        std::fs::write(
            root.join("pnpm-workspace.yaml"),
            "packages:
  - 'apps/*'
",
        )
        .expect("workspace");
        std::fs::write(project.join("package.json"), r#"{"name":"web"}"#).expect("manifest");
        std::fs::write(
            project.join("src/main.tsx"),
            "export default function App(){ return <main/> }",
        )
        .expect("entry");
        let source_root = watch_source_root(&project);
        assert_eq!(source_root, root.canonicalize().expect("root"));
        let mut extractor = SourceExtractor {
            cache: ParseCache::for_source_root(&source_root, &project),
            source_root,
            ..extractor(&project, "apps/web/src/main.tsx", &Value::Null)
        };
        let baseline = model(vec![], vec![]);
        let (extracted, _) = extractor
            .extract(&baseline, restructured(&[]), None)
            .expect("workspace extraction");
        assert!(
            extracted
                .files
                .iter()
                .any(|file| file.path == "apps/web/src/main.tsx")
        );
    }
}

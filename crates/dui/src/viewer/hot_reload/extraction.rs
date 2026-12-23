//! Extracts the current source model and its map the way the archive was made.

use super::{
    state::{Inner, state_discovery, state_edges, state_nodes},
    type_overlay::semantic_changed_paths,
};
use crate::tsx_map;
use dui_core::source_model::SourceModel;
use dui_lang_typescript::{
    ParseCache, extract_entries_watched_with_oracle_and_defaults,
    extract_incremental_watched_with_oracle_and_defaults,
};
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

pub(super) fn projected_state(
    inner: &Inner,
    model: &SourceModel,
    entries: &[PathBuf],
    discovery: &Value,
) -> tsx_map::SourceProjection {
    if let Ok(Some(directory)) = html_directory(model, discovery) {
        return crate::html_map::project_directory(model, directory);
    }
    if html_entry(entries).is_some() && model.extractor.name != "dui-astro-static" {
        return crate::html_map::project_model(model);
    }
    let mut projection = tsx_map::project_model(model);
    (projection.nodes, projection.edges) =
        crate::nextjs::merge_projected_graph(&state_nodes(inner), &state_edges(inner), model);
    if model.extractor.name == "dui-astro-static" {
        projection.discovery = state_discovery(inner);
    }
    projection
}

#[allow(clippy::too_many_arguments)]
pub(super) fn extract_current<'a>(
    project: &Path,
    source_root: &Path,
    entries: &[PathBuf],
    cache: &mut ParseCache,
    previous: &mut dui_lang_typescript::WatchedEntries,
    changed: &[String],
    dependency_structure_changed: bool,
    discovery: &Value,
    astro_state: &mut Option<Value>,
    previous_model: &SourceModel,
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
) -> Result<(SourceModel, dui_lang_typescript::LoadStats), String> {
    if let Some(baseline) = astro_state.as_ref() {
        // The first pass has not diffed the tree, so an empty list must hash sources.
        // A later pass names every path whose mtime or length changed.
        let listed = (!changed.is_empty()).then_some(changed);
        let hot = crate::astro_map::extract_hot(project, baseline, previous_model, listed)?;
        *astro_state = Some(hot.source_state);
        return Ok((
            hot.model,
            dui_lang_typescript::LoadStats {
                parsed: hot.parsed,
                reused: hot.reused,
            },
        ));
    }
    let model = if let Some(directory) = html_directory(previous_model, discovery)? {
        Some(
            dui_lang_html::extract_directory_with_scope(
                project,
                Path::new(directory.path),
                directory.scope,
            )?
            .model,
        )
    } else if let Some(entry) = html_entry(entries) {
        Some(dui_lang_html::extract(project, entry)?)
    } else if crate::vue::is_vue_project(project) {
        Some(
            crate::vue::extract_source_model(project).map_err(|(_, error)| {
                error["reason"]
                    .as_str()
                    .or_else(|| error["message"].as_str())
                    .unwrap_or("Vue source extraction failed")
                    .to_owned()
            })?,
        )
    } else {
        None
    };
    if let Some(model) = model {
        let parsed = model.files.iter().map(|file| file.path.clone()).collect();
        return Ok((
            model,
            dui_lang_typescript::LoadStats {
                parsed,
                reused: Vec::new(),
            },
        ));
    }
    let changed_paths = semantic_changed_paths(source_root, changed);
    let (extracted, stats, default_exports) = if let [entry] = entries {
        extract_incremental_watched_with_oracle_and_defaults(
            source_root,
            entry,
            cache,
            dependency_structure_changed,
            oracle,
            &changed_paths,
            dependency_structure_changed,
        )?
    } else {
        extract_entries_watched_with_oracle_and_defaults(
            source_root,
            entries,
            cache,
            dependency_structure_changed,
            previous,
            changed,
            oracle,
            &changed_paths,
            dependency_structure_changed,
        )?
    };
    if discovery["sourceModel"]["kind"] != "next-app-router" {
        return Ok((extracted, stats));
    }
    let routes = crate::nextjs::model_routes(project)?;
    if routes.is_empty() {
        Ok((extracted, stats))
    } else {
        crate::nextjs::attach_route_model(project, extracted, &routes, &default_exports)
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
        let (updated, _) = extract_current(
            project,
            project,
            &[PathBuf::from("pages/first.html")],
            &mut ParseCache::default(),
            &mut dui_lang_typescript::WatchedEntries::default(),
            &["pages/next.html".into()],
            true,
            &discovery,
            &mut None,
            &baseline,
            None,
        )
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
            extract_current(
                project,
                project,
                &[PathBuf::from("pages/first.html")],
                &mut ParseCache::default(),
                &mut dui_lang_typescript::WatchedEntries::default(),
                &["pages/next.html".into()],
                true,
                discovery,
                &mut None,
                &baseline,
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
        let entry = PathBuf::from("Panel.tsx");
        let mut cache = ParseCache::default();
        let mut roots = dui_lang_typescript::WatchedEntries::default();
        for label in ["before", "after"] {
            std::fs::write(
                project.join(&entry),
                format!("export default function Panel(){{return <p>{label}</p>}}"),
            )
            .expect("entry");
            let baseline = model(vec![], vec![]);
            let (model, _) = extract_current(
                project,
                project,
                std::slice::from_ref(&entry),
                &mut cache,
                &mut roots,
                &[String::from("Panel.tsx")],
                true,
                &Value::Null,
                &mut None,
                &baseline,
                None,
            )
            .expect("extract");
            assert_eq!(model.screens.len(), 1);
            assert_eq!(model.screens[0].id, "Panel.tsx#Panel");
        }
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
        let entry = PathBuf::from("apps/web/src/main.tsx");
        let mut cache = ParseCache::for_source_root(&source_root, &project);
        let mut roots = dui_lang_typescript::WatchedEntries::default();
        let baseline = model(vec![], vec![]);
        let (extracted, _) = extract_current(
            &project,
            &source_root,
            std::slice::from_ref(&entry),
            &mut cache,
            &mut roots,
            &[],
            true,
            &Value::Null,
            &mut None,
            &baseline,
            None,
        )
        .expect("workspace extraction");
        assert!(
            extracted
                .files
                .iter()
                .any(|file| file.path == "apps/web/src/main.tsx")
        );
    }
}

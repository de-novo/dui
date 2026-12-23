//! Differences between two models or two maps, as the patches the viewer applies.

use dui_core::source_model::{Node, SourceModel};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn json_key(value: &Value, field: &str) -> String {
    value[field].as_str().unwrap_or_default().to_owned()
}

pub(super) fn keyed(values: &[Value], field: &str) -> BTreeMap<String, Value> {
    values
        .iter()
        .map(|value| (json_key(value, field), value.clone()))
        .collect()
}

fn diff_keyed(old: &[Value], new: &[Value], field: &str) -> Value {
    let old = keyed(old, field);
    let new = keyed(new, field);
    let mut upsert = Vec::new();
    let mut remove = Vec::new();
    for (key, value) in &new {
        if old.get(key) != Some(value) {
            upsert.push(value.clone());
        }
    }
    for key in old.keys() {
        if !new.contains_key(key) {
            remove.push(key.clone());
        }
    }
    json!({"upsert":upsert,"remove":remove})
}

fn edge_key(value: &Value) -> String {
    value["modelEdge"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "{}->{}",
                value["source"].as_str().unwrap_or_default(),
                value["target"].as_str().unwrap_or_default()
            )
        })
}

pub(super) fn diff_graph(
    old_nodes: &[Value],
    old_edges: &[Value],
    old_discovery: &Value,
    new_nodes: &[Value],
    new_edges: &[Value],
    new_discovery: &Value,
) -> Value {
    let nodes = diff_keyed(old_nodes, new_nodes, "id");
    let old_edges: BTreeMap<String, Value> = old_edges
        .iter()
        .map(|edge| (edge_key(edge), edge.clone()))
        .collect();
    let new_edges: BTreeMap<String, Value> = new_edges
        .iter()
        .map(|edge| (edge_key(edge), edge.clone()))
        .collect();
    let mut upsert = Vec::new();
    let mut remove = Vec::new();
    for (key, value) in &new_edges {
        if old_edges.get(key) != Some(value) {
            let mut value = value.clone();
            value["key"] = json!(key);
            upsert.push(value);
        }
    }
    for key in old_edges.keys() {
        if !new_edges.contains_key(key) {
            remove.push(key.clone());
        }
    }
    let mut patch = json!({"screens":nodes,"links":{"upsert":upsert,"remove":remove}});
    if old_discovery != new_discovery {
        patch["screenDiscovery"] = new_discovery.clone();
    }
    patch
}

fn diff_entities<T: serde::Serialize + PartialEq>(
    old: &[T],
    new: &[T],
    key: impl Fn(&T) -> &str,
) -> Value {
    let old: BTreeMap<String, &T> = old
        .iter()
        .map(|item| (key(item).to_owned(), item))
        .collect();
    let new: BTreeMap<String, &T> = new
        .iter()
        .map(|item| (key(item).to_owned(), item))
        .collect();
    let mut upsert = Vec::new();
    let mut remove = Vec::new();
    for (id, value) in &new {
        if old.get(id).copied() != Some(*value)
            && let Ok(value) = serde_json::to_value(*value)
        {
            upsert.push(value);
        }
    }
    for id in old.keys() {
        if !new.contains_key(id) {
            remove.push(id.clone());
        }
    }
    json!({"upsert":upsert,"remove":remove})
}

fn diff_entities_except<T: serde::Serialize + PartialEq>(
    old: &[T],
    new: &[T],
    key: impl Fn(&T) -> &str,
    assume_unchanged: &BTreeSet<String>,
) -> Value {
    let old: BTreeMap<String, &T> = old
        .iter()
        .map(|item| (key(item).to_owned(), item))
        .collect();
    let new: BTreeMap<String, &T> = new
        .iter()
        .map(|item| (key(item).to_owned(), item))
        .collect();
    let mut upsert = Vec::new();
    let mut remove = Vec::new();
    for (id, value) in &new {
        let unchanged = assume_unchanged.contains(id) && old.contains_key(id);
        if !unchanged
            && old.get(id).copied() != Some(*value)
            && let Ok(value) = serde_json::to_value(*value)
        {
            upsert.push(value);
        }
    }
    for id in old.keys() {
        if !new.contains_key(id) {
            remove.push(id.clone());
        }
    }
    json!({"upsert":upsert,"remove":remove})
}

fn dependency_graph(model: &SourceModel) -> BTreeMap<String, Vec<String>> {
    model
        .files
        .iter()
        .map(|file| (file.path.clone(), file.imports.clone()))
        .collect()
}

fn reverse_closure(
    old: &BTreeMap<String, Vec<String>>,
    new: &BTreeMap<String, Vec<String>>,
    changed: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut dependents: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for graph in [old, new] {
        for (file, imports) in graph {
            for import in imports {
                dependents
                    .entry(import.clone())
                    .or_default()
                    .insert(file.clone());
            }
        }
    }
    let mut affected = BTreeSet::new();
    let mut pending: Vec<String> = changed.iter().cloned().collect();
    while let Some(file) = pending.pop() {
        if !affected.insert(file.clone()) {
            continue;
        }
        if let Some(next) = dependents.get(&file) {
            pending.extend(next.iter().cloned());
        }
    }
    affected
}

fn collect_component(model: &SourceModel, start: &str, seen: &mut BTreeSet<String>) {
    if !seen.insert(start.to_owned()) {
        return;
    }
    let Some(component) = model.component(start) else {
        return;
    };
    let mut stack = vec![&component.root];
    while let Some(node) = stack.pop() {
        if let Node::Instance(instance) = node {
            collect_component(model, &instance.component, seen);
        }
        stack.extend(node.children());
    }
}

fn affected_metadata(
    old: &SourceModel,
    new: &SourceModel,
    scan_changed: &[String],
) -> (BTreeSet<String>, Vec<String>, Vec<String>, Vec<String>) {
    let old_graph = dependency_graph(old);
    let new_graph = dependency_graph(new);
    let mut changed: BTreeSet<String> = scan_changed.iter().cloned().collect();
    let old_files: BTreeMap<_, _> = old.files.iter().map(|f| (&f.path, f)).collect();
    let new_files: BTreeMap<_, _> = new.files.iter().map(|f| (&f.path, f)).collect();
    for (path, file) in &new_files {
        if old_files.get(path) != Some(file) {
            changed.insert((*path).clone());
        }
    }
    for path in old_files.keys() {
        if !new_files.contains_key(path) {
            changed.insert((*path).clone());
        }
    }
    let style_global = changed.iter().any(|path| path.ends_with(".css"));
    let mut affected_files = reverse_closure(&old_graph, &new_graph, &changed);
    if style_global {
        // Theme extraction and the ordinary stylesheet cascade are global in schema v1.
        // Any CSS edit therefore invalidates every card rather than hiding a stale style.
        affected_files.extend(new.files.iter().map(|file| file.path.clone()));
    }
    let mut affected_components: BTreeSet<String> = new
        .components
        .iter()
        .filter(|component| affected_files.contains(&component.location.file))
        .map(|component| component.id.clone())
        .collect();
    if style_global {
        affected_components.extend(new.components.iter().map(|component| component.id.clone()));
    }
    let mut affected_screens = BTreeSet::new();
    for screen in &new.screens {
        let mut components = BTreeSet::new();
        collect_component(new, &screen.component, &mut components);
        if components.iter().any(|id| affected_components.contains(id)) {
            affected_screens.insert(screen.id.clone());
        }
    }
    (
        changed,
        affected_files.into_iter().collect(),
        affected_components.into_iter().collect(),
        affected_screens.into_iter().collect(),
    )
}

pub(super) fn diff_model(
    old: &SourceModel,
    new: &SourceModel,
    base_revision: u64,
    scan_changed: &[String],
    parsed_files: &[String],
) -> (Value, bool) {
    let (changed_files, affected_files, affected_components, affected_screens) =
        affected_metadata(old, new, scan_changed);
    let files = diff_entities(&old.files, &new.files, |file| &file.path);
    let screens = diff_entities(&old.screens, &new.screens, |screen| &screen.id);
    let unchanged_components = new
        .components
        .iter()
        .filter(|component| !affected_components.contains(&component.id))
        .map(|component| component.id.clone())
        .collect();
    let components = diff_entities_except(
        &old.components,
        &new.components,
        |component| &component.id,
        &unchanged_components,
    );
    let item_schemas = diff_entities(&old.item_schemas, &new.item_schemas, |schema| &schema.id);
    let tokens = diff_entities(&old.tokens, &new.tokens, |token| &token.id);
    let edges = diff_entities(&old.edges, &new.edges, |edge| &edge.id);
    let mut patch = json!({
        "baseRevision":base_revision,
        "files":files,
        "screens":screens,
        "components":components,
        "itemSchemas":item_schemas,
        "tokens":tokens,
        "edges":edges,
        "changedFiles":changed_files,
        "parsedFiles":parsed_files,
        "affectedFiles":affected_files,
        "affectedComponents":affected_components,
        "affectedScreens":affected_screens,
    });
    if old.diagnostics != new.diagnostics {
        patch["diagnostics"] = json!(new.diagnostics);
    }
    let changed = [
        "files",
        "screens",
        "components",
        "itemSchemas",
        "tokens",
        "edges",
    ]
    .iter()
    .any(|name| {
        !patch[name]["upsert"].as_array().is_none_or(Vec::is_empty)
            || !patch[name]["remove"].as_array().is_none_or(Vec::is_empty)
    }) || patch.get("diagnostics").is_some();
    (patch, changed)
}

pub(super) fn patch_has_changes(patch: &Value) -> bool {
    patch["screens"]["upsert"]
        .as_array()
        .is_some_and(|v| !v.is_empty())
        || patch["screens"]["remove"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
        || patch["links"]["upsert"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
        || patch["links"]["remove"]
            .as_array()
            .is_some_and(|v| !v.is_empty())
        || patch.get("screenDiscovery").is_some()
}

#[cfg(test)]
mod tests {
    use super::{
        super::test_support::{component, location, model, source_file},
        *,
    };
    use dui_core::source_model::Placeholder;

    fn upsert_ids(patch: &Value, entity: &str) -> BTreeSet<String> {
        patch[entity]["upsert"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|value| value["id"].as_str().map(str::to_owned))
            .collect()
    }

    #[test]
    fn identical_models_produce_an_empty_patch() {
        let model = model(
            vec![source_file("src/a.tsx", "same", &[])],
            vec![component("src/a.tsx#A", "src/a.tsx", "same")],
        );
        let (patch, changed) = diff_model(&model, &model, 0, &[], &[]);
        assert!(!changed);
        for entity in [
            "files",
            "screens",
            "components",
            "itemSchemas",
            "tokens",
            "edges",
        ] {
            assert_eq!(patch[entity]["upsert"], json!([]), "{entity} upsert");
            assert_eq!(patch[entity]["remove"], json!([]), "{entity} remove");
        }
    }

    #[test]
    fn dependency_edits_mark_dependents_without_marking_unrelated_files() {
        let old = model(
            vec![
                source_file("src/app.tsx", "app", &["src/child.tsx"]),
                source_file("src/child.tsx", "child-before", &[]),
                source_file("src/other.tsx", "other", &[]),
            ],
            vec![
                component("src/app.tsx#App", "src/app.tsx", "before app"),
                component("src/child.tsx#Child", "src/child.tsx", "before child"),
                component("src/other.tsx#Other", "src/other.tsx", "same other"),
            ],
        );
        let mut new = old.clone();
        new.files[1].sha256 = "child-after".into();
        new.components[0].root = Node::Placeholder(Placeholder {
            id: "src/app.tsx#App@0".into(),
            reason: "after app".into(),
            subject: None,
            location: location("src/app.tsx"),
        });
        new.components[1].root = Node::Placeholder(Placeholder {
            id: "src/child.tsx#Child@0".into(),
            reason: "after child".into(),
            subject: None,
            location: location("src/child.tsx"),
        });
        let (patch, changed) = diff_model(&old, &new, 0, &["src/child.tsx".into()], &[]);
        assert!(changed);
        assert_eq!(
            patch["affectedFiles"],
            json!(["src/app.tsx", "src/child.tsx"])
        );
        assert_eq!(
            patch["affectedComponents"],
            json!(["src/app.tsx#App", "src/child.tsx#Child"])
        );
        assert_eq!(
            upsert_ids(&patch, "components"),
            BTreeSet::from([
                "src/app.tsx#App".to_owned(),
                "src/child.tsx#Child".to_owned()
            ])
        );
    }
}

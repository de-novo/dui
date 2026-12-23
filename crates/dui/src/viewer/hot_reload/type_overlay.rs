//! Keeps the compiler's type answers current while sources change.

use crate::tsx_map;
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

fn normalized_scan_path(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches("./").to_owned()
}

fn semantic_query_file(project: &Path, query: &Value) -> String {
    let file = query
        .get("file")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let path = Path::new(file);
    path.strip_prefix(project)
        .ok()
        .and_then(Path::to_str)
        .unwrap_or(file)
        .replace('\\', "/")
}

fn semantic_affected_files(model: &SourceModel, changed: &[String]) -> BTreeSet<String> {
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in &model.files {
        for import in &file.imports {
            dependents
                .entry(normalized_scan_path(import))
                .or_default()
                .push(file.path.clone());
        }
    }
    let mut affected = changed
        .iter()
        .map(|path| normalized_scan_path(path))
        .collect::<BTreeSet<_>>();
    let mut pending = affected.iter().cloned().collect::<Vec<_>>();
    while let Some(path) = pending.pop() {
        for dependent in dependents.get(&path).cloned().unwrap_or_default() {
            if affected.insert(dependent.clone()) {
                pending.push(dependent);
            }
        }
    }
    affected
}

pub(super) fn semantic_changed_paths(source_root: &Path, changed: &[String]) -> Vec<PathBuf> {
    changed.iter().map(|path| source_root.join(path)).collect()
}

pub(super) fn apply_hot_semantic_overlay(
    source_root: &Path,
    mut model: SourceModel,
    service: &mut Option<Box<dyn dui_ports::TypeOracleSession>>,
    rows: &mut BTreeMap<String, Value>,
    changed: &[String],
    invalidate_all: bool,
) -> SourceModel {
    if service.is_none() {
        rows.clear();
        return model;
    }
    let queries = tsx_map::semantic_queries(&model, source_root);
    let valid = queries
        .iter()
        .filter_map(|query| query.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect::<BTreeSet<_>>();
    rows.retain(|id, _| valid.contains(id));
    if queries.is_empty() {
        return model;
    }
    let selected = if invalidate_all || rows.is_empty() {
        queries.clone()
    } else {
        let affected = semantic_affected_files(&model, changed);
        queries
            .iter()
            .filter(|query| affected.contains(&semantic_query_file(source_root, query)))
            .cloned()
            .collect::<Vec<_>>()
    };
    if !selected.is_empty() {
        let changed_paths = semantic_changed_paths(source_root, changed);
        let oracle = match service.as_mut() {
            Some(service) => {
                tsx_map::query_semantic_service(service, &selected, &changed_paths, invalidate_all)
            }
            None => Ok(None),
        };
        match oracle {
            Ok(Some(oracle)) => {
                if let Some(input_types) = oracle.get("inputTypes").and_then(Value::as_array) {
                    for row in input_types {
                        if let Some(id) = row.get("id").and_then(Value::as_str) {
                            rows.insert(id.to_owned(), row.clone());
                        }
                    }
                }
            }
            Ok(None) => {
                rows.clear();
                let _ = service.take();
                return model;
            }
            Err(reason) => {
                model.diagnostics.push(dui_core::source_model::Diagnostic {
                    code: "compiler-overlay-unavailable".into(),
                    message: if reason.trim().is_empty() {
                        "compiler semantic overlay failed".into()
                    } else {
                        reason
                    },
                    location: None,
                });
                rows.clear();
                let _ = service.take();
                return model;
            }
        }
    }
    let oracle = json!({
        "status":"ok",
        "inputTypes":rows.values().cloned().collect::<Vec<_>>(),
    });
    dui_lang_typescript::semantic_overlay::apply_semantic_overlay(&mut model, &oracle);
    model
}

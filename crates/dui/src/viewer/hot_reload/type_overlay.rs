//! Keeps the compiler's type answers current while sources change.

use super::extraction::ChangedSources;
use crate::tsx_map;
use dui_core::source_model::{Diagnostic, SourceModel};
use dui_ports::TypeOracleSession;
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

/// The type service of the project's own compiler and the rows it has answered so far.
/// Once the service fails it stays off, and screens keep their syntax-only types.
pub(super) struct TypeOverlay {
    service: Option<Box<dyn TypeOracleSession>>,
    rows: BTreeMap<String, Value>,
}

impl TypeOverlay {
    pub(super) fn start(project: &Path) -> Self {
        Self {
            service: tsx_map::start_semantic_service(project),
            rows: BTreeMap::new(),
        }
    }

    pub(super) fn oracle(&mut self) -> Option<&mut (dyn TypeOracleSession + 'static)> {
        self.service.as_deref_mut()
    }

    /// Tells the service about changed files before anything asks it a question.
    pub(super) fn warm(&mut self, source_root: &Path, changed: ChangedSources) {
        let paths = semantic_changed_paths(source_root, changed.paths);
        if let Some(service) = self.service.as_mut()
            && service
                .warm_types(&paths, changed.structure_changed)
                .is_err()
        {
            self.stop();
        }
    }

    fn stop(&mut self) {
        self.rows.clear();
        self.service = None;
    }

    pub(super) fn apply(
        &mut self,
        source_root: &Path,
        mut model: SourceModel,
        changed: ChangedSources,
    ) -> SourceModel {
        let Some(service) = self.service.as_mut() else {
            self.rows.clear();
            return model;
        };
        let queries = tsx_map::semantic_queries(&model, source_root);
        let valid = queries
            .iter()
            .filter_map(|query| query.get("id").and_then(Value::as_str))
            .collect::<BTreeSet<_>>();
        self.rows.retain(|id, _| valid.contains(id.as_str()));
        if queries.is_empty() {
            return model;
        }
        let selected = if changed.structure_changed || self.rows.is_empty() {
            queries
        } else {
            let affected = semantic_affected_files(&model, changed.paths);
            queries
                .into_iter()
                .filter(|query| affected.contains(&semantic_query_file(source_root, query)))
                .collect()
        };
        if !selected.is_empty() {
            let paths = semantic_changed_paths(source_root, changed.paths);
            match tsx_map::query_semantic_service(
                service,
                &selected,
                &paths,
                changed.structure_changed,
            ) {
                Ok(Some(answer)) => self.keep_rows(&answer),
                Ok(None) => {
                    self.stop();
                    return model;
                }
                Err(reason) => {
                    model.diagnostics.push(overlay_unavailable(reason));
                    self.stop();
                    return model;
                }
            }
        }
        let oracle = json!({
            "status":"ok",
            "inputTypes":self.rows.values().cloned().collect::<Vec<_>>(),
        });
        dui_lang_typescript::semantic_overlay::apply_semantic_overlay(&mut model, &oracle);
        model
    }

    fn keep_rows(&mut self, answer: &Value) {
        for row in answer["inputTypes"].as_array().into_iter().flatten() {
            if let Some(id) = row["id"].as_str() {
                self.rows.insert(id.to_owned(), row.clone());
            }
        }
    }
}

fn overlay_unavailable(reason: String) -> Diagnostic {
    Diagnostic {
        code: "compiler-overlay-unavailable".into(),
        message: if reason.trim().is_empty() {
            "compiler semantic overlay failed".into()
        } else {
            reason
        },
        location: None,
    }
}

//! Link a source-observed archive selection to a local JSON manifest.
//!
//! The pass does not execute the component. It reads a relative import or a fetch whose URL
//! folds to one project file, records that file as an ordinary source input (path and sha256),
//! and embeds the default index or key in the modeled expression. A `URLSearchParams` read stays
//! a separate query slot. A missing key is not replaced with another row. The card renders the
//! modeled value and does not fetch the manifest. Unreferenced JSON is not recorded.
//!
//! `selections` and `selection_links` follow a selection from the source to the props it reaches,
//! `fetch_effects` and `document_calls` do the same for state and external slots, and
//! `resource_links` for scripts that may fail to load. They read URLs through `json_fetch`,
//! `url_folding` and `static_calls`; `manifests`, `html_meta` and `syntax_queries` depend on none of
//! them.

mod document_calls;
mod fetch_effects;
mod html_meta;
mod json_fetch;
mod manifests;
mod meta_reads;
mod resource_effects;
mod resource_links;
mod resource_promises;
mod row_values;
mod selection_links;
mod selections;
mod settlements;
mod static_calls;
mod syntax_queries;
mod url_folding;

use super::symbols::Files;
use document_calls::link_static_document_calls;
use dui_core::source_model as m;
use fetch_effects::link_static_json_effects;
pub(crate) use html_meta::{MetaRead, html_meta};
use manifests::{Manifest, record_source_file, remember};
use resource_links::link_resource_effects;
use row_values::{SelectedRows, SelectionEnv};
use selection_links::{link_direct_props, link_props};
use selections::{
    DefaultRow, Selection, binding_loc, manifest_for, program_bindings, selection_for,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub(super) fn apply(project: &Path, files: &Files, model: &mut m::SourceModel) {
    let html = fs::read_to_string(project.join("index.html")).unwrap_or_default();
    let mut manifests: Vec<Manifest> = Vec::new();
    let mut manifest_ids: BTreeMap<String, usize> = BTreeMap::new();
    for file in files.values() {
        let bindings = program_bindings(file);
        let mut selected: BTreeMap<String, Selection> = BTreeMap::new();
        let mut collections: BTreeMap<String, usize> = BTreeMap::new();
        for (name, binding) in &bindings {
            if let Some(manifest) = manifest_for(project, files, binding.file, binding.value, &html)
                && let Some(id) = remember(&mut manifests, &mut manifest_ids, manifest)
            {
                collections.insert(name.clone(), id);
            }
            if let Some(selection) = selection_for(binding.file, binding.value, &bindings) {
                selected.insert(name.clone(), selection);
            }
        }
        let mut linked_ids = BTreeSet::new();
        for (name, selection) in &selected {
            let Some(id) = collections.get(&selection.collection).copied() else {
                model.diagnostics.push(m::Diagnostic {
                    code: "static-manifest-unresolved".into(),
                    message: format!(
                        "source selects {:?} from {} but no local manifest file is referenced; query {:?} stays separate",
                        name, selection.collection, selection.query
                    ),
                    location: Some(binding_loc(file, name, &bindings)),
                });
                continue;
            };
            let Value::Array(rows) = &manifests[id].value else {
                continue;
            };
            let default_row = match &selection.default {
                DefaultRow::IndexZero => rows.first(),
                DefaultRow::Key(key) => rows
                    .iter()
                    .find(|row| row.get(&selection.key_field).and_then(Value::as_str) == Some(key)),
            };
            if default_row.is_none() {
                model.diagnostics.push(m::Diagnostic {
                    code: "static-manifest-missing".into(),
                    message: format!(
                        "static manifest {} has no row for the source-observed default; query {:?} stays separate and does not fall back",
                        manifests[id].path, selection.query
                    ),
                    location: Some(binding_loc(file, name, &bindings)),
                });
            }
            if link_props(
                SelectionEnv {
                    project,
                    file,
                    files,
                    html: &html,
                    bindings: &bindings,
                },
                model,
                SelectedRows {
                    binding_name: name,
                    selection,
                    rows,
                    default_row,
                    manifest: &manifests[id],
                },
            ) {
                linked_ids.insert(id);
            }
        }
        for (name, id) in &collections {
            if link_direct_props(model, file, name, &manifests[*id]) {
                linked_ids.insert(*id);
            }
        }
        for id in linked_ids {
            record_source_file(model, &file.path, &manifests[id]);
        }
    }
    link_static_document_calls(files, model, &html);
    link_static_json_effects(project, files, model, &html);
    link_resource_effects(project, files, model);
    model.files.sort_by(|a, b| a.path.cmp(&b.path));
}

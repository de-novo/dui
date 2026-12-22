//! Explicit runtime inputs for source-model cards.
//!
//! These values are reviewer-supplied fixtures, not source facts: the frozen model stays unchanged and
//! the archive stores the inputs beside it for the viewer to pass through its renderer boundary.

mod archive;
mod assets;
mod authenticated_state;
mod compiler_answers;
mod config;
mod default_state;
mod mock_states;
mod mockable_slots;
mod problem;
mod reachability;
mod references;
mod shape_values;
mod state_selection;
mod type_queries;

use crate::failure;
pub(crate) use archive::{ARCHIVE_FILE, hydrate_archive_assets, store_archive};
use assets::{attach_static_assets, input_file, rewrite_declared_file_assets};
use authenticated_state::add_authenticated_session_state;
pub(crate) use compiler_answers::compiler_state_domains;
use config::normalized;
use default_state::{generated_default_state, with_generated_default};
use dui_core::source_model::SourceModel;
use mock_states::add_mock_states;
use problem::invalid;
use references::validate_references;
use serde_json::Value;
pub(crate) use shape_values::canonical_representative_value;
pub(crate) use state_selection::{
    deterministic_state_names_for_route, executable_state_material, selected_values,
};
use std::{collections::BTreeSet, fs, path::Path};
pub(crate) use type_queries::semantic_type_queries;

pub(crate) fn configured(
    project: &Path,
    model: &SourceModel,
) -> Result<Option<Value>, (u8, Value)> {
    configured_with_root(project, project, model)
}

/// Member-local fixture files may still use the app-relative identifiers from older maps.
pub(crate) fn configured_with_root(
    project: &Path,
    source_root: &Path,
    model: &SourceModel,
) -> Result<Option<Value>, (u8, Value)> {
    configured_with_root_and_oracle(project, source_root, model, None)
}

pub(crate) fn configured_with_root_and_oracle(
    project: &Path,
    source_root: &Path,
    model: &SourceModel,
    oracle: Option<&Value>,
) -> Result<Option<Value>, (u8, Value)> {
    let generated = generated_default_state(project, model);
    let manifest_path = project.join("dui.json");
    let Ok(manifest_bytes) = fs::read(&manifest_path) else {
        let mut merged = with_generated_default(None, generated);
        if let Some(inputs) = merged.as_mut() {
            add_mock_states(inputs, model, oracle);
            add_authenticated_session_state(inputs, source_root, model);
            attach_static_assets(source_root, model, inputs)?;
            validate_references(model, inputs)?;
        }
        return Ok(merged);
    };
    let manifest: Value = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| failure(2, &format!("invalid dui.json: {e}")))?;
    let Some(configured) = manifest.get("sourceInputs") else {
        let mut merged = with_generated_default(None, generated);
        if let Some(inputs) = merged.as_mut() {
            add_mock_states(inputs, model, oracle);
            add_authenticated_session_state(inputs, source_root, model);
            attach_static_assets(source_root, model, inputs)?;
            validate_references(model, inputs)?;
        }
        return Ok(merged);
    };
    let raw = if let Some(file) = configured.as_str() {
        let path = input_file(project, file)?;
        serde_json::from_slice(&fs::read(&path).map_err(|e| failure(2, &e.to_string()))?)
            .map_err(|e| invalid(format!("{}: {e}", path.display())))?
    } else {
        configured.clone()
    };
    let mut normalized = normalized(&raw)?;
    rewrite_declared_file_assets(project, &mut normalized)?;
    if project != source_root
        && let Ok(member) = project.strip_prefix(source_root)
    {
        let ids: BTreeSet<&str> = model
            .components
            .iter()
            .flat_map(|c| c.slots.iter().map(|s| s.id.as_str()))
            .collect();
        for state in normalized["states"]
            .as_object_mut()
            .into_iter()
            .flat_map(|states| states.values_mut())
        {
            if let Some(slots) = state.get_mut("slots").and_then(Value::as_object_mut) {
                for old in slots
                    .keys()
                    .filter(|id| !ids.contains(id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>()
                {
                    let new = format!("{}/{}", member.display(), old);
                    if ids.contains(new.as_str()) {
                        if slots.contains_key(&new) {
                            return Err(invalid(format!("duplicate slot after qualifying {old}")));
                        }
                        if let Some(value) = slots.remove(&old) {
                            slots.insert(new, value);
                        }
                    }
                }
            }
        }
    }
    validate_references(model, &normalized)?;
    let mut merged = with_generated_default(Some(normalized), generated);
    if let Some(inputs) = merged.as_mut() {
        add_mock_states(inputs, model, oracle);
        add_authenticated_session_state(inputs, source_root, model);
        attach_static_assets(source_root, model, inputs)?;
        validate_references(model, inputs)?;
    }
    Ok(merged)
}

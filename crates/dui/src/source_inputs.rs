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
mod empty_answers;
mod mock_states;
mod mockable_slots;
mod problem;
mod reachability;
mod references;
mod request_states;
mod shape_values;
mod state_selection;
mod type_queries;
mod variant_budget;
mod written_answers;

use crate::failure;
pub(crate) use archive::{ARCHIVE_FILE, hydrate_archive_assets, store_archive};
use assets::{attach_static_assets, input_file, rewrite_declared_file_assets};
use authenticated_state::add_authenticated_session_state;
pub(crate) use compiler_answers::compiler_state_domains;
pub(crate) use config::check_given_answers;
use config::normalized;
use default_state::{generated_default_state, with_generated_default};
use dui_core::source_model::SourceModel;
pub(crate) use empty_answers::emptied;
use mock_states::add_mock_states;
use problem::invalid;
use references::validate_references;
pub(crate) use request_states::{
    ASKS_FOR_SAMPLE, is_loading_state, is_request_state, request_state_names, sample_session_name,
    with_generated_state,
};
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

/// Read, normalize, and validate the project-supplied source renderer inputs for one
/// extraction. A malformed or unmatched input is a CLI error rather than a silent placeholder
/// because the value was explicit reviewer evidence.
pub(crate) fn configured_with_root_and_oracle(
    project: &Path,
    source_root: &Path,
    model: &SourceModel,
    oracle: Option<&Value>,
) -> Result<Option<Value>, (u8, Value)> {
    let generated = generated_default_state(project, model);
    let declared = declared_inputs(project, source_root, model)?;
    let mut merged = with_generated_default(declared, generated);
    if let Some(inputs) = merged.as_mut() {
        add_mock_states(inputs, model, oracle);
        add_authenticated_session_state(inputs, model);
        attach_static_assets(source_root, model, inputs)?;
        validate_references(model, inputs)?;
    }
    Ok(merged)
}

/// The checked `sourceInputs` of `dui.json`, written there or in the file it names.
fn declared_inputs(
    project: &Path,
    source_root: &Path,
    model: &SourceModel,
) -> Result<Option<Value>, (u8, Value)> {
    let Ok(manifest) = fs::read(project.join("dui.json")) else {
        return Ok(None);
    };
    let manifest: Value = serde_json::from_slice(&manifest)
        .map_err(|e| failure(2, &format!("invalid dui.json: {e}")))?;
    let Some(configured) = manifest.get("sourceInputs") else {
        return Ok(None);
    };
    let mut inputs = match configured.as_str() {
        Some(file) => {
            let path = input_file(project, file)?;
            let raw =
                serde_json::from_slice(&fs::read(&path).map_err(|e| failure(2, &e.to_string()))?)
                    .map_err(|e| invalid(format!("{}: {e}", path.display())))?;
            normalized(&raw)?
        }
        None => normalized(configured)?,
    };
    rewrite_declared_file_assets(project, &mut inputs)?;
    if project != source_root
        && let Ok(member) = project.strip_prefix(source_root)
    {
        qualify_member_slots(member, model, &mut inputs)?;
    }
    validate_references(model, &inputs)?;
    Ok(Some(inputs))
}

/// Turns slot keys relative to a workspace member into the model's keys.
fn qualify_member_slots(
    member: &Path,
    model: &SourceModel,
    inputs: &mut Value,
) -> Result<(), (u8, Value)> {
    let ids: BTreeSet<&str> = model
        .components
        .iter()
        .flat_map(|c| c.slots.iter().map(|s| s.id.as_str()))
        .collect();
    let states = inputs["states"].as_object_mut().into_iter().flatten();
    for slots in states.filter_map(|(_, state)| state.get_mut("slots")?.as_object_mut()) {
        let unknown: Vec<String> = slots
            .keys()
            .filter(|id| !ids.contains(id.as_str()))
            .cloned()
            .collect();
        for old in unknown {
            let new = format!("{}/{}", member.display(), old);
            if !ids.contains(new.as_str()) {
                continue;
            }
            if slots.contains_key(&new) {
                return Err(invalid(format!("duplicate slot after qualifying {old}")));
            }
            if let Some(value) = slots.remove(&old) {
                slots.insert(new, value);
            }
        }
    }
    Ok(())
}

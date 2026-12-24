//! Owns extracting several entries of one project into one model.

use super::{
    cascade_sets::{canonicalize_cascade_candidate_sets, for_each_cascade_reference_mut},
    extraction::{ExtractionRequest, discover_built_css_for_cache, extract_request},
    source_loading::Refresh,
    validation::validate_or_degrade_components,
};
use crate::module_exports::ModuleDefaultExports;
use crate::parse_cache::{LoadStats, ParseCache};
use dui_core::source_model as m;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

fn merge_unique<T: Clone>(target: &mut Vec<T>, incoming: &[T], key: impl Fn(&T) -> &str) {
    let mut seen: BTreeSet<String> = target.iter().map(|value| key(value).to_owned()).collect();
    target.extend(
        incoming
            .iter()
            .filter(|value| seen.insert(key(value).to_owned()))
            .cloned(),
    );
}

fn merge_models(target: &mut m::SourceModel, incoming: &m::SourceModel) {
    merge_unique(&mut target.files, &incoming.files, |file| &file.path);
    merge_unique(&mut target.screens, &incoming.screens, |screen| &screen.id);
    let mut incoming_components = incoming.components.clone();
    if target.built_css_cascade.is_some() && incoming.built_css_cascade.is_some() {
        let mut remapped = BTreeMap::new();
        if let (Some(target_table), Some(incoming_table)) = (
            target.built_css_cascade.as_mut(),
            incoming.built_css_cascade.as_ref(),
        ) {
            for set in &incoming_table.candidate_sets {
                let scratch =
                    dui_css::candidate::intern_candidate_set(target_table, set.rule_ids.clone());
                remapped.insert(set.id.clone(), scratch);
            }
        }
        for component in &mut incoming_components {
            for_each_cascade_reference_mut(&mut component.root, &mut |reference| {
                if let Some(id) = remapped.get(&reference.candidate_set_id) {
                    reference.candidate_set_id = id.clone();
                }
            });
        }
    } else if target.built_css_cascade.is_none() {
        target
            .built_css_cascade
            .clone_from(&incoming.built_css_cascade);
    }
    merge_unique(&mut target.components, &incoming_components, |component| {
        &component.id
    });
    merge_unique(&mut target.item_schemas, &incoming.item_schemas, |schema| {
        &schema.id
    });
    merge_unique(&mut target.tokens, &incoming.tokens, |token| &token.id);
    merge_unique(&mut target.edges, &incoming.edges, |edge| &edge.id);
    if target.document_style.is_none() {
        target.document_style.clone_from(&incoming.document_style);
    }
    if target.built_css_cascade.is_none() {
        target
            .built_css_cascade
            .clone_from(&incoming.built_css_cascade);
    }
    for diagnostic in &incoming.diagnostics {
        if !target.diagnostics.contains(diagnostic) {
            target.diagnostics.push(diagnostic.clone());
        }
    }
}

/// Per-root models for a single watched project.
#[derive(Default)]
pub struct WatchedEntries {
    models: BTreeMap<PathBuf, m::SourceModel>,
    default_exports: BTreeMap<PathBuf, ModuleDefaultExports>,
    discard_after_merge: bool,
}

/// Extract several independent TSX roots into one deterministic model. The roots share one parse
/// and render cache, and duplicate shared components are kept once under their stable file#name id.
pub fn extract_entries_incremental(
    project: &Path,
    entries: &[PathBuf],
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
) -> Result<(m::SourceModel, LoadStats), String> {
    extract_entries_watched(
        project,
        entries,
        cache,
        dependency_structure_changed,
        &mut WatchedEntries {
            discard_after_merge: true,
            ..Default::default()
        },
        &[],
    )
}

/// Reuse roots whose reachable files exclude all edited TypeScript files.
pub fn extract_entries_watched(
    project: &Path,
    entries: &[PathBuf],
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
    previous: &mut WatchedEntries,
    changed: &[String],
) -> Result<(m::SourceModel, LoadStats), String> {
    extract_entries_watched_with_oracle(
        project,
        entries,
        cache,
        dependency_structure_changed,
        previous,
        changed,
        None,
        &[],
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn extract_entries_watched_with_oracle_and_defaults<'a>(
    project: &Path,
    entries: &[PathBuf],
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
    previous: &mut WatchedEntries,
    changed: &[String],
    mut oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(m::SourceModel, LoadStats, ModuleDefaultExports), String> {
    if dependency_structure_changed
        || changed.is_empty()
        || changed.iter().any(|p| {
            !(p.ends_with(".ts")
                || p.ends_with(".tsx")
                || p.ends_with(".js")
                || p.ends_with(".jsx"))
        })
    {
        previous.models.clear();
        previous.default_exports.clear();
    } else {
        previous
            .models
            .retain(|_, model| !model.files.iter().any(|file| changed.contains(&file.path)));
        previous
            .default_exports
            .retain(|entry, _| previous.models.contains_key(entry));
    }
    let built = discover_built_css_for_cache(project, cache);
    let mut merged = None;
    let mut merged_defaults = ModuleDefaultExports::new();
    let mut stats = LoadStats::default();
    let mut synced = false;
    for entry in entries {
        use std::collections::btree_map::Entry;
        let entry_defaults;
        let model = match previous.models.entry(entry.clone()) {
            Entry::Occupied(slot) => {
                stats
                    .reused
                    .extend(slot.get().files.iter().map(|file| file.path.clone()));
                entry_defaults = previous.default_exports.get(entry).cloned();
                slot.into_mut()
            }
            Entry::Vacant(slot) => {
                let (sync_changed, sync_invalidate) = if !synced {
                    synced = true;
                    (changed_files, invalidate_all)
                } else {
                    (&[][..], false)
                };
                let (model, next, defaults) = extract_request(
                    ExtractionRequest::new(project, entry, built.as_ref()),
                    Refresh {
                        imports: dependency_structure_changed,
                        changed_files: sync_changed,
                        invalidate_all: sync_invalidate,
                    },
                    cache,
                    oracle
                        .as_mut()
                        .map(|session| &mut **session as &mut dyn dui_ports::TypeOracleSession),
                )?;
                stats.parsed.extend(next.parsed);
                stats.reused.extend(next.reused);
                entry_defaults = Some(defaults.clone());
                previous.default_exports.insert(entry.clone(), defaults);
                slot.insert(model)
            }
        };
        if let Some(defaults) = entry_defaults {
            merged_defaults.extend(defaults);
        }
        match &mut merged {
            Some(target) => merge_models(target, model),
            None => merged = Some(model.clone()),
        }
        if previous.discard_after_merge {
            previous.models.remove(entry);
            previous.default_exports.remove(entry);
        }
    }
    let mut merged = merged.ok_or("expected at least one TSX entry")?;
    merged.files.sort_by(|a, b| a.path.cmp(&b.path));
    merged.screens.sort_by(|a, b| a.id.cmp(&b.id));
    merged.components.sort_by(|a, b| a.id.cmp(&b.id));
    merged.item_schemas.sort_by(|a, b| a.id.cmp(&b.id));
    merged.tokens.sort_by(|a, b| a.id.cmp(&b.id));
    merged.edges.sort_by(|a, b| a.id.cmp(&b.id));
    stats.parsed.sort();
    stats.parsed.dedup();
    stats.reused.sort();
    stats.reused.dedup();
    canonicalize_cascade_candidate_sets(&mut merged);
    validate_or_degrade_components(&mut merged, "invalid merged source model")?;
    Ok((merged, stats, merged_defaults))
}

#[allow(clippy::too_many_arguments)]
pub fn extract_entries_watched_with_oracle<'a>(
    project: &Path,
    entries: &[PathBuf],
    cache: &mut ParseCache,
    dependency_structure_changed: bool,
    previous: &mut WatchedEntries,
    changed: &[String],
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
    changed_files: &[PathBuf],
    invalidate_all: bool,
) -> Result<(m::SourceModel, LoadStats), String> {
    extract_entries_watched_with_oracle_and_defaults(
        project,
        entries,
        cache,
        dependency_structure_changed,
        previous,
        changed,
        oracle,
        changed_files,
        invalidate_all,
    )
    .map(|(model, stats, _)| (model, stats))
}

pub fn extract_entries_with_oracle_and_defaults<'a>(
    project: &Path,
    entries: &[PathBuf],
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
) -> Result<(m::SourceModel, ModuleDefaultExports), String> {
    let mut cache = ParseCache::default();
    extract_entries_watched_with_oracle_and_defaults(
        project,
        entries,
        &mut cache,
        true,
        &mut WatchedEntries {
            discard_after_merge: true,
            ..Default::default()
        },
        &[],
        oracle,
        &[],
        false,
    )
    .map(|(model, _, defaults)| (model, defaults))
}

pub fn extract_entries(project: &Path, entries: &[PathBuf]) -> Result<m::SourceModel, String> {
    extract_entries_with_oracle(project, entries, None)
}

pub fn extract_entries_with_oracle<'a>(
    project: &Path,
    entries: &[PathBuf],
    oracle: Option<&mut (dyn dui_ports::TypeOracleSession + 'a)>,
) -> Result<m::SourceModel, String> {
    let mut cache = ParseCache::default();
    extract_entries_watched_with_oracle(
        project,
        entries,
        &mut cache,
        true,
        &mut WatchedEntries {
            discard_after_merge: true,
            ..Default::default()
        },
        &[],
        oracle,
        &[],
        false,
    )
    .map(|(model, _)| model)
}

//! Discovers the stylesheets of a build output and the order the build proves for them.

use super::{
    BuiltCssInput, BuiltCssStylesheetContainer, OrderedBuiltCss,
    inventory::Inventory,
    loaded_sheets::LoadedSheets,
    order::{add_chain, order_files},
};
use dui_core::source_model as m;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub(crate) const AMBIGUOUS_DOCUMENTS: &str =
    "cannot establish one unconditional stylesheet set from the document links";

/// Discover every stylesheet in a build output directory and the ordering proof supplied by the
/// build. File names are never used as ordering evidence.
pub fn discover(project: &Path) -> Option<BuiltCssInput> {
    let inventory = Inventory::read(project)?;
    if let [only] = inventory.paths.as_slice() {
        let mut input = BuiltCssInput::single(only);
        let message = only.display().to_string();
        input
            .diagnostics
            .push(diagnostic("built-css-files", message));
        return Some(input);
    }
    let loaded = LoadedSheets::find(&inventory)?;
    let linked: BTreeSet<_> = loaded.linked.iter().flatten().copied().collect();
    let lazy: BTreeSet<_> = loaded.lazy.iter().flatten().copied().collect();
    let mut edges = order_edges(&loaded, &linked, &lazy);

    let output_root = inventory.build_root.strip_prefix(project).ok()?.to_owned();
    if !applies_everywhere(&inventory, &loaded, &linked, &lazy) {
        return Some(BuiltCssInput {
            output_root,
            files: Vec::new(),
            html_files: loaded.html_files,
            stylesheet_containers: Vec::new(),
            diagnostics: vec![diagnostic(
                "unproven-built-css-applicability",
                AMBIGUOUS_DOCUMENTS.into(),
            )],
        });
    }
    let retained: BTreeSet<usize> = if !inventory.has_combined() {
        (0..inventory.paths.len()).collect()
    } else if !linked.is_empty() || !lazy.is_empty() {
        linked.union(&lazy).copied().collect()
    } else {
        parts_of_combined(&inventory, &mut edges)
    };
    let files = order_files(&inventory.paths, &retained, edges);
    Some(BuiltCssInput {
        diagnostics: order_diagnostics(&files),
        files,
        output_root,
        html_files: loaded.html_files,
        stylesheet_containers: stylesheet_containers(&inventory, &retained),
    })
}

fn diagnostic(code: &str, message: String) -> m::Diagnostic {
    m::Diagnostic {
        code: code.into(),
        message,
        location: None,
    }
}

/// Stylesheets keep the order of their group, and linked ones come before those loaded later.
fn order_edges(
    loaded: &LoadedSheets,
    linked: &BTreeSet<usize>,
    lazy: &BTreeSet<usize>,
) -> BTreeSet<(usize, usize)> {
    let mut edges = BTreeSet::new();
    for group in loaded.linked.iter().chain(&loaded.lazy) {
        add_chain(&mut edges, group);
    }
    for before in linked {
        for after in lazy {
            if before != after {
                edges.insert((*before, *after));
            }
        }
    }
    edges
}

/// Contradictory orders become ties. Different document membership is stronger uncertainty:
/// even a unique or more specific rule may not apply at all.
fn applies_everywhere(
    inventory: &Inventory<'_>,
    loaded: &LoadedSheets,
    linked: &BTreeSet<usize>,
    lazy: &BTreeSet<usize>,
) -> bool {
    let none_loaded = linked.is_empty() && lazy.is_empty();
    !loaded.ambiguous
        && !(inventory.has_combined() && loaded.has_documents && none_loaded)
        && loaded
            .linked
            .iter()
            .all(|group| group.iter().collect::<BTreeSet<_>>().len() == linked.len())
}

/// A standalone build can still prove internal order without any document.
fn parts_of_combined(
    inventory: &Inventory<'_>,
    edges: &mut BTreeSet<(usize, usize)>,
) -> BTreeSet<usize> {
    let mut parts = BTreeSet::new();
    for &index in inventory.parts.keys() {
        let mut group = Vec::new();
        inventory.add_parts(index, &mut group);
        add_chain(edges, &group);
        parts.extend(group);
    }
    parts
}

fn stylesheet_containers(
    inventory: &Inventory<'_>,
    retained: &BTreeSet<usize>,
) -> Vec<BuiltCssStylesheetContainer> {
    let mut containers = Vec::new();
    for &combined in inventory.parts.keys() {
        let Some(artifact_sha256) = &inventory.digests[combined] else {
            continue;
        };
        let mut parts = Vec::new();
        inventory.add_parts(combined, &mut parts);
        for part in parts.into_iter().filter(|part| retained.contains(part)) {
            let Some(stylesheet_sha256) = &inventory.digests[part] else {
                continue;
            };
            containers.push(BuiltCssStylesheetContainer {
                stylesheet: inventory.paths[part].clone(),
                stylesheet_sha256: stylesheet_sha256.clone(),
                artifact: inventory.paths[combined].clone(),
                artifact_sha256: artifact_sha256.clone(),
            });
        }
    }
    containers.sort_by(|a, b| {
        a.stylesheet
            .cmp(&b.stylesheet)
            .then_with(|| a.artifact.cmp(&b.artifact))
    });
    containers.dedup_by(|a, b| a.stylesheet == b.stylesheet && a.artifact == b.artifact);
    containers
}

/// Names the files in order, and each group of files whose order the build does not prove.
fn order_diagnostics(files: &[OrderedBuiltCss]) -> Vec<m::Diagnostic> {
    let name = |file: &OrderedBuiltCss| file.path.display().to_string();
    let names = files.iter().map(name).collect::<Vec<_>>().join(", ");
    let mut diagnostics = vec![diagnostic("built-css-files", names)];
    let mut tied_groups: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for file in files.iter().filter(|file| file.order_tied) {
        tied_groups
            .entry(file.order_group)
            .or_default()
            .push(name(file));
    }
    for paths in tied_groups.values().filter(|paths| paths.len() > 1) {
        diagnostics.push(diagnostic(
            "unproven-built-css-order",
            format!("order is unproven between {}", paths.join(", ")),
        ));
    }
    diagnostics
}

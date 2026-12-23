//! Discovers the stylesheets of a build output and the order the build proves for them.

use super::{
    BuiltCssInput, BuiltCssStylesheetContainer,
    build_files::{
        css_files, files_with_extension, is_local_asset, local_asset_candidates,
        normalize_relative, strip_url_tail,
    },
    chunk_groups::{manifest_css_groups, vite_preload_css_groups},
    concatenation::{concatenation_proof, expand_artifact, without_source_map_comment},
    document_links::scan_html,
    order::{add_chain, order_files},
};
use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub(crate) const AMBIGUOUS_DOCUMENTS: &str =
    "cannot establish one unconditional stylesheet set from the document links";

/// Discover every stylesheet in a build output directory and the ordering proof supplied by the
/// build. Hidden framework build directories are output locations only; file names are never used
/// as ordering evidence.
pub fn discover(project: &Path) -> Option<BuiltCssInput> {
    let (_, build_root, candidates) = ["dist", "build", ".next"].iter().find_map(|name| {
        let root = project.join(name);
        if !root.is_dir() {
            return None;
        }
        let files = css_files(&root);
        (!files.is_empty()).then_some((*name, root, files))
    })?;
    let relative: Vec<_> = candidates
        .iter()
        .map(|path| path.strip_prefix(project).map(Path::to_path_buf))
        .collect::<Result<_, _>>()
        .ok()?;
    if let [only] = relative.as_slice() {
        let mut input = BuiltCssInput::single(only);
        input.diagnostics.push(m::Diagnostic {
            code: "built-css-files".into(),
            message: only.display().to_string(),
            location: None,
        });
        return Some(input);
    }

    // Hash the original bytes, including source-map comments. Normalize only for tiling.
    let (contents, digests): (Vec<_>, Vec<_>) = candidates
        .iter()
        .map(|path| {
            let Ok(mut bytes) = fs::read(path) else {
                return (Vec::new(), None);
            };
            let digest = format!("{:x}", Sha256::digest(&bytes));
            bytes.truncate(without_source_map_comment(&bytes).len());
            (bytes, Some(digest))
        })
        .unzip();
    let chains = concatenation_proof(&contents);
    let has_containers = !chains.is_empty();
    let mut hashes = BTreeMap::new();
    for (index, digest) in digests.iter().enumerate() {
        if let Some(digest) = digest {
            hashes
                .entry(digest.as_str())
                .and_modify(|candidate| *candidate = None)
                .or_insert(Some(index));
        }
    }
    let exact: BTreeMap<PathBuf, usize> = relative
        .iter()
        .enumerate()
        .map(|(index, path)| (path.clone(), index))
        .collect();
    let match_css = |path: &PathBuf| -> Option<usize> {
        if let Some(index) = exact.get(path) {
            return Some(*index);
        }
        let bytes = fs::read(project.join(path)).ok()?;
        hashes
            .get(format!("{:x}", Sha256::digest(&bytes)).as_str())
            .copied()
            .flatten()
    };

    // Resolve links against the entire inventory, including combined artifacts. Only then
    // substitute constituents at the position where their container was actually linked.
    let entry = [build_root.join("index.html"), project.join("index.html")]
        .into_iter()
        .find(|path| path.is_file());
    let evidence_html = entry
        .clone()
        .unwrap_or_else(|| build_root.join("index.html"));
    let mut documents = files_with_extension(&build_root, "html");
    if let Some(path) = &entry
        && !documents.contains(path)
    {
        documents.push(path.clone());
    }
    let has_documents = !documents.is_empty();
    let mut html_files = Vec::new();
    let mut linked_groups = Vec::new();
    let mut js_paths = BTreeSet::new();
    let mut ambiguous = false;
    for html_path in documents {
        let Ok(html) = fs::read_to_string(&html_path) else {
            continue;
        };
        let (links, scripts) = scan_html(&html);
        // Nested generated documents can identify the applicable bundle only in
        // the absence of an entry document. Keep their individual orders separate.
        let authoritative = entry
            .as_ref()
            .map_or(has_containers, |path| path == &html_path);
        let mut local = false;
        let mut group = Vec::new();
        for link in links {
            let paths = local_asset_candidates(project, &build_root, &html_path, &link.href);
            local |= !paths.is_empty();
            if !authoritative {
                continue;
            }
            let mut matches = paths.iter().filter_map(match_css);
            if let Some(index) = matches.next() {
                if has_containers && (!link.unconditional || matches.any(|other| other != index)) {
                    ambiguous = true;
                }
                expand_artifact(index, &chains, &mut group);
            } else if has_containers && is_local_asset(strip_url_tail(&link.href)) {
                ambiguous = true;
            }
        }
        if local && html_path.starts_with(&build_root) {
            html_files.push(html_path.strip_prefix(project).ok()?.to_owned());
        }
        if !group.is_empty() {
            // Preserve repeated occurrences for order evidence. A bundle followed by
            // one of its parts can put that part on both sides of another sheet.
            linked_groups.push(group);
        }
        if !authoritative {
            continue;
        }
        for script in scripts {
            if let Some(path) = local_asset_candidates(project, &build_root, &html_path, &script)
                .into_iter()
                .next()
            {
                if !has_containers
                    && let Some(parent) = project.join(&path).parent()
                    && let Ok(entries) = fs::read_dir(parent)
                {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.extension().is_some_and(|ext| ext == "js")
                            && let Ok(relative) = path.strip_prefix(project)
                            && let Some(normalized) = normalize_relative(relative)
                        {
                            js_paths.insert(normalized);
                        }
                    }
                }
                js_paths.insert(path);
            }
        }
    }
    if !has_containers {
        for path in files_with_extension(&build_root, "js") {
            if let Ok(relative) = path.strip_prefix(project)
                && let Some(normalized) = normalize_relative(relative)
            {
                js_paths.insert(normalized);
            }
        }
    }
    let mut lazy_groups = Vec::new();
    let mut add_lazy_group = |group: Vec<String>| {
        let mut proved = Vec::new();
        for asset in group {
            let paths = local_asset_candidates(project, &build_root, &evidence_html, &asset);
            let mut matches = paths.iter().filter_map(match_css);
            if let Some(index) = matches.next() {
                if has_containers && matches.any(|other| other != index) {
                    ambiguous = true;
                }
                expand_artifact(index, &chains, &mut proved);
            }
        }
        lazy_groups.push(proved);
    };
    for script_path in js_paths {
        let Ok(js) = fs::read_to_string(project.join(&script_path)) else {
            continue;
        };
        for group in vite_preload_css_groups(&js) {
            add_lazy_group(group);
        }
    }
    for manifest_path in [
        build_root.join(".vite/manifest.json"),
        project.join(".vite/manifest.json"),
    ] {
        if let Ok(manifest) = fs::read_to_string(manifest_path) {
            for group in manifest_css_groups(&manifest) {
                add_lazy_group(group);
            }
        }
    }

    let mut edges = BTreeSet::new();
    let linked: BTreeSet<_> = linked_groups.iter().flatten().copied().collect();
    let lazy: BTreeSet<_> = lazy_groups.iter().flatten().copied().collect();
    for group in linked_groups.iter().chain(&lazy_groups) {
        add_chain(&mut edges, group);
    }
    for before in &linked {
        for after in &lazy {
            if before != after {
                edges.insert((*before, *after));
            }
        }
    }

    // Contradictory orders become ties in the graph below. Different document membership
    // is stronger uncertainty: even a unique or more specific rule may not apply at all.
    let output_root = build_root.strip_prefix(project).ok()?.to_owned();
    if ambiguous
        || (has_containers && has_documents && linked.is_empty() && lazy.is_empty())
        || linked_groups
            .iter()
            .any(|group| group.iter().collect::<BTreeSet<_>>().len() != linked.len())
    {
        return Some(BuiltCssInput {
            output_root,
            files: Vec::new(),
            html_files,
            stylesheet_containers: Vec::new(),
            diagnostics: vec![m::Diagnostic {
                code: "unproven-built-css-applicability".into(),
                message: AMBIGUOUS_DOCUMENTS.into(),
                location: None,
            }],
        });
    }
    let retained: BTreeSet<usize> = if !has_containers {
        (0..relative.len()).collect()
    } else if !linked.is_empty() || !lazy.is_empty() {
        linked.union(&lazy).copied().collect()
    } else {
        // A standalone build can still prove internal order without any document.
        let mut parts = BTreeSet::new();
        for &index in chains.keys() {
            let mut group = Vec::new();
            expand_artifact(index, &chains, &mut group);
            add_chain(&mut edges, &group);
            parts.extend(group);
        }
        parts
    };
    let mut stylesheet_containers = Vec::new();
    for &combined_index in chains.keys() {
        let artifact = &relative[combined_index];
        let mut chain = Vec::new();
        expand_artifact(combined_index, &chains, &mut chain);
        let Some(artifact_sha256) = &digests[combined_index] else {
            continue;
        };
        for constituent_index in chain {
            if !retained.contains(&constituent_index) {
                continue;
            }
            let stylesheet = &relative[constituent_index];
            let Some(stylesheet_sha256) = &digests[constituent_index] else {
                continue;
            };
            stylesheet_containers.push(BuiltCssStylesheetContainer {
                stylesheet: stylesheet.clone(),
                stylesheet_sha256: stylesheet_sha256.clone(),
                artifact: artifact.to_path_buf(),
                artifact_sha256: artifact_sha256.clone(),
            });
        }
    }
    stylesheet_containers.sort_by(|a, b| {
        a.stylesheet
            .cmp(&b.stylesheet)
            .then_with(|| a.artifact.cmp(&b.artifact))
    });
    stylesheet_containers.dedup_by(|a, b| a.stylesheet == b.stylesheet && a.artifact == b.artifact);

    let files = order_files(&relative, &retained, edges);
    let mut diagnostics = Vec::new();
    let names = files
        .iter()
        .map(|file| file.path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    diagnostics.push(m::Diagnostic {
        code: "built-css-files".into(),
        message: names,
        location: None,
    });
    let mut tied_groups: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for file in &files {
        if file.order_tied {
            tied_groups
                .entry(file.order_group)
                .or_default()
                .push(file.path.display().to_string());
        }
    }
    for paths in tied_groups.values() {
        if paths.len() > 1 {
            diagnostics.push(m::Diagnostic {
                code: "unproven-built-css-order".into(),
                message: format!("order is unproven between {}", paths.join(", ")),
                location: None,
            });
        }
    }
    Some(BuiltCssInput {
        files,
        output_root,
        html_files,
        stylesheet_containers,
        diagnostics,
    })
}

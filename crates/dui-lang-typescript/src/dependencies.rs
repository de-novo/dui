//! Owns the import order of stylesheets and the import closure of every file.

use super::symbols::Files;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn stylesheet_order(files: &Files, entry: &str) -> Vec<String> {
    fn visit(
        files: &Files,
        path: &str,
        active: &mut std::collections::BTreeSet<String>,
        seen: &mut std::collections::BTreeSet<String>,
        out: &mut Vec<String>,
    ) {
        if !active.insert(path.to_owned()) {
            return;
        }
        if seen.insert(path.to_owned())
            && let Some(file) = files.get(path)
        {
            for import in &file.ordered_imports {
                visit(files, import, active, seen, out);
            }
            if path.ends_with(".css") && !out.iter().any(|item| item == path) {
                out.push(path.to_owned());
            }
        }
        active.remove(path);
    }
    let mut out = Vec::new();
    visit(
        files,
        entry,
        &mut std::collections::BTreeSet::new(),
        &mut std::collections::BTreeSet::new(),
        &mut out,
    );
    out
}

pub(crate) fn hash_part(hasher: &mut Sha256, part: &str) {
    hasher.update(part.len().to_string());
    hasher.update([0]);
    hasher.update(part.as_bytes());
    hasher.update([0]);
}

fn dependency_closures(files: &Files) -> BTreeMap<String, Vec<String>> {
    let paths: Vec<String> = files.keys().cloned().collect();
    let indexes: BTreeMap<&str, usize> = paths
        .iter()
        .enumerate()
        .map(|(index, path)| (path.as_str(), index))
        .collect();
    let words = paths.len().div_ceil(64);
    let mut reachability = vec![vec![0u64; words]; paths.len()];
    for (index, path) in paths.iter().enumerate() {
        reachability[index][index / 64] |= 1u64 << (index % 64);
        let Some(file) = files.get(path) else {
            continue;
        };
        for dependency in &file.imports {
            if let Some(dependency) = indexes.get(dependency.as_str()) {
                reachability[index][dependency / 64] |= 1u64 << (dependency % 64);
            }
        }
    }
    for pivot in 0..paths.len() {
        let pivot_row = reachability[pivot].clone();
        for row in &mut reachability {
            if row[pivot / 64] & (1u64 << (pivot % 64)) == 0 {
                continue;
            }
            for (cell, pivot_cell) in row.iter_mut().zip(&pivot_row) {
                *cell |= pivot_cell;
            }
        }
    }
    paths
        .iter()
        .enumerate()
        .map(|(index, path)| {
            let closure = paths
                .iter()
                .enumerate()
                .filter(|(dependency, _)| {
                    reachability[index][dependency / 64] & (1u64 << (dependency % 64)) != 0
                })
                .map(|(_, dependency)| dependency.clone())
                .collect();
            (path.clone(), closure)
        })
        .collect()
}

/// The import closure of every file and the hash of the content it reaches.
pub(crate) struct Dependencies {
    closures: BTreeMap<String, Vec<String>>,
    hashes: BTreeMap<String, String>,
}

impl Dependencies {
    /// `default_candidates` names the components other files reach through a default export.
    pub(crate) fn of(files: &Files, default_candidates: &BTreeMap<String, Vec<String>>) -> Self {
        let closures = dependency_closures(files);
        let mut hashes: BTreeMap<String, String> = closures
            .iter()
            .map(|(path, closure)| {
                let hash = dependency_content_hash(files, closure, &BTreeSet::new());
                (path.clone(), hash)
            })
            .collect();
        for (path, names) in default_candidates {
            if let Some(hash) = hashes.get_mut(path) {
                hash.push_str(":default-export-candidates:");
                hash.push_str(&names.join(","));
            }
        }
        Self { closures, hashes }
    }

    pub(crate) fn hash(&self, path: &str) -> &str {
        &self.hashes[path]
    }

    /// Hash of what `path` reaches without the files in `skip`.
    pub(crate) fn hash_excluding(
        &self,
        files: &Files,
        path: &str,
        skip: &BTreeSet<String>,
    ) -> String {
        dependency_content_hash(files, &self.closures[path], skip)
    }
}

fn dependency_content_hash(files: &Files, closure: &[String], skip: &BTreeSet<String>) -> String {
    let mut hasher = Sha256::new();
    for dependency in closure {
        if skip.contains(dependency) {
            continue;
        }
        hash_part(&mut hasher, dependency);
        if let Some(file) = files.get(dependency) {
            hash_part(&mut hasher, &file.sha256);
            for module in file.json_modules.values() {
                if skip.contains(&module.path) {
                    continue;
                }
                hash_part(&mut hasher, &module.path);
                hash_part(&mut hasher, &module.sha256);
            }
            // A config edit can retarget a re-export within the same transitive file set.
            for (request, target) in &file.reexports {
                hash_part(&mut hasher, request);
                hash_part(&mut hasher, target);
            }
        }
    }
    format!("{:x}", hasher.finalize())
}

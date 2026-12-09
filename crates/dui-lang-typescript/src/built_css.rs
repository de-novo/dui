//! TypeScript-adapter glue for ordered built CSS artifacts.
//!
//! Discovery is framework-independent and lives in `dui-built-css`; this module only loads
//! the discovered artifacts while preserving their independent stylesheet boundaries.
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path, sync::Arc};

pub(crate) use dui_built_css::{BuiltCssInput, BuiltCssStylesheetContainer, discover};

#[derive(Clone)]
pub(crate) struct BuiltCssFile {
    pub file: Arc<crate::syntax::File>,
    pub order_tied: bool,
    pub order_group: u32,
}

#[derive(Clone)]
pub(crate) struct BuiltCssFiles {
    pub files: Vec<BuiltCssFile>,
    pub sha256: String,
}

impl BuiltCssFiles {
    pub(crate) fn inputs(&self) -> (Vec<&crate::syntax::File>, Vec<(bool, u32)>) {
        self.files
            .iter()
            .map(|entry| (entry.file.as_ref(), (entry.order_tied, entry.order_group)))
            .collect()
    }
}

fn project_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn hash_part(hasher: &mut Sha256, part: &str) {
    hasher.update((part.len() as u64).to_be_bytes());
    hasher.update(part.as_bytes());
}

pub(crate) fn load(
    files: &BTreeMap<String, Arc<crate::syntax::File>>,
    input: &BuiltCssInput,
) -> Result<BuiltCssFiles, String> {
    if input.files.is_empty() {
        return Err("built CSS input is empty".into());
    }
    let mut loaded = Vec::with_capacity(input.files.len());
    let mut hasher = Sha256::new();
    for ordered in &input.files {
        let path = project_path(&ordered.path);
        let file = files
            .get(&path)
            .ok_or_else(|| format!("built CSS file was not loaded: {path}"))?
            .clone();
        hash_part(&mut hasher, &path);
        hash_part(&mut hasher, &file.sha256);
        loaded.push(BuiltCssFile {
            file,
            order_tied: ordered.order_tied,
            order_group: ordered.order_group,
        });
    }
    Ok(BuiltCssFiles {
        files: loaded,
        sha256: format!("{:x}", hasher.finalize()),
    })
}

/// Weave readable remote document stylesheets into the built-CSS input at the document-link
/// position proven by the HTML scan. Links named by the document are exact, untied ordering
/// evidence. Built files not named by those links (for example lazy chunk sheets) keep their
/// original relative order evidence after the document-linked input.
pub(crate) fn weave_remote_stylesheets(
    bundle: &mut BuiltCssFiles,
    ordered: &[crate::fonts::OrderedStylesheetLink],
    remote_files: &std::collections::BTreeMap<String, Arc<crate::syntax::File>>,
) {
    if ordered.is_empty() || remote_files.is_empty() {
        return;
    }
    let mut woven = Vec::new();
    let mut used = std::collections::BTreeSet::new();
    let mut next_group = 0u32;
    for link in ordered {
        if link.external {
            if let Some(file) = remote_files.get(&link.key) {
                woven.push(BuiltCssFile {
                    file: file.clone(),
                    order_tied: false,
                    order_group: next_group,
                });
                next_group = next_group.saturating_add(1);
            }
            continue;
        }
        if used.contains(&link.key) {
            continue;
        }
        if let Some(index) = bundle
            .files
            .iter()
            .position(|entry| entry.file.path == link.key)
        {
            used.insert(link.key.clone());
            let entry = bundle.files[index].clone();
            woven.push(BuiltCssFile {
                file: entry.file,
                order_tied: false,
                order_group: next_group,
            });
            next_group = next_group.saturating_add(1);
        }
    }
    let mut translated = std::collections::BTreeMap::new();
    for entry in &bundle.files {
        if used.contains(&entry.file.path) {
            continue;
        }
        let len = translated.len() as u32;
        let group = *translated.entry(entry.order_group).or_insert(len);
        woven.push(BuiltCssFile {
            file: entry.file.clone(),
            order_tied: entry.order_tied,
            order_group: next_group.saturating_add(group),
        });
    }
    bundle.files = woven;
    let mut hasher = Sha256::new();
    for entry in &bundle.files {
        hash_part(&mut hasher, &entry.file.path);
        hash_part(&mut hasher, &entry.file.sha256);
    }
    bundle.sha256 = format!("{:x}", hasher.finalize());
}

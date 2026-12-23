//! Follows the addresses in the documents and scripts of a build to its stylesheets.

use super::{
    build_files::{
        files_with_extension, is_local_asset, local_asset_candidates, normalize_relative,
        strip_url_tail,
    },
    chunk_groups::{manifest_css_groups, vite_preload_css_groups},
    document_links::{StylesheetLink, scan_html},
    inventory::Inventory,
};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

/// The stylesheets a build loads together, in loading order.
#[derive(Default)]
pub(crate) struct LoadedSheets {
    /// Project-relative documents in the build output that link local stylesheets.
    pub(crate) html_files: Vec<PathBuf>,
    pub(crate) has_documents: bool,
    /// One group for each document. Repeated occurrences are kept for order evidence: a bundle
    /// followed by one of its parts can put that part on both sides of another sheet.
    pub(crate) linked: Vec<Vec<usize>>,
    /// One group for each script chunk that loads stylesheets later.
    pub(crate) lazy: Vec<Vec<usize>>,
    /// An address may name no stylesheet, several, or one that applies conditionally.
    pub(crate) ambiguous: bool,
}

impl LoadedSheets {
    /// Resolves addresses against the entire inventory, including combined stylesheets.
    pub(crate) fn find(inventory: &Inventory<'_>) -> Option<Self> {
        let entry = [
            inventory.build_root.join("index.html"),
            inventory.project.join("index.html"),
        ]
        .into_iter()
        .find(|path| path.is_file());
        let mut documents = files_with_extension(&inventory.build_root, "html");
        if let Some(path) = &entry
            && !documents.contains(path)
        {
            documents.push(path.clone());
        }
        let mut sheets = Self {
            has_documents: !documents.is_empty(),
            ..Self::default()
        };
        let mut scripts = BTreeSet::new();
        for path in documents {
            // Nested generated documents can identify the applicable bundle only in
            // the absence of an entry document. Keep their individual orders separate.
            let authoritative = entry
                .as_ref()
                .map_or(inventory.has_combined(), |entry| *entry == path);
            sheets.add_document(inventory, &path, authoritative, &mut scripts)?;
        }
        if !inventory.has_combined() {
            let built = files_with_extension(&inventory.build_root, "js");
            scripts.extend(built.iter().filter_map(|path| in_project(inventory, path)));
        }
        let base = entry.unwrap_or_else(|| inventory.build_root.join("index.html"));
        sheets.add_lazy_groups(inventory, &base, &scripts);
        Some(sheets)
    }

    fn add_document(
        &mut self,
        inventory: &Inventory<'_>,
        path: &Path,
        authoritative: bool,
        scripts: &mut BTreeSet<PathBuf>,
    ) -> Option<()> {
        let Ok(html) = fs::read_to_string(path) else {
            return Some(());
        };
        let (links, script_addresses) = scan_html(&html);
        let mut links_local = false;
        let mut group = Vec::new();
        for link in links {
            let paths = local_paths(inventory, path, &link.href);
            links_local |= !paths.is_empty();
            if authoritative {
                self.add_link(inventory, &link, &paths, &mut group);
            }
        }
        if links_local && path.starts_with(&inventory.build_root) {
            let relative = path.strip_prefix(inventory.project).ok()?;
            self.html_files.push(relative.to_owned());
        }
        if !group.is_empty() {
            self.linked.push(group);
        }
        if authoritative {
            for address in script_addresses {
                if let Some(script) = local_paths(inventory, path, &address).into_iter().next() {
                    add_script(inventory, script, scripts);
                }
            }
        }
        Some(())
    }

    fn add_link(
        &mut self,
        inventory: &Inventory<'_>,
        link: &StylesheetLink,
        paths: &[PathBuf],
        group: &mut Vec<usize>,
    ) {
        let mut matches = paths.iter().filter_map(|path| inventory.find(path));
        if let Some(index) = matches.next() {
            if inventory.has_combined()
                && (!link.unconditional || matches.any(|other| other != index))
            {
                self.ambiguous = true;
            }
            inventory.add_parts(index, group);
        } else if inventory.has_combined() && is_local_asset(strip_url_tail(&link.href)) {
            self.ambiguous = true;
        }
    }

    fn add_lazy_groups(
        &mut self,
        inventory: &Inventory<'_>,
        base: &Path,
        scripts: &BTreeSet<PathBuf>,
    ) {
        for script in scripts {
            if let Ok(js) = fs::read_to_string(inventory.project.join(script)) {
                for group in vite_preload_css_groups(&js) {
                    self.add_lazy_group(inventory, base, &group);
                }
            }
        }
        for root in [inventory.build_root.as_path(), inventory.project] {
            if let Ok(manifest) = fs::read_to_string(root.join(".vite/manifest.json")) {
                for group in manifest_css_groups(&manifest) {
                    self.add_lazy_group(inventory, base, &group);
                }
            }
        }
    }

    fn add_lazy_group(&mut self, inventory: &Inventory<'_>, base: &Path, addresses: &[String]) {
        let mut group = Vec::new();
        for address in addresses {
            let paths = local_paths(inventory, base, address);
            let mut matches = paths.iter().filter_map(|path| inventory.find(path));
            if let Some(index) = matches.next() {
                if inventory.has_combined() && matches.any(|other| other != index) {
                    self.ambiguous = true;
                }
                inventory.add_parts(index, &mut group);
            }
        }
        self.lazy.push(group);
    }
}

fn local_paths(inventory: &Inventory<'_>, document: &Path, address: &str) -> Vec<PathBuf> {
    local_asset_candidates(inventory.project, &inventory.build_root, document, address)
}

fn in_project(inventory: &Inventory<'_>, path: &Path) -> Option<PathBuf> {
    normalize_relative(path.strip_prefix(inventory.project).ok()?)
}

/// Adds a document's script and, without combined stylesheets, the other scripts beside it.
fn add_script(inventory: &Inventory<'_>, script: PathBuf, scripts: &mut BTreeSet<PathBuf>) {
    if !inventory.has_combined()
        && let Some(parent) = inventory.project.join(&script).parent()
        && let Ok(entries) = fs::read_dir(parent)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|extension| extension == "js")
                && let Some(path) = in_project(inventory, &path)
            {
                scripts.insert(path);
            }
        }
    }
    scripts.insert(script);
}

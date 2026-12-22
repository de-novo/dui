//! Owns the decision whether a mapped page runs as a static document.

use super::{
    artifacts::module_from_client_manifest,
    asset_prefix::{ArtifactAssets, same_origin_script_file},
    dialog,
    hashing::sha256_hex,
    html_scripts::{attribute_value, classic_script_type, html_attributes, html_script_start_tags},
    mapped_page::{static_document_component, static_html_evidence_component},
};
use dui_core::source_model::SourceModel;
use std::{collections::BTreeSet, fs, path::Path};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DocumentClassification {
    StaticDocument {
        executable_scripts: usize,
        recorded_scripts: usize,
        deferred_scripts: usize,
        module_scripts: usize,
    },
    ClientApplication,
    UnsupportedStaticDocument(String, ScriptBlockers),
}

// Preserve encounter order for the primary cause and a canonical set for
// grouping. Neither needs to be recovered from prose containing guest URLs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ScriptBlockers {
    pub(super) first: Option<&'static str>,
    pub(super) all: BTreeSet<&'static str>,
}

impl ScriptBlockers {
    fn insert(&mut self, code: &'static str) {
        self.first.get_or_insert(code);
        self.all.insert(code);
    }
}

pub(super) fn classify_static_document(
    model: &SourceModel,
    component: &str,
    project: &Path,
    assets: ArtifactAssets<'_>,
    html: &Path,
    base_url: &str,
    explicit_client_entry: bool,
) -> DocumentClassification {
    let artifact = assets.root;
    let document_component =
        static_document_component(model, component) || dialog::binding(model, component).is_some();
    let evidenced_static_html = static_html_evidence_component(model, component, project, html);
    if explicit_client_entry || (!document_component && !evidenced_static_html) {
        return DocumentClassification::ClientApplication;
    }
    let Ok(source) = fs::read_to_string(html) else {
        return DocumentClassification::UnsupportedStaticDocument(
            "the static document HTML is unreadable".to_owned(),
            ScriptBlockers::default(),
        );
    };
    let scripts = match html_script_start_tags(&source) {
        Ok(tags) => tags,
        Err(error) => {
            return DocumentClassification::UnsupportedStaticDocument(
                format!("static document script evidence is unavailable: {error}"),
                ScriptBlockers::default(),
            );
        }
    };
    let mut executable_scripts = 0usize;
    let mut recorded_scripts = 0usize;
    let mut deferred_scripts = 0usize;
    // This only establishes eligibility. The worker checks the whole package
    // against its own HTML bytes and records each file before running code.
    let recorded = std::cell::LazyCell::new(|| {
        let directory = artifact.join("dui-scripts");
        directory.symlink_metadata().is_ok_and(|m| m.is_dir())
            && directory
                .join(format!("{}.json", sha256_hex(source.as_bytes())))
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= 65536)
    });
    let mut module_scripts = 0usize;
    let mut unsupported = Vec::new();
    // Record categories where each fact is established. A script URL can
    // itself contain separators and CLI diagnostic text.
    let mut blockers = ScriptBlockers::default();
    for (index, tag) in scripts.tags.iter().enumerate() {
        let attributes = html_attributes(tag);
        let type_value = attribute_value(&attributes, "type")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if type_value == "module" {
            module_scripts += 1;
            continue;
        }
        if type_value == "importmap" {
            blockers.insert("script-import-map");
            unsupported.push("an import map makes the module graph unproven".to_owned());
            continue;
        }
        let classic = classic_script_type(&type_value);
        if !classic || attributes.iter().any(|(name, _)| name == "nomodule") {
            continue;
        }
        if let Some(src) = attribute_value(&attributes, "src") {
            // Scheduling attributes have no effect on inline classics.
            let unordered = attributes.iter().any(|(name, _)| name == "async");
            let deferred = !unordered && attributes.iter().any(|(name, _)| name == "defer");
            if unordered {
                blockers.insert("script-order");
                unsupported.push(
                    "an asynchronous classic script has no proven execution order".to_owned(),
                );
            }
            let href = scripts
                .base
                .as_ref()
                .filter(|(first, _)| index >= *first)
                .map(|(_, href)| href.as_str());
            match same_origin_script_file(assets, base_url, href, src) {
                Ok(Some(_)) => {
                    executable_scripts += usize::from(!unordered);
                    deferred_scripts += usize::from(deferred);
                }
                Ok(None)
                    if !unordered
                        && !deferred
                        && attribute_value(&attributes, "crossorigin")
                            .is_some_and(|v| v.eq_ignore_ascii_case("anonymous"))
                        && *recorded =>
                {
                    recorded_scripts += 1;
                    executable_scripts += 1;
                }
                Ok(None) => {
                    blockers.insert("script-origin");
                    if !unordered {
                        unsupported
                            .push(format!("script src is outside the document origin: {src}"));
                    }
                }
                Err(reason) => {
                    blockers.insert("script-file");
                    if !unordered {
                        unsupported.push(format!("script src {src}: {reason}"));
                    }
                }
            }
        } else {
            executable_scripts += 1;
        }
    }
    if (module_scripts > 0 && !evidenced_static_html)
        || module_from_client_manifest(artifact).is_some()
    {
        return DocumentClassification::ClientApplication;
    }
    if !unsupported.is_empty() {
        return DocumentClassification::UnsupportedStaticDocument(
            format!(
                "static document script evidence is unsupported: {}",
                unsupported.join("; ")
            ),
            blockers,
        );
    }
    DocumentClassification::StaticDocument {
        executable_scripts,
        recorded_scripts,
        deferred_scripts,
        module_scripts,
    }
}

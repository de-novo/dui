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

/// What the script tags of a document are, counted in document order.
#[derive(Default)]
struct ScriptSurvey {
    executable: usize,
    recorded: usize,
    deferred: usize,
    module: usize,
    unsupported: Vec<String>,
    // Record categories where each fact is established. A script URL can
    // itself contain separators and CLI diagnostic text.
    blockers: ScriptBlockers,
}

impl ScriptSurvey {
    /// Adds a classic script with a `src`. `file` tells whether it is a file of the document's
    /// origin, or why its file cannot be read.
    fn add_classic_file(
        &mut self,
        attributes: &[(String, String)],
        src: &str,
        file: Result<bool, String>,
        recorded: impl Fn() -> bool,
    ) {
        // Scheduling attributes have no effect on inline classics.
        let unordered = has_attribute(attributes, "async");
        let deferred = !unordered && has_attribute(attributes, "defer");
        if unordered {
            self.blockers.insert("script-order");
            self.unsupported
                .push("an asynchronous classic script has no proven execution order".to_owned());
        }
        match file {
            Ok(true) => {
                self.executable += usize::from(!unordered);
                self.deferred += usize::from(deferred);
            }
            Ok(false)
                if !unordered
                    && !deferred
                    && attribute_value(attributes, "crossorigin")
                        .is_some_and(|v| v.eq_ignore_ascii_case("anonymous"))
                    && recorded() =>
            {
                self.recorded += 1;
                self.executable += 1;
            }
            Ok(false) => {
                self.blockers.insert("script-origin");
                if !unordered {
                    self.unsupported
                        .push(format!("script src is outside the document origin: {src}"));
                }
            }
            Err(reason) => {
                self.blockers.insert("script-file");
                if !unordered {
                    self.unsupported.push(format!("script src {src}: {reason}"));
                }
            }
        }
    }
}

fn has_attribute(attributes: &[(String, String)], wanted: &str) -> bool {
    attributes.iter().any(|(name, _)| name == wanted)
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
    let mut survey = ScriptSurvey::default();
    for (index, tag) in scripts.tags.iter().enumerate() {
        let attributes = html_attributes(tag);
        let type_value = attribute_value(&attributes, "type")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if type_value == "module" {
            survey.module += 1;
            continue;
        }
        if type_value == "importmap" {
            survey.blockers.insert("script-import-map");
            survey
                .unsupported
                .push("an import map makes the module graph unproven".to_owned());
            continue;
        }
        let classic = classic_script_type(&type_value);
        if !classic || has_attribute(&attributes, "nomodule") {
            continue;
        }
        let Some(src) = attribute_value(&attributes, "src") else {
            survey.executable += 1;
            continue;
        };
        let href = scripts
            .base
            .as_ref()
            .filter(|(first, _)| index >= *first)
            .map(|(_, href)| href.as_str());
        let file = same_origin_script_file(assets, base_url, href, src).map(|file| file.is_some());
        survey.add_classic_file(&attributes, src, file, || *recorded);
    }
    let ScriptSurvey {
        executable: executable_scripts,
        recorded: recorded_scripts,
        deferred: deferred_scripts,
        module: module_scripts,
        unsupported,
        blockers,
    } = survey;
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

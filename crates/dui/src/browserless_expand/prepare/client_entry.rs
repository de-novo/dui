//! Owns how the built document starts: as a static page or through a proven client entry.

use super::{
    super::{
        artifacts::{discover_module, module_from_client_manifest, module_inside_artifact},
        asset_prefix::{ArtifactAssets, valid_asset_prefix},
        html_scripts::html_has_module_scripts,
        mapped_page::mapped_document_binding,
        request::ExecuteOptions,
        static_document::{DocumentClassification, ScriptBlockers, classify_static_document},
    },
    built_document::BuiltDocument,
    stop::Stop,
};
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value, json};
use std::{fs, path::Path};

pub(super) struct EntryQuery<'a> {
    pub(super) model: &'a SourceModel,
    pub(super) component: &'a str,
    pub(super) project: &'a Path,
    pub(super) app_root: Option<&'a Path>,
    pub(super) document: &'a BuiltDocument,
    pub(super) execution: &'a Map<String, Value>,
    pub(super) options: &'a ExecuteOptions,
    pub(super) has_archived_document: bool,
    pub(super) route_shell: bool,
    pub(super) redirected: bool,
}

/// Script counts of a document that runs without a client entry.
pub(super) struct StaticScripts {
    pub(super) recorded: usize,
    pub(super) deferred: usize,
    pub(super) modules: usize,
}

pub(super) struct ClientEntry {
    pub(super) base_url: String,
    /// Set when the page runs as a static document.
    pub(super) static_scripts: Option<StaticScripts>,
    pub(super) mapped_document: Option<Value>,
    pub(super) module: Option<String>,
}

pub(super) fn classic_scripts_in_document_order(execution: &Map<String, Value>) -> bool {
    execution.get("classicScripts").and_then(Value::as_str) == Some("document-order")
}

impl EntryQuery<'_> {
    pub(super) fn resolve(&self, base_url: String) -> Result<ClientEntry, Stop> {
        self.check_asset_prefix()?;
        let explicit_entry = self.names_explicit_entry();
        let mut mapped_document = self.mapped_document(explicit_entry, &base_url);
        let base_url = if self.options.site_prefix {
            self.deployed_url(mapped_document.as_mut(), &base_url)?
        } else {
            base_url
        };
        let static_scripts = self.static_scripts(explicit_entry, &base_url)?;
        if static_scripts.is_some() && !self.options.site_prefix {
            mapped_document = None;
        }
        if self.options.site_prefix
            && static_scripts.is_none()
            && mapped_document
                .as_ref()
                .is_some_and(|binding| binding["route"].as_str().is_some_and(|r| r.ends_with('/')))
        {
            return Err(Stop::fallback(
                "execution-input-missing: directory mount requires a static document",
            ));
        }
        let module = if static_scripts.is_some() {
            None
        } else {
            self.client_module(mapped_document.is_some())?
        };
        Ok(ClientEntry {
            base_url,
            static_scripts,
            mapped_document,
            module,
        })
    }

    fn names_module(&self) -> bool {
        self.options.module.is_some() || self.execution.get("module").is_some()
    }

    fn names_explicit_entry(&self) -> bool {
        self.names_module()
            || self.options.bootstrap_js.is_some()
            || self.execution.get("bootstrapJs").is_some()
            || self.execution.get("bootData").is_some()
            || classic_scripts_in_document_order(self.execution)
    }

    fn check_asset_prefix(&self) -> Result<(), Stop> {
        let Some(prefix) = self.options.asset_prefix.as_deref() else {
            return Ok(());
        };
        if self.names_module() {
            return Err(Stop::fallback(
                "execution-input-missing: an asset prefix requires document-owned scripts",
            ));
        }
        // A second physical tree under the public path would give the same URL two owners.
        let nested = self.document.artifact.join(prefix.trim_matches('/'));
        if !valid_asset_prefix(prefix)
            || !matches!(fs::symlink_metadata(nested), Err(err) if err.kind() == std::io::ErrorKind::NotFound)
        {
            return Err(Stop::fallback(
                "execution-input-missing: ambiguous or invalid artifact asset prefix",
            ));
        }
        Ok(())
    }

    /// Relative script URLs resolve against the deployed document, so the binding is found
    /// before the scripts are classified. The document lookup still used the archive route.
    fn mapped_document(&self, explicit_entry: bool, base_url: &str) -> Option<Value> {
        if explicit_entry
            || self.has_archived_document
            || self.route_shell
            || self.redirected
            || self.execution.get("routingMode").is_some()
        {
            return None;
        }
        mapped_document_binding(
            self.model,
            self.component,
            self.app_root,
            &self.document.artifact,
            &self.document.html,
            base_url,
            self.options.site_prefix,
        )
    }

    fn deployed_url(&self, binding: Option<&mut Value>, base_url: &str) -> Result<String, Stop> {
        let (Some(binding), Some(prefix), Ok(mut public)) = (
            binding,
            self.options.asset_prefix.as_deref(),
            url::Url::parse(base_url),
        ) else {
            return Err(Stop::fallback(
                "execution-input-missing: a site prefix requires a unique literal mapped document",
            ));
        };
        let deployed = format!("{prefix}{}", public.path().trim_start_matches('/'));
        binding["route"] = json!(public.path());
        binding["path"] = json!(deployed);
        public.set_path(&deployed);
        Ok(public.to_string())
    }

    fn static_scripts(
        &self,
        explicit_entry: bool,
        base_url: &str,
    ) -> Result<Option<StaticScripts>, Stop> {
        // Its scripts are at the server, which the page asks for them as in a browser.
        if self.options.served {
            return Ok(None);
        }
        let classification = classify_static_document(
            self.model,
            self.component,
            self.project,
            ArtifactAssets {
                root: &self.document.artifact,
                prefix: self.options.asset_prefix.as_deref(),
            },
            &self.document.html,
            base_url,
            explicit_entry,
        );
        match classification {
            DocumentClassification::StaticDocument {
                recorded_scripts,
                deferred_scripts,
                module_scripts,
                ..
            } => Ok(Some(StaticScripts {
                recorded: recorded_scripts,
                deferred: deferred_scripts,
                modules: module_scripts,
            })),
            DocumentClassification::ClientApplication => Ok(None),
            DocumentClassification::UnsupportedStaticDocument(..)
                if classic_scripts_in_document_order(self.execution) =>
            {
                Ok(None)
            }
            DocumentClassification::UnsupportedStaticDocument(reason, blockers) => {
                Err(unsupported_document(&reason, &blockers))
            }
        }
    }

    fn client_module(&self, mapped: bool) -> Result<Option<String>, Stop> {
        let artifact = &self.document.artifact;
        let module = self
            .options
            .module
            .clone()
            .or_else(|| {
                self.execution
                    .get("module")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .or_else(|| {
                // A verified route document already identifies its scripts. Other
                // pages may share this artifact directory and its manifest.
                if self.has_archived_document || self.options.asset_prefix.is_some() || mapped {
                    None
                } else {
                    module_from_client_manifest(artifact).or_else(|| discover_module(artifact))
                }
            });
        if let Some(module) = module {
            if !module_inside_artifact(artifact, &module) {
                return Err(Stop::fallback(
                    "execution-input-missing: the built client entry is outside the client artifact root",
                ));
            }
            return Ok(Some(module));
        }
        if self.options.served
            || html_has_module_scripts(&self.document.html)
            || classic_scripts_in_document_order(self.execution)
            || self.route_shell
        {
            return Ok(None);
        }
        Err(Stop::fallback(
            "execution-input-missing: no built client entry was proven by the HTML shell, client manifest, or an unambiguous artifact",
        ))
    }
}

fn unsupported_document(reason: &str, blockers: &ScriptBlockers) -> Stop {
    Stop::Fallback {
        reason: format!("execution-input-missing: {reason}"),
        evidence: blockers.first.map(|primary| {
            json!({
                "primaryScriptBlocker": primary,
                "scriptBlockers": blockers.all,
            })
        }),
    }
}

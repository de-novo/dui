//! Owns finding the built artifact and HTML document one execution loads.

use super::{
    super::{
        artifacts::{discover_artifact_root, discover_html},
        request::ExecuteOptions,
    },
    stop::Stop,
};
use crate::declared_shell::discover_declared_shell;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

pub(super) struct BuiltDocument {
    pub(super) artifact: PathBuf,
    pub(super) html: PathBuf,
    /// How a declared client shell was selected, when one was.
    pub(super) shell_report: Option<Value>,
}

pub(super) struct DocumentSearch<'a> {
    pub(super) project: &'a Path,
    pub(super) archive: &'a Path,
    pub(super) execution: &'a Map<String, Value>,
    pub(super) options: &'a ExecuteOptions,
    pub(super) base_url: &'a str,
}

impl DocumentSearch<'_> {
    /// Uses `proven_html` when the route already names its document. Declared shells are only
    /// looked up below `discovery_root`, and only when nothing else names the HTML.
    pub(super) fn locate(
        &self,
        discovery_root: &Path,
        proven_html: Option<PathBuf>,
    ) -> Result<BuiltDocument, Stop> {
        if let Some(html) = proven_html {
            return Ok(BuiltDocument {
                artifact: self.artifact_below(self.project)?,
                html,
                shell_report: None,
            });
        }
        if self.options.html.is_some() || self.execution.get("html").is_some() {
            return self.discover_below(self.project);
        }
        match discover_declared_shell(discovery_root, self.options.artifact_root.as_deref())
            .map_err(Stop::fallback)?
        {
            Some(resolved) => Ok(BuiltDocument {
                artifact: resolved.artifact_root,
                html: resolved.html,
                shell_report: Some(resolved.report),
            }),
            None => self.discover_below(discovery_root),
        }
    }

    fn discover_below(&self, root: &Path) -> Result<BuiltDocument, Stop> {
        let artifact = self.artifact_below(root)?;
        let Some(html) = discover_html(
            root,
            self.archive,
            &artifact,
            self.execution,
            self.options.html.as_deref(),
            self.base_url,
        ) else {
            return Err(Stop::fallback(
                "execution-input-missing: no HTML shell was found in the client build output; server build output was not inspected because execution is client-only",
            ));
        };
        Ok(BuiltDocument {
            artifact,
            html,
            shell_report: None,
        })
    }

    fn artifact_below(&self, root: &Path) -> Result<PathBuf, Stop> {
        discover_artifact_root(
            root,
            self.archive,
            self.execution,
            self.options.artifact_root.as_deref(),
        )
        .ok_or_else(|| {
            Stop::fallback("execution-input-missing: no built client artifact root was found")
        })
    }
}
